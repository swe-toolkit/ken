---
id: RT-NATIVE-PLANNER-COUNTS-CONTAINER-RESULTS
title: "Eight walks of the native planner leave out the result of a container of children when they count what a case binds, so names below such a case are looked up one place off"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-BIND-MATCH-ON-LISTED-CHILDREN]
blocks: [RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE]
github: null
origin: "Architect evt_7v2gwqmy6vf18, by reading, beside LANG-NATIVE-BIND-MATCH-ON-LISTED-CHILDREN, which repaired the same fault in erasure.rs. Steward-framed 2026-12-26."
---

# Every walk counts what a case binds

## Objective

A native program that folds a tree whose nodes hold a container of children
equals `ken run`, whichever outer names the case uses.

## Fixed inputs

- A case binds its fields, one result for each direct recursive field, and one
  result for each container of children. Lowering binds all three
  (`ih_binder_count`). The walks below use `recursive_positions.len()` and leave
  out the last kind.
- **Places**, in `planning/static_transition/`, lines at `7576b25bd`:
  `closure.rs:490`, `closure_arguments.rs:831` and `:1665`, `joins_traps.rs:429`
  and `:435`, `responses.rs:2128`, `:2679` and `:3176`,
  `selected_pending_calls.rs:1074`.
- **The repair the Architect names:** `case.ih_binder_count()` in each, and
  `case.ih_positions()` at `joins_traps.rs:435`. Nothing changes for a case
  without containers.
- To be read here too: `lowering/core.rs:8251` passes the short count on when a
  constructor meets its case directly.
- **Reach** (research, `evt_5z1yydbampbwj`, 193 programs, each built both ways;
  `/workspaces/ken/tmp/research-ihcount.ofBC/`): no wrong value. At
  `closure_arguments.rs:831` the short count refuses two correct programs, `i2`
  and `i6`, N0001. `closure.rs:490` and both places of `joins_traps.rs` are
  reached without an effect. The others are not reached.
- **Why no wrong value:** a case that needs such a result at run time is refused
  today. `RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE` lifts that, so this package lands
  first. After it, a wrong count at `:1665` could pick the wrong function.
- `i1` differs from `i2` in one call of `g` in the live arm. With the repair it
  is refused N0003, "DeclarationRef has no planner-derived declaration call
  target". It is not part of this package; the handoff says what it needs.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `i2` and `i6` build and equal `ken run`, as rows that are red without
  the repair of `:831`.
- **AC-2.** Each other place has a unit test on a case that
  holds a container, red with that place undone.
- **AC-3.** The object files of `tree_mirror` and `wc` are the same before and
  after, or the handoff explains the difference.

## Stop

- A place needs the number of direct recursive fields on purpose. It keeps it, and
  the handoff says why.

Checks: 6 fired: the list of places is the Architect's search of the planner; the
implementer repeats it at the base.
