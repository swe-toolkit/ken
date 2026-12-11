---
id: RT-NATIVE-SOURCE-SELECTOR-BORROWED-PARITY
title: "The native source machine's Match selector refuses BorrowedNativeValue and BorrowedOption scrutinees ('scrutinee is not a constructor value') that the generic Match emitter admits, so r3in cannot run natively. Bring the two source-machine selector seats to parity with the generic emitter for the borrowed variants"
status: active
owner: verify
size: M
tier: T2
gate: architect
depends_on: []
blocks: [LANG-NESTED-LIFTED-IH-NATIVE-USE]
github: null
origin: "Architect ruling evt_1926189q92qg5 on the LIFTED-IH B borrowed-List selector stop (evt_2fhh1wp8tzd6x): a Runtime native-lowering capability gap, prerequisite to LIFTED-IH's r3in rows, scoped to the variant class. Steward-filed per COORDINATION section 2; run on the Verify ring (L1b) because the Runtime ring's L1 queue is full."
---

# Source-machine selector parity for borrowed scrutinees

## Objective

r3in native-builds and runs at the interpreter's value. Today its build
stops in `ObjectEmission/checked_process_object` with `Match: scrutinee is
not a constructor value` at `StaticOriginId(294)`, kind
`BorrowedNativeValue`, and no object is produced.

## Settled inputs (main `cd9dac438`)

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

- **The refusing seats.** The source machine's selector refuses five
  scrutinee variants with `unsupported(LoweringCause::Fragment, "Match",
  "scrutinee is not a constructor value")`, at
  `crates/ken-runtime/src/cranelift_backend/lowering/source.rs:1932` and
  `:3127`: `RecursiveBackedge`, `BorrowedOption`, `BorrowedNativeValue`,
  `ProcessExitStatus`, `Opaque`. (At `f7ac460aa` the same seats are `:1982`
  and `:3169`.)
- **The admitting seat.** The generic Match emitter admits both borrowed
  variants (`core.rs:17205` `BorrowedNativeValue`, `:17217`
  `BorrowedOption`), through `lower_borrowed_match` (`joins.rs:1402`) and
  `lower_borrowed_option_selection` (`joins.rs:1557`). Those helpers return
  a value. The source machine owns a continuation, so it cannot simply
  delegate to them.
- **The class.** The Architect ruled this is variant parity between the
  source-machine selector and the generic emitter, not a List special case,
  and independent of LIFTED-IH's Direct-leaf transport.
- **The witness.** r3in (SHA-256 `7f7306125b48...`) and r3in-swap
  (`300cd11fb3de...`) are committed byte-identical on the LIFTED-IH B line
  at `crates/ken-cli/tests/fixtures/rt_native_nested_inductive_recursion_trap/`.
  The Architect's copies are in `/workspaces/ken/tmp/architect-r3-recovered/`.
  r3in reaches this selector only with LIFTED-IH A+C (`f7ac460aa`), so
  release this WP once A+C is on main; before that, r3in stops earlier.
  If the fixtures are not on main at release, commit them byte-identical.

## Scope

The two source-machine selector seats in `source.rs`, any continuation
plumbing they need in `lowering/`, and named tests. No change to the
generic emitter's behavior, to the checked core, or to the kernel.

## Deliverable

Both seats admit `BorrowedNativeValue` and `BorrowedOption`, lowering each
case under the match's own continuation, with the same case selection as
`lower_borrowed_match` and `lower_borrowed_option_selection`.
`RecursiveBackedge`, `ProcessExitStatus` and `Opaque` stay refused.

## Acceptance

1. **r3in runs.** A named CLI test native-builds r3in and r3in-swap. Each
   prints what `ken run` prints (17 and 99). At base, r3in stops on the
   refusal above.
2. **Wrong element is caught.** Control (ii), moved here from LIFTED-IH B:
   with `source_position` swapped, the r3in-swap row's native value
   differs from r3in's, so a selector that ignores the element would fail.
3. **Borrowed Option.** One named row whose Match on a borrowed `Option`
   reaches the source-machine seat (show the seat and kind in the test's
   trace) runs native at the interpreter's value. Reverting the
   `BorrowedOption` admission turns it red; restore byte-identically.
4. **The others stay refused.** A named test pins the refusal for one of
   `RecursiveBackedge`, `ProcessExitStatus` or `Opaque` at the
   source-machine seat.

## Adopted rulings (binding over the text above)

- **Ordinary seat only** (Architect `evt_3h4nqgp46f7nb`). Scope is the
  ordinary seat `prepare_source_match` (`source.rs:3198-3217` at
  `b123622bb`); the computational seat is out of scope.
  `RecursiveBackedge` stays refused; AC-4 pins `ProcessExitStatus` or
  `Opaque`, never `RecursiveBackedge`.
- **Acceptance reframed at the measured boundary** (Architect
  `evt_3bq1ngbb0hw8k`, Steward `evt_2y82mfhgyqf4v`; replaces AC-1 and
  AC-2). r3in's plan carries a LiftedHost slot, so it cannot run on
  selector parity alone. Do not sequence this WP behind seating; seating
  depends on it (`lowering/mod.rs:14272`).
  - **AC-1'. Transition pin.** r3in and r3in-swap, bytes and profile
    unchanged. At base: `Match: scrutinee is not a constructor value`,
    kind `BorrowedNativeValue`, at the ordinary seat. At the candidate:
    exactly `error[N0001]: ken native-build:
    ObjectEmission/checked_process_object: unsupported runtime-IR
    lowering: LiftedHostReentry: native lifted-host seating is not
    enabled`, rc 1, empty stdout, zero artifact entries. A
    MEASURED/CLAIMED/GAP comment marks it a boundary pin, retired when
    seating lands. The guard at `mod.rs:14272-14279` stays untouched.
  - **AC-2'. Executable selection, unit level.** A ken-runtime test in
    the source-machine test module drives the ordinary seat with a
    synthesized `BorrowedNativeValue` scrutinee (operand form at
    `lowering/core/tests/constructors.rs:3555-3591`) over a type with
    at least three constructors (Empty / One / Join), each case with a
    distinct result. Each tag yields its own case's result; expectations
    come from the constructed tag, not from the generic emitter.
    Mutation: always select case 0; at least two tags go red; restore
    byte-identically.
  - **AC-3** stands. If no CLI program reaches the ordinary seat with a
    borrowed Option except through a LiftedHost slot, the AC-2' unit
    form is acceptable: both arms, seat and kind traced.
  - **Moved to LANG-NESTED-LIFTED-IH-NATIVE-USE increment B:** the r3in
    and r3in-swap argv matrix (none / `alpha` / `alpha beta` at 99 / 33
    / 17) and the end-to-end fixed-case mutation.
- **Symptom inventory.** 1: the end-to-end witness's plan routes
  through a LiftedHost slot whose native seating is disabled by design.
  §1a count 1.

## Stop conditions

- Native output differs from `ken run` for any row.
- The repair needs the generic emitter, the checked core or the kernel to
  change, or a source-machine continuation cannot carry the borrowed case
  without a new runtime representation. Return to the Architect.

Checks: 2 fired: grepped `MatchScrutinee::Borrowed*` across `lowering/` at
`cd9dac438`; the refusing seats are source.rs 1932 and 3127, the admitting
seat is core.rs 17205/17217, and no third source-machine seat names the
variants. 4 fired: the witness exists as committed fixtures on the B line,
and its reach depends on A+C, which is recorded as the release condition.
