---
id: APP-COREUTILS-CUT-DROP-IN
title: "The cut tool takes -d C and -f LIST with one file and field numbers up to 100000. Bring it to parity with GNU cut 9.7: every option, any position, standard input, several files, GNU's messages"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: [APP-COREUTILS-TR-DROP-IN]
github: null
origin: "Parity slot (operator 2026-12-18, 2026-12-22: one landed tool to feature parity), after uname. Steward-framed 2026-12-27; GNU 9.7 measured the same day."
---

# cut as a drop-in replacement

## Objective

`examples/cut/cut.ken` becomes the literate `examples/cut/cut.ken.md`, and its
README goes. With `LC_ALL=C` it writes what GNU `cut` 9.7 writes, with its messages
and exit codes, for every option.

## Fixed inputs

- **GNU's answers.** `/workspaces/ken/tmp/stw-cut-gnu.bkr8/measure.sh DIR` prints
  about 200 cases; `out.txt` beside it holds them. It works only in a new folder
  under `DIR`. What is easy to miss, where `f` holds `a:b:c:d`, a line without a
  delimiter, `:x::y:`, an empty line and `last:1:2` without a newline:

| Command | Exit | Output or message |
|---|---|---|
| `cut -d: -f 3,1 f` | 0 | the order of the list does not matter; a repeated number prints once |
| `cut -d: -f '1 3' f` | 0 | a blank or a tab separates as a comma does |
| `cut -d: -f 1a f` | 1 | `cut: invalid field value 'a'`: the message starts at the bad octet |
| `cut -d: -f - f` | 1 | `cut: invalid range with no endpoint: -` |
| `cut -d: -f 18446744073709551614 f` | 0 | the largest number; one more is `too large` |
| `cut -d '' -f1 z` | 0 | the delimiter is NUL |
| `cut -d $'\n' -f1,3 f` | 0 | the fields are the lines: the first and the third |
| `cut --output-delimiter= -b 1,3 b` | 0 | an empty text gives a NUL between the parts |
| `cut --output-delimiter=- -b 1-2,3-4 b` | 0 | `ab-cd`: ranges that touch stay two; those that overlap become one |
| `cut --complement -f 1- f` | 0 | an empty line for each line with a delimiter |
| `cut -s -b1 f` | 1 | a message of two lines |
| `cut -b 1 -b 3 b` | 1 | `cut: only one list may be specified` |
| `cut -d: -f1 d f`, `d` is a directory | 1 | `cut: d: Is a directory`, then the text of `f` |

- **What is there.** `Data.Text.Lines` has `fields`, `split_fields` and
  `join_fields` with their laws. `head` and `tail` have the option parsing, the
  quoting, a count of any size and the lost-output record that `cut` needs.
- **The old cap** of 100000 comes from carrying the field number as a `Nat`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The tool, with every option of `cut --help`.
- **A position of any size** up to GNU's largest, and no cost that grows with the
  position itself.
- **It prints as it reads.** It holds at most one line of the input. So it answers
  on a pipe that stays open, and it does not hold the file.
- **Proved in the text or in `Data.Text.Lines`:** the output does not depend on
  where the reads split the input; and the parts printed depend only on which
  positions the list names, not on its order. Use the laws that exist; no new
  axiom.

## Accepted divergences, each with its own row

- The standing list for coreutils tools, and `--help` and `--version` with the
  tool's own text. Paths stay inside the working directory.

## Acceptance

- **AC-1.** Rows for every case the script prints, in the interpreter: stdout,
  stderr and exit.
- **AC-2.** Rows: a field that two reads split, and a line longer than one read.
- **AC-3.** `cut -b1` answers for the first line of a pipe that stays open. An input
  of 80 KiB of short lines takes less than 56 KiB more memory than one of 24 KiB,
  which is the difference of their sizes. The interpreter itself allocates a little
  for each read, and a tool that keeps the input needs about 100 KiB more. An input
  of 256 KiB runs too near the time limit of a CI test.
- **AC-4.** Mutations, each red on a named row: join two ranges that only touch;
  print a line without a delimiter under `-s`; end an unterminated last line
  without a newline.
- **AC-5.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish with the time after which it was stopped. CI is green.

## Stop

- A position of any size needs a change to a law of `Data.Text.Lines` that another
  tool uses.

Checks: 3 fired: `examples/cut` is named by its test `cat_coreutils_cut`, by
`cat_coreutils_follow_links`, by the read sets of both and by its README. 4 fired:
no operation is needed that `head` and `tail` do not use.
