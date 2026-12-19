---
id: APP-COREUTILS-JOIN
title: "The coreutils join tool does not exist. Build examples/join over the proved merge_join walk so its output matches join byte for byte on sorted input"
status: active
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-SORTING-MERGE-JOIN]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of CAT-SORTING-MERGE-JOIN (L3b). Steward-framed, 2026-12-15."
---

# The join client

## Objective

A new tool, `examples/join/join.ken`, with a README in the shape of
`examples/comm/README.md`. `join [-a N] [-v N] FILE1 FILE2` joins two
sorted files on their first field, using `merge_join` from
`Algorithm.Sorting.MergeJoin`.

## Settled inputs

- **Release.** Release when CAT-SORTING-MERGE-JOIN `87316f409` (routed)
  lands. Stack on NL if NL has not landed by then and both add
  `scripts/ci-read-sets.d/<test-stem>.tsv` rows.
- **Model.** `examples/comm/comm.ken` is the model. It reads two files,
  cuts them with `lines`, orders keys with `bytes_ord_leq`, and walks
  them with `sorted_compare`. Join replaces the walk with `merge_join`
  over records keyed on field 1.
- **Proved properties.** The README names the three laws behind the
  output:
  - `merge_join_sound`: every joined row has equal keys;
  - `merge_join_count`: equal keys pair as a full cross product;
  - `merge_join_unpaired`: the `-a` and `-v` rows are exactly the
    unmatched records, in order.
  Field splitting and output assembly are the tool's own definitions. No
  new catalog law.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`).**
  - Fields are separated by blanks. The key is field 1. Each output line
    is the key, then the rest of FILE1's fields, then the rest of
    FILE2's fields, separated by single spaces.
  - FILE1 `a 1/b 2/b 3/d 4` joined with FILE2 `b x/b y/c z/d w` prints
    `b 2 x/b 2 y/b 3 x/b 3 y/d 4 w` (`/` stands for LF). Equal keys pair
    as a cross product, ordered by FILE1 and then FILE2.
  - `-a1` also prints FILE1's unpaired lines (`a 1`) in merge order.
    `-v2` prints only FILE2's unpaired lines (`c z`).
  - A missing file prints `join: NAME: No such file or directory` and
    exits 1.
- **Divergences.** The README records each:
  - `-t`, `-1`, `-2`, `-o`, `-e`, `-i` and locale collation are not
    supported; they exit 2 with usage.
  - GNU checks order lazily: it reports `join: F:N: is not sorted:
    LINE`, then `join: input is not in sorted order`, and exits 1 only
    when an out-of-order line is unpairable, after printing earlier
    rows. This tool checks both inputs with `is_sorted` before the
    walk. It prints the same two messages for the first out-of-order
    line, prints no rows, and exits 1.
  - With fewer than two FILE operands, or with `-` as a file, the tool
    exits 2 with usage.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `join` on the same bytes
  for each of these:
  - the cross-product example above;
  - `-a1`, `-a2`, `-v1` and `-v2` on it;
  - an empty FILE1;
  - lines with leading blanks and runs of blanks;
  - an unterminated last record.
  Record the constants from GNU.
- **AC-2.** Exit codes follow head's scheme: 2 for usage, 1 for an
  unreadable file (named) or unsorted input, and 3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - pair equal-key runs one for one, not as a cross product;
  - drop `-a1`'s unpaired rows;
  - key on field 2.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row,
  and CI is green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  MergeJoin.
- A 64 KiB pair of files does not finish or runs out of memory. Record
  it as a GAP with its size and time, as COMM did.

Checks: 4 fired: comm imports `sorted_compare` and `bytes_ord_leq` on
main 7e4499457. `merge_join` and its three laws are at MergeJoin.ken.md
lines 67-124 on `87316f409`. 8 fired: each AC-3 mutation changes bytes
that an AC-1 row pins.
