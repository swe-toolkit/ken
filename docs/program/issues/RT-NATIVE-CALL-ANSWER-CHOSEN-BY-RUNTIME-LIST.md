---
id: RT-NATIVE-CALL-ANSWER-CHOSEN-BY-RUNTIME-LIST
title: "native-build refuses a program whose helper picks its answer by matching a run-time list and whose caller then matches that answer (N0001), unless the helper calls itself"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Found by the Steward on d7b9b0410 while reproducing Adversary evt_76r5ak79pd90e. L1b (operator 2026-11-27). Steward-framed 2026-12-23."
---

# A caller may match an answer chosen from a run-time list

## Objective

A checked program builds natively and equals the interpreter when a function
picks its answer by matching a list known only at run time, and the caller
binds that answer and matches it.

## Fixed inputs (measured on main `d7b9b0410`)

The programs are in `/workspaces/ken/tmp/bracket-loop-clause`.

- **The program** is `s-pure.ken`. `run` is
  `match steps { Nil ↦ ok; Cons _ _ ↦ no }`, where both arms are `host_pure`
  of a different constructor. `main` passes the program's arguments, binds the
  answer and matches it. `ken run` exits 9 on two arguments.
- **The refusal:** `N0001`, "ComputationalMatch: tree-producing match scrutinee
  is not Bool or a constructor".
- **Control 1:** `t-main-helper.ken`. The helper's answer is the exit code
  itself, and no caller matches it. It builds and exits 9.
- **Control 2:** `t-dead-rec.ken`. The `Cons` arm calls the function again. It
  builds and exits 7.
- **Also refused, on the older compiler `ken-sw3`:** the match inside one
  `host_pure` (`t-pure-inside.ken`), a `Cons` arm that reads a file
  (`t-use-head.ken`), and an effect in both arms (`s-both-effect.ken`).
- **Perhaps the same cause, not measured:** `c-norec.ken`, with the choice
  inside `withBuffer`, is refused with `N0001`, "scrutinee is not a
  constructor value after ordinary expression lowering".
- `RT-NATIVE-TREE-MATCH-RUNTIME-SCRUTINEE` (merged) repaired this message for
  two resource rows only.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: what the caller's match receives in
`s-pure.ken` and in `t-dead-rec.ken`, why only the second can be lowered, and
the repair. Say whether `c-norec.ken` has the same cause. Then the repair.

## Acceptance

- **AC-1.** `s-pure.ken`, `t-pure-inside.ken`, `t-use-head.ken` and
  `s-both-effect.ken` build natively. Each runs with no argument and with two,
  so that both arms are taken, and equals the interpreter each time.
- **AC-2.** A row whose answer carries a run-time field, read by the caller,
  equals the interpreter. CI is green.
- **Mutation.** Taking the `Nil` arm's answer for both arms reddens an AC-1
  row by its exit code.

## Stop

- The repair makes the helper recursive, or decides the match at build time.

Checks: 4 fired: the shape is checked Ken source, and I built it. 9 fired: the
two controls differ from the program in one place each.
