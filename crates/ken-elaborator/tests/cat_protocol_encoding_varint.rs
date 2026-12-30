//! Spec 73 §1: unsigned varints over structural octets. The accepted
//! client is the CV seed's prefix (seed-varint.md at CV child
//! 195535e553c3c3001263766be8022508d40b5405) extended with
//! `incomplete_prefix` rows; no seed file is read at runtime. The capped
//! rows follow seed-bounded-decode.md as landed in 6dc437073 and the
//! Architect's passthrough note (evt_313dpnhyhgv56).

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const VARINT: &str = "Protocol.Encoding.Varint";
const LAWS: [&str; 3] = ["decode_encode", "encode_decode", "incomplete_prefix"];
const CAPPED_LAWS: [&str; 3] = [
    "decode_within_agrees",
    "decode_within_refuses",
    "decode_within_fits",
];
/// The shared octet comparison's laws (spec 73 §1.3 laws 4 and 5).
const OCTET_LAWS: [&str; 2] = ["octet_eq_self", "octet_eq_sound"];
/// The list-level comparison's laws (spec 73 §1.3 laws 6 and 7), stated with
/// `Core.Logic.Compare.list_eq` and `octet_eq`.
const LIST_LAWS: [&str; 2] = ["octets_eq_self", "octets_eq_sound"];
/// The client-visible surface, exactly (spec 73 §§1.1, 1.3 and 1.5).
const PUBLIC: [&str; 29] = [
    "Octet",
    "MkOctet",
    "VarintResult",
    "VarintValue",
    "VarintIncomplete",
    "VarintMalformed",
    "VarintBounded",
    "VarintWithin",
    "VarintOverCap",
    "octet_value",
    "from_host",
    "to_host",
    "octet_of_code",
    "octet_eq",
    "encode",
    "decode",
    "decode_within",
    "decode_encode",
    "encode_decode",
    "incomplete_prefix",
    "octet_eq_self",
    "octet_eq_sound",
    "octets_eq_self",
    "octets_eq_sound",
    "decode_within_agrees",
    "decode_within_refuses",
    "decode_within_fits",
    "octets_order",
    "octets_order_agrees",
];

/// The order of octets, `instance Ord Octet`. Its global is named by the class
/// and the type, and a client imports it as `Ord_instance_Octet`; so it is no
/// spelling of this module, and stands beside `PUBLIC`.
const OCTET_ORDER: &str = "Core.Classes.LawfulClasses.Ord_instance_Protocol.Encoding.Varint.Octet";

/// Provisioning a baseline (stated-stacks act 2). The closed rows normalize
/// unary `Nat` values up to 300 through the codec, which is deep recursion.
/// MEASURED: this target passes 4/4 at the stated 256 MiB on the candidate.
/// Architect AC-0 measured the ambient 2 MiB test-thread default overflowing
/// at the closed `encode 127` row and 256 MiB passing. The minimum passing
/// size, and so the headroom over it, is NOT measured: a bisection over 2, 8,
/// 16, 32 and 64 MiB was stopped by host memory pressure before any result.
/// The size is fixed here so the outcome does not depend on the ambient stack.
const STACK_BYTES: usize = 256 * 1024 * 1024;

const PREFIX: &str = r#"
import Protocol.Encoding.Varint
  (Octet, MkOctet, VarintResult, VarintValue, VarintIncomplete,
   VarintMalformed, encode, decode, decode_encode, encode_decode, incomplete_prefix,
   VarintBounded, VarintWithin, VarintOverCap, decode_within, decode_within_agrees,
   decode_within_refuses, decode_within_fits)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.Derived (list_append)
import Data.Numeric.Nat.Arithmetic (add)

theorem decode_encode_open (n : Nat) (rest : List Octet)
    : Equal VarintResult
        (decode (list_append Octet (encode n) rest))
        (VarintValue n rest) =
  decode_encode n rest

theorem encode_decode_open (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal (List Octet) input (list_append Octet (encode n) rest) =
  encode_decode input n rest

theorem incomplete_prefix_open
      (n : Nat) (pre : List Octet) (o : Octet) (post : List Octet)
      (split : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (encode n))
    : Equal VarintResult (decode pre) VarintIncomplete =
  incomplete_prefix n pre o post split

const n1 : Nat = Suc Zero
const n2 : Nat = Suc n1
const n4 : Nat = add n2 n2
const n8 : Nat = add n4 n4
const n16 : Nat = add n8 n8
const n32 : Nat = add n16 n16
const n64 : Nat = add n32 n32
const n128 : Nat = add n64 n64
const n256 : Nat = add n128 n128
const n127 : Nat = add n64 (add n32 (add n16 (add n8 (add n4 (add n2 n1)))))
const n300 : Nat = add n256 (add n32 (add n8 n4))

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x02 : Octet = MkOctet False True False False False False False False
const x7f : Octet = MkOctet True True True True True True True False
const x80 : Octet = MkOctet False False False False False False False True
const xac : Octet = MkOctet False False True True False True False True
const x2a : Octet = MkOctet False True False True False True False False
const xff : Octet = MkOctet True True True True True True True True
const trail : List Octet = Cons Octet x01 (Nil Octet)
const suffix : List Octet = Cons Octet x2a (Nil Octet)
const len128 : List Octet = Cons Octet x80 (Cons Octet x01 (Nil Octet))
const at_cap : List Octet = Cons Octet x80 (Cons Octet x01 suffix)
const torn : List Octet = Cons Octet xff (Nil Octet)
const late_nonminimal : List Octet = Cons Octet xff (Cons Octet x80 (Cons Octet x00 (Nil Octet)))
const big : List Octet =
  Cons Octet x80 (Cons Octet x80 (Cons Octet x80 (Cons Octet x80 (Cons Octet x80
    (Cons Octet x80 (Cons Octet x80 (Cons Octet x80 (Cons Octet x80 trail))))))))

theorem encode_zero
    : Equal (List Octet) (encode Zero) (Cons Octet x00 (Nil Octet)) = Refl

theorem encode_127
    : Equal (List Octet) (encode n127) (Cons Octet x7f (Nil Octet)) = Refl

theorem encode_128
    : Equal (List Octet) (encode n128) (Cons Octet x80 (Cons Octet x01 (Nil Octet))) = Refl

theorem encode_300
    : Equal (List Octet) (encode n300) (Cons Octet xac (Cons Octet x02 (Nil Octet))) = Refl

theorem decode_zero_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x00 trail))
        (VarintValue Zero trail) = Refl

theorem decode_127_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x7f trail))
        (VarintValue n127 trail) = Refl

theorem decode_128_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x80 (Cons Octet x01 trail)))
        (VarintValue n128 trail) = Refl

theorem decode_300_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet xac (Cons Octet x02 trail)))
        (VarintValue n300 trail) = Refl

theorem decode_nonminimal_as_malformed
    : Equal VarintResult
        (decode (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        VarintMalformed = Proved

theorem decode_continuation_prefix_as_incomplete
    : Equal VarintResult (decode (Cons Octet x80 (Nil Octet)))
        VarintIncomplete = Proved

theorem decode_encode_300
    : Equal VarintResult
        (decode (list_append Octet (encode n300) trail))
        (VarintValue n300 trail) =
  decode_encode n300 trail

theorem first_octet_of_128_is_incomplete
    : Equal VarintResult (decode (Cons Octet x80 (Nil Octet))) VarintIncomplete =
  incomplete_prefix n128 (Cons Octet x80 (Nil Octet)) x01 (Nil Octet) Refl

theorem empty_prefix_of_zero_is_incomplete
    : Equal VarintResult (decode (Nil Octet)) VarintIncomplete =
  incomplete_prefix Zero (Nil Octet) x00 (Nil Octet) Refl
"#;

/// The shared comparison's open clients and the spec 75 §2.3 `octet_eq` probe:
/// `0x01` against itself and against the eight octets that differ from it at
/// exactly one bit, bit 0 through bit 7 in order. The partners are spelled
/// here bit by bit, independently of the package.
const OCTET_ROWS: &str = r#"
import Protocol.Encoding.Varint
  (octet_eq, octet_eq_self, octet_eq_sound, octets_eq_self, octets_eq_sound)
import Core.Logic.Compare (list_eq)

theorem octet_eq_self_open (x : Octet) : Equal Bool (octet_eq x x) True = octet_eq_self x

theorem octet_eq_sound_open
      (x : Octet) (y : Octet)
    : Equal Bool (octet_eq x y) True → Equal Octet x y =
  octet_eq_sound x y

const flip0 : Octet = MkOctet False False False False False False False False
const flip1 : Octet = MkOctet True True False False False False False False
const flip2 : Octet = MkOctet True False True False False False False False
const flip3 : Octet = MkOctet True False False True False False False False
const flip4 : Octet = MkOctet True False False False True False False False
const flip5 : Octet = MkOctet True False False False False True False False
const flip6 : Octet = MkOctet True False False False False False True False
const flip7 : Octet = MkOctet True False False False False False False True

theorem octet_eq_identity : Equal Bool (octet_eq x01 x01) True = Proved
theorem octet_eq_bit0 : Equal Bool (octet_eq x01 flip0) False = Proved
theorem octet_eq_bit1 : Equal Bool (octet_eq x01 flip1) False = Proved
theorem octet_eq_bit2 : Equal Bool (octet_eq x01 flip2) False = Proved
theorem octet_eq_bit3 : Equal Bool (octet_eq x01 flip3) False = Proved
theorem octet_eq_bit4 : Equal Bool (octet_eq x01 flip4) False = Proved
theorem octet_eq_bit5 : Equal Bool (octet_eq x01 flip5) False = Proved
theorem octet_eq_bit6 : Equal Bool (octet_eq x01 flip6) False = Proved
theorem octet_eq_bit7 : Equal Bool (octet_eq x01 flip7) False = Proved

theorem octet_eq_sound_at_one
    : Equal Octet x01 x01 =
  octet_eq_sound x01 x01 octet_eq_identity

theorem octets_eq_self_open (xs : List Octet) : Equal Bool (list_eq Octet octet_eq xs xs) True =
  octets_eq_self xs

theorem octets_eq_sound_open
      (xs : List Octet) (ys : List Octet)
    : Equal Bool (list_eq Octet octet_eq xs ys) True → Equal (List Octet) xs ys =
  octets_eq_sound xs ys

const witness : List Octet = Cons Octet x01 (Cons Octet x80 (Nil Octet))
const shorter : List Octet = Cons Octet x01 (Nil Octet)
const high_bit_cleared : List Octet = Cons Octet x01 (Cons Octet x00 (Nil Octet))
const reordered : List Octet = Cons Octet x80 (Cons Octet x01 (Nil Octet))

theorem octets_eq_witness : Equal Bool (list_eq Octet octet_eq witness witness) True = Proved
theorem octets_eq_shorter : Equal Bool (list_eq Octet octet_eq witness shorter) False = Proved
theorem octets_eq_high_bit : Equal Bool (list_eq Octet octet_eq witness high_bit_cleared) False = Proved
theorem octets_eq_reordered : Equal Bool (list_eq Octet octet_eq witness reordered) False = Proved

theorem octets_eq_self_at_witness : Equal Bool (list_eq Octet octet_eq witness witness) True =
  octets_eq_self witness

theorem octets_eq_sound_at_witness
    : Equal (List Octet) witness witness =
  octets_eq_sound witness witness octets_eq_witness
"#;

/// A list comparison that accepted a control: each twin claims that the
/// spec 73 §1.3 witness `[0x01, 0x80]` compares `True` with the shorter,
/// high-bit-cleared or reordered control.
const LIST_TWINS: [(&str, &str); 3] = [
    (
        "refuse_shorter_as_equal",
        "theorem refuse_shorter_as_equal : Equal Bool (list_eq Octet octet_eq witness shorter) True = Proved",
    ),
    (
        "refuse_high_bit_as_equal",
        "theorem refuse_high_bit_as_equal : Equal Bool (list_eq Octet octet_eq witness high_bit_cleared) True = Proved",
    ),
    (
        "refuse_reordered_as_equal",
        "theorem refuse_reordered_as_equal : Equal Bool (list_eq Octet octet_eq witness reordered) True = Proved",
    ),
];

/// A comparison that reported a differing bit as equal: each twin claims one
/// single-bit partner compares `True`.
const OCTET_TWINS: [(&str, &str); 8] = [
    (
        "refuse_bit0_as_equal",
        "theorem refuse_bit0_as_equal : Equal Bool (octet_eq x01 flip0) True = Proved",
    ),
    (
        "refuse_bit1_as_equal",
        "theorem refuse_bit1_as_equal : Equal Bool (octet_eq x01 flip1) True = Proved",
    ),
    (
        "refuse_bit2_as_equal",
        "theorem refuse_bit2_as_equal : Equal Bool (octet_eq x01 flip2) True = Proved",
    ),
    (
        "refuse_bit3_as_equal",
        "theorem refuse_bit3_as_equal : Equal Bool (octet_eq x01 flip3) True = Proved",
    ),
    (
        "refuse_bit4_as_equal",
        "theorem refuse_bit4_as_equal : Equal Bool (octet_eq x01 flip4) True = Proved",
    ),
    (
        "refuse_bit5_as_equal",
        "theorem refuse_bit5_as_equal : Equal Bool (octet_eq x01 flip5) True = Proved",
    ),
    (
        "refuse_bit6_as_equal",
        "theorem refuse_bit6_as_equal : Equal Bool (octet_eq x01 flip6) True = Proved",
    ),
    (
        "refuse_bit7_as_equal",
        "theorem refuse_bit7_as_equal : Equal Bool (octet_eq x01 flip7) True = Proved",
    ),
];

/// The capped clients (spec 73 §§1.5-1.6 and seed-bounded-decode.md),
/// elaborated after the accepted prefix only by the capped tests.
const CAPPED_ROWS: &str = r#"
theorem decode_within_agrees_open (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) True
      → Equal VarintBounded (decode_within cap input) (VarintWithin (VarintValue n rest)) =
  decode_within_agrees cap input n rest

theorem decode_within_refuses_open (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) False
      → Equal VarintBounded (decode_within cap input) VarintOverCap =
  decode_within_refuses cap input n rest

theorem decode_within_fits_open (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintBounded (decode_within cap input) (VarintWithin (VarintValue n rest))
      → Equal Bool (leq_nat n cap) True =
  decode_within_fits cap input n rest

theorem decode_within_at_cap_keeps_rest
    : Equal VarintBounded (decode_within n128 at_cap) (VarintWithin (VarintValue n128 suffix)) = Refl

theorem decode_within_below_value_refuses
    : Equal VarintBounded (decode_within n127 len128) VarintOverCap = Proved

theorem decode_within_zero_cap_admits_zero
    : Equal VarintBounded
        (decode_within Zero (Cons Octet x00 suffix))
        (VarintWithin (VarintValue Zero suffix)) = Refl

theorem decode_within_zero_cap_refuses_one
    : Equal VarintBounded (decode_within Zero trail) VarintOverCap = Proved

theorem decode_within_zero_cap_empty_is_incomplete
    : Equal VarintBounded (decode_within Zero (Nil Octet)) (VarintWithin VarintIncomplete) = Proved

theorem decode_within_zero_cap_nonminimal_is_malformed
    : Equal VarintBounded
        (decode_within Zero (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        (VarintWithin VarintMalformed) = Proved

theorem decode_within_zero_cap_torn_is_incomplete
    : Equal VarintBounded (decode_within Zero torn) (VarintWithin VarintIncomplete) = Proved

theorem decode_within_zero_cap_late_nonminimal_is_malformed
    : Equal VarintBounded (decode_within Zero late_nonminimal) (VarintWithin VarintMalformed) = Proved

theorem decode_within_big_is_over_cap
    : Equal VarintBounded (decode_within n128 big) VarintOverCap = Proved

theorem at_cap_by_agreement
    : Equal VarintBounded (decode_within n128 at_cap) (VarintWithin (VarintValue n128 suffix)) =
  decode_within_agrees n128 at_cap n128 suffix Refl Proved

theorem below_value_by_refusal
    : Equal VarintBounded (decode_within n127 len128) VarintOverCap =
  decode_within_refuses n127 len128 n128 (Nil Octet) Refl Proved

theorem at_cap_value_fits : Equal Bool (leq_nat n128 n128) True =
  decode_within_fits n128 at_cap n128 suffix Refl
"#;

const TORN_OVER_CAP_TWIN: &str = r#"
theorem refuse_torn_as_over_cap
    : Equal VarintBounded (decode_within Zero torn) VarintOverCap = Proved
"#;

const MALFORMED_OVER_CAP_TWIN: &str = r#"
theorem refuse_late_nonminimal_as_over_cap
    : Equal VarintBounded (decode_within Zero late_nonminimal) VarintOverCap = Proved
"#;

const AT_CAP_OVER_CAP_TWIN: &str = r#"
theorem refuse_at_cap_as_over_cap
    : Equal VarintBounded (decode_within n128 at_cap) VarintOverCap = Proved
"#;

const OVER_CAP_ADMITTED_TWIN: &str = r#"
theorem refuse_over_cap_as_value
    : Equal VarintBounded
        (decode_within n127 len128)
        (VarintWithin (VarintValue n128 (Nil Octet))) = Refl
"#;

const NONMINIMAL_TWIN: &str = r#"
theorem refuse_nonminimal_as_zero
    : Equal VarintResult
        (decode (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        (VarintValue Zero (Nil Octet)) = Refl
"#;

const MALFORMED_TWIN: &str = r#"
theorem refuse_incomplete_as_malformed
    : Equal VarintResult (decode (Cons Octet x80 (Nil Octet)))
        VarintMalformed = Proved
"#;

const WHOLE_ENCODING_TWIN: &str = r#"
theorem refuse_whole_128_as_strict_prefix
    : Equal VarintResult (decode (Cons Octet x80 (Cons Octet x01 (Nil Octet)))) VarintIncomplete =
  incomplete_prefix n128 (Cons Octet x80 (Cons Octet x01 (Nil Octet))) x01 (Nil Octet) Refl
"#;

fn on_stated_stack<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(body)
        .expect("spawn the stated-stack thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn provider_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Compare",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Numeric.Nat.Arithmetic",
    ] {
        load(&mut env, provider);
    }
    env
}

fn owned_id(env: &ElabEnv, owned: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to its checked unit"
    );
    id
}

fn body(env: &ElabEnv, id: GlobalId) -> &Term {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{id:?} must have a checked Transparent body");
    };
    body
}

fn cites(term: &Term, dependency: GlobalId) -> bool {
    let mut pending = vec![term];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// Whether an import or export list can name `spelling`, decided by the
/// production parser rather than a copy of spec 32's `global_name`: identifiers
/// and constructor names with primes, generic operators and the reserved
/// infix glyphs all qualify, and an attached `owner::name` does not. A
/// spelling an export list accepts but an import list rejects fails closed,
/// because the import probe could not reach it.
fn is_global_name(spelling: &str) -> bool {
    let imports = parse_decls(&format!("import M ({spelling})")).is_ok();
    let exports = parse_decls(&format!("export {spelling}")).is_ok();
    assert!(
        imports || !exports,
        "{spelling:?} is exportable but cannot be probed by import"
    );
    imports
}

/// The bare spellings of everything `module` declares: each owned global and
/// each constructor of an owned data type, keyed on checked identity. Fails
/// closed if one has no `module.`-qualified `global_name` spelling, because the
/// surface probe below could not reach it.
fn declared_surface(env: &ElabEnv, module: &str, owned: &[GlobalId]) -> BTreeSet<String> {
    let mut ids = owned.to_vec();
    for id in owned {
        if let Some(Decl::Inductive(data)) = env.env.lookup(*id) {
            ids.extend(data.constructors.iter().map(|constructor| constructor.id));
        }
    }
    let qualifier = format!("{module}.");
    ids.into_iter()
        .map(|id| {
            let spellings: Vec<&str> = env
                .globals
                .iter()
                .filter(|(_, global)| **global == id)
                .filter_map(|(key, _)| key.strip_prefix(&qualifier))
                .filter(|bare| is_global_name(bare))
                .collect();
            let [bare] = spellings.as_slice() else {
                panic!("{id:?} must have exactly one {module} global-name spelling: {spellings:?}");
            };
            bare.to_string()
        })
        .collect()
}

/// Probes `import module (x)` for every `global_name` spelling in the loaded
/// environment: the package's own declarations and constructors, and every
/// provider and compiler-base name that was in scope when it was checked, so
/// a stray `pub` and an in-scope re-export are both reached. Returns the
/// importable spellings and the population size. Any refusal other than the
/// unbound `module.x` fails closed.
fn importable_surface(env: &mut ElabEnv, module: &str) -> (BTreeSet<String>, usize) {
    let candidates: BTreeSet<String> = env
        .globals
        .keys()
        .filter_map(|key| key.rsplit('.').next())
        .filter(|bare| is_global_name(bare))
        .map(str::to_string)
        .collect();
    let mut importable = BTreeSet::new();
    for bare in &candidates {
        match env.elaborate_file(&format!("import {module} ({bare})")) {
            Ok(_) => {
                importable.insert(bare.clone());
            }
            Err(ElabError::UnboundName { name, .. }) if name == format!("{module}.{bare}") => {}
            other => panic!("import {module} ({bare}) must import or be unbound: {other:?}"),
        }
    }
    (importable, candidates.len())
}

/// The exact public surface: equal to `public`, drawn only from the package's
/// own declarations, with a nonempty private remainder and a population
/// larger than the package.
fn assert_public_surface(env: &mut ElabEnv, module: &str, owned: &[GlobalId], public: &[&str]) {
    let public: BTreeSet<String> = public.iter().map(|name| name.to_string()).collect();
    let declared = declared_surface(env, module, owned);
    assert!(
        public.is_subset(&declared),
        "every public name must be declared by {module}: {:?}",
        public.difference(&declared).collect::<Vec<_>>()
    );
    let (importable, probed) = importable_surface(env, module);
    assert_eq!(
        importable, public,
        "{module} must export exactly its public surface"
    );
    assert!(
        declared.len() > public.len() && probed > declared.len(),
        "the probe must reach private declarations and in-scope names"
    );
    eprintln!(
        "{module} surface: {} importable of {} declared, {} spellings probed",
        importable.len(),
        declared.len(),
        probed
    );
}

/// SOURCE: spec 73 §1.3; Architect AC-0 sections 4 and 7.
/// PROMISE CLASS: durable invariant.
/// MEASURED: the providers' exact trusted identity set is equal before and
/// after the Varint load and the package owns no trusted identity; the two
/// operations and three laws are owned and Transparent; each law cites its
/// ruled private route. The same holds for `decode_within` and the three
/// capped laws of §1.6, each citing its private `bound_*` lemma. Of every
/// `global_name` spelling in the loaded environment (Varint's declarations and
/// constructors, and every provider and compiler-base name in scope), the
/// importable ones through Varint are exactly `PUBLIC`. The order of octets is
/// owned, Transparent, cites its laws and is importable by its own name.
/// CLAIMED: all six Completion laws are checked without trust growth, and the
/// package exports its public surface and nothing else.
/// THE GAP: provider and prelude trust is inherited. The probe covers every
/// spelling the production parser accepts in an import list (identifiers and
/// constructor names with primes, generic operators and the reserved infix
/// glyphs), and fails closed on one an export list accepts but an import
/// list does not. On this tree the parser rejects only attached
/// `owner::name` spellings. Varint's own names are all probed, which
/// `declared_surface` enforces. A name minted by an export alias
/// (`export x as y`) exists in no environment table, so this probe cannot
/// enumerate it; the crate-private unit test
/// `modules::cat_protocol_encoding_public_export_tests` pins the actual export
/// tables, aliases included.
#[test]
fn laws_are_owned_checked_and_trust_neutral() {
    on_stated_stack(|| {
        let mut env = provider_env();
        let before = trusted(&env);
        assert!(!before.is_empty(), "provider trust must be populated");
        let owned = load(&mut env, VARINT);
        let after = trusted(&env);
        assert_eq!(before, after, "Varint must add no trusted identity");
        assert!(
            owned.iter().all(|id| !after.contains(id)),
            "Varint owns no trusted identity"
        );
        eprintln!(
            "{VARINT} trusted GlobalIds: {} → {}",
            before.len(),
            after.len()
        );

        for name in [
            "encode",
            "decode",
            "decode_within",
            "octet_eq",
            "octets_order",
            "octets_order_agrees",
        ]
        .into_iter()
        .chain(LAWS)
        .chain(OCTET_LAWS)
        .chain(LIST_LAWS)
        .chain(CAPPED_LAWS)
        {
            body(&env, owned_id(&env, &owned, &format!("{VARINT}.{name}")));
        }
        for (law, dependency) in [
            ("decode_encode", "read_octets"),
            ("decode_encode", "nat_bin_nat"),
            ("encode_decode", "publish_spelled"),
            ("encode_decode", "read_spelled"),
            ("incomplete_prefix", "prefix_incomplete"),
            ("incomplete_prefix", "octets_final_last"),
            ("decode_within_agrees", "bound_agrees"),
            ("decode_within_refuses", "bound_refuses"),
            ("decode_within_fits", "bound_fits"),
            ("bound_agrees", "admit_value"),
            ("bound_refuses", "admit_over"),
            ("admit_value", "fits_leq"),
            ("fits_leq", "dec_pred"),
            ("octet_eq_self", "and_bit_eq_self"),
            ("octet_eq_sound", "octet_build"),
            ("octet_eq_sound", "bool_eq_sound"),
            ("octets_eq_self", "octet_eq_self"),
            ("octets_eq_sound", "octet_eq_sound"),
            ("octets_eq_sound", "cons_eq"),
            ("octets_order", "octets_leq"),
            ("octets_order", "octets_leq_agrees"),
            ("octets_order_agrees", "octets_leq_agrees"),
        ] {
            assert!(
                cites(
                    body(&env, owned_id(&env, &owned, &format!("{VARINT}.{law}"))),
                    owned_id(&env, &owned, &format!("{VARINT}.{dependency}"))
                ),
                "{law} must cite owned {dependency}"
            );
        }
        let order = owned_id(&env, &owned, OCTET_ORDER);
        for part in [
            "octet_leq",
            "octet_leq_refl",
            "octet_leq_antisym",
            "octet_leq_trans",
        ] {
            let part = owned_id(&env, &owned, &format!("{VARINT}.{part}"));
            assert!(
                cites(body(&env, order), part),
                "the order must cite {part:?}"
            );
        }
        env.elaborate_file(&format!("import {VARINT} (Octet, Ord_instance_Octet)"))
            .expect("a client imports the order");
        let named: Vec<_> = owned.into_iter().filter(|id| *id != order).collect();
        assert_public_surface(&mut env, VARINT, &named, &PUBLIC);
    });
}

fn accepted_prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let mut env = provider_env();
    let owned = load(&mut env, VARINT);
    let before = trusted(&env);
    let clients = env
        .elaborate_file(PREFIX)
        .expect("complete accepted prefix must check");
    assert_eq!(trusted(&env), before, "the client adds no trusted identity");
    (env, owned, clients)
}

fn assert_open_application(proof: &Term, name: &str, law: GlobalId, binders: usize) {
    let mut proof = proof;
    for index in 0..binders {
        let Term::Lam(_, inner) = proof else {
            panic!("{name} must abstract binder {index}");
        };
        proof = inner;
    }
    for index in 0..binders {
        let Term::App(fun, arg) = proof else {
            panic!("{name} must apply its law to every binder");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "{name} must pass its open binders in order"
        );
        proof = fun;
    }
    assert!(
        matches!(proof, Term::Const { id, .. } if *id == law),
        "{name} must apply its exact owned law"
    );
}

/// SOURCE: spec 73 §§1.2–1.4; frame AC-2; the CV seed's accepted client.
/// PROMISE CLASS: normative compatibility vector for the four encodings and
/// their decodes (the octet spellings are the contract); durable invariant
/// for the open applications and nullary outcomes.
/// MEASURED: the open clients apply each law to all of its binders in
/// order; 0, 127, 128 and 300 encode to the §1.4 vectors and decode back with
/// the trailing octet; `[0x80, 0x00]` is malformed and `[0x80]` incomplete;
/// `incomplete_prefix` applies to the split of the 128 encoding after its
/// first octet and to the empty prefix of the zero encoding.
/// CLAIMED: the codec meets the §1.2 cases on these inputs.
/// THE GAP: finite vectors do not prove the general laws; the checked
/// bodies do.
#[test]
fn open_clients_and_seed_rows_check() {
    on_stated_stack(|| {
        let (env, owned, clients) = accepted_prefix();
        let law = |name: &str| owned_id(&env, &owned, &format!("{VARINT}.{name}"));
        let client = |name: &str| body(&env, owned_id(&env, &clients, name));
        for (name, target, binders) in [
            ("decode_encode_open", "decode_encode", 2),
            ("encode_decode_open", "encode_decode", 3),
            ("incomplete_prefix_open", "incomplete_prefix", 5),
        ] {
            assert_open_application(client(name), name, law(target), binders);
        }
        for (name, target) in [
            ("decode_encode_300", "decode_encode"),
            ("first_octet_of_128_is_incomplete", "incomplete_prefix"),
            ("empty_prefix_of_zero_is_incomplete", "incomplete_prefix"),
        ] {
            assert!(
                cites(client(name), law(target)),
                "{name} must cite {target}"
            );
        }
        for name in [
            "encode_zero",
            "encode_127",
            "encode_128",
            "encode_300",
            "decode_zero_with_trailing_octet",
            "decode_127_with_trailing_octet",
            "decode_128_with_trailing_octet",
            "decode_300_with_trailing_octet",
            "decode_nonminimal_as_malformed",
            "decode_continuation_prefix_as_incomplete",
        ] {
            let closed = client(name);
            assert!(
                LAWS.iter().all(|target| !cites(closed, law(target))),
                "{name} must check independently of the laws"
            );
        }
    });
}

fn assert_refusal(source: &'static str, subject: &'static str) {
    on_stated_stack(move || {
        let (mut env, _, _) = accepted_prefix();
        let ast = parse_decls(source).expect("refusal parses");
        let [SourceDecl::TheoremDecl { name, span, .. }] = ast.as_slice() else {
            panic!("{subject} must be one theorem");
        };
        assert_eq!(name, subject);
        let at = match env.elaborate_file(source) {
            Err(ElabError::TypeMismatch { span: at, .. })
            | Err(ElabError::KernelRejected { span: at, .. }) => at,
            other => panic!("{subject} must refuse: {other:?}"),
        };
        assert!(
            span.start <= at.start && at.end <= span.end,
            "{subject} must refuse within its own declaration: {at:?} outside {span:?}"
        );
        eprintln!("{subject}: refused at {at:?}");
    });
}

/// SOURCE: frame AC-2; spec 73 §1.4; the CV seed's two refused twins.
/// PROMISE CLASS: durable invariant.
/// MEASURED: `[0x80, 0x00]` claimed as `VarintValue Zero []` refuses under
/// `Refl`, the terminal that accepts the true value rows such as
/// `decode_zero_with_trailing_octet`. `[0x80]` claimed as malformed refuses
/// under `Proved`, the terminal that accepts the true incomplete row for the
/// same input. Each refusal is confined to its own declaration on a fresh
/// accepted prefix.
/// CLAIMED: the non-minimal spelling is not a value, and an unfinished
/// continuation is incomplete rather than malformed.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn seed_twins_refuse_on_fresh_prefixes() {
    assert_refusal(NONMINIMAL_TWIN, "refuse_nonminimal_as_zero");
    assert_refusal(MALFORMED_TWIN, "refuse_incomplete_as_malformed");
}

/// SOURCE: spec 73 §1.3 law 3 (the nonempty suffix witnesses strictness).
/// PROMISE CLASS: durable invariant.
/// MEASURED: on a fresh accepted prefix, applying `incomplete_prefix` with a
/// `Refl` premise that the whole 128 encoding followed by another octet is
/// that encoding refuses within its own declaration, while the same form
/// accepts the one-octet strict prefix.
/// CLAIMED: the law covers strict prefixes only.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn whole_encoding_is_not_a_strict_prefix() {
    assert_refusal(WHOLE_ENCODING_TWIN, "refuse_whole_128_as_strict_prefix");
}

fn capped_prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let (mut env, owned, _) = accepted_prefix();
    let before = trusted(&env);
    let clients = env
        .elaborate_file(CAPPED_ROWS)
        .expect("capped rows must check on the accepted prefix");
    assert_eq!(
        trusted(&env),
        before,
        "the capped client adds no trusted identity"
    );
    (env, owned, clients)
}

/// SOURCE: spec 73 §§1.5-1.6; seed-bounded-decode.md cases
/// decode-within-at-cap-preserves-remainder, decode-within-zero-cap and
/// decode-within-validates-before-over-cap; Architect note evt_313dpnhyhgv56
/// item 1 (the passthrough as kernel rows).
/// PROMISE CLASS: normative compatibility vector for the at-cap and zero-cap
/// values (the octet spellings and the inclusive cap are the contract);
/// durable invariant for the open applications and the passthrough rows.
/// MEASURED: the open clients apply each capped law to all four binders in
/// order. At cap 128, `[0x80, 0x01, 0x2A]` reads as 128 with `[0x2A]`; at cap
/// 127, `[0x80, 0x01]` is over the cap; at cap 0, `[0x00, 0x2A]` reads as 0
/// with `[0x2A]` and `[0x01]` is over the cap. At cap 0, `[]` and `[0xFF]` stay
/// `VarintWithin VarintIncomplete` and `[0x80, 0x00]` and `[0xFF, 0x80, 0x00]`
/// stay `VarintWithin VarintMalformed`, although `[0xFF]` has already read a
/// digit above the cap. The ten-octet 2^63 length is over cap 128 as a value.
/// The three laws apply to closed instances.
/// CLAIMED: the capped reader meets the §1.5 cases on these inputs, and an
/// unfinished or noncanonical length is never refused as over the cap.
/// THE GAP: finite vectors; the general laws are the checked bodies. The 2^63
/// row is a value: kernel conversion stops at the constructor head and does
/// not measure cost (the timed pair is in the ken-cli
/// cat_protocol_encoding_bounded_decode test).
#[test]
fn capped_clients_and_seed_rows_check() {
    on_stated_stack(|| {
        let (env, owned, clients) = capped_prefix();
        let law = |name: &str| owned_id(&env, &owned, &format!("{VARINT}.{name}"));
        let client = |name: &str| body(&env, owned_id(&env, &clients, name));
        for (name, target) in [
            ("decode_within_agrees_open", "decode_within_agrees"),
            ("decode_within_refuses_open", "decode_within_refuses"),
            ("decode_within_fits_open", "decode_within_fits"),
        ] {
            assert_open_application(client(name), name, law(target), 4);
        }
        for (name, target) in [
            ("at_cap_by_agreement", "decode_within_agrees"),
            ("below_value_by_refusal", "decode_within_refuses"),
            ("at_cap_value_fits", "decode_within_fits"),
        ] {
            assert!(
                cites(client(name), law(target)),
                "{name} must cite {target}"
            );
        }
        for name in [
            "decode_within_at_cap_keeps_rest",
            "decode_within_below_value_refuses",
            "decode_within_zero_cap_admits_zero",
            "decode_within_zero_cap_refuses_one",
            "decode_within_zero_cap_empty_is_incomplete",
            "decode_within_zero_cap_nonminimal_is_malformed",
            "decode_within_zero_cap_torn_is_incomplete",
            "decode_within_zero_cap_late_nonminimal_is_malformed",
            "decode_within_big_is_over_cap",
        ] {
            let closed = client(name);
            assert!(
                LAWS.iter()
                    .chain(CAPPED_LAWS.iter())
                    .all(|target| !cites(closed, law(target))),
                "{name} must check independently of the laws"
            );
        }
    });
}

/// SOURCE: spec 73 §1.5; seed-bounded-decode.md; Architect note
/// evt_313dpnhyhgv56 item 1 (a torn length refused as over the cap satisfies
/// all three capped laws, so only rows can see it).
/// PROMISE CLASS: durable invariant.
/// MEASURED: at cap 0, `[0xFF]` and `[0xFF, 0x80, 0x00]` claimed as
/// `VarintOverCap` refuse under `Proved`, the terminal that accepts their true
/// incomplete and malformed rows. `[0x80, 0x01, 0x2A]` at cap 128 claimed as
/// over the cap refuses under `Proved`, and `[0x80, 0x01]` at cap 127 claimed
/// as the value 128 refuses under `Refl`, the terminals that accept the
/// at-cap value and the below-value refusal. Each refusal is confined to its
/// own declaration on a fresh accepted prefix.
/// CLAIMED: the passthrough is not the over-cap outcome, and the cap is
/// inclusive on both sides of 128.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn capped_twins_refuse_on_fresh_prefixes() {
    assert_refusal(TORN_OVER_CAP_TWIN, "refuse_torn_as_over_cap");
    assert_refusal(
        MALFORMED_OVER_CAP_TWIN,
        "refuse_late_nonminimal_as_over_cap",
    );
    assert_refusal(AT_CAP_OVER_CAP_TWIN, "refuse_at_cap_as_over_cap");
    assert_refusal(OVER_CAP_ADMITTED_TWIN, "refuse_over_cap_as_value");
}

fn octet_prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let (mut env, owned, _) = accepted_prefix();
    let before = trusted(&env);
    let clients = env
        .elaborate_file(OCTET_ROWS)
        .expect("octet_eq rows must check on the accepted prefix");
    assert_eq!(
        trusted(&env),
        before,
        "the octet_eq client adds no trusted identity"
    );
    (env, owned, clients)
}

/// SOURCE: spec 73 §1.1 (`octet_eq` compares all eight bits) and §1.3 laws 4
/// and 5; spec 75 §2.3 (the `octet_eq` probe row).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the two open clients apply `octet_eq_self` and `octet_eq_sound`
/// to all of their binders in order; `0x01` compares `True` with itself and
/// `False` with each of the eight octets that differ from it at exactly one
/// bit, bit 0 through bit 7, each closed row checking without citing a law;
/// `octet_eq_sound` applies to the closed identity row.
/// CLAIMED: the shared comparison reads every bit, and its two laws are
/// usable at open arguments.
/// THE GAP: one base octet; the general reflexivity and soundness are the
/// checked bodies. A comparison that reported a differing bit as unequal
/// but compared other octets wrongly in the same direction would be caught
/// by `octet_eq_sound`'s body, not by these rows.
#[test]
fn octet_eq_rows_and_open_laws_check() {
    on_stated_stack(|| {
        let (env, owned, clients) = octet_prefix();
        let law = |name: &str| owned_id(&env, &owned, &format!("{VARINT}.{name}"));
        let client = |name: &str| body(&env, owned_id(&env, &clients, name));
        assert_open_application(
            client("octet_eq_self_open"),
            "octet_eq_self_open",
            law("octet_eq_self"),
            1,
        );
        assert_open_application(
            client("octet_eq_sound_open"),
            "octet_eq_sound_open",
            law("octet_eq_sound"),
            2,
        );
        assert!(
            cites(client("octet_eq_sound_at_one"), law("octet_eq_sound")),
            "octet_eq_sound_at_one must cite octet_eq_sound"
        );
        for name in [
            "octet_eq_identity",
            "octet_eq_bit0",
            "octet_eq_bit1",
            "octet_eq_bit2",
            "octet_eq_bit3",
            "octet_eq_bit4",
            "octet_eq_bit5",
            "octet_eq_bit6",
            "octet_eq_bit7",
        ] {
            let closed = client(name);
            assert!(
                OCTET_LAWS.iter().all(|target| !cites(closed, law(target))),
                "{name} must check independently of the laws"
            );
        }
    });
}

/// SOURCE: spec 73 §1.1 and §1.3 laws 6 and 7 (the CAT-OCTETS-EQ-LIST-LAWS
/// Spec child's witness and controls).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the two open clients apply `octets_eq_self` and
/// `octets_eq_sound` to all of their binders in order; `[0x01, 0x80]`
/// compares `True` with itself and `False` with `[0x01]`, `[0x01, 0x00]` and
/// `[0x80, 0x01]`, each closed row checking without citing a law; both laws
/// apply at the witness, the soundness law to the closed identity row.
/// CLAIMED: the list-level laws are usable at open arguments, and `list_eq`
/// with `octet_eq` separates the witness from a control on each axis:
/// length, one bit, and order.
/// THE GAP: one witness; the general reflexivity and soundness are the
/// checked bodies.
#[test]
fn octets_eq_rows_and_open_laws_check() {
    on_stated_stack(|| {
        let (env, owned, clients) = octet_prefix();
        let law = |name: &str| owned_id(&env, &owned, &format!("{VARINT}.{name}"));
        let client = |name: &str| body(&env, owned_id(&env, &clients, name));
        assert_open_application(
            client("octets_eq_self_open"),
            "octets_eq_self_open",
            law("octets_eq_self"),
            1,
        );
        assert_open_application(
            client("octets_eq_sound_open"),
            "octets_eq_sound_open",
            law("octets_eq_sound"),
            2,
        );
        for (name, target) in [
            ("octets_eq_self_at_witness", "octets_eq_self"),
            ("octets_eq_sound_at_witness", "octets_eq_sound"),
        ] {
            assert!(
                cites(client(name), law(target)),
                "{name} must cite {target}"
            );
        }
        for name in [
            "octets_eq_witness",
            "octets_eq_shorter",
            "octets_eq_high_bit",
            "octets_eq_reordered",
        ] {
            let closed = client(name);
            assert!(
                OCTET_LAWS
                    .iter()
                    .chain(LIST_LAWS.iter())
                    .all(|target| !cites(closed, law(target))),
                "{name} must check independently of the laws"
            );
        }
    });
}

fn assert_octet_refusal(subject: &'static str, source: &'static str) {
    on_stated_stack(move || {
        let (mut env, _, _) = octet_prefix();
        let ast = parse_decls(source).expect("twin parses");
        let [SourceDecl::TheoremDecl { name, span, .. }] = ast.as_slice() else {
            panic!("{subject} must be one theorem");
        };
        assert_eq!(name, subject);
        let at = match env.elaborate_file(source) {
            Err(ElabError::TypeMismatch { span: at, .. })
            | Err(ElabError::KernelRejected { span: at, .. }) => at,
            other => panic!("{subject} must refuse: {other:?}"),
        };
        assert!(
            span.start <= at.start && at.end <= span.end,
            "{subject} must refuse within its own declaration"
        );
    });
}

/// SOURCE: spec 75 §2.3 (each single-bit partner compares `False`).
/// PROMISE CLASS: durable invariant.
/// MEASURED: on a fresh prefix holding the octet rows, claiming that `0x01`
/// equals its bit-k partner under `Proved` refuses within its own
/// declaration, for each k from 0 to 7.
/// CLAIMED: no bit is ignored by the comparison.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn single_bit_twins_refuse() {
    for (subject, source) in OCTET_TWINS {
        assert_octet_refusal(subject, source);
    }
}

/// SOURCE: spec 73 §1.3 (none of the three controls supplies the soundness
/// premise).
/// PROMISE CLASS: durable invariant.
/// MEASURED: on a fresh prefix holding the octet rows, claiming under
/// `Proved` that the witness compares `True` with each control refuses
/// within its own declaration; the same terminal accepts the witness
/// compared with itself (`octets_eq_witness`).
/// CLAIMED: the list comparison reads length, every octet and order.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn list_controls_refuse() {
    for (subject, source) in LIST_TWINS {
        assert_octet_refusal(subject, source);
    }
}
