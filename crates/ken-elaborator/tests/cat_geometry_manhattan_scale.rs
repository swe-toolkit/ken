//! Spec 67 §28: right-scaling both points scales Manhattan distance.
//! The checked-in CV seed is a package-test input, not an official runner result.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.Geometry.NatBox";
const LAW: &str = "Algorithm.Geometry.NatBox.manhattan::scale";
const HELPER: &str = "Algorithm.Geometry.NatBox.axis_distance_scale";
const MUL_ADD: &str = "Data.Numeric.Nat.Arithmetic.mul_add_distrib_l";
const MUL_SUB: &str = "Data.Numeric.Nat.Order.mul_sub_distrib_l";
const OPEN: &str = "scaled_distance_open";
const CLOSED: &str = "scaled_closed_by_law";
const TWIN: &str = "refuse_scale_preserves_distance";
const SEED: &str = "conformance/stdlib/geometry/seed-manhattan-scale.md";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[root().join("catalog/packages")], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn provider_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn cites(env: &ElabEnv, theorem: GlobalId, dependency: GlobalId) -> bool {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(theorem) else {
        panic!("{theorem:?} must have a checked Transparent body");
    };
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// Promise class: durable invariant.
/// MEASURED: the exact provider-first trust set is unchanged across loading
/// NatBox, the owned Transparent law cites its axis helper and distribution,
/// and the helper cannot be imported. CLAIMED: the attached scaling law adds
/// no trust or public helper. THE GAP: the providers' trust is inherited;
/// helper visibility is checked at the selective-import boundary.
#[test]
fn manhattan_scale_is_owned_checked_and_adds_no_trust() {
    let mut env = provider_env();
    let before = trusted(&env);
    let owned = load(&mut env, PACKAGE);
    let after = trusted(&env);
    eprintln!("§28 trusted GlobalIds: {} → {}", before.len(), after.len());
    assert!(!before.is_empty(), "inherited provider trust is nonempty");
    assert_eq!(after, before, "NatBox adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "NatBox owns no trusted identity"
    );
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "NatBox owns the attached scaling law");
    let helper = env.globals[HELPER];
    assert!(
        owned.contains(&helper),
        "NatBox owns the private axis proof"
    );
    assert!(cites(&env, law, helper), "the law cites the axis proof");
    assert!(
        cites(&env, law, env.globals[MUL_ADD]),
        "the law cites multiplication over addition"
    );
    assert!(
        cites(&env, helper, env.globals[MUL_SUB]),
        "the axis proof cites multiplication over saturated subtraction"
    );
    match env.elaborate_file("import Algorithm.Geometry.NatBox (axis_distance_scale)") {
        Err(ElabError::UnboundName { name, .. }) if name == HELPER => {}
        other => panic!("the axis proof must refuse selective import: {other:?}"),
    }
}

fn seed_case<'a>(seed: &'a str, expected: &[&str]) -> &'a str {
    let expected: BTreeSet<_> = expected.iter().copied().collect();
    let mut selected = None;
    for fence in extract_ken_md(seed)
        .expect("§28 seed fences extract")
        .fences
    {
        if fence.role != KenMdFenceRole::Source {
            continue;
        }
        let source = &seed[fence.body_range];
        let decls = parse_decls(source).expect("§28 seed source parses");
        // The refused program repeats the accepted client's open row.
        let mut identities = BTreeSet::new();
        for decl in &decls {
            if let SourceDecl::TheoremDecl { name, .. } = decl {
                if [OPEN, TWIN].contains(&name.as_str()) {
                    assert!(
                        identities.insert(name.as_str()),
                        "duplicate seed theorem {name}"
                    );
                }
            }
        }
        if identities == expected
            || (expected.contains(TWIN) && identities == BTreeSet::from([TWIN]))
        {
            assert!(
                selected.replace(source).is_none(),
                "ambiguous seed case {expected:?}"
            );
        }
    }
    selected.unwrap_or_else(|| panic!("seed case {expected:?} is absent"))
}

fn checked_theorem(env: &ElabEnv, ids: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(ids.contains(&id), "{name} belongs to this checked client");
    assert!(
        matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
        "{name} has a checked Transparent body"
    );
    id
}

fn assert_open_law_application(env: &ElabEnv, theorem: GlobalId, nat: &Term, law: GlobalId) {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(theorem) else {
        panic!("{OPEN} must have a checked Transparent body");
    };
    let mut application = body;
    const BINDERS: [&str; 5] = ["px", "py", "qx", "qy", "k"];
    for binder in BINDERS {
        let Term::Lam(domain, inner) = application else {
            panic!("{OPEN} must abstract five open Nat parameters: missing {binder}");
        };
        assert_eq!(domain.as_ref(), nat, "{OPEN}: {binder} must be Nat");
        application = inner;
    }
    // Peel from the last argument (k, index 0) to the first (px, index 4).
    // Merely counting lambdas would accept unused coordinate binders.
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
        "{OPEN} must apply the owned law directly to the five open variables"
    );
}

fn check_accepted(source: &str) -> ElabEnv {
    let mut env = provider_env();
    load(&mut env, PACKAGE);
    let before = trusted(&env);
    let law = env.globals[LAW];
    let nat = Term::indformer(env.globals["Nat"], vec![]);
    let ids = env
        .elaborate_file(source)
        .expect("the complete accepted seed client checks");
    let open = checked_theorem(&env, &ids, OPEN);
    assert_open_law_application(&env, open, &nat, law);
    let closed = checked_theorem(&env, &ids, CLOSED);
    assert!(cites(&env, closed, law), "{CLOSED} must cite the owned law");
    for name in [
        "original_distance_is_one",
        "scaled_distance_is_two",
        "control_scaled_closed",
    ] {
        let id = checked_theorem(&env, &ids, name);
        assert!(
            !cites(&env, id, law),
            "{name} checks independently of the law"
        );
    }
    assert_eq!(trusted(&env), before, "the accepted seed adds no trust");
    env
}

/// Promise class: durable invariant.
/// MEASURED: the open client passes five distinct bound Nat variables to the
/// owned law; the closed client cites it, the controls check without it, and
/// the twin refuses within its own declaration.
/// CLAIMED: clients can apply the law without fixing coordinates or scale;
/// for the closed pair, scaling by two takes the distance from one to two.
/// THE GAP: the direct application checks public usability, not the derivation
/// of the law; the closed controls only discriminate this pair.
#[test]
fn checked_in_seed_scales_the_distance_and_refuses_invariance() {
    let path = root().join(SEED);
    let seed = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "checked-in §28 seed required at {}: {error}",
            path.display()
        )
    });
    let accepted = seed_case(&seed, &[OPEN]);
    let mut accepted_env = check_accepted(accepted);

    let refused = seed_case(&seed, &[OPEN, TWIN]);
    let decls = parse_decls(refused).expect("refused seed program parses");
    let Some(SourceDecl::TheoremDecl {
        name, params, span, ..
    }) = decls.last()
    else {
        panic!("the refused program ends in the twin theorem");
    };
    assert!(
        name == TWIN && params.is_empty(),
        "the appended twin is a closed declaration"
    );
    let (prefix, twin) = refused.split_at(span.start);
    let claim_end = span.end - span.start;
    // The accepted environment is fresh and has checked only the complete
    // accepted program. If the refused fence repeats it, check that prefix
    // separately before trying its twin.
    if decls.len() > 1 {
        accepted_env = check_accepted(prefix);
    }
    match accepted_env.elaborate_file(twin) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start < span.end && span.end <= claim_end => {
            eprintln!("{TWIN}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{TWIN} must kernel-refuse within its own declaration: {other:?}"),
    }
}
