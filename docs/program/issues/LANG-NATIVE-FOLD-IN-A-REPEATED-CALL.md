---
id: LANG-NATIVE-FOLD-IN-A-REPEATED-CALL
title: "A loop that adds the result of a tree fold to its running total is refused natively with an internal error (N0003, exact checked frame sequence)"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE]
blocks: []
github: null
origin: "Adversary evt_6je37nbky76np, case 1, on UNION-25 (806f68478). Reproduced by the Steward on the UNION-27 trial 2026-12-27. Steward-framed 2026-12-27."
---

# The result of a tree fold as an argument of the next turn

## Objective

A loop that hands the result of a fold over a tree to its own next turn builds
natively and equals `ken run`. This is the usual way to add up a list of trees.

## Fixed inputs

Programs and `run.sh`:
`/workspaces/ken/tmp/adversary-scratch/tree-fold-in-a-recursive-call/`.

```text
fn total (trees : List T) (s : Int) : Int =
  match trees { Nil ↦ s; Cons t more ↦ total more (add_int s (sum t)) }
```

`T` has its children in a list, and `sum` folds over them.

| Program | Native |
|---|---|
| `function`, above; `function-tree-handed-on` | refused |
| `procedure`, `procedure-with-a-write`, `procedure-with-let`, `procedure-counts-down` | refused |
| `control-function-adds-after-the-call`: `add_int (total more) (sum t)` | equal |
| `control-answer-of-a-write`, `control-no-recursion` | equal |
| `control-procedure-plain-tree`: the child is a direct field | equal |

- **The refusal** is N0003, "OrientedSubcontinuationPlanV1: computational invocation
  ComputationalIHCall(0) does not carry its exact checked frame sequence:
  expected={0} instantiated={} actual=[(Some(0), Some(1))]"
  (`crates/ken-runtime/src/cranelift_backend/lowering/mod.rs`).
- `function`, `function-tree-handed-on` and `procedure-with-a-write` were refused
  with these words on the UNION-27 trial `5871ec2f5` too.
- The shape was refused before UNION-25 as well, for another reason. It is a gap and
  never a wrong answer.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which frame the call lacks and why the same fold
  after the call has it. Say whether `RT-NATIVE-TWO-FOLDS-AFTER-A-RECURSIVE-CALL`
  or `LANG-NATIVE-FOLD-OVER-A-RESULT` has the same cause; if so, take their rows in.
- **AC-1.** The six refused programs equal `ken run` for 0 to 3 arguments. The four
  controls still do.
- **AC-2.** `function` with 20,000 trees runs on a stated 8 MiB stack: the loop stays
  a loop.
- **Mutation.** The repair undone brings the refusal back. CI is green.

## Stop

- The fold would have to be computed twice, or after the call it is an argument of.

Checks: 7 fired: three of the six programs were built here on the tree that lands
next. 9 fired: each of the four controls differs in one place and builds.
