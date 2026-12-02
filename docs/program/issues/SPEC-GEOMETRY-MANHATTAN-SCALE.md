---
id: SPEC-GEOMETRY-MANHATTAN-SCALE
title: "Spec 67 proves that a shared translation leaves Manhattan distance unchanged (§26) and notes that a shared scaling does not, but no law says what scaling does: a client that multiplies both points by the same factor must re-derive that each saturated axis difference and their sum scale by that factor. Rule from a checked D0 at zero trust that scaling both points by k scales their Manhattan distance by k, and give a seed whose refused twin claims invariance under scaling"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Geometry follows Optimization in the L3 layer rotation (docs/program/06-catalog-campaign.md). §26 gives translation invariance and records that scaling changes the distance; no law states how. Steward-filed per COORDINATION section 2."
---

# Manhattan distance scales with a shared factor

## Objective

`Algorithm.Geometry.NatBox` exports a public checked law. For every `px`,
`py`, `qx`, `qy` and `k : Nat`, scaling every coordinate of both points
by `k` scales their Manhattan distance by `k`:

`Equal Nat (manhattan (MkPoint (mul px k) (mul py k)) (MkPoint (mul qx k)
(mul qy k))) (mul (manhattan (MkPoint px py) (MkPoint qx qy)) k)`.

It holds at zero trust with no premise, and spec 67 states it by its
public type.

## Settled inputs (main `0b4c434d7`; anchors re-checked at release)

- **The distance.** `manhattan` (`NatBox.ken.md:133`) adds two private
  `axis_distance` values, and `axis_distance a b` is
  `add (sub a b) (sub b a)` (`:846`).
- **The Nat parts are public.** `mul_sub_distrib_l`
  (`Nat/Order.ken.md:479`) gives `mul (sub a b) c = sub (mul a c)
  (mul b c)`, and `mul_add_distrib_l` (`Nat/Arithmetic.ken.md:190`)
  gives `mul (add a b) c = add (mul a c) (mul b c)`. NatBox already
  imports `mul_add_distrib_l` (`:55`) but not `mul_sub_distrib_l`
  (`:57-58`). Whether the law adds that import and a private
  `axis_distance_scale`, and whether the factor sits on the right as
  above or on the left, are AC-0 calls.
- **The neighbour.** `manhattan::translate` (`:1102`, spec 67 §26) is the
  fourth metric law and sits before `contains_lo_corner` (`:1127`). §26
  and the design note (`:2779`) record that doubling `(0, 0)` and
  `(1, 0)` changes the distance from one to two. Whether the new law is
  attached as `manhattan::scale` beside `translate` is an AC-0 call.
- **Spec and tests.**
  - Spec 67 ends at §27 (`67-geometry.md:2009`, file end `:2043`), so
    the new section is §28. §26 sets NatBox's public checked-law count
    at forty-six (`:2006`).
  - The seed goes in `conformance/stdlib/geometry/`, beside
    `seed-manhattan-translate.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_geometry_manhattan_translate.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §28, the catalog law with any private helper and import, a seed,
the package test rows and the status lines. No §1 to §27 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order, factor side and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    public law count and every count-bearing sentence.
- **AC-1.** §28 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in the four coordinates and `k`. AC-0 shows
    whether `Refl` refuses it; if the row computes on this base, AC-0
    rules the row set.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims invariance: the scaled distance equals the original. On
    `(0, 0)` and `(1, 0)` scaled by two, the distance moves from one to
    two. Closed controls show both distances.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- The proof needs a new public export outside NatBox.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §27 operation or law type.

Checks: 4 fired. I read `manhattan`, `axis_distance`,
`manhattan::translate`, `mul_sub_distrib_l`, `mul_add_distrib_l` and
NatBox's imports on `0b4c434d7`. 3 fired. I listed NatBox's exports and
spec 67's sections and found no scaling law for Manhattan distance;
`orient_scale` is about orientation, not distance. 8 fired. The twin
keeps the same scaled points and replaces the factor on the right with
the unscaled distance, and the closed pair separates the two.
