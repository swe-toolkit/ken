---
id: RT-NATIVE-CONSOLE-READ-CARRIED-SIZE
title: "A native build refuses a console read whose size is computed from an argument. Let ConsoleRead and ResolveName read a carried Int, as the other host operations do"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "verify-implementer evt_70snnq9gb6xfq, found while measuring RT-NATIVE-LIST-FOLD-READAT-OFFSET-OWNERSHIP; the Architect (evt_2kxff0jnsy1e2) left the split to the Steward. Clients: head -c and any tool whose read size is an option. Steward-framed 2026-12-22."
---

# A console read of computed size, native

## Objective

A program that parses a size from its argument and passes it to
`read ConsoleStream.Stdin` builds natively and equals the interpreter.

## Fixed inputs (main `3425488f6`)

- **Program.** `/workspaces/ken/tmp/list-fold-ac0/p/console_read.ken`. The
  interpreter runs it. `ken native-build` stops with N0003: `seat Argument(1)
  of ConsoleRead needs ExactIntU64, which it cannot observe in CarriedWord`.
- **Cause.** In `planning/static_transition/effects.rs` the seat table gives
  `(Op::ConsoleRead, 1)` and `(Op::ResolveName, 1)` the entry `exact_int`,
  which admits only a specialized operand. The other `Int` arguments listed
  there use `carried_exact_int`, among them `EntropyRandomBytes` 0 and
  `BufferAllocate` 0. Those are the precedent, with `narrow_positioned_int_seat`
  on the emitter side.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

The two seats, their emitter arms, and one `ken-cli` test with its fixture and
read-set row. No other seat changes.

## Acceptance

- **AC-1.** The program equals the interpreter in stdout and exit for sizes 1,
  4 and 4096 on longer input, and for the sizes the interpreter refuses: 0 if
  it does, and one above the operation's limit.
- **AC-2.** A name lookup whose port is parsed from an argument builds, or the
  handoff names the different refusal it meets. In that case leave that seat
  as it is.
- **AC-3.** Restoring `exact_int` on `(Op::ConsoleRead, 1)` reddens AC-1 with
  the text above. CI is green.

## Stop

Hand back if the carried reader skips a range check that the specialized one
makes, or if a second refusal stands behind this one.

Checks: 4 fired: the program and its refusal are on disk from a build at
`41791e203`; the table was read at `3425488f6` and still has the entry. 7
fired: read the table for the other `exact_int` seats; `ResolveName` 1 is the
only sibling seen.
