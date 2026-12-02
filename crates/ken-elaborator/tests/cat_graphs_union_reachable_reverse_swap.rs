//! Swapping endpoints preserves reachability in a graph joined with its reverse.
//! A directed chain distinguishes that union from the original graph.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const GRAPH: &str = "Algorithm.Graphs.Dependency";
const LAW: &str = "Algorithm.Graphs.Dependency.graph_union_reachable_reverse_swap";

fn with_providers() -> (ElabEnv, PathBuf) {
    let mut env = ElabEnv::new().expect("compiler base");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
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
        env.elaborate_module_from_roots(std::slice::from_ref(&root), provider)
            .unwrap_or_else(|error| panic!("provider {provider}: {error:?}"));
    }
    (env, root)
}

fn load_graph(env: &mut ElabEnv, root: PathBuf) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[root], GRAPH)
        .expect("checked Dependency roots-loads")
}

fn checked_body(env: &ElabEnv, owned: &[GlobalId], name: &str) -> Term {
    let id = env.globals[name];
    assert!(owned.contains(&id), "the current client must own {name}");
    env.env
        .transparent_body(id)
        .unwrap_or_else(|| panic!("{name} must have a checked body"))
        .1
}

fn assert_open_swap(body: &Term, owner: GlobalId) {
    let params = ["q", "fq", "d", "g", "s", "t"];
    let mut application = body;
    for param in params {
        let Term::Lam(_, body) = application else {
            panic!("undirected_swap_open must abstract {param}");
        };
        application = body;
    }
    for (index, param) in params.into_iter().rev().enumerate() {
        let Term::App(fun, arg) = application else {
            panic!("undirected_swap_open must apply the law to {param}");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "undirected_swap_open must pass the open variable {param} to the owned law"
        );
        application = fun;
    }
    assert!(
        matches!(application, Term::Const { id, .. } if *id == owner),
        "undirected_swap_open must apply the exact checked Dependency law"
    );
}

const OPEN: &str = r#"import Core.Classes.LawfulClasses (DecEq)
import Data.Finite.Finite (Finite)
import Algorithm.Graphs.Dependency
  (Graph, graph_reverse, graph_union, graph_reachable, graph_union_reachable_reverse_swap)

theorem undirected_swap_open
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) s (d.eq t))
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) t (d.eq s)) =
  graph_union_reachable_reverse_swap q fq d g s t
"#;

// The whole checked D0 prefix, with independent endpoint decisions.
const ACCEPTED: &str = r#"import Core.Classes.LawfulClasses (DecEq)

import Data.Finite.Finite (Finite, MkFinite)

import Data.Collections.Derived (list_elem_head, list_elem_later)

import Algorithm.Graphs.Dependency
  (Graph,
    MkGraph,
    graph_reverse,
    graph_union,
    graph_reachable,
    graph_union_reachable_reverse_swap)

data Vertex3 : Type where {
  V0 : Vertex3;
  V1 : Vertex3;
  V2 : Vertex3
}

fn vertex3_eq (x : Vertex3) (y : Vertex3) : Bool =
  match x {
    V0 ↦
      match y {
        V0 ↦ True;
        V1 ↦ False;
        V2 ↦ False
      };
    V1 ↦
      match y {
        V0 ↦ False;
        V1 ↦ True;
        V2 ↦ False
      };
    V2 ↦
      match y {
        V0 ↦ False;
        V1 ↦ False;
        V2 ↦ True
      }
  }

theorem vertex3_eq_sound
      (x : Vertex3) (y : Vertex3)
    : Equal Bool (vertex3_eq x y) True → Equal Vertex3 x y =
  match x {
    V0 ↦
      match y {
        V0 ↦ λsame. Proved;
        V1 ↦ λsame. absurd same;
        V2 ↦ λsame. absurd same
      };
    V1 ↦
      match y {
        V0 ↦ λsame. absurd same;
        V1 ↦ λsame. Proved;
        V2 ↦ λsame. absurd same
      };
    V2 ↦
      match y {
        V0 ↦ λsame. absurd same;
        V1 ↦ λsame. absurd same;
        V2 ↦ λsame. Proved
      }
  }

theorem vertex3_eq_complete
      (x : Vertex3) (y : Vertex3)
    : Equal Vertex3 x y → Equal Bool (vertex3_eq x y) True =
  match x {
    V0 ↦
      match y {
        V0 ↦ λsame. Proved;
        V1 ↦ λsame. absurd same;
        V2 ↦ λsame. absurd same
      };
    V1 ↦
      match y {
        V0 ↦ λsame. absurd same;
        V1 ↦ λsame. Proved;
        V2 ↦ λsame. absurd same
      };
    V2 ↦
      match y {
        V0 ↦ λsame. absurd same;
        V1 ↦ λsame. absurd same;
        V2 ↦ λsame. Proved
      }
  }

instance DecEq Vertex3 {
  eq = vertex3_eq;
  sound = vertex3_eq_sound;
  complete = vertex3_eq_complete
}

const vertex3_finite : Finite Vertex3 =
  MkFinite
    Vertex3
    (Cons Vertex3 V0 (Cons Vertex3 V1 (Cons Vertex3 V2 (Nil Vertex3))))
    (λv.
      match v {
        V0 ↦ list_elem_head Vertex3 V0 (Cons Vertex3 V1 (Cons Vertex3 V2 (Nil Vertex3)));
        V1 ↦
          list_elem_later
            Vertex3
            V1
            V0
            (Cons Vertex3 V1 (Cons Vertex3 V2 (Nil Vertex3)))
            (list_elem_head Vertex3 V1 (Cons Vertex3 V2 (Nil Vertex3)));
        V2 ↦
          list_elem_later
            Vertex3
            V2
            V0
            (Cons Vertex3 V1 (Cons Vertex3 V2 (Nil Vertex3)))
            (list_elem_later
              Vertex3
              V2
              V1
              (Cons Vertex3 V2 (Nil Vertex3))
              (list_elem_head Vertex3 V2 (Nil Vertex3)))
      })

const chain : Graph Vertex3 =
  MkGraph
    Vertex3
    (λu.
      λv.
        match u {
          V0 ↦
            match v {
              V0 ↦ False;
              V1 ↦ True;
              V2 ↦ False
            };
          V1 ↦
            match v {
              V0 ↦ False;
              V1 ↦ False;
              V2 ↦ True
            };
          V2 ↦
            match v {
              V0 ↦ False;
              V1 ↦ False;
              V2 ↦ False
            }
        })

theorem undirected_swap_open
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) s (d.eq t))
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) t (d.eq s)) =
  graph_union_reachable_reverse_swap q fq d g s t

theorem chain_v0_reaches_v2
    : Equal Bool (graph_reachable Vertex3 vertex3_finite chain V0 (vertex3_eq V2)) True =
  Proved

theorem chain_v2_misses_v0
    : Equal Bool (graph_reachable Vertex3 vertex3_finite chain V2 (vertex3_eq V0)) False =
  Proved

theorem undirected_v0_reaches_v2
    : Equal Bool
        (graph_reachable
          Vertex3
          vertex3_finite
          (graph_union Vertex3 chain (graph_reverse Vertex3 chain))
          V0
          (vertex3_eq V2))
        True =
  Proved

theorem undirected_v2_reaches_v0
    : Equal Bool
        (graph_reachable
          Vertex3
          vertex3_finite
          (graph_union Vertex3 chain (graph_reverse Vertex3 chain))
          V2
          (vertex3_eq V0))
        True =
  Proved

theorem undirected_swap_v0_v2
    : Equal Bool
        (graph_reachable
          Vertex3
          vertex3_finite
          (graph_union Vertex3 chain (graph_reverse Vertex3 chain))
          V0
          (vertex3_eq V2))
        (graph_reachable
          Vertex3
          vertex3_finite
          (graph_union Vertex3 chain (graph_reverse Vertex3 chain))
          V2
          (vertex3_eq V0)) =
  graph_union_reachable_reverse_swap Vertex3 vertex3_finite DecEq_instance_Vertex3 chain V0 V2

theorem undirected_swap_v0_v2_proved
    : Equal Bool
        (graph_reachable
          Vertex3
          vertex3_finite
          (graph_union Vertex3 chain (graph_reverse Vertex3 chain))
          V0
          (vertex3_eq V2))
        (graph_reachable
          Vertex3
          vertex3_finite
          (graph_union Vertex3 chain (graph_reverse Vertex3 chain))
          V2
          (vertex3_eq V0)) =
  Proved

"#;

const DIRECTED_TWIN: &str = r#"theorem directed_swap_claim
    : Equal Bool
        (graph_reachable Vertex3 vertex3_finite chain V0 (vertex3_eq V2))
        (graph_reachable Vertex3 vertex3_finite chain V2 (vertex3_eq V0)) =
  Proved
"#;

/// SOURCE: spec 62 §28 and Architect AC-0. PROMISE CLASS: durable invariant.
/// MEASURED: after the ten providers, Dependency preserves the exact nonempty
/// trusted identity set. It owns the Transparent law, and a selective-import
/// client passes all six open variables to that Const in order. CLAIMED: the
/// symmetric union law is reusable without new package-local trust. THE GAP:
/// inherited provider assumptions remain; this is not a check of every export.
#[test]
fn union_reverse_swap_is_generic_owned_checked_and_adds_no_trust() {
    let (mut env, root) = with_providers();
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(
        !before.is_empty(),
        "provider trust baseline must not be empty"
    );
    let owned = load_graph(&mut env, root);
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert_eq!(
        after, before,
        "Dependency must not change trusted identities"
    );
    let id = env.globals[LAW];
    assert!(owned.contains(&id), "Dependency must own the public law");
    assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
    eprintln!(
        "Dependency trust identities: {} -> {} (equal sets); {} owned declarations",
        before.len(),
        after.len(),
        owned.len()
    );

    let client = env
        .elaborate_file(OPEN)
        .expect("generic exact law checks under selective imports");
    assert_open_swap(&checked_body(&env, &client, "undirected_swap_open"), id);
}

/// SOURCE: spec 62 §28 and Architect's Vertex3 client. PROMISE CLASS:
/// durable invariant with fixed closed controls. MEASURED: the accepted
/// prefix checks the open law and both endpoint pairs (True/False on the
/// chain, True/True on its union with the reverse); the named closed law
/// client uses the owner Const, and its same-form Proved control checks.
/// The sole directed twin, appended to a fresh checked prefix, is a
/// KernelRejected TypeMismatch localized to its theorem and Proved token.
/// CLAIMED: exchanging endpoints need not preserve directed reachability.
/// THE GAP: a fixed carrier does not replace the generic checked law, and
/// these D0 rows are not execution of the official seed runner.
#[test]
fn accepted_chain_union_and_directed_swap_refusal_are_distinguished() {
    let (mut positive, root) = with_providers();
    load_graph(&mut positive, root);
    let accepted = positive
        .elaborate_file(ACCEPTED)
        .expect("whole directed-chain client checks");
    let id = positive.globals[LAW];
    assert_open_swap(
        &checked_body(&positive, &accepted, "undirected_swap_open"),
        id,
    );
    for name in [
        "chain_v0_reaches_v2",
        "chain_v2_misses_v0",
        "undirected_v0_reaches_v2",
        "undirected_v2_reaches_v0",
        "undirected_swap_v0_v2_proved",
    ] {
        checked_body(&positive, &accepted, name);
    }
    let closed = checked_body(&positive, &accepted, "undirected_swap_v0_v2");
    let mut head = &closed;
    while let Term::App(fun, _) = head {
        head = fun;
    }
    assert!(
        matches!(head, Term::Const { id: actual, .. } if *actual == id),
        "undirected_swap_v0_v2 must apply the exact checked Dependency law"
    );

    let parsed = parse_decls(DIRECTED_TWIN).expect("standalone twin parses");
    let [SourceDecl::TheoremDecl {
        name, span: claim, ..
    }] = parsed.as_slice()
    else {
        panic!("the appended twin must be exactly one theorem");
    };
    assert_eq!(name, "directed_swap_claim");
    let (mut fresh, root) = with_providers();
    load_graph(&mut fresh, root);
    fresh
        .elaborate_file(ACCEPTED)
        .expect("fresh complete accepted prefix checks before the twin");
    let span = match fresh
        .elaborate_file(DIRECTED_TWIN)
        .expect_err("swap on the directed graph must refuse")
    {
        ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        } => span,
        other => panic!("the twin must refuse as KernelRejected(TypeMismatch): {other:?}"),
    };
    assert!(
        claim.start <= span.start && span.start < span.end && span.end <= claim.end,
        "refusal must stay inside the sole appended theorem: {span:?} vs {claim:?}"
    );
    let terminal = DIRECTED_TWIN.rfind("Proved").expect("twin terminal exists");
    assert!(
        span.start <= terminal && terminal + "Proved".len() <= span.end,
        "refusal must enclose the twin's own Proved token"
    );
    assert!(DIRECTED_TWIN.get(span.start..span.end).is_some());
    eprintln!("directed_swap_claim: KernelRejected(TypeMismatch) at {span:?}");
}
