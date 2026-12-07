---
id: SPEC-TIME-TRACE-SHIFT-WINDOW
title: "EventTrace windows, merges and sorts are proved, but no operation moves a trace in time, so a client that re-bases a trace to a new origin has no law that its windows move with it. Add a public trace_shift that adds k to every event time, and a checked law that the window [lo + k, hi + k) of a shifted trace is the shifted window [lo, hi); give a seed whose refused twin windows the shifted trace at the unshifted bounds"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Time follows Numerical in the L3 layer rotation (docs/program/06-catalog-campaign.md). EventTrace has no time-translation operation or law. Steward-filed per COORDINATION section 2."
---

# Shifting a trace shifts its windows

## Objective

`Data.Time.EventTrace` exports `trace_shift p k tr`, which adds `k` to
every event's time and keeps payloads and order, and a public checked
law: for every `p`, `k`, `lo`, `hi` and `tr`,

`Equal (List (Event p)) (trace_window p (add lo k) (add hi k)
(trace_shift p k tr)) (trace_shift p k (trace_window p lo hi tr))`.

It holds at zero trust with no premise, and spec 69 states both by their
public types.

## Settled inputs (main `d5a807141`; anchors re-checked at release)

- **The window.** `trace_window` (`EventTrace.ken.md:131`) is `filter`
  by `event_in_window` (`:128`), `leq_nat lo t` and `lt_nat t hi`;
  `Event` (`:106`) exports `MkEvent`.
- **Order parts.** Nat Order exports `leq_nat_add_mono`,
  `add_cancel_r for compare` and the `lt_nat` add laws. Whether adding
  `k` to both sides preserves `leq_nat` and `lt_nat` exactly is public
  already, or needs a helper, is an AC-0 call.
- **Spec and tests.** Spec 69 ends at §29 (`69-time-and-events.md:2177`,
  file end `:2238`), so the new section is §30. The seed goes in
  `conformance/stdlib/time-and-events/`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 69 §30, the operation and the law with any private helpers, any Nat
Order law AC-0 rules public, a seed, the package test rows and the
status lines. No §1 to §29 operation or law type moves, and there is no
kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the operation's and the law's names, binder order and placement,
    and whether `trace_shift` is `map` over an event shift;
  - the proof route, the helpers, and where each lives;
  - every consumer root and count-bearing sentence across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`.
- **AC-1.** §30 states the operation and the law by public type. CV and
  the Architect review it, with a Decision.
- **AC-2.** The seed's accepted row is open in `k`, `lo`, `hi` and `tr`,
  and must not close by computation; AC-0 shows whether `Refl` refuses
  it. Its refused twin, on a fresh accepted prefix and in the same form,
  windows the shifted trace at `[lo, hi)`. Closed controls on one event
  at time 1, shifted by 2, window `[0, 2)`: the unshifted-bounds window
  is empty, and the shifted window holds the event at time 3. A second
  control with shift 0 shows the twin's claim is sometimes true.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside EventTrace and Nat Order.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §29 operation or law type.
