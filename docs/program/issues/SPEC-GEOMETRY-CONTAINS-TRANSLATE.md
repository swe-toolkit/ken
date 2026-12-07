---
id: SPEC-GEOMETRY-CONTAINS-TRANSLATE
title: "Spec 67 makes box area (§31) and Manhattan distance (§26) invariant under a shared translation, but not box membership: a client that shifts a box and a point by the same offsets cannot conclude contains is unchanged. Rule from a checked D0 at zero trust that contains of the translated box and point equals contains of the originals, with a seed whose refused twin translates only the point"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-05: the L3b catalog lane (Ergo ring: Optimization, Geometry, Linear algebra), rotating; operator 2026-09-13: every catalog package fully proved. Follows SPEC-OPTIMIZATION-GREATEST-K-PREFIX. Steward-filed per COORDINATION section 2."
---

# Translating a box and a point together keeps membership

## Objective

`Algorithm.Geometry.NatBox` exports a public checked law that, for all
natural `lx ly hx hy px py dx dy`, `contains` of the box with corners
`(lx+dx, ly+dy)`, `(hx+dx, hy+dy)` at the point `(px+dx, py+dy)` equals
`contains` of the untranslated box at `(px, py)`, at zero trust, and spec
67 states it as §32 by its public type.

## Settled inputs (main `20695985e`)

- **The model laws.** §31 `translate for area` (spec 67 `:2234`,
  `NatBox.ken.md:2684`) and §26 Manhattan translation: explicit
  coordinates, no premise, attached proof form.
- **The target.** `contains` (`NatBox.ken.md:82`) compares the point's
  coordinates with both corners by `leq_nat`. Nat Order has
  add-monotonicity lemmas near `Order.ken.md:973`; whether a public
  cancellation (`leq_nat (add a d) (add b d)` equals `leq_nat a b`)
  exists or needs a private helper is an AC-0 call.
- **Tests and seeds.** The pattern is
  `crates/ken-elaborator/tests/cat_geometry_box_area_translate.rs` and
  its seed under `conformance/stdlib/geometry/`.
- **The catalog child goes to the Ergo ring** (L3b).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §32, the catalog law, a seed, the package test rows and §31's
count sentence (fifty public checked laws). No §1-§31 operation or law
type moves; no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the name and form, binder order, placement after
  `translate for area`, the closing term, any helper, and every consumer
  root of the touched counts across `catalog/`, `conformance/`,
  `crates/`, `spec/` and `library/`.
- **AC-1.** §32 states the law by its public type; CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted row is open in all eight naturals. Closed
  control: box `(0,0)-(1,1)`, point `(1,1)`, offsets `(1,1)`: both sides
  `True`. The refused twin, on a fresh accepted prefix, translates only
  the point: `(2,2)` in `(0,0)-(1,1)` is `False`, the original `True`.

## Stop conditions

- The law needs a premise (it must hold for inverted boxes too).
- Closing it needs a new public Data lemma or a change to a §1-§31 type.
