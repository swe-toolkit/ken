---
id: RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY
title: "The grafted-spine control graph judges each seed off one member-blind, kind-blind absorbing summary, so a nested activation's terminal is charged to the outer seed and PX8-F owner 1 refuses. Replace reachability() with the seed-relative IFDS law (entry kind, member absorption, abort record) under one proof"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY]
blocks: []
github: null
origin: "CAPACITY §1a stop 18 (Architect HOLD evt_2r24qe3a50n0k), Research advisory evt_675t9ggmtrqa5, Architect law ruling evt_42pp63ymp7m5x; absorbs the O3 abort-classification carry (evt_crkg9y08a4g0). Steward scope call evt_5wwzm7489jp88. Sequenced after RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE on L1 (no product path consumes a per-owner verdict). Steward-framed 2026-12-16."
---

# Seed-relative reachability for the grafted-spine graph

## Objective

`grafted_spine_control_graph.rs` judges every seed under one seed-relative
law with one proof, the standard IFDS soundness argument over a finite
distributive fact domain with Dyck-matched calls. PX8-F owners 0, 1 and 2
are Ok.

## Settled inputs (candidate `878944dbc` plus CAPACITY's O1)

- **The wall.** CAPACITY inventory entries 17 and 18 and the O3 carry share
  one predicate: a per-seed verdict read off one member-blind, kind-blind
  summary. reachability() fills `terminal_nodes` from every member
  (:906-922), and every node in that set absorbs for every seed (:958).
  Owner 1 (member 1634) reaches {Response(0) L378, Response(1) L217}
  because Response(1) block141 calls Ctx(0), and Ctx(0)'s P3 call enters
  Response(0).
- **O1 lands with CAPACITY.** `GraftedSpineEntryKind` (Dispatch,
  ValueReturning) is recorded by the emitting seat. P3 is ValueReturning;
  P1 and P2 are Dispatch.
- **Continuation past a terminal is already in the graph.** Flow out of a
  terminal node is recorded at :649-653 (`prior = local` after the
  TerminalDispatch allocation at :628). The :958 skip discards it.
- **Abort is on the emitter record.** calls.rs:3041 returns `iconst 0` with
  TrapWord set and records `FrameTerminalKind::Abort`. The class comes from
  the emitting call, never from the status word (frame_validation.rs:190-192).
- **Consumers.** query()'s only caller is
  `observe_actual_lowering_validation` (:768), gated on test support; the
  only test consumer is `crates/ken-cli/tests/px8f_buffer_native.rs`.

## The law (Architect `evt_42pp63ymp7m5x`)

- Facts: Zero, plus Unsettled(M) for each member M.
- Dispatch seed of M: Unsettled(M) passes into the callee entry and flows
  back to the return site through the callee's Normal exit.
- ValueReturning seed of M: Unsettled(M) is born at the callee entry; the
  callee's Normal exit discharges it (units.rs:6869 and :4335 deliver the
  value).
- Non-seed call: caller facts flow only on the call-to-return-site edge.
- M terminal: kills Unsettled(M). Reaching an M terminal with the fact
  already dead is the double-settlement error.
- Terminal of another member: identity on M's facts; control continues.
- Abort exit (`return_status_is_abort`, or an emitter-recorded
  `FrameTerminalKind::Abort`): kills every fact; not an error.
- A Normal frame exit with Unsettled(M) live is the unsettled error, except
  the ValueReturning callee exit.
- Verdict: Ok iff no error fact is reachable and the M terminals that kill
  on some realizable path equal the row's selection (Specialized: exactly
  the selected terminal; Deferred: the selected set).

## Acceptance

- **AC-1.** PX8-F owners 0, 1 and 2 are Ok under the law. CAPACITY's rows
  and the existing graph unit tests stay green and unmodified, except the
  owner-1 expectation the law changes.
- **AC-2, mutations.** Each reddens the named row, then is reverted:
  - N1, drop the member/scope terminal-selection rule: the synthetic row
    `another_members_terminal_is_identity_and_control_continues` refuses by
    double settlement. Owner 1 reporting "reaches terminals {Response(0)
    L378, Response(1) L217}" (N1') is diagnostic only, not a reddening row.
  - N2, P3 as Dispatch: owners 0 and 1 report unsettled at the caller exit.
  - N3, drop the Abort-record disjunct: a new synthetic row, a Dispatch
    seed whose callee's only exit is a status-0 Return carrying an Abort
    record, is Ok with the disjunct and refuses without it (N3 is inert on
    PX8-F).
  - N4, synthetic self-nesting Response(n) -> Ctx -> Response(n): Ok when
    the outer settles after the inner returns; refuses unsettled when the
    outer only exits normally after the inner settles.
  - N5, synthetic double settlement: refuses.
  - N6, let caller facts flow into a non-seed callee alone: reddens owner 1,
    or else a synthetic row with a non-seed call whose callee holds an M
    terminal. (Amendment of record evt_2rvs861en1z34.)

## Stop conditions

- A selected terminal lies deeper than the seed's callee entry, inside a
  further call. Measure call-nesting distance per selected terminal first.
- Any PX8-F owner refuses under the law.
- A TrapWord or Abort-record path is resumed by a handler, so it is not an
  abort at runtime.

Checks: 5 fired: the law reads entry kind on the call (O1), member on
GraftedSpineTerminal.member, and abort class on the FrameTerminal emitter
record, each the plane that carries it. 7 fired: the Architect re-ran the
owner-1 counterexample against the law as written; expected Ok, so a
refusal is a stop. 8 fired: N3 is inert on PX8-F and has its own synthetic
row.
