//! Spec 69 §28: an outer window preserves the result of its nested window.
//! The package tests check the public proof route and the seed programs,
//! not official conformance-runner execution.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const TRACE: &str = "Data.Time.EventTrace";
const LAW: &str = "Data.Time.EventTrace.trace_window_nested_absorb";
const FUSION: &str = "Data.Time.EventTrace.trace_window_window";
const OPEN: &str = "nested_absorb_open";
const CLOSED: &str = "nested_absorb_closed_instance";
const TWIN: &str = "refuse_absorb_non_nested";
const SEED: &str = "conformance/stdlib/time-and-events/seed-window-nested-absorb.md";

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[repository().join("catalog/packages")], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn provider_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("fresh compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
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

fn fresh_prefix(accepted: &str) -> ElabEnv {
    let mut env = provider_env();
    load(&mut env, TRACE);
    env.elaborate_file(accepted)
        .expect("the complete accepted seed checks before this probe");
    env
}

fn seed() -> String {
    let path = repository().join(SEED);
    match std::fs::read_to_string(&path) {
        Ok(seed) => seed,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            // The independent Foundation child does not contain the CV file.
            // Assembled runs always use the committed seed when it is present.
            let fixture = std::env::var_os("KEN_NESTED_ABSORB_AUTHOR_SEED").unwrap_or_else(|| {
                panic!(
                    "{} is absent; standalone author runs require KEN_NESTED_ABSORB_AUTHOR_SEED",
                    path.display()
                )
            });
            eprintln!("Using standalone author seed input {fixture:?}");
            std::fs::read_to_string(&fixture)
                .unwrap_or_else(|error| panic!("cannot read author seed {fixture:?}: {error}"))
        }
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    }
}

fn seed_case<'a>(seed: &'a str, expected: &[&str]) -> &'a str {
    let expected: BTreeSet<_> = expected.iter().copied().collect();
    let mut selected = None;
    for fence in extract_ken_md(seed).expect("seed fences extract").fences {
        if fence.role != KenMdFenceRole::Source {
            continue;
        }
        let source = &seed[fence.body_range];
        let decls = parse_decls(source).expect("seed source parses");
        // The refused program repeats the accepted client. Distinguish them
        // by the combination of case identities, not by fence order.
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

fn cites(env: &ElabEnv, id: GlobalId, dependency: GlobalId) -> bool {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{id:?} must have a checked Transparent body");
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
/// MEASURED: exact trust identities agree through the EventTrace load; the
/// owned law cites fusion, and the public open and closed seed clients cite
/// the owned law. CLAIMED: the public checked rule is reusable without new
/// trust. THE GAP: inherited provider trust remains; closed computations
/// alone do not check the generic rule.
#[test]
fn nested_absorption_is_owned_checked_and_adds_no_trust() {
    let seed = seed();
    let accepted = seed_case(&seed, &[OPEN]);
    let mut env = provider_env();
    let before = trusted(&env);
    let owned = load(&mut env, TRACE);
    let after = trusted(&env);
    assert!(!before.is_empty(), "inherited provider trust is nonempty");
    eprintln!(
        "EventTrace trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(after, before, "§28 adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "EventTrace owns no trusted identity"
    );

    let client = env
        .elaborate_file(accepted)
        .expect("the entire accepted seed checks");
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "EventTrace owns the law");
    assert!(
        cites(&env, law, env.globals[FUSION]),
        "the law must cite window fusion"
    );
    let open = env.globals[OPEN];
    assert!(
        client.contains(&open) && cites(&env, open, law),
        "the public open client must cite the owned law"
    );
    assert!(
        parse_decls(accepted)
            .expect("accepted seed parses")
            .iter()
            .any(
                |decl| matches!(decl, SourceDecl::TheoremDecl { name, params, .. }
                if name == CLOSED && params.is_empty())
            ),
        "{CLOSED} must be a closed theorem in the accepted seed"
    );
    let closed = env.globals[CLOSED];
    assert!(
        client.contains(&closed),
        "{CLOSED} must belong to the accepted client"
    );
    assert!(cites(&env, closed, law), "{CLOSED} must cite the owned law");
    assert_eq!(trusted(&env), after, "the accepted program adds no trust");
}

fn expect_refl_mismatch(env: &mut ElabEnv, source: &str, label: &str) {
    let refl = source.rfind("Refl").expect("probe ends at a Refl token");
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span, .. })
            if span.start == refl && span.end == refl + "Refl".len() =>
        {
            eprintln!("{label}: TypeMismatch at the local Refl token {span:?}");
        }
        other => panic!("{label} must refuse at its own Refl token: {other:?}"),
    }
}

/// Promise class: durable invariant.
/// MEASURED: after the full seed checks, the non-nested twin refuses at its
/// own `Refl`. CLAIMED: the outer window can drop an inner event if the
/// bounds are not nested. THE GAP: the seed's two exact values on this trace
/// explain the refusal; the diagnostic alone cannot prove the generic law.
#[test]
fn complete_seed_checks_before_non_nested_twin_refuses() {
    let seed = seed();
    let refused = seed_case(&seed, &[OPEN, TWIN]);
    let decls = parse_decls(refused).expect("refused seed program parses");
    let Some(SourceDecl::TheoremDecl {
        name, params, span, ..
    }) = decls.last()
    else {
        panic!("the refused program must end in the twin theorem");
    };
    assert!(
        name == TWIN && params.is_empty(),
        "the appended twin is closed"
    );
    let (prefix, twin) = refused.split_at(span.start);
    expect_refl_mismatch(&mut fresh_prefix(prefix), twin, TWIN);
}

/// Promise class: transition sentinel. Revisit these probes if an intended
/// conversion extension makes the open AC-2 witness close by computation.
/// MEASURED: replacing the checked open proof, without changing its goal,
/// with either computation terminal refuses. CLAIMED: the open seed differs
/// from the closed `Refl` controls. THE GAP: these probes distinguish this
/// open goal; they don't say what can compute on every partially open input.
#[test]
fn open_seed_goal_does_not_close_by_computation() {
    let seed = seed();
    let accepted = seed_case(&seed, &[OPEN]);
    let decls = parse_decls(accepted).expect("accepted seed parses");
    let (start, body_start) = decls
        .iter()
        .find_map(|decl| match decl {
            SourceDecl::TheoremDecl {
                name, span, body, ..
            } if name == OPEN => Some((span.start, body.span().start)),
            _ => None,
        })
        .expect("open seed theorem exists");
    // Keep the parsed binders and goal, change the name to avoid rebinding
    // the accepted theorem, and replace only the proof. These are probes,
    // not additional conformance seed rows.
    let header = accepted[start..body_start].replacen(OPEN, "open_computation_probe", 1);
    let refl = format!("{header}λlo_nested. λhi_nested. Refl");
    expect_refl_mismatch(&mut fresh_prefix(accepted), &refl, "open Refl probe");
    let proved = format!("{header}λlo_nested. λhi_nested. Proved");
    let proof = proved.rfind("Proved").unwrap();
    match fresh_prefix(accepted).elaborate_file(&proved) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start <= proof
            && proof + "Proved".len() <= span.end
            && span.end <= proved.len() =>
        {
            eprintln!("open Proved probe: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("open Proved must kernel-refuse within its own theorem: {other:?}"),
    }
}
