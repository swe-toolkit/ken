---
id: LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD
title: "A nested pattern before a field is still refused natively when the inner constructor has a field after the one that is split"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-ARGUMENT-EVALUATED-ONCE]
blocks: []
github: null
origin: "adversary evt_6wygtaceeq558, finding 1, on main c40304537. Steward-framed 2026-12-26."
---

# A pattern that splits a field of the inner constructor

## Objective

A match with a nested pattern builds natively and equals `ken run` when the inner
constructor has further fields after the one that is split. This finishes what
RT-NATIVE-NESTED-PATTERN-BEFORE-A-FIELD states for every such match.

## Fixed inputs (main `c40304537`)

Programs and `profile.json`:
`/workspaces/ken/tmp/adversary-scratch/nested-pattern-inner-field/`.

```ken
data E = A | B Bool Int
data S = MkS E Int
fn f (s : S) : Int =
  match s { MkS A y ↦ y; MkS (B True i) y ↦ add_int i y; MkS (B False i) y ↦ mul_int i 2 }
```

The refusal is N0001, "a closure cannot cross the boundary", when `E` is known only
at run time. `ken run` answers all the programs.

| Program | Change | Native |
|---|---|---|
| `s1`, `s5` | as above; `s5` reads none of the fields | refused |
| `s2` | `B Int Bool`, so the split field is last | builds, equal |
| `s3` | `B Bool`, one field | builds, equal |
| `s4`, `s6` | written as two or three matches | builds, equal |

- **Cause, by reading:** `apply_in_arms`
  (`crates/ken-elaborator/src/omega_erasure.rs:1879`) gives up when an arm does not
  bind all its fields. The arm of `B` stops at the nested match on `Bool`, so it
  binds one of two. The comment of the function names this limit.
- The same line refuses a match that answers a function (`M True _ ↦ λv. ...`) and
  is applied at once, if the outer constructor is known only at run time.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether the arguments go on into the inner
  match, or the missing fields are bound first, and what keeps the order in which a
  fault in `i` and in `y` is met. LANG-NATIVE-ARGUMENT-EVALUATED-ONCE changes the
  same file and what an argument costs, so the ruling is on its landed form.
- **AC-1.** `s1` and `s5` build and equal `ken run` on inputs that reach each arm;
  the four others stay green. The six are rows, and the two are red without the
  change.
- **AC-2.** Rows: an inner constructor with two fields after the split one; a split
  two levels deep; an arm that performs a write; and the match that answers a
  function, applied at once.
- **AC-3.** No arm is copied: the object of a form with eight inner constructors
  grows by a constant for each.

## Stop

- The repair would copy an arm's body for each constructor of the split field.
- A program that builds with the change differs from `ken run`, faults included.

Checks: 3 fired: `docs/program/issues/` searched for the refusal and the function; a
nested pattern on a recursive constructor has a node of its own
(RT-NATIVE-NESTED-SUBPATTERN-RECURSIVE-OUTER). 9 fired: the order, number and type
of the fields and the spelling were each changed alone by the adversary.
