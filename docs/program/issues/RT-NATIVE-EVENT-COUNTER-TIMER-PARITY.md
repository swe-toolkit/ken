---
id: RT-NATIVE-EVENT-COUNTER-TIMER-PARITY
title: "The three event-counter and four monotonic-timer operations stay RepresentedUnavailable, so a native build of any program that opens a counter or arms a timer refuses N0001 while it runs on the interpreter, and the datagram probe exit program cannot run native. Lower the seven operations natively, so a counter-and-timer readiness loop built natively reports exactly what the interpreter reports"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [PX12-NATIVE-REARM-NONBLOCKING-PARITY]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Operator 2026-12-04: the tree-mirror and datagram-probe programs join the Linux ABI exit (\"their satisfaction will be the program exit\"). docs/program/10-linux-abi-completion.md §6 also forbids an operation that is unavailable only because nobody promoted it. Steward-filed per COORDINATION section 2."
---

# Event counters and monotonic timers run natively

## Objective

A natively built program that opens an event counter and a monotonic
timer, registers both in a readiness set, adds to the counter, arms,
disarms and rearms the timer, waits and takes from each, builds, runs and
reports what the interpreter reports. `EventCounterOpen`,
`EventCounterAdd`, `EventCounterTake`, `MonotonicTimerOpen`,
`MonotonicTimerArm`, `MonotonicTimerDisarm` and `MonotonicTimerTake`
become `NativeTested`.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The refusal today.** Spec 38 §1.16.4 keeps the counter (FSOp
  2310-2312) and timer (2313-2316) operations `RepresentedUnavailable`;
  a native build refuses `N0001` "represented unavailable lane". They
  are admitted on the interpreter through `executor_admits`
  (`ken-host/src/effect_v1.rs:369-380`, `:386`).
- **The contracts.** §1.16.5 (event counters) and §1.16.6 (monotonic
  timers); the kinds are `ResourceKind.EventCounter` (tag 11) and
  `ResourceKind.MonotonicTimer` (tag 12).
- **The pattern.** PX12-NATIVE-READINESS-PARITY and
  PX12-NATIVE-REARM-NONBLOCKING-PARITY: native emitters, ABI catalog
  rows turned available, and paired rows with
  `assert_native_parity_with_args`. Measured at D0 on `c94dab249`
  (`evt_4vw3vwpkqeq35`): the landed precedent is ReadinessRearm and its
  paired-row harness only. The five nonblocking socket operations
  (0x070F-0x0713) remain unavailable despite that commit's message; do
  not rely on them. Spec 38 §1.16.4's Rearm status text is stale.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native lowering of the seven operations, their reply layouts, paired
rows, the retirement of any sentinel pinning their refusal, and the
§1.16.4 to §1.16.6 status turns. No new operation, interest, mode or wire
code.

## Acceptance

- **AC-0 (D0, then Architect, before code).** Rule the reply layouts,
  timer expiry counting under the deadline contract, one or two
  increments by measured size, and the consumer census (native
  host-effect roster, ABI catalog, executor roster, sentinels and every
  count-bearing sentence).
- **AC-1.** Paired rows, exec = run with identical stdout, stderr and
  exit status: counter add-then-take, counter readiness wake, timer
  one-shot expiry, disarm before expiry, rearm, and a periodic timer's
  expiry count read through take. A mutation in one emitter reddens its
  row; restore it byte-identically.
- **AC-2.** The interpreter counter and timer rows still pass by name.
- **AC-3.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- A row needs timing finer than the deadline contract.
- The lowering needs a runtime representation change or a new operation.

## Adopted rulings (binding over the text above)

- **AC-0** (Architect `evt_62tcbtq7edt3c`, adopted). The C reply tag
  `reply.event_count` is 16. The Arm request is one replaced five-field
  `MonotonicTimerArmRequestV1` record (timer, first, first_in_domain,
  period, period_kind) with no second size form. Precedence: the ABI
  refuses only malformed discriminants, and the executor decides domain
  errors after admission. There is no native clock code: the shared
  executor does the deadline translation. The AC-0 lists the rows: A is
  a1 to a3, B is b1 to b4 (b4 asserts count >= 2 and exits with a stable
  status), and each increment flips its own catalog rows, roster entries,
  executor exceptions and sentinels.
- **Spec child.** The spec 38 sections 1.16.4 to 1.16.6 status turns,
  C tag 16, the Arm record and the seed rows are a Spec child
  (`a10d086d6`), not Runtime edits.
- **In-WP enabler.** The `uint64_to_int` native primitive-inventory
  entry in `lowering/core/primitive.rs` is in scope, limited to that
  entry and its route, with one unit pin. a3's count above i64::MAX is
  the big-value witness.
- **Increment C** (`evt_5tffrbbwg81rm`) closes AC-1's periodic row. It
  stacks on B-r2 and carries the carried ClockSleepUntil deadline reader
  (exact MkDeadline and MkMonotonicInstant identity, then the existing
  u64 narrowing), the bare Sleep matcher and the AC-0a owner-planted
  endpoint. Controls: m-b4, MB1 and m-a0a. The c1 probe (a sleep inside a
  counter bracket) is not an acceptance row. It is
  `RT-NATIVE-BRACKETED-CLOCK-SLEEP-PARITY`.
- **Routing order.** A and the Spec child, then B-r2, then C.

## Landed increments

- **B r2 landed** as squash
  `4075e8a2e6c999bf198d9178ad5316c024d76c3f` after DURABLE on
  2026-12-09.
- **C r1 landed** as squash
  `7d345c4850d6e60ebc67fd5890486cd51bc7c1c9` on 2026-12-09; the node is
  complete.
