---
id: SPEC-OPTIMIZATION-LEAST-K-SHORTLIST
title: "Spec 72 proves that the k least candidates are the first k of the k+m least (§4, least_k_prefix), but no law says that selecting k from a shortlist of the k+m least gives the k least: a client that narrows a shortlist must rebuild the stable-sort fixed-point argument itself. Rule from a checked D0 at zero trust that least_k k (least_k (add k m) xs) is least_k k xs, and give a seed whose refused twin swaps the nesting"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Optimization follows Symbolic algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). The nested-selection form of least_k is absent. Steward-filed per COORDINATION section 2."
---

# Selecting from a shortlist of the least candidates

## Objective

`Algorithm.Optimization.Argmin` exports a public checked law. For every
`a`, `cost : a → Nat`, `k`, `m : Nat` and `xs : List a`, it states

`Equal (List a) (least_k a cost k (least_k a cost (add k m) xs))
(least_k a cost k xs)`,

with no premise. It holds at zero trust, and spec 72 states it by its
public type.

## Settled inputs (main `036dc0bda`; anchors re-checked at release)

- **The definition.** `least_k a cost k xs = take a k (sort a (cost_le a
  cost) xs)` (`Argmin.ken.md`, `pub fn least_k`).
- **The pieces exist.** `least_k_prefix` (`:537`) gives `least_k k
  xs = take k (least_k (add k m) xs)`. `least_k_sorted` (`:365`) gives the
  shortlist sorted. So the law needs `least_k k` of a stably sorted list to
  be its first `k`: a fixed point of stable `sort` on a sorted input.
  Derived exports `list_sorted_*` facts (`Derived.ken.md:4584`-`:4599`) but
  no public sort fixed point; `least_k_saturated` may already carry a
  private one. AC-0 rules the route and whether a helper belongs in Argmin
  or Derived.
- **No such law exists.** Argmin's `least_k` laws are length, membership,
  sortedness, tie order, class selection, separation, the `k = 1` forms,
  cost-order invariance, prefix, saturation, append merge and map. None
  selects from a `least_k` result.
- **Spec and tests.**
  - Spec 72 §4 ends at §4.9 (`72-optimization.md:2180`), and its count
    sentence is the file's last paragraph ("49 → 51, or 55 → 57 public
    declarations"), so the new section is §4.10.
  - The seed directory is `conformance/stdlib/optimization/`, beside
    `seed-least-k-prefix.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_optimization_least_k_prefix.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72 §4.10, the catalog law with any private helper, a seed, the
package test rows and the status lines. No §1 to §4.9 operation or law
type moves, and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-OPTIMIZATION-LEAST-K-APPEND-MERGE.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms, and where any helper lives;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §4.10 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `xs`, `k` and `m`. AC-0 shows that the
    row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    swaps the nesting: it claims `least_k (add k m) (least_k k xs)` is
    `least_k (add k m) xs`. At `k = 1`, `m = 1` and `xs = [1, 2]` with
    the identity cost, the left side is `[1]` and the right is `[1, 2]`,
    so the claim must refuse. Closed controls show both lists.
  - AC-0 picks the closing terms and may strengthen the seed, for example
    with an equal-cost row showing that ties keep input order.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside Argmin or Derived; report it
  rather than widening Core.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §4.9 operation or law type.

Checks: 4 fired. I read `least_k`, `least_k_prefix`, `least_k_sorted` and
`least_k_saturated` on `4d32e84a1`; the prefix law covers the outer `take`,
and the gap is the sort fixed point on a sorted shortlist. 3 fired. I
listed Argmin's public exports and found no law taking a `least_k` result
as input. 8 fired. The swapped twin selects more than the shortlist holds,
so it separates narrowing a shortlist from widening one.
