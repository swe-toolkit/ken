---
id: LANG-NATIVE-FOLD-CALLS-A-WALK-WITH-A-FUNCTION
title: "Ordinary code is refused natively: a fold over a tree with a list of children that also calls map"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-DEFINED-FUNCTION-MOVES-ITS-ARGUMENT]
blocks: []
github: null
origin: "language-implementer 2026-12-30, evt_5zxtwhc2cj67v point 2: one program of the Adversary's never built. Steward reduced it, found that it is wider, and framed it the same day. L1b."
---

# A fold that calls a walk with a function

## Objective

A fold over a tree with a list of children may call `map`, or another recursive
function that takes a function, and builds natively with the answer of `ken run`.

## Fixed inputs (compiler of UNION-59)

Programs and `b.sh NAME...` in `/workspaces/ken/tmp/stw-capres.0LAO/`. The tree is
`data Rose = Node Int (List Rose)`, `k` is the first child, `two` a list of two
numbers, `map` the usual one. Answers are for 0, 1 and 2 arguments.

| Program | What the arm answers | Native |
|---|---|---|
| `lam_map` | `sum (map (λz. add_int z (recursive result for k)) two)` | **refused** (A) |
| `let_map` | the same, the result under a `let` first | **refused** (A) |
| `arg_map` | the same, the result handed to a function that calls `map` | **refused** (A) |
| `f_closed` | `add_int (recursive result for k) (sum (map (λz. add_int z 1) two))` | **refused** (B) |
| `field_map` | as `f_closed`, but the `λ` reads the field `x` | **refused** (B) |
| `f_first` | the first element of `map (λz. ... recursive result ...) two` | **refused** (C) |
| `lam_once` | as `lam_map`, with a function that does not call itself | 3, 4, 5, right |
| `f_sum` | `add_int (recursive result for k) (sum two)` | 3, 6, 9, right |
| `f_noread` | `sum (map (λz. add_int z x) two)`, no recursive result read | 3, 13, 13, right |
| `tree_map` | as `lam_map`, over `data Tree = Leaf Int \| Fork Int Tree` | 3, 9, 21, right |

- **(A)** N0001, "Call: callee is not a closure".
- **(B)** "a computational recursor closure names an in-flight activation, not a
  transferable value".
- **(C)** "frame IH slot is reached inside a match or if scrutinee of a
  carried-recursor method".
- So three things have to meet: children in a container, a recursive result that is
  read, and a call of a recursive function that takes a function. What the function
  reads does not matter.
- **Not a regression:** the compiler of UNION-50 refuses `lam_map` and `field_map` in
  the same words.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause, and whether (A), (B) and (C) have
  one.
- **AC-1.** The six refused programs build and equal `ken run` for 0, 1 and 2
  arguments. Rows also for two children read, and for `foldl` in place of `map` as
  far as `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-ITS-TYPE-PARAMETER` allows it.
- **AC-2.** `a_under_a_map_30.ken` in
  `/workspaces/ken/tmp/adversary-scratch/recursive-result-as-an-argument/` builds and
  ends; the row limits the processor time.
- **AC-3.** The four controls keep their objects.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- The causes differ. Then deliver the one of `f_closed` and report the others.

Checks: 7 fired: ten programs, six refused and four built, on one compiler; `f_sum`,
`f_noread`, `lam_once` and `tree_map` each lack one of the three things. 4 fired: the
program that led here was built with the compilers before and after UNION-58.
