---
id: SPEC-LINEAR-ALGEBRA-SCALE-ZERO-MATRIX
title: "Spec 65 proves that scaling the zero vector by any factor gives the zero vector (§11, vector_scale_zero_vector) and that scaling any matrix by zero gives the zero matrix (§16, matrix_scale_zero), but no law says that scaling the zero matrix by any factor gives the zero matrix: a client simplifying matrix_scale over an open-dimension zero matrix must induct on the rows itself. Rule from a checked D0 at zero trust that matrix_scale m n factor (matrix_zero m n) is matrix_zero m n, and state it with a seed whose accepted row is open"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Linear algebra follows Geometry in the L3 layer rotation (docs/program/06-catalog-campaign.md). The matrix twin of §11's vector_scale_zero_vector is absent. Steward-filed per COORDINATION section 2."
---

# Scaling the zero matrix leaves it zero

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports a public checked law. For every
`m`, `n` and `factor`, it states

`Equal (Vec (Vec Nat n) m) (matrix_scale m n factor (matrix_zero m n))
(matrix_zero m n)`.

It holds at zero trust, and spec 65 states it by its public type.

## Settled inputs (main `4272f3627`; anchors re-checked at release)

- **The operations.** `matrix_scale` (`NatMatrix.ken.md:536`) maps
  `vector_scale n factor` over the rows; `matrix_zero` (`:533`) is
  `repeat (Vec Nat n) m (vector_zero n)`.
- **The argument, for AC-0 to check.** Induction on the written `m`: the
  head row closes by `vector_scale_zero_vector n factor` (`:1109`) and the
  tail by the recursive call, joined under `VCons`, as `matrix_scale_zero`
  (`:1815`) joins its rows.
- **No such law exists.** NatMatrix has 68 public theorems. The scaling
  zero laws are `vector_scale_zero` (factor zero), `vector_scale_zero_vector`
  (zero vector), `matrix_scale_zero` (factor zero); the zero-matrix argument
  case is missing.
- **Spec and tests.**
  - Spec 65's last section is §25 (`65-linear-algebra.md:2067`), so the new
    section is §26.
  - The seed directory is `conformance/stdlib/linear-algebra/`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_linear_algebra_gram_kernel.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §26, the catalog law, a seed, the package test rows and the status
lines. No §1 to §25 operation or law type moves, and there is no kernel or
surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-LINEAR-ALGEBRA-GRAM-KERNEL.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §26 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in a dimension and applies the law. AC-0 shows
    that neither `Refl` nor `Proved` closes it without the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the same equation with `identity` in place of `matrix_zero` at a
    successor factor. A closed control shows a nonzero diagonal entry, so
    the claim is false, not merely unproved.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside NatMatrix.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §25 operation or law type.

Checks: 4 fired. I read `matrix_scale`, `matrix_zero`,
`vector_scale_zero_vector` and `matrix_scale_zero` on `4272f3627`; the
row induction needs only the vector law at each head. 3 fired. I grepped
NatMatrix and spec 65 for a zero-matrix scaling law and found only the
zero-factor form. 8 fired. With a dimension open, `map` over `repeat`
stays neutral, so the accepted row cannot close by computation.
