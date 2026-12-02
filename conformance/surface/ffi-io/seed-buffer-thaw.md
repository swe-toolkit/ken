# Buffer thaw conformance — BUFFER-THAW-STREAM-RELEASE

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.7.1 and §1.13.
Architect AC-0: `evt_pd3knvsxk96g`.

These are authored conformance expectations, not seed execution or official
conformance-runner results. The new operations are not present on the assigned
base; the cases become reachable with the implementation. No test, CI,
publication or landing result is claimed here.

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

### surface/ffi-io/buffer-thaw-native-refusal-transition

- promise class: transition sentinel — native thaw is deliberately
  represented-unavailable in this slice.
- spec: §1.7.1 and §1.13.
- given: native-build a checked client that reaches `thaw` with valid bounds
  in a fresh empty artifact directory. Separately build and run the
  stream-only loopback exchange from
  `surface/ffi-io/socket-loopback-exchange-and-eof` in
  `seed-stream-socket.md`, without `thaw`.
- expect: the thaw build exits `1`, and the fresh artifact directory remains
  empty after the refusal. Its first error is `N0001` with typed
  `LoweringCause::Fragment`, identifying `thaw`'s `FSOp.1034`
  represented-unavailable lane. The stream-only control builds and exchanges
  its bytes.
- controls: the stream-only native exchange rules out blanket refusal of
  programs that use the existing socket lane.
- why: this sentinel marks the represented-unavailable boundary, not a
  permanent refusal. The Steward's native-thaw parity follow-on retires it
  and adds a positive native-thaw observation; update
  `crates/ken-runtime/src/native_execution_differential.rs`'s
  `represented_unavailable_host_operations_match_the_px11_interpreter_boundary`
  consumer at that transition. The stream-only control keeps the existing
  native socket lane live meanwhile.

## Clean-room provenance

These expectations are derived from first-party Ken Spec text, Architect
AC-0 `evt_pd3knvsxk96g`, and first principles. No external, permissive,
copyleft or `local/refs` material was consulted; an originality scan is not
applicable.
