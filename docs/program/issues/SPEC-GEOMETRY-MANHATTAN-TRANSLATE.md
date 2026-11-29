---
id: SPEC-GEOMETRY-MANHATTAN-TRANSLATE
title: "Spec 67 proves that orientation is unchanged by a shared translation (§21), but no law says Manhattan distance is: a client that shifts two points by the same vector must re-derive that each axis distance cancels the offset. Rule from a checked D0 at zero trust that manhattan of two points moved by (dx, dy) equals manhattan of the originals, and give a seed whose refused twin claims the same for a shared scaling"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Geometry follows Optimization in the L3 layer rotation (docs/program/06-catalog-campaign.md). Orientation has a translation law and Manhattan distance does not. Steward-filed per COORDINATION section 2."
---

# Manhattan distance is unchanged by a shared translation

## Objective

`Algorithm.Geometry.NatBox` exports a public checked law. For every `px`,
`py`, `qx`, `qy`, `dx` and `dy : Nat`, it states

`Equal Nat (manhattan (MkPoint (add px dx) (add py dy)) (MkPoint (add qx dx)
(add qy dy))) (manhattan (MkPoint px py) (MkPoint qx qy))`.

It holds at zero trust, and spec 67 states it by its public type.

## Settled inputs (main `292cba839`; anchors re-checked at release)

- **The metric exists.** `manhattan` (`NatBox.ken.md:134`) is the sum of
  two private `axis_distance` terms (`:847`), each `add (sub a b) (sub b
  a)`. Its laws are symmetry, self, triangle, zero-equal and the box
  diameter (`:810` to `:1051`). None mentions a shifted point.
- **The step is subtraction cancelling a shared offset.**
  `Data.Numeric.Nat.Order` has a private `sub_add_same` (`Order.ken.md:502`)
  giving `sub (add x z) (add y z) = sub x y`. AC-0 rules the route: a
  private NatBox copy, or making Order's lemma public. Promotion is in
  scope, because Order sits below Geometry, and it brings Order's export
  roster and count into the consumer sweep.
- **The sibling exists.** `orient_translate` (`NatOrientation.ken.md:451`,
  spec 67 §21) states the same shift for orientation in endpoint form, which
  is the binder style to follow.
- **Spec and tests.**
  - Spec 67 ends at §25 (`67-geometry.md:1910`), and its count sentence is
    the file's last paragraph ("forty-four to forty-five"), so the new
    section is §26.
  - The seed directory is `conformance/stdlib/geometry/`, beside
    `seed-manhattan-metric.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_geometry_manhattan_metric.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §26, the catalog law with any private helper (or Order's promoted
lemma), a seed, the package test rows and the status lines. No §1 to §25
operation or law type moves, and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-GEOMETRY-ORIENT-TRANSLATE.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms, and whether `sub_add_same` is copied or promoted;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §26 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in the coordinates and the offset. AC-0 shows
    that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the same for a shared scaling: multiplying every coordinate by
    `Suc k` leaves the distance unchanged. At `p = (0,0)`, `q = (1,0)` and
    `k = 1`, the scaled distance is 2 while the original is 1, so the claim
    must refuse. A closed control shows both distances.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside NatBox and
  `Data.Numeric.Nat.Order`; report it rather than widening Core.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §25 operation or law type.

Checks: 4 fired. I read `manhattan`, `axis_distance`, the five Manhattan
laws and `orient_translate` on `292cba839`; the translation family stops
at orientation. 3 fired. I listed NatBox's 45 public theorems and found no
law relating `manhattan` to a shifted point. 8 fired. Orientation is
invariant under both translation and positive scaling (§§21 and 22), and
distance is not invariant under scaling, so the twin separates a
translation law from a claim that distance shares orientation's
invariances.
