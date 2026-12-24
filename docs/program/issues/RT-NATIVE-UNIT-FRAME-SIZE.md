---
id: RT-NATIVE-UNIT-FRAME-SIZE
title: "Nine generated functions of the native supervisor have stack frames of 2.3 to 3.3 MiB each, so it crashes on an 8 MiB stack as soon as it starts one child. Make a generated unit's frame small"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-PENDING-VIS-WORKER-CAPSULE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "runtime-implementer evt_4bjejm0vw9h88 on RT-NATIVE-PENDING-VIS-WORKER-CAPSULE: the first native run of examples/supervisor. Steward-measured and framed 2026-12-22."
---

# A generated unit has a small stack frame

## Objective

`examples/supervisor`, built natively, starts and reaps one child on the
default 8 MiB stack with room to spare.

## Fixed inputs

Base: `84386576a` with DUPLICATE-DEFERRED `877de4b67`, STAGED-RESULT
`2e54b766a` and the pending-Vis refusal skipped.

- **Stack needed:** 8.7 MiB for one child and no restart, and about 6.6 MiB
  more for each further child launched.
- **Frames, read from `ken-entrypoint.o`:** nine units, `ken_unit_52` and
  `55` to `62`, have frames of 2.28 to 3.32 MiB. The next largest frame is
  0.02 MiB.
- **Code:** the object has 136 MiB of code in 1,773 functions. The same nine
  units hold 65 MiB of it, 6.3 to 8.1 MiB each.
- **`line_service` has the same shape, smaller:** twelve units with frames of
  0.08 to 0.23 MiB and 0.6 to 0.9 MiB of code each.
- In both programs a unit's frame grows with its code. That is a correlation;
  the cause is not known.

The growth for each launch belongs here too (`evt_1da8ndyj6k3gw`).
`run_actions` recurses inside `withChild`'s body and the release runs
afterwards, so it is not a tail-call cycle. Those frames stay, and only smaller
ones help.

Evidence: `/workspaces/ken/tmp/pending-capsule/` (`steward-frames.py` reads
the frames, `minstack.py` measures the stack). If a fixed input is false on
the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: which Ken functions the nine units are,
what fills their frames (named slots, or values Cranelift spills), and why one
unit has 8 MiB of code. Then the repair at that cause.

**Ruled in `evt_6d2vh7xze0kbp`, in two candidates.**

- **R1** leaves out a dispatch arm that can only refuse, under the ruling's
  three conditions. It meets AC-1 and lands first, after
  `RT-NATIVE-PENDING-VIS-WORKER-CAPSULE`.
- **R2** merges stack slots whose uses never overlap, as the last pass, and
  checks the merge on the finished code. It meets AC-2 and follows
  `RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK`, whose held functions it covers.

The ruling's unit rows and reverts are acceptance rows.

## Acceptance

- **AC-1.** `supervisor` with one child and no restart exits 0 on a stated
  4 MiB stack, and its output equals the interpreter's. It is SIGSEGV at the
  base.
- **AC-2.** No function of `supervisor` or `line_service` has more than 64 KiB
  of named stack slots after the merge. The handoff also gives the real frames,
  read from the machine code, and the object's code size before and after.
  It also gives the longest STRING that `/workspaces/ken/tmp/arch-echo/de.ken`
  decodes on 8 MiB before and after R2: a measurement, not a target
  (`evt_3cv7z0b4mxakx`; 316 octets with R1).
- **AC-3.** The landed native rows pass, and CI is green.
- **Mutation.** Undoing the repair reddens AC-1.

## Stop

- The repair raises the stack limit, or starts a thread with a larger stack.
- The repair changes the order in which a program's effects run.

Checks: 6 fired: the nine units are counted over every function in the object,
by the size its prologue subtracts. 8 fired: a larger ambient stack would also
pass AC-1, so the row states its own.
