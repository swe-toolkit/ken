---
id: RT-NATIVE-UNCHECKED-STEP-BEFORE-TWO-CHECKS
title: "A regression of UNION-20: with a resource open, a program that writes once without looking at the answer, then checks two writes, then performs two more steps, is refused by native-build. It built before"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM]
blocks: []
github: null
origin: "Adversary evt_2g99pvp8qyms4, the hunt of 29b707f86; reproduced by the Steward 2026-12-27 on the compilers of UNION-19 and UNION-20. L1b (operator 2026-11-27)."
---

# An unchecked step before two checked ones

## Objective

The three refused programs below build natively and equal `ken run`, and every
program that built before UNION-20 or since still does.

## Fixed inputs

- **The refusal:** `N0003`, "StaticResponseDeferred: a context-transfer drive has no
  producer eliminator frames", at
  `crates/ken-runtime/src/cranelift_backend/lowering/core.rs:6887` of `29b707f86`.
- **Programs** in `/workspaces/ken/tmp/adversary-scratch/five-writes-in-a-bracket/`,
  each built with both compilers. Inside a bracket:

| Program | UNION-19 | UNION-20 |
|---|---|---|
| `refused.ken`: a write, two writes that are checked, two writes | equal | **refused** |
| `refused-two-steps-in-the-err-arm.ken` | equal | **refused** |
| `refused-in-a-directory.ken`: the same in `withDirectory` | equal | **refused** |
| `control-first-write-gone.ken` | refused, `Var: no runtime binding for index 1` | equal |
| `control-one-check-gone.ken`, `control-last-write-gone.ken`, `control-no-bracket.ken` | equal | equal |

- **The cause (Architect, `evt_j0z41j9tyaa8`):** since UNION-20 the last step
  belongs to the suffix of the step before it, so that step's planned resumption
  is `AtHandler` and no longer `Transfer`. `lower_construct`
  (`lowering/core.rs`) builds a step only for `Transfer` and drives it
  otherwise, but no eliminator is at hand there, so the drive is always refused.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (ruled, `evt_j0z41j9tyaa8`).** `lower_construct` builds every step that
  has a planned resumption, whichever kind it is. A trace confirms the cause
  first. A sweep of the 62 words of one to five steps, checked or not, compares
  both lanes; it is not committed. A program that builds and differs goes back to
  the Architect.
- **AC-1.** The seven programs equal `ken run`, as rows in
  `rt_native_same_operation_in_its_own_arm.rs`.
- **AC-2.** A row for each place of the unchecked step: before the first check,
  between the two, and after them, with one and with two steps at the end.
- **AC-3.** Mutation: a condition that asks for `Transfer` again turns `refused`
  red, and the suffix rule of UNION-19 turns `control-first-write-gone` red.
- **AC-4.** CI is green.

## Stop

- A program of the table builds and gives another answer than `ken run`.

Checks: 4 fired: `refused`, `control-first-write-gone` and `control-one-check-gone`
were built with both compilers and gave the answers of the table. 7 fired: the
control without the first write separates the old fault from the new one.
