---
id: RT-NATIVE-STRICT-FAULT-ORDER
title: "The native compiler drops or delays work that can fault. A division by zero nobody reads disappears, and one that is read happens after output the interpreter never prints. Keep strict work that can fault, in its original position"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND, SPEC-UNREAD-FAULT-OBSERVABILITY]
blocks: []
github: null
origin: "Architect AC-2 review evt_2sytf4j0q47ah on SPEC-UNREAD-FAULT-OBSERVABILITY (thr_hk8f1x6bd4w3), measured with probe 24322b61d. L1b verify. Steward-framed 2026-12-22."
---

# Native programs fault where the interpreter does

## Objective

A native program faults if the interpreter does, and performs exactly the
effects the interpreter performs before that fault.

## Settled inputs

Measured by the Architect on a native build that has `div_int`:

| Program, divisor 0 | Interpreter | Native today |
|---|---|---|
| the quotient is never read | fault | exit 0 |
| the quotient is read | fault | fault |
| the quotient is read after a write of `x` | fault, no output | prints `x`, then faults |

A `let` read in only one branch is also lost when the other branch is taken.

- **Site 1.** `normalize_runtime_body` (`omega_erasure.rs:392`), called from
  `compiler_driver.rs:3262`, substitutes `let` bindings away before erasure
  and lowering. Keeping only unread bindings is not enough: the third row
  would stay wrong.
- **Site 2.** `lower_checked_host_computation` (`erasure.rs`) refuses a kept
  `let` with "normalized HostIO body is neither identity-checked Ret nor
  Vis". It needs a `let` arm.
- **The probe.** `24322b61dc025a21166f8c3ec96b6e60ce7990b8`, branch
  `architect/unread-fault-probe`, 44 lines, repairs all three rows. It is
  evidence, not the repair.
- **Known gap in the probe.** A fault reached by unfolding a helper, or
  passed as an argument, still comes after the write.
- **Not measured.** Faults in constructor fields and in recursive calls, and
  the build-time and run-time cost of keeping more work.

The rule is the one `SPEC-UNREAD-FAULT-OBSERVABILITY` lands in `42 §2` and
`45 §4`. Resource exhaustion is outside it.

## Deliverable

Native lowering keeps every strict computation that can fault, in source
evaluation order, for `let` bindings, function arguments, constructor fields
and calls to helpers and recursive functions.

**AC-0 to the Architect before production code.** Measure the unmeasured
shapes and the cost first, on the probe. The Architect then rules how the
compiler decides that a computation can fault, and where the kept work goes.

## Acceptance

- **AC-1.** One native row for each shape: `let`, `let` read in one branch,
  argument, constructor field, helper call, recursive call. Each has a write
  after the fault and must fault with empty stdout, as the interpreter does.
  The same binary with divisor 2 completes with the interpreter's output.
- **AC-2.** The conformance cases of the spec WP pass in both lanes.
- **AC-3.** A fault in an untaken branch still does not happen. Reverting each
  repair site alone reddens a named AC-1 row.
- **AC-4** (Architect, `evt_39dhwz72909wk`). A program with no surviving
  runtime divisor has identical normalized bodies at base and candidate. The
  rows name `line_service`, `supervisor`, `tree_mirror`, `expand` and `fold`.
  For each program whose bodies change, bytes and CPU time are recorded at
  both, and programs in `examples/` grow by at most 5% in bytes. Code size is
  not measured for `line_service` and `supervisor`, which do not build
  natively on main.
- `trusted_base()` is unchanged and CI is green.

## Stop conditions

- The repair would change kernel conversion or a fault-free result.
- Keeping the work makes a program that builds today refuse: hand off the
  refusal verbatim. One shape is accepted, `hoststuck.ken`: a `let` binds a
  host computation chosen by a `match` that can fault, and reads it only
  after a write. It is pinned as a refusal row with `E0079`.
- The shapes need separate mechanisms: hand off the finished ones as a cut.
