---
id: RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-A-CHAR
title: "A native build refuses a program that built before, because a match that answers a Char or a record with a proof counts as one that native code cannot take"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-KEPT-FUNCTION-WITH-A-RUN-TIME-MATCH]
blocks: [RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-DATA-OVER-A-VALUE]
github: null
origin: "Adversary evt_9cwhqzefdwmd, hunt of UNION-31. A regression since 98ecf6384. Steward-framed 2026-12-28."
---

# A Char is an answer that native code can take

## Objective

A match on a run-time value that answers a `Char`, or a record with a proof in it,
does not make a native build refuse the program or write a chain of calls out.

## Fixed inputs (measured on `bd6c93d03`)

- **Refused with N0001:** `char-in-one-record` and `proof-in-one-record`. Both build
  on `98ecf6384` and equal `ken run`. The refusal names parameter 0 of `twice`, "is
  not a static lexical closure".
- **They build with one change:** the match answers an `Int`; the flag and the number
  are two parameters; `f0` is small.
- **A chain of seven functions** over such a match takes 14.2 s and 6.8 MB, against
  4.2 s and 0.23 MB with an `Int` in its place.
- **Cause, from reading only:** `match_answer` in
  `crates/ken-elaborator/src/omega_erasure/kept_functions.rs` gives the need for a
  constant to every answer that `plain` does not accept. `plain` accepts primitive
  types and data types. A `Char` is a pair of a number and a proof, and an equation
  is neither.
- **Programs and runner:**
  `/workspaces/ken/tmp/adversary-scratch/constant-beside-a-character-in-one-record/`
  (`gen.py`, `run.sh KEN LIB_A [NAME...]`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What `plain` accepts instead: the types whose
  values native code takes from the run, with a proof counted as nothing. One line
  for each kind of type that stays outside, with a program that native code refuses.
- **AC-1.** Rows for `char-in-one-record`, `proof-in-one-record` and `chain-char`:
  they build and equal `ken run`. The chain keeps its functions.
- **AC-2.** The rows of `rt_native_pure_function_compiled_once` and of the package it
  depends on stay as they are. No example loses a kept function.
- **Mutation.** The rule of today turns each row of AC-1 red. CI is green.

## Stop

- A type is accepted whose run-time value native code refuses.

Checks: 7 fired: each control differs from the refused program in one point and
builds. 3 fired: no row and no issue names a `Char` as the answer of a match.
