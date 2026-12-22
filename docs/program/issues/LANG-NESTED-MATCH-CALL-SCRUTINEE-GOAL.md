---
id: LANG-NESTED-MATCH-CALL-SCRUTINEE-GOAL
title: "A match on a call such as leb x y, placed inside another match, does not refine the goal, so a valid proof by cases is refused with K0004. The same match at the top level checks"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NESTED-ARM-SCRUTINEE-NAME]
blocks: []
github: null
origin: "Architect evt_421fgjhsmnphf, from language-implementer's measurement in evt_47dbv2h7ag2zq. Reproduced by the Steward on the e60f526ca compiler. L1b language: elaborator gaps. Steward-framed 2026-12-22."
---

# A nested match on a call refines the goal

## Objective

Splitting on a call refines the goal the same way inside another match as at
the top level.

## Fixed inputs (run by the Steward on the `e60f526ca` compiler)

- **Refused with `K0004`,** a kernel `TypeMismatch`:

  ```ken
  fn neg (b : Bool) : Bool = match b { True ↦ False; False ↦ True }
  fn leb (x : Nat) (y : Nat) : Bool = match x { Zero ↦ True; Suc a ↦ match y { Zero ↦ False; Suc b ↦ leb a b } }
  theorem f (n : Nat) (x : Nat) (y : Nat) : Equal Bool (neg (neg (leb x y))) (leb x y) =
    match n { Zero ↦ match (leb x y) { True ↦ Proved; False ↦ Proved }; Suc m ↦ match (leb x y) { True ↦ Proved; False ↦ Proved } }
  ```

- **These check:** the split on `leb x y` with no match on `n`; the split on
  `leb x y` outside with `match n` inside; the split moved to its own lemma.
  With `p` a parameter, the nested split on `p i` checks too (Architect, not
  rerun).
- **Likely cause, read and not traced:** the outer arm's goal passes through
  `simplify_branch_goal_unguarded` (`elab.rs`), which unfolds `leb x y`. The
  inner match then looks for the call as written and does not find it.
- **Met before:** the three symptoms in `CAT-ARGPARSE-LAWS` were worked around
  with a rule on what a law may split on.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the traced cause and the repair. Keeping
the goal folded is the obvious repair and could break matches that need the
unfolding, so AC-0 includes a run over every `catalog/` package and every
indexed-match test binary with the proposed repair in place. Then the repair.

## Acceptance

- **AC-1.** The program above checks, and so does its form with `leb x y`
  split two matches deep. `trusted_base()` is unchanged. Reverting the repair
  brings back `K0004`.
- **AC-2.** The same program with the false goal
  `Equal Bool (neg (neg (leb x y))) True` is still refused, in the `False` arm.
- **AC-3.** No catalog package or landed test changes result; CI is green.

## Stop

- The repair needs a kernel change.
- A landed proof depends on the unfolding that the repair removes. Report the
  proof; do not edit it.

Checks: 4 fired: the program is checked Ken source, run with four variants.
8 fired: the false goal is also refused today, so AC-2 asks for the arm, which
the present refusal does not single out.
