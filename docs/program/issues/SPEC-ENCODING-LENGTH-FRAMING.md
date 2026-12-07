---
id: SPEC-ENCODING-LENGTH-FRAMING
title: "The kv_service record log cannot split a byte stream into records: Varint reads one length, but no catalog package frames a payload by its length and reads it back. Deliver length-prefixed framing over Protocol.Encoding.Varint with the round trip, canonicality and incomplete-prefix laws, and state the Octet-to-Bytes boundary the log inherits"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: [SPEC-ENCODING-VARINT-FRAMING]
blocks: []
github: null
origin: "Operator 2026-12-06: practical catalog briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md); second component for the kv_service record log. Carried obligations 4-6 from spec/50-stdlib/73-protocol-encoding.md section 2. Steward-filed per COORDINATION section 2."
---

# Records on a byte stream

## Objective

The Protocol Encoding domain gains length-prefixed framing: a writer
that puts the canonical Varint encoding of a payload's octet length in
front of the payload, and a reader that returns the payload and the
remaining input, or reports incomplete or malformed input. Its spec
section states the operations and a `Completion laws` subsection
(`agent/playbooks/spec/spec-author.md`, "Catalog package contracts").
Client witness: the `kv_service` record log
(`docs/program/06-catalog-campaign.md`, "Practical software program"),
which reads one record per frame and must wait, not fail, on a torn
tail.

## Settled inputs (released only after VARINT lands)

- **Varint is the length codec.** `Protocol.Encoding.Varint` exports
  `Octet` (eight structural `Bool` fields), `encode`, `decode`,
  `VarintValue`, `VarintIncomplete` and `VarintMalformed`, with laws
  `decode_encode`, `encode_decode` and `incomplete_prefix`
  (spec/50-stdlib/73-protocol-encoding.md section 1, Architect AC-0
  `evt_7gzj0z4q19hg8`). Framing reuses them; it does not re-prove them.
- **The carried obligations** are section 2's laws 4-6:
  `unframe_frame`, `frame_canonical` and `frame_incomplete_prefix`,
  the last covering a split inside the length and inside the payload.
- **The bytes bridge stays unproved glue.** `bytes_to_list` and
  `list_to_bytes` expose `List UInt8`, not `List Octet`, and no trusted
  fact relates them (section 2). This WP states that boundary in its
  contract; it does not cross it.
- **The catalog child goes to the Foundation ring** (L3).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The spec section (the Spec author rules whether it extends chapter 73
or opens a sibling, and the package home), the CV seed, and the
catalog package with laws 4-6 proved. The contract names the trust
boundary in one paragraph: a client reading host `Bytes` relies on an
unproved `UInt8`-to-`Octet` adapter, and frame laws hold over
`List Octet` only. No kernel, surface, primitive or Varint change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the frame names, the reader's result type
  (whether it reuses Varint's three outcomes or adds its own) and
  proves law 4.
- **AC-1.** The section states every operation and law by public type,
  with the trust-boundary paragraph. The CV and the Architect review
  it, with a Decision.
- **AC-2.** A seed whose accepted rows frame the empty payload, a
  one-octet payload and a 128-octet payload (two-octet length), each
  read back with a trailing octet left over. Refused twins: a frame
  cut inside its payload reported as malformed rather than incomplete,
  and a frame whose length uses the non-minimal spelling accepted.

## Stop conditions

- Any law needs a new trusted fact about `UInt8` or `Bytes`. That is
  TCB growth and returns to the operator.
- A law needs a change to Varint's exports or laws. Stop and report;
  Varint is complete once its three laws are proved.

Checks: 4 fired: Varint's exports and section 2's obligations are read
from candidate `982d21643` and must be re-read on landed main before
release. 3 fired: the record log is the only named consumer.
