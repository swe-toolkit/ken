---
id: SPEC-TIME-WINDOW-SPLIT-LENGTH
title: "Spec 69 splits a window into two adjacent windows as a list only for a time-ordered trace, and bounds a window's length by the trace's, but no law counts a split window on an unordered trace. Rule from a checked D0 at zero trust that, for lo ≤ mid ≤ hi, the window [lo, hi) of any trace has as many events as [lo, mid) and [mid, hi) together, and give a seed whose refused twin drops mid ≤ hi"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: [SPEC-TIME-WINDOW-NESTED-ABSORB]
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Time follows Numerical in the L3 layer rotation (docs/program/06-catalog-campaign.md). trace_window_split needs time_ordered; the count of a split window does not. Steward-filed per COORDINATION section 2."
---

# A split window keeps its event count on any trace

## Objective

`Data.Time.EventTrace` exports a public checked law. For every `p`, `lo`,
`mid`, `hi : Nat` and `tr : List (Event p)` with `lo ≤ mid` and
`mid ≤ hi`:

`length (trace_window p lo hi tr) = length (trace_window p lo mid tr) +
length (trace_window p mid hi tr)`

It needs no `time_ordered` premise. It holds at zero trust, and spec 69
states it by its public type.

## Settled inputs (main `6674ea6de`, plus routed `af1b9d72f`)

- **The list split needs order.** `trace_window_split`
  (`EventTrace.ken.md:348`) equates the window with an append of the two
  sub-windows only under `time_ordered p tr`. On an unordered trace the
  append can reorder events, so the list law fails, but the count still
  adds.
- **The parts.** `trace_window` is `filter` over `event_in_window`, which
  is `lo ≤ t` and `t < hi` (`:125`, `:128`). `length` is
  `Data/Collections/List.ken.md:26`. `trace_window_length_bound` (`:479`)
  is the only length law on windows. Whether the proof is one induction on
  `tr` with a Nat case split at `mid`, and which helpers stay private, is
  the AC-0 call.
- **Spec and tests.**
  - On main, spec 69 ends at §27 (`69-time-and-events.md:2047`). The
    routed SPEC-TIME-WINDOW-NESTED-ABSORB adds §28 and one theorem, so this
    is §29. The roster after §28 is nine public functions and forty public
    theorems.
  - The seed goes in `conformance/stdlib/time-and-events/`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_time_window_split.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 69 §29, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §28 operation or law type moves,
and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development, with
  rc 0, no `Axiom`, and `trusted_base()` unchanged as an identity set. It
  rules:
  - the law's name, binder order, premise form and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    public law count and every count-bearing sentence.
- **AC-1.** §29 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `p`, the bounds and `tr`. AC-0 shows
    whether `Refl` refuses it.
  - An unordered closed control, events at times 4 then 1 with `lo = 0`,
    `mid = 2`, `hi = 6`, shows both counts equal to two, while the list
    append differs from the window. That shows the law is not
    `trace_window_split` restated.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the count for `mid > hi`: one event at time 4 with `lo = 0`,
    `mid = 5`, `hi = 3` gives zero against one.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a `time_ordered` premise, or a kernel or
  surface change.
- The proof needs a new public export outside EventTrace.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §28 operation or law type.

Checks: 4 fired. I read `trace_window`, `event_in_window`,
`trace_window_split`, `trace_window_length_bound` and `length` on
`6674ea6de`; the law's type uses only public names. 3 fired. I listed
EventTrace's public exports; no length law splits a window. 8 fired. The
twin keeps the form and breaks only `mid ≤ hi` (zero against one); the
unordered control separates this law from the list split.
