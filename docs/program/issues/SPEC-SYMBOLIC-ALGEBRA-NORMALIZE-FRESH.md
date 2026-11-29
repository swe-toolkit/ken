---
id: SPEC-SYMBOLIC-ALGEBRA-NORMALIZE-FRESH
title: "Spec 66 proves that substitution (§23) and differentiation (§24) preserve a variable's absence, but no law says normalization does: a client that normalizes an expression and then applies deriv_absent or substitute_absent must re-derive that monomials and reify introduce no variable. Rule from a checked D0 at zero trust that occurs v e = False gives occurs v (normalize e) = False, and give a seed whose refused twin shows the converse fails, because normalization can drop a variable"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Symbolic algebra follows Time in the L3 layer rotation (docs/program/06-catalog-campaign.md). The freshness family covers substitute and deriv but not normalize. Steward-filed per COORDINATION section 2."
---

# Normalization preserves freshness of a variable

## Objective

`Algorithm.SymbolicAlgebra.NatPolynomial` exports a public checked law.
For every `v : Nat` and `e : Expr`, it states

`Equal Bool (occurs v e) False → Equal Bool (occurs v (normalize e))
False`.

It holds at zero trust, and spec 66 states it by its public type.

## Settled inputs (main `5990af398`; anchors re-checked at release)

- **The family exists.** `substitute_fresh` (`NatPolynomial.ken.md:1440`,
  spec 66 §23) and `deriv_fresh` (`:1479`, §24) preserve absence. `occurs`
  (`:1186`) is syntactic: `EConst` answers `False` and `EVar w` answers
  `nat_same v w`.
- **Normalize is reify after monomials** (`normalize` `:103`;
  `monomials` `:152`; `reify` `:235`). Each monomial carries a list of
  variable indices, and `reify` rebuilds it through `monomial_expr`.
  `monomials` drops a zero constant, so `EMul (EConst Zero) (EVar Zero)`
  normalizes to `EConst Zero`. Normalization can lose a variable but
  should never add one. AC-0 rules the route, for example a private
  invariant that every index in `monomials e` occurs in `e`, carried through
  `list_append` and `monomials_product`, and a matching fact for `reify`.
- **No such law exists.** NatPolynomial has 45 public theorems. Its laws
  about `normalize` are soundness, idempotence and `poly_eq` transparency
  (§9 and §15), and none mentions `occurs`.
- **Spec and tests.**
  - Spec 66 ends at §26 (`66-symbolic-algebra.md:1945`), and its count
    sentence is the file's last paragraph ("forty-four to forty-five"), so
    the new section is §27.
  - The seed directory is `conformance/stdlib/symbolic-algebra/`, beside
    `seed-deriv-fresh.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_symbolic_algebra_deriv_fresh.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 66 §27, the catalog law with its private helpers, a seed, the package
test rows and the status lines. No §1 to §26 operation or law type moves,
and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-SYMBOLIC-ALGEBRA-DERIV-FRESH.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §27 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `e` and takes the absence premise. AC-0
    shows that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the converse: absence from `normalize e` gives absence from `e`.
    At `v = Zero` and `e = EMul (EConst Zero) (EVar Zero)`, the
    normalized form is `EConst Zero` while `e` contains `EVar Zero`, so the
    claim must refuse. A closed control shows both `occurs` answers.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond absence.
- The proof needs a new public export outside NatPolynomial; report it
  rather than widening Core or Derived.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §26 operation or law type.

Checks: 4 fired. I read `occurs`, `monomials`, `reify`, `substitute_fresh`
and `deriv_fresh` on `5990af398`; the freshness family stops before
`normalize`. 3 fired. I listed NatPolynomial's 45 public exports and found
no law relating `normalize` to `occurs`. 8 fired. The zero-factor twin has
an occurring variable that normalization drops, so it separates a
one-directional preservation law from a claim that normalization keeps the
variable set.
