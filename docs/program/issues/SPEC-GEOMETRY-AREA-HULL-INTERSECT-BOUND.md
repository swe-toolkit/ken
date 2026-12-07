---
id: SPEC-GEOMETRY-AREA-HULL-INTERSECT-BOUND
title: "Spec 67 bounds a box's area by any box that contains it and splits a box's area along an axis, but no law relates the areas of two boxes to the areas of their hull and intersection. Rule from a checked D0 at zero trust that, for any boxes b and c, area b + area c is at most area (hull b c) + area (intersect b c), with a seed whose refused twin drops the intersection term"
status: merged
owner: spec
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Geometry follows Optimization in the L3 layer rotation (docs/program/06-catalog-campaign.md). NatBox has hull and intersect but no area law joining them. Steward-filed per COORDINATION section 2."
---

# Two boxes' areas are bounded by their hull and intersection

## Objective

`Algorithm.Geometry.NatBox` exports a public checked law. For every
`b`, `c : Box`:

`IsTrue (leq_nat (add (area b) (area c))
(add (area (hull b c)) (area (intersect b c))))`

It has no premise: inverted and disjoint boxes are included. It holds at
zero trust, and spec 67 states it by its public type.

## Settled inputs (main `de82614f5`; anchors re-checked at release)

- **The parts are public.**
  - `intersect` (`NatBox.ken.md:93`) takes the larger low corner and the
    smaller high corner on each axis. `hull` (`:116`) takes the smaller
    low corner and the larger high corner.
  - `area` (`:2257`) is the product of the two axis spans, and the private
    `axis_span lo hi` (`:2764`) is `sub (Suc hi) lo`. A span counts cells
    inclusively and truncates at zero, so a disjoint intersection has
    area zero.
- **The nearest laws.** `area_inside` (`:2268`) bounds area under `inside`.
  `area_split_x` and `area_split_y` (`:2386`, `:2419`) add the areas of a
  split. The private helpers `area_intersect_left` (`:2606`),
  `axis_span_within` (`:2616`) and `mul_both_mono` (`:2629`) show the local
  arithmetic. No public law mentions both `hull` and `intersect` with
  `area`.
- **Why it holds.** On each axis, the two spans add to at most the hull
  span plus the intersection span, and the intersection span is at most
  either span. The product bound follows. Writing each span as the
  intersection span plus an excess, the gap is the sum of the two
  cross-products of the excesses. Whether the proof follows that route
  with NatBox-local helpers is the AC-0 call.
- **Spec and tests.**
  - Spec 67 ends at §28 (`67-geometry.md:2045`), so the new section is
    §29. §28 says NatBox's public checked-law count is forty-seven.
  - The seed goes in `conformance/stdlib/geometry/`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_geometry_box_area_split_x.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §29, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §28 operation or law type moves,
and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    public law count and every count-bearing sentence.
- **AC-1.** §29 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `b` and `c`. AC-0 shows whether `Refl` or
    a bare `Proved` refuses it.
  - Closed controls show the law holding with slack for disjoint unit
    cells at `(0, 0)` and `(2, 2)` (2 against 9), and for the overlapping
    two-by-two boxes from `(0, 0)` and `(1, 1)` (8 against 10).
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the intersection term and claims `area b + area c ≤ area (hull
    b c)` with `b = c` the two-by-two box from `(0, 0)`: 8 against 4.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a premise, or a kernel or surface change.
- The proof needs a new public export outside NatBox.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §28 operation or law type.

Checks: 4 fired. I read `intersect`, `hull`, `area`, `axis_span`,
`area_inside` and the split laws on `de82614f5`; the law's type uses only
public names, and the span is inclusive, so a disjoint intersection
counts zero. 3 fired. I listed NatBox's public declarations; none joins
`hull`, `intersect` and `area`. 8 fired. I computed each seed row with the
inclusive span. The twin keeps the form and fails only by dropping the
intersection term (8 against 4); the overlapping control (8 against 9
without that term) shows a weaker twin would not refuse.
