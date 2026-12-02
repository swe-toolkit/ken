---
id: SPEC-LINEAR-ALGEBRA-DOT-CAUCHY-SCHWARZ
title: "Spec 65 proves dot linear, symmetric and zero only at the zero vector, but states no bound relating a dot product to the two self products: a client that needs the square of x·y bounded by (x·x)(y·y) has no law. Rule from a checked D0 at zero trust that the natural Cauchy-Schwarz inequality holds for every pair of equal-length vectors, and give a seed whose refused twin claims equality"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Linear algebra follows Geometry in the L3 layer rotation (docs/program/06-catalog-campaign.md). NatMatrix's dot laws are equalities; no export bounds a dot product. Steward-filed per COORDINATION section 2."
---

# The dot product is bounded by the self products

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports a public checked law. For
every `n` and `x`, `y : Vec Nat n`,

`Equal Bool (leq_nat (mul (dot n x y) (dot n x y)) (mul (dot n x x)
(dot n y y))) True`.

It holds at zero trust with no premise, and spec 65 states it by its
public type.

## Settled inputs (main `be897ec6f`; anchors re-checked at release)

- **The product.** `dot` (`NatMatrix.ken.md:67`) recurses on the first
  vector: `add (mul x y) (dot k xs ys)`, and `Zero` at `VNil`.
- **The equalities exist.** `dot_comm` (`:104`), `dot_distrib` (`:138`),
  `dot_scale` (`:185`) and `vector_zero_of_dot_self_zero` (`:1117`). No
  export states an order fact about `dot`.
- **The Nat order parts are partial.** Nat Order exports
  `leq_nat_add_left_bound` (`Nat/Order.ken.md:927`),
  `leq_nat_add_right_bound` (`:939`), `leq_nat_mul_right_mono` (`:1043`)
  and `leq_nat_mul_right_cancel` (`:1025`). Whether the proof also needs
  two-sided addition monotonicity, multiplication monotonicity on the left,
  or `2ab ≤ a² + b²`, and whether each stays private to NatMatrix or
  becomes a public Nat Order law, are AC-0 calls.
- **Spec and tests.**
  - Spec 65 ends at §28 (`65-linear-algebra.md:2227`, file end `:2283`),
    so the new section is §29.
  - The seed goes in `conformance/stdlib/linear-algebra/`. The test
    pattern is `crates/ken-elaborator/tests/cat_linear_algebra_nat_matrix.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §29, the catalog law with any private helpers, any Nat Order law
AC-0 rules public, a seed, the package test rows and the status lines. No
§1 to §28 operation or law type moves, and there is no kernel or surface
change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the proof route (pairwise `2ab ≤ a² + b²` across index pairs, or
    induction with a strengthened hypothesis), the helpers, and where each
    lives;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law counts and every count-bearing sentence.
- **AC-1.** §29 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `n`, `x` and `y`. AC-0 shows whether
    `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims equality. On `x = [1, 0]` and `y = [0, 1]`, the squared dot is
    zero and the product of self products is one. Closed controls show
    both values, and a parallel pair (`x = [1, 2]`, `y = [2, 4]`) where the
    two sides are equal.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside NatMatrix and Nat Order.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §28 operation or law type.

Checks: 4 fired. I read `dot`, `dot_comm`, `dot_distrib`, `dot_scale`,
`vector_zero_of_dot_self_zero`, NatMatrix's imports and Nat Order's
order exports on `be897ec6f`. 3 fired. I listed NatMatrix's exports and
spec 65's sections and found no order law on `dot`. 8 fired. The twin
keeps the same pair and replaces `≤` with equality; the orthogonal pair
separates the two, and the parallel control shows equality is not always
false.
