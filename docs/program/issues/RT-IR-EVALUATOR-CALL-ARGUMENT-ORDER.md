---
id: RT-IR-EVALUATOR-CALL-ARGUMENT-ORDER
title: "The runtime-IR evaluator binds Var(0) to the first call argument, while erasure and Cranelift bind it to the last: make the evaluator use the shared convention so evaluator/native agreement on a multi-parameter call is evidence"
status: ready
owner: verify
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect residual on LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT R6, evaluator row disposition evt_10v4hg9wcy11r (2026-12-20): pre-existing, affects every multi-parameter declaration. L1b verify. Steward-framed 2026-12-20."
---

# The evaluator binds call arguments in the shared order

## Objective

The runtime-IR evaluator binds a call's arguments with the convention that
erasure and Cranelift share: `Var(0)` is the last argument. A multi-parameter
declaration call and a closure call with captures give the same observation
in the evaluator as natively. `F1RuntimeIrEvaluatorAgreement` then means
agreement on the right value.

## Settled inputs (origin/main `d377a70c5`)

- **The defect** (Architect `evt_10v4hg9wcy11r`). The `Call` arm of
  `crates/ken-runtime/src/runtime_ir_evaluator.rs` (lines 1405-1411) builds
  `call_env = args ++ captures ++ env`, so `Var(0)` is the first argument.
  Every erased declaration call puts `Var(0)` last. Measured by the language
  ring: a plain two-parameter match (`rep`, closure at `Var(1)`) misbinds in
  the evaluator whole-path, with no lift involved.
- **Evaluator consumers.** `evaluate_runtime_ir_example` is called by
  `native_execution_differential.rs`, `object_linker_packaging.rs`,
  `platform_runtime_support.rs` and the artifact API tests. `artifact/api.rs`
  (about line 278) stamps `F1RuntimeIrEvaluatorAgreement` when the native and
  evaluator observations are equal.
- **Native and the interpreter are right.** They agree with each other on
  the language ring's depth-2 row (both 5). Only the evaluator moves.

## Acceptance

- **AC-0.** Before the production edit, list every differential,
  object-linker, platform-support and artifact-API row whose evaluated
  program makes a call with two or more arguments (or captures plus
  arguments), and post the list in the WP thread. For each row, say whether
  it is latent (the result does not depend on the order) or silently wrong
  (it passes today with an `F1` stamp or an expected value that came from
  the misbinding). Fix every silently wrong row in this WP, correcting the
  expectation to the native and interpreter value.
- **AC-1.** Two rows, each red at base with an evaluator/native mismatch and
  at parity after the fix: a plain two-parameter declaration whose result
  depends on argument order, and a closure with two captures called with an
  argument, whose body reads both captures and the argument. If
  LANG-DATAGRAM-HOST-COMPUTATION-ARGUMENT has landed first, also assert the
  evaluator lane in its depth-2 lift row (expected 5).
- **AC-2.** Restoring `args ++ captures ++ env` reddens both AC-1 rows by
  name. No native or interpreter observation changes in any existing row.
- **AC-3.** Every new test has its `scripts/ci-read-sets.d/<test-stem>.tsv`
  row. CI is green.

## Stops

Hand back if:
- the fix needs a change to erasure, Cranelift lowering, the kernel or
  `catalog/`; the evaluator is the only code that moves;
- any existing native or interpreter observation changes;
- the captures' order relative to the arguments cannot be settled from the
  erasure side (how a closure body indexes captures versus params): report
  the two readings with a row that separates them.

## §1b hard-stop inventory

§1a count 0.

Checks: 6 fired: the "pre-existing, every multi-parameter declaration" claim
rests on one measured declaration (`rep`); AC-0 measures the consumer rows
before the edit. 4 fired: the `Call` arm is read at
`runtime_ir_evaluator.rs` 1405-1411 on `d377a70c5`.
