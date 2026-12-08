//! Spec 73 §2: length-prefixed frames over structural octets. The accepted
//! client follows the CV seed (seed-frame.md on the approved contract tip
//! f4c5047fd970e6114eed5609c1c8caf9c5e6d7a8) and the Architect AC-0 client
//! rows (evt_1t8gm89zxrtn6), extended with open applications of all three
//! laws; no seed file is read at runtime. The capped rows follow
//! seed-bounded-decode.md as landed in 6dc437073 and the Architect's
//! passthrough note (evt_313dpnhyhgv56).

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const FRAME: &str = "Protocol.Encoding.Frame";
const VARINT: &str = "Protocol.Encoding.Varint";
const LAWS: [&str; 3] = [
    "unframe_frame",
    "frame_canonical",
    "frame_incomplete_prefix",
];
const CAPPED_LAWS: [&str; 2] = ["unframe_within_agrees", "unframe_within_refuses"];
/// The client-visible surface, exactly (spec 73 §§2.1 and 2.4).
const PUBLIC: [&str; 15] = [
    "FrameResult",
    "FrameValue",
    "FrameIncomplete",
    "FrameMalformed",
    "FrameBounded",
    "FrameWithin",
    "FrameOverCap",
    "frame",
    "unframe",
    "unframe_within",
    "unframe_frame",
    "frame_canonical",
    "frame_incomplete_prefix",
    "unframe_within_agrees",
    "unframe_within_refuses",
];

/// Provisioning a baseline (stated-stacks act 2). The closed rows normalize
/// the 128-octet payload and its unary length 128 through Varint and the
/// frame reader, which is deep recursion.
/// MEASURED on the candidate, all four tests of this target run together:
/// 2 MiB (the ambient test-thread default) and 4 MiB overflow; 6, 8, 16 and
/// 32 MiB pass 4/4. The minimum passing size is therefore above 4 MiB and at
/// most 6 MiB. The stated 32 MiB is 5.3 times the 6 MiB passing size and 8
/// times the 4 MiB failing bound. It is fixed here so the outcome does not
/// depend on the ambient stack.
const STACK_BYTES: usize = 32 * 1024 * 1024;

const OCTETS: &str = r#"
import Protocol.Encoding.Frame
  (FrameResult, FrameValue, FrameIncomplete, FrameMalformed, frame, unframe,
   unframe_frame, frame_canonical, frame_incomplete_prefix,
   FrameBounded, FrameWithin, FrameOverCap, unframe_within,
   unframe_within_agrees, unframe_within_refuses)

import Protocol.Encoding.Varint (Octet, MkOctet, VarintResult, VarintValue, decode)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Collections.Derived (list_append)

import Data.Numeric.Nat.Arithmetic (add)

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x80 : Octet = MkOctet False False False False False False False True
const x81 : Octet = MkOctet True False False False False False False True
const xff : Octet = MkOctet True True True True True True True True
const x2a : Octet = MkOctet False True False True False True False False
const x42 : Octet = MkOctet False True False False False False True False
const trail : List Octet = Cons Octet x01 (Nil Octet)
const one : List Octet = Cons Octet xff (Nil Octet)
const suffix : List Octet = Cons Octet x2a (Nil Octet)
const after : List Octet = Cons Octet x42 (Nil Octet)
const len128 : List Octet = Cons Octet x80 (Cons Octet x01 (Nil Octet))
const nonminimal : List Octet = Cons Octet x80 (Cons Octet x00 (Nil Octet))

const n1 : Nat = Suc Zero
const n2 : Nat = Suc n1
const n4 : Nat = add n2 n2
const n8 : Nat = add n4 n4
const n16 : Nat = add n8 n8
const n32 : Nat = add n16 n16
const n64 : Nat = add n32 n32
const n128 : Nat = add n64 n64
const n127 : Nat = add n64 (add n32 (add n16 (add n8 (add n4 (add n2 n1)))))
const n129 : Nat = Suc n128
"#;

const ROWS: &str = r#"
theorem unframe_frame_open (payload : List Octet) (rest : List Octet)
    : Equal FrameResult
        (unframe (list_append Octet (frame payload) rest))
        (FrameValue payload rest) =
  unframe_frame payload rest

theorem frame_canonical_open (input : List Octet) (payload : List Octet) (rest : List Octet)
    : Equal FrameResult (unframe input) (FrameValue payload rest)
      → Equal (List Octet) input (list_append Octet (frame payload) rest) =
  frame_canonical input payload rest

theorem frame_incomplete_prefix_open
      (payload : List Octet) (pre : List Octet) (o : Octet) (post : List Octet)
      (split : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (frame payload))
    : Equal FrameResult (unframe pre) FrameIncomplete =
  frame_incomplete_prefix payload pre o post split

theorem frame_empty
    : Equal (List Octet) (frame (Nil Octet)) (Cons Octet x00 (Nil Octet)) = Refl

theorem frame_one
    : Equal (List Octet) (frame one) (Cons Octet x01 one) = Refl

theorem frame_128
    : Equal (List Octet) (frame p128) (Cons Octet x80 (Cons Octet x01 p128)) = Refl

theorem unframe_empty_keeps_rest
    : Equal FrameResult
        (unframe (Cons Octet x00 trail))
        (FrameValue (Nil Octet) trail) = Refl

theorem unframe_one_keeps_rest
    : Equal FrameResult
        (unframe (Cons Octet x01 (Cons Octet xff trail)))
        (FrameValue one trail) = Refl

theorem unframe_128_keeps_rest
    : Equal FrameResult
        (unframe (Cons Octet x80 (Cons Octet x01 (list_append Octet p128 trail))))
        (FrameValue p128 trail) = Refl

theorem unframe_empty_input_is_incomplete
    : Equal FrameResult (unframe (Nil Octet)) FrameIncomplete = Proved

theorem unframe_length_cut_is_incomplete
    : Equal FrameResult (unframe (Cons Octet x80 (Nil Octet))) FrameIncomplete = Proved

theorem unframe_payload_cut_is_incomplete
    : Equal FrameResult
        (unframe (Cons Octet x80 (Cons Octet x01 (Cons Octet x80 (Nil Octet)))))
        FrameIncomplete = Proved

theorem unframe_nonminimal_is_malformed
    : Equal FrameResult
        (unframe (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        FrameMalformed = Proved

theorem unframe_frame_128
    : Equal FrameResult
        (unframe (list_append Octet (frame p128) trail))
        (FrameValue p128 trail) =
  unframe_frame p128 trail

theorem frame_canonical_one
    : Equal (List Octet)
        (Cons Octet x01 (Cons Octet xff trail))
        (list_append Octet (frame one) trail) =
  frame_canonical (Cons Octet x01 (Cons Octet xff trail)) one trail Refl

theorem length_cut_of_128_is_incomplete
    : Equal FrameResult (unframe (Cons Octet x80 (Nil Octet))) FrameIncomplete =
  frame_incomplete_prefix p128 (Cons Octet x80 (Nil Octet)) x01 p128 Refl

theorem payload_cut_of_128_is_incomplete
    : Equal FrameResult
        (unframe (Cons Octet x80 (Cons Octet x01 (Cons Octet x80 (Nil Octet)))))
        FrameIncomplete =
  frame_incomplete_prefix
    p128
    (Cons Octet x80 (Cons Octet x01 (Cons Octet x80 (Nil Octet))))
    x81
    p128_after_two
    Refl

theorem length_end_of_one_is_incomplete
    : Equal FrameResult (unframe (Cons Octet x01 (Nil Octet))) FrameIncomplete =
  frame_incomplete_prefix one (Cons Octet x01 (Nil Octet)) xff (Nil Octet) Refl
"#;

/// The capped clients (spec 73 §§2.4-2.5 and seed-bounded-decode.md),
/// elaborated after the accepted prefix only by the capped tests. `wire128`
/// is the seed's `[0x80, 0x01] ++ p128 ++ [0x42]`.
const CAPPED_ROWS: &str = r#"
const wire128 : List Octet = Cons Octet x80 (Cons Octet x01 (list_append Octet p128 after))

theorem unframe_within_agrees_open (cap : Nat) (input : List Octet) (n : Nat) (mid : List Octet)
    : Equal VarintResult (decode input) (VarintValue n mid)
      → Equal Bool (leq_nat n cap) True
      → Equal FrameBounded (unframe_within cap input) (FrameWithin (unframe input)) =
  unframe_within_agrees cap input n mid

theorem unframe_within_refuses_open (cap : Nat) (input : List Octet) (n : Nat) (mid : List Octet)
    : Equal VarintResult (decode input) (VarintValue n mid)
      → Equal Bool (leq_nat n cap) False
      → Equal FrameBounded (unframe_within cap input) FrameOverCap =
  unframe_within_refuses cap input n mid

theorem unframe_within_128_below_cap_127
    : Equal FrameBounded (unframe_within n127 wire128) FrameOverCap = Proved

theorem unframe_within_128_at_cap_128
    : Equal FrameBounded (unframe_within n128 wire128) (FrameWithin (FrameValue p128 after)) = Refl

theorem unframe_within_128_under_cap_129
    : Equal FrameBounded (unframe_within n129 wire128) (FrameWithin (FrameValue p128 after)) = Refl

theorem unframe_within_missing_payload_at_cap
    : Equal FrameBounded (unframe_within n128 len128) (FrameWithin FrameIncomplete) = Proved

theorem unframe_within_missing_payload_over_cap
    : Equal FrameBounded (unframe_within n127 len128) FrameOverCap = Proved

theorem unframe_within_zero_cap_empty_payload
    : Equal FrameBounded
        (unframe_within Zero (Cons Octet x00 suffix))
        (FrameWithin (FrameValue (Nil Octet) suffix)) = Refl

theorem unframe_within_empty_is_incomplete
    : Equal FrameBounded (unframe_within n128 (Nil Octet)) (FrameWithin FrameIncomplete) = Proved

theorem unframe_within_nonminimal_is_malformed
    : Equal FrameBounded (unframe_within n128 nonminimal) (FrameWithin FrameMalformed) = Proved

theorem unframe_within_zero_cap_length_cut_is_incomplete
    : Equal FrameBounded
        (unframe_within Zero (Cons Octet x80 (Nil Octet)))
        (FrameWithin FrameIncomplete) = Proved

theorem unframe_within_zero_cap_nonminimal_is_malformed
    : Equal FrameBounded (unframe_within Zero nonminimal) (FrameWithin FrameMalformed) = Proved

theorem unframe_within_128_by_agreement
    : Equal FrameBounded (unframe_within n128 wire128) (FrameWithin (unframe wire128)) =
  unframe_within_agrees n128 wire128 n128 (list_append Octet p128 after) Refl Proved

theorem missing_payload_by_refusal
    : Equal FrameBounded (unframe_within n127 len128) FrameOverCap =
  unframe_within_refuses n127 len128 n128 (Nil Octet) Refl Proved
"#;

const MISSING_PAYLOAD_INCOMPLETE_TWIN: &str = r#"
theorem refuse_over_cap_missing_payload_as_incomplete
    : Equal FrameBounded (unframe_within n127 len128) (FrameWithin FrameIncomplete) = Proved
"#;

const LENGTH_CUT_OVER_CAP_TWIN: &str = r#"
theorem refuse_length_cut_as_over_cap
    : Equal FrameBounded (unframe_within Zero (Cons Octet x80 (Nil Octet))) FrameOverCap = Proved
"#;

const NONMINIMAL_OVER_CAP_TWIN: &str = r#"
theorem refuse_nonminimal_as_over_cap
    : Equal FrameBounded (unframe_within Zero nonminimal) FrameOverCap = Proved
"#;

const AT_CAP_OVER_CAP_TWIN: &str = r#"
theorem refuse_128_at_cap_as_over_cap
    : Equal FrameBounded (unframe_within n128 len128) FrameOverCap = Proved
"#;

const PAYLOAD_CUT_MALFORMED_TWIN: &str = r#"
theorem refuse_payload_cut_as_malformed
    : Equal FrameResult
        (unframe (Cons Octet x80 (Cons Octet x01 (Cons Octet x80 (Nil Octet)))))
        FrameMalformed = Proved
"#;

const EMPTY_MALFORMED_TWIN: &str = r#"
theorem refuse_empty_as_malformed
    : Equal FrameResult (unframe (Nil Octet)) FrameMalformed = Proved
"#;

const NONMINIMAL_ACCEPTED_TWIN: &str = r#"
theorem refuse_nonminimal_as_empty_frame
    : Equal FrameResult
        (unframe (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        (FrameValue (Nil Octet) (Nil Octet)) = Refl
"#;

const WRONG_REST_TWIN: &str = r#"
theorem refuse_128_with_wrong_rest
    : Equal FrameResult
        (unframe (Cons Octet x80 (Cons Octet x01 (list_append Octet p128 trail))))
        (FrameValue p128 (Nil Octet)) = Refl
"#;

const WHOLE_FRAME_TWIN: &str = r#"
theorem refuse_whole_frame_as_strict_prefix
    : Equal FrameResult (unframe (Cons Octet x01 one)) FrameIncomplete =
  frame_incomplete_prefix one (Cons Octet x01 one) x01 (Nil Octet) Refl
"#;

/// `p128` is the 128 octets 0x80 through 0xFF in ascending order (the seed's
/// payload), spelled out bit by bit: bit 7 set, bits 0..6 counting 0..127.
fn octet(value: u8) -> String {
    let bits: Vec<&str> = (0..8)
        .map(|bit| {
            if value >> bit & 1 == 1 {
                "True"
            } else {
                "False"
            }
        })
        .collect();
    format!("(MkOctet {})", bits.join(" "))
}

fn octet_list(values: impl DoubleEndedIterator<Item = u8>) -> String {
    values.rev().fold("(Nil Octet)".to_string(), |tail, value| {
        format!("(Cons Octet {} {tail})", octet(value))
    })
}

fn payload_consts() -> String {
    format!(
        "\nconst p128 : List Octet = {}\nconst p128_after_two : List Octet = {}\n",
        octet_list(0x80..=0xff),
        octet_list(0x82..=0xff)
    )
}

fn prefix_source() -> String {
    format!("{OCTETS}{}{ROWS}", payload_consts())
}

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

/// The providers, in import order, with Varint's owned identities.
fn provider_env() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
    ] {
        load(&mut env, provider);
    }
    let varint = load(&mut env, VARINT);
    (env, varint)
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

/// SOURCE: spec 73 §2.2; Architect AC-0 evt_1t8gm89zxrtn6 (rulings 1-3 and
/// the law 5 and law 6 routes).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the providers' exact trusted identity set, Varint included, is
/// equal before and after the Frame load and Frame owns no trusted identity;
/// the two operations and three laws are owned and Transparent; each law and
/// its route lemma cite the ruled Varint law and private step; the private
/// machinery is unreachable: of every `global_name` spelling in the loaded
/// environment (Frame's declarations and constructors, and every provider,
/// Varint and compiler-base name in scope), the importable ones through
/// Frame are exactly `PUBLIC`, so Frame neither exposes a private helper nor
/// re-exports a Varint name. The same holds for `unframe_within` and the two
/// capped laws of §2.5, which cite Varint's capped laws.
/// CLAIMED: all five Completion laws are checked without trust growth and
/// without a change to an existing Varint export or law, and the package
/// exports its public surface and nothing else.
/// THE GAP: provider and prelude trust is inherited. The probe covers every
/// spelling the production parser accepts in an import list (identifiers and
/// constructor names with primes, generic operators and the reserved infix
/// glyphs), and fails closed on one an export list accepts but an import
/// list does not. On this tree the parser rejects only attached
/// `owner::name` spellings. Frame's own names are all probed, which
/// `declared_surface` enforces. A name minted by an export alias
/// (`export x as y`) exists in no environment table, so this probe cannot
/// enumerate it; the crate-private unit test
/// `modules::cat_protocol_encoding_public_export_tests` pins the actual export
/// tables, aliases included.
#[test]
fn laws_are_owned_checked_and_trust_neutral() {
    on_stated_stack(|| {
        let (mut env, varint) = provider_env();
        let before = trusted(&env);
        assert!(!before.is_empty(), "provider trust must be populated");
        let owned = load(&mut env, FRAME);
        let after = trusted(&env);
        assert_eq!(before, after, "Frame must add no trusted identity");
        assert!(
            owned.iter().all(|id| !after.contains(id)),
            "Frame owns no trusted identity"
        );
        eprintln!(
            "{FRAME} trusted GlobalIds: {} → {}",
            before.len(),
            after.len()
        );

        for name in ["frame", "unframe", "unframe_within"]
            .into_iter()
            .chain(LAWS)
            .chain(CAPPED_LAWS)
        {
            body(&env, owned_id(&env, &owned, &format!("{FRAME}.{name}")));
        }
        let frame = |name: &str| owned_id(&env, &owned, &format!("{FRAME}.{name}"));
        let varint_law = |name: &str| owned_id(&env, &varint, &format!("{VARINT}.{name}"));
        for (step, dependency) in [
            ("unframe_frame", frame("take_payload_length")),
            ("unframe_frame", varint_law("decode_encode")),
            ("frame_canonical", frame("read_canonical")),
            ("read_canonical", varint_law("encode_decode")),
            ("read_canonical", frame("take_split")),
            ("read_canonical", frame("take_length")),
            ("frame_incomplete_prefix", frame("cut_cases")),
            ("frame_incomplete_prefix", frame("length_cut")),
            ("frame_incomplete_prefix", frame("payload_cut")),
            ("length_cut", varint_law("incomplete_prefix")),
            ("payload_cut", varint_law("decode_encode")),
            ("payload_cut", frame("take_short")),
            ("unframe_within_agrees", varint_law("decode_within_agrees")),
            ("unframe_within_agrees", frame("route_within")),
            (
                "unframe_within_refuses",
                varint_law("decode_within_refuses"),
            ),
            ("unframe_within_refuses", frame("route_within")),
        ] {
            assert!(
                cites(body(&env, frame(step)), dependency),
                "{step} must cite its ruled dependency {dependency:?}"
            );
        }
        assert_public_surface(&mut env, FRAME, &owned, &PUBLIC);
    });
}

fn accepted_prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let (mut env, _) = provider_env();
    let owned = load(&mut env, FRAME);
    let before = trusted(&env);
    let clients = env
        .elaborate_file(&prefix_source())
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

/// SOURCE: spec 73 §§2.1-2.3; frame AC-2; the CV seed's accepted vectors and
/// boundaries; Architect AC-0 client rows.
/// PROMISE CLASS: normative compatibility vector for the three frame wires
/// and their read-backs (the octet spellings are the contract); durable
/// invariant for the open applications and nullary outcomes.
/// MEASURED: the open clients apply each law to all of its binders in order;
/// the empty, one-octet and 128-octet payloads frame to the seed's wires and
/// read back with the trailing octet; empty input, a cut in the two-octet
/// length and a cut in the payload are incomplete; `[0x80, 0x00]` is
/// malformed; each law applies to a closed instance, including law 6 at a
/// cut in the length, in the payload, and at the end of a nonempty
/// payload's length.
/// CLAIMED: the reader meets the §2.1 outcome mapping on these inputs.
/// THE GAP: finite vectors do not prove the general laws; the checked
/// bodies do.
#[test]
fn open_clients_and_seed_rows_check() {
    on_stated_stack(|| {
        let (env, owned, clients) = accepted_prefix();
        let law = |name: &str| owned_id(&env, &owned, &format!("{FRAME}.{name}"));
        let client = |name: &str| body(&env, owned_id(&env, &clients, name));
        for (name, target, binders) in [
            ("unframe_frame_open", "unframe_frame", 2),
            ("frame_canonical_open", "frame_canonical", 3),
            ("frame_incomplete_prefix_open", "frame_incomplete_prefix", 5),
        ] {
            assert_open_application(client(name), name, law(target), binders);
        }
        for (name, target) in [
            ("unframe_frame_128", "unframe_frame"),
            ("frame_canonical_one", "frame_canonical"),
            ("length_cut_of_128_is_incomplete", "frame_incomplete_prefix"),
            (
                "payload_cut_of_128_is_incomplete",
                "frame_incomplete_prefix",
            ),
            ("length_end_of_one_is_incomplete", "frame_incomplete_prefix"),
        ] {
            assert!(
                cites(client(name), law(target)),
                "{name} must cite {target}"
            );
        }
        for name in [
            "frame_empty",
            "frame_one",
            "frame_128",
            "unframe_empty_keeps_rest",
            "unframe_one_keeps_rest",
            "unframe_128_keeps_rest",
            "unframe_empty_input_is_incomplete",
            "unframe_length_cut_is_incomplete",
            "unframe_payload_cut_is_incomplete",
            "unframe_nonminimal_is_malformed",
        ] {
            let closed = client(name);
            assert!(
                LAWS.iter().all(|target| !cites(closed, law(target))),
                "{name} must check independently of the laws"
            );
        }
    });
}

/// Elaborates `source` on a fresh accepted prefix and requires a refusal
/// confined to its one declaration.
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

/// SOURCE: frame AC-2; spec 73 §2.1; the CV seed's refused twins and the
/// Architect AC-0 twins.
/// PROMISE CLASS: durable invariant.
/// MEASURED: a payload cut claimed as malformed and empty input claimed as
/// malformed refuse under `Proved`, the terminal that accepts the true
/// incomplete rows for the same inputs. `[0x80, 0x00]` claimed as the frame
/// `FrameValue [] []` and the 128 frame claimed with an empty remainder
/// refuse under `Refl`, the terminal that accepts the true value rows such
/// as `unframe_empty_keeps_rest` and `unframe_128_keeps_rest`. Each refusal
/// is confined to its own declaration on a fresh accepted prefix.
/// CLAIMED: a short payload is incomplete rather than malformed, a
/// non-minimal length is not accepted, and the remainder is preserved.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn seed_twins_refuse_on_fresh_prefixes() {
    assert_refusal(
        PAYLOAD_CUT_MALFORMED_TWIN,
        "refuse_payload_cut_as_malformed",
    );
    assert_refusal(EMPTY_MALFORMED_TWIN, "refuse_empty_as_malformed");
    assert_refusal(NONMINIMAL_ACCEPTED_TWIN, "refuse_nonminimal_as_empty_frame");
    assert_refusal(WRONG_REST_TWIN, "refuse_128_with_wrong_rest");
}

/// SOURCE: spec 73 §2.2 law 6 (the nonempty suffix witnesses strictness).
/// PROMISE CLASS: durable invariant.
/// MEASURED: on a fresh accepted prefix, applying `frame_incomplete_prefix`
/// with a `Refl` premise that the whole one-octet frame followed by another
/// octet is that frame refuses within its own declaration, while the same
/// form accepts the strict prefix that ends with the length
/// (`length_end_of_one_is_incomplete`).
/// CLAIMED: the law covers strict prefixes only.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn whole_frame_is_not_a_strict_prefix() {
    assert_refusal(WHOLE_FRAME_TWIN, "refuse_whole_frame_as_strict_prefix");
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

/// SOURCE: spec 73 §§2.4-2.5; seed-bounded-decode.md cases
/// unframe-within-128-octet-payload, unframe-over-cap-precedes-short-payload,
/// unframe-within-zero-cap-preserves-suffix and
/// unframe-within-preserves-length-errors; Architect note evt_313dpnhyhgv56
/// item 1 (the passthrough as kernel rows).
/// PROMISE CLASS: normative compatibility vector for the 128-octet wire and
/// the zero-length frame (the octet spellings, the inclusive cap and the
/// declared-payload plane are the contract); durable invariant for the open
/// applications, the precedence pair and the passthrough rows.
/// MEASURED: the open clients apply each capped law to all four binders in
/// order. The 131-octet wire declaring 128 payload octets is over cap 127 and
/// reads as `FrameWithin (FrameValue p128 [0x42])` at caps 128 and 129. With
/// no payload, `[0x80, 0x01]` is `FrameWithin FrameIncomplete` at cap 128
/// and `FrameOverCap` at cap 127. At cap 0, `[0x00, 0x2A]` is the empty
/// payload with `[0x2A]`. `[]` and `[0x80]` stay `FrameWithin FrameIncomplete`
/// and `[0x80, 0x00]` stays `FrameWithin FrameMalformed`, at cap 128 and at
/// cap 0. Both laws apply to closed instances, the agreement at the 128 wire.
/// CLAIMED: the capped reader meets the §2.4 cases on these inputs: the cap
/// is on the declared payload length, over-cap takes precedence over a
/// missing payload, and length errors pass through wrapped.
/// THE GAP: finite vectors; the general laws are the checked bodies, and
/// cost is not measured here (the timed pair is in the ken-cli
/// cat_protocol_encoding_bounded_decode test).
#[test]
fn capped_clients_and_seed_rows_check() {
    on_stated_stack(|| {
        let (env, owned, clients) = capped_prefix();
        let law = |name: &str| owned_id(&env, &owned, &format!("{FRAME}.{name}"));
        let client = |name: &str| body(&env, owned_id(&env, &clients, name));
        for (name, target) in [
            ("unframe_within_agrees_open", "unframe_within_agrees"),
            ("unframe_within_refuses_open", "unframe_within_refuses"),
        ] {
            assert_open_application(client(name), name, law(target), 4);
        }
        for (name, target) in [
            ("unframe_within_128_by_agreement", "unframe_within_agrees"),
            ("missing_payload_by_refusal", "unframe_within_refuses"),
        ] {
            assert!(
                cites(client(name), law(target)),
                "{name} must cite {target}"
            );
        }
        for name in [
            "unframe_within_128_below_cap_127",
            "unframe_within_128_at_cap_128",
            "unframe_within_128_under_cap_129",
            "unframe_within_missing_payload_at_cap",
            "unframe_within_missing_payload_over_cap",
            "unframe_within_zero_cap_empty_payload",
            "unframe_within_empty_is_incomplete",
            "unframe_within_nonminimal_is_malformed",
            "unframe_within_zero_cap_length_cut_is_incomplete",
            "unframe_within_zero_cap_nonminimal_is_malformed",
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

/// SOURCE: spec 73 §2.4; seed-bounded-decode.md; Architect note
/// evt_313dpnhyhgv56 item 1 (a torn length refused as over the cap satisfies
/// both capped laws, so only rows can see it).
/// PROMISE CLASS: durable invariant.
/// MEASURED: `[0x80, 0x01]` at cap 127 claimed as `FrameWithin
/// FrameIncomplete` refuses, as do `[0x80]` and `[0x80, 0x00]` at cap 0
/// claimed as `FrameOverCap` and `[0x80, 0x01]` at cap 128 claimed as
/// `FrameOverCap`, all under `Proved`, the terminal that accepts the true
/// rows for the same inputs. Each refusal is confined to its own declaration
/// on a fresh accepted prefix.
/// CLAIMED: over-cap precedes a missing payload, length errors are not the
/// over-cap outcome, and the cap is inclusive.
/// THE GAP: no diagnostic class or text is pinned.
#[test]
fn capped_twins_refuse_on_fresh_prefixes() {
    assert_refusal(
        MISSING_PAYLOAD_INCOMPLETE_TWIN,
        "refuse_over_cap_missing_payload_as_incomplete",
    );
    assert_refusal(LENGTH_CUT_OVER_CAP_TWIN, "refuse_length_cut_as_over_cap");
    assert_refusal(NONMINIMAL_OVER_CAP_TWIN, "refuse_nonminimal_as_over_cap");
    assert_refusal(AT_CAP_OVER_CAP_TWIN, "refuse_128_at_cap_as_over_cap");
}
