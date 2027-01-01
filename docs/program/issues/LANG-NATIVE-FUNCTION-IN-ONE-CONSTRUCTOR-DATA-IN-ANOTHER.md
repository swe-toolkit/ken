---
id: LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER
title: "A native build refuses a value that is a function in one arm and a number known only at run time in another, and a function that a match on an indexed family answers"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CHOSEN-FUNCTIONS-IN-A-CHAIN]
blocks: [LANG-NATIVE-FUNCTION-BEHIND-A-MATCH-ON-AN-INDEXED-FAMILY]
github: null
origin: "Adversary evt_16g3g3ptcjm04 (hunt of UNION-50), 2026-12-29. Steward-framed 2026-12-29. L1b."
---

# A function or a number, chosen while the program runs

## Objective

A `Result (Int → Int) Int` and data like it can be chosen at run time in a native
program, and the program equals `ken run`.

## Fixed inputs (`24324d196`, UNION-50; UNION-48 refuses the same)

```ken
data E4 = Fn (Int → Int) | Num Int
let h : E4 = match leq_int n (3 : Int) { True ↦ Fn (λx. add_int x n); False ↦ Num n }
in sum (map (λx. match h { Fn g ↦ g x; Num b ↦ add_int b x }) three)
```

| The arm beside the function | Native |
|---|---|
| `Num n`, known only at run time | refused, N0001, "a closure cannot cross the boundary" |
| `Num (3 : Int)` | builds |
| a second constructor with a function | builds |
| a constructor without fields | builds |

- **`examples/uniq` stops here** (2026-12-31): its `Argument` is `Operand Bool`,
  an end, or `Options (Settings → Step)`. Reduced, in
  `/workspaces/ken/tmp/stw-refused.NHY2/p/`, run with `c.sh`: `u_kind` is
  refused with the text above; `u_kind0`, where `Operand` has no field, builds
  and is right with the first compiler of DATA-THAT-HOLDS.
- **`examples/tsort` stops here too** (2027-01-01): its `Certified` holds a
  function and a list beside it, inside an `Option`. Reduced, in
  `/workspaces/ken/tmp/stw-tsort.twJV/p/`, run with `c.sh`: `a_option`,
  `c_option_unread` (the function is never called), `d_two_choices`, `f_flat`
  (`Empty | Full fn list`) and `i_option_const` are refused. `b_plain` (one
  constructor), `g_option_fn` (an `Option` of a function), `h_only_fn` (a record
  with the function alone) and `e_control` build and are right.
- **So the rule seems to be:** refused if the constructor with the function also
  holds a computed value and the other arm makes another constructor. A
  constructor without fields does not help then.
- **Likely place, read and not traced:** `build_constructor` in
  `omega_erasure/kept_choice.rs` cannot build one value out of two constructors, so
  the choice stays a match and native code would have to store the function.
- **A match on an indexed family** is refused for another cause and has its own
  package, `LANG-NATIVE-FUNCTION-BEHIND-A-MATCH-ON-AN-INDEXED-FAMILY`.
  Its three programs, and a value that is handed to a recursive function, stay
  refused here (`evt_25jvvyx26wh16`).
- Programs, seven refused and five controls:
  `/workspaces/ken/tmp/adversary-scratch/function-in-one-constructor-number-in-another/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What stands for the choice when its arms make
  different constructors: the decision with the fields of every arm, or something
  narrower. Whether the match on a family has the same cause; if not, it becomes a
  package of its own or a stated limit.
- **AC-1.** The first program, the one without a loop, the one with a computed number
  and the one over `Result` build and equal `ken run` in both arms.
- **AC-1b.** `u_kind` builds and equals `ken run`. `examples/uniq` is built once: it
  equals `ken run`, or its next refusal is quoted.
- **AC-1c.** `a_option` and `f_flat` build and equal `ken run`. `examples/tsort`
  is built once, as `uniq` is.
- **AC-2.** What an arm computes is computed once, and a fault in the arm that is not
  chosen does not happen.
- **AC-3.** The header of `rt_native_function_built_once.rs` names what stays
  refused.
- **AC-4.** If it lands after `LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME`, it
  owes that frame's AC-4. Both packages stay (`evt_hybrbv49af9y`).
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- A program that builds today is refused, or the repair stores a function in memory
  of the run.

Checks: 9 fired: the Adversary's four controls differ from the refused program in one
arm each.
