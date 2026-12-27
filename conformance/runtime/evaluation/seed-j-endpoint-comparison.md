# J endpoint comparison

Format: `../../README.md`.
Spec: `spec/40-runtime/42-evaluation.md` §3.2 and §4;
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
- gap: This does not pin native behavior for a postulated false equation or
  the separate stuck-match limit `RT-INTERP-STUCK-MATCH-IN-AN-EQUATION-SIDE`.
