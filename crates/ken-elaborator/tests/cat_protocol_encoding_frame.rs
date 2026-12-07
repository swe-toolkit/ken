//! Spec 73 §2: length-prefixed frames over structural octets. The accepted
//! client follows the CV seed (seed-frame.md on the approved contract tip
//! f4c5047fd970e6114eed5609c1c8caf9c5e6d7a8) and the Architect AC-0 client
//! rows (evt_1t8gm89zxrtn6), extended with open applications of all three
//! laws; no seed file is read at runtime.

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
const PRIVATE: [&str; 9] = [
    "route",
    "take_payload",
    "cons_payload",
    "take_payload_length",
    "payload_split",
    "read_canonical",
    "cut_cases",
    "take_short",
    "payload_cut",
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
   unframe_frame, frame_canonical, frame_incomplete_prefix)

import Protocol.Encoding.Varint (Octet, MkOctet)

import Data.Collections.Derived (list_append)

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x80 : Octet = MkOctet False False False False False False False True
const x81 : Octet = MkOctet True False False False False False False True
const xff : Octet = MkOctet True True True True True True True True
const trail : List Octet = Cons Octet x01 (Nil Octet)
const one : List Octet = Cons Octet xff (Nil Octet)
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
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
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

/// SOURCE: spec 73 §2.2; Architect AC-0 evt_1t8gm89zxrtn6 (rulings 1-3 and
/// the law 5 and law 6 routes).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the providers' exact trusted identity set, Varint included, is
/// equal before and after the Frame load and Frame owns no trusted identity;
/// the two operations and three laws are owned and Transparent; each law and
/// its route lemma cite the ruled Varint law and private step; the private
/// machinery is not importable.
/// CLAIMED: all three Completion laws are checked without trust growth and
/// without a Varint change.
/// THE GAP: provider and prelude trust is inherited.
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

        for name in ["frame", "unframe"].into_iter().chain(LAWS) {
            body(&env, owned_id(&env, &owned, &format!("{FRAME}.{name}")));
            env.elaborate_file(&format!("import {FRAME} ({name})"))
                .unwrap_or_else(|error| panic!("{name} must be public: {error:?}"));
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
        ] {
            assert!(
                cites(body(&env, frame(step)), dependency),
                "{step} must cite its ruled dependency {dependency:?}"
            );
        }
        for helper in PRIVATE {
            owned_id(&env, &owned, &format!("{FRAME}.{helper}"));
            match env.elaborate_file(&format!("import {FRAME} ({helper})")) {
                Err(ElabError::UnboundName { name, .. }) => {
                    assert_eq!(name, format!("{FRAME}.{helper}"))
                }
                other => panic!("{helper} must stay unimportable: {other:?}"),
            }
        }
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
