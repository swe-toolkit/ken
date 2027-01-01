---
id: LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION
title: "A recursive function whose answer is a function is refused natively, though the same function with its arguments written as parameters builds: sort and factor stop there"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LANG-NATIVE-MATCH-IN-AN-ARM-THAT-ANSWERS-A-FUNCTION]
github: null
origin: "Research evt_69fc68p4z8pgr, 2026-12-31, asked by the Steward why dd and sort do not build natively, for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1."
---

# A recursion that ends in a function

## Objective

`values_leq` in `examples/sort`, a recursive function that answers a function of
two arguments, builds natively and equals `ken run`.

## Fixed inputs

- **Small programs** in `/workspaces/ken/tmp/research-ddsort.4Anf/p/`:
  `r_answers` is refused with N0003, "closure expects 1 args but call provides
  3"; `r_eta`, with the arguments as parameters, builds. `r_given`,
  `r_given_eta`, `r_lam` and `r_norec` are the near forms.
- **In `sort`** the refusal reads N0001, "Call: callee is not a closure";
  `s_values` shows it in 4 s.
- **The order of faults:** what such a function computes before it answers
  happens when it gets its first arguments, also if the answer is never called
  (`LANG-NATIVE-LIBRARY-FUNCTION-COMPUTES-BETWEEN-ITS-ARGUMENTS`,
  `LANG-NATIVE-CHOSEN-FUNCTION-LOSES-ITS-FAULT`). So the arguments may be
  written as parameters only if nothing that can fault stands in front of the
  answer.
- **`factor` stops here too** (`factor_fuel`), behind
  `LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE`, and so do its sentinels
  `r1_arrow` and `r3_lambda`. The Architect's programs without a dependent type are
  in `/workspaces/ken/tmp/stw-answers-function/`: `b_fn` and `b_fn2` are refused with
  N0001, `b_pf`, whose argument is a proof, with E0079.
- **`sort` has a second refusal,** the form of
  `LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION`, also in `read_inputs`, which
  performs.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The rule, and what stays refused.
- **AC-1.** `r_answers`, `s_values`, `b_fn`, `b_fn2` and `b_pf` build and equal
  `ken run`. The sentinels `r1_arrow` and `r3_lambda` go, or move to the next
  refusal, which is quoted.
- **AC-2.** A form that divides in front of its answer keeps its fault: built
  and right, or refused. It is never lost.
- **AC-3.** `factor` and `sort` are built once each, with a limit of 20 minutes
  and 8 GB: each equals `ken run`, or its next refusal is quoted.
- **Mutation.** Without the repair AC-1 is red; without the condition on faults
  AC-2 is red. CI is green.

## Stop

- A program that builds today is refused.

Checks: 7 fired: Research built `s_values` again with the arguments as
parameters, and that refusal was gone. 4 fired: both small programs were run by
Research.
