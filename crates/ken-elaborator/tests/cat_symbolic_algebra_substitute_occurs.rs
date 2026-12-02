//! Spec 66 §29: an occurring index contributes its replacement's variables.
//! These are package checks, not official conformance-runner execution.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.SymbolicAlgebra.NatPolynomial";
const LAW: &str = "Algorithm.SymbolicAlgebra.NatPolynomial.substitute_occurs";
const OR_CASES: &str = "Core.Classes.LawfulClasses.or_cases";
const OPEN: &str = "substitute_occurs_open";
const SUM: &str = "occurs_in_sum";
const TWIN: &str = "refuse_occurs_without_occurrence";
const SEED: &str = "conformance/stdlib/symbolic-algebra/seed-substitute-occurs.md";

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
/// MEASURED: the package load preserves exact provider-first trust identities;
/// the owned Transparent law cites `or_cases`. CLAIMED: the package adds a
/// checked law without adding trust. THE GAP: the providers' existing trust
/// is inherited, and a citation does not show that the proof route is unique.
#[test]
fn substitution_occurrence_law_is_owned_checked_and_trust_neutral() {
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
    assert!(owned.contains(&law), "NatPolynomial owns the law");
    assert!(
        cites(&env, law, env.globals[OR_CASES]),
        "the checked law cites or_cases"
    );
}

fn seed_case<'a>(seed: &'a str, expected: &[&str]) -> &'a str {
    let expected: BTreeSet<_> = expected.iter().copied().collect();
    let mut matches = None;
    for fence in extract_ken_md(seed)
        .expect("§29 seed fences extract")
        .fences
    {
        if fence.role != KenMdFenceRole::Source {
            continue;
        }
        let source = &seed[fence.body_range];
        let decls = parse_decls(source).expect("§29 seed source parses");
        // A program that repeats the accepted prefix has both case markers.
        let mut markers = BTreeSet::new();
        for decl in &decls {
            if let SourceDecl::TheoremDecl { name, .. } = decl {
                if [OPEN, TWIN].contains(&name.as_str()) {
                    assert!(
                        markers.insert(name.as_str()),
                        "duplicate seed theorem {name}"
                    );
                }
            }
        }
        if markers == expected {
            assert!(
                matches.replace(source).is_none(),
                "ambiguous seed case {expected:?}"
            );
        }
    }
    matches.unwrap_or_else(|| panic!("seed case {expected:?} is absent"))
}

fn checked_theorem(env: &ElabEnv, ids: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(ids.contains(&id), "{name} belongs to this checked client");
    assert!(
        matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
        "{name} is checked and Transparent"
    );
    id
}

fn check_accepted(source: &str) -> ElabEnv {
    let mut env = provider_env();
    load(&mut env, PACKAGE);
    let before = trusted(&env);
    let ids = env
        .elaborate_file(source)
        .expect("the complete §29 accepted client checks");
    let law = env.globals[LAW];
    for name in [OPEN, SUM] {
        let row = checked_theorem(&env, &ids, name);
        assert!(cites(&env, row, law), "{name} must cite the owned law");
    }
    for name in [
        "at_one_value",
        "at_one_lacks_two",
        "at_zero_value",
        "at_zero_has_two",
        "control_occurs_at_zero",
    ] {
        let row = checked_theorem(&env, &ids, name);
        assert!(
            !cites(&env, row, law),
            "{name} checks independently of the law"
        );
    }
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    env
}

/// Promise class: durable invariant.
/// MEASURED: the full accepted client checks, its named open and sum cases
/// cite the owner, and the ruled value and occurrence controls check without
/// that citation. The twin refuses within its own appended declaration.
/// CLAIMED: the closed example distinguishes a used index from an unused one.
/// THE GAP: the example alone does not prove the generic result, and the
/// diagnostic's declaration span does not identify a smaller failing term.
#[test]
fn checked_in_seed_distinguishes_the_occurring_index_from_the_unused_twin() {
    let path = root().join(SEED);
    let seed = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "checked-in §29 seed required at {}: {error}",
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
