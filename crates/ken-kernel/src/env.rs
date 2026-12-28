//! The local context Γ and the global environment Σ (`11 §3`, §4).
//!
//! - A [`Context`] is an ordered telescope of term variables, each with a type
//!   and optionally a definition (de Bruijn: the most-recently pushed variable
//!   is index `0`). There are no interval/cofibration entries (ADR 0005).
//! - A [`GlobalEnv`] records top-level declarations and their checked
//!   transparent bodies (`11 §4`, `17 §4`). Recursive definitions admitted
//!   by SCT may reference themselves or other members of their group.
//!
//! Admission *checks* (signature type-checking, strict positivity, universe
//! checks) live in [`crate::check`] / [`crate::inductive`]; this module is the
//! pure data structure, lookup, and the type-former/constructor type generation
//! that makes `infer` O(1).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crate::error::{KernelError, KernelResult};
use crate::subst::weaken;
use crate::term::{GlobalId, Level, LevelVar, Term};

/// One entry of Γ: an assumption `x : A`, or a checked local definition
/// `x : A := v` (`11 §3`). `ty` and `value` are scoped in the preceding
/// entries; neither can mention `x`.
#[derive(Clone)]
struct ContextEntry {
    ty: Term,
    value: Option<Term>,
}

/// The local context Γ — a telescope of term variables (`11 §3`), each an
/// assumption or a local definition.
///
/// The newest entry is de Bruijn variable `0`. A type and its definition are
/// one entry, so no truncation or pop can leave a definition attached to
/// another variable. A definition enters only with its value checked: by
/// [`crate::check`]'s `Let` rules, or outside the kernel by
/// [`Context::define`]. Every other extension yields an assumption.
#[derive(Clone, Default)]
pub struct Context {
    /// Shared with the contexts that extend this one, so that entering a binder
    /// copies no type.
    entries: Vec<Arc<ContextEntry>>,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }

    /// A context of assumptions, oldest first: each type is scoped in those
    /// before it.
    pub fn from_types(types: impl IntoIterator<Item = Term>) -> Self {
        let mut ctx = Self::new();
        for ty in types {
            ctx.push(ty);
        }
        ctx
    }

    /// Every variable's declared type, oldest first.
    pub fn types(&self) -> impl ExactSizeIterator<Item = &Term> + DoubleEndedIterator + Clone {
        self.entries.iter().map(|entry| &entry.ty)
    }

    /// Declared type of the variable at `level`, counted from the oldest
    /// entry. [`Context::lookup`] counts from the newest.
    pub fn type_at_level(&self, level: usize) -> Option<&Term> {
        self.entries.get(level).map(|entry| &entry.ty)
    }

    /// Make the existing variable at `level` an assumption of type `ty`.
    pub fn assume_at_level(&mut self, level: usize, ty: Term) {
        self.entries[level] = ContextEntry { ty, value: None }.into();
    }

    /// Number of bindings (the de Bruijn depth).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Extend with the assumption `x : ty` (ty is in the current context).
    pub fn push(&mut self, ty: Term) {
        self.entries.push(ContextEntry { ty, value: None }.into());
    }

    /// Extend with the local definition `x : ty := value`, both in the current
    /// context. The caller has classified `ty` and checked `value` at it.
    pub(crate) fn push_definition(&mut self, ty: Term, value: Term) {
        self.entries.push(
            ContextEntry {
                ty,
                value: Some(value),
            }
            .into(),
        );
    }

    pub fn pop(&mut self) -> Option<Term> {
        self.entries
            .pop()
            .map(|entry| Arc::unwrap_or_clone(entry).ty)
    }

    /// Drop every entry newer than the oldest `len`.
    pub fn truncate(&mut self, len: usize) {
        self.entries.truncate(len);
    }

    fn entry(&self, i: usize) -> Option<&ContextEntry> {
        let level = self.entries.len().checked_sub(i.checked_add(1)?)?;
        self.entries.get(level).map(|entry| &**entry)
    }

    /// Type of de Bruijn variable `i`, or `None` if out of range (raw-wf fail).
    /// Scoped in the entries before `i`.
    pub fn lookup(&self, i: usize) -> Option<&Term> {
        self.entry(i).map(|entry| &entry.ty)
    }

    /// The value of de Bruijn variable `i` weakened to this context, or `None`
    /// when it is an assumption (`17 §3.2`, δ-local).
    pub(crate) fn unfold_definition(&self, i: usize) -> Option<Term> {
        let value = self.entry(i)?.value.as_ref()?;
        Some(weaken(value, (i + 1) as i64))
    }

    /// Extend with a telescope whose entries are stored relative to the
    /// preceding entry (`tel[i]` is in the context of `tel[0..i]` on top of the
    /// current context). The current context must match the telescope's base.
    pub fn extend_tel(&mut self, tel: &[Term]) {
        for t in tel {
            self.push(t.clone());
        }
    }
}

/// Build `Π (x₁:A₁)…(xₙ:Aₙ). body` as a right-nested `Pi`-chain.
///
/// `tel[i]` is in the context of `tel[0..i]`; `body` is in the context of the
/// whole telescope. This is the canonical telescope-to-Π fold used to build
/// type-former and constructor types.
pub fn telescope_to_pi(tel: &[Term], body: Term) -> Term {
    tel.iter()
        .rev()
        .fold(body, |acc, a| Term::pi(a.clone(), acc))
}

/// A primitive reduction rule — the *interface* a primitive registers (`14
/// §5`). K1 defines only the interface; the value model (K3) and kernel API
/// (K-api) elaborate the registered computation. Primitives are opaque
/// constants in K1. Checked surface literals carry separate accounting status:
/// they are values, not primitive operations or assumed postulates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrimReduction {
    /// An opaque primitive type (e.g. `Int : Type 0`) — no reduction.
    OpaqueType,
    /// A checked surface literal whose value is stored by the elaborator side
    /// table. This is not a trusted primitive assumption.
    Literal,
    /// A primitive operation awaiting its registered reduction (K3).
    Op {
        /// Symbolic name, for `trusted_base()` enumeration.
        symbol: &'static str,
    },
}

/// Immutable, kernel-validated NFC String literal payload. Char literals
/// instead use the type-preserving core `Term::IntLit` representation (after
/// scalar validation at registration), with no fresh global to look up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedStringLiteral(pub(crate) String);

impl CheckedStringLiteral {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LiteralCharView {
    char_type: GlobalId,
    operation: GlobalId,
    nil: GlobalId,
    cons: GlobalId,
}

/// A registered decidable-equality certificate for an opaque primitive type
/// (`docs/adr/0013-int-decidable-equality-kernel-posture.md` Layer 1) — the
/// kernel-audited assumption that `eq_op`
/// decides propositional equality at the registered primitive, split into a
/// sound direction (`eq_op` true ⇒ propositionally equal) and a complete
/// direction (propositionally equal ⇒ `eq_op` true). Both `sound` and
/// `complete` are ordinary [`Decl::Opaque`] postulates admitted via
/// [`crate::check::declare_postulate`] (so their types are kernel-checked
/// before being trusted); this struct is only the registry record tying them
/// to the primitive and its equality op.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecEqCert {
    pub eq_op: GlobalId,
    pub sound: GlobalId,
    pub complete: GlobalId,
}

/// A closed literal operation the kernel computes (`16 §2.2`, ADR 0013
/// Layer 2). The variant is the arm; the operation is identified by the
/// [`GlobalId`] it is registered under, never by its symbol. Bool-returning
/// rows carry the registered truth and falsity constructors, which are the
/// reducts; constructor position and name select nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiteralOperation {
    AddInt,
    SubInt,
    MulInt,
    /// Truncated quotient, only for a nonzero divisor.
    DivInt,
    /// Remainder of the truncated quotient, only for a nonzero divisor.
    ModInt,
    EqInt {
        true_id: GlobalId,
        false_id: GlobalId,
    },
    LeqInt {
        true_id: GlobalId,
        false_id: GlobalId,
    },
    /// The registered UInt8 widening (`uint8_to_int`); only the carrier's
    /// own `widen_id` may be registered under it.
    Uint8ToInt,
    /// Checked byte addition: computes only when the sum is at most 255.
    AddUint8,
    /// Byte addition modulo 256.
    WrappingAddUint8,
}

impl LiteralOperation {
    /// The truth and falsity constructors of a Bool-returning row.
    pub fn bool_result(self) -> Option<(GlobalId, GlobalId)> {
        match self {
            Self::EqInt { true_id, false_id } | Self::LeqInt { true_id, false_id } => {
                Some((true_id, false_id))
            }
            _ => None,
        }
    }
}

/// The checked UInt8 literal carrier (`16 §2.2`): the canonical byte literal
/// is `narrow (IntLit n)` with `0 <= n <= 255`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uint8LiteralCarrier {
    pub uint8: GlobalId,
    pub widen: GlobalId,
    pub narrow: GlobalId,
}

/// A constructor of an inductive family (`14 §1`).
///
/// `cₖ : (Δₖ) → D Δ_p t̄ₖ`. The `args` telescope `Δₖ` and the `target_indices`
/// `t̄ₖ` are stored relative to `Δ_p` (and `t̄ₖ` may additionally reference the
/// args, e.g. `Vec`'s `suc n` index). [`ConstructorDecl::type_`] is the fully
/// expanded `Π Δ_p. Π Δₖ. D Δ_p t̄ₖ`, generated at admission for O(1) `infer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstructorDecl {
    pub id: GlobalId,
    /// `Δₖ` — constructor argument telescope, relative to `Δ_p`.
    pub args: Vec<Term>,
    /// `t̄ₖ` — the index instance the constructor targets, relative to
    /// `Δ_p + Δₖ`.
    pub target_indices: Vec<Term>,
    /// `Π Δ_p. Π Δₖ. D Δ_p t̄ₖ` — the constructor's full type (level-polymorphic
    /// in the family's level params).
    pub type_: Term,
    /// Positions `j` in `args` whose type is a recursive occurrence of `D`
    /// (used to insert induction hypotheses in ι, `14 §7.3`).
    pub recursive_positions: Vec<usize>,
}

/// Whether an inductive family's parameter is known to occur only in strictly
/// positive positions in the declaration admitted by the kernel.
///
/// This is deliberately a two-point, fail-closed classification: any
/// unsupported or negative use is [`ParameterPolarity::NonPositive`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterPolarity {
    StrictlyPositive,
    NonPositive,
}

/// Leaf sort of a generated source-indexed `All` support family (`14 §3.2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AllSupportSort {
    Type,
    Omega,
}

/// An inductive family declaration (`14 §1`).
///
/// `data D (Δ_p) : (Δ_i) → Type ℓ where cₖ : (Δₖ) → D Δ_p t̄ₖ`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InductiveDecl {
    pub id: GlobalId,
    /// Level parameters abstracted by the family (`12 §4`); empty if mono-level.
    pub level_params: Vec<LevelVar>,
    /// `Δ_p` — parameters, fixed across the family. Relative to the empty
    /// term context (only level params are in scope).
    pub params: Vec<Term>,
    /// Polarity of each parameter in `params`, derived and recorded during
    /// admission. Consumers must treat `NonPositive` and missing entries as
    /// fail-closed.
    pub parameter_polarities: Vec<ParameterPolarity>,
    /// `Δ_i` — indices, may vary per constructor. Relative to `Δ_p`.
    pub indices: Vec<Term>,
    /// `ℓ` — the family's universe level (may mention `level_params`).
    pub level: Level,
    /// Constructors in declaration order.
    pub constructors: Vec<ConstructorDecl>,
    /// `Π Δ_p. Π Δ_i. Type ℓ` — the type former's full type (level-polymorphic).
    pub former_type: Term,
}

/// A top-level declaration in `Σ` (`11 §4`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decl {
    /// `c : A := t` — transparent definition, δ-unfoldable. Non-recursive in
    /// K1 (acyclic env); general recursive δ is K2c (`11 §4`).
    Transparent {
        id: GlobalId,
        level_params: Vec<LevelVar>,
        ty: Term,
        body: Term,
    },
    /// `c : A` — opaque constant / postulate; blocks δ (`11 §4`).
    Opaque {
        id: GlobalId,
        /// Required human-readable audit label. This is provenance metadata,
        /// not declaration identity, and no kernel judgment may inspect it.
        name: String,
        level_params: Vec<LevelVar>,
        ty: Term,
    },
    /// `data D …` — an inductive family; carries its constructors and the
    /// generated former type.
    Inductive(InductiveDecl),
    /// `c : A := prim p` — a primitive type/operation, opaque + registered
    /// reduction (`14 §5`). K1: interface only.
    Primitive {
        id: GlobalId,
        level_params: Vec<LevelVar>,
        ty: Term,
        reduction: PrimReduction,
    },
}

/// Kernel-recorded admission route for an opaque declaration. A barrier fold
/// has no entry, even though it appears in `trusted_base()` on the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpaqueUpgradeOrigin {
    StagedPlaceholder,
    PostulateAssumption,
}

impl Decl {
    pub fn id(&self) -> GlobalId {
        match self {
            Decl::Transparent { id, .. } | Decl::Opaque { id, .. } | Decl::Primitive { id, .. } => {
                *id
            }
            Decl::Inductive(d) => d.id,
        }
    }

    /// The level parameters abstracted by this declaration.
    pub fn level_params(&self) -> &[LevelVar] {
        match self {
            Decl::Transparent { level_params, .. }
            | Decl::Opaque { level_params, .. }
            | Decl::Primitive { level_params, .. } => level_params,
            Decl::Inductive(d) => &d.level_params,
        }
    }

    /// Is this a transparent (δ-unfoldable) definition?
    pub fn is_transparent(&self) -> bool {
        matches!(self, Decl::Transparent { .. })
    }
}

/// Identity of one environment instance, independent of its declaration IDs.
/// Moves preserve it; cloning mints a distinct identity, even when the cloned
/// declarations and allocator state are byte-identical to their source.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct EnvInstance(u64);

impl EnvInstance {
    fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Default for EnvInstance {
    fn default() -> Self {
        Self::fresh()
    }
}

impl Clone for EnvInstance {
    fn clone(&self) -> Self {
        Self::fresh()
    }
}

/// Set once the environment was asked about a left-out number. Clones share it,
/// so that a trial on a clone which is then thrown away counts too.
#[derive(Clone, Debug, Default)]
struct AskedForLeftOut(Arc<AtomicBool>);

/// Allocation history at an environment prefix boundary, used to refuse marks
/// whose GlobalIds were removed and later reallocated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AllocationPrefixGeneration {
    Empty,
    Allocated(u64),
}

/// The global environment `Σ` — checked declarations plus SCT-admitted
/// recursive bodies (`11 §4`, `17 §4`).
#[derive(Clone, Debug, Default)]
pub struct GlobalEnv {
    instance: EnvInstance,
    decls: Vec<Decl>,
    by_id: HashMap<GlobalId, usize>,
    /// Incarnation token for each allocated GlobalId, in allocation order.
    /// Truncated with the allocator; the token source itself is never rewound.
    prefix_generations: Vec<u64>,
    next_prefix_generation: u64,
    /// Only staged placeholders and checked postulate assumptions may receive
    /// a body. Recorded by identity at creation, never inferred from a name,
    /// `Decl::Opaque`, or the derived trusted-base inventory.
    opaque_upgrade_origins: HashMap<GlobalId, OpaqueUpgradeOrigin>,
    /// Transparent constants on cycles of the current transparent-body graph.
    /// Derived from bodies, never from the admission route or declaration name.
    recursive_transparent: BTreeSet<GlobalId>,
    /// SCT-certified strict diagonal positions, in the declared Π telescope.
    /// Missing for raw unchecked transparent installs; conversion fails closed.
    sct_decreasing: HashMap<GlobalId, BTreeSet<usize>>,
    /// Target id → transparent constants whose bodies mention `Const` of that
    /// id. Include opaque targets: a group placeholder may later be upgraded.
    referrers: HashMap<GlobalId, HashSet<GlobalId>>,
    /// Transparent id → all `Const` ids in its body (one scan at admission).
    body_refs: HashMap<GlobalId, HashSet<GlobalId>>,
    /// Constructor id → (index into `decls`, index into the inductive's
    /// constructors).
    ctor_index: HashMap<GlobalId, (usize, usize)>,
    next_id: u32,
    /// Numbers that [`GlobalEnv::leave_out`] gave out, as ranges in order, none
    /// next to another. No judgment reads them.
    left_out: Vec<(u32, u32)>,
    asked_for_left_out: AskedForLeftOut,
    /// `(host former, positive parameter, leaf sort) -> generated All family`.
    /// These entries are installed only after the complete host transaction
    /// succeeds; callers cannot mark declarations as terminal support.
    all_supports: HashMap<(GlobalId, usize, AllSupportSort), GlobalId>,
    /// Kernel-originated terminal support families. They remain ordinary
    /// inductives but never re-enter host support generation or the enclosing-
    /// former lookup (`14 §1`, §3.2).
    terminal_supports: HashSet<GlobalId>,
    /// Fixed first-order host-to-support relation, retained for audit and
    /// conformance at the actual environment-carrier boundary.
    support_edges: HashMap<GlobalId, Vec<GlobalId>>,
    /// The prelude `Top : Ω_0` constant (`16 §1.3`) — the truth proposition,
    /// produced by Eq-by-type where no conjunct remains, and the canonical
    /// "trivial proof" target. Set by [`GlobalEnv::new`].
    top_id: Option<GlobalId>,
    /// The prelude `Bottom : Ω_0` constant (`16 §1.3`) — the falsity
    /// proposition, produced by Eq-by-type's different-constructor case
    /// (`Eq (D …) (c_k …) (c_l …) ⇝ Bottom`). Set by [`GlobalEnv::new`].
    bottom_id: Option<GlobalId>,
    /// The prelude `tt : Top` constant (`16 §1.3`, K5) — `Top`'s sole
    /// introduction, the canonical proof of a goal that reduced to `Top`.
    /// Set by [`GlobalEnv::new`].
    tt_id: Option<GlobalId>,
    /// Registered decidable-equality certificates
    /// (`docs/adr/0013-int-decidable-equality-kernel-posture.md` Layer 1),
    /// keyed by the primitive type's [`GlobalId`]. General, opt-in,
    /// per-primitive — an unregistered primitive has no entry here and its
    /// `Eq` stays neutral exactly as before (`obs.rs`'s fail-safe default is
    /// untouched by this registry).
    deceq_certs: HashMap<GlobalId, DecEqCert>,
    /// The primitive type `Term::IntLit` terms belong to
    /// (`docs/adr/0013-int-decidable-equality-kernel-posture.md` Layer 2),
    /// set once by [`crate::check::register_checked_int_lit_carrier`]. `None` until
    /// registered — bookkeeping metadata (like `deceq_certs`), never a
    /// `trusted_base()` member.
    int_lit_ty: Option<GlobalId>,
    /// The `Unit` family (`17 §2` Unit-η), set once by
    /// [`crate::check::register_unit_type`]. `None` until registered, and
    /// then no `data` family has η, which is `14 §4`'s default for `data`.
    unit_type: Option<GlobalId>,
    /// K3 literal views: source syntax is validated against declared carriers
    /// before its immutable value is installed; never sourced from side tables
    /// supplied at conversion time.
    literal_char_view: Option<LiteralCharView>,
    checked_string_carrier: Option<GlobalId>,
    checked_char_carrier: Option<GlobalId>,
    checked_literals: HashMap<GlobalId, CheckedStringLiteral>,
    /// The checked UInt8 literal carrier, set once by
    /// [`crate::check::register_uint8_literal_carrier`].
    uint8_literal_carrier: Option<Uint8LiteralCarrier>,
    /// Closed literal operations keyed by the registered operation's
    /// identity ([`crate::check::register_literal_operation`]).
    literal_operations: HashMap<GlobalId, LiteralOperation>,
    /// At most one truth constructor per two-constructor Bool inductive,
    /// keyed by the inductive's identity. Literal operations and
    /// decidable-equality certificates must agree with it in either
    /// registration order (`16 §2.2`).
    truth_constructors: HashMap<GlobalId, GlobalId>,
}

// Value equality compares checked declarations and indexes, not transaction
// capabilities. The ownership token and allocation-history tokens are
// deliberately excluded: cloning preserves the checked environment while it
// mints a different owner. Destructuring every field makes additions a review
// point.
impl PartialEq for GlobalEnv {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            instance: _,
            decls,
            by_id,
            opaque_upgrade_origins,
            recursive_transparent,
            sct_decreasing,
            referrers,
            body_refs,
            ctor_index,
            next_id,
            left_out,
            // What was asked is no part of what is declared.
            asked_for_left_out: _,
            prefix_generations: _,
            next_prefix_generation: _,
            all_supports,
            terminal_supports,
            support_edges,
            top_id,
            bottom_id,
            tt_id,
            deceq_certs,
            int_lit_ty,
            unit_type,
            literal_char_view,
            checked_string_carrier,
            checked_char_carrier,
            checked_literals,
            uint8_literal_carrier,
            literal_operations,
            truth_constructors,
        } = self;
        decls == &other.decls
            && by_id == &other.by_id
            && opaque_upgrade_origins == &other.opaque_upgrade_origins
            && recursive_transparent == &other.recursive_transparent
            && sct_decreasing == &other.sct_decreasing
            && referrers == &other.referrers
            && body_refs == &other.body_refs
            && ctor_index == &other.ctor_index
            && next_id == &other.next_id
            && left_out == &other.left_out
            && all_supports == &other.all_supports
            && terminal_supports == &other.terminal_supports
            && support_edges == &other.support_edges
            && top_id == &other.top_id
            && bottom_id == &other.bottom_id
            && tt_id == &other.tt_id
            && deceq_certs == &other.deceq_certs
            && int_lit_ty == &other.int_lit_ty
            && unit_type == &other.unit_type
            && literal_char_view == &other.literal_char_view
            && checked_string_carrier == &other.checked_string_carrier
            && checked_char_carrier == &other.checked_char_carrier
            && checked_literals == &other.checked_literals
            && uint8_literal_carrier == &other.uint8_literal_carrier
            && literal_operations == &other.literal_operations
            && truth_constructors == &other.truth_constructors
    }
}

impl Eq for GlobalEnv {}

/// A read-only view for normalization. It cannot be mutated in place. A clone
/// of it is an ordinary environment in which the listed constants are opaque:
/// admission into such a clone is sound (a checked body exists in the source
/// environment), and `trusted_base()` there reports each folded constant as
/// opaque.
pub struct BarrierEnv(GlobalEnv);

impl std::ops::Deref for BarrierEnv {
    type Target = GlobalEnv;

    fn deref(&self) -> &GlobalEnv {
        &self.0
    }
}

impl GlobalEnv {
    /// Private transaction ownership identity, not a declaration ID.
    pub(crate) fn instance_id(&self) -> u64 {
        self.instance.0
    }

    /// Return a read-only normalization view, folding selected transparent
    /// declarations at their existing indices. The view only reduces less than
    /// this environment. A clone of the view is an ordinary mutable
    /// environment: folded constants become reported opaque assumptions, not
    /// unchecked transparent bodies.
    pub fn with_recursion_barriers(&self, ids: &[GlobalId]) -> KernelResult<BarrierEnv> {
        for &id in ids {
            if !matches!(self.lookup(id), Some(Decl::Transparent { .. })) {
                return Err(KernelError::IllFormedDecl(
                    "normalization barrier requires a transparent declaration".into(),
                ));
            }
        }
        let mut view = self.clone();
        let mut seen = HashSet::new();
        for &id in ids {
            if !seen.insert(id) {
                continue;
            }
            let idx = view.by_id[&id];
            let Decl::Transparent {
                level_params, ty, ..
            } = &view.decls[idx]
            else {
                unreachable!("prevalidated barrier is transparent")
            };
            let folded = Decl::Opaque {
                id,
                name: "normalization barrier".into(),
                level_params: level_params.clone(),
                ty: ty.clone(),
            };
            view.decls[idx] = folded;
            // A folded checked body is never a fresh admission hole.
            view.opaque_upgrade_origins.remove(&id);
            for target in view.body_refs.remove(&id).expect("transparent body index") {
                if let Some(sources) = view.referrers.get_mut(&target) {
                    sources.remove(&id);
                    if sources.is_empty() {
                        view.referrers.remove(&target);
                    }
                }
            }
            view.sct_decreasing.remove(&id);
        }
        view.recompute_transparent_cycles();
        Ok(BarrierEnv(view))
    }

    pub fn new() -> Self {
        let mut env = Self::default();
        // K2 prelude — the truth/falsity propositions as direct `Ω_0`
        // constants (`16 §1.3`; the unsound general `Up : Type → Ω` coercion is
        // dropped, so these are standalone declarations, not wrappings). They
        // are kernel vocabulary (like `Type`/`Ω`), kept out of `trusted_base`.
        env.bottom_id = Some(env.declare_prelude_const("Bottom", Term::Omega(Level::zero())));
        env.top_id = Some(env.declare_prelude_const("Top", Term::Omega(Level::zero())));
        // K5: `tt : Top` — `Top`'s sole inhabitant, a genuine sub-singleton
        // admissible in Ω (`16 §1.1`). Typed at `Top` itself (not `Ω_0`), so
        // this must come after `top_id` is set.
        let top = Term::Const {
            id: env.top_id.expect("top_id just set"),
            level_args: Vec::new(),
        };
        env.tt_id = Some(env.declare_prelude_const("tt", top));
        env
    }

    /// Declare a prelude constant `c : ty` (opaque, no δ). Used only by
    /// [`new`] for `Top`/`Bottom` (`ty = Ω_0`) and `tt` (`ty = Top`). The
    /// caller is responsible for `ty` being well-formed without running the
    /// check pipeline (both uses here are, by the `Omega`-formation and
    /// sub-singleton-in-Ω rules, `16 §1.1`).
    fn declare_prelude_const(&mut self, name: &str, ty: Term) -> GlobalId {
        let id = self.fresh_id();
        self.add_decl(Decl::Opaque {
            id,
            name: name.to_string(),
            level_params: Vec::new(),
            ty,
        });
        id
    }

    /// The prelude `Top : Ω_0` constant id (`16 §1.3`); always present after
    /// [`GlobalEnv::new`].
    pub fn top_id(&self) -> GlobalId {
        self.top_id
            .expect("prelude Top is declared in GlobalEnv::new")
    }

    /// The prelude `Bottom : Ω_0` constant id (`16 §1.3`); always present after
    /// [`GlobalEnv::new`].
    pub fn bottom_id(&self) -> GlobalId {
        self.bottom_id
            .expect("prelude Bottom is declared in GlobalEnv::new")
    }

    /// The prelude `tt : Top` constant id (`16 §1.3`, K5); always present
    /// after [`GlobalEnv::new`].
    pub fn tt_id(&self) -> GlobalId {
        self.tt_id
            .expect("prelude tt is declared in GlobalEnv::new")
    }

    /// Is `id` one of the prelude `Top`/`Bottom`/`tt` constants?
    fn is_prelude(&self, id: GlobalId) -> bool {
        self.top_id == Some(id) || self.bottom_id == Some(id) || self.tt_id == Some(id)
    }

    /// Allocate a fresh, unused [`GlobalId`]. Used during admission so a
    /// family's constructors can reference the family before it is committed.
    pub fn fresh_id(&mut self) -> GlobalId {
        debug_assert_eq!(self.prefix_generations.len(), self.next_id as usize);
        let generation = self.next_prefix_generation;
        let next_generation = generation
            .checked_add(1)
            .expect("environment allocation generations exhausted");
        let id = GlobalId(self.next_id);
        self.next_id += 1;
        self.next_prefix_generation = next_generation;
        self.prefix_generations.push(generation);
        id
    }

    /// Give out `count` numbers for declarations that the caller knows to exist
    /// and does not have admitted. They stay unknown here like any other number
    /// without a declaration. But where the answer about one of them would be
    /// "no", the environment notes that it was asked, because the answer about
    /// the declaration itself could be another: see
    /// [`GlobalEnv::asked_for_left_out`].
    pub fn leave_out(&mut self, count: u32) {
        let first = self.next_id;
        for _ in 0..count {
            self.fresh_id();
        }
        match self.left_out.last_mut() {
            _ if count == 0 => {}
            Some((_, end)) if *end == first => *end = self.next_id,
            _ => self.left_out.push((first, self.next_id)),
        }
    }

    /// Whether this environment or a clone of it answered "no" about a number
    /// that was left out. If not, every answer so far was the one that an
    /// environment with these declarations gives.
    pub fn asked_for_left_out(&self) -> bool {
        self.asked_for_left_out.0.load(Ordering::Relaxed)
    }

    /// Every function that answers "no" about `id` calls this first.
    fn note_unknown(&self, id: GlobalId) {
        let after = self.left_out.partition_point(|(first, _)| *first <= id.0);
        if after > 0 && id.0 < self.left_out[after - 1].1 {
            self.asked_for_left_out.0.store(true, Ordering::Relaxed);
        }
    }

    /// `found`, or a noted "no" about `id`.
    fn known<T>(&self, id: GlobalId, found: Option<T>) -> Option<T> {
        if found.is_none() {
            self.note_unknown(id);
        }
        found
    }

    /// Numbers from `next_id` on can be given out again, for anything.
    fn forget_left_out_after_rewind(&mut self) {
        while let Some((first, end)) = self.left_out.last_mut() {
            if *first < self.next_id {
                *end = (*end).min(self.next_id);
                break;
            }
            self.left_out.pop();
        }
    }

    /// Allocation incarnation at one prefix boundary. `None` means the
    /// requested nonempty prefix is not present in this environment.
    pub(crate) fn allocation_prefix_generation_at(
        &self,
        boundary: GlobalId,
    ) -> Option<AllocationPrefixGeneration> {
        match boundary.0.checked_sub(1) {
            None => Some(AllocationPrefixGeneration::Empty),
            Some(last_id) => self
                .prefix_generations
                .get(last_id as usize)
                .copied()
                .map(AllocationPrefixGeneration::Allocated),
        }
    }

    /// Commit an already-checked declaration. The caller is responsible for
    /// having run the admission checks (`crate::check`). External callers
    /// cannot bypass checked admission by installing a transparent body:
    ///
    /// ```compile_fail
    /// use ken_kernel::{Decl, GlobalEnv, Level, Term};
    /// let mut env = GlobalEnv::new();
    /// let id = env.fresh_id();
    /// env.add_decl(Decl::Transparent {
    ///     id, level_params: vec![], ty: Term::Type(Level::zero()),
    ///     body: Term::Type(Level::zero()),
    /// });
    /// ```
    pub(crate) fn add_decl(&mut self, decl: Decl) -> GlobalId {
        let id = decl.id();
        let idx = self.decls.len();
        self.decls.push(decl);
        self.by_id.insert(id, idx);
        if self.decls[idx].is_transparent() {
            self.mark_new_transparent_cycles(id);
        }
        if let Decl::Inductive(ind) = &self.decls[idx] {
            for (ci, c) in ind.constructors.iter().enumerate() {
                self.ctor_index.insert(c.id, (idx, ci));
            }
        }
        id
    }

    fn record_opaque_upgrade_origin(&mut self, id: GlobalId, origin: OpaqueUpgradeOrigin) {
        assert!(
            matches!(self.lookup(id), Some(Decl::Opaque { .. }))
                && !self.opaque_upgrade_origins.contains_key(&id),
            "only a fresh opaque declaration may acquire upgrade eligibility"
        );
        self.opaque_upgrade_origins.insert(id, origin);
    }

    pub(crate) fn record_staged_placeholder(&mut self, id: GlobalId) {
        self.record_opaque_upgrade_origin(id, OpaqueUpgradeOrigin::StagedPlaceholder);
    }

    pub(crate) fn record_postulate_assumption(&mut self, id: GlobalId) {
        self.record_opaque_upgrade_origin(id, OpaqueUpgradeOrigin::PostulateAssumption);
    }

    pub(crate) fn is_upgradable_opaque(&self, id: GlobalId) -> bool {
        self.known(id, self.opaque_upgrade_origins.get(&id))
            .is_some()
            && matches!(self.lookup(id), Some(Decl::Opaque { .. }))
    }

    /// Read-only declaration sequence in publication order.
    pub fn declarations(&self) -> &[Decl] {
        &self.decls
    }

    /// Next allocator position, exposed for atomic-admission conformance.
    pub fn next_global_id(&self) -> GlobalId {
        GlobalId(self.next_id)
    }

    /// Generated `All` family for one checked-positive host carrier.
    pub fn all_support(
        &self,
        host: GlobalId,
        parameter: usize,
        sort: AllSupportSort,
    ) -> Option<GlobalId> {
        let found = self.all_supports.get(&(host, parameter, sort)).copied();
        self.known(host, found)
    }

    /// Fixed terminal-support children of a host declaration.
    pub fn all_supports_for(&self, host: GlobalId) -> &[GlobalId] {
        self.known(host, self.support_edges.get(&host))
            .map_or(&[], Vec::as_slice)
    }

    /// Kernel-recorded origin of a generated terminal support family.
    pub fn all_support_origin(
        &self,
        family: GlobalId,
    ) -> Option<(GlobalId, usize, AllSupportSort)> {
        let found = self
            .all_supports
            .iter()
            .find_map(|(&(host, parameter, sort), &candidate)| {
                (candidate == family).then_some((host, parameter, sort))
            });
        self.known(family, found)
    }

    /// Whether kernel provenance classifies an inductive as terminal support.
    pub fn is_terminal_support(&self, family: GlobalId) -> bool {
        self.known(family, self.terminal_supports.get(&family))
            .is_some()
    }

    pub(crate) fn register_all_supports(
        &mut self,
        host: GlobalId,
        supports: Vec<(usize, AllSupportSort, GlobalId)>,
    ) {
        let mut edges = Vec::with_capacity(supports.len());
        for (parameter, sort, family) in supports {
            self.all_supports.insert((host, parameter, sort), family);
            self.terminal_supports.insert(family);
            edges.push(family);
        }
        self.support_edges.insert(host, edges);
    }

    pub fn lookup(&self, id: GlobalId) -> Option<&Decl> {
        self.known(id, self.by_id.get(&id)).map(|&i| &self.decls[i])
    }

    /// Remove the most-recently added declaration. Reindexes lookup maps and
    /// removes registry entries that refer to the popped [`GlobalId`], so the
    /// id and every kernel-owned index are safe to reuse.
    ///
    /// ```compile_fail
    /// use ken_kernel::GlobalEnv;
    /// let mut env = GlobalEnv::new();
    /// let _ = env.remove_last();
    /// ```
    pub(crate) fn remove_last(&mut self) -> Option<Decl> {
        let decl = self.decls.pop()?;
        self.by_id.remove(&decl.id());
        self.opaque_upgrade_origins.remove(&decl.id());
        if let Decl::Inductive(ind) = &decl {
            for c in &ind.constructors {
                self.ctor_index.remove(&c.id);
            }
        }
        // Declarations receive consecutive ids, and an inductive's family id
        // precedes all of its constructor ids. Rewind to the declaration's id
        // so provisional admission rollback restores the allocator as well as
        // the lookup tables.
        self.next_id = self.next_id.min(decl.id().0);
        self.prefix_generations.truncate(self.next_id as usize);
        self.forget_left_out_after_rewind();
        self.top_id = self.top_id.filter(|id| *id != decl.id());
        self.bottom_id = self.bottom_id.filter(|id| *id != decl.id());
        self.tt_id = self.tt_id.filter(|id| *id != decl.id());
        self.deceq_certs.retain(|prim_ty, cert| {
            *prim_ty != decl.id()
                && cert.eq_op != decl.id()
                && cert.sound != decl.id()
                && cert.complete != decl.id()
        });
        if self.int_lit_ty == Some(decl.id()) {
            self.int_lit_ty = None;
        }
        if self.unit_type == Some(decl.id()) {
            self.unit_type = None;
        }
        self.literal_char_view = self.literal_char_view.take().filter(|view| {
            view.char_type != decl.id()
                && view.operation != decl.id()
                && view.nil != decl.id()
                && view.cons != decl.id()
        });
        self.checked_string_carrier = self
            .checked_string_carrier
            .filter(|carrier| *carrier != decl.id());
        self.checked_char_carrier = self
            .checked_char_carrier
            .filter(|carrier| *carrier != decl.id());
        self.terminal_supports.remove(&decl.id());
        self.support_edges.retain(|host, supports| {
            if *host == decl.id() {
                return false;
            }
            supports.retain(|family| *family != decl.id());
            true
        });
        self.all_supports
            .retain(|(host, _, _), family| *host != decl.id() && *family != decl.id());
        self.checked_literals.remove(&decl.id());
        // A removed inductive takes its constructors with it, so a literal
        // registration naming any of them, or a truth record keyed on the
        // inductive, must not survive to bind a reused id.
        let removed_ctors: Vec<GlobalId> = match &decl {
            Decl::Inductive(ind) => ind.constructors.iter().map(|c| c.id).collect(),
            _ => Vec::new(),
        };
        let removed = |id: GlobalId| id == decl.id() || removed_ctors.contains(&id);
        self.uint8_literal_carrier = self.uint8_literal_carrier.filter(|carrier| {
            !removed(carrier.uint8) && !removed(carrier.widen) && !removed(carrier.narrow)
        });
        self.literal_operations.retain(|op, kind| {
            !removed(*op)
                && kind
                    .bool_result()
                    .is_none_or(|(t, f)| !removed(t) && !removed(f))
        });
        self.truth_constructors
            .retain(|ind, truth| !removed(*ind) && !removed(*truth));
        self.sct_decreasing.remove(&decl.id());
        self.referrers.remove(&decl.id());
        if let Decl::Transparent { id, .. } = &decl {
            let refs = self
                .body_refs
                .remove(id)
                .expect("transparent body has ref index");
            for target in refs {
                if let Some(sources) = self.referrers.get_mut(&target) {
                    sources.remove(id);
                    if sources.is_empty() {
                        self.referrers.remove(&target);
                    }
                }
            }
        }
        if self.recursive_transparent.remove(&decl.id()) {
            self.recompute_transparent_cycles();
        }
        Some(decl)
    }

    /// Release a fresh family id whose fallible specification builder returned
    /// before a declaration was installed. Only kernel admission may rewind.
    pub(crate) fn release_unused_id(&mut self, mark: GlobalId) {
        debug_assert!(self.by_id.keys().all(|id| id.0 < mark.0));
        self.next_id = mark.0;
        self.prefix_generations.truncate(mark.0 as usize);
        self.forget_left_out_after_rewind();
    }

    /// The (level_params, type) of a const/former/primitive use, for `infer`.
    /// For an inductive former this is the `former_type`; for a constructor use
    /// [`GlobalEnv::constructor`] is used instead.
    pub fn const_type(&self, id: GlobalId) -> Option<(&[LevelVar], Term)> {
        self.const_type_ref(id)
            .map(|(level_params, ty)| (level_params, ty.clone()))
    }

    /// [`GlobalEnv::const_type`], borrowed.
    pub(crate) fn const_type_ref(&self, id: GlobalId) -> Option<(&[LevelVar], &Term)> {
        Some(match self.lookup(id)? {
            Decl::Transparent {
                level_params, ty, ..
            }
            | Decl::Opaque {
                level_params, ty, ..
            }
            | Decl::Primitive {
                level_params, ty, ..
            } => (level_params, ty),
            Decl::Inductive(ind) => (&ind.level_params, &ind.former_type),
        })
    }

    /// Whether `id` lies on a cycle of references between transparent bodies.
    /// This is not an SCT/admission-route flag: an acyclic group member is false.
    pub fn is_recursive_transparent(&self, id: GlobalId) -> bool {
        self.known(id, self.recursive_transparent.get(&id))
            .is_some()
    }

    /// Positions witnessed by the exact SCT closure during checked admission.
    /// `None` is not an empty proof: the body was installed outside the gate.
    pub(crate) fn sct_decreasing_positions(&self, id: GlobalId) -> Option<&BTreeSet<usize>> {
        self.known(id, self.sct_decreasing.get(&id))
    }

    pub(crate) fn install_sct_decreasing(
        &mut self,
        positions: BTreeMap<GlobalId, BTreeSet<usize>>,
    ) {
        self.sct_decreasing.extend(positions);
    }

    /// An added transparent body introduces cycles only through its own id.
    /// Traverse its incoming edges first: acyclic definitions in a long
    /// dependency chain have no referrers and cost just one body scan.
    fn mark_new_transparent_cycles(&mut self, id: GlobalId) {
        let Some(Decl::Transparent { body, .. }) = self.lookup(id) else {
            return;
        };
        let mut refs = HashSet::new();
        let mut terms = vec![body];
        while let Some(term) = terms.pop() {
            if let Term::Const { id: target, .. } = term {
                refs.insert(*target);
            }
            terms.extend(term.children());
        }
        for &target in &refs {
            self.referrers.entry(target).or_default().insert(id);
        }
        self.body_refs.insert(id, refs);

        // Nonempty backward reach: id is visited iff a cycle passes through it.
        let mut back = HashSet::new();
        let mut pending: Vec<GlobalId> = self
            .referrers
            .get(&id)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        while let Some(node) = pending.pop() {
            if back.insert(node) {
                pending.extend(self.referrers.get(&node).into_iter().flatten().copied());
            }
        }
        if !back.contains(&id) {
            return;
        }
        // Forward reach only inside the backward set marks precisely nodes
        // on cycles through id; previously marked components remain intact.
        let mut on_cycle = HashSet::new();
        let mut pending = vec![id];
        while let Some(node) = pending.pop() {
            if on_cycle.insert(node) {
                for target in self.body_refs.get(&node).into_iter().flatten() {
                    if back.contains(target) {
                        pending.push(*target);
                    }
                }
            }
        }
        self.recursive_transparent.extend(on_cycle);
    }

    /// A rare rollback of a cyclic member can split an existing component.
    /// Rebuild the cycle set by two iterative Kosaraju passes, including
    /// singleton components only when they have an explicit self-edge.
    fn recompute_transparent_cycles(&mut self) {
        let nodes: Vec<_> = self
            .decls
            .iter()
            .filter(|d| d.is_transparent())
            .map(Decl::id)
            .collect();
        let transparent: HashSet<_> = nodes.iter().copied().collect();
        let graph: HashMap<_, _> = nodes
            .iter()
            .map(|&id| {
                let refs = self
                    .body_refs
                    .get(&id)
                    .expect("transparent body has ref index");
                (
                    id,
                    refs.iter()
                        .copied()
                        .filter(|target| transparent.contains(target))
                        .collect::<HashSet<_>>(),
                )
            })
            .collect();
        let mut reverse: HashMap<GlobalId, Vec<GlobalId>> = HashMap::new();
        for (&from, to) in &graph {
            for &id in to {
                reverse.entry(id).or_default().push(from);
            }
        }
        let mut seen = HashSet::new();
        let mut finish = Vec::new();
        for id in nodes {
            let mut pending = vec![(id, false)];
            while let Some((node, expanded)) = pending.pop() {
                if expanded {
                    finish.push(node);
                } else if seen.insert(node) {
                    pending.push((node, true));
                    pending.extend(graph[&node].iter().map(|&child| (child, false)));
                }
            }
        }
        self.recursive_transparent.clear();
        seen.clear();
        while let Some(id) = finish.pop() {
            if !seen.insert(id) {
                continue;
            }
            let mut component = vec![id];
            let mut pending = vec![id];
            while let Some(node) = pending.pop() {
                for &parent in reverse.get(&node).into_iter().flatten() {
                    if seen.insert(parent) {
                        component.push(parent);
                        pending.push(parent);
                    }
                }
            }
            if component.len() > 1 || graph[&id].contains(&id) {
                self.recursive_transparent.extend(component);
            }
        }
    }

    /// Indexed references from one transparent body, for checked upgrades.
    /// The index also records edges to targets that are still opaque.
    pub(crate) fn transparent_body_refs(&self, id: GlobalId) -> Option<&HashSet<GlobalId>> {
        self.known(id, self.body_refs.get(&id))
    }

    /// The body of a transparent definition, for δ-unfolding (`11 §4`).
    pub fn transparent_body(&self, id: GlobalId) -> Option<(Vec<LevelVar>, Term)> {
        self.transparent_body_ref(id)
            .map(|(level_params, body)| (level_params.to_vec(), body.clone()))
    }

    /// [`GlobalEnv::transparent_body`], borrowed.
    pub(crate) fn transparent_body_ref(&self, id: GlobalId) -> Option<(&[LevelVar], &Term)> {
        match self.lookup(id)? {
            Decl::Transparent {
                level_params, body, ..
            } => Some((level_params, body)),
            _ => None,
        }
    }

    /// The inductive family declaration, if `id` is an inductive former.
    pub fn inductive(&self, id: GlobalId) -> Option<&InductiveDecl> {
        match self.lookup(id)? {
            Decl::Inductive(ind) => Some(ind),
            _ => None,
        }
    }

    /// The parent inductive and constructor index, if `id` is a constructor.
    pub fn constructor(&self, id: GlobalId) -> Option<(&InductiveDecl, usize)> {
        let &(di, ci) = self.known(id, self.ctor_index.get(&id))?;
        let decl = &self.decls[di];
        match decl {
            Decl::Inductive(ind) => Some((ind, ci)),
            _ => None,
        }
    }

    /// Replace this environment with a checked clone of it, keeping this
    /// environment's transaction ownership. Internal to the kernel: only a
    /// companion admission that succeeded on `view` commits it.
    pub(crate) fn commit_checked_view(&mut self, mut view: GlobalEnv) {
        std::mem::swap(&mut view.instance, &mut self.instance);
        *self = view;
    }

    /// Install a checked body after [`crate::check::admit_bodies`] has checked
    /// the whole group and its escape paths. Internal to the kernel; external
    /// callers must use the checked admission entry point.
    pub(crate) fn upgrade_to_transparent(&mut self, id: GlobalId, body: Term) -> bool {
        let Some(&idx) = self.by_id.get(&id) else {
            return false;
        };
        let decl = self.decls[idx].clone();
        if let Decl::Opaque {
            level_params, ty, ..
        } = decl
        {
            self.decls[idx] = Decl::Transparent {
                id,
                level_params,
                ty,
                body,
            };
            self.opaque_upgrade_origins.remove(&id);
            self.mark_new_transparent_cycles(id);
            true
        } else {
            false
        }
    }

    /// Iterate over all declarations in dependency order (for
    /// `trusted_base()` enumeration, `18 §5`).
    pub fn decls(&self) -> impl Iterator<Item = &Decl> {
        self.decls.iter()
    }

    /// Record a decidable-equality certificate for `prim_ty`. The caller
    /// ([`crate::check::declare_deceq_certificate`]) is responsible for
    /// having admitted `cert.sound`/`cert.complete` as checked postulates
    /// first; this method only records the registry entry.
    pub(crate) fn register_deceq_cert(&mut self, prim_ty: GlobalId, cert: DecEqCert) {
        self.deceq_certs.insert(prim_ty, cert);
    }

    /// The registered decidable-equality certificate for `prim_ty`, if any.
    /// `None` for every unregistered primitive — the fail-safe default is
    /// unchanged.
    pub fn deceq_cert(&self, prim_ty: GlobalId) -> Option<&DecEqCert> {
        self.known(prim_ty, self.deceq_certs.get(&prim_ty))
    }

    /// Store the checked `Term::IntLit` carrier (ADR 0013 Layer 2).
    /// Only `check::register_checked_int_lit_carrier` may authorize this setter.
    pub(crate) fn register_int_lit_type(&mut self, id: GlobalId) {
        self.int_lit_ty = Some(id);
    }

    /// The primitive type `Term::IntLit` terms belong to, if registered.
    /// `None` before registration — callers (`infer`) must fail closed
    /// rather than assume a default.
    pub fn int_lit_type(&self) -> Option<GlobalId> {
        self.int_lit_ty
    }

    /// The checked UInt8 literal carrier, if registered (`16 §2.2`).
    pub fn uint8_literal_carrier(&self) -> Option<Uint8LiteralCarrier> {
        self.uint8_literal_carrier
    }

    /// Only `check::register_uint8_literal_carrier` may authorize this setter.
    pub(crate) fn install_uint8_literal_carrier(&mut self, carrier: Uint8LiteralCarrier) {
        self.uint8_literal_carrier = Some(carrier);
    }

    /// The literal operation registered under `id`, if any. Lookup is by
    /// identity only.
    pub fn literal_operation(&self, id: GlobalId) -> Option<LiteralOperation> {
        self.known(id, self.literal_operations.get(&id)).copied()
    }

    /// Only `check::register_literal_operation` may authorize this setter.
    pub(crate) fn install_literal_operation(&mut self, id: GlobalId, op: LiteralOperation) {
        self.literal_operations.insert(id, op);
    }

    /// The recorded truth constructor of a Bool inductive, if any.
    pub fn truth_constructor(&self, bool_ind: GlobalId) -> Option<GlobalId> {
        self.known(bool_ind, self.truth_constructors.get(&bool_ind))
            .copied()
    }

    /// Record `truth` for `bool_ind` if none is recorded. Callers check
    /// agreement first and call this only after every other validation
    /// succeeded, so a refused registration records nothing.
    pub(crate) fn record_truth_constructor(&mut self, bool_ind: GlobalId, truth: GlobalId) {
        self.truth_constructors.entry(bool_ind).or_insert(truth);
    }

    /// The registered `Unit` family, if any (`17 §2`).
    pub fn unit_type(&self) -> Option<GlobalId> {
        self.unit_type
    }

    pub(crate) fn install_unit_type(&mut self, id: GlobalId) {
        self.unit_type = Some(id);
    }

    /// Checked literal payload for interpreter/native lowering and conversion.
    /// Only a live literal primitive at the exact registered String carrier
    /// can expose one, even if a stale entry is present in the backing table.
    pub fn checked_literal(&self, id: GlobalId) -> Option<&CheckedStringLiteral> {
        let literal = self.known(id, self.checked_literals.get(&id))?;
        let carrier = self.checked_string_carrier?;
        match self.lookup(id)? {
            Decl::Primitive {
                reduction: PrimReduction::Literal,
                ty: Term::Const { id: ty, level_args },
                ..
            } if *ty == carrier && level_args.is_empty() => Some(literal),
            _ => None,
        }
    }

    /// The only registered String-to-List-Char operation and its typed
    /// constructors. Unregistered ops have no conversion arm.
    pub(crate) fn literal_char_view(
        &self,
        operation: GlobalId,
    ) -> Option<(GlobalId, GlobalId, GlobalId)> {
        let view = self.literal_char_view.as_ref();
        let view = view.filter(|view| view.operation == operation);
        self.known(operation, view)
            .map(|view| (view.char_type, view.nil, view.cons))
    }

    pub(crate) fn has_literal_char_view(&self) -> bool {
        self.literal_char_view.is_some()
    }

    pub(crate) fn checked_string_type(&self) -> Option<GlobalId> {
        self.checked_string_carrier
    }

    pub(crate) fn checked_char_type(&self) -> Option<GlobalId> {
        self.checked_char_carrier
    }

    pub(crate) fn install_checked_string_carrier(&mut self, id: GlobalId) {
        self.checked_string_carrier = Some(id);
    }

    pub(crate) fn install_checked_char_carrier(&mut self, id: GlobalId) {
        self.checked_char_carrier = Some(id);
    }

    pub(crate) fn install_literal_char_view(
        &mut self,
        char_type: GlobalId,
        operation: GlobalId,
        nil: GlobalId,
        cons: GlobalId,
    ) {
        self.literal_char_view = Some(LiteralCharView {
            char_type,
            operation,
            nil,
            cons,
        });
    }

    pub(crate) fn install_checked_literal(&mut self, id: GlobalId, value: CheckedStringLiteral) {
        self.checked_literals.insert(id, value);
    }

    /// The postulates and real primitives in `Σ` — the unchecked assumptions a
    /// program rests on (`18 §5`). The prelude `Top`/`Bottom` constants are
    /// excluded: they are fixed kernel vocabulary (`16 §1.3`), not user
    /// assumptions. Checked surface literals are also excluded: their values
    /// are stored as syntax-derived data, not as primitive operations.
    pub fn trusted_base(&self) -> Vec<GlobalId> {
        self.decls
            .iter()
            .filter(|d| match d {
                Decl::Opaque { .. } => true,
                Decl::Primitive { reduction, .. } => *reduction != PrimReduction::Literal,
                _ => false,
            })
            .filter(|d| !self.is_prelude(d.id()))
            .map(|d| d.id())
            .collect()
    }
}

/// `postulates_reachable` — the postulate identities a checked term relies on
/// (`18 §5`, `21 §5.4`, W4 K-b). Traverses `term`'s substructure and, through
/// each referenced `Const`, the body of every transparent declaration,
/// transitively; a visited-identity guard makes shared and cyclic δ
/// dependencies finite. Opaque, non-prelude declarations are the result;
/// primitives, inductives, constructors and opaque bodies are leaves, never
/// unfolded. Read-only and off `check`/`convert`: it reduces nothing, compares
/// nothing, and does not classify what it returns.
pub fn postulates_reachable(env: &GlobalEnv, term: &Term) -> BTreeSet<GlobalId> {
    let mut found = BTreeSet::new();
    let mut visited: HashSet<GlobalId> = HashSet::new();
    let mut stack: Vec<&Term> = vec![term];
    while let Some(t) = stack.pop() {
        match t {
            Term::Const { id, .. } => {
                if visited.insert(*id) {
                    match env.lookup(*id) {
                        Some(Decl::Transparent { body, .. }) => stack.push(body),
                        Some(Decl::Opaque { .. }) => {
                            if !env.is_prelude(*id) {
                                found.insert(*id);
                            }
                        }
                        Some(Decl::Primitive { .. }) | Some(Decl::Inductive(_)) | None => {}
                    }
                }
            }
            Term::Type(_)
            | Term::Omega(_)
            | Term::Var(_)
            | Term::IntLit(_)
            | Term::IndFormer { .. }
            | Term::Constructor { .. } => {}
            Term::Elim {
                params,
                motive,
                methods,
                indices,
                scrut,
                ..
            } => {
                stack.extend(params.iter());
                stack.push(motive);
                stack.extend(methods.iter());
                stack.extend(indices.iter());
                stack.push(scrut);
            }
            Term::Pi(a, b)
            | Term::Lam(a, b)
            | Term::App(a, b)
            | Term::Sigma(a, b)
            | Term::Pair(a, b)
            | Term::Ascript(a, b)
            | Term::Absurd(a, b) => {
                stack.push(a);
                stack.push(b);
            }
            Term::Proj1(a)
            | Term::Proj2(a)
            | Term::Refl(a)
            | Term::QuotClass(a)
            | Term::Trunc(a)
            | Term::TruncProj(a) => stack.push(a),
            Term::Let { ty, val, body } => {
                stack.push(ty);
                stack.push(val);
                stack.push(body);
            }
            Term::Eq(a, b, c) | Term::J(a, b, c) | Term::Quot(a, b, c) => {
                stack.push(a);
                stack.push(b);
                stack.push(c);
            }
            Term::Cast(a, b, c, d) => {
                stack.push(a);
                stack.push(b);
                stack.push(c);
                stack.push(d);
            }
            Term::QuotElim {
                motive,
                method,
                respect,
                scrut,
            } => {
                stack.push(motive);
                stack.push(method);
                stack.push(respect);
                stack.push(scrut);
            }
        }
    }
    found
}

impl InductiveDecl {
    /// Build the type former's type `Π Δ_p. Π Δ_i. Type ℓ` and the constructor
    /// types `Π Δ_p. Π Δₖ. D Δ_p t̄ₖ`, populating `former_type` and each
    /// constructor's `type_`. Called at admission after `id`, `level_params`,
    /// `params`, `indices`, `level`, and constructor `args`/`target_indices`
    /// are set.
    ///
    /// `recursive_positions` for each constructor must already be computed
    /// (by the positivity check, [`crate::inductive`]).
    pub fn build_types(&mut self) {
        // Former type: Π Δ_p. Π Δ_i. Type ℓ
        self.former_type = telescope_to_pi(&self.params, {
            telescope_to_pi(&self.indices, Term::Type(self.level.clone()))
        });

        let m = self.params.len();
        let level_args: Vec<Level> = self.level_params.iter().map(|p| Level::Var(*p)).collect();
        let former = Term::IndFormer {
            id: self.id,
            level_args: level_args.clone(),
        };

        for c in &mut self.constructors {
            let n = c.args.len();
            // Body: D Δ_p t̄ₖ, in context Δ_p + Δₖ (depth m + n).
            // Params p₁..pₘ are at de Bruijn indices (n + m - 1) .. n.
            let mut head = former.clone();
            for j in 0..m {
                let idx = n + m - 1 - j;
                head = Term::app(head, Term::var(idx));
            }
            for t in &c.target_indices {
                head = Term::app(head, t.clone());
            }
            c.type_ = telescope_to_pi(&self.params, telescope_to_pi(&c.args, head));
        }
    }
}

#[cfg(test)]
mod recursive_transparent_tests {
    use super::*;

    fn add_transparent(env: &mut GlobalEnv, id: GlobalId, body: Term) {
        env.add_decl(Decl::Transparent {
            id,
            level_params: vec![],
            ty: Term::ty(Level::zero()),
            body,
        });
    }

    #[test]
    fn direct_add_decl_reads_body_graph_not_declaration_kind() {
        let mut env = GlobalEnv::new();
        let plain = env.fresh_id();
        add_transparent(&mut env, plain, Term::ty(Level::zero()));
        assert!(!env.is_recursive_transparent(plain));
        assert_eq!(env.body_refs.get(&plain), Some(&HashSet::new()));
        let recursive = env.fresh_id();
        add_transparent(&mut env, recursive, Term::const_(recursive, vec![]));
        assert!(env.is_recursive_transparent(recursive));
        assert!(!env.is_recursive_transparent(plain));
        assert!(env.referrers[&recursive].contains(&recursive));
    }

    #[test]
    fn opaque_group_placeholder_is_indexed_before_its_upgrade() {
        let mut env = GlobalEnv::new();
        let a = env.fresh_id();
        let b = env.fresh_id();
        add_transparent(&mut env, a, Term::const_(b, vec![]));
        env.add_decl(Decl::Opaque {
            id: b,
            name: "pending group member".into(),
            level_params: vec![],
            ty: Term::ty(Level::zero()),
        });
        assert!(env.referrers[&b].contains(&a));
        assert!(env.body_refs[&a].contains(&b));
        assert!(!env.is_recursive_transparent(a));
        assert!(env.upgrade_to_transparent(b, Term::const_(a, vec![])));
        assert!(env.is_recursive_transparent(a));
        assert!(env.is_recursive_transparent(b));
    }

    #[test]
    fn remove_last_recomputes_cycles_and_reused_ids_have_no_stale_membership() {
        let mut env = GlobalEnv::new();
        let a = env.fresh_id();
        let b = env.fresh_id();
        add_transparent(&mut env, a, Term::const_(b, vec![]));
        assert!(!env.is_recursive_transparent(a));
        add_transparent(&mut env, b, Term::const_(a, vec![]));
        assert!(env.is_recursive_transparent(a));
        assert!(env.is_recursive_transparent(b));
        assert_eq!(env.remove_last().unwrap().id(), b);
        assert!(!env.is_recursive_transparent(a));
        assert!(!env.is_recursive_transparent(b));
        assert!(!env.body_refs.contains_key(&b));
        assert!(!env.referrers.contains_key(&b));
        assert_eq!(env.next_global_id(), b);
        add_transparent(&mut env, b, Term::ty(Level::zero()));
        assert!(!env.is_recursive_transparent(b));
        assert_eq!(env.body_refs.get(&b), Some(&HashSet::new()));
        assert!(!env.referrers.contains_key(&b));
    }

    #[test]
    fn rollback_of_self_cycle_cleans_incoming_and_outgoing_index_for_id_reuse() {
        let mut env = GlobalEnv::new();
        let earlier = env.fresh_id();
        add_transparent(&mut env, earlier, Term::ty(Level::zero()));
        let id = env.fresh_id();
        add_transparent(&mut env, id, Term::const_(id, vec![]));
        assert!(env.referrers[&id].contains(&id));
        assert!(env.is_recursive_transparent(id));
        assert_eq!(env.remove_last().unwrap().id(), id);
        assert!(!env.referrers.contains_key(&id));
        assert!(!env.body_refs.contains_key(&id));
        assert!(!env.is_recursive_transparent(id));
        assert_eq!(env.fresh_id(), id);
        add_transparent(&mut env, id, Term::const_(earlier, vec![]));
        assert!(env.referrers[&earlier].contains(&id));
        assert!(!env.referrers.contains_key(&id));
        assert!(!env.is_recursive_transparent(id));
        env.remove_last();
        assert!(!env.referrers.contains_key(&earlier));
        assert!(!env.body_refs.contains_key(&id));
    }
}

#[cfg(test)]
mod literal_rollback_tests {
    use super::*;
    use crate::check::{declare_checked_string_literal, register_checked_string_carrier};
    use crate::{declare_def, declare_primitive};

    fn carrier(env: &mut GlobalEnv) -> GlobalId {
        let id = declare_primitive(
            env,
            vec![],
            Term::ty(Level::Zero),
            PrimReduction::OpaqueType,
        )
        .unwrap();
        register_checked_string_carrier(env, id).unwrap();
        id
    }

    #[test]
    fn popped_literal_is_absent_from_raw_table_before_id_reuse() {
        let mut env = GlobalEnv::new();
        carrier(&mut env);
        let id = declare_checked_string_literal(&mut env, "zz").unwrap();
        assert_eq!(env.checked_literals.get(&id).unwrap().as_str(), "zz");
        let popped = env.remove_last().unwrap();
        assert_eq!(popped.id(), id);
        assert!(
            env.checked_literals.get(&id).is_none(),
            "rollback must purge the raw entry, not merely hide it behind the accessor"
        );
        assert_eq!(env.next_global_id(), id);
        let fresh = declare_checked_string_literal(&mut env, "az").unwrap();
        assert_eq!(fresh, id);
        assert_eq!(env.checked_literal(fresh).unwrap().as_str(), "az");
    }

    #[test]
    fn checked_payload_requires_live_literal_and_exact_string_carrier() {
        let mut env = GlobalEnv::new();
        let string = carrier(&mut env);
        let genuine = declare_checked_string_literal(&mut env, "az").unwrap();
        assert_eq!(env.checked_literal(genuine).unwrap().as_str(), "az");

        let wrong_kind = declare_def(
            &mut env,
            vec![],
            Term::const_(string, vec![]),
            Term::const_(genuine, vec![]),
        )
        .unwrap();
        env.checked_literals
            .insert(wrong_kind, CheckedStringLiteral("stale".into()));
        assert!(env.checked_literal(wrong_kind).is_none());

        let alias = declare_def(
            &mut env,
            vec![],
            Term::ty(Level::Zero),
            Term::const_(string, vec![]),
        )
        .unwrap();
        let wrong_carrier = declare_primitive(
            &mut env,
            vec![],
            Term::const_(alias, vec![]),
            PrimReduction::Literal,
        )
        .unwrap();
        env.checked_literals
            .insert(wrong_carrier, CheckedStringLiteral("stale".into()));
        assert!(
            env.checked_literal(wrong_carrier).is_none(),
            "convertible is not the exact String carrier"
        );
    }
}

#[cfg(test)]
mod upgrade_origin_tests {
    use super::*;
    use crate::check::declare_postulate;

    #[test]
    fn env_value_equality_observes_opaque_upgrade_origin() {
        let mut env = GlobalEnv::new();
        let hole = declare_postulate(&mut env, "hole".into(), vec![], Term::Omega(Level::zero()))
            .expect("checked assumption");
        let mut missing_origin = env.clone();
        assert_eq!(
            missing_origin.opaque_upgrade_origins.remove(&hole),
            Some(OpaqueUpgradeOrigin::PostulateAssumption)
        );
        assert_eq!(env.declarations(), missing_origin.declarations());
        assert_eq!(env.trusted_base(), missing_origin.trusted_base());
        assert_ne!(
            env, missing_origin,
            "declaration equality must not hide provenance changes"
        );
    }
}

#[cfg(test)]
mod postulates_reachable_kb_tests {
    use super::*;
    use crate::check::{declare_postulate, declare_primitive};

    fn add_transparent(env: &mut GlobalEnv, body: Term) -> GlobalId {
        let id = env.fresh_id();
        env.add_decl(Decl::Transparent {
            id,
            level_params: vec![],
            ty: Term::const_(env.top_id(), vec![]),
            body,
        });
        id
    }

    // Depth pin: 200,000 App nodes must traverse with a fixed 512 KiB stack,
    // rather than inherit libtest's ambient thread stack or RUST_MIN_STACK.
    // Builder::stack_size sets this bound locally; there is no child process.
    const DEPTH_PIN_STACK_BYTES: usize = 512 * 1024;

    /// Promise class: durable invariant. MEASURED: transparent chains, pair
    /// projections, shared/cyclic paths and deep syntax return exactly the
    /// opaque non-prelude dependencies; checked-hole upgrade removes them.
    /// CLAIMED: read-only δ-closure is total and independent of recursion
    /// depth. THE GAP: the elaborator must separately classify returned ids
    /// by minted obligation identity rather than treating every axiom as a hole.
    #[test]
    fn two_level_chain_projected_dependencies_cycles_and_depth() {
        let mut env = GlobalEnv::new();
        let top = Term::const_(env.top_id(), vec![]);
        let h = declare_postulate(&mut env, "h".into(), vec![], top.clone()).unwrap();
        let audit = declare_postulate(&mut env, "audit".into(), vec![], top.clone()).unwrap();
        let one = add_transparent(&mut env, Term::const_(h, vec![]));
        let two = add_transparent(&mut env, Term::const_(one, vec![]));
        let two_term = Term::const_(two, vec![]);
        assert_eq!(postulates_reachable(&env, &two_term), BTreeSet::from([h]));
        assert_eq!(
            postulates_reachable(&env, &Term::const_(h, vec![])),
            BTreeSet::from([h])
        );

        let clean = add_transparent(
            &mut env,
            Term::pair(Term::IntLit(0.into()), Term::const_(audit, vec![])),
        );
        let refined = add_transparent(
            &mut env,
            Term::pair(Term::IntLit(0.into()), Term::const_(h, vec![])),
        );
        let clean_projection = Term::lam(top.clone(), Term::proj2(Term::const_(clean, vec![])));
        let refined_projection = Term::lam(top.clone(), Term::proj2(Term::const_(refined, vec![])));
        assert_eq!(
            postulates_reachable(&env, &clean_projection),
            BTreeSet::from([audit])
        );
        assert_eq!(
            postulates_reachable(&env, &refined_projection),
            BTreeSet::from([h])
        );

        let a = env.fresh_id();
        let b = env.fresh_id();
        env.add_decl(Decl::Transparent {
            id: a,
            level_params: vec![],
            ty: top.clone(),
            body: Term::pair(Term::const_(b, vec![]), Term::const_(h, vec![])),
        });
        env.add_decl(Decl::Transparent {
            id: b,
            level_params: vec![],
            ty: top.clone(),
            body: Term::const_(a, vec![]),
        });
        assert_eq!(
            postulates_reachable(&env, &Term::const_(a, vec![])),
            BTreeSet::from([h])
        );

        let op = declare_primitive(
            &mut env,
            vec![],
            Term::ty(Level::zero()),
            PrimReduction::Op {
                symbol: "kb_query_op",
            },
        )
        .unwrap();
        let op_term = Term::app(Term::const_(op, vec![]), Term::const_(env.tt_id(), vec![]));
        assert!(postulates_reachable(&env, &op_term).is_empty());

        std::thread::scope(|scope| {
            let depth_pin = std::thread::Builder::new()
                .stack_size(DEPTH_PIN_STACK_BYTES)
                .spawn_scoped(scope, || {
                    let mut deep = Term::const_(h, vec![]);
                    for _ in 0..200_000 {
                        deep = Term::app(deep, Term::var(0));
                    }
                    assert_eq!(postulates_reachable(&env, &deep), BTreeSet::from([h]));
                    // Recursive Box destruction is not the query; do not
                    // measure dropping this 200k-node spine instead.
                    std::mem::forget(deep);
                })
                .expect("spawn stated-stack depth pin");
            depth_pin.join().expect("stated-stack depth pin");
        });

        assert!(env.upgrade_to_transparent(h, Term::const_(env.tt_id(), vec![])));
        assert!(postulates_reachable(&env, &two_term).is_empty());
        assert!(postulates_reachable(&env, &refined_projection).is_empty());
        assert_eq!(
            postulates_reachable(&env, &clean_projection),
            BTreeSet::from([audit])
        );
    }
}

/// SOURCE: `docs/program/issues/LANG-CHECK-LOADS-SAVED-MODULES.md`, ruled in
/// `evt_3q6zz7r1sjjxh`. Promise class: durable invariant.
#[cfg(test)]
mod left_out_tests {
    use super::*;

    type Asks = fn(&GlobalEnv, GlobalId);

    /// Every function of the environment that takes a number and can answer
    /// "no".
    const QUESTIONS: [(&str, Asks); 15] = [
        ("lookup", |env, id| assert!(env.lookup(id).is_none())),
        ("constructor", |env, id| {
            assert!(env.constructor(id).is_none())
        }),
        ("all_support", |env, id| {
            assert!(env.all_support(id, 0, AllSupportSort::Type).is_none())
        }),
        ("all_supports_for", |env, id| {
            assert!(env.all_supports_for(id).is_empty())
        }),
        ("all_support_origin", |env, id| {
            assert!(env.all_support_origin(id).is_none())
        }),
        ("is_terminal_support", |env, id| {
            assert!(!env.is_terminal_support(id))
        }),
        ("is_recursive_transparent", |env, id| {
            assert!(!env.is_recursive_transparent(id))
        }),
        ("sct_decreasing_positions", |env, id| {
            assert!(env.sct_decreasing_positions(id).is_none())
        }),
        ("transparent_body_refs", |env, id| {
            assert!(env.transparent_body_refs(id).is_none())
        }),
        ("is_upgradable_opaque", |env, id| {
            assert!(!env.is_upgradable_opaque(id))
        }),
        ("deceq_cert", |env, id| {
            assert!(env.deceq_cert(id).is_none())
        }),
        ("literal_operation", |env, id| {
            assert!(env.literal_operation(id).is_none())
        }),
        ("truth_constructor", |env, id| {
            assert!(env.truth_constructor(id).is_none())
        }),
        ("checked_literal", |env, id| {
            assert!(env.checked_literal(id).is_none())
        }),
        ("literal_char_view", |env, id| {
            assert!(env.literal_char_view(id).is_none())
        }),
    ];

    /// MEASURED: each function, asked on an environment of its own, sets the
    /// note for a number that was left out and not for one that was only
    /// skipped. CLAIMED: a run without the note got no "no" because of a
    /// left-out number. THE GAP: that the list is complete was read from this
    /// file.
    #[test]
    fn every_no_about_a_left_out_number_is_noted() {
        for (name, ask) in QUESTIONS {
            let mut env = GlobalEnv::new();
            let skipped = env.fresh_id();
            let left_out = env.next_global_id();
            env.leave_out(2);
            let after = env.fresh_id();
            assert_eq!(after.0, left_out.0 + 2);
            ask(&env, skipped);
            ask(&env, after);
            assert!(!env.asked_for_left_out(), "{name}: skipped");
            // The answer to a clone counts for the original.
            ask(&env.clone(), GlobalId(left_out.0 + 1));
            assert!(env.asked_for_left_out(), "{name}: left out");
        }
    }

    #[test]
    fn a_number_that_is_given_out_again_is_no_longer_left_out() {
        let mut env = GlobalEnv::new();
        env.leave_out(1);
        let kept = GlobalId(env.next_global_id().0 - 1);
        let mark = crate::check::env_mark(&env);
        env.leave_out(2);
        crate::check::rollback_to_mark(&mut env, mark).expect("a rollback");
        let again = env.fresh_id();
        assert!(env.lookup(again).is_none());
        assert!(!env.asked_for_left_out());
        assert!(env.lookup(kept).is_none());
        assert!(env.asked_for_left_out());

        let mut env = GlobalEnv::new();
        let ty = Term::ty(Level::zero());
        let removed = crate::check::declare_postulate(&mut env, "a".into(), Vec::new(), ty);
        env.leave_out(1);
        env.remove_last();
        assert_eq!(env.fresh_id(), removed.expect("a postulate"));
        let next = env.fresh_id();
        assert!(env.lookup(next).is_none());
        assert!(!env.asked_for_left_out());
    }

    #[test]
    fn what_was_left_out_is_part_of_the_environment_and_what_was_asked_is_not() {
        let (mut left_out, mut skipped) = (GlobalEnv::new(), GlobalEnv::new());
        let id = left_out.next_global_id();
        left_out.leave_out(1);
        skipped.fresh_id();
        assert_ne!(left_out, skipped);
        let mut asked = GlobalEnv::new();
        asked.leave_out(1);
        assert!(asked.lookup(id).is_none());
        assert!(asked.asked_for_left_out() && !left_out.asked_for_left_out());
        assert_eq!(left_out, asked);
    }
}
