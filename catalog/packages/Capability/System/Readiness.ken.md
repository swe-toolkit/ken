# Capability.System.Readiness

Wait for a registered socket to be ready without blocking on any one member.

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
  ReadinessEvent,
  MemberReady,
  MemberReleased,
  ReadinessOutcome,
  ReadinessReady,
  ReadinessExpired,
  with_readiness_set,
  readiness_register,
  readiness_deregister,
  readiness_wait
```

## Using it

Inside `with_readiness_set`, register a held socket with
`readiness_register`, passing its resource kind, a fitting interest,
`LevelTriggered` and a unique `UInt16` tag. Pass a `Deadline` from the
process's monotonic clock to `readiness_wait`. Match `ReadinessExpired` or
inspect the head and tail of `ReadinessReady` in ascending tag order. Use
`readiness_deregister` to remove a tag without releasing its member.

## Laws & proofs

No new lemmas. The head-and-tail type rules out an empty ready outcome; the
host's readiness and clock observations are not Ken theorems.

## Design notes

The set borrows registrations, not ownership of members. A member released
while registered is reported once, unless deregistered first. Every still-live
member's originating grant must be admitted before a wait can report anything.
The three socket kinds and child processes are admitted with their fitting
interests. Child readiness uses the held pidfd, or reports a known exit
without polling. This does not consume the child's exit status.

## References

- [Bracketed readiness sets and deadline waits](../../../../spec/30-surface/38-ffi-io.md#116-bracketed-readiness-sets-and-deadline-waits)
  — the contract for fit, admission order, expiry and native refusal.
- [epoll(7)](https://man7.org/linux/man-pages/man7/epoll.7.html) — Linux's
  level-triggered event notification interface.

## Trust & derivation

The package exports checked prelude identities and adds no axioms or kernel
primitives. The operations visit the existing `FS` row. The interpreter
observes the Linux readiness set through the host executor; native builds
refuse these operations by typed cause.
