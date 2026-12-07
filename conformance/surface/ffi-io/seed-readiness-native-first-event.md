# Native first-event readiness for EdgeTriggered and OneShot

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §§1.15–1.16.4.
PX12 candidate base: `50a9c20265635f89a6d793ac79a1970c4f442fee`.
Spec correction child assembled with this seed:
`18689ad32a8cedce8ca6a12b7376e5c708a96e2f`.

These are authored conformance expectations, not official runner results.
No tests, official conformance execution, CI, publication, or landing are
claimed.

## Shared fixture

Use a native-eligible Unix-domain stream client. Keep the listener peer and
connected `SocketStream` live. Open one readiness set and register only that
stream, with `WritableInterest` and tag `1`. Use
`Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant (0 : Int))` for every
wait. Each wait's first clock reading is at or past that deadline and polls
once.

Register the stream first with `EdgeTriggered`; wait once and then wait again
without changing the socket. Deregister tag `1`, register the same stream with
`OneShot` at tag `1`, wait once and then wait again without changing the
socket. Do not call `ReadinessRearm` or any nonblocking socket operation in the
first-event client.

### `surface/ffi-io/readiness-native-first-event-modes`

- promise class: durable invariant.
- spec: `38 §1.15` and `§1.16.2–4`.
- given: run the shared first-event client with the checked interpreter and
  build and run the same source on the native lane.
- expect: both runs exit `0` and observe the same sequence. The first
  `EdgeTriggered` wait returns exactly
  `Ok (ReadinessReady (MemberReady 1 WritableInterest) [])`; its next wait
  returns `Ok ReadinessExpired`. After deregistration and `OneShot`
  registration, the first wait returns the same readiness event and the next
  wait returns `Ok ReadinessExpired`.
- why: the native lane reports the first readiness for both modes; it does
  not repeat an unchanged Edge event or report a fired OneShot registration
  before re-arm.

### `surface/ffi-io/readiness-native-one-shot-rearm-parity`

- promise class: durable invariant.
- spec: `38 §1.15` and `§1.16.2–4`.
- given: extend the shared client after its second OneShot wait. Rearm
  the same tag `1` without changing the socket or registration, then wait
  once more with the same zero deadline. Run the same checked source
  with the same arguments in the interpreter and as a native executable.
  Give each run a fresh socket bind at the same path.
- expect: native build succeeds. Both runs observe the first-event
  sequence, `Ok Unit` from re-arm and exactly
  `Ok (ReadinessReady (MemberReady 1 WritableInterest) [])` from the
  final wait. Require every observation for exit `0`, and compare stdout,
  stderr and exit status across lanes.
- control: keep the final wait but omit only re-arm. It returns
  `Ok ReadinessExpired` on both lanes, since the registration has already
  fired. The fixture does not use nonblocking socket drain.
- why: a no-op re-arm could return `Ok Unit` but cannot make the fired
  registration report again. Re-arming restores that report without an
  intervening I/O event.

Provenance: first-party Ken Spec and conformance inputs plus the settled PX12
Spec correction. No external references, `local/refs`, or copyleft material
were consulted.
