---
id: APP-COREUTILS-PRINTF
title: "Add printf: the client that puts the format reader, the escape decoder and the operand quoter together, with GNU's repeat rule, its partial output before an error and its exit codes"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-PRINTF-FORMAT, SPEC-DATA-TEXT-BACKSLASH-ESCAPE, SPEC-DATA-TEXT-SHELL-ESCAPE-OPERAND, SPEC-SYSTEM-IO-ERROR-TEXT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 6. Steward measured GNU printf 9.7 here 2026-12-23. Steward-framed 2026-12-23."
---

# printf

## Objective

A new literate tool, `examples/printf/printf.ken.md`, that writes its operands
under a FORMAT as GNU `printf` does, floating conversions excepted.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**Packages.** `Data.Text.PrintfFormat` reads the FORMAT and the integers and
renders the fields. `Data.Text.BackslashEscape` decodes each text piece after
the scan, and `%b`. `shell_escape_operand_bytes` gives `%q`.
`quote_operand_bytes` gives the quoted operand in an error line.
`Capability.System.ErrorText` gives a write error's reason. The tool copies
none of them. It owns argument lookup, repetition, messages and the exit code.

| arguments | stdout | stderr after `printf: ` | exit |
|---|---|---|---|
| `'%s-%s\n' a b c` | `a-b`, `c-` | none | 0 |
| `'%s %2$s\n' a b c d` | `a b`, `c d` | none | 0 |
| `'%2$s\n' a b c` | `b`, then an empty line | none | 0 |
| `'%d %d\n' x 3` | `0 3` | `'x': expected a numeric value` | 1 |
| `'%d\n' 12x` | `12` | `'12x': value not completely converted` | 1 |
| `'a%d%y\n' x` | `a0` | the line for `'x'`, then `%y: invalid conversion specification` | 1 |
| `'%d\n' "'AB"` | `65` | `warning: B: character(s) following character constant have been ignored` | 0 |
| `x a b` | `x` | `warning: ignoring excess arguments, starting with 'a'` | 0 |
| `'%b\n' 'a\tb\cz' q` | `a`, tab, `b`, and nothing more | none | 0 |
| `'a\xz'` | `a` | `missing hexadecimal number in escape` | 1 |
| `'\ud800'` | none | `invalid universal character name \ud800` | 1 |
| `'%-*d\|%*d\|\n' 5 42 -5 42` | `42   \|42   \|` | none | 0 |
| `'%*s\|\n' 99999999999 a` | none | `invalid field width: '99999999999'` | 1 |
| `'%.99999999999s\|\n' a` | `a\|` | none | 0 |
| `'%q\n' a:b 'a b'` | `a:b`, `'a b'` | none | 0 |
| `'%c\|'` | a NUL byte, then `\|` | none | 0 |
| `-- '%s\n' a` | `a` | none | 0 |
| `-x` | `-x` | none | 0 |
| none, or `--` alone | none | `missing operand` and GNU's `Try` line | 1 |

(`\|` stands for `|`.)

- **Repetition.** A pass consumes the arguments up to the last one it used, by
  position or in order. The FORMAT repeats while arguments remain and the pass
  used at least one. A missing argument is empty text or zero, silently.
- **An error in a number does not stop the run; an invalid directive or a
  malformed escape does.** What came before it is still written.
- **Divergences to state**, each with its own row:
  - a floating conversion is refused by name, exit 1, after the output before
    it;
  - a width above a limit the tool names is refused with the `invalid field
    width` line, where GNU writes the spaces. Compare it as a `BinNat` before
    any `Nat` is made. An integer precision has the same limit;
  - `\u00e9` prints its UTF-8 bytes, where GNU in the C locale prints
    `\u00E9`;
  - `--help` and `--version` as the only argument print as text.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** Every row matches GNU's stdout bytes, stderr and exit in
  `ken run`, except the listed divergences. Expected bytes are recorded
  constants. An operand that is not UTF-8 passes through `%s` and `%b`
  unchanged, and a write to `/dev/full` gives GNU's line and exit 1.
- **AC-2.** One native build is tried with the FORMAT `'%s-%d\n'`. If it
  builds, its output is a row. If it is refused, the literate file records the
  diagnostic, and the refusal does not block this package.
- **AC-3.** Mutations, each red on a named row and green on restore: consume
  one argument per directive instead of up to the last position used; discard
  earlier output when a later directive is invalid; decode escapes before the
  FORMAT is scanned (row: `'\045s\n' a` prints `%s`, with the excess-argument
  warning). The new test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop

- A row needs a change to one of the packages, or a new host operation.

Checks: 4 fired: the packages' exports were read, three on `dc7dc701c` and the
quoter at its approved commit `11802d079`. 8 fired: the repeat rows separate
"up to the last position" from "one per directive"; the partial-output row
separates writing as it goes from checking the FORMAT first.
