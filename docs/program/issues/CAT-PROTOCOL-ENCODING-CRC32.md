---
id: CAT-PROTOCOL-ENCODING-CRC32
title: "Spec 73 §3 now specifies reflected IEEE CRC-32 over List Octet with a streaming law, but no catalog package implements it, so the kv_service record log still has no checksum that detects a damaged record. Deliver Protocol.Encoding.Crc32 with its two laws proved at exact inherited trust and the four seed rows running in the interpreter"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-BINARY-CRC32]
blocks: []
github: null
origin: "Catalog child of SPEC-DATA-BINARY-CRC32 (Spec child landed a0d2ca1f0, PR #5798). L3 roadmap (docs/program/06-catalog-campaign.md: CRC-32 for the kv_service log). Steward-framed per COORDINATION section 2."
---

# Protocol.Encoding.Crc32

## Objective

A catalog reader imports `Protocol.Encoding.Crc32` and computes the
standard CRC-32 of a `List Octet`, in one shot or across chunks, with
the streaming laws proved and no new trust.

## Settled inputs (main `a0d2ca1f0`; anchors perishable)

- **Contract:** `spec/50-stdlib/73-protocol-encoding.md` §3: the 32-Bool
  `Crc32` record with `MkCrc32` exported; `crc32_init`, `crc32_update`,
  `crc32_final`, `crc32`, `crc32_octets` (four octets, little-endian),
  `crc32_value` (nonnegative `Int`); theorems `crc32_update_append` and
  `crc32_append`. The bit and octet steps are private.
- **Seed:** `conformance/stdlib/protocol-encoding/seed-crc32.md`, four
  rows: empty input, ASCII `123456789` to `0xCBF43926`, one-bit change,
  two chunks agree with one shot.
- **Design reference:** the Architect's checked D0,
  `d0/SPEC-DATA-BINARY-CRC32/` at `fae84f783` (rc 0, no axiom, landed
  imports only), proves the streaming law over this register.
- **Trust test shape:** JsonText's
  `completion_laws_check_at_exact_inherited_trust`
  (`crates/ken-elaborator/tests/cat_serialization_json_text.rs:214`).
- **Package registration shape:** the BOUNDED-DECODE child `5345bfaec`
  (`crates/ken-elaborator/src/modules.rs`,
  `scripts/ci-catalog-unit-scope.py`).

## Deliverable

`catalog/packages/Protocol/Encoding/Crc32.ken.md` implementing §3 as
specified, its registration, and one test file
`crates/ken-elaborator/tests/cat_protocol_encoding_crc32.rs`.

## Acceptance

1. **Exact trust.** The package loads and the trusted `GlobalId` set
   before and after is identical, compared as sets, as in the JsonText
   test. Both laws are owned by the package and reach no forbidden
   identity. No `Axiom`, postulate, primitive or hole.
2. **Seed rows in the interpreter.** One test per seed row, each
   evaluating the named expression through `crc32_value` and
   `crc32_octets` with the seed's expected values. Record each row's
   time; the ASCII check value must finish within the conformance
   timeout.
3. **Mutation.** Changing the reflected polynomial by one bit reddens
   the ASCII check row. Dropping `crc32_final`'s complement reddens the
   empty-input row.
4. **No regression.** `Data.Binary.Checksum` and every existing catalog
   row are unchanged; green in CI.

## Stop conditions

- The laws need a new primitive, a kernel or surface change, or a
  trusted fact: stop (TCB growth goes to the operator).
- The ASCII check value exceeds the conformance timeout on the
  interpreter: stop and report the measured time.
- A §3 signature cannot be implemented as written: stop for the Spec
  enclave; do not change the export surface.

Checks: 4 fired: §3 signatures, the seed's four rows and the D0 files
read at a0d2ca1f0 and fae84f783; the trust test exists at
cat_serialization_json_text.rs:214. 3 fired: the only consumer named
is the kv_service record log, a later L3b slice; no existing package
imports Crc32.
