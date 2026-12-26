---
id: RT-NATIVE-SELECTED-CONSTANT-CONTAINER-RECURSION
title: "A native build refuses a program that picks a value by matching its input and then recurses along a constant container inside that value. The refusal is new since RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP. When a Bool picks the value, the build was always refused"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_jnxpd29qqq0e on a8390ce75, a regression. Partly reproduced by the Steward. L1b (operator 2026-11-27). Steward-framed 2026-12-24."
---

# Recurse along a container that a match picked

## Objective

A program that picks a value by a match, one arm of which holds a constant
non-empty container, and then recurses along that container, builds natively
and equals `ken run`.

## Fixed inputs

The programs, `profile.json` and `run.sh` are in
`/workspaces/ken/tmp/adversary-scratch/input-picked-container/`. The refusal is
"ComputationalMatch: recursive constructor field is not a closure".

| program | before `a8390ce75` | after | rerun by the Steward |
|---|---|---|---|
| `refused-list-of-children` | equals `ken run` | refused | yes |
| `refused-environment` | equals `ken run` | refused | yes |
| `refused-own-container`, `refused-after-a-write`, `refused-catalog-json` | equals `ken run` | refused | no |
| `control-picked-by-bool` | refused | refused | yes |
| `control-no-recursion` | equals `ken run` | the same | yes |
| `control-element-from-input`, `control-empty-list` | equals `ken run` | the same | no |

- **The type matters:** it holds its own children in a container, for example
  `data Json = JNull | JNum Int | JArr (List Json)`.
- **The cause, as reported and not checked here.** The refusal is raised at
  `lowering/source.rs:6396`, reached through `lower_borrowed_match_composed`
  (`lowering/joins.rs`). Before, the arms were joined and the function received
  the joined value. Now each arm is lowered beneath the function's frame.
  `borrowed_arm_suffix` keeps the old order only for a frame marked for a
  lifted result.
- **What must stay repaired.** That landing stopped a crash in a bracket body
  that matches the input and then writes. The report warns that joining first
  for every recursive frame would probably bring the crash back, because the
  bracket's own continuation is such a frame. This was not tested.
- **Ruling it breaks:** the change refuses nothing that builds on main
  (`evt_6d7hrfp05syts`, `evt_2sghr69qh6a76`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0, to the Architect before code.** Why the function's frame refuses the
constant container in an arm, and whether the repair belongs there, which would
also cover the `Bool` case, or in the choice of when arms join. Then the repair.

## Acceptance

- **AC-1.** The five `refused-*` programs build and equal `ken run`, with no
  argument and with one.
- **AC-2.** `control-picked-by-bool` builds and equals `ken run`, or the ruling
  says why it stays refused.
- **AC-3.** Every row of `RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP` stays green,
  and the other three controls keep their results. Reverting the repair reddens
  AC-1 with the refusal above. CI is green.

- **AC-4.** The ruled repair (`evt_15pg7fsnjhkb6`) also closes
  `RT-NATIVE-LIFTED-RESULT-BUILDS-MALFORMED-EXIT`. Its six programs, `b_wrap`,
  `d_fn`, `e_oneih`, `k_boolempty`, `v_const` and `v_leaf`, are rows here in
  both lanes.

## Stop

- The repair makes any program build that then crashes or answers wrongly.
- The two lanes, input and `Bool`, need separate repairs of size M each.

Checks: 3 fired: no issue file names this refusal text. 7 fired: the crash that
the earlier landing repaired is an acceptance row here. 8 fired: the control
without the recursion builds in both compilers.
