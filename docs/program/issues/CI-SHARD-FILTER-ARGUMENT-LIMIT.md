---
id: CI-SHARD-FILTER-ARGUMENT-LIMIT
title: "A CI test shard whose duration-bin filter exceeds 128 KiB fails before running any test with Argument list too long, because the filter is one argv string and ci-duration-shard.py guards it against ARG_MAX/4 (512 KiB) instead of the kernel's per-string limit: SPEC-GEOMETRY-MANHATTAN-TRANSLATE's exact candidate went red on shard 7 with no test failure, and any candidate that adds tests can tip a bin over. Make every shard's selection reach nextest within the per-argument limit, with the union of the shards unchanged"
status: merged
owner: language
size: S
tier: T1
gate: qa
depends_on: []
blocks: []
github: null
origin: "Lieutenant M5 red evt_23n7f3wjtjx6x on SPEC-GEOMETRY-MANHATTAN-TRANSLATE 8a80b552e, CI run 46324901277: shard 7/7 `scripts/run-ci-shard.sh: Argument list too long`, exit 126, before nextest ran. Operator 2026-09-27: \"keep the 20-job cap; fit CI under it.\" Operator 2026-11-15: permission to change ci.yml, or to delegate. Steward-filed per COORDINATION section 2."
---

# Shard filters fit the per-argument limit

## Objective

Every CI test shard runs its planned selection, however long its filter
grows, and the union of the shards is unchanged. A shard never fails at
`execve` with `Argument list too long`.

## Settled inputs (main `083c35044`; anchors re-checked at release)

- **The failure.** CI run `46324901277` (PR #5623): the `Test` step of
  `test shard 7/7` failed with `scripts/run-ci-shard.sh: Argument list too
  long` and exit 126. `workspace-nextest-7.log` was never written, so the
  timing artifact and `verify-realized-shard-union` failed after it. The
  other shards passed, and no test failed.
- **The mechanism.** `ci.yml:391-396` passes the whole bin expression as
  one argument: `"$(<duration-filters/bin-N.expr)"`. `run-ci-shard.sh`
  hands it to `cargo nextest run -E "$filter"`. Linux refuses any single
  argv or envp string over `MAX_ARG_STRLEN`, 32 pages (131,072 bytes),
  whatever the total `ARG_MAX`.
- **The guard is the wrong limit.** `ci-duration-shard.py:721-725` refuses
  a bin whose filter exceeds `os.sysconf("SC_ARG_MAX") // 4`. On a 2 MiB
  `ARG_MAX` that is 524,288 bytes, four times the per-string limit, so a
  128 to 512 KiB filter passes the planner and fails at the shard.
- **Each term names one test.** A bin's filter is the `|`-join of
  `(binary_id(=B) & test(=T))` terms (`:702`), so its length grows with
  the bin's test count.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`scripts/ci-duration-shard.py`, `scripts/run-ci-shard.sh` and the `Test`
step of `.github/workflows/ci.yml`, with their tests. No change to the
shard count, the job count, the duration model, or which tests a shard
selects.

## Acceptance

- **AC-1, the selection reaches nextest.** A bin whose filter exceeds
  131,072 bytes runs every planned test. For example, the selection can
  travel as several `-E` filtersets, each under the per-string limit, which
  nextest unions; or it can travel in a file. The implementer picks the
  route and states it.
- **AC-2, the guard names the real limit.** The planner's guard checks
  each string the shard passes against the per-string limit, not
  `ARG_MAX // 4`. A test feeds a synthetic bin of 200,000 bytes. On the
  candidate it plans and every string reaching the shard is under 131,072
  bytes. On the base the old guard admits it as one string over that
  limit.
- **AC-3, the union is unchanged.** On one inventory, the candidate's
  shards select exactly the base's tests, bin by bin.
- **AC-4.** Full-workspace CI is green on the exact candidate, and
  `verify-realized-shard-union` passes.

## Stop conditions

- The fix needs another shard or job against the 20-job cap.
- The fix changes the duration model or a test's bin.

Checks: 4 fired. I read the `Test` step, `run-ci-shard.sh` and the guard at
`ci-duration-shard.py:721` on `083c35044`; the guard uses `ARG_MAX // 4`.
8 fired. AC-2's synthetic bin sits between the per-string limit and the old
guard, so a repair that only raises or lowers a number without changing how
the selection travels fails AC-1.
