---
id: LANG-NATIVE-ERASURE-RECURSIVE-PREMISE
title: "native-build refuses a recursive function that passes its refined proof premise to its own recursive call, with a type error the source does not contain. ken check and ken run accept it"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary finding 2, evt_2cp4kdpghc88f, on LANG-CONVOY-PARAMETER-PREMISE-ARROW-GOAL (de1b1030c). Not reproduced by the Steward. L1b language. Steward-framed 2026-12-22."
---

# A recursive call may pass its premise on in a native build

## Objective

A checked recursive function that passes a refined premise to its recursive
call builds natively and gives the interpreter's result.

## Fixed inputs

Measured by the Adversary at `de1b1030c`. If one is false on the landed base,
stop and report it.

- **The program** is the source of the merged test
  `a_recursive_function_passes_the_parameter_on_under_an_arrow_goal`
  (`lang_convoy_nested_index_binder_premise.rs`), called on `f1 f1`.
- **The refusal:** `E0065` "checked Ω erasure plan for decl:native-program::s
  failed: ... application head at node 1272: type mismatch". It expects
  `Holds (feq m i j)` and finds the premise at the unreduced
  `feq (Suc m) (FSuc m i) (FSuc m (cast .. j))`.
- **It is not specific to arrows.** The `Nat`-goal form and the form with a
  lambda-bound premise fail the same way.
- **These build and run:** passing `p` to another function, an unused `p`, and
  the recursion without `p`.
- The cause is not isolated: why does the planner's own type inference fail
  only on the recursive form?

## Deliverable

The Ω-erasure planner accepts what the kernel admitted in this shape.

AC-0 to the Architect before code: the measured cause and the repair.

## Acceptance

- **AC-1.** The `J` program, which passes `p` to a recursive call inside a `J`,
  builds natively and prints what `ken run` prints. It is red at the base with
  `E0065`. Each of the three programs above moves from `E0065` to `E0075`
  `unsupported_dependent_motive`, and a row pins that refusal. (Amended
  2026-12-22 on `evt_5bytfw8q6hktf`: the native build of the three goes to a
  successor.)
- **AC-2.** The three forms that build today still build with unchanged
  output. Reverting the repair reddens AC-1.
- **AC-3.** The planner still refuses a plan whose premise has the wrong type;
  name the row. `trusted_base()` is unchanged and CI is green.

## Stop conditions

- The repair would skip the planner's type check instead of making it agree
  with the kernel.
