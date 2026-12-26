---
id: LANG-NATIVE-BIND-MATCH-ON-LISTED-CHILDREN
title: "A step chosen by a match on a tree is refused natively when the tree keeps its children in a list or an option, though the same match on a plain recursive type builds"
status: merged
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "adversary evt_6wygtaceeq558, finding 2, on main c40304537. Steward-framed 2026-12-26."
---

# A match on a tree with a list of children, bound in a recursive procedure

## Objective

`host_bind (match t { ... }) k` in a recursive procedure builds natively and
equals `ken run` when the type of `t` holds itself inside a list or an option.
Every tree with a list of children has this form, a JSON value among them.

## Fixed inputs (main `c40304537`)

Programs and `profile.json`:
`/workspaces/ken/tmp/adversary-scratch/bind-match-over-tree-type/`.

| Program | Field of `Node` | The arms call | Native |
|---|---|---|---|
| `d1a` | `Int T` | the procedure's parameters | builds, equal |
| `d2a`, `d3a` | `Int (List T)`, `Int (Option T)` | the same | refused, E0079 `host_computation_as_data` |
| `m1` | `Int T` | a recursive procedure | builds, equal |
| `m2` | `Int (List T)` | the same | refused, the same |

- **Cause, confirmed.** `PerformedScrutinee` counts the binders of an arm as the
  fields plus `recursive_positions.len()`
  (`crates/ken-elaborator/src/erasure.rs:2251` and `:2283`). An arm also binds a
  result for each field that is a container of the type. `ih_binder_count()`
  counts both kinds, and `KeptHostFormalWalk` uses it (`:1791`).
- With `ih_binder_count()` in both places, `d2a`, `d3a` and `m2` built and
  equalled `ken run`, in a private diagnostic build (`ken_diag_ih.patch` there).
  It was not reviewed.
- `m2` is refused by the previous compiler too: line 2251 is older than
  LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The five programs are rows; the three refused ones are red without
  the change.
- **AC-2.** One row whose arm reads a field after the list, and one with two
  containers of the type in one constructor. A wrong count would read the wrong
  field there, so each is compared with `ken run` on two inputs.
- **AC-3.** The other places in `erasure.rs` that add `recursive_positions.len()`
  to a number of binders (`:1174`, `:9951` at this base) are read, and the
  handoff says for each why it is right or repairs it. Each repair has a row of
  its own from source; without a source program, leave the place alone and say so.
- **AC-4.** Each of the two places undone alone turns a named row red.

## Stop

A program that builds with the change differs from `ken run`.

Checks: 3 fired: `ih_binder_count` and `PerformedScrutinee` searched in
`docs/program/issues/`: no open node has this refusal. 7 fired: the change was run
on the three refused programs by the adversary, not by the Steward.
