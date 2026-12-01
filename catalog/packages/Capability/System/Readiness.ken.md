# Capability.System.Readiness

Wait for a registered resource to be ready without blocking on any one member.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A program holding several sockets can register each under a tag and wait for
ready members until a monotonic deadline. The result distinguishes readiness,
member release and deadline expiry from an I/O error.

## Definition

```ken
export ReadinessInterest,
  ReadableInterest,
  WritableInterest,
  PeerClosedInterest,
  ChildExitedInterest,
  ReadinessMode,
  LevelTriggered,
  EdgeTriggered,
  OneShot,
  ReadinessEvent,
  MemberReady,
  MemberReleased,
  ReadinessOutcome,
  ReadinessReady,
  ReadinessExpired,
  with_readiness_set,
  readiness_register,
  readiness_deregister,
  readiness_rearm,
  readiness_wait,
  Nonblocking,
  with_event_counter,
  event_counter_add,
  event_counter_take
```

## Using it

Inside `with_readiness_set`, register a held resource with
`readiness_register`, passing its resource kind, a fitting interest,
a fitting mode and a unique `UInt16` tag. Pass a `Deadline` from the
process's monotonic clock to `readiness_wait`. Match `ReadinessExpired` or
inspect the head and tail of `ReadinessReady` in ascending tag order. Use
`readiness_deregister` to remove a tag without releasing its member.

Use `EdgeTriggered` on a socket or event counter to report arrivals. Drain
with the corresponding nonblocking operation after each report. `OneShot`
reports once, even if the member stays ready. Use `readiness_rearm` with the
same set and tag to allow the next report.

`with_event_counter` opens a counter at zero without a grant and closes it
when the body settles. `event_counter_add` rejects zero and `2^64-1` before
writing. An add that would exceed `2^64-2` returns `WouldBlock` without changing
the count. `event_counter_take` returns the whole count and resets it to zero,
or returns `WouldBlock` if already empty. Both use the same `Nonblocking`
identity as the socket packages; `WouldBlock` is not an I/O error.

## Laws & proofs

No new lemmas. The head-and-tail type rules out an empty ready outcome; the
host's readiness and clock observations are not Ken theorems.

## Design notes

The set borrows registrations, not ownership of members. A member released
while registered is reported once, unless deregistered first. Every still-live
member's originating grant, if any, must be admitted before a wait can report
anything.
The host admits these resource kinds and interests:

- `SocketStream`: `ReadableInterest`, `WritableInterest`, or
  `PeerClosedInterest`.
- `SocketListener`: `ReadableInterest`.
- `SocketDatagram`: `ReadableInterest` or `WritableInterest`.
- `ChildProcess`: `ChildExitedInterest`.
- `PipeRead`: `ReadableInterest` or `PeerClosedInterest`.
- `PipeWrite`: `WritableInterest`.
- `EventCounter`: `ReadableInterest`.

`LevelTriggered` fits every admitted kind. `EdgeTriggered` and `OneShot`
fit only `SocketStream`, `SocketListener`, `SocketDatagram`, and
`EventCounter`; pipes and child processes are level-only. Each successful
add to a counter is an arrival, even if no take followed its last edge report.
Child readiness uses the held pidfd, or
reports a known exit without polling. This does not consume the child's
exit status.

## References

- [Bracketed readiness sets and deadline waits](../../../../spec/30-surface/38-ffi-io.md#116-bracketed-readiness-sets-and-deadline-waits)
  — the contract for fit, admission order, expiry and native refusal.
- [epoll(7)](https://man7.org/linux/man-pages/man7/epoll.7.html) — Linux's
  readiness notification interface.

## Trust & derivation

The package exports checked prelude identities and adds no axioms or kernel
primitives. The operations visit the existing `FS` row. The interpreter
observes the Linux readiness set through the host executor; native builds
refuse these operations by typed cause.
