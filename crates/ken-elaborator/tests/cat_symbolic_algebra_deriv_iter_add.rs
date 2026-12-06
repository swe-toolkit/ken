//! Spec 66 §32: repeated differentiation distributes over a sum, using the
//! Architect AC-0 clients for SPEC-SYMBOLIC-ALGEBRA-DERIV-ITER-ADD. No seed
//! file is read at runtime.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const POLY: &str = "Algorithm.SymbolicAlgebra.NatPolynomial";
const LAW: &str = "deriv_iter_add";

const PREFIX: &str = r#"
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EConst, EVar, EAdd, EMul, deriv, deriv_iter, deriv_iter_add)

theorem open_deriv_iter_add
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr (deriv_iter v n (EAdd a b)) (EAdd (deriv_iter v n a) (deriv_iter v n b)) =
  deriv_iter_add v n a b

const zero : Nat = Zero
const one : Nat = Suc Zero
const x : Expr = EVar zero
const sum_xx : Expr = EAdd x x

theorem law_left_value
    : Equal Expr (deriv_iter zero one sum_xx) (EAdd (EConst one) (EConst one)) =
  Refl

theorem law_right_value
    : Equal Expr (EAdd (deriv_iter zero one x) (deriv_iter zero one x)) (EAdd (EConst one) (EConst one)) =
  Refl

theorem twin_right_value
    : Equal Expr (EAdd (deriv_iter zero one x) x) (EAdd (EConst one) (EVar zero)) =
  Refl

theorem routes_agree_at_zero
    : Equal Expr (deriv_iter zero zero sum_xx) (EAdd (deriv_iter zero zero x) x) =
  Refl

theorem closed_law_application
    : Equal Expr (deriv_iter zero one sum_xx) (EAdd (deriv_iter zero one x) (deriv_iter zero one x)) =
  deriv_iter_add zero one x x
"#;

const CLOSED_TWIN: &str = r#"
theorem first_summand_only_closed
    : Equal Expr (deriv_iter zero one sum_xx) (EAdd (deriv_iter zero one x) x) =
  Refl
"#;

const OPEN_TWIN: &str = r#"
theorem first_summand_only_open
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr (deriv_iter v n (EAdd a b)) (EAdd (deriv_iter v n a) b) =
  deriv_iter_add v n a b
"#;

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
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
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
    matches!(term, Term::Const { id, .. } if *id == dependency)
        || term
            .children()
            .into_iter()
            .any(|child| cites(child, dependency))
}

/// SOURCE: spec 66 §32; Architect AC-0 sections 1 and 3.
/// PROMISE CLASS: durable invariant.
/// MEASURED: the five providers' trusted identity set is equal before and
/// after the NatPolynomial load, and the package owns no trusted identity;
/// `deriv_iter_add` is owned, Transparent and importable; its body cites
/// itself and `deriv`, and neither the private `expr_add_cong` nor
/// Transport's `trans` or `cong`.
/// CLAIMED: the law is checked by the ruled induction without trust growth
/// or a helper.
/// THE GAP: provider trust is inherited.
#[test]
fn deriv_iter_add_is_owned_checked_and_trust_neutral() {
    let mut env = provider_env();
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust must be populated");
    let owned = load(&mut env, POLY);
    let after = trusted(&env);
    assert_eq!(before, after, "NatPolynomial must add no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "NatPolynomial owns no trusted identity"
    );
    eprintln!(
        "{POLY} trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );

    let id = |name: &str| owned_id(&env, &owned, &format!("{POLY}.{name}"));
    let law = id(LAW);
    let proof = body(&env, law);
    for dependency in [LAW, "deriv"] {
        assert!(
            cites(proof, id(dependency)),
            "{LAW} must cite owned {dependency}"
        );
    }
    for absent in [
        format!("{POLY}.expr_add_cong"),
        "Core.Logic.Transport.trans".to_owned(),
        "Core.Logic.Transport.cong".to_owned(),
    ] {
        assert!(
            !cites(proof, env.globals[absent.as_str()]),
            "{LAW} must not cite {absent}"
        );
    }
    env.elaborate_file(&format!("import {POLY} ({LAW})"))
        .expect("the checked law is public");
}

fn accepted_prefix() -> (ElabEnv, GlobalId, Vec<GlobalId>) {
    let mut env = provider_env();
    let owned = load(&mut env, POLY);
    let law = owned_id(&env, &owned, &format!("{POLY}.{LAW}"));
    let before = trusted(&env);
    let clients = env
        .elaborate_file(PREFIX)
        .expect("complete AC-0 prefix must check");
    assert_eq!(trusted(&env), before, "the client adds no trusted identity");
    (env, law, clients)
}

/// SOURCE: spec 66 §32; Architect AC-0 section 4 (seed rows).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the open client applies the owned law to open v, n, a and b in
/// order; by `Refl`, the law's left and right sides at v = 0, n = 1,
/// a = b = EVar 0 are both `EAdd (EConst 1) (EConst 1)`, the one-sided right
/// side is `EAdd (EConst 1) (EVar 0)`, and the two routes agree at n = 0;
/// the closed law application cites the law.
/// CLAIMED: the closed values separate the law from the one-sided claim.
/// THE GAP: the closed vectors cover one variable and one derivative.
#[test]
fn open_client_applies_the_law_and_closed_controls_check() {
    let (env, law, clients) = accepted_prefix();
    let client = |name| body(&env, owned_id(&env, &clients, name));
    let mut proof = client("open_deriv_iter_add");
    let binders = ["v", "n", "a", "b"];
    for binder in binders {
        let Term::Lam(_, inner) = proof else {
            panic!("the client must abstract {binder}");
        };
        proof = inner;
    }
    for (index, binder) in binders.into_iter().rev().enumerate() {
        let Term::App(fun, arg) = proof else {
            panic!("the client must apply the law to {binder}");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "the law must receive the open binder {binder} in order"
        );
        proof = fun;
    }
    assert!(
        matches!(proof, Term::Const { id, .. } if *id == law),
        "the open client must apply the exact owned law"
    );
    assert!(
        cites(client("closed_law_application"), law),
        "the closed application must cite the law"
    );
    for name in [
        "law_left_value",
        "law_right_value",
        "twin_right_value",
        "routes_agree_at_zero",
    ] {
        assert!(
            !cites(client(name), law),
            "{name} must check independently of the law"
        );
    }
}

fn assert_refusal(source: &str, subject: &str, proof: &str) {
    let (mut env, _, _) = accepted_prefix();
    let ast = parse_decls(source).expect("refusal parses");
    let [SourceDecl::TheoremDecl { name, span, .. }] = ast.as_slice() else {
        panic!("{subject} must be one theorem");
    };
    assert_eq!(name, subject);
    let token = source
        .find(proof)
        .expect("the refusal source names its proof");
    assert!(span.start <= token && token + proof.len() <= span.end);
    let at = match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span: at, .. }) => at,
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) => at,
        other => panic!("{subject} must refuse: {other:?}"),
    };
    assert!(
        span.start <= at.start && at.end <= span.end,
        "{subject} must refuse within its own declaration: {at:?} outside {span:?}"
    );
    eprintln!("{subject}: refused at {at:?}");
}

/// SOURCE: frame AC-2; Architect AC-0 section 4 (refused rows).
/// PROMISE CLASS: durable invariant.
/// MEASURED: on separate fresh accepted prefixes, the closed claim that
/// differentiates only the first summand refuses its `Refl`, the terminal
/// that accepts the law's and the twin's closed values, and the open
/// one-sided claim refuses the law; each refusal lies in its own
/// declaration.
/// CLAIMED: leaving `b` underived is not the law.
/// THE GAP: the closed value split, not a missing proof, refutes it.
#[test]
fn one_sided_twins_refuse_after_fresh_prefixes() {
    assert_refusal(CLOSED_TWIN, "first_summand_only_closed", "Refl");
    assert_refusal(
        OPEN_TWIN,
        "first_summand_only_open",
        "deriv_iter_add v n a b",
    );
}
