//! Spec 73 §1: unsigned varints over structural octets. The accepted
//! client is the CV seed's prefix (seed-varint.md at CV child
//! 195535e553c3c3001263766be8022508d40b5405) extended with
//! `incomplete_prefix` rows; no seed file is read at runtime.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const VARINT: &str = "Protocol.Encoding.Varint";
const LAWS: [&str; 3] = ["decode_encode", "encode_decode", "incomplete_prefix"];
const PRIVATE: [&str; 8] = [
    "read",
    "publish",
    "octets_of",
    "bin_of_nat",
    "final_last",
    "prefix_incomplete",
    "octets_final_last",
    "read_spelled",
];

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
   VarintMalformed, encode, decode, decode_encode, encode_decode, incomplete_prefix)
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
const trail : List Octet = Cons Octet x01 (Nil Octet)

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

/// SOURCE: spec 73 §1.3; Architect AC-0 sections 4 and 7.
/// PROMISE CLASS: durable invariant.
/// MEASURED: the providers' exact trusted identity set is equal before and
/// after the Varint load and the package owns no trusted identity; the two
/// operations and three laws are owned and Transparent; each law cites its
/// ruled private route; the private machinery is not importable.
/// CLAIMED: all three Completion laws are checked without trust growth.
/// THE GAP: provider and prelude trust is inherited.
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

        for name in ["encode", "decode"].into_iter().chain(LAWS) {
            body(&env, owned_id(&env, &owned, &format!("{VARINT}.{name}")));
            env.elaborate_file(&format!("import {VARINT} ({name})"))
                .unwrap_or_else(|error| panic!("{name} must be public: {error:?}"));
        }
        for (law, dependency) in [
            ("decode_encode", "read_octets"),
            ("decode_encode", "nat_bin_nat"),
            ("encode_decode", "publish_spelled"),
            ("encode_decode", "read_spelled"),
            ("incomplete_prefix", "prefix_incomplete"),
            ("incomplete_prefix", "octets_final_last"),
        ] {
            assert!(
                cites(
                    body(&env, owned_id(&env, &owned, &format!("{VARINT}.{law}"))),
                    owned_id(&env, &owned, &format!("{VARINT}.{dependency}"))
                ),
                "{law} must cite owned {dependency}"
            );
        }
        for helper in PRIVATE {
            owned_id(&env, &owned, &format!("{VARINT}.{helper}"));
            match env.elaborate_file(&format!("import {VARINT} ({helper})")) {
                Err(ElabError::UnboundName { name, .. }) => {
                    assert_eq!(name, format!("{VARINT}.{helper}"))
                }
                other => panic!("{helper} must stay unimportable: {other:?}"),
            }
        }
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
