---
id: RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS
title: "supervisor refuses after brackets.rs:478 because the planner records two Deferred response rows at one source Vis and lowering of StaticOriginId(3279) in FuncId 353 cannot choose. Make the planner emit at most one Deferred row per Vis so supervisor reaches close"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_1cvh5z46h86vk (N0003) on DEAD-CLOSURE WIP a00a8c197; Steward scope ruling evt_7xj9j5ejt5a5q cut it as a follow-on. Steward-framed 2026-12-21."
---

# One Deferred response row per source Vis

## Objective

supervisor passes N0003, reaches `close` (9 keys) and runs natively with
output equal to the interpreter's.

## Settled inputs (WIP `a00a8c197`, base `b2c03a146`, Architect `evt_1cvh5z46h86vk`)

- `deferred_response_at_vis` (planning/static_transition/responses.rs:5588)
  reads only `self.static_response_deferred`.
- That table is written only in planning (responses.rs:4265 and :4301).
  Lowering reads it (core.rs:3257, effects.rs:4355; callers core.rs:7998,
  :20102) and never writes it. All of `planning/` is base-identical at the
  WIP, so the refusal is independent of worker order and of DEAD-CLOSURE.
- The refusal: lowering StaticOriginId(3279) in FuncId 353 sees two
  Deferred rows at one Vis.
- Unmeasured until this lands: supervisor's per-worker LIVE/dead table
  (CA(14)/F82 dead, CA(101)/F169 live). This WP captures it.

Treat anchors as perishable; reproduce the N0003 refusal on the landed
DEAD-CLOSURE base first.

## Acceptance

- **AC-0 (Architect).** Names why the two writers produce two rows at one
  Vis and which row is the response, from the measured pair.
- **AC-1.** supervisor reaches `close` and a native row asserts
  `assert_native_matches_interpreter`; the per-worker table is recorded in
  the handoff. It reddens on the base with N0003.
- **AC-2.** Reverting the planner edit reproduces N0003 by name;
  bracket_rows and one_specialization stay green; CI green with read-set
  rows.

## Stop

Hand back if one Vis legitimately needs two Deferred responses (a contract
change). A new first refusal after N0003 is a hard stop on this WP's §1a.
