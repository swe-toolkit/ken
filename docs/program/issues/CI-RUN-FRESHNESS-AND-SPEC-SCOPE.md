---
id: CI-RUN-FRESHNESS-AND-SPEC-SCOPE
title: "Stop waiting on a CI run dispatched against a stale merge ref, and give spec-only PRs a scoped run instead of full CI"
status: merged
owner: ergo
size: M
tier: T2
gate: none
depends_on: [CI-MAIN-BACKSTOP-RETIRE]
blocks: []
github: null
origin: "Operator, 2026-12-13: frame the Adversary's #6040 stale-run gap (evt_2hj60rcpadv6y) and the classifier 'no target reached' fallback as one WP and dispatch as the Steward sees fit. Steward-framed; dispatched to the idle ergo ring, 2026-12-13 (bundle 720)."
---

# CI run freshness and spec-only scope

## Objective

Two CI-capacity defects, both scripts-only:

1. The publisher never waits on a CI run that tested a merge ref whose
   first parent is not current `origin/main`.
2. A PR that changes only `spec/` paths gets the CI jobs that read those
   paths, not the full run.

## Fixed inputs (stack on RETIRE `07f4f58c3`; anchors perishable)

If a fixed input is false at your base, stop and report the mismatch.

- **Defect 1, measured by the Adversary** (`evt_2hj60rcpadv6y`, with stub
  repro). `wait_for_current_pr_merge_ref`
  (`scripts/scripted-pr-automerge.sh:1002`) checks the API's current
  `merge_commit_sha`. Nothing ties the run it then waits on to that ref.
  A `pull_request` run tests the `GITHUB_SHA` fixed at dispatch
  (`scripts/ci-tested-merge.py` requires HEAD == GITHUB_SHA).
  - In `retrigger_ci_by_reopen` (:1059), a reopen dispatches run N while
    the ref is stale. A later poll sees the fresh ref, and :1077 then
    accepts run N.
  - The pre-wait loop (:1269) has the same shape for the run dispatched
    at PR open.
  - The cost is a wasted full CI cycle, plus up to 5 minutes of polling,
    each time this happens. Those reopens also spend the shared
    `PUBLISHER_MAX_CI_RETRIGGERS` budget.
  - Soundness is not in question: `classify_tested_run` (:684) stays the
    merge authority and catches the stale run after it completes.
- **Defect 2, measured 12-13.** `classify` in `scripts/ci_group_selection.py`
  raises `ValueError("no target reached")` (:290) when no target is
  selected and the paths are not doc-only. `scripts/ci-doc-only.py` denies
  `spec/`, so a spec-only path set raises, and the error path falls back
  to full mode.
- RETIRE (`07f4f58c3`) edits comment lines in `scripted-pr-automerge.sh`
  and deletes a branch in `ci_group_selection.py`. Stack on it, and rebase
  onto main after it lands.

## Scope

Change only `scripts/scripted-pr-automerge.sh`, `scripts/ci_group_selection.py`,
`scripts/ci_read_sets.py` or the read-set inventory if spec reads must be
registered there, and their `scripts/test-ci-*.py` / probe tests.

Do not move:
- `classify_tested_run` or the merge decision;
- the stale-base disjoint merge policy;
- `.github/workflows/`;
- the doc-only allow and deny lists.

## Deliverable

1. Accept only a run whose tested ref is the fresh one. That can mean
   tying acceptance to what the run tested (its dispatch `GITHUB_SHA` or
   recorded tested merge tree), or reopening again once the ref is fresh.
   The route is the implementer's call.
2. Map `spec/` paths to the jobs that actually read them, found by
   measurement: the read-set inventory, conformance, and spec checks. A
   spec-only PR then gets a scoped run, or a doc-class run if nothing
   reads them. Any other unreached path still fails closed to full.

## Acceptance

1. **Defect 1.** Add a probe test in which `gh pr reopen` records the
   merge ref current at dispatch and the API reports a stale ref, then
   a fresh one. The test is red on the base and green on the candidate.
   The existing publisher probes pass.
2. **Defect 2.** These classifier rows pass:
   - a spec-only path set selects the measured jobs and does not raise;
   - a spec path plus a crate path selects at least that crate's targets;
   - an unregistered non-doc path still yields full.

   Reverting the classifier change turns the first row red.
3. **Hosted.** The candidate's own PR run is green.

## Stop condition

Stop and report if a fix needs a workflow change, changes which runs the
merge decision accepts as green (as opposed to which it waits on), or
finds a `spec/` consumer that cannot be expressed as a read set.

## AC-2 closed as satisfied (Steward `evt_6mebn2qe4ng4k`)

The spec/ read-set row (`b123622bb`) already reaches every spec path; the
Defect 2 premise was unmeasured. No pins. AC-1 alone is the deliverable.
