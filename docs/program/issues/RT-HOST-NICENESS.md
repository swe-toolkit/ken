---
id: RT-HOST-NICENESS
title: "A Ken program can start other programs and cannot give them a lower priority: nice cannot be written"
status: active
owner: ergo
size: S
tier: T1
gate: architect
depends_on: [RT-HOST-ACCOUNT-NAMES]
blocks: [APP-COREUTILS-NICE]
github: null
origin: "Operator 2026-12-18: coreutils cycle, process slot. Steward measured GNU nice 9.7 and framed it 2026-12-30. L3b."
---

# Read and change the program's own niceness

## Objective

A Ken program reads its own niceness and adds a number to it, in `ken run` and
natively, with the same answers and the same errors. A program that it starts
afterwards has the new value.

## Fixed inputs

- **What exists.** The `System` family of spec 38 §1.17 reads names, processors, the
  identity and accounts. No operation reads or sets a priority. A child is made with
  `posix_spawn`, whose attributes have no field for the niceness, and no code of Ken
  runs between fork and exec (`process_v1.rs`). So the program changes its own value
  and the child inherits it.
- **Linux keeps the niceness per thread.** `setpriority(PRIO_PROCESS, 0, n)` changes
  the calling thread alone. A child gets the value of the thread that starts it.
- **What Linux allows a user without privilege:** a higher number, never a lower one.
  The value goes from -20 to 19, and a number beyond is cut to the end of the range.
- **`getpriority` can answer -1** without an error, so errno decides.
- **No power over others:** the operation names no process. It reaches this program
  and what it starts.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect): ruled, `evt_6nez71zg5a86c`.** Two operations: `niceness` is a
  fact of the system, and `change_niceness` needs the EXECUTE right of a Process
  grant. The ruling has the cut of the number in Ken, the rows, the mutations, the
  test files and the text for the spec.
- **AC-1.** Rows in both lanes: the value read; 3 added and read again; a child that
  prints its own value has the new one; a number beyond 19 gives 19; a lower number
  without privilege is refused with the system's answer, and the value stays.
- **AC-2.** The rows start from any niceness that the test itself has, also 19.
- **AC-3.** Mutations, each red in its row: the number is set and not added; an error
  is passed over; an answer of -1 is taken for an error.
- **AC-4.** Text of the spec and seeds land with the code. CI is green.

## Stop

- `ken run` starts a child from another thread than the one that changes the value.
- It needs an operation that names another process.
- `nice` needs something that the ruling does not give.

Checks: 3 fired: `ken-host`, `ken-interp`, `ken-runtime-support` and spec 38 were
searched for `getpriority` and `setpriority`: no hit. 4 fired: `strace` of GNU's
`nice` shows the two calls and then `execve`, so nothing else is needed.
