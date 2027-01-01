# Signal claims and signal-driven readiness

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §§1.10, 1.11.3, 1.15,
1.16.2–1.16.4 and 1.16.7; `spec/70-behavioral/71-assumption-boundary.md`
§2.3.
Architect AC-0: `evt_3rtqj6cb0hpae`, exact base
`3ac4e7e754d17346235a9fd9a82b757d57b2897d`.
The native case below reflects landed `PX12-NATIVE-SIGNAL-CLAIM-PARITY`.
Reviewed exact-base Spec child: `b15902e210af1a050c6dfeb558b8f0538d56b254`,
Spec Leader approval `evt_4r87enpyvd1aj`.

These are authored expectations, not seed or official conformance-runner
results. Parent forwarding and worker masks are in scope under the Steward
ruling `evt_6z31y22xfg80`. The independent Spec child includes the ordered
SignalClaim lifetime plan; these cases do not claim that the child has landed.
No tests, seed execution, CI, publication or landing is claimed.

## Shared setup and evidence boundary

Import `Signal`, `Hangup`, `Interrupt`, `User1`, `User2`, `Terminate`,
`with_signal_claim` and `signal_claim_take` from
`Capability.System.Readiness`, with the readiness-set operations and
`Nonblocking`. SignalClaim operations visit `[FS]` and need no resource grant.
The closed signal type admits exactly the five named constructors; no numeric
signal path is exposed. A claim is a set, and Take returns one unread claimed
signal or `WouldBlock`. The order of distinct pending signals and sender pid
are not promised.

For each `ken run` row, start from its stated launcher mask and send the test
signal to the CLI parent pid only after reading `ready`; never signal the worker
pid. In readiness-cancellation rows, `ready` follows claim-open and the case's
set registration (the claim when registered, otherwise the EventCounter).
In the child-mask row, it follows claim release and both child mask
observations. For in-process host rows, send only with `tgkill` to the
program thread's tid while the claim is live; do not send a process-directed
signal from inside the test binary. Use same-process monotonic deadlines. Ready
waits have a bound of at least ten seconds; expiration controls retain at least
two seconds of margin. No row depends on finer timing, signal ordering, exact
periodic delivery or the sender pid.

## Cases

### surface/ffi-io/signal-claim-uses-fs-without-authority

- promise class: durable invariant.
- spec: `38 §1.16.7` and `36 §1.4`.
- given: in a fresh Strict client, import the signal-claim operations and
  construct a claim for `[User1]`. Open it with `NoAccess`, call Take, and declare
  `[FS]` with no resource grant. Compare with the otherwise identical client
  after removing only `[FS]`.
- expect: the `[FS]` client accepts without a grant and Take returns
  `Ok (Nonblocking.WouldBlock)`; removing `[FS]` is rejected by the
  effect-escape check.
- control: the accepted client uses the same operations and authority shape as
  the row-omitting client.
- why: `[FS]` is an effect bound, not authority; the claim changes reception of
  the process's own signals and sends none.

### surface/ffi-io/signal-claim-takes-each-claimable-signal

- promise class: normative compatibility vector.
- spec: `38 §1.16.7` and Architect AC-0 R3/R7.
- given: make five independent in-process host attempts, one for each singleton
  claim `[Hangup]`, `[Interrupt]`, `[User1]`, `[User2]` and `[Terminate]`. For
  each attempt, inject the signal selected by that row's libc constant with
  `tgkill` to the claim's program thread, independently of the production
  mapping, then call Take twice.
- expect: the first Take returns `Completed` with the matching constructor for
  that singleton claim; the second returns `WouldBlock`.
- control: a fresh claim with no injected signal returns `WouldBlock` on its
  first Take.
- why: each member of the closed signal type round-trips through the host
  signal mapping; the independent injection does not use the expected Ken
  constructor to choose the reported value.

### surface/ffi-io/signal-claim-list-is-set-valued

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.7` and Architect AC-0 R7.
- given: at the in-process host boundary, open a claim from
  `[User1, User1]`. Inject one SIGUSR1 with `tgkill` to the claim's program
  thread, then call Take twice.
- expect: the first Take returns `Completed User1`; the second returns
  `WouldBlock`, as for a singleton `[User1]` claim.
- control: the singleton claim uses the same signal and operation sequence.
- why: the signal list denotes a set; a duplicate item does not create a
  second pending signal or a second Take result.

### surface/ffi-io/signal-claim-cancels-registered-wait

- promise class: durable host-and-interpreter invariant.
- spec: `38 §1.16.2–1.16.3`, `§1.16.7` and Architect AC-0 AC-1(a).
- given: on a clean `ken run` launch, open a readiness set and a
  `with_signal_claim [User1]` bracket. Register the claim with
  `ReadableInterest`, `LevelTriggered` and tag `1`. After registration, print
  `ready` and wait to a same-process deadline thirty seconds ahead. The harness
  sends SIGUSR1 to the CLI parent after reading `ready`.
- expect: the wait returns
  `Ok (ReadinessReady (MemberReady 1 ReadableInterest) [])` before its deadline.
  Take returns `Ok (Nonblocking.Completed User1)`; the next Take returns
  `Ok (Nonblocking.WouldBlock)`. The program exits `0`.
- why: the member is registered before the handshake, and only the test sends
  the signal. This tests parent forwarding and delivery through the live claim
  without pinning a sub-deadline latency.

### surface/ffi-io/signal-claim-reads-ignored-signal

- promise class: durable host-and-interpreter invariant.
- spec: `38 §1.16.7` and Architect AC-0 R7.
- given: launch `ken run` with SIGUSR1 disposition `SIG_IGN`. Open a
  `[User1]` claim, register it for `ReadableInterest` and `LevelTriggered`,
  print `ready`, and wait to a same-process deadline thirty seconds ahead.
  The harness sends SIGUSR1 to the CLI parent after reading `ready`.
- expect: the wait reports the registered member ready; Take returns
  `Completed User1`, the next Take returns `WouldBlock`, and the program
  exits `0`.
- control: the clean `SIG_DFL` launch in
  `signal-claim-cancels-registered-wait` uses the same claim, registration
  and signal.
- why: a live claim reads the signal even when its inherited disposition is
  ignored; the parent blocks and forwards it after the ready handshake.

### surface/ffi-io/signal-claim-unregistered-signal-does-not-ready-set

- promise class: durable invariant.
- spec: `38 §1.16.2–1.16.3`, `§1.16.7` and Architect AC-0 AC-1(b).
- given: use the same clean `ken run` launch and claim `[User1]`, but do not
  register that claim. Register a fresh zero EventCounter in the same set so
  the wait has a live member. Print `ready`, wait to a same-process deadline
  three seconds ahead, and have the harness send SIGUSR1 to the CLI parent after
  reading `ready`.
- expect: the wait returns `Ok ReadinessExpired`. Let the claim bracket exit
  without Take; its release drains the unread signal. The program exits `0`.
- control: the registered case above uses the same claim, signal and wait shape
  but reports the registered member ready.
- why: a claim alone does not make a readiness set report it. Releasing without
  Take also distinguishes the specified drain from delivering the pending
  signal when the claim unblocks it.

### surface/ffi-io/signal-claim-readiness-modes-and-coalescing

- promise class: durable host-behavior invariant.
- spec: `38 §1.16.2–1.16.3`, `§1.16.7` and Architect AC-0 AC-1(f), (o), (r).
- given: at the in-process host boundary, keep a fresh claim and readiness set
  live; register the claim with `ReadableInterest`, using each of
  `LevelTriggered`, `EdgeTriggered` and `OneShot` in independent fixtures.
  Inject signals only with `tgkill` to the claim's program thread.
- expect: each fitted registration returns `Ok Unit`, uses `EPOLLIN`, and
  retains the exact Readable report mask `{EPOLLIN, EPOLLERR, EPOLLHUP}`;
  `EPOLLOUT` is outside that mask.
- expect, LevelTriggered: before a signal, a bounded future wait expires.
  After one SIGUSR1, repeated waits return the member ready while unread. Take
  returns `Completed User1`; a later wait expires.
- expect, EdgeTriggered: SIGUSR1 reports ready once. A second SIGUSR1 while
  User1 remains unread coalesces and the next wait expires. A distinct SIGUSR2
  then reports ready. Two Takes yield the set `{User1, User2}` in unspecified
  order; the next Take is `WouldBlock`. After another SIGUSR1, readiness is
  reported again.
- expect, OneShot: SIGUSR1 reports ready once. A later wait expires while the
  member remains disarmed. `readiness_rearm` returns `Ok Unit`, and the next
  wait reports the still-unread signal; Take returns `Completed User1`.
- control: `ReadableInterest` is accepted in all three modes; the Edge and
  OneShot rows differ from Level only in report delivery, not signal
  consumption.
- why: an Edge report is about a new pending signal, not a repeated delivery of
  an already-unread standard signal. OneShot requires re-arm, and Take is the
  operation that drains a delivered signal.

### surface/ffi-io/signal-claim-release-is-reported-once

- promise class: durable invariant.
- spec: `38 §1.16.2–1.16.3` and `§1.16.7`.
- given: keep a readiness set outside an idle `with_signal_claim [User1]`
  bracket. Register the claim with `ReadableInterest`, `LevelTriggered` and
  tag `7`, then let the claim bracket release while the set remains live.
- expect: the first wait returns
  `Ok (ReadinessReady (MemberReleased 7) [])` exactly once. The next wait
  returns `Ok ReadinessExpired`.
- why: releasing a registered claim removes its readiness member and reports
  that release once; the set does not own the claim.

### surface/ffi-io/signal-claim-admission-and-interest-fit

- promise class: durable invariant.
- spec: `38 §1.16.2`, `§1.16.7` and Architect AC-0 AC-1 host refusals.
- given: at the host-operation boundary, use independent fresh attempts. Open
  with an empty list; open a second `[User1]` claim while a `[User1]` claim is
  live; then open a disjoint `[User2]` claim. At the raw host request boundary,
  try masks `0`, `1 << 5`, `1 << 6` and `1 << 7` independently. With a valid
  live claim and set,
  try `WritableInterest`, `PeerClosedInterest` and `ChildExitedInterest` in
  separate registrations. Record signal and epoll syscalls.
- expect: an empty claim and each raw mask with an invalid high bit return
  `ResourceHostIO IOError.InvalidInput` before `signalfd`; an overlapping
  claim returns `ResourceHostIO IOError.AlreadyExists` before `signalfd`.
  These refusals make zero syscalls. The disjoint claim opens successfully.
  Each non-readable
  interest returns `ResourceHostIO IOError.InvalidInput` before `epoll_ctl`
  and binds only `[(Target, set)]`. A released claim is `Closed` for Take and
  registration.
- control: `ReadableInterest` is accepted for the same admitted claim in all
  three modes.
- why: admission and fit refusals have distinct causes; an unsupported
  interest cannot mask a claim-overlap result.

### surface/ffi-io/signal-claim-parent-forwarding-and-child-mask

- promise class: durable executable-edge invariant.
- spec: `38 §1.10`, `§1.11.3`, `§1.16.7` and Architect AC-0 AC-2(c), (d).
- given: for AC-2(c), launch `ken run` with SIGUSR2 blocked and SIGUSR1 at
  `SIG_DFL`. During `with_signal_claim [User1, Terminate]`, spawn
  `/bin/sh -c 'exec /bin/grep SigBlk /proc/self/status > during.txt'` and
  wait for it. Exit the claim bracket; spawn the same observer writing
  `after.txt`, and wait. After both mask observations, print `ready`, then
  block on stdin. The harness sends SIGUSR1 to the CLI parent after reading
  `ready`.
- expect: `during.txt` and `after.txt` each contain exactly the launcher's
  SIGUSR2 mask; claim-added User1 and Terminate are absent even for the child
  spawned during the claim. The worker dies by its inherited SIGUSR1
  disposition, and the CLI parent re-raises it; the observed parent status is
  signal 10.
- given: for AC-2(d), launch with SIGUSR2 blocked, claim `[User2]`, register
  that claim for `ReadableInterest` and `LevelTriggered`, print `ready`, and
  wait to a deadline three seconds ahead. The harness sends SIGUSR2 to the
  parent after reading `ready`.
- expect: the wait expires, Take returns `WouldBlock`, and the program exits
  `0`; the parent does not forward a signal the launcher had blocked.
- control: AC-2(c) uses the same parent forwarding path for an unblocked
  SIGUSR1; the difference is the launcher's blocked SIGUSR2 in AC-2(d).
- why: the child inherits the spawning thread's mask with only claim-added
  bits removed. On `ken run`, the parent forwards only claimable signals that
  were not blocked by the launcher. The parent-death lifeline remains separate.

### surface/ffi-io/signal-claim-native-quiet-take

- promise class: durable invariant.
- spec: `38 §1.16.7` native lane; the landed [parity tests] include
  `quiet_signal_claim_returns_would_block_on_both_lanes`.
- given: run the same [signal-only fixture] in the interpreter and as a
  native executable. Open `[User1]`, take once and settle the claim.
  Send no signal. Use no readiness set, timer or counter. The fixture
  succeeds only if the Take result is `Ok (Nonblocking.WouldBlock Signal)`
  and the bracket settles successfully.
- expect: native build succeeds; both executions exit `0`. A lane that
  refuses Open or Take, returns `Completed` instead of `WouldBlock`, or
  fails to settle does not pass.
- control: run the [stream exchange control](#stream-exchange-control).
  Its success does not substitute for the signal-only row.
- why: this exercises both signal operations and the empty-read outcome
  without depending on delivery timing or a readiness operation.

## Stream exchange control

Native-build the [stream-only fixture]. In a fresh writable `FS FullAccess`
root, create `px11-payload.bin` containing exactly the seven ASCII bytes
`PX11ok!`, with no newline. Run the executable from that root with
arguments `4` and `unused` (IPv4 loopback; the Unix path is not used).
Expect a successful build and execution with exit status 0. The program
returns success only after checking the received bytes against `PX11ok!`
and observing EOF after write shutdown. The control uses neither
readiness operations nor signal claims; it also applies to the signal C
ABI case in `seed-readiness-wait.md`.

## Lifetime-plan coverage

The static `SignalClaim` plan is covered by
`resource-lifetime/readiness-member-plans`; its registration binding is also
included in `resource-lifetime/readiness-registration-event-bindings`; and
its ordered Take/Register/Release trace is in
`resource-lifetime/signal-claim-ordered-event-bindings`. All three cases are
in `../../behavioral/resource-lifetime/seed-resource-lifetime.md`. These
authored expectations do not constitute external Ward monitor execution.

## Residuals

A signal sent both to the CLI parent and directly to the worker may be delivered
once or twice; no exact count is promised for that route. A thread-directed
signal sent to a non-program worker thread is not claimed to reach the program
thread's signalfd. The C-started artifact's startup posture without a live
claim remains covered by `seed-terminal-signal-disposition.md`. Native
signal delivery has no CLI parent. The [delivery tests] distinguish a
launch-blocked signal sent directly to the artifact (which takes it) from
one sent to the `ken run` parent (which does not forward it). This is a
routing difference, not a different Take rule for a pending signal.

[parity tests]: ../../../crates/ken-cli/tests/px12_readiness_wait.rs
[delivery tests]:
  ../../../crates/ken-cli/tests/px12_readiness_wait/signal_acceptance.rs
[signal-only fixture]:
  ../../../crates/ken-cli/tests/fixtures/px12_signal_claim_only.ken
[stream-only fixture]:
  ../../../crates/ken-cli/tests/fixtures/px11_stream_exchange.ken
