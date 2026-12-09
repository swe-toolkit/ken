---
id: SPEC-ENCODING-BOUNDED-DECODE
title: "A torn or corrupt length prefix makes the kv_service record log hang: Varint's decode builds its value as a unary Nat, so a ten-octet length declaring about 2^63 allocates that many cells before framing can refuse it. Deliver a capped decode and a capped unframe whose work is bounded by the cap and the input, with the agreement and refusal laws"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: [SPEC-ENCODING-LENGTH-FRAMING]
blocks: []
github: null
origin: "Architect LENGTH-FRAMING AC-0 residual (evt_1t8gm89zxrtn6): recommended a separate follow-up before kv_service reads untrusted or damaged files. Client: the kv_service record log (docs/program/06-catalog-campaign.md). Steward-filed per COORDINATION section 2."
---

# Refuse an oversized length without building it

## Objective

A reader can decode a Varint length and unframe a record with a caller's
cap, and get a refusal, in time bounded by the cap and the input length,
when the declared length exceeds the cap. Client witness: the `kv_service`
record log, which reads a file that may be damaged and must report, not
hang. Varint is complete; this adds exports to it only because the record
log needs them (frame-authoring, "Catalog lanes").

## Fixed inputs

- **The defect is predicted from the representation; nobody has run it.**
  `Nat` is Peano (`crates/ken-elaborator/src/prelude.rs:11`). Varint's
  `decode` reads into a private binary form and then converts it with
  `nat_of_bin` in `publish`
  (`catalog/packages/Protocol/Encoding/Varint.ken.md`, at `cafadc499`). A
  declared length of about 2^63 builds that many `Suc` cells, and
  `take_payload` in `Protocol.Encoding.Frame` then walks them. Laws 1-6
  are value laws and cannot see this.
- **Architect's repair shape** (evt_1t8gm89zxrtn6): a capped decode
  (`decode_within cap`) and a matching `unframe_within`, with a bounded-time
  conformance row. The Architect rules the names, the cap's type, and
  whether exceeding the cap reuses `VarintMalformed` or adds an outcome.
- **The same problem in HTTP1** is handled inside that WP (R1,
  evt_71kddk2c61z9j); this WP does not touch HTTP1.
- **The catalog child goes to the Foundation ring** (L3), after
  LENGTH-FRAMING lands.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

A spec addition to chapter 73 (sections 1 and 2) with completion laws,
the CV seed, and the catalog exports in `Protocol.Encoding.Varint` and
`Protocol.Encoding.Frame`. Existing exports and laws do not change. No
kernel, surface or primitive change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base: rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It proves the agreement law: when the decoded value is
  at most the cap, `decode_within cap` agrees with `decode` (and
  `unframe_within` with `unframe`).
- **AC-1.** The spec states the operations, the agreement law and the
  refusal law (a declared value above the cap is refused, never returned)
  by public type. The CV and the Architect review it, with a Decision.
- **AC-2.** A seed with a refused-in-time row: a ten-octet length
  declaring about 2^63, read with a small cap, refused under a stated
  timeout. Its twin feeds the same input to the uncapped `decode` and
  must not finish within that timeout, so the row shows the cap is what
  bounds the work. Accepted rows: a value at the cap and a 128-octet
  frame under a cap of 128 read back as `unframe` reads them.

## Stop conditions

- Bounding the work needs a kernel, surface or primitive change, or a
  new trusted fact. Return to the operator (TCB growth).
- The agreement law needs a change to an existing Varint or Frame export
  or law. Stop and report.

Checks: 4 fired: `decode`, `publish` and `nat_of_bin` read in
Varint.ken.md at `cafadc499`; `Nat` Peano at prelude.rs:11. 3 fired: the
record log is the only named consumer; HTTP1 bounds its own decimal fold.
