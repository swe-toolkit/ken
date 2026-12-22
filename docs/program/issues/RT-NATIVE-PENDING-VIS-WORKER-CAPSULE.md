---
id: RT-NATIVE-PENDING-VIS-WORKER-CAPSULE
title: "supervisor's native build stops because a pending-Vis frame stores the K's source captures and has no room for the words of a capturing worker. Plan that layout and carry it through store, copy and resume"
status: ready
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Hard stop evt_4s6xtq3me1efz on RT-PLANNER-DUPLICATE-DEFERRED-RESPONSE-AT-VIS; Architect evt_1xff91zarpgm9 names it a separate defect; Steward split 2026-12-22. Steward-framed 2026-12-22."
---

# The pending-Vis frame carries a capturing worker's words

## Objective

`examples/supervisor` builds natively past "the pending-Vis frame has no
worker capsule layout", reaches `close`, and runs with output equal to the
interpreter's.

## Fixed inputs (WIP `325417746` on `c4ab47dc3`)

- The refusal is one site, `record_pending_vis_construct`
  (`crates/ken-runtime/src/cranelift_backend/lowering/mod.rs:8830`). It fires
  when the K of a planned pending-Vis member is a lexical closure whose
  `worker` is `Some`.
- The Architect put it there in `evt_182n74qc05pzk`. The code below checks the
  K against `row.captures()`, and the worker takes more words than the source
  captures: 38 against 31 for `CA(101)`, measured under
  `RT-NATIVE-BRACKET-CARRIER-TRANSFER-CAPACITY` and not on this base.
- Four places must change together: the planner's frame size, this store, the
  copy between frames in `calls.rs`, and the resume side in `units.rs`, which
  counts `row.captures()` in several places.
- The implementer's log-only probe of the refusal is in thread
  `thr_2ff6r4kra5qvp`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which plan owns the layout, and how the
  resume side finds the worker.
- **AC-1.** `supervisor` reaches `close` natively, and a row asserts
  `assert_native_matches_interpreter`. The per-worker table is recorded in the
  handoff.
- **AC-2.** A small Ken program whose pending K names a capturing worker runs
  natively with the interpreter's output. It is refused on the base.
- **AC-3.** Mutation: sizing the frame by `row.captures()` alone reddens AC-2
  by name. CI is green.

## Stop

A new first refusal after this one is a hard stop on this WP. Report it with
its site; do not build past it.

Checks: 2 fired: one site emits the text. 4 fired: the shape is reached from
`examples/supervisor`, a Ken source program. 8 fired: AC-2's program is refused
on the base, so passing it cannot come from another route.
