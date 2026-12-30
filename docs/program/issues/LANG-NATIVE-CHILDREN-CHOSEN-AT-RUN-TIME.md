---
id: LANG-NATIVE-CHILDREN-CHOSEN-AT-RUN-TIME
title: "Ordinary code is refused natively: a fold over a tree whose list of children is chosen by a match where the node is written"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM]
blocks: [LANG-NATIVE-KNOWN-NODE-WITH-CHOSEN-CHILDREN]
github: null
origin: "Found by foundation-implementer beside NESTED-RESULT (evt_1ydff6bg07vcf). Reduced by the Steward, who found that it is wider, and framed the same day, 2026-12-30. L3."
---

# Children chosen while the program runs

## Objective

A program that writes a node with a list of children which a `match` or an `if`
chooses, and then folds over the tree, builds natively and gives the answer of
`ken run`.

## Fixed inputs (compiler of CHOICE-BETWEEN-PAIRS-HOLDS-A-NESTED-FOLD)

```ken
data T = Leaf Int | Node (List T)

fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0;
  Cons p more ↦ add_int (recursive result for p)
    (mul_int 2 (recursive result for more)) } }

fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc k ↦ Node (match k {
  Zero ↦ Cons T (Leaf 3) (Nil T);
  Suc j ↦ Cons T (Leaf 7) (Cons T (Leaf 5) (Nil T)) }) }
```

Answers are for 0, 1 and 2 arguments. Programs and `b.sh NAME...`:
`/workspaces/ken/tmp/stw-loopfold.1mqK/`.

| Program | Native |
|---|---|
| `g_usual`, above; `g_first`: the arm reads one result; `g_look`: it looks at the rest | refused (A) |
| `g_usual_rest`, `g_first_rest`, `g_look_rest`: the rest of the list is chosen as well | refused (A) |
| `g_look_let`: the list under a `let`; `g_look_fn`: in a function that does not call itself; `h_param`: a function makes the node | refused (A) |
| `h_option`: `Node (Option T)` | refused (A) |
| `h_twolevel`: the chosen list one node deeper; `h_bool`: the choice made by another match | refused (B) |
| `g_look_out`: the same choice around the whole node | 1, 3, 74, right |
| `g_look_rec`: the first child is `deep k`; `h_recursive_kids`: a function that calls itself gives the list | right |
| `h_flat`: no fold, a plain match; `h_direct`: `Node T T`, one child chosen | right |

- **(A)** N0003, "LiftedHostReentry: a lifted slot stands outside the selected case
  of its host". **(B)** N0001, "PendingCallAdmission: refused pending call:
  UnsupportedRouteEdge".
- **Not a regression:** the compiler of UNION-54 refuses `g_look`, `g_look_rest` and
  `g_usual_rest` in the words of (A).
- `RT-NATIVE-CARRIED-CALL-AT-A-DEFERRED-CASE` is landed and is about a value that a
  step returns to its caller.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the fold loses when the constructor of the
  children stands in several arms, and whether (A) and (B) have one cause.
- **AC-1.** The twelve refused programs build and equal `ken run` for 0, 1 and 2
  arguments. Rows also for a choice by `if`, for a container of the program, and for
  a division in one arm that must stop only when that arm is taken.
- **AC-2.** The five controls keep their objects.
- **AC-3.** A choice with ten arms does not write the body of the fold out ten times:
  the handoff gives the size of the object for two and for ten arms.
- **Mutation.** The result of one arm given to the other turns AC-1 red. CI is green.

## Stop

- (A) and (B) have different causes. Then deliver (A) and report (B).

Checks: 7 fired: seventeen programs, twelve refused and five right, on one compiler.
9 fired: each control differs from `g_usual` or `g_look` in one thing. 3 fired: the
issue files were searched for both texts of the refusals.
