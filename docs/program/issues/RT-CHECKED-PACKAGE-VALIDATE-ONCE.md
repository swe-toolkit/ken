---
id: RT-CHECKED-PACKAGE-VALIDATE-ONCE
title: "The IH collector and the host declaration-closure walk call the raw body-view API once per declaration, and each call re-checks the package header, coherence and fingerprints. Validate each immutable package once per traversal through ValidatedCheckedCorePackage, as the closure index already does, with a fresh witness after a rewrite"
status: merged
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-04: compiler architecture review (docs/COMPILER-ARCHITECTURE-REVIEW-REPORT.md, sampled at ff6f0a4ba), \"create WPs for the findings\". Report finding 5. Steward-filed per COORDINATION section 2."
---

# Each traversal validates its package once

## Objective

The IH collector and the host declaration-closure walk each validate
their immutable checked package once, then read bodies through the
validated witness. Selected views and artifact identities do not change.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- The collector loop (`compiler_driver.rs:2286`) and the declaration walk
  (`erasure.rs:317`) call the raw body-view API per declaration.
- `ValidatedCheckedCorePackage` and the internal body-view API are at
  `checked_core.rs:1453`. The closure index already reuses them
  (`compiler_driver.rs:5999`).
- A normalized package after a rewrite needs a fresh witness.
- **Measured on `wc` and `mv`** (main `638570e0c`): `wc` takes 394 body views
  and `mv` 296, each checking the whole package. In a family of programs, 16
  files took 619 checks and 22.5 s; with one check per traversal, 7 checks and
  0.85 s. Notes: `/workspaces/ken/tmp/language-wc-build/NOTES.md`.
- Build this on one branch with `RT-NATIVE-PLANNER-REPEATED-WORK`, with one
  Decision.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The two traversals. Public validation and per-target selection checks
stay. No kernel, surface, spec or catalog change.

## Acceptance

- **AC-1.** For a fixture with several reached declarations, a counted
  row shows each traversal validates once. Selected views and artifact
  identities are equal before and after.
- **AC-2.** The body-view stale-package test (`checked_core.rs:7456`),
  the closure-index controls and the applicable `nc14_data_match_lowering`
  rows pass by name. Stale target selection and a malformed raw package
  still fail their existing checks.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.
  Elapsed-time savings are reported only if timed.

## Stop conditions

- A traversal reads a package that changes between declarations.
