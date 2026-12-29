---
id: APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG
title: "kv_service cannot be restarted once its log has a thousand records, and it does not build natively"
status: active
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [CAT-COLLECTIONS-BALANCED-MAP]
blocks: [APP-KV-SERVICE-RUNS-NATIVELY]
github: null
origin: "foundation-implementer 2026-12-29, evt_znng9xth2n3n, while measuring CAT-COLLECTIONS-BALANCED-MAP. docs/program/06-catalog-campaign.md, practical program. Steward-framed 2026-12-29. L3."
---

# A service that starts again

## Objective

`kv_service` starts under `ken run` from a log of 4,000 records in a few minutes, and
its start grows in step with the log. The guarantees G1 to G4 and their proofs stand.
The native build is `APP-KV-SERVICE-RUNS-NATIVELY`.

## Fixed inputs (compiler of UNION-48, a loaded machine)

- **The service, `ken run`:** neither 1,000 different keys nor 4,000 records of one
  key reach `serving` in 420 s. An empty log takes 63 s, nearly all of it the check.
- **Recovery is one part:** frames and checksums of 1,000 records take 39 to 92 s
  before any table is touched. The table is the other part;
  `CAT-COLLECTIONS-BALANCED-MAP` repairs it.
- **Native, a cut with the same code:** recovery of 2,000 records ends with exit 1
  and no message at 5.7 GB. Reading a log of 72,000 octets ends in a segmentation
  fault with a stack of 8 MB, and passes with 1 GB.
- **Native, the service:** `E0074`, "target closure is missing required
  nested_lifted_ih_use metadata for decl:native-program::main".
- **The text of a log is a `Wire`**, a list of octets that are themselves made of
  bits. This is a likely reason for the time and the memory; it is not measured.
- **The check of the program:** 17 of the 39 s that a start with an empty log spends
  on loading go to one proof, `json_fields_ok`.
- **Measured in AC-0** (`evt_6xsd0rf78wrt9`): the checksum is nine tenths of recovery
  (9.4 of 10.9 s for 250 records). Then comes the comparison of keys in the table.
  A match arm costs `ken run` time for each field:
  `RT-INTERP-MATCH-ARM-BINDS-ITS-FIELDS-AT-ONCE`.
- Logs and the cut: `/workspaces/ken/tmp/fi-map-ev/` (`gen.py`, `mkprobe.py`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** For 250, 500 and 1,000 records: how much of
  recovery is the reading, the frames, the checksum and the decoding of the values.
  Then the form: whether the checked text of a log stays a list of octets, or the
  program works on `Bytes` with a proved relation to the list that the guarantees
  speak of. What `E0074` misses in `main`, and whether the program or the compiler
  is wrong.
- **AC-1.** Recovery and replay of 1,000 records take less than a minute of processor
  time, with ascending and with shuffled keys. From 1,000 to 4,000 records the work
  grows by a factor of five at most: the octets that the table compares, and no part
  walks the whole log for each record or window. The handoff states the times.
- **AC-2.** The parts land one by one: the load time of `json_fields_ok` (a quarter of
  today's at most), the checksum, `recover` without the function that it passes on
  (AC-0: `evt_18s9rekn5ajp0`). The ordered table stays the store.
- **AC-3.** The guarantees and their proofs, without a new `Axiom`. A log whose last
  record is cut off, and one with a wrong checksum, are treated as today.
- **AC-4.** Mutations, each red: the checksum is not looked at; a cut record is
  taken. CI is green.

## Stop

- The proofs of G1 to G4 would have to be weakened.
- The parts need more than this ring's files: then the compiler part becomes its own
  package, and this one goes on with the rest.

Checks: 4 fired: `Wire` and the recovery were read in `kv_service.ken`. 6 fired: the
native figures are for a cut, and the frame says so.
