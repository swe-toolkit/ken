---
id: RT-NATIVE-TWO-FOLDS-AFTER-A-RECURSIVE-CALL
title: "A procedure that calls itself and then folds two trees is refused natively with oriented_segment_split, though either fold alone builds"
status: closed
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT]
blocks: []
github: null
origin: "Architect evt_2ca2jxpy4cjv2 and evt_1x8gnacz33h71 section 5, found beside LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT. Steward-framed 2026-12-27."
---

# Two folds after a recursive call

## Objective

A procedure that calls itself first and afterwards folds two trees builds natively
and equals `ken run`.

## Fixed inputs

- **The program:** `r5_two_after.ken` in `/workspaces/ken/.scratch/arch-tree/h/`.
  Its core, with `weigh` a fold over a tree whose children stand in a list:

```text
Cons a more ↦ host_bind AFull Int Int (each more)
  (λn. host_bind AFull (Result IOError Unit) Int (... write ...)
    (λ_. host_pure AFull Int
      (add_int (mul_int n 3) (add_int (weigh (deep more)) (weigh (deep args))))))
```

- It is refused with E0079, `oriented_segment_split`. With one of the two folds it
  builds, and so do two folds over a plain list (`r6_two_lists_after.ken`).
- **A landed test pins the same text** for two folds in sequence:
  `sequential_roots_still_refuse_oriented_segment_split` in
  `rt_native_recursive_callee_multi_root_segment`. Whether it has the same cause
  is not checked.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Why the second fold splits the segment, and
  whether the pinned refusal has the same cause. If it has, that row turns into a
  row that builds.
- **AC-1.** `r5_two_after` equals `ken run` for 0 to 3 arguments, and so does the
  same program with three folds, and with one fold before the recursive call and
  one after.
- **AC-2.** The repair undone turns the rows red. CI is green.

## Stop

- A fold would have to be computed before the recursive call that it follows.

Checks: 9 fired: the number of folds and the container were varied by the
Architect; both decide it.

**Closed 2026-12-30, not built:** `RT-NATIVE-A-CALLEE-WITH-TWO-ROOTS` removes the
check that both packages worked around, and takes over their programs.
