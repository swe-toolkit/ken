---
id: CI-DURATION-SHARD-UNMEASURED-SELECTION
title: "The CI duration planner exits when none of a scoped selection's tests has a timing row, so the shard plans nothing, runs no test, and the PR goes red. Plan an unmeasured selection with a default estimate instead"
status: merged
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: [APP-COREUTILS-CUT-LF-DELIMITER]
github: null
origin: "Steward attribution evt_6wt72mv5ahqzp of CUT-LF M5 red, run 49246267427 job 151505212184. Steward-framed, 2026-12-14."
---

# CI planner: plan a selection with no timing rows

## Objective

A scoped PR run whose selected tests have no live timing rows plans
and runs those tests. CUT-LF `2e3fc9a48` can then land.

## Settled inputs (measured at `1258ae5ee`)

- **The failure.** `resolve_duration_sources` in
  `scripts/ci-duration-shard.py` raises `SystemExit("cannot estimate
  unmeasured tests without any live timing rows")` at lines 269-270
  when `measured_live` is empty. Its binary, crate and global-median
  fallbacks all derive from measured rows, so none is available.
- **The trigger.** CUT-LF's scoped selection (`ken-cli` targets
  `cat_coreutils_cut`, `console_exec`, `signal_group_late_copy`,
  catalog lane, shard 2/2) had no timing rows. The planner exited 1,
  `selected-2.json` and `workspace-nextest-2.log` were never written,
  and the read-audit step and `verify-realized-shard-union` then
  failed on the missing files. No test ran.
- **Not a flake.** The planner is deterministic over its timing
  sources, so a same-SHA retry is expected to fail the same way.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

When no live test has a measured row, the planner assigns a stated
default per-test estimate and plans normally. The Architect's AC-0
confirms the default and that measured selections plan unchanged.

## Acceptance

- **AC-0.** The Architect rules the default estimate and where it is
  stated.
- **AC-1.** A planner unit row with a non-empty live inventory and
  zero matching timing rows writes a selection covering every live
  test. Existing planner rows stay green and plan byte-identically.
- **AC-2.** Restoring the `SystemExit` reddens the AC-1 row.
- **AC-3.** Full CI is green on the exact candidate. CUT-LF
  `2e3fc9a48` is then re-released on the publisher.

## Stop conditions

- The fix needs a workflow-file change beyond the planner script:
  report to the Architect first.

Checks: 8 fired: a fix that skips planning an empty-measured selection
would also stop the exit, so AC-1 checks that every live test is
assigned, not only that the planner returns 0.
