---
id: RT-NATIVE-MOST-PROGRAMS-ARE-LOWERED-TWICE
title: "A native build lowers most programs twice: the planner gives a result a place for a plain number where the program returns data"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-THAW-USES-A-CELL-FOR-EACH-OCTET]
blocks: []
github: null
origin: "runtime-implementer 2026-12-29, evt_rdmfeb5d2e7z, beside RT-NATIVE-THAW-USES-A-CELL-FOR-EACH-OCTET. Steward-framed the same day. L1."
---

# A program is lowered once

## Objective

`ken native-build` lowers an ordinary program once. For `wc` the lowering takes 9.4 s
in place of 18.5 s, and the program that comes out is the same.

## Fixed inputs

Release build of the `thaw` branch: `624b2f461` with its repair, not yet landed.

- **The cause:** where a `match` ends, the planner gives the result places for plain
  numbers. If an arm gives octets, a record, a constructor with fields or an answer
  of the host, lowering refuses the places, notes the refusal
  (`ScalarJoinRefusals`), and lowers the whole program again.
- **The narrow rule** for the answers of the host comes with part 2 of the `thaw`
  package, if the Architect rules so (`evt_m22tv3tcfgwk`).
- **A draft of the wide rule** takes a word from the start when an arm is a
  constructor of a family other than `Bool`, `Nat`, `ExitCode` and `ITree`, a record,
  a constant text or octets, or the result of a primitive that gives octets or a
  list. Times are of the lowering alone, single runs on a busy machine:

| Program | Now: lowerings, all | With the draft |
|---|---|---|
| `echo` | 2, 0.9 s | 1, 0.4 s |
| `seq` | 2, 5.8 s | 1, 3.0 s |
| `base64` | 2, 6.4 s | 1, 3.6 s |
| `wc` | 2, 18.5 s | 1, 9.4 s |
| `yes`, `nl`, `fold`, `tac`, `sum` | 2 | 1, the same object |
| `tr` | 2, 5.3 s | 1, 2.7 s, **another object** |
| `cut` | 2, 6.2 s | 3, 7.2 s, **another object** |
| `cat` | 2, 4.5 s | 3, 5.3 s, **another object** |
| `head` | 3, 46.4 s | 5, 35.2 s, **another object** |

- **Not traced:** why four objects differ. The draft may choose a word for a result
  that lowering would have taken as a number.
- **Why some need more attempts:** the first attempt ends early at the planner's
  error on a `ResourceToken`, before it has found the other refusals.
- Prototype and logs: `/workspaces/ken/tmp/thaw/loop/` (`prototype.patch` with
  `KEN_PLAN=2`, `modes.txt`) and `/workspaces/ken/tmp/thaw/plan.sh`.

Treat anchors as perishable. If a fixed input is false on the landed base, stop and
report the mismatch; do not build around it.

## Scope

The planner of `ken-runtime`. What lowering accepts and refuses does not change, and
neither does the second attempt: it stays for what the planner cannot know.

## Deliverable

1. Trace the four other objects and the early end. Bring the rule to the Architect
   with that, before the code is final.
2. The rule, and an attempt that finds all refusals before it ends.

## Acceptance

- **AC-1.** The 13 programs above are lowered once each. A row states the number for
  three of them, among them `head`.
- **AC-2.** The object of each of the 13, and of the programs that the test files of
  the runtime ring build, is the same as before. If one differs, the Architect
  accepts it by name, and the program answers as with `ken run`.
- **AC-3.** No program needs more lowerings than before. The peak memory of a build
  does not grow by more than 5%.
- **Mutation:** take one kind of arm out of the rule; a row that states the number is
  red.

## Stop

- An object differs for a reason that is not a choice between a word and a number.
- The rule would have to know what lowering decides later. Then say which programs
  stay at two, and what that costs.

Checks: 6 fired: 13 tools; `tee`, `expr` and `sort` do not build natively. 9 fired:
the times are single runs, so only the number of lowerings is exact.
