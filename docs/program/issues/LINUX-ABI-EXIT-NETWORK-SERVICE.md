---
id: LINUX-ABI-EXIT-NETWORK-SERVICE
title: "The Linux ABI exit names a Ken network service. The interpreter lane now has every operation it needs (stream listeners, accept, send and receive, readiness sets, signal claims), and LINUX-ABI-EXIT-SUPERVISOR shows the shape, but no Ken program serves a protocol. Build the service on the checked interpreter with a checked proof of its protocol state machine and of its connection policy; native rows follow native parity"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: [PX12-SIGNALFD, LINUX-ABI-BUFFER-THAW-STREAM-RELEASE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "docs/program/10-linux-abi-completion.md §6 exit; LINUX-ABI-EXIT-SERVICE-SUPERVISOR names a network service and a process supervisor. LINUX-ABI-EXIT-SUPERVISOR delivered the supervisor on the interpreter lane. Operator: \"Order the linux ABI campaign as you see fit.\" The native half waits for L1's native parity. Steward-filed per COORDINATION section 2."
---

# A Ken network service on the readiness loop

## Objective

A Ken program listens on a stream address from its argv and serves a
small line protocol, chosen at AC-0, to many clients at once. It runs
single-threaded on one readiness set, holds no unsafe pointer, and:

- accepts connections while it is serving;
- answers each complete request on its own connection, in order;
- closes a connection on a protocol error or on peer close, without
  touching any other;
- on a claimed `Terminate` or `Interrupt`, stops accepting, finishes or
  drops in-flight requests as AC-0 rules, closes every connection, and
  exits 0.

A checked proof states its protocol state machine and its connection
policy. The interpreter lane runs it end to end. A native build is pinned
by a transition sentinel until native lowering admits the program.

## Settled inputs (main `daf83e973` plus routed `01bf9ceda`)

- **Streams.** Spec 38 §1.13 (`:1621`): `with_socket_listener` (`:1670`),
  `with_socket_accept` (`:1675`), `receive_socket` (`:1685`),
  `send_socket` (`:1688`) and `shutdown_socket` (`:1691`). Per-call
  nonblocking sockets are §1.13.4 (`:2236`).
- **The loop.** §1.16 (`:2565`): readiness sets over `SocketListener` and
  `SocketStream` members with Readable and PeerClosed interests, and
  deadline waits.
- **Signals.** §1.16.7 (`:3347`): `with_signal_claim` and
  `signal_claim_take`.
- **The pattern.** LINUX-ABI-EXIT-SUPERVISOR (routed `01bf9ceda`) puts
  the proved state machine in `catalog/packages/Capability/Process/
  Supervisor.ken.md` and the program in `examples/supervisor/`. The loop
  only interprets the step's actions, and a native build is a
  transition sentinel at `error[E0075]`. Whether this program reuses that
  split is an AC-0 call.
- **Group signal.** A process-group signal can reach the program twice
  until LINUX-ABI-SIGNAL-GROUP-LATE-COPY lands. Rows send to the pid.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The service program, its proof, a conformance seed, and interpreter-lane
tests. No host, runtime, kernel or surface change, and no new operation.

## Acceptance

- **AC-0 (Architect, before code).** Rules:
  - the protocol and its framing, with a bounded request size;
  - the state machine and the proved properties. At minimum: a response
    is sent only for a complete request on that connection; no accept
    after shutdown begins; the program exits only when no connection is
    open; one connection's error never closes another;
  - where the proof and program live, and that the loop applies the
    proved transition function, not a second copy;
  - the test rows and the native sentinel.
- **AC-1.** The proof checks at zero trust: no `Axiom`, and
  `trusted_base()` unchanged as an identity set across the package load.
- **AC-2.** Interpreter-lane rows, with clients the test itself opens:
  - two concurrent clients each get their own responses, in order;
  - a malformed request closes only its connection; the other client is
    still served;
  - a SIGTERM to the service pid closes every connection, and the
    service exits 0 with no connection left open.
  Each row has a twin that fails: one shared response buffer, a missing
  claim, or an error that closes every connection must change the
  observed result.
- **AC-3.** A native build of the program is pinned by a transition
  sentinel in the `px12_readiness_wait.rs` style, with its retirement
  event named. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The program needs a new host operation, a runtime change, or an unsafe
  pointer in application Ken.
- A row depends on timing finer than the deadline contract, or on a
  signal from outside the test.
- The proof needs an `Axiom` or a kernel change.
- The loop cannot be the proved transition function without duplicating
  it.

Checks: 4 fired. I read spec 38 §1.13's stream operations, §1.16 and
§1.16.7 on `daf83e973`, and the routed supervisor's split. 3 fired. No
issue node builds the network service; LINUX-ABI-EXIT-SERVICE-SUPERVISOR
is the draft exit. 8 fired. Each AC-2 twin changes one input and must
change what a client observes.
