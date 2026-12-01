---
id: SPEC-TIME-MERGE-ALL-SORTED-SORT-CONCAT
title: "Spec 69 §26 proves that merging two sorted traces is sorting their append, and §23 that merging time-ordered batches is sorting their concatenation, but no law covers merging arbitrary batches each sorted first, so a client that sorts per-source event batches before merging them must re-derive that the result is the sort of all events. Rule from a checked D0 at zero trust that merging the sorted batches equals sorting their concatenation, for every list of traces, and give a seed whose refused twin drops the per-batch sort"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Time follows Numerical in the L3 layer rotation (docs/program/06-catalog-campaign.md). §26 gave the two-trace sorted merge law; this is its batch form, as §23 is §22's. Steward-filed per COORDINATION section 2."
---

# Merging sorted batches is sorting their concatenation

## Objective

`Data.Time.EventTrace` exports a public checked law. For every
`p : Type` and `traces : List (List (Event p))`, it states

`Equal (List (Event p)) (trace_merge_all p (map (List (Event p))
(List (Event p)) (sort (Event p) (event_before p)) traces)) (sort (Event
p) (event_before p) (list_concat (Event p) traces))`.

It holds at zero trust with no ordering premise, and spec 69 states it
by its public type.

## Settled inputs (main `0a9a3b6eb`; anchors re-checked at release)

- **The parts exist.** In `EventTrace.ken.md`:
  - `trace_merge_all` is a right fold of `trace_merge` (`:136`);
  - §23's `trace_merge_all_ordered_sort` (`:3983`) needs every batch
    time-ordered;
  - §26's `trace_merge_sorted_sort` (`:4107`) has no premise.
- **Imports.** `map`, `sort` and `list_concat` are already imported
  from `Data.Collections.Derived` (`:77`).
- **Why no premise is needed.** The `Cons` arm is §26 applied to the
  head batch and the inductive hypothesis, so AC-0 checks that route
  first.
- **Spec and tests.**
  - Spec 69 ends at §26 (`69-time-and-events.md:1999`, file end
    `:2045`). Its last paragraph gives thirty-eight public theorems and
    nine public functions, so the new section is §27.
  - The seed goes in `conformance/stdlib/time-and-events/`, beside
    `seed-trace-merge-sorted-sort.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_time_merge_sorted_sort.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 69 §27, the catalog law with any private helper, a seed, the
package test rows and the status lines. No §1 to §26 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the name, the binder order and the placement in the §2 fence;
  - the closing terms, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any
    exact export roster and count-bearing sentence.
- **AC-1.** §27 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation
  alone.
  - Its accepted row is open in the batches. AC-0 shows that the row's
    closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the same without the per-batch sort. On the one batch
    `[e@2, e@1]`, merging gives `[e@2, e@1]` while sorting gives
    `[e@1, e@2]`, so it must refuse. Closed controls show both results
    and a two-batch case with a timestamp tie across batches.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside EventTrace; report it
  rather than widening Derived.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §26 operation or law type.

Checks: 4 fired. I read `trace_merge_all`, §23's and §26's laws and the
Derived import list on `0a9a3b6eb`; the fold is right-nested and §26 has
no premise. 3 fired. I listed EventTrace's public merge-all laws and
found none without an ordering premise. 8 fired. Dropping the per-batch
sort leaves an unsorted single batch unchanged, so the twin's closed row
separates the two at `[e@2, e@1]`.
