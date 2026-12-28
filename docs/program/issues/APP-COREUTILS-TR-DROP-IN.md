---
id: APP-COREUTILS-TR-DROP-IN
title: "The tr tool takes a file name, two of the four options and three escapes, and its time grows with the size of the sets. Bring it to parity with GNU tr 9.7: standard input, every option, classes, repeats, octal escapes, GNU's messages"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CUT-DROP-IN]
blocks: [APP-COREUTILS-SORT-KEYS-AND-MODES]
github: null
origin: "Parity slot (operator 2026-12-18, 2026-12-22: one landed tool to feature parity), after nproc. Steward-framed 2026-12-28; GNU 9.7 measured the same day."
---

# tr as a drop-in replacement

## Objective

`examples/tr/tr.ken` becomes the literate `examples/tr/tr.ken.md`, and its README
goes. With `LC_ALL=C` it writes what GNU `tr` 9.7 writes, with its messages and exit
codes, for every option. It reads standard input and takes no file name.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-tr-gnu.HnfV/out.txt`, 328 commands,
  made by `measure.sh` beside it. The script works only in a new folder under the
  folder that it is given. What is easy to miss:

| Command | Exit | Output or message |
|---|---|---|
| `tr aba xyz` | 0 | `a` becomes `z`: its last place in the set counts |
| `tr a b -d` | 1 | `tr: extra operand '-d'`; but `tr a -d` is 0 and writes `-` for `a` |
| `tr -ct a-z X` | 0 | nothing changes that is not at the head of the complement |
| `tr -c a-z XY` | 0 | the complement is in ascending order; the last of `XY` repeats |
| `tr -cds a-z l` | 0 | the complement is of the first set only |
| `tr a-z '[x*010]y'` | 0 | a count that starts with 0 is octal; `08` is refused; 0 fills up |
| `tr abc '[x* 2]'` | 0 | a blank or `+` before the count is read; after it, it is refused |
| `tr '[:alpha' x` | 0 | an unfinished class is ordinary octets |
| `tr '[a\*2]' …`, `'[\:alpha:]'` | 0 | an escaped octet takes no part in such a form |
| `tr '\400' X` | 0 | a warning of two lines; it is `\40` and then `0` |
| `tr a '\'` | 0 | a warning; it is a backslash |
| `tr '[:lower:]' '[:upper:]x'` | 0 | a case pair must stand at the same place in both sets |
| `tr '[:lower:]1' '[:upper:]'` | 1 | a message of two lines |
| `tr abc '[x*9999999999]y'` | 0 | at once: a long repeat costs nothing |
| `tr a ''` | 1 | but `tr -t a ''` and `tr '' a` are 0 |

- **What is there.** `Data.Text.Translate` has translation, deletion and squeezing
  with their laws, `squeeze_chunked` among them. `head`, `tail` and `cut` have the
  option parsing, the quoting, the reading of standard input and the lost-output
  record that `tr` needs.
- **The time grows with the sets,** on 64 KiB in a debug build (README of the tool):
  `-d abc` 32 s, `-s a-z` 385 s, `a-z A-Z` 486 s. `translate_scan` walks the set for
  every octet.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The tool, with every option of `tr --help`.
- **Each octet is looked up once, at a cost that does not depend on the sets.** The
  look-up is built once from them. If it is of use to others, it goes into
  `Data.Text.Translate`, whose other clients keep what they import.
- **It prints as it reads** and holds no more than one read of the input.
- **Proved, in the text or in `Data.Text.Translate`:** the look-up gives for every
  octet what `translate_byte` and `byte_member` give; and the output does not depend
  on where the reads split the input. No new axiom.

## Accepted divergences, each with its own row

- The standing list for coreutils tools, and `--help` and `--version` with the
  tool's own text.

## Acceptance

- **AC-1.** Rows for every command the script runs, in the interpreter: stdout,
  stderr and exit.
- **AC-2.** Rows: a run of one octet that two reads split, squeezed alone and after
  a translation; and `tr` answers for the first line of a pipe that stays open.
- **AC-3.** `tr a-z A-Z` on 64 KiB takes at most one and a half times as long as
  `tr a b`, in processor time. The handoff gives both, and the times above again.
- **AC-4.** Mutations, each red on a named row: the first place of a repeated octet
  counts; the complement keeps the order of the first set; squeezing starts again
  with each read; `[x*08]` is taken as 8.
- **AC-5.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish with the time after which it was stopped. CI is green.

## Stop

- The look-up needs a change to a law of `Data.Text.Translate` that another tool
  uses.

Checks: 3 fired: `examples/tr` is named by its test `cat_coreutils_tr`, by two rows
of the read sets and by its README; `Data.Text.Translate` has five other clients
under `examples/` and two modules of the catalog. 4 fired: no operation is needed
that `cut` does not use.
