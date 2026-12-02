---
id: PX12-SIGNALFD
title: "Spec 38 §1.16.3 and §1.16.4 leave signal-driven cancellation of readiness waits and sleep_until to a signalfd successor, so a Ken service blocked in a wait cannot notice SIGTERM or SIGINT and shut down cleanly. Add a signal resource that claims a declared set of signals, reports them as a ReadableInterest readiness member and reads each delivery, on the host and interpreter lanes, the native lane keeping its typed refusal"
status: active
owner: language
size: L
tier: T1
gate: architect
depends_on: [PX12-TIMERFD]
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed scope: epoll/eventfd/timerfd/signalfd resources, cancellation and timeout in the operation type). Spec 38 §1.16.4 names PX12-SIGNALFD as the cancellation successor. Operator 2026-11-27: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Steward-filed per COORDINATION section 2."
---

# A signal set is a readiness member

## Objective

Ken source can claim a set of signals for the lifetime of a bracket,
register the claim in a readiness set with `ReadableInterest`, and read
each delivered signal. A wait that is blocked when a claimed signal
arrives reports the signal member ready, which is how a service cancels a
wait and shuts down. `sleep_until`'s cancellation is ruled by AC-0. The
host and interpreter lanes run it; native builds refuse it with the
existing typed `N0001` represented-unavailable refusal.

## Settled inputs (main `7d85490c4`; anchors re-checked at release)

- **Successor named.** Spec 38 §1.16.3 (`38-ffi-io.md:2786`, `:2794`)
  says signal-driven cancellation of wait and `sleep_until` is the
  signalfd successor, not a new outcome form. §1.16.4 (`:2910`) names
  `PX12-SIGNALFD` among the resources with `ReadableInterest`. §1.15
  (`:2498`) says sleep is uncancellable and leaves cancellation to PX12.
- **The signal posture today.** §1.10 (`:1036`): Ken changes no signal
  mask on either path, and inherited dispositions and masks pass through.
  A child starts with the inherited mask, with every Ken-established
  disposition returned to `SIG_DFL`. `ken run` executes the program in a
  threaded worker. A signalfd claim needs the claimed signals blocked, so
  this WP changes that posture and must state it.
- **The pattern.** §1.16.5 Event counters (`:2917`) and `PX12-TIMERFD`
  add counter-style readiness members on host and interpreter lanes with
  a typed native refusal; this WP follows their shape and reuses the
  zero-count `Nonblocking` read ruling (`:3003`).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 38 text (§1.10's mask sentences, §1.15's sleep sentence, a new
§1.16 subsection), CV seeds, the host and interpreter operations, the
elaborator prelude and `Capability.System` exports, the lifetime plan,
and tests. No native lowering beyond exhaustive unavailable arms.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - the kind name, operations, signatures, effect row and grant, and op
    codes;
  - which signals may be claimed (at least SIGTERM, SIGINT, SIGHUP and
    SIGUSR1), and what claiming an uncatchable or Ken-reserved signal
    returns;
  - how the claim blocks its signals on every thread that could receive
    them, including the `ken run` worker, and how the mask is restored at
    bracket exit;
  - what a spawned child inherits while a claim is live, consistent with
    §1.10's child rule;
  - whether `sleep_until` gains a cancellable form or cancellation is only
    through a readiness wait on a signal member;
  - the read result (signal number and anything else), fit, and the
    consumer census of every exact kind roster and count.
- **AC-1, a signal cancels a wait.** A program blocked in a readiness
  wait with a far deadline, holding a SIGUSR1 claim, receives SIGUSR1
  from the test: the wait returns the signal member ready well before the
  deadline, the read returns SIGUSR1, and the program exits normally. The
  same program without the claim registered expires at its deadline.
- **AC-2, the mask is scoped.** After the claim's bracket exits, a child
  spawned by the program sees the launcher's original mask, and a further
  SIGUSR1 has its inherited disposition.
- **AC-3, the rows bite.** Each mutation is restored byte-identically:
  - skip blocking the claimed signals, and AC-1 reddens (the signal is
    delivered by disposition rather than read);
  - skip the mask restore, and AC-2 reddens.
- **AC-4.** A native build using the new operations refuses with
  `N0001`. Each touched package test target passes on the exact candidate
  by name, and full-workspace CI is green on it.

## Stop conditions

- A design needs a kernel rule, trusted postulate or a change to an
  existing readiness operation's type, request record or wire code.
- The claim cannot be made to cover every receiving thread of the `ken
  run` worker without a process-wide posture change the spec does not
  state.
- A row depends on signal timing finer than the deadline contract
  promises, or on a signal from outside the test.

Checks: 4 fired. I read §1.16.3's cancellation sentence, §1.16.4's
successor list, §1.15's uncancellable sleep and §1.10's mask posture on
`fffe42d9f`. 6 fired. The threaded `ken run` worker and child mask
inheritance are not assumed; AC-0 rules both before code. 8 fired. The
skip-block mutant lets SIGUSR1 reach its disposition instead of the read,
so AC-1 separates a real claim from a member that never fires.
