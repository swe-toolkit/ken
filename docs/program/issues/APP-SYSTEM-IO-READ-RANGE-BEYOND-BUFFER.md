---
id: APP-SYSTEM-IO-READ-RANGE-BEYOND-BUFFER
title: "readRange stops with ReadRangeShort on any range longer than its buffer, so kv_service sized its startup buffer to the whole log and cannot restart once the log exceeds the 1 MiB host buffer cap. Make readRange complete a range of any length through a fixed buffer, and give kv_service a fixed startup buffer"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-SYSTEM-IO-POSITIONED-READ-LOOP]
blocks: []
github: null
origin: "Adversary finding evt_dk8z272c9gsd on READ-LOOP 5ef0758a1 (regression). Steward-framed, 2026-12-11. Takes priority over APP-SYSTEM-IO-WRITE-BYTES-AT on L3b."
---

# readRange completes a range longer than its buffer

## Objective

`readRange` reads a range of any length to completion through a buffer of
fixed capacity. kv_service restarts with a log larger than the host's
per-buffer cap and replays every acknowledged record.

## Settled inputs

- **The regression.** `log_buffer_capacity`
  (examples/kv_service/kv_service.ken:583) sizes the startup buffer to the
  whole log, with 2048 as the floor. The host refuses a buffer above
  `per_buffer_max_capacity`, which is 1 MiB
  (crates/ken-host/src/effect_v1.rs:1467). `insert_buffer` then returns
  BufferLimit and startup exits with code 2. `commit` bounds each record
  but not the log, so the service keeps acknowledging the PUTs that take
  the log past 1 MiB. Before READ-LOOP, startup read through a fixed
  2048-octet buffer, so the log size did not matter.
- **The root cause is in the package.** The `readRange` bound is the first
  response's `transfer_count_remaining`, which is measured against the
  clamped request (Capability/System/IO.ken.md, "Reading a range";
  effect_v1.rs:4531). So any range longer than the buffer ends with
  `ReadRangeShort` after the first full buffer. The package text tells the
  client to "size the buffer to the range", which the host cap makes
  impossible above 1 MiB.
- **The Adversary's repro.** A 549-record log of 1,050,127 octets exits 2
  at 199 s with no output. The pre-change binary keeps replaying the same
  log. The probe logs are in the Adversary's scratchpad, and the candidate's
  own GAP line in cat_kv_service_memory.rs names this case.

## Acceptance

- **AC-0 (Architect).** Rule the bound that lets the loop cross buffer
  windows. The bound must come from the range length and the buffer
  capacity, or from another delivered quantity, and not from the first
  clamped remainder. Rule how the package text and
  `read_range_fuel_sufficient` change.
- **AC-1.** A `readRange` row over a range several times the buffer's
  capacity returns `ReadRangeComplete` with every octet visited once, in
  order.
- **AC-2.** kv_service uses a fixed startup buffer that does not depend on
  the log size. A row with a log spanning at least three buffer windows
  replays every acknowledged version. Choose a log size that keeps the row
  inside the CI time budget.
- **AC-3.** Mutation: restore the first-remainder bound. The AC-1 row must
  return `ReadRangeShort`, and a restore must turn it green.
- **AC-4.** CI is green.

## Stop conditions

- The bound needs a change to the host effect interface or to the kernel.
- A row that is already passing changes its visible result, other than
  `ReadRangeShort` turning into `ReadRangeComplete`.

Checks: 4 fired: `log_buffer_capacity` exists at kv_service.ken:583 on
main 5ef0758a1, the 1 MiB cap at effect_v1.rs:1467, and the "size the
buffer to the range" text in IO.ken.md "Reading a range". 6 fired: the
population is logs larger than one buffer window, and AC-2 measures one
three windows long rather than the 2.4 KiB log the candidate measured.
8 fired: AC-1 and AC-2 name completion and replay, which the failing
configuration does not produce. The drop-final-chunk proxy is not used.
