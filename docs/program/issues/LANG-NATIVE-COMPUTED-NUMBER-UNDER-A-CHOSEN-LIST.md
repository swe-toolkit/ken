---
id: LANG-NATIVE-COMPUTED-NUMBER-UNDER-A-CHOSEN-LIST
title: "A native build refuses a fold over a node whose list of containers is chosen while the program runs, when a leaf in it holds a computed number"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-KNOWN-NODE-WITH-CHOSEN-CHILDREN]
blocks: []
github: null
origin: "Adversary report evt_6m6aqk4m5tmfx on UNION-67, confirmed and varied by the Steward on 2026-12-30. L3."
---

# A computed number under a chosen list

## Objective

A program folds over a written-out node whose list of children a `match` chooses.
It builds natively and gives the answer of `ken run`, also when a leaf in the list
holds a number that the program computes.

## Fixed inputs (measured 2026-12-30, compiler of `91d11e502`)

```ken
data T = Leaf Int | Node (List (Option T))
fn first (t : T) : Int = match t { Leaf k ↦ (match leq_int k 1 { True ↦ 0; False ↦ k });
  Node c ↦ match c { Nil ↦ 1; Cons o more ↦ match o {
    None ↦ add_int (recursive result for more) 1; Some p ↦ 3 } } }

first (Node (match n { Zero ↦ Nil (Option T);
  Suc k ↦ Cons (Option T) (Some T (Leaf (add_int (int_of n) 2))) (Nil (Option T)) }))
```

`ken run` answers. `native-build` ends with N0003, "active checked continuation has
no planned scalar cut before its outer suffix". The compiler of UNION-46 says the
same, so it is no regression.

| One thing changed | Native build |
|---|---|
| the program above; a container of the program in place of `Option`; the list chosen by a `Bool` | refused |
| the sum bound by a `let`, inside the arm or before the choice; the sum made by a function | refused |
| the leaf holds `int_of n`, or a constant | builds, right |
| the arm for `Leaf` answers without a `match` (`k`, `mul_int k 2`) | builds, right |
| `List T` in place of `List (Option T)` | builds, right |
| the list written out; the list written out with a chosen option in it | builds, right |
| the other arm of the choice is `Cons (None) Nil` in place of `Nil` | builds, right |

All 16 programs: `/workspaces/ken/tmp/stw-optnum.Jvx8/`, `run.sh KEN LIB.a NAME...`.

**The cause is not known.** The table shows that the choice, the container, the
computed number and the `match` on the leaf are all needed. If a fixed input is false
on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The refused programs of the table build and answer as `ken run` for 0 to
  3 arguments. Each fails on the base.
- **AC-2.** The programs that build today give the same object.
- **AC-3.** A fault in the computed number (a division by zero) behaves natively as
  for the same program with `List T`. The row states what that is.
- **AC-4.** A fold that reads the result of the child in `Some p` stays refused with
  E0079, and does not end in this N0003.
- **Mutation:** the repair switched off turns the rows of AC-1 red. CI is green.

## Stop

- The repair needs a second place that decides where a continuation is cut.
- A program that builds on main would be refused.
