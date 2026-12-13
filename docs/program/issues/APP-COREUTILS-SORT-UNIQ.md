---
id: APP-COREUTILS-SORT-UNIQ
title: "The coreutils sort and uniq tools do not exist, while MergeSort, Dedup, Ord Bytes and Data.Text.Lines prove their parts with no client. Build examples/sort and examples/uniq over those packages so each tool's output is the package result on the file's records, matching LC_ALL=C sort and uniq"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WC-HEAD, CAT-SORTING-MERGE-SORT, CAT-ALGORITHM-SORTING-DEDUP, CAT-CLASSES-ORD-BYTES, CAT-DATA-TEXT-LINES]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application, starting with wc, head, sort, uniq. Second client pair, L3b successor to APP-COREUTILS-WC-HEAD. Steward-framed, 2026-12-13."
---

# The sort and uniq clients

## Objective

Two new tools, `examples/sort/sort.ken` and `examples/uniq/uniq.ken`,
each with a README in the shape of `examples/wc/README.md`.

- `sort FILE` prints the file's records in `LC_ALL=C sort` order, each
  followed by one LF. The order is `merge_sort` with the `Ord Bytes`
  order (`bytes_ord_leq`, or `Ord (List UInt8)` on the same bytes) on
  each record **without its LF**.
- `uniq FILE` prints the file's records with adjacent duplicates
  removed, as `LC_ALL=C uniq` does, each followed by one LF. The result
  is `dedup` with byte equality on each record without its LF.

Records are `Data.Text.Lines.lines` of the whole file. A record keeps
its LF and a nonempty unterminated tail is the last record (§77.2), so
the client strips the one trailing LF before comparing and writes one
LF after each output record. Both tools read the whole file through the
chunked `readRange` loop `wc` and `head` use. Stdin, flags (`-r`, `-n`,
`-u`, `-c`, `-d`), multiple operands and locale collation are out of
scope.

## Settled inputs (main `83df23096`, plus DEDUP routed `5986bb733`)

- **Sort.** `Algorithm/Sorting/MergeSort.ken.md`: `merge_sort` (`:70`),
  `merge_sorted`, `merge_perm`, `merge_sort_agrees`.
- **Uniq.** `Algorithm/Sorting/Dedup.ken.md` (DEDUP, routed): `dedup`,
  `dedup_no_adjacent`, `dedup_covers`. Build after it lands.
- **Order.** `Core/Classes/LawfulClasses.ken.md` `bytes_ord_leq`
  (`:2474`) and `instance Ord Bytes`, `Ord UInt8` (CAT-CLASSES-ORD-BYTES,
  `6c77d44b2`).
- **Records.** `Data/Text/Lines.ken.md` `split_lines` and `lines`
  (`:136`, `:152`).
- **The program shape and read loop.** `examples/wc/wc.ken`,
  `examples/head/head.ken` and their tests (APP-COREUTILS-WC-HEAD,
  routed `49c6e768b`). Reuse the read loop's shape; do not move it into
  a package in this WP.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The two tools, their READMEs, one test file per tool under
`crates/ken-cli/tests/`, and their `ci-read-sets.tsv` rows. No change to
any catalog package, the kernel, the surface or the host.

## Acceptance

- **AC-1 (sort order).** On a fixture whose file spans more than one
  client buffer, `sort` output equals `LC_ALL=C sort` on the same bytes,
  recorded as an expected-output constant. The fixture includes a
  record that is a prefix of another, a byte above `0x7f`, a byte below
  `0x0a` after a common prefix, and an unterminated final record. A
  mutation that compares records with their LF kept prints a different
  order on that fixture.
- **AC-2 (uniq adjacency).** On a fixture with an adjacent duplicate
  run, a non-adjacent repeat and an unterminated final record that
  duplicates the record before it, `uniq` output equals `LC_ALL=C uniq`.
  A mutation that removes non-adjacent repeats too prints a different
  result.
- **AC-3.** An empty file prints nothing. Exit codes and stderr follow
  the `wc` scheme for an invalid invocation and an unreadable file. CI
  green.

## Stop

Hand back with a measurement if a 64 KiB fixture runs out of memory or
time in the evaluator (the fold-throughput class, `evt_4szjvht7r9822`
item 2), or if native compilation of `bytes_ord_leq` is superlinear
(Adversary advisory `evt_4k293gw315nj4`). A fix to either belongs to the
package or the runtime, not the client.
