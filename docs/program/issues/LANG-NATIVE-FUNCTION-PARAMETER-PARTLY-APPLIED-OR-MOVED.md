---
id: LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED
title: "Ordinary code is refused natively: a function parameter that performs is handed on partly applied, or in another place of a recursive call"
status: active
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON, LANG-NATIVE-LIBRARY-FUNCTION-COMPUTES-BETWEEN-ITS-ARGUMENTS, LANG-NATIVE-CHOSEN-FUNCTION-LOSES-ITS-FAULT, LANG-NATIVE-KEPT-CHOICE-HIDES-A-FAULT]
blocks: []
github: null
origin: "Adversary evt_69km18ejahjfn, beside LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON (UNION-65). Steward-framed 2026-12-30. L1b."
---

# A function parameter, partly applied or moved

## Objective

A program that hands on a function parameter partly applied, or in another place of a
recursive call, builds natively as its twin with a lambda does.

## Fixed inputs (compiler of UNION-65)

All functions here perform. `k` and `l` are the caller's own parameters. Programs and
`run.sh KEN STATICLIB [NAME...]`:
`/workspaces/ken/tmp/adversary-scratch/function-parameter-partly-applied-or-swapped/`.

| Program | The call | Native | Twin with a lambda |
|---|---|---|---|
| `part` | `inner (Suc Zero) n (l 5)`, where `l` takes two arguments | E0079 `host_answer_member_not_performed` | builds |
| `choice` | `inner … (match leq_int n 1 { True ↦ l 5; False ↦ l 6 })` | the same | builds |
| `swap` | `p` calls itself: `p s (add_int n 1) l k` | N0001, "parameter 2 of …::p is not passed unchanged at a recursive call" | builds |
| `both` | `p s (add_int n 1) l l` | the same | builds |
| `grow` | `p s n l (λx. say b"g " (k (add_int x 1)))` | the same | builds with `λx. l x` |

- `ken run` answers rightly in all ten programs, for 0 to 3 arguments.
- **`part` and `choice`:** `passes_certified_formal`
  (`crates/ken-elaborator/src/erasure.rs`) takes a bare variable only.
- **`swap`, `both`, `grow`:** they pass that step and are refused in the planner
  (`closure_arguments.rs`), which takes the same change behind a lambda.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The five programs build and equal `ken run` for 0 to 3 arguments, in
  output and exit code.
- **AC-2.** An argument that is given early and can fault, as in `l (div_int 5 n)`,
  faults where `ken run` does, also if the function is never called. A row shows that
  it is computed once.
- **AC-3.** Rows for three functions that change places in a circle, and for a
  function that is handed on unchanged beside one that moves.
- **AC-4.** The programs of `examples/` that build natively give the same objects.
- **Mutation.** Without the new step AC-1 is red. CI is green.

## Stop

- The number of compiled copies of a function grows with the depth of the recursion.

Checks: 7 fired: the ten programs are the Adversary's, with their output in
`u65.txt`. 3 fired: the issue files were searched for both refusals; the frames on a
loop that ignores its step and on a partial call in a `let` have other causes.
