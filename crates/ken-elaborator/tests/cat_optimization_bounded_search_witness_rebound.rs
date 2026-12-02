//! Spec 72 §2.10: the least hit persists at any bound above it.
//! The checked-in CV seed is a package-test input, not an official runner result.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.Optimization.BoundedSearch";
const LAW: &str = "Algorithm.Optimization.BoundedSearch.find_below_witness_rebound";
const OPEN: &str = "witness_rebound_open";
const CLOSED: &str = "rebound_ten_to_four";
const TWIN: &str = "refuse_rebound_ten_to_three";
const SEED: &str = "conformance/stdlib/optimization/seed-bounded-search-witness-rebound.md";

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
        "Core.Logic.Conjunction",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
        "Data.Numeric.Nat.Arithmetic",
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
/// BoundedSearch, and the owned Transparent law cites the existing hit and
/// leastness proofs. CLAIMED: the rebound law is checked at zero new trust.
/// THE GAP: the providers' own existing trust is not audited by this test.
#[test]
fn witness_rebound_is_owned_checked_and_adds_no_trust() {
    let mut env = provider_env();
    let before = trusted(&env);
    let owned = load(&mut env, PACKAGE);
    let after = trusted(&env);
    eprintln!(
        "§2.10 trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert!(!before.is_empty(), "inherited provider trust is nonempty");
    assert_eq!(after, before, "BoundedSearch adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "BoundedSearch owns no trusted identity"
    );
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "BoundedSearch owns the rebound law");
    for dependency in [
        "Algorithm.Optimization.BoundedSearch.find_below_least_hit",
        "Algorithm.Optimization.BoundedSearch.find_below_sound",
        "Algorithm.Optimization.BoundedSearch.find_below_least",
        "Core.Logic.Conjunction.and_snd",
    ] {
        assert!(
            cites(&env, law, env.globals[dependency]),
            "the checked law cites {dependency}"
        );
    }
}

fn seed_case<'a>(seed: &'a str, expected: &[&str]) -> &'a str {
    let expected: BTreeSet<_> = expected.iter().copied().collect();
    let mut selected = None;
    for fence in extract_ken_md(seed)
        .expect("§2.10 seed fences extract")
        .fences
    {
        if fence.role != KenMdFenceRole::Source {
            continue;
        }
        let source = &seed[fence.body_range];
        let decls = parse_decls(source).expect("§2.10 seed source parses");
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
        if identities == expected {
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

fn check_accepted(source: &str) -> ElabEnv {
    let mut env = provider_env();
    load(&mut env, PACKAGE);
    let before = trusted(&env);
    let law = env.globals[LAW];
    let ids = env
        .elaborate_file(source)
        .expect("the complete accepted seed client checks");
    for name in [OPEN, CLOSED] {
        let id = checked_theorem(&env, &ids, name);
        assert!(cites(&env, id, law), "{name} must cite the owned law");
    }
    for name in [
        "found_below_ten",
        "found_below_four",
        "none_below_three",
        "control_ten_to_four",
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
/// MEASURED: the named open and closed clients cite the owned law. The
/// controls check independently, and the isolated ten-to-three claim
/// refuses within its own theorem after a fresh accepted prefix.
/// CLAIMED: the result at four preserves the least hit, but a bound equal
/// to that hit excludes it. THE GAP: the closed observations establish only
/// this example; the checked open law establishes the general result.
#[test]
fn checked_in_seed_preserves_the_hit_at_four_but_not_at_three() {
    let path = root().join(SEED);
    let seed = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "checked-in §2.10 seed required at {}: {error}",
            path.display()
        )
    });
    check_accepted(seed_case(&seed, &[OPEN]));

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
    match check_accepted(prefix).elaborate_file(twin) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start < span.end && span.end <= claim_end => {
            eprintln!("{TWIN}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{TWIN} must kernel-refuse within its own declaration: {other:?}"),
    }
}
