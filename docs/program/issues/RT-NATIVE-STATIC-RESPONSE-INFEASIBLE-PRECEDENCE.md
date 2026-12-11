---
id: RT-NATIVE-STATIC-RESPONSE-INFEASIBLE-PRECEDENCE
title: "A stored static-response infeasibility is masked by a later planner invariant, so the user sees an internal error instead of the N0001 refusal that names the capture. Make the stored refusal win"
status: active
owner: runtime
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-BRACKET-BODY-RESULT-LET-SOURCE]
blocks: []
github: null
origin: "Architect carry evt_629yskkj8p6sr, found in RT-NATIVE-BRACKET-BODY-RESULT-LET-SOURCE D5 (evt_7b6ddapv31x31, thr_6gka41hn2n0y6). Steward-framed, 2026-12-11."
---

# A stored response infeasibility takes precedence

## Objective

When the static response plane records an infeasibility, the compile
reports that N0001 refusal. A later planner invariant must not replace it.

## Settled inputs

- **The skip.** `install_static_response_context_plan`
  (crates/ken-runtime/src/cranelift_backend/planning/static_transition/responses.rs:3923)
  stores an infeasibility in `static_response_infeasible`, returns
  `Ok(())`, and skips `response_context_union` for the whole plan. The
  Architect found that this early return (responses.rs:3941-3945) is the
  only path that skips the union.
- **The mask.** Consumers that run later see no contexts and fail with an
  unrelated `PlannerInvariant`. In the measured case the invariant was
  "a checked-IH slot store has no original specialization schema", raised
  at aggregates.rs:5805, while the true cause was an Open capture refusal.
- **The witness.** The measured case is `px10_answer_live` on CASE-SPLIT
  with the Let repair reverted. D5 reproduced the masked invariant under
  each single-edit revert.
- **Base.** The witness configuration exists only on the LET-SOURCE
  stack. Its routed integration `e4eab9995` was withdrawn red; the active
  successor is BRACKET-LET/CASE-SPLIT `add8551d8` (on f509ffe3c, Verify
  ring). AC-0 is ruled now against a witness reachable on `add8551d8`.
  Implementation stacks on the successor's QA-handed-off exact SHA, rebases
  onto whatever lands, and lands only after it.

## Acceptance

- **AC-0 (Architect).** Rule where the precedence goes:
  - either the disposition and aggregate builders short-circuit to the
    stored refusal;
  - or the `PlannerInvariant` sites check `static_response_infeasible`
    first.

  Also name a witness reachable on the successor base (`add8551d8`, or
  its handed-off exact SHA).
- **AC-1.** The witness configuration reports the stored N0001 refusal
  verbatim, not the schema invariant.
- **AC-2.** Mutation: remove the precedence. The witness must return to
  the planner invariant, and a restore must turn it green.
- **AC-3.** CI is green.

## Stop conditions

- The precedence changes the outcome of a plan that has no stored
  infeasibility.

Checks: 4 fired: the function, the field and the invariant text exist on
main at responses.rs:3923/3944 and aggregates.rs:5805. The witness
configuration is not on main, so the node stays a draft that depends on
LET-SOURCE, and AC-0 asks for a witness reachable on main. 8 fired: AC-1
names the refusal text, not the absence of the invariant.
