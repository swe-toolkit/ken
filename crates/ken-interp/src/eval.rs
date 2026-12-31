//! Reference interpreter: core terms → values (`spec/40-runtime/42-evaluation.md`).
//!
//! Strategy: environment-based CBV with shared evaluator values. K3 interning
//! is explicit at publication. Reduction rules per §1: β, Σ-β, ι, δ, obs
//! (cast/Eq/quotient), prim.
//! Branch laziness: eliminator methods held unevaluated; only the scrutinee-
//! selected method (ι) fires.
//!
//! # EvalVal variants
//! - Scalar immediates (`Int`, `Float`, `Float32`) — not K3-interned (they are
//!   K3 immediates: `RtValue::SmallInt`/…). `Decimal` is DEMOTE→derived
//!   (`18a §5.6.1`) — a `Ctor` over two `Int` fields, not a scalar immediate of
//!   its own. A `Bool` is its constructor node, computed or written.
//! - `BigInt` — an eval-level immediate (arbitrary-precision, `18a §5.2.1`),
//!   but its store image (`Value::BigInt { sign, limbs }`) is a K3-interned
//!   compound (content-addressed like `Ctor`/`Pair`), not an immediate; `to_rt`
//!   bridges the two representations.
//! - Compound data (`Ctor`, `Pair`) — no slot during evaluation; interning
//!   happens only on publication. `Closure` values cannot be published.
//! - Type-former values (`TypeUniverse`, `OmegaUniverse`, `PiTy`, `SigmaTy`,
//!   `QuotTy`, `IndFormerVal`, `IndTypeApp`, `OpaquePrimType`) — not K3-interned; type
//!   equality is limited to canonical values admitted by C5.
//! - `CtorPending` — accumulates positional args before the constructor saturates.
//! - `Unknown` — open-hole residue (propagates strictly through all positions).
//! - `Neutral` — stuck on an unsupported form or open variable; quotient
//!   equality is neutral only when a class endpoint is not canonical.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::io::{self, IsTerminal, Write};
use std::rc::Rc;

use machine::WrittenType;

use ken_elaborator::capabilities;

#[cfg(test)]
mod arm_tests;
mod deferred;
mod machine;
#[cfg(test)]
mod nat_tests;
#[cfg(test)]
mod stack_tests;
#[cfg(test)]
mod stuck_match_tests;
mod value;

pub use deferred::Deferred;
use ken_host::{OpenRequest as HostOpenRequest, PathComponent, RemoveKind, RootedHandle};
pub use value::{Fields, PairPart};

pub const INTERPRETER_TARGET_ABI_MANIFEST_HASH: [u8; 32] = ken_host::TARGET_ABI_MANIFEST_HASH;

fn assert_interpreter_target_abi_hash(hash: [u8; 32]) -> io::Result<()> {
    ken_host::assert_target_abi_identity(hash)
        .map_err(|error| io::Error::new(io::ErrorKind::Unsupported, error))
}

#[cfg(test)]
mod target_abi_tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn mismatch_stops_before_interpreter_host_entry() {
        let mut mismatch = INTERPRETER_TARGET_ABI_MANIFEST_HASH;
        mismatch[0] ^= 1;
        let mut entered = false;
        let result = assert_interpreter_target_abi_hash(mismatch).and_then(|()| {
            entered = true;
            Ok(())
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Unsupported);
        assert!(
            !entered,
            "mismatched artifact must not enter the host boundary"
        );

        assert_interpreter_target_abi_hash(INTERPRETER_TARGET_ABI_MANIFEST_HASH)
            .expect("matching interpreter artifact proceeds");
    }
}
use ken_kernel::env::{AllSupportSort, Decl, GlobalEnv, PrimReduction};
use ken_kernel::inductive::{
    all_support_evidence_positions, peel_app, recursive_shapes, RecursiveShape,
};
use ken_kernel::subst::{subst_levels, subst_outer};
use ken_kernel::term::{GlobalId, Level, Term};
use ken_runtime::{InternResult, Sign as RtSign, Store, Value as RtValue};
use num_bigint::{BigInt, BigUint, Sign as NumSign};
use num_traits::ToPrimitive;

// Re-export the slot-id type used by the K3 store.
pub type SlotId = u64;

/// Outcome of publishing an evaluated value to the K3 store
/// (41 §2.1, §3b; 44 §2). The only site where an interpreter
/// value acquires a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    /// A closure-free compound: its whole-value canonical bytes occupy one slot.
    Slot(SlotId),
    /// A scalar immediate: representable, but it has no slot.
    Immediate,
    /// Not publishable: a closure anywhere in the graph (41 §2.1), or
    /// Unknown, Neutral or a type value. Refused before any byte, hash or slot.
    Refused,
    /// The declared K3 limit was hit (44 §2). Also recorded in `capacity_error`.
    CapacityExhausted { limit: u64, current: u64 },
}

/// Erased transparent bodies and finished constants of one program run or one
/// outermost [`eval`] ([`with_program_scope`]).
///
/// A `GlobalId` names a declaration only for one allocation prefix: rollback
/// can free it and a later declaration can reuse it. The call that opens the
/// scope holds `&GlobalEnv` for its whole duration, so no rollback can happen
/// while this scope is live; the scope is dropped when that call returns or
/// unwinds, and it is consulted only for the environment it was opened on.
struct ErasureScope {
    env: usize,
    bodies: HashMap<GlobalId, Rc<Term>>,
    /// The finished value of each transparent constant used so far, or of the
    /// component at a projection path into its written-out pairs. The scope
    /// owns a clone, so no use is ever the last owner that a drop would empty.
    ///
    /// A constant has one value whatever its level arguments: evaluation
    /// ignores them and leaves the body's level variables in place. Were they
    /// ever substituted, they would belong in this key.
    ///
    /// The flag is `EvalStore::in_type`. A type and a program step do not share
    /// what they keep: where a primitive has no answer, the type has the stuck
    /// operation, and the program step has a fault or a bare `Neutral`.
    values: HashMap<(GlobalId, bool), HashMap<Vec<Projection>, EvalVal>>,
    /// Each constructor's erased type, or `None` where erasure refuses it.
    constructors: HashMap<GlobalId, Option<Rc<Term>>>,
    /// Each constructor of a nested family with a pair on the way to a child, with
    /// its fields' types as their values are stored; `None` where nothing differs.
    stored: HashMap<GlobalId, Option<Rc<ken_kernel::ConstructorDecl>>>,
    /// How a constructor enters its method, by the method's address inside a body
    /// that the store holds. `None` where its recursive fields have no shape. The
    /// answer depends on the declarations, so it is kept here and not in the store.
    arms: HashMap<(*const Term, GlobalId), Option<Rc<Arm>>>,
}

/// How a constructor enters its method, worked out once.
struct Arm {
    /// The method's own functions that are bound at once: they take the fields
    /// first, then the recursive results.
    bound: usize,
    /// What is under them, or `None` if there are none.
    body: Option<Rc<Term>>,
    results: Vec<ArmResult>,
}

enum ArmResult {
    /// The method never reads it.
    Unread,
    Lift {
        position: usize,
        shape: Rc<RecursiveShape>,
        sort: Option<AllSupportSort>,
    },
}

/// Evaluation-time store: wraps the K3 content-addressed heap with a
/// `code_id` side table so distinct closure bodies get distinct, collision-free
/// integer ids.
///
/// ⛔ **The `code_id` is evaluator-internal bookkeeping, not an identity.** This
/// comment used to justify it by asserting that closure equality compares
/// captured bytes exactly rather than a digest. `41 §2.1` denies ordinary
/// closures structural equality altogether, so there is no closure equality for
/// either answer to be right about. The side table exists so the evaluator can
/// tell two closure *bodies* apart while reducing; it never becomes a slot, a
/// canonical encoding, or anything durable — [`to_rt`] refuses closures.
pub struct EvalStore {
    /// The underlying K3 content-addressed heap.
    pub k3: Store,
    /// The one shared copy of each closure body, keyed by content equality,
    /// with its sequential `code_id`. Same body Term → same allocation and same
    /// code_id; distinct bodies → distinct ids, no collisions.
    code_ids: HashMap<Rc<Term>, u64>,
    next_code_id: u64,
    /// The shared copy and the id of a term inside a body that `code_ids` holds,
    /// by its address. `code_ids` never drops a body, and a term holds no other
    /// term in place, so an address here stays that of the same term. A held
    /// body stands here with itself.
    code_at: HashMap<*const Term, (Rc<Term>, u64)>,
    /// Live only inside one [`with_program_scope`].
    erasure_scope: Option<ErasureScope>,
    #[cfg(test)]
    watched_term: Option<(Term, usize)>,
    /// Terms evaluated so far, whatever they are.
    #[cfg(test)]
    evaluated_terms: usize,
    /// Bodies looked up by content so far, which hashes the whole body.
    #[cfg(test)]
    content_lookups: usize,
    /// Numeric literal values registered by the elaborator.
    /// Maps opaque postulate GlobalId → the EvalVal it represents.
    /// Filled by tests/driver that have access to ElabEnv.num_values.
    pub num_values: HashMap<GlobalId, EvalVal>,
    /// Records a `CapacityExhausted` error from `publish` (`44 §2`).
    /// Set when the store's soft limit is hit; callers must not silently drop it.
    pub capacity_error: Option<(u64, u64)>,
    /// Generic `List` constructor IDs needed by the `String ↔ List Char`
    /// and `Bytes ↔ List UInt8` primitive views (`37 §2.3/§2.6`). The
    /// historical field/type name is retained for API compatibility; `Nil` and
    /// `Cons` are polymorphic, so the same ids construct both element types.
    pub list_char_ids: Option<ListCharIds>,
    checked_nat: Option<CheckedNatIds>,
    /// Placeholders held by the type comparisons now running (`types_equal`).
    placeholders: u32,
    /// A type is being evaluated: one that a cast compares, or one that a
    /// program names or passes on. There a primitive without an answer is stuck
    /// with its operands, as in the kernel, and no program step reads the result.
    in_type: bool,
}

impl EvalStore {
    pub fn for_prelude(prelude: &ken_elaborator::prelude::PreludeEnv) -> Self {
        Self::with_store(Store::new(), Some(CheckedNatIds::from_prelude(prelude)))
    }

    pub fn without_checked_nat() -> Self {
        Self::with_store(Store::new(), None)
    }

    /// Create an unconfigured store with a soft capacity limit.
    pub fn with_capacity_limit(limit: u64) -> Self {
        Self::with_store(Store::with_capacity_limit(limit), None)
    }

    fn with_store(k3: Store, checked_nat: Option<CheckedNatIds>) -> Self {
        EvalStore {
            k3,
            code_ids: HashMap::new(),
            next_code_id: 1,
            code_at: HashMap::new(),
            erasure_scope: None,
            #[cfg(test)]
            watched_term: None,
            #[cfg(test)]
            evaluated_terms: 0,
            #[cfg(test)]
            content_lookups: 0,
            num_values: HashMap::new(),
            capacity_error: None,
            list_char_ids: None,
            checked_nat,
            placeholders: 0,
            in_type: false,
        }
    }

    /// Count entries to a structurally equal term during this test evaluation.
    /// Pick a term unique to the method under test: this observes evaluations,
    /// not source occurrences or whether an evaluated lambda was then applied.
    #[cfg(test)]
    pub(super) fn eval_counting_entries(
        &mut self,
        term: &Term,
        watched: &Term,
        globals: &GlobalEnv,
    ) -> (EvalVal, usize) {
        self.counting_entries(watched, |store| eval(&[], term, globals, store))
    }

    /// As [`Self::eval_counting_entries`], for any `work` on this store.
    #[cfg(test)]
    pub(super) fn counting_entries<R>(
        &mut self,
        watched: &Term,
        work: impl FnOnce(&mut Self) -> R,
    ) -> (R, usize) {
        assert!(self.watched_term.is_none());
        self.watched_term = Some((watched.clone(), 0));
        let result = work(self);
        let (_, visits) = self.watched_term.take().unwrap();
        (result, visits)
    }

    /// Count an entry to `term`.
    #[cfg(test)]
    fn count_entry(&mut self, term: &Term) {
        self.evaluated_terms += 1;
        if let Some((watched, visits)) = &mut self.watched_term {
            if &*watched == term {
                *visits += 1;
            }
        }
    }

    /// How many terms this evaluation enters.
    #[cfg(test)]
    pub(super) fn eval_counting_steps(
        &mut self,
        term: &Term,
        globals: &GlobalEnv,
    ) -> (EvalVal, usize) {
        let before = self.evaluated_terms;
        let value = eval(&[], term, globals, self);
        (value, self.evaluated_terms - before)
    }

    /// Consume and return any recorded capacity error (`44 §2` loud propagation).
    pub fn take_capacity_error(&mut self) -> Option<(u64, u64)> {
        self.capacity_error.take()
    }

    /// The shared copy of a closure body and its unique sequential `code_id`.
    /// Structurally equal bodies always get the same allocation and id, so a
    /// recursion that leaves one closure pending per step holds one body, not
    /// one per step.
    fn share_code(&mut self, body: &Term) -> (Rc<Term>, u64) {
        if let Some((shared, id)) = self.code_at.get(&std::ptr::from_ref(body)) {
            return (shared.clone(), *id);
        }
        self.held_code(body)
            .unwrap_or_else(|| self.hold_code(Rc::new(body.clone())))
    }

    /// [`Self::share_code`] of a term inside `root`, which finds it by its address
    /// the next time. Only a body that this store holds can promise that no other
    /// term will stand at that address, so under any other root nothing is kept.
    fn share_code_in(&mut self, root: Option<&Rc<Term>>, body: &Term) -> (Rc<Term>, u64) {
        if let Some((shared, id)) = self.code_at.get(&std::ptr::from_ref(body)) {
            return (shared.clone(), *id);
        }
        let code = self.share_code(body);
        if root.is_some_and(|root| self.owns(root)) {
            self.code_at.insert(body, code.clone());
        }
        code
    }

    /// Hold `body` as long as the store lives, or give the equal one held already.
    fn own_code(&mut self, body: Rc<Term>) -> (Rc<Term>, u64) {
        self.held_code(&body)
            .unwrap_or_else(|| self.hold_code(body))
    }

    /// Whether `root` is a body that this store holds.
    fn owns(&self, root: &Rc<Term>) -> bool {
        self.code_at
            .get(&Rc::as_ptr(root))
            .is_some_and(|(held, _)| Rc::ptr_eq(held, root))
    }

    fn held_code(&mut self, body: &Term) -> Option<(Rc<Term>, u64)> {
        #[cfg(test)]
        {
            self.content_lookups += 1;
        }
        let (shared, &id) = self.code_ids.get_key_value(body)?;
        Some((shared.clone(), id))
    }

    /// Hold a body that no held one is equal to.
    fn hold_code(&mut self, body: Rc<Term>) -> (Rc<Term>, u64) {
        let id = self.next_code_id;
        self.next_code_id += 1;
        self.code_ids.insert(body.clone(), id);
        self.code_at.insert(Rc::as_ptr(&body), (body.clone(), id));
        (body, id)
    }

    /// The open scope, if it was opened on `globals`.
    fn scope_of(&mut self, globals: &GlobalEnv) -> Option<&mut ErasureScope> {
        let env = globals as *const GlobalEnv as usize;
        self.erasure_scope.as_mut().filter(|scope| scope.env == env)
    }

    /// Forward to the K3 store for slot statistics.
    pub fn stats(&self) -> ken_runtime::StoreStats {
        self.k3.stats()
    }

    /// Forward to the K3 store for value interning (used by tests and helpers).
    pub fn intern(&mut self, v: &RtValue) -> InternResult {
        self.k3.intern(v)
    }

    pub fn checked_nat_ids(&self) -> Option<&CheckedNatIds> {
        self.checked_nat.as_ref()
    }

    pub fn publish(&mut self, val: &EvalVal) -> Publication {
        let Some(rt) = to_rt_with_nat(val, self.checked_nat.as_ref()) else {
            return Publication::Refused;
        };
        if !rt.is_compound() {
            return Publication::Immediate;
        }
        match self.k3.intern(&rt) {
            InternResult::New(s) | InternResult::Hit(s) => Publication::Slot(s),
            InternResult::CapacityExhausted { limit, current } => {
                self.capacity_error = Some((limit, current));
                Publication::CapacityExhausted { limit, current }
            }
        }
    }
}

/// An evaluation environment: values indexed by de Bruijn depth.
/// `env[env.len() - 1 - i]` is the value of de Bruijn variable `i`.
pub type Env = Vec<EvalVal>;

fn env_lookup(env: &[EvalVal], i: usize) -> EvalVal {
    let n = env.len();
    if i < n {
        env[n - 1 - i].clone()
    } else {
        EvalVal::Neutral
    }
}

fn env_extend(env: &[EvalVal], val: EvalVal) -> Env {
    let mut e = env.to_vec();
    e.push(val);
    e
}

/// Binary runtime Nat. `Big` is used only above `u64::MAX`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NatVal {
    Small(u64),
    Big(Rc<BigUint>),
}

impl NatVal {
    pub fn succ(&self) -> Self {
        match self {
            Self::Small(n) => match n.checked_add(1) {
                Some(m) => Self::Small(m),
                None => Self::Big(Rc::new(BigUint::from(*n) + 1u32)),
            },
            Self::Big(n) => Self::Big(Rc::new(&**n + 1u32)),
        }
    }

    pub fn pred(&self) -> Option<Self> {
        match self {
            Self::Small(0) => None,
            Self::Small(n) => Some(Self::Small(n - 1)),
            Self::Big(n) => {
                let p = &**n - 1u32;
                Some(match u64::try_from(&p) {
                    Ok(s) => Self::Small(s),
                    Err(_) => Self::Big(Rc::new(p)),
                })
            }
        }
    }
}

/// The function-valued field behind an [`EvalVal::IhClosure`]: how many
/// arguments it takes, and what is done with its answer. One allocation, so
/// that a value does not grow with it.
#[derive(Clone, Debug, PartialEq)]
pub struct IhField {
    nb: usize,
    /// `None` for an answer in the closure's own family, which is folded. Else
    /// the answer is a container, whose children are.
    lift: Option<IhLift>,
}

/// The lift of a container that a function-valued field answers.
#[derive(Clone, Debug)]
pub struct IhLift {
    shape: Rc<RecursiveShape>,
    sort: Option<AllSupportSort>,
}

/// Same recipe, by identity. A [`RecursiveShape`] holds terms that are equal
/// only up to conversion, so it has no equality of its own.
impl PartialEq for IhLift {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.shape, &other.shape) && self.sort == other.sort
    }
}

/// Runtime value — the output type of `eval` (`spec/40-runtime/41`, `42 §3.1`).
///
/// `Debug` is written out in `value.rs` so that printing a long constructor
/// spine does not recurse once per cell; its output is the derived layout.
#[derive(Clone, PartialEq)]
pub enum EvalVal {
    // --- Scalar immediates (K3 stores these without interning) ---
    Int(i64),
    Nat(NatVal),
    /// Immutable byte sequence (Bytes primitive, `38 §1.1`). Treated as a
    /// pseudo-immediate at the eval layer for simplicity; K3 interns as compound.
    Bytes(Vec<u8>),
    /// NFC-normalized UTF-8 string (for encode/decode boundary, `38 §1.4`).
    Str(ken_elaborator::NfcString),
    BigInt(BigInt), // Int values > i64::MAX or < i64::MIN (arbitrary-precision, `18a §5.2.1`)
    Float(f64),     // IEEE 754 double
    Float32(f32),   // IEEE 754 single
    /// A real, opaque capability token (fs-read-file-lines-flip D3,
    /// Architect ruling `evt_35knjqv2k941h` §D3 — structural self-evidence
    /// over a positional-scalar `EvalVal::Int(level)`). The *sole* producer
    /// reaching the driver is the CLI mint (`ken-cli/src/main.rs::run_file`);
    /// `Cap` is a surface-unconstructible `OpaqueType` postulate, so no
    /// surface term ever synthesizes one. `authorizes` (below) fail-closes
    /// on any other `EvalVal` shape.
    Cap(capabilities::Cap),
    /// The capability at a directory that a bracket holds open (spec 38 §1.14.3):
    /// the token of that directory in the resource table, which alone holds the
    /// grant. So a copy that is left after the bracket stands for nothing.
    DirectoryCap(ken_host::ResourceTokenV1),
    /// Opaque generation-checked PX7 resource token. Ken may copy this value,
    /// but every use resolves it through the invocation-scoped resource table.
    ResourceToken(ken_host::ResourceTokenV1),
    // `Decimal` is DEMOTE→derived (`18a §5.6.1`): a `Ctor{id:mkdecimalpair_id}`
    // value over two `Int`/`BigInt` fields, not a scalar immediate — no
    // `DecimalVal` case here anymore (the native primitive was removed).

    // --- Compound evaluator values (no K3 identity during evaluation) ---
    /// Fully-applied constructor: `cₖ v̄`. `args` holds ALL applied arguments
    /// (params then ctor-specific).
    Ctor {
        id: GlobalId,
        args: Fields,
    },
    /// Dependent pair `(v₁, v₂)` (Σ-type intro).
    Pair {
        fst: PairPart,
        snd: PairPart,
    },
    /// Ordinary closure `⟨λ(x:A).t ; ρ⟩`; refused at publication.
    /// `code_id` is assigned by `EvalStore::share_code` — a sequential integer
    /// keyed on the body `Term` by structural equality, so distinct bodies always
    /// produce distinct ids with no collision (not a digest/hash of Debug output).
    Closure {
        body: Rc<Term>,
        captured: Rc<Env>,
        code_id: u64,
    },
    /// K1.5 W-style (Π-bound) recursive-position IH, deferred until applied to
    /// its `field.nb` branch arguments. The kernel's term-level IH for such a
    /// position is `λb̄. elim_D … (a_j b̄)` (`ken-kernel/src/inductive.rs`
    /// `recursive_args`/`iota_reduct`) — a curried function of arity `nb`
    /// with no source `Term` at the value layer (`a_j` is already an
    /// `EvalVal`, e.g. a `Vis` continuation `Closure`), so it can't be built
    /// as an ordinary `Term`-bodied `Closure`. Applying all `nb` branch args
    /// threads them into `rec_field`, then folds the result through
    /// `elim_reduce` — the State-effect-build `run_state`/`elim_ITree` fold
    /// over `Vis` nodes (`36 §4.2`).
    IhClosure {
        rec_field: Rc<EvalVal>,
        fam: GlobalId,
        level_args: Rc<[Level]>,
        params: Rc<[Term]>,
        motive: Rc<Term>,
        methods: Rc<[Term]>,
        ih_env: Rc<Env>,
        field: Rc<IhField>,
        applied: Rc<Vec<EvalVal>>,
    },

    // --- Constructor pending (arity not yet reached) ---
    /// A constructor partially applied — accumulates args until it saturates.
    CtorPending {
        id: GlobalId,
        args: Vec<EvalVal>,
        need: usize,
    },

    // --- Type-former values (carry the kernel's explicit levels; not K3-interned
    //     for G1 — type computation is out-of-scope for this pure-data release) ---
    TypeUniverse(Level),
    OmegaUniverse(Level),
    PiTy {
        dom: Rc<EvalVal>,
        cod: Rc<Term>,
        env: Rc<Env>,
    },
    SigmaTy {
        dom: Rc<EvalVal>,
        cod: Rc<Term>,
        env: Rc<Env>,
    },
    /// Checked quotient formation; its equivalence proof is erased as Ω data.
    QuotTy {
        carrier: Rc<EvalVal>,
        relation: Rc<EvalVal>,
    },
    IndFormerVal {
        id: GlobalId,
    },
    /// A checked opaque primitive type constant, optionally applied to its
    /// type's leading Π-bound arguments. Distinct from open/stuck Neutral and
    /// from inductive formers, whose ids require inductive declarations.
    OpaquePrimType {
        id: GlobalId,
        args: Rc<Vec<EvalVal>>,
    },
    /// An inductive type former applied to its parameter/index values
    /// (`D v̄`, a canonical type value, `42 §2`). Levels are carried by the
    /// kernel and not recomputed, as for `IndFormerVal` (`42 §3.5`).
    IndTypeApp {
        id: GlobalId,
        args: Rc<Vec<EvalVal>>,
    },
    /// Refl proof value (C5 does not inspect proof terms).
    ReflVal {
        ty: Rc<EvalVal>,
        val: Rc<EvalVal>,
    },

    /// A recursive result that is evaluated where it is read. It stands in an
    /// environment or in a container's evidence, and is never the answer of an
    /// evaluation.
    Deferred(Deferred),

    // --- Special residues ---
    /// An open verification hole (`hole h`) or opaque postulate — the "unknown"
    /// truth value from `41 §6`.
    Unknown,
    /// A neutral head or unsupported form. Quotient equality stays neutral
    /// when a class endpoint is not canonical.
    Neutral,
    /// A primitive that has no answer for its operands, with them: the stuck
    /// head and value spine of `42 §3.1`. Only the evaluation of a type
    /// makes one, and only a comparison of types reads it.
    StuckPrim {
        id: GlobalId,
        args: Fields,
    },
    /// A match on a value that is no constructor. Only the evaluation of a type
    /// makes one. It does not keep its motive, which does not decide its answer,
    /// nor an argument or a projection that follows it. Where a caller of
    /// `values_agree` sets `up_to_closures`, functions that its branches mention
    /// count as they do anywhere else: neither confirmed nor refuted.
    StuckMatch {
        fam: GlobalId,
        /// The branches, each from `EvalStore::share_code`.
        methods: Rc<[Rc<Term>]>,
        /// The matched value, then each captured value that a branch mentions,
        /// by index. The environment itself would hold the matched value once
        /// more, and a chain of matches would be dropped through it.
        parts: Fields,
    },
}

/// A stuck operation that kept what it was applied to.
fn is_kept_stuck(value: &EvalVal) -> bool {
    matches!(
        value,
        EvalVal::StuckPrim { .. } | EvalVal::StuckMatch { .. }
    )
}

// ── K3 interning helpers ─────────────────────────────────────────────────────

/// Sentinel `type_id` for `Pair` (Σ-intro) K3 records — disjoint from any
/// `GlobalId` produced by the kernel and from `QUOT_CLASS_TYPE_ID`.
const PAIR_TYPE_ID: u32 = u32::MAX;
/// Sentinel `type_id` for synthetic quotient-class K3 records.
/// Chosen one below `PAIR_TYPE_ID` so a future 2-field synthetic can't collide
/// with `Pair` (both use `Record` in the K3 store, distinguished by `type_id`).
const QUOT_CLASS_TYPE_ID: u32 = u32::MAX - 1;

/// The first placeholder of a type comparison (`types_equal`); further ones
/// count down from here. No declaration has such an id.
const FIRST_PLACEHOLDER_ID: u32 = u32::MAX - 2;

/// Convert an `EvalVal` to a K3 `Value` for interning.
/// Returns `None` if the value cannot be represented as a K3 compound
/// (type-former values, Unknown, Neutral, pending).
#[cfg(test)]
fn to_rt(val: &EvalVal) -> Option<RtValue> {
    to_rt_with_nat(val, None)
}

fn to_rt_with_nat(val: &EvalVal, checked_nat: Option<&CheckedNatIds>) -> Option<RtValue> {
    /// Post-order work: visit a value, or assemble a record from the
    /// conversions of its last `n` visited components.
    enum Work<'v> {
        Visit(&'v EvalVal),
        Record { type_id: u32, fields: usize },
    }
    let mut work = vec![Work::Visit(val)];
    let mut done: Vec<Option<RtValue>> = Vec::new();
    while let Some(step) = work.pop() {
        match step {
            Work::Visit(EvalVal::Nat(n)) => {
                let ids =
                    checked_nat.expect("cannot publish binary Nat without checked Nat identity");
                let mut unary = RtValue::Record {
                    type_id: ids.zero_id.0,
                    fields: vec![],
                };
                let mut cursor = n.clone();
                while let Some(pred) = cursor.pred() {
                    unary = RtValue::Record {
                        type_id: ids.suc_id.0,
                        fields: vec![unary],
                    };
                    cursor = pred;
                }
                done.push(Some(unary));
            }
            Work::Visit(v @ EvalVal::Ctor { .. }) => {
                let (id, args) = ctor_view(v, checked_nat).expect("constructor");
                let Cow::Borrowed(args) = args else {
                    unreachable!()
                };
                work.push(Work::Record {
                    type_id: id.0,
                    fields: args.len(),
                });
                work.extend(args.iter().rev().map(Work::Visit));
            }
            Work::Visit(EvalVal::Pair { fst, snd }) => {
                work.push(Work::Record {
                    type_id: PAIR_TYPE_ID,
                    fields: 2,
                });
                work.push(Work::Visit(snd));
                work.push(Work::Visit(fst));
            }
            Work::Visit(leaf) => done.push(leaf_to_rt(leaf)),
            // A record with any unrepresentable component is refused, so a
            // refused closure carries its refusal outward to every parent.
            Work::Record { type_id, fields } => {
                let start = done.len() - fields;
                let fields: Option<Vec<RtValue>> = done.drain(start..).collect();
                done.push(fields.map(|fields| RtValue::Record { type_id, fields }));
            }
        }
    }
    done.pop().expect("one converted root")
}

/// The K3 image of a value with no `Ctor`/`Pair` structure of its own.
fn leaf_to_rt(val: &EvalVal) -> Option<RtValue> {
    match val {
        EvalVal::Int(n) => Some(RtValue::SmallInt(*n)),
        EvalVal::BigInt(n) => Some(bigint_to_rt(n)),
        // ⛔ **A closure is REFUSED, transitively and unconditionally.**
        // `spec/40-runtime/41-values.md §2.1`: an ordinary closure is not
        // persistable, and refusal must happen **before** canonical bytes, a
        // digest, or a slot exist. `None` becomes `Publication::Refused`;
        // no slot was minted.
        //
        // ⛔ Note what is deliberately NOT here: no `code_id` is emitted as a
        // stand-in, no captured environment is interned on its own, and no
        // digest, pointer, ordinal or handle is substituted. Those are exactly
        // the substitutions `41 §2.1` names, and each would turn a refusal into
        // a durable identity for a value that must not have one.
        //
        // ⚠ Refusing the whole closure — rather than its unrepresentable
        // captures — is what makes this transitive: a closure nested as a
        // record field or constructor argument makes its parent's record
        // refused in `to_rt`, and so on outward, without a second mechanism.
        EvalVal::Closure { .. } => None,
        // Type-level identities are not K3 values, even when they occur
        // inside a constructor or a pair being considered for interning.
        EvalVal::OpaquePrimType { .. } => None,
        EvalVal::Bytes(b) => Some(RtValue::Bytes(b.clone())),
        EvalVal::Str(s) => Some(RtValue::String(s.as_str().to_owned())),
        _ => None,
    }
}

#[cfg(test)]
mod nfc_construction_tests {
    use super::*;

    fn list_ids(env: &ken_elaborator::ElabEnv) -> ListCharIds {
        ListCharIds {
            nil_id: env.prelude_env.nil_id,
            cons_id: env.prelude_env.cons_id,
        }
    }

    fn round_trip_string(
        value: &ken_elaborator::NfcString,
        ids: &ListCharIds,
        store: &mut EvalStore,
    ) -> ken_elaborator::NfcString {
        let chars = build_list_char(value, ids, EvalVal::Unknown, store);
        let raw = list_char_to_evalval_string(&chars, ids).expect("well-formed List Char");
        ken_elaborator::NfcString::new(raw)
    }

    #[test]
    fn nfc_consumers_observe_normalized_literal_value() {
        let value = EvalVal::Str("e\u{301}".into());

        assert_eq!(
            prim_reduce("byte_length", std::slice::from_ref(&value)),
            EvalVal::Int(2)
        );
        assert_eq!(
            prim_reduce("char_length", std::slice::from_ref(&value)),
            EvalVal::Int(1)
        );
        assert_eq!(
            prim_reduce("bytes_encode", &[value]),
            EvalVal::Bytes(vec![0xC3, 0xA9])
        );
    }

    #[test]
    fn bytes_decode_normalizes_and_preserves_string_retraction() {
        let env = ken_elaborator::ElabEnv::new().expect("base env");
        let ids = list_ids(&env);
        let mut store = EvalStore::for_prelude(&env.prelude_env);

        let decoded = prim_reduce_elaborated(
            "bytes_decode",
            &[EvalVal::Bytes(vec![0x65, 0xCC, 0x81])],
            &env,
            &mut store,
        );
        let EvalVal::Ctor { args, .. } = decoded else {
            panic!("valid UTF-8 must decode to Ok");
        };
        let Some(EvalVal::Str(decoded)) = args.last() else {
            panic!("Ok payload must be String");
        };
        assert_eq!(decoded.as_str(), "\u{E9}");
        assert_eq!(
            round_trip_string(decoded, &ids, &mut store),
            decoded.clone()
        );
    }

    /// Promise class: durable invariant. MEASURED: safe Bytes primitive
    /// reduction still returns its checked Option/Result constructor after
    /// source takes each primitive's spelling. CLAIMED: this public entry
    /// selects the registered primitive identity rather than mutable globals.
    /// THE GAP: the production evaluator's already-id-keyed call is separate.
    #[test]
    fn elaborated_safe_bytes_reduction_keeps_registered_ids_after_shadowing() {
        for (symbol, args, expected_ctor, expected_value) in [
            (
                "bytes_at",
                vec![EvalVal::Bytes(vec![7]), EvalVal::Int(0)],
                "Some",
                EvalVal::Int(7),
            ),
            (
                "bytes_slice",
                vec![EvalVal::Bytes(vec![7]), EvalVal::Int(0), EvalVal::Int(1)],
                "Some",
                EvalVal::Bytes(vec![7]),
            ),
            (
                "bytes_decode",
                vec![EvalVal::Bytes(b"a".to_vec())],
                "Ok",
                EvalVal::Str("a".into()),
            ),
            (
                "string_to_float",
                vec![EvalVal::Str("2.5".into())],
                "Some",
                EvalVal::Float(2.5),
            ),
            (
                "float_to_string",
                vec![EvalVal::Float(2.5)],
                "Some",
                EvalVal::Str("2.5".into()),
            ),
        ] {
            let mut env = ken_elaborator::ElabEnv::new().expect("base env");
            let original_id = env.globals[symbol];
            let mut store = EvalStore::for_prelude(&env.prelude_env);
            let control = prim_reduce_elaborated(symbol, &args, &env, &mut store);
            let control_id = match control {
                EvalVal::Ctor { id, .. } => id,
                other => panic!("{symbol} control must reduce: {other:?}"),
            };
            let source = format!("const {symbol} : Nat = Zero\n");
            env.elaborate_file(&source)
                .expect("source shadow elaborates");
            assert_ne!(
                env.globals[symbol], original_id,
                "source must displace a binding"
            );
            let value = prim_reduce_elaborated(symbol, &args, &env, &mut store);
            let EvalVal::Ctor { id, args, .. } = value else {
                panic!("{symbol} must reduce after source shadow: {value:?}");
            };
            assert_eq!(id, control_id, "{symbol} must keep the checked constructor");
            assert_eq!(
                id,
                if expected_ctor == "Some" {
                    env.prelude_env.some_id
                } else {
                    env.prelude_env.ok_id
                },
                "{symbol} must return {expected_ctor}"
            );
            assert_eq!(
                args.last(),
                Some(&expected_value),
                "{symbol} result payload"
            );
        }
    }

    #[test]
    fn normalized_list_ingress_value_preserves_string_retraction() {
        let env = ken_elaborator::ElabEnv::new().expect("base env");
        let ids = list_ids(&env);
        let mut store = EvalStore::for_prelude(&env.prelude_env);

        let decomposed = build_list_char("e\u{301}", &ids, EvalVal::Unknown, &mut store);
        let raw = list_char_to_evalval_string(&decomposed, &ids).expect("well-formed List Char");
        let from_list = ken_elaborator::NfcString::new(raw);
        assert_eq!(from_list.as_str(), "\u{E9}");
        assert_eq!(round_trip_string(&from_list, &ids, &mut store), from_list);
    }
}

/// Build a fully-applied constructor without publishing it.
fn make_ctor(id: GlobalId, args: Vec<EvalVal>, store: &mut EvalStore) -> EvalVal {
    if let Some(ids) = store.checked_nat_ids() {
        if id == ids.zero_id || id == ids.suc_id {
            return checked_nat_ctor(ids, id, args);
        }
    }
    ordinary_ctor(id, args)
}

fn ordinary_ctor(id: GlobalId, args: Vec<EvalVal>) -> EvalVal {
    EvalVal::Ctor {
        id,
        args: Fields::new(args),
    }
}

fn checked_nat_ctor(ids: &CheckedNatIds, id: GlobalId, args: Vec<EvalVal>) -> EvalVal {
    if id == ids.zero_id {
        assert!(args.is_empty(), "checked Zero received fields");
        return EvalVal::Nat(NatVal::Small(0));
    }
    assert!(id == ids.suc_id && args.len() == 1, "malformed checked Suc");
    if let [EvalVal::Nat(n)] = args.as_slice() {
        return EvalVal::Nat(n.succ());
    }
    // A successor of a non-ground value still has an observable Suc head.
    ordinary_ctor(id, args)
}

/// Construct a checked Nat from a host magnitude in one step.
impl CheckedNatIds {
    pub fn value(&self, n: u64) -> EvalVal {
        match n.checked_sub(1) {
            None => checked_nat_ctor(self, self.zero_id, vec![]),
            Some(p) => checked_nat_ctor(self, self.suc_id, vec![EvalVal::Nat(NatVal::Small(p))]),
        }
    }
}

/// The one-cell inductive view. Ordinary constructors borrow their fields;
/// binary Nat exposes only Zero or a single binary predecessor.
pub fn ctor_view<'a>(
    value: &'a EvalVal,
    checked_nat: Option<&CheckedNatIds>,
) -> Option<(GlobalId, Cow<'a, [EvalVal]>)> {
    match value {
        EvalVal::Nat(n) => {
            let ids = checked_nat.expect("binary Nat used without checked Nat identity");
            Some(match n.pred() {
                None => (ids.zero_id, Cow::Borrowed(&[])),
                Some(pred) => (ids.suc_id, Cow::Owned(vec![EvalVal::Nat(pred)])),
            })
        }
        EvalVal::Ctor { id, args } => {
            assert!(
                !checked_nat.is_some_and(|ids| {
                    *id == ids.zero_id
                        || (*id == ids.suc_id
                            && !matches!(args.as_slice(), [p] if !matches!(p, EvalVal::Nat(_))))
                }),
                "non-canonical checked Nat constructor in configured evaluator"
            );
            Some((*id, Cow::Borrowed(args.as_slice())))
        }
        _ => None,
    }
}

/// Build a pair without publishing it.
fn make_pair(fst: EvalVal, snd: EvalVal, _store: &mut EvalStore) -> EvalVal {
    EvalVal::Pair {
        fst: PairPart::new(fst),
        snd: PairPart::new(snd),
    }
}

/// Build a closure over the store's shared copy of `body`, for evaluator use
/// only.
fn make_closure(body: &Term, captured: Rc<Env>, store: &mut EvalStore) -> EvalVal {
    let (body, code_id) = store.share_code(body);
    EvalVal::Closure {
        body,
        captured,
        code_id,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Projection {
    Fst,
    Snd,
}

fn project_value(mut val: EvalVal, path: &[Projection]) -> EvalVal {
    for projection in path {
        val = match (projection, val) {
            (Projection::Fst, EvalVal::Pair { fst, .. }) => (*fst).clone(),
            (Projection::Snd, EvalVal::Pair { snd, .. }) => (*snd).clone(),
            (_, EvalVal::Unknown) => return EvalVal::Unknown,
            _ => return EvalVal::Neutral,
        };
    }
    val
}

// A transparent body can also be read through the projection fast path.
// Both that path and ordinary Const unfolding must see the same checked
// erasure; otherwise a collapsed subset pair is projected with stale offsets.
fn erased_transparent_body(
    id: GlobalId,
    body: &Term,
    ty: &Term,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Rc<Term> {
    let env = globals as *const GlobalEnv as usize;
    let scope = store
        .erasure_scope
        .as_mut()
        .filter(|scope| scope.env == env);
    if let Some(cached) = scope.as_ref().and_then(|scope| scope.bodies.get(&id)) {
        return cached.clone();
    }
    let erased = Rc::new(
        ken_elaborator::omega_erasure::erase_for_interpreter(globals, body, ty)
            .unwrap_or_else(|error| panic!("checked Ω erasure failed at {id:?}: {error}")),
    );
    if store.scope_of(globals).is_none() {
        return erased;
    }
    let (erased, _) = store.own_code(erased);
    if let Some(scope) = store.scope_of(globals) {
        scope.bodies.insert(id, erased.clone());
    }
    erased
}

/// The value of `path` into constant `id`, if a value is kept at `path` or at a
/// prefix of it.
fn kept_value(
    id: GlobalId,
    path: &[Projection],
    globals: &GlobalEnv,
    store: &EvalStore,
) -> Option<EvalVal> {
    let env = globals as *const GlobalEnv as usize;
    let scope = store
        .erasure_scope
        .as_ref()
        .filter(|scope| scope.env == env)?;
    let kept = scope.values.get(&(id, store.in_type))?;
    (0..=path.len()).find_map(|used| {
        let value = kept.get(&path[..used])?;
        Some(project_value(value.clone(), &path[used..]))
    })
}

/// Keep a constant's value for later uses of the same kind, if it is finished.
fn keep_value(
    id: GlobalId,
    path: Vec<Projection>,
    value: &EvalVal,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) {
    if matches!(value, EvalVal::Unknown | EvalVal::Neutral) {
        return;
    }
    let env = globals as *const GlobalEnv as usize;
    if let Some(scope) = store
        .erasure_scope
        .as_mut()
        .filter(|scope| scope.env == env)
    {
        scope
            .values
            .entry((id, store.in_type))
            .or_default()
            .insert(path, value.clone());
    }
}

/// A constructor's type with its proofs and refinements erased as its fields'
/// values are. `None` where erasure refuses it.
fn erased_constructor_type(
    constructor: &ken_kernel::ConstructorDecl,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<Rc<Term>> {
    let env = globals as *const GlobalEnv as usize;
    let erase = || {
        ken_elaborator::omega_erasure::erase_constructor_type_for_interpreter(globals, constructor)
            .ok()
            .map(Rc::new)
    };
    match store
        .erasure_scope
        .as_mut()
        .filter(|scope| scope.env == env)
    {
        Some(scope) => scope
            .constructors
            .entry(constructor.id)
            .or_insert_with(erase)
            .clone(),
        None => erase(),
    }
}

/// `constructor` of `family` with its fields' types as their values are stored, or
/// `None` where nothing differs.
fn stored_constructor(
    family: &ken_kernel::env::InductiveDecl,
    constructor: &ken_kernel::ConstructorDecl,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<Rc<ken_kernel::ConstructorDecl>> {
    let read = || {
        ken_elaborator::omega_erasure::stored_constructor_for_interpreter(
            globals,
            family,
            constructor,
        )
        .map(Rc::new)
    };
    match store.scope_of(globals) {
        Some(scope) => scope
            .stored
            .entry(constructor.id)
            .or_insert_with(read)
            .clone(),
        None => read(),
    }
}

fn projection_path_from_var0(term: &Term) -> Option<Vec<Projection>> {
    match term {
        Term::Var(0) => Some(Vec::new()),
        Term::Proj1(inner) => {
            let mut path = projection_path_from_var0(inner)?;
            path.push(Projection::Fst);
            Some(path)
        }
        Term::Proj2(inner) => {
            let mut path = projection_path_from_var0(inner)?;
            path.push(Projection::Snd);
            Some(path)
        }
        Term::Ascript(inner, _) => projection_path_from_var0(inner),
        _ => None,
    }
}

fn projection_accessor_path(
    term: &Term,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<Vec<Projection>> {
    match term {
        Term::Lam(_, body) => {
            let path = projection_path_from_var0(body)?;
            if path.is_empty() {
                None
            } else {
                Some(path)
            }
        }
        Term::Ascript(inner, _) => projection_accessor_path(inner, globals, store),
        Term::Const { id, .. } => match globals.lookup(*id) {
            Some(Decl::Transparent { body, ty, .. }) => {
                let computational = erased_transparent_body(*id, body, ty, globals, store);
                projection_accessor_path(&computational, globals, store)
            }
            _ => None,
        },
        _ => None,
    }
}

// ── ι (eliminator) reduction ──────────────────────────────────────────────────

/// Fire the ι reduct for an eliminator (`42 §3.3`).
///
/// Only the constructor-selected method `methods[k]` is evaluated (branch
/// laziness). All other methods are discarded unevaluated.
///
/// Method application order (matching `iota_reduct` in `ken-kernel`):
///   1. Apply all constructor-specific args (args[m..] where m = params.len()).
///   2. Then apply the IH for each recursive position.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn lift_recursive_value(
    env: &[EvalVal],
    shape: &RecursiveShape,
    value: EvalVal,
    fam: GlobalId,
    level_args: &[Level],
    params: &[Term],
    motive: &Term,
    methods: &[Term],
    support_sort: Option<AllSupportSort>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    run_scoped(
        machine::lift_ctl(
            Rc::new(env.to_vec()),
            shape,
            value,
            fam,
            level_args,
            params,
            motive,
            methods,
            support_sort,
        ),
        globals,
        store,
    )
}

#[cfg(test)]
mod nested_lift_coordinate_tests {
    use super::*;
    use ken_kernel::{declare_inductive, CtorSpec, InductiveSpec};

    fn one_constructor_family(env: &mut GlobalEnv, parameterized: bool) -> GlobalId {
        declare_inductive(env, |_| InductiveSpec {
            level_params: vec![],
            params: if parameterized {
                vec![Term::Type(Level::zero())]
            } else {
                vec![]
            },
            indices: vec![],
            level: Level::zero(),
            constructors: vec![CtorSpec {
                args: if parameterized {
                    vec![Term::var(0)]
                } else {
                    vec![]
                },
                target_indices: vec![],
            }],
        })
        .expect("one-constructor family")
    }

    #[test]
    fn direct_lift_refuses_mismatched_parameterized_host_before_elim() {
        // Promise class: durable invariant. MEASURED: the positive constructor
        // reaches the selected method, while a parameterized foreign host at
        // the same Direct seam becomes Neutral. CLAIMED: a host/family
        // mismatch cannot enter the guest eliminator. THE GAP:
        // the NC14 recursive-Bag witness separately proves that a valid Former
        // recursion does not get mistaken for this mismatch.
        let mut globals = GlobalEnv::new();
        let guest = one_constructor_family(&mut globals, false);
        let foreign = one_constructor_family(&mut globals, true);
        let guest_ctor = globals.inductive(guest).unwrap().constructors[0].id;
        let foreign_ctor = globals.inductive(foreign).unwrap().constructors[0].id;
        let guest_type = Term::indformer(guest, vec![]);
        let motive = Term::lam(guest_type.clone(), guest_type);
        let methods = vec![Term::constructor(guest_ctor, vec![])];
        let shape = RecursiveShape::Direct {
            index_exprs: vec![],
        };
        let mut store = EvalStore::without_checked_nat();

        let positive = lift_recursive_value(
            &[],
            &shape,
            make_ctor(guest_ctor, vec![], &mut store),
            guest,
            &[],
            &[],
            &motive,
            &methods,
            None,
            &globals,
            &mut store,
        );
        assert!(matches!(positive, EvalVal::Ctor { id, .. } if id == guest_ctor));

        let negative = lift_recursive_value(
            &[],
            &shape,
            make_ctor(
                foreign_ctor,
                vec![EvalVal::Unknown, EvalVal::Unknown],
                &mut store,
            ),
            guest,
            &[],
            &[],
            &motive,
            &methods,
            None,
            &globals,
            &mut store,
        );
        assert_eq!(negative, EvalVal::Neutral);
    }

    /// Promise class: durable fail-closed boundary for a lifted witness with
    /// a function-valued predicate; comparing it is not C5 ground equality.
    #[test]
    fn generated_all_support_predicate_stays_noncomparable() {
        let mut elab = ken_elaborator::ElabEnv::new().expect("prelude");
        let guest = one_constructor_family(&mut elab.env, false);
        let guest_ctor = elab.env.inductive(guest).unwrap().constructors[0].id;
        let list_nil = elab.prelude_env.nil_id;
        let list = elab.env.constructor(list_nil).unwrap().0.id;
        assert!(elab
            .env
            .all_support(list, 0, ken_kernel::AllSupportSort::Type)
            .is_some());
        let guest_type = Term::indformer(guest, vec![]);
        let shape = RecursiveShape::Former {
            former: list,
            level_args: vec![],
            arguments: vec![ken_kernel::inductive::RecursiveFormerArgument {
                term: guest_type.clone(),
                shape: Some(Box::new(RecursiveShape::Direct {
                    index_exprs: vec![],
                })),
            }],
        };
        let mut store = EvalStore::without_checked_nat();
        let list_value = make_ctor(
            list_nil,
            vec![EvalVal::IndFormerVal { id: guest }],
            &mut store,
        );
        let motive = Term::lam(guest_type.clone(), guest_type);
        let witness = lift_recursive_value(
            &[],
            &shape,
            list_value,
            guest,
            &[],
            &[],
            &motive,
            &[Term::constructor(guest_ctor, vec![])],
            Some(ken_kernel::AllSupportSort::Type),
            &elab.env,
            &mut store,
        );
        let EvalVal::Ctor { args, .. } = &witness else {
            panic!("expected intrinsic All-support constructor, got {witness:?}");
        };
        assert!(matches!(args.first(), Some(EvalVal::Neutral)));
        assert!(!eq_type_eq(&witness, &witness));
    }
}

/// Peel up to `n` outer `Term::Lam` binders, returning the remaining term. An
/// eliminator method need not bind its whole telescope: one compiled from a
/// nested pattern stops at the field that pattern matches (see
/// [`method_reads`]). So fewer than `n` may come off, and a caller must not
/// take a variable index in the result for a telescope position.
fn peel_lams(mut t: &Term, mut n: usize) -> &Term {
    while n > 0 {
        match t {
            Term::Lam(_, body) => {
                t = body;
                n -= 1;
            }
            _ => break,
        }
    }
    t
}

/// Is `Var(target)` free in `t` (de Bruijn, `target` counted from `t`'s own
/// root)? Mirrors `ken_kernel::subst::shift`'s binder bookkeeping exactly —
/// same one-per-binder cutoff increments — but checks instead of rewriting.
/// [`method_reads`] decides with it whether an IH is handed over at all; a
/// false negative would hand the method `Unknown` for a value it reads, so
/// every binder-introducing variant increments `target`, matching `shift`
/// variant for variant.
fn term_var_free(t: &Term, target: usize) -> bool {
    match t {
        Term::Var(i) => *i == target,
        Term::Pi(a, b) | Term::Sigma(a, b) => {
            term_var_free(a, target) || term_var_free(b, target + 1)
        }
        Term::Lam(a, body) => term_var_free(a, target) || term_var_free(body, target + 1),
        Term::Let { ty, val, body } => {
            term_var_free(ty, target)
                || term_var_free(val, target)
                || term_var_free(body, target + 1)
        }
        Term::App(f, a) => term_var_free(f, target) || term_var_free(a, target),
        Term::Pair(a, b) => term_var_free(a, target) || term_var_free(b, target),
        Term::Proj1(p) | Term::Proj2(p) => term_var_free(p, target),
        Term::Ascript(t2, a) => term_var_free(t2, target) || term_var_free(a, target),
        Term::Eq(a, l, r) => {
            term_var_free(a, target) || term_var_free(l, target) || term_var_free(r, target)
        }
        Term::Refl(t2) => term_var_free(t2, target),
        Term::Cast(a, b, e, t2) => {
            term_var_free(a, target)
                || term_var_free(b, target)
                || term_var_free(e, target)
                || term_var_free(t2, target)
        }
        Term::J(m, d, e) => {
            term_var_free(m, target) || term_var_free(d, target) || term_var_free(e, target)
        }
        Term::Quot(a, r, e) => {
            term_var_free(a, target) || term_var_free(r, target) || term_var_free(e, target)
        }
        Term::QuotClass(t2) => term_var_free(t2, target),
        Term::Trunc(a) => term_var_free(a, target),
        Term::TruncProj(t2) => term_var_free(t2, target),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => {
            term_var_free(motive, target)
                || term_var_free(method, target)
                || term_var_free(respect, target)
                || term_var_free(scrut, target)
        }
        Term::Elim {
            params,
            motive,
            methods,
            indices,
            scrut,
            ..
        } => {
            params.iter().any(|p| term_var_free(p, target))
                || term_var_free(motive, target)
                || methods.iter().any(|m| term_var_free(m, target))
                || indices.iter().any(|i| term_var_free(i, target))
                || term_var_free(scrut, target)
        }
        Term::Absurd(motive, proof) => {
            term_var_free(motive, target) || term_var_free(proof, target)
        }
        Term::Type(_)
        | Term::Omega(_)
        | Term::Const { .. }
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::IntLit(_) => false,
    }
}

/// Whether `method` reads the argument that comes after `skip` others.
///
/// A method compiled from a flat pattern is a run of lambdas over its whole
/// telescope. One compiled from a nested pattern stops early, at a function of
/// the arguments it has not bound yet:
///
/// - a constructor or literal sub-pattern gives an eliminator, which passes
///   them to the arm it selects, after that arm's own fields and IHs;
/// - a tuple or record sub-pattern gives an ascribed function applied to the
///   components, which take the places before them.
///
/// An argument that only one arm reads counts as read, and so does every
/// argument of any other shape. This decides whether the method is given the
/// argument, not whether that is evaluated.
fn method_reads(method: &Term, skip: usize, globals: &GlobalEnv) -> bool {
    match method {
        Term::Lam(_, body) if skip == 0 => term_var_free(body, 0),
        Term::Lam(_, body) => method_reads(body, skip - 1, globals),
        Term::Ascript(inner, _) => method_reads(inner, skip, globals),
        Term::App(function, _) => method_reads(function, skip + 1, globals),
        Term::Elim { fam, methods, .. } => {
            let Some(ind) = globals.inductive(*fam) else {
                return true;
            };
            methods.len() != ind.constructors.len()
                || ind.constructors.iter().zip(methods).any(|(ctor, arm)| {
                    recursive_shapes(globals, ctor, *fam, ind.params.len()).map_or(true, |own| {
                        method_reads(arm, ctor.args.len() + own.len() + skip, globals)
                    })
                })
        }
        _ => true,
    }
}

// ── observational reductions ─────────────────────────────────────────────────

/// `cast_reduce_in` for value-layer tests, with no declarations in scope.
#[cfg(test)]
fn cast_reduce(a_ty: EvalVal, b_ty: EvalVal, eq: EvalVal, val: EvalVal) -> EvalVal {
    let mut store = EvalStore::without_checked_nat();
    cast_reduce_in(a_ty, b_ty, eq, val, &GlobalEnv::new(), &mut store)
}

/// `castReduce A B e a`. An unknown operand gives unknown (`42 §4`). C5
/// regularity: between equal types the value is returned for ANY proof `e`.
/// `Eq` proofs are proof-irrelevant at the value layer (`42 §3.3`, `16 §1.2`),
/// and the kernel's regularity likewise never inspects `e`.
///
/// `cast A B e a` with C6's parameters-only push (`16 §3.2`, inductive
/// case): when `A` and `B` are the same family at agreeing indices and `a` is
/// constructor-headed, the reduct is the constructor re-applied at `B`'s
/// parameters. A field whose type agrees under both parameter lists is
/// unchanged, and one whose types differ only where the value layer cannot
/// compare them is cast (else Unknown, as the kernel is stuck). This is
/// `ken-kernel` `cast_at_inductive`'s no-index-change branch. Parameters are
/// read from `B`, never compared, so a closure parameter is not inspected.
/// Between two function types the cast is pushed through the function, and
/// between two pair types through both parts. Erased types describe erased
/// values: a refined value `(x, proof)` is stored as `x`, and its type arrives
/// here as the type of `x`.
fn cast_reduce_in(
    a_ty: EvalVal,
    b_ty: EvalVal,
    eq: EvalVal,
    val: EvalVal,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    if [&a_ty, &b_ty, &eq, &val]
        .iter()
        .any(|v| matches!(v, EvalVal::Unknown))
    {
        return EvalVal::Unknown;
    }
    if types_equal(&a_ty, &b_ty, globals, store) {
        return val;
    }
    cast_between_unequal(a_ty, b_ty, eq, val, globals, store)
}

/// `cast_reduce_in` after its operands are known and its types were found
/// unequal, so that a caller that has compared them does not compare again.
fn cast_between_unequal(
    a_ty: EvalVal,
    b_ty: EvalVal,
    eq: EvalVal,
    val: EvalVal,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    match (&a_ty, &b_ty) {
        (EvalVal::PiTy { .. }, EvalVal::PiTy { .. }) => {
            cast_push_pi(&a_ty, &b_ty, eq, val, store).unwrap_or(EvalVal::Unknown)
        }
        (EvalVal::SigmaTy { .. }, EvalVal::SigmaTy { .. }) => {
            match cast_push_sigma(&a_ty, &b_ty, &eq, &val, store) {
                Some((env, term)) => eval(&env, &term, globals, store),
                None => EvalVal::Unknown,
            }
        }
        _ => cast_push_params(&a_ty, &b_ty, eq, &val, globals, store).unwrap_or(EvalVal::Unknown),
    }
}

/// `16 §3.2`, function types:
/// `λx. (λy. cast (C1 y) (C2 x) e (f y)) (cast A2 A1 e x)`, as an ordinary
/// closure over the endpoints' values. `y` binds the argument's cast so that it
/// runs once per application. An argument cast that is stuck reaches `f` as
/// Unknown, so a function that ignores its argument still returns.
fn cast_push_pi(
    a_ty: &EvalVal,
    b_ty: &EvalVal,
    eq: EvalVal,
    f: EvalVal,
    store: &mut EvalStore,
) -> Option<EvalVal> {
    let (
        EvalVal::PiTy {
            dom: a1,
            cod: c1,
            env: e1,
        },
        EvalVal::PiTy {
            dom: a2,
            cod: c2,
            env: e2,
        },
    ) = (a_ty, b_ty)
    else {
        return None;
    };
    let c1 = make_closure(c1, e1.clone(), store);
    let c2 = make_closure(c2, e2.clone(), store);
    let var = |i| Box::new(Term::var(i));
    // Under x: A1 6, A2 5, C1 4, C2 3, f 2, e 1, x 0. Under x, y: one more, y 0.
    let back = Term::Cast(var(5), var(6), var(1), var(0));
    let result = Term::Cast(
        Box::new(Term::app(Term::var(5), Term::var(0))),
        Box::new(Term::app(Term::var(4), Term::var(1))),
        var(2),
        Box::new(Term::app(Term::var(3), Term::var(0))),
    );
    let body = Term::app(Term::lam(Term::var(6), result), back);
    let captured = vec![(**a1).clone(), (**a2).clone(), c1, c2, f, eq];
    Some(make_closure(&body, Rc::new(captured), store))
}

/// `16 §3.2`, pair types:
/// `let m = cast A1 A2 e x in (m, cast (C1 x) (C2 m) e y)`, as a term and its
/// environment for the evaluator loop, so that nested pairs take no native
/// stack. `None` unless both are pair types and the value is a pair.
fn cast_push_sigma(
    a_ty: &EvalVal,
    b_ty: &EvalVal,
    eq: &EvalVal,
    val: &EvalVal,
    store: &mut EvalStore,
) -> Option<(Env, Term)> {
    let (
        EvalVal::SigmaTy {
            dom: a1,
            cod: c1,
            env: e1,
        },
        EvalVal::SigmaTy {
            dom: a2,
            cod: c2,
            env: e2,
        },
        EvalVal::Pair { fst, snd },
    ) = (a_ty, b_ty, val)
    else {
        return None;
    };
    let c1 = make_closure(c1, e1.clone(), store);
    let c2 = make_closure(c2, e2.clone(), store);
    let var = |i| Box::new(Term::var(i));
    // A1 6, A2 5, C1 4, C2 3, e 2, x 1, y 0. Under m: one more, m 0.
    let second = Term::Cast(
        Box::new(Term::app(Term::var(5), Term::var(2))),
        Box::new(Term::app(Term::var(4), Term::var(0))),
        var(3),
        var(1),
    );
    let term = Term::Let {
        ty: var(5),
        val: Box::new(Term::Cast(var(6), var(5), var(2), var(1))),
        body: Box::new(Term::pair(Term::var(0), second)),
    };
    let env = vec![
        (**a1).clone(),
        (**a2).clone(),
        c1,
        c2,
        eq.clone(),
        (**fst).clone(),
        (**snd).clone(),
    ];
    Some((env, term))
}

fn cast_push_params(
    a_ty: &EvalVal,
    b_ty: &EvalVal,
    eq: EvalVal,
    val: &EvalVal,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<EvalVal> {
    let (
        EvalVal::IndTypeApp {
            id: family,
            args: source,
        },
        EvalVal::IndTypeApp {
            id: target_family,
            args: target,
        },
    ) = (a_ty, b_ty)
    else {
        return None;
    };
    let ind = globals.inductive(*family)?;
    let m = ind.params.len();
    if family != target_family || source.len() != target.len() || source.len() < m {
        return None;
    }
    if !source[m..]
        .iter()
        .zip(target[m..].iter())
        .all(|(i, j)| types_equal(i, j, globals, store))
    {
        return None;
    }
    if !source[..m]
        .iter()
        .zip(target[..m].iter())
        .all(|(p, q)| values_agree(p, q, true))
    {
        return None;
    }
    let (ctor, args) = ctor_view(val, store.checked_nat_ids())?;
    let (owner, k) = globals.constructor(ctor)?;
    if owner.id != *family || args.len() != m + owner.constructors[k].args.len() {
        return None;
    }
    let erased = erased_constructor_type(&owner.constructors[k], globals, store)?;
    let mut telescope = &*erased;
    for _ in 0..m {
        let Term::Pi(_, rest) = telescope else {
            return None;
        };
        telescope = rest;
    }
    let fields = &args[m..];
    let mut source_env: Env = source[..m].to_vec();
    let mut target_env: Env = target[..m].to_vec();
    for field in fields {
        let Term::Pi(field_ty, rest) = telescope else {
            return None;
        };
        telescope = rest;
        let from = eval_type(&source_env, field_ty, globals, store);
        let to = eval_type(&target_env, field_ty, globals, store);
        // A stuck value may have lost the terms it is stuck on, and the field's
        // type still has them.
        let equal = types_equal(&from, &to, globals, store)
            || ((is_stuck(&from) || is_stuck(&to)) && {
                let written = Rc::new((**field_ty).clone());
                let source = WrittenType::new(written.clone(), source_env.clone());
                let target = WrittenType::new(written, target_env.clone());
                stuck_types_equal(source, target, globals, store)
            });
        let moved = if equal {
            field.clone()
        } else if !values_agree(&from, &to, true)
            // A plain difference stays stuck, as in the kernel. A field that
            // holds the family again, directly or inside another type, would
            // recurse here once per cell; a function's cast waits for its call.
            || (!matches!(**field_ty, Term::Pi(..))
                && ken_kernel::inductive::occurs(*family, field_ty))
        {
            return None;
        } else {
            cast_between_unequal(from, to, eq.clone(), field.clone(), globals, store)
        };
        if matches!(moved, EvalVal::Unknown) {
            return None;
        }
        source_env.push(field.clone());
        target_env.push(moved);
    }
    // What is left is the family applied to its parameters, then its indices.
    let mut indices = Vec::new();
    while let Term::App(head, index) = telescope {
        indices.push(&**index);
        telescope = head;
    }
    indices.reverse();
    for (index, expected) in indices.iter().skip(m).zip(target[m..].iter()) {
        let made = eval_type(&target_env, index, globals, store);
        if !types_equal(&made, expected, globals, store) {
            return None;
        }
    }
    let mut rebuilt = target[..m].to_vec();
    rebuilt.extend(target_env.drain(m..));
    Some(make_ctor(ctor, rebuilt, store))
}

/// `eqReduce A a b` — Eq-by-type (`16 §2.2`, C2–C4).
///
/// For same-head inductive constructors → conjunction of field equalities
/// (trivially `Top` for 0-field constructors like `true`/`false`).
/// Different constructors → `Bottom`. Types in Ω, proof-irrelevant at value
/// layer — the value IS the proposition type (`42 §3.3`, `16 §1.2`).
///
/// The exact form for multi-field same-ctor is `(oracle)`; we return `Unknown`
/// for that and for Π/Ω cases (C2/C3 are oracle-grounded, not locked here).
fn eq_reduce(
    a_ty: EvalVal,
    lhs: EvalVal,
    rhs: EvalVal,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    // Unknown operands propagate strictly.
    if matches!(a_ty, EvalVal::Unknown)
        || matches!(lhs, EvalVal::Unknown)
        || matches!(rhs, EvalVal::Unknown)
    {
        return EvalVal::Unknown;
    }

    // A checked quotient stores R but erases its Ω proof. Two canonical
    // classes reduce to R a b; a non-class endpoint is neutral. Never feed
    // synthetic class constructors to the ordinary inductive Eq branch.
    if let EvalVal::QuotTy { relation, .. } = a_ty {
        return match (lhs, rhs) {
            (
                EvalVal::Ctor {
                    id: x_id, args: x, ..
                },
                EvalVal::Ctor {
                    id: y_id, args: y, ..
                },
            ) if x_id == GlobalId(QUOT_CLASS_TYPE_ID)
                && y_id == GlobalId(QUOT_CLASS_TYPE_ID)
                && x.len() == 1
                && y.len() == 1 =>
            {
                let first = apply((*relation).clone(), x[0].clone(), globals, store);
                apply(first, y[0].clone(), globals, store)
            }
            _ => EvalVal::Neutral,
        };
    }
    if matches!(&lhs, EvalVal::Ctor { id, .. } if *id == GlobalId(QUOT_CLASS_TYPE_ID))
        || matches!(&rhs, EvalVal::Ctor { id, .. } if *id == GlobalId(QUOT_CLASS_TYPE_ID))
    {
        return EvalVal::Neutral;
    }

    // C4: Eq at an inductive type, same constructor (0-field → Top), diff → Bottom.
    // Both are represented as opaque IndFormerVal pointing to the prelude constants.
    if let (Some((l_id, l_args)), Some((r_id, _))) = (
        ctor_view(&lhs, store.checked_nat_ids()),
        ctor_view(&rhs, store.checked_nat_ids()),
    ) {
        if l_id == r_id {
            if l_args.is_empty() {
                // 0-field same-ctor: trivially equal proposition → Top.
                return EvalVal::IndFormerVal {
                    id: globals.top_id(),
                };
            }
            // Multi-field same-ctor: (oracle), not locked for G1.
            return EvalVal::Unknown;
        } else {
            // Different constructors → Bottom proposition.
            return EvalVal::IndFormerVal {
                id: globals.bottom_id(),
            };
        }
    }

    EvalVal::Unknown
}

#[cfg(test)]
thread_local! {
    /// Pairs of values or terms that `types_equal` compared, in either reading.
    static COMPARED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Structural value equality (not alpha-eq of closed terms). Used both for
/// C5 type endpoints and for J-beta's checked, erased equation endpoints
/// (`15 §4`). Pair components compare structurally; closures fail closed.
fn eq_type_eq(a: &EvalVal, b: &EvalVal) -> bool {
    values_agree(a, b, false)
}

/// Structural agreement in which a pair of function values, or of function or
/// pair types with agreeing domains, is not refuted: the value layer can
/// neither confirm nor deny it (`42 §1`), so a checked cast's typing is the only
/// evidence. Every other position must still agree.
fn values_agree(a: &EvalVal, b: &EvalVal, up_to_closures: bool) -> bool {
    // Pairs still to compare. Compound values push their components, so a
    // long constructor spine is walked on the heap, not the native stack.
    let mut work = vec![(a, b)];
    // Operands are shared (`add_int r r`), so a plain walk can take 2^n steps.
    let mut met = std::collections::HashSet::new();
    while let Some((a, b)) = work.pop() {
        #[cfg(test)]
        COMPARED.with(|count| count.set(count.get() + 1));
        let agree = match (a, b) {
            // The same operation on equal operands. An operand without a value
            // agrees with nothing, so to be stuck is no agreement.
            (EvalVal::StuckPrim { id: ia, args: aa }, EvalVal::StuckPrim { id: ib, args: ba }) => {
                if met.insert((Fields::as_ptr(aa), Fields::as_ptr(ba))) {
                    work.extend(aa.iter().zip(ba.iter()));
                }
                ia == ib && aa.len() == ba.len()
            }
            // The same branches mention the same captured values, so the parts
            // stand in the same order.
            (
                EvalVal::StuckMatch {
                    fam: fa,
                    methods: ma,
                    parts: pa,
                },
                EvalVal::StuckMatch {
                    fam: fb,
                    methods: mb,
                    parts: pb,
                },
            ) => {
                if met.insert((Fields::as_ptr(pa), Fields::as_ptr(pb))) {
                    work.extend(pa.iter().zip(pb.iter()));
                }
                fa == fb && pa.len() == pb.len() && same_branches(ma, mb)
            }
            (EvalVal::TypeUniverse(la), EvalVal::TypeUniverse(lb)) => la.equiv(lb),
            (EvalVal::OmegaUniverse(la), EvalVal::OmegaUniverse(lb)) => la.equiv(lb),
            (EvalVal::IndFormerVal { id: ia }, EvalVal::IndFormerVal { id: ib }) => ia == ib,
            (
                EvalVal::QuotTy {
                    carrier: a,
                    relation: r,
                },
                EvalVal::QuotTy {
                    carrier: b,
                    relation: s,
                },
            ) => {
                work.push((a, b));
                match (&**r, &**s) {
                    // As two codomains are.
                    (
                        EvalVal::Closure {
                            body: x,
                            captured: xs,
                            ..
                        },
                        EvalVal::Closure {
                            body: y,
                            captured: ys,
                            ..
                        },
                    ) => up_to_closures || push_mentioned_captures(x, xs, y, ys, &mut work),
                    (r, s) => {
                        work.push((r, s));
                        true
                    }
                }
            }
            (
                EvalVal::OpaquePrimType { id: ia, args: aa },
                EvalVal::OpaquePrimType { id: ib, args: ba },
            ) => {
                work.extend(aa.iter().zip(ba.iter()));
                ia == ib && aa.len() == ba.len()
            }
            (EvalVal::Int(x), EvalVal::Int(y)) => x == y,
            (EvalVal::BigInt(x), EvalVal::BigInt(y)) => x == y,
            (EvalVal::Int(x), EvalVal::BigInt(y)) => BigInt::from(*x) == *y,
            (EvalVal::BigInt(x), EvalVal::Int(y)) => *x == BigInt::from(*y),
            (EvalVal::Bytes(x), EvalVal::Bytes(y)) => x == y,
            (EvalVal::Nat(x), EvalVal::Nat(y)) => x == y,
            (EvalVal::Str(x), EvalVal::Str(y)) => x == y,
            // IEEE `==` is neither reflexive on NaN nor sound for signed zero.
            // Distinct bit patterns are distinct literal identities for C5.
            (EvalVal::Float(x), EvalVal::Float(y)) => x.to_bits() == y.to_bits(),
            (EvalVal::Float32(x), EvalVal::Float32(y)) => x.to_bits() == y.to_bits(),
            (
                EvalVal::IndTypeApp { id: ia, args: aa },
                EvalVal::IndTypeApp { id: ib, args: ba },
            ) => {
                work.extend(aa.iter().zip(ba.iter()));
                ia == ib && aa.len() == ba.len()
            }
            (
                EvalVal::Pair {
                    fst: af, snd: asnd, ..
                },
                EvalVal::Pair {
                    fst: bf, snd: bsnd, ..
                },
            ) => {
                work.push((&**af, &**bf));
                work.push((&**asnd, &**bsnd));
                true
            }
            (
                EvalVal::SigmaTy {
                    dom: ad,
                    cod: ac,
                    env: ae,
                },
                EvalVal::SigmaTy {
                    dom: bd,
                    cod: bc,
                    env: be,
                },
            )
            | (
                EvalVal::PiTy {
                    dom: ad,
                    cod: ac,
                    env: ae,
                },
                EvalVal::PiTy {
                    dom: bd,
                    cod: bc,
                    env: be,
                },
            ) => {
                work.push((&**ad, &**bd));
                up_to_closures || push_mentioned_captures(ac, ae, bc, be, &mut work)
            }
            (
                EvalVal::Ctor {
                    id: a, args: aa, ..
                },
                EvalVal::Ctor {
                    id: b, args: ba, ..
                },
            ) => {
                work.extend(aa.iter().zip(ba.iter()));
                a == b && aa.len() == ba.len()
            }
            // A function pair is never compared (`42 §1`), whichever values
            // represent the two functions. Only the parameters-only push asks
            // whether the value layer can refute agreement, and for functions it
            // cannot.
            (a, b) if is_function_value(a) && is_function_value(b) => up_to_closures,
            _ => false,
        };
        if !agree {
            return false;
        }
    }
    true
}

/// Two matches have the same branches. In one store the addresses decide.
fn same_branches(a: &[Rc<Term>], b: &[Rc<Term>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| Rc::ptr_eq(x, y) || x == y)
}

/// Two codomains under one binder are the same term, and every captured value
/// that the term mentions is queued to be compared. The others cannot matter.
fn push_mentioned_captures<'a>(
    a: &Term,
    a_env: &'a [EvalVal],
    b: &Term,
    b_env: &'a [EvalVal],
    work: &mut Vec<(&'a EvalVal, &'a EvalVal)>,
) -> bool {
    if a != b {
        return false;
    }
    // Index 0 is the binder; index i + 1 is the i-th capture from the end.
    let longest = a_env.len().max(b_env.len());
    for i in (0..longest).filter(|i| term_var_free(a, i + 1)) {
        match (a_env.iter().rev().nth(i), b_env.iter().rev().nth(i)) {
            (Some(x), Some(y)) => work.push((x, y)),
            _ => return false,
        }
    }
    true
}

/// Whether two types, or two indices, are equal, so that a cast between them
/// returns its value unchanged (C5, `16 §3.2`).
///
/// Two readings, either of which suffices. They are tried once each, here and
/// not at every level, so the work is their sum and not a product per level.
/// The first compares the types as written and evaluates nothing. The second
/// compares what they evaluate to.
fn types_equal(a: &EvalVal, b: &EvalVal, globals: &GlobalEnv, store: &mut EvalStore) -> bool {
    if eq_type_eq(a, b) {
        return true;
    }
    compare_types(vec![(a.clone(), b.clone())], globals, store)
}

/// Whether two types are equal as they are written, for a caller that found the
/// value of one of them stuck.
fn stuck_types_equal(
    a: WrittenType<'_>,
    b: WrittenType<'_>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> bool {
    let held = store.placeholders;
    let outside = std::mem::replace(&mut store.in_type, true);
    let mut work = Vec::new();
    let equal = push_type_values(a, b, &mut work, globals, store)
        && types_equal_by_value(work, globals, store);
    store.in_type = outside;
    store.placeholders = held;
    equal
}

fn compare_types(
    work: Vec<(EvalVal, EvalVal)>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> bool {
    let held = store.placeholders;
    let outside = std::mem::replace(&mut store.in_type, true);
    let equal = types_equal_by_value(work, globals, store);
    store.in_type = outside;
    store.placeholders = held;
    equal
}

fn new_placeholder(store: &mut EvalStore) -> EvalVal {
    let id = GlobalId(FIRST_PLACEHOLDER_ID - store.placeholders);
    store.placeholders += 1;
    EvalVal::IndFormerVal { id }
}

/// Compare two function types, or two pair types, by evaluating both codomains
/// at one shared argument that nothing is known about. What holds there holds
/// at every argument. No function value is ever compared (`42 §1`).
///
/// The argument is a placeholder: a type former that no declaration has. No
/// evaluation step can inspect one, so a match on it is stuck, and applying it
/// records the arguments. Each binder has its own, or `(a : A) × (b : A) × F a`
/// would equal the same type ending in `F b`.
///
/// Two second parts that are both written as pair types, or both as function
/// types, are compared part by part before they are evaluated. Where any other
/// evaluation is stuck, both sides must apply the same named function, type or
/// constructor, and their arguments are compared one by one in the same way.
/// Anything else is unequal.
fn types_equal_by_value(
    mut work: Vec<(EvalVal, EvalVal)>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> bool {
    while let Some((a, b)) = work.pop() {
        #[cfg(test)]
        COMPARED.with(|count| count.set(count.get() + 1));
        let args = match (&a, &b) {
            (
                EvalVal::SigmaTy {
                    dom: ad,
                    cod: ac,
                    env: ae,
                },
                EvalVal::SigmaTy {
                    dom: bd,
                    cod: bc,
                    env: be,
                },
            )
            | (
                EvalVal::PiTy {
                    dom: ad,
                    cod: ac,
                    env: ae,
                },
                EvalVal::PiTy {
                    dom: bd,
                    cod: bc,
                    env: be,
                },
            ) => {
                work.push(((**ad).clone(), (**bd).clone()));
                let placeholder = new_placeholder(store);
                let left = WrittenType::new(ac.clone(), env_extend(ae, placeholder.clone()));
                let right = WrittenType::new(bc.clone(), env_extend(be, placeholder));
                if !push_type_values(left, right, &mut work, globals, store) {
                    return false;
                }
                continue;
            }
            (
                EvalVal::IndTypeApp { id: ia, args: aa },
                EvalVal::IndTypeApp { id: ib, args: ba },
            )
            | (
                EvalVal::OpaquePrimType { id: ia, args: aa },
                EvalVal::OpaquePrimType { id: ib, args: ba },
            ) if ia == ib && aa.len() == ba.len() => aa.iter().zip(ba.iter()),
            (EvalVal::Ctor { id: ia, args: aa }, EvalVal::Ctor { id: ib, args: ba })
                if ia == ib && aa.len() == ba.len() =>
            {
                aa.iter().zip(ba.iter())
            }
            (EvalVal::Pair { fst: af, snd: asnd }, EvalVal::Pair { fst: bf, snd: bsnd }) => {
                work.push(((**af).clone(), (**bf).clone()));
                work.push(((**asnd).clone(), (**bsnd).clone()));
                continue;
            }
            (a, b) => {
                if !eq_type_eq(a, b) {
                    return false;
                }
                continue;
            }
        };
        work.extend(args.map(|(x, y)| (x.clone(), y.clone())));
    }
    true
}

/// Queue the values of two types, or of their parts where a value is stuck.
/// False where they cannot be compared.
fn push_type_values<'a>(
    a: WrittenType<'a>,
    b: WrittenType<'a>,
    work: &mut Vec<(EvalVal, EvalVal)>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> bool {
    // Then every pair below is read in one environment too: a binder's two
    // sides get the same placeholder.
    let one_environment = a.same_environment(&b);
    let mut terms = vec![(a, b)];
    while let Some((a, b)) = terms.pop() {
        #[cfg(test)]
        COMPARED.with(|count| count.set(count.get() + 1));
        if let (Some((ad, ac)), Some((bd, bc))) = (a.binder_parts(), b.binder_parts()) {
            if a.is_pair_type() != b.is_pair_type() {
                return false;
            }
            let placeholder = new_placeholder(store);
            terms.push((ad, bd));
            terms.push((ac.under(placeholder.clone()), bc.under(placeholder)));
            continue;
        }
        let x = a.value(globals, store);
        let y = b.value(globals, store);
        if !is_stuck(&x) && !is_stuck(&y) {
            work.push((x, y));
            continue;
        }
        if eq_type_eq(&x, &y) {
            continue;
        }
        if one_environment && a.same_term(&b) {
            continue;
        }
        let ((f, xs), (g, ys)) = (a.named_spine(), b.named_spine());
        if f.is_none() || f != g || xs.len() != ys.len() {
            return false;
        }
        terms.extend(xs.into_iter().zip(ys));
    }
    true
}

/// The captured values that a term under one binder mentions.
fn mentioned_captures<'a>(
    term: &'a Term,
    env: &'a [EvalVal],
) -> impl Iterator<Item = &'a EvalVal> {
    env.iter()
        .rev()
        .enumerate()
        .filter(|(i, _)| term_var_free(term, i + 1))
        .map(|(_, captured)| captured)
}

/// Some part that a comparison would read is stuck: a component, or a captured
/// value that a codomain mentions.
fn is_stuck(value: &EvalVal) -> bool {
    let mut work = vec![value];
    while let Some(value) = work.pop() {
        match value {
            EvalVal::Neutral | EvalVal::Unknown => return true,
            value if is_kept_stuck(value) => return true,
            EvalVal::IndTypeApp { args, .. } | EvalVal::OpaquePrimType { args, .. } => {
                work.extend(args.iter())
            }
            EvalVal::Ctor { args, .. } => work.extend(args.iter()),
            EvalVal::Pair { fst, snd } => work.extend([&**fst, &**snd]),
            EvalVal::SigmaTy { dom, cod, env } | EvalVal::PiTy { dom, cod, env } => {
                work.push(dom);
                work.extend(mentioned_captures(cod, env));
            }
            EvalVal::QuotTy { carrier, relation } => {
                work.push(carrier);
                match &**relation {
                    EvalVal::Closure { body, captured, .. } => {
                        work.extend(mentioned_captures(body, captured))
                    }
                    relation => work.push(relation),
                }
            }
            _ => {}
        }
    }
    false
}

/// A value that only application can observe: a closure, an unsaturated
/// constructor or primitive, or an unsaturated W-style IH.
fn is_function_value(value: &EvalVal) -> bool {
    match value {
        EvalVal::Closure { .. } => true,
        EvalVal::CtorPending { args, need, .. } => args.len() < *need,
        EvalVal::IhClosure { applied, field, .. } => applied.len() < field.nb,
        _ => false,
    }
}

/// `J` (`15 §4`): checked erasure left the equation, not its Ω proof.
/// A statically regular transport returns the base without evaluating its
/// erased endpoints. Otherwise compare only the closed endpoint values,
/// never the motive (which can contain closures); unequal endpoints transport
/// through existing C5. A raw, unlowered J stays neutral.
///
/// Out of line on purpose: its locals must not enlarge every recursive
/// `eval_in_erasure_scope` frame (cc7_argparse_acceptance overflowed).
#[inline(never)]
fn eval_j(
    env: &[EvalVal],
    motive: &Term,
    base: &Term,
    evidence: &Term,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    match evidence {
        Term::Eq(_, lhs, rhs) if j_transport_is_statically_regular(motive, lhs, rhs) => {
            eval(env, base, globals, store)
        }
        Term::Eq(_, lhs, rhs) => eval_j_by_endpoints(env, motive, base, lhs, rhs, globals, store),
        _ => EvalVal::Neutral,
    }
}

/// C5 regularity decided by the terms alone. The transport's source and
/// target types are the motive applied to each endpoint; they are the same
/// term in the same environment when the endpoints are the same term, or when
/// the motive's body never mentions its index. Then `castReduce A A e a`
/// returns the base for any evidence, as the kernel's J-cast does, so neither
/// endpoint nor the motive is evaluated (`42 §3.2`: the endpoints belong to the
/// erased proof's type).
fn j_transport_is_statically_regular(motive: &Term, lhs: &Term, rhs: &Term) -> bool {
    let mut motive = motive;
    while let Term::Ascript(inner, _) = motive {
        motive = inner;
    }
    lhs == rhs
        || matches!(motive, Term::Lam(_, inner)
            if matches!(inner.as_ref(), Term::Lam(_, body) if !term_var_free(body, 1)))
}

/// A motive that mentions its index at endpoints that differ as terms: the
/// transport's types depend on the endpoint values, so evaluate both and
/// return the base only when C5 regularity holds; otherwise fail closed.
///
/// The endpoints belong to the proof's type, so they are evaluated as types
/// are: a division by zero in one is stuck. Two stuck endpoints agree by value
/// where they apply the same primitives to equal operands, or else as written.
#[inline(never)]
fn eval_j_by_endpoints(
    env: &[EvalVal],
    motive: &Term,
    base: &Term,
    lhs: &Term,
    rhs: &Term,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    let a = eval_type(env, lhs, globals, store);
    let b = eval_type(env, rhs, globals, store);
    if matches!(a, EvalVal::Unknown) || matches!(b, EvalVal::Unknown) {
        return EvalVal::Unknown;
    }
    let equal = eq_type_eq(&a, &b)
        || ((is_stuck(&a) || is_stuck(&b)) && {
            let [a, b] = [lhs, rhs].map(|side| Rc::new(side.clone()));
            let (a, b) = WrittenType::pair(a, b, env.to_vec());
            stuck_types_equal(a, b, globals, store)
        });
    if equal {
        return eval(env, base, globals, store);
    }
    let outside = std::mem::replace(&mut store.in_type, true);
    let tt = eval(
        env,
        &Term::const_(globals.tt_id(), Vec::new()),
        globals,
        store,
    );
    let family = eval(env, motive, globals, store);
    let source = apply(
        apply(family.clone(), a, globals, store),
        tt.clone(),
        globals,
        store,
    );
    let target = apply(apply(family, b, globals, store), tt.clone(), globals, store);
    store.in_type = outside;
    let payload = eval(env, base, globals, store);
    cast_reduce_in(source, target, tt, payload, globals, store)
}

#[cfg(test)]
mod ds5b_cast_regular_tests {
    use super::*;

    fn vector_at(index: EvalVal) -> EvalVal {
        EvalVal::IndTypeApp {
            id: GlobalId(503),
            args: Rc::new(vec![EvalVal::IndFormerVal { id: GlobalId(17) }, index]),
        }
    }

    fn zero() -> EvalVal {
        EvalVal::Ctor {
            id: GlobalId(18),
            args: Fields::new(vec![]),
        }
    }

    fn suc(index: EvalVal) -> EvalVal {
        EvalVal::Ctor {
            id: GlobalId(19),
            args: Fields::new(vec![index]),
        }
    }

    // MEASURED: the same canonical applied type carries its value through a
    // Neutral proof. CLAIMED: C5 is proof-irrelevant at equal endpoints.
    // THE GAP: independent elaboration checks the proof's well-typedness;
    // this private reduction test checks only the value-layer boundary.
    // Promise class: durable invariant, for every valid equality proof.
    #[test]
    fn equal_inductive_type_app_cast_ignores_neutral_proof() {
        let ty = vector_at(suc(zero()));
        let value = EvalVal::Int(47);
        assert_eq!(
            cast_reduce(ty.clone(), ty, EvalVal::Neutral, value.clone()),
            value
        );
    }

    // MEASURED: changing one index constructor at fixed family and parameter
    // returns Unknown. CLAIMED: unequal types cannot pass C5. THE GAP: this
    // is value equality, not a kernel proof of non-convertibility.
    // Promise class: durable invariant.
    #[test]
    fn distinct_inductive_type_app_indices_do_not_cast() {
        assert_eq!(
            cast_reduce(
                vector_at(zero()),
                vector_at(suc(zero())),
                EvalVal::Neutral,
                EvalVal::Int(47)
            ),
            EvalVal::Unknown
        );
    }

    // MEASURED: a Neutral index cannot establish canonical type equality.
    // CLAIMED: open indices fail closed. THE GAP: this deliberately does not
    // choose a structural C6 reduction for unequal or unknown indices.
    // Promise class: durable invariant.
    #[test]
    fn neutral_inductive_type_app_index_does_not_cast() {
        let ty = vector_at(EvalVal::Neutral);
        assert_eq!(
            cast_reduce(ty.clone(), ty, EvalVal::Neutral, EvalVal::Int(47)),
            EvalVal::Unknown
        );
    }

    // MEASURED: an Unknown proof prevents the equal-endpoint C5 reduction.
    // CLAIMED: open-hole residues propagate even across regularity.
    // THE GAP: the direct unit fixture asserts only the value-layer guard.
    // Promise class: durable invariant.
    #[test]
    fn unknown_proof_blocks_equal_inductive_type_app_cast() {
        let ty = vector_at(suc(zero()));
        assert_eq!(
            cast_reduce(ty.clone(), ty, EvalVal::Unknown, EvalVal::Int(47)),
            EvalVal::Unknown
        );
    }

    // Promise class: durable invariant. MEASURED: a cast between two pair or
    // function types whose codomain is `Vec A x`-shaped, `A` and `x` captured,
    // returns its value when the types agree, and refuses when the domain, the
    // codomain, or either mentioned capture changes. Changing a capture that
    // the codomain does not mention, or adding one, does not block it.
    // CLAIMED: the comparison reads exactly what the types say. THE GAP: these
    // are synthetic types; `rt_interp_pair_type_agreement` has checked ones.
    #[test]
    fn binder_type_cast_requires_matching_domain_codomain_and_mentioned_captures() {
        let opaque = |id| EvalVal::OpaquePrimType {
            id: GlobalId(id),
            args: Rc::new(vec![]),
        };
        // Under the binder 0: the last capture is 1, the first of three is 3.
        let applied = |first, second| {
            let head = Term::app(Term::indformer(GlobalId(503), vec![]), Term::var(first));
            Term::app(head, Term::var(second))
        };
        let captured = |a, unmentioned, b| [a, unmentioned, b].map(EvalVal::Int).to_vec();
        let pair = |dom_id, cod, env| EvalVal::SigmaTy {
            dom: Rc::new(opaque(dom_id)),
            cod: Rc::new(cod),
            env: Rc::new(env),
        };
        let function = |dom_id, cod, env| EvalVal::PiTy {
            dom: Rc::new(opaque(dom_id)),
            cod: Rc::new(cod),
            env: Rc::new(env),
        };
        let payload = EvalVal::Int(47);
        let formers: [&dyn Fn(u32, Term, Env) -> EvalVal; 2] = [&pair, &function];
        for (former, name) in formers.into_iter().zip(["pair", "function"]) {
            let source = former(17, applied(3, 1), captured(1, 2, 3));
            let cast = |target| {
                let value = payload.clone();
                cast_reduce(source.clone(), target, EvalVal::Neutral, value)
            };
            let longer = [vec![EvalVal::Int(9)], captured(1, 2, 3)].concat();
            for (case, target) in [
                ("same", former(17, applied(3, 1), captured(1, 2, 3))),
                ("unmentioned", former(17, applied(3, 1), captured(1, 9, 3))),
                ("longer environment", former(17, applied(3, 1), longer)),
            ] {
                assert_eq!(cast(target), payload, "{name}: {case}");
            }
            for (case, target) in [
                ("domain", former(18, applied(3, 1), captured(1, 2, 3))),
                ("codomain", former(17, applied(3, 2), captured(1, 2, 3))),
                ("binder", former(17, applied(3, 0), captured(1, 2, 3))),
                ("first", former(17, applied(3, 1), captured(9, 2, 3))),
                ("last", former(17, applied(3, 1), captured(1, 2, 9))),
            ] {
                let refused = match cast(target) {
                    EvalVal::Unknown => true,
                    // A function's cast waits for its call.
                    EvalVal::Closure { .. } => name == "function",
                    _ => false,
                };
                assert!(refused, "{name}: {case} mismatch must not agree");
            }
        }
    }

    // Promise class: durable invariant (AC-3). MEASURED: how many pairs of
    // values or terms one comparison of two left-nested pair types looks at,
    // at depths 4, 8 and 16, for types equal as written, equal only by value,
    // and different, in each case at the innermost level. Doubling the added
    // depth doubles the added count. CLAIMED: the work is linear in the depth,
    // in both readings together; comparing the inner type once more as a
    // capture would double it per level. THE GAP: a type that mentions its
    // parameter twice is itself twice as large per level.
    #[test]
    fn comparing_nested_pair_types_is_linear_in_the_depth() {
        let former = || Term::indformer(GlobalId(503), vec![]);
        let opaque = EvalVal::IndFormerVal { id: GlobalId(17) };
        let pair = |dom, cod, inner| EvalVal::SigmaTy {
            dom: Rc::new(dom),
            cod: Rc::new(cod),
            env: Rc::new(vec![EvalVal::Int(0), inner]),
        };
        // `fn P (u : Nat) (a : Type) : Type = (h : a) × V`, applied `depth`
        // times to `(h : W) × V k`, whose second part is `innermost`.
        let nested = |depth: usize, innermost: Term, k| {
            let applied = Term::app(former(), innermost);
            let base = pair(opaque.clone(), applied, EvalVal::Int(k));
            (0..depth).fold(base, |ty, _| pair(ty.clone(), former(), ty))
        };
        let literal = |n: i64| Term::IntLit(BigInt::from(n));
        let count = |depth, right: &(Term, i64), equal| {
            let left = nested(depth, Term::var(1), 1);
            let right = nested(depth, right.0.clone(), right.1);
            let mut store = EvalStore::without_checked_nat();
            COMPARED.with(|count| count.set(0));
            let found = types_equal(&left, &right, &GlobalEnv::new(), &mut store);
            assert_eq!(found, equal, "depth {depth}");
            COMPARED.with(|count| count.get())
        };
        for (case, right, equal) in [
            ("as written", (Term::var(1), 1), true),
            ("by value", (literal(1), 1), true),
            ("different", (Term::var(1), 2), false),
        ] {
            let [low, middle, high] = [4, 8, 16].map(|depth| count(depth, &right, equal));
            assert!(low < middle, "{case}: {low}, {middle}");
            assert_eq!(high - middle, 2 * (middle - low), "{case}");
        }
    }
}

#[cfg(test)]
#[path = "producer_type_slot_tests.rs"]
mod producer_type_slot_tests;

#[cfg(test)]
mod primitive_type_cast_tests {
    use super::*;

    // These value-level probes isolate C5's individual equality arms. The
    // source convoy below separately checks the elaboration-to-eval route.
    // Promise class: durable invariant for each closed canonical type value.
    fn cast_index(left: EvalVal, right: EvalVal) -> EvalVal {
        cast_type(indexed_type(left), indexed_type(right))
    }

    fn cast_type(left: EvalVal, right: EvalVal) -> EvalVal {
        cast_reduce(
            left.clone(),
            right,
            EvalVal::ReflVal {
                ty: Rc::new(left),
                val: Rc::new(EvalVal::Int(41)),
            },
            EvalVal::Int(41),
        )
    }

    fn indexed_type(index: EvalVal) -> EvalVal {
        indexed_type_of(GlobalId(503), index)
    }

    fn indexed_type_of(id: GlobalId, index: EvalVal) -> EvalVal {
        EvalVal::IndTypeApp {
            id,
            args: Rc::new(vec![index]),
        }
    }

    fn opaque(id: u32) -> EvalVal {
        EvalVal::OpaquePrimType {
            id: GlobalId(id),
            args: Rc::new(vec![]),
        }
    }

    #[test]
    fn closed_opaque_type_identity_casts_but_differing_identity_does_not() {
        let env = ken_elaborator::ElabEnv::new().expect("checked prelude");
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        let int_id = env.globals["Int"];
        let string_id = env.globals["String"];
        let int = eval(&[], &Term::const_(int_id, vec![]), &env.env, &mut store);
        let string = eval(&[], &Term::const_(string_id, vec![]), &env.env, &mut store);
        assert_eq!(
            int,
            EvalVal::OpaquePrimType {
                id: int_id,
                args: Rc::new(vec![])
            }
        );
        assert_eq!(
            string,
            EvalVal::OpaquePrimType {
                id: string_id,
                args: Rc::new(vec![])
            }
        );
        assert_eq!(cast_type(int.clone(), int.clone()), EvalVal::Int(41));
        assert_eq!(cast_type(int.clone(), string.clone()), EvalVal::Unknown);
        assert_eq!(cast_index(int.clone(), int.clone()), EvalVal::Int(41));
        assert_eq!(cast_index(int, string), EvalVal::Unknown);
        assert_eq!(
            cast_index(EvalVal::Neutral, EvalVal::Neutral),
            EvalVal::Unknown
        );
    }

    #[test]
    fn closed_int_and_bigint_indices_cast_by_mathematical_value() {
        let large = BigInt::from(i64::MAX) + BigInt::from(1);
        for (left, right) in [
            (EvalVal::Int(9), EvalVal::Int(9)),
            (
                EvalVal::BigInt(large.clone()),
                EvalVal::BigInt(large.clone()),
            ),
            (EvalVal::Int(9), EvalVal::BigInt(BigInt::from(9))),
            (EvalVal::BigInt(BigInt::from(9)), EvalVal::Int(9)),
        ] {
            assert_eq!(cast_index(left, right), EvalVal::Int(41));
        }
        assert_eq!(
            cast_index(EvalVal::Int(9), EvalVal::Int(10)),
            EvalVal::Unknown
        );
        assert_eq!(
            cast_index(EvalVal::BigInt(large), EvalVal::BigInt(BigInt::from(9))),
            EvalVal::Unknown
        );
    }

    #[test]
    fn closed_bool_indices_cast_only_at_the_same_constructor() {
        let [yes, no] = [true, false].map(|b| bool_value(GlobalId(504), GlobalId(505), b));
        assert_eq!(cast_index(yes.clone(), yes.clone()), EvalVal::Int(41));
        assert_eq!(cast_index(no.clone(), no.clone()), EvalVal::Int(41));
        assert_eq!(cast_index(yes.clone(), no.clone()), EvalVal::Unknown);
        assert_eq!(cast_index(no, yes), EvalVal::Unknown);
    }

    #[test]
    fn closed_bytes_indices_cast_by_content() {
        assert_eq!(
            cast_index(EvalVal::Bytes(vec![0, 255]), EvalVal::Bytes(vec![0, 255])),
            EvalVal::Int(41)
        );
        assert_eq!(
            cast_index(EvalVal::Bytes(vec![0, 255]), EvalVal::Bytes(vec![0, 254])),
            EvalVal::Unknown
        );
    }

    // Promise class: durable C5 regularity for a kernel-checked, closed
    // String-indexed cast. The different-index negative probes the private
    // value comparator only: no equality proof exists for unequal endpoints.
    #[test]
    fn checked_string_indexed_refl_casts_but_distinct_string_does_not() {
        let mut elab = ken_elaborator::ElabEnv::new().expect("checked prelude");
        elab.elaborate_decl(
            "data TextIndex (text : String) : Type where { MkTextIndex : TextIndex text }",
        )
        .expect("a String-indexed family is expressible");
        elab.elaborate_decl("const textIndexValue : String = \"é\"")
            .expect("closed checked String literal");
        elab.elaborate_decl("const textIndexOther : String = \"e\"")
            .expect("distinct closed checked String literal");
        let text_id = elab.globals["TextIndex"];
        let (_, text_body) = elab
            .env
            .transparent_body(elab.globals["textIndexValue"])
            .expect("closed String has a checked body");
        let ty = Term::app(Term::indformer(text_id, vec![]), text_body.clone());
        let mut store = EvalStore::for_prelude(&elab.prelude_env);
        assert!(matches!(
            eval(&[], &ty, &elab.env, &mut store),
            EvalVal::IndTypeApp { args, .. } if matches!(args.first(), Some(EvalVal::Str(_)))
        ));
        let value = Term::app(
            Term::constructor(elab.globals["MkTextIndex"], vec![]),
            text_body,
        );
        let cast = Term::Cast(
            Box::new(ty.clone()),
            Box::new(ty.clone()),
            Box::new(Term::Refl(Box::new(ty.clone()))),
            Box::new(value.clone()),
        );
        ken_kernel::check(&elab.env, &ken_kernel::Context::new(), &cast, &ty)
            .expect("the closed String-indexed cast is kernel-checked");
        let expected = eval(&[], &value, &elab.env, &mut store);
        assert!(
            matches!(&expected, EvalVal::Ctor { id, .. } if *id == elab.globals["MkTextIndex"])
        );
        assert_eq!(eval(&[], &cast, &elab.env, &mut store), expected);

        let (_, other_body) = elab
            .env
            .transparent_body(elab.globals["textIndexOther"])
            .expect("distinct checked String has a body");
        let other_ty = Term::app(Term::indformer(text_id, vec![]), other_body);
        assert_ne!(
            eval(&[], &ty, &elab.env, &mut store),
            eval(&[], &other_ty, &elab.env, &mut store)
        );
        let unequal_cast = Term::Cast(
            Box::new(ty.clone()),
            Box::new(other_ty),
            Box::new(Term::Refl(Box::new(ty))),
            Box::new(value),
        );
        assert_eq!(
            eval(&[], &unequal_cast, &elab.env, &mut store),
            EvalVal::Unknown
        );
    }

    // Promise class: durable C5 regularity for checked finite scalar literals.
    // These source positives are kernel-checked. The unequal-index negative
    // has no equality proof, so it exercises the value comparator directly.
    fn checked_float_index_cast(type_name: &str, first: &str, second: &str) {
        let mut elab = ken_elaborator::ElabEnv::new().expect("checked prelude");
        let family = format!("{type_name}Index");
        let ctor = format!("Mk{family}");
        elab.elaborate_decl(&format!(
            "data {family} (index : {type_name}) : Type where {{ {ctor} : {family} index }}"
        ))
        .expect("a scalar-indexed family is expressible");
        elab.elaborate_decl(&format!("const scalarIndexValue : {type_name} = {first}"))
            .expect("closed first scalar literal");
        elab.elaborate_decl(&format!("const scalarIndexOther : {type_name} = {second}"))
            .expect("closed second scalar literal");
        let mut store = EvalStore::for_prelude(&elab.prelude_env);
        for (id, literal) in &elab.num_values {
            match literal {
                ken_elaborator::NumericLitVal::Float(value) => {
                    store.num_values.insert(*id, EvalVal::Float(*value));
                }
                ken_elaborator::NumericLitVal::Float32(value) => {
                    store.num_values.insert(*id, EvalVal::Float32(*value));
                }
                _ => {}
            }
        }
        let family_id = elab.globals[&family];
        let (_, first_body) = elab
            .env
            .transparent_body(elab.globals["scalarIndexValue"])
            .expect("first scalar has a checked body");
        let (_, other_body) = elab
            .env
            .transparent_body(elab.globals["scalarIndexOther"])
            .expect("second scalar has a checked body");
        let ty = Term::app(Term::indformer(family_id, vec![]), first_body.clone());
        let other_ty = Term::app(Term::indformer(family_id, vec![]), other_body);
        let index_value = eval(&[], &first_body, &elab.env, &mut store);
        assert!(match type_name {
            "Float" => matches!(index_value, EvalVal::Float(_)),
            "Float32" => matches!(index_value, EvalVal::Float32(_)),
            _ => false,
        });
        let value = Term::app(Term::constructor(elab.globals[&ctor], vec![]), first_body);
        let cast = Term::Cast(
            Box::new(ty.clone()),
            Box::new(ty.clone()),
            Box::new(Term::Refl(Box::new(ty.clone()))),
            Box::new(value.clone()),
        );
        ken_kernel::check(&elab.env, &ken_kernel::Context::new(), &cast, &ty)
            .expect("closed scalar-indexed cast must kernel-check");
        let expected = eval(&[], &value, &elab.env, &mut store);
        assert!(matches!(&expected, EvalVal::Ctor { id, .. } if *id == elab.globals[&ctor]));
        assert_eq!(eval(&[], &cast, &elab.env, &mut store), expected);

        let distinct = eval(&[], &other_ty, &elab.env, &mut store);
        assert_ne!(eval(&[], &ty, &elab.env, &mut store), distinct);
        let unequal_cast = Term::Cast(
            Box::new(ty.clone()),
            Box::new(other_ty),
            Box::new(Term::Refl(Box::new(ty))),
            Box::new(value),
        );
        assert_eq!(
            eval(&[], &unequal_cast, &elab.env, &mut store),
            EvalVal::Unknown
        );
    }

    // Promise class: durable invariant (`16 §3.2`, C5).
    //
    // MEASURED: `W (div_int 6 0)` against itself, ascribed so that the terms
    // differ, and against `W (div_int 7 0)`: the values of the two types, and a
    // cast between them. CLAIMED: a stuck number keeps its operands, so the
    // values tell the types apart. THE GAP: one stuck number, and a payload that
    // is no `W`; `rt_interp_pair_type_agreement` has checked programs.
    #[test]
    fn types_with_a_stuck_number_agree_where_its_operands_do() {
        let mut elab = ken_elaborator::ElabEnv::new().expect("checked prelude");
        elab.elaborate_decl("data W : Int → Type where { MkW : (k : Int) → W k }")
            .expect("an indexed family is expressible");
        let mut store = EvalStore::for_prelude(&elab.prelude_env);
        let whole = elab.globals["W"];
        let number = |n: i64| Term::IntLit(BigInt::from(n));
        let divided = |n: i64| {
            let divide = Term::const_(elab.globals["div_int"], vec![]);
            let stuck = Term::app(Term::app(divide, number(n)), number(0));
            Term::app(Term::indformer(whole, vec![]), stuck)
        };
        let six = divided(6);
        let ascribed = Term::Ascript(
            Box::new(six.clone()),
            Box::new(Term::Type(ken_kernel::Level::zero())),
        );
        for (case, other, dividend, moved) in [
            ("itself", ascribed, 6, EvalVal::Int(41)),
            ("another number", divided(7), 7, EvalVal::Unknown),
        ] {
            let [a, b] = [&six, &other].map(|ty| eval_type(&[], ty, &elab.env, &mut store));
            for (ty, dividend) in [(&a, 6), (&b, dividend)] {
                let stuck = EvalVal::StuckPrim {
                    id: elab.globals["div_int"],
                    args: Fields::new(vec![EvalVal::Int(dividend), EvalVal::Int(0)]),
                };
                assert_eq!(*ty, indexed_type_of(whole, stuck), "{case}");
            }
            let equal = types_equal(&a, &b, &elab.env, &mut store);
            assert_eq!(equal, dividend == 6, "{case}");
            let cast = Term::Cast(
                Box::new(six.clone()),
                Box::new(other),
                Box::new(Term::const_(elab.env.tt_id(), vec![])),
                Box::new(number(41)),
            );
            assert_eq!(eval(&[], &cast, &elab.env, &mut store), moved, "{case}");
        }
    }

    // Promise class: durable invariant (`42 §3.1`, `§3.3`).
    //
    // MEASURED: the value of each expression, evaluated as a type, against that
    // of `div_int 6 0` or of the expression named beside it. CLAIMED: two stuck
    // numbers agree only where the same primitive is applied to equal operands
    // in the same order, so an operand that lost its term agrees with nothing;
    // an operand without a value gives no value. THE GAP: closed operands.
    #[test]
    fn stuck_primitives_agree_only_operand_by_operand() {
        let mut elab = ken_elaborator::ElabEnv::new().expect("checked prelude");
        let int = Term::const_(elab.globals["Int"], vec![]);
        elab.declare_postulate_raw("hole", int)
            .expect("a number without a value");
        for declaration in [
            "fn six_zeroth (k : Int) : Int = div_int 6 k",
            "fn seven_zeroth (k : Int) : Int = div_int 7 k",
            "fn six_rest (k : Int) : Int = mod_int 6 k",
            "fn less_one (k : Int) : Int = sub_int (div_int 6 k) 1",
            "fn one_less (k : Int) : Int = sub_int 1 (div_int 6 k)",
            "fn picked (k : Int) : Int = match eq_int (div_int 6 k) 3 { True ↦ 1; False ↦ 2 }",
            "fn from_picked (k : Int) : Int = add_int (div_int 6 k) (picked k)",
            "fn applied (k : Int) : Int = (match eq_int (div_int 6 k) 3 { True ↦ λj. j; False ↦ λ_. 2 } : Int → Int) k",
            "fn from_applied (k : Int) : Int = add_int (div_int 6 k) (applied k)",
            "fn from_hole (k : Int) : Int = add_int (div_int 6 k) hole",
            "fn hole_zeroth (k : Int) : Int = div_int hole k",
        ] {
            elab.elaborate_decl(declaration)
                .unwrap_or_else(|error| panic!("{declaration}: {error:?}"));
        }
        let mut store = EvalStore::for_prelude(&elab.prelude_env);
        let mut at_zero = |name: &str| {
            let function = Term::const_(elab.globals[name], vec![]);
            let call = Term::app(function, Term::IntLit(BigInt::from(0)));
            eval_type(&[], &call, &elab.env, &mut store)
        };
        for (a, b, equal) in [
            ("six_zeroth", "six_zeroth", true),
            ("less_one", "less_one", true),
            ("six_zeroth", "seven_zeroth", false),
            ("six_zeroth", "six_rest", false),
            ("six_zeroth", "less_one", false),
            ("less_one", "one_less", false),
            ("from_picked", "from_picked", true),
            ("from_applied", "from_applied", false),
        ] {
            let (x, y) = (at_zero(a), at_zero(b));
            for value in [&x, &y] {
                assert!(
                    matches!(value, EvalVal::StuckPrim { .. }),
                    "{a}, {b}: {value:?}"
                );
            }
            assert_eq!(eq_type_eq(&x, &y), equal, "{a}, {b}");
        }
        assert_eq!(at_zero("applied"), EvalVal::Neutral);
        for name in ["from_hole", "hole_zeroth"] {
            assert_eq!(at_zero(name), EvalVal::Unknown, "{name}");
        }
    }

    // Promise class: durable invariant (`42 §3.2`).
    //
    // MEASURED: each operation below on operands for which it has no answer, in
    // a type and in a value, and the same with one operand changed. CLAIMED: in
    // a type every primitive without an answer keeps its operation and its
    // operands, so it agrees with itself and with nothing else; a value keeps
    // the bare `Neutral`. THE GAP: `sub_int8`, `mul_int8` have reductions but no
    // declaration in the prelude, so this row declares them. The zero divisors
    // have a row of their own above.
    #[test]
    fn a_primitive_without_an_answer_keeps_its_operands_only_in_a_type() {
        let mut elab = ken_elaborator::ElabEnv::new().expect("checked prelude");
        let int8 = Term::const_(elab.globals["Int8"], vec![]);
        for symbol in ["sub_int8", "mul_int8"] {
            let ty = Term::pi(int8.clone(), Term::pi(int8.clone(), int8.clone()));
            let reduction = PrimReduction::Op { symbol };
            let id = ken_kernel::declare_primitive(&mut elab.env, vec![], ty, reduction)
                .expect("a fixed-width operation");
            elab.globals.insert(symbol.to_owned(), id);
        }
        let named = |name: &str| Term::const_(elab.globals[name], vec![]);
        let raw = |width: &str, n: BigInt| {
            Term::app(named(&format!("int_to_{width}_raw")), Term::IntLit(n))
        };
        let binary =
            |operation: &str, a: Term, b: Term| Term::app(Term::app(named(operation), a), b);
        let mut sides = Vec::new();
        for bits in [8usize, 16, 32, 64] {
            for (width, signed) in [(format!("int{bits}"), true), (format!("uint{bits}"), false)] {
                let max = (BigInt::from(1u8) << (bits - usize::from(signed))) - 1u8;
                for first in [max.clone(), &max - 1u8] {
                    let two = raw(&width, BigInt::from(2));
                    sides.push(binary(&format!("add_{width}"), raw(&width, first), two));
                }
                if signed {
                    let least = raw(&width, -max - 1u8);
                    sides.push(Term::app(named(&format!("neg_{width}")), least));
                }
            }
        }
        for (operation, a, b) in [
            ("add_int8", 100, 100),
            ("add_int8", -100, -100),
            ("mul_int8", 100, 100),
            ("mul_int8", -100, -100),
            ("sub_int8", -100, 100),
            ("sub_int8", 100, -100),
        ] {
            let [a, b] = [a, b].map(|n| raw("int8", BigInt::from(n)));
            sides.push(binary(operation, a, b));
        }
        let listed = |head: Term| {
            let of_bytes = |ctor: &str| {
                Term::app(
                    Term::constructor(elab.globals[ctor], vec![]),
                    named("UInt8"),
                )
            };
            Term::app(Term::app(of_bytes("Cons"), head), of_bytes("Nil"))
        };
        let [large, small] = [200, 100].map(|n| raw("uint8", BigInt::from(n)));
        for head in [
            binary("add_uint8", large, small),
            raw("uint8", BigInt::from(300)),
        ] {
            sides.push(Term::app(named("list_to_bytes"), listed(head)));
        }
        let mut store = EvalStore::for_prelude(&elab.prelude_env);
        store.list_char_ids = Some(ListCharIds {
            nil_id: elab.globals["Nil"],
            cons_id: elab.globals["Cons"],
        });
        let mut found = Vec::new();
        for side in &sides {
            let value = eval(&[], side, &elab.env, &mut store);
            assert_eq!(value, EvalVal::Neutral, "{side:?}");
            found.push(eval_type(&[], side, &elab.env, &mut store));
        }
        for (i, a) in found.iter().enumerate() {
            assert!(
                matches!(a, EvalVal::StuckPrim { .. }),
                "{:?}: {a:?}",
                sides[i]
            );
            for (j, b) in found.iter().enumerate() {
                let equal = eq_type_eq(a, b);
                assert_eq!(equal, i == j, "{:?}, {:?}", sides[i], sides[j]);
            }
        }
    }

    // Promise class: durable invariant. MEASURED: a constant whose field
    // overflows, read by a value and then by a type in one scope, and the other
    // way round. CLAIMED: the order does not change either answer. THE GAP: one
    // constant, and one projection of it.
    #[test]
    fn a_kept_constant_does_not_hide_an_operation_from_a_type() {
        let mut elab = ken_elaborator::ElabEnv::new().expect("checked prelude");
        for declaration in [
            "data Held = MkHeld Int8",
            "const sum : Int8 = add_int8 (int_to_int8_raw 100) (int_to_int8_raw 100)",
            "const held : Held = MkHeld sum",
            "const copy : Held = held",
            "const halves : (h : Held) × Held = (held, held)",
            "const half : Held = halves.1",
        ] {
            elab.elaborate_decl(declaration)
                .unwrap_or_else(|error| panic!("{declaration}: {error:?}"));
        }
        let constant = |name: &str| Term::const_(elab.globals[name], vec![]);
        // A value may have read `held` earlier, and another constant is then made
        // from what was kept.
        for (name, held_before) in [
            ("held", false),
            ("copy", false),
            ("copy", true),
            ("half", false),
            ("half", true),
        ] {
            let term = constant(name);
            for type_first in [false, true] {
                let mut store = EvalStore::for_prelude(&elab.prelude_env);
                with_program_scope(&elab.env, &mut store, |store| {
                    if held_before {
                        eval(&[], &constant("held"), &elab.env, store);
                    }
                    for in_type in [type_first, !type_first, type_first] {
                        let value = if in_type {
                            eval_type(&[], &term, &elab.env, store)
                        } else {
                            eval(&[], &term, &elab.env, store)
                        };
                        let EvalVal::Ctor { args, .. } = &value else {
                            panic!("{name}: {value:?}");
                        };
                        let stuck = matches!(args[0], EvalVal::StuckPrim { .. });
                        assert_eq!(stuck, in_type, "{name}, {type_first}: {value:?}");
                    }
                });
            }
        }
    }

    // Promise class: durable invariant. MEASURED: how many pairs are compared
    // for two stuck numbers that were each doubled 4, 8 and 16 times, with the
    // two operands of each step shared. CLAIMED: the work is linear in what was
    // built, and not in the number that it stands for, which is 2^n long.
    // THE GAP: one shape of sharing.
    #[test]
    fn comparing_stuck_numbers_is_linear_where_operands_are_shared() {
        let doubled = |times: usize| {
            let first = EvalVal::StuckPrim {
                id: GlobalId(503),
                args: Fields::new(vec![EvalVal::Int(6), EvalVal::Int(0)]),
            };
            (0..times).fold(first, |half, _| EvalVal::StuckPrim {
                id: GlobalId(504),
                args: Fields::new(vec![half.clone(), half]),
            })
        };
        let [low, middle, high] = [4, 8, 16].map(|times| {
            COMPARED.with(|count| count.set(0));
            assert!(eq_type_eq(&doubled(times), &doubled(times)));
            COMPARED.with(|count| count.get())
        });
        assert!(low < middle, "{low}, {middle}");
        assert_eq!(high - middle, 2 * (middle - low), "{low}, {middle}, {high}");
    }

    #[test]
    fn checked_float_indexed_refl_casts_but_distinct_float_does_not() {
        // The checked surface positive uses finite 1.5, not a NaN literal.
        checked_float_index_cast("Float", "1.5", "2.5");
    }

    #[test]
    fn float_same_nan_bits_are_reflexive_but_distinct_payloads_are_not() {
        // Value-layer control: this is not claimed to be a writable NaN literal.
        let nan = EvalVal::Float(f64::from_bits(0x7ff8_0000_0000_0001));
        assert_eq!(cast_index(nan.clone(), nan), EvalVal::Int(41));
        assert_eq!(
            cast_index(
                EvalVal::Float(f64::from_bits(0x7ff8_0000_0000_0001)),
                EvalVal::Float(f64::from_bits(0x7ff8_0000_0000_0002)),
            ),
            EvalVal::Unknown
        );
    }

    #[test]
    fn float_signed_zero_bits_do_not_collide() {
        assert_eq!(
            cast_index(EvalVal::Float(0.0), EvalVal::Float(-0.0)),
            EvalVal::Unknown
        );
    }

    #[test]
    fn checked_float32_indexed_refl_casts_but_distinct_float32_does_not() {
        // The checked surface positive uses finite 1.5f32, not a NaN literal.
        checked_float_index_cast("Float32", "1.5f32", "2.5f32");
    }

    #[test]
    fn float32_same_nan_bits_are_reflexive_but_distinct_payloads_are_not() {
        // Value-layer control: this is not claimed to be a writable NaN literal.
        let nan = EvalVal::Float32(f32::from_bits(0x7fc0_0001));
        assert_eq!(cast_index(nan.clone(), nan), EvalVal::Int(41));
        assert_eq!(
            cast_index(
                EvalVal::Float32(f32::from_bits(0x7fc0_0001)),
                EvalVal::Float32(f32::from_bits(0x7fc0_0002)),
            ),
            EvalVal::Unknown
        );
    }

    #[test]
    fn float32_signed_zero_bits_do_not_collide() {
        assert_eq!(
            cast_index(EvalVal::Float32(0.0), EvalVal::Float32(-0.0)),
            EvalVal::Unknown
        );
    }

    #[test]
    fn checked_opaque_former_application_is_bounded_by_its_pi_arity() {
        let env = ken_elaborator::ElabEnv::new().expect("checked prelude");
        let cap_id = env.globals["Cap"];
        let full_id = env.globals["FullAccess"];
        let partial_id = env.globals["ReadOnly"];
        let cap = Term::const_(cap_id, vec![]);
        let full = Term::constructor(full_id, vec![]);
        let partial = Term::constructor(partial_id, vec![]);
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        let full_ty = eval(&[], &Term::app(cap.clone(), full), &env.env, &mut store);
        let partial_ty = eval(&[], &Term::app(cap, partial), &env.env, &mut store);
        assert!(
            matches!(&full_ty, EvalVal::OpaquePrimType { id, args } if *id == cap_id && args.len() == 1)
        );
        assert_eq!(
            cast_type(full_ty.clone(), full_ty.clone()),
            EvalVal::Int(41)
        );
        assert_eq!(cast_type(full_ty.clone(), partial_ty), EvalVal::Unknown);
        assert_eq!(
            apply(full_ty, EvalVal::Int(0), &env.env, &mut store),
            EvalVal::Neutral
        );
        let int_id = env.globals["Int"];
        let int = eval(&[], &Term::const_(int_id, vec![]), &env.env, &mut store);
        assert_eq!(
            apply(int, EvalVal::Int(0), &env.env, &mut store),
            EvalVal::Neutral
        );
        let resource_id = env.globals["Resource"];
        let fs_handle = Term::constructor(env.globals["ResourceKind.FsHandle"], vec![]);
        let resource = eval(
            &[],
            &Term::app(Term::const_(resource_id, vec![]), fs_handle),
            &env.env,
            &mut store,
        );
        assert!(
            matches!(&resource, EvalVal::OpaquePrimType { id, args } if *id == resource_id && args.len() == 1)
        );
        assert_eq!(
            cast_type(resource.clone(), resource.clone()),
            EvalVal::Int(41)
        );
        assert_eq!(
            apply(resource, EvalVal::Int(0), &env.env, &mut store),
            EvalVal::Neutral
        );
        // K3 must not intern a primitive type, nor a container carrying it.
        assert!(to_rt(&opaque(int_id.0)).is_none());
        assert!(to_rt(&EvalVal::Pair {
            fst: PairPart::new(opaque(int_id.0)),
            snd: PairPart::new(EvalVal::Int(0)),
        })
        .is_none());
    }
}

#[cfg(test)]
mod computational_j_tests {
    use super::*;

    fn closure_endpoint(n: i64) -> Term {
        Term::lam(
            Term::Type(ken_kernel::Level::zero()),
            Term::IntLit(n.into()),
        )
    }

    fn equation(lhs: Term, rhs: Term) -> Term {
        Term::Eq(
            Box::new(Term::Type(ken_kernel::Level::zero())),
            Box::new(lhs),
            Box::new(rhs),
        )
    }

    fn run(motive: Term, evidence: Term) -> (EvalVal, GlobalId) {
        let globals = ken_elaborator::ElabEnv::new().expect("checked prelude");
        let zero = globals.prelude_env.zero_id;
        let raw_j = Term::J(
            Box::new(motive),
            Box::new(Term::constructor(zero, Vec::new())),
            Box::new(evidence),
        );
        (
            eval(
                &[],
                &raw_j,
                &globals.env,
                &mut EvalStore::for_prelude(&globals.prelude_env),
            ),
            zero,
        )
    }

    // Promise class: durable invariant (15 §4): a constant family with two
    // distinct closure endpoints is statically regular, not a closure-identity
    // shortcut. MEASURED: Zero is returned; CLAIMED: an index-independent
    // motive carries its base despite distinct endpoints. THE GAP: this is a
    // raw-Term value-seam test, not kernel admission of a closure proof.
    #[test]
    fn constant_motive_distinct_closure_endpoints_return_base() {
        let nat = ken_elaborator::ElabEnv::new().unwrap().globals["Nat"];
        let motive = Term::lam(
            Term::Type(ken_kernel::Level::zero()),
            Term::lam(
                Term::Type(ken_kernel::Level::zero()),
                Term::indformer(nat, Vec::new()),
            ),
        );
        let (value, _zero) = run(motive, equation(closure_endpoint(1), closure_endpoint(2)));
        assert_eq!(value, EvalVal::Nat(NatVal::Small(0)));
    }

    // Promise class: durable invariant: a dependent motive at unequal
    // closure endpoints cannot obtain type equality via pointer identity.
    // MEASURED: Unknown; CLAIMED: fail-closed C6 departure. THE GAP: a
    // future structural C6 implementation may deliberately refine it.
    #[test]
    fn dependent_motive_distinct_closure_endpoints_fail_closed() {
        let motive = Term::lam(
            Term::Type(ken_kernel::Level::zero()),
            Term::lam(Term::Type(ken_kernel::Level::zero()), Term::var(1)),
        );
        let (value, _) = run(motive, equation(closure_endpoint(1), closure_endpoint(2)));
        assert_eq!(value, EvalVal::Unknown);
    }

    // Promise class: durable invariant (42 §4). Unknown in a reached
    // computational endpoint propagates instead of selecting the base.
    #[test]
    fn unknown_endpoint_propagates() {
        let motive = Term::lam(
            Term::Type(ken_kernel::Level::zero()),
            Term::lam(Term::Type(ken_kernel::Level::zero()), Term::var(1)),
        );
        let (value, _) = run(
            motive,
            equation(
                Term::const_(GlobalId(999_999), Vec::new()),
                closure_endpoint(2),
            ),
        );
        assert_eq!(value, EvalVal::Unknown);
    }

    // Promise class: durable invariant: raw J with erased tt but without a
    // checked equation remains Neutral, not an unconditional base.
    #[test]
    fn raw_unlowered_j_with_tt_is_neutral() {
        let (value, _) = run(
            Term::lam(Term::Type(ken_kernel::Level::zero()), Term::var(0)),
            Term::const_(
                ken_elaborator::ElabEnv::new().unwrap().env.tt_id(),
                Vec::new(),
            ),
        );
        assert_eq!(value, EvalVal::Neutral);
    }
}

// ── prim reduction ────────────────────────────────────────────────────────────

// ── numeric helpers ───────────────────────────────────────────────────────────

/// Narrow a `BigInt` arithmetic result to the `Int` fast-path representation
/// when it fits in `i64`; otherwise keep it as `BigInt`. Purely a
/// representation choice — the value entering here is already the exact
/// arbitrary-precision result, so this narrowing never wraps (`18a §5.2.1(1)`).
fn bigint_to_int_val(n: BigInt) -> EvalVal {
    match n.to_i64() {
        Some(i) => EvalVal::Int(i),
        None => EvalVal::BigInt(n),
    }
}

impl From<i128> for EvalVal {
    fn from(n: i128) -> Self {
        bigint_to_int_val(BigInt::from(n))
    }
}

impl From<BigInt> for EvalVal {
    fn from(n: BigInt) -> Self {
        bigint_to_int_val(n)
    }
}

/// Build a `Decimal` value — `Ctor{id:mkdecimalpair_id, args:[coeff, exp]}`
/// (`18a §5.6.1`) — from a `(coeff, exp)` pair. Used by literal-conversion
/// call sites outside this crate (`ken-cli`, elaborator test drivers) that
/// turn an elaborated `NumericLitVal::Decimal` into its `EvalVal`; not
/// interned here (callers may publish via the store when needed).
pub fn decimal_value(mkdecimalpair_id: GlobalId, coeff: BigInt, exp: i32) -> EvalVal {
    ordinary_ctor(
        mkdecimalpair_id,
        vec![EvalVal::from(coeff), EvalVal::Int(exp as i64)],
    )
}

/// Build a `Bool` value from the ids of its two constructors. For callers
/// outside this crate that state the value a program must produce.
pub fn bool_value(true_id: GlobalId, false_id: GlobalId, answer: bool) -> EvalVal {
    ordinary_ctor(if answer { true_id } else { false_id }, vec![])
}

fn eval_to_bigint(v: &EvalVal) -> Option<BigInt> {
    match v {
        EvalVal::Int(n) => Some(BigInt::from(*n)),
        EvalVal::BigInt(n) => Some(n.clone()),
        _ => None,
    }
}

/// Read an integer operand as a machine integer, whichever form carries it:
/// a value of `Int` or `UInt64` outside `i64` is a `BigInt`. `None` is an
/// operand that is not an integer, `Some(None)` an integer outside `T`.
fn int_operand<T>(v: &EvalVal) -> Option<Option<T>>
where
    T: TryFrom<i64> + for<'a> TryFrom<&'a BigInt>,
{
    match v {
        EvalVal::Int(n) => Some(T::try_from(*n).ok()),
        EvalVal::BigInt(n) => Some(T::try_from(n).ok()),
        _ => None,
    }
}

/// Read a `UInt64` operand. The unchecked `int_to_uint64_raw` can hand over a
/// negative `Int`, which keeps its two's-complement reading.
fn uint64_operand(v: &EvalVal) -> Option<u64> {
    match v {
        EvalVal::Int(n) => Some(*n as u64),
        _ => int_operand(v)?,
    }
}

/// Total, arbitrary-precision binary `Int` op (`add_int`/`sub_int`/`mul_int`,
/// `18a §5.2.1(1)`) — no fixed-width intermediate anywhere on this path; `op`
/// runs entirely over `BigInt`, and the result only narrows to `Int` (never
/// widens/wraps) after being computed exactly.
fn exact_int_binop(a: &EvalVal, b: &EvalVal, op: impl Fn(BigInt, BigInt) -> BigInt) -> EvalVal {
    match (eval_to_bigint(a), eval_to_bigint(b)) {
        (Some(av), Some(bv)) => bigint_to_int_val(op(av, bv)),
        _ => EvalVal::Neutral,
    }
}

/// Truncated Int division/remainder over arbitrary-precision operands. A zero
/// divisor is a runtime fault, never a neutral or fabricated numeric result.
fn exact_int_divmod(
    symbol: &'static str,
    a: &EvalVal,
    b: &EvalVal,
    op: impl FnOnce(BigInt, BigInt) -> BigInt,
) -> EvalVal {
    match (eval_to_bigint(a), eval_to_bigint(b)) {
        (Some(_), Some(bv)) if bv == BigInt::from(0u8) => {
            panic!("{symbol} has zero divisor")
        }
        (Some(av), Some(bv)) => bigint_to_int_val(op(av, bv)),
        _ => EvalVal::Neutral,
    }
}

/// Convert an evaluator `BigInt` to its store representation
/// (`Value::BigInt { sign, limbs }`) — the forward half of the F1 store
/// round-trip (`18a §5.2.1(3)`). `to_u64_digits` is minimal by construction
/// (no leading-zero limb), and zero's empty digit vector maps to the single
/// canonical zero limb `canonical.rs` expects.
fn bigint_to_rt(n: &BigInt) -> RtValue {
    let (sign, digits) = n.to_u64_digits();
    let limbs = if digits.is_empty() { vec![0] } else { digits };
    let rt_sign = match sign {
        NumSign::Minus => RtSign::Negative,
        NumSign::NoSign | NumSign::Plus => RtSign::NonNegative,
    };
    RtValue::BigInt {
        sign: rt_sign,
        limbs,
    }
}

/// Convert a stored `Value::BigInt { sign, limbs }` back to an evaluator
/// value — the reverse half of the F1 store round-trip (`18a §5.2.1(3)`).
/// No production call site reads a slot back today (the K3 store is
/// currently write/dedup-only, `store.rs`); this establishes the conversion
/// F1's contract requires and is exercised by the round-trip test below.
#[allow(dead_code)]
fn bigint_from_rt(sign: RtSign, limbs: &[u64]) -> EvalVal {
    let u32_digits: Vec<u32> = limbs
        .iter()
        .flat_map(|&limb| [(limb & 0xFFFF_FFFF) as u32, (limb >> 32) as u32])
        .collect();
    let magnitude = BigUint::from_slice(&u32_digits);
    let nb_sign = match sign {
        RtSign::Negative => NumSign::Minus,
        RtSign::NonNegative => NumSign::Plus,
    };
    bigint_to_int_val(BigInt::from_biguint(nb_sign, magnitude))
}

fn fixed_binop_i8(a: &EvalVal, b: &EvalVal, op: fn(i8, i8) -> i8) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => EvalVal::Int(op(*x as i8, *y as i8) as i64),
        _ => EvalVal::Neutral,
    }
}

fn fixed_binop_i16(a: &EvalVal, b: &EvalVal, op: fn(i16, i16) -> i16) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => EvalVal::Int(op(*x as i16, *y as i16) as i64),
        _ => EvalVal::Neutral,
    }
}

fn fixed_binop_i32(a: &EvalVal, b: &EvalVal, op: fn(i32, i32) -> i32) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => EvalVal::Int(op(*x as i32, *y as i32) as i64),
        _ => EvalVal::Neutral,
    }
}

fn fixed_binop_i64(a: &EvalVal, b: &EvalVal, op: fn(i64, i64) -> i64) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => EvalVal::Int(op(*x, *y)),
        _ => EvalVal::Neutral,
    }
}

fn fixed_binop_u8(a: &EvalVal, b: &EvalVal, op: fn(u8, u8) -> u8) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => EvalVal::Int(op(*x as u8, *y as u8) as i64),
        _ => EvalVal::Neutral,
    }
}

fn fixed_binop_u16(a: &EvalVal, b: &EvalVal, op: fn(u16, u16) -> u16) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => EvalVal::Int(op(*x as u16, *y as u16) as i64),
        _ => EvalVal::Neutral,
    }
}

fn fixed_binop_u32(a: &EvalVal, b: &EvalVal, op: fn(u32, u32) -> u32) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => EvalVal::Int(op(*x as u32, *y as u32) as i64),
        _ => EvalVal::Neutral,
    }
}

fn fixed_binop_u64(a: &EvalVal, b: &EvalVal, op: fn(u64, u64) -> u64) -> EvalVal {
    match (uint64_operand(a), uint64_operand(b)) {
        (Some(x), Some(y)) => EvalVal::from(op(x, y) as i128),
        _ => EvalVal::Neutral,
    }
}

/// Checked fixed-width `iN`/`uN` binop (`18a §5 F2`, `35 §3`
/// degrade-not-wrap) — the bare arithmetic op's runtime face. On overflow
/// `op` returns `None` and the arm degrades to a stuck `EvalVal::Neutral`
/// (never the wrapped value, mirroring `bytes_at` OOB and Decimal's
/// align-beyond-`MAX_SHIFT`) — `Unknown` is reserved for open-hole residue
/// and must not be conflated with a runtime arithmetic fault.
fn checked_binop_i8(a: &EvalVal, b: &EvalVal, op: fn(i8, i8) -> Option<i8>) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => match op(*x as i8, *y as i8) {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_binop_i16(a: &EvalVal, b: &EvalVal, op: fn(i16, i16) -> Option<i16>) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => match op(*x as i16, *y as i16) {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_binop_i32(a: &EvalVal, b: &EvalVal, op: fn(i32, i32) -> Option<i32>) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => match op(*x as i32, *y as i32) {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_binop_i64(a: &EvalVal, b: &EvalVal, op: fn(i64, i64) -> Option<i64>) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => match op(*x, *y) {
            Some(r) => EvalVal::Int(r),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_binop_u8(a: &EvalVal, b: &EvalVal, op: fn(u8, u8) -> Option<u8>) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => match op(*x as u8, *y as u8) {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_binop_u16(a: &EvalVal, b: &EvalVal, op: fn(u16, u16) -> Option<u16>) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => match op(*x as u16, *y as u16) {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_binop_u32(a: &EvalVal, b: &EvalVal, op: fn(u32, u32) -> Option<u32>) -> EvalVal {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => match op(*x as u32, *y as u32) {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_binop_u64(a: &EvalVal, b: &EvalVal, op: fn(u64, u64) -> Option<u64>) -> EvalVal {
    match (uint64_operand(a), uint64_operand(b)) {
        (Some(x), Some(y)) => match op(x, y) {
            Some(r) => EvalVal::from(r as i128),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

/// Checked fixed-width negation (`18a §5 neg_intN`, ~L256) — signed only.
/// `neg(MIN_intN)` has no representable positive counterpart in two's
/// complement, so `checked_neg` returns `None` and the arm degrades to a
/// stuck `Neutral`, never the wrapped value (F2-consistent).
fn checked_neg_i8(a: &EvalVal) -> EvalVal {
    match a {
        EvalVal::Int(x) => match (*x as i8).checked_neg() {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_neg_i16(a: &EvalVal) -> EvalVal {
    match a {
        EvalVal::Int(x) => match (*x as i16).checked_neg() {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_neg_i32(a: &EvalVal) -> EvalVal {
    match a {
        EvalVal::Int(x) => match (*x as i32).checked_neg() {
            Some(r) => EvalVal::Int(r as i64),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

fn checked_neg_i64(a: &EvalVal) -> EvalVal {
    match a {
        EvalVal::Int(x) => match x.checked_neg() {
            Some(r) => EvalVal::Int(r),
            None => EvalVal::Neutral,
        },
        _ => EvalVal::Neutral,
    }
}

/// Structural equality on `EvalVal` for equality-testing contexts (`L1 §4`).
pub fn eval_vals_eq(a: &EvalVal, b: &EvalVal) -> bool {
    match (a, b) {
        (EvalVal::Int(x), EvalVal::Int(y)) => x == y,
        (EvalVal::BigInt(x), EvalVal::BigInt(y)) => x == y,
        (EvalVal::Int(x), EvalVal::BigInt(y)) => BigInt::from(*x) == *y,
        (EvalVal::BigInt(x), EvalVal::Int(y)) => *x == BigInt::from(*y),
        (EvalVal::Float(x), EvalVal::Float(y)) => x == y,
        (EvalVal::Float32(x), EvalVal::Float32(y)) => x == y,
        // `Decimal` is now `Ctor{id:mkdecimalpair_id, args:[Int/BigInt,Int/BigInt]}`
        // (`18a §5.6.1`) — not handled by this scalar-immediate helper; the
        // `Ctor` derived `PartialEq` (or the derived `decimalEq` reduction)
        // covers it elsewhere.
        _ => false,
    }
}

/// Primitive reduction for registered operations (`42 §3.3`, `14 §5`).
///
/// Covers `L1` numeric tower: Int (arbitrary-precision, `18a §5.2.1`),
/// fixed-width (checked, degrade-not-wrap), Decimal, Float, Float32, Bool.
/// The legacy unregistered `add`/`sub`/`mul` (wrapping i64) arms were
/// retired (`18a §5 F3`); those symbols now fall through to the catch-all
/// stuck arm.
/// `L6` Bytes ops and encode/decode (`38 §1.2`, `38 §1.4`) are also grounded.
/// `div_int` and `mod_int` fault on a zero divisor (`18a §5.2`); other
/// fault-triggering operations remain outside this registry (`43 §2.2`).
/// Exposed `pub` for conformance tests in `ken-elaborator`.
///
/// A settled comparison answers a `Bool`, whose constructors need the global
/// environment. Asking for one here is a caller's mistake and panics.
pub fn prim_reduce(symbol: &str, args: &[EvalVal]) -> EvalVal {
    require_primitive_nat_identity(args, None);
    assert!(
        prim_decide(symbol, args).is_none(),
        "{symbol} answers a Bool: use prim_decide or prim_reduce_elaborated"
    );
    prim_reduce_inner(symbol, args)
}

/// The answer of a primitive that returns `Bool`, once its operands settle it.
/// `None` for every other primitive, and for an unknown or stuck operand.
/// `eq_int` and `leq_int` compare integers of any size (`18a §5.2.1`,
/// `§5.2.2`); the float comparisons are IEEE equality.
pub fn prim_decide(symbol: &str, args: &[EvalVal]) -> Option<bool> {
    match (symbol, args) {
        ("eq_int", [a, b]) => Some(eval_to_bigint(a)? == eval_to_bigint(b)?),
        ("leq_int", [a, b]) => Some(eval_to_bigint(a)? <= eval_to_bigint(b)?),
        ("eq_float", [EvalVal::Float(a), EvalVal::Float(b)]) => Some(a == b),
        ("eq_float32", [EvalVal::Float32(a), EvalVal::Float32(b)]) => Some(a == b),
        _ => None,
    }
}

/// The constructor for a primitive's `Bool` answer, taken from its checked
/// result type: constructor 0 is `True`, constructor 1 is `False`. A program
/// cannot declare a primitive, so another result type is a broken environment.
fn decided_bool(id: GlobalId, symbol: &str, answer: bool, globals: &GlobalEnv) -> EvalVal {
    let family = primitive_result_type(id, globals)
        .and_then(type_application)
        .and_then(|(family, _)| globals.inductive(family))
        .filter(|decl| {
            decl.params.is_empty()
                && decl.constructors.len() == 2
                && decl.constructors.iter().all(|ctor| ctor.args.is_empty())
        })
        .unwrap_or_else(|| panic!("{symbol}: its checked result type is not Bool"));
    ordinary_ctor(family.constructors[usize::from(!answer)].id, vec![])
}

fn require_primitive_nat_identity(args: &[EvalVal], checked_nat: Option<&CheckedNatIds>) {
    assert!(
        checked_nat.is_some() || !args.iter().any(|arg| matches!(arg, EvalVal::Nat(_))),
        "binary Nat passed to primitive without checked Nat identity"
    );
}

fn prim_reduce_inner(symbol: &str, args: &[EvalVal]) -> EvalVal {
    // Unknown operand: propagate strictly.
    if args.iter().any(|a| matches!(a, EvalVal::Unknown)) {
        return EvalVal::Unknown;
    }
    // Neutral operand: stuck.
    if args.iter().any(|a| matches!(a, EvalVal::Neutral)) {
        return EvalVal::Neutral;
    }

    match (symbol, args) {
        // ---- Int (arbitrary-precision, `18a §5.2.1`) ----
        ("add_int", [a, b]) => exact_int_binop(a, b, |x, y| x + y),
        ("sub_int", [a, b]) => exact_int_binop(a, b, |x, y| x - y),
        ("mul_int", [a, b]) => exact_int_binop(a, b, |x, y| x * y),
        ("div_int", [a, b]) => exact_int_divmod("div_int", a, b, |x, y| x / y),
        ("mod_int", [a, b]) => exact_int_divmod("mod_int", a, b, |x, y| x % y),

        // ---- Fixed-width (checked, degrade-not-wrap: `18a §5 F2`, `35 §3`) ----
        // Bare arms are the no-overflow obligation's RUNTIME face: on overflow
        // they degrade to stuck `Neutral`, never the wrapped value. The
        // sanctioned modular class (`wrapping_*_intN`/`+%`, below) is the
        // only path permitted to wrap — left untouched.
        ("add_int8", [a, b]) => checked_binop_i8(a, b, i8::checked_add),
        ("sub_int8", [a, b]) => checked_binop_i8(a, b, i8::checked_sub),
        ("mul_int8", [a, b]) => checked_binop_i8(a, b, i8::checked_mul),
        ("add_int16", [a, b]) => checked_binop_i16(a, b, i16::checked_add),
        ("sub_int16", [a, b]) => checked_binop_i16(a, b, i16::checked_sub),
        ("mul_int16", [a, b]) => checked_binop_i16(a, b, i16::checked_mul),
        ("add_int32", [a, b]) => checked_binop_i32(a, b, i32::checked_add),
        ("sub_int32", [a, b]) => checked_binop_i32(a, b, i32::checked_sub),
        ("mul_int32", [a, b]) => checked_binop_i32(a, b, i32::checked_mul),
        ("add_int64", [a, b]) => checked_binop_i64(a, b, i64::checked_add),
        ("sub_int64", [a, b]) => checked_binop_i64(a, b, i64::checked_sub),
        ("mul_int64", [a, b]) => checked_binop_i64(a, b, i64::checked_mul),
        ("add_uint8", [a, b]) => checked_binop_u8(a, b, u8::checked_add),
        ("add_uint16", [a, b]) => checked_binop_u16(a, b, u16::checked_add),
        ("add_uint32", [a, b]) => checked_binop_u32(a, b, u32::checked_add),
        ("add_uint64", [a, b]) => checked_binop_u64(a, b, u64::checked_add),

        // ---- Wrapping variants (explicit `+%`) ----
        ("wrapping_add_int8", [a, b]) => fixed_binop_i8(a, b, i8::wrapping_add),
        ("wrapping_sub_int8", [a, b]) => fixed_binop_i8(a, b, i8::wrapping_sub),
        ("wrapping_mul_int8", [a, b]) => fixed_binop_i8(a, b, i8::wrapping_mul),
        ("wrapping_add_int16", [a, b]) => fixed_binop_i16(a, b, i16::wrapping_add),
        ("wrapping_add_int32", [a, b]) => fixed_binop_i32(a, b, i32::wrapping_add),
        ("wrapping_sub_int32", [a, b]) => fixed_binop_i32(a, b, i32::wrapping_sub),
        ("wrapping_mul_int32", [a, b]) => fixed_binop_i32(a, b, i32::wrapping_mul),
        ("wrapping_add_int64", [a, b]) => fixed_binop_i64(a, b, i64::wrapping_add),
        ("wrapping_add_uint8", [a, b]) => fixed_binop_u8(a, b, u8::wrapping_add),
        ("wrapping_add_uint16", [a, b]) => fixed_binop_u16(a, b, u16::wrapping_add),
        ("wrapping_add_uint32", [a, b]) => fixed_binop_u32(a, b, u32::wrapping_add),
        ("wrapping_add_uint64", [a, b]) => fixed_binop_u64(a, b, u64::wrapping_add),

        // ---- `IntN<->Int` conversion floor (`18a §5.7`, NATIVE) ----
        // Widening `IntN.toInt` (total): every fixed-width value already
        // shares `Int`'s own value representation (`EvalVal::Int`/`BigInt`),
        // so the reduction is identity — only the KERNEL type changes
        // (`IntN -> Int`), never the value.
        (
            "int8_to_int" | "int16_to_int" | "int32_to_int" | "int64_to_int" | "uint8_to_int"
            | "uint16_to_int" | "uint32_to_int" | "uint64_to_int" | "usize_to_int" | "isize_to_int"
            | "cint_to_int",
            [a],
        ) => a.clone(),
        // Narrowing raw cast `Int -> IntN` (UNCHECKED — identity at the value
        // level, same representation-sharing as widening). Not part of the
        // public surface: only called internally by the derived `intToIntN`
        // (Ken view, `conversions.rs`) AFTER its own range check, and by the
        // `saturating*` family after clamping — never exposed un-guarded.
        (
            "int_to_int8_raw" | "int_to_int16_raw" | "int_to_int32_raw" | "int_to_int64_raw"
            | "int_to_uint8_raw" | "int_to_uint16_raw" | "int_to_uint32_raw" | "int_to_uint64_raw"
            | "int_to_usize_raw" | "int_to_isize_raw" | "int_to_cint_raw",
            [a],
        ) => a.clone(),

        // `neg_intN` (`18a §5`, ~L256) — fixed-width negation stays NATIVE
        // and checked (does NOT demote to `sub_int 0 x`, unlike bignum
        // `neg_int`): `neg(MIN_intN)` overflows the asymmetric two's-
        // complement range, degrading to stuck `Neutral` (F2-consistent),
        // never a wrapped value. Signed widths only — unsigned negation of
        // any nonzero value is out of range by construction and out of
        // scope (`18a` names no `neg_uintN`).
        ("neg_int8", [a]) => checked_neg_i8(a),
        ("neg_int16", [a]) => checked_neg_i16(a),
        ("neg_int32", [a]) => checked_neg_i32(a),
        ("neg_int64", [a]) => checked_neg_i64(a),

        // Decimal (`add_decimal`/`sub_decimal`/`mul_decimal`/`eq_decimal`) is
        // DEMOTE→derived (`18a §5.6.1`): no native `prim_reduce` arm here —
        // the elaborated `decimalAdd`/`decimalSub`/`decimalMul`/`decimalEq`
        // definitions (`ken-elaborator/src/decimal_char.rs`) reduce via
        // ordinary β/ι/δ evaluation over `add_int`/`mul_int`/`leq_int`.

        // ---- Float (IEEE 754 f64) ----
        ("add_float", [EvalVal::Float(a), EvalVal::Float(b)]) => EvalVal::Float(a + b),
        ("sub_float", [EvalVal::Float(a), EvalVal::Float(b)]) => EvalVal::Float(a - b),
        ("mul_float", [EvalVal::Float(a), EvalVal::Float(b)]) => EvalVal::Float(a * b),
        ("div_float", [EvalVal::Float(a), EvalVal::Float(b)]) => EvalVal::Float(a / b),

        // ---- Float32 (IEEE 754 f32) ----
        ("add_float32", [EvalVal::Float32(a), EvalVal::Float32(b)]) => EvalVal::Float32(a + b),

        // Legacy `add`/`sub`/`mul` (wrapping i64) retired (`18a §5 F3`):
        // unregistered (no `reg_binop!`/`declare_primitive` in
        // `ken-elaborator/src/numbers.rs`) dead-but-live wrap arms — no
        // surface program could reach them, and the arity entry below is
        // gone too, so `prim_reduce("add"/"sub"/"mul", ..)` now falls
        // through to the catch-all `_ => EvalVal::Neutral` at the bottom.

        // ── Bytes primitive ops (`38 §1.2`) ──────────────────────────────────
        ("bytes_length", [EvalVal::Bytes(b)]) => EvalVal::Int(b.len() as i64),

        ("bytes_concat", [EvalVal::Bytes(a), EvalVal::Bytes(b)]) => {
            let mut out = a.clone();
            out.extend_from_slice(b);
            EvalVal::Bytes(out)
        }

        // ── String ↔ Bytes encode/decode (`38 §1.4`) ─────────────────────────
        // encode: total — String is always valid UTF-8 at construction.
        ("bytes_encode", [EvalVal::Str(s)]) => EvalVal::Bytes(s.as_bytes().to_vec()),

        // The safe `bytes_at`, `bytes_slice`, and `bytes_decode` reductions
        // require their elaborated Option/Result constructor identities and
        // are therefore handled by `prim_reduce_elaborated`, not this
        // environment-free helper.

        // ── L3a String surface ops (`37 §2`) ───────────────────────────────
        // `byte_length s` — the stored UTF-8 byte count (`37 §2.2`). Real now
        // (NFC-independent: a CJK/non-combining witness differs from char count
        // regardless of normalization).
        ("byte_length", [EvalVal::Str(s)]) => EvalVal::Int(s.len() as i64),
        // `char_length s` — the Unicode scalar-value count (`37 §2.2`).
        ("char_length", [EvalVal::Str(s)]) => EvalVal::Int(s.chars().count() as i64),
        // Structural `String`/`Bytes` views need `store` + polymorphic `List`
        // constructor ids, unavailable to this pure fn. They are intercepted
        // in `apply`; direct calls stay Neutral (stuck), never silently wrong.
        ("string_to_list_char", [EvalVal::Str(_)]) => EvalVal::Neutral,
        ("list_char_to_string", [EvalVal::Ctor { .. }]) => EvalVal::Neutral,
        ("bytes_to_list", [EvalVal::Bytes(_)]) => EvalVal::Neutral,
        ("list_to_bytes", [EvalVal::Ctor { .. }]) => EvalVal::Neutral,

        // Partial or unrecognised primitive: neutral (stuck on non-literals).
        _ => EvalVal::Neutral,
    }
}

// ── eval / apply ─────────────────────────────────────────────────────────────

/// Evaluate an admitted closed body after the elaborator's kernel-classified
/// Ω plan has erased maximal proof subterms and collapsed subset Σ pairs.
/// This is the typed interpreter entrypoint; `eval` below is the value-only
/// reduction engine used after erasure and by intentionally raw diagnostic rows.
pub fn eval_checked(
    term: &Term,
    checked_type: &Term,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Result<EvalVal, ken_kernel::KernelError> {
    let computational =
        ken_elaborator::omega_erasure::erase_for_interpreter(globals, term, checked_type)?;
    Ok(eval(&[], &computational, globals, store))
}

/// `eval ρ t` — value-only evaluation in environment `ρ` (`42 §3.2`).
pub fn eval(env: &[EvalVal], term: &Term, globals: &GlobalEnv, store: &mut EvalStore) -> EvalVal {
    run_scoped(
        machine::eval_ctl(Rc::new(env.to_vec()), term),
        globals,
        store,
    )
}

/// `eval` of a type.
fn eval_type(env: &[EvalVal], ty: &Term, globals: &GlobalEnv, store: &mut EvalStore) -> EvalVal {
    let outside = std::mem::replace(&mut store.in_type, true);
    let value = eval(env, ty, globals, store);
    store.in_type = outside;
    value
}

/// Run the evaluator loop, in a scope of its own if none is open.
fn run_scoped(ctl: machine::Ctl<'_>, globals: &GlobalEnv, store: &mut EvalStore) -> EvalVal {
    if store.erasure_scope.is_some() {
        return machine::run(ctl, globals, store);
    }
    with_program_scope(globals, store, |store| machine::run(ctl, globals, store))
}

/// Do `work` in one scope: a constant that it evaluates more than once, in any
/// number of [`eval`], [`apply`] and [`run_io`] calls, is evaluated at the first
/// use and its value kept until `work` ends.
///
/// # Panics
///
/// If a scope is already open on `store`, or if `store`'s checked `Nat` is not
/// one of `globals`.
pub fn with_program_scope<R>(
    globals: &GlobalEnv,
    store: &mut EvalStore,
    work: impl FnOnce(&mut EvalStore) -> R,
) -> R {
    assert!(
        store.erasure_scope.is_none(),
        "an evaluation scope is already open"
    );
    if let Some(ids) = store.checked_nat {
        let parent = |id| globals.constructor(id).map(|(ind, _)| ind.id);
        assert!(
            parent(ids.zero_id()) == Some(ids.nat_id())
                && parent(ids.suc_id()) == Some(ids.nat_id()),
            "EvalStore checked Nat identity does not belong to this GlobalEnv"
        );
    }
    store.erasure_scope = Some(ErasureScope {
        env: globals as *const GlobalEnv as usize,
        bodies: HashMap::new(),
        values: HashMap::new(),
        constructors: HashMap::new(),
        stored: HashMap::new(),
        arms: HashMap::new(),
    });
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(store)));
    store.erasure_scope = None;
    store.in_type = false;
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// `apply f u` — apply a value to an argument (`42 §3.2`).
pub fn apply(f: EvalVal, u: EvalVal, globals: &GlobalEnv, store: &mut EvalStore) -> EvalVal {
    run_scoped(machine::apply_ctl(f, u), globals, store)
}

fn checked_codomain(mut ty: &Term) -> &Term {
    while let Term::Pi(_, codomain) = ty {
        ty = codomain;
    }
    ty
}

/// Evaluate a checked type by the same interpreter path as a source type term.
pub fn checked_type_value(ty: &Term, globals: &GlobalEnv, store: &mut EvalStore) -> EvalVal {
    eval_type(&[], ty, globals, store)
}

/// Extract exactly the parameter slots of an unindexed checked family.
pub fn type_value_slots(
    ty: &EvalVal,
    family: GlobalId,
    globals: &GlobalEnv,
) -> Option<Vec<EvalVal>> {
    let decl = globals.inductive(family)?;
    if !decl.indices.is_empty() {
        return None;
    }
    match ty {
        EvalVal::IndTypeApp { id, args } if *id == family && args.len() == decl.params.len() => {
            Some((**args).clone())
        }
        _ => None,
    }
}

/// A Vis node carries its checked response family as its second ITree type
/// parameter. Apply it to the unpeeled operation: after a coproduct peel, the
/// checked family expects a different operation type and cannot supply slots.
/// A non-Result response or unavailable authority retains make_result's filler.
fn result_reply_slots(
    response_family: Option<&EvalVal>,
    op: &EvalVal,
    ids: &ConsoleIds,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Option<Vec<EvalVal>> {
    let result = globals.constructor(ids.ok_id).map(|(decl, _)| decl.id)?;
    let ty = apply(response_family?.clone(), op.clone(), globals, store);
    type_value_slots(&ty, result, globals).filter(|slots| slots.len() == 2)
}

fn primitive_result_type<'a>(id: GlobalId, globals: &'a GlobalEnv) -> Option<&'a Term> {
    let Decl::Primitive { ty, .. } = globals.lookup(id)? else {
        return None;
    };
    Some(checked_codomain(ty))
}

fn list_element_slot(
    primitive_id: GlobalId,
    ids: &ListCharIds,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    let Some(list) = globals.constructor(ids.nil_id).map(|(decl, _)| decl.id) else {
        return EvalVal::Unknown;
    };
    primitive_result_type(primitive_id, globals)
        .map(|ty| checked_type_value(ty, globals, store))
        .and_then(|ty| type_value_slots(&ty, list, globals))
        .filter(|slots| slots.len() == 1)
        .and_then(|mut slots| slots.pop())
        .unwrap_or(EvalVal::Unknown)
}

fn type_application(term: &Term) -> Option<(GlobalId, Vec<&Term>)> {
    let mut args = Vec::new();
    let mut head = term;
    while let Term::App(function, argument) = head {
        args.push(argument.as_ref());
        head = function;
    }
    args.reverse();
    let Term::IndFormer { id, .. } = head else {
        return None;
    };
    Some((*id, args))
}

/// Registered primitives whose result is a prelude `Option`/`Result` value.
/// Their reduction needs the checked result type to name the constructors,
/// so they go through `reduce_safe_bytes_primitive`, never `prim_reduce`.
fn is_safe_constructor_primitive(symbol: &str) -> bool {
    matches!(
        symbol,
        "bytes_at" | "bytes_slice" | "bytes_decode" | "string_to_float" | "float_to_string"
    )
}

fn reduce_safe_bytes_primitive(
    primitive_id: GlobalId,
    symbol: &str,
    args: &[EvalVal],
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    let Some((result_family, result_params)) =
        primitive_result_type(primitive_id, globals).and_then(type_application)
    else {
        return EvalVal::Neutral;
    };
    let Some(result_decl) = globals.inductive(result_family) else {
        return EvalVal::Neutral;
    };
    let slots = primitive_result_type(primitive_id, globals)
        .map(|ty| checked_type_value(ty, globals, store))
        .and_then(|ty| type_value_slots(&ty, result_family, globals))
        .unwrap_or_else(|| vec![EvalVal::Neutral; result_params.len()]);
    let type_args = || slots.clone();

    match (symbol, args) {
        ("bytes_at", [EvalVal::Bytes(bytes), index]) => {
            let Some(index) = int_operand::<usize>(index) else {
                return EvalVal::Neutral;
            };
            let Some(none) = result_decl.constructors.first() else {
                return EvalVal::Neutral;
            };
            let Some(some) = result_decl.constructors.get(1) else {
                return EvalVal::Neutral;
            };
            match index.and_then(|index| bytes.get(index).copied()) {
                Some(byte) => {
                    let mut ctor_args = type_args();
                    ctor_args.push(EvalVal::Int(i64::from(byte)));
                    make_ctor(some.id, ctor_args, store)
                }
                None => make_ctor(none.id, type_args(), store),
            }
        }
        ("bytes_slice", [EvalVal::Bytes(bytes), start, len]) => {
            let (Some(start), Some(len)) = (int_operand::<usize>(start), int_operand::<usize>(len))
            else {
                return EvalVal::Neutral;
            };
            let Some(none) = result_decl.constructors.first() else {
                return EvalVal::Neutral;
            };
            let Some(some) = result_decl.constructors.get(1) else {
                return EvalVal::Neutral;
            };
            let slice = start.zip(len).and_then(|(start, len)| {
                start
                    .checked_add(len)
                    .filter(|end| *end <= bytes.len())
                    .map(|end| bytes[start..end].to_vec())
            });
            match slice {
                Some(slice) => {
                    let mut ctor_args = type_args();
                    ctor_args.push(EvalVal::Bytes(slice));
                    make_ctor(some.id, ctor_args, store)
                }
                None => make_ctor(none.id, type_args(), store),
            }
        }
        ("bytes_decode", [EvalVal::Bytes(bytes)]) => {
            let Some(err) = result_decl.constructors.first() else {
                return EvalVal::Neutral;
            };
            let Some(ok) = result_decl.constructors.get(1) else {
                return EvalVal::Neutral;
            };
            match std::str::from_utf8(bytes) {
                Ok(string) => {
                    let mut ctor_args = type_args();
                    ctor_args.push(EvalVal::Str(ken_elaborator::NfcString::new(string)));
                    make_ctor(ok.id, ctor_args, store)
                }
                Err(_) => {
                    let Some(error_ty) = result_params.first() else {
                        return EvalVal::Neutral;
                    };
                    let Some((error_family, _)) = type_application(error_ty) else {
                        return EvalVal::Neutral;
                    };
                    let Some(error_ctor) = globals
                        .inductive(error_family)
                        .and_then(|decl| decl.constructors.first())
                    else {
                        return EvalVal::Neutral;
                    };
                    let error = make_ctor(error_ctor.id, vec![], store);
                    let mut ctor_args = type_args();
                    ctor_args.push(error);
                    make_ctor(err.id, ctor_args, store)
                }
            }
        }
        // `18a §5.7.1`: total into `Option`; `None` is constructor 0.
        ("string_to_float", [EvalVal::Str(text)]) => {
            let (Some(none), Some(some)) = (
                result_decl.constructors.first(),
                result_decl.constructors.get(1),
            ) else {
                return EvalVal::Neutral;
            };
            match crate::binary64_text::string_to_float(text.as_str()) {
                Some(value) => {
                    let mut ctor_args = type_args();
                    ctor_args.push(EvalVal::Float(value));
                    make_ctor(some.id, ctor_args, store)
                }
                None => make_ctor(none.id, type_args(), store),
            }
        }
        ("float_to_string", [EvalVal::Float(value)]) => {
            let (Some(none), Some(some)) = (
                result_decl.constructors.first(),
                result_decl.constructors.get(1),
            ) else {
                return EvalVal::Neutral;
            };
            match crate::binary64_text::float_to_string(*value) {
                Some(text) => {
                    let mut ctor_args = type_args();
                    ctor_args.push(EvalVal::Str(ken_elaborator::NfcString::new(&text)));
                    make_ctor(some.id, ctor_args, store)
                }
                None => make_ctor(none.id, type_args(), store),
            }
        }
        _ => EvalVal::Neutral,
    }
}

/// Reduce a registered primitive with access to its elaborated result type.
/// Safe Bytes primitives need that type to construct real `Option`/`Result`
/// values, and comparisons to construct a `Bool`; the legacy pure `prim_reduce`
/// helper deliberately has no global environment and therefore cannot
/// manufacture constructor identities.
pub fn prim_reduce_elaborated(
    symbol: &str,
    args: &[EvalVal],
    elab: &ken_elaborator::ElabEnv,
    store: &mut EvalStore,
) -> EvalVal {
    require_primitive_nat_identity(args, store.checked_nat_ids());
    let answer = prim_decide(symbol, args);
    if answer.is_some() || is_safe_constructor_primitive(symbol) {
        // A same-spelled source declaration can replace `elab.globals[symbol]`.
        // The checked kernel primitive retains its registry identity instead.
        let mut ids = elab.env.decls().filter_map(|decl| match decl {
            Decl::Primitive {
                id,
                reduction: PrimReduction::Op { symbol: registered },
                ..
            } if *registered == symbol => Some(*id),
            _ => None,
        });
        let (Some(id), None) = (ids.next(), ids.next()) else {
            return EvalVal::Neutral;
        };
        match answer {
            Some(answer) => decided_bool(id, symbol, answer, &elab.env),
            None => reduce_safe_bytes_primitive(id, symbol, args, &elab.env, store),
        }
    } else {
        prim_reduce_inner(symbol, args)
    }
}

// ── effect driver (`42 §6`) ───────────────────────────────────────────────────

/// Constructor IDs for the `ITree` inductive, needed by `drive_h`.
///
/// Obtain these from the `GlobalEnv` after registering `ITree` via
/// `declare_inductive`. `params_len` is the number of *inductive* params
/// (type-level indices, e.g. `ρ` and `R`); ctor-specific args start at
/// `args[params_len]` in the `EvalVal::Ctor`.
pub struct ITreeIds {
    /// `GlobalId` of the `Ret` constructor (k = 0).
    pub ret_id: GlobalId,
    /// `GlobalId` of the `Vis` constructor (k = 1).
    pub vis_id: GlobalId,
    /// Number of inductive params (`ITree ρ R` has 2; a simplified test ITree
    /// may have 0). Ctor-specific args start at this offset in `EvalVal::Ctor.args`.
    pub params_len: usize,
}

/// `drive_H t = case whnf t of Ret r → r | Vis e k → drive_H (apply k (H e)) | unknown → unknown`
///
/// The effect driver (`42 §6.2`): `tree` is a fully-evaluated `ITree` value
/// (produced by `eval`; the denotation `⟦e⟧` from `36 §2.4` is a pure core
/// term `eval` already handles). The loop terminates because the `ITree` is
/// **finite** (K1.5 structural descent; no coinduction).
///
/// `handler` is the `36 §7.2` real-world-handler hook — **parametric** so
/// conformance can supply a deterministic mock while production supplies real
/// syscalls. It is `FnMut` because real I/O has side effects.
///
/// Exhaustiveness (`42 §6.5`, EFF7): the caller's `handler` must cover every
/// op-tag the open row admits — no catch-all `_ → skip`. A missing rule is a
/// build error in the handler, never a silent skip here.
pub fn drive_h<H>(
    mut tree: EvalVal,
    handler: &mut H,
    ids: &ITreeIds,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal
where
    H: FnMut(EvalVal) -> EvalVal,
{
    let m = ids.params_len;
    loop {
        let next = match tree {
            // §6.7: an open hole in the tree is strict — propagate unknown.
            EvalVal::Unknown => return EvalVal::Unknown,
            EvalVal::Ctor { id, args, .. } => {
                if id == ids.ret_id {
                    // Ret r → finished; return the result.
                    return args.get(m).cloned().unwrap_or(EvalVal::Unknown);
                } else if id == ids.vis_id {
                    // Vis e k → perform+observe (H e), resume (apply k resp), loop.
                    let e = args[m].clone();
                    let k = args[m + 1].clone();
                    let resp = handler(e);
                    apply(k, resp, globals, store)
                } else {
                    // Unrecognised constructor — stuck (should not happen for
                    // well-typed programs; closed ground ITree is either Ret or Vis).
                    return EvalVal::Neutral;
                }
            }
            // Any other value (closure, type-former, neutral) — stuck.
            _ => return EvalVal::Neutral,
        };
        tree = next;
    }
}

/// IDs for the `Console` effect driver (`42 §6.3`, `36 §2.1`).
///
/// Obtain by looking up the ITree/Console.Op inductives in the `GlobalEnv`
/// after Language registers them in `ElabEnv::new()`.
/// `params_len` is the number of ITree *type* params (1 for the landed
/// `ITree r`; 0 for the simplified 0-param test ITree).
#[derive(Clone)]
pub struct ConsoleIds {
    /// `GlobalId` of the `ITree` inductive (for documentation; not used in the loop).
    pub itree_id: GlobalId,
    /// `GlobalId` of the `Ret` constructor (k = 0).
    pub ret_id: GlobalId,
    /// `GlobalId` of the `Vis` constructor (k = 1).
    pub vis_id: GlobalId,
    pub read_id: GlobalId,
    pub write_id: GlobalId,
    pub flush_id: GlobalId,
    pub is_terminal_id: GlobalId,
    pub stdin_id: GlobalId,
    pub stdout_id: GlobalId,
    pub stderr_id: GlobalId,
    pub chunk_id: GlobalId,
    pub eof_id: GlobalId,
    pub true_id: GlobalId,
    pub false_id: GlobalId,
    pub ok_id: GlobalId,
    pub err_id: GlobalId,
    pub notfound_id: GlobalId,
    pub permissiondenied_id: GlobalId,
    pub capabilitydenied_id: GlobalId,
    pub brokenpipe_id: GlobalId,
    pub interrupted_id: GlobalId,
    pub alreadyexists_id: GlobalId,
    pub invalidinput_id: GlobalId,
    pub isdirectory_id: GlobalId,
    pub notdirectory_id: GlobalId,
    pub notempty_id: GlobalId,
    pub unsupported_id: GlobalId,
    pub revoked_id: GlobalId,
    pub other_id: GlobalId,
    /// `GlobalId` of the `Unit` constructor (response to `Write`).
    pub unit_id: GlobalId,
    /// Number of ITree type-level params. Ctor-specific args start at this offset.
    pub params_len: usize,
}

impl ConsoleIds {
    /// Resolve every Console ABI role from registration-captured prelude ids.
    pub fn from_elab(prelude: &ken_elaborator::prelude::PreludeEnv) -> Option<Self> {
        let roles = &prelude.runtime_roles;
        Some(Self {
            itree_id: prelude.itree_id,
            ret_id: roles.ret,
            vis_id: roles.vis,
            read_id: roles.op_console_read,
            write_id: roles.op_console_write,
            flush_id: roles.op_console_flush,
            is_terminal_id: roles.op_console_is_terminal,
            stdin_id: prelude.stdin_id,
            stdout_id: prelude.stdout_id,
            stderr_id: prelude.stderr_id,
            chunk_id: roles.read_chunk,
            eof_id: roles.read_result_eof,
            true_id: roles.bool_true,
            false_id: roles.bool_false,
            ok_id: roles.result_ok,
            err_id: roles.result_err,
            notfound_id: roles.io_error_not_found,
            permissiondenied_id: roles.io_error_permission_denied,
            capabilitydenied_id: roles.io_error_capability_denied,
            brokenpipe_id: roles.io_error_broken_pipe,
            interrupted_id: roles.io_error_interrupted,
            alreadyexists_id: roles.io_error_already_exists,
            invalidinput_id: roles.io_error_invalid_input,
            isdirectory_id: roles.io_error_is_directory,
            notdirectory_id: roles.io_error_not_directory,
            notempty_id: roles.io_error_not_empty,
            unsupported_id: roles.io_error_unsupported,
            revoked_id: roles.io_error_revoked,
            other_id: roles.io_error_other,
            unit_id: roles.unit,
            params_len: 3,
        })
    }
}

/// `List Char` constructor IDs needed by `string_to_list_char`/
/// `list_char_to_string` (`37 §2.3`). `List` has one type param, so `Nil`'s
/// `Ctor.args = [type_param]` and `Cons`'s `Ctor.args = [type_param, head,
/// tail]` (`prelude.rs`'s `cons_app` helper — `Cons` is always applied to the
/// element type first). The producer obtains the element type from its
/// checked primitive result, falling back to `Unknown` without that authority.
#[derive(Clone)]
pub struct ListCharIds {
    pub nil_id: GlobalId,
    pub cons_id: GlobalId,
}

/// Checked identity of the prelude's `Nat`, from the same `PreludeEnv`
/// whose `GlobalEnv` this store evaluates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckedNatIds {
    nat_id: GlobalId,
    zero_id: GlobalId,
    suc_id: GlobalId,
}

impl CheckedNatIds {
    pub fn from_prelude(prelude: &ken_elaborator::prelude::PreludeEnv) -> Self {
        Self {
            nat_id: prelude.nat_id,
            zero_id: prelude.zero_id,
            suc_id: prelude.suc_id,
        }
    }

    pub fn nat_id(&self) -> GlobalId {
        self.nat_id
    }
    pub fn zero_id(&self) -> GlobalId {
        self.zero_id
    }
    pub fn suc_id(&self) -> GlobalId {
        self.suc_id
    }

    /// Read a ground magnitude without traversing predecessor cells. The
    /// constructor view validates the head; open or wider values return `None`.
    pub fn count(&self, value: &EvalVal) -> Option<u64> {
        let (id, _) = ctor_view(value, Some(self))?;
        match value {
            EvalVal::Nat(NatVal::Small(n)) if id == self.zero_id || id == self.suc_id => Some(*n),
            _ => None,
        }
    }
}

/// Decode a Rust `&str` into a `List Char` value (`string_to_list_char`,
/// `37 §2.3`). Witness mechanism (AC1): Rust's `char` is a hard language
/// invariant — every value is a Unicode Scalar Value, structurally excluding
/// the surrogate range `[0xD800,0xDFFF]` and bounded by `0x10FFFF` — exactly
/// Ken's own `isScalar`/`inRangeBool` range (`decimal_char.rs:225`:
/// `[0,55295]∪[57344,1114111]`). The `debug_assert` is a hardcoded copy of
/// `inRangeBool`'s range, checked against every decoded codepoint: it catches
/// decode-path drift (a future change sourcing codepoints from anything other
/// than scalar-guaranteed Rust `char`). It does NOT auto-detect a change to
/// `inRangeBool` itself (that would need re-entering the Ken reduction,
/// avoided here) — that agreement is a trusted bridge maintained by audit; if
/// `inRangeBool` is ever narrowed, this range must be updated in lockstep.
/// The scalar decode remains native + checked, the `neg_intN` posture, not
/// demoted or bare-trusted. Its constructor type slot is supplied separately
/// by evaluating the primitive's checked result type.
fn build_list_char(
    s: &str,
    ids: &ListCharIds,
    elem_type: EvalVal,
    store: &mut EvalStore,
) -> EvalVal {
    let mut acc = make_ctor(ids.nil_id, vec![elem_type.clone()], store);
    for c in s.chars().rev() {
        let cp = c as u32;
        debug_assert!(
            cp <= 0xD7FF || (0xE000..=0x0010_FFFF).contains(&cp),
            "Rust char {:#x} outside Ken's isScalar range — invariant violated",
            cp
        );
        let elem = EvalVal::Int(cp as i64);
        acc = make_ctor(ids.cons_id, vec![elem_type.clone(), elem, acc], store);
    }
    acc
}

/// Walk a `List Char` value, decoding each element back to a `char` and
/// appending to a `String` (`list_char_to_string`, `37 §2.3`). Total (AC4):
/// relies on kernel soundness of `Char`'s refinement — only a valid-scalar
/// `Int` can be well-typed as `Char` — the same trust boundary already
/// accepted for `int_to_intN_raw` (conversions floor). `char::from_u32`'s
/// fallback is defensive dead code under that soundness guarantee, never
/// `Neutral`/panic, so totality holds even if it were ever reached. Returns
/// `None` only if `v` is not a well-formed `List Char` `Ctor` chain (neither
/// `Nil` nor `Cons` — the caller degrades to `Neutral`, never silently wrong).
///
/// The fallback value is `char::REPLACEMENT_CHARACTER` (U+FFFD) via safe
/// `char::from_u32` (never `_unchecked`/UB) — pinned and named here so AC4's
/// totality claim rests on a concrete value, not a bare "fallback." It is
/// unreachable under `Char`'s refinement soundness (only a valid-scalar `Int`
/// is ever well-typed `Char`); if that invariant were ever violated elsewhere,
/// `String` is bare-typed, so surfacing U+FFFD is soundness-inert regardless.
fn list_char_to_evalval_string(v: &EvalVal, ids: &ListCharIds) -> Option<String> {
    let mut out = String::new();
    let mut cur = v.clone();
    loop {
        match &cur {
            EvalVal::Ctor { id, .. } if *id == ids.nil_id => return Some(out),
            EvalVal::Ctor { id, args, .. } if *id == ids.cons_id => {
                let head = args.get(1)?;
                let cp = eval_to_bigint(head)?.to_u32()?;
                out.push(char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER));
                let tail = args.get(2)?.clone();
                cur = tail;
            }
            _ => return None,
        }
    }
}

/// Expose an immutable byte buffer as its structural `List UInt8` view.
fn build_list_uint8(
    bytes: &[u8],
    ids: &ListCharIds,
    elem_type: EvalVal,
    store: &mut EvalStore,
) -> EvalVal {
    let mut acc = make_ctor(ids.nil_id, vec![elem_type.clone()], store);
    for byte in bytes.iter().rev() {
        acc = make_ctor(
            ids.cons_id,
            vec![elem_type.clone(), EvalVal::Int(i64::from(*byte)), acc],
            store,
        );
    }
    acc
}

/// Rebuild a byte buffer from a well-typed `List UInt8`. The elaborator's
/// `UInt8` type guarantees every head is in range; the checked conversion is a
/// defensive fail-closed guard for malformed runtime values.
fn list_uint8_to_bytes(v: &EvalVal, ids: &ListCharIds) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut cur = v.clone();
    loop {
        match &cur {
            EvalVal::Ctor { id, .. } if *id == ids.nil_id => return Some(out),
            EvalVal::Ctor { id, args, .. } if *id == ids.cons_id => {
                let head = args.get(1)?;
                let byte = eval_to_bigint(head)?.to_u8()?;
                out.push(byte);
                cur = args.get(2)?.clone();
            }
            _ => return None,
        }
    }
}

/// IDs for the D3 coproduct peel (`effect-composition` D3, doc §D3.2/§D3.4).
/// Effect-blind: the peel matches ONLY on ctor identity (`inl_id`/`inr_id`),
/// never on which base effect the payload carries — no `ConsoleOp`/`FSOp`
/// literal anywhere in the peel (BV5).
#[derive(Clone)]
pub struct CoproductIds {
    pub inl_id: GlobalId,
    pub inr_id: GlobalId,
}

/// IDs for the ambient `Clock` effect driver.
#[derive(Clone)]
pub struct ClockIds {
    pub wall_now_id: GlobalId,
    pub mkinstant_id: GlobalId,
    pub monotonic_now_id: GlobalId,
    pub sleep_until_id: GlobalId,
    pub mk_monotonic_instant_id: GlobalId,
    pub mk_deadline_id: GlobalId,
    pub random_bytes_id: GlobalId,
}

impl ClockIds {
    /// Resolve every Clock ABI role from registration-captured prelude ids.
    pub fn from_elab(prelude: &ken_elaborator::prelude::PreludeEnv) -> Option<Self> {
        let roles = &prelude.runtime_roles;
        Some(Self {
            wall_now_id: roles.op_clock_wall_now,
            mkinstant_id: prelude.mkinstant_id,
            monotonic_now_id: roles.op_clock_monotonic_now,
            sleep_until_id: roles.op_clock_sleep_until,
            mk_monotonic_instant_id: roles.monotonic_instant_constructor,
            mk_deadline_id: roles.deadline_constructor,
            random_bytes_id: roles.op_entropy_random_bytes,
        })
    }
}

/// The three process-owned streams exposed by the Console ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleStream {
    Stdin,
    Stdout,
    Stderr,
}

/// A total host read: an explicit chunk or an explicit end-of-file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostRead {
    Chunk(Vec<u8>),
    Eof,
}

/// Exact Console operations observed by the injectable host seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsoleTrace {
    Read {
        stream: ConsoleStream,
        limit: usize,
    },
    Write {
        stream: ConsoleStream,
        bytes: Vec<u8>,
    },
    Flush {
        stream: ConsoleStream,
    },
    IsTerminal {
        stream: ConsoleStream,
    },
}

/// Exact wall-clock reads observed by the injectable host seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockTrace {
    WallNow { nanoseconds: BigInt },
    MonotonicNow { nanoseconds: BigInt },
    SleepUntil { deadline: BigInt },
}

/// Create policy carried by `WriteFile` after decoding its Ken constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostCreatePolicy {
    CreateNew,
    CreateOrTruncate,
    CreateOrKeep,
    /// `CreateNew`, and the file is made with the mode 0600.
    CreateNewPrivate,
}

impl From<HostCreatePolicy> for ken_host::CreatePolicyV1 {
    fn from(policy: HostCreatePolicy) -> Self {
        match policy {
            HostCreatePolicy::CreateNew => Self::CreateNew,
            HostCreatePolicy::CreateOrTruncate => Self::CreateOrTruncate,
            HostCreatePolicy::CreateOrKeep => Self::CreateOrKeep,
            HostCreatePolicy::CreateNewPrivate => Self::CreateNewPrivate,
        }
    }
}

/// Stable, platform-independent file-kind projection exposed to Ken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostFileKind {
    File,
    Directory,
    Symlink,
    Other,
}

pub type HostFileMetadata = ken_host::FileMetadataV1;

/// Exact FS operations observed at the injectable host seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsTrace {
    ReadFile {
        path: Vec<u8>,
    },
    WriteFile {
        path: Vec<u8>,
        policy: HostCreatePolicy,
        bytes: Vec<u8>,
    },
    AppendFile {
        path: Vec<u8>,
        bytes: Vec<u8>,
    },
    Metadata {
        path: Vec<u8>,
    },
    ReadLink {
        path: Vec<u8>,
    },
    CreateSymbolicLink {
        text: Vec<u8>,
        path: Vec<u8>,
    },
    CreateHardLink {
        existing: Vec<u8>,
        path: Vec<u8>,
    },
    CreateDirectory {
        path: Vec<u8>,
        private: bool,
    },
    RemoveFile {
        path: Vec<u8>,
    },
    RemoveDirectory {
        path: Vec<u8>,
        recursive: bool,
    },
    Rename {
        from: Vec<u8>,
        to: Vec<u8>,
    },
    ChangeMode {
        path: Vec<u8>,
        mode: u16,
    },
    SetTimes {
        path: Vec<u8>,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
    },
    ChangeOwner {
        path: Vec<u8>,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
    },
}

/// Observable virtual-FS state used by `CaptureHost`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualFsNode {
    File(Vec<u8>),
    Directory,
    Symlink(Vec<u8>),
}

pub type VfsNodeId = u64;

pub use ken_host::capability::{CapabilityDenied, FsCapabilityOperation as FsOpKind};

#[derive(Debug)]
pub enum ResolveError {
    Denied(CapabilityDenied),
    Io(io::Error),
}

impl From<io::Error> for ResolveError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug)]
pub enum Resolution<H> {
    Existing(H),
    Parent(H, Vec<u8>),
}

/// Provides host effects to `run_io`.
///
/// SECURITY: paths enter only through `fs_resolve`. Every operation below
/// consumes a host-owned descriptor/node id, so the trait has no byte-path
/// bypass that can re-resolve after authorization.
pub trait HostHandler {
    type Handle: Clone + std::fmt::Debug;

    /// Mints a cap rooted at the host's own resolved identity, bounded by the
    /// declared authority. This is runner-only and never reachable from Ken.
    fn mint_fs_cap(&self, authority: capabilities::Authority) -> capabilities::Cap;

    /// Resolve the checked declaration root once and mint the stored-handle
    /// capability. Implementations must not retain the root spelling for later
    /// operation-time lookup.
    fn mint_fs_cap_for_root(
        &self,
        authority: capabilities::Authority,
        root: &capabilities::FsRootSpec,
        symlink: capabilities::SymlinkPolicy,
        effective_uid: ken_host::EffectiveUidSnapshotV1,
    ) -> io::Result<capabilities::Cap> {
        let _ = effective_uid;
        // `mint_fs_cap` never grants following, so a host without its own
        // answer here refuses a program that asks for it.
        if root == &capabilities::FsRootSpec::default()
            && symlink == capabilities::SymlinkPolicy::NoFollow
        {
            Ok(self.mint_fs_cap(authority))
        } else {
            Err(io::Error::from(io::ErrorKind::Unsupported))
        }
    }

    fn console_read(&mut self, stream: ConsoleStream, limit: usize) -> io::Result<HostRead>;
    fn console_write(&mut self, stream: ConsoleStream, bytes: &[u8]) -> io::Result<()>;
    /// If this host's last write to `stream` left it mid-line, end the line.
    fn console_finish_line(&mut self, _stream: ConsoleStream) -> io::Result<()> {
        Ok(())
    }
    fn console_flush(&mut self, stream: ConsoleStream) -> io::Result<()>;
    fn console_is_terminal(&mut self, stream: ConsoleStream) -> bool;

    /// Read wall-clock nanoseconds. This is ambient process context, carries
    /// no capability, and intentionally promises no ordering law.
    fn clock_wall_now(&mut self) -> BigInt;

    /// Read monotonic-clock nanoseconds. Unlike `clock_wall_now` this DOES
    /// promise an ordering law: successive readings are non-decreasing, and
    /// no wall-clock adjustment may perturb them. That law is the whole
    /// reason ABI-S3 D1 makes this a separate operation.
    fn clock_monotonic_now(&mut self) -> BigInt;

    /// Suspend until an absolute monotonic deadline. A deadline already
    /// reached completes immediately (dec_50pzvb14nnbt0 D2). This operation
    /// is uncancellable; PX12 owns cancellation.
    fn clock_sleep_until(&mut self, deadline: BigInt);

    /// Read `count` bytes from the kernel CSPRNG. An implementation with no
    /// kernel source must fail rather than substitute a userspace PRNG, a
    /// seeded generator, or a cached weak source (ABI-S3 D3).
    fn entropy_random_bytes(&mut self, count: u64) -> io::Result<Vec<u8>>;

    /// The open file that a standard stream stands for. A host without one says
    /// so. The error is Ken's own, so that no detail of it is lost.
    fn hold_standard_stream(
        &mut self,
        _stream: ConsoleStream,
    ) -> Result<ken_host::ResourceHandleV1, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    /// The facts of spec 38 §1.17. A host without a reading says so and gives no
    /// value. The error is Ken's own, so that no detail of it is lost.
    fn system_names(&mut self) -> Result<ken_host::SystemNamesV1, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    fn system_processors(
        &mut self,
    ) -> Result<ken_host::SystemProcessorsV1, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    fn process_identity(
        &mut self,
    ) -> Result<ken_host::ProcessIdentityV1, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    fn user_account(
        &mut self,
        _account: &ken_host::AccountV1,
    ) -> Result<Option<ken_host::UserAccountV1>, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    fn group_account(
        &mut self,
        _account: &ken_host::AccountV1,
    ) -> Result<Option<ken_host::GroupAccountV1>, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    fn user_groups(
        &mut self,
        _name: &std::ffi::CStr,
    ) -> Result<Option<Vec<u32>>, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    fn niceness(&mut self) -> Result<ken_host::NicenessV1, ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    /// Spec 38 §1.11.5: the niceness of the program itself, for which the shared
    /// dispatcher has asked the capability. A host that cannot change it says so.
    fn change_niceness(
        &mut self,
        _change: ken_host::NicenessChangeV1,
    ) -> Result<(), ken_host::IoErrorIdentityV1> {
        Err(ken_host::IoErrorIdentityV1::Unsupported)
    }

    /// Observation hook for an exact pre-operation capability denial.
    fn fs_denied(&mut self, _denial: CapabilityDenied) {}

    /// Deterministic test seam after resolution and before handle operation.
    fn fs_after_resolve(&mut self) {}

    /// Resolve `target` beneath `root`. When `target.directory_leaf()` holds,
    /// an operation that opens its leaf opens it as a directory: a regular
    /// file there is `NotADirectory`, and a write or append never opens or
    /// creates a regular file. `last` is what the operation does with a final
    /// link; the operation alone does not say, since only a create-new write
    /// acts on the entry itself.
    fn fs_resolve(
        &mut self,
        root: &capabilities::FsHandle,
        target: &FsTarget,
        op: FsOpKind,
        last: ken_host::LastLinkV1,
        symlink: capabilities::SymlinkPolicy,
    ) -> Result<Resolution<Self::Handle>, ResolveError>;
    fn fs_read_at(&mut self, handle: &Self::Handle) -> io::Result<Vec<u8>>;
    fn fs_write_at(
        &mut self,
        handle: &Self::Handle,
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()>;
    fn fs_create_file_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()>;
    fn fs_append_at(&mut self, handle: &Self::Handle, bytes: &[u8]) -> io::Result<()>;
    fn fs_create_append_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        bytes: &[u8],
    ) -> io::Result<()>;
    fn fs_metadata_at(&mut self, handle: &Self::Handle) -> io::Result<HostFileMetadata>;
    /// The whole text of the link `leaf` in `parent`: `InvalidInput` for an
    /// entry that is no link, and `NotFound` for none.
    fn fs_read_link_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<Vec<u8>>;
    fn fs_create_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        private: bool,
    ) -> io::Result<()>;
    fn fs_remove_file_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()>;
    fn fs_remove_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        recursive: bool,
    ) -> io::Result<()>;
    fn fs_rename_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
    ) -> io::Result<()>;
    /// Makes the link `leaf` in `parent` with this text. It never replaces an
    /// entry. If the path ended in a slash (`directory_leaf`), it makes nothing:
    /// `AlreadyExists` for any entry there, and `NotFound` for none.
    fn fs_create_symbolic_link_at(
        &mut self,
        text: &[u8],
        parent: &Self::Handle,
        leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()>;
    /// Gives the entry `from_leaf` a second name, under the same rules for that
    /// name. A link gets it itself, and a directory gets none.
    fn fs_create_hard_link_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()>;
    fn fs_change_mode_at(&mut self, handle: &Self::Handle, mode: u16) -> io::Result<()>;
    /// Sets both times of the held entry, also if that is a link.
    fn fs_set_times_at(
        &mut self,
        handle: &Self::Handle,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
    ) -> io::Result<()>;
    /// Sets the owner and the group of the held entry, also if that is a link.
    fn fs_change_owner_at(
        &mut self,
        handle: &Self::Handle,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
    ) -> io::Result<()>;
    /// Classify `leaf` beneath `parent` without opening it for reading or
    /// writing: Ok for a directory (readable or not), NotADirectory for a
    /// non-directory, and NotFound for a missing leaf.
    fn fs_probe_directory_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()>;
}

#[cfg(any(test, not(target_os = "linux")))]
fn host_abi_unsupported() -> io::Error {
    io::Error::from(io::ErrorKind::Unsupported)
}

#[cfg(target_os = "linux")]
fn openat_handle(
    parent: &RootedHandle,
    leaf: &[u8],
    request: HostOpenRequest,
) -> io::Result<RootedHandle> {
    Ok(ken_host::open_at(
        parent,
        &PathComponent::new(leaf)?,
        request,
    )?)
}

#[cfg(target_os = "linux")]
fn probe_directory_handle(parent: &RootedHandle, leaf: &[u8]) -> io::Result<()> {
    Ok(ken_host::probe_directory_at(
        parent,
        &PathComponent::new(leaf)?,
    )?)
}

/// Whether the leaf is a FIFO, which a write or an append refuses instead of
/// waiting for a reader. An error is the operation's answer.
#[cfg(target_os = "linux")]
fn names_fifo(parent: &RootedHandle, leaf: &[u8]) -> io::Result<bool> {
    Ok(ken_host::is_fifo_at(parent, &PathComponent::new(leaf)?)?)
}

/// A walk's refusal in this module's terms. The walk names only identities
/// that have an `io::Error` of their own.
fn resolve_error(cause: ken_host::FileErrorCauseV1) -> ResolveError {
    use ken_host::IoErrorIdentityV1 as Identity;
    let identity = match cause {
        ken_host::FileErrorCauseV1::Capability(denial) => {
            return ResolveError::Denied(from_denial_v1(&denial));
        }
        ken_host::FileErrorCauseV1::Io(identity) => identity,
    };
    ResolveError::Io(match identity {
        Identity::Other(code) => io::Error::from_raw_os_error(code),
        Identity::NotFound => io::ErrorKind::NotFound.into(),
        Identity::PermissionDenied | Identity::CapabilityDenied | Identity::Revoked => {
            io::ErrorKind::PermissionDenied.into()
        }
        Identity::BrokenPipe => io::ErrorKind::BrokenPipe.into(),
        Identity::Interrupted => io::ErrorKind::Interrupted.into(),
        Identity::AlreadyExists => io::ErrorKind::AlreadyExists.into(),
        Identity::InvalidInput => io::ErrorKind::InvalidInput.into(),
        Identity::IsDirectory => io::ErrorKind::IsADirectory.into(),
        Identity::NotDirectory => io::ErrorKind::NotADirectory.into(),
        Identity::NotEmpty => io::ErrorKind::DirectoryNotEmpty.into(),
        Identity::Unsupported => io::ErrorKind::Unsupported.into(),
    })
}

/// What an operation gets from the grant's root, or from a followed link that
/// led back to it. Metadata describes the held root itself. A read or a
/// listing reopens it read-only with `O_DIRECTORY`, as the native lane does,
/// so it shares no offset with the held handle. A new mode, new times and a new
/// owner are set on the held root itself, which a program can therefore open
/// again after it has closed it.
#[cfg(target_os = "linux")]
fn root_resolution(
    root: &RootedHandle,
    op: FsOpKind,
) -> Result<Resolution<RootedHandle>, ResolveError> {
    match op {
        FsOpKind::Metadata
        | FsOpKind::ChangeMode
        | FsOpKind::SetTimes
        | FsOpKind::ChangeOwner => Ok(Resolution::Existing(root.clone())),
        FsOpKind::Read | FsOpKind::Enumerate => reopened(root),
        _ => Err(ResolveError::Io(io::ErrorKind::InvalidInput.into())),
    }
}

/// A mode change never acts on a link that it holds. Times and an owner are set on
/// one only where the operation is for the entry itself.
fn refuses_held_link(op: FsOpKind, last: ken_host::LastLinkV1) -> bool {
    match op {
        FsOpKind::ChangeMode => true,
        FsOpKind::SetTimes | FsOpKind::ChangeOwner => {
            last != ken_host::LastLinkV1::HoldEntry
        }
        _ => false,
    }
}

/// Refuse a held link on the held descriptor, so the entry checked is the entry
/// changed.
#[cfg(target_os = "linux")]
fn refuse_held_link(
    held: &RootedHandle,
    last: ken_host::LastLinkV1,
) -> Result<(), ResolveError> {
    let held = ken_host::metadata(held).map_err(|error| ResolveError::Io(error.into_io_error()))?;
    if held.kind == ken_host::FileKind::Symlink {
        return Err(resolve_error(last.held_link_refusal()));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn reopened(held: &RootedHandle) -> Result<Resolution<RootedHandle>, ResolveError> {
    ken_host::reopen_directory_v1(held)
        .map(Resolution::Existing)
        .map_err(|error| ResolveError::Io(error.into_io_error()))
}

/// Real process stdio handler. Ken's supported standard-Rust binary entrypoint
/// inherits Rust's pre-`main` SIGPIPE-ignore contract, so writes report EPIPE.
pub struct PosixHost {
    /// The directory a relative root starts from. A working directory that
    /// cannot be held stops only a program whose root is relative to it.
    #[cfg(target_os = "linux")]
    root: io::Result<RootedHandle>,
    stderr_mid_line: bool,
}

impl PosixHost {
    /// A host whose relative roots start from the process's working
    /// directory.
    pub fn new() -> Self {
        #[cfg(target_os = "linux")]
        {
            Self::starting_from(ken_host::open_process_cwd_v1().map_err(Into::into))
        }
        #[cfg(not(target_os = "linux"))]
        {
            Self {
                stderr_mid_line: false,
            }
        }
    }

    pub fn new_at(path: impl AsRef<std::path::Path>) -> Self {
        #[cfg(target_os = "linux")]
        {
            let path = ken_host::RootPath::new(path).expect("validate filesystem capability root");
            Self::starting_from(Ok(
                ken_host::open_root(&path).expect("open filesystem capability root")
            ))
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = path;
            Self {
                stderr_mid_line: false,
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn starting_from(root: io::Result<RootedHandle>) -> Self {
        assert_interpreter_target_abi_hash(INTERPRETER_TARGET_ABI_MANIFEST_HASH)
            .expect("interpreter target ABI identity");
        Self {
            root,
            stderr_mid_line: false,
        }
    }

    #[cfg(target_os = "linux")]
    fn root(&self) -> io::Result<RootedHandle> {
        match &self.root {
            Ok(root) => Ok(root.clone()),
            Err(error) => Err(match error.raw_os_error() {
                Some(code) => io::Error::from_raw_os_error(code),
                None => io::Error::new(error.kind(), error.to_string()),
            }),
        }
    }

    pub fn mint_fs_cap(&self, authority: capabilities::Authority) -> capabilities::Cap {
        #[cfg(target_os = "linux")]
        {
            let root = self.root().expect("open filesystem capability root");
            let metadata = ken_host::metadata(&root).expect("stat process working directory");
            let identity = capabilities::FsIdentity::Posix {
                device: metadata.identity.device,
                inode: metadata.identity.inode,
            };
            let rights = if authority == capabilities::AUTH_FULL_ACCESS {
                capabilities::RightSet::ALL
            } else if authority == capabilities::AUTH_READ_ONLY {
                capabilities::RightSet::READ
                    .union(capabilities::RightSet::ENUMERATE)
                    .union(capabilities::RightSet::METADATA)
            } else {
                capabilities::RightSet::NONE
            };
            capabilities::Cap::mint_scoped(
                authority,
                "FS",
                capabilities::FsScope::root(
                    rights,
                    capabilities::FsHandle::Posix(root),
                    identity,
                    capabilities::SymlinkPolicy::NoFollow,
                ),
            )
        }
        #[cfg(not(target_os = "linux"))]
        {
            capabilities::Cap::mint(authority, "FS")
        }
    }

    pub fn mint_scoped_fs_cap(
        &self,
        authority: capabilities::Authority,
        relative_root: &[u8],
        rights: capabilities::RightSet,
        symlink: capabilities::SymlinkPolicy,
    ) -> io::Result<capabilities::Cap> {
        #[cfg(target_os = "linux")]
        {
            if relative_root.starts_with(b"/") {
                return Err(io::Error::from(io::ErrorKind::InvalidInput));
            }
            let mut handle = self.root()?;
            let root_metadata = ken_host::metadata(&handle)?;
            let mut lineage = vec![capabilities::FsIdentity::Posix {
                device: root_metadata.identity.device,
                inode: root_metadata.identity.inode,
            }];
            for component in relative_root.split(|byte| *byte == b'/') {
                if component.is_empty() || component == b"." {
                    continue;
                }
                if component == b".." {
                    return Err(io::Error::from(io::ErrorKind::InvalidInput));
                }
                handle = openat_handle(&handle, component, HostOpenRequest::MetadataDirectory)?;
                let metadata = ken_host::metadata(&handle)?;
                lineage.push(capabilities::FsIdentity::Posix {
                    device: metadata.identity.device,
                    inode: metadata.identity.inode,
                });
            }
            Ok(capabilities::Cap::mint_scoped(
                authority,
                "FS",
                capabilities::FsScope {
                    rights,
                    root: capabilities::FsHandle::Posix(handle),
                    names: capabilities::FsNames::FromRoot,
                    lineage,
                    symlink,
                    empty: false,
                },
            ))
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (relative_root, rights, symlink);
            Err(host_abi_unsupported())
        }
    }
}

impl Default for PosixHost {
    fn default() -> Self {
        Self::new()
    }
}

impl HostHandler for PosixHost {
    #[cfg(target_os = "linux")]
    type Handle = RootedHandle;
    #[cfg(not(target_os = "linux"))]
    type Handle = u64;

    fn mint_fs_cap(&self, authority: capabilities::Authority) -> capabilities::Cap {
        PosixHost::mint_fs_cap(self, authority)
    }

    fn mint_fs_cap_for_root(
        &self,
        authority: capabilities::Authority,
        root: &capabilities::FsRootSpec,
        symlink: capabilities::SymlinkPolicy,
        effective_uid: ken_host::EffectiveUidSnapshotV1,
    ) -> io::Result<capabilities::Cap> {
        #[cfg(target_os = "linux")]
        {
            let scope = ken_host::resolve_fs_root_spec_v1(
                root,
                || self.root().map_err(Into::into),
                effective_uid,
                capabilities::rights_for_authority(authority),
                symlink,
            )
            .map_err(|error| match error {
                ken_host::FsRootResolveError::ScopeEscape => {
                    io::Error::new(io::ErrorKind::PermissionDenied, "ScopeEscape")
                }
                ken_host::FsRootResolveError::SymlinkDenied => {
                    io::Error::new(io::ErrorKind::PermissionDenied, "SymlinkDenied")
                }
                ken_host::FsRootResolveError::HomeRootResolution(error) => {
                    io::Error::new(io::ErrorKind::Other, error)
                }
                ken_host::FsRootResolveError::Io(error) => error,
            })?;
            Ok(capabilities::Cap::mint_scoped(authority, "FS", scope))
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (authority, root, symlink);
            Err(host_abi_unsupported())
        }
    }

    fn console_read(&mut self, stream: ConsoleStream, limit: usize) -> io::Result<HostRead> {
        if stream != ConsoleStream::Stdin {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream is not readable",
            ));
        }
        if limit == 0 {
            return Ok(HostRead::Chunk(Vec::new()));
        }
        let mut bytes = vec![0; limit];
        let count = ken_host::read_stdin_v1(&mut bytes)?;
        if count == 0 {
            Ok(HostRead::Eof)
        } else {
            bytes.truncate(count);
            Ok(HostRead::Chunk(bytes))
        }
    }

    fn console_write(&mut self, stream: ConsoleStream, bytes: &[u8]) -> io::Result<()> {
        match stream {
            ConsoleStream::Stdout => ken_host::write_stdout_v1(bytes),
            ConsoleStream::Stderr => {
                io::stderr().lock().write_all(bytes)?;
                if !bytes.is_empty() {
                    self.stderr_mid_line = bytes.last() != Some(&b'\n');
                }
                Ok(())
            }
            ConsoleStream::Stdin => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream is not writable",
            )),
        }
    }

    fn console_finish_line(&mut self, stream: ConsoleStream) -> io::Result<()> {
        if matches!(stream, ConsoleStream::Stderr) && self.stderr_mid_line {
            self.stderr_mid_line = false;
            io::stderr().lock().write_all(b"\n")?;
        }
        Ok(())
    }

    fn console_flush(&mut self, stream: ConsoleStream) -> io::Result<()> {
        match stream {
            ConsoleStream::Stdout => io::stdout().lock().flush(),
            ConsoleStream::Stderr => io::stderr().lock().flush(),
            ConsoleStream::Stdin => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream is not writable",
            )),
        }
    }

    fn console_is_terminal(&mut self, stream: ConsoleStream) -> bool {
        match stream {
            ConsoleStream::Stdin => io::stdin().is_terminal(),
            ConsoleStream::Stdout => io::stdout().is_terminal(),
            ConsoleStream::Stderr => io::stderr().is_terminal(),
        }
    }

    fn clock_wall_now(&mut self) -> BigInt {
        match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(duration) => BigInt::from(duration.as_nanos()),
            Err(error) => -BigInt::from(error.duration().as_nanos()),
        }
    }

    fn clock_monotonic_now(&mut self) -> BigInt {
        BigInt::from(ken_host::monotonic_nanoseconds_v1())
    }

    fn entropy_random_bytes(&mut self, count: u64) -> io::Result<Vec<u8>> {
        ken_host::kernel_entropy_v1(count).map_err(|_| io::ErrorKind::Unsupported.into())
    }

    fn hold_standard_stream(
        &mut self,
        stream: ConsoleStream,
    ) -> Result<ken_host::ResourceHandleV1, ken_host::IoErrorIdentityV1> {
        ken_host::hold_standard_stream_v1(to_console_stream_v1(stream))
    }

    fn system_names(&mut self) -> Result<ken_host::SystemNamesV1, ken_host::IoErrorIdentityV1> {
        ken_host::system_names_v1()
    }

    fn system_processors(
        &mut self,
    ) -> Result<ken_host::SystemProcessorsV1, ken_host::IoErrorIdentityV1> {
        ken_host::system_processors_v1()
    }

    fn process_identity(
        &mut self,
    ) -> Result<ken_host::ProcessIdentityV1, ken_host::IoErrorIdentityV1> {
        ken_host::process_identity_v1()
    }

    fn user_account(
        &mut self,
        account: &ken_host::AccountV1,
    ) -> Result<Option<ken_host::UserAccountV1>, ken_host::IoErrorIdentityV1> {
        ken_host::user_account_v1(account)
    }

    fn group_account(
        &mut self,
        account: &ken_host::AccountV1,
    ) -> Result<Option<ken_host::GroupAccountV1>, ken_host::IoErrorIdentityV1> {
        ken_host::group_account_v1(account)
    }

    fn user_groups(
        &mut self,
        name: &std::ffi::CStr,
    ) -> Result<Option<Vec<u32>>, ken_host::IoErrorIdentityV1> {
        ken_host::user_groups_v1(name)
    }

    fn niceness(&mut self) -> Result<ken_host::NicenessV1, ken_host::IoErrorIdentityV1> {
        ken_host::niceness_v1()
    }

    fn change_niceness(
        &mut self,
        change: ken_host::NicenessChangeV1,
    ) -> Result<(), ken_host::IoErrorIdentityV1> {
        ken_host::change_niceness_v1(change)
    }

    fn clock_sleep_until(&mut self, deadline: BigInt) {
        if let Ok(deadline) = u64::try_from(deadline) {
            ken_host::sleep_until_monotonic_v1(deadline);
        }
    }

    fn fs_resolve(
        &mut self,
        root: &capabilities::FsHandle,
        target: &FsTarget,
        op: FsOpKind,
        last: ken_host::LastLinkV1,
        symlink: capabilities::SymlinkPolicy,
    ) -> Result<Resolution<Self::Handle>, ResolveError> {
        #[cfg(target_os = "linux")]
        {
            let writes_leaf = matches!(op, FsOpKind::Write | FsOpKind::Append);
            let from = target
                .walk_from(root, capabilities::FsHandle::posix)
                .map_err(resolve_error)?;
            let (parent, name, directory_leaf) = match ken_host::walk_scoped_v1(
                &ken_host::HeldTreeV1,
                from,
                &target.steps,
                target.suffix,
                last,
                symlink,
            )
            .map_err(resolve_error)?
            {
                ken_host::ResolvedV1::Named {
                    parent,
                    name,
                    directory,
                } => (parent, name, directory),
                ken_host::ResolvedV1::Held {
                    directory,
                    is_root: true,
                } => return root_resolution(&directory, op),
                // Only metadata and a change to the entry use the hold as it is, and
                // a write has no file there to act on.
                ken_host::ResolvedV1::Held {
                    directory,
                    is_root: false,
                } => {
                    return match op {
                        FsOpKind::Metadata
                        | FsOpKind::ChangeMode
                        | FsOpKind::SetTimes
                        | FsOpKind::ChangeOwner => {
                            Ok(Resolution::Existing(directory))
                        }
                        _ if writes_leaf => {
                            Err(ResolveError::Io(io::ErrorKind::IsADirectory.into()))
                        }
                        // A directory is no link. It may lack read permission,
                        // so it is not opened to say so.
                        FsOpKind::ReadLink => {
                            Err(ResolveError::Io(io::ErrorKind::InvalidInput.into()))
                        }
                        _ => reopened(&directory),
                    };
                }
                // A write or an append gets the entry as it is held, and opens it.
                ken_host::ResolvedV1::Reached(entry) => {
                    if refuses_held_link(op, last) {
                        refuse_held_link(&entry, last)?;
                    }
                    if op != FsOpKind::Read {
                        return Ok(Resolution::Existing(entry));
                    }
                    return ken_host::open_reached_v1(&entry)
                        .map(Resolution::Existing)
                        .map_err(|error| ResolveError::Io(error.into_io_error()));
                }
            };
            if op.resolves_parent() {
                // A remove through a directory leaf first probes that leaf,
                // before it touches the entry, and refuses only on ENOTDIR (a
                // regular file, symlink or other non-directory). A directory,
                // readable or not, or a missing leaf takes the base path. A
                // created directory already satisfies the rule, and a rename
                // probes its source only after both sides resolve.
                if directory_leaf && matches!(op, FsOpKind::RemoveFile | FsOpKind::RemoveDirectory)
                {
                    if let Err(error) = probe_directory_handle(&parent, &name) {
                        if error.kind() == io::ErrorKind::NotADirectory {
                            return Err(ResolveError::Io(error));
                        }
                    }
                }
                // The walk has followed every link here, so this is a
                // directory, which is no link, or an error.
                if directory_leaf && op == FsOpKind::ReadLink {
                    probe_directory_handle(&parent, &name)?;
                    return Err(ResolveError::Io(io::ErrorKind::InvalidInput.into()));
                }
                return Ok(Resolution::Parent(parent, name));
            }
            // A write opens nothing here: it resolves to its parent and leaf,
            // and the operation then makes the one open it needs. Through a
            // directory leaf it only learns the refusal, with a probe that
            // needs no permission on the leaf: a directory, readable or not,
            // is EISDIR, as opening `d/` for writing is on Linux.
            if writes_leaf {
                if !directory_leaf {
                    return Ok(Resolution::Parent(parent, name));
                }
                return Err(ResolveError::Io(
                    match probe_directory_handle(&parent, &name) {
                        Ok(()) => io::ErrorKind::IsADirectory.into(),
                        Err(error) => error,
                    },
                ));
            }
            // The leaf of an operation that describes or changes the entry is only
            // held, never opened for reading.
            let holds_leaf = matches!(
                op,
                FsOpKind::Metadata
                    | FsOpKind::ChangeMode
                    | FsOpKind::SetTimes
                    | FsOpKind::ChangeOwner
            );
            let request = match (holds_leaf, directory_leaf || op == FsOpKind::Enumerate) {
                (true, true) => HostOpenRequest::MetadataDirectory,
                (true, false) => HostOpenRequest::Metadata,
                (false, true) => HostOpenRequest::ReadDirectory,
                (false, false) => HostOpenRequest::Read,
            };
            let handle = openat_handle(&parent, &name, request)?;
            // The hold succeeds on a link that the walk left alone or that
            // appeared after it.
            if refuses_held_link(op, last) {
                refuse_held_link(&handle, last)?;
            }
            Ok(Resolution::Existing(handle))
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (root, target, op, last, symlink);
            Err(ResolveError::Io(host_abi_unsupported()))
        }
    }

    fn fs_read_at(&mut self, handle: &Self::Handle) -> io::Result<Vec<u8>> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::read(handle)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = handle;
            Err(host_abi_unsupported())
        }
    }

    fn fs_write_at(
        &mut self,
        handle: &Self::Handle,
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            // This host resolves every other write to a parent and leaf.
            Ok(ken_host::write_reached_v1(handle, policy.into(), bytes)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (handle, policy, bytes);
            Err(host_abi_unsupported())
        }
    }

    fn fs_create_file_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            let request = match policy {
                HostCreatePolicy::CreateNew => HostOpenRequest::CreateNew,
                HostCreatePolicy::CreateNewPrivate => HostOpenRequest::CreateNewPrivate,
                HostCreatePolicy::CreateOrTruncate => HostOpenRequest::CreateOrTruncate,
                // Exclusive, so an existing entry is kept without being
                // opened, even one that has just appeared.
                HostCreatePolicy::CreateOrKeep => HostOpenRequest::CreateNew,
            };
            if policy == HostCreatePolicy::CreateOrTruncate && names_fifo(parent, leaf)? {
                return Err(io::Error::from(io::ErrorKind::InvalidInput));
            }
            match openat_handle(parent, leaf, request) {
                Ok(handle) => Ok(ken_host::write_new(&handle, bytes)?),
                Err(error)
                    if policy == HostCreatePolicy::CreateOrKeep
                        && error.kind() == io::ErrorKind::AlreadyExists =>
                {
                    match probe_directory_handle(parent, leaf) {
                        Ok(()) => Err(io::Error::from(io::ErrorKind::IsADirectory)),
                        Err(_) => Ok(()),
                    }
                }
                Err(error) => Err(error),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (parent, leaf, policy, bytes);
            Err(host_abi_unsupported())
        }
    }

    fn fs_append_at(&mut self, handle: &Self::Handle, bytes: &[u8]) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            // This host resolves every other append to a parent and leaf.
            Ok(ken_host::append_reached_v1(handle, bytes)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (handle, bytes);
            Err(host_abi_unsupported())
        }
    }

    fn fs_create_append_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        bytes: &[u8],
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            if names_fifo(parent, leaf)? {
                return Err(ken_host::fifo_has_no_offset_v1());
            }
            let handle = openat_handle(parent, leaf, HostOpenRequest::AppendOrCreate)?;
            Ok(ken_host::append(&handle, bytes)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (parent, leaf, bytes);
            Err(host_abi_unsupported())
        }
    }

    fn fs_metadata_at(&mut self, handle: &Self::Handle) -> io::Result<HostFileMetadata> {
        #[cfg(target_os = "linux")]
        {
            ken_host::file_metadata_v1(handle).map_err(ken_host::HostError::into_io_error)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = handle;
            Err(host_abi_unsupported())
        }
    }

    fn fs_read_link_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<Vec<u8>> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::readlink_at(parent, &PathComponent::new(leaf)?)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (parent, leaf);
            Err(host_abi_unsupported())
        }
    }

    fn fs_create_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        private: bool,
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::create_directory(
                parent,
                &PathComponent::new(leaf)?,
                private,
            )?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (parent, leaf, private);
            Err(host_abi_unsupported())
        }
    }

    fn fs_remove_file_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::remove(
                parent,
                &PathComponent::new(leaf)?,
                RemoveKind::File,
            )?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (parent, leaf);
            Err(host_abi_unsupported())
        }
    }

    fn fs_remove_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        recursive: bool,
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            if recursive {
                return Ok(ken_host::remove_directory_tree(
                    parent,
                    &PathComponent::new(leaf)?,
                )?);
            }
            Ok(ken_host::remove(
                parent,
                &PathComponent::new(leaf)?,
                RemoveKind::Directory,
            )?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (parent, leaf, recursive);
            Err(host_abi_unsupported())
        }
    }

    fn fs_rename_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::rename(
                from_parent,
                &PathComponent::new(from_leaf)?,
                to_parent,
                &PathComponent::new(to_leaf)?,
            )?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (from_parent, from_leaf, to_parent, to_leaf);
            Err(host_abi_unsupported())
        }
    }

    fn fs_create_symbolic_link_at(
        &mut self,
        text: &[u8],
        parent: &Self::Handle,
        leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            let leaf = PathComponent::new(leaf)?;
            Ok(ken_host::create_symbolic_link(text, parent, &leaf, directory_leaf)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (text, parent, leaf, directory_leaf);
            Err(host_abi_unsupported())
        }
    }

    fn fs_create_hard_link_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::create_hard_link(
                from_parent,
                &PathComponent::new(from_leaf)?,
                to_parent,
                &PathComponent::new(to_leaf)?,
                directory_leaf,
            )?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (from_parent, from_leaf, to_parent, to_leaf, directory_leaf);
            Err(host_abi_unsupported())
        }
    }

    fn fs_probe_directory_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            probe_directory_handle(parent, leaf)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (parent, leaf);
            Err(host_abi_unsupported())
        }
    }

    fn fs_set_times_at(
        &mut self,
        handle: &Self::Handle,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::set_times(handle, accessed, modified)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (handle, accessed, modified);
            Err(host_abi_unsupported())
        }
    }

    fn fs_change_owner_at(
        &mut self,
        handle: &Self::Handle,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
    ) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::change_owner(handle, owner, group)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (handle, owner, group);
            Err(host_abi_unsupported())
        }
    }

    fn fs_change_mode_at(&mut self, handle: &Self::Handle, mode: u16) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        {
            Ok(ken_host::change_mode(handle, mode)?)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (handle, mode);
            Err(host_abi_unsupported())
        }
    }
}

/// Deterministic in-memory Console provider used by tests and embedding.
pub struct CaptureHost {
    stdin: Vec<u8>,
    stdin_cursor: usize,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    terminals: [bool; 3],
    closed: [bool; 3],
    trace: Vec<ConsoleTrace>,
    clock_script: Vec<BigInt>,
    clock_cursor: usize,
    monotonic_script: Vec<BigInt>,
    monotonic_cursor: usize,
    clock_trace: Vec<ClockTrace>,
    fs_nodes: BTreeMap<VfsNodeId, VirtualFsNode>,
    fs_modes: BTreeMap<VfsNodeId, u16>,
    fs_metadata_script: BTreeMap<VfsNodeId, HostFileMetadata>,
    fs_entries: BTreeMap<(VfsNodeId, Vec<u8>), VfsNodeId>,
    /// One of the names of each node; a file or a link may have others.
    fs_parents: BTreeMap<VfsNodeId, (VfsNodeId, Vec<u8>)>,
    next_fs_node: VfsNodeId,
    fs_trace: Vec<FsTrace>,
    fs_denials: Vec<CapabilityDenied>,
    fs_resolve_count: usize,
    after_resolve_replace: Option<CaptureAfterResolveReplace>,
}

struct CaptureAfterResolveReplace {
    from: Vec<u8>,
    to: Vec<u8>,
    replacement_file: Vec<u8>,
    replacement_bytes: Vec<u8>,
}

impl CaptureHost {
    pub fn new(stdin: Vec<u8>) -> Self {
        Self {
            stdin,
            stdin_cursor: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
            terminals: [false; 3],
            closed: [false; 3],
            trace: Vec::new(),
            clock_script: vec![BigInt::from(0)],
            clock_cursor: 0,
            monotonic_script: vec![BigInt::from(0)],
            monotonic_cursor: 0,
            clock_trace: Vec::new(),
            fs_nodes: [(0, VirtualFsNode::Directory)].into_iter().collect(),
            fs_modes: [(0, 0o755)].into_iter().collect(),
            fs_metadata_script: BTreeMap::new(),
            fs_entries: BTreeMap::new(),
            fs_parents: BTreeMap::new(),
            next_fs_node: 1,
            fs_trace: Vec::new(),
            fs_denials: Vec::new(),
            fs_resolve_count: 0,
            after_resolve_replace: None,
        }
    }

    pub fn set_terminal(&mut self, stream: ConsoleStream, value: bool) {
        self.terminals[stream_index(stream)] = value;
    }

    pub fn close(&mut self, stream: ConsoleStream) {
        self.closed[stream_index(stream)] = true;
    }

    /// What a write or a flush of `stream` acts on. Standard input is no
    /// output, whether it is open or closed.
    fn scripted_output(&mut self, stream: ConsoleStream) -> io::Result<&mut Vec<u8>> {
        let closed = self.closed[stream_index(stream)];
        match stream {
            ConsoleStream::Stdin => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream is not writable",
            )),
            _ if closed => Err(io::Error::from(io::ErrorKind::BrokenPipe)),
            ConsoleStream::Stdout => Ok(&mut self.stdout),
            ConsoleStream::Stderr => Ok(&mut self.stderr),
        }
    }

    pub fn stdout(&self) -> &[u8] {
        &self.stdout
    }

    pub fn stderr(&self) -> &[u8] {
        &self.stderr
    }

    pub fn trace(&self) -> &[ConsoleTrace] {
        &self.trace
    }

    /// Replace the deterministic wall-clock script. After the script is
    /// exhausted, reads remain fixed at its final value.
    pub fn set_clock_script(&mut self, nanoseconds: impl IntoIterator<Item = i128>) {
        self.clock_script = nanoseconds.into_iter().map(BigInt::from).collect();
        if self.clock_script.is_empty() {
            self.clock_script.push(BigInt::from(0));
        }
        self.clock_cursor = 0;
        self.clock_trace.clear();
    }

    /// Configure one fixed wall-clock value for every read.
    pub fn set_fixed_clock(&mut self, nanoseconds: i128) {
        self.set_clock_script([nanoseconds]);
    }

    /// Script the monotonic source independently of the wall clock. The two
    /// are separate scripts precisely so a test can move the wall clock
    /// BACKWARDS while the monotonic readings keep advancing -- the
    /// observation AC-2 requires.
    pub fn set_monotonic_script(&mut self, nanoseconds: impl IntoIterator<Item = i128>) {
        self.monotonic_script = nanoseconds.into_iter().map(BigInt::from).collect();
        if self.monotonic_script.is_empty() {
            self.monotonic_script.push(BigInt::from(0));
        }
        self.monotonic_cursor = 0;
        self.clock_trace.clear();
    }

    pub fn clock_trace(&self) -> &[ClockTrace] {
        &self.clock_trace
    }

    pub fn insert_file(&mut self, path: impl Into<Vec<u8>>, bytes: impl Into<Vec<u8>>) {
        self.insert_virtual(path.into(), VirtualFsNode::File(bytes.into()));
    }

    pub fn insert_directory(&mut self, path: impl Into<Vec<u8>>) {
        self.insert_virtual(path.into(), VirtualFsNode::Directory);
    }

    pub fn insert_symlink(&mut self, path: impl Into<Vec<u8>>, target: impl Into<Vec<u8>>) {
        self.insert_virtual(path.into(), VirtualFsNode::Symlink(target.into()));
    }

    pub fn fs_nodes(&self) -> BTreeMap<Vec<u8>, VirtualFsNode> {
        self.fs_nodes
            .iter()
            .filter_map(|(id, node)| {
                if *id == 0 {
                    None
                } else {
                    Some((self.virtual_path(*id), node.clone()))
                }
            })
            .collect()
    }

    /// Override the observation at an existing virtual node, without touching real-host policy.
    pub fn script_fs_metadata(
        &mut self,
        path: &[u8],
        metadata: HostFileMetadata,
    ) -> io::Result<()> {
        let id = self
            .fs_nodes
            .keys()
            .copied()
            .find(|id| self.virtual_path(*id) == path)
            .ok_or(io::ErrorKind::NotFound)?;
        self.fs_metadata_script.insert(id, metadata);
        Ok(())
    }

    pub fn fs_mode(&self, path: &[u8]) -> Option<u16> {
        self.fs_nodes.iter().find_map(|(id, _)| {
            (self.virtual_path(*id) == path)
                .then(|| self.fs_modes.get(id).copied())
                .flatten()
        })
    }

    pub fn fs_trace(&self) -> &[FsTrace] {
        &self.fs_trace
    }

    pub fn fs_denials(&self) -> &[CapabilityDenied] {
        &self.fs_denials
    }

    pub fn fs_resolve_count(&self) -> usize {
        self.fs_resolve_count
    }

    pub fn replace_subtree_after_next_resolve(
        &mut self,
        from: impl Into<Vec<u8>>,
        to: impl Into<Vec<u8>>,
        replacement_file: impl Into<Vec<u8>>,
        replacement_bytes: impl Into<Vec<u8>>,
    ) {
        self.after_resolve_replace = Some(CaptureAfterResolveReplace {
            from: from.into(),
            to: to.into(),
            replacement_file: replacement_file.into(),
            replacement_bytes: replacement_bytes.into(),
        });
    }

    pub fn mint_fs_cap(&self, authority: capabilities::Authority) -> capabilities::Cap {
        self.mint_scoped_fs_cap(
            authority,
            b"",
            if authority == capabilities::AUTH_FULL_ACCESS {
                capabilities::RightSet::ALL
            } else if authority == capabilities::AUTH_READ_ONLY {
                capabilities::RightSet::READ
                    .union(capabilities::RightSet::ENUMERATE)
                    .union(capabilities::RightSet::METADATA)
            } else {
                capabilities::RightSet::NONE
            },
            capabilities::SymlinkPolicy::NoFollow,
        )
        .expect("capture root exists")
    }

    pub fn mint_scoped_fs_cap(
        &self,
        authority: capabilities::Authority,
        path: &[u8],
        rights: capabilities::RightSet,
        symlink: capabilities::SymlinkPolicy,
    ) -> io::Result<capabilities::Cap> {
        let mut node = 0;
        let mut lineage = vec![capabilities::FsIdentity::Virtual(0)];
        for component in path
            .split(|byte| *byte == b'/')
            .filter(|part| !part.is_empty())
        {
            node = *self
                .fs_entries
                .get(&(node, component.to_vec()))
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
            lineage.push(capabilities::FsIdentity::Virtual(node));
        }
        Ok(capabilities::Cap::mint_scoped(
            authority,
            "FS",
            capabilities::FsScope {
                rights,
                root: capabilities::FsHandle::Virtual(node),
                names: capabilities::FsNames::FromRoot,
                lineage,
                symlink,
                empty: false,
            },
        ))
    }

    fn insert_virtual(&mut self, path: Vec<u8>, node: VirtualFsNode) -> VfsNodeId {
        let mut parent = 0;
        let components: Vec<_> = path
            .split(|byte| *byte == b'/')
            .filter(|part| !part.is_empty())
            .map(<[u8]>::to_vec)
            .collect();
        let (leaf, ancestors) = components.split_last().expect("virtual path is non-empty");
        for component in ancestors {
            parent = if let Some(id) = self.fs_entries.get(&(parent, component.clone())) {
                *id
            } else {
                let id = self.next_fs_node;
                self.next_fs_node += 1;
                self.fs_nodes.insert(id, VirtualFsNode::Directory);
                self.fs_modes.insert(id, 0o755);
                self.fs_entries.insert((parent, component.clone()), id);
                self.fs_parents.insert(id, (parent, component.clone()));
                id
            };
        }
        if let Some(id) = self.fs_entries.get(&(parent, leaf.clone())).copied() {
            self.fs_nodes.insert(id, node);
            self.fs_modes.insert(
                id,
                if matches!(self.fs_nodes.get(&id), Some(VirtualFsNode::Directory)) {
                    0o755
                } else {
                    0o644
                },
            );
            id
        } else {
            let id = self.next_fs_node;
            self.next_fs_node += 1;
            self.fs_nodes.insert(id, node);
            self.fs_modes.insert(
                id,
                if matches!(self.fs_nodes.get(&id), Some(VirtualFsNode::Directory)) {
                    0o755
                } else {
                    0o644
                },
            );
            self.fs_entries.insert((parent, leaf.clone()), id);
            self.fs_parents.insert(id, (parent, leaf.clone()));
            id
        }
    }

    fn path_in(&self, parent: VfsNodeId, leaf: &[u8]) -> Vec<u8> {
        let mut path = self.virtual_path(parent);
        if !path.is_empty() {
            path.push(b'/');
        }
        path.extend_from_slice(leaf);
        path
    }

    /// Takes one name away. The node goes with its last name.
    fn unlink(&mut self, parent: VfsNodeId, leaf: &[u8]) {
        let Some(id) = self.fs_entries.remove(&(parent, leaf.to_vec())) else {
            return;
        };
        let other = self.fs_entries.iter().find(|(_, node)| **node == id);
        match other.map(|(name, _)| name.clone()) {
            Some(name) => {
                self.fs_parents.insert(id, name);
            }
            None => {
                self.fs_parents.remove(&id);
                self.fs_nodes.remove(&id);
                self.fs_modes.remove(&id);
            }
        }
    }

    /// Refuses a name for a new entry as the kernel does.
    fn free_name(&self, parent: VfsNodeId, leaf: &[u8], directory_leaf: bool) -> io::Result<()> {
        if self.fs_entries.contains_key(&(parent, leaf.to_vec())) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if directory_leaf {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(())
    }

    fn virtual_path(&self, mut node: VfsNodeId) -> Vec<u8> {
        let mut parts = Vec::new();
        while let Some((parent, name)) = self.fs_parents.get(&node) {
            parts.push(name.clone());
            node = *parent;
        }
        parts.reverse();
        parts.join(&b'/')
    }

    fn parent_and_leaf(&self, path: &[u8]) -> Option<(VfsNodeId, Vec<u8>)> {
        let mut parts = path
            .split(|byte| *byte == b'/')
            .filter(|part| !part.is_empty())
            .peekable();
        let mut parent = 0;
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                return Some((parent, part.to_vec()));
            }
            parent = *self.fs_entries.get(&(parent, part.to_vec()))?;
        }
        None
    }
}

impl ken_host::LinkTreeV1 for CaptureHost {
    type Dir = VfsNodeId;

    fn link(
        &self,
        directory: &VfsNodeId,
        name: &[u8],
    ) -> Result<Option<ken_host::LinkV1>, ken_host::FileErrorCauseV1> {
        let node = self
            .fs_entries
            .get(&(*directory, name.to_vec()))
            .and_then(|id| self.fs_nodes.get(id));
        Ok(match node {
            // This model has no owners, so every link may be read and none is
            // another user's.
            Some(VirtualFsNode::Symlink(text)) => Some(ken_host::LinkV1 {
                text: Ok(text.clone()),
                may_follow: true,
            }),
            Some(VirtualFsNode::File(_) | VirtualFsNode::Directory) | None => None,
        })
    }

    fn enter(
        &self,
        directory: &VfsNodeId,
        name: &[u8],
    ) -> Result<VfsNodeId, ken_host::FileErrorCauseV1> {
        let refused = |identity| Err(ken_host::FileErrorCauseV1::Io(identity));
        let Some(id) = self.fs_entries.get(&(*directory, name.to_vec())) else {
            return refused(ken_host::IoErrorIdentityV1::NotFound);
        };
        match self.fs_nodes.get(id) {
            Some(VirtualFsNode::Directory) => Ok(*id),
            Some(_) => refused(ken_host::IoErrorIdentityV1::NotDirectory),
            None => refused(ken_host::IoErrorIdentityV1::NotFound),
        }
    }

    fn own_entry(&self, directory: &VfsNodeId) -> Result<VfsNodeId, ken_host::FileErrorCauseV1> {
        // Permission bits do not restrict this model.
        Ok(*directory)
    }

    fn parent(&self, directory: &VfsNodeId) -> Result<VfsNodeId, ken_host::FileErrorCauseV1> {
        Ok(self.fs_parents.get(directory).map_or(*directory, |(parent, _)| *parent))
    }

    fn on_proc(&self, _directory: &VfsNodeId) -> Result<bool, ken_host::FileErrorCauseV1> {
        Ok(false)
    }

    fn follow(
        &self,
        _directory: &VfsNodeId,
        _name: &[u8],
        _directory_leaf: bool,
    ) -> Result<VfsNodeId, ken_host::FileErrorCauseV1> {
        Err(ken_host::FileErrorCauseV1::Io(ken_host::IoErrorIdentityV1::Unsupported))
    }
}

impl HostHandler for CaptureHost {
    type Handle = VfsNodeId;

    fn mint_fs_cap(&self, authority: capabilities::Authority) -> capabilities::Cap {
        CaptureHost::mint_fs_cap(self, authority)
    }

    fn mint_fs_cap_for_root(
        &self,
        authority: capabilities::Authority,
        root: &capabilities::FsRootSpec,
        symlink: capabilities::SymlinkPolicy,
        effective_uid: ken_host::EffectiveUidSnapshotV1,
    ) -> io::Result<capabilities::Cap> {
        let _ = effective_uid;
        match root {
            capabilities::FsRootSpec::ExecutionStartCwd(suffix) => self.mint_scoped_fs_cap(
                authority,
                suffix,
                capabilities::rights_for_authority(authority),
                symlink,
            ),
            capabilities::FsRootSpec::Absolute(_) => {
                Err(io::Error::from(io::ErrorKind::Unsupported))
            }
            capabilities::FsRootSpec::EffectiveUserHome(_) => {
                Err(io::Error::from(io::ErrorKind::Unsupported))
            }
        }
    }

    fn console_read(&mut self, stream: ConsoleStream, limit: usize) -> io::Result<HostRead> {
        self.trace.push(ConsoleTrace::Read { stream, limit });
        if stream != ConsoleStream::Stdin {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream is not readable",
            ));
        }
        if self.stdin_cursor >= self.stdin.len() {
            return Ok(HostRead::Eof);
        }
        let end = self
            .stdin_cursor
            .saturating_add(limit)
            .min(self.stdin.len());
        let bytes = self.stdin[self.stdin_cursor..end].to_vec();
        self.stdin_cursor = end;
        Ok(HostRead::Chunk(bytes))
    }

    fn console_write(&mut self, stream: ConsoleStream, bytes: &[u8]) -> io::Result<()> {
        self.trace.push(ConsoleTrace::Write {
            stream,
            bytes: bytes.to_vec(),
        });
        self.scripted_output(stream)?.extend_from_slice(bytes);
        Ok(())
    }

    fn console_flush(&mut self, stream: ConsoleStream) -> io::Result<()> {
        self.trace.push(ConsoleTrace::Flush { stream });
        self.scripted_output(stream).map(|_| ())
    }

    fn console_is_terminal(&mut self, stream: ConsoleStream) -> bool {
        self.trace.push(ConsoleTrace::IsTerminal { stream });
        self.terminals[stream_index(stream)]
    }

    fn clock_wall_now(&mut self) -> BigInt {
        let index = self.clock_cursor.min(self.clock_script.len() - 1);
        let nanoseconds = self.clock_script[index].clone();
        self.clock_cursor = self.clock_cursor.saturating_add(1);
        self.clock_trace.push(ClockTrace::WallNow {
            nanoseconds: nanoseconds.clone(),
        });
        nanoseconds
    }

    fn clock_monotonic_now(&mut self) -> BigInt {
        let index = self.monotonic_cursor.min(self.monotonic_script.len() - 1);
        let nanoseconds = self.monotonic_script[index].clone();
        self.monotonic_cursor = self.monotonic_cursor.saturating_add(1);
        self.clock_trace.push(ClockTrace::MonotonicNow {
            nanoseconds: nanoseconds.clone(),
        });
        nanoseconds
    }

    fn clock_sleep_until(&mut self, deadline: BigInt) {
        // A scripted host never really suspends; it records the deadline so a
        // test can assert the value the caller passed was the value honoured.
        self.clock_trace.push(ClockTrace::SleepUntil { deadline });
    }

    fn entropy_random_bytes(&mut self, count: u64) -> io::Result<Vec<u8>> {
        // Deterministic stand-in for the kernel source. It is NOT a PRNG the
        // production path could ever reach -- it exists only so a test can
        // bind an exact byte string.
        Ok((0..count).map(|index| index as u8).collect())
    }

    fn fs_denied(&mut self, denial: CapabilityDenied) {
        self.fs_denials.push(denial);
    }

    fn fs_after_resolve(&mut self) {
        let Some(replacement) = self.after_resolve_replace.take() else {
            return;
        };
        let (from_parent, from_leaf) = self
            .parent_and_leaf(&replacement.from)
            .expect("hook source parent exists");
        let (to_parent, to_leaf) = self
            .parent_and_leaf(&replacement.to)
            .expect("hook destination parent exists");
        let node = self
            .fs_entries
            .remove(&(from_parent, from_leaf))
            .expect("hook source exists");
        self.fs_entries.insert((to_parent, to_leaf.clone()), node);
        self.fs_parents.insert(node, (to_parent, to_leaf));
        self.insert_directory(replacement.from);
        self.insert_file(replacement.replacement_file, replacement.replacement_bytes);
    }

    fn fs_resolve(
        &mut self,
        root: &capabilities::FsHandle,
        target: &FsTarget,
        op: FsOpKind,
        last: ken_host::LastLinkV1,
        symlink: capabilities::SymlinkPolicy,
    ) -> Result<Resolution<Self::Handle>, ResolveError> {
        self.fs_resolve_count += 1;
        let writes_leaf = matches!(op, FsOpKind::Write | FsOpKind::Append);
        let from = target
            .walk_from(root, |handle| match handle {
                capabilities::FsHandle::Virtual(node) => Some(*node),
                capabilities::FsHandle::Posix(_) => None,
            })
            .map_err(resolve_error)?;
        let (parent, name, directory_leaf) = match ken_host::walk_scoped_v1(
            &*self,
            from,
            &target.steps,
            target.suffix,
            last,
            symlink,
        )
        .map_err(resolve_error)?
        {
            ken_host::ResolvedV1::Named {
                parent,
                name,
                directory,
            } => (parent, name, directory),
            ken_host::ResolvedV1::Held { is_root: true, .. }
                if !matches!(
                    op,
                    FsOpKind::Metadata
                        | FsOpKind::Read
                        | FsOpKind::Enumerate
                        | FsOpKind::ChangeMode
                        | FsOpKind::SetTimes
                        | FsOpKind::ChangeOwner
                ) =>
            {
                return Err(ResolveError::Io(io::ErrorKind::InvalidInput.into()));
            }
            ken_host::ResolvedV1::Held { directory, .. }
            | ken_host::ResolvedV1::Reached(directory) => {
                return Ok(Resolution::Existing(directory));
            }
        };
        let child = self.fs_entries.get(&(parent, name.clone())).copied();
        let node = child.and_then(|id| self.fs_nodes.get(&id));
        let is_directory = matches!(node, Some(VirtualFsNode::Directory));
        let refused = |kind: io::ErrorKind| Err(ResolveError::Io(kind.into()));
        if op.resolves_parent() {
            if directory_leaf
                && matches!(op, FsOpKind::RemoveFile | FsOpKind::RemoveDirectory)
                && node.is_some()
                && !is_directory
            {
                return refused(io::ErrorKind::NotADirectory);
            }
            if directory_leaf && op == FsOpKind::ReadLink {
                return refused(match node {
                    Some(_) if is_directory => io::ErrorKind::InvalidInput,
                    Some(_) => io::ErrorKind::NotADirectory,
                    None => io::ErrorKind::NotFound,
                });
            }
            return Ok(Resolution::Parent(parent, name));
        }
        match (child, node) {
            (Some(_), Some(_)) if directory_leaf && !is_directory => {
                refused(io::ErrorKind::NotADirectory)
            }
            (Some(_), Some(_)) if directory_leaf && writes_leaf => {
                refused(io::ErrorKind::IsADirectory)
            }
            (Some(_), Some(VirtualFsNode::Symlink(_))) if refuses_held_link(op, last) => {
                Err(resolve_error(last.held_link_refusal()))
            }
            // Only a create-new write arrives here with a link, which it must
            // find in its place.
            (Some(_), Some(VirtualFsNode::Symlink(_))) if writes_leaf => {
                Ok(Resolution::Parent(parent, name))
            }
            (Some(child), Some(_)) => Ok(Resolution::Existing(child)),
            _ if writes_leaf && !directory_leaf => Ok(Resolution::Parent(parent, name)),
            _ => refused(io::ErrorKind::NotFound),
        }
    }

    fn fs_read_at(&mut self, handle: &Self::Handle) -> io::Result<Vec<u8>> {
        self.fs_trace.push(FsTrace::ReadFile {
            path: self.virtual_path(*handle),
        });
        match self.fs_nodes.get(handle) {
            Some(VirtualFsNode::File(bytes)) => Ok(bytes.clone()),
            Some(VirtualFsNode::Directory) => Err(io::Error::from(io::ErrorKind::IsADirectory)),
            _ => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }

    fn fs_write_at(
        &mut self,
        handle: &Self::Handle,
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        let path = self.virtual_path(*handle);
        self.fs_trace.push(FsTrace::WriteFile {
            path,
            policy,
            bytes: bytes.to_vec(),
        });
        match self.fs_nodes.get_mut(handle) {
            Some(VirtualFsNode::File(contents)) => match policy {
                HostCreatePolicy::CreateNew | HostCreatePolicy::CreateNewPrivate => {
                    Err(io::Error::from(io::ErrorKind::AlreadyExists))
                }
                HostCreatePolicy::CreateOrKeep => Ok(()),
                HostCreatePolicy::CreateOrTruncate => {
                    *contents = bytes.to_vec();
                    Ok(())
                }
            },
            Some(VirtualFsNode::Directory) => Err(io::Error::from(io::ErrorKind::IsADirectory)),
            _ => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }

    fn fs_create_file_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        policy: HostCreatePolicy,
        bytes: &[u8],
    ) -> io::Result<()> {
        let mut path = self.virtual_path(*parent);
        if !path.is_empty() {
            path.push(b'/');
        }
        path.extend_from_slice(leaf);
        self.fs_trace.push(FsTrace::WriteFile {
            path,
            policy,
            bytes: bytes.to_vec(),
        });
        if self.fs_entries.contains_key(&(*parent, leaf.to_vec())) {
            return if policy == HostCreatePolicy::CreateOrKeep {
                Ok(())
            } else {
                Err(io::Error::from(io::ErrorKind::AlreadyExists))
            };
        }
        let id = self.next_fs_node;
        self.next_fs_node += 1;
        self.fs_nodes
            .insert(id, VirtualFsNode::File(bytes.to_vec()));
        let private = policy == HostCreatePolicy::CreateNewPrivate;
        self.fs_modes.insert(id, if private { 0o600 } else { 0o644 });
        self.fs_entries.insert((*parent, leaf.to_vec()), id);
        self.fs_parents.insert(id, (*parent, leaf.to_vec()));
        Ok(())
    }

    fn fs_append_at(&mut self, handle: &Self::Handle, bytes: &[u8]) -> io::Result<()> {
        let path = self.virtual_path(*handle);
        self.fs_trace.push(FsTrace::AppendFile {
            path,
            bytes: bytes.to_vec(),
        });
        match self.fs_nodes.get_mut(handle) {
            Some(VirtualFsNode::File(contents)) => {
                contents.extend_from_slice(bytes);
                Ok(())
            }
            Some(VirtualFsNode::Directory) => Err(io::Error::from(io::ErrorKind::IsADirectory)),
            _ => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }

    fn fs_create_append_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        bytes: &[u8],
    ) -> io::Result<()> {
        self.fs_create_file_at(parent, leaf, HostCreatePolicy::CreateOrTruncate, bytes)
    }

    fn fs_metadata_at(&mut self, handle: &Self::Handle) -> io::Result<HostFileMetadata> {
        self.fs_trace.push(FsTrace::Metadata {
            path: self.virtual_path(*handle),
        });
        let (size, kind) = match self.fs_nodes.get(handle) {
            Some(VirtualFsNode::File(bytes)) => (bytes.len() as u64, ken_host::FsNodeKindV1::File),
            Some(VirtualFsNode::Directory) => (0, ken_host::FsNodeKindV1::Directory),
            Some(VirtualFsNode::Symlink(target)) => {
                (target.len() as u64, ken_host::FsNodeKindV1::Symlink)
            }
            None => return Err(io::ErrorKind::NotFound.into()),
        };
        if let Some(observation) = self.fs_metadata_script.get(handle) {
            return Ok(observation.clone());
        }
        let mut metadata = HostFileMetadata::without_optional_fields(size, kind, 0, 0);
        metadata.mode = self.fs_modes.get(handle).copied().map(u64::from);
        Ok(metadata)
    }

    fn fs_read_link_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<Vec<u8>> {
        let Some(id) = self.fs_entries.get(&(*parent, leaf.to_vec())).copied() else {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        };
        self.fs_trace.push(FsTrace::ReadLink {
            path: self.virtual_path(id),
        });
        match self.fs_nodes.get(&id) {
            Some(VirtualFsNode::Symlink(text)) => Ok(text.clone()),
            _ => Err(io::Error::from(io::ErrorKind::InvalidInput)),
        }
    }

    fn fs_create_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        private: bool,
    ) -> io::Result<()> {
        let mut path = self.virtual_path(*parent);
        if !path.is_empty() {
            path.push(b'/');
        }
        path.extend_from_slice(leaf);
        self.fs_trace.push(FsTrace::CreateDirectory { path, private });
        if self.fs_entries.contains_key(&(*parent, leaf.to_vec())) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        let id = self.next_fs_node;
        self.next_fs_node += 1;
        self.fs_nodes.insert(id, VirtualFsNode::Directory);
        self.fs_modes
            .insert(id, if private { 0o700 } else { 0o755 });
        self.fs_entries.insert((*parent, leaf.to_vec()), id);
        self.fs_parents.insert(id, (*parent, leaf.to_vec()));
        Ok(())
    }

    fn fs_remove_file_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        let Some(id) = self.fs_entries.get(&(*parent, leaf.to_vec())).copied() else {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        };
        let path = self.path_in(*parent, leaf);
        self.fs_trace.push(FsTrace::RemoveFile { path });
        if matches!(self.fs_nodes.get(&id), Some(VirtualFsNode::Directory)) {
            return Err(io::Error::from(io::ErrorKind::IsADirectory));
        }
        self.unlink(*parent, leaf);
        Ok(())
    }

    fn fs_remove_directory_at(
        &mut self,
        parent: &Self::Handle,
        leaf: &[u8],
        recursive: bool,
    ) -> io::Result<()> {
        let Some(id) = self.fs_entries.get(&(*parent, leaf.to_vec())).copied() else {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        };
        let path = self.virtual_path(id);
        self.fs_trace
            .push(FsTrace::RemoveDirectory { path, recursive });
        if !matches!(self.fs_nodes.get(&id), Some(VirtualFsNode::Directory)) {
            return Err(io::Error::from(io::ErrorKind::NotADirectory));
        }
        let children: Vec<_> = self
            .fs_entries
            .iter()
            .filter_map(|((p, n), child)| (*p == id).then_some((n.clone(), *child)))
            .collect();
        if !recursive && !children.is_empty() {
            return Err(io::Error::from(io::ErrorKind::DirectoryNotEmpty));
        }
        fn remove_tree(host: &mut CaptureHost, id: VfsNodeId) {
            let children: Vec<_> = host
                .fs_entries
                .iter()
                .filter_map(|((p, n), child)| (*p == id).then_some((n.clone(), *child)))
                .collect();
            for (name, child) in children {
                remove_tree(host, child);
                host.unlink(id, &name);
            }
        }
        remove_tree(self, id);
        self.unlink(*parent, leaf);
        Ok(())
    }

    fn fs_rename_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
    ) -> io::Result<()> {
        let from_name = (*from_parent, from_leaf.to_vec());
        let to_name = (*to_parent, to_leaf.to_vec());
        let Some(id) = self.fs_entries.get(&from_name).copied() else {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        };
        self.fs_trace.push(FsTrace::Rename {
            from: self.path_in(*from_parent, from_leaf),
            to: self.path_in(*to_parent, to_leaf),
        });
        match self.fs_entries.get(&to_name).copied() {
            // As the kernel: a rename onto another name of the same file
            // changes nothing.
            Some(there) if there == id => return Ok(()),
            Some(there) if !matches!(self.fs_nodes.get(&there), Some(VirtualFsNode::Directory)) => {
                self.unlink(*to_parent, to_leaf);
            }
            _ => {}
        }
        self.fs_entries.remove(&from_name);
        self.fs_entries.insert(to_name.clone(), id);
        self.fs_parents.insert(id, to_name);
        Ok(())
    }

    fn fs_create_symbolic_link_at(
        &mut self,
        text: &[u8],
        parent: &Self::Handle,
        leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        self.fs_trace.push(FsTrace::CreateSymbolicLink {
            text: text.to_vec(),
            path: self.path_in(*parent, leaf),
        });
        // Linux's answers for a text that no link can have.
        match text.len() {
            0 => return Err(io::ErrorKind::NotFound.into()),
            1..=4095 => {}
            _ => return Err(io::Error::from_raw_os_error(36)),
        }
        self.free_name(*parent, leaf, directory_leaf)?;
        let id = self.next_fs_node;
        self.next_fs_node += 1;
        self.fs_nodes.insert(id, VirtualFsNode::Symlink(text.to_vec()));
        self.fs_entries.insert((*parent, leaf.to_vec()), id);
        self.fs_parents.insert(id, (*parent, leaf.to_vec()));
        Ok(())
    }

    fn fs_create_hard_link_at(
        &mut self,
        from_parent: &Self::Handle,
        from_leaf: &[u8],
        to_parent: &Self::Handle,
        to_leaf: &[u8],
        directory_leaf: bool,
    ) -> io::Result<()> {
        self.fs_trace.push(FsTrace::CreateHardLink {
            existing: self.path_in(*from_parent, from_leaf),
            path: self.path_in(*to_parent, to_leaf),
        });
        let from_name = (*from_parent, from_leaf.to_vec());
        let Some(id) = self.fs_entries.get(&from_name).copied() else {
            return Err(io::ErrorKind::NotFound.into());
        };
        self.free_name(*to_parent, to_leaf, directory_leaf)?;
        if matches!(self.fs_nodes.get(&id), Some(VirtualFsNode::Directory)) {
            // Linux's `EPERM`.
            return Err(io::Error::from_raw_os_error(1));
        }
        self.fs_entries.insert((*to_parent, to_leaf.to_vec()), id);
        Ok(())
    }

    fn fs_probe_directory_at(&mut self, parent: &Self::Handle, leaf: &[u8]) -> io::Result<()> {
        match self
            .fs_entries
            .get(&(*parent, leaf.to_vec()))
            .and_then(|id| self.fs_nodes.get(id))
        {
            Some(VirtualFsNode::Directory) => Ok(()),
            Some(_) => Err(io::Error::from(io::ErrorKind::NotADirectory)),
            None => Err(io::Error::from(io::ErrorKind::NotFound)),
        }
    }

    fn fs_change_mode_at(&mut self, handle: &Self::Handle, mode: u16) -> io::Result<()> {
        if !matches!(
            self.fs_nodes.get(handle),
            Some(VirtualFsNode::File(_) | VirtualFsNode::Directory)
        ) {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        self.fs_trace.push(FsTrace::ChangeMode {
            path: self.virtual_path(*handle),
            mode,
        });
        self.fs_modes.insert(*handle, mode);
        Ok(())
    }

    /// Only the trace tells of the times: a virtual entry has none.
    fn fs_set_times_at(
        &mut self,
        handle: &Self::Handle,
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
    ) -> io::Result<()> {
        if !self.fs_nodes.contains_key(handle) {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        self.fs_trace.push(FsTrace::SetTimes {
            path: self.virtual_path(*handle),
            accessed,
            modified,
        });
        Ok(())
    }

    /// Only the trace tells of the numbers: a virtual entry has none.
    fn fs_change_owner_at(
        &mut self,
        handle: &Self::Handle,
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
    ) -> io::Result<()> {
        if !self.fs_nodes.contains_key(handle) {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        self.fs_trace.push(FsTrace::ChangeOwner {
            path: self.virtual_path(*handle),
            owner,
            group,
        });
        Ok(())
    }
}

fn stream_index(stream: ConsoleStream) -> usize {
    match stream {
        ConsoleStream::Stdin => 0,
        ConsoleStream::Stdout => 1,
        ConsoleStream::Stderr => 2,
    }
}

/// Recursively strip `InL`/`InR` wrappers off an op value, returning the
/// innermost non-`Coproduct` base tag (`effect-composition` D3.2). `InL`/`InR`'s
/// `ctor_arity` = 2 params (`g,h`) + 1 arg (the payload) = 3, so the payload
/// sits at `op_args[2]` (this Coproduct-peel index is distinct from the FS arm's
/// own shifted `op_args[1]`/`[2]` — those index into the ALREADY-peeled base
/// op, not the `Coproduct` wrapper). Zero-wrapper trees (State/FS/Console alone)
/// pass through unchanged — a total no-op descent; `coproduct_ids = None` disables
/// peeling entirely (pre-composition callers, BV6).
fn peel_coproduct(mut op: EvalVal, coproduct_ids: Option<&CoproductIds>) -> EvalVal {
    let Some(coproduct_ids) = coproduct_ids else {
        return op;
    };
    loop {
        match &op {
            EvalVal::Ctor { id, args, .. }
                if *id == coproduct_ids.inl_id || *id == coproduct_ids.inr_id =>
            {
                match args.get(2) {
                    Some(payload) => op = payload.clone(),
                    // Malformed arity — leave as-is; the base-tag match below
                    // fails closed (UnknownEffect), never a panic.
                    None => return op,
                }
            }
            _ => return op,
        }
    }
}

/// Error returned by `run_io` (`42 §6`).
#[derive(Debug)]
pub enum RunIoError {
    /// A `Vis` node carried an op-tag outside the supported host algebra.
    UnknownEffect(EvalVal),
    /// The tree evaluated to `Unknown` (open hole, `42 §6.7`).
    UnknownTree,
    /// The tree is not an ITree `Ret`/`Vis` value.
    NotAnIOTree(EvalVal),
}

/// IDs for the `[FS]` effect driver arm (FS-driver-build D1/D2). Shares
/// `ConsoleIds`'s `itree_id`/`ret_id`/`vis_id`/`params_len` (one `ITree`,
/// reused — not a second effect system); this struct carries only the
/// FS-specific ctor ids the driver needs to decode the op and build the
/// `Result`/`IOError` response.
#[derive(Clone)]
pub struct FSIds {
    /// `GlobalId` of `FSOp::ReadFile` (carries `[Cap, Bytes]` — the
    /// capability + path, capability-*carrying*, not ambient authority).
    pub readfile_id: GlobalId,
    pub writefile_id: GlobalId,
    pub appendfile_id: GlobalId,
    pub metadata_id: GlobalId,
    pub createdirectory_id: GlobalId,
    pub removefile_id: GlobalId,
    pub removedirectory_id: GlobalId,
    pub rename_id: GlobalId,
    pub change_mode_id: GlobalId,
    pub set_times_id: GlobalId,
    pub change_owner_id: GlobalId,
    pub read_link_id: GlobalId,
    pub create_symbolic_link_id: GlobalId,
    pub create_hard_link_id: GlobalId,
    pub private_fs_open_id: GlobalId,
    pub private_fs_open_directory_id: GlobalId,
    pub private_fs_enter_directory_id: GlobalId,
    pub private_directory_grant_id: GlobalId,
    pub private_fs_read_directory_batch_id: GlobalId,
    pub private_fs_set_length_id: GlobalId,
    pub private_fs_sync_id: GlobalId,
    pub private_fs_open_standard_stream_id: GlobalId,
    pub private_fs_handle_metadata_id: GlobalId,
    pub private_buffer_allocate_id: GlobalId,
    pub private_fs_read_at_id: GlobalId,
    pub private_fs_write_at_id: GlobalId,
    pub private_fs_read_next_id: GlobalId,
    pub private_fs_write_next_id: GlobalId,
    pub private_buffer_freeze_id: GlobalId,
    pub private_buffer_thaw_id: GlobalId,
    pub private_mapping_allocate_id: GlobalId,
    pub private_mapping_read_view_id: GlobalId,
    pub private_mapping_write_view_id: GlobalId,
    pub private_mapping_acquire_file_id: GlobalId,
    pub px10_op_ids: [GlobalId; 10],
    pub px10_kind_ids: [GlobalId; 4],
    pub px11_kind_ids: [GlobalId; 3],
    pub px11_op_ids: [GlobalId; 14],
    pub px11_address_ids: [GlobalId; 3],
    pub px11_target_ids: [GlobalId; 2],
    pub px11_how_ids: [GlobalId; 3],
    /// `WholeDatagram`, `TruncatedDatagram`, `EmptyDatagram`, `ReceivedDatagram`.
    pub px11_datagram_ids: [GlobalId; 4],
    /// `NoDelay`, `KeepAlive`: option codes 0 and 1, matched by checked id.
    pub px11_option_ids: [GlobalId; 2],
    /// `PrivateResolveName` (spec 38 §1.13.3), apart from the Net fourteen.
    pub resolve_op_id: GlobalId,
    /// Spec 38 §1.17, in code order: names, processors, identity, a user, a group,
    /// the groups of a user.
    pub system_op_ids: [GlobalId; 7],
    /// The constructors of their answers: names, processors, identity, a user
    /// account, a group account. A list of groups has none of its own.
    pub system_answer_ids: [GlobalId; 5],
    pub px12_op_ids: [GlobalId; 5],
    pub px12_counter_op_ids: [GlobalId; 3],
    pub px12_timer_op_ids: [GlobalId; 4],
    pub px12_nonblocking_op_ids: [GlobalId; 5],
    pub px12_nonblocking_ids: [GlobalId; 2],
    pub px12_kind_ids: [GlobalId; 4],
    pub px12_signal_op_ids: [GlobalId; 2],
    pub px12_signal_ids: [GlobalId; 5],
    pub px12_signal_type_id: GlobalId,
    pub px12_interest_ids: [GlobalId; 4],
    pub px12_mode_ids: [GlobalId; 3],
    pub px12_event_ids: [GlobalId; 2],
    pub px12_outcome_ids: [GlobalId; 2],
    readiness_deadline_ids: [GlobalId; 2],
    pub px10_exit_ids: [GlobalId; 2],
    pub private_resource_release_id: GlobalId,
    pub private_bracket_release_id: GlobalId,
    pub resource_read_id: GlobalId,
    pub resource_metadata_mode_id: GlobalId,
    pub resource_write_create_id: GlobalId,
    pub resource_write_existing_id: GlobalId,
    pub resource_host_io_id: GlobalId,
    pub closed_id: GlobalId,
    pub malformed_resource_id: GlobalId,
    pub right_not_held_id: GlobalId,
    pub release_failed_id: GlobalId,
    pub fs_handle_id: GlobalId,
    pub buffer_id: GlobalId,
    pub mapping_id: GlobalId,
    pub resource_kind_mismatch_id: GlobalId,
    pub buffer_limit_id: GlobalId,
    pub allocation_failed_id: GlobalId,
    pub invalid_offset_id: GlobalId,
    pub invalid_bounds_id: GlobalId,
    pub no_progress_id: GlobalId,
    pub mapping_limit_id: GlobalId,
    pub mapping_read_only_id: GlobalId,
    pub mapping_read_write_id: GlobalId,
    pub private_buffer_span_id: GlobalId,
    pub private_transfer_count_id: GlobalId,
    pub read_some_id: GlobalId,
    pub read_eof_id: GlobalId,
    pub wrote_id: GlobalId,
    pub zero_id: GlobalId,
    pub suc_id: GlobalId,
    pub private_resource_trace_identity_id: GlobalId,
    pub create_new_id: GlobalId,
    pub create_or_truncate_id: GlobalId,
    pub create_or_keep_id: GlobalId,
    pub create_new_private_id: GlobalId,
    pub mk_file_error_id: GlobalId,
    pub some_id: GlobalId,
    pub none_id: GlobalId,
    pub metadata_instant_id: GlobalId,
    pub op_read_file_id: GlobalId,
    pub op_write_file_id: GlobalId,
    pub op_append_file_id: GlobalId,
    pub op_metadata_id: GlobalId,
    pub op_read_directory_id: GlobalId,
    pub op_create_directory_id: GlobalId,
    pub op_remove_file_id: GlobalId,
    pub op_remove_directory_id: GlobalId,
    pub op_rename_id: GlobalId,
    pub op_change_mode_id: GlobalId,
    pub op_read_link_id: GlobalId,
    pub op_create_symbolic_link_id: GlobalId,
    pub op_create_hard_link_id: GlobalId,
    pub op_set_times_id: GlobalId,
    pub op_change_owner_id: GlobalId,
    /// `FileTime`: unchanged, now, and the given time around an `Instant`.
    pub file_time_ids: [GlobalId; 3],
    pub mk_file_metadata_id: GlobalId,
    pub mk_dir_entry_id: GlobalId,
    pub directory_entries_id: GlobalId,
    pub directory_end_id: GlobalId,
    pub k_file_id: GlobalId,
    pub k_directory_id: GlobalId,
    pub k_symlink_id: GlobalId,
    pub k_other_id: GlobalId,
    pub k_fifo_id: GlobalId,
    pub k_socket_id: GlobalId,
    pub k_block_device_id: GlobalId,
    pub k_char_device_id: GlobalId,
    pub nil_id: GlobalId,
    pub cons_id: GlobalId,
}

impl FSIds {
    /// The `FileKind` constructor of a host kind, for both replies that carry
    /// one.
    fn file_kind(&self, kind: ken_host::FsNodeKindV1) -> GlobalId {
        match kind {
            ken_host::FsNodeKindV1::File => self.k_file_id,
            ken_host::FsNodeKindV1::Directory => self.k_directory_id,
            ken_host::FsNodeKindV1::Symlink => self.k_symlink_id,
            ken_host::FsNodeKindV1::Other => self.k_other_id,
            ken_host::FsNodeKindV1::Fifo => self.k_fifo_id,
            ken_host::FsNodeKindV1::Socket => self.k_socket_id,
            ken_host::FsNodeKindV1::BlockDevice => self.k_block_device_id,
            ken_host::FsNodeKindV1::CharDevice => self.k_char_device_id,
        }
    }

    pub fn from_elab(prelude: &ken_elaborator::prelude::PreludeEnv) -> Option<Self> {
        let roles = &prelude.runtime_roles;
        Some(Self {
            readfile_id: roles.op_fs_read_file,
            writefile_id: roles.op_fs_write_file,
            appendfile_id: roles.op_fs_append_file,
            metadata_id: roles.op_fs_metadata,
            createdirectory_id: roles.op_fs_create_directory,
            removefile_id: roles.op_fs_remove_file,
            removedirectory_id: roles.op_fs_remove_directory,
            rename_id: roles.op_fs_rename,
            change_mode_id: roles.op_fs_change_mode,
            set_times_id: roles.op_fs_set_times,
            change_owner_id: roles.op_fs_change_owner,
            read_link_id: roles.op_fs_read_link,
            create_symbolic_link_id: roles.op_fs_create_symbolic_link,
            create_hard_link_id: roles.op_fs_create_hard_link,
            private_fs_open_id: prelude.private_fs_open_id,
            private_fs_open_directory_id: prelude.private_fs_open_directory_id,
            private_fs_enter_directory_id: prelude.private_fs_enter_directory_id,
            private_directory_grant_id: prelude.private_directory_grant_id,
            private_fs_read_directory_batch_id: prelude.private_fs_read_directory_batch_id,
            private_fs_set_length_id: prelude.private_fs_set_length_id,
            private_fs_sync_id: prelude.private_fs_sync_id,
            private_fs_open_standard_stream_id: prelude.private_fs_open_standard_stream_id,
            private_fs_handle_metadata_id: prelude.private_fs_handle_metadata_id,
            private_buffer_allocate_id: prelude.private_buffer_allocate_id,
            private_fs_read_at_id: prelude.private_fs_read_at_id,
            private_fs_write_at_id: prelude.private_fs_write_at_id,
            private_fs_read_next_id: prelude.private_fs_read_next_id,
            private_fs_write_next_id: prelude.private_fs_write_next_id,
            private_buffer_freeze_id: prelude.private_buffer_freeze_id,
            private_buffer_thaw_id: prelude.private_buffer_thaw_id,
            private_mapping_allocate_id: prelude.private_mapping_allocate_id,
            private_mapping_read_view_id: prelude.private_mapping_read_view_id,
            private_mapping_write_view_id: prelude.private_mapping_write_view_id,
            private_mapping_acquire_file_id: prelude.private_mapping_acquire_file_id,
            px10_op_ids: prelude.px10_op_ids,
            px10_kind_ids: prelude.px10_kind_ids,
            px11_kind_ids: prelude.px11_kind_ids,
            px11_op_ids: prelude.px11_op_ids,
            px11_address_ids: prelude.px11_address_ids,
            px11_target_ids: prelude.px11_target_ids,
            px11_how_ids: prelude.px11_how_ids,
            px11_datagram_ids: prelude.px11_datagram_ids,
            px11_option_ids: prelude.px11_option_ids,
            resolve_op_id: prelude.resolve_op_id,
            system_op_ids: prelude.system_op_ids,
            system_answer_ids: [
                roles.system_names,
                roles.system_processors,
                roles.process_identity,
                roles.user_account,
                roles.group_account,
            ],
            px12_op_ids: prelude.px12_op_ids,
            px12_counter_op_ids: prelude.px12_counter_op_ids,
            px12_timer_op_ids: prelude.px12_timer_op_ids,
            px12_nonblocking_op_ids: prelude.px12_nonblocking_op_ids,
            px12_nonblocking_ids: prelude.px12_nonblocking_ids,
            px12_kind_ids: prelude.px12_kind_ids,
            px12_signal_op_ids: prelude.px12_signal_op_ids,
            px12_signal_ids: prelude.px12_signal_ids,
            px12_signal_type_id: prelude.px12_signal_type_id,
            px12_interest_ids: prelude.px12_interest_ids,
            px12_mode_ids: prelude.px12_mode_ids,
            px12_event_ids: prelude.px12_event_ids,
            px12_outcome_ids: prelude.px12_outcome_ids,
            readiness_deadline_ids: [
                roles.deadline_constructor,
                roles.monotonic_instant_constructor,
            ],
            px10_exit_ids: prelude.px10_exit_ids,
            private_resource_release_id: prelude.private_resource_release_id,
            private_bracket_release_id: prelude.private_bracket_release_id,
            resource_read_id: roles.resource_open_read,
            resource_metadata_mode_id: roles.resource_open_metadata,
            resource_write_create_id: roles.resource_open_write_create,
            resource_write_existing_id: roles.resource_open_write_existing,
            resource_host_io_id: prelude.resource_host_io_id,
            closed_id: prelude.closed_id,
            malformed_resource_id: prelude.malformed_resource_id,
            right_not_held_id: prelude.right_not_held_id,
            release_failed_id: prelude.release_failed_id,
            fs_handle_id: prelude.fs_handle_id,
            buffer_id: roles.resource_kind_buffer,
            mapping_id: roles.resource_kind_mapping,
            resource_kind_mismatch_id: roles.resource_kind_mismatch,
            buffer_limit_id: roles.resource_buffer_limit,
            allocation_failed_id: roles.resource_allocation_failed,
            invalid_offset_id: roles.resource_invalid_offset,
            invalid_bounds_id: roles.resource_invalid_bounds,
            no_progress_id: roles.resource_no_progress,
            mapping_limit_id: roles.resource_mapping_limit,
            mapping_read_only_id: roles.mapping_read_only,
            mapping_read_write_id: roles.mapping_read_write,
            private_buffer_span_id: prelude.private_buffer_span_id,
            private_transfer_count_id: prelude.private_transfer_count_id,
            read_some_id: roles.read_some,
            read_eof_id: roles.read_eof,
            wrote_id: roles.wrote,
            zero_id: prelude.zero_id,
            suc_id: prelude.suc_id,
            private_resource_trace_identity_id: prelude.private_resource_trace_identity_id,
            create_new_id: roles.create_new,
            create_or_truncate_id: roles.create_or_truncate,
            create_or_keep_id: roles.create_or_keep,
            create_new_private_id: roles.create_new_private,
            mk_file_error_id: roles.file_error,
            some_id: roles.option_some,
            none_id: roles.option_none,
            metadata_instant_id: roles.mk_instant,
            op_read_file_id: roles.file_operation_read,
            op_write_file_id: roles.file_operation_write,
            op_append_file_id: roles.file_operation_append,
            op_metadata_id: roles.file_operation_metadata,
            op_read_directory_id: roles.file_operation_read_directory,
            op_create_directory_id: roles.file_operation_create_directory,
            op_remove_file_id: roles.file_operation_remove_file,
            op_remove_directory_id: roles.file_operation_remove_directory,
            op_rename_id: roles.file_operation_rename,
            op_change_mode_id: roles.file_operation_change_mode,
            op_read_link_id: roles.file_operation_read_link,
            op_create_symbolic_link_id: roles.file_operation_create_symbolic_link,
            op_create_hard_link_id: roles.file_operation_create_hard_link,
            op_set_times_id: roles.file_operation_set_times,
            op_change_owner_id: roles.file_operation_change_owner,
            file_time_ids: [
                roles.file_time_unchanged,
                roles.file_time_now,
                roles.file_time_at,
            ],
            mk_file_metadata_id: roles.file_metadata,
            mk_dir_entry_id: roles.dir_entry,
            directory_entries_id: roles.directory_entries,
            directory_end_id: roles.directory_end,
            k_file_id: roles.file_kind_file,
            k_directory_id: roles.file_kind_directory,
            k_symlink_id: roles.file_kind_symlink,
            k_other_id: roles.file_kind_other,
            k_fifo_id: roles.file_kind_fifo,
            k_socket_id: roles.file_kind_socket,
            k_block_device_id: roles.file_kind_block_device,
            k_char_device_id: roles.file_kind_char_device,
            nil_id: roles.list_nil,
            cons_id: roles.list_cons,
        })
    }
}

/// The authority a `read_bytes` sink demands (`62 §3.1`'s sink-sufficiency
/// check). `AUTH_READ_ONLY` ("restricted, e.g. read-only, single dir") is the
/// least authority that authorizes a read; `AUTH_NO_ACCESS` never suffices.
/// Runtime capability gate (FS-driver-build D3, `FS-driver.md` D3, AC3's
/// runtime arm). Load-bearing — R2 flips on this returning `false`; a
/// no-op always-true `authorizes` is ambient authority and fails AC3.
///
/// **Representation (fs-read-file-lines-flip D3, Architect ruling
/// `evt_35knjqv2k941h`): a real opaque `EvalVal::Cap(capabilities::Cap)`,
/// NOT the earlier `EvalVal::Int(level)` positional-scalar projection.**
/// Structural self-evidence over a non-local type-gate+reachability argument
/// for the runtime net — reads the authority, rights, and scoped root off the
/// REAL minted struct, with no re-mint from a bare scalar. Scope and symlink
/// confinement are then enforced by the handle-only resolver/operate seam.
///
/// **Trust level (AC8): trusted Rust, conformance-netted, NOT kernel-backed**
/// — this calls `capabilities::check_authority_sufficient`, a plain Rust
/// `bool`-returning check, zero `declare_postulate`/`Obligation` emission.
/// Distinct from `attenuate`'s static refinement obligation: that emitted
/// `Eq`+`Refl` discharge mirrors the elaborator-selected product meet and is
/// not an independent kernel proof of the attenuation bound.
pub fn check_fs_capability<'a>(
    cap: &'a EvalVal,
    op: FsOpKind,
    required: capabilities::Authority,
    _operation: &str,
) -> Result<&'a capabilities::FsScope, CapabilityDenied> {
    let cap = match cap {
        EvalVal::Cap(cap) => cap,
        // Malformed/non-Cap value carries no recognizable authority — fail
        // closed (BV3: a wrong `op_args` index lands here, over-rejects,
        // never a soundness hole).
        _ => return Err(CapabilityDenied::MalformedCapability),
    };
    ken_host::capability::check_fs_capability(cap, op, required)
}

pub use ken_host::LeafSuffixV1 as FsLeafSuffix;

/// An operand of a path operation, split as the grant reads names.
pub use ken_host::OperandV1 as FsTarget;

/// Map a `std::io::ErrorKind` to Ken's in-language `IOError` sum (D2, D5:
/// failure surfaces as a total `Result`, never a panic).
#[cfg(test)]
fn io_error_value(error: &io::Error, ids: &ConsoleIds, store: &mut EvalStore) -> EvalVal {
    let identity = ken_host::io_error_identity_v1(error);
    io_error_identity_value(identity, ids, store)
}

fn io_error_identity_value(
    identity: ken_host::IoErrorIdentityV1,
    ids: &ConsoleIds,
    store: &mut EvalStore,
) -> EvalVal {
    let ctor = match identity {
        ken_host::IoErrorIdentityV1::NotFound => ids.notfound_id,
        ken_host::IoErrorIdentityV1::PermissionDenied => ids.permissiondenied_id,
        ken_host::IoErrorIdentityV1::CapabilityDenied => ids.capabilitydenied_id,
        ken_host::IoErrorIdentityV1::BrokenPipe => ids.brokenpipe_id,
        ken_host::IoErrorIdentityV1::Interrupted => ids.interrupted_id,
        ken_host::IoErrorIdentityV1::AlreadyExists => ids.alreadyexists_id,
        ken_host::IoErrorIdentityV1::InvalidInput => ids.invalidinput_id,
        ken_host::IoErrorIdentityV1::IsDirectory => ids.isdirectory_id,
        ken_host::IoErrorIdentityV1::NotDirectory => ids.notdirectory_id,
        ken_host::IoErrorIdentityV1::NotEmpty => ids.notempty_id,
        ken_host::IoErrorIdentityV1::Unsupported => ids.unsupported_id,
        ken_host::IoErrorIdentityV1::Revoked => ids.revoked_id,
        ken_host::IoErrorIdentityV1::Other(_) => ids.other_id,
    };
    let args = if ctor == ids.other_id {
        let ken_host::IoErrorIdentityV1::Other(raw) = identity else {
            unreachable!("only Other carries a raw error payload")
        };
        vec![EvalVal::Int(i64::from(raw))]
    } else {
        vec![]
    };
    make_ctor(ctor, args, store)
}

fn file_error_value(
    operation_id: GlobalId,
    path: &[u8],
    error: EvalVal,
    fs: &FSIds,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> EvalVal {
    let option_bytes = globals
        .constructor(fs.mk_file_error_id)
        .and_then(|(decl, index)| decl.constructors.get(index))
        .and_then(|ctor| ctor.args.get(1))
        .map(|ty| checked_type_value(ty, globals, store));
    let elem = option_bytes
        .as_ref()
        .and_then(|ty| {
            let family = globals.constructor(fs.some_id)?.0.id;
            type_value_slots(ty, family, globals)
        })
        .filter(|slots| slots.len() == 1)
        .and_then(|mut slots| slots.pop())
        .unwrap_or(EvalVal::Unknown);
    let operation = make_ctor(operation_id, vec![], store);
    let path = make_ctor(fs.some_id, vec![elem, EvalVal::Bytes(path.to_vec())], store);
    make_ctor(fs.mk_file_error_id, vec![operation, path, error], store)
}

/// Build a host `Result e a` with the checked response-family parameters in
/// slots 0 and 1. When no valid result type was available at the Vis site,
/// preserve the previous Unknown filler. The payload stays in slot 2 for both
/// Ok and Err; a payload's runtime shape does not authorize its type slots.
fn make_result(
    ok: bool,
    payload: EvalVal,
    slots: Option<&[EvalVal]>,
    ids: &ConsoleIds,
    store: &mut EvalStore,
) -> EvalVal {
    let ctor_id = if ok { ids.ok_id } else { ids.err_id };
    let (e, a) = match slots {
        Some([e, a]) => (e.clone(), a.clone()),
        _ => (EvalVal::Unknown, EvalVal::Unknown),
    };
    make_ctor(ctor_id, vec![e, a, payload], store)
}

fn decode_stream(value: &EvalVal, ids: &ConsoleIds) -> Option<ConsoleStream> {
    match value {
        EvalVal::Ctor { id, .. } if *id == ids.stdin_id => Some(ConsoleStream::Stdin),
        EvalVal::Ctor { id, .. } if *id == ids.stdout_id => Some(ConsoleStream::Stdout),
        EvalVal::Ctor { id, .. } if *id == ids.stderr_id => Some(ConsoleStream::Stderr),
        _ => None,
    }
}

/// Decode a host `Bool` operand: one of the two constructors, whether the
/// program wrote it or a primitive computed it. Every other value is a
/// malformed request.
fn decode_bool(value: &EvalVal, ids: &ConsoleIds) -> Option<bool> {
    match value {
        EvalVal::Ctor { id, .. } if *id == ids.true_id => Some(true),
        EvalVal::Ctor { id, .. } if *id == ids.false_id => Some(false),
        _ => None,
    }
}

/// Decode a `FileTime`. The host says which counts of nanoseconds are a time.
fn decode_file_time(value: &EvalVal, fs: &FSIds) -> Option<ken_host::FileTimeV1> {
    let [unchanged, now, given] = fs.file_time_ids;
    let EvalVal::Ctor { id, args } = value else {
        return None;
    };
    match &args[..] {
        [] if *id == unchanged => Some(ken_host::FileTimeV1::Unchanged),
        [] if *id == now => Some(ken_host::FileTimeV1::Now),
        [EvalVal::Ctor { id: instant, args }]
            if *id == given && *instant == fs.metadata_instant_id =>
        {
            let [nanoseconds] = &args[..] else {
                return None;
            };
            let nanoseconds = eval_to_bigint(nanoseconds)?.to_i128();
            Some(ken_host::FileTimeV1::at(nanoseconds))
        }
        _ => None,
    }
}

/// Decode an `Option Int`. A number that has no 64-bit form is `Some(None)`, so
/// the host still sees that one was given. `None` here is another value.
fn decode_optional_u64(value: &EvalVal, fs: &FSIds) -> Option<Option<Option<u64>>> {
    let EvalVal::Ctor { id, args } = value else {
        return None;
    };
    match &args[..] {
        [_type] if *id == fs.none_id => Some(None),
        [_type, number] if *id == fs.some_id => Some(Some(eval_to_bigint(number)?.to_u64())),
        _ => None,
    }
}

/// Decode the surface `Deadline` into absolute monotonic nanoseconds.
///
/// Deliberately fails closed on any other shape: a `Deadline` is the only
/// thing that may reach `ClockSleepUntil`, and in particular an `Instant`
/// (the WALL clock's response) decodes to `None` rather than being read as a
/// monotonic value.
fn decode_deadline(value: &EvalVal, clock: &ClockIds) -> Option<u64> {
    u64::try_from(deadline_nanoseconds(
        value,
        [clock.mk_deadline_id, clock.mk_monotonic_instant_id],
    )?)
    .ok()
}

fn deadline_nanoseconds(
    value: &EvalVal,
    [deadline_id, monotonic_id]: [GlobalId; 2],
) -> Option<BigInt> {
    let EvalVal::Ctor { id, args, .. } = value else {
        return None;
    };
    if *id != deadline_id {
        return None;
    }
    // EXACTLY one argument, at both levels. A `MkDeadline` (or a
    // `MkMonotonicInstant`) carrying a second field -- a cancellation token,
    // status, or anything else -- is REFUSED, never silently truncated to its
    // first argument. Reading `args.first()` would discard the extra field
    // here, before any wire or C-record control downstream could observe it,
    // so this is the boundary where AC-3b's "no cancellation surface on the
    // Deadline type" is actually enforced.
    let [instant] = args.as_slice() else {
        return None;
    };
    let EvalVal::Ctor {
        id: instant_id,
        args: instant_args,
        ..
    } = instant
    else {
        return None;
    };
    if *instant_id != monotonic_id {
        return None;
    }
    let [nanoseconds] = instant_args.as_slice() else {
        return None;
    };
    eval_to_bigint(nanoseconds)
}

/// The complete set of surface clock operations, with their canonical host
/// requests. Returning `None` for an unrecognised identity keeps an unknown
/// constructor an `UnknownEffect` rather than a silently mis-dispatched op.
fn decode_clock_request(
    op_id: GlobalId,
    op_args: &[EvalVal],
    clock: &ClockIds,
) -> Option<(ken_host::HostOpV1, ken_host::CanonicalRequestV1)> {
    if op_id == clock.wall_now_id && op_args.is_empty() {
        Some((
            ken_host::HostOpV1::ClockWallNow,
            ken_host::CanonicalRequestV1::ClockWallNow,
        ))
    } else if op_id == clock.monotonic_now_id && op_args.is_empty() {
        Some((
            ken_host::HostOpV1::ClockMonotonicNow,
            ken_host::CanonicalRequestV1::ClockMonotonicNow,
        ))
    } else if op_id == clock.sleep_until_id {
        let [deadline_value] = op_args else {
            return None;
        };
        let deadline = decode_deadline(deadline_value, clock)?;
        Some((
            ken_host::HostOpV1::ClockSleepUntil,
            ken_host::CanonicalRequestV1::ClockSleepUntil { deadline },
        ))
    } else if op_id == clock.random_bytes_id {
        let [count_value] = op_args else {
            return None;
        };
        let count = u64::try_from(eval_to_bigint(count_value)?).ok()?;
        Some((
            ken_host::HostOpV1::EntropyRandomBytes,
            ken_host::CanonicalRequestV1::EntropyRandomBytes { count },
        ))
    } else {
        None
    }
}

/// The size a console read requests (spec 38 §1.12). `Some(None)` is a negative
/// size, which is refused before dispatch. A size above `u64` is requested as
/// `u64::MAX`; the shared executor applies the limit.
fn read_limit(value: &EvalVal) -> Option<Option<u64>> {
    let n = eval_to_bigint(value)?;
    Some((n.sign() != NumSign::Minus).then(|| u64::try_from(n).unwrap_or(u64::MAX)))
}

#[cfg(test)]
thread_local! {
    /// What a row changes between the walk of a path and the open of its last
    /// name, where another process could do the same.
    static AFTER_WALK: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

struct InterpreterHostBackend<'a, H: HostHandler> {
    handler: &'a mut H,
}

impl<H: HostHandler> InterpreterHostBackend<'_, H> {
    fn open_resource_at(
        &self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        request: ken_host::OpenRequest,
    ) -> Result<ken_host::ResourceHandleV1, ken_host::FileErrorCauseV1> {
        let scope = grant.capability.scope();
        let target = FsTarget::split(&scope.names, path)?;
        let from = target.walk_from(&scope.root, capabilities::FsHandle::posix)?;
        let last = match request {
            ken_host::OpenRequest::CreateNew | ken_host::OpenRequest::CreateNewPrivate => {
                ken_host::LastLinkV1::Entry
            }
            ken_host::OpenRequest::Metadata => ken_host::LastLinkV1::OpenDescribe,
            _ => ken_host::LastLinkV1::Open,
        };
        let (parent, leaf, directory_leaf) = match ken_host::walk_scoped_v1(
            &ken_host::HeldTreeV1,
            from,
            &target.steps,
            target.suffix,
            last,
            scope.symlink,
        )? {
            ken_host::ResolvedV1::Named {
                parent,
                name,
                directory,
            } => (parent, name, directory),
            ken_host::ResolvedV1::Held {
                directory,
                is_root: true,
            } => return Self::open_root_resource(&directory, request),
            ken_host::ResolvedV1::Held {
                directory,
                is_root: false,
            } => return Self::open_held_resource(&directory, request),
            ken_host::ResolvedV1::Reached(entry) => {
                return ken_host::open_held_resource_v1(&entry, request)
                    .map_err(|error| host_error_v1(error.into_io_error()));
            }
        };
        #[cfg(test)]
        if let Some(change) = AFTER_WALK.with(|slot| slot.borrow_mut().take()) {
            change();
        }
        let leaf = ken_host::PathComponent::new(&leaf)
            .map_err(|error| host_error_v1(error.into_io_error()))?;
        let request = if directory_leaf {
            match request {
                ken_host::OpenRequest::Metadata | ken_host::OpenRequest::MetadataDirectory => {
                    ken_host::OpenRequest::MetadataDirectory
                }
                ken_host::OpenRequest::Read | ken_host::OpenRequest::ReadDirectory => {
                    ken_host::OpenRequest::ReadDirectory
                }
                // A write or create through `x/` never opens or creates a
                // regular file; a probe that needs no permission on the leaf
                // only names the refusal.
                ken_host::OpenRequest::ReadWrite
                | ken_host::OpenRequest::CreateNew
                | ken_host::OpenRequest::CreateNewPrivate
                | ken_host::OpenRequest::CreateOrTruncate
                | ken_host::OpenRequest::CreateOrKeep
                | ken_host::OpenRequest::WriteExisting
                | ken_host::OpenRequest::AppendOrCreate => {
                    return Err(match ken_host::probe_directory_at(&parent, &leaf) {
                        Ok(()) => {
                            ken_host::FileErrorCauseV1::Io(ken_host::IoErrorIdentityV1::IsDirectory)
                        }
                        Err(error) => host_error_v1(error.into_io_error()),
                    });
                }
            }
        } else {
            request
        };
        let held = ken_host::open_resource_at_v1(&parent, &leaf, request)
            .map_err(|error| host_error_v1(error.into_io_error()))?;
        if request == ken_host::OpenRequest::Metadata
            && scope.symlink == capabilities::SymlinkPolicy::FollowWithinScope
        {
            return ken_host::refuse_held_link_v1(held)
                .map_err(|error| host_error_v1(error.into_io_error()));
        }
        Ok(held)
    }

    /// The grant's root, named by a path with no component (empty, `.`,
    /// `./`) or by a followed link that led back to it. A write or create has
    /// no entry to act on and is `InvalidInput`, as in the native lane.
    fn open_root_resource(
        root: &RootedHandle,
        request: ken_host::OpenRequest,
    ) -> Result<ken_host::ResourceHandleV1, ken_host::FileErrorCauseV1> {
        match Self::open_held_resource(root, request) {
            Err(ken_host::FileErrorCauseV1::Io(ken_host::IoErrorIdentityV1::IsDirectory)) => Err(
                ken_host::FileErrorCauseV1::Io(ken_host::IoErrorIdentityV1::InvalidInput),
            ),
            opened => opened,
        }
    }

    /// A directory the walk holds. A read-only or directory open reopens it
    /// read-only with `O_DIRECTORY`, resolving no path component; an open for
    /// metadata holds it without opening it for reading; a write finds no
    /// file there.
    fn open_held_resource(
        held: &RootedHandle,
        request: ken_host::OpenRequest,
    ) -> Result<ken_host::ResourceHandleV1, ken_host::FileErrorCauseV1> {
        match request {
            ken_host::OpenRequest::Metadata | ken_host::OpenRequest::MetadataDirectory => {
                ken_host::hold_directory_resource_v1(held)
            }
            ken_host::OpenRequest::Read | ken_host::OpenRequest::ReadDirectory => {
                ken_host::reopen_directory_resource_v1(held)
            }
            ken_host::OpenRequest::ReadWrite
            | ken_host::OpenRequest::CreateNew
            | ken_host::OpenRequest::CreateNewPrivate
            | ken_host::OpenRequest::CreateOrTruncate
            | ken_host::OpenRequest::CreateOrKeep
            | ken_host::OpenRequest::WriteExisting
            | ken_host::OpenRequest::AppendOrCreate => {
                return Err(ken_host::FileErrorCauseV1::Io(
                    ken_host::IoErrorIdentityV1::IsDirectory,
                ));
            }
        }
        .map_err(|error| host_error_v1(error.into_io_error()))
    }

    fn resolve(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        op: FsOpKind,
        last: ken_host::LastLinkV1,
    ) -> Result<Resolution<H::Handle>, ken_host::FileErrorCauseV1> {
        let target = FsTarget::split(&grant.capability.scope().names, path)?;
        self.resolve_target(grant, &target, op, last)
    }

    /// The directory and the name of an operand that names an entry, and
    /// whether it ends in a slash. Nothing is asked about the entry.
    fn named_entry(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        op: FsOpKind,
    ) -> Result<(H::Handle, Vec<u8>, bool), ken_host::FileErrorCauseV1> {
        let target = FsTarget::split(&grant.capability.scope().names, path)?;
        match self.resolve_target(grant, &target, op, ken_host::LastLinkV1::Entry)? {
            Resolution::Parent(parent, leaf) => Ok((parent, leaf, target.directory_leaf())),
            Resolution::Existing(_) => Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            )),
        }
    }

    fn resolve_target(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        target: &FsTarget,
        op: FsOpKind,
        last: ken_host::LastLinkV1,
    ) -> Result<Resolution<H::Handle>, ken_host::FileErrorCauseV1> {
        // An operation that creates, removes or moves an entry has nothing to act on
        // if the path names none (`/`, `x/..`): `InvalidInput`, before the handler
        // is called. A final `.` names the leaf's self entry, which only the removal
        // of a file goes on to ask about. `x/` still names the entry `x`.
        let refused = match op {
            FsOpKind::CreateDirectory
            | FsOpKind::CreateSymbolicLink
            | FsOpKind::CreateHardLink
            | FsOpKind::RemoveDirectory
            | FsOpKind::RenameSource
            | FsOpKind::RenameDestination => {
                target.names_no_entry() || target.suffix == FsLeafSuffix::Dot
            }
            FsOpKind::RemoveFile => target.names_no_entry(),
            _ => false,
        };
        if refused {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        }
        let scope = grant.capability.scope();
        let resolved = self
            .handler
            .fs_resolve(&scope.root, target, op, last, scope.symlink)
            .map_err(|error| match error {
                ResolveError::Denied(error) => {
                    ken_host::FileErrorCauseV1::Capability(map_denial_v1(error))
                }
                ResolveError::Io(error) => {
                    ken_host::FileErrorCauseV1::Io(ken_host::io_error_identity_v1(&error))
                }
            })?;
        self.handler.fs_after_resolve();
        Ok(resolved)
    }
}

fn map_denial_v1(error: CapabilityDenied) -> ken_host::CapabilityDeniedV1 {
    match error {
        CapabilityDenied::RightNotHeld { op, held_rights } => {
            ken_host::CapabilityDeniedV1::RightNotHeld {
                operation: match op {
                    FsOpKind::Read => ken_host::FsCapabilityOperationV1::Read,
                    FsOpKind::Write => ken_host::FsCapabilityOperationV1::Write,
                    FsOpKind::Append => ken_host::FsCapabilityOperationV1::Append,
                    FsOpKind::Metadata => ken_host::FsCapabilityOperationV1::Metadata,
                    FsOpKind::Enumerate => ken_host::FsCapabilityOperationV1::Enumerate,
                    FsOpKind::CreateDirectory => ken_host::FsCapabilityOperationV1::CreateDirectory,
                    FsOpKind::RemoveFile => ken_host::FsCapabilityOperationV1::RemoveFile,
                    FsOpKind::RemoveDirectory => ken_host::FsCapabilityOperationV1::RemoveDirectory,
                    FsOpKind::RenameSource => ken_host::FsCapabilityOperationV1::RenameSource,
                    FsOpKind::RenameDestination => {
                        ken_host::FsCapabilityOperationV1::RenameDestination
                    }
                    FsOpKind::ChangeMode => ken_host::FsCapabilityOperationV1::ChangeMode,
                    FsOpKind::SetLength => ken_host::FsCapabilityOperationV1::SetLength,
                    FsOpKind::Sync => ken_host::FsCapabilityOperationV1::Sync,
                    FsOpKind::Spawn => ken_host::FsCapabilityOperationV1::Spawn,
                    FsOpKind::WriteExisting => ken_host::FsCapabilityOperationV1::WriteExisting,
                    FsOpKind::ReadLink => ken_host::FsCapabilityOperationV1::ReadLink,
                    FsOpKind::CreateSymbolicLink => {
                        ken_host::FsCapabilityOperationV1::CreateSymbolicLink
                    }
                    FsOpKind::CreateHardLink => ken_host::FsCapabilityOperationV1::CreateHardLink,
                    FsOpKind::SetTimes => ken_host::FsCapabilityOperationV1::SetTimes,
                    FsOpKind::ChangeOwner => ken_host::FsCapabilityOperationV1::ChangeOwner,
                },
                held_rights,
            }
        }
        CapabilityDenied::AuthorityInsufficient => {
            ken_host::CapabilityDeniedV1::AuthorityInsufficient
        }
        CapabilityDenied::ScopeEscape => ken_host::CapabilityDeniedV1::ScopeEscape,
        CapabilityDenied::SymlinkDenied => ken_host::CapabilityDeniedV1::SymlinkDenied,
        CapabilityDenied::MalformedCapability => ken_host::CapabilityDeniedV1::MalformedCapability,
    }
}

fn from_denial_v1(error: &ken_host::CapabilityDeniedV1) -> CapabilityDenied {
    match error {
        ken_host::CapabilityDeniedV1::RightNotHeld {
            operation,
            held_rights,
        } => CapabilityDenied::RightNotHeld {
            op: match operation {
                ken_host::FsCapabilityOperationV1::Read => FsOpKind::Read,
                ken_host::FsCapabilityOperationV1::Write => FsOpKind::Write,
                ken_host::FsCapabilityOperationV1::Append => FsOpKind::Append,
                ken_host::FsCapabilityOperationV1::Metadata => FsOpKind::Metadata,
                ken_host::FsCapabilityOperationV1::Enumerate => FsOpKind::Enumerate,
                ken_host::FsCapabilityOperationV1::CreateDirectory => FsOpKind::CreateDirectory,
                ken_host::FsCapabilityOperationV1::RemoveFile => FsOpKind::RemoveFile,
                ken_host::FsCapabilityOperationV1::RemoveDirectory => FsOpKind::RemoveDirectory,
                ken_host::FsCapabilityOperationV1::RenameSource => FsOpKind::RenameSource,
                ken_host::FsCapabilityOperationV1::RenameDestination => FsOpKind::RenameDestination,
                ken_host::FsCapabilityOperationV1::ChangeMode => FsOpKind::ChangeMode,
                ken_host::FsCapabilityOperationV1::SetLength => FsOpKind::SetLength,
                ken_host::FsCapabilityOperationV1::Sync => FsOpKind::Sync,
                ken_host::FsCapabilityOperationV1::Spawn => FsOpKind::Spawn,
                ken_host::FsCapabilityOperationV1::WriteExisting => FsOpKind::WriteExisting,
                ken_host::FsCapabilityOperationV1::ReadLink => FsOpKind::ReadLink,
                ken_host::FsCapabilityOperationV1::CreateSymbolicLink => {
                    FsOpKind::CreateSymbolicLink
                }
                ken_host::FsCapabilityOperationV1::CreateHardLink => FsOpKind::CreateHardLink,
                ken_host::FsCapabilityOperationV1::SetTimes => FsOpKind::SetTimes,
                ken_host::FsCapabilityOperationV1::ChangeOwner => FsOpKind::ChangeOwner,
            },
            held_rights: *held_rights,
        },
        ken_host::CapabilityDeniedV1::AuthorityInsufficient => {
            CapabilityDenied::AuthorityInsufficient
        }
        ken_host::CapabilityDeniedV1::ScopeEscape => CapabilityDenied::ScopeEscape,
        ken_host::CapabilityDeniedV1::SymlinkDenied => CapabilityDenied::SymlinkDenied,
        ken_host::CapabilityDeniedV1::MalformedCapability => CapabilityDenied::MalformedCapability,
    }
}

fn host_error_v1(error: io::Error) -> ken_host::FileErrorCauseV1 {
    ken_host::FileErrorCauseV1::Io(ken_host::io_error_identity_v1(&error))
}

impl<H: HostHandler> ken_host::HostEffectBackendV1 for InterpreterHostBackend<'_, H> {
    fn console_read(
        &mut self,
        stream: ken_host::ConsoleStreamV1,
        limit: u64,
    ) -> Result<ken_host::CanonicalReplyV1, ken_host::IoErrorIdentityV1> {
        let stream = from_console_stream_v1(stream);
        self.handler
            .console_read(stream, usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|read| match read {
                HostRead::Chunk(bytes) => ken_host::CanonicalReplyV1::ReadChunk(bytes),
                HostRead::Eof => ken_host::CanonicalReplyV1::ReadEof,
            })
            .map_err(|error| ken_host::io_error_identity_v1(&error))
    }

    fn console_write(
        &mut self,
        stream: ken_host::ConsoleStreamV1,
        bytes: &[u8],
    ) -> Result<(), ken_host::IoErrorIdentityV1> {
        self.handler
            .console_write(from_console_stream_v1(stream), bytes)
            .map_err(|error| ken_host::io_error_identity_v1(&error))
    }

    fn console_flush(
        &mut self,
        stream: ken_host::ConsoleStreamV1,
    ) -> Result<(), ken_host::IoErrorIdentityV1> {
        self.handler
            .console_flush(from_console_stream_v1(stream))
            .map_err(|error| ken_host::io_error_identity_v1(&error))
    }

    fn console_is_terminal(&mut self, stream: ken_host::ConsoleStreamV1) -> bool {
        self.handler
            .console_is_terminal(from_console_stream_v1(stream))
    }

    fn clock_wall_now(&mut self) -> Vec<u8> {
        self.handler.clock_wall_now().to_signed_bytes_be()
    }

    fn clock_monotonic_now(&mut self) -> Vec<u8> {
        self.handler.clock_monotonic_now().to_signed_bytes_be()
    }

    fn clock_sleep_until(&mut self, deadline: u64) {
        self.handler.clock_sleep_until(BigInt::from(deadline));
    }

    fn entropy_random_bytes(&mut self, count: u64) -> Result<Vec<u8>, ken_host::IoErrorIdentityV1> {
        self.handler
            .entropy_random_bytes(count)
            .map_err(|error| ken_host::io_error_identity_v1(&error))
    }

    fn fs_open_standard_stream(
        &mut self,
        stream: ken_host::ConsoleStreamV1,
    ) -> Result<ken_host::ResourceHandleV1, ken_host::IoErrorIdentityV1> {
        self.handler.hold_standard_stream(from_console_stream_v1(stream))
    }

    fn system_names(&mut self) -> Result<ken_host::SystemNamesV1, ken_host::IoErrorIdentityV1> {
        self.handler.system_names()
    }

    fn system_processors(
        &mut self,
    ) -> Result<ken_host::SystemProcessorsV1, ken_host::IoErrorIdentityV1> {
        self.handler.system_processors()
    }

    fn process_identity(
        &mut self,
    ) -> Result<ken_host::ProcessIdentityV1, ken_host::IoErrorIdentityV1> {
        self.handler.process_identity()
    }

    fn user_account(
        &mut self,
        account: &ken_host::AccountV1,
    ) -> Result<Option<ken_host::UserAccountV1>, ken_host::IoErrorIdentityV1> {
        self.handler.user_account(account)
    }

    fn group_account(
        &mut self,
        account: &ken_host::AccountV1,
    ) -> Result<Option<ken_host::GroupAccountV1>, ken_host::IoErrorIdentityV1> {
        self.handler.group_account(account)
    }

    fn user_groups(
        &mut self,
        name: &std::ffi::CStr,
    ) -> Result<Option<Vec<u32>>, ken_host::IoErrorIdentityV1> {
        self.handler.user_groups(name)
    }

    fn niceness(&mut self) -> Result<ken_host::NicenessV1, ken_host::IoErrorIdentityV1> {
        self.handler.niceness()
    }

    fn change_niceness(
        &mut self,
        change: ken_host::NicenessChangeV1,
    ) -> Result<(), ken_host::IoErrorIdentityV1> {
        self.handler.change_niceness(change)
    }

    fn fs_read_file(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
    ) -> Result<Vec<u8>, ken_host::FileErrorCauseV1> {
        let Resolution::Existing(handle) = self.resolve(grant, path, FsOpKind::Read, ken_host::LastLinkV1::Open)? else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler.fs_read_at(&handle).map_err(host_error_v1)
    }

    fn fs_write_file(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        policy: ken_host::CreatePolicyV1,
        bytes: &[u8],
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let policy = match policy {
            ken_host::CreatePolicyV1::CreateNew => HostCreatePolicy::CreateNew,
            ken_host::CreatePolicyV1::CreateOrTruncate => HostCreatePolicy::CreateOrTruncate,
            ken_host::CreatePolicyV1::CreateOrKeep => HostCreatePolicy::CreateOrKeep,
            ken_host::CreatePolicyV1::CreateNewPrivate => HostCreatePolicy::CreateNewPrivate,
        };
        // A create-new write acts on the entry, so it finds a link, even a
        // dangling one, already there.
        let last = match policy {
            HostCreatePolicy::CreateNew | HostCreatePolicy::CreateNewPrivate => {
                ken_host::LastLinkV1::Entry
            }
            HostCreatePolicy::CreateOrTruncate | HostCreatePolicy::CreateOrKeep => {
                ken_host::LastLinkV1::Open
            }
        };
        match self.resolve(grant, path, FsOpKind::Write, last)? {
            Resolution::Existing(handle) => self.handler.fs_write_at(&handle, policy, bytes),
            Resolution::Parent(parent, leaf) => self
                .handler
                .fs_create_file_at(&parent, &leaf, policy, bytes),
        }
        .map_err(host_error_v1)
    }

    fn fs_append_file(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        bytes: &[u8],
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        match self.resolve(grant, path, FsOpKind::Append, ken_host::LastLinkV1::Open)? {
            Resolution::Existing(handle) => self.handler.fs_append_at(&handle, bytes),
            Resolution::Parent(parent, leaf) => {
                self.handler.fs_create_append_at(&parent, &leaf, bytes)
            }
        }
        .map_err(host_error_v1)
    }

    fn fs_metadata(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
    ) -> Result<ken_host::FileMetadataV1, ken_host::FileErrorCauseV1> {
        let Resolution::Existing(handle) = self.resolve(grant, path, FsOpKind::Metadata, ken_host::LastLinkV1::Describe)? else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler.fs_metadata_at(&handle).map_err(host_error_v1)
    }

    fn fs_create_directory(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        private: bool,
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let Resolution::Parent(parent, leaf) =
            self.resolve(grant, path, FsOpKind::CreateDirectory, ken_host::LastLinkV1::Entry)?
        else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler
            .fs_create_directory_at(&parent, &leaf, private)
            .map_err(host_error_v1)
    }

    fn fs_remove_file(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let Resolution::Parent(parent, leaf) = self.resolve(grant, path, FsOpKind::RemoveFile, ken_host::LastLinkV1::Entry)?
        else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler
            .fs_remove_file_at(&parent, &leaf)
            .map_err(host_error_v1)
    }

    fn fs_remove_directory(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        recursive: bool,
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let Resolution::Parent(parent, leaf) =
            self.resolve(grant, path, FsOpKind::RemoveDirectory, ken_host::LastLinkV1::Entry)?
        else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler
            .fs_remove_directory_at(&parent, &leaf, recursive)
            .map_err(host_error_v1)
    }

    fn fs_rename(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        source: &[u8],
        destination: &[u8],
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let split = |path| FsTarget::split(&grant.capability.scope().names, path);
        // Both sides resolve first, in the base order (source split and
        // walk, then destination split and walk), as POSIX rename does; the
        // walks probe neither leaf, and a side ending in a final `.` refuses
        // before its walk. Then, when either side ends in `/`, the source
        // must be a directory, and only ENOTDIR from the
        // source probe refuses. A missing source and a directory renamed
        // over a non-directory are the host rename's own refusals. The
        // native lane uses the same order.
        let source = split(source)?;
        let Resolution::Parent(from_parent, from_leaf) =
            self.resolve_target(grant, &source, FsOpKind::RenameSource, ken_host::LastLinkV1::Entry)?
        else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        let destination = split(destination)?;
        let Resolution::Parent(to_parent, to_leaf) =
            self.resolve_target(grant, &destination, FsOpKind::RenameDestination, ken_host::LastLinkV1::Entry)?
        else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        if source.directory_leaf() || destination.directory_leaf() {
            if let Err(error) = self.handler.fs_probe_directory_at(&from_parent, &from_leaf) {
                if error.kind() == io::ErrorKind::NotADirectory {
                    return Err(host_error_v1(error));
                }
            }
        }
        self.handler
            .fs_rename_at(&from_parent, &from_leaf, &to_parent, &to_leaf)
            .map_err(host_error_v1)
    }

    fn fs_create_symbolic_link(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        text: &[u8],
        path: &[u8],
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let (parent, leaf, directory_leaf) =
            self.named_entry(grant, path, FsOpKind::CreateSymbolicLink)?;
        self.handler
            .fs_create_symbolic_link_at(text, &parent, &leaf, directory_leaf)
            .map_err(host_error_v1)
    }

    fn fs_create_hard_link(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        existing: &[u8],
        path: &[u8],
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        // The order of `fs_rename`, and the native lane has the same one.
        let (from_parent, from_leaf, from_directory) =
            self.named_entry(grant, existing, FsOpKind::CreateHardLink)?;
        let (to_parent, to_leaf, directory_leaf) =
            self.named_entry(grant, path, FsOpKind::CreateHardLink)?;
        if from_directory {
            if let Err(error) = self.handler.fs_probe_directory_at(&from_parent, &from_leaf) {
                if error.kind() == io::ErrorKind::NotADirectory {
                    return Err(host_error_v1(error));
                }
            }
        }
        self.handler
            .fs_create_hard_link_at(&from_parent, &from_leaf, &to_parent, &to_leaf, directory_leaf)
            .map_err(host_error_v1)
    }

    fn fs_set_times(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        accessed: ken_host::FileTimeV1,
        modified: ken_host::FileTimeV1,
        entry: bool,
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let last = ken_host::LastLinkV1::of_change(entry);
        let Resolution::Existing(handle) = self.resolve(grant, path, FsOpKind::SetTimes, last)?
        else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler
            .fs_set_times_at(&handle, accessed, modified)
            .map_err(host_error_v1)
    }

    fn fs_change_owner(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        owner: ken_host::OwnerNumberV1,
        group: ken_host::OwnerNumberV1,
        entry: bool,
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let last = ken_host::LastLinkV1::of_change(entry);
        let Resolution::Existing(handle) =
            self.resolve(grant, path, FsOpKind::ChangeOwner, last)?
        else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler
            .fs_change_owner_at(&handle, owner, group)
            .map_err(host_error_v1)
    }

    fn fs_change_mode(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        mode: u16,
        entry: bool,
    ) -> Result<(), ken_host::FileErrorCauseV1> {
        let last = ken_host::LastLinkV1::of_change(entry);
        let Resolution::Existing(handle) = self.resolve(grant, path, FsOpKind::ChangeMode, last)? else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler
            .fs_change_mode_at(&handle, mode)
            .map_err(host_error_v1)
    }

    fn fs_read_link(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
    ) -> Result<Vec<u8>, ken_host::FileErrorCauseV1> {
        let last = ken_host::LastLinkV1::Describe;
        let Resolution::Parent(parent, leaf) = self.resolve(grant, path, FsOpKind::ReadLink, last)? else {
            return Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::InvalidInput,
            ));
        };
        self.handler
            .fs_read_link_at(&parent, &leaf)
            .map_err(host_error_v1)
    }

    fn fs_open_resource(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        mode: ken_host::FsOpenModeV1,
    ) -> Result<ken_host::ResourceHandleV1, ken_host::FileErrorCauseV1> {
        let request = match mode {
            ken_host::FsOpenModeV1::Read => ken_host::OpenRequest::Read,
            ken_host::FsOpenModeV1::Metadata => ken_host::OpenRequest::Metadata,
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateNew) => {
                ken_host::OpenRequest::CreateNew
            }
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateNewPrivate) => {
                ken_host::OpenRequest::CreateNewPrivate
            }
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateOrTruncate) => {
                ken_host::OpenRequest::CreateOrTruncate
            }
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateOrKeep) => {
                ken_host::OpenRequest::CreateOrKeep
            }
            ken_host::FsOpenModeV1::WriteExisting => ken_host::OpenRequest::WriteExisting,
        };
        self.open_resource_at(grant, path, request)
    }

    fn fs_open_directory(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
    ) -> Result<ken_host::ResourceHandleV1, ken_host::FileErrorCauseV1> {
        self.open_resource_at(grant, path, ken_host::OpenRequest::ReadDirectory)
    }

    fn fs_enter_directory(
        &mut self,
        grant: &ken_host::CapabilityGrantV1,
        path: &[u8],
        entry: bool,
    ) -> Result<(ken_host::FsHandle, ken_host::FsIdentity), ken_host::FileErrorCauseV1> {
        ken_host::enter_directory_v1(grant, path, entry)
    }

    fn resource_map_anonymous(
        &mut self,
        length: u64,
        protection: ken_host::MappingProtectionV1,
    ) -> Result<ken_host::MappingRegionV1, ken_host::SemanticErrorV1> {
        ken_host::MappingRegionV1::try_new_anonymous(length, protection)
            .map_err(ken_host::SemanticErrorV1::Resource)
    }

    fn resource_unmap(
        &mut self,
        region: ken_host::MappingRegionV1,
    ) -> Result<(), ken_host::IoErrorIdentityV1> {
        region.release_in_process()
    }
}

fn from_console_stream_v1(stream: ken_host::ConsoleStreamV1) -> ConsoleStream {
    match stream {
        ken_host::ConsoleStreamV1::Stdin => ConsoleStream::Stdin,
        ken_host::ConsoleStreamV1::Stdout => ConsoleStream::Stdout,
        ken_host::ConsoleStreamV1::Stderr => ConsoleStream::Stderr,
    }
}

fn to_console_stream_v1(stream: ConsoleStream) -> ken_host::ConsoleStreamV1 {
    match stream {
        ConsoleStream::Stdin => ken_host::ConsoleStreamV1::Stdin,
        ConsoleStream::Stdout => ken_host::ConsoleStreamV1::Stdout,
        ConsoleStream::Stderr => ken_host::ConsoleStreamV1::Stderr,
    }
}

fn narrow_host_u64(
    value: &EvalVal,
    error: ken_host::ResourceErrorV1,
) -> Result<u64, ken_host::ResourceErrorV1> {
    eval_to_bigint(value)
        .and_then(|value| value.to_u64())
        .ok_or(error)
}

fn narrow_host_file_position(value: &EvalVal) -> Result<u64, ken_host::ResourceErrorV1> {
    use ken_host::{ResourceErrorV1::InvalidOffset, FILE_POSITION_MAX_V1};
    let position = narrow_host_u64(value, InvalidOffset)?;
    if position <= FILE_POSITION_MAX_V1 {
        Ok(position)
    } else {
        Err(InvalidOffset)
    }
}

fn resource_error_value_v1(
    error: ken_host::ResourceErrorV1,
    fs: &FSIds,
    ids: &ConsoleIds,
    store: &mut EvalStore,
) -> EvalVal {
    match error {
        ken_host::ResourceErrorV1::Closed => make_ctor(fs.closed_id, vec![], store),
        ken_host::ResourceErrorV1::MalformedResource => {
            make_ctor(fs.malformed_resource_id, vec![], store)
        }
        ken_host::ResourceErrorV1::RightNotHeld { required, held } => make_ctor(
            fs.right_not_held_id,
            vec![
                EvalVal::Int(i64::from(required)),
                EvalVal::Int(i64::from(held)),
            ],
            store,
        ),
        ken_host::ResourceErrorV1::ReleaseFailed {
            resource_kind,
            identity,
            io,
            ..
        } => {
            let kind = match resource_kind {
                ken_host::ResourceKindV1::FsHandle => make_ctor(fs.fs_handle_id, vec![], store),
                ken_host::ResourceKindV1::Buffer => make_ctor(fs.buffer_id, vec![], store),
                ken_host::ResourceKindV1::Mapping => make_ctor(fs.mapping_id, vec![], store),
                ken_host::ResourceKindV1::SpawnPlan => {
                    make_ctor(fs.px10_kind_ids[0], vec![], store)
                }
                ken_host::ResourceKindV1::ChildProcess => {
                    make_ctor(fs.px10_kind_ids[1], vec![], store)
                }
                ken_host::ResourceKindV1::PipeRead => make_ctor(fs.px10_kind_ids[2], vec![], store),
                ken_host::ResourceKindV1::PipeWrite => {
                    make_ctor(fs.px10_kind_ids[3], vec![], store)
                }
                ken_host::ResourceKindV1::SocketListener => {
                    make_ctor(fs.px11_kind_ids[0], vec![], store)
                }
                ken_host::ResourceKindV1::SocketStream => {
                    make_ctor(fs.px11_kind_ids[1], vec![], store)
                }
                ken_host::ResourceKindV1::SocketDatagram => {
                    make_ctor(fs.px11_kind_ids[2], vec![], store)
                }
                ken_host::ResourceKindV1::ReadinessSet => {
                    make_ctor(fs.px12_kind_ids[0], vec![], store)
                }
                ken_host::ResourceKindV1::EventCounter => {
                    make_ctor(fs.px12_kind_ids[1], vec![], store)
                }
                ken_host::ResourceKindV1::MonotonicTimer => {
                    make_ctor(fs.px12_kind_ids[2], vec![], store)
                }
                ken_host::ResourceKindV1::SignalClaim => {
                    make_ctor(fs.px12_kind_ids[3], vec![], store)
                }
            };
            let trace = make_ctor(
                fs.private_resource_trace_identity_id,
                vec![
                    EvalVal::Int(i64::from(identity.0 as u32)),
                    EvalVal::Int(i64::from((identity.0 >> 32) as u32)),
                ],
                store,
            );
            let io = io_error_identity_value(io, ids, store);
            make_ctor(fs.release_failed_id, vec![kind, trace, io], store)
        }
        ken_host::ResourceErrorV1::ResourceKindMismatch { expected, actual } => {
            let kind = |kind, store: &mut EvalStore| match kind {
                ken_host::ResourceKindV1::FsHandle => make_ctor(fs.fs_handle_id, vec![], store),
                ken_host::ResourceKindV1::Buffer => make_ctor(fs.buffer_id, vec![], store),
                ken_host::ResourceKindV1::Mapping => make_ctor(fs.mapping_id, vec![], store),
                ken_host::ResourceKindV1::SpawnPlan => {
                    make_ctor(fs.px10_kind_ids[0], vec![], store)
                }
                ken_host::ResourceKindV1::ChildProcess => {
                    make_ctor(fs.px10_kind_ids[1], vec![], store)
                }
                ken_host::ResourceKindV1::PipeRead => make_ctor(fs.px10_kind_ids[2], vec![], store),
                ken_host::ResourceKindV1::PipeWrite => {
                    make_ctor(fs.px10_kind_ids[3], vec![], store)
                }
                ken_host::ResourceKindV1::SocketListener => {
                    make_ctor(fs.px11_kind_ids[0], vec![], store)
                }
                ken_host::ResourceKindV1::SocketStream => {
                    make_ctor(fs.px11_kind_ids[1], vec![], store)
                }
                ken_host::ResourceKindV1::SocketDatagram => {
                    make_ctor(fs.px11_kind_ids[2], vec![], store)
                }
                ken_host::ResourceKindV1::ReadinessSet => {
                    make_ctor(fs.px12_kind_ids[0], vec![], store)
                }
                ken_host::ResourceKindV1::EventCounter => {
                    make_ctor(fs.px12_kind_ids[1], vec![], store)
                }
                ken_host::ResourceKindV1::MonotonicTimer => {
                    make_ctor(fs.px12_kind_ids[2], vec![], store)
                }
                ken_host::ResourceKindV1::SignalClaim => {
                    make_ctor(fs.px12_kind_ids[3], vec![], store)
                }
            };
            let expected = kind(expected, store);
            let actual = kind(actual, store);
            make_ctor(fs.resource_kind_mismatch_id, vec![expected, actual], store)
        }
        ken_host::ResourceErrorV1::BufferLimit => make_ctor(fs.buffer_limit_id, vec![], store),
        ken_host::ResourceErrorV1::AllocationFailed => {
            make_ctor(fs.allocation_failed_id, vec![], store)
        }
        ken_host::ResourceErrorV1::InvalidOffset => make_ctor(fs.invalid_offset_id, vec![], store),
        ken_host::ResourceErrorV1::InvalidBounds => make_ctor(fs.invalid_bounds_id, vec![], store),
        ken_host::ResourceErrorV1::NoProgress => make_ctor(fs.no_progress_id, vec![], store),
        ken_host::ResourceErrorV1::MappingLimit => make_ctor(fs.mapping_limit_id, vec![], store),
    }
}

fn decode_socket_address_v1(value: &EvalVal, fs: &FSIds) -> Option<ken_host::SocketAddressV1> {
    let EvalVal::Ctor { id, args, .. } = value else {
        return None;
    };
    match (*id, args.as_slice()) {
        (id, [EvalVal::Bytes(bytes), port]) if id == fs.px11_address_ids[0] => {
            Some(ken_host::SocketAddressV1::Inet4 {
                octets: bytes.as_slice().try_into().ok()?,
                port: eval_to_bigint(port)?.to_u16()?,
            })
        }
        (id, [EvalVal::Bytes(bytes), port]) if id == fs.px11_address_ids[1] => {
            Some(ken_host::SocketAddressV1::Inet6 {
                octets: bytes.as_slice().try_into().ok()?,
                port: eval_to_bigint(port)?.to_u16()?,
            })
        }
        (id, [EvalVal::Bytes(path)]) if id == fs.px11_address_ids[2] => {
            Some(ken_host::SocketAddressV1::Unix { path: path.clone() })
        }
        _ => None,
    }
}

fn socket_address_value_v1(
    address: ken_host::SocketAddressV1,
    fs: &FSIds,
    store: &mut EvalStore,
) -> EvalVal {
    match address {
        ken_host::SocketAddressV1::Inet4 { octets, port } => make_ctor(
            fs.px11_address_ids[0],
            vec![
                EvalVal::Bytes(octets.to_vec()),
                EvalVal::Int(i64::from(port)),
            ],
            store,
        ),
        ken_host::SocketAddressV1::Inet6 { octets, port } => make_ctor(
            fs.px11_address_ids[1],
            vec![
                EvalVal::Bytes(octets.to_vec()),
                EvalVal::Int(i64::from(port)),
            ],
            store,
        ),
        ken_host::SocketAddressV1::Unix { path } => {
            make_ctor(fs.px11_address_ids[2], vec![EvalVal::Bytes(path)], store)
        }
    }
}

fn nullary_id(value: &EvalVal) -> Option<GlobalId> {
    match value {
        EvalVal::Ctor { id, args, .. } if args.is_empty() => Some(*id),
        _ => None,
    }
}

/// The numbers of groups as a `List Int`, in their order.
fn group_list_value(groups: &[u32], int: &EvalVal, fs: &FSIds, store: &mut EvalStore) -> EvalVal {
    groups.iter().rev().fold(
        make_ctor(fs.nil_id, vec![int.clone()], store),
        |tail, &group| {
            let group = EvalVal::Int(i64::from(group));
            make_ctor(fs.cons_id, vec![int.clone(), group, tail], store)
        },
    )
}

/// `None`, or `Some` of the account that `constructor` makes of a name and its
/// numbers.
fn optional_account_value(
    account: Option<(Vec<u8>, Vec<EvalVal>)>,
    constructor: GlobalId,
    fs: &FSIds,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Result<EvalVal, ()> {
    let (family, index) = globals.constructor(constructor).ok_or(())?;
    let family = checked_codomain(&family.constructors.get(index).ok_or(())?.type_);
    let family = checked_type_value(family, globals, store);
    Ok(match account {
        Some((name, numbers)) => {
            let mut fields = vec![EvalVal::Bytes(name)];
            fields.extend(numbers);
            let account = make_ctor(constructor, fields, store);
            make_ctor(fs.some_id, vec![family, account], store)
        }
        None => make_ctor(fs.none_id, vec![family], store),
    })
}

fn decode_readiness_kind(value: &EvalVal, fs: &FSIds) -> Option<ken_host::ResourceKindV1> {
    use ken_host::ResourceKindV1 as Kind;
    let id = nullary_id(value)?;
    ken_host::resource_kind_population_v1()?
        .into_iter()
        .find_map(|(kind, _)| {
            let expected = match kind {
                Kind::FsHandle => fs.fs_handle_id,
                Kind::Buffer => fs.buffer_id,
                Kind::Mapping => fs.mapping_id,
                Kind::SpawnPlan => fs.px10_kind_ids[0],
                Kind::ChildProcess => fs.px10_kind_ids[1],
                Kind::PipeRead => fs.px10_kind_ids[2],
                Kind::PipeWrite => fs.px10_kind_ids[3],
                Kind::SocketListener => fs.px11_kind_ids[0],
                Kind::SocketStream => fs.px11_kind_ids[1],
                Kind::SocketDatagram => fs.px11_kind_ids[2],
                Kind::ReadinessSet => fs.px12_kind_ids[0],
                Kind::EventCounter => fs.px12_kind_ids[1],
                Kind::MonotonicTimer => fs.px12_kind_ids[2],
                Kind::SignalClaim => fs.px12_kind_ids[3],
            };
            (id == expected).then_some(kind)
        })
}

fn readiness_event_value(
    event: ken_host::ReadinessEventV1,
    fs: &FSIds,
    store: &mut EvalStore,
) -> EvalVal {
    let tag = EvalVal::Int(i64::from(event.tag()));
    match event {
        ken_host::ReadinessEventV1::MemberReady(_, interest) => {
            let interest = make_ctor(fs.px12_interest_ids[interest as usize], vec![], store);
            make_ctor(fs.px12_event_ids[0], vec![tag, interest], store)
        }
        ken_host::ReadinessEventV1::MemberReleased(_) => {
            make_ctor(fs.px12_event_ids[1], vec![tag], store)
        }
    }
}

fn fs_dispatch<H: HostHandler>(
    op_id: GlobalId,
    args: &[EvalVal],
    handler: &mut H,
    resources: &mut ken_host::ResourceTableV1,
    revocation: &mut ken_host::RevocationDomain,
    fs: &FSIds,
    ids: &ConsoleIds,
    globals: &GlobalEnv,
    reply_slots: Option<&[EvalVal]>,
    store: &mut EvalStore,
    recorder: Option<&mut EffectTraceRecorder>,
) -> Option<Result<EvalVal, ()>> {
    let bytes_at = |index| match args.get(index) {
        Some(EvalVal::Bytes(bytes)) => Some(bytes.clone()),
        _ => None,
    };
    let (operation, request, operation_id) = if op_id == fs.readfile_id {
        (
            ken_host::HostOpV1::FsReadFile,
            ken_host::CanonicalRequestV1::FsReadFile { path: bytes_at(2)? },
            fs.op_read_file_id,
        )
    } else if op_id == fs.writefile_id {
        let create_policy = match args.get(3) {
            Some(EvalVal::Ctor { id, .. }) if *id == fs.create_new_id => {
                ken_host::CreatePolicyV1::CreateNew
            }
            Some(EvalVal::Ctor { id, .. }) if *id == fs.create_or_truncate_id => {
                ken_host::CreatePolicyV1::CreateOrTruncate
            }
            Some(EvalVal::Ctor { id, .. }) if *id == fs.create_or_keep_id => {
                ken_host::CreatePolicyV1::CreateOrKeep
            }
            Some(EvalVal::Ctor { id, .. }) if *id == fs.create_new_private_id => {
                ken_host::CreatePolicyV1::CreateNewPrivate
            }
            _ => return Some(Err(())),
        };
        (
            ken_host::HostOpV1::FsWriteFile,
            ken_host::CanonicalRequestV1::FsWriteFile {
                path: bytes_at(2)?,
                create_policy,
                bytes: bytes_at(4)?,
            },
            fs.op_write_file_id,
        )
    } else if op_id == fs.appendfile_id {
        (
            ken_host::HostOpV1::FsAppendFile,
            ken_host::CanonicalRequestV1::FsAppendFile {
                path: bytes_at(2)?,
                bytes: bytes_at(3)?,
            },
            fs.op_append_file_id,
        )
    } else if op_id == fs.metadata_id {
        (
            ken_host::HostOpV1::FsMetadata,
            ken_host::CanonicalRequestV1::FsMetadata { path: bytes_at(2)? },
            fs.op_metadata_id,
        )
    } else if op_id == fs.read_link_id {
        (
            ken_host::HostOpV1::FsReadLink,
            ken_host::CanonicalRequestV1::FsReadLink { path: bytes_at(2)? },
            fs.op_read_link_id,
        )
    } else if op_id == fs.createdirectory_id {
        let Some(private) = args.get(3).and_then(|value| decode_bool(value, ids)) else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::FsCreateDirectory,
            ken_host::CanonicalRequestV1::FsCreateDirectory {
                path: bytes_at(2)?,
                private,
            },
            fs.op_create_directory_id,
        )
    } else if op_id == fs.removefile_id {
        (
            ken_host::HostOpV1::FsRemoveFile,
            ken_host::CanonicalRequestV1::FsRemoveFile { path: bytes_at(2)? },
            fs.op_remove_file_id,
        )
    } else if op_id == fs.removedirectory_id {
        let Some(recursive) = args.get(2).and_then(|value| decode_bool(value, ids)) else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::FsRemoveDirectory,
            ken_host::CanonicalRequestV1::FsRemoveDirectory {
                recursive,
                path: bytes_at(3)?,
            },
            fs.op_remove_directory_id,
        )
    } else if op_id == fs.rename_id {
        (
            ken_host::HostOpV1::FsRename,
            ken_host::CanonicalRequestV1::FsRename {
                source: bytes_at(2)?,
                destination: bytes_at(3)?,
            },
            fs.op_rename_id,
        )
    } else if op_id == fs.create_symbolic_link_id {
        (
            ken_host::HostOpV1::FsCreateSymbolicLink,
            ken_host::CanonicalRequestV1::FsCreateSymbolicLink {
                text: bytes_at(2)?,
                path: bytes_at(3)?,
            },
            fs.op_create_symbolic_link_id,
        )
    } else if op_id == fs.create_hard_link_id {
        (
            ken_host::HostOpV1::FsCreateHardLink,
            ken_host::CanonicalRequestV1::FsCreateHardLink {
                existing: bytes_at(2)?,
                path: bytes_at(3)?,
            },
            fs.op_create_hard_link_id,
        )
    } else if op_id == fs.set_times_id {
        let path = bytes_at(2)?;
        let time = |at: usize| args.get(at).and_then(|value| decode_file_time(value, fs));
        let (Some(accessed), Some(modified), Some(entry)) = (
            time(3),
            time(4),
            args.get(5).and_then(|value| decode_bool(value, ids)),
        ) else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::FsSetTimes,
            ken_host::CanonicalRequestV1::FsSetTimes {
                path,
                accessed,
                modified,
                entry,
            },
            fs.op_set_times_id,
        )
    } else if op_id == fs.change_owner_id {
        let path = bytes_at(2)?;
        let number = |at: usize| {
            let given = decode_optional_u64(args.get(at)?, fs)?;
            Some(ken_host::OwnerNumberV1::of(given))
        };
        let (Some(owner), Some(group), Some(entry)) = (
            number(3),
            number(4),
            args.get(5).and_then(|value| decode_bool(value, ids)),
        ) else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::FsChangeOwner,
            ken_host::CanonicalRequestV1::FsChangeOwner {
                path,
                owner,
                group,
                entry,
            },
            fs.op_change_owner_id,
        )
    } else if op_id == fs.change_mode_id {
        let path = bytes_at(2)?;
        let mode = eval_to_bigint(args.get(3)?).and_then(|mode| mode.to_u16());
        let Some(mode) = mode.filter(|mode| mode & !0o7777 == 0) else {
            let cause = make_ctor(ids.invalidinput_id, vec![], store);
            let error = file_error_value(fs.op_change_mode_id, &path, cause, fs, globals, store);
            return Some(Ok(make_result(false, error, reply_slots, ids, store)));
        };
        let Some(entry) = args.get(4).and_then(|value| decode_bool(value, ids)) else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::FsChangeMode,
            ken_host::CanonicalRequestV1::FsChangeMode { path, mode, entry },
            fs.op_change_mode_id,
        )
    } else if op_id == fs.private_fs_open_directory_id {
        (
            ken_host::HostOpV1::FsOpenDirectory,
            ken_host::CanonicalRequestV1::FsOpenDirectory { path: bytes_at(2)? },
            fs.op_read_directory_id,
        )
    } else if op_id == fs.private_fs_enter_directory_id {
        let Some(entry) = args.get(3).and_then(|value| decode_bool(value, ids)) else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::FsEnterDirectory,
            ken_host::CanonicalRequestV1::FsEnterDirectory {
                path: bytes_at(2)?,
                entry,
            },
            fs.op_read_directory_id,
        )
    } else if op_id == fs.private_fs_read_directory_batch_id {
        (
            ken_host::HostOpV1::FsReadDirectoryBatch,
            ken_host::CanonicalRequestV1::FsReadDirectoryBatch,
            fs.op_read_directory_id,
        )
    } else if op_id == fs.private_fs_open_id {
        let mode = match args.get(3) {
            Some(EvalVal::Ctor { id, .. }) if *id == fs.resource_read_id => {
                ken_host::FsOpenModeV1::Read
            }
            Some(EvalVal::Ctor { id, .. }) if *id == fs.resource_metadata_mode_id => {
                ken_host::FsOpenModeV1::Metadata
            }
            Some(EvalVal::Ctor { id, args, .. }) if *id == fs.resource_write_create_id => {
                let policy = match args.first() {
                    Some(EvalVal::Ctor { id, .. }) if *id == fs.create_new_id => {
                        ken_host::CreatePolicyV1::CreateNew
                    }
                    Some(EvalVal::Ctor { id, .. }) if *id == fs.create_or_truncate_id => {
                        ken_host::CreatePolicyV1::CreateOrTruncate
                    }
                    Some(EvalVal::Ctor { id, .. }) if *id == fs.create_or_keep_id => {
                        ken_host::CreatePolicyV1::CreateOrKeep
                    }
                    Some(EvalVal::Ctor { id, .. }) if *id == fs.create_new_private_id => {
                        ken_host::CreatePolicyV1::CreateNewPrivate
                    }
                    _ => return Some(Err(())),
                };
                ken_host::FsOpenModeV1::WriteCreate(policy)
            }
            Some(EvalVal::Ctor { id, .. }) if *id == fs.resource_write_existing_id => {
                ken_host::FsOpenModeV1::WriteExisting
            }
            _ => return Some(Err(())),
        };
        (
            ken_host::HostOpV1::FsOpen,
            ken_host::CanonicalRequestV1::FsOpen {
                path: bytes_at(2)?,
                mode,
            },
            fs.op_read_file_id,
        )
    } else if op_id == fs.private_fs_open_standard_stream_id {
        let [_auth, stream] = args else {
            return Some(Err(()));
        };
        let Some(stream) = decode_stream(stream, ids) else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::FsOpenStandardStream,
            ken_host::CanonicalRequestV1::FsOpenStandardStream {
                stream: to_console_stream_v1(stream),
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_fs_handle_metadata_id {
        (
            ken_host::HostOpV1::FsHandleMetadata,
            ken_host::CanonicalRequestV1::FsHandleMetadata,
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_buffer_allocate_id {
        let capacity = match narrow_host_u64(args.get(1)?, ken_host::ResourceErrorV1::InvalidBounds)
        {
            Ok(capacity) => capacity,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::BufferAllocate,
            ken_host::CanonicalRequestV1::BufferAllocate { capacity },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_mapping_allocate_id {
        let length = match narrow_host_u64(args.get(1)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(length) => length,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        let protection = match args.get(2) {
            Some(EvalVal::Ctor { id, .. }) if *id == fs.mapping_read_only_id => {
                ken_host::MappingProtectionV1::ReadOnly
            }
            Some(EvalVal::Ctor { id, .. }) if *id == fs.mapping_read_write_id => {
                ken_host::MappingProtectionV1::Writable
            }
            _ => return Some(Err(())),
        };
        (
            ken_host::HostOpV1::MappingAllocate,
            ken_host::CanonicalRequestV1::MappingAllocate { length, protection },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_mapping_acquire_file_id {
        let length = match narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(length) => length,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        let protection = match args.get(3) {
            Some(EvalVal::Ctor { id, .. }) if *id == fs.mapping_read_only_id => {
                ken_host::MappingProtectionV1::ReadOnly
            }
            Some(EvalVal::Ctor { id, .. }) if *id == fs.mapping_read_write_id => {
                ken_host::MappingProtectionV1::Writable
            }
            _ => return Some(Err(())),
        };
        (
            ken_host::HostOpV1::MappingAcquireFile,
            ken_host::CanonicalRequestV1::MappingAcquireFile { length, protection },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_mapping_read_view_id {
        let start = match narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(start) => start,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        let length = match narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(length) => length,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::MappingReadView,
            ken_host::CanonicalRequestV1::MappingReadView { start, length },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_mapping_write_view_id {
        let start = match narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(start) => start,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::MappingWriteView,
            ken_host::CanonicalRequestV1::MappingWriteView {
                start,
                bytes: bytes_at(3)?,
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_fs_set_length_id {
        let length = match narrow_host_file_position(args.get(2)?) {
            Ok(length) => length,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::FsSetLength,
            ken_host::CanonicalRequestV1::FsSetLength { length },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_fs_sync_id {
        (
            ken_host::HostOpV1::FsSync,
            ken_host::CanonicalRequestV1::FsSync {
                mode: ken_host::FsSyncModeV1::SyncFull,
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_fs_read_at_id {
        let file_offset = match narrow_host_file_position(args.get(2)?) {
            Ok(file_offset) => file_offset,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        let buffer_start =
            match narrow_host_u64(args.get(4)?, ken_host::ResourceErrorV1::InvalidBounds) {
                Ok(buffer_start) => buffer_start,
                Err(error) => {
                    let error = resource_error_value_v1(error, fs, ids, store);
                    return Some(Ok(make_result(false, error, reply_slots, ids, store)));
                }
            };
        let length = match narrow_host_u64(args.get(5)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(length) => length,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::FsReadAt,
            ken_host::CanonicalRequestV1::FsReadAt {
                file_offset,
                buffer_start,
                length,
            },
            fs.op_read_file_id,
        )
    } else if op_id == fs.private_fs_write_at_id {
        let file_offset = match narrow_host_file_position(args.get(2)?) {
            Ok(file_offset) => file_offset,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        let buffer_start =
            match narrow_host_u64(args.get(4)?, ken_host::ResourceErrorV1::InvalidBounds) {
                Ok(buffer_start) => buffer_start,
                Err(error) => {
                    let error = resource_error_value_v1(error, fs, ids, store);
                    return Some(Ok(make_result(false, error, reply_slots, ids, store)));
                }
            };
        let length = match narrow_host_u64(args.get(5)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(length) => length,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::FsWriteAt,
            ken_host::CanonicalRequestV1::FsWriteAt {
                file_offset,
                buffer_start,
                length,
            },
            fs.op_write_file_id,
        )
    } else if op_id == fs.private_fs_read_next_id || op_id == fs.private_fs_write_next_id {
        let buffer_start =
            narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        let length =
            narrow_host_u64(args.get(4)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        if op_id == fs.private_fs_read_next_id {
            (
                ken_host::HostOpV1::FsReadNext,
                ken_host::CanonicalRequestV1::FsReadNext {
                    buffer_start,
                    length,
                },
                fs.op_read_file_id,
            )
        } else {
            (
                ken_host::HostOpV1::FsWriteNext,
                ken_host::CanonicalRequestV1::FsWriteNext {
                    buffer_start,
                    length,
                },
                fs.op_write_file_id,
            )
        }
    } else if op_id == fs.private_buffer_thaw_id {
        let start = match narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(start) => start,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::BufferThaw,
            ken_host::CanonicalRequestV1::BufferThaw {
                start,
                bytes: bytes_at(3)?,
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_buffer_freeze_id {
        let start = match narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(start) => start,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        let length = match narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds) {
            Ok(length) => length,
            Err(error) => {
                let error = resource_error_value_v1(error, fs, ids, store);
                return Some(Ok(make_result(false, error, reply_slots, ids, store)));
            }
        };
        (
            ken_host::HostOpV1::BufferFreeze,
            ken_host::CanonicalRequestV1::BufferFreeze { start, length },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[0] {
        (
            ken_host::HostOpV1::ProcessPlanOpen,
            ken_host::CanonicalRequestV1::ProcessPlanOpen {
                program: bytes_at(2)?,
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[1] {
        let field = narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        let scalar =
            narrow_host_u64(args.get(5)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        (
            ken_host::HostOpV1::ProcessPlanPush,
            ken_host::CanonicalRequestV1::ProcessPlanPush {
                field,
                first: bytes_at(3)?,
                second: bytes_at(4)?,
                scalar,
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[2] {
        (
            ken_host::HostOpV1::ProcessSpawn,
            ken_host::CanonicalRequestV1::ProcessSpawn,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[3] || op_id == fs.px10_op_ids[4] {
        let fd = if op_id == fs.px10_op_ids[3] {
            0
        } else {
            narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?
        };
        (
            ken_host::HostOpV1::ProcessTakePipe,
            ken_host::CanonicalRequestV1::ProcessTakePipe { fd },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[5] {
        (
            ken_host::HostOpV1::ProcessWait,
            ken_host::CanonicalRequestV1::ProcessWait,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[8] {
        let signal =
            narrow_host_u64(args.get(2)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        (
            ken_host::HostOpV1::ProcessSignal,
            ken_host::CanonicalRequestV1::ProcessSignal { signal },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[9] {
        let lowers = decode_bool(args.get(2)?, ids)?;
        let amount =
            narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        (
            ken_host::HostOpV1::ProcessChangeNiceness,
            ken_host::CanonicalRequestV1::ProcessChangeNiceness {
                change: ken_host::NicenessChangeV1::of(lowers, amount)?,
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px10_op_ids[6] || op_id == fs.px10_op_ids[7] {
        let buffer_start =
            narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        let length =
            narrow_host_u64(args.get(4)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        if op_id == fs.px10_op_ids[6] {
            (
                ken_host::HostOpV1::ResourceStreamRead,
                ken_host::CanonicalRequestV1::ResourceStreamRead {
                    buffer_start,
                    length,
                },
                fs.op_metadata_id,
            )
        } else {
            (
                ken_host::HostOpV1::ResourceStreamWrite,
                ken_host::CanonicalRequestV1::ResourceStreamWrite {
                    buffer_start,
                    length,
                },
                fs.op_metadata_id,
            )
        }
    } else if op_id == fs.px11_op_ids[0] || op_id == fs.px11_op_ids[2] {
        let address = decode_socket_address_v1(args.get(2)?, fs)?;
        if op_id == fs.px11_op_ids[0] {
            (
                ken_host::HostOpV1::NetListen,
                ken_host::CanonicalRequestV1::NetListen { address },
                fs.op_metadata_id,
            )
        } else {
            (
                ken_host::HostOpV1::NetConnect,
                ken_host::CanonicalRequestV1::NetConnect { address },
                fs.op_metadata_id,
            )
        }
    } else if op_id == fs.px11_op_ids[1] {
        (
            ken_host::HostOpV1::NetAccept,
            ken_host::CanonicalRequestV1::NetAccept,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px11_op_ids[3] || op_id == fs.px11_op_ids[4] {
        let buffer_start =
            narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        let length =
            narrow_host_u64(args.get(4)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        if op_id == fs.px11_op_ids[3] {
            (
                ken_host::HostOpV1::NetReceive,
                ken_host::CanonicalRequestV1::NetReceive {
                    buffer_start,
                    length,
                },
                fs.op_metadata_id,
            )
        } else {
            (
                ken_host::HostOpV1::NetSend,
                ken_host::CanonicalRequestV1::NetSend {
                    buffer_start,
                    length,
                },
                fs.op_metadata_id,
            )
        }
    } else if op_id == fs.px11_op_ids[5] {
        let how = match args.get(2) {
            Some(EvalVal::Ctor { id, .. }) if *id == fs.px11_how_ids[0] => 0,
            Some(EvalVal::Ctor { id, .. }) if *id == fs.px11_how_ids[1] => 1,
            Some(EvalVal::Ctor { id, .. }) if *id == fs.px11_how_ids[2] => 2,
            _ => return Some(Err(())),
        };
        (
            ken_host::HostOpV1::NetShutdown,
            ken_host::CanonicalRequestV1::NetShutdown { how },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px11_op_ids[6] {
        (
            ken_host::HostOpV1::NetLocalAddress,
            ken_host::CanonicalRequestV1::NetLocalAddress,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px11_op_ids[7] {
        let address = decode_socket_address_v1(args.get(2)?, fs)?;
        (
            ken_host::HostOpV1::NetDatagramBind,
            ken_host::CanonicalRequestV1::NetDatagramBind { address },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px11_op_ids[8] || op_id == fs.px11_op_ids[9] {
        let buffer_start =
            narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        let length =
            narrow_host_u64(args.get(4)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
        if op_id == fs.px11_op_ids[8] {
            let peer = decode_socket_address_v1(args.get(6)?, fs)?;
            (
                ken_host::HostOpV1::NetDatagramSendTo,
                ken_host::CanonicalRequestV1::NetDatagramSendTo {
                    buffer_start,
                    length,
                    peer,
                },
                fs.op_metadata_id,
            )
        } else {
            (
                ken_host::HostOpV1::NetDatagramReceiveFrom,
                ken_host::CanonicalRequestV1::NetDatagramReceiveFrom {
                    buffer_start,
                    length,
                },
                fs.op_metadata_id,
            )
        }
    } else if op_id == fs.px11_op_ids[10] {
        (
            ken_host::HostOpV1::NetDatagramLocalAddress,
            ken_host::CanonicalRequestV1::NetDatagramLocalAddress,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px11_op_ids[11] {
        let address = decode_socket_address_v1(args.get(2)?, fs)?;
        (
            ken_host::HostOpV1::NetListenReusable,
            ken_host::CanonicalRequestV1::NetListenReusable { address },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px11_op_ids[12] || op_id == fs.px11_op_ids[13] {
        // Spec 38 §1.13.2: the option is decoded by its checked constructor
        // identity, never by spelling; its position is the wire code.
        let option = match args.get(2) {
            Some(EvalVal::Ctor { id, .. }) if *id == fs.px11_option_ids[0] => 0,
            Some(EvalVal::Ctor { id, .. }) if *id == fs.px11_option_ids[1] => 1,
            _ => return Some(Err(())),
        };
        if op_id == fs.px11_op_ids[12] {
            let Some(enabled) = args.get(3).and_then(|value| decode_bool(value, ids)) else {
                return Some(Err(()));
            };
            (
                ken_host::HostOpV1::NetStreamOptionSet,
                ken_host::CanonicalRequestV1::NetStreamOptionSet { option, enabled },
                fs.op_metadata_id,
            )
        } else {
            (
                ken_host::HostOpV1::NetStreamOptionGet,
                ken_host::CanonicalRequestV1::NetStreamOptionGet { option },
                fs.op_metadata_id,
            )
        }
    } else if op_id == fs.resolve_op_id {
        // Spec 38 §1.13.3: the capability is args[1], the name args[2] and
        // the UInt16 port args[3]; anything else is a malformed node.
        let name = match args.get(2) {
            Some(EvalVal::Bytes(name)) => name.clone(),
            _ => return Some(Err(())),
        };
        let Some(port) = args
            .get(3)
            .and_then(eval_to_bigint)
            .and_then(|port| port.to_u16())
        else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::ResolveName,
            ken_host::CanonicalRequestV1::ResolveName { name, port },
            fs.op_metadata_id,
        )
    } else if let Some(index) = fs
        .px12_nonblocking_op_ids
        .iter()
        .position(|&id| id == op_id)
    {
        use ken_host::{CanonicalRequestV1 as Request, HostOpV1 as Op};
        let (operation, request) = if index == 0 {
            (Op::NetAcceptNonblocking, Request::NetAcceptNonblocking)
        } else {
            let buffer_start =
                narrow_host_u64(args.get(3)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
            let length =
                narrow_host_u64(args.get(4)?, ken_host::ResourceErrorV1::InvalidBounds).ok()?;
            match index {
                1 => (
                    Op::NetReceiveNonblocking,
                    Request::NetReceiveNonblocking {
                        buffer_start,
                        length,
                    },
                ),
                2 => (
                    Op::NetSendNonblocking,
                    Request::NetSendNonblocking {
                        buffer_start,
                        length,
                    },
                ),
                3 => (
                    Op::NetDatagramSendToNonblocking,
                    Request::NetDatagramSendToNonblocking {
                        buffer_start,
                        length,
                        peer: decode_socket_address_v1(args.get(6)?, fs)?,
                    },
                ),
                4 => (
                    Op::NetDatagramReceiveFromNonblocking,
                    Request::NetDatagramReceiveFromNonblocking {
                        buffer_start,
                        length,
                    },
                ),
                _ => unreachable!("checked nonblocking operation inventory"),
            }
        };
        (operation, request, fs.op_metadata_id)
    } else if let Some(index) = fs.system_op_ids.iter().position(|&id| id == op_id) {
        use ken_host::{CanonicalRequestV1 as Request, HostOpV1 as Op};
        let (operation, request) = match (index, args) {
            (0, [_auth]) => (Op::SystemNames, Request::SystemNames),
            (1, [_auth]) => (Op::SystemProcessors, Request::SystemProcessors),
            (2, [_auth]) => (Op::SystemIdentity, Request::SystemIdentity),
            (3 | 4, [_auth, by_name, number, EvalVal::Bytes(name)]) => {
                let account = if decode_bool(by_name, ids)? {
                    ken_host::AccountKeyV1::Name(name.clone())
                } else {
                    // No account has the greatest number, so it stands for every
                    // number that does not fit.
                    let number = eval_to_bigint(number)?.to_u64().unwrap_or(u64::MAX);
                    ken_host::AccountKeyV1::Number(number)
                };
                if index == 3 {
                    (Op::SystemUser, Request::SystemUser { account })
                } else {
                    (Op::SystemGroup, Request::SystemGroup { account })
                }
            }
            (5, [_auth, EvalVal::Bytes(name)]) => {
                (Op::SystemUserGroups, Request::SystemUserGroups { name: name.clone() })
            }
            (6, [_auth]) => (Op::SystemNiceness, Request::SystemNiceness),
            _ => return Some(Err(())),
        };
        (operation, request, fs.op_metadata_id)
    } else if op_id == fs.px12_op_ids[0] {
        let [_auth] = args else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::ReadinessOpen,
            ken_host::CanonicalRequestV1::ReadinessOpen,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_op_ids[1] {
        let [_auth, _set, kind, _member, interest, mode, tag] = args else {
            return Some(Err(()));
        };
        let kind = decode_readiness_kind(kind, fs)?;
        let interest = nullary_id(interest)?;
        let interest = fs.px12_interest_ids.iter().position(|&id| id == interest)?;
        let interest = ken_host::ReadinessInterestV1::from_code(interest as u8)?;
        let mode_id = nullary_id(mode)?;
        let Some(code) = fs.px12_mode_ids.iter().position(|&id| id == mode_id) else {
            return Some(Err(()));
        };
        let mode = ken_host::ReadinessModeV1::from_code(code as u8)?;
        let tag = eval_to_bigint(tag)?.to_u16()?;
        (
            ken_host::HostOpV1::ReadinessRegister,
            ken_host::CanonicalRequestV1::ReadinessRegister {
                kind,
                interest,
                mode,
                tag,
            },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_op_ids[2] {
        let [_auth, _set, tag] = args else {
            return Some(Err(()));
        };
        let tag = eval_to_bigint(tag)?.to_u16()?;
        (
            ken_host::HostOpV1::ReadinessDeregister,
            ken_host::CanonicalRequestV1::ReadinessDeregister { tag },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_op_ids[3] {
        let [_auth, _set, deadline] = args else {
            return Some(Err(()));
        };
        let deadline = deadline_nanoseconds(deadline, fs.readiness_deadline_ids)?.to_u64();
        (
            ken_host::HostOpV1::ReadinessWait,
            ken_host::CanonicalRequestV1::ReadinessWait { deadline },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_op_ids[4] {
        let [_auth, _set, tag] = args else {
            return Some(Err(()));
        };
        let tag = eval_to_bigint(tag)?.to_u16()?;
        (
            ken_host::HostOpV1::ReadinessRearm,
            ken_host::CanonicalRequestV1::ReadinessRearm { tag },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_counter_op_ids[0] {
        let [_auth] = args else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::EventCounterOpen,
            ken_host::CanonicalRequestV1::EventCounterOpen,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_counter_op_ids[1] {
        let [_auth, _counter, amount] = args else {
            return Some(Err(()));
        };
        let amount = eval_to_bigint(amount)?.to_u64()?;
        (
            ken_host::HostOpV1::EventCounterAdd,
            ken_host::CanonicalRequestV1::EventCounterAdd { amount },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_counter_op_ids[2] {
        let [_auth, _counter] = args else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::EventCounterTake,
            ken_host::CanonicalRequestV1::EventCounterTake,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_timer_op_ids[0] {
        let [_auth] = args else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::MonotonicTimerOpen,
            ken_host::CanonicalRequestV1::MonotonicTimerOpen,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_timer_op_ids[1] {
        let [_auth, _timer, first, period] = args else {
            return Some(Err(()));
        };
        let first = deadline_nanoseconds(first, fs.readiness_deadline_ids)?.to_u64();
        let period = decode_optional_u64(period, fs)?;
        (
            ken_host::HostOpV1::MonotonicTimerArm,
            ken_host::CanonicalRequestV1::MonotonicTimerArm { first, period },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_timer_op_ids[2] {
        let [_auth, _timer] = args else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::MonotonicTimerDisarm,
            ken_host::CanonicalRequestV1::MonotonicTimerDisarm,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_timer_op_ids[3] {
        let [_auth, _timer] = args else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::MonotonicTimerTake,
            ken_host::CanonicalRequestV1::MonotonicTimerTake,
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_signal_op_ids[0] {
        let [_auth, signals] = args else {
            return Some(Err(()));
        };
        let mut current = signals;
        let mut mask = 0;
        loop {
            match current {
                EvalVal::Ctor { id, args, .. } if *id == fs.nil_id && args.len() == 1 => break,
                EvalVal::Ctor { id, args, .. } if *id == fs.cons_id => {
                    let [_element, EvalVal::Ctor { id, args: head, .. }, tail] = args.as_slice()
                    else {
                        return None;
                    };
                    if !head.is_empty() {
                        return None;
                    }
                    let i = fs.px12_signal_ids.iter().position(|ctor| ctor == id)?;
                    mask |= 1 << i;
                    current = tail;
                }
                _ => return None,
            }
        }
        (
            ken_host::HostOpV1::SignalClaimOpen,
            ken_host::CanonicalRequestV1::SignalClaimOpen { signals: mask },
            fs.op_metadata_id,
        )
    } else if op_id == fs.px12_signal_op_ids[1] {
        let [_auth, _claim] = args else {
            return Some(Err(()));
        };
        (
            ken_host::HostOpV1::SignalClaimTake,
            ken_host::CanonicalRequestV1::SignalClaimTake,
            fs.op_metadata_id,
        )
    } else if op_id == fs.private_resource_release_id || op_id == fs.private_bracket_release_id {
        (
            ken_host::HostOpV1::ResourceRelease,
            ken_host::CanonicalRequestV1::ResourceRelease,
            fs.op_metadata_id,
        )
    } else {
        return None;
    };

    let mut capabilities = ken_host::CapabilityTableV1::default();
    let token = if matches!(
        operation,
        ken_host::HostOpV1::FsHandleMetadata
            | ken_host::HostOpV1::FsOpenStandardStream
            | ken_host::HostOpV1::FsReadDirectoryBatch
            | ken_host::HostOpV1::FsSetLength
            | ken_host::HostOpV1::FsSync
            | ken_host::HostOpV1::BufferAllocate
            | ken_host::HostOpV1::FsReadAt
            | ken_host::HostOpV1::FsWriteAt
            | ken_host::HostOpV1::FsReadNext
            | ken_host::HostOpV1::FsWriteNext
            | ken_host::HostOpV1::BufferFreeze
            | ken_host::HostOpV1::BufferThaw
            | ken_host::HostOpV1::MappingAllocate
            | ken_host::HostOpV1::MappingReadView
            | ken_host::HostOpV1::MappingWriteView
            | ken_host::HostOpV1::MappingAcquireFile
            | ken_host::HostOpV1::ResourceStreamRead
            | ken_host::HostOpV1::ResourceStreamWrite
            | ken_host::HostOpV1::ProcessPlanPush
            | ken_host::HostOpV1::ProcessSpawn
            | ken_host::HostOpV1::ProcessTakePipe
            | ken_host::HostOpV1::ProcessWait
            | ken_host::HostOpV1::ProcessSignal
            | ken_host::HostOpV1::NetAccept
            | ken_host::HostOpV1::NetAcceptNonblocking
            | ken_host::HostOpV1::NetReceive
            | ken_host::HostOpV1::NetReceiveNonblocking
            | ken_host::HostOpV1::NetSend
            | ken_host::HostOpV1::NetSendNonblocking
            | ken_host::HostOpV1::NetShutdown
            | ken_host::HostOpV1::NetLocalAddress
            | ken_host::HostOpV1::NetDatagramSendTo
            | ken_host::HostOpV1::NetDatagramSendToNonblocking
            | ken_host::HostOpV1::NetDatagramReceiveFrom
            | ken_host::HostOpV1::NetDatagramReceiveFromNonblocking
            | ken_host::HostOpV1::NetDatagramLocalAddress
            | ken_host::HostOpV1::NetStreamOptionSet
            | ken_host::HostOpV1::NetStreamOptionGet
            | ken_host::HostOpV1::ReadinessOpen
            | ken_host::HostOpV1::EventCounterOpen
            | ken_host::HostOpV1::MonotonicTimerOpen
            | ken_host::HostOpV1::SignalClaimOpen
            | ken_host::HostOpV1::ReadinessRegister
            | ken_host::HostOpV1::ReadinessDeregister
            | ken_host::HostOpV1::ReadinessWait
            | ken_host::HostOpV1::ReadinessRearm
            | ken_host::HostOpV1::EventCounterAdd
            | ken_host::HostOpV1::EventCounterTake
            | ken_host::HostOpV1::MonotonicTimerArm
            | ken_host::HostOpV1::MonotonicTimerDisarm
            | ken_host::HostOpV1::MonotonicTimerTake
            | ken_host::HostOpV1::SignalClaimTake
            | ken_host::HostOpV1::SystemNames
            | ken_host::HostOpV1::SystemProcessors
            | ken_host::HostOpV1::SystemIdentity
            | ken_host::HostOpV1::SystemUser
            | ken_host::HostOpV1::SystemGroup
            | ken_host::HostOpV1::SystemUserGroups
            | ken_host::HostOpV1::SystemNiceness
            | ken_host::HostOpV1::ResourceRelease
    ) {
        None
    } else {
        match args.get(1) {
            Some(EvalVal::Cap(capability)) => Some(capabilities.insert(
                ken_host::CapabilityGrantV1::of_capability(
                    ken_host::program_caps_fs_trace_identity_v1(),
                    capability.clone(),
                    revocation,
                ),
            )),
            Some(EvalVal::DirectoryCap(directory)) => {
                Some(ken_host::CapabilityTokenV1::of_directory(*directory))
            }
            _ => None,
        }
    };
    let resource = if matches!(
        operation,
        ken_host::HostOpV1::FsHandleMetadata
            | ken_host::HostOpV1::FsReadDirectoryBatch
            | ken_host::HostOpV1::FsSetLength
            | ken_host::HostOpV1::FsSync
            | ken_host::HostOpV1::MappingAcquireFile
            | ken_host::HostOpV1::BufferThaw
            | ken_host::HostOpV1::ProcessPlanPush
            | ken_host::HostOpV1::ProcessSpawn
            | ken_host::HostOpV1::ProcessTakePipe
            | ken_host::HostOpV1::ProcessWait
            | ken_host::HostOpV1::ProcessSignal
            | ken_host::HostOpV1::NetAccept
            | ken_host::HostOpV1::NetAcceptNonblocking
            | ken_host::HostOpV1::NetShutdown
            | ken_host::HostOpV1::NetDatagramLocalAddress
            | ken_host::HostOpV1::NetStreamOptionSet
            | ken_host::HostOpV1::NetStreamOptionGet
            | ken_host::HostOpV1::ReadinessDeregister
            | ken_host::HostOpV1::ReadinessWait
            | ken_host::HostOpV1::ReadinessRearm
            | ken_host::HostOpV1::EventCounterAdd
            | ken_host::HostOpV1::EventCounterTake
            | ken_host::HostOpV1::MonotonicTimerArm
            | ken_host::HostOpV1::MonotonicTimerDisarm
            | ken_host::HostOpV1::MonotonicTimerTake
            | ken_host::HostOpV1::SignalClaimTake
    ) {
        match args.get(1) {
            Some(EvalVal::ResourceToken(token)) => Some(*token),
            _ => None,
        }
    } else if operation == ken_host::HostOpV1::NetLocalAddress {
        match args.get(1) {
            Some(EvalVal::Ctor { id, args, .. }) if fs.px11_target_ids.contains(id) => {
                match args.first() {
                    Some(EvalVal::ResourceToken(token)) => Some(*token),
                    _ => None,
                }
            }
            _ => None,
        }
    } else if operation == ken_host::HostOpV1::ResourceRelease {
        match args.get(2) {
            Some(EvalVal::ResourceToken(token)) => Some(*token),
            _ => None,
        }
    } else {
        None
    };
    let resource_inputs = match operation {
        ken_host::HostOpV1::FsReadNext
        | ken_host::HostOpV1::ResourceStreamRead
        | ken_host::HostOpV1::NetReceive
        | ken_host::HostOpV1::NetReceiveNonblocking
        | ken_host::HostOpV1::NetDatagramReceiveFrom
        | ken_host::HostOpV1::NetDatagramReceiveFromNonblocking => match (args.get(1), args.get(2))
        {
            (Some(EvalVal::ResourceToken(stream)), Some(EvalVal::ResourceToken(buffer))) => {
                ken_host::ResourceInputsV1::FileBuffer {
                    file: *stream,
                    buffer: *buffer,
                }
            }
            _ => return Some(Err(())),
        },
        ken_host::HostOpV1::FsWriteNext
        | ken_host::HostOpV1::ResourceStreamWrite
        | ken_host::HostOpV1::NetSend
        | ken_host::HostOpV1::NetSendNonblocking
        | ken_host::HostOpV1::NetDatagramSendTo
        | ken_host::HostOpV1::NetDatagramSendToNonblocking => {
            match (args.get(1), args.get(2), args.get(5)) {
                (
                    Some(EvalVal::ResourceToken(stream)),
                    Some(EvalVal::ResourceToken(buffer)),
                    Some(EvalVal::ResourceToken(origin)),
                ) => ken_host::ResourceInputsV1::FileBufferSpan {
                    file: *stream,
                    target_buffer: *buffer,
                    span_origin: *origin,
                },
                _ => return Some(Err(())),
            }
        }
        ken_host::HostOpV1::FsReadAt => match (args.get(1), args.get(3)) {
            (Some(EvalVal::ResourceToken(file)), Some(EvalVal::ResourceToken(buffer))) => {
                ken_host::ResourceInputsV1::FileBuffer {
                    file: *file,
                    buffer: *buffer,
                }
            }
            _ => return Some(Err(())),
        },
        // PX8-SPAN-PROV: `writeAt`'s effect op carries the trailing
        // `span_origin` acquisition token (args[6]); the dispatcher rejects a
        // foreign-acquisition span before any backend write.
        ken_host::HostOpV1::FsWriteAt => match (args.get(1), args.get(3), args.get(6)) {
            (
                Some(EvalVal::ResourceToken(file)),
                Some(EvalVal::ResourceToken(buffer)),
                Some(EvalVal::ResourceToken(span_origin)),
            ) => ken_host::ResourceInputsV1::FileBufferSpan {
                file: *file,
                target_buffer: *buffer,
                span_origin: *span_origin,
            },
            _ => return Some(Err(())),
        },
        // PX8-SPAN-PROV: `spanBytes`/`freeze` carries the trailing `span_origin`
        // acquisition token (args[4]).
        ken_host::HostOpV1::BufferFreeze => match (args.get(1), args.get(4)) {
            (Some(EvalVal::ResourceToken(token)), Some(EvalVal::ResourceToken(span_origin))) => {
                ken_host::ResourceInputsV1::BufferSpanTarget {
                    target: *token,
                    span_origin: *span_origin,
                }
            }
            _ => return Some(Err(())),
        },
        ken_host::HostOpV1::MappingReadView | ken_host::HostOpV1::MappingWriteView => {
            match (args.get(1), args.get(4)) {
                (
                    Some(EvalVal::ResourceToken(target)),
                    Some(EvalVal::ResourceToken(span_origin)),
                ) => ken_host::ResourceInputsV1::MappingSpanTarget {
                    target: *target,
                    span_origin: *span_origin,
                },
                _ => return Some(Err(())),
            }
        }
        ken_host::HostOpV1::ReadinessRegister => match (args.get(1), args.get(3)) {
            (Some(EvalVal::ResourceToken(set)), Some(EvalVal::ResourceToken(member))) => {
                ken_host::ResourceInputsV1::ReadinessMember {
                    set: *set,
                    member: *member,
                }
            }
            _ => return Some(Err(())),
        },
        _ => resource.map_or(
            ken_host::ResourceInputsV1::None,
            ken_host::ResourceInputsV1::Target,
        ),
    };
    let mut backend = InterpreterHostBackend { handler };
    let reply = ken_host::dispatch_host_op_v1(
        &mut backend,
        &capabilities,
        revocation,
        resources,
        operation,
        token,
        resource_inputs,
        &request,
    )
    .map_err(|_| ());
    // PX8-SPAN-PROV: a successful `readAt` or `thaw` mints its `BufferSpan` bound
    // to the buffer operand's acquisition (the request seat). Retain that token so
    // the reifier can copy it into the span's constructor-private origin field.
    let span_origin = match resource_inputs {
        ken_host::ResourceInputsV1::FileBuffer { buffer, .. } => Some(buffer),
        ken_host::ResourceInputsV1::Target(buffer)
            if operation == ken_host::HostOpV1::BufferThaw =>
        {
            Some(buffer)
        }
        _ => None,
    };
    let reply = reply.and_then(|reply| {
        if let Some(recorder) = recorder {
            recorder.record(operation, request.clone(), &reply);
        }
        if let ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::File(error)) =
            &reply.outcome
        {
            if let ken_host::FileErrorCauseV1::Capability(denial) = &error.cause {
                backend.handler.fs_denied(from_denial_v1(denial));
            }
        }
        reify_host_reply_v1(
            reply.outcome,
            reply.resource_token,
            span_origin,
            &request,
            operation_id,
            fs,
            ids,
            globals,
            reply_slots,
            store,
        )
    });
    Some(reply)
}

fn buffer_nat_value(value: u64, fs: &FSIds, store: &mut EvalStore) -> Result<EvalVal, ()> {
    if let Some(ids) = store.checked_nat_ids() {
        assert_eq!(
            (fs.zero_id, fs.suc_id),
            (ids.zero_id, ids.suc_id),
            "buffer Nat identity differs from the configured evaluator"
        );
        return Ok(ids.value(value));
    }
    let mut result = make_ctor(fs.zero_id, vec![], store);
    for _ in 0..usize::try_from(value).map_err(|_| ())? {
        result = make_ctor(fs.suc_id, vec![result], store);
    }
    Ok(result)
}

/// The span of `length` octets from `start` in the buffer acquired as `origin`.
fn buffer_span_value(
    origin: ken_host::ResourceTokenV1,
    start: u64,
    length: u64,
    fs: &FSIds,
    store: &mut EvalStore,
) -> Result<EvalVal, ()> {
    let budget = buffer_nat_value(length, fs, store)?;
    let fields = vec![
        EvalVal::ResourceToken(origin),
        EvalVal::BigInt(BigInt::from(start)),
        budget,
    ];
    Ok(make_ctor(fs.private_buffer_span_id, fields, store))
}

/// Interp's own private entry gate over the shared classifier
/// (`CanonicalOutcomeV1::transfer_request_bound`, `dec_7kcbc14ybndbq`) —
/// independent of `effect_wire`'s validator because wire admission and
/// interpreter reification are two boundaries, neither trusting the other.
/// No wildcard arm: a future `TransferRequestBoundV1` variant is a compile
/// error here, not a silently-accepted budget.
fn validate_transfer_request_bound(
    request: &ken_host::CanonicalRequestV1,
    outcome: &ken_host::CanonicalOutcomeV1,
) -> Result<(), ()> {
    match outcome.transfer_request_bound() {
        None => Ok(()),
        Some(ken_host::TransferRequestBoundV1::ReadAt(transferred)) => {
            match request {
                ken_host::CanonicalRequestV1::FsReadAt { length, .. }
                | ken_host::CanonicalRequestV1::FsReadNext { length, .. }
                | ken_host::CanonicalRequestV1::ResourceStreamRead { length, .. }
                | ken_host::CanonicalRequestV1::NetReceive { length, .. }
                | ken_host::CanonicalRequestV1::NetReceiveNonblocking { length, .. }
                | ken_host::CanonicalRequestV1::NetDatagramReceiveFrom { length, .. }
                | ken_host::CanonicalRequestV1::NetDatagramReceiveFromNonblocking {
                    length, ..
                } if transferred.effective_request() <= *length => Ok(()),
                _ => Err(()),
            }
        }
        Some(ken_host::TransferRequestBoundV1::WriteAt(transferred)) => match request {
            ken_host::CanonicalRequestV1::FsWriteAt { length, .. }
            | ken_host::CanonicalRequestV1::FsWriteNext { length, .. }
            | ken_host::CanonicalRequestV1::ResourceStreamWrite { length, .. }
            | ken_host::CanonicalRequestV1::NetSend { length, .. }
            | ken_host::CanonicalRequestV1::NetSendNonblocking { length, .. }
                if transferred.effective_request() <= *length =>
            {
                Ok(())
            }
            _ => Err(()),
        },
    }
}

fn reify_host_reply_v1(
    outcome: ken_host::CanonicalOutcomeV1,
    resource_token: Option<ken_host::ResourceTokenV1>,
    span_origin: Option<ken_host::ResourceTokenV1>,
    request: &ken_host::CanonicalRequestV1,
    operation_id: GlobalId,
    fs: &FSIds,
    ids: &ConsoleIds,
    globals: &GlobalEnv,
    reply_slots: Option<&[EvalVal]>,
    store: &mut EvalStore,
) -> Result<EvalVal, ()> {
    validate_transfer_request_bound(request, &outcome)?;
    use ken_host::CanonicalRequestV1 as Request;
    use ken_host::{CanonicalOutcomeV1 as Outcome, CanonicalReplyV1 as Reply};
    let nonblocking = match request {
        Request::NetAcceptNonblocking => Some(0),
        Request::NetReceiveNonblocking { .. } => Some(1),
        Request::NetSendNonblocking { .. } => Some(2),
        Request::NetDatagramSendToNonblocking { .. } => Some(3),
        Request::NetDatagramReceiveFromNonblocking { .. } => Some(4),
        Request::EventCounterAdd { .. } => Some(5),
        Request::EventCounterTake => Some(6),
        Request::MonotonicTimerTake => Some(7),
        Request::SignalClaimTake => Some(8),
        _ => None,
    };
    let completed_payload = if let (Some(index), Outcome::Success(reply)) = (nonblocking, &outcome)
    {
        let family = globals
            .constructor(fs.px12_nonblocking_ids[0])
            .ok_or(())?
            .0
            .id;
        let slots = reply_slots.ok_or(())?;
        let payload = type_value_slots(slots.get(1).ok_or(())?, family, globals)
            .and_then(|mut slots| (slots.len() == 1).then(|| slots.remove(0)))
            .ok_or(())?;
        let payload = if index == 8 {
            checked_type_value(
                &Term::indformer(fs.px12_signal_type_id, vec![]),
                globals,
                store,
            )
        } else {
            payload
        };
        if matches!(reply, Reply::WouldBlock) {
            let value = make_ctor(fs.px12_nonblocking_ids[1], vec![payload], store);
            return Ok(make_result(true, value, reply_slots, ids, store));
        }
        if !matches!(
            (index, reply),
            (
                0,
                Reply::ResourceAcquired {
                    resource_kind: ken_host::ResourceKindV1::SocketStream,
                    ..
                }
            ) | (1, Reply::ReadProgress(_))
                | (2, Reply::WriteProgress(_))
                | (3 | 5, Reply::Unit)
                | (4, Reply::DatagramReceipt(_))
                | (6 | 7, Reply::EventCount(_))
                | (8, Reply::SignalReceived(_))
        ) {
            return Err(());
        }
        Some(payload)
    } else {
        None
    };
    let value = match outcome {
        Outcome::Success(Reply::SignalReceived(signal)) if nonblocking == Some(8) => make_ctor(
            fs.px12_signal_ids[usize::from(signal.index())],
            vec![],
            store,
        ),
        Outcome::Success(Reply::EventCount(count)) if matches!(nonblocking, Some(6 | 7)) => {
            EvalVal::from(count as i128)
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit) => match request {
            // The host admitted this request, so the span is the request's.
            Request::BufferThaw { start, bytes } => {
                let length = u64::try_from(bytes.len()).map_err(|_| ())?;
                buffer_span_value(span_origin.ok_or(())?, *start, length, fs, store)?
            }
            _ => make_ctor(ids.unit_id, vec![], store),
        },
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Bytes(bytes)) => {
            EvalVal::Bytes(bytes)
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::FileMetadata(
            metadata,
        )) => {
            let kind = fs.file_kind(metadata.kind);
            let kind = make_ctor(kind, vec![], store);
            let (instant, index) = globals.constructor(fs.metadata_instant_id).ok_or(())?;
            let Term::Pi(int, instant) = &instant.constructors.get(index).ok_or(())?.type_ else {
                return Err(());
            };
            let int = checked_type_value(int, globals, store);
            let instant = checked_type_value(instant, globals, store);
            let optional = |element: &EvalVal, payload: Option<EvalVal>, store: &mut EvalStore| {
                match payload {
                    Some(payload) => make_ctor(fs.some_id, vec![element.clone(), payload], store),
                    None => make_ctor(fs.none_id, vec![element.clone()], store),
                }
            };
            // Canonical, so that a primitive that takes a small `Int` accepts it.
            let number = |value: u64| EvalVal::from(BigInt::from(value));
            let integer = |value: Option<u64>, store: &mut EvalStore| {
                optional(&int, value.map(number), store)
            };
            let time = |value: Option<i128>, store: &mut EvalStore| {
                let payload = value.map(|time| {
                    make_ctor(
                        fs.metadata_instant_id,
                        vec![EvalVal::from(BigInt::from(time))],
                        store,
                    )
                });
                optional(&instant, payload, store)
            };
            let fields = vec![
                number(metadata.size),
                kind,
                integer(metadata.mode, store),
                integer(metadata.links, store),
                number(metadata.device_major),
                number(metadata.device_minor),
                integer(metadata.inode, store),
                time(metadata.modified, store),
                time(metadata.changed, store),
                time(metadata.accessed, store),
                time(metadata.born, store),
                integer(metadata.owner, store),
                integer(metadata.group, store),
                integer(metadata.blocks, store),
                number(metadata.block_size),
                integer(metadata.special_major, store),
                integer(metadata.special_minor, store),
            ];
            make_ctor(fs.mk_file_metadata_id, fields, store)
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::DirectoryEntries(
            entries,
        )) => {
            let elem = globals
                .constructor(fs.mk_dir_entry_id)
                .and_then(|(decl, index)| decl.constructors.get(index))
                .map(|ctor| checked_type_value(checked_codomain(&ctor.type_), globals, store))
                .unwrap_or(EvalVal::Unknown);
            let list = entries.into_iter().rev().fold(
                make_ctor(fs.nil_id, vec![elem.clone()], store),
                |tail, entry| {
                    let kind = fs.file_kind(entry.kind);
                    let kind = make_ctor(kind, vec![], store);
                    let value = make_ctor(
                        fs.mk_dir_entry_id,
                        vec![EvalVal::Bytes(entry.name), kind],
                        store,
                    );
                    make_ctor(fs.cons_id, vec![elem.clone(), value, tail], store)
                },
            );
            make_ctor(fs.directory_entries_id, vec![list], store)
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::DirectoryEnd) => {
            make_ctor(fs.directory_end_id, vec![], store)
        }
        Outcome::Success(Reply::ResourceAcquired { .. })
            if matches!(request, Request::FsEnterDirectory { .. }) =>
        {
            let token = resource_token.ok_or(())?;
            let family = globals.constructor(fs.private_directory_grant_id).ok_or(())?.0.id;
            let mut fields = type_value_slots(
                reply_slots.and_then(|slots| slots.get(1)).ok_or(())?,
                family,
                globals,
            )
            .ok_or(())?;
            fields.extend([EvalVal::ResourceToken(token), EvalVal::DirectoryCap(token)]);
            make_ctor(fs.private_directory_grant_id, fields, store)
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ResourceAcquired {
            ..
        }) => EvalVal::ResourceToken(resource_token.ok_or(())?),
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::SocketAddress(
            address,
        )) => socket_address_value_v1(address, fs, store),
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Readiness(outcome)) => {
            match outcome {
                ken_host::ReadinessOutcomeV1::Expired => {
                    make_ctor(fs.px12_outcome_ids[1], vec![], store)
                }
                ken_host::ReadinessOutcomeV1::Ready(head, tail) => {
                    let event_type = globals
                        .constructor(fs.px12_event_ids[0])
                        .and_then(|(decl, index)| decl.constructors.get(index))
                        .map(|ctor| {
                            checked_type_value(checked_codomain(&ctor.type_), globals, store)
                        })
                        .ok_or(())?;
                    let head = readiness_event_value(head, fs, store);
                    let tail = tail.into_iter().rev().fold(
                        make_ctor(fs.nil_id, vec![event_type.clone()], store),
                        |tail, event| {
                            let event = readiness_event_value(event, fs, store);
                            make_ctor(fs.cons_id, vec![event_type.clone(), event, tail], store)
                        },
                    );
                    make_ctor(fs.px12_outcome_ids[0], vec![head, tail], store)
                }
            }
        }
        // PX11-INJECTED-RESOLVER: a checked `List SocketAddress`, built as
        // DirectoryEntries builds its list; the FS success arm wraps it in Ok.
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::SocketAddresses(
            addresses,
        )) => {
            let address_type = globals
                .constructor(fs.px11_address_ids[2])
                .and_then(|(decl, index)| decl.constructors.get(index))
                .map(|ctor| checked_type_value(checked_codomain(&ctor.type_), globals, store))
                .ok_or(())?;
            addresses.into_iter().rev().fold(
                make_ctor(fs.nil_id, vec![address_type.clone()], store),
                |tail, address| {
                    let value = socket_address_value_v1(address, fs, store);
                    make_ctor(fs.cons_id, vec![address_type.clone(), value, tail], store)
                },
            )
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::DatagramReceipt(
            receipt,
        )) => {
            // The sender's `Option` is indexed by the checked SocketAddress type.
            let address_type = globals
                .constructor(fs.px11_address_ids[2])
                .and_then(|(decl, index)| decl.constructors.get(index))
                .map(|ctor| checked_type_value(checked_codomain(&ctor.type_), globals, store))
                .ok_or(())?;
            let sender =
                |sender: Option<ken_host::SocketAddressV1>, store: &mut EvalStore| match sender {
                    Some(address) => {
                        let address = socket_address_value_v1(address, fs, store);
                        make_ctor(fs.some_id, vec![address_type.clone(), address], store)
                    }
                    None => make_ctor(fs.none_id, vec![address_type.clone()], store),
                };
            match receipt {
                ken_host::DatagramReceiptV1::Empty { sender: from } => {
                    let from = sender(from, store);
                    make_ctor(fs.px11_datagram_ids[2], vec![from], store)
                }
                ken_host::DatagramReceiptV1::Received {
                    span,
                    transferred,
                    truncated,
                    sender: from,
                } => {
                    // Shape correlation and `effective_request <= raw length`
                    // are enforced up front by `validate_transfer_request_bound`.
                    let origin = span_origin.ok_or(())?;
                    let span = buffer_span_value(origin, span.start(), span.length(), fs, store)?;
                    let count = transferred.get();
                    let effective = transferred.effective_request();
                    let predecessor = buffer_nat_value(count.checked_sub(1).ok_or(())?, fs, store)?;
                    let remaining =
                        buffer_nat_value(effective.checked_sub(count).ok_or(())?, fs, store)?;
                    let count = make_ctor(
                        fs.private_transfer_count_id,
                        vec![predecessor, remaining],
                        store,
                    );
                    let fit = make_ctor(
                        fs.px11_datagram_ids[if truncated { 1 } else { 0 }],
                        vec![],
                        store,
                    );
                    let from = sender(from, store);
                    make_ctor(fs.px11_datagram_ids[3], vec![span, count, fit, from], store)
                }
            }
        }
        // PX11-SOCKET-OPTION-FAMILIES: `stream_option`'s kernel readback.
        // The ambient path has its own unwrapped Bool arm; this FS arm's
        // value is wrapped in `Ok` below like every other FS success.
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Bool(value)) => {
            make_ctor(
                if value { ids.true_id } else { ids.false_id },
                vec![],
                store,
            )
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ChildExit(exit)) => {
            let (ctor, value) = match exit {
                ken_host::ChildExitV1::Exited(code) => (fs.px10_exit_ids[0], code),
                ken_host::ChildExitV1::Signaled(signal) => (fs.px10_exit_ids[1], signal),
            };
            make_ctor(ctor, vec![EvalVal::Int(i64::from(value))], store)
        }
        Outcome::Success(Reply::SystemNames(names)) => make_ctor(
            fs.system_answer_ids[0],
            [names.system, names.node, names.release, names.version, names.machine]
                .map(EvalVal::Bytes)
                .to_vec(),
            store,
        ),
        Outcome::Success(Reply::SystemProcessors(processors)) => make_ctor(
            fs.system_answer_ids[1],
            [processors.usable, processors.installed]
                .map(|count| EvalVal::from(BigInt::from(count)))
                .to_vec(),
            store,
        ),
        Outcome::Success(Reply::ProcessIdentity(identity)) => {
            let number = |number: u32| EvalVal::Int(i64::from(number));
            let (family, index) = globals.constructor(fs.system_answer_ids[2]).ok_or(())?;
            let Term::Pi(int, _) = &family.constructors.get(index).ok_or(())?.type_ else {
                return Err(());
            };
            let int = checked_type_value(int, globals, store);
            let groups = group_list_value(&identity.groups, &int, fs, store);
            let mut fields = [
                identity.real_user,
                identity.effective_user,
                identity.real_group,
                identity.effective_group,
            ]
            .map(number)
            .to_vec();
            fields.push(groups);
            make_ctor(fs.system_answer_ids[2], fields, store)
        }
        Outcome::Success(Reply::UserAccount(account)) => {
            let constructor = fs.system_answer_ids[3];
            let account = account.map(|account| {
                let numbers = [account.user, account.group];
                (account.name, numbers.map(|number| EvalVal::Int(i64::from(number))).to_vec())
            });
            optional_account_value(account, constructor, fs, globals, store)?
        }
        Outcome::Success(Reply::GroupAccount(account)) => {
            let constructor = fs.system_answer_ids[4];
            let account = account
                .map(|account| (account.name, vec![EvalVal::Int(i64::from(account.group))]));
            optional_account_value(account, constructor, fs, globals, store)?
        }
        Outcome::Success(Reply::Niceness(niceness)) => EvalVal::Int(niceness.get()),
        Outcome::Success(Reply::UserGroups(groups)) => {
            // `ProcessIdentity` has the same list; its first field is an `Int`
            // and its last one a `List Int`.
            let (family, index) = globals.constructor(fs.system_answer_ids[2]).ok_or(())?;
            let mut rest = &family.constructors.get(index).ok_or(())?.type_;
            let mut fields = Vec::new();
            while let Term::Pi(field, codomain) = rest {
                fields.push(&**field);
                rest = codomain;
            }
            let [int, .., list] = fields[..] else {
                return Err(());
            };
            let int = checked_type_value(int, globals, store);
            let list = checked_type_value(list, globals, store);
            match groups {
                Some(groups) => {
                    let groups = group_list_value(&groups, &int, fs, store);
                    make_ctor(fs.some_id, vec![list, groups], store)
                }
                None => make_ctor(fs.none_id, vec![list], store),
            }
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ResourceSettlement(
            _,
        )) => make_ctor(ids.unit_id, vec![], store),
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ReadProgress(
            progress,
        )) => match progress {
            ken_host::ReadProgressV1::ReadEof => make_ctor(fs.read_eof_id, vec![], store),
            ken_host::ReadProgressV1::ReadSome { span, transferred } => {
                // BUDGET-EFF: raw request length is an outer consistency
                // ceiling/audit input only, never the progress budget — the
                // budget is `effective_request`, carried inside `transferred`
                // per the Architect ruling (dec_1m6xdwjp2ttyn). The
                // request/reply shape correlation and the
                // `effective_request <= raw length` bound are now enforced
                // once, up front, by `validate_transfer_request_bound`
                // (BUDGET-EXHAUST, dec_7kcbc14ybndbq) — not re-derived here.
                // PX8-SPAN-PROV: bind the minted span to the buffer acquisition
                // used by this `readAt` (the request seat). `ReadSome` only
                // arises from `FsReadAt`, so `span_origin` is always present.
                let origin = span_origin.ok_or(())?;
                let span = buffer_span_value(origin, span.start(), span.length(), fs, store)?;
                let count = transferred.get();
                let effective = transferred.effective_request();
                let predecessor = buffer_nat_value(count.checked_sub(1).ok_or(())?, fs, store)?;
                let remaining =
                    buffer_nat_value(effective.checked_sub(count).ok_or(())?, fs, store)?;
                let count = make_ctor(
                    fs.private_transfer_count_id,
                    vec![predecessor, remaining],
                    store,
                );
                make_ctor(fs.read_some_id, vec![span, count], store)
            }
        },
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::WriteProgress(
            ken_host::WriteProgressV1::Wrote(transferred),
        )) => {
            // Shape correlation + `effective_request <= raw length` are
            // enforced up front by `validate_transfer_request_bound`
            // (BUDGET-EXHAUST, dec_7kcbc14ybndbq).
            //
            // PX8-WROTE-ABS D3/D4: the regular-file interpreter fixture cannot
            // force a short write. `effect_v1.rs:1784-1786` caps the request
            // to buffer capacity; `:1798-1800` requires that whole range to be
            // installed; the concrete `InterpreterHostBackend` inherits the
            // direct POSIX write at `:1356-1364`; and `TransferCountV1::new`
            // remains private to `ken-host` at `:2188`. This is only a fixture
            // reachability limit: the public `HostEffectBackendV1` boundary
            // admits a short backend result, and the real dispatcher validates
            // it and mints the count. The component-boundary test below drives
            // that admitted path through this reifier. It makes
            // `effective := count` observably wrong for a short write, while
            // the capped-full test rejects the historical
            // `effective := raw request` shortcut.
            let count = transferred.get();
            let effective = transferred.effective_request();
            let predecessor = buffer_nat_value(count.checked_sub(1).ok_or(())?, fs, store)?;
            let remaining = buffer_nat_value(effective.checked_sub(count).ok_or(())?, fs, store)?;
            let count = make_ctor(
                fs.private_transfer_count_id,
                vec![predecessor, remaining],
                store,
            );
            make_ctor(fs.wrote_id, vec![count], store)
        }
        ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::File(error)) => {
            let cause = match error.cause {
                ken_host::FileErrorCauseV1::Io(error) => io_error_identity_value(error, ids, store),
                ken_host::FileErrorCauseV1::Capability(_) => {
                    make_ctor(ids.capabilitydenied_id, vec![], store)
                }
            };
            let file_error = file_error_value(
                operation_id,
                &error.relative_path,
                cause,
                fs,
                globals,
                store,
            );
            return Ok(make_result(false, file_error, reply_slots, ids, store));
        }
        // The facts of spec 38 §1.17 name no resource, and a stream that cannot
        // be held gives none, so their error is the plain `IOError`.
        Outcome::Error(ken_host::SemanticErrorV1::Io(error))
            if matches!(
                request,
                Request::SystemNames
                    | Request::SystemProcessors
                    | Request::SystemIdentity
                    | Request::SystemUser { .. }
                    | Request::SystemGroup { .. }
                    | Request::SystemUserGroups { .. }
                    | Request::SystemNiceness
                    | Request::FsOpenStandardStream { .. }
            ) =>
        {
            let error = io_error_identity_value(error, ids, store);
            return Ok(make_result(false, error, reply_slots, ids, store));
        }
        ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Io(error)) => {
            let io = io_error_identity_value(error, ids, store);
            let error = make_ctor(fs.resource_host_io_id, vec![io], store);
            return Ok(make_result(false, error, reply_slots, ids, store));
        }
        ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Resource(error)) => {
            let error = resource_error_value_v1(error, fs, ids, store);
            return Ok(make_result(false, error, reply_slots, ids, store));
        }
        _ => return Err(()),
    };
    let value = if let Some(payload) = completed_payload {
        make_ctor(fs.px12_nonblocking_ids[0], vec![payload, value], store)
    } else {
        value
    };
    Ok(make_result(true, value, reply_slots, ids, store))
}

fn ambient_dispatch<H: HostHandler>(
    operation: ken_host::HostOpV1,
    request: ken_host::CanonicalRequestV1,
    handler: &mut H,
    resources: &mut ken_host::ResourceTableV1,
    ids: &ConsoleIds,
    clock_ids: Option<&ClockIds>,
    reply_slots: Option<&[EvalVal]>,
    store: &mut EvalStore,
    recorder: Option<&mut EffectTraceRecorder>,
) -> Result<EvalVal, ()> {
    let mut backend = InterpreterHostBackend { handler };
    let reply = ken_host::dispatch_host_op_v1(
        &mut backend,
        &ken_host::CapabilityTableV1::default(),
        &ken_host::RevocationDomain::default(),
        resources,
        operation,
        None,
        ken_host::ResourceInputsV1::None,
        &request,
    )
    .map_err(|_| ())?;
    if let Some(recorder) = recorder {
        recorder.record(operation, request, &reply);
    }
    match reply.outcome {
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ReadChunk(bytes)) => {
            let chunk = make_ctor(ids.chunk_id, vec![EvalVal::Bytes(bytes)], store);
            Ok(make_result(true, chunk, reply_slots, ids, store))
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ReadEof) => {
            let eof = make_ctor(ids.eof_id, vec![], store);
            Ok(make_result(true, eof, reply_slots, ids, store))
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit) => {
            let unit = make_ctor(ids.unit_id, vec![], store);
            if operation == ken_host::HostOpV1::ClockSleepUntil {
                Ok(unit)
            } else {
                Ok(make_result(true, unit, reply_slots, ids, store))
            }
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Bool(value)) => {
            Ok(make_ctor(
                if value { ids.true_id } else { ids.false_id },
                vec![],
                store,
            ))
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Instant(bytes)) => {
            let clock = clock_ids.ok_or(())?;
            Ok(make_ctor(
                clock.mkinstant_id,
                vec![bigint_to_int_val(BigInt::from_signed_bytes_be(&bytes))],
                store,
            ))
        }
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Bytes(bytes)) => Ok(
            make_result(true, EvalVal::Bytes(bytes), reply_slots, ids, store),
        ),
        ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::MonotonicInstant(
            bytes,
        )) => {
            let clock = clock_ids.ok_or(())?;
            Ok(make_ctor(
                clock.mk_monotonic_instant_id,
                vec![bigint_to_int_val(BigInt::from_signed_bytes_be(&bytes))],
                store,
            ))
        }
        ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Io(error)) => {
            let error = io_error_identity_value(error, ids, store);
            Ok(make_result(false, error, reply_slots, ids, store))
        }
        _ => Err(()),
    }
}

/// Host-effect driver (`42 §6.2`, `§6.3`): runs an `ITree` value to
/// completion, dispatching `Vis` nodes to Console, Clock, and, when `fs_ids`
/// is supplied, FS — one driver with exhaustive arms, not parallel dispatchers
/// (all share `ids`'s
/// `ret_id`/`vis_id`/`params_len`, the same `ITree`).
///
/// Dispatches exhaustively — no catch-all (`42 §6.5`): any op-tag that
/// matches none of the supplied Console, Clock, or FS algebras is
/// `Err(UnknownEffect)`, never silently skipped.
///
/// `ids.params_len` must equal the number of type-level params on `ITree`
/// (3 for the lifted `ITree (E:Type)(Resp:E->Type)(R:Type)`; 0 for the
/// simplified 0-param test ITree).
pub fn run_io<H: HostHandler>(
    tree: EvalVal,
    handler: &mut H,
    ids: &ConsoleIds,
    fs_ids: Option<&FSIds>,
    clock_ids: Option<&ClockIds>,
    coproduct_ids: Option<&CoproductIds>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
) -> Result<EvalVal, RunIoError> {
    run_io_with_effect_recorder(
        tree,
        handler,
        ids,
        fs_ids,
        clock_ids,
        coproduct_ids,
        globals,
        store,
        None,
    )
}

#[derive(Default)]
struct EffectTraceRecorder {
    events: Vec<ken_host::EffectEvent>,
}

impl EffectTraceRecorder {
    fn record(
        &mut self,
        operation: ken_host::HostOpV1,
        request: ken_host::CanonicalRequestV1,
        reply: &ken_host::HostDispatchReplyV1,
    ) {
        ken_host::append_dispatch_events(&mut self.events, operation, request, reply);
    }
}

/// Run the interpreter host driver and return its canonical effect
/// observation.
///
/// Every trace event is appended after the canonical dispatcher has produced
/// its real reply and before that reply is reified into Ken. Console bytes are
/// derived only from successful dispatched writes. The descriptor-only
/// `HostHandler` surface intentionally exposes no filesystem snapshot, so
/// `filesystem_delta` is empty here; the differential harness supplies that
/// field from its independent root snapshot.
pub fn run_io_effect_observation<H: HostHandler>(
    tree: EvalVal,
    handler: &mut H,
    ids: &ConsoleIds,
    fs_ids: Option<&FSIds>,
    clock_ids: Option<&ClockIds>,
    coproduct_ids: Option<&CoproductIds>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
    success_id: GlobalId,
    failure_id: GlobalId,
) -> ken_host::EffectObservation {
    let mut recorder = EffectTraceRecorder::default();
    let result = run_io_with_effect_recorder(
        tree,
        handler,
        ids,
        fs_ids,
        clock_ids,
        coproduct_ids,
        globals,
        store,
        Some(&mut recorder),
    );
    effect_observation(result, recorder.events, success_id, failure_id)
}

fn effect_observation(
    result: Result<EvalVal, RunIoError>,
    effect_trace: Vec<ken_host::EffectEvent>,
    success_id: GlobalId,
    failure_id: GlobalId,
) -> ken_host::EffectObservation {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    for event in &effect_trace {
        if !matches!(
            event.outcome,
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit)
        ) {
            continue;
        }
        let ken_host::CanonicalRequestV1::ConsoleWrite { stream, bytes } = &event.request else {
            continue;
        };
        match stream {
            ken_host::ConsoleStreamV1::Stdout => stdout.extend_from_slice(bytes),
            ken_host::ConsoleStreamV1::Stderr => stderr.extend_from_slice(bytes),
            ken_host::ConsoleStreamV1::Stdin => {}
        }
    }
    let (terminal_error, terminal_exit, exit_status) = match result {
        Ok(value) => {
            let (exit_code, terminal_exit) = match value {
                EvalVal::Ctor { id, .. } if id == success_id => (
                    ken_runtime::ProcessExitCode::Success,
                    ken_host::TerminalExitClass::NormalReturn,
                ),
                EvalVal::Ctor { id, args, .. } if id == failure_id => (
                    match args.first() {
                        Some(EvalVal::Int(code)) => ken_runtime::ProcessExitCode::Failure(*code),
                        _ => ken_runtime::ProcessExitCode::MalformedFailure,
                    },
                    if matches!(args.first(), Some(EvalVal::Int(_))) {
                        ken_host::TerminalExitClass::ReturnedError
                    } else {
                        ken_host::TerminalExitClass::ControlledTrap
                    },
                ),
                _ => (
                    ken_runtime::ProcessExitCode::Malformed,
                    ken_host::TerminalExitClass::ControlledTrap,
                ),
            };
            let mapped = ken_runtime::process_exit_status(exit_code);
            (
                mapped
                    .trap_report
                    .map(|_| ken_host::TerminalErrorV1::MalformedHostAbiField),
                terminal_exit,
                mapped.status,
            )
        }
        Err(RunIoError::UnknownTree) => (
            Some(ken_host::TerminalErrorV1::UnknownTree),
            ken_host::TerminalExitClass::ControlledTrap,
            1,
        ),
        Err(RunIoError::UnknownEffect(_)) => (
            Some(ken_host::TerminalErrorV1::DriverFailure),
            ken_host::TerminalExitClass::ControlledTrap,
            1,
        ),
        Err(RunIoError::NotAnIOTree(_)) => (
            Some(ken_host::TerminalErrorV1::MalformedTree),
            ken_host::TerminalExitClass::ControlledTrap,
            1,
        ),
    };
    ken_host::EffectObservation {
        stdout,
        stderr,
        filesystem_delta: Vec::new(),
        terminal_error,
        effect_trace,
        terminal_exit,
        exit_status,
    }
}

fn run_io_with_effect_recorder<H: HostHandler>(
    mut tree: EvalVal,
    handler: &mut H,
    ids: &ConsoleIds,
    fs_ids: Option<&FSIds>,
    clock_ids: Option<&ClockIds>,
    coproduct_ids: Option<&CoproductIds>,
    globals: &GlobalEnv,
    store: &mut EvalStore,
    mut recorder: Option<&mut EffectTraceRecorder>,
) -> Result<EvalVal, RunIoError> {
    let m = ids.params_len;
    // Resource liveness and its acquiring-authority lineage are both scoped to
    // this invocation and must share one revocation domain across every effect.
    let mut resources = ken_host::ResourceTableV1::default();
    let mut revocation = ken_host::RevocationDomain::default();
    let result = (|| {
        loop {
            let next = match tree {
                EvalVal::Unknown => return Err(RunIoError::UnknownTree),
                EvalVal::Ctor { id, ref args, .. } => {
                    if id == ids.ret_id {
                        // Ret r → done
                        return Ok(args.get(m).cloned().unwrap_or(EvalVal::Unknown));
                    } else if id == ids.vis_id {
                        // Guard args access — a malformed Vis returns Err rather than panic.
                        let op = match args.get(m).cloned() {
                            Some(v) => v,
                            None => return Err(RunIoError::NotAnIOTree(tree)),
                        };
                        let k = match args.get(m + 1).cloned() {
                            Some(v) => v,
                            None => {
                                return Err(RunIoError::NotAnIOTree(make_ctor(
                                    id,
                                    vec![op],
                                    store,
                                )));
                            }
                        };
                        let reply_slots = result_reply_slots(args.get(1), &op, ids, globals, store);
                        // D3 coproduct peel: strip InL/InR down to the innermost
                        // base tag BEFORE dispatch — effect-blind, a no-op when
                        // `coproduct_ids` is absent or the op carries no wrapper.
                        let op = peel_coproduct(op, coproduct_ids);
                        // Dispatch on every constructor in the sealed host floor.
                        // Unknown tags fail loudly below.
                        let resp = match &op {
                            EvalVal::Ctor {
                                id: op_id,
                                args: op_args,
                                ..
                            } if *op_id == ids.read_id => {
                                let Some(stream) =
                                    op_args.first().and_then(|v| decode_stream(v, ids))
                                else {
                                    return Err(RunIoError::UnknownEffect(op));
                                };
                                let Some(limit) = op_args.get(1).and_then(read_limit) else {
                                    return Err(RunIoError::UnknownEffect(op));
                                };
                                if let Some(limit) = limit {
                                    ambient_dispatch(
                                        ken_host::HostOpV1::ConsoleRead,
                                        ken_host::CanonicalRequestV1::ConsoleRead {
                                            stream: to_console_stream_v1(stream),
                                            limit,
                                        },
                                        handler,
                                        &mut resources,
                                        ids,
                                        clock_ids,
                                        reply_slots.as_deref(),
                                        store,
                                        recorder.as_deref_mut(),
                                    )
                                    .map_err(|()| RunIoError::UnknownEffect(op.clone()))?
                                } else {
                                    let error = io_error_identity_value(
                                        ken_host::IoErrorIdentityV1::InvalidInput,
                                        ids,
                                        store,
                                    );
                                    make_result(false, error, reply_slots.as_deref(), ids, store)
                                }
                            }
                            EvalVal::Ctor {
                                id: op_id,
                                args: op_args,
                                ..
                            } if *op_id == ids.write_id => {
                                let Some(stream) =
                                    op_args.first().and_then(|v| decode_stream(v, ids))
                                else {
                                    return Err(RunIoError::UnknownEffect(op));
                                };
                                let Some(EvalVal::Bytes(bytes)) = op_args.get(1) else {
                                    return Err(RunIoError::UnknownEffect(op));
                                };
                                ambient_dispatch(
                                    ken_host::HostOpV1::ConsoleWrite,
                                    ken_host::CanonicalRequestV1::ConsoleWrite {
                                        stream: to_console_stream_v1(stream),
                                        bytes: bytes.clone(),
                                    },
                                    handler,
                                    &mut resources,
                                    ids,
                                    clock_ids,
                                    reply_slots.as_deref(),
                                    store,
                                    recorder.as_deref_mut(),
                                )
                                .map_err(|()| RunIoError::UnknownEffect(op.clone()))?
                            }
                            EvalVal::Ctor {
                                id: op_id,
                                args: op_args,
                                ..
                            } if *op_id == ids.flush_id => {
                                let Some(stream) =
                                    op_args.first().and_then(|v| decode_stream(v, ids))
                                else {
                                    return Err(RunIoError::UnknownEffect(op));
                                };
                                ambient_dispatch(
                                    ken_host::HostOpV1::ConsoleFlush,
                                    ken_host::CanonicalRequestV1::ConsoleFlush {
                                        stream: to_console_stream_v1(stream),
                                    },
                                    handler,
                                    &mut resources,
                                    ids,
                                    clock_ids,
                                    reply_slots.as_deref(),
                                    store,
                                    recorder.as_deref_mut(),
                                )
                                .map_err(|()| RunIoError::UnknownEffect(op.clone()))?
                            }
                            EvalVal::Ctor {
                                id: op_id,
                                args: op_args,
                                ..
                            } if *op_id == ids.is_terminal_id => {
                                let Some(stream) =
                                    op_args.first().and_then(|v| decode_stream(v, ids))
                                else {
                                    return Err(RunIoError::UnknownEffect(op));
                                };
                                ambient_dispatch(
                                    ken_host::HostOpV1::ConsoleIsTerminal,
                                    ken_host::CanonicalRequestV1::ConsoleIsTerminal {
                                        stream: to_console_stream_v1(stream),
                                    },
                                    handler,
                                    &mut resources,
                                    ids,
                                    clock_ids,
                                    reply_slots.as_deref(),
                                    store,
                                    recorder.as_deref_mut(),
                                )
                                .map_err(|()| RunIoError::UnknownEffect(op.clone()))?
                            }
                            EvalVal::Ctor {
                                id: op_id,
                                args: op_args,
                                ..
                            } => {
                                if clock_ids.is_some_and(|clock| {
                                    *op_id == clock.random_bytes_id
                                        && matches!(op_args.as_slice(), [count]
                                            if eval_to_bigint(count).is_some_and(|n| u64::try_from(n).is_err()))
                                }) {
                                    // An exact Int outside the count carrier is
                                    // rejected before dispatch in both lanes.
                                    let error = io_error_identity_value(
                                        ken_host::IoErrorIdentityV1::InvalidInput, ids, store,
                                    );
                                    make_result(false, error, reply_slots.as_deref(), ids, store)
                                } else if let Some((clock, (operation, request))) =
                                    clock_ids.and_then(|clock| {
                                        decode_clock_request(*op_id, op_args, clock)
                                            .map(|decoded| (clock, decoded))
                                    })
                                {
                                    ambient_dispatch(
                                        operation,
                                        request,
                                        handler,
                                        &mut resources,
                                        ids,
                                        Some(clock),
                                        reply_slots.as_deref(),
                                        store,
                                        recorder.as_deref_mut(),
                                    )
                                    .map_err(|()| RunIoError::UnknownEffect(op.clone()))?
                                } else {
                                    match fs_ids.and_then(|fs| {
                                        fs_dispatch(
                                            *op_id,
                                            op_args,
                                            handler,
                                            &mut resources,
                                            &mut revocation,
                                            fs,
                                            ids,
                                            globals,
                                            reply_slots.as_deref(),
                                            store,
                                            recorder.as_deref_mut(),
                                        )
                                    }) {
                                        Some(Ok(response)) => response,
                                        Some(Err(())) | None => {
                                            return Err(RunIoError::UnknownEffect(op));
                                        }
                                    }
                                }
                            }
                            _ => return Err(RunIoError::UnknownEffect(op)),
                        };
                        apply(k, resp, globals, store)
                    } else {
                        // Unrecognised ITree constructor
                        return Err(RunIoError::NotAnIOTree(tree));
                    }
                }
                other => return Err(RunIoError::NotAnIOTree(other)),
            };
            tree = next;
        }
    })();
    let mut backend = InterpreterHostBackend { handler };
    let settlements = resources.finalize_all_with_mode(&mut backend, result.is_err());
    if let Some(recorder) = recorder.as_deref_mut() {
        for settlement in &settlements {
            ken_host::append_settlement_event(&mut recorder.events, settlement);
        }
    }
    result
}

/// Instrumented variant of `drive_h` — emits a trace event at each `Vis` firing
/// (`73 §2`, TC2). Pure steps (`Ret`, β, ι) emit nothing.
///
/// `on_event` is called with `(space_id, effect_val, response_val, sequence_pos)`
/// **after** the handler responds (response is available) and **before** the
/// continuation resumes (sequential ordering preserved). The caller interprets
/// `effect_val` and `response_val` — no Ken-side decode.
///
/// **Instrumentation ONLY at the `Vis` site (TC2):** one callback per `Vis`
/// firing; no calls on `Ret` or pure reduction steps. Bounded overhead is
/// structural — the callback is at exactly the same location as `drive_h`'s
/// Vis branch.
///
/// **One-way (TC5):** `on_event` is a write-only side-channel (`FnMut`).
/// Its return type is `()` — there is no path from `on_event`'s output to the
/// ITree result or to Ken's epistemic status. Emitted events are witnesses, not
/// claims; a `delegated` T stays `delegated` regardless of what `on_event`
/// records.
pub fn drive_h_instrumented<H, S>(
    mut tree: EvalVal,
    handler: &mut H,
    ids: &ITreeIds,
    globals: &GlobalEnv,
    store: &mut EvalStore,
    space_id: &str,
    seq: &mut u64,
    on_event: &mut S,
) -> EvalVal
where
    H: FnMut(EvalVal) -> EvalVal,
    S: FnMut(String, EvalVal, EvalVal, u64), // (space_id, effect_val, resp_val, seq_pos)
{
    let m = ids.params_len;
    loop {
        let next = match tree {
            EvalVal::Unknown => return EvalVal::Unknown,
            EvalVal::Ctor { id, ref args, .. } => {
                if id == ids.ret_id {
                    return args.get(m).cloned().unwrap_or(EvalVal::Unknown);
                } else if id == ids.vis_id {
                    let e = args[m].clone();
                    let k = args[m + 1].clone();
                    let resp = handler(e.clone());
                    // INSTRUMENTATION POINT: one event per Vis firing (TC2).
                    // Emitted after handler responds (response is available).
                    let pos = *seq;
                    *seq += 1;
                    on_event(space_id.to_string(), e, resp.clone(), pos);
                    apply(k, resp, globals, store)
                } else {
                    return EvalVal::Neutral;
                }
            }
            _ => return EvalVal::Neutral,
        };
        tree = next;
    }
}

// ── utility helpers ───────────────────────────────────────────────────────────

/// Total arity of a constructor (params + ctor-specific args).
fn ctor_arity(id: GlobalId, globals: &GlobalEnv) -> usize {
    globals
        .constructor(id)
        .map(|(ind, k)| ind.params.len() + ind.constructors[k].args.len())
        .unwrap_or(0)
}

/// Arity of a known primitive operation.
fn prim_arity(symbol: &str) -> usize {
    match symbol {
        "add_int" | "sub_int" | "mul_int" | "div_int" | "mod_int" | "eq_int" | "leq_int" => 2,
        "add_float" | "sub_float" | "mul_float" | "div_float" | "eq_float" => 2,
        "add_float32" | "eq_float32" => 2,
        s if s.starts_with("add_int") || s.starts_with("sub_int") || s.starts_with("mul_int") => 2,
        s if s.starts_with("add_uint")
            || s.starts_with("sub_uint")
            || s.starts_with("mul_uint") =>
        {
            2
        }
        s if s.starts_with("wrapping_") => 2,
        // ── Bytes ops (`38 §1.2`, `38 §1.4`) ─────────────────────────────
        "bytes_length" | "bytes_encode" | "bytes_decode" => 1,
        // ── binary64 text conversions (`18a §5.7.1`) ─────────────────────
        "string_to_float" | "float_to_string" => 1,
        "bytes_at" | "bytes_concat" => 2,
        "bytes_slice" => 3,
        // ── L3a String surface ops (`37 §2`) ──────────────────────────────
        "byte_length"
        | "char_length"
        | "string_to_list_char"
        | "list_char_to_string"
        | "bytes_to_list"
        | "list_to_bytes" => 1,
        _ => 1,
    }
}

// ── capacity conformance tests ────────────────────────────────────────────────

#[cfg(all(test, target_os = "linux"))]
mod px8r_create_or_keep_race_tests {
    use super::*;

    #[test]
    fn posix_whole_file_create_or_keep_preserves_an_already_appeared_leaf() {
        let root = std::env::temp_dir().join(format!(
            "ken-px8r-interp-create-or-keep-race-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut host = PosixHost::new_at(&root);
        let parent = host.root().unwrap();

        // A competitor installed the leaf after the path was resolved and
        // before the create.
        std::fs::write(root.join("appeared.bin"), b"competitor").unwrap();
        host.fs_create_file_at(
            &parent,
            b"appeared.bin",
            HostCreatePolicy::CreateOrKeep,
            b"ours",
        )
        .unwrap();

        assert_eq!(
            std::fs::read(root.join("appeared.bin")).unwrap(),
            b"competitor"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod px0_target_classification_tests {
    use super::*;

    fn console_ids(unsupported_id: GlobalId) -> ConsoleIds {
        let unused = GlobalId(0);
        ConsoleIds {
            itree_id: unused,
            ret_id: unused,
            vis_id: unused,
            read_id: unused,
            write_id: unused,
            flush_id: unused,
            is_terminal_id: unused,
            stdin_id: unused,
            stdout_id: unused,
            stderr_id: unused,
            chunk_id: unused,
            eof_id: unused,
            true_id: unused,
            false_id: unused,
            ok_id: unused,
            err_id: unused,
            notfound_id: unused,
            permissiondenied_id: unused,
            capabilitydenied_id: unused,
            brokenpipe_id: unused,
            interrupted_id: unused,
            alreadyexists_id: unused,
            invalidinput_id: unused,
            isdirectory_id: unused,
            notdirectory_id: unused,
            notempty_id: unused,
            unsupported_id,
            revoked_id: unused,
            other_id: GlobalId(1),
            unit_id: unused,
            params_len: 3,
        }
    }

    #[test]
    fn px1_named_unavailable_lane_maps_to_ken_unsupported() {
        let unsupported_id = GlobalId(91);
        let ids = console_ids(unsupported_id);
        let mut store = EvalStore::without_checked_nat();
        let value = io_error_value(&host_abi_unsupported(), &ids, &mut store);
        assert!(matches!(
            value,
            EvalVal::Ctor { id, args, .. } if id == unsupported_id && args.is_empty()
        ));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn px1_non_linux_fs_driver_fails_before_host_io() {
        fn assert_unsupported<T: std::fmt::Debug>(result: io::Result<T>) {
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Unsupported);
        }

        let mut host = PosixHost::new();
        let handle = 0;
        assert_unsupported(host.mint_scoped_fs_cap(
            capabilities::AUTH_FULL_ACCESS,
            b".",
            capabilities::RightSet::ALL,
            capabilities::SymlinkPolicy::NoFollow,
        ));
        match host.fs_resolve(
            &capabilities::FsHandle::Virtual(0),
            &FsTarget::split(&capabilities::FsNames::FromRoot, b".").unwrap(),
            FsOpKind::Read,
            ken_host::LastLinkV1::Open,
            capabilities::SymlinkPolicy::NoFollow,
        ) {
            Err(ResolveError::Io(error)) => {
                assert_eq!(error.kind(), io::ErrorKind::Unsupported)
            }
            other => panic!("expected named non-Linux unavailable lane, got {other:?}"),
        }
        assert_unsupported(host.fs_read_at(&handle));
        assert_unsupported(host.fs_write_at(&handle, HostCreatePolicy::CreateOrTruncate, b"bytes"));
        assert_unsupported(host.fs_create_file_at(
            &handle,
            b"file",
            HostCreatePolicy::CreateNew,
            b"bytes",
        ));
        assert_unsupported(host.fs_append_at(&handle, b"bytes"));
        assert_unsupported(host.fs_create_append_at(&handle, b"file", b"bytes"));
        assert_unsupported(host.fs_metadata_at(&handle));
        assert_unsupported(host.fs_create_directory_at(&handle, b"dir", false));
        assert_unsupported(host.fs_remove_file_at(&handle, b"file"));
        assert_unsupported(host.fs_remove_directory_at(&handle, b"dir", false));
        assert_unsupported(host.fs_rename_at(&handle, b"from", &handle, b"to"));
    }
}

#[cfg(test)]
mod px5b_effect_observation_tests {
    use super::*;

    // These synthetic-identity reifier fixtures have no checked constructor
    // declarations. Preserve their previous fail-closed filler behavior.
    fn reify_host_reply_v1(
        outcome: ken_host::CanonicalOutcomeV1,
        resource_token: Option<ken_host::ResourceTokenV1>,
        span_origin: Option<ken_host::ResourceTokenV1>,
        request: &ken_host::CanonicalRequestV1,
        operation_id: GlobalId,
        fs: &FSIds,
        ids: &ConsoleIds,
        store: &mut EvalStore,
    ) -> Result<EvalVal, ()> {
        super::reify_host_reply_v1(
            outcome,
            resource_token,
            span_origin,
            request,
            operation_id,
            fs,
            ids,
            &GlobalEnv::new(),
            None,
            store,
        )
    }

    #[derive(Default)]
    struct PositionedWriteCountBackend<const WRITTEN: usize> {
        write_calls: usize,
    }

    type ShortWriteBackend = PositionedWriteCountBackend<2>;
    type ZeroWriteBackend = PositionedWriteCountBackend<0>;

    impl<const WRITTEN: usize> ken_host::HostEffectBackendV1 for PositionedWriteCountBackend<WRITTEN> {
        fn console_write(
            &mut self,
            _stream: ken_host::ConsoleStreamV1,
            _bytes: &[u8],
        ) -> Result<(), ken_host::IoErrorIdentityV1> {
            Err(ken_host::IoErrorIdentityV1::Unsupported)
        }

        fn console_flush(
            &mut self,
            _stream: ken_host::ConsoleStreamV1,
        ) -> Result<(), ken_host::IoErrorIdentityV1> {
            Err(ken_host::IoErrorIdentityV1::Unsupported)
        }

        fn console_is_terminal(&mut self, _stream: ken_host::ConsoleStreamV1) -> bool {
            false
        }

        fn fs_read_file(
            &mut self,
            _grant: &ken_host::CapabilityGrantV1,
            _path: &[u8],
        ) -> Result<Vec<u8>, ken_host::FileErrorCauseV1> {
            Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::Unsupported,
            ))
        }

        fn fs_write_file(
            &mut self,
            _grant: &ken_host::CapabilityGrantV1,
            _path: &[u8],
            _create_policy: ken_host::CreatePolicyV1,
            _bytes: &[u8],
        ) -> Result<(), ken_host::FileErrorCauseV1> {
            Err(ken_host::FileErrorCauseV1::Io(
                ken_host::IoErrorIdentityV1::Unsupported,
            ))
        }

        fn fs_resource_write_at(
            &mut self,
            _handle: &ken_host::ResourceHandleV1,
            _offset: u64,
            bytes: &[u8],
        ) -> Result<usize, ken_host::IoErrorIdentityV1> {
            self.write_calls += 1;
            assert_eq!(bytes.len(), 4, "dispatcher must apply buffer capacity");
            Ok(WRITTEN)
        }

        fn resource_map_anonymous(
            &mut self,
            length: u64,
            protection: ken_host::MappingProtectionV1,
        ) -> Result<ken_host::MappingRegionV1, ken_host::SemanticErrorV1> {
            ken_host::MappingRegionV1::try_new_anonymous(length, protection)
                .map_err(ken_host::SemanticErrorV1::Resource)
        }
    }

    #[derive(Default)]
    struct RevokedReadBackend {
        read_calls: usize,
    }

    impl ken_host::HostEffectBackendV1 for RevokedReadBackend {
        fn console_write(
            &mut self,
            _stream: ken_host::ConsoleStreamV1,
            _bytes: &[u8],
        ) -> Result<(), ken_host::IoErrorIdentityV1> {
            unreachable!("revoked read fixture does not call console output")
        }

        fn console_flush(
            &mut self,
            _stream: ken_host::ConsoleStreamV1,
        ) -> Result<(), ken_host::IoErrorIdentityV1> {
            unreachable!("revoked read fixture does not call console flush")
        }

        fn console_is_terminal(&mut self, _stream: ken_host::ConsoleStreamV1) -> bool {
            unreachable!("revoked read fixture does not inspect a console")
        }

        fn fs_read_file(
            &mut self,
            _grant: &ken_host::CapabilityGrantV1,
            _path: &[u8],
        ) -> Result<Vec<u8>, ken_host::FileErrorCauseV1> {
            self.read_calls += 1;
            Ok(b"must-not-run".to_vec())
        }

        fn fs_write_file(
            &mut self,
            _grant: &ken_host::CapabilityGrantV1,
            _path: &[u8],
            _create_policy: ken_host::CreatePolicyV1,
            _bytes: &[u8],
        ) -> Result<(), ken_host::FileErrorCauseV1> {
            unreachable!("revoked read fixture does not call whole-file write")
        }
    }

    trait PositionedFailureIdentity {
        const ERROR: ken_host::IoErrorIdentityV1;
    }

    struct UnsupportedPositionedFailure;

    impl PositionedFailureIdentity for UnsupportedPositionedFailure {
        const ERROR: ken_host::IoErrorIdentityV1 = ken_host::IoErrorIdentityV1::Unsupported;
    }

    struct BrokenPipePositionedFailure;

    impl PositionedFailureIdentity for BrokenPipePositionedFailure {
        const ERROR: ken_host::IoErrorIdentityV1 = ken_host::IoErrorIdentityV1::BrokenPipe;
    }

    struct PositionedFailureBackend<E> {
        write_calls: usize,
        _error: std::marker::PhantomData<E>,
    }

    impl<E> Default for PositionedFailureBackend<E> {
        fn default() -> Self {
            Self {
                write_calls: 0,
                _error: std::marker::PhantomData,
            }
        }
    }

    impl<E: PositionedFailureIdentity> ken_host::HostEffectBackendV1 for PositionedFailureBackend<E> {
        fn console_write(
            &mut self,
            _stream: ken_host::ConsoleStreamV1,
            _bytes: &[u8],
        ) -> Result<(), ken_host::IoErrorIdentityV1> {
            unreachable!("positioned fixture does not call console output")
        }

        fn console_flush(
            &mut self,
            _stream: ken_host::ConsoleStreamV1,
        ) -> Result<(), ken_host::IoErrorIdentityV1> {
            unreachable!("positioned fixture does not call console flush")
        }

        fn console_is_terminal(&mut self, _stream: ken_host::ConsoleStreamV1) -> bool {
            unreachable!("positioned fixture does not inspect a console")
        }

        fn fs_read_file(
            &mut self,
            _grant: &ken_host::CapabilityGrantV1,
            _path: &[u8],
        ) -> Result<Vec<u8>, ken_host::FileErrorCauseV1> {
            unreachable!("positioned fixture does not call whole-file read")
        }

        fn fs_write_file(
            &mut self,
            _grant: &ken_host::CapabilityGrantV1,
            _path: &[u8],
            _create_policy: ken_host::CreatePolicyV1,
            _bytes: &[u8],
        ) -> Result<(), ken_host::FileErrorCauseV1> {
            unreachable!("positioned fixture does not call whole-file write")
        }

        fn fs_resource_write_at(
            &mut self,
            _handle: &ken_host::ResourceHandleV1,
            _offset: u64,
            _bytes: &[u8],
        ) -> Result<usize, ken_host::IoErrorIdentityV1> {
            self.write_calls += 1;
            Err(E::ERROR)
        }
    }

    fn console_ids() -> ConsoleIds {
        let mut next = 100u32;
        let mut id = || {
            let value = GlobalId(next);
            next += 1;
            value
        };
        ConsoleIds {
            itree_id: id(),
            ret_id: id(),
            vis_id: id(),
            read_id: id(),
            write_id: id(),
            flush_id: id(),
            is_terminal_id: id(),
            stdin_id: id(),
            stdout_id: id(),
            stderr_id: id(),
            chunk_id: id(),
            eof_id: id(),
            true_id: id(),
            false_id: id(),
            ok_id: id(),
            err_id: id(),
            notfound_id: id(),
            permissiondenied_id: id(),
            capabilitydenied_id: id(),
            brokenpipe_id: id(),
            interrupted_id: id(),
            alreadyexists_id: id(),
            invalidinput_id: id(),
            isdirectory_id: id(),
            notdirectory_id: id(),
            notempty_id: id(),
            unsupported_id: id(),
            revoked_id: id(),
            other_id: id(),
            unit_id: id(),
            params_len: 0,
        }
    }

    // Promise class: durable invariant. MEASURED: each Bool constructor decodes
    // to its value; an Int and a different constructor refuse. CLAIMED: the
    // host Bool decoder reads a Bool and does not coerce non-Bools. THE GAP:
    // synthetic IDs, no dispatch or I/O.
    #[test]
    fn host_bool_operand_accepts_its_constructors_and_refuses_non_bools() {
        let ids = console_ids();
        let mut store = EvalStore::without_checked_nat();
        let cases = [
            (make_ctor(ids.true_id, vec![], &mut store), Some(true)),
            (make_ctor(ids.false_id, vec![], &mut store), Some(false)),
            (EvalVal::Int(1), None),
            (make_ctor(ids.unit_id, vec![], &mut store), None),
        ];
        for (value, expected) in cases {
            assert_eq!(decode_bool(&value, &ids), expected, "{value:?}");
        }
    }

    fn fs_ids() -> FSIds {
        let mut next = 200u32;
        let mut id = || {
            let value = GlobalId(next);
            next += 1;
            value
        };
        FSIds {
            readfile_id: id(),
            writefile_id: id(),
            appendfile_id: id(),
            metadata_id: id(),
            createdirectory_id: id(),
            removefile_id: id(),
            removedirectory_id: id(),
            rename_id: id(),
            change_mode_id: id(),
            set_times_id: id(),
            change_owner_id: id(),
            read_link_id: id(),
            create_symbolic_link_id: id(),
            create_hard_link_id: id(),
            private_fs_open_id: id(),
            private_fs_open_directory_id: id(),
            private_fs_enter_directory_id: id(),
            private_directory_grant_id: id(),
            private_fs_read_directory_batch_id: id(),
            private_fs_set_length_id: id(),
            private_fs_sync_id: id(),
            private_fs_open_standard_stream_id: id(),
            private_fs_handle_metadata_id: id(),
            private_buffer_allocate_id: id(),
            private_fs_read_at_id: id(),
            private_fs_write_at_id: id(),
            private_fs_read_next_id: id(),
            private_fs_write_next_id: id(),
            private_buffer_freeze_id: id(),
            private_buffer_thaw_id: id(),
            private_mapping_allocate_id: id(),
            private_mapping_read_view_id: id(),
            private_mapping_write_view_id: id(),
            private_mapping_acquire_file_id: id(),
            px10_op_ids: std::array::from_fn(|_| id()),
            px10_kind_ids: std::array::from_fn(|_| id()),
            px11_kind_ids: std::array::from_fn(|_| id()),
            px11_op_ids: std::array::from_fn(|_| id()),
            px11_address_ids: std::array::from_fn(|_| id()),
            px11_target_ids: std::array::from_fn(|_| id()),
            px11_how_ids: std::array::from_fn(|_| id()),
            px11_datagram_ids: std::array::from_fn(|_| id()),
            px11_option_ids: std::array::from_fn(|_| id()),
            resolve_op_id: id(),
            system_op_ids: std::array::from_fn(|_| id()),
            system_answer_ids: std::array::from_fn(|_| id()),
            px12_op_ids: std::array::from_fn(|_| id()),
            px12_counter_op_ids: std::array::from_fn(|_| id()),
            px12_timer_op_ids: std::array::from_fn(|_| id()),
            px12_nonblocking_op_ids: std::array::from_fn(|_| id()),
            px12_nonblocking_ids: std::array::from_fn(|_| id()),
            px12_kind_ids: std::array::from_fn(|_| id()),
            px12_signal_op_ids: std::array::from_fn(|_| id()),
            px12_signal_ids: std::array::from_fn(|_| id()),
            px12_signal_type_id: id(),
            px12_interest_ids: std::array::from_fn(|_| id()),
            px12_mode_ids: std::array::from_fn(|_| id()),
            px12_event_ids: std::array::from_fn(|_| id()),
            px12_outcome_ids: std::array::from_fn(|_| id()),
            readiness_deadline_ids: std::array::from_fn(|_| id()),
            px10_exit_ids: std::array::from_fn(|_| id()),
            private_resource_release_id: id(),
            private_bracket_release_id: id(),
            resource_read_id: id(),
            resource_metadata_mode_id: id(),
            resource_write_create_id: id(),
            resource_write_existing_id: id(),
            resource_host_io_id: id(),
            closed_id: id(),
            malformed_resource_id: id(),
            right_not_held_id: id(),
            release_failed_id: id(),
            fs_handle_id: id(),
            buffer_id: id(),
            mapping_id: id(),
            resource_kind_mismatch_id: id(),
            buffer_limit_id: id(),
            allocation_failed_id: id(),
            invalid_offset_id: id(),
            invalid_bounds_id: id(),
            no_progress_id: id(),
            mapping_limit_id: id(),
            mapping_read_only_id: id(),
            mapping_read_write_id: id(),
            private_buffer_span_id: id(),
            private_transfer_count_id: id(),
            read_some_id: id(),
            read_eof_id: id(),
            wrote_id: id(),
            zero_id: id(),
            suc_id: id(),
            private_resource_trace_identity_id: id(),
            create_new_id: id(),
            create_or_truncate_id: id(),
            create_or_keep_id: id(),
            create_new_private_id: id(),
            mk_file_error_id: id(),
            some_id: id(),
            none_id: id(),
            metadata_instant_id: id(),
            op_read_file_id: id(),
            op_write_file_id: id(),
            op_append_file_id: id(),
            op_metadata_id: id(),
            op_read_directory_id: id(),
            op_create_directory_id: id(),
            op_remove_file_id: id(),
            op_remove_directory_id: id(),
            op_rename_id: id(),
            op_change_mode_id: id(),
            op_read_link_id: id(),
            op_create_symbolic_link_id: id(),
            op_create_hard_link_id: id(),
            op_set_times_id: id(),
            op_change_owner_id: id(),
            file_time_ids: [id(), id(), id()],
            nil_id: id(),
            cons_id: id(),
            mk_file_metadata_id: id(),
            mk_dir_entry_id: id(),
            directory_entries_id: id(),
            directory_end_id: id(),
            k_file_id: id(),
            k_directory_id: id(),
            k_symlink_id: id(),
            k_other_id: id(),
            k_fifo_id: id(),
            k_socket_id: id(),
            k_block_device_id: id(),
            k_char_device_id: id(),
        }
    }

    fn dispatch_read(
        path: &[u8],
        capability: EvalVal,
        host: &mut CaptureHost,
        recorder: Option<&mut EffectTraceRecorder>,
    ) -> Option<Result<EvalVal, ()>> {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        fs_dispatch(
            fs.readfile_id,
            &[EvalVal::Unknown, capability, EvalVal::Bytes(path.to_vec())],
            host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &GlobalEnv::new(),
            None,
            &mut store,
            recorder,
        )
    }

    fn run_fs<H: HostHandler>(
        op_id: GlobalId,
        args: &[EvalVal],
        host: &mut H,
        resources: &mut ken_host::ResourceTableV1,
        revocation: &mut ken_host::RevocationDomain,
        fs: &FSIds,
        ids: &ConsoleIds,
        store: &mut EvalStore,
    ) -> EvalVal {
        fs_dispatch(
            op_id,
            args,
            host,
            resources,
            revocation,
            fs,
            ids,
            &GlobalEnv::new(),
            None,
            store,
            None,
        )
        .expect("recognized FS operation")
        .expect("FS reply reifies")
    }

    fn result_payload<'a>(value: &'a EvalVal, ctor: GlobalId) -> &'a EvalVal {
        let EvalVal::Ctor { id, args, .. } = value else {
            panic!("expected Result constructor, got {value:?}")
        };
        assert_eq!(*id, ctor, "unexpected Result value: {value:?}");
        args.get(2).expect("Result payload")
    }

    fn expect_resource_error(value: &EvalVal, expected: GlobalId, ids: &ConsoleIds) {
        let payload = result_payload(value, ids.err_id);
        let EvalVal::Ctor { id, .. } = payload else {
            panic!("expected ResourceError constructor, got {payload:?}")
        };
        assert_eq!(*id, expected);
    }

    /// Promise class: normative compatibility vector. MEASURED: the existing
    /// ResourceError reifier projects Mapping as the distinct third
    /// ResourceKind constructor in both release-failure and kind-mismatch
    /// payloads. CLAIMED: ABI-S6 D1's typed mapping refusals cannot collapse to
    /// Buffer at the interpreter boundary. THE GAP: no checked Mapping acquire
    /// producer exists until D3, so this drives the reifier directly.
    #[test]
    fn abi_s6_d1_mapping_resource_errors_reify_with_exact_kind_identity() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();

        let mismatch = resource_error_value_v1(
            ken_host::ResourceErrorV1::ResourceKindMismatch {
                expected: ken_host::ResourceKindV1::Mapping,
                actual: ken_host::ResourceKindV1::Buffer,
            },
            &fs,
            &ids,
            &mut store,
        );
        let EvalVal::Ctor {
            id: mismatch_id,
            args,
            ..
        } = mismatch
        else {
            panic!("kind mismatch must reify as a constructor")
        };
        assert_eq!(mismatch_id, fs.resource_kind_mismatch_id);
        assert!(matches!(
            args.as_slice(),
            [EvalVal::Ctor { id: expected, .. }, EvalVal::Ctor { id: actual, .. }]
                if *expected == fs.mapping_id && *actual == fs.buffer_id
        ));

        let failure = resource_error_value_v1(
            ken_host::ResourceErrorV1::ReleaseFailed {
                schema_version: ken_host::RESOURCE_OBSERVATION_SCHEMA_VERSION_V1,
                resource_kind: ken_host::ResourceKindV1::Mapping,
                identity: ken_host::ResourceTraceIdentityV1(7),
                io: ken_host::IoErrorIdentityV1::Unsupported,
            },
            &fs,
            &ids,
            &mut store,
        );
        let EvalVal::Ctor {
            id: failure_id,
            args,
            ..
        } = failure
        else {
            panic!("release failure must reify as a constructor")
        };
        assert_eq!(failure_id, fs.release_failed_id);
        assert!(matches!(
            args.first(),
            Some(EvalVal::Ctor { id, .. }) if *id == fs.mapping_id
        ));
    }

    /// Promise class: durable component-boundary invariant. MEASURED: the
    /// interpreter's existing generic reply boundary preserves the Bytes/Unit
    /// results and exact InvalidBounds, RightNotHeld, and Revoked identities
    /// used by ABI-S6 D2 mapping views. CLAIMED: D2 needs no new interpreter
    /// value or error alternative and cannot collapse its resource refusals.
    /// THE GAP: no Mapping producer or private FSOp constructor exists until
    /// D3, so host tests drive the resource operation while this test pins its
    /// already-shared reification boundary directly.
    #[test]
    fn abi_s6_d2_mapping_view_results_use_existing_interp_values_and_refusals() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let request = ken_host::CanonicalRequestV1::BufferFreeze {
            start: 0,
            length: 3,
        };

        let bytes = reify_host_reply_v1(
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Bytes(
                b"map".to_vec(),
            )),
            None,
            None,
            &request,
            fs.private_buffer_freeze_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("owned mapping bytes use the existing Bytes value");
        assert_eq!(
            result_payload(&bytes, ids.ok_id),
            &EvalVal::Bytes(b"map".to_vec())
        );

        let unit = reify_host_reply_v1(
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit),
            None,
            None,
            &request,
            fs.private_buffer_freeze_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("mapping write uses the existing Unit value");
        assert!(matches!(
            result_payload(&unit, ids.ok_id),
            EvalVal::Ctor { id, .. } if *id == ids.unit_id
        ));

        let invalid_bounds = reify_host_reply_v1(
            ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Resource(
                ken_host::ResourceErrorV1::InvalidBounds,
            )),
            None,
            None,
            &request,
            fs.private_buffer_freeze_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("mapping bounds refusal reifies");
        expect_resource_error(&invalid_bounds, fs.invalid_bounds_id, &ids);

        let right_not_held = reify_host_reply_v1(
            ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Resource(
                ken_host::ResourceErrorV1::RightNotHeld {
                    required: ken_host::RightSet::WRITE.bits(),
                    held: ken_host::RightSet::READ.bits(),
                },
            )),
            None,
            None,
            &request,
            fs.private_buffer_freeze_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("mapping right refusal reifies");
        let payload = result_payload(&right_not_held, ids.err_id);
        assert!(matches!(
            payload,
            EvalVal::Ctor { id, args, .. }
                if *id == fs.right_not_held_id
                    && args.as_slice()
                        == [
                            EvalVal::Int(i64::from(ken_host::RightSet::WRITE.bits())),
                            EvalVal::Int(i64::from(ken_host::RightSet::READ.bits())),
                        ]
        ));

        let revoked = reify_host_reply_v1(
            ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Io(
                ken_host::IoErrorIdentityV1::Revoked,
            )),
            None,
            None,
            &request,
            fs.private_buffer_freeze_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("mapping lineage refusal reifies");
        expect_resource_host_io(&revoked, ids.revoked_id, &ids, &fs);
    }

    /// Promise class: durable component-boundary invariant. The interpreter's
    /// production host adapter allocates in-process Mapping bytes, routes both
    /// bounded views through the shared dispatcher/reifier, and settles the
    /// mapping without an OS unmap. The native sibling is exercised at the host
    /// ABI and Cranelift boundaries.
    #[test]
    fn abi_s6_d5a_mapping_dispatch_uses_the_in_process_interpreter_backend() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let capabilities = ken_host::CapabilityTableV1::default();
        let revocation = ken_host::RevocationDomain::default();
        let mut resources = ken_host::ResourceTableV1::default();
        let mut handler = CaptureHost::new(Vec::new());
        let mut backend = InterpreterHostBackend {
            handler: &mut handler,
        };

        let allocate_request = ken_host::CanonicalRequestV1::MappingAllocate {
            length: 8,
            protection: ken_host::MappingProtectionV1::Writable,
        };
        let allocate = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            ken_host::HostOpV1::MappingAllocate,
            None,
            ken_host::ResourceInputsV1::None,
            &allocate_request,
        )
        .expect("represented mapping allocation dispatches");
        let target = allocate.resource_token.expect("mapping token");
        let value = reify_host_reply_v1(
            allocate.outcome,
            allocate.resource_token,
            None,
            &allocate_request,
            fs.private_buffer_allocate_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("mapping allocation reifies through the existing resource value");
        assert_eq!(
            result_payload(&value, ids.ok_id),
            &EvalVal::ResourceToken(target)
        );

        let write_request = ken_host::CanonicalRequestV1::MappingWriteView {
            start: 2,
            bytes: b"map".to_vec(),
        };
        let write = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            ken_host::HostOpV1::MappingWriteView,
            None,
            ken_host::ResourceInputsV1::MappingSpanTarget {
                target,
                span_origin: target,
            },
            &write_request,
        )
        .expect("represented mapping write dispatches");
        let value = reify_host_reply_v1(
            write.outcome,
            write.resource_token,
            None,
            &write_request,
            fs.private_buffer_freeze_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("mapping write reifies through existing Unit");
        assert!(matches!(
            result_payload(&value, ids.ok_id),
            EvalVal::Ctor { id, .. } if *id == ids.unit_id
        ));

        let read_request = ken_host::CanonicalRequestV1::MappingReadView {
            start: 2,
            length: 3,
        };
        let read = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            ken_host::HostOpV1::MappingReadView,
            None,
            ken_host::ResourceInputsV1::MappingSpanTarget {
                target,
                span_origin: target,
            },
            &read_request,
        )
        .expect("represented mapping read dispatches");
        let value = reify_host_reply_v1(
            read.outcome,
            read.resource_token,
            None,
            &read_request,
            fs.private_buffer_freeze_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("mapping read reifies through existing Bytes");
        assert_eq!(
            result_payload(&value, ids.ok_id),
            &EvalVal::Bytes(b"map".to_vec())
        );

        let released = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            ken_host::HostOpV1::ResourceRelease,
            None,
            ken_host::ResourceInputsV1::Target(target),
            &ken_host::CanonicalRequestV1::ResourceRelease,
        )
        .expect("interpreter mapping release dispatches");
        assert!(matches!(
            released.outcome,
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ResourceSettlement(
                ken_host::ResourceSettlementObservationV1 {
                    resource_kind: ken_host::ResourceKindV1::Mapping,
                    outcome: ken_host::ResourceSettlementOutcomeV1::Released,
                    ..
                }
            ))
        ));
    }

    /// Promise class: normative compatibility vector for
    /// security/capabilities/revoked-path-operation-is-distinct-fileerror
    /// MEASURED: the real dispatcher denies a revoked live grant before the
    /// backend and the existing interpreter reifier produces MkFileError with
    /// the exact Revoked constructor. CLAIMED: the path-side public projection
    /// is distinct from every capability and host-I/O cause. THE GAP: raw host
    /// management drives this component oracle; revoke remains unbound in Ken.
    #[test]
    fn revoked_path_dispatch_reifies_exact_revoked_file_error() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let mut revocation = ken_host::RevocationDomain::default();
        let mut capabilities = ken_host::CapabilityTableV1::default();
        let token = capabilities.insert(ken_host::CapabilityGrantV1::mint_root(
            ken_host::program_caps_fs_trace_identity_v1(),
            ken_host::Cap::mint(ken_host::AUTH_READ_ONLY, "FS"),
            &mut revocation,
        ));
        assert!(capabilities
            .resolve(token)
            .expect("minted grant")
            .revoke(&mut revocation));
        let request = ken_host::CanonicalRequestV1::FsReadFile {
            path: b"shared".to_vec(),
        };
        let mut backend = RevokedReadBackend::default();
        let reply = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut ken_host::ResourceTableV1::default(),
            ken_host::HostOpV1::FsReadFile,
            Some(token),
            ken_host::ResourceInputsV1::None,
            &request,
        )
        .expect("revoked read is a typed host reply");
        assert_eq!(backend.read_calls, 0);
        let result = reify_host_reply_v1(
            reply.outcome,
            reply.resource_token,
            None,
            &request,
            fs.op_read_file_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("interpreter reifies revoked read");

        let file_error = result_payload(&result, ids.err_id);
        let EvalVal::Ctor {
            id: file_error_id,
            args,
            ..
        } = file_error
        else {
            panic!("expected MkFileError, got {file_error:?}")
        };
        assert_eq!(*file_error_id, fs.mk_file_error_id);
        let EvalVal::Ctor {
            id: operation_id, ..
        } = &args[0]
        else {
            panic!("expected file operation constructor")
        };
        assert_eq!(*operation_id, fs.op_read_file_id);
        let EvalVal::Ctor {
            id: path_id,
            args: path_args,
            ..
        } = &args[1]
        else {
            panic!("expected Some path")
        };
        assert_eq!(*path_id, fs.some_id);
        assert_eq!(path_args.get(1), Some(&EvalVal::Bytes(b"shared".to_vec())));
        let EvalVal::Ctor {
            id: cause_id,
            args: cause_args,
            ..
        } = &args[2]
        else {
            panic!("expected IOError cause")
        };
        assert_eq!(*cause_id, ids.revoked_id);
        assert!(cause_args.is_empty());
        assert_ne!(ids.revoked_id, ids.capabilitydenied_id);
        assert_ne!(ids.revoked_id, ids.notfound_id);
    }

    /// Promise class: normative compatibility vector. MEASURED: the real
    /// interpreter fs_dispatch refuses a revoked live ChildProcess Target and
    /// reifies its reply as Err (ResourceHostIO IOError.Revoked); the child
    /// receives no signal. CLAIMED: native generated code decodes the same
    /// signal_child resource/unit reply plan. GAP: checked source cannot
    /// initiate revocation, so neither engine has an end-to-end source Revoked
    /// witness; the host/runner alone owns this management operation.
    #[cfg(target_os = "linux")]
    #[test]
    fn revoked_child_signal_dispatch_reifies_without_delivery() {
        use std::time::{Duration, Instant};

        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let mut revocation = ken_host::RevocationDomain::default();
        let grant = ken_host::CapabilityGrantV1::mint_root(
            ken_host::program_caps_fs_trace_identity_v1(),
            ken_host::Cap::mint(ken_host::AUTH_FULL_ACCESS, "FS").with_declared_process_grant(),
            &mut revocation,
        );
        let mut capabilities = ken_host::CapabilityTableV1::default();
        let capability = capabilities.insert(grant.clone());
        let mut resources = ken_host::ResourceTableV1::default();
        let mut backend = RevokedReadBackend::default();
        let root = std::env::temp_dir().join(format!(
            "ken-interp-revoked-child-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let marker = root.join("pid");
        let pending_marker = root.join("pid.pending");
        let program = b"/bin/sh".to_vec();
        let opened = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            ken_host::HostOpV1::ProcessPlanOpen,
            Some(capability),
            ken_host::ResourceInputsV1::None,
            &ken_host::CanonicalRequestV1::ProcessPlanOpen { program },
        )
        .unwrap();
        let plan = opened.resource_token.expect("spawn plan token");
        // Publish the PID only after the shell has written it completely.
        // Both paths share a filesystem, so rename cannot expose an empty marker.
        let script = format!(
            "printf '%s' \"$$\" > {}; mv -- {} {}; exec sleep 30",
            pending_marker.display(),
            pending_marker.display(),
            marker.display()
        );
        for arg in [b"sh".as_slice(), b"-c".as_slice(), script.as_bytes()] {
            let pushed = ken_host::dispatch_host_op_v1(
                &mut backend,
                &capabilities,
                &revocation,
                &mut resources,
                ken_host::HostOpV1::ProcessPlanPush,
                None,
                ken_host::ResourceInputsV1::Target(plan),
                &ken_host::CanonicalRequestV1::ProcessPlanPush {
                    field: 0,
                    first: arg.to_vec(),
                    second: Vec::new(),
                    scalar: 0,
                },
            )
            .unwrap();
            assert_eq!(
                pushed.outcome,
                ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit)
            );
        }
        let spawned = ken_host::dispatch_host_op_v1(
            &mut backend,
            &capabilities,
            &revocation,
            &mut resources,
            ken_host::HostOpV1::ProcessSpawn,
            None,
            ken_host::ResourceInputsV1::Target(plan),
            &ken_host::CanonicalRequestV1::ProcessSpawn,
        )
        .unwrap();
        let child = spawned.resource_token.expect("spawned child token");
        let deadline = Instant::now() + Duration::from_secs(3);
        let pid = loop {
            if let Ok(text) = std::fs::read_to_string(&marker) {
                break text.parse::<u32>().expect("child reported numeric PID");
            }
            assert!(Instant::now() < deadline, "child never reported readiness");
            std::thread::sleep(Duration::from_millis(5));
        };
        let stat = || {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
            let (_, tail) = stat.rsplit_once(") ").expect("proc stat comm delimiter");
            let fields = tail.split_whitespace().collect::<Vec<_>>();
            (fields[0].to_string(), fields[19].to_string())
        };
        let (_, identity_before) = stat();
        assert!(grant.revoke(&mut revocation));
        let mut host = CaptureHost::new(Vec::new());
        let result = run_fs(
            fs.px10_op_ids[8],
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(child),
                EvalVal::Int(15),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        std::thread::sleep(Duration::from_millis(250));
        let (state_after, identity_after) = stat();
        // Terminal-error settlement kills and reaps through the held child,
        // independently of admission. The PID is only a test observation.
        let settlements = resources.finalize_all_with_mode(&mut backend, true);
        assert!(settlements.iter().any(|settlement| {
            settlement.resource_kind == ken_host::ResourceKindV1::ChildProcess
                && settlement.outcome == ken_host::ResourceSettlementOutcomeV1::Released
        }));
        std::fs::remove_dir_all(root).unwrap();
        expect_resource_host_io(&result, ids.revoked_id, &ids, &fs);
        assert_eq!(identity_before, identity_after, "child PID was reused");
        assert_ne!(state_after, "Z", "signal reached the child before refusal");
        assert_ne!(state_after, "X", "child exited before refusal");
    }

    /// Promise class: durable authority invariant (spec 38 §1.11.5).
    ///
    /// MEASURED: the answer to a change of the niceness by 1 with a capability that lacks EXECUTE
    /// and with one that has it, and the niceness of this thread around each; and the value that
    /// a revoked grant's reply becomes. CLAIMED: a refused change is
    /// `Err (ResourceHostIO CapabilityDenied)` or `Revoked`, and changes nothing. THE GAP: checked
    /// source can neither attenuate a capability nor revoke a grant, so no program shows this;
    /// that a revoked grant reaches no host is a unit row in `ken-host`.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_change_of_the_niceness_without_the_right_changes_nothing() {
        // The change stays with the thread that makes it.
        let row = || {
            let ids = console_ids();
            let fs = fs_ids();
            let mut store = EvalStore::without_checked_nat();
            let mut change = |capability| {
                let lowers = make_ctor(ids.false_id, vec![], &mut store);
                run_fs(
                    fs.px10_op_ids[9],
                    &[EvalVal::Unknown, EvalVal::Cap(capability), lowers, EvalVal::Int(1)],
                    &mut PosixHost::new_at(std::env::temp_dir()),
                    &mut ken_host::ResourceTableV1::default(),
                    &mut ken_host::RevocationDomain::default(),
                    &fs,
                    &ids,
                    &mut store,
                )
            };
            let niceness = || ken_host::niceness_v1().unwrap().get();
            let full = || ken_host::Cap::mint(ken_host::AUTH_FULL_ACCESS, "FS");
            let before = niceness();
            let denied = change(full());
            assert_eq!(niceness(), before);
            expect_resource_host_io(&denied, ids.capabilitydenied_id, &ids, &fs);
            let done = change(full().with_declared_process_grant());
            assert_eq!(niceness(), (before + 1).min(19));
            let unit = result_payload(&done, ids.ok_id);
            assert!(matches!(unit, EvalVal::Ctor { id, .. } if *id == ids.unit_id), "{unit:?}");

            let error = ken_host::SemanticErrorV1::Io(ken_host::IoErrorIdentityV1::Revoked);
            let revoked = reify_host_reply_v1(
                ken_host::CanonicalOutcomeV1::Error(error),
                None,
                None,
                &ken_host::CanonicalRequestV1::ProcessChangeNiceness {
                    change: ken_host::NicenessChangeV1::of(false, 1).unwrap(),
                },
                fs.op_metadata_id,
                &fs,
                &ids,
                &mut store,
            )
            .expect("the interpreter reifies a revoked change");
            expect_resource_host_io(&revoked, ids.revoked_id, &ids, &fs);
        };
        std::thread::spawn(row).join().unwrap();
    }

    fn expect_resource_host_io(value: &EvalVal, expected: GlobalId, ids: &ConsoleIds, fs: &FSIds) {
        let payload = result_payload(value, ids.err_id);
        let EvalVal::Ctor {
            id: resource_host_io,
            args,
            ..
        } = payload
        else {
            panic!("expected ResourceHostIO, got {payload:?}")
        };
        assert_eq!(*resource_host_io, fs.resource_host_io_id);
        let EvalVal::Ctor { id, .. } = args.first().expect("ResourceHostIO identity") else {
            panic!("expected named IOError constructor")
        };
        assert_eq!(*id, expected);
    }

    /// The payload of an `Err` must be `MkFileError operation (Some path) cause`.
    fn expect_file_error(
        value: &EvalVal,
        operation: GlobalId,
        path: &[u8],
        cause: GlobalId,
        ids: &ConsoleIds,
        fs: &FSIds,
    ) {
        let payload = result_payload(value, ids.err_id);
        let EvalVal::Ctor { id, args, .. } = payload else {
            panic!("expected MkFileError, got {payload:?}")
        };
        assert_eq!(*id, fs.mk_file_error_id);
        let [EvalVal::Ctor { id: named, .. }, EvalVal::Ctor {
            id: some,
            args: found,
            ..
        }, EvalVal::Ctor { id: reason, .. }] = args.as_slice()
        else {
            panic!("expected an operation, a path and a cause, got {payload:?}")
        };
        assert_eq!((*named, *some, *reason), (operation, fs.some_id, cause));
        assert_eq!(found.get(1), Some(&EvalVal::Bytes(path.to_vec())));
    }

    /// Promise class: durable invariant (ADR 0022).
    ///
    /// MEASURED: the nodes in the domain after 200 and after 20,000 requests for
    /// the metadata of one path, each with a copy of one capability, through the
    /// interpreter's own dispatch. CLAIMED: a run keeps one node for each
    /// capability it uses, whatever the number of operations. THE GAP: no Ken
    /// program is run; `looking_at_a_name_does_not_add_up` in the tests of `tail`
    /// measures the memory of one.
    #[test]
    fn operations_with_one_capability_share_one_node() {
        // The answer names types of the checked prelude.
        let env = ken_elaborator::ElabEnv::new().expect("prelude");
        let ids = ConsoleIds::from_elab(&env.prelude_env).expect("console ids");
        let fs = FSIds::from_elab(&env.prelude_env).expect("filesystem ids");
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("one-node");
        std::fs::write(root.join("f"), b"x").unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        for turn in 1..=20_000 {
            let described = fs_dispatch(
                fs.metadata_id,
                &[
                    EvalVal::Unknown,
                    capability.clone(),
                    EvalVal::Bytes(b"f".to_vec()),
                ],
                &mut host,
                &mut resources,
                &mut revocation,
                &fs,
                &ids,
                &env.env,
                None,
                &mut store,
                None,
            );
            let described = described.expect("an operation").expect("an answer");
            result_payload(&described, ids.ok_id);
            if turn == 200 || turn == 20_000 {
                assert_eq!(revocation.node_count(), 1, "after {turn} operations");
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Promise class: durable invariant (ADR 0022; spec 62 §4).
    ///
    /// MEASURED: a capability opens a file and is then revoked through a copy.
    /// Another copy asks to append to a file by name, and the file that is open
    /// is asked for a new length. A second mint with equal contents does both
    /// too. CLAIMED: a revocation reaches every later use of a capability and
    /// every resource it opened, before the operating system is asked, and
    /// reaches no other capability. THE GAP: only the host can revoke, so the
    /// test does it; that nothing was asked is read from the files, which keep
    /// their contents.
    #[test]
    fn a_revocation_reaches_every_copy_and_resource_of_one_capability() {
        let (ids, fs) = (console_ids(), fs_ids());
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("revoked-capability");
        for name in ["held", "named", "other"] {
            std::fs::write(root.join(name), b"abc").unwrap();
        }
        let contents = |name: &str| std::fs::read(root.join(name)).unwrap();
        let mut host = PosixHost::new_at(&root);
        let revoked = host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS);
        let other = host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS);
        assert_eq!(revoked, other, "the control requires equal contents");
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let mut open = |capability: &capabilities::Cap, name: &[u8], revocation: &mut _| {
            let mode = make_ctor(fs.resource_write_existing_id, vec![], &mut store);
            let capability = EvalVal::Cap(capability.clone());
            open_file(
                name,
                mode,
                capability,
                &mut host,
                &mut resources,
                revocation,
                &fs,
                &ids,
                &mut store,
            )
        };
        let held = open(&revoked, b"held", &mut revocation);
        let other_held = open(&other, b"other", &mut revocation);
        assert!(ken_host::CapabilityGrantV1::of_capability(
            ken_host::program_caps_fs_trace_identity_v1(),
            revoked.clone(),
            &mut revocation,
        )
        .revoke(&mut revocation));

        let mut run = |operation, arguments: Vec<EvalVal>| {
            let arguments = [vec![EvalVal::Unknown], arguments].concat();
            run_fs(
                operation,
                &arguments,
                &mut host,
                &mut resources,
                &mut revocation,
                &fs,
                &ids,
                &mut store,
            )
        };
        let mut append = |capability: &capabilities::Cap| {
            let (path, more) = (b"named".to_vec(), b"d".to_vec());
            let arguments = vec![
                EvalVal::Cap(capability.clone()),
                EvalVal::Bytes(path),
                EvalVal::Bytes(more),
            ];
            run(fs.appendfile_id, arguments)
        };
        let refused = append(&revoked);
        expect_file_error(
            &refused,
            fs.op_append_file_id,
            b"named",
            ids.revoked_id,
            &ids,
            &fs,
        );
        assert_eq!(contents("named"), b"abc");
        result_payload(&append(&other), ids.ok_id);
        assert_eq!(contents("named"), b"abcd");

        let mut shorten = |file| {
            let arguments = vec![EvalVal::ResourceToken(file), EvalVal::Int(1)];
            run(fs.private_fs_set_length_id, arguments)
        };
        expect_resource_host_io(&shorten(held), ids.revoked_id, &ids, &fs);
        assert_eq!(contents("held"), b"abc");
        result_payload(&shorten(other_held), ids.ok_id);
        assert_eq!(contents("other"), b"a");

        assert_eq!(revocation.node_count(), 2);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Structural negative for `PX8-ERRID-SCOPE` D6 / AC-5. The two success
    /// vocabularies are matched without a wildcard, so a retry/status arm such
    /// as `WouldBlock` cannot enter PX8 progress without making this function
    /// non-exhaustive. `WouldBlock` remains PX12 scope; this function does not
    /// manufacture it or add a nonblocking input.
    fn assert_px8_progress_vocabulary(outcome: &ken_host::CanonicalOutcomeV1) {
        match outcome {
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::ReadProgress(
                progress,
            )) => match progress {
                ken_host::ReadProgressV1::ReadSome { .. } | ken_host::ReadProgressV1::ReadEof => {}
            },
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::WriteProgress(
                progress,
            )) => match progress {
                ken_host::WriteProgressV1::Wrote(_) => {}
            },
            _ => {}
        }
    }

    fn expect_resource_token(value: &EvalVal, ids: &ConsoleIds) -> ken_host::ResourceTokenV1 {
        let payload = result_payload(value, ids.ok_id);
        let EvalVal::ResourceToken(token) = payload else {
            panic!("expected resource token, got {payload:?}")
        };
        *token
    }

    fn nat_value(value: &EvalVal, fs: &FSIds) -> u64 {
        match value {
            EvalVal::Ctor { id, args, .. } if *id == fs.zero_id => 0,
            EvalVal::Ctor { id, args, .. } if *id == fs.suc_id => {
                1 + nat_value(args.first().expect("Suc predecessor"), fs)
            }
            _ => panic!("expected structural Nat, got {value:?}"),
        }
    }

    fn allocate_buffer<H: HostHandler>(
        capacity: i64,
        host: &mut H,
        resources: &mut ken_host::ResourceTableV1,
        revocation: &mut ken_host::RevocationDomain,
        fs: &FSIds,
        ids: &ConsoleIds,
        store: &mut EvalStore,
    ) -> EvalVal {
        run_fs(
            fs.private_buffer_allocate_id,
            &[EvalVal::Unknown, EvalVal::Int(capacity)],
            host,
            resources,
            revocation,
            fs,
            ids,
            store,
        )
    }

    /// Durable invariant (`PX8-ERRID-ALLOC` AC-2): the checked FS driver
    /// reifies a failure from the production host reservation path as the
    /// nullary `ResourceError.AllocationFailed` constructor.
    ///
    /// This interpreter row is expressed in the named semantic
    /// `ResourceError.AllocationFailed` identity. It exercises neither numeric
    /// mapping and neither proves nor infers emitter/planner alternative 7 or
    /// ABI code 9.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn buffer_reservation_failure_reifies_the_checked_allocation_error() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let mut host = CaptureHost::new(Vec::new());
        let mut resources = ken_host::ResourceTableV1::with_buffer_limits(
            ken_host::BufferLimitsV1::new(u64::MAX, u64::MAX, u64::MAX).unwrap(),
        );
        let mut revocation = ken_host::RevocationDomain::default();

        let result = run_fs(
            fs.private_buffer_allocate_id,
            &[
                EvalVal::Unknown,
                EvalVal::BigInt(BigInt::from(usize::MAX as u64)),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );

        expect_resource_error(&result, fs.allocation_failed_id, &ids);

        let mut policy_rejected = ken_host::ResourceTableV1::with_buffer_limits(
            ken_host::BufferLimitsV1::new(1, 1, 1).unwrap(),
        );
        let result = run_fs(
            fs.private_buffer_allocate_id,
            &[
                EvalVal::Unknown,
                EvalVal::BigInt(BigInt::from(usize::MAX as u64)),
            ],
            &mut host,
            &mut policy_rejected,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        expect_resource_error(&result, fs.buffer_limit_id, &ids);
        assert_ne!(
            fs.allocation_failed_id, fs.buffer_limit_id,
            "the named semantic ResourceError.AllocationFailed identity exercises neither numeric mapping and neither proves nor infers emitter/planner alternative 7 or ABI code 9"
        );
    }

    /// Promise class: normative compatibility vector. MEASURED: the interpreter
    /// maps MappingLimit to its append-only prelude constructor, distinct from
    /// BufferLimit and AllocationFailed. CLAIMED: represented D4 refusals keep
    /// their typed ResourceError identity through the interpreter boundary. THE
    /// GAP: the file-mapping operation has no checked Ken producer in D4, so the
    /// host dispatch and trace codec independently pin reachability and encoding.
    #[test]
    fn mapping_limit_reifies_the_distinct_checked_resource_error() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let value = resource_error_value_v1(
            ken_host::ResourceErrorV1::MappingLimit,
            &fs,
            &ids,
            &mut store,
        );
        assert!(matches!(value, EvalVal::Ctor { id, ref args, .. }
            if id == fs.mapping_limit_id && args.is_empty()));
        assert_ne!(fs.mapping_limit_id, fs.buffer_limit_id);
        assert_ne!(fs.mapping_limit_id, fs.allocation_failed_id);
    }

    fn with_positioned_write_fixture(
        label: &str,
        test: impl FnOnce(
            &ConsoleIds,
            &FSIds,
            &mut EvalStore,
            &mut ken_host::ResourceTableV1,
            &mut ken_host::RevocationDomain,
            ken_host::ResourceTokenV1,
            ken_host::ResourceTokenV1,
        ),
    ) {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root(label);
        std::fs::write(root.join("source"), b"abcd").unwrap();
        std::fs::write(root.join("target"), b"unchanged").unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
        let source = open_file(
            b"source",
            read_mode,
            capability.clone(),
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let create_keep = make_ctor(fs.create_or_keep_id, vec![], &mut store);
        let write_mode = make_ctor(fs.resource_write_create_id, vec![create_keep], &mut store);
        let target = open_file(
            b"target",
            write_mode,
            capability,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let allocated = allocate_buffer(
            4,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer = expect_resource_token(&allocated, &ids);
        let filled = run_fs(
            fs.private_fs_read_at_id,
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(source),
                EvalVal::Int(0),
                EvalVal::ResourceToken(buffer),
                EvalVal::Int(0),
                EvalVal::Int(4),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let _ = result_payload(&filled, ids.ok_id);

        test(
            &ids,
            &fs,
            &mut store,
            &mut resources,
            &mut revocation,
            target,
            buffer,
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    fn dispatch_positioned_write(
        backend: &mut impl ken_host::HostEffectBackendV1,
        resources: &mut ken_host::ResourceTableV1,
        revocation: &mut ken_host::RevocationDomain,
        file: ken_host::ResourceTokenV1,
        buffer: ken_host::ResourceTokenV1,
        buffer_start: u64,
    ) -> (ken_host::CanonicalRequestV1, ken_host::HostDispatchReplyV1) {
        let request = ken_host::CanonicalRequestV1::FsWriteAt {
            file_offset: 0,
            buffer_start,
            length: 4,
        };
        let reply = ken_host::dispatch_host_op_v1(
            backend,
            &ken_host::CapabilityTableV1::default(),
            revocation,
            resources,
            ken_host::HostOpV1::FsWriteAt,
            None,
            ken_host::ResourceInputsV1::FileBufferSpan {
                file,
                target_buffer: buffer,
                span_origin: buffer,
            },
            &request,
        )
        .expect("well-formed positioned request reaches the real dispatcher");
        (request, reply)
    }

    /// Durable invariant (`PX8-ERRID-SCOPE` D2 / AC-1 through AC-4): the
    /// actual positioned consumer rejects an out-of-range live buffer seat as
    /// `InvalidBounds` before visiting the synchronous backend and before
    /// constructing progress.
    ///
    /// MEASURED: the production dispatcher and interpreter reifier return the
    /// named constructor while the backend visit counter stays zero. CLAIMED:
    /// the positioned InvalidBounds arm reaches independently. THE GAP: the
    /// witness start is derived from the live buffer inventory, and the
    /// dispatcher—not the test—must classify it before backend I/O.
    /// This row uses a named resource-error constructor, not either allocation
    /// numbering.
    #[test]
    fn positioned_invalid_bounds_reifies_before_backend_visit() {
        with_positioned_write_fixture(
            "px8-errid-invalid-bounds",
            |ids, fs, store, resources, revocation, file, buffer| {
                let capacity = resources
                    .resolve_buffer(buffer)
                    .expect("fixture buffer remains live")
                    .0
                    .capacity() as u64;
                let out_of_range = capacity
                    .checked_add(1)
                    .expect("fixture capacity has a successor");
                let mut backend =
                    PositionedFailureBackend::<BrokenPipePositionedFailure>::default();
                let (request, reply) = dispatch_positioned_write(
                    &mut backend,
                    resources,
                    revocation,
                    file,
                    buffer,
                    out_of_range,
                );
                assert_eq!(
                    backend.write_calls, 0,
                    "pre-I/O rejection must not visit backend"
                );
                let result = reify_host_reply_v1(
                    reply.outcome,
                    reply.resource_token,
                    None,
                    &request,
                    fs.private_fs_write_at_id,
                    fs,
                    ids,
                    store,
                )
                .expect("interpreter reifies positioned InvalidBounds");
                expect_resource_error(&result, fs.invalid_bounds_id, ids);
            },
        );
    }

    /// Promise class: durable component-boundary invariant for locked section
    /// 1.7.2's rule that a backend write of zero bytes is `NoProgress`, never
    /// progress with a zero count.
    ///
    /// MEASURED: a test-local backend returns zero after one visit; the real
    /// dispatcher mints `ResourceErrorV1::NoProgress`, and the production
    /// interpreter reifier returns the exact checked `no_progress_id`
    /// constructor. CLAIMED: the interpreter observes the absolute semantic
    /// error required by section 1.7.2. THE GAP: this component fixture proves
    /// the dispatcher-to-reifier boundary, not a full checked `writeAll` run.
    #[test]
    fn positioned_backend_zero_write_reifies_absolute_no_progress() {
        with_positioned_write_fixture(
            "px8-no-progress-absolute",
            |ids, fs, store, resources, revocation, file, buffer| {
                let mut backend = ZeroWriteBackend::default();
                let (request, reply) =
                    dispatch_positioned_write(&mut backend, resources, revocation, file, buffer, 0);
                assert_eq!(
                    backend.write_calls, 1,
                    "a real backend zero reply must produce NoProgress"
                );
                assert_eq!(
                    reply.outcome,
                    ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Resource(
                        ken_host::ResourceErrorV1::NoProgress,
                    ),),
                    "the real dispatcher must mint absolute NoProgress"
                );
                let result = reify_host_reply_v1(
                    reply.outcome,
                    reply.resource_token,
                    None,
                    &request,
                    fs.private_fs_write_at_id,
                    fs,
                    ids,
                    store,
                )
                .expect("interpreter reifies positioned NoProgress");
                expect_resource_error(&result, fs.no_progress_id, ids);
            },
        );
    }

    /// Promise class: normative compatibility vector. MEASURED: the production
    /// interpreter reifier maps the canonical host Revoked identity reached by
    /// a resource operation to checked `ResourceHostIO Revoked`. CLAIMED: the
    /// resource origin shares the filesystem identity without collapsing into
    /// a lifetime/right error or neighboring I/O arm. THE GAP: host-side
    /// provenance admission is pinned independently in ken-host.
    #[test]
    fn resource_origin_revoked_reifies_as_resource_host_io_revoked() {
        with_positioned_write_fixture("px9-inc2b-interpreter", |ids, fs, store, _, _, _, _| {
            let request = ken_host::CanonicalRequestV1::FsHandleMetadata;
            let result = reify_host_reply_v1(
                ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::Io(
                    ken_host::IoErrorIdentityV1::Revoked,
                )),
                None,
                None,
                &request,
                fs.private_fs_handle_metadata_id,
                fs,
                ids,
                store,
            )
            .expect("interpreter reifies canonical resource revocation");
            expect_resource_host_io(&result, ids.revoked_id, ids, fs);
        });
    }

    /// Interpreter oracle for `jit_crossed_metadata_inode_wide` and
    /// `jit_crossed_metadata_inode_immediate`: the production handle reifier
    /// and `eq_int` check the same canonical inputs as the native JIT rows.
    /// Promise class: durable invariant.
    #[test]
    fn scripted_handle_metadata_inode_reifies_and_compares_exactly() {
        use ken_kernel::{declare_inductive, declare_primitive, CtorSpec, InductiveSpec};

        const EDGE: u64 = 1 << 55;

        // The metadata reifier obtains the checked Int and Instant types
        // from the Instant constructor declaration. No filesystem is needed.
        let mut globals = GlobalEnv::new();
        let int = declare_primitive(
            &mut globals,
            vec![],
            Term::Type(Level::zero()),
            ken_kernel::env::PrimReduction::OpaqueType,
        )
        .unwrap();
        let instant = declare_inductive(&mut globals, |_| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![],
            level: Level::zero(),
            constructors: vec![CtorSpec {
                args: vec![Term::const_(int, vec![])],
                target_indices: vec![],
            }],
        })
        .unwrap();
        let mut fs = fs_ids();
        fs.metadata_instant_id = globals.inductive(instant).unwrap().constructors[0].id;
        let ids = console_ids();
        let mut store = EvalStore::without_checked_nat();
        for (value, expected) in [(EDGE, true), (EDGE - 1, false)] {
            let mut metadata = ken_host::FileMetadataV1::without_optional_fields(
                19,
                ken_host::FsNodeKindV1::File,
                2,
                3,
            );
            metadata.inode = Some(value);
            let result = super::reify_host_reply_v1(
                ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::FileMetadata(
                    metadata,
                )),
                None,
                None,
                &ken_host::CanonicalRequestV1::FsHandleMetadata,
                fs.private_fs_handle_metadata_id,
                &fs,
                &ids,
                &globals,
                None,
                &mut store,
            )
            .expect("reify the scripted handle reply");
            let payload = result_payload(&result, ids.ok_id);
            let EvalVal::Ctor { id, args, .. } = payload else {
                panic!("expected FileMetadata, got {payload:?}");
            };
            assert_eq!(*id, fs.mk_file_metadata_id);
            // A small number is an `Int`, never a `BigInt`.
            assert!(matches!(args[0], EvalVal::Int(19)), "{:?}", args[0]);
            let EvalVal::Ctor { id, args, .. } = &args[6] else {
                panic!("expected Option Int inode");
            };
            assert_eq!(*id, fs.some_id);
            let inode = &args[1];
            assert_eq!(eval_to_bigint(inode), Some(BigInt::from(value)));
            assert_eq!(
                prim_decide(
                    "eq_int",
                    &[inode.clone(), EvalVal::BigInt(BigInt::from(EDGE))],
                ),
                Some(expected),
            );
        }
    }

    fn assert_positioned_backend_failure<E: PositionedFailureIdentity>(
        label: &str,
        expected: impl FnOnce(&ConsoleIds) -> GlobalId,
    ) {
        with_positioned_write_fixture(
            label,
            |ids, fs, store, resources, revocation, file, buffer| {
                let mut backend = PositionedFailureBackend::<E>::default();
                let (request, reply) =
                    dispatch_positioned_write(&mut backend, resources, revocation, file, buffer, 0);
                assert_eq!(
                    backend.write_calls, 1,
                    "real synchronous backend is the producer"
                );
                let result = reify_host_reply_v1(
                    reply.outcome,
                    reply.resource_token,
                    None,
                    &request,
                    fs.private_fs_write_at_id,
                    fs,
                    ids,
                    store,
                )
                .expect("interpreter reifies the backend identity");
                expect_resource_host_io(&result, expected(ids), ids, fs);
            },
        );
    }

    /// Durable invariant (`PX8-ERRID-SCOPE` D4 / AC-1, AC-3, AC-5): the real
    /// synchronous positioned backend's named `Unsupported` refusal remains an
    /// error through interpreter reification.
    ///
    /// MEASURED: one backend visit returns the backend type's fixed identity
    /// and the reifier yields `ResourceHostIO Unsupported`. CLAIMED: PX8 reaches
    /// the synchronous unsupported arm without nonblocking input. THE GAP: the
    /// error must originate in `fs_resource_write_at`, not in a hand-built
    /// canonical outcome. This I/O identity uses neither allocation numbering.
    #[test]
    fn positioned_backend_unsupported_reifies_as_named_error() {
        assert_positioned_backend_failure::<UnsupportedPositionedFailure>(
            "px8-errid-unsupported",
            |ids| ids.unsupported_id,
        );
    }

    /// Durable invariant (`PX8-ERRID-SCOPE` D5 / AC-1, AC-3, AC-6): a stable
    /// named positioned host-I/O failure distinct from `Interrupted` remains an
    /// error through interpreter reification.
    ///
    /// MEASURED: one backend visit returns the backend type's fixed BrokenPipe
    /// identity and the reifier yields `ResourceHostIO BrokenPipe`. CLAIMED:
    /// the non-Interrupted host-I/O arm reaches independently. THE GAP: the
    /// error must originate in the real positioned backend seam and the locked
    /// constructor asserted here must differ from `Interrupted`. This I/O
    /// identity uses neither allocation numbering.
    #[test]
    fn positioned_backend_broken_pipe_reifies_distinct_from_interrupted() {
        assert_positioned_backend_failure::<BrokenPipePositionedFailure>(
            "px8-errid-broken-pipe",
            |ids| {
                assert_ne!(ids.brokenpipe_id, ids.interrupted_id);
                ids.brokenpipe_id
            },
        );
    }

    fn open_file<H: HostHandler>(
        path: &[u8],
        mode: EvalVal,
        capability: EvalVal,
        host: &mut H,
        resources: &mut ken_host::ResourceTableV1,
        revocation: &mut ken_host::RevocationDomain,
        fs: &FSIds,
        ids: &ConsoleIds,
        store: &mut EvalStore,
    ) -> ken_host::ResourceTokenV1 {
        let result = run_fs(
            fs.private_fs_open_id,
            &[
                EvalVal::Unknown,
                capability,
                EvalVal::Bytes(path.to_vec()),
                mode,
            ],
            host,
            resources,
            revocation,
            fs,
            ids,
            store,
        );
        expect_resource_token(&result, ids)
    }

    fn release_resource<H: HostHandler>(
        token: ken_host::ResourceTokenV1,
        host: &mut H,
        resources: &mut ken_host::ResourceTableV1,
        revocation: &mut ken_host::RevocationDomain,
        fs: &FSIds,
        ids: &ConsoleIds,
        store: &mut EvalStore,
    ) {
        let result = run_fs(
            fs.private_resource_release_id,
            &[
                EvalVal::Unknown,
                EvalVal::Unknown,
                EvalVal::ResourceToken(token),
            ],
            host,
            resources,
            revocation,
            fs,
            ids,
            store,
        );
        let _ = result_payload(&result, ids.ok_id);
    }

    fn rt_parity_root(label: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ken-rt-parity-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn rt_parity_short_read_reifies_remaining_and_request_budget() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("short-read");
        std::fs::write(root.join("short"), b"x").unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
        let file = open_file(
            b"short",
            read_mode,
            capability,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer_result = allocate_buffer(
            8,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer = expect_resource_token(&buffer_result, &ids);

        let result = run_fs(
            fs.private_fs_read_at_id,
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(file),
                EvalVal::Int(0),
                EvalVal::ResourceToken(buffer),
                EvalVal::Int(0),
                EvalVal::Int(4),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let payload = result_payload(&result, ids.ok_id);
        let EvalVal::Ctor {
            id: read_some_id,
            args: read_args,
            ..
        } = payload
        else {
            panic!("expected ReadSome, got {payload:?}")
        };
        assert_eq!(*read_some_id, fs.read_some_id);
        let EvalVal::Ctor {
            id: span_id,
            args: span_args,
            ..
        } = read_args.first().expect("ReadSome span")
        else {
            panic!("expected BufferSpan")
        };
        assert_eq!(*span_id, fs.private_buffer_span_id);
        // PX8-SPAN-PROV AC-5: BufferSpan is now [origin, start, budget]; the byte
        // budget moved from span_args[1] to span_args[2]. Effect-semantics (the
        // reified remaining/effective in count_args below) are unchanged.
        assert_eq!(nat_value(&span_args[2], &fs), 1);
        let EvalVal::Ctor {
            id: transfer_count_id,
            args: count_args,
            ..
        } = read_args.get(1).expect("ReadSome count")
        else {
            panic!("expected TransferCount")
        };
        assert_eq!(*transfer_count_id, fs.private_transfer_count_id);
        let transferred = 1 + nat_value(&count_args[0], &fs);
        let remaining = nat_value(&count_args[1], &fs);
        assert_eq!(transferred, 1);
        assert_eq!(remaining, 3);
        assert_eq!(transferred + remaining, 4);
        std::fs::remove_dir_all(root).unwrap();
    }

    // BUDGET-EFF AC-3, relocated here per the Architect ruling
    // (dec_1m6xdwjp2ttyn) — `remaining` is not observable from ken-host's
    // own `effect_v1` test module, so the oracle must live at a reification
    // seat. This is the interp seat; `rt_parity_native.rs` is the native one.
    //
    // The prior test above (`short_read_reifies_remaining_and_request_budget`)
    // does NOT discriminate this defect: its buffer (capacity 8) is larger
    // than the request (4), so `effective == requested` and raw-vs-effective
    // agree by coincidence. The two tests below force `effective < requested`
    // via a buffer capacity smaller than the request, which is the only way
    // to separate the spec-required bound from the pre-fix one.
    //
    // Per the ruling's own oracle-discipline note: capped-full ALONE is
    // satisfiable by the wrong shortcut `effective := count` (both diverge
    // from raw budget only because they happen to equal the count in the
    // full-buffer case). capped-short is the load-bearing pair member — it
    // is the only shape where `effective` and `count` differ, so it is the
    // only shape that can catch an implementation that quietly substitutes
    // one for the other.
    #[test]
    fn budget_eff_capped_full_read_reifies_effective_not_raw_remaining() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("budget-eff-capped-full-read");
        std::fs::write(root.join("source"), b"abcdefgh").unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
        let file = open_file(
            b"source",
            read_mode,
            capability,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        // capacity 4 < requested 8 -> effective = min(8, 4) = 4, and the file
        // has 8 bytes available so the read fills the buffer exactly: count
        // == effective == 4. Pre-fix, `remaining` was `requested - count`
        // = 8 - 4 = 4 (the buffer reads as having budget left while it is
        // completely full); post-fix it must be `effective - count` = 0.
        let buffer_result = allocate_buffer(
            4,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer = expect_resource_token(&buffer_result, &ids);

        let result = run_fs(
            fs.private_fs_read_at_id,
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(file),
                EvalVal::Int(0),
                EvalVal::ResourceToken(buffer),
                EvalVal::Int(0),
                EvalVal::Int(8),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let payload = result_payload(&result, ids.ok_id);
        let EvalVal::Ctor {
            id: read_some_id,
            args: read_args,
            ..
        } = payload
        else {
            panic!("expected ReadSome, got {payload:?}")
        };
        assert_eq!(*read_some_id, fs.read_some_id);
        let EvalVal::Ctor {
            id: span_id,
            args: span_args,
            ..
        } = read_args.first().expect("ReadSome span")
        else {
            panic!("expected BufferSpan")
        };
        assert_eq!(*span_id, fs.private_buffer_span_id);
        // PX8-SPAN-PROV AC-5: budget is span_args[2] now ([origin, start, budget]).
        assert_eq!(
            nat_value(&span_args[2], &fs),
            4,
            "span must be capacity-full"
        );
        let EvalVal::Ctor {
            id: transfer_count_id,
            args: count_args,
            ..
        } = read_args.get(1).expect("ReadSome count")
        else {
            panic!("expected TransferCount")
        };
        assert_eq!(*transfer_count_id, fs.private_transfer_count_id);
        let transferred = 1 + nat_value(&count_args[0], &fs);
        let remaining = nat_value(&count_args[1], &fs);
        assert_eq!(transferred, 4);
        assert_eq!(
            remaining, 0,
            "buffer is completely full; the spec-required remaining is 0, not requested(8) - count(4) = 4"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn budget_eff_capped_short_read_reifies_effective_not_raw_remaining() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("budget-eff-capped-short-read");
        // Only 2 bytes available, so the real read is short of BOTH the
        // capacity-4 buffer and the length-8 request: count = 2 < effective
        // (4) < requested (8). This is the discriminating shape the ruling
        // calls load-bearing -- effective and count differ, so a shortcut
        // that substitutes one for the other cannot pass both this test and
        // the capped-full test above.
        std::fs::write(root.join("source"), b"ab").unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
        let file = open_file(
            b"source",
            read_mode,
            capability,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer_result = allocate_buffer(
            4,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer = expect_resource_token(&buffer_result, &ids);

        let result = run_fs(
            fs.private_fs_read_at_id,
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(file),
                EvalVal::Int(0),
                EvalVal::ResourceToken(buffer),
                EvalVal::Int(0),
                EvalVal::Int(8),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let payload = result_payload(&result, ids.ok_id);
        let EvalVal::Ctor {
            id: read_some_id,
            args: read_args,
            ..
        } = payload
        else {
            panic!("expected ReadSome, got {payload:?}")
        };
        assert_eq!(*read_some_id, fs.read_some_id);
        let EvalVal::Ctor {
            id: transfer_count_id,
            args: count_args,
            ..
        } = read_args.get(1).expect("ReadSome count")
        else {
            panic!("expected TransferCount")
        };
        assert_eq!(*transfer_count_id, fs.private_transfer_count_id);
        let transferred = 1 + nat_value(&count_args[0], &fs);
        let remaining = nat_value(&count_args[1], &fs);
        assert_eq!(transferred, 2, "short file yields a short real read");
        assert_eq!(
            remaining, 2,
            "spec-required remaining is effective(4) - count(2) = 2, not requested(8) - count(2) = 6"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn budget_eff_capped_full_write_reifies_effective_not_raw_remaining() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("budget-eff-capped-full-write");
        // A buffer only carries real bytes through an actual `FsReadAt`
        // installing its window (`BufferFreeze` only reads back an already-
        // installed window; it does not populate one). So: read exactly
        // capacity(4) bytes from a source file into the buffer first, then
        // write it out with a request length larger than the buffer.
        std::fs::write(root.join("source"), b"abcdefgh").unwrap();
        std::fs::write(root.join("target"), Vec::new()).unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
        let source_file = open_file(
            b"source",
            read_mode,
            capability.clone(),
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let create_keep = make_ctor(fs.create_or_keep_id, vec![], &mut store);
        let write_mode = make_ctor(fs.resource_write_create_id, vec![create_keep], &mut store);
        let file = open_file(
            b"target",
            write_mode,
            capability,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer_result = allocate_buffer(
            4,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer = expect_resource_token(&buffer_result, &ids);
        let fill = run_fs(
            fs.private_fs_read_at_id,
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(source_file),
                EvalVal::Int(0),
                EvalVal::ResourceToken(buffer),
                EvalVal::Int(0),
                EvalVal::Int(4),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let _ = result_payload(&fill, ids.ok_id);

        // capacity 4 < requested 8; the buffer's whole window (4 bytes, just
        // installed) is available to write -- count == effective == 4,
        // buffer completely full. Same defect shape as the read side:
        // pre-fix `remaining` was `requested - count` = 4, not 0.
        let result = run_fs(
            fs.private_fs_write_at_id,
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(file),
                EvalVal::Int(0),
                EvalVal::ResourceToken(buffer),
                EvalVal::Int(0),
                EvalVal::Int(8),
                // PX8-SPAN-PROV AC-5: PrivateFsWriteAt now carries a trailing
                // span_origin acquisition token. Own-buffer write: origin ==
                // target buffer, so provenance admits and the write proceeds.
                EvalVal::ResourceToken(buffer),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let payload = result_payload(&result, ids.ok_id);
        let EvalVal::Ctor {
            id: wrote_id,
            args: wrote_args,
            ..
        } = payload
        else {
            panic!("expected Wrote, got {payload:?}")
        };
        assert_eq!(*wrote_id, fs.wrote_id);
        let EvalVal::Ctor {
            id: transfer_count_id,
            args: count_args,
            ..
        } = wrote_args.first().expect("Wrote count")
        else {
            panic!("expected TransferCount")
        };
        assert_eq!(*transfer_count_id, fs.private_transfer_count_id);
        let transferred = 1 + nat_value(&count_args[0], &fs);
        let remaining = nat_value(&count_args[1], &fs);
        assert_eq!(transferred, 4);
        assert_eq!(
            remaining, 0,
            "buffer is completely full; the spec-required remaining is 0, not requested(8) - count(4) = 4"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn px8_wrote_component_short_write_reifies_effective_remaining() {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("px8-wrote-component-short");
        std::fs::write(root.join("source"), b"abcdefgh").unwrap();
        std::fs::write(root.join("target"), Vec::new()).unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
        let source_file = open_file(
            b"source",
            read_mode,
            capability.clone(),
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let create_keep = make_ctor(fs.create_or_keep_id, vec![], &mut store);
        let write_mode = make_ctor(fs.resource_write_create_id, vec![create_keep], &mut store);
        let file = open_file(
            b"target",
            write_mode,
            capability,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer_result = allocate_buffer(
            4,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let buffer = expect_resource_token(&buffer_result, &ids);
        let fill = run_fs(
            fs.private_fs_read_at_id,
            &[
                EvalVal::Unknown,
                EvalVal::ResourceToken(source_file),
                EvalVal::Int(0),
                EvalVal::ResourceToken(buffer),
                EvalVal::Int(0),
                EvalVal::Int(4),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        let _ = result_payload(&fill, ids.ok_id);

        let request = ken_host::CanonicalRequestV1::FsWriteAt {
            file_offset: 0,
            buffer_start: 0,
            length: 8,
        };
        let mut backend = ShortWriteBackend::default();
        let reply = ken_host::dispatch_host_op_v1(
            &mut backend,
            &ken_host::CapabilityTableV1::default(),
            &revocation,
            &mut resources,
            ken_host::HostOpV1::FsWriteAt,
            None,
            ken_host::ResourceInputsV1::FileBufferSpan {
                file,
                target_buffer: buffer,
                span_origin: buffer,
            },
            &request,
        )
        .expect("real dispatcher admits the component short write");
        assert_eq!(backend.write_calls, 1);
        assert_px8_progress_vocabulary(&reply.outcome);
        let result = reify_host_reply_v1(
            reply.outcome,
            reply.resource_token,
            None,
            &request,
            fs.op_write_file_id,
            &fs,
            &ids,
            &mut store,
        )
        .expect("real interpreter reifier accepts the dispatched Wrote");
        let payload = result_payload(&result, ids.ok_id);
        let EvalVal::Ctor {
            id: wrote_id,
            args: wrote_args,
            ..
        } = payload
        else {
            panic!("expected Wrote, got {payload:?}")
        };
        assert_eq!(*wrote_id, fs.wrote_id);
        let EvalVal::Ctor {
            id: transfer_count_id,
            args: count_args,
            ..
        } = wrote_args.first().expect("Wrote count")
        else {
            panic!("expected TransferCount")
        };
        assert_eq!(*transfer_count_id, fs.private_transfer_count_id);
        let transferred = 1 + nat_value(&count_args[0], &fs);
        let remaining = nat_value(&count_args[1], &fs);
        assert_eq!(transferred, 2);
        assert_eq!(
            remaining, 2,
            "§38.1.7.2 requires effective(4) - count(2) = 2"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    fn with_host_width_fixture(
        label: &str,
        test: impl FnOnce(
            &ConsoleIds,
            &FSIds,
            &mut EvalStore,
            &mut PosixHost,
            &mut ken_host::ResourceTableV1,
            &mut ken_host::RevocationDomain,
            EvalVal,
            EvalVal,
        ),
    ) {
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root(label);
        std::fs::write(root.join("source"), b"abcd").unwrap();
        std::fs::write(root.join("target"), Vec::new()).unwrap();
        let mut host = PosixHost::new_at(&root);
        let read_cap = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let full_cap = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        test(
            &ids,
            &fs,
            &mut store,
            &mut host,
            &mut resources,
            &mut revocation,
            read_cap,
            full_cap,
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    // RT-PARITY pre-fix flip status, measured against `origin/main` production
    // with these tests spliced in. Which cases discriminate the defect is not
    // uniform, and the difference is intrinsic rather than a test weakness:
    //
    // * FLIPS (fails pre-fix): the short-read budget case; the `BufferAllocate`
    //   single fault, whose pre-fix sentinel `0` is a *lawful* capacity and so
    //   surfaced `BufferLimit`; and all three overlapping-fault cases, where
    //   `Closed`/`RightNotHeld` won the race into dispatch.
    // * DOES NOT FLIP (passes pre-fix and post-fix): the `FsReadAt`,
    //   `FsWriteAt` and `BufferFreeze` *single-fault* cases. Their pre-fix
    //   sentinel is `u64::MAX`, and shared dispatch rejects `u64::MAX` with the
    //   very same `InvalidOffset`/`InvalidBounds` the repair now produces. No
    //   single-fault input can separate the two implementations for these
    //   consumers, so these three are exact-variant *regression pins*, not
    //   discriminating nets -- the overlapping-fault cases are what carry the
    //   proof for them. Recorded so they are never cited as flip evidence.
    #[test]
    fn rt_parity_buffer_allocate_rejects_malformed_capacity_exactly() {
        with_host_width_fixture(
            "allocate",
            |ids, fs, mut store, host, mut resources, revocation, _, _| {
                let malformed_allocate = allocate_buffer(
                    -1,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                expect_resource_error(&malformed_allocate, fs.invalid_bounds_id, &ids);
            },
        );
    }

    #[test]
    fn rt_parity_fs_read_at_rejects_malformed_offset_exactly() {
        with_host_width_fixture(
            "read",
            |ids, fs, mut store, host, mut resources, revocation, read_cap, _| {
                let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
                let read_file = open_file(
                    b"source",
                    read_mode,
                    read_cap,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer_result = allocate_buffer(
                    8,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer = expect_resource_token(&buffer_result, &ids);
                let result = run_fs(
                    fs.private_fs_read_at_id,
                    &[
                        EvalVal::Unknown,
                        EvalVal::ResourceToken(read_file),
                        EvalVal::Int(-1),
                        EvalVal::ResourceToken(buffer),
                        EvalVal::Int(0),
                        EvalVal::Int(1),
                    ],
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                expect_resource_error(&result, fs.invalid_offset_id, &ids);
            },
        );
    }

    #[test]
    fn rt_parity_fs_write_at_rejects_malformed_offset_exactly() {
        with_host_width_fixture(
            "write",
            |ids, fs, mut store, host, mut resources, revocation, _, full_cap| {
                let create_keep = make_ctor(fs.create_or_keep_id, vec![], &mut store);
                let write_mode =
                    make_ctor(fs.resource_write_create_id, vec![create_keep], &mut store);
                let write_file = open_file(
                    b"target",
                    write_mode,
                    full_cap,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer_result = allocate_buffer(
                    8,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer = expect_resource_token(&buffer_result, &ids);
                let result = run_fs(
                    fs.private_fs_write_at_id,
                    &[
                        EvalVal::Unknown,
                        EvalVal::ResourceToken(write_file),
                        EvalVal::Int(-1),
                        EvalVal::ResourceToken(buffer),
                        EvalVal::Int(0),
                        EvalVal::Int(1),
                    ],
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                expect_resource_error(&result, fs.invalid_offset_id, &ids);
            },
        );
    }

    #[test]
    fn rt_parity_buffer_freeze_rejects_malformed_bounds_exactly() {
        with_host_width_fixture(
            "freeze",
            |ids, fs, mut store, host, mut resources, revocation, _, _| {
                let buffer_result = allocate_buffer(
                    8,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer = expect_resource_token(&buffer_result, &ids);
                let result = run_fs(
                    fs.private_buffer_freeze_id,
                    &[
                        EvalVal::Unknown,
                        EvalVal::ResourceToken(buffer),
                        EvalVal::Int(-1),
                        EvalVal::Int(1),
                    ],
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                expect_resource_error(&result, fs.invalid_bounds_id, &ids);
            },
        );
    }

    #[test]
    fn rt_parity_malformed_read_offset_precedes_closed_resource() {
        with_host_width_fixture(
            "read-closed",
            |ids, fs, mut store, host, mut resources, revocation, read_cap, _| {
                let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
                let read_file = open_file(
                    b"source",
                    read_mode,
                    read_cap,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer_result = allocate_buffer(
                    8,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer = expect_resource_token(&buffer_result, &ids);
                release_resource(
                    read_file,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let read_closed_overlap = run_fs(
                    fs.private_fs_read_at_id,
                    &[
                        EvalVal::Unknown,
                        EvalVal::ResourceToken(read_file),
                        EvalVal::Int(-1),
                        EvalVal::ResourceToken(buffer),
                        EvalVal::Int(0),
                        EvalVal::Int(1),
                    ],
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                expect_resource_error(&read_closed_overlap, fs.invalid_offset_id, &ids);
            },
        );
    }

    #[test]
    fn rt_parity_malformed_write_offset_precedes_missing_right() {
        with_host_width_fixture(
            "write-right",
            |ids, fs, mut store, host, mut resources, revocation, read_cap, _| {
                let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);
                let read_only_file = open_file(
                    b"source",
                    read_mode,
                    read_cap,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer_result = allocate_buffer(
                    8,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer = expect_resource_token(&buffer_result, &ids);
                let write_right_overlap = run_fs(
                    fs.private_fs_write_at_id,
                    &[
                        EvalVal::Unknown,
                        EvalVal::ResourceToken(read_only_file),
                        EvalVal::Int(-1),
                        EvalVal::ResourceToken(buffer),
                        EvalVal::Int(0),
                        EvalVal::Int(1),
                    ],
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                expect_resource_error(&write_right_overlap, fs.invalid_offset_id, &ids);
            },
        );
    }

    #[test]
    fn rt_parity_malformed_freeze_bounds_precede_closed_resource() {
        with_host_width_fixture(
            "freeze-closed",
            |ids, fs, mut store, host, mut resources, revocation, _, _| {
                let buffer_result = allocate_buffer(
                    8,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let buffer = expect_resource_token(&buffer_result, &ids);
                release_resource(
                    buffer,
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                let freeze_closed_overlap = run_fs(
                    fs.private_buffer_freeze_id,
                    &[
                        EvalVal::Unknown,
                        EvalVal::ResourceToken(buffer),
                        EvalVal::Int(-1),
                        EvalVal::Int(1),
                    ],
                    &mut *host,
                    &mut resources,
                    revocation,
                    &fs,
                    &ids,
                    &mut store,
                );
                expect_resource_error(&freeze_closed_overlap, fs.invalid_bounds_id, &ids);
            },
        );
    }

    #[test]
    fn actual_raw_requests_survive_descriptor_collision() {
        let mut host = CaptureHost::new(Vec::new());
        host.insert_file(b"dir/x".to_vec(), b"payload".to_vec());
        let cap = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let mut recorder = EffectTraceRecorder::default();

        dispatch_read(b"dir/./x", cap.clone(), &mut host, Some(&mut recorder))
            .expect("read operation")
            .expect("first read reifies");
        dispatch_read(b"dir/x", cap, &mut host, Some(&mut recorder))
            .expect("read operation")
            .expect("second read reifies");

        assert_eq!(recorder.events.len(), 2);
        assert!(recorder.events.iter().all(|event| {
            event
                .capability
                .as_ref()
                .map(|identity| identity.0.as_str())
                == Some(ken_host::PROGRAM_CAPS_FS_TRACE_IDENTITY_V1)
        }));
        assert_eq!(recorder.events[0].sequence, 0);
        assert_eq!(recorder.events[1].sequence, 1);
        assert_eq!(
            recorder.events[0].request,
            ken_host::CanonicalRequestV1::FsReadFile {
                path: b"dir/./x".to_vec()
            }
        );
        assert_eq!(
            recorder.events[1].request,
            ken_host::CanonicalRequestV1::FsReadFile {
                path: b"dir/x".to_vec()
            }
        );
        assert_eq!(host.fs_trace().len(), 2, "both requests reach one node");
    }

    #[test]
    fn malformed_capability_identity_and_error_come_from_reply() {
        let mut host = CaptureHost::new(Vec::new());
        host.insert_file(b"x".to_vec(), b"payload".to_vec());
        let mut recorder = EffectTraceRecorder::default();

        dispatch_read(b"x", EvalVal::Int(7), &mut host, Some(&mut recorder))
            .expect("read operation")
            .expect("denial reifies as Ken Err");

        let [event] = recorder.events.as_slice() else {
            panic!("one denied dispatch must emit exactly one event")
        };
        assert_eq!(event.capability, None);
        assert!(matches!(
            &event.outcome,
            ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::File(
                ken_host::FileErrorIdentityV1 {
                    cause: ken_host::FileErrorCauseV1::Capability(
                        ken_host::CapabilityDeniedV1::MalformedCapability
                    ),
                    ..
                }
            ))
        ));
        assert!(
            host.fs_trace().is_empty(),
            "denial precedes every host leaf"
        );
        assert_eq!(host.fs_denials(), &[CapabilityDenied::MalformedCapability]);
    }

    #[test]
    fn recording_is_behaviorally_inert() {
        let mut plain = CaptureHost::new(Vec::new());
        let mut observed = CaptureHost::new(Vec::new());
        plain.insert_file(b"dir/x".to_vec(), b"payload".to_vec());
        observed.insert_file(b"dir/x".to_vec(), b"payload".to_vec());
        let plain_cap = EvalVal::Cap(plain.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let observed_cap = EvalVal::Cap(observed.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let mut recorder = EffectTraceRecorder::default();

        let plain_result = dispatch_read(b"dir/./x", plain_cap, &mut plain, None);
        let observed_result =
            dispatch_read(b"dir/./x", observed_cap, &mut observed, Some(&mut recorder));

        assert_eq!(plain_result, observed_result);
        assert_eq!(plain.fs_trace(), observed.fs_trace());
        assert_eq!(plain.fs_nodes(), observed.fs_nodes());
        assert_eq!(plain.fs_denials(), observed.fs_denials());
        assert_eq!(recorder.events.len(), 1);
    }

    fn abi_s3_clock_ids() -> ClockIds {
        ClockIds {
            wall_now_id: GlobalId(400),
            mkinstant_id: GlobalId(401),
            monotonic_now_id: GlobalId(402),
            sleep_until_id: GlobalId(403),
            mk_monotonic_instant_id: GlobalId(404),
            mk_deadline_id: GlobalId(405),
            random_bytes_id: GlobalId(406),
        }
    }

    /// ABI-S3 AC-2. A test that only reads the monotonic clock passes whether
    /// or not D1 was honoured, so the observation here is differential: the
    /// wall clock is scripted to step BACKWARDS while the monotonic source
    /// advances, and the wall-clock step is asserted first as a positive
    /// control. Without that control a green monotonic result would be
    /// vacuous -- it would equally mean the harness cannot perturb the wall
    /// clock at all.
    #[test]
    fn ac2_monotonic_readings_survive_a_wall_clock_step_backwards() {
        let ids = console_ids();
        let clock = abi_s3_clock_ids();
        let mut host = CaptureHost::new(Vec::new());
        let mut store = EvalStore::without_checked_nat();
        let mut resources = ken_host::ResourceTableV1::default();

        host.set_clock_script([3_000, 1_000]);
        host.set_monotonic_script([10, 20]);

        let mut read = |operation, request| {
            ambient_dispatch(
                operation,
                request,
                &mut host,
                &mut resources,
                &ids,
                Some(&clock),
                None,
                &mut store,
                None,
            )
            .expect("clock reifies")
        };

        let wall_first = read(
            ken_host::HostOpV1::ClockWallNow,
            ken_host::CanonicalRequestV1::ClockWallNow,
        );
        let wall_second = read(
            ken_host::HostOpV1::ClockWallNow,
            ken_host::CanonicalRequestV1::ClockWallNow,
        );
        let monotonic_first = read(
            ken_host::HostOpV1::ClockMonotonicNow,
            ken_host::CanonicalRequestV1::ClockMonotonicNow,
        );
        let monotonic_second = read(
            ken_host::HostOpV1::ClockMonotonicNow,
            ken_host::CanonicalRequestV1::ClockMonotonicNow,
        );

        let nanoseconds = |value: &EvalVal| -> BigInt {
            let EvalVal::Ctor { args, .. } = value else {
                panic!("clock reply is a constructor");
            };
            eval_to_bigint(args.first().expect("clock reply carries a reading"))
                .expect("clock reading is an integer")
        };
        let constructor = |value: &EvalVal| -> GlobalId {
            let EvalVal::Ctor { id, .. } = value else {
                panic!("clock reply is a constructor");
            };
            *id
        };

        // POSITIVE CONTROL: the probe must actually observe the wall clock
        // moving backwards, or the monotonic assertion below proves nothing.
        assert!(
            nanoseconds(&wall_second) < nanoseconds(&wall_first),
            "positive control failed: the harness could not step the wall clock backwards, \
             so the monotonic result is vacuous"
        );

        // The property under test: the same perturbation leaves monotonic
        // readings non-decreasing.
        assert!(nanoseconds(&monotonic_second) >= nanoseconds(&monotonic_first));

        // D1 at the type layer: the two clocks do not merely differ in value,
        // they reify to DIFFERENT constructors, so a wall reading cannot be
        // substituted where a monotonic one is required.
        assert_eq!(constructor(&wall_first), clock.mkinstant_id);
        assert_eq!(constructor(&monotonic_first), clock.mk_monotonic_instant_id);
        assert_ne!(constructor(&wall_first), constructor(&monotonic_first));
    }

    /// ABI-S3 AC-3. The deadline is a value, demonstrated by use rather than
    /// by showing a field exists: a caller passes one, and the host observes
    /// exactly that value. The second half is the discriminator -- a different
    /// deadline must produce a different observation, otherwise the assertion
    /// would hold for a host that ignored the argument entirely.
    #[test]
    fn ac3_the_deadline_a_caller_passes_is_the_deadline_honoured() {
        let ids = console_ids();
        let clock = abi_s3_clock_ids();
        let mut store = EvalStore::without_checked_nat();

        let mut sleep_with = |deadline: u64| -> Vec<ClockTrace> {
            let mut host = CaptureHost::new(Vec::new());
            let mut resources = ken_host::ResourceTableV1::default();
            ambient_dispatch(
                ken_host::HostOpV1::ClockSleepUntil,
                ken_host::CanonicalRequestV1::ClockSleepUntil { deadline },
                &mut host,
                &mut resources,
                &ids,
                Some(&clock),
                None,
                &mut store,
                None,
            )
            .expect("sleep reifies");
            host.clock_trace().to_vec()
        };

        assert_eq!(
            sleep_with(4_242),
            vec![ClockTrace::SleepUntil {
                deadline: BigInt::from(4_242),
            }]
        );
        // Discriminator: the observation tracks the argument.
        assert_ne!(sleep_with(4_242), sleep_with(9_999));
    }

    /// Pin the upper edge without executing an admitted centuries-long sleep.
    #[test]
    fn sleep_deadline_decoder_distinguishes_u64_max_from_its_successor() {
        let clock = abi_s3_clock_ids();
        let deadline = |value| EvalVal::Ctor {
            id: clock.mk_deadline_id,
            args: Fields::new(vec![EvalVal::Ctor {
                id: clock.mk_monotonic_instant_id,
                args: Fields::new(vec![bigint_to_int_val(value)]),
            }]),
        };
        let max = BigInt::from(u64::MAX);
        assert_eq!(
            decode_deadline(&deadline(max.clone()), &clock),
            Some(u64::MAX)
        );
        assert_eq!(decode_deadline(&deadline(max + 1), &clock), None);
    }

    /// ABI-S3 AC-3b at the DECODE boundary — a `Deadline` carrying a second
    /// argument is refused, not silently truncated.
    ///
    /// This is the arm `runtime-qa` found open on `c7ffb0d7`. The host-side
    /// triad inspects the canonical request, the wire image, and the C record;
    /// all three sit DOWNSTREAM of this decode. Reading `args.first()` here
    /// would discard a cancellation/status/token argument before any of them
    /// could observe it, so a surface
    /// `MkDeadline MonotonicInstant <cancellation>` would keep the forbidden
    /// surface while every downstream control stayed green.
    ///
    /// MEASURED: `decode_deadline` and `decode_clock_request` return `None` for
    /// any arity other than exactly one, at every level.
    /// CLAIMED: an extra field on the Deadline surface cannot reach the ABI.
    /// THE GAP: refusal is only evidence if the same decoder ACCEPTS the
    /// well-formed shape — otherwise a decoder that rejects everything would
    /// pass. Each rejection below is paired with its acceptance.
    #[test]
    fn ac3b_the_deadline_decoder_refuses_a_second_argument() {
        let clock = abi_s3_clock_ids();
        let ctor = |id: GlobalId, args: Vec<EvalVal>| EvalVal::Ctor {
            id,
            args: Fields::new(args),
        };
        let instant = |args: Vec<EvalVal>| ctor(clock.mk_monotonic_instant_id, args);
        let cancellation = EvalVal::Int(1);

        // POSITIVE CONTROL — the well-formed shape decodes.
        assert_eq!(
            decode_deadline(
                &ctor(clock.mk_deadline_id, vec![instant(vec![EvalVal::Int(77)])]),
                &clock
            ),
            Some(77)
        );

        // A second argument on MkDeadline is REFUSED, not truncated to the
        // first. This is the cancellation surface D2 forbids.
        assert_eq!(
            decode_deadline(
                &ctor(
                    clock.mk_deadline_id,
                    vec![instant(vec![EvalVal::Int(77)]), cancellation.clone()],
                ),
                &clock
            ),
            None,
            "a Deadline carrying a second field must be refused, not silently \
             truncated to its first argument"
        );

        // ...and at the inner level too.
        assert_eq!(
            decode_deadline(
                &ctor(
                    clock.mk_deadline_id,
                    vec![instant(vec![EvalVal::Int(77), cancellation.clone()])],
                ),
                &clock
            ),
            None,
            "a MonotonicInstant carrying a second field must be refused"
        );

        // Zero arguments fail closed as well, at both levels.
        assert_eq!(
            decode_deadline(&ctor(clock.mk_deadline_id, vec![]), &clock),
            None
        );
        assert_eq!(
            decode_deadline(&ctor(clock.mk_deadline_id, vec![instant(vec![])]), &clock),
            None
        );

        // The same closure holds one layer up, where the surface operation is
        // decoded: a SleepUntil carrying an extra operand is not an operation.
        let good = ctor(clock.mk_deadline_id, vec![instant(vec![EvalVal::Int(5)])]);
        // POSITIVE CONTROL — one operand decodes to the sleep request.
        assert!(matches!(
            decode_clock_request(clock.sleep_until_id, &[good.clone()], &clock),
            Some((
                ken_host::HostOpV1::ClockSleepUntil,
                ken_host::CanonicalRequestV1::ClockSleepUntil { deadline: 5 },
            ))
        ));
        assert!(
            decode_clock_request(clock.sleep_until_id, &[good, cancellation.clone()], &clock)
                .is_none(),
            "a SleepUntil carrying a second operand must not decode"
        );

        // And for the entropy operation, closing the same class rather than
        // only the instance the block named.
        assert!(matches!(
            decode_clock_request(clock.random_bytes_id, &[EvalVal::Int(8)], &clock),
            Some((ken_host::HostOpV1::EntropyRandomBytes, _))
        ));
        assert!(decode_clock_request(
            clock.random_bytes_id,
            &[EvalVal::Int(8), cancellation],
            &clock
        )
        .is_none());
    }

    /// ABI-S3 D1 at the decode boundary. `ClockSleepUntil` consumes an
    /// absolute MONOTONIC deadline; a wall-clock `Instant` must not be
    /// readable as one. The positive control is the adjacent assertion that a
    /// real `Deadline` does decode -- without it this negative check would
    /// pass for a decoder that rejected everything.
    #[test]
    fn d1_a_wall_instant_is_not_decodable_as_a_monotonic_deadline() {
        let clock = abi_s3_clock_ids();
        let reading = |id: GlobalId, inner: GlobalId| EvalVal::Ctor {
            id,
            args: Fields::new(vec![EvalVal::Ctor {
                id: inner,
                args: Fields::new(vec![EvalVal::Int(77)]),
            }]),
        };

        // POSITIVE CONTROL: a genuine Deadline decodes.
        assert_eq!(
            decode_deadline(
                &reading(clock.mk_deadline_id, clock.mk_monotonic_instant_id),
                &clock
            ),
            Some(77)
        );

        // A wall-clock Instant wrapped as if it were a deadline is refused.
        assert_eq!(
            decode_deadline(&reading(clock.mk_deadline_id, clock.mkinstant_id), &clock),
            None
        );
        // And a bare Instant is refused outright.
        assert_eq!(
            decode_deadline(&reading(clock.mkinstant_id, clock.mkinstant_id), &clock),
            None
        );
    }

    #[test]
    fn ambient_dispatches_append_canonical_events_in_order() {
        let ids = console_ids();
        let clock = ClockIds {
            wall_now_id: GlobalId(400),
            mkinstant_id: GlobalId(401),
            monotonic_now_id: GlobalId(402),
            sleep_until_id: GlobalId(403),
            mk_monotonic_instant_id: GlobalId(404),
            mk_deadline_id: GlobalId(405),
            random_bytes_id: GlobalId(406),
        };
        let mut host = CaptureHost::new(Vec::new());
        host.set_fixed_clock(17);
        let mut store = EvalStore::without_checked_nat();
        let mut recorder = EffectTraceRecorder::default();
        let mut resources = ken_host::ResourceTableV1::default();

        ambient_dispatch(
            ken_host::HostOpV1::ConsoleWrite,
            ken_host::CanonicalRequestV1::ConsoleWrite {
                stream: ken_host::ConsoleStreamV1::Stdout,
                bytes: b"out".to_vec(),
            },
            &mut host,
            &mut resources,
            &ids,
            Some(&clock),
            None,
            &mut store,
            Some(&mut recorder),
        )
        .expect("write reifies");
        ambient_dispatch(
            ken_host::HostOpV1::ClockWallNow,
            ken_host::CanonicalRequestV1::ClockWallNow,
            &mut host,
            &mut resources,
            &ids,
            Some(&clock),
            None,
            &mut store,
            Some(&mut recorder),
        )
        .expect("clock reifies");

        assert_eq!(
            recorder
                .events
                .iter()
                .map(|event| (event.sequence, event.operation))
                .collect::<Vec<_>>(),
            vec![
                (0, ken_host::HostOpV1::ConsoleWrite),
                (1, ken_host::HostOpV1::ClockWallNow),
            ]
        );
        assert_eq!(host.stdout(), b"out");
        assert!(recorder
            .events
            .iter()
            .all(|event| event.capability.is_none()));
        assert!(recorder
            .events
            .iter()
            .all(|event| event.resource_bindings.is_empty()));
    }

    #[test]
    fn producer_returns_the_imported_observation() {
        let ids = console_ids();
        let success_id = GlobalId(500);
        let failure_id = GlobalId(501);
        let tree = EvalVal::Ctor {
            id: ids.ret_id,
            args: Fields::new(vec![EvalVal::Ctor {
                id: success_id,
                args: Fields::new(Vec::new()),
            }]),
        };
        let mut host = CaptureHost::new(Vec::new());
        let mut store = EvalStore::without_checked_nat();
        let observation = run_io_effect_observation(
            tree,
            &mut host,
            &ids,
            None,
            None,
            None,
            &GlobalEnv::new(),
            &mut store,
            success_id,
            failure_id,
        );

        assert_eq!(
            observation,
            ken_host::EffectObservation {
                stdout: Vec::new(),
                stderr: Vec::new(),
                filesystem_delta: Vec::new(),
                terminal_error: None,
                effect_trace: Vec::new(),
                terminal_exit: ken_host::TerminalExitClass::NormalReturn,
                exit_status: 0,
            }
        );
    }

    #[test]
    fn route_classifies_all_terminal_arms() {
        let ids = console_ids();
        let success_id = GlobalId(500);
        let failure_id = GlobalId(501);
        let returned = |value| EvalVal::Ctor {
            id: ids.ret_id,
            args: Fields::new(vec![value]),
        };
        let success = returned(EvalVal::Ctor {
            id: success_id,
            args: Fields::new(Vec::new()),
        });
        let failure = returned(EvalVal::Ctor {
            id: failure_id,
            args: Fields::new(vec![EvalVal::Int(7)]),
        });

        for (tree, expected) in [
            (success, ken_host::TerminalExitClass::NormalReturn),
            (failure, ken_host::TerminalExitClass::ReturnedError),
            (EvalVal::Int(9), ken_host::TerminalExitClass::ControlledTrap),
        ] {
            let mut host = CaptureHost::new(Vec::new());
            let mut store = EvalStore::without_checked_nat();
            let observation = run_io_effect_observation(
                tree,
                &mut host,
                &ids,
                None,
                None,
                None,
                &GlobalEnv::new(),
                &mut store,
                success_id,
                failure_id,
            );
            assert_eq!(observation.terminal_exit, expected);
        }
    }

    #[test]
    fn resource_inserted_by_one_dispatch_call_stays_visible_across_later_dispatch_calls() {
        // Real behavioral proof that `fs_dispatch` is threaded ONE shared
        // `ResourceTableV1` across separate dispatch invocations rather than
        // minting a fresh `ResourceTableV1::default()` per call (which would
        // silently drop every resource an earlier call in the same
        // interpreter invocation had inserted). Three sequential calls all
        // share the same `&mut resources` binding; if `fs_dispatch`
        // internally shadowed its `resources` parameter with its own table,
        // call 2 could not find the token call 1 minted (a different,
        // "unknown resource" error), and call 3 would not see the specific
        // "already released" rejection this pins.
        let ids = console_ids();
        let fs = fs_ids();
        let mut store = EvalStore::without_checked_nat();
        let root = rt_parity_root("shared-table");
        std::fs::write(root.join("source"), b"abcd").unwrap();
        let mut host = PosixHost::new_at(&root);
        let capability = EvalVal::Cap(host.mint_fs_cap(capabilities::AUTH_READ_ONLY));
        let mut resources = ken_host::ResourceTableV1::default();
        let mut revocation = ken_host::RevocationDomain::default();
        let read_mode = make_ctor(fs.resource_read_id, vec![], &mut store);

        // Call 1: insert a resource into `resources`.
        let file = open_file(
            b"source",
            read_mode,
            capability,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );

        // Call 2: a SEPARATE dispatch call releasing the token call 1 minted.
        release_resource(
            file,
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );

        // Call 3: reusing the now-retired token only pins the exact
        // already-closed identity (not just any error) if calls 1-3 all
        // consulted the same table.
        let reused = run_fs(
            fs.private_resource_release_id,
            &[
                EvalVal::Unknown,
                EvalVal::Unknown,
                EvalVal::ResourceToken(file),
            ],
            &mut host,
            &mut resources,
            &mut revocation,
            &fs,
            &ids,
            &mut store,
        );
        expect_resource_error(&reused, fs.closed_id, &ids);

        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod capacity_tests {
    use super::*;
    use ken_kernel::term::GlobalId;

    #[test]
    fn immediate_and_refused_publications_do_not_intern() {
        let mut store = EvalStore::with_capacity_limit(0);
        let before = store.stats();
        assert_eq!(store.publish(&EvalVal::Int(1)), Publication::Immediate);
        assert_eq!(store.publish(&EvalVal::Unknown), Publication::Refused);
        assert_eq!(store.publish(&EvalVal::Neutral), Publication::Refused);
        assert_eq!(
            store.publish(&EvalVal::TypeUniverse(Level::zero())),
            Publication::Refused
        );
        assert_eq!(store.stats().total_interns, before.total_interns);
        assert_eq!(store.take_capacity_error(), None);
    }

    // conformance: runtime/capacity/loud-at-limit-raises-not-silent (interp layer)
    // The store's CapacityExhausted must be returned and recorded (44 §2).
    #[test]
    fn interp_loud_capacity_error_not_silent() {
        let mut store = EvalStore::with_capacity_limit(2);
        // Two distinct compound values fill the store.
        let v1 = EvalVal::Ctor {
            id: GlobalId(1),
            args: Fields::new(vec![EvalVal::Int(1)]),
        };
        let v2 = EvalVal::Ctor {
            id: GlobalId(1),
            args: Fields::new(vec![EvalVal::Int(2)]),
        };
        assert!(matches!(store.publish(&v1), Publication::Slot(_)));
        assert!(matches!(store.publish(&v2), Publication::Slot(_)));
        assert!(
            store.capacity_error.is_none(),
            "no error expected before limit"
        );

        // Third distinct value hits the limit.
        let v3 = EvalVal::Ctor {
            id: GlobalId(1),
            args: Fields::new(vec![EvalVal::Int(3)]),
        };
        assert_eq!(
            store.publish(&v3),
            Publication::CapacityExhausted {
                limit: 2,
                current: 2,
            }
        );
        assert_eq!(store.take_capacity_error(), Some((2, 2)));
    }

    // conformance: runtime/capacity/at-limit-repeat-does-not-trip (interp layer)
    // A repeat must publish to its existing slot even at the limit —
    // the dedup path short-circuits before the limit check (44 §2, §6).
    #[test]
    fn interp_at_limit_repeat_does_not_trip() {
        let mut store = EvalStore::with_capacity_limit(2);
        let v1 = EvalVal::Ctor {
            id: GlobalId(1),
            args: Fields::new(vec![EvalVal::Int(1)]),
        };
        let v2 = EvalVal::Ctor {
            id: GlobalId(1),
            args: Fields::new(vec![EvalVal::Int(2)]),
        };
        let first = store.publish(&v1);
        assert!(matches!(first, Publication::Slot(_)));
        assert!(matches!(store.publish(&v2), Publication::Slot(_)));
        // At limit: publishing an existing value must NOT trigger capacity error.
        assert_eq!(store.publish(&v1), first);
        assert!(
            store.capacity_error.is_none(),
            "repeat must not trip CapacityExhausted (44 §6 fixed-point partner)"
        );
    }
}

// ── F1 bignum conformance tests (`conformance/surface/numbers/seed-f1-bignum-int.md`) ──
//
// AC3 (store round-trip) inspects the private `to_rt` conversion, so these
// live here rather than in an external `tests/` file (which can only see the
// `pub` surface). AC1/AC2 (no-wrap totality / independent oracle) are covered
// externally in `tests/f1_bignum_acceptance.rs` against `prim_reduce`.
#[cfg(test)]
mod f1_bignum_tests {
    use super::*;
    use ken_runtime::Canonical;

    /// Construct `2^n` as an `EvalVal` via `Shl` — a test-input constructor,
    /// never the `add_int`/`sub_int`/`mul_int` reduction under audit.
    fn pow2(n: u32) -> EvalVal {
        bigint_to_int_val(BigInt::from(1u8) << n)
    }

    fn as_bigint_rt(rt: &RtValue) -> (RtSign, Vec<u64>) {
        match rt {
            RtValue::BigInt { sign, limbs } => (*sign, limbs.clone()),
            other => panic!("expected Value::BigInt, got {:?}", other),
        }
    }

    // Exercises store round-trip above i128 and byte-identical reconstruction.
    #[test]
    fn f1_store_roundtrip_above_i128_byte_identical() {
        // given: mul_int(2^127, 4) = 2^129, produced by the real arithmetic
        // path (not a hand-fed Value::BigInt).
        let result = prim_reduce("mul_int", &[pow2(127), EvalVal::Int(4)]);
        let rt = to_rt(&result).expect("F1 establishes the BigInt to_rt arm");
        let (sign, limbs) = as_bigint_rt(&rt);
        assert!(limbs.len() >= 3, "2^129 requires >= 3 u64 limbs");

        // "and back": reconstruct the evaluator value from the stored
        // representation, then re-derive its store image.
        let reconstructed = bigint_from_rt(sign, &limbs);
        let rt_again = to_rt(&reconstructed).expect("reconstructed value must also intern");

        let mut bytes1 = Vec::new();
        let mut bytes2 = Vec::new();
        rt.encode_canonical(&mut bytes1);
        rt_again.encode_canonical(&mut bytes2);
        assert_eq!(
            bytes1, bytes2,
            "round-trip must be byte-identical (18a §5.2.1(3))"
        );

        let mut store = EvalStore::without_checked_nat();
        let (InternResult::New(slot1) | InternResult::Hit(slot1)) = store.k3.intern(&rt) else {
            panic!("expected successful intern, not capacity exhaustion");
        };
        let (InternResult::New(slot2) | InternResult::Hit(slot2)) = store.k3.intern(&rt_again)
        else {
            panic!("expected successful intern, not capacity exhaustion");
        };
        assert_eq!(
            slot1, slot2,
            "round-tripped value must content-address identically"
        );

        // "reduces identically": the reconstructed value behaves like the
        // original under further reduction.
        assert!(eval_vals_eq(&result, &reconstructed));
        assert_eq!(prim_decide("eq_int", &[result, reconstructed]), Some(true));
    }

    // Exercises content-address dedup stability across arithmetic paths.
    #[test]
    fn f1_dedup_content_address_stable_across_paths() {
        // given: the same 2^128 reached by two distinct arithmetic paths.
        let path1 = prim_reduce("mul_int", &[pow2(64), pow2(64)]);
        let path2 = prim_reduce("mul_int", &[pow2(127), EvalVal::Int(2)]);
        let rt1 = to_rt(&path1).expect("path1 must intern");
        let rt2 = to_rt(&path2).expect("path2 must intern");

        let mut store = EvalStore::without_checked_nat();
        let (InternResult::New(slot1) | InternResult::Hit(slot1)) = store.k3.intern(&rt1) else {
            panic!("expected successful intern, not capacity exhaustion");
        };
        let (InternResult::New(slot2) | InternResult::Hit(slot2)) = store.k3.intern(&rt2) else {
            panic!("expected successful intern, not capacity exhaustion");
        };
        assert_eq!(
            slot1, slot2,
            "two eval paths to one integer must dedup to one store slot (44)"
        );
    }

    // surface/numbers/f1-zero-and-sign-canonical (soundness)
    #[test]
    fn f1_zero_and_sign_canonical() {
        let n = pow2(128);

        // given: 0 via sub_int n n. This always narrows to the `Int` fast
        // path (`bigint_to_int_val`, `18a §5.2.1(1)`) — a `BigInt`-tagged
        // zero never reaches `to_rt` through real arithmetic. The canonical
        // zero-limb rule is therefore pinned directly against `to_rt`'s
        // `BigInt` arm (the real producer, just not gated behind narrowing),
        // and the arithmetic narrowing itself is asserted as a precondition.
        let zero = prim_reduce("sub_int", &[n.clone(), n.clone()]);
        assert_eq!(
            zero,
            EvalVal::Int(0),
            "zero must narrow to the Int fast path, never a BigInt tag"
        );
        let rt_zero = to_rt(&EvalVal::BigInt(BigInt::from(0))).expect("zero must intern");
        let (zero_sign, zero_limbs) = as_bigint_rt(&rt_zero);
        assert_eq!(
            zero_limbs,
            vec![0u64],
            "zero must canonicalize to exactly one zero limb"
        );
        assert_eq!(
            zero_sign,
            RtSign::NonNegative,
            "zero must have canonical sign"
        );

        // given: -(2^128) via sub_int 0 (2^128).
        let neg = prim_reduce("sub_int", &[EvalVal::Int(0), n.clone()]);
        let rt_neg = to_rt(&neg).expect("negative must intern");
        let rt_pos = to_rt(&n).expect("positive must intern");
        let (neg_sign, _) = as_bigint_rt(&rt_neg);
        assert_eq!(neg_sign, RtSign::Negative, "sign must be preserved");

        let mut store = EvalStore::without_checked_nat();
        let (InternResult::New(slot_neg) | InternResult::Hit(slot_neg)) = store.k3.intern(&rt_neg)
        else {
            panic!("expected successful intern, not capacity exhaustion");
        };
        let (InternResult::New(slot_pos) | InternResult::Hit(slot_pos)) = store.k3.intern(&rt_pos)
        else {
            panic!("expected successful intern, not capacity exhaustion");
        };
        assert_ne!(
            slot_neg, slot_pos,
            "+n and -n must have distinct content-addresses"
        );
    }
}

#[cfg(all(test, target_os = "linux"))]
mod trailing_slash_directory_leaf_tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    /// Every entry beneath `root`, keyed by its relative path: `None` for a
    /// directory and the exact bytes for a file. A directory the process
    /// cannot list (mode 0300) is recorded but not descended into.
    fn scope_bytes(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn walk(root: &Path, here: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            let Ok(entries) = std::fs::read_dir(here) else {
                return;
            };
            for entry in entries {
                let path = entry.unwrap().path();
                let key = path.strip_prefix(root).unwrap().to_path_buf();
                // An entry beneath a parent that cannot be searched (mode
                // 0600) is recorded by name only.
                let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                    out.insert(key, None);
                    continue;
                };
                if metadata.is_dir() {
                    out.insert(key, None);
                    walk(root, &path, out);
                } else {
                    out.insert(key, Some(std::fs::read(&path).unwrap()));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(root, root, &mut out);
        out
    }

    /// The interpreter's production FS lane (`InterpreterHostBackend` over
    /// `PosixHost`, the `ken run` host) rooted at a fresh scope holding
    /// regular files `one`, `x` and `y`, a directory `d` (with one file) and
    /// an empty directory `e`, with a full-authority root grant.
    struct Lane {
        directory: PathBuf,
        host: PosixHost,
        capabilities: ken_host::CapabilityTableV1,
        revocation: ken_host::RevocationDomain,
        resources: ken_host::ResourceTableV1,
        token: ken_host::CapabilityTokenV1,
    }

    impl Lane {
        fn new(lane: &str) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "ken-interp-trailing-slash-{lane}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(directory.join("d")).unwrap();
            std::fs::write(directory.join("d/inner"), b"inner").unwrap();
            std::fs::write(directory.join("one"), b"one\n").unwrap();
            std::fs::write(directory.join("x"), b"keep").unwrap();
            std::fs::write(directory.join("y"), b"why").unwrap();
            std::fs::create_dir(directory.join("e")).unwrap();
            let host = PosixHost::new_at(&directory);
            let mut revocation = ken_host::RevocationDomain::default();
            let mut capabilities = ken_host::CapabilityTableV1::default();
            let token = capabilities.insert(ken_host::CapabilityGrantV1::mint_root(
                ken_host::program_caps_fs_trace_identity_v1(),
                host.mint_fs_cap(capabilities::AUTH_FULL_ACCESS),
                &mut revocation,
            ));
            Self {
                directory,
                host,
                capabilities,
                revocation,
                resources: ken_host::ResourceTableV1::default(),
                token,
            }
        }

        fn run(
            &mut self,
            operation: ken_host::HostOpV1,
            request: ken_host::CanonicalRequestV1,
        ) -> ken_host::CanonicalOutcomeV1 {
            let mut backend = InterpreterHostBackend {
                handler: &mut self.host,
            };
            ken_host::dispatch_host_op_v1(
                &mut backend,
                &self.capabilities,
                &self.revocation,
                &mut self.resources,
                operation,
                Some(self.token),
                ken_host::ResourceInputsV1::None,
                &request,
            )
            .expect("an FS row is a typed host reply")
            .outcome
        }
    }

    impl Drop for Lane {
        fn drop(&mut self) {
            make_removable(&self.directory);
            let _ = std::fs::remove_dir_all(&self.directory);
        }
    }

    /// Restore owner access to every directory beneath `root`, so a scope
    /// holding a mode-0300 directory can be removed.
    fn make_removable(root: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let Ok(entries) = std::fs::read_dir(root) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if std::fs::symlink_metadata(&path).unwrap().is_dir() {
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700));
                make_removable(&path);
            }
        }
    }

    fn file_error_cause(
        outcome: &ken_host::CanonicalOutcomeV1,
    ) -> Option<ken_host::FileErrorCauseV1> {
        match outcome {
            ken_host::CanonicalOutcomeV1::Error(ken_host::SemanticErrorV1::File(error)) => {
                Some(error.cause.clone())
            }
            _ => None,
        }
    }

    fn io(identity: ken_host::IoErrorIdentityV1) -> Option<ken_host::FileErrorCauseV1> {
        Some(ken_host::FileErrorCauseV1::Io(identity))
    }

    /// Promise class: durable invariant (ADR 0017 §3b step 4).
    ///
    /// MEASURED: in the interpreter's production resource open, the kind of
    /// entry that an open for metadata of a link holds, under each policy.
    /// CLAIMED: under `NoFollow` it holds the link itself, and under
    /// `FollowWithinScope` the file the link leads to. THE GAP:
    /// `rt_fs_follow_within_scope` covers the native lane.
    #[test]
    fn a_metadata_open_holds_a_final_link_only_under_no_follow() {
        for (policy, kind) in [
            (
                capabilities::SymlinkPolicy::NoFollow,
                ken_host::FsNodeKindV1::Symlink,
            ),
            (
                capabilities::SymlinkPolicy::FollowWithinScope,
                ken_host::FsNodeKindV1::File,
            ),
        ] {
            let lane = Lane::new("metadata-policy");
            std::os::unix::fs::symlink("one", lane.directory.join("link")).unwrap();
            let capability = lane
                .host
                .mint_scoped_fs_cap(
                    capabilities::AUTH_FULL_ACCESS,
                    b".",
                    capabilities::RightSet::METADATA,
                    policy,
                )
                .unwrap();
            let grant = ken_host::CapabilityGrantV1::mint_root(
                ken_host::program_caps_fs_trace_identity_v1(),
                capability,
                &mut ken_host::RevocationDomain::default(),
            );
            let mut handler = PosixHost::new_at(&lane.directory);
            let backend = InterpreterHostBackend {
                handler: &mut handler,
            };
            for (path, expected) in [
                (b"one".as_slice(), ken_host::FsNodeKindV1::File),
                (b"link", kind),
            ] {
                let held = backend
                    .open_resource_at(&grant, path, ken_host::OpenRequest::Metadata)
                    .unwrap();
                let found = ken_host::resource_metadata_v1(&held).unwrap().kind;
                assert_eq!(found, expected, "{policy:?} {path:?}");
            }
        }
    }

    /// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
    ///
    /// MEASURED: the interpreter's open for metadata of a file that is replaced
    /// by a link to another file after the walk, and of one that is not, under
    /// each policy. CLAIMED: an open that follows never describes a link: one
    /// that the walk did not see is refused. An open that does not follow holds
    /// the link itself, as it does for any other link. THE GAP: the test makes
    /// the change, at the moment another process could. `ken-host` has the same
    /// row for the native open.
    #[test]
    fn a_link_put_in_place_after_the_walk_is_not_described() {
        use capabilities::SymlinkPolicy::{FollowWithinScope, NoFollow};
        let refused = io(ken_host::IoErrorIdentityV1::PermissionDenied);
        for (policy, replaced, expected) in [
            (FollowWithinScope, false, Ok(ken_host::FsNodeKindV1::File)),
            (FollowWithinScope, true, Err(refused.unwrap())),
            (NoFollow, true, Ok(ken_host::FsNodeKindV1::Symlink)),
        ] {
            let lane = Lane::new("metadata-after-walk");
            std::fs::write(lane.directory.join("entry"), b"file").unwrap();
            let capability = lane
                .host
                .mint_scoped_fs_cap(
                    capabilities::AUTH_FULL_ACCESS,
                    b".",
                    capabilities::RightSet::METADATA,
                    policy,
                )
                .unwrap();
            let grant = ken_host::CapabilityGrantV1::mint_root(
                ken_host::program_caps_fs_trace_identity_v1(),
                capability,
                &mut ken_host::RevocationDomain::default(),
            );
            let mut handler = PosixHost::new_at(&lane.directory);
            let backend = InterpreterHostBackend {
                handler: &mut handler,
            };
            let entry = lane.directory.join("entry");
            let change = move || {
                if replaced {
                    std::fs::remove_file(&entry).unwrap();
                    std::os::unix::fs::symlink("one", &entry).unwrap();
                }
            };
            super::AFTER_WALK.with(|slot| *slot.borrow_mut() = Some(Box::new(change)));
            let found = backend
                .open_resource_at(&grant, b"entry", ken_host::OpenRequest::Metadata)
                .map(|held| ken_host::resource_metadata_v1(&held).unwrap().kind);
            assert_eq!(found, expected, "{policy:?}, replaced: {replaced}");
        }
    }

    /// The write, create-new and append requests for `path`, in that order.
    fn writes(path: &[u8]) -> [(ken_host::HostOpV1, ken_host::CanonicalRequestV1); 3] {
        [
            (
                ken_host::HostOpV1::FsWriteFile,
                ken_host::CanonicalRequestV1::FsWriteFile {
                    path: path.to_vec(),
                    create_policy: ken_host::CreatePolicyV1::CreateOrTruncate,
                    bytes: b"new".to_vec(),
                },
            ),
            (
                ken_host::HostOpV1::FsWriteFile,
                ken_host::CanonicalRequestV1::FsWriteFile {
                    path: path.to_vec(),
                    create_policy: ken_host::CreatePolicyV1::CreateNew,
                    bytes: b"new".to_vec(),
                },
            ),
            (
                ken_host::HostOpV1::FsAppendFile,
                ken_host::CanonicalRequestV1::FsAppendFile {
                    path: path.to_vec(),
                    bytes: b"new".to_vec(),
                },
            ),
        ]
    }

    /// Promise class: durable invariant (POSIX path resolution: a trailing
    /// slash on a non-directory is ENOTDIR; `IOError.NotDirectory`).
    ///
    /// MEASURED: through the shared typed dispatcher into the interpreter's
    /// production backend, FsReadFile and FsMetadata of `one/` and `one/.`
    /// (a regular file) fail with Io(NotDirectory); `d/` and `d/.` (a
    /// directory) give exactly the outcome of `d`; `one` reads its bytes.
    /// CLAIMED: the interpreter lane reads a target ending in `/` or `.`
    /// only as a directory, and the suffix changes nothing for a directory.
    /// THE GAP: no Ken program is evaluated; the request is built directly.
    #[test]
    fn trailing_slash_read_requires_a_directory_leaf_in_the_interpreter_lane() {
        let mut lane = Lane::new("read");
        let read = |path: &[u8]| ken_host::CanonicalRequestV1::FsReadFile {
            path: path.to_vec(),
        };
        let metadata = |path: &[u8]| ken_host::CanonicalRequestV1::FsMetadata {
            path: path.to_vec(),
        };
        let not_directory = io(ken_host::IoErrorIdentityV1::NotDirectory);

        assert_eq!(
            lane.run(ken_host::HostOpV1::FsReadFile, read(b"one")),
            ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Bytes(
                b"one\n".to_vec()
            ))
        );
        for path in [b"one/".as_slice(), b"one/."] {
            assert_eq!(
                file_error_cause(&lane.run(ken_host::HostOpV1::FsReadFile, read(path))),
                not_directory,
                "read {path:?}"
            );
            assert_eq!(
                file_error_cause(&lane.run(ken_host::HostOpV1::FsMetadata, metadata(path))),
                not_directory,
                "metadata {path:?}"
            );
        }
        let read_d = file_error_cause(&lane.run(ken_host::HostOpV1::FsReadFile, read(b"d")));
        assert!(
            read_d.is_some(),
            "reading a directory is refused on the base path"
        );
        let metadata_d = lane.run(ken_host::HostOpV1::FsMetadata, metadata(b"d"));
        for path in [b"d/".as_slice(), b"d/."] {
            assert_eq!(
                file_error_cause(&lane.run(ken_host::HostOpV1::FsReadFile, read(path))),
                read_d
            );
            assert_eq!(
                lane.run(ken_host::HostOpV1::FsMetadata, metadata(path)),
                metadata_d
            );
        }
    }

    /// Promise class: durable invariant for the `x/` rows (POSIX: a trailing
    /// slash on a non-directory is ENOTDIR); normative compatibility vector
    /// for the `absent/` and `d/` causes, which are this repair's choice and
    /// pinned so the native lane's sibling (`ken-host` abi_v1
    /// `trailing_slash_write_and_create_never_reach_a_regular_file_in_the_native_lane`)
    /// stays equal.
    ///
    /// MEASURED: through the shared typed dispatcher into the interpreter's
    /// production backend, FsWriteFile (CreateOrTruncate, CreateNew) and
    /// FsAppendFile of `x/` and `x/.` (a regular file) fail with
    /// Io(NotDirectory), of the missing `absent/` with Io(NotFound), and of
    /// `d/` with Io(IsDirectory); the scope's byte state, recorded before
    /// and after each row, is identical. The same writes of `x` and `fresh`
    /// without the suffix succeed.
    /// CLAIMED: the interpreter lane never opens or creates a regular file
    /// through a target ending in `/` or `.`.
    /// THE GAP: no Ken program is evaluated; FsOpenResource's write modes
    /// take the same refusal but are not exercised here.
    #[test]
    fn trailing_slash_write_and_create_never_reach_a_regular_file_in_the_interpreter_lane() {
        let mut lane = Lane::new("write");
        for (path, expected) in [
            (b"x/".as_slice(), ken_host::IoErrorIdentityV1::NotDirectory),
            (b"x/.", ken_host::IoErrorIdentityV1::NotDirectory),
            (b"absent/", ken_host::IoErrorIdentityV1::NotFound),
            (b"d/", ken_host::IoErrorIdentityV1::IsDirectory),
        ] {
            for (operation, request) in writes(path) {
                let before = scope_bytes(&lane.directory);
                let outcome = lane.run(operation, request.clone());
                let after = scope_bytes(&lane.directory);
                eprintln!(
                    "interpreter {request:?}: {outcome:?}; scope before {before:?}; after {after:?}"
                );
                assert_eq!(before, after, "{request:?} changed the scope");
                assert_eq!(file_error_cause(&outcome), io(expected), "{request:?}");
            }
        }
        assert_eq!(std::fs::read(lane.directory.join("x")).unwrap(), b"keep");
        assert!(!lane.directory.join("absent").exists());

        let unit = ken_host::CanonicalOutcomeV1::Success(ken_host::CanonicalReplyV1::Unit);
        let [truncate, create_new, append] = writes(b"x");
        assert_eq!(lane.run(truncate.0, truncate.1), unit);
        assert_eq!(lane.run(append.0, append.1), unit);
        assert_eq!(std::fs::read(lane.directory.join("x")).unwrap(), b"newnew");
        assert_eq!(
            file_error_cause(&lane.run(create_new.0, create_new.1)),
            io(ken_host::IoErrorIdentityV1::AlreadyExists)
        );
        let [_, fresh, _] = writes(b"fresh");
        assert_eq!(lane.run(fresh.0, fresh.1), unit);
        assert_eq!(std::fs::read(lane.directory.join("fresh")).unwrap(), b"new");
    }

    fn remove_file_row(path: &[u8]) -> (ken_host::HostOpV1, ken_host::CanonicalRequestV1) {
        (
            ken_host::HostOpV1::FsRemoveFile,
            ken_host::CanonicalRequestV1::FsRemoveFile {
                path: path.to_vec(),
            },
        )
    }

    fn remove_directory_row(
        path: &[u8],
        recursive: bool,
    ) -> (ken_host::HostOpV1, ken_host::CanonicalRequestV1) {
        (
            ken_host::HostOpV1::FsRemoveDirectory,
            ken_host::CanonicalRequestV1::FsRemoveDirectory {
                recursive,
                path: path.to_vec(),
            },
        )
    }

    fn rename_row(
        source: &[u8],
        destination: &[u8],
    ) -> (ken_host::HostOpV1, ken_host::CanonicalRequestV1) {
        (
            ken_host::HostOpV1::FsRename,
            ken_host::CanonicalRequestV1::FsRename {
                source: source.to_vec(),
                destination: destination.to_vec(),
            },
        )
    }

    fn create_directory_row(path: &[u8]) -> (ken_host::HostOpV1, ken_host::CanonicalRequestV1) {
        (
            ken_host::HostOpV1::FsCreateDirectory,
            ken_host::CanonicalRequestV1::FsCreateDirectory {
                path: path.to_vec(),
                private: false,
            },
        )
    }

    /// Promise class: durable invariant (POSIX path resolution: a trailing
    /// slash on a non-directory is ENOTDIR, for the entry a remove or
    /// rename would touch).
    ///
    /// MEASURED: through the shared typed dispatcher into the interpreter's
    /// production backend, with `x` and `y` regular files and `z` missing:
    /// FsRemoveFile of `x/` and `x/.`, FsRemoveDirectory (plain and
    /// recursive) of `x/`, and FsRename `x/`->`y`, `x/`->`z`, `y`->`x/` and
    /// `y`->`z/` all fail with Io(NotDirectory); the scope's byte state,
    /// recorded before and after each row, is identical, and `x` and `y`
    /// keep their bytes.
    /// CLAIMED: the interpreter lane never removes or moves a regular file
    /// through a target ending in `/` or `.`, on either side of a rename.
    /// THE GAP: the leaf is probed and then removed or
    /// renamed by name, so a replacement between the two steps is not
    /// excluded; no Ken program is evaluated.
    #[test]
    fn trailing_slash_remove_and_rename_never_reach_a_regular_file_in_the_interpreter_lane() {
        let mut lane = Lane::new("remove");
        for (operation, request) in [
            remove_file_row(b"x/"),
            remove_file_row(b"x/."),
            remove_directory_row(b"x/", false),
            remove_directory_row(b"x/", true),
            rename_row(b"x/", b"y"),
            rename_row(b"x/", b"z"),
            rename_row(b"y", b"x/"),
            rename_row(b"y", b"z/"),
        ] {
            let before = scope_bytes(&lane.directory);
            let outcome = lane.run(operation, request.clone());
            let after = scope_bytes(&lane.directory);
            eprintln!(
                "interpreter {request:?}: {outcome:?}; scope before {before:?}; after {after:?}"
            );
            assert_eq!(before, after, "{request:?} changed the scope");
            assert_eq!(
                file_error_cause(&outcome),
                io(ken_host::IoErrorIdentityV1::NotDirectory),
                "{request:?}"
            );
        }
        assert_eq!(std::fs::read(lane.directory.join("x")).unwrap(), b"keep");
        assert_eq!(std::fs::read(lane.directory.join("y")).unwrap(), b"why");
        assert!(!lane.directory.join("z").exists());
    }

    /// Promise class: durable invariant (a trailing slash on a directory, or
    /// on a directory a rename or create-directory makes, changes nothing).
    ///
    /// MEASURED: through the shared typed dispatcher into the interpreter's
    /// production backend, each pair below runs on its own fresh scope (`d`
    /// a non-empty directory, `e` an empty one, `u` an empty mode-0300
    /// directory the process cannot open for reading, `x` a regular file,
    /// `nd` and `moved` missing), once with the suffix and once without.
    /// Each pair gives the same outcome (the error cause, or the reply) and
    /// the same final scope bytes. The base outcome is success for removing
    /// `e` and `u`, recursively removing `d`, renaming `d` (suffix on either
    /// side) and `u` to `moved`, creating `nd`, and renaming `d` over the
    /// empty `e`, so a blanket refusal of the suffix cannot pass; it is the
    /// base refusal for removing the non-empty `d`, remove-file of `d`, and
    /// creating the existing `x` or `d`. A final `.` is not a suffix of this
    /// kind: the entry operations refuse it (the `final_dot` rows below).
    /// CLAIMED: in the interpreter lane, `d/` takes the base path's
    /// behaviour for every parent-resolving operation that accepts a
    /// directory, readable or not, and create-directory of `p/` behaves as
    /// `p`.
    /// THE GAP: under a DAC override (root) `u` is readable and its rows do
    /// not discriminate; the test prints the control's result.
    #[test]
    fn trailing_slash_parent_operations_on_a_directory_match_the_base_path_in_the_interpreter_lane()
    {
        let shape = |outcome: ken_host::CanonicalOutcomeV1| match outcome {
            ken_host::CanonicalOutcomeV1::Success(reply) => Ok(reply),
            other => Err(file_error_cause(&other).expect("an FS row fails as a file error")),
        };
        let mut successes = 0;
        for (suffixed, plain, base_succeeds) in [
            (
                remove_directory_row(b"e/", false),
                remove_directory_row(b"e", false),
                true,
            ),
            (
                remove_directory_row(b"d/", false),
                remove_directory_row(b"d", false),
                false,
            ),
            (
                remove_directory_row(b"d/", true),
                remove_directory_row(b"d", true),
                true,
            ),
            (remove_file_row(b"d/"), remove_file_row(b"d"), false),
            (
                rename_row(b"d/", b"moved"),
                rename_row(b"d", b"moved"),
                true,
            ),
            (
                rename_row(b"d", b"moved/"),
                rename_row(b"d", b"moved"),
                true,
            ),
            (rename_row(b"d/", b"e"), rename_row(b"d", b"e"), true),
            (
                remove_directory_row(b"u/", false),
                remove_directory_row(b"u", false),
                true,
            ),
            (
                rename_row(b"u/", b"moved"),
                rename_row(b"u", b"moved"),
                true,
            ),
            (
                create_directory_row(b"nd/"),
                create_directory_row(b"nd"),
                true,
            ),
            (
                create_directory_row(b"x/"),
                create_directory_row(b"x"),
                false,
            ),
            (
                create_directory_row(b"d/"),
                create_directory_row(b"d"),
                false,
            ),
        ] {
            let mut observed = Vec::new();
            for (operation, request) in [suffixed, plain] {
                let mut lane = Lane::new("parity");
                let unreadable = lane.directory.join("u");
                std::fs::create_dir(&unreadable).unwrap();
                std::fs::set_permissions(
                    &unreadable,
                    std::os::unix::fs::PermissionsExt::from_mode(0o300),
                )
                .unwrap();
                eprintln!(
                    "control: listing mode-0300 u gives {:?}",
                    std::fs::read_dir(&unreadable)
                        .map(|_| ())
                        .map_err(|e| e.kind())
                );
                let outcome = lane.run(operation, request.clone());
                let after = scope_bytes(&lane.directory);
                eprintln!("interpreter {request:?}: {outcome:?}; scope after {after:?}");
                observed.push((shape(outcome), after));
            }
            assert_eq!(observed[0], observed[1], "suffixed and plain rows differ");
            assert_eq!(observed[1].0.is_ok(), base_succeeds, "base outcome");
            successes += usize::from(base_succeeds);
        }
        assert_eq!(successes, 8);
    }

    /// Promise class: durable invariant for the unchanged scope (a final `.`
    /// names the leaf's self entry, never its entry in the parent: Linux
    /// refuses `rmdir d/.` with EINVAL, `rename d/.` either way with EBUSY
    /// and `mkdir new/.` with ENOENT, acting on nothing); normative
    /// compatibility vector for the `InvalidInput` cause (spec 38's
    /// final-dot kind, chosen by RT-FS-FINAL-DOT-ENTRY-OPERATION) and for
    /// the two order rows.
    ///
    /// MEASURED: through the shared typed dispatcher into the interpreter's
    /// production backend,
    /// each row on its own fresh scope (`d` a directory holding `d/inner`,
    /// `e` an empty directory, `x` and `y` regular files, `new`, `moved`
    /// and `nodir` missing): FsRemoveDirectory of `d/.` and of the empty
    /// `e/.`, each plain and recursive; FsRename `d/.`->`e`, `e`->`d/.`
    /// and `d`->`e/.`; FsCreateDirectory of `new/.`; and the same with the
    /// dot followed by a slash (remove of `d/./`, plain and recursive,
    /// create of `new/./`, rename `d/./`->`moved`) all fail with
    /// Io(InvalidInput). So do the other spellings the kernel takes as a
    /// final `.`: for each of `/.//`, `//.` and `/./.` after the name,
    /// remove of `d`, plain and recursive, rename `d`->`moved`, rename
    /// `d`->`e`, and create of `new`, with the suffix on the named side.
    /// For order, FsRename `nodir/a`->`e/.` fails with Io(NotFound) (the
    /// source resolves before the destination is split) and `d/.`->`../z`
    /// with Io(InvalidInput) (the source split refuses first). The scope's
    /// entries and file bytes, recorded before and after each row, are
    /// identical. Every refusal is collected, so a failing run names each
    /// wrong row.
    /// CLAIMED: in the interpreter lane, no create-directory, remove-directory
    /// or rename creates, removes or moves an entry through a final `.`.
    /// THE GAP: the rows show that the refusal leaves the scope unchanged,
    /// not that no host call ran before it (a rename's source walk runs
    /// before its destination is split, as the order rows show); remove-file
    /// keeps the directory-leaf rule for `x/.` and is not an entry row here.
    #[test]
    fn final_dot_entry_operations_refuse_with_invalid_input_in_the_interpreter_lane() {
        let invalid = io(ken_host::IoErrorIdentityV1::InvalidInput);
        let mut rows = Vec::new();
        for path in [b"d/.".as_slice(), b"e/.", b"d/./"] {
            for recursive in [false, true] {
                rows.push((remove_directory_row(path, recursive), invalid.clone()));
            }
        }
        for (source, destination) in [
            (b"d/.".as_slice(), b"e".as_slice()),
            (b"e", b"d/."),
            (b"d", b"e/."),
            (b"d/./", b"moved"),
            (b"d/.", b"../z"),
        ] {
            rows.push((rename_row(source, destination), invalid.clone()));
        }
        rows.push((
            rename_row(b"nodir/a", b"e/."),
            io(ken_host::IoErrorIdentityV1::NotFound),
        ));
        for path in [b"new/.".as_slice(), b"new/./"] {
            rows.push((create_directory_row(path), invalid.clone()));
        }
        // The kernel's other LAST_DOT spellings: slashes after the dot, a
        // doubled slash before it, and a dot after a dot.
        for suffix in [b"/.//".as_slice(), b"//.", b"/./."] {
            let path = |entry: &[u8]| [entry, suffix].concat();
            for recursive in [false, true] {
                rows.push((
                    remove_directory_row(&path(b"d"), recursive),
                    invalid.clone(),
                ));
            }
            rows.push((rename_row(&path(b"d"), b"moved"), invalid.clone()));
            rows.push((rename_row(b"d", &path(b"e")), invalid.clone()));
            rows.push((create_directory_row(&path(b"new")), invalid.clone()));
        }
        let mut wrong = Vec::new();
        for ((operation, request), expected) in rows {
            let mut lane = Lane::new("final-dot");
            let before = scope_bytes(&lane.directory);
            let outcome = lane.run(operation, request.clone());
            let after = scope_bytes(&lane.directory);
            eprintln!(
                "interpreter {request:?}: {outcome:?}; scope before {before:?}; after {after:?}"
            );
            if before != after || file_error_cause(&outcome) != expected {
                wrong.push(format!(
                    "{request:?}: {outcome:?}, scope changed: {}",
                    before != after
                ));
            }
        }
        assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
    }

    /// Promise class: durable invariant (POSIX: a trailing slash on a
    /// non-directory is ENOTDIR; on a directory it changes nothing).
    ///
    /// MEASURED: through the typed dispatcher into the interpreter's production
    /// backend, FsChangeMode to
    /// 0600 of the regular file `x` spelled `x/` or `x/.` fails with
    /// Io(NotDirectory) and leaves its mode and bytes unchanged; of the
    /// missing `absent/` fails with Io(NotFound) and creates nothing. Of
    /// the directory `d/` it succeeds and sets 0750, as `d` then sets 0755.
    /// The control, plain `x` to 0600, succeeds and sets 0600.
    /// CLAIMED: in the interpreter lane, change-mode through a target ending in
    /// `/` or `.` never changes a regular file's mode.
    /// THE GAP: an unreadable directory is refused with or without the
    /// suffix (both open the leaf for reading); no row covers it.
    #[test]
    fn trailing_slash_change_mode_requires_a_directory_leaf_in_the_interpreter_lane() {
        use std::os::unix::fs::PermissionsExt;
        let mut lane = Lane::new("chmod");
        let directory = lane.directory.clone();
        let mode_of = |name: &str| {
            std::fs::symlink_metadata(directory.join(name))
                .unwrap()
                .permissions()
                .mode()
                & 0o7777
        };
        let mut change = |path: &[u8], mode: u16| {
            lane.run(
                ken_host::HostOpV1::FsChangeMode,
                ken_host::CanonicalRequestV1::FsChangeMode {
                    path: path.to_vec(),
                    mode,
                    entry: false,
                },
            )
        };
        let x_mode = mode_of("x");
        assert_ne!(x_mode, 0o600);
        for (path, cause) in [
            (b"x/".as_slice(), ken_host::IoErrorIdentityV1::NotDirectory),
            (b"x/.", ken_host::IoErrorIdentityV1::NotDirectory),
            (b"absent/", ken_host::IoErrorIdentityV1::NotFound),
        ] {
            let before = scope_bytes(&directory);
            let outcome = change(path, 0o600);
            eprintln!("interpreter FsChangeMode {path:?}: {outcome:?}");
            assert_eq!(file_error_cause(&outcome), io(cause), "{path:?}");
            assert_eq!(
                scope_bytes(&directory),
                before,
                "{path:?} changed the scope"
            );
            assert_eq!(mode_of("x"), x_mode, "{path:?} changed the mode of x");
        }
        assert!(file_error_cause(&change(b"d/", 0o750)).is_none());
        assert_eq!(mode_of("d"), 0o750);
        assert!(file_error_cause(&change(b"d", 0o755)).is_none());
        assert_eq!(mode_of("d"), 0o755);
        assert!(file_error_cause(&change(b"x", 0o600)).is_none());
        assert_eq!(mode_of("x"), 0o600);
    }

    /// Promise class: durable invariant (POSIX rename: both parents and the
    /// source resolve before a trailing slash is judged, and the slash
    /// refuses only a source that is not a directory).
    ///
    /// MEASURED: through the typed dispatcher into the interpreter's production
    /// backend, on one scope,
    /// each refusal leaving the scope's byte state unchanged:
    /// `nodir/a` to `../z/` or `../z`, `x` to `nodir/z/`, `x/` to
    /// `missing/z`, `missing/a` to `z/` and the missing `absent` to `x/`
    /// fail with Io(NotFound); `x` to `../z/` fails with
    /// Capability(ScopeEscape); the regular file `y` to `x/` and the
    /// directory `d` to `x/` fail with Io(NotDirectory). Last, `d` to `z/`
    /// succeeds and moves `d`, with its contents, to `z`. These are the
    /// answers Linux rename(2) gives for the same spellings.
    /// CLAIMED: in the interpreter lane, a rename resolves its source and then
    /// its destination in the base order, and only then requires a
    /// directory source when either side ends in `/` or `.`; the native
    /// lane's sibling pins the same rows.
    /// THE GAP: the source is probed and then renamed by name, so a
    /// concurrent replacement between the two is not excluded.
    #[test]
    fn trailing_slash_rename_resolves_both_sides_before_probing_the_source_in_the_interpreter_lane()
    {
        let mut lane = Lane::new("order");
        let before = scope_bytes(&lane.directory);
        let not_found = io(ken_host::IoErrorIdentityV1::NotFound);
        let not_directory = io(ken_host::IoErrorIdentityV1::NotDirectory);
        let escape = Some(ken_host::FileErrorCauseV1::Capability(
            ken_host::CapabilityDeniedV1::ScopeEscape,
        ));
        let mut wrong = Vec::new();
        for (source, destination, cause) in [
            (
                b"nodir/a".as_slice(),
                b"../z/".as_slice(),
                not_found.clone(),
            ),
            (b"nodir/a", b"../z", not_found.clone()),
            (b"x", b"../z/", escape),
            (b"x", b"nodir/z/", not_found.clone()),
            (b"x/", b"missing/z", not_found.clone()),
            (b"missing/a", b"z/", not_found.clone()),
            (b"absent", b"x/", not_found),
            (b"y", b"x/", not_directory.clone()),
            (b"d", b"x/", not_directory),
        ] {
            let (operation, request) = rename_row(source, destination);
            let outcome = lane.run(operation, request.clone());
            eprintln!("interpreter order {request:?}: {outcome:?}");
            let observed = file_error_cause(&outcome);
            if observed != cause || scope_bytes(&lane.directory) != before {
                wrong.push(format!("{request:?}: {observed:?}"));
            }
        }
        assert!(wrong.is_empty(), "rows off the kernel order: {wrong:#?}");
        let (operation, request) = rename_row(b"d", b"z/");
        let outcome = lane.run(operation, request.clone());
        eprintln!("interpreter order {request:?}: {outcome:?}");
        assert_eq!(file_error_cause(&outcome), None, "{request:?}");
        assert!(!lane.directory.join("d").exists());
        assert_eq!(
            std::fs::read(lane.directory.join("z/inner")).unwrap(),
            b"inner"
        );
    }

    /// Promise class: durable invariant (POSIX: opening a directory for
    /// writing is EISDIR whatever its mode; a parent that cannot be searched
    /// is EACCES).
    ///
    /// MEASURED: through the typed dispatcher into the interpreter's production
    /// backend, with `u` an empty
    /// directory at mode 0300 that a plain read-open refuses with
    /// PermissionDenied (asserted first, so a run whose credentials can read
    /// `u` fails instead of passing vacuously): FsWriteFile
    /// (CreateOrTruncate, CreateNew), FsAppendFile, and FsOpen in each
    /// WriteCreate policy and in WriteExisting, of `u/` and `u/.`, fail with Io(IsDirectory).
    /// With `p` a directory at mode 0600 holding the regular file `x`, the
    /// same writes of `p/x/` fail with Io(PermissionDenied), the
    /// parent-search refusal. Every row leaves the scope's byte state
    /// unchanged, and `p/x` keeps its bytes.
    /// CLAIMED: in the interpreter lane, a write through a directory leaf
    /// classifies the leaf without needing permission on it, and does not
    /// reclassify an unsearchable parent as a directory.
    /// THE GAP: under a DAC override (root) the precondition fails, and the
    /// test reports that rather than measuring.
    #[test]
    fn trailing_slash_write_through_an_unreadable_directory_is_a_directory_refusal_in_the_interpreter_lane(
    ) {
        use std::os::unix::fs::PermissionsExt;
        let mut lane = Lane::new("unreadable");
        let unreadable = lane.directory.join("u");
        std::fs::create_dir(&unreadable).unwrap();
        std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o300)).unwrap();
        let unsearchable = lane.directory.join("p");
        std::fs::create_dir(&unsearchable).unwrap();
        std::fs::write(unsearchable.join("x"), b"inner").unwrap();
        std::fs::set_permissions(&unsearchable, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            std::fs::File::open(&unreadable)
                .map(drop)
                .map_err(|e| e.kind()),
            Err(std::io::ErrorKind::PermissionDenied),
            "precondition: a plain read-open of the mode-0300 `u` must be refused"
        );
        let open_writes = |path: &[u8]| {
            [
                ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateNew),
                ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateNewPrivate),
                ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateOrTruncate),
                ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateOrKeep),
                ken_host::FsOpenModeV1::WriteExisting,
            ]
            .map(|mode| {
                (
                    ken_host::HostOpV1::FsOpen,
                    ken_host::CanonicalRequestV1::FsOpen {
                        path: path.to_vec(),
                        mode,
                    },
                )
            })
        };
        let before = scope_bytes(&lane.directory);
        for (path, cause) in [
            (b"u/".as_slice(), ken_host::IoErrorIdentityV1::IsDirectory),
            (b"u/.", ken_host::IoErrorIdentityV1::IsDirectory),
            (b"p/x/", ken_host::IoErrorIdentityV1::PermissionDenied),
        ] {
            for (operation, request) in writes(path).into_iter().chain(open_writes(path)) {
                let outcome = lane.run(operation, request.clone());
                eprintln!("interpreter unreadable {request:?}: {outcome:?}");
                assert_eq!(file_error_cause(&outcome), io(cause), "{request:?}");
                assert_eq!(
                    scope_bytes(&lane.directory),
                    before,
                    "{request:?} changed the scope"
                );
            }
        }
        make_removable(&lane.directory);
        assert_eq!(std::fs::read(unsearchable.join("x")).unwrap(), b"inner");
    }

    /// The spellings of a target with no named component: each names the
    /// grant's root.
    const ROOT_SPELLINGS: [&[u8]; 4] = [b"", b".", b"./", b"././"];

    /// The RT-FS-AUTHORITY-ROOT-OPEN rows for a target naming the grant's
    /// root, run through `dispatch` in a `Lane` scope, each compared with an
    /// oracle read from `std::fs`, not from either lane. The native lane's
    /// sibling (`ken-host` abi_v1 `root_target_rows`) runs the same rows
    /// against the same oracle, so equal oracles make the lanes' outputs
    /// equal. Returns every wrong row.
    ///
    /// - FsMetadata of each spelling is a Directory with the scope's inode.
    /// - FsOpenDirectory of each spelling acquires a handle whose batches
    ///   list exactly the scope's entries `d`, `e`, `one`, `x`, `y`.
    /// - FsOpen Read and Metadata of each spelling acquire a handle.
    /// - Removing, creating, renaming to or from, opening for write,
    ///   writing and appending to each spelling is Io(InvalidInput), and the
    ///   scope's bytes and the root's mode are unchanged.
    /// - Setting the times and changing the mode of each spelling act on the
    ///   root. The mode is then set back.
    fn root_target_rows(
        directory: &Path,
        dispatch: &mut dyn FnMut(
            ken_host::HostOpV1,
            ken_host::ResourceInputsV1,
            ken_host::CanonicalRequestV1,
        ) -> ken_host::HostDispatchReplyV1,
    ) -> Vec<String> {
        use ken_host::{
            CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1, FsNodeKindV1, HostOpV1,
            ResourceInputsV1,
        };
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let inode = std::fs::metadata(directory).unwrap().ino();
        let entry = |name: &[u8], kind| ken_host::DirEntryV1 {
            name: name.to_vec(),
            kind,
        };
        let listing = vec![
            entry(b"d", FsNodeKindV1::Directory),
            entry(b"e", FsNodeKindV1::Directory),
            entry(b"one", FsNodeKindV1::File),
            entry(b"x", FsNodeKindV1::File),
            entry(b"y", FsNodeKindV1::File),
        ];
        let mut wrong = Vec::new();
        for path in ROOT_SPELLINGS {
            let outcome = dispatch(
                HostOpV1::FsMetadata,
                ResourceInputsV1::None,
                CanonicalRequestV1::FsMetadata {
                    path: path.to_vec(),
                },
            )
            .outcome;
            match &outcome {
                CanonicalOutcomeV1::Success(CanonicalReplyV1::FileMetadata(metadata))
                    if metadata.kind == FsNodeKindV1::Directory
                        && metadata.inode == Some(inode) => {}
                _ => wrong.push(format!("FsMetadata {path:?}: {outcome:?}")),
            }
        }
        for path in ROOT_SPELLINGS {
            let opened = dispatch(
                HostOpV1::FsOpenDirectory,
                ResourceInputsV1::None,
                CanonicalRequestV1::FsOpenDirectory {
                    path: path.to_vec(),
                },
            );
            let Some(token) = opened.resource_token else {
                wrong.push(format!("FsOpenDirectory {path:?}: {:?}", opened.outcome));
                continue;
            };
            let mut entries = Vec::new();
            loop {
                match dispatch(
                    HostOpV1::FsReadDirectoryBatch,
                    ResourceInputsV1::Target(token),
                    CanonicalRequestV1::FsReadDirectoryBatch,
                )
                .outcome
                {
                    CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEntries(batch)) => {
                        entries.extend(batch);
                    }
                    CanonicalOutcomeV1::Success(CanonicalReplyV1::DirectoryEnd) => break,
                    other => {
                        wrong.push(format!("FsReadDirectoryBatch of {path:?}: {other:?}"));
                        break;
                    }
                }
            }
            dispatch(
                HostOpV1::ResourceRelease,
                ResourceInputsV1::Target(token),
                CanonicalRequestV1::ResourceRelease,
            );
            entries.sort_by(|left, right| left.name.cmp(&right.name));
            if entries != listing {
                wrong.push(format!("FsOpenDirectory {path:?} lists {entries:?}"));
            }
        }
        for path in ROOT_SPELLINGS {
            for mode in [ken_host::FsOpenModeV1::Read, ken_host::FsOpenModeV1::Metadata] {
                let opened = dispatch(
                    HostOpV1::FsOpen,
                    ResourceInputsV1::None,
                    CanonicalRequestV1::FsOpen {
                        path: path.to_vec(),
                        mode,
                    },
                );
                match opened.resource_token {
                    Some(token) => {
                        dispatch(
                            HostOpV1::ResourceRelease,
                            ResourceInputsV1::Target(token),
                            CanonicalRequestV1::ResourceRelease,
                        );
                    }
                    None => wrong.push(format!("FsOpen {path:?} {mode:?}: {:?}", opened.outcome)),
                }
            }
        }
        let invalid = io(ken_host::IoErrorIdentityV1::InvalidInput);
        // `scope_bytes` records no permissions, so the root's mode is
        // compared on its own.
        let root_mode = || std::fs::metadata(directory).unwrap().permissions().mode() & 0o7777;
        let mode_before = root_mode();
        let before = scope_bytes(directory);
        for path in ROOT_SPELLINGS {
            let mut rows = vec![
                (
                    HostOpV1::FsRemoveFile,
                    CanonicalRequestV1::FsRemoveFile {
                        path: path.to_vec(),
                    },
                ),
                (
                    HostOpV1::FsRemoveDirectory,
                    CanonicalRequestV1::FsRemoveDirectory {
                        recursive: false,
                        path: path.to_vec(),
                    },
                ),
                (
                    HostOpV1::FsRemoveDirectory,
                    CanonicalRequestV1::FsRemoveDirectory {
                        recursive: true,
                        path: path.to_vec(),
                    },
                ),
                (
                    HostOpV1::FsCreateDirectory,
                    CanonicalRequestV1::FsCreateDirectory {
                        path: path.to_vec(),
                        private: false,
                    },
                ),
                (
                    HostOpV1::FsRename,
                    CanonicalRequestV1::FsRename {
                        source: path.to_vec(),
                        destination: b"moved".to_vec(),
                    },
                ),
                (
                    HostOpV1::FsRename,
                    CanonicalRequestV1::FsRename {
                        source: b"x".to_vec(),
                        destination: path.to_vec(),
                    },
                ),
            ];
            for policy in [
                ken_host::CreatePolicyV1::CreateNew,
                ken_host::CreatePolicyV1::CreateNewPrivate,
                ken_host::CreatePolicyV1::CreateOrTruncate,
                ken_host::CreatePolicyV1::CreateOrKeep,
            ] {
                rows.push((
                    HostOpV1::FsOpen,
                    CanonicalRequestV1::FsOpen {
                        path: path.to_vec(),
                        mode: ken_host::FsOpenModeV1::WriteCreate(policy),
                    },
                ));
            }
            rows.push((
                HostOpV1::FsWriteFile,
                CanonicalRequestV1::FsWriteFile {
                    path: path.to_vec(),
                    create_policy: ken_host::CreatePolicyV1::CreateOrTruncate,
                    bytes: b"z".to_vec(),
                },
            ));
            rows.push((
                HostOpV1::FsAppendFile,
                CanonicalRequestV1::FsAppendFile {
                    path: path.to_vec(),
                    bytes: b"z".to_vec(),
                },
            ));
            for (operation, request) in rows {
                let outcome = dispatch(operation, ResourceInputsV1::None, request.clone()).outcome;
                if file_error_cause(&outcome) != invalid {
                    wrong.push(format!("{request:?}: {outcome:?}"));
                }
            }
        }
        // The root is held, so an owner can be asked for under each spelling.
        for path in ROOT_SPELLINGS {
            for entry in [false, true] {
                let request = CanonicalRequestV1::FsChangeOwner {
                    path: path.to_vec(),
                    owner: ken_host::OwnerNumberV1::Unchanged,
                    group: ken_host::OwnerNumberV1::Unchanged,
                    entry,
                };
                let outcome = dispatch(
                    HostOpV1::FsChangeOwner,
                    ResourceInputsV1::None,
                    request.clone(),
                )
                .outcome;
                if file_error_cause(&outcome).is_some() {
                    wrong.push(format!("{request:?}: {outcome:?}"));
                }
            }
        }
        // The root is held, so its times and its mode change under each spelling.
        for (path, entry) in ROOT_SPELLINGS
            .into_iter()
            .zip([false, true].into_iter().cycle())
        {
            let seconds = i64::try_from(path.len()).unwrap();
            let request = CanonicalRequestV1::FsSetTimes {
                path: path.to_vec(),
                accessed: ken_host::FileTimeV1::Unchanged,
                modified: ken_host::FileTimeV1::At {
                    seconds,
                    nanoseconds: 7,
                },
                entry,
            };
            let outcome = dispatch(
                HostOpV1::FsSetTimes,
                ResourceInputsV1::None,
                request.clone(),
            )
            .outcome;
            let about = std::fs::metadata(directory).unwrap();
            let modified = (about.mtime(), about.mtime_nsec());
            if file_error_cause(&outcome).is_some() || modified != (seconds, 7) {
                wrong.push(format!("{request:?}: {outcome:?}, {modified:?}"));
            }
        }
        let after = scope_bytes(directory);
        if before != after {
            wrong.push(format!("an entry row changed the scope: {before:?} -> {after:?}"));
        }
        let mode_after = root_mode();
        if mode_before != mode_after {
            wrong.push(format!(
                "an entry row changed the root's mode: {mode_before:o} -> {mode_after:o}"
            ));
        }
        // Each row has a mode of its own, and none closes the root to its owner.
        let spellings = ROOT_SPELLINGS
            .into_iter()
            .flat_map(|path| [(path, false), (path, true)]);
        for ((path, entry), mode) in spellings.zip(0o700..) {
            let request = CanonicalRequestV1::FsChangeMode {
                path: path.to_vec(),
                mode,
                entry,
            };
            let outcome = dispatch(
                HostOpV1::FsChangeMode,
                ResourceInputsV1::None,
                request.clone(),
            )
            .outcome;
            let found = root_mode();
            if file_error_cause(&outcome).is_some() || found != u32::from(mode) {
                wrong.push(format!("{request:?}: {outcome:?}, {found:o}"));
            }
        }
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(mode_before))
            .unwrap();
        wrong
    }

    /// Promise class: durable invariant (ADR 0017 §3b: a grant's root is a
    /// directory handle for the granted subtree, so the root is inside its
    /// own grant; RT-FS-AUTHORITY-ROOT-OPEN).
    ///
    /// MEASURED: through the shared typed dispatcher into the interpreter's
    /// production backend over `PosixHost`, with a full-authority root
    /// grant, every `root_target_rows` row holds for the spellings `""`,
    /// `.`, `./` and `././`: metadata is the scope's own directory, a
    /// directory open lists exactly its entries, a read-only open acquires
    /// a handle, and every remove, create, rename, write open, write and
    /// append is Io(InvalidInput) with the scope's bytes and the root's mode
    /// unchanged; both ways to set times and both ways to change a mode
    /// succeed and give the root the time and the mode.
    /// CLAIMED: the interpreter lane resolves a target with no named
    /// component to the grant's root for read-only operations and for a
    /// change of its times or its mode only.
    /// THE GAP: no Ken program is evaluated; FsReadFile on the root is not
    /// a row.
    #[test]
    fn root_target_reads_the_grant_root_and_refuses_entry_operations_in_the_interpreter_lane() {
        let mut lane = Lane::new("root-target");
        let directory = lane.directory.clone();
        let wrong = root_target_rows(&directory, &mut |operation, resource, request| {
            let capability =
                matches!(resource, ken_host::ResourceInputsV1::None).then_some(lane.token);
            let mut backend = InterpreterHostBackend {
                handler: &mut lane.host,
            };
            let reply = ken_host::dispatch_host_op_v1(
                &mut backend,
                &lane.capabilities,
                &lane.revocation,
                &mut lane.resources,
                operation,
                capability,
                resource,
                &request,
            )
            .expect("a root row is a typed host reply");
            eprintln!("interpreter {request:?}: {:?}", reply.outcome);
            reply
        });
        assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
    }

    /// Promise class: durable invariant for the `one/` and `x/` rows (POSIX:
    /// a trailing slash on a non-directory is ENOTDIR); normative
    /// compatibility vector for the `absent/` and `d/` causes, pinned so the
    /// native lane's sibling (`ken-host` abi_v1
    /// `trailing_slash_open_never_reaches_a_regular_file_in_the_native_lane`)
    /// stays equal.
    ///
    /// MEASURED: through the shared typed dispatcher into the interpreter's
    /// production backend, FsOpen in the Read and Metadata modes of `one/`
    /// and `one/.` fails with Io(NotDirectory), and of `d/` succeeds as `d`
    /// does. FsOpen in each WriteCreate policy (CreateNew,
    /// CreateOrTruncate, CreateOrKeep) and in WriteExisting, of `x/` and `x/.` fails with
    /// Io(NotDirectory), of the missing `absent/` with Io(NotFound), and of
    /// `d/` with Io(IsDirectory); the scope's byte state, recorded before
    /// and after each row, is identical. The same CreateOrTruncate open of
    /// `x` without the suffix succeeds and empties `x`.
    /// CLAIMED: the interpreter lane's open-resource path never opens,
    /// truncates or creates a regular file through a target ending in `/`
    /// or `.`.
    /// THE GAP: no Ken program is evaluated; no bytes are written through
    /// an acquired handle.
    #[test]
    fn trailing_slash_open_never_reaches_a_regular_file_in_the_interpreter_lane() {
        let mut lane = Lane::new("open");
        let directory = lane.directory.clone();
        let mut open = |path: &[u8], mode| {
            lane.run(
                ken_host::HostOpV1::FsOpen,
                ken_host::CanonicalRequestV1::FsOpen {
                    path: path.to_vec(),
                    mode,
                },
            )
        };
        let modes = [
            ken_host::FsOpenModeV1::Read,
            ken_host::FsOpenModeV1::Metadata,
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateNew),
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateNewPrivate),
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateOrTruncate),
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateOrKeep),
            ken_host::FsOpenModeV1::WriteExisting,
        ];
        let not_directory = ken_host::IoErrorIdentityV1::NotDirectory;
        let mut rows = Vec::new();
        for (path, read_cause, write_cause) in [
            (b"one/".as_slice(), Some(not_directory), not_directory),
            (b"one/.", Some(not_directory), not_directory),
            (b"x/", Some(not_directory), not_directory),
            (b"x/.", Some(not_directory), not_directory),
            (
                b"absent/",
                Some(ken_host::IoErrorIdentityV1::NotFound),
                ken_host::IoErrorIdentityV1::NotFound,
            ),
            (b"d/", None, ken_host::IoErrorIdentityV1::IsDirectory),
        ] {
            for mode in modes {
                let expected = match mode {
                    ken_host::FsOpenModeV1::WriteCreate(_)
                    | ken_host::FsOpenModeV1::WriteExisting => Some(write_cause),
                    ken_host::FsOpenModeV1::Read | ken_host::FsOpenModeV1::Metadata => read_cause,
                };
                rows.push((path, mode, expected));
            }
        }
        for (path, mode, expected) in rows {
            let before = scope_bytes(&directory);
            let outcome = open(path, mode);
            let after = scope_bytes(&directory);
            eprintln!("interpreter FsOpen {path:?} {mode:?}: {outcome:?}");
            assert_eq!(before, after, "FsOpen {path:?} {mode:?} changed the scope");
            assert_eq!(
                file_error_cause(&outcome),
                expected.map(ken_host::FileErrorCauseV1::Io),
                "FsOpen {path:?} {mode:?}"
            );
        }
        assert!(file_error_cause(&open(b"d", ken_host::FsOpenModeV1::Read)).is_none());
        assert_eq!(std::fs::read(directory.join("x")).unwrap(), b"keep");
        assert!(!directory.join("absent").exists());
        let truncate =
            ken_host::FsOpenModeV1::WriteCreate(ken_host::CreatePolicyV1::CreateOrTruncate);
        assert!(file_error_cause(&open(b"x", truncate)).is_none());
        assert_eq!(std::fs::read(directory.join("x")).unwrap(), b"");
    }
}
