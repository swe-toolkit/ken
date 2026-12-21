---
id: LANG-CONVOY-PARAMETER-PREMISE-ARROW-GOAL
title: "A nested index match under a two-scrutinee parameter premise is still refused by the kernel with TypeMismatch when the declared result is a Pi (even Nat → Nat). Extend the binder-premise repair to the return-telescope arm"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_5q7n9z5r1y9y4 on LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE (11dc61db3): sibling arm of the landed repair. L1b language: elaborator gaps. Steward-framed 2026-12-21."
---

# A parameter premise with an arrow goal elaborates

## Objective

`LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE` made a nested `Fin n` match
elaborate when an enclosing parameter is typed over both scrutinees and
the declared result is not a Pi. The same program with an arrow result
still elaborates to core the kernel refuses. Spec 34 sections 3.2 and
3.2.1: a well-formed dependent match elaborates, and a generated term the
kernel refuses is an elaborator defect. Close the return-telescope arm
of the same planner.

## Settled inputs

- **Reproducer** (on the `LOGIC`, `FIN`, `FEQ` preamble of
  `crates/ken-elaborator/tests/lang_convoy_nested_index_binder_premise.rs`):

  ```
  fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y))
      : Nat → Nat =
    match x {
      FZero m ↦ match y { FZero _ ↦ λk. k; FSuc _ j ↦ λk. k };
      FSuc m i ↦ match y { FZero _ ↦ λk. k; FSuc _ j ↦ λk. k }
    }
  ```

  Reported at 11dc61db3 and its parent: `KernelRejected TypeMismatch {
  expected: (Dg864 @2), found: (Dg864 (cg72 @6)) }` at the first inner
  match, the pre-repair signature of the predecessor's reproducer.
- **Reported rows, all refused at 11dc61db3:** goal
  `Holds (feq n x y) → Nat`; goal `Equal (Fin n) x x → Nat`; goal
  `Equal Nat n n → Equal Nat n n` with arms `λe. e`. The twin with `k` as
  a parameter and goal `Nat` checks.
- **Route.** `elab.rs` at 11dc61db3: `casts_convoy: !return_telescope &&
  ...` (:6099) and the kept ambient goal when `return_telescope` holds
  (:5900, :6018) send a Pi goal with a parameter convoy to the route the
  predecessor repaired only for the non-Pi case; the Pi arm widened at
  :5711 is the one that fails. This is the reporter's reading; AC-0
  confirms or replaces it.
- **Out of scope.** `Refl` refused with "Refl expects an `Eq`-shaped
  goal" in indexed-match arms (reproduces with no premise).

## Acceptance

- **AC-0.** Reproduce at the build head and name the repair: extend the
  kept-index cast to the return-telescope class, or another construction
  the Architect rules. A planner refusal with an internal-class error is
  not acceptance: the reproducer is a valid program.
- **AC-1.** A test elaborates the reproducer and the three reported rows
  (inline source), each red at the base with the kernel mismatch.
- **AC-2.** Reverting the fix reddens the AC-1 rows; name each row and
  assertion. The suite's negative helper no longer accepts the
  motive-shaped `TypeMismatch` as a user refusal: a negative row asserts
  its refusal span or excludes that mismatch. The existing
  `LANG-CONVOY-*` and `LANG-INDEX-CONVOY-*` rows stay green; CI is green
  with `scripts/ci-read-sets.d/<test-stem>.tsv` rows for new tests.

## Stops

Hand back if the fix needs a kernel change or touches `catalog/`, or if
any source the base refused with a user error becomes accepted without
a named reason.

Checks: 4 fired: the obligation is the reporter's reproducer on a preamble
that exists on main (`LOGIC` :22, `FIN` :28, `FEQ` :35 of the named
test); the cited `elab.rs` lines :5711, :5900, :6018, :6099 read as
reported at 11dc61db3; the Steward did not run it, AC-0 re-measures.
7 fired: this frame exists because the predecessor's criterion was not
run on its return-telescope sibling. 8 fired: the negative helper accepts
the pre-repair failure output, so AC-2 tightens it.
