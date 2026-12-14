---
id: RT-NATIVE-CLOSURE-ARGUMENT-WORKER-DISPOSITION
title: "After SPECIALIZATION-LOWERING, a one-specialization closure-argument program refuses at closure_argument_worker_disposition_refusal: a capturing-closure worker override has a ContinuationTemplate body disposition. Admit closure-argument workers on continuation templates so the CA unit reaches define_unit_body"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect AC-0 evt_4zmywz6qrykaq (thr_4rzf70z44th6t) on CASL r2 8ead06601: RT-NATIVE-CLOSURE-ARGUMENT-CARRIED-RECURSOR has no wall at this base; re-framed as the CASL C4 residual. Steward-framed, 2026-12-13. L1b (operator 2026-11-27)."
---

# Closure-argument workers on continuation templates (CASL C4)

## Objective

`ONE_SPECIALIZATION_BRACKET` and supervisor move past
`closure_argument_worker_disposition_refusal` until `define_unit_body`
runs for the closure-argument unit, so CASL's deferred m2/m4 can run.

## Settled inputs (CASL r2 `8ead06601`)

- **The wall.** `lowering/core.rs` runs, in order, :2956
  `install_host_carried_recursors` (passes), :2959
  `validate_closure_argument_owners`, :2963
  `closure_argument_worker_disposition_refusal`
  (`closure_arguments.rs:1312`) and :2966 `validate_host_carried_routes`.
  The one-specialization row is pinned at the C4 text: the
  capturing-closure worker override (fn 8, body 958) has
  `BodyEmissionDisposition::ContinuationTemplate`.
- **Population.** One-specialization fixture: worker bodies 958 and 1025.
  Supervisor: 99 continuation contexts rooted at `ClosureArgument(_)`.
  The closure-argument calls into those bodies already retarget.
- **Kind of fix.** CASL residual C4: an override filter, not an owner
  re-key. `CarriedRecursorKey` stays owner-free; one route decision per
  `(origin, frame)` serves every copy (AC-0 `evt_4zmywz6qrykaq` item 4).
- **Seam.** Edits `closure_arguments.rs:1312-1355`. PENDING-ADMISSION
  edits the same file at :1544 and the copy-refusal sites; disjoint, the
  second to land rebases.

## Acceptance

- **AC-0 (Architect).** Rule the filter: which worker dispositions the
  override admits on a continuation template, and what the unit carries.
- **AC-1.** `ONE_SPECIALIZATION_BRACKET` reaches `define_unit_body` for its
  CA unit, then builds and runs with the expected result or names its
  first later error with code, site and population. A refusal at
  `validate_host_carried_routes` (:2966) is that named next error.
  Supervisor's first error is named the same way.
- **AC-2.** Mutation: restore the C4 refusal; the row reddens at its text
  and restores green. Run CASL m2 and m4 on the row per its tripwire
  comment; each reddens distinctly, or the row states why it still
  cannot observe them.
- **AC-3.** CI is green.

Owed with the moved rows: re-word the one-specialization row's CLAIMED
text (it names the deleted `NonPredeclaredEmission` variant) to the
measured order above.

## SYMPTOM INVENTORY

1. The coverage key `shares_emission_root(ClosureArgument(S), selecting
   continuation owner)` missed the line_service override, which is keyed
   on the selecting continuation's `scope_context` emission root.
   Repaired in the PENDING-ADMISSION respin (Architect
   `evt_1ex0p5wjccphz`).

## Stop conditions

- A kernel, surface, catalog or example change is needed.
- A new value representation is needed.
- The first error past C4 is at a CASL-ruled lowering site, or needs an
  owner re-key of a family PENDING-ADMISSION owns.
