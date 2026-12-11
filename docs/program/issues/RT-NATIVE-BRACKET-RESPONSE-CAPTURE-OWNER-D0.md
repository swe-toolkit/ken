---
id: RT-NATIVE-BRACKET-RESPONSE-CAPTURE-OWNER-D0
title: "After CASE-SPLIT, b2 and b1t stop at N0001 StaticBracketResponsePlane (a K capture has no closed static source coordinate). Measure, read-only, whether that capture is owned by the closure-argument response family (L1 slice 2) or by a binder local to nest (a Verify repair)"
status: closed
owner: verify
size: S
tier: T2
gate: none
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_3qfwxyv75g96h (thr_532t46sb9hgf2) on the Steward's ownership question evt_gcz8jpmwavyn. Steward-framed, 2026-12-11."
---

# Who owns the N0001 capture in b2 and b1t

**Closed 2026-12-11: answer (b)** (`evt_2fbpw9dbfae96`). The open capture
is the Let-bound bracket-body result local to `nest`. The replacement
census is 0. Successor: RT-NATIVE-BRACKET-BODY-RESULT-LET-SOURCE.

## Objective

One measured fact decides who repairs the next b2 and b1t wall. Is the
open capture inside the response K rooted in a `ClosureArgument(S)`
replacement of the static `withBuffer` body, or in a binder local to
`nest`? This node lands no product change, opens no PR, and needs no QA,
Decision or CI. It returns a report.

## Settled inputs

- **Ruling.** Architect `evt_3qfwxyv75g96h`. Source cannot place the
  wall; the D0 measures it.
- **The refusal.** `exact_capture_source` (static_transition/
  responses.rs:2407) resolves a capture through
  `continuation_owner_entry_sources(owner)`. A Var whose entry position
  is not `Closed` returns "a K capture has no closed static source
  coordinate".
- **The bracket.** b2 calls `withBuffer AFull Unit Unit 16 (λbuffer. …)`.
  `withBuffer` is a prelude proc with a closure parameter
  (crates/ken-elaborator/src/prelude.rs:3433). The response K captures
  `m` from `nest`'s frame: `λthawed. nest m` in b1t, the two-arm match
  in b2. Fixtures: crates/ken-cli/tests/
  rt_native_self_recursive_performed_bracket_body.rs.

## Two runs

Use one Verify implementer. Put the diagnostic code in scratch under
`px8-ds-test-support` and restore it byte-clean afterwards.

- **R1.** CASE-SPLIT `6beb1df27`. Once CASE-SPLIT lands, main is the
  same tree.
- **R2.** A scratch merge of L1 slice 1 tip `198eec53e` into
  `6beb1df27`. `git merge-tree --write-tree 6beb1df27 198eec53e` is
  clean. Do not publish it.

## Report (per run, for b2 and b1t)

1. From `StaticResponseInfeasibleObservation`: `base_owner`,
   `k_closure_origin`, `k_body_origin`, `k_capture_count`,
   `continuation_input_count`, and the environment index of the failing
   capture.
2. For that capture, the arm of `walk_continuation_value_environment_impl`
   (static_transition/continuations.rs:3606) that produced Open, and the
   binder it names. That binder is `m`, `buffer`, or a closure-capture
   position.
3. On b2, the closure-argument replacements of the `withBuffer` call.
   Give the count, and say whether `base_owner` is one of them or is the
   body. The Architect's name `closure_argument_replacements` is
   conceptual, so resolve the accessor at pickup. R2 carries
   `ContinuationEmissionOwner::ClosureArgument`.

## Decision rule (Architect; apply as written)

- **(a) Slice 2 owns the wall.** This holds when `base_owner` is a
  ClosureArgument replacement or is rooted in one, or when the Open
  entry is a closure-capture position. b2 and b1t join slice 2's witness
  rows, and Verify takes the queued CI follow-up.
- **(b) Verify owns the repair.** This holds when the Open arm is local
  to `nest`. The named arm must mint a `Closed` producer-local
  coordinate for that binder, on the terms of the
  RT-CONTSRC-PRODUCER-LOCAL D2 `Let` and `Match` arms (continuations.rs
  :3631, :3683). The Steward frames that repair for Verify.

## Stop conditions

Stop and route to the Architect if R1 and R2 disagree, or if the
capture is `buffer`.

Checks: 4 fired: the D0 needs b2 to reach N0001 on both runs. Main is
still at E0079 until CASE-SPLIT lands, so R1 is `6beb1df27`. R2 merges
it with `198eec53e` (merge-tree rc 0). Slice 1 alone predates
CASE-SPLIT.
