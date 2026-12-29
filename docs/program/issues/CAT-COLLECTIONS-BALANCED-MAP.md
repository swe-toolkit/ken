---
id: CAT-COLLECTIONS-BALANCED-MAP
title: "No Ken program can keep a keyed table that is fast: Map's operations are private and its tree is unbalanced, so kv_service searches a list for each key"
status: active
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [APP-KV-SERVICE-DURABLE]
blocks: [APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG]
github: null
origin: "docs/program/06-catalog-campaign.md, the roadmap's row 'balanced ordered map'; operator 2026-12-06 (practical catalog). Steward-framed 2026-12-28. L3."
---

# A keyed table that stays fast

## Objective

A program imports one package and keeps a table by key: insert, look up, remove and
list in order. Each of the first three looks at a number of keys that grows with the
logarithm of the table, whatever the order of the inserts. `kv_service` uses it.

## Fixed inputs

- **What exists.** `Data.Collections.Map` has the operations and their laws for an
  unbalanced search tree. Its public names are `Tree`, `size`, `dom`,
  `reachable_within` and `reachable_plus`; `insert`, `lookup` and the constructors
  are private (section 7 of the package). No catalog package or example uses it as
  a table.
- **The client.** `examples/kv_service/kv_service.ken` keeps `Store`, a list of
  entries. `find_key` and `set_key` walk it from the front, and `replay` does so once
  for each record of the log. The page names both as limits.
- **Sorted keys are ordinary** (dates, counters), and they turn an unbalanced tree
  into a list.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled** (`evt_7f4dbgn9657ev`): a new package,
  `Data.Collections.OrderedTable`, balanced by height with a mark at each node. Its
  type names its comparator and carries the evidence, so no law has a premise on the
  table. Public: `empty`, `insert`, `lookup`, `delete`, `to_list`, `size`, `depth`.
- **AC-1.** Seven laws, proved, without `Axiom`: `lookup` after `insert` and after
  `delete`, at that key and at every other; `to_list` is strictly ascending; `lookup`
  is the look-up in `to_list`; `2^(half (depth t)) <= size t + 1`.
- **AC-1a.** A replay of 1,000 records with ascending keys gives a store with `depth`
  of at most 19.
- **AC-2.** `kv_service` keeps its table in the package. Its guarantees G1 to G4 and
  its proofs stand, and the page no longer names the walk as a limit.
- **AC-3.** The replay of a log cut at 250, 500 and 1,000 keys, before and after, in
  the handoff. `kv_service` itself does not reach its start from a log of 1,000
  records, for other reasons: `APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG`.
- **AC-4.** Mutations, each red: a rotation that loses a subtree; a removal that
  leaves the key; the balance step left out (the depth law turns red). CI is green.

## Stop

- The measurement shows that 16,000 keys start in less than one second in both lanes
  today: then no program needs this yet.
- The proofs need a new axiom or a change to the kernel.

Checks: 3 fired: `catalog/` and `examples/` were searched for users of
`Data.Collections.Map`; none keeps a table in it. 4 fired: that its operations are
private was read in the package.
