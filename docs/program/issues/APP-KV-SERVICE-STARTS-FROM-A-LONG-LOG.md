---
id: APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG
title: "kv_service cannot be restarted once its log has a thousand records, and it does not build natively"
status: ready
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [CAT-COLLECTIONS-BALANCED-MAP]
blocks: []
github: null
origin: "foundation-implementer 2026-12-29, evt_znng9xth2n3n, while measuring CAT-COLLECTIONS-BALANCED-MAP. docs/program/06-catalog-campaign.md, practical program. Steward-framed 2026-12-29. L3."
---

# A service that starts again

## Objective

`kv_service` starts from a log of 16,000 records in `ken run` in less than a minute
after its check, and natively in less than two seconds. The guarantees G1 to G4 and
their proofs stand.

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
- Logs and the cut: `/workspaces/ken/tmp/fi-map-ev/` (`gen.py`, `mkprobe.py`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** For 250, 500 and 1,000 records: how much of
  recovery is the reading, the frames, the checksum and the decoding of the values.
  Then the form: whether the checked text of a log stays a list of octets, or the
  program works on `Bytes` with a proved relation to the list that the guarantees
  speak of. What `E0074` misses in `main`, and whether the program or the compiler
  is wrong.
- **AC-1.** The times of the objective, stated for 1,000, 4,000 and 16,000 records
  after `CAT-COLLECTIONS-BALANCED-MAP`. Time from 4,000 to 16,000 grows by a factor
  of five at most. A row counts work, not time.
- **AC-2.** Native reading and recovery of 16,000 records pass with a stack of 8 MB
  and less than 1 GB of memory. The service builds, or a package names what stops it.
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
