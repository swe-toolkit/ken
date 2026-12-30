---
id: CI-EVEN-SHARDS-AND-EARLY-TAIL
title: "A full CI run takes 52 minutes, because the slowest of 13 test jobs takes 45 and two small jobs wait for it. Plan the jobs from today's test times and start the small ones earlier"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: [CI-FEWER-BUILDS-AND-REPEATED-CHECKS]
github: null
origin: "Operator 2026-12-30: \"concur with recs on CI changes for the use of libraries\", to the Steward's proposal of the same day. CI capacity on the Verify ring: operator 2026-12-13. Steward measured run 52761929604. L1b."
---

# Even test jobs, and small jobs that do not wait

## Objective

A full run ends about 15 minutes sooner, with the same tests and at most 20 jobs.

## Fixed inputs

Run `52761929604`, 2026-12-30; `/workspaces/ken/tmp/stw-citime.MuBM/`.

- **Test jobs:** 21 to 45 minutes; the mean is 29. Job 13 took 14.2 for its build,
  17.8 for its tests and 10.2 for "Test catalog unit rows". Job 12 has 6.2 of the
  last.
- **The plan is old.** `scripts/ci_workspace_duration_basis.py` is pinned to run
  `51609854543`. The catalog unit rows are extra steps of two jobs;
  check whether the plan counts them.
- **The tail:** `native-write-partition` (5.4 minutes) and `issue-tracker` (4.3) need
  `test-shard` and start after its slowest job. The five parity jobs and the two z3
  jobs end after about 10 minutes, and their slots stay empty.
- **Runs with documents only** take 17 to 24 minutes: one test job of 11 to 18, then
  `issue-tracker`.
- **Runner speed differs** by half between jobs, and no plan can see it. A term for
  it was tried and withdrawn (`CI-SHARD-WALL-BALANCE`, `evt_63fsp8cy8z3w8`). Do not
  try it again.

## Deliverable

1. `issue-tracker` and `native-write-partition` no longer need `test-shard`. They
   start when the parity and z3 jobs are done, so that 20 jobs are never passed. In a
   run with documents only, `issue-tracker` starts at once.
2. The basis comes from the newest complete run, and the catalog unit rows count as
   load.
3. One command that makes a new basis from a run's logs, so that the next refresh is
   a small commit.

## Acceptance

- **AC-1.** On the candidate's own run every test runs once:
  `check-ci-shard-union.py` is green and unchanged.
- **AC-2.** At no time do more than 20 jobs run; the handoff has the table of starts
  and ends.
- **AC-3.** The planned load of the 13 jobs differs by at most a tenth, extra steps
  included. The run's own times are reported beside it and are no gate.
- **AC-4.** A failing small job still makes `build + test` red.

## Stop

A test would be dropped, or a job would have to be added.

`CI-SHARD-WALL-BALANCE` closes with this package. The candidate changes `ci.yml`, so
nothing else lands while it is in CI: tell the Steward one step before the handoff.
