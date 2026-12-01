---
id: CI-LONG-POLE-TESTS
title: "Full CI takes 55 to 65 minutes because a few single tests run 10 to 36 minutes each and a shard cannot finish before its longest test, while shards run four tests at a time with memory to spare. Every candidate waits for Full CI, and the publisher waits for the last run's duration. Bring every test under 10 minutes on a CI runner and Full CI under 35 minutes, with the same tests and assertions"
status: active
owner: verify
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-01: 'go ahead, frame the CI concurrency WP.' Steward measurement of full-CI run 46624408950 (the PX12-NONBLOCKING Inc B candidate): the wall time is set by single long tests, not by concurrency or memory. Steward-filed per COORDINATION section 2."
---

# No single test sets the CI wall time

## Objective

Full CI on a candidate finishes in under 35 minutes because no single
test runs longer than 10 minutes on a CI runner. The selected test set,
every case and every assertion stay as they are.

## Settled inputs (run `46624408950`, main `1b9e29428`)

- **No queueing and no concurrency or memory limit.** All 26 jobs start
  within 20 s of the run. Each test shard spends 5 to 6 minutes building
  and then runs nextest. Shard 2 ran 12,809 test-seconds in 3,221 s of
  wall time, about four tests at once on the 4-vCPU public runner. Its
  peak memory was 4.2 GiB of 16 GiB, during the build.
- **Shard nextest wall times:** 2,454 s, 3,221 s, 1,837 s, 2,323 s,
  1,609 s, 2,633 s and 1,889 s for shards 1 to 7.
- **The long poles (seconds on that run):**
  - The catalog-evidence family. In
    `crates/ken-elaborator/src/r_layer_tests/lang_mod_catalog_evidence_frontier.rs`,
    `population_pin_rejects_omission_replacement_and_duplicate` (`:1502`)
    took 2,147 and `catalog_evidence_frontier_is_closed_and_honest`
    (`:892`) took 1,481. In
    `crates/ken-elaborator/tests/lang_mod_strict_resolution_d0.rs`,
    `catalog_ambient_passthrough_migration_census` (`:277`) took 1,105.
    `.config/nextest.toml` records the population pin at 300 to 440 s
    and the census at 1,375 s on an earlier run, so the family grows
    with the catalog.
  - The native network and readiness rows in `crates/ken-cli/tests/`:
    - `px12_readiness_wait.rs:507`, `readiness_programs_refuse_native_by_typed_cause_but_streams_still_run`, 1,052;
    - `px11_datagram_socket.rs`: the ipv4 exchange (`:140`) 1,011, the
      truncation row 1,006, the unix exchange 763, the ipv6 exchange 625
      and the released-sender row 456;
    - `px11_socket_options.rs`: `px11_option_reusable_listener_modes_agree_on_both_lanes` (`:602`) 985,
      and the unix-refusal row 535;
    - `rt_native_invocation_arena_cost.rs`'s `ac1_first_chain_level_write_d1_and_controls` 678.
  - Whole-catalog rows:
    - `cat_priority_queue_acceptance.rs:3210`, `bounded_4216_traces_match_independent_literal_multisets`, 796;
    - `kenfmt_b3_layout.rs:354` 678;
    - `kenfmt_b4_splicing`'s whole-corpus row 607;
    - `cat_graphs_dependency`'s `cycle_return_walk_tri` 582.
- **The publisher waits for the last successful Full CI run's duration
  plus 10%** (`scripts/scripted-pr-automerge.sh:20`). A shorter run
  shortens every later wait with no publisher change.
- **The job cap stays.** The operator's 20-concurrent-job limit
  (2026-09-27; `CI-UNDER-TWENTY-MINUTES` AC-2a) holds. This WP adds no
  CI job.

## Scope

The listed tests, their shared fixtures and helpers, and
`.config/nextest.toml` priorities. A long test may be split into several
tests, made to share one expensive load, or have a repeated rebuild
removed. Duration-balanced sharding picks up the new tests by itself.

## Acceptance

- **AC-0 (D0, then Architect, before code).** Profile each family on the
  base: where a long test spends its time, for example a whole-catalog
  load or elaboration repeated per mutation or case, a native build
  repeated per row, or a timeout wait. The Architect then rules one fix
  per family and the order. The work may land in increments, one family
  each.
- **AC-1, nothing weakens.** Every restructured test keeps its cases,
  assertions and outcomes. A population or census pin still covers the
  whole population: deleting one member, or one catalog package, from
  its input still reddens it. Mutate, observe the red, and restore
  byte-identically.
- **AC-2, the wall time drops.** On the increment's own Full CI run, no
  touched test exceeds 600 s. After the last increment, two consecutive
  Full CI candidate runs finish in under 35 minutes, and the
  verify-realized-shard-union job is green on both.
- **AC-3.** Targeted local runs only, through `scripts/ken-cargo`; Full
  CI is the gate.

## Stop conditions

- A fix would mark a test ignored, drop a case or assertion, narrow a
  population, or move a row out of Full CI.
- A fix needs a product change in `crates/` beyond test code and test
  helpers. Report it with the measurement.
- A fix adds a CI job or raises concurrency above the cap.

Checks: 6 fired. The concurrency claim is measured from the sum of
per-test seconds over the shard's wall time, not from the count of
tests. 8 fired. AC-1's member-deletion mutation separates a sped-up pin
from one that no longer sees the whole population.
