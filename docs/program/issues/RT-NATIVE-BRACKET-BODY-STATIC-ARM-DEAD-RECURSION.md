---
id: RT-NATIVE-BRACKET-BODY-STATIC-ARM-DEAD-RECURSION
title: "A bracket-body case split whose static Vis arm makes a recursive call dead now fails native-build with an internal N0003 instead of a clean refusal. Refuse it with a named diagnostic, or build it to match the interpreter"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-BRACKET-BODY-RESULT-LET-SOURCE]
blocks: []
github: null
origin: "Adversary F1 evt_k83v66jn55x8 on BRACKET-LET 30571d271 (introduced by that merge). Steward-framed, 2026-12-11."
---

# A dead recursive call in a static bracket-body arm

## Objective

A valid program that main refused cleanly before BRACKET-LET now fails
native-build with a planner-invariant N0003, which reads as a compiler bug.
After this WP, native-build either refuses it with a named diagnostic or
builds it with the interpreter's behavior.

## Settled inputs

- **Repro.** Take
  `crates/ken-cli/tests/fixtures/self_recursive_performed_bracket_body/b2.ken`
  and change only the case split inside the bracket body to:

  ```
  Ok _ ↦ host_bind AFull (Result ResourceError BufferSpan) Body
           (thaw AFull buffer (64 : Int) (bytes_encode "yo"))
           (λt2. match t2 { Ok _ ↦ nest m; Err _ ↦ failed });
  Err _ ↦ nest m
  ```

  `ken run` exits 1 with stdout `err`. `ken native-build` exits 1 with
  N0003 `ObjectEmission/checked_process_object: PlannerInvariant "the
  consumed checked recursive call population does not equal the planned
  one: 1 planned templates absent, 0 unplanned templates present"`
  (lowering/units.rs:2016-2030, `close`).
- **The axis is the thaw offset.** Writing "yo" into the 16-byte buffer at
  offsets 0 and 14 builds and matches the interpreter. Offsets 15 and 64
  hit the N0003. Printing in both inner arms reproduces it the same way.
- **Attribution (Adversary, measured by per-file revert to f509ffe3c).**
  Both files at 30571d271 give N0003. Reverting only erasure.rs gives E0079
  `performed_call_scrutinee_not_direct`. Reverting only continuations.rs
  gives N0001 "a K capture has no closed static source coordinate". The
  two edits that combine are:
  - erasure.rs:808-815, where a static non-bracket Vis arm skips
    `direct()`, so the arm's continuation is never classified;
  - continuations.rs `joined_result_paths` (:3666) and the `Some(false)`
    mint at :3745, which then supply the source coordinate.
- **Unmeasured cause (Adversary inference, not traced).** Native lowering
  decides the constant thaw's out-of-range result at compile time and
  drops the dead inner `nest m`, while the planner still counts it as a
  planned recursive-call template.

## Acceptance

- **AC-0 (Architect), before any edit.** Trace the cause. Rule whether this
  shape is refused before lowering (name the diagnostic and the choke
  point) or built (name the plane that makes the planned and consumed
  populations agree). The `close` invariant stays exactly as written in
  either case.
- **AC-1.** The repro at offsets 15 and 64 gives the ruled result: the
  named refusal, asserted against a literal, or a binary whose exit code
  and stdout equal `ken run`. Offsets 0 and 14 still build and match the
  interpreter. Add the repro as a row in
  `rt_native_self_recursive_performed_bracket_body.rs`.
- **AC-2.** Mutation: revert the repair. The new row returns to the N0003
  and reddens. It is green again on restore.
- **AC-3.** CI is green.

## Stop conditions

- Any change in outcome, artifact or diagnostic for the existing rows
  (`b1`, `b1e`, `b1t`, `b2`, `r3`, the PX10 scrutinee rows). Report the
  targeted native suites byte-identical.
- The repair weakens or bypasses `close` (lowering/units.rs:2016). STOP to
  the Architect.
- Residual, not in scope: Adversary F2, "body tail leaves the region unit"
  (static_transition/brackets.rs:596/616/651). It reproduces unchanged at
  f509ffe3c, so it predates BRACKET-LET. If AC-0 finds the same mechanism,
  the Architect says so and it is a separate node.

Checks: 4 fired: on main 30571d271 the fixture, the `close` invariant
(lowering/units.rs:2016-2030), erasure.rs:808-815, `joined_result_paths`
(:3666) and the mint at :3745 all exist as cited. 7 fired: AC-1 re-runs
the exact counterexample offsets and the sibling offsets that build. 8
fired: AC-1 names the refusal text or the interpreter output, not the
absence of N0003.
