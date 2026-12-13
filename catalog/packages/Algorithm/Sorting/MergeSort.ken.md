# Stable merge sort

`Algorithm.Sorting.MergeSort` sorts a list in `O(n log n)` comparisons and
keeps equal elements in their input order. Its result is provably the same list
as the reference insertion sort in `Data.Collections.Derived`, so every law
proved for that sort carries over.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Line-oriented tools such as `sort` and `uniq` order many records by a key and
must keep records with equal keys in their input order. The reference sort in
`Data.Collections.Derived` is insertion sort. It is stable and carries the
catalog's sortedness, permutation and stability laws, but it makes a quadratic
number of comparisons. This package supplies a stable merge sort with the same
results and a two-run `merge` for inputs that are already sorted.

The contract is spec §3.8 of
[collections and views](../../../../spec/50-stdlib/57-collections-and-views.md#38-stable-merge-sort).
`merge_sort` does not replace `Derived.sort`. Instead, `merge_sort_agrees`
proves that the two return the same list, so a client can transport any law of
the reference sort to this one.

## Definition

The comparator `le x y` means that `x` may precede `y`. `merge` walks two
lists. If either is empty, it returns the other unchanged. Otherwise it compares
the heads and emits the left head when `le x y` is `True`, and the right head
when it is `False`. When the heads are equivalent in both directions the left
head wins, which is what makes the sort stable. `merge` does not check that its
inputs are sorted and does not repair them.

`merge_sort` sorts top-down. It splits a list of length `n ≥ 2` into its first
`⌊n/2⌋` elements and the rest, sorts each half, and merges the sorted prefix on
the left.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_or)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived
  (count,
    count_left_first,
    count_right_first,
    insert,
    is_sorted,
    list_append,
    list_sorted_cons,
    list_sorted_head,
    list_sorted_tail,
    Perm,
    sort,
    starts_after,
    take)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

pub fn merge_sort (a : Type) (le : a → a → Bool) (xs : List a) : List a =
  merge_sort_fuel a le (length a xs) xs

pub fn merge (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a) : List a =
  match xs {
    Nil ↦ ys;
    Cons x xt ↦ merge_into a le x xt (merge a le xt) ys
  }
```

The recursion runs on fuel rather than on the length of each half, so the
termination checker sees a structural decrease. The public entry starts with
fuel equal to the input length. A split produces two nonempty halves of length
at most `n − 1`, so every nonempty call below the entry still has fuel at least
its length. Zero fuel falls back to the reference sort; that arm is reached only
for an empty top-level input, where both sorts return the empty list.

`merge` hands its left tail to `merge_into` as the continuation `rest`. While
the right head wins, `merge_into` keeps the left head and recurses on the right
tail. Once the left head wins, it resumes `rest` on the remaining right input.
Each recursion is structural on one list.

```ken
fn merge_sort_fuel (a : Type) (le : a → a → Bool) (fuel : Nat) (xs : List a) : List a =
  match fuel {
    Zero ↦ sort a le xs;
    Suc f ↦
      match xs {
        Nil ↦ Nil a;
        Cons x rest ↦
          match rest {
            Nil ↦ Cons a x (Nil a);
            Cons y yt ↦
              merge
                a
                le
                (merge_sort_fuel
                  a
                  le
                  f
                  (take a (half (length a (Cons a x (Cons a y yt)))) (Cons a x (Cons a y yt))))
                (merge_sort_fuel
                  a
                  le
                  f
                  (drop a (half (length a (Cons a x (Cons a y yt)))) (Cons a x (Cons a y yt))))
          }
      }
  }

fn half (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc m ↦
      match m {
        Zero ↦ Zero;
        Suc k ↦ Suc (half k)
      }
  }

fn drop (a : Type) (n : Nat) (xs : List a) : List a =
  match n {
    Zero ↦ xs;
    Suc m ↦
      match xs {
        Nil ↦ Nil a;
        Cons h t ↦ drop a m t
      }
  }

fn merge_into
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (rest : List a → List a)
      (ys : List a)
    : List a =
  match ys {
    Nil ↦ Cons a x xt;
    Cons y yt ↦
      match le x y {
        True ↦ Cons a x (rest (Cons a y yt));
        False ↦ Cons a y (merge_into a le x xt rest yt)
      }
  }
```

## Using it

A comparator that treats every pair as equivalent is total and transitive, and
under it the stable sort keeps the input order exactly. Sorting by the
naturals' order makes the same input ascending.

```ken example
import Core.Classes.LawfulClasses (leq_nat)

fn merge_sort_example_tie (x : Nat) (y : Nat) : Bool = True

const merge_sort_example_input : List Nat =
  Cons Nat (Suc (Suc Zero)) (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))

const merge_sort_example_ascending : List Nat =
  Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat)))

theorem merge_sort_example_ties_keep_input_order
    : Equal
        (List Nat)
        (merge_sort Nat merge_sort_example_tie merge_sort_example_input)
        merge_sort_example_input =
  Refl

theorem merge_sort_example_sorts_ascending
    : Equal
        (List Nat)
        (merge_sort Nat leq_nat merge_sort_example_input)
        merge_sort_example_ascending =
  Refl
```

A client transports a law of the reference sort through `merge_sort_agrees`.
Here the reference sort's `sort::sorted` becomes the same fact about
`merge_sort`.

```ken example
theorem merge_sort_example_sorted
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
    : is_sorted a le (merge_sort a le xs) =
  J
    (λsorted _. is_sorted a le sorted)
    (sort::sorted a le total xs)
    (sym
      (List a)
      (merge_sort a le xs)
      (sort a le xs)
      (merge_sort_agrees a le total transitive xs))
```

## Laws & proofs

The package states three Completion laws. `merge_sort_agrees` is the headline:
merge sort and the reference sort return equal lists. `merge_sorted` and
`merge_perm` let a client merge two runs directly.

### Agreement with the reference sort

`merge_sort_agrees` needs exactly the premises of the reference sort's
`stable_class` law: the comparator is total and transitive. It does not need
antisymmetry or any equality test on the elements.

```ken
pub theorem merge_sort_agrees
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
    : Equal (List a) (merge_sort a le xs) (sort a le xs) =
  merge_sort_fuel_agrees a le total transitive (length a xs) xs
```

The proof inducts on fuel. At zero fuel both sides are the reference sort. At a
split, the induction hypothesis turns both sorted halves into reference-sorted
halves. `merge_sorted_runs` then shows that merging the two reference-sorted
halves is the reference sort of their append, and `take_drop` reassembles the
original list. The proof never needs the fuel to be sufficient.

```ken
theorem merge_sort_fuel_agrees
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
      (fuel : Nat)
      (xs : List a)
    : Equal (List a) (merge_sort_fuel a le fuel xs) (sort a le xs) =
  match fuel {
    Zero ↦ Refl;
    Suc f ↦
      match xs {
        Nil ↦ Proved;
        Cons x rest ↦
          match rest {
            Nil ↦ Refl;
            Cons y yt ↦
              merge_halves_agree
                a
                le
                total
                transitive
                f
                (merge_sort_fuel_agrees a le total transitive f)
                (half (length a (Cons a x (Cons a y yt))))
                (Cons a x (Cons a y yt))
          }
      }
  }

theorem merge_halves_agree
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
      (f : Nat)
      (ih : (zs : List a) → Equal (List a) (merge_sort_fuel a le f zs) (sort a le zs))
      (k : Nat)
      (whole : List a)
    : Equal
        (List a)
        (merge
          a
          le
          (merge_sort_fuel a le f (take a k whole))
          (merge_sort_fuel a le f (drop a k whole)))
        (sort a le whole) =
  trans
    (List a)
    (merge
      a
      le
      (merge_sort_fuel a le f (take a k whole))
      (merge_sort_fuel a le f (drop a k whole)))
    (merge a le (sort a le (take a k whole)) (merge_sort_fuel a le f (drop a k whole)))
    (sort a le whole)
    (cong
      (List a)
      (List a)
      (merge_sort_fuel a le f (take a k whole))
      (sort a le (take a k whole))
      (λleft. merge a le left (merge_sort_fuel a le f (drop a k whole)))
      (ih (take a k whole)))
    (trans
      (List a)
      (merge a le (sort a le (take a k whole)) (merge_sort_fuel a le f (drop a k whole)))
      (merge a le (sort a le (take a k whole)) (sort a le (drop a k whole)))
      (sort a le whole)
      (cong
        (List a)
        (List a)
        (merge_sort_fuel a le f (drop a k whole))
        (sort a le (drop a k whole))
        (λright. merge a le (sort a le (take a k whole)) right)
        (ih (drop a k whole)))
      (trans
        (List a)
        (merge a le (sort a le (take a k whole)) (sort a le (drop a k whole)))
        (sort a le (list_append a (take a k whole) (drop a k whole)))
        (sort a le whole)
        (merge_sorted_runs a le total transitive (take a k whole) (drop a k whole))
        (cong
          (List a)
          (List a)
          (list_append a (take a k whole) (drop a k whole))
          whole
          (sort a le)
          (take_drop a k whole))))
```

`merge_sorted_runs` inducts on the left list. Sorting `h :: t` inserts `h` into
the sorted tail, so the step is `merge_insert`: merging after an insertion
equals inserting after the merge.

```ken
theorem merge_sorted_runs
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
    : Equal
        (List a)
        (merge a le (sort a le xs) (sort a le ys))
        (sort a le (list_append a xs ys)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      trans
        (List a)
        (merge a le (insert a le h (sort a le t)) (sort a le ys))
        (insert a le h (merge a le (sort a le t) (sort a le ys)))
        (insert a le h (sort a le (list_append a t ys)))
        (merge_insert a le total transitive h (sort a le t) (sort a le ys))
        (cong
          (List a)
          (List a)
          (merge a le (sort a le t) (sort a le ys))
          (sort a le (list_append a t ys))
          (insert a le h)
          (merge_sorted_runs a le total transitive t ys))
  }

theorem merge_insert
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
      (h : a)
      (s : List a)
      (ys : List a)
    : Equal (List a) (merge a le (insert a le h s) ys) (insert a le h (merge a le s ys)) =
  match s {
    Nil ↦ merge_single_insert a le h ys;
    Cons s1 st ↦
      merge_insert_cons
        a
        le
        total
        transitive
        h
        s1
        st
        ys
        (λzs. merge_insert a le total transitive h st zs)
        (le h s1)
        Refl
  }

theorem merge_insert_cons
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
      (h : a)
      (s1 : a)
      (st : List a)
      (ys : List a)
      (ih : (zs : List a)
        → Equal
        (List a)
        (merge a le (insert a le h st) zs)
        (insert a le h (merge a le st zs)))
      (decision : Bool)
    : Equal Bool (le h s1) decision
      → Equal
        (List a)
        (merge a le (insert a le h (Cons a s1 st)) ys)
        (insert a le h (merge a le (Cons a s1 st) ys)) =
  match decision {
    True ↦
      λbefore.
        trans
          (List a)
          (merge a le (insert a le h (Cons a s1 st)) ys)
          (merge a le (Cons a h (Cons a s1 st)) ys)
          (insert a le h (merge a le (Cons a s1 st) ys))
          (cong
            (List a)
            (List a)
            (insert a le h (Cons a s1 st))
            (Cons a h (Cons a s1 st))
            (λl. merge a le l ys)
            (insert_cons_true a le h s1 st before))
          (merge_head_insert a le transitive h s1 st before ys);
    False ↦
      λafter.
        trans
          (List a)
          (merge a le (insert a le h (Cons a s1 st)) ys)
          (merge a le (Cons a s1 (insert a le h st)) ys)
          (insert a le h (merge a le (Cons a s1 st) ys))
          (cong
            (List a)
            (List a)
            (insert a le h (Cons a s1 st))
            (Cons a s1 (insert a le h st))
            (λl. merge a le l ys)
            (insert_cons_false a le h s1 st after))
          (merge_insert_after a le total transitive h s1 st ih after ys)
  }
```

`merge_insert` splits on whether `h` goes before the first element of the
sorted left run. When it does not, `merge_insert_after` follows the merge down
the right run. Totality turns a `False` comparison into the reverse order, and
transitivity rules out a right element that would have to pass `h` without
passing the left head.

```ken
theorem merge_insert_after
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
      (h : a)
      (s1 : a)
      (st : List a)
      (ih : (zs : List a)
        → Equal
        (List a)
        (merge a le (insert a le h st) zs)
        (insert a le h (merge a le st zs)))
      (after : Equal Bool (le h s1) False)
      (ys : List a)
    : Equal
        (List a)
        (merge a le (Cons a s1 (insert a le h st)) ys)
        (insert a le h (merge a le (Cons a s1 st) ys)) =
  match ys {
    Nil ↦
      sym
        (List a)
        (insert a le h (Cons a s1 st))
        (Cons a s1 (insert a le h st))
        (insert_cons_false a le h s1 st after);
    Cons y yt ↦
      merge_insert_after_cons
        a
        le
        total
        transitive
        h
        s1
        st
        ih
        after
        y
        yt
        (merge_insert_after a le total transitive h s1 st ih after yt)
        (le s1 y)
        Refl
  }

theorem merge_insert_after_cons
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
      (h : a)
      (s1 : a)
      (st : List a)
      (ih : (zs : List a)
        → Equal
        (List a)
        (merge a le (insert a le h st) zs)
        (insert a le h (merge a le st zs)))
      (after : Equal Bool (le h s1) False)
      (y : a)
      (yt : List a)
      (ih_tail : Equal
        (List a)
        (merge a le (Cons a s1 (insert a le h st)) yt)
        (insert a le h (merge a le (Cons a s1 st) yt)))
      (decision : Bool)
    : Equal Bool (le s1 y) decision
      → Equal
        (List a)
        (merge a le (Cons a s1 (insert a le h st)) (Cons a y yt))
        (insert a le h (merge a le (Cons a s1 st) (Cons a y yt))) =
  match decision {
    True ↦
      λs1_first.
        trans
          (List a)
          (merge a le (Cons a s1 (insert a le h st)) (Cons a y yt))
          (Cons a s1 (insert a le h (merge a le st (Cons a y yt))))
          (insert a le h (merge a le (Cons a s1 st) (Cons a y yt)))
          (trans
            (List a)
            (merge a le (Cons a s1 (insert a le h st)) (Cons a y yt))
            (Cons a s1 (merge a le (insert a le h st) (Cons a y yt)))
            (Cons a s1 (insert a le h (merge a le st (Cons a y yt))))
            (merge_cons_true a le s1 (insert a le h st) y yt s1_first)
            (cong
              (List a)
              (List a)
              (merge a le (insert a le h st) (Cons a y yt))
              (insert a le h (merge a le st (Cons a y yt)))
              (Cons a s1)
              (ih (Cons a y yt))))
          (sym
            (List a)
            (insert a le h (merge a le (Cons a s1 st) (Cons a y yt)))
            (Cons a s1 (insert a le h (merge a le st (Cons a y yt))))
            (trans
              (List a)
              (insert a le h (merge a le (Cons a s1 st) (Cons a y yt)))
              (insert a le h (Cons a s1 (merge a le st (Cons a y yt))))
              (Cons a s1 (insert a le h (merge a le st (Cons a y yt))))
              (cong
                (List a)
                (List a)
                (merge a le (Cons a s1 st) (Cons a y yt))
                (Cons a s1 (merge a le st (Cons a y yt)))
                (insert a le h)
                (merge_cons_true a le s1 st y yt s1_first))
              (insert_cons_false a le h s1 (merge a le st (Cons a y yt)) after)));
    False ↦
      λy_first.
        trans
          (List a)
          (merge a le (Cons a s1 (insert a le h st)) (Cons a y yt))
          (Cons a y (insert a le h (merge a le (Cons a s1 st) yt)))
          (insert a le h (merge a le (Cons a s1 st) (Cons a y yt)))
          (trans
            (List a)
            (merge a le (Cons a s1 (insert a le h st)) (Cons a y yt))
            (Cons a y (merge a le (Cons a s1 (insert a le h st)) yt))
            (Cons a y (insert a le h (merge a le (Cons a s1 st) yt)))
            (merge_cons_false a le s1 (insert a le h st) y yt y_first)
            (cong
              (List a)
              (List a)
              (merge a le (Cons a s1 (insert a le h st)) yt)
              (insert a le h (merge a le (Cons a s1 st) yt))
              (Cons a y)
              ih_tail))
          (sym
            (List a)
            (insert a le h (merge a le (Cons a s1 st) (Cons a y yt)))
            (Cons a y (insert a le h (merge a le (Cons a s1 st) yt)))
            (trans
              (List a)
              (insert a le h (merge a le (Cons a s1 st) (Cons a y yt)))
              (insert a le h (Cons a y (merge a le (Cons a s1 st) yt)))
              (Cons a y (insert a le h (merge a le (Cons a s1 st) yt)))
              (cong
                (List a)
                (List a)
                (merge a le (Cons a s1 st) (Cons a y yt))
                (Cons a y (merge a le (Cons a s1 st) yt))
                (insert a le h)
                (merge_cons_false a le s1 st y yt y_first))
              (insert_cons_false
                a
                le
                h
                y
                (merge a le (Cons a s1 st) yt)
                (le_false_before
                  a
                  le
                  transitive
                  h
                  y
                  s1
                  (le h y)
                  Refl
                  (le_flip a le total s1 y y_first)
                  after))))
  }
```

When `h` goes first, `merge_head_insert` shows that it stays first after the
merge. The one impossible branch, where the right head precedes `h` but follows
the left head, is closed by transitivity.

```ken
theorem merge_head_insert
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
      (x2 : a)
      (xt2 : List a)
      (before : Equal Bool (le x x2) True)
      (ys : List a)
    : Equal
        (List a)
        (merge a le (Cons a x (Cons a x2 xt2)) ys)
        (insert a le x (merge a le (Cons a x2 xt2) ys)) =
  match ys {
    Nil ↦
      sym
        (List a)
        (insert a le x (Cons a x2 xt2))
        (Cons a x (Cons a x2 xt2))
        (insert_cons_true a le x x2 xt2 before);
    Cons y yt ↦
      merge_head_insert_cons
        a
        le
        transitive
        x
        x2
        xt2
        before
        y
        yt
        (merge_head_insert a le transitive x x2 xt2 before yt)
        (le x y)
        (le x2 y)
        Refl
        Refl
  }

theorem merge_head_insert_cons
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
      (x2 : a)
      (xt2 : List a)
      (before : Equal Bool (le x x2) True)
      (y : a)
      (yt : List a)
      (ih : Equal
        (List a)
        (merge a le (Cons a x (Cons a x2 xt2)) yt)
        (insert a le x (merge a le (Cons a x2 xt2) yt)))
      (d1 : Bool)
      (d2 : Bool)
    : Equal Bool (le x y) d1
      → Equal Bool (le x2 y) d2
      → Equal
        (List a)
        (merge a le (Cons a x (Cons a x2 xt2)) (Cons a y yt))
        (insert a le x (merge a le (Cons a x2 xt2) (Cons a y yt))) =
  match d1 {
    True ↦
      match d2 {
        True ↦
          λx_first.
            λx2_first.
              trans
                (List a)
                (merge a le (Cons a x (Cons a x2 xt2)) (Cons a y yt))
                (Cons a x (merge a le (Cons a x2 xt2) (Cons a y yt)))
                (insert a le x (merge a le (Cons a x2 xt2) (Cons a y yt)))
                (merge_cons_true a le x (Cons a x2 xt2) y yt x_first)
                (insert_head_ready
                  a
                  le
                  x
                  (merge a le (Cons a x2 xt2) (Cons a y yt))
                  x2
                  (merge a le xt2 (Cons a y yt))
                  (merge_cons_true a le x2 xt2 y yt x2_first)
                  before);
        False ↦
          λx_first.
            λy_first.
              trans
                (List a)
                (merge a le (Cons a x (Cons a x2 xt2)) (Cons a y yt))
                (Cons a x (merge a le (Cons a x2 xt2) (Cons a y yt)))
                (insert a le x (merge a le (Cons a x2 xt2) (Cons a y yt)))
                (merge_cons_true a le x (Cons a x2 xt2) y yt x_first)
                (insert_head_ready
                  a
                  le
                  x
                  (merge a le (Cons a x2 xt2) (Cons a y yt))
                  y
                  (merge a le (Cons a x2 xt2) yt)
                  (merge_cons_false a le x2 xt2 y yt y_first)
                  x_first)
      };
    False ↦
      match d2 {
        True ↦
          λy_before_x.
            λx2_first.
              absurd
                (trans
                  Bool
                  True
                  (le x y)
                  False
                  (sym Bool (le x y) True (transitive x x2 y before x2_first))
                  y_before_x);
        False ↦
          λy_before_x.
            λy_before_x2.
              trans
                (List a)
                (merge a le (Cons a x (Cons a x2 xt2)) (Cons a y yt))
                (Cons a y (insert a le x (merge a le (Cons a x2 xt2) yt)))
                (insert a le x (merge a le (Cons a x2 xt2) (Cons a y yt)))
                (trans
                  (List a)
                  (merge a le (Cons a x (Cons a x2 xt2)) (Cons a y yt))
                  (Cons a y (merge a le (Cons a x (Cons a x2 xt2)) yt))
                  (Cons a y (insert a le x (merge a le (Cons a x2 xt2) yt)))
                  (merge_cons_false a le x (Cons a x2 xt2) y yt y_before_x)
                  (cong
                    (List a)
                    (List a)
                    (merge a le (Cons a x (Cons a x2 xt2)) yt)
                    (insert a le x (merge a le (Cons a x2 xt2) yt))
                    (Cons a y)
                    ih))
                (sym
                  (List a)
                  (insert a le x (merge a le (Cons a x2 xt2) (Cons a y yt)))
                  (Cons a y (insert a le x (merge a le (Cons a x2 xt2) yt)))
                  (trans
                    (List a)
                    (insert a le x (merge a le (Cons a x2 xt2) (Cons a y yt)))
                    (insert a le x (Cons a y (merge a le (Cons a x2 xt2) yt)))
                    (Cons a y (insert a le x (merge a le (Cons a x2 xt2) yt)))
                    (cong
                      (List a)
                      (List a)
                      (merge a le (Cons a x2 xt2) (Cons a y yt))
                      (Cons a y (merge a le (Cons a x2 xt2) yt))
                      (insert a le x)
                      (merge_cons_false a le x2 xt2 y yt y_before_x2))
                    (insert_cons_false a le x y (merge a le (Cons a x2 xt2) yt) y_before_x)))
      }
  }

theorem merge_single_insert
      (a : Type) (le : a → a → Bool) (h : a) (ys : List a)
    : Equal (List a) (merge a le (Cons a h (Nil a)) ys) (insert a le h ys) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      merge_single_insert_cons a le h y yt (merge_single_insert a le h yt) (le h y) Refl
  }

theorem merge_single_insert_cons
      (a : Type)
      (le : a → a → Bool)
      (h : a)
      (y : a)
      (yt : List a)
      (ih : Equal (List a) (merge a le (Cons a h (Nil a)) yt) (insert a le h yt))
      (decision : Bool)
    : Equal Bool (le h y) decision
      → Equal
        (List a)
        (merge a le (Cons a h (Nil a)) (Cons a y yt))
        (insert a le h (Cons a y yt)) =
  match decision {
    True ↦
      λbefore.
        trans
          (List a)
          (merge a le (Cons a h (Nil a)) (Cons a y yt))
          (Cons a h (Cons a y yt))
          (insert a le h (Cons a y yt))
          (merge_cons_true a le h (Nil a) y yt before)
          (sym
            (List a)
            (insert a le h (Cons a y yt))
            (Cons a h (Cons a y yt))
            (insert_cons_true a le h y yt before));
    False ↦
      λafter.
        trans
          (List a)
          (merge a le (Cons a h (Nil a)) (Cons a y yt))
          (Cons a y (insert a le h yt))
          (insert a le h (Cons a y yt))
          (trans
            (List a)
            (merge a le (Cons a h (Nil a)) (Cons a y yt))
            (Cons a y (merge a le (Cons a h (Nil a)) yt))
            (Cons a y (insert a le h yt))
            (merge_cons_false a le h (Nil a) y yt after)
            (cong
              (List a)
              (List a)
              (merge a le (Cons a h (Nil a)) yt)
              (insert a le h yt)
              (Cons a y)
              ih))
          (sym
            (List a)
            (insert a le h (Cons a y yt))
            (Cons a y (insert a le h yt))
            (insert_cons_false a le h y yt after))
  }

theorem insert_head_ready
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (m : List a)
      (z : a)
      (r : List a)
      (shape : Equal (List a) m (Cons a z r))
      (first : Equal Bool (le x z) True)
    : Equal (List a) (Cons a x m) (insert a le x m) =
  trans
    (List a)
    (Cons a x m)
    (insert a le x (Cons a z r))
    (insert a le x m)
    (trans
      (List a)
      (Cons a x m)
      (Cons a x (Cons a z r))
      (insert a le x (Cons a z r))
      (cong (List a) (List a) m (Cons a z r) (Cons a x) shape)
      (sym
        (List a)
        (insert a le x (Cons a z r))
        (Cons a x (Cons a z r))
        (insert_cons_true a le x z r first)))
    (cong (List a) (List a) (Cons a z r) m (insert a le x) (sym (List a) m (Cons a z r) shape))
```

### Merging sorted runs

`merge_sorted` needs totality and sortedness of both inputs, not transitivity.
The order is adjacent-pair, and every new adjacent pair in the result is either
a pair from one input or the single comparison that chose the head.

```ken
pub theorem merge_sorted
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (xs : List a)
      (ys : List a)
      (sx : is_sorted a le xs)
      (sy : is_sorted a le ys)
    : is_sorted a le (merge a le xs ys) =
  merge_sorted_from a le total xs ys sx sy

theorem merge_sorted_from
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (xs : List a)
    : (ys : List a)
      → is_sorted a le xs
      → is_sorted a le ys
      → is_sorted a le (merge a le xs ys) =
  match xs {
    Nil ↦ λys. λsx. λsy. sy;
    Cons x xt ↦ λys. merge_sorted_left a le total x xt (merge_sorted_from a le total xt) ys
  }

theorem merge_sorted_left
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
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
        (merge a le xt zs))
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → is_sorted a le (merge a le (Cons a x xt) ys) =
  match ys {
    Nil ↦ λsx. λsy. sx;
    Cons y yt ↦
      match le x y eqn : order {
        True ↦
          λsx.
            λsy.
              list_sorted_cons
                a
                le
                x
                (merge a le xt (Cons a y yt))
                (ih (Cons a y yt) (list_sorted_tail a le x xt sx) sy)
                (merge_starts_after
                  a
                  le
                  x
                  xt
                  (Cons a y yt)
                  (list_sorted_head a le x xt sx)
                  order);
        False ↦
          λsx.
            λsy.
              list_sorted_cons
                a
                le
                y
                (merge a le (Cons a x xt) yt)
                (merge_sorted_left a le total x xt ih yt sx (list_sorted_tail a le y yt sy))
                (merge_starts_after
                  a
                  le
                  y
                  (Cons a x xt)
                  yt
                  (le_flip a le total x y order)
                  (list_sorted_head a le y yt sy))
      }
  }
```

`merge_starts_after` carries a lower bound to the merge, because the merge's
head is the head of one of its inputs. Matching on the comparison with `eqn`
refines the unfolded `merge` in the goal, so each branch closes with the
bound for the chosen side.

```ken
theorem merge_starts_after
      (a : Type) (le : a → a → Bool) (z : a) (xs : List a) (ys : List a)
    : starts_after a le z xs → starts_after a le z ys → starts_after a le z (merge a le xs ys) =
  match xs {
    Nil ↦ λbelow_xs. λbelow_ys. below_ys;
    Cons x xt ↦
      match ys {
        Nil ↦ λbelow_xs. λbelow_ys. below_xs;
        Cons y yt ↦
          match le x y eqn : order {
            True ↦ λbelow_xs. λbelow_ys. below_xs;
            False ↦ λbelow_xs. λbelow_ys. below_ys
          }
      }
  }
```

### Occurrence counts

`merge_perm` holds for any counting comparator `eqf`, with no premise on `le`
or `eqf` and no sortedness. `merge_count` shows that a merge has the summed
occurrence count of its inputs. The public `list_append::count` proof gives
the same sum for the append, and `count_left_first` and `count_right_first`
from `Derived` account for the head that each branch emits.

```ken
pub theorem merge_perm
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a) (eqf : a → a → Bool)
    : Perm a eqf (list_append a xs ys) (merge a le xs ys) =
  λq.
    trans
      Nat
      (count a eqf q (list_append a xs ys))
      (add (count a eqf q xs) (count a eqf q ys))
      (count a eqf q (merge a le xs ys))
      (list_append::count a eqf q xs ys)
      (sym
        Nat
        (count a eqf q (merge a le xs ys))
        (add (count a eqf q xs) (count a eqf q ys))
        (merge_count a le eqf q xs ys))

theorem merge_count
      (a : Type) (le : a → a → Bool) (eqf : a → a → Bool) (q : a) (xs : List a)
    : (ys : List a)
      → Equal Nat
        (count a eqf q (merge a le xs ys))
        (add (count a eqf q xs) (count a eqf q ys)) =
  match xs {
    Nil ↦
      λys.
        sym
          Nat
          (add Zero (count a eqf q ys))
          (count a eqf q ys)
          ((proof zero_l for add) (count a eqf q ys));
    Cons x xt ↦ λys. merge_count_left a le eqf q x xt (merge_count a le eqf q xt) ys
  }

theorem merge_count_left
      (a : Type)
      (le : a → a → Bool)
      (eqf : a → a → Bool)
      (q : a)
      (x : a)
      (xt : List a)
      (ih : (zs : List a)
        → Equal
        Nat
        (count a eqf q (merge a le xt zs))
        (add (count a eqf q xt) (count a eqf q zs)))
      (ys : List a)
    : Equal Nat
        (count a eqf q (merge a le (Cons a x xt) ys))
        (add (count a eqf q (Cons a x xt)) (count a eqf q ys)) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      match le x y eqn : order {
        True ↦
          count_left_first
            a
            eqf
            q
            x
            xt
            (merge a le xt (Cons a y yt))
            (Cons a y yt)
            (ih (Cons a y yt));
        False ↦
          (count_right_first
            a
            eqf
            q
            (count a eqf q (Cons a x xt))
            y
            yt
            (merge a le (Cons a x xt) yt)
            (merge_count_left a le eqf q x xt ih yt))
      }
  }
```

### Step lemmas

The remaining lemmas state one unfolding step each. `merge_cons_true` and
`merge_cons_false` evaluate one head comparison of `merge`, and
`insert_cons_true` and `insert_cons_false` do the same for the reference
`insert`. `le_flip` uses totality to reverse a `False` comparison, and
`le_false_before` uses transitivity to propagate one. `take_drop` splits a list
into its prefix and remainder.

```ken
theorem merge_cons_true
      (a : Type) (le : a → a → Bool) (x : a) (xt : List a) (y : a) (yt : List a)
    : Equal Bool (le x y) True
      → Equal
        (List a)
        (merge a le (Cons a x xt) (Cons a y yt))
        (Cons a x (merge a le xt (Cons a y yt))) =
  λbefore.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a x (merge a le xt (Cons a y yt));
            False ↦ Cons a y (merge_into a le x xt (merge a le xt) yt)
          })
          (Cons a x (merge a le xt (Cons a y yt))))
      Refl
      (sym Bool (le x y) True before)

theorem merge_cons_false
      (a : Type) (le : a → a → Bool) (x : a) (xt : List a) (y : a) (yt : List a)
    : Equal Bool (le x y) False
      → Equal
        (List a)
        (merge a le (Cons a x xt) (Cons a y yt))
        (Cons a y (merge a le (Cons a x xt) yt)) =
  λafter.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a x (merge a le xt (Cons a y yt));
            False ↦ Cons a y (merge_into a le x xt (merge a le xt) yt)
          })
          (Cons a y (merge a le (Cons a x xt) yt)))
      Refl
      (sym Bool (le x y) False after)

theorem insert_cons_true
      (a : Type) (le : a → a → Bool) (x : a) (h : a) (t : List a)
    : Equal Bool (le x h) True
      → Equal (List a) (insert a le x (Cons a h t)) (Cons a x (Cons a h t)) =
  λbefore.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a x (Cons a h t);
            False ↦ Cons a h (insert a le x t)
          })
          (Cons a x (Cons a h t)))
      Refl
      (sym Bool (le x h) True before)

theorem insert_cons_false
      (a : Type) (le : a → a → Bool) (x : a) (h : a) (t : List a)
    : Equal Bool (le x h) False
      → Equal (List a) (insert a le x (Cons a h t)) (Cons a h (insert a le x t)) =
  λafter.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a x (Cons a h t);
            False ↦ Cons a h (insert a le x t)
          })
          (Cons a h (insert a le x t)))
      Refl
      (sym Bool (le x h) False after)

theorem le_flip
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (x : a)
      (y : a)
      (left_false : Equal Bool (le x y) False)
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
      (cong Bool Bool (le x y) False (λdecision. bool_or decision (le y x)) left_false))
    (total x y)

theorem le_false_before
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
      (decision : Bool)
    : Equal Bool (le p q) decision
      → Equal Bool (le q r) True
      → Equal Bool (le p r) False
      → Equal Bool (le p q) False =
  match decision {
    True ↦
      λcomparison.
        λq_before_r.
          λp_after_r.
            absurd
              (trans
                Bool
                True
                (le p r)
                False
                (sym Bool (le p r) True (transitive p q r comparison q_before_r))
                p_after_r);
    False ↦ λcomparison. λq_before_r. λp_after_r. comparison
  }

theorem take_drop
      (a : Type) (n : Nat) (xs : List a)
    : Equal (List a) (list_append a (take a n xs) (drop a n xs)) xs =
  match n {
    Zero ↦ Refl;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons h t ↦
          cong
            (List a)
            (List a)
            (list_append a (take a m t) (drop a m t))
            t
            (Cons a h)
            (take_drop a m t)
      }
  }
```

## Design notes

**Fuel instead of a size measure.** Each half is shorter than its parent, but
showing that to the termination checker needs a well-founded measure on
lengths. Fuel equal to the input length gives a structural recursion with the
same calls. The agreement proof inducts on the same fuel and needs no lemma
about the fuel bound.

**Left-wins ties.** On equivalent heads the left run's element is emitted
first. Since the left run is the sorted prefix, equivalent elements keep their
input order. A merge that took the right head on a tie would put a later
element ahead of an earlier equivalent one, and the agreement law would be
false. The tie case is visible on two singleton runs:

```ken reject
fn merge_sort_reject_tie (x : Nat) (y : Nat) : Bool = True

const merge_sort_reject_left : List Nat = Cons Nat (Suc Zero) (Nil Nat)

const merge_sort_reject_right : List Nat = Cons Nat Zero (Nil Nat)

theorem merge_sort_reject_right_first
    : Equal
        (List Nat)
        (merge Nat merge_sort_reject_tie merge_sort_reject_left merge_sort_reject_right)
        (Cons Nat Zero merge_sort_reject_left) =
  Refl
```

**Local helpers.** `Derived` exports `take` but keeps its `drop` and the
take-drop decomposition private, and the catalog has no public halving
function on `Nat`. This package therefore defines `half`, `drop` and
`take_drop` privately. The step lemmas restate single unfolding steps of this
package's `merge` and of `Derived.insert`; no public export provides them.

## References

- Merge sort — Wikipedia — <https://en.wikipedia.org/wiki/Merge_sort> — the
  top-down algorithm, its stability, and its `O(n log n)` comparison bound.
- Donald E. Knuth, *The Art of Computer Programming, Volume 3: Sorting and
  Searching*, 2nd ed., §5.2.4 — merging and the analysis of sorting by merging.

## Trust & derivation

1. **Spec and WP.** Spec §3.8,
   [Stable merge sort](../../../../spec/50-stdlib/57-collections-and-views.md#38-stable-merge-sort);
   built by `CAT-SORTING-MERGE-SORT`. The conformance seed is
   [`seed-merge-sort.md`](../../../../conformance/stdlib/collections/seed-merge-sort.md).
2. **Public API.** `merge`, `merge_sort`, `merge_sorted`, `merge_perm` and
   `merge_sort_agrees`. Every other declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Call the sort or the merge | [Definition](#definition) |
   | Transport a reference-sort law | [Using it](#using-it) |
   | Read the agreement proof | [Agreement with the reference sort](#agreement-with-the-reference-sort) |
   | Merge sorted runs | [Merging sorted runs](#merging-sorted-runs) |
   | Carry counts through a merge | [Occurrence counts](#occurrence-counts) |

4. **Derivation path.** `merge` and `merge_into` are structural recursions on
   built-in `List`. `merge_sort` adds fuel, `length` from
   `Data.Collections.List`, `take` and `sort` from `Data.Collections.Derived`,
   and the private `half` and `drop`. The proofs use `Derived`'s `insert`,
   `is_sorted`, `starts_after`, `count` and `Perm` with their public bridges,
   `add` from `Data.Numeric.Nat.Arithmetic`, and `cong`, `sym` and `trans` from
   `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged.
6. **Proof families.** `merge_sort_agrees` rests on `merge_sort_fuel_agrees`,
   `merge_halves_agree`, `merge_sorted_runs` and the `merge_insert` family.
   `merge_sorted` rests on `merge_sorted_from`, `merge_sorted_left` and
   `merge_starts_after`. `merge_perm` rests on `merge_count` and
   `merge_count_left`. The step lemmas serve all three.
7. **Consumers.** The coreutils `sort` and `uniq` clients, ordering lines by
   `Ord Bytes`.
8. **Validation.** `crates/ken-elaborator/tests/cat_sorting_merge_sort.rs`
   checks the trust identity set and runs the seed's cases: the accepted rows,
   both refused twins at their closing `Refl`, the boundary rows, and the open
   law clients citing the owned theorems.
