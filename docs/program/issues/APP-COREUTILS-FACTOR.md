---
id: APP-COREUTILS-FACTOR
title: "The coreutils factor tool does not exist. Build examples/factor over the proved factors function so its output matches factor byte for byte on the measured operands"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-NUMERIC-NAT-FACTOR]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of SPEC-NUMERIC-NAT-FACTOR (AC-1 landed fb45edaf9). Steward-framed, 2026-12-16."
---

# The factor client

## Objective

A new tool, `examples/factor/factor.ken`, with a README in the shape of
`examples/tr/README.md`. `factor NUMBER...` prints each operand's prime
factors through `factors` from `Algorithm.Numeric.Factor`.

## Settled inputs

- **Release.** Ready now. Take it after APP-COREUTILS-SUM.
- **Model.** `examples/head/head.ken` for operand parsing and exits, and
  its test in `crates/ken-cli/tests/` for the harness. Operands are
  decimal text. `Capability.Parsing.Numeric` has `all_decimal` and
  `render_decimal`, but over `Int`. If no `Nat` and `Int` conversion
  exists, write the decimal-to-`Nat` fold and its render in the tool. No
  new catalog component.
- **Proved properties.** The README names the laws behind the output:
  - `factor_product`: the printed factors multiply to the operand, for
    every operand of at least 1;
  - `factor_prime`: each printed factor is prime;
  - `factor_sorted`: the factors print in ascending order;
  - `factor_zero`: 0 has no factors.
  Line format and parsing are the tool's own definitions.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`).**
  - Each operand prints `N:` and then ` P` for each factor, ending with LF.
    `0` prints `0:`, `1` prints `1:`, `2` prints `2: 2`, `12` prints
    `12: 2 2 3`, `360` prints `360: 2 2 2 3 3 5`, `97` prints `97: 97`,
    `1001` prints `1001: 7 11 13`, and `65536` prints `65536:` followed by
    ` 2` sixteen times. `65536` is outside AC-1 (stop ruling below).
  - Several operands print one line each, in order.
  - GNU prints the parsed value, not the text: `007` prints `7: 7`, and
    `+12` and ` 12` print `12: 2 2 3`.
  - `x`, `1.5` and the empty operand print
    `factor: 'TEXT' is not a valid positive integer` to standard error and
    exit 1. GNU parses `-5` as an option; only `-- -5` gives that message. GNU keeps going: `12 x 7` prints the lines for 12 and 7, then
    exits 1.
- **Divergences.** The README records each:
  - Without operands GNU reads standard input. The tool has no standard
    input, so it exits 2 with usage.
  - `-h` (exponent form, `360: 2^3 3^2 5`) and any other option exit 2
    with usage. GNU exits 1 for usage; the tool keeps head's scheme.
  - Leading `+` and spaces are refused as not valid (exit 1), so `+12`
    and ` 12` are not AC-1 rows. `-5` is an option: usage, exit 2. Record whether the
    tool keeps GNU's leading-zero value (`007` prints `7: 7`).
  - Large operands: see the stop conditions.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `factor` for 0, 1, 2, 12,
  360, 97, 1001 and `007`, alone and as `12 360 7` in one call. Record the constants from
  GNU.
- **AC-2.** Exits follow head's scheme: 2 for usage, 1 for an invalid
  operand, and 3 for a failed write. `12 x 7` matches GNU's standard
  output and exits 1 with the message for `x` on standard error.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - print the factors in descending order;
  - drop the space after the colon;
  - stop at the first invalid operand.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  `Algorithm.Numeric.Factor`.
- An operand in the AC-1 set does not finish, or one row runs longer than
  60 s. Measure the largest prime of the form 10^k + small that finishes
  within 60 s and record it as a GAP in the README, with its time, as COMM
  did. Do not add a faster algorithm in this WP.
- **Ruled 2026-12-16 (`evt_69yag0nrq3tbe`).** `65536` took 85.8 s, about
  74 s inside `factors`, so it leaves AC-1 and is a README GAP; the
  boundary prime is 101 (9.1 s). Resume after recording the GAP.

Checks: 4 fired: `factors : Nat -> List Nat` and the four laws are public
at `Factor.ken.md:56` and `:81` to `:92` on main `fb45edaf9`;
`all_decimal` and `render_decimal` are public at `Numeric.ken.md:636`
and `:642`, over `Int`; I found no `Nat`/`Int` conversion, so the tool
writes its own. 8 fired: the descending-order mutation changes the 12,
360 and 1001 rows; the dropped space changes every non-empty row;
stopping at the first invalid operand drops the `7: 7` line of `12 x 7`.
