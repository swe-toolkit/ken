---
id: RT-NATIVE-KEPT-FUNCTION-FOLD-OF-TWO-PARAMETERS
title: "native-build writes a chain of functions out for nothing when each folds a value made from two parameters and one of them is a constant; a chain of six links takes 45 s or does not end"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-KEPT-FUNCTION-WITH-A-RUN-TIME-MATCH]
blocks: [RT-NATIVE-KEPT-FUNCTION-ANSWER-FIELD-DECIDED-BY-A-FIELD]
github: null
origin: "Architect evt_zph5rn4865kt, in the review of the package it depends on. L1. Steward-framed 2026-12-27."
---

# A fold over a value made from two parameters

## Objective

A chain of functions that fold a value made from two parameters builds in the time
and size that it had before functions were kept, whichever parameter is a constant.

## Fixed inputs (candidate `54853ec3e`)

`mfN` is a chain of N links over `tips (rose m (depth n))`, called with a constant
`m`. In `msN` a flag chooses the tree. Processor time and object size:

| Program | UNION-25 | UNION-28 | Candidate |
|---|---|---|---|
| `mf4` | 4.0 s, 1.5 MB | 17.9 s, 3.3 MB | 4.6 s, 2.7 MB |
| `mf6` | 4.0 s, 1.6 MB | not ended after 110 s | 44.6 s, 8.7 MB |
| `mf8` | 4.4 s, 1.6 MB | not ended after 40 s | 2.3 s, 1.0 MB |
| `ms6` | 4.1 s, 1.6 MB | not ended after 110 s | not ended after 110 s |

- **Cause:** the rule counts such a fold once for each of its two parameters. A
  constant for one lowers the sum from 2 to 1, though the fold is still there. So
  the call is written out, and where each link calls the next twice, the code
  doubles with every link.
- `mf8` looks fine only because it runs out of steps and is kept.
- Every program that built gives the answers of `ken run`.
- Programs: `/workspaces/ken/.scratch/arch-rtm/w/`: `gen_m.py`, `mf*.ken`,
  `mg*.ken`, `ms*.ken`, and `./cu.sh bin9|u25|u28 NAME`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The rule. The likely one: record a need for the
  set of parameters that a match looks at, and take the constant ones out of each
  set before comparing. To settle: two folds over the same set of which a constant
  decides only one.
- **AC-1.** Rows for `mf4`, `mf6` and `ms6`: they build within the time limit of the
  file, keep the chain's functions, and equal `ken run`.
- **AC-2.** The rows of `rt_native_pure_function_compiled_once` stay as they are,
  apart from `litfold`, where `f0` is kept as well. No example loses a function.
- **Mutation.** Counting each parameter alone turns AC-1 red. CI is green.
- The comment in `kept_functions.rs` that names `needs_a_form` goes.

## Stop

- The repair only lowers the step limit.

Checks: 7 fired: `ms6` and `mf6` differ in what chooses the tree, and both are rows.
8 fired: `mf8` is left out of the rows, because the step limit hides the fault there.
