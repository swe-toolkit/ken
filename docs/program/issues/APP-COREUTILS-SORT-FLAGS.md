---
id: APP-COREUTILS-SORT-FLAGS
title: "examples/sort takes one file and no option. Add -n, -r and -u, several files and standard input so sort | uniq pipelines match GNU sort byte for byte"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 4 depth slot. Steward measured GNU sort 9.7 here, LC_ALL=C, 2026-12-22. Steward-framed 2026-12-22."
---

# sort with -n, -r and -u

## Objective

`sort [-nru] [FILE...]` prints what `LC_ALL=C sort` prints. Convert
`examples/sort/sort.ken` and its README into one literate
`examples/sort/sort.ken.md`, modelled on `expand` and `base64`, with usage,
divergences and authoring findings in its prose.

## Settled inputs (main `e82ba9f7e`)

- **Sorting.** `merge_sort` from `Algorithm.Sorting.MergeSort`, with the
  tool's own comparator. Its `merge_sort_agrees` law needs the comparator
  to be total and transitive. Prove both for each comparator the tool
  passes; add no new sort.
- **Files.** Records of all operands are sorted together. No operand, or
  the operand `-`, reads standard input as `examples/numfmt` does at
  `f3b57838a`. A file whose last line has no LF still ends its record.
- **Options.** Clustered or apart, before or after operands; `--` ends
  them; repeats are allowed. Any other option exits 2 with usage.
- **Numeric key (`-n`).** Skip leading blanks (space and tab), then an
  optional `-`, digits, and an optional `.` with digits. There is no `+`,
  exponent or thousands separator: `+4`, `abc` and the empty line are zero,
  `1e2` and `1,000` are one. Length is not bounded, so compare digit text,
  not a machine number. `-0`, `-.` and `.` equal zero; `12`, `00012` and
  `12.000` are equal.
- **Ties.** Without `-u`, keys that compare equal are ordered by the whole
  line's bytes. `-r` reverses the whole comparison, that tie-break
  included. With `-u` there is no tie-break: the first line in input order
  of each equal class is kept, also under `-r`.
- **Measured rows.** Input lines, in order: `10`, `9`, `-3`, `+4`, `abc`,
  empty, ` 2`, `09`, `1.5`, `1.25`, `-0`, `0`, `1,000`, `2x`, `-`, `--5`,
  `.5`, `9`. Output, joined here by `|`, with the empty line shown as
  nothing between bars:
  - `-n`: `-3||+4|-|--5|-0|0|abc|.5|1,000|1.25|1.5| 2|2x|09|9|9|10`
  - `-rn`: `10|9|9|09|2x| 2|1.5|1.25|1,000|.5|abc|0|-0|--5|-|+4||-3`
  - `-un`: `-3|+4|.5|1,000|1.25|1.5| 2|9|10`
  - `-run`: `10|9| 2|1.5|1.25|1,000|.5|+4|-3`
  - `-r`: `abc|9|9|2x|10|1.5|1.25|1,000|09|0|.5|-3|-0|--5|-|+4| 2|`
  - `-u`: `| 2|+4|-|--5|-0|-3|.5|0|09|1,000|1.25|1.5|10|2x|9|abc`
- **Long numbers.** `123456789012345678901234567890` sorts before
  `123456789012345678901234567891` under `-n`, and after it under `-nr`.
- **Failures.** A missing file prints `sort: cannot read: nope: No such
  file or directory`, prints no records and exits 2. A directory `d` prints
  `sort: read failed: d: Is a directory`, exit 2. Every operand is checked
  to exist before any is read, so `sort d nope` reports `nope`. These
  replace the tool's own messages and its exit 1. An absolute path is
  refused under the working-directory grant: record it as a divergence.
- **Pending overlap.** `CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE`
  `18306cbf6` changes four lines of `sort.ken` (the `ReadRangeError`
  type arguments). Whichever lands second carries them over.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** Every measured row, two files sorted together, standard input
  by default and through `-`, and both failure rows match GNU's bytes,
  stderr and exit. The landed rows of `cat_coreutils_sort` keep passing,
  except those that pin the old messages, exits or the refusal of flags.
- **AC-2.** Total and transitive are checked theorems for each comparator,
  and the tool's result is stated through `merge_sort_agrees`.
- **AC-3.** Mutations, each red on a named row and green on restore: drop
  the last-resort byte comparison; apply `-r` to the key only; keep the
  last line of an equal class under `-u`. CI is green.

## Stop conditions

- The order cannot be proved transitive without a new catalog law. Hand
  back with the lemma, and do not ship the comparator unproved.
- The tool needs a change to `Algorithm.Sorting.MergeSort`.

Checks: 3 fired: `examples/sort/sort.ken` is named by
`cat_coreutils_sort.rs` and `scripts/ci-read-sets.tsv`; both move with the
file. 4 fired: `merge_sort_agrees` takes `le` with total and transitive
premises (`MergeSort.ken.md:239`), which a comparator with ties can meet.
8 fired: without the tie-break `-n` puts `+4` before the empty line only
if the input does, and here it does, so the row differs from GNU.
