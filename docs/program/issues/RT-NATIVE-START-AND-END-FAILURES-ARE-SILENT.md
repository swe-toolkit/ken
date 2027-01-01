---
id: RT-NATIVE-START-AND-END-FAILURES-ARE-SILENT
title: "A native program that cannot be set up, or whose trace cannot be written, exits 1 and prints nothing"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC]
blocks: []
github: null
origin: "verify-implementer evt_1qv612xwk5m5x, item 2; Architect evt_7nq88b8bdkvf5. Spec 44 §2. Steward-framed 2027-01-01. L1b verify."
---

# Every failure of the starter says what failed

## Objective

No end of a native program outside the program itself is silent. Today four of them
exit 1 without a line, as a program does that chose `ExitCode.Failure 1`, and a
fifth ends by a signal without a line.

## Fixed inputs

- **The five places** in the starter (`object_linker_packaging.rs`), by reading:
  1. there is no memory for the arguments;
  2. the trace file cannot be opened;
  3. the trace file cannot be written at a normal end;
  4. a frame or the services cannot be bound;
  5. the ticket holds a status other than 0 and no record of a failure: this one
     ends by SIGABRT, and says nothing.
- **The form of the line is settled** by `evt_269kz4yr84sqf`: `ken native trap: `
  and then the cause, on standard error.
- **`44 §2`** wants an allocator failure to be loud.
- **The second and the third happen only** when a trace was asked for. The answer of
  the program is then complete, and only the trace is missing.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- **AC-0 (Architect), before code.** For each place: the text, and whether it ends
  by the signal or with an exit code. A program whose work is done and whose trace
  is lost may need another end than one that never started.
- The starter does that.

## Acceptance

- **AC-1.** A row for each place that a test can reach without root: a trace path
  in a missing folder, a trace on `/dev/full`, an address space too small for the
  arguments. For a place that no test can reach, the handoff says why.
- **AC-2.** A program that chooses `ExitCode.Failure 1` prints nothing, as before.
- **Mutation,** red on a named row: one of the lines is left out.

## Stop

- A place turns out to be reachable by a wrong program of Ken's own and not only by
  its surroundings. Then it is a fault of the compiler, and goes to the Architect.

Checks: 2 fired: the three places that hold a typed failure end by the signal
since CAPACITY; the first four hold none (by the implementer's reading).
