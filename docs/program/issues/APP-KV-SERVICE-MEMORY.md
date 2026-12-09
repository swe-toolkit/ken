---
id: APP-KV-SERVICE-MEMORY
title: "kv_service does not exist: the catalog now reads HTTP/1.1 requests and JSON text over List Octet, but no program composes them into a service. Build the first kv_service slice, an in-memory versioned key-value API over HTTP/1.1 with JSON bodies on a Unix stream socket, grown from examples/line_service, where a stale write is refused and changes nothing"
status: merged
owner: ergo
size: M
tier: T1
gate: architect
depends_on: [SPEC-SERIALIZATION-JSON-TEXT-CODEC]
blocks: []
github: null
origin: "Operator 2026-12-06 practical catalog briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md): client pair, stateful-service half. docs/program/06-catalog-campaign.md, Practical software program, Ring roles: the first slice is in memory over HTTP/1.1 and the JSON text codec and does not wait for the record log. Steward-filed per COORDINATION section 2."
---

# The first kv_service slice, in memory

## Objective

`examples/kv_service` serves a versioned key-value API over HTTP/1.1 on
a Unix stream socket, with JSON bodies, holding its state in memory. A
write names the version it replaces. A stale write is refused and
changes nothing. It frames requests with `Protocol.Http1.Message` and
reads and renders bodies with `Data.Serialization.JsonText`.
Client: the stateful-service half of the practical client pair.

## Settled inputs (main `6dc437073`; JsonText at routed `021400409`)

- **Connection loop to grow from.** `examples/line_service` (693 lines)
  accepts on a Unix path under the working directory, freezes each read
  into `List UInt8` (`bytes_to_list`, `:374`), and sends replies to
  completion with short-write re-thaw (`send_all`, `:173`). Its CLI
  test harness is `crates/ken-cli/tests/cat_linux_abi_exit_network_service.rs`.
- **HTTP.** `Protocol.Http1.Message` exports `read_request` (head and
  body allowances; `ReadRequest` with the untouched rest, `ReadIncomplete`,
  `ReadRefused` with `RefusedMalformed`, `RefusedHeadTooLarge`,
  `RefusedBodyTooLarge`) and `render_response r ok`. `response_ok`
  depends only on status, reason and fields, not the body, and each
  conjunct is `IsTrue b = Equal Bool b True`, so a fixed status, reason
  and field list is discharged once for every body by the closed
  reflexivity proof `Proved`, not the kernel `Refl` (Steward amendment
  evt_1mxr2sezdr9ch).
- **JSON.** `Data.Serialization.JsonText` (lands with the JSON-TEXT
  catalog child) exports `read : List Octet → Result TextError (Pair
  JsonText (List Octet))` and `render`. Numbers keep integral spellings;
  a whole body requires the returned rest to be JSON whitespace only
  (its "Using it" section).
- **Byte boundary.** Both packages work on the structural
  `Protocol.Encoding.Varint.Octet` (eight `Bool` fields). The adapter
  to and from host `UInt8` is deferred to this, the first byte-stream
  client, as unproved glue with no law (Varint "Design notes"; Frame
  section 6). `uint8_to_int` and `Data.Numeric.FixedWidth.intToUInt8`
  exist, so the glue needs no new host operation.
- **Keyed state.** `Data.Collections.Map` keeps `insert` and `lookup`
  private at this base; a balanced public map is a later package "when
  the service measures the need". Slice 1 may keep an association list
  keyed by `List Octet` with `Core.Logic.Compare.list_eq`; record the
  measured need as a finding rather than building the map.
- **Native route.** `line_service` is interpreter-only. Acceptance is
  on the interpreter; record the native build result as a finding for
  L1.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`examples/kv_service/` (program and README) and one CLI test target.
The `UInt8`/`Octet` glue lives in the example unless the Architect, in
AC-0, places it in a package; either way it carries no law. No change
to `Protocol.Http1.Message`, `Data.Serialization.JsonText`,
`examples/line_service`, the runtime or the surface.

## Deliverable

The README fixes the API in its own words. The minimum it must carry:
a key is the target path after a fixed prefix; an absent key has
version 0; `GET` returns the current version and value, or 404 for an
absent key; `PUT` carries a JSON object naming the version it replaces
and the new value, and returns the new version, or 409 with the current
version when the named version is not current; a body that is not one
whole JSON value of the expected shape gets 400; an HTTP refusal gets
its status and closes only that connection. Head and body allowances
are documented constants. The service imports `read_request`,
`render_response`, `read` and `render` and defines no HTTP or JSON
scanner of its own.

## Acceptance

- **AC-1 (versioned round trip).** Over the socket: `PUT` of key `a`
  replacing version 0 returns version 1; `GET a` returns version 1 and
  a value whose bytes equal `render` of the value read from the `PUT`
  body; a second `PUT` replacing 1 returns 2; the response's
  `Content-Length` equals its body length.
- **AC-2 (stale write changes nothing).** After AC-1's first write, a
  `PUT` of `a` replacing 0 returns 409 naming version 1, and a
  following `GET a` is byte-identical to the `GET` before it. A `PUT`
  whose body has trailing non-whitespace after one JSON value returns
  400 and likewise leaves `GET a` byte-identical. `GET` of an unwritten
  key returns 404.
- **AC-3 (framing on the wire).** A request split across two sends, and
  two requests pipelined in one send, each get exactly one response, in
  request order. A head over the allowance gets the refusal status and
  closes that connection only: a second, already-open connection then
  completes a `GET` with unchanged state.

## Stop conditions

- The glue needs a law, or a law in the example needs a trusted fact
  about `UInt8`: that is TCB growth for the operator.
- A fixed response's `response_ok` needs anything but `Proved` in each
  conjunct, or the service needs a host operation `line_service` does
  not use.

Checks: 4 fired: wrote the two obligations the slice needs at
`6dc437073`. `response_ok` (Message `:137`) has no body conjunct and
each conjunct is `Equal Bool b True`; the `UInt8`/`Octet` glue is
expressible with `uint8_to_int` and `intToUInt8`, both present. Map's
`insert`/`lookup` are non-`pub` (Map `:132`, `:148`), so the frame does
not assume them. 3 fired: grepped `examples/`, `crates/*/tests`,
`catalog/` for an existing `UInt8`-to-`Octet` adapter; none.
