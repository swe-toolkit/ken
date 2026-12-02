# Monotonic timer readiness and expiry counts

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §§1.15, 1.16.2–1.16.6;
`spec/70-behavioral/71-assumption-boundary.md` §2.3.
Architect AC-0: `evt_7qge9qddm64f8`, exact base
`fffe42d9f6a530573ec131d62b4ca9b67f10dfea`.
Architect AC-4 clarification: `evt_3dwqq0vn96h9z`.

Timer wire identities, reply admission and C ABI records are covered in
`seed-readiness-wait.md`. Lifetime-plan and registration-binding rows are
in `conformance/behavioral/resource-lifetime/seed-resource-lifetime.md`
(RL-H and RL-I).

## Timing discipline

Use `monotonic_now` and `Deadline` values from the same process, never a
wall-clock reading. Periods are `Int` nanoseconds; duration shorthand is
converted to that unit (`10 ms` is `10,000,000`). A not-yet case leaves at
least one second between
the wait deadline and the timer's first expiry. Ready cases use a bounded
wait deadline only to keep the fixture finite; the seed asserts no numeric
upper bound on timer lateness. Periodic counts are lower bounds. Only a
one-shot count is asserted exactly, as one.

The timer's unread expiry count and readiness-report delivery are distinct.
`LevelTriggered` reports while an expiry is unread. `EdgeTriggered` does
not report later periodic expiries again before a take, though the count
continues to accumulate. `OneShot` does not report again until re-armed;
re-arming while the count is unread makes it report on the next wait.

## Shared setup

Use Strict imports from `Capability.System.Readiness` for
`with_monotonic_timer`, `monotonic_timer_arm`,
`monotonic_timer_disarm`, `monotonic_timer_take`, and the readiness-set
operations. For timed cases, also import `monotonic_now` and `sleep_until`
from `Capability.Time.Monotonic`; their source row includes `Clock`, while
timer operations visit `[FS]`. Use a fresh timer and set unless a case says
otherwise. Keep
the readiness-set bracket outside the timer bracket when the set must
observe timer release. Arm takes an absolute `Deadline`; `period` is
`Option Int` nanoseconds. No relative-duration arm is exposed. The timer
has no originating grant; declare `[FS]` and do not add a resource grant
or capability.

Run the timer behavior rows through the checked interpreter and the real
host operation boundary. Use one program fixture per test. Compare
outcomes within a run, not timestamps or periodic counts across separate
runs. Host-only Edge/OneShot and syscall-count assertions use the real host
boundary.

### `surface/ffi-io/monotonic-timer-uses-fs-without-authority`

- promise class: durable type-and-authority invariant.
- spec: §1.16.6 and `36 §1.4`.
- given: in a fresh Strict client, import all four timer operations from
  `Capability.System.Readiness`. Use `ANone`, call Open through
  `with_monotonic_timer`, then Arm with `period = None` and `first` equal to
  the expression below, followed by Disarm and Take on its timer.

  ```ken
  Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant 0)
  ```
  Declare `[FS]` and no resource grant. Compare with the same client after
  removing only `[FS]`.
- expect: the `[FS]` client accepts without a grant; the row-omitting
  client is rejected by the effect-escape check.
- control: the accepted client uses the same timer operations and authority
  shape as the refusal.
- why: the timer uses the existing FS effect boundary, not ambient
  authority or a new capability.

## Level-triggered behavior

### `surface/ffi-io/monotonic-timer-level-readiness-follows-expiry`

- promise class: durable host-behavior invariant.
- spec: §1.15, §1.16.2–1.16.3 and §1.16.6.
- given: in one fixture, keep a `LevelTriggered` set and one timer live.
  Register the timer at tag `1` with `ReadableInterest`, then run this
  sequence, choosing each wait deadline from a same-process reading:
  1. Before arming, wait to `now + 50 ms`; then take.
  2. Arm `first = now + 3 s`, `period = None`; wait to
     `now + 100 ms`.
  3. Re-arm `first = now + 20 ms`, `period = None`; wait to
     `now + 5 s`; take twice; wait again to `now + 50 ms`.
  4. Arm `first = now + 30 ms`, `period = None`; disarm; wait to
     `now + 200 ms`; then take.
- expect: registration returns `Ok Unit`. Step 1's wait returns
  `Ok ReadinessExpired` and Take returns
  `Ok (Nonblocking.WouldBlock UInt64)`. Step 2 returns
  `Ok ReadinessExpired`, not ready: its wait deadline remains 2.9 s
  before the first expiry. Step 3 returns
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; the first
  Take returns `Ok (Nonblocking.Completed UInt64 1)`, the next returns
  `Ok (Nonblocking.WouldBlock UInt64)`, and the final wait returns
  `Ok ReadinessExpired`. Step 4's wait returns `Ok ReadinessExpired`
  and Take returns `Ok (Nonblocking.WouldBlock UInt64)`.
- measured: run the same sequence in the checked interpreter and on a real
  host timerfd. Do not compare the exact elapsed time between lanes.
- control: each not-yet wait uses a future first expiry with more than a
  one-second margin; each ready wait is several seconds after its first
  expiry.
- why: a timer has no readiness before an expiry; a one-shot expiry is
  consumed once, and a disarmed timer supplies no later readiness.

### `surface/ffi-io/monotonic-timer-arm-discards-unread-expiries`

- promise class: durable host-behavior invariant.
- spec: §1.16.6.
- given: on a fresh timer and `LevelTriggered` set, register the timer at
  tag `1` with `ReadableInterest`. Arm a one-shot for `now + 20 ms`. Wait
  to `now + 5 s` until it reports `MemberReady`, but do not take. Read a
  fresh `n = monotonic_now`, re-arm for `n + 3 s` with no period, then
  Take immediately and wait to `n + 100 ms`.
- expect: re-arm returns `Ok Unit`; the immediate Take is
  `Ok (Nonblocking.WouldBlock UInt64)`, and the wait returns
  `Ok ReadinessExpired`. The old unread
  expiry is discarded while the new future schedule is active.
- control: the first wait establishes an unread expiry before the second
  arm; the new deadline is more than one second beyond the second wait.
- why: Arm replaces the prior schedule and discards unread expiries.

### `surface/ffi-io/monotonic-timer-disarm-discards-unread-expiries`

- promise class: durable host-behavior invariant.
- spec: §1.16.6.
- given: on a fresh timer and `LevelTriggered` set, register the timer at
  tag `1` with `ReadableInterest`. Arm it for `now + 20 ms`, period
  `None`; wait to `now + 5 s` until it reports `MemberReady`, but do not
  take. Disarm twice, read a fresh `n = monotonic_now`, then Take and wait
  to `n + 100 ms`.
- expect: both Disarm calls return `Ok Unit`, Take returns
  `Ok (Nonblocking.WouldBlock UInt64)`, and the wait returns
  `Ok ReadinessExpired`.
- control: the successful first wait establishes an unread expiry before
  Disarm; a no-op disarm would leave the timer ready.
- why: Disarm stops the schedule, discards unread expiries, and is idempotent.

## Periodic and past-deadline counts

### `surface/ffi-io/monotonic-timer-periodic-count-accumulates`

- promise class: durable host-behavior invariant.
- spec: §1.16.6.
- given: in one process, read `n = monotonic_now`. Arm a fresh timer with
  `first = n + 10 ms` and `period = Some 10 ms`. Call `sleep_until` for
  `n + 50 ms`, then Take.
- expect: Take returns `Ok (Nonblocking.Completed UInt64 k)` with
  `k >= 2`.
  Do not assert an exact periodic count.
- control: the first expiry precedes the sleep deadline, so several timer
  instants are due before the read.
- why: expiries accumulate until Take; observed counts may be larger due
  to scheduling lateness.

### `surface/ffi-io/monotonic-timer-past-periodic-count`

- promise class: durable host-behavior invariant.
- spec: §1.16.6.
- given: read `n = monotonic_now`, then sleep until `n + 30 ms`. On a
  fresh timer and `LevelTriggered` set, register at tag `1` with
  `ReadableInterest`. Arm the already-past `first = n` with
  `period = Some 10 ms`. Read a fresh `r = monotonic_now`, wait to
  `r + 5 s`, then Take.
- expect: the wait returns
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; Take returns
  `Ok (Nonblocking.Completed UInt64 k)` with `k >= 3`. Do not assert an exact
  count.
- control: `n` is from the same process and precedes the arm by at least
  30 ms.
- why: an arm at or before the current reading is due immediately and
  counts every elapsed periodic instant.

### `surface/ffi-io/monotonic-timer-past-one-shot-counts-once`

- promise class: durable host-behavior invariant.
- spec: §1.16.6.
- given: on a fresh timer and `LevelTriggered` set, register the timer at
  tag `1` with `ReadableInterest`. Arm it with `period = None` and `first`
  equal to the expression below. Wait to a same-process deadline five seconds
  in the future, then Take.

  ```ken
  Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant 0)
  ```
- expect: the wait returns
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; Take returns
  exactly `Ok (Nonblocking.Completed UInt64 1)`.
- control: the first instant is at or before the process reading; no
  periodic interval is armed.
- why: a past one-shot contributes one expiry, not a count of missed
  periods.

## Edge and OneShot delivery

### `surface/ffi-io/monotonic-timer-edge-waits-for-next-take`

- promise class: durable host-behavior invariant.
- spec: §1.16.2 and §1.16.6.
- given: on a real host timerfd, register a fresh disarmed timer at tag `1`
  with `EdgeTriggered` and `ReadableInterest`. After registration, read
  `n = monotonic_now` and arm a periodic timer with `first = n + 20 ms`
  and `period = Some 20 ms`. Wait to `n + 5 s`; read a fresh
  `r = monotonic_now` and, without taking, wait to `r + 100 ms`; then Take,
  read a fresh `s = monotonic_now`, and wait to `s + 5 s`.
- expect: the first wait returns
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; the second
  returns `Ok ReadinessExpired` even though expiries are unread. Take
  returns `Ok (Nonblocking.Completed UInt64 k)` with `k >= 1`. After
  the Take, the next expiry is reported as the same `MemberReady` event.
- control: no Take occurs between the first two waits; it occurs before
  the third wait.
- why: a timer's EdgeTriggered report does not repeat for later expiries
  before a take. The unread count is separate from report delivery.

### `surface/ffi-io/monotonic-timer-oneshot-rearms-with-unread-count`

- promise class: durable host-behavior invariant.
- spec: §1.16.2 and §1.16.6.
- given: on a real host timerfd, register a fresh disarmed timer at tag `1`
  as `OneShot` with `ReadableInterest`. After registration, read
  `n = monotonic_now` and arm with `first = n + 10 ms` and
  `period = Some 10 ms`. Wait to `n + 5 s`, then read a fresh
  `r = monotonic_now` and wait to `r + 100 ms` without taking. Call
  `readiness_rearm`, read a fresh `s = monotonic_now`, wait to `s + 5 s`,
  then Take.
- expect: the first wait returns
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])`; the second
  returns `Ok ReadinessExpired` while expiries remain unread. Re-arm
  returns `Ok Unit`; the next wait returns the same `MemberReady` event,
  and Take returns `Ok (Nonblocking.Completed UInt64 k)` with `k >= 1`.
- control: the second wait is before re-arm and the third is after it.
- why: OneShot suppresses another report until re-armed, even though the
  timer's unread count continues to accumulate.

## Admission, invalid inputs, release, and native refusal

### `surface/ffi-io/monotonic-timer-admits-only-readable-interest`

- promise class: durable host-behavior invariant.
- spec: §1.16.2 and §1.16.6.
- given: at the host-operation boundary, hold an admitted timer and live
  set. Register `ReadableInterest` with each of `LevelTriggered`,
  `EdgeTriggered` and `OneShot` as positive controls. In independent
  attempts with fresh tags, register the timer with `WritableInterest`,
  `PeerClosedInterest` and `ChildExitedInterest`. Record `epoll_ctl` calls
  and event resource bindings.
- expect: all three positive registrations return `Ok Unit`, use
  `EPOLLIN`, and retain the existing Readable report mask. Each other
  interest returns `Err (ResourceHostIO IOError.InvalidInput)` before
  `epoll_ctl`, with only `[(Target, set)]` bound.
- why: Timer admits only ReadableInterest in all three modes; it never
  raises EPOLLOUT, and interest refusal precedes Member binding.

### `surface/ffi-io/monotonic-timer-invalid-arm-before-syscall`

- promise class: durable host-behavior invariant.
- spec: §1.16.6.
- given: use a live admitted timer. In separate arm attempts, provide
  Deadline values whose nanosecond payloads are `-1` and `2^64`; then
  provide an in-range first deadline with periods `Some 0`, `Some (-1)`
  and `Some (2^64)`. Record timer-backend calls for each invalid arm.
- expect: each returns `Err (ResourceHostIO IOError.InvalidInput)` and
  makes zero timer-backend calls. `period = None` and `Some` of an in-range
  positive period are admitted.
- control: a valid one-shot arm returns `Ok Unit`, and the periodic-count case
  accepts an in-range positive period. Each invalid attempt differs only
  in its first or period value.
- why: out-of-domain deadlines and periods, including zero period, are
  refused before a timer syscall.

### `surface/ffi-io/monotonic-timer-released-resource-is-closed`

- promise class: durable host-behavior invariant.
- spec: §1.16.2 and §1.16.6.
- given: at the host-operation boundary, register a timer at tag `7` with
  `ReadableInterest` and `LevelTriggered`, release it, and wait. Present the
  stale resource to Arm, Disarm, Take and `ReadinessRegister` with a fresh
  tag, again using a fitting `ReadableInterest` and `LevelTriggered`. Record
  timer backend and `epoll_ctl` calls.
- expect: each stale-resource operation returns
  `Err (ResourceError.Closed)` before its corresponding syscall. The first
  wait returns `Ok (ReadinessReady (MemberReleased 7) [])` once; a
  subsequent wait returns `Ok ReadinessExpired`.
- why: ordinary resource admission precedes timer operations and
  readiness registration.

### `surface/ffi-io/monotonic-timer-native-build-refuses-by-typed-cause`

- promise class: normative compatibility vector.
- spec: §1.16.6 native lane; Architect AC-4 clarification
  `evt_3dwqq0vn96h9z`.
- given: use a checked timer-only source program. Open a timer with
  `with_monotonic_timer`, arm it with `period = None` and `first` equal to
  the expression below, take and require `WouldBlock`, disarm, then return
  process status `0`. Do not use a readiness set, `ReadinessWait`, or any
  other represented-unavailable operation. Native-build this source and run
  the same source in the interpreter. Also build and run the existing
  stream-only native control from `seed-stream-socket.md`.

  ```ken
  Deadline.MkDeadline
    (MonotonicInstant.MkMonotonicInstant 1000000000000000000)
  ```
- expect: the interpreter's Take returns
  `Ok (Nonblocking.WouldBlock UInt64)` and the client exits `0`. The native
  build exits `1` with `N0001` (`native.fragment`,
  `LoweringCause::Fragment`), naming a timer `FSOp` code in `2313..=2316`
  and a reason ending in `::FSOp.<code> is a represented unavailable lane`;
  it produces no executable artifact. Which timer operation is refused
  first is not pinned. The stream-only control builds and exchanges bytes.
- control: the interpreter run proves the timer-only source is a valid
  executable client; the stream-only native client rules out blanket native
  refusal. Excluding readiness operations prevents an unrelated `N0001` from
  satisfying the timer refusal.
- why: the four timer operations are represented but unavailable on the native
  lane. A successful native timer route, or any refusal outside the timer-code
  range, fails this case.

## Residual and evidence boundary

Readiness expiry counts and Edge/OneShot event delivery are separate.
A `ReadinessExpired` result between reports does not assert that the timer's
count is zero. The seed does not promise an upper bound on timer lateness
or an exact periodic count. The exact one-shot count is one.

These are authored expectations from Architect AC-0 and the Ken
specification. The assigned base does not yet contain the timer
implementation or §1.16.6 child. No seed was run, and no official
conformance execution, test, CI, publication, or landing is claimed.
No external reference was consulted or copied.
