---
id: LANG-CATALOG-SOURCE-DEPTH-STACK-OVERFLOW
title: "The catalog evidence-frontier row aborts with a native stack overflow on Sha256.ken.md, a valid package of ordinary size. Some Rust walk recurses on a source-controlled depth. Name it from a real backtrace, then make it iterate or refuse with a structured error"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [SPEC-DATA-BINARY-SHA256]
github: null
origin: "SHA256 AC-1 r1 and r2 9ce798729 both withdrawn on the same row's stack overflow (CI run 49750808389, job 153261848857; Steward evt_4b16h6q9exycv). Architect ruling evt_74qx6cj8ahw4t: a crates defect, not a catalog reshape. L1b language, operator 2026-11-22 and 2026-11-27. Steward-framed 2026-12-16."
---

# A deep package is checked or refused, never aborted

## Objective

Every walk that the catalog evidence-frontier row reaches handles a
source depth well past what `Sha256.ken.md` needs. It does so at the
default test-thread stack: it returns Ok or a structured refusal and
never aborts.

## Settled inputs (Architect `evt_74qx6cj8ahw4t`)

- **The failure.** At SHA256 AC-1 r2 `9ce798729`,
  `r_layer_tests::cat_lang_mod_catalog_evidence_frontier::catalog_evidence_frontier_is_closed_and_honest_part_3_of_4`
  aborts with `has overflowed its stack` (SIGABRT after 443 s) on CI run
  49750808389, job 153261848857. r1 failed on the same row at Suc-depth 64.
  r2 reshaped the package to 8x8 and failed there anyway.
- **The source is lawful.** `Sha256.ken.md` has 64 round-constant words and
  32-element lists, a size an ordinary package reaches. The package keeps
  its approved r2 shape. This WP does not change it.
- **Fan-in, not assumed site.** The row reaches `discover_units`,
  `observe_strict`, the legacy elaboration in `build_census`, and the kernel
  check. Parser, elaborator and kernel conversion are all candidates. "The
  frontier walk recurses on package depth" is a hypothesis.
- **Precedent.** `LANG-ELAB-NATIVE-STACK-DEPTH` (merged) closed the class
  for elaborator term walkers on deep goals. If AC-0 lands in a walker that
  WP covered, report why its guard did not reach it.

## Order of work

1. **AC-0, measurement only.** Reproduce part_3 at `9ce798729` with
   `RUST_MIN_STACK` unset, at nextest's default test-thread stack. Name the
   recursive function or functions on the overflowing stack from a real
   backtrace (for example gdb `bt` on the abort). Name the source property
   it recurses on: Suc nesting, list length, declaration count or import
   depth. Report the measured threshold, then stop to the Architect if the
   site is outside the parser or elaborator, or if it merges with the
   Architect's held parser depth-overflow carry.
2. **Implementation** at the site AC-0 names.

## Acceptance

- **AC-1.** The named walk iterates (an explicit stack) or bounds its depth
  with a structured error, not a crash. A synthetic fixture that does not
  depend on Sha256 exceeds the AC-0 depth by at least 4x and loads at the
  default stack with no stack provisioning.
- **AC-2.** A mutation that restores the recursion reddens that fixture
  row. Name the row and its assertion.
- **AC-3.** Every new test has its `scripts/ci-read-sets.tsv` row. CI is
  green.

## Stops

Hand back if:
- the fix only raises a stack (`RUST_MIN_STACK`, `Builder::stack_size`);
  see the `stated-stacks` skill;
- the fix touches `catalog/`;
- the site is in the kernel (TCB growth is an operator fork).

Checks: 2 fired: the SIGABRT sits on the part_3 row, whose fan-in is four
walks (Architect); AC-0 names the frame instead of assuming one. 8 fired:
"a reshape passes CI" is a proxy that a failing configuration also produces
at a lower depth (r1, r2); the witness is a synthetic depth 4x the measured
threshold. 9 fired: stack provisioning moves with the seat environment, so
AC-0 and AC-1 pin `RUST_MIN_STACK` unset.
