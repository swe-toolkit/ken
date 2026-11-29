---
id: SPEC-OPTIMIZATION-ARGMIN-OPTION-MAP
title: "Spec 72 moves argmin and argmax over a NonEmpty map (argmin_map, argmax_map, §4.8's least_k_map), but the List-facing argmin_option and argmax_option have no map law: a client selecting over map f xs for an open list must split on xs and re-derive the Cons case through argmin_map. Rule from a checked D0 at zero trust that argmin_option and argmax_option over map f xs are the mapped choice under cost composed with f, and state both with a seed whose accepted row is open"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Optimization follows Symbolic algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). Argmin has map laws for the NonEmpty forms only. Steward-filed per COORDINATION section 2."
---

# Selecting over a mapped list is mapping the selection

## Objective

`Algorithm.Optimization.Argmin` exports two public checked laws. For every
`a`, `b`, `f : a → b`, `cost : b → Nat` and `xs : List a`,
`argmin_option b cost (map a b f xs)` is `None b` when
`argmin_option a (comp a b Nat cost f) xs` is `None a`, and `Some b (f y)`
when it is `Some a y`; the same holds for `argmax_option`. Both hold at
zero trust, and spec 72 states them by their public types.

## Settled inputs (main `bdf5caa40`; anchors re-checked at release)

- **The argument, for AC-0 to check.**
  - `argmin_option` (`Argmin.ken.md:223`) is `None` on `Nil` and
    `Some (argmin (nonempty_cons x rest))` on `Cons`; `argmax_option`
    (`:743`) is its mirror.
  - `argmin_map` (`:218`) and `argmax_map` (`:738`) give the `NonEmpty`
    case through `select_map`. The `Cons` case is then `cong (Some b)` of
    the map law, once `nonempty_map f (nonempty_cons x rest)` is related to
    `nonempty_cons (f x) (map f rest)`; NonEmpty's `list_view` proof for
    `nonempty_map` (`NonEmpty.ken.md:174`) is the candidate bridge.
  - The `Nil` case closes by computation.
- **No such law exists.** Argmin has 49 public theorems. Its map laws are
  `argmin_map`, `argmax_map` and `least_k_map`, all on `NonEmpty` or
  `least_k`. No public `Option` map function exists in `catalog/`, so the
  right side's form is AC-0's choice.
- **Spec and tests.**
  - Spec 72's last section is §4.8 (`72-optimization.md:2089`), so the new
    section is §4.9.
  - The seed directory is `conformance/stdlib/optimization/`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_optimization_least_k_map.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72 §4.9, the two catalog laws, a seed, the package test rows and the
status lines. No existing operation or law type moves, and there is no
kernel, surface or Derived change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-OPTIMIZATION-ARGMIN-MAP.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the names, the binder order and the placement;
  - the right side's form: a match on the composed choice in the law's
    type, a package-private helper, or another form that needs no export
    outside Argmin;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any
    export roster and count-bearing sentence.
- **AC-1.** §4.9 states both laws by their public types. CV and the
  Architect review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted rows are open in `xs`, at `a = b = Nat`, and apply each
    law. AC-0 shows that neither `Refl` nor `Proved` closes them without
    the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    closes the argmin row with the uncomposed cost `cost` in place of
    `comp cost f`, and a closed control over three candidates, with an `f`
    that reverses their cost order, carries that claim's falsity.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- A law needs an `Axiom`, a kernel or surface change, or a premise on `f`.
- The proof or statement needs a new public export outside Argmin; report
  it rather than widening another package.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing operation or law type.

Checks: 4 fired. I read `argmin_option`, `argmax_option`, `argmin_map`,
`argmax_map` and NonEmpty's `nonempty_map` view on `bdf5caa40`; the `Cons`
case is the NonEmpty law under `Some`. 3 fired. I listed Argmin's 49 public
theorems and grepped `catalog/` for an Option map, and found neither. 8
fired. An `f` that reverses the cost order makes the uncomposed choice the
costliest mapped candidate, so the refused row fails a law that drops the
composition.
