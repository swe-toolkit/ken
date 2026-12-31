---
id: LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON
title: "Ordinary code is refused natively: a function that calls itself hands on the dictionary of a class with two plain fields"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LANG-NATIVE-PAIR-BEHIND-A-LET]
github: null
origin: "language-implementer evt_658wkhzec7kk8, seen in LANG-NATIVE-LIBRARY-CLASSES. Measured and Steward-framed 2026-12-30. L1b."
---

# A dictionary of two fields, handed on

## Objective

A recursive function that takes a class dictionary and hands it to its own next call
builds natively, for a class with any number of plain fields.

## Fixed inputs (compiler of UNION-64)

```ken
class Before a { before : a → a → Bool ; other : Int }
instance Before Int { before = λx y. leq_int x y ; other = 7 }

fn put (a : Type) (d : Before a) (x : a) (xs : List a) : List a = match xs {
  Nil ↦ Cons a x (Nil a); Cons y ys ↦ match d.before x y {
    True ↦ Cons a x (Cons a y ys); False ↦ Cons a y (put a d x ys) } }
```

`sorted a d xs` puts each element in its place with `put` and calls itself with `d`.
Programs and `b.sh NAME`: `/workspaces/ken/tmp/stw-dict.VWIu/`. `ken run` answers
rightly in all of them.

| Program | Native |
|---|---|
| `f2lam`, above; `f3`: three fields | refused |
| `nums`: two numbers and no function in the class | refused |
| `f1lam`, `f1fn`: one field | right |
| `f2norec`: two fields, and the function does not call itself | right |
| the catalog's `Ord`, one operation and four laws | right |

- **The refusal** is E0075, "stale field identity/order for … Before: missing package
  record/Sigma metadata", for `main`.
- **Where:** `structural_sigma_type` and `checked_record_sigma_view` in
  `crates/ken-elaborator/src/checked_core.rs`. The first one does not unfold an
  applied name, since it may be a class and "the package does not say which names
  are classes".
- **Not in this package:** a primitive such as `leq_int`, given by its bare name as a
  field, is refused with N0001. `LANG-NATIVE-RECURSIVE-FUNCTION-PASSED-BY-NAME` has
  that one.

**Two causes** (AC-0, `evt_55g8mqfnmdmd7`; ruled in `evt_5peyjdqs0b29y`):

- the search for the pair behind a type stops at a name with arguments, so `Pair Int
  Bool` handed on is refused too;
- a pair that holds a function cannot be an argument of a recursive function, also
  when it is a plain `record`. A function that is handed on and never called is
  refused as well.

If a fixed input is false on the landed base, stop and report the mismatch.

## Two candidates, one package

1. The first cause, with the two readers that the ruling names. It lands alone.
2. The parts of such a pair become arguments, and the planner admits a function that
   nothing calls. The package closes with it.

## Acceptance

- **AC-0 (Architect), before code.** What the native build reads to know the fields
  of a class at a type, and why one field works without it.
- **AC-1, candidate 1.** `nums`, `Pair Int Bool` handed on and a pair type of the
  program's own build and equal `ken run` for 0, 1 and 2 arguments. So do a pair
  chosen by a match, one that changes at each call, and a number with a proof.
- **AC-1, candidate 2.** So do `f2lam`, `f3` with its two primitives written as λ, a
  class with a law first, a class with a law between two operations, the plain
  `record` with a function and a number, and the other rows of the ruling's table. A
  dictionary that changes from call to call builds. One with a function in it that is
  chosen at run time stays refused, with a row.
- **AC-2.** The same `sorted` exported by a compiled library sorts with a class and
  an instance of the program.
- **AC-3.** The programs of `examples/` that build natively give the same objects.
- **Mutation.** Two fields exchanged turns AC-1 red. CI is green.

## Stop

- A field would be found by its name and not by its place and class.

**Not here:** a class whose field is a primitive by its bare name
(`LANG-NATIVE-RECURSIVE-FUNCTION-PASSED-BY-NAME`), and a fold that answers its type
parameter (`LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-ITS-TYPE-PARAMETER`).

Checks: 7 fired: 18 programs were tried here; the number of plain fields and the
recursion separate the refused ones. 3 fired: the issue files were searched for the
refusal's text; the two that hold "stale_field_identity_order" have another reason.
