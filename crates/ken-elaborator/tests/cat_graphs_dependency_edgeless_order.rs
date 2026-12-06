//! Spec 62 §30: the order-or-cycle decision finds an order for the edgeless
//! graph. The Foundation test embeds the ruled AC-0 input; it does not run
//! the CV seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.Graphs.Dependency";
const LAW: &str = "dependency_finds_order_edgeless";
const CLIENT: &str = "edgeless_answers_order";

const PREFIX: &str = r#"
import Data.Finite.Finite (Finite, bool_finite)
import Core.Classes.LawfulClasses (DecEq, DecEq_instance_Bool)
import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_edgeless, dependency_order_or_cycle, order_found,
   dependency_finds_order_edgeless)

theorem edgeless_answers_order
      (q : Type) (fq : Finite q) (d : DecEq q)
    : Equal Bool
        (order_found q d (graph_edgeless q) (dependency_order_or_cycle q fq d (graph_edgeless q)))
        True =
  dependency_finds_order_edgeless q fq d

const loop : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦
            match v {
              True ↦ True;
              False ↦ False
            };
          False ↦ False
        })

theorem edgeless_bool_answers_order
    : Equal Bool
        (order_found Bool DecEq_instance_Bool (graph_edgeless Bool) (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool (graph_edgeless Bool)))
        True =
  Proved

theorem loop_answers_cycle
    : Equal Bool
        (order_found Bool DecEq_instance_Bool loop (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool loop))
        False =
  Proved
"#;

const TWIN: &str = r#"
theorem loop_reports_order
    : Equal Bool
        (order_found Bool DecEq_instance_Bool loop (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool loop))
        True =
  Proved
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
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

/// SOURCE: graphs §30; Architect AC-0 sections 1-3.
/// PROMISE CLASS: durable invariant.
/// MEASURED: loading the package preserves the provider trust identities;
/// the law is owned, Transparent, and inspects the owned decision; the
/// private edgeless helper refuses selective import.
/// CLAIMED: the law adds no assumption and needs no supplied order.
/// THE GAP: inherited provider assumptions still apply.
#[test]
fn edgeless_order_law_is_owned_checked_and_trust_neutral() {
    let mut env = ElabEnv::new().expect("compiler base");
    // Same providers and order as cat_graphs_dependency_order_exact.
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
        load(&mut env, provider);
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust must be populated");
    let owned = load(&mut env, PACKAGE);
    let after = trusted(&env);
    assert_eq!(after, before, "Dependency adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "Dependency owns no trusted identity"
    );
    eprintln!(
        "Dependency trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );

    let id = |name| owned_id(&env, &owned, &format!("{PACKAGE}.{name}"));
    let law = id(LAW);
    let proof = body(&env, law);
    assert!(
        cites(proof, id("dependency_order_or_cycle")),
        "{LAW} must inspect the owned decision"
    );
    for other in ["dependency_finds_order", "dependency_finds_cycle"] {
        assert_ne!(law, id(other), "{LAW} is its own declaration");
    }

    match env.elaborate_file(&format!("import {PACKAGE} (edgeless_walk_start)")) {
        Err(ElabError::UnboundName { name, .. })
            if name == format!("{PACKAGE}.edgeless_walk_start") => {}
        other => panic!("private edgeless helper must refuse selective import: {other:?}"),
    }
    env.elaborate_file(&format!("import {PACKAGE} ({LAW})"))
        .expect("the law imports selectively");
}

fn accepted_prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, PACKAGE);
    let before = trusted(&env);
    let clients = env.elaborate_file(PREFIX).expect("AC-0 prefix checks");
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    (env, owned, clients)
}

fn assert_open_application(mut proof: &Term, law: GlobalId) {
    let params = ["q", "fq", "d"];
    for param in params {
        let Term::Lam(_, inner) = proof else {
            panic!("{CLIENT} must abstract {param}");
        };
        proof = inner;
    }
    for (index, param) in params.into_iter().rev().enumerate() {
        let Term::App(fun, arg) = proof else {
            panic!("{CLIENT} must pass {param} to the owned law");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "{CLIENT} must pass open {param} in order"
        );
        proof = fun;
    }
    assert!(
        matches!(proof, Term::Const { id, .. } if *id == law),
        "{CLIENT} must apply the owned law"
    );
}

// Check both two-vertex edge tables so a different fixture cannot stand in
// for the ruled edgeless graph and the single self-loop.
fn check_edge_tables(env: &mut ElabEnv) {
    let mut source = format!("import {PACKAGE} (edge)\n");
    for (graph, loop_edge) in [("(graph_edgeless Bool)", "False"), ("loop", "True")] {
        for (i, (u, v, expected)) in [
            ("True", "True", loop_edge),
            ("True", "False", "False"),
            ("False", "True", "False"),
            ("False", "False", "False"),
        ]
        .into_iter()
        .enumerate()
        {
            let label = if graph == "loop" { "loop" } else { "edgeless" };
            source.push_str(&format!(
                "theorem {label}_edge_{i} : Equal Bool (edge Bool {graph} {u} {v}) {expected} = Proved\n"
            ));
        }
    }
    env.elaborate_file(&source)
        .expect("the edgeless and loop graphs must have the ruled edge tables");
}

/// SOURCE: graphs §30; Architect AC-0 section 4.
/// PROMISE CLASS: durable invariant with exact values scoped to this fixture.
/// MEASURED: the open client applies the owned law to its open arguments;
/// the closed controls compute True on the edgeless graph and False on the
/// self-loop graph by the same proof form.
/// CLAIMED: the law is usable by an open client, and the classifier
/// distinguishes the two closed decisions.
/// THE GAP: the closed controls are witnesses on `Bool`, not a proof for
/// every carrier.
#[test]
fn open_client_applies_the_law_and_closed_controls_differ() {
    let (mut env, owned, clients) = accepted_prefix();
    let law = owned_id(&env, &owned, &format!("{PACKAGE}.{LAW}"));
    let client = owned_id(&env, &clients, CLIENT);
    assert_open_application(body(&env, client), law);
    let proved = env.globals["Proved"];
    for control in ["edgeless_bool_answers_order", "loop_answers_cycle"] {
        let id = owned_id(&env, &clients, control);
        assert!(
            matches!(body(&env, id), Term::Const { id, .. } if *id == proved),
            "{control} must compute independently of the law"
        );
    }
    check_edge_tables(&mut env);
    eprintln!(
        "AC-0 prefix: {} declarations; edgeless reports order and loop reports cycle",
        clients.len()
    );
}

/// SOURCE: graphs §30; Architect AC-0 section 4 refused twin.
/// PROMISE CLASS: durable invariant.
/// MEASURED: on a fresh accepted prefix, claiming an order for the
/// self-loop graph refuses with KernelRejected(TypeMismatch) inside its own
/// declaration, while the same proof form accepts False on that graph and
/// True on the edgeless graph.
/// CLAIMED: the refusal comes from the decision's value, not the proof form.
/// THE GAP: one self-loop graph is a witness, not a graph population.
#[test]
fn self_loop_order_claim_refuses_on_a_fresh_prefix() {
    let ast = parse_decls(TWIN).expect("isolated refusal parses");
    let [SourceDecl::TheoremDecl {
        name, span, body, ..
    }] = ast.as_slice()
    else {
        panic!("expected one theorem for the twin");
    };
    assert_eq!(name, "loop_reports_order");
    let token = body.span();
    assert_eq!(&TWIN[token.start..token.end], "Proved");
    let (mut env, _, _) = accepted_prefix();
    match env.elaborate_file(TWIN) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if span.start <= at.start && at.end <= span.end => {
            eprintln!("loop_reports_order: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("loop_reports_order must refuse within its own theorem: {other:?}"),
    }
}
