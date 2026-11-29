# Union reachability with an edgeless operand

Format: `../../README.md`.
Spec: `spec/50-stdlib/62-graphs.md` §25.
Architect AC-0: `evt_31sa5tp4e3wc2`.

The right-unit orientation needs the exported law. The left-unit
orientation is convertible and has a positive `Refl` control. The closed
witnesses below distinguish a false one-edge twin from a bare refusal.

## Shared prefix

Use this prefix for each trial. The accepted block below follows it.

```ken
import Data.Finite.Finite (Finite, MkFinite)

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
```

## Accepted block

This block follows the shared prefix. It applies the right-unit law with
`g`, `s`, and `target` open, then gives the two independent closed
witnesses and the positive left-unit conversion control.

```ken
theorem open_right
      (g : Graph Vertex2) (s : Vertex2) (target : Vertex2 → Bool)
    : Equal Bool
        (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 g (graph_edgeless Vertex2)) s target)
        (graph_reachable Vertex2 vertex2_finite g s target) =
  graph_union_reachable_edgeless Vertex2 vertex2_finite g s target

theorem union_reaches
  : Equal Bool
      (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 (graph_edgeless Vertex2) one_edge) V0 is_v1)
      True = Proved

theorem edgeless_misses
  : Equal Bool (graph_reachable Vertex2 vertex2_finite (graph_edgeless Vertex2) V0 is_v1) False = Proved

theorem left_by_conversion
      (g : Graph Vertex2) (s : Vertex2) (target : Vertex2 → Bool)
    : Equal Bool
        (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 (graph_edgeless Vertex2) g) s target)
        (graph_reachable Vertex2 vertex2_finite g s target) =
  Refl
```

### `stdlib/graphs/union-reachable-edgeless-open-right`

- spec: §25.
- promise class: durable invariant.
- given: the shared prefix and accepted block; `g`, `s`, and `target`
  remain open in `open_right`.
- expect: `open_right` accepts by applying the public right-unit law.
- why: with the right operand edgeless and `g` open, conversion alone
  does not close the equality.

### `stdlib/graphs/union-reachable-edgeless-union-reaches`

- spec: §25 and §1.
- promise class: durable invariant.
- given: `one_edge` from `V0` to `V1`, with target `is_v1`.
- expect: `union_reaches` accepts with result `True`.
- why: the union of the edgeless graph and `one_edge` reaches the target.

### `stdlib/graphs/union-reachable-edgeless-misses`

- spec: §25 and §1.
- promise class: durable invariant.
- given: the edgeless graph, start `V0`, and target `is_v1`.
- expect: `edgeless_misses` accepts with result `False`.
- why: no edge reaches `V1` from `V0` in the edgeless graph.

### `stdlib/graphs/union-reachable-edgeless-left-by-conversion`

- spec: §25.
- promise class: durable invariant.
- given: the left-unit orientation with `g`, `s`, and `target` open.
- expect: `left_by_conversion` accepts by `Refl`.
- why: `bool_or False (edge Vertex2 g s t)` reduces to
  `edge Vertex2 g s t`, so reachability sees the same graph.

## The open right-unit claim does not close alone

For each trial, start from a fresh copy of the shared prefix and accepted
block. Change only the body of `open_right`; keep its binders and type.

```ken
theorem open_right
      (g : Graph Vertex2) (s : Vertex2) (target : Vertex2 → Bool)
    : Equal Bool
        (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 g (graph_edgeless Vertex2)) s target)
        (graph_reachable Vertex2 vertex2_finite g s target) =
  Refl
```

### `stdlib/graphs/union-reachable-edgeless-open-right-refl-refusal`

- spec: §25.
- promise class: durable invariant.
- given: a fresh accepted prefix with only `open_right` changed to `Refl`.
- expect: `open_right` refuses because its two sides are not convertible.
- why: `bool_or (edge Vertex2 g s t) False` does not reduce for open
  `g`.

```ken
theorem open_right
      (g : Graph Vertex2) (s : Vertex2) (target : Vertex2 → Bool)
    : Equal Bool
        (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 g (graph_edgeless Vertex2)) s target)
        (graph_reachable Vertex2 vertex2_finite g s target) =
  Proved
```

### `stdlib/graphs/union-reachable-edgeless-open-right-proved-refusal`

- spec: §25.
- promise class: durable invariant.
- given: a fresh accepted prefix with only `open_right` changed to `Proved`.
- expect: `KernelRejected(TypeMismatch)` at the declaration.
- why: the open right-unit equality does not reduce to `Top`.

## The one-edge twin is false, not merely unproved

Append the twin to a fresh copy of the accepted block. The accepted
`union_reaches` and `edgeless_misses` witnesses occur before the twin and
establish its false conclusion independently of the refusal.

```ken
theorem twin_law
  : Equal Bool
      (graph_reachable Vertex2 vertex2_finite (graph_union Vertex2 (graph_edgeless Vertex2) one_edge) V0 is_v1)
      (graph_reachable Vertex2 vertex2_finite (graph_edgeless Vertex2) V0 is_v1) =
  graph_union_reachable_edgeless Vertex2 vertex2_finite (graph_edgeless Vertex2) V0 is_v1
```

### `stdlib/graphs/union-reachable-edgeless-one-edge-twin-refusal`

- spec: §25.
- promise class: durable invariant.
- given: a fresh accepted prefix, including `union_reaches` and
  `edgeless_misses`, followed by `twin_law`.
- expect: `KernelRejected(TypeMismatch)` within the twin declaration;
  no finer source span is pinned.
- control: `union_reaches` is `True`; `edgeless_misses` is `False`.
- why: the right-unit law applies to the edgeless second operand, not
  to `one_edge`; the closed values show the attempted equality is false.

## Evidence boundary

Architect AC-0 measured these forms in detached scratch on base
`3282aad61`, with no added `Axiom` and unchanged exact trusted
`GlobalId` identities (114 → 114). The pinned base predates the new
export; the scratch D0 overlay is not this Markdown seed. This seed is
authored and has not run through the official conformance runner. CV
ran no tests or builds. No assembled AC-T, CI, publication, landing,
or landed-trust result is claimed.
