---
id: SPEC-LINEAR-ALGEBRA-TRACE-CAUCHY-SCHWARZ
title: "Spec 65 §29 bounds the squared dot product of two vectors by their self products, but no law bounds the matrix analogue: a client that needs the square of trace(A Bᵀ) bounded by trace(A Aᵀ) times trace(B Bᵀ) has no law. Rule from a checked D0 at zero trust that this Frobenius Cauchy-Schwarz inequality holds for every pair of equal-shape matrices, and give a seed whose refused twin claims equality"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Linear algebra follows Geometry in the L3 layer rotation (docs/program/06-catalog-campaign.md). NatMatrix bounds dot products (§29) but states no order fact about a trace. Steward-filed per COORDINATION section 2."
---

# The trace inner product is bounded by the self traces

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports a public checked law. For
every `m`, `n` and `a`, `b : Vec (Vec Nat n) m`, with
`t = trace m (matrix_product m n m a (transpose m n b))`,

`Equal Bool (leq_nat (mul t t) (mul (trace m (matrix_product m n m a
(transpose m n a))) (trace m (matrix_product m n m b (transpose m n b)))))
True`.

It holds at zero trust with no premise, and spec 65 states it by its
public type.

## Settled inputs (main `4ec836eb3`; anchors re-checked at release)

- **The vector law.** `dot_cauchy_schwarz` (`NatMatrix.ken.md:1142`)
  states the same bound for `dot`. Its proof (described at `:5798`) uses
  the private `dot_two_leq_self_sum` and `two_mul_leq_squares`, then Nat
  Order's `leq_nat_add_mono`.
- **The trace as a sum of row dots.** The private `row_dot_sum`
  (`:2968`) sums `dot` over paired rows. `trace_row_dot_sum` (`:2982`)
  rewrites the trace of a row-times-columns map as `row_dot_sum`;
  `trace_product_comm` (`:2538`) and `matrix_zero_of_trace_gram_zero`
  (`:2578`) already use it on `a` against `transpose`.
- **Route.** The law reduces to `(Σ rᵢ·sᵢ)² ≤ (Σ rᵢ·rᵢ)(Σ sᵢ·sᵢ)` over
  rows. Whether it follows by flattening rows into one vector and applying
  `dot_cauchy_schwarz`, or by repeating that proof's induction over rows
  with the two private bounds, is the AC-0 call.
- **Spec and tests.**
  - Spec 65 ends at §29 (`spec/50-stdlib/65-linear-algebra.md:2285`, file
    end `:2399`), so the new section is §30.
  - The seed goes in `conformance/stdlib/linear-algebra/`. The test
    pattern is
    `crates/ken-elaborator/tests/cat_linear_algebra_dot_cauchy_schwarz.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §30, the catalog law with any private helpers, a seed, the
package test rows and the status lines. No §1 to §29 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the proof route and helpers, and whether any helper becomes public;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law counts and every count-bearing sentence.
- **AC-1.** §30 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `m`, `n`, `a` and `b`. AC-0 shows whether
    `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims equality. On `a = [[1, 0]]` and `b = [[0, 1]]`, the squared
    trace is zero and the product of self traces is one. Closed controls
    show both values, a parallel pair (`a = [[1, 2]]`, `b = [[2, 4]]`)
    where both sides are 100, and a two-row pair whose rows are each
    parallel but not jointly (`a = [[1], [0]]`, `b = [[0], [1]]`), where
    the per-row bounds hold with equality and the matrix bound is strict.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside NatMatrix.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §29 operation or law type.

Checks: 4 fired. I read `trace`, `dot_cauchy_schwarz`, `row_dot_sum`,
`trace_row_dot_sum` and the Cauchy-Schwarz proof note on `4ec836eb3`.
3 fired. I listed NatMatrix's 85 public exports (73 laws) and spec 65's sections;
no law bounds a trace. 8 fired. The twin keeps the same pair and replaces
`≤` with equality. The orthogonal pair separates the two sides, the
parallel control shows equality is not always false, and the two-row
control has `t = 0` against a product of 1.
