# Readiness sets and deadline waits

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §1.16.
Architect AC-0: `evt_3jzm3s5nnjrrb`.
Architect clarification: `evt_3dp1jsk39tkcg`.
Pipe readiness AC-0: `evt_19ctvagpefsh7`.
Pipe readiness Spec child: `938b77b5a332c6907835e927a0d895156c635edb`.
PX12-NONBLOCKING Inc B AC-0: `evt_432fk9wq6jk7r`.
PX12-NONBLOCKING Inc B Spec child: `dc5932e377d8de59521d13f47f139c67b7cfdb40`.
Inc B base: `0a9a3b6eb2c7c59f9d4530a00419949d46f1d3c7`.
PX12-EVENTFD Architect AC-0: `evt_xxtdvmd7w3sq` on exact base
`1b9e29428e82068bba9b8f8b4568590cec13b887`.
PX12-TIMERFD Architect AC-0: `evt_7qge9qddm64f8` on exact base
`fffe42d9f6a530573ec131d62b4ca9b67f10dfea`.
PX12-SIGNALFD Architect AC-0: `evt_3rtqj6cb0hpae` on exact base
`3ac4e7e754d17346235a9fd9a82b757d57b2897d`.
Parent: `26d97b31f91bad317759fa7ab23c520469f8e47a`.

This seed retains the Inc A socket cases and `PX12-PIPE-READINESS`
`PipeRead`/`PipeWrite` cases. It adds PX12-NONBLOCKING Inc B's socket
modes and one-shot re-arm; the separate `seed-readiness-wait-child.md`
covers Inc B child members. `PX12-EVENTFD` adds `EventCounter`, and
`PX12-TIMERFD` adds `MonotonicTimer`; both admit `ReadableInterest` in all
three modes. `PX12-SIGNALFD` adds `SignalClaim` with the same fit and modes;
its signal-specific cases are in `seed-signal-claim.md`. The counter's
readiness, release, invalid-input, overflow and native-parity cases follow.
Timer behavior and parity are in `seed-monotonic-timer.md`. `PipeRead`
admits `ReadableInterest` and `PeerClosedInterest`; `PipeWrite` admits
`WritableInterest`. Both pipes remain `LevelTriggered`-only. The five
readiness-set operations, including `ReadinessRearm`, are `NativeTested`.
`RT-NATIVE-EVENT-COUNTER-TIMER-PARITY` adds native Counter in increment A
and Timer in increment B (Architect AC-0 `evt_62tcbtq7edt3c`). This does
not promote other operations. The EdgeTriggered/OneShot first-event
case is in `seed-readiness-native-first-event.md`.

These are authored conformance expectations, not seed or official
conformance-runner results. AC-0 is a reading ruling, not implementation
or runner evidence. No CI, publication, or landing result is claimed.

## Shared setup

Use Strict imports from `Capability.System.Readiness` for the five
readiness-set operations, the three `EventCounter` operations, the four
checked readiness data types, and its re-export of the prelude
`Nonblocking` identity. Use a declared `[FS]` row for readiness operations;
socket acquisition retains its `[Net]` row.
Use `Net Loopback` for IP socket fixtures. Run source cases through the
checked interpreter and host operation boundary. For deadline
observations, read `monotonic_now` and construct `Deadline` values in the
same process; compare outcomes, not timestamps from separate runs.

A successful wait returns `Ok ReadinessExpired` or
`Ok (ReadinessReady head tail)`. A refusal is a `ResourceError`; do not
reclassify a typed refusal as expiry. Unless a case says otherwise, use
`LevelTriggered` and a live readiness set.

## Effect, socket, pipe, and EventCounter readiness

### `surface/ffi-io/readiness-operations-visit-fs`

- promise class: durable invariant.
- spec: §1.16.1, §1.16.5; `36 §1.4`, `§2.5`.
- given: for each of the five readiness-set operations and three
  `EventCounter` operations, call each in a client with its required resources.
  For `EventCounter`, use `NoAccess` and no resource grant. Compare a client
  with `visits [FS]` to the otherwise identical client with only `FS`
  removed. Keep socket acquisition in a separate `Net` operation.
- expect: the `[FS]` clients accept; each omission is rejected by the
  effect-escape check. The no-grant `EventCounter` client accepts. Socket
  acquisition still requires `Net`.
- why: under `36 §2.5`, the declared `HostIO a` result supplies its `Auth`
  index, so the source signature adds no `Cap a` parameter. The host
  operations need no outside grant; `[FS]` remains an effect bound, not a
  source of authority.

### `surface/ffi-io/event-counter-nonblocking-reuses-stream-identity`

- promise class: normative compatibility vector.
- spec: `38 §1.13.4` and `§1.16.5`.
- given: use two fresh Strict clients. Client A imports `Nonblocking` and
  `event_counter_take` from `Capability.System.Readiness`. Client B imports
  `Nonblocking` from `Capability.Net.Stream` and `event_counter_take` from
  `Capability.System.Readiness`. Each defines:

  ```ken
  proc take_as_nonblocking (a : Auth)
      (counter : Resource ResourceKind.EventCounter)
    : HostIO a (Result ResourceError (Nonblocking UInt64)) visits [FS] =
      event_counter_take a counter
  ```
- expect: both checked clients accept. `Capability.System.Readiness`
  exports the `Nonblocking` identity; in Client B, the Stream-imported
  type unifies with the `EventCounter` operation result. No duplicate or
  wrapper family
  is needed.
- why: `Capability.System.Readiness` re-exports the prelude `Nonblocking`
  identity, so `EventCounter` outcomes compose with existing Stream clients.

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

### `surface/ffi-io/readiness-registration-modes-use-socket-allow-list`

- promise class: normative compatibility vector.
- spec: §1.16.2.
- given: at the host-operation boundary, use fresh sets and tags for
  `SocketStream` with `ReadableInterest`, `WritableInterest` and
  `PeerClosedInterest`; `SocketListener` with `ReadableInterest`; and
  `SocketDatagram` with `ReadableInterest` and `WritableInterest`. Register
  each fitted pair with both `EdgeTriggered` and `OneShot`; record the
  `EPOLL_CTL_ADD` mask and report mask.
- expect: all twelve registrations return `Ok Unit`. Each Edge mask is
  the interest bit plus `EPOLLET`; each OneShot mask is the interest bit
  plus `EPOLLONESHOT` without `EPOLLET`. Report masks remain exactly
  `EPOLLIN`/`EPOLLERR`/`EPOLLHUP` for Readable,
  `EPOLLOUT`/`EPOLLERR`/`EPOLLHUP` for Writable, and
  `EPOLLRDHUP`/`EPOLLERR`/`EPOLLHUP` for PeerClosed.
- why: the mode changes registration behavior, not interest identity or
  report classification.

### `surface/ffi-io/readiness-mode-and-rearm-wire-identities`

- promise class: normative compatibility vector.
- spec: §1.16.1.
- given: at the canonical request boundary, use a valid ReadinessRegister
  request and vary only its mode byte. Round-trip the three known modes and
  feed raw requests for every possible `u8` mode byte. Also encode a
  `ReadinessRearm` request for tag `0x1234` and observe its host-operation
  code, request tag, and success reply.
- expect: mode bytes `0`, `1`, and `2` denote `LevelTriggered`,
  `EdgeTriggered`, and `OneShot` respectively; every other byte returns
  `EffectTraceWireError` without coercion. `ReadinessRearm` is host op
  `0x0905`, uses canonical request tag `69` followed by the `u16` tag,
  and returns the same unit reply shape as `ReadinessDeregister`.
- why: mode and re-arm identities are fixed parts of the host contract.

### `surface/ffi-io/event-counter-wire-identities-and-replies`

- promise class: normative compatibility vector.
- spec: `38 §1.16.1` and `§1.16.5`.
- given: at the canonical request boundary, encode and decode
  `EventCounterOpen`, `EventCounterAdd { amount: 3 }`, and
  `EventCounterTake` requests with their required resource inputs. Inspect
  the resulting operation codes, request tags, and payloads. Decode valid
  and invalid reply shapes for each operation.
- expect: `EventCounterOpen`, `EventCounterAdd`, and `EventCounterTake`
  use host codes `0x0906`, `0x0907`, and `0x0908` (2310, 2311, and
  2312), with request tags 70, 71, and 72 respectively. Open has no
  resource input or request operand; Add and Take bind `Target(counter)`.
  Take has no request operand. Add encodes its `u64` amount after its
  request tag. The wire and catalog kind tag for
  `ResourceKind.EventCounter` is 11.
- expect: Open decodes `ResourceAcquired` with kind
  `ResourceKind.EventCounter`. Add
  accepts `Unit` or `WouldBlock` (reply tag 21). Take accepts
  `CanonicalReplyV1::EventCount(u64)` (reply tag 22) or `WouldBlock`
  (reply tag 21). `WouldBlock` is refused for Open, `EventCount` is
  refused for Open and Add, and `Unit` is refused for Open and Take. Do
  not pin a diagnostic for malformed reply shapes.
- why: the appended request and kind identities remain distinct, and
  nonblocking replies are admitted only for the operations that specify
  them. The value reply is reserved for Take, not aliased to another tag.

### `surface/ffi-io/monotonic-timer-wire-identities-and-replies`

- promise class: normative compatibility vector.
- spec: `38 §1.16.4–§1.16.6`.
- given: at the canonical request boundary, encode and decode
  `MonotonicTimerOpen`, `MonotonicTimerArm`, `MonotonicTimerDisarm` and
  `MonotonicTimerTake`. Use first values `Some(123)` and `None`, and
  period values `None`, `Some(None)` and `Some(Some(10))`. Inspect
  operation codes, request tags, resource inputs and payloads. Decode
  valid and invalid reply shapes.
- expect: Open uses code `0x0909` (2313), tag 73, and no resource input
  or request operand. Arm uses `0x090A` (2314), tag 74 and
  `Target(timer)`, with `first: Option<u64>` followed by
  `period: Option<Option<u64>>`. Disarm uses `0x090B` (2315), tag 75,
  and `Target(timer)`; Take uses `0x090C` (2316), tag 76, and
  `Target(timer)`. The kind catalog tag for `ResourceKind.MonotonicTimer`
  is 12. The nested period options retain distinct wire shapes.
- expect: Open accepts `ResourceAcquired` with kind `MonotonicTimer`;
  Arm and Disarm accept `Unit`; Take accepts `EventCount(u64)` or
  `WouldBlock`. The unchanged EventCount reply tag 22 is admitted only
  for `EventCounterTake` and `MonotonicTimerTake`. The WouldBlock reply
  tag 21 is admitted for `EventCounterAdd`, `EventCounterTake` and
  `MonotonicTimerTake`, not for Open, Arm or Disarm. Do not pin a
  diagnostic for malformed shapes.
- control: the adjacent EventCounter wire case keeps its existing codes,
  request tags and kind tag.
- why: the timer appends four identities while reusing the existing count
  and empty-read replies only for take operations.

### `surface/ffi-io/signal-claim-wire-identities-and-replies`

- promise class: normative compatibility vector.
- spec: `38 §1.16.4` and `§1.16.7`.
- given: at the canonical request boundary, encode and decode
  `SignalClaimOpen { signals }` and `SignalClaimTake`. Encode and decode
  Open's `ResourceAcquired` reply with kind `ResourceKind.SignalClaim`.
  Exercise each of the five `SignalV1` reply values through
  `SignalReceived` and test reply admission for both operations.
- expect: Open and Take use codes `0x090D` and `0x090E` (2317 and 2318),
  with request tags 77 and 78. Open has no resource input; Take binds
  `Target(claim)`. Open's canonical request carries a `u8` set whose bit `i`
  names the `SignalV1` constructor at index `i`; `[User1]` is bit 2. Take has
  no request operand. Open accepts `ResourceAcquired`; its resource-kind
  field encodes `ResourceKind.SignalClaim` as byte 13 and decodes byte 13
  as that kind (see the [wire codec]). The `SignalReceived` reply uses tag 23
  and indices 0 through 4 for `Hangup`, `Interrupt`, `User1`, `User2` and
  `Terminate`.
- expect: `SignalReceived` and `WouldBlock` are admitted only for
  `SignalClaimTake`; Open refuses both. Take refuses `ResourceAcquired`.
  `SignalClaimOpen` refuses `SignalReceived`, and reply index 5 is malformed.
  Do not pin a diagnostic for malformed reply shapes.
- why: these appended request and reply identities stay distinct; an empty
  read is meaningful only for Take, and a typed signal reply is never aliased
  to another operation.

### `surface/ffi-io/signal-claim-native-c-abi`

- promise class: normative compatibility vector.
- spec: `38 §1.16.4` and `§1.16.7`; record and reply layout from the
  [host C ABI catalog], dispatch boundary from the [native C dispatcher].
- given: use a C fixture linked at the native executable ABI on Linux, not a
  Ken `foreign` API. For each of `SIGHUP`, `SIGINT`, `SIGUSR1`, `SIGUSR2` and
  `SIGTERM` (indices 0–4 in that order), start a separate single-threaded
  fixture process with no pending signals. Use the native startup's valid
  ABI hashes and a fresh writable root to initialize the invocation via
  `ken_host_invocation_v1_init`. Pass its returned opaque context to
  `ken_host_dispatch_v1` with code `0x090D` and the aligned
  `SignalClaimOpenRequestV1` record of size 8 with
  `uint64_t signals = 1 << index`, and an aligned `HostReplyV1` buffer.
- expect: Open dispatch succeeds and the reply represents
  `ResourceAcquired` for the signal claim. Save the opaque claim token from
  `detail`. Use that exact token in the aligned `SignalClaimRequestV1`
  record of size 8 (`uint64_t claim`) for all subsequent calls with code
  `0x090E`. Use the linked ABI's conventions to interpret dispatch status
  and generic acquired/error replies; their numbers are not expectations
  here. The C Open reply carries the token, not a separate kind field;
  the adjacent wire case checks the `SignalClaim` kind tag 13.
- expect: the first Take, before any delivery, dispatches successfully
  and returns reply tag 14, zero detail and `bytes.len = 0`. On the same
  thread after Open and the quiet Take, use `raise` to deliver the current
  fixture's signal to itself. The next Take dispatches successfully and
  returns tag 15, detail equal to the current index, and `bytes.len = 0`.
  One more Take succeeds and returns tag 14 with zero detail and no bytes.
  Clean up with `ken_host_invocation_v1_destroy`. Compare named fields,
  not padding, pointer values, or internal request representations.
- control: in a fresh invocation dispatch Open with the same C record
  size and `signals = 256`. Expect malformed-request refusal at dispatch,
  not unavailability or a successful dispatch carrying a host error. An
  otherwise identical Open with `signals = 0` dispatches successfully
  with a host `InvalidInput` reply (surfaced as `ResourceHostIO
  IOError.InvalidInput` in §1.16.7). This distinguishes rejection from
  truncation to an empty set without comparing numeric dispatch statuses.
  Open with `signals = 4` and a quiet Take on its token still succeed.
- control: run the shared [stream exchange control] without signal claims.
- why: a valid Open returns the token that makes a valid Take possible;
  refusal of either call, a wrong signal index, or an incorrect empty-read
  tag is visible through the C ABI.

### `surface/ffi-io/event-counter-native-c-abi`

- promise class: normative compatibility vector (increment A).
- spec: `38 §1.16.5`.
- given: check C catalog/probe layout, operation admission and canonical
  decoding independently for Open (`0x0906`, `UnitRequestV1`), Add
  (`0x0907`, `EventCounterAddRequestV1 { counter, amount }`) and Take
  (`0x0908`, `EventCounterTakeRequestV1 { counter }`). Use a nonzero
  counter and test Add with `0`, `1`, and `2^64-1` at the decoder.
- expect: all are `native`; each request has the named `uint64_t` fields
  in order, with `Target(counter)` for Add and Take and no resource input
  for Open. Add preserves each full-width amount in the canonical
  request. Admission and endpoint rejection belong to the executor.
- expect: reifying `EventCount(n)` produces `HostReplyV1` tag 16 and
  detail equal to `n`, including for a value above `i64::MAX`. Take
  decodes it into the checked `Completed` with the unsigned child;
  C WouldBlock tag 14 selects the nullary `WouldBlock`. With the same
  valid count reply, Open and Add refuse it as malformed. C tag 22
  substituted for 16 also refuses for Take. The wire row above separately
  retains tag 22 for canonical EventCount.
- control: Open accepts the resource reply of the checked kind; Add
  accepts Unit as `Completed MkUnit` and C tag 14 as `WouldBlock`.
  WouldBlock is not admitted for Open.
- why: these vectors distinguish the C and wire namespaces, keep reply
  admission operation-local, and exercise unsigned rather than signed
  count lowering.

### `surface/ffi-io/readiness-edge-triggered-reports-transitions`

- promise class: durable invariant.
- spec: §1.16.2.
- given: register a connected stream with `ReadableInterest` and
  `EdgeTriggered` at tag `1`. Have its peer write fixed bytes `A` and `B`
  in separate writes before waiting. Wait once, then wait again near a
  same-process deadline without receiving. Use a one-byte window with
  `receive_socket_nonblocking`, wait again, drain to
  `Nonblocking.WouldBlock`, have the peer write `C`, and wait again.
- expect: the first wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`. The second
  and post-partial-read waits return `Ok ReadinessExpired`, despite unread
  data. The one-byte receive returns
  `Ok (Nonblocking.Completed (ReadProgress.ReadSome span 1))` for byte
  `A`; draining consumes `B` and ends with `Ok (Nonblocking.WouldBlock)`.
  After the new arrival, the next wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`.
- control: `readiness-level-triggered-repeats-until-consumed` reports
  again while unread data remains.
- why: edge readiness reports a transition after registration or the last
  report, not every wait while a socket remains ready.

### `surface/ffi-io/readiness-one-shot-requires-rearm`

- promise class: durable invariant.
- spec: §1.16.2.
- given: keep a readiness set outside a connected stream's bracket.
  Register the stream with `ReadableInterest` and `OneShot` at tag `1`.
  Call `readiness_rearm` once while the registration is already armed.
  Have the peer write `A` and wait. The peer writes `B`; wait again
  without receiving. Re-arm the tag, wait with the data undrained, release
  the stream, then wait twice without deregistering.
- expect: re-arming the already-armed tag returns `Ok Unit`. The first
  wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; the next
  returns `Ok ReadinessExpired`. Re-arm returns `Ok Unit`, and the next
  wait returns the same `MemberReady` event with data unread. After stream
  release, the first wait returns exactly
  `Ok (ReadinessReady (MemberReleased 1) [])`; the next expires.
- why: one-shot uses the existing event constructor, rearms without a
  drain, and still reports release after the one-shot has fired.

### `surface/ffi-io/readiness-rearm-rejects-level-mode`

- promise class: durable invariant.
- spec: §1.16.2.
- given: register a live stream at a fresh tag with `LevelTriggered`;
  call `readiness_rearm` on that tag and observe `EPOLL_CTL_MOD` calls.
- expect: re-arm returns `ResourceHostIO IOError.InvalidInput` before
  `EPOLL_CTL_MOD`; its event bindings contain only `(Target, set)`.
- why: re-arm applies only to a one-shot registration.

### `surface/ffi-io/readiness-rearm-rejects-edge-mode`

- promise class: durable invariant.
- spec: §1.16.2.
- given: register a live stream at a fresh tag with `EdgeTriggered`;
  call `readiness_rearm` on that tag and observe `EPOLL_CTL_MOD` calls.
- expect: re-arm returns `ResourceHostIO IOError.InvalidInput` before
  `EPOLL_CTL_MOD`; its event bindings contain only `(Target, set)`.
- why: edge-triggered members are not one-shot registrations.

### `surface/ffi-io/readiness-rearm-unknown-tag-is-not-found`

- promise class: durable invariant.
- spec: §1.16.2.
- given: call `readiness_rearm` on a never-registered tag in a live set.
  Separately, register a OneShot member, deregister its tag, and call
  `readiness_rearm` on that retired tag. Observe `EPOLL_CTL_MOD` calls.
- expect: both calls return `ResourceHostIO IOError.NotFound`, carry only
  the `(Target, set)` binding, and make no `EPOLL_CTL_MOD` call.
- why: an unknown tag is refused before re-arm reaches the member.

### `surface/ffi-io/readiness-rearm-stale-member-defers-to-sweep`

- promise class: durable invariant.
- spec: §1.16.2–1.16.3.
- given: register a one-shot stream, release it through its own bracket,
  then call `readiness_rearm` on the retained tag before waiting. Observe
  `EPOLL_CTL_MOD` calls and wait twice without deregistering.
- expect: re-arm returns `Ok Unit` without `EPOLL_CTL_MOD`; its event
  binding is exactly `[(Target, set)]`. The first wait reports exactly
  `MemberReleased tag`, and the next wait expires.
- why: the stale-member check precedes the re-arm syscall, and release is
  still reported once.

### `surface/ffi-io/readiness-rearm-revoked-originating-grant`

- promise class: durable authority invariant.
- spec: §1.16.2; `62 §4.1`.
- given: register a live one-shot stream under a valid originating grant.
  Revoke that grant out of band, then call `readiness_rearm`; observe
  `EPOLL_CTL_MOD` calls.
- expect: re-arm returns `ResourceHostIO IOError.Revoked` before
  `EPOLL_CTL_MOD`; its event bindings contain only `(Target, set)`.
- why: re-arm re-admits a live member's originating grant.

### `surface/ffi-io/readiness-child-edge-mode-refused`

- promise class: durable invariant.
- spec: §1.16.2.
- given: after valid admission, register a live held `ChildProcess` with
  `ChildExitedInterest` and `EdgeTriggered`. Record `epoll_ctl` calls and
  the registration event's resource bindings.
- expect: registration returns `ResourceHostIO IOError.InvalidInput`
  before `epoll_ctl`; the event binds only `(Target, set)`.
- control: `readiness-child-exit-preserves-wait-status` accepts the same
  child kind and interest with `LevelTriggered`.
- why: `ChildProcess` remains LevelTriggered-only for
  `ChildExitedInterest`; admitting `EventCounter`, `MonotonicTimer` or
  `SignalClaim` modes does not widen this separate kind.

### `surface/ffi-io/readiness-child-one-shot-mode-refused`

- promise class: durable invariant.
- spec: §1.16.2.
- given: after valid admission, register a live held `ChildProcess` with
  `ChildExitedInterest` and `OneShot`. Record `epoll_ctl` calls and the
  registration event's resource bindings.
- expect: registration returns `ResourceHostIO IOError.InvalidInput`
  before `epoll_ctl`; the event binds only `(Target, set)`.
- control: `readiness-child-exit-preserves-wait-status` accepts the same
  child kind and interest with `LevelTriggered`.
- why: `ChildProcess` remains LevelTriggered-only for
  `ChildExitedInterest`; admitting `EventCounter`, `MonotonicTimer` or
  `SignalClaim` modes does not widen this separate kind.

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

### `surface/ffi-io/readiness-registration-fit-and-nonregistrable-kinds`

- promise class: durable invariant.
- spec: §1.16.2.
- given: against a live set, try these cases after valid resource
  admission:
  - `SocketListener` with `WritableInterest`;
  - `SocketDatagram` with `PeerClosedInterest`;
  - `SocketStream` with `ChildExitedInterest`;
  - `FsHandle`, `Buffer`, `Mapping`, `SpawnPlan` and `ReadinessSet`.
- expect: the interest mismatches return `ResourceHostIO IOError.InvalidInput`;
  the remaining nonregistrable kinds return `IOError.Unsupported`.
  None reaches `epoll_ctl`. ChildProcess admission and its valid
  `ChildExitedInterest` registration are covered by the separate child seed.
- why: interest-fit errors differ from unsupported kinds; the unsupported
  inventory contains no kind admitted by §1.16.2.

### `surface/ffi-io/readiness-pipe-registration-fit-and-refusals`

- promise class: durable invariant.
- spec: §1.16.2.
- given: after valid resource admission, take distinct stdout and stderr
  `PipeRead` ends and the child's stdin `PipeWrite`. In a live set, register
  them at tags `1`, `2` and `3` with `ReadableInterest`, `PeerClosedInterest`
  and `WritableInterest` respectively. In independent live-set attempts
  with fresh tags, try every other interest after admission:
  - `PipeRead` with `WritableInterest` and `ChildExitedInterest`;
  - `PipeWrite` with `ReadableInterest`, `PeerClosedInterest` and
    `ChildExitedInterest`.
- expect: the fitted registrations return `Ok Unit` and add only `EPOLLIN`,
  `EPOLLRDHUP` and `EPOLLOUT` respectively. Each mismatch returns
  `ResourceHostIO IOError.InvalidInput` before `epoll_ctl`.
- why: admission widens only to the three ruled kind-interest pairs.

### `surface/ffi-io/readiness-pipe-modes-remain-level-triggered`

- promise class: durable invariant.
- spec: §1.16.2.
- given: after valid resource admission, first register a fitted
  `PipeRead` with `ReadableInterest` and `LevelTriggered` in a separate
  live set as a positive control. Then, in independent live-set attempts,
  try each of `EdgeTriggered` and `OneShot` with `PipeRead` using
  `ReadableInterest` and `PipeWrite` using `WritableInterest`.
- expect: each recognized non-`LevelTriggered` mode returns
  `ResourceHostIO IOError.InvalidInput` before `epoll_ctl`. The fitted
  `LevelTriggered` registrations remain accepted.
- why: `EventCounter`, `MonotonicTimer` and `SignalClaim` fit these modes
  because each has a nonblocking take. `PipeRead` and `PipeWrite` remain
  `LevelTriggered`-only; their transfer operations are not nonblocking.

### `surface/ffi-io/readiness-pipe-readable-selects-written-end`

- promise class: durable invariant.
- spec: §1.16.2–1.16.3.
- given: a child waits for EOF on stdin, writes `payload` only to stderr,
  and leaves stdout empty. Take stdout and stderr as distinct `PipeRead`
  ends. Register them with `ReadableInterest` at tags `1` and `2`, then
  wait with a future same-process deadline. Read tag `2` and deregister it;
  close stdin and wait again.
- expect: the first wait returns exactly
  `Ok (ReadinessReady (MemberReady 2 ReadableInterest) [])`; reading stderr
  yields `payload`. After the child exits, the second wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])` through
  writer-closed `EPOLLHUP`; reading stdout returns `ReadProgress.ReadEof`.
- why: readable reports select data, then report closure through the same
  interest after the last writer closes.

### `surface/ffi-io/readiness-pipe-readable-drains-before-eof`

- promise class: durable invariant.
- spec: §1.16.2.
- given: a child writes `payload` to stdout and exits. Register its taken
  stdout `PipeRead` with `ReadableInterest` at tag `1`; wait, then read
  until EOF.
- expect: the wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; reads return
  all remaining bytes as one or more `ReadProgress.ReadSome` results before
  `ReadProgress.ReadEof`.
- why: writer closure does not discard bytes still in the pipe.

### `surface/ffi-io/readiness-pipe-peer-closed-requires-last-writer`

- promise class: durable invariant.
- spec: §1.16.2–1.16.3.
- given: a child writes `payload` to stdout and then waits for EOF on
  stdin. Register stdout as `PipeRead` with `PeerClosedInterest` at tag `1`;
  wait to a future same-process deadline while the writer remains open. Then
  close stdin and wait again.
- expect: the first wait returns `Ok ReadinessExpired` despite queued
  data. After stdin closes and the child exits, the next wait returns
  `Ok (ReadinessReady (MemberReady 1 PeerClosedInterest) [])`; reads return
  `payload` before `ReadProgress.ReadEof`.
- why: a pipe never raises registered `EPOLLRDHUP`; `EPOLLHUP` reports
  peer closure only after every writer closes, not on data alone.

### `surface/ffi-io/readiness-pipe-peer-closed-waits-for-grandchild`

- promise class: durable invariant.
- spec: §1.16.2–1.16.3.
- given: a child launches a grandchild that inherits stdout and waits for
  EOF on inherited stdin, then exits. Keep the child bracket body active
  after `wait_child`; register its stdout `PipeRead` with
  `PeerClosedInterest` at tag `1`. Wait while the grandchild holds stdout,
  close the parent's stdin `PipeWrite`, then wait again.
- expect: the first wait returns `Ok ReadinessExpired`; after the
  grandchild closes stdout, the next returns
  `Ok (ReadinessReady (MemberReady 1 PeerClosedInterest) [])`.
- why: peer closure waits for every writer, including an inherited one.

### `surface/ffi-io/readiness-pipe-writable-is-page-bounded`

- promise class: durable host-behavior invariant.
- spec: §1.16.2.
- given: at the host-operation boundary, use a real pipe with a live reader
  that does not consume data and an admitted `PipeWrite` member. Register
  `WritableInterest` at tag `1`; after each readiness report, write a
  span of exactly `4,096` bytes. Repeat until a future same-process wait
  expires.
- expect: each ready result is exactly
  `Ok (ReadinessReady (MemberReady 1 WritableInterest) [])`; each following
  write returns `WriteProgress.Wrote` with count `4,096` without blocking.
  Once the pipe has no room, the wait returns `Ok ReadinessExpired`, not a
  writable event. Do not pin total pipe capacity.
- why: `EPOLLOUT` supplies room for the bounded write, not an unbounded one.

### `surface/ffi-io/readiness-pipe-reader-close-is-broken-pipe`

- promise class: durable invariant.
- spec: §1.16.2.
- given: a live child closes its stdin reader but keeps its bracket active,
  leaving the parent's `PipeWrite` resource live. Register it with
  `WritableInterest` at tag `1`, wait, then write a span of at most `4,096`
  bytes.
- expect: the wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 WritableInterest) [])` through
  `EPOLLERR` alongside `EPOLLOUT`; `write_pipe` on a nonempty span returns
  `Err (ResourceHostIO IOError.BrokenPipe)` without `SIGPIPE`.
- why: reader closure is reportable writability, and the write refuses at
  once rather than terminating the program.

### `surface/ffi-io/readiness-pipe-release-is-reported-once`

- promise class: durable resource-lifetime invariant.
- spec: §1.16.2–1.16.3.
- given: keep a readiness set outside a child bracket. Register taken
  stdout `PipeRead` with `ReadableInterest` at tag `1` and stdin `PipeWrite`
  with `WritableInterest` at tag `2`. First release them with
  `close_pipe_read` and `close_pipe_write`; repeat with the ends left open
  until child-bracket settlement. Wait after each release path, then wait a
  second time without deregistering.
- expect: each first wait returns exactly
  `Ok (ReadinessReady (MemberReleased 1) [MemberReleased 2])`. A second
  wait returns `Ok ReadinessExpired`; the set remains live.
- why: both explicit close and child-bracket settlement use
  `ResourceRelease` and the existing release sweep.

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

## EventCounter behavior

### `surface/ffi-io/event-counter-level-readiness-follows-count`

- promise class: durable invariant.
- spec: `38 §1.16.5` and `§1.16.2–3`.
- given: run the same checked call sequence through the interpreter and
  the real host operation boundary. Keep `with_event_counter` outside
  `with_readiness_set`, so the EventCounter opens before the set. Register
  the counter at tag `1` with `ReadableInterest` and `LevelTriggered`.
  With bounded future deadlines from the same process, wait before calling
  `event_counter_add`; add `3`, wait, call `event_counter_take` twice,
  and wait once more.
- expect: registration returns `Ok Unit`; the initial and final waits
  return `Ok ReadinessExpired`. The intervening wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`. Add returns
  `Ok (Nonblocking.Completed MkUnit)`. The first take returns
  `Ok (Nonblocking.Completed 3)`; the second returns
  `Ok (Nonblocking.WouldBlock)`.
- why: the same live member becomes ready on a positive count and ceases
  to be ready after the nonblocking take drains it to zero.

### `surface/ffi-io/event-counter-edge-triggered-reports-each-add`

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.5` and `§1.16.2`.
- given: on a real host `EventCounter`, keep its `with_event_counter`
  bracket and a readiness-set bracket live. Register tag `1` with
  `ReadableInterest` and `EdgeTriggered`. Call `event_counter_add` with
  `1`, wait, and wait again without taking. Call `event_counter_add` with
  `1` again without taking, wait, call `event_counter_take`, then wait
  again. Use bounded future deadlines from the same process.
- expect: registration returns `Ok Unit`; both adds return
  `Ok (Nonblocking.Completed MkUnit)`. The first wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; the next
  returns `Ok ReadinessExpired`. After the second add, the next wait
  returns exactly `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`.
  Take returns
  `Ok (Nonblocking.Completed 2)`, and the final wait expires.
- why: an admitted add is a new arrival and is reported even when the
  prior nonzero count was not drained. Taking the accumulated count
  restores the no-readiness state.

### `surface/ffi-io/event-counter-one-shot-requires-rearm`

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.5` and `§1.16.2`.
- given: on a real host `EventCounter`, keep its `with_event_counter`
  bracket and a readiness-set bracket live. Register tag `1` with
  `ReadableInterest` and `OneShot`. Call `event_counter_add` with `1`
  and wait; call it with `1` again without taking and wait; call
  `readiness_rearm`, wait, then call `event_counter_take`. Use bounded
  future deadlines from the same process.
- expect: registration returns `Ok Unit`; both adds return
  `Ok (Nonblocking.Completed MkUnit)`. The first wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; the second
  returns `Ok ReadinessExpired`. Re-arm returns `Ok Unit`; the next
  wait returns the same ready event. Take returns
  `Ok (Nonblocking.Completed 2)`.
- why: a second arrival does not re-arm a fired OneShot registration;
  explicit re-arm exposes its still-nonzero count.

### `surface/ffi-io/event-counter-admits-only-readable-interest`

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.5` and `§1.16.2`.
- given: at the host-operation boundary, use an admitted `EventCounter` and
  a live set. First register it with `ReadableInterest` and
  `LevelTriggered` as a positive control. In independent attempts with
  fresh tags, call `readiness_register` for `ResourceKind.EventCounter`
  with `WritableInterest`, `PeerClosedInterest`, and `ChildExitedInterest`,
  all after resource admission and with `LevelTriggered`. Record
  `epoll_ctl` calls.
- expect: Readable registration returns `Ok Unit` with `EPOLLIN`; its
  report mask intersects `EPOLLIN`, `EPOLLERR`, and `EPOLLHUP`. Each other
  interest returns `Err (ResourceHostIO IOError.InvalidInput)` before
  `epoll_ctl` and binds only `[(Target, set)]`, with no Member binding.
- why: `EventCounter` fits only `ReadableInterest`. The Writable refusal is
  by contract scope, not lack of a kernel EPOLLOUT condition: a fresh
  counter reports EPOLLOUT, outside the Readable report mask.

### `surface/ffi-io/event-counter-add-validates-amount-before-write`

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.5`.
- given: use separate admitted counters. On one counter, call
  `event_counter_add` with `3`, then attempt amount `0`; on another, call
  it with amount `2^64-1` at count zero. Record the backend write-call
  count for each invalid call. As a positive control, call it with amount
  `1` on a fresh counter.
- expect: both invalid adds return
  `Err (ResourceHostIO IOError.InvalidInput)` with zero write calls.
  The first counter's `event_counter_take` returns
  `Ok (Nonblocking.Completed 3)`; the second returns
  `Ok (Nonblocking.WouldBlock)`. The positive control returns
  `Ok (Nonblocking.Completed MkUnit)` and makes one write call.
- why: amount `0` and `2^64-1` are invalid before the syscall; amount
  `1` reaches the same admitted operation and completes.

### `surface/ffi-io/event-counter-overflow-is-would-block`

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.5` and `38 §1.13.4`.
- given: from count zero, call `event_counter_add` with `2^64-2`, call it
  with `1`, then call `event_counter_take` on a real host `EventCounter`.
  Run the same sequence in the interpreter and inspect
  only the three `Nonblocking` outcome constructors there.
- expect: on the host, the first add returns
  `Ok (Nonblocking.Completed MkUnit)`, the second returns
  `Ok (Nonblocking.WouldBlock)`, and take returns
  `Ok (Nonblocking.Completed 18446744073709551614)`, proving the failed
  add left the count unchanged. In the interpreter, the outcomes are
  respectively `Completed`, `WouldBlock`, and `Completed`; no large
  numeric result is asserted there.
- why: overflow is a nonblocking outcome, not an IOError, and it does
  not change the count.

### `surface/ffi-io/event-counter-released-resource-is-closed`

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.5` and `§1.16.2`.
- given: at the host-operation boundary, release an `EventCounter` and
  then present that released resource to `EventCounterAdd`, `EventCounterTake`,
  and `ReadinessRegister`. Record write, read, and `epoll_ctl` calls.
- expect: each operation returns `Err (ResourceError.Closed)` and makes
  no corresponding syscall.
- why: ordinary resource admission rejects a released counter before
  amount handling, reading, or readiness registration.

### `surface/ffi-io/event-counter-release-is-reported-once`

- promise class: durable resource-lifetime invariant.
- spec: `38 §1.16.5` and `§1.16.2–3`.
- given: keep a readiness set outside a `with_event_counter` bracket.
  Call `readiness_register` on its counter with `ReadableInterest`,
  `LevelTriggered`, and tag `1`, then let the bracket release it. Wait
  twice with bounded future deadlines without deregistering.
- expect: the first wait returns exactly
  `Ok (ReadinessReady (MemberReleased 1) [])`; the second returns
  `Ok ReadinessExpired`.
- why: closing the registered counter removes its descriptor, and the
  live set retires that released member after reporting it once.

## Native counter parity (increment A)

For a1–a3, use independent fresh counters and paired native/interpreter runs
of the same checked source with the same arguments. Compare stdout, stderr
and exit status, and require each run to satisfy its named outcome checks.
Retain `checked_event_counter_level_and_overflow_outcomes` by name as the
interpreter control.

### `surface/ffi-io/event-counter-native-add-take` (a1)

- promise class: durable lane parity.
- spec: `38 §1.16.5`.
- given: on a fresh counter add `3`, add `4`, take twice.
- expect: both adds complete with `MkUnit`; the first take returns
  `Completed 7`; the second returns `WouldBlock`. The success status
  requires the exact checked count `7`, not just the `Completed` shape.
- control: the same lowered take operation yields both the one-child
  and the nullary alternatives. Mutation MA changes only the native
  successful take count to `1`; the `7` assertion must fail. Restore
  the mutated emitter byte-identically.

### `surface/ffi-io/event-counter-native-readiness-and-drain` (a2)

- promise class: durable lane parity.
- spec: `38 §1.16.2–5`.
- given: register a fresh counter in a live `LevelTriggered` set with
  `ReadableInterest` and tag `1`; add `3`, wait to a bounded deadline
  from the same process, and independently call Take.
- expect: the wait reports `MemberReady 1 ReadableInterest`; Take
  returns `Completed 3`. Require both observations in both lanes.
- why: the tag and the counter value are separate outputs. Neither the
  tag nor the number of readiness reports serves as the drained count.

### `surface/ffi-io/event-counter-native-add-would-block` (a3)

- promise class: durable lane parity.
- spec: `38 §1.16.5`.
- given: use the admitted sequence in
  `event-counter-overflow-is-would-block`: from zero, add
  `0xffff_ffff_ffff_fffe`, add `1`, then take.
- expect: the first add is `Completed MkUnit`, the second is
  `WouldBlock`, and Take is `Completed` with the original full-width
  unsigned amount. Check the exact amount at the reply boundary as
  well as the checked outcome constructors in the paired client; do
  not require large fixed-width Ken arithmetic in the interpreter.
- why: an Add emitter that only implements the completed alternative
  fails this row; overflow cannot silently change the count.

## Evidence boundary

The approved §1.16 and Architect clarification define the existing
socket expectations. The pipe cases align with Pipe Readiness Spec child
`938b77b5a332c6907835e927a0d895156c635edb` and Architect AC-0
`evt_19ctvagpefsh7`. PX12-NONBLOCKING Inc B socket modes and re-arm follow
Architect AC-0 refresh `evt_432fk9wq6jk7r` and reviewed Spec child
`dc5932e377d8de59521d13f47f139c67b7cfdb40` on base
`0a9a3b6eb2c7c59f9d4530a00419949d46f1d3c7`. The separate child seed
covers Inc B child-member behavior. The `EventCounter` cases follow Architect
AC-0 `evt_xxtdvmd7w3sq` and AC-4 restatement `evt_4gtca9hssf5gq`
on exact base `1b9e29428e82068bba9b8f8b4568590cec13b887`. The Timer wire
rows follow PX12-TIMERFD Architect AC-0 `evt_7qge9qddm64f8` on exact base
`fffe42d9f6a530573ec131d62b4ca9b67f10dfea`. The native Counter and Timer
rows follow the adopted AC-0 `evt_62tcbtq7edt3c`. Timer C ABI and runtime
rows are in `seed-monotonic-timer.md`. The no-Cap declared-tree
interpretation follows Spec Leader clarification
`evt_4zfx21hef8pd8`. The released-A/revoked-B
wait order and single initial zero-timeout poll follow clarification
`evt_3dp1jsk39tkcg`, which supersedes the corresponding earlier AC-0
details. The `EPOLLERR`-only mask remains an explicit unwitnessed gap; no
case claims to cover it. SignalClaim wire expectations follow Architect AC-0
`evt_3rtqj6cb0hpae` and reviewed Spec child
`b15902e210af1a050c6dfeb558b8f0538d56b254` (`evt_4r87enpyvd1aj`) on base
`3ac4e7e754d17346235a9fd9a82b757d57b2897d`. The native signal case specifies
C dispatch inputs and observations; the internal request/reply vectors
remain implementation QA, not the conformance method. The authored C
fixture describes the required observations; no C client, tests, builds,
seed execution, CI, publication or landing result is claimed here.

[host C ABI catalog]: ../../../crates/ken-host/effect_abi_v1.catalog
[native C dispatcher]: ../../../crates/ken-host/src/abi_v1.rs
[wire codec]: ../../../crates/ken-host/src/effect_wire.rs
[stream exchange control]: seed-signal-claim.md#stream-exchange-control
