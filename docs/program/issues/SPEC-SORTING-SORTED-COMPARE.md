---
id: SPEC-SORTING-SORTED-COMPARE
title: "The coreutils comm client needs a merge walk that classifies the lines of two sorted inputs as first-only, second-only or common, and no spec chapter contracts it. Contract the walk with Completion laws, including that each input is recovered exactly from the output"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: [CAT-SORTING-SORTED-COMPARE]
github: null
origin: "Operator 2026-12-11: verified coreutils, starting with wc, head, sort, uniq. Those, tail, cut and the tr component are landed or routed; comm is the next client and reuses the sort order. Steward-framed, 2026-12-14."
---

# Comparing two sorted inputs

## Objective

Contract the operation behind `LC_ALL=C comm FILE1 FILE2`, with a
`Completion laws` list. Client: `examples/comm`, which reads both files
whole, splits them into records as `sort` and `uniq` do, and prints the
three columns. The operation is generic over a Boolean order `leq`, as
`merge_sort` is, and returns one tagged row per output line: first-only,
second-only, or common. Column layout, tabs, `-1 -2 -3` and the order
check are client work, not part of the contract.

## Settled inputs (main `643f07a9a`)

- **The order.** `examples/sort` sorts with `merge_sort Bytes
  bytes_ord_leq` (`Algorithm.Sorting.MergeSort`,
  `Core.Classes.LawfulClasses`). The client calls the walk with the same
  `bytes_ord_leq`, so `comm` agrees with `sort` on what sorted means.
- **GNU meaning to match.** The walk compares the heads of the two
  inputs. A smaller first head is first-only, a smaller second head is
  second-only, and equal heads form one common row that consumes one
  line from each input. Duplicates pair one for one: `a a` against `a`
  gives one common `a` and one first-only `a`.
- **The model.** §77 and §78: a `Completion laws` list, laws at the
  stated public type, and an AC-2 seed with a refused twin.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `compare_recovers`: keeping the first-only and common rows gives back
   the first input exactly, and keeping the second-only and common rows
   gives back the second. This holds for any inputs, sorted or not.
2. `compare_common_count`: for sorted inputs, each value occurs in the
   common rows as many times as the smaller of its counts in the two
   inputs.
3. `compare_sorted`: for sorted inputs, the row values in output order
   are sorted.

## Acceptance

- **AC-0 (Architect).** Rules the home (`Algorithm.Sorting` beside
  `MergeSort` and `Dedup`, or elsewhere), the names, the row type, and
  how law 2 states equality from `leq`.
- **AC-1.** The section states the operation, its row type and every
  law by public type. The CV and the Architect review it, with a
  Decision.
- **AC-2.** A seed comparing `a b b c` with `b c d` yields first-only
  `a`, common `b`, first-only `b`, common `c`, second-only `d`. Refused
  twin: a walk that keeps the second cursor in place on a common row
  yields two common `b` rows, so the second input recovered by law 1 is
  `b b c d`, not `b c d`.

## Stop

Hand back if law 1 needs sortedness, or if any law needs a primitive
byte operation or a new class.

The catalog child goes to Foundation on landing. The `comm` client goes
to Ergo after its `tr` client.
