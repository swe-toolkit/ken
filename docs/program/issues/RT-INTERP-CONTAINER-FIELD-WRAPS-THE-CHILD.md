---
id: RT-INTERP-CONTAINER-FIELD-WRAPS-THE-CHILD
title: "ken run ends with H0003 when a fold reads the result of a child that stands in a wrapped field of a container, as in MkSection Nat (List a); native code gives the right value"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-RESULT-READ-THROUGH-A-FUNCTION-FIELD]
blocks: [RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE]
github: null
origin: "Architect evt_7jtknwtpasxma, reviewing RT-INTERP-RESULT-READ-THROUGH-A-FUNCTION-FIELD: the arm beside the repaired one. Steward-framed 2026-12-27."
---

# A child in a wrapped field keeps its result

## Objective

A fold over a tree answers in `ken run` as it does natively when the container
holds the child inside another type: in a list, an option or a pair.

## Fixed inputs

Measured by the Architect on `9f7f5fa7e` for `ken run` and on `edb0fcdce`
natively. Each program folds a tree `Leaf Nat | Node (C T)`; they are in
`/workspaces/ken/.scratch/arch-ff/`.

| The container `C` | `ken run` | Native |
|---|---|---|
| `data Section a = MkSection Nat (List a)` | H0003 | 3, right |
| `data P a = MkP (List a) a`, the child in the list | H0003 | 3, right |
| `data Slot a = MkSlot (Option a)` | H0003 | 3, right |
| `data Row a = RowEnd \| RowCell (Option a) (Row a)` | H0003 | 3, right |
| `data Tag a = MkTag ((n : Nat) × a)` | H0003 | 3, right |

- `List (List T)` is right today: there the element itself is the list.
- **Cause:** the `None =>` arm of `former_plan`
  (`crates/ken-interp/src/eval/machine.rs`) lifts every field that is not the
  container's own with the shape of the container's argument. The kernel takes the
  shape from the field's type with the arguments put in (`single_all_lift_term`).
- The kernel is right, so nothing false can be proved.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The repair of `evt_7jtknwtpasxma`: `guest_shape` for every such field, and the
present arm for a field that is the parameter itself, so that an ordinary list
costs no more than today. The ruling's code was not compiled.

## Acceptance

- **AC-1.** The five programs are rows, in `ken run` and natively, with the right
  answer.
- **AC-2.** The old arm used for every field turns all five red.
- **AC-3.** A list of 4,096 plain children takes no more time in `ken run` than
  before; the handoff gives both numbers.
- **AC-4.** The comment on `with_leaf` says what is read now. CI is green.

## Stop

- It needs a change to the kernel or to the form of the interpreter's values.

Checks: 3 fired: no open package names `former_plan` for this shape. 7 fired: the
table is the first repair's own criterion, run on the arm beside it. 9 fired:
`List (List T)` differs from the first row in where the list stands.
