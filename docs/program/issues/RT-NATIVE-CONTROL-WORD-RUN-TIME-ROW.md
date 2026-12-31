---
id: RT-NATIVE-CONTROL-WORD-RUN-TIME-ROW
title: "No test shows that a native program with a wrong control word stops in the planned trap. The row that is said to show it changes a word that its run never uses"
status: merged
owner: runtime
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "runtime-implementer evt_4jt0nkwssj1dm and Architect evt_5sawg0gdh4zs2, from the repair of #6480. Steward-framed 2026-12-26; the row of the ten tools from Architect evt_9h2tdsvpefra, 2026-12-30."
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

- **A second row that shows nothing.**
  `a_tool_that_loses_an_unfinished_line_fails_as_with_a_finished_one` in
  `crates/ken-cli/tests/rt_console_write_lost_unfinished_line.rs` runs ten
  tools with `ken run`. Its file runs in CI's language lane, whose checkout has
  only the catalog modules of `scripts/ci-language-layer.txt`. All ten tools
  import others. The row asks only that both runs of a tool end alike and not
  with 0, and two runs that fail on a missing module do that.

## Deliverable

1. Link and run the program of the nearest test, unchanged and with the changed
   word.
2. Correct the two texts. `drop-write` claims only that the edge is emitted.
3. Move the row of the ten tools, with what only it uses, into a file whose
   name starts with `cat_`, and demand the write error in the text of each
   run. The other rows stay where they are.
4. Look for the same defect elsewhere: list the test files of the language
   lane that run a file of `examples/` which imports a removed module. Repair
   each row there that would pass on a missing module; name the rest as looked
   at.

## Acceptance

- **AC-1.** The unchanged program exits 0. The changed one exits 1 through the
  planned `ITree` default, and the row checks the trap's message too.
- **AC-2.** The rows `d1_route_control_*` stay green.
- **AC-3.** The moved row is red when one of its tools imports a module that
  does not exist, and `binary_lane` in `ci_shard_lanes.py` puts its file in
  the catalog lane.
- **AC-4.** The list of deliverable 4 is in the handoff, with the command that
  made it.

## Stop

If the changed program also exits 0, hand back to the Architect with the
output. Do not look for another edge first.
