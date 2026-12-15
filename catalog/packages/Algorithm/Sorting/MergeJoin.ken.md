# Joining two sorted inputs on a key

`Algorithm.Sorting.MergeJoin` walks two sorted lists together and pairs every
record of the first with every equivalent record of the second. Records with no
partner come out as single-side rows. The rows provably pair only equivalent
records, give each key as many joined rows as the product of its two input
counts, and keep each side's unmatched records in input order.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The `join` utility reads two files sorted on a join field and prints one line
for each pair of lines whose fields are equal. When a key occurs twice in the
first file and three times in the second, it prints six lines. With its
unpaired options it also prints the lines that found no partner. Its core is a
single pass over both inputs that holds a run of equal keys in one input while
the other input advances through it. This package supplies that pass for any
element type and any Boolean order, and proves the facts a client needs to
trust its output.

The contract is spec §3.11 of
[collections and views](../../../../spec/50-stdlib/57-collections-and-views.md#311-joining-two-sorted-inputs-on-a-key).
The rows are the `Compared` rows of
[`Algorithm.Sorting.SortedCompare`](SortedCompare.ken.md), which pairs
duplicates one for one, as `comm` needs. A join instead pairs them as a cross
product. Extracting keys, reading files, checking that the inputs are sorted,
and formatting output stay with the client. The walk depends on neither
`MergeSort` nor `Dedup`.

## Definition

The comparator `le x y` means that `x` may precede `y`, and two records join
when `eq_from_ord a le` holds between them, that is, when each may precede the
other. A client joining on a key passes an order that compares keys only. An
`InBoth x y` row keeps the first-input record `x` and the second-input record
`y`, since two records with equivalent keys can differ elsewhere. A record with
`k` partners appears in `k` rows.

`merge_join` emits a `SecondOnly` row for every record of the second input when
the first input is empty. Otherwise it hands the first head, the first tail and
the walk over that tail to `join_into`, defined below.

```ken
import Algorithm.Sorting.SortedCompare
  (Compared, FirstOnly, SecondOnly, InBoth, compared_common)

import Core.Classes.LawfulClasses (bool_and, bool_false_of_not_true, leq_nat)

import Core.Logic.Conjunction (And, and_fst, and_intro)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived
  (count, eq_from_ord, filter, is_sorted, list_sorted_head, list_sorted_tail, map, starts_after)

import Data.Numeric.Nat.Arithmetic (add, mul)

pub fn merge_join
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a)
    : List (Compared a) =
  match xs {
    Nil ↦ map a (Compared a) (SecondOnly a) ys;
    Cons x xt ↦ join_into a le x xt (merge_join a le xt) ys
  }
```

The walk is useful because of three laws, stated here and proved under
[Laws & proofs](#laws--proofs). `merge_join_sound` holds for every comparator
and every pair of lists: filtering the rows by `compared_keys_agree` changes
nothing, so every joined row pairs two equivalent records. The other two laws
need sorted inputs and a transitive comparator, but not a total one.
`merge_join_count` says that a value occurs in the joined first-input column as
many times as the product of its two input counts, counting with
`eq_from_ord`. `merge_join_unpaired` says that the first-only rows are exactly
the first input's records with no equivalent in the second input, in order and
with duplicates, and symmetrically for the second-only rows.

```ken
pub theorem merge_join_sound
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a)
    : Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le xs ys))
        (merge_join a le xs ys) =
  sound_from a le xs ys

pub theorem merge_join_count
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
        (count a (eq_from_ord a le) v (compared_common a (merge_join a le xs ys)))
        (mul (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys)) =
  joined_count_from a le transitive v xs ys sx sy

pub theorem merge_join_unpaired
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
    : And
        (Equal
          (List a)
          (compared_first_only a (merge_join a le xs ys))
          (filter a (no_equivalent_in a le ys) xs))
        (Equal
          (List a)
          (compared_second_only a (merge_join a le xs ys))
          (filter a (no_equivalent_in a le xs) ys)) =
  and_intro
    (Equal
      (List a)
      (compared_first_only a (merge_join a le xs ys))
      (filter a (no_equivalent_in a le ys) xs))
    (Equal
      (List a)
      (compared_second_only a (merge_join a le xs ys))
      (filter a (no_equivalent_in a le xs) ys))
    (unpaired_first_from a le transitive xs ys sx sy)
    (unpaired_second_from a le transitive xs ys sx sy)
```

The projections read the unpaired records back in row order.
`compared_first_only` keeps only `FirstOnly` records and `compared_second_only`
keeps only `SecondOnly` records; joined rows contribute to neither. The joined
first-input records are the column `compared_common` from `SortedCompare`.
`compared_keys_agree` is the row test of the soundness law, and
`no_equivalent_in a le others x` is true exactly when no record of `others` is
equivalent to `x`.

```ken
pub fn compared_first_only (a : Type) (rows : List (Compared a)) : List a =
  match rows {
    Nil ↦ Nil a;
    Cons row more ↦
      match row {
        FirstOnly x ↦ Cons a x (compared_first_only a more);
        SecondOnly y ↦ compared_first_only a more;
        InBoth x y ↦ compared_first_only a more
      }
  }

pub fn compared_second_only (a : Type) (rows : List (Compared a)) : List a =
  match rows {
    Nil ↦ Nil a;
    Cons row more ↦
      match row {
        FirstOnly x ↦ compared_second_only a more;
        SecondOnly y ↦ Cons a y (compared_second_only a more);
        InBoth x y ↦ compared_second_only a more
      }
  }

pub fn compared_keys_agree (a : Type) (le : a → a → Bool) (row : Compared a) : Bool =
  match row {
    FirstOnly x ↦ True;
    SecondOnly y ↦ True;
    InBoth x y ↦ eq_from_ord a le x y
  }

pub fn no_equivalent_in (a : Type) (le : a → a → Bool) (others : List a) (x : a) : Bool =
  leq_nat (count a (eq_from_ord a le) x others) Zero
```

`join_into` holds the first head `x` and walks the second input. When the
second input runs out, `x` becomes a `FirstOnly` row and the walk continues
with the first tail against the empty list. Otherwise it compares the heads
`x` and `y` in both directions:

| Comparison | Rows | Continue with |
| --- | --- | --- |
| `le x y = False` | `SecondOnly y` | `x` against the second tail |
| `le x y = True`, `le y x = False` | `FirstOnly x` | the first tail against `y` onward |
| `le x y = True`, `le y x = True` | `InBoth x y'` for each `y'` in the run | the first tail against `next` |

The continuation `rest` is the walk over the first tail, so each recursion
descends on one list, and the walk is total for any finite lists and any
comparator. It neither checks nor repairs sortedness.

```ken
fn join_into
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (rest : List a → List (Compared a))
      (ys : List a)
    : List (Compared a) =
  match ys {
    Nil ↦ Cons (Compared a) (FirstOnly a x) (rest (Nil a));
    Cons y yt ↦
      match le x y {
        True ↦
          match le y x {
            True ↦ join_run a le x (Cons a y yt) (rest (join_next a le x xt (Cons a y yt)));
            False ↦ Cons (Compared a) (FirstOnly a x) (rest (Cons a y yt))
          };
        False ↦ Cons (Compared a) (SecondOnly a y) (join_into a le x xt rest yt)
      }
  }
```

`join_run` emits one joined row for each record in the leading run of records
equivalent to `x`, then the rows `after` the run, with no list append.
`drop_run` removes the same run. Both stop at the first record that is not
equivalent to `x`.

```ken
fn join_run
      (a : Type) (le : a → a → Bool) (x : a) (ys : List a) (after : List (Compared a))
    : List (Compared a) =
  match ys {
    Nil ↦ after;
    Cons y yt ↦
      match eq_from_ord a le x y {
        True ↦ Cons (Compared a) (InBoth a x y) (join_run a le x yt after);
        False ↦ after
      }
  }

fn drop_run (a : Type) (le : a → a → Bool) (x : a) (ys : List a) : List a =
  match ys {
    Nil ↦ Nil a;
    Cons y yt ↦
      match eq_from_ord a le x y {
        True ↦ drop_run a le x yt;
        False ↦ Cons a y yt
      }
  }
```

`join_next` chooses where the first tail resumes after a run. When the next
first record is equivalent to `x`, the same run is still waiting for it, so the
second input is kept. Otherwise the run has been paired with every equivalent
first record and is dropped, so its records do not reappear as `SecondOnly`
rows. The lookahead reads only the head of the first tail.

```ken
fn join_next (a : Type) (le : a → a → Bool) (x : a) (xt : List a) (ys : List a) : List a =
  match xt {
    Nil ↦ drop_run a le x ys;
    Cons x2 more ↦
      match eq_from_ord a le x x2 {
        True ↦ ys;
        False ↦ drop_run a le x ys
      }
  }
```

## Using it

Joining `0 1 1 2` with `1 1 3` under the naturals' order pairs each of the
first input's `1`s with each of the second input's `1`s, four joined rows in
all. `0` and `2` have no partner in the second input, and `3` has none in the
first.

```ken example
import Core.Classes.LawfulClasses (leq_nat)

const merge_join_example_first : List Nat =
  Cons
    Nat
    Zero
    (Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))

const merge_join_example_second : List Nat =
  Cons Nat (Suc Zero) (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc (Suc Zero))) (Nil Nat)))

const merge_join_example_rows : List (Compared Nat) =
  merge_join Nat leq_nat merge_join_example_first merge_join_example_second

theorem merge_join_example_labels
    : Equal
        (List (Compared Nat))
        merge_join_example_rows
        (Cons
          (Compared Nat)
          (FirstOnly Nat Zero)
          (Cons
            (Compared Nat)
            (InBoth Nat (Suc Zero) (Suc Zero))
            (Cons
              (Compared Nat)
              (InBoth Nat (Suc Zero) (Suc Zero))
              (Cons
                (Compared Nat)
                (InBoth Nat (Suc Zero) (Suc Zero))
                (Cons
                  (Compared Nat)
                  (InBoth Nat (Suc Zero) (Suc Zero))
                  (Cons
                    (Compared Nat)
                    (FirstOnly Nat (Suc (Suc Zero)))
                    (Cons
                      (Compared Nat)
                      (SecondOnly Nat (Suc (Suc (Suc Zero))))
                      (Nil (Compared Nat))))))))) =
  Refl

theorem merge_join_example_unpaired_first
    : Equal
        (List Nat)
        (compared_first_only Nat merge_join_example_rows)
        (Cons Nat Zero (Cons Nat (Suc (Suc Zero)) (Nil Nat))) =
  Refl
```

A client that needs only the joined rows' agreement takes it from the
soundness law, which needs no premise.

```ken example
theorem merge_join_example_sound
      (a : Type) (le : a → a → Bool) (xs : List a) (ys : List a)
    : Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le xs ys))
        (merge_join a le xs ys) =
  merge_join_sound a le xs ys
```

## Laws & proofs

Each law is proved the way the walk is defined: by induction on the first
input, with an inner induction on the second input for a fixed first head. The
inner lemma receives the outer induction hypothesis for the first tail, which
is what the continuation `rest` computes.

The inner step splits on the two comparisons through `into_cases`, which takes
one proof for each row of the table above and gives the statement for the
walk. `join_rows` names the rows of one step by the two comparison results, and
`into_cases_by` rewrites with the comparison equations explicitly instead of
matching on `le x y` in the proof. A dependent match would also rewrite every
occurrence of `le x y` hidden inside the counts and filters of the law, which
the case proofs do not see. A match on `eq_from_ord a le x y` has the opposite
problem: its scrutinee is a computed term, so the match would not rewrite the
run helpers' tests at all. Their unfolding steps are therefore lemmas such as
`join_run_hit`, which take the test's result as an equation.

```ken
theorem into_cases
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (rest : List a → List (Compared a))
      (y : a)
      (yt : List a)
      (goal : List (Compared a) → Omega)
      (second : Equal
        Bool
        (le x y)
        False
        → goal
        (Cons (Compared a) (SecondOnly a y) (join_into a le x xt rest yt)))
      (first : Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y x)
        False
        → goal
        (Cons (Compared a) (FirstOnly a x) (rest (Cons a y yt))))
      (run : Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y x)
        True
        → goal
        (join_run a le x (Cons a y yt) (rest (join_next a le x xt (Cons a y yt)))))
    : goal (join_into a le x xt rest (Cons a y yt)) =
  into_cases_by
    a
    le
    x
    xt
    rest
    y
    yt
    goal
    second
    first
    run
    (le x y)
    (bool_refl (le x y))
    (le y x)
    (bool_refl (le y x))

theorem into_cases_by
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (rest : List a → List (Compared a))
      (y : a)
      (yt : List a)
      (goal : List (Compared a) → Omega)
      (second : Equal
        Bool
        (le x y)
        False
        → goal
        (Cons (Compared a) (SecondOnly a y) (join_into a le x xt rest yt)))
      (first : Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y x)
        False
        → goal
        (Cons (Compared a) (FirstOnly a x) (rest (Cons a y yt))))
      (run : Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y x)
        True
        → goal
        (join_run a le x (Cons a y yt) (rest (join_next a le x xt (Cons a y yt)))))
      (forward_value : Bool)
    : Equal Bool (le x y) forward_value
      → (backward_value : Bool)
      → Equal Bool (le y x) backward_value
      → goal (join_into a le x xt rest (Cons a y yt)) =
  match forward_value {
    True ↦
      λforward.
        λbackward_value.
          match backward_value {
            True ↦
              λbackward.
                J
                  (λd _. goal (join_rows a le x xt rest y yt d (le y x)))
                  (J
                    (λe _. goal (join_rows a le x xt rest y yt True e))
                    (run forward backward)
                    (sym Bool (le y x) True backward))
                  (sym Bool (le x y) True forward);
            False ↦
              λbackward.
                J
                  (λd _. goal (join_rows a le x xt rest y yt d (le y x)))
                  (J
                    (λe _. goal (join_rows a le x xt rest y yt True e))
                    (first forward backward)
                    (sym Bool (le y x) False backward))
                  (sym Bool (le x y) True forward)
          };
    False ↦
      λforward.
        λbackward_value.
          λbackward.
            J
              (λd _. goal (join_rows a le x xt rest y yt d (le y x)))
              (second forward)
              (sym Bool (le x y) False forward)
  }

fn join_rows
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (rest : List a → List (Compared a))
      (y : a)
      (yt : List a)
      (forward_value : Bool)
      (backward_value : Bool)
    : List (Compared a) =
  match forward_value {
    True ↦
      match backward_value {
        True ↦ join_run a le x (Cons a y yt) (rest (join_next a le x xt (Cons a y yt)));
        False ↦ Cons (Compared a) (FirstOnly a x) (rest (Cons a y yt))
      };
    False ↦ Cons (Compared a) (SecondOnly a y) (join_into a le x xt rest yt)
  }
```

### Joined rows agree

Every joined row comes from `join_run`, which emits `InBoth x y` only after its
test `eq_from_ord a le x y` succeeds, and `compared_keys_agree` reads exactly
that test. Single-side rows pass the filter by definition. No premise is
needed.

```ken
theorem sound_from
      (a : Type) (le : a → a → Bool) (xs : List a)
    : (ys : List a)
      → Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le xs ys))
        (merge_join a le xs ys) =
  match xs {
    Nil ↦ λys. second_only_rows_sound a le ys;
    Cons x xt ↦ λys. sound_step a le x xt (sound_from a le xt) ys
  }

theorem sound_step
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (xt : List a)
      (ih : (zs : List a)
        → Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le xt zs))
        (merge_join a le xt zs))
      (ys : List a)
    : Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le (Cons a x xt) ys))
        (merge_join a le (Cons a x xt) ys) =
  match ys {
    Nil ↦
      cong
        (List (Compared a))
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (merge_join a le xt (Nil a)))
        (merge_join a le xt (Nil a))
        (Cons (Compared a) (FirstOnly a x))
        (ih (Nil a));
    Cons y yt ↦
      into_cases
        a
        le
        x
        xt
        (merge_join a le xt)
        y
        yt
        (λrows.
          Equal (List (Compared a)) (filter (Compared a) (compared_keys_agree a le) rows) rows)
        (λforward.
          cong
            (List (Compared a))
            (List (Compared a))
            (filter (Compared a) (compared_keys_agree a le) (merge_join a le (Cons a x xt) yt))
            (merge_join a le (Cons a x xt) yt)
            (Cons (Compared a) (SecondOnly a y))
            (sound_step a le x xt ih yt))
        (λforward.
          λbackward.
            cong
              (List (Compared a))
              (List (Compared a))
              (filter
                (Compared a)
                (compared_keys_agree a le)
                (merge_join a le xt (Cons a y yt)))
              (merge_join a le xt (Cons a y yt))
              (Cons (Compared a) (FirstOnly a x))
              (ih (Cons a y yt)))
        (λforward.
          λbackward.
            run_sound
              a
              le
              x
              (Cons a y yt)
              (merge_join a le xt (join_next a le x xt (Cons a y yt)))
              (ih (join_next a le x xt (Cons a y yt))))
  }

theorem run_sound
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (ys : List a)
      (after : List (Compared a))
      (after_sound : Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) after)
        after)
    : Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (join_run a le x ys after))
        (join_run a le x ys after) =
  match ys {
    Nil ↦ after_sound;
    Cons y yt ↦
      match eq_from_ord a le x y eqn : paired {
        True ↦
          let
            keep = filter (Compared a) (compared_keys_agree a le);
            row = InBoth a x y;
            more = join_run a le x yt after;
            unfolded = join_run_hit a le x y yt after paired
          in
            trans
              (List (Compared a))
              (keep (join_run a le x (Cons a y yt) after))
              (keep (Cons (Compared a) row more))
              (join_run a le x (Cons a y yt) after)
              (cong
                (List (Compared a))
                (List (Compared a))
                (join_run a le x (Cons a y yt) after)
                (Cons (Compared a) row more)
                keep
                unfolded)
              (trans
                (List (Compared a))
                (keep (Cons (Compared a) row more))
                (Cons (Compared a) row (keep more))
                (join_run a le x (Cons a y yt) after)
                (filter_cons_keep (Compared a) (compared_keys_agree a le) row more paired)
                (trans
                  (List (Compared a))
                  (Cons (Compared a) row (keep more))
                  (Cons (Compared a) row more)
                  (join_run a le x (Cons a y yt) after)
                  (cong
                    (List (Compared a))
                    (List (Compared a))
                    (keep more)
                    more
                    (Cons (Compared a) row)
                    (run_sound a le x yt after after_sound))
                  (sym
                    (List (Compared a))
                    (join_run a le x (Cons a y yt) after)
                    (Cons (Compared a) row more)
                    unfolded)));
        False ↦
          let
            keep = filter (Compared a) (compared_keys_agree a le);
            unfolded = join_run_miss a le x y yt after paired
          in
            trans
              (List (Compared a))
              (keep (join_run a le x (Cons a y yt) after))
              after
              (join_run a le x (Cons a y yt) after)
              (trans
                (List (Compared a))
                (keep (join_run a le x (Cons a y yt) after))
                (keep after)
                after
                (cong
                  (List (Compared a))
                  (List (Compared a))
                  (join_run a le x (Cons a y yt) after)
                  after
                  keep
                  unfolded)
                after_sound)
              (sym (List (Compared a)) (join_run a le x (Cons a y yt) after) after unfolded)
      }
  }

theorem second_only_rows_sound
      (a : Type) (le : a → a → Bool) (ys : List a)
    : Equal
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (map a (Compared a) (SecondOnly a) ys))
        (map a (Compared a) (SecondOnly a) ys) =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦
      cong
        (List (Compared a))
        (List (Compared a))
        (filter (Compared a) (compared_keys_agree a le) (map a (Compared a) (SecondOnly a) yt))
        (map a (Compared a) (SecondOnly a) yt)
        (Cons (Compared a) (SecondOnly a y))
        (second_only_rows_sound a le yt)
  }
```

### Counting joined occurrences

Write `hits` for the occurrence count of `v` under `eq_from_ord a le`. The
inner step splits on the row the walk emits.

- A **second-only row** has `le x y = False`. If `v` matches `y`, no record of
  the sorted first input from `x` on can match `v`, so both sides of the law
  are zero. If `v` does not match `y`, the second count is unchanged.
- A **first-only row** has `le y x = False`. It is the mirror case: if `v`
  matches `x`, the second count is zero, and otherwise the first count is
  unchanged.
- A **run** emits one joined `x` for each record of the run. If `v` matches
  `x`, it matches every record of the run and, by sortedness and
  transitivity, no record after it, so the run contributes the whole second
  count. The walk then continues with the same second input when the next
  first record is also equivalent, which supplies the product's next copy of
  the second count. When the next first record is not equivalent, no later
  first record matches `v` and the dropped run leaves no match for `v` behind.
  If `v` does not match `x`, the run contributes nothing and dropping it does
  not change the second count.

`run_common_hit` and `run_common_miss` count the run's joined rows,
`next_count_hit` and `next_count_miss` account for the continuation, and
`drop_zero` and `count_drop` count what a dropped run leaves.

```ken
theorem joined_count_from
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
        (count a (eq_from_ord a le) v (compared_common a (merge_join a le xs ys)))
        (mul (count a (eq_from_ord a le) v xs) (count a (eq_from_ord a le) v ys)) =
  match xs {
    Nil ↦
      λys.
        λsx.
          λsy.
            let hits =
              count a (eq_from_ord a le) v
            in
              trans
                Nat
                (hits (compared_common a (map a (Compared a) (SecondOnly a) ys)))
                Zero
                (mul Zero (hits ys))
                (cong
                  (List a)
                  Nat
                  (compared_common a (map a (Compared a) (SecondOnly a) ys))
                  (Nil a)
                  hits
                  (second_only_rows_common a ys))
                (sym Nat (mul Zero (hits ys)) Zero ((proof zero_l for mul) (hits ys)));
    Cons x xt ↦
      λys. joined_count_step a le transitive v x xt (joined_count_from a le transitive v xt) ys
  }

theorem joined_count_step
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
        (count a (eq_from_ord a le) v (compared_common a (merge_join a le xt zs)))
        (mul (count a (eq_from_ord a le) v xt) (count a (eq_from_ord a le) v zs)))
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (merge_join a le (Cons a x xt) ys)))
        (mul (count a (eq_from_ord a le) v (Cons a x xt)) (count a (eq_from_ord a le) v ys)) =
  match ys {
    Nil ↦ λsx. λsy. ih (Nil a) (list_sorted_tail a le x xt sx) sy;
    Cons y yt ↦
      into_cases
        a
        le
        x
        xt
        (merge_join a le xt)
        y
        yt
        (λrows.
          is_sorted a le (Cons a x xt)
          → is_sorted a le (Cons a y yt)
          → Equal
            Nat
            (count a (eq_from_ord a le) v (compared_common a rows))
            (mul
              (count a (eq_from_ord a le) v (Cons a x xt))
              (count a (eq_from_ord a le) v (Cons a y yt))))
        (λforward.
          λsx.
            λsy.
              match eq_from_ord a le v y eqn : matched {
                True ↦
                  let
                    hits = count a (eq_from_ord a le) v;
                    advanced =
                      joined_count_step
                        a
                        le
                        transitive
                        v
                        x
                        xt
                        ih
                        yt
                        sx
                        (list_sorted_tail a le y yt sy);
                    none =
                      none_from
                        a
                        le
                        transitive
                        v
                        x
                        xt
                        sx
                        (le_not_before
                          a
                          le
                          transitive
                          x
                          v
                          y
                          ((proof left for bool_and) (le v y) (le y v) matched)
                          forward)
                  in
                    trans
                      Nat
                      (hits (compared_common a (merge_join a le (Cons a x xt) yt)))
                      (mul (hits (Cons a x xt)) (hits yt))
                      (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                      advanced
                      (mul_left_zero_both
                        (hits (Cons a x xt))
                        (hits yt)
                        (hits (Cons a y yt))
                        none);
                False ↦
                  let
                    hits = count a (eq_from_ord a le) v;
                    advanced =
                      joined_count_step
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
                      (hits (compared_common a (merge_join a le (Cons a x xt) yt)))
                      (mul (hits (Cons a x xt)) (hits yt))
                      (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                      advanced
                      (cong
                        Nat
                        Nat
                        (hits yt)
                        (hits (Cons a y yt))
                        (mul (hits (Cons a x xt)))
                        (sym
                          Nat
                          (hits (Cons a y yt))
                          (hits yt)
                          (count_cons_false a (eq_from_ord a le) v y yt matched)))
              })
        (λforward.
          λbackward.
            λsx.
              λsy.
                match eq_from_ord a le v x eqn : matched {
                  True ↦
                    let
                      hits = count a (eq_from_ord a le) v;
                      resumed = ih (Cons a y yt) (list_sorted_tail a le x xt sx) sy;
                      none =
                        none_from
                          a
                          le
                          transitive
                          v
                          y
                          yt
                          sy
                          (le_not_before
                            a
                            le
                            transitive
                            y
                            v
                            x
                            ((proof left for bool_and) (le v x) (le x v) matched)
                            backward)
                    in
                      trans
                        Nat
                        (hits (compared_common a (merge_join a le xt (Cons a y yt))))
                        (mul (hits xt) (hits (Cons a y yt)))
                        (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                        resumed
                        (mul_right_zero_both
                          (hits xt)
                          (hits (Cons a x xt))
                          (hits (Cons a y yt))
                          none);
                  False ↦
                    let
                      hits = count a (eq_from_ord a le) v;
                      resumed = ih (Cons a y yt) (list_sorted_tail a le x xt sx) sy
                    in
                      trans
                        Nat
                        (hits (compared_common a (merge_join a le xt (Cons a y yt))))
                        (mul (hits xt) (hits (Cons a y yt)))
                        (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                        resumed
                        (cong
                          Nat
                          Nat
                          (hits xt)
                          (hits (Cons a x xt))
                          (λc. mul c (hits (Cons a y yt)))
                          (sym
                            Nat
                            (hits (Cons a x xt))
                            (hits xt)
                            (count_cons_false a (eq_from_ord a le) v x xt matched)))
                })
        (λforward.
          λbackward.
            λsx.
              λsy.
                match eq_from_ord a le v x eqn : matched {
                  True ↦
                    let
                      hits = count a (eq_from_ord a le) v;
                      next = join_next a le x xt (Cons a y yt);
                      later = merge_join a le xt next;
                      resumed =
                        ih
                          next
                          (list_sorted_tail a le x xt sx)
                          (next_sorted a le x xt (Cons a y yt) sy)
                    in
                      trans
                        Nat
                        (hits (compared_common a (join_run a le x (Cons a y yt) later)))
                        (add (hits (compared_common a later)) (hits (Cons a y yt)))
                        (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                        (run_common_hit
                          a
                          le
                          transitive
                          v
                          x
                          matched
                          (Cons a y yt)
                          later
                          sy
                          forward)
                        (trans
                          Nat
                          (add (hits (compared_common a later)) (hits (Cons a y yt)))
                          (add (mul (hits xt) (hits next)) (hits (Cons a y yt)))
                          (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                          (cong
                            Nat
                            Nat
                            (hits (compared_common a later))
                            (mul (hits xt) (hits next))
                            (λc. add c (hits (Cons a y yt)))
                            resumed)
                          (next_count_hit
                            a
                            le
                            transitive
                            v
                            x
                            matched
                            xt
                            (Cons a y yt)
                            sx
                            sy
                            forward));
                  False ↦
                    let
                      hits = count a (eq_from_ord a le) v;
                      next = join_next a le x xt (Cons a y yt);
                      later = merge_join a le xt next;
                      resumed =
                        ih
                          next
                          (list_sorted_tail a le x xt sx)
                          (next_sorted a le x xt (Cons a y yt) sy)
                    in
                      trans
                        Nat
                        (hits (compared_common a (join_run a le x (Cons a y yt) later)))
                        (hits (compared_common a later))
                        (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                        (run_common_miss a le v x matched (Cons a y yt) later)
                        (trans
                          Nat
                          (hits (compared_common a later))
                          (mul (hits xt) (hits next))
                          (mul (hits (Cons a x xt)) (hits (Cons a y yt)))
                          resumed
                          (mul_cong
                            (hits xt)
                            (hits (Cons a x xt))
                            (hits next)
                            (hits (Cons a y yt))
                            (sym
                              Nat
                              (hits (Cons a x xt))
                              (hits xt)
                              (count_cons_false a (eq_from_ord a le) v x xt matched))
                            (next_count_miss a le transitive v x matched xt (Cons a y yt))))
                })
  }

theorem run_common_hit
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
      (matched : Equal Bool (eq_from_ord a le v x) True)
      (ys : List a)
      (after : List (Compared a))
    : is_sorted a le ys
      → starts_after a le x ys
      → Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (join_run a le x ys after)))
        (add
          (count a (eq_from_ord a le) v (compared_common a after))
          (count a (eq_from_ord a le) v ys)) =
  match ys {
    Nil ↦ λsorted. λbound. Refl;
    Cons y yt ↦
      λsorted.
        λbound.
          match eq_from_ord a le x y eqn : paired {
            True ↦
              let
                hits = count a (eq_from_ord a le) v;
                paired_before = hits (compared_common a after);
                more = join_run a le x yt after;
                unfolded = join_run_hit a le x y yt after paired;
                y_matched =
                  equivalent_matches
                    a
                    le
                    transitive
                    v
                    x
                    y
                    bound
                    ((proof right for bool_and) (le x y) (le y x) paired)
                    matched;
                rest_count =
                  run_common_hit
                    a
                    le
                    transitive
                    v
                    x
                    matched
                    yt
                    after
                    (list_sorted_tail a le y yt sorted)
                    (starts_after_chain
                      a
                      le
                      transitive
                      x
                      y
                      yt
                      bound
                      (list_sorted_head a le y yt sorted))
              in
                trans
                  Nat
                  (hits (compared_common a (join_run a le x (Cons a y yt) after)))
                  (hits (Cons a x (compared_common a more)))
                  (add paired_before (hits (Cons a y yt)))
                  (cong
                    (List (Compared a))
                    Nat
                    (join_run a le x (Cons a y yt) after)
                    (Cons (Compared a) (InBoth a x y) more)
                    (λrows. hits (compared_common a rows))
                    unfolded)
                  (trans
                    Nat
                    (hits (Cons a x (compared_common a more)))
                    (Suc (hits (compared_common a more)))
                    (add paired_before (hits (Cons a y yt)))
                    (count_cons_true a (eq_from_ord a le) v x (compared_common a more) matched)
                    (trans
                      Nat
                      (Suc (hits (compared_common a more)))
                      (Suc (add paired_before (hits yt)))
                      (add paired_before (hits (Cons a y yt)))
                      (cong
                        Nat
                        Nat
                        (hits (compared_common a more))
                        (add paired_before (hits yt))
                        Suc
                        rest_count)
                      (cong
                        Nat
                        Nat
                        (Suc (hits yt))
                        (hits (Cons a y yt))
                        (add paired_before)
                        (sym
                          Nat
                          (hits (Cons a y yt))
                          (Suc (hits yt))
                          (count_cons_true a (eq_from_ord a le) v y yt y_matched)))));
            False ↦
              let
                hits = count a (eq_from_ord a le) v;
                paired_before = hits (compared_common a after);
                none =
                  none_from
                    a
                    le
                    transitive
                    v
                    y
                    yt
                    sorted
                    (le_not_before
                      a
                      le
                      transitive
                      y
                      v
                      x
                      ((proof left for bool_and) (le v x) (le x v) matched)
                      (eq_miss_back a le x y bound paired))
              in
                trans
                  Nat
                  (hits (compared_common a (join_run a le x (Cons a y yt) after)))
                  paired_before
                  (add paired_before (hits (Cons a y yt)))
                  (cong
                    (List (Compared a))
                    Nat
                    (join_run a le x (Cons a y yt) after)
                    after
                    (λrows. hits (compared_common a rows))
                    (join_run_miss a le x y yt after paired))
                  (cong
                    Nat
                    Nat
                    Zero
                    (hits (Cons a y yt))
                    (add paired_before)
                    (sym Nat (hits (Cons a y yt)) Zero none))
          }
  }

theorem run_common_miss
      (a : Type)
      (le : a → a → Bool)
      (v : a)
      (x : a)
      (missed : Equal Bool (eq_from_ord a le v x) False)
      (ys : List a)
      (after : List (Compared a))
    : Equal Nat
        (count a (eq_from_ord a le) v (compared_common a (join_run a le x ys after)))
        (count a (eq_from_ord a le) v (compared_common a after)) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      match eq_from_ord a le x y eqn : paired {
        True ↦
          let
            hits = count a (eq_from_ord a le) v;
            more = join_run a le x yt after
          in
            trans
              Nat
              (hits (compared_common a (join_run a le x (Cons a y yt) after)))
              (hits (Cons a x (compared_common a more)))
              (hits (compared_common a after))
              (cong
                (List (Compared a))
                Nat
                (join_run a le x (Cons a y yt) after)
                (Cons (Compared a) (InBoth a x y) more)
                (λrows. hits (compared_common a rows))
                (join_run_hit a le x y yt after paired))
              (trans
                Nat
                (hits (Cons a x (compared_common a more)))
                (hits (compared_common a more))
                (hits (compared_common a after))
                (count_cons_false a (eq_from_ord a le) v x (compared_common a more) missed)
                (run_common_miss a le v x missed yt after));
        False ↦
          let hits =
            count a (eq_from_ord a le) v
          in
            cong
              (List (Compared a))
              Nat
              (join_run a le x (Cons a y yt) after)
              after
              (λrows. hits (compared_common a rows))
              (join_run_miss a le x y yt after paired)
      }
  }

theorem next_count_hit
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
      (matched : Equal Bool (eq_from_ord a le v x) True)
      (xt : List a)
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → starts_after a le x ys
      → Equal Nat
        (add
          (mul
            (count a (eq_from_ord a le) v xt)
            (count a (eq_from_ord a le) v (join_next a le x xt ys)))
          (count a (eq_from_ord a le) v ys))
        (mul (count a (eq_from_ord a le) v (Cons a x xt)) (count a (eq_from_ord a le) v ys)) =
  match xt {
    Nil ↦
      λsx.
        λsy.
          λbound.
            let
              hits = count a (eq_from_ord a le) v;
              paired = hits ys
            in
              trans
                Nat
                (add (mul Zero (hits (drop_run a le x ys))) paired)
                paired
                (mul (hits (Cons a x (Nil a))) paired)
                (trans
                  Nat
                  (add (mul Zero (hits (drop_run a le x ys))) paired)
                  (add Zero paired)
                  paired
                  (cong
                    Nat
                    Nat
                    (mul Zero (hits (drop_run a le x ys)))
                    Zero
                    (λc. add c paired)
                    ((proof zero_l for mul) (hits (drop_run a le x ys))))
                  ((proof zero_l for add) paired))
                (sym
                  Nat
                  (mul (hits (Cons a x (Nil a))) paired)
                  paired
                  (trans
                    Nat
                    (mul (hits (Cons a x (Nil a))) paired)
                    (mul (Suc Zero) paired)
                    paired
                    (cong
                      Nat
                      Nat
                      (hits (Cons a x (Nil a)))
                      (Suc Zero)
                      (λc. mul c paired)
                      (count_cons_true a (eq_from_ord a le) v x (Nil a) matched))
                    ((proof one_l for mul) paired)));
    Cons x2 more ↦
      λsx.
        λsy.
          λbound.
            match eq_from_ord a le x x2 eqn : repeated {
              True ↦
                let
                  hits = count a (eq_from_ord a le) v;
                  paired = hits ys;
                  later = hits (Cons a x2 more);
                  x_count = count_cons_true a (eq_from_ord a le) v x (Cons a x2 more) matched
                in
                  trans
                    Nat
                    (add (mul later (hits (join_next a le x (Cons a x2 more) ys))) paired)
                    (add (mul later paired) paired)
                    (mul (hits (Cons a x (Cons a x2 more))) paired)
                    (cong
                      (List a)
                      Nat
                      (join_next a le x (Cons a x2 more) ys)
                      ys
                      (λnext. add (mul later (hits next)) paired)
                      (join_next_keep a le x x2 more ys repeated))
                    (trans
                      Nat
                      (add (mul later paired) paired)
                      (mul (Suc later) paired)
                      (mul (hits (Cons a x (Cons a x2 more))) paired)
                      (sym
                        Nat
                        (mul (Suc later) paired)
                        (add (mul later paired) paired)
                        (mul_suc_left later paired))
                      (cong
                        Nat
                        Nat
                        (Suc later)
                        (hits (Cons a x (Cons a x2 more)))
                        (λc. mul c paired)
                        (sym Nat (hits (Cons a x (Cons a x2 more))) (Suc later) x_count)));
              False ↦
                let
                  hits = count a (eq_from_ord a le) v;
                  paired = hits ys;
                  later = hits (Cons a x2 more);
                  x_count = count_cons_true a (eq_from_ord a le) v x (Cons a x2 more) matched;
                  next_empty =
                    trans
                      Nat
                      (hits (join_next a le x (Cons a x2 more) ys))
                      (hits (drop_run a le x ys))
                      Zero
                      (cong
                        (List a)
                        Nat
                        (join_next a le x (Cons a x2 more) ys)
                        (drop_run a le x ys)
                        hits
                        (join_next_drop a le x x2 more ys repeated))
                      (drop_zero a le transitive v x matched ys sy bound);
                  later_empty =
                    none_from
                      a
                      le
                      transitive
                      v
                      x2
                      more
                      (list_sorted_tail a le x (Cons a x2 more) sx)
                      (le_not_before
                        a
                        le
                        transitive
                        x2
                        v
                        x
                        ((proof left for bool_and) (le v x) (le x v) matched)
                        (eq_miss_back
                          a
                          le
                          x
                          x2
                          (and_fst
                            (Equal Bool (le x x2) True)
                            (is_sorted a le (Cons a x2 more))
                            sx)
                          repeated))
                in
                  trans
                    Nat
                    (add (mul later (hits (join_next a le x (Cons a x2 more) ys))) paired)
                    paired
                    (mul (hits (Cons a x (Cons a x2 more))) paired)
                    (trans
                      Nat
                      (add (mul later (hits (join_next a le x (Cons a x2 more) ys))) paired)
                      (add Zero paired)
                      paired
                      (cong
                        Nat
                        Nat
                        (hits (join_next a le x (Cons a x2 more) ys))
                        Zero
                        (λn. add (mul later n) paired)
                        next_empty)
                      ((proof zero_l for add) paired))
                    (sym
                      Nat
                      (mul (hits (Cons a x (Cons a x2 more))) paired)
                      paired
                      (trans
                        Nat
                        (mul (hits (Cons a x (Cons a x2 more))) paired)
                        (mul (Suc Zero) paired)
                        paired
                        (cong
                          Nat
                          Nat
                          (hits (Cons a x (Cons a x2 more)))
                          (Suc Zero)
                          (λc. mul c paired)
                          (trans
                            Nat
                            (hits (Cons a x (Cons a x2 more)))
                            (Suc later)
                            (Suc Zero)
                            x_count
                            (cong Nat Nat later Zero Suc later_empty)))
                        ((proof one_l for mul) paired)))
            }
  }

theorem next_count_miss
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
      (missed : Equal Bool (eq_from_ord a le v x) False)
      (xt : List a)
      (ys : List a)
    : Equal Nat
        (count a (eq_from_ord a le) v (join_next a le x xt ys))
        (count a (eq_from_ord a le) v ys) =
  match xt {
    Nil ↦ count_drop a le transitive v x missed ys;
    Cons x2 more ↦
      match eq_from_ord a le x x2 eqn : repeated {
        True ↦
          let hits =
            count a (eq_from_ord a le) v
          in
            cong
              (List a)
              Nat
              (join_next a le x (Cons a x2 more) ys)
              ys
              hits
              (join_next_keep a le x x2 more ys repeated);
        False ↦
          let hits =
            count a (eq_from_ord a le) v
          in
            trans
              Nat
              (hits (join_next a le x (Cons a x2 more) ys))
              (hits (drop_run a le x ys))
              (hits ys)
              (cong
                (List a)
                Nat
                (join_next a le x (Cons a x2 more) ys)
                (drop_run a le x ys)
                hits
                (join_next_drop a le x x2 more ys repeated))
              (count_drop a le transitive v x missed ys)
      }
  }

theorem count_drop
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
      (missed : Equal Bool (eq_from_ord a le v x) False)
      (ys : List a)
    : Equal Nat
        (count a (eq_from_ord a le) v (drop_run a le x ys))
        (count a (eq_from_ord a le) v ys) =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦
      match eq_from_ord a le x y eqn : paired {
        True ↦
          let
            hits = count a (eq_from_ord a le) v;
            y_missed =
              equivalent_misses
                a
                le
                transitive
                v
                x
                y
                ((proof left for bool_and) (le x y) (le y x) paired)
                ((proof right for bool_and) (le x y) (le y x) paired)
                missed
          in
            trans
              Nat
              (hits (drop_run a le x (Cons a y yt)))
              (hits yt)
              (hits (Cons a y yt))
              (trans
                Nat
                (hits (drop_run a le x (Cons a y yt)))
                (hits (drop_run a le x yt))
                (hits yt)
                (cong
                  (List a)
                  Nat
                  (drop_run a le x (Cons a y yt))
                  (drop_run a le x yt)
                  hits
                  (drop_run_hit a le x y yt paired))
                (count_drop a le transitive v x missed yt))
              (sym
                Nat
                (hits (Cons a y yt))
                (hits yt)
                (count_cons_false a (eq_from_ord a le) v y yt y_missed));
        False ↦
          let hits =
            count a (eq_from_ord a le) v
          in
            cong
              (List a)
              Nat
              (drop_run a le x (Cons a y yt))
              (Cons a y yt)
              hits
              (drop_run_miss a le x y yt paired)
      }
  }

theorem drop_zero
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
      (matched : Equal Bool (eq_from_ord a le v x) True)
      (ys : List a)
    : is_sorted a le ys
      → starts_after a le x ys
      → Equal Nat (count a (eq_from_ord a le) v (drop_run a le x ys)) Zero =
  match ys {
    Nil ↦ λsorted. λbound. Proved;
    Cons y yt ↦
      λsorted.
        λbound.
          match eq_from_ord a le x y eqn : paired {
            True ↦
              let hits =
                count a (eq_from_ord a le) v
              in
                trans
                  Nat
                  (hits (drop_run a le x (Cons a y yt)))
                  (hits (drop_run a le x yt))
                  Zero
                  (cong
                    (List a)
                    Nat
                    (drop_run a le x (Cons a y yt))
                    (drop_run a le x yt)
                    hits
                    (drop_run_hit a le x y yt paired))
                  (drop_zero
                    a
                    le
                    transitive
                    v
                    x
                    matched
                    yt
                    (list_sorted_tail a le y yt sorted)
                    (starts_after_chain
                      a
                      le
                      transitive
                      x
                      y
                      yt
                      bound
                      (list_sorted_head a le y yt sorted)));
            False ↦
              let hits =
                count a (eq_from_ord a le) v
              in
                trans
                  Nat
                  (hits (drop_run a le x (Cons a y yt)))
                  (hits (Cons a y yt))
                  Zero
                  (cong
                    (List a)
                    Nat
                    (drop_run a le x (Cons a y yt))
                    (Cons a y yt)
                    hits
                    (drop_run_miss a le x y yt paired))
                  (none_from
                    a
                    le
                    transitive
                    v
                    y
                    yt
                    sorted
                    (le_not_before
                      a
                      le
                      transitive
                      y
                      v
                      x
                      ((proof left for bool_and) (le v x) (le x v) matched)
                      (eq_miss_back a le x y bound paired)))
          }
  }

theorem next_sorted
      (a : Type) (le : a → a → Bool) (x : a) (xt : List a) (ys : List a)
    : is_sorted a le ys → is_sorted a le (join_next a le x xt ys) =
  match xt {
    Nil ↦ λsorted. drop_sorted a le x ys sorted;
    Cons x2 more ↦
      λsorted.
        match eq_from_ord a le x x2 eqn : repeated {
          True ↦
            J
              (λl _. is_sorted a le l)
              sorted
              (sym
                (List a)
                (join_next a le x (Cons a x2 more) ys)
                ys
                (join_next_keep a le x x2 more ys repeated));
          False ↦
            J
              (λl _. is_sorted a le l)
              (drop_sorted a le x ys sorted)
              (sym
                (List a)
                (join_next a le x (Cons a x2 more) ys)
                (drop_run a le x ys)
                (join_next_drop a le x x2 more ys repeated))
        }
  }

theorem drop_sorted
      (a : Type) (le : a → a → Bool) (x : a) (ys : List a)
    : is_sorted a le ys → is_sorted a le (drop_run a le x ys) =
  match ys {
    Nil ↦ λsorted. sorted;
    Cons y yt ↦
      λsorted.
        match eq_from_ord a le x y eqn : paired {
          True ↦
            J
              (λl _. is_sorted a le l)
              (drop_sorted a le x yt (list_sorted_tail a le y yt sorted))
              (sym
                (List a)
                (drop_run a le x (Cons a y yt))
                (drop_run a le x yt)
                (drop_run_hit a le x y yt paired));
          False ↦
            J
              (λl _. is_sorted a le l)
              sorted
              (sym
                (List a)
                (drop_run a le x (Cons a y yt))
                (Cons a y yt)
                (drop_run_miss a le x y yt paired))
        }
  }
```

### Unpaired rows

The first-only law follows the walk with the second input it is currently
compared against, and the filter on the right-hand side is against the whole
second input. The two agree because every record the walk passes over cannot
match any first record still to come.

- A **second-only row** drops `y`. Neither `x` nor any later first record may
  precede `y`, so none is equivalent to it. `filter_agree` turns that bound
  into equal filters.
- A **first-only row** keeps `x`, which matches nothing in the sorted second
  input from `y` on.
- A **run** omits `x`, which has a partner. When the run is dropped, the next
  first record is not equivalent to `x`, so neither it nor any later first
  record may precede `x`. None of them is equivalent to a record of the run,
  and dropping the run does not change their filter.

The second-only law is the mirror image. After a run, its right-hand side
removes the run's records, which are equivalent to `x`. `past_run` shows that
this filter equals the walk's continuation over the dropped list.
`unpaired_absorb` covers a kept run: the next first record is equivalent to
`x`, so it has the same partners.

```ken
theorem unpaired_first_from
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
    : (ys : List a)
      → is_sorted a le xs
      → is_sorted a le ys
      → Equal
        (List a)
        (compared_first_only a (merge_join a le xs ys))
        (filter a (no_equivalent_in a le ys) xs) =
  match xs {
    Nil ↦ λys. λsx. λsy. second_only_rows_first_only a ys;
    Cons x xt ↦
      λys. unpaired_first_step a le transitive x xt (unpaired_first_from a le transitive xt) ys
  }

theorem unpaired_first_step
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
        (List a)
        (compared_first_only a (merge_join a le xt zs))
        (filter a (no_equivalent_in a le zs) xt))
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → Equal
        (List a)
        (compared_first_only a (merge_join a le (Cons a x xt) ys))
        (filter a (no_equivalent_in a le ys) (Cons a x xt)) =
  match ys {
    Nil ↦
      λsx.
        λsy.
          cong
            (List a)
            (List a)
            (compared_first_only a (merge_join a le xt (Nil a)))
            (filter a (no_equivalent_in a le (Nil a)) xt)
            (Cons a x)
            (ih (Nil a) (list_sorted_tail a le x xt sx) sy);
    Cons y yt ↦
      into_cases
        a
        le
        x
        xt
        (merge_join a le xt)
        y
        yt
        (λrows.
          is_sorted a le (Cons a x xt)
          → is_sorted a le (Cons a y yt)
          → Equal
            (List a)
            (compared_first_only a rows)
            (filter a (no_equivalent_in a le (Cons a y yt)) (Cons a x xt)))
        (λforward.
          λsx.
            λsy.
              trans
                (List a)
                (compared_first_only a (merge_join a le (Cons a x xt) yt))
                (filter a (no_equivalent_in a le yt) (Cons a x xt))
                (filter a (no_equivalent_in a le (Cons a y yt)) (Cons a x xt))
                (unpaired_first_step
                  a
                  le
                  transitive
                  x
                  xt
                  ih
                  yt
                  sx
                  (list_sorted_tail a le y yt sy))
                (filter_agree
                  a
                  le
                  transitive
                  (no_equivalent_in a le yt)
                  (no_equivalent_in a le (Cons a y yt))
                  y
                  (λw.
                    λw_after_y.
                      unpaired_at
                        a
                        le
                        yt
                        w
                        (count a (eq_from_ord a le) w (Cons a y yt))
                        (sym
                          Nat
                          (count a (eq_from_ord a le) w (Cons a y yt))
                          (count a (eq_from_ord a le) w yt)
                          (count_cons_false
                            a
                            (eq_from_ord a le)
                            w
                            y
                            yt
                            (bool_and_false_left (le w y) (le y w) w_after_y))))
                  x
                  xt
                  sx
                  forward))
        (λforward.
          λbackward.
            λsx.
              λsy.
                let
                  unpaired = no_equivalent_in a le (Cons a y yt);
                  x_free =
                    unpaired_at
                      a
                      le
                      (Cons a y yt)
                      x
                      Zero
                      (none_from a le transitive x y yt sy backward)
                in
                  trans
                    (List a)
                    (Cons a x (compared_first_only a (merge_join a le xt (Cons a y yt))))
                    (Cons a x (filter a unpaired xt))
                    (filter a unpaired (Cons a x xt))
                    (cong
                      (List a)
                      (List a)
                      (compared_first_only a (merge_join a le xt (Cons a y yt)))
                      (filter a unpaired xt)
                      (Cons a x)
                      (ih (Cons a y yt) (list_sorted_tail a le x xt sx) sy))
                    (sym
                      (List a)
                      (filter a unpaired (Cons a x xt))
                      (Cons a x (filter a unpaired xt))
                      (filter_cons_keep a unpaired x xt x_free)))
        (λforward.
          λbackward.
            λsx.
              λsy.
                let
                  unpaired = no_equivalent_in a le (Cons a y yt);
                  next = join_next a le x xt (Cons a y yt);
                  later = merge_join a le xt next;
                  x_paired =
                    unpaired_at
                      a
                      le
                      (Cons a y yt)
                      x
                      (Suc (count a (eq_from_ord a le) x yt))
                      (count_cons_true
                        a
                        (eq_from_ord a le)
                        x
                        y
                        yt
                        ((proof intro for bool_and) (le x y) (le y x) forward backward))
                in
                  trans
                    (List a)
                    (compared_first_only a (join_run a le x (Cons a y yt) later))
                    (compared_first_only a later)
                    (filter a unpaired (Cons a x xt))
                    (first_only_join_run a le x (Cons a y yt) later)
                    (trans
                      (List a)
                      (compared_first_only a later)
                      (filter a (no_equivalent_in a le next) xt)
                      (filter a unpaired (Cons a x xt))
                      (ih
                        next
                        (list_sorted_tail a le x xt sx)
                        (next_sorted a le x xt (Cons a y yt) sy))
                      (trans
                        (List a)
                        (filter a (no_equivalent_in a le next) xt)
                        (filter a unpaired xt)
                        (filter a unpaired (Cons a x xt))
                        (next_first_agree a le transitive x xt (Cons a y yt) sx)
                        (sym
                          (List a)
                          (filter a unpaired (Cons a x xt))
                          (filter a unpaired xt)
                          (filter_cons_skip a unpaired x xt x_paired)))))
  }

theorem next_first_agree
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
      (xt : List a)
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → Equal
        (List a)
        (filter a (no_equivalent_in a le (join_next a le x xt ys)) xt)
        (filter a (no_equivalent_in a le ys) xt) =
  match xt {
    Nil ↦ λsx. Proved;
    Cons x2 more ↦
      λsx.
        match eq_from_ord a le x x2 eqn : repeated {
          True ↦
            cong
              (List a)
              (List a)
              (join_next a le x (Cons a x2 more) ys)
              ys
              (λnext. filter a (no_equivalent_in a le next) (Cons a x2 more))
              (join_next_keep a le x x2 more ys repeated);
          False ↦
            trans
              (List a)
              (filter
                a
                (no_equivalent_in a le (join_next a le x (Cons a x2 more) ys))
                (Cons a x2 more))
              (filter a (no_equivalent_in a le (drop_run a le x ys)) (Cons a x2 more))
              (filter a (no_equivalent_in a le ys) (Cons a x2 more))
              (cong
                (List a)
                (List a)
                (join_next a le x (Cons a x2 more) ys)
                (drop_run a le x ys)
                (λnext. filter a (no_equivalent_in a le next) (Cons a x2 more))
                (join_next_drop a le x x2 more ys repeated))
              (filter_agree
                a
                le
                transitive
                (no_equivalent_in a le (drop_run a le x ys))
                (no_equivalent_in a le ys)
                x
                (λw.
                  λw_after_x.
                    unpaired_at
                      a
                      le
                      (drop_run a le x ys)
                      w
                      (count a (eq_from_ord a le) w ys)
                      (count_drop
                        a
                        le
                        transitive
                        w
                        x
                        (bool_and_false_left (le w x) (le x w) w_after_x)
                        ys))
                x2
                more
                (list_sorted_tail a le x (Cons a x2 more) sx)
                (eq_miss_back
                  a
                  le
                  x
                  x2
                  (and_fst (Equal Bool (le x x2) True) (is_sorted a le (Cons a x2 more)) sx)
                  repeated))
        }
  }

theorem unpaired_second_from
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
    : (ys : List a)
      → is_sorted a le xs
      → is_sorted a le ys
      → Equal
        (List a)
        (compared_second_only a (merge_join a le xs ys))
        (filter a (no_equivalent_in a le xs) ys) =
  match xs {
    Nil ↦
      λys.
        λsx.
          λsy.
            trans
              (List a)
              (compared_second_only a (map a (Compared a) (SecondOnly a) ys))
              ys
              (filter a (no_equivalent_in a le (Nil a)) ys)
              (second_only_rows_second_only a ys)
              (sym
                (List a)
                (filter a (no_equivalent_in a le (Nil a)) ys)
                ys
                (filter_none_unpaired a le ys));
    Cons x xt ↦
      λys.
        unpaired_second_step a le transitive x xt (unpaired_second_from a le transitive xt) ys
  }

theorem unpaired_second_step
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
        (List a)
        (compared_second_only a (merge_join a le xt zs))
        (filter a (no_equivalent_in a le xt) zs))
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → Equal
        (List a)
        (compared_second_only a (merge_join a le (Cons a x xt) ys))
        (filter a (no_equivalent_in a le (Cons a x xt)) ys) =
  match ys {
    Nil ↦ λsx. λsy. ih (Nil a) (list_sorted_tail a le x xt sx) sy;
    Cons y yt ↦
      into_cases
        a
        le
        x
        xt
        (merge_join a le xt)
        y
        yt
        (λrows.
          is_sorted a le (Cons a x xt)
          → is_sorted a le (Cons a y yt)
          → Equal
            (List a)
            (compared_second_only a rows)
            (filter a (no_equivalent_in a le (Cons a x xt)) (Cons a y yt)))
        (λforward.
          λsx.
            λsy.
              let
                unpaired = no_equivalent_in a le (Cons a x xt);
                y_free =
                  unpaired_at
                    a
                    le
                    (Cons a x xt)
                    y
                    Zero
                    (none_from a le transitive y x xt sx forward)
              in
                trans
                  (List a)
                  (Cons a y (compared_second_only a (merge_join a le (Cons a x xt) yt)))
                  (Cons a y (filter a unpaired yt))
                  (filter a unpaired (Cons a y yt))
                  (cong
                    (List a)
                    (List a)
                    (compared_second_only a (merge_join a le (Cons a x xt) yt))
                    (filter a unpaired yt)
                    (Cons a y)
                    (unpaired_second_step
                      a
                      le
                      transitive
                      x
                      xt
                      ih
                      yt
                      sx
                      (list_sorted_tail a le y yt sy)))
                  (sym
                    (List a)
                    (filter a unpaired (Cons a y yt))
                    (Cons a y (filter a unpaired yt))
                    (filter_cons_keep a unpaired y yt y_free)))
        (λforward.
          λbackward.
            λsx.
              λsy.
                trans
                  (List a)
                  (compared_second_only a (merge_join a le xt (Cons a y yt)))
                  (filter a (no_equivalent_in a le xt) (Cons a y yt))
                  (filter a (no_equivalent_in a le (Cons a x xt)) (Cons a y yt))
                  (ih (Cons a y yt) (list_sorted_tail a le x xt sx) sy)
                  (filter_agree
                    a
                    le
                    transitive
                    (no_equivalent_in a le xt)
                    (no_equivalent_in a le (Cons a x xt))
                    x
                    (λw.
                      λw_after_x.
                        unpaired_at
                          a
                          le
                          xt
                          w
                          (count a (eq_from_ord a le) w (Cons a x xt))
                          (sym
                            Nat
                            (count a (eq_from_ord a le) w (Cons a x xt))
                            (count a (eq_from_ord a le) w xt)
                            (count_cons_false
                              a
                              (eq_from_ord a le)
                              w
                              x
                              xt
                              (bool_and_false_left (le w x) (le x w) w_after_x))))
                    y
                    yt
                    sy
                    backward))
        (λforward.
          λbackward.
            λsx.
              λsy.
                let
                  next = join_next a le x xt (Cons a y yt);
                  later = merge_join a le xt next
                in
                  trans
                    (List a)
                    (compared_second_only a (join_run a le x (Cons a y yt) later))
                    (compared_second_only a later)
                    (filter a (no_equivalent_in a le (Cons a x xt)) (Cons a y yt))
                    (second_only_join_run a le x (Cons a y yt) later)
                    (trans
                      (List a)
                      (compared_second_only a later)
                      (filter a (no_equivalent_in a le xt) next)
                      (filter a (no_equivalent_in a le (Cons a x xt)) (Cons a y yt))
                      (ih
                        next
                        (list_sorted_tail a le x xt sx)
                        (next_sorted a le x xt (Cons a y yt) sy))
                      (next_second_agree a le transitive x xt (Cons a y yt) sx sy forward)))
  }

theorem next_second_agree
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
      (xt : List a)
      (ys : List a)
    : is_sorted a le (Cons a x xt)
      → is_sorted a le ys
      → starts_after a le x ys
      → Equal
        (List a)
        (filter a (no_equivalent_in a le xt) (join_next a le x xt ys))
        (filter a (no_equivalent_in a le (Cons a x xt)) ys) =
  match xt {
    Nil ↦
      λsx.
        λsy.
          λbound.
            sym
              (List a)
              (filter a (no_equivalent_in a le (Cons a x (Nil a))) ys)
              (filter a (no_equivalent_in a le (Nil a)) (drop_run a le x ys))
              (past_run a le transitive x (Nil a) ys sy bound);
    Cons x2 more ↦
      λsx.
        λsy.
          λbound.
            match eq_from_ord a le x x2 eqn : repeated {
              True ↦
                let
                  later = Cons a x2 more;
                  unpaired = no_equivalent_in a le later
                in
                  trans
                    (List a)
                    (filter a unpaired (join_next a le x later ys))
                    (filter a unpaired ys)
                    (filter a (no_equivalent_in a le (Cons a x later)) ys)
                    (cong
                      (List a)
                      (List a)
                      (join_next a le x later ys)
                      ys
                      (filter a unpaired)
                      (join_next_keep a le x x2 more ys repeated))
                    (filter_ext
                      a
                      unpaired
                      (no_equivalent_in a le (Cons a x later))
                      (λw. unpaired_absorb a le transitive w x x2 more repeated)
                      ys);
              False ↦
                let
                  later = Cons a x2 more;
                  unpaired = no_equivalent_in a le later
                in
                  trans
                    (List a)
                    (filter a unpaired (join_next a le x later ys))
                    (filter a unpaired (drop_run a le x ys))
                    (filter a (no_equivalent_in a le (Cons a x later)) ys)
                    (cong
                      (List a)
                      (List a)
                      (join_next a le x later ys)
                      (drop_run a le x ys)
                      (filter a unpaired)
                      (join_next_drop a le x x2 more ys repeated))
                    (sym
                      (List a)
                      (filter a (no_equivalent_in a le (Cons a x later)) ys)
                      (filter a unpaired (drop_run a le x ys))
                      (past_run a le transitive x later ys sy bound))
            }
  }

theorem past_run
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
      (others : List a)
      (ys : List a)
    : is_sorted a le ys
      → starts_after a le x ys
      → Equal
        (List a)
        (filter a (no_equivalent_in a le (Cons a x others)) ys)
        (filter a (no_equivalent_in a le others) (drop_run a le x ys)) =
  match ys {
    Nil ↦ λsorted. λbound. Proved;
    Cons y yt ↦
      λsorted.
        λbound.
          match eq_from_ord a le x y eqn : paired {
            True ↦
              let
                with_x = no_equivalent_in a le (Cons a x others);
                without_x = no_equivalent_in a le others;
                y_paired =
                  unpaired_at
                    a
                    le
                    (Cons a x others)
                    y
                    (Suc (count a (eq_from_ord a le) y others))
                    (count_cons_true
                      a
                      (eq_from_ord a le)
                      y
                      x
                      others
                      ((proof intro for bool_and)
                        (le y x)
                        (le x y)
                        ((proof right for bool_and) (le x y) (le y x) paired)
                        ((proof left for bool_and) (le x y) (le y x) paired)))
              in
                trans
                  (List a)
                  (filter a with_x (Cons a y yt))
                  (filter a with_x yt)
                  (filter a without_x (drop_run a le x (Cons a y yt)))
                  (filter_cons_skip a with_x y yt y_paired)
                  (trans
                    (List a)
                    (filter a with_x yt)
                    (filter a without_x (drop_run a le x yt))
                    (filter a without_x (drop_run a le x (Cons a y yt)))
                    (past_run
                      a
                      le
                      transitive
                      x
                      others
                      yt
                      (list_sorted_tail a le y yt sorted)
                      (starts_after_chain
                        a
                        le
                        transitive
                        x
                        y
                        yt
                        bound
                        (list_sorted_head a le y yt sorted)))
                    (sym
                      (List a)
                      (filter a without_x (drop_run a le x (Cons a y yt)))
                      (filter a without_x (drop_run a le x yt))
                      (cong
                        (List a)
                        (List a)
                        (drop_run a le x (Cons a y yt))
                        (drop_run a le x yt)
                        (filter a without_x)
                        (drop_run_hit a le x y yt paired))));
            False ↦
              let
                with_x = no_equivalent_in a le (Cons a x others);
                without_x = no_equivalent_in a le others
              in
                trans
                  (List a)
                  (filter a with_x (Cons a y yt))
                  (filter a without_x (Cons a y yt))
                  (filter a without_x (drop_run a le x (Cons a y yt)))
                  (filter_agree
                    a
                    le
                    transitive
                    with_x
                    without_x
                    x
                    (λw.
                      λw_after_x.
                        unpaired_at
                          a
                          le
                          (Cons a x others)
                          w
                          (count a (eq_from_ord a le) w others)
                          (count_cons_false
                            a
                            (eq_from_ord a le)
                            w
                            x
                            others
                            (bool_and_false_left (le w x) (le x w) w_after_x)))
                    y
                    yt
                    sorted
                    (eq_miss_back a le x y bound paired))
                  (sym
                    (List a)
                    (filter a without_x (drop_run a le x (Cons a y yt)))
                    (filter a without_x (Cons a y yt))
                    (cong
                      (List a)
                      (List a)
                      (drop_run a le x (Cons a y yt))
                      (Cons a y yt)
                      (filter a without_x)
                      (drop_run_miss a le x y yt paired)))
          }
  }

theorem unpaired_absorb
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
      (w : a)
      (x : a)
      (x2 : a)
      (more : List a)
      (repeated : Equal Bool (eq_from_ord a le x x2) True)
    : Equal Bool
        (no_equivalent_in a le (Cons a x2 more) w)
        (no_equivalent_in a le (Cons a x (Cons a x2 more)) w) =
  match eq_from_ord a le w x eqn : matched {
    True ↦
      let
        hits = count a (eq_from_ord a le) w;
        later = Cons a x2 more
      in
        trans
          Bool
          (no_equivalent_in a le later w)
          False
          (no_equivalent_in a le (Cons a x later) w)
          (cong
            Nat
            Bool
            (hits later)
            (Suc (hits more))
            (λn. leq_nat n Zero)
            (count_cons_true
              a
              (eq_from_ord a le)
              w
              x2
              more
              (equivalent_matches
                a
                le
                transitive
                w
                x
                x2
                ((proof left for bool_and) (le x x2) (le x2 x) repeated)
                ((proof right for bool_and) (le x x2) (le x2 x) repeated)
                matched)))
          (sym
            Bool
            (no_equivalent_in a le (Cons a x later) w)
            False
            (cong
              Nat
              Bool
              (hits (Cons a x later))
              (Suc (hits later))
              (λn. leq_nat n Zero)
              (count_cons_true a (eq_from_ord a le) w x later matched)));
    False ↦
      let
        hits = count a (eq_from_ord a le) w;
        later = Cons a x2 more
      in
        cong
          Nat
          Bool
          (hits later)
          (hits (Cons a x later))
          (λn. leq_nat n Zero)
          (sym
            Nat
            (hits (Cons a x later))
            (hits later)
            (count_cons_false a (eq_from_ord a le) w x later matched))
  }

theorem filter_agree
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
      (p : a → Bool)
      (q : a → Bool)
      (bound : a)
      (agree : (w : a) → Equal Bool (le w bound) False → Equal Bool (p w) (q w))
      (h : a)
      (t : List a)
    : is_sorted a le (Cons a h t)
      → Equal Bool (le h bound) False
      → Equal (List a) (filter a p (Cons a h t)) (filter a q (Cons a h t)) =
  match t {
    Nil ↦ λsorted. λh_after. filter_cons_cong a p q h (Nil a) (agree h h_after) Proved;
    Cons next rest ↦
      λsorted.
        λh_after.
          filter_cons_cong
            a
            p
            q
            h
            (Cons a next rest)
            (agree h h_after)
            (filter_agree
              a
              le
              transitive
              p
              q
              bound
              agree
              next
              rest
              (list_sorted_tail a le h (Cons a next rest) sorted)
              (le_not_from
                a
                le
                transitive
                h
                next
                bound
                (and_fst
                  (Equal Bool (le h next) True)
                  (is_sorted a le (Cons a next rest))
                  sorted)
                h_after))
  }

theorem filter_ext
      (a : Type)
      (p : a → Bool)
      (q : a → Bool)
      (agree : (w : a) → Equal Bool (p w) (q w))
      (xs : List a)
    : Equal (List a) (filter a p xs) (filter a q xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦ filter_cons_cong a p q h t (agree h) (filter_ext a p q agree t)
  }

theorem filter_cons_cong
      (a : Type)
      (p : a → Bool)
      (q : a → Bool)
      (h : a)
      (t : List a)
      (same : Equal Bool (p h) (q h))
      (tails : Equal (List a) (filter a p t) (filter a q t))
    : Equal (List a) (filter a p (Cons a h t)) (filter a q (Cons a h t)) =
  match p h eqn : decided {
    True ↦
      trans
        (List a)
        (filter a p (Cons a h t))
        (Cons a h (filter a p t))
        (filter a q (Cons a h t))
        (filter_cons_keep a p h t decided)
        (trans
          (List a)
          (Cons a h (filter a p t))
          (Cons a h (filter a q t))
          (filter a q (Cons a h t))
          (cong (List a) (List a) (filter a p t) (filter a q t) (Cons a h) tails)
          (sym
            (List a)
            (filter a q (Cons a h t))
            (Cons a h (filter a q t))
            (filter_cons_keep
              a
              q
              h
              t
              (trans Bool (q h) (p h) True (sym Bool (p h) (q h) same) decided))));
    False ↦
      trans
        (List a)
        (filter a p (Cons a h t))
        (filter a p t)
        (filter a q (Cons a h t))
        (filter_cons_skip a p h t decided)
        (trans
          (List a)
          (filter a p t)
          (filter a q t)
          (filter a q (Cons a h t))
          tails
          (sym
            (List a)
            (filter a q (Cons a h t))
            (filter a q t)
            (filter_cons_skip
              a
              q
              h
              t
              (trans Bool (q h) (p h) False (sym Bool (p h) (q h) same) decided))))
  }

theorem filter_none_unpaired
      (a : Type) (le : a → a → Bool) (ys : List a)
    : Equal (List a) (filter a (no_equivalent_in a le (Nil a)) ys) ys =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦
      cong
        (List a)
        (List a)
        (filter a (no_equivalent_in a le (Nil a)) yt)
        yt
        (Cons a y)
        (filter_none_unpaired a le yt)
  }
```

### Step lemmas

The remaining lemmas state one fact each. The `_hit`, `_miss`, `_keep` and
`_drop` lemmas evaluate one step of the run helpers and the lookahead.
`filter_cons_keep`, `filter_cons_skip`, `count_cons_true` and
`count_cons_false` evaluate one step of `filter` and `count`, and
`unpaired_at` evaluates `no_equivalent_in` from a count. The row lemmas project
the rows of an empty first input and of a run. The `mul` lemmas rewrite under
`mul` and use a zero count on either side. `none_from` shows that no record of
a sorted list matches a value its head does not precede, and the remaining
order and `Bool` lemmas push a comparison through transitivity.

```ken
theorem join_run_hit
      (a : Type) (le : a → a → Bool) (x : a) (y : a) (yt : List a) (after : List (Compared a))
    : Equal Bool (eq_from_ord a le x y) True
      → Equal
        (List (Compared a))
        (join_run a le x (Cons a y yt) after)
        (Cons (Compared a) (InBoth a x y) (join_run a le x yt after)) =
  λpaired.
    J
      (λdecision _.
        Equal
          (List (Compared a))
          (match decision {
            True ↦ Cons (Compared a) (InBoth a x y) (join_run a le x yt after);
            False ↦ after
          })
          (Cons (Compared a) (InBoth a x y) (join_run a le x yt after)))
      Refl
      (sym Bool (eq_from_ord a le x y) True paired)

theorem join_run_miss
      (a : Type) (le : a → a → Bool) (x : a) (y : a) (yt : List a) (after : List (Compared a))
    : Equal Bool (eq_from_ord a le x y) False
      → Equal (List (Compared a)) (join_run a le x (Cons a y yt) after) after =
  λunpaired.
    J
      (λdecision _.
        Equal
          (List (Compared a))
          (match decision {
            True ↦ Cons (Compared a) (InBoth a x y) (join_run a le x yt after);
            False ↦ after
          })
          after)
      Refl
      (sym Bool (eq_from_ord a le x y) False unpaired)

theorem drop_run_hit
      (a : Type) (le : a → a → Bool) (x : a) (y : a) (yt : List a)
    : Equal Bool (eq_from_ord a le x y) True
      → Equal (List a) (drop_run a le x (Cons a y yt)) (drop_run a le x yt) =
  λpaired.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ drop_run a le x yt;
            False ↦ Cons a y yt
          })
          (drop_run a le x yt))
      Refl
      (sym Bool (eq_from_ord a le x y) True paired)

theorem drop_run_miss
      (a : Type) (le : a → a → Bool) (x : a) (y : a) (yt : List a)
    : Equal Bool (eq_from_ord a le x y) False
      → Equal (List a) (drop_run a le x (Cons a y yt)) (Cons a y yt) =
  λunpaired.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ drop_run a le x yt;
            False ↦ Cons a y yt
          })
          (Cons a y yt))
      Refl
      (sym Bool (eq_from_ord a le x y) False unpaired)

theorem join_next_keep
      (a : Type) (le : a → a → Bool) (x : a) (x2 : a) (more : List a) (ys : List a)
    : Equal Bool (eq_from_ord a le x x2) True
      → Equal (List a) (join_next a le x (Cons a x2 more) ys) ys =
  λrepeated.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ ys;
            False ↦ drop_run a le x ys
          })
          ys)
      Refl
      (sym Bool (eq_from_ord a le x x2) True repeated)

theorem join_next_drop
      (a : Type) (le : a → a → Bool) (x : a) (x2 : a) (more : List a) (ys : List a)
    : Equal Bool (eq_from_ord a le x x2) False
      → Equal (List a) (join_next a le x (Cons a x2 more) ys) (drop_run a le x ys) =
  λchanged.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ ys;
            False ↦ drop_run a le x ys
          })
          (drop_run a le x ys))
      Refl
      (sym Bool (eq_from_ord a le x x2) False changed)

theorem filter_cons_keep
      (a : Type) (p : a → Bool) (h : a) (t : List a)
    : Equal Bool (p h) True
      → Equal (List a) (filter a p (Cons a h t)) (Cons a h (filter a p t)) =
  λkept.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a h (filter a p t);
            False ↦ filter a p t
          })
          (Cons a h (filter a p t)))
      Refl
      (sym Bool (p h) True kept)

theorem filter_cons_skip
      (a : Type) (p : a → Bool) (h : a) (t : List a)
    : Equal Bool (p h) False → Equal (List a) (filter a p (Cons a h t)) (filter a p t) =
  λskipped.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a h (filter a p t);
            False ↦ filter a p t
          })
          (filter a p t))
      Refl
      (sym Bool (p h) False skipped)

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

theorem unpaired_at
      (a : Type)
      (le : a → a → Bool)
      (others : List a)
      (w : a)
      (n : Nat)
      (counted : Equal Nat (count a (eq_from_ord a le) w others) n)
    : Equal Bool (no_equivalent_in a le others w) (leq_nat n Zero) =
  cong Nat Bool (count a (eq_from_ord a le) w others) n (λk. leq_nat k Zero) counted

theorem first_only_join_run
      (a : Type) (le : a → a → Bool) (x : a) (ys : List a) (after : List (Compared a))
    : Equal
        (List a)
        (compared_first_only a (join_run a le x ys after))
        (compared_first_only a after) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      match eq_from_ord a le x y eqn : paired {
        True ↦
          trans
            (List a)
            (compared_first_only a (join_run a le x (Cons a y yt) after))
            (compared_first_only a (join_run a le x yt after))
            (compared_first_only a after)
            (cong
              (List (Compared a))
              (List a)
              (join_run a le x (Cons a y yt) after)
              (Cons (Compared a) (InBoth a x y) (join_run a le x yt after))
              (compared_first_only a)
              (join_run_hit a le x y yt after paired))
            (first_only_join_run a le x yt after);
        False ↦
          cong
            (List (Compared a))
            (List a)
            (join_run a le x (Cons a y yt) after)
            after
            (compared_first_only a)
            (join_run_miss a le x y yt after paired)
      }
  }

theorem second_only_join_run
      (a : Type) (le : a → a → Bool) (x : a) (ys : List a) (after : List (Compared a))
    : Equal
        (List a)
        (compared_second_only a (join_run a le x ys after))
        (compared_second_only a after) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      match eq_from_ord a le x y eqn : paired {
        True ↦
          trans
            (List a)
            (compared_second_only a (join_run a le x (Cons a y yt) after))
            (compared_second_only a (join_run a le x yt after))
            (compared_second_only a after)
            (cong
              (List (Compared a))
              (List a)
              (join_run a le x (Cons a y yt) after)
              (Cons (Compared a) (InBoth a x y) (join_run a le x yt after))
              (compared_second_only a)
              (join_run_hit a le x y yt after paired))
            (second_only_join_run a le x yt after);
        False ↦
          cong
            (List (Compared a))
            (List a)
            (join_run a le x (Cons a y yt) after)
            after
            (compared_second_only a)
            (join_run_miss a le x y yt after paired)
      }
  }

theorem second_only_rows_first_only
      (a : Type) (ys : List a)
    : Equal (List a) (compared_first_only a (map a (Compared a) (SecondOnly a) ys)) (Nil a) =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦ second_only_rows_first_only a yt
  }

theorem second_only_rows_second_only
      (a : Type) (ys : List a)
    : Equal (List a) (compared_second_only a (map a (Compared a) (SecondOnly a) ys)) ys =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦
      cong
        (List a)
        (List a)
        (compared_second_only a (map a (Compared a) (SecondOnly a) yt))
        yt
        (Cons a y)
        (second_only_rows_second_only a yt)
  }

theorem second_only_rows_common
      (a : Type) (ys : List a)
    : Equal (List a) (compared_common a (map a (Compared a) (SecondOnly a) ys)) (Nil a) =
  match ys {
    Nil ↦ Proved;
    Cons y yt ↦ second_only_rows_common a yt
  }

theorem mul_cong
      (p : Nat) (p2 : Nat) (q : Nat) (q2 : Nat) (left : Equal Nat p p2) (right : Equal Nat q q2)
    : Equal Nat (mul p q) (mul p2 q2) =
  trans
    Nat
    (mul p q)
    (mul p2 q)
    (mul p2 q2)
    (cong Nat Nat p p2 (λfirst. mul first q) left)
    (cong Nat Nat q q2 (mul p2) right)

theorem mul_left_zero_both
      (p : Nat) (q : Nat) (q2 : Nat) (empty : Equal Nat p Zero)
    : Equal Nat (mul p q) (mul p q2) =
  trans
    Nat
    (mul p q)
    Zero
    (mul p q2)
    (trans
      Nat
      (mul p q)
      (mul Zero q)
      Zero
      (cong Nat Nat p Zero (λfirst. mul first q) empty)
      ((proof zero_l for mul) q))
    (sym
      Nat
      (mul p q2)
      Zero
      (trans
        Nat
        (mul p q2)
        (mul Zero q2)
        Zero
        (cong Nat Nat p Zero (λfirst. mul first q2) empty)
        ((proof zero_l for mul) q2)))

theorem mul_right_zero_both
      (p : Nat) (p2 : Nat) (q : Nat) (empty : Equal Nat q Zero)
    : Equal Nat (mul p q) (mul p2 q) =
  trans
    Nat
    (mul p q)
    Zero
    (mul p2 q)
    (cong Nat Nat q Zero (mul p) empty)
    (sym Nat (mul p2 q) Zero (cong Nat Nat q Zero (mul p2) empty))

theorem mul_suc_left (m : Nat) (n : Nat) : Equal Nat (mul (Suc m) n) (add (mul m n) n) =
  trans
    Nat
    (mul (Suc m) n)
    (mul n (Suc m))
    (add (mul m n) n)
    ((proof comm for mul) (Suc m) n)
    (cong Nat Nat (mul n m) (mul m n) (λc. add c n) ((proof comm for mul) n m))

theorem none_from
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
      (h : a)
      (t : List a)
    : is_sorted a le (Cons a h t)
      → Equal Bool (le h v) False
      → Equal Nat (count a (eq_from_ord a le) v (Cons a h t)) Zero =
  match t {
    Nil ↦
      λsorted.
        λh_after.
          count_cons_false
            a
            (eq_from_ord a le)
            v
            h
            (Nil a)
            (bool_and_false_right (le v h) (le h v) h_after);
    Cons next rest ↦
      λsorted.
        λh_after.
          trans
            Nat
            (count a (eq_from_ord a le) v (Cons a h (Cons a next rest)))
            (count a (eq_from_ord a le) v (Cons a next rest))
            Zero
            (count_cons_false
              a
              (eq_from_ord a le)
              v
              h
              (Cons a next rest)
              (bool_and_false_right (le v h) (le h v) h_after))
            (none_from
              a
              le
              transitive
              v
              next
              rest
              (list_sorted_tail a le h (Cons a next rest) sorted)
              (le_not_from
                a
                le
                transitive
                h
                next
                v
                (and_fst
                  (Equal Bool (le h next) True)
                  (is_sorted a le (Cons a next rest))
                  sorted)
                h_after))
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

theorem eq_miss_back
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (y : a)
      (forward : Equal Bool (le x y) True)
      (missed : Equal Bool (eq_from_ord a le x y) False)
    : Equal Bool (le y x) False =
  trans
    Bool
    (le y x)
    (eq_from_ord a le x y)
    False
    (sym
      Bool
      (eq_from_ord a le x y)
      (le y x)
      (cong Bool Bool (le x y) True (λd. bool_and d (le y x)) forward))
    missed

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

theorem le_not_before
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
      (v : a)
      (w : a)
      (v_before_w : Equal Bool (le v w) True)
      (p_after_w : Equal Bool (le p w) False)
    : Equal Bool (le p v) False =
  bool_false_of_not_true
    (le p v)
    (λp_before_v.
      bool_true_false_absurd (le p w) (transitive p v w p_before_v v_before_w) p_after_w)

theorem bool_and_false_left
      (p : Bool) (q : Bool) (p_false : Equal Bool p False)
    : Equal Bool (bool_and p q) False =
  cong Bool Bool p False (λd. bool_and d q) p_false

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

**A run is held, not consumed.** `SortedCompare` advances both cursors on a
common row, so equal keys pair one for one. A join must pair each first record
of a run with the whole equivalent run of the second input. The walk emits the
run for the current first record and then decides, by looking one record ahead
in the first input, whether the next first record needs the same run. The
lookahead keeps each recursion structural: the walk over the first tail is the
continuation, and only the second input it receives changes.

**Fused run output.** `join_run` takes the rows that follow the run as an
argument, so the run's joined rows are emitted in front of them without
building a separate list and appending it.

**Soundness needs no premise.** The joined rows are emitted only where the
equivalence test succeeds, so `merge_join_sound` holds even on unsorted input.
The count and unpaired laws need sorted inputs. On unsorted input a record can
be passed over before its equivalent arrives. Here `1 0` against `0` emits the
second input's `0` before reaching the first input's `0`, and the two `0`s are
never joined:

```ken reject
import Core.Classes.LawfulClasses (leq_nat)

const merge_join_reject_unsorted : List Nat = Cons Nat (Suc Zero) (Cons Nat Zero (Nil Nat))

const merge_join_reject_zero : List Nat = Cons Nat Zero (Nil Nat)

theorem merge_join_reject_joins_unsorted
    : Equal
        (List Nat)
        (compared_common
          Nat
          (merge_join Nat leq_nat merge_join_reject_unsorted merge_join_reject_zero))
        merge_join_reject_zero =
  Refl
```

**No totality.** The laws use only transitivity. A pair of records that the
comparator orders in neither direction is not joined, and the order facts the
proofs need come from the comparisons the walk has already made.

**Local helpers.** The step lemmas restate single unfolding steps of this
package's walk and of `Derived.filter` and `Derived.count`, and small order,
`Bool` and `mul` facts. `SortedCompare` proves similar order facts privately,
and this package imports only its public rows and projection, so it states its
own.

## References

- `join` — *The Open Group Base Specifications Issue 8* (POSIX.1-2024) —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/join.html> — the
  relational join of two files sorted on a join field.
- Sort-merge join — Wikipedia — <https://en.wikipedia.org/wiki/Sort-merge_join>
  — the merge-based join of two sorted relations, with runs of equal keys
  paired as a cross product.
- Donald E. Knuth, *The Art of Computer Programming, Volume 3: Sorting and
  Searching*, 2nd ed., §5.2.4 — merging sorted sequences.

## Trust & derivation

1. **Spec.** Spec §3.11,
   [Joining two sorted inputs on a key](../../../../spec/50-stdlib/57-collections-and-views.md#311-joining-two-sorted-inputs-on-a-key).
2. **Public API.** `merge_join`, `compared_first_only`,
   `compared_second_only`, `compared_keys_agree` and `no_equivalent_in`;
   `merge_join_sound`, `merge_join_count` and `merge_join_unpaired`. The rows
   are `Compared` from `Algorithm.Sorting.SortedCompare`. Every other
   declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Call the walk or read a column | [Definition](#definition) |
   | See rows for a concrete input | [Using it](#using-it) |
   | Read the soundness proof | [Joined rows agree](#joined-rows-agree) |
   | Read the count proof | [Counting joined occurrences](#counting-joined-occurrences) |
   | Read the unpaired proof | [Unpaired rows](#unpaired-rows) |

4. **Derivation path.** `merge_join`, `join_into`, `join_run`, `drop_run` and
   the projections are structural recursions on built-in `List`, and
   `join_next` and `join_rows` are not recursive. The rows of an empty first
   input are `map` of a constructor. The proofs use `count`, `eq_from_ord`,
   `filter`, `is_sorted`, `starts_after`, `map` and the public sortedness
   bridges from `Data.Collections.Derived`, `add`, `mul` and their public laws
   from `Data.Numeric.Nat.Arithmetic`, `leq_nat`, the `bool_and` laws and
   `bool_false_of_not_true` from `Core.Classes.LawfulClasses`, `And` from
   `Core.Logic.Conjunction`, and `cong`, `sym` and `trans` from
   `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged.
6. **Proof families.** `merge_join_sound` rests on `sound_from`, `sound_step`
   and `run_sound`. `merge_join_count` rests on `joined_count_from`,
   `joined_count_step`, the run and continuation count lemmas and
   `none_from`. `merge_join_unpaired` rests on `unpaired_first_from`,
   `unpaired_second_from`, their step lemmas, `past_run` and `filter_agree`.
   All three use `into_cases` and the step lemmas.
7. **Consumers.** Written for a coreutils-style `join` client that compares
   records by a key under `bytes_ord_leq`.
8. **Validation.** The package's acceptance tests check that loading it
   leaves the `trusted_base()` identity set unchanged and that every
   declaration it owns is a checked definition. They check the three laws at
   their stated types. Mutation controls show that pairing a run one for one
   leaves the count law refused, and that dropping a first-only row leaves the
   unpaired law refused.
