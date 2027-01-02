---
id: LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME
title: "A list whose elements hold functions is refused natively when the list is made while the program runs, such as one writer for each file that is open. tee stops there"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION]
blocks: [LANG-NATIVE-RECURSION-ANSWERS-DATA-WITH-A-FUNCTION, LANG-NATIVE-LINES-TAKEN-WITH-THE-PLAN-OF-SORT, LANG-NATIVE-A-STORED-FUNCTION-AND-WHAT-IT-COMPUTES]
github: null
origin: "One of the native refusals of examples/tee; reduced by the Steward 2026-12-31 for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1b."
---

# Functions in a list made at run time

## Objective

A program may build a list of functions while it runs, keep it, and call each one.
Natively it equals `ken run`.

```ken
fn outs (xs : List Bytes) (d : Int) : List (Int → Int) =
  match xs {
    Nil ↦ Nil (Int → Int);
    Cons x r ↦ Cons (Int → Int) (λt. add_int (bytes_length x) (add_int d t)) (outs r (add_int d 1))
  }
fn all (os : List (Int → Int)) (n : Int) : Int =
  match os { Nil ↦ n; Cons f r ↦ all r (f n) }
```

## Fixed inputs

- **Programs** `w_list` (above) and `w_pure` (a constructor with a number and a
  function), in `/workspaces/ken/tmp/stw-refused.NHY2/p/`, run with `c.sh`: both are
  refused with N0001, "callee is not a closure", also with the first compiler of
  DATA-THAT-HOLDS-A-FUNCTION. `ken run`: 2, 8, 15 and 2, 9, 17.
- **`tee`:** its list of outputs holds a function for each file. The half of the tool
  that appends (`tee_app`) is refused with "a closure cannot cross the boundary".
- **A third program,** `/workspaces/ken/tmp/fdata/p/s_handed.ken`: a function or a
  number, chosen once and handed to a recursive function. Refused.
- **Three more** are the rows of `still_refused::a_function_in_a_list` in
  `rt_native_data_with_a_function_handed_on.rs`, such as a command with a list of
  subcommands.
- **What today's packages do:** they put a function where it is used at compile
  time. For a list of unknown length that is not possible: the choice of the
  function has to be a value that native code can store.
- **No closure value may cross a function's boundary** (`BOUNDARY_RETIRED_LANES`,
  `crates/ken-runtime/src/boundary_value.rs`), and that stays.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What is stored. The proposal to judge: each
  written `λ` that can reach such a place becomes a constructor with what it uses as
  fields, and a call becomes a match on it. Name which `λ`s those are when the list
  comes from another function or from a library, what a function that performs gives,
  and what stays refused.
- **AC-1.** `w_list` and `w_pure`, a list with functions from two different places in
  the text, and a list of functions that perform build and equal `ken run`.
- **AC-2.** What a function computes before its next argument is not lost or moved: a
  row with a division by zero there faults as under `ken run`.
- **AC-3** (amended, `evt_7ckr2zhshvz37`). The whole `examples/tee`, unchanged,
  builds and equals `ken run` in 15 rows. `tee_app`, a cut of it, meets another
  error, which `RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD` owns.
- **AC-4** (ruling `evt_hybrbv49af9y` §3), owed by the package that lands second,
  this one or `LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER`, on a
  tree with both. Every program that one of them builds still builds with the
  same answers. The 13
  programs that both can do are built in the first try, with the same object. A
  program with a list of functions and, beside it, a choice with an open type
  builds and equals `ken run`, or its refusal is named as a gap.
- **Mutation.** Two functions of the list exchanged turns AC-1 red. CI is green.

## Stop

- A part of the kernel would have to change.
- A program that builds today is refused.

Checks: 4 fired: both programs were run here in both lanes on two compilers.
