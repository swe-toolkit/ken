---
id: RT-NATIVE-BRACKET-BODY-RESULT-LET-SOURCE
title: "The release response K of an inlined withBuffer captures the Let-bound bracket-body result, and the Let arm of the continuation value-environment walk keeps it Open, so b2, b1t and four z3 census rows stop at N0001 StaticBracketResponsePlane. Give that Let a Closed producer-local source coordinate, stacked on CASE-SPLIT and landed with it"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-CONTSRC-PRODUCER-LOCAL]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "RT-NATIVE-BRACKET-RESPONSE-CAPTURE-OWNER-D0 answer (b) evt_2fbpw9dbfae96, under the Architect's decision rule evt_3qfwxyv75g96h. CASE-SPLIT 6beb1df27 hosted red evt_jcrer0jhrk2f / disposition evt_5s35r8tdhxem2. Steward-framed, 2026-12-11."
---

# A Let-bound bracket-body result gets a closed source coordinate

## Objective

When the release response K of a bracket captures the body result that
the inlined prelude binds before `release_if_live`, the planner gives
that capture a `Closed` producer-local source coordinate. b2, b1t and
the four N0001 census rows then pass the response plane.

## Settled inputs (D0 `evt_2fbpw9dbfae96`, R1 `6beb1df27`, R2 with `8bc9ac901`)

- **The capture.** In both runs the refusing K is the RELEASE response
  (`ResourceRelease`, Vis 1001). Its first failing capture is `Var(0)`.
  The capture is the Let-bound `body_result`
  (crates/ken-elaborator/src/prelude.rs:3424, `\\body_result.
  release_if_live …`), inlined into `nest`. `base_owner` is
  `Specialization(1)`, emitted by `Predeclared(4)`
  (`decl:native-program::nest`).
- **The arm.** The `RuntimeExpr::Let` arm of
  `walk_continuation_value_environment_impl`
  (static_transition/continuations.rs:3606) prepends Open in
  `let_body_environment`. Its bound value is a
  `CheckedSubcontinuationFrame` over a `ComputationalMatch`.
- **Not slice 2.** The closure-argument replacement census is 0 in both
  runs, so this wall is local to `nest`.
- **The terms.** The new coordinate is minted on the terms of the
  RT-CONTSRC-PRODUCER-LOCAL D2 `Let` and `Match` arms
  (continuations.rs:3631, :3683). It carries a distinct binding origin
  and Let-body locator. The D0 makes no claim that peeling the
  `CheckedSubcontinuationFrame` wrapper is sufficient.
- **Stacking.** Build on `wp/RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE` at
  `6beb1df27`. CASE-SPLIT alone regresses five z3 census rows (PR #5956,
  run 48740974219), so the two land as one candidate.

## Acceptance

- **AC-0 (Architect).** Rule three questions:
  1. The coordinate shape for a Let whose bound value is a
     `CheckedSubcontinuationFrame`: what the walk records, and which
     consumer resolves it.
  2. Whether the fifth census row (planner invariant "a checked-IH slot
     store has no original specialization schema") is in this node's
     scope or needs a predicate narrowing in CASE-SPLIT.
  3. The witness rows.
- **AC-1.** At the stacked tip, b2 and b1t get past the N0001
  infeasibility. Report their next stop, if any, verbatim.
- **AC-2.** With `--features z3`, these five rows in
  `compiler_driver::px10_plan_census_tests` emit their artifacts again,
  with assertions unedited:
  - `px10_argv_alternative_writer_fixture_emits_binder_field_artifacts`
  - `px10_g_erasure_argv_emits_binder_field_artifacts`
  - `px10_live_alternative_writer_fixture_emits_binder_field_artifacts`
  - `px10_g_erasure_null_emits_binder_field_artifacts`
  - `px10_null_stdout_return_clause_fixture_emits_binder_field_artifacts`

  Run the z3 feature-on lane locally before handoff, since the local
  rows missed it last time.
- **AC-3.** Mutation: make the Let arm emit Open again. A named row
  must turn back to N0001, and a restore must turn it green.
- **AC-4.** CI on the stacked candidate is green.

## Stop conditions

- The coordinate needs a consumer outside the response plane. That is
  a new obligation, so route it to the Architect.
- The fifth row's invariant persists after the Let source is closed.

Checks: 3 fired: the regression was found in a population the local
rows did not run (z3 feature-on), so AC-2 names that lane. 4 fired:
the obligation is written in the walk's own vocabulary (`Let` arm,
`Closed` producer-local authority), taken from the D0 receipt. 8 fired:
AC-3 reddens on the arm itself, not on refusal absence.
