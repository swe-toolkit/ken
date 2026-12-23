---
id: RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE
title: "tree_mirror's native build refuses at compile-time response specialization: a K capture has no closed static source coordinate. Give the capture's binding shape a closed source authority, or have the Architect rule a carried route"
status: merged
owner: verify
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT]
blocks: []
github: null
origin: "Architect ruling evt_qh3d29tfj0ce points 1 and 3 on SPENT Step 1 (thr_3561zabp33np0): tree_mirror's next first refusal after SPENT-CONT, measured verbatim at SPENT handoff 8cb633350 (evt_3bdygwtd29j4d). tree_mirror is a Linux ABI §6 exit program (docs/program/10-linux-abi-completion.md). L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-17."
---

# tree_mirror: a closed static source for the K capture

## Objective

`examples/tree_mirror` native-builds past its current first refusal, and
the program shape that produces it builds and runs natively with output
equal to the interpreter's.

## Settled inputs (origin/main `68959d837`)

- **The refusal, verbatim (SPENT retarget).** "ObjectEmission/
  checked_process_object: Cranelift backend failure: module operation failed:
  compile-time response specialization is infeasible at StaticOriginId(5979): a
  K capture has no closed static source coordinate".
- **Where it is decided.** `exact_capture_source`
  (`planning/static_transition/responses.rs:2472`), called for a
  `ContinuationWorkerCaptureSource::Lexical` worker capture at :3346. It walks
  the owner's environment with `walk_continuation_value_environment` and refuses
  at :2496 when the captured `Var` resolves to
  `ContinuationValueSourceAuthority::Open`. Sibling refusals in the same
  function: not a `Var` alias (:2489), index outside the environment (:2493),
  multiple sources (:2499).
- **Where Open comes from.** `continuations.rs:3800-3875`: a target-found walk,
  an out-of-range `Var`, and every join with an Open side. A `Let`-bound
  host-effect result or direct declaration call is minted producer-local
  (`RT-CONTSRC-PRODUCER-LOCAL` D2); other bound values stay Open.
- **The text is formatted at** `lowering/core.rs:3381`,
  `lowering/effects.rs:4300`,
  `lowering/units.rs:2769/5635/5648/10208/ 10381/10393` and
  `continuations.rs:1676`. Which one fires for 5979 is an M0 fact.
- **The pin scanner forbids origin ordinals in assertions.** Rows match the text
  around the ordinal, as SPENT's retargeted sentinel does.

## Order of work

1. **M0, log-only.** Name the binding shape that makes the capture Open:
   the `RuntimeExpr` arm that binds the captured variable on the walk, and
   the tree_mirror source line. Write a minimal fixture under
   `crates/ken-cli/tests/fixtures/` that reproduces the refusal. Report to
   the Architect, who rules one route: a closed source authority for that
   binding shape (the D2 pattern), or a carried-word route for an Open
   capture.
2. Implement the ruled route; parity on the fixture. **Ruled in
   `evt_rkek68p7j1gj`:** a closed source for the `let`-bound answer, in two
   commits. The second is dropped if it turns an existing row red. Before
   them, a commit of its own reads each unit's emission origins once per pass
   (`evt_79swnrshwpt10`): that is where the full build spends its time.

## Acceptance

- **AC-1.** The M0 fixture builds natively and exits as the interpreter
  measures. tree_mirror's sentinel row retargets to its next first refusal,
  quoted verbatim, or tree_mirror builds. **The build reaches that end in a
  time CI can carry:** the sentinel row builds `tree_mirror` in CI. The base
  refuses after 7.6 minutes of processor time; the M0 prototype was still
  running after 34.
- **AC-2.** Reverting the ruled route reddens the fixture row with the verbatim
  "no closed static source coordinate" text. A sibling's
  coordinate in place of the bound one reddens the planner unit row that checks
  the source coordinate. SPENT's r13, r16 and r20 stay green.
- **AC-3.** New test files have their `scripts/ci-read-sets.d/<test-stem>.tsv`
  rows, and CI is green.

## Stop conditions

- The ruled route needs a new continuation carrier layout: stop to the
  Architect.
- M0 finds the binding shape is a StaticArgumentRun capture: fold into
  `RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY` and report.
- A new first refusal before 5979: report it verbatim, a hard stop
  counted on this WP's §1a.

## Hard-stop inventory

§1a count 0.

Checks: 2 fired: the refusal arm is the `Closed` let-else in
`exact_capture_source`; its fan-in is every Open producer in the
environment walk (target-found, out-of-range `Var`, Open joins, non-D2
`Let`), so M0 names the arm before a route is ruled. 8 fired: "tree_mirror
builds past 5979" alone would hold with a wrong source coordinate, so AC-2
adds the sibling-coordinate mutation.
