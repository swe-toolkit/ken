---
id: SPEC-DATA-TEXT-PERCENT-TEMPLATE
title: "date +FORMAT and stat -c FORMAT both read a percent template, and no catalog function parses one. Contract a scanner that splits a template into literal text and directives without losing a byte, as one checked package both tools call"
status: ready
owner: spec
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle runs text, filesystem, process, then depth; 2026-07-11: an idiom seen twice belongs in the language's own support; 2026-12-06: every package driven by a client. Cycle-5 text slot: the clients are examples/date (+FORMAT) and examples/stat (-c FORMAT). Spec lane runway after SPEC-DATA-FILESYSTEM-MODE-TEXT. Steward measured GNU stat and date 9.7 here 2026-12-22. Steward-framed 2026-12-22."
---

# Percent template scanner

## Objective

Contract one total function from a dialect and the template's bytes to a
list of segments, with a `Completion laws` list, in one checked package. A
segment is one of:

- **literal text**, holding no `%`;
- **a directive**: its flags, optional width, optional precision, modifiers
  and final byte;
- **an unfinished directive**, with no final byte: the template ends first,
  or, in `date` only, another `%` starts the next directive.

The function decides where each directive starts and ends. What a directive
prints, and what an unknown one does, stays with each tool.

## Fixed inputs (main `41791e203`, GNU coreutils 9.7, `LC_ALL=C`)

The two dialects:

| | `stat -c` | `date +` |
|---|---|---|
| Flags | `-`, `+`, space, `#`, `0`, `'`, `I` | `-`, `_`, `0`, `^`, `#`, `+` |
| Width | decimal digits | decimal digits |
| Precision | `.` then digits, or `.` alone | none |
| Modifiers | `H` or `L`, before `d` or `r` | optional `E` or `O`, then optional `:` run before `z` |
| `%` after a nonempty prefix | is the final byte | starts a new directive |

Measured outputs that fix the boundaries (`probe` is a 3-byte file; the date
is 9 February 2024; `date` pads an unknown directive to its width):

| Template | `stat -c` | `date +` |
|---|---|---|
| `%%` | `%` | `%` |
| `x%` | `x%` | `x%` |
| `%-` | error, names `%-` | `%-` |
| `%5` | error, names `%5` | `   %5` |
| `%5%` | error, names `%5%` | `   %5%` |
| `%5%Y` | error, names `%5%` | `   %52024` |
| `%Q` | `?` | `%Q` |
| `%5Q` | `?` | `  %5Q` |

- `stat -c '%_5s'` prints `?5s`: `_` is not a flag there, so it is the final
  byte. `date '+%_5d'` prints `    9`: `_` is a flag.
- `stat -c '%.3X'` prints `1709168523.000`; `%.X` also has a precision.
- `date '+%5:z'` prints `+0:00`, so colons come after the width. They are
  modifiers only when `z` ends the run: `%10::d` prints `%10:` padded to ten
  columns, then `:d`, while `%10::::z` pads the whole `%10::::z`.
- `H` and `L` are modifiers only when `d` or `r` follows: `stat -c '%Hd'`
  prints the device's major number, and `%Hs` prints `?s`, an unknown `H` and
  then a literal `s`.
- `date` prints `%E5y`, `%EOy` and `%::::z` back unchanged, and `%5Ey` as
  `   24`.
- Flags repeat and mix: `%--5s` in stat, `%-_d` and `%_-d` in date.
- Both tools reproduce a directive's exact text, in an error or as output, so
  each segment must give back its own bytes.

- `E` or `O` combines with a colon run after it, not before: `date '+%E:z'`
  prints `+00:00`, and `%:Ez` prints `%:Ez`, a final `:` and then `Ez`.

The author measures any further case the seed uses. If a fixed input is false
on the landed base, stop and report the mismatch.

## Scope

- One chapter in `spec/50-stdlib/`, one package, one seed under
  `conformance/stdlib/`, and one test with its own read-set fragment
  `scripts/ci-read-sets.d/<test-stem>.tsv`.
- Out: rendering, padding, `stat --printf` escapes, C `printf`, and both
  tools.

## Acceptance

- **AC-0 (Architect), ruled `evt_42zfsm8dng5ht`.** Rules the home, the names,
  how a dialect is given (two constants, or a record of byte classes), the
  carrier for width and precision, which must not be Peano for a width such as
  `2000000000`, and the law list. It covers at least:
  - **Lossless:** the segments' bytes, joined in order, are the template.
  - **Literal:** no literal segment holds `%`, none is empty, and no two are
    adjacent.
  - **Directive:** a directive's text starts with `%`, its flags are the
    dialect's, and its final byte is the first byte that the dialect's flags,
    width, precision and modifiers cannot take. An unfinished directive is
    followed by the end of the template or, in `date`, by a segment that starts
    with `%`.
- **AC-1.** The chapter states the function and every law by public type, and
  the package proves the laws. CV and Architect review, then a Decision.
- **AC-2.** The seed and the test carry every template above in both dialects,
  as segments. Add the ruling's five rows. Four mutants, each shown red and
  then restored: accepting `_` as a stat flag reddens stat's `%_5s`, dropping
  the colons from date's modifiers reddens `%5:z`, letting date take `%` as a
  final byte reddens date's `%5%Y`, and giving date only the colon rule reddens
  `%E:z`.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new class, or
if one function cannot serve both dialects without a tool-specific branch.

Checks: 3 fired: grepped `catalog/` and `examples/` for a percent parser;
the only `%` reader is the URL decoder in `Protocol.Http1.Route`. 6 fired:
the boundary rows were measured; the full flag and modifier sets were not
swept byte by byte. 8 fired: a scanner that returns the whole template as one
literal is lossless, so the literal law forbids `%` in it.
