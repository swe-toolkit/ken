---
id: RT-NATIVE-BRACKET-ARM-BESIDE-A-LOOP
title: "native-build refuses host_bind (match c { A ↦ open a resource, then settle its result; B ↦ a recursive I/O function }) next with E0079, though each arm builds alone: read one file, or walk over the operands"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM]
blocks: []
github: null
origin: "language-implementer evt_58m1vcbsywxnp, cause 2; the Architect's ruling evt_75vcqmk57aw1y sends it here. Steward-framed 2026-12-27. L1b."
---

# One arm opens a resource, the other calls a recursive function

## Objective

A program binds the result of a match. One arm opens a resource and then reads the
bracket's result; another calls a recursive function that performs I/O. It builds
natively and equals `ken run`.

## Fixed inputs (measured by language-implementer on `aa50f03a8`)

Programs, logs and the runner `cmp.sh` are in `/workspaces/ken/tmp/language-arm/`.

| Program | The arm with the bracket | Native | Both guards off |
|---|---|---|---|
| `step_opens`, `step_then_opens` | `then_z (withBuffer …)`: a bind follows; the second writes first | E0079 | builds, equal |
| `f_br-noclos`, `e_br-bare`, `e_br-lam` | a bind follows | E0079 | builds, equal |
| `br_bare`, `f_bd-both`, `e_bd-both3` | `withBuffer …` alone | E0079 | E0079, `checked_bracket_marker_wrong_route` |

- **The guards** are in `crates/ken-elaborator/src/erasure.rs`:
  `reaches_bracket_node` over the whole scrutinee of the bind, and the exclusion of
  a bracket in the step arm.
- **Not tried:** `ends_in_a_release` as the test that tells the two kinds apart. Its
  description fits the second kind.
- **The second kind is not this package.** Its text is the one of
  RT-NATIVE-RECURSIVE-ANSWER-ENDS-IN-BRACKET, whose AC-0 asks about it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the condition that admits an arm whose bracket
is followed by its own bind and declines a bare one, and what each guard still
protects. Then the repair.

## Acceptance

- **AC-1.** The five programs of the first two rows build and equal `ken run`,
  output and exit code, with 0, 1 and 3 operands.
- **AC-2.** The buffer is released before the outer continuation runs, and an arm
  that is not chosen opens nothing: a row for each. A bracket whose body fails has a
  row too.
- **AC-3.** The bare kind still refuses at compile time. The rows of
  `RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE` do not move.
- **Mutation.** The old guards back turn AC-1 red with E0079. CI is green.

## Stop

- The outer continuation would be copied into each arm.
- A bracket's release would run at another time than under `ken run`.

Checks: 9 fired: the bracket's own continuation was varied alone, and it decides
between the two kinds. 7 fired: the programs were built with the guards off, not
with the condition that AC-0 has to find.
