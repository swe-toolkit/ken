---
id: RT-NATIVE-LIST-TAIL-OF-TWO-CONSTANTS
title: "Ordinary code: a list whose tail is chosen between Nil and a constant list is refused with N0003 when a host step before it answers with a constant in one arm and a computed number in the other"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-REBUILT-VALUE-AFTER-A-BRACKET-TRAPS]
blocks: []
github: null
origin: "adversary evt_5j0dkb1r38fve on da3ea6a73. Steward-framed 2026-12-27."
---

# A list may end in one of two constant tails

## Objective

The program below builds natively and answers as `ken run` does.

## Fixed inputs

Repro: `/workspaces/ken/tmp/adversary-scratch/list-tail-of-two-constants/run.sh
KEN LIBKEN_RUNTIME_SUPPORT_A`. The Steward ran it on `69039e4e6` with the same
result as the adversary on `da3ea6a73`.

| Program | `ken run` | `native-build` |
|---|---|---|
| `refused.ken`, 23 lines | `a` exits 1, `ab` exits 8 | N0003 |
| `control-one-tail.ken`: both tails are `Nil` | runs | builds |
| `control-no-constant-answer.ken`: a computed number in both arms | runs | builds |

- **The refusal:** "Constructor: child 1 is held with a ActivationOwned referent
  lifetime and can be owned by InvocationArena, which its own producer occurrence's
  ownership record did not plan for that position (planned ActivationOwned over
  [NoReferent, PersistentStore])". It is raised in `lowering/aggregates.rs`, near
  line 1492, by the containment check of `reconcile_source_aggregate`.
- **Not known:** why the plan and the lowering disagree about the owner. Smaller
  programs with the same parts build.
- `RT-NATIVE-SCALAR-JOIN-REFERENT-OWNERS` (landed) repaired the same check for
  another owner and position. Its ruling keeps the check as it is.

If a fixed input is false on the landed base, stop and report the mismatch.

**On main of 2026-12-30 the program builds** and answers as `ken run` does
(runtime-implementer, thread `thr_7xt39m69sbk8p`). What is left is AC-1: the rows.
They come with `RT-NATIVE-REBUILT-VALUE-AFTER-A-BRACKET-TRAPS`, and this file closes
with it.

## Acceptance

- **AC-0.** Name the owner that the plan leaves out, and where the arena value
  comes from, with a smaller program if there is one. Post it with the repair you
  propose; the Architect rules on it.
- **AC-1.** The program and both controls are rows, `ken run` against native, for
  one and two octets of input.
- **AC-2.** The repair taken out reddens the first row and neither control. The
  containment check itself is unchanged.
- **AC-3.** CI is green.

## Stop

- The cause is a value that really outlives its owner. Then the refusal is right
  and the plan must copy the value: report it before writing that.

Checks: 3 fired: no open package names this owner and position. 8 fired: both
controls build, so the row separates the two parts that are needed together.
