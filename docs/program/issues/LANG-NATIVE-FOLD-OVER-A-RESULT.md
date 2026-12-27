---
id: LANG-NATIVE-FOLD-OVER-A-RESULT
title: "The native build does not build a fold over a tree that was itself made from a fold's result: size (again (recursive result for x))"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT]
blocks: []
github: null
origin: "Architect evt_365jkxhq8f21a section 3, and rows w10 and c2 of language-implementer's work on RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE. Steward-framed 2026-12-27."
---

# A fold over a tree that a fold made

## Objective

A function that folds a tree and, in one of its arms, folds another tree made from
the results so far, builds natively and equals `ken run`.

## Fixed inputs

- **The programs:** `fold_of_a_result` in `/workspaces/ken/.scratch/arch-tree/v/`,
  and `w10` in `/workspaces/ken/tmp/language-tree/p/`. The core of the first:

```text
Node k xs ↦ match xs {
  Nil ↦ k;
  Cons x rest ↦ add_int (size (again (recursive result for x)))
                        (recursive result for rest) }
```

- `ken run` answers both. The native build refuses both with E0079,
  `slot_unconsumed`, before `RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE`. After it,
  `fold_of_a_result` stops the compiler with a panic, which
  `LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT` AC-4 turns into a refusal.
- **What builds already:** another fold in the arms, over another type
  (`fold_in_fold`), two folds of one child (`other_fold_of_the_child`), and a fold
  that answers with a tree, folded afterwards (`map_then_fold`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Say whether the two programs have one cause, and take the repair to
  the Architect.
- **AC-1.** Both equal `ken run` for 0 to 5 arguments.
- **AC-2.** The repair undone turns both rows red. CI is green.

## Stop

- The inner fold would have to be computed twice.

Checks: 4 fired: both programs were run and built by the Architect and the
implementer, with the refusal above. 9 fired: three neighbours that build are
named.
