---
id: RT-PARITY-FIXTURE-UINT64-BOUND-ARMS
title: "The two bound arms of rt_uint64_checked_bounds_stage still use closed operands, so after KERNEL-UINT8 the row uint64_checked_wrapper_admits_max_and_rejects_both_neighbors checks only the negative neighbor natively. Runtime-source both bound operands"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [KERNEL-UINT8-INT-LITERAL-COMPUTATION]
blocks: []
github: null
origin: "Adversary finding evt_6cp2qx8m7xr7k on RT-PARITY-FIXTURE-RUNTIME-SOURCED-OPERAND (landed b546f41fd): its criterion was applied to one of the three arms of the stage it edited. Runtime-owned fixture; L1b language ring builds it (operator 2026-11-27). Steward-framed 2026-12-18."
---

# Runtime-sourced bound arms for the UInt64 bounds stage

## Objective

The row `uint64_checked_wrapper_admits_max_and_rejects_both_neighbors`
(`crates/ken-cli/tests/rt_parity_native.rs:466`) claims that native code
admits `UInt64::MAX` and rejects both neighbours. It must check all three
natively, on main and after KERNEL-UINT8 lands.

## Settled inputs

- Fixture `d0_rt_parity_source.ken`, stage `rt_uint64_checked_bounds_stage`.
  The negative arm (:344) is runtime-sourced by the parent WP. The MAX arm
  (:339, `intToUInt64 18446744073709551615`) and the MAX+1 arm (:342,
  `add_int 18446744073709551615 1`) are closed.
- `intToUInt64` is `and_bool (leq_int 0 n) (leq_int n MAX)`
  (`ken-elaborator/src/conversions.rs:226`); the kernel reduces `LeqInt` on
  literals, so the MAX arm is already decided before native lowering on main.
  After KERNEL-UINT8 the MAX+1 arm is too.
- The parent WP's technique applies: derive the operand from the runtime
  source, for example `add_int MAX (sub_int rt_source rt_source)` and
  `add_int MAX (add_int 1 (sub_int rt_source rt_source))`.
- Adversary measurement: with native `lower_int_cmp` (`primitive.rs:645`)
  inverted on the KERNEL-UINT8 tip, the row passes 1/1; the runtime-sourced
  variant fails with exit 61 under invert and 62 under always-true.

## Deliverable

Runtime-source both bound operands of the stage. No change to the row's
expected outputs, the runtime, or the elaborator.

## Acceptance

- **AC-1.** The row passes on the candidate's base and on the KERNEL-UINT8 tip
  rebased onto it.
- **AC-2.** With native `lower_int_cmp` inverted, and separately forced to
  always-true, the row reddens on the KERNEL-UINT8 tip. Record the exit code
  or assertion each mutation produces, then restore.
- **AC-3.** Architect approves; CI green.

## Stop condition

Stop if runtime-sourcing an operand changes the row's expected output or
needs a runtime or elaborator change.
