---
id: RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK
title: "A self tail call in a declared native unit grows the native stack on every iteration, so a loop with a withBuffer bracket dies with SIGSEGV at 1413 iterations and a bracket-free loop near 21000; the interpreter returns the right answer. Run a self tail call as a loop"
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

# A self tail call runs in constant native stack

The id keeps "BRACKET" for its branch and thread. The defect is not
specific to brackets (Architect AC-0 `evt_6zs2b3m7wa1fh`).

## Objective

A self tail call in a declared unit runs natively in constant native
stack, with output equal to the interpreter's. line_service and
supervisor are request loops; this defect would crash them after about
1400 requests on a default stack.

Per-iteration invocation nodes are out of scope. They belong to
`RT-NATIVE-PER-ITERATION-NODE-RELEASE`.

## Fixed inputs

Measured by the Architect on a `10e008d01` object and a compiler near
`b6c5e0a66` (`evt_6zs2b3m7wa1fh`), and by the Adversary on `ce1433213`
(`evt_zstqabhenyt4`).

- **The bracket shape.** The Adversary's c3 (copy at
  `/workspaces/ken/tmp/constant-stack-probe/c3.ken`) runs one bracket
  iteration per argv element. Default 8 MiB stack: exit 7 at 1412
  iterations, SIGSEGV at 1413. Add c3 as a new fixture constant beside
  `ONE_SPECIALIZATION_BRACKET` and leave that one untouched.
- **The repeated call** is `ken_unit_5` calling itself. That unit is
  `run_actions`, and the call is the source call `run_actions rest next`.
- **It is a tail call.** All three exits after it pass the status, the
  trap word or the result word through unchanged.
- **A bracket-free loop has the same defect.** c1 passes at 20000
  iterations and gets SIGSEGV at 21500. The frame is 400 bytes there and
  5,904 bytes for c3.

Treat anchors as perishable. Reproduce the 1413 row on the landed base
first; if it does not crash, stop and report.

## Deliverable

Section 3 of `evt_6zs2b3m7wa1fh`: rewrite the self tail call to a jump on
the finished Cranelift function, in `Lowering::define_finished_function`.
The ruling fixes the exit shape to match, the slots to copy and zero, the
functions to skip, and the verifier run. No `return_call` and no inline
lowering of the continuation.

The stack-address condition holds by source reading at `10e008d01`: no
argument word reaches the current frame's stack, directly or through a
node (`evt_2ptbw4kqd0vre`). Nothing enforces it for a future producer.
Before the build, the Architect rules whether a self tail call can be
emitted with an activation control-stack record outstanding.

List in the handoff any tail call to a different unit in c3,
line_service or supervisor. Those are not covered.

## Acceptance

- **AC-1.** c3 at 2000 iterations equals the interpreter on the default
  stack (`assert_native_matches_interpreter`). It reddens on the base with
  SIGSEGV.
- **AC-2.** A bracket-free tail loop that walks `arguments` directly, at
  60000 iterations, equals the interpreter on the default stack. It
  crashes on the base.
- **AC-3.** The finished `run_actions` function contains no call to
  itself; on the base it contains two. The negative control: `units`,
  whose recursion is not a tail call, still calls itself.

## Stop

Hand back if the stack-address condition fails on the landed base, or if
the route needs a new primitive, a kernel change, or a change to the bracket's
settlement contract. The silent exit 1 on CapacityExhausted
(`evt_b10j37bkqmb6`) is not in scope.

## Hard-stop inventory

§1a count 1.

1. The pin refused c3's calls at `sshr_imm` and `ushr_imm` — keyed on a
   hand-written opcode list; now keyed on "computed from operands only"
   (Architect `evt_727qvgvd3ra56`).

Checks: 8 fired: the first frame's control passed at 20000 iterations with
400 bytes of growth each, so it could not show constant stack; each row
now uses a size the base cannot survive. 4 fired: the stack-address
condition was read from every production writer, not run.
