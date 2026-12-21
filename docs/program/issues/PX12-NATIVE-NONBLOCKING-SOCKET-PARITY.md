---
id: PX12-NATIVE-NONBLOCKING-SOCKET-PARITY
title: "The five per-call nonblocking socket operations are still RepresentedUnavailable, so a program that drains a socket until WouldBlock runs on the interpreter and is refused natively. Lower them with interpreter parity"
status: ready
owner: verify
size: L
tier: T1
gate: architect
depends_on: [PX12-NATIVE-REARM-NONBLOCKING-PARITY]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Second half of PX12-NATIVE-REARM-NONBLOCKING-PARITY, never delivered: 69bef7be0 landed ReadinessRearm only and the node was closed as merged. Found by the Steward 2026-12-21 while answering the operator on the Linux ABI exit. L1b, operator 2026-11-27: Linux ABI nodes that run alongside L1. examples/datagram_probe, an exit program, uses these operations."
---

# Nonblocking socket operations run natively

## Objective

`NetAcceptNonblocking`, `NetReceiveNonblocking`, `NetSendNonblocking`,
`NetDatagramSendToNonblocking` and `NetDatagramReceiveFromNonblocking` become
`NativeTested`: a native program that drains a socket until
`Nonblocking.WouldBlock` reports exactly what the interpreter reports.

## Fixed inputs (main `3caba8aff`)

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

- **The gap.** `ken-host/src/effect_v1.rs:377` keeps the five operations
  `RepresentedUnavailable`; every other host operation is `NativeTested`.
  `represented_unavailable_and_non_consumer_host_operations_match_the_px11_boundary`
  (`ken-runtime/src/cranelift_backend/lowering/core/tests/effects.rs`) pins the
  same five as the whole native-excluded population.
- **The host side exists.** Wire codes `0x070F` to `0x0713`; the shared executor
  admits all five through `executor_admits` for the interpreter lane.
- **The contract.** Spec 38 section 1.13.4. The surface functions, with their
  bounds checks and zero-length arms, are in
  `ken-elaborator/src/prelude/net.rs`.
- **The checked behaviour to match.** `crates/ken-cli/tests/px12_nonblocking.rs`:
  stream would-block, progress and bracket settlement (:46); datagram idle,
  empty packet and payload (:148); accept lifetime at its mint (:252).
- **The pattern.** `69bef7be0` for rearm, and the paired-row helper
  `assert_native_parity_with_args` in `px12_readiness_wait.rs`.

## Scope

Native lowering and planning of the five operations, the `Nonblocking` reply
layout, the native rosters and ABI catalog rows, the boundary test above, and
the status sentences in spec 38 sections 1.13 and 1.16.4. No new operation,
wire code, `IOError` constructor or host facility.

Added by Steward rulings `evt_6bmbpjbdq0755` and `evt_4v1k8y8dnxhhr`, all
consequences of making the operations native:

- `prelude/net.rs`: the `with_socket_accept_nonblocking` body and release only,
  with no change to a signature or to interpreter behaviour;
- `rt_native_nonblocking_bracket_terminal.rs` becomes a positive build row;
- the rosters in `ken-host/src/effect_v1.rs`,
  `native_execution_differential.rs` and `ken-verify/src/catalog.rs`;
- the planner node for the resource an accept mints;
- `abi_v1/px11_inc1_tests.rs`: positive decode rows, and the test's rename;
- prose the change makes false: spec 38 section 1.13.4, including the
  mechanism wording in "Accept and settlement", and `Datagram.ken.md`.

The spec edits need the Spec vote beside the Architect's review.

## Order of work

AC-0 to the Architect before code:

- the reply layout for `Nonblocking` over each progress type, and any new
  response constructor role;
- the lifetime of a stream minted by a nonblocking accept;
- one increment or two, by measured size. Receive and send may land first, with
  accept second. **A cut that lands fewer than five keeps this node open.**

## Acceptance

- **AC-1.** Paired rows, native against interpreter, with identical stdout,
  stderr and exit status:
  - a `OneShot` stream drain to `WouldBlock`, rearm, then a second read;
  - an `EdgeTriggered` drain without rearm;
  - nonblocking send that makes progress;
  - datagram send, and the idle, empty-packet and payload receive split;
  - nonblocking accept, with and without a waiting peer.

  Each row's base twin pins its first refusal on the base.
- **AC-2.** A mutation that maps `WouldBlock` to `Completed` in the native reply
  decoder reddens the drain row, and is restored byte-identically.
- **AC-3.** All five are `NativeTested`, and the boundary test's population is
  empty. The existing readiness-parity rows and `px12_nonblocking.rs` pass by
  name. New test files have their `scripts/ci-read-sets.d/<test-stem>.tsv` rows,
  and CI is green.

## Stop

- A row needs a new host facility, operation or wire code.
- Native and interpreter disagree on a ruled outcome and the fault is in the
  host executor.
- Spec 38 section 1.13.4 does not fix a behaviour a row needs.

## Hard-stop inventory

§1a count 0.

Checks: 6 fired: the five are the whole `RepresentedUnavailable` population,
read from the exhaustive match. 4 fired: the host operations, surface functions
and interpreter rows exist on main; no native lowering for the five was found
in `crates/ken-runtime/src`. 8 fired: a `merged` status did not show that all
six operations landed, so AC-3 is keyed on the population being empty.
