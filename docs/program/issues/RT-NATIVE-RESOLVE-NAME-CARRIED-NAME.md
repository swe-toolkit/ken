---
id: RT-NATIVE-RESOLVE-NAME-CARRIED-NAME
title: "A native build refuses a name lookup whose name comes from an argument. Let ResolveName read a carried Bytes, as its port now does"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-CONSOLE-READ-CARRIED-SIZE]
blocks: []
github: null
origin: "verify-implementer evt_1j1px1rqx8p42, a limit measured in RT-NATIVE-CONSOLE-READ-CARRIED-SIZE. Client: every network client that takes a host name. Steward-framed 2026-12-22."
---

# A lookup of a computed name, native

## Objective

A program that takes a host name from its arguments, resolves it and connects
builds natively and equals the interpreter.

## Fixed inputs (`6e2c83be5`, on main `66f4b198c`)

- **Program.** `/workspaces/ken/tmp/console-read-carried/p/resolve_full.ken`.
  Its name, port and address index all come from the arguments. `ken
  native-build` stops with N0003: `seat Argument(0) of ResolveName needs
  BytesPointerLength, which it cannot observe in CarriedWord`.
- **Cause.** In `planning/static_transition/effects.rs` the entry for
  `(Op::ResolveName, 0)` is `bytes`, which admits only a specialized operand.
  `carried_bytes` is the same entry for either phase, and `ProcessPlanOpen` 0
  and `ConsoleWrite` 1 use it.
- **Why the path seats differ.** The file operations' path seats stay on
  `bytes` because a `FileError` keeps the path as a second use. A lookup fails
  with a `ResourceError`, which holds no name.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

The one seat, its emitter arm if it needs a change, and one `ken-cli` test with
its fixture and read-set row. No other seat changes.

## Acceptance

- **AC-1.** The program equals the interpreter in stdout and exit for a name
  in the table, a name that is not in it, an empty name and a malformed name.
- **AC-2.** A connection reaches the address the table gives for the name, and
  a second name reaches a different one.
- **AC-3.** Restoring `bytes` on the seat reddens AC-1 with the text above. CI
  is green.

## Stop

Hand back if a second refusal stands behind this one, or if the name's bytes
must outlive the call.

Checks: 4 fired: the program and its refusal are on disk from a build of the
candidate. 7 fired: read the table for the other `bytes` seats; the rest are
file paths, whose second use is stated there.
