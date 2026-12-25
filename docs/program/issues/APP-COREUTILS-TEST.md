---
id: APP-COREUTILS-TEST
title: "The test client: file checks, text and number comparison, joined by !, -a, -o and parentheses, as GNU test 9.7 evaluates them. What it cannot ask the host is an error, never a false"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-SYMLINK-LANE, APP-COREUTILS-EXPR]
blocks: []
github: null
origin: "Cycle 8, process slot (operator 2026-12-18). Steward-framed 2026-12-24; GNU 9.7 measured the same day."
---

# The test client

## Objective

A new tool, `examples/test/test.ken.md`, literate as `examples/expr/expr.ken.md`
is. With `LC_ALL=C`, `test EXPRESSION` exits 0, 1 or 2 as GNU `test` 9.7 does,
and writes the same message when it exits 2.

## Fixed inputs

- **GNU's answers.** `/workspaces/ken/tmp/stw-test-gnu/measure.sh DIR` prints
  239 cases as `ARGUMENTS [EXIT] MESSAGE`; `out.txt` beside it holds them. It
  works only in a new folder under `DIR`. Among them:

| Command | Exit | Message |
|---|---|---|
| `test`, `test ''` | 1 | |
| `test -f`, `test '!'`, `test --help` | 0 | |
| `test 010 -eq 10`, `test ' 7' -eq 7` | 0 | |
| `test x -eq 1` | 2 | `test: invalid integer 'x'` |
| `test -l abc -eq 3` | 0 | |
| `test none -ot f`, `none` missing | 0 | |
| `test a b` | 2 | `test: missing argument after 'b'` |
| `test a b c` | 2 | `test: 'b': binary operator expected` |
| `test a = b c` | 2 | `test: extra argument 'c'` |
| `test -q f` | 2 | `test: '-q': unary operator expected` |
| `test a 'x<newline>y' b` | 2 | `test: 'x\ny': binary operator expected` |

- **The number of arguments decides the reading** for one to four of them:
  `test -f` is true because `-f` is text there. Longer ones are parsed, with `!`
  first, then `-a`, then `-o`.
- Integers have no size limit, as in `expr`.
- `file_metadata` gives a file's kind, mode, size, times, device and inode, and
  describes a final symbolic link itself (`spec/30-surface/38-ffi-io.md`). GNU
  follows the link for every file check except `-h` and `-L`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- **A question the tool cannot put to the host exits 2 with a message.** It never
  exits 1, which a script reads as "no". This covers `-r`, `-w`, `-x`, `-O` and
  `-G`, an absolute operand, and any path the host refuses.
- A file check on a link whose target the tool cannot describe does the same.

## Acceptance

- **AC-0, before the file checks are written.** Show how the tool learns the kind
  and size of a link's target, for a file, a directory and a missing target. If
  there is no way, the second divergence covers all links, and you say so.
- **AC-1.** A row for every case the script prints: exit, stdout and stderr.
- **AC-2, the honesty row.** For each question it cannot ask, the exit is 2, also
  under `!` and inside `-a` and `-o`. Mutation: answer 1 instead; the row reddens.
- **AC-3.** Mutations: read `-a` and `-o` at one level; always parse instead of
  counting the arguments. Each reddens a named row. CI is green.

## Stop

- The tool would have to guess from a file's mode whether the user may read it.

Checks: 4 fired: `file_metadata` describes the link itself, read in the spec; no
catalog function describes a target. 8 fired: exit 1 for an unanswerable question
looks the same as a true "no", so AC-2 compares the exit under `!` as well.
