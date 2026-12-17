---
id: CI-DURATION-BASIS-REFRESH
title: "The CI shard planner balances on a 12-02 timing basis that lacks today's longest tests, so it stacks them on one shard and that shard hits the 45-minute Test cap. Plan from a current measured basis"
status: active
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
- **The basis is stale.** `.github/workflows/ci.yml` passes
  `--wall-calibration` and `--wall-calibration-artifacts` from
  `docs/program/evidence/ci-workspace-run-46853851813` (landed 12-02).
  The planner logs "using per-binary median for 16, crate median for
  149 ... of 165 unmeasured workspace tests" and drops rows absent from
  the inventory. The kv_service and closure-argument tests have no row.
  The frontier test's row is keyed `lang_mod_...`, while the current
  name is `cat_lang_mod_...`.
- **Not specific to CONVOY.** OD run 50084819713 on `main` plus OD ran
  shard 9 at 40.5 min and shard 13 at 37.5 min.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

The planner's calibration basis is one complete, green, recent
full-matrix run that measures every test above 300 s on current
`main`. The repair also states how a renamed test keeps its row, or
names the refresh trigger that replaces stale rows. The Architect's
AC-0 rules which of the two applies.

## Acceptance

- **AC-0.** The Architect rules the basis source and the rename or
  refresh rule.
- **AC-1.** Over the current inventory, the planner's evidence reports
  each of the four tests named above as measured, not imputed. A planner
  unit row pins that a test above 300 s in the basis is never imputed.
- **AC-2.** On CI, the candidate's full-matrix run has every shard's
  Test step under 38 min. Name the run and the maximum. Predicted
  balance is not evidence: an imputed basis also predicts balance.
- **AC-3.** CONVOY `dc6893fe8` then re-runs on the publisher. A shard
  at or above 38 min on that run is a stop for this WP, not a retry.

## Stop conditions

- The repair needs a cap or shard-count change in the workflow. Report
  to the Architect first; the 20-job cap stands (operator 2026-09-27).
- A long test is slow because its own cost grew. That is a product
  repair for its owning ring. Report it; do not absorb it here.

Checks: 8 fired: the stale basis predicts a balanced plan, so AC-2 is
the realized CI wall per shard, not the planner's prediction. 6 fired:
the unmeasured population is the planner's own count (165, shard-12
log, run 50088323021), and AC-1 names the four tests that arrive.
