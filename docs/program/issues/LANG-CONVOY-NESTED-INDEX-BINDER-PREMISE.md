---
id: LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE
title: "A nested index match whose enclosing function has a parameter typed over both scrutinees (p : Holds (feq n x y)) elaborates to core the kernel refuses with TypeMismatch. Make the route that takes a scrutinee-carrying context convoy build a well-typed motive"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_5gz9bkrz5rsk6 on LANG-CONVOY-NESTED-INDEX-SUCCESSOR-GOAL (bcafe0fa4). Pre-existing, identical at bcafe0fa4^. L1b language: elaborator gaps. Steward-framed 2026-12-17."
---

# A nested index match under a two-scrutinee parameter elaborates

## Objective

The nested `Fin n` match that `LANG-CONVOY-NESTED-INDEX-SUCCESSOR-GOAL`
made elaborate with its premise lambda-bound also elaborates when the
premise is a parameter binder. Spec 34 sections 3.2 and 3.2.1: a
well-formed dependent match elaborates, and a generated term the kernel
refuses is an elaborator defect. Today the elaborator emits ill-typed core
and the user sees a raw kernel `TypeMismatch`.

## Settled inputs

- **Reproducer** (on the `LOGIC`, `FIN`, `FEQ` preamble of
  `crates/ken-elaborator/tests/lang_convoy_nested_index_successor_goal.rs`):

  ```
  fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat =
    match x {
      FZero m ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero };
      FSuc m i ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero }
    }
  ```

  Reported result at bcafe0fa4 and its parent: `KernelRejected {
  TypeMismatch { expected: (Dg864 @2), found: (Dg864 (cg72 @6)) } }` at
  the inner `match y` of the `FZero` arm (`Fin n` against `Fin (Suc m)`).
  The goal is constant, so goal refinement is not involved.
- **Reported controls.** A binder that mentions only `x` or only `y`
  checks; no binder checks; a single match with the same binder checks;
  the same premise lambda-bound checks. Also refused: binder
  `p : Equal (Fin n) x y` with goal `Equal Nat n n`, and `feq_sound` with
  `p` as a binder and goal `Equal (Fin n) x y`.
- **Route.** `plan_coherent_frame_motive` (`elab.rs` near :6409) leaves a
  `NeedsEmptyConvoy` result whose convoy `carries_scrutinee` to the next
  route; that route builds the motive the kernel refuses. This is the
  reporter's reading; AC-0 confirms or replaces it.
- **Out of scope.** The `Refl` check not unfolding `Holds` in a single
  match (unchanged at the parent), and the predecessor's listed residuals.

## Acceptance

- **AC-0.** Reproduce at the build head; name the route that builds the
  refused motive and why `p`'s context convoy misplaces the inner index.
  If the cause is a spec gap, hard-stop to the Architect before building.
- **AC-1.** A test elaborates the reproducer and both refused controls
  above (inline source), each red at the base with the kernel mismatch.
  The `feq_sound` binder form checks and adds no trusted constant.
- **AC-2.** Reverting the fix reddens the AC-1 rows; name each row and
  assertion. A wrong-argument mutation of the `feq_sound` binder form is
  refused with a user error, not Internal and not accepted. The existing
  `LANG-CONVOY-*` and `LANG-INDEX-CONVOY-*` rows stay green; CI is green
  with `scripts/ci-read-sets.d/<test-stem>.tsv` rows for new tests.

## Stops

Hand back if the fix needs a kernel change or touches `catalog/`, or if
any source the base refused with a user error becomes accepted without
a named reason.

Checks: 4 fired: the obligation is the reporter's reproducer on a preamble
that exists on main (`LOGIC` :23, `FIN` :29, `FEQ` :36 of the named test);
the Steward did not reproduce it, AC-0 re-measures. 8 fired: "the kernel
no longer refuses" is also what skipping the convoy would produce, so AC-2
requires a wrong-argument mutation to stay refused.
