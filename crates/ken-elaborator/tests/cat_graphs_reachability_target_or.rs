//! Spec 62 §26: reachability distributes over a disjunctive target.
//! Promise class: durable invariant. The released seed supplies Ken clients
//! for these package tests, not an official conformance run.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{
    extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole, Type as SourceType,
};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const GRAPH: &str = "Algorithm.Graphs.Dependency";
const LAW: &str = "Algorithm.Graphs.Dependency.graph_reachable_target_or";
const TARGET: &str = "Algorithm.Graphs.Dependency.target_or";
const OPEN: &str = "target_or_open";
const REACHES_TRUE: &str = "one_edge_reaches_true";
const TWIN: &str = "refused_target_and";

const GENERIC: &str = r#"import Data.Finite.Finite (Finite)
import Core.Classes.LawfulClasses (bool_or)
import Algorithm.Graphs.Dependency (Graph, graph_reachable, target_or, graph_reachable_target_or)

theorem generic_target_or
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (p : q → Bool) (r : q → Bool)
    : Equal Bool
        (graph_reachable q fq g s (target_or q p r))
        (bool_or (graph_reachable q fq g s p) (graph_reachable q fq g s r)) =
  graph_reachable_target_or q fq g s p r
"#;

// These obligations check the seed's closed facts at the intended types. The
// three True/False observations alone are not evidence for the false twin
// unless the very predicate named by the twin appears in the closed claim.
const COUNTEREXAMPLE: &str = r#"import Algorithm.Graphs.Dependency (edge)

theorem actual_edge : Equal Bool (edge Bool false_to_true False True) True = Proved
theorem no_false_loop : Equal Bool (edge Bool false_to_true False False) False = Proved
theorem no_true_loop : Equal Bool (edge Bool false_to_true True True) False = Proved
theorem no_back_edge : Equal Bool (edge Bool false_to_true True False) False = Proved

theorem left_search : Equal Bool (graph_reachable Bool bool_finite false_to_true False is_true) True =
  one_edge_reaches_true

theorem right_search : Equal Bool (graph_reachable Bool bool_finite false_to_true False is_false) True =
  one_edge_reaches_false

theorem conjunctive_search
    : Equal Bool (graph_reachable Bool bool_finite false_to_true False (target_and is_true is_false)) False =
  one_edge_misses_both

theorem intended_twin_at_witness
    : Equal Bool
        (graph_reachable Bool bool_finite false_to_true False (target_and is_true is_false))
        (bool_and
          (graph_reachable Bool bool_finite false_to_true False is_true)
          (graph_reachable Bool bool_finite false_to_true False is_false))
      → Equal Bool False True =
  and_split_refuted
"#;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load_graph(env: &mut ElabEnv) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[repo().join("catalog/packages")], GRAPH)
        .expect("Dependency root-loads with its checked target law")
}

fn graph_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    load_graph(&mut env);
    env
}

fn cites(env: &ElabEnv, decl: GlobalId, dependency: GlobalId) -> bool {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(decl) else {
        panic!("{decl:?} must have a checked transparent body");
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

fn read_seed() -> String {
    let path = repo().join("conformance/stdlib/graphs/seed-reachability-target-or.md");
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

// Identify fixtures by the declarations they carry, not headings or offsets
// in Markdown. The compute-only fixtures can share the open theorem's name.
fn seed_case<'a>(seed: &'a str, theorem: &str) -> &'a str {
    let mut selected = None;
    for fence in extract_ken_md(seed)
        .expect("§26 seed Ken fences extract")
        .fences
        .into_iter()
        .filter(|fence| fence.role == KenMdFenceRole::Source)
    {
        let source = &seed[fence.body_range];
        let decls = parse_decls(source).expect("§26 seed source parses");
        let has = |needle| {
            decls
                .iter()
                .any(|decl| matches!(decl, SourceDecl::TheoremDecl { name, .. } if name == needle))
        };
        if has(theorem) && (theorem == TWIN || !has(TWIN)) {
            assert!(selected.replace(source).is_none(), "duplicate {theorem}");
        }
    }
    selected.unwrap_or_else(|| panic!("missing seed theorem {theorem}"))
}

/// MEASURED: exact nonempty trusted sets agree, both exports are owned and
/// Transparent, the generic client cites the law, and the helper import fails.
/// CLAIMED: the generic law is public without new trust or exposing its
/// witness extractor. THE GAP: provider trust remains; this is selective
/// import behavior, not a full export inventory or a unique proof route.
#[test]
fn generic_target_or_is_owned_checked_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    let roots = [repo().join("catalog/packages")];
    for provider in [
        "Core.Logic.Conjunction",
        "Data.Finite.Finite",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
        "Core.Logic.Or",
        "Data.Collections.List",
        "Data.Numeric.Nat.Order",
        "Data.Sums.Combinators",
        "Algorithm.FormalLanguages.Dfa",
        "Algorithm.FormalLanguages.Reachability",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust baseline is nonempty");
    let owned = load_graph(&mut env);
    let after = trusted(&env);
    eprintln!(
        "Dependency trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(
        after, before,
        "Dependency adds no trusted GlobalId identity"
    );

    for name in [TARGET, LAW] {
        let id = env.globals[name];
        assert!(owned.contains(&id), "{name} belongs to Dependency");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} must be Transparent"
        );
    }
    let law = env.globals[LAW];
    for dependency in [
        "Algorithm.Graphs.Dependency.graph_reachable_target_monotone",
        "Algorithm.Graphs.Dependency.graph_reachable_complete",
        "Algorithm.Graphs.Dependency.graph_find_walk_some",
        "Algorithm.Graphs.Dependency.require_some",
        "Core.Classes.LawfulClasses.bool_eq_from_iff",
        "Core.Classes.LawfulClasses.or_cases",
        "Core.Classes.LawfulClasses.or_left",
        "Core.Classes.LawfulClasses.or_right",
    ] {
        let id = env.globals[dependency];
        assert!(cites(&env, law, id), "{LAW} must cite {dependency}");
    }
    let rows = env
        .elaborate_file(GENERIC)
        .expect("generic selective-import client checks");
    let client = env.globals["generic_target_or"];
    assert!(rows.contains(&client) && cites(&env, client, law));
    assert_eq!(
        trusted(&env),
        before,
        "generic client adds no trusted identity"
    );

    match env.elaborate_file(&format!("import {GRAPH} (require_some)")) {
        Err(ElabError::UnboundName { name, .. }) => {
            assert_eq!(name, format!("{GRAPH}.require_some"))
        }
        other => panic!("require_some must stay unimportable: {other:?}"),
    }
}

/// MEASURED: the accepted client uses the law only for the open row, the
/// conjunctive twin fails at its own theorem, and closed controls refute its
/// claim on the one-edge graph. CLAIMED: reachability does not distribute
/// over target conjunction. THE GAP: refusal alone would not show falsity.
#[test]
fn authored_target_or_checks_and_conjunctive_twin_refuses() {
    let seed = read_seed();
    let accepted = seed_case(&seed, REACHES_TRUE);
    let mut env = graph_env();
    let law = env.globals[LAW];
    let before = trusted(&env);
    let rows = env
        .elaborate_file(accepted)
        .expect("full accepted seed checks");
    for (name, expected) in [
        (OPEN, true),
        (REACHES_TRUE, false),
        ("one_edge_reaches_false", false),
        ("one_edge_misses_both", false),
        ("and_split_refuted", false),
        ("both", false),
    ] {
        let id = env.globals[name];
        assert!(rows.contains(&id), "{name} belongs to the accepted client");
        assert_eq!(cites(&env, id, law), expected, "{name} citation to {LAW}");
    }
    assert_eq!(
        trusted(&env),
        before,
        "accepted seed adds no trusted identity"
    );

    let refused = seed_case(&seed, TWIN);
    let claim = parse_decls(refused)
        .expect("refused seed parses")
        .into_iter()
        .find_map(|decl| match decl {
            SourceDecl::TheoremDecl { name, span, .. } if name == TWIN => Some(span),
            _ => None,
        })
        .expect("conjunctive twin declaration span");
    // The released twin is standalone: its own copy of the accepted
    // prefix and its local target_and must both check before the refusal.
    let prefix = &refused[..claim.start];
    let mut witness = graph_env();
    witness.elaborate_file(prefix).expect("twin prefix checks");
    witness
        .elaborate_file(COUNTEREXAMPLE)
        .expect("checked one-edge counterexample to the twin at is_true and is_false");
    assert_eq!(
        trusted(&witness),
        before,
        "closed witness adds no trusted identity"
    );

    let mut fresh = graph_env();
    fresh
        .elaborate_file(prefix)
        .expect("fresh standalone twin prefix checks");
    expect_kernel_mismatch(&mut fresh, &refused[claim.start..claim.end], TWIN);
}

/// MEASURED: the released generic and conversion applications cite the law,
/// while the closed disjunctive search computes and does not cite it.
/// CLAIMED: equivalent client predicates work by conversion. THE GAP: these
/// are two checked representations, not a decision procedure for equivalence.
#[test]
fn authored_generic_conversion_and_closed_search_check() {
    let seed = read_seed();
    for (key, names, expected) in [
        (
            "generic_target_or_open",
            &["generic_target_or_open"][..],
            true,
        ),
        (
            "either_uses_target_or",
            &["either_uses_target_or", "either_fn_uses_target_or"][..],
            true,
        ),
        (
            "one_edge_reaches_either",
            &["one_edge_reaches_either"][..],
            false,
        ),
    ] {
        let mut env = graph_env();
        let law = env.globals[LAW];
        let before = trusted(&env);
        let rows = env
            .elaborate_file(seed_case(&seed, key))
            .unwrap_or_else(|error| panic!("released {key} client must check: {error:?}"));
        for &name in names {
            let id = env.globals[name];
            assert!(rows.contains(&id), "{name} belongs to the checked client");
            assert_eq!(cites(&env, id, law), expected, "{name} citation to {LAW}");
        }
        assert_eq!(trusted(&env), before, "{key} adds no trusted identity");
    }
}

/// MEASURED: flipping each closed expected value, with its subject and proof
/// unchanged, kernel-refuses in its own theorem. CLAIMED: the two values
/// distinguish one disjunct from the conjunction. THE GAP: this measures a
/// single closed witness, not the behavior of arbitrary predicates.
#[test]
fn wrong_closed_target_answers_refuse() {
    let seed = read_seed();
    let accepted = seed_case(&seed, REACHES_TRUE);
    for (name, expected, wrong) in [
        (REACHES_TRUE, "True", "False"),
        ("one_edge_misses_both", "False", "True"),
    ] {
        let (claim, result) = parse_decls(accepted)
            .expect("accepted seed parses")
            .into_iter()
            .find_map(|decl| match decl {
                SourceDecl::TheoremDecl {
                    name: decl_name,
                    theorem: SourceType::TApp(_, rhs, _),
                    span,
                    ..
                } if decl_name == name => match *rhs {
                    SourceType::TVar(value, result) if value == expected => Some((span, result)),
                    other => panic!("{name} must claim {expected}, found {other:?}"),
                },
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing accepted equality {name}"));
        let mut fresh = graph_env();
        fresh
            .elaborate_file(&accepted[..claim.start])
            .expect("fresh closed prefix checks");
        let source = format!(
            "{}{wrong}{}",
            &accepted[claim.start..result.start],
            &accepted[result.end..claim.end]
        );
        expect_kernel_mismatch(&mut fresh, &source, name);
    }
}

fn expect_kernel_mismatch(env: &mut ElabEnv, source: &str, name: &str) {
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start < span.end && span.end <= source.len() => {
            eprintln!("{name}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{name} must kernel-refuse at its own theorem: {other:?}"),
    }
}

/// MEASURED: replacing only the accepted open proof by either computation
/// terminal fails in that declaration after a fresh accepted prefix.
/// CLAIMED: this is an open law application, not computation alone.
/// THE GAP: other non-computational proofs are not excluded.
#[test]
fn authored_open_target_or_does_not_close_by_computation() {
    let seed = read_seed();
    let accepted = seed_case(&seed, REACHES_TRUE);
    graph_env()
        .elaborate_file(accepted)
        .expect("unmodified seed checks");
    let (claim, body) = parse_decls(accepted)
        .expect("accepted seed parses")
        .into_iter()
        .find_map(|decl| match decl {
            SourceDecl::TheoremDecl {
                name, span, body, ..
            } if name == OPEN => Some((span, body.span().clone())),
            _ => None,
        })
        .expect("open theorem declaration and body spans");
    let head = &accepted[claim.start..body.start];
    let suffix = &accepted[body.end..claim.end];
    for proof in ["Proved", "Refl"] {
        let mut fresh = graph_env();
        fresh
            .elaborate_file(&accepted[..claim.start])
            .expect("fresh accepted prefix without open theorem");
        let source = format!("{head}{proof}{suffix}");
        if proof == "Proved" {
            expect_kernel_mismatch(&mut fresh, &source, "target_or_open by Proved");
            continue;
        }
        match fresh.elaborate_file(&source) {
            Err(ElabError::TypeMismatch { reason, span })
                if reason.contains("not convertible")
                    && span.start <= head.len()
                    && head.len() + proof.len() <= span.end
                    && span.end <= source.len() =>
            {
                eprintln!("{OPEN} by {proof}: {reason} at {span:?}");
            }
            other => panic!("{OPEN} must refuse {proof} at its own proof token: {other:?}"),
        }
    }
}
