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

The wait also ends when the program is stopped and goes on, as after Ctrl-Z
and `fg`. Nothing has become ready by that. A program that takes this end for a
failure stops working at the first Ctrl-Z, so `await_readiness` waits on.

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
  event_counter_take,
  with_monotonic_timer,
  monotonic_timer_arm,
  monotonic_timer_disarm,
  monotonic_timer_take,
  Signal,
  Hangup,
  Interrupt,
  User1,
  User2,
  Terminate,
  with_signal_claim,
  signal_claim_take
```

`await_readiness` waits as `readiness_wait` does, and it waits again when the
wait was interrupted. The deadline is a point in time and stays the same, so the
time that a program is stopped counts.

```ken
import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.IO (Again, Done, Turn, loop_doublings, repeat_turns)

pub proc await_readiness
      (a : Auth) (set : Resource ResourceKind.ReadinessSet) (deadline : Deadline)
    : HostIO a (Result ResourceError ReadinessOutcome)
    visits [FS] =
  host_bind
    a
    (Turn Unit (Result ResourceError ReadinessOutcome))
    (Result ResourceError ReadinessOutcome)
    (repeat_turns
      a
      Unit
      (Result ResourceError ReadinessOutcome)
      (wait_once a set deadline)
      loop_doublings
      MkUnit)
    (λturn.
      host_pure
        a
        (Result ResourceError ReadinessOutcome)
        (match turn {
          Done answer ↦ answer;
          Again _ ↦
            Err
              ResourceError
              ReadinessOutcome
              (ResourceError.ResourceHostIO IOError.Interrupted)
        }))

proc wait_once
      (a : Auth) (set : Resource ResourceKind.ReadinessSet) (deadline : Deadline) (start : Unit)
    : HostIO a (Turn Unit (Result ResourceError ReadinessOutcome))
    visits [FS] =
  host_bind
    a
    (Result ResourceError ReadinessOutcome)
    (Turn Unit (Result ResourceError ReadinessOutcome))
    (readiness_wait a set deadline)
    (λanswer.
      host_pure a (Turn Unit (Result ResourceError ReadinessOutcome)) (after_wait answer))

fn after_wait
      (answer : Result ResourceError ReadinessOutcome)
    : Turn Unit (Result ResourceError ReadinessOutcome) =
  turn_after (interrupted answer) answer

fn turn_after
      (again : Bool) (answer : Result ResourceError ReadinessOutcome)
    : Turn Unit (Result ResourceError ReadinessOutcome) =
  match again {
    True ↦ Again Unit (Result ResourceError ReadinessOutcome) MkUnit;
    False ↦ Done Unit (Result ResourceError ReadinessOutcome) answer
  }

fn interrupted (answer : Result ResourceError ReadinessOutcome) : Bool =
  match answer {
    Err (ResourceError.ResourceHostIO IOError.Interrupted) ↦ True;
    Err _ ↦ False;
    Ok _ ↦ False
  }
```

## Using it

Inside `with_readiness_set`, register a held resource with
`readiness_register`, passing its resource kind, a fitting interest,
a fitting mode and a unique `UInt16` tag. Pass a `Deadline` from the
process's monotonic clock to `await_readiness`. Match `ReadinessExpired` or
inspect the head and tail of `ReadinessReady` in ascending tag order. Use
`readiness_deregister` to remove a tag without releasing its member.

Linux interrupts a wait when the program is stopped and goes on. The host does
not wait again by itself: `readiness_wait` then answers
`Err (ResourceError.ResourceHostIO IOError.Interrupted)`. Call it only if the
program has something to do at an interruption. Such a program goes round its
loop once more and hands on the same `Deadline`. A loop that counts its rounds
pays one for each stop; `await_readiness` costs it none.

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

`with_monotonic_timer` opens a disarmed timer without a grant and closes it
when the body settles. Arm it with a process-local `Deadline` and either
`None Int` for one expiry or `Some Int p` for a positive period of `p`
nanoseconds. Arm replaces the schedule; arm and disarm both discard unread
expiries. Take returns the count of expiries since the last take or arm, or
`WouldBlock` if there are none. Taking a count does not disarm a periodic
timer.

`with_signal_claim` claims a nonempty list of `Signal` constructors on the
program thread, without a grant. Duplicate entries count once; overlapping
live claims are rejected. `signal_claim_take` consumes one unread signal or
returns `WouldBlock`. Repeats coalesce while that signal is unread, and the
order of distinct signals is unspecified. Settlement discards pending claimed
signals and removes only the mask bits that the claim added. To wait for
cancellation, register the claim and wait on the set instead of sleeping.

## Laws & proofs

Two laws say when `await_readiness` waits again: always after an interruption,
and after no other answer, which it hands on as it is.

```ken
proof interruption_waits_again for after_wait
    : Equal
        (Turn Unit (Result ResourceError ReadinessOutcome))
        (after_wait
          (Err
            ResourceError
            ReadinessOutcome
            (ResourceError.ResourceHostIO IOError.Interrupted)))
        (Again Unit (Result ResourceError ReadinessOutcome) MkUnit) =
  Proved

proof other_answers_are_kept for after_wait
      (answer : Result ResourceError ReadinessOutcome)
    : Equal Bool (interrupted answer) False
      → Equal
        (Turn Unit (Result ResourceError ReadinessOutcome))
        (after_wait answer)
        (Done Unit (Result ResourceError ReadinessOutcome) answer) =
  kept_for answer (interrupted answer)

theorem kept_for
      (answer : Result ResourceError ReadinessOutcome) (again : Bool)
    : Equal Bool again False
      → Equal
        (Turn Unit (Result ResourceError ReadinessOutcome))
        (turn_after again answer)
        (Done Unit (Result ResourceError ReadinessOutcome) answer) =
  match again {
    True ↦ λnot_false. not_false;
    False ↦ λ_. Refl
  }
```

The head-and-tail type rules out an empty ready outcome. The host's readiness
and clock observations are not Ken theorems, so no law says that the host
answers an interruption only after a stop.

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
- `MonotonicTimer`: `ReadableInterest`.
- `SignalClaim`: `ReadableInterest`.

`LevelTriggered` fits every admitted kind. `EdgeTriggered` and `OneShot`
fit only `SocketStream`, `SocketListener`, `SocketDatagram`, `EventCounter`,
`MonotonicTimer`, and `SignalClaim`; pipes and child processes are level-only.
Each successful
add to a counter is an arrival, even if no take followed its last edge report.
An edge-triggered timer reports one expiry after registration or a take.
Further expiries before a take accumulate in the count without another edge.
Re-arming a one-shot registration can report a timer's unread expiries.
A claim's edge reports a newly pending signal, not a repeat of one already
unread. Re-arming a one-shot claim can report still-unread signals.
Child readiness uses the held pidfd, or
reports a known exit without polling. This does not consume the child's
exit status.

## References

- [Bracketed readiness sets and deadline waits](../../../../spec/30-surface/38-ffi-io.md#116-bracketed-readiness-sets-and-deadline-waits)
  — the contract for fit, admission order, expiry and native refusal.
- [epoll(7)](https://man7.org/linux/man-pages/man7/epoll.7.html) — Linux's
  readiness notification interface.

## Trust & derivation

The package exports checked prelude identities, and `await_readiness` is defined
from them. It adds no axioms or kernel primitives. The operations visit the
existing `FS` row. The interpreter and native programs both observe the Linux
readiness set through the host executor.
