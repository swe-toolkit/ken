---
id: CAT-SORTING-MERGE-SORT
title: "The coreutils `sort` and `uniq` clients need a stable O(n log n) sort, and spec §3.8 contracts Algorithm.Sorting.MergeSort but no package exists. Deliver the package with merge, merge_sort and the three checked Completion laws, so merge_sort provably equals the Derived reference sort"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-SORTING-MERGE-SORT]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application (wc, head, sort, uniq). Catalog child of SPEC-SORTING-MERGE-SORT (Foundation ring, L3). Steward-framed."
---

# The merge-sort package and its laws

## Objective

A new package `Algorithm.Sorting.MergeSort`
(`catalog/packages/Algorithm/Sorting/MergeSort.ken.md`) exports `merge`,
`merge_sort` and the Completion laws `merge_sorted`, `merge_perm` and
`merge_sort_agrees`, exactly as spec §3.8 states them. Clients: the
coreutils `sort` and `uniq` tools, with lines ordered by `Ord Bytes`
(`CAT-CLASSES-ORD-BYTES`).

## Settled inputs (spec `d75a65872`, routed; release on its landing)

- **The contract.** `spec/50-stdlib/57-collections-and-views.md` §3.8:
  the two signatures, the left-wins tie rule, the fuel recursion
  (fuel = input length, zero fuel falls back to `Derived.sort`, split at
  `⌊n/2⌋`), private helpers, and the three theorem types.
- **The reference.** `Data.Collections.Derived` (`Derived.ken.md`):
  `list_append` `:103`, `is_sorted` `:690`, `Perm` `:1926`, `sort`
  `:1939`, `proof perm for sort` `:1997`, `proof stable_class for sort`
  `:2153`.
- **The proof design.** The Architect's checked D0 in the
  `SPEC-SORTING-MERGE-SORT` thread (anchor `evt_48rksmv4k0xx4`) inducts
  on fuel for law 3: merging the two reference-sorted halves is the
  reference sort of their append. It does not need the fuel bound to be
  sufficient.
- **The seed.** `conformance/stdlib/collections/seed-merge-sort.md`
  imports `merge` and `merge_sort` from this package.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package file, with the two operations and three laws proved in Ken,
no `Axiom`, `trusted_base()` unchanged as an identity set, and no change
to `Derived`, `InsertionSort`, the surface language or the kernel.

## Acceptance

- **AC-1.** The three laws are kernel-checked at the §3.8 types. A
  mutation of `merge` to take the right head on a tie leaves
  `merge_sort_agrees` refused.
- **AC-2.** The seed's cases run as written. `merge-sort-stable`
  accepts; `refuses-swapped-tie` and `refuses-dropped-duplicate` refuse
  at the `Refl` comparison; the law-client cases accept by applying the
  public theorems.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if law 3 needs a premise beyond `total` and `transitive`, a
`Derived` change, or a termination-checker change.

Checks: 4 fired: every enabler is named above at its line on
`bdf469225` (`Derived` exports) or in routed spec `d75a65872` (§3.8
types, seed imports). 3 fired: grep for `MergeSort` in `catalog/` and
`conformance/` on `bdf469225` has no hits; the only consumer is the
routed seed.
