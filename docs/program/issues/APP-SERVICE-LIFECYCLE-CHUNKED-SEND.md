---
id: APP-SERVICE-LIFECYCLE-CHUNKED-SEND
title: "file_service closes the connection without a reply for any existing file over about 2 KiB: the shared service shell thaws the whole reply into its 2048-octet send buffer, the over-capacity thaw fails, and the peer sees EOF with zero bytes. Send replies larger than the buffer in buffer-sized chunks"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [SPEC-APPLICATION-STREAM-SERVICE-LIFECYCLE]
blocks: []
github: null
origin: "Measured product defect on landed 2e7778ecf (STREAM child). Adversary report 2026-12-09: GET of a 2100-byte file returns read_to_end Ok(0) and no status line, while a 1990-byte file returns 200 byte-equal; the server keeps running. L3b runway after APP-KV-SERVICE-DURABLE. Steward-framed."
---

# Chunked send in the service shell

## Objective

The shell in `Application.Service.Lifecycle` sends every reply in full,
whatever its length. A reply longer than the send buffer goes out as
consecutive buffer-sized chunks. `file_service` then serves an existing
file of any size the handler can read as 200, byte-equal. The read window,
the buffer size and every other spec 76 rule stay as they are.

## Settled inputs (main `2e7778ecf`; anchors perishable)

- **Cause.** `Lifecycle.ken.md:174` allocates the send buffer at 2048.
  `send_all` (near `:680`) thaws the whole reply at offset 0, and the
  Buffer contract fails an over-capacity range
  (`Capability/System/Buffer.ken.md:14`). `send_wire` returns False and
  `drive` (near `:590`) closes the peer.
- **Spec.** Spec 76 (`76-application-stream-service-lifecycle.md:177`)
  says "a reply that does not fit fails the send". This WP replaces that
  sentence: a reply is sent in chunks of at most the buffer size, each
  continuing from the unwritten suffix on a short write. The send-failure
  rule (close only this peer) stays for real host send errors.
- **Coverage.** `crates/ken-cli/tests/cat_file_service.rs` serves one
  16-byte blob, so no row reaches the boundary.

## Scope

1. The spec-author stages the spec 76 sentence change, and Ergo integrates
   it, as for the STREAM child.
2. Chunk the send in `Lifecycle.ken.md`. Fuel or termination follows from
   the reply length; no new trusted fact and no primitive.
3. CLI rows in `cat_file_service.rs`.

No change to `step`, the read path, the handlers or kv_service.

## Acceptance

- **AC-1.** A row serves a file whose 200 reply spans at least three
  buffers (for example 5000 bytes) and reads it back byte-equal. The row
  is red at base: the peer gets 0 bytes.
- **AC-2, boundary.** Rows with a reply of exactly 2048 octets and one of
  2049 octets are both delivered whole.
- **AC-3.** The existing kv_service and file_service rows pass unchanged.
- **Mutation.** Not advancing the chunk offset (resending chunk 1) turns
  AC-1 red. Name the assertion that fires.

## Stop conditions

- The Buffer or socket contract cannot send a sub-range of a reply without
  a new capability. Report the missing operation and stop.
- Any spec 76 law other than the send sentence must change. Report it to
  the Architect before editing.

Checks: 4 fired: `send_all` near `Lifecycle.ken.md:690` already thaws a
byte list into the buffer at offset 0 and sends the span with
`send_socket`; each chunk can take the same path, so no new export is
assumed.
