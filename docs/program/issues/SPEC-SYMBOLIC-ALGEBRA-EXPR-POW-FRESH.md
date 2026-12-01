---
id: SPEC-SYMBOLIC-ALGEBRA-EXPR-POW-FRESH
title: "Spec 66 proves that substitution (§23), differentiation (§24) and normalization (§27) preserve a variable's absence, but no law says a power does: a client that raises an expression to expr_pow and then applies deriv_absent or substitute_absent must re-derive by induction that the power adds no variable. Rule from a checked D0 at zero trust that occurs v e = False gives occurs v (expr_pow e n) = False for every n, and give a seed whose refused twin shows the converse fails, because the zeroth power drops the variable"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Symbolic algebra follows Time in the L3 layer rotation (docs/program/06-catalog-campaign.md). The freshness family covers substitute, deriv and normalize but not expr_pow. Steward-filed per COORDINATION section 2."
---

# Powers preserve freshness of a variable

## Objective

`Algorithm.SymbolicAlgebra.NatPolynomial` exports a public checked law.
For every `v : Nat`, `e : Expr` and `n : Nat`, it states

`Equal Bool (occurs v e) False → Equal Bool (occurs v (expr_pow e n))
False`.

It holds at zero trust, and spec 66 states it by its public type.

## Settled inputs (main `12fb4cb46`; anchors re-checked at release)

- **The family exists.** In `NatPolynomial.ken.md`:
  - `occurs` (`:1187`) is syntactic: `EConst` answers `False`, and
    `EAdd` and `EMul` answer the `bool_or` of their operands;
  - `substitute_fresh` (`:1441`, §23), `deriv_fresh` (`:1480`, §24) and
    `normalize_fresh` (`:1510`, §27) preserve absence;
  - the private `bool_or_false_both` (`:3063`) combines two absences.
- **The power is structural.** `expr_pow` (`:1653`, §16) gives
  `EConst (Suc Zero)` at `Zero` and `EMul (expr_pow e k) e` at `Suc k`,
  so induction on `n` with `bool_or_false_both` is the expected route.
  AC-0 rules it.
- **No such law exists.** NatPolynomial has 46 public theorems. Its
  `expr_pow` laws (§§16-18) are about `poly_eq`, `deriv` and
  `substitute`, and none mentions `occurs`.
- **Spec and tests.**
  - Spec 66 ends at §27 (`66-symbolic-algebra.md:1996`, file end
    `:2045`). Its last paragraph raises the count "from forty-five to
    forty-six" with fifteen public operations, so the new section is §28.
  - The seed goes in `conformance/stdlib/symbolic-algebra/`, beside
    `seed-normalize-fresh.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_symbolic_algebra_normalize_fresh.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 66 §28, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §27 operation or law type moves,
and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §28 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `e` and `n` and takes the absence
    premise. AC-0 shows that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the converse: absence from `expr_pow e n` gives absence from
    `e`. At `v = Zero`, `e = EVar Zero` and `n = Zero`, the power is
    `EConst (Suc Zero)` while `e` contains `EVar Zero`, so the claim
    must refuse. Closed controls show both `occurs` answers, and a
    positive power of `EVar Zero` that keeps the variable.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond absence.
- The proof needs a new public export outside NatPolynomial; report it
  rather than widening Core or Derived.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §27 operation or law type.

Checks: 4 fired. I read `occurs`, `expr_pow` and the three freshness laws
on `12fb4cb46`; the family stops before `expr_pow`. 3 fired. I listed
NatPolynomial's public exports and found no law relating `expr_pow` to
`occurs`. 8 fired. The zeroth-power twin has an occurring variable that
the power drops, so it separates one-directional preservation from a
claim that powers keep the variable set.
