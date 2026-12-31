---
id: LANG-NATIVE-CHOSEN-FUNCTION-GETS-A-CONSTANT
title: "Ordinary code is refused natively: a function that is chosen while the program runs and taken out of a data value is called once, with constants only"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Found by language-implementer in LANG-NATIVE-PAIR-BEHIND-A-LET (evt_4kggjwr744fh6). Measured and Steward-framed 2026-12-30. L1b."
---

# A chosen function that gets a constant

## Objective

This ordinary program builds natively and equals `ken run`:

```ken
data Fn = MkFn (Int → Int)
fn boxed (a : List Bytes) : Fn =
  match a { Nil ↦ MkFn (λp. add_int p 50); Cons _ _ ↦ MkFn (λp. p) }

match boxed a { MkFn f ↦ f 4 }
```

## Fixed inputs

Compiler with both candidates of LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON; `lit`
was also run on the one of `91d11e502` and is refused there too. Each program ran
with 0 to 3 arguments. The refusal is N0001, "a closure cannot cross the boundary".
Programs, `bash run.sh KEN LIB.a NAME`: `/workspaces/ken/tmp/stw-constarg/`.

| The arm `MkFn f ↦ …` | Native |
|---|---|
| `f 4` (`lit`), also with the match in a function of its own (`pass`) | refused |
| `let k : Int = 4 in f k` (`z_let`), `f (add_int 3 1)` (`z_add`) | refused |
| `f (add_int 3 (len a))` (`run`) | right |
| two calls: `f 4` and `f 5` (`z_twolit`), `f 4` and `f (len a)` (`two`) | right |
| two arguments, one from the run, in either place (`z_mixed`, `z_mixed2`) | right |
| `f` is not used (`z_unused`) | right |
| the function chosen without a data value around it (`direct`) | right |

- **What separates them:** one call, and nothing from the run among its arguments.
  This is read off the table, not traced in the compiler.
- **Not the same as** LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER: there
  the two choices use two constructors.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, to the Architect before code.** Which step treats a call with constants
  alone in another way, and the form of the repair.
- **AC-1.** The four refused programs are rows that build and equal `ken run` for 0
  to 3 arguments. So are three more forms: a constant record as the argument; a
  chosen function that divides by its constant argument zero, which faults in both
  lanes only when it is chosen; a chosen function under a handler type with a name of
  its own.
- **AC-2.** The right programs of the table stay right, and the objects of the
  examples that build today do not change, or the handoff names each change.
- **Mutation.** Without the repair AC-1 is red with N0001. CI is green.

## Stop

- The repair would need a native form for a function value that is stored.

Checks: 9 fired: constant against run-time argument, one call against two, and a data
value against none were each measured. 3 fired: the issue files were searched for the
text of the refusal; three open orders hold it, none with this shape.
