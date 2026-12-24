---
id: RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP
title: "A native program crashes when a bracket's body matches the program's input and then writes. It builds without a diagnostic, and ken run gives the right output"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Found by verify-implementer during AC-0 of RT-NATIVE-BRACKET-RESULT-MATCH-WRITING-ARMS. Reproduced and narrowed by the Steward on d7b9b0410. L1b (operator 2026-11-27). Steward-framed 2026-12-23."
---

# A bracket body may match the program's input

## Objective

A checked program whose bracket body matches `ProcessInput` and writes in the
arm runs natively and equals the interpreter.

## Fixed inputs (measured on main `d7b9b0410`)

The programs are in `/workspaces/ken/tmp/bracket-match-input-trap`; `probe.sh`
there runs them in both lanes. Every one builds without a diagnostic.

| program | body of `withBuffer` | `ken run` | native |
|---|---|---|---|
| `x2` | `match input { MkProcessInput _ _ _ ↦ say "y" passed }` | `y`, 0 | no output, SIGILL (132) |
| `y6-cont` | the same with the write written out | `y`, 0 | SIGILL |
| `y3-args` | the match, then a match on its argument list | `y`, 0 | SIGILL |
| `y1-nowrite` | the match, and no write in the arm | 0 | 0 |
| `y2-nomatch` | the write alone | `y`, 0 | `y`, 0 |
| `y5-outside` | the write, with the match around the bracket | `y`, 0 | `y`, 0 |
| `u5_one_say` | the match, then a branch on a number; one arm writes | `y`, 0 | SIGILL |
| `y3_list` | a match on the argument list, captured by a helper | `y`, 0 | 1, `ken native trap: malformed borrowed process input` |
| `x3` | the match picks an `Int`, which a function then reads | `y`, 0 | `y`, 0 |

So the crash needs the match inside the body and an effect in its arm. A
match on a captured `Option Int` (`y2_option`) is refused by name at build:
"PendingCallAdmission: refused pending call: UnsupportedRouteEdge".

`RT-BORROWED-INPUT-CARRIER-DURABILITY` was closed because nothing on main
showed its trap text. `y3_list` shows it.

**Not known:** which trap sites these are, whether the two crashes share a
cause, and which landing brought them.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the trap site, which value reaches it, why
the build accepted the program, and the repair. Then the repair.

## Acceptance

- **AC-1.** `x2`, `y3-args`, `y6-cont`, `u5_one_say` and `y3_list` equal the
  interpreter natively, with no argument and with one. The four controls stay
  as they are.
- **AC-2.** `y2_option` is built, or is still refused by name. It never traps.
- **AC-3.** A shape the repair does not cover is refused at build time, by
  name, and never reaches the trap. Name one, or state that none was found.
  CI is green.
- **Mutation.** Undoing the repair brings the trap back on `x2`.

## Stop

- The repair moves the match out of the bracket, or changes when the resource
  is acquired or released.

Checks: 4 fired: the shape is checked Ken source, and I ran it in both lanes.
9 fired: each control differs from `x2` in one place.
