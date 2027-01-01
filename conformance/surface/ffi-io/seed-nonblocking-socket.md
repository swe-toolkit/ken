# Nonblocking socket conformance — PX12 Inc A

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.13.4 and §1.7.2. The accept
lifetime case also uses `spec/70-behavioral/71-assumption-boundary.md`
§2.3.

These cases pin the five per-call nonblocking operations and the shared
`Nonblocking` outcome. A `WouldBlock` result is an outcome, not an
`IOError`, `ResourceError`, or progress constructor. Every nonblocking
call is observed under a finite host-fixture deadline. The repeated-send
cases also have a finite operation budget, so a blocking regression fails
rather than hanging. The cases do not pin socket queue sizes, transfer
counts, or the iteration at which a queue becomes full. Programs
that allocate buffers include the `[FS]` effect row and `FS FullAccess`; socket
operations use the stated `Net` class.

## Receive and accept

### surface/ffi-io/nonblocking-receive-would-block-then-data

- promise class: durable invariant.
- spec: §1.13.4, §1.7.2, and the §1.13 stream authority and bracket rules.
- given: use two fresh connected-stream fixtures with a peer that remains
  open and silent until the first call returns. One fixture uses an IPv4
  loopback address under `Net Loopback`; the other uses an absolute Unix
  path under `Net Unix` with the fixture's `FS FullAccess` root. In each, call
  `receive_socket_nonblocking` with a positive effective window and a
  bounded first-call observation. After the first result, have the peer
  write the three fixed bytes `ABC`, then call the same operation on the
  same stream with a fresh positive window.
- expect: both first calls return exactly
  `Ok (Nonblocking.WouldBlock)`, not an error or progress value. Both
  second calls return `Ok (Nonblocking.Completed
  (ReadProgress.ReadSome span n))`, with `n = 3`, span length `3`, and
  span bytes exactly `ABC`. The first call consumes none of the later
  bytes.
- why: each address family reaches the same public receive operation;
  the peer's delayed write separates no-data from available-data behavior.

### surface/ffi-io/nonblocking-stream-receive-host-zero-is-completed-eof

- promise class: durable invariant.
- spec: §1.13.4, §1.7.1–§1.7.2, and the stream receive contract in §1.13.
- given: use a live connected loopback stream under `Net Loopback` and a
  one-byte buffer window. Have the peer half-close its write side, keep its
  read side open, and synchronize that shutdown before the Ken call. Call
  `receive_socket_nonblocking` with a positive effective window, then with a
  well-formed zero effective window on the same stream. Record the
  `NetReceiveNonblocking` host-operation event for each call.
- expect: the positive-window call returns `Ok (Nonblocking.Completed
  ReadProgress.ReadEof)` and emits exactly one `NetReceiveNonblocking`
  event because host `recv` returns zero. The zero-window call returns the
  same `Completed ReadEof` and emits no additional event. Neither result is
  `WouldBlock` or an error.
- why: the same `ReadEof` result has two distinct paths: positive-window
  host EOF and the checked zero-window short circuit.

### surface/ffi-io/nonblocking-accept-does-not-mint-on-would-block

- promise class: durable invariant.
- spec: §1.13.4, the §1.13 listener and bracket rules, and `71 §2.3`.
- given: hold a live loopback listener with no pending connection. Its
  accept body first calls `socket_local_address` on the accepted stream,
  then returns `Unit`; record that body operation, stream acquisition, and
  release. Call `with_socket_accept_nonblocking` with a bounded observation.
  After that result, connect one client and call the operation again with
  the same body.
- expect: the first result is exactly `Ok (Nonblocking.WouldBlock)`.
  The `NetAcceptNonblocking` event's `EffectEvent.resource_bindings` is
  exactly `[(Target, listener)]`, with no `File` binding.
  The body operation does not occur, and no `SocketStream` acquisition or
  release is observed. The listener remains usable. The second result is
  `Ok (Nonblocking.Completed (ResourceBracketOk Unit))`; the event binds
  exactly `[(Target, listener), (File, accepted_stream)]`, the body operation
  occurs once, and the accepted stream is released once by the bracket.
- why: the first row distinguishes an outcome from an empty accepted
  resource; the connected-client control proves the body is reachable.

## Datagram receive and full-queue sends

### surface/ffi-io/nonblocking-datagram-receive-would-block-then-receipt

- promise class: durable invariant.
- spec: §1.13.4 and §1.13.1.
- given: bind loopback datagram receiver and sender sockets to port zero.
  Read both actual addresses with `datagram_local_address`, leave the
  receiver queue empty, and call
  `receive_datagram_nonblocking` with a positive effective window and a
  bounded first-call observation. Then send one fixed nonempty payload from
  the sender and call receive again with a fresh positive window.
- expect: the first result is exactly `Ok (Nonblocking.WouldBlock)`, not
  `EmptyDatagram` or `EmptyDatagram None`. The second is
  `Ok (Nonblocking.Completed (ReceivedDatagram span n WholeDatagram
  (Some sender_address)))`; the span and count match the payload exactly,
  and `sender_address` equals the sender's observed local address.
- why: no queued datagram is distinct from a consumed empty datagram; the
  positive receipt independently pins payload and sender identity.

### surface/ffi-io/nonblocking-datagram-receive-zero-length-is-completed-empty

- promise class: durable invariant.
- spec: §1.13.4 and §1.13.1.
- given: bind loopback IPv4 datagram sender and receiver sockets to port zero
  under `Net Loopback`. Read both actual addresses with
  `datagram_local_address`. On the same receiver, call
  `receive_datagram_nonblocking` with a positive effective window while its
  queue is empty. Then have the host fixture send one zero-length datagram
  from the sender to the receiver and call receive again with a fresh
  positive window. Record each `NetDatagramReceiveFromNonblocking` event.
- expect: the empty-queue call returns exactly `Ok (Nonblocking.WouldBlock)`
  and emits one event. The second call returns exactly
  `Ok (Nonblocking.Completed (EmptyDatagram (Some sender_address)))` and
  emits one event. The sender is the address observed from the sender socket;
  the zero-length datagram is consumed. It is neither `WouldBlock` nor
  `ReadEof`.
- why: changing only the queued packet distinguishes no datagram from a
  successfully received empty datagram, while `Some sender_address` pins
  sender identity even when the payload has no bytes.

### surface/ffi-io/nonblocking-stream-send-reaches-would-block

- promise class: durable invariant.
- spec: §1.13.4 and §1.7.2.
- given: under `Net Unix` and `FS FullAccess`, connect a Unix stream sender to
  a live peer that does not read.
  Repeatedly call `send_socket_nonblocking` with the remaining bytes of a
  finite known payload long enough to exceed the unread peer queue. On each
  `Completed (WriteProgress.Wrote n)`, advance
  by exactly `n`; continue under a finite send budget until `WouldBlock`.
  Bound each individual call so a blocking regression cannot hang the loop.
  Afterward drain the peer and compare its bytes with the concatenation of
  the prefixes acknowledged by the completed calls.
- expect: every completed send has `0 < n` and sends exactly its reported
  prefix. The operation reaches exactly `Ok (Nonblocking.WouldBlock)`
  within the fixture budget. Draining yields all and only the acknowledged
  bytes; the would-block call contributes no bytes. No exact short-write
  size, number of completed sends, or queue threshold is pinned.
- why: the peer supplies real backpressure; observing the accumulated bytes
  distinguishes a no-transfer outcome from a hidden short send.

### surface/ffi-io/nonblocking-datagram-send-is-atomic-at-full-queue

- promise class: durable invariant.
- spec: §1.13.4 and §1.13.1.
- given: bind a Unix datagram receiver and sender under `Net Unix` and
  `FS FullAccess`. Keep the receiver open and unread. Repeatedly send one fixed,
  nonempty datagram with `send_datagram_nonblocking` under a finite operation
  budget long enough for the undrained queue to fill; time-bound each call.
  Stop at the first `WouldBlock`, then drain
  the queued datagrams, free one queue slot, and retry the same datagram.
- expect: each accepted datagram returns
  `Ok (Nonblocking.Completed Unit)`. A later full-queue send returns
  `Ok (Nonblocking.WouldBlock)` and contributes no datagram. The drain
  observes exactly the completed datagrams, each with the full payload;
  after freeing a slot, retrying the same send returns `Completed Unit`.
  No partial datagram result or queue-size threshold is pinned.
- why: the undrained Unix receiver produces backpressure; the post-drain
  retry distinguishes a permitted retry from a consumed or partial send.

## Boundary and compatibility

### surface/ffi-io/nonblocking-zero-window-short-circuits

- promise class: durable invariant.
- spec: §1.13.4 and §1.7.1–§1.7.2.
- given: on a live empty loopback stream, call
  `receive_socket_nonblocking` first with a positive effective window and
  bounded observation, then with a well-formed zero effective window.
  Record separately whether each call emits a
  `NetReceiveNonblocking` host-operation event.
- expect: the positive-window call returns `Ok (Nonblocking.WouldBlock)`
  and emits one `NetReceiveNonblocking` event. The zero-window call returns
  `Ok (Nonblocking.Completed ReadProgress.ReadEof)` and emits no
  `NetReceiveNonblocking` event. The host effect row remains `[Net]`; the
  absence assertion is specifically about the operation call.
- why: the paired inputs vary only the effective window, distinguishing the
  checked zero-window result from a host-level would-block result.

### surface/ffi-io/nonblocking-datagram-zero-window-is-invalid-bounds

- promise class: durable invariant.
- spec: §1.13.4 and §1.13.1.
- given: on a live empty loopback datagram socket, call
  `receive_datagram_nonblocking` with a positive effective window and a
  bounded observation, then with a well-formed zero effective window.
  Record separately whether each call emits a
  `NetDatagramReceiveFromNonblocking` host-operation event.
- expect: the positive-window call returns `Ok (Nonblocking.WouldBlock)`
  and emits one host-operation event. The zero-window call returns
  `Err ResourceError.InvalidBounds` and emits no
  `NetDatagramReceiveFromNonblocking` event. The host effect row remains `[Net]`;
  the absence assertion concerns the operation call.
- why: datagrams have no EOF outcome, so zero effective window is an
  admission error, distinct from an empty queue's `WouldBlock`.

### surface/ffi-io/nonblocking-would-block-leaves-blocking-receive-unchanged

- promise class: durable invariant.
- spec: §1.13.4 and the existing blocking receive contract in §1.13.
- given: under `Net Unix` and `FS FullAccess`, use one live connected stream with
  no queued bytes. First call
  `receive_socket_nonblocking` with a positive window and a bounded
  observation; it returns `WouldBlock`. Without replacing or reacquiring the
  stream, start
  `receive_socket` with a positive window while the peer remains open and
  silent. Use a bounded schedule that sends a fixed byte sequence only after
  the blocking call is pending.
- expect: the nonblocking call returns `Ok (Nonblocking.WouldBlock)`.
  The blocking call remains pending until the peer writes, then returns
  `Ok (ReadProgress.ReadSome span n)` with exactly those bytes. It does not
  return `WouldBlock` or `ResourceHostIO (IOError.Other 11)`.
- why: the same resource and authority isolate per-call nonblocking from any
  persistent `O_NONBLOCK` posture change.

### surface/ffi-io/nonblocking-accept-exports-the-stream-lifetime-plan

- promise class: normative compatibility vector.
- spec: §1.13.4 and `71 §2.3`.
- given: export a checked target that acquires a listener with
  `with_socket_listener` and calls `with_socket_accept_nonblocking` with an
  empty body returning `Unit`. The target has no accepted-stream use beyond
  the bracket's release. Inspect the real checked target's `T` entry and
  compare with a control target that acquires and releases only the listener,
  without an accept operation.
- expect: the accepting target's delegated `ResourceLifetimeObligation`
  contains a `SocketStream` plan bound at
  `Successful(NetAcceptNonblocking, File)` with exactly
  `[(ResourceRelease, Target)]` in `require_same_at`. The no-accept control
  contains no `SocketStream` plan. This checks the checked export, not an
  external Ward monitor verdict.
- why: the accepted stream acquisition is the `File`-role result of
  `NetAcceptNonblocking`; listener use and accepted-stream settlement are
  separate resource identities.

## Provenance and evidence boundary

The existing expectations are grounded in Architect AC-0
`evt_2as5012690knp` and base Spec 38's progress, stream, datagram, and
bracket contracts. The new receive outcomes are grounded in PX12 Inc A
§1.13.4 and the corresponding base Spec 38 stream/datagram contracts, plus
first principles. No reference implementations were consulted; there was no
reference contact. All rows are authored expectations only. No tests,
builds, or official conformance-runner execution are claimed.
