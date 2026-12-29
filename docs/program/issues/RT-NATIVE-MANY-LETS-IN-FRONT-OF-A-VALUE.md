---
id: RT-NATIVE-MANY-LETS-IN-FRONT-OF-A-VALUE
title: "A native build refuses a function with more than 64 names in front of its value"
status: merged
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: [LANG-NATIVE-LETS-THAT-USE-EACH-OTHER]
github: null
origin: "Architect evt_6e070se3q4rbg, section 5; repeated by the Steward on UNION-36's compiler, who framed it 2026-12-28."
---

# Seventy names are not a deep chain

## Objective

A function that names any number of values with `let` before its answer builds
natively.

## Fixed inputs

- **`plet70.ken`,** 70 plain `let`s that are each used again: refused after 29 s
  with N0002, "value-flow producer chain is deeper than the walk admits".
  `plet50.ken` builds in 11 s. Both are in
  `/workspaces/ken/tmp/stw-ctorfind.0Gwf/`.
- **Why:** the planner counts each `let` on the way to a value as one step and allows
  64 (`MAX_PRODUCER_DEPTH` in `abi.rs`). For a `let` it only goes on to the body.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Rows with 70 and with 200 `let`s build and equal `ken run`.
- **AC-2.** The limit stays for the steps that it is meant for: a row or a unit test
  shows a chain of another kind that is still refused at the limit.
- **AC-3.** The build time for 100, 200 and 300 `let`s is stated, without the time of
  the check. It must not grow faster than the square of their number.
- **Mutation.** A `let` that counts as a step turns AC-1 red. CI is green.

## Stop

- The walk needs the count to end at all.

Checks: 4 fired: both programs were built with the compiler of UNION-36.
