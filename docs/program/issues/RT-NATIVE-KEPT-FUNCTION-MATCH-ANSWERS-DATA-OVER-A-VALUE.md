---
id: RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-DATA-OVER-A-VALUE
title: "A native build refuses a program that built before, because a match that answers data with a number or a function as its parameter counts as one that native code cannot take"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-A-CHAR]
blocks: [RT-NATIVE-KEPT-FUNCTION-ANSWER-FIELD-DECIDED-BY-A-FIELD]
github: null
origin: "Adversary evt_1qfhfgwdx644e, hunt of UNION-36; repeated by the Steward the same hour, UNION-30 against UNION-36. A regression since bd6c93d03 (UNION-31). Steward-framed 2026-12-28."
---

# Data over a value is an answer that native code can take

## Objective

A match on a run-time value that answers data whose parameter is a value, such as
`Tag 3`, does not make a native build refuse the program or write a chain of calls
out.

## Fixed inputs (measured on `d118e0bd6`)

- With `data Tag (n : Int) : Type where { MkTag : Int → Tag n }` and a match that
  answers `Tag three` in the place of the `Char` in the row
  `a_char_beside_a_constant`, the build ends with N0001, "the argument at parameter 0
  of decl:native-program::twice is not a static lexical closure". Before UNION-31 it
  built.
- **The same for a parameter** that is a `Nat`, a constructor, a function or a type
  constructor. The control, a type as the parameter (`Ty Bool`), builds.
- **Native code takes these answers from the run:** without another constant in the
  program all of them build and equal `ken run`.
- **The chain** of `a_chain_over_a_char_is_kept` with `Tag three` has 6,819,248
  octets and takes 14.3 s, against 232,864 octets and 3.9 s for the `Char`.
- **Cause, from reading only:** `need_of_type` in
  `crates/ken-elaborator/src/omega_erasure/kept_functions.rs` asks about every
  argument that stands for a parameter of the family as if each were a type. A
  number, a constructor or a function is none, and ends in `Need::Constant`.
- **Programs and runner:**
  `/workspaces/ken/tmp/adversary-scratch/data-with-a-value-as-parameter/run.sh`
  (about two minutes); the other rows and the chain:
  `/workspaces/ken/tmp/adversary-scratch/u36/fx.py CASE beside|run|chain`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which arguments of a family are asked about. A
  parameter that a field's type applies or holds as a function must still count, if
  native code refuses that value from the run; one program for each kind that stays
  outside.
- **AC-1.** Rows for a number, a constructor, a function and a type constructor as
  the parameter: they build and equal `ken run`. The chain keeps its functions.
- **AC-2.** The rows of `rt_native_kept_function_match_answer` and of
  `rt_native_pure_function_compiled_once` stay as they are. No example loses a kept
  function.
- **Mutation.** The rule of today turns each row of AC-1 red. CI is green.

## Stop

- A type is accepted whose run-time value native code refuses.

Checks: 7 fired: each refused program differs from a building one in one type. 3
fired: no issue names data with a value as its parameter.
