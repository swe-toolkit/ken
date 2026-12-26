---
id: RT-NATIVE-CONTROL-WORD-RUN-TIME-ROW
title: "No test shows that a native program with a wrong control word stops in the planned trap. The row that is said to show it changes a word that its run never uses"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "runtime-implementer evt_4jt0nkwssj1dm and Architect evt_5sawg0gdh4zs2, from the repair of #6480. Steward-framed 2026-12-26."
---

# A wrong control word must stop the program, and a test must show it

## Objective

A native program carries a control word that says which matches still wait for
an answer. If the word is wrong, the program must stop in the planned `ITree`
trap and not go on with a wrong result. One row shows this by running it.

## Fixed inputs (`6f80ae3af`)

- **The gap.** The five read rows `d1_route_control_*` change a word that their
  run does not need. `d1_route_control_drop_write` changes one on an edge that
  its run never takes: the program returns normally, with the same seven
  effects as `ken run`, whether or not the word is changed. The row accepts a
  trap and a normal return alike.
- **The product is not in doubt.** Only the evidence is missing.
- **The nearest test,**
  `carried_loop_header_edges_keep_their_distinct_control_words` in
  `crates/ken-runtime/src/object_linker_packaging.rs`, changes the word on the
  first edge of a small program, but only emits the object.
- **Two texts are wrong** in `crates/ken-cli/tests/rt_parity_native.rs`: the
  comment that the mechanism "stays under test via drop_write", and the reason
  "mechanism kept live by drop_write" of the `drop-read` row.

## Deliverable

1. Link and run the program of the nearest test, unchanged and with the changed
   word.
2. Correct the two texts. `drop-write` claims only that the edge is emitted.

## Acceptance

- **AC-1.** The unchanged program exits 0. The changed one exits 1 through the
  planned `ITree` default, and the row checks the trap's message too.
- **AC-2.** The rows `d1_route_control_*` stay green.

## Stop

If the changed program also exits 0, hand back to the Architect with the
output. Do not look for another edge first.
