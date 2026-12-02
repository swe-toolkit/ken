# Readiness wait: child members and error context

These Inc B seeds extend §1.16 without replacing the socket seeds in
`seed-readiness-wait.md`. Architect's PX12-NONBLOCKING Inc B AC-0 refresh
is `evt_432fk9wq6jk7r`. Reviewed Spec child:
`dc5932e377d8de59521d13f47f139c67b7cfdb40`.
Inc B base: `0a9a3b6eb2c7c59f9d4530a00419949d46f1d3c7`.
PX12-EVENTFD Architect AC-0: `evt_xxtdvmd7w3sq` on exact base
`1b9e29428e82068bba9b8f8b4568590cec13b887`.
PX12-TIMERFD Architect AC-0: `evt_7qge9qddm64f8` on exact base
`fffe42d9f6a530573ec131d62b4ca9b67f10dfea`.
PX12-SIGNALFD Architect AC-0: `evt_3rtqj6cb0hpae` on exact base
`3ac4e7e754d17346235a9fd9a82b757d57b2897d`.
Reviewed Spec child: `b15902e210af1a050c6dfeb558b8f0538d56b254`,
Spec Leader approval `evt_4r87enpyvd1aj`. These describe conformance
cases, not results from an official runner. The native readiness
operations remain unavailable.

## Cases

### surface/ffi-io/readiness-child-exit-preserves-wait-status

- promise class: durable invariant.
- spec: `38 §1.16.2–3` and `38 §1.11`.
- given: hold a child gated on its stdin and register its held token with
  `ChildExitedInterest`, `LevelTriggered`, and tag 9. Wait with an expired
  deadline while stdin is held open. Close stdin, then wait with a bounded
  future deadline. The child exits normally with a known status. Call
  `wait_child` and wait for readiness twice more with an expired deadline.
- expect: the first wait returns `Ok ReadinessExpired`. After stdin closes,
  each readiness result is `Ok (ReadinessReady (MemberReady 9
  ChildExitedInterest) [])`. `wait_child` still returns the expected
  `ChildExit.Exited` status. No readiness result consumes the status.
- control: `ReadableInterest` on the same child is `ResourceHostIO
  IOError.InvalidInput` before any epoll control.
- why: an elapsed deadline and a still-live but not-yet-exited child do not
  manufacture readiness. Reaping through ProcessWait changes the readiness
  route, not its event or level-triggered persistence.

### surface/ffi-io/readiness-known-exit-admission-before-report

- promise class: durable invariant.
- spec: `38 §1.16.2–3`, including admission before any sweep result.
- given: at the host harness, exercise a child with exit cached by
  `ProcessWait` while still holding a pidfd and a `ReapedAtSpawn` child
  without one. Register each after exit is known. For the fd-less case,
  also release an earlier-tag socket and revoke a still-live socket member.
- expect: known-at-registration children need no epoll ADD or DEL and are
  reported without polling when admitted. The mixed wait first returns
  `ResourceHostIO IOError.Revoked`, with no poll and no retirement.
  Deregister the revoked live socket; the next wait reports the released
  tag and `ChildExitedInterest` in tag order. The following wait reports
  only the child. Revoking the child's own grant now refuses the wait;
  deregistration can still recover because it admits only the set.
- control: a child installed before `ProcessWait` still needs DEL on
  deregistration while live; caching exit does not uninstall the pidfd.
- gap: the host harness can inject the already-reaped owner state without
  relying on a scheduling race. This does not witness kernel auto-reap.

### surface/ffi-io/readiness-error-context-keeps-the-cause

- promise class: normative compatibility vector for the exported sums and
  existing `IOError` identity.
- spec: `38 §1.8`, `§1.13`, `§1.16.4–§1.16.7`.
- given: import `ReadinessOperation`, its constructors in order
  `OpenReadinessSet`, `RegisterReadiness`, `DeregisterReadiness`,
  `WaitReadiness`, `RearmReadiness`, `OpenEventCounter`, `AddEventCounter`,
  `TakeEventCounter`, `OpenMonotonicTimer`, `ArmMonotonicTimer`,
  `DisarmMonotonicTimer`, `TakeMonotonicTimer`, `ClaimSignals` and
  `TakeSignal`, plus `ReadinessOp`, `ReadinessResource`,
  `EventCounterResource`, `MonotonicTimerResource`, and
  `SignalClaimResource`, `MkSystemError`, and the classification functions
  from `Capability.System.Error`. Wrap `IOError.Interrupted` for each
  `ReadinessOperation` with `NoSafeContext`. Wrap `IOError.InvalidInput`
  with `NoSafeContext` for each EventCounter, MonotonicTimer and SignalClaim
  operation, using its matching resource reference. Check every constructor
  via exhaustive matches.
- expect: the envelope carries the original cause, the exact operation and
  the nullary resource reference; it has no token, fd, or member address.
  The five readiness-set operation classifications remain unchanged:
  `OpenReadinessSet`, `RegisterReadiness`, `DeregisterReadiness` and
  `WaitReadiness` are `NonIdempotent`; `RearmReadiness` is `Idempotent`.
  `OpenEventCounter`, `AddEventCounter` and `TakeEventCounter` are each
  `NonIdempotent`. `OpenMonotonicTimer`, `ArmMonotonicTimer` and
  `TakeMonotonicTimer` are `NonIdempotent`; `DisarmMonotonicTimer` is
  `Idempotent`. `ClaimSignals` and `TakeSignal` are each `NonIdempotent`,
  appended in that order after `TakeMonotonicTimer`. `SignalClaimResource`
  follows `MonotonicTimerResource`. A transient wait failure yields
  `RetryUnsafeNonIdempotent`; a transient re-arm failure yields
  `RetryAdvised`. `IOError.Revoked` remains `Permanent` and yields
  `DoNotRetryPermanent`.
- control: the same `IOError.Interrupted` with
  `SocketOp LocalSocketAddress` is `RetryAdvised`. Non-host resource errors
  stay resource errors rather than being translated into new I/O causes.

### surface/ffi-io/readiness-child-native-refusal

- promise class: transition sentinel, retired by native readiness parity.
- spec: `38 §1.16` native lane.
- given: build the child readiness client natively and compare with an
  existing stream-only native client.
- expect: readiness is refused with `N0001` at a represented unavailable
  readiness `FSOp` (2305–2308), with no executable. The stream-only client
  still builds and runs. The child readiness client runs in the interpreter.
