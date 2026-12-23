---
id: RT-NATIVE-INT-TO-UINT64-RAW-CARRIED-OPERAND
title: "A carried Int reaching int_to_uint64_raw refuses at BoundaryCarrier: give the primitive a carried-operand route that keeps the big-Int case exact, so a native program can pass an argv-derived offset to readAt"
status: merged
owner: verify
size: M
tier: T2
gate: architect
depends_on: [RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY]
blocks: []
github: null
origin: "Architect residual on CAPACITY B approval evt_70nf15tvae8yt (thr_3y5c5tqjdkn89): pre-existing on f27f7b903, not introduced by B; successor for the Steward to frame. L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-18."
---

# Carried operand for int_to_uint64_raw

## Objective

A native program that passes a carried (argv-derived) `Int` offset to
`readAt` builds and runs with output equal to the interpreter's, and an
`Int` beyond 64 bits stays exact as it does today.

## Settled inputs (origin/main `926050a19`)

- **The refusal.** `NativePrimitive::IntToUint64Raw` routes
  `OperandRoute::SpecializedOnly` (`lowering/core/primitive.rs:133`, table
  `:202`). That route goes to
  `specialized_operands_at(&lowered_args, "a primitive-call operand")` (`:455`,
  defined `lowering/mod.rs:5809`), whose `specialized_ref_at` refuses a carried
  boundary word with the BoundaryCarrier text. CAPACITY B's QA hit it with a
  carried-Int fixture and moved the fixture to a frame-local Int
  (`evt_5nx1c4bp897v3`).
- **Why SpecializedOnly.** The row
  `int_to_uint64_raw_preserves_the_exact_big_native_int`
  (`lowering/core/primitive/tests.rs`) shows the operand can be a big Int, which
  a scalar word cannot carry. Routing it `Scalar(ScalarOperand::Int)` like the
  16- and 32-bit siblings CAPACITY B added would lose that case.
- **The contract.** `spec/10-kernel/18a-primitive-registry.md:613-614`:
  `int_to_*_raw` is the unchecked raw floor under the derived, range-checked
  `intToIntN`; the interpreter arm (`ken-interp/src/eval.rs:2596`) returns its
  argument unchanged.
- **Today's failure is closed.** A carried offset to `readAt` is a build error,
  not a miscompile (Architect, same post).

## Deliverable

A carried-operand route for `int_to_uint64_raw` that accepts a carried
`Int` and keeps the specialized big-Int path. AC-0 to the Architect before
code: name the route (a scalar arm guarded on the operand's
representation, or an emitted helper), and the row that proves the big-Int
case still takes the exact path.

## Acceptance

- **AC-1.** A fixture under `crates/ken-cli/tests/fixtures/` reads a file at an
  offset parsed from argv through `readAt`, and its native output is byte-equal
  to the interpreter's. The existing big-Int row stays green.
- **AC-2.** Restoring `SpecializedOnly` for `IntToUint64Raw` reddens the AC-1
  row with the BoundaryCarrier text, quoted.
- **AC-3.** New test files have their `scripts/ci-read-sets.d/<test-stem>.tsv`
  rows, and CI is green.

## Stop conditions

- The route needs a representation fact the carried word does not carry:
  stop to the Architect.
- A different first refusal on the AC-1 program: report it verbatim, a
  hard stop counted on this WP's §1a.

## Hard-stop inventory

§1a count 0.

Checks: 2 fired: the refusal arm is the `SpecializedOnly | Emitted | None`
dispatch to `specialized_operands_at`; its fan-in is the route table, and
only `IntToUint64Raw` among the raw narrowings still routes there after
CAPACITY B. 8 fired: "the fixture builds" alone would hold if the big-Int
case silently truncated, so AC-1 keeps the big-Int row green and AC-2
proves the route is what moved.
