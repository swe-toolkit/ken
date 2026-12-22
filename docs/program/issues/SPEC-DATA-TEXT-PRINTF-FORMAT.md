---
id: SPEC-DATA-TEXT-PRINTF-FORMAT
title: "printf reads numbers, pads fields and takes widths from its arguments, and no catalog function does any of it. Contract the format's directives, the integer operand and the padded field, as one checked package"
status: ready
owner: spec
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-BACKSLASH-ESCAPE, SPEC-DATA-TEXT-PERCENT-TEMPLATE]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 6; 2026-12-06: every package driven by a client. The client is examples/printf; examples/seq -f and examples/stat share the padded field. Steward measured GNU printf 9.7 here 2026-12-22. Steward-framed 2026-12-22."
---

# printf formats

## Objective

Contract total functions, with a `Completion laws` list, for the three parts
of `printf` that do not touch the host: reading a FORMAT into directives,
reading an integer operand, and rendering a value into a padded field.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

| command | result |
|---|---|
| `printf '%d\|%5.3d\|%-4x\|%*d\|%.*d\n' 0x1f 7 255 6 42 3 5` | `31\|  007\|ff  \|    42\|005` |
| `printf '%s-%s\n' a b c` | `a-b`, then `c-`: the FORMAT repeats |
| `printf '%2$s\n' a b` | `b` |
| `printf '%d\n' "'A" 010` | `65`, then `8` |
| `printf '%d\n' 1x` | `1`, with `'1x': value not completely converted`, exit 1 |
| `printf '%d\n' ''` | `0`, with `'': expected a numeric value`, exit 1 |
| `printf '%d\n' 99999999999999999999` | `9223372036854775807`, with `Numerical result out of range`, exit 1 |
| `printf '%y\n' 1` | no output, with `%y: invalid conversion specification`, exit 1 |
| `printf '%5%\n'` | no output, with `%5%: invalid conversion specification`, exit 1 |
| `printf x a b` | `x`, with a warning about excess arguments, exit 0 |

The messages are GNU's, recorded for the client. The package returns which
failure it was and the directive's bytes, not the text.

- **`Data.Text.PercentTemplate` is not enough.** Its scanner knows no `*` and
  no `N$`, so it reads `%*d` as a complete directive ending in `*`. Chapter
  94 names `stat` and `date` as its clients.
- **Neighbours to reuse:** `Data.Text.BackslashEscape` for the FORMAT's text
  and `%b`; `Data.Text.OperandQuote` for `%q`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- The conversions `%d %i %u %o %x %X %c %s %b %q %%`, with GNU's flags, width,
  precision, `*` and `N$`. The length modifiers are accepted and ignored.
- The next free chapter in `spec/50-stdlib/`, one package under `Data/Text`,
  one seed, one test and its read-set fragment.
- Out: the floating conversions, which the tool will state as a divergence;
  the tool itself; diagnostic text.

## Acceptance

- **AC-0 (Architect).** Rules the names, the types, and whether the directive
  reader extends `PercentTemplate` or stands beside it. The laws cover at
  least:
  - **Lossless:** the directives' spellings joined give the FORMAT back.
  - **Width:** a rendered field is never shorter than its width.
  - **Round trip:** reading a rendered decimal gives the integer back.
- **AC-1.** The chapter states each function and law by public type, and the
  package proves the laws. CV and Architect review, then a Decision.
- **AC-2.** The seed and the test carry every row above. Two mutants, each
  shown red and then restored: treat `*` as a final byte, and pad to the
  precision instead of the width.

## Stop

Hand back if a law needs a new primitive or a kernel change.

Checks: 3 fired: read chapter 94 at `38c28bd6d`, whose phases contain no `*`.
4 fired: the escape decoder is an approved commit. 9 fired: width, precision
and flags were varied in separate directives.
