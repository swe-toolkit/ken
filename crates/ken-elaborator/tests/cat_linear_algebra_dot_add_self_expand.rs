//! Spec 65 §32 and Architect AC-0. Inline clients exercise the package
//! independently of the separately assembled conformance seed.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const MATRIX: &str = "Algorithm.LinearAlgebra.NatMatrix";
const LAW: &str = "dot_add_self_expand";
const OPEN: &str = "add_self_expand_open";
const CLOSED: &str = "single_expansion_by_law";
const CONTROLS: [&str; 4] = [
    "single_sum_self_dot_is_four",
    "single_self_dots_sum_to_two",
    "single_cross_dot_is_one",
    "control_single_expansion_proved",
];

const ACCEPTED: &str = r#"import Data.Vector.Vector (Vec, VCons, VNil)
import Data.Numeric.Nat.Arithmetic (add, mul)
import Algorithm.LinearAlgebra.NatMatrix (dot, vector_add, dot_add_self_expand)

theorem add_self_expand_open
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat
        (dot n (vector_add n xs ys) (vector_add n xs ys))
        (add (add (dot n xs xs) (mul (Suc (Suc Zero)) (dot n xs ys))) (dot n ys ys)) =
  dot_add_self_expand n xs ys

const one : Nat = Suc Zero
const two : Nat = Suc one
const four : Nat = Suc (Suc two)
const single : Vec Nat one = VCons Nat Zero one (VNil Nat)

theorem single_sum_self_dot_is_four
    : Equal Nat (dot one (vector_add one single single) (vector_add one single single)) four = Proved

theorem single_self_dots_sum_to_two
    : Equal Nat (add (dot one single single) (dot one single single)) two = Proved

theorem single_cross_dot_is_one : Equal Nat (dot one single single) one = Proved

theorem single_expansion_by_law
    : Equal Nat
        (dot one (vector_add one single single) (vector_add one single single))
        (add (add (dot one single single) (mul two (dot one single single))) (dot one single single)) =
  dot_add_self_expand one single single

theorem control_single_expansion_proved
    : Equal Nat
        (dot one (vector_add one single single) (vector_add one single single))
        (add (add (dot one single single) (mul two (dot one single single))) (dot one single single)) =
  Proved
"#;

const REFUSED: &str = r#"theorem refuse_single_dropped_cross
    : Equal Nat
        (dot one (vector_add one single single) (vector_add one single single))
        (add (dot one single single) (dot one single single)) =
  Proved
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Data.Vector.Vector",
        "Data.Numeric.Nat.Arithmetic",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn owned(env: &ElabEnv, ids: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(ids.contains(&id), "{name} belongs to its elaboration");
    body(env, id);
    id
}

fn body(env: &ElabEnv, id: GlobalId) -> &Term {
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        other => panic!("{id:?} needs a checked Transparent body: {other:?}"),
    }
}

fn cites(term: &Term, id: GlobalId) -> bool {
    matches!(term, Term::Const { id: found, .. } if *found == id)
        || term.children().into_iter().any(|child| cites(child, id))
}

fn assert_open_application(mut term: &Term, law: GlobalId) {
    for binder in ["n", "xs", "ys"] {
        let Term::Lam(_, inner) = term else {
            panic!("{OPEN} must abstract {binder}");
        };
        term = inner;
    }
    for (index, binder) in ["ys", "xs", "n"].into_iter().enumerate() {
        let Term::App(function, argument) = term else {
            panic!("{OPEN} must apply the law to {binder}");
        };
        assert_eq!(argument.as_ref(), &Term::Var(index), "pass open {binder}");
        term = function;
    }
    assert!(matches!(term, Term::Const { id, .. } if *id == law));
}

/// Durable invariant. MEASURED: the provider trust set is unchanged; the
/// owned checked body cites the five ruled lemmas and selective imports of
/// private helpers refuse. CLAIMED: the ruled proof adds no trust or public
/// scaffolding. THE GAP: citation checks references, not their necessity;
/// exact trust equality measures the local delta, not provider trust.
#[test]
fn expansion_is_owned_checked_and_adds_no_trust() {
    let mut env = providers();
    let before = trusted(&env);
    assert!(!before.is_empty(), "providers inherit trusted identities");
    let ids = load(&mut env, MATRIX);
    let after = trusted(&env);
    assert_eq!(after, before, "NatMatrix must add no trusted GlobalId");
    eprintln!(
        "trusted GlobalIds, providers → NatMatrix: {} → {}",
        before.len(),
        after.len()
    );
    let law = owned(&env, &ids, &format!("{MATRIX}.{LAW}"));
    for lemma in [
        "dot_distrib",
        "dot_distrib_right",
        "dot_comm",
        "add_regroup",
        "mul_suc_left",
    ] {
        let id = owned(&env, &ids, &format!("{MATRIX}.{lemma}"));
        assert!(
            cites(body(&env, law), id),
            "the expansion must cite {lemma}"
        );
    }
    for helper in [
        "add_regroup",
        "mul_suc_left",
        "mul_add_expand",
        "dot_two_leq_self_sum",
    ] {
        let qualified = format!("{MATRIX}.{helper}");
        let result = env.elaborate_file(&format!("import {MATRIX} ({helper})"));
        assert!(
            matches!(&result, Err(ElabError::UnboundName { name, .. }) if name == &qualified),
            "{helper} must refuse selective import: {result:?}"
        );
    }
}

/// Durable invariant. MEASURED: a public open client passes all three bound
/// variables to the owned law; the closed instance and independent controls
/// check, and the same-form twin refuses in its own declaration when only the
/// cross term is dropped. CLAIMED: the law is generic and dropping the cross
/// term is unsound. THE GAP: the finite witness refutes a universal omission,
/// not the omission's validity when the cross dot actually vanishes.
#[test]
fn expansion_checks_open_and_dropped_cross_twin_refuses_after_controls() {
    let mut env = providers();
    let matrix = load(&mut env, MATRIX);
    let law = owned(&env, &matrix, &format!("{MATRIX}.{LAW}"));
    let before = trusted(&env);
    let client = env
        .elaborate_file(ACCEPTED)
        .expect("§32 accepted clients check");
    assert_open_application(body(&env, owned(&env, &client, OPEN)), law);
    assert!(cites(body(&env, owned(&env, &client, CLOSED)), law));
    for name in CONTROLS {
        let control = body(&env, owned(&env, &client, name));
        assert!(
            !cites(control, law),
            "{name} checks independently of the law"
        );
    }
    assert_eq!(trusted(&env), before, "the client adds no trust");

    let decls = parse_decls(REFUSED).expect("the refused twin parses");
    let [SourceDecl::TheoremDecl { span, .. }] = decls.as_slice() else {
        panic!("expected one refused theorem");
    };
    match env.elaborate_file(REFUSED) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: found,
        }) if span.start <= found.start && found.start < found.end && found.end <= span.end => {
            eprintln!("dropped-cross twin: KernelRejected(TypeMismatch) at {found:?}");
        }
        other => {
            panic!("the dropped-cross claim must kernel-refuse at its own declaration: {other:?}")
        }
    }
}
