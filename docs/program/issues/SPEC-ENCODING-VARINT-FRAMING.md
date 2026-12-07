---
id: SPEC-ENCODING-VARINT-FRAMING
title: "No catalog package can put a number or a message on a byte stream and read it back, so every log, queue, store and wire protocol would invent its own framing. Open the Protocol Section with Protocol.Encoding.Varint: contract it with its Completion laws list and deliver unsigned varint encode and decode with the self-delimiting round trip, canonicality and incomplete-prefix laws"
status: in-review
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-06: systems redirect and practical catalog briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md); first component for the kv_service record log, opening the Protocol Section. Steward-filed per COORDINATION section 2."
---

# Self-delimiting numbers on a byte stream

## Objective

A new package `Protocol.Encoding.Varint`
(`catalog/packages/Protocol/Encoding/Varint.ken.md`, the first Protocol
Section package) exports an unsigned base-128 varint encoder and a
decoder with three outcomes: a value with the remaining bytes,
incomplete input, or malformed input. Its spec chapter states the
package contract with a `Completion laws` subsection
(`agent/playbooks/spec/spec-author.md`, "Catalog package contracts").
Client witness: the `kv_service` record log (practical client pair,
`docs/program/06-catalog-campaign.md`), through length-prefixed framing
(the next WP).

## Settled inputs (main `93570cfe8`)

- **The Protocol Section is reserved and empty**
  (`docs/program/06-catalog-campaign.md`, "Sections"). It depends on
  `Core`, `Data`, `Algorithm` and `Capability`, never the reverse. The
  roadmap ties Protocol to Lane B's network work. This package is pure:
  it changes no socket or host code.
- **Bytes are opaque primitives.** `Bytes` and `UInt8` are built-ins;
  `bytes_to_list : Bytes → List UInt8` and its inverse are registered
  (`spec/10-kernel/18a-primitive-registry.md:649-650`), and facts about
  `UInt8` arithmetic are not proved. Zero-trust laws therefore need a
  structural byte view, such as a bounded `Nat` digit or a
  `Data.Finite` index. The Architect rules the representation in AC-0
  and the bridge to `Bytes`.
- **The catalog child goes to the Foundation ring** (L3), which builds
  the pair's components (operator briefing 2026-12-06).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (proposed; the Spec author rules the final list)

1. `decode_encode`: `decode (encode n ++ rest)` gives `n` and `rest`.
2. `encode_decode` (canonical): when `decode bs` gives `n` and `rest`,
   `bs = encode n ++ rest`. No value has two accepted spellings.
3. `incomplete_prefix`: every strict prefix of `encode n` decodes as
   incomplete, never as malformed or as a value. A stream reader can
   wait for more bytes.
4. `unframe_frame`, 5. `frame_canonical`, 6. `frame_incomplete_prefix`:
   the same three laws for a length-prefixed frame
   (`frame p = encode (length p) ++ p`).

## Scope

A new spec 50-stdlib chapter with all six laws' operations and the
`Completion laws` list, and the Section's first catalog directory. The
catalog package delivers `encode`, `decode` and laws 1-3. Framing and
laws 4-6 are this lane's next WP. No kernel, surface or primitive change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It proves laws 1 and 2 and rules the byte
  representation, names and the decoder's result type.
- **AC-1.** The chapter states every operation and the Completion laws
  by public type. The CV and the Architect review it, with a Decision.
- **AC-2.** A seed with accepted rows `0 ↦ [0x00]`, `127 ↦ [0x7F]`,
  `128 ↦ [0x80, 0x01]` and `300 ↦ [0xAC, 0x02]`, each decoding back
  with a trailing byte left over. Refused twins: the non-minimal
  spelling `[0x80, 0x00]` accepted as `0`, and `[0x80]` reported as
  malformed rather than incomplete.

## Stop conditions

- Any law needs a new trusted fact about `UInt8` or `Bytes`. That is
  TCB growth and returns to the operator.
- The Protocol Section needs a taxonomy or import-path change beyond
  creating its first directory.

Checks: 4 fired: the byte primitives' types are read from the registry
rows cited above; no `UInt8` arithmetic law exists, so the frame leaves
the representation to AC-0. 3 fired: a new package has no consumers.
