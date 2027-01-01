---
id: LANG-NATIVE-KEPT-CHOICE-HIDES-A-FAULT
title: "A native program loses a division by zero if it computes which of two functions to use, keeps the choice, and one of them divides before it asks for its next argument"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CHOSEN-FUNCTION-LOSES-ITS-FAULT]
blocks: [LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED, LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK]
github: null
origin: "language-implementer evt_7jwmca0nfpbmk and evt_28d1nkfeb0rbp, found beside LANG-NATIVE-CHOSEN-FUNCTION-LOSES-ITS-FAULT. On main since UNION-54 at least. Steward-framed 2026-12-31. L1b."
---

# A kept choice keeps its faults

## Objective

The program below faults natively as under `ken run`, or it is refused:

```ken
fn plus (a : Int) (b : Int) : Int = add_int a b
fn late (a : Int) : Int → Int = let v : Int = div_int 100 a in λb. add_int v b
fn idle (f : Int → Int → Int) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ (let h : Int → Int = f x in 7); Suc m ↦ idle f x m }
fn act (n : Nat) : Int =
  let g : Int → Int → Int = match leq_int (int_of n) 0 { True ↦ late; False ↦ plus } in
  idle (λa. g a) (int_of n) n
```

`ken run`: fault, 7, 7 for zero to two arguments. Native: 7, 7, 7.

## Fixed inputs

- **Programs** and `trial.sh NAME KEN LIB`:
  `/workspaces/ken/tmp/language-partly/idle/`, `x_computed.ken` and, with a
  match in a match, `f_s_nested.ken`.
- **The place:** `build` of `KeptChoice`, `kept_choice.rs`, the arm that opens a
  `λ` if any part is a written `λ`. That holds for the ends of the choice, which
  are values. Below the first `λ` a part may still have to compute.
- **It takes** a computed condition, a written second `λ` in another arm, and
  two arguments. Without a function handed on, no wrong answer was found in
  seven programs.

## Acceptance

- **AC-0 (Architect), before code.** The proposal: below the first `λ` the arm
  opens only if every part is a written `λ`; otherwise the match on the decision
  stays there.
- **AC-1.** `x_computed`, `f_s_nested` and their twins with the arms exchanged
  and with a third argument have rows: each faults as `ken run` does, or is
  refused.
- **AC-2.** The rows of the packages that keep a choice stay as they are. A
  program that is right today and is refused afterwards is named in the handoff.
- **Mutation.** The arm opens as today below the first `λ`: AC-1 is red.

## Stop

- An ordinary program among the known ones that is right today is refused.

Checks: 4 fired: the program was built and run by language-implementer on UNION-78.
