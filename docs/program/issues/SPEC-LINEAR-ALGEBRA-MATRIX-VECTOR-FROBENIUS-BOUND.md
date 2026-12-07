---
id: SPEC-LINEAR-ALGEBRA-MATRIX-VECTOR-FROBENIUS-BOUND
title: "Spec 65 bounds a dot product by the self products and the trace inner product by the traces, but no law bounds what a matrix does to a vector: a client that needs the squared length of a x bounded by the squared Frobenius size of a times the squared length of x has no law. Rule from a checked D0 at zero trust that dot (a x) (a x) is at most trace (a aᵀ) times dot x x, with a seed whose refused twin claims equality"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Linear algebra follows Geometry in the L3 layer rotation (docs/program/06-catalog-campaign.md). NatMatrix bounds dot and the trace inner product, but nothing bounds matrix_vector. Steward-filed per COORDINATION section 2."
---

# A matrix stretches a vector by at most its Frobenius size

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports a public checked law. For
every `m`, `n`, `a : Vec (Vec Nat n) m` and `x : Vec Nat n`,

`Equal Bool (leq_nat (dot m (matrix_vector m n a x) (matrix_vector m n a
x)) (mul (trace m (matrix_product m n m a (transpose m n a))) (dot n x
x))) True`.

It holds at zero trust with no premise, and spec 65 states it by its
public type.

## Settled inputs (main `f4c2771cd`; anchors re-checked at release)

- **The operations.** `matrix_vector` (`NatMatrix.ken.md:83`) maps
  `λrow. dot n row x` over the rows. `trace` (`:549`), `matrix_product`
  (`:95`) and `transpose` (`:88`) are as in spec 65.
- **The per-row bound exists.** `dot_cauchy_schwarz` (`:1144`) bounds
  each row: `(row · x)²` is at most `(row · row)(x · x)`.
- **The row sum exists privately.** `trace_row_dot_sum` (`:3020`) and
  `row_dot_sum` (`:3006`) relate `trace m (a aᵀ)` to the sum of the rows'
  self products. `matrix_zero_of_trace_gram_zero` (`:2580`) already uses
  the same `trace m (matrix_product m n m a (transpose m n a))` form.
- **No export bounds `matrix_vector`.** `matrix_vector_additive`,
  `matrix_vector_homogeneous`, `matrix_vector_scale` and
  `transpose_adjoint` are equalities.
- **Spec and tests.**
  - Spec 65 ends at §30 (`65-linear-algebra.md:2401`, file end `:2466`),
    so the new section is §31.
  - The seed goes in `conformance/stdlib/linear-algebra/`. The test
    pattern is
    `crates/ken-elaborator/tests/cat_linear_algebra_trace_product_comm.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §31, the catalog law with any private helpers, a seed, the
package test rows and the status and count lines. No §1 to §30 operation
or law type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the proof route (row-wise `dot_cauchy_schwarz` summed through
    `row_dot_sum`) and where each helper lives;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law counts and every count-bearing sentence.
- **AC-1.** §31 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `m`, `n`, `a` and `x`. AC-0 shows
    whether `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims equality.
  - Closed controls:
    - `a = [[1, 2], [3, 4]]` and `x = [1, 1]`: `a x = [3, 7]`, the left
      side is 58, and the right side is 30 × 2 = 60. The twin's equality
      fails here.
    - `a = [[1, 1], [2, 2]]` and `x = [1, 1]`: rows parallel to `x`, so
      both sides are 20. Equality is not always false.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Catalog tests suffice for a catalog-only candidate
  (operator ruling).

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside NatMatrix and Nat Order.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §30 operation or law type.

Checks: 4 fired. I read `matrix_vector`, `trace`, `matrix_product`,
`transpose`, `dot_cauchy_schwarz`, `trace_row_dot_sum` and
`matrix_zero_of_trace_gram_zero` on `f4c2771cd`. 3 fired. I listed
NatMatrix's 86 public declarations and spec 65's sections and found no inequality on
`matrix_vector`. 8 fired. The first control separates the twin from the
law; the parallel control shows equality is reachable, so the twin is
refused by its contract and not because equality never holds.
