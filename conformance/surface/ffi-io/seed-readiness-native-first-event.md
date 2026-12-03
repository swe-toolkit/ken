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

### `surface/ffi-io/readiness-native-rearm-remains-unavailable`

- promise class: normative compatibility vector.
- spec: `38 §1.15` and `§1.16.2–4`.
- given: use the same client and observations as
  `readiness-native-first-event-modes`, then append one
  `readiness_rearm` for tag `1` after the second OneShot wait and wait once
  more with the same zero deadline.
- expect: the interpreter returns `Ok Unit` from re-arm and the final wait
  returns `Ok (ReadinessReady (MemberReady 1 WritableInterest) [])`. The
  native build refuses with `N0001` (`native.fragment`,
  `LoweringCause::Fragment`) and a reason ending in
  `::FSOp.2309 is a represented unavailable lane`.
- control: the first-event-only source builds and runs on both lanes. The
  twin adds only the re-arm operation and its resulting wait.
- why: the typed refusal is caused by `ReadinessRearm`, not by registering
  EdgeTriggered or OneShot or reporting their first readiness.

Provenance: first-party Ken Spec and conformance inputs plus the settled PX12
Spec correction. No external references, `local/refs`, or copyleft material
were consulted.
