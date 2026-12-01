---
id: RT-NATIVE-CARRIED-BYTES-PRIMITIVE-OPERAND
title: "A String read out of a recursive function's result reaches a bytes primitive such as bytes_encode as a carried operand, and native lowering refuses it with N0003 because the primitive's operand routes decode a carried Int or Bool but send everything else through specialized_operands_at, which refuses a carried word. The interpreter runs the same program. Route a carried String or Bytes operand to the bytes primitives through the emitted-helper route the refusal names, so the non-convoy control X4 and the String convoy W2' build and agree with the interpreter"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-INDEXED-CONVOY-LOWERING]
blocks: []
github: null
origin: "Architect ruling evt_66j1qzv5ejrkz on RT-NATIVE-INDEXED-CONVOY-LOWERING's L2 stop: the N0003 is a pre-existing backend gap, independent of the convoy (X4 control on main 803c21e67); Steward authorized recut (a) evt_5er1wfdsrr3vr. L1 Linux ABI program, native lowering. Steward-filed per COORDINATION section 2."
---

# Carried strings reach bytes primitives natively

## Objective

A natively built program that passes a `String` or `Bytes` value carried
out of a recursive function's result to a bytes primitive builds, runs, and
agrees with the interpreter on exit and stdout.

## Settled inputs (main `803c21e67`; Architect `evt_66j1qzv5ejrkz`)

- **The refusal.** X4, a non-indexed, non-convoy `zipS` over `Seq String`
  whose head is printed, refuses natively with N0003
  (ObjectEmission/`checked_process_object`, `BoundaryCarrier`), Display
  containing "a primitive-call operand is a specialized-only surface". The
  interpreter prints "seven" with rc 0.
- **The bounds.** X1 (a literal head over a recursive tail) and X2 (a
  literal list) build and run natively. Probes:
  `/workspaces/ken/.scratch/arch-convoy-l2-probes/` (`x1.ken`, `x2.ken`,
  `x4.ken`, `profile.json`).
- **The mechanism.** The operand reaches the primitive as
  `LoweringOperand::Carried`. In `lowering/core/primitive.rs` the Scalar
  route decodes a carried Int or Bool, and the `SpecializedOnly | Emitted
  | None` arm calls `specialized_operands_at` (`lowering/core.rs`), which
  refuses a carried word.
- **The convoy row.** After the convoy node lands, its String row W2'
  (`fixtures/rt_indexed_family/zip_string.ken`) is a pin on this refusal,
  and its doc comment names this node.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The carried-operand route for the bytes primitives, the X4 row, W2''s turn
from refusal pin to parity, and the X1 and X2 controls. No kernel, surface,
trust or closure-lane change, and no fixture rewritten so that no carried
String reaches a primitive.

## Acceptance

- **AC-0 (D0, then Architect, before code).** On the landed base, list
  every primitive whose operand route refuses a carried word, and which of
  them a carried `String` or `Bytes` reaches in X4 and W2'. The Architect
  rules the route, its census and whether it covers the other refusing
  primitives now or names them.
- **AC-1.** X4 and W2' build natively and agree with `run_program` on exit
  and stdout; X1 and X2 stay green; the convoy's W1, W3 and W4' rows stay
  green.
- **AC-2.** Revert the route: X4 and W2' refuse again with the same N0003
  text. Restore byte-identically.
- **AC-3.** Each touched test target passes on the exact candidate by
  name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The route needs a kernel, surface, trust or closure-lane change.
- AC-0 finds the carried value has no durable representation the helper
  can read without a new boundary-carrier design; report it with the
  census.

Checks: 6 fired. X4 alone carries the claim that the wall is not
convoy-specific; X1 and X2 bound it from the other side. 8 fired. The
revert returns X4 and W2' to the same N0003 text, so a fix that rewrites
the programs instead of routing the operand fails AC-2.
