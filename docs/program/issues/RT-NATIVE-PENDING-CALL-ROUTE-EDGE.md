---
id: RT-NATIVE-PENDING-CALL-ROUTE-EDGE
title: "A native build combining console output, a directory walk and a buffered file copy is refused at PendingCallAdmission with N0001 'refused pending call: UnsupportedRouteEdge'. Admit the route edge the walk-plus-copy program needs, so it builds and runs with exec = run"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH, RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect LINUX-ABI-EXIT-TREE-MIRROR AC-0 (evt_6jstdypc502y1) section 8, N3. Steward-filed per COORDINATION section 2."
---

# The walk-plus-copy route edge is admitted

## Objective

`P-slice` native-builds and runs with the interpreter's observations.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The reproducer.** `/workspaces/ken/tmp/architect-tree-mirror-probes/
  P-slice.ken` (console plus P-dir plus P-copy). Its native build is
  refused: `N0001 ... PendingCallAdmission: refused pending call:
  UnsupportedRouteEdge`. The interpreter runs it.
- **Order.** It depends on N1 and N2 so that the measurement isolates
  this edge.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Pending-call admission and lowering for the refused edge, with rows. No
kernel, surface or spec change.

## Acceptance

- **AC-0 (D0, Architect, on the N1 and N2 landed base).** Name the
  refused edge and rule its admission. If P-slice builds on that base,
  close this node with the measurement.
- **AC-1.** P-slice runs native with the interpreter's observations, plus
  a minimal row for the edge. A mutation reverting the admission returns
  the refusal; restore it byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The admission needs a runtime representation change or a durable
  closure lane across a Vis suspension.
