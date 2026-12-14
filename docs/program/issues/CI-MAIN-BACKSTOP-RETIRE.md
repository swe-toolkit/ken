---
id: CI-MAIN-BACKSTOP-RETIRE
title: "Stop running CI on pushes to main; PR runs are the only CI"
status: merged
owner: verify
size: S
tier: T2
gate: none
depends_on: []
blocks: []
github: null
origin: "Operator, 2026-12-13 18:4xZ: the project is pre-usage, so the full run on merge to main is not needed. Landings are frequent enough that a defect that appears only on main because two branches conflict will surface quickly and is easy to isolate among recent merges. Retiring it reduces contention for the repository's GitHub runner allocation."
---

# Retire the main push backstop

## Objective

A landing on `main` starts no `CI` workflow run. The `pull_request` run stays
the only CI, with the same jobs, gate and required checks as today.

## Fixed inputs (main `e69d368fd`)

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

- **Operator ruling** (origin above). This supersedes the backstop that
  `CI-MAIN-BACKSTOP-FIT` fitted under the cap. Stale-base disjoint merges and
  scoped PR runs no longer get a post-merge check on main. The operator
  accepts that.
- **Cost measured 12-13.** Every landing starts a `push` run of the 28-job
  layout: 488 to 507 runner-minutes for a completed run, and about 270 for a
  run cancelled by the next landing. That is 23 to 31 runs a day since 12-11.
  Since then, job queue wait has gone from 0 to 22-33 minutes, and full PR
  wall time from 38-49 to 55-68 minutes.
- **The trigger.** `.github/workflows/ci.yml:15-16` has `push: branches:
  [main]`. The concurrency group at `:19-21` branches on `push`.
- **The backstop machinery.**
  - The `Read PR coverage for the landed tree` step (`ci.yml:46-54`) and the
    `CI_MAIN_BACKSTOP_SKIP` env (`:59`).
  - The `test-ci-main-backstop.py` gate (`:79`).
  - The `backstop_evidence_failed` output (`:32`) and its final-gate check
    (`:925-928`).
  - `scripts/ci-main-backstop.py` and `scripts/test-ci-main-backstop.py`.
- **Stale text.** These lines describe a push backstop that will no longer
  exist:
  - `ci.yml:9-10`;
  - `scripts/ci-tested-merge.py:9`;
  - `scripts/scripted-pr-automerge.sh:32`, `:642`, `:794` and `:1536-1537`
    (`:1445` at `e69d368fd`).

## Scope

Change only `.github/workflows/ci.yml`, the two backstop scripts (delete them),
the stale comment lines named above, and the dead `backstop-covered` branch in
`scripts/ci_group_selection.py:320-323` (delete it and dedent its `else` body;
Steward scope amendment `evt_y99rxcamenz3`). Review route: QA, leader Decision,
Steward; no Architect review (`COORDINATION.md §8a`, scripts and workflow only).

Do not move:
- the `pull_request` job graph, the classifier, or scoped-run selection;
- the `Record tested merge tree` step and its artifact. The publisher's
  tested-base gate requires them;
- `build-ci-base.yml`;
- the publisher's merge logic. Only its comments change.

## Deliverable

Remove the `push` trigger and the backstop machinery. Simplify the concurrency
group to the PR form. Make the stale comments true. One commit.

## Acceptance

1. **No push run.** `ci.yml` parses as YAML and has no `push` trigger. Nothing
   in `.github/` or `scripts/` references `ci-main-backstop`,
   `CI_MAIN_BACKSTOP` or `backstop_evidence_failed`. Restoring the `push`
   block alone makes this check fail.
2. **PR gate unchanged.** Compare the sorted job ids, the `needs:` lists of the
   final gate job, and every `check` line in it, before and after. They are
   identical apart from the removed backstop check. The remaining
   `scripts/test-ci-*.py` gates pass locally.
3. **Hosted.** The candidate's own PR run is green with the classifier's
   normal job set. After landing, the landing commit has no `push` run, which
   the lieutenant confirms at M8.

## Stop condition

Stop and report if anything besides the backstop consumes a `push` run's
output or artifact, such as a publisher check, a status the branch protection
requires, or the `ci-tested-tree` artifact being read on `push`.
