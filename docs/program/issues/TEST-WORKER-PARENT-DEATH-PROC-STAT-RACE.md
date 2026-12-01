---
id: TEST-WORKER-PARENT-DEATH-PROC-STAT-RACE
title: "lang_elab_worker_parent_death's process_gone panics when the watched child is reaped between opening and reading /proc/<pid>/stat, because that read fails with ESRCH and the helper treats only NotFound as gone: SPEC-GRAPHS-REACHABLE-TARGET-OR's exact candidate went red on shard 7 with the child already gone. Classify a vanished process as gone, so the rows fail only when the child persists"
status: merged
owner: language
size: S
tier: T2
gate: qa
depends_on: []
blocks: []
github: null
origin: "Lieutenant M5 red evt_jzxsv6jjjqx on SPEC-GRAPHS-REACHABLE-TARGET-OR dd9989ab3, CI run 46455802828, shard 7/7: parent_term_stops_run_child_without_forwarding panicked at lang_elab_worker_parent_death.rs:86:23, 'read child proc stat: No such process (os error 3)'. Steward attribution evt_72cz113zh7xwm: base, not the candidate. Steward-filed per COORDINATION section 2."
---

# A vanished child counts as gone

## Objective

The parent-death rows in `crates/ken-cli/tests/lang_elab_worker_parent_death.rs`
go red only when the worker child outlives its parent. A child that exits
and is reaped while the test reads its `/proc` entry counts as gone.

## Settled inputs (main `856f5e005`; anchors re-checked at release)

- **The failure.** CI run `46455802828` (PR #5637), shard 7/7:
  `parent_term_stops_run_child_without_forwarding` panicked at `:86:23`,
  "read child proc stat: No such process (os error 3)", after 0.044 s. The
  candidate touched no ken-cli path.
- **The mechanism.** `process_gone` (`:77`) reads `/proc/{pid}/stat`. It
  returns true on `NotFound` or a `Z` state, and panics on any other error.
  When the process disappears between `open` and `read`, Linux returns
  `ESRCH`. `wait_gone` (`:111`) and `stop_straggler` (`:137`) both call it,
  so every parent-death row is exposed.
- **What the rows claim.** Each row asserts the child is gone within
  `GONE_DEADLINE` after the parent dies. A vanished child satisfies that
  claim; an unreadable entry for any other reason does not.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

That test file only. No change to the worker, the lifeline pipe, the
deadlines or any row's assertion.

## Acceptance

- **AC-1.** `process_gone` treats `NotFound` and `ESRCH` (raw OS error 3)
  as gone, keeps the `Z` state rule, and still panics on every other error.
- **AC-2.** The classification is a pure function of the read result, and
  a row in the same target feeds it `NotFound`, `ESRCH`, a `Z` stat line, a
  running stat line and a third error kind (for example `PermissionDenied`),
  asserting gone, gone, gone, not gone and a panic. Returning the `ESRCH`
  arm to a panic reddens that row; restore byte-identically.
- **AC-3.** The target passes on the exact candidate with no name filter,
  re-run by QA there. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The fix needs a change outside the test file.
- A row fails for a reason other than the `/proc` read classification.

Checks: 4 fired. I read `process_gone`, `wait_gone` and `stop_straggler` on
`856f5e005` and the panic line in the run log; the helper panics on ESRCH.
8 fired. AC-2's ESRCH row fails on the base helper and passes only when the
vanished-process case is classified as gone.
