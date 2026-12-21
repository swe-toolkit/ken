---
id: RT-NATIVE-STAGED-RESULT-NON-STAGED-WORKER-REALIZATION
title: "line_service refuses after brackets.rs:478 because a generated-Result context's call to a capturing-worker callee is never grounded: workers are not staged result bodies, so staged_unit finds nothing. Give that call a realization fact so the returned word is grounded and line_service reaches close"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_1cvh5z46h86vk (N0004) on DEAD-CLOSURE WIP a00a8c197; Steward scope ruling evt_7xj9j5ejt5a5q cut it as a follow-on. Steward-framed 2026-12-21."
---

# Realization fact for a non-staged worker callee

## Objective

line_service passes N0004, reaches `close` (22 keys) and runs natively
with output equal to the interpreter's.

## Settled inputs (WIP `a00a8c197`, base `b2c03a146`, Architect `evt_1cvh5z46h86vk`)

- `close_and_define_staged_result_bodies` (units.rs:14512) grounds a call's
  result word only when `staged_unit(&staged, target)` finds the callee and
  its realization is in the fixed point.
- Only `Response` (units.rs:7425), `Continuation` (:8126) and `Context`
  (:8988) are staged. A capturing worker never is, in any lowering order.
- For contexts CC(4)..CC(14) (FuncIds 211..221), the call to the worker gets
  `staged_unit = None` with `realization_required = false`: the worker has
  no `result_contract` (calls.rs:3206). The returned v737 is that call's
  word and is never grounded. A response owner requires the context's
  realization (units.rs:7163), so the graph does not close.
- line_service per-worker table, measured: 22 live, 11 dead.

Treat anchors as perishable; reproduce the N0004 refusal on the landed
DEAD-CLOSURE base first.

## Acceptance

- **AC-0 (Architect).** Names the realization fact a non-staged,
  generated-Result worker callee contributes, and where it enters the
  fixed point. No new primitive or kernel change.
- **AC-1.** line_service reaches `close` and a native row asserts
  `assert_native_matches_interpreter`. It reddens on the base with N0004.
- **AC-2.** Removing the new fact reproduces N0004 by name; bracket_rows and
  one_specialization stay green; CI green with read-set rows.

## Stop

Hand back if the route needs workers staged as result bodies wholesale, a
new primitive, or a settlement-contract change. A new first refusal after
N0004 is a hard stop on this WP's §1a.
