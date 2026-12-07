---
id: SPEC-OPTIMIZATION-GREATEST-K-COST-ORDER-INVARIANT
title: "Spec 72 §4.4 makes least_k invariant under a strict-order-preserving cost transform, but §5's greatest_k has no such law: a client that rescales costs by an order-preserving map cannot conclude the greatest-k shortlist is unchanged. Rule from a checked D0 at zero trust that greatest_k under comp f cost equals greatest_k under cost, given §4.4's same_order premise, with a seed whose refused twin drops the premise"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-05: \"Once the CI changes have landed, let's open a second lane for catalog work\" (L3b, Ergo ring: Optimization, Geometry, Linear algebra); operator 2026-09-13: every catalog package fully proved. First L3b slice. §4.4 gives the least-k law; §5 stops at its eight base laws. Steward-filed per COORDINATION section 2."
---

# The greatest-k shortlist ignores an order-preserving cost transform

## Objective

`Algorithm.Optimization.Argmin` exports a public checked law
`greatest_k_cost_order_invariant`, the §5 mirror of §4.4: under the same
`same_order` premise, `greatest_k a (comp a Nat Nat f cost) k xs` equals
`greatest_k a cost k xs` as lists, at zero trust, and spec 72 states it
as §5.3 by its public type.

## Settled inputs (main `9bae6ec6a`)

- **The model law.** §4.4 (spec 72 `:1932`) and
  `least_k_cost_order_invariant` (`Argmin.ken.md:521`): the route derives
  pointwise equality of `cost_le` from `same_order` and carries it through
  `sort::comparator_cong` and `take`.
- **The target.** §5 defines `cost_ge` as `cost_le` with arguments
  swapped and `greatest_k` as `take` of `sort` by `cost_ge` (`:2470`).
  §5.1 has eight laws (`Argmin.ken.md:939`-`:1111`); §5.2 (`:2548`) ends
  the chapter. Whether the §4.4 route closes unchanged through `cost_ge`,
  or needs one private bridge, is an AC-0 call.
- **Tests and seeds.** The pattern is
  `crates/ken-elaborator/tests/cat_optimization_least_k_cost_order.rs`
  and `conformance/stdlib/optimization/seed-least-k-cost-order-invariance.md`;
  the §5 rows live in `cat_optimization_greatest_k.rs` and
  `seed-greatest-k.md`.
- **The catalog child goes to the Ergo ring** (L3b), not Foundation.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

Spec 72 §5.3, the catalog law, a seed, the package test rows and the
count-bearing sentences (§5.2's "sixty-two public theorems"). No §1-§5.2
operation or law type moves; no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the name, binder order and placement, the closing
  term, and every consumer root of the touched exports and counts across
  `catalog/`, `conformance/`, `crates/`, `spec/` and `library/`.
- **AC-1.** §5.3 states the law by its public type; CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted row is open in `cost`, `f`, `k` and `xs`
  under the premise. Its refused twin, on a fresh accepted prefix, drops
  `same_order` and uses a flattening transform on §5.2's four-label input
  (`[2, 1, 2, 3]`): flattening yields input order `[A, B]` at `k = 2`,
  the original yields `[D, A]`.

## Stop conditions

- The law needs a premise beyond §4.4's `same_order`.
- Closing it needs a public Data lemma or a change to a §5.1 type.

Checks: 3 fired: grepped crates/, conformance/, catalog/, spec/ for
`greatest_k` and `least_k_cost_order`; the two test files and two seeds
named above are the consumers; counts sweep is AC-0's.
