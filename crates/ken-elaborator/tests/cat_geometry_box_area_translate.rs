//! NatBox area translation, spec 67 §31 and Architect AC-0.
//! These inline package clients do not run the official conformance seed.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const NATBOX: &str = "Algorithm.Geometry.NatBox";
const LAW: &str = "Algorithm.Geometry.NatBox.area::translate";

const ACCEPTED: &str = r#"import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (MkPoint, Box, MkBox, area)

theorem translated_area_open
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (area (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add hx dx) (add hy dy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  (proof translate for area) lx ly hx hy dx dy

const one : Nat = Suc Zero
const two : Nat = Suc one
const four : Nat = Suc (Suc two)
const nine : Nat = Suc (Suc (Suc (Suc (Suc four))))
const unit_box : Box = MkBox (MkPoint Zero Zero) (MkPoint one one)
const high_moved : Box = MkBox (MkPoint Zero Zero) (MkPoint two two)
const both_moved : Box = MkBox (MkPoint one one) (MkPoint two two)

theorem original_area_is_four : Equal Nat (area unit_box) four = Proved

theorem high_only_area_is_nine : Equal Nat (area high_moved) nine = Proved

theorem both_moved_preserves_area : Equal Nat (area both_moved) (area unit_box) = Proved
"#;

const HIGH_CORNER_ONLY: &str = r#"theorem reject_high_corner_only
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (dx : Nat) (dy : Nat)
    : Equal Nat
        (area (MkBox (MkPoint lx ly) (MkPoint (add hx dx) (add hy dy))))
        (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  (proof translate for area) lx ly hx hy dx dy
"#;

fn load(env: &mut ElabEnv, name: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], name)
        .unwrap_or_else(|error| panic!("{name} must roots-load: {error:?}"))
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

/// Durable invariant. MEASURED: NatBox preserves the provider trust identity
/// set and owns a Transparent law that a public client cites at six open
/// coordinates. The three closed rows check independently of that law.
/// CLAIMED: clients can cite the premise-free §31 type without new trust.
/// THE GAP: provider trust is inherited; this measures the local delta.
#[test]
fn open_area_translation_uses_owned_law_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Conjunction",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Core.Logic.Transport",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "providers inherit trusted identities");
    let owned = load(&mut env, NATBOX);
    let after = trusted(&env);
    assert_eq!(after, before, "NatBox adds no trusted GlobalId");
    eprintln!(
        "trusted GlobalIds, providers → NatBox: {} → {}",
        before.len(),
        after.len()
    );

    checked_body(&env, &owned, LAW);
    let clients = env
        .elaborate_file(ACCEPTED)
        .expect("open law and closed controls check");
    let law = env.globals[LAW];
    assert!(cites(
        checked_body(&env, &clients, "translated_area_open"),
        law
    ));
    for control in [
        "original_area_is_four",
        "high_only_area_is_nine",
        "both_moved_preserves_area",
    ] {
        assert!(
            !cites(checked_body(&env, &clients, control), law),
            "{control} must check independently of the law"
        );
    }
    assert_eq!(trusted(&env), after, "the client adds no trusted GlobalId");
}

/// Durable invariant. MEASURED: after the open citation and closed controls
/// check, the same citation with only the high corner moved is refused with
/// a kernel mismatch in that theorem. CLAIMED: the law cannot justify a
/// high-corner-only translation. THE GAP: the four-to-nine witness refutes a
/// universal law; not every high-corner-only move changes area.
#[test]
fn high_corner_only_twin_refuses_at_its_theorem_after_controls() {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, NATBOX);
    env.elaborate_file(ACCEPTED)
        .expect("open law and closed controls check");

    let ast = parse_decls(HIGH_CORNER_ONLY).expect("the refusal parses");
    let [SourceDecl::TheoremDecl { span: theorem, .. }] = ast.as_slice() else {
        panic!("one twin theorem expected");
    };
    match env.elaborate_file(HIGH_CORNER_ONLY) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) => {
            assert!(
                theorem.start <= span.start && span.start < span.end && span.end <= theorem.end
            );
            eprintln!("high-corner-only twin: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("the high-corner-only citation must refuse: {other:?}"),
    }
}

/// Durable invariant. MEASURED: after loading NatBox, a selective import of
/// its existing span proof fails to resolve. CLAIMED: the helper is private.
/// THE GAP: this guards that helper, not the entire public export set.
#[test]
fn axis_span_translation_helper_is_private() {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, NATBOX);
    let helper = "Algorithm.Geometry.NatBox.axis_span_translate";
    checked_body(&env, &owned, helper);
    let probe = "import Algorithm.Geometry.NatBox (axis_span_translate)";
    match env.elaborate_file(probe) {
        Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, helper),
        other => panic!("the span helper must not be selectively importable: {other:?}"),
    }
}
