//! Spec 66 §30 package checks using the AC-0 client, not the conformance seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.SymbolicAlgebra.NatPolynomial";
const LAW: &str = "Algorithm.SymbolicAlgebra.NatPolynomial.expr_pow_occurs";
const OR_RIGHT: &str = "Core.Classes.LawfulClasses.or_right";
const OPEN: &str = "expr_pow_occurs_open";
const INSTANCE: &str = "at_two_instance";

const ACCEPTED: &str = r#"import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, occurs, expr_pow, expr_pow_occurs)

const one : Nat = Suc Zero
const two : Nat = Suc one

theorem expr_pow_occurs_open
      (v : Nat) (e : Expr) (k : Nat)
    : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True =
  expr_pow_occurs v e k

theorem base_occurs : Equal Bool (occurs Zero (EVar Zero)) True = Proved

theorem at_zero_value : Equal Expr (expr_pow (EVar Zero) Zero) (EConst one) = Proved

theorem at_zero_absent : Equal Bool (occurs Zero (expr_pow (EVar Zero) Zero)) False = Proved

theorem at_two_value :
  Equal Expr (expr_pow (EVar Zero) two) (EMul (EMul (EConst one) (EVar Zero)) (EVar Zero)) = Refl

theorem at_two_occurs : Equal Bool (occurs Zero (expr_pow (EVar Zero) two)) True = Proved

theorem at_two_instance : Equal Bool (occurs Zero (expr_pow (EVar Zero) two)) True =
  expr_pow_occurs Zero (EVar Zero) one base_occurs
"#;

const TWIN: &str = "theorem refuse_occurs_at_zero : Equal Bool (occurs Zero (expr_pow (EVar Zero) Zero)) True = Proved\n";
const OPEN_REFL: &str = "theorem open_refl (v : Nat) (e : Expr) (k : Nat) : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True = λp. Refl\n";
const OPEN_PROVED: &str = "theorem open_proved (v : Nat) (e : Expr) (k : Nat) : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True = λp. Proved\n";
const OPEN_PREMISE: &str = "theorem open_premise (v : Nat) (e : Expr) (k : Nat) : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True = λp. p\n";

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let packages = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[packages], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn provider_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
    ] {
        load(&mut env, provider);
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn body<'a>(env: &'a ElabEnv, theorem: GlobalId, name: &str) -> &'a Term {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(theorem) else {
        panic!("{name} ({theorem:?}) must have a checked Transparent body");
    };
    body
}

fn cites(body: &Term, dependency: GlobalId) -> bool {
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// Durable invariant. MEASURED: the package owns the checked `or_right` law
/// and the exact inherited trust set is unchanged. CLAIMED: the law adds no
/// package trust. THE GAP: this does not remove trust inherited from providers
/// or show that `or_right` is the only possible proof.
#[test]
fn power_occurrence_law_is_owned_checked_and_trust_neutral() {
    let mut env = provider_env();
    let before = trusted(&env);
    let owned = load(&mut env, PACKAGE);
    let after = trusted(&env);
    eprintln!(
        "NatPolynomial trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert!(!before.is_empty(), "inherited provider trust is nonempty");
    assert_eq!(after, before, "NatPolynomial adds no trusted identities");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "NatPolynomial owns no trusted identity"
    );
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "NatPolynomial owns {LAW}");
    assert!(
        cites(body(&env, law, LAW), env.globals[OR_RIGHT]),
        "the checked law cites {OR_RIGHT}"
    );
}

fn client_body<'a>(env: &'a ElabEnv, ids: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(ids.contains(&id), "{name} belongs to this checked client");
    body(env, id, name)
}

fn assert_open_application(mut term: &Term, law: GlobalId) {
    for name in ["v", "e", "k"] {
        let Term::Lam(_, inner) = term else {
            panic!("{OPEN} must abstract {name}");
        };
        term = inner;
    }
    for (index, name) in ["k", "e", "v"].into_iter().enumerate() {
        let Term::App(fun, arg) = term else {
            panic!("{OPEN} must pass {name} to the owned law");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "{OPEN} must pass the open variable {name} to the owned law"
        );
        term = fun;
    }
    assert!(
        matches!(term, Term::Const { id, .. } if *id == law),
        "{OPEN} must apply the owned law"
    );
}

fn check_accepted() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = provider_env();
    load(&mut env, PACKAGE);
    let before = trusted(&env);
    let ids = env
        .elaborate_file(ACCEPTED)
        .expect("the complete §30 accepted client checks");
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    (env, ids)
}

/// Durable invariant. MEASURED: the open and square rows cite the owned law;
/// the closed controls check without it. CLAIMED: the client exercises both
/// generic and concrete use. THE GAP: the closed examples alone cannot
/// establish the generic law.
#[test]
fn open_and_square_clients_apply_the_law_with_independent_controls() {
    let (env, ids) = check_accepted();
    let law = env.globals[LAW];
    assert_open_application(client_body(&env, &ids, OPEN), law);
    assert!(
        cites(client_body(&env, &ids, INSTANCE), law),
        "{INSTANCE} must cite the owned law"
    );
    for name in [
        "base_occurs",
        "at_zero_value",
        "at_zero_absent",
        "at_two_value",
        "at_two_occurs",
    ] {
        assert!(
            !cites(client_body(&env, &ids, name), law),
            "{name} checks independently of the law"
        );
    }
    eprintln!("accepted §30 client: {} declarations, open and square citations and five independent controls", ids.len());
}

fn assert_kernel_refusal(label: &str, source: &str, proof: &str) {
    let decls = parse_decls(source).expect("refused client parses");
    let [SourceDecl::TheoremDecl { name, span, .. }] = decls.as_slice() else {
        panic!("{label} must be a single theorem");
    };
    assert_eq!(name, label);
    let proof_start = source.rfind(proof).expect("proof token");
    let (mut env, _) = check_accepted();
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: rejected,
        }) if span.start <= rejected.start
            && rejected.start <= proof_start
            && proof_start + proof.len() <= rejected.end
            && rejected.end <= span.end =>
        {
            eprintln!("{label}: KernelRejected(TypeMismatch) at {rejected:?}");
        }
        other => panic!("{label} must kernel-refuse within its own theorem at {proof}: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the same `Proved` form that checks the closed
/// controls refuses the direct exponent-zero twin within its declaration.
/// CLAIMED: the twin discriminates the successor restriction. THE GAP: the
/// declaration span does not narrow the error to a smaller failing term.
#[test]
fn zeroth_power_refuses_occurrence_after_the_accepted_prefix() {
    assert_kernel_refusal("refuse_occurs_at_zero", TWIN, "Proved");
}

/// Durable invariant. MEASURED: the AC-0 shortcuts each refuse at the target.
/// CLAIMED: the open example is not closed by those shortcuts. THE GAP: this
/// does not characterize every possible proof of the open statement.
#[test]
fn open_power_occurrence_refuses_computation_and_the_bare_premise() {
    let (mut env, _) = check_accepted();
    match env.elaborate_file(OPEN_REFL) {
        Err(ElabError::TypeMismatch { span, reason })
            if OPEN_REFL.get(span.start..span.end) == Some("Refl")
                && reason == "Refl: the two sides of the goal are not convertible" =>
        {
            eprintln!("open_refl: non-convertible at its Refl token {span:?}");
        }
        other => panic!("open_refl must refuse at its Refl token: {other:?}"),
    }
    assert_kernel_refusal("open_proved", OPEN_PROVED, "Proved");
    assert_kernel_refusal("open_premise", OPEN_PREMISE, "p");
}
