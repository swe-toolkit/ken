# The decision finds an order for an edgeless graph — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/62-graphs.md` §30, from Spec child
`9fe6dce231090f1121ed24816ab3830840746f1b`.
Frame: `SPEC-GRAPHS-EDGELESS-ORDER-FOUND`.
Architect AC-0: `evt_132ysxbrz39y6`.

Status: authored expectations, not executed by CV. This seed checks the
public law's open application, its closed Bool controls, and the classifier's
self-loop result. It does not prescribe a particular order or cycle witness,
or verify the generic theorem body.

## Accepted open application and closed controls

This is the complete accepted prefix. The refused twin below is not part of
this source fence.

```ken
import Data.Finite.Finite (Finite, bool_finite)
import Core.Classes.LawfulClasses (DecEq, DecEq_instance_Bool)
import Algorithm.Graphs.Dependency
  (Graph, MkGraph, graph_edgeless, dependency_order_or_cycle,
   order_found, dependency_finds_order_edgeless)

theorem edgeless_decision_finds_order_open
      (q : Type) (fq : Finite q) (d : DecEq q)
    : Equal Bool
        (order_found q d (graph_edgeless q)
          (dependency_order_or_cycle q fq d (graph_edgeless q)))
        True =
  dependency_finds_order_edgeless q fq d

const self_loop_bool : Graph Bool =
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

theorem edgeless_decision_finds_order_bool
    : Equal Bool
        (order_found Bool DecEq_instance_Bool (graph_edgeless Bool)
          (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool
            (graph_edgeless Bool)))
        True =
  Proved

theorem self_loop_decision_finds_cycle_bool
    : Equal Bool
        (order_found Bool DecEq_instance_Bool self_loop_bool
          (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool
            self_loop_bool))
        False =
  Proved
```

### stdlib/graphs/dependency-finds-order-edgeless-open

- spec: §30, `dependency_finds_order_edgeless`.
- promise class: durable invariant.
- given: the complete source fence above, with `q`, `fq`, and `d` open in
  `edgeless_decision_finds_order_open`.
- expect: the open law application accepts.
- claimed: the decision finds an order for `graph_edgeless q` using only
  `Finite q` and `DecEq q` evidence.
- gap: applying the public law does not check its generic proof body.
- why: the client applies the law with all three binders open; it cannot
  establish the general result solely by reducing the closed fixtures.

### stdlib/graphs/edgeless-and-self-loop-decision-controls

- spec: §30, the order-found result for edgeless and cyclic graphs.
- promise class: durable invariant.
- given: Bool, `bool_finite`, `DecEq_instance_Bool`, `graph_edgeless Bool`,
  and `self_loop_bool`, whose only edge is `True → True`.
- expect: both closed declarations in the accepted prefix accept:
  `edgeless_decision_finds_order_bool` has result `True`, and
  `self_loop_decision_finds_cycle_bool` has result `False`.
- measured: Architect AC-0 reports both controls accepted by `Proved` in
  scratch; this is not execution of the seed fence.
- claimed: the classifier returns the order arm for an edgeless graph and
  the cycle arm for the graph with a self-loop.
- gap: these closed Bool controls do not establish the generic theorem body
  or select a particular witness.
- controls: both use the same carrier, finite evidence, and equality
  instance; the graph differs and the classifier result changes.
- why: the self-loop is a cycle, so the order-or-cycle result is classified
  as `False`; the graph with no edges is classified as `True`.

## Refuse an order result for the self-loop graph

Use a fresh copy of the complete accepted prefix above and append only the
twin below in a separate source fence.

```ken
theorem self_loop_reports_order_bool
    : Equal Bool
        (order_found Bool DecEq_instance_Bool self_loop_bool
          (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool
            self_loop_bool))
        True =
  Proved
```

### stdlib/graphs/self-loop-decision-reports-order-refused

- spec: §30, `dependency_finds_order_edgeless` and the order-or-cycle
  classifier.
- promise class: durable invariant.
- given: a fresh copy of the accepted prefix, followed by the twin alone.
- expect: `self_loop_reports_order_bool` is refused with
  `KernelRejected(TypeMismatch)` in its own declaration. Do not pin a span
  or diagnostic wording.
- claimed: a graph with the `True → True` self-loop is not classified as
  having a found order.
- gap: this one closed graph does not establish the classifier's behavior
  for every graph.
- controls: `self_loop_decision_finds_cycle_bool` accepts with the same
  expression and `Proved` form, differing only in its claimed result.
  `edgeless_decision_finds_order_bool` exercises the order result on the
  no-edge graph.
- why: the closed self-loop control gives `False`; the twin changes only
  that result to `True`. Its refusal is grounded in the differing
  classifier value, not in a limitation of `Proved`.

## Evidence boundary and provenance

Architect AC-0 reports the open public-law application and closed controls
accepted in scratch, plus `KernelRejected(TypeMismatch)` for the self-loop
twin in its declaration. These are scratch observations, not execution of
these seed fences or the official conformance runner. Bare open `Refl` and
`Proved` probes are not refusal promises and are not encoded as refusals.
No tests, CI, publication, or landing are claimed.

Provenance: first-party Ken materials only—the frame, Spec child
`9fe6dce231090f1121ed24816ab3830840746f1b`, Architect AC-0
`evt_132ysxbrz39y6`, the existing Graphs catalog and seeds, and first
principles for the Bool fixtures. No external references, `local/refs`, or
copyleft material were consulted.
