---
id: CAT-DATA-NUMERIC-DECIMAL-PRINTER
title: "The shared decimal printer gives a wrong number from 10^17 on, so three tools wrote their own. Make it right for every number from zero up, and use it"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CSPLIT, APP-COREUTILS-EXPR]
blocks: []
github: null
origin: "Authoring findings of APP-COREUTILS-EXPR (evt_63vctpext38w2), CSPLIT and SEQ. Operator 2026-07-11: a repeated idiom should be supported. Steward-framed 2026-12-23; recut 2026-12-24 after evt_1n834dnc0pyjv."
---

# A decimal printer without a limit

## Objective

`render_decimal` prints every `Int` from zero up correctly, so a tool that
prints a number needs no code of its own.

## Fixed inputs

- `render_decimal` in `Capability.Parsing.Numeric` is specified only below
  10^16. From 10^17 on it prints a wrong number without a complaint. Its one law,
  `render_decimal_digits`, says that the output consists of digits.
- `seq`, `expr` and `csplit` each print large numbers with their own code around
  it, by `div_int` and `mod_int`. Those have no laws in Ken, so no value law can
  be stated here.
- `du` holds `digits_of : BinNat → List Nat` with a value law. It passes over
  all digits for each bit: 200 digits take 49 s in a debug `ken run`, and 2000
  would take over an hour. It serves `du`, whose numbers have about 64 bits, and
  stays there.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- `render_decimal` keeps its type and is right for every value from zero up.
  The Architect rules what bounds the recursion (thread `thr_6xt8y3mvvw86g`).
- `seq`, `expr` and `csplit` use it and delete their private printers.
- `spec/50-stdlib/59-parsing-syntax-diagnostics.md` drops the bound, with a
  conformance seed. The spec-author writes that commit.

## Acceptance

- **AC-1.** The text is right at 0, 9, 10, 10^16 - 1, 10^16, 10^17, 2^64 and for
  a number of 2000 digits. `render_decimal_digits` stays proved, with no axiom.
- **AC-2.** The three tools hold no private printer, and their tests stay green,
  including `seq`'s row at 2^64 and `expr`'s row with 2000 digits.
- **AC-3.** The other users of `render_decimal` do not change.
- **AC-4.** Mutation: give the recursion its old bound; the rows from 10^17 on
  redden. CI is green.

## Stop

- A user of `render_decimal` relies on how it unfolds and no longer checks.
- `expr`'s 2000-digit row passes its time limit. Report the time.

Checks: 3 fired: searched `examples/` and `catalog/` for `render_decimal` and for
private printers. 4 fired: `digits_of` was timed before a tool was built on it,
and does not fit `expr`'s row.
