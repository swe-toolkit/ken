# Adjacent-duplicate removal

`Algorithm.Sorting.Dedup` removes adjacent duplicates from a list under a
caller's Bool comparator. It keeps the first element of each run and compares
every later element with the last element it kept. Four laws say what the
output is: a subsequence of the input, free of related neighbors, covering
every input element when the comparator is an equivalence, and free of related
pairs anywhere when the input is sorted.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `uniq` tool collapses each run of adjacent equal lines into one
line, and `sort | uniq` removes every duplicate because sorting makes equal
lines adjacent. Both need the same operation: walk the list once and drop an
element when it matches the line already printed. `uniq` passes its own line
equality, so `dedup` takes the comparator as an argument and never inspects
the elements itself.

A client needs more than the examples. It must know that the output only
selects input elements, that no two printed neighbors match, that every input
line has a matching printed line, and, after sorting, that no two printed lines
match at all. The four Completion laws state exactly these facts, and the
package proves them with no new trust.

The contract is spec §3.9,
[Adjacent-duplicate removal](../../../../spec/50-stdlib/57-collections-and-views.md#39-adjacent-duplicate-removal).

## Definition

`dedup` keeps the first element, if there is one, and hands the rest to the
private `dedup_after` together with that element as the last kept one. For
each next element `y`, `dedup_after` evaluates `eq last y`. On True it drops
`y` and keeps comparing with the same `last`; on False it emits `y`, which
becomes the new `last`. A dropped element never becomes the comparison point,
so with an equivalence the whole first element of each run survives, and
equivalent elements in separate runs both survive.

```ken
import Core.Classes.LawfulClasses (bool_and, bool_false_of_not_true)

import Core.Logic.Conjunction (And, and_intro, and_fst, and_snd)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.Transport (cong, sym)

import Data.Collections.Derived
  (list_append, list_elem, list_elem_head, list_elem_later, map, filter, is_sorted, eq_from_ord)

pub fn dedup (a : Type) (eq : a → a → Bool) (xs : List a) : List a =
  match xs {
    Nil ↦ Nil a;
    Cons x rest ↦ Cons a x (dedup_after a eq x rest)
  }

fn dedup_after (a : Type) (eq : a → a → Bool) (last : a) (xs : List a) : List a =
  match xs {
    Nil ↦ Nil a;
    Cons y rest ↦
      match eq last y {
        True ↦ dedup_after a eq last rest;
        False ↦ Cons a y (dedup_after a eq y rest)
      }
  }
```

## Using it

A `uniq` client applies `dedup` to its lines with whole-line equality. Over
natural numbers with the equality induced by `leq_nat`, the run `1, 1`
collapses and the separated `1` survives.

```ken example
import Core.Classes.LawfulClasses (leq_nat)

fn dedup_example_nat_eq (x : Nat) (y : Nat) : Bool = eq_from_ord Nat leq_nat x y

theorem dedup_example_runs
    : Equal
        (List Nat)
        (dedup
          Nat
          dedup_example_nat_eq
          (Cons
            Nat
            (Suc Zero)
            (Cons Nat (Suc Zero) (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat))))))
        (Cons Nat (Suc Zero) (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))) =
  Refl
```

A client that prints the output as runs can rely on its first two lines being
unrelated. `dedup_no_adjacent` with an empty `before` gives this directly,
because appending to the empty list is the list itself.

```ken example
theorem dedup_example_first_pair
      (a : Type)
      (eq : a → a → Bool)
      (xs : List a)
      (x : a)
      (y : a)
      (rest : List a)
      (output : Equal (List a) (dedup a eq xs) (Cons a x (Cons a y rest)))
    : Equal Bool (eq x y) False =
  dedup_no_adjacent a eq xs (Nil a) x y rest output
```

## Laws & proofs

The four laws of §3.9 appear below in the spec's order, each followed by the
private development it rests on. Every induction is on the input, with the
last kept element generalized, because `dedup_after` changes that element as
it recurses. The step split `after_cases`, which the proofs of laws 2 to 4
use, and the general Bool lemmas follow the four laws.

### The output is a subsequence

`dedup_sublist` marks each input position with a Bool and shows two facts:
the marked elements, read in order, are the input, and the elements marked
True are exactly the output. `dedup_marks` and `after_marks` make the same
decisions as `dedup` and `dedup_after`, recording True where an element is
kept and False where it is dropped. Because `after_marks` also tests
`eq last y`, `marks_cases` splits both walks at once on that one result.

```ken
pub theorem dedup_sublist
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : ‖ (marked : List (Pair Bool a)) × (source : Equal
          (List a)
          (map (Pair Bool a) a (pair_snd Bool a) marked)
          xs) × Equal
        (List a)
        (map (Pair Bool a) a (pair_snd Bool a) (filter (Pair Bool a) (pair_fst Bool a) marked))
        (dedup a eq xs) ‖ =
  trunc_intro (dedup_marks a eq xs, dedup_marks_source a eq xs, dedup_marks_selected a eq xs)

fn dedup_marks (a : Type) (eq : a → a → Bool) (xs : List a) : List (Pair Bool a) =
  match xs {
    Nil ↦ Nil (Pair Bool a);
    Cons x rest ↦ Cons (Pair Bool a) (mk_pair Bool a True x) (after_marks a eq x rest)
  }

fn after_marks (a : Type) (eq : a → a → Bool) (last : a) (xs : List a) : List (Pair Bool a) =
  match xs {
    Nil ↦ Nil (Pair Bool a);
    Cons y rest ↦
      match eq last y {
        True ↦ Cons (Pair Bool a) (mk_pair Bool a False y) (after_marks a eq last rest);
        False ↦ Cons (Pair Bool a) (mk_pair Bool a True y) (after_marks a eq y rest)
      }
  }

theorem dedup_marks_source
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : Equal (List a) (map (Pair Bool a) a (pair_snd Bool a) (dedup_marks a eq xs)) xs =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        (List a)
        (List a)
        (map (Pair Bool a) a (pair_snd Bool a) (after_marks a eq x rest))
        rest
        (Cons a x)
        (after_marks_source a eq rest x)
  }

theorem after_marks_source
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : (last : a)
      → Equal (List a) (map (Pair Bool a) a (pair_snd Bool a) (after_marks a eq last xs)) xs =
  match xs {
    Nil ↦ λlast. Proved;
    Cons y rest ↦
      λlast.
        marks_cases
          a
          eq
          last
          y
          rest
          (λout.
            λmarks.
              Equal (List a) (map (Pair Bool a) a (pair_snd Bool a) marks) (Cons a y rest))
          (λsame.
            cong
              (List a)
              (List a)
              (map (Pair Bool a) a (pair_snd Bool a) (after_marks a eq last rest))
              rest
              (Cons a y)
              (after_marks_source a eq rest last))
          (λfresh.
            cong
              (List a)
              (List a)
              (map (Pair Bool a) a (pair_snd Bool a) (after_marks a eq y rest))
              rest
              (Cons a y)
              (after_marks_source a eq rest y))
  }

theorem dedup_marks_selected
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : Equal
        (List a)
        (map
          (Pair Bool a)
          a
          (pair_snd Bool a)
          (filter (Pair Bool a) (pair_fst Bool a) (dedup_marks a eq xs)))
        (dedup a eq xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        (List a)
        (List a)
        (map
          (Pair Bool a)
          a
          (pair_snd Bool a)
          (filter (Pair Bool a) (pair_fst Bool a) (after_marks a eq x rest)))
        (dedup_after a eq x rest)
        (Cons a x)
        (after_marks_selected a eq rest x)
  }

theorem after_marks_selected
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : (last : a)
      → Equal
        (List a)
        (map
          (Pair Bool a)
          a
          (pair_snd Bool a)
          (filter (Pair Bool a) (pair_fst Bool a) (after_marks a eq last xs)))
        (dedup_after a eq last xs) =
  match xs {
    Nil ↦ λlast. Proved;
    Cons y rest ↦
      λlast.
        marks_cases
          a
          eq
          last
          y
          rest
          (λout.
            λmarks.
              Equal
                (List a)
                (map
                  (Pair Bool a)
                  a
                  (pair_snd Bool a)
                  (filter (Pair Bool a) (pair_fst Bool a) marks))
                out)
          (λsame. after_marks_selected a eq rest last)
          (λfresh.
            cong
              (List a)
              (List a)
              (map
                (Pair Bool a)
                a
                (pair_snd Bool a)
                (filter (Pair Bool a) (pair_fst Bool a) (after_marks a eq y rest)))
              (dedup_after a eq y rest)
              (Cons a y)
              (after_marks_selected a eq rest y))
  }

theorem marks_cases
      (a : Type)
      (eq : a → a → Bool)
      (last : a)
      (y : a)
      (rest : List a)
      (motive : List a → List (Pair Bool a) → Omega)
      (on_same : Equal
        Bool
        (eq last y)
        True
        → motive
        (dedup_after a eq last rest)
        (Cons (Pair Bool a) (mk_pair Bool a False y) (after_marks a eq last rest)))
      (on_fresh : Equal
        Bool
        (eq last y)
        False
        → motive
        (Cons a y (dedup_after a eq y rest))
        (Cons (Pair Bool a) (mk_pair Bool a True y) (after_marks a eq y rest)))
    : motive (dedup_after a eq last (Cons a y rest)) (after_marks a eq last (Cons a y rest)) =
  pick2_cases
    a
    (Pair Bool a)
    (dedup_after a eq last rest)
    (Cons a y (dedup_after a eq y rest))
    (Cons (Pair Bool a) (mk_pair Bool a False y) (after_marks a eq last rest))
    (Cons (Pair Bool a) (mk_pair Bool a True y) (after_marks a eq y rest))
    motive
    (eq last y)
    on_same
    on_fresh

theorem pick2_cases
      (a : Type)
      (b : Type)
      (t : List a)
      (f : List a)
      (u : List b)
      (g : List b)
      (motive : List a → List b → Omega)
      (c : Bool)
    : (Equal Bool c True → motive t u)
      → (Equal Bool c False → motive f g)
      → motive (pick a t f c) (pick b u g c) =
  match c {
    True ↦ λon_t. λon_f. on_t (bool_refl True);
    False ↦ λon_t. λon_f. on_f (bool_refl False)
  }
```

### Neighbors in the output are unrelated

`fresh_after p ys` says that each element of `ys` is unrelated to the one
before it, starting from `p`, and `fresh_chain` applies it to a whole list.
`after_fresh` proves the invariant for `dedup_after`. When `y` is dropped the
walk continues from the same `last`, and when `y` is kept, the False result of
`eq last y` is the first conjunct. `fresh_chain_split` then reads the
conclusion off any split of the output into `before`, `x`, `y` and `after`.
The law needs no premise about `eq`.

```ken
pub theorem dedup_no_adjacent
      (a : Type)
      (eq : a → a → Bool)
      (xs : List a)
      (before : List a)
      (x : a)
      (y : a)
      (after : List a)
      (split : Equal
        (List a)
        (dedup a eq xs)
        (list_append a before (Cons a x (Cons a y after))))
    : Equal Bool (eq x y) False =
  fresh_chain_split
    a
    eq
    before
    x
    y
    after
    (J (λout _. fresh_chain a eq out) (dedup_fresh a eq xs) split)

fn fresh_after (a : Type) (eq : a → a → Bool) (p : a) (ys : List a) : Omega =
  match ys {
    Nil ↦ Top;
    Cons q rest ↦ And (Equal Bool (eq p q) False) (fresh_after a eq q rest)
  }

fn fresh_chain (a : Type) (eq : a → a → Bool) (ys : List a) : Omega =
  match ys {
    Nil ↦ Top;
    Cons p rest ↦ fresh_after a eq p rest
  }

theorem dedup_fresh
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : fresh_chain a eq (dedup a eq xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦ after_fresh a eq rest x
  }

theorem after_fresh
      (a : Type) (eq : a → a → Bool) (xs : List a)
    : (last : a) → fresh_after a eq last (dedup_after a eq last xs) =
  match xs {
    Nil ↦ λlast. Proved;
    Cons y rest ↦
      λlast.
        after_cases
          a
          eq
          last
          y
          rest
          (λout. fresh_after a eq last out)
          (λsame. after_fresh a eq rest last)
          (λfresh.
            and_intro
              (Equal Bool (eq last y) False)
              (fresh_after a eq y (dedup_after a eq y rest))
              fresh
              (after_fresh a eq rest y))
  }

theorem fresh_after_chain
      (a : Type) (eq : a → a → Bool) (p : a) (ys : List a)
    : fresh_after a eq p ys → fresh_chain a eq ys =
  match ys {
    Nil ↦ λfresh. Proved;
    Cons q rest ↦ λfresh. and_snd (Equal Bool (eq p q) False) (fresh_after a eq q rest) fresh
  }

theorem fresh_chain_split
      (a : Type) (eq : a → a → Bool) (before : List a) (x : a) (y : a) (after : List a)
    : fresh_chain a eq (list_append a before (Cons a x (Cons a y after)))
      → Equal Bool (eq x y) False =
  match before {
    Nil ↦ λchain. and_fst (Equal Bool (eq x y) False) (fresh_after a eq y after) chain;
    Cons b more ↦
      λchain.
        fresh_chain_split
          a
          eq
          more
          x
          y
          after
          (fresh_after_chain a eq b (list_append a more (Cons a x (Cons a y after))) chain)
  }
```

### Every input element has a representative

`covered eq x ys` says that some element of `ys` is related to `x`.
`after_covers` proves that every element of the remaining input is covered by
`last` followed by the rest of the output. A dropped element `w` is covered by
`last`, because `eq last w` is True and the comparator is symmetric. A kept
element covers itself, because the comparator is reflexive. `dedup_covers`
adds the head, which `dedup` always keeps.

```ken
pub theorem dedup_covers
      (a : Type)
      (eq : a → a → Bool)
      (reflexive : (x : a) → Equal Bool (eq x x) True)
      (symmetric : (x : a) → (y : a) → Equal Bool (eq x y) True → Equal Bool (eq y x) True)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (eq x y)
        True
        → Equal
        Bool
        (eq y z)
        True
        → Equal
        Bool
        (eq x z)
        True)
      (xs : List a)
      (x : a)
      (member : list_elem a x xs)
    : ‖ (y : a) × And (list_elem a y (dedup a eq xs)) (Equal Bool (eq x y) True) ‖ =
  dedup_covers_from a eq reflexive symmetric xs x member

fn covered (a : Type) (eq : a → a → Bool) (x : a) (ys : List a) : Omega =
  ‖ (y : a) × And (list_elem a y ys) (Equal Bool (eq x y) True) ‖

theorem covered_later
      (a : Type) (eq : a → a → Bool) (x : a) (p : a) (ys : List a)
    : covered a eq x ys → covered a eq x (Cons a p ys) =
  λcover.
    elim_trunc
      (covered a eq x (Cons a p ys))
      (λwitness.
        trunc_intro
          (witness.1,
            and_intro (list_elem a witness.1 (Cons a p ys)) (Equal Bool (eq x witness.1) True) (list_elem_later
              a
              witness.1
              p
              ys
              (and_fst
                (list_elem a witness.1 ys)
                (Equal Bool (eq x witness.1) True)
                witness.2)) (and_snd
              (list_elem a witness.1 ys)
              (Equal Bool (eq x witness.1) True)
              witness.2)))
      cover

theorem covered_head
      (a : Type)
      (eq : a → a → Bool)
      (x : a)
      (p : a)
      (ys : List a)
      (related : Equal Bool (eq x p) True)
    : covered a eq x (Cons a p ys) =
  trunc_intro
    (p,
      and_intro (list_elem a p (Cons a p ys)) (Equal Bool (eq x p) True) (list_elem_head
        a
        p
        ys) related)

theorem dedup_covers_from
      (a : Type)
      (eq : a → a → Bool)
      (reflexive : (x : a) → Equal Bool (eq x x) True)
      (symmetric : (x : a) → (y : a) → Equal Bool (eq x y) True → Equal Bool (eq y x) True)
      (xs : List a)
    : (x : a) → list_elem a x xs → covered a eq x (dedup a eq xs) =
  match xs {
    Nil ↦ λx. λmember. absurd member;
    Cons w rest ↦
      λx.
        λmember.
          elim_trunc
            (covered a eq x (Cons a w (dedup_after a eq w rest)))
            (λcase.
              match case {
                Inl same ↦
                  covered_head
                    a
                    eq
                    x
                    w
                    (dedup_after a eq w rest)
                    (J (λv _. Equal Bool (eq v w) True) (reflexive w) (sym a x w same));
                Inr later ↦ after_covers a eq reflexive symmetric rest w x later
              })
            member
  }

theorem after_covers
      (a : Type)
      (eq : a → a → Bool)
      (reflexive : (x : a) → Equal Bool (eq x x) True)
      (symmetric : (x : a) → (y : a) → Equal Bool (eq x y) True → Equal Bool (eq y x) True)
      (xs : List a)
    : (last : a)
      → (x : a)
      → list_elem a x xs
      → covered a eq x (Cons a last (dedup_after a eq last xs)) =
  match xs {
    Nil ↦ λlast. λx. λmember. absurd member;
    Cons w rest ↦
      λlast.
        λx.
          λmember.
            elim_trunc
              (covered a eq x (Cons a last (dedup_after a eq last (Cons a w rest))))
              (λcase.
                match case {
                  Inl same ↦
                    after_cases
                      a
                      eq
                      last
                      w
                      rest
                      (λout. covered a eq x (Cons a last out))
                      (λkept.
                        covered_head
                          a
                          eq
                          x
                          last
                          (dedup_after a eq last rest)
                          (J
                            (λv _. Equal Bool (eq v last) True)
                            (symmetric last w kept)
                            (sym a x w same)))
                      (λfresh.
                        covered_later
                          a
                          eq
                          x
                          last
                          (Cons a w (dedup_after a eq w rest))
                          (covered_head
                            a
                            eq
                            x
                            w
                            (dedup_after a eq w rest)
                            (J
                              (λv _. Equal Bool (eq v w) True)
                              (reflexive w)
                              (sym a x w same))));
                  Inr later ↦
                    after_cases
                      a
                      eq
                      last
                      w
                      rest
                      (λout. covered a eq x (Cons a last out))
                      (λkept. after_covers a eq reflexive symmetric rest last x later)
                      (λfresh.
                        covered_later
                          a
                          eq
                          x
                          last
                          (Cons a w (dedup_after a eq w rest))
                          (after_covers a eq reflexive symmetric rest w x later))
                })
              member
  }
```

### Sorted input has no related pair

`dedup_sorted_distinct` follows the Architect's checked development. It is
proved first for an abstract `eq` with a `false_back` hypothesis: whenever
`eq u v` is False and `le u v` is True, `le v u` is False. `back_free`
says that no later element of a list precedes an earlier one under `le`.
`dedup_back_free` shows that the output on a sorted input has this property.
The `after_*` lemmas generalize the last kept element, and `sorted_skip_second`
uses transitivity to keep the input sorted past a dropped element.
`back_free_split` then gives `le y x = False` for the chosen `x` and `y`, and
`eq_from_ord a le x y`, which is `bool_and (le x y) (le y x)`, is False.
`eq_from_ord_false_back` discharges the hypothesis for `eq_from_ord`.
Totality is never used.

```ken
pub theorem dedup_sorted_distinct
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
      (sorted : is_sorted a le xs)
      (before : List a)
      (x : a)
      (between : List a)
      (y : a)
      (after : List a)
      (split : Equal
        (List a)
        (dedup a (eq_from_ord a le) xs)
        (list_append a before (Cons a x (list_append a between (Cons a y after)))))
    : Equal Bool (eq_from_ord a le x y) False =
  bool_and_false_right
    (le x y)
    (le y x)
    (back_free_split
      a
      le
      before
      x
      between
      y
      after
      (J
        (λout _. back_free a le out)
        (dedup_back_free
          a
          le
          (eq_from_ord a le)
          transitive
          (eq_from_ord_false_back a le)
          xs
          sorted)
        split))

fn none_back (a : Type) (le : a → a → Bool) (p : a) (ys : List a) : Omega =
  match ys {
    Nil ↦ Top;
    Cons w rest ↦ And (Equal Bool (le w p) False) (none_back a le p rest)
  }

fn back_free (a : Type) (le : a → a → Bool) (ys : List a) : Omega =
  match ys {
    Nil ↦ Top;
    Cons p rest ↦ And (none_back a le p rest) (back_free a le rest)
  }

theorem back_free_split
      (a : Type)
      (le : a → a → Bool)
      (before : List a)
      (x : a)
      (between : List a)
      (y : a)
      (after : List a)
    : back_free a le (list_append a before (Cons a x (list_append a between (Cons a y after))))
      → Equal Bool (le y x) False =
  match before {
    Nil ↦
      λfree.
        none_back_split
          a
          le
          x
          between
          y
          after
          (and_fst
            (none_back a le x (list_append a between (Cons a y after)))
            (back_free a le (list_append a between (Cons a y after)))
            free);
    Cons b more ↦
      λfree.
        back_free_split
          a
          le
          more
          x
          between
          y
          after
          (and_snd
            (none_back
              a
              le
              b
              (list_append a more (Cons a x (list_append a between (Cons a y after)))))
            (back_free
              a
              le
              (list_append a more (Cons a x (list_append a between (Cons a y after)))))
            free)
  }

theorem none_back_split
      (a : Type) (le : a → a → Bool) (x : a) (between : List a) (y : a) (after : List a)
    : none_back a le x (list_append a between (Cons a y after)) → Equal Bool (le y x) False =
  match between {
    Nil ↦ λnone. and_fst (Equal Bool (le y x) False) (none_back a le x after) none;
    Cons w more ↦
      λnone.
        none_back_split
          a
          le
          x
          more
          y
          after
          (and_snd
            (Equal Bool (le w x) False)
            (none_back a le x (list_append a more (Cons a y after)))
            none)
  }

theorem dedup_back_free
      (a : Type)
      (le : a → a → Bool)
      (eq : a → a → Bool)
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
      (false_back : (u : a)
        → (v : a)
        → Equal
        Bool
        (eq u v)
        False
        → Equal
        Bool
        (le u v)
        True
        → Equal
        Bool
        (le v u)
        False)
      (xs : List a)
    : is_sorted a le xs → back_free a le (dedup a eq xs) =
  match xs {
    Nil ↦ λsorted. Proved;
    Cons x rest ↦
      λsorted.
        and_intro
          (none_back a le x (dedup_after a eq x rest))
          (back_free a le (dedup_after a eq x rest))
          (after_none_back a le eq transitive false_back rest x sorted)
          (after_back_free a le eq transitive false_back rest x sorted)
  }

theorem after_back_free
      (a : Type)
      (le : a → a → Bool)
      (eq : a → a → Bool)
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
      (false_back : (u : a)
        → (v : a)
        → Equal
        Bool
        (eq u v)
        False
        → Equal
        Bool
        (le u v)
        True
        → Equal
        Bool
        (le v u)
        False)
      (xs : List a)
    : (last : a) → is_sorted a le (Cons a last xs) → back_free a le (dedup_after a eq last xs) =
  match xs {
    Nil ↦ λlast. λsorted. Proved;
    Cons y rest ↦
      λlast.
        λsorted.
          after_cases
            a
            eq
            last
            y
            rest
            (λout. back_free a le out)
            (λsame.
              after_back_free
                a
                le
                eq
                transitive
                false_back
                rest
                last
                (sorted_skip_second a le transitive last y rest sorted))
            (λfresh.
              and_intro
                (none_back a le y (dedup_after a eq y rest))
                (back_free a le (dedup_after a eq y rest))
                (after_none_back
                  a
                  le
                  eq
                  transitive
                  false_back
                  rest
                  y
                  (sorted_tail a le last (Cons a y rest) sorted))
                (after_back_free
                  a
                  le
                  eq
                  transitive
                  false_back
                  rest
                  y
                  (sorted_tail a le last (Cons a y rest) sorted)))
  }

theorem after_none_back
      (a : Type)
      (le : a → a → Bool)
      (eq : a → a → Bool)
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
      (false_back : (u : a)
        → (v : a)
        → Equal
        Bool
        (eq u v)
        False
        → Equal
        Bool
        (le u v)
        True
        → Equal
        Bool
        (le v u)
        False)
      (xs : List a)
    : (last : a)
      → is_sorted a le (Cons a last xs)
      → none_back a le last (dedup_after a eq last xs) =
  match xs {
    Nil ↦ λlast. λsorted. Proved;
    Cons y rest ↦
      λlast.
        λsorted.
          after_cases
            a
            eq
            last
            y
            rest
            (λout. none_back a le last out)
            (λsame.
              after_none_back
                a
                le
                eq
                transitive
                false_back
                rest
                last
                (sorted_skip_second a le transitive last y rest sorted))
            (λfresh.
              let y_back =
                false_back last y fresh (sorted_head a le last y rest sorted)
              in
                and_intro
                  (Equal Bool (le y last) False)
                  (none_back a le last (dedup_after a eq y rest))
                  y_back
                  (after_none_back_below
                    a
                    le
                    eq
                    transitive
                    rest
                    last
                    y
                    y_back
                    (sorted_tail a le last (Cons a y rest) sorted)))
  }

theorem after_none_back_below
      (a : Type)
      (le : a → a → Bool)
      (eq : a → a → Bool)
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
      (p : a)
    : (last : a)
      → Equal Bool (le last p) False
      → is_sorted a le (Cons a last xs)
      → none_back a le p (dedup_after a eq last xs) =
  match xs {
    Nil ↦ λlast. λlast_back. λsorted. Proved;
    Cons y rest ↦
      λlast.
        λlast_back.
          λsorted.
            after_cases
              a
              eq
              last
              y
              rest
              (λout. none_back a le p out)
              (λsame.
                after_none_back_below
                  a
                  le
                  eq
                  transitive
                  rest
                  p
                  last
                  last_back
                  (sorted_skip_second a le transitive last y rest sorted))
              (λfresh.
                let y_back =
                  bool_false_of_not_true
                    (le y p)
                    (λy_before.
                      bool_true_false_absurd
                        (le last p)
                        (transitive last y p (sorted_head a le last y rest sorted) y_before)
                        last_back)
                in
                  and_intro
                    (Equal Bool (le y p) False)
                    (none_back a le p (dedup_after a eq y rest))
                    y_back
                    (after_none_back_below
                      a
                      le
                      eq
                      transitive
                      rest
                      p
                      y
                      y_back
                      (sorted_tail a le last (Cons a y rest) sorted)))
  }

theorem sorted_head
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (y : a)
      (rest : List a)
      (sorted : is_sorted a le (Cons a x (Cons a y rest)))
    : Equal Bool (le x y) True =
  and_fst (Equal Bool (le x y) True) (is_sorted a le (Cons a y rest)) sorted

theorem sorted_tail
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : is_sorted a le (Cons a x xs) → is_sorted a le xs =
  match xs {
    Nil ↦ λsorted. Proved;
    Cons h t ↦ λsorted. and_snd (Equal Bool (le x h) True) (is_sorted a le (Cons a h t)) sorted
  }

theorem sorted_skip_second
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
      (rest : List a)
    : is_sorted a le (Cons a p (Cons a q rest)) → is_sorted a le (Cons a p rest) =
  match rest {
    Nil ↦ λsorted. Proved;
    Cons r more ↦
      λsorted.
        and_intro
          (Equal Bool (le p r) True)
          (is_sorted a le (Cons a r more))
          (transitive
            p
            q
            r
            (sorted_head a le p q (Cons a r more) sorted)
            (sorted_head a le q r more (sorted_tail a le p (Cons a q (Cons a r more)) sorted)))
          (sorted_tail
            a
            le
            q
            (Cons a r more)
            (sorted_tail a le p (Cons a q (Cons a r more)) sorted))
  }
```

### Splitting on the last kept element

A proof about `dedup_after a eq last (Cons a y rest)` must consider both
results of `eq last y`. A dependent `match` on `eq last y` does not help when
the goal reaches that test only by unfolding `dedup_after`, because the match
refines only occurrences written as `eq last y`. `after_cases` therefore
restates one step of `dedup_after` as `pick` applied to the test's result,
and `pick_cases` splits on that result as a Bool variable. Each branch gets
the outcome of the test as an equation.

`bool_refl` supplies those equations. It is a named lemma because an inline
`Refl` in a match branch's argument position is rejected.

```ken
fn pick (a : Type) (t : List a) (f : List a) (b : Bool) : List a =
  match b {
    True ↦ t;
    False ↦ f
  }

theorem pick_cases
      (a : Type) (t : List a) (f : List a) (motive : List a → Omega) (b : Bool)
    : (Equal Bool b True → motive t) → (Equal Bool b False → motive f) → motive (pick a t f b) =
  match b {
    True ↦ λon_t. λon_f. on_t (bool_refl True);
    False ↦ λon_t. λon_f. on_f (bool_refl False)
  }

theorem after_cases
      (a : Type)
      (eq : a → a → Bool)
      (last : a)
      (y : a)
      (rest : List a)
      (motive : List a → Omega)
      (on_same : Equal Bool (eq last y) True → motive (dedup_after a eq last rest))
      (on_fresh : Equal Bool (eq last y) False → motive (Cons a y (dedup_after a eq y rest)))
    : motive (dedup_after a eq last (Cons a y rest)) =
  pick_cases
    a
    (dedup_after a eq last rest)
    (Cons a y (dedup_after a eq y rest))
    motive
    (eq last y)
    on_same
    on_fresh

theorem bool_refl (b : Bool) : Equal Bool b b = Refl
```

### Bool lemmas

The last fence holds the general Bool facts the proofs use.
`eq_from_ord_false_back` reads the `false_back` hypothesis off the
conjunction in `eq_from_ord`; the others relate `bool_and` to its operands and
derive `Bottom` from a Bool that is both True and False.

```ken
theorem eq_from_ord_false_back
      (a : Type)
      (le : a → a → Bool)
      (u : a)
      (v : a)
      (fresh : Equal Bool (eq_from_ord a le u v) False)
      (forward : Equal Bool (le u v) True)
    : Equal Bool (le v u) False =
  bool_and_false_left_true (le u v) (le v u) fresh forward

theorem bool_and_false_left_true
      (p : Bool) (q : Bool)
    : Equal Bool (bool_and p q) False → Equal Bool p True → Equal Bool q False =
  match p {
    True ↦ λboth. λhp. both;
    False ↦ λboth. λhp. absurd (bool_true_false_absurd False hp (bool_refl False))
  }

theorem bool_and_false_right
      (p : Bool) (q : Bool)
    : Equal Bool q False → Equal Bool (bool_and p q) False =
  match p {
    True ↦ λhq. hq;
    False ↦ λhq. bool_refl False
  }

theorem bool_true_false_absurd
      (z : Bool) (ht : Equal Bool z True) (hf : Equal Bool z False)
    : Bottom =
  absurd (J (λw _. Equal Bool w True) ht hf)
```

## Design notes

**Last kept, not previous input.** Comparing with the last kept element is
what makes `dedup_no_adjacent` true for every comparator: an element is kept
only after a False comparison with the element that will precede it in the
output. A scan that compared each element with the previous input element
would keep `C` in `[A, B, C]` when `A` relates to `B` and `C` but `B` does
not relate to `C`, and `A` and `C` would then be related neighbors. The seed
checks that the scan returns `[A]` on this input.

**Unused transitivity.** `dedup_covers` takes the three equivalence premises
that §3.9 states, and its proof uses reflexivity and symmetry only. A dropped
element is related to the last kept element directly, never through a chain,
because the comparison point only changes when an element is kept.

**Marks as a witness.** The subsequence law is stated with a Bool mark per
input position, so a client gets an exact selection, not a selection up to
`eq`. The truncation keeps the marks out of the public interface;
`dedup_marks` stays private.

**Local Bool and sortedness lemmas.** `bool_refl`, the Bool lemmas and
`sorted_head`, `sorted_tail` and `sorted_skip_second` are small private
helpers. Neither `Core` nor `Derived` exports an equivalent at these types,
and the frame rules out a `Derived` change. Where a public lemma exists, the
package imports it: `bool_false_of_not_true` comes from
`Core.Classes.LawfulClasses`.

## References

- POSIX `uniq` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/uniq.html> —
  repeated adjacent lines are written once.
- POSIX `sort` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/sort.html> —
  `sort -u` keeps one line of each run of equal keys.

## Trust & derivation

1. **Spec and WP.** Spec §3.9,
   [Adjacent-duplicate removal](../../../../spec/50-stdlib/57-collections-and-views.md#39-adjacent-duplicate-removal);
   built by `CAT-ALGORITHM-SORTING-DEDUP`. The conformance seed is
   [`seed-dedup-adjacent.md`](../../../../conformance/stdlib/collections/seed-dedup-adjacent.md).
2. **Public API.** `dedup` and the laws `dedup_sublist`,
   `dedup_no_adjacent`, `dedup_covers` and `dedup_sorted_distinct`. Every
   other declaration, including `dedup_after`, is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Remove adjacent duplicates | [Definition](#definition) |
   | Apply a law in a client | [Using it](#using-it) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |
   | See why the scan compares with the last kept element | [Design notes](#design-notes) |

4. **Derivation path.** `dedup` and `dedup_after` are structural recursions on
   the built-in `List`. The law statements use `map`, `filter`, `list_elem`,
   `list_append`, `is_sorted` and `eq_from_ord` from
   `Data.Collections.Derived` and `And` from `Core.Logic.Conjunction`. The
   proofs also use `list_elem_head` and `list_elem_later` from `Derived`,
   `and_intro`, `and_fst` and `and_snd`, `Or` with `Inl` and `Inr` from
   `Core.Logic.Or`, `cong` and `sym` from `Core.Logic.Transport`, and
   `bool_and` and `bool_false_of_not_true` from
   `Core.Classes.LawfulClasses`. There is no dependency on
   `Algorithm.Sorting.MergeSort`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged.
6. **Proof families.** `dedup_sublist` rests on `dedup_marks` with
   `after_marks_source` and `after_marks_selected`, which split steps through
   `marks_cases` and `pick2_cases`. The other three laws split steps of
   `dedup_after` through `after_cases` and `pick_cases`. `dedup_no_adjacent`
   rests on `after_fresh` and `fresh_chain_split`. `dedup_covers` rests on
   `after_covers`.
   `dedup_sorted_distinct` rests on `dedup_back_free`, `back_free_split` and
   `eq_from_ord_false_back`.
7. **Consumers.** The coreutils `uniq` client and `sort | uniq` over
   `Algorithm.Sorting.MergeSort`.
8. **Validation.** `crates/ken-elaborator/tests/cat_algorithm_sorting_dedup.rs`
   checks the trust identity set and runs the seed's cases: the three accepted
   rows, the global-removal and keep-last twins refused at their final `Refl`,
   the last-kept comparison on a non-transitive comparator, and the open law
   clients citing the owned laws.
