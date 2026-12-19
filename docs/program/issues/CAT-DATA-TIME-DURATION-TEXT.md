---
id: CAT-DATA-TIME-DURATION-TEXT
title: "The coreutils sleep client needs the duration parser that SPEC-DATA-TIME-DURATION-TEXT contracts, and no catalog package implements it. Add Data.Time.DurationText and prove its four Completion laws"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TIME-DURATION-TEXT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 2 runs sha256sum, mkdir, then sleep after DURATION-TEXT lands. Catalog child of SPEC-DATA-TIME-DURATION-TEXT (§86 duration text landed 0593d7406). Foundation ring (L3) builds the component; Ergo builds examples/sleep after it lands. Steward-framed 2026-12-19."
---

# The duration parser in the catalog

## Objective

Implement every declaration of `spec/50-stdlib/86-duration-text.md`
exactly as stated, and prove its four Completion laws at the stated
types. The client is `examples/sleep`, the process slot of coreutils
cycle 2, framed after this lands.

## Settled inputs (main `0593d7406`)

- **The contract.** It is §86 on main. Take names, types and helper
  shapes from the landed text, not from this frame: `DecimalSeconds`,
  `MkDecimalSeconds`, `parse_duration`, the private helpers of §86 §3
  (`digits_value`, `is_number_text`, `is_duration_text`,
  `duration_is_digit`, `duration_nonempty`, `duration_append_byte`, the
  byte and scale constants), and the theorems `duration_default_seconds`,
  `duration_suffix_scale`, `duration_decimal_value` and
  `duration_refuses_outside_grammar`.
- **Home.** `catalog/packages/Data/Time/DurationText.ken.md`, module
  `Data.Time.DurationText`, as §86 §1 names it.
- **Imports.** On main: `And` (`Core/Logic/Conjunction.ken.md:32`),
  `IsTrue` (`Core/Classes/LawfulClasses.ken.md:60`), `length`
  (`Data/Collections/List.ken.md:26`), `list_append` and `list_all`
  (`Data/Collections/Derived.ken.md:103`, `:115`), `is_some`
  (`Data/Sums/Combinators.ken.md:78`). `add_int`, `mul_int` and
  `uint8_to_int` are primitives.
- **Byte codes.** A digit's value is `uint8_to_int b` minus 48. The
  routed `Data.Text.OperandQuote` candidate (`44bac8e39`, not yet on
  main) reaches byte-class facts through `uint8_to_int` with no new
  trusted fact. Read it as a model; do not import it.
- **Seed.** `conformance/stdlib/time-and-events/seed-duration-text.md`
  (landed with §86).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package and its four laws, proved in Ken, with no `Axiom`. `trusted_base()`
is unchanged as an identity set, and there is no primitive, kernel, surface or
host change. Add one test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows. `Data.Text.Expand` and
`crates/ken-elaborator/tests/cat_data_text_expand.rs` are the models.

## Acceptance

- **AC-0.** Before module authoring, compile the four law statements over a
  skeleton `parse_duration` at the WP base, and report each as checked or
  refused. No postulate. A refused statement is a stop.
- **AC-1.** All four laws are kernel-checked at their stated types, and the
  seed's rows evaluate as written. `1.5m` gives `MkDecimalSeconds 900 1`: a
  parser that scales only the integer part fails it. `00.0010s` gives
  `MkDecimalSeconds 10 4`: a parser that drops leading fraction zeros fails it.
- **AC-2.** Mutations, each red on its named row and green on restore: accepting
  a leading `+` reddens `duration_refuses_outside_grammar` or the `+0` refusal
  row; accepting a lone `.` reddens the `.` refusal row.

## Stop

Hand back if a law needs a new trusted declaration, a primitive, a
kernel change or a new class, or if a byte-class fact about digits
cannot be proved from `uint8_to_int` without one. Report that fact to
the Architect with the law and step where it is needed.

Checks: 4 fired: every import §86 §3 names exists on main `0593d7406` at
the lines above; `uint8_to_int` is used for byte classes by the
OperandQuote candidate `44bac8e39`. 8 fired: `1.5m` gives 61.5 s under
an integer-only scaler and `00.0010s` gives 1/10 under a zero-dropping
reader; a refuse-only row separates neither.
