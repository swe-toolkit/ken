---
id: SPEC-SORTING-MERGE-SORT
title: "The catalog sorts only by insertion (quadratic), so a sort, uniq or merge utility over real input has no usable sort. Contract Algorithm.Sorting.MergeSort with its Completion laws list, and deliver merge and merge_sort with the laws that make merge_sort equal to the proved stable Derived sort"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-06: redirect the catalog lanes to systems and application programming (core utils, caches, queues, databases, network services, frameworks); first L3 package of that program. Steward-filed per COORDINATION section 2."
---

# A stable O(n log n) sort that provably equals the reference sort

Released 2026-12-11. The operator chose verified coreutils as the next
driving application, starting with `wc`, `head`, `sort` and `uniq`.
`sort` and `uniq` are this package's clients. The Architect D0 from the
2026-12-06 AC-0 stays in the WP thread; re-check it on the landed base.

## Objective

A new package `Algorithm.Sorting.MergeSort`
(`catalog/packages/Algorithm/Sorting/MergeSort.ken.md`) exports `merge`
and `merge_sort`. Its spec chapter states the package contract with a
`Completion laws` subsection (`agent/playbooks/spec/spec-author.md`,
"Catalog package contracts"). This WP proves the laws that tie
`merge_sort` to the existing proved sort. Clients: `sort`, `uniq` and
`comm`-style utilities, and sorted-run merging for storage.

## Settled inputs (main `93570cfe8`)

- **The reference sort.** `Data.Collections.Derived` `sort a le xs`
  (`Derived.ken.md:1939`) is insertion sort. It already proves
  `sorted for sort` (`:1967`), `perm for sort` (`:1997`),
  `length for sort` (`:2053`), `member for sort` (`:2071`) and
  `stable_class for sort` (`:2153`, premises `total` and `transitive`
  on `le`). Insertion places an element before an equal one, so it is
  stable on a total preorder.
- **The headline law transfers those facts.** Under `total` and
  `transitive`, `merge_sort a le xs = sort a le xs` as lists. Every
  `Derived` sort law then holds for `merge_sort` without a separate
  proof. `merge` must take the left element on a tie for this to hold.
- **The existing Sorting package is thin.** `InsertionSort.ken.md` has no
  public laws. This WP does not change it.
- **Termination.** Splitting by halves is not structural. The Architect
  rules the recursion form in AC-0, such as fuel bounded by `length` or
  a bottom-up pass over runs.
- **The catalog child goes to the Foundation ring** (L3).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (proposed; the Spec author rules the final list)

1. `merge_sorted`: sorted inputs give a sorted merge.
2. `merge_perm`: `merge xs ys` is a permutation of `xs ++ ys`.
3. `merge_sort_agrees`: under `total` and `transitive`,
   `merge_sort a le xs = sort a le xs`.
4. `merge_all_agrees`: k-way merge of sorted runs equals
   `sort a le (concat runs)` (database and external-sort client).
5. `dedup_sorted`: adjacent-duplicate removal on a sorted list keeps
   membership both ways and leaves no two adjacent equivalent elements
   (`uniq` client).

## Scope

A new spec 50-stdlib chapter, or a section of the chapter that owns
`Derived` sort (the Spec author chooses), stating `merge`,
`merge_sort` and their operations with `Completion laws` 1-3 only. The
catalog package delivers the same. Laws 4 and 5, with their operations,
are this lane's next WPs; this cut declares nothing for them. No `Derived` law, kernel or
surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It proves law 3 and rules the recursion form, names and
  binder order.
- **AC-1.** The chapter states every operation and the Completion laws
  by public type. The CV and the Architect review it, with a Decision.
- **AC-2.** A seed whose accepted rows sort `[3, 1, 2, 1]` to
  `[1, 1, 2, 3]` and keep tied payloads in input order (pairs keyed on
  the first field). Two refused twins: an unstable result that swaps the
  tied payloads, and a result that drops one duplicate.

## Stop conditions

- Law 3 needs a premise beyond `total` and `transitive`, or a change to
  a `Derived` type.
- The recursion form needs a kernel or termination-checker change.

Checks: 4 fired: the law 3 obligation is written above in the delivered
vocabulary (`sort a le xs`, `stable_class for sort` premises at
`Derived.ken.md:2153`). 3 fired: a new package has no consumers;
`InsertionSort.ken.md` is untouched. The line order the `sort` client
needs is `CAT-CLASSES-ORD-BYTES` (Foundation, in parallel).
