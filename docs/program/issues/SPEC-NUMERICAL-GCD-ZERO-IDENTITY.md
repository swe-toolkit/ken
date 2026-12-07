---
id: SPEC-NUMERICAL-GCD-ZERO-IDENTITY
title: "Spec 68 §30 makes gcd public with its divisibility contract and commutation, but no law gives its value at a zero input: a client cannot conclude gcd a 0 = a without re-deriving antisymmetry of Divides, which Gcd keeps private. Rule from a checked D0 at zero trust that gcd a Zero equals a, with a seed whose refused twin claims it is Zero"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-09-13: every catalog package fully proved; L3 (Foundation ring) rotates Graphs, Numerical, Time, Symbolic algebra. Follows SPEC-GRAPHS-EDGELESS-ORDER-FOUND. Steward-filed per COORDINATION section 2."
---

# The gcd with zero is the other input

## Objective

`Algorithm.Numeric.Gcd` exports a public checked law that
`gcd a Zero` equals `a` for every natural `a`, at zero trust, and spec 68
states it as §31 by its public type.

## Settled inputs (main `ddee00d42`)

- **The model law.** §30 (spec 68 `:2415`) and `comm for gcd`
  (`Gcd.ken.md:69`): `divides_antisym` applied to two `divides_gcd`
  witnesses built from the public projections.
- **The pieces.** `gcd_divides_left a Zero` gives `gcd a Zero` divides
  `a`; private `divides_self` and `divides_zero` (`:472`, `:489`) give
  `a` divides `a` and `Zero`, so `divides_gcd` gives `a` divides
  `gcd a Zero`. `divides_antisym` (`:358`) is private.
- **Tests and seeds.** The pattern is
  `crates/ken-elaborator/tests/cat_gcd_public_commutes.rs` and
  `conformance/stdlib/numerical/seed-gcd-commutes.md`.
- **The catalog child goes to the Foundation ring** (L3).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 68 §31, the catalog law, a seed, the package test rows and §30's
count sentence. No §1-§30 operation or law type moves; no kernel or
surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the name and form (attached proof or theorem),
  placement, the closing term, whether a left-zero form via `comm` also
  ships, and every consumer root of the touched exports and counts across
  `catalog/`, `conformance/`, `crates/`, `spec/` and `library/`.
- **AC-1.** §31 states the law by its public type; CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted row is open in `a`. Closed controls give
  `gcd 4 0 = 4` and `gcd 0 0 = 0`. The refused twin, on a fresh accepted
  prefix, claims `Equal Nat (gcd a Zero) Zero`, which fails at `a = 4`.

## Stop conditions

- The law needs a premise, or a public export of a private Gcd helper
  beyond what AC-0 rules.
- Closing it needs a change to the §30 contract types.
