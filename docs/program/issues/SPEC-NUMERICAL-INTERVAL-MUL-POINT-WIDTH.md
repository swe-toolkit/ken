---
id: SPEC-NUMERICAL-INTERVAL-MUL-POINT-WIDTH
title: "Spec 68 §26 proves that adding a point keeps an interval's width with no endpoint-order premise, but the matching law for scaling is missing: §17's interval_width_mul needs both operands ordered and states a two-term sum, so a client that scales an enclosure by a known factor must re-derive its width. Rule from a checked D0 at zero trust that the width of i times the point t is t times the width of i, for every interval, and give a seed whose refused twin claims the same for adding the point"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Numerical follows Graphs in the L3 layer rotation (docs/program/06-catalog-campaign.md). §26 gave the additive point-width law; this is its multiplicative counterpart. Steward-filed per COORDINATION section 2."
---

# Multiplying by a point scales an interval's width

## Objective

`Algorithm.Numeric.RationalInterval` exports a public checked law. For
every `i : Interval` and `t : Rational`, it states

`rational_equiv (interval_width (interval_mul i (interval_point t)))
(rational_mul (interval_width i) t)`.

It holds at zero trust with no endpoint-order premise, and spec 68
states it by its public type.

## Settled inputs (main `386ea80f7`; anchors re-checked at release)

- **The additive twin exists.** `interval_width_add_point`
  (`RationalInterval.ken.md:358`, spec 68 §26 `:2167`) has no order
  premise: inverted intervals truncate to zero on both sides.
- **Why no premise is needed.** `interval_mul` is endpoint-wise
  (`:665`), so `interval_mul (MkInterval lo hi) (interval_point t)` is
  `MkInterval (lo·t) (hi·t)`, and `interval_width` is truncated
  `rational_sub hi lo` (`:675`). Rationals here are non-negative (§1
  `:91`), so scaling preserves order: an inverted interval stays
  inverted and both sides are zero, and `t = 0` gives zero on both
  sides.
- **Parts exist.** `rational_mul_leq_scale` (`:2117`),
  `rational_sub_zero_leq` (`:1943`) and `rational_leq_sub_zero`
  (`:1958`) are private helpers. Nat has `mul_sub_distrib_l` and
  `mul_sub_distrib_r` (`Data/Numeric/Nat/Order.ken.md:455`, `:479`);
  `Rational.ken.md:46` imports `mul_sub_distrib_l`. No law distributes
  Rational truncated subtraction over multiplication. AC-0 rules the
  route.
- **Spec and tests.**
  - Spec 68 ends at §26 (`68-numerical.md:2208`); its last paragraph
    gives sixty-six public theorems and nine public functions, so the
    new section is §27.
  - The seed goes in `conformance/stdlib/numerical/`, beside
    `seed-interval-add-point-width.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_numeric_interval_add_point_width.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 68 §27, the catalog law with any private helper, a seed, the
package test rows and the status lines. No §1 to §26 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the name, the binder order and the placement in the §2 fence;
  - the closing terms, including how truncated subtraction distributes
    over a non-negative factor, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any
    exact export roster and count-bearing sentence.
- **AC-1.** §27 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation
  alone.
  - Its accepted row is open in both endpoints and the factor. AC-0
    shows that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the same for `interval_add` with the point. On `[1, 3]` and
    the point `2`, adding keeps width `2` while the claim gives `4`, so
    it must refuse. Closed controls show both widths and an inverted
    interval's zero width under scaling.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside RationalInterval; report
  it rather than widening Rational or Nat.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §26 operation or law type.

Checks: 4 fired. I read `interval_mul`, `interval_width`,
`interval_width_add_point` and the scale helpers on `386ea80f7`; the
multiplication is endpoint-wise and the width truncated. 3 fired. I
listed RationalInterval's public width laws and found none for a point
factor without an order premise. 8 fired. Adding a point leaves the width
unchanged while scaling multiplies it, so the twin's closed row
separates the two at `[1, 3]` and `2`.
