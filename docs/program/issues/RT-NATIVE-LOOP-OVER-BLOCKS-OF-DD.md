---
id: RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD
title: "Ordinary code: a function chosen at run time with a match in it, handed to a fold over a tree, ends the native build with an error of the compiler about itself"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BYTES-AT-COMPUTED-INDEX, LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL]
blocks: []
github: null
origin: "Research evt_69fc68p4z8pgr, 2026-12-31; cut down after verify-implementer evt_21e05bz3fe8n1; small programs from Adversary evt_30b1p3anxpssd, 2027-01-01. L1."
---

# A chosen function that holds a match, in a fold over a tree

## Objective

A program that chooses a function at run time and hands it to a fold builds natively
and equals `ken run`, also when the chosen function holds a `match` or a call.

## Fixed inputs

- **The smallest program:**

```ken
data T = Leaf Int | Node (List T)
fn chosen (n : Nat) : Int → Int = match n { Zero ↦ λx. x; Suc _ ↦ λx. match leq_int x 1 { True ↦ add_int x 2; False ↦ 7 } }
fn sum (f : Int → Int) (t : T) : Int = match t { Leaf k ↦ f k; Node c ↦ match c { Nil ↦ 4; Cons p _ ↦ (recursive result for p) } }
fn act (n : Nat) : Int = sum (chosen n) (Node (row n))
```

- **Programs** in `/workspaces/ken/tmp/stw-advmatch.VMnN/`, with a script,
  `run.sh KEN STATICLIB [NAME...]`. Measured with the compiler of `61751598c`:

| Program | `ken run` | Native |
|---|---|---|
| `one_argument`, above | 24 27 27 27 | N0003, a source join |
| `let_match`, a `match` between two arguments | 26 21 22 23 | the same |
| `let_call`, a recursive call there | 26 21 22 23 | N0003, `DeclarationRef` |
| `control_let_add`, `add_int` there | 25 21 22 23 | equal |

- **The two texts:** "source join StaticOriginId(…) was classified outside its
  owning function" (`lowering/joins.rs`) and "DeclarationRef has no
  planner-derived declaration call target" (`lowering/calls.rs`, in two places).
- **`let_match` and `let_call` built before UNION-83,** so this is a regression.
  `one_argument` failed on every older compiler that was tried.
- **Three things together:** a choice at run time, a join or a call in the chosen
  function, and a fold whose children stand in a list. Five more controls, each
  without one of them, built with UNION-92.
- **The way back does not help:** it tries another form after a refusal, and N0003
  is the compiler's own failure. That rule stays.
- **Three larger programs end with the first text:** `dm_write` and `dm_copy` in
  `/workspaces/ken/tmp/helper/cuts/`, and `h_tee_app` in
  `/workspaces/ken/tmp/fi-fnlist-ev/p/`. Nobody has checked whether they have the
  same cause.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The function that owns the join, the one that
  classified it, and why they differ. The same for the call. Whether the three
  larger programs have this cause.
- **AC-1.** `one_argument`, `let_match` and `let_call` build and equal `ken run` for
  0 to 3 operands. So do those of the larger programs that have the same cause; for
  the others the handoff names the cause.
- **AC-2.** The controls keep their answers, and `dd` and `cat` keep their objects.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- A check would be loosened instead of the join or the call being classified where
  it belongs.
- A failure of the compiler would be treated as a refusal, so that another form is
  tried.
- A program would perform an action earlier than `ken run`, or twice.

Checks: 4 fired: the first four programs were built and run on `61751598c`. 7
fired: `control_let_add` differs from `let_match` in one place and builds.
