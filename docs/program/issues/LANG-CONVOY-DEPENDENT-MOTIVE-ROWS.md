---
id: LANG-CONVOY-DEPENDENT-MOTIVE-ROWS
title: "LANG-CONVOY-DEPENDENT-MOTIVE-BODY-VIEW landed without its AC-1 row, so reverting either accepting arm reddens nothing. Add the positive and boundary rows that pin both arms"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [LANG-CONVOY-DEPENDENT-MOTIVE-BODY-VIEW]
blocks: []
github: null
origin: "Adversary gap report evt_4ym46fa9aapmm on squash 08bec6b5e; the landed frame's AC-1 (decision_min as a row, exec = run at rc 12) is absent from the tree. Steward-framed, 2026-12-16."
---

# Rows that pin the dependent-motive convoy arms

## Objective

The two arms that CONVOY added (the checked-core body view accepting the
dependent motive, and the erased Ω constructor field in native lowering)
each have a row in the tree that goes red when the arm is reverted.

## Settled inputs (main `f2ed3941d`)

- **The landing is unpinned.** Squash `08bec6b5e` touched only
  `checked_core.rs`, `compiler_driver.rs` and `erasure.rs`; at main,
  `decision_min`, `ParameterIrrelevant` and `erased_constructor_field`
  have no hit under `crates/*/tests`, `examples/`, `conformance/` or
  `catalog/`.
- **Measured shapes** (Adversary, pre-landing and landed binaries):
  - p1, a motive `Tag (g b)` whose only parameter-mentioning field is
    `Equal Nat n n`: refused E0075 `unsupported_dependent_motive` before;
    native exits 27 and 23 (no argument, one argument) after, equal to
    `ken run`.
  - p3, 1024 such values under GC pressure: refused E0079
    `erased_omega_subterm_reached_computation` before; exits 24 and 22
    after, equal to `ken run`.
  - p4, the Ω field replaced by a Type-sorted `Wrap n`: refused
    `unsupported_dependent_motive` before and after (the boundary).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** decision_min (the landed frame's row, exit 12), p1 and p3 as
  native rows with exec equal to `ken run`; p4 as a refusal row naming
  `unsupported_dependent_motive`. Each new test file has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row.
- **AC-2.** Revert the body-view arm: decision_min and p1 go red. Revert
  the erased-field arm: p3 goes red. Name the row and assertion each
  time, then restore byte-identically.
- **AC-3.** Full CI is green on the exact candidate.

## Stop

Hand back if a row needs a compiler change to pass, or if a revert
reddens no row.
