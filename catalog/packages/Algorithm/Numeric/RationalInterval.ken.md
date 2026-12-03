# Exact rational intervals

Closed intervals with exact non-negative rational endpoints provide total
membership, endpoint arithmetic, hull, intersection and endpoint-wise inclusion
with checked containment and isotonicity.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Rational intervals bound uncertain non-negative values without approximating
them as floating-point numbers. Each endpoint retains its rational spelling;
membership compares values through rational order. The carrier has no proof
field imposing a sorted pair, so an inverted interval represents an empty set
of members while remaining a valid input to total endpoint arithmetic, hull
and intersection. `interval_inside` compares inner endpoints to outer endpoints
without requiring either interval to contain a member.

## 2. Definition

`Interval` holds two rational values and exports `MkInterval` so clients can
construct boxes directly. The arithmetic and point laws, together with
membership transport across rational-value equivalence, lead the checked
source; their operations follow. The width operation and eleven checked laws,
including `interval_width_add_point`, `interval_width_mul_point`,
`interval_width_mul`, `interval_width_inside`, `interval_width_bounds_sub`,
`interval_width_zero_equiv`, `interval_width_inverted`, `interval_split_width`
and `interval_width_hull`, use Rational's truncated subtraction, not a
subtraction of intervals. The checked inverted-emptiness and two
ordered-endpoint membership laws make the endpoint boundary explicit.
Enclosure uses both membership premises and the checked Rational monotonicity
laws. Hull and intersection select stored
endpoint values using Rational's min/max operations; their four further laws
establish containment without assuming either input has ordered endpoints.
The endpoint-inclusion operation and its nine checked laws follow the §1–2
proofs; neither the operation nor its laws assumes sorted endpoints. Two
endpoint antisymmetry laws turn mutual inclusion into rational-value
equivalence at both stored endpoints, without requiring sorted intervals.
Four further checked laws establish distributivity and factoring by
endpoint-value inclusion on both sides of multiplication. Five more checked
laws establish transitivity of inclusion and operand-swap inclusion for addition,
multiplication, hull and intersection. Four further checked laws establish
both regroupings of addition and multiplication by mutual inclusion. Two
more checked laws give the least outer bound of a hull and the greatest
inner bound of an intersection, including inverted intervals. Four additional
laws regroup hull and intersection in both directions by endpoint inclusion.
Four further laws place an interval inside its sum with the point zero and its
product with the point one, and conversely, including inverted intervals. Two
additional laws prove that the product with left point zero lies inside point
zero and vice versa, including for inverted intervals.

```ken
import Core.Logic.Conjunction (And, and_intro)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_eq_from_iff, leq_nat)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order (sub, leq_nat_mul_right_cancel)

import Core.Logic.Transport (sym, trans, cong)

import Core.Logic.Or (Or, Inl, Inr)

import Data.Numeric.Rational
  (Rational,
    MkRational,
    numerator,
    denominator,
    rational_add,
    rational_sub,
    rational_mul,
    rational_leq,
    rational_equiv,
    rational_add_mono,
    rational_sub_mono,
    rational_add_cancel_r,
    rational_mul_mono,
    rational_min,
    rational_max,
    rational_zero,
    rational_one)

pub data Interval : Type where {
  MkInterval : (lo : Rational) → (hi : Rational) → Interval
}

export MkInterval

pub theorem interval_add_encloses
      (i : Interval) (j : Interval) (x : Rational) (y : Rational)
    : IsTrue (interval_contains i x)
      → IsTrue (interval_contains j y)
      → IsTrue (interval_contains (interval_add i j) (rational_add x y)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          λhx.
            λhy.
              (proof intro for bool_and)
                (rational_leq (rational_add a c) (rational_add x y))
                (rational_leq (rational_add x y) (rational_add b d))
                (rational_add_mono
                  a
                  x
                  c
                  y
                  ((proof left for bool_and) (rational_leq a x) (rational_leq x b) hx)
                  ((proof left for bool_and) (rational_leq c y) (rational_leq y d) hy))
                (rational_add_mono
                  x
                  b
                  y
                  d
                  ((proof right for bool_and) (rational_leq a x) (rational_leq x b) hx)
                  ((proof right for bool_and) (rational_leq c y) (rational_leq y d) hy))
      }
  }

pub theorem interval_mul_encloses
      (i : Interval) (j : Interval) (x : Rational) (y : Rational)
    : IsTrue (interval_contains i x)
      → IsTrue (interval_contains j y)
      → IsTrue (interval_contains (interval_mul i j) (rational_mul x y)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          λhx.
            λhy.
              (proof intro for bool_and)
                (rational_leq (rational_mul a c) (rational_mul x y))
                (rational_leq (rational_mul x y) (rational_mul b d))
                (rational_mul_mono
                  a
                  x
                  c
                  y
                  ((proof left for bool_and) (rational_leq a x) (rational_leq x b) hx)
                  ((proof left for bool_and) (rational_leq c y) (rational_leq y d) hy))
                (rational_mul_mono
                  x
                  b
                  y
                  d
                  ((proof right for bool_and) (rational_leq a x) (rational_leq x b) hx)
                  ((proof right for bool_and) (rational_leq c y) (rational_leq y d) hy))
      }
  }

pub theorem interval_point_contains
      (x : Rational)
    : IsTrue (interval_contains (interval_point x) x) =
  (proof intro for bool_and)
    (rational_leq x x)
    (rational_leq x x)
    ((proof refl for rational_leq) x)
    ((proof refl for rational_leq) x)

pub theorem interval_point_sound
      (x : Rational) (y : Rational)
    : IsTrue (interval_contains (interval_point x) y) → rational_equiv x y =
  λh.
    (proof antisym for rational_leq)
      x
      y
      ((proof left for bool_and) (rational_leq x y) (rational_leq y x) h)
      ((proof right for bool_and) (rational_leq x y) (rational_leq y x) h)

pub theorem interval_contains_respects_equiv
      (i : Interval) (x : Rational) (y : Rational)
    : rational_equiv x y → IsTrue (interval_contains i x) → IsTrue (interval_contains i y) =
  match i {
    MkInterval lo hi ↦
      λhxy.
        λhx.
          (proof intro for bool_and)
            (rational_leq lo y)
            (rational_leq y hi)
            (trans
              Bool
              (rational_leq lo y)
              (rational_leq lo x)
              True
              (sym
                Bool
                (rational_leq lo x)
                (rational_leq lo y)
                ((proof respect for rational_leq)
                  lo
                  lo
                  x
                  y
                  ((proof refl for rational_equiv) lo)
                  hxy))
              ((proof left for bool_and) (rational_leq lo x) (rational_leq x hi) hx))
            (trans
              Bool
              (rational_leq y hi)
              (rational_leq x hi)
              True
              (sym
                Bool
                (rational_leq x hi)
                (rational_leq y hi)
                ((proof respect for rational_leq)
                  x
                  y
                  hi
                  hi
                  hxy
                  ((proof refl for rational_equiv) hi)))
              ((proof right for bool_and) (rational_leq lo x) (rational_leq x hi) hx))
  }

pub theorem interval_inverted_empty
      (lo : Rational) (hi : Rational) (x : Rational)
    : Equal Bool (rational_leq lo hi) False
      → IsTrue (interval_contains (MkInterval lo hi) x)
      → Bottom =
  λinverted.
    λmember.
      trans
        Bool
        False
        (rational_leq lo hi)
        True
        (sym Bool (rational_leq lo hi) False inverted)
        ((proof trans for rational_leq)
          lo
          x
          hi
          ((proof left for bool_and) (rational_leq lo x) (rational_leq x hi) member)
          ((proof right for bool_and) (rational_leq lo x) (rational_leq x hi) member))

pub theorem interval_ordered_contains_lo
      (lo : Rational) (hi : Rational)
    : IsTrue (rational_leq lo hi) → IsTrue (interval_contains (MkInterval lo hi) lo) =
  λordered.
    (proof intro for bool_and)
      (rational_leq lo lo)
      (rational_leq lo hi)
      ((proof refl for rational_leq) lo)
      ordered

pub theorem interval_ordered_contains_hi
      (lo : Rational) (hi : Rational)
    : IsTrue (rational_leq lo hi) → IsTrue (interval_contains (MkInterval lo hi) hi) =
  λordered.
    (proof intro for bool_and)
      (rational_leq lo hi)
      (rational_leq hi hi)
      ordered
      ((proof refl for rational_leq) hi)

pub theorem interval_add_point
      (x : Rational) (y : Rational)
    : Equal Interval
        (interval_add (interval_point x) (interval_point y))
        (interval_point (rational_add x y)) =
  Refl

pub theorem interval_mul_point
      (x : Rational) (y : Rational)
    : Equal Interval
        (interval_mul (interval_point x) (interval_point y))
        (interval_point (rational_mul x y)) =
  Refl

pub theorem interval_add_point_exact
      (i : Interval) (t : Rational) (x : Rational)
    : Equal Bool
        (interval_contains (interval_add i (interval_point t)) (rational_add x t))
        (interval_contains i x) =
  match i {
    MkInterval lo hi ↦
      trans
        Bool
        (bool_and
          (rational_leq (rational_add lo t) (rational_add x t))
          (rational_leq (rational_add x t) (rational_add hi t)))
        (bool_and (rational_leq lo x) (rational_leq (rational_add x t) (rational_add hi t)))
        (bool_and (rational_leq lo x) (rational_leq x hi))
        (cong
          Bool
          Bool
          (rational_leq (rational_add lo t) (rational_add x t))
          (rational_leq lo x)
          (λlower. bool_and lower (rational_leq (rational_add x t) (rational_add hi t)))
          (rational_add_leq_shift lo x t))
        (cong
          Bool
          Bool
          (rational_leq (rational_add x t) (rational_add hi t))
          (rational_leq x hi)
          (λupper. bool_and (rational_leq lo x) upper)
          (rational_add_leq_shift x hi t))
  }

pub theorem interval_mul_point_exact
      (i : Interval) (t : Rational) (x : Rational)
    : IsTrue (leq_nat (Suc Zero) (numerator t))
      → Equal Bool
        (interval_contains (interval_mul i (interval_point t)) (rational_mul x t))
        (interval_contains i x) =
  match i {
    MkInterval lo hi ↦
      λpositive.
        trans
          Bool
          (bool_and
            (rational_leq (rational_mul lo t) (rational_mul x t))
            (rational_leq (rational_mul x t) (rational_mul hi t)))
          (bool_and (rational_leq lo x) (rational_leq (rational_mul x t) (rational_mul hi t)))
          (bool_and (rational_leq lo x) (rational_leq x hi))
          (cong
            Bool
            Bool
            (rational_leq (rational_mul lo t) (rational_mul x t))
            (rational_leq lo x)
            (λlower. bool_and lower (rational_leq (rational_mul x t) (rational_mul hi t)))
            (rational_mul_leq_scale lo x t positive))
          (cong
            Bool
            Bool
            (rational_leq (rational_mul x t) (rational_mul hi t))
            (rational_leq x hi)
            (λupper. bool_and (rational_leq lo x) upper)
            (rational_mul_leq_scale x hi t positive))
  }

pub theorem interval_width_point
      (x : Rational)
    : rational_equiv (interval_width (interval_point x)) rational_zero =
  (proof self_is_zero for rational_sub) x

pub theorem interval_width_add
      (lo1 : Rational) (hi1 : Rational) (lo2 : Rational) (hi2 : Rational)
    : IsTrue (rational_leq lo1 hi1)
      → IsTrue (rational_leq lo2 hi2)
      → rational_equiv
        (interval_width (interval_add (MkInterval lo1 hi1) (MkInterval lo2 hi2)))
        (rational_add
          (interval_width (MkInterval lo1 hi1))
          (interval_width (MkInterval lo2 hi2))) =
  (proof add_distrib for rational_sub) hi1 lo1 hi2 lo2

pub theorem interval_width_add_point
      (i : Interval) (t : Rational)
    : rational_equiv (interval_width (interval_add i (interval_point t))) (interval_width i) =
  match i {
    MkInterval lo hi ↦ rational_sub_add_shift hi lo t (rational_leq lo hi) Refl
  }

pub theorem interval_width_mul
      (lo1 : Rational) (hi1 : Rational) (lo2 : Rational) (hi2 : Rational)
    : IsTrue (rational_leq lo1 hi1)
      → IsTrue (rational_leq lo2 hi2)
      → rational_equiv
        (interval_width (interval_mul (MkInterval lo1 hi1) (MkInterval lo2 hi2)))
        (rational_add
          (rational_mul hi1 (interval_width (MkInterval lo2 hi2)))
          (rational_mul lo2 (interval_width (MkInterval lo1 hi1)))) =
  λfirst_ordered.
    λsecond_ordered.
      let
        low = rational_mul lo1 lo2;
        high = rational_mul hi1 hi2;
        first_width = rational_sub hi1 lo1;
        second_width = rational_sub hi2 lo2;
        product_width = rational_sub high low;
        high_share = rational_mul hi1 second_width;
        low_share = rational_mul lo2 first_width;
        shares = rational_add high_share low_share;
        width_cancel : rational_equiv (rational_add product_width low) high =
          (proof add_cancel for rational_sub)
            high
            low
            (rational_mul_mono lo1 hi1 lo2 hi2 first_ordered second_ordered);
        low_share_cancel : rational_equiv (rational_add low_share low) (rational_mul lo2 hi1) =
          (proof trans for rational_equiv)
            (rational_add low_share low)
            (rational_add low_share (rational_mul lo2 lo1))
            (rational_mul lo2 hi1)
            ((proof respect for rational_add)
              low_share
              low_share
              low
              (rational_mul lo2 lo1)
              ((proof refl for rational_equiv) low_share)
              ((proof comm for rational_mul) lo1 lo2))
            ((proof trans for rational_equiv)
              (rational_add low_share (rational_mul lo2 lo1))
              (rational_mul lo2 (rational_add first_width lo1))
              (rational_mul lo2 hi1)
              ((proof sym for rational_equiv)
                (rational_mul lo2 (rational_add first_width lo1))
                (rational_add low_share (rational_mul lo2 lo1))
                ((proof distrib_l for rational_mul) lo2 first_width lo1))
              ((proof respect for rational_mul)
                lo2
                lo2
                (rational_add first_width lo1)
                hi1
                ((proof refl for rational_equiv) lo2)
                ((proof add_cancel for rational_sub) hi1 lo1 first_ordered)));
        shares_cancel : rational_equiv (rational_add shares low) high =
          (proof trans for rational_equiv)
            (rational_add shares low)
            (rational_add high_share (rational_add low_share low))
            high
            ((proof sym for rational_equiv)
              (rational_add high_share (rational_add low_share low))
              (rational_add (rational_add high_share low_share) low)
              ((proof assoc for rational_add) high_share low_share low))
            ((proof trans for rational_equiv)
              (rational_add high_share (rational_add low_share low))
              (rational_add high_share (rational_mul hi1 lo2))
              high
              ((proof respect for rational_add)
                high_share
                high_share
                (rational_add low_share low)
                (rational_mul hi1 lo2)
                ((proof refl for rational_equiv) high_share)
                ((proof trans for rational_equiv)
                  (rational_add low_share low)
                  (rational_mul lo2 hi1)
                  (rational_mul hi1 lo2)
                  low_share_cancel
                  ((proof comm for rational_mul) lo2 hi1)))
              ((proof trans for rational_equiv)
                (rational_add high_share (rational_mul hi1 lo2))
                (rational_mul hi1 (rational_add second_width lo2))
                high
                ((proof sym for rational_equiv)
                  (rational_mul hi1 (rational_add second_width lo2))
                  (rational_add high_share (rational_mul hi1 lo2))
                  ((proof distrib_l for rational_mul) hi1 second_width lo2))
                ((proof respect for rational_mul)
                  hi1
                  hi1
                  (rational_add second_width lo2)
                  hi2
                  ((proof refl for rational_equiv) hi1)
                  ((proof add_cancel for rational_sub) hi2 lo2 second_ordered))));
        same_after_low : rational_equiv
          (rational_add product_width low)
          (rational_add shares low) =
          (proof trans for rational_equiv)
            (rational_add product_width low)
            high
            (rational_add shares low)
            width_cancel
            ((proof sym for rational_equiv) (rational_add shares low) high shares_cancel)
      in
        rational_add_cancel_r product_width shares low same_after_low

pub theorem interval_width_mul_point
      (i : Interval) (t : Rational)
    : rational_equiv
        (interval_width (interval_mul i (interval_point t)))
        (rational_mul (interval_width i) t) =
  match i {
    MkInterval lo hi ↦ rational_sub_mul_scale hi lo t (rational_leq lo hi) Refl
  }

pub theorem interval_width_bounds_sub
      (i : Interval) (x : Rational) (y : Rational)
    : IsTrue (interval_contains i x)
      → IsTrue (interval_contains i y)
      → IsTrue (rational_leq (rational_sub y x) (interval_width i)) =
  match i {
    MkInterval lo hi ↦
      λhx.
        λhy.
          rational_sub_mono
            y
            hi
            x
            lo
            ((proof right for bool_and) (rational_leq lo y) (rational_leq y hi) hy)
            ((proof left for bool_and) (rational_leq lo x) (rational_leq x hi) hx)
  }

pub theorem interval_width_zero_equiv
      (i : Interval) (x : Rational) (y : Rational)
    : rational_equiv (interval_width i) rational_zero
      → IsTrue (interval_contains i x)
      → IsTrue (interval_contains i y)
      → rational_equiv x y =
  λzero_width.
    λhx.
      λhy.
        let width_leq_zero : IsTrue (rational_leq (interval_width i) rational_zero) =
          equiv_leq (interval_width i) rational_zero zero_width
        in
          (proof antisym for rational_leq)
            x
            y
            (rational_sub_zero_leq
              x
              y
              ((proof trans for rational_leq)
                (rational_sub x y)
                (interval_width i)
                rational_zero
                (interval_width_bounds_sub i y x hy hx)
                width_leq_zero))
            (rational_sub_zero_leq
              y
              x
              ((proof trans for rational_leq)
                (rational_sub y x)
                (interval_width i)
                rational_zero
                (interval_width_bounds_sub i x y hx hy)
                width_leq_zero))

pub theorem interval_width_inverted
      (lo : Rational) (hi : Rational)
    : Equal Bool (rational_leq lo hi) False
      → rational_equiv (interval_width (MkInterval lo hi)) rational_zero =
  λinverted. rational_leq_sub_zero hi lo ((proof total for rational_leq) lo hi inverted)

pub fn interval_split_covers
      (lo : Rational) (hi : Rational) (m : Rational) (x : Rational)
    : IsTrue (interval_contains (MkInterval lo hi) x)
      → Or
        (IsTrue (interval_contains (MkInterval lo m) x))
        (IsTrue (interval_contains (MkInterval m hi) x)) =
  λmember.
    interval_split_cases
      lo
      hi
      m
      x
      (rational_leq x m)
      Refl
      ((proof left for bool_and) (rational_leq lo x) (rational_leq x hi) member)
      ((proof right for bool_and) (rational_leq lo x) (rational_leq x hi) member)

pub theorem interval_split_width
      (lo : Rational) (hi : Rational) (m : Rational)
    : IsTrue (rational_leq lo m)
      → IsTrue (rational_leq m hi)
      → rational_equiv
        (rational_add (interval_width (MkInterval lo m)) (interval_width (MkInterval m hi)))
        (interval_width (MkInterval lo hi)) =
  λlower.
    λupper.
      let
        lower_width = rational_sub m lo;
        upper_width = rational_sub hi m;
        whole_width = rational_sub hi lo;
        halves = rational_add lower_width upper_width;
        whole_cancel : rational_equiv (rational_add whole_width lo) hi =
          (proof add_cancel for rational_sub)
            hi
            lo
            ((proof trans for rational_leq) lo m hi lower upper);
        lower_cancel : rational_equiv (rational_add lower_width lo) m =
          (proof add_cancel for rational_sub) m lo lower;
        upper_cancel : rational_equiv (rational_add upper_width m) hi =
          (proof add_cancel for rational_sub) hi m upper;
        swapped : rational_equiv
          (rational_add halves lo)
          (rational_add (rational_add upper_width lower_width) lo) =
          (proof respect for rational_add)
            halves
            (rational_add upper_width lower_width)
            lo
            lo
            ((proof comm for rational_add) lower_width upper_width)
            ((proof refl for rational_equiv) lo);
        regrouped : rational_equiv
          (rational_add (rational_add upper_width lower_width) lo)
          (rational_add upper_width (rational_add lower_width lo)) =
          (proof sym for rational_equiv)
            (rational_add upper_width (rational_add lower_width lo))
            (rational_add (rational_add upper_width lower_width) lo)
            ((proof assoc for rational_add) upper_width lower_width lo);
        lower_closed : rational_equiv
          (rational_add upper_width (rational_add lower_width lo))
          (rational_add upper_width m) =
          (proof respect for rational_add)
            upper_width
            upper_width
            (rational_add lower_width lo)
            m
            ((proof refl for rational_equiv) upper_width)
            lower_cancel;
        halves_cancel : rational_equiv (rational_add halves lo) hi =
          (proof trans for rational_equiv)
            (rational_add halves lo)
            (rational_add (rational_add upper_width lower_width) lo)
            hi
            swapped
            ((proof trans for rational_equiv)
              (rational_add (rational_add upper_width lower_width) lo)
              (rational_add upper_width (rational_add lower_width lo))
              hi
              regrouped
              ((proof trans for rational_equiv)
                (rational_add upper_width (rational_add lower_width lo))
                (rational_add upper_width m)
                hi
                lower_closed
                upper_cancel));
        same_after_add : rational_equiv (rational_add halves lo) (rational_add whole_width lo) =
          (proof trans for rational_equiv)
            (rational_add halves lo)
            hi
            (rational_add whole_width lo)
            halves_cancel
            ((proof sym for rational_equiv) (rational_add whole_width lo) hi whole_cancel)
      in
        rational_add_cancel_r halves whole_width lo same_after_add

pub theorem interval_width_hull
      (i : Interval) (j : Interval) (x : Rational)
    : IsTrue (interval_contains i x)
      → IsTrue (interval_contains j x)
      → IsTrue
        (rational_leq
          (interval_width (interval_hull i j))
          (rational_add (interval_width i) (interval_width j))) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          λfirst.
            λsecond.
              hull_width_bounds
                a
                b
                c
                d
                x
                ((proof left for bool_and) (rational_leq a x) (rational_leq x b) first)
                ((proof right for bool_and) (rational_leq a x) (rational_leq x b) first)
                ((proof left for bool_and) (rational_leq c x) (rational_leq x d) second)
                ((proof right for bool_and) (rational_leq c x) (rational_leq x d) second)
      }
  }

pub theorem interval_split_hull_inside
      (lo : Rational) (hi : Rational) (m : Rational)
    : IsTrue (rational_leq lo m)
      → IsTrue (rational_leq m hi)
      → IsTrue
        (interval_inside
          (interval_hull (MkInterval lo m) (MkInterval m hi))
          (MkInterval lo hi)) =
  λlower.
    λupper.
      interval_hull_least
        (MkInterval lo m)
        (MkInterval m hi)
        (MkInterval lo hi)
        ((proof intro for bool_and)
          (rational_leq lo lo)
          (rational_leq m hi)
          ((proof refl for rational_leq) lo)
          upper)
        ((proof intro for bool_and)
          (rational_leq lo m)
          (rational_leq hi hi)
          lower
          ((proof refl for rational_leq) hi))

pub theorem interval_inside_split_hull
      (lo : Rational) (hi : Rational) (m : Rational)
    : IsTrue
        (interval_inside
          (MkInterval lo hi)
          (interval_hull (MkInterval lo m) (MkInterval m hi))) =
  (proof intro for bool_and)
    (rational_leq (rational_min lo m) lo)
    (rational_leq hi (rational_max m hi))
    ((proof leq_left for rational_min) lo m)
    ((proof right_leq for rational_max) m hi)

pub fn interval_contains (i : Interval) (x : Rational) : Bool =
  match i {
    MkInterval lo hi ↦ bool_and (rational_leq lo x) (rational_leq x hi)
  }

pub fn interval_add (i : Interval) (j : Interval) : Interval =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦ MkInterval (rational_add a c) (rational_add b d)
      }
  }

pub fn interval_mul (i : Interval) (j : Interval) : Interval =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦ MkInterval (rational_mul a c) (rational_mul b d)
      }
  }

pub fn interval_point (x : Rational) : Interval = MkInterval x x

pub fn interval_width (i : Interval) : Rational =
  match i {
    MkInterval lo hi ↦ rational_sub hi lo
  }

pub theorem interval_hull_contains_left
      (i : Interval) (j : Interval) (x : Rational)
    : IsTrue (interval_contains i x) → IsTrue (interval_contains (interval_hull i j) x) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          λh.
            (proof intro for bool_and)
              (rational_leq (rational_min a c) x)
              (rational_leq x (rational_max b d))
              ((proof trans for rational_leq)
                (rational_min a c)
                a
                x
                ((proof leq_left for rational_min) a c)
                ((proof left for bool_and) (rational_leq a x) (rational_leq x b) h))
              ((proof trans for rational_leq)
                x
                b
                (rational_max b d)
                ((proof right for bool_and) (rational_leq a x) (rational_leq x b) h)
                ((proof left_leq for rational_max) b d))
      }
  }

pub theorem interval_hull_contains_right
      (i : Interval) (j : Interval) (x : Rational)
    : IsTrue (interval_contains j x) → IsTrue (interval_contains (interval_hull i j) x) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          λh.
            (proof intro for bool_and)
              (rational_leq (rational_min a c) x)
              (rational_leq x (rational_max b d))
              ((proof trans for rational_leq)
                (rational_min a c)
                c
                x
                ((proof leq_right for rational_min) a c)
                ((proof left for bool_and) (rational_leq c x) (rational_leq x d) h))
              ((proof trans for rational_leq)
                x
                d
                (rational_max b d)
                ((proof right for bool_and) (rational_leq c x) (rational_leq x d) h)
                ((proof right_leq for rational_max) b d))
      }
  }

pub theorem interval_intersect_sound
      (i : Interval) (j : Interval) (x : Rational)
    : IsTrue (interval_contains (interval_intersect i j) x)
      → And (IsTrue (interval_contains i x)) (IsTrue (interval_contains j x)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          λh.
            let
              lower_comparison = rational_leq (rational_max a c) x;
              upper_comparison = rational_leq x (rational_min b d);
              lower_witness : IsTrue lower_comparison =
                (proof left for bool_and) lower_comparison upper_comparison h;
              upper_witness : IsTrue upper_comparison =
                (proof right for bool_and) lower_comparison upper_comparison h
            in
              and_intro
                (IsTrue (bool_and (rational_leq a x) (rational_leq x b)))
                (IsTrue (bool_and (rational_leq c x) (rational_leq x d)))
                ((proof intro for bool_and)
                  (rational_leq a x)
                  (rational_leq x b)
                  ((proof trans for rational_leq)
                    a
                    (rational_max a c)
                    x
                    ((proof left_leq for rational_max) a c)
                    lower_witness)
                  ((proof trans for rational_leq)
                    x
                    (rational_min b d)
                    b
                    upper_witness
                    ((proof leq_left for rational_min) b d)))
                ((proof intro for bool_and)
                  (rational_leq c x)
                  (rational_leq x d)
                  ((proof trans for rational_leq)
                    c
                    (rational_max a c)
                    x
                    ((proof right_leq for rational_max) a c)
                    lower_witness)
                  ((proof trans for rational_leq)
                    x
                    (rational_min b d)
                    d
                    upper_witness
                    ((proof leq_right for rational_min) b d)))
      }
  }

pub theorem interval_intersect_complete
      (i : Interval) (j : Interval) (x : Rational)
    : IsTrue (interval_contains i x)
      → IsTrue (interval_contains j x)
      → IsTrue (interval_contains (interval_intersect i j) x) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          λhi.
            λhj.
              (proof intro for bool_and)
                (rational_leq (rational_max a c) x)
                (rational_leq x (rational_min b d))
                ((proof least for rational_max)
                  a
                  c
                  x
                  ((proof left for bool_and) (rational_leq a x) (rational_leq x b) hi)
                  ((proof left for bool_and) (rational_leq c x) (rational_leq x d) hj))
                ((proof greatest for rational_min)
                  b
                  d
                  x
                  ((proof right for bool_and) (rational_leq a x) (rational_leq x b) hi)
                  ((proof right for bool_and) (rational_leq c x) (rational_leq x d) hj))
      }
  }

pub fn interval_hull (i : Interval) (j : Interval) : Interval =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦ MkInterval (rational_min a c) (rational_max b d)
      }
  }

pub fn interval_intersect (i : Interval) (j : Interval) : Interval =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦ MkInterval (rational_max a c) (rational_min b d)
      }
  }
```

```ken
pub fn interval_inside (i : Interval) (k : Interval) : Bool =
  match i {
    MkInterval a b ↦
      match k {
        MkInterval c d ↦ bool_and (rational_leq c a) (rational_leq b d)
      }
  }

pub theorem interval_inside_sound
      (i : Interval) (k : Interval) (x : Rational)
    : IsTrue (interval_inside i k)
      → IsTrue (interval_contains i x)
      → IsTrue (interval_contains k x) =
  match i {
    MkInterval a b ↦
      match k {
        MkInterval c d ↦
          λw.
            λh.
              let
                lower_inclusion : IsTrue (rational_leq c a) =
                  (proof left for bool_and) (rational_leq c a) (rational_leq b d) w;
                upper_inclusion : IsTrue (rational_leq b d) =
                  (proof right for bool_and) (rational_leq c a) (rational_leq b d) w;
                lower_member : IsTrue (rational_leq a x) =
                  (proof left for bool_and) (rational_leq a x) (rational_leq x b) h;
                upper_member : IsTrue (rational_leq x b) =
                  (proof right for bool_and) (rational_leq a x) (rational_leq x b) h
              in
                (proof intro for bool_and)
                  (rational_leq c x)
                  (rational_leq x d)
                  ((proof trans for rational_leq) c a x lower_inclusion lower_member)
                  ((proof trans for rational_leq) x b d upper_member upper_inclusion)
      }
  }

pub theorem interval_inside_refl (i : Interval) : IsTrue (interval_inside i i) =
  match i {
    MkInterval a b ↦
      (proof intro for bool_and)
        (rational_leq a a)
        (rational_leq b b)
        ((proof refl for rational_leq) a)
        ((proof refl for rational_leq) b)
  }

pub theorem interval_inside_trans
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue (interval_inside i j)
      → IsTrue (interval_inside j k)
      → IsTrue (interval_inside i k) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              λij.
                λjk.
                  (proof intro for bool_and)
                    (rational_leq e a)
                    (rational_leq b f)
                    ((proof trans for rational_leq)
                      e
                      c
                      a
                      ((proof left for bool_and) (rational_leq e c) (rational_leq d f) jk)
                      ((proof left for bool_and) (rational_leq c a) (rational_leq b d) ij))
                    ((proof trans for rational_leq)
                      b
                      d
                      f
                      ((proof right for bool_and) (rational_leq c a) (rational_leq b d) ij)
                      ((proof right for bool_and) (rational_leq e c) (rational_leq d f) jk))
          }
      }
  }

pub theorem interval_inside_antisym_lo
      (a : Rational) (b : Rational) (c : Rational) (d : Rational)
    : IsTrue (interval_inside (MkInterval a b) (MkInterval c d))
      → IsTrue (interval_inside (MkInterval c d) (MkInterval a b))
      → rational_equiv a c =
  λoutward.
    λinward.
      (proof antisym for rational_leq)
        a
        c
        ((proof left for bool_and) (rational_leq a c) (rational_leq d b) inward)
        ((proof left for bool_and) (rational_leq c a) (rational_leq b d) outward)

pub theorem interval_inside_antisym_hi
      (a : Rational) (b : Rational) (c : Rational) (d : Rational)
    : IsTrue (interval_inside (MkInterval a b) (MkInterval c d))
      → IsTrue (interval_inside (MkInterval c d) (MkInterval a b))
      → rational_equiv b d =
  λoutward.
    λinward.
      (proof antisym for rational_leq)
        b
        d
        ((proof right for bool_and) (rational_leq c a) (rational_leq b d) outward)
        ((proof right for bool_and) (rational_leq a c) (rational_leq d b) inward)

pub theorem interval_width_inside
      (i : Interval) (k : Interval)
    : IsTrue (interval_inside i k)
      → IsTrue (rational_leq (interval_width i) (interval_width k)) =
  match i {
    MkInterval a b ↦
      match k {
        MkInterval c d ↦
          λw.
            rational_sub_mono
              b
              d
              a
              c
              ((proof right for bool_and) (rational_leq c a) (rational_leq b d) w)
              ((proof left for bool_and) (rational_leq c a) (rational_leq b d) w)
      }
  }

pub theorem interval_add_inside
      (i : Interval) (i2 : Interval) (j : Interval) (j2 : Interval)
    : IsTrue (interval_inside i i2)
      → IsTrue (interval_inside j j2)
      → IsTrue (interval_inside (interval_add i j) (interval_add i2 j2)) =
  match i {
    MkInterval a b ↦
      match i2 {
        MkInterval a2 b2 ↦
          match j {
            MkInterval c d ↦
              match j2 {
                MkInterval c2 d2 ↦
                  λhi.
                    λhj.
                      (proof intro for bool_and)
                        (rational_leq (rational_add a2 c2) (rational_add a c))
                        (rational_leq (rational_add b d) (rational_add b2 d2))
                        (rational_add_mono
                          a2
                          a
                          c2
                          c
                          ((proof left for bool_and) (rational_leq a2 a) (rational_leq b b2) hi)
                          ((proof left for bool_and)
                            (rational_leq c2 c)
                            (rational_leq d d2)
                            hj))
                        (rational_add_mono
                          b
                          b2
                          d
                          d2
                          ((proof right for bool_and)
                            (rational_leq a2 a)
                            (rational_leq b b2)
                            hi)
                          ((proof right for bool_and)
                            (rational_leq c2 c)
                            (rational_leq d d2)
                            hj))
              }
          }
      }
  }

pub theorem interval_mul_inside
      (i : Interval) (i2 : Interval) (j : Interval) (j2 : Interval)
    : IsTrue (interval_inside i i2)
      → IsTrue (interval_inside j j2)
      → IsTrue (interval_inside (interval_mul i j) (interval_mul i2 j2)) =
  match i {
    MkInterval a b ↦
      match i2 {
        MkInterval a2 b2 ↦
          match j {
            MkInterval c d ↦
              match j2 {
                MkInterval c2 d2 ↦
                  λhi.
                    λhj.
                      (proof intro for bool_and)
                        (rational_leq (rational_mul a2 c2) (rational_mul a c))
                        (rational_leq (rational_mul b d) (rational_mul b2 d2))
                        (rational_mul_mono
                          a2
                          a
                          c2
                          c
                          ((proof left for bool_and) (rational_leq a2 a) (rational_leq b b2) hi)
                          ((proof left for bool_and)
                            (rational_leq c2 c)
                            (rational_leq d d2)
                            hj))
                        (rational_mul_mono
                          b
                          b2
                          d
                          d2
                          ((proof right for bool_and)
                            (rational_leq a2 a)
                            (rational_leq b b2)
                            hi)
                          ((proof right for bool_and)
                            (rational_leq c2 c)
                            (rational_leq d d2)
                            hj))
              }
          }
      }
  }

pub theorem interval_inside_hull_left
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside i (interval_hull i j)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq (rational_min a c) a)
            (rational_leq b (rational_max b d))
            ((proof leq_left for rational_min) a c)
            ((proof left_leq for rational_max) b d)
      }
  }

pub theorem interval_inside_hull_right
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside j (interval_hull i j)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq (rational_min a c) c)
            (rational_leq d (rational_max b d))
            ((proof leq_right for rational_min) a c)
            ((proof right_leq for rational_max) b d)
      }
  }

pub theorem interval_intersect_inside_left
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside (interval_intersect i j) i) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq a (rational_max a c))
            (rational_leq (rational_min b d) b)
            ((proof left_leq for rational_max) a c)
            ((proof leq_left for rational_min) b d)
      }
  }

pub theorem interval_intersect_inside_right
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside (interval_intersect i j) j) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq c (rational_max a c))
            (rational_leq (rational_min b d) d)
            ((proof right_leq for rational_max) a c)
            ((proof leq_right for rational_min) b d)
      }
  }

pub theorem interval_inside_complete
      (i : Interval) (k : Interval) (q : Rational)
    : IsTrue (interval_contains i q)
      → ((x : Rational) → IsTrue (interval_contains i x) → IsTrue (interval_contains k x))
      → IsTrue (interval_inside i k) =
  match i {
    MkInterval a b ↦
      match k {
        MkInterval c d ↦
          λhq.
            λall.
              let
                a_le_q : IsTrue (rational_leq a q) =
                  (proof left for bool_and) (rational_leq a q) (rational_leq q b) hq;
                q_le_b : IsTrue (rational_leq q b) =
                  (proof right for bool_and) (rational_leq a q) (rational_leq q b) hq;
                a_le_b : IsTrue (rational_leq a b) =
                  (proof trans for rational_leq) a q b a_le_q q_le_b;
                low_in_k : IsTrue (bool_and (rational_leq c a) (rational_leq a d)) =
                  all
                    a
                    ((proof intro for bool_and)
                      (rational_leq a a)
                      (rational_leq a b)
                      ((proof refl for rational_leq) a)
                      a_le_b);
                high_in_k : IsTrue (bool_and (rational_leq c b) (rational_leq b d)) =
                  all
                    b
                    ((proof intro for bool_and)
                      (rational_leq a b)
                      (rational_leq b b)
                      a_le_b
                      ((proof refl for rational_leq) b))
              in
                (proof intro for bool_and)
                  (rational_leq c a)
                  (rational_leq b d)
                  ((proof left for bool_and) (rational_leq c a) (rational_leq a d) low_in_k)
                  ((proof right for bool_and) (rational_leq c b) (rational_leq b d) high_in_k)
      }
  }

pub theorem interval_distrib_l_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_mul i (interval_add j k))
          (interval_add (interval_mul i j) (interval_mul i k))) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_add (rational_mul a c) (rational_mul a e))
                  (rational_mul a (rational_add c e)))
                (rational_leq
                  (rational_mul b (rational_add d f))
                  (rational_add (rational_mul b d) (rational_mul b f)))
                (equiv_leq
                  (rational_add (rational_mul a c) (rational_mul a e))
                  (rational_mul a (rational_add c e))
                  ((proof sym for rational_equiv)
                    (rational_mul a (rational_add c e))
                    (rational_add (rational_mul a c) (rational_mul a e))
                    ((proof distrib_l for rational_mul) a c e)))
                (equiv_leq
                  (rational_mul b (rational_add d f))
                  (rational_add (rational_mul b d) (rational_mul b f))
                  ((proof distrib_l for rational_mul) b d f))
          }
      }
  }

pub theorem interval_factor_l_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_add (interval_mul i j) (interval_mul i k))
          (interval_mul i (interval_add j k))) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_mul a (rational_add c e))
                  (rational_add (rational_mul a c) (rational_mul a e)))
                (rational_leq
                  (rational_add (rational_mul b d) (rational_mul b f))
                  (rational_mul b (rational_add d f)))
                (equiv_leq
                  (rational_mul a (rational_add c e))
                  (rational_add (rational_mul a c) (rational_mul a e))
                  ((proof distrib_l for rational_mul) a c e))
                (equiv_leq
                  (rational_add (rational_mul b d) (rational_mul b f))
                  (rational_mul b (rational_add d f))
                  ((proof sym for rational_equiv)
                    (rational_mul b (rational_add d f))
                    (rational_add (rational_mul b d) (rational_mul b f))
                    ((proof distrib_l for rational_mul) b d f)))
          }
      }
  }

pub theorem interval_distrib_r_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_mul (interval_add j k) i)
          (interval_add (interval_mul j i) (interval_mul k i))) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_add (rational_mul c a) (rational_mul e a))
                  (rational_mul (rational_add c e) a))
                (rational_leq
                  (rational_mul (rational_add d f) b)
                  (rational_add (rational_mul d b) (rational_mul f b)))
                (equiv_leq
                  (rational_add (rational_mul c a) (rational_mul e a))
                  (rational_mul (rational_add c e) a)
                  ((proof sym for rational_equiv)
                    (rational_mul (rational_add c e) a)
                    (rational_add (rational_mul c a) (rational_mul e a))
                    (rational_distrib_r a c e)))
                (equiv_leq
                  (rational_mul (rational_add d f) b)
                  (rational_add (rational_mul d b) (rational_mul f b))
                  (rational_distrib_r b d f))
          }
      }
  }

pub theorem interval_factor_r_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_add (interval_mul j i) (interval_mul k i))
          (interval_mul (interval_add j k) i)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_mul (rational_add c e) a)
                  (rational_add (rational_mul c a) (rational_mul e a)))
                (rational_leq
                  (rational_add (rational_mul d b) (rational_mul f b))
                  (rational_mul (rational_add d f) b))
                (equiv_leq
                  (rational_mul (rational_add c e) a)
                  (rational_add (rational_mul c a) (rational_mul e a))
                  (rational_distrib_r a c e))
                (equiv_leq
                  (rational_add (rational_mul d b) (rational_mul f b))
                  (rational_mul (rational_add d f) b)
                  ((proof sym for rational_equiv)
                    (rational_mul (rational_add d f) b)
                    (rational_add (rational_mul d b) (rational_mul f b))
                    (rational_distrib_r b d f)))
          }
      }
  }

pub theorem interval_add_comm_inside
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside (interval_add i j) (interval_add j i)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq (rational_add c a) (rational_add a c))
            (rational_leq (rational_add b d) (rational_add d b))
            (equiv_leq
              (rational_add c a)
              (rational_add a c)
              ((proof comm for rational_add) c a))
            (equiv_leq
              (rational_add b d)
              (rational_add d b)
              ((proof comm for rational_add) b d))
      }
  }

pub theorem interval_mul_comm_inside
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside (interval_mul i j) (interval_mul j i)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq (rational_mul c a) (rational_mul a c))
            (rational_leq (rational_mul b d) (rational_mul d b))
            (equiv_leq
              (rational_mul c a)
              (rational_mul a c)
              ((proof comm for rational_mul) c a))
            (equiv_leq
              (rational_mul b d)
              (rational_mul d b)
              ((proof comm for rational_mul) b d))
      }
  }

pub theorem interval_hull_comm_inside
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside (interval_hull i j) (interval_hull j i)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq (rational_min c a) (rational_min a c))
            (rational_leq (rational_max b d) (rational_max d b))
            ((proof greatest for rational_min)
              a
              c
              (rational_min c a)
              ((proof leq_right for rational_min) c a)
              ((proof leq_left for rational_min) c a))
            ((proof least for rational_max)
              b
              d
              (rational_max d b)
              ((proof right_leq for rational_max) d b)
              ((proof left_leq for rational_max) d b))
      }
  }

pub theorem interval_intersect_comm_inside
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside (interval_intersect i j) (interval_intersect j i)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          (proof intro for bool_and)
            (rational_leq (rational_max c a) (rational_max a c))
            (rational_leq (rational_min b d) (rational_min d b))
            ((proof least for rational_max)
              c
              a
              (rational_max a c)
              ((proof right_leq for rational_max) a c)
              ((proof left_leq for rational_max) a c))
            ((proof greatest for rational_min)
              d
              b
              (rational_min b d)
              ((proof leq_right for rational_min) b d)
              ((proof leq_left for rational_min) b d))
      }
  }

pub theorem interval_add_assoc_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_add i (interval_add j k))
          (interval_add (interval_add i j) k)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_add (rational_add a c) e)
                  (rational_add a (rational_add c e)))
                (rational_leq
                  (rational_add b (rational_add d f))
                  (rational_add (rational_add b d) f))
                (equiv_leq
                  (rational_add (rational_add a c) e)
                  (rational_add a (rational_add c e))
                  ((proof sym for rational_equiv)
                    (rational_add a (rational_add c e))
                    (rational_add (rational_add a c) e)
                    ((proof assoc for rational_add) a c e)))
                (equiv_leq
                  (rational_add b (rational_add d f))
                  (rational_add (rational_add b d) f)
                  ((proof assoc for rational_add) b d f))
          }
      }
  }

pub theorem interval_add_assoc_rev_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_add (interval_add i j) k)
          (interval_add i (interval_add j k))) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_add a (rational_add c e))
                  (rational_add (rational_add a c) e))
                (rational_leq
                  (rational_add (rational_add b d) f)
                  (rational_add b (rational_add d f)))
                (equiv_leq
                  (rational_add a (rational_add c e))
                  (rational_add (rational_add a c) e)
                  ((proof assoc for rational_add) a c e))
                (equiv_leq
                  (rational_add (rational_add b d) f)
                  (rational_add b (rational_add d f))
                  ((proof sym for rational_equiv)
                    (rational_add b (rational_add d f))
                    (rational_add (rational_add b d) f)
                    ((proof assoc for rational_add) b d f)))
          }
      }
  }

pub theorem interval_mul_assoc_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_mul i (interval_mul j k))
          (interval_mul (interval_mul i j) k)) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_mul (rational_mul a c) e)
                  (rational_mul a (rational_mul c e)))
                (rational_leq
                  (rational_mul b (rational_mul d f))
                  (rational_mul (rational_mul b d) f))
                (equiv_leq
                  (rational_mul (rational_mul a c) e)
                  (rational_mul a (rational_mul c e))
                  ((proof sym for rational_equiv)
                    (rational_mul a (rational_mul c e))
                    (rational_mul (rational_mul a c) e)
                    ((proof assoc for rational_mul) a c e)))
                (equiv_leq
                  (rational_mul b (rational_mul d f))
                  (rational_mul (rational_mul b d) f)
                  ((proof assoc for rational_mul) b d f))
          }
      }
  }

pub theorem interval_mul_assoc_rev_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_mul (interval_mul i j) k)
          (interval_mul i (interval_mul j k))) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              (proof intro for bool_and)
                (rational_leq
                  (rational_mul a (rational_mul c e))
                  (rational_mul (rational_mul a c) e))
                (rational_leq
                  (rational_mul (rational_mul b d) f)
                  (rational_mul b (rational_mul d f)))
                (equiv_leq
                  (rational_mul a (rational_mul c e))
                  (rational_mul (rational_mul a c) e)
                  ((proof assoc for rational_mul) a c e))
                (equiv_leq
                  (rational_mul (rational_mul b d) f)
                  (rational_mul b (rational_mul d f))
                  ((proof sym for rational_equiv)
                    (rational_mul b (rational_mul d f))
                    (rational_mul (rational_mul b d) f)
                    ((proof assoc for rational_mul) b d f)))
          }
      }
  }

pub theorem interval_hull_least
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue (interval_inside i k)
      → IsTrue (interval_inside j k)
      → IsTrue (interval_inside (interval_hull i j) k) =
  match i {
    MkInterval a b ↦
      match j {
        MkInterval c d ↦
          match k {
            MkInterval e f ↦
              λik.
                λjk.
                  (proof intro for bool_and)
                    (rational_leq e (rational_min a c))
                    (rational_leq (rational_max b d) f)
                    ((proof greatest for rational_min)
                      a
                      c
                      e
                      ((proof left for bool_and) (rational_leq e a) (rational_leq b f) ik)
                      ((proof left for bool_and) (rational_leq e c) (rational_leq d f) jk))
                    ((proof least for rational_max)
                      b
                      d
                      f
                      ((proof right for bool_and) (rational_leq e a) (rational_leq b f) ik)
                      ((proof right for bool_and) (rational_leq e c) (rational_leq d f) jk))
          }
      }
  }

pub theorem interval_intersect_greatest
      (k : Interval) (i : Interval) (j : Interval)
    : IsTrue (interval_inside k i)
      → IsTrue (interval_inside k j)
      → IsTrue (interval_inside k (interval_intersect i j)) =
  match k {
    MkInterval e f ↦
      match i {
        MkInterval a b ↦
          match j {
            MkInterval c d ↦
              λki.
                λkj.
                  (proof intro for bool_and)
                    (rational_leq (rational_max a c) e)
                    (rational_leq f (rational_min b d))
                    ((proof least for rational_max)
                      a
                      c
                      e
                      ((proof left for bool_and) (rational_leq a e) (rational_leq f b) ki)
                      ((proof left for bool_and) (rational_leq c e) (rational_leq f d) kj))
                    ((proof greatest for rational_min)
                      b
                      d
                      f
                      ((proof right for bool_and) (rational_leq a e) (rational_leq f b) ki)
                      ((proof right for bool_and) (rational_leq c e) (rational_leq f d) kj))
          }
      }
  }

pub theorem interval_inside_intersect_hull_left
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside i (interval_intersect i (interval_hull i j))) =
  interval_intersect_greatest
    i
    i
    (interval_hull i j)
    (interval_inside_refl i)
    (interval_inside_hull_left i j)

pub theorem interval_hull_intersect_inside_left
      (i : Interval) (j : Interval)
    : IsTrue (interval_inside (interval_hull i (interval_intersect i j)) i) =
  interval_hull_least
    i
    (interval_intersect i j)
    i
    (interval_inside_refl i)
    (interval_intersect_inside_left i j)

pub theorem interval_hull_assoc_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_hull i (interval_hull j k))
          (interval_hull (interval_hull i j) k)) =
  interval_hull_least
    i
    (interval_hull j k)
    (interval_hull (interval_hull i j) k)
    (interval_inside_trans
      i
      (interval_hull i j)
      (interval_hull (interval_hull i j) k)
      (interval_inside_hull_left i j)
      (interval_inside_hull_left (interval_hull i j) k))
    (interval_hull_least
      j
      k
      (interval_hull (interval_hull i j) k)
      (interval_inside_trans
        j
        (interval_hull i j)
        (interval_hull (interval_hull i j) k)
        (interval_inside_hull_right i j)
        (interval_inside_hull_left (interval_hull i j) k))
      (interval_inside_hull_right (interval_hull i j) k))

pub theorem interval_hull_assoc_rev_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_hull (interval_hull i j) k)
          (interval_hull i (interval_hull j k))) =
  interval_hull_least
    (interval_hull i j)
    k
    (interval_hull i (interval_hull j k))
    (interval_hull_least
      i
      j
      (interval_hull i (interval_hull j k))
      (interval_inside_hull_left i (interval_hull j k))
      (interval_inside_trans
        j
        (interval_hull j k)
        (interval_hull i (interval_hull j k))
        (interval_inside_hull_left j k)
        (interval_inside_hull_right i (interval_hull j k))))
    (interval_inside_trans
      k
      (interval_hull j k)
      (interval_hull i (interval_hull j k))
      (interval_inside_hull_right j k)
      (interval_inside_hull_right i (interval_hull j k)))

pub theorem interval_intersect_assoc_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_intersect i (interval_intersect j k))
          (interval_intersect (interval_intersect i j) k)) =
  interval_intersect_greatest
    (interval_intersect i (interval_intersect j k))
    (interval_intersect i j)
    k
    (interval_intersect_greatest
      (interval_intersect i (interval_intersect j k))
      i
      j
      (interval_intersect_inside_left i (interval_intersect j k))
      (interval_inside_trans
        (interval_intersect i (interval_intersect j k))
        (interval_intersect j k)
        j
        (interval_intersect_inside_right i (interval_intersect j k))
        (interval_intersect_inside_left j k)))
    (interval_inside_trans
      (interval_intersect i (interval_intersect j k))
      (interval_intersect j k)
      k
      (interval_intersect_inside_right i (interval_intersect j k))
      (interval_intersect_inside_right j k))

pub theorem interval_intersect_assoc_rev_inside
      (i : Interval) (j : Interval) (k : Interval)
    : IsTrue
        (interval_inside
          (interval_intersect (interval_intersect i j) k)
          (interval_intersect i (interval_intersect j k))) =
  interval_intersect_greatest
    (interval_intersect (interval_intersect i j) k)
    i
    (interval_intersect j k)
    (interval_inside_trans
      (interval_intersect (interval_intersect i j) k)
      (interval_intersect i j)
      i
      (interval_intersect_inside_left (interval_intersect i j) k)
      (interval_intersect_inside_left i j))
    (interval_intersect_greatest
      (interval_intersect (interval_intersect i j) k)
      j
      k
      (interval_inside_trans
        (interval_intersect (interval_intersect i j) k)
        (interval_intersect i j)
        j
        (interval_intersect_inside_left (interval_intersect i j) k)
        (interval_intersect_inside_right i j))
      (interval_intersect_inside_right (interval_intersect i j) k))

pub theorem interval_hull_idempotent (i : Interval) : Equal Interval (interval_hull i i) i =
  match i {
    MkInterval a b ↦
      trans
        Interval
        (MkInterval (rational_min a a) (rational_max b b))
        (MkInterval a (rational_max b b))
        (MkInterval a b)
        (cong
          Rational
          Interval
          (rational_min a a)
          a
          (λlo. MkInterval lo (rational_max b b))
          ((proof idempotent for rational_min) a))
        (cong
          Rational
          Interval
          (rational_max b b)
          b
          (λhi. MkInterval a hi)
          ((proof idempotent for rational_max) b))
  }

pub theorem interval_intersect_idempotent
      (i : Interval)
    : Equal Interval (interval_intersect i i) i =
  match i {
    MkInterval a b ↦
      trans
        Interval
        (MkInterval (rational_max a a) (rational_min b b))
        (MkInterval a (rational_min b b))
        (MkInterval a b)
        (cong
          Rational
          Interval
          (rational_max a a)
          a
          (λlo. MkInterval lo (rational_min b b))
          ((proof idempotent for rational_max) a))
        (cong
          Rational
          Interval
          (rational_min b b)
          b
          (λhi. MkInterval a hi)
          ((proof idempotent for rational_min) b))
  }

pub theorem interval_add_zero_l_inside
      (i : Interval)
    : IsTrue (interval_inside (interval_add (interval_point rational_zero) i) i) =
  match i {
    MkInterval a b ↦
      (proof intro for bool_and)
        (rational_leq a (rational_add rational_zero a))
        (rational_leq (rational_add rational_zero b) b)
        (equiv_leq
          a
          (rational_add rational_zero a)
          ((proof sym for rational_equiv)
            (rational_add rational_zero a)
            a
            ((proof zero_l for rational_add) a)))
        (equiv_leq (rational_add rational_zero b) b ((proof zero_l for rational_add) b))
  }

pub theorem interval_add_zero_l_rev_inside
      (i : Interval)
    : IsTrue (interval_inside i (interval_add (interval_point rational_zero) i)) =
  match i {
    MkInterval a b ↦
      (proof intro for bool_and)
        (rational_leq (rational_add rational_zero a) a)
        (rational_leq b (rational_add rational_zero b))
        (equiv_leq (rational_add rational_zero a) a ((proof zero_l for rational_add) a))
        (equiv_leq
          b
          (rational_add rational_zero b)
          ((proof sym for rational_equiv)
            (rational_add rational_zero b)
            b
            ((proof zero_l for rational_add) b)))
  }

pub theorem interval_mul_one_l_inside
      (i : Interval)
    : IsTrue (interval_inside (interval_mul (interval_point rational_one) i) i) =
  match i {
    MkInterval a b ↦
      (proof intro for bool_and)
        (rational_leq a (rational_mul rational_one a))
        (rational_leq (rational_mul rational_one b) b)
        (equiv_leq
          a
          (rational_mul rational_one a)
          ((proof sym for rational_equiv)
            (rational_mul rational_one a)
            a
            ((proof one_l for rational_mul) a)))
        (equiv_leq (rational_mul rational_one b) b ((proof one_l for rational_mul) b))
  }

pub theorem interval_mul_one_l_rev_inside
      (i : Interval)
    : IsTrue (interval_inside i (interval_mul (interval_point rational_one) i)) =
  match i {
    MkInterval a b ↦
      (proof intro for bool_and)
        (rational_leq (rational_mul rational_one a) a)
        (rational_leq b (rational_mul rational_one b))
        (equiv_leq (rational_mul rational_one a) a ((proof one_l for rational_mul) a))
        (equiv_leq
          b
          (rational_mul rational_one b)
          ((proof sym for rational_equiv)
            (rational_mul rational_one b)
            b
            ((proof one_l for rational_mul) b)))
  }

pub theorem interval_mul_zero_l_inside
      (i : Interval)
    : IsTrue
        (interval_inside
          (interval_mul (interval_point rational_zero) i)
          (interval_point rational_zero)) =
  match i {
    MkInterval a b ↦
      (proof intro for bool_and)
        (rational_leq rational_zero (rational_mul rational_zero a))
        (rational_leq (rational_mul rational_zero b) rational_zero)
        (equiv_leq
          rational_zero
          (rational_mul rational_zero a)
          ((proof sym for rational_equiv)
            (rational_mul rational_zero a)
            rational_zero
            ((proof zero_l for rational_mul) a)))
        (equiv_leq
          (rational_mul rational_zero b)
          rational_zero
          ((proof zero_l for rational_mul) b))
  }

pub theorem interval_mul_zero_l_rev_inside
      (i : Interval)
    : IsTrue
        (interval_inside
          (interval_point rational_zero)
          (interval_mul (interval_point rational_zero) i)) =
  match i {
    MkInterval a b ↦
      (proof intro for bool_and)
        (rational_leq (rational_mul rational_zero a) rational_zero)
        (rational_leq rational_zero (rational_mul rational_zero b))
        (equiv_leq
          (rational_mul rational_zero a)
          rational_zero
          ((proof zero_l for rational_mul) a))
        (equiv_leq
          rational_zero
          (rational_mul rational_zero b)
          ((proof sym for rational_equiv)
            (rational_mul rational_zero b)
            rational_zero
            ((proof zero_l for rational_mul) b)))
  }

theorem equiv_leq
      (x : Rational) (y : Rational)
    : rational_equiv x y → IsTrue (rational_leq x y) =
  λh.
    trans
      Bool
      (rational_leq x y)
      (rational_leq x x)
      True
      (sym
        Bool
        (rational_leq x x)
        (rational_leq x y)
        ((proof respect for rational_leq) x x x y ((proof refl for rational_equiv) x) h))
      ((proof refl for rational_leq) x)

theorem nat_sub_zero_leq
      (a : Nat)
    : (b : Nat) → IsTrue (leq_nat (sub a b) Zero) → IsTrue (leq_nat a b) =
  match a {
    Zero ↦ λb. λh. Proved;
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. h;
          Suc b2 ↦ λh. nat_sub_zero_leq a2 b2 h
        }
  }

theorem rational_sub_zero_numerator
      (x : Rational) (y : Rational)
    : IsTrue (rational_leq (rational_sub x y) rational_zero)
      → IsTrue (leq_nat (numerator (rational_sub x y)) Zero) =
  λh.
    let
      n = numerator (rational_sub x y);
      d = denominator (rational_sub x y)
    in
      trans
        Bool
        (leq_nat n Zero)
        (leq_nat (mul n (Suc Zero)) (mul Zero d))
        True
        (sym
          Bool
          (leq_nat (mul n (Suc Zero)) (mul Zero d))
          (leq_nat n Zero)
          (trans
            Bool
            (leq_nat (mul n (Suc Zero)) (mul Zero d))
            (leq_nat n (mul Zero d))
            (leq_nat n Zero)
            (cong
              Nat
              Bool
              (mul n (Suc Zero))
              n
              (λv. leq_nat v (mul Zero d))
              ((proof one_r for mul) n))
            (cong Nat Bool (mul Zero d) Zero (λv. leq_nat n v) ((proof zero_l for mul) d))))
        h

theorem rational_sub_zero_leq
      (x : Rational) (y : Rational)
    : IsTrue (rational_leq (rational_sub x y) rational_zero) → IsTrue (rational_leq x y) =
  match x {
    MkRational a ax ↦
      match y {
        MkRational b by ↦
          λh.
            nat_sub_zero_leq
              (mul a (Suc by))
              (mul b (Suc ax))
              (rational_sub_zero_numerator (MkRational a ax) (MkRational b by) h)
      }
  }

theorem rational_leq_sub_zero
      (x : Rational) (y : Rational)
    : IsTrue (rational_leq x y) → rational_equiv (rational_sub x y) rational_zero =
  λordered.
    (proof antisym for rational_leq)
      (rational_sub x y)
      rational_zero
      (trans
        Bool
        (rational_leq (rational_sub x y) rational_zero)
        (rational_leq (rational_sub x y) (rational_sub y y))
        True
        ((proof respect for rational_leq)
          (rational_sub x y)
          (rational_sub x y)
          rational_zero
          (rational_sub y y)
          ((proof refl for rational_equiv) (rational_sub x y))
          ((proof sym for rational_equiv)
            (rational_sub y y)
            rational_zero
            ((proof self_is_zero for rational_sub) y)))
        (rational_sub_mono x y y y ordered ((proof refl for rational_leq) y)))
      (rational_zero_leq (rational_sub x y))

theorem rational_sub_add_shift
      (a : Rational) (b : Rational) (t : Rational) (ordered : Bool)
    : Equal Bool (rational_leq b a) ordered
      → rational_equiv (rational_sub (rational_add a t) (rational_add b t)) (rational_sub a b) =
  match ordered {
    True ↦
      λbelow.
        (proof trans for rational_equiv)
          (rational_sub (rational_add a t) (rational_add b t))
          (rational_add (rational_sub a b) (rational_sub t t))
          (rational_sub a b)
          ((proof add_distrib for rational_sub) a b t t below ((proof refl for rational_leq) t))
          ((proof trans for rational_equiv)
            (rational_add (rational_sub a b) (rational_sub t t))
            (rational_add (rational_sub a b) rational_zero)
            (rational_sub a b)
            ((proof respect for rational_add)
              (rational_sub a b)
              (rational_sub a b)
              (rational_sub t t)
              rational_zero
              ((proof refl for rational_equiv) (rational_sub a b))
              ((proof self_is_zero for rational_sub) t))
            ((proof zero_r for rational_add) (rational_sub a b)));
    False ↦
      λabove.
        let inverted : IsTrue (rational_leq a b) =
          (proof total for rational_leq) b a above
        in
          (proof trans for rational_equiv)
            (rational_sub (rational_add a t) (rational_add b t))
            rational_zero
            (rational_sub a b)
            (rational_leq_sub_zero
              (rational_add a t)
              (rational_add b t)
              (rational_add_mono a b t t inverted ((proof refl for rational_leq) t)))
            ((proof sym for rational_equiv)
              (rational_sub a b)
              rational_zero
              (rational_leq_sub_zero a b inverted))
  }

theorem rational_sub_mul_scale
      (a : Rational) (b : Rational) (t : Rational) (ordered : Bool)
    : Equal Bool (rational_leq b a) ordered
      → rational_equiv
        (rational_sub (rational_mul a t) (rational_mul b t))
        (rational_mul (rational_sub a b) t) =
  match ordered {
    True ↦
      λbelow.
        let
          scaled_below : IsTrue (rational_leq (rational_mul b t) (rational_mul a t)) =
            rational_mul_mono b a t t below ((proof refl for rational_leq) t);
          width_cancel : rational_equiv
            (rational_add
              (rational_sub (rational_mul a t) (rational_mul b t))
              (rational_mul b t))
            (rational_mul a t) =
            (proof add_cancel for rational_sub)
              (rational_mul a t)
              (rational_mul b t)
              scaled_below;
          scaled_cancel : rational_equiv
            (rational_add (rational_mul (rational_sub a b) t) (rational_mul b t))
            (rational_mul a t) =
            (proof trans for rational_equiv)
              (rational_add (rational_mul (rational_sub a b) t) (rational_mul b t))
              (rational_mul (rational_add (rational_sub a b) b) t)
              (rational_mul a t)
              ((proof sym for rational_equiv)
                (rational_mul (rational_add (rational_sub a b) b) t)
                (rational_add (rational_mul (rational_sub a b) t) (rational_mul b t))
                (rational_distrib_r t (rational_sub a b) b))
              ((proof respect for rational_mul)
                (rational_add (rational_sub a b) b)
                a
                t
                t
                ((proof add_cancel for rational_sub) a b below)
                ((proof refl for rational_equiv) t))
        in
          rational_add_cancel_r
            (rational_sub (rational_mul a t) (rational_mul b t))
            (rational_mul (rational_sub a b) t)
            (rational_mul b t)
            ((proof trans for rational_equiv)
              (rational_add
                (rational_sub (rational_mul a t) (rational_mul b t))
                (rational_mul b t))
              (rational_mul a t)
              (rational_add (rational_mul (rational_sub a b) t) (rational_mul b t))
              width_cancel
              ((proof sym for rational_equiv)
                (rational_add (rational_mul (rational_sub a b) t) (rational_mul b t))
                (rational_mul a t)
                scaled_cancel));
    False ↦
      λabove.
        let inverted : IsTrue (rational_leq a b) =
          (proof total for rational_leq) b a above
        in
          (proof trans for rational_equiv)
            (rational_sub (rational_mul a t) (rational_mul b t))
            rational_zero
            (rational_mul (rational_sub a b) t)
            (rational_leq_sub_zero
              (rational_mul a t)
              (rational_mul b t)
              (rational_mul_mono a b t t inverted ((proof refl for rational_leq) t)))
            ((proof sym for rational_equiv)
              (rational_mul (rational_sub a b) t)
              rational_zero
              ((proof trans for rational_equiv)
                (rational_mul (rational_sub a b) t)
                (rational_mul rational_zero t)
                rational_zero
                ((proof respect for rational_mul)
                  (rational_sub a b)
                  rational_zero
                  t
                  t
                  (rational_leq_sub_zero a b inverted)
                  ((proof refl for rational_equiv) t))
                ((proof zero_l for rational_mul) t)))
  }

theorem rational_add_leq_shift
      (a : Rational) (b : Rational) (t : Rational)
    : Equal Bool (rational_leq (rational_add a t) (rational_add b t)) (rational_leq a b) =
  bool_eq_from_iff
    (rational_leq (rational_add a t) (rational_add b t))
    (rational_leq a b)
    (rational_add_leq_cancel_r a b t)
    (λordered. rational_add_mono a b t t ordered ((proof refl for rational_leq) t))

theorem rational_add_leq_cancel_r
      (a : Rational) (b : Rational) (t : Rational)
    : IsTrue (rational_leq (rational_add a t) (rational_add b t)) → IsTrue (rational_leq a b) =
  λshifted.
    trans
      Bool
      (rational_leq a b)
      (rational_leq (rational_sub (rational_add a t) t) (rational_sub (rational_add b t) t))
      True
      (sym
        Bool
        (rational_leq (rational_sub (rational_add a t) t) (rational_sub (rational_add b t) t))
        (rational_leq a b)
        ((proof respect for rational_leq)
          (rational_sub (rational_add a t) t)
          a
          (rational_sub (rational_add b t) t)
          b
          (rational_add_sub_cancel a t)
          (rational_add_sub_cancel b t)))
      (rational_sub_mono
        (rational_add a t)
        (rational_add b t)
        t
        t
        shifted
        ((proof refl for rational_leq) t))

theorem rational_add_sub_cancel
      (a : Rational) (t : Rational)
    : rational_equiv (rational_sub (rational_add a t) t) a =
  rational_add_cancel_r
    (rational_sub (rational_add a t) t)
    a
    t
    ((proof add_cancel for rational_sub) (rational_add a t) t (rational_leq_add_left a t))

theorem rational_leq_add_left
      (a : Rational) (t : Rational)
    : IsTrue (rational_leq t (rational_add a t)) =
  trans
    Bool
    (rational_leq t (rational_add a t))
    (rational_leq (rational_add rational_zero t) (rational_add a t))
    True
    (sym
      Bool
      (rational_leq (rational_add rational_zero t) (rational_add a t))
      (rational_leq t (rational_add a t))
      ((proof respect for rational_leq)
        (rational_add rational_zero t)
        t
        (rational_add a t)
        (rational_add a t)
        ((proof zero_l for rational_add) t)
        ((proof refl for rational_equiv) (rational_add a t))))
    (rational_add_mono
      rational_zero
      a
      t
      t
      (rational_zero_leq a)
      ((proof refl for rational_leq) t))

theorem rational_zero_leq (a : Rational) : IsTrue (rational_leq rational_zero a) =
  match a {
    MkRational n d ↦
      trans
        Bool
        (leq_nat (mul Zero (Suc d)) (mul n (Suc Zero)))
        (leq_nat Zero (mul n (Suc Zero)))
        True
        (cong
          Nat
          Bool
          (mul Zero (Suc d))
          Zero
          (λv. leq_nat v (mul n (Suc Zero)))
          ((proof zero_l for mul) (Suc d)))
        Proved
  }

theorem rational_mul_leq_scale
      (a : Rational) (b : Rational) (t : Rational)
    : IsTrue (leq_nat (Suc Zero) (numerator t))
      → Equal Bool (rational_leq (rational_mul a t) (rational_mul b t)) (rational_leq a b) =
  λpositive.
    bool_eq_from_iff
      (rational_leq (rational_mul a t) (rational_mul b t))
      (rational_leq a b)
      (rational_mul_leq_cancel_r a b t positive)
      (λordered. rational_mul_mono a b t t ordered ((proof refl for rational_leq) t))

theorem rational_mul_leq_cancel_r
      (a : Rational) (b : Rational) (t : Rational)
    : IsTrue (leq_nat (Suc Zero) (numerator t))
      → IsTrue (rational_leq (rational_mul a t) (rational_mul b t))
      → IsTrue (rational_leq a b) =
  match a {
    MkRational na da ↦
      match b {
        MkRational nb db ↦
          match t {
            MkRational p dt ↦
              match p {
                Zero ↦ λpositive. absurd positive;
                Suc n ↦
                  λpositive.
                    λscaled.
                      leq_nat_mul_right_cancel
                        (mul na (Suc db))
                        (mul nb (Suc da))
                        (add (mul (Suc n) dt) n)
                        (trans
                          Bool
                          (leq_nat
                            (mul (mul na (Suc db)) (mul (Suc n) (Suc dt)))
                            (mul (mul nb (Suc da)) (mul (Suc n) (Suc dt))))
                          (leq_nat
                            (mul (mul na (Suc n)) (mul (Suc db) (Suc dt)))
                            (mul (mul nb (Suc n)) (mul (Suc da) (Suc dt))))
                          True
                          (sym
                            Bool
                            (leq_nat
                              (mul (mul na (Suc n)) (mul (Suc db) (Suc dt)))
                              (mul (mul nb (Suc n)) (mul (Suc da) (Suc dt))))
                            (leq_nat
                              (mul (mul na (Suc db)) (mul (Suc n) (Suc dt)))
                              (mul (mul nb (Suc da)) (mul (Suc n) (Suc dt))))
                            (leq_nat_cong_both
                              (mul (mul na (Suc n)) (mul (Suc db) (Suc dt)))
                              (mul (mul na (Suc db)) (mul (Suc n) (Suc dt)))
                              (mul (mul nb (Suc n)) (mul (Suc da) (Suc dt)))
                              (mul (mul nb (Suc da)) (mul (Suc n) (Suc dt)))
                              (mul_scale_shuffle na (Suc n) (Suc db) (Suc dt))
                              (mul_scale_shuffle nb (Suc n) (Suc da) (Suc dt))))
                          scaled)
              }
          }
      }
  }

theorem leq_nat_cong_both
      (l : Nat) (lp : Nat) (r : Nat) (rp : Nat)
    : Equal Nat l lp → Equal Nat r rp → Equal Bool (leq_nat l r) (leq_nat lp rp) =
  λleft.
    λright.
      trans
        Bool
        (leq_nat l r)
        (leq_nat lp r)
        (leq_nat lp rp)
        (cong Nat Bool l lp (λv. leq_nat v r) left)
        (cong Nat Bool r rp (λv. leq_nat lp v) right)

theorem mul_scale_shuffle
      (a : Nat) (p : Nat) (c : Nat) (d : Nat)
    : Equal Nat (mul (mul a p) (mul c d)) (mul (mul a c) (mul p d)) =
  trans
    Nat
    (mul (mul a p) (mul c d))
    (mul a (mul p (mul c d)))
    (mul (mul a c) (mul p d))
    (sym
      Nat
      (mul a (mul p (mul c d)))
      (mul (mul a p) (mul c d))
      ((proof assoc for mul) a p (mul c d)))
    (trans
      Nat
      (mul a (mul p (mul c d)))
      (mul a (mul c (mul p d)))
      (mul (mul a c) (mul p d))
      (cong
        Nat
        Nat
        (mul p (mul c d))
        (mul c (mul p d))
        (λv. mul a v)
        (trans
          Nat
          (mul p (mul c d))
          (mul (mul p c) d)
          (mul c (mul p d))
          ((proof assoc for mul) p c d)
          (trans
            Nat
            (mul (mul p c) d)
            (mul (mul c p) d)
            (mul c (mul p d))
            (cong Nat Nat (mul p c) (mul c p) (λv. mul v d) ((proof comm for mul) p c))
            (sym Nat (mul c (mul p d)) (mul (mul c p) d) ((proof assoc for mul) c p d)))))
      ((proof assoc for mul) a c (mul p d)))

theorem rational_distrib_r
      (x : Rational) (y : Rational) (z : Rational)
    : rational_equiv
        (rational_mul (rational_add y z) x)
        (rational_add (rational_mul y x) (rational_mul z x)) =
  (proof trans for rational_equiv)
    (rational_mul (rational_add y z) x)
    (rational_add (rational_mul x y) (rational_mul x z))
    (rational_add (rational_mul y x) (rational_mul z x))
    ((proof trans for rational_equiv)
      (rational_mul (rational_add y z) x)
      (rational_mul x (rational_add y z))
      (rational_add (rational_mul x y) (rational_mul x z))
      ((proof comm for rational_mul) (rational_add y z) x)
      ((proof distrib_l for rational_mul) x y z))
    ((proof respect for rational_add)
      (rational_mul x y)
      (rational_mul y x)
      (rational_mul x z)
      (rational_mul z x)
      ((proof comm for rational_mul) x y)
      ((proof comm for rational_mul) x z))

theorem hull_width_bounds
      (a : Rational) (b : Rational) (c : Rational) (d : Rational) (x : Rational)
    : IsTrue (rational_leq a x)
      → IsTrue (rational_leq x b)
      → IsTrue (rational_leq c x)
      → IsTrue (rational_leq x d)
      → IsTrue
        (rational_leq
          (rational_sub (rational_max b d) (rational_min a c))
          (rational_add (rational_sub b a) (rational_sub d c))) =
  λax.
    λxb.
      λcx.
        λxd.
          let
            first_width = rational_sub b a;
            second_width = rational_sub d c;
            widths = rational_add first_width second_width;
            low = rational_min a c;
            high = rational_max b d;
            hull_width = rational_sub high low
          in
            match hull_low_cases a c (rational_leq a c) Refl {
              Inl low_a ↦
                match hull_high_cases b d (rational_leq b d) Refl {
                  Inl high_b ↦
                    (proof trans for rational_leq)
                      hull_width
                      first_width
                      widths
                      (rational_sub_mono high b low a high_b low_a)
                      ((proof trans for rational_leq)
                        first_width
                        (rational_add second_width first_width)
                        widths
                        (rational_leq_add_left second_width first_width)
                        (equiv_leq
                          (rational_add second_width first_width)
                          widths
                          ((proof comm for rational_add) second_width first_width)));
                  Inr high_d ↦
                    (proof trans for rational_leq)
                      hull_width
                      (rational_sub d a)
                      widths
                      (rational_sub_mono high d low a high_d low_a)
                      (hull_cross_width a b c d x ax xb cx xd)
                };
              Inr low_c ↦
                match hull_high_cases b d (rational_leq b d) Refl {
                  Inl high_b ↦
                    (proof trans for rational_leq)
                      hull_width
                      (rational_sub b c)
                      widths
                      (rational_sub_mono high b low c high_b low_c)
                      ((proof trans for rational_leq)
                        (rational_sub b c)
                        (rational_add second_width first_width)
                        widths
                        (hull_cross_width c d a b x cx xd ax xb)
                        (equiv_leq
                          (rational_add second_width first_width)
                          widths
                          ((proof comm for rational_add) second_width first_width)));
                  Inr high_d ↦
                    (proof trans for rational_leq)
                      hull_width
                      second_width
                      widths
                      (rational_sub_mono high d low c high_d low_c)
                      (rational_leq_add_left first_width second_width)
                }
            }

theorem hull_cross_width
      (a : Rational) (b : Rational) (c : Rational) (d : Rational) (x : Rational)
    : IsTrue (rational_leq a x)
      → IsTrue (rational_leq x b)
      → IsTrue (rational_leq c x)
      → IsTrue (rational_leq x d)
      → IsTrue
        (rational_leq (rational_sub d a) (rational_add (rational_sub b a) (rational_sub d c))) =
  λax.
    λxb.
      λcx.
        λxd.
          (proof trans for rational_leq)
            (rational_sub d a)
            (rational_add (rational_sub x a) (rational_sub d x))
            (rational_add (rational_sub b a) (rational_sub d c))
            (equiv_leq
              (rational_sub d a)
              (rational_add (rational_sub x a) (rational_sub d x))
              ((proof sym for rational_equiv)
                (rational_add (rational_sub x a) (rational_sub d x))
                (rational_sub d a)
                (interval_split_width a d x ax xd)))
            (rational_add_mono
              (rational_sub x a)
              (rational_sub b a)
              (rational_sub d x)
              (rational_sub d c)
              (rational_sub_mono x b a a xb ((proof refl for rational_leq) a))
              (rational_sub_mono d d x c ((proof refl for rational_leq) d) cx))

fn hull_low_cases
      (a : Rational) (c : Rational) (ordered : Bool)
    : Equal Bool (rational_leq a c) ordered
      → Or
        (IsTrue (rational_leq a (rational_min a c)))
        (IsTrue (rational_leq c (rational_min a c))) =
  match ordered {
    True ↦
      λbelow.
        Inl
          (IsTrue (rational_leq a (rational_min a c)))
          (IsTrue (rational_leq c (rational_min a c)))
          ((proof greatest for rational_min) a c a ((proof refl for rational_leq) a) below);
    False ↦
      λabove.
        Inr
          (IsTrue (rational_leq a (rational_min a c)))
          (IsTrue (rational_leq c (rational_min a c)))
          ((proof greatest for rational_min)
            a
            c
            c
            ((proof total for rational_leq) a c above)
            ((proof refl for rational_leq) c))
  }

fn hull_high_cases
      (b : Rational) (d : Rational) (ordered : Bool)
    : Equal Bool (rational_leq b d) ordered
      → Or
        (IsTrue (rational_leq (rational_max b d) b))
        (IsTrue (rational_leq (rational_max b d) d)) =
  match ordered {
    True ↦
      λbelow.
        Inr
          (IsTrue (rational_leq (rational_max b d) b))
          (IsTrue (rational_leq (rational_max b d) d))
          ((proof least for rational_max) b d d below ((proof refl for rational_leq) d));
    False ↦
      λabove.
        Inl
          (IsTrue (rational_leq (rational_max b d) b))
          (IsTrue (rational_leq (rational_max b d) d))
          ((proof least for rational_max)
            b
            d
            b
            ((proof refl for rational_leq) b)
            ((proof total for rational_leq) b d above))
  }

fn interval_split_cases
      (lo : Rational) (hi : Rational) (m : Rational) (x : Rational) (b : Bool)
    : Equal Bool (rational_leq x m) b
      → IsTrue (rational_leq lo x)
      → IsTrue (rational_leq x hi)
      → Or
        (IsTrue (interval_contains (MkInterval lo m) x))
        (IsTrue (interval_contains (MkInterval m hi) x)) =
  match b {
    True ↦
      λbelow.
        λlower.
          λupper.
            Inl
              (IsTrue (interval_contains (MkInterval lo m) x))
              (IsTrue (interval_contains (MkInterval m hi) x))
              ((proof intro for bool_and) (rational_leq lo x) (rational_leq x m) lower below);
    False ↦
      λabove.
        λlower.
          λupper.
            Inr
              (IsTrue (interval_contains (MkInterval lo m) x))
              (IsTrue (interval_contains (MkInterval m hi) x))
              ((proof intro for bool_and)
                (rational_leq m x)
                (rational_leq x hi)
                ((proof total for rational_leq) x m above)
                upper)
  }
```

The inclusion test compares rational values, not constructor spellings:
`interval_inside [a,b] [c,d]` holds precisely when `c ≤ a` and `b ≤ d`.
The nine laws lift membership and arithmetic through that test.

## 3. Using it

Membership includes each endpoint of a nonempty closed interval. For a point
interval, the same rational value supplies both bounds:

```ken example
const interval_unit : Rational = MkRational (Suc Zero) Zero

const interval_at_unit : Interval = MkInterval interval_unit interval_unit

theorem interval_unit_member
    : Equal Bool (interval_contains interval_at_unit interval_unit) True =
  Proved

theorem interval_unit_inside_itself
    : Equal Bool (interval_inside interval_at_unit interval_at_unit) True =
  Proved
```

`interval_add` combines lower with lower and upper with upper;
`interval_mul` does the same for multiplication. The latter formula uses
non-negative rational values and does not apply unchanged to signed values.
An inverted input still has a well-defined arithmetic result: it need not
produce another empty interval because the enclosure laws require members
of both inputs. `interval_width` subtracts the stored lower endpoint from the
upper endpoint by value, truncating an inverted interval's width at zero.
An inverted interval may pass the endpoint-inclusion test for a wider interval,
but vacuous inclusion of empty member sets does not prove
endpoint inclusion without a member witness.

## 4. Laws & proofs

The addition and multiplication enclosure proofs split both stored endpoints,
then project the lower and upper comparisons from each membership premise.
The matching monotonicity theorem lifts the two lower comparisons to the
result's lower endpoint and the two upper comparisons to its upper endpoint.
The Boolean conjunction introduction proof assembles result membership.

Hull's two laws use the corresponding Rational min/max bounds and order
transitivity to lift a member of either input into the hull. Intersection
soundness projects membership into both inputs from the lower maximum and
upper minimum, assembling ambient Ω-valued `And`. Completeness applies the
Rational max least-upper and min greatest-lower proofs to a common member.
All four proofs use value order, not structural equality or an ordered-endpoint
premise.

Inclusion soundness composes each endpoint comparison with a member's lower
or upper comparison. Reflexivity uses rational order reflexivity on both
stored endpoints. Addition and multiplication isotonicity apply the checked
Rational monotonicity laws separately to the lower and upper bounds. Hull and
intersection inclusions use Rational min/max bounds, even for inverted inputs.
In the witnessed converse, a member `q` establishes `a ≤ q ≤ b`; this makes
both inner endpoints members, and applying pointwise inclusion to them yields
the outer bounds.

For distributivity, each law splits the three intervals and proves both
endpoint comparisons separately. The left pair uses Rational's checked
left-distributivity value law in opposite directions. The right pair uses
the private `rational_distrib_r` derivation from Rational's multiplication
commutativity and left distributivity; `equiv_leq` turns each Rational value
equivalence into the corresponding checked order comparison. Neither stage
exports a new Rational law or assumes an interval commutativity law.

Inclusion transitivity composes the two checked endpoint comparisons through
Rational order transitivity. The addition and multiplication swap laws turn
Rational value commutativity into endpoint comparisons using the existing
private `equiv_leq` proof. Hull and intersection swaps use the checked Rational
min/max bounds. Applying a swap law in each argument order gives mutual
endpoint-value inclusion, not structural equality of stored intervals.
Mutual inclusion supplies both orders on each stored endpoint; the left
and right conjunction projections feed Rational's checked antisymmetry law.
The two resulting proofs establish `rational_equiv` for the lower and upper
pairs separately, not structural equality of rational spellings.

The associativity laws split three intervals, then use Rational's checked
addition or multiplication associativity in opposite directions for the low
and high endpoints. The private `equiv_leq` bridges value equivalence into
the corresponding order comparisons. Each operation has a law in both
grouping directions, including on inverted intervals; no new Rational
export or structural interval equality is assumed.

The two bound laws split the three intervals and use Rational's checked
min-greatest and max-least proofs on opposite endpoints. A common outer
interval contains both hull operands and so contains their hull; a common
inner interval lies inside both intersection operands and so lies inside
their intersection. These endpoint-value proofs require no nonempty or
ordered-endpoint premise, including for inverted intervals.

The two absorption laws apply the bound laws without splitting endpoints.
`interval_inside_intersect_hull_left` passes `interval_intersect_greatest`
reflexivity and the left hull inclusion; `interval_hull_intersect_inside_left`
passes `interval_hull_least` reflexivity and the left intersection inclusion.
Each partner direction is an instance of one of those two inclusion laws, so
both absorptions hold as mutual endpoint-value inclusion, not structural
equality.

Hull regrouping uses `interval_hull_least` to gather each operand into the
other grouping: the left hull is included directly, while the inner hull is
included by its two operands. Intersection regrouping uses
`interval_intersect_greatest` to bound each nested intersection by the other
grouping's two operands. Transitivity connects each nested inclusion. This
argument does not require an interval to have an ordered pair of endpoints,
and proves mutual endpoint-value inclusion, not structural equality.
The two idempotence laws match on the interval and rewrite each stored
endpoint using the corresponding Rational self law lifted by `cong`.

Point zero and point one act as left units for endpoint-value inclusion in
both directions. Each proof splits the interval's two stored endpoints, uses
Rational's left-unit value law for each endpoint, and turns that equivalence
into an order comparison through the private `equiv_leq`. The proof applies
to inverted intervals without requiring membership or ordered endpoints.
Right-unit inclusions compose the public swap, left-unit and transitivity
laws; no separate right-unit theorem is exported. Both left-zero absorption
laws split the endpoints and turn Rational's `zero_l for rational_mul` into
their endpoint comparisons through the private `equiv_leq`. Right-zero
absorption follows from the public multiplication swap, left-zero absorption
and inclusion transitivity; no separate right-zero theorem is exported.

A point interval contains its defining value by rational order reflexivity.
Conversely, membership in a point interval forces order in both directions,
so rational antisymmetry proves value equivalence. Membership in any fixed
interval respects rational-value equivalence: the checked respect proof for
`rational_leq` transports each bound through a value-equivalent member, and
Boolean conjunction introduction joins the two resulting comparisons.
An inverted endpoint comparison rules out any member: projecting the two
membership comparisons and composing them gives the ordered comparison, a
contradiction. Conversely, an ordered interval contains both endpoints by
reflexivity and conjunction introduction. These three laws add no premise
beyond the stated endpoint order.
Public `interval_point_contains` composes with this law to show that every
value equivalent to a point's stored endpoint belongs to that point interval;
no separate converse law or new premise is exported. Endpoint-wise arithmetic
of two point intervals constructs exactly the same interval as the point at
the arithmetic result; those final equations use structural `Equal Interval`.

The point-width proof is Rational subtraction's checked self-zero proof after
unfolding `interval_point` and `interval_width`. For addition, both intervals'
endpoints must be ordered: Rational's checked two-input subtraction law proves
that width distributes over the endpoint-wise sum. For ordered operands, the
product-width proof uses Rational's public right-add cancellation to remove
the common `lo1·lo2` from the product-width and endpoint-width sums. All
three results compare rational values through `rational_equiv`, not stored
fraction spellings. These laws do not determine width on their own; the
definition uses `rational_sub hi lo`, and a nonzero-width value checks that
formula separately.

`interval_width_add_point` preserves width without the two endpoint-order
premises of `interval_width_add`. When the endpoints are ordered,
subtraction distributes over the shifted endpoints, the point contributes
zero width, and Rational's right unit removes that zero. When the interval
is inverted, totality gives the reverse comparison and adding the same
point preserves it. Both endpoint differences then truncate to zero.

`interval_width_mul_point` scales width by the point's value, with no
endpoint-order or positive-factor premise. When the endpoints are ordered,
scaling preserves their order. Both the width of the scaled interval and the
scaled width recover the scaled upper endpoint when added to the scaled
lower endpoint: one by subtraction cancellation, the other by distributivity
and subtraction cancellation. Right-add cancellation equates them. For
inverted endpoints, scaling preserves the reverse order, so both differences
truncate to zero. A zero factor is covered by the same argument.

`interval_width_inside` uses the two comparisons from endpoint inclusion
as the premises of `rational_sub_mono`, including when the inner interval is
inverted and its width truncates to zero. `interval_width_bounds_sub` projects
the upper comparison from y's containment and the lower comparison from x's
containment, then applies `rational_sub_mono` once to bound their truncated
difference by the interval's width. If that width is equivalent to zero,
`interval_width_zero_equiv` applies the bound in both argument orders and
turns each truncated difference's zero comparison into a value comparison.
Rational order antisymmetry then equates the two contained values. Its
private subtraction helpers expose this order consequence of truncation;
no new Rational or Nat API is required. Composing the public law with
`interval_width_point` shows that any two members of a point interval are
value-equivalent, even if their Rational spellings differ. Neither theorem
claims structural equality of those spellings.

`interval_width_inverted lo hi` proves that the width is equivalent to zero
when `rational_leq lo hi` is `False`. Rational order totality gives `hi ≤ lo`,
and the existing private `rational_leq_sub_zero hi lo` uses that comparison to
show that `rational_sub hi lo` truncates to zero. This is the difference
computed by `interval_width (MkInterval lo hi)`; the law compares rational
values, not their stored representations.

### Splitting an enclosure (§21)

`interval_split_covers lo hi m x` takes evidence that `x` belongs to
`MkInterval lo hi` and returns evidence that it belongs to `MkInterval lo m`
(`Inl`) or `MkInterval m hi` (`Inr`). The result is a Type-sorted `Or`, so a
client can match on it to use the evidence for the returned half. The split
point need not lie between the endpoints: one half may be inverted and the
other still contains `x`.

The private `interval_split_cases` pairs the comparison `x ≤ m` with its
Boolean result. If it is true, the original lower bound and `x ≤ m` give
lower-half membership. If it is false, Rational order totality gives `m ≤ x`,
which combines with the original upper bound to give upper-half membership.

### Adding the widths of a split (§22)

If `lo ≤ m ≤ hi`, the two half-widths add to the original width by rational
value. A split at either endpoint is allowed: that half has width zero.
Unlike the membership law, this law requires the split point to be between
`lo` and `hi`. For example, splitting `[1, 5]` at `7` gives widths six and
zero rather than a sum of four, because subtraction truncates at zero.

The proof adds `lo` to both the sum and the original width. On the sum
side, it rearranges the terms to add `lo` to the lower half-width, recovering
`m`. Adding `m` to the upper half-width recovers `hi`. The original width
plus `lo` also recovers `hi`, since `lo ≤ hi` follows by transitivity.
Rational right-add cancellation removes the common `lo`.

### Reassembling a split (§23)

When `lo ≤ m ≤ hi`, `interval_split_hull_inside` places the hull of the two
halves inside `MkInterval lo hi`. The converse, `interval_inside_split_hull`,
needs no order premises: taking the minimum lower bound and maximum upper
bound cannot exclude a point of the original interval. These laws compare
endpoint values, not stored interval structure. For instance, splitting
`[0, 1]` at `1/2` gives mutual inclusion, while splitting at `2` gives a
hull of `[0, 2]`, which is not inside `[0, 1]`.

To carry a member of either half into the whole, compose
`interval_inside_hull_left` or `interval_inside_hull_right` with
`interval_split_hull_inside` using `interval_inside_trans`, then apply
`interval_inside_sound`. Direct inclusion of just the lower half needs
only `m ≤ hi`; direct inclusion of just the upper half needs only `lo ≤ m`.

### Shifting by a point (§24)

`interval_add_point_exact i t x` equates the Boolean membership of `x + t`
in `interval_add i (interval_point t)` with that of `x` in `i`. Unlike
`interval_add_encloses`, it also transports membership back to the original
interval. It needs no endpoint-order premise: the proof cancels the same
shift in each comparison, even for inverted intervals. This is equality of
membership decisions, not of stored endpoint spellings.

For `[1, 2]` shifted by `1`, membership of `x + 1` in `[2, 3]` implies
membership of `x` in `[1, 2]`, even when `x` is unknown. An unshifted
member need not belong to the shifted interval: `1` belongs to `[1, 2]`
but not to `[2, 3]`.

### Scaling by a positive point (§25)

`interval_mul_point_exact i t x` equates membership of `x·t` in
`interval_mul i (interval_point t)` with membership of `x` in `i`, provided
`t` has a nonzero numerator. Unlike `interval_mul_encloses`, the equality
also transports membership back to the original interval. It compares the
two bounds separately, so it needs no endpoint-order premise.

For `[1, 2]` scaled by `2`, membership of `x·2` in `[2, 4]` implies
membership of `x` in `[1, 2]` even when `x` is unknown. Zero cannot be
used: `[1, 2]` scales to `[0, 0]`, which contains `5·0` although `[1, 2]`
does not contain `5`.

### Bounding the width of a hull (§29)

If the same point `x` belongs to `i` and `j`, `interval_width_hull i j x`
bounds the width of their hull by the sum of their widths. For `[0, 2]` and
`[1, 3]`, the point `1` belongs to both, and the hull has width three against a
sum of four. Without a shared member the claim can fail: `[0, 1]` and `[2, 3]`
have a hull of width three but a sum of two.

The proof opens both intervals and projects the four endpoint comparisons
from the two membership proofs. When both hull endpoints come from one
interval, its width already fits within the sum. When the endpoints come
from different intervals, the proof splits that span at `x`. Each piece is
bounded by the width of its own interval by subtraction monotonicity; adding
the two bounds gives the result.

## 5. Design notes

Bounds use `rational_leq`, not structural equality of `Rational`: different
constructor spellings can denote the same exact value. By contrast,
`Equal Interval` concerns stored endpoint spellings, so equal membership sets
need not imply structural equality. The result of arithmetic on an empty
interval is defined by its endpoint formula; no result-emptiness law is
claimed. Intersection of disjoint operands returns an inverted interval;
hull may retain a bound from an empty operand. Neither operation normalizes
equivalent rational spellings, so structural commutativity and associativity
are not claimed. Idempotence holds structurally because combining an operand
with itself selects its own stored endpoints, as `interval_hull_idempotent`
and `interval_intersect_idempotent` prove. The associativity laws give mutual
inclusion by endpoint value, not a generic structural `Equal Interval` claim.
Closed regroupings can coincide in stored spelling even though open
regroupings are not convertible. Inclusion does not equate empty intervals
or normalize rational spellings; its converse requires an actual inner member.
Both distributive directions hold for inverted inputs without asserting
structural `Equal Interval`: different endpoint spellings may denote equal
Rational values. Interval subtraction, signed arithmetic, division near zero
and floating rounding remain outside this non-negative exact interval API.
Truncated Rational subtraction and interval width are present; signed and
interval subtraction are not.

## 6. References

- **Wikipedia** —
  [Interval arithmetic](https://en.wikipedia.org/wiki/Interval_arithmetic)
  — orientation on interval enclosures; this exact non-negative formulation
  deliberately has a smaller operation set.
- **Ken specification** —
  [Exact numerical intervals](../../../../spec/50-stdlib/68-numerical.md)
  — normative contract for inclusive membership, endpoint arithmetic and laws.
- **Rational provider** — [Exact rational values](../../Data/Numeric/Rational.ken.md)
  — the value order, monotonicity and min/max proofs reused here.

## 7. Trust & derivation

1. **Public API.** `Interval`, `MkInterval`, `interval_contains`,
   `interval_add`, `interval_mul`, `interval_point`, `interval_width`,
   `interval_hull`, `interval_intersect`, `interval_inside` and
   `interval_split_covers` form the public contract with sixty-nine checked
   public theorems, including `interval_width_add_point`, `interval_width_mul`,
   `interval_width_mul_point`, `interval_width_inside`,
   `interval_width_bounds_sub`, `interval_width_zero_equiv`,
   `interval_width_inverted`, `interval_split_width`, `interval_width_hull`,
   `interval_split_hull_inside` and `interval_inside_split_hull`. Section 23
   adds two theorems and leaves the nine public functions and all operation
   and law types from §§1–22 unchanged.
   Section 24 adds `interval_add_point_exact` and leaves the nine public
   functions and all operation and law types from §§1–23 unchanged.
   Section 25 adds `interval_mul_point_exact` and leaves the nine public
   functions and all operation and law types from §§1–24 unchanged.
   Section 26 adds `interval_width_add_point` and leaves the nine public
   functions and all operation and law types from §§1–25 unchanged.
   Section 27 adds `interval_width_mul_point` and leaves the nine public
   functions and all operation and law types from §§1–26 unchanged.
   Section 28 adds `interval_width_inverted` and leaves the nine public
   functions and all operation and law types from §§1–27 unchanged.
   Section 29 adds `interval_width_hull` and leaves the nine public functions
   and all operation and law types from §§1–28 unchanged.
2. **Source map.** [Definition](#2-definition) has every exported law and
   operation, [Using it](#3-using-it) checks construction and membership,
   and [Laws & proofs](#4-laws--proofs) explains the proof families,
   including endpoint inclusion, its witnessed converse, the four
   distributivity/factoring inclusions, hull/intersection regrouping, the
   four point-unit inclusions, two point-zero absorption inclusions,
   and the point, ordered-addition, inside-monotonicity, zero-width
   member-equivalence and split-width proofs.
   [Shifting by a point](#shifting-by-a-point-24) explains the exact
   addition membership law, and
   [Scaling by a positive point](#scaling-by-a-positive-point-25) explains
   the multiplication law. The two laws occur in that order between
   `interval_mul_point` and `interval_width_point`. The private width helpers
   `rational_leq_sub_zero`, `rational_sub_add_shift` and
   `rational_sub_mul_scale` precede the shift helpers. The last compares
   truncated differences before and after scaling. The five shift helpers
   end at `rational_zero_leq`;
   the scale helpers `rational_mul_leq_scale`, `rational_mul_leq_cancel_r`,
   `leq_nat_cong_both` and `mul_scale_shuffle` follow before
   `rational_distrib_r`. All these helpers are private.
3. **Derivation.** Carrier endpoints and exact arithmetic come from the
   rational package. Enclosure uses its public checked two-input addition
   and multiplication monotonicity; point soundness uses rational order
   reflexivity and antisymmetry. Hull and intersection reuse the six public
   Rational min/max bounds for inclusion and their two attached self laws
   for structural idempotence, with no local copy of scalar order proofs.
   Inclusion soundness reuses transitivity; its isotonicity reuses Rational
   monotonicity, and its four bound laws reuse those min/max proofs. The
   four distributive inclusions reuse Rational's checked `distrib_l` and
   `comm` laws through two private proof stages. Inclusion transitivity reuses
   Rational order transitivity; endpoint antisymmetry projects the two
   comparisons from each inclusion and applies Rational's checked
   `rational_leq::antisym`. The four swap inclusions reuse Rational
   commutativity or public min/max bounds without a new helper. Hull and
   intersection regrouping reuse only the public bound and transitivity laws.
   The four point-unit inclusions reuse Rational's left-unit value proofs
   through the existing private `equiv_leq`; the two point-zero absorption
   inclusions reuse Rational's left-zero multiplication proof in the same way.
   Membership transport uses Rational's checked `rational_leq` respect proof
   on both endpoints; `interval_point_contains` derives point completeness.
   Inverted emptiness composes the member's two checked comparisons against
   the false endpoint order; each ordered endpoint uses reflexivity and
   conjunction introduction. Neither family adds a helper. Width under
   inclusion uses Rational's two-sided subtraction monotonicity with the
   inclusion comparisons as its only premises. Product width uses checked
   multiplication monotonicity and distributivity over addition, then public
   Rational right-add cancellation to remove the common `lo1·lo2`.
   The [§20 zero-width law](../../../../spec/50-stdlib/68-numerical.md)
   composes the two public contained-difference bounds with zero width;
   private `nat_sub_zero_leq`, `rational_sub_zero_numerator` and
   `rational_sub_zero_leq` turn both truncated differences into order
   comparisons, and public Rational antisymmetry concludes value
   equivalence. These helpers are not part of the public API.
   The inverted-width law uses Rational order totality and the existing
   private `rational_leq_sub_zero`, with no new helper.
   [Splitting an enclosure](#splitting-an-enclosure-21) reuses Rational order
   totality and Boolean conjunction proofs through the private split helper.
   [Adding the widths of a split](#adding-the-widths-of-a-split-22) uses public
   Rational order transitivity and addition/subtraction cancellation, with no
   new helper or import.
   [Reassembling a split](#reassembling-a-split-23) uses `interval_hull_least`
   and the public Rational min/max bound laws without new helpers.
   [Bounding the width of a hull](#bounding-the-width-of-a-hull-29) uses
   `hull_width_bounds` to combine the endpoint cases and `hull_cross_width`
   to split a span across the two intervals. The cases use the public
   min/max bounds without unfolding the private Rational selector.
   `hull_low_cases` and `hull_high_cases` match on a Boolean binder and
   carry the comparison as an equality. They are functions because their
   `Or` result classifies at `Type`, not `Omega`. All four helpers are private.
   The point-shift proof uses `rational_add_leq_shift` on both bounds.
   Its forward implication uses addition monotonicity; its converse,
   `rational_add_leq_cancel_r`, uses subtraction monotonicity and transports
   both results along `rational_add_sub_cancel`. For that cancellation,
   `rational_leq_add_left` supplies the premise that prevents truncation,
   using `rational_zero_leq` and Nat multiplication's left-zero law.
   LawfulClasses' public `bool_eq_from_iff` joins the two implications.
   The five helpers are not part of the public API, and no Rational export
   is needed.
   The point-scale proof uses `rational_mul_mono` to preserve order. To
   reflect it, `mul_scale_shuffle` exposes the common successor factor in
   both cross products and `leq_nat_mul_right_cancel` cancels it. The proof
   imports public Nat `add` to name that factor's predecessor and imports
   the Nat cancellation law itself. `bool_eq_from_iff` joins the two
   implications; `cong` lifts the equal comparisons through `bool_and`.
4. **Trusted-base delta.** Zero: all sixty-nine theorems and the split cover
   function have checked bodies, and the package declares no `Axiom` or new
   primitive. Imported rational, natural-number and logical providers retain
   their inherited trust.
5. **Validation.** The
   [arithmetic seed](../../../../conformance/stdlib/numerical/seed-rational-interval.md)
   [hull/intersection seed](../../../../conformance/stdlib/numerical/seed-interval-hull-intersection.md)
   [inclusion seed](../../../../conformance/stdlib/numerical/seed-interval-inclusion.md)
   [inverted-emptiness seed](../../../../conformance/stdlib/numerical/seed-interval-inverted-empty.md)
   [distributivity seed](../../../../conformance/stdlib/numerical/seed-interval-distributivity.md)
   [inclusion-order seed](../../../../conformance/stdlib/numerical/seed-interval-inside-order.md)
   [associativity seed](../../../../conformance/stdlib/numerical/seed-interval-associativity-inside.md)
   [bound-laws seed](../../../../conformance/stdlib/numerical/seed-interval-hull-intersect-bounds.md)
   and [absorption seed](../../../../conformance/stdlib/numerical/seed-interval-hull-intersect-absorption.md)
   supply separately constructed positive values and false controls;
   those finite cases do not replace the generic checked proof bodies. The
   [§10 seed](../../../../conformance/stdlib/numerical/seed-interval-point-units.md)
   is authored but has not been Ken-checked or officially conformance-run.
   The distributivity seed's accepting client and dropped-product refusal, and the
   inclusion-order seed's accepted client and two chain refusals, run in package
   tests. The associativity seed's whole accepted client, including its two
   closed `Refl` controls, and isolated false prefix-inclusion claim are checked
   by the candidate's `cat_numeric_interval_associativity_inside` package test.
   The §7 package test root-loads both generic bound proofs, checks the whole
   accepted bound-laws seed and refuses its isolated false hull claim.
   The §8 `cat_numeric_interval_hull_intersect_absorption` package test checks
   the complete accepted absorption seed and its isolated moved-argument
   refusal against the two new public laws. The §9 package test checks four
   generic regrouping exports, three-interval computations, inverted inputs
   and the dropped-third-operand refusal. Its own fixture is not an official
   conformance seed. The §10 package test checks all four generic left-point
   laws, derives the four right-point forms from public exports, and separates
   an accepted one-point product from a false zero-point product using `Proved`
   on the same interval. These closed cases do not execute a §10 conformance
   seed. The
   [§12 seed](../../../../conformance/stdlib/numerical/seed-interval-contains-respect.md)
   states accepted transport and two isolated refusals but has not been
   officially conformance-run. The §12 package test checks generic membership
   transport and derived point completeness, plus accepted
   half-to-two-quarters membership and
   same-form `Proved` control before isolating both the false two-sixths
   membership and its invalid equivalence premise. The interval-inside
   antisymmetry package test checks both open endpoint-value results and a
   closed equal-value pair, then rejects a one-way enclosure and a structural
   equality ascription. Its local fixtures do not execute a separately
   authored conformance seed. The width-inside package test checks the seven
   open subtraction and width laws, independent closed widths, and three
   false claims after fresh same-form controls. The width-multiplication
   package test checks the open law, an independent product width and the
   public Rational cancellation import; it rejects the product-of-widths
   and both missing-order-premise claims after fresh same-form controls.
   The width-bound package test checks the open law and two closed bounds,
   including a tight endpoint case. It accepts the same narrow interval and
   x with y=2, then refuses the false y-containment proof for y=5. The
   zero-width package test checks the public open law and exact trust
   identities, then contrasts equivalent contained members in a point-width
   interval with a positive-width interval that cannot supply the zero-width
   premise. The interval-idempotence seed and
   `cat_numeric_interval_hull_intersect_idempotent` package test check both
   open laws and stored values at three intervals, and isolate the false
   equal-value-but-different-spelling claim. The split-cover package test
   checks an open client, both exclusive halves, exterior and endpoint splits,
   rejection of a false lower-half claim, and unchanged trusted identities.
   The [§24 seed][add-point-exact-seed] pairs an open converse with two
   dropped-shift refusals. The point-shift package test checks these cases,
   the owned law and its use in the converse, helper privacy, and unchanged
   trusted identities through Rational and RationalInterval. Its closed
   exclusion also computes without the law, so it is a usage example,
   not evidence for the converse. The [§25 seed][mul-point-exact-seed]
   pairs an open positive-scale converse with the corresponding refusal at
   zero. The closed membership decisions and the refutation of premise-free
   scaling explain why the positivity premise is necessary independently
   of the refusal. The point-scale package test checks these cases, law
   ownership and citation, helper privacy, and unchanged trusted identities.
   The [§26 seed][add-point-width-seed] and width-shift package test pair
   the open point-addition law with a false point-multiplication claim, backed
   by independent width computations before the refusal.
   The [§27 seed][mul-point-width-seed] and point-scaling width package test
   pair an open use of the width law with refused addition claims. The
   closed controls check that scaling `[1, 3]` by `2` gives width `4`, while
   shifting by `2` gives width `2`, and that the inverted `[3, 1]` still has
   width zero after scaling.
   The [§28 seed][inverted-width-zero-seed] and the inverted-width package
   test pair the open law with two independent closed widths and refuse the
   zero-width claim for `[1, 3]` both directly and by the law with a false
   premise.
   The [§29 seed][hull-width-overlap-seed] pairs the open law with an overlap
   example and disjoint refusals. The hull-width package test checks the open
   and closed law applications, separately computes each hull width and
   width sum, then isolates both noncomputing open claims and both disjoint
   claims. It also checks helper privacy and unchanged trusted identities.
   These package tests do not establish official conformance-runner execution,
   CI, publication or landing.

[add-point-exact-seed]: ../../../../conformance/stdlib/numerical/seed-interval-add-point-exact.md
[mul-point-exact-seed]: ../../../../conformance/stdlib/numerical/seed-interval-mul-point-exact.md
[add-point-width-seed]: ../../../../conformance/stdlib/numerical/seed-interval-add-point-width.md
[mul-point-width-seed]: ../../../../conformance/stdlib/numerical/seed-interval-mul-point-width.md
[inverted-width-zero-seed]: ../../../../conformance/stdlib/numerical/seed-interval-inverted-width-zero.md
[hull-width-overlap-seed]: ../../../../conformance/stdlib/numerical/seed-interval-hull-width-overlap.md
