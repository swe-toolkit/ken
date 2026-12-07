---
id: RT-NATIVE-RESPONSE-OWNER-FOLDED-BRANCH
title: "A natively built program whose receive has a literal zero-length buffer window refuses at the response-owner closeout with N0003: the planner installs a response owner and a selected caller for a Vis that compile-time branch folding never lowers. Tie the owner's absence to the branch being proven dead, so the zero-window program builds with exec equal to run, while an owner whose live Vis is dropped still refuses"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [PX12-NATIVE-REARM-NONBLOCKING-PARITY]
github: null
origin: "Architect localization evt_686dznxwvg8ym (SPLIT arm of Steward evt_78y2rv2cr7p7r): PX12 REARM Inc 2's stream row reaches this guard, and a one-token blocking twin of a landed fixture reaches it on the landed base with no rearm or nonblocking operation. Linux ABI section 6 native lane; operator: L1b handles every Linux ABI node that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# A folded receive branch plans no response owner

## Objective

A natively built program whose `receive_socket` (or
`receive_socket_nonblocking`) has a literal zero-length window builds
and reports exactly what the interpreter reports: `ReadEof` with no host
call. A response owner whose Vis is live but was not lowered still
refuses at the closeout.

## Settled inputs (main `65fbdca86`; anchors re-checked at release)

- **The guard.** The response-owner closeout in
  `crates/ken-runtime/src/cranelift_backend/lowering/units.rs` refuses
  with N0003 "a forward-declared response owner has no verified selected
  incoming call" (`:9919`). Its unentered exemption (`:9901`) covers
  only relay-promoted owners and `StaticallyUnselected` callers
  (`:9342`).
- **The producer (PREDICTED by the Architect; AC-0 confirms it).**
  `receive_socket` and `receive_socket_nonblocking`
  (`crates/ken-elaborator/src/prelude/net.rs:183`, and the sibling
  `match eq_int effective (0 : Int)` at `:195`, `:269`, `:372`, `:444`)
  return `ReadEof` without a host call when the effective length is 0.
  With a literal zero window, that branch is decided at compile time.
  Only the True arm is lowered, so the Vis is never emitted. The planner
  still installs an owner and a selected caller for it, with disposition
  `None` and `source_lowered` false.
- **The witness (MEASURED on `b3b298915`; the four files involved are
  unchanged on `65fbdca86`).** `/workspaces/ken/tmp/architect-inc2-n0003/
  s1_exchange_zero.ken` is `crates/ken-cli/tests/fixtures/
  px11_stream_exchange.ken` with one change: in `check_eof`, the window
  `(0 : Int) (7 : Int)` becomes `(0 : Int) (0 : Int)`. It refuses at
  N0003 (owner 4, a blocking NetReceive). The unchanged fixture builds.
  The Inc 2 twins T1 to T4 are in the same directory.
- **Guidance, not a ruling.** Do not widen the guard to accept
  disposition `None` with `source_lowered` false on its own; that would
  also admit a lowering that drops a live Vis. Either the planner omits
  owners under a statically decided branch, or the lowering records the
  folded branch as `StaticallyUnselected`. AC-0 picks one.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The response planner or the branch-folding lowering, whichever AC-0
picks, and a row pair. There is no change to the guard's refusal for a
live Vis, the prelude bodies, the kernel, the surface or the spec.

## Acceptance

- **AC-0 (D0, Architect, on the landed base).** Confirm the mechanism
  on the witness. Rule which closure applies and the predicate that
  marks a branch as statically dead. List every other prelude or catalog
  body whose literal arguments fold a branch that holds a Vis, and say
  whether the closure covers each one.
- **AC-1.** The zero-window witness, as a fixture beside
  `px11_stream_exchange.ken`, builds natively with exec equal to run.
  Its base twin pins the N0003 refusal.
- **AC-2.** A control in which a live Vis is not lowered still refuses
  at N0003, and it passes by name. A mutation that removes the closure
  makes AC-1's row refuse again at N0003; it is restored
  byte-identically. The existing `px11_stream_socket.rs` and
  `px12_readiness_wait.rs` rows pass by name.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The closure needs a kernel, surface, spec or prelude change.
- AC-0 finds the owner is not produced by a compile-time-decided branch.
- The live-Vis control stops refusing.

## Symptom inventory

1. The closeout seat was chosen by generated-body kind (the
   specialization body), while static selections are recorded per
   `function_local`, so selections recorded in continuation-context
   bodies were dropped. Keyed on the generated-function boundary kind,
   read off the emission owner id (Architect `evt_3f5njgyza2zw1`).

Checks: 4 fired. I read the guard, its exemption and the prelude
receive bodies on `65fbdca86`, and the witness files the Architect left.
8 fired. The base twin and the live-Vis control fail on the wrong fix
in both directions: no closure keeps the row refusing, and a widened
guard admits the control. 2 fired. The exemption has two arms, and AC-0
lists the other folded-Vis sites.
