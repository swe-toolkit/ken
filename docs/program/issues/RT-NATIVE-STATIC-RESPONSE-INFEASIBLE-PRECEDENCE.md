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

- **AC-0 (Architect), ruled `evt_jw18pdj90e36`.** Neither framed option.
  One choke point where planning errors leave the planner, gated on
  re-derivation:
  - `SsaInfeasible::refusal()` carries the text of core.rs:3141; migrate
    core.rs:3141 and units.rs:2408 onto it.
  - `stored_response_refusal_precedence(error)` returns the stored refusal
    only for a `PlannerInvariant` error, and only when the stored
    infeasibility re-derives exactly; otherwise it returns `error`.
  - It applies at exactly two exits: the `finish` tail after
    `install_static_response_context_plan` (construction.rs), and
    `validate_direct_rebuild` (static_transition.rs:1211).
  - **Witness:** no organic witness exists on `add8551d8`. A thread-local
    test-support hook in `px8-ds-test-support` forces the infeasibility in
    both derivations; the program is `px10_answer_live`.
- **AC-1 precondition, measured before any precedence edit.** With the hook
  armed and no precedence, the witness fails with `PlannerInvariant`
  (N0003). If it compiles, or fails with another cause, STOP to the
  Architect.
- **AC-1.** With precedence, the witness reports N0001 with exactly
  `compile-time response specialization is infeasible at
  StaticOriginId(<n>): forced response-plane infeasibility (test support)`,
  asserted against a literal.
- **AC-2.** Mutations, each green again on restore: (m1) the helper
  returns `error`, and the witness returns to the precondition invariant;
  (m2) the re-derivation gate is deleted, and a phase-A-only hook row flips
  from the invariant to N0001.
- **AC-3.** CI is green.

## Stop conditions

- Any change in outcome, artifact or diagnostic for a plan with
  `static_response_infeasible == None`. Report the targeted native suites
  byte-identical.
- Residual, not in scope: a `PlannerInvariant` raised in lowering before
  core.rs:3141. A measured case is a new node.

## §1a stop inventory

Count: 1.

1. RESPONSE-FAMILY admits a ledger-`None`, `Fragment`-cause arrival at the
   precedence seam from the finish tail. The change is keyed on its demand
   derivation reaching that tail. The `None` guard preserves the diagnostic
   and leaves no artifact (`evt_7820xsv2tvsgs`, `evt_6207knapw70r`).

Checks: 4 fired: the function, the field and the invariant text exist on
main at responses.rs:3923/3944 and aggregates.rs:5805. AC-0 is ruled
on the successor base; the forced witness replaces the D5 configuration,
which needs a compiler mutation. 8 fired: AC-1
names the refusal text, not the absence of the invariant.
