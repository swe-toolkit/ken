---
id: LANG-NATIVE-REFINED-CALL-IN-CONSTRUCTOR-SHARED
title: "A native build still doubles the work per level when the repeated call sits in a constructor and carries a premise that fits only by unfolding a recursive function"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-NODES-DOUBLE-PER-CONNECTION, LANG-NATIVE-ERASURE-RECURSIVE-PREMISE]
blocks: []
github: null
origin: "Adversary evt_4wz1s8h7aq9zk section 2, on 9f4adcd8f. L1b (operator 2026-11-27). Steward-framed 2026-12-23."
---

# A refined call inside a constructor is evaluated once

## Objective

In a native build, a recursive call that is a constructor's field runs once
per level, also when its proof argument fits only after a recursive function
unfolds.

## Fixed inputs (main `9f4adcd8f`)

- **The program** is `ref_box2.ken` in
  `/workspaces/ken/tmp/kept-let-bracket/`; `depth.sh` there runs it. Its loop is
  `kb (MkBx (s m (Suc k) p) MkUnit)`, with `p : Holds (small k)` and `small`
  recursive. On the 65,536-node profile it succeeds natively at depth 14 and
  exits 1 at 15. `ken run` completes 18.
- **Controls** that pass at 18: the call without the constructor
  (`ref_plain2`), in a Sigma pair (`ref_pair2`), and with a premise that fits
  without unfolding (`ref_box`). `Some Nat` in place of `MkBx` fails too
  (`ref_opt2`).
- **Cause, from the Adversary's test.** `StrictHead::field`
  (`omega_erasure.rs`) infers the field's type with `self.env`, where
  recursive functions do not unfold. The premise does not type there, so the
  field is returned unbound and copied. With `self.checked` at that one call,
  both programs pass at 18. No test suite was run with that change.
- The old compiler has the same limit. This is not a regression.

## Deliverable

The repair, with every other `self.env` type query in that file read for the
same gap and listed in the handoff.

## Acceptance

- **AC-1.** `ref_box2` and `ref_opt2` equal the interpreter at depths 0, 1 and
  18. Both fail at 18 on the base.
- **AC-2.** `rt_native_repeated_call_sharing` and `rt_native_refined_premise`
  stay green. Reverting the repair reddens AC-1. CI is green.

## Stop

- The checked environment makes the normalizer unfold a recursive definition
  that it leaves folded today: take it to the Architect.

Checks: 9 fired: the constructor and the unfolding premise were varied
separately, and only both together fail.
