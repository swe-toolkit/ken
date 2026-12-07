---
id: LINUX-ABI-EXIT-DATAGRAM-PROBE
title: "No Ken program exercises datagram sockets, the injected resolver, socket options, clocks, entropy, event counters, monotonic timers, readiness rearm or the nonblocking socket operations. Build a probe with a responder mode and a client mode that resolves a name, sends entropy-tagged datagram requests under a timer-driven retry budget, and falls back to a stream exchange, with its request protocol proved, on the interpreter lane and then native"
status: merged
owner: foundation
size: L
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Operator 2026-12-04: \"yes, frame both test programs, include them in campaign scope; their satisfaction will be the program exit\", after \"Ideally we'd have coverage of all linux ABI capabilities supported by the compiler.\" docs/program/10-linux-abi-completion.md §6. Steward-filed per COORDINATION section 2."
---

# A Ken datagram probe with a timed retry budget

## Objective

`examples/datagram_probe/` runs as a responder or a client, single
threaded on one readiness set, with no unsafe pointer in application Ken.

- **Responder.** Binds a datagram socket and a reusable stream listener,
  answers each request datagram to its sender, accepts and serves stream
  connections with nonblocking accept, receive and send, and stops on a
  claimed `Terminate` or `Interrupt`.
- **Client.** Resolves the responder's name through the injected
  resolver, tags each request with an id from kernel entropy, sends it
  with nonblocking `send_to`, and waits on a monotonic timer for the
  answer. It retries within a bounded budget, drops stale and duplicate
  answers by id, and on budget exhaustion falls back to a stream
  exchange with `NoDelay` and `KeepAlive` set and read back. An event
  counter wakes the loop when the client's own state machine schedules
  work; edge-triggered members are rearmed. It reports wall-clock and
  monotonic timings on the console, normalized by the rows.

A checked proof states the request protocol: an answer is accepted only
for an outstanding id, each id is accepted at most once, retries never
exceed the budget, and the responder sends only to an address it
received from. The loop applies the proved transition function.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The surface.** Spec 38 §1.13.1 (datagrams), §1.13.2 (option
  families), §1.13.3 (injected resolver), §1.13.4 (per-call nonblocking
  sockets), §1.15 (monotonic clock, deadline sleep, entropy), §1.16
  (readiness, with §1.16.5 event counters, §1.16.6 monotonic timers,
  §1.16.7 signal claims); `catalog/packages/Capability/Net/`
  (`Datagram`, `Option`, `Resolve`, `Stream`), `Time/`, `System/Entropy`.
- **Native availability.** The datagram, option, resolver, clock,
  entropy, readiness and signal-claim operations are `NativeTested`. The
  three event-counter operations, the four timer operations and the five
  nonblocking socket operations are `RepresentedUnavailable`
  (`effect_v1.rs:369-380`). PX12-NATIVE-REARM-NONBLOCKING-PARITY lowers
  the nonblocking five; RT-NATIVE-EVENT-COUNTER-TIMER-PARITY lowers the
  other seven.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The program, its proof, a conformance seed, and rows. No host, runtime,
kernel or surface change, and no new operation.

## Acceptance

- **AC-0 (Architect, before code).** Rules the wire format, the proved
  properties, where proof and program live, the roster of host
  operations the rows must perform (at minimum every `NetDatagram*`,
  nonblocking, option, `ResolveName`, `NetConnect`, `NetListenReusable`,
  clock, `EntropyRandomBytes`, event-counter, timer, `ReadinessRearm` and
  signal-claim operation), and how a row observes each was performed
  without asserting facts about repository text.
- **AC-1.** The proof checks at zero trust: no `Axiom`, and
  `trusted_base()` unchanged as an identity set across the package load.
- **AC-2.** Interpreter-lane rows, with the test starting the
  responder: a clean exchange; a responder that drops the first k
  requests, so the client retries and succeeds within budget; a
  responder that never answers datagrams, so the client falls back to
  the stream; a duplicated answer that is accepted once; and a SIGTERM
  that stops the responder with exit 0. Each row has a failing twin, for
  example an unbounded retry, an id-blind match or a missing claim, that
  changes the observed result. No row depends on timing finer than the
  deadline contract.
- **AC-3.** Once the twelve operations above are `NativeTested`, the
  program native-builds and every AC-2 row runs the native artifact
  beside the interpreter with identical normalized observations. A
  native refusal for any other cause pins a sentinel, goes to its own
  repair WP, and the native arm moves to
  LINUX-ABI-EXIT-SERVICE-SUPERVISOR. Ruled (evt_cpq1d0baf0mc): this WP
  commits no native row. AC-3 is discharged by the written record in the
  handoff; the native arm moves to LINUX-ABI-EXIT-SERVICE-SUPERVISOR, and
  the build cost goes to RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST.
- **AC-4.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The program needs a new host operation, a runtime change, or an unsafe
  pointer in application Ken.
- The proof needs an `Axiom` or a kernel change.
- A row needs timing finer than the deadline contract or a signal from
  outside the test.

## Symptom inventory

1. Responder port observation assumed a SocketAddress-to-port projection
   the opaque surface does not export; re-keyed on the test-reserved argv
   port, with LocalAddress observed via its trace reply (Architect,
   evt_60rdx4v8z0h30). Keyed on: field access to an opaque host value.
2. Native sentinel keyed per mode, but the shipped artifact is one program
   whose native build has no per-mode lowering; the first observable
   outcome is a normalization blowup in a shared package declaration
   reached through the client (Architect, evt_cpq1d0baf0mc). Keyed on:
   per-mode observation of a single artifact.
