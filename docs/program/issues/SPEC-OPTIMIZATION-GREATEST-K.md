---
id: SPEC-OPTIMIZATION-GREATEST-K
title: "Spec 72 selects the k least-cost candidates but, by its own deferral list, no greatest-cost top-k: a client needing the k costliest candidates has no checked operation. Add greatest_k over a Nat cost and a List with checked laws at zero trust and no equality decision on candidates, the dual of section 4, and agreeing with argmax_option at k = 1, with a conformance seed"
status: merged
owner: spec
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Optimization follows Symbolic algebra in the L3 layer rotation; greatest-cost top-k is the deferral spec 72 names (72-optimization.md:246, :1305). Steward-filed per COORDINATION section 2."
---

# The k costliest candidates

## Objective

`Algorithm.Optimization.Argmin` exports `greatest_k`, the stable
greatest-cost dual of `least_k`, with public checked laws at zero trust.
For every `cost : a → Nat`, `k` and `xs : List a`, the result:

- has `min k (length xs)` members, each a member of `xs`;
- is sorted by non-increasing cost;
- keeps the earliest of tied candidates;
- leaves no unselected candidate costlier than a selected one;
- equals the singleton of `argmax` at `k = 1` on a non-empty list, and
  `Nil` on `Nil`.

Spec 72 states the operation and the laws by public type in a new §5,
and the §1.3 and §3.3 deferral sentences drop greatest-cost top-k.

## Settled inputs (main `b3b298915`; anchors re-checked at release)

- **The least-cost operation.** `least_k` is `take k` of a stable `sort`
  under `cost_le` (`Argmin.ken.md:332-336`). Its eight laws are
  `least_k_length` through `least_k_one_cons` (`:337-515`), and spec 72
  §4.2 (`72-optimization.md:1773`) states them. The two class laws use
  `eq_from_ord` on the cost order, not an equality decision on `a`.
- **The single greatest-cost selector.** `argmax` and `argmax_option`
  (`:657`, `:820`) and `argmin_reversed_cost_argmax` (`:749`) exist. Ties
  go to the earliest candidate (§3.1).
- **The deferral.** §1.3 (`:246`) and §3.3 (`:1305`) both say no
  greatest-cost top-k is supplied.
- **Tests.** Seeds go in `conformance/stdlib/optimization/`. The pattern
  is `seed-least-k.md` and `crates/ken-elaborator/tests/
  cat_optimization_least_k.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72 §5, `greatest_k` and its laws with any private helpers, a seed,
the package test, and the status lines. No §1 to §4 operation or law type
moves. There is no kernel or surface change, and no change to `Data`
beyond what AC-0 rules public.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the definition: a stable sort under a reversed comparator, or another
    form, and which keeps ties earliest;
  - each law's name, binder order and placement, and the helpers and
    where each lives;
  - whether any comparator lemma becomes public in `Data`, and every
    consumer root of the touched exports across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law counts and every count-bearing sentence;
  - whether the WP lands as one increment or two, by measured size.
- **AC-1.** §5 states the operation and laws by public type. CV and the
  Architect review it, with a Decision.
- **AC-2.** The seed's accepted rows are open in `cost`, `k` and `xs`
  where the law is. Closed controls on distinct labels `A, B, C, D` with
  costs `2, 1, 2, 3` show `greatest_k` at `k = 0, 1, 2, 4`: `[]`, `[D]`,
  `[D, A]`, `[D, A, C, B]`. A refused twin on a fresh accepted prefix
  claims `[D, C]` at `k = 2`, the late tie. Refusal rows must be grounded
  in the contract, not in a prover incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Catalog test selection applies.

## Stop conditions

- A law needs an `Axiom`, a kernel or surface change, or an equality
  decision on `a`.
- A public export is needed outside `Argmin` and `Data`.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §4 operation or law type.

Checks: 4 fired. I read `least_k`, its eight laws, `argmax`,
`argmax_option`, `argmin_reversed_cost_argmax` and both deferral
sentences on `b3b298915`. 3 fired. I listed Argmin's exports and spec
72's sections and found no greatest-cost top-k. 8 fired. The closed
controls separate ties earliest from ties latest (`A` before `C`), and
the twin claims the late tie.
