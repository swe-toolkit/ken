---
id: SPEC-SYMBOLIC-ALGEBRA-DERIV-ITER-POWER
title: "Spec 66 gives the first derivative of a power but nothing about repeated differentiation: a client cannot show that differentiating x^n n times leaves the constant n!, or that one more derivative leaves zero. Add iterated differentiation and rule from a checked D0 at zero trust that both laws hold up to poly_eq, with a seed whose refused twin claims n instead of n!"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Symbolic algebra is in the L3 layer rotation (docs/program/06-catalog-campaign.md). NatPolynomial has deriv_expr_pow for one derivative and no iterated form. Steward-filed per COORDINATION section 2."
---

# Repeated differentiation of a power

## Objective

`Algorithm.SymbolicAlgebra.NatPolynomial` exports an iterated derivative
and two public checked laws. For every `v` and `n`, the `n`-th derivative
in `v` of `expr_pow (EVar v) n` is `poly_eq` to `EConst (n!)`, and the
`(n+1)`-th is `poly_eq` to `EConst Zero`. Both hold at zero trust with no
premise, and spec 66 states them by their public types.

## Settled inputs (main `21e77450a`; anchors re-checked at release)

- **The derivative.** `deriv` (`NatPolynomial.ken.md:998`) is syntactic,
  with the product rule at `EMul`. `deriv_expr_pow` (`:1738`) gives one
  step up to `poly_eq`: `deriv v (expr_pow e (Suc n))` against
  `(Suc n) · e^n · deriv v e`. `poly_eq_deriv` (`:1051`) carries `poly_eq`
  through `deriv`, and `poly_eq_trans` (`:802`) and `poly_eq_mul` (`:841`)
  are public.
- **No iterate, no factorial.** NatPolynomial exports no iterated
  derivative. No catalog package exports a Nat `factorial` or `pow`.
  NatPolynomial imports `add` and `mul` from Nat Arithmetic (`:103`).
- **Spec and tests.**
  - Spec 66 ends at §30 (`66-symbolic-algebra.md:2164`, file end
    `:2211`), so the new section is §31.
  - The seed goes in `conformance/stdlib/symbolic-algebra/`. The test
    pattern is `crates/ken-elaborator/tests/cat_symbolic_algebra_*.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 66 §31, the iterate, the two laws with any private helpers, a seed,
the package test rows and the status lines. No §1 to §30 operation or
law type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the iterate's name, argument order and recursion (outer or inner
    step), and the law names and placement;
  - where factorial lives: private to NatPolynomial, or a public Nat law
    in Arithmetic. Public only if a second consumer is named;
  - the proof route, including whether a general `k`-th derivative of
    `e^n` for `k ≤ n` is the needed induction hypothesis;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law counts and every count-bearing sentence.
- **AC-1.** §31 states the iterate and both laws by their public types.
  CV and the Architect review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted rows are open in `v` and `n`. AC-0 shows whether `Refl`
    refuses them.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims `EConst n` in place of `EConst (n!)`. At `n = 3`, closed
    controls show the third derivative evaluating to 6, not 3. At
    `n = 1` and `n = 2`, `n` and `n!` agree, so the twin is not false on
    every input.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The laws need an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside NatPolynomial and Nat Arithmetic.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §30 operation or law type.
