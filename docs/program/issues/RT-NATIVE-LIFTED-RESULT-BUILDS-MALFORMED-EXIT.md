---
id: RT-NATIVE-LIFTED-RESULT-BUILDS-MALFORMED-EXIT
title: "A program that reads the recursive result of a value held inside a container builds natively and then stops with 'entrypoint returned a malformed ExitCode' for every input. ken run answers"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP]
blocks: []
github: null
origin: "verify-implementer evt_7qvshbzqft0w8 section 5, on main 35176fbb4; reproduced by the Steward on an earlier main, 2026-12-24."
---

# A live lifted result builds right, or is refused

## Objective

A recursive function over a data type nested in a container, such as a tree
whose children sit in a `Bag`, gives the same answer natively as in `ken run`.
Where the native lane cannot do it, the build says so.

## Fixed inputs

Programs: `/workspaces/ken/tmp/trap-r3in/`, and the two `x_` ones in
`/workspaces/ken/tmp/stw-lift.W0Yn/`.

| Program | `ken run`, 0 / 1 / 2 arguments | native |
|---|---|---|
| `v_leaf.ken` | 99 / 33 / 33 | builds; exits 1 each time, "entrypoint returned a malformed ExitCode" |
| `x_leaf_noih.ken`, the control | 99 / 33 / 33 | the same as `ken run` |
| `x_empty_ih.ken` | 99 / 33 / 33 | as `v_leaf` |

- `v_leaf` picks one of two `LiftLeaf` values with a run-time `Bool` and passes
  it to `liftSizeAcc`. Its arm `One x` reads the recursive result for `x`. The
  control differs in that arm only: it answers `acc`. No bag here holds an
  element, so the arm never runs.
- `x_empty_ih` picks a `LiftLeaf` or a node with an empty bag, and fails the same
  way. So the picked values do not matter; the arm does.
- A run-time `Bool` is not needed: `/workspaces/ken/.scratch/arch-trap/`'s `b_wrap`
  has an input match and one ordinary function, and fails the same way (Architect
  `evt_6d7hrfp05syts`). Its control is `b_wrapnoone`.
- The cause is not known.
- `r3in` is refused by name instead: `LiftedHostReentry`, "native lifted-host
  seating is not enabled". `r3empty` in the same folder must keep that refusal
  after TRAP lands.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- **AC-0, to the Architect before code.** Where the value of the wrong kind
  arises, and whether the repair is to support the shape or to refuse it with
  the `LiftedHostReentry` text. Support is wanted if it is one repair at the
  cause. If it needs the lifted-host seating as a whole, refuse here and say what
  the seating would take.
- Then the repair.

## Acceptance

- **AC-1.** `v_leaf` answers as `ken run` does, or is refused at build with a
  message that names the feature. It never builds and then stops.
- **AC-2.** A row with a non-empty bag, so that the lifted result is used and not
  only present, in both lanes or refused by name.
- **AC-3.** Every program in the folder that builds and answers rightly today
  still does. Mutation: undo the repair; the AC-1 row reddens. CI is green.

## Stop

- The repair turns a wrong exit into a wrong answer for any program there.

Checks: 4 fired: the three programs were run and built. 8 fired: the control
builds and answers, so the exit comes from the arm that reads the result.
