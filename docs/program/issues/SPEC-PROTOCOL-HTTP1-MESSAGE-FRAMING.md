---
id: SPEC-PROTOCOL-HTTP1-MESSAGE-FRAMING
title: "kv_service cannot answer a request: the only connection framing in the catalog is LineService's newline tokens, and no package reads an HTTP/1.1 request or writes a response. Deliver a pure HTTP/1.1 request reader and response writer over List Octet with its completion laws, as the first kv_service slice's protocol dependency"
status: ready
owner: spec
size: L
tier: T1
gate: architect
depends_on: [SPEC-ENCODING-VARINT-FRAMING]
blocks: []
github: null
origin: "Operator 2026-12-06: practical catalog briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md); layered roadmap row 'HTTP/1.1 request framing and responses', driven by the kv_service endpoint (docs/program/06-catalog-campaign.md, Practical software program). L3b (Ergo) takes it so the endpoint does not wait behind Foundation's record-log chain. Steward-filed per COORDINATION section 2."
---

# Requests and responses on a stream

## Objective

The Protocol section gains an HTTP/1.1 message package: a reader that
takes the bytes a connection has accumulated and returns one request
(method, target, header fields, body) plus the remaining input, or
reports the input incomplete or refused; and a writer that renders a
response (status, header fields, body) to bytes. Its spec section
states the operations and a `Completion laws` subsection
(`agent/playbooks/spec/spec-author.md`, "Catalog package contracts").

Client witness: the first `kv_service` slice, an in-memory versioned
key-value endpoint grown from `examples/line_service`. That slice needs
this package and the JSON text codec, not the record log; persistence
is a later slice.

## Fixed inputs (main `dfbe266b8`)

- **The service contract** is `06-catalog-campaign.md`, "Client pair",
  item 2: versioned writes, stale writes refused and changing nothing,
  on a Unix stream socket.
- **The byte plane is `List Octet`** (Architect AC-0
  `evt_4vaptqadnbtgg` section 1, revising this frame's original
  `List UInt8`): the structural `Octet` imported from
  `Protocol.Encoding.Varint`, because `UInt8` comparisons do not reduce
  at zero trust. The package stays pure and opens no socket. The
  `UInt8`-to-`Octet` bridge is unproved glue in the `kv_service`
  client next to `bytes_to_list payload` (`line_service.ken` line
  374); it adds no trusted fact, and the client frame names it as a
  trust boundary.
- **Home and public types** are ruled at AC-0: `Protocol.Http1.Message`,
  with `read_request : Allowance -> List Octet -> ReadOutcome` and the
  section 2 signatures there.
- **Request work is bounded** (Architect `evt_71kddk2c61z9j` R1): the
  reader never builds a declared length larger than the body allowance
  plus one, so an oversized `Content-Length` costs work bounded by the
  head.
- **No HTTP code exists** in `catalog/`, `spec/50-stdlib/`,
  `examples/` or `conformance/` (grep at `dfbe266b8`).
- **The catalog child goes to the Ergo ring** (L3b). The Spec author
  is shared with L3; Foundation's length-framing contract keeps
  priority for the author when both are ready.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The spec section (the Spec author rules its chapter and the package
home under the Protocol section), the CV seed, and the catalog package
with its completion laws proved. Bodies are delimited by
`Content-Length` only. Transfer codings, connection-management policy
and the routing layer (the roadmap's Application row) are out of
scope. No kernel, surface, primitive, `LineService` or `Net.Stream`
change.

Working hypothesis for the completion list, which the Spec author and
the Architect may revise in AC-0:

1. a rendered request in canonical form reads back as itself with the
   trailing input left over (two pipelined requests read in order);
2. every strict prefix of a rendered request reads as incomplete,
   never refused;
3. input whose head or body exceeds the stated allowance is refused
   rather than held incomplete, so a slot cannot grow without bound;
4. a rendered response's `Content-Length` equals its body's length.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the package home, the reader's result type
  and the allowance's shape, and proves law 1 on a reduced message
  (request line plus one header field).
- **AC-1.** The section states every operation and law by public type,
  with case-insensitive field-name matching stated. The CV and the
  Architect review it, with a Decision.
- **AC-2.** A seed whose accepted rows read a `GET` with no body and a
  `PUT` with a 5-octet body followed by a second request, and a header
  written `content-length`. Refused twins: a request cut inside its
  body reported as refused rather than incomplete; a head over the
  allowance held as incomplete; a response whose `Content-Length`
  disagrees with its body.

## Stop conditions

- Any law needs a new trusted fact or primitive. That is TCB growth
  and returns to the operator.
- The service slice needs a transfer coding or a `LineService` change
  to use the reader. Stop and report; do not widen scope.

Checks: 4 fired: the plane was revised at AC-0 to `List Octet`
from Varint, which landed at `754b5482a`; the D0 re-check passed on
that main (`evt_6msp708456hea`). 3 fired: grepped catalog/, spec/50-stdlib/, examples/,
conformance/ for HTTP and Content-Length; none.
