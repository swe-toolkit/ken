---
id: RT-NATIVE-RECURSIVE-MARKER-TRANSPLANT
title: "Past the template ledger, supervisor and line_service refuse because a pending checked recursive-invocation marker is consumed by a different callee. Consume it at the call it belongs to, then pass close"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_75y0h9et0thff on RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER cb319bc1c (implementer evidence evt_t0hxsn35ad3s, thr_5nf05b1bv7cyb). Own hard-stop chain, starting at 0. Steward-framed, 2026-12-14."
---

# Consume a pending recursive marker at its own call

## Objective

supervisor and line_service get past the transplant refusal and pass
`close` with every planned context key consumed.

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

## Acceptance

- **AC-0 (Architect).** Rule the design on the measured D0.
- **AC-1.** The transplant refusal is gone on both rows, by the ruled
  design.
- **AC-2 (carried verbatim from LEDGER, Architect evt_75y0h9et0thff
  item 4).**
  - **AC-2b:** with close moved back to the old seat in
    `define_unit_bodies`, supervisor reports "9 planned templates
    absent".
  - **AC-2c:** with both record sites keyed on
    `GraftedSpineFunctionScope::Predeclared(defining_unit)`, supervisor
    fails with "recursive invocation occurrence marker was consumed
    twice" at the second context.
  - **AC-2d:** `D5CloseoutMutation::SuppressLedgerEntry` on one
    context's call makes `close` report a planned key absent.
  - **Plus:** supervisor reaches `close` and passes it with 9 context
    keys `(ContinuationContext(2..10), 24)` consumed, and line_service
    with 22.
- **AC-3.** CI is green.

## Stop conditions

- Another wall sits between the transplant fix and `close` on
  supervisor or line_service. Stop and report it. AC-2 is not dropped.
- A kernel, surface, catalog or example change is needed.
- The fix weakens the transplant check for a marker that really does
  reach another callee.
