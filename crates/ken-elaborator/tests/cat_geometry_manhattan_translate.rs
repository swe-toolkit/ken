//! NatBox translation, spec 67 §26. Inline clients mirror the checked seed
//! rows; this target does not run the official conformance seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const NATBOX: &str = "Algorithm.Geometry.NatBox";
const LAW: &str = "Algorithm.Geometry.NatBox.manhattan::translate";

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn load_providers(roots: &[PathBuf]) -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn checked_body<'a>(env: &'a ElabEnv, owned: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(owned.contains(&id), "{name} is declared by its owner");
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        other => panic!("{name} must have a checked transparent body: {other:?}"),
    }
}

fn cites(body: &Term, law: GlobalId) -> bool {
    matches!(body, Term::Const { id, .. } if *id == law)
        || body.children().into_iter().any(|child| cites(child, law))
}

const ACCEPTED: &str = r#"import Data.Numeric.Nat.Arithmetic (add, mul)
import Algorithm.Geometry.NatBox (Point, MkPoint, manhattan)

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const three : Nat = Suc two

theorem translated_distance_open
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (manhattan (MkPoint (add px dx) (add py dy)) (MkPoint (add qx dx) (add qy dy)))
        (manhattan (MkPoint px py) (MkPoint qx qy)) =
  (proof translate for manhattan) px py qx qy dx dy

const p : Point = MkPoint zero zero
const q : Point = MkPoint one zero
const scaled_p : Point = MkPoint (mul zero (Suc one)) (mul zero (Suc one))
const scaled_q : Point = MkPoint (mul one (Suc one)) (mul zero (Suc one))

theorem original_distance_is_one : Equal Nat (manhattan p q) one = Proved

theorem scaled_distance_is_two : Equal Nat (manhattan scaled_p scaled_q) two = Proved

theorem translated_closed_distance_is_one :
  Equal Nat (manhattan (MkPoint (add zero two) (add zero three)) (MkPoint (add one two) (add zero three))) one =
  Proved
"#;

const OPEN_REFL: &str = r#"theorem reject_translate_by_computation
      (px : Nat) (py : Nat) (qx : Nat) (qy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (manhattan (MkPoint (add px dx) (add py dy)) (MkPoint (add qx dx) (add qy dy)))
        (manhattan (MkPoint px py) (MkPoint qx qy)) =
  Refl
"#;

const SCALING: &str = r#"theorem reject_scaling_preserves_distance : Equal Nat (manhattan scaled_p scaled_q) (manhattan p q) = Proved
"#;

/// SOURCE: §26 and AC-0. Promise class: durable invariant.
/// MEASURED: NatBox preserves the nonempty trusted identity set after loading
/// its providers. Its own checked law is cited in a public open client, while
/// the three closed control proofs are independent of that law.
/// CLAIMED: translation is available as a checked law without new trust.
/// THE GAP: this compares inherited trust, not whether providers need it.
#[test]
fn open_translation_uses_owned_law_and_adds_no_trust() {
    let roots = &[catalog_root()];
    let mut env = load_providers(roots);
    let before = trusted(&env);
    assert!(!before.is_empty(), "providers inherit trusted identities");
    let owned = env
        .elaborate_module_from_roots(roots, NATBOX)
        .expect("NatBox and its translation law roots-load");
    let after = trusted(&env);
    eprintln!(
        "trusted GlobalIds, providers → NatBox: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(after, before, "NatBox adds no trusted GlobalId");
    checked_body(&env, &owned, LAW);
    let law = env.globals[LAW];
    let client = env
        .elaborate_file(ACCEPTED)
        .expect("accepted prefix checks");
    assert!(
        cites(checked_body(&env, &client, "translated_distance_open"), law),
        "the open client cites NatBox's translation law"
    );
    for control in [
        "original_distance_is_one",
        "scaled_distance_is_two",
        "translated_closed_distance_is_one",
    ] {
        assert!(
            !cites(checked_body(&env, &client, control), law),
            "{control} checks without citing the translation law"
        );
    }
}

fn natbox_loaded() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    env.elaborate_module_from_roots(&[catalog_root()], NATBOX)
        .expect("NatBox roots-loads before a client refusal");
    env
}

/// SOURCE: AC-0 translation helper. Promise class: durable invariant.
/// MEASURED: a qualified selective import of the helper is UnboundName
/// inside that import after NatBox loads and the public prefix checks.
/// CLAIMED: the per-axis proof is not part of NatBox's public API.
/// THE GAP: the test guards this helper, not the entire export roster.
#[test]
fn axis_translation_helper_is_private() {
    let mut env = natbox_loaded();
    env.elaborate_file(ACCEPTED).expect("public prefix checks");
    let probe = "import Algorithm.Geometry.NatBox (axis_distance_translate)";
    let parsed = parse_decls(probe).expect("private import probe parses");
    let [SourceDecl::ImportDecl { span: import, .. }] = parsed.as_slice() else {
        panic!("one import expected");
    };
    match env.elaborate_file(probe) {
        Err(ElabError::UnboundName { name, span }) => {
            assert_eq!(name, "Algorithm.Geometry.NatBox.axis_distance_translate");
            assert!(import.start <= span.start && span.start < span.end && span.end <= import.end);
            eprintln!("{name}: UnboundName at {span:?}");
        }
        other => panic!("the helper must refuse its public import: {other:?}"),
    }
}

/// SOURCE: AC-0 refusal (a). Promise class: durable invariant.
/// MEASURED: after the accepted prefix, the same open goal with Refl instead
/// of the law refuses as nonconvertible at its own proof span.
/// CLAIMED: the open row needs a proof, not just computation.
/// THE GAP: this tests open Refl, not every possible alternative proof.
#[test]
fn open_translation_refuses_refl_at_its_own_proof() {
    let mut env = natbox_loaded();
    env.elaborate_file(ACCEPTED)
        .expect("accepted prefix checks");
    let parsed = parse_decls(OPEN_REFL).expect("open refusal parses");
    let [SourceDecl::TheoremDecl { body, .. }] = parsed.as_slice() else {
        panic!("one open theorem expected");
    };
    match env.elaborate_file(OPEN_REFL) {
        Err(ElabError::TypeMismatch { reason, span }) => {
            assert_eq!(&span, body.span());
            assert!(reason.contains("the two sides of the goal are not convertible"));
            eprintln!("open Refl: {reason} at {span:?}");
        }
        other => panic!("open Refl must refuse at its own proof: {other:?}"),
    }
}

/// SOURCE: AC-0 refusal (b). Promise class: normative compatibility vector.
/// MEASURED: the accepted prefix computes the original distance as one and
/// the scaled distance as two. The scaling equality refuses with a kernel
/// TypeMismatch at its own theorem.
/// CLAIMED: translation invariance does not imply scaling invariance.
/// THE GAP: a single closed counterexample suffices for this universal claim,
/// but does not describe the result of arbitrary scaling.
#[test]
fn scaling_twin_refuses_at_its_own_theorem_after_controls() {
    let mut env = natbox_loaded();
    env.elaborate_file(ACCEPTED)
        .expect("closed distance controls check");
    let parsed = parse_decls(SCALING).expect("scaling refusal parses");
    let [SourceDecl::TheoremDecl { span: theorem, .. }] = parsed.as_slice() else {
        panic!("one scaling theorem expected");
    };
    match env.elaborate_file(SCALING) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) => {
            assert!(
                theorem.start <= span.start && span.start < span.end && span.end <= theorem.end
            );
            eprintln!("scaling twin: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("scaling equality must refuse at its own theorem: {other:?}"),
    }
}
