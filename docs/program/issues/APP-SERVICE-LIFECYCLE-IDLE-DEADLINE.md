---
id: APP-SERVICE-LIFECYCLE-IDLE-DEADLINE
title: "A client that opens a connection to kv_service or file_service and sends part of a request, or nothing, holds its socket, readiness registration and pending octets until the whole service shuts down: the shared service shell waits on readiness with a forever deadline and has no per-peer idle limit. Close a peer that has received no octets for the application's idle allowance"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-SERVICE-LIFECYCLE-CHUNKED-SEND]
blocks: []
github: null
origin: "L3b runway after APP-SERVICE-LIFECYCLE-CHUNKED-SEND. docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md, candidate workload 2: exercise a valid request, a malformed request, and a storage failure or timeout; the storage failure is APP-KV-SERVICE-DURABLE G4, the timeout is absent. examples/kv_service/README.md: 'There is no idle timeout.' Steward-framed."
---

# Idle deadline in the service shell

## Objective

Each application passes `serve` an idle allowance. The shell closes a peer,
without a reply, once that peer has received no octets for the allowance.
Other peers and the handler state are unaffected. `kv_service` and
`file_service` each supply their own allowance.

## Settled inputs (main `fc08acc6c`; anchors perishable)

- **Cause.** `Lifecycle.ken.md` calls `readiness_wait a set forever` (near
  `:301`), with `forever` at the maximum instant (near `:722`). No peer
  state records time, so an idle peer is released only at shutdown.
- **Spec.** Spec 76 §1.3 fixes `serve`'s parameters ("There is no
  configuration record") and says readiness expiry shuts the shell down.
  This WP adds one parameter, the idle allowance in nanoseconds. It also
  replaces the expiry rule: an expiry closes the idle peers and the loop
  continues. Signal, budget and tag exhaustion stop the shell as before.
- **Enablers.** `Capability.Time.Monotonic.monotonic_now`, lifted with
  `host_clock` (as `examples/datagram_probe` does), and
  `Deadline.MkDeadline`. The Clock effect needs no program capability
  declaration. An expiry wake counts against the event budget like any
  other loop event.

## Scope

1. The spec-author stages the spec 76 amendment, and Ergo integrates it, as
   for CHUNKED-SEND.
2. In `Lifecycle.ken.md`, record each peer's last-receipt instant at accept
   and on every read that returns octets. Wait until the earliest peer
   deadline, or `forever` with no peers. Close every peer past its deadline.
3. `kv_service` and `file_service` each pass a named constant of at most 2
   seconds. Replace "There is no idle timeout" in the kv_service README.
4. CLI rows in `cat_file_service.rs` and the kv_service test files.

There is no HTTP 408 reply and no change to `step`, the handlers, the send
path or the log.

## Acceptance

- **AC-1.** A peer sends a partial request head and then nothing. It reads
  EOF (0 bytes, connection closed) within the allowance plus a stated
  margin. The row's read timeout must exceed that bound: at base the read
  times out without EOF, and the row fails on that distinction, not on "no
  reply".
- **AC-2.** While the idle peer is held, a second peer gets its 200. After
  the idle close, a third peer also gets its 200.
- **AC-3.** A peer sends one request in pieces spaced at about half the
  allowance, with total time above the allowance. It gets its 200.
- **AC-4.** The existing kv_service and file_service rows pass unchanged,
  including signal and budget shutdown.
- **AC-5.** A peer is silent 1.5 s after connect, then sends a partial
  head and nothing more. It reads EOF no earlier than the allowance after
  that write began (strict, client-observed). The read watchdog is 30 s.
- **Mutation.** Setting the last-receipt instant at accept only, never
  refreshed on a read, turns `idle_close_counts_from_the_last_receipt` red
  at its not-before assertion.

## Hard-stop inventory

§1a count 3 (next trigger at 6; Research advisory `evt_39bdnvze0q7ha`,
Architect ruling `evt_7c38ggghx2ysa`). Symptom inventory:

1. peer B's EOF observed across peer A's dispatches
   (`evt_1kjye1r4ksqt1`).
2. peer B's silence observed across one peer A 413 dispatch
   (`evt_2rs9dkz2fmc2d`).
3. the accept-only mutant's expiry hidden by the same peer's own
   per-piece dispatch; AC-3 passes under the mutation
   (`evt_3erea5jkwd9r0`).

§1b count 3 of 3. Shared predicate: a row's timing observation depends on
service dispatch durations the row does not control.

Closure (Architect `evt_7c38ggghx2ysa`): idle-deadline rows put strict
assertions on the not-before side of the allowance; any closes-by bound is
a watchdog only. If the accept-only mutant passes AC-5 (p_w at least L),
stop; a test-settable allowance is then the Steward's scope question.

## Stop conditions

- The readiness or clock contracts cannot give the deadline without a new
  primitive or capability. Report the missing operation and stop.
- Any spec 76 law other than the `serve` signature and the expiry rule must
  change. Report it to the Architect before editing.
- `SPEC-PROTOCOL-HTTP1-ROUTING` or `SPEC-DATA-JSON-BODY-DECODE` lands first
  and moves the `serve` call sites. Rebase; this is not a stop.

Checks: 4 fired: `monotonic_now : ClockIO MonotonicInstant visits [Clock]`
is declared in the prelude and reached through `Capability.Time.Monotonic`.
`examples/datagram_probe` lifts it with `host_clock AFull MonotonicInstant
monotonic_now` under a declaration with no Clock entry, and `readiness_wait`
takes a `Deadline`. 8 fired: the base observation for an idle peer is a
read that blocks with no reply, which a "no reply" assertion cannot tell
from a close. AC-1 requires EOF inside a bounded read.
