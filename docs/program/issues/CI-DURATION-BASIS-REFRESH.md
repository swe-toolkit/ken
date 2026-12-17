---
id: CI-DURATION-BASIS-REFRESH
title: "The CI shard planner balances on a 12-02 timing basis that lacks today's longest tests, so it stacks them on one shard and that shard hits the 45-minute Test cap. Plan from a current measured basis"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: [LANG-CONVOY-NESTED-INDEX-SUCCESSOR-GOAL]
github: null
origin: "Steward attribution evt_7xjqawnqwha3z: CONVOY #6168 dc6893fe8 shard 12 timed out twice (runs 50068933527, 50088323021). L1b verify lane, CI capacity (operator 2026-12-13). Steward-framed, 2026-12-17."
---

# CI planner: balance on a current timing basis

## Objective

The duration planner assigns shards from measured durations for every
long test on current `main`, so no shard's Test step approaches the
45-minute cap. CONVOY `dc6893fe8` can then land.

## Settled inputs (measured at `759dad358`)

- **The failure is deterministic.** CONVOY's shard 12 Test step took
  45.2 min in both runs, with per-test times equal to 0.5 percent:
  `catalog_evidence_frontier_is_closed_and_honest_part_4_of_4` 1114 s,
  `cat_kv_service_memory` `log_of_several_windows_replays_every_version`
  966 s and `torn_tail_is_truncated_before_the_next_append` 960 s, and
  `cat_rt_native_closure_argument_plan_ownership`
  `line_service_refusal_moves_past_closure_argument_continuation_lowering`
  860 s. Shards in that run ranged from 13.6 to 45.2 min.
- **The per-test basis lacks two of the four.** Amended per Architect
  AC-0 `evt_y7ex527q715e`. The planner reads per-test weights through
  `read_workspace_durations` in `scripts/ci_workspace_duration_basis.py`
  from the hash-pinned
  `docs/program/evidence/ci-workspace-run-48578535860/duration-basis.jsonl`
  (RUN 48578535860, HEAD 44f6075c2, 7777 terminals). Run 46853851813 is
  wall calibration only. The frontier row is already keyed
  `cat_lang_mod_...` (557.77 s) and `torn_tail_...` has a row (655.56 s).
  `log_of_several_windows_...` and the closure-argument test have none.
- **No `main` push run exists after 12-13.** `gh run list --branch main`
  shows run 49173125946 at `2c9968e4c` as the latest. A source run must
  therefore be produced by this WP (see Deliverable).
- **Not specific to CONVOY.** OD run 50084819713 on `main` plus OD ran
  shard 9 at 40.5 min and shard 13 at 37.5 min.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

Per Architect AC-0 `evt_y7ex527q715e`:

- **Re-derive the basis** with the existing deriver in
  `ci_workspace_duration_basis.py`. Update `RUN`, `HEAD`,
  `SHARD_COUNTS`, `RAW_SHA256` (13 realized-shard hashes in order),
  `RECORDS_SHA256` and `DERIVER_COMMIT`/`DERIVER_SHA256`. Write the file
  at the `PATH` that `RUN` yields; delete the 48578535860 snapshot only
  if nothing else reads it. No new reader, second basis or alias table.
- **Source run:** one full-matrix workspace run with all 13 shards
  green; a timed-out shard disqualifies it. Since no qualifying `main`
  run exists, use this WP's own full-matrix run taken before the basis
  rewrite, on `main` at or after `759dad358`. Name the run and head.
- **Renames: no carry-forward.** Rows stay keyed on the canonical
  `"<binary_id> <name>"`; a renamed test is a new identity.
- **Refresh trigger.** A pure function called from
  `scripts/check-ci-shard-union.py` lists each identity whose realized
  PASS seconds exceed 300 and that has no basis row. It emits one
  `::warning::duration basis refresh due: <ids>` line, records the list
  in that job's evidence, and exits 0. Standing rule: re-derive when a
  `main` run shows that warning or any shard's Test step reaches 38 min.
- **Leave alone:** wall calibration 46853851813, population baseline
  and reference inventories, objective, cap and shard count.

## Acceptance

- **AC-0.** Ruled: `evt_y7ex527q715e`.
- **AC-1.** (a) Over `cargo nextest list` at the WP head,
  `resolve_duration_sources(live, read_workspace_durations(root))` puts
  all four named identities in the measured set and none in
  `fallbacks`. (b) Trigger unit rows: no basis row and realized 400 s
  lists X; a basis row does not; realized 299 s does not; a FAIL record
  does not. Deleting the `> 300` comparison, or swapping in the basis
  lookup, reddens a row.
- **AC-2.** On CI, the candidate's full-matrix run has every shard's
  Test step under 38 min. Name the run and the maximum. Predicted
  balance is not evidence: an imputed basis also predicts balance. For
  the four named tests, report the old row to new row ratio.
- **AC-3.** CONVOY `dc6893fe8` then re-runs on the publisher. A shard
  at or above 38 min on that run is a stop for this WP, not a retry.

## As built

Landed as `b9e276154` (PR #6178). The planner basis is now
`docs/program/evidence/ci-workspace-run-50114545035/duration-basis.jsonl`.
AC-2 passed on run 50142583893, with a longest Test step of 35.23 min on
shard 12. AC-3 is the publisher's CONVOY re-run (`thr_2dqh2npwq3q0z`).

## Stop conditions

- The repair needs a cap or shard-count change in the workflow. Report
  to the Architect first; the 20-job cap stands (operator 2026-09-27).
- A long test is slow because its own cost grew: an old to new row
  ratio of 1.5 or more. That is a product repair for its owning ring.
  Report it; do not absorb it here.
- AC-2 fails with a measured basis. Report to the Architect; do not
  tune.

Checks: 4 fired: no `main` push run after 12-13 (`gh run list --branch
main`), so the source run is the WP's own. 8 fired: the stale basis
predicts a balanced plan, so AC-2 is the realized CI wall per shard, not
the planner's prediction. 6 fired: the unmeasured population is the
planner's own count (165, shard-12 log, run 50088323021), and AC-1 names
the four tests that arrive.
