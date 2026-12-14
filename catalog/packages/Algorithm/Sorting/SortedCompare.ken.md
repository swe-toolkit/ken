# Comparing two sorted inputs

`Algorithm.Sorting.SortedCompare` walks two sorted lists together and labels
every element as belonging to the first list only, the second list only, or
both. The labelled rows provably give back each input exactly, pair duplicates
one for one, and stay in sorted order.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The `comm` utility reads two sorted files and prints three columns: lines only
in the first file, lines only in the second, and lines in both. Its core is a
single pass over both inputs that compares the current heads and advances one
or both of them. This package supplies that pass for any element type and any
Boolean order, and proves the facts a client needs to trust its output.

The contract is spec §3.10 of
[collections and views](../../../../spec/50-stdlib/57-collections-and-views.md#310-comparing-two-sorted-inputs).
A byte-oriented `comm` passes `bytes_ord_leq`, the same order as `sort`.
Reading files, splitting records, checking that the inputs really are sorted,
selecting columns and laying out output stay with the client. The walk depends
on neither `MergeSort` nor `Dedup`.

## Definition

The comparator `le x y` means that `x` may precede `y`. Each output row is a
`Compared` value. `FirstOnly` and `SecondOnly` carry one element; `InBoth`
carries the element from each input, because two elements that compare as
equivalent need not be identical records.

`sorted_compare` emits a `SecondOnly` row for every element of the second input
when the first input is empty. Otherwise it hands the first head, the first
tail and the walk over that tail to `compare_into`, defined below.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_or, bool_false_of_not_true)

import Core.Logic.Conjunction (And, and_fst, and_intro)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived
  (count,
    eq_from_ord,
    is_sorted,
    list_sorted_cons,
    list_sorted_head,
    list_sorted_tail,
    map,
    starts_after)

import Data.Numeric.Nat.Order (min)

pub data Compared (a : Type) : Type where {
  FirstOnly : a → Compared a;
  SecondOnly : a → Compared a;
  InBoth : a → a → Compared a
}

export FirstOnly, SecondOnly, InBoth

pub fn sorted_compare
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a)
    : List (Compared a) =
  match xs {
    Nil ↦ second_only_rows a ys;
    Cons x xt ↦ compare_into a le x xt (sorted_compare a le xt) ys
  }
```

The walk is useful because of three laws, stated here and proved under
[Laws & proofs](#laws--proofs). `sorted_compare_recovers` holds for every
comparator and every pair of lists: the first and second columns, read back
from the rows, are exactly the two inputs. The other two laws need sorted
inputs and a transitive comparator. `sorted_compare_common_count` says that a
value occurs in the common column as many times as the smaller of its two
input counts, counting with `eq_from_ord`, the walk's own equivalence test.
`sorted_compare_sorted` adds totality and says that the row values, read in
output order, are sorted.

```ken
pub theorem sorted_compare_recovers
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a)
    : And
        (Equal (List a) (compared_first a (sorted_compare a le xs ys)) xs)
        (Equal (List a) (compared_second a (sorted_compare a le xs ys)) ys) =
  and_intro
    (Equal (List a) (compared_first a (sorted_compare a le xs ys)) xs)
    (Equal (List a) (compared_second a (sorted_compare a le xs ys)) ys)
    (recovers_first a le xs ys)
    (recovers_second a le xs ys)

pub theorem sorted_compare_common_count
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
      (v : a)
    : Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (sorted_compare a le xs ys)))
        (min (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys)) =
  common_count_from a le transitive v xs ys sx sy

pub theorem sorted_compare_sorted
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
    : is_sorted a le (map (Compared a) a (compared_value a) (sorted_compare a le xs ys)) =
  sorted_values_from a le total transitive xs ys sx sy
```

`compare_into` holds the first head `x` and walks the second input. When the
second input runs out, every remaining first-input element becomes a
`FirstOnly` row. Otherwise it compares the heads `x` and `y` in both
directions:

| Comparison | Row | Advance |
| --- | --- | --- |
| `le x y = False` | `SecondOnly y` | second input only |
| `le x y = True` and `le y x = True` | `InBoth x y` | both inputs |
| `le x y = True` and `le y x = False` | `FirstOnly x` | first input only |

The two `True` tests together are `eq_from_ord a le x y`, so a common row
consumes exactly one occurrence from each side, and duplicate runs pair one for
one. To advance the first input, `compare_into` calls the continuation `rest`,
which is the walk over the first tail: `rest yt` after a common row and
`rest (Cons a y yt)` after a first-only row. Each recursion descends on one
list, so the walk is total for any finite lists and any comparator. It neither
checks nor repairs sortedness.

```ken
fn compare_into
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (rest : List a → List (Compared a))
      (ys : List a)
    : List (Compared a) =
  match ys {
    Nil ↦ first_only_rows a (Cons a x xt);
    Cons y yt ↦
      match le x y {
        True ↦
          match le y x {
            True ↦ Cons (Compared a) (InBoth a x y) (rest yt);
            False ↦ Cons (Compared a) (FirstOnly a x) (rest (Cons a y yt))
          };
        False ↦ Cons (Compared a) (SecondOnly a y) (compare_into a le x xt rest yt)
      }
  }
```

The projections read the columns back in row order. `compared_first` keeps the
first-input element of `FirstOnly` and `InBoth` rows, `compared_second` keeps
the second-input element of `SecondOnly` and `InBoth` rows, and
`compared_common` keeps the first-input element of `InBoth` rows only.
`compared_value` is the row's single element, or the first-input element of a
common row.

```ken
pub fn compared_first (a : Type) (rows : List (Compared a)) : List a =
  match rows {
    Nil ↦ Nil a;
    Cons row more ↦
      match row {
        FirstOnly x ↦ Cons a x (compared_first a more);
        SecondOnly y ↦ compared_first a more;
        InBoth x y ↦ Cons a x (compared_first a more)
      }
  }

pub fn compared_second (a : Type) (rows : List (Compared a)) : List a =
  match rows {
    Nil ↦ Nil a;
    Cons row more ↦
      match row {
        FirstOnly x ↦ compared_second a more;
        SecondOnly y ↦ Cons a y (compared_second a more);
        InBoth x y ↦ Cons a y (compared_second a more)
      }
  }

pub fn compared_common (a : Type) (rows : List (Compared a)) : List a =
  match rows {
    Nil ↦ Nil a;
    Cons row more ↦
      match row {
        FirstOnly x ↦ compared_common a more;
        SecondOnly y ↦ compared_common a more;
        InBoth x y ↦ Cons a x (compared_common a more)
      }
  }

pub fn compared_value (a : Type) (row : Compared a) : a =
  match row {
    FirstOnly x ↦ x;
    SecondOnly y ↦ y;
    InBoth x y ↦ x
  }
```

Two private helpers label the tail left over when one input is exhausted.

```ken
fn first_only_rows (a : Type) (xs : List a) : List (Compared a) =
  match xs {
    Nil ↦ Nil (Compared a);
    Cons x xt ↦ Cons (Compared a) (FirstOnly a x) (first_only_rows a xt)
  }

fn second_only_rows (a : Type) (ys : List a) : List (Compared a) =
  match ys {
    Nil ↦ Nil (Compared a);
    Cons y yt ↦ Cons (Compared a) (SecondOnly a y) (second_only_rows a yt)
  }
```

## Using it

Comparing `0 1 1 2` with `1 2` under the naturals' order pairs the first `1`
of each input, leaves the second `1` in the first column, and pairs the `2`s.

```ken example
import Core.Classes.LawfulClasses (leq_nat)

const sorted_compare_example_first : List Nat =
  Cons
    Nat
    Zero
    (Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))

const sorted_compare_example_second : List Nat =
  Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))

const sorted_compare_example_rows : List (Compared Nat) =
  sorted_compare Nat leq_nat sorted_compare_example_first sorted_compare_example_second

theorem sorted_compare_example_labels
    : Equal
        (List (Compared Nat))
        sorted_compare_example_rows
        (Cons
          (Compared Nat)
          (FirstOnly Nat Zero)
          (Cons
            (Compared Nat)
            (InBoth Nat (Suc Zero) (Suc Zero))
            (Cons
              (Compared Nat)
              (FirstOnly Nat (Suc Zero))
              (Cons
                (Compared Nat)
                (InBoth Nat (Suc (Suc Zero)) (Suc (Suc Zero)))
                (Nil (Compared Nat)))))) =
  Refl

theorem sorted_compare_example_common_column
    : Equal
        (List Nat)
        (compared_common Nat sorted_compare_example_rows)
        (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))) =
  Refl
```

A client that needs only one column takes it from the recovery law. Here the
first column is shown to be the first input for any comparator and lists.

```ken example
theorem sorted_compare_example_first_column
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a)
    : Equal (List a) (compared_first a (sorted_compare a le xs ys)) xs =
  and_fst
    (Equal (List a) (compared_first a (sorted_compare a le xs ys)) xs)
    (Equal (List a) (compared_second a (sorted_compare a le xs ys)) ys)
    (sorted_compare_recovers a le xs ys)
```

## Laws & proofs

Each law is proved the way the walk is defined: by induction on the first
input, with an inner induction on the second input for a fixed first head. The
inner lemma receives the outer induction hypothesis for the first tail, which
is what the continuation `rest` computes. Matching on `le x y` and then on
`le y x` with `eqn` refines the unfolded walk in the goal, so each branch sees
the row that branch emits.

### Recovering both inputs

The recovery proof needs no premise. Every row puts its first-input element,
if it has one, in the first column, and the first-input elements appear in
input order. The second column is symmetric. In the step lemmas a common or
first-only row adds the head `x` and then defers to the outer hypothesis; a
second-only row adds nothing to the first column and recurses on the second
tail.

```ken
theorem recovers_first
      (a : Type) (le : a → a → Bool) (xs : List a)
    : (ys : List a) → Equal (List a) (compared_first a (sorted_compare a le xs ys)) xs =
  match xs {
    Nil ↦ λys. second_only_rows_first a ys;
    Cons x xt ↦ λys. recovers_first_step a le x xt (recovers_first a le xt) ys
  }

theorem recovers_first_step
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (ih : (zs : List a) → Equal (List a) (compared_first a (sorted_compare a le xt zs)) xt)
      (ys : List a)
    : Equal (List a) (compared_first a (sorted_compare a le (Cons a x xt) ys)) (Cons a x xt) =
  match ys {
    Nil ↦
      cong
        (List a)
        (List a)
        (compared_first a (first_only_rows a xt))
        xt
        (Cons a x)
        (first_only_rows_first a xt);
    Cons y yt ↦
      match le x y eqn : forward {
        True ↦
          match le y x eqn : backward {
            True ↦
              cong
                (List a)
                (List a)
                (compared_first a (sorted_compare a le xt yt))
                xt
                (Cons a x)
                (ih yt);
            False ↦
              cong
                (List a)
                (List a)
                (compared_first a (sorted_compare a le xt (Cons a y yt)))
                xt
                (Cons a x)
                (ih (Cons a y yt))
          };
        False ↦ recovers_first_step a le x xt ih yt
      }
  }

theorem recovers_second
      (a : Type) (le : a → a → Bool) (xs : List a)
    : (ys : List a) → Equal (List a) (compared_second a (sorted_compare a le xs ys)) ys =
  match xs {
    Nil ↦ λys. second_only_rows_second a ys;
    Cons x xt ↦ λys. recovers_second_step a le x xt (recovers_second a le xt) ys
  }

theorem recovers_second_step
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (ih : (zs : List a) → Equal (List a) (compared_second a (sorted_compare a le xt zs)) zs)
      (ys : List a)
    : Equal (List a) (compared_second a (sorted_compare a le (Cons a x xt) ys)) ys =
  match ys {
    Nil ↦ first_only_rows_second a xt;
    Cons y yt ↦
      match le x y eqn : forward {
        True ↦
          match le y x eqn : backward {
            True ↦
              cong
                (List a)
                (List a)
                (compared_second a (sorted_compare a le xt yt))
                yt
                (Cons a y)
                (ih yt);
            False ↦ ih (Cons a y yt)
          };
        False ↦
          cong
            (List a)
            (List a)
            (compared_second a (sorted_compare a le (Cons a x xt) yt))
            yt
            (Cons a y)
            (recovers_second_step a le x xt ih yt)
      }
  }
```

### Counting common occurrences

Write `hits` for the occurrence count of `v` under `eq_from_ord a le`. The
inner step splits on the row the walk emits.

- A **common row** consumes one occurrence from each side. The heads are
  equivalent, so by transitivity `v` matches both or neither, and both counts
  and the common count gain one together or not at all.
- A **first-only row** has `le y x = False`. If `v` matches `x`, then no
  element of the second input can match `v`: the second head fails because
  `le y v` and `le v x` would give `le y x`, and a later element `z` fails
  because sortedness gives `le y z`, so `le z v` would again give `le y x`.
  The second count is then zero, so both sides of the law are zero. If `v`
  does not match `x`, the first count is unchanged.
- A **second-only row** is the mirror image, with `le x y = False`.

`none_before` is the shared zero-count argument: if the head `h` of a sorted
list has `le h w = False` and `le v w = True`, no element of the list matches
`v`.

```ken
theorem common_count_from
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (xs : List a)
    : (ys : List a)
      → is_sorted a le xs
      → is_sorted a le ys
      → Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (sorted_compare a le xs ys)))
        (min (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys)) =
  match xs {
    Nil ↦
      λys.
        λsx.
          λsy.
            cong
              (List a)
              Nat
              (compared_common a (second_only_rows a ys))
              (Nil a)
              (count a (eq_from_ord a le) v)
              (second_only_rows_common a ys);
    Cons x xt ↦
      λys. common_count_step a le transitive v x xt (common_count_from a le transitive v xt) ys
  }

theorem common_count_step
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (x : a)
      (xt : List a)
      (ih : (zs : List a)
        → is_sorted
        a
        le
        xt
        → is_sorted
        a
        le
        zs
        → Equal
        Nat
        (count a (eq_from_ord a le) v (compared_common a (sorted_compare a le xt zs)))
        (min (count a (eq_from_ord a le) v xt) (count a (eq_from_ord a le) v zs)))
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → Equal Nat
        (count
          a
          (eq_from_ord a le)
          v
          (compared_common a (sorted_compare a le (Cons a x xt) ys)))
        (min (count a (eq_from_ord a le) v (Cons a x xt)) (count a (eq_from_ord a le) v ys)) =
  match ys {
    Nil ↦
      λsx.
        λsy.
          let
            hits = count a (eq_from_ord a le) v;
            first_rows = first_only_rows a (Cons a x xt)
          in
            trans
              Nat
              (hits (compared_common a first_rows))
              Zero
              (min (hits (Cons a x xt)) Zero)
              (cong
                (List a)
                Nat
                (compared_common a first_rows)
                (Nil a)
                hits
                (first_only_rows_common a (Cons a x xt)))
              (sym
                Nat
                (min (hits (Cons a x xt)) Zero)
                Zero
                (min_zero_right (hits (Cons a x xt))));
    Cons y yt ↦
      match le x y eqn : forward {
        True ↦
          match le y x eqn : backward {
            True ↦
              λsx.
                λsy.
                  in_both_count_case
                    a
                    le
                    transitive
                    v
                    x
                    xt
                    y
                    yt
                    forward
                    backward
                    (ih yt (list_sorted_tail a le x xt sx) (list_sorted_tail a le y yt sy))
                    (eq_from_ord a le v x)
                    (bool_refl (eq_from_ord a le v x));
            False ↦
              λsx.
                λsy.
                  let
                    hits = count a (eq_from_ord a le) v;
                    resumed = ih (Cons a y yt) (list_sorted_tail a le x xt sx) sy
                  in
                    trans
                      Nat
                      (hits (compared_common a (sorted_compare a le xt (Cons a y yt))))
                      (min (hits xt) (hits (Cons a y yt)))
                      (min (hits (Cons a x xt)) (hits (Cons a y yt)))
                      resumed
                      (first_only_count_case
                        a
                        le
                        transitive
                        v
                        x
                        xt
                        y
                        yt
                        backward
                        sy
                        (eq_from_ord a le v x)
                        (bool_refl (eq_from_ord a le v x)))
          };
        False ↦
          λsx.
            λsy.
              let
                hits = count a (eq_from_ord a le) v;
                advanced =
                  common_count_step
                    a
                    le
                    transitive
                    v
                    x
                    xt
                    ih
                    yt
                    sx
                    (list_sorted_tail a le y yt sy)
              in
                trans
                  Nat
                  (hits (compared_common a (sorted_compare a le (Cons a x xt) yt)))
                  (min (hits (Cons a x xt)) (hits yt))
                  (min (hits (Cons a x xt)) (hits (Cons a y yt)))
                  advanced
                  (second_only_count_case
                    a
                    le
                    transitive
                    v
                    x
                    xt
                    y
                    yt
                    forward
                    sx
                    (eq_from_ord a le v y)
                    (bool_refl (eq_from_ord a le v y)))
      }
  }
```

The three case lemmas take the result of the relevant `eq_from_ord` test as a
Bool variable with its equation, so each branch can rewrite the counts it
touches with `count_cons_true` or `count_cons_false`.

```ken
theorem in_both_count_case
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (x : a)
      (xt : List a)
      (y : a)
      (yt : List a)
      (forward : Equal Bool (le x y) True)
      (backward : Equal Bool (le y x) True)
      (rest_count : Equal
        Nat
        (count a (eq_from_ord a le) v (compared_common a (sorted_compare a le xt yt)))
        (min (count a (eq_from_ord a le) v xt) (count a (eq_from_ord a le) v yt)))
      (decision : Bool)
    : Equal Bool (eq_from_ord a le v x) decision
      → Equal Nat
        (count
          a
          (eq_from_ord a le)
          v
          (Cons a x (compared_common a (sorted_compare a le xt yt))))
        (min
          (count a (eq_from_ord a le) v (Cons a x xt))
          (count a (eq_from_ord a le) v (Cons a y yt))) =
  match decision {
    True ↦
      λmatched.
        let
          hits = count a (eq_from_ord a le) v;
          common_tail = compared_common a (sorted_compare a le xt yt);
          paired = min (hits (Cons a x xt)) (hits (Cons a y yt));
          y_matched = equivalent_matches a le transitive v x y forward backward matched
        in
          trans
            Nat
            (hits (Cons a x common_tail))
            (Suc (hits common_tail))
            paired
            (count_cons_true a (eq_from_ord a le) v x common_tail matched)
            (trans
              Nat
              (Suc (hits common_tail))
              (Suc (min (hits xt) (hits yt)))
              paired
              (cong Nat Nat (hits common_tail) (min (hits xt) (hits yt)) Suc rest_count)
              (sym
                Nat
                paired
                (min (Suc (hits xt)) (Suc (hits yt)))
                (min_cong
                  (hits (Cons a x xt))
                  (Suc (hits xt))
                  (hits (Cons a y yt))
                  (Suc (hits yt))
                  (count_cons_true a (eq_from_ord a le) v x xt matched)
                  (count_cons_true a (eq_from_ord a le) v y yt y_matched))));
    False ↦
      λmissed.
        let
          hits = count a (eq_from_ord a le) v;
          common_tail = compared_common a (sorted_compare a le xt yt);
          paired = min (hits (Cons a x xt)) (hits (Cons a y yt));
          y_missed = equivalent_misses a le transitive v x y forward backward missed
        in
          trans
            Nat
            (hits (Cons a x common_tail))
            (hits common_tail)
            paired
            (count_cons_false a (eq_from_ord a le) v x common_tail missed)
            (trans
              Nat
              (hits common_tail)
              (min (hits xt) (hits yt))
              paired
              rest_count
              (sym
                Nat
                paired
                (min (hits xt) (hits yt))
                (min_cong
                  (hits (Cons a x xt))
                  (hits xt)
                  (hits (Cons a y yt))
                  (hits yt)
                  (count_cons_false a (eq_from_ord a le) v x xt missed)
                  (count_cons_false a (eq_from_ord a le) v y yt y_missed))))
  }

theorem first_only_count_case
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (x : a)
      (xt : List a)
      (y : a)
      (yt : List a)
      (backward : Equal Bool (le y x) False)
      (sy : is_sorted a le (Cons a y yt))
      (decision : Bool)
    : Equal Bool (eq_from_ord a le v x) decision
      → Equal Nat
        (min (count a (eq_from_ord a le) v xt) (count a (eq_from_ord a le) v (Cons a y yt)))
        (min
          (count a (eq_from_ord a le) v (Cons a x xt))
          (count a (eq_from_ord a le) v (Cons a y yt))) =
  match decision {
    True ↦
      λmatched.
        let
          hits = count a (eq_from_ord a le) v;
          v_before_x = (proof left for bool_and) (le v x) (le x v) matched
        in
          min_right_zero_both
            (hits xt)
            (hits (Cons a x xt))
            (hits (Cons a y yt))
            (none_before a le transitive v x y yt sy backward v_before_x);
    False ↦
      λmissed.
        let hits =
          count a (eq_from_ord a le) v
        in
          cong
            Nat
            Nat
            (hits xt)
            (hits (Cons a x xt))
            (λfirst_count. min first_count (hits (Cons a y yt)))
            (sym
              Nat
              (hits (Cons a x xt))
              (hits xt)
              (count_cons_false a (eq_from_ord a le) v x xt missed))
  }

theorem second_only_count_case
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (x : a)
      (xt : List a)
      (y : a)
      (yt : List a)
      (forward : Equal Bool (le x y) False)
      (sx : is_sorted a le (Cons a x xt))
      (decision : Bool)
    : Equal Bool (eq_from_ord a le v y) decision
      → Equal Nat
        (min (count a (eq_from_ord a le) v (Cons a x xt)) (count a (eq_from_ord a le) v yt))
        (min
          (count a (eq_from_ord a le) v (Cons a x xt))
          (count a (eq_from_ord a le) v (Cons a y yt))) =
  match decision {
    True ↦
      λmatched.
        let
          hits = count a (eq_from_ord a le) v;
          v_before_y = (proof left for bool_and) (le v y) (le y v) matched
        in
          min_left_zero_both
            (hits (Cons a x xt))
            (hits yt)
            (hits (Cons a y yt))
            (none_before a le transitive v y x xt sx forward v_before_y);
    False ↦
      λmissed.
        let hits =
          count a (eq_from_ord a le) v
        in
          cong
            Nat
            Nat
            (hits yt)
            (hits (Cons a y yt))
            (min (hits (Cons a x xt)))
            (sym
              Nat
              (hits (Cons a y yt))
              (hits yt)
              (count_cons_false a (eq_from_ord a le) v y yt missed))
  }

theorem none_before
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (w : a)
      (h : a)
      (t : List a)
    : is_sorted a le (Cons a h t)
      → Equal Bool (le h w) False
      → Equal Bool (le v w) True
      → Equal Nat (count a (eq_from_ord a le) v (Cons a h t)) Zero =
  match t {
    Nil ↦
      λsorted.
        λh_after_w.
          λv_before_w.
            count_cons_false
              a
              (eq_from_ord a le)
              v
              h
              (Nil a)
              (head_misses a le transitive v w h h_after_w v_before_w);
    Cons next rest ↦
      λsorted.
        λh_after_w.
          λv_before_w.
            let
              hits = count a (eq_from_ord a le) v;
              h_before_next =
                and_fst
                  (Equal Bool (le h next) True)
                  (is_sorted a le (Cons a next rest))
                  sorted;
              next_after_w = le_not_from a le transitive h next w h_before_next h_after_w
            in
              trans
                Nat
                (hits (Cons a h (Cons a next rest)))
                (hits (Cons a next rest))
                Zero
                (count_cons_false
                  a
                  (eq_from_ord a le)
                  v
                  h
                  (Cons a next rest)
                  (head_misses a le transitive v w h h_after_w v_before_w))
                (none_before
                  a
                  le
                  transitive
                  v
                  w
                  next
                  rest
                  (list_sorted_tail a le h (Cons a next rest) sorted)
                  next_after_w
                  v_before_w)
  }
```

### Sorted row values

The row values are sorted when each emitted value precedes the head of the
values that follow it. `values_start_after` carries a lower bound through the
walk, because the first row value is always the head of one of the inputs.
The step lemma then needs one order fact per row.

- After a **common row** the next value may be the second input's next element
  `y'`. Transitivity combines `le x y` with `le y y'`.
- After a **first-only row** the bound on the second input is the comparison
  `le x y` itself.
- After a **second-only row** the next value may be `x`. Totality turns the
  failed `le x y` into `le y x`.

```ken
theorem sorted_values_from
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (xs : List a)
    : (ys : List a)
      → is_sorted a le xs
      → is_sorted a le ys
      → is_sorted a le (map (Compared a) a (compared_value a) (sorted_compare a le xs ys)) =
  match xs {
    Nil ↦
      λys.
        λsx.
          λsy.
            J
              (λvalues _. is_sorted a le values)
              sy
              (sym
                (List a)
                (map (Compared a) a (compared_value a) (second_only_rows a ys))
                ys
                (second_only_rows_values a ys));
    Cons x xt ↦
      λys.
        sorted_values_step
          a
          le
          total
          transitive
          x
          xt
          (sorted_values_from a le total transitive xt)
          ys
  }

theorem sorted_values_step
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (x : a)
      (xt : List a)
      (ih : (zs : List a)
        → is_sorted
        a
        le
        xt
        → is_sorted
        a
        le
        zs
        → is_sorted
        a
        le
        (map (Compared a) a (compared_value a) (sorted_compare a le xt zs)))
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → is_sorted a le
        (map (Compared a) a (compared_value a) (sorted_compare a le (Cons a x xt) ys)) =
  match ys {
    Nil ↦
      λsx.
        λsy.
          J
            (λvalues _. is_sorted a le values)
            sx
            (sym
              (List a)
              (map (Compared a) a (compared_value a) (first_only_rows a (Cons a x xt)))
              (Cons a x xt)
              (first_only_rows_values a (Cons a x xt)));
    Cons y yt ↦
      match le x y eqn : forward {
        True ↦
          match le y x eqn : backward {
            True ↦
              λsx.
                λsy.
                  let
                    values = map (Compared a) a (compared_value a);
                    x_below_first = list_sorted_head a le x xt sx;
                    x_below_second =
                      starts_after_chain
                        a
                        le
                        transitive
                        x
                        y
                        yt
                        forward
                        (list_sorted_head a le y yt sy)
                  in
                    list_sorted_cons
                      a
                      le
                      x
                      (values (sorted_compare a le xt yt))
                      (ih yt (list_sorted_tail a le x xt sx) (list_sorted_tail a le y yt sy))
                      (values_start_after a le x xt yt x_below_first x_below_second);
            False ↦
              λsx.
                λsy.
                  let
                    values = map (Compared a) a (compared_value a);
                    x_below_first = list_sorted_head a le x xt sx
                  in
                    list_sorted_cons
                      a
                      le
                      x
                      (values (sorted_compare a le xt (Cons a y yt)))
                      (ih (Cons a y yt) (list_sorted_tail a le x xt sx) sy)
                      (values_start_after a le x xt (Cons a y yt) x_below_first forward)
          };
        False ↦
          λsx.
            λsy.
              let
                values = map (Compared a) a (compared_value a);
                y_below_first = le_flip a le total x y forward;
                y_below_second = list_sorted_head a le y yt sy
              in
                list_sorted_cons
                  a
                  le
                  y
                  (values (sorted_compare a le (Cons a x xt) yt))
                  (sorted_values_step
                    a
                    le
                    total
                    transitive
                    x
                    xt
                    ih
                    yt
                    sx
                    (list_sorted_tail a le y yt sy))
                  (values_start_after a le y (Cons a x xt) yt y_below_first y_below_second)
      }
  }

theorem values_start_after
      (a : Type) (le : a → a → Bool) (z : a) (xs : List a) (ys : List a)
    : starts_after a le z xs
      → starts_after a le z ys
      → starts_after a le z
        (map (Compared a) a (compared_value a) (sorted_compare a le xs ys)) =
  match xs {
    Nil ↦
      match ys {
        Nil ↦ λbelow_xs. λbelow_ys. below_ys;
        Cons y yt ↦ λbelow_xs. λbelow_ys. below_ys
      };
    Cons x xt ↦
      match ys {
        Nil ↦ λbelow_xs. λbelow_ys. below_xs;
        Cons y yt ↦
          match le x y eqn : forward {
            True ↦
              match le y x eqn : backward {
                True ↦ λbelow_xs. λbelow_ys. below_xs;
                False ↦ λbelow_xs. λbelow_ys. below_xs
              };
            False ↦ λbelow_xs. λbelow_ys. below_ys
          }
      }
  }

theorem starts_after_chain
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (x : a)
      (y : a)
      (ys : List a)
    : Equal Bool (le x y) True → starts_after a le y ys → starts_after a le x ys =
  match ys {
    Nil ↦ λx_before_y. λbelow. below;
    Cons next rest ↦ λx_before_y. λy_before_next. transitive x y next x_before_y y_before_next
  }
```

### Step lemmas

The remaining lemmas state one fact each. The row lemmas project the tail rows
emitted when one input runs out. `count_cons_true` and `count_cons_false`
evaluate one step of `count`. The `min` lemmas rewrite under `min` and use a
zero count on either side. `equivalent_matches` and `equivalent_misses` carry
an `eq_from_ord` result across two equivalent heads, and `head_misses` and
`le_not_from` push a failed comparison through transitivity. `le_flip` uses
totality to reverse a failed comparison.

```ken
theorem first_only_rows_first
      (a : Type) (xs : List a)
    : Equal (List a) (compared_first a (first_only_rows a xs)) xs =
  match xs {
    Nil ↦ Proved;
    Cons x xt ↦
      cong
        (List a)
        (List a)
        (compared_first a (first_only_rows a xt))
        xt
        (Cons a x)
        (first_only_rows_first a xt)
  }

theorem first_only_rows_second
      (a : Type) (xs : List a)
    : Equal (List a) (compared_second a (first_only_rows a xs)) (Nil a) =
  match xs {
    Nil ↦ Proved;
    Cons x xt ↦ first_only_rows_second a xt
  }

theorem first_only_rows_common
      (a : Type) (xs : List a)
    : Equal (List a) (compared_common a (first_only_rows a xs)) (Nil a) =
  match xs {
    Nil ↦ Proved;
    Cons x xt ↦ first_only_rows_common a xt
  }

theorem first_only_rows_values
      (a : Type) (xs : List a)
    : Equal (List a) (map (Compared a) a (compared_value a) (first_only_rows a xs)) xs =
  match xs {
    Nil ↦ Proved;
    Cons x xt ↦
      cong
        (List a)
        (List a)
        (map (Compared a) a (compared_value a) (first_only_rows a xt))
        xt
        (Cons a x)
        (first_only_rows_values a xt)
  }

theorem second_only_rows_first
      (a : Type) (ys : List a)
    : Equal (List a) (compared_first a (second_only_rows a ys)) (Nil a) =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦ second_only_rows_first a yt
  }

theorem second_only_rows_second
      (a : Type) (ys : List a)
    : Equal (List a) (compared_second a (second_only_rows a ys)) ys =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦
      cong
        (List a)
        (List a)
        (compared_second a (second_only_rows a yt))
        yt
        (Cons a y)
        (second_only_rows_second a yt)
  }

theorem second_only_rows_common
      (a : Type) (ys : List a)
    : Equal (List a) (compared_common a (second_only_rows a ys)) (Nil a) =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦ second_only_rows_common a yt
  }

theorem second_only_rows_values
      (a : Type) (ys : List a)
    : Equal (List a) (map (Compared a) a (compared_value a) (second_only_rows a ys)) ys =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦
      cong
        (List a)
        (List a)
        (map (Compared a) a (compared_value a) (second_only_rows a yt))
        yt
        (Cons a y)
        (second_only_rows_values a yt)
  }

theorem count_cons_true
      (a : Type) (eqf : a → a → Bool) (v : a) (h : a) (t : List a)
    : Equal Bool (eqf v h) True
      → Equal Nat (count a eqf v (Cons a h t)) (Suc (count a eqf v t)) =
  λmatched.
    J
      (λdecision _.
        Equal
          Nat
          (match decision {
            True ↦ Suc (count a eqf v t);
            False ↦ count a eqf v t
          })
          (Suc (count a eqf v t)))
      Refl
      (sym Bool (eqf v h) True matched)

theorem count_cons_false
      (a : Type) (eqf : a → a → Bool) (v : a) (h : a) (t : List a)
    : Equal Bool (eqf v h) False → Equal Nat (count a eqf v (Cons a h t)) (count a eqf v t) =
  λmissed.
    J
      (λdecision _.
        Equal
          Nat
          (match decision {
            True ↦ Suc (count a eqf v t);
            False ↦ count a eqf v t
          })
          (count a eqf v t))
      Refl
      (sym Bool (eqf v h) False missed)

theorem min_zero_right (m : Nat) : Equal Nat (min m Zero) Zero =
  match m {
    Zero ↦ Proved;
    Suc k ↦ Proved
  }

theorem min_with_zero
      (p : Nat) (q : Nat) (empty : Equal Nat q Zero)
    : Equal Nat (min p q) Zero =
  trans Nat (min p q) (min p Zero) Zero (cong Nat Nat q Zero (min p) empty) (min_zero_right p)

theorem min_cong
      (p : Nat) (p2 : Nat) (q : Nat) (q2 : Nat) (left : Equal Nat p p2) (right : Equal Nat q q2)
    : Equal Nat (min p q) (min p2 q2) =
  trans
    Nat
    (min p q)
    (min p2 q)
    (min p2 q2)
    (cong Nat Nat p p2 (λfirst. min first q) left)
    (cong Nat Nat q q2 (min p2) right)

theorem min_left_zero_both
      (p : Nat) (q : Nat) (q2 : Nat) (empty : Equal Nat p Zero)
    : Equal Nat (min p q) (min p q2) =
  trans
    Nat
    (min p q)
    Zero
    (min p q2)
    (cong Nat Nat p Zero (λfirst. min first q) empty)
    (sym Nat (min p q2) Zero (cong Nat Nat p Zero (λfirst. min first q2) empty))

theorem min_right_zero_both
      (p : Nat) (p2 : Nat) (q : Nat) (empty : Equal Nat q Zero)
    : Equal Nat (min p q) (min p2 q) =
  trans
    Nat
    (min p q)
    Zero
    (min p2 q)
    (min_with_zero p q empty)
    (sym Nat (min p2 q) Zero (min_with_zero p2 q empty))

theorem equivalent_matches
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (x : a)
      (y : a)
      (forward : Equal Bool (le x y) True)
      (backward : Equal Bool (le y x) True)
      (matched : Equal Bool (eq_from_ord a le v x) True)
    : Equal Bool (eq_from_ord a le v y) True =
  (proof intro for bool_and)
    (le v y)
    (le y v)
    (transitive v x y ((proof left for bool_and) (le v x) (le x v) matched) forward)
    (transitive y x v backward ((proof right for bool_and) (le v x) (le x v) matched))

theorem equivalent_misses
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (x : a)
      (y : a)
      (forward : Equal Bool (le x y) True)
      (backward : Equal Bool (le y x) True)
      (missed : Equal Bool (eq_from_ord a le v x) False)
    : Equal Bool (eq_from_ord a le v y) False =
  bool_false_of_not_true
    (eq_from_ord a le v y)
    (λmatched.
      bool_true_false_absurd
        (eq_from_ord a le v x)
        (equivalent_matches a le transitive v y x backward forward matched)
        missed)

theorem head_misses
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (v : a)
      (w : a)
      (h : a)
      (h_after_w : Equal Bool (le h w) False)
      (v_before_w : Equal Bool (le v w) True)
    : Equal Bool (eq_from_ord a le v h) False =
  bool_and_false_right
    (le v h)
    (le h v)
    (bool_false_of_not_true
      (le h v)
      (λh_before_v.
        bool_true_false_absurd (le h w) (transitive h v w h_before_v v_before_w) h_after_w))

theorem le_not_from
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (p : a)
      (q : a)
      (r : a)
      (p_before_q : Equal Bool (le p q) True)
      (p_after_r : Equal Bool (le p r) False)
    : Equal Bool (le q r) False =
  bool_false_of_not_true
    (le q r)
    (λq_before_r.
      bool_true_false_absurd (le p r) (transitive p q r p_before_q q_before_r) p_after_r)

theorem le_flip
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (x : a)
      (y : a)
      (x_after_y : Equal Bool (le x y) False)
    : Equal Bool (le y x) True =
  trans
    Bool
    (le y x)
    (bool_or (le x y) (le y x))
    True
    (sym
      Bool
      (bool_or (le x y) (le y x))
      (le y x)
      (cong Bool Bool (le x y) False (λdecision. bool_or decision (le y x)) x_after_y))
    (total x y)

theorem bool_and_false_right
      (p : Bool) (q : Bool)
    : Equal Bool q False → Equal Bool (bool_and p q) False =
  match p {
    True ↦ λq_false. q_false;
    False ↦ λq_false. bool_refl False
  }

theorem bool_true_false_absurd
      (z : Bool) (z_true : Equal Bool z True) (z_false : Equal Bool z False)
    : Bottom =
  absurd (J (λw _. Equal Bool w True) z_true z_false)

theorem bool_refl (b : Bool) : Equal Bool b b = Refl
```

## Design notes

**A continuation instead of a two-list measure.** A walk that may advance
either list, or both, does not descend structurally on any single argument.
Passing the walk over the first tail as `rest` splits it into two recursions
that each descend on one list: `sorted_compare` on the first input and
`compare_into` on the second. The proofs follow the same split, with the outer
induction hypothesis passed to the inner lemma in place of `rest`.

**Two comparisons per step.** The walk tests `le x y` and only then `le y x`.
The pair of results decides the row, and the two `True` results together are
exactly `eq_from_ord a le x y`, the equivalence the common-count law counts
with. Matching on the two comparisons, rather than on `eq_from_ord`, keeps each
branch's order fact available to the proofs as an equation.

**Both payloads in a common row.** Under an order that compares a key, two
equivalent records can differ elsewhere. Keeping both elements is what lets
the second column, and so the second input, be recovered exactly. Under
`bytes_ord_leq` equivalence implies equal byte strings, so a byte client may
print either payload.

**Sortedness is a premise, not a check.** The walk is total on any input, and
the recovery law holds for all of them. The count and sortedness laws need
sorted inputs. On unsorted input, an element of the first list can be passed
over before its equivalent in the second list arrives, so a pair is missed.
Here `1 0` against `0` emits the second input's `0` first, and the two `0`s are
never paired:

```ken reject
import Core.Classes.LawfulClasses (leq_nat)

const sorted_compare_reject_unsorted : List Nat = Cons Nat (Suc Zero) (Cons Nat Zero (Nil Nat))

const sorted_compare_reject_zero : List Nat = Cons Nat Zero (Nil Nat)

theorem sorted_compare_reject_pairs_unsorted
    : Equal
        (List Nat)
        (compared_common
          Nat
          (sorted_compare
            Nat
            leq_nat
            sorted_compare_reject_unsorted
            sorted_compare_reject_zero))
        sorted_compare_reject_zero =
  Refl
```

**Local helpers.** The step lemmas restate single unfolding steps of this
package's walk and of `Derived.count`, and small order and `min` facts. The
neighbouring sort packages prove similar order facts privately, and this
package depends on neither of them, so it states its own.

## References

- `comm` — *The Open Group Base Specifications Issue 8* (POSIX.1-2024) —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/comm.html> — the
  three-column comparison of two sorted files.
- Merge algorithm — Wikipedia — <https://en.wikipedia.org/wiki/Merge_algorithm>
  — the two-cursor walk over sorted inputs that this comparison specializes.
- Donald E. Knuth, *The Art of Computer Programming, Volume 3: Sorting and
  Searching*, 2nd ed., §5.2.4 — merging sorted sequences.

## Trust & derivation

1. **Spec.** Spec §3.10,
   [Comparing two sorted inputs](../../../../spec/50-stdlib/57-collections-and-views.md#310-comparing-two-sorted-inputs).
   The conformance seed is
   [`seed-sorted-compare.md`](../../../../conformance/stdlib/collections/seed-sorted-compare.md).
2. **Public API.** `Compared` with `FirstOnly`, `SecondOnly` and `InBoth`;
   `sorted_compare`, `compared_first`, `compared_second`, `compared_common` and
   `compared_value`; `sorted_compare_recovers`, `sorted_compare_common_count`
   and `sorted_compare_sorted`. Every other declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Call the walk or read a column | [Definition](#definition) |
   | See rows for a concrete input | [Using it](#using-it) |
   | Read the recovery proof | [Recovering both inputs](#recovering-both-inputs) |
   | Read the common-count proof | [Counting common occurrences](#counting-common-occurrences) |
   | Read the sortedness proof | [Sorted row values](#sorted-row-values) |

4. **Derivation path.** `Compared` is an ordinary inductive type.
   `sorted_compare`, `compare_into`, the projections and the row helpers are
   structural recursions on built-in `List`. The proofs use `count`,
   `eq_from_ord`, `is_sorted`, `starts_after`, `map` and the public sortedness
   bridges from `Data.Collections.Derived`, `min` from
   `Data.Numeric.Nat.Order`, `And` from `Core.Logic.Conjunction`, the `bool_and`
   laws and `bool_false_of_not_true` from `Core.Classes.LawfulClasses`, and
   `cong`, `sym` and `trans` from `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged.
6. **Proof families.** `sorted_compare_recovers` rests on `recovers_first`,
   `recovers_second` and their step lemmas. `sorted_compare_common_count` rests
   on `common_count_from`, `common_count_step`, the three count case lemmas and
   `none_before`. `sorted_compare_sorted` rests on `sorted_values_from`,
   `sorted_values_step`, `values_start_after` and `starts_after_chain`. The
   step lemmas serve all three.
7. **Consumers.** Written for a coreutils-style `comm` client that compares
   lines by `bytes_ord_leq`.
8. **Validation.** The package's acceptance tests check that loading it
   leaves the `trusted_base()` identity set unchanged and that every
   declaration it owns is a checked definition. They run the seed's accepted
   case as written and refuse its twin at the closing `Refl`, and they check
   the three laws at their stated types. Mutation controls show that holding
   the second cursor on a common row leaves the recovery law refused, and
   that emitting a common row as first-only leaves the common-count law
   refused.
