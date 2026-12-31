---
id: LANG-NATIVE-RECURSIVE-FUNCTION-PASSED-BY-NAME
title: "Ordinary code is refused natively: a recursive function that is passed on by its name, although the same call with a lambda around it builds"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-FUNCTION-PARAMETER-FORWARDED]
blocks: [LANG-NATIVE-CHOSEN-FUNCTION-LOSES-ITS-FAULT]
github: null
origin: "foundation-implementer 2026-12-29, evt_znng9xth2n3n (CAT-COLLECTIONS-BALANCED-MAP). Steward-reproduced and framed 2026-12-29. L1b."
---

# A recursive function, passed by its name

## Objective

`get key leq table`, where `leq` is the name of a recursive function, builds natively
like `get key (λa b. leq a b) table`, and equals `ken run`.

## Fixed inputs (compiler of UNION-48)

Programs in `/workspaces/ken/tmp/stw-recname.8K1o/`; `get` walks a tree and hands its
function parameter on to itself.

| program | what is passed | `ken run` | native |
|---|---|---|---|
| `param` | `nleq`, a recursive comparison of two `Nat` | `none` | `N0001`, "the argument at parameter 2 of ...get is not a static lexical closure" |
| `param_eta` | `λa b. nleq a b` | `none` | `none` |
| `param_flat` | a comparison that does not call itself, by name | `zero` | `zero` |

- **In this table it is the recursion of the function that is passed**, not the way
  it is passed. The checker unfolds a name that is not recursive.
- **A function that is chosen has the same refusal** (compiler of UNION-53, programs
  in `/workspaces/ken/tmp/stw-choicename.x6NY/`). In `bare`, `g` is a choice between
  `λy. y` and `λy. add_int y (1 : Int)`, and it is used once, as `map g xs`:
  refused with `N0001` in the words of the table. In `eta`, `map (λz. g z) xs` builds
  and equals `ken run`. Neither function calls itself.
- **A primitive given by its bare name** has the same refusal, without a recursive
  function (compiler of UNION-64, programs in
  `/workspaces/ken/tmp/stw-dict.VWIu/`). `fnpar` calls `sorted Int leq_int xs`,
  where `sorted` hands its function on to itself. `fnlam` with `λx y. leq_int x y`
  and `fnfn` with a function of the program are right.
- **So has a dictionary with one field that is a bare primitive:** `f1`, with
  `before = leq_int`. `f1lam` and `f1fn` are right. A class with two plain fields is
  another package, `LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON`.
- `RT-NATIVE-FUNCTION-PARAMETER-FORWARDED` (merged) lets a parameter be handed on.
  `LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON` is about functions that perform.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the name should become a function value.
- **AC-1.** `param` builds and equals `ken run`, with one and with two arguments. So
  do `fnpar`, `f1` and `onlyput`.
  Rows also for the name under a `let`, in a field of a record, and as the answer of
  a choice between two such names.
- **AC-2.** A recursive function with too few arguments given in front, for example
  `at_most limit`, builds in the same places or is refused by its present text.
- **AC-2a.** `bare` builds and equals `ken run`, with a choice made while the program
  runs, for both answers of the choice.
- **AC-3.** The programs of `examples/` that build natively give the same objects.
- **Mutation.** The new step off: AC-1 is refused again. CI is green.

## Stop

- The repair would compile the passed function once for each place that names it.

Checks: 4 fired: the three programs were run and built here. 9 fired: `param_flat`
differs from `param` in the recursion of the function alone.
