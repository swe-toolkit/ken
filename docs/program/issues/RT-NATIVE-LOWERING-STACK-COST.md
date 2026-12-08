---
id: RT-NATIVE-LOWERING-STACK-COST
title: "Native lowering's recursive dispatchers keep every arm's locals live across the recursive call, so computed_bracket_exit_keeps_both_statuses overflows the default 2 MiB test stack on main. Cut the per-level stack cost so the four witnesses pass at default stacks, with no stack tuning"
status: active
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH, RT-NATIVE-EVENT-COUNTER-TIMER-PARITY, RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL, RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE]
github: null
origin: "Steward scope ruling evt_30mh1thg21yqm (one Runtime-owned repair for the native stack overflows on three native candidates since b46fb87b9); Architect boundary evt_14d9zngywh91z. Related: LANG-NATIVE-PRODUCTION-STACK-FOOTPRINT (merged), RT-NATIVE-COMPILE-RUNS-AT-THE-STACK-WALL (draft)."
---

# Native lowering fits the default stack

## Objective

`rt_escape_second_resource_native::computed_bracket_exit_keeps_both_statuses`
passes on main at the default worker stack, and so do the three other
witnesses, because native lowering no longer holds large frames live
across its recursive calls. The NESTED-OUTCOME, IH-PAIR, EC B r2 and BB
respins land on top of this repair.

## Settled inputs (main `d468e897c`; lowering unchanged since `b46fb87b9`)

- **Measured baseline.** On b46 the computed_bracket backtrace reserves
  2,089,280 B of the 2,097,152 B stack. Five
  `lower_source_machine_with_continuation_inner` frames hold 150,392 B
  each; six `lower_expr_occurrence` frames hold 69,240 B each. Evidence:
  `/workspaces/ken/tmp/rt-nested-outcome-evidence/ci-regression-ab/computed-prologues.*`
  (evt_2n3c0yx1bq1mj).
- **Boundary.** Architect evt_14d9zngywh91z is the design: its closure
  rule (outline non-recursing arms; split setup-then-recurse arms;
  `#[track_caller]` on moved recorder callers), its scope rule (union of
  the four witness tables, files source.rs, core.rs, effects.rs,
  joins.rs), its forbidden list, and its five acceptance items.
- **IH-PAIR px4b** is handled by the candidate's own borrowed-leaf arm in
  the outlined form given verbatim in evt_14d9zngywh91z. This repair
  does not touch that arm.

## Deliverable

One Runtime candidate on main applying the closure rule to the scoped
dispatchers. Step 1, before any edit: the same runner's prologue table
for px4b on IH-PAIR `50a14f314` and for `escape_one_used` and
`escape_resource_plus_plain` on the NESTED e1-on-b46 merge tree.

## Acceptance

Architect evt_14d9zngywh91z items 1-5, summarized:

1. **Witnesses.** All four pass with RUST_MIN_STACK unset: computed_bracket
   on the repair tip, px4b on IH-PAIR rebased onto it, both escape rows on
   e1 merged onto it.
2. **Static.** Each scoped recursive function's prologue is at most
   32,768 B, no touched function grows past its b46 value, and the b46
   computed_bracket frame table repriced at repaired prologues sums to at
   most 1,572,864 B.
3. **Mutation (measured depth).** Amended 12-08, Architect
   evt_3h9zvstrz4rv9, verbatim: Each of the four witnesses is run at the
   default stack, RUST_MIN_STACK unset, under the existing prologue
   runner (`computed-prologues-runner.sh` /
   `measure_computed_prologues.py`), extended with an auto-continuing
   breakpoint on the entry of every scoped recursive function. At each
   hit the runner records `stack_hi - SP + prologue(fn)`, where
   `stack_hi` is the top of the thread's stack mapping read from
   `/proc/<pid>/maps`, as the runner already does. It reports the
   maximum as the witness's native-lowering reservation. Each witness's
   maximum is at most 1,572,864 B. With only the `_inner` outline
   reverted, computed_bracket's maximum exceeds 1,572,864 B. The runner
   diff, the four maxima, the mutant maximum, and the hit counts are
   recorded. (Predicted: repair about 1,089,976 B, mutant about
   1,732,936 B.)
4. **Output-inert.** The emitted object is byte-identical, b46 against the
   repair, for two native rows that pass on b46 (CLIF text if b46 is not
   itself deterministic).

## Stop

Stop and report if a witness still overflows after the scoped functions
meet item 2, or if meeting item 2 needs any forbidden mechanism or a
CLIF change. Stop and report both numbers if the mutant's measured
maximum is at most 1,572,864 B; do not move the threshold. Before QA,
the leader confirms from the four witness tables that
`prepare_source_machine_value` (113,912 B) and
`prepare_source_machine_eval` (59,256 B) each appear at most once per
backtrace; if either recurs, item 2 is not met.

## Hard-stop inventory (§1a count 1)

1. The reduction instrument capped the whole test thread; the
   elaborator's prelude zonk exceeds the cap before the subject runs.
   Keyed on thread stack, not on native lowering's own reservation
   (Architect evt_3h9zvstrz4rv9).
