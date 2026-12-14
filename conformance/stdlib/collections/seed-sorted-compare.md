# Comparing two sorted inputs — seed cases

Format: [conformance case format](../../README.md).
Spec: [collections §3.10][spec].

[spec]:
  ../../../spec/50-stdlib/57-collections-and-views.md#310-comparing-two-sorted-inputs

These cases target `Algorithm.Sorting.SortedCompare` once supplied by the
catalog child. The closed equalities pin the outputs of these inputs; they
do not prove the general Completion laws.

## stdlib/collections/sorted-compare-recovers

- spec: §3.10, `sorted_compare`, `compared_first`, and `compared_second`.
- given: `a b b c` compared with `b c d`, representing `a < b < c < d`
  by four increasing `Nat` values and using `leq_nat`.
- expect: accepts. In order the rows are `FirstOnly a`, `InBoth b b`,
  `FirstOnly b`, `InBoth c c`, `SecondOnly d`. The first and second
  projections are exactly `a b b c` and `b c d`, respectively.
- why: the first common row consumes one `b` from each input, not the
  entire run or only one side's head.

Check this block by itself first. It also checks the controls for the
refused case below. `resume_after_first_pair` keeps the first two rows and
uses the public walk for the suffix. With the honest second cursor it
reproduces the honest rows exactly. Changing only that cursor to its
position before the first common row leaves the first projection intact
but yields `b b c d` for the second projection.

```ken
import Algorithm.Sorting.SortedCompare
  (Compared, FirstOnly, SecondOnly, InBoth, sorted_compare, compared_first, compared_second)

import Core.Classes.LawfulClasses (leq_nat)

const a_line : Nat = Zero

const b_line : Nat = Suc a_line

const c_line : Nat = Suc b_line

const d_line : Nat = Suc c_line

const first_after_pair : List Nat = Cons Nat b_line (Cons Nat c_line (Nil Nat))

const first_input : List Nat = Cons Nat a_line (Cons Nat b_line first_after_pair)

const second_after_pair : List Nat = Cons Nat c_line (Cons Nat d_line (Nil Nat))

const second_input : List Nat = Cons Nat b_line second_after_pair

const rows : List (Compared Nat) = sorted_compare Nat leq_nat first_input second_input

const expected_rows : List (Compared Nat) =
  Cons
    (Compared Nat)
    (FirstOnly Nat a_line)
    (Cons
      (Compared Nat)
      (InBoth Nat b_line b_line)
      (Cons
        (Compared Nat)
        (FirstOnly Nat b_line)
        (Cons
          (Compared Nat)
          (InBoth Nat c_line c_line)
          (Cons (Compared Nat) (SecondOnly Nat d_line) (Nil (Compared Nat))))))

theorem ordered_tags : Equal (List (Compared Nat)) rows expected_rows = Refl

theorem first_recovers : Equal (List Nat) (compared_first Nat rows) first_input = Refl

theorem second_recovers : Equal (List Nat) (compared_second Nat rows) second_input = Refl

fn resume_after_first_pair (next_second : List Nat) : List (Compared Nat) =
  Cons
    (Compared Nat)
    (FirstOnly Nat a_line)
    (Cons
      (Compared Nat)
      (InBoth Nat b_line b_line)
      (sorted_compare Nat leq_nat first_after_pair next_second))

theorem correct_resume
    : Equal (List (Compared Nat)) (resume_after_first_pair second_after_pair) rows =
  Refl

const cursor_stay_rows : List (Compared Nat) = resume_after_first_pair second_input

theorem cursor_stay_first : Equal (List Nat) (compared_first Nat cursor_stay_rows) first_input =
  Refl

theorem cursor_stay_second
    : Equal (List Nat) (compared_second Nat cursor_stay_rows) (Cons Nat b_line second_input) =
  Refl
```

## stdlib/collections/sorted-compare-refuses-cursor-stay

- spec: §3.10, advancing both cursors on `InBoth` and recovering the
  second input exactly.
- given: the same inputs, with the second cursor held in place **only at
  the first common row**. Keep the first two emitted rows and the advanced
  first cursor. Resume the ordinary walk after that one changed step.
- expect: rejects the claim that the second projection is `b c d`. The
  control above accepts that it is `b b c d`. Append the block below to
  the shared block in a fresh invocation. The checker refuses at the last
  `Refl` with elaborator `TypeMismatch` (`E0038`),
  ``Refl expects an `Eq`-shaped goal``, not an import, parse, or
  termination failure.
- why: the stale cursor pairs the next first-input `b` with the same
  second-input `b`, so the second projection repeats that occurrence.

```ken
theorem cursor_stay_recovers_second
    : Equal (List Nat) (compared_second Nat cursor_stay_rows) second_input =
  Refl
```
