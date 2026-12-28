# J endpoint comparison

Format: `../../README.md`.
Spec: `spec/40-runtime/42-evaluation.md` §3.2 and §4 at exact tip
`1a895d4f28ed7a1d25225b5fcda60bb14f714410`;
`spec/10-kernel/15-identity.md` §4.1–§4.3;
`spec/10-kernel/18a-primitive-registry.md` §5.2.

## runtime/evaluation/j-stuck-endpoints-compare-when-required

- promise class: durable host-behavior invariant.
- given: Elaborate these declarations and evaluate each constant with the
  reference interpreter. The endpoint equations are postulated so each `J`
  has its stated equality evidence.

  ```ken
  data Whole : Int → Type where {
    MkWhole : (k : Int) → Whole k
  }

  data Kept a = MkKept Nat

  fn kept (t : Type) (value : Kept t) : Nat =
    match value { MkKept n ↦ n }

  fn six_over (k : Int) : Int = div_int 6 k
  fn six_via_sum (k : Int) : Int = div_int (add_int 2 4) k
  fn seven_via_sum (k : Int) : Int = div_int (add_int 3 4) k

  const one : Nat = Suc Zero
  const nought : Int = 0

  axiom matching_stuck_sides :
    Equal Int (six_over nought) (six_via_sum nought)

  axiom differing_stuck_sides :
    Equal Int (six_over nought) (seven_via_sum nought)

  const dependent_matching : Nat =
    kept (Whole (six_via_sum nought))
      (J
        (λz _. Kept (Whole z))
        (MkKept (Whole (six_over nought)) one)
        matching_stuck_sides)

  const dependent_differing : Nat =
    kept (Whole (seven_via_sum nought))
      (J
        (λz _. Kept (Whole z))
        (MkKept (Whole (six_over nought)) one)
        differing_stuck_sides)

  const regular_motive_control : Nat =
    J (λz _. Nat) one differing_stuck_sides
  ```

- expect: `dependent_matching` reduces to `Suc Zero`, the moved base `one`;
  `dependent_differing` leaves the transport undecided, not a `Nat` value or a
  division-by-zero runtime fault; `regular_motive_control` reduces to
  `Suc Zero`, the base. No diagnostic spelling or process exit number is
  pinned.

- controls: Both dependent rows use the same index-dependent motive and
  base. Their endpoint syntax differs in each row. `six_over nought` and
  `six_via_sum nought` evaluate to the same stuck `div_int` with operands `6`
  and `0`; `seven_via_sum nought` evaluates to that operation with operand
  `7`.
  The regular-motive control reuses the differing equation and base, changing
  only to an index-independent motive.
- why: Endpoint comparison is required for the dependent motive. Stuckness
  alone is not agreement: matching operations with agreeing operands permit
  transport, while differing operands leave it undecided. The
  index-independent motive is regular without comparing its endpoints.
- gap: This does not pin native behavior for a postulated false equation.

## runtime/evaluation/j-stuck-match-agreement-requires-matching-branches

- promise class: durable invariant.
- spec: `42 §3.2`, `42 §3.3`; `15 §4.1–§4.3`; `18a §5.2`.
- given: Elaborate and evaluate the constants below. The division by zero
  occurs only in the type-level endpoint computations; `42 §3.2` makes that
  partial primitive stuck, not a runtime fault. The two `match_left` and
  `match_right` definitions have identical branches but are distinct
  definitions. `match_changed_branch` changes only the `True` branch.

  ```ken
  data StuckWhole : Int → Type where {
    MkStuckWhole : (k : Int) → StuckWhole k
  }

  data StuckKept a = MkStuckKept Nat

  fn unkeep (t : Type) (value : StuckKept t) : Nat =
    match value { MkStuckKept n ↦ n }

  fn stuck_bool_six (d : Int) : Bool = eq_int (div_int 6 d) 3
  fn stuck_bool_seven (d : Int) : Bool = eq_int (div_int 7 d) 3

  fn match_left (captured : Int) (scrutinee : Bool) : Int =
    match scrutinee {
      True ↦ captured;
      False ↦ 0
    }

  fn match_right (captured : Int) (scrutinee : Bool) : Int =
    match scrutinee {
      True ↦ captured;
      False ↦ 0
    }

  fn match_changed_branch (captured : Int) (scrutinee : Bool) : Int =
    match scrutinee {
      True ↦ add_int captured 1;
      False ↦ 0
    }

  const nought : Int = 0
  const one : Nat = Suc Zero

  const left_match : Int = match_left 7 (stuck_bool_six nought)
  const same_branch_match : Int = match_right 7 (stuck_bool_six nought)
  const changed_branch_match : Int =
    match_changed_branch 7 (stuck_bool_six nought)
  const changed_scrutinee_match : Int =
    match_left 7 (stuck_bool_seven nought)
  const changed_capture_match : Int = match_right 8 (stuck_bool_six nought)

  axiom matching_stuck_matches :
    Equal Int left_match same_branch_match
  axiom differing_branch :
    Equal Int left_match changed_branch_match
  axiom differing_matched_value :
    Equal Int left_match changed_scrutinee_match
  axiom differing_capture :
    Equal Int same_branch_match changed_capture_match

  const dependent_match_agreement : Nat =
    unkeep (StuckWhole same_branch_match)
      (J
        (λz _. StuckKept (StuckWhole z))
        (MkStuckKept (StuckWhole left_match) one)
        matching_stuck_matches)

  const dependent_branch_control : Nat =
    unkeep (StuckWhole changed_branch_match)
      (J
        (λz _. StuckKept (StuckWhole z))
        (MkStuckKept (StuckWhole left_match) one)
        differing_branch)

  const dependent_matched_value_control : Nat =
    unkeep (StuckWhole changed_scrutinee_match)
      (J
        (λz _. StuckKept (StuckWhole z))
        (MkStuckKept (StuckWhole left_match) one)
        differing_matched_value)

  const dependent_capture_control : Nat =
    unkeep (StuckWhole changed_capture_match)
      (J
        (λz _. StuckKept (StuckWhole z))
        (MkStuckKept (StuckWhole same_branch_match) one)
        differing_capture)

  const regular_motive_control : Nat = J (λz _. Nat) one differing_branch
  ```
- expect: `dependent_match_agreement` reduces to `Suc Zero`. Each dependent
  control remains undecided, not a `Nat` value or runtime fault. The
  index-independent `regular_motive_control` reduces to `Suc Zero`.
- controls: The agreeing pair has identical branch bodies, equal stuck
  scrutinees and equal captured values, but separately formed match values.
  `dependent_branch_control` changes only one branch; the matched-value and
  capture controls change only that respective value. The regular-motive
  control reuses the branch-difference equation without requiring endpoint
  comparison.
- why: A stuck match is not agreement by stuckness alone. The agreement rule
  compares its branches, matched value and the captured values the branches
  mention. Each control makes one of those comparisons fail while preserving
  the others.

## Evidence boundary

This case is grounded in the first-party match-agreement ruling
`evt_1enpttt42a729`, Steward assignment `evt_57hs9af7719dz`, and the exact
approved text tip `1a895d4f28ed7a1d25225b5fcda60bb14f714410`
(`evt_45pb6j6py7dm1`). No external or `local/refs/` material was consulted.
CV has not run a runtime test or the official conformance runner.
