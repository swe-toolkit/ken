---
id: RT-NATIVE-SYNTHESIZED-AGGREGATE-RECORD-INDEX
title: "The native planner finds each synthesized aggregate's ownership record by scanning the whole table. On the supervisor program that search is the largest single cost of the build. Look the record up by its key"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "runtime-implementer evt_21nqph3c7ftf2: sampling the supervisor native build during the DEAD-CLOSURE respin. Large exit programs take 17 to 40 minutes to build, which slows L1 and times out CI shards. Steward-framed 2026-12-22."
---

# Keyed lookup of synthesized aggregate records

## Objective

A synthesized aggregate's ownership record is found by its key without
scanning the table. Native builds of large programs get faster, and
nothing else about them changes.

## Fixed inputs (main `2b0427c40`)

Sampled supervisor builds
(`/workspaces/ken/tmp/dead-closure-respin-2b0427c40/`, `tip-sampler.jsonl`
and `hot.py`; candidate `a15145d43`, not main):

| phase | samples | in `synthesized_aggregate_record` | in `boundary_closure_environment` |
|---|---|---|---|
| unit bodies (main runs these too) | 37 | 13 | 8 |
| continuation and context bodies | 42 | 25 | not in the leading entries |

In `planning/static_transition/aggregates.rs`, three lookups scan
`aggregate_ownership` for one exact owner, seat, path and role:
`synthesized_aggregate_record` (12044), `boundary_closure_environment`
(4829) and `unit_boundary_environment_occurrence` (12000).

- The table is assigned at two places, `construction.rs` 1523 and 1614.
  Each builds it whole and then validates it.
- `validate_aggregate_producers_are_unique` already refuses two records
  with one producer, so a key names at most one record.
- `AggregateOccurrenceProducer` and every part of its key are `Ord`.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

An index over `aggregate_ownership` keyed on the exact producer, built
where the table is assigned, used by the three lookups above. The
Architect may move where it lives. Unit tests that edit the table
directly must not be able to read a stale index.

Out: other scans of the table (they select by part of a key), and any
other hot spot in the profile.

## Acceptance

- **AC-1, output unchanged.** For one program that reaches each of the
  three lookups, the emitted object is byte-identical on the base and the
  candidate. Every refusal message of the three lookups is unchanged, and
  a missing key still refuses or returns `None` as it does now.
- **AC-2, faster.** The supervisor row of
  `cat_rt_native_closure_argument_plan_ownership`, run alone on the base
  and on the candidate, both built the same way: report both times. The
  candidate takes at least a quarter less.
- **AC-3.** The two construction sites cannot leave a table without its
  matching index. State what enforces it.

## Stop

Hand back if AC-1 finds any difference in the object, or if AC-2 misses
its margin: report the new profile instead of indexing further tables.

`PX12-NATIVE-NONBLOCKING-SOCKET-PARITY` and SPENT-CONT edit the same
file. Whichever lands later rebases.

Checks: 2 fired: grepped every assignment of the table and every scan of
it; three scans use the full key. 8 fired: identical output alone would
pass with the index unused, so AC-2 measures the time. 6 fired: 79
samples, so the shares above are estimates.
