---
id: LANG-NESTED-PATTERN-REFINED-RESULT
title: "A match with a nested pattern is refused with K0004 when its result type mentions the matched list. The same match written flat is accepted"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NESTED-ARM-OUTER-NAME-AFTER-INNER-SPLIT]
blocks: []
github: null
origin: "foundation-implementer evt_509kk84ymdht6, on RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES. Reproduced by the Steward at bda82a246. Steward-framed 2026-12-23."
---

# A nested pattern and its flat form refine the result alike

## Objective

Writing `Cons (MkEntry k v) rest` in place of `Cons p rest` and a second match
on `p` does not change whether a program checks.

## Fixed inputs (run on a `bda82a246` compiler)

```ken
data Entry = MkEntry Int Int
fn P (xs : List Entry) (r : Int) : Prop = Equal Int r r
fn pick (xs : List Entry) : { r : Int | P xs r } =
  match xs { Nil ↦ 0; Cons (MkEntry k v) rest ↦ match eq_int k 1 { True ↦ 7; False ↦ div_int 10 v } }
```

- Refused: `K0004`, a kernel `TypeMismatch` at the match, expected a list type
  and found `Int`.
- With `Cons p rest ↦ match p { MkEntry k v ↦ ... }` it checks and leaves the
  three obligations open, which is right.
- With the plain result type `Int` the nested form checks.
- The cause has not been looked for.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the traced cause. Then the repair.

## Acceptance

- **AC-1.** The program above checks, with the same three obligations as its
  flat form. So do the same program with a tuple pattern, with a pattern two
  constructors deep, and any other dependent result whose flat form checks.
- **AC-2.** A refinement that is false in one arm is still an unproved
  obligation in that arm, stated over the arm's own variables.
- **AC-3.** Reverting the repair fails AC-1's first row.

## Stop

The repair needs a kernel change.

Checks: 8 fired: the flat twin and the plain result type both check, so the
refusal needs the two together. 3 fired: no open issue file covers it.
