---
id: SPEC-OPTIMIZATION-GREATEST-K-SATURATED
title: "Spec 72 §4.6 makes least_k at a bound covering the whole input equal the full stable cost sort, but §5's greatest_k has no such law: a client whose bound covers the input cannot conclude it got every candidate in descending order. Rule from a checked D0 at zero trust that greatest_k at such a bound equals the stable sort by cost_ge, with a seed whose refused twins claim the input order or the reversed ascending sort"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-05: the L3b catalog lane (Ergo ring: Optimization, Geometry, Linear algebra), rotating; operator 2026-09-13: every catalog package fully proved. Follows SPEC-LINEAR-ALGEBRA-TRACE-TRANSPOSE-SWAP. Steward-filed per COORDINATION section 2."
---

# A greatest-cost shortlist covering the input is the full descending sort

## Objective

`Algorithm.Optimization.Argmin` exports a public checked law
`greatest_k_saturated`, the §5 mirror of §4.6: when
`length a xs ≤ k`, `greatest_k a cost k xs` equals
`sort a (cost_ge a cost) xs` as lists, at zero trust, and spec 72
states it as §5.5 by its public type.

## Settled inputs (main `707ed4103`)

- **The model law.** §4.6 (spec 72 `:2065`) and `least_k_saturated`
  (`Argmin.ken.md:557`): public `(proof length for sort)` transports the
  bound to the sorted list, and public `(proof saturated for take)`
  (`Derived.ken.md:1324`) closes it. No new Derived proof is needed.
- **The target.** `greatest_k` is `take` of `sort` by `cost_ge`.
  §5.4 `greatest_k_prefix` (`Argmin.ken.md:1152`) is the last §5 law,
  directly before private `argmin_from` (`:1166`). §5.4 records 64
  public theorems and 72 public declarations.
- **Tests and seeds.** The pattern is
  `crates/ken-elaborator/tests/cat_optimization_least_k_saturated.rs`
  and `conformance/stdlib/optimization/seed-least-k-saturated.md`.
- **The catalog child goes to the Ergo ring** (L3b), not Foundation.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72 §5.5, the catalog law, a seed, the package test rows and the
count-bearing sentences. No §1-§5.4 operation or law type moves; no
kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the name, binder order and placement, the closing
  term, and every consumer root of the touched exports and counts across
  `catalog/`, `conformance/`, `crates/`, `spec/` and `library/`.
- **AC-1.** §5.5 states the law by its public type; CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted row is open in `cost`, `k` and `xs`. On
  §5.2's input (`[A, B, C, D]`, costs `[2, 1, 2, 3]`), `k = 4` and
  `k = 9` both give `[D, A, C, B]`; at `k = 3` the bound is false and the
  result `[D, A, C]` is not the full sort. Two refused twins, each on a
  fresh accepted prefix at `k = 4`: the result is the input order
  `[A, B, C, D]`, and it is the reversed ascending sort `[D, C, A, B]`,
  which swaps the tied `A` and `C`.

## Stop conditions

- The law needs a premise beyond the length bound, or a private helper
  beyond §4.6's route.
- Closing it needs a new public Data lemma or a change to a §5 type.
