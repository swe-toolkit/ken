# Exactness of the dependency order-or-cycle decision

Format: `../../README.md`.
Spec: `spec/50-stdlib/62-graphs.md` §29.
Architect AC-0: `evt_2cqz6hk77xwrw`.

Status: authored expectation; not executed by CV. The seed targets the
public API specified by the separate §29 child, which is not in this child
or on its assigned base. The prefix checks use that classifier and its
public laws. The concrete controls do not establish the generic theorem
bodies or a particular order/cycle witness choice.
AC-0's scratch results are not official conformance execution. No CI,
publication, or landing is claimed.

## Accepted open applications and closed controls

This is the complete accepted prefix. Its source uses only the public
decision and classifier; it does not rely on the private
`graph_cycle_decision` helper.

```ken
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
```

The generic declarations apply `dependency_finds_order` and
`dependency_finds_cycle` with all graph and witness parameters open. The
closed `forward` graph has only the edge `True → False`, and its decision
classifies as `True`. `swap` adds the reverse edge, making a two-vertex
cycle; its decision classifies as `False`.

### stdlib/graphs/order-decision-exact-open-and-closed-controls

- spec: `spec/50-stdlib/62-graphs.md` §29.
- promise class: durable invariant.
- given: the accepted source prefix above.
- expect: both open public-law applications and both closed controls are
  accepted, with `forward_answers_order` equal to `True` and
  `swap_answers_cycle` equal to `False`.
- claimed: clients can apply each public law to arbitrary carrier,
  finite evidence, equality dictionary, graph, and matching witness;
  the classifier returns the branch required by each closed witness.
- gap: the two `Bool` graphs do not establish the theorem bodies for all
  graphs. The laws do not promise that a returned witness equals the
  supplied witness or prescribe a search choice.
- controls: `forward` and `swap` use the same carrier, finite evidence,
  and equality instance, with opposite cycle status and opposite
  classifier results.
- why: both decision branches are exercised, so a constant classifier
  cannot satisfy both closed controls.

## Refuse a false cycle result for the orderable graph

Use a fresh copy of the full accepted prefix above and append only the
twin below in a separate source fence.

```ken
theorem forward_reports_cycle
    : Equal Bool
        (order_found Bool DecEq_instance_Bool forward (dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool forward))
        False =
  Proved
```

### stdlib/graphs/order-decision-forward-reports-cycle-refused

- spec: `spec/50-stdlib/62-graphs.md` §29.
- promise class: durable invariant.
- given: a fresh copy of the accepted prefix, followed by the twin alone.
- expect: the twin is refused with `KernelRejected(TypeMismatch)` in
  its declaration. Do not pin a span or diagnostic message.
- claimed: the orderable `forward` graph is not classified as a cycle.
- gap: one closed graph does not establish the classifier's behavior on
  every graph.
- controls: `forward_answers_order` proves `True` for the same closed
  expression with the same `Proved` form; `swap_answers_cycle` checks the
  opposite decision branch.
- why: the twin changes the accepted forward result from `True` to
  `False`. Its refusal follows from the closed contract control, not a
  claimed limitation of a proof form.

## Evidence boundary and provenance

AC-0 observed that bare `Refl` and bare `Proved` did not close the open
`order_answers_order` goal. Those observations concern the probes, not
valid proof terms; this seed does not assert either as a refusal promise.
The false twin is the only refusal case and is grounded in the closed
`forward` control. No finer span or diagnostic wording is asserted.

Provenance: first-party Ken materials only—Architect AC-0
`evt_2cqz6hk77xwrw`, Spec §29 child
`857079cc0bb467003de134c851018a22f6691d6f` (context only; not included),
and the base Graphs seeds `seed-dependency.md` and
`seed-cycle-refutes-order.md`. No external references, `local/refs`, or
copyleft material were consulted.
