---
id: RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC
title: "A native program that divides an Int by zero stops, but the starter blames \"malformed borrowed process input\". Give division by zero its own native status and its own diagnostic line"
status: active
owner: verify
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND]
blocks: []
github: null
origin: "Architect ruling evt_6699g5p9ekhpm, successor A (thr_75shgpv7p1jbj): the native div_int and mod_int WP takes the existing abort for a zero divisor, whose text names the wrong cause. L1b verify. Steward-framed 2026-12-22."
---

# Division by zero says so

## Objective

When a native program divides an `Int` by zero, its stderr names division by
zero. Today it exits 1 with "ken native trap: malformed borrowed process
input", which sends the author to the wrong place.

## Settled inputs

- **The path.** The emitted helper `ken_native_int_binop_local` returns
  status -1 for a zero divisor, `require_i64(status, 0)` returns -1, and the
  C starter (`object_linker_packaging.rs`) prints the malformed-input line for
  every -1. Every nonzero helper status reaches that one `require_i64`.
- **The model.** `RT-NATIVE-UNAVAILABLE-OP-DIAGNOSTIC` (landed `7d1b953e1`)
  gave another refusal its own status and starter line, with a pin that new
  statuses avoid the reserved codes.
- **Reachable.** `div_int n m` with a runtime `m` of 0 is ordinary checked
  Ken source.

## Deliverable

A distinct native status for a zero divisor in `div_int` and `mod_int`, and
a starter line that names division by zero. The process still exits nonzero
and no value is produced.

AC-0 to the Architect before code: the status value, and which call sites
pass the helper's status through in place of -1.

## Acceptance

- **AC-1.** The predecessor's zero-divisor rows, for both operations, assert
  the new line. Restoring -1 at the ruled site reddens them.
- **AC-2.** Malformed borrowed process input still prints its own line, and
  another failure of the same helper does not print the division line.
- CI green.

## Stop conditions

- The new status collides with a reserved code or needs a change to the
  host's status bands: stop to the Architect.
