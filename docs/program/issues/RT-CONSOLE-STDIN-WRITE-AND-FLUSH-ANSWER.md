---
id: RT-CONSOLE-STDIN-WRITE-AND-FLUSH-ANSWER
title: "A write or a flush of standard input has one answer in ken run and another in a native program: give both Unsupported, and say so in the spec"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH]
blocks: []
github: null
origin: "Adversary report on L3B-ERGO-BATCH-4 (evt_67ee3qve3ywnx). Steward-framed 2026-12-25."
---

# One answer for a write to standard input

## Objective

`ConsoleOp.Write` and `ConsoleOp.Flush` on `ConsoleStream.Stdin` answer `Err
IOError.Unsupported` in both lanes, and the spec says so.

## Fixed inputs

| Operation | `ken run` | Native |
|---|---|---|
| write, with octets or with none | `Unsupported` | `InvalidInput` |
| flush | `Ok` | `InvalidInput` |

- **Where.** Interpreter: `console_flush` in `crates/ken-interp/src/eval.rs`.
  Native: `console_write` and `console_flush` in
  `crates/ken-host/src/abi_v1.rs`.
- **Why `Unsupported`.** `38-ffi-io.md` already gives it for the opposite case,
  a read of another stream, and both lanes follow that. No program in
  `catalog/`, `examples/` or `conformance/` writes or flushes standard input.
- Programs that show it are in
  `/workspaces/ken/tmp/adversary-scratch/console-stdin-write-flush/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** One sentence in `36-effects.md`, at the text on what a write
  answers, and a conformance case in `seed-console-write.md`. The Spec ring
  writes both.
- **AC-2.** A row runs write with octets, write with none, and flush, on all
  three streams, in both lanes, and compares the answers with that text. A
  mutation that puts back any one of the three old answers is red. CI is green.

## Stop

- A lane needs a new error, or the wire format must change.

Checks: 2 fired: read the write and flush arms of both lanes on `304aea705`. 3
fired: the Adversary searched the source roots and found no use on `Stdin`. 8
fired: the two output streams answer `Ok` in both lanes, so the row can tell the
cases apart.
