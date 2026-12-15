---
id: APP-COREUTILS-COMM
title: "The coreutils comm tool does not exist. Build examples/comm over sorted_compare with bytes_ord_leq so its three-column output matches LC_ALL=C comm on two sorted files"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-SORTING-SORTED-COMPARE, APP-COREUTILS-TR]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. L3b successor to APP-COREUTILS-TR; the client SPEC-SORTING-SORTED-COMPARE names. Steward-framed, 2026-12-14."
---

# The comm client

## Objective

A new tool, `examples/comm/comm.ken`, with a README in the shape of
`examples/sort/README.md`.

- `comm FILE1 FILE2` prints three tab-indented columns, lines only in
  FILE1, only in FILE2, and in both, as `LC_ALL=C comm` does when both
  files are sorted.
- `-1`, `-2` and `-3`, alone or combined (`-12`, `-23`, `-13`,
  `-123`), suppress columns; the remaining columns shift left as GNU
  prints them.
- Lines are split as `sort` splits them, compared with
  `bytes_ord_leq`, and walked by `sorted_compare`; the column of each
  row comes from its constructor.

Out of scope: standard input as an operand, `--check-order`,
`--nocheck-order`, `--output-delimiter`, `-z` and `--total`. Unsorted
input is not diagnosed; the output is whatever the merge walk gives.

## Settled inputs

- **The package.** The CAT-SORTING-SORTED-COMPARE landing
  (`Algorithm.Sorting.SortedCompare`, spec §3.10 of
  `spec/50-stdlib/57-collections-and-views.md`). Release on it; call
  the operations by their landed names.
- **The program shape.** `examples/sort/sort.ken` and its test for
  reading a whole file, line splitting and `bytes_ord_leq`;
  `examples/head` for exit codes and stderr. Do not move the line
  splitter or the column printer into a package.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The tool, its README, one test file
`crates/ken-cli/tests/cat_coreutils_comm.rs`, and its `ci-read-sets.tsv`
rows. No change to any catalog package, the kernel, the surface or the
host.

## Acceptance

- **AC-1 (three columns).** On FILE1 `a b b c` and FILE2 `b c d` (one
  per line), output equals `LC_ALL=C comm`, held as an expected-output
  constant, including the duplicate `b` that pairs once. A mutation
  that prints `InBoth` rows in column 1 prints a different result.
- **AC-2 (suppression).** `-12`, `-3` and `-23` on the same pair each
  equal `LC_ALL=C comm` as constants.
- **AC-3.** Two empty files print nothing; one empty file prints the
  other in its own column. Invalid invocations and an unreadable file
  follow the `head` exit-code and stderr scheme. CI green.

## Stop

Hand back with a measurement if a 64 KiB pair runs out of memory or
time in the evaluator; that fix belongs to the package or runtime.
Also hand back if a settled package declaration differs on the landed
base.
