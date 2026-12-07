---
id: PX12-NATIVE-REARM-NONBLOCKING-PARITY
title: "ReadinessRearm and the five per-call nonblocking socket operations stay RepresentedUnavailable, so a native build of any program that rearms an EdgeTriggered or OneShot member, or drains a socket until WouldBlock, refuses with N0001 while it runs on the interpreter. Lower these six operations natively, so a rearm-and-drain readiness loop built natively reports, rearms and drains exactly as the interpreter does"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [PX12-NATIVE-READINESS-PARITY, PX12-NONBLOCKING, RT-NATIVE-RESPONSE-OWNER-FOLDED-BRANCH]
blocks: []
github: null
origin: "docs/program/10-linux-abi-completion.md §4 PX12 (operator-committed). Spec 38 §1.16.4 keeps ReadinessRearm and the §1.13.4 nonblocking operations RepresentedUnavailable after PX12-NATIVE-READINESS-PARITY; lanes keep ReadinessRearm and nonblocking socket native parity on L1. Operator 2026-10-30: \"Order the linux ABI campaign as you see fit.\" Steward-filed per COORDINATION section 2."
---

# Rearm and nonblocking drain run natively

## Objective

A natively built program that registers a member `OneShot`, waits,
drains it with the §1.13.4 nonblocking operations until
`Nonblocking.WouldBlock`, rearms it and waits again builds, runs and
reports exactly what the interpreter reports. Rearm admits only `OneShot`
(spec 38 §1.16.4 step 3); an `EdgeTriggered` drain without rearm is a
separate control. `ReadinessRearm` and
`NetAcceptNonblocking`, `NetReceiveNonblocking`, `NetSendNonblocking`,
`NetDatagramSendToNonblocking` and `NetDatagramReceiveFromNonblocking`
become `NativeTested`.

## Settled inputs (main `60f24865a`; anchors re-checked at release)

- **The refusal today.** Spec 38 §1.16.4 (`38-ffi-io.md:3003-3008`) keeps
  rearm and nonblocking drain `RepresentedUnavailable`. The `MODES`
  fixture's native build refuses with `N0001` at `FSOp.2309`. The
  sentinel is `readiness_modes_program_refuses_native_by_typed_cause`
  (`px12_readiness_wait.rs:578`), and it retires with this node. §1.13's
  status block (`:1678`) calls §1.13.4 interpreter-only.
- **The host operations exist.** `ReadinessRearm = 0x0905` and
  `NetAcceptNonblocking = 0x070F` through
  `NetDatagramReceiveFromNonblocking = 0x0713`
  (`ken-host/src/effect_v1.rs:130-135`). Their ABI catalog rows are
  `unavailable` (`effect_abi_v1.catalog:155-160`).
- **The interpreter rows.** `px12_nonblocking.rs` (stream would-block
  progress, datagram idle/empty/payload, accept lifetime) and
  `checked_edge_and_one_shot_dispatch_and_rearm`
  (`px12_readiness_wait.rs:478`) are the checked-lane behaviour the
  native lane must match.
- **The pattern.** PX12-NATIVE-READINESS-PARITY made the four original
  readiness operations `NativeTested`. Its paired-row helper
  `assert_native_parity_with_args` (`px12_readiness_wait.rs:505`) is the
  row form.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native lowering of the six operations, the `Nonblocking` reply layout,
paired rows, the sentinel's retirement, and the §1.13 and §1.16.4 status
turns. Event counters, timers and signal claims stay as they are. There
is no new operation, interest, mode, `IOError` constructor or wire code.

## Acceptance

- **AC-0 (D0, then Architect, before code).** On the landed base, rule:
  - the reply layout for `Nonblocking` over each progress type, and any
    new response constructor role and its interning position;
  - the accept lifetime under nonblocking accept (the stream minted
    inside the bracket), matched against `px12_nonblocking.rs:252`;
  - whether rearm and the nonblocking operations land as one increment or
    two, by measured size;
  - the consumer census: native host-effect roster, ABI catalog, executor
    roster, the sentinel's retirement, and every count-bearing sentence;
  - the §1.13 and §1.16.4 status text.
- **AC-1.** Paired rows exec = run with identical stdout, stderr and exit
  status:
  - `MODES`, with rearm;
  - a `OneShot` drain loop over a stream that reads until `WouldBlock`,
    rearms and reads again, and an `EdgeTriggered` drain without rearm;
  - the datagram idle/empty/payload split;
  - nonblocking accept.

  Each row's base twin pins its measured first refusal on the base.
- **AC-2.** A mutation that maps `WouldBlock` to `Completed` (or the
  reverse) in the native reply decoder reddens the drain row; it is
  restored byte-identically. The existing readiness-parity rows and
  `px12_nonblocking.rs` pass by name.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- A row needs a new host facility, operation, wire code or `IOError`
  constructor.
- Native and interpreter lanes disagree on a ruled outcome, and the
  disagreement is in the host executor rather than the native lowering.
- AC-0 finds that a nonblocking operation's checked behaviour is not
  fixed by spec 38 §1.13.4.

## Symptom inventory

1. The positive drain row premised a rearm of an `EdgeTriggered`
   registration, contradicted by spec 38 §1.16.4 re-arm step 3. Keyed on
   readiness mode: rearm is defined only for `OneShot` (Architect
   `evt_3vamkfgq5tqmh`).
2. A receive with a literal zero-length window gets a response owner for
   a Vis that branch folding never lowers, and it is refused at the
   response-owner closeout. Keyed on a compile-time-decided branch in the
   catalog body; pre-existing on the base, split to
   RT-NATIVE-RESPONSE-OWNER-FOLDED-BRANCH (Architect `evt_686dznxwvg8ym`).
