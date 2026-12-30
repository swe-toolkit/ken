---
id: RT-NATIVE-STACK-OF-A-STATED-SIZE
title: "A native program ends in a segmentation fault on a list of 100,000 elements that ken run handles, because it runs on the stack that the shell happens to give"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: [APP-KV-SERVICE-RUNS-NATIVELY]
github: null
origin: "foundation-implementer 2026-12-29, evt_6xsd0rf78wrt9 section 4, AC-0 of APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG. Steward-measured and framed 2026-12-29. L1."
---

# A native program brings its own stack

## Objective

A native program runs on a stack whose size Ken states, as `ken run` does. `length`
and a plain copy of a list of 490,000 elements work, whatever `ulimit -s` says.

## Fixed inputs (compiler of UNION-51, limits of the profile raised)

`length` of the catalog and a copy written by plain recursion:

| Elements | stack 8 MiB | stack 256 MiB |
|---|---|---|
| 22,528 | right | not run |
| 49,152 | right (`length`) | not run |
| 106,496 | segmentation fault, both | right, both |
| 491,520 | not run | right, both |

- **A real tool meets it.** `nice say` (`0daedf078`, a larger limit of nodes in the
  profile) with a `PATH` of 60,000 to 120,000 octets dies of signal 11 on 8 MiB and
  finds the command on 64 MiB. `ken run` finds it (Architect `evt_77p6tyvyfe04g`).
- **It is only the stack.** The same binary is right with `ulimit -s 262144`.
- **The recursion is ordinary code.** The call is not a tail call, so each element
  needs a frame: between 80 and 170 octets here. `ken run` runs on a stack of its own
  and keeps recursion on the heap.
- **`RT-NATIVE-STACK-OVERFLOW-DIAGNOSTIC` stays.** It names the stack when even the
  stated size is used up, and it is easier when Ken knows where its stack ends.
- Program and script: `/workspaces/ken/tmp/stw-kvlog.3EwM/deep.ken`, `big.c`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the stack comes from (a mapping that costs
  memory only when it is used), its size and who states it: a constant, or a line of
  the profile with a default. What holds for the supervisor, a child process, a
  signal handler and an exported function of a compiled library, which runs on its
  caller's stack. What happens when the mapping is refused.
- **AC-1.** With `ulimit -s 8192`, `length` and the copy give the answer of `ken run`
  for 106,496 and 491,520 elements. The rows state the limit they set.
- **AC-2.** A program that uses little stack needs no more memory than before, within
  1 MiB of peak resident size, and starts within a millisecond of before.
- **AC-3.** The end of the new stack is guarded: a recursion without end dies of a
  signal and writes over nothing.
- **AC-4.** Mutation: the program stays on the stack of the shell; AC-1 is red. The
  landed rows that state a small stack keep their meaning, or the handoff names each
  that must be written anew. CI is green.

## Stop

- The mapping cannot be made without a new operation in the trusted base.

Checks: 9 fired: one binary, two stack sizes, all else equal. 8 fired: the smaller
sizes are right on both, so a row with 22,528 elements would show nothing.
