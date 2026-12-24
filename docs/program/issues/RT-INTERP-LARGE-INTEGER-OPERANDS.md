---
id: RT-INTERP-LARGE-INTEGER-OPERANDS
title: "ken run stops with an internal error when bytes_at, bytes_slice or UInt64 addition gets an integer of 2^63 or more. Accept every integer the type allows"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_59gcarjdgb0fm, older than 1ad8951c0. Reproduced by the Steward, 2026-12-23. Steward-framed 2026-12-23."
---

# Interpreter primitives accept large integers

## Objective

A primitive over `Int` or `UInt64` gives its specified answer for every value
of the type, not only for those below 2^63.

## Fixed inputs

Programs: `/workspaces/ken/tmp/interp-big-integer-operands/`; run each with
`ken run FILE -- abc`.

| program | today | specified |
|---|---|---|
| `at_max`: `bytes_at a 9223372036854775807` | `None` | `None` |
| `at_big`: one more | X0001 | `None` |
| `at_mul`, `sl_big`, `sl_neg`: computed, a length, below -2^63 | X0001 | `None` |
| `b_add`, `e_add_..805`: `add_uint64` from 2^63 | X0001 | the sum |
| `b_wrap`, `e_wrapping_..805`, `wu_sub` | X0001 | the sum mod 2^64 |

- Spec 38 §1.2: an index outside the bytes gives `None`, never a neutral. The
  registry in spec 18a: `wrapping_*` is total.
- **Cause, by reading:** in `crates/ken-interp/src/eval.rs`, the arms of
  `bytes_at` and `bytes_slice`, `checked_binop_u64` and `fixed_binop_u64` match
  `EvalVal::Int` only. A value outside the i64 range is `EvalVal::BigInt`.
- No catalog function or example passes such a number today.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

First list every primitive arm that takes an `Int` or `UInt64` operand and
matches `EvalVal::Int` only. Then repair the list through one shared reader of
the operand, not arm by arm.

## Acceptance

- **AC-1.** Each program gives its specified answer, and a true overflow of
  `add_uint64` behaves as it does today.
- **AC-2.** The handoff names every arm on the list, repaired or not, and why.
- **AC-3.** Undoing the shared reader's `BigInt` case fails a row for each
  primitive.

## Stop

A repair would change what a small operand gives.

Checks: 7 fired: the metadata package repaired one value that met this cause;
the primitives were run afterwards and still fail. 8 fired: `at_max` passes, so
the failure is at 2^63 and not in the program.
