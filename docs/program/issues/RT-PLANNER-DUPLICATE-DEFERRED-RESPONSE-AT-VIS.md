---
id: RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS
title: "supervisor refuses after brackets.rs:478 because the planner records two Deferred response rows at one source Vis and lowering of StaticOriginId(3279) in FuncId 353 cannot choose. Make the planner emit at most one Deferred row per Vis"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY]
blocks: [RT-NATIVE-PENDING-VIS-WORKER-CAPSULE]
github: null
origin: "Architect ruling evt_1cvh5z46h86vk (N0003) on DEAD-CLOSURE WIP a00a8c197; Steward scope ruling evt_7xj9j5ejt5a5q cut it as a follow-on. Steward-framed 2026-12-21."
---

# One Deferred response row per source Vis

## Objective

supervisor passes the duplicate-row refusal N0003. Rescoped 2026-12-22 after
the hard stop `evt_4s6xtq3me1efz`: reaching `close` and the native comparison
move to `RT-NATIVE-PENDING-VIS-WORKER-CAPSULE`.

## Settled inputs (WIP `a00a8c197`, base `b2c03a146`, Architect `evt_1cvh5z46h86vk`)

- `deferred_response_at_vis` (planning/static_transition/responses.rs:5588)
  reads only `self.static_response_deferred`.
- That table is written only in planning (responses.rs:4265 and :4301).
  Lowering reads it (core.rs:3257, effects.rs:4355; callers core.rs:7998,
  :20102) and never writes it. All of `planning/` is base-identical at the
  WIP, so the refusal is independent of worker order and of DEAD-CLOSURE.
- The refusal: lowering StaticOriginId(3279) in FuncId 353 sees two
  Deferred rows at one Vis.

Treat anchors as perishable; reproduce the N0003 refusal on the landed
DEAD-CLOSURE base first.

## Acceptance

- **AC-0 (Architect).** Names why the two writers produce two rows at one
  Vis and which row is the response, from the measured pair.
- **AC-1.** supervisor no longer refuses at the duplicate row, and
  `supervisor_refusal_moves_past_producer_alternative_sets` expects the next
  refusal, which names the missing worker capsule layout. Reverting the edit
  turns it red. The handoff gives the seven merged rows with their sums:
  captures 2,479, inputs 1,876.
- **AC-2.** Reverting the planner edit reproduces N0003 by name;
  bracket_rows and one_specialization stay green; CI green with read-set
  rows.

## Stop

Hand back if one Vis legitimately needs two Deferred responses (a contract
change). A new first refusal after N0003 is a hard stop on this WP's §1a.
