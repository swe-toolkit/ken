//! Spec 62 §29: checked Dependency exports and the AC-0 clients. The
//! Foundation test embeds the ruled input; it does not run the CV seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.Graphs.Dependency";
const CLASSIFIER: &str = "order_found";
const OPEN_CLIENTS: [(&str, &str, &str); 2] = [
    ("order_answers_order", "dependency_finds_order", "order"),
    ("cycle_answers_cycle", "dependency_finds_cycle", "cycle"),
];

const PREFIX: &str = r#"
import Data.Finite.Finite (Finite, bool_finite)
import Core.Classes.LawfulClasses (DecEq, DecEq_instance_Bool)
import Algorithm.Graphs.Dependency
  (Graph, MkGraph, TopoOrder, Cycle, dependency_order_or_cycle, order_found,
   dependency_finds_order, dependency_finds_cycle)

theorem order_answers_order
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : Equal Bool (order_found q d g (dependency_order_or_cycle q fq d g)) True =
  dependency_finds_order q fq d g order

theorem cycle_answers_cycle
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (cycle : Cycle q g)
    : Equal Bool (order_found q d g (dependency_order_or_cycle q fq d g)) False =
  dependency_finds_cycle q fq d g cycle

const forward : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦
            match v {
              True ↦ False;
              False ↦ True
            };
          False ↦ False
        })

const swap : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦
            match v {
              True ↦ False;
              False ↦ True
            };
          False ↦
            match v {
              True ↦ True;
              False ↦ False
            }
        })

theorem forward_answers_order
    : Equal Bool
        (order_found Bool DecEq_instance_Bool forward (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool forward))
        True =
  Proved

theorem swap_answers_cycle
    : Equal Bool
        (order_found Bool DecEq_instance_Bool swap (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool swap))
        False =
  Proved
"#;

const TWIN: &str = r#"
theorem forward_reports_cycle
    : Equal Bool
        (order_found Bool DecEq_instance_Bool forward (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool forward))
        False =
  Proved
"#;

const SWAP_TWIN: &str = r#"
theorem swap_reports_order
    : Equal Bool
        (order_found Bool DecEq_instance_Bool swap (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool swap))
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

/// Durable invariant. MEASURED: the three declarations are distinct and
/// checked, and loading the package preserves the provider trust identities.
/// CLAIMED: the exactness laws add no assumptions and use mutual exclusion,
/// not the private search procedure directly. THE GAP: inherited provider
/// assumptions still apply and the decision itself still uses the search.
#[test]
fn exactness_exports_are_owned_checked_and_trust_neutral() {
    let mut env = ElabEnv::new().expect("compiler base");
    // Same providers and order as cat_graphs_reachability_constant_targets.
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
    let classifier = id(CLASSIFIER);
    body(&env, classifier);
    let mut exports = BTreeSet::from([classifier]);
    let exclusion = id("cycle_refutes_order");
    let decision = id("dependency_order_or_cycle");
    let private_search = id("graph_cycle_decision");
    for (_, law, _) in OPEN_CLIENTS {
        let law_id = id(law);
        assert!(
            exports.insert(law_id),
            "distinct declared identity for {law}"
        );
        let proof = body(&env, law_id);
        assert!(
            cites(proof, exclusion),
            "{law} must cite the owned cycle_refutes_order"
        );
        assert!(
            cites(proof, decision),
            "{law} must inspect the owned decision"
        );
        assert!(
            !cites(proof, private_search),
            "{law} must not cite the private search directly"
        );
    }
}

fn accepted_prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, PACKAGE);
    let before = trusted(&env);
    let clients = env.elaborate_file(PREFIX).expect("AC-0 prefix checks");
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    (env, owned, clients)
}

fn assert_open_application(mut proof: &Term, law: GlobalId, client: &str, witness: &str) {
    let params = ["q", "fq", "d", "g", witness];
    for param in params {
        let Term::Lam(_, inner) = proof else {
            panic!("{client} must abstract {param}");
        };
        proof = inner;
    }
    for (index, param) in params.into_iter().rev().enumerate() {
        let Term::App(fun, arg) = proof else {
            panic!("{client} must pass {param} to its exact owned law");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "{client} must pass open {param} in order"
        );
        proof = fun;
    }
    assert!(
        matches!(proof, Term::Const { id, .. } if *id == law),
        "{client} must apply its exact owned law"
    );
}

// Independently check the entire two-vertex edge table so an unrelated cycle
// or a different acyclic fixture cannot stand in for the ruled examples.
fn check_edge_tables(env: &mut ElabEnv) {
    let mut source = format!("import {PACKAGE} (edge)\n");
    for (graph, reverse_edge) in [("forward", "False"), ("swap", "True")] {
        for (i, (u, v, expected)) in [
            ("True", "True", "False"),
            ("True", "False", "True"),
            ("False", "True", reverse_edge),
            ("False", "False", "False"),
        ]
        .into_iter()
        .enumerate()
        {
            source.push_str(&format!(
                "theorem {graph}_edge_{i} : Equal Bool (edge Bool {graph} {u} {v}) {expected} = Proved\n"
            ));
        }
    }
    env.elaborate_file(&source)
        .expect("forward and swap must have the ruled edge tables");
}

/// Durable invariant. MEASURED: both generic clients apply their checked
/// law to the actual open arguments; the closed controls compute opposite
/// answers on the prescribed graphs. CLAIMED: the laws are usable by open
/// clients and the classifier distinguishes these decisions. THE GAP: the
/// closed examples do not prove exactness for arbitrary graphs.
#[test]
fn clients_apply_both_laws_and_compute_opposite_closed_answers() {
    let (mut env, owned, clients) = accepted_prefix();
    for (client, law, witness) in OPEN_CLIENTS {
        let id = owned_id(&env, &clients, client);
        let law_id = owned_id(&env, &owned, &format!("{PACKAGE}.{law}"));
        assert_open_application(body(&env, id), law_id, client, witness);
    }
    for control in ["forward_answers_order", "swap_answers_cycle"] {
        let id = owned_id(&env, &clients, control);
        let proved = env.globals["Proved"];
        assert!(
            matches!(body(&env, id), Term::Const { id, .. } if *id == proved),
            "{control} must compute independently of the open laws"
        );
    }
    check_edge_tables(&mut env);
    eprintln!(
        "AC-0 prefix: {} declarations; forward reports order and swap reports cycle",
        clients.len()
    );
}

fn check_refusal(source: &str, subject: &str, terminal: &str) {
    let ast = parse_decls(source).expect("isolated refusal parses");
    let [SourceDecl::TheoremDecl {
        name, span, body, ..
    }] = ast.as_slice()
    else {
        panic!("expected one theorem for {subject}");
    };
    assert_eq!(name, subject);
    let token = body.span();
    assert_eq!(&source[token.start..token.end], terminal);
    let (mut env, _, _) = accepted_prefix();
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span: at, reason }) if terminal == "Refl" && &at == token => {
            eprintln!("{subject}: elaboration TypeMismatch at {at:?}: {reason}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if terminal == "Proved"
            && span.start <= at.start
            && at.start <= token.start
            && token.end <= at.end
            && at.end <= span.end =>
        {
            eprintln!("{subject}: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("{subject} must refuse within its own theorem at {terminal}: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the opposite closed answers refuse at their
/// own proofs after the same-form controls check. CLAIMED: this is a false
/// claim on each graph, not a missing proof feature. THE GAP: the two inputs
/// are behavioral witnesses, not an exhaustive graph population.
#[test]
fn wrong_closed_answers_refuse_on_fresh_prefixes() {
    check_refusal(TWIN, "forward_reports_cycle", "Proved");
    check_refusal(SWAP_TWIN, "swap_reports_order", "Proved");
}

/// Durable invariant. MEASURED: `Refl` and `Proved` refuse on the open order
/// goal, while its named law application checks. CLAIMED: the open client
/// cannot rely on these computation-only terminals. THE GAP: this does not
/// prescribe a unique proof.
#[test]
fn open_order_goal_refuses_refl_and_proved() {
    let ast = parse_decls(PREFIX).expect("accepted prefix parses");
    let client = OPEN_CLIENTS[0].0;
    let mut signature = ast.iter().filter_map(|decl| match decl {
        SourceDecl::TheoremDecl {
            name, span, body, ..
        } if name == client => Some(&PREFIX[span.start..body.span().start]),
        _ => None,
    });
    let head = signature.next().expect("open order client exists");
    assert!(signature.next().is_none(), "open order client is unique");
    for (subject, terminal) in [("open_refl", "Refl"), ("open_proved", "Proved")] {
        let source = format!("{}{terminal}\n", head.replacen(client, subject, 1));
        check_refusal(&source, subject, terminal);
    }
}
