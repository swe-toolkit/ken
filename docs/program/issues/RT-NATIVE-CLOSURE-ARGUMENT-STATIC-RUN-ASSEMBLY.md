---
id: RT-NATIVE-CLOSURE-ARGUMENT-STATIC-RUN-ASSEMBLY
title: "A function passed through a recursive flow cannot build natively when it captures a static function argument. Give each native select one arm per (member, worker) pair, and declare the call when the member is built in another declaration"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-READ-RANGE-SPENT-CONTINUATION-ARGUMENT]
blocks: [RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION]
github: null
origin: "Architect ruling evt_qh3d29tfj0ce point 3 (class gap behind SPENT); re-aimed by the Architect's M0 ruling evt_64mpznwm6h6y6 on the M0 report evt_756qzvs54knzr. L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed 2026-12-17, corrected 2026-12-23."
---

# Flow members that capture a static function argument

## Objective

A program that passes a closure through a recursive function's parameter
builds natively and equals `ken run`, when that closure captures a static
function argument and takes one argument.

## Settled inputs (M0, measured on `dc7dc701c`)

- **The refusal that programs reach** is in the flow select: "a
  closure-argument flow member capturing a static closure argument is not
  admitted" (`calls.rs:3873` and `:3963`). An arm is chosen by member only,
  but one member can have a worker per specialization.
- **An internal error in the same class:** a member that captures a static
  formal and is built in another declaration ends in "a call edge names a
  unit that was never forward-declared" (`a4`, `p1`, `p2`).
- **Three sites already work:** boundary closure environment, continuation
  envelope and `admitted_capture_source`.
- **Three refusals stay in place:** checked-IH application, checked-IH
  transport and composed return. No program delivers a run word to them.
  Application and composed return belong to
  `RT-NATIVE-CLOSURE-ARGUMENT-NESTED-BRACKET-PLACEMENT`.
- **The design is ruled** (`evt_64mpznwm6h6y6`, sections 1 to 3): arms derived
  in the planner from `closure_arguments.workers`, no reachability filter,
  the edge rule for a foreign worker, and the `let` rule in
  `closure_argument_flow_members`.

## Acceptance

- **AC-1.** `r26`, `a1b`, `a2`, `a3`, `a4`, `p1`, `p2` and one HostIO row, in
  which a worker from another scope reads after the select, build natively
  and equal `ken run`. `r13`, `r16` and `r20` to `r25` are unchanged.
- **AC-2.** Each fault turns its named row red: either refusal restored
  (`r26`); the label taken from the member alone (`a2`); the arm ignoring its
  worker (`a2`); two run words swapped (`a3`); the edge rule removed (`a4`);
  two arms swapped through `KEN_SPENT_FLOW_ARM_SWAP`. A planner unit test
  pins the `let` rule.
- **AC-3.** The handoff lists every planner pass that reads
  `emittable_call_edges`, with what a missing edge to a foreign worker does
  in each. It also gives arms per select, object size and build time for one
  and for four specializations of the same function.
- **AC-4.** Every new test file has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. `KEN_RUN_PROTO` and
  `KEN_RUN_TRACE` are gone.

## Not in this package

- `readRange`: it also needs the curried select, in
  `RT-NATIVE-CLOSURE-ARGUMENT-FLOW-CURRIED-APPLICATION`.
- `a1`, where nothing calls `f`: `f` is not static there, and the program
  stays refused.

## Stop conditions

- A planner pass needs the omitted edge: refuse that case by name and return
  to the Architect.
- A row in AC-1 meets a new first refusal: a hard stop.

§1a count 0.

Checks: 2 fired: the refusal has two arms in `calls.rs`, both named. 4 fired:
the pair-keyed arms ran as a prototype; the edge rule is text only. 7 fired:
the prototype was run on `a4`, `p1` and `p2`, and all three still failed, so
the edge rule is part of the deliverable.
