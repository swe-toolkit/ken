# Monotonic timer readiness and expiry counts

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §§1.15, 1.16.2–1.16.6;
`spec/70-behavioral/71-assumption-boundary.md` §2.3.
Architect AC-0: `evt_7qge9qddm64f8`, exact base
`fffe42d9f6a530573ec131d62b4ca9b67f10dfea`.
Architect AC-4 clarification: `evt_3dwqq0vn96h9z`.

Timer wire identities and reply admission are covered in
`seed-readiness-wait.md`. Native C ABI and parity rows below follow
Architect AC-0 `evt_62tcbtq7edt3c` (increment B). Lifetime-plan and
registration-binding rows are in
`conformance/behavioral/resource-lifetime/seed-resource-lifetime.md`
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
  `Capability.System.Readiness`. Use `NoAccess`, call Open through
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

## Admission, invalid inputs, and release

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

## Timer C ABI (increment B)

### `surface/ffi-io/monotonic-timer-native-c-abi`

- promise class: normative compatibility vector.
- spec: `38 §1.16.5–6`.
- given: check the C catalog and probe, gate and request decoder for Open
  (`0x0909`, `UnitRequestV1`), Arm (`0x090A`,
  `MonotonicTimerArmRequestV1`), Disarm (`0x090B`) and Take (`0x090C`),
  the last two using `MonotonicTimerRequestV1 { timer }`. Use records
  suited to each operation, including a nonzero timer field where used.
- expect: all four catalog entries are `native` and the gate admits each.
  The decoder binds `Target(timer)` for Arm, Disarm and Take, with no
  resource input for Open. The Arm record has five `uint64_t` fields in
  this order: `timer`, `first`, `first_in_domain`, `period`, `period_kind`.
  Check probe size (40 bytes), `uint64_t` alignment, and byte offsets
  `0, 8, 16, 24, 32` respectively. Disarm and Take retain their single
  `uint64_t timer` field. Open has no fields.
- expect: Open admits its resource reply as the checked timer kind.
  Arm and Disarm admit Unit as `Ok MkUnit`, not C WouldBlock or EventCount.
  Take admits C count tag 16 with the exact unsigned `detail`, or C
  WouldBlock tag 14; it does not admit Unit. Count tag 16 is malformed
  for Open as well as Arm and Disarm. Inspect the selected checked reply:
  `Completed` with the unsigned child, or nullary `WouldBlock`.
- why: separate request and reply observations keep a lane-status check
  from passing without the ABI and operation-local reply checks.

### `surface/ffi-io/monotonic-timer-native-arm-domain-layout`

- promise class: normative compatibility vector.
- spec: `38 §1.16.6`, Arm C-record decoder and executor ordering.
- given: at the ABI decoder, hold `timer` fixed and vary the remaining
  four fields independently as below. Each field is a `uint64_t`.

| `first` | `first_in_domain` | `period` | `period_kind` | Expected canonical `(first, period)` |
|---|---|---|---|---|
| 123 | 1 | 0 | 0 | `(Some(123), None)` |
| 0 | 0 | 0 | 0 | `(None, None)` |
| 0 | 1 | 0 | 0 | `(Some(0), None)` |
| 123 | 1 | 0 | 1 | `(Some(123), Some(None))` |
| 123 | 1 | 0 | 2 | `(Some(123), Some(Some(0)))` |
| 123 | 1 | 10 | 2 | `(Some(123), Some(Some(10)))` |
| `2^64-1` | 1 | `2^64-1` | 2 | `(Some(2^64-1), Some(Some(2^64-1)))` |

- expect: each decodes as written, including out-of-domain or zero
  operands that the executor will reject on a held timer. Test the
  malformed neighbors below, keeping all other fields valid; each
  returns ABI `Err(-1)` without reaching the executor.

| Malformed variant | Accepted control |
|---|---|
| `first_in_domain = 2` | `first_in_domain = 1` with the same `first = 123` |
| `first = 123`, `first_in_domain = 0` | `first = 0` at the same discriminant |
| `period_kind = 3` | `period_kind = 2` with the same `period = 0` |
| `period = 10`, `period_kind = 0` | `period = 0` at the same discriminant |
| `period = 10`, `period_kind = 1` | `period = 0` at the same discriminant |
| Old 24-byte Arm record, or a wrong-size record | Complete five-field Arm record |

- why: each discriminant and each required-zero position has a control.
  The valid zero-period and absent-period encodings decode differently;
  neither may be refused or collapsed by the ABI.

## Native timer parity (increment B)

For b1–b5, compare stdout, stderr and exit status from paired native and
interpreter runs of the same checked program with the same arguments.
Require each run to satisfy the named observations, not merely to match
the other run. The interpreter control keeps its existing name:
`checked_monotonic_timer_expiry_counts_and_invalid_operands`. Use the
shared executor's timer results; do not resample a clock or count
readiness reports in lowering.

### `surface/ffi-io/monotonic-timer-native-one-shot` (b1)

- promise class: durable lane parity.
- spec: §1.16.6.
- given: on a fresh timer, arm a due one-shot (`period = None`). Use
  readiness to establish the expiry, then Take twice.
- expect: the first Take is `Completed 1`; the second is `WouldBlock`.
  A readiness report alone does not establish either count observation.

### `surface/ffi-io/monotonic-timer-native-disarm-before-expiry` (b2)

- promise class: durable lane parity.
- spec: §1.16.6.
- given: arm a fresh timer for a far-future first instant, disarm, then
  sample the same-process clock and Take.
- expect: Arm and Disarm succeed; the post-Disarm sample is still before
  the armed first instant and Take returns `WouldBlock`. A short delay
  is not evidence that Disarm happened before expiry.

### `surface/ffi-io/monotonic-timer-native-replaces-unread-schedule` (b3)

- promise class: durable lane parity.
- spec: §1.16.6.
- given: arm a due one-shot and observe its readiness without taking.
  Arm a new future one-shot. Before the new deadline, attempt Take;
  then wait for the new schedule and Take again. Use same-process
  deadlines and a clock witness that the first Take was pre-expiry.
- expect: the pre-expiry Take is `WouldBlock`, proving the old unread
  expiry was discarded; the new schedule reports readiness and Take
  returns `Completed 1`. A Disarm alone cannot pass the second check.
  This is timer Arm replacement, not `ReadinessRearm`.

### `surface/ffi-io/monotonic-timer-native-periodic-lower-bound` (b4)

- promise class: durable lane parity.
- spec: §1.16.6.
- given: arm a due periodic start with the interpreter fixture's 10 ms
  period. Sample the same-process clock after Arm and use a `sleep_until`
  barrier at that reading plus the existing 50 ms wait budget. Then Take.
- expect: `Completed k` with `k >= 2`. Assert the predicate before
  returning a stable success status; do not print or compare raw counts
  across runs. Do not widen the existing lower-bound margin to get a
  pass; a wider margin is a stop under AC-0.
- control: mutation MB1 substitutes `1` for a successful native count.
  It must fail the predicate. Restore the emitter byte-identically.

### `surface/ffi-io/monotonic-timer-native-domain-after-admission` (b5)

- promise class: durable lane parity.
- spec: §1.16.6, admission before operand validation.
- given: on a held timer, try an out-of-domain first instant, `Some 0`
  with a valid first instant, and an out-of-domain period with a valid
  first instant in separate Arm calls. Then use a released timer with
  invalid operands to check the same order at the resource boundary.
- expect: each held attempt produces `ResourceHostIO IOError.InvalidInput`
  and no timer syscall; the released case produces `ResourceError.Closed`,
  not `InvalidInput` or an ABI failure. Use the ABI rows above to check
  that the corresponding well-formed C records reach that boundary.
- control: a valid first instant and absent period on a held timer return
  `Ok MkUnit`. Mutation MB2 maps only supplied `Some 0` to `period_kind = 0`;
  that native attempt incorrectly succeeds and must fail this row.
  Restore the emitter byte-identically.

## Residual and evidence boundary

Readiness expiry counts and Edge/OneShot event delivery are separate.
A `ReadinessExpired` result between reports does not assert that the timer's
count is zero. The seed does not promise an upper bound on timer lateness
or an exact periodic count. The exact one-shot count is one.

These are authored expectations from the Ken specification and the
adopted AC-0, not measurements of either native increment. No seed was
run, and no official conformance execution, test, CI, publication, or
landing is claimed. No external reference was consulted or copied.
