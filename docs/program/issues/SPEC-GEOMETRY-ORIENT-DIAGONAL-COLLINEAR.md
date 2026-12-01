---
id: SPEC-GEOMETRY-ORIENT-DIAGONAL-COLLINEAR
title: "Spec 67 proves that three points sharing an x or a y coordinate have turn Eq (§19), but says nothing about three points on the main diagonal, which are collinear too: a client with points of the form (t, t) must unfold the cross sums itself. Rule from a checked D0 at zero trust that three diagonal points have turn Eq, and state it with a seed that separates it from a claim about points near the diagonal"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Geometry follows Optimization in the L3 layer rotation (docs/program/06-catalog-campaign.md). The shared-axis laws (SPEC-GEOMETRY-ORIENT-AXIS-COLLINEAR) are the matching collinearity cases. Steward-filed per COORDINATION section 2."
---

# Three diagonal points are collinear

## Objective

`Algorithm.Geometry.NatOrientation` exports a public checked law. For
every `xa`, `xb` and `xc : Nat`, it states

`Equal OrdResult (orient (MkPoint xa xa) (MkPoint xb xb) (MkPoint xc xc))
Eq`.

It holds at zero trust, and spec 67 states it by its public type.

## Settled inputs (main `478e560b5`; anchors re-checked at release)

- **The operation.** `orient` (`NatOrientation.ken.md:46`) compares two
  cross sums; `orient_cross` (`:60`) states them by `Refl`. With each
  point's coordinates equal, both sums become
  `add (add (mul xa xb) (mul xb xc)) (mul xc xa)`.
- **The closing part exists.** The shared-axis proofs close with
  `(proof self_eq for compare)` (`:380`, `:449`), so the expected route is
  `orient_cross` followed by `self_eq`. AC-0 rules it.
- **No such law exists.** NatOrientation's nine public laws are
  `orient_cross`, `orient_swap`, `orient_rotation`,
  `orient_repeated_point`, `orient_shared_x`, `orient_shared_y`,
  `orient_translate`, `orient_scale` and `orient_reflect_diagonal`.
  None has diagonal points.
- **Spec and tests.**
  - Spec 67 ends at §26 (`67-geometry.md:1958`, file end `:2007`), so
    the new section is §27.
  - The seed goes in `conformance/stdlib/geometry/`, beside
    `seed-orient-axis-collinear.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_geometry_nat_orientation.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §27, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §26 operation or law type moves,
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
- **AC-1.** §27 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `xa`, `xb` and `xc`. AC-0 shows that
    `Refl` refuses it and that its closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    moves one point off the diagonal. At `(0, 0)`, `(1, 1)` and `(1, 0)`,
    the cross sums are 0 and 1 and the turn is `Lt`, so the claim of `Eq`
    must refuse. Closed controls show `Eq` for `(0, 0)`, `(1, 1)`,
    `(2, 2)`, and the `Lt` turn of the twin's points.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside NatOrientation.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §26 operation or law type.

Checks: 4 fired. I read `orient`, `orient_cross` and the shared-axis
`self_eq` closings on `478e560b5`; with equal coordinates the two cross
sums are the same term. 3 fired. I listed NatOrientation's nine public
laws and found none on diagonal points. 8 fired. The off-diagonal twin
turns `Lt`, so it separates the law from a claim that any three points
near the diagonal are collinear.
