---
id: RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE
title: "line_service still refuses E0079 performed_call_scrutinee_not_direct once direct recursive spines lower: its recursive calls sit in the arms of a pure case split (match r { Ok -> run_actions; Err -> run_actions }) under a following frame. Commute the following frame into the arms so each becomes a direct recursive scrutinee"
status: ready
owner: verify
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY, RT-NATIVE-RECURSIVE-MARKER-TWO-ARM]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect SELF-RECURSIVE AC-0 (evt_7w7hhbcefn17z) sections 2 and 6, layer A. Steward recut evt_1napc70dcdwaw."
---

# A following frame commutes into a recursive case split

## Objective

The b2 fixture and line_service's `run_actions` scrutinee pass erasure:
each arm of the case split carries the following frame and lowers as a
direct recursive bind.

## Settled inputs (main `82739fc79`; anchors re-checked at release)

- **The shape.** D0 trace of line_service's refused scrutinee: `Match {
  scrutinee: Var(0), cases: [Err ↦ CheckedRecursiveInvocation(run_actions
  …), Ok ↦ CheckedRecursiveInvocation(run_actions …)] }`, from
  `host_bind (readiness_register …) (λr. match r {…})` inside the
  `with_socket_accept` body. b2 (withBuffer, thaw, two-arm `nest m`)
  traces the same split.
- **Duplication.** Commuting duplicates the continuation per arm, which
  may hold a recursive marker; the marker WP lands first.

## Acceptance

- **AC-0 (D0, Architect).** Rule the commute, its duplication bound, and
  line_service's first error with it in place. If line_service then stops
  only at the bracket K-capture producer, say so.
- **AC-1.** b2 passes erasure and reaches its next measured line, named
  by AC-0. A mutation reverting the commute returns b2 to E0079.
- **AC-2.** The host_bind corpus identity sweep shows base-building
  artifacts unchanged; touched targets pass by name; Full CI green.

## Stop conditions

- The commute needs a kernel, surface or runtime representation change.
