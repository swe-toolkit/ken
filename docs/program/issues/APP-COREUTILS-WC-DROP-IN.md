---
id: APP-COREUTILS-WC-DROP-IN
title: "examples/wc counts named files only and takes no option. Give it GNU wc's whole option surface, standard input, column widths, error lines and exit codes, in bounded memory"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-CAT-DROP-IN, APP-COREUTILS-RESOURCE-IO-ERROR-ADOPTION, CAT-DATA-NUMERIC-NAT-TO-INT]
blocks: []
github: null
origin: "Operator 2026-12-18 and 2026-12-22: coreutils cycle 6, parity slot, one landed tool to feature parity with the original. Steward measured GNU wc 9.7 here, LC_ALL=C, 2026-12-23. Steward-framed 2026-12-23."
---

# wc as a drop-in

## Objective

`wc` prints what GNU `wc` prints with `LC_ALL=C`: the same bytes, stderr
lines and exit codes on its whole option surface. Convert `examples/wc/wc.ken`
and its README into one literate `examples/wc/wc.ken.md`, and move its tests
and its other consumer, `cat_system_io_fold_file.rs`, with it.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

`examples/cat/cat.ken.md` is the model for options, standard input and
messages. `file_metadata` gives a file's size and kind. No new host operation
is needed.

**Options:** `-c --bytes`, `-m --chars`, `-l --lines`, `-w --words`,
`-L --max-line-length`, `--total=WHEN`, `--files0-from=F`, `--debug`,
`--help`, `--version`, `--`. Options and operands mix. A long
option, and WHEN, may be cut short while it stays unambiguous: `--lin`,
`--m` is `--max-line-length`, `--total=on` is `only`.

**Order.** Lines, words, characters, bytes, longest line, whatever order the
options come in. No option means `-lwc`. In this locale `-m` equals `-c`.

**Files** used below: `a` is `one two\nthree\n`, `b` is `x\ty\n  z`, `big` is
`seq 100000`, `e` is empty, `d` is a directory, `no` does not exist.

**Width.** Every number in a run is right-aligned to one width, with one space
between columns:

- 1 for a single operand with a single count, for standard input with a single
  count, for `--total=only`, and for names read from a pipe;
- otherwise the number of digits in the sum of the sizes of the regular files,
  and at least 7 if any operand that exists is not a regular file.

| command | stdout |
|---|---|
| `wc a b` | ` 2  3 14 a`, ` 1  3  7 b`, ` 3  6 21 total` |
| `wc -l a` | `2 a` |
| `wc -l a big` | `     2 a`, `100000 big`, `100002 total` |
| `wc -lwcmL a b` | ` 2  3 14 14  7 a`, ` 1  3  7  7  9 b`, ` 3  6 21 21  9 total` |
| `wc e` | `0 0 0 e` |
| `cat a \| wc` | `      2       3      14` |
| `cat a \| wc -l` | `2` |
| `cat a \| wc -l - b` | `      2 -`, `      1 b`, `      3 total` |
| `cat a \| wc - -` | the second `-` counts nothing |
| `wc a no` | ` 2  3 14 a`, ` 2  3 14 total`, exit 1 |

**Total.** `auto` prints it for more than one operand, failed ones included.
`always` prints it for one. `never` drops it. `only` prints it alone, without
the word `total`. The total of `-L` is the maximum. The last `--total` wins.

**Words and widths, by byte.** A word is a run of bytes other than HT, LF, VT,
FF, CR, SP **and 0xA0**. With `POSIXLY_CORRECT` in the environment, 0xA0 does
not separate. For `-L`: a printable byte is 1 wide, HT goes to the next
multiple of 8, LF, CR and FF end the line, and every other byte is 0 wide.

| input | `-w` | `-L` |
|---|---|---|
| `a\xa0b` | 2, or 1 with `POSIXLY_CORRECT` | 2 |
| `\x01 \x01` | 2 | 1 |
| `ab\rcdefg\rx` | 3 | 5 |
| `abc\vde` | 2 | 5 |
| `12345678\tz` | 2 | 17 |

**`--files0-from=F`** reads names ended by NUL, the last NUL optional; `-` is
standard input.

| case | result |
|---|---|
| `a\0b\0` | as `wc a b`; from a pipe, width 1 |
| `a\0\0b` from a pipe | `2 3 14 a`, then `wc: -:2: invalid zero-length file name`, then `b` and the total, exit 1 |
| no name at all | no output, exit 0 |
| the name `-` when F is `-` | `wc: when reading file names from stdin, no file name of '-' allowed`, exit 1 |
| an operand as well (*) | `wc: extra operand 'a'`, then `file operands cannot be combined with --files0-from`, exit 1 |
| F is missing | `wc: cannot open 'no' for reading: No such file or directory`, exit 1 |
| F is a directory | `wc: d: read error: Is a directory`, exit 1 |

**Errors.** Each exits 1; an operand's error does not stop the run. The starred
ones end with ``Try 'wc --help' for more information.``

| cause | text |
|---|---|
| `no` | `wc: no: No such file or directory`, no count line |
| `d` | a line of zeros for `d`, then `wc: d: Is a directory` |
| an empty operand | `wc: invalid zero-length file name` |
| `-q`, `--bogus` (*) | `invalid option -- 'q'`, `unrecognized option '--bogus'` |
| `--total` alone, `--lines=3` (*) | `option '--total' requires an argument`, `option '--lines' doesn't allow an argument` |
| `--total=x`, `--total=a` (*) | `invalid argument 'x' for '--total'`, `ambiguous argument 'a' for '--total'`, each followed by `Valid arguments are:` and `  - 'auto'`, `always`, `only`, `never`, one per line |
| standard output refuses | `wc: write error` |

A name with a newline is quoted in the count line as in an error, and any
other name is printed raw: `wc 'sp ace'` ends `2 sp ace`.

**Counts.** The tool keeps its own counts as `Int`, because its word rule and
its line widths differ from `Data.Text.Lines`.

**Divergences to state**, each with its own row:

- `wc < a` and `wc --files0-from=- < list` align as for a pipe: a program
  cannot ask for the size of its standard input.
- `--help` and `--version` print the tool's own text.
- `--debug` prints nothing. With `-l`, GNU names the processor feature it uses.
- Paths stay inside the working directory, as in the other file tools.

If a fixed input is false on the landed base, stop and report the mismatch;
do not build around it.

## Acceptance

- **AC-1.** Every row above matches GNU's stdout, stderr and exit in
  `ken run`. Expected bytes are recorded constants; no test runs `wc`.
- **AC-2.** A word, a tab stop and a CR that fall on either side of a chunk
  boundary give the same counts as in one chunk.
- **AC-3.** Peak memory does not grow with the file, shown for the same mixed
  text at 64 KiB and 256 KiB. The literate file gives the numbers and says that
  the old tool's memory was already flat (`RT-NAT-EVAL-BINARY`).
- **AC-4.** One native build is tried with `-l`. If it builds, its output is a
  row. If it is refused, the literate file records the diagnostic, and the
  refusal does not block this package.
- **AC-5.** Mutations, each red on a named row and green on restore: forget the
  in-word flag at a chunk boundary; take the width from the counts, not the
  sizes; end the run at the first missing file. The renamed or new test has its
  read-set row. CI is green.

## Stop

- A row needs a new host operation or a change to a package's meaning.

Checks: 3 fired: `examples/wc` is named by `cat_coreutils_wc.rs`,
`cat_system_io_fold_file.rs` and `scripts/ci-read-sets.tsv`, and nowhere in
`catalog/`, `conformance/` or `scripts/` besides. 4 fired: `file_metadata`
returns size and kind in `examples/du/du.ken.md`; nothing gives either for
standard input, so that is a divergence. 8 fired: `wc a b` has width 2 from
the sizes (21) and from the counts (21), so the width mutation needs
`wc -l a b`, whose counts need one column and whose width is 2.
