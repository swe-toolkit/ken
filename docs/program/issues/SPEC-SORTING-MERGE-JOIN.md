---
id: SPEC-SORTING-MERGE-JOIN
title: "The coreutils join client needs a merge walk that pairs every line of one sorted input with every line of the other that shares its key, and keeps the unpaired lines of each, and no spec chapter contracts it. Contract the walk with Completion laws, including that equal keys pair as a full cross product"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: [CAT-SORTING-MERGE-JOIN]
github: null
origin: "Operator 2026-12-11: verified coreutils. wc, head, sort, uniq, tail, cut, tr and the sorted-compare component are landed; comm is active. join is the next client: it reuses the sort order, cut's field split and the comm walk's shape. Steward-framed, 2026-12-14."
---

# Joining two sorted inputs on a key

## Objective

Contract the operation behind `LC_ALL=C join FILE1 FILE2`, with a
`Completion laws` list. Client: `examples/join`, which reads both files
whole, splits them into records and fields as `cut` does, and prints the
joined lines. The operation is generic over a Boolean order `le` on
records, as `sorted_compare` is. The client passes an order that compares
the join fields. The walk returns one tagged row per output line: first
unpaired, second unpaired, or joined. Field selection, output layout,
`-a`, `-v`, `-t` and the order check are client work, not part of the
contract.

## Settled inputs (main `0de91cec2`)

- **The neighbour.** Spec 57 §3.10 and
  `catalog/packages/Algorithm/Sorting/SortedCompare.ken.md` define
  `Compared a` and `sorted_compare`, which pair equal heads one for one.
  `join` differs only on equal keys, so do not change §3.10.
- **GNU meaning to match.** Compare the heads by key. A smaller first
  key is first-unpaired, and a smaller second key is second-unpaired.
  On equal keys, take the run of equal-key lines from each input and
  emit one joined row per pair, in the order: each first-run line, then
  every second-run line against it. So keys `b b` against `b b` give
  four joined rows.
- **Available vocabulary.** `Data.Collections.Derived` has `is_sorted`,
  `eq_from_ord`, `count`, `filter`, `map` and `concat_map`;
  `Data.Numeric.Nat.Arithmetic` has `mul`. The laws below can be stated
  with these alone.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `join_sound`: every joined row pairs a first-input record and a
   second-input record that `eq_from_ord le` calls equal. This holds for
   any inputs, sorted or not.
2. `join_count`: for sorted inputs and a transitive order, the joined
   rows whose first record is equivalent to `v` number `count xs v`
   times `count ys v`.
3. `join_unpaired`: for sorted inputs and a transitive order, the
   first-unpaired records are exactly the first input filtered to the
   records with no equivalent in the second, in order, and symmetrically
   for the second.

## Acceptance

- **AC-0 (Architect).** Rules the home (`Algorithm.Sorting` beside
  `SortedCompare`, or elsewhere), the names, the row type (a new type,
  or `Compared a` reused with `InBoth` as the joined row), and the
  recursion shape for the run-by-run walk.
- **AC-1.** The section states the operation, its row type, its
  projections and every law by public type. The CV and the Architect
  review it, with a Decision.
- **AC-2.** A seed on keyed records: the first input has keys `a b b c`
  and the second has keys `b b d`. It yields first-unpaired `a`, four
  joined `b` rows in the stated order, first-unpaired `c`, and
  second-unpaired `d`. Refused twin: the one-for-one walk of §3.10
  yields two joined `b` rows, so law 2 gives 2, not 4.

## Stop

Hand back if law 1 needs sortedness, if any law needs a primitive byte
operation or a new class, or if the contract needs a change to §3.10.

The catalog child goes to Foundation on landing. The `join` client goes
to Ergo after `comm`.
