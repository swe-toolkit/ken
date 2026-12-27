---
id: RT-NATIVE-LOOP-ANSWERS-A-NUMBER
title: "Two steps and then a loop whose answer is a number or a text are refused natively with an internal error; the same program with a constructor as its answer builds"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION]
blocks: []
github: null
origin: "runtime-implementer evt_453eeqkn7zr49 (`y1num`); reduced and measured by the Steward. Steward-framed 2026-12-26."
---

# A loop may answer with a number

## Objective

A function that performs a few steps, of which the first can stop it early, and then
loops, builds natively whatever type its answer has. A count of what was read, or an
exit code as a `UInt8`, is the ordinary answer of such a function.

## Fixed inputs

The programs are in `/workspaces/ken/tmp/stw-outer.1iaS/`, about 35 lines each,
console only but for `y1num`. In each, `run` prints, matches the answer (`Err`
stops), prints again and calls the loop `turns`; `main` binds on `run`. Built
with the final compiler of RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION
(`/workspaces/ken/tmp/loopbr/bin/ken-final`):

| Program | Answer | Steps before the loop | Result |
|---|---|---|---|
| `num_two` | `UInt8` literal | 2, an early stop | refused, N0002 |
| `num_nb` | `UInt8` literal | 3, an early stop | refused, N0002 |
| `int_two` | `Int` literal | 2, an early stop | refused, N0002 |
| `str_two` | `String` literal | 2, an early stop | refused, N0002 |
| `y1num` | `UInt8`, a bracket in the loop | 3, an early stop | refused, N0002 |
| `num_onerr` | `UInt8` literal | 1, an early stop | builds, equal |
| `num_noerr` | `UInt8` literal | 2, no early stop | builds, equal |
| `bool_nb` | `Bool` | 3, an early stop | builds, equal |
| `code_bound` | `ExitCode` | 3, an early stop | builds, equal |

- **The text:** "response owner StaticResponseContinuationId(0) has an underivable
  returned-Vis protocol: ... returned-Vis context has an unclassified result", with
  the request to report a compiler bug.
- **Where:** `planning/static_transition/returned_vis.rs`, the walk that classifies
  what a context returns. A `Construct` passes. `Value`, `Var`, `PrimitiveCall`,
  `Project` and `Record` end in this error. So an answer that is computed, or that is
  a parameter, may be refused too; that is **not measured**.
- `num_two` is refused with the same text by the compiler of `9688da456`.
- No program of this shape is known to run wrongly.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the walk protects by refusing these forms,
  and which of them it may accept.
- **AC-1.** `num_two`, `int_two`, `str_two` and `y1num` build and equal `ken run`:
  output and exit code, on the way through the loop and on the early stop (standard
  output on `/dev/full`). Each is red without the change.
- **AC-2.** Two more rows: the loop answers its own parameter, and it answers a sum
  computed from it. Each is equal, or refused with a text that names the form.
- **AC-3.** The rows of RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION stay green.

## Stop

A program builds and then traps or differs from `ken run`: back to the Architect
with the program.

Checks: 7 fired: nine programs were built by the Steward; the five refused have one
text, the four that build equal `ken run`. 3 fired: no issue file has this text.
