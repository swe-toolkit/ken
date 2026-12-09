---
id: CI-GROUP-SCOPED-PR-RUNS
title: "Every non-catalog PR still runs both the language and the catalog shards, split 7/6 across 13 jobs. Partition the tests into groups by what a change can break, run only the groups a PR's changed paths reach, spread each group's tests across the jobs the 20-job account cap leaves free, and back the skipped groups with a full run on main after merge"
status: ready
owner: verify
size: L
tier: T1
gate: architect
depends_on: [CI-CATALOG-ONLY-TEST-SELECTION]
blocks: []
github: null
origin: "Operator 2026-12-09: break the tests into logical groups, make each PR affect one group, run only that group, split each group across the available jobs; then \"concur with recs. you may make these changes\" or delegate to verify. The recommendations it concurs with: groups follow the dependency direction, shard counts fit the account-wide 20-job cap with two publisher slots, and a post-merge full run on main is the backstop. That supersedes the 2026-10-26 no-push-run ruling recorded in the ci.yml header, and replaces Increment C of CI-CATALOG-ONLY-TEST-SELECTION. Steward-framed."
---

# Run only the test groups a PR can break

## Settled inputs (main `c9fb897c3`; anchors perishable)

- **Modes today.** `classify-paths` in `.github/workflows/ci.yml` sets
  `mode` to `doc-only`, `catalog-only` or `full`
  (`scripts/ci-doc-only.py`, `scripts/ci-catalog-only.py`). `test-shard`
  is 13 jobs; under `full`, shards 1-7 are the language lane and 8-13 the
  catalog lane (`CI_SHARD_LANE`). The tests are duration-balanced by
  `scripts/ci-duration-shard.py`.
- **The cap is account-wide.** Run 36285524404 asked for 28 jobs: 20
  started at once and the rest waited up to 499s (ci.yml comment above
  `test-shard`). The publisher runs two PRs at once. Native parity (5
  jobs), Z3 and the guard jobs share the cap.
- **The direction is one way.** The language layer is prior to the
  catalog and enforced (CI-CATALOG-ONLY-TEST-SELECTION). A catalog change
  cannot break a language test. A change to the checker (`ken-kernel`,
  `ken-elaborator`) can break catalog tests. Some tests in language crates
  read catalog files, for example `cat_kenfmt_c_capstone` walks
  `catalog/`. A test belongs to every group whose inputs it reads.
- **Design already ruled for C1.** A PR none of whose changed paths is in
  the catalog suite's build closure (`cargo metadata`, as `z3_relevant`
  does) skips the catalog tests. A `ken-runtime` or `ken-host`-only
  landing skips; one touching `ken-elaborator` or `ken-kernel` runs them.

## Deliverable

1. **Groups.** A checked partition of every test target into groups (at
   least language, catalog, runtime; AC-0 fixes the set). Each changed
   path maps to the groups whose build closure or read set contains it.
   An unmapped path, an error or an empty list gives all groups.
2. **Selection.** `classify-paths` emits the selected groups. The shard
   jobs run only the selected groups' tests, duration-balanced across the
   group's job count. The publisher accepts a run whose selected groups
   are green.
3. **Job counts.** Each group's job count is set from measured walls
   within the cap, assuming two concurrent PRs plus the fixed jobs.
   Record the point where one more job stops shortening the group's wall.
4. **Backstop.** A `push` run on `main` runs every group. It is reported,
   not a merge gate.

## Acceptance

- **AC-0 (Architect, before code).** Rule the group set and the
  path-to-group map, including tests that read another group's inputs,
  and the job count per group with the measurement it rests on.
- **AC-1 (fail closed).** The classifier self-test covers an empty list,
  an unmapped path, an error and a cross-group change; each selects every
  group it must.
- **AC-2 (replay).** On the last ten landings, each selects the groups
  the map gives. A runtime-only landing runs no catalog test, a checker
  change runs language and catalog, a catalog-only landing runs only
  catalog. A planted edit to a catalog-reading language test selects
  catalog.
- **AC-3 (measured).** One single-group PR under the new layout, with its
  run wall and queue waits reported against the last same-kind run under
  the 13-shard layout. The backstop run on main is green after it lands.

## Stop conditions

Stop and report if a group cannot be given a closed path map without
including nearly every path, or if no job count fits two concurrent PRs
under the cap without queueing.
