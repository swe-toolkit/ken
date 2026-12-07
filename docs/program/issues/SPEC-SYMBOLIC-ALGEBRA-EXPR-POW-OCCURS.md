---
id: SPEC-SYMBOLIC-ALGEBRA-EXPR-POW-OCCURS
title: "Spec 66 proves that a power keeps a variable absent (expr_pow_fresh) but has no converse: a variable that occurs in a base occurs in every positive power of it. Exponent zero gives the constant one, so the converse needs a positive exponent. Rule from a checked D0 at zero trust that occurrence propagates to expr_pow e (Suc k), and give a seed whose refused twin claims it at exponent zero"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Symbolic algebra follows Time in the L3 layer rotation (docs/program/06-catalog-campaign.md). expr_pow_fresh gives absence; no law gives occurrence through a power. Steward-filed per COORDINATION section 2."
---

# A positive power keeps every variable of its base

## Objective

`Algorithm.SymbolicAlgebra.NatPolynomial` exports a public checked law. For
every `v : Nat`, `e : Expr` and `k : Nat`, if `occurs v e` is `True`, then
`occurs v (expr_pow e (Suc k))` is `True`. It holds at zero trust, and spec 66
states it by its public type.

## Settled inputs (main `5d4b5c2f8`; anchors re-checked at release)

- **The parts are public.** In `NatPolynomial.ken.md`:
  - `occurs` (`:1191`) is `False` on a constant, `nat_same` on a variable,
    and `bool_or` over both children of `EAdd` and `EMul`.
  - `expr_pow` (`:1726`) is `EConst (Suc Zero)` at `Zero` and
    `EMul (expr_pow e k) e` at `Suc k`.
- **Only absence is proved.** `expr_pow_fresh` (`:1574`) is the absence
  direction for every exponent. `substitute_occurs` (`:1484`) is the only
  public law that concludes `occurs ... = True`.
- **The premise is load-bearing.** At exponent zero the power is the
  constant one, so `occurs 0 (expr_pow (EVar 0) Zero)` is `False` although
  `occurs 0 (EVar 0)` is `True`.
- **Spec and tests.**
  - Spec 66 ends at §29 (`66-symbolic-algebra.md:2088`; file end `:2162`).
    Its last roster sentence gives fifteen public operations and
    forty-eight public theorems, so the new section is §30.
  - The seed goes in `conformance/stdlib/symbolic-algebra/`, beside
    `seed-substitute-occurs.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_symbolic_algebra_substitute_occurs.rs`.
- **Proof shape.** Whether the binder is `Suc k` or a `1 ≤ n` premise, and
  whether a `bool_or` right-true helper exists or stays private, is the
  AC-0 call.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 66 §30, the catalog law with any private helper, a seed, the package
test rows and the status lines, including the SPEC-PROGRESS row. No §1 to
§29 operation or law type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the law's name, binder order, exponent form and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the public
    law count and every count-bearing sentence.
- **AC-1.** §30 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted row is open in `v`, `e` and `k`. AC-0 shows whether `Refl`
    or a bare `Proved` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims occurrence at exponent zero: `occurs 0 (expr_pow (EVar 0) Zero)`
    is `True`. A closed control shows that value is `False`, and another
    shows occurrence at exponent two.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact candidate
  by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, or a kernel or surface change.
- The proof needs a new public export outside NatPolynomial.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §29 operation or law type.

Checks: 4 fired. I read `occurs`, `expr_pow`, `expr_pow_fresh` and
`substitute_occurs` on `5d4b5c2f8`. The law's type uses only public names.
3 fired. I listed NatPolynomial's public exports; no law concludes
occurrence through `expr_pow`. 8 fired. The twin keeps the form and moves
only the exponent to zero, where the power is a constant, so the
positive-exponent form is load-bearing.
