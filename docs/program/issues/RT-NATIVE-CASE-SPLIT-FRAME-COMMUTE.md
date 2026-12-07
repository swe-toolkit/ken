---
id: RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE
title: "b2 and b1t still refuse E0079 performed_call_scrutinee_not_direct: their recursive calls sit in the arms of a pure case split under a following frame. Admit a static non-bracket Vis arm in PerformedScrutinee::direct so the split lowers with the following frame joined once after it"
status: ready
owner: verify
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY, RT-NATIVE-RECURSIVE-MARKER-TWO-ARM]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect SELF-RECURSIVE AC-0 (evt_7w7hhbcefn17z) sections 2 and 6, layer A. Steward recut evt_1napc70dcdwaw. AC-0 ruling evt_1c2jvbhnz24zn adopted evt_akntdj1csq9f."
---

# A following frame commutes into a recursive case split

## Objective

b2 and b1t pass erasure. The following frame is joined once after the
case split (`Let(case split, K)`), not copied into the arms: zero copies
of K.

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

- **AC-0 (D0, Architect).** Ruled `evt_1c2jvbhnz24zn`, adopted
  `evt_akntdj1csq9f`. The deliverable is the one-predicate change in
  erasure.rs `PerformedScrutinee::direct`, form cand2 verbatim: the
  non-computational branch admits a static Vis arm whose operation is not
  a bracket node.
- **AC-1.** b2 and b1t reach N0001 StaticBracketResponsePlane ("a K
  capture has no closed static source coordinate"). The b1, m5 and f17
  controls keep build 0 with interpreter parity. Removing `&& !static_vis`
  returns b2 to E0079 performed_call_scrutinee_not_direct.
- **AC-2.** Touched targets pass by name; Full CI green.
- **Struck.** line_service is not a witness. It passes erasure once
  BRACKET-BIND lands; its next wall (ClosureArgument) is outside this WP.
- **Residual.** The bracket-node exclusion has no row behind it; it is a
  fail-closed guard. Record it in the handoff.
- **Base.** Branch from the landed BRACKET-BIND SHA.

## Stop conditions

- The commute needs a kernel, surface or runtime representation change.
