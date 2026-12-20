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

## Acceptance

- **AC-0.** From the phase timings of runs 50574794826 and 50576612358,
  attribute each shard's wall to its phases. Name the term the planner
  misses. Post the table in the WP thread before changing the planner.
- **AC-1.** The planner charges that term. On the candidate's own CI
  run, the slowest shard's job wall is at most 1.25 times the median
  shard wall. The realized-arm roster check
  (`scripts/check-ci-shard-union.py`) stays green, so every test still
  runs exactly once.
- **AC-2.** Before/after table in the handoff: full-run wall and slowest
  shard wall for the two runs above against the candidate's run.

## Stop

Hand back with the AC-0 table if even walls need more jobs than the cap
allows, or if the spread comes from one test long enough that no
assignment balances it (that test then needs its own split WP).
