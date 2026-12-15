---
id: RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES
title: "Past the marker fix, supervisor and line_service refuse because int_to_uint16_raw is not in the native primitive set. Add the three missing fixed-width conversions, then pass close"
status: active
owner: runtime
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-RECURSIVE-MARKER-TRANSPLANT]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_7aswf07awsc3v on the MARKER-TRANSPLANT D1 stop (thr_4k5bynqppyhq2). Own hard-stop chain, starting at 0. Steward-framed, 2026-12-14."
---

# Add the missing native fixed-width conversion primitives

## Objective

supervisor and line_service get past the N0001 primitive refusal and
pass `close` with every planned context key consumed.

## Settled inputs (base `1b08ed429`)

- **The wall.** After the MARKER-TRANSPLANT fix, both rows first refuse
  with N0001 `PrimitiveCall: primitive int_to_uint16_raw is not in the
  supported native set`.
- **The gap.** `NativePrimitive`
  (`crates/ken-runtime/src/cranelift_backend/lowering/core/primitive.rs`)
  has `Uint8ToInt`, `Uint16ToInt`, `Uint64ToInt`, `IntToUint8Raw` and
  `IntToUint64Raw`. It lacks `IntToUint16Raw`, `IntToUint32Raw` and
  `Uint32ToInt`.
- **The semantics.** ken-interp `eval.rs` implements all of them as
  value identity: widening changes only the kernel type, and the
  narrowing raw casts are unchecked (callers range-check first).
- **Where it is raised.** MARKER-TRANSPLANT reports whether the N0001
  is raised inside `define_unit_bodies` or after it. Read that first.

## Deliverable

Add `int_to_uint16_raw`, `int_to_uint32_raw` and `uint32_to_int` to
`NativePrimitive`, with their operand routes and lowering, following
the existing members of the family.

## Acceptance

- **AC-1.** One native-equals-interpreter row per new primitive. Each
  is red with its primitive removed from the native set.
- **AC-2 (carried verbatim from LEDGER, Architect evt_75y0h9et0thff
  item 4, via evt_7aswf07awsc3v).**
  - **AC-2b:** with close moved back to the old seat in
    `define_unit_bodies`, supervisor reports "9 planned templates
    absent".
  - **AC-2c:** with both record sites keyed on
    `GraftedSpineFunctionScope::Predeclared(defining_unit)`, supervisor
    fails with "recursive invocation occurrence marker was consumed
    twice" at the second context.
  - **AC-2d:** `D5CloseoutMutation::SuppressLedgerEntry` on one
    context's call makes `close` report a planned key absent.
  - **Close pass:** supervisor reaches `close` and passes it with 9
    context keys `(ContinuationContext(2..10), 24)` consumed, and
    line_service with 22.
- **Re-pin.** The N0001 pins MARKER-TRANSPLANT leaves on the three
  tests are re-pinned to the measured outcome.
- **AC-3.** CI is green.

## Stop conditions

- Another wall sits before `close` on supervisor or line_service. Stop
  and report it. AC-2 then rides on the WP that first reaches `close`.
- A kernel, surface, catalog or example change is needed.

## Symptom inventory

1. A value-position lexical closure capturing a static closure argument
   in the §6 rows (fn69), refused before close — keyed on capture
   provenance (a static formal captured as a value). Ruled
   evt_2j92bd3ejnv3m: this WP lands narrowed (primitives, AC-1, re-pin
   to this wall). AC-2b/c/d, the close pass and the native-parity rows
   move to RT-NATIVE-STATIC-CLOSURE-VALUE-POSITION-BUILD.
