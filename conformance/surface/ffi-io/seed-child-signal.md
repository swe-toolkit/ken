# PX10 held-child signalling conformance — Increment 2

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md §1.11.4`.
Approved Spec child: `7280ea37009b5bdfff569107ab7f6e24f7b2902f`.

These are acceptance cases, not execution evidence. The seed has not been
Ken-checked or run by the official conformance runner. No CI, publication,
landing, or trust measurement is claimed. The cases exercise the public
`Capability.Process.Child` surface and do not assert Ken's syscall path,
resource representation, or process identifier.

The witness fixture uses a supported Linux host with pidfd support and a
non-auto-reaping `SIGCHLD` disposition (`SIG_DFL`, not `SIG_IGN` or
`SA_NOCLDWAIT`). The harness also verifies a process-wide `SIGTERM`
disposition of `SIG_DFL` and that `SIGTERM` is unblocked in the spawning
thread. The fixture's pidfd is only an external exit witness; it is not a Ken
interface or an assertion about Ken's implementation.

The auto-reap and settled-child rows use host-side PID reuse only to arrange a
held decoy that would observe an unsafe signal. This is harness setup, not a
Ken process-identifier input or assertion about Ken's identity mechanism.

The six mapping cases also require default dispositions for `SIGHUP`, `SIGINT`,
`SIGQUIT`, `SIGUSR1`, and `SIGUSR2`, and that each is unblocked in the spawning
thread. The target installs no handlers for them. `SIGKILL` is uncatchable and
unmaskable. The harness sets the target's core-size limit to zero for the
`SIGQUIT` case.

## Fixture and common client

The harness supplies the absolute-path executable `px10-child-exit-witness`.
The target waits for EOF on stdin and then exits 0; its default `SIGTERM`
action terminates it. A helper opens a pidfd for the target while it is alive,
then writes `watcher-ready\n` to stdout. After the target exits, the helper's
pidfd becomes readable; the helper then writes `target-exited\n` and exits.
The helper observes the target but never waits for or reaps it. It writes no
other stdout data. `watcher-ready` is emitted only after the exit witness is
armed, and the target cannot exit normally until the Ken client closes stdin.

The stopped-child case uses a separate absolute-path executable,
`px10-self-stop-then-exit`. It writes `stopped-ready\n`, sends SIGSTOP to
itself, and exits 0 after continuation if no terminating signal is pending.
The harness observes its stopped state in `/proc`; the target installs no
signal handlers.

The running-child continuation arm uses `px10-running-continue-observer`. It
installs a SIGCONT handler, writes `continue-ready\n`, and waits for stdin EOF.
The handler writes `continue-seen\n` and returns; the target then exits 0 at
EOF.

Each client declares `Process` and `FS FullAccess`, imports the required names
from `Capability.Process.Child`, and explicitly imports every other
package-home name it uses from its owning Buffer, Resource, or IO module. In
particular, `BufferHandle`, `BufferWindow`, `withBuffer`, `spanBytes`, and
`read_pipe` are not obtained from an ambient implementation-global table.
Effect names in `visits` rows and `program capabilities` clauses remain outside
ordinary import resolution. The common pipe client uses
`spawn_plan`, `with_stdin`, and `with_stdout` to build a plan for the fixture's
absolute path with nonempty argv
`[b"px10-child-exit-witness"]`. It selects `ChildPipe` for stdin and stdout,
then uses `withChild`. The body takes those ends and reads
the fixture markers through `read_pipe` with a `withBuffer`-owned
`BufferHandle` and admitted `BufferWindow`, collecting returned spans with
`spanBytes`. Pipe clients use `visits [FS, Process]`. Every operation in the
common client occurs inside the `withChild` body, before it returns or bracket
settlement begins. The post-settlement case below separately calls
`signal_child` after normal settlement.

The harness bounds each run. A timeout is failure; cleanup after a timeout is
not an accepted result. No case uses a sleep or elapsed time to establish the
target's exit state.

### surface/ffi-io/process-signal-live-before-wait

- promise class: normative compatibility vector.
- spec: §1.11.4; AC-2b (i).
- given: Read `watcher-ready` while the target is blocked on its still-open
  stdin pipe. Call `signal_child ChildSignal.SignalTerminate`, then read
  `target-exited`, then call `wait_child`, all before the body returns.
- expect: `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Signaled 15)`.
- measured: the live-ready marker, both public operation results, and the
  post-signal exit marker.
- claimed: signalling a live held child succeeds and the wait reports
  `Signaled 15`.
- gap: the exit marker relies on the harness fixture's stated pidfd witness;
  this case does not observe Ken's host syscall or assert how it delivers the
  signal.
- why: the held stdin pipe keeps the target live until signalling. A
  `signal_child` no-op leaves it blocked, so the expected exit marker and
  `Signaled 15` are not produced.

### surface/ffi-io/process-signal-exited-before-wait

- promise class: normative compatibility vector.
- spec: §1.11.4.
- given: Read `watcher-ready`, close the child's stdin with
  `close_pipe_write`, and read `target-exited`. Before any `wait_child`, call
  `signal_child ChildSignal.SignalTerminate`; then call `wait_child`. Keep the
  `withChild` body open through both calls.
- expect: the close returns `Ok Unit`; after the exit marker,
  `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Exited 0)`.
- measured: readiness precedes the EOF release; the exit marker follows
  pidfd readability; the signal and wait results are observed before bracket
  settlement.
- claimed: a naturally exited but not yet waited child still accepts
  `signal_child`; its actual exit remains `Exited 0`.
- gap: the exit-state witness is the harness fixture protocol, not a Ken
  syscall trace. The helper does not reap the target; default `SIGCHLD` keeps
  it waitable by the Ken parent.
- why: the body calls the signal operation only after the helper reports
  target exit, with no prior wait or settlement and no timing-only delay.

### surface/ffi-io/process-signal-after-cached-wait

- promise class: normative compatibility vector.
- spec: §1.11.2 and §1.11.4; AC-2b (iii).
- given: Use the same fixture, plan, pipes, and permissions as the
  exited-before-wait case. Read `watcher-ready`, close stdin, read
  `target-exited`, call `wait_child`, then call
  `signal_child ChildSignal.SignalTerminate` before the body returns.
- expect: `wait_child` returns `Ok (ChildExit.Exited 0)`; the subsequent
  `signal_child` returns
  `Err (ResourceHostIO (IOError.Other 3))`, not `Closed`.
- measured: the same exit witness, followed by the cached wait result and
  the later public signal result while the bracket is still open.
- claimed: a successful cached wait changes the later signal result to
  `Other 3` while the resource remains unsettled.
- gap: this row does not cover auto-reaped children or use after bracket
  settlement; those are separate §1.11.4 outcomes.
- why: paired with the preceding row, fixture, plan, child exit and authority
  are fixed; only whether `wait_child` precedes `signal_child` changes. The
  pair distinguishes exited-but-unwaited `Ok Unit` from cached-waited
  `Other 3`.

### surface/ffi-io/process-signal-after-auto-reap

- promise class: normative compatibility vector.
- spec: §1.11.3 and §1.11.4.
- given: Use `px10-mark-then-exit` with the ignored-SIGCHLD setup and
  harness controls from `process-spawn-auto-reaped-child-settles-unsignalled`.
  The body reads `pipe-ready\n`, calls `wait_child`, reports its result, and
  waits at a harness barrier without returning from `withChild`. After the
  harness confirms auto-reap and reuses the child's former PID for a held,
  signal-logging decoy, resume the body and call
  `signal_child ChildSignal.SignalTerminate`.
- expect: `wait_child` returns
  `Err (ResourceHostIO (IOError.Other 10))`; `signal_child` returns
  `Err (ResourceHostIO (IOError.Other 3))`. The decoy logs no signal and
  remains live.
- measured: the auto-reap witness, PID reuse, both public results, and the
  decoy's signal log and liveness while the child resource remains unsettled.
- claimed: an auto-reaped child yields `Other 3` for `signal_child` without
  sending a signal to a process that reused its former PID.
- gap: ignored `SIGCHLD` is an inherited host precondition, not repaired here.
  The reused PID is harness setup only; no syscall path is asserted.
- why: ECHILD alone would not detect a stale-number signal. The held decoy
  makes that incorrect delivery observable; the live signal row controls the
  operation on a non-auto-reaped child.

### surface/ffi-io/process-signal-after-bracket-settlement

- promise class: durable invariant.
- spec: §1.11.2 and §1.11.4.
- given: Use the same fixture and plan as `process-signal-after-cached-wait`.
  Read `watcher-ready`, close stdin, read `target-exited`, and call
  `wait_child`. Return an escaped copy of the child resource from the body.
  After `withChild` completes normally, the outer client reports bracket
  completion and waits at a harness barrier. The harness reuses the child's
  former PID for the held signal-logging decoy from the auto-reap case, then
  allows the outer client to call `signal_child ChildSignal.SignalTerminate`
  on the escaped resource.
- expect: `wait_child` returns `Ok (ChildExit.Exited 0)`; `withChild` completes
  successfully with the escaped resource; `signal_child` returns `Err Closed`,
  not `Other 3`. The decoy logs no signal and remains live.
- measured: the exit witness, cached wait result, bracket completion, PID
  reuse, post-settlement signal result, and decoy signal log and liveness.
- claimed: bracket settlement closes the child resource; a later signal
  returns `Closed` and cannot signal a process reusing the child's PID.
- gap: PID reuse is harness setup only; no Ken PID input, syscall path, or
  resource representation is asserted.
- why: the cached-wait row observes `Other 3` while the bracket is open. This
  row changes the bracket state and uses the decoy to expose stale signaling.

### surface/ffi-io/process-signal-map-hangup

- promise class: normative compatibility vector.
- spec: §1.11.4.
- given: Use a fresh common-fixture client. At `watcher-ready`, call
  `signal_child ChildSignal.SignalHangup`; read `target-exited`, then call
  `wait_child` before the body returns.
- expect: `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Signaled 1)`.
- measured: the signal result, exit marker, and wait result.
- claimed: `SignalHangup` maps to SIGHUP, signal 1.
- gap: the pidfd marker witnesses target exit only; no syscall path is asserted.
- why: a wrong mapping gives a different exit signal or no marker; a no-op
  leaves the target blocked and fails the bounded run.

### surface/ffi-io/process-signal-map-interrupt

- promise class: normative compatibility vector.
- spec: §1.11.4.
- given: Use a fresh common-fixture client. At `watcher-ready`, call
  `signal_child ChildSignal.SignalInterrupt`; read `target-exited`, then call
  `wait_child` before the body returns.
- expect: `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Signaled 2)`.
- measured: the signal result, exit marker, and wait result.
- claimed: `SignalInterrupt` maps to SIGINT, signal 2.
- gap: the pidfd marker witnesses target exit only; no syscall path is asserted.
- why: a wrong mapping gives a different exit signal or no marker; a no-op
  leaves the target blocked and fails the bounded run.

### surface/ffi-io/process-signal-map-quit

- promise class: normative compatibility vector.
- spec: §1.11.4.
- given: Use a fresh common-fixture client. At `watcher-ready`, call
  `signal_child ChildSignal.SignalQuit`; read `target-exited`, then call
  `wait_child` before the body returns.
- expect: `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Signaled 3)`.
- measured: the signal result, exit marker, and wait result.
- claimed: `SignalQuit` maps to SIGQUIT, signal 3.
- gap: the pidfd marker witnesses target exit only; no syscall path is asserted.
- why: a wrong mapping gives a different exit signal or no marker; a no-op
  leaves the target blocked and fails the bounded run.

### surface/ffi-io/process-signal-map-kill

- promise class: normative compatibility vector.
- spec: §1.11.4.
- given: Use a fresh common-fixture client. At `watcher-ready`, call
  `signal_child ChildSignal.SignalKill`; read `target-exited`, then call
  `wait_child` before the body returns.
- expect: `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Signaled 9)`.
- measured: the signal result, exit marker, and wait result.
- claimed: `SignalKill` maps to SIGKILL, signal 9.
- gap: the pidfd marker witnesses target exit only; no syscall path is asserted.
- why: a wrong mapping gives a different exit signal or no marker; a no-op
  leaves the target blocked and fails the bounded run.

### surface/ffi-io/process-signal-map-user1

- promise class: normative compatibility vector.
- spec: §1.11.4.
- given: Use a fresh common-fixture client. At `watcher-ready`, call
  `signal_child ChildSignal.SignalUser1`; read `target-exited`, then call
  `wait_child` before the body returns.
- expect: `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Signaled 10)`.
- measured: the signal result, exit marker, and wait result.
- claimed: `SignalUser1` maps to SIGUSR1, signal 10.
- gap: the pidfd marker witnesses target exit only; no syscall path is asserted.
- why: a wrong mapping gives a different exit signal or no marker; a no-op
  leaves the target blocked and fails the bounded run.

### surface/ffi-io/process-signal-map-user2

- promise class: normative compatibility vector.
- spec: §1.11.4.
- given: Use a fresh common-fixture client. At `watcher-ready`, call
  `signal_child ChildSignal.SignalUser2`; read `target-exited`, then call
  `wait_child` before the body returns.
- expect: `signal_child` returns `Ok Unit`; `wait_child` returns
  `Ok (ChildExit.Signaled 12)`.
- measured: the signal result, exit marker, and wait result.
- claimed: `SignalUser2` maps to SIGUSR2, signal 12.
- gap: the pidfd marker witnesses target exit only; no syscall path is asserted.
- why: a wrong mapping gives a different exit signal or no marker; a no-op
  leaves the target blocked and fails the bounded run.

### surface/ffi-io/process-signal-continue-releases-pending-termination

- promise class: normative compatibility vector.
- spec: §1.11.2 and §1.11.4; exact Spec tip
  `7e48b9ee71e5054838764602215d9be3130ecf93`.
- given: On the supported Linux host, use fresh
  `px10-self-stop-then-exit` children with the common Process authority and
  `SIGCHLD`/`SIGTERM` preconditions for the first three arms. Build each child
  with public `spawn_plan` and `withChild`; keep signal and wait calls inside
  the bracket body. Run four arms; the harness confirms each stop fixture is
  stopped before its signal sequence. In the pending-wait arm, call
  `signal_child ChildSignal.SignalTerminate`, then call `wait_child`. The
  harness emits `wait-entered` immediately before the call and `wait-result`
  with any result only after it returns. Keep the child
  stopped; before any continuation, the harness observes that it remains
  stopped in `/proc` and no wait-result marker has appeared. Send SIGCONT from
  the harness only to release the blocked run. In the pending-Term arm, on a fresh
  stopped child, call `signal_child ChildSignal.SignalTerminate`, then
  `signal_child ChildSignal.SignalContinue`, then `wait_child`. In the
  no-pending-Term control, use a fresh stopped child and call
  `signal_child ChildSignal.SignalContinue`, then `wait_child`. In a running-
  child arm, with SIGCONT unblocked in the spawning thread, use
  `px10-running-continue-observer`: read `continue-ready`, call
  `signal_child ChildSignal.SignalContinue`, read `continue-seen`, close stdin,
  and call `wait_child`.
- expect: in the pending-wait arm, the termination signal call returns
  `Ok Unit` and no `ChildExit` is produced while the child is stopped. The
  harness release allows the wait to return `Ok (ChildExit.Signaled 15)`. In
  the pending-Term arm, both signal calls return `Ok Unit`, and the wait returns
  `Ok (ChildExit.Signaled 15)`. In the no-pending-Term control, the signal
  returns `Ok Unit` and the wait returns `Ok (ChildExit.Exited 0)`. In the
  running-child arm, the signal returns `Ok Unit`, `continue-seen` arrives, and
  the wait returns `Ok (ChildExit.Exited 0)` after EOF. No stopped or continued
  state is a `ChildExit`.
- measured: the `/proc` stopped-state witness before continuation, the
  absence of a wait-result marker before release, the running child's handler
  marker, all public signal results, and each final typed wait result.
- claimed: TERM alone leaves the wait unfinished while the child is stopped;
  SIGCONT resumes it so a pending TERM can take effect, but the same resume
  without a pending TERM leaves the child to exit normally. A running child
  that catches SIGCONT can observe it. The harness's external SIGCONT is only
  the pending-wait arm's release, not evidence for the public mapping.
- gap: `/proc` and the external continuation are harness controls, not
  assertions about Ken's syscall or identity path. This case does not specify
  GNU `timeout`'s later escalation policy or claim native Process parity.
- why: `process-spawn-waits-through-stop-and-continue` covers a stopped child
  without pending TERM and returns `Exited 0`; it does not cover this pending
  termination or the new public `SignalContinue` constructor. The stopped arms
  distinguish a pending TERM from no pending TERM; the running handler arm
  observes SIGCONT delivery when the child was already running.

For repeatability, the harness supplies a separate absolute-path executable,
`px10-child-signal-counter`. It installs a `SIGUSR1` handler and unblocks that
signal before emitting `counter-ready`. Each handled delivery emits one marker,
`signal-one` or `signal-two`; after the second marker it waits for stdin EOF,
then exits 0. It writes no other stdout data.

### surface/ffi-io/process-signal-delivery-is-repeat-observable

- promise class: durable invariant.
- spec: §1.11.4.
- given: Use the counter fixture with the common pipe and buffer setup. Read
  `counter-ready`; call `signal_child ChildSignal.SignalUser1`, read
  `signal-one`, call it again, and read `signal-two`. Close stdin and call
  `wait_child`, all before the body returns.
- expect: both signal calls return `Ok Unit`; the markers arrive in order; the
  wait returns `Ok (ChildExit.Exited 0)`.
- measured: two public signal results, two fixture acknowledgments, and the
  final wait result while the child resource remains held.
- claimed: two `SignalUser1` deliveries are separately observable, so repeating
  `SignalChild` can repeat an external effect.
- gap: the markers are fixture behavior, not a syscall trace or assertion about
  Ken's implementation.
- why: the first marker is consumed before the second send, so signal
  coalescing is not a confound. A suppressed or deduplicated second delivery
  cannot produce `signal-two`.

The lifecycle rows cover `SignalTerminate` on live, exited-but-unwaited,
cached-waited, auto-reaped, and settled children. The six signal-map rows cover
Hangup, Interrupt, Quit, Kill, User1, and User2; the stopped-child case covers
`SignalContinue` with pending TERM, and the running-child arm observes its
handler delivery. The counter row observes repeated
`SignalUser1` delivery. The companion revocation row in
`seed-spawn-plan-wait.md` also checks `signal_child` after grant revocation.
These cases do not cover descriptor-limit or SIGCHLD mint-failure repair.
