---
id: APP-COREUTILS-ECHO
title: "Add echo: the first client of Data.Text.BackslashEscape, with GNU's option rules, where an unknown option is text and not an error"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-BACKSLASH-ESCAPE, SPEC-SYSTEM-IO-ERROR-TEXT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 6, text slot. Steward measured GNU echo 9.7 here 2026-12-22. Steward-framed 2026-12-22."
---

# echo

## Objective

A new literate tool, `examples/echo/echo.ken.md`, that writes its operands as
GNU `echo` does. Escapes are decoded by
`decode_backslash_escapes EchoEscapes`, never by the tool.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

| command | stdout | exit |
|---|---|---|
| `echo -n a` | `a`, no newline | 0 |
| `echo -e 'a\tb\c' z` | `a`, tab, `b`, and nothing more | 0 |
| `echo -neE 'a\t'` | `a\t`, no newline: the last of `-e` and `-E` wins | 0 |
| `echo -nx a` | `-nx a` | 0 |
| `echo --help x` | `--help x` | 0 |
| `echo -- a` | `-- a` | 0 |
| `echo a > /dev/full` | none; stderr `echo: write error: No space left on device` | 1 |

- An argument is an option only if it is `-` followed by one or more of `n`,
  `e` and `E` and nothing else. The first argument that is not an option ends
  them.
- `\c` in one operand also suppresses the later operands and the newline.
- The write error's reason comes from `Capability.System.ErrorText`.
- Divergences to state: `POSIXLY_CORRECT` is not read, and `--help` and
  `--version` as the only argument print as text.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every row matches GNU's bytes, stderr and exit, in `ken run` and
  in a native build. Expected bytes are recorded constants.
- **AC-2.** An operand with bytes that are not UTF-8 is written unchanged,
  with and without `-e`.
- **AC-3.** Mutations, each red on a named row and green on restore: treat
  `-nx` as options; continue after `\c`. The new test has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop

- A row needs a change to the decoder or a new host operation.

Checks: 4 fired: the decoder and the error text are approved commits. 8 fired:
`-nx a` separates "unknown option is text" from an option parser that refuses
it.
