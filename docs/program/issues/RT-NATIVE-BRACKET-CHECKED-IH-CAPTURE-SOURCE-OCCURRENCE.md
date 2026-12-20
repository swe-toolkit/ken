---
id: RT-NATIVE-BRACKET-CHECKED-IH-CAPTURE-SOURCE-OCCURRENCE
title: "After the WORKER-ROUTE transfer, four closure-argument bracket rows refuse in Specialization(0) because a checked-IH capture child carries no source occurrence. Give the capture child its source occurrence, or rule it out of reconciliation, so the rows reach close"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect ruling evt_730zj5tw27tme on the WORKER-ROUTE M2 return: new frontier outside WORKER-ROUTE, routed to the Steward as a follow-on scope (runtime-leader evt_4r4cavpyt5414). Steward-framed 2026-12-17."
---

# Reconcile a checked-IH capture child with no source occurrence

## Objective

The four rows that WORKER-ROUTE moves to the checked-IH frontier pass
planning/static_transition/aggregates.rs:5448 and reach `close`:

- bracket_rows_are_issued_once_per_closure_argument_specialization
- one_specialization_bracket_moves_past_worker_disposition
- response_rows_are_issued_once_per_closure_argument_specialization
- aggregate_ownership_meet_guard_folds_agreeing_owners_under_one_root

## Settled inputs (Architect probe at `ca9f06468` plus the ruled T diff)

- **The refusal.** In `Specialization(0)`:
  `ObjectEmission/checked_process_object: ... native static transition
  planner invariant failed; ... a checked-IH capture child carries no
  source occurrence, so there is nothing to reconcile the emitter's
  operand against`, raised at aggregates.rs:5448 from
  `emit_checked_ih_captured_environment`.
- **Where.** The checked-IH environment sits at seat 1032 (body 1025) on
  one original row and seat 1060 (body 1053) on the other. In both, worker
  capture ordinal 5 has record child origin `None`.
- **Unmeasured.** The seats for response_rows and aggregate_ownership are
  not measured; the probe confirmed only that they assert the same string.
- **Out of scope.** line_service and supervisor stay at brackets.rs:478;
  they belong to RT-NATIVE-BRACKET-DEAD-CLOSURE-ARGUMENT-COPY.

## Order of work

1. **M0 (log-only), at the WORKER-ROUTE landing.** For each of the four
   rows, name the capture at ordinal 5:
   - what the worker captures there;
   - which planner step builds the record child and why its origin is
     `None`;
   - whether a source occurrence exists that the step drops, or the
     capture has no source occurrence by construction (a synthesized IH
     value).

   Report it to the Architect, who rules the edit.
2. Implement the ruled edit and no other production change.

## Amended ruling

M0 found ordinal 5 is the StaticArgumentRun run word, origin absent by
construction (`evt_5kn78mvc8kdat`). The first ruling's constructor fan-in
was disproved by the compiler (hard stop `evt_5zcen2bzy4565`). The
Architect's amended ruling `evt_p1cy4m6xeqyn` governs: edits A-D only, no
production callers or test literals added; the ruling text wins over this
summary. QA additionally runs the ordinal-6 argument/word swap mutation and
reports the run-word operand kinds: if all are Carried, transfer-origin
coverage is recorded as a GAP; if any is Specialized, the `position = slot`
mutation is required too.

## Acceptance

- **AC-1.** The four rows pass aggregates.rs:5448 and reach `close`.
  line_service and supervisor keep their brackets.rs:478 pins, green and
  unchanged, and the other rows in the file stay green.
- **AC-2.** Reverting the edit reproduces the aggregates.rs:5448 string
  on all four rows.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row,
  and CI is green.

## Stop conditions

- The edit would let the emitter skip reconciliation for a capture that
  has a source occurrence: stop to the Architect.
- A new first refusal after aggregates.rs:5448 on any of the four rows: a
  hard stop, counted on this WP's own §1a.
- The edit moves line_service's or supervisor's first refusal off
  brackets.rs:478: report it.

## Hard-stop inventory

§1a count 1 (Architect `evt_p1cy4m6xeqyn`; the compiler-disproved fan-in
premise and reached-worker provenance are the new stop). Any first refusal
after aggregates.rs:5448 is a new hard stop.

1. "keyed on the constructor source": the ruled edit reconciled the run word
   against the constructors that build it, which the compiler disproved;
   the failure mode is as stated in `evt_p1cy4m6xeqyn`.

Checks: 4 fired: the obligation is the Architect's refusal string, raise
site and seats as measured at `ca9f06468` with the ruled diff applied; M0
re-measures at the build head. 6 fired: the measured population is two
rows (seats 1032 and 1060); response_rows and aggregate_ownership are
named but unmeasured, so M0 covers all four.
