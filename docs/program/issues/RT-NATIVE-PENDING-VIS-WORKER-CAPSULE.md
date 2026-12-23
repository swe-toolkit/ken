---
id: RT-NATIVE-PENDING-VIS-WORKER-CAPSULE
title: "supervisor's native build stops because lowering refuses every pending-Vis K whose closure is a capturing worker. The planner already lays its words out. Replace the refusal with a check of the worker and of every word"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS, RT-NATIVE-STAGED-RESULT-NON-STAGED-WORKER-REALIZATION]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Hard stop evt_4s6xtq3me1efz on RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS; Architect evt_1xff91zarpgm9 names it a separate defect; Steward split 2026-12-22. Steward-framed 2026-12-22."
---

# The pending-Vis frame carries a capturing worker's words

## Objective

`examples/supervisor` builds natively past "the pending-Vis frame has no
worker capsule layout", reaches `close`, and runs with output equal to the
interpreter's.

**AC-0 is ruled** (`evt_6qdnv3nkv5z22`): no layout has to be planned. The K's
continuation key owns it, and the frame and the resume side already follow it.
The refusal becomes an identity check over the worker and every word. The
ruling holds the edit, the rows and the mutations, and it wins over the text
below where they differ.

## Fixed inputs (WIP `325417746` on `c4ab47dc3`)

- The refusal is one site, `record_pending_vis_construct`
  (`crates/ken-runtime/src/cranelift_backend/lowering/mod.rs:8830`). It fires
  when the K of a planned pending-Vis member is a lexical closure whose
  `worker` is `Some`. The Architect put it there in `evt_182n74qc05pzk`.
- **Measured at that site** (`evt_4zpbvcwhzk7eh`, WIP `a63e69532`, log-only):
  - Vis `StaticOriginId(3279)`, `ReadinessRegister`; K body
    `StaticOriginId(3240)`, one parameter.
  - Worker `CA(102)` has **36 words**: 28 retained captures and an 8-word run
    for the static argument at source position 22.
  - `row.captures()` is also **36**. The source closure has 29 captures, so
    the row appears to count the worker's words already.
- So at this site the open question is the order of the words and the code
  that the resume side calls, not the number of slots. Only the two lengths
  were compared.
- An earlier WP measured 38 words against 31 for `CA(101)`. That worker was
  not reached here. How many other pending Ks have a worker is not known,
  because lowering stops at the first refusal.
- Four places may have to change together: the planner's frame size, this store, the
  copy between frames in `calls.rs`, and the resume side in `units.rs`, which
  counts `row.captures()` in several places.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Compare the row's words with the
  worker's words one by one: order, owner and coordinate. Then rule which plan
  owns the layout, and how the resume side finds the worker.
- **AC-1.** `supervisor` reaches `close` natively, and a row asserts
  `assert_native_matches_interpreter`. The per-worker table is recorded in the
  handoff. `supervisor` recurses inside its child bracket, so this row needs
  STAGED-RESULT. The row may start the process on a stated 64 MiB stack
  (`evt_3jtyc2wyb6w26`); the exit node requires the default.
- **AC-2.** A small Ken program whose pending K names a capturing worker runs
  natively with the interpreter's output. It is refused on the base.
- **AC-3.** Mutations: storing two of the worker's words in swapped order,
  and resuming into the source closure's body instead of the worker's, each
  redden AC-2 by name. AC-2's program therefore gives those two words
  different values that its output shows. CI is green.

## Stop

A new first refusal after this one is a hard stop on this WP. Report it with
its site; do not build past it.

Checks: 2 fired: one site emits the text. 4 fired: the shape is reached from
`examples/supervisor`, a Ken source program. 8 fired: AC-2's program is refused
on the base, so passing it cannot come from another route. 9 fired: a mutation
of the frame's size is not used, because both counts are 36 at the measured
site and it would stay green.
