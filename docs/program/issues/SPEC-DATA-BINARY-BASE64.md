---
id: SPEC-DATA-BINARY-BASE64
title: "The coreutils base64 client needs an RFC 4648 base64 codec over bytes, and no spec chapter or catalog package provides one. Contract encode and strict decode with Completion laws, including the round trip, the output length, and that decode accepts only what encode produces"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: [CAT-DATA-BINARY-BASE64]
github: null
origin: "Operator 2026-12-11: verified coreutils. wc, head, sort, uniq, tail, cut, tr, comm, tac and the merge-join contract are landed; paste and nl are in flight and join waits on CAT-SORTING-MERGE-JOIN. base64 is the next client that needs a component the catalog lacks. Steward-framed, 2026-12-15."
---

# Base64 over bytes

## Objective

Contract the codec behind `base64` and `base64 -d` (GNU coreutils 9.7),
with a `Completion laws` list. Client: `examples/base64`, which reads its
input whole, encodes it, and wraps the output at 76 columns, or strips
newlines and decodes. The contract covers only the RFC 4648 section 4
alphabet with `=` padding, on unwrapped text. Line wrapping, `-w`, `-i`,
newline stripping and the error message are client work.

## Settled inputs (main `68d36f19c`)

- **No codec exists.** No file under `spec/`, `catalog/` or
  `crates/*/src` mentions base64.
- **Byte vocabulary.** The byte clients use `List UInt8` and `Bytes`
  with comparisons through `uint8_to_int` (spec 78 §1). The elaborator
  has `div_int` and `mod_int` and no bitwise primitive
  (`SPEC-DATA-BINARY-CRC32`); `Octet` is eight `Bool`s (spec 73 §1.1).
  The Architect rules which one the codec uses.
- **GNU 9.7 behaviour, measured.**
  - `Man`, `Ma` and `M` encode to `TWFu`, `TWE=` and `TQ==`; empty
    input encodes to empty output.
  - 100 zero bytes encode to lines of 76 and 60 characters.
  - `TWF=` decodes to `Ma`, then reports `invalid input` and exits 1.
    The last character carries a nonzero bit that encode never
    produces, so decode rejects non-canonical text.
  - `TW!=` prints `M`, then `invalid input`, exit 1.
  - `TWE` (padding missing) and `TWE=TWE=` (two padded groups) both
    decode, to `Ma` and `MaMa`. The Architect rules whether this
    leniency belongs to the package or to the client, which can split
    and re-pad groups.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `decode_encode`: `decode (encode xs)` is `Some xs` for every byte
   list.
2. `encode_length`: `length (encode xs)` is 4 times the ceiling of
   `length xs` divided by 3.
3. `encode_decode`: if `decode s` is `Some xs`, then `encode xs` is `s`.
   This makes decode strict: it accepts only canonical text, so the
   nonzero padding bit of `TWF=` is refused.

## Acceptance

- **AC-0 (Architect).** Rules the home (`Data.Binary` beside
  `Checksum`, or `Protocol.Encoding` beside `Crc32`), the byte
  representation, the decode result type (`Option`, or a result with a
  position for the client's partial-output behaviour), and the
  package-or-client split for missing padding and concatenated groups.
- **AC-1.** The section states both operations and every law by public
  type. The CV and the Architect review it, with a Decision.
- **AC-2.** A seed with the three measured vectors above (`Man`, `Ma`,
  `M`), plus the empty input. Refused twin: `TWF=` must decode to the refusal,
  not to `Ma`; a decoder that masks the padding bits passes laws 1 and 2
  and fails law 3 on this input.

## Stop

Hand back if any law needs a new primitive, a kernel change or a new
class, or if strict decode cannot be stated without fixing the client's
wrapping.

The catalog child goes to Foundation after `CAT-SORTING-MERGE-JOIN`. The
`base64` client goes to Ergo after that child lands.
