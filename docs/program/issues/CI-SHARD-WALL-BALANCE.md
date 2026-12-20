---
id: CI-SHARD-WALL-BALANCE
title: "Full CI takes 67-80 minutes because test shard walls range from 23 to 57 minutes. Balance the shards on their measured job walls so a full run finishes in about 45 minutes"
status: ready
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

## Design ruling (Architect evt_7b7ge2nexe2vw, adopted evt_34ff3qps774ya)

The missed term is per-runner speed (AC-0, evt_3ps7qx90j2y8r). The planner
keeps its single pinned basis, run 50114545035. New evidence
`docs/program/evidence/ci-workspace-run-50114545035/job-steps.tsv` records
the 13 build-step durations. Each shard's speed factor is
f[s] = (build[s] / lane-median build)^K, and a basis weight is
d / f[source shard]. K is one named constant, fit offline on the two
held-out runs; the handoff reports K = 1 and the fitted K.

## Basis re-pin (Architect evt_5bjcy563nkgap, Steward evt_23vz5t64v0b3a)

The first candidate run (ff79cb94e, run 50599092850) failed AC-1 at 1.437.
The cause was a data gap: the two native-build bracket-settlement tests have
no row in basis 50114545035. The design is unchanged, and the respin re-pins
the basis to run 50599092850 inside this WP, following the
CI-DURATION-BASIS-REFRESH pattern:

1. Add `duration-basis.jsonl` and `job-steps.tsv` under
   `docs/program/evidence/ci-workspace-run-50599092850/`. Use the same
   extractor and `scripts/ci-shard-wall-balance-evidence.py job-steps`. The
   lanes are that run's effective lanes, 5 language and 8 catalog.
2. In `scripts/ci_workspace_duration_basis.py`, set `RUN`, update the hash
   pin, and re-cite the build-factor source.
3. Keep `K = 1.777` and do not refit it on the new basis run.
4. Nothing may read 50114545035 at the respin SHA except as a historical
   citation.
5. Recompute both held-out AC-1 arms and regenerate `held-out-report.json`.
   If either arm fails, stop and report. Do not tune.

## Acceptance

- **AC-0.** Done: phase table posted, missed term named (evt_3ps7qx90j2y8r).
- **AC-1.** Held-out arms (amendment 3, evt_js1fte2tpxyn). For each of runs
  50574794826 and 50576612358, ratio = max_s(T_s / f_s) / median_s(T_s /
  f_s), where f_s uses that run's effective lanes and the committed K, and
  T_s is the realized test sum of the re-plan from the raw basis (raw arm)
  or the corrected basis (corrected arm). Pass: the corrected arm is at most
  1.25 on both runs, and on each run the raw arm exceeds the corrected arm by
  more than 0.03. Reference at K = 1.777: raw 1.259 / 1.240, corrected
  1.135 / 1.089.
- **AC-1 candidate run.** On the candidate's own CI run, the build-normalized
  slowest shard is at most 1.25 times the median. The realized-arm roster
  check (`scripts/check-ci-shard-union.py`) stays green, so every test still
  runs exactly once.
  Its union log names neither native-build identity as refresh-due. QA
  lists by name any refresh-due test that landed after 50599092850.
- **AC-2.** Before/after table in the handoff: full-run wall and slowest
  shard wall for the two held-out runs against the candidate's run. The
  45-minute raw full-run wall is reported, not gated.

## Stop

- If the raw and corrected arms fall within 0.03 of each other, hand back
  with the table.
- Hand back with the AC-0 table if even walls need more jobs than the cap
  allows, or if the spread comes from one test long enough that no
  assignment balances it (that test then needs its own split WP).

## §1b hard-stop inventory

1. (Architect, verbatim) "speed normalization planned against a
   multi-source mean the live planner does not have (it reads one pinned
   basis, run 50114545035) — keyed on the number of sources behind each live
   weight."
