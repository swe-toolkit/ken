---
id: SPEC-DATA-JSON-BODY-ENCODE
title: "kv_service builds every response body by hand: it spells an Int as decimal octets through decimal_wire and octet_of_code, wraps it as a TextNumber, and assembles the object's member list itself. Specify the encoder paired with decode_body (spec 71 §4), from member declarations and values to a JSON object body, with a round-trip law against decode_body, and migrate kv_service's responses onto it"
status: closed
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [SPEC-DATA-JSON-BODY-DECODE]
blocks: []
github: null
origin: "Practical catalog roadmap (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md, application assembly: typed request decoding, response encoding). L3 successor to SPEC-DATA-JSON-BODY-DECODE. Steward-framed."
---

# Typed JSON object response bodies

## Objective

A service author builds a JSON object response from the same member
declarations that `decode_body` reads. The encoder is proved to round-trip
through `decode_body`. kv_service drops its hand-built response rendering.

## Settled inputs (main `91a21c3c6`; anchors perishable)

- **Decoder:** spec `50-stdlib/71-serialization.md` §4 (`MemberSpec`,
  `MemberShape`, `Decoded`, `decode_body`) landed in `91a21c3c6`. The
  catalog package and the kv_service PUT migration land with that WP's AC-2.
- **kv_service today:** `decimal_wire` (`kv_service.ken:314`),
  `version_text` (`:491`), `member` and `version_body` (`:493-497`), and
  `error_body` (`:501`) build response bodies by hand. `version_text` also
  feeds the stale-write comparison (`:528`).
- **Text and number primitives:** JsonText `render` and spec 71 §3, the
  number-leaf bridge. The operator ruling of 2026-12-06 applies: platform
  text-to-float and float-to-text are axiomatic.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

A spec subsection under §4 with completion laws, the CV seed, the encoder
in the §4 catalog package, and kv_service's response construction with its
CLI rows. No kernel, surface, primitive or runtime change, and no trusted
fact. `examples/kv_service` is shared with any open kv WP: whichever lands
second rebases.

## Acceptance

- **AC-0 (D0, Architect, before the spec text).** Rule the encoder's
  input type: how a value for each declared shape is supplied, and whether
  encoding is total or refuses a value that does not fit its shape. Then
  provide a checked development on the landed base: rc 0, no `Axiom`,
  postulate, primitive or hole, landed authored imports only. It proves:
  - **round trip:** for values that fit their declarations,
    `decode_body specs (encode specs values)` succeeds and returns those
    values in declaration order;
  - **natural spelling:** a natural-number value encodes as the decimal
    spelling that `ShapeNatural` accepts.
- **AC-1.** The spec states the operation by public type, with the AC-0
  laws as completion laws. The CV and the Architect review it, with a
  Decision.
- **AC-2 (catalog and client).**
  - kv_service defines no `decimal_wire`, `version_body` or `error_body`
    of its own, and its response rows (memory, float, stale-write and the
    AC-2 400 rows of SPEC-DATA-JSON-BODY-DECODE) pass unchanged,
    byte for byte.
  - Mutation: if the encoder emits members out of declaration order, or
    renders an `Absent` optional member as `null`, a named row turns red.
  - Named test binaries only (`COORDINATION.md §12`).

## Stop conditions

- Encoding needs a new primitive, a kernel or surface change, or a trusted
  fact. Return to the operator (TCB growth).
- A byte-identical response is impossible without changing JsonText
  `render`. Stop and report the differing bytes.
