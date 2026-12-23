---
id: RT-NATIVE-LIST-FOLD-READAT-OFFSET-OWNERSHIP
title: "A program that folds bytes_to_list of an argument into a readAt offset fails to build natively: the planner has no ownership record for the synthesized Nil under a continuation specialization"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-INT-TO-UINT64-RAW-CARRIED-OPERAND]
blocks: []
github: null
origin: "Architect ruling evt_2h6fxthae37qe on RT-NATIVE-INT-TO-UINT64-RAW-CARRIED-OPERAND (thr_5mqzc1c11x4dt): the second refusal of witness w1 once the predecessor's route is fixed. L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-21."
---

# A multi-digit argv offset reaches readAt natively

## Objective

A native program that parses a decimal argument of any length by folding
`bytes_to_list`, then reads a file at that offset, builds and runs with output
equal to the interpreter's. After the predecessor only an offset taken from
`bytes_at` does.

## Fixed inputs

Measured by the Architect at `509c2f7d7` with the predecessor's one-line route
change applied. Treat anchors as perishable. If a fixed input is false on the
landed base, stop and report the mismatch; do not build around it.

- **The program.** The predecessor's AC-1 fixture with its parse replaced by:

  ```
  fn digits_value (acc : Int) (xs : List UInt8) : Int =
    match xs {
      Nil |-> acc;
      Cons d rest |-> digits_value (add_int (mul_int acc (10 : Int))
        (sub_int (uint8_to_int d) (48 : Int))) rest
    }
  fn parse_offset (text : Bytes) : Int =
    digits_value (0 : Int) (bytes_to_list text)
  ```

- **The refusal, verbatim.** `native static transition planner invariant
  failed; please report this compiler bug: synthesized aggregate use has no
  planned ownership record for owner
  Specialization(ContinuationSpecializationId(0)), seat StaticOriginId(1346),
  path SynthesizedAggregatePath { root: PrimitiveResult, steps:
  [Alternative(0)] }, and role Constructor(Fixed(ListNil))`. Raised at
  `planning/static_transition/aggregates.rs:12069`.
- **It needs both halves.** The same list parse with a literal offset passed to
  `readAt` builds. So does `readAt` with the `bytes_at` parse.
- **The value is the `Nil` that `bytes_to_list` produces**, not the raw integer
  primitive.
- **Repair hypothesis, not confirmed.** `inline_synthesized_seat_emission_owners`
  (`planning/static_transition.rs:966`) may omit the continuation-specialization
  owner for that seat. `aggregates.rs` reads it at :6483, :6555, :6589, :11648
  and :11650.

## Scope

`crates/ken-runtime/src/cranelift_backend/planning/` and one fixture with its
test row. The kernel, the interpreter and `catalog/` do not change.

## Deliverable

The missing owner planned, so the program builds. AC-0 to the Architect before
code: the owner set the function returns for this seat against the set that
uses it, and the repair at the authority rather than at the failing use.

## Acceptance

- **AC-1.** The program is a fixture under `crates/ken-cli/tests/fixtures/` and
  its native output equals the interpreter's at offsets 0, 3 and 12, and at one
  past the end of the file.
- **AC-2.** Reverting the repair reddens the AC-1 row with the verbatim text
  above, matched around its ordinals.
- **AC-3.** A second row reaches the same seat with a different primitive-made
  list or a different host operation, or the Architect rules that no other
  source shape reaches it. New test files have their
  `scripts/ci-read-sets.d/<test-stem>.tsv` rows, and CI is green.

## Stop

- The repair needs a new continuation carrier layout: stop to the Architect.
- The program meets a different first refusal: report it verbatim, a hard stop
  counted on this WP's §1a.

## Hard-stop inventory

§1a count 0.

Checks: 4 fired: the program and refusal are the Architect's measured pair;
the Steward confirmed the two code sites on main and did not run the build.
8 fired: a fixture with a one-digit `bytes_at` parse passes today, so AC-1
fixes the parse and uses a two-digit offset.
