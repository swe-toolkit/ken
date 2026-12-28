---
id: RT-NATIVE-ARM-BRACKET-THEN-MORE-WORK
title: "native-build stops with an internal error when one arm of a match opens a resource, does I/O with it, and then does more I/O, and the program goes on after the match"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET]
blocks: []
github: null
origin: "Architect evt_1a8hk7pvrrr27, beside the ACCEPT-TRAPS repair. Reduced by the Steward 2026-12-25. L1b. Steward-framed 2026-12-25."
---

# A resource used in one arm, with work after it

## Objective

A program that uses a resource in one arm of a match, does something afterwards in
that arm, and then goes on after the match, builds natively and equals `ken run`.

## Fixed inputs (main `7227eb3d7`)

The refusal is `N0003`, "native static transition planner invariant failed; please
report this compiler bug: relay source ... has a mixed-owner transport stage"
(`crates/ken-runtime/src/cranelift_backend/planning/static_transition/responses.rs`).
Programs, `run.sh` and `res.txt` are in `/workspaces/ken/tmp/stw-botharms.xPbW`.
In each, `host_bind (match args { Nil ↦ ...; Cons a _ ↦ ... }) finish`:

| Program | What the arm does | Native |
|---|---|---|
| `x_noouter` | `bind (withBuffer (write m)) (write z)` | refused |
| `v_onlynil`, `w_cons_body_say` | the same inside an outer bracket, in either arm | refused |
| `l_both`, `v_same` | the same, with a bracket in both arms | refused |
| `w_nil_quiet`, `w_cons_quiet`, `w_nil_say_before` | the bracket's body does no I/O | builds, equal |
| `x_follow_pure` | what follows the bracket in the arm does no I/O | builds, equal |
| `v_noouter`, `v_shared` | what follows the bracket stands around the match | builds, equal |
| `w_nomatch` | the same steps without a match | builds, equal |

- So it takes three things: the arm of a match, I/O in the bracket's body, and I/O
  after the bracket in the same arm. An outer bracket or a second one is not needed.
- `v_onlynil` and `l_both` give the same refusal on the language batch with
  `LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL`, which contains the repair this
  package depends on.
- **The shape also comes from a procedure that takes what follows as a function**
  (added 2026-12-26). In `m04`, an arm calls `once state next`, which opens a buffer,
  writes in its body, and calls `next`; `next` writes. Programs in
  `/workspaces/ken/tmp/stw-m04.YKHr`, built with the compiler of
  RT-NATIVE-LOOP-WITH-A-NEXT-CALLED-FROM-TWO-PLACES. `m04` and `onecall`, where only
  one arm calls `once`, are refused with this text. `samenext` (`next` does no I/O),
  `purebody` (the bracket's body does none) and `nobr` (no bracket) build and equal
  `ken run`. So the three conditions are the same.
- **The same refusal** (Architect, `evt_7jqsndn1cgqyh`): a second bracket after a
  checked step in a bracket's body, `bracket_next` and `bracket_only` in
  `/workspaces/ken/.scratch/arch-sameop/`. They join the rows of AC-1.
- The refusal was put there on purpose, by point (c) of
  `RT-NESTED-RELAY-PERFORMING-ROUTE`.
- It is a refusal, never a wrong answer. The Architect has it on `5ae3c283a` too.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The two owners that meet in the stage, why each
  is there, and the repair. Say whether a function has a pending record only because
  it holds a copy of a relay (`RT-NATIVE-RELAY-COPIES-CARRY-EVERY-ARM`), and which of
  the two packages comes first.
- **AC-1.** Rows for `x_noouter`, `v_onlynil`, `w_cons_body_say`, `l_both` and `m04`
  build and equal `ken run`, with and without an argument. The rows that build today
  still do. So does `file.ken`, a buffer opened inside an open file, in
  `/workspaces/ken/tmp/adversary-scratch/nested-bracket-call-answer/`.
- **AC-2.** One row opens a file in the arm, reads it, and writes after it is closed;
  another runs the shape on each turn of a recursive function. Each resource is
  released once, before what follows it runs.
- **Mutation.** Undoing the repair brings back this refusal on AC-1. CI is green.

## Stop

- The repair only drops the check. It guards against an answer that goes to the
  wrong owner.

Checks: 9 fired: each of the three conditions has a program that differs in it alone
and builds. 7 fired: the reported program is one of the AC-1 rows. 3 fired: four
older nodes name this refusal (`PX10-NATIVE-*`, `RT-NESTED-RELAY-PERFORMING-ROUTE`),
and none has this shape.
