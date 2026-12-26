---
id: RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET
title: "native-build refuses host_bind (host_bind bracket settle) next with N0001, so moving a bracket and its settlement into a helper, and then continuing after it, does not build"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-TREE-MIRROR]
github: null
origin: "Adversary evt_1sn4qmz8ffzaz and its correction evt_k8k0d5f3hz2a on 84386576a; older than that landing. Reproduced by the Steward on 84386576a. L1b. Steward-framed 2026-12-22."
---

# A bracket inside a left-nested bind builds natively

## Objective

A checked program that settles a bracket in an inner `host_bind` and goes on
in an outer one builds natively and equals the interpreter.

## Fixed inputs (main `84386576a`)

- **The program** is `/workspaces/ken/tmp/bracket-refusal-probe/w1d.ken`;
  `w1c.ken` has the inner bind in a helper.
- **The refusal** of `w1d.ken`: `N0001` `BoundaryCarrier`, "a carried
  recursive hypothesis is an eliminated value, not a callable, so it takes no
  arguments, but the call provides 1".
- **The control** `w1e.ken` has a `host_pure` where the bracket was. It builds
  and exits 0.
- **`tree_mirror` has the shape.** Its `stage_file`, cut down, stops at the
  same refusal (`evt_2gxwnetdhp99f`, on the STATIC-RUN-ASSEMBLY compiler).
  `/workspaces/ken/tmp/k-capture/arch/c5_inner_only.ken` is that case: a
  helper runs `withResource` and then only a `host_pure`. Its control
  `d4_helper_returns_bracket.ken` returns the bracket's result directly, and
  builds.
- The site is `reject_carried_residual_arguments`
  (`crates/ken-runtime/src/cranelift_backend/lowering/core.rs`).
- Two landed packages stopped short of this case:
  `RT-NATIVE-PENDING-CALL-ROUTE-EDGE` left brackets out, and
  `RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION` closed on a
  larger program.
- `RT-SITEOP-RETAINED-ROWS-ADVANCED-PAST-LABEL` records the same text on
  ignored test rows. Whether they share this cause is not known.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: where the outer continuation is lost, and
the repair. Then the repair.

## Acceptance

- **AC-1.** `w1d.ken`, `w1c.ken`, `c5_inner_only.ken` and a form whose body
  fails, so that the outer bind sees the error arm, build natively and equal
  the interpreter.
- **AC-2.** The buffer is released before the outer continuation runs; a row
  shows the order. CI is green.
- **Mutation.** Running the outer continuation before the release reddens
  AC-2.

## Stop

- The repair rewrites the source program's bind nesting before checking.

Checks: 4 fired: the shape is checked Ken source, and I built it. 9 fired: the
control differs only in the inner action.
