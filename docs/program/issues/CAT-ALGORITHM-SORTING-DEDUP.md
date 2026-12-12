---
id: CAT-ALGORITHM-SORTING-DEDUP
title: "The coreutils `uniq` and `sort | uniq` clients need adjacent-duplicate removal with proved laws, and spec §3.9 contracts Algorithm.Sorting.Dedup but no package exists. Deliver the package with `dedup` and its four checked Completion laws"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-SORTING-DEDUP-ADJACENT]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application (wc, head, sort, uniq). Catalog child of SPEC-SORTING-DEDUP-ADJACENT. Foundation ring (L3) builds the component; the Ergo ring builds the `uniq` client on it. Steward-framed."
---

# The adjacent-dedup package and its laws

## Objective

A new package `Algorithm.Sorting.Dedup`
(`catalog/packages/Algorithm/Sorting/Dedup.ken.md`) exports `dedup` and
the four Completion laws of spec §3.9 exactly as stated:
`dedup_sublist`, `dedup_no_adjacent`, `dedup_covers` and
`dedup_sorted_distinct`. Clients: coreutils `uniq`, and `sort | uniq`
over `Algorithm.Sorting.MergeSort`.

## Settled inputs (spec `SPEC-SORTING-DEDUP-ADJACENT`; release on its landing)

- **The contract.** §3.9 of `spec/50-stdlib/57-collections-and-views.md`,
  routed at exact `7338101f4` (`dec_1t5b45rzqgj9s`). If the landed text
  differs, the landed text governs.
- **The design and law 4.** The Architect's AC-0 (`evt_6kd4wmc0eg85y`).
  `dedup` compares each element with the last kept one, and the helper
  `dedup_after` is private. Law 4 needs transitivity only. The checked
  development of `dedup` and law 4 is
  `local/architect-shared/dedup-ac0/Dedup.ken.md` (sha256
  `e4bbed986d04ec48…`). Its proof route and traps (`bool_refl` rather than
  an inline `Refl`; prove the law over an abstract `eq` with a
  `false_back` hypothesis, then instantiate it at `eq_from_ord`) are in
  the ruling.
- **Imports, all present on `901bf7e48`.** `Data.Collections.Derived`:
  `list_append` `:103`, `list_elem` `:171`, `map` `:560`, `filter` `:605`,
  `is_sorted` `:690` and `eq_from_ord` `:1913`. `Core.Logic.Conjunction`:
  `And`. `Core.Classes.LawfulClasses`. There is no MergeSort dependency in
  either direction.
- **The seed.** `conformance/stdlib/collections/seed-dedup-adjacent.md`
  imports this package. Its law-client fence applies all four laws.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package file, with `dedup` and the four laws proved in Ken, no
`Axiom`, `trusted_base()` unchanged as an identity set, and no primitive,
kernel, surface or `Derived` change.

## Acceptance

- **AC-1.** The four laws are kernel-checked at the §3.9 types. Change the
  True arm of `dedup_after` to recurse with `y` as the last kept element
  (that is, compare with the previous input element), and the
  `dedup_no_adjacent` proof is refused. Drop the head from `dedup`'s Cons
  arm, and the `dedup_covers` proof is refused. For each mutation, name
  the law that refuses.
- **AC-2.** The seed's cases run as written, including the global-dedup
  and keep-last twins, which must be refused.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if a law needs a premise beyond the ones §3.9 states, a new
trusted declaration, or a change to `Derived`.

Checks: 4 fired: every import named above is at its line on `901bf7e48`.
3 fired: `catalog/packages/Algorithm/Sorting/` on `901bf7e48` holds only
`InsertionSort`. `MergeSort` is routed (`31475552d`) but not yet landed.
The only public `dedup` consumer is the spec seed; the private `dedup` in
`Algorithm.Graphs.Dependency` is unaffected.
