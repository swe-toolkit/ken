---
id: SPEC-SORTING-DEDUP-ADJACENT
title: "The coreutils `uniq` client needs adjacent-duplicate removal whose output provably covers its input, and `sort | uniq` needs global uniqueness on sorted input, but no package contracts either. Contract the operation with its Completion laws so the Foundation child can build it"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application (wc, head, sort, uniq). Law 5 of SPEC-SORTING-MERGE-SORT's proposed list, deferred there to this WP. Steward-framed."
---

# Adjacent-duplicate removal for `uniq`

## Objective

`uniq` keeps the first line of each run of equal adjacent lines. A spec
section states a list operation `dedup` that does this under a caller's
`Bool` equivalence, with a `Completion laws` subsection
(`agent/playbooks/spec/spec-author.md`, "Catalog package contracts").
The Foundation ring builds the catalog child. Clients: `uniq`, and
`sort | uniq` over `merge_sort` (§3.8 of
`spec/50-stdlib/57-collections-and-views.md`).

## Settled inputs (main `e39ee5edb`)

- **The sort side has landed.** §3.8 contracts `merge`/`merge_sort`;
  the catalog child `CAT-SORTING-MERGE-SORT` (`31475552d`) is routed.
  `Data.Collections.Derived` supplies `is_sorted` (`:690`), `Perm`
  (`:1926`), `list_elem` (`:171`) and `filter` (`:605`) for `List`.
- **`uniq` compares whole lines by byte equality** (C locale). The
  operation takes the comparator as an argument, as `merge_sort` takes
  `le`, so a client passes byte equality or an equivalence derived from
  `le`.
- **Law 4 of the merge-sort list (`merge_all_agrees`) is dropped.** No
  client among `wc`, `head`, `sort` and `uniq` needs a k-way merge.

## Completion laws (proposed; the Spec author rules the final list)

1. `dedup_sublist`: `dedup eq xs` is a subsequence of `xs`.
2. `dedup_no_adjacent`: no two adjacent output elements satisfy `eq`.
3. `dedup_covers`: when `eq` is an equivalence, every element of `xs`
   is `eq` to some element of `dedup eq xs`.
4. `dedup_sorted_distinct`: on a list sorted by `le`, with `eq x y`
   meaning `le x y` and `le y x`, no two output elements satisfy `eq`
   anywhere. This is the `sort | uniq` law.

## Scope

One spec section, whose home the Spec author chooses (a §3.9 beside
§3.8, or a list-operations chapter), stating `dedup` by public type
and its Completion laws, plus a seed. No `Derived` change, kernel or
surface change.

## Acceptance

- **AC-0 (Architect, before spec text).** A checked development on the
  landed base, rc 0, no `Axiom`, with `trusted_base()` unchanged as an
  identity set. It proves law 4 and fixes the name, binder order and
  home.
- **AC-1.** The section states the operation and its laws by public
  type. The CV and the Architect review it, and a Decision closes it.
- **AC-2.** A seed whose accepted rows map `[1, 1, 2, 1]` to
  `[1, 2, 1]` and sorted `[1, 1, 2, 3, 3]` to `[1, 2, 3]`, and keep the
  first payload of a run (pairs keyed on the first field). Two refused
  twins: a global dedup that gives `[1, 2]` for the first row, and a
  result that keeps the last payload of a run.

## Stop conditions

- Law 4 needs a premise beyond `total` and `transitive` on `le`, or a
  change to a `Derived` type.
- Any law needs a new trusted declaration.
