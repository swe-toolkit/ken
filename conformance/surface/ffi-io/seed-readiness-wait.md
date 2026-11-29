# Readiness sets and deadline waits

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.16.
Architect AC-0: `evt_3jzm3s5nnjrrb`.
Architect clarification: `evt_3dp1jsk39tkcg`.
Parent: `26d97b31f91bad317759fa7ab23c520469f8e47a`.

This seed covers Inc A: `SocketStream`, `SocketListener`, and
`SocketDatagram`. Inc A includes `ChildExitedInterest` in the types but
refuses registration of a held `ChildProcess` as specified below.
ChildProcess registration support and the known-exit sweep are Inc B.

These are authored conformance expectations, not seed execution or
official conformance-runner results. The AC-0 was a reading ruling, and
implementation test evidence is not execution of this seed. No CI,
publication, or landing result is claimed.

## Shared setup

Use Strict imports from `Capability.System.Readiness` for the four
operations and four checked data types in §1.16. Use a declared `[FS]`
row for readiness operations; socket acquisition retains its `[Net]` row.
Use `Net Loopback` for IP socket fixtures. Run source cases through the
checked interpreter and host operation boundary. For deadline
observations, read `monotonic_now` and construct `Deadline` values in the
same process; compare outcomes, not timestamps from separate runs.

A successful wait returns `Ok ReadinessExpired` or
`Ok (ReadinessReady head tail)`. A refusal is a `ResourceError`; do not
reclassify a typed refusal as expiry. Unless a case says otherwise, use
`LevelTriggered` and a live readiness set.

## Effect and socket readiness

### `surface/ffi-io/readiness-operations-visit-fs`

- promise class: durable invariant.
- spec: §1.16.1; `36 §1.4`.
- given: for each readiness operation, call it in a client that already
  has the set and any member as parameters. Compare a client with
  `visits [FS]` to the otherwise identical client with only `FS` removed.
  Keep socket acquisition in a separate `Net` operation.
- expect: the `[FS]` clients accept; each omission is rejected by the
  effect-escape check. Socket acquisition still requires `Net`.
- why: the set adds no authority or effect row beyond `[FS]`.

### `surface/ffi-io/readiness-two-stream-pairs-select-only-ready-second`

- promise class: durable invariant.
- spec: §1.16.2–1.16.3.
- given: create two independent loopback stream pairs. Register one end
  of the first pair at tag `1` and one end of the second at tag `2`, both
  with `ReadableInterest`. Leave the first peer idle and send bytes from
  the second peer before waiting with a future same-process deadline.
- expect: the wait returns exactly
  `Ok (ReadinessReady (MemberReady 2 ReadableInterest) [])`.
  It does not return tag `1` or expiry.
- control: the first registration is present but not ready; the second
  alone is ready. A readiness algorithm that selects the first registered
  member fails this observation.
- why: registration order cannot substitute for readiness.

### `surface/ffi-io/readiness-events-are-sorted-by-tag`

- promise class: durable invariant.
- spec: §1.16.2–1.16.3.
- given: register two stream members in order tag `9`, then tag `3`, with
  `ReadableInterest`; make both readable before the wait.
- expect: one non-empty ready result whose head is
  `MemberReady 3 ReadableInterest` and whose tail is
  `[MemberReady 9 ReadableInterest]`.
- why: the result is non-empty and events are in ascending tag order,
  independent of registration order.

### `surface/ffi-io/readiness-listener-readable-means-accept-will-not-block`

- promise class: durable invariant.
- spec: §1.16.2.
- given: create a loopback listener, connect a peer, and leave the
  connection queued for acceptance. Register the listener with
  `ReadableInterest`; wait before calling accept.
- expect: `Ok (ReadinessReady (MemberReady 4 ReadableInterest) [])`.
  The subsequent accept returns without blocking.
- why: listener readability means accept can return.

### `surface/ffi-io/readiness-datagram-readable-and-writable`

- promise class: durable invariant.
- spec: §1.16.2.
- given: bind loopback datagram receiver and sender sockets. Register the
  sender at tag `2` with `WritableInterest` and the receiver at tag `4`
  with `ReadableInterest`; send a non-empty datagram to the receiver
  before waiting.
- expect: `ReadinessReady` with head
  `MemberReady 2 WritableInterest` and tail
  `[MemberReady 4 ReadableInterest]`.
- why: datagrams admit both specified interests; the sender is writable
  and the receiver has data.

### `surface/ffi-io/readiness-stream-writable-interest-is-reportable`

- promise class: durable invariant.
- spec: §1.16.2.
- given: register a connected stream at tag `6` with `WritableInterest`
  while its send operation will not block; wait with a future deadline.
- expect: `Ok (ReadinessReady (MemberReady 6 WritableInterest) [])`.
- why: stream writability is an admitted interest distinct from
  readability and peer closure.

### `surface/ffi-io/readiness-stream-peer-close-is-reportable`

- promise class: durable invariant.
- spec: §1.16.2.
- given: register a connected stream at tag `5` with
  `PeerClosedInterest`, then close its peer before waiting.
- expect: `Ok (ReadinessReady (MemberReady 5 PeerClosedInterest) [])`.
- gap: this does not witness `EPOLLERR` alone. The spec records that no
  deterministic loopback fixture produces that mask without `EPOLLHUP`
  or the registered bit.
- why: peer closure is a distinct stream interest; its report is not
  inferred from a readable or writable registration.

### `surface/ffi-io/readiness-level-triggered-repeats-until-consumed`

- promise class: durable invariant.
- spec: §1.16.2.
- given: queue bytes on a registered readable stream. Wait twice without
  receiving the bytes, then receive them and wait again to a future
  deadline.
- expect: both first waits report the same readable tag; after the bytes
  are consumed, the later wait expires rather than reporting stale
  readiness.
- why: `LevelTriggered` remains ready while the corresponding receive
  can return; waiting does not consume the socket data.

## Deadline, release, and authority

### `surface/ffi-io/readiness-empty-set-expires-no-earlier-than-deadline`

- promise class: durable host-behavior invariant.
- spec: §1.16.3; §1.15.
- given: open an empty readiness set. In one process, read `now`, choose
  a same-clock deadline `d` later than `now`, wait, then read the clock
  again.
- expect: the result is `Ok ReadinessExpired`, not a `ResourceError`;
  the post-wait reading is at or past `d`. It never expires before `d`.
- why: expiry is the typed outcome constructor and uses the same
  monotonic clock.

### `surface/ffi-io/readiness-past-deadline-polls-once`

- promise class: durable invariant.
- spec: §1.16.3.
- given: queue bytes on a registered stream, read `now` in the same
  process, and wait with deadline `d = now`. Run an otherwise identical
  control with no queued bytes. Record each `epoll_wait` call and timeout.
- expect: the ready program returns its member event even though the
  first wait-clock reading is at or past `d`; the no-data control returns
  `Ok ReadinessExpired`. Each first iteration calls `epoll_wait` once
  with timeout zero and does not poll again.
- why: an already-expired deadline does not hide readiness present at
  entry, while an empty poll expires.

### `surface/ffi-io/readiness-release-is-reported-once`

- promise class: durable invariant.
- spec: §1.16.2–1.16.3.
- given: register a stream under tag `7`, release the stream through its
  own bracket, then wait. Wait a second time without deregistering.
- expect: the first wait returns exactly
  `Ok (ReadinessReady (MemberReleased 7) [])`; the released registration
  is retired and is not reported again.
- why: registration observes but does not own the member, and release is
  reported once.

### `surface/ffi-io/readiness-set-release-does-not-release-members`

- promise class: durable resource-lifetime invariant.
- spec: §1.16.1–1.16.2.
- given: register a live stream in a readiness set, then release the set
  through its bracket while keeping the stream's own bracket active.
- expect: the set and its registrations are dropped; the stream remains
  usable until its own bracket releases it.
- why: a readiness set owns its epoll resource, not its registered members.

### `surface/ffi-io/readiness-revocation-precedes-release-sweep`

- promise class: durable authority invariant.
- spec: §1.16.2–1.16.3; `62 §4.1`.
- given: register live stream members A and B. Release A, then revoke
  B's originating grant out of band while the set grant remains live.
  Wait; then deregister B and wait again.
- expect: the first wait returns
  `Err (ResourceHostIO IOError.Revoked)` before a syscall, sweep result,
  or retirement; A remains registered. Deregistering B returns `Ok Unit`
  because deregistration admits only the set. The next wait returns
  `Ok (ReadinessReady (MemberReleased tagA) [])`.
- why: every live member is re-admitted before any sweep result or
  retirement, while a released candidate has no live token to admit.

### `surface/ffi-io/readiness-registration-admits-before-syscall`

- promise class: durable authority invariant.
- spec: §1.16.2; `62 §4.1`.
- given: at the host-operation boundary, use a harness to present a
  released set, a released member, and an otherwise valid member whose
  originating grant has been revoked. Record `epoll_ctl` calls.
- expect: the released set and member return `Closed`; the revoked member
  returns `ResourceHostIO IOError.Revoked`. None calls `epoll_ctl`.
- why: registration admits the set and member before the host syscall.

### `surface/ffi-io/readiness-registration-fit-and-inc-a-boundary`

- promise class: durable invariant.
- spec: §1.16.2.
- given: against a live set, try these cases after valid resource
  admission:
  - `SocketListener` with `WritableInterest`;
  - `SocketDatagram` with `PeerClosedInterest`;
  - `SocketStream` with `ChildExitedInterest`;
  - a held `ChildProcess` with `ChildExitedInterest` in Inc A;
  - each other nonregistrable kind named in §1.16.2.
- expect: the first three return `ResourceHostIO IOError.InvalidInput`;
  `ChildProcess` returns `ResourceHostIO IOError.Unsupported` in Inc A.
  The remaining nonregistrable kinds also return `Unsupported`.
  None reaches `epoll_ctl`.
- why: interest-fit errors differ from unsupported kinds, and the
  presence of `ChildExitedInterest` does not pull Inc B into Inc A.

### `surface/ffi-io/readiness-registration-rejects-duplicates`

- promise class: durable invariant.
- spec: §1.16.2.
- given: in one set, register member A at tag `1`, then try member B
  at tag `1`; in a fresh set, register member A at tag `1`, then try
  member A again at tag `2`.
- expect: the first registration succeeds; each duplicate returns
  `ResourceHostIO IOError.AlreadyExists` before `epoll_ctl`. A distinct
  member at a distinct tag is accepted.
- why: tags and member identities are independently unique per set.

### `surface/ffi-io/readiness-deregister-distinguishes-unknown-and-stale`

- promise class: durable invariant.
- spec: §1.16.2.
- given: deregister a never-registered tag. Separately register a stream,
  release it, and deregister its stale tag before waiting; observe host
  `epoll_ctl` calls. Finally, wait on that set.
- expect: the unknown tag returns
  `Err (ResourceHostIO IOError.NotFound)`. Deregistering the stale tag
  returns `Ok Unit`, skips `EPOLL_CTL_DEL`, and the later wait does not
  report that member.
- why: unknown tags differ from stale registrations, which can be
  removed without acting on a released member.

### `surface/ffi-io/readiness-invalid-deadline-is-invalid-input`

- promise class: durable invariant.
- spec: §1.16.3; §1.15.
- given: with an admitted set, call `readiness_wait` separately using
  `Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant -1)` and
  `Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant (2^64))`.
  Record `epoll_wait` calls.
- expect: each returns `Err (ResourceHostIO IOError.InvalidInput)`
  and makes no `epoll_wait` call.
- why: the deadline domain is checked before polling.

### `surface/ffi-io/readiness-interrupted-wait-is-not-retried`

- promise class: durable invariant.
- spec: §1.16.3.
- given: a host syscall fixture makes the readiness wait's
  `epoll_wait` return `EINTR` once; record the call count.
- expect: the wait returns `Err (ResourceHostIO IOError.Interrupted)`
  after exactly one call, without retrying or converting the
  interruption to expiry.
- why: this slice specifies no interrupted-wait retry policy.

## Native refusal

### `surface/ffi-io/readiness-native-build-refuses-by-typed-cause`

- promise class: normative compatibility vector.
- spec: §1.16.4.
- given: native-build a program using the readiness interface. In the
  same suite, build and run the existing stream-only control from
  `seed-stream-socket.md`.
- expect: the readiness program refuses with `N0001` (`native.fragment`,
  `LoweringCause::Fragment`) and a reason containing
  `is a represented unavailable lane`, naming a readiness `FSOp` code
  from 2305 through 2308. The stream-only control builds and runs.
- why: the four Inc A operations are represented but unavailable on the
  native lane; the control rules out blanket refusal of socket programs.

## Evidence boundary

The approved §1.16 and Architect clarification define this seed's
expectations. In particular, the released-A/revoked-B wait order and the
single initial zero-timeout poll follow clarification
`evt_3dp1jsk39tkcg`, which supersedes the corresponding AC-0 details.
The `EPOLLERR`-only mask remains an explicit un-witnessed gap; no case
claims to cover it. The seed is authored only. It has not been run
through the official conformance runner; no CV tests or builds were run,
and no CI, publication, or landing result is claimed.
