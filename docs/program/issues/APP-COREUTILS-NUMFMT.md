---
id: APP-COREUTILS-NUMFMT
title: "The coreutils numfmt tool does not exist. Build examples/numfmt over Data.Text.HumanSize so numfmt --to=si|iec|iec-i matches GNU byte for byte on 64-bit counts"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-HUMAN-SIZE-SCALE]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 4 text slot; client of SPEC-DATA-HUMAN-SIZE-SCALE (Steward rulings evt_5avvc2mb1hy4d, evt_3t9am160z1d8v). Steward measured GNU numfmt 9.7 here, LC_ALL=C. Steward-framed 2026-12-21."
---

# The numfmt client

## Objective

A new literate tool, `examples/numfmt/numfmt.ken.md`, with a README.
`numfmt --to=SCALE [NUMBER...]` prints each NUMBER scaled, one per line,
through `human_size` from `Data.Text.HumanSize`; with no NUMBER it reads
one number per line from standard input.

## Settled inputs

- **Release.** From main `8cb945e03`, without waiting for BASE32: it
  shares no file with this WP. Arguments, exits and the test harness
  follow the base64 tool. Standard input is read with `read
  ConsoleStream.Stdin`, as `examples/tree_mirror/tree_mirror.ken` does.
- **Parsing.** An operand is ASCII digits only (leading zeros allowed)
  with value below `2^64`; it becomes a `BinNat` through `bin_of_digits`,
  never through a unary `Nat`. The `Int` to `BinNat` adapter in ruling
  `evt_3t9am160z1d8v` is not needed here and moves to the first `ls -h`
  or `du -h` client.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`).**
  - Inputs 0, 999, 1000, 1023, 1024, 1100, 1101, 9950, 1047552, 1047553,
    18446744073709551615 print:
    - `--to=si`: `0 999 1.0k 1.1k 1.1k 1.1k 1.2k 10k 1.1M 1.1M 19E`;
    - `--to=iec`: `0 999 1000 1023 1.0K 1.1K 1.1K 9.8K 1023K 1.0M 16E`;
    - `--to=iec-i`: as iec with `i` after each unit letter.
  - Each operand's result ends with LF. A result read from standard
    input ends with LF exactly when its input line did. Standard input
    `1000` LF `2048` LF with `--to=iec` prints `1000` LF `2.0K` LF.
  - The first invalid number prints `numfmt: invalid number: 'X'` on
    standard error and exits 2; earlier results are already printed and
    later ones are not (`1000 abc 2000` prints `1.0k` only). The same
    holds on standard input. `''` and `+1000` are invalid.
  - `--to=bogus` exits 1 with `numfmt: invalid argument 'bogus' for
    '--to'` and the list of valid arguments.
- **Divergences.** The README records each; the tool refuses them as
  `numfmt: invalid number: 'X'`, exit 2:
  - GNU accepts a sign (`-1000` prints `-1.0k`), a fraction (`1.5` prints
    `2`), surrounding blanks (` 1000` prints ` 1.0k`), and values at or
    above `2^64` (`18446744073709551616` prints `19E`).
  - GNU words a digit run with a bad suffix differently (`10x` and `0x10`
    print `invalid suffix in input`, `1K` prints `rejecting suffix in
    input`), and scales only the first field of an operand with a blank
    (`2048 abc` prints `2.0K abc`, exit 0).
  - The 21 E-unit inputs where GNU's `long double` rounds down (HUMAN-SIZE
    frame, ruling `evt_5avvc2mb1hy4d`): the tool prints the exact ceiling.
  - A missing `--to`, `--to=none`, and every other option exit 1 with
    usage. GNU passes numbers through unscaled.

## Acceptance

- **AC-1.** Output is byte-equal to GNU on every measured row above for
  all three scales, from operands and from standard input. Record the
  constants from GNU.
- **AC-2.** The invalid-number rows print GNU's diagnostic and exit 2
  with the earlier results on standard output; each divergence row exits
  as listed and the 21 E-unit rows print the exact ceiling.
- **AC-3.** Mutations, each red on a named row and green on restore:
  scale `si` with base 1024; continue past an invalid number; drop the
  `2^64` bound, which must redden the `18446744073709551616` row. Every
  new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI
  is green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  `Data.Text.HumanSize` or `Data.Numeric.Binary`.
- Reading standard input line by line needs a runtime change.

Checks: 4 fired: `human_size (s : HumanScale) (b : BinNat) : Bytes` and
`bin_of_digits (bytes : List UInt8) : BinNat` are in spec §89 and §90 at
HUMAN-SIZE's approved tip 7285dd9e7; `ConsoleStream.Stdin` is read at
`tree_mirror.ken:226` on main. 8 fired: base 1024 changes the si rows
from 1000 up; continuing past an error prints `2.0k` on the `1000 abc
2000` row; without the bound `2^64` prints `19E` and exits 0. Ken `Int`
is arbitrary precision (spec 35 §2.1), so an `Int` parse is no control.
