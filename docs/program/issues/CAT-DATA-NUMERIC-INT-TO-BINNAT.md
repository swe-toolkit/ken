---
id: CAT-DATA-NUMERIC-INT-TO-BINNAT
title: "The calendar package, stat and du each write their own Int to BinNat conversion, one of them through decimal text. Export one from Data.Numeric.Binary, and import it"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [CAT-DATA-NUMERIC-NAT-TO-INT, APP-COREUTILS-STAT]
blocks: []
github: null
origin: "Architect review of APP-COREUTILS-STAT, evt_3p1r7ggh0nnkz. Operator 2026-07-11: a repeated idiom should be supported. L3 components. Steward-framed 2026-12-23."
---

# One conversion from Int to BinNat

## Objective

A program that needs a host number as a `BinNat` imports the conversion.

## Fixed inputs

- `Data.Numeric.Binary` exports `BinNat` and its operations. It has no
  conversion from `Int` or to `Int`.
- **Private copies:** `bounded_int_bits` in `Data.Time.CivilDate` (39 bits),
  `binary` in `stat` (64 bits), and `size_of_int` in `du`, which renders the
  number in decimal and reads it back because of the numeral limits it
  describes.
- The first two halve the number once per bit and stop at zero.
  `bounded_int_bits` gives zero for a negative number.
- `CivilDate` also holds the converse privately, as `binary_to_int`.
- `div_int` and `mod_int` have no laws in Ken, so no law can relate the result
  to the number.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

In `Data.Numeric.Binary`, `pub fn int_to_bin (bits : Nat) (value : Int) :
BinNat`: the low `bits` bits of a number that is not negative, and zero for a
negative one. Export the converse beside it. The package text says that the
round trip is tested, not proved, and why. Add no axiom.

`spec/50-stdlib/90-binary-naturals.md` gains both functions in the same change; it
says today that the module has no such conversion. The spec-author writes that
commit.

Replace the three private copies, and `du`'s decimal route with them.

## Acceptance

- **AC-1.** No named file holds a private copy, and the tests of the calendar
  package, `date`, `stat` and `du` stay green.
- **AC-2.** The round trip holds at 0, 1, 2^39 - 1, 2^53, 2^63 and 2^64 - 1
  with 64 bits. A number of 2^39 with 39 bits gives zero, and -1 gives zero.
- **AC-3.** Mutation: swap the bit order; a named row reddens.
  `trusted_base()` is unchanged. CI is green.

## Stop

- A replaced copy turns out to behave differently on a number its caller can
  pass.

Checks: 3 fired: searched `catalog/` and `examples/` for functions from `Int`
to `BinNat`. 4 fired: `spec/10-kernel` registers `div_int` and `mod_int` as
reductions on literals, with no law.
