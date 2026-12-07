---
id: SPEC-TIME-TRACE-SHIFT-MERGE
title: "Spec 69 proves that shifting a trace shifts its windows, but states no law relating shift to merge: a client that rebases two traces onto a later clock and merges them has no law that this equals shifting their merge. Rule from a checked D0 at zero trust that trace_shift distributes over trace_merge for every pair of traces, and give a seed whose refused twin shifts only one side"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Time follows Linear algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). EventTrace's only shift law is trace_window_shift (spec 69 section 30). Steward-filed per COORDINATION section 2."
---

# Shifting commutes with merging

## Objective

`Data.Time.EventTrace` exports a public checked law. For every `p`, `k`,
`xs` and `ys : List (Event p)`,

`Equal (List (Event p)) (trace_shift p k (trace_merge p xs ys))
(trace_merge p (trace_shift p k xs) (trace_shift p k ys))`.

It holds at zero trust with no premise, for unordered traces and ties as
well as ordered ones, and spec 69 states it by its public type.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- **The operations.** `trace_merge` (`EventTrace.ken.md:136`) recurses on
  `xs` through private `trace_merge_into` (`:574`), which takes the
  recursive call as a function argument `rest` and decides each step by
  `event_before`, a `leq_nat` on times. `trace_shift` (`:156`) is `map`
  of `event_shift`, which adds `k` to the time.
- **The comparison law exists.** Nat Order's public
  `leq_nat_add_right_equiv` (used at `Order.ken.md:983`) cancels a shared
  right summand, and EventTrace already imports it (`:79`) for
  `trace_window_shift` (`:5052`).
- **No shift law on merge.** EventTrace's only shift law is
  `trace_window_shift`. Whether the proof needs a lemma generalized over
  `rest`, and where each helper lives, are AC-0 calls.
- **Spec and tests.**
  - Spec 69 ends at §30 (`69-time-and-events.md:2240`, file end
    `:2327`), so the new section is §31.
  - The seed goes in `conformance/stdlib/time-and-events/`. The test
    pattern is `crates/ken-elaborator/tests/cat_time_trace_shift_window.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 69 §31, the catalog law with any private helpers, a seed, the
package test rows and the status lines. No §1 to §30 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the proof route and helpers, and where each lives;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law counts and every count-bearing sentence.
- **AC-1.** §31 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `k`, `xs` and `ys`. AC-0 shows whether
    `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    shifts only `xs`. On `xs = [0]`, `ys = [1]` and `k = 2`, the shifted
    merge is `[2, 3]` and the one-sided merge is `[1, 2]`. Closed controls
    show both lists, `k = 0` where the two agree, and a tie (`xs = [1]`,
    `ys = [1]`, distinct payloads) where the left event stays first.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside EventTrace and Nat Order.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §30 operation or law type.

Checks: 4 fired. I read `trace_merge`, `trace_merge_into`, `event_shift`,
`trace_shift`, `trace_window_shift` and EventTrace's Order import on
`ff6f0a4ba`. 3 fired. I listed EventTrace's public laws and spec 69's
sections and found no shift law on merge. 8 fired. The twin keeps the
same lists and drops the shift on `ys`; the `[0]`/`[1]` pair separates the
two sides, and `k = 0` shows the one-sided form is not always false.
