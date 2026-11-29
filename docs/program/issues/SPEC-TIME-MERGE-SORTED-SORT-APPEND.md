---
id: SPEC-TIME-MERGE-SORTED-SORT-APPEND
title: "Spec 69 proves that merging two ordered traces is sorting their append (§22, trace_merge_ordered_sort) and that sorting is idempotent (§25), but no law says what merging two sorted raw traces gives: a client that sorts two unordered logs and merges them must rebuild the stable-sort argument itself to know the result is sort of the raw append. Rule from a checked D0 at zero trust that trace_merge (sort xs) (sort ys) is sort (list_append xs ys) for arbitrary xs and ys, and give a seed whose refused twin separates stability from a multiset claim"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Time follows Numerical in the L3 layer rotation (docs/program/06-catalog-campaign.md). The unordered-input form of §22 is absent. Steward-filed per COORDINATION section 2."
---

# Merging sorted traces is sorting their append

## Objective

`Data.Time.EventTrace` exports a public checked law. For every `p`,
`xs` and `ys : List (Event p)`, it states

`Equal (List (Event p)) (trace_merge p (sort (Event p) (event_before p) xs)
(sort (Event p) (event_before p) ys)) (sort (Event p) (event_before p)
(list_append (Event p) xs ys))`,

with no ordering premise. It holds at zero trust, and spec 69 states it by
its public type.

## Settled inputs (main `91b0a7504`; anchors re-checked at release)

- **The first half exists.** `trace_merge_ordered_sort`
  (`EventTrace.ken.md:3885`) gives `trace_merge xs ys = sort (list_append
  xs ys)` for ordered `xs` and `ys`. Derived's sort proofs give each
  `sort` ordered, so it applies to the two sorted operands and yields
  `sort (list_append (sort xs) (sort ys))`.
- **The second half is the work.** That term must equal
  `sort (list_append xs ys)`. It holds because `sort` is stable: equal
  timestamps keep their input order, and every event of `xs` precedes
  every event of `ys` on both sides. AC-0 rules the route: a uniqueness
  argument for stable sorting, an insertion commutation over `insert`, or
  another, and whether any private helper belongs in Derived rather than
  EventTrace.
- **No such law exists.** EventTrace has 37 public theorems. Its sort laws
  are window commutation (§24), idempotence and the ordered fixed point
  (§25), and the ordered merge forms (§§21-23). None takes sorted raw
  operands.
- **Spec and tests.**
  - Spec 69 ends at §25 (`69-time-and-events.md:1948`), and its roster
    sentence is the file's last paragraph, so the new section is §26.
  - The seed directory is `conformance/stdlib/time-and-events/`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_time_merge_ordered_sort.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 69 §26, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §25 operation or law type moves,
and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-TIME-MERGE-ORDERED-SORT-APPEND.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms, and where any helper lives;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §26 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `xs` and `ys`. AC-0 shows that the row's
    closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the result is `sort (list_append ys xs)`. With `xs` one event
    at time 1 with payload `A` and `ys` one event at time 1 with payload
    `B`, the merge keeps `A` first and the swapped sort puts `B` first, so
    the claim must refuse. Closed controls show both lists.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside EventTrace or Derived;
  report it rather than widening Core.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §25 operation or law type.

Checks: 4 fired. I read `trace_merge_ordered_sort` and
`trace_sort_idempotent` on `91b0a7504`; the ordered law covers the sorted
operands, and the gap is the stable-sort step. 3 fired. I listed
EventTrace's 37 public theorems and found no merge over sorted raw
operands. 8 fired. The swapped twin has the same multiset of events, so it
separates a stable-order law from a permutation claim.
