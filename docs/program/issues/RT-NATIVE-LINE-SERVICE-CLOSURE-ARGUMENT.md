---
id: RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT
title: "Once RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE lands, line_service passes erasure and its native-build stops at N0001 in closure-argument lowering. Lower that closure argument so line_service native-builds, or reaches its next first error, with no kernel, surface or runtime representation change"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect CASE-SPLIT AC-0 evt_1c2jvbhnz24zn (line_service clause struck: passes erasure once BRACKET-BIND lands; next wall ClosureArgument N0001, outside that WP). Steward L1 runway, 2026-12-10."
---

# line_service's closure-argument wall

## Objective

`examples/line_service/line_service.ken` gets past its closure-argument
wall in native-build. The sentinel
`line_service_native_build_refuses_performed_call_scrutinee`
(`cat_linux_abi_exit_network_service.rs:418`) moves to the program's
next first error, or is replaced by a build once nothing else refuses.

## Settled inputs (main `840a6337d`; re-check at D0)

- **The wall.** Architect, CASE-SPLIT AC-0 `evt_1c2jvbhnz24zn`: with
  BRACKET-BIND applied, line_service passes erasure and refuses N0001 at
  a `ClosureArgument` lowering. CASE-SPLIT does not cover it.
- **Base.** BRACKET-BIND respin `9ca0d7f16` is queued behind
  CI-GROUP. D0 may measure on that candidate unioned with main; the
  implementation branches from BRACKET-BIND as landed.
- **Native build time.** line_service took about 385 s to refuse
  (12-04 measurement). The sentinel's 1200 s wait stays.

## Acceptance

- **AC-0 (D0, Architect).** The exact N0001 text and site, the arm that
  admits it, and which closure-argument shapes keep refusing.
- **AC-1.** line_service reaches the ruled outcome, pinned by the
  sentinel row (next first error, or build with exec = run on the
  existing behaviour rows). Reverting the arm returns the row to the
  N0001 text from AC-0; restore byte-identically.
- **AC-2.** Touched targets pass by name; Full CI green.

## Stop conditions

- A kernel, surface or runtime representation change is needed.
- The wall is not a closure argument on the BRACKET-BIND base. Report
  the measured first error to the Architect; do not build around it.
