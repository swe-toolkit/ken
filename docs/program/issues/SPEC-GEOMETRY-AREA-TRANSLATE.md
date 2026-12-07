---
id: SPEC-GEOMETRY-AREA-TRANSLATE
title: "Spec 67 proves that a shared translation preserves orientation (§21) and Manhattan distance (§26), but no law says it preserves box area: a client that moves both corners of a box by the same offset must re-derive that each inclusive axis span is unchanged. Rule from a checked D0 at zero trust that translating both corners of a box by (dx, dy) leaves its area unchanged, and give a seed whose refused twin moves only one corner"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-05: \"Once the CI changes have landed, let's open a second lane for catalog work\" (L3b takes Optimization, Geometry and Linear algebra). Operator 2026-09-13: every catalog package fully proved. §21 and §26 give translation invariance for orientation and distance; area has none. Steward-filed per COORDINATION section 2."
---

# A shared translation preserves box area

## Objective

`Algorithm.Geometry.NatBox` exports a public checked law. For every `lx`,
`ly`, `hx`, `hy`, `dx` and `dy : Nat`, translating both corners of a box
by the same offset leaves its area unchanged:

`Equal Nat (area (MkBox (MkPoint (add lx dx) (add ly dy)) (MkPoint (add
hx dx) (add hy dy)))) (area (MkBox (MkPoint lx ly) (MkPoint hx hy)))`.

It holds at zero trust with no premise, inverted boxes included, and spec
67 states it by its public type.

## Settled inputs (main `e5e04ed0f`; anchors re-checked at release)

- **The area.** `area` (`NatBox.ken.md:2451`) multiplies two private
  `axis_span` values. `axis_span lo hi` is `sub (Suc hi) lo` (`:3501`):
  an inclusive grid count, which is zero for an inverted axis.
- **Why scaling is not in scope.** The inclusive span does not scale:
  doubling a unit box `(0,0)-(1,1)` gives spans 3, not 4. Only the
  translation law is framed here.
- **The neighbours.** `manhattan::translate` (`:1110`, §26) closes
  through the private `axis_distance_translate` (`:1636`, recursion on
  the offset). Whether the new law is `area::translate`, beside it, and
  whether a private `axis_span_translate` carries the per-axis step, are
  AC-0 calls. The `Suc` sits outside `add hi d`, so the per-axis step is
  not syntactic.
- **Spec and tests.**
  - Spec 67 ends at §30 (`67-geometry.md:2172`, file end `:2232`), so
    the new section is §31. §30 sets NatBox's public checked-law count
    at forty-nine.
  - The seed goes in `conformance/stdlib/geometry/`, beside
    `seed-manhattan-translate.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_geometry_manhattan_translate.rs`.
- **The catalog child goes to the Ergo ring** (L3b), not Foundation.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 67 §31, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §30 operation or law type moves,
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
- **AC-1.** §31 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in the six coordinates. AC-0 shows whether
    `Refl` refuses it; if the row computes on this base, AC-0 rules the
    row set.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    translates only the high corner. On `(0,0)-(1,1)` moved by `(1,1)`
    at the high corner only, the area moves from four to nine. Closed
    controls show both areas.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.

## Stop conditions

- The law needs a premise.
- It needs a public Nat lemma outside NatBox, or a §1 to §30 type moves.
