---
id: CAT-PROTOCOL-ENCODING-RECORD-LOG
title: "Spec 73 §4 specifies a checksummed record log with prefix recovery and two completion laws, but no catalog package implements it, so kv_service still cannot persist its state. Deliver Protocol.Encoding.RecordLog with both laws proved at exact inherited trust and the seven seed rows running in the interpreter"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-PROTOCOL-RECORD-LOG]
blocks: []
github: null
origin: "Catalog child of SPEC-PROTOCOL-RECORD-LOG (Spec+seed routed 5ef785f36, Decision dec_1k23hh7tyq7gb). L3 roadmap (docs/program/06-catalog-campaign.md: record log for kv_service). Steward-framed per COORDINATION section 2."
---

# Protocol.Encoding.RecordLog

The Steward kicks the Foundation ring once both this frame and
SPEC-PROTOCOL-RECORD-LOG are on main.

## Objective

A catalog reader imports `Protocol.Encoding.RecordLog`, encodes a list
of payloads into one octet log, and recovers the longest valid prefix
from a log whose tail was torn, with both recovery laws proved and no
new trust.

## Settled inputs (Spec candidate `5ef785f36`; anchors perishable)

- **Contract:** `spec/50-stdlib/73-protocol-encoding.md` §4. `Recovery`
  with `Recovered records valid` exported; `encode_record`,
  `encode_log`, `append_record`, `recover`; theorems
  `recover_encode_log` and `recover_torn_tail` (§4.3). Layout:
  `encode_record p = frame (crc32_octets (crc32 p) ++ p)`; the CRC
  covers `p` only.
- **Providers (landed):** `Protocol.Encoding.Frame` (§2, `b11b23dee`,
  `5345bfaec`) and `Protocol.Encoding.Crc32` (§3, `224001eef`).
- **Seed:** `conformance/stdlib/protocol-encoding/seed-record-log.md`,
  seven rows: three-record round trip with exact layout, every strict
  cut of the third record (cuts 0 to 13, offset 19), one payload bit
  flipped in record two, empty log, append without validation,
  malformed frame stops, short checksum body stops.
- **Design reference:** Architect AC-0 `evt_5qn2hfz4tfbmr` checked both
  laws in scratch on `d11f18aa9` (`ken check` rc 0, landed providers
  only). Its self-comparison mutation reddened only a private lemma.
- **Shapes to copy:** the CRC32 child, `224001eef`: package
  registration (`crates/ken-elaborator/src/modules.rs`,
  `scripts/ci-catalog-unit-scope.py`) and the exact-trust test in
  `crates/ken-elaborator/tests/cat_protocol_encoding_crc32.rs`.

## Deliverable

`catalog/packages/Protocol/Encoding/RecordLog.ken.md` implementing §4
as specified, its registration, and one test file
`crates/ken-elaborator/tests/cat_protocol_encoding_record_log.rs`.

## Acceptance

1. **Exact trust.** The package loads and the trusted `GlobalId` set
   before and after is identical, compared as sets. Both laws are owned
   by the package and reach no forbidden identity. No `Axiom`,
   postulate, primitive or hole.
2. **Seed rows in the interpreter.** One test per seed row, checking
   both the returned records and the `valid` offset against the seed's
   octets; the round-trip row checks the stored layout against the
   seed's independent bytes. Record each row's time; every row finishes
   within the conformance timeout.
3. **Mutation.** Replacing the checksum comparison in `recover` with a
   self-comparison reddens the bit-flip row (the seed expects
   `Recovered [p1] 5`; the mutant returns three records). Making the CRC
   cover the length prefix reddens the layout row.
4. **No regression.** Frame, Crc32 and every existing catalog row are
   unchanged; green in CI.

## Stop conditions

- A law needs a new primitive, a kernel or surface change, or a
  trusted fact: stop (TCB growth goes to the operator).
- A seed row exceeds the conformance timeout in the interpreter: stop
  and report the timing; do not shrink the row.
- The spec and seed disagree on any octet: stop to the Spec leader.

Checks: 4 fired: both providers are on main (`Frame` at `5345bfaec`,
`Crc32` at `224001eef`) and the contract's operations are written in
the spec's own names. 8 fired: the self-comparison mutant yields three
records where the seed expects one (CV `evt_1hb5cj0ascv1f`), so the
bit-flip row discriminates; the laws alone do not (spec §4.4).
