---
id: CI-FEWER-BUILDS-AND-REPEATED-CHECKS
title: "Every test job links over a thousand test programs, and tool tests check the same Ken modules again and again. Measure what fewer programs, saved checks and compiled libraries give, and build what pays"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [CI-EVEN-SHARDS-AND-EARLY-TAIL, RT-NATIVE-BUILD-LOADS-SAVED-MODULES]
blocks: []
github: null
origin: "Operator 2026-12-30: \"concur with recs on CI changes for the use of libraries\", to the Steward's proposal of the same day. L1b."
---

# Fewer builds and fewer repeated checks in CI

## Objective

The build and test phases of a CI test job get shorter by using what Ken now has:
saved checks and compiled libraries. The same tests run and the same faults turn them
red.

## Fixed inputs

Run `52761929604`; `/workspaces/ken/tmp/stw-citime.MuBM/`.

- 430 job-minutes: 148 build the same tests 13 times, 194 run tests.
- A build phase is 9 to 15 minutes. In September it was 3.5 to 5, and
  `CI-TEST-BUILD-PER-SHARD` was stopped on those numbers. There are now 1,074 test
  files in `ken-cli` and `ken-elaborator`, each its own program.
- Test time by kind, added up over tests that run four at a time: coreutils tools 211
  minutes, other catalog and application tests 196, native compiler 182, the rest
  103.
- `tests/support/recorded_rows.rs` checks the tool inside each test process, and
  nextest gives each test its own process. Whether it uses saved checks is to be read
  first.

## AC-0: measure, then the Architect rules

For each of the three: what a job would save, on one job's test list, locally.

1. **Fewer test programs:** several files in one, with the names that selection,
   lanes and read sets depend on.
2. **Saved checks:** one store for each job, filled once.
3. **Compiled libraries:** tests that build natively take catalog modules from a
   library instead of compiling them.

## Acceptance

- **AC-1.** Only what saves at least two minutes of a full run is built; the rest is
  reported and closed.
- **AC-2.** A fault in the checker must not hide behind a store: each catalog module
  is still checked from its source at least once in every full run, and a planted
  fault in the checker turns the run red.
- **AC-3.** The read audit still sees every file that a test depends on.
- **AC-4.** The test names stay, or a table maps each old name to its new one.

## Stop

A saving needs a test to be dropped or a population to be narrowed.
