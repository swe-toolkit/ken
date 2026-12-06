# `Argmin` — earliest minimum- and maximum-cost candidates

`argmin` and `argmax` select existing candidates with the least and greatest
natural-number costs, respectively, retaining the earliest candidate on a
tie. `argmin_option` and `argmax_option` select from possibly empty lists,
returning `None` for `Nil`. `least_k` takes up to `k` candidates in ascending
cost order, and `greatest_k` takes the corresponding descending prefix. Both
keep ties in input order. The nonempty selectors, `least_k`, and `greatest_k`
are unchanged by a cost transform that preserves and reflects every strict
natural-cost comparison.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
  - [Greatest-k](#greatest-k)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A nonempty finite input always has least- and greatest-cost candidates
without requiring an equality operation on its values. Strictly comparing
each tail candidate against the current head retains the head whenever two
costs are equal. The existing `NonEmpty` carrier supplies the head and ordered
tail. On a possibly empty `List`, each Option selector returns no value on
`Nil` and delegates `Cons` to its corresponding nonempty selector. For a
multi-result choice, stable sorting by natural cost and taking a prefix
preserves every tied cost class in its original input order, without testing
candidate equality.

## Definition

The minimum selector and its eleven laws lead, followed by its Option
selector and eight laws. `cost_le`, `least_k` and their public laws follow
before the maximum selector and its twelve laws, then its Option selector
and eight laws. `cost_ge`, `greatest_k` and its eleven laws follow the maximum
Option selector. Each minimum or maximum selector's last law relates
selection to mapping candidates.
Comparator-generic selection helpers close the definition. Natural-order
facts come from `Data.Numeric.Nat.Order`; stable sorting, `take`, `map`,
and their list laws come from `Data.Collections.Derived`.

```ken
import Core.Classes.LawfulClasses
  (IsTrue, bool_and, bool_or, or_cases, bool_false_of_not_true, leq_nat)

import Core.Function.Combinators (comp)

import Core.Logic.Conjunction (and_fst)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (lt_nat, min, leq_nat_add_left_bound)

import Data.Collections.Derived
  (list_append,
    list_elem,
    list_elem_head,
    list_elem_later,
    take,
    insert,
    sort,
    map,
    filter,
    is_sorted,
    eq_from_ord,
    length,
    list_sorted_head_bounded,
    list_sorted_tail,
    list_elem_filter_complete,
    list_elem_filter_sound)

import Data.Collections.NonEmpty
  (NonEmpty,
    nonempty_cons,
    nonempty_singleton,
    nonempty_head,
    nonempty_tail,
    nonempty_to_list,
    nonempty_to_list_shape,
    nonempty_map,
    nonempty_append)

pub fn argmin (a : Type) (cost : a → Nat) (xs : NonEmpty a) : a =
  argmin_from a cost (nonempty_head a xs) (nonempty_tail a xs)

pub theorem argmin_member
      (a : Type) (cost : a → Nat) (xs : NonEmpty a)
    : list_elem a (argmin a cost xs) (nonempty_to_list a xs) =
  J
    (λl _.
      list_elem a (argmin a cost xs) l → list_elem a (argmin a cost xs) (nonempty_to_list a xs))
    (λmember. member)
    (nonempty_to_list_shape a xs)
    (argmin_from_member a cost (nonempty_head a xs) (nonempty_tail a xs))

pub theorem argmin_least
      (a : Type) (cost : a → Nat) (xs : NonEmpty a)
    : (y : a)
      → list_elem a y (nonempty_to_list a xs)
      → IsTrue (leq_nat (cost (argmin a cost xs)) (cost y)) =
  λy.
    λmember.
      argmin_from_least
        a
        cost
        (nonempty_head a xs)
        (nonempty_tail a xs)
        y
        (J (λl _. list_elem a y l) member (nonempty_to_list_shape a xs))

pub theorem argmin_no_cheaper
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (y : a)
    : list_elem a y (nonempty_to_list a xs)
      → Equal Bool (lt_nat (cost y) (cost (argmin a cost xs))) False =
  λmember.
    (proof leq_not_lt for lt_nat)
      (cost (argmin a cost xs))
      (cost y)
      (argmin_least a cost xs y member)

pub theorem argmin_head_on_tie
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : ((y : a) → list_elem a y rest → IsTrue (leq_nat (cost x) (cost y)))
      → Equal a (argmin a cost (nonempty_cons a x rest)) x =
  match rest {
    Nil ↦ λbound. Refl;
    Cons z zs ↦
      λbound.
        choose_no
          a
          (lt_nat (cost (argmin_from a cost z zs)) (cost x))
          (argmin_from a cost z zs)
          x
          ((proof leq_not_lt for lt_nat)
            (cost x)
            (cost (argmin_from a cost z zs))
            (bound (argmin_from a cost z zs) (argmin_from_member a cost z zs)))
  }

pub theorem argmin_singleton
      (a : Type) (cost : a → Nat) (x : a)
    : Equal a (argmin a cost (nonempty_singleton a x)) x =
  Refl

pub theorem argmin_keeps_head
      (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a)
    : Equal Bool (lt_nat (cost (argmin a cost (nonempty_cons a y ys))) (cost x)) False
      → Equal a (argmin a cost (nonempty_cons a x (Cons a y ys))) x =
  choose_no a (lt_nat (cost (argmin_from a cost y ys)) (cost x)) (argmin_from a cost y ys) x

pub theorem argmin_takes_tail
      (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a)
    : Equal Bool (lt_nat (cost (argmin a cost (nonempty_cons a y ys))) (cost x)) True
      → Equal a
        (argmin a cost (nonempty_cons a x (Cons a y ys)))
        (argmin a cost (nonempty_cons a y ys)) =
  choose_yes a (lt_nat (cost (argmin_from a cost y ys)) (cost x)) (argmin_from a cost y ys) x

pub theorem argmin_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : NonEmpty a)
    : Equal a (argmin a (comp a Nat Nat f cost) xs) (argmin a cost xs) =
  select_from_cost_order a cost lt_nat f same_order (nonempty_head a xs) (nonempty_tail a xs)

pub theorem argmin_append_keeps_left
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs))) False
      → Equal a (argmin a cost (nonempty_append a xs ys)) (argmin a cost xs) =
  λh.
    trans
      a
      (argmin a cost (nonempty_append a xs ys))
      (choose
        a
        (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs)))
        (argmin a cost ys)
        (argmin a cost xs))
      (argmin a cost xs)
      (select_append_choice a cost lt_nat lt_nat_true_trans lt_nat_false_trans xs ys)
      (choose_no
        a
        (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs)))
        (argmin a cost ys)
        (argmin a cost xs)
        h)

pub theorem argmin_append_takes_right
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs))) True
      → Equal a (argmin a cost (nonempty_append a xs ys)) (argmin a cost ys) =
  λh.
    trans
      a
      (argmin a cost (nonempty_append a xs ys))
      (choose
        a
        (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs)))
        (argmin a cost ys)
        (argmin a cost xs))
      (argmin a cost ys)
      (select_append_choice a cost lt_nat lt_nat_true_trans lt_nat_false_trans xs ys)
      (choose_yes
        a
        (lt_nat (cost (argmin a cost ys)) (cost (argmin a cost xs)))
        (argmin a cost ys)
        (argmin a cost xs)
        h)

pub theorem argmin_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : NonEmpty a)
    : Equal b (argmin b cost (nonempty_map a b f xs)) (f (argmin a (comp a b Nat cost f) xs)) =
  select_map a b f cost lt_nat xs

pub fn argmin_option (a : Type) (cost : a → Nat) (xs : List a) : Option a =
  match xs {
    Nil ↦ None a;
    Cons x rest ↦ Some a (argmin a cost (nonempty_cons a x rest))
  }

pub theorem argmin_option_nil
      (a : Type) (cost : a → Nat)
    : Equal (Option a) (argmin_option a cost (Nil a)) (None a) =
  Proved

pub theorem argmin_option_cons
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : Equal
        (Option a)
        (argmin_option a cost (Cons a x rest))
        (Some a (argmin a cost (nonempty_cons a x rest))) =
  Refl

pub theorem argmin_option_member
      (a : Type) (cost : a → Nat) (xs : List a) (y : a)
    : Equal (Option a) (argmin_option a cost xs) (Some a y) → list_elem a y xs =
  λfound. J (λr _. option_member a xs r) (argmin_option_member_base a cost xs) found

pub theorem argmin_option_least
      (a : Type) (cost : a → Nat) (xs : List a) (y : a)
    : Equal (Option a) (argmin_option a cost xs) (Some a y)
      → (z : a)
      → list_elem a z xs
      → IsTrue (leq_nat (cost y) (cost z)) =
  λfound. J (λr _. option_least a cost xs r) (argmin_option_least_base a cost xs) found

pub theorem argmin_option_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : List a)
    : Equal (Option a) (argmin_option a (comp a Nat Nat f cost) xs) (argmin_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        a
        (Option a)
        (argmin a (comp a Nat Nat f cost) (nonempty_cons a x rest))
        (argmin a cost (nonempty_cons a x rest))
        (Some a)
        (argmin_cost_order_invariant a cost f same_order (nonempty_cons a x rest))
  }

pub theorem argmin_option_append_keeps_left
      (a : Type) (cost : a → Nat) (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmin a cost (nonempty_cons a y ys)))
          (cost (argmin a cost (nonempty_cons a x xs))))
        False
      → Equal
        (Option a)
        (argmin_option a cost (list_append a (Cons a x xs) (Cons a y ys)))
        (argmin_option a cost (Cons a x xs)) =
  λh.
    cong
      a
      (Option a)
      (argmin a cost (nonempty_append a (nonempty_cons a x xs) (nonempty_cons a y ys)))
      (argmin a cost (nonempty_cons a x xs))
      (Some a)
      (argmin_append_keeps_left a cost (nonempty_cons a x xs) (nonempty_cons a y ys) h)

pub theorem argmin_option_append_takes_right
      (a : Type) (cost : a → Nat) (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmin a cost (nonempty_cons a y ys)))
          (cost (argmin a cost (nonempty_cons a x xs))))
        True
      → Equal
        (Option a)
        (argmin_option a cost (list_append a (Cons a x xs) (Cons a y ys)))
        (argmin_option a cost (Cons a y ys)) =
  λh.
    cong
      a
      (Option a)
      (argmin a cost (nonempty_append a (nonempty_cons a x xs) (nonempty_cons a y ys)))
      (argmin a cost (nonempty_cons a y ys))
      (Some a)
      (argmin_append_takes_right a cost (nonempty_cons a x xs) (nonempty_cons a y ys) h)

pub theorem argmin_option_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : List a)
    : Equal
        (Option b)
        (argmin_option b cost (map a b f xs))
        (option_image a b f (argmin_option a (comp a b Nat cost f) xs)) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        b
        (Option b)
        (argmin b cost (nonempty_map a b f (nonempty_cons a x rest)))
        (f (argmin a (comp a b Nat cost f) (nonempty_cons a x rest)))
        (Some b)
        (argmin_map a b f cost (nonempty_cons a x rest))
  }

pub fn cost_le (a : Type) (cost : a → Nat) (x : a) (y : a) : Bool = leq_nat (cost x) (cost y)

pub fn least_k (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) : List a =
  take a k (sort a (cost_le a cost) xs)

pub theorem least_k_length
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Nat (length a (least_k a cost k xs)) (min k (length a xs)) =
  trans
    Nat
    (length a (take a k (sort a (cost_le a cost) xs)))
    (min k (length a (sort a (cost_le a cost) xs)))
    (min k (length a xs))
    ((proof length for take) a k (sort a (cost_le a cost) xs))
    (cong
      Nat
      Nat
      (length a (sort a (cost_le a cost) xs))
      (length a xs)
      (min k)
      ((proof length for sort) a (cost_le a cost) xs))

pub theorem least_k_member
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a)
    : list_elem a y (least_k a cost k xs) → list_elem a y xs =
  λmember.
    (proof member for sort)
      a
      (cost_le a cost)
      xs
      y
      ((proof member for take) a k (sort a (cost_le a cost) xs) y member)

pub theorem least_k_sorted
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : is_sorted a (cost_le a cost) (least_k a cost k xs) =
  (proof sorted for take)
    a
    (cost_le a cost)
    k
    (sort a (cost_le a cost) xs)
    ((proof sorted for sort)
      a
      (cost_le a cost)
      (λx. λy. (proof total for leq_nat) (cost x) (cost y))
      xs)

pub theorem least_k_ties_earliest
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (w : a)
    : Equal
        (List a)
        (filter a (eq_from_ord a (cost_le a cost) w) (least_k a cost k xs))
        (take
          a
          (length a (filter a (eq_from_ord a (cost_le a cost) w) (least_k a cost k xs)))
          (filter a (eq_from_ord a (cost_le a cost) w) xs)) =
  trans
    (List a)
    (filter a (eq_from_ord a (cost_le a cost) w) (take a k (sort a (cost_le a cost) xs)))
    (take
      a
      (length
        a
        (filter a (eq_from_ord a (cost_le a cost) w) (take a k (sort a (cost_le a cost) xs))))
      (filter a (eq_from_ord a (cost_le a cost) w) (sort a (cost_le a cost) xs)))
    (take
      a
      (length
        a
        (filter a (eq_from_ord a (cost_le a cost) w) (take a k (sort a (cost_le a cost) xs))))
      (filter a (eq_from_ord a (cost_le a cost) w) xs))
    ((proof filter_prefix for take)
      a
      (eq_from_ord a (cost_le a cost) w)
      k
      (sort a (cost_le a cost) xs))
    (cong
      (List a)
      (List a)
      (filter a (eq_from_ord a (cost_le a cost) w) (sort a (cost_le a cost) xs))
      (filter a (eq_from_ord a (cost_le a cost) w) xs)
      (λclass_members.
        take
          a
          (length a (filter a (eq_from_ord a (cost_le a cost) w) (least_k a cost k xs)))
          class_members)
      ((proof stable_class for sort)
        a
        (cost_le a cost)
        (λx. λy. (proof total for leq_nat) (cost x) (cost y))
        (λx. λy. λz. λxy. λyz. (proof trans for leq_nat) (cost x) (cost y) (cost z) xy yz)
        w
        xs))

pub theorem least_k_cheaper_class_selected
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    : list_elem a y (least_k a cost k xs)
      → list_elem a z xs
      → Equal Bool (lt_nat (cost z) (cost y)) True
      → Equal
        (List a)
        (filter a (eq_from_ord a (cost_le a cost) z) (least_k a cost k xs))
        (filter a (eq_from_ord a (cost_le a cost) z) xs) =
  λselected.
    λz_member.
      λcheaper.
        trans
          (List a)
          (filter a (eq_from_ord a (cost_le a cost) z) (take a k (sort a (cost_le a cost) xs)))
          (filter a (eq_from_ord a (cost_le a cost) z) (sort a (cost_le a cost) xs))
          (filter a (eq_from_ord a (cost_le a cost) z) xs)
          (sorted_prefix_class_complete
            a
            (cost_le a cost)
            (λx. (proof refl for leq_nat) (cost x))
            (λx. λq. λv. λxq. λqv. (proof trans for leq_nat) (cost x) (cost q) (cost v) xq qv)
            k
            (sort a (cost_le a cost) xs)
            ((proof sorted for sort)
              a
              (cost_le a cost)
              (λx. λq. (proof total for leq_nat) (cost x) (cost q))
              xs)
            y
            selected
            z
            (lt_excludes_reverse_leq (cost z) (cost y) cheaper))
          ((proof stable_class for sort)
            a
            (cost_le a cost)
            (λx. λq. (proof total for leq_nat) (cost x) (cost q))
            (λx. λq. λv. λxq. λqv. (proof trans for leq_nat) (cost x) (cost q) (cost v) xq qv)
            z
            xs)

pub theorem least_k_separation
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    : list_elem a y (least_k a cost k xs)
      → list_elem a z xs
      → (list_elem a z (least_k a cost k xs) → Bottom)
      → IsTrue (leq_nat (cost y) (cost z)) =
  λselected.
    λinput_member.
      λunselected.
        or_cases
          (leq_nat (cost y) (cost z))
          (lt_nat (cost z) (cost y))
          (IsTrue (leq_nat (cost y) (cost z)))
          (order_or_reverse_lt (cost y) (cost z))
          (λbound. bound)
          (λcheaper.
            absurd
              (unselected
                (member_from_class_equal
                  a
                  (cost_le a cost)
                  (λx. (proof refl for leq_nat) (cost x))
                  z
                  (least_k a cost k xs)
                  xs
                  (least_k_cheaper_class_selected a cost k xs y z selected input_member cheaper)
                  input_member)))

pub theorem least_k_one_nil
      (a : Type) (cost : a → Nat)
    : Equal (List a) (least_k a cost (Suc Zero) (Nil a)) (Nil a) =
  Proved

pub theorem least_k_one_cons
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : Equal
        (List a)
        (least_k a cost (Suc Zero) (Cons a x rest))
        (Cons a (argmin a cost (nonempty_cons a x rest)) (Nil a)) =
  match rest {
    Nil ↦ Refl;
    Cons y ys ↦
      least_k_sort_cons_step
        a
        cost
        x
        y
        ys
        (sort a (cost_le a cost) (Cons a y ys))
        (least_k_one_cons a cost y ys)
  }

pub theorem least_k_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (k : Nat)
      (xs : List a)
    : Equal (List a) (least_k a (comp a Nat Nat f cost) k xs) (least_k a cost k xs) =
  cong
    (List a)
    (List a)
    (sort a (cost_le a (comp a Nat Nat f cost)) xs)
    (sort a (cost_le a cost) xs)
    (take a k)
    ((proof comparator_cong for sort)
      a
      (cost_le a (comp a Nat Nat f cost))
      (cost_le a cost)
      (least_k_cost_le_order a cost f same_order)
      xs)

pub theorem least_k_prefix
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k xs) (take a k (least_k a cost (add k m) xs)) =
  sym
    (List a)
    (take a k (take a (add k m) (sort a (cost_le a cost) xs)))
    (take a k (sort a (cost_le a cost) xs))
    ((proof prefix for take)
      a
      k
      (add k m)
      (sort a (cost_le a cost) xs)
      (leq_nat_add_left_bound k m))

pub theorem least_k_saturated
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) k) True
      → Equal (List a) (least_k a cost k xs) (sort a (cost_le a cost) xs) =
  λcovered.
    (proof saturated for take)
      a
      k
      (sort a (cost_le a cost) xs)
      (trans
        Bool
        (leq_nat (length a (sort a (cost_le a cost) xs)) k)
        (leq_nat (length a xs) k)
        True
        (cong
          Nat
          Bool
          (length a (sort a (cost_le a cost) xs))
          (length a xs)
          (λn. leq_nat n k)
          ((proof length for sort) a (cost_le a cost) xs))
        covered)

pub theorem least_k_append_merge
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (ys : List a)
    : Equal
        (List a)
        (least_k a cost k (list_append a xs ys))
        (least_k a cost k (list_append a (least_k a cost k xs) (least_k a cost k ys))) =
  (proof take_append for sort)
    a
    (cost_le a cost)
    (λx. λy. (proof total for leq_nat) (cost x) (cost y))
    (λx. λy. λz. λxy. λyz. (proof trans for leq_nat) (cost x) (cost y) (cost z) xy yz)
    k
    xs
    ys

pub theorem least_k_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (k : Nat) (xs : List a)
    : Equal
        (List b)
        (least_k b cost k (map a b f xs))
        (map a b f (least_k a (comp a b Nat cost f) k xs)) =
  sym
    (List b)
    (map a b f (take a k (sort a (cost_le a (comp a b Nat cost f)) xs)))
    (take b k (sort b (cost_le b cost) (map a b f xs)))
    (trans
      (List b)
      (map a b f (take a k (sort a (cost_le a (comp a b Nat cost f)) xs)))
      (take b k (map a b f (sort a (cost_le a (comp a b Nat cost f)) xs)))
      (take b k (sort b (cost_le b cost) (map a b f xs)))
      ((proof map for take) a b f k (sort a (cost_le a (comp a b Nat cost f)) xs))
      (cong
        (List b)
        (List b)
        (map a b f (sort a (cost_le a (comp a b Nat cost f)) xs))
        (sort b (cost_le b cost) (map a b f xs))
        (take b k)
        ((proof map for sort)
          a
          b
          f
          (cost_le a (comp a b Nat cost f))
          (cost_le b cost)
          (λx. λy. Refl)
          xs)))

pub theorem least_k_shortlist
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k (least_k a cost (add k m) xs)) (least_k a cost k xs) =
  trans
    (List a)
    (least_k a cost k (least_k a cost (add k m) xs))
    (take a k (least_k a cost (add k m) xs))
    (least_k a cost k xs)
    (cong
      (List a)
      (List a)
      (sort a (cost_le a cost) (least_k a cost (add k m) xs))
      (least_k a cost (add k m) xs)
      (take a k)
      ((proof sorted_fixed for sort)
        a
        (cost_le a cost)
        (least_k a cost (add k m) xs)
        (least_k_sorted a cost (add k m) xs)))
    (sym
      (List a)
      (least_k a cost k xs)
      (take a k (least_k a cost (add k m) xs))
      (least_k_prefix a cost k m xs))

pub theorem least_k_sorted_input
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : is_sorted a (cost_le a cost) xs → Equal (List a) (least_k a cost k xs) (take a k xs) =
  λsorted_xs.
    cong
      (List a)
      (List a)
      (sort a (cost_le a cost) xs)
      xs
      (take a k)
      ((proof sorted_fixed for sort) a (cost_le a cost) xs sorted_xs)

pub fn argmax (a : Type) (cost : a → Nat) (xs : NonEmpty a) : a =
  argmax_from a cost (nonempty_head a xs) (nonempty_tail a xs)

pub theorem argmax_member
      (a : Type) (cost : a → Nat) (xs : NonEmpty a)
    : list_elem a (argmax a cost xs) (nonempty_to_list a xs) =
  J
    (λl _.
      list_elem a (argmax a cost xs) l → list_elem a (argmax a cost xs) (nonempty_to_list a xs))
    (λmember. member)
    (nonempty_to_list_shape a xs)
    (select_from_member a cost costlier (nonempty_head a xs) (nonempty_tail a xs))

pub theorem argmax_greatest
      (a : Type) (cost : a → Nat) (xs : NonEmpty a)
    : (y : a)
      → list_elem a y (nonempty_to_list a xs)
      → IsTrue (leq_nat (cost y) (cost (argmax a cost xs))) =
  λy.
    λmember.
      argmax_from_greatest
        a
        cost
        (nonempty_head a xs)
        (nonempty_tail a xs)
        y
        (J (λl _. list_elem a y l) member (nonempty_to_list_shape a xs))

pub theorem argmax_no_costlier
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (y : a)
    : list_elem a y (nonempty_to_list a xs)
      → Equal Bool (lt_nat (cost (argmax a cost xs)) (cost y)) False =
  λmember.
    (proof leq_not_lt for lt_nat)
      (cost y)
      (cost (argmax a cost xs))
      (argmax_greatest a cost xs y member)

pub theorem argmax_head_on_tie
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : ((y : a) → list_elem a y rest → IsTrue (leq_nat (cost y) (cost x)))
      → Equal a (argmax a cost (nonempty_cons a x rest)) x =
  match rest {
    Nil ↦ λbound. Refl;
    Cons z zs ↦
      λbound.
        choose_no
          a
          (costlier (cost (argmax_from a cost z zs)) (cost x))
          (argmax_from a cost z zs)
          x
          ((proof leq_not_lt for lt_nat)
            (cost (argmax_from a cost z zs))
            (cost x)
            (bound (argmax_from a cost z zs) (select_from_member a cost costlier z zs)))
  }

pub theorem argmax_singleton
      (a : Type) (cost : a → Nat) (x : a)
    : Equal a (argmax a cost (nonempty_singleton a x)) x =
  Refl

pub theorem argmax_keeps_head
      (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a)
    : Equal Bool (lt_nat (cost x) (cost (argmax a cost (nonempty_cons a y ys)))) False
      → Equal a (argmax a cost (nonempty_cons a x (Cons a y ys))) x =
  choose_no a (costlier (cost (argmax_from a cost y ys)) (cost x)) (argmax_from a cost y ys) x

pub theorem argmax_takes_tail
      (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a)
    : Equal Bool (lt_nat (cost x) (cost (argmax a cost (nonempty_cons a y ys)))) True
      → Equal a
        (argmax a cost (nonempty_cons a x (Cons a y ys)))
        (argmax a cost (nonempty_cons a y ys)) =
  choose_yes a (costlier (cost (argmax_from a cost y ys)) (cost x)) (argmax_from a cost y ys) x

pub theorem argmax_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : NonEmpty a)
    : Equal a (argmax a (comp a Nat Nat f cost) xs) (argmax a cost xs) =
  select_from_cost_order
    a
    cost
    costlier
    f
    (λi. λj. same_order j i)
    (nonempty_head a xs)
    (nonempty_tail a xs)

pub theorem argmin_reversed_cost_argmax
      (a : Type)
      (cost : a → Nat)
      (reversed : a → Nat)
      (reverses : (x : a)
        → (y : a)
        → Equal
        Bool
        (lt_nat (reversed x) (reversed y))
        (lt_nat (cost y) (cost x)))
      (xs : NonEmpty a)
    : Equal a (argmin a reversed xs) (argmax a cost xs) =
  select_from_order_agree
    a
    reversed
    lt_nat
    cost
    costlier
    reverses
    (nonempty_head a xs)
    (nonempty_tail a xs)

pub theorem argmax_append_keeps_left
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmax a cost xs)) (cost (argmax a cost ys))) False
      → Equal a (argmax a cost (nonempty_append a xs ys)) (argmax a cost xs) =
  λh.
    trans
      a
      (argmax a cost (nonempty_append a xs ys))
      (choose
        a
        (costlier (cost (argmax a cost ys)) (cost (argmax a cost xs)))
        (argmax a cost ys)
        (argmax a cost xs))
      (argmax a cost xs)
      (select_append_choice a cost costlier costlier_true_trans costlier_false_trans xs ys)
      (choose_no
        a
        (costlier (cost (argmax a cost ys)) (cost (argmax a cost xs)))
        (argmax a cost ys)
        (argmax a cost xs)
        h)

pub theorem argmax_append_takes_right
      (a : Type) (cost : a → Nat) (xs : NonEmpty a) (ys : NonEmpty a)
    : Equal Bool (lt_nat (cost (argmax a cost xs)) (cost (argmax a cost ys))) True
      → Equal a (argmax a cost (nonempty_append a xs ys)) (argmax a cost ys) =
  λh.
    trans
      a
      (argmax a cost (nonempty_append a xs ys))
      (choose
        a
        (costlier (cost (argmax a cost ys)) (cost (argmax a cost xs)))
        (argmax a cost ys)
        (argmax a cost xs))
      (argmax a cost ys)
      (select_append_choice a cost costlier costlier_true_trans costlier_false_trans xs ys)
      (choose_yes
        a
        (costlier (cost (argmax a cost ys)) (cost (argmax a cost xs)))
        (argmax a cost ys)
        (argmax a cost xs)
        h)

pub theorem argmax_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : NonEmpty a)
    : Equal b (argmax b cost (nonempty_map a b f xs)) (f (argmax a (comp a b Nat cost f) xs)) =
  select_map a b f cost costlier xs

pub fn argmax_option (a : Type) (cost : a → Nat) (xs : List a) : Option a =
  match xs {
    Nil ↦ None a;
    Cons x rest ↦ Some a (argmax a cost (nonempty_cons a x rest))
  }

pub theorem argmax_option_nil
      (a : Type) (cost : a → Nat)
    : Equal (Option a) (argmax_option a cost (Nil a)) (None a) =
  Proved

pub theorem argmax_option_cons
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : Equal
        (Option a)
        (argmax_option a cost (Cons a x rest))
        (Some a (argmax a cost (nonempty_cons a x rest))) =
  Refl

pub theorem argmax_option_member
      (a : Type) (cost : a → Nat) (xs : List a) (y : a)
    : Equal (Option a) (argmax_option a cost xs) (Some a y) → list_elem a y xs =
  λfound. J (λr _. option_member a xs r) (argmax_option_member_base a cost xs) found

pub theorem argmax_option_greatest
      (a : Type) (cost : a → Nat) (xs : List a) (y : a)
    : Equal (Option a) (argmax_option a cost xs) (Some a y)
      → (z : a)
      → list_elem a z xs
      → IsTrue (leq_nat (cost z) (cost y)) =
  λfound. J (λr _. option_greatest a cost xs r) (argmax_option_greatest_base a cost xs) found

pub theorem argmax_option_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (xs : List a)
    : Equal (Option a) (argmax_option a (comp a Nat Nat f cost) xs) (argmax_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        a
        (Option a)
        (argmax a (comp a Nat Nat f cost) (nonempty_cons a x rest))
        (argmax a cost (nonempty_cons a x rest))
        (Some a)
        (argmax_cost_order_invariant a cost f same_order (nonempty_cons a x rest))
  }

pub theorem argmax_option_append_keeps_left
      (a : Type) (cost : a → Nat) (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmax a cost (nonempty_cons a x xs)))
          (cost (argmax a cost (nonempty_cons a y ys))))
        False
      → Equal
        (Option a)
        (argmax_option a cost (list_append a (Cons a x xs) (Cons a y ys)))
        (argmax_option a cost (Cons a x xs)) =
  λh.
    cong
      a
      (Option a)
      (argmax a cost (nonempty_append a (nonempty_cons a x xs) (nonempty_cons a y ys)))
      (argmax a cost (nonempty_cons a x xs))
      (Some a)
      (argmax_append_keeps_left a cost (nonempty_cons a x xs) (nonempty_cons a y ys) h)

pub theorem argmax_option_append_takes_right
      (a : Type) (cost : a → Nat) (x : a) (xs : List a) (y : a) (ys : List a)
    : Equal Bool
        (lt_nat
          (cost (argmax a cost (nonempty_cons a x xs)))
          (cost (argmax a cost (nonempty_cons a y ys))))
        True
      → Equal
        (Option a)
        (argmax_option a cost (list_append a (Cons a x xs) (Cons a y ys)))
        (argmax_option a cost (Cons a y ys)) =
  λh.
    cong
      a
      (Option a)
      (argmax a cost (nonempty_append a (nonempty_cons a x xs) (nonempty_cons a y ys)))
      (argmax a cost (nonempty_cons a y ys))
      (Some a)
      (argmax_append_takes_right a cost (nonempty_cons a x xs) (nonempty_cons a y ys) h)

pub theorem argmax_option_map
      (a : Type) (b : Type) (f : a → b) (cost : b → Nat) (xs : List a)
    : Equal
        (Option b)
        (argmax_option b cost (map a b f xs))
        (option_image a b f (argmax_option a (comp a b Nat cost f) xs)) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        b
        (Option b)
        (argmax b cost (nonempty_map a b f (nonempty_cons a x rest)))
        (f (argmax a (comp a b Nat cost f) (nonempty_cons a x rest)))
        (Some b)
        (argmax_map a b f cost (nonempty_cons a x rest))
  }

pub fn cost_ge (a : Type) (cost : a → Nat) (x : a) (y : a) : Bool = cost_le a cost y x

pub fn greatest_k (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) : List a =
  take a k (sort a (cost_ge a cost) xs)

pub theorem greatest_k_length
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Nat (length a (greatest_k a cost k xs)) (min k (length a xs)) =
  trans
    Nat
    (length a (take a k (sort a (cost_ge a cost) xs)))
    (min k (length a (sort a (cost_ge a cost) xs)))
    (min k (length a xs))
    ((proof length for take) a k (sort a (cost_ge a cost) xs))
    (cong
      Nat
      Nat
      (length a (sort a (cost_ge a cost) xs))
      (length a xs)
      (min k)
      ((proof length for sort) a (cost_ge a cost) xs))

pub theorem greatest_k_member
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a)
    : list_elem a y (greatest_k a cost k xs) → list_elem a y xs =
  λmember.
    (proof member for sort)
      a
      (cost_ge a cost)
      xs
      y
      ((proof member for take) a k (sort a (cost_ge a cost) xs) y member)

pub theorem greatest_k_sorted
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : is_sorted a (cost_ge a cost) (greatest_k a cost k xs) =
  (proof sorted for take)
    a
    (cost_ge a cost)
    k
    (sort a (cost_ge a cost) xs)
    ((proof sorted for sort)
      a
      (cost_ge a cost)
      (λx. λy. (proof total for leq_nat) (cost y) (cost x))
      xs)

pub theorem greatest_k_ties_earliest
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (w : a)
    : Equal
        (List a)
        (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs))
        (take
          a
          (length a (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs)))
          (filter a (eq_from_ord a (cost_ge a cost) w) xs)) =
  trans
    (List a)
    (filter a (eq_from_ord a (cost_ge a cost) w) (take a k (sort a (cost_ge a cost) xs)))
    (take
      a
      (length
        a
        (filter a (eq_from_ord a (cost_ge a cost) w) (take a k (sort a (cost_ge a cost) xs))))
      (filter a (eq_from_ord a (cost_ge a cost) w) (sort a (cost_ge a cost) xs)))
    (take
      a
      (length
        a
        (filter a (eq_from_ord a (cost_ge a cost) w) (take a k (sort a (cost_ge a cost) xs))))
      (filter a (eq_from_ord a (cost_ge a cost) w) xs))
    ((proof filter_prefix for take)
      a
      (eq_from_ord a (cost_ge a cost) w)
      k
      (sort a (cost_ge a cost) xs))
    (cong
      (List a)
      (List a)
      (filter a (eq_from_ord a (cost_ge a cost) w) (sort a (cost_ge a cost) xs))
      (filter a (eq_from_ord a (cost_ge a cost) w) xs)
      (λclass_members.
        take
          a
          (length a (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs)))
          class_members)
      ((proof stable_class for sort)
        a
        (cost_ge a cost)
        (λx. λy. (proof total for leq_nat) (cost y) (cost x))
        (λx. λy. λz. λxy. λyz. (proof trans for leq_nat) (cost z) (cost y) (cost x) yz xy)
        w
        xs))

pub theorem greatest_k_costlier_class_selected
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    : list_elem a y (greatest_k a cost k xs)
      → list_elem a z xs
      → Equal Bool (lt_nat (cost y) (cost z)) True
      → Equal
        (List a)
        (filter a (eq_from_ord a (cost_ge a cost) z) (greatest_k a cost k xs))
        (filter a (eq_from_ord a (cost_ge a cost) z) xs) =
  λselected.
    λz_member.
      λcostlier.
        trans
          (List a)
          (filter a (eq_from_ord a (cost_ge a cost) z) (take a k (sort a (cost_ge a cost) xs)))
          (filter a (eq_from_ord a (cost_ge a cost) z) (sort a (cost_ge a cost) xs))
          (filter a (eq_from_ord a (cost_ge a cost) z) xs)
          (sorted_prefix_class_complete
            a
            (cost_ge a cost)
            (λx. (proof refl for leq_nat) (cost x))
            (λx. λq. λv. λxq. λqv. (proof trans for leq_nat) (cost v) (cost q) (cost x) qv xq)
            k
            (sort a (cost_ge a cost) xs)
            ((proof sorted for sort)
              a
              (cost_ge a cost)
              (λx. λq. (proof total for leq_nat) (cost q) (cost x))
              xs)
            y
            selected
            z
            (lt_excludes_reverse_leq (cost y) (cost z) costlier))
          ((proof stable_class for sort)
            a
            (cost_ge a cost)
            (λx. λq. (proof total for leq_nat) (cost q) (cost x))
            (λx. λq. λv. λxq. λqv. (proof trans for leq_nat) (cost v) (cost q) (cost x) qv xq)
            z
            xs)

pub theorem greatest_k_separation
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
    : list_elem a y (greatest_k a cost k xs)
      → list_elem a z xs
      → (list_elem a z (greatest_k a cost k xs) → Bottom)
      → IsTrue (leq_nat (cost z) (cost y)) =
  λselected.
    λinput_member.
      λunselected.
        or_cases
          (leq_nat (cost z) (cost y))
          (lt_nat (cost y) (cost z))
          (IsTrue (leq_nat (cost z) (cost y)))
          (order_or_reverse_lt (cost z) (cost y))
          (λbound. bound)
          (λcostlier.
            absurd
              (unselected
                (member_from_class_equal
                  a
                  (cost_ge a cost)
                  (λx. (proof refl for leq_nat) (cost x))
                  z
                  (greatest_k a cost k xs)
                  xs
                  (greatest_k_costlier_class_selected
                    a
                    cost
                    k
                    xs
                    y
                    z
                    selected
                    input_member
                    costlier)
                  input_member)))

pub theorem greatest_k_one_nil
      (a : Type) (cost : a → Nat)
    : Equal (List a) (greatest_k a cost (Suc Zero) (Nil a)) (Nil a) =
  Proved

pub theorem greatest_k_one_cons
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : Equal
        (List a)
        (greatest_k a cost (Suc Zero) (Cons a x rest))
        (Cons a (argmax a cost (nonempty_cons a x rest)) (Nil a)) =
  match rest {
    Nil ↦ Refl;
    Cons y ys ↦
      greatest_k_sort_cons_step
        a
        cost
        x
        y
        ys
        (sort a (cost_ge a cost) (Cons a y ys))
        (greatest_k_one_cons a cost y ys)
  }

pub theorem greatest_k_cost_order_invariant
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (k : Nat)
      (xs : List a)
    : Equal (List a) (greatest_k a (comp a Nat Nat f cost) k xs) (greatest_k a cost k xs) =
  cong
    (List a)
    (List a)
    (sort a (cost_ge a (comp a Nat Nat f cost)) xs)
    (sort a (cost_ge a cost) xs)
    (take a k)
    ((proof comparator_cong for sort)
      a
      (cost_ge a (comp a Nat Nat f cost))
      (cost_ge a cost)
      (λx. λy. least_k_cost_le_order a cost f same_order y x)
      xs)

pub theorem greatest_k_prefix
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (greatest_k a cost k xs) (take a k (greatest_k a cost (add k m) xs)) =
  sym
    (List a)
    (take a k (take a (add k m) (sort a (cost_ge a cost) xs)))
    (take a k (sort a (cost_ge a cost) xs))
    ((proof prefix for take)
      a
      k
      (add k m)
      (sort a (cost_ge a cost) xs)
      (leq_nat_add_left_bound k m))

pub theorem greatest_k_saturated
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) k) True
      → Equal (List a) (greatest_k a cost k xs) (sort a (cost_ge a cost) xs) =
  λcovered.
    (proof saturated for take)
      a
      k
      (sort a (cost_ge a cost) xs)
      (trans
        Bool
        (leq_nat (length a (sort a (cost_ge a cost) xs)) k)
        (leq_nat (length a xs) k)
        True
        (cong
          Nat
          Bool
          (length a (sort a (cost_ge a cost) xs))
          (length a xs)
          (λn. leq_nat n k)
          ((proof length for sort) a (cost_ge a cost) xs))
        covered)

fn argmin_from (a : Type) (cost : a → Nat) (x : a) (rest : List a) : a =
  select_from a cost lt_nat x rest

fn argmax_from (a : Type) (cost : a → Nat) (x : a) (rest : List a) : a =
  select_from a cost costlier x rest

fn costlier (challenger : Nat) (incumbent : Nat) : Bool = lt_nat incumbent challenger

fn select_from
      (a : Type) (cost : a → Nat) (better : Nat → Nat → Bool) (x : a) (rest : List a)
    : a =
  match rest {
    Nil ↦ x;
    Cons y ys ↦
      let tail_choice =
        select_from a cost better y ys
      in
        choose a (better (cost tail_choice) (cost x)) tail_choice x
  }

fn choose (a : Type) (b : Bool) (yes : a) (no : a) : a =
  match b {
    True ↦ yes;
    False ↦ no
  }

theorem argmin_from_member
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : list_elem a (argmin_from a cost x rest) (Cons a x rest) =
  select_from_member a cost lt_nat x rest

theorem select_from_member
      (a : Type) (cost : a → Nat) (better : Nat → Nat → Bool) (x : a) (rest : List a)
    : list_elem a (select_from a cost better x rest) (Cons a x rest) =
  match rest {
    Nil ↦ list_elem_head a x (Nil a);
    Cons y ys ↦
      choose_elem
        a
        (better (cost (select_from a cost better y ys)) (cost x))
        (select_from a cost better y ys)
        x
        (Cons a y ys)
        (select_from_member a cost better y ys)
  }

theorem argmin_from_least
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : (y : a)
      → list_elem a y (Cons a x rest)
      → IsTrue (leq_nat (cost (argmin_from a cost x rest)) (cost y)) =
  match rest {
    Nil ↦
      λy.
        λmember.
          elim_trunc
            (IsTrue (leq_nat (cost x) (cost y)))
            (λcase.
              match case {
                Inl same ↦
                  J
                    (λv _. IsTrue (leq_nat (cost v) (cost y)))
                    ((proof refl for leq_nat) (cost y))
                    same;
                Inr later ↦ absurd later
              })
            member;
    Cons z zs ↦
      λy.
        λmember.
          elim_trunc
            (IsTrue (leq_nat (cost (argmin_from a cost x (Cons a z zs))) (cost y)))
            (λcase.
              match case {
                Inl same ↦
                  J
                    (λv _.
                      IsTrue (leq_nat (cost (argmin_from a cost x (Cons a z zs))) (cost v))
                      → IsTrue (leq_nat (cost (argmin_from a cost x (Cons a z zs))) (cost y)))
                    (λh. h)
                    same
                    (choose_le_no
                      a
                      cost
                      (argmin_from a cost z zs)
                      x
                      (lt_nat (cost (argmin_from a cost z zs)) (cost x))
                      Refl);
                Inr later ↦
                  (proof trans for leq_nat)
                    (cost (argmin_from a cost x (Cons a z zs)))
                    (cost (argmin_from a cost z zs))
                    (cost y)
                    (choose_le_yes
                      a
                      cost
                      (argmin_from a cost z zs)
                      x
                      (lt_nat (cost (argmin_from a cost z zs)) (cost x))
                      Refl)
                    (argmin_from_least a cost z zs y later)
              })
            member
  }

theorem choose_elem
      (a : Type) (b : Bool) (yes : a) (no : a) (later : List a)
    : list_elem a yes later → list_elem a (choose a b yes no) (Cons a no later) =
  match b {
    True ↦ λmember. list_elem_later a yes no later member;
    False ↦ λmember. list_elem_head a no later
  }

theorem choose_no
      (a : Type) (b : Bool) (yes : a) (no : a)
    : Equal Bool b False → Equal a (choose a b yes no) no =
  match b {
    True ↦ λh. absurd h;
    False ↦ λh. Refl
  }

theorem choose_yes
      (a : Type) (b : Bool) (yes : a) (no : a)
    : Equal Bool b True → Equal a (choose a b yes no) yes =
  match b {
    True ↦ λh. Refl;
    False ↦ λh. absurd h
  }

theorem select_map
      (a : Type)
      (b : Type)
      (f : a → b)
      (cost : b → Nat)
      (better : Nat → Nat → Bool)
      (xs : NonEmpty a)
    : Equal b
        (select b cost better (nonempty_map a b f xs))
        (f (select a (comp a b Nat cost f) better xs)) =
  trans
    b
    (select b cost better (nonempty_map a b f xs))
    (select_view
      b
      cost
      better
      (nonempty_head b (nonempty_map a b f xs))
      (nonempty_to_list b (nonempty_map a b f xs)))
    (f (select a (comp a b Nat cost f) better xs))
    (select_via_view b cost better (nonempty_map a b f xs))
    (J
      (λl _.
        Equal
          b
          (select_view b cost better (nonempty_head b (nonempty_map a b f xs)) l)
          (f (select a (comp a b Nat cost f) better xs)))
      (select_from_map a b f cost better (nonempty_head a xs) (nonempty_tail a xs))
      (sym
        (List b)
        (nonempty_to_list b (nonempty_map a b f xs))
        (Cons b (f (nonempty_head a xs)) (map a b f (nonempty_tail a xs)))
        (trans
          (List b)
          (nonempty_to_list b (nonempty_map a b f xs))
          (map a b f (nonempty_to_list a xs))
          (Cons b (f (nonempty_head a xs)) (map a b f (nonempty_tail a xs)))
          ((proof list_view for nonempty_map) a b f xs)
          (cong
            (List a)
            (List b)
            (nonempty_to_list a xs)
            (Cons a (nonempty_head a xs) (nonempty_tail a xs))
            (map a b f)
            (nonempty_to_list_shape a xs)))))

theorem choose_map
      (a : Type) (b : Type) (f : a → b) (c : Bool) (yes : a) (no : a)
    : Equal b (choose b c (f yes) (f no)) (f (choose a c yes no)) =
  match c {
    True ↦ Refl;
    False ↦ Refl
  }

theorem select_from_map
      (a : Type)
      (b : Type)
      (f : a → b)
      (cost : b → Nat)
      (better : Nat → Nat → Bool)
      (x : a)
      (rest : List a)
    : Equal b
        (select_from b cost better (f x) (map a b f rest))
        (f (select_from a (comp a b Nat cost f) better x rest)) =
  match rest {
    Nil ↦ Refl;
    Cons y ys ↦
      trans
        b
        (select_from b cost better (f x) (map a b f (Cons a y ys)))
        (choose
          b
          (better (cost (f (select_from a (comp a b Nat cost f) better y ys))) (cost (f x)))
          (f (select_from a (comp a b Nat cost f) better y ys))
          (f x))
        (f (select_from a (comp a b Nat cost f) better x (Cons a y ys)))
        (cong
          b
          b
          (select_from b cost better (f y) (map a b f ys))
          (f (select_from a (comp a b Nat cost f) better y ys))
          (λt. choose b (better (cost t) (cost (f x))) t (f x))
          (select_from_map a b f cost better y ys))
        (choose_map
          a
          b
          f
          (better (cost (f (select_from a (comp a b Nat cost f) better y ys))) (cost (f x)))
          (select_from a (comp a b Nat cost f) better y ys)
          x)
  }

fn select (a : Type) (cost : a → Nat) (better : Nat → Nat → Bool) (xs : NonEmpty a) : a =
  select_from a cost better (nonempty_head a xs) (nonempty_tail a xs)

fn select_view
      (a : Type) (cost : a → Nat) (better : Nat → Nat → Bool) (fallback : a) (l : List a)
    : a =
  match l {
    Nil ↦ fallback;
    Cons x rest ↦ select_from a cost better x rest
  }

theorem select_via_view
      (a : Type) (cost : a → Nat) (better : Nat → Nat → Bool) (xs : NonEmpty a)
    : Equal a
        (select a cost better xs)
        (select_view a cost better (nonempty_head a xs) (nonempty_to_list a xs)) =
  J
    (λl _. Equal a (select a cost better xs) (select_view a cost better (nonempty_head a xs) l))
    Refl
    (sym
      (List a)
      (nonempty_to_list a xs)
      (Cons a (nonempty_head a xs) (nonempty_tail a xs))
      (nonempty_to_list_shape a xs))

fn holds_at (r : Nat → Nat → Bool) (b : Bool) (i : Nat) (j : Nat) : Prop = Equal Bool (r i j) b

fn transitive_at (r : Nat → Nat → Bool) (b : Bool) : Prop =
  (i : Nat) → (j : Nat) → (k : Nat) → holds_at r b i j → holds_at r b j k → holds_at r b i k

theorem select_append_choice
      (a : Type)
      (cost : a → Nat)
      (better : Nat → Nat → Bool)
      (better_trans : transitive_at better True)
      (not_better_trans : transitive_at better False)
      (xs : NonEmpty a)
      (ys : NonEmpty a)
    : Equal a
        (select a cost better (nonempty_append a xs ys))
        (choose
          a
          (better (cost (select a cost better ys)) (cost (select a cost better xs)))
          (select a cost better ys)
          (select a cost better xs)) =
  let d : a =
    nonempty_head a (nonempty_append a xs ys)
  in
    trans
      a
      (select a cost better (nonempty_append a xs ys))
      (select_view a cost better d (nonempty_to_list a (nonempty_append a xs ys)))
      (choose
        a
        (better (cost (select a cost better ys)) (cost (select a cost better xs)))
        (select a cost better ys)
        (select a cost better xs))
      (select_via_view a cost better (nonempty_append a xs ys))
      (trans
        a
        (select_view a cost better d (nonempty_to_list a (nonempty_append a xs ys)))
        (select_view
          a
          cost
          better
          d
          (list_append a (nonempty_to_list a xs) (nonempty_to_list a ys)))
        (choose
          a
          (better (cost (select a cost better ys)) (cost (select a cost better xs)))
          (select a cost better ys)
          (select a cost better xs))
        (cong
          (List a)
          a
          (nonempty_to_list a (nonempty_append a xs ys))
          (list_append a (nonempty_to_list a xs) (nonempty_to_list a ys))
          (λl. select_view a cost better d l)
          ((proof list_view for nonempty_append) a xs ys))
        (trans
          a
          (select_view
            a
            cost
            better
            d
            (list_append a (nonempty_to_list a xs) (nonempty_to_list a ys)))
          (select_view
            a
            cost
            better
            d
            (list_append
              a
              (Cons a (nonempty_head a xs) (nonempty_tail a xs))
              (Cons a (nonempty_head a ys) (nonempty_tail a ys))))
          (choose
            a
            (better (cost (select a cost better ys)) (cost (select a cost better xs)))
            (select a cost better ys)
            (select a cost better xs))
          (J
            (λl _.
              Equal
                a
                (select_view
                  a
                  cost
                  better
                  d
                  (list_append a (nonempty_to_list a xs) (nonempty_to_list a ys)))
                (select_view
                  a
                  cost
                  better
                  d
                  (list_append a (Cons a (nonempty_head a xs) (nonempty_tail a xs)) l)))
            (cong
              (List a)
              a
              (nonempty_to_list a xs)
              (Cons a (nonempty_head a xs) (nonempty_tail a xs))
              (λl. select_view a cost better d (list_append a l (nonempty_to_list a ys)))
              (nonempty_to_list_shape a xs))
            (nonempty_to_list_shape a ys))
          (select_from_append
            a
            cost
            better
            better_trans
            not_better_trans
            (nonempty_head a xs)
            (nonempty_tail a xs)
            (nonempty_head a ys)
            (nonempty_tail a ys))))

theorem select_from_append
      (a : Type)
      (cost : a → Nat)
      (better : Nat → Nat → Bool)
      (better_trans : transitive_at better True)
      (not_better_trans : transitive_at better False)
      (x : a)
      (rest : List a)
      (y : a)
      (more : List a)
    : Equal a
        (select_from a cost better x (list_append a rest (Cons a y more)))
        (choose
          a
          (better
            (cost (select_from a cost better y more))
            (cost (select_from a cost better x rest)))
          (select_from a cost better y more)
          (select_from a cost better x rest)) =
  match rest {
    Nil ↦ Refl;
    Cons z zs ↦
      J
        (λt _.
          Equal
            a
            (choose a (better (cost t) (cost x)) t x)
            (choose
              a
              (better
                (cost (select_from a cost better y more))
                (cost (select_from a cost better x (Cons a z zs))))
              (select_from a cost better y more)
              (select_from a cost better x (Cons a z zs))))
        (choose_better_assoc
          a
          cost
          better
          better_trans
          not_better_trans
          x
          (select_from a cost better z zs)
          (select_from a cost better y more)
          (better (cost (select_from a cost better z zs)) (cost x))
          (better
            (cost (select_from a cost better y more))
            (cost (select_from a cost better z zs)))
          Refl
          Refl)
        (sym
          a
          (select_from a cost better z (list_append a zs (Cons a y more)))
          (choose
            a
            (better
              (cost (select_from a cost better y more))
              (cost (select_from a cost better z zs)))
            (select_from a cost better y more)
            (select_from a cost better z zs))
          (select_from_append a cost better better_trans not_better_trans z zs y more))
  }

theorem choose_better_assoc
      (a : Type)
      (cost : a → Nat)
      (better : Nat → Nat → Bool)
      (better_trans : transitive_at better True)
      (not_better_trans : transitive_at better False)
      (x : a)
      (l : a)
      (r : a)
      (b1 : Bool)
      (b2 : Bool)
    : Equal Bool (better (cost l) (cost x)) b1
      → Equal Bool (better (cost r) (cost l)) b2
      → Equal a
        (choose a (better (cost (choose a b2 r l)) (cost x)) (choose a b2 r l) x)
        (choose a (better (cost r) (cost (choose a b1 l x))) r (choose a b1 l x)) =
  match b1 {
    True ↦
      match b2 {
        True ↦
          λh1.
            λh2.
              trans
                a
                (choose a (better (cost r) (cost x)) r x)
                r
                (choose a (better (cost r) (cost l)) r l)
                (choose_yes
                  a
                  (better (cost r) (cost x))
                  r
                  x
                  (better_trans (cost r) (cost l) (cost x) h2 h1))
                (sym
                  a
                  (choose a (better (cost r) (cost l)) r l)
                  r
                  (choose_yes a (better (cost r) (cost l)) r l h2));
        False ↦
          λh1.
            λh2.
              trans
                a
                (choose a (better (cost l) (cost x)) l x)
                l
                (choose a (better (cost r) (cost l)) r l)
                (choose_yes a (better (cost l) (cost x)) l x h1)
                (sym
                  a
                  (choose a (better (cost r) (cost l)) r l)
                  l
                  (choose_no a (better (cost r) (cost l)) r l h2))
      };
    False ↦
      match b2 {
        True ↦ λh1. λh2. Refl;
        False ↦
          λh1.
            λh2.
              trans
                a
                (choose a (better (cost l) (cost x)) l x)
                x
                (choose a (better (cost r) (cost x)) r x)
                (choose_no a (better (cost l) (cost x)) l x h1)
                (sym
                  a
                  (choose a (better (cost r) (cost x)) r x)
                  x
                  (choose_no
                    a
                    (better (cost r) (cost x))
                    r
                    x
                    (not_better_trans (cost r) (cost l) (cost x) h2 h1)))
      }
  }

theorem lt_nat_true_trans
      (i : Nat) (j : Nat) (k : Nat)
    : Equal Bool (lt_nat i j) True
      → Equal Bool (lt_nat j k) True
      → Equal Bool (lt_nat i k) True =
  λfirst. λsecond. (proof trans for lt_nat) i j k first second

theorem lt_nat_false_trans
      (i : Nat) (j : Nat) (k : Nat)
    : Equal Bool (lt_nat i j) False
      → Equal Bool (lt_nat j k) False
      → Equal Bool (lt_nat i k) False =
  λfirst.
    λsecond.
      (proof leq_not_lt for lt_nat)
        k
        i
        ((proof trans for leq_nat)
          k
          j
          i
          ((proof false_reverse_leq for lt_nat) j k second)
          ((proof false_reverse_leq for lt_nat) i j first))

theorem costlier_true_trans
      (i : Nat) (j : Nat) (k : Nat)
    : Equal Bool (costlier i j) True
      → Equal Bool (costlier j k) True
      → Equal Bool (costlier i k) True =
  λfirst. λsecond. (proof trans for lt_nat) k j i second first

theorem costlier_false_trans
      (i : Nat) (j : Nat) (k : Nat)
    : Equal Bool (costlier i j) False
      → Equal Bool (costlier j k) False
      → Equal Bool (costlier i k) False =
  λfirst. λsecond. lt_nat_false_trans k j i second first

theorem select_from_order_agree
      (a : Type)
      (left_cost : a → Nat)
      (left_better : Nat → Nat → Bool)
      (right_cost : a → Nat)
      (right_better : Nat → Nat → Bool)
      (agree : (x : a)
        → (y : a)
        → Equal
        Bool
        (left_better (left_cost x) (left_cost y))
        (right_better (right_cost x) (right_cost y)))
      (x : a)
      (rest : List a)
    : Equal a
        (select_from a left_cost left_better x rest)
        (select_from a right_cost right_better x rest) =
  match rest {
    Nil ↦ Refl;
    Cons y ys ↦
      J
        (λr _.
          Equal
            a
            (choose
              a
              (left_better (left_cost (select_from a left_cost left_better y ys)) (left_cost x))
              (select_from a left_cost left_better y ys)
              x)
            (choose a (right_better (right_cost r) (right_cost x)) r x))
        (cong
          Bool
          a
          (left_better (left_cost (select_from a left_cost left_better y ys)) (left_cost x))
          (right_better (right_cost (select_from a left_cost left_better y ys)) (right_cost x))
          (λb. choose a b (select_from a left_cost left_better y ys) x)
          (agree (select_from a left_cost left_better y ys) x))
        (select_from_order_agree a left_cost left_better right_cost right_better agree y ys)
  }

theorem select_from_cost_order
      (a : Type)
      (cost : a → Nat)
      (better : Nat → Nat → Bool)
      (f : Nat → Nat)
      (same_better : (i : Nat) → (j : Nat) → Equal Bool (better (f i) (f j)) (better i j))
      (x : a)
      (rest : List a)
    : Equal a
        (select_from a (comp a Nat Nat f cost) better x rest)
        (select_from a cost better x rest) =
  match rest {
    Nil ↦ Refl;
    Cons y ys ↦
      J
        (λr _.
          Equal
            a
            (choose
              a
              (better
                (f (cost (select_from a (comp a Nat Nat f cost) better y ys)))
                (f (cost x)))
              (select_from a (comp a Nat Nat f cost) better y ys)
              x)
            (choose a (better (cost r) (cost x)) r x))
        (choose_cost_order
          a
          cost
          better
          f
          same_better
          (select_from a (comp a Nat Nat f cost) better y ys)
          x)
        (select_from_cost_order a cost better f same_better y ys)
  }

theorem choose_cost_order
      (a : Type)
      (cost : a → Nat)
      (better : Nat → Nat → Bool)
      (f : Nat → Nat)
      (same_better : (i : Nat) → (j : Nat) → Equal Bool (better (f i) (f j)) (better i j))
      (yes : a)
      (no : a)
    : Equal a
        (choose a (better (f (cost yes)) (f (cost no))) yes no)
        (choose a (better (cost yes) (cost no)) yes no) =
  J
    (λb _. Equal a (choose a (better (f (cost yes)) (f (cost no))) yes no) (choose a b yes no))
    Refl
    (same_better (cost yes) (cost no))

theorem choose_le_no
      (a : Type) (cost : a → Nat) (yes : a) (no : a) (b : Bool)
    : Equal Bool (lt_nat (cost yes) (cost no)) b
      → IsTrue (leq_nat (cost (choose a b yes no)) (cost no)) =
  match b {
    True ↦ λh. (proof true_leq for lt_nat) (cost yes) (cost no) h;
    False ↦ λh. (proof refl for leq_nat) (cost no)
  }

theorem choose_le_yes
      (a : Type) (cost : a → Nat) (yes : a) (no : a) (b : Bool)
    : Equal Bool (lt_nat (cost yes) (cost no)) b
      → IsTrue (leq_nat (cost (choose a b yes no)) (cost yes)) =
  match b {
    True ↦ λh. (proof refl for leq_nat) (cost yes);
    False ↦ λh. (proof false_reverse_leq for lt_nat) (cost yes) (cost no) h
  }

theorem argmax_from_greatest
      (a : Type) (cost : a → Nat) (x : a) (rest : List a)
    : (y : a)
      → list_elem a y (Cons a x rest)
      → IsTrue (leq_nat (cost y) (cost (argmax_from a cost x rest))) =
  match rest {
    Nil ↦
      λy.
        λmember.
          elim_trunc
            (IsTrue (leq_nat (cost y) (cost x)))
            (λcase.
              match case {
                Inl same ↦
                  J
                    (λv _. IsTrue (leq_nat (cost y) (cost v)))
                    ((proof refl for leq_nat) (cost y))
                    same;
                Inr later ↦ absurd later
              })
            member;
    Cons z zs ↦
      λy.
        λmember.
          elim_trunc
            (IsTrue (leq_nat (cost y) (cost (argmax_from a cost x (Cons a z zs)))))
            (λcase.
              match case {
                Inl same ↦
                  J
                    (λv _.
                      IsTrue (leq_nat (cost v) (cost (argmax_from a cost x (Cons a z zs))))
                      → IsTrue (leq_nat (cost y) (cost (argmax_from a cost x (Cons a z zs)))))
                    (λh. h)
                    same
                    (choose_ge_no
                      a
                      cost
                      (argmax_from a cost z zs)
                      x
                      (costlier (cost (argmax_from a cost z zs)) (cost x))
                      Refl);
                Inr later ↦
                  (proof trans for leq_nat)
                    (cost y)
                    (cost (argmax_from a cost z zs))
                    (cost (argmax_from a cost x (Cons a z zs)))
                    (argmax_from_greatest a cost z zs y later)
                    (choose_ge_yes
                      a
                      cost
                      (argmax_from a cost z zs)
                      x
                      (costlier (cost (argmax_from a cost z zs)) (cost x))
                      Refl)
              })
            member
  }

theorem choose_ge_no
      (a : Type) (cost : a → Nat) (yes : a) (no : a) (b : Bool)
    : Equal Bool (lt_nat (cost no) (cost yes)) b
      → IsTrue (leq_nat (cost no) (cost (choose a b yes no))) =
  match b {
    True ↦ λh. (proof true_leq for lt_nat) (cost no) (cost yes) h;
    False ↦ λh. (proof refl for leq_nat) (cost no)
  }

theorem choose_ge_yes
      (a : Type) (cost : a → Nat) (yes : a) (no : a) (b : Bool)
    : Equal Bool (lt_nat (cost no) (cost yes)) b
      → IsTrue (leq_nat (cost yes) (cost (choose a b yes no))) =
  match b {
    True ↦ λh. (proof refl for leq_nat) (cost yes);
    False ↦ λh. (proof false_reverse_leq for lt_nat) (cost no) (cost yes) h
  }

fn option_image (a : Type) (b : Type) (f : a → b) (outcome : Option a) : Option b =
  match outcome {
    None ↦ None b;
    Some y ↦ Some b (f y)
  }

fn option_member (a : Type) (xs : List a) (outcome : Option a) : Prop =
  match outcome {
    None ↦ Top;
    Some y ↦ list_elem a y xs
  }

theorem argmin_option_member_base
      (a : Type) (cost : a → Nat) (xs : List a)
    : option_member a xs (argmin_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦ argmin_member a cost (nonempty_cons a x rest)
  }

fn option_least (a : Type) (cost : a → Nat) (xs : List a) (outcome : Option a) : Prop =
  match outcome {
    None ↦ Top;
    Some y ↦ (z : a) → list_elem a z xs → IsTrue (leq_nat (cost y) (cost z))
  }

theorem argmin_option_least_base
      (a : Type) (cost : a → Nat) (xs : List a)
    : option_least a cost xs (argmin_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦ argmin_least a cost (nonempty_cons a x rest)
  }

theorem argmax_option_member_base
      (a : Type) (cost : a → Nat) (xs : List a)
    : option_member a xs (argmax_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦ argmax_member a cost (nonempty_cons a x rest)
  }

fn option_greatest (a : Type) (cost : a → Nat) (xs : List a) (outcome : Option a) : Prop =
  match outcome {
    None ↦ Top;
    Some y ↦ (z : a) → list_elem a z xs → IsTrue (leq_nat (cost z) (cost y))
  }

theorem argmax_option_greatest_base
      (a : Type) (cost : a → Nat) (xs : List a)
    : option_greatest a cost xs (argmax_option a cost xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦ argmax_greatest a cost (nonempty_cons a x rest)
  }

fn bool_transitive (a : Type) (r : a → a → Bool) : Prop =
  (x : a)
    → (y : a)
    → (z : a)
    → Equal Bool
    (r x y)
    True → Equal Bool
    (r y z)
    True → Equal Bool
    (r x z)
    True

theorem sorted_head_bound
      (a : Type)
      (r : a → a → Bool)
      (r_refl : (x : a) → Equal Bool (r x x) True)
      (r_trans : bool_transitive a r)
      (h : a)
      (t : List a)
      (ordered : is_sorted a r (Cons a h t))
    : (q : a) → list_elem a q (Cons a h t) → Equal Bool (r h q) True =
  λq.
    λmember.
      elim_trunc
        (Equal Bool (r h q) True)
        (λcase.
          match case {
            Inl same ↦ J (λv _. Equal Bool (r h v) True) (r_refl h) (sym a q h same);
            Inr later ↦ list_sorted_head_bounded a r r_trans h t ordered q later
          })
        member

theorem sorted_class_excluded
      (a : Type)
      (r : a → a → Bool)
      (r_trans : bool_transitive a r)
      (z : a)
      (h : a)
      (q : a)
      (head_q : Equal Bool (r h q) True)
      (strict : Equal Bool (r h z) False)
    : Equal Bool (eq_from_ord a r z q) True → Bottom =
  λsame_class.
    trans
      Bool
      True
      (r h z)
      False
      (sym
        Bool
        (r h z)
        True
        (r_trans h q z head_q ((proof right for bool_and) (r z q) (r q z) same_class)))
      strict

theorem no_sorted_class
      (a : Type)
      (r : a → a → Bool)
      (r_refl : (x : a) → Equal Bool (r x x) True)
      (r_trans : bool_transitive a r)
      (z : a)
      (h : a)
      (t : List a)
      (ordered : is_sorted a r (Cons a h t))
      (strict : Equal Bool (r h z) False)
    : Equal (List a) (filter a (eq_from_ord a r z) (Cons a h t)) (Nil a) =
  (proof empty_if_none for filter)
    a
    (eq_from_ord a r z)
    (Cons a h t)
    (λq.
      λmember.
        bool_false_of_not_true
          (eq_from_ord a r z q)
          (sorted_class_excluded
            a
            r
            r_trans
            z
            h
            q
            (sorted_head_bound a r r_refl r_trans h t ordered q member)
            strict))

fn class_filter_step (a : Type) (h : a) (tail : List a) (keep : Bool) : List a =
  match keep {
    True ↦ Cons a h tail;
    False ↦ tail
  }

theorem sorted_prefix_class_complete
      (a : Type)
      (r : a → a → Bool)
      (r_refl : (x : a) → Equal Bool (r x x) True)
      (r_trans : bool_transitive a r)
      (k : Nat)
      (sorted : List a)
    : is_sorted a r sorted
      → (y : a)
      → list_elem a y (take a k sorted)
      → (z : a)
      → Equal Bool (r y z) False
      → Equal
        (List a)
        (filter a (eq_from_ord a r z) (take a k sorted))
        (filter a (eq_from_ord a r z) sorted) =
  match k {
    Zero ↦ λordered. λy. λmember. λz. λstrict. absurd member;
    Suc m ↦
      match sorted {
        Nil ↦ λordered. λy. λmember. λz. λstrict. absurd member;
        Cons h t ↦
          λordered.
            λy.
              λmember.
                λz.
                  λstrict.
                    elim_trunc
                      (Equal
                        (List a)
                        (filter a (eq_from_ord a r z) (take a (Suc m) (Cons a h t)))
                        (filter a (eq_from_ord a r z) (Cons a h t)))
                      (λcase.
                        match case {
                          Inl same_yh ↦
                            trans
                              (List a)
                              (filter a (eq_from_ord a r z) (take a (Suc m) (Cons a h t)))
                              (Nil a)
                              (filter a (eq_from_ord a r z) (Cons a h t))
                              (no_sorted_class
                                a
                                r
                                r_refl
                                r_trans
                                z
                                h
                                (take a m t)
                                ((proof sorted for take) a r (Suc m) (Cons a h t) ordered)
                                (J (λv _. Equal Bool (r v z) False) strict same_yh))
                              (sym
                                (List a)
                                (filter a (eq_from_ord a r z) (Cons a h t))
                                (Nil a)
                                (no_sorted_class
                                  a
                                  r
                                  r_refl
                                  r_trans
                                  z
                                  h
                                  t
                                  ordered
                                  (J (λv _. Equal Bool (r v z) False) strict same_yh)));
                          Inr later ↦
                            cong
                              (List a)
                              (List a)
                              (filter a (eq_from_ord a r z) (take a m t))
                              (filter a (eq_from_ord a r z) t)
                              (λclass_tail.
                                class_filter_step a h class_tail (eq_from_ord a r z h))
                              (sorted_prefix_class_complete
                                a
                                r
                                r_refl
                                r_trans
                                m
                                t
                                (list_sorted_tail a r h t ordered)
                                y
                                later
                                z
                                strict)
                        })
                      member
      }
  }

theorem lt_excludes_reverse_leq
      (m : Nat) (n : Nat)
    : Equal Bool (lt_nat m n) True → Equal Bool (leq_nat n m) False =
  λless.
    bool_false_of_not_true
      (leq_nat n m)
      (λreverse.
        trans
          Bool
          True
          (lt_nat m n)
          False
          (sym Bool (lt_nat m n) True less)
          ((proof leq_not_lt for lt_nat) n m reverse))

theorem order_or_reverse_lt (m : Nat) (n : Nat) : IsTrue (bool_or (leq_nat m n) (lt_nat n m)) =
  match m {
    Zero ↦ Proved;
    Suc m2 ↦
      match n {
        Zero ↦ Proved;
        Suc n2 ↦ order_or_reverse_lt m2 n2
      }
  }

theorem member_from_class_equal
      (a : Type)
      (r : a → a → Bool)
      (r_refl : (x : a) → Equal Bool (r x x) True)
      (z : a)
      (selected : List a)
      (xs : List a)
      (same_class : Equal
        (List a)
        (filter a (eq_from_ord a r z) selected)
        (filter a (eq_from_ord a r z) xs))
      (member : list_elem a z xs)
    : list_elem a z selected =
  and_fst
    (list_elem a z selected)
    (Equal Bool (eq_from_ord a r z z) True)
    (list_elem_filter_sound
      a
      (eq_from_ord a r z)
      z
      selected
      (J
        (λselected_class _. list_elem a z selected_class)
        (list_elem_filter_complete
          a
          (eq_from_ord a r z)
          z
          xs
          member
          ((proof intro for bool_and) (r z z) (r z z) (r_refl z) (r_refl z)))
        (sym
          (List a)
          (filter a (eq_from_ord a r z) selected)
          (filter a (eq_from_ord a r z) xs)
          same_class)))

fn le_pick (a : Type) (x : a) (y : a) (m : Nat) (n : Nat) : a =
  match leq_nat m n {
    True ↦ x;
    False ↦ y
  }

fn lt_pick (a : Type) (x : a) (y : a) (m : Nat) (n : Nat) : a =
  match lt_nat n m {
    True ↦ y;
    False ↦ x
  }

theorem bool_choice_equiv
      (a : Type) (x : a) (y : a) (m : Nat) (n : Nat)
    : Equal a (le_pick a x y m n) (lt_pick a x y m n) =
  match m {
    Zero ↦ Refl;
    Suc m2 ↦
      match n {
        Zero ↦ Refl;
        Suc n2 ↦ bool_choice_equiv a x y m2 n2
      }
  }

fn bool_pick (a : Type) (x : a) (h : a) (decision : Bool) : a =
  match decision {
    True ↦ x;
    False ↦ h
  }

theorem take1_insert_cons
      (a : Type) (r : a → a → Bool) (x : a) (h : a) (t : List a) (decision : Bool)
    : Equal Bool (r x h) decision
      → Equal
        (List a)
        (take a (Suc Zero) (insert a r x (Cons a h t)))
        (Cons a (bool_pick a x h decision) (Nil a)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λd _.
            Equal
              (List a)
              (take
                a
                (Suc Zero)
                (match d {
                  True ↦ Cons a x (Cons a h t);
                  False ↦ Cons a h (insert a r x t)
                }))
              (Cons a x (Nil a)))
          Refl
          (sym Bool (r x h) True comparison);
    False ↦
      λcomparison.
        J
          (λd _.
            Equal
              (List a)
              (take
                a
                (Suc Zero)
                (match d {
                  True ↦ Cons a x (Cons a h t);
                  False ↦ Cons a h (insert a r x t)
                }))
              (Cons a h (Nil a)))
          Refl
          (sym Bool (r x h) False comparison)
  }

theorem take1_insert_choice
      (a : Type) (r : a → a → Bool) (x : a) (h : a) (t : List a) (m : Nat) (n : Nat)
    : Equal Bool (r x h) (leq_nat m n)
      → Equal
        (List a)
        (take a (Suc Zero) (insert a r x (Cons a h t)))
        (Cons a (lt_pick a x h m n) (Nil a)) =
  λordered_by.
    trans
      (List a)
      (take a (Suc Zero) (insert a r x (Cons a h t)))
      (Cons a (le_pick a x h m n) (Nil a))
      (Cons a (lt_pick a x h m n) (Nil a))
      (take1_insert_cons a r x h t (leq_nat m n) ordered_by)
      (cong
        a
        (List a)
        (le_pick a x h m n)
        (lt_pick a x h m n)
        (λchoice. Cons a choice (Nil a))
        (bool_choice_equiv a x h m n))

fn head_or (a : Type) (fallback : a) (xs : List a) : a =
  match xs {
    Nil ↦ fallback;
    Cons h t ↦ h
  }

theorem list_singleton_head
      (a : Type) (h : a) (t : List a) (tail_choice : a)
    : Equal (List a) (take a (Suc Zero) (Cons a h t)) (Cons a tail_choice (Nil a))
      → Equal a h tail_choice =
  λsame_first.
    cong (List a) a (Cons a h (Nil a)) (Cons a tail_choice (Nil a)) (head_or a h) same_first

theorem least_k_sort_cons_step
      (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a) (sorted_tail : List a)
    : Equal (List a) (take a (Suc Zero) sorted_tail) (Cons a (argmin_from a cost y ys) (Nil a))
      → Equal
        (List a)
        (take a (Suc Zero) (insert a (cost_le a cost) x sorted_tail))
        (Cons a (argmin_from a cost x (Cons a y ys)) (Nil a)) =
  match sorted_tail {
    Nil ↦ λtail_first. absurd tail_first;
    Cons h t ↦
      λtail_first.
        J
          (λv _.
            Equal
              (List a)
              (take a (Suc Zero) (insert a (cost_le a cost) x (Cons a v t)))
              (Cons a (argmin_from a cost x (Cons a y ys)) (Nil a)))
          (take1_insert_choice
            a
            (cost_le a cost)
            x
            (argmin_from a cost y ys)
            t
            (cost x)
            (cost (argmin_from a cost y ys))
            Refl)
          (sym
            a
            h
            (argmin_from a cost y ys)
            (list_singleton_head a h t (argmin_from a cost y ys) tail_first))
  }

theorem greatest_k_sort_cons_step
      (a : Type) (cost : a → Nat) (x : a) (y : a) (ys : List a) (sorted_tail : List a)
    : Equal (List a) (take a (Suc Zero) sorted_tail) (Cons a (argmax_from a cost y ys) (Nil a))
      → Equal
        (List a)
        (take a (Suc Zero) (insert a (cost_ge a cost) x sorted_tail))
        (Cons a (argmax_from a cost x (Cons a y ys)) (Nil a)) =
  match sorted_tail {
    Nil ↦ λtail_first. absurd tail_first;
    Cons h t ↦
      λtail_first.
        J
          (λv _.
            Equal
              (List a)
              (take a (Suc Zero) (insert a (cost_ge a cost) x (Cons a v t)))
              (Cons a (argmax_from a cost x (Cons a y ys)) (Nil a)))
          (take1_insert_choice
            a
            (cost_ge a cost)
            x
            (argmax_from a cost y ys)
            t
            (cost (argmax_from a cost y ys))
            (cost x)
            Refl)
          (sym
            a
            h
            (argmax_from a cost y ys)
            (list_singleton_head a h t (argmax_from a cost y ys) tail_first))
  }

theorem least_k_leq_order
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (i : Nat)
      (j : Nat)
      (b : Bool)
    : Equal Bool (leq_nat i j) b → Equal Bool (leq_nat (f i) (f j)) b =
  match b {
    True ↦
      λordered.
        (proof false_reverse_leq for lt_nat)
          (f j)
          (f i)
          (trans
            Bool
            (lt_nat (f j) (f i))
            (lt_nat j i)
            False
            (same_order j i)
            ((proof leq_not_lt for lt_nat) i j ordered));
    False ↦
      λunordered.
        bool_false_of_not_true
          (leq_nat (f i) (f j))
          (λmapped.
            absurd
              (trans
                Bool
                True
                (leq_nat i j)
                False
                (sym
                  Bool
                  (leq_nat i j)
                  True
                  ((proof false_reverse_leq for lt_nat)
                    j
                    i
                    (trans
                      Bool
                      (lt_nat j i)
                      (lt_nat (f j) (f i))
                      False
                      (sym Bool (lt_nat (f j) (f i)) (lt_nat j i) (same_order j i))
                      ((proof leq_not_lt for lt_nat) (f i) (f j) mapped))))
                unordered))
  }

theorem least_k_cost_le_order
      (a : Type)
      (cost : a → Nat)
      (f : Nat → Nat)
      (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
      (x : a)
      (y : a)
    : Equal Bool (cost_le a (comp a Nat Nat f cost) x y) (cost_le a cost x y) =
  least_k_leq_order f same_order (cost x) (cost y) (leq_nat (cost x) (cost y)) Refl
```

## Using it

Call `argmin` or `argmax` with the value type, a natural-number cost
function and an existing `NonEmpty` value. Construct inputs with
`nonempty_singleton` or `nonempty_cons`; use `nonempty_to_list` to reason
about the full ordered input. No `DecEq` or order on the candidate type is
required. A singleton returns its sole value; a later candidate replaces the
head only when its cost is strictly lower for `argmin`, or strictly higher for
`argmax`. For a possibly empty `List`, call `argmin_option` for least cost or
`argmax_option` for greatest cost. Each returns `None` for `Nil`; on `Some y`,
its corollaries establish membership and the corresponding cost bound on the
original list. For a total cost transform preserving every strict comparison
in both directions, `argmin_cost_order_invariant` and
`argmax_cost_order_invariant` identify the same input candidate before and
after transforming its costs, including the earlier winner of a tie. For two
non-empty parts, `argmin_append_keeps_left` retains the left choice when the
right minimum is not strictly cheaper, including ties;
`argmin_append_takes_right` selects the right choice when it is strictly
cheaper. `argmax_append_keeps_left` and `argmax_append_takes_right` mirror
them: the left choice is retained unless the right maximum is strictly
costlier, so a tie across the split keeps the earlier left choice. When both
parts are constructed as `Cons` lists, the four corresponding Option laws
select `Some` of the same winner without first exposing the `NonEmpty` view.
The left law covers ties; the right law requires a strict improvement.

Use `argmin_map` or `argmax_map` to select before mapping: rank each
original candidate `x` by `cost (f x)`, then apply `f` to the chosen
candidate. Using the original cost directly need not give the same result,
even when both candidate types are `Nat`. No injectivity premise is needed.
On ordinary lists, use `argmin_option_map` or `argmax_option_map` with the
same composed cost. To state the result in a client, give the private
`option_image` body a local name: return `None b` for `None` and
`Some b (f y)` for `Some y`. The checker unfolds both helpers to the same
body, so the public law proves the equality without importing the helper.

Call `least_k a cost k xs` on an ordinary list when several least-cost
candidates are needed. It returns at most `k` members; `Zero` returns `Nil`,
while a bound beyond the list length returns the entire stable cost order.
The one-result laws agree with the existing nonempty `argmin` selection.

Call `greatest_k a cost k xs` for the costliest candidates. For example, if
`A`, `B`, `C`, and `D` arrive in that order with costs `2`, `1`, `2`, and
`3`, a bound of two selects `[D, A]`, not `[D, C]`. A bound of one gives
the singleton of `argmax` on a nonempty list and `Nil` on an empty list.

## Laws & proofs

`argmin_member` transports the checked membership of the private head/tail
selection to the public list view by `nonempty_to_list_shape`.
`argmin_least` proves a cost bound for every member by eliminating truncated
`list_elem` only into an Ω-valued proposition. `argmin_no_cheaper` uses the
canonical Nat-order bridge to rule out each strictly cheaper member.

`argmin_head_on_tie` keeps the head when its cost bounds every tail member;
`argmin_singleton`, `argmin_keeps_head`, and `argmin_takes_tail` state the
base case and both outcomes of strict comparison. The private selection
proofs distinguish those outcomes by binding the comparison Boolean and its
corresponding equality rather than assuming that an indirectly converted
expression is refined by a match. `argmin_cost_order_invariant` relates two
costs: when `f` gives every strict Nat comparison its original Boolean, each
step of the private selection compares the same way under
`comp a Nat Nat f cost` as under `cost`, so the same candidate is chosen, ties
included. The private `select_from_cost_order` inducts over the tail and
transports the head comparison with `J`; the premise cannot be dropped, since
a cost transform that merges two costs turns them into a tie that keeps the
earlier candidate. The generic strict/non-strict order bridges are public
proofs attached to `lt_nat` in `Data.Numeric.Nat.Order`, not
additional optimization laws or duplicated local recursion.

`argmin_append_keeps_left` and `argmin_append_takes_right` split on the
strict comparison of the right part's minimum cost against the left part's.
The private `select_view` and `select_via_view` transport the shared
selection through `nonempty_to_list_shape`, then `select_append_choice` uses
the public `nonempty_append` list-view proof to combine the two parts.
`select_from_append` inducts over the left tail; `choose_better_assoc`
preserves the earliest tied choice across the split. These helpers are
parameterized by the comparison and take its two transitivity facts, which
`lt_nat_true_trans` and `lt_nat_false_trans` supply for `argmin`. Both public
laws finish by selecting the corresponding branch of the private `choose`.
No constructor of `NonEmpty` is exposed in these proofs.

`argmin_option_cost_order_invariant` closes the empty case by reduction;
on a nonempty list, it lifts the checked cost-order law through `Some`.
`argmin_option_nil` and `argmin_option_cons` reduce the selector on both list
constructors. The private `option_member` and `option_least` predicates assign
`Top` to a missing result and the corresponding list proposition to `Some`.
Their private base proofs use the existing `argmin_member` and `argmin_least`
in the `Cons` case. `J` transports these proofs along the observed result
equality to give the public membership and least-cost corollaries. For two
`Cons` parts, `argmin_option_append_keeps_left` and
`argmin_option_append_takes_right` lift the respective non-empty append law
through `Some` with `cong`. The `list_append` of the first `Cons` becomes
the tail of the same `NonEmptyCons` produced by `nonempty_append`, so both
Option endpoints reduce to the sibling's `Some`-lifted endpoints. The single
strict-comparison premise and the left-on-tie choice are inherited from the
non-empty laws, without an additional selector helper.

`least_k_length` combines the public `take::length` and `sort::length`
proofs. `least_k_member` composes their membership proofs, while
`least_k_sorted` restricts the sorted list to its prefix. Stable-class sorting
and `take::filter_prefix` preserve the input order of every equal-cost class.
The cheaper-class law selects an entire class whenever a more costly result
has been selected, and separation bounds selected costs against excluded
ones. The zero and singleton laws agree with `argmin` on a nonempty input.
`least_k_prefix` is `sym` of the public `take::prefix` on the one sorted list,
with `leq_nat_add_left_bound` supplying k ≤ k + m. `least_k_saturated`
applies `take::saturated` to the sorted list, moving the input-length bound
through `length for sort` with `cong` and `trans`. `least_k_append_merge`
is `sort::take_append` instantiated at `cost_le`, using the checked total
and transitive natural-cost comparison. Private helpers carry the
head-order and Boolean comparisons; none decides candidate equality or adds an
assumption.

`least_k_map` lets a client select before mapping candidates, provided it
ranks the original candidates by `cost` composed with the map. This makes
the comparison on original candidates the same as the comparison on their
images. `sort::map` therefore carries the entire sorted order across the map,
including ties, and `take::map` carries the selected prefix. The proof joins
these equalities and reverses the result. The map need not be injective.

`least_k_shortlist` narrows the `k + m` shortlist to `k` without changing
which candidates survive, even at a tied cutoff. `least_k_sorted` supplies
sortedness of the shortlist; `sort::sorted_fixed` removes the second sort
under `take`, and `sym` of `least_k_prefix` identifies that prefix with the
result of selecting `k` from the original input. No extra premise is needed.

`least_k_sorted_input` gives the prefix directly when the original input
is already in cost order. `sort::sorted_fixed` removes the sort, and
`cong` carries that equality under `take`. This is the same step
`least_k_shortlist` uses on its shortlist. Without sortedness, selection
can put a cheaper later candidate ahead of the first one.

`argmin_map` and `argmax_map` use the same proof with different strict
comparisons. The private `select_from_map` inducts on the tail: the original
candidate under the composed cost and the mapped candidate give the same
comparison, so `choose_map` commutes mapping with that branch choice,
including ties. The private `select_map` uses `select_via_view`, the
`nonempty_map` list-view proof and `nonempty_to_list_shape` to transport
this list induction to `NonEmpty` without exposing its constructor.

`argmin_option_map` and `argmax_option_map` split on the original list. On
`Nil` both routes compute to `None`. On `Cons`, `map` and `nonempty_map`
compute the same mapped head and tail. The proof lifts the corresponding
non-empty law through `Some b` with `cong`.

`argmax_member` transports the shared private selection-membership proof to
the public list view. `argmax_greatest` inducts over the ordered tail and
eliminates truncated membership only into `IsTrue`, bounding every member's
cost by the selected cost. `argmax_no_costlier` uses the checked Nat-order
bridge. `argmax_head_on_tie` uses the greatest bound and the strict-order
bridge to keep the head, even when a tail candidate ties it. The singleton
and both strict-comparison branch laws fix the choice on every input.
`argmax_cost_order_invariant` uses the same public strict-order comparison
premise as its minimum counterpart, swapping the indices when passing it to
the private `costlier` comparison. The shared `select_from_cost_order`
induction and `choose_cost_order` transport each choice across the cost
transform for either selector. Equal original costs remain tied, including a
maximum tied away from the head; flattening distinct costs is excluded by the
premise.

`argmin_reversed_cost_argmax` compares two costs that reverse strict order
pointwise on candidates. The proof applies `select_from_order_agree` to the
same head and tail with two cost/comparison pairs. The helper inducts on the
tail, transports along the equality of the two tail winners, and uses the
premise to agree on whether to replace the head. Since `costlier` swaps
`lt_nat`'s arguments, the reversal premise fits without rewriting. Both
selectors keep the earlier candidate when the strict comparison is false,
so reversing the order does not reverse tie-breaking.

`argmax_append_keeps_left` and `argmax_append_takes_right` reuse the
shared `select_append_choice` with `costlier`, whose transitivity facts
`costlier_true_trans` and `costlier_false_trans` swap the arguments of the
`lt_nat` ones; the public premise compares the left maximum's cost against the
right's directly through `lt_nat`.

`argmax_option_cost_order_invariant` likewise closes the empty case by
reduction and lifts the maximum cost-order law through `Some` otherwise.
`argmax_option_nil` and `argmax_option_cons` reduce the maximum selector on
both list constructors. The existing private `option_member` assigns `Top`
to `None` and membership to `Some`. New private `option_greatest` similarly
assigns `Top` to `None` and a greatest-cost bound to `Some`. Selector-specific
base proofs use `argmax_member` and `argmax_greatest` for `Cons`; `J` carries
those proofs along the observed `Some` equality to the public corollaries.
`argmax_option_append_keeps_left` and `argmax_option_append_takes_right`
lift the corresponding maximum append laws through `Some` in the same way.
Their strict comparison is oriented from the left maximum to the right, so
an equal-cost tie retains the left part's selected candidate.

### Greatest-k

`greatest_k_length`, `greatest_k_member` and `greatest_k_sorted` compose
sort and prefix laws under `cost_ge`. `greatest_k_ties_earliest` uses
`sort::stable_class` and `take::filter_prefix` to keep a prefix of each
input class in its original order. The shared `sorted_prefix_class_complete`
proof makes a strictly costlier class complete in the selected prefix,
using `lt_excludes_reverse_leq` to derive its strict premise. Separation
then rules out any omitted costlier candidate by transporting membership
across the class equality. The `Nil` law computes directly. The `Cons`
law inducts over the tail and uses the shared one-element insertion
proof at the reversed comparison to identify the head with `argmax`.
As in `least_k_prefix`, `greatest_k_prefix` reverses `take::prefix` on a
single list sorted by `cost_ge`, with `leq_nat_add_left_bound` supplying
k ≤ k + m. `greatest_k_saturated` applies `take::saturated` to the list
sorted by `cost_ge`, moving the input-length bound through `sort::length`
with `cong` and `trans`.

## Design notes

`argmin_from` and `argmax_from` share a private `select_from` fold over the
ordered tail. The former compares challenger with incumbent; the latter's
`costlier` reverses those cost arguments. `choose` keeps the incumbent on a
false comparison, including ties. The shared membership proof depends only
on selection from the two candidates, not on cost direction. Membership is
propositionally truncated: it certifies that the chosen value was present but
is not an index or a Boolean equality on arbitrary candidate values. Neither
nonempty selector promises a complexity bound. The cost-order proof helpers
are private and parameterized by the existing strict comparison, so the
minimum and maximum laws share the induction without changing either
selector's tie behavior or the minimum law's public type. The append-split
helpers are shared the same way: one combination proof serves both selectors,
given the comparison's two transitivity facts. Each Option
selector handles an empty list by returning `None`, without another selection
algorithm. `least_k` reuses the checked stable `sort` and public `take`
instead of adding another prefix operation. Its order and class laws describe
which members survive without promising a complexity bound.
`greatest_k` reverses the comparator, not the input or the natural costs.
Stable insertion puts an earlier equal-cost candidate before a later one
under either comparator. The prefix and class proofs are shared without a
candidate equality test or a bound on the costs.

## References

- **Arg max — Wikipedia** — https://en.wikipedia.org/wiki/Arg_max —
  orientation on maximum-argument selection and ties among maximizers.
- **Ken optimization contract** — `spec/50-stdlib/72-optimization.md` —
  the nonempty selectors, stable prefixes, cost-order laws and proof boundaries.
- **Ken natural order** — `Data.Numeric.Nat.Order` — the canonical strict
  comparison and its checked non-strict bridges.

## Trust & derivation

**Public API:** `cost_le`, `least_k` and its fifteen declarations for fourteen
law families (`least_k_length`, `least_k_member`, `least_k_sorted`,
`least_k_ties_earliest`, `least_k_cheaper_class_selected`,
`least_k_separation`, `least_k_one_nil`, `least_k_one_cons`,
`least_k_cost_order_invariant`, `least_k_prefix`, `least_k_saturated`,
`least_k_append_merge`, `least_k_map`, `least_k_shortlist`,
`least_k_sorted_input`);
`argmin`, its seven §1.2 theorems,
`argmin_cost_order_invariant`, `argmin_append_keeps_left`,
`argmin_append_takes_right` and `argmin_map`; `argmin_option` and its eight
laws:
`argmin_option_nil`, `argmin_option_cons`, `argmin_option_member`,
`argmin_option_least`, `argmin_option_cost_order_invariant`,
`argmin_option_append_keeps_left`, `argmin_option_append_takes_right`
and `argmin_option_map`;
`argmax` and the seven §3.2 laws `argmax_member`,
`argmax_greatest`, `argmax_no_costlier`, `argmax_head_on_tie`,
`argmax_singleton`, `argmax_keeps_head` and `argmax_takes_tail`, plus
`argmax_cost_order_invariant`, `argmax_append_keeps_left`,
`argmax_append_takes_right` and `argmax_map`; and `argmax_option` with eight
laws:
`argmax_option_nil`, `argmax_option_cons`, `argmax_option_member`,
`argmax_option_greatest`, `argmax_option_cost_order_invariant`,
`argmax_option_append_keeps_left`, `argmax_option_append_takes_right`
and `argmax_option_map`; `cost_ge`, `greatest_k` and its eleven laws:
`greatest_k_length`, `greatest_k_member`, `greatest_k_sorted`,
`greatest_k_ties_earliest`, `greatest_k_costlier_class_selected`,
`greatest_k_separation`, `greatest_k_one_nil`, `greatest_k_one_cons`,
`greatest_k_cost_order_invariant`, `greatest_k_prefix` and
`greatest_k_saturated`.
Selection helpers, branch proofs, the shared membership induction,
`option_image` and the Option proof helpers are private. The carrier, list
view, membership predicate and Nat order retain their provider identities.

| Reader task | Section |
|---|---|
| Inspect the selector and public laws | [Definition](#definition) |
| Construct a valid input | [Using it](#using-it) |
| Review membership and optimality | [Laws & proofs](#laws--proofs) |
| Locate trust and dependencies | [Trust & derivation](#trust--derivation) |

**Derivation:** `NonEmpty` and its checked list-view equality are provided by
`Data.Collections.NonEmpty`; `list_elem` and its introduction lemmas by
`Data.Collections.Derived`, along with stable `sort`, `take`, filtering and
their checked public laws; the shared Boolean false-of-not-true lemma by
`Core.Classes.LawfulClasses`; `nonempty_append`, `nonempty_map` and their
list-view proofs by `Data.Collections.NonEmpty`; `cong`, `sym` and `trans` by
`Core.Logic.Transport`; `IsTrue` and `leq_nat` by
`Core.Classes.LawfulClasses`; `comp` by `Core.Function.Combinators`; and
`lt_nat` with its two attached bridges and `leq_nat_add_left_bound` by
`Data.Numeric.Nat.Order`; and `add` by `Data.Numeric.Nat.Arithmetic`. The
selectors add no axiom, primitive, postulate or opaque constant.
`trusted_base()` must stay unchanged relative to the provider closure;
this does not erase inherited assumptions.

**Validation:** The
[§4 least-k seed](../../../../conformance/stdlib/optimization/seed-least-k.md)
records accepted stable prefixes, eight public law instances and the two
false-result refusals specified by `spec/50-stdlib/72-optimization.md` §4.
The `cat_optimization_least_k` package test roots-loads the public laws and
closed sorted-prefix controls, checks exact trusted-base identities, and
distinguishes the wrong costlier and later-tie results. The
[§4.5 prefix seed][prefix-seed]
records the two-of-three prefix on a tied fixture, the generic take-composition
law, and the equal-list, last-two and violated-bound refusals. The
`cat_optimization_least_k_prefix` package test roots-loads both laws, checks
exact trusted-base identities, and isolates each refusal in its own theorem.
The [§4.6 saturation seed][saturation-seed] distinguishes full sorted input
from input order, at equal and greater bounds, and refuses a short bound. The
`cat_optimization_least_k_saturated` package test applies both open laws,
checks exact trusted-base identities and the sorted closed result, and rejects
input-order and short-bound claims on separate accepted prefixes. The
[§4.7 append-merge seed][append-merge-seed] distinguishes selection after
appending from taking the raw appended part results and checks stable ties.
The `cat_optimization_least_k_append_merge` package test checks the generic
sort law and its cost instance, exact trusted-base identities, the two
independent selection results, the left-tie result and the false take claim.
The [§4.8 map seed][map-seed] uses `reverse_three` to distinguish the
composed-cost result `[0]` from the uncomposed-cost result `[2]`. The
`cat_optimization_least_k_map` package test roots-loads the public law,
compares exact trusted-base identities, checks the accepted client, and
rejects the uncomposed-cost equality at its law application.
The [§4.10 shortlist seed][shortlist-seed] and its package test check the
open law and closed values, refusing both swapped nesting and a later tied
candidate at the cutoff; the test also compares exact trust identities.
The [§4.11 sorted-input seed][sorted-input-seed] pairs an open law
application with a stable tied prefix and two isolated refusals on
unsorted input. The `cat_optimization_least_k_sorted_input` package test
checks the law's citation, the controls and refusals, and exact
trusted-base identities.
The `cat_optimization_argmin_map` package test checks exact trusted-base
identities and clients that cite the two owned laws, including a `Some`
lift of `argmin_map`. On `[0, 1, 2]`, `reverse_three` reverses the costs:
the composed results are `0` for the minimum and `2` for the maximum, while
the uncomposed routes give `2` and `0` respectively. The package test
checks those results and rejects the uncomposed-cost law applications and
false result claims; it does not execute the conformance seeds.

The `cat_optimization_argmin_option_map` package test checks ownership and
exact trusted-base identities for both Option laws. It elaborates the open
clients and closed controls from the [Option map seed][option-map-seed],
rejects the isolated uncomposed-cost claim, and checks that `option_image`
cannot be imported. This is a package check, not an official conformance run.

The [§5 greatest-k seed][greatest-k-seed] records the open laws and four
closed prefixes, including the refused later tie at the two-item cutoff.
The `cat_optimization_greatest_k` package test applies the eight §5.1
laws and checks the closed prefixes and the isolated later-tie refusal.
The `cat_optimization_greatest_k_cost_order` package test applies the §5.3
law and rejects the equality that flattening the costs would require.
The [§5.4 greatest-k prefix seed][greatest-k-prefix-seed] and the
`cat_optimization_greatest_k_prefix` package test distinguish the narrower
prefix from both the whole wider shortlist and its last two candidates.
The [§5.5 greatest-k saturation seed][greatest-k-saturated-seed] and the
`cat_optimization_greatest_k_saturated` package test distinguish the full
stable descending sort from input order, a reversed ascending sort and
the result at a shorter bound.
All four package tests compare exact trusted identities after loading the
providers.

[greatest-k-seed]: ../../../../conformance/stdlib/optimization/seed-greatest-k.md
[greatest-k-prefix-seed]: ../../../../conformance/stdlib/optimization/seed-greatest-k-prefix.md
[greatest-k-saturated-seed]: ../../../../conformance/stdlib/optimization/seed-greatest-k-saturated.md
[option-map-seed]: ../../../../conformance/stdlib/optimization/seed-argmin-option-map.md
[append-merge-seed]: ../../../../conformance/stdlib/optimization/seed-least-k-append-merge.md
[map-seed]: ../../../../conformance/stdlib/optimization/seed-least-k-map.md
[shortlist-seed]: ../../../../conformance/stdlib/optimization/seed-least-k-shortlist.md
[sorted-input-seed]: ../../../../conformance/stdlib/optimization/seed-least-k-sorted-input.md
[prefix-seed]: ../../../../conformance/stdlib/optimization/seed-least-k-prefix.md
[saturation-seed]: ../../../../conformance/stdlib/optimization/seed-least-k-saturated.md

`conformance/stdlib/optimization/seed-argmin.md` names
independent singleton, strict-minimum and earliest-tie observations, law
instances and false-result refusals. Its scoped acceptance target checks the
client programs and the generic seven law types. The
[§1.5 cost-order seed](../../../../conformance/stdlib/optimization/seed-argmin-cost-order-invariance.md)
adds a four-label non-head earliest tie, an open strict-order proof,
and a flattened-cost false result on the same input. The
`cat_optimization_argmin_cost_order` package test root-loads the
checked public law, checks the whole accepted seed client and refuses
the isolated false claim. The
[§1.6 append-split seed](../../../../conformance/stdlib/optimization/seed-argmin-append-split.md)
exercises the tied-left and strictly-cheaper-right cases; its package-owned
test checks the complete accepted client and refuses the isolated later-tie
claim. The
[§3.6 append-split seed](../../../../conformance/stdlib/optimization/seed-argmax-append-split.md)
exercises the tied-left and strictly-costlier-right maximum cases; its
package-owned test checks the complete accepted client and refuses the
isolated later-tie claim. These are candidate-local checks, not official
conformance-runner execution, CI, publication, landing or landed trust.
`conformance/stdlib/optimization/seed-argmin-option.md` adds empty,
singleton and non-degenerate tie cases, instances of the four §1.4 Option laws,
and an isolated false `Some`-on-`Nil` refusal. The Option target root-loads
the public declarations, executes those cases and compares exact
trusted-base identities with the same provider closure.
`conformance/stdlib/optimization/seed-argmax.md` supplies an earliest-tied
maximum and a false later-tie result; its package test checks the full
positive client before refusing the false equality.
`conformance/stdlib/optimization/seed-argmax-option.md` supplies empty,
singleton and non-head earliest-tie cases, instances of the four §3.4 Option laws,
and five isolated false-result refusals. Its package test checks the full
positive client and then each refusal against a fresh accepted prefix. The
[§3.5 cost-order seed](../../../../conformance/stdlib/optimization/seed-argmax-cost-order-invariance.md)
adds four labelled costs with a non-head earliest tied maximum, an open
strict-order proof, both independently checked shifted/original selections,
and a constant-cost false equality. The package-owned §3.5 test root-loads the
checked generic law and the complete accepted seed before refusing the
isolated false claim. The
[Option cost-order seed](../../../../conformance/stdlib/optimization/seed-argmin-option-cost-order-invariance.md)
checks both public §1.7 and §3.7 laws on an earliest-tie list and `Nil`;
its `cat_optimization_argmin_option_cost_order` package test checks both
open laws and compares each isolated flattened-cost refusal with its
accepted `Proved` control. The
[Option append-split seed](../../../../conformance/stdlib/optimization/seed-argmin-option-append-split.md)
owns the closed §1.8 and §3.8 examples for both selectors. The package-owned
`cat_optimization_option_append_split` test checks the four generic public
laws, closed branch choices and fresh-prefix false-premise refusals; it does
not execute the separate conformance seed. These are candidate-local checks,
not official conformance-runner execution, CI, publication, landing or landed
trust.

The
[§3.10 reversed-cost seed](../../../../conformance/stdlib/optimization/seed-argmin-argmax-reversed-cost.md)
covers the open law, a non-head earliest tie, and a two-candidate refusal
when the costs do not reverse order. The
`cat_optimization_argmin_argmax_reversed_cost` package test uses its own
client, checks trust by identity, and checks the refusal alongside the two
different selections on that same pair.
