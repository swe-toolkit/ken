# A pre-drain signal copy cannot outlive claim release

Format: `../../README.md`.
Spec: `spec/30-surface/38-ffi-io.md` §§1.10 and 1.16.7, as specified on
candidate `3abf9d9755e23958769e8237a764c9b1cb1b3f84`.
Assigned base: `57a74dc2790b1fb2f02c6e5913009201e23a593b`.

This is an authored Linux `ken run` schedule and behavioral oracle, not an
execution result. Sources are first-party Ken and the LATE-COPY rulings;
no external, `local/refs` or copyleft material was consulted.

## surface/ffi-io/signal-claim-fences-pending-parent-copy

- promise class: durable executable-edge invariant.
- spec: §1.10, **Release fence** and **Delivery boundaries**; §1.16.7,
  claim drain and restoration of the worker's mask.
- given: start an isolated `ken run` job with SIGUSR1 unblocked in the
  launcher and with default terminating disposition. Only the CLI parent
  and its worker belong to this job. The worker claims `[User1]`,
  registers the claim for level-triggered readable readiness, and
  prints `ready` inside the live bracket. After readiness, require
  `signal_claim_take` to return `Completed User1`, print `taken`, and
  return `ResourceBodyOk`. Only after `ResourceBracketOk`, print
  `settled`, block on `read ConsoleStream.Stdin 1` on an empty pipe held
  open by the harness, then exit successfully on the harness's byte.
  Any error or expiry in the fixture takes a distinct failure path.
- expect: under the schedule below, `ready`, `taken`, then `settled` in
  that order; `settled` follows parent continuation. After the parent
  has handled the queued signal and the harness opens the stdin gate, the
  CLI exits `0`, not by SIGUSR1. Do not assert the number of forwards or
  takes inside the claim, or the duration of settlement.
- control: repeat the exact schedule with release synchronization alone
  bypassed. Leave claim drain, close and mask restoration, the parent's
  ordinary forwarding, and the worker's disposition unchanged. The
  worker reaches `settled` and its stdin read while the parent is still
  stopped. On continuation the parent forwards the already queued copy
  to the live, unclaimed worker. The worker terminates by SIGUSR1 and the
  CLI re-raises it. This fails the fenced oracle; a timeout is not the
  expected twin result.

**Schedule.** Read `ready`, stop only the parent, and observe the stopped
state. With the parent still stopped, send SIGUSR1 once to the isolated
job's process group. Establish that the signal is pending in the parent
and wait for the worker's `taken` marker. The parent has not run since
the send, so that take is of the direct copy. Neither process is sent
another SIGUSR1 during the case.

Withhold parent continuation until the program thread has advanced past
`taken` to a positive scheduling checkpoint: it is blocked waiting on
the parent in release, or it has printed `settled` and is blocked in the
post-release stdin read. A process driver can distinguish these at the
blocking-call boundary; neither a fixed pause nor absence of output
establishes the first checkpoint. Use these observations to place the
processes on the required sides of the release boundary, not to pin a
particular descriptor number, private message, or syscall count. Without
one of these checkpoints the schedule has not been established.

Continue the parent and let it process the old pending signal. Keep the
stdin gate closed through that processing, so the worker cannot exit
before the forwarding opportunity. The driver must observe that the
parent finished the forwarding turn for the queued signal, or that the
job terminated by SIGUSR1; disappearance of the pending bit alone is
insufficient, because reading the signal can precede forwarding it.
On the candidate this turn can be observed by following consumption of
the queued signal through the relay's return to its wait or job exit.
If the driver observes a forward to the already settled worker, leave
stdin gated and let ordinary signal delivery run to termination. In the
fenced run, send the stdin byte only once the turn is complete and the
settled worker is waiting at the read. Do not suppress ordinary signal
delivery. A scheduling or setup failure is not a passing absence
observation.

**Why this distinguishes the fence.** The send predates the descriptor
being drained: the live claim reads its direct copy. Only the parent
copy is delayed. With the fence, the parent processes that pending copy
while the worker can still drain it, or discards it within settlement;
it cannot deliver a late copy to an unclaimed worker. Without the fence,
the same pending copy is withheld until the settled marker and stdin
read prove that the descriptor is gone and the worker is still alive
with its launch disposition restored. This is neither a forwarding test
while a claim is live nor a test with a new post-release send. The oracle
is the program's progress and termination, not its resource trace.

**Evidence boundary.** The checkpoints and the pass/fail distinction are
specified here. The existing LATE-COPY fixture's finite post-release
sleep does not supply the stdin gate, and a diagnostic pause alone does
not establish this schedule. Running this row needs a process driver
that enforces the stated checkpoints and a no-fence control run. Neither
has been executed for this seed; no implementation test, conformance
runner, CI or landing result is claimed.
