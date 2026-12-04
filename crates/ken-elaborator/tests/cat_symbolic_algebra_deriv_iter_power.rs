//! Spec 66 §31: iteration and power laws, using the approved AC-0 clients.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const POLY: &str = "Algorithm.SymbolicAlgebra.NatPolynomial";
const ARITH: &str = "Data.Numeric.Nat.Arithmetic";
const POWER: &str = "deriv_iter_var_pow";
const VANISHES: &str = "deriv_iter_var_pow_vanishes";
const PRIVATE: [&str; 5] = [
    "deriv_iter_outer",
    "poly_eq_deriv_iter",
    "deriv_iter_const_factor",
    "deriv_var_pow_succ",
    "deriv_iter_var_pow_step",
];

const PREFIX: &str = r#"
import Core.Classes.LawfulClasses (IsTrue)

import Data.Numeric.Nat.Arithmetic (factorial)

import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EMul, poly_eq, deriv, expr_pow, deriv_iter, deriv_iter_var_pow,
   deriv_iter_var_pow_vanishes)

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const six : Nat = Suc (Suc (Suc three))

theorem iterated_power_open
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v n (expr_pow (EVar v) n)) (EConst (factorial n))) =
  deriv_iter_var_pow v n

theorem factorial_of_three_is_six : Equal Nat (factorial three) six = Proved

theorem third_derivative_of_cube_instance
    : IsTrue (poly_eq (deriv_iter Zero three (expr_pow (EVar Zero) three)) (EConst (factorial three))) =
  deriv_iter_var_pow Zero three

theorem vanishes_open
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v (Suc n) (expr_pow (EVar v) n)) (EConst Zero)) =
  deriv_iter_var_pow_vanishes v n

theorem third_derivative_of_cube_is_six :
  IsTrue (poly_eq (deriv_iter Zero three (expr_pow (EVar Zero) three)) (EConst six)) = Proved

theorem fourth_derivative_of_cube_vanishes :
  IsTrue (poly_eq (deriv_iter Zero (Suc three) (expr_pow (EVar Zero) three)) (EConst Zero)) = Proved
"#;

const OPEN_TWIN: &str = r#"
theorem iterated_power_is_n
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v n (expr_pow (EVar v) n)) (EConst n)) =
  deriv_iter_var_pow v n
"#;

const CUBE_TWIN: &str = r#"
theorem third_derivative_of_cube_is_three :
  IsTrue (poly_eq (deriv_iter Zero three (expr_pow (EVar Zero) three)) (EConst three)) = Proved
"#;

const FOURTH_TWIN: &str = r#"
theorem fourth_derivative_of_cube_is_six : IsTrue (poly_eq (deriv_iter Zero (Suc three) (expr_pow (EVar Zero) three)) (EConst six)) = Proved
"#;

const SQUARE: &str = r#"
theorem second_derivative_of_square_is_two : IsTrue (poly_eq (deriv_iter Zero two (expr_pow (EVar Zero) two)) (EConst two)) = Proved
"#;

const NUMERALS: &str = r#"
theorem two_is_two : Equal Nat two (Suc (Suc Zero)) = Proved
theorem three_is_three : Equal Nat three (Suc (Suc (Suc Zero))) = Proved
theorem six_is_six : Equal Nat six (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))) = Proved
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load_trust_neutral(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let before = trusted(env);
    assert!(
        !before.is_empty(),
        "{module} must follow a populated provider base"
    );
    let owned = load(env, module);
    let after = trusted(env);
    assert_eq!(before, after, "{module} must add no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "{module} owns no trusted identity"
    );
    eprintln!(
        "{module} trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    owned
}

fn provider_env() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, "Core.Logic.Transport");
    load(&mut env, "Core.Classes.LawfulClasses");
    let arithmetic = load_trust_neutral(&mut env, ARITH);
    load(&mut env, "Data.Numeric.Nat.Order");
    load(&mut env, "Data.Collections.Derived");
    (env, arithmetic)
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
    matches!(term, Term::Const { id, .. } if *id == dependency)
        || term
            .children()
            .into_iter()
            .any(|child| cites(child, dependency))
}

/// Durable invariant. MEASURED: the identity sets are equal, the named
/// declarations are owned and checked, and private helpers cannot be imported.
/// CLAIMED: the additions use checked definitions without new trust.
/// THE GAP: inherited trust still applies.
#[test]
fn iterate_laws_and_factorial_are_owned_checked_and_trust_neutral() {
    let (mut env, arithmetic) = provider_env();
    let owned = load_trust_neutral(&mut env, POLY);
    let id = |name| owned_id(&env, &owned, &format!("{POLY}.{name}"));
    let factorial = owned_id(&env, &arithmetic, &format!("{ARITH}.factorial"));
    body(&env, factorial);
    let mut ids = BTreeSet::from([factorial]);
    for name in ["deriv_iter", POWER, VANISHES].into_iter().chain(PRIVATE) {
        let global = id(name);
        body(&env, global);
        assert!(ids.insert(global), "distinct checked identity for {name}");
    }
    for (law, dependency) in [
        (POWER, "deriv_iter_var_pow_step"),
        (POWER, "poly_eq_mul"),
        (VANISHES, "deriv_iter_outer"),
        (VANISHES, "poly_eq_deriv"),
        (VANISHES, POWER),
    ] {
        assert!(
            cites(body(&env, id(law)), id(dependency)),
            "{law} must cite owned {dependency}"
        );
    }
    let Some(Decl::Transparent { ty, .. }) = env.env.lookup(id(POWER)) else {
        unreachable!()
    };
    assert!(
        cites(ty, factorial),
        "the power law must state the Arithmetic factorial"
    );
    for helper in PRIVATE {
        match env.elaborate_file(&format!("import {POLY} ({helper})")) {
            Err(ElabError::UnboundName { name, .. }) => {
                assert_eq!(name, format!("{POLY}.{helper}"))
            }
            other => panic!("{helper} must stay unimportable: {other:?}"),
        }
    }
}

fn accepted_prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let (mut env, _) = provider_env();
    let owned = load(&mut env, POLY);
    let before = trusted(&env);
    let clients = env
        .elaborate_file(PREFIX)
        .expect("complete AC-0 prefix must check");
    assert_eq!(trusted(&env), before, "the client adds no trusted identity");
    (env, owned, clients)
}

fn assert_open_application(proof: &Term, name: &str, law: GlobalId) {
    let Term::Lam(_, abstract_v) = proof else {
        panic!("{name} must abstract v")
    };
    let Term::Lam(_, abstract_n) = abstract_v.as_ref() else {
        panic!("{name} must abstract n")
    };
    let Term::App(partial, n) = abstract_n.as_ref() else {
        panic!("{name} must pass open n")
    };
    let Term::App(head, v) = partial.as_ref() else {
        panic!("{name} must pass open v")
    };
    assert!(
        matches!(n.as_ref(), Term::Var(0)),
        "{name} must pass open n as its second argument"
    );
    assert!(
        matches!(v.as_ref(), Term::Var(1)),
        "{name} must pass open v as its first argument"
    );
    assert!(
        matches!(head.as_ref(), Term::Const { id, .. } if *id == law),
        "{name} must apply its exact owned law"
    );
}

/// Durable invariant. MEASURED: both open rows apply their laws to open v,n,
/// the cube instance cites its law, and the separate closed rows compute.
/// CLAIMED: the cube distinguishes 3 from 3!, while the square does not.
/// THE GAP: the closed examples do not cover other powers or variables.
#[test]
fn open_clients_apply_the_laws_and_closed_controls_compute() {
    let (mut env, owned, clients) = accepted_prefix();
    let power = owned_id(&env, &owned, &format!("{POLY}.{POWER}"));
    let vanishes = owned_id(&env, &owned, &format!("{POLY}.{VANISHES}"));
    let client = |name| body(&env, owned_id(&env, &clients, name));
    for (name, law) in [("iterated_power_open", power), ("vanishes_open", vanishes)] {
        assert_open_application(client(name), name, law);
    }
    assert!(
        cites(client("third_derivative_of_cube_instance"), power),
        "the cube instance must cite the owned power law"
    );
    for name in [
        "factorial_of_three_is_six",
        "third_derivative_of_cube_is_six",
        "fourth_derivative_of_cube_vanishes",
    ] {
        let closed = client(name);
        assert!(
            !cites(closed, power) && !cites(closed, vanishes),
            "{name} must check independently of the laws"
        );
    }
    env.elaborate_file(NUMERALS)
        .expect("closed controls must use the ruled 2, 3 and 6");
    env.elaborate_file(SQUARE)
        .expect("the n=2 comparison with EConst two must check");
    eprintln!("{} AC-0 declarations checked; 3! = 6, third derivative of the cube = 6, fourth = 0, and second derivative of the square = 2", clients.len());
}

fn assert_refusal(env: &mut ElabEnv, source: &str, subject: &str, proof: &str) {
    let ast = parse_decls(source).expect("refusal parses");
    let [SourceDecl::TheoremDecl {
        name, span, body, ..
    }] = ast.as_slice()
    else {
        panic!("{subject} must be one theorem");
    };
    assert_eq!(name, subject);
    let token = body.span();
    assert_eq!(&source[token.start..token.end], proof);
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span: at, reason }) if proof == "Refl" && &at == token => {
            assert!(
                reason.contains("not convertible"),
                "{subject} must refuse by non-convertibility"
            );
            eprintln!("{subject}: elaboration TypeMismatch at {at:?}: {reason}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if proof != "Refl"
            && span.start <= at.start
            && at.start <= token.start
            && token.end <= at.end
            && at.end <= span.end =>
        {
            eprintln!("{subject}: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("{subject} must refuse within its own theorem at {proof}: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the open twin and two wrong closed results
/// fail within their own declarations after fresh good prefixes.
/// CLAIMED: the n! law cannot be applied as an n law, and the wrong cube
/// values fail by computation. THE GAP: the wrong n law can hold at n=2.
#[test]
fn open_twin_and_wrong_cube_results_refuse_after_fresh_prefixes() {
    for (source, subject, proof) in [
        (OPEN_TWIN, "iterated_power_is_n", "deriv_iter_var_pow v n"),
        (CUBE_TWIN, "third_derivative_of_cube_is_three", "Proved"),
        (FOURTH_TWIN, "fourth_derivative_of_cube_is_six", "Proved"),
    ] {
        let (mut env, _, _) = accepted_prefix();
        assert_refusal(&mut env, source, subject, proof);
    }
}
