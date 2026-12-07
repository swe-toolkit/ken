---
id: SPEC-NUMERICAL-GCD-PUBLIC-COMMUTES
title: "Algorithm.Numeric.Gcd proves that its computed gcd divides both inputs and is divided by every common divisor, but declares no pub name and no spec states it, so no client can import a gcd or its contract, and no law says the computed value is independent of argument order. Give Gcd its public contract and a checked law that gcd a b equals gcd b a, and give a seed whose refused twin claims gcd equals its left input"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Numerical follows Graphs in the L3 layer rotation (docs/program/06-catalog-campaign.md). Gcd is proved but private (SPEC-NUMERIC-RATIONAL-CONTRACT settled inputs). Steward-filed per COORDINATION section 2."
---

# The gcd is public and commutes

## Objective

`Algorithm.Numeric.Gcd` exports `gcd` and its divisibility contract, and a
public checked law: for every `a`, `b : Nat`,
`Equal Nat (gcd a b) (gcd b a)`. It holds at zero trust with no premise,
and the spec states the contract and the law by their public types.

## Settled inputs (main `d5a807141`; anchors re-checked at release)

- **The package is proved and private.** `Gcd.ken.md` declares no `pub`
  name. It proves `divides_gcd` (`:47`), `gcd_divides_left` (`:52`),
  `gcd_divides_right` (`:55`) and `gcd_spec_greatest` (`:197`) over
  `Divides` (`:30`, witness-bearing data) and `GcdSpec` (`:39`); `gcd`
  is `gcd_fuel (Suc (add a b)) a b` (`:214`).
- **No spec states it.** Spec 64 §4 (`64-rational.md:380`) says Gcd keeps
  no public surface, and §5 lists Gcd exports as separate work. Spec 68
  ends at §29 (`68-numerical.md:2331`, file end `:2413`).
- **Known consumers.** `cat_gcd_acceptance.rs`,
  `cat_numeric_interval_width_inside.rs`, `cat_transport_pub_export.rs`
  and the strict-module tests name the module.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The public surface AC-0 names, the commutation law with any private
helpers, its spec section, a seed, the package test rows and the status
lines. No kernel or surface change, and no change to `gcd`'s definition.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - which declarations become `pub` (at least `gcd`, `Divides` and the
    three contract functions), and the spec home and section;
  - the law's name, binder order and placement, and the proof route
    (divisibility antisymmetry from the contract, or another), with its
    helpers and where each lives;
  - every consumer of the module and every count-bearing sentence,
    swept across `catalog/`, `conformance/`, `crates/`, `spec/` and
    `library/`.
- **AC-1.** The spec states the contract and the law by public type. CV
  and the Architect review it, with a Decision.
- **AC-2.** The seed's accepted row is open in `a` and `b`, and must not
  close by computation; AC-0 shows whether `Refl` refuses it. Its
  refused twin, on a fresh accepted prefix and in the same form, claims
  `Equal Nat (gcd a b) a`. Closed controls show `gcd 4 6` and `gcd 6 4`
  are both `2`, and `gcd 4 8` is `4`, so the twin's claim is sometimes
  true. Refusals are grounded in the contract, not in prover
  incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside Gcd and Nat Order.
- AC-T finds `trusted_base()` changed as an identity set.
- Publishing a declaration breaks a consumer that AC-0 did not name.
