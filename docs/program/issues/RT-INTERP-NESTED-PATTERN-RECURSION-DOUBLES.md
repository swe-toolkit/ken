---
id: RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES
title: "In ken run, a recursive function whose arm matches Cons (MkEntry key value) rest doubles its time with each list element. The same function with one pattern per match does not. A list of a few dozen entries never finishes"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Authoring finding of APP-COREUTILS-SPLIT, evt_35j8wwb3cjrx5. Reproduced and reduced by the Steward 2026-12-23. The interpreter is the oracle for the native backend. L3 foundation. Steward-framed 2026-12-23."
---

# A nested pattern costs what the flat one costs

## Objective

`ken run` takes time that grows in proportion to the list for a recursive
function that matches a nested pattern.

## Fixed inputs (measured on `fab7f048b`)

The programs, a compiler and the outputs are in
`/workspaces/ken/tmp/nested-pattern-doubling/`. `find` looks for a key that is
not in the list.

| list length | `Cons (MkEntry key value) rest` | `Cons p rest`, then `match p` |
|---|---|---|
| 2 | 1.5 s | 1.7 s |
| 11 | 1.9 s | |
| 13 | 2.8 s | 1.5 s |
| 14 | 3.4 s | |
| 15 | 4.7 s | |
| 16 | 7.2 s | 1.7 s |

- About 1.5 s of each run is start-up and checking. The rest about doubles
  with each element.
- **A hit on the first element does not avoid it.** `hit15` takes 2.3 s.
- **Native is not affected.** Both forms, at 2 and at 16, build and finish in
  about 25 ms.
- **Met in practice:** a lookup in a normal process environment did not
  finish. `cat` and `tee` use the nested form on short tables.
- **Not known:** whether the interpreter runs the recursive result twice per
  level, or the elaborated term does and native avoids it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: where the second evaluation is created,
and which side changes. Then the repair.

## Acceptance

- **AC-1.** The nested form at 200 elements finishes in `ken run`, within twice
  the flat form's time. A row fails on the base.
- **AC-2.** A count of evaluated steps at three lengths grows by a constant per
  element. The row does not rely on time.
- **AC-3.** Two nested constructors in one pattern, and a nested pattern whose
  arm uses the recursive result twice, are measured, and the handoff states
  the result of each. Undoing the repair reddens AC-1. CI is green.

## Stop

- The repair changes the order of effects or which argument is evaluated.
- The repair belongs in the kernel's reduction.

Checks: 4 fired: both forms check, run and give the same answer. 9 fired: the
two programs differ only in the pattern.
