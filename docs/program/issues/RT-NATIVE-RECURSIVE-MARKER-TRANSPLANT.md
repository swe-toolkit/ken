---
id: RT-NATIVE-RECURSIVE-MARKER-TRANSPLANT
title: "Past the template ledger, supervisor and line_service refuse because a pending checked recursive-invocation marker is consumed by a different callee. Consume it at the call it belongs to"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER]
blocks: [RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES]
github: null
origin: "Architect ruling evt_75y0h9et0thff on RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER cb319bc1c (implementer evidence evt_t0hxsn35ad3s, thr_5nf05b1bv7cyb). Own hard-stop chain, starting at 0. Steward-framed, 2026-12-14."
---

# Consume a pending recursive marker at its own call

## Objective

supervisor and line_service get past the transplant refusal. Each
then stops at the next wall, a missing native conversion primitive.

## Settled inputs (LEDGER candidate `cb319bc1c`)

- **The wall.** `error[N0003] ... OrientedSubcontinuationPlanV1:
  recursive invocation marker was transplanted to another callee`,
  raised by `consume_checked_recursive_invocation_call` in
  `define_unit_bodies`, before contexts are staged (core.rs:3364-3375).
- **Population.**
  - supervisor: CA copy fn69, template 23 (callee `run_actions`),
    consumed by `list_append`.
  - line_service: Predeclared fn45, template 53 (callee `serve_loop`),
    consumed by `Nat mul`.
- **Pre-existing.** The refusal is already in `b4f669b59`, hidden
  behind the `open` refusal that LEDGER's Change 1 removes. It does not
  depend on LEDGER's Change K or Change 2.

## D0 (before AC-0)

For both instances, measure what sits between pending the template
23/53 marker and the consuming call. Is the consuming call
(`list_append`, `mul`) an argument of the recursive call, or a separate
call earlier in the same body? Report the answer per instance. The two
answers lead to different designs.

## D1 (before AC-1; AC-0 ruling evt_76enpz9bcrwwg)

The ruled design keys the pending marker on the `DeclarationRef`
occurrence of its own call. Instrumentation only: for each instance, log
`reference` at marker entry and at every consume call reached while the
marker is pending. The nested `list_append`/`mul` calls must show a
different reference, and the marked `run_actions`/`serve_loop` call the
same one. Stop if a nested call matches, or the marked call never does.

## Acceptance (narrowed by Architect evt_7aswf07awsc3v on the D1 stop)

- **AC-0 (Architect).** Ruled: `evt_76enpz9bcrwwg`, on D0 at
  `1e8b60bd6`. Edits as stated there.
- **D1.** Discharged by the instrumented run: 16 of 16 owners match,
  0 of 38 nested calls do.
- **AC-1.** The transplant refusal is gone on both rows. Each row's
  first refusal is now the measured N0001 `PrimitiveCall: primitive
  int_to_uint16_raw is not in the supported native set`.
- **AC-2e.** Delete the `pending.reference != reference` early return:
  both rows return to the exact N0003 "recursive invocation marker was
  transplanted to another callee" refusal.
- **AC-2f.** Record `reference: call_origin` instead of the callee
  child: both rows refuse with "recursive invocation marker was not
  consumed by its call".
- **Measure before re-pinning.** Report whether the N0001 is raised
  inside `define_unit_bodies` or after it, with the frame.
- **Re-pin.** Move the transplant-text pins at
  `cat_linux_abi_exit_supervisor.rs:397`,
  `cat_linux_abi_exit_network_service.rs:452` and
  `cat_rt_native_closure_argument_plan_ownership.rs:401` to the
  measured N0001 text, renaming `checked_marker_transplant_refusal` to
  say what it now pins.
- **AC-3.** CI is green.

LEDGER's AC-2b/2c/2d and the close pass move verbatim to
`RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES`, or to whichever WP first
reaches `close` after it.

## Stop conditions

- The first refusal after the fix is anything other than the measured
  N0001 on either row.
- A kernel, surface, catalog or example change is needed.
- The fix weakens the transplant check for a marker that really does
  reach another callee.
