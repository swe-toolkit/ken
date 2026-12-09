---
id: SPEC-PROTOCOL-RECORD-LOG
title: "kv_service has no durable form: the catalog can frame and checksum octets (spec 73 §2, §3) but has no record log that appends checksummed records and, on recovery, keeps the longest valid prefix and drops a torn or corrupted tail. Specify that log over List Octet with its recovery laws"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "L3 roadmap (docs/program/06-catalog-campaign.md, Layered roadmap: Protocol, checksummed record log with torn-tail recovery, for kv_service persistence). Steward-framed as the L3 successor to CAT-PROTOCOL-ENCODING-CRC32."
---

# Checksummed record log with torn-tail recovery

## Objective

A reader can encode a sequence of records as one octet log, append a
record to it, and recover the records from a log whose tail was cut
off or damaged. Recovery returns every record before the first bad
one, and reports where the valid prefix ends so the writer can
truncate there and append again. This is the persistence format
`kv_service` writes. The file I/O belongs to the application; this
WP covers only the pure codec over `List Octet`.

## Settled inputs (main `8dd675f50`; anchors perishable)

- **Framing (landed):** `Protocol.Encoding.Frame`, spec 73 §2.
  - `frame`, `unframe : List Octet → FrameResult` (`FrameValue
    payload rest`, `FrameIncomplete`, `FrameMalformed`);
  - capped `unframe_within`, §2.4;
  - laws `unframe_frame` and `frame_incomplete_prefix`.
- **Checksum (spec landed):** spec 73 §3. It defines `crc32`,
  `crc32_octets` (four octets, little-endian) and the streaming law.
  The catalog package `Protocol.Encoding.Crc32` is routed (`f90297f9f`)
  and is expected on main before the catalog child.
- **Driving client:** `examples/kv_service`, which today holds its
  state in memory (APP-KV-SERVICE-MEMORY).
- **The Architect rules (AC-0):**
  - the record layout, for example `frame (crc32_octets (crc32 p) ++
    p)`, or a checksum that also covers the length prefix;
  - the recovery result type;
  - the package home (Protocol.Encoding beside Frame, per the roadmap);
  - the spec section (73 §4 or a new chapter).
- **The catalog child goes to the Foundation ring (L3)** after this
  Spec child lands. The Ergo slice that persists `kv_service` follows
  that.

## Scope

A spec section with the operations and laws, the CV seed, and one
catalog package. Existing exports and laws do not change. No kernel,
surface or primitive change.

## Acceptance

- **AC-0 (D0, Architect, before the spec text).** A checked development
  on the landed base: rc 0, no `Axiom`, postulate, primitive or hole,
  and landed authored imports only. It proves:
  - **round trip:** recovering an encoded sequence of records returns
    exactly those records and reports the whole log as valid;
  - **torn tail:** for any log `L` of valid records followed by any
    strict prefix of one more encoded record, recovery returns `L`'s
    records and reports `L`'s length as the end of the valid prefix.
- **AC-1.** The spec states the operations by public type: encode a
  record, append, recover. It states the two AC-0 laws, plus the
  property that a single-bit change inside a record's payload ends
  recovery at that record, given CRC-32's detection guarantee. If
  that property needs a fact about CRC-32 that the landed laws do
  not give, the spec states it as a seed row, not as a theorem. The
  CV and the Architect review it, with a Decision.
- **AC-2.** A seed with interpreter rows:
  - a three-record log round-trips;
  - each cut point inside the last record recovers the first two
    records at the same reported end;
  - one flipped payload bit in record two recovers only record one;
  - an empty log recovers nothing, at end 0.

## Stop conditions

- The log needs a new primitive, a kernel or surface change, or a
  trusted fact. Return to the operator (TCB growth).
- The torn-tail law cannot be stated over the landed Frame laws
  without changing them. Stop and report the missing law.

Checks: 4 fired: `frame`, `unframe` and `FrameResult` with its three
constructors are exported by catalog/packages/Protocol/Encoding/Frame.ken.md
at 8dd675f50; spec 73 has §2 (frames) and §3 (CRC-32) and no §4.
3 fired: `examples/kv_service` is the only named consumer; it holds
state in memory today.
