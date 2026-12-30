---
id: RT-NATIVE-LOOP-RELEASE-WALKS-ALL-IT-KEEPS
title: "A native loop that builds a long list and drops a small buffer each round takes 13 times as long for four times the data, and every program pays for its memory limit at the start"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT]
blocks: [APP-KV-SERVICE-RUNS-NATIVELY]
github: null
origin: "foundation-implementer 2026-12-30, evt_3gg3dvm82792a sections 1 and 2, AC-0 of APP-KV-SERVICE-RUNS-NATIVELY. Steward-framed the same day. L3."
---

# Memory work in proportion to what a loop uses

## Objective

A native loop that reads a file window by window and keeps what it read takes time
in proportion to the file. A program with a high memory limit starts as fast, and as
small, as one with a low limit.

## Fixed inputs (base `91d11e502`, processor time on a busy machine)

- **The release.** `ken_activation_v1_loop_head` releases as soon as any one of its
  eight counts has grown by what that same count kept, 256 at least (`next_trigger`,
  `crates/ken-runtime-support/src/loop_release.rs`). The octets of a window are
  dropped, so their count keeps 0, and a window of 2,048 octets starts a release each
  time. The release then walks everything the loop keeps.

| `read_log` and the join | 4,000 records | 16,000 | factor |
|---|---|---|---|
| today | 0.26 s | 3.37 s | 13 |
| a count must also grow by as many bytes as the last release kept in all tables | 0.06 s | 0.26 s | 4.4 |

- **The older conversion** in pieces of 256 octets: 8,000 records take 6.8 s, and
  0.16 s with that change. The peak goes from 132 to 136 MiB.
- **The tables.** `BoundaryRegion::reserve` (`boundary_value.rs`) writes them full of
  zeros at the start. With a limit of 4,194,304 nodes a program needs 1,926 MiB and
  0.75 s before it does anything; with zeroed pages from the allocator 6 MiB and 3
  ms.
- Programs, patch (`proto1.patch`) and README: `/workspaces/ken/tmp/fi-kvn-ev/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect).** Questions 1 and 2 of `evt_3gg3dvm82792a`: the rule of the
  trigger, and tables from zeroed pages.
- **AC-1.** A row on growth: four times the records take at most five times the work,
  for a loop that keeps a list and drops a window each round. It counts something
  that does not depend on the clock, for example what the releases visited.
- **AC-2.** What the loop keeps at its peak grows by at most a tenth for the programs
  that the landed rows of `loop_release` measure. A loop that keeps nothing still
  runs in constant memory.
- **AC-3.** A program with 4,194,304 nodes as its limit, which uses few, stays below
  32 MiB at its peak. A refused reservation is reported as today.
- **AC-4.** Mutations: the old trigger turns AC-1 red; the written tables turn AC-3
  red. CI is green.

The two repairs are two commits, so that one can land without the other.

## Stop

- A landed row on memory of a loop is red with every rule that makes AC-1 green.

Checks: 9 fired: the implementer changed the trigger and the tables one at a time. 7
fired: the change of the trigger was run on both conversions.
