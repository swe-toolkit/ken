---
id: RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP
title: "After SPECIALIZATION-LOWERING, line_service refuses at pending.admission_units when more than one closure-argument copy owns a selected pending call. Own pending admission units per specialization"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_6x14nbkagdkqp on CASL WIP 31d2641d1 (runtime report evt_2jze1gcssn6ve, thr_7ck71nt8tgprv): slice (a). Steward-framed, 2026-12-12."
---

# Own pending admission units per specialization

## Objective

`line_service` passes `pending.admission_units` with more than one
closure-argument copy, and reaches native lowering past that family.

## Settled inputs (CASL WIP `31d2641d1`)

- **The wall.** `selected_pending_calls.rs:313` is its own named family.
  It calls `refuse_closure_argument_copies` (`closure_arguments.rs:1591`),
  which refuses when `count > 1` and a `ClosureArgument` root is among
  the owners. Its witness carries origins only.
- **Population.** line_service has 1 refusing match among 11 CA copies.
- **Precedent.** The Architect ruled this the next family-by-family
  re-key, after AGGREGATE-FAMILY (`348fbb5fa`) and SCRA (`2b517c49e`).
  A one-copy program already passes this seam.

## Acceptance

- **AC-0 (Architect).** Rule the re-key: what each admission unit is
  owned by, and what witness replaces origins-only.
- **AC-1.** line_service: population 0 at `pending.admission_units`,
  then it builds and runs with the reference result, or its first error
  past this family is named with code, site and population.
- **AC-2.** Mutation: restore the copy refusal for CA owners. The
  line_service row goes red at this family, and restoring it
  byte-identically turns it green.
- **AC-3.** CI is green.

## Stop conditions

- A kernel, surface, catalog or example change is needed.
- The re-key needs a new value representation.
- line_service's next first error is in this family or in a family
  SPECIALIZATION-LOWERING closed.
