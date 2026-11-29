//! Graphs §25: edgeless union preserves reachability. The open clients pin
//! the two operand orders; the one-edge fixture distinguishes the false twin.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const GRAPH: &str = "Algorithm.Graphs.Dependency";
const LAW: &str = "Algorithm.Graphs.Dependency.graph_union_reachable_edgeless";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn load_graph(env: &mut ElabEnv) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[root()], GRAPH)
        .expect("Dependency root-loads")
}

fn contains_const(body: &Term, id: GlobalId) -> bool {
    matches!(body, Term::Const { id: found, .. } if *found == id)
        || body
            .children()
            .into_iter()
            .any(|child| contains_const(child, id))
}

// Two vertices suffice: from V0, the edge reaches V1 but an empty walk does not.
const PREFIX: &str = r#"import Data.Finite.Finite (Finite, MkFinite)

import Data.Collections.Derived (list_elem_head, list_elem_later)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, edge, graph_union, graph_reachable, graph_edgeless,
   graph_union_reachable_edgeless)

data Vertex2 : Type where {
  V0 : Vertex2;
  V1 : Vertex2
}

const vertex2_finite : Finite Vertex2 =
  MkFinite
    Vertex2
    (Cons Vertex2 V0 (Cons Vertex2 V1 (Nil Vertex2)))
    (λv.
      match v {
        V0 ↦ list_elem_head Vertex2 V0 (Cons Vertex2 V1 (Nil Vertex2));
        V1 ↦
          list_elem_later
            Vertex2
            V1
            V0
            (Cons Vertex2 V1 (Nil Vertex2))
            (list_elem_head Vertex2 V1 (Nil Vertex2))
      })

const one_edge : Graph Vertex2 =
  MkGraph Vertex2
    (λu. λv.
      match u {
        V0 ↦ match v { V0 ↦ False; V1 ↦ True };
        V1 ↦ match v { V0 ↦ False; V1 ↦ False }
      })

fn is_v1 (v : Vertex2) : Bool =
  match v { V0 ↦ False; V1 ↦ True }
"#;

const OPEN_RIGHT_HEAD: &str = r#"theorem open_right
      (g : Graph Vertex2) (s : Vertex2) (target : Vertex2 → Bool)
    : Equal Bool
        (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 g (graph_edgeless Vertex2)) s target)
        (graph_reachable Vertex2 vertex2_finite g s target) =
  "#;
const RIGHT_PROOF: &str = "graph_union_reachable_edgeless Vertex2 vertex2_finite g s target";
const LEFT_BY_CONVERSION: &str = r#"theorem left_by_conversion
      (g : Graph Vertex2) (s : Vertex2) (target : Vertex2 → Bool)
    : Equal Bool
        (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 (graph_edgeless Vertex2) g) s target)
        (graph_reachable Vertex2 vertex2_finite g s target) =
  Refl"#;
const UNION_REACHES: &str = r#"theorem union_reaches
  : Equal Bool
      (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 (graph_edgeless Vertex2) one_edge) V0 is_v1)
      True = Proved"#;
const EDGELESS_MISSES: &str = r#"theorem edgeless_misses
  : Equal Bool (graph_reachable Vertex2 vertex2_finite (graph_edgeless Vertex2) V0 is_v1) False = Proved"#;
const TWIN: &str = r#"theorem twin_law
  : Equal Bool
      (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 (graph_edgeless Vertex2) one_edge) V0 is_v1)
      (graph_reachable Vertex2 vertex2_finite (graph_edgeless Vertex2) V0 is_v1) =
  graph_union_reachable_edgeless Vertex2 vertex2_finite (graph_edgeless Vertex2) V0 is_v1"#;

fn check_prefix(env: &mut ElabEnv) {
    env.elaborate_file(PREFIX).expect("Vertex2 prefix checks");
}

fn fresh_prefix() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    load_graph(&mut env);
    check_prefix(&mut env);
    env
}

fn assert_kernel_refuses(env: &mut ElabEnv, source: &str, row: &str) {
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start < span.end && span.end <= source.len() => {
            eprintln!("{row}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{row} must kernel-refuse within its declaration: {other:?}"),
    }
}

/// MEASURED: exact trusted sets agree, the selective import resolves to an
/// owned Transparent law, and the open client cites it by checked identity.
/// CLAIMED: Dependency provides the right unit without adding assumptions.
/// THE GAP: the provider baseline still includes inherited assumptions.
#[test]
fn open_right_uses_owned_transparent_law_without_added_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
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
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider}: {error:?}"));
    }
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    let owned = load_graph(&mut env);
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty(), "the provider baseline is non-vacuous");
    eprintln!(
        "Dependency trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(
        after, before,
        "Dependency adds no trusted GlobalId identity"
    );

    check_prefix(&mut env);
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "Dependency owns {LAW}");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));
    env.elaborate_file(&format!("{OPEN_RIGHT_HEAD}{RIGHT_PROOF}"))
        .expect("open right unit checks by the public law");
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(env.globals["open_right"]) else {
        panic!("open right client is not Transparent");
    };
    assert!(contains_const(body, law), "open_right cites the public law");
}

/// MEASURED: Refl accepts the open left unit, but Refl and Proved separately
/// refuse the open right unit. CLAIMED: only the left orientation converts.
/// THE GAP: failure of the two closing terms does not rule out other proofs.
#[test]
fn left_converts_but_right_needs_a_proof() {
    fresh_prefix()
        .elaborate_file(LEFT_BY_CONVERSION)
        .expect("open left unit checks by conversion");

    let refl = format!("{OPEN_RIGHT_HEAD}Refl");
    match fresh_prefix().elaborate_file(&refl) {
        Err(ElabError::TypeMismatch { reason, span })
            if reason.contains("not convertible")
                && span.start == OPEN_RIGHT_HEAD.len()
                && span.end == refl.len() =>
        {
            eprintln!("open_right by Refl: TypeMismatch at {span:?}");
        }
        other => panic!("open_right must refuse at its nonconvertible Refl: {other:?}"),
    }
    assert_kernel_refuses(
        &mut fresh_prefix(),
        &format!("{OPEN_RIGHT_HEAD}Proved"),
        "open_right by Proved",
    );
}

/// MEASURED: two independent values check before the same-form twin fails
/// within its declaration. CLAIMED: replacing the right edgeless operand by
/// an edge can change reachability. THE GAP: the span does not diagnose which
/// subterm failed, and the counterexample is about this two-vertex graph.
#[test]
fn one_edge_twin_refuses_after_opposite_values_check() {
    let mut env = fresh_prefix();
    env.elaborate_file(UNION_REACHES)
        .expect("the union reaches V1");
    env.elaborate_file(EDGELESS_MISSES)
        .expect("the edgeless graph misses V1");
    assert_kernel_refuses(&mut env, TWIN, "twin_law");
}
