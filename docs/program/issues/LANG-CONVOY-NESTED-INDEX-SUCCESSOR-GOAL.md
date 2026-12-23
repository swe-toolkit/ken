---
id: LANG-CONVOY-NESTED-INDEX-SUCCESSOR-GOAL
title: "A proof that matches two Fin n arguments, one nested inside the other, is refused with E0060 Internal(\"large index convoy successor goal is ill-typed\") although the source is well formed. Make the nested index convoy build a well-typed successor goal"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Language finding from CAT-VECTOR-FIN-DECEQ AC-1, routed by the Architect in evt_5cfgh47959v8p and handed over by the foundation leader in evt_72hm7fr2pqk7r (thr_1sh7n8hwer71c). L1b language: elaborator gaps that block L3. Steward-framed 2026-12-17."
---

# A nested index match in a proof elaborates

## Objective

A well-formed dependent match on two arguments of the same indexed
family, with the second match nested in each arm of the first, elaborates
in a theorem as spec 34 sections 3.2 and 3.2.1 promise. Today it is
refused by an internal error raised from a generated goal.

## Settled inputs

- **Error site.** `build_index_equation_convoy_body` (`elab.rs` from :5648)
  raises `Internal("large index convoy successor goal is ill-typed: {error:?}")`
  at :5987. The reported mismatch is
  `TypeMismatch { expected: (D… @3), found: (D… @7) }`: two de Bruijn positions
  for what should be one index variable.
- **Reproducer** (foundation, file
  `/workspaces/ken/tmp/fi-findeq/convoy_internal_repro.ken`, sha256
  `0f3c1686b206193873068f692551186f723a714f28ca184c85857f4967de7ae3`; run with
  the catalog root at the build head):

  ```
  import Core.Classes.LawfulClasses (IsTrue)
  import Core.Logic.Transport (cong)
  import Data.Vector.Vector (Fin, FZero, FSuc)

  fn feq (n : Nat) (x : Fin n) (y : Fin n) : Bool =
    match x {
      FZero m ↦
        match y {
          FZero _ ↦ True;
          FSuc _ j ↦ False
        };
      FSuc m i ↦
        match y {
          FZero _ ↦ False;
          FSuc _ j ↦ feq m i j
        }
    }

  theorem feq_sound (n : Nat) (x : Fin n) (y : Fin n) : IsTrue (feq n x y) → Equal (Fin n) x y =
    match x {
      FZero m ↦
        match y {
          FZero _ ↦ λp. Refl;
          FSuc _ j ↦ λp. absurd p
        };
      FSuc m i ↦
        match y {
          FZero _ ↦ λp. absurd p;
          FSuc _ j ↦ λp. cong (Fin m) (Fin (Suc m)) i j (FSuc m) (feq_sound m i j p)
        }
    }
  ```

- **Workaround in use.** `CAT-VECTOR-FIN-DECEQ` splits the proof into
  two lemmas, so this WP does not block it. The catalog keeps the split
  form; this WP changes no `catalog/` file.
- **Precedent.** `LANG-INDEX-CONVOY-IMPOSSIBLE-ARM-LEVEL` fixed another
  ill-typed generated term in the same builder. Read it for the builder's
  shape, not as the cause.

## Acceptance

- **AC-0.** Reproduce at the build head and name the cause: which convoy layer
  builds the successor goal, and why the outer match's index and the inner
  match's index land at different positions. Run two controls: `feq` alone
  checks; the inner match on `y` by itself, with `x` fixed, in a theorem. If the
  cause is a spec gap rather than an elaborator defect, hard-stop to the
  Architect before building.
- **AC-1.** A test elaborates the reproducer's `feq_sound` (inline source; no
  `/workspaces/ken/tmp` path) and is red at the base with the E0060 Internal
  message. Rows for the `FZero`/`FSuc` cross arms and the recursive arm each
  check. A second family with a non-`Nat` index or two indices gets one row, so
  the fix is not keyed on `Fin`.
- **AC-2.** Reverting the fix reddens the AC-1 rows. Name each row and
  assertion. The existing convoy suites (`LANG-CONVOY-*` and
  `LANG-INDEX-CONVOY-*` rows) stay green.
- **AC-3.** Every new test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stops

Hand back if:
- the fix accepts an ill-typed source (a mutation of the reproducer with a
  wrong `cong` argument must still be refused, with a user error and not
  Internal);
- the fix needs a kernel change, or touches `catalog/`.

Checks: 4 fired: the obligation is the reproducer itself, copied in full
and checksummed. The local binaries predate main (release 11-15, debug
12-08) and cannot resolve the catalog root, so the Steward did not
reproduce it; AC-0 re-measures at the build head. 8 fired: "no Internal"
is also what a fix that skips the convoy check would produce, so the stop
requires a wrong-argument mutation to stay refused.

## Residuals

Measured at the base `88768b7d0` and at the candidate. Each is refused with
a user error at both, or at the candidate where the base raised E0060
Internal. None is accepted wrongly.

- **Two indices.** `build_index_equation_convoy_body` declines a family with
  more than one index. For `Two : Nat → Nat → Type` with a recursive field, the
  Boolean comparison written like `feq` is itself refused with K0014, so no
  soundness proof is reachable. The Adversary reports the same for a plain
  function to `Nat` that matches `Tw n (Suc m)` (`evt_5634fryxfvbxq`, not
  repeated here).
- **An index type without `Nat`'s shape.** The same proof over a family indexed
  by `data Shape = Ground | Up Shape | Fork Shape Shape` is refused with K0004.
  The AC-1 second family, indexed by `data Level = Ground | Up Level`, checks.
- **A `Type`-valued goal.**
  `fn t (n : Nat) (x : Fin n) (y : Fin n) : Equal (Fin n) x y → Bool`, matching
  `x` and then `y`, is refused with K0004. The goal is not a proposition, so the
  index equation is not used.
- **A local proof about the inner argument.** With
  `let k : Equal (Fin (Suc m)) y y = Refl` around the inner match, a goal that
  mentions both `x` and `y` is refused with K0004 (E0060 at the base). Its
  convoy carries `y`, so it cannot be emptied. Goals that do not mention `x`
  check.
- **A local alias is opaque.** `let k : Fin m = i in` followed by
  `(Refl : Equal (Fin m) k i)` is refused with E0038, with or without an inner
  match. This is not part of this defect.
- **The substitution direction is pinned by the generated term only.** Forcing
  the substitution reddens 10 of the 11 new rows. Forcing the cast
  (`keeps_index = !conflicting_equation`) reddens one row,
  `inner_goal_moves_to_an_index_no_outer_field_uses`, which inspects the stored
  proof and is labelled a transition sentinel. It changes no acceptance result
  on any measured population: `dependent_match_coherent_frame_acceptance` 9/9,
  the nine other binaries that reach the builder, 281 filtered `--lib` rows,
  `ken check` over 578 `.ken` and `.ken.md` files in `catalog/`, `examples/`,
  `conformance/` and the CLI fixtures, and 104 probe sources. No measured source
  needs the substitution arm, but that is not shown to hold in general. The arm
  is kept because spec 34 section 3.2.1 requires goal refinement wherever it is
  well typed.

## Plans that changed while staying green

Both populations are matches in `lang_convoy_embedded_sentinel_under_binder`,
whose 7 tests pass. In each, the goal's telescope has nothing to substitute.

- **Seven matches move from the ordinary plan to the cast goal.** They have
  no context convoy. At the base the builder returned `Ok(None)` for them;
  the Architect's AC-0 ruling sends this case to the cast and rules out
  `Ok(None)`. Their generated term changes.
- **Eight matches still decline this route, as at the base.** Their context
  convoy carries the scrutinee, so it cannot be emptied.

No other match that keeps its index was found in the other existing binaries
run, the 281 filtered `--lib` rows or the 578 corpus files.
