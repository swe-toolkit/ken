---
id: SPEC-DATA-TEXT-BACKSLASH-ESCAPE
title: "echo -e and printf decode backslash escapes, and no catalog function does. Contract one total decoder with its three GNU dialects, as a checked package both tools call"
status: ready
owner: spec
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle, text slot; 2026-07-11: an idiom seen twice belongs in the language's own support; 2026-12-06: every package driven by a client. Cycle 6 text slot: the clients are examples/echo and examples/printf. Spec lane runway after SPEC-SYSTEM-IO-ERROR-TEXT. Steward measured GNU echo and printf 9.7 here, LC_ALL=C, 2026-12-22. Steward-framed 2026-12-22."
---

# Backslash escapes

## Objective

Contract one total function from a dialect and a text's bytes to its decoded
bytes and how it ended, with a `Completion laws` list, in one checked package.
A text ends in one of three ways: it was read to the end; `\c` stopped all
output; or an escape is malformed, and the result names which kind.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

Three dialects: `echo -e`, a `printf` FORMAT, and a `printf` `%b` argument.

- **The same in all three:** `\a \b \e \f \n \r \t \v \\`; `\c` stops all
  output, exit 0; one to three octal digits after `\`, taken modulo 256, so
  `\400` is byte 0; `\x` and one or two hexadecimal digits. An unknown escape
  and a lone final `\` print as written: `\q`, `\8`, `\'`, `\E`.
- **Where they differ:**

  | text | `echo -e` | FORMAT | `%b` |
  |---|---|---|---|
  | `\0101` | `A` | byte 8, then `1` | `A` |
  | `\"` | `\"` | `"` | `"` |
  | `\x`, `\xg` | as written | error, exit 1 | error, exit 1 |
  | `\u0041`, `\U00000041` | as written | `A` | `A` |
  | `\u41` | as written | error, exit 1 | error, exit 1 |
  | `\ud800` | as written | a second error, exit 1 | the same error |

- In the C locale `printf '\u00e9'` prints `\u00E9`. Ken's text is UTF-8, so
  the contract may choose the UTF-8 bytes and state the divergence.
- The two messages are `missing hexadecimal number in escape` and `invalid
  universal character name \ud800`.
- **Neighbours.** `Data.Text.OperandQuote` writes escapes and does not read
  them. `Data.Text.Translate` leaves `tr`'s own escapes to its client.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

- Chapter 96 in `spec/50-stdlib/`, one package under `Data/Text`, one seed
  under `conformance/stdlib/text/`, and one test with its own read-set fragment
  `scripts/ci-read-sets.d/<test-stem>.tsv`.
- Two corrections in the same directory: chapter 91 says that `file_metadata`
  on a symbolic link follows it. Check that against spec 38 section 1.12 as
  landed, and correct it if it is false. `README.md` lists no chapter after 85;
  add the missing ones.
- Out: `%` conversions and their arguments, `tr`, and both tools.

## Acceptance

- **AC-0 (Architect).** Rules the home, the names, the result type and the law
  list. It covers at least:
  - **Plain text:** a text with no `\` decodes to itself in every dialect.
  - **Round trip:** writing each byte as a three-digit octal escape and
    decoding it gives the byte back, in the dialects where that form exists.
  - **Stop:** nothing after `\c` affects the result.
- **AC-1.** The chapter states the function and every law by public type, and
  the package proves the laws. CV and Architect review, then a Decision.
- **AC-2.** The seed and the test carry every row above for all three dialects.
  Two mutants, each shown red and then restored: reading `\0101` in the
  FORMAT dialect as `echo -e` does, and taking a third hexadecimal digit.

## Stop

Hand back if a law needs a new primitive or a kernel change.

Checks: 3 fired: grepped `catalog/` and `examples/` for escape readers; `tr` is
the only one, and it is a different syntax. 9 fired: each row was run in the
three dialects separately, since reading one from another would have missed
`\0101` and `\"`.
