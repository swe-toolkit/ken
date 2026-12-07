---
id: LINUX-ABI-EXIT-SUPERVISOR
title: "The Linux ABI exit names a Ken process supervisor, and with PX12-SIGNALFD the interpreter lane has every operation it needs (spawn plans, wait, child signals, child-exit readiness, signal claims), but no Ken program supervises anything. Build the supervisor on the checked interpreter with a checked proof of its restart and shutdown state machine and of its spawn-path policy; native rows follow PX12 native parity"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: [PX12-SIGNALFD]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "docs/program/10-linux-abi-completion.md §6 exit; LINUX-ABI-EXIT-SERVICE-SUPERVISOR says its frame is written when PX12 nears landing. Operator: \"Order the linux ABI campaign as you see fit.\" The supervisor half runs on the interpreter lane now; the native half waits for L1's PX12 native parity. Steward-filed per COORDINATION section 2."
---

# A Ken process supervisor on the readiness loop

## Objective

A Ken program supervises children from a declarative plan. It runs
single-threaded on one readiness set, holds no unsafe pointer, and:

- spawns each planned child from the plan's own executable path and argv;
- on a child exit, restarts it or retires it by the child's policy;
- on a claimed `Terminate` or `Interrupt`, stops spawning, sends
  `SignalTerminate` to every live child, waits for each, and exits 0.

A checked proof states its restart and shutdown state machine and its
spawn-path policy. The interpreter lane runs it end to end. A native build
refuses before effect lowering, and a transition sentinel pins that until
native lowering admits the program.

## Settled inputs (main `0b4c434d7` plus routed SIGNALFD Spec+CV `369dd1ddf`)

- **Children.** Spec 38 §1.11 (`:1119`): `withChild` (`:1255`),
  `wait_child` returning `ChildExit` (`:1279`, `:1162`), and
  `signal_child` with `ChildSignal` (`:1445`, `:1442`). Process
  operations are native.
- **The loop.** §1.16 (`:2565`): readiness sets with
  `ChildExitedInterest` (`:2590`), level, edge and one-shot modes
  (`:2541`), and deadline waits (§1.16.3).
- **Signals.** §1.16.7 on `369dd1ddf`: `with_signal_claim` and
  `signal_claim_take` over five claimable signals, registrable with
  `ReadableInterest`. A claim blocks its signals on every `ken run` worker
  thread (§1.10).
- **The only example program** is `catalog/examples/CommandLine`. Whether
  the supervisor is an example, a catalog package with a `main`, or a
  package plus an example is an AC-0 call.
- **Native refusal.** Readiness, counter, timer and signal-claim operations
  refuse native builds with typed N0001 (§1.16.4). L1's
  PX12-NATIVE-READINESS-PARITY lowers the four readiness operations only.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The supervisor program, the proof, a conformance seed, and interpreter-lane
tests. No host, runtime, kernel or surface change, and no new operation.

## Acceptance

- **AC-0 (Architect, before code).** Rules:
  - the plan type and the policy vocabulary: at least "never restart" and
    "restart on failure up to a bound";
  - the state machine and the properties the proof states. At minimum:
    restarts never exceed a child's bound; no spawn after shutdown
    begins; the program exits only when no child is live; every spawned
    path and argv come from the plan;
  - where the proof lives, and that the program's loop is the proved
    transition function applied to observed events, not a second copy;
  - the test rows and the native-refusal row.
- **AC-1.** The proof checks at zero trust: no `Axiom`, and
  `trusted_base()` unchanged as an identity set across the package load.
- **AC-2.** Interpreter-lane rows, with children the test itself spawns:
  - a failing child restarts exactly up to its bound, then is retired;
  - a "never restart" child exits once and is not respawned;
  - a SIGTERM to the supervisor terminates and reaps every live child,
    and the supervisor exits 0 with no child left running.
  Each row has a twin that fails: a bound of one less, a missing claim, or
  a policy that respawns after shutdown must change the observed result.
- **AC-3 (recut on AC-0 evt_7n3p9h5b40eaa §6, evt_23krrk7cp91a1).** A
  transition sentinel in the `px12_readiness_wait.rs` style, with a
  MEASURED/CLAIMED/GAP doc comment. `ken native-build` of the example exits
  1, writes zero artifacts, and its first error line starts with
  `error[E0075]`. It pins only those three observations, not the
  declaration name or lane text. Its comment names its retirement: when
  native lowering admits a polymorphic application at an inductive type
  argument, it becomes the N0001 claim/readiness refusal row. Both native
  gaps (E0075 `ind_former`, and the closure-lane UInt8 reference through
  `bytes_deceq_eq`) are residuals carried to L1. Full-workspace CI is
  green on the exact candidate.

## Stop conditions

- The program needs a new host operation, a runtime change, or an unsafe
  pointer in application Ken.
- A row depends on signal timing finer than the deadline contract, or on a
  signal from outside the test.
- The proof needs an `Axiom` or a kernel change.
- The loop cannot be the proved transition function without duplicating
  it.

Checks: 4 fired. I read spec 38 §1.11 `withChild`, `wait_child`,
`signal_child`, §1.16's interests and modes, and §1.16.7 on `369dd1ddf`.
3 fired. I listed `catalog/examples` and the PX12 issue nodes; no node
builds either exit program. 8 fired. Each AC-2 twin changes one input
(the bound, the claim, or the post-shutdown policy) and must change the
observed children.
