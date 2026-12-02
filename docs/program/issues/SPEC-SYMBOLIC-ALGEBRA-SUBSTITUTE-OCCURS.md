---
id: SPEC-SYMBOLIC-ALGEBRA-SUBSTITUTE-OCCURS
title: "Spec 66 §23 proves that substitution keeps a variable absent when every used replacement lacks it, but has no converse: a variable that occurs in the replacement for an occurring index occurs in the substituted expression. A client that needs occurrence, not absence, after substitution must re-run the structural induction itself. Rule from a checked D0 at zero trust that occurrence propagates through substitute, and give a seed whose refused twin drops the occurrence premise"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Symbolic algebra follows Time in the L3 layer rotation (docs/program/06-catalog-campaign.md). §23's substitute_fresh gives absence; no law gives occurrence. Steward-filed per COORDINATION section 2."
---

# Substitution propagates an occurrence

## Objective

`Algorithm.SymbolicAlgebra.NatPolynomial` exports a public checked law.
For every `u`, `w : Nat`, `s : Nat → Expr` and `e : Expr`, if `w` occurs
in `e` and `u` occurs in `s w`, then `u` occurs in `substitute s e`. It
holds at zero trust, and spec 66 states it by its public type.

## Settled inputs (main `c638da4b7`; anchors re-checked at release)

- **The absence direction exists.** `substitute_fresh`
  (`NatPolynomial.ken.md:1442`) concludes
  `Equal Bool (occurs v (substitute s e)) False` when every occurring
  index's replacement lacks `v`. Its contrapositive yields an occurring
  index for a present variable; neither it nor any other export gives the
  converse.
- **The proof route exists.** `substitute` (`:859`) maps `EVar v` to
  `s v` and rebuilds sums and products. `occurs` (`:1188`) uses
  `nat_same` on variables and `bool_or` on sums and products. Private
  `nat_same_sound` (`:3299`) turns a variable hit into `Equal Nat`, and
  `or_left` and `or_right` split a `bool_or` occurrence (used at
  `:1460`). Whether introducing a `bool_or` occurrence on either side
  needs a private helper is an AC-0 call.
- **The premise form exists.** §§21, 22 and 23 spell occurrence as
  `Equal Bool (occurs w e) True`; the new law uses the same form.
- **Spec and tests.**
  - Spec 66 ends at §28 (`66-symbolic-algebra.md:2047`, file end
    `:2086`), which sets the public theorem count at forty-seven; the new
    section is §29.
  - The seed goes in `conformance/stdlib/symbolic-algebra/`, beside
    `seed-substitute-fresh.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_symbolic_algebra_substitute_fresh.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 66 §29, the catalog law with any private helper, a seed, the
package test rows and the status lines. No §1 to §28 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the law's name, binder order and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    public theorem count and every count-bearing sentence.
- **AC-1.** §29 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted row is open in `u`, `w`, `s` and `e` under the two
    premises. AC-0 shows whether `Refl` refuses it; if the row computes on
    this base, AC-0 rules the row set.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the occurrence premise. On `e = EVar 1` with replacements
    `EVar 2` at index 0 and `EConst 3` at index 1, variable 2 occurs in
    the replacement for index 0, but index 0 does not occur in `e` and
    the result `EConst 3` lacks variable 2. Closed controls show the
    result at `EVar 1` and at `EVar 0`, where variable 2 occurs.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond the two occurrences.
- The proof needs a new public export outside NatPolynomial.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §28 operation or law type.

Checks: 4 fired. I read `substitute_fresh`, `substitute`, `occurs`,
`nat_same_sound` and the `or_left` uses on `c638da4b7`. 3 fired. I read
§23's text and the export list and found no occurrence law; §14's text
rules out the canonical-zero derivative export, so it is not this node.
8 fired. The twin's premise-free claim fails at an unused index whose
replacement holds the variable, so it separates the law from one that
drops the occurrence premise.
