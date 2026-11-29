---
id: SPEC-GEOMETRY-AREA-SPLIT-Y-SUM
title: "Spec 67 §24 divides a box's area between two columns (area_split_x), but no law divides it between two rows: a client tiling a box into horizontal strips cannot sum their areas without unfolding the private axis span, and §24 left the horizontal twin out unless it followed without a second export, which it does not. Rule from a checked D0 at zero trust that, when ly <= Suc m and m <= hy, the areas of the boxes [ly, m] and [Suc m, hy] on the same x range add to the area of [ly, hy], and state it with a seed whose accepted row is open"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Geometry follows Optimization in the L3 layer rotation (docs/program/06-catalog-campaign.md). SPEC-GEOMETRY-AREA-SPLIT-X-SUM scoped the horizontal cut out. Steward-filed per COORDINATION section 2."
---

# Cutting a box into two rows divides its area

## Objective

`Algorithm.Geometry.NatBox` exports a public checked law. For every `lx`,
`ly`, `m`, `hx` and `hy`, from `IsTrue (leq_nat ly (Suc m))` and `IsTrue
(leq_nat m hy)`, it states

`Equal Nat (add (area (MkBox (MkPoint lx ly) (MkPoint hx m))) (area (MkBox
(MkPoint lx (Suc m)) (MkPoint hx hy)))) (area (MkBox (MkPoint lx ly)
(MkPoint hx hy)))`.

It holds at zero trust, and spec 67 states it by its public type.

## Settled inputs (main `f15b2cb41`; anchors re-checked at release)

- **The operation.** `area` (`NatBox.ken.md:2150`) is `mul (axis_span lx
  hx) (axis_span ly hy)`, with the x span on the left.
- **The argument, for AC-0 to check.**
  - `area_split_x` (`:2279`) closes the column case with the private
    `sub_chain_add` (`:2542`) and `mul_add_distrib_l`, which distributes
    a shared right factor.
  - The row case shares the left factor, so it needs `mul_add_distrib_r`
    (`Arithmetic.ken.md:165`, public), which NatBox does not import
    (`:56` imports `add`, `mul` and `mul_add_distrib_l`). The import is
    inside the package's own header, not a new export.
  - `sub_chain_add ly (Suc m) (Suc hy)` gives the span split under the two
    premises.
- **No such law exists.** NatBox has 44 public checked theorems, and
  `area_split_x` is its only area-splitting law.
- **Spec and tests.**
  - Spec 67's last section is §24 (`67-geometry.md:1864`), so the new
    section is §25.
  - The seed directory is `conformance/stdlib/geometry/`, beside
    `seed-area-split-x.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_geometry_box_area_split_x.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §25, the catalog law and its import, a seed, the package test rows
and the status lines. No §1 to §24 operation or law type moves, and there
is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-GEOMETRY-AREA-SPLIT-X-SUM.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order, the premises and the placement;
  - the closing terms, including whether `area_split_x` composed with a
    product commutation closes it without the new import;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §25 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `hy`, with both premises as hypotheses.
    AC-0 shows that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the premise `leq_nat ly (Suc m)` and claims the same sum. That
    claim must refuse.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise beyond
  the two stated.
- The proof needs a new public export outside NatBox.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §24 operation or law type.

Checks: 4 fired. I read `area`, `area_split_x`, `sub_chain_add`, NatBox's
imports and `mul_add_distrib_r` on `f15b2cb41`; the row case shares the
left factor, which the imported distribution law does not cover. 3 fired.
I listed NatBox's 44 public theorems and found one splitting law, for
columns. 8 fired. The refused twin drops the premise that makes the lower
row well formed, as §24's did for the left column.
