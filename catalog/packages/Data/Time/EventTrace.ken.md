# Finite event traces

Finite events with natural-number times support half-open windows, a
left-biased two-list merge, and a right-fold merge of multiple traces.
Checked laws cover ordering, count and length, membership, window/merge
distribution, window composition, commutation and nested absorption, and an
adjacent-window split. The split-length law holds on unordered traces, as do
merge membership and length.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A finite trace is an ordinary list of events, so callers can carry ordered
or unordered input without wrapping it in another type. Each event records
a given `Nat` timestamp and an arbitrary payload. Windowing filters the
existing trace; checked membership laws characterize which events remain.
Merging compares current heads and preserves each input's relative order.
`trace_merge_all` folds that merge from the right over a list of traces,
so equal-time events from earlier ordered traces precede those from later
ones. A batch of single-event traces is the special case that sorts the
original events. These operations never read a clock.

## 2. Definition

The public carrier and operations lead the checked source; `trace_merge_all`
follows `trace_merge` as a direct right fold, then `event_singleton` wraps
one event in a trace. The first five generic laws follow, then the two-trace
length law and their private recursive merge helpers and proof lemmas. The
window/merge distribution, three merge membership laws and merge associativity
lead their private lemmas later in the source. Window composition leads
commutation, then nested absorption, then the adjacent-window split and its
length law. The ordered, complete, and sound merge-all laws follow the
associativity helper family. The count and length laws follow them, then the
window-distribution law, then the append law.
The distinct-time commutation law follows the append law and leads its two
private recursion helpers and its private timestamp lemma.
The separated-merge law follows the right empty-merge unit and leads its
private head-comparison helper. The inverted-window law follows window
append; its private decision lemma and the five private split-length helpers
sit beside the split's bound lemmas.
The all-in-window identity follows it and reuses the existing private
`window_keep` and public list membership lemmas without a new helper.
The no-member window law follows the identity with the same membership
premise shape and an empty-list conclusion, without another helper.
The singleton insert and sort laws are followed by `trace_merge_ordered_sort`
and `trace_merge_all_ordered_sort`, then `trace_window_sort`,
`trace_sort_idempotent` and the ordered fixed point `trace_ordered_sort_fixed`
it applies. `trace_merge_sorted_sort` follows the fixed point, then
`trace_merge_all_sorted_sort`, before the private insert cons-case proof and
`trace_sort_append_sorted_suffix`. `event_shift` and `trace_shift` follow
`event_singleton` in the public operation block. The nine window-sort
helpers are followed by `trace_window_shift` and its two private helpers,
then `trace_shift_merge` and its four private helpers. The batch law
`trace_shift_merge_all` follows those helpers and closes the definition
fence.
Windowing includes the lower bound
but excludes the upper; a merge tie favors the left input without examining
payloads. Membership uses Ω-valued `list_elem`, so neither a payload equality
decision nor an ordering premise is needed.

```ken
import Core.Logic.Conjunction (And, and_intro, and_fst, and_snd)

import Core.Classes.LawfulClasses (IsTrue, and_true, bool_and, bool_or, leq_nat)

import Core.Logic.Transport (cong, sym, trans)

import Core.Logic.Or (Or, Inl, Inr)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (lt_nat, max, min, leq_nat_add_right_equiv)

import Data.Collections.Derived (is_sorted)

import Data.Collections.Derived
  (filter,
    insert,
    sort,
    length,
    map,
    list_append,
    count,
    list_elem,
    list_elem_head,
    list_elem_later,
    list_concat,
    list_elem_append_left,
    list_elem_append_right,
    list_elem_filter_sound,
    list_elem_filter_complete,
    starts_after,
    list_sorted_cons,
    list_sorted_tail,
    list_sorted_head,
    filter_sorted,
    filter_starts_after,
    count_left_first,
    count_right_first)

pub data Event (p : Type) : Type where {
  MkEvent : (time : Nat) → (payload : p) → Event p
}

export MkEvent

pub fn event_time (p : Type) (e : Event p) : Nat =
  match e {
    MkEvent t x ↦ t
  }

pub fn event_payload (p : Type) (e : Event p) : p =
  match e {
    MkEvent t x ↦ x
  }

pub fn event_before (p : Type) (e : Event p) (f : Event p) : Bool =
  leq_nat (event_time p e) (event_time p f)

pub fn time_ordered (p : Type) (tr : List (Event p)) : Prop =
  is_sorted (Event p) (event_before p) tr

pub fn event_in_window (p : Type) (lo : Nat) (hi : Nat) (e : Event p) : Bool =
  bool_and (leq_nat lo (event_time p e)) (lt_nat (event_time p e) hi)

pub fn trace_window (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p)) : List (Event p) =
  filter (Event p) (event_in_window p lo hi) tr

pub fn trace_merge (p : Type) (xs : List (Event p)) (ys : List (Event p)) : List (Event p) =
  match xs {
    Nil ↦ ys;
    Cons x xt ↦ trace_merge_into p x xt (trace_merge p xt) ys
  }

pub fn trace_merge_all (p : Type) (traces : List (List (Event p))) : List (Event p) =
  match traces {
    Nil ↦ Nil (Event p);
    Cons t rest ↦ trace_merge p t (trace_merge_all p rest)
  }

pub fn event_singleton (p : Type) (e : Event p) : List (Event p) =
  Cons (Event p) e (Nil (Event p))

pub fn event_shift (p : Type) (k : Nat) (e : Event p) : Event p =
  match e {
    MkEvent t x ↦ MkEvent p (add t k) x
  }

pub fn trace_shift (p : Type) (k : Nat) (tr : List (Event p)) : List (Event p) =
  map (Event p) (Event p) (event_shift p k) tr

pub theorem trace_window_ordered
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : time_ordered p tr → time_ordered p (trace_window p lo hi tr) =
  filter_sorted (Event p) (event_before p) (event_before_trans p) (event_in_window p lo hi) tr

pub theorem trace_window_member_sound
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p)) (e : Event p)
    : list_elem (Event p) e (trace_window p lo hi tr)
      → And
        (list_elem (Event p) e tr)
        (And
          (Equal Bool (leq_nat lo (event_time p e)) True)
          (Equal Bool (lt_nat (event_time p e) hi) True)) =
  λmember.
    let
      filtered_evidence =
        list_elem_filter_sound (Event p) (event_in_window p lo hi) e tr member;
      window_bounds : Equal Bool (event_in_window p lo hi e) True =
        and_snd
          (list_elem (Event p) e tr)
          (Equal Bool (event_in_window p lo hi e) True)
          filtered_evidence
    in
      and_intro
        (list_elem (Event p) e tr)
        (And
          (Equal Bool (leq_nat lo (event_time p e)) True)
          (Equal Bool (lt_nat (event_time p e) hi) True))
        (and_fst
          (list_elem (Event p) e tr)
          (Equal Bool (event_in_window p lo hi e) True)
          filtered_evidence)
        (and_intro
          (Equal Bool (leq_nat lo (event_time p e)) True)
          (Equal Bool (lt_nat (event_time p e) hi) True)
          ((proof left for bool_and)
            (leq_nat lo (event_time p e))
            (lt_nat (event_time p e) hi)
            window_bounds)
          ((proof right for bool_and)
            (leq_nat lo (event_time p e))
            (lt_nat (event_time p e) hi)
            window_bounds))

pub theorem trace_window_member_complete
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p)) (e : Event p)
    : list_elem (Event p) e tr
      → Equal Bool (leq_nat lo (event_time p e)) True
      → Equal Bool (lt_nat (event_time p e) hi) True
      → list_elem (Event p) e (trace_window p lo hi tr) =
  λmember.
    λabove.
      λbelow.
        list_elem_filter_complete
          (Event p)
          (event_in_window p lo hi)
          e
          tr
          member
          (and_true (leq_nat lo (event_time p e)) (lt_nat (event_time p e) hi) above below)

pub theorem trace_merge_ordered
      (p : Type) (xs : List (Event p))
    : (ys : List (Event p))
      → time_ordered p xs
      → time_ordered p ys
      → time_ordered p (trace_merge p xs ys) =
  match xs {
    Nil ↦ λys. λsx. λsy. sy;
    Cons x xt ↦
      λys.
        λsx.
          λsy.
            trace_merge_into_sorted
              p
              x
              xt
              (trace_merge p xt)
              (λzs.
                λsz.
                  trace_merge_ordered
                    p
                    xt
                    zs
                    (list_sorted_tail (Event p) (event_before p) x xt sx)
                    sz)
              (λzs.
                λhz.
                  trace_merge_starts_after
                    p
                    x
                    xt
                    zs
                    (list_sorted_head (Event p) (event_before p) x xt sx)
                    hz)
              ys
              sx
              sy
  }

pub theorem trace_merge_count
      (p : Type) (eqf : Event p → Event p → Bool) (q : Event p) (xs : List (Event p))
    : (ys : List (Event p))
      → Equal Nat
        (count (Event p) eqf q (trace_merge p xs ys))
        (add (count (Event p) eqf q xs) (count (Event p) eqf q ys)) =
  match xs {
    Nil ↦
      λys.
        sym
          Nat
          (add Zero (count (Event p) eqf q ys))
          (count (Event p) eqf q ys)
          ((proof zero_l for add) (count (Event p) eqf q ys));
    Cons x xt ↦
      λys.
        trace_merge_into_count
          p
          eqf
          q
          x
          xt
          (trace_merge p xt)
          (λzs. trace_merge_count p eqf q xt zs)
          ys
  }

pub theorem trace_merge_length
      (p : Type) (xs : List (Event p))
    : (ys : List (Event p))
      → Equal Nat
        (length (Event p) (trace_merge p xs ys))
        (add (length (Event p) xs) (length (Event p) ys)) =
  match xs {
    Nil ↦
      λys.
        sym
          Nat
          (add Zero (length (Event p) ys))
          (length (Event p) ys)
          ((proof zero_l for add) (length (Event p) ys));
    Cons x xt ↦
      λys.
        trace_merge_into_length p x xt (trace_merge p xt) (λzs. trace_merge_length p xt zs) ys
  }

pub theorem trace_window_window
      (p : Type) (lo1 : Nat) (hi1 : Nat) (lo2 : Nat) (hi2 : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p lo2 hi2 (trace_window p lo1 hi1 tr))
        (trace_window p (max lo1 lo2) (min hi1 hi2) tr) =
  window_filter_fuse
    (Event p)
    (event_in_window p lo1 hi1)
    (event_in_window p lo2 hi2)
    (event_in_window p (max lo1 lo2) (min hi1 hi2))
    (λe. event_in_window_inter p lo1 hi1 lo2 hi2 e)
    tr

pub theorem trace_window_commute
      (p : Type) (lo1 : Nat) (hi1 : Nat) (lo2 : Nat) (hi2 : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p lo2 hi2 (trace_window p lo1 hi1 tr))
        (trace_window p lo1 hi1 (trace_window p lo2 hi2 tr)) =
  trans
    (List (Event p))
    (trace_window p lo2 hi2 (trace_window p lo1 hi1 tr))
    (trace_window p (max lo1 lo2) (min hi1 hi2) tr)
    (trace_window p lo1 hi1 (trace_window p lo2 hi2 tr))
    (trace_window_window p lo1 hi1 lo2 hi2 tr)
    (trans
      (List (Event p))
      (trace_window p (max lo1 lo2) (min hi1 hi2) tr)
      (trace_window p (max lo2 lo1) (min hi2 hi1) tr)
      (trace_window p lo1 hi1 (trace_window p lo2 hi2 tr))
      (trans
        (List (Event p))
        (trace_window p (max lo1 lo2) (min hi1 hi2) tr)
        (trace_window p (max lo2 lo1) (min hi1 hi2) tr)
        (trace_window p (max lo2 lo1) (min hi2 hi1) tr)
        (cong
          Nat
          (List (Event p))
          (max lo1 lo2)
          (max lo2 lo1)
          (λlo. trace_window p lo (min hi1 hi2) tr)
          ((proof comm for max) lo1 lo2))
        (cong
          Nat
          (List (Event p))
          (min hi1 hi2)
          (min hi2 hi1)
          (λhi. trace_window p (max lo2 lo1) hi tr)
          ((proof comm for min) hi1 hi2)))
      (sym
        (List (Event p))
        (trace_window p lo1 hi1 (trace_window p lo2 hi2 tr))
        (trace_window p (max lo2 lo1) (min hi2 hi1) tr)
        (trace_window_window p lo2 hi2 lo1 hi1 tr)))

pub theorem trace_window_nested_absorb
      (p : Type) (lo1 : Nat) (hi1 : Nat) (lo2 : Nat) (hi2 : Nat) (tr : List (Event p))
    : Equal Bool (leq_nat lo2 lo1) True
      → Equal Bool (leq_nat hi1 hi2) True
      → Equal
        (List (Event p))
        (trace_window p lo2 hi2 (trace_window p lo1 hi1 tr))
        (trace_window p lo1 hi1 tr) =
  λlo_nested.
    λhi_nested.
      trans
        (List (Event p))
        (trace_window p lo2 hi2 (trace_window p lo1 hi1 tr))
        (trace_window p (max lo1 lo2) (min hi1 hi2) tr)
        (trace_window p lo1 hi1 tr)
        (trace_window_window p lo1 hi1 lo2 hi2 tr)
        (trans
          (List (Event p))
          (trace_window p (max lo1 lo2) (min hi1 hi2) tr)
          (trace_window p lo1 (min hi1 hi2) tr)
          (trace_window p lo1 hi1 tr)
          (cong
            Nat
            (List (Event p))
            (max lo1 lo2)
            lo1
            (λlo. trace_window p lo (min hi1 hi2) tr)
            ((proof antisym for leq_nat)
              (max lo1 lo2)
              lo1
              ((proof least for max) lo1 lo1 lo2 ((proof refl for leq_nat) lo1) lo_nested)
              ((proof left_leq for max) lo1 lo2)))
          (cong
            Nat
            (List (Event p))
            (min hi1 hi2)
            hi1
            (λhi. trace_window p lo1 hi tr)
            ((proof antisym for leq_nat)
              (min hi1 hi2)
              hi1
              ((proof leq_left for min) hi1 hi2)
              ((proof greatest for min) hi1 hi1 hi2 ((proof refl for leq_nat) hi1) hi_nested))))

pub theorem trace_window_split
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (tr : List (Event p))
    : time_ordered p tr
      → Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid hi) True
      → Equal
        (List (Event p))
        (trace_window p lo hi tr)
        (list_append (Event p) (trace_window p lo mid tr) (trace_window p mid hi tr)) =
  match tr {
    Nil ↦ λordered. λlo_mid. λmid_hi. Proved;
    Cons h t ↦
      λordered.
        λlo_mid.
          λmid_hi.
            trace_window_split_cons
              p
              lo
              mid
              hi
              h
              t
              ordered
              lo_mid
              mid_hi
              (trace_window_split
                p
                lo
                mid
                hi
                t
                (list_sorted_tail (Event p) (event_before p) h t ordered)
                lo_mid
                mid_hi)
              (lt_nat (event_time p h) mid)
              Refl
  }

pub theorem trace_window_split_length
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (tr : List (Event p))
    : Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid hi) True
      → Equal Nat
        (length (Event p) (trace_window p lo hi tr))
        (add
          (length (Event p) (trace_window p lo mid tr))
          (length (Event p) (trace_window p mid hi tr))) =
  match tr {
    Nil ↦ λlo_mid. λmid_hi. Proved;
    Cons h t ↦
      λlo_mid.
        λmid_hi.
          trace_window_split_length_cons
            p
            lo
            mid
            hi
            h
            t
            lo_mid
            mid_hi
            (trace_window_split_length p lo mid hi t lo_mid mid_hi)
            (lt_nat (event_time p h) mid)
            Refl
  }

pub theorem trace_window_append
      (p : Type) (lo : Nat) (hi : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p lo hi (list_append (Event p) xs ys))
        (list_append (Event p) (trace_window p lo hi xs) (trace_window p lo hi ys)) =
  (proof append for filter) (Event p) (event_in_window p lo hi) xs ys

pub theorem trace_window_inverted_empty
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : Equal Bool (leq_nat hi lo) True
      → Equal (List (Event p)) (trace_window p lo hi tr) (Nil (Event p)) =
  match tr {
    Nil ↦ λhi_lo. Proved;
    Cons h t ↦
      λhi_lo.
        trans
          (List (Event p))
          (trace_window p lo hi (Cons (Event p) h t))
          (trace_window p lo hi t)
          (Nil (Event p))
          (cong
            Bool
            (List (Event p))
            (event_in_window p lo hi h)
            False
            (λd. window_keep (Event p) h (trace_window p lo hi t) d)
            (event_in_window_inverted p lo hi h (leq_nat lo (event_time p h)) hi_lo Refl))
          (trace_window_inverted_empty p lo hi t hi_lo)
  }

pub theorem trace_window_all_identity
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : ((e : Event p) → list_elem (Event p) e tr → Equal Bool (event_in_window p lo hi e) True)
      → Equal (List (Event p)) (trace_window p lo hi tr) tr =
  match tr {
    Nil ↦ λall. Proved;
    Cons h t ↦
      λall.
        trans
          (List (Event p))
          (trace_window p lo hi (Cons (Event p) h t))
          (Cons (Event p) h (trace_window p lo hi t))
          (Cons (Event p) h t)
          (cong
            Bool
            (List (Event p))
            (event_in_window p lo hi h)
            True
            (λd. window_keep (Event p) h (trace_window p lo hi t) d)
            (all h (list_elem_head (Event p) h t)))
          (cong
            (List (Event p))
            (List (Event p))
            (trace_window p lo hi t)
            t
            (λrest. Cons (Event p) h rest)
            (trace_window_all_identity
              p
              lo
              hi
              t
              (λe. λlater. all e (list_elem_later (Event p) e h t later))))
  }

pub theorem trace_window_none_empty
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : ((e : Event p) → list_elem (Event p) e tr → Equal Bool (event_in_window p lo hi e) False)
      → Equal (List (Event p)) (trace_window p lo hi tr) (Nil (Event p)) =
  match tr {
    Nil ↦ λnone. Proved;
    Cons h t ↦
      λnone.
        trans
          (List (Event p))
          (trace_window p lo hi (Cons (Event p) h t))
          (trace_window p lo hi t)
          (Nil (Event p))
          (cong
            Bool
            (List (Event p))
            (event_in_window p lo hi h)
            False
            (λd. window_keep (Event p) h (trace_window p lo hi t) d)
            (none h (list_elem_head (Event p) h t)))
          (trace_window_none_empty
            p
            lo
            hi
            t
            (λe. λlater. none e (list_elem_later (Event p) e h t later)))
  }

pub theorem trace_window_length_bound
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : IsTrue (leq_nat (length (Event p) (trace_window p lo hi tr)) (length (Event p) tr)) =
  (proof length for filter) (Event p) (event_in_window p lo hi) tr

pub theorem trace_merge_nil_left
      (p : Type) (ys : List (Event p))
    : Equal (List (Event p)) (trace_merge p (Nil (Event p)) ys) ys =
  Refl

fn trace_merge_into
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (ys : List (Event p))
    : List (Event p) =
  match ys {
    Nil ↦ Cons (Event p) x xt;
    Cons y yt ↦
      match event_before p x y {
        True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
        False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
      }
  }

theorem event_before_trans
      (p : Type) (e : Event p) (f : Event p) (g : Event p)
    : Equal Bool (event_before p e f) True
      → Equal Bool (event_before p f g) True
      → Equal Bool (event_before p e g) True =
  (proof trans for leq_nat) (event_time p e) (event_time p f) (event_time p g)

theorem event_before_flip
      (p : Type)
      (e : Event p)
      (f : Event p)
      (left_false : Equal Bool (event_before p e f) False)
    : Equal Bool (event_before p f e) True =
  trans
    Bool
    (event_before p f e)
    (bool_or (event_before p e f) (event_before p f e))
    True
    (sym
      Bool
      (bool_or (event_before p e f) (event_before p f e))
      (event_before p f e)
      (cong
        Bool
        Bool
        (event_before p e f)
        False
        (λdecision. bool_or decision (event_before p f e))
        left_false))
    ((proof total for leq_nat) (event_time p e) (event_time p f))

theorem trace_merge_into_starts_after_cons
      (p : Type)
      (h : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (y : Event p)
      (yt : List (Event p))
      (hx : Equal Bool (event_before p h x) True)
      (hy : Equal Bool (event_before p h y) True)
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → starts_after
        (Event p)
        (event_before p)
        h
        (trace_merge_into p x xt rest (Cons (Event p) y yt)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            starts_after
              (Event p)
              (event_before p)
              h
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          hx
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            starts_after
              (Event p)
              (event_before p)
              h
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          hy
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_merge_into_starts_after
      (p : Type)
      (h : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (ys : List (Event p))
    : Equal Bool (event_before p h x) True
      → starts_after (Event p) (event_before p) h ys
      → starts_after (Event p) (event_before p) h (trace_merge_into p x xt rest ys) =
  match ys {
    Nil ↦ λhx. λhys. hx;
    Cons y yt ↦
      λhx.
        λhys.
          trace_merge_into_starts_after_cons p h x xt rest y yt hx hys (event_before p x y) Refl
  }

theorem trace_merge_starts_after
      (p : Type) (h : Event p) (xs : List (Event p)) (ys : List (Event p))
    : starts_after (Event p) (event_before p) h xs
      → starts_after (Event p) (event_before p) h ys
      → starts_after (Event p) (event_before p) h (trace_merge p xs ys) =
  match xs {
    Nil ↦ λhxs. λhys. hys;
    Cons x xt ↦ λhxs. λhys. trace_merge_into_starts_after p h x xt (trace_merge p xt) ys hxs hys
  }

theorem trace_merge_into_sorted_cons
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_sorted : (zs : List (Event p)) → time_ordered p zs → time_ordered p (rest zs))
      (rest_after : (zs : List (Event p))
        → starts_after
        (Event p)
        (event_before p)
        x
        zs
        → starts_after
        (Event p)
        (event_before p)
        x
        (rest zs))
      (y : Event p)
      (yt : List (Event p))
      (sorted_ys : time_ordered p (Cons (Event p) y yt))
      (ih : time_ordered p (trace_merge_into p x xt rest yt))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → time_ordered p (trace_merge_into p x xt rest (Cons (Event p) y yt)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            is_sorted
              (Event p)
              (event_before p)
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          (list_sorted_cons
            (Event p)
            (event_before p)
            x
            (rest (Cons (Event p) y yt))
            (rest_sorted (Cons (Event p) y yt) sorted_ys)
            (rest_after (Cons (Event p) y yt) comparison))
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            is_sorted
              (Event p)
              (event_before p)
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          (list_sorted_cons
            (Event p)
            (event_before p)
            y
            (trace_merge_into p x xt rest yt)
            ih
            (trace_merge_into_starts_after
              p
              y
              x
              xt
              rest
              yt
              (event_before_flip p x y comparison)
              (list_sorted_head (Event p) (event_before p) y yt sorted_ys)))
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_merge_into_sorted
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_sorted : (zs : List (Event p)) → time_ordered p zs → time_ordered p (rest zs))
      (rest_after : (zs : List (Event p))
        → starts_after
        (Event p)
        (event_before p)
        x
        zs
        → starts_after
        (Event p)
        (event_before p)
        x
        (rest zs))
      (ys : List (Event p))
    : time_ordered p (Cons (Event p) x xt)
      → time_ordered p ys
      → time_ordered p (trace_merge_into p x xt rest ys) =
  match ys {
    Nil ↦ λsorted_xs. λsorted_ys. sorted_xs;
    Cons y yt ↦
      λsorted_xs.
        λsorted_ys.
          trace_merge_into_sorted_cons
            p
            x
            xt
            rest
            rest_sorted
            rest_after
            y
            yt
            sorted_ys
            (trace_merge_into_sorted
              p
              x
              xt
              rest
              rest_sorted
              rest_after
              yt
              sorted_xs
              (list_sorted_tail (Event p) (event_before p) y yt sorted_ys))
            (event_before p x y)
            Refl
  }

theorem trace_merge_into_count_cons
      (p : Type)
      (eqf : Event p → Event p → Bool)
      (q : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_count : (zs : List (Event p))
        → Equal
        Nat
        (count (Event p) eqf q (rest zs))
        (add (count (Event p) eqf q xt) (count (Event p) eqf q zs)))
      (y : Event p)
      (yt : List (Event p))
      (ih : Equal
        Nat
        (count (Event p) eqf q (trace_merge_into p x xt rest yt))
        (add (count (Event p) eqf q (Cons (Event p) x xt)) (count (Event p) eqf q yt)))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → Equal Nat
        (count (Event p) eqf q (trace_merge_into p x xt rest (Cons (Event p) y yt)))
        (add
          (count (Event p) eqf q (Cons (Event p) x xt))
          (count (Event p) eqf q (Cons (Event p) y yt))) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              Nat
              (count
                (Event p)
                eqf
                q
                (match choice {
                  True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                  False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
                }))
              (add
                (count (Event p) eqf q (Cons (Event p) x xt))
                (count (Event p) eqf q (Cons (Event p) y yt))))
          (count_left_first
            (Event p)
            eqf
            q
            x
            xt
            (rest (Cons (Event p) y yt))
            (Cons (Event p) y yt)
            (rest_count (Cons (Event p) y yt)))
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              Nat
              (count
                (Event p)
                eqf
                q
                (match choice {
                  True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                  False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
                }))
              (add
                (count (Event p) eqf q (Cons (Event p) x xt))
                (count (Event p) eqf q (Cons (Event p) y yt))))
          (count_right_first
            (Event p)
            eqf
            q
            (count (Event p) eqf q (Cons (Event p) x xt))
            y
            yt
            (trace_merge_into p x xt rest yt)
            ih)
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_merge_into_count
      (p : Type)
      (eqf : Event p → Event p → Bool)
      (q : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_count : (zs : List (Event p))
        → Equal
        Nat
        (count (Event p) eqf q (rest zs))
        (add (count (Event p) eqf q xt) (count (Event p) eqf q zs)))
      (ys : List (Event p))
    : Equal Nat
        (count (Event p) eqf q (trace_merge_into p x xt rest ys))
        (add (count (Event p) eqf q (Cons (Event p) x xt)) (count (Event p) eqf q ys)) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      trace_merge_into_count_cons
        p
        eqf
        q
        x
        xt
        rest
        rest_count
        y
        yt
        (trace_merge_into_count p eqf q x xt rest rest_count yt)
        (event_before p x y)
        Refl
  }

theorem trace_merge_into_length_cons
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_length : (zs : List (Event p))
        → Equal
        Nat
        (length (Event p) (rest zs))
        (add (length (Event p) xt) (length (Event p) zs)))
      (y : Event p)
      (yt : List (Event p))
      (ih : Equal
        Nat
        (length (Event p) (trace_merge_into p x xt rest yt))
        (add (length (Event p) (Cons (Event p) x xt)) (length (Event p) yt)))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → Equal Nat
        (length (Event p) (trace_merge_into p x xt rest (Cons (Event p) y yt)))
        (add
          (length (Event p) (Cons (Event p) x xt))
          (length (Event p) (Cons (Event p) y yt))) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              Nat
              (length
                (Event p)
                (match choice {
                  True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                  False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
                }))
              (add
                (length (Event p) (Cons (Event p) x xt))
                (length (Event p) (Cons (Event p) y yt))))
          (cong
            Nat
            Nat
            (length (Event p) (rest (Cons (Event p) y yt)))
            (add (length (Event p) (Cons (Event p) x xt)) (length (Event p) yt))
            Suc
            (trans
              Nat
              (length (Event p) (rest (Cons (Event p) y yt)))
              (add (length (Event p) xt) (length (Event p) (Cons (Event p) y yt)))
              (add (length (Event p) (Cons (Event p) x xt)) (length (Event p) yt))
              (rest_length (Cons (Event p) y yt))
              (sym
                Nat
                (add (Suc (length (Event p) xt)) (length (Event p) yt))
                (Suc (add (length (Event p) xt) (length (Event p) yt)))
                ((proof suc_l for add) (length (Event p) xt) (length (Event p) yt)))))
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              Nat
              (length
                (Event p)
                (match choice {
                  True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                  False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
                }))
              (add
                (length (Event p) (Cons (Event p) x xt))
                (length (Event p) (Cons (Event p) y yt))))
          (cong
            Nat
            Nat
            (length (Event p) (trace_merge_into p x xt rest yt))
            (add (length (Event p) (Cons (Event p) x xt)) (length (Event p) yt))
            Suc
            ih)
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_merge_into_length
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_length : (zs : List (Event p))
        → Equal
        Nat
        (length (Event p) (rest zs))
        (add (length (Event p) xt) (length (Event p) zs)))
      (ys : List (Event p))
    : Equal Nat
        (length (Event p) (trace_merge_into p x xt rest ys))
        (add (length (Event p) (Cons (Event p) x xt)) (length (Event p) ys)) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      trace_merge_into_length_cons
        p
        x
        xt
        rest
        rest_length
        y
        yt
        (trace_merge_into_length p x xt rest rest_length yt)
        (event_before p x y)
        Refl
  }

pub theorem trace_window_merge
      (p : Type) (lo : Nat) (hi : Nat) (xs : List (Event p))
    : (ys : List (Event p))
      → time_ordered p xs
      → time_ordered p ys
      → Equal
        (List (Event p))
        (trace_window p lo hi (trace_merge p xs ys))
        (trace_merge p (trace_window p lo hi xs) (trace_window p lo hi ys)) =
  match xs {
    Nil ↦ λys. λsx. λsy. Refl;
    Cons x xt ↦
      λys.
        λsx.
          λsy.
            trace_window_merge_into
              p
              lo
              hi
              x
              xt
              (λzs.
                λsz.
                  trace_window_merge
                    p
                    lo
                    hi
                    xt
                    zs
                    (list_sorted_tail (Event p) (event_before p) x xt sx)
                    sz)
              ys
              sx
              sy
  }

theorem trace_window_merge_into
      (p : Type)
      (lo : Nat)
      (hi : Nat)
      (x : Event p)
      (xt : List (Event p))
      (ih : (zs : List (Event p))
        → time_ordered
        p
        zs
        → Equal
        (List (Event p))
        (trace_window p lo hi (trace_merge p xt zs))
        (trace_merge p (trace_window p lo hi xt) (trace_window p lo hi zs)))
      (ys : List (Event p))
    : time_ordered p (Cons (Event p) x xt)
      → time_ordered p ys
      → Equal
        (List (Event p))
        (trace_window p lo hi (trace_merge_into p x xt (trace_merge p xt) ys))
        (trace_merge p (trace_window p lo hi (Cons (Event p) x xt)) (trace_window p lo hi ys)) =
  match ys {
    Nil ↦
      λsx.
        λsy.
          sym
            (List (Event p))
            (trace_merge p (trace_window p lo hi (Cons (Event p) x xt)) (Nil (Event p)))
            (trace_window p lo hi (Cons (Event p) x xt))
            (trace_merge_nil_right p (trace_window p lo hi (Cons (Event p) x xt)));
    Cons y yt ↦
      λsx.
        λsy.
          trace_window_merge_into_cons
            p
            lo
            hi
            x
            xt
            ih
            y
            yt
            sx
            sy
            (trace_window_merge_into
              p
              lo
              hi
              x
              xt
              ih
              yt
              sx
              (list_sorted_tail (Event p) (event_before p) y yt sy))
            (event_before p x y)
            Refl
  }

theorem trace_window_merge_into_cons
      (p : Type)
      (lo : Nat)
      (hi : Nat)
      (x : Event p)
      (xt : List (Event p))
      (ih : (zs : List (Event p))
        → time_ordered
        p
        zs
        → Equal
        (List (Event p))
        (trace_window p lo hi (trace_merge p xt zs))
        (trace_merge p (trace_window p lo hi xt) (trace_window p lo hi zs)))
      (y : Event p)
      (yt : List (Event p))
      (sx : time_ordered p (Cons (Event p) x xt))
      (sy : time_ordered p (Cons (Event p) y yt))
      (inner : Equal
        (List (Event p))
        (trace_window p lo hi (trace_merge_into p x xt (trace_merge p xt) yt))
        (trace_merge p (trace_window p lo hi (Cons (Event p) x xt)) (trace_window p lo hi yt)))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → Equal
        (List (Event p))
        (trace_window
          p
          lo
          hi
          (trace_merge_into p x xt (trace_merge p xt) (Cons (Event p) y yt)))
        (trace_merge
          p
          (trace_window p lo hi (Cons (Event p) x xt))
          (trace_window p lo hi (Cons (Event p) y yt))) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (trace_window
                p
                lo
                hi
                (match choice {
                  True ↦ Cons (Event p) x (trace_merge p xt (Cons (Event p) y yt));
                  False ↦ Cons (Event p) y (trace_merge_into p x xt (trace_merge p xt) yt)
                }))
              (trace_merge
                p
                (trace_window p lo hi (Cons (Event p) x xt))
                (trace_window p lo hi (Cons (Event p) y yt))))
          (trace_window_merge_left_head
            p
            lo
            hi
            x
            xt
            (trace_merge p xt (Cons (Event p) y yt))
            (trace_window p lo hi (Cons (Event p) y yt))
            (ih (Cons (Event p) y yt) sy)
            (filter_starts_after
              (Event p)
              (event_before p)
              (event_before_trans p)
              (event_in_window p lo hi)
              x
              (Cons (Event p) y yt)
              (list_sorted_cons
                (Event p)
                (event_before p)
                x
                (Cons (Event p) y yt)
                sy
                comparison))
            (event_in_window p lo hi x)
            Refl)
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (trace_window
                p
                lo
                hi
                (match choice {
                  True ↦ Cons (Event p) x (trace_merge p xt (Cons (Event p) y yt));
                  False ↦ Cons (Event p) y (trace_merge_into p x xt (trace_merge p xt) yt)
                }))
              (trace_merge
                p
                (trace_window p lo hi (Cons (Event p) x xt))
                (trace_window p lo hi (Cons (Event p) y yt))))
          (trace_window_merge_right_head
            p
            lo
            hi
            y
            (trace_merge_into p x xt (trace_merge p xt) yt)
            yt
            (trace_window p lo hi (Cons (Event p) x xt))
            inner
            (trace_window_head_after p lo hi x xt y sx comparison)
            (event_in_window p lo hi y)
            Refl)
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_window_merge_left_head
      (p : Type)
      (lo : Nat)
      (hi : Nat)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p))
      (zs : List (Event p))
      (ih : Equal
        (List (Event p))
        (trace_window p lo hi rest)
        (trace_merge p (trace_window p lo hi xt) zs))
      (after : starts_after (Event p) (event_before p) x zs)
      (decision : Bool)
    : Equal Bool (event_in_window p lo hi x) decision
      → Equal
        (List (Event p))
        (trace_window p lo hi (Cons (Event p) x rest))
        (trace_merge p (trace_window p lo hi (Cons (Event p) x xt)) zs) =
  match decision {
    True ↦
      λkept.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) x (trace_window p lo hi rest);
                False ↦ trace_window p lo hi rest
              })
              (trace_merge
                p
                (match choice {
                  True ↦ Cons (Event p) x (trace_window p lo hi xt);
                  False ↦ trace_window p lo hi xt
                })
                zs))
          (trans
            (List (Event p))
            (Cons (Event p) x (trace_window p lo hi rest))
            (Cons (Event p) x (trace_merge p (trace_window p lo hi xt) zs))
            (trace_merge p (Cons (Event p) x (trace_window p lo hi xt)) zs)
            (cong
              (List (Event p))
              (List (Event p))
              (trace_window p lo hi rest)
              (trace_merge p (trace_window p lo hi xt) zs)
              (λtail. Cons (Event p) x tail)
              ih)
            (sym
              (List (Event p))
              (trace_merge p (Cons (Event p) x (trace_window p lo hi xt)) zs)
              (Cons (Event p) x (trace_merge p (trace_window p lo hi xt) zs))
              (trace_merge_cons_left p x (trace_window p lo hi xt) zs after)))
          (sym Bool (event_in_window p lo hi x) True kept);
    False ↦
      λdropped.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) x (trace_window p lo hi rest);
                False ↦ trace_window p lo hi rest
              })
              (trace_merge
                p
                (match choice {
                  True ↦ Cons (Event p) x (trace_window p lo hi xt);
                  False ↦ trace_window p lo hi xt
                })
                zs))
          ih
          (sym Bool (event_in_window p lo hi x) False dropped)
  }

theorem trace_window_merge_right_head
      (p : Type)
      (lo : Nat)
      (hi : Nat)
      (y : Event p)
      (rest : List (Event p))
      (yt : List (Event p))
      (ws : List (Event p))
      (ih : Equal
        (List (Event p))
        (trace_window p lo hi rest)
        (trace_merge p ws (trace_window p lo hi yt)))
      (after : trace_head_after p y ws)
      (decision : Bool)
    : Equal Bool (event_in_window p lo hi y) decision
      → Equal
        (List (Event p))
        (trace_window p lo hi (Cons (Event p) y rest))
        (trace_merge p ws (trace_window p lo hi (Cons (Event p) y yt))) =
  match decision {
    True ↦
      λkept.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) y (trace_window p lo hi rest);
                False ↦ trace_window p lo hi rest
              })
              (trace_merge
                p
                ws
                (match choice {
                  True ↦ Cons (Event p) y (trace_window p lo hi yt);
                  False ↦ trace_window p lo hi yt
                })))
          (trans
            (List (Event p))
            (Cons (Event p) y (trace_window p lo hi rest))
            (Cons (Event p) y (trace_merge p ws (trace_window p lo hi yt)))
            (trace_merge p ws (Cons (Event p) y (trace_window p lo hi yt)))
            (cong
              (List (Event p))
              (List (Event p))
              (trace_window p lo hi rest)
              (trace_merge p ws (trace_window p lo hi yt))
              (λtail. Cons (Event p) y tail)
              ih)
            (sym
              (List (Event p))
              (trace_merge p ws (Cons (Event p) y (trace_window p lo hi yt)))
              (Cons (Event p) y (trace_merge p ws (trace_window p lo hi yt)))
              (trace_merge_cons_right p ws y (trace_window p lo hi yt) after)))
          (sym Bool (event_in_window p lo hi y) True kept);
    False ↦
      λdropped.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) y (trace_window p lo hi rest);
                False ↦ trace_window p lo hi rest
              })
              (trace_merge
                p
                ws
                (match choice {
                  True ↦ Cons (Event p) y (trace_window p lo hi yt);
                  False ↦ trace_window p lo hi yt
                })))
          ih
          (sym Bool (event_in_window p lo hi y) False dropped)
  }

fn trace_head_after (p : Type) (y : Event p) (zs : List (Event p)) : Prop =
  match zs {
    Nil ↦ Top;
    Cons z zt ↦ Equal Bool (event_before p z y) False
  }

pub theorem trace_merge_nil_right
      (p : Type) (xs : List (Event p))
    : Equal (List (Event p)) (trace_merge p xs (Nil (Event p))) xs =
  match xs {
    Nil ↦ Proved;
    Cons x xt ↦ Refl
  }

pub theorem trace_merge_separated
      (p : Type) (xs : List (Event p)) (ys : List (Event p))
    : ((x : Event p)
        → list_elem
        (Event p)
        x
        xs
        → (y : Event p)
        → list_elem
        (Event p)
        y
        ys
        → Equal
        Bool
        (event_before p x y)
        True)
      → Equal (List (Event p)) (trace_merge p xs ys) (list_append (Event p) xs ys) =
  match xs {
    Nil ↦ λseparated. Refl;
    Cons x xt ↦
      λseparated.
        trans
          (List (Event p))
          (trace_merge p (Cons (Event p) x xt) ys)
          (Cons (Event p) x (trace_merge p xt ys))
          (Cons (Event p) x (list_append (Event p) xt ys))
          (trace_merge_cons_left
            p
            x
            xt
            ys
            (trace_separated_starts_after
              p
              x
              (Cons (Event p) x xt)
              ys
              (list_elem_head (Event p) x xt)
              separated))
          (cong
            (List (Event p))
            (List (Event p))
            (trace_merge p xt ys)
            (list_append (Event p) xt ys)
            (λtail. Cons (Event p) x tail)
            (trace_merge_separated
              p
              xt
              ys
              (λa. λmember. separated a (list_elem_later (Event p) a x xt member))))
  }

theorem trace_separated_starts_after
      (p : Type) (x : Event p) (xs : List (Event p)) (ys : List (Event p))
    : list_elem (Event p) x xs
      → ((a : Event p)
          → list_elem
          (Event p)
          a
          xs
          → (b : Event p)
          → list_elem
          (Event p)
          b
          ys
          → Equal
          Bool
          (event_before p a b)
          True)
      → starts_after (Event p) (event_before p) x ys =
  match ys {
    Nil ↦ λmember. λseparated. Proved;
    Cons y yt ↦ λmember. λseparated. separated x member y (list_elem_head (Event p) y yt)
  }

theorem trace_merge_cons_left
      (p : Type) (x : Event p) (a : List (Event p)) (zs : List (Event p))
    : starts_after (Event p) (event_before p) x zs
      → Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x a) zs)
        (Cons (Event p) x (trace_merge p a zs)) =
  match zs {
    Nil ↦
      λafter.
        cong
          (List (Event p))
          (List (Event p))
          a
          (trace_merge p a (Nil (Event p)))
          (λtail. Cons (Event p) x tail)
          (sym
            (List (Event p))
            (trace_merge p a (Nil (Event p)))
            a
            (trace_merge_nil_right p a));
    Cons z zt ↦
      λafter.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) x (trace_merge p a (Cons (Event p) z zt));
                False ↦ Cons (Event p) z (trace_merge_into p x a (trace_merge p a) zt)
              })
              (Cons (Event p) x (trace_merge p a (Cons (Event p) z zt))))
          (sym
            (List (Event p))
            (Cons (Event p) x (trace_merge p a (Cons (Event p) z zt)))
            (Cons (Event p) x (trace_merge p a (Cons (Event p) z zt)))
            Refl)
          (sym Bool (event_before p x z) True after)
  }

theorem trace_merge_cons_right
      (p : Type) (zs : List (Event p)) (y : Event p) (b : List (Event p))
    : trace_head_after p y zs
      → Equal
        (List (Event p))
        (trace_merge p zs (Cons (Event p) y b))
        (Cons (Event p) y (trace_merge p zs b)) =
  match zs {
    Nil ↦ λafter. Refl;
    Cons z zt ↦
      λafter.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) z (trace_merge p zt (Cons (Event p) y b));
                False ↦ Cons (Event p) y (trace_merge_into p z zt (trace_merge p zt) b)
              })
              (Cons (Event p) y (trace_merge_into p z zt (trace_merge p zt) b)))
          (sym
            (List (Event p))
            (Cons (Event p) y (trace_merge_into p z zt (trace_merge p zt) b))
            (Cons (Event p) y (trace_merge_into p z zt (trace_merge p zt) b))
            Refl)
          (sym Bool (event_before p z y) False after)
  }

theorem trace_window_head_after
      (p : Type) (lo : Nat) (hi : Nat) (x : Event p) (xt : List (Event p)) (y : Event p)
    : time_ordered p (Cons (Event p) x xt)
      → Equal Bool (event_before p x y) False
      → trace_head_after p y (trace_window p lo hi (Cons (Event p) x xt)) =
  λsx.
    λbeyond.
      trace_window_head_after_decide
        p
        lo
        hi
        x
        xt
        y
        beyond
        (trace_head_after_from_start
          p
          x
          y
          (trace_window p lo hi xt)
          (filter_starts_after
            (Event p)
            (event_before p)
            (event_before_trans p)
            (event_in_window p lo hi)
            x
            xt
            sx)
          beyond)
        (event_in_window p lo hi x)
        Refl

theorem trace_window_head_after_decide
      (p : Type)
      (lo : Nat)
      (hi : Nat)
      (x : Event p)
      (xt : List (Event p))
      (y : Event p)
      (beyond : Equal Bool (event_before p x y) False)
      (later : trace_head_after p y (trace_window p lo hi xt))
      (decision : Bool)
    : Equal Bool (event_in_window p lo hi x) decision
      → trace_head_after p y (trace_window p lo hi (Cons (Event p) x xt)) =
  match decision {
    True ↦
      λkept.
        J
          (λchoice _.
            trace_head_after
              p
              y
              (match choice {
                True ↦ Cons (Event p) x (trace_window p lo hi xt);
                False ↦ trace_window p lo hi xt
              }))
          beyond
          (sym Bool (event_in_window p lo hi x) True kept);
    False ↦
      λdropped.
        J
          (λchoice _.
            trace_head_after
              p
              y
              (match choice {
                True ↦ Cons (Event p) x (trace_window p lo hi xt);
                False ↦ trace_window p lo hi xt
              }))
          later
          (sym Bool (event_in_window p lo hi x) False dropped)
  }

theorem trace_head_after_from_start
      (p : Type) (x : Event p) (y : Event p) (zs : List (Event p))
    : starts_after (Event p) (event_before p) x zs
      → Equal Bool (event_before p x y) False
      → trace_head_after p y zs =
  match zs {
    Nil ↦ λafter. λbeyond. Proved;
    Cons z zt ↦
      λafter. λbeyond. trace_head_after_decide p x y z after beyond (event_before p z y) Refl
  }

theorem trace_head_after_decide
      (p : Type)
      (x : Event p)
      (y : Event p)
      (z : Event p)
      (xz : Equal Bool (event_before p x z) True)
      (beyond : Equal Bool (event_before p x y) False)
      (decision : Bool)
    : Equal Bool (event_before p z y) decision → Equal Bool (event_before p z y) False =
  match decision {
    True ↦
      λzy.
        absurd
          (trans
            Bool
            True
            (event_before p x y)
            False
            (sym Bool (event_before p x y) True (event_before_trans p x z y xz zy))
            beyond);
    False ↦ λzy. zy
  }

pub theorem trace_merge_member_sound
      (p : Type) (e : Event p) (xs : List (Event p))
    : (ys : List (Event p))
      → list_elem (Event p) e (trace_merge p xs ys)
      → ‖ Or (list_elem (Event p) e xs) (list_elem (Event p) e ys) ‖ =
  match xs {
    Nil ↦
      λys.
        λmember.
          trunc_intro
            (Inr (list_elem (Event p) e (Nil (Event p))) (list_elem (Event p) e ys) member);
    Cons x xt ↦
      λys.
        trace_merge_into_member_sound
          p
          e
          x
          xt
          (trace_merge p xt)
          (λzs. trace_merge_member_sound p e xt zs)
          ys
  }

pub theorem trace_merge_member_left
      (p : Type) (e : Event p) (xs : List (Event p))
    : (ys : List (Event p))
      → list_elem (Event p) e xs
      → list_elem (Event p) e (trace_merge p xs ys) =
  match xs {
    Nil ↦ λys. λmember. absurd member;
    Cons x xt ↦
      λys.
        trace_merge_into_member_left
          p
          e
          x
          xt
          (trace_merge p xt)
          (λzs. trace_merge_member_left p e xt zs)
          ys
  }

pub theorem trace_merge_member_right
      (p : Type) (e : Event p) (xs : List (Event p))
    : (ys : List (Event p))
      → list_elem (Event p) e ys
      → list_elem (Event p) e (trace_merge p xs ys) =
  match xs {
    Nil ↦ λys. λmember. member;
    Cons x xt ↦
      λys.
        trace_merge_into_member_right
          p
          e
          x
          xt
          (trace_merge p xt)
          (λzs. trace_merge_member_right p e xt zs)
          ys
  }

theorem trace_merge_into_member_sound_cons
      (p : Type)
      (e : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_sound : (zs : List (Event p))
        → list_elem
        (Event p)
        e
        (rest zs)
        → ‖ Or
        (list_elem (Event p) e xt)
        (list_elem (Event p) e zs) ‖)
      (y : Event p)
      (yt : List (Event p))
      (ih : list_elem
        (Event p)
        e
        (trace_merge_into p x xt rest yt)
        → ‖ Or
        (list_elem (Event p) e (Cons (Event p) x xt))
        (list_elem (Event p) e yt) ‖)
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → list_elem (Event p) e (trace_merge_into p x xt rest (Cons (Event p) y yt))
      → ‖ Or
        (list_elem (Event p) e (Cons (Event p) x xt))
        (list_elem (Event p) e (Cons (Event p) y yt)) ‖ =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            list_elem
              (Event p)
              e
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              })
            → ‖ Or
              (list_elem (Event p) e (Cons (Event p) x xt))
              (list_elem (Event p) e (Cons (Event p) y yt)) ‖)
          (λmember.
            elim_trunc
              (‖ Or
                (list_elem (Event p) e (Cons (Event p) x xt))
                (list_elem (Event p) e (Cons (Event p) y yt)) ‖)
              (λcase.
                match case {
                  Inl same ↦
                    trunc_intro
                      (Inl
                        (list_elem (Event p) e (Cons (Event p) x xt))
                        (list_elem (Event p) e (Cons (Event p) y yt))
                        (trunc_intro
                          (Inl (Equal (Event p) e x) (list_elem (Event p) e xt) same)));
                  Inr later ↦
                    elim_trunc
                      (‖ Or
                        (list_elem (Event p) e (Cons (Event p) x xt))
                        (list_elem (Event p) e (Cons (Event p) y yt)) ‖)
                      (λinner.
                        match inner {
                          Inl in_xt ↦
                            trunc_intro
                              (Inl
                                (list_elem (Event p) e (Cons (Event p) x xt))
                                (list_elem (Event p) e (Cons (Event p) y yt))
                                (list_elem_later (Event p) e x xt in_xt));
                          Inr in_ys ↦
                            trunc_intro
                              (Inr
                                (list_elem (Event p) e (Cons (Event p) x xt))
                                (list_elem (Event p) e (Cons (Event p) y yt))
                                in_ys)
                        })
                      (rest_sound (Cons (Event p) y yt) later)
                })
              member)
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            list_elem
              (Event p)
              e
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              })
            → ‖ Or
              (list_elem (Event p) e (Cons (Event p) x xt))
              (list_elem (Event p) e (Cons (Event p) y yt)) ‖)
          (λmember.
            elim_trunc
              (‖ Or
                (list_elem (Event p) e (Cons (Event p) x xt))
                (list_elem (Event p) e (Cons (Event p) y yt)) ‖)
              (λcase.
                match case {
                  Inl same ↦
                    trunc_intro
                      (Inr
                        (list_elem (Event p) e (Cons (Event p) x xt))
                        (list_elem (Event p) e (Cons (Event p) y yt))
                        (trunc_intro
                          (Inl (Equal (Event p) e y) (list_elem (Event p) e yt) same)));
                  Inr later ↦
                    elim_trunc
                      (‖ Or
                        (list_elem (Event p) e (Cons (Event p) x xt))
                        (list_elem (Event p) e (Cons (Event p) y yt)) ‖)
                      (λinner.
                        match inner {
                          Inl in_x ↦
                            trunc_intro
                              (Inl
                                (list_elem (Event p) e (Cons (Event p) x xt))
                                (list_elem (Event p) e (Cons (Event p) y yt))
                                in_x);
                          Inr in_yt ↦
                            trunc_intro
                              (Inr
                                (list_elem (Event p) e (Cons (Event p) x xt))
                                (list_elem (Event p) e (Cons (Event p) y yt))
                                (list_elem_later (Event p) e y yt in_yt))
                        })
                      (ih later)
                })
              member)
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_merge_into_member_sound
      (p : Type)
      (e : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_sound : (zs : List (Event p))
        → list_elem
        (Event p)
        e
        (rest zs)
        → ‖ Or
        (list_elem (Event p) e xt)
        (list_elem (Event p) e zs) ‖)
      (ys : List (Event p))
    : list_elem (Event p) e (trace_merge_into p x xt rest ys)
      → ‖ Or (list_elem (Event p) e (Cons (Event p) x xt)) (list_elem (Event p) e ys) ‖ =
  match ys {
    Nil ↦
      λmember.
        trunc_intro
          (Inl
            (list_elem (Event p) e (Cons (Event p) x xt))
            (list_elem (Event p) e (Nil (Event p)))
            member);
    Cons y yt ↦
      trace_merge_into_member_sound_cons
        p
        e
        x
        xt
        rest
        rest_sound
        y
        yt
        (trace_merge_into_member_sound p e x xt rest rest_sound yt)
        (event_before p x y)
        Refl
  }

theorem trace_merge_into_member_left_cons
      (p : Type)
      (e : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_left : (zs : List (Event p))
        → list_elem
        (Event p)
        e
        xt
        → list_elem
        (Event p)
        e
        (rest zs))
      (y : Event p)
      (yt : List (Event p))
      (ih : list_elem
        (Event p)
        e
        (Cons (Event p) x xt)
        → list_elem
        (Event p)
        e
        (trace_merge_into p x xt rest yt))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → list_elem (Event p) e (Cons (Event p) x xt)
      → list_elem (Event p) e (trace_merge_into p x xt rest (Cons (Event p) y yt)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            list_elem (Event p) e (Cons (Event p) x xt)
            → list_elem
              (Event p)
              e
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          (λmember.
            elim_trunc
              (list_elem (Event p) e (Cons (Event p) x (rest (Cons (Event p) y yt))))
              (λcase.
                match case {
                  Inl same ↦
                    trunc_intro
                      (Inl
                        (Equal (Event p) e x)
                        (list_elem (Event p) e (rest (Cons (Event p) y yt)))
                        same);
                  Inr later ↦
                    list_elem_later
                      (Event p)
                      e
                      x
                      (rest (Cons (Event p) y yt))
                      (rest_left (Cons (Event p) y yt) later)
                })
              member)
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            list_elem (Event p) e (Cons (Event p) x xt)
            → list_elem
              (Event p)
              e
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          (λmember. list_elem_later (Event p) e y (trace_merge_into p x xt rest yt) (ih member))
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_merge_into_member_left
      (p : Type)
      (e : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_left : (zs : List (Event p))
        → list_elem
        (Event p)
        e
        xt
        → list_elem
        (Event p)
        e
        (rest zs))
      (ys : List (Event p))
    : list_elem (Event p) e (Cons (Event p) x xt)
      → list_elem (Event p) e (trace_merge_into p x xt rest ys) =
  match ys {
    Nil ↦ λmember. member;
    Cons y yt ↦
      trace_merge_into_member_left_cons
        p
        e
        x
        xt
        rest
        rest_left
        y
        yt
        (trace_merge_into_member_left p e x xt rest rest_left yt)
        (event_before p x y)
        Refl
  }

theorem trace_merge_into_member_right_cons
      (p : Type)
      (e : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_right : (zs : List (Event p))
        → list_elem
        (Event p)
        e
        zs
        → list_elem
        (Event p)
        e
        (rest zs))
      (y : Event p)
      (yt : List (Event p))
      (ih : list_elem (Event p) e yt → list_elem (Event p) e (trace_merge_into p x xt rest yt))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → list_elem (Event p) e (Cons (Event p) y yt)
      → list_elem (Event p) e (trace_merge_into p x xt rest (Cons (Event p) y yt)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            list_elem (Event p) e (Cons (Event p) y yt)
            → list_elem
              (Event p)
              e
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          (λmember.
            list_elem_later
              (Event p)
              e
              x
              (rest (Cons (Event p) y yt))
              (rest_right (Cons (Event p) y yt) member))
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            list_elem (Event p) e (Cons (Event p) y yt)
            → list_elem
              (Event p)
              e
              (match choice {
                True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
                False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
              }))
          (λmember.
            elim_trunc
              (list_elem (Event p) e (Cons (Event p) y (trace_merge_into p x xt rest yt)))
              (λcase.
                match case {
                  Inl same ↦
                    trunc_intro
                      (Inl
                        (Equal (Event p) e y)
                        (list_elem (Event p) e (trace_merge_into p x xt rest yt))
                        same);
                  Inr later ↦
                    list_elem_later (Event p) e y (trace_merge_into p x xt rest yt) (ih later)
                })
              member)
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_merge_into_member_right
      (p : Type)
      (e : Event p)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (rest_right : (zs : List (Event p))
        → list_elem
        (Event p)
        e
        zs
        → list_elem
        (Event p)
        e
        (rest zs))
      (ys : List (Event p))
    : list_elem (Event p) e ys → list_elem (Event p) e (trace_merge_into p x xt rest ys) =
  match ys {
    Nil ↦ λmember. absurd member;
    Cons y yt ↦
      trace_merge_into_member_right_cons
        p
        e
        x
        xt
        rest
        rest_right
        y
        yt
        (trace_merge_into_member_right p e x xt rest rest_right yt)
        (event_before p x y)
        Refl
  }

theorem trace_window_merge_member_sound
      (p : Type) (lo : Nat) (hi : Nat) (xs : List (Event p)) (ys : List (Event p)) (e : Event p)
    : list_elem (Event p) e (trace_window p lo hi (trace_merge p xs ys))
      → ‖ Or (list_elem (Event p) e xs) (list_elem (Event p) e ys) ‖ =
  λmember.
    trace_merge_member_sound
      p
      e
      xs
      ys
      (and_fst
        (list_elem (Event p) e (trace_merge p xs ys))
        (And
          (Equal Bool (leq_nat lo (event_time p e)) True)
          (Equal Bool (lt_nat (event_time p e) hi) True))
        (trace_window_member_sound p lo hi (trace_merge p xs ys) e member))

pub theorem trace_merge_assoc
      (p : Type) (xs : List (Event p)) (ys : List (Event p)) (zs : List (Event p))
    : Equal
        (List (Event p))
        (trace_merge p (trace_merge p xs ys) zs)
        (trace_merge p xs (trace_merge p ys zs)) =
  match xs {
    Nil ↦ Refl;
    Cons x a ↦ trace_merge_assoc_cons p x a (λvs. λws. trace_merge_assoc p a vs ws) ys zs
  }

theorem trace_merge_assoc_cons
      (p : Type)
      (x : Event p)
      (a : List (Event p))
      (ih_a : (vs : List (Event p))
        → (ws : List (Event p))
        → Equal
        (List (Event p))
        (trace_merge p (trace_merge p a vs) ws)
        (trace_merge p a (trace_merge p vs ws)))
      (ys : List (Event p))
      (zs : List (Event p))
    : Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) ys) zs)
        (trace_merge p (Cons (Event p) x a) (trace_merge p ys zs)) =
  match ys {
    Nil ↦ Refl;
    Cons y b ↦
      trace_merge_assoc_cons_cons
        p
        x
        a
        ih_a
        y
        b
        (λws. trace_merge_assoc_cons p x a ih_a b ws)
        zs
  }

theorem trace_merge_assoc_cons_cons
      (p : Type)
      (x : Event p)
      (a : List (Event p))
      (ih_a : (vs : List (Event p))
        → (ws : List (Event p))
        → Equal
        (List (Event p))
        (trace_merge p (trace_merge p a vs) ws)
        (trace_merge p a (trace_merge p vs ws)))
      (y : Event p)
      (b : List (Event p))
      (ih_b : (ws : List (Event p))
        → Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) b) ws)
        (trace_merge p (Cons (Event p) x a) (trace_merge p b ws)))
      (zs : List (Event p))
    : Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) zs)
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) zs)) =
  match zs {
    Nil ↦ trace_merge_nil_right p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b));
    Cons z c ↦
      trace_merge_assoc_step
        p
        x
        a
        ih_a
        y
        b
        ih_b
        z
        c
        (trace_merge_assoc_cons_cons p x a ih_a y b ih_b c)
        (event_before p x y)
        Refl
  }

theorem trace_merge_assoc_step
      (p : Type)
      (x : Event p)
      (a : List (Event p))
      (ih_a : (vs : List (Event p))
        → (ws : List (Event p))
        → Equal
        (List (Event p))
        (trace_merge p (trace_merge p a vs) ws)
        (trace_merge p a (trace_merge p vs ws)))
      (y : Event p)
      (b : List (Event p))
      (ih_b : (ws : List (Event p))
        → Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) b) ws)
        (trace_merge p (Cons (Event p) x a) (trace_merge p b ws)))
      (z : Event p)
      (c : List (Event p))
      (ih_c : Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c)
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → Equal
        (List (Event p))
        (trace_merge
          p
          (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
          (Cons (Event p) z c))
        (trace_merge
          p
          (Cons (Event p) x a)
          (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))) =
  match decision {
    True ↦
      λxy. trace_merge_assoc_left_first p x a ih_a y b z c ih_c xy (event_before p x z) Refl;
    False ↦
      λxy. trace_merge_assoc_right_first p x a y b ih_b z c ih_c xy (event_before p y z) Refl
  }

theorem trace_merge_assoc_left_first
      (p : Type)
      (x : Event p)
      (a : List (Event p))
      (ih_a : (vs : List (Event p))
        → (ws : List (Event p))
        → Equal
        (List (Event p))
        (trace_merge p (trace_merge p a vs) ws)
        (trace_merge p a (trace_merge p vs ws)))
      (y : Event p)
      (b : List (Event p))
      (z : Event p)
      (c : List (Event p))
      (ih_c : Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c)
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
      (xy : Equal Bool (event_before p x y) True)
      (decision : Bool)
    : Equal Bool (event_before p x z) decision
      → Equal
        (List (Event p))
        (trace_merge
          p
          (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
          (Cons (Event p) z c))
        (trace_merge
          p
          (Cons (Event p) x a)
          (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))) =
  match decision {
    True ↦
      λxz.
        trans
          (List (Event p))
          (trace_merge
            p
            (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
            (Cons (Event p) z c))
          (Cons
            (Event p)
            x
            (trace_merge p a (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))))
          (trace_merge
            p
            (Cons (Event p) x a)
            (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
          (trans
            (List (Event p))
            (trace_merge
              p
              (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
              (Cons (Event p) z c))
            (Cons
              (Event p)
              x
              (trace_merge p (trace_merge p a (Cons (Event p) y b)) (Cons (Event p) z c)))
            (Cons
              (Event p)
              x
              (trace_merge p a (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))))
            (trans
              (List (Event p))
              (trace_merge
                p
                (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
                (Cons (Event p) z c))
              (trace_merge
                p
                (Cons (Event p) x (trace_merge p a (Cons (Event p) y b)))
                (Cons (Event p) z c))
              (Cons
                (Event p)
                x
                (trace_merge p (trace_merge p a (Cons (Event p) y b)) (Cons (Event p) z c)))
              (cong
                (List (Event p))
                (List (Event p))
                (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
                (Cons (Event p) x (trace_merge p a (Cons (Event p) y b)))
                (λleft. trace_merge p left (Cons (Event p) z c))
                (trace_merge_cons_left p x a (Cons (Event p) y b) xy))
              (trace_merge_cons_left
                p
                x
                (trace_merge p a (Cons (Event p) y b))
                (Cons (Event p) z c)
                xz))
            (cong
              (List (Event p))
              (List (Event p))
              (trace_merge p (trace_merge p a (Cons (Event p) y b)) (Cons (Event p) z c))
              (trace_merge p a (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
              (λtail. Cons (Event p) x tail)
              (ih_a (Cons (Event p) y b) (Cons (Event p) z c))))
          (sym
            (List (Event p))
            (trace_merge
              p
              (Cons (Event p) x a)
              (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
            (Cons
              (Event p)
              x
              (trace_merge p a (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))))
            (trace_merge_cons_left
              p
              x
              a
              (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))
              (trace_merge_starts_after p x (Cons (Event p) y b) (Cons (Event p) z c) xy xz)));
    False ↦
      λxz.
        trace_merge_assoc_right_last
          p
          x
          a
          y
          b
          z
          c
          ih_c
          (Cons (Event p) x (trace_merge p a (Cons (Event p) y b)))
          (trace_merge_cons_left p x a (Cons (Event p) y b) xy)
          (trace_merge_cons_right
            p
            (Cons (Event p) x (trace_merge p a (Cons (Event p) y b)))
            z
            c
            xz)
          (trace_head_after_decide p x z y xy xz (event_before p y z) Refl)
          xz
  }

theorem trace_merge_assoc_right_first
      (p : Type)
      (x : Event p)
      (a : List (Event p))
      (y : Event p)
      (b : List (Event p))
      (ih_b : (ws : List (Event p))
        → Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) b) ws)
        (trace_merge p (Cons (Event p) x a) (trace_merge p b ws)))
      (z : Event p)
      (c : List (Event p))
      (ih_c : Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c)
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
      (xy : Equal Bool (event_before p x y) False)
      (decision : Bool)
    : Equal Bool (event_before p y z) decision
      → Equal
        (List (Event p))
        (trace_merge
          p
          (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
          (Cons (Event p) z c))
        (trace_merge
          p
          (Cons (Event p) x a)
          (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))) =
  match decision {
    True ↦
      λyz.
        trans
          (List (Event p))
          (trace_merge
            p
            (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
            (Cons (Event p) z c))
          (Cons
            (Event p)
            y
            (trace_merge p (Cons (Event p) x a) (trace_merge p b (Cons (Event p) z c))))
          (trace_merge
            p
            (Cons (Event p) x a)
            (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
          (trans
            (List (Event p))
            (trace_merge
              p
              (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
              (Cons (Event p) z c))
            (Cons
              (Event p)
              y
              (trace_merge p (trace_merge p (Cons (Event p) x a) b) (Cons (Event p) z c)))
            (Cons
              (Event p)
              y
              (trace_merge p (Cons (Event p) x a) (trace_merge p b (Cons (Event p) z c))))
            (trans
              (List (Event p))
              (trace_merge
                p
                (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
                (Cons (Event p) z c))
              (trace_merge
                p
                (Cons (Event p) y (trace_merge p (Cons (Event p) x a) b))
                (Cons (Event p) z c))
              (Cons
                (Event p)
                y
                (trace_merge p (trace_merge p (Cons (Event p) x a) b) (Cons (Event p) z c)))
              (cong
                (List (Event p))
                (List (Event p))
                (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
                (Cons (Event p) y (trace_merge p (Cons (Event p) x a) b))
                (λleft. trace_merge p left (Cons (Event p) z c))
                (trace_merge_cons_right p (Cons (Event p) x a) y b xy))
              (trace_merge_cons_left
                p
                y
                (trace_merge p (Cons (Event p) x a) b)
                (Cons (Event p) z c)
                yz))
            (cong
              (List (Event p))
              (List (Event p))
              (trace_merge p (trace_merge p (Cons (Event p) x a) b) (Cons (Event p) z c))
              (trace_merge p (Cons (Event p) x a) (trace_merge p b (Cons (Event p) z c)))
              (λtail. Cons (Event p) y tail)
              (ih_b (Cons (Event p) z c))))
          (sym
            (List (Event p))
            (trace_merge
              p
              (Cons (Event p) x a)
              (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
            (Cons
              (Event p)
              y
              (trace_merge p (Cons (Event p) x a) (trace_merge p b (Cons (Event p) z c))))
            (trans
              (List (Event p))
              (trace_merge
                p
                (Cons (Event p) x a)
                (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
              (trace_merge
                p
                (Cons (Event p) x a)
                (Cons (Event p) y (trace_merge p b (Cons (Event p) z c))))
              (Cons
                (Event p)
                y
                (trace_merge p (Cons (Event p) x a) (trace_merge p b (Cons (Event p) z c))))
              (cong
                (List (Event p))
                (List (Event p))
                (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))
                (Cons (Event p) y (trace_merge p b (Cons (Event p) z c)))
                (λright. trace_merge p (Cons (Event p) x a) right)
                (trace_merge_cons_left p y b (Cons (Event p) z c) yz))
              (trace_merge_cons_right
                p
                (Cons (Event p) x a)
                y
                (trace_merge p b (Cons (Event p) z c))
                xy)));
    False ↦
      λyz.
        trace_merge_assoc_right_last
          p
          x
          a
          y
          b
          z
          c
          ih_c
          (Cons (Event p) y (trace_merge p (Cons (Event p) x a) b))
          (trace_merge_cons_right p (Cons (Event p) x a) y b xy)
          (trace_merge_cons_right
            p
            (Cons (Event p) y (trace_merge p (Cons (Event p) x a) b))
            z
            c
            yz)
          yz
          (event_before_skip p x y z xy (event_before_flip p y z yz) (event_before p x z) Refl)
  }

theorem trace_merge_assoc_right_last
      (p : Type)
      (x : Event p)
      (a : List (Event p))
      (y : Event p)
      (b : List (Event p))
      (z : Event p)
      (c : List (Event p))
      (ih_c : Equal
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c)
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
      (unfolded : List (Event p))
      (merged_unfolds : Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
        unfolded)
      (unfolded_right : Equal
        (List (Event p))
        (trace_merge p unfolded (Cons (Event p) z c))
        (Cons (Event p) z (trace_merge p unfolded c)))
      (yz : Equal Bool (event_before p y z) False)
      (xz : Equal Bool (event_before p x z) False)
    : Equal
        (List (Event p))
        (trace_merge
          p
          (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
          (Cons (Event p) z c))
        (trace_merge
          p
          (Cons (Event p) x a)
          (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))) =
  trans
    (List (Event p))
    (trace_merge
      p
      (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
      (Cons (Event p) z c))
    (Cons
      (Event p)
      z
      (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
    (trace_merge
      p
      (Cons (Event p) x a)
      (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
    (trans
      (List (Event p))
      (trace_merge
        p
        (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
        (Cons (Event p) z c))
      (Cons
        (Event p)
        z
        (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c))
      (Cons
        (Event p)
        z
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
      (trans
        (List (Event p))
        (trace_merge
          p
          (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
          (Cons (Event p) z c))
        (trace_merge p unfolded (Cons (Event p) z c))
        (Cons
          (Event p)
          z
          (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c))
        (cong
          (List (Event p))
          (List (Event p))
          (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
          unfolded
          (λleft. trace_merge p left (Cons (Event p) z c))
          merged_unfolds)
        (trans
          (List (Event p))
          (trace_merge p unfolded (Cons (Event p) z c))
          (Cons (Event p) z (trace_merge p unfolded c))
          (Cons
            (Event p)
            z
            (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c))
          unfolded_right
          (cong
            (List (Event p))
            (List (Event p))
            unfolded
            (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
            (λleft. Cons (Event p) z (trace_merge p left c))
            (sym
              (List (Event p))
              (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b))
              unfolded
              merged_unfolds))))
      (cong
        (List (Event p))
        (List (Event p))
        (trace_merge p (trace_merge p (Cons (Event p) x a) (Cons (Event p) y b)) c)
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c))
        (λtail. Cons (Event p) z tail)
        ih_c))
    (sym
      (List (Event p))
      (trace_merge
        p
        (Cons (Event p) x a)
        (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
      (Cons
        (Event p)
        z
        (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
      (trans
        (List (Event p))
        (trace_merge
          p
          (Cons (Event p) x a)
          (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c)))
        (trace_merge
          p
          (Cons (Event p) x a)
          (Cons (Event p) z (trace_merge p (Cons (Event p) y b) c)))
        (Cons
          (Event p)
          z
          (trace_merge p (Cons (Event p) x a) (trace_merge p (Cons (Event p) y b) c)))
        (cong
          (List (Event p))
          (List (Event p))
          (trace_merge p (Cons (Event p) y b) (Cons (Event p) z c))
          (Cons (Event p) z (trace_merge p (Cons (Event p) y b) c))
          (λright. trace_merge p (Cons (Event p) x a) right)
          (trace_merge_cons_right p (Cons (Event p) y b) z c yz))
        (trace_merge_cons_right
          p
          (Cons (Event p) x a)
          z
          (trace_merge p (Cons (Event p) y b) c)
          xz)))

pub theorem trace_merge_all_ordered
      (p : Type) (traces : List (List (Event p)))
    : ((t : List (Event p)) → list_elem (List (Event p)) t traces → time_ordered p t)
      → time_ordered p (trace_merge_all p traces) =
  match traces {
    Nil ↦ λall. Proved;
    Cons t rest ↦
      λall.
        trace_merge_ordered
          p
          t
          (trace_merge_all p rest)
          (all t (list_elem_head (List (Event p)) t rest))
          (trace_merge_all_ordered
            p
            rest
            (λu. λmember. all u (list_elem_later (List (Event p)) u t rest member)))
  }

pub theorem trace_merge_all_member_complete
      (p : Type) (e : Event p) (t : List (Event p)) (traces : List (List (Event p)))
    : list_elem (List (Event p)) t traces
      → list_elem (Event p) e t
      → list_elem (Event p) e (trace_merge_all p traces) =
  match traces {
    Nil ↦ λmember. λevent_member. absurd member;
    Cons s rest ↦
      λmember.
        λevent_member.
          elim_trunc
            (list_elem (Event p) e (trace_merge_all p (Cons (List (Event p)) s rest)))
            (λcase.
              match case {
                Inl same ↦
                  trace_merge_member_left
                    p
                    e
                    s
                    (trace_merge_all p rest)
                    (J (λu _. list_elem (Event p) e u) event_member same);
                Inr later ↦
                  trace_merge_member_right
                    p
                    e
                    s
                    (trace_merge_all p rest)
                    (trace_merge_all_member_complete p e t rest later event_member)
              })
            member
  }

pub theorem trace_merge_all_member_sound
      (p : Type) (e : Event p) (traces : List (List (Event p)))
    : list_elem (Event p) e (trace_merge_all p traces)
      → list_elem (Event p) e (list_concat (Event p) traces) =
  match traces {
    Nil ↦ λmember. absurd member;
    Cons t rest ↦
      λmember.
        elim_trunc
          (list_elem (Event p) e (list_concat (Event p) (Cons (List (Event p)) t rest)))
          (λcase.
            match case {
              Inl left ↦ list_elem_append_left (Event p) e t (list_concat (Event p) rest) left;
              Inr right ↦
                list_elem_append_right
                  (Event p)
                  e
                  t
                  (list_concat (Event p) rest)
                  (trace_merge_all_member_sound p e rest right)
            })
          (trace_merge_member_sound p e t (trace_merge_all p rest) member)
  }

pub theorem trace_merge_all_count
      (p : Type) (eqf : Event p → Event p → Bool) (q : Event p) (traces : List (List (Event p)))
    : Equal Nat
        (count (Event p) eqf q (trace_merge_all p traces))
        (count (Event p) eqf q (list_concat (Event p) traces)) =
  match traces {
    Nil ↦ Proved;
    Cons t rest ↦
      trans
        Nat
        (count (Event p) eqf q (trace_merge p t (trace_merge_all p rest)))
        (add (count (Event p) eqf q t) (count (Event p) eqf q (trace_merge_all p rest)))
        (count (Event p) eqf q (list_append (Event p) t (list_concat (Event p) rest)))
        (trace_merge_count p eqf q t (trace_merge_all p rest))
        (trans
          Nat
          (add (count (Event p) eqf q t) (count (Event p) eqf q (trace_merge_all p rest)))
          (add (count (Event p) eqf q t) (count (Event p) eqf q (list_concat (Event p) rest)))
          (count (Event p) eqf q (list_append (Event p) t (list_concat (Event p) rest)))
          (cong
            Nat
            Nat
            (count (Event p) eqf q (trace_merge_all p rest))
            (count (Event p) eqf q (list_concat (Event p) rest))
            (λj. add (count (Event p) eqf q t) j)
            (trace_merge_all_count p eqf q rest))
          (sym
            Nat
            (count (Event p) eqf q (list_append (Event p) t (list_concat (Event p) rest)))
            (add (count (Event p) eqf q t) (count (Event p) eqf q (list_concat (Event p) rest)))
            (list_append::count (Event p) eqf q t (list_concat (Event p) rest))))
  }

pub theorem trace_merge_all_length
      (p : Type) (traces : List (List (Event p)))
    : Equal Nat
        (length (Event p) (trace_merge_all p traces))
        (length (Event p) (list_concat (Event p) traces)) =
  match traces {
    Nil ↦ Proved;
    Cons t rest ↦
      trans
        Nat
        (length (Event p) (trace_merge p t (trace_merge_all p rest)))
        (add (length (Event p) t) (length (Event p) (trace_merge_all p rest)))
        (length (Event p) (list_append (Event p) t (list_concat (Event p) rest)))
        (trace_merge_length p t (trace_merge_all p rest))
        (trans
          Nat
          (add (length (Event p) t) (length (Event p) (trace_merge_all p rest)))
          (add (length (Event p) t) (length (Event p) (list_concat (Event p) rest)))
          (length (Event p) (list_append (Event p) t (list_concat (Event p) rest)))
          (cong
            Nat
            Nat
            (length (Event p) (trace_merge_all p rest))
            (length (Event p) (list_concat (Event p) rest))
            (λj. add (length (Event p) t) j)
            (trace_merge_all_length p rest))
          (sym
            Nat
            (length (Event p) (list_append (Event p) t (list_concat (Event p) rest)))
            (add (length (Event p) t) (length (Event p) (list_concat (Event p) rest)))
            (list_append::length (Event p) t (list_concat (Event p) rest))))
  }

pub theorem trace_window_merge_all
      (p : Type) (lo : Nat) (hi : Nat) (traces : List (List (Event p)))
    : ((t : List (Event p)) → list_elem (List (Event p)) t traces → time_ordered p t)
      → Equal
        (List (Event p))
        (trace_window p lo hi (trace_merge_all p traces))
        (trace_merge_all
          p
          (map (List (Event p)) (List (Event p)) (trace_window p lo hi) traces)) =
  match traces {
    Nil ↦ λeach_ordered. Proved;
    Cons t rest ↦
      λeach_ordered.
        let
          rest_ordered : (u : List (Event p))
            → list_elem
            (List (Event p))
            u rest → time_ordered p u =
            λu. λmember. each_ordered u (list_elem_later (List (Event p)) u t rest member);
          merged_rest = trace_merge_all p rest;
          windowed_head = trace_window p lo hi t;
          merged_windowed_rest =
            trace_merge_all
              p
              (map (List (Event p)) (List (Event p)) (trace_window p lo hi) rest);
          head_distributes : Equal
            (List (Event p))
            (trace_window p lo hi (trace_merge p t merged_rest))
            (trace_merge p windowed_head (trace_window p lo hi merged_rest)) =
            trace_window_merge
              p
              lo
              hi
              t
              merged_rest
              (each_ordered t (list_elem_head (List (Event p)) t rest))
              (trace_merge_all_ordered p rest rest_ordered);
          rest_distributes : Equal
            (List (Event p))
            (trace_window p lo hi merged_rest)
            merged_windowed_rest =
            trace_window_merge_all p lo hi rest rest_ordered
        in
          trans
            (List (Event p))
            (trace_window p lo hi (trace_merge p t merged_rest))
            (trace_merge p windowed_head (trace_window p lo hi merged_rest))
            (trace_merge p windowed_head merged_windowed_rest)
            head_distributes
            (cong
              (List (Event p))
              (List (Event p))
              (trace_window p lo hi merged_rest)
              merged_windowed_rest
              (trace_merge p windowed_head)
              rest_distributes)
  }

pub theorem trace_merge_all_append
      (p : Type) (xs : List (List (Event p))) (ys : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_merge_all p (list_append (List (Event p)) xs ys))
        (trace_merge p (trace_merge_all p xs) (trace_merge_all p ys)) =
  match xs {
    Nil ↦ Refl;
    Cons t rest ↦
      trans
        (List (Event p))
        (trace_merge p t (trace_merge_all p (list_append (List (Event p)) rest ys)))
        (trace_merge p t (trace_merge p (trace_merge_all p rest) (trace_merge_all p ys)))
        (trace_merge p (trace_merge p t (trace_merge_all p rest)) (trace_merge_all p ys))
        (cong
          (List (Event p))
          (List (Event p))
          (trace_merge_all p (list_append (List (Event p)) rest ys))
          (trace_merge p (trace_merge_all p rest) (trace_merge_all p ys))
          (trace_merge p t)
          (trace_merge_all_append p rest ys))
        (sym
          (List (Event p))
          (trace_merge p (trace_merge p t (trace_merge_all p rest)) (trace_merge_all p ys))
          (trace_merge p t (trace_merge p (trace_merge_all p rest) (trace_merge_all p ys)))
          (trace_merge_assoc p t (trace_merge_all p rest) (trace_merge_all p ys)))
  }

pub theorem trace_merge_distinct_commute
      (p : Type) (xs : List (Event p)) (ys : List (Event p))
    : ((x : Event p)
        → list_elem
        (Event p)
        x
        xs
        → (y : Event p)
        → list_elem
        (Event p)
        y
        ys
        → Equal
        Bool
        (bool_or
          (lt_nat (event_time p x) (event_time p y))
          (lt_nat (event_time p y) (event_time p x)))
        True)
      → Equal (List (Event p)) (trace_merge p xs ys) (trace_merge p ys xs) =
  match xs {
    Nil ↦
      λdistinct.
        sym (List (Event p)) (trace_merge p ys (Nil (Event p))) ys (trace_merge_nil_right p ys);
    Cons x xt ↦
      λdistinct.
        trace_merge_distinct_commute_cons
          p
          x
          xt
          (λvs. λtail_distinct. trace_merge_distinct_commute p xt vs tail_distinct)
          ys
          distinct
  }

theorem trace_merge_distinct_commute_cons
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (ih_xt : (vs : List (Event p))
        → ((a : Event p)
          → list_elem
          (Event p)
          a
          xt
          → (b : Event p)
          → list_elem
          (Event p)
          b
          vs
          → Equal
          Bool
          (bool_or
            (lt_nat (event_time p a) (event_time p b))
            (lt_nat (event_time p b) (event_time p a)))
          True)
        → Equal
        (List (Event p))
        (trace_merge p xt vs)
        (trace_merge p vs xt))
      (ys : List (Event p))
    : ((a : Event p)
        → list_elem
        (Event p)
        a
        (Cons (Event p) x xt)
        → (b : Event p)
        → list_elem
        (Event p)
        b
        ys
        → Equal
        Bool
        (bool_or
          (lt_nat (event_time p a) (event_time p b))
          (lt_nat (event_time p b) (event_time p a)))
        True)
      → Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x xt) ys)
        (trace_merge p ys (Cons (Event p) x xt)) =
  match ys {
    Nil ↦ λdistinct. Refl;
    Cons y yt ↦
      λdistinct.
        trace_merge_distinct_commute_step
          p
          x
          xt
          ih_xt
          y
          yt
          (λtail_distinct. trace_merge_distinct_commute_cons p x xt ih_xt yt tail_distinct)
          distinct
          (event_before p x y)
          Refl
  }

theorem trace_merge_distinct_commute_step
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (ih_xt : (vs : List (Event p))
        → ((a : Event p)
          → list_elem
          (Event p)
          a
          xt
          → (b : Event p)
          → list_elem
          (Event p)
          b
          vs
          → Equal
          Bool
          (bool_or
            (lt_nat (event_time p a) (event_time p b))
            (lt_nat (event_time p b) (event_time p a)))
          True)
        → Equal
        (List (Event p))
        (trace_merge p xt vs)
        (trace_merge p vs xt))
      (y : Event p)
      (yt : List (Event p))
      (ih_yt : ((a : Event p)
        → list_elem
        (Event p)
        a
        (Cons (Event p) x xt)
        → (b : Event p)
        → list_elem
        (Event p)
        b
        yt
        → Equal
        Bool
        (bool_or
          (lt_nat (event_time p a) (event_time p b))
          (lt_nat (event_time p b) (event_time p a)))
        True)
        → Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x xt) yt)
        (trace_merge p yt (Cons (Event p) x xt)))
      (distinct : (a : Event p)
        → list_elem
        (Event p)
        a
        (Cons (Event p) x xt)
        → (b : Event p)
        → list_elem
        (Event p)
        b
        (Cons (Event p) y yt)
        → Equal
        Bool
        (bool_or
          (lt_nat (event_time p a) (event_time p b))
          (lt_nat (event_time p b) (event_time p a)))
        True)
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x xt) (Cons (Event p) y yt))
        (trace_merge p (Cons (Event p) y yt) (Cons (Event p) x xt)) =
  match decision {
    True ↦
      λx_first.
        trans
          (List (Event p))
          (trace_merge p (Cons (Event p) x xt) (Cons (Event p) y yt))
          (Cons (Event p) x (trace_merge p xt (Cons (Event p) y yt)))
          (trace_merge p (Cons (Event p) y yt) (Cons (Event p) x xt))
          (trace_merge_cons_left p x xt (Cons (Event p) y yt) x_first)
          (trans
            (List (Event p))
            (Cons (Event p) x (trace_merge p xt (Cons (Event p) y yt)))
            (Cons (Event p) x (trace_merge p (Cons (Event p) y yt) xt))
            (trace_merge p (Cons (Event p) y yt) (Cons (Event p) x xt))
            (cong
              (List (Event p))
              (List (Event p))
              (trace_merge p xt (Cons (Event p) y yt))
              (trace_merge p (Cons (Event p) y yt) xt)
              (λtail. Cons (Event p) x tail)
              (ih_xt
                (Cons (Event p) y yt)
                (λa. λmember. distinct a (list_elem_later (Event p) a x xt member))))
            (sym
              (List (Event p))
              (trace_merge p (Cons (Event p) y yt) (Cons (Event p) x xt))
              (Cons (Event p) x (trace_merge p (Cons (Event p) y yt) xt))
              (trace_merge_cons_right
                p
                (Cons (Event p) y yt)
                x
                xt
                (distinct_times_reverse_false
                  (event_time p x)
                  (event_time p y)
                  (lt_nat (event_time p x) (event_time p y))
                  Refl
                  (distinct x (list_elem_head (Event p) x xt) y (list_elem_head (Event p) y yt))
                  x_first))));
    False ↦
      λy_first.
        trans
          (List (Event p))
          (trace_merge p (Cons (Event p) x xt) (Cons (Event p) y yt))
          (Cons (Event p) y (trace_merge p (Cons (Event p) x xt) yt))
          (trace_merge p (Cons (Event p) y yt) (Cons (Event p) x xt))
          (trace_merge_cons_right p (Cons (Event p) x xt) y yt y_first)
          (trans
            (List (Event p))
            (Cons (Event p) y (trace_merge p (Cons (Event p) x xt) yt))
            (Cons (Event p) y (trace_merge p yt (Cons (Event p) x xt)))
            (trace_merge p (Cons (Event p) y yt) (Cons (Event p) x xt))
            (cong
              (List (Event p))
              (List (Event p))
              (trace_merge p (Cons (Event p) x xt) yt)
              (trace_merge p yt (Cons (Event p) x xt))
              (λtail. Cons (Event p) y tail)
              (ih_yt (λa. λma. λb. λmb. distinct a ma b (list_elem_later (Event p) b y yt mb))))
            (sym
              (List (Event p))
              (trace_merge p (Cons (Event p) y yt) (Cons (Event p) x xt))
              (Cons (Event p) y (trace_merge p yt (Cons (Event p) x xt)))
              (trace_merge_cons_left
                p
                y
                yt
                (Cons (Event p) x xt)
                (event_before_flip p x y y_first))))
  }

theorem distinct_times_reverse_false
      (a : Nat) (b : Nat) (decision : Bool)
    : Equal Bool (lt_nat a b) decision
      → Equal Bool (bool_or (lt_nat a b) (lt_nat b a)) True
      → Equal Bool (leq_nat a b) True
      → Equal Bool (leq_nat b a) False =
  match decision {
    True ↦ λa_lt. λdistinct. λa_leq. lt_nat_reverse_leq_false a b (leq_nat b a) Refl a_lt;
    False ↦
      λa_not_lt.
        λdistinct.
          λa_leq.
            absurd
              (trans
                Bool
                True
                (leq_nat a b)
                False
                (sym Bool (leq_nat a b) True a_leq)
                (lt_nat_reverse_leq_false
                  b
                  a
                  (leq_nat a b)
                  Refl
                  (trans
                    Bool
                    (lt_nat b a)
                    (bool_or (lt_nat a b) (lt_nat b a))
                    True
                    (sym
                      Bool
                      (bool_or (lt_nat a b) (lt_nat b a))
                      (lt_nat b a)
                      (cong
                        Bool
                        Bool
                        (lt_nat a b)
                        False
                        (λchoice. bool_or choice (lt_nat b a))
                        a_not_lt))
                    distinct)))
  }

theorem event_before_skip
      (p : Type)
      (x : Event p)
      (y : Event p)
      (z : Event p)
      (beyond : Equal Bool (event_before p x y) False)
      (zy : Equal Bool (event_before p z y) True)
      (decision : Bool)
    : Equal Bool (event_before p x z) decision → Equal Bool (event_before p x z) False =
  match decision {
    True ↦
      λxz.
        absurd
          (trans
            Bool
            True
            (event_before p x y)
            False
            (sym Bool (event_before p x y) True (event_before_trans p x z y xz zy))
            beyond);
    False ↦ λxz. xz
  }

theorem leq_nat_max_split
      (a : Nat) (b : Nat) (t : Nat)
    : Equal Bool (leq_nat (max a b) t) (bool_and (leq_nat a t) (leq_nat b t)) =
  match a {
    Zero ↦ Refl;
    Suc a2 ↦
      match b {
        Zero ↦
          match t {
            Zero ↦ Proved;
            Suc t2 ↦
              sym
                Bool
                (bool_and (leq_nat a2 t2) True)
                (leq_nat a2 t2)
                ((proof right_identity for bool_and) (leq_nat a2 t2))
          };
        Suc b2 ↦
          match t {
            Zero ↦ Proved;
            Suc t2 ↦ leq_nat_max_split a2 b2 t2
          }
      }
  }

theorem lt_nat_min_split
      (a : Nat) (b : Nat) (t : Nat)
    : Equal Bool (lt_nat t (min a b)) (bool_and (lt_nat t a) (lt_nat t b)) =
  match a {
    Zero ↦ Proved;
    Suc a2 ↦
      match b {
        Zero ↦
          match t {
            Zero ↦ Proved;
            Suc t2 ↦
              sym
                Bool
                (bool_and (lt_nat t2 a2) False)
                False
                ((proof comm for bool_and) (lt_nat t2 a2) False)
          };
        Suc b2 ↦
          match t {
            Zero ↦ Proved;
            Suc t2 ↦ lt_nat_min_split a2 b2 t2
          }
      }
  }

theorem bool_and_interchange
      (a : Bool) (b : Bool) (c : Bool) (d : Bool)
    : Equal Bool
        (bool_and (bool_and a b) (bool_and c d))
        (bool_and (bool_and a c) (bool_and b d)) =
  match a {
    True ↦
      match b {
        True ↦
          match c {
            True ↦ Refl;
            False ↦ Proved
          };
        False ↦
          match c {
            True ↦
              match d {
                True ↦ Proved;
                False ↦ Proved
              };
            False ↦ Proved
          }
      };
    False ↦ Proved
  }

theorem event_in_window_inter
      (p : Type) (lo1 : Nat) (hi1 : Nat) (lo2 : Nat) (hi2 : Nat) (e : Event p)
    : Equal Bool
        (bool_and (event_in_window p lo1 hi1 e) (event_in_window p lo2 hi2 e))
        (event_in_window p (max lo1 lo2) (min hi1 hi2) e) =
  match e {
    MkEvent t x ↦
      trans
        Bool
        (bool_and
          (bool_and (leq_nat lo1 t) (lt_nat t hi1))
          (bool_and (leq_nat lo2 t) (lt_nat t hi2)))
        (bool_and
          (bool_and (leq_nat lo1 t) (leq_nat lo2 t))
          (bool_and (lt_nat t hi1) (lt_nat t hi2)))
        (bool_and (leq_nat (max lo1 lo2) t) (lt_nat t (min hi1 hi2)))
        (bool_and_interchange (leq_nat lo1 t) (lt_nat t hi1) (leq_nat lo2 t) (lt_nat t hi2))
        (trans
          Bool
          (bool_and
            (bool_and (leq_nat lo1 t) (leq_nat lo2 t))
            (bool_and (lt_nat t hi1) (lt_nat t hi2)))
          (bool_and (leq_nat (max lo1 lo2) t) (bool_and (lt_nat t hi1) (lt_nat t hi2)))
          (bool_and (leq_nat (max lo1 lo2) t) (lt_nat t (min hi1 hi2)))
          (cong
            Bool
            Bool
            (bool_and (leq_nat lo1 t) (leq_nat lo2 t))
            (leq_nat (max lo1 lo2) t)
            (λlower. bool_and lower (bool_and (lt_nat t hi1) (lt_nat t hi2)))
            (sym
              Bool
              (leq_nat (max lo1 lo2) t)
              (bool_and (leq_nat lo1 t) (leq_nat lo2 t))
              (leq_nat_max_split lo1 lo2 t)))
          (cong
            Bool
            Bool
            (bool_and (lt_nat t hi1) (lt_nat t hi2))
            (lt_nat t (min hi1 hi2))
            (λupper. bool_and (leq_nat (max lo1 lo2) t) upper)
            (sym
              Bool
              (lt_nat t (min hi1 hi2))
              (bool_and (lt_nat t hi1) (lt_nat t hi2))
              (lt_nat_min_split hi1 hi2 t))))
  }

fn window_keep (a : Type) (h : a) (rest : List a) (decision : Bool) : List a =
  match decision {
    True ↦ Cons a h rest;
    False ↦ rest
  }

theorem window_filter_fuse_cons
      (a : Type)
      (r : a → Bool)
      (q : a → Bool)
      (s : a → Bool)
      (h : a)
      (t : List a)
      (ih : Equal (List a) (filter a q (filter a r t)) (filter a s t))
      (dr : Bool)
      (dq : Bool)
      (ds : Bool)
    : Equal Bool (q h) dq
      → Equal Bool (bool_and dr dq) ds
      → Equal
        (List a)
        (filter a q (window_keep a h (filter a r t) dr))
        (window_keep a h (filter a s t) ds) =
  match dr {
    True ↦
      match dq {
        True ↦
          match ds {
            True ↦
              λkept.
                λjoined.
                  J
                    (λchoice _.
                      Equal
                        (List a)
                        (match choice {
                          True ↦ Cons a h (filter a q (filter a r t));
                          False ↦ filter a q (filter a r t)
                        })
                        (Cons a h (filter a s t)))
                    (cong
                      (List a)
                      (List a)
                      (filter a q (filter a r t))
                      (filter a s t)
                      (λtail. Cons a h tail)
                      ih)
                    (sym Bool (q h) True kept);
            False ↦ λkept. λjoined. absurd (sym Bool True False joined)
          };
        False ↦
          match ds {
            True ↦ λkept. λjoined. absurd joined;
            False ↦
              λkept.
                λjoined.
                  J
                    (λchoice _.
                      Equal
                        (List a)
                        (match choice {
                          True ↦ Cons a h (filter a q (filter a r t));
                          False ↦ filter a q (filter a r t)
                        })
                        (filter a s t))
                    ih
                    (sym Bool (q h) False kept)
          }
      };
    False ↦
      match ds {
        True ↦ λkept. λjoined. absurd joined;
        False ↦ λkept. λjoined. ih
      }
  }

theorem window_filter_fuse
      (a : Type)
      (r : a → Bool)
      (q : a → Bool)
      (s : a → Bool)
      (joined : (x : a) → Equal Bool (bool_and (r x) (q x)) (s x))
      (xs : List a)
    : Equal (List a) (filter a q (filter a r xs)) (filter a s xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      window_filter_fuse_cons
        a
        r
        q
        s
        h
        t
        (window_filter_fuse a r q s joined t)
        (r h)
        (q h)
        (s h)
        Refl
        (joined h)
  }

theorem trace_window_split_cons
      (p : Type)
      (lo : Nat)
      (mid : Nat)
      (hi : Nat)
      (h : Event p)
      (t : List (Event p))
      (ordered : time_ordered p (Cons (Event p) h t))
      (lo_mid : Equal Bool (leq_nat lo mid) True)
      (mid_hi : Equal Bool (leq_nat mid hi) True)
      (ih : Equal
        (List (Event p))
        (trace_window p lo hi t)
        (list_append (Event p) (trace_window p lo mid t) (trace_window p mid hi t)))
      (below : Bool)
    : Equal Bool (lt_nat (event_time p h) mid) below
      → Equal
        (List (Event p))
        (trace_window p lo hi (Cons (Event p) h t))
        (list_append
          (Event p)
          (trace_window p lo mid (Cons (Event p) h t))
          (trace_window p mid hi (Cons (Event p) h t))) =
  match below {
    True ↦ λbelow_mid. trace_window_split_below p lo mid hi h t mid_hi ih below_mid;
    False ↦
      λnot_below.
        trace_window_split_above
          p
          lo
          mid
          hi
          h
          t
          ordered
          lo_mid
          ((proof false_reverse_leq for lt_nat) (event_time p h) mid not_below)
  }

theorem trace_window_split_below
      (p : Type)
      (lo : Nat)
      (mid : Nat)
      (hi : Nat)
      (h : Event p)
      (t : List (Event p))
      (mid_hi : Equal Bool (leq_nat mid hi) True)
      (ih : Equal
        (List (Event p))
        (trace_window p lo hi t)
        (list_append (Event p) (trace_window p lo mid t) (trace_window p mid hi t)))
    : Equal Bool (lt_nat (event_time p h) mid) True
      → Equal
        (List (Event p))
        (trace_window p lo hi (Cons (Event p) h t))
        (list_append
          (Event p)
          (trace_window p lo mid (Cons (Event p) h t))
          (trace_window p mid hi (Cons (Event p) h t))) =
  match h {
    MkEvent th x ↦
      λbelow_mid.
        trans
          (List (Event p))
          (trace_window p lo hi (Cons (Event p) (MkEvent p th x) t))
          (window_keep
            (Event p)
            (MkEvent p th x)
            (trace_window p lo hi t)
            (bool_and (leq_nat lo th) True))
          (list_append
            (Event p)
            (trace_window p lo mid (Cons (Event p) (MkEvent p th x) t))
            (trace_window p mid hi (Cons (Event p) (MkEvent p th x) t)))
          (cong
            Bool
            (List (Event p))
            (lt_nat th hi)
            True
            (λd.
              window_keep
                (Event p)
                (MkEvent p th x)
                (trace_window p lo hi t)
                (bool_and (leq_nat lo th) d))
            ((proof from_leq_suc for lt_nat)
              th
              hi
              ((proof trans for leq_nat)
                (Suc th)
                mid
                hi
                ((proof to_leq_suc for lt_nat) th mid below_mid)
                mid_hi)))
          (trans
            (List (Event p))
            (window_keep
              (Event p)
              (MkEvent p th x)
              (trace_window p lo hi t)
              (bool_and (leq_nat lo th) True))
            (list_append
              (Event p)
              (window_keep
                (Event p)
                (MkEvent p th x)
                (trace_window p lo mid t)
                (bool_and (leq_nat lo th) True))
              (trace_window p mid hi t))
            (list_append
              (Event p)
              (trace_window p lo mid (Cons (Event p) (MkEvent p th x) t))
              (trace_window p mid hi (Cons (Event p) (MkEvent p th x) t)))
            (window_keep_append
              (Event p)
              (MkEvent p th x)
              (trace_window p lo hi t)
              (trace_window p lo mid t)
              (trace_window p mid hi t)
              ih
              (bool_and (leq_nat lo th) True))
            (sym
              (List (Event p))
              (list_append
                (Event p)
                (trace_window p lo mid (Cons (Event p) (MkEvent p th x) t))
                (trace_window p mid hi (Cons (Event p) (MkEvent p th x) t)))
              (list_append
                (Event p)
                (window_keep
                  (Event p)
                  (MkEvent p th x)
                  (trace_window p lo mid t)
                  (bool_and (leq_nat lo th) True))
                (trace_window p mid hi t))
              (trans
                (List (Event p))
                (list_append
                  (Event p)
                  (trace_window p lo mid (Cons (Event p) (MkEvent p th x) t))
                  (trace_window p mid hi (Cons (Event p) (MkEvent p th x) t)))
                (list_append
                  (Event p)
                  (window_keep
                    (Event p)
                    (MkEvent p th x)
                    (trace_window p lo mid t)
                    (bool_and (leq_nat lo th) True))
                  (trace_window p mid hi (Cons (Event p) (MkEvent p th x) t)))
                (list_append
                  (Event p)
                  (window_keep
                    (Event p)
                    (MkEvent p th x)
                    (trace_window p lo mid t)
                    (bool_and (leq_nat lo th) True))
                  (trace_window p mid hi t))
                (cong
                  Bool
                  (List (Event p))
                  (lt_nat th mid)
                  True
                  (λd.
                    list_append
                      (Event p)
                      (window_keep
                        (Event p)
                        (MkEvent p th x)
                        (trace_window p lo mid t)
                        (bool_and (leq_nat lo th) d))
                      (trace_window p mid hi (Cons (Event p) (MkEvent p th x) t)))
                  below_mid)
                (cong
                  Bool
                  (List (Event p))
                  (leq_nat mid th)
                  False
                  (λd.
                    list_append
                      (Event p)
                      (window_keep
                        (Event p)
                        (MkEvent p th x)
                        (trace_window p lo mid t)
                        (bool_and (leq_nat lo th) True))
                      (window_keep
                        (Event p)
                        (MkEvent p th x)
                        (trace_window p mid hi t)
                        (bool_and d (lt_nat th hi))))
                  (lt_nat_reverse_leq_false th mid (leq_nat mid th) Refl below_mid)))))
  }

theorem trace_window_split_above
      (p : Type)
      (lo : Nat)
      (mid : Nat)
      (hi : Nat)
      (h : Event p)
      (t : List (Event p))
      (ordered : time_ordered p (Cons (Event p) h t))
      (lo_mid : Equal Bool (leq_nat lo mid) True)
      (mid_h : Equal Bool (leq_nat mid (event_time p h)) True)
    : Equal
        (List (Event p))
        (trace_window p lo hi (Cons (Event p) h t))
        (list_append
          (Event p)
          (trace_window p lo mid (Cons (Event p) h t))
          (trace_window p mid hi (Cons (Event p) h t))) =
  trans
    (List (Event p))
    (trace_window p lo hi (Cons (Event p) h t))
    (trace_window p mid hi (Cons (Event p) h t))
    (list_append
      (Event p)
      (trace_window p lo mid (Cons (Event p) h t))
      (trace_window p mid hi (Cons (Event p) h t)))
    (trace_window_raise p lo mid hi h t ordered lo_mid mid_h)
    (cong
      (List (Event p))
      (List (Event p))
      (Nil (Event p))
      (trace_window p lo mid (Cons (Event p) h t))
      (λz. list_append (Event p) z (trace_window p mid hi (Cons (Event p) h t)))
      (sym
        (List (Event p))
        (trace_window p lo mid (Cons (Event p) h t))
        (Nil (Event p))
        (trace_window_past p lo mid h t ordered mid_h)))

theorem trace_window_past
      (p : Type) (lo : Nat) (mid : Nat) (h : Event p) (t : List (Event p))
    : time_ordered p (Cons (Event p) h t)
      → Equal Bool (leq_nat mid (event_time p h)) True
      → Equal (List (Event p)) (trace_window p lo mid (Cons (Event p) h t)) (Nil (Event p)) =
  match t {
    Nil ↦
      λordered.
        λmid_h.
          cong
            Bool
            (List (Event p))
            (event_in_window p lo mid h)
            False
            (λd. window_keep (Event p) h (Nil (Event p)) d)
            (event_in_window_past p lo mid h mid_h);
    Cons h2 t2 ↦
      λordered.
        λmid_h.
          trans
            (List (Event p))
            (trace_window p lo mid (Cons (Event p) h (Cons (Event p) h2 t2)))
            (trace_window p lo mid (Cons (Event p) h2 t2))
            (Nil (Event p))
            (cong
              Bool
              (List (Event p))
              (event_in_window p lo mid h)
              False
              (λd. window_keep (Event p) h (trace_window p lo mid (Cons (Event p) h2 t2)) d)
              (event_in_window_past p lo mid h mid_h))
            (trace_window_past
              p
              lo
              mid
              h2
              t2
              (list_sorted_tail (Event p) (event_before p) h (Cons (Event p) h2 t2) ordered)
              ((proof trans for leq_nat)
                mid
                (event_time p h)
                (event_time p h2)
                mid_h
                (list_sorted_head (Event p) (event_before p) h (Cons (Event p) h2 t2) ordered)))
  }

theorem trace_window_raise
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (h : Event p) (t : List (Event p))
    : time_ordered p (Cons (Event p) h t)
      → Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid (event_time p h)) True
      → Equal
        (List (Event p))
        (trace_window p lo hi (Cons (Event p) h t))
        (trace_window p mid hi (Cons (Event p) h t)) =
  match t {
    Nil ↦
      λordered.
        λlo_mid.
          λmid_h.
            cong
              Bool
              (List (Event p))
              (event_in_window p lo hi h)
              (event_in_window p mid hi h)
              (λd. window_keep (Event p) h (Nil (Event p)) d)
              (event_in_window_raise p lo mid hi h lo_mid mid_h);
    Cons h2 t2 ↦
      λordered.
        λlo_mid.
          λmid_h.
            trans
              (List (Event p))
              (trace_window p lo hi (Cons (Event p) h (Cons (Event p) h2 t2)))
              (window_keep
                (Event p)
                h
                (trace_window p mid hi (Cons (Event p) h2 t2))
                (event_in_window p lo hi h))
              (trace_window p mid hi (Cons (Event p) h (Cons (Event p) h2 t2)))
              (cong
                (List (Event p))
                (List (Event p))
                (trace_window p lo hi (Cons (Event p) h2 t2))
                (trace_window p mid hi (Cons (Event p) h2 t2))
                (λrest. window_keep (Event p) h rest (event_in_window p lo hi h))
                (trace_window_raise
                  p
                  lo
                  mid
                  hi
                  h2
                  t2
                  (list_sorted_tail (Event p) (event_before p) h (Cons (Event p) h2 t2) ordered)
                  lo_mid
                  ((proof trans for leq_nat)
                    mid
                    (event_time p h)
                    (event_time p h2)
                    mid_h
                    (list_sorted_head
                      (Event p)
                      (event_before p)
                      h
                      (Cons (Event p) h2 t2)
                      ordered))))
              (cong
                Bool
                (List (Event p))
                (event_in_window p lo hi h)
                (event_in_window p mid hi h)
                (λd. window_keep (Event p) h (trace_window p mid hi (Cons (Event p) h2 t2)) d)
                (event_in_window_raise p lo mid hi h lo_mid mid_h))
  }

theorem event_in_window_past
      (p : Type) (lo : Nat) (mid : Nat) (e : Event p)
    : Equal Bool (leq_nat mid (event_time p e)) True
      → Equal Bool (event_in_window p lo mid e) False =
  match e {
    MkEvent t x ↦
      λmid_t.
        trans
          Bool
          (bool_and (leq_nat lo t) (lt_nat t mid))
          (bool_and (leq_nat lo t) False)
          False
          (cong
            Bool
            Bool
            (lt_nat t mid)
            False
            (λd. bool_and (leq_nat lo t) d)
            ((proof leq_not_lt for lt_nat) mid t mid_t))
          ((proof comm for bool_and) (leq_nat lo t) False)
  }

theorem event_in_window_inverted
      (p : Type) (lo : Nat) (hi : Nat) (e : Event p) (decision : Bool)
    : Equal Bool (leq_nat hi lo) True
      → Equal Bool (leq_nat lo (event_time p e)) decision
      → Equal Bool (event_in_window p lo hi e) False =
  match decision {
    True ↦
      λhi_lo.
        λlo_e.
          event_in_window_past
            p
            lo
            hi
            e
            ((proof trans for leq_nat) hi lo (event_time p e) hi_lo lo_e);
    False ↦
      λhi_lo.
        λlo_e.
          cong
            Bool
            Bool
            (leq_nat lo (event_time p e))
            False
            (λd. bool_and d (lt_nat (event_time p e) hi))
            lo_e
  }

theorem event_in_window_raise
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (e : Event p)
    : Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid (event_time p e)) True
      → Equal Bool (event_in_window p lo hi e) (event_in_window p mid hi e) =
  match e {
    MkEvent t x ↦
      λlo_mid.
        λmid_t.
          trans
            Bool
            (bool_and (leq_nat lo t) (lt_nat t hi))
            (lt_nat t hi)
            (bool_and (leq_nat mid t) (lt_nat t hi))
            (cong
              Bool
              Bool
              (leq_nat lo t)
              True
              (λd. bool_and d (lt_nat t hi))
              ((proof trans for leq_nat) lo mid t lo_mid mid_t))
            (sym
              Bool
              (bool_and (leq_nat mid t) (lt_nat t hi))
              (lt_nat t hi)
              (cong Bool Bool (leq_nat mid t) True (λd. bool_and d (lt_nat t hi)) mid_t))
  }

theorem trace_window_split_length_cons
      (p : Type)
      (lo : Nat)
      (mid : Nat)
      (hi : Nat)
      (h : Event p)
      (t : List (Event p))
      (lo_mid : Equal Bool (leq_nat lo mid) True)
      (mid_hi : Equal Bool (leq_nat mid hi) True)
      (ih : Equal
        Nat
        (length (Event p) (trace_window p lo hi t))
        (add
          (length (Event p) (trace_window p lo mid t))
          (length (Event p) (trace_window p mid hi t))))
      (below : Bool)
    : Equal Bool (lt_nat (event_time p h) mid) below
      → Equal Nat
        (length (Event p) (trace_window p lo hi (Cons (Event p) h t)))
        (add
          (length (Event p) (trace_window p lo mid (Cons (Event p) h t)))
          (length (Event p) (trace_window p mid hi (Cons (Event p) h t)))) =
  match below {
    True ↦
      λbelow_mid.
        trans
          Nat
          (length
            (Event p)
            (window_keep (Event p) h (trace_window p lo hi t) (event_in_window p lo hi h)))
          (length
            (Event p)
            (window_keep (Event p) h (trace_window p lo hi t) (event_in_window p lo mid h)))
          (add
            (length (Event p) (trace_window p lo mid (Cons (Event p) h t)))
            (length (Event p) (trace_window p mid hi (Cons (Event p) h t))))
          (cong
            Bool
            Nat
            (event_in_window p lo hi h)
            (event_in_window p lo mid h)
            (λd. length (Event p) (window_keep (Event p) h (trace_window p lo hi t) d))
            (event_in_window_lower p lo mid hi h below_mid mid_hi))
          (trans
            Nat
            (length
              (Event p)
              (window_keep (Event p) h (trace_window p lo hi t) (event_in_window p lo mid h)))
            (add
              (length
                (Event p)
                (window_keep
                  (Event p)
                  h
                  (trace_window p lo mid t)
                  (event_in_window p lo mid h)))
              (length (Event p) (trace_window p mid hi t)))
            (add
              (length (Event p) (trace_window p lo mid (Cons (Event p) h t)))
              (length (Event p) (trace_window p mid hi (Cons (Event p) h t))))
            (window_length_keep_left
              (Event p)
              h
              (trace_window p lo hi t)
              (trace_window p lo mid t)
              (trace_window p mid hi t)
              ih
              (event_in_window p lo mid h))
            (cong
              Bool
              Nat
              False
              (event_in_window p mid hi h)
              (λd.
                add
                  (length
                    (Event p)
                    (window_keep
                      (Event p)
                      h
                      (trace_window p lo mid t)
                      (event_in_window p lo mid h)))
                  (length (Event p) (window_keep (Event p) h (trace_window p mid hi t) d)))
              (sym
                Bool
                (event_in_window p mid hi h)
                False
                (event_in_window_before p mid hi h below_mid))));
    False ↦
      λnot_below.
        trans
          Nat
          (length
            (Event p)
            (window_keep (Event p) h (trace_window p lo hi t) (event_in_window p lo hi h)))
          (length
            (Event p)
            (window_keep (Event p) h (trace_window p lo hi t) (event_in_window p mid hi h)))
          (add
            (length (Event p) (trace_window p lo mid (Cons (Event p) h t)))
            (length (Event p) (trace_window p mid hi (Cons (Event p) h t))))
          (cong
            Bool
            Nat
            (event_in_window p lo hi h)
            (event_in_window p mid hi h)
            (λd. length (Event p) (window_keep (Event p) h (trace_window p lo hi t) d))
            (event_in_window_raise
              p
              lo
              mid
              hi
              h
              lo_mid
              ((proof false_reverse_leq for lt_nat) (event_time p h) mid not_below)))
          (trans
            Nat
            (length
              (Event p)
              (window_keep (Event p) h (trace_window p lo hi t) (event_in_window p mid hi h)))
            (add
              (length (Event p) (trace_window p lo mid t))
              (length
                (Event p)
                (window_keep
                  (Event p)
                  h
                  (trace_window p mid hi t)
                  (event_in_window p mid hi h))))
            (add
              (length (Event p) (trace_window p lo mid (Cons (Event p) h t)))
              (length (Event p) (trace_window p mid hi (Cons (Event p) h t))))
            (window_length_keep_right
              (Event p)
              h
              (trace_window p lo hi t)
              (trace_window p lo mid t)
              (trace_window p mid hi t)
              ih
              (event_in_window p mid hi h))
            (cong
              Bool
              Nat
              False
              (event_in_window p lo mid h)
              (λd.
                add
                  (length (Event p) (window_keep (Event p) h (trace_window p lo mid t) d))
                  (length
                    (Event p)
                    (window_keep
                      (Event p)
                      h
                      (trace_window p mid hi t)
                      (event_in_window p mid hi h))))
              (sym
                Bool
                (event_in_window p lo mid h)
                False
                (event_in_window_past
                  p
                  lo
                  mid
                  h
                  ((proof false_reverse_leq for lt_nat) (event_time p h) mid not_below)))))
  }

theorem window_length_keep_left
      (a : Type)
      (h : a)
      (whole : List a)
      (left : List a)
      (right : List a)
      (split : Equal Nat (length a whole) (add (length a left) (length a right)))
      (decision : Bool)
    : Equal Nat
        (length a (window_keep a h whole decision))
        (add (length a (window_keep a h left decision)) (length a right)) =
  match decision {
    True ↦
      trans
        Nat
        (Suc (length a whole))
        (Suc (add (length a left) (length a right)))
        (add (Suc (length a left)) (length a right))
        (cong Nat Nat (length a whole) (add (length a left) (length a right)) (λn. Suc n) split)
        (sym
          Nat
          (add (Suc (length a left)) (length a right))
          (Suc (add (length a left) (length a right)))
          ((proof suc_l for add) (length a left) (length a right)));
    False ↦ split
  }

theorem window_length_keep_right
      (a : Type)
      (h : a)
      (whole : List a)
      (left : List a)
      (right : List a)
      (split : Equal Nat (length a whole) (add (length a left) (length a right)))
      (decision : Bool)
    : Equal Nat
        (length a (window_keep a h whole decision))
        (add (length a left) (length a (window_keep a h right decision))) =
  match decision {
    True ↦
      cong Nat Nat (length a whole) (add (length a left) (length a right)) (λn. Suc n) split;
    False ↦ split
  }

theorem event_in_window_lower
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (e : Event p)
    : Equal Bool (lt_nat (event_time p e) mid) True
      → Equal Bool (leq_nat mid hi) True
      → Equal Bool (event_in_window p lo hi e) (event_in_window p lo mid e) =
  match e {
    MkEvent t x ↦
      λbelow.
        λmid_hi.
          trans
            Bool
            (bool_and (leq_nat lo t) (lt_nat t hi))
            (bool_and (leq_nat lo t) True)
            (bool_and (leq_nat lo t) (lt_nat t mid))
            (cong
              Bool
              Bool
              (lt_nat t hi)
              True
              (λd. bool_and (leq_nat lo t) d)
              ((proof from_leq_suc for lt_nat)
                t
                hi
                ((proof trans for leq_nat)
                  (Suc t)
                  mid
                  hi
                  ((proof to_leq_suc for lt_nat) t mid below)
                  mid_hi)))
            (sym
              Bool
              (bool_and (leq_nat lo t) (lt_nat t mid))
              (bool_and (leq_nat lo t) True)
              (cong Bool Bool (lt_nat t mid) True (λd. bool_and (leq_nat lo t) d) below))
  }

theorem event_in_window_before
      (p : Type) (mid : Nat) (hi : Nat) (e : Event p)
    : Equal Bool (lt_nat (event_time p e) mid) True
      → Equal Bool (event_in_window p mid hi e) False =
  match e {
    MkEvent t x ↦
      λbelow.
        cong
          Bool
          Bool
          (leq_nat mid t)
          False
          (λd. bool_and d (lt_nat t hi))
          (lt_nat_reverse_leq_false t mid (leq_nat mid t) Refl below)
  }

theorem lt_nat_reverse_leq_false
      (a : Nat) (b : Nat) (decision : Bool)
    : Equal Bool (leq_nat b a) decision
      → Equal Bool (lt_nat a b) True
      → Equal Bool (leq_nat b a) False =
  match decision {
    True ↦
      λba.
        λab.
          absurd
            (trans
              Bool
              True
              (lt_nat a b)
              False
              (sym Bool (lt_nat a b) True ab)
              ((proof leq_not_lt for lt_nat) b a ba));
    False ↦ λba. λab. ba
  }

theorem window_keep_append
      (a : Type)
      (h : a)
      (whole : List a)
      (left : List a)
      (right : List a)
      (split : Equal (List a) whole (list_append a left right))
      (decision : Bool)
    : Equal
        (List a)
        (window_keep a h whole decision)
        (list_append a (window_keep a h left decision) right) =
  match decision {
    True ↦ cong (List a) (List a) whole (list_append a left right) (λrest. Cons a h rest) split;
    False ↦ split
  }

pub theorem trace_merge_single_insert
      (p : Type) (x : Event p) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x (Nil (Event p))) ys)
        (insert (Event p) (event_before p) x ys) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      trace_merge_single_insert_cons
        p
        x
        y
        yt
        (trace_merge_single_insert p x yt)
        (event_before p x y)
        Refl
  }

pub theorem trace_merge_all_singletons_sort
      (p : Type) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_merge_all p (map (Event p) (List (Event p)) (event_singleton p) tr))
        (sort (Event p) (event_before p) tr) =
  match tr {
    Nil ↦ Proved;
    Cons h t ↦
      trans
        (List (Event p))
        (trace_merge
          p
          (event_singleton p h)
          (trace_merge_all p (map (Event p) (List (Event p)) (event_singleton p) t)))
        (insert
          (Event p)
          (event_before p)
          h
          (trace_merge_all p (map (Event p) (List (Event p)) (event_singleton p) t)))
        (insert (Event p) (event_before p) h (sort (Event p) (event_before p) t))
        (trace_merge_single_insert
          p
          h
          (trace_merge_all p (map (Event p) (List (Event p)) (event_singleton p) t)))
        (cong
          (List (Event p))
          (List (Event p))
          (trace_merge_all p (map (Event p) (List (Event p)) (event_singleton p) t))
          (sort (Event p) (event_before p) t)
          (insert (Event p) (event_before p) h)
          (trace_merge_all_singletons_sort p t))
  }

pub theorem trace_merge_ordered_sort
      (p : Type) (xs : List (Event p)) (ys : List (Event p))
    : time_ordered p xs
      → time_ordered p ys
      → Equal
        (List (Event p))
        (trace_merge p xs ys)
        (sort (Event p) (event_before p) (list_append (Event p) xs ys)) =
  match xs {
    Nil ↦
      λordered_xs.
        λordered_ys.
          sym
            (List (Event p))
            (sort (Event p) (event_before p) ys)
            ys
            (trace_ordered_sort_fixed p ys ordered_ys);
    Cons x xt ↦
      λordered_xs.
        λordered_ys.
          let
            single = Cons (Event p) x (Nil (Event p));
            merged_tail = trace_merge p xt ys;
            head_first : Equal
              (List (Event p))
              (trace_merge p single xt)
              (Cons (Event p) x xt) =
              trace_merge_cons_left
                p
                x
                (Nil (Event p))
                xt
                (list_sorted_head (Event p) (event_before p) x xt ordered_xs);
            regrouped : Equal
              (List (Event p))
              (trace_merge p (Cons (Event p) x xt) ys)
              (trace_merge p (trace_merge p single xt) ys) =
              cong
                (List (Event p))
                (List (Event p))
                (Cons (Event p) x xt)
                (trace_merge p single xt)
                (λleft. trace_merge p left ys)
                (sym
                  (List (Event p))
                  (trace_merge p single xt)
                  (Cons (Event p) x xt)
                  head_first);
            tail_sorted : Equal
              (List (Event p))
              merged_tail
              (sort (Event p) (event_before p) (list_append (Event p) xt ys)) =
              trace_merge_ordered_sort
                p
                xt
                ys
                (list_sorted_tail (Event p) (event_before p) x xt ordered_xs)
                ordered_ys
          in
            trans
              (List (Event p))
              (trace_merge p (Cons (Event p) x xt) ys)
              (trace_merge p (trace_merge p single xt) ys)
              (insert
                (Event p)
                (event_before p)
                x
                (sort (Event p) (event_before p) (list_append (Event p) xt ys)))
              regrouped
              (trans
                (List (Event p))
                (trace_merge p (trace_merge p single xt) ys)
                (trace_merge p single merged_tail)
                (insert
                  (Event p)
                  (event_before p)
                  x
                  (sort (Event p) (event_before p) (list_append (Event p) xt ys)))
                (trace_merge_assoc p single xt ys)
                (trans
                  (List (Event p))
                  (trace_merge p single merged_tail)
                  (insert (Event p) (event_before p) x merged_tail)
                  (insert
                    (Event p)
                    (event_before p)
                    x
                    (sort (Event p) (event_before p) (list_append (Event p) xt ys)))
                  (trace_merge_single_insert p x merged_tail)
                  (cong
                    (List (Event p))
                    (List (Event p))
                    merged_tail
                    (sort (Event p) (event_before p) (list_append (Event p) xt ys))
                    (insert (Event p) (event_before p) x)
                    tail_sorted)))
  }

pub theorem trace_merge_all_ordered_sort
      (p : Type) (traces : List (List (Event p)))
    : ((t : List (Event p)) → list_elem (List (Event p)) t traces → time_ordered p t)
      → Equal
        (List (Event p))
        (trace_merge_all p traces)
        (sort (Event p) (event_before p) (list_concat (Event p) traces)) =
  match traces {
    Nil ↦ λall. Proved;
    Cons t rest ↦
      λall.
        let
          rest_ordered : (u : List (Event p))
            → list_elem
            (List (Event p))
            u rest → time_ordered p u =
            λu. λmember. all u (list_elem_later (List (Event p)) u t rest member);
          merged_rest = trace_merge_all p rest;
          merged_rest_ordered : time_ordered p merged_rest =
            trace_merge_all_ordered p rest rest_ordered;
          merged_rest_sorted : Equal
            (List (Event p))
            merged_rest
            (sort (Event p) (event_before p) (list_concat (Event p) rest)) =
            trace_merge_all_ordered_sort p rest rest_ordered
        in
          trans
            (List (Event p))
            (trace_merge p t merged_rest)
            (sort (Event p) (event_before p) (list_append (Event p) t merged_rest))
            (sort
              (Event p)
              (event_before p)
              (list_append (Event p) t (list_concat (Event p) rest)))
            (trace_merge_ordered_sort
              p
              t
              merged_rest
              (all t (list_elem_head (List (Event p)) t rest))
              merged_rest_ordered)
            (trace_sort_append_sorted_suffix
              p
              t
              merged_rest
              (list_concat (Event p) rest)
              merged_rest_ordered
              merged_rest_sorted)
  }

pub theorem trace_window_sort
      (p : Type) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p lo hi (sort (Event p) (event_before p) tr))
        (sort (Event p) (event_before p) (trace_window p lo hi tr)) =
  match tr {
    Nil ↦ Proved;
    Cons x t ↦
      trace_window_sort_cons
        p
        lo
        hi
        x
        t
        (trace_window_sort p lo hi t)
        (event_in_window p lo hi x)
        Refl
  }

pub theorem trace_sort_idempotent
      (p : Type) (tr : List (Event p))
    : Equal
        (List (Event p))
        (sort (Event p) (event_before p) (sort (Event p) (event_before p) tr))
        (sort (Event p) (event_before p) tr) =
  trace_ordered_sort_fixed
    p
    (sort (Event p) (event_before p) tr)
    ((proof sorted for sort)
      (Event p)
      (event_before p)
      (λe. λf. (proof total for leq_nat) (event_time p e) (event_time p f))
      tr)

pub theorem trace_ordered_sort_fixed
      (p : Type) (tr : List (Event p))
    : time_ordered p tr → Equal (List (Event p)) (sort (Event p) (event_before p) tr) tr =
  match tr {
    Nil ↦ λordered. Proved;
    Cons h t ↦
      λordered.
        trans
          (List (Event p))
          (insert (Event p) (event_before p) h (sort (Event p) (event_before p) t))
          (insert (Event p) (event_before p) h t)
          (Cons (Event p) h t)
          (cong
            (List (Event p))
            (List (Event p))
            (sort (Event p) (event_before p) t)
            t
            (insert (Event p) (event_before p) h)
            (trace_ordered_sort_fixed
              p
              t
              (list_sorted_tail (Event p) (event_before p) h t ordered)))
          (trans
            (List (Event p))
            (insert (Event p) (event_before p) h t)
            (trace_merge p (Cons (Event p) h (Nil (Event p))) t)
            (Cons (Event p) h t)
            (sym
              (List (Event p))
              (trace_merge p (Cons (Event p) h (Nil (Event p))) t)
              (insert (Event p) (event_before p) h t)
              (trace_merge_single_insert p h t))
            (trace_merge_cons_left
              p
              h
              (Nil (Event p))
              t
              (list_sorted_head (Event p) (event_before p) h t ordered)))
  }

pub theorem trace_merge_sorted_sort
      (p : Type) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_merge
          p
          (sort (Event p) (event_before p) xs)
          (sort (Event p) (event_before p) ys))
        (sort (Event p) (event_before p) (list_append (Event p) xs ys)) =
  match xs {
    Nil ↦ Refl;
    Cons x xt ↦
      let
        single = Cons (Event p) x (Nil (Event p));
        sorted_xt = sort (Event p) (event_before p) xt;
        sorted_ys = sort (Event p) (event_before p) ys;
        merged_tail = trace_merge p sorted_xt sorted_ys;
        sorted_tail = sort (Event p) (event_before p) (list_append (Event p) xt ys)
      in
        trans
          (List (Event p))
          (trace_merge p (insert (Event p) (event_before p) x sorted_xt) sorted_ys)
          (trace_merge p (trace_merge p single sorted_xt) sorted_ys)
          (insert (Event p) (event_before p) x sorted_tail)
          (cong
            (List (Event p))
            (List (Event p))
            (insert (Event p) (event_before p) x sorted_xt)
            (trace_merge p single sorted_xt)
            (λleft. trace_merge p left sorted_ys)
            (sym
              (List (Event p))
              (trace_merge p single sorted_xt)
              (insert (Event p) (event_before p) x sorted_xt)
              (trace_merge_single_insert p x sorted_xt)))
          (trans
            (List (Event p))
            (trace_merge p (trace_merge p single sorted_xt) sorted_ys)
            (trace_merge p single merged_tail)
            (insert (Event p) (event_before p) x sorted_tail)
            (trace_merge_assoc p single sorted_xt sorted_ys)
            (trans
              (List (Event p))
              (trace_merge p single merged_tail)
              (insert (Event p) (event_before p) x merged_tail)
              (insert (Event p) (event_before p) x sorted_tail)
              (trace_merge_single_insert p x merged_tail)
              (cong
                (List (Event p))
                (List (Event p))
                merged_tail
                sorted_tail
                (insert (Event p) (event_before p) x)
                (trace_merge_sorted_sort p xt ys))))
  }

pub theorem trace_merge_all_sorted_sort
      (p : Type) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_merge_all
          p
          (map (List (Event p)) (List (Event p)) (sort (Event p) (event_before p)) traces))
        (sort (Event p) (event_before p) (list_concat (Event p) traces)) =
  match traces {
    Nil ↦ Proved;
    Cons t rest ↦
      let
        sorted_t = sort (Event p) (event_before p) t;
        sorted_rest = sort (Event p) (event_before p) (list_concat (Event p) rest)
      in
        trans
          (List (Event p))
          (trace_merge
            p
            sorted_t
            (trace_merge_all
              p
              (map (List (Event p)) (List (Event p)) (sort (Event p) (event_before p)) rest)))
          (trace_merge p sorted_t sorted_rest)
          (sort
            (Event p)
            (event_before p)
            (list_append (Event p) t (list_concat (Event p) rest)))
          (cong
            (List (Event p))
            (List (Event p))
            (trace_merge_all
              p
              (map (List (Event p)) (List (Event p)) (sort (Event p) (event_before p)) rest))
            sorted_rest
            (trace_merge p sorted_t)
            (trace_merge_all_sorted_sort p rest))
          (trace_merge_sorted_sort p t (list_concat (Event p) rest))
  }

theorem trace_merge_single_insert_cons
      (p : Type)
      (x : Event p)
      (y : Event p)
      (yt : List (Event p))
      (ih : Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x (Nil (Event p))) yt)
        (insert (Event p) (event_before p) x yt))
      (decision : Bool)
    : Equal Bool (event_before p x y) decision
      → Equal
        (List (Event p))
        (trace_merge p (Cons (Event p) x (Nil (Event p))) (Cons (Event p) y yt))
        (insert (Event p) (event_before p) x (Cons (Event p) y yt)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) x (trace_merge p (Nil (Event p)) (Cons (Event p) y yt));
                False ↦
                  Cons
                    (Event p)
                    y
                    (trace_merge_into p x (Nil (Event p)) (trace_merge p (Nil (Event p))) yt)
              })
              (match choice {
                True ↦ Cons (Event p) x (Cons (Event p) y yt);
                False ↦ Cons (Event p) y (insert (Event p) (event_before p) x yt)
              }))
          Refl
          (sym Bool (event_before p x y) True comparison);
    False ↦
      λcomparison.
        J
          (λchoice _.
            Equal
              (List (Event p))
              (match choice {
                True ↦ Cons (Event p) x (trace_merge p (Nil (Event p)) (Cons (Event p) y yt));
                False ↦
                  Cons
                    (Event p)
                    y
                    (trace_merge_into p x (Nil (Event p)) (trace_merge p (Nil (Event p))) yt)
              })
              (match choice {
                True ↦ Cons (Event p) x (Cons (Event p) y yt);
                False ↦ Cons (Event p) y (insert (Event p) (event_before p) x yt)
              }))
          (cong
            (List (Event p))
            (List (Event p))
            (trace_merge p (Cons (Event p) x (Nil (Event p))) yt)
            (insert (Event p) (event_before p) x yt)
            (Cons (Event p) y)
            ih)
          (sym Bool (event_before p x y) False comparison)
  }

theorem trace_sort_append_sorted_suffix
      (p : Type) (xs : List (Event p)) (zs : List (Event p)) (ys : List (Event p))
    : time_ordered p zs
      → Equal (List (Event p)) zs (sort (Event p) (event_before p) ys)
      → Equal
        (List (Event p))
        (sort (Event p) (event_before p) (list_append (Event p) xs zs))
        (sort (Event p) (event_before p) (list_append (Event p) xs ys)) =
  match xs {
    Nil ↦
      λordered_zs.
        λzs_sorted.
          trans
            (List (Event p))
            (sort (Event p) (event_before p) zs)
            zs
            (sort (Event p) (event_before p) ys)
            (trace_ordered_sort_fixed p zs ordered_zs)
            zs_sorted;
    Cons x xt ↦
      λordered_zs.
        λzs_sorted.
          cong
            (List (Event p))
            (List (Event p))
            (sort (Event p) (event_before p) (list_append (Event p) xt zs))
            (sort (Event p) (event_before p) (list_append (Event p) xt ys))
            (insert (Event p) (event_before p) x)
            (trace_sort_append_sorted_suffix p xt zs ys ordered_zs zs_sorted)
  }

theorem trace_window_sort_cons
      (p : Type)
      (lo : Nat)
      (hi : Nat)
      (x : Event p)
      (t : List (Event p))
      (ih : Equal
        (List (Event p))
        (trace_window p lo hi (sort (Event p) (event_before p) t))
        (sort (Event p) (event_before p) (trace_window p lo hi t)))
      (decision : Bool)
    : Equal Bool (event_in_window p lo hi x) decision
      → Equal
        (List (Event p))
        (trace_window
          p
          lo
          hi
          (insert (Event p) (event_before p) x (sort (Event p) (event_before p) t)))
        (sort
          (Event p)
          (event_before p)
          (window_keep (Event p) x (trace_window p lo hi t) decision)) =
  let sorted_t : time_ordered p (sort (Event p) (event_before p) t) =
    (proof sorted for sort)
      (Event p)
      (event_before p)
      (λe. λf. (proof total for leq_nat) (event_time p e) (event_time p f))
      t
  in
    match decision {
      True ↦
        λkept.
          trans
            (List (Event p))
            (trace_window
              p
              lo
              hi
              (insert (Event p) (event_before p) x (sort (Event p) (event_before p) t)))
            (insert
              (Event p)
              (event_before p)
              x
              (trace_window p lo hi (sort (Event p) (event_before p) t)))
            (insert
              (Event p)
              (event_before p)
              x
              (sort (Event p) (event_before p) (trace_window p lo hi t)))
            (filter_insert
              (Event p)
              (event_before p)
              (event_before_trans p)
              (event_in_window p lo hi)
              x
              (sort (Event p) (event_before p) t)
              True
              kept
              sorted_t)
            (cong
              (List (Event p))
              (List (Event p))
              (trace_window p lo hi (sort (Event p) (event_before p) t))
              (sort (Event p) (event_before p) (trace_window p lo hi t))
              (insert (Event p) (event_before p) x)
              ih);
      False ↦
        λdropped.
          trans
            (List (Event p))
            (trace_window
              p
              lo
              hi
              (insert (Event p) (event_before p) x (sort (Event p) (event_before p) t)))
            (trace_window p lo hi (sort (Event p) (event_before p) t))
            (sort (Event p) (event_before p) (trace_window p lo hi t))
            (filter_insert
              (Event p)
              (event_before p)
              (event_before_trans p)
              (event_in_window p lo hi)
              x
              (sort (Event p) (event_before p) t)
              False
              dropped
              sorted_t)
            ih
    }

theorem filter_insert
      (a : Type)
      (le : a → a → Bool)
      (le_trans : (x : a)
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
      (keep : a → Bool)
      (x : a)
      (xs : List a)
      (decision : Bool)
    : Equal Bool (keep x) decision
      → is_sorted a le xs
      → Equal
        (List a)
        (filter a keep (insert a le x xs))
        (insert_kept a le x (filter a keep xs) decision) =
  match xs {
    Nil ↦
      λkept.
        λsorted_input. filter_cons_insert a le le_trans keep x (Nil a) decision kept Proved;
    Cons h t ↦
      λkept.
        λsorted_input.
          filter_insert_cons
            a
            le
            le_trans
            keep
            x
            h
            t
            decision
            kept
            sorted_input
            (filter_insert
              a
              le
              le_trans
              keep
              x
              t
              decision
              kept
              (list_sorted_tail a le h t sorted_input))
            (le x h)
            Refl
  }

theorem filter_insert_cons
      (a : Type)
      (le : a → a → Bool)
      (le_trans : (x : a)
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
      (keep : a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (decision : Bool)
      (kept : Equal Bool (keep x) decision)
      (sorted_input : is_sorted a le (Cons a h t))
      (ih : Equal
        (List a)
        (filter a keep (insert a le x t))
        (insert_kept a le x (filter a keep t) decision))
      (comparison : Bool)
    : Equal Bool (le x h) comparison
      → Equal
        (List a)
        (filter a keep (insert a le x (Cons a h t)))
        (insert_kept a le x (filter a keep (Cons a h t)) decision) =
  match comparison {
    True ↦
      λfirst.
        trans
          (List a)
          (filter a keep (insert a le x (Cons a h t)))
          (filter a keep (Cons a x (Cons a h t)))
          (insert_kept a le x (filter a keep (Cons a h t)) decision)
          (cong
            (List a)
            (List a)
            (insert a le x (Cons a h t))
            (Cons a x (Cons a h t))
            (filter a keep)
            (insert_starts_after a le x (Cons a h t) first))
          (filter_cons_insert
            a
            le
            le_trans
            keep
            x
            (Cons a h t)
            decision
            kept
            (list_sorted_cons a le x (Cons a h t) sorted_input first));
    False ↦
      λlater.
        trans
          (List a)
          (filter a keep (insert a le x (Cons a h t)))
          (filter a keep (Cons a h (insert a le x t)))
          (insert_kept a le x (filter a keep (Cons a h t)) decision)
          (cong
            (List a)
            (List a)
            (insert a le x (Cons a h t))
            (Cons a h (insert a le x t))
            (filter a keep)
            (insert_after_head a le x h t later))
          (filter_insert_later a le keep x h t decision ih later)
  }

theorem filter_insert_later
      (a : Type)
      (le : a → a → Bool)
      (keep : a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (decision : Bool)
    : Equal
        (List a)
        (filter a keep (insert a le x t))
        (insert_kept a le x (filter a keep t) decision)
      → Equal Bool (le x h) False
      → Equal
        (List a)
        (filter a keep (Cons a h (insert a le x t)))
        (insert_kept a le x (filter a keep (Cons a h t)) decision) =
  match decision {
    True ↦
      λih.
        λlater.
          trans
            (List a)
            (filter a keep (Cons a h (insert a le x t)))
            (window_keep a h (insert a le x (filter a keep t)) (keep h))
            (insert a le x (filter a keep (Cons a h t)))
            (cong
              (List a)
              (List a)
              (filter a keep (insert a le x t))
              (insert a le x (filter a keep t))
              (λrest. window_keep a h rest (keep h))
              ih)
            (window_keep_insert a le x h (filter a keep t) (keep h) later);
    False ↦
      λih.
        λlater.
          cong
            (List a)
            (List a)
            (filter a keep (insert a le x t))
            (filter a keep t)
            (λrest. window_keep a h rest (keep h))
            ih
  }

theorem filter_cons_insert
      (a : Type)
      (le : a → a → Bool)
      (le_trans : (x : a)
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
      (keep : a → Bool)
      (x : a)
      (xs : List a)
      (decision : Bool)
    : Equal Bool (keep x) decision
      → is_sorted a le (Cons a x xs)
      → Equal
        (List a)
        (filter a keep (Cons a x xs))
        (insert_kept a le x (filter a keep xs) decision) =
  match decision {
    True ↦
      λkept.
        λsorted_input.
          J
            (λchoice _.
              Equal
                (List a)
                (match choice {
                  True ↦ Cons a x (filter a keep xs);
                  False ↦ filter a keep xs
                })
                (insert a le x (filter a keep xs)))
            (sym
              (List a)
              (insert a le x (filter a keep xs))
              (Cons a x (filter a keep xs))
              (insert_starts_after
                a
                le
                x
                (filter a keep xs)
                (filter_starts_after a le le_trans keep x xs sorted_input)))
            (sym Bool (keep x) True kept);
    False ↦
      λdropped.
        λsorted_input.
          J
            (λchoice _.
              Equal
                (List a)
                (match choice {
                  True ↦ Cons a x (filter a keep xs);
                  False ↦ filter a keep xs
                })
                (filter a keep xs))
            Refl
            (sym Bool (keep x) False dropped)
  }

fn insert_kept
      (a : Type) (le : a → a → Bool) (x : a) (rest : List a) (decision : Bool)
    : List a =
  match decision {
    True ↦ insert a le x rest;
    False ↦ rest
  }

theorem window_keep_insert
      (a : Type) (le : a → a → Bool) (x : a) (h : a) (rest : List a) (decision : Bool)
    : Equal Bool (le x h) False
      → Equal
        (List a)
        (window_keep a h (insert a le x rest) decision)
        (insert a le x (window_keep a h rest decision)) =
  match decision {
    True ↦
      λlater.
        sym
          (List a)
          (insert a le x (Cons a h rest))
          (Cons a h (insert a le x rest))
          (insert_after_head a le x h rest later);
    False ↦ λlater. Refl
  }

theorem insert_after_head
      (a : Type) (le : a → a → Bool) (x : a) (h : a) (rest : List a)
    : Equal Bool (le x h) False
      → Equal (List a) (insert a le x (Cons a h rest)) (Cons a h (insert a le x rest)) =
  λlater.
    J
      (λchoice _.
        Equal
          (List a)
          (match choice {
            True ↦ Cons a x (Cons a h rest);
            False ↦ Cons a h (insert a le x rest)
          })
          (Cons a h (insert a le x rest)))
      Refl
      (sym Bool (le x h) False later)

theorem insert_starts_after
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : starts_after a le x xs → Equal (List a) (insert a le x xs) (Cons a x xs) =
  match xs {
    Nil ↦ λfirst. Refl;
    Cons y rest ↦
      λfirst.
        J
          (λchoice _.
            Equal
              (List a)
              (match choice {
                True ↦ Cons a x (Cons a y rest);
                False ↦ Cons a y (insert a le x rest)
              })
              (Cons a x (Cons a y rest)))
          Refl
          (sym Bool (le x y) True first)
  }

pub theorem trace_window_shift
      (p : Type) (k : Nat) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p (add lo k) (add hi k) (trace_shift p k tr))
        (trace_shift p k (trace_window p lo hi tr)) =
  match tr {
    Nil ↦ Proved;
    Cons e rest ↦
      window_shift_keep
        p
        k
        e
        (trace_window p (add lo k) (add hi k) (trace_shift p k rest))
        (trace_window p lo hi rest)
        (trace_window_shift p k lo hi rest)
        (event_in_window p (add lo k) (add hi k) (event_shift p k e))
        (event_in_window p lo hi e)
        (event_in_window_shift p k lo hi e)
  }

theorem event_in_window_shift
      (p : Type) (k : Nat) (lo : Nat) (hi : Nat) (e : Event p)
    : Equal Bool
        (event_in_window p (add lo k) (add hi k) (event_shift p k e))
        (event_in_window p lo hi e) =
  match e {
    MkEvent t x ↦
      trans
        Bool
        (bool_and (leq_nat (add lo k) (add t k)) (lt_nat (add t k) (add hi k)))
        (bool_and (leq_nat lo t) (lt_nat (add t k) (add hi k)))
        (bool_and (leq_nat lo t) (lt_nat t hi))
        (cong
          Bool
          Bool
          (leq_nat (add lo k) (add t k))
          (leq_nat lo t)
          (λlower. bool_and lower (lt_nat (add t k) (add hi k)))
          (leq_nat_add_right_equiv lo t k))
        (cong
          Bool
          Bool
          (lt_nat (add t k) (add hi k))
          (lt_nat t hi)
          (λupper. bool_and (leq_nat lo t) upper)
          ((proof add_cancel_r for lt_nat) t hi k))
  }

theorem window_shift_keep
      (p : Type)
      (k : Nat)
      (e : Event p)
      (shifted : List (Event p))
      (kept : List (Event p))
      (ih : Equal (List (Event p)) shifted (trace_shift p k kept))
      (shifted_decision : Bool)
      (decision : Bool)
    : Equal Bool shifted_decision decision
      → Equal
        (List (Event p))
        (window_keep (Event p) (event_shift p k e) shifted shifted_decision)
        (trace_shift p k (window_keep (Event p) e kept decision)) =
  match shifted_decision {
    True ↦
      match decision {
        True ↦
          λsame.
            cong
              (List (Event p))
              (List (Event p))
              shifted
              (trace_shift p k kept)
              (λtail. Cons (Event p) (event_shift p k e) tail)
              ih;
        False ↦ λsame. absurd same
      };
    False ↦
      match decision {
        True ↦ λsame. absurd same;
        False ↦ λsame. ih
      }
  }

pub theorem trace_shift_merge
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) (trace_shift p k ys)) =
  match xs {
    Nil ↦ Refl;
    Cons x xt ↦
      shift_merge_into
        p
        k
        x
        xt
        (trace_merge p xt)
        (trace_merge p (trace_shift p k xt))
        (λzs. trace_shift_merge p k xt zs)
        ys
  }

theorem shift_merge_into
      (p : Type)
      (k : Nat)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (shifted_rest : List (Event p) → List (Event p))
      (rest_shift : (zs : List (Event p))
        → Equal
        (List (Event p))
        (trace_shift p k (rest zs))
        (shifted_rest (trace_shift p k zs)))
      (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_into p x xt rest ys))
        (trace_merge_into
          p
          (event_shift p k x)
          (trace_shift p k xt)
          shifted_rest
          (trace_shift p k ys)) =
  match ys {
    Nil ↦ Refl;
    Cons y yt ↦
      shift_merge_step
        p
        k
        x
        xt
        rest
        shifted_rest
        y
        yt
        (rest_shift (Cons (Event p) y yt))
        (shift_merge_into p k x xt rest shifted_rest rest_shift yt)
        (event_before p (event_shift p k x) (event_shift p k y))
        (event_before p x y)
        (event_before_shift p k x y)
  }

theorem event_before_shift
      (p : Type) (k : Nat) (e : Event p) (f : Event p)
    : Equal Bool (event_before p (event_shift p k e) (event_shift p k f)) (event_before p e f) =
  match e {
    MkEvent t x ↦
      match f {
        MkEvent u y ↦ leq_nat_add_right_equiv t u k
      }
  }

fn merge_step
      (p : Type)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (y : Event p)
      (yt : List (Event p))
      (decision : Bool)
    : List (Event p) =
  match decision {
    True ↦ Cons (Event p) x (rest (Cons (Event p) y yt));
    False ↦ Cons (Event p) y (trace_merge_into p x xt rest yt)
  }

theorem shift_merge_step
      (p : Type)
      (k : Nat)
      (x : Event p)
      (xt : List (Event p))
      (rest : List (Event p) → List (Event p))
      (shifted_rest : List (Event p) → List (Event p))
      (y : Event p)
      (yt : List (Event p))
      (head_shift : Equal
        (List (Event p))
        (trace_shift p k (rest (Cons (Event p) y yt)))
        (shifted_rest (trace_shift p k (Cons (Event p) y yt))))
      (tail_shift : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_into p x xt rest yt))
        (trace_merge_into
          p
          (event_shift p k x)
          (trace_shift p k xt)
          shifted_rest
          (trace_shift p k yt)))
      (shifted_decision : Bool)
      (decision : Bool)
    : Equal Bool shifted_decision decision
      → Equal
        (List (Event p))
        (trace_shift p k (merge_step p x xt rest y yt decision))
        (merge_step
          p
          (event_shift p k x)
          (trace_shift p k xt)
          shifted_rest
          (event_shift p k y)
          (trace_shift p k yt)
          shifted_decision) =
  match shifted_decision {
    True ↦
      match decision {
        True ↦
          λsame.
            cong
              (List (Event p))
              (List (Event p))
              (trace_shift p k (rest (Cons (Event p) y yt)))
              (shifted_rest (trace_shift p k (Cons (Event p) y yt)))
              (λtail. Cons (Event p) (event_shift p k x) tail)
              head_shift;
        False ↦ λsame. absurd same
      };
    False ↦
      match decision {
        True ↦ λsame. absurd same;
        False ↦
          λsame.
            cong
              (List (Event p))
              (List (Event p))
              (trace_shift p k (trace_merge_into p x xt rest yt))
              (trace_merge_into
                p
                (event_shift p k x)
                (trace_shift p k xt)
                shifted_rest
                (trace_shift p k yt))
              (λtail. Cons (Event p) (event_shift p k y) tail)
              tail_shift
      }
  }

pub theorem trace_shift_merge_all
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  match traces {
    Nil ↦ Proved;
    Cons t rest ↦
      trans
        (List (Event p))
        (trace_shift p k (trace_merge p t (trace_merge_all p rest)))
        (trace_merge p (trace_shift p k t) (trace_shift p k (trace_merge_all p rest)))
        (trace_merge
          p
          (trace_shift p k t)
          (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) rest)))
        (trace_shift_merge p k t (trace_merge_all p rest))
        (cong
          (List (Event p))
          (List (Event p))
          (trace_shift p k (trace_merge_all p rest))
          (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) rest))
          (λzs. trace_merge p (trace_shift p k t) zs)
          (trace_shift_merge_all p k rest))
  }
```

## 3. Using it

The exported constructor lets an external client build two equal-time
events with different payloads. The left event is emitted first:

```ken example
const event_a : Event Bool = MkEvent Bool (Suc Zero) True

const event_b : Event Bool = MkEvent Bool (Suc Zero) False

theorem event_left_tie_example
    : Equal
        (List (Event Bool))
        (trace_merge
          Bool
          (Cons (Event Bool) event_a (Nil (Event Bool)))
          (Cons (Event Bool) event_b (Nil (Event Bool))))
        (Cons (Event Bool) event_a (Cons (Event Bool) event_b (Nil (Event Bool)))) =
  Refl
```

To split a half-open window, supply ordered-trace evidence and proofs of
`lo ≤ mid` and `mid ≤ hi`. The checked `trace_window_split` returns a
structural equality with the append of the two adjacent windows. An event
at `mid` belongs only to the right window; the
[closed split seed](../../../../conformance/stdlib/time-and-events/seed-window-adjacent-split.md)
shows both subwindows as nonempty lists.

## 4. Laws & proofs

`trace_window_shift` inducts on the trace. In the cons case, shifting the
head and both bounds preserves the inclusive lower and exclusive upper
tests by the two Nat Order cancellation laws. The resulting decision
equality rules out the mixed branches of `window_shift_keep`. If both
windows keep the head, the tail equality lifts under `Cons` with the
shifted head; if both skip it, the tail equality suffices.

`trace_shift_merge` inducts on the left trace. Its private merge lemma
inducts on the right trace and takes the remaining merge as a function,
with the left induction hypothesis stating that shifting commutes with
that function. Shifting both heads preserves their timestamp comparison,
so the two merges cannot choose different branches. Each matching branch
lifts the appropriate induction hypothesis under `Cons` with the same
shifted event, preserving payloads and left-first ties.

`trace_shift_merge_all` inducts on the list of traces. The empty batch
merges to the empty trace on both sides. In the cons case,
`trace_shift_merge` rewrites the shifted head merge into a merge of the
shifted head with the shifted merge of the remaining traces, and the
recursive call on the tail lifts under `cong` with that shifted head as the
fixed left argument. It needs no helper and no new import.

Filtering preserves order by transitivity of the timestamp comparison even
when intervening entries disappear. The generic sorted-filter proof and its
sorted-cons, head and tail bridges are reused from the collections provider.

Window membership reuses generic filter soundness and completeness from the
collections provider. Soundness projects an input-member witness and the
predicate fact, then separates the lower and strict upper timestamp bounds.
The filter evidence is shared rather than reproved for each projection.
Completeness joins the two bounds using checked Boolean conjunction and
applies generic filter completeness. Membership is Ω-valued even for a payload
without decidable equality; neither law requires the trace to be ordered.

The merge-order proof considers which input head precedes the other; totality
of natural-number order supplies the reverse comparison when the left
comparison is false. Head-order evidence is carried through recursive merge.

Occurrence count needs no ordering premise. Its induction splits on the two
head-comparison outcomes, using generic `count_cons` accounting. The private
right-addition shuffle inducts on one addend using the checked successor law;
the right-head count proof branches on the classifier and lifts its premise
through `Suc`. The classifier is arbitrary: it may ignore its query and need
not decide payload equality. The two-trace length law instead inducts on the
left trace directly. Its private `trace_merge_into_length` helper recurses on
the right trace; `trace_merge_into_length_cons` splits on `event_before` and
transports through either head choice. No event witness or ordering premise
is needed: length counts both copies when two input events coincide.

Window/merge distribution inducts over the left trace and carries a
right-trace induction in the private head-insertion case. Generic filtered
order preserves the comparison between a kept head and its tail, including
across discarded events. When the heads compare in the opposite direction,
that order evidence lets the right head lead both windowed arrangements.
The two input-order premises preserve the head comparisons; no ordering
premise is needed merely to compute either operation.

Merge membership instead needs no ordering premise. Three checked laws prove
that a member of the merge came from at least one input and that a member of
either input remains in the merge. Their private recursive helpers follow the
head-insertion branch for each input; a named comparison decision transports
membership through both Boolean outcomes. The proofs reuse the collections
provider's `list_elem_later` for a member behind a retained head, rather than
append laws for a merge that is not append in general. A private consequence combines
window-membership soundness with merge-membership soundness: a windowed-merge
member came from at least one input. It does not equate windowed lists for
unordered inputs or count duplicate occurrences.

Window composition combines two half-open predicates using the private
natural-order splits for `max` and `min`, then fuses the two filters over the
same input list. It needs neither ordering premises nor valid bounds. The
left empty-merge unit closes by reduction; the right unit exports the
existing checked induction rather than adding a second proof. The filter
fusion and natural-order split helpers remain private to this package.
The commutation proof applies fusion in both orders, rewrites the two
intersection bounds with public `max` and `min` commutativity, then reverses
the second fusion equality. It equates the resulting lists in their original
order without an ordering or range-validity premise, and needs no new helper.
Nested absorption fuses the two windows, then uses antisymmetry to reduce
both fused bounds to the inner bounds under the two nesting premises.

Merge associativity holds as structural equality for arbitrary traces,
not just `time_ordered` inputs. The proof compares current heads by
`event_before` and reuses the now-public `trace_merge_nil_right` plus
three private lemmas: `trace_merge_cons_left`, `trace_merge_cons_right`
and `trace_head_after_decide`. Its seven new support theorems are private.
For the cases in which neither of two heads leads, natural-time totality
and transitivity determine the same first event under either grouping.
A timestamp tie is taken from the left input in both groupings, so
the final list retains the same stored events in the same order.

The right-fold merge-all operation has an empty result for no input traces.
Its ordered law inducts over those traces and applies the checked two-way
merge-order law to the head and recursively ordered tail. Its complete law
carries membership in any input trace through `list_elem_head` or
`list_elem_later`; equality of a member trace is transported with `J` into
the Ω-valued event-membership goal. Its sound law eliminates the two-way
truncated membership choice into Ω and lifts either branch through public
list-append membership. The conclusion identifies a result member with the
flattened input traces via `list_concat`, without a new helper, ordering
premise, or public existential. The count law inducts over the trace list:
two-way `trace_merge_count` accounts for each head, the induction hypothesis
accounts for the rest, and Derived's public `list_append::count` relates the
result to `list_concat`. It preserves duplicate occurrences without ordering
or a new helper. The merge-all length law follows from the two-trace length
law and public `list_append::length`; its induction does not need a separate
helper or an ordered-input premise. The window-distribution law inducts on
the trace list. Each
step applies the two-way `trace_window_merge` with the head's ordering from
the premise and the merged tail's ordering from `trace_merge_all_ordered`,
then carries the induction hypothesis through `cong` and `trans`. The append
law inducts on the left list of traces, lifts the tail hypothesis under the
head merge with `cong`, then uses `sym` of unconditional `trace_merge_assoc`;
it needs no ordering premise. Soundness excludes added events, but ordered
and sound alone do not characterize this merge: a constant empty result
satisfies both while violating completeness.

`trace_merge_distinct_commute` requires each cross-trace pair of events to
have different timestamps: one time must be strictly earlier than the other.
The proof recurses over the left trace, then over the right trace when both
have heads. If `event_before` selects the left head, the distinct-time
premise makes the reverse head comparison false. The existing
`trace_merge_cons_left` and `trace_merge_cons_right` lemmas expose the same
left head on both sides, and the left-tail induction hypothesis equates the
remaining merges. If the comparison is false, `event_before_flip` selects
the right head in the swapped merge; the same head-insertion lemmas expose
that head, and the right-tail recursive case equates the remaining merges.
No ordering premise on either trace is needed.

When every left event is at or before every right event, merge equals
append, even if the individual traces are unordered. The checked
`trace_merge_separated` proof inducts on the left trace, using
`trace_merge_cons_left` to retain each head and `list_elem_later` to
restrict separation to the tail. A private helper obtains the head's
comparison with the first right event from the membership premise. Equal
timestamps satisfy separation; no `time_ordered` premise is needed.

The adjacent-window proof inducts on the ordered trace and splits on whether
the head time is below the midpoint. A head below it is kept by the whole
window exactly when kept by the left subwindow and never by the right;
`window_keep_append` carries the induction hypothesis. At or above the
midpoint, ordering forces the left subwindow empty and the whole window to
match the right. The nine split helpers remain private, and the theorem
requires both bound-order premises.

The split-length proof needs the two bound premises but not trace ordering.
It inducts on the input trace. Each head can contribute only to the left
count when its time is below the midpoint, or only to the right count
otherwise. Five private theorems implement the decision step, the two
count transports and the two below-midpoint window facts. No import is
added.

Windowing distributes over appending arbitrary traces, including unordered
traces and inverted window bounds. The checked `trace_window_append` proof
instantiates the collections provider's public `filter::append` law with the
half-open event predicate; no additional helper or import is needed.

Equal or inverted windows contain no events, even when the trace is unordered.
The proof inducts on the trace. For each head, a private decision lemma
examines the bound `lo ≤ time`: when true, transitivity of `hi ≤ lo ≤ time`
makes the strict upper test false; when false, the lower test already rejects
the event. Binding that decision and its equation before the case split lets
the proof remove the head with `window_keep` and reuse the induction hypothesis
for the tail. No trace-order premise or new import is needed.

The all-in-window identity inducts on the original trace, without ordering or
bound-order premises. The membership premise proves the head's actual window
predicate through `list_elem_head`; `cong` through private `window_keep` retains
that head. `list_elem_later` restricts the premise to the recursive tail, and
congruence under `Cons` preserves its order and duplicate occurrences. Only
the public Derived membership lemmas are newly reused; `window_keep` stays
private and no additional proof helper is needed.

The no-member window law also inducts on the original trace. Its quantified
premise excludes the head via `list_elem_head`; `cong` through `window_keep`
removes it. `list_elem_later` restricts the premise to the tail, whose
induction hypothesis closes the empty-list equality. Neither ordering nor
inverted bounds are required.

Merging one event into any trace gives the same list as `insert` with
`event_before`. Both compare the incoming event with the current head.
The private cons proof transports along that comparison: when true, both
put the incoming event first and leave the right trace untouched; when false,
both keep the head and the induction hypothesis equates the tails. The two
operations agree even on unordered input; insertion into an unordered trace
need not produce an ordered result.

Map `event_singleton p` over a trace and merge the resulting batch to get
`sort` with `event_before`. The inductive step uses the insert law for the
head and lifts the tail equality through `insert`. The resulting equality
transports Derived's sort proofs, including orderedness, permutation and
stability. In particular, events with the same timestamp retain their order
in the original trace, regardless of payload.

Merging two time-ordered traces gives exactly the sort of their append, not
necessarily the append itself. For equal timestamps, events from the left
trace come before events from the right, and each trace keeps its own tie
order. The structural equality lets a client use Derived's sort laws on the
merge result.

The proof inducts on the left trace, keeping the right trace fixed. When the
left trace is empty, the public fixed-point law `trace_ordered_sort_fixed`
shows that sorting the already ordered right trace leaves it unchanged.
In the step, the ordered left head merges unchanged with its own tail.
Associativity moves that head, as a singleton, outside the merge of the
left tail with the right trace.
The singleton-insertion law turns that outer merge into an insertion; the
induction hypothesis identifies the inner merge with the sort of the left
tail appended to the right trace.

When every batch is time-ordered, merging the list of batches gives exactly
the sort of their concatenation. The step case merges the head batch with
the ordered merge of the rest, so the two-trace equation gives the sort of
their append, and the induction hypothesis identifies the merged rest with
the sort of the rest's concatenation. A private helper shows that sorting
`xs` appended to an ordered list equal to `sort ys` is sorting `xs` appended
to `ys`: insertion recurses over `xs`, and at the end sorting the ordered
list leaves it unchanged. A single unordered batch shows that the premise
is needed.

### Windowing and sorting

`trace_window_sort` equates the window of a sorted trace with the sort of
that window. The lists are structurally equal, including the order of events
with tied timestamps. The law takes no ordering or bound premise. It does
not equate the window of a sorted trace with the window of the original
trace, which can retain events in a different order.

The proof inducts on the input trace. For a cons, the sorted tail allows
filtering to commute with insertion: insert the new event into the filtered
tail if it is in the window, and leave that tail alone otherwise. When
filtering drops a head that the new event precedes, transitivity shows that
the new event also precedes the surviving tail. The induction hypothesis
then identifies the filtered sorted tail with the sort of the filtered tail.

### Sorting twice

`trace_ordered_sort_fixed` says that sorting a time-ordered trace returns
exactly the same events in the same order, including ties. The proof inducts
on the trace: the induction hypothesis removes the sort on the ordered tail,
and singleton insertion reduces to a merge that keeps the ordered head
first. The ordering premise matters: sorting a trace with timestamps
`[3, 1]` gives `[1, 3]`, not the original trace.

`trace_sort_idempotent` needs no premise. The first sort produces an ordered
trace, so the fixed-point law shows that the second sort changes nothing.

### Merging sorted traces

`trace_merge_sorted_sort` identifies the merge of two separately sorted
traces with the stable sort of their append. The original traces can be in
any order. At equal timestamps, the merge takes events from the left trace
first. Sorting the append preserves that same order because the left
trace's events precede the right trace's events in the input to the sort.

The proof inducts on the left trace. With an empty left trace, both sides
reduce to the sorted right trace. Otherwise, read insertion of the left head
as a singleton merge using `trace_merge_single_insert`. Reassociate with
`trace_merge_assoc` to merge the sorted left tail with the sorted right
trace first. Turn the singleton merge back into insertion and lift the
induction hypothesis through that insertion. The ordered merge law is not
needed.

`trace_merge_all_sorted_sort` generalizes this to any list of traces, without
an ordering premise: sort each batch before merging, or concatenate the
batches and sort once. At equal timestamps, an event from an earlier batch
precedes one from a later batch. The proof inducts on the batches. In the
`Cons` arm, the induction hypothesis rewrites the merged rest to the sort of
its concatenation under `trace_merge` with the sorted head. The two-trace
law then identifies that merge with the sort of the head appended to the
concatenation of the rest.

## 5. Design notes

`time_ordered` is a proposition over a plain list, not a field of `Event` or
of a separate trace wrapper. Unordered inputs remain legal; only the
order-preservation laws ask for ordered inputs. The timestamp order is
non-decreasing, admitting tied events. `trace_window` is half-open; its checked
empty-window law covers equal and inverted bounds on every finite trace.
Membership in a window supplies two separate facts: its timestamp meets the
inclusive lower and strict upper bound. The merge's tie rule is part of its
computation, not a consequence of the count law. A right fold carries that
left bias across ordered input traces: an earlier trace wins an equal-time
tie against a later trace, without deduplication. No clock, duration, signed
time, infinite stream, or causality property is provided here. Membership
claims occurrence without counting duplicates; the separate count law concerns
merging, not window multiplicity.

## 6. References

- **Wikipedia** — [Merge algorithm](https://en.wikipedia.org/wiki/Merge_algorithm)
  — orientation on merging two already ordered inputs; this package also
  defines a result for unordered inputs by comparing current heads.
- **Ken specification** —
  [Finite event traces](../../../../spec/50-stdlib/69-time-and-events.md)
  — the carrier, half-open boundary, left-bias and checked law contracts.
- **Collections provider** —
  [Derived collections](../../Data/Collections/Derived.ken.md)
  — generic filtering, list membership, sorted bridges and counting.

## 7. Trust & derivation

1. **Public API.** `Event`, `MkEvent`, its two projections, the time
   comparison, ordering predicate, window predicate, `trace_window`,
   `trace_merge`, `trace_merge_all`, `event_singleton`, `event_shift`,
   `trace_shift`, and forty-four checked laws form the package surface.
   The eleven public functions include the two shift operations; the
   other nine retain their types.
2. **Source map.** [Definition](#2-definition) contains every public
   declaration and private support; [Using it](#3-using-it) shows an
   observable tie; [Laws & proofs](#4-laws--proofs) traces the proof families.
3. **Derivation.** `Nat` and `List` are existing carriers; windowing uses the
   derived `filter`; merging is structurally recursive on two lists; count
   preservation uses derived `count` and checked addition laws. Length
   preservation uses direct induction over trace merge and the collections
   provider's public `list_append::length`, without requiring an event witness.
   The window-sort proof uses a generic filter-over-insert step and two
   generic insert views proved privately here: Derived exports no equivalent.
   `insert_after_head` and `insert_starts_after` duplicate the statements
   of Derived's private `derived_insert_cons_false` and
   `derived_insert_head_ordered`, respectively. Moving or promoting these
   generic facts is a separate factoring decision.
   Window membership instantiates its two generic filter proofs and projects
   both half-open timestamp bounds. Window/merge distribution also uses
   the public filtered-head-order proof from the collections provider.
   Merge membership reuses `list_elem_later` and ordinary truncated `Or`;
   merge-all reuses the two-way order and membership laws, Derived
   `list_elem_head`/`list_elem_later`, `list_concat`, append membership,
   and Ω-valued `J` transport. The count proof composes checked
   `trace_merge_count` with public `list_append::count`. The length proof
   composes checked `trace_merge_length` with public `list_append::length`;
   the two-trace proof uses private `trace_merge_into_length` and
   `trace_merge_into_length_cons`. The window law reuses
   `trace_window_merge` and `trace_merge_all_ordered`, with `map` as the
   sole new Derived import; these seven merge-all proofs add no helper.
   The append proof also reuses public `trace_merge_assoc` without ordering.
   Distinct-time commutation recurses over both trace tails: the pairwise
   premise rules out a reverse head tie in the True case; the False case
   uses `event_before_flip`. Existing head-insertion lemmas align the chosen
   heads, and the corresponding left- or right-tail recursion closes the
   remaining equality without an ordered-input premise. Its two recursion
   helpers and timestamp lemma remain private.
   The one-way window-of-merge consequence composes the two checked soundness
   laws and remains private. Window composition reuses checked natural-order
   `max`/`min` bounds and structurally fuses generic list filters. Window
   commutation reuses fusion in both orders and the public commutativity
   proofs for `max` and `min`, with no new helper. Nested absorption uses
   `trace_window_window` and the existing Nat order proofs for the fused
   bounds, with no new helper or import. Both merge units use the original
   merge operation; the right unit reuses its existing
   induction, now public under the same name. Merge associativity uses that
   public right unit and the three private head-selection lemmas, with seven
   new private support theorems; it needs no ordered-input premise. A
   separated merge reuses `list_elem_head` and `list_elem_later` for its
   quantified cross-trace premise and private head-comparison helper; it
   needs no ordered-input premise. The adjacent-window split reuses the
   checked `list_append` provider and nine new private proof helpers under
   ordered-trace and bound-order premises. The split-length law reuses
   `window_keep` and the split's bound lemmas, with five private helpers
   and no import or trace-order premise.
   Window append reuses the public `filter::append` proof from Derived with
   the existing event predicate, without a new helper or import. The
   inverted-window proof reuses `event_in_window_past`, `window_keep` and
   checked natural-order transitivity. Its decision helper stays private.
   The all-in-window identity reuses `window_keep` and public Derived
   `list_elem_head`/`list_elem_later`, without a new helper or ordering premise.
   The no-member law reuses those same lemmas and `window_keep` to delete
   each missed head, without an additional helper or import. The singleton
   laws reuse Derived's `insert`, `sort` and `map`; only the cons-case proof
   `trace_merge_single_insert_cons` is private. Neither law takes a premise.
   The ordered merge equation reuses singleton insertion, merge
   associativity, and ordered left-head selection. Its former helper,
   `trace_ordered_sort_fixed`, is now the public fixed-point law. Idempotence
   applies that fixed point to the sorted output, with Derived's sortedness
   proof for `sort` and natural-order totality on event times. Neither law
   adds a helper or import. Derived's generic fixed point is now the
   public `sort::sorted_fixed`. EventTrace retains its own fixed-point proof.
   The list form `trace_merge_all_ordered_sort` inducts on the batches,
   reuses the two-trace equation and `trace_merge_all_ordered`, and replaces
   the sorted merge of the remaining batches by the sort of their
   concatenation through its sole new helper, the private
   `trace_sort_append_sorted_suffix`; no new import is needed.
   The premise-free batch law reuses `trace_merge_sorted_sort` without a
   new helper or import.
   The shift law uses Nat Order's `leq_nat_add_right_equiv` and
   `lt_nat::add_cancel_r`; importing `lt_nat` supplies the attached proof.
   The shift/merge law reuses `leq_nat_add_right_equiv` through the private
   `event_before_shift`, with no new import.
4. **Trusted-base delta.** Zero: all forty-four exported laws have checked
   proof bodies, and this package adds no `Axiom` or primitive. Imported
   logical, numeric and collection providers retain their inherited trust.
5. **Validation.** The
   [trace seed](../../../../conformance/stdlib/time-and-events/seed-event-trace.md),
   [window-membership seed](../../../../conformance/stdlib/time-and-events/seed-window-membership.md),
   [distribution seed](../../../../conformance/stdlib/time-and-events/seed-window-merge-distribution.md),
   [merge-membership seed](../../../../conformance/stdlib/time-and-events/seed-merge-membership.md),
   [composition seed](../../../../conformance/stdlib/time-and-events/seed-window-composition.md),
   [associativity seed](../../../../conformance/stdlib/time-and-events/seed-merge-associativity.md),
   [adjacent-split seed](../../../../conformance/stdlib/time-and-events/seed-window-adjacent-split.md),
   [separated-merge seed](../../../../conformance/stdlib/time-and-events/seed-merge-separated-append.md),
   [window-append seed](../../../../conformance/stdlib/time-and-events/seed-window-append-distribution.md)
   and [commutation seed](../../../../conformance/stdlib/time-and-events/seed-window-commutation.md)
   supply independent closed values and refused claims; these clients
   complement, not replace, the generic proofs. The all-in-window
   [seed](../../../../conformance/stdlib/time-and-events/seed-window-all-identity.md)
   is authored but has not been Ken-checked or officially conformance-run.
   Package tests run the merge-membership and composition seeds, including
   their pinned refusals.
   The adjacent-split package test root-loads the checked generic law,
   accepts the complete seed and refuses its isolated swapped claim.
   The `cat_time_window_append` package test checks the §8 law and the
   complete accepted window-append seed with both isolated swapped refusals.
   The `cat_time_inverted_window_empty` package test exercises the generic
   empty-window law, closed equal and inverted bounds on ordered and unordered
   traces, and a nonempty-window refusal with a same-form accepted control.
   This package-owned fixture is not the separately owned conformance seed.
   The `cat_time_window_all_identity` package test applies the generic §10
   theorem to an open membership premise, then accepts a closed all-in-window
   trace and refuses the shorter window's false identity claim at its own
   `Refl`. Its fixture is separate from the authored §10 conformance seed and
   does not replace the generic checked proof. The
   `cat_time_window_none_empty` package test checks the new generic law,
   exact trusted GlobalId identities, and a closed miss premise that accepts
   `[2, 5)` but rejects `[1, 5)` at the time-1 event's proof arm. It is not
   the separately owned conformance seed. The
   `cat_time_window_commutation` test imports the generic §11 law, measures
   trusted GlobalId identities, checks the complete accepted commutation seed
   and refuses its isolated dropped-inner-window claim at its own `Refl`.
   The `cat_time_window_nested_absorb` test checks the generic §28 law and
   its trust delta, accepts the complete [nested-absorption seed], and
   refuses the non-nested twin at its own `Refl`.
   The `cat_time_window_split_length` test checks the §29 law, trust identity
   equality, the unordered count and list controls, and the false count
   when `mid > hi`. It also probes the open goal with `Refl` and `Proved`.
   The `cat_time_merge_separated_append` package test checks the generic
   separated-merge law, its private helper and complete accepted seed; a
   same-form separated `Refl` control accepts while an isolated interleaved
   `Refl` claim refuses. The `cat_time_trace_merge_all` package test checks
   all three open laws and the right fold at zero new trust; its closed client
   checks Nil, three-trace interleaving, an earlier-trace tie and both
   membership laws, while an unordered middle trace refuses at its false
   ordering premise. The `cat_time_window_merge_all` package test applies the
   open window law at zero added trust, checks a three-trace window both by
   value and by law, and refuses the same-form claim with an unordered head or
   tail after each corresponding pair of closed value controls. The
   `cat_time_merge_all_append` package test checks the generic batch law,
   closed interleaving by value and by law, and the isolated false append
   claim after a fresh accepted prefix. The merge-length seed distinguishes
   unordered, duplicate and empty-containing batches. The
   `cat_time_merge_length` package test checks both open length laws, these
   closed values, and an isolated false one-occurrence claim for a duplicate
   merge. The `cat_time_merge_singletons_sort` package test compares exact
   trust identities, uses both open equations to transport orderedness,
   and refuses the swapped tie-order claim after checking the accepted
   order. The [ordered merge seed](../../../../conformance/stdlib/time-and-events/seed-trace-merge-ordered-sort.md)
   uses the new equation to obtain the interleaved list and refuses the plain
   append in the same proof form. Separate package controls check left-first
   ties and distinguish the two ordering premises. The [ordered batches seed]
   uses the list equation to obtain the sorted interleaving and refuses the
   plain concatenation in the same proof form. The
   `cat_time_merge_all_ordered_sort` package test checks those cases, the open
   law and its trust boundary, and the premise-free failure for a single
   descending batch. The [window-sort seed] uses `trace_window_sort` on an
   open trace and refuses the equation that drops the sort on the right.
   The `cat_time_window_sort` package test checks these actual seed fences,
   verifies that computation alone cannot close the open equation, and
   checks a closed usage example that can compute without the law. The
   [sort-idempotence seed] applies both public sort laws to open traces.
   The `cat_time_sort_idempotent` package test checks the two open rows,
   their computation-only refusals, the isolated premise-free identity
   refusal, and the closed `[3, 1]` reorder control. It also checks both
   public imports and the remaining private suffix helper. The
   [sorted merge seed] and its package test check the open law and refuse
   the swapped append after computing the two different tie orders.
   The [shift/merge seed] applies the law to open inputs and distinguishes
   shifting both inputs from shifting just one. Its package test checks
   those clients and controls.
   These package tests are not conformance-runner execution.

[nested-absorption seed]: ../../../../conformance/stdlib/time-and-events/seed-window-nested-absorb.md
[sorted merge seed]: ../../../../conformance/stdlib/time-and-events/seed-trace-merge-sorted-sort.md
[sort-idempotence seed]: ../../../../conformance/stdlib/time-and-events/seed-trace-sort-idempotent.md
[ordered batches seed]: ../../../../conformance/stdlib/time-and-events/seed-trace-merge-all-ordered-sort.md
[window-sort seed]: ../../../../conformance/stdlib/time-and-events/seed-trace-window-sort-commute.md
[shift/merge seed]: ../../../../conformance/stdlib/time-and-events/seed-trace-shift-merge.md
