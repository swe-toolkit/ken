---
id: CAT-DATA-NUMERIC-DECIMAL-PRINTER
title: "The shared decimal printer gives a wrong number from 10^17 on, so four tools write their own. Export one for a number of any size, with its value law, and use it"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [CAT-DATA-NUMERIC-INT-TO-BINNAT, APP-COREUTILS-CSPLIT, APP-COREUTILS-EXPR]
blocks: []
github: null
origin: "Authoring findings of APP-COREUTILS-EXPR (evt_63vctpext38w2), CSPLIT, SEQ and DU. Operator 2026-07-11: a repeated idiom should be supported. Steward-framed 2026-12-23."
---

# A decimal printer without a limit

## Objective

A program prints a number of any size with one imported function, and a law says
that the digits are that number.

## Fixed inputs (main `bfce9195d`)

- `render_decimal` in `Capability.Parsing.Numeric` is specified only below
  10^16. Its one law says that the output consists of digits.
- `du` holds `digits_of : BinNat → List Nat` and proves `digits_of_value`: the
  digits have the value of the number. Its notes say that both belong in
  `Data.Numeric.Binary`.
- `seq`, `expr` and `csplit` each print large numbers with their own code, by
  `div_int` and `mod_int`, which have no laws in Ken.
- `CAT-DATA-NUMERIC-INT-TO-BINNAT` gives the conversion from `Int`, for a stated
  number of bits.

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch; do not build around it.

## Deliverable

Move `digits_of` and its law to `Data.Numeric.Binary`, and export with them a
function from `BinNat` to its decimal text as `Bytes`. Prove that each digit is
below ten and that a number other than zero has no leading zero.

Use it in `du`, `seq`, `expr` and `csplit`, and delete their private printers.
The text of `Capability.Parsing.Numeric` names it for numbers from 10^16 on.
`spec/50-stdlib/90-binary-naturals.md` gains the two functions and their three
laws in the same change; the spec-author writes that commit first.

## Acceptance

- **AC-1.** The four tools hold no private printer, and their tests stay green,
  including `seq`'s row at 2^64 and `expr`'s row with 2000 digits.
- **AC-2.** The printed text is right at 0, 9, 10, 10^16 - 1, 10^16, 10^17 and
  2^64. The three laws are proved, with no axiom.
- **AC-3.** Mutation: drop a carry in the doubling step; `ken check` refuses the
  package. `trusted_base()` is unchanged. CI is green.

## Stop

- `expr`'s 2000-digit row or `seq`'s longest row passes its time limit. Report
  the times.

Checks: 3 fired: searched `examples/` and `catalog/` for `render_decimal` and
for private printers. 4 fired: `du`'s law `digits_of_value` is on main and is
stated for every `BinNat`.
