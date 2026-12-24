---
id: RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK
title: "A native loop whose tail calls pass through several units still grows the stack on every iteration, so a small serve_loop program dies with SIGSEGV at 8,498 iterations, and line_service and supervisor loop through the same shape. Run a tail-call cycle in constant native stack"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "runtime-implementer evt_4ym7h6pecq7qp, survey for RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK: that WP rewrites self tail calls only, and both service loops are cycles of tail calls between units. Steward-framed 2026-12-22."
---

# A tail-call cycle runs in constant native stack

## Objective

A cycle of tail calls between declared or generated units runs natively in
constant native stack, with output equal to the interpreter's.

## Fixed inputs (`5ca1ec594`, 8 MiB stack)

- `/workspaces/ken/tmp/constant-stack-impl/src/cycle.ken` loops through
  `serve_loop`, `run_actions` and a generated closure, back to `serve_loop`,
  once per argv element. It exits 7 at 8,497 iterations and gets SIGSEGV at
  8,498.
- `line_service` with an 8 MiB stack serves 15 short requests on one
  connection and then gets SIGSEGV, at about 0.5 MiB each; 16 MiB gives 32
  (`evt_yn6dghge6ec4`). supervisor does not build yet.
- In the services' finished CLIF, `supervise_loop` and `serve_loop` are on cycles
  through `run_actions` and generated closures, and line_service has further
  cycles through `close_live`. `tails.py` in the same directory lists them.
- Every unit and closure uses Cranelift's `SystemV` calling convention.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Deliverable

AC-0 (Architect): the mechanism, which calls it covers, and what happens to
an activation record, a bracket or a frame address that is live at the call.
The self-call ruling (`evt_6zs2b3m7wa1fh`) refused `return_call` for its own
case; this ruling says whether that holds here. Then the ring builds it.
Ruled in `evt_1da8ndyj6k3gw`; its unit rows and reverts are acceptance rows.

## Acceptance

- **AC-1.** `cycle.ken` equals the interpreter on the default stack at a size
  the base cannot survive and the node budget can. Measure the node limit
  first and state both numbers. It reddens on the base with SIGSEGV.
- **AC-2.** A second program, `cycle_buf.ken`, puts a `withBuffer` bracket
  inside the cycle. It equals the interpreter at 150 iterations on a stated
  512 KiB stack, where the base dies after 77.
- **Layouts.** `cycle_out.ken` prints each argument twice and sums over them.
  Its output equals the interpreter's. With an empty argument it prints what it
  printed before the fault, then traps, as on the base.
- **AC-3.** Rerun the survey on supervisor and line_service. For each call on
  a cycle, the handoff says whether the mechanism covers it and, if not, why.
- **Cost.** The handoff compares a native build of `line_service` on base and
  candidate: processor time and peak memory.
- **AC-4.** Self tail calls stay loops: the landed rows of
  `RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK` stay green.

## Stop

Hand back if the mechanism needs a kernel change, a new trusted primitive or
a change to the bracket's settlement contract. Invocation nodes belong to
`RT-NATIVE-PER-ITERATION-NODE-RELEASE`.

Checks: 4 fired: read `cycle.ken` and the survey output; the iteration counts
are the implementer's. 8 fired: a size the base survives cannot show constant
stack, so each row states the base's failing size.
