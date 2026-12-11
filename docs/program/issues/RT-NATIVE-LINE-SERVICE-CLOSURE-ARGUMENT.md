---
id: RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT
title: "Once RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE lands, line_service passes erasure and its native-build stops at N0001 in closure-argument lowering. Lower that closure argument so line_service native-builds, or reaches its next first error, with no kernel, surface or runtime representation change"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR, RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP]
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
- **Native build time.** line_service refuses in 114-153 s on the
  BRACKET-BIND base (D0 measurement). The sentinel's 1200 s wait stays.

**AC-0 ruled (Architect D0 `evt_2h6jwp35c4hdm`, accepted
`evt_16kp05rg1ej5n`; size L).** The site is `classify_formals` in
`cranelift_backend/planning/static_transition/closure_arguments.rs`; the
only trip is `run_actions` at position 6. The arm admits a captured
formal when every occurrence is a callee or the unchanged position-p
argument of a self-call, with one worker per specialization and defining
origin for each capturing closure. A second wall follows: N0002 at
`returned_vis.rs` (`next MkUnit` in `close_live`). Still refused: p used
as a value inside a capturing closure, p changed at a self-call, and the
`validate_closure_argument_owners` text.
`r14_nested_static_capture_matches_interpreter` is a parity row;
`r15` keeps the capture refusal; c8-c13 stay green.

## Acceptance

- **AC-0 (D0, Architect).** The exact N0001 text and site, the arm that
  admits it, and which closure-argument shapes keep refusing.
- **AC-1 (amended, Architect `evt_7p334sx41gtsh` on QA block
  `evt_34bd5t8z5255v`).** line_service builds, with exec = run on the
  existing behaviour rows, or refuses with a named product refusal at its
  next first error past the capture N0001. Measured at `cf1d2ad39`: the
  ClosureArgument refusal "an occurrence in decl:native-program::run_actions
  has a plan owned per declaration, which a closure-argument
  specialization does not own", raised in boundary-continuation result
  authorization. The returned-Vis N0002 is not reached on line_service and
  is not claimed. An internal invariant text does not satisfy AC-1.
  Reverting the arm returns the sentinel to the AC-0 capture N0001.
  The supervisor sentinel
  `supervisor_native_build_refuses_closure_argument_owned_plan`
  (`cat_linux_abi_exit_supervisor.rs`) shares `run_actions` and advances
  to the same refusal (r3 `08b02c61e`); reverting the arm returns it to
  the capture N0001.
  Reverting only the early owner refusal yields the internal N0003, so the
  early refusal is the product text. Restore byte-identically.
- **AC-2.** Touched targets pass by name; Full CI green.

## §1b inventory

Hard stops on this WP: 1 (`evt_7p334sx41gtsh`).

1. Boundary-continuation result proof owned per declaration by
   `run_actions`, which closure-argument specializations replace; no
   specialization owns it. Keyed on the per-declaration emission owner.
   Successor: RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP.

## Stop conditions

- A kernel, surface or runtime representation change is needed.
- The wall is not a closure argument on the BRACKET-BIND base. Report
  the measured first error to the Architect; do not build around it.
