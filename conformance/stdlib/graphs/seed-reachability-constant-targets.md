# Reachability of the never and always targets

Format: `../../README.md`.
Spec: `spec/50-stdlib/62-graphs.md` §27.
Ruling: Architect AC-0 `evt_59zhb4myesavd`; Steward's amended AC-2
`evt_njc1vxq6x854` and `evt_nwm3z4x2j044`.

These are authored conformance expectations. Architect AC-0's named
scratch observations are attributed row by row below; they are not official
conformance-runner results. No tests or package builds on this seed were run;
no CI, publication, or landing is claimed.

## Accepted client

This is the accepted AC-0 block. The package functions and laws are
imported from `Algorithm.Graphs.Dependency`.

```ken
import Data.Finite.Finite (Finite, unit_finite)

import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_reachable, target_never, target_always,
   graph_reachable_target_never, graph_reachable_target_always)

const loop_graph : Graph Unit = MkGraph Unit (λu. λv. True)

theorem loop_misses_never
    : Equal Bool (graph_reachable Unit unit_finite loop_graph MkUnit (target_never Unit)) False =
  Proved

theorem loop_reaches_always
    : Equal Bool (graph_reachable Unit unit_finite loop_graph MkUnit (target_always Unit)) True =
  Proved

theorem never_open (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_never q)) False =
  graph_reachable_target_never q fq g s

theorem always_open (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_always q)) True =
  graph_reachable_target_always q fq g s
```

`loop_graph` is a closed one-vertex graph with a self-edge. Its controls
show `False` for the never target and `True` for the always target. They
are fixed closed controls, not probes of how either generic law may close
by computation. They do not pin `Proved` for an open law row instantiated
at a concrete finite witness or start. The open law rows use their public
laws.

### `stdlib/graphs/reachability-target-never-open`

- spec: §27; reachability of the never target is `False` for every finite
  carrier, graph, and start.
- promise class: durable invariant.
- given: `never_open` in the accepted client, with `q`, `fq`, `g`, and `s`
  open.
- expect: the client accepts by applying
  `graph_reachable_target_never q fq g s`.
- measured: Architect AC-0's generic accepted client cited the public law.
- claimed: the law is usable for an open finite carrier, graph, and start.
- gap: this client checks law application, not the theorem's proof body.
- why: all four law parameters remain open; the closed controls cannot
  discharge this generic client.

### `stdlib/graphs/reachability-target-always-open`

- spec: §27; reachability of the always target is `True` for every finite
  carrier, graph, and start.
- promise class: durable invariant.
- given: `always_open` in the accepted client, with `q`, `fq`, `g`, and
  `s` open.
- expect: the client accepts by applying
  `graph_reachable_target_always q fq g s`.
- measured: Architect AC-0's generic accepted client cited the public law.
- claimed: the law is usable for an open finite carrier, graph, and start.
- gap: this client checks law application, not the theorem's proof body.
- residual: current search order checks the start target first, so an
  always-side result may compute. That order is not part of the contract;
  no `Refl` or `Proved` outcome is asserted for such a law row.
- why: the closing term is the law, not a computation on the closed
  controls.

### `stdlib/graphs/reachability-constant-targets-loop-controls`

- spec: §27; the never target is false everywhere and the always target
  is true everywhere.
- promise class: durable invariant.
- given: `loop_misses_never` and `loop_reaches_always` in the accepted
  client.
- expect: both controls accept, with results `False` and `True`,
  respectively.
- measured: Architect AC-0's closed loop-graph controls accepted by
  `Proved`.
- claimed: the two law claims have the stated values on this closed graph.
- gap: the controls do not establish either generic law.
- why: no vertex satisfies the never target; the empty walk reaches the
  always target at the start. The loop graph is not an edgeless-graph
  control and neither theorem cites a new law.

## Fresh-prefix refusals

Each refusal below is a separate complete program: a fresh copy of the
accepted client above, followed by only the displayed theorem. Do not
append one refusal to another refusal's program.

### r1: `stdlib/graphs/reachability-target-never-open-refl`

- spec: §27; `spec/10-kernel/18-judgments.md` §3.2 requires `Refl`'s
  endpoints to be convertible.
- promise class: durable invariant.
- given: a fresh accepted prefix plus:

```ken
theorem r1_never_open_refl (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_never q)) False =
  Refl
```

- expect: `ElabError::TypeMismatch` at the appended `Refl` token; do not
  pin the reason string.
- measured: Architect AC-0's row a refused at that token.
- claimed: the generic never-law result cannot be closed by `Refl` alone.
- gap: this refusal does not establish every way an invalid proof could
  fail.
- why: with `q` and `fq` open, the reachability computation is not
  convertible to `False`; the accepted law application is the control.

### r2: `stdlib/graphs/reachability-always-unreachable-by-never-law`

- spec: §27; the always target is reachable, not unreachable, on the
  closed loop graph.
- promise class: durable invariant.
- given: a fresh accepted prefix plus:

```ken
theorem r2_always_unreachable
    : Equal Bool
        (graph_reachable Unit unit_finite loop_graph MkUnit (target_always Unit))
        False =
  graph_reachable_target_never Unit unit_finite loop_graph MkUnit
```

- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- measured: Architect AC-0's t1 twin refused inside its theorem.
- claimed: the never law cannot establish the swapped always-target claim.
- gap: refusal alone does not establish the false claim's value.
- why: `loop_reaches_always` independently gives the opposite value.

### r3: `stdlib/graphs/reachability-never-reachable-by-always-law`

- spec: §27; the never target is not reachable on the closed loop graph.
- promise class: durable invariant.
- given: a fresh accepted prefix plus:

```ken
theorem r3_never_reachable
    : Equal Bool
        (graph_reachable Unit unit_finite loop_graph MkUnit (target_never Unit))
        True =
  graph_reachable_target_always Unit unit_finite loop_graph MkUnit
```

- expect: `KernelRejected(TypeMismatch)` inside the appended theorem.
- measured: Architect AC-0's t2 mirror refused inside its theorem.
- claimed: the always law cannot establish the swapped never-target claim.
- gap: refusal alone does not establish the false claim's value.
- why: `loop_misses_never` independently gives the opposite value.

## Evidence boundary

Architect AC-0's accepted-client, control, and refusal results are named
scratch observations. They are not evidence that this Markdown seed or an
official conformance runner was executed. The seed makes no computation
refusal or `Proved` outcome claim for an always-side law row, and no
`Proved` outcome claim for an open law row instantiated at a concrete finite
witness or start. There is no `Proved`-refusal row for `never_open`; it would
add no distinct conversion observation. The two `Proved` theorems in the
accepted client are only the explicit closed loop-graph controls. No
permissive or copyleft reference was consulted for this seed.
