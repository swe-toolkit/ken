# Buffer thaw conformance — BUFFER-THAW-STREAM-RELEASE

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.7.1 and §1.13.
Architect AC-0: `evt_pd3knvsxk96g`.

These are authored conformance expectations, not seed execution or official
conformance-runner results. On the original assigned seed base
`f4c2771cdb7d7258c1491e4458738fc2ab6a98a6`, native `BufferThaw` was
represented-unavailable. This child's current base/merge-base is the THAW
squash `3b5e497149d6ba8956a7b0af12983f8fd4601101`, which contains the native
implementation; the transition case describes behavior on that base. No test,
CI, publication or landing result is claimed here.

## Buffer thaw

### surface/ffi-io/buffer-thaw-round-trip

- promise class: durable invariant.
- spec: §1.7.1.
- given: use `withBuffer` to acquire a capacity-16 buffer, then call `thaw`
  at start `2` with bytes `hello`. Also call `thaw` at start `11` with
  five bytes, so the end is exactly the capacity.
- expect: the first call succeeds with a span of length `5`, and `spanBytes`
  on that span returns exactly `hello`. The end-at-capacity call also
  succeeds and its span returns exactly the five supplied bytes.
- why: the span denotes exactly the admitted input bytes; the half-open
  window ending at capacity is valid.

### surface/ffi-io/buffer-thaw-admission-refusals-preserve-buffer

- promise class: durable invariant.
- spec: §1.7.1.
- given: use separate capacity-16 fixtures for three pairs. For the
  negative-start pair, preload `old!` at start `0`, then compare thawing
  `new!` at start `0` with the same bytes at start `-1`. For the empty-input
  pair, preload `old!` at start `0`, then compare `new!` and empty bytes at
  that same start. For the capacity pair, preload `tail` at start `12`, then
  compare thawing `hello` at start `11` and `12`.
- expect: the positive requests succeed and return spans with their exact
  bytes. The negative-start, empty-input and end-at-17 requests each return
  `Err InvalidBounds`; after each refusal, the retained span still returns
  exactly its initial `old!` or `tail` bytes.
- controls: each pair varies one admission field: start for negative and
  capacity boundaries, or input length for empty bytes. Clamping the
  negative-start or over-capacity request would overwrite the retained span.
- why: rejection preserves the existing bytes and live window; the paired
  observations distinguish refusal from clamping or an always-invalid
  implementation.

### surface/ffi-io/buffer-thaw-foreign-acquisition-is-rejected

- promise class: durable invariant.
- spec: §1.7.1.
- given: acquire buffers A and B with equal capacity. Thaw `AAAA` into A
  and `BBBB` into B at the same start, retaining both spans. Pass A's span
  to `spanBytes` with B; separately use B's own span with B.
- expect: the foreign-span call returns `Err InvalidBounds` and returns no
  bytes. The own-span control returns exactly `BBBB`.
- controls: capacity, start, length and live-window shape are equal; only
  the buffer acquisition differs between the foreign and own-span calls.
- why: a span minted by `thaw` is bound to its exact buffer acquisition,
  not merely to matching numeric bounds.

### surface/ffi-io/buffer-thaw-after-settlement-is-closed

- promise class: durable invariant.
- spec: §1.7.1.
- given: retain a copy of a `BufferHandle` outside its `withBuffer` body.
  Before settlement, thaw `hello` at start `2` and observe its bytes with
  `spanBytes`. After the bracket settles, repeat that same valid thaw using
  the retained handle.
- expect: the live call succeeds and returns exactly `hello`; the call after
  settlement returns `Err Closed`.
- controls: the two calls use the same handle and bounds; only the bracket's
  settled state changes.
- why: copying a handle does not extend the lifetime of its acquisition.

### surface/ffi-io/buffer-thaw-sends-exact-bytes

- promise class: durable invariant.
- spec: §1.7.1 and §1.13.
- given: thaw `hello` into a live capacity-16 buffer and send the resulting
  span over a live loopback stream. If `send_socket` reports positive short
  progress, the checked client sends only the unsent suffix using a fresh
  thawed span. Have the peer read through the completed transfer.
- expect: the peer receives exactly `hello`, with no missing, changed or
  additional bytes; no individual send is required to write the full span.
- why: the span minted by `thaw` is usable by the existing stream send
  operation and denotes the supplied bytes.

### surface/ffi-io/buffer-thaw-native-tested-parity

- promise class: durable invariant.
- spec: §1.7.1 and §1.13.
- given: run the same checked clients in both the checked interpreter and a
  native build: the valid and end-at-capacity thaws in
  `buffer-thaw-round-trip`; the negative-start, empty-input and
  end-beyond-capacity pairs in
  `buffer-thaw-admission-refusals-preserve-buffer`; and the retained-handle
  retry in `buffer-thaw-after-settlement-is-closed`. Separately native-build
  and run the stream-only loopback client from
  `surface/ffi-io/socket-loopback-exchange-and-eof` in
  `seed-stream-socket.md`, without `thaw`.
- expect: both lanes return the exact supplied bytes for valid thaws, and
  return `Err InvalidBounds` for each inadmissible range before any host call,
  without changing retained bytes or live windows. Both return `Err Closed`
  after settlement. The observations agree between lanes; valid native thaw
  is no longer refused as represented-unavailable. The separate stream-only
  native control exchanges its bytes. No diagnostic code or artifact-directory
  behavior is pinned.
- controls: the BufferThaw source clients, handles, buffer states, bounds and
  bytes are identical in both lanes; only the execution lane changes. The
  stream-only client excludes `thaw` and anchors the existing native socket
  lane separately.
- why: `NativeTested` requires native execution with the same copy, admission
  and lifetime outcomes as the checked interpreter. This durable behavior
  replaces the old represented-unavailable transition sentinel.

## Clean-room provenance

The existing expectations derive from first-party Ken Spec text, Architect
AC-0 `evt_pd3knvsxk96g`, and first principles. The native-lane transition
uses Spec child `353ebd438cf1a6981c89c4c20899687b9e7c94fe` and Architect
ruling `evt_4m30j2adjp73q`. No external, permissive, copyleft or `local/refs`
material was consulted; an originality scan is not applicable.
