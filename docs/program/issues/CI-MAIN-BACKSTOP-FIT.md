---
id: CI-MAIN-BACKSTOP-FIT
title: "The main backstop that CI-GROUP-SCOPED-PR-RUNS added takes the whole 20-job cap on every landing, a third-party apt source can fail any audited job before it builds, and the publisher's disjoint-merge check does not treat the selector inventories as global. Fit the backstop under the cap, make the audit setup independent of third-party apt sources, and extend the disjoint global set"
status: active
owner: verify
size: M
tier: T2
gate: architect
depends_on: [CI-GROUP-SCOPED-PR-RUNS]
blocks: []
github: null
origin: "Adversary M8 hunt of b123622bb (evt_3rjnsk1b5f6na, F1 and F2) and the first backstop run 48709728656 (parity 5/5 red at apt-get update, packages.microsoft.com 403). Operator rulings: 2026-09-27 \"keep the 20-job cap; fit CI under it\"; 2026-11-15 and 2026-12-09 authorize ci.yml changes by the Verify ring. Steward-framed."
---

# Fit the main backstop under the cap

## Objective

A landing's `push` run on main and two concurrent publisher PR runs fit
under the account-wide 20-job cap together, and no audited job fails
because a third-party apt source is unavailable.

## Settled inputs (main `b123622bb`)

Anchors are perishable; if one is false on the landed base, stop and report.

- **The budget.** The backstop is the `push` run, concurrency group
  `ci-main-backstop`, not cancelled in progress (`ci.yml:18-20`). With empty
  paths the classifier selects `mode=full`, 6 language, 7 catalog, 5 parity
  and 2 Z3 jobs, plus the write job: a first wave of 20 or more. Measured at
  04:23Z 12-11: backstop 13 jobs in progress while PR #5944 held 7.
- **The apt failure.** `scripts/ci-read-audit-setup.sh:6-9` runs a full
  `apt-get update` before installing strace. Run 48709728656, job
  149730934964, exit 100 on packages.microsoft.com InRelease 403.
- **The disjoint set.** `scripts/scripted-pr-automerge.sh:799`
  `DISJOINT_GLOBAL_PATHS_RE` omits `scripts/ci-read-sets.tsv`,
  `scripts/ci-workspace-consumers.tsv` and `scripts/ci-read-audit-untraced.tsv`,
  which the selector treats as global inputs.
- **Stale text.** `scripted-pr-automerge.sh:32`, `:642-643`, `:1293-1294` and
  `scripts/ci-tested-merge.py:6` say there is no post-merge run on main.

## Deliverable

1. The backstop's job count is set so backstop plus two scoped PR runs stay
   within 20, by a reduced backstop shard count or by cadence. State the
   choice and its measured wall in the commit.
2. The audit setup installs strace without depending on third-party apt
   sources succeeding.
3. The three inventories are in the disjoint global set. The stale
   statements say what is now true.

## Acceptance

1. **Budget.** A named selector test computes the backstop's first-wave job
   count from the classifier and `ci.yml`, and asserts it plus two scoped PR
   maxima is at most 20. Setting the backstop back to the full layout turns
   it red.
2. **Apt.** With a third-party source that fails `apt-get update`
   (simulated locally or a named test of the script's source restriction),
   setup still installs strace. On the base script the same case exits
   non-zero.
3. **Disjoint.** A named publisher test (or self-test row) shows a candidate
   that changes `scripts/ci-read-sets.tsv` is refused the disjoint stale-base
   path. On base it is admitted.
4. **Hosted.** One PR run and the next main backstop are green.

## Adopted rulings (binding over the text above)

- **Split, and AC-1 replaced** (Steward `evt_4sa8nh8kdemnx`). Deliverable 1,
  Acceptance 1 and the first stop condition are withdrawn: one scoped
  crate-lib PR already reaches 20 jobs (`evt_khjtnqjjj64h`), and the operator
  accepted two PR runs sharing the cap (2026-12-08). The 20-job cap stands.
  - **Slice A:** AC-2 and AC-3, one candidate, gated by Verify QA and the
    Architect.
  - **Slice B (replacement AC-1):** the backstop's demand is bounded by what
    the landing's PR run did not cover.
    1. **Skip.** A landing whose PR run tested the landed tree with the full
       set (6 language, 7 catalog, parity, Z3) starts 0 backstop first-wave
       jobs.
    2. **Run.** A stale-base disjoint merge, or a PR run scoped below the
       full set, runs what the PR run skipped or the full set; record which.
    3. **Supersede.** A newer landing cancels an in-flight backstop.
- **Slice B gate** (Architect `evt_14kq9jchw251e`).
  - Key the skip on the tree the PR run actually tested, not the PR head.
    Measure and state which ref PR jobs check out.
  - Fail closed to the full set when no PR run is associable (direct or
    operator push), when any full-set job is missing, cancelled, skipped or
    red, or when the association cannot be read.
  - Controls: an exact-tree full-set landing gives 0; a stale-base disjoint
    landing runs; a scoped-below-full landing runs; a landing with no
    associated PR runs the full set. One mutation (compare the head tree, or
    treat cancelled as passed) turns a control red.
  - Stop and return to the Steward if the push run cannot read the
    tested-tree or job evidence.
- Candidates do not edit this frame.

## Stop conditions

- The cap cannot hold backstop plus two PRs without dropping a group from the
  backstop entirely. Return to the Steward: that is an operator budget call.
- The fix needs a self-hosted runner or a paid tier.
