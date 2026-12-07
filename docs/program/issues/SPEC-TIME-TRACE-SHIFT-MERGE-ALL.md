---
id: SPEC-TIME-TRACE-SHIFT-MERGE-ALL
title: "Spec 69 proves that shifting distributes over merging two traces (section 31), but states no law for merging a batch: a client that rebases every trace of a batch onto a later clock and merges them has no law that this equals shifting the batch merge. Rule from a checked D0 at zero trust that trace_shift distributes over trace_merge_all for every list of traces, and give a seed whose refused twin shifts only the first trace"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Time follows Numerical in the L3 rotation (docs/program/06-catalog-campaign.md). EventTrace's shift laws are trace_window_shift (section 30) and trace_shift_merge (section 31). Steward-filed per COORDINATION section 2."
---

# Shifting distributes over merging a batch

## Objective

`Data.Time.EventTrace` exports a public checked law. For every `p`, `k`
and `traces : List (List (Event p))`, shifting `trace_merge_all p traces`
by `k` equals `trace_merge_all` of the list with each trace shifted by
`k`. It holds at zero trust with no premise, and spec 69 states it by
its public type.

## Settled inputs (main `4ec0b27f3`; anchors re-checked at release)

- **The operations.** `trace_merge_all` (`EventTrace.ken.md:143`) folds
  `trace_merge` over the list, Nil to Nil. `trace_shift` (`:157`) is
  `map (Event p) (Event p) (event_shift p k)`.
- **The two-trace law exists.** `trace_shift_merge` (`:5137`, spec 69
  §31) is the step case. Whether the batch law needs anything beyond
  induction on `traces` with it, and how the mapped list is spelled
  (`map` over `List (Event p)` or a private helper), are AC-0 calls.
- **Spec and tests.**
  - Spec 69 ends at §31 (`69-time-and-events.md:2329`, file end
    `:2365`), so the new section is §32.
  - The seed goes in `conformance/stdlib/time-and-events/`. The test
    pattern is `crates/ken-elaborator/tests/cat_time_trace_shift_window.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 69 §32, the catalog law with any private helpers, a seed, the
package test rows and the status lines. No §1 to §31 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules the law's name, binder order, placement
  and exact form; the proof route and any helper; and every consumer
  root, including public law counts and count-bearing sentences.
- **AC-1.** §32 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `k` and `traces`.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    shifts only the first trace. On `traces = [[0], [1]]` and `k = 2`,
    the shifted batch merge is `[2, 3]` and the one-sided merge is
    `[1, 2]`. Closed controls show both lists, `k = 0` where the two
    agree, and the empty batch.
  - AC-0 names the closed terminal (`Proved` or `Refl`) that
    discriminates; refusal rows are grounded in the contract, not in a
    prover incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Catalog-only CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside EventTrace.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §31 operation or law type.
