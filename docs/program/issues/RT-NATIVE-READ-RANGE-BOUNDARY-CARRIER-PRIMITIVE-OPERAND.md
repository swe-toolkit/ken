---
id: RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND
title: "Plain readRange's native build refuses at BoundaryCarrier: a carried word reaches div_int, which is not in the native primitive set. Add div_int and mod_int to the native set with a scalar Int operand route and the spec's zero-divisor degrade"
status: ready
owner: verify
size: M
tier: T2
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT]
blocks: []
github: null
origin: "Architect ruling evt_qh3d29tfj0ce point 1 and 3 on SPENT Step 1 (thr_3561zabp33np0): plain readRange's next first refusal after SPENT-CONT, measured verbatim at SPENT handoff 8cb633350 (evt_3bdygwtd29j4d). L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-17."
---

# Native div_int and mod_int for plain readRange

## Objective

Plain `readRange` native-builds past its current first refusal, and a
program that divides a runtime `Int` builds and runs natively with output
equal to the interpreter's.

## Settled inputs (origin/main `68959d837`)

- **The refusal, verbatim (SPENT retarget).** "ObjectEmission/
  checked_process_object: unsupported runtime-IR lowering: BoundaryCarrier:
  a primitive-call operand is a specialized-only surface and a carried
  boundary word has no compile-time template for it to read; the carrier's
  ruled route is an emitted helper call". Raised by `specialized_at` /
  `specialized_ref_at` (`lowering/mod.rs:5762`, `:5782`) from
  `lowering/core/primitive.rs:455`.
- **The cause is a missing primitive, not a carrier gap.** `div_int` and
  `mod_int` are absent from `NativePrimitive::ALL` (24 entries,
  primitive.rs:60). A primitive outside the set takes the `None` route to
  `specialized_operands_at`, so a carried operand refuses there before the
  "primitive {} is not in the supported native set" arm at :458 is reached.
  Making the operand specialized would only move the refusal.
- **The contract.** `spec/10-kernel/18a-primitive-registry.md:270`:
  truncated division and remainder (`(-7) mod 3 = -1`); a zero divisor is
  never a value and degrades to panic. The interpreter oracle is
  `exact_int_divmod` (`ken-interp/src/eval.rs:2231`): panics on a zero
  divisor, else BigInt `/` and `%`. `ken-interp/tests/int_div_mod_native.rs`
  pins the interpreter side.
- **Sibling route.** `add_int`, `sub_int` and `mul_int` take
  `OperandRoute::Scalar(ScalarOperand::Int)` and `lower_int_binop` with a
  checked operation. `i64::MIN / -1` overflows the same way `checked_mul`
  can, and takes the same out-of-range path.

## Deliverable

`DivInt` and `ModInt` in the native primitive set, routed
`Scalar(ScalarOperand::Int)`, lowered with the sibling binop. A zero
divisor reaches the existing native abort path, never a value. Extend the
closed operand-route and spelling tables in `operand_table_tests`.

AC-0 to the Architect before code: name the native abort the zero divisor
takes, and confirm the overflow path for `i64::MIN / -1`.

## Acceptance

- **AC-1.** A fixture under `crates/ken-cli/tests/fixtures/` divides and takes
  the remainder of a runtime `Int` (argv length), including a negative dividend,
  and exits as the interpreter measures. Plain `readRange`'s sentinel row
  retargets to its next first refusal, quoted verbatim; the Architect expects
  the StaticArgumentRun text at `aggregates.rs:4381`
  (`RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY`).
- **AC-2.** A zero-divisor row aborts natively and panics in the interpreter;
  neither yields a value. Swapping `DivInt` and `ModInt` in the lowering reddens
  the AC-1 row. Removing `DivInt` from `ALL` restores the verbatim
  BoundaryCarrier text on the readRange row.
- **AC-3.** New test files have their `scripts/ci-read-sets.d/<test-stem>.tsv`
  rows, and CI is green.

## Stop conditions

- The zero-divisor degrade needs a runtime obligation surface native
  lowering does not have: stop to the Architect (TCB question goes to the
  operator).
- A new first refusal before `div_int` on plain readRange: report it
  verbatim, a hard stop counted on this WP's §1a.

## Hard-stop inventory

§1a count 0.

Checks: 2 fired: the refusal arm is `specialized_operands_at` on the
`None` route; its fan-in is every primitive outside the 24-entry set, so
the repair is the set membership, not the carrier. 4 fired: the
obligation is written in main's vocabulary (`NativePrimitive`,
`OperandRoute::Scalar`, `lower_int_binop`, `exact_int_divmod`), all
present at `68959d837`. 8 fired: "readRange builds past BoundaryCarrier"
alone would hold with swapped div/mod, so AC-2 adds the swap row.
