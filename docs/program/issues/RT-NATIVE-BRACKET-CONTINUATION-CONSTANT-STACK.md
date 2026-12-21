---
id: RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK
title: "A native loop whose body is a withBuffer bracket grows the native stack by about 5.9 KiB per iteration and dies with SIGSEGV at 1413 iterations; the interpreter returns the right answer. Enter the bracket continuation in constant native stack and node use"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Measured product defect on the L1 exit target: Adversary evt_zstqabhenyt4 on CHECKED-IH ce1433213, which made the shape reachable. Steward-framed 2026-12-20 as the L1 successor to DEAD-CLOSURE."
---

# Bracket continuation in constant stack

## Objective

A tail-position loop that runs one `withBuffer` bracket per iteration runs
natively in constant native stack and constant invocation nodes per
iteration, with output equal to the interpreter's. line_service and
supervisor are request loops with brackets; once DEAD-CLOSURE builds them
to `close`, this defect would crash them after about 1400 requests on a
default stack.

## Fixed inputs (main ce1433213, Adversary evt_zstqabhenyt4)

- **The shape.** The Adversary's c3 (copy at
  `/workspaces/ken/tmp/constant-stack-probe/c3.ken`): main runs
  `run_actions (units arguments) (λ_. host_pure AFull ExitCode
  (ExitCode.Failure (7 : UInt8)))`, where `units` maps each argument to
  `MkUnit`, so one bracket iteration per argv element. It is not the
  committed `ONE_SPECIALIZATION_BRACKET`, whose main runs a singleton
  list; add c3 as a new fixture constant beside it and leave that one
  untouched (Architect AC-0 `evt_4kvyqkgvfwxm1`). Built with the test's
  profile (65536 nodes).
- **Stack.** Default 8 MiB stack: exit 7 at 1412 iterations, SIGSEGV at
  1413, 2260 and 5000. strace shows SEGV_MAPERR at a stack address, about
  5.9 KiB per iteration, never released.
- **Nodes.** With `ulimit -s unlimited` the run instead exhausts the
  invocation node budget at about 29 nodes per iteration: exit 1 at 2260
  and 5000. A 4x node profile gives 4x iterations.
- **Control.** The same loop with `host_bind`/`host_pure` in place of the
  bracket returns 7 at 20000 iterations on the default stack. So the
  growth is in the bracket's continuation path, `λ_. run_actions rest
  next`, not in the loop or the run-word store.
- The interpreter returns 7 at every size above.

Treat anchors as perishable. Reproduce the 1413 row on the landed base
first; if it does not crash, stop and report.

## Acceptance

- **AC-0 (Architect).** Names where the native bracket continuation
  retains its frame and nodes per iteration, and the constant-space route.
  No new primitive or kernel change.
- **AC-1.** A row runs the shape natively at 2000 iterations on the
  default stack and the test's node profile, and asserts it equals the
  interpreter (`assert_native_matches_interpreter`). It reddens on the
  base with SIGSEGV.
- **AC-2.** A second row at 20000 iterations under a profile sized for the
  control, so per-iteration node retention is pinned as well as stack.

## Stop

Hand back if the constant-space route needs a new primitive, a kernel
change, or a change to the bracket's settlement contract. The silent exit
1 on CapacityExhausted (evt_b10j37bkqmb6) is not in scope.

Checks: 4 fired: the fixture constant and `assert_native_matches_interpreter`
exist at the cited lines on the bundle base. 8 fired: "builds to close" is
passed by a crashing artifact, so the rows assert parity at a size that
crashes today.
