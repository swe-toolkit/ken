---
id: SPEC-GEOMETRY-MANHATTAN-BETWEEN-ADDITIVE
title: "Spec 67 bounds Manhattan distance by the triangle inequality and by a box's diameter, but no law says when the triangle inequality is tight: a client routing through a waypoint inside the bounding box of its endpoints has no exact-length law. Rule from a checked D0 at zero trust that a point in the bounding box of a and c splits manhattan a c exactly, with a seed whose refused twin drops the containment premise"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Geometry follows Optimization in the L3 layer rotation (docs/program/06-catalog-campaign.md). NatBox's metric laws are bounds; none states equality in the triangle inequality. Steward-filed per COORDINATION section 2."
---

# A point between two corners splits their Manhattan distance

## Objective

`Algorithm.Geometry.NatBox` exports a public checked law. For every
`a`, `b`, `c : Point`,

`IsTrue (contains (hull (MkBox a a) (MkBox c c)) b) → Equal Nat
(manhattan a c) (add (manhattan a b) (manhattan b c))`.

It holds at zero trust with no other premise, and spec 67 states it by
its public type.

## Settled inputs (main `69bef7be0`; anchors re-checked at release)

- **The distance.** `manhattan` (`NatBox.ken.md:141`) is
  `add (axis_distance px qx) (axis_distance py qy)`, with private
  `axis_distance a b = add (sub a b) (sub b a)` (`:854`).
- **The bounding box.** `hull` (`:118`) takes coordinate-wise `min` of
  the low corners and `max` of the high corners, so
  `hull (MkBox a a) (MkBox c c)` is the box spanned by `a` and `c` in
  every orientation. `MkBox a c` alone is inverted when `a` exceeds `c`
  on an axis, and its `contains` is then false.
- **The bounds exist.** `manhattan_triangle` (`:997`) and
  `manhattan_box_diameter` (`:1059`) are inequalities. No export states
  an equality for `manhattan` beyond `manhattan_symm` (`:817`),
  `manhattan_self` (`:844`) and `manhattan_zero_equal` (`:1037`).
- **Spec and tests.**
  - Spec 67 ends at §29 (`67-geometry.md:2120`, file end `:2165`), so
    the new section is §30.
  - NatBox's header counts "five metric laws".
  - The seed goes in `conformance/stdlib/geometry/`. The test pattern is
    `crates/ken-elaborator/tests/cat_geometry_manhattan_metric.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §30, the catalog law with any private helpers, a seed, the
package test rows and the status and count lines. No §1 to §29 operation
or law type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order, premise form and placement. The
    bounding-box premise above is the default. Narrowing it to
    `contains (MkBox a c) b` needs a reason, because that form is vacuous
    whenever `a` and `c` are not ordered on both axes;
  - the proof route (per-axis `axis_distance` additivity for a coordinate
    between two others, in either order) and where each helper lives;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law counts and every count-bearing sentence.
- **AC-1.** §30 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `a`, `b` and `c`. AC-0 shows whether
    `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the containment premise.
  - Closed controls, with `a = (0, 3)` and `c = (2, 0)`:
    - `b = (1, 1)` lies in the bounding box: `manhattan a c` is 5 and
      the split is 3 + 2. Here `contains (MkBox a c) b` is false and the
      bounding-box `contains` is true, which separates the two premise
      forms.
    - `b = (3, 1)` lies outside: the split is 5 + 2 = 7, not 5.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Catalog tests suffice for a catalog-only candidate
  (operator ruling).

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond the containment.
- A public export is needed outside NatBox and Nat Order.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §29 operation or law type.

Checks: 4 fired. I read `manhattan`, `axis_distance`, `hull`,
`manhattan_triangle`, `manhattan_box_diameter` and `manhattan_zero_equal`
on `69bef7be0`, and computed `hull (MkBox a a) (MkBox c c)` from the
`hull` body. 3 fired. I listed NatBox's exports and spec 67's sections
and found no equality case of the triangle inequality. 8 fired. The
mixed-orientation control makes the narrower `MkBox a c` premise false
where the law holds, so a vacuous implementation is caught. The outside
control makes the twin false.
