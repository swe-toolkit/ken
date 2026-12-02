# Reachability is symmetric in a graph joined with its reverse

Format: `../../README.md`.
Spec: `spec/50-stdlib/62-graphs.md` §28; §§8 and 18; `51 §2.2`.

The accepted client applies §28's public law at open endpoints and
checks its closed values on the directed `Vertex3` chain and on the
union of that chain with its reverse. On the chain, V0 reaches V2 but
V2 does not reach V0. On the union, both directions are reachable.
A fresh copy of the accepted client isolates the false same-form claim
that swaps endpoints on the directed chain itself.

## Accepted client and closed controls

Accept this complete client before testing either refusal. Its open
row uses all six law arguments as variables; the closed controls use
`Vertex3` and the directed chain `V0 → V1 → V2`.

```ken
import Core.Classes.LawfulClasses (DecEq)

import Data.Finite.Finite (Finite, MkFinite)

import Data.Collections.Derived (list_elem_head, list_elem_later)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_reverse, graph_union, graph_reachable,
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
  graph_union_reachable_reverse_swap
    Vertex3 vertex3_finite DecEq_instance_Vertex3 chain V0 V2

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
```

### `stdlib/graphs/reachability-union-reverse-swap-open-and-closed`

- spec: §28; §§8 and 18; `51 §2.2`.
- promise class: durable invariant.
- given: the complete accepted client above.
- measured: Architect AC-0 checked the open law application, both
  closed law applications and independent closed values on the chain
  and its union with its reverse in D0.
- claimed: reachability in the union agrees after swapping endpoints.
- the gap: this finite client checks use of the public law and these
  closed values; it does not prove the generic law body.
- expect: the open law application and both closed law applications
  accept; chain V0-to-V2 is `True`, chain V2-to-V0 is `False`, and
  both union directions are `True`.
- controls: the open row leaves q, fq, d, g, s and t open; the closed
  union control is a positive control for the same endpoint swap.
- why: the chain's single forward path is reversible in its union with
  the reverse graph, but not in the chain itself.

## The open row does not close by Refl

Start from a fresh copy of the accepted client and change only the body
of `undirected_swap_open` to `Refl`:

```ken
theorem undirected_swap_open
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) s (d.eq t))
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) t (d.eq s)) =
  Refl
```

### `stdlib/graphs/reachability-union-reverse-swap-refl-refusal`

- spec: §28.
- promise class: durable invariant.
- given: a fresh accepted client with only the open row's body changed
  to `Refl`.
- measured: Architect AC-0 observed a `TypeMismatch` for this probe in
  D0.
- expect: `TypeMismatch` at the theorem declaration; do not pin a
  diagnostic message or token span.
- claimed: the open equality does not close by definitional
  computation alone.
- the gap: this refusal does not rule out other proofs of the law.
- why: the two open reachability expressions are not convertible, so
  this open goal does not close by `Refl`.

## Refuse the endpoint swap on the directed graph

Start from a fresh complete copy of the accepted client and append only
the theorem below. The accepted law application on `(V0, V2)` is its
positive control. The twin keeps the endpoints and reachability form,
but changes the graph from the union with its reverse to `chain`.

```ken
theorem directed_swap_claim
    : Equal Bool
        (graph_reachable Vertex3 vertex3_finite chain V0
          (vertex3_eq V2))
        (graph_reachable Vertex3 vertex3_finite chain V2
          (vertex3_eq V0)) =
  Proved
```

### `stdlib/graphs/reject-directed-reachability-endpoint-swap`

- spec: §28; §8.
- promise class: durable invariant.
- given: a fresh accepted client followed by only `directed_swap_claim`.
- measured: Architect AC-0 checked the union equality (`True`/`True`)
  and chain values (`True`/`False`) in D0.
- claimed: endpoint swapping alone does not preserve directed
  reachability.
- the gap: refusal alone could be caused by an invalid fixture; the
  accepted union law application and the independent chain controls
  separate the false claim from the accepted law.
- expect: `KernelRejected(TypeMismatch)` within the twin declaration.
  Do not pin a finer span or diagnostic wording.
- controls: `chain_v0_reaches_v2`, `chain_v2_misses_v0`, and
  `undirected_swap_v0_v2` provide the distinguishing values and the
  positive law application.
- why: the directed chain reaches V2 from V0 but not V0 from V2.

## Evidence boundary

Architect AC-0 (`evt_7kybj3rss3z30`) measured the law, open row,
Refl refusal, closed controls and directed-graph twin in a D0 on
`daf83e9734a426554d03f736ea3538490b73e019`. The Architect also
measured the relevant Graphs catalog, Spec and conformance paths
unchanged through `6674ea6de69b38478745e71e0b037666ac249d39`.
This CV seed is authored on the Spec Leader's common child base
`6674ea6de69b38478745e71e0b037666ac249d39`. D0 observations are not
execution of this authored seed.

This is an authored AC-2 seed. No Ken test, package test, official
conformance execution, CI, publication, landing or assembled-tip
approval is claimed.

Clean-room provenance: no reference implementations or material under
`local/refs/` were consulted. This seed is grounded in the settled
Architect AC-0, Ken's `/spec`, the existing graph fixture and first
principles.
