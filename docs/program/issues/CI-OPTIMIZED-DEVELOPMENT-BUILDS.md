---
id: CI-OPTIMIZED-DEVELOPMENT-BUILDS
title: "Every test and every debug build checks Ken programs with an unoptimized compiler, two to three times slower than it could be. Build Ken's own libraries with optimization in development and test builds, if that shortens a CI run"
status: active
owner: verify
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-23: \"yes, start A now and wait on B.\" Architect design DESIGN-REUSE-LIBRARY-CHECKS, evt_3hhgsymtqw5nb, package 1. Steward-framed 2026-12-23."
---

# Optimized development builds

## Objective

A full CI run finishes sooner because Ken's own libraries are compiled with
optimization in development and test builds. If no setting does that, the
package stops and changes nothing.

## Fixed inputs (main `d8563d347`)

- `Cargo.toml` builds third-party crates at level 2 in development. Ken's own
  crates stay at level 0, because `package."*"` matches dependencies only.
- **Level 0 baseline:** CI run 51421441060, full mode, on a tree close to this
  main. Its 13 test shards spent 74 minutes building and 458 minutes testing,
  added up. The longest shard took 77 minutes.
- **Checking speed (Architect):** 1.9 to 2.9 times as fast at level 1, and 2.3
  to 3.5 times at level 2.
- **Compile cost (Architect, rough):** test binaries took 2 to 4 times as long.
  Every shard builds the whole workspace, so CI pays this 13 times.
- `nextest` does not stop at the first failure, so a run with red tests still
  gives timings.

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch; do not build around it.

## Scope

`Cargo.toml`, the tests that depend on unoptimized stack use, and the CI
duration weights if the change ships. `ken-host` and `ken-runtime-support` keep
their settings. Debug assertions and overflow checks stay on.

## Deliverable

1. **Measure first.** Two commits on main, one at level 1 and one at level 2,
   for Ken's own libraries. Hand both SHAs to the Steward: the lieutenant runs
   CI on each through a draft pull request that is never merged. Use the
   baseline above for level 0. Compare the build total, the test total for tests
   in both runs, and the longest shard.
2. **Measure the local loop.** For level 0 and the better level: change one line
   in `ken-elaborator`, then run one named test. Report compile and test time.
   QA and mutation runs live in this loop.
3. **Take both results to the Architect**, who chooses the level and the crates.
   Leaving `ken-cli` at level 0 may avoid much of the compile cost. If CI gains
   and the local loop loses, the setting may apply in CI only.
4. **Ship the choice.** Give the stack-overflow rows in
   `lang_elab_native_stack_depth` depths that still overflow, and refresh the
   duration weights from the measuring run.

## Acceptance

- **AC-1.** A full CI run of the candidate is green. Its longest shard and its
  build and test total are both below the baseline's, by more than two level 0
  runs differ from each other.
- **AC-2.** The runtime support archive is byte-identical before and after.
- **AC-3.** Each changed stack-overflow row still fails when the overflow
  handling it covers is removed. A test shows that debug assertions and overflow
  checks are on in an optimized library.

## Stop

- Neither level shortens the run: report the numbers and close the package.
- A test outside the stack-depth rows changes its answer, not just its time.
- The Build step passes 15 minutes in any shard: report the number with the
  result, because the note in `Cargo.toml` says it goes to the operator.

Saving checked modules is not part of this package. The operator placed it after
the Linux ABI exit.

Checks: 4 fired: `fail-fast` is off in `ci.yml` and `.config/nextest.toml`. 6
fired: the baseline sums all 13 shards, including the catalog unit step.
