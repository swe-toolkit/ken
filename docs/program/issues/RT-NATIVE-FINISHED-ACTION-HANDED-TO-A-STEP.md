---
id: RT-NATIVE-FINISHED-ACTION-HANDED-TO-A-STEP
title: "A loop hands its step function an action that only answers a value (host_pure), the step performs it, and the native program ends with a trap"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_5rvv9bdbghy5r, 2027-01-02, hunt on UNION-93. Steward-framed the same day. The defect is older than UNION-50."
---

# A finished action in an argument

## Objective

A program that hands `host_pure e` to a function parameter that performs it either
builds and equals `ken run`, or is refused by name. It never traps.

## Fixed inputs

- **The program,** `trap.ken`, does nothing but count:
  `loop (n) (a) (step : Int → Act → Act)` performs `step a (ret 4)` in each turn, and
  `step` performs the action that it gets. `ken run` ends with 21, 25, 29 and 33 for
  0 to 3 operands. The native program ends with 1 from the first turn on, "malformed
  borrowed process input". Seen again here on two newer compilers.
- **Three more programs trap alike:** the action is chosen by a match, the step ends
  the loop, or the action answers `Unit`. Three controls are right.
- **The same action with a write in it is refused** (E0079,
  `refuse_performing_argument` in `erasure.rs`). By reading, `host_pure` passes there
  as a plain constructor.
- **Programs with a script:**
  `/workspaces/ken/tmp/adversary-scratch/finished-action-handed-to-a-function-parameter/`.
  Copy them before running them.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the value is misread, traced and not only
  read; and which of the two it shall be: built, or refused by name. Building is
  preferred if the function that performs can take the answer as it stands.
- **AC-1.** The four programs build and equal `ken run` for 0 to 3 operands, or are
  refused with a text that names the argument. The three controls stay as they are.
- **AC-2.** `host_pure (f x)` with a division by zero in `f`: the fault comes where
  `ken run` has it, also when the step ignores the action.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- A program that builds today and is right would be refused.

Checks: 4 fired: `trap.ken` was built here with two compilers and traps with both. 6
fired: the Adversary ran eight programs with four operand lists each.
