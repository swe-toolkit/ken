---
id: SPEC-NUMERICAL-INTERVAL-HULL-WIDTH-OVERLAP
title: "Spec 68 bounds interval width under inclusion, addition, multiplication and splitting, but no law bounds the width of a hull. When two intervals share a member, the hull is no wider than the sum of their widths; when they are disjoint, the gap makes it wider. Rule from a checked D0 at zero trust a premise-bearing law that bounds the hull's width by the sum of the widths given a shared member, with a seed whose refused twin drops the shared member"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Numerical follows Graphs in the L3 layer rotation (docs/program/06-catalog-campaign.md). Spec 68 has no width law for hull or intersection. Steward-filed per COORDINATION section 2."
---

# A hull of overlapping intervals is no wider than both together

## Objective

`Algorithm.Numeric.RationalInterval` exports a public checked law. For
every `i`, `j : Interval` and `x : Rational`, if `x` is a member of both
`i` and `j`, then

`IsTrue (rational_leq (interval_width (interval_hull i j))
(rational_add (interval_width i) (interval_width j)))`.

It holds at zero trust, and spec 68 states it by its public type.

## Settled inputs (main `6674ea6de`; anchors re-checked at release)

- **The parts are public.**
  - `interval_hull` is
    `MkInterval (rational_min a c) (rational_max b d)`
    (`RationalInterval.ken.md:829`).
  - `interval_width` is `rational_sub hi lo`, a subtraction that truncates
    at zero (`:690`; spec 68 §15).
  - Membership is `interval_contains` (`:667`), and
    `interval_hull_contains_left`/`_right` (`:697`, `:723`) are the
    membership laws for the hull.
- **No hull or intersection width law exists.** The width laws are
  `interval_width_point`, `_add`, `_add_point`, `_mul`, `_mul_point`,
  `_bounds_sub`, `_zero_equiv`, `_inverted`, `_inside` and
  `interval_split_width`.
- **The arithmetic is thin.** `Data/Numeric/Rational.ken.md` exports four
  public theorems; `rational_sub_mono` (`:679`) is the only one about
  subtraction. The other existing width laws close with
  RationalInterval-local reasoning. Whether this law can too, and so which
  helpers stay private, is the AC-0 call.
- **Spec and tests.**
  - Spec 68 ends at §28 (`68-numerical.md:2279`, file end `:2329`), so
    the new section is §29. §28 sets the roster at nine public functions
    and sixty-eight public theorems (`:2327`).
  - The seed goes in `conformance/stdlib/numerical/`, beside
    `seed-interval-width-mul.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_numeric_interval_width_mul.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 68 §29, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §28 operation or law type moves,
and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order, premise form and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    public law count and every count-bearing sentence.
- **AC-1.** §29 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `i`, `j` and `x`. AC-0 shows whether
    `Refl` or a bare `Proved` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the bound for disjoint intervals with no shared member, for
    example `[0, 1]` and `[2, 3]`, whose hull has width three against a sum
    of two. Closed controls show that pair's hull width and width sum, and
    an overlapping pair such as `[0, 2]` and `[1, 3]` within its bound.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, or a kernel or surface change.
- The proof needs a new public export outside RationalInterval.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §28 operation or law type.

Checks: 4 fired. I read `interval_hull`, `interval_width`,
`interval_contains`, the two hull-membership laws and Rational's public
theorems on `6674ea6de`. The law's type uses only public names. 3 fired. I
listed RationalInterval's public exports and spec 68's sections; no width
law mentions hull or intersection. 8 fired. The twin keeps the same form
and drops the shared member; disjoint `[0, 1]` and `[2, 3]` give `3 ≤ 2`,
which is false, so the premise is load-bearing.
