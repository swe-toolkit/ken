---
id: SPEC-DATA-BINARY-BASE32
title: "The coreutils base32 client needs an RFC 4648 base32 codec over octets, and no spec section or catalog package provides one. Contract encode and strict decode beside Base64 with the same three Completion laws"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: favour breadth. Spec lane runway after SPEC-DATA-BINARY-SUM. Steward-framed, 2026-12-15."
---

# Base32 over octets

## Objective

Contract the codec behind `base32` and `base32 -d` (GNU coreutils 9.7),
with a `Completion laws` list. Client: a future `examples/base32` that
mirrors `examples/base64`. The contract covers only the RFC 4648
section 6 alphabet (`A`-`Z`, `2`-`7`) with `=` padding, on unwrapped
text. Wrapping at 76 columns, `-w`, `-i`, newline stripping and the error
message are client work, as they are for base64.

## Settled inputs (main `c57b63c76`)

- **The sibling is contracted.** Spec 73 §5 contracts
  `Protocol.Encoding.Base64`: `base64_encode`,
  `base64_decode : List Octet -> Option (List Octet)` and
  `base64_quanta`. Its package, `CAT-DATA-BINARY-BASE64` `016de8d29`,
  is approved and queued with the lieutenant but has not landed. It
  proves the three laws through `Octet`'s Boolean fields, with no
  division, byte primitive or new trust. Read it at that SHA until it
  lands.
- **GNU 9.7 behaviour, measured.**
  - `""`, `f`, `fo`, `foo`, `foob`, `fooba` and `foobar` encode to
    `""`, `MY======`, `MZXQ====`, `MZXW6===`, `MZXW6YQ=`, `MZXW6YTB` and
    `MZXW6YTBOI======` (the RFC 4648 section 10 vectors).
  - 100 zero bytes encode to lines of 76, 76 and 8 characters.
  - `MZXW6YR=` prints `foob`, then `invalid input`, exit 1. The last
    character carries a nonzero bit that encode never produces, so
    decode rejects non-canonical text.
  - `MZXW6YQ` (padding missing) decodes to `foob`, exit 0, and
    `MY======MY======` (two padded groups) decodes to `ff`. As with
    base64, this leniency is the client's: it splits and re-pads groups.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `base32_decode_encode`: `base32_decode (base32_encode xs)` is
   `Some xs` for every octet list.
2. `base32_encode_length`: the length of `base32_encode xs` is 8 times
   the ceiling of `length xs` divided by 5.
3. `base32_encode_decode`: if `base32_decode s` is `Some xs`, then
   `base32_encode xs` is `s`. This refuses `MZXW6YR=`.

## Acceptance

- **AC-0 (Architect).** Rules the home: a new §6 of spec 73 with
  `Protocol.Encoding.Base32`, or a shared group codec that both Base64
  and Base32 use. Also rules whether the five padding shapes (0, 1, 3, 4
  and 6 `=`) are one decision tree or a table.
- **AC-1.** The section states both operations and every law by public
  type. The CV and the Architect review it, with a Decision.
- **AC-2.** A seed with the seven RFC vectors above. Refused twin:
  `MZXW6YR=` must decode to the refusal, not to `foob`. A decoder that
  masks the padding bits passes laws 1 and 2 and fails law 3 on this
  input.

## Stop

Hand back if any law needs a new primitive, a kernel change or a new
class, or if sharing a group codec would change a landed Base64
signature or law.

The catalog child goes to Foundation and the `base32` client to Ergo,
each framed when its predecessor lands.
