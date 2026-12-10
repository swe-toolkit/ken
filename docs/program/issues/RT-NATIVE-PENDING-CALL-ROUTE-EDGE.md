---
id: RT-NATIVE-PENDING-CALL-ROUTE-EDGE
title: "A native build combining console output, a directory walk and a buffered file copy is refused with N0001 'refused pending call: UnsupportedRouteEdge': a left-nested bind lowers its inner bind as data, leaving a bare IH on the ordinary route. Reroute left-nested bind through direct-style erasure so the program builds and runs with exec = run"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH, RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect LINUX-ABI-EXIT-TREE-MIRROR AC-0 (evt_6jstdypc502y1) section 8, N3. Steward-filed per COORDINATION section 2. Recut 2026-12-10 (Steward evt_6fzzgcen3kzvx) after Architect AC-0 STOP on planner admission (evt_3p7rpnyd2dyq9); reroute ruled evt_4yszxag0bts61."
---

# Left-nested bind takes the direct-style erasure route

## Objective

`g1_ctl_read` and `P-slice` native-build and run with the interpreter's
observations.

## Settled inputs (erasure.rs identical on main `da391981b`)

- **Planner admission is closed.** The refusal is
  `selected_pending_calls.rs:1117` (`marked_pending_read` false for an
  arity-0 OrdinaryApplication). Admitting it there would need a durable
  closure lane across a Vis suspension (Architect `evt_3p7rpnyd2dyq9`).
  Do not change the planner, admission or `RuntimeExpr`.
- **The population** (Architect `evt_4yszxag0bts61`, instrumented). Every
  refused occurrence is a bare IH in the scrutinee of a host
  computational match: left-nested `bind (bind m k) f` whose inner bind
  lowers as data. g1 has 1, P-slice 14, all under scrutinee prefix
  `[1,1,0,3,3,0]`; both erasure passes agree on the template ids.
- **The reroute.** Extend the `performed_bind_call` shape to a scrutinee
  that is itself a computational match: retire the outer match, lower the
  scrutinee through `lower_checked_host_computation`, and bind the Ret
  payload with `RuntimeExpr::Let`. The inner Vis branches then take the
  CheckedHostVisContinuation route that `marked_pending_read` already
  admits. Prototype, which passes g1:
  `/workspaces/ken/tmp/architect-recut/reroute-prototype.diff`.
- **Reproducers.** `/workspaces/ken/tmp/architect-nested-ac0/
  g1_ctl_read.ken`, and P-slice as re-derived by the Architect (the
  original path is gone).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Obligations (Architect `evt_4yszxag0bts61`)

- **O1, exact re-emission only.** The outer Vis method must be exactly
  `λop. λcont. λih. Vis .. op ih`. Anything else falls through unchanged
  and stays fail-closed.
- **O2, same decision in both passes.** Key on checked shape plus `spine`
  only, never `performed_members`. Retire the outer match before lowering
  the scrutinee, so the per-owner match ordinal sequence is unchanged.
- **O3, erasure only.** No change to `selected_pending_calls.rs`,
  admission or `RuntimeExpr`.
- **O4, brackets (open).** With the prototype, P-slice stops at `E0079
  checked_bracket_marker_wrong_route`: a Finalizer-marked node reaches the
  static host Effect route. Measure first where that node sits relative
  to the rerouted scrutinee. Proceed if applying the ordinary route's
  `CheckedBracketFinalizer` wrapping in erasure closes it.

Excluded by design: `declare_inject_l` and `declare_inject_r`
(`state.rs:316`, `:406`) re-emit `InL`/`InR`, not the bound op, so O1
leaves them on their current fail-closed route.

## Acceptance

- **AC-1.** g1_ctl_read and P-slice run native with the interpreter's
  observations on both the read-ok and read-err arms, plus a minimal row
  for the reroute. A mutation reverting the reroute returns N0001 at
  `selected_pending_calls.rs:1117`; restore it byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- O4 needs a finalizer performed inline, or a change to bracket-region
  ownership. Return it to the Architect; do not build it.
