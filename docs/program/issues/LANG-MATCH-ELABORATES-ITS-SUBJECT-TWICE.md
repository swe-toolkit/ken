---
id: LANG-MATCH-ELABORATES-ITS-SUBJECT-TWICE
title: "ken check elaborates the value that a match is made on twice, so it reports one open obligation as two, and its time doubles with each match nested there"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_10r1ga7d44zes, 2027-01-02, older than UNION-97; counted again and Steward-framed the same day."
---

# The subject of a match is elaborated once

## Objective

A call in the subject of a `match` leaves one obligation for each `requires` of its
type (`spec/20-verification/22-obligations.md` §1 and §2.3).

```ken
data T = A Int | B Int
fn g (n : Int) : T requires Equal Bool (leq_int n 5) True = A n
fn go (n : Int) : T = match g n { A a ↦ B a; B b ↦ A b }
```

## Fixed inputs

- **Open obligations** with the compiler of UNION-97: 2 for the program above, 1 if a
  `let` names `g n` first, 4 for a match in the subject of a match.
- **Time of `ken check`** (report): 0.8 s for 8 matches nested that way, 3.3 s for
  16. With names it stays at 0.8 s.
- **Cause, read and not yet proved by a changed compiler:**
  `crates/ken-elaborator/src/elab.rs`, near line 4060, infers the subject only to see
  whether its type is an inductive family. It drops the term and keeps the
  obligations. `check_match_dependent` infers the subject again.
- **Programs:** `/workspaces/ken/tmp/adversary-scratch/scrutinee-is-elaborated-twice/`
  (copy them); `deep.py N [let]` writes the timed ones.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** `match`, `bool_match` and `match_in_match` report one obligation for each
  written call, with its place. The four controls of the report stay at 1.
- **AC-2.** The time for 16 nested matches is at most 1.5 times that for 8.
- **AC-3.** What the first inference leaves behind besides obligations, such as
  solved holes and recorded effects, is named in the handoff, and a row shows that
  each is there once.
- **No error text changes** in the files that pin refusals of `match`
  (`lang_nested_pattern_ih_census`, and what a search for `infer_match` finds).
- CI is green.

## Stop

- The subject has to be checked against another type the second time: say where.

Checks: 4 fired: three programs run here, with 2, 1 and 4 open obligations. 3 fired:
no issue file names this.
