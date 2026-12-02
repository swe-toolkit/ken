---
id: SPEC-OPTIMIZATION-FIND-BELOW-WITNESS-REBOUND
title: "Spec 72 carries a found witness to a larger bound (§2.4) and an absence to a smaller one (§2.9), but no law carries a found witness down: a client that found n below a large bound cannot conclude that the search below a smaller bound still above n finds n without re-deriving soundness, leastness and the least-hit law. Rule from a checked D0 at zero trust that find_below p bound = Some n and n < other give find_below p other = Some n, and give a seed whose refused twin drops the order premise"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Optimization follows Symbolic algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). §2.4 moves a witness up and §2.9 moves an absence down; no law moves a witness down. Steward-filed per COORDINATION section 2."
---

# A found witness is the result at any bound above it

## Objective

`Algorithm.Optimization.BoundedSearch` exports a public checked law. For
every `p`, `bound`, `other` and `n`, if `find_below p bound` is
`Some n` and `n < other`, then `find_below p other` is `Some n`. It
holds at zero trust with only those two premises, and spec 72 states it
by its public type.

## Settled inputs (main `3ac4e7e75`; anchors re-checked at release)

- **The parts exist.** `find_below_sound` (`BoundedSearch.ken.md:46`)
  gives `p n = True` from a `Some n` result, `find_below_least` (`:57`)
  refutes every `m < n`, and `find_below_least_hit` (`:84`) concludes
  `Some n` below any bound above a least hit. Whether the closing term
  needs anything beyond these three is an AC-0 call.
- **The neighbours.** `find_below_stable` (`:92`) needs
  `bound ≤ larger` and moves a witness up; `find_below_none_shrink`
  (`:132`) moves `None` down. Neither moves `Some` down, and §2.9
  (spec 72 `:1062`) says it is not an upward law. The new law needs no
  order between `bound` and `other`; whether that generality stands, or
  the law takes the narrower `other ≤ bound` form beside §2.9, is an
  AC-0 call.
- **The premise form exists.** §2.6 states bound order as
  `Equal Bool (lt_nat n bound) True`; the new law uses the same form.
- **Spec and tests.**
  - §2.9 ends spec 72's §2 (`:1062`; §3 starts at `:1092`) and sets
    the module at `find_below` plus ten public laws; the new section is
    §2.10.
  - The seed goes in `conformance/stdlib/optimization/`, beside
    `seed-bounded-search-none-shrink.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_optimization_bounded_search_none_shrink.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72 §2.10, the catalog law, a seed, the package test rows and the
status lines. No §1 to §4 operation or law type moves, and there is no
kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the closing term, and whether it adds a helper or an import;
  - every consumer root of the touched exports, swept across
    `catalog/`, `conformance/`, `crates/`, `spec/` and `library/`,
    including the public law count and every count-bearing sentence.
- **AC-1.** §2.10 states the law by its public type. CV and the
  Architect review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `p`, `bound`, `other` and `n` under the
    two premises. AC-0 shows whether `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the order premise. With §2.4's `above_two`, the search below
    `ten` gives `Some three`, but the search below `three` gives `None`,
    so carrying the witness to `three` is false. Closed controls show
    the searches below `three`, `four` and `ten`.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond the observed result and the order premise.
- The proof needs a new public export outside BoundedSearch.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §4 operation or law type.

Checks: 4 fired. I read `find_below_sound`, `find_below_least`,
`find_below_least_hit`, `find_below_stable` and `find_below_none_shrink`
and §2.9's text on `3ac4e7e75`. 3 fired. I listed BoundedSearch's
exports and spec 72 §2's sections and found no downward witness law.
8 fired. The twin keeps the same observed witness and drops only the
order premise, and the search below `three` returns `None`, so it
separates the law from one without that premise.
