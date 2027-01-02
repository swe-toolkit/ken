---
id: LANG-NATIVE-A-STORED-FUNCTION-AND-WHAT-IT-COMPUTES
title: "A native build runs the computation inside a stored function, refuses one that gets a computed second argument, and triples with each call inside such an argument"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME]
blocks: [LANG-NATIVE-FOLD-IN-A-CONTAINER-ANSWERS-A-STORED-FUNCTION]
github: null
origin: "Adversary evt_zdyf10yaygx6, evt_1r5zax8mjrgf3, evt_6sewevg3npgmr and evt_6m8m5ce5scmky, 2027-01-02, on UNION-98; all four built again and Steward-framed the same day. L1b."
---

# What a stored function computes costs the build nothing

## Objective

A program that keeps functions in a list builds in time that follows its own size,
and the form of a call's arguments does not decide whether it builds.

## Fixed inputs

All four stand in `crates/ken-elaborator/src/omega_erasure/stored_functions.rs`. No
program answers wrongly.

1. **The build runs the program's computation.** `agree` asks the kernel whether
   calling each stored value is the function that stood in its place, and `convert`
   reduces both sides. With `λt. add_int (slow deep) (add_int t n)`, where `slow
   deep` takes 2^K steps:

   | K | 12 | 16 | 18 | 20 | 22 |
   |---|---|---|---|---|---|
   | processor time (22 and 20: report) | 2.1 s | 3.4 s | 6.9 s | 21 s | 84 s |

   With the same value bound in front of the `λ`, K = 18 takes 2.1 s.
2. **A computed second argument is refused.** `f 2 (add_int s 1)` and `f 2 (f 1 s)`,
   N0001 "callee is not a closure", if one function of the type computes before it
   takes its second argument. `let q = add_int s 1 in f 2 q` and `f 2 s` build.
   **Cause:** `call` writes `(λb. ..) arg` without a type, which the kernel cannot
   infer. A debug build of `ken` panics there. The Architect asked to be told if
   that `debug_assert!` fires (`evt_6b9f3ydheh82g`).
3. **Calls inside a second argument triple the program with each level.** Objects of
   `quiet_N`, three functions, N calls deep: 56,688 octets for 1, 82,848 for 2,
   391,456 for 4, 1,081,496 for 5. **Cause:** the ruling `evt_6b9f3ydheh82g`,
   "Calling", point 3, binds a later argument in front if it cannot fault, **or** if
   no `λ` of the type computes before it takes that argument. The code has only the
   second half. `between_N`, whose arguments can fault, grows as fast, and there the
   ruling leaves the argument in the arms.
4. **A chosen or computed function can be stored where it is written, but not once it
   has a name.** `let g : F = match .. in Cons F g ..` is refused, N0001; the match
   inside the `Cons` builds, and so does a helper that takes `g` as a parameter.
   **Cause** (report `evt_6m8m5ce5scmky`): `store` writes the value of a `let` again
   where the name is stored, and only a value that computes nothing. Otherwise it
   leaves the whole type out. For a parameter it makes the binding data. Somebody who
   stores a chosen function twice needs the name.
- **Programs:** `/workspaces/ken/tmp/stw-storedrun.gGMm/` (built again) and the
  four folders of the reports under `/workspaces/ken/tmp/adversary-scratch/` (copy
  them).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, before code.** For 1: what takes the place of a comparison that can run
  the program, and why it still holds that the program means the same. For
  `between_N`: a form whose size grows by a constant with each level and that keeps
  the order of faults, or the reason that there is none. Both go to the Architect.
- **AC-1.** The build of `in_the_function_22` takes at most twice the processor time
  of `in_the_function_12`.
- **AC-2.** `refused` and `nested_call` build and equal `ken run` for 0 to 3
  operands. The debug build does not panic.
- **AC-3.** The object of `quiet_N` grows by about the same from 2 to 4 as from 4 to
  6.
- **AC-4.** `named`, `named_twice` and `named_call` build and equal `ken run`. The
  value of the `let` is computed once, also if it is stored twice.
- **AC-5.** Each is a row that is red on the base. The order of faults in
  `rt_native_functions_in_a_list` stays. `tee` keeps its object, or the handoff says
  why it changed.
- **No program that builds today is refused.** CI is green.

## Stop

- The comparison in `agree` cannot be replaced without trusting the rewrite: say
  what it guards, and stop.

Checks: 4 fired: twelve of the reports' programs were built and timed here. 2 fired:
the only direct call of the kernel's `convert` in `omega_erasure` is the one in
`agree`; the two in `taken_apart.rs` are tests.
