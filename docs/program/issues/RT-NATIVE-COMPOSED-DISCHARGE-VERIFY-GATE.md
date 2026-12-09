---
id: RT-NATIVE-COMPOSED-DISCHARGE-VERIFY-GATE
title: "Native lowering may push a composed-discharge claim in a declare_in_func pass that never runs verify_recorded_composed_discharges, and two readers trust pending claims before verification. Admit the push only in verifying passes"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH]
blocks: []
github: null
origin: "Architect scope carry evt_5g6r0rwchjttg (2026-12-08): pre-existing gap on main, same shape as the NESTED K-transfer admission repair (evt_pamt0bsjpja, 992cec74f)."
---

# Composed-discharge claims are admitted only where they are verified

## Objective

A composed-discharge claim can be recorded only in a function-lowering
pass that verifies recorded composed discharges before the function is
published. In any other pass the push refuses, so an unverified claim can
never clear a residual edge or mark a continuation candidate consumed in
a published function.

## Fixed inputs (measured at `992cec74f`, the NESTED respin)

- **The push.** `core.rs` 15733 pushes onto
  `function_local.pending_composed_discharges`.
- **The pre-verification readers.** Residual clearing at `core.rs` 13311,
  whose comment at 13298-13308 argues soundness from verification running
  before publication; and `continuation_candidate_is_consumed` at
  `core.rs` 9354/9372.
- **The verifying passes.** `verify_recorded_composed_discharges` is
  called at `units.rs` 7954, 8639 and 12170. The Architect counted six
  `declare_in_func` passes, three of which never verify
  (`stage_static_response_owner_bodies`, `stage_continuation_bodies`,
  `define_transfer_helper_bodies`). A grep at `992cec74f` finds seven
  `helpers.declare_in_func` sites in `units.rs` (5586, 6834, 7532, 8234,
  8944, 11400, 11502); classify all seven.
- **The precedent.** NESTED added the default-false
  `FunctionLocalRefs::verifies_k_transfers` (`mod.rs` 1616), set true
  only beside verifying passes, and refuses the K-transfer push at
  `calls.rs` 1505 when it is false.
- **The ruling.** Architect `evt_5g6r0rwchjttg`: preferably generalize
  `verifies_k_transfers` into one `verifies_recorded_discharges` flag
  that guards both pushes; a separate `verifies_composed_discharges` flag
  is the acceptable alternative.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

`crates/ken-runtime/src/cranelift_backend/lowering/` (`mod.rs`,
`core.rs`, `units.rs`, `calls.rs` and the `core/tests` constructors of
`FunctionLocalRefs`). The verification routine itself and the residual
semantics do not change.

## Deliverable

Branch from the NESTED landing on main. Set the admission flag true only
at the `declare_in_func` sites whose pass calls
`verify_recorded_composed_discharges` before publication. Refuse at the
15733 push when it is false, with a planner error naming the pass class.
If the flag is generalized, the K-transfer refusal at `calls.rs` 1505
reads the same predicate and its behaviour is unchanged.

## Acceptance

- **A1.** The NESTED A1 named rows and the existing composed-discharge
  rows stay green at the exact tip (name the test binaries).
- **A2, the mutation.** Remove the new refusal and drive a composed
  claim through a non-verifying pass, observing it reach a published
  function; restore and observe the refusal. If no non-verifying pass can
  reach the push, show that by name for each such site and pin it with a
  test that fails if a non-verifying pass records a claim.
- **A3.** If the flag is generalized, the NESTED A6 mutation still
  reddens against the K-transfer push.

## Stop condition

A verifying pass that publishes before it verifies, or a native client
row that needs a composed claim from a non-verifying pass. Either one
means the repair boundary is wrong; hand back to the Architect.
