---
id: CAT-DATA-BINARY-BASE64
title: "The coreutils base64 client needs the strict RFC 4648 codec that SPEC-DATA-BINARY-BASE64 contracts, and no catalog package implements it. Add Protocol.Encoding.Base64 and prove its three Completion laws"
status: active
owner: foundation
size: L
tier: T2
gate: architect
depends_on: [SPEC-DATA-BINARY-BASE64]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-BINARY-BASE64. Foundation ring (L3) builds the component; Ergo builds the base64 client. Steward-framed, 2026-12-15."
---

# The strict base64 codec in the catalog

## Objective

Implement every declaration of the landed spec section, exactly as
stated, and prove each of its three Completion laws at the stated type.
The section is spec/50-stdlib/73-protocol-encoding.md §5. The client is
`examples/base64`.

## Settled inputs

- **The contract.** It is spec §5, landed at `9fe9989fe` (AC-1 `b58cc9ca5`).
  Take the names, types and recursion shape from the
  landed text, not from this frame:
  - `base64_encode` and `base64_decode` over `List Octet`;
  - `base64_quanta`;
  - the laws `base64_decode_encode`, `base64_encode_length` and
    `base64_encode_decode`.
- **Home.** Put the package at
  `catalog/packages/Protocol/Encoding/Base64.ken.md`, module
  `Protocol.Encoding.Base64`. Import `Octet` from
  `Protocol.Encoding.Varint`, as Crc32 does. Split bit groups with
  `Octet`'s structural Boolean fields; the spec requires no integer
  division and no byte primitive.
- **The seed.** It is conformance/stdlib/protocol-encoding/seed-base64.md
  at AC-2 `62f2194a7`. It has canonical vectors Man/Ma/M/empty and the
  refused twin `TWF=`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The codec and its laws in the package file, proved in Ken, with no
`Axiom`. `trusted_base()` is unchanged as an identity set, and there is
no primitive, kernel, surface or host change. Add one test file under
`crates/ken-elaborator/tests/`, shaped like the merge-join test, with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows.

## Acceptance

- **AC-1.** All three laws are kernel-checked at their stated types.
  Mutations, each red and then green on restore:
  - make decode accept nonzero fill bits, and `base64_encode_decode` is
    refused;
  - swap two alphabet entries in the decoder only, and
    `base64_decode_encode` is refused.
- **AC-2.** The seed evaluates as written. The `TWF=` twin fails on its
  `None` comparison, not on import or evaluation.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if:
- a law needs a new trusted declaration;
- a law needs a change to `Varint`, `Crc32` or `Data.Collections.List`;
- the 64-symbol alphabet cannot be expressed without a primitive.
