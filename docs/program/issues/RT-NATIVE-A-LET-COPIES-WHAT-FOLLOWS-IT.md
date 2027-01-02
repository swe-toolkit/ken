---
id: RT-NATIVE-A-LET-COPIES-WHAT-FOLLOWS-IT
title: "In a fold over a container, each let whose value is a match writes the rest of the arm once for each end of that match, so four of them make a program ten times larger"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-A-CHILD-NOBODY-READS-IS-COMPUTED, RT-NATIVE-A-LET-WITH-VARIABLE-ENDS-COPIES-WHAT-FOLLOWS]
github: null
origin: "verify-implementer evt_5hpar4pkz3vmk, 2027-01-02, found beside RT-NATIVE-A-CHILD-NOBODY-READS-IS-COMPUTED; older than it. Ruled evt_5fnc5k2c29jzx, Steward-framed the same day."
---

# What follows a `let` is compiled once

## Objective

A match that gives the value of a `let` joins before the body of the `let`. A program
grows by a constant with each such `let`.

## Fixed inputs

- **Measured** in a fold over a container, each `let` a match with a match in its
  test and a recursive result in one arm, size of the program:

| Number of `let`s | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| today | 70 | 108 | 237 | 687 KB |
| the same value as the operand of an addition | 60 | 66 | 71 | 76 KB |

- **The place:** the source machine pushes the body of the `let` and goes on into the
  match, so each end gets the body (`prepare_source_machine_eval`,
  `crates/ken-runtime/src/cranelift_backend/lowering/source.rs`). The ordinary route
  lowers the value first and joins.
- **A function cannot join,** since no word can carry it.
- **Programs:** `/workspaces/ken/tmp/unread/p/x_*.ken` and
  `/workspaces/ken/.scratch/arch-letjoin/p/`.

## Acceptance

- **AC-0 (Architect): ruled** in `evt_5fnc5k2c29jzx`, with two cuts of which values
  may join. The wider one holds if no older program is newly refused.
- **AC-1.** With four such `let`s the object is less than twice the one with one, and
  the answers equal `ken run`.
- **AC-2.** The order of faults stays. A `let` whose match answers a function or a
  host computation builds as today, with today's object.
- **AC-3.** The older programs: none newly refused, none that ends differently. Each
  one that grows by more than a fifth is named.
- **Mutations:** never join turns AC-1 red, always join turns AC-2 red. CI is green.

## Stop

- The narrower cut refuses an older program too.
- Random folds still grow by more than a constant for each such `let`.

Checks: 4 fired: both rows of the table were measured with the compiler of main. 6
fired: measured for folds that answer numbers.
