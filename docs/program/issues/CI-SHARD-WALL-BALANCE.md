---
id: CI-SHARD-WALL-BALANCE
title: "Full CI takes 67-80 minutes because test shard walls range from 23 to 57 minutes. Balance the shards on their measured job walls so a full run finishes in about 45 minutes"
status: merged
owner: verify
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-09-26: 'schedule work to bring that down under 20.' Operator 2026-12-13: CI capacity on the L1b verify ring. Steward measurement 2026-12-20: publishing is the fleet's throughput limit (15 routed candidates queued, about 1.6 landings an hour). Steward-framed, 2026-12-20."
---

# CI: balance the test shards on measured job walls

## Objective

The test-shard matrix finishes within a narrow band. Today the slowest of
13 shards sets the critical path of every candidate's CI, and every
candidate waits on that path in the publisher queue. Target: the slowest
shard's job wall is at most 1.25 times the median, and the full run's
wall time (first job start to last job end) is about 45 minutes.

## Settled inputs (measured 2026-12-20)

- **Spread.** FACTOR run 50574794826 (green, 68 min wall): shard job
  walls 23, 25, 29, 30, 30, 35, 36, 38, 40, 42, 44, 48 and 57 min. The
  sum is about 477 min, so an even 13-way split is about 37 min.
  RT-INTERP run 50576612358: 25 to 60 min, with the longest on shard 11.
- **The planner already balances test durations.**
  `scripts/ci-duration-shard.py` plans from a measured basis
  (CI-DURATION-BASIS-REFRESH, merged). The walls still spread, so the
  planner is not modeling what the job spends time on. Each shard logs
  `CI_PHASE_TIMING` lines for checkout, nextest install, build and test.
  Read them first: per-shard build cost is the first candidate.
- **The tail.** `native-write-partition` (px8f auxiliary controls, about
  8 min) needs every shard, so it runs after the slowest one. The
  comment at `ci.yml:104` records why queued jobs were kept off the
  first wave under the 20-job cap. Moving it is in scope only if the
  measurement shows it does not delay a shard.
- **The cap stays.** Operator 2026-09-27: "keep the 20-job cap; fit CI
  under it." No change to job count beyond the cap, and no test removed,
  skipped or weakened.

## Design ruling (Architect evt_bwqssfxxrjhe, Steward evt_7t8sm2tz24tnw)

This ruling supersedes the runner-speed design (evt_7b7ge2nexe2vw) and the
K-preserving re-pin (evt_5bjcy563nkgap). The held-out stop showed that the
correction does not earn its place out of sample on a current basis. What
the old basis lacked was currency: lane split 6/7 against the live 5/8, and
no rows for the two native-build tests. The planner charges no speed term.

Respin on base e6b2c8559:

1. Keep deriver commit cc4abbea2 and, from 459e0c1bd, the 50599092850
   `duration-basis.jsonl` and the removal of
   `docs/program/evidence/ci-workspace-run-50114545035/`.
2. `scripts/ci-duration-shard.py`, `scripts/ci_group_selection.py` and
   `scripts/test-ci-group-selection.py` are byte-identical to e6b2c8559.
   `scripts/ci_workspace_duration_basis.py` is e6b2c8559 plus only the
   re-pin edits (RUN, HEAD, shard counts, hash pins, run citations). No
   `job-steps.tsv` is committed.
3. `scripts/test-ci-duration-shard.py` drops BuildSpeedCorrectionControls
   and is otherwise identical to e6b2c8559.
4. `scripts/ci-shard-wall-balance-evidence.py` stays offline. It holds its
   own lane-relative factor, used only to normalize held-out realized
   seconds, has no `job-steps` subcommand or corrected arm, and its
   `report` emits the raw arm at K = 1 and K = 1.777. Nothing else imports
   from it.

## Acceptance

- **AC-0.** Done: phase table posted (evt_3ps7qx90j2y8r). The runner-speed
  term it named is withdrawn.
- **AC-1 (basis).** The planner plans from one basis pinned to run
  50599092850, a run with the live lane split (5 language, 8 catalog) and
  every long test measured, including both native-build identities. It
  applies no speed correction.
- **AC-1 held-out.** The regenerated `held-out-report.json` shows the raw
  arm at or under 1.25 on both 50574794826 and 50576612358 at K = 1 and
  K = 1.777. If any cell exceeds 1.25, stop and report. Do not tune.
- **AC-1 candidate run.** On the candidate's own CI run, divide each
  shard's test-phase wall by that job's runner speed v, measured as the
  median realized/basis ratio over the shard's tests. The slowest
  normalized wall is at most 1.25 times the median. This checks the plan
  against the real test set on the candidate tree (new and drifted tests
  show up as within-shard deviation). Load balance itself is the held-out
  arm's job, because v shares the basis with the planner. The unnormalized
  job-wall ratio is reported in AC-2, not gated: no static plan observes v
  (Architect `evt_63fsp8cy8z3w8`; Steward ruling 2026-12-20).
  `scripts/check-ci-shard-union.py` stays green, so every test still runs
  exactly once. The run's refresh-due warning names neither the supervisor
  nor the network-service native-build identity. QA lists by name any
  refresh-due test that landed after 50599092850.
- **AC-1 speed stability (read-only).** Runs R: 50599092850, 50574794826,
  50576612358 and the candidate run. T: tests with a passed record in all
  four. r(t) is the median over R of seconds(t); s(j, run) is the median
  over tests of T on shard j of seconds(t, run) / r(t). If Spearman rho of
  s(., candidate) against s(., 50599092850) by shard index (n = 13) is
  at least 0.643 (one-sided alpha 0.01), speed is stable per shard and a
  static speed term is possible again: stop and report instead of merging.
  QA posts the 13 s values per run, |T|, and all six pairwise rhos as data
  (Architect `evt_24y9t17pt23d3`).
- **AC-1 residue.** scripts/, .github/ and crates/*/tests have no consumer
  of the removed names and no 50114545035 hit beyond the historical
  CI-DURATION-BASIS-REFRESH citation.
- **AC-2.** Before/after table in the handoff: full-run wall and slowest
  shard wall for the two held-out runs against the candidate's run. The
  45-minute raw full-run wall and the candidate's unnormalized job-wall
  ratio are reported, not gated.

## Stop

- Hand back with the AC-0 table if even walls need more jobs than the cap
  allows, or if the spread comes from one test long enough that no
  assignment balances it (that test then needs its own split WP).

## §1b hard-stop inventory

1. (Architect, verbatim) "speed normalization planned against a
   multi-source mean the live planner does not have (it reads one pinned
   basis, run 50114545035) — keyed on the number of sources behind each live
   weight."
2. (Architect, verbatim) "unnormalized candidate-run job-wall ratio gated
   against a static plan whose shards meet runner speeds drawn after the
   plan is fixed -- keyed on per-job runner speed, which no static plan
   observes." (`evt_63fsp8cy8z3w8`)
