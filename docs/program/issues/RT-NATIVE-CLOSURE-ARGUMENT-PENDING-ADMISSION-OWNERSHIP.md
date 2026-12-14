---
id: RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP
title: "After SPECIALIZATION-LOWERING, line_service refuses at pending.admission_units when more than one closure-argument copy owns a selected pending call. Own pending admission units per specialization"
status: active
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

## Scope extended (Architect AC-0 `evt_107hv7m9hgg21`, binding)

The fix is the selected-pending plane, keyed on `(ContinuationEmissionOwner,
producer)`. Scope covers its five readers: `pending.admission_units`
(:311), `pending.owner_leaves` (:513), `pending.vis_rows` (:769),
`pending.selected_pending_calls` (`closure_arguments.rs:1544`) and
`pending.vis_settlements` (`returned_vis.rs:456`). D0-a/b/c come first;
the D0 stops return to the Architect. AC-1 and AC-2 as refined in the
ruling: positive per-owner admissions (2 on TWO_SPECIALIZATION_BRACKET),
two distinct mutations. Re-anchored on CASL r2 `8ead06601`.

## Respin onto C4 (Steward, 2026-12-14)

Candidate `06a021e4d` was approved, then withdrawn: it conflicts with C4
`417b4e76b` in `cat_rt_native_closure_argument_plan_ownership.rs`. It is
respun onto C4 and re-approved before routing. As built it also covers a
sixth reader, `shares_emission_root` (:325), with AC-2c/2d. Residuals:
dead synthesized records at `returned_vis.rs:446`, and a latent seventh
reader, `selected_pending_response_at_vis`. On the combined tip, both
line_service rows (network_service :431, plan_ownership :385/:468) pin
the newly measured first error (Architect `evt_1eaz1wahbzn16`).

Respin scope, authorized by the Steward (`evt_2m0h508sve7zf`,
`evt_4pztedd7yf8zj`):

- test-only re-pins of the line_service rows (`evt_3zxvev20h5ka1`);
- the C4 coverage-key repair in `closure_arguments.rs`, admitting
  `root == id || root == scope_context(id)` (Architect D0 class A
  `evt_1ex0p5wjccphz`, with its acceptance list).

Candidate `59ffa34d5` (parent C4). The new line_service wall is N0003
at ledger open (`units.rs:2113`): 22 planned templates, 20
represented, {32, 33} missing. The row is re-pinned under
`RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER`, pending the Architect's
owner ruling.

Residual (Architect `evt_5rbvf6zy5aexp`, verbatim):

PA-C4-SIBLING (equivalent mutant): admitting same-scope sibling roots for
capturing-specialization queries is observationally equivalent to the approved
predicate `root == id || root == scope_context(id)` at the validator, the
override installer and the recorder, because overrides(S) ⊆
overrides(scope_context(S)) (closure_arguments.rs:1027-1031, :2100-2124) and a
body selected only under a sibling is uncovered for the scope declaration
copy, which refuses first. Premise: the scope declaration copy is executable
and validated before S. A plan where it is not, or the first consumer of a
capturing specialization's template set read independently of the declaration
copy's, makes the distinction observable and carries the per-root row.
