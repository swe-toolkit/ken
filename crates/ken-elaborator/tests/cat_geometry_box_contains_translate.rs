//! NatBox membership translation, spec 67 §32 and Architect AC-0.
//! These package clients do not run the separately assembled conformance seed.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const NATBOX: &str = "Algorithm.Geometry.NatBox";
const LAW: &str = "Algorithm.Geometry.NatBox.contains::translate";

const ACCEPTED: &str = r#"import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (Point, MkPoint, Box, MkBox, contains)

theorem translated_contains_open
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains
          (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add hx dx) (add hy dy)))
          (MkPoint (add px dx) (add py dy)))
        (contains (MkBox (MkPoint lx ly) (MkPoint hx hy)) (MkPoint px py)) =
  (proof translate for contains) lx ly hx hy px py dx dy

const one : Nat = Suc Zero
const two : Nat = Suc one
const unit_box : Box = MkBox (MkPoint Zero Zero) (MkPoint one one)
const corner : Point = MkPoint one one
const moved_box : Box =
  MkBox (MkPoint (add Zero one) (add Zero one)) (MkPoint (add one one) (add one one))
const moved_corner : Point = MkPoint (add one one) (add one one)
const far : Point = MkPoint two two

theorem v_original : Equal Bool (contains unit_box corner) True = Proved

theorem v_moved : Equal Bool (contains moved_box moved_corner) True = Proved

theorem v_point_only : Equal Bool (contains unit_box far) False = Proved

theorem c_closed_same : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) = Proved

theorem c_law_closed : Equal Bool (contains moved_box moved_corner) (contains unit_box corner) =
  (proof translate for contains) Zero Zero one one one one one one
"#;

const POINT_ONLY_CLOSED: &str = r#"theorem x_point_only_closed
    : Equal Bool (contains unit_box far) (contains unit_box corner) =
  Proved
"#;

const POINT_ONLY_OPEN: &str = r#"theorem x_point_only_law
      (lx : Nat) (ly : Nat) (hx : Nat) (hy : Nat) (px : Nat) (py : Nat) (dx : Nat) (dy : Nat)
    : Equal Bool
        (contains (MkBox (MkPoint lx ly) (MkPoint hx hy)) (MkPoint (add px dx) (add py dy)))
        (contains (MkBox (MkPoint lx ly) (MkPoint hx hy)) (MkPoint px py)) =
  (proof translate for contains) lx ly hx hy px py dx dy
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

fn assert_open_application(mut body: &Term, law: GlobalId) {
    let binders = ["lx", "ly", "hx", "hy", "px", "py", "dx", "dy"];
    for binder in binders {
        let Term::Lam(_, inner) = body else {
            panic!("open client must abstract {binder}");
        };
        body = inner;
    }
    for (index, binder) in binders.into_iter().rev().enumerate() {
        let Term::App(head, argument) = body else {
            panic!("open client must pass {binder}");
        };
        assert_eq!(argument.as_ref(), &Term::Var(index), "pass open {binder}");
        body = head;
    }
    assert!(matches!(body, Term::Const { id, .. } if *id == law));
}

/// Durable invariant. MEASURED: exact provider trust identities survive the
/// package and clients; the owned Transparent law is applied at all eight
/// open binders and the closed values check without citing it.
/// CLAIMED: the premise-free public theorem adds no trust.
/// THE GAP: inherited trust is not removed, and finite values do not prove
/// the open theorem; its checked body does.
#[test]
fn open_contains_translation_uses_owned_law_and_adds_no_trust() {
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
    assert_eq!(before, after, "NatBox adds no trusted GlobalId");
    eprintln!(
        "trusted GlobalIds, providers → NatBox: {} → {}",
        before.len(),
        after.len()
    );
    checked_body(&env, &owned, LAW);
    let law = env.globals[LAW];

    let clients = env
        .elaborate_file(ACCEPTED)
        .expect("open law and closed controls check");
    assert_open_application(
        checked_body(&env, &clients, "translated_contains_open"),
        law,
    );
    assert!(cites(checked_body(&env, &clients, "c_law_closed"), law));
    for control in ["v_original", "v_moved", "v_point_only", "c_closed_same"] {
        assert!(
            !cites(checked_body(&env, &clients, control), law),
            "{control} checks independently of the law"
        );
    }
    assert_eq!(trusted(&env), after, "the clients add no trusted GlobalId");
}

fn assert_point_only_refusal(row: &str) {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, NATBOX);
    env.elaborate_file(ACCEPTED)
        .expect("open law and closed controls check");

    let ast = parse_decls(row).expect("the isolated twin parses");
    let [SourceDecl::TheoremDecl {
        name,
        span: theorem,
        ..
    }] = ast.as_slice()
    else {
        panic!("expected one twin theorem");
    };
    match env.elaborate_file(row) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) => {
            assert!(
                theorem.start <= span.start && span.start < span.end && span.end <= theorem.end
            );
            eprintln!("{name}: KernelRejected(TypeMismatch) within its own declaration");
        }
        other => panic!("{name} must kernel-refuse the point-only claim: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the shared-translation equality checks by
/// Proved; the closed point-only claim by Proved and the open point-only law
/// application each kernel-refuse in their own declaration on fresh prefixes.
/// CLAIMED: shared translation does not justify moving only the point.
/// THE GAP: the True/False witness disproves a universal claim, not every
/// particular point-only translation.
#[test]
fn closed_and_open_point_only_twins_each_refuse_after_fresh_prefix() {
    assert_point_only_refusal(POINT_ONLY_CLOSED);
    assert_point_only_refusal(POINT_ONLY_OPEN);
}
