---
id: PX12-TIMERFD
title: "Spec 38 §1.16.4 names PX12-TIMERFD as a readiness successor, but a Ken readiness set can only expire at its own wait deadline, so a single-threaded service cannot keep a periodic or per-connection timer as a member beside its sockets. Add a monotonic timer resource with arm, disarm and expiry-count read operations and ReadableInterest registration on the host and interpreter lanes, the native lane keeping its typed refusal"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [PX12-EVENTFD]
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed scope: epoll/eventfd/timerfd/signalfd resources). Spec 38 §1.16.4 names PX12-TIMERFD. Operator 2026-11-27: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Steward-filed per COORDINATION section 2."
---

# A monotonic timer is a readiness member

## Objective

Ken source can open a timer on the monotonic clock, arm it with a first
`Deadline` and an optional period, disarm it, read its expiry count, and
register it in a readiness set with `ReadableInterest`. A wait reports
the timer ready exactly when at least one expiry is unread. The host
and interpreter lanes run it; native builds refuse it with the existing
typed `N0001` represented-unavailable refusal.

## Settled inputs (main `1b9e29428`; anchors re-checked at release)

- **Successor named.** Spec 38 §1.16.4 (`:2839`), successor sentence
  `:2906`: eventfd, timerfd and signalfd add registrable resources with
  `ReadableInterest`.
- **Clock.** §1.15 (`:2468`): `monotonic_now`, `MonotonicInstant`,
  `Deadline` and `sleep_until` (`:2474`-`:2495`), host ops
  `ClockMonotonicNow` 0x0202 and `ClockSleepUntil` 0x0203
  (`effect_v1.rs:64`-`:65`). A timer is armed with the same `Deadline`
  type, so it has no meaning outside its originating process.
- **Readiness.** §1.16.1 (`:2532`), §1.16.2 (`:2628`, mode table
  `:2679`-`:2680`). Host ops run to `ReadinessRearm` 0x0905
  (`effect_v1.rs:127`); fit is `check_fit` (`effect_v1/readiness.rs:44`).
- **Builds on `PX12-EVENTFD`.** EVENTFD adds the first counter-style kind
  and rules how a zero-count read answers through `Nonblocking`
  (`:2207`). This WP reuses that ruling rather than restating it.
- **Not cancellation.** Signal-driven cancellation of waits and
  `sleep_until` belongs to `PX12-SIGNALFD` (`:2794`), not here.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 38 text and kind lists, CV seeds, the host and interpreter
operations, the elaborator prelude and `Capability.System` exports, the
lifetime plan, and tests. No native lowering beyond exhaustive
unavailable arms.

## Acceptance

- **AC-0 (Architect, before code).** Rule:
  - the kind name, operations and signatures, effect row and grant, and
    op codes;
  - the arm form (absolute `Deadline` only, or also a relative interval),
    the period representation, and what an arm in the past does;
  - the expiry-count width and what disarm does to unread expiries;
  - which interests and modes fit, and the consumer census of every
    exact kind roster and count.
- **AC-1, readiness follows expiry.** On one set:
  - an unarmed timer leaves a bounded wait `ReadinessExpired`;
  - armed one-shot for a near deadline, the wait reports `MemberReady`
    with `ReadableInterest`; a read returns 1, and the next read answers
    the zero-count `Nonblocking` outcome;
  - after disarm, a wait past the old deadline expires.
- **AC-2, period counts.** A periodic timer read after several periods
  returns a count of at least 2 in one read.
- **AC-3, the rows bite.** Each mutation is restored byte-identically:
  - arm with a relative flag where AC-0 rules absolute, and AC-1's
    ready report reddens or its timing row reddens;
  - drop the zero-count mapping, and AC-1's second read reddens.
- **AC-4.** A native build using the new operations refuses with
  `N0001`. Each touched package test target passes on the exact
  candidate by name, and full-workspace CI is green on it.

## Stop conditions

- The contract needs a second thread, a signal handler, the wall clock,
  a kernel rule or a trusted postulate.
- The change alters an existing kind's interests, reported events or
  wire encoding, or the §1.15 clock operations.
- `PX12-EVENTFD` has not landed when implementation starts.

Checks: 4 fired. I read §1.15, §1.16.1-§1.16.4 and the host op table on
`1b9e29428`; no timer kind or op exists. 8 fired. AC-1's unarmed and
disarmed expiries separate readiness that follows expiry from a member
that is always or never ready.
