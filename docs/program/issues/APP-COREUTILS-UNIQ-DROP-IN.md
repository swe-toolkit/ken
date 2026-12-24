---
id: APP-COREUTILS-UNIQ-DROP-IN
title: "examples/uniq reads one named file whole and takes no option. Give it GNU uniq's whole option surface, standard input, an output file, error lines and exit codes, in bounded memory"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WC-DROP-IN]
blocks: []
github: null
origin: "Operator 2026-12-18 and 2026-12-22: coreutils cycle 7, parity slot, one landed tool to feature parity with the original. Steward measured GNU uniq 9.7 here, LC_ALL=C, 2026-12-24. Steward-framed 2026-12-24."
---

# uniq as a drop-in

## Objective

`uniq` prints what GNU `uniq` prints with `LC_ALL=C`: the same bytes, stderr
lines and exit codes on its whole option surface. Convert
`examples/uniq/uniq.ken` and its README into one literate
`examples/uniq/uniq.ken.md`, and move its tests with it.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

`examples/wc/wc.ken.md` and `examples/cat/cat.ken.md` are the models for
options, standard input, quoting and messages. No new host operation is needed.

**Options:** `-c --count`, `-d --repeated`, `-D`, `--all-repeated[=METHOD]`,
`-f --skip-fields=N`, `--group[=METHOD]`, `-i --ignore-case`,
`-s --skip-chars=N`, `-u --unique`, `-w --check-chars=N`,
`-z --zero-terminated`, `--help`, `--version`, `--`. Options and operands mix.
Short options combine. A long option or METHOD may be cut short while it stays
unambiguous.

**Operands:** `[INPUT [OUTPUT]]`. A missing INPUT or `-` is standard input; `-`
as OUTPUT is standard output. OUTPUT is created or emptied.

**Files** used below: `f` is `a\na\nb\nB\nc 2\nc 2` with no final LF, `g` is
`x 1 k\ny 1 k\nz 2 k\n`, `s` is `a\nb\n`.

| command | stdout (`/` for LF) |
|---|---|
| `uniq f` | `a/b/B/c 2/` (the final LF is added) |
| `uniq -c f` | each count right-aligned to 7, one space, then the line |
| `uniq -d f`, `uniq -u f`, `uniq -du f` | `a/c 2/`, `b/B/`, nothing |
| `uniq -D f`, also with `-d` | `a/a/c 2/c 2/` |
| `--all-repeated=separate`, `=prepend` | an empty line between groups, before each group |
| `--group f` | every line, with an empty line between groups |
| `--group=prepend`, `=append`, `=both` | before each group, after each, before each and at the end |
| `--group=both` on an empty file | nothing |
| `uniq -i f` | `a/b/c 2/`; only `A` to `Z` fold |
| `uniq -f1 g`, `-f1 -s2 g` | `x 1 k/z 2 k/`, `x 1 k/` |
| `uniq -f1 s`, `uniq -s9 s`, `uniq -w0 f` | the first line: what is left to compare is empty |
| `uniq -z` | NUL ends lines, LF is a blank between fields |

**A field** is a run of SP and HT, then a run of other bytes. The skipped blanks
are not dropped from the next field: with `-f1`, `a b` and `a  b` differ.
Fields are skipped before bytes. The first line of a group is printed.

`-u` with `-D` prints every line of a repeated group but the last. With
`POSIXLY_CORRECT` the first operand ends the options. With `_POSIX2_VERSION`
from 200112 to 200808, `+N` is a file name.

**Numbers.** SP and `+` may precede the digits. A number of any size is taken:
`-w 99999999999999999999999` compares whole lines. `-N` is an old form of
`-f N`: `-12` and `-1 -2` both skip 12 fields, and `-1c` is `-f1 -c`. `+N` is
an old form of `-s N`, and `+1c` is a file name.

**Errors.** Each exits 1. The starred ones end with
``Try 'uniq --help' for more information.``

| cause | text after `uniq: ` |
|---|---|
| no such INPUT, no such OUTPUT directory | `no: No such file or directory` |
| INPUT is a directory, OUTPUT is one | `error reading 'd': Is a directory`, `d: Is a directory` |
| an empty operand | `'': No such file or directory` |
| a third operand (*) | `extra operand 'x'` |
| `-f x`, `-s -1`, `-w x` | `x: invalid number of fields to skip`, `-1: invalid number of bytes to skip`, `x: invalid number of bytes to compare` |
| `-c` with `-D` (*) | `printing all duplicated lines and repeat counts is meaningless` |
| `--group` with `-c`, `-d`, `-D` or `-u` (*) | `--group is mutually exclusive with -c/-d/-D/-u` |
| `--group=x` (*) | `invalid argument 'x' for '--group'`, then `Valid arguments are:` and `  - 'prepend'`, `append`, `separate`, `both`, one per line; `--all-repeated` lists `none`, `prepend`, `separate` |
| an empty METHOD (*) | the same with `ambiguous argument ''` |
| `--c` (*) | `option '--c' is ambiguous; possibilities: '--count' '--check-chars'` |
| `-Q`, `--zz`, `-s` alone, `--count=3` (*) | as in `wc` |
| standard output refuses | `write error: No space left on device` |

**Memory and time.** The tool holds the group's first line and the line being
read, not the file. GNU prints a line when the next one shows that its group is
complete, or at once when only the first line is wanted; stdout on a pipe may be
delayed, so timing is not compared.

**Divergences to state**, each with its own row: `--help` and `--version` print
the tool's own text; paths stay inside the working directory; a pipe whose
reader has gone gives a write error, not SIGPIPE; a closed standard output is
not reported; a closed standard input reads as empty, where GNU reports a bad
file descriptor; a named pipe as INPUT or OUTPUT gives `Illegal seek`; a new
OUTPUT name that ends in `/` gives `No such file or directory`, where GNU gives
`Is a directory`.

If a fixed input is false on the landed base, stop and report the mismatch;
do not build around it.

## Reuse

`Algorithm.Sorting.Dedup` proves the plain merge for whole lists. The tool works
line by line, so state in the literate file which part of `Dedup` still serves
it, and what a streaming law would need. Do not add the law here.

## Acceptance

- **AC-1.** Every row above matches GNU's stdout, stderr and exit in `ken run`.
  Expected bytes are recorded constants; no test runs `uniq`.
- **AC-2.** A line, a field and a group that fall across a chunk boundary give
  the same output as in one chunk.
- **AC-3.** Peak memory does not grow with the file, shown at 64 KiB and
  256 KiB for one long group and for all-different lines.
- **AC-4.** One native build is tried. If it builds, its output is a row. If it
  is refused, the literate file records the diagnostic, and the refusal does
  not block this package.
- **AC-5.** Mutations, each red on a named row and green on restore: print a
  group's last line instead of its first; print an empty line before the first
  group in `separate`; drop the last group when the file has no final LF. The
  new test has its read-set row. CI is green.

## Stop

- An option needs a host operation that does not exist.

Checks: 3 fired: `examples/uniq` is named by its own test, the read-set table
and the READMEs of `tail` and `cut`. 4 fired: every row was measured on GNU 9.7
here.
