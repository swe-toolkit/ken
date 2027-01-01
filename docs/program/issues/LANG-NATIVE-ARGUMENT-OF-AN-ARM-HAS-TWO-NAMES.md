---
id: LANG-NATIVE-ARGUMENT-OF-AN-ARM-HAS-TWO-NAMES
title: "A native build stops with \"please report this compiler bug\" when a function takes a value behind its match, is called with a variable, and its arm opens a bracket whose body acts"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE]
blocks: []
github: null
origin: "Adversary evt_2ay0cnrkmpkv1, on landing 70424ba34 (UNION-86). Steward-framed 2027-01-01. L1."
---

# A variable given to an arm keeps its one name

## Objective

The Adversary's `variable` and `three-vectors` build natively and equal
`ken run`.

## Fixed inputs (main `70424ba34`)

Programs, script and results:
`/workspaces/ken/tmp/adversary-scratch/argument-of-an-arm-beside-a-bracket/`.
Copy the folder before you run `run.sh`.

| Program | Native |
|---|---|
| `variable`: `f n (rfl n) (all n) e`, `e` a parameter of the caller | N0003, "two members for one continuation coordinate" |
| `literal`: the same with `4` for `e` | builds, right |
| `quiet`: the bracket's body does not print | builds, right |
| `parameter`: the three parameters stand in front of the match | builds, right |
| `three-vectors`: ordinary parameters, no `λ` in the source | N0003, the same |
| `three-vectors-quiet`, `one-vector-two-numbers` | build, right |

- **Reached by ordinary code:** three vectors of one length, a match on one of
  them, a bracket in an arm. 8 of the Adversary's 51 random programs with a match,
  steps and brackets stop here.
- **Cause, by the Adversary's reading, not proved by a build:** `give_to_arm`
  (`checked_core/given_arguments.rs:251`) writes the argument as `let d = e`
  also when `e` is only a variable. One value then has two names, the code after
  a step keeps both, and the planner allows one member for each value
  (`planning/static_transition/continuations.rs:5287`).

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch; do not build around it.

## Deliverable

An argument that is only a variable goes into the arm under the name that it
has. First find out whether the cause above is right, and whether the same two
names arise when the source itself writes `let d = e` in front of such a
bracket. If they do, the repair belongs where both forms meet.

## Acceptance

- **AC-1.** All seven programs build and equal `ken run` with 0 to 3 operands.
- **AC-2.** A row with the source's own `let d = e` in front of the bracket, and one
  in which two parameters are given the same variable.
- **AC-3.** The Adversary's 168 random programs, or as many of your own: none
  differs, and none stops at this message.
- **AC-4.** A program whose argument computes, and could fault, still computes it
  once and at the same place. Mutation: put the argument in twice.
- CI green.

## Stop

- The planner's rule of one member for each value has to change. Stop to the
  Architect.

Checks: 4 fired: the function and its line were read on `70424ba34`. 9 fired:
`literal` against `variable`, and `quiet` against `variable`, each differ in one
thing only.
