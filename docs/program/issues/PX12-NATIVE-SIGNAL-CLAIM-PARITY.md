---
id: PX12-NATIVE-SIGNAL-CLAIM-PARITY
title: "Both Linux ABI exit programs, the line service and the supervisor, shut down through a signal claim, and SignalClaimOpen and SignalClaimTake stay RepresentedUnavailable, so neither program can build natively whatever else lands. Lower the two signal-claim operations natively, so a natively built program that claims, waits on and takes signals behaves as the interpreter does, and its children start with the inherited mask"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: [PX12-SIGNALFD, PX12-NATIVE-READINESS-PARITY, LINUX-ABI-EXIT-NETWORK-SERVICE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "docs/program/10-linux-abi-completion.md §6 exit: both programs run as native binaries. LINUX-ABI-EXIT-SUPERVISOR and LINUX-ABI-EXIT-NETWORK-SERVICE use with_signal_claim and signal_claim_take; spec 38 §1.16.4 keeps both RepresentedUnavailable. Operator: \"Order the linux ABI campaign as you see fit\"; L1b runs Linux ABI nodes that can run alongside L1, which keeps ReadinessRearm and the nonblocking socket operations. Steward-filed per COORDINATION section 2."
---

# Signal claims run natively

## Objective

A natively built program that opens a signal claim, registers it in a
readiness set, waits, takes the signal and releases the claim reports
exactly what the interpreter reports: the same `Signal`, the same
`WouldBlock`, the same readiness events, and the same `ResourceError`
for each refusal. A child spawned while a claim is live starts with the
mask the program inherited. `SignalClaimOpen` and `SignalClaimTake`
become `NativeTested`.

## Settled inputs (main `d5a807141`; released on the NETWORK-SERVICE landing)

- **The refusal today.** Spec 38 §1.16.4 (`38-ffi-io.md:2971`) keeps the
  claim operations `RepresentedUnavailable`, refused with `N0001` at
  FSOp 2317-2318. The C ABI rows are `unavailable`
  (`effect_abi_v1.catalog:168-169`).
- **The contract.** §1.16.7 (`:3445`) states the open steps (signalfd,
  then `pthread_sigmask` on the program thread), take, release, fit and
  reports. The shared executor already implements them
  (`ken-host/src/effect_v1/signal.rs`), and spawn resets the child mask
  (`process_v1.rs:525`).
- **The posture sentence that must change.** §1.10 (`:1066`) says the
  C-started native artifact changes no signal mask and never holds a
  claim. The worker-mask paragraph after it covers `ken run` only.
- **The sentinel.** `signal_claim_program_refuses_native_by_typed_cause`
  (`px12_readiness_wait.rs:710`) says it retires with native signal
  parity.
- **The pattern.** PX12-NATIVE-READINESS-PARITY (`d5a807141`) made four
  readiness operations `NativeTested` across the ABI catalog,
  `abi_v1.rs`, `effect_v1.rs`, effect lowering, static-transition
  planning, the native entrypoint and `ken-verify/src/catalog.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native lowering of the two claim operations, the claim's native release
obligation, the `Nonblocking Signal` reply layout, paired rows, and the
§1.10, §1.16.4 and §1.16.7 text turns. No new operation, signal, mode,
`IOError` constructor or wire code. Event counters, timers,
`ReadinessRearm` and the nonblocking socket operations stay
interpreter-only.

## Acceptance

- **AC-0 (D0, then Architect, before code).** On the landed base, rule:
  - the native artifact's mask posture: which thread holds the claim,
    and how the C-started entry saves and restores the inherited mask;
  - the claim's release at bracket exit, including the body's error
    path, and the mask restored after it;
  - the reply layout for `Nonblocking Signal`, and any response
    constructor role and its interning position;
  - the consumer census and every count-bearing sentence;
  - the first native refusal of `examples/supervisor` and
    `examples/line_service` on the base and on the candidate, measured.
- **AC-1 (Spec, CV).** §1.10, §1.16.4 and §1.16.7 state native parity.
  CV and the Architect review, with a Decision.
- **AC-2.** Paired rows, interpreter and native, on the existing signal
  fixtures:
  - claim, register, raise, wait, take: the same `Signal` and events;
  - take before any signal: `WouldBlock`; take after release: `Closed`;
  - a child spawned under a live claim reports the inherited mask;
  - after release, the mask equals the mask before the claim.
  Each row reddens when its native emitter is reverted, observed.
- **AC-3.** The sentinel retires. Neither exit example reaches
  signal-claim planning (Architect AC-0 §7): both stop earlier, in erasure.
  Their sentinels belong to RT-NATIVE-HOSTIO-ANSWER-MEMBER-DIRECT-STYLE and
  its follow-on, and this WP leaves the examples and their sentinels
  unchanged. Each touched package test target passes on the exact
  candidate by name, and full-workspace CI is green on it.

## Stop conditions

- A kernel rule, trusted postulate or new host facility is needed.
- Native parity needs a mask posture §1.16.7 cannot state for a
  single-threaded native artifact.
- A rearm, counter, timer or nonblocking operation is needed.
