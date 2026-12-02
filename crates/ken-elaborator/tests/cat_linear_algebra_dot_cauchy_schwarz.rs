//! Spec 65 §29 and `conformance/stdlib/linear-algebra/seed-dot-cauchy-schwarz.md`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const MATRIX: &str = "Algorithm.LinearAlgebra.NatMatrix";
const ORDER: &str = "Data.Numeric.Nat.Order";
const LAW: &str = "dot_cauchy_schwarz";
const MONO: &str = "leq_nat_add_mono";
const OPEN: &str = "cauchy_schwarz_open";
const CLOSED: &str = "orthogonal_bound_by_law";
const TWIN: &str = "refuse_orthogonal_equality";
const SEED: &str = "conformance/stdlib/linear-algebra/seed-dot-cauchy-schwarz.md";
const CONTROLS: [&str; 5] = [
    "orthogonal_cross_square_is_zero",
    "orthogonal_self_product_is_one",
    "parallel_cross_square_is_hundred",
    "parallel_self_product_is_hundred",
    "control_parallel_equality",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[root().join("catalog/packages")], module)
        .unwrap_or_else(|error| panic!("{module} checks: {error:?}"))
}

fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Vector.Vector",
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
    assert!(ids.contains(&id), "{name} belongs to this elaboration");
    body(env, id);
    id
}

fn body(env: &ElabEnv, id: GlobalId) -> &Term {
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        _ => panic!("{id:?} must have a checked Transparent body"),
    }
}

fn cites(term: &Term, owner: GlobalId) -> bool {
    matches!(term, Term::Const { id, .. } if *id == owner)
        || term.children().into_iter().any(|child| cites(child, owner))
}

/// Promise class: durable invariant.
/// MEASURED: exact trust identities, checked ownership and citations, and
/// selective-import refusal for each private helper.
/// CLAIMED: both public proofs are checked without adding trust or exporting
/// their NatMatrix proof scaffolding. THE GAP: citation checks the ruled proof
/// route's dependencies, not the meaning of the law, which the kernel checks.
#[test]
fn cauchy_schwarz_and_add_mono_are_owned_checked_without_new_trust() {
    let mut env = providers();
    let before = trusted(&env);
    assert!(
        !before.is_empty(),
        "the provider trust baseline is populated"
    );
    let order = load(&mut env, ORDER);
    let after_order = trusted(&env);
    assert_eq!(after_order, before, "Nat Order adds no trust");
    let matrix = load(&mut env, MATRIX);
    let after_matrix = trusted(&env);
    assert_eq!(after_matrix, before, "NatMatrix adds no trust");
    eprintln!(
        "trusted identities: {} -> {} -> {} (equal sets)",
        before.len(),
        after_order.len(),
        after_matrix.len()
    );

    let mono = owned(&env, &order, &format!("{ORDER}.{MONO}"));
    let law = owned(&env, &matrix, &format!("{MATRIX}.{LAW}"));
    let vector = owned(&env, &matrix, &format!("{MATRIX}.dot_two_leq_self_sum"));
    let scalar = owned(&env, &matrix, &format!("{MATRIX}.two_mul_leq_squares"));
    assert!(cites(body(&env, law), vector), "law cites the vector bound");
    assert!(cites(body(&env, law), mono), "law cites Nat Order's bound");
    assert!(
        cites(body(&env, vector), scalar),
        "vector bound cites the scalar bound"
    );
    assert!(
        cites(body(&env, vector), mono),
        "vector bound cites Nat Order's bound"
    );

    for helper in [
        "dot_two_leq_self_sum",
        "two_mul_leq_squares",
        "mul_add_expand",
        "add_regroup",
        "mul_shuffle",
        "mul_suc_suc",
        "mul_suc_left",
        "leq_transport",
    ] {
        let qualified = format!("{MATRIX}.{helper}");
        let result = env.elaborate_file(&format!("import {MATRIX} ({helper})"));
        assert!(
            matches!(&result, Err(ElabError::UnboundName { name, .. }) if name == &qualified),
            "{helper} must refuse selective import: {result:?}"
        );
    }
}

fn seed_cases(seed: &str) -> (&str, &str) {
    let required: BTreeSet<_> = [OPEN, CLOSED].into_iter().chain(CONTROLS).collect();
    let mut accepted = None;
    let mut refused = None;
    for fence in extract_ken_md(seed)
        .expect("§29 seed fences extract")
        .fences
    {
        if fence.role != KenMdFenceRole::Source {
            continue;
        }
        let source = &seed[fence.body_range];
        let decls = parse_decls(source).expect("§29 seed source parses");
        let mut rows = BTreeSet::new();
        for decl in &decls {
            if let SourceDecl::TheoremDecl { name, .. } = decl {
                assert!(rows.insert(name.as_str()), "duplicate seed theorem {name}");
            }
        }
        if rows == required {
            assert!(
                accepted.replace(source).is_none(),
                "ambiguous §29 accepted fence"
            );
        } else if rows == BTreeSet::from([TWIN]) {
            assert!(
                refused.replace(source).is_none(),
                "ambiguous §29 refusal fence"
            );
        }
    }
    (
        accepted.expect("required §29 accepted theorem identities"),
        refused.expect("required §29 refusal theorem identity"),
    )
}

fn assert_open_application(mut application: &Term, law: GlobalId) {
    const BINDERS: [&str; 3] = ["n", "xs", "ys"];
    for binder in BINDERS {
        let Term::Lam(_, inner) = application else {
            panic!("{OPEN} must abstract n, xs and ys: missing {binder}");
        };
        application = inner;
    }
    // Peel from ys (index 0) back to n (index 2). An unused binder or a
    // specialized argument is not evidence of the fully open law client.
    for (index, binder) in BINDERS.into_iter().rev().enumerate() {
        let Term::App(function, argument) = application else {
            panic!("{OPEN} must pass {binder} to the owned law");
        };
        assert_eq!(
            argument.as_ref(),
            &Term::Var(index),
            "{OPEN} must pass the open variable {binder} to the owned law"
        );
        application = function;
    }
    assert!(
        matches!(application, Term::Const { id, .. } if *id == law),
        "{OPEN} must directly apply the owned law"
    );
}

fn check_prefix(source: &str) -> ElabEnv {
    let mut env = providers();
    load(&mut env, ORDER);
    let matrix = load(&mut env, MATRIX);
    let law = owned(&env, &matrix, &format!("{MATRIX}.{LAW}"));
    let before = trusted(&env);
    let ids = env
        .elaborate_file(source)
        .expect("accepted §29 client checks");
    assert_open_application(body(&env, owned(&env, &ids, OPEN)), law);
    assert!(
        cites(body(&env, owned(&env, &ids, CLOSED)), law),
        "{CLOSED} cites the owned law"
    );
    for name in CONTROLS {
        assert!(
            !cites(body(&env, owned(&env, &ids, name)), law),
            "{name} checks independently of the law"
        );
    }
    assert_eq!(trusted(&env), before, "the seed prefix adds no trust");
    env
}

/// Promise class: durable invariant.
/// MEASURED: the selected open row passes all three bound variables to the
/// owned law; the closed controls check, and the equality twin is refused
/// within its own declaration in a fresh environment.
/// CLAIMED: the bound is usable without fixing length or vectors; it need
/// not be equality. THE GAP: the finite controls distinguish these particular
/// vector pairs, not every possible equality case.
#[test]
fn checked_in_seed_keeps_the_bound_open_and_refuses_orthogonal_equality() {
    let path = root().join(SEED);
    let seed = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "checked-in §29 seed required at {}: {error}",
            path.display()
        )
    });
    let (accepted, refused) = seed_cases(&seed);
    let mut env = check_prefix(accepted);
    let decls = parse_decls(refused).expect("refusal program parses");
    let [SourceDecl::TheoremDecl {
        name, params, span, ..
    }] = decls.as_slice()
    else {
        panic!("the refusal program contains only the equality twin");
    };
    assert!(name == TWIN && params.is_empty(), "the twin is closed");
    match env.elaborate_file(refused) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: found,
        }) if found.start >= span.start && found.start < found.end && found.end <= span.end => {
            eprintln!("{TWIN}: KernelRejected(TypeMismatch) at {found:?}");
        }
        other => panic!("{TWIN} must kernel-refuse within its declaration: {other:?}"),
    }
}
