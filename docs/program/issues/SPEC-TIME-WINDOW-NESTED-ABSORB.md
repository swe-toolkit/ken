---
id: SPEC-TIME-WINDOW-NESTED-ABSORB
title: "Spec 69 fuses two windows into the window of the max lower and min upper bound (§5) and lets them commute (§11), but has no law that a window nested inside a wider one is absorbed by it, so a client that narrows a trace and then re-applies a wider window must prove the max and min collapse itself. Rule from a checked D0 at zero trust that when [lo1, hi1) lies inside [lo2, hi2), windowing by the outer window after the inner one equals the inner window alone, and give a seed whose refused twin drops the nesting premise"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Time follows Numerical in the L3 layer rotation (docs/program/06-catalog-campaign.md). §5 fuses windows and §11 commutes them; no law identifies the fused bounds under nesting. Steward-filed per COORDINATION section 2."
---

# A nested window is absorbed by the wider window

## Objective

`Data.Time.EventTrace` exports a public checked law. For every `p`,
`tr`, and bounds with `lo2 ≤ lo1` and `hi1 ≤ hi2`,
`trace_window p lo2 hi2 (trace_window p lo1 hi1 tr)` is structurally
equal to `trace_window p lo1 hi1 tr`. It holds at zero trust with only
the two bound premises, and spec 69 states it by its public type.

## Settled inputs (main `5c3b8cf0d`; anchors re-checked at release)

- **Fusion exists.** `trace_window_window`
  (`EventTrace.ken.md:292`) equates the composition with the window
  `[max lo1 lo2, min hi1 hi2)`. §11's `trace_window_commute` (`:306`)
  uses it with `comm for max` and `comm for min`, and spec 69 notes that
  commutation alone does not identify the fused bounds (~`:1061`).
- **The bound laws exist.** Nat.Order exports `left_leq` and `least`
  for `max` (`Order.ken.md:198`, `:218`), `leq_left` and `greatest` for
  `min` (`:74`, `:94`), and `antisym for leq_nat` is in use (`:649`).
  Whether the collapse needs a private Nat equality helper is an AC-0
  call.
- **The premise form exists.** `trace_window_split` (`:348`) states
  bound order as `Equal Bool (leq_nat lo mid) True`; the new law uses the
  same form.
- **No nesting law exists.** EventTrace exports window fusion,
  commutation, split, append, inverted-empty, all-identity and
  none-empty laws, and none of them collapses a nested pair.
- **Spec and tests.**
  - Spec 69 ends at §27 (`:2047`, file end `:2104`), which sets the
    public theorem count at thirty-nine; the new section is §28.
  - The seed goes in `conformance/stdlib/time-and-events/`, beside
    `seed-window-composition.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_time_window_composition.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 69 §28, the catalog law with any private helper, a seed, the
package test rows and the status lines. No §1 to §27 operation or law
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
- **AC-1.** §28 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted row is open in `tr` and the four bounds under the two
    premises. AC-0 shows whether `Refl` refuses it; if the row computes on
    this base, AC-0 rules the row set.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims absorption for a non-nested pair: `[1, 6)` inside `[3, 9)` on a
    closed trace holding events at 1, 4 and 7. Absorption there would keep
    the event at 1, which the outer window drops. Closed controls show
    both sides on that trace.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond the two bound orders.
- The proof needs a new public export outside EventTrace.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §27 operation or law type.

Checks: 4 fired. I read `trace_window_window`, `trace_window_commute`,
the Nat.Order max and min laws and the split premise form on
`5c3b8cf0d`. 3 fired. I listed EventTrace's window laws and spec 69's
window sections and found no nesting collapse. 8 fired. The non-nested
twin keeps an event the outer window drops, so it separates the law from
one that drops the premise.
