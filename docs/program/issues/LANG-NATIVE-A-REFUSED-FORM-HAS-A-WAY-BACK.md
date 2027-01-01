---
id: LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK
title: "A native build tries another form if the one that a repair picked is refused when the object is written"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-OUTER-RESULT-INSIDE-A-MATCH-WITH-ITS-OWN, LANG-NATIVE-KEPT-CHOICE-HIDES-A-FAULT, LANG-NATIVE-ONE-FOLD-UNDOES-THE-REPAIR-OF-ANOTHER]
blocks: [LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL, LANG-NATIVE-FOLD-THAT-STAYS-IS-WALKED-TWICE, LANG-NATIVE-CHOICES-IN-A-ROW-GROW-THE-BUILD]
github: null
origin: "Adversary 2027-01-01, evt_2e2k3pkhsvmjr and evt_71wd9vv0sbjeq (UNION-83): two regressions, refusals and not wrong answers. Architect, evt_52jt0sj2p0y30: both have one cause. Steward-framed the same day. L1."
---

# A way back after a late refusal

## Objective

`ng_arm`, `x_let` and `x_match` built before UNION-83. They build again and
equal `ken run`.

## Fixed inputs

- **One cause (Architect):** a repair picks a form, and native code refuses it
  after the last place where the driver can still step back, the loop over the
  three ways in `compiler_driver.rs`.
- **A fold that hands a chosen function to an inner fold.** N0001, "a closure
  cannot cross the boundary". The function of the outer fold hands `f` to the
  function of the inner one. With `sum (λx. ..)`, with `f` at the leaf only or
  with the function in data it builds:

```ken
fn chosen (n : Nat) : Int → Int =
  match n { Zero ↦ λx. add_int x 1; Suc _ ↦ λx. mul_int x 2 }
fn sum (f : Int → Int) (t : T) : Int = match t { Leaf k ↦ k;
  Node c d ↦ match c { Nil ↦ 1; Cons p _ ↦ match d {
    Nil ↦ (recursive result for p); Cons q r ↦ f (recursive result for r) } } }
```

- **A choice between two functions that is used twice,** if one of them computes
  between its arguments. N0001, "callee is not a closure". With both arguments
  as parameters it builds:

```ken
fn other (a : Int) : Int → Int = let v : Int = mul_int a 3 in λb. add_int v b
```

- **A third kind is accepted today** (`evt_52jt0sj2p0y30`, point 3): a fold that
  answers a pair, where the part that nobody reads holds something native code
  refuses (`foldfn`, `bytesat`).
- **Programs,** to be copied before they are run, under
  `/workspaces/ken/tmp/adversary-scratch/`:
  `fold-with-a-chosen-function-is-refused/` and
  `harmless-chosen-function-is-refused/` (`q5`, `q9` too); and
  `/workspaces/ken/.scratch/arch-folddata/refused/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What is kept so that another form can be
  tried after a refusal, in which order the forms are tried, and what it costs a
  program that is refused in every form.
- **AC-1.** `ng_arm`, `i_code`, `x_let`, `x_match`, `q5`, `q9`, `foldfn` and
  `bytesat` equal `ken run` for 0 to 3 operands.
- **AC-2.** A form that loses or moves a fault is never the way back: the rows
  of OUTER-RESULT and KEPT-CHOICE stay green, and a program that can fault there
  stays refused.
- **AC-3.** A program that builds at the first form gives the same object and is
  not built twice. The same functions in another order, explained, count as the
  same object. A program that is refused in every form gives the refusal of
  the first one, in at most three times its time. A very small program may take
  about a second more, if the third form needs a lower bound in steps (Architect
  `evt_29316z17r6te9`).
- **Mutation.** The way back switched off turns AC-1 red. CI is green.

## Stop

- Stepping back needs a second run of the elaborator.

Checks: 9 fired: each refused program has twins that differ in one place. 2
fired: the cause is by reading.
