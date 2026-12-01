---
id: SPEC-OPTIMIZATION-LEAST-K-SORTED-INPUT
title: "Spec 72 §4 proves least_k's length, order, ties, prefix, saturation, merge, map and shortlist laws, but none says what it returns on input that is already in cost order: a client that keeps its candidates sorted by cost must re-derive that selection is just the first k. Rule from a checked D0 at zero trust that a cost-sorted xs gives least_k k xs = take k xs, and give a seed whose refused twin drops the sortedness premise"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Optimization follows Symbolic algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). §4.6 covers a bound at or above the length; this is the matching law for input order. Steward-filed per COORDINATION section 2."
---

# Selection from cost-sorted input is its prefix

## Objective

`Algorithm.Optimization.Argmin` exports a public checked law. For every
`a`, `cost : a → Nat`, `k : Nat` and `xs : List a`, it states

`is_sorted a (cost_le a cost) xs → Equal (List a) (least_k a cost k xs)
(take a k xs)`.

It holds at zero trust, and spec 72 states it by its public type.

## Settled inputs (main `885723be5`; anchors re-checked at release)

- **The operation.** `least_k` is `take a k (sort a (cost_le a cost) xs)`
  (`Argmin.ken.md:334`); `cost_le` is `leq_nat` on costs (`:332`).
- **The part exists.** Derived's public `(proof sorted_fixed for sort)`
  (`Data/Collections/Derived.ken.md:2371`) gives `sort a le xs = xs` from
  `is_sorted a le xs`, so `cong` under `take a k` is the expected route.
  AC-0 rules it.
- **No such law exists.** Argmin's `least_k` laws run from
  `least_k_length` (`:337`) to `least_k_shortlist` (`:620`); none takes a
  sortedness premise on the input. §4.6's `least_k_saturated` (`:551`)
  fixes the bound, not the order.
- **Spec and tests.**
  - Spec 72 ends at §4.10 (`72-optimization.md:2244`, file end `:2295`).
    Its last paragraph gives 52 public theorems (58 public declarations),
    so the new section is §4.11.
  - The seed goes in `conformance/stdlib/optimization/`, beside
    `seed-least-k-saturated.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_optimization_least_k_saturated.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72 §4.11, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §4.10 operation or law type moves,
and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §4.11 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `xs` and `k` and takes the sortedness
    premise. AC-0 shows that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the premise. On two candidates of costs 2 then 1 and `k = 1`,
    selection gives the cost-1 candidate while `take` gives the cost-2
    one, so it must refuse. Closed controls show both results, and a
    sorted input with a cost tie, where both sides keep input order.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond sortedness.
- The proof needs a new public export outside Argmin; report it rather
  than widening Derived.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §4.10 operation or law type.

Checks: 4 fired. I read `least_k`, `cost_le` and Derived's `sorted_fixed`
on `885723be5`; the route is one `cong`. 3 fired. I listed Argmin's
`least_k` laws and found none with a sortedness premise on the input. 8
fired. The unsorted twin selects a different candidate than `take` at
`k = 1`, so it separates the law from a claim that selection never
reorders.
