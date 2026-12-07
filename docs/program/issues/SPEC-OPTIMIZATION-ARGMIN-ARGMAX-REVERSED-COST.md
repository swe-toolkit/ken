---
id: SPEC-OPTIMIZATION-ARGMIN-ARGMAX-REVERSED-COST
title: "Spec 72 proves argmin and argmax each invariant under an order-preserving cost transform, but no law relates them. Both keep the earliest candidate on a tie, so argmin under a cost that reverses another cost's strict order on the candidates selects the same candidate as argmax under the original. Rule from a checked D0 at zero trust that duality law, with a pointwise reversal premise over the candidate type, and give a seed whose refused twin drops the reversal"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Optimization follows Symbolic algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). Argmin has argmin_cost_order_invariant and argmax_cost_order_invariant, but no law joins them. Steward-filed per COORDINATION section 2."
---

# Argmin under a reversed cost is argmax

## Objective

`Algorithm.Optimization.Argmin` exports a public checked law. For every
`a : Type`, `c`, `d : a → Nat` and `xs : NonEmpty a`, if for all
`x`, `y : a`, `lt_nat (d x) (d y)` equals `lt_nat (c y) (c x)`, then

`Equal a (argmin a d xs) (argmax a c xs)`.

It holds at zero trust, and spec 72 states it by its public type.

## Settled inputs (main `57a74dc27`; anchors re-checked at release)

- **The parts.** In `Argmin.ken.md`:
  - `argmin` (`:89`) is `argmin_from` (`:907`) over the head and tail;
  - `argmax` (`:657`) is `argmax_from` (`:910`), which compares with
    `costlier` (`:913`): `lt_nat incumbent challenger`;
  - `argmin_cost_order_invariant` (`:165`) and
    `argmax_cost_order_invariant` (`:733`) both close through
    `select_from_cost_order`.
- **The premise is pointwise over `a`, not a transform of `Nat`.** No total
  `f : Nat → Nat` reverses strict order, so a law stated through
  `comp f c` would be vacuous. A pointwise reversal is satisfiable: for
  costs bounded by `N`, `d x = N - c x`.
- **The premise is load-bearing.** With `d = c` and two candidates of
  costs 1 then 2, argmin selects the first and argmax the second.
- **Spec and tests.**
  - Spec 72 §3 (greatest-cost candidate, `72-optimization.md:1171`) ends at
    §3.9 (`:1646`). The file's last roster sentence gives 53 public
    theorems (59 public declarations). Whether the law is §3.10 or a new
    section is the AC-0 call.
  - The seed goes in `conformance/stdlib/optimization/`, beside
    `seed-argmax-cost-order-invariance.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_optimization_argmax_cost_order.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72's new subsection, the catalog law with any private helper, a seed,
the package test rows and the status lines, including the SPEC-PROGRESS
row. No existing operation or law type moves, and there is no kernel or
surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the law's name, binder order, premise form and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the public
    law count and every count-bearing sentence.
- **AC-1.** The new subsection states the law by its public type. CV and
  the Architect review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted row is open in `a`, `c`, `d` and `xs`. AC-0 shows whether
    `Refl` or a bare `Proved` refuses it.
  - A closed instance with a tie under `c` shows that both select the
    earliest tied candidate.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the equality with `d = c` on two candidates of costs 1 then 2.
    Closed controls show argmin and argmax on that list.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact candidate
  by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, or a kernel or surface change.
- The proof needs a new public export outside Argmin.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing operation or law type.

Checks: 4 fired. I read `argmin`, `argmax`, `argmin_from`, `argmax_from`,
`costlier` and both invariance laws on `57a74dc27`. The law's type uses only
public names and `lt_nat`. 3 fired. I listed Argmin's public exports; no
law relates argmin to argmax. 8 fired. With `d = c` the twin selects
different candidates, and no order-reversing `Nat` transform exists, so the
pointwise premise is both satisfiable and load-bearing.
