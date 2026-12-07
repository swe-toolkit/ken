---
id: SPEC-SYMBOLIC-ALGEBRA-DERIV-ITER-ADD
title: "Spec 66 section 31 adds repeated differentiation (deriv_iter) with laws for a variable power only: a client that differentiates a sum n times has no law that this is the sum of the n-th derivatives. Rule from a checked D0 at zero trust that deriv_iter distributes over EAdd for every n, and give a seed whose refused twin differentiates only the left summand"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Symbolic algebra follows Time in the L3 rotation (docs/program/06-catalog-campaign.md). NatPolynomial's deriv_iter laws are deriv_iter_var_pow and deriv_iter_var_pow_vanishes (spec 66 section 31). Steward-filed per COORDINATION section 2."
---

# Repeated differentiation distributes over a sum

## Objective

`Algorithm.SymbolicAlgebra.NatPolynomial` exports a public checked law.
For every `v`, `n`, `a` and `b : Expr`, `deriv_iter v n (EAdd a b)`
equals `EAdd (deriv_iter v n a) (deriv_iter v n b)`. It holds at zero
trust with no premise, and spec 66 states it by its public type.

## Settled inputs (main `cf6b68584`; anchors re-checked at release)

- **The operations.** `deriv` (`NatPolynomial.ken.md:1001`) maps
  `EAdd a b` to `EAdd (deriv v a) (deriv v b)`. `deriv_iter`
  (`:1831`) is `e` at `Zero` and `deriv_iter v k (deriv v e)` at
  `Suc k`.
- **The likely route.** Induction on `n` with `a` and `b` general;
  each step is one `deriv` unfolding. Whether the law is structural
  `Equal Expr` or needs `poly_eq`, and the binder order, are AC-0 calls.
- **Spec and tests.**
  - Spec 66 ends at §31 (`66-symbolic-algebra.md:2213`, file end
    `:2295`), so the new section is §32.
  - The seed goes in `conformance/stdlib/symbolic-algebra/`. The test
    pattern is
    `crates/ken-elaborator/tests/cat_symbolic_algebra_deriv_iter_power.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 66 §32, the catalog law with any private helper, a seed, the
package test rows and the status lines. No §1 to §31 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules the law's name, form, binder order and
  placement; the proof route and any helper; the discriminating closed
  terminal; and every consumer root, including public law counts,
  count-bearing sentences and any test pinning NatPolynomial's public
  names.
- **AC-1.** §32 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `v`, `n`, `a` and `b`.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    differentiates only `a` and leaves `b` unchanged. At `v = 0`,
    `n = 1` and `a = b = EVar 0`, the law's right side differentiates
    both copies of `EVar 0`, while the twin keeps the second as
    `EVar 0`. Closed controls show both sides, and `n = 0`, where the two
    agree.
  - Refusal rows are grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Catalog-only CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside NatPolynomial.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §31 operation or law type.
