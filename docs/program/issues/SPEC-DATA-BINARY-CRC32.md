---
id: SPEC-DATA-BINARY-CRC32
title: "The kv_service record log has no checksum that detects a torn or corrupted record: the only catalog checksum is tree_mirror's multiply-by-257 fold, which is neither CRC-32 nor interoperable. Deliver CRC-32 (IEEE, reflected) over List Octet with a streaming law and the standard check value"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "L3 roadmap (docs/program/06-catalog-campaign.md, Layered roadmap: CRC-32 for the kv_service log; Capability table: byte framing and checksums). Steward-framed as the L3 successor to SPEC-ENCODING-BOUNDED-DECODE."
---

# CRC-32 for the record log

## Objective

A reader can compute CRC-32 over a record's octets, and resume the
computation across chunks with the same result, so that the `kv_service`
record log can store a checksum per record and reject a damaged one on
recovery. The variant is the common IEEE one (reflected polynomial
`0xEDB88320`, initial value and final XOR `0xFFFFFFFF`), so a value the
log writes matches what any standard tool computes.

## Fixed inputs

- **No bitwise primitive exists.** The elaborator has no xor, and, or or
  shift on any integer type (grep of `crates/ken-elaborator/src` at
  `b46fb87b9`). It has `div_int` and `mod_int`.
- **`Octet` is eight `Bool`s** (`Protocol.Encoding.Varint`, spec 73
  §1.1). The record log frames `List Octet`, so CRC-32 takes `List Octet`.
  A bitwise register over `Bool` needs no new primitive.
- **`Data.Binary.Checksum` stays.** It is `tree_mirror`'s checksum and is
  not changed or replaced.
- **The Architect rules the register's representation** (a 32-Bool record,
  a `Vec Bool 32`, or `Int` with arithmetic xor), the package home
  (`Data.Binary` per the roadmap, or Protocol.Encoding beside Varint), and
  the spec chapter.
- **The catalog child goes to the Foundation ring** (L3), after the Spec
  child lands.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

A spec section with the operations and laws, the CV seed, and one new
catalog package. Existing exports and laws do not change. No kernel,
surface or primitive change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base: rc 0, no `Axiom`, postulate, primitive or hole, and
  only landed authored imports. It proves the streaming law: the CRC of
  `xs ++ ys` equals continuing from the register left by `xs` over `ys`.
  (Amended 12-08: the exact `trusted_base()` identity-set comparison
  moves to the catalog child's package test, as JsonText's
  `completion_laws_check_at_exact_inherited_trust` does; `ken` has no CLI
  query for it, and a D0 development does not land.)
- **AC-1.** The spec states the operations (`crc32`, a resumable
  `crc32_from` or equivalent, and the conversion of the result to the
  record log's stored form) and the streaming law by public type. The CV
  and the Architect review it, with a Decision.
- **AC-2.** A seed with the standard rows: ASCII `123456789` gives
  `0xCBF43926`; the empty input gives `0x00000000`; and a record that
  differs from another by one flipped bit gives a different CRC. A row
  that computes over two chunks matches the one-chunk value. The rows
  are interpreter runs, not kernel `Refl` theorems (the `Refl` check
  value ran past 20 minutes at D0).

## Stop conditions

- CRC-32 needs a new primitive, a kernel or surface change, or a trusted
  fact. Return to the operator (TCB growth).
- The check value `0xCBF43926` cannot be computed within the conformance
  timeout on the interpreter. Stop and report the measured time.

Checks: 4 fired: no bitwise primitive in crates/ken-elaborator/src at
`b46fb87b9`; `div_int` and `mod_int` present; `Octet` is eight Bools in
spec 73 §1.1. 3 fired: the record log is the only named consumer;
`Data.Binary.Checksum` (consumers `examples/tree_verify` and
`cat_mirror_manifest.rs`) is left unchanged.
