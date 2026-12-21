# Human-readable size scaling

Round a count upward and render it with a decimal or binary unit suffix.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A display such as `1.2k` tells the reader the scale of a count without
printing every digit. This package rounds upward **exactly**: the displayed
quantity is never less than the input. It accepts binary naturals in the
unsigned 64-bit domain and produces C-locale ASCII bytes. The operation
has no field, padding, newline, or I/O policy.

## Definition

The scale selects base 1000 or 1024. Compare the input with each unit's
carry limit `(base − 1) × unit_power`, starting at the first scaled unit.
An input past that limit advances to the next unit, unless already at E.
At the selected unit, the tenths route is taken when `10 × input` is at
most `99 × unit_power`. Otherwise divide the original input to select the
whole coefficient. Both routes round up by increasing the floor quotient
exactly when the remainder is nonzero.

```ken
import Capability.Parsing.Numeric (render_decimal)

import Data.Numeric.Binary
  (BinPos,
    PosOne,
    PosBit,
    BinNat,
    BinZero,
    BinOf,
    nat_of_bin,
    bin_of_nat,
    bin_leq,
    bin_add,
    bin_mul,
    bin_divmod,
    bin_width)

import Core.Classes.LawfulClasses (IsTrue, leq_nat, bool_and, bool_or, or_left, or_right)

import Core.Logic.Conjunction (and)

import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_r, mul_add_distrib_l)

import Data.Numeric.Nat.Order
  (lt_nat,
    sub,
    leq_nat_add_mono,
    leq_nat_mul_right_mono,
    leq_nat_add_left_bound,
    leq_nat_successor_bound)

pub data HumanScale = HumanSi | HumanIec | HumanIecI

export HumanSi, HumanIec, HumanIecI

pub data HumanSize = HumanExact Nat | HumanTenths Nat Nat | HumanWhole Nat Nat

export HumanExact, HumanTenths, HumanWhole

pub fn human_size (s : HumanScale) (n : BinNat) : Bytes = human_render s (human_size_of s n)

pub fn human_base (s : HumanScale) : Nat = nat_value (scale_base s)

fn nat_value (b : BinPos) : Nat = nat_of_bin (BinOf b)

fn before_base_nat (s : HumanScale) : Nat = sub (human_base s) one

pub fn human_unit_power (s : HumanScale) (k : Nat) : Nat =
  nat_value (bin_power (scale_base s) k)

fn bin_power (base : BinPos) (k : Nat) : BinPos =
  match k {
    Zero ↦ PosOne;
    Suc j ↦ positive (bin_mul (BinOf base) (BinOf (bin_power base j)))
  }

fn positive (b : BinNat) : BinPos =
  match b {
    BinOf p ↦ p;
    BinZero ↦ PosOne
  }

fn rank_search (n : BinNat) (base : BinPos) (last : BinNat) (k : Nat) (left : Nat) : Nat =
  match left {
    Zero ↦ k;
    Suc more ↦
      match bin_leq n (bin_mul last (BinOf (bin_power base k))) {
        True ↦ k;
        False ↦ rank_search n base last (Suc k) more
      }
  }

fn human_rank (s : HumanScale) (n : BinNat) : Nat =
  rank_search n (scale_base s) (before_base s) one five

pub fn human_size_of (s : HumanScale) (n : BinNat) : HumanSize =
  size_branch s n (bin_leq (BinOf (scale_base s)) n)

fn size_branch (s : HumanScale) (n : BinNat) (scaled : Bool) : HumanSize =
  match scaled {
    False ↦ HumanExact (nat_of_bin n);
    True ↦ select_precision n (human_rank s n) (bin_power (scale_base s) (human_rank s n))
  }

fn select_precision (n : BinNat) (k : Nat) (p : BinPos) : HumanSize =
  precision_branch n k p (precision_flag n p)

fn precision_flag (n : BinNat) (p : BinPos) : Bool =
  bin_leq (times_ten n) (bin_mul bound_tenths (BinOf p))

fn times_ten (n : BinNat) : BinNat = bin_mul n (BinOf dec_ten)

fn precision_branch (n : BinNat) (k : Nat) (p : BinPos) (fractional : Bool) : HumanSize =
  match fractional {
    True ↦ HumanTenths (nat_of_bin (ceil_quotient (times_ten n) p)) k;
    False ↦ HumanWhole (nat_of_bin (ceil_quotient n p)) k
  }

fn ceil_quotient (n : BinNat) (d : BinPos) : BinNat = ceil_parts (bin_divmod n d)

fn ceil_parts (division : (q : BinNat) × BinNat) : BinNat =
  ceil_add (part_quotient division) (part_remainder division)

fn part_quotient (division : (q : BinNat) × BinNat) : BinNat = division.1

fn part_remainder (division : (q : BinNat) × BinNat) : BinNat = division.2

fn ceil_add (q : BinNat) (r : BinNat) : BinNat =
  match r {
    BinZero ↦ q;
    BinOf rem ↦ bin_add q (BinOf PosOne)
  }

fn ten_times (n : Nat) : Nat = mul n ten

pub fn human_tenths (s : HumanScale) (h : HumanSize) : Nat =
  match h {
    HumanExact n ↦ ten_times n;
    HumanTenths t k ↦ mul t (human_unit_power s k);
    HumanWhole w k ↦ ten_times (mul w (human_unit_power s k))
  }

pub fn human_step (s : HumanScale) (h : HumanSize) : Nat =
  match h {
    HumanExact n ↦ ten;
    HumanTenths t k ↦ human_unit_power s k;
    HumanWhole w k ↦ ten_times (human_unit_power s k)
  }

const dec_ten : BinPos = PosBit False (PosBit True (PosBit False PosOne))

fn natural_int (n : Nat) : Int =
  match n {
    Zero ↦ (0 : Int);
    Suc less ↦ add_int (natural_int less) (1 : Int)
  }

fn human_digits (n : Nat) : Bytes =
  bytes_encode (list_char_to_string (render_decimal (natural_int n)))

pub fn human_render (s : HumanScale) (h : HumanSize) : Bytes =
  match h {
    HumanExact n ↦ human_digits n;
    HumanTenths t k ↦
      let parts : (q : BinNat) × BinNat =
        tenths_render_parts t
      in
        human_join
          (human_digits (nat_of_bin (part_quotient parts)))
          (human_join
            human_point
            (human_join (human_digits (nat_of_bin (part_remainder parts))) (human_suffix s k)));
    HumanWhole w k ↦ human_join (human_digits w) (human_suffix s k)
  }

fn tenths_render_parts (t : Nat) : (q : BinNat) × BinNat = bin_divmod (bin_of_nat t) dec_ten

fn q10 (t : Nat) : Nat = nat_of_bin (part_quotient (tenths_render_parts t))

fn r10 (t : Nat) : Nat = nat_of_bin (part_remainder (tenths_render_parts t))

fn human_join (a : Bytes) (b : Bytes) : Bytes = bytes_concat a b

const human_point : Bytes = b"."

fn unit_letter (s : HumanScale) (k : Nat) : Bytes =
  match k {
    Suc Zero ↦
      match s {
        HumanSi ↦ b"k";
        HumanIec ↦ b"K";
        HumanIecI ↦ b"K"
      };
    Suc (Suc Zero) ↦ b"M";
    Suc (Suc (Suc Zero)) ↦ b"G";
    Suc (Suc (Suc (Suc Zero))) ↦ b"T";
    Suc (Suc (Suc (Suc (Suc Zero)))) ↦ b"P";
    Suc (Suc (Suc (Suc (Suc (Suc Zero))))) ↦ b"E";
    Zero ↦ b"";
    Suc (Suc (Suc (Suc (Suc (Suc (Suc high)))))) ↦ b""
  }

fn human_suffix (s : HumanScale) (k : Nat) : Bytes =
  match s {
    HumanSi ↦ unit_letter s k;
    HumanIec ↦ unit_letter s k;
    HumanIecI ↦ bytes_concat (unit_letter s k) b"i"
  }

const si_base : BinPos =
  PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit False
  (PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosOne)))))))))

const iec_base : BinPos =
  PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosOne))))))))))

const si_last : BinPos =
  PosBit True
  (PosBit True
  (PosBit True
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosOne)))))))))

const iec_last : BinPos =
  PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosBit True
  (PosOne)))))))))

const bound_tenths : BinNat =
  BinOf
    (PosBit True
    (PosBit True
    (PosBit False
    (PosBit False
    (PosBit False
    (PosBit True
    (PosOne)))))))

fn scale_base (s : HumanScale) : BinPos =
  match s {
    HumanSi ↦ si_base;
    HumanIec ↦ iec_base;
    HumanIecI ↦ iec_base
  }

fn before_base (s : HumanScale) : BinNat =
  match s {
    HumanSi ↦ BinOf si_last;
    HumanIec ↦ BinOf iec_last;
    HumanIecI ↦ BinOf iec_last
  }

const one : Nat = Suc Zero

const two : Nat = Suc one

const three : Nat = Suc two

const four : Nat = Suc three

const five : Nat = Suc four

const six : Nat = Suc five

const ten : Nat = add five five

const ninety_nine : Nat = sub (mul ten ten) one

const sixty_four : Nat = add (mul six ten) four
```

## Using it

Make a binary input with the decimal fold, then choose the suffix style.
The examples represent `1.2k`, `1.0M`, and `1.0Ki`, respectively.

```ken example
import Data.Numeric.Binary (bin_of_digits)

const decimal_size : Bytes = human_size HumanSi (bin_of_digits (bytes_to_list b"1101"))

const carry_size : Bytes = human_size HumanIec (bin_of_digits (bytes_to_list b"1047553"))

const explicit_iec : Bytes = human_size HumanIecI (bin_of_digits (bytes_to_list b"1024"))
```

## Laws & proofs

The [Completion laws in §89][completion] relate binary computation to
`Nat` arithmetic. First, reflection of
binary comparison selects the identity and precision cases. The quotient
and remainder law gives both rounding bounds. The rank invariant records
the rejected lower unit, the selected precision's lower bound, and the
carry limit when the selected unit is not E.

For monotonicity, at the same unit the next displayed value is a multiple
of the earlier precision's step or the same step. At different units the
earlier display is at most the earlier unit's carry limit, which the
later input exceeded. These are different arguments: a larger IEC unit
need not be a multiple of a smaller unit's whole-coefficient step when
the larger unit is displayed in tenths.

```ken
theorem comparison_value
      (a : BinNat) (b : BinNat) (test : Bool) (measured : Equal Bool (bin_leq a b) test)
    : Equal Bool (leq_nat (nat_of_bin a) (nat_of_bin b)) test =
  let
    model : Bool = leq_nat (nat_of_bin a) (nat_of_bin b);
    actual : Bool = bin_leq a b
  in
    trans
      Bool
      model
      actual
      test
      (sym Bool actual model ((proof value for bin_leq) a b))
      measured

theorem reversed_false_leq
      (a : Nat) (b : Nat)
    : Equal Bool (leq_nat a b) False → IsTrue (lt_nat b a) =
  match a {
    Zero ↦ λimpossible. absurd impossible;
    Suc a0 ↦
      match b {
        Zero ↦ λnot_enough. Proved;
        Suc b0 ↦ reversed_false_leq a0 b0
      }
  }

theorem below_base_branch
      (s : HumanScale) (b : BinNat) (flag : Bool)
    : Equal Bool (bin_leq (BinOf (scale_base s)) b) flag
      → IsTrue (lt_nat (nat_of_bin b) (human_base s))
      → Equal HumanSize (size_branch s b flag) (HumanExact (nat_of_bin b)) =
  match flag {
    False ↦ λobserved. λsmall. Refl;
    True ↦
      λobserved.
        λsmall.
          let
            n : Nat = nat_of_bin b;
            base : Nat = human_base s;
            scaled : IsTrue (leq_nat base n) =
              comparison_value (BinOf (scale_base s)) b True observed;
            not_small : Equal Bool (lt_nat n base) False =
              (proof leq_not_lt for lt_nat) base n scaled
          in
            absurd
              (trans
                Bool
                False
                (lt_nat n base)
                True
                (sym Bool (lt_nat n base) False not_small)
                small)
  }

pub theorem human_below_base
      (s : HumanScale) (b : BinNat) (small : IsTrue (lt_nat (nat_of_bin b) (human_base s)))
    : Equal HumanSize (human_size_of s b) (HumanExact (nat_of_bin b)) =
  below_base_branch s b (bin_leq (BinOf (scale_base s)) b) Refl small

theorem times_ten_value
      (b : BinNat)
    : Equal Nat (nat_of_bin (times_ten b)) (ten_times (nat_of_bin b)) =
  (proof value for bin_mul) b (BinOf dec_ten)

fn precision_facts (s : HumanScale) (n : Nat) (h : HumanSize) : Omega =
  match h {
    HumanExact m ↦ Top;
    HumanTenths t k ↦ IsTrue (leq_nat (ten_times n) (mul ninety_nine (human_unit_power s k)));
    HumanWhole w k ↦ IsTrue (lt_nat (mul ninety_nine (human_unit_power s k)) (ten_times n))
  }

theorem precision_comparison
      (b : BinNat) (p : BinPos) (flag : Bool) (measured : Equal Bool (precision_flag b p) flag)
    : Equal Bool (leq_nat (ten_times (nat_of_bin b)) (mul ninety_nine (nat_value p))) flag =
  let
    x : BinNat = times_ten b;
    y : BinNat = bin_mul bound_tenths (BinOf p);
    vx : Nat = ten_times (nat_of_bin b);
    vy : Nat = mul ninety_nine (nat_value p);
    nx : Nat = nat_of_bin x;
    ny : Nat = nat_of_bin y;
    y_eq : Equal Nat ny vy = (proof value for bin_mul) bound_tenths (BinOf p)
  in
    trans
      Bool
      (leq_nat vx vy)
      (leq_nat nx ny)
      flag
      (trans
        Bool
        (leq_nat vx vy)
        (leq_nat vx ny)
        (leq_nat nx ny)
        (cong Nat Bool vy ny (leq_nat vx) (sym Nat ny vy y_eq))
        (cong Nat Bool vx nx (λv. leq_nat v ny) (sym Nat nx vx (times_ten_value b))))
      (comparison_value x y flag measured)

theorem precision_case
      (s : HumanScale) (b : BinNat) (k : Nat) (flag : Bool)
    : Equal Bool (precision_flag b (bin_power (scale_base s) k)) flag
      → precision_facts s
        (nat_of_bin b)
        (precision_branch b k (bin_power (scale_base s) k) flag) =
  let
    p : BinPos = bin_power (scale_base s) k;
    x : Nat = ten_times (nat_of_bin b);
    y : Nat = mul ninety_nine (human_unit_power s k)
  in
    match flag {
      True ↦ λobserved. precision_comparison b p True observed;
      False ↦ λobserved. reversed_false_leq x y (precision_comparison b p False observed)
    }

theorem select_precision_value
      (s : HumanScale) (b : BinNat) (k : Nat)
    : precision_facts s (nat_of_bin b) (select_precision b k (bin_power (scale_base s) k)) =
  precision_case s b k (precision_flag b (bin_power (scale_base s) k)) Refl

theorem precision_by_size
      (s : HumanScale) (b : BinNat) (flag : Bool)
    : precision_facts s (nat_of_bin b) (size_branch s b flag) =
  match flag {
    False ↦ Proved;
    True ↦ select_precision_value s b (human_rank s b)
  }

pub theorem human_precision
      (s : HumanScale) (b : BinNat)
    : precision_facts s (nat_of_bin b) (human_size_of s b) =
  precision_by_size s b (bin_leq (BinOf (scale_base s)) b)

pub theorem human_render_equations
      (s : HumanScale) (n : Nat) (t : Nat) (w : Nat) (k : Nat)
    : and
        (Equal Bytes (human_render s (HumanExact n)) (human_digits n))
        (and
          (Equal
            Bytes
            (human_render s (HumanTenths t k))
            (human_join
              (human_digits (q10 t))
              (human_join human_point (human_join (human_digits (r10 t)) (human_suffix s k)))))
          (Equal
            Bytes
            (human_render s (HumanWhole w k))
            (human_join (human_digits w) (human_suffix s k)))) =
  (Refl, (Refl, Refl))

theorem compare_congruent
      (test : Nat → Nat → Bool)
      (a : Nat)
      (b : Nat)
      (c : Nat)
      (d : Nat)
      (left : Equal Nat a c)
      (right : Equal Nat b d)
    : Equal Bool (test a b) (test c d) =
  trans
    Bool
    (test a b)
    (test a d)
    (test c d)
    (cong Nat Bool b d (test a) right)
    (cong Nat Bool a c (λx. test x d) left)

theorem positive_bin (p : BinPos) : IsTrue (lt_nat Zero (nat_value p)) =
  reversed_false_leq (nat_value p) Zero (comparison_value (BinOf p) BinZero False Proved)

theorem below_add_positive
      (n : Nat) (d : Nat) (positive : IsTrue (lt_nat Zero d))
    : IsTrue (lt_nat n (add n d)) =
  let shifted : Bool =
    lt_nat (add Zero n) (add d n)
  in
    trans
      Bool
      (lt_nat n (add n d))
      shifted
      True
      (compare_congruent
        lt_nat
        n
        (add n d)
        (add Zero n)
        (add d n)
        (sym Nat (add Zero n) n ((proof zero_l for add) n))
        ((proof comm for add) n d))
      (trans
        Bool
        shifted
        (lt_nat Zero d)
        True
        ((proof add_cancel_r for lt_nat) Zero d n)
        positive)

fn ceil_bounds (n : Nat) (d : Nat) (v : Nat) : Omega =
  (lower : IsTrue (leq_nat n v)) × IsTrue (lt_nat v (add n d))

theorem ceil_exact
      (n : Nat) (d : Nat) (v : Nat) (same : Equal Nat n v) (positive : IsTrue (lt_nat Zero d))
    : ceil_bounds n d v =
  (trans
    Bool
    (leq_nat n v)
    (leq_nat v v)
    True
    (cong Nat Bool n v (λx.leq_nat x v) same)
    ((proof refl for leq_nat) v),
    trans
      Bool
      (lt_nat v (add n d))
      (lt_nat v (add v d))
      True
      (cong Nat Bool n v (λx.lt_nat v (add x d)) same)
      (below_add_positive v d positive))

theorem ceil_with_remainder
      (n : Nat)
      (d : Nat)
      (p : Nat)
      (r : Nat)
      (same : Equal Nat n (add p r))
      (nonzero : IsTrue (lt_nat Zero r))
      (small : IsTrue (lt_nat r d))
    : ceil_bounds n d (add p d) =
  (trans
    Bool
    (leq_nat n (add p d))
    (leq_nat (add p r) (add p d))
    True
    (cong Nat Bool n (add p r) (λx.leq_nat x (add p d)) same)
    (leq_nat_add_mono
      p
      p
      r
      d
      ((proof refl for leq_nat) p)
      ((proof true_leq for lt_nat) r d small)),
    trans
      Bool
      (lt_nat (add p d) (add n d))
      (lt_nat (add p d) (add (add p r) d))
      True
      (cong Nat Bool n (add p r) (λx.lt_nat (add p d) (add x d)) same)
      (trans
        Bool
        (lt_nat (add p d) (add (add p r) d))
        (lt_nat p (add p r))
        True
        ((proof add_cancel_r for lt_nat) p (add p r) d)
        (below_add_positive p r nonzero)))

theorem left_successor_product
      (q : Nat) (d : Nat)
    : Equal Nat (mul (Suc q) d) (add (mul q d) d) =
  trans
    Nat
    (mul (Suc q) d)
    (mul d (Suc q))
    (add (mul q d) d)
    ((proof comm for mul) (Suc q) d)
    (cong Nat Nat (mul d q) (mul q d) (λp. add p d) ((proof comm for mul) d q))

theorem increase_quotient
      (q : BinNat)
    : Equal Nat (nat_of_bin (bin_add q (BinOf PosOne))) (Suc (nat_of_bin q)) =
  (proof value for bin_add) q (BinOf PosOne)

theorem round_from_parts
      (n : Nat) (d : BinPos) (q : BinNat) (r : BinNat)
    : Equal Nat n (add (mul (nat_of_bin q) (nat_value d)) (nat_of_bin r))
      → IsTrue (lt_nat (nat_of_bin r) (nat_value d))
      → ceil_bounds n (nat_value d) (mul (nat_of_bin (ceil_add q r)) (nat_value d)) =
  let
    divisor : Nat = nat_value d;
    q0 : Nat = nat_of_bin q;
    p : Nat = mul q0 divisor
  in
    match r {
      BinZero ↦ λsame. λsmall. ceil_exact n divisor p same (positive_bin d);
      BinOf rem ↦
        λsame.
          λsmall.
            let
              actual_q : Nat = nat_of_bin (bin_add q (BinOf PosOne));
              product : Nat = mul actual_q divisor;
              next : Nat = add p divisor;
              product_eq : Equal Nat product next =
                trans
                  Nat
                  product
                  (mul (Suc q0) divisor)
                  next
                  (cong Nat Nat actual_q (Suc q0) (λx. mul x divisor) (increase_quotient q))
                  (left_successor_product q0 divisor);
              prior : ceil_bounds n divisor next =
                ceil_with_remainder n divisor p (nat_value rem) same (positive_bin rem) small
            in
              (trans
                Bool
                (leq_nat n product)
                (leq_nat n next)
                True
                (cong Nat Bool product next (leq_nat n) product_eq)
                prior.1,
                trans
                  Bool
                  (lt_nat product (add n divisor))
                  (lt_nat next (add n divisor))
                  True
                  (cong Nat Bool product next (λx.lt_nat x (add n divisor)) product_eq)
                  prior.2)
    }

theorem ceil_quotient_bounds
      (b : BinNat) (d : BinPos)
    : ceil_bounds
        (nat_of_bin b)
        (nat_value d)
        (mul (nat_of_bin (ceil_quotient b d)) (nat_value d)) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod b d;
    quotient : BinNat = part_quotient parts;
    remainder : BinNat = part_remainder parts;
    correct : (eq : Equal
        Nat
        (nat_of_bin b)
        (add (mul (nat_of_bin quotient) (nat_value d)) (nat_of_bin remainder)))
      × IsTrue (lt_nat (nat_of_bin remainder) (nat_value d)) =
      (proof value for bin_divmod) b d
  in
    round_from_parts (nat_of_bin b) d quotient remainder correct.1 correct.2

theorem scale_weak
      (a : Nat) (b : Nat) (p : Nat) (ordered : IsTrue (leq_nat a b))
    : IsTrue (leq_nat (mul a p) (mul b p)) =
  match p {
    Zero ↦ Proved;
    Suc k ↦ leq_nat_mul_right_mono a b k ordered
  }

theorem scale_strict
      (a : Nat) (b : Nat) (p : Nat) (ordered : IsTrue (lt_nat a b))
    : IsTrue (lt_nat (mul a (Suc p)) (mul b (Suc p))) =
  (proof from_leq_suc for lt_nat)
    (mul a (Suc p))
    (mul b (Suc p))
    (leq_nat_add_mono
      (mul a p)
      (mul b p)
      (Suc a)
      b
      (scale_weak a b p ((proof true_leq for lt_nat) a b ordered))
      ((proof to_leq_suc for lt_nat) a b ordered))

theorem tenths_preserve_ceil
      (n : Nat) (d : Nat) (v : Nat) (bounds : ceil_bounds n d v)
    : ceil_bounds (ten_times n) (ten_times d) (ten_times v) =
  let
    display : Nat = ten_times v;
    old_bound : Nat = ten_times (add n d);
    new_bound : Nat = add (ten_times n) (ten_times d)
  in
    (scale_weak n v ten bounds.1,
      trans
        Bool
        (lt_nat display new_bound)
        (lt_nat display old_bound)
        True
        (cong
          Nat
          Bool
          new_bound
          old_bound
          (lt_nat display)
          (sym Nat old_bound new_bound (mul_add_distrib_l n d ten)))
        (scale_strict v (add n d) (sub ten one) bounds.2))

theorem ceil_source
      (x : Nat)
      (y : Nat)
      (d : Nat)
      (v : Nat)
      (same : Equal Nat x y)
      (bounds : ceil_bounds x d v)
    : ceil_bounds y d v =
  let back : Equal Nat y x =
    sym Nat x y same
  in
    (trans
      Bool
      (leq_nat y v)
      (leq_nat x v)
      True
      (cong Nat Bool y x (λn.leq_nat n v) back)
      bounds.1,
      trans
        Bool
        (lt_nat v (add y d))
        (lt_nat v (add x d))
        True
        (cong Nat Bool y x (λn.lt_nat v (add n d)) back)
        bounds.2)

theorem scaled_display_ceil
      (s : HumanScale) (b : BinNat) (k : Nat) (flag : Bool)
    : ceil_bounds
        (ten_times (nat_of_bin b))
        (human_step s (precision_branch b k (bin_power (scale_base s) k) flag))
        (human_tenths s (precision_branch b k (bin_power (scale_base s) k) flag)) =
  let
    p : BinPos = bin_power (scale_base s) k;
    divisor : Nat = human_unit_power s k;
    tenths : BinNat = times_ten b;
    scaled_t : Nat = mul (nat_of_bin (ceil_quotient tenths p)) divisor
  in
    match flag {
      False ↦
        tenths_preserve_ceil
          (nat_of_bin b)
          divisor
          (mul (nat_of_bin (ceil_quotient b p)) divisor)
          (ceil_quotient_bounds b p);
      True ↦
        ceil_source
          (nat_of_bin tenths)
          (ten_times (nat_of_bin b))
          divisor
          scaled_t
          (times_ten_value b)
          (ceil_quotient_bounds tenths p)
    }

theorem display_ceil
      (s : HumanScale) (b : BinNat) (flag : Bool)
    : ceil_bounds
        (ten_times (nat_of_bin b))
        (human_step s (size_branch s b flag))
        (human_tenths s (size_branch s b flag)) =
  let
    n : Nat = ten_times (nat_of_bin b);
    k : Nat = human_rank s b
  in
    match flag {
      False ↦ ceil_exact n ten n Refl Proved;
      True ↦ scaled_display_ceil s b k (precision_flag b (bin_power (scale_base s) k))
    }

pub theorem human_round_up
      (s : HumanScale) (b : BinNat)
    : IsTrue (leq_nat (ten_times (nat_of_bin b)) (human_tenths s (human_size_of s b))) =
  (display_ceil s b (bin_leq (BinOf (scale_base s)) b)).1

pub theorem human_within_step
      (s : HumanScale) (b : BinNat)
    : IsTrue
        (lt_nat
          (human_tenths s (human_size_of s b))
          (add (ten_times (nat_of_bin b)) (human_step s (human_size_of s b)))) =
  (display_ceil s b (bin_leq (BinOf (scale_base s)) b)).2

theorem cannot_be_true (flag : Bool) (no : Equal Bool flag False) (yes : IsTrue flag) : Bottom =
  trans Bool False flag True (sym Bool flag False no) yes

theorem ceil_coefficient_cap_case
      (n : Nat)
      (d : Nat)
      (q : Nat)
      (bound : Nat)
      (supplied : IsTrue (leq_nat n (mul bound d)))
      (near : IsTrue (lt_nat (mul q d) (add n d)))
      (test : Bool)
    : Equal Bool (leq_nat q bound) test → IsTrue (leq_nat q bound) =
  match test {
    True ↦ λobserved. observed;
    False ↦
      λobserved.
        let
          min_q : IsTrue (leq_nat (Suc bound) q) =
            (proof to_leq_suc for lt_nat) bound q (reversed_false_leq q bound observed);
          min_v : IsTrue (leq_nat (mul (Suc bound) d) (mul q d)) =
            scale_weak (Suc bound) q d min_q;
          next : Nat = add (mul bound d) d;
          n_next : IsTrue (leq_nat (add n d) next) =
            leq_nat_add_mono n (mul bound d) d d supplied ((proof refl for leq_nat) d);
          at_most : IsTrue (leq_nat (add n d) (mul q d)) =
            (proof trans for leq_nat)
              (add n d)
              next
              (mul q d)
              n_next
              (trans
                Bool
                (leq_nat next (mul q d))
                (leq_nat (mul (Suc bound) d) (mul q d))
                True
                (cong
                  Nat
                  Bool
                  next
                  (mul (Suc bound) d)
                  (λv. leq_nat v (mul q d))
                  (sym Nat (mul (Suc bound) d) next (left_successor_product bound d)))
                min_v)
        in
          absurd
            (cannot_be_true
              (lt_nat (mul q d) (add n d))
              ((proof leq_not_lt for lt_nat) (add n d) (mul q d) at_most)
              near)
  }

theorem ceil_coefficient_cap
      (n : Nat)
      (d : Nat)
      (q : Nat)
      (bound : Nat)
      (supplied : IsTrue (leq_nat n (mul bound d)))
      (near : IsTrue (lt_nat (mul q d) (add n d)))
    : IsTrue (leq_nat q bound) =
  ceil_coefficient_cap_case n d q bound supplied near (leq_nat q bound) Refl

theorem ceil_coefficient_low_case
      (n : Nat)
      (d : Nat)
      (q : Nat)
      (bound : Nat)
      (need : IsTrue (lt_nat (mul bound d) n))
      (rounds_up : IsTrue (leq_nat n (mul q d)))
      (test : Bool)
    : Equal Bool (leq_nat (Suc bound) q) test → IsTrue (leq_nat (Suc bound) q) =
  match test {
    True ↦ λobserved. observed;
    False ↦
      λobserved.
        let
          below : IsTrue (lt_nat q (Suc bound)) = reversed_false_leq (Suc bound) q observed;
          small : IsTrue (leq_nat q bound) = (proof to_leq_suc for lt_nat) q (Suc bound) below;
          at_most : IsTrue (leq_nat n (mul bound d)) =
            (proof trans for leq_nat)
              n
              (mul q d)
              (mul bound d)
              rounds_up
              (scale_weak q bound d small)
        in
          absurd
            (cannot_be_true
              (lt_nat (mul bound d) n)
              ((proof leq_not_lt for lt_nat) n (mul bound d) at_most)
              need)
  }

theorem ceil_coefficient_low
      (n : Nat)
      (d : Nat)
      (q : Nat)
      (bound : Nat)
      (need : IsTrue (lt_nat (mul bound d) n))
      (rounds_up : IsTrue (leq_nat n (mul q d)))
    : IsTrue (leq_nat (Suc bound) q) =
  ceil_coefficient_low_case n d q bound need rounds_up (leq_nat (Suc bound) q) Refl

const nine : Nat = sub ten one

theorem whole_at_least_ten
      (n : Nat)
      (d : Nat)
      (q : Nat)
      (scaled : IsTrue (lt_nat (mul ninety_nine d) (ten_times n)))
      (rounds_up : IsTrue (leq_nat n (mul q d)))
    : IsTrue (leq_nat ten q) =
  ceil_coefficient_low
    n
    d
    q
    nine
    (cannot_be_too_small n d scaled (leq_nat n (mul nine d)) Refl)
    rounds_up

theorem swapped_product
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Nat (mul (mul a b) c) (mul (mul a c) b) =
  trans
    Nat
    (mul (mul a b) c)
    (mul a (mul b c))
    (mul (mul a c) b)
    (sym Nat (mul a (mul b c)) (mul (mul a b) c) ((proof assoc for mul) a b c))
    (trans
      Nat
      (mul a (mul b c))
      (mul a (mul c b))
      (mul (mul a c) b)
      (cong Nat Nat (mul b c) (mul c b) (mul a) ((proof comm for mul) b c))
      ((proof assoc for mul) a c b))

theorem cannot_be_too_small
      (n : Nat)
      (d : Nat)
      (scaled : IsTrue (lt_nat (mul ninety_nine d) (ten_times n)))
      (test : Bool)
    : Equal Bool (leq_nat n (mul nine d)) test → IsTrue (lt_nat (mul nine d) n) =
  match test {
    False ↦ λobserved. reversed_false_leq n (mul nine d) observed;
    True ↦
      λobserved.
        let
          max_display : Nat = mul (mul nine ten) d;
          eq : Equal Nat (ten_times (mul nine d)) max_display = swapped_product nine d ten;
          ten_n : Nat = ten_times n;
          ten_high : Nat = mul ninety_nine d;
          at_most : IsTrue (leq_nat ten_n ten_high) =
            (proof trans for leq_nat)
              ten_n
              max_display
              ten_high
              (trans
                Bool
                (leq_nat ten_n max_display)
                (leq_nat ten_n (ten_times (mul nine d)))
                True
                (cong
                  Nat
                  Bool
                  max_display
                  (ten_times (mul nine d))
                  (leq_nat ten_n)
                  (sym Nat (ten_times (mul nine d)) max_display eq))
                (scale_weak n (mul nine d) ten observed))
              (scale_weak (mul nine ten) ninety_nine d Proved)
        in
          absurd
            (cannot_be_true
              (lt_nat ten_high ten_n)
              ((proof leq_not_lt for lt_nat) ten_n ten_high at_most)
              scaled)
  }
```

The domain proof bounds a width-64 input by a binary all-ones value. For
either base the squared base is at least `2^19`; four more base factors
and the factor `base − 1` contribute at least another `5 × 9` bits to the
exponent of that lower bound. Thus the carry limit at E is at least
`2^64`. The proof compares in binary and lifts order symbolically; it
does not reduce a large count or unit power to Peano constructors.

```ken
fn max_positive_width (depth : Nat) : BinPos =
  match depth {
    Zero ↦ PosOne;
    Suc rest ↦ PosBit True (max_positive_width rest)
  }

fn max_for_width (bits : Nat) : BinNat =
  match bits {
    Zero ↦ BinZero;
    Suc depth ↦ BinOf (max_positive_width depth)
  }

theorem one_fits_width
      (depth : Nat)
    : IsTrue (bin_leq (BinOf PosOne) (BinOf (max_positive_width depth))) =
  match depth {
    Zero ↦ Proved;
    Suc rest ↦ Proved
  }

theorem shift_below_ones
      (low : Bool) (p : BinPos) (q : BinPos) (fits : IsTrue (bin_leq (BinOf p) (BinOf q)))
    : IsTrue (bin_leq (BinOf (PosBit low p)) (BinOf (PosBit True q))) =
  match low {
    False ↦ fits;
    True ↦ fits
  }

theorem positive_below_width_maximum
      (p : BinPos)
    : (depth : Nat)
      → IsTrue (leq_nat (bin_width (BinOf p)) (Suc depth))
      → IsTrue (bin_leq (BinOf p) (BinOf (max_positive_width depth))) =
  match p {
    PosOne ↦ λdepth. λfits. one_fits_width depth;
    PosBit low high ↦
      λdepth.
        match depth {
          Zero ↦ λimpossible. absurd impossible;
          Suc rest ↦
            λfits.
              shift_below_ones
                low
                high
                (max_positive_width rest)
                (positive_below_width_maximum high rest fits)
        }
  }

theorem zero_leq_any_bin (b : BinNat) : IsTrue (bin_leq BinZero b) = Proved

theorem positive_width_nonzero
      (p : BinPos)
    : Equal Bool (leq_nat (bin_width (BinOf p)) Zero) False =
  Proved

theorem width_below_maximum
      (b : BinNat) (bits : Nat)
    : IsTrue (leq_nat (bin_width b) bits) → IsTrue (bin_leq b (max_for_width bits)) =
  match b {
    BinZero ↦ λfits. zero_leq_any_bin (max_for_width bits);
    BinOf p ↦
      match bits {
        Zero ↦
          λimpossible.
            absurd
              (cannot_be_true
                (leq_nat (bin_width (BinOf p)) Zero)
                (positive_width_nonzero p)
                impossible);
        Suc depth ↦ positive_below_width_maximum p depth
      }
  }

fn two_power_bin (w : Nat) : BinPos =
  match w {
    Zero ↦ PosOne;
    Suc v ↦ PosBit False (two_power_bin v)
  }

fn pow2 (width : Nat) : BinNat = BinOf (two_power_bin width)

const domain_edge : BinNat = pow2 sixty_four

fn binary_carry_limit (s : HumanScale) (k : Nat) : BinNat =
  bin_mul (before_base s) (BinOf (bin_power (scale_base s) k))

fn carry_limit (s : HumanScale) (k : Nat) : Nat = mul (before_base_nat s) (human_unit_power s k)

theorem previous_base_value
      (s : HumanScale)
    : Equal Nat (nat_of_bin (before_base s)) (before_base_nat s) =
  match s {
    HumanSi ↦ Proved;
    HumanIec ↦ Proved;
    HumanIecI ↦ Proved
  }

theorem carry_limit_value
      (s : HumanScale) (k : Nat)
    : Equal Nat (nat_of_bin (binary_carry_limit s k)) (carry_limit s k) =
  let
    left : BinNat = before_base s;
    right : BinPos = bin_power (scale_base s) k;
    model : Nat = nat_value right
  in
    trans
      Nat
      (nat_of_bin (binary_carry_limit s k))
      (mul (nat_of_bin left) model)
      (carry_limit s k)
      ((proof value for bin_mul) left (BinOf right))
      (cong
        Nat
        Nat
        (nat_of_bin left)
        (before_base_nat s)
        (λx. mul x model)
        (previous_base_value s))

theorem reflect_carry_limit
      (b : BinNat)
      (s : HumanScale)
      (k : Nat)
      (test : Bool)
      (decision : Equal Bool (bin_leq b (binary_carry_limit s k)) test)
    : Equal Bool (leq_nat (nat_of_bin b) (carry_limit s k)) test =
  let
    n : Nat = nat_of_bin b;
    binary_limit : Nat = nat_of_bin (binary_carry_limit s k);
    cap : Nat = carry_limit s k
  in
    trans
      Bool
      (leq_nat n cap)
      (leq_nat n binary_limit)
      test
      (cong
        Nat
        Bool
        cap
        binary_limit
        (leq_nat n)
        (sym Nat binary_limit cap (carry_limit_value s k)))
      (comparison_value b (binary_carry_limit s k) test decision)

theorem nat_order_to_binary
      (a : BinNat) (b : BinNat) (fits : IsTrue (leq_nat (nat_of_bin a) (nat_of_bin b)))
    : IsTrue (bin_leq a b) =
  trans
    Bool
    (bin_leq a b)
    (leq_nat (nat_of_bin a) (nat_of_bin b))
    True
    ((proof value for bin_leq) a b)
    fits

theorem bin_order_trans
      (a : BinNat)
      (b : BinNat)
      (c : BinNat)
      (ab : IsTrue (bin_leq a b))
      (bc : IsTrue (bin_leq b c))
    : IsTrue (bin_leq a c) =
  nat_order_to_binary
    a
    c
    ((proof trans for leq_nat)
      (nat_of_bin a)
      (nat_of_bin b)
      (nat_of_bin c)
      (comparison_value a b True ab)
      (comparison_value b c True bc))

theorem product_mono
      (a : Nat)
      (b : Nat)
      (c : Nat)
      (d : Nat)
      (ab : IsTrue (leq_nat a b))
      (cd : IsTrue (leq_nat c d))
    : IsTrue (leq_nat (mul a c) (mul b d)) =
  (proof trans for leq_nat)
    (mul a c)
    (mul b c)
    (mul b d)
    (scale_weak a b c ab)
    (trans
      Bool
      (leq_nat (mul b c) (mul b d))
      (leq_nat (mul c b) (mul d b))
      True
      (compare_congruent
        leq_nat
        (mul b c)
        (mul b d)
        (mul c b)
        (mul d b)
        ((proof comm for mul) b c)
        ((proof comm for mul) b d))
      (scale_weak c d b cd))

theorem bin_product_mono
      (a : BinNat)
      (b : BinNat)
      (c : BinNat)
      (d : BinNat)
      (ab : IsTrue (bin_leq a b))
      (cd : IsTrue (bin_leq c d))
    : IsTrue (bin_leq (bin_mul a c) (bin_mul b d)) =
  let
    x : Nat = nat_of_bin a;
    y : Nat = nat_of_bin b;
    p : Nat = nat_of_bin c;
    q : Nat = nat_of_bin d;
    lhs : Nat = nat_of_bin (bin_mul a c);
    rhs : Nat = nat_of_bin (bin_mul b d)
  in
    nat_order_to_binary
      (bin_mul a c)
      (bin_mul b d)
      (trans
        Bool
        (leq_nat lhs rhs)
        (leq_nat (mul x p) (mul y q))
        True
        (compare_congruent
          leq_nat
          lhs
          rhs
          (mul x p)
          (mul y q)
          ((proof value for bin_mul) a c)
          ((proof value for bin_mul) b d))
        (product_mono x y p q (comparison_value a b True ab) (comparison_value c d True cd)))

theorem left_bin_bound
      (from : BinNat)
      (to : BinNat)
      (cap : BinNat)
      (same : Equal BinNat from to)
      (fits : IsTrue (bin_leq to cap))
    : IsTrue (bin_leq from cap) =
  trans
    Bool
    (bin_leq from cap)
    (bin_leq to cap)
    True
    (cong BinNat Bool from to (λx. bin_leq x cap) same)
    fits

const nineteen : Nat = add nine ten

theorem base_lower_bound
      (s : HumanScale)
    : IsTrue (bin_leq (pow2 nine) (BinOf (scale_base s))) =
  match s {
    HumanSi ↦ Proved;
    HumanIec ↦ Proved;
    HumanIecI ↦ Proved
  }

theorem previous_base_lower_bound
      (s : HumanScale)
    : IsTrue (bin_leq (pow2 nine) (before_base s)) =
  match s {
    HumanSi ↦ Proved;
    HumanIec ↦ Proved;
    HumanIecI ↦ Proved
  }

theorem square_lower_bound
      (s : HumanScale)
    : IsTrue (bin_leq (pow2 nineteen) (BinOf (bin_power (scale_base s) two))) =
  match s {
    HumanSi ↦ Proved;
    HumanIec ↦ Proved;
    HumanIecI ↦ Proved
  }

theorem step_lower_bound
      (s : HumanScale)
      (k : Nat)
      (a : Nat)
      (b : Nat)
      (shift : Equal BinNat (pow2 b) (bin_mul (pow2 nine) (pow2 a)))
      (previous : IsTrue (bin_leq (pow2 a) (BinOf (bin_power (scale_base s) k))))
    : IsTrue (bin_leq (pow2 b) (BinOf (bin_power (scale_base s) (Suc k)))) =
  let
    base : BinNat = BinOf (scale_base s);
    prior : BinNat = BinOf (bin_power (scale_base s) k)
  in
    left_bin_bound
      (pow2 b)
      (bin_mul (pow2 nine) (pow2 a))
      (bin_mul base prior)
      shift
      (bin_product_mono (pow2 nine) base (pow2 a) prior (base_lower_bound s) previous)

const low_power_exp_3 : Nat = add nineteen nine

theorem shift_exponent_3
    : Equal BinNat (pow2 low_power_exp_3) (bin_mul (pow2 nine) (pow2 nineteen)) =
  Refl

theorem power_3_lower_bound
      (s : HumanScale)
    : IsTrue (bin_leq (pow2 low_power_exp_3) (BinOf (bin_power (scale_base s) (Suc two)))) =
  step_lower_bound s two nineteen low_power_exp_3 shift_exponent_3 (square_lower_bound s)

const low_power_exp_4 : Nat = add low_power_exp_3 nine

theorem shift_exponent_4
    : Equal BinNat (pow2 low_power_exp_4) (bin_mul (pow2 nine) (pow2 low_power_exp_3)) =
  Refl

theorem power_4_lower_bound
      (s : HumanScale)
    : IsTrue (bin_leq (pow2 low_power_exp_4) (BinOf (bin_power (scale_base s) (Suc three)))) =
  step_lower_bound
    s
    three
    low_power_exp_3
    low_power_exp_4
    shift_exponent_4
    (power_3_lower_bound s)

const low_power_exp_5 : Nat = add low_power_exp_4 nine

theorem shift_exponent_5
    : Equal BinNat (pow2 low_power_exp_5) (bin_mul (pow2 nine) (pow2 low_power_exp_4)) =
  Refl

theorem power_5_lower_bound
      (s : HumanScale)
    : IsTrue (bin_leq (pow2 low_power_exp_5) (BinOf (bin_power (scale_base s) (Suc four)))) =
  step_lower_bound
    s
    four
    low_power_exp_4
    low_power_exp_5
    shift_exponent_5
    (power_4_lower_bound s)

const low_power_exp_6 : Nat = add low_power_exp_5 nine

theorem shift_exponent_6
    : Equal BinNat (pow2 low_power_exp_6) (bin_mul (pow2 nine) (pow2 low_power_exp_5)) =
  Refl

theorem power_6_lower_bound
      (s : HumanScale)
    : IsTrue (bin_leq (pow2 low_power_exp_6) (BinOf (bin_power (scale_base s) (Suc five)))) =
  step_lower_bound
    s
    five
    low_power_exp_5
    low_power_exp_6
    shift_exponent_6
    (power_5_lower_bound s)

theorem last_shift_exponent
    : Equal BinNat domain_edge (bin_mul (pow2 nine) (pow2 low_power_exp_6)) =
  Refl

theorem domain_edge_fits_shared
      (s : HumanScale)
    : IsTrue (bin_leq domain_edge (binary_carry_limit s six)) =
  let
    last : BinNat = before_base s;
    p : BinNat = BinOf (bin_power (scale_base s) six)
  in
    left_bin_bound
      domain_edge
      (bin_mul (pow2 nine) (pow2 low_power_exp_6))
      (bin_mul last p)
      last_shift_exponent
      (bin_product_mono
        (pow2 nine)
        last
        (pow2 low_power_exp_6)
        p
        (previous_base_lower_bound s)
        (power_6_lower_bound s))

theorem max_below_domain_edge : IsTrue (bin_leq (max_for_width sixty_four) domain_edge) = Proved

theorem input_fits_exa
      (s : HumanScale) (b : BinNat) (bounded : IsTrue (leq_nat (bin_width b) sixty_four))
    : IsTrue (leq_nat (nat_of_bin b) (carry_limit s six)) =
  let
    cap : BinNat = binary_carry_limit s six;
    max : BinNat = max_for_width sixty_four
  in
    reflect_carry_limit
      b
      s
      six
      True
      (bin_order_trans
        b
        max
        cap
        (width_below_maximum b sixty_four bounded)
        (bin_order_trans max domain_edge cap max_below_domain_edge (domain_edge_fits_shared s)))

theorem lt_then_leq
      (a : Nat) (b : Nat) (c : Nat) (ab : IsTrue (lt_nat a b)) (bc : IsTrue (leq_nat b c))
    : IsTrue (lt_nat a c) =
  (proof from_leq_suc for lt_nat)
    a
    c
    ((proof trans for leq_nat) (Suc a) b c ((proof to_leq_suc for lt_nat) a b ab) bc)

theorem leq_then_lt
      (a : Nat) (b : Nat) (c : Nat) (ab : IsTrue (leq_nat a b)) (bc : IsTrue (lt_nat b c))
    : IsTrue (lt_nat a c) =
  (proof from_leq_suc for lt_nat)
    a
    c
    ((proof trans for leq_nat) (Suc a) (Suc b) c ab ((proof to_leq_suc for lt_nat) b c bc))

theorem scale_strict_positive
      (a : Nat) (b : Nat) (p : Nat) (ab : IsTrue (lt_nat a b))
    : IsTrue (lt_nat Zero p) → IsTrue (lt_nat (mul a p) (mul b p)) =
  match p {
    Zero ↦ λimpossible. absurd impossible;
    Suc k ↦ λpositive. scale_strict a b k ab
  }

theorem power_step_value
      (s : HumanScale) (k : Nat)
    : Equal Nat (human_unit_power s (Suc k)) (mul (human_base s) (human_unit_power s k)) =
  (proof value for bin_mul) (BinOf (scale_base s)) (BinOf (bin_power (scale_base s) k))

theorem base_power_one_value
      (s : HumanScale)
    : Equal Nat (human_unit_power s one) (human_base s) =
  trans
    Nat
    (human_unit_power s one)
    (mul (human_base s) one)
    (human_base s)
    (power_step_value s Zero)
    ((proof one_r for mul) (human_base s))

theorem initial_floor
      (s : HumanScale) (n : Nat) (scaled : IsTrue (leq_nat (human_base s) n))
    : IsTrue (lt_nat (mul nine (human_unit_power s one)) (ten_times n)) =
  let
    base : Nat = human_base s;
    p : Nat = human_unit_power s one;
    start : Nat = mul nine base;
    after : Nat = mul ten base;
    display_base : Nat = ten_times base
  in
    trans
      Bool
      (lt_nat (mul nine p) (ten_times n))
      (lt_nat start (ten_times n))
      True
      (cong Nat Bool p base (λv. lt_nat (mul nine v) (ten_times n)) (base_power_one_value s))
      (lt_then_leq
        start
        after
        (ten_times n)
        (scale_strict_positive nine ten base Proved (positive_bin (scale_base s)))
        (trans
          Bool
          (leq_nat after (ten_times n))
          (leq_nat display_base (ten_times n))
          True
          (cong
            Nat
            Bool
            after
            display_base
            (λv. leq_nat v (ten_times n))
            ((proof comm for mul) ten base))
          (scale_weak base n ten scaled)))

const binary_nine : BinNat = BinOf (PosBit True (PosBit False (PosBit False PosOne)))

theorem scale_ratio_binary
      (s : HumanScale)
    : IsTrue
        (bin_leq (bin_mul binary_nine (BinOf (scale_base s))) (times_ten (before_base s))) =
  match s {
    HumanSi ↦ Proved;
    HumanIec ↦ Proved;
    HumanIecI ↦ Proved
  }

theorem scale_ratio
      (s : HumanScale)
    : IsTrue (leq_nat (mul nine (human_base s)) (ten_times (before_base_nat s))) =
  let
    left : BinNat = bin_mul binary_nine (BinOf (scale_base s));
    right : BinNat = times_ten (before_base s);
    lx : Nat = nat_of_bin left;
    rx : Nat = nat_of_bin right;
    goal_l : Nat = mul nine (human_base s);
    goal_r : Nat = ten_times (before_base_nat s);
    left_eq : Equal Nat lx goal_l =
      (proof value for bin_mul) binary_nine (BinOf (scale_base s));
    right_eq : Equal Nat rx goal_r =
      trans
        Nat
        rx
        (ten_times (nat_of_bin (before_base s)))
        goal_r
        (times_ten_value (before_base s))
        (cong
          Nat
          Nat
          (nat_of_bin (before_base s))
          (before_base_nat s)
          ten_times
          (previous_base_value s))
  in
    trans
      Bool
      (leq_nat goal_l goal_r)
      (leq_nat lx rx)
      True
      (compare_congruent
        leq_nat
        goal_l
        goal_r
        lx
        rx
        (sym Nat lx goal_l left_eq)
        (sym Nat rx goal_r right_eq))
      (comparison_value left right True (scale_ratio_binary s))

theorem nine_next_under_cap
      (s : HumanScale) (k : Nat)
    : IsTrue (leq_nat (mul nine (human_unit_power s (Suc k))) (ten_times (carry_limit s k))) =
  let
    p : Nat = human_unit_power s k;
    p_next : Nat = human_unit_power s (Suc k);
    base : Nat = human_base s;
    last : Nat = before_base_nat s;
    lower : Nat = mul nine p_next;
    old_cap : Nat = ten_times (carry_limit s k);
    bound_l : Nat = mul (mul nine base) p;
    bound_r : Nat = mul (ten_times last) p;
    left_eq : Equal Nat lower bound_l =
      trans
        Nat
        lower
        (mul nine (mul base p))
        bound_l
        (cong Nat Nat p_next (mul base p) (mul nine) (power_step_value s k))
        ((proof assoc for mul) nine base p)
  in
    trans
      Bool
      (leq_nat lower old_cap)
      (leq_nat bound_l bound_r)
      True
      (compare_congruent
        leq_nat
        lower
        old_cap
        bound_l
        bound_r
        left_eq
        (swapped_product last p ten))
      (scale_weak (mul nine base) (ten_times last) p (scale_ratio s))

theorem advanced_floor
      (s : HumanScale) (k : Nat) (n : Nat) (overflow : IsTrue (lt_nat (carry_limit s k) n))
    : IsTrue (lt_nat (mul nine (human_unit_power s (Suc k))) (ten_times n)) =
  leq_then_lt
    (mul nine (human_unit_power s (Suc k)))
    (ten_times (carry_limit s k))
    (ten_times n)
    (nine_next_under_cap s k)
    (scale_strict (carry_limit s k) n nine overflow)

fn in_units (k : Nat) : Omega = IsTrue (bool_and (leq_nat one k) (leq_nat k six))

fn prior_power (s : HumanScale) (k : Nat) : Nat = carry_limit s (sub k one)

fn no_lower_unit (s : HumanScale) (n : Nat) (k : Nat) : Omega =
  IsTrue (bool_or (leq_nat k one) (lt_nat (prior_power s k) n))

fn unit_selection_facts (s : HumanScale) (b : BinNat) (k : Nat) : Omega =
  (unit : in_units k)
    × (past : no_lower_unit s (nat_of_bin b) k)
    × (floor : IsTrue (lt_nat (mul nine (human_unit_power s k)) (ten_times (nat_of_bin b))))
    × (IsTrue (lt_nat k six) → IsTrue (leq_nat (nat_of_bin b) (carry_limit s k)))

fn rank_flag (s : HumanScale) (b : BinNat) (k : Nat) : Bool = bin_leq b (binary_carry_limit s k)

fn rank_at (s : HumanScale) (b : BinNat) (k : Nat) (more : Nat) (flag : Bool) : Nat =
  match flag {
    True ↦ k;
    False ↦ rank_search b (scale_base s) (before_base s) (Suc k) more
  }

theorem cursor_in_units
      (k : Nat)
      (remaining : Nat)
      (min : IsTrue (leq_nat one k))
      (total : Equal Nat (add k remaining) six)
    : in_units k =
  (proof intro for bool_and)
    (leq_nat one k)
    (leq_nat k six)
    min
    (trans
      Bool
      (leq_nat k six)
      (leq_nat k (add k remaining))
      True
      (cong Nat Bool six (add k remaining) (leq_nat k) (sym Nat (add k remaining) six total))
      (leq_nat_add_left_bound k remaining))

theorem rank_at_last
      (s : HumanScale)
      (b : BinNat)
      (k : Nat)
      (minimum : IsTrue (leq_nat one k))
      (last : Equal Nat k six)
      (past : no_lower_unit s (nat_of_bin b) k)
      (floor : IsTrue (lt_nat (mul nine (human_unit_power s k)) (ten_times (nat_of_bin b))))
    : unit_selection_facts s b k =
  (cursor_in_units k Zero minimum last,
    (past,
      (floor,
        λnot_last.absurd (cannot_be_true
          (lt_nat k six)
          (trans
            Bool
            (lt_nat k six)
            (lt_nat six six)
            False
            (cong Nat Bool k six (λa.lt_nat a six) last)
            Proved)
          not_last))))

theorem rank_is_selected
      (s : HumanScale)
      (b : BinNat)
      (k : Nat)
      (more : Nat)
      (minimum : IsTrue (leq_nat one k))
      (total : Equal Nat (add k (Suc more)) six)
      (past : no_lower_unit s (nat_of_bin b) k)
      (floor : IsTrue (lt_nat (mul nine (human_unit_power s k)) (ten_times (nat_of_bin b))))
      (next : IsTrue
        (lt_nat (carry_limit s k) (nat_of_bin b))
        → unit_selection_facts
        s
        b
        (rank_at s b k more False))
      (flag : Bool)
    : Equal Bool (rank_flag s b k) flag → unit_selection_facts s b (rank_at s b k more flag) =
  match flag {
    False ↦
      λobservation.
        next
          (reversed_false_leq
            (nat_of_bin b)
            (carry_limit s k)
            (reflect_carry_limit b s k False observation));
    True ↦
      λobservation.
        (cursor_in_units k (Suc more) minimum total,
          (past, (floor, λnot_last.reflect_carry_limit b s k True observation)))
  }

theorem rank_search_correct
      (s : HumanScale) (b : BinNat) (k : Nat) (remaining : Nat)
    : IsTrue (leq_nat one k)
      → Equal Nat (add k remaining) six
      → no_lower_unit s (nat_of_bin b) k
      → IsTrue (lt_nat (mul nine (human_unit_power s k)) (ten_times (nat_of_bin b)))
      → unit_selection_facts s b (rank_search b (scale_base s) (before_base s) k remaining) =
  match remaining {
    Zero ↦ rank_at_last s b k;
    Suc more ↦
      λminimum.
        λtotal.
          λpast.
            λfloor.
              rank_is_selected
                s
                b
                k
                more
                minimum
                total
                past
                floor
                (λoverflow.
                  rank_search_correct
                    s
                    b
                    (Suc k)
                    more
                    ((proof trans for leq_nat)
                      one
                      k
                      (Suc k)
                      minimum
                      (leq_nat_successor_bound k))
                    (trans
                      Nat
                      (add (Suc k) more)
                      (add k (Suc more))
                      six
                      ((proof suc_l for add) k more)
                      total)
                    (or_right
                      (leq_nat (Suc k) one)
                      (lt_nat (carry_limit s k) (nat_of_bin b))
                      overflow)
                    (advanced_floor s k (nat_of_bin b) overflow))
                (rank_flag s b k)
                Refl
  }

theorem human_rank_correct
      (s : HumanScale) (b : BinNat) (scaled : IsTrue (leq_nat (human_base s) (nat_of_bin b)))
    : unit_selection_facts s b (human_rank s b) =
  rank_search_correct s b one five Proved Proved Proved (initial_floor s (nat_of_bin b) scaled)

fn carry_facts (s : HumanScale) (n : Nat) (h : HumanSize) : Omega =
  match h {
    HumanExact m ↦ Bottom;
    HumanTenths t k ↦
      and
        (in_units k)
        (and
          (IsTrue (leq_nat ten t))
          (and (IsTrue (leq_nat t ninety_nine)) (no_lower_unit s n k)));
    HumanWhole w k ↦
      and
        (in_units k)
        (and
          (IsTrue (leq_nat ten w))
          (and
            (IsTrue (bool_or (lt_nat w (human_base s)) (leq_nat six k)))
            (no_lower_unit s n k)))
  }

fn domain_facts (s : HumanScale) (h : HumanSize) : Omega =
  match h {
    HumanExact m ↦ Top;
    HumanTenths t k ↦ in_units k;
    HumanWhole w k ↦ and (in_units k) (IsTrue (lt_nat w (human_base s)))
  }

theorem leq_predecessor_of_positive
      (w : Nat) (base : Nat)
    : IsTrue (lt_nat Zero base) → IsTrue (leq_nat w (sub base one)) → IsTrue (lt_nat w base) =
  match base {
    Zero ↦ λimpossible. λbelow. absurd impossible;
    Suc last ↦ λpositive. λbelow. (proof from_leq_suc for lt_nat) w (Suc last) below
  }

theorem whole_below_base
      (s : HumanScale)
      (b : BinNat)
      (k : Nat)
      (fits : IsTrue (leq_nat (nat_of_bin b) (carry_limit s k)))
    : IsTrue
        (lt_nat (nat_of_bin (ceil_quotient b (bin_power (scale_base s) k))) (human_base s)) =
  let
    p : BinPos = bin_power (scale_base s) k;
    d : Nat = human_unit_power s k;
    whole : Nat = nat_of_bin (ceil_quotient b p)
  in
    leq_predecessor_of_positive
      whole
      (human_base s)
      (positive_bin (scale_base s))
      (ceil_coefficient_cap
        (nat_of_bin b)
        d
        whole
        (before_base_nat s)
        fits
        (ceil_quotient_bounds b p).2)

theorem whole_cap_or_last
      (s : HumanScale) (b : BinNat) (k : Nat) (known : unit_selection_facts s b k) (test : Bool)
    : Equal Bool (lt_nat k six) test
      → IsTrue
        (bool_or
          (lt_nat (nat_of_bin (ceil_quotient b (bin_power (scale_base s) k))) (human_base s))
          (leq_nat six k)) =
  let
    w : Nat = nat_of_bin (ceil_quotient b (bin_power (scale_base s) k));
    small : Bool = lt_nat w (human_base s);
    final : Bool = leq_nat six k
  in
    match test {
      False ↦ λseen. or_right small final ((proof false_reverse_leq for lt_nat) k six seen);
      True ↦ λseen. or_left small final (whole_below_base s b k (known.2.2.2 seen))
    }

theorem carry_by_precision
      (s : HumanScale) (b : BinNat) (k : Nat) (known : unit_selection_facts s b k) (flag : Bool)
    : Equal Bool (precision_flag b (bin_power (scale_base s) k)) flag
      → carry_facts s (nat_of_bin b) (precision_branch b k (bin_power (scale_base s) k) flag) =
  let
    p : BinPos = bin_power (scale_base s) k;
    d : Nat = human_unit_power s k;
    n : Nat = nat_of_bin b;
    ten_n : Nat = ten_times n;
    tenths : BinNat = times_ten b;
    t : Nat = nat_of_bin (ceil_quotient tenths p);
    w : Nat = nat_of_bin (ceil_quotient b p)
  in
    match flag {
      True ↦
        λobserved.
          let bounds : ceil_bounds ten_n d (mul t d) =
            ceil_source
              (nat_of_bin tenths)
              ten_n
              d
              (mul t d)
              (times_ten_value b)
              (ceil_quotient_bounds tenths p)
          in
            (known.1,
              (ceil_coefficient_low ten_n d t nine known.2.2.1 bounds.1,
                (ceil_coefficient_cap
                  ten_n
                  d
                  t
                  ninety_nine
                  (precision_comparison b p True observed)
                  bounds.2,
                  known.2.1)));
      False ↦
        λobserved.
          (known.1,
            (whole_at_least_ten
              n
              d
              w
              (reversed_false_leq
                ten_n
                (mul ninety_nine d)
                (precision_comparison b p False observed))
              (ceil_quotient_bounds b p).1,
              (whole_cap_or_last s b k known (lt_nat k six) Refl, known.2.1)))
    }

theorem carry_for_unit
      (s : HumanScale) (b : BinNat) (k : Nat) (known : unit_selection_facts s b k)
    : carry_facts s (nat_of_bin b) (select_precision b k (bin_power (scale_base s) k)) =
  carry_by_precision s b k known (precision_flag b (bin_power (scale_base s) k)) Refl

theorem carry_by_size
      (s : HumanScale) (b : BinNat) (flag : Bool)
    : Equal Bool (bin_leq (BinOf (scale_base s)) b) flag
      → IsTrue (leq_nat (human_base s) (nat_of_bin b))
      → carry_facts s (nat_of_bin b) (size_branch s b flag) =
  match flag {
    False ↦
      λmeasured.
        λscaled.
          cannot_be_true
            (leq_nat (human_base s) (nat_of_bin b))
            (comparison_value (BinOf (scale_base s)) b False measured)
            scaled;
    True ↦
      λmeasured. λscaled. carry_for_unit s b (human_rank s b) (human_rank_correct s b scaled)
  }

pub theorem human_carry_unit
      (s : HumanScale) (b : BinNat) (scaled : IsTrue (leq_nat (human_base s) (nat_of_bin b)))
    : carry_facts s (nat_of_bin b) (human_size_of s b) =
  carry_by_size s b (bin_leq (BinOf (scale_base s)) b) Refl scaled

theorem cap_in_domain
      (s : HumanScale)
      (b : BinNat)
      (k : Nat)
      (known : unit_selection_facts s b k)
      (width : IsTrue (leq_nat (bin_width b) sixty_four))
      (test : Bool)
    : Equal Bool (lt_nat k six) test → IsTrue (leq_nat (nat_of_bin b) (carry_limit s k)) =
  match test {
    True ↦ λseen. known.2.2.2 seen;
    False ↦
      λseen.
        let
          up : IsTrue (leq_nat k six) =
            (proof right for bool_and) (leq_nat one k) (leq_nat k six) known.1;
          down : IsTrue (leq_nat six k) = (proof false_reverse_leq for lt_nat) k six seen;
          last : Equal Nat k six = (proof antisym for leq_nat) k six up down
        in
          trans
            Bool
            (leq_nat (nat_of_bin b) (carry_limit s k))
            (leq_nat (nat_of_bin b) (carry_limit s six))
            True
            (cong Nat Bool k six (λi. leq_nat (nat_of_bin b) (carry_limit s i)) last)
            (input_fits_exa s b width)
  }

theorem domain_by_precision
      (s : HumanScale)
      (b : BinNat)
      (k : Nat)
      (known : unit_selection_facts s b k)
      (width : IsTrue (leq_nat (bin_width b) sixty_four))
      (flag : Bool)
    : domain_facts s (precision_branch b k (bin_power (scale_base s) k) flag) =
  match flag {
    True ↦ known.1;
    False ↦
      (known.1, whole_below_base s b k (cap_in_domain s b k known width (lt_nat k six) Refl))
  }

theorem domain_by_size
      (s : HumanScale)
      (b : BinNat)
      (width : IsTrue (leq_nat (bin_width b) sixty_four))
      (flag : Bool)
    : Equal Bool (bin_leq (BinOf (scale_base s)) b) flag
      → domain_facts s (size_branch s b flag) =
  let
    k : Nat = human_rank s b;
    p : BinPos = bin_power (scale_base s) k
  in
    match flag {
      False ↦ λmeasured. Proved;
      True ↦
        λmeasured.
          domain_by_precision
            s
            b
            k
            (human_rank_correct s b (comparison_value (BinOf (scale_base s)) b True measured))
            width
            (precision_flag b p)
    }

pub theorem human_domain_unit
      (s : HumanScale) (b : BinNat) (bounded : IsTrue (leq_nat (bin_width b) sixty_four))
    : domain_facts s (human_size_of s b) =
  domain_by_size s b bounded (bin_leq (BinOf (scale_base s)) b) Refl

theorem ceiling_display_leq
      (n : Nat)
      (d : Nat)
      (q : Nat)
      (bound : Nat)
      (target : IsTrue (leq_nat n (mul bound d)))
      (near : IsTrue (lt_nat (mul q d) (add n d)))
    : IsTrue (leq_nat (mul q d) (mul bound d)) =
  scale_weak q bound d (ceil_coefficient_cap n d q bound target near)

theorem display_order_grid
      (n : Nat)
      (m : Nat)
      (d : Nat)
      (q : Nat)
      (r : Nat)
      (order : IsTrue (leq_nat n m))
      (next : IsTrue (leq_nat m (mul r d)))
      (near : IsTrue (lt_nat (mul q d) (add n d)))
    : IsTrue (leq_nat (mul q d) (mul r d)) =
  ceiling_display_leq n d q r ((proof trans for leq_nat) n m (mul r d) order next) near

theorem mixed_display_order
      (n : Nat)
      (m : Nat)
      (d : Nat)
      (t : Nat)
      (w : Nat)
      (order : IsTrue (leq_nat n m))
      (next : IsTrue (leq_nat m (mul w d)))
      (near : IsTrue (lt_nat (mul t d) (add (ten_times n) d)))
    : IsTrue (leq_nat (mul t d) (ten_times (mul w d))) =
  let
    up : Nat = ten_times (mul w d);
    grid : Nat = mul (ten_times w) d;
    next_scaled : IsTrue (leq_nat (ten_times m) grid) =
      trans
        Bool
        (leq_nat (ten_times m) grid)
        (leq_nat (ten_times m) up)
        True
        (cong
          Nat
          Bool
          grid
          up
          (leq_nat (ten_times m))
          (sym Nat up grid (swapped_product w d ten)))
        (scale_weak m (mul w d) ten next)
  in
    trans
      Bool
      (leq_nat (mul t d) up)
      (leq_nat (mul t d) grid)
      True
      (cong Nat Bool up grid (leq_nat (mul t d)) (swapped_product w d ten))
      (display_order_grid
        (ten_times n)
        (ten_times m)
        d
        t
        (ten_times w)
        (scale_weak n m ten order)
        next_scaled
        near)

theorem tenths_bounds_at
      (b : BinNat) (p : BinPos)
    : ceil_bounds
        (ten_times (nat_of_bin b))
        (nat_value p)
        (mul (nat_of_bin (ceil_quotient (times_ten b) p)) (nat_value p)) =
  ceil_source
    (nat_of_bin (times_ten b))
    (ten_times (nat_of_bin b))
    (nat_value p)
    (mul (nat_of_bin (ceil_quotient (times_ten b) p)) (nat_value p))
    (times_ten_value b)
    (ceil_quotient_bounds (times_ten b) p)

theorem impossible_precision_order
      (b : BinNat)
      (c : BinNat)
      (p : BinPos)
      (ordered : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
      (first : Equal Bool (precision_flag b p) False)
      (second : Equal Bool (precision_flag c p) True)
    : Bottom =
  let
    a : Nat = ten_times (nat_of_bin b);
    z : Nat = ten_times (nat_of_bin c);
    mid : Nat = mul ninety_nine (nat_value p);
    a_small : IsTrue (leq_nat a mid) =
      (proof trans for leq_nat)
        a
        z
        mid
        (scale_weak (nat_of_bin b) (nat_of_bin c) ten ordered)
        (precision_comparison c p True second)
  in
    cannot_be_true (leq_nat a mid) (precision_comparison b p False first) a_small

theorem same_unit_order_cases
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (k : Nat)
      (ordered : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
      (first : Bool)
      (second : Bool)
    : Equal Bool (precision_flag b (bin_power (scale_base s) k)) first
      → Equal Bool (precision_flag c (bin_power (scale_base s) k)) second
      → IsTrue
        (leq_nat
          (human_tenths s (precision_branch b k (bin_power (scale_base s) k) first))
          (human_tenths s (precision_branch c k (bin_power (scale_base s) k) second))) =
  let
    p : BinPos = bin_power (scale_base s) k;
    d : Nat = human_unit_power s k;
    n : Nat = nat_of_bin b;
    m : Nat = nat_of_bin c;
    t : Nat = nat_of_bin (ceil_quotient (times_ten b) p);
    u : Nat = nat_of_bin (ceil_quotient (times_ten c) p);
    w : Nat = nat_of_bin (ceil_quotient b p);
    v : Nat = nat_of_bin (ceil_quotient c p)
  in
    match first {
      False ↦
        match second {
          False ↦
            λleft.
              λright.
                scale_weak
                  (mul w d)
                  (mul v d)
                  ten
                  (display_order_grid
                    n
                    m
                    d
                    w
                    v
                    ordered
                    (ceil_quotient_bounds c p).1
                    (ceil_quotient_bounds b p).2);
          True ↦ λleft. λright. absurd (impossible_precision_order b c p ordered left right)
        };
      True ↦
        match second {
          False ↦
            λleft.
              λright.
                mixed_display_order
                  n
                  m
                  d
                  t
                  v
                  ordered
                  (ceil_quotient_bounds c p).1
                  (tenths_bounds_at b p).2;
          True ↦
            λleft.
              λright.
                display_order_grid
                  (ten_times n)
                  (ten_times m)
                  d
                  t
                  u
                  (scale_weak n m ten ordered)
                  (tenths_bounds_at c p).1
                  (tenths_bounds_at b p).2
        }
    }

fn scaled_at (s : HumanScale) (b : BinNat) (k : Nat) : HumanSize =
  select_precision b k (bin_power (scale_base s) k)

theorem same_unit_order
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (k : Nat)
      (ordered : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
    : IsTrue (leq_nat (human_tenths s (scaled_at s b k)) (human_tenths s (scaled_at s c k))) =
  same_unit_order_cases
    s
    b
    c
    k
    ordered
    (precision_flag b (bin_power (scale_base s) k))
    (precision_flag c (bin_power (scale_base s) k))
    Refl
    Refl

theorem scaled_under_limit_cases
      (s : HumanScale)
      (b : BinNat)
      (k : Nat)
      (fits : IsTrue (leq_nat (nat_of_bin b) (carry_limit s k)))
      (fractional : Bool)
    : IsTrue
        (leq_nat
          (human_tenths s (precision_branch b k (bin_power (scale_base s) k) fractional))
          (ten_times (carry_limit s k))) =
  let
    p : BinPos = bin_power (scale_base s) k;
    d : Nat = human_unit_power s k;
    bound : Nat = before_base_nat s;
    n : Nat = nat_of_bin b;
    t : Nat = nat_of_bin (ceil_quotient (times_ten b) p);
    w : Nat = nat_of_bin (ceil_quotient b p)
  in
    match fractional {
      True ↦
        mixed_display_order
          n
          (carry_limit s k)
          d
          t
          bound
          fits
          ((proof refl for leq_nat) (carry_limit s k))
          (tenths_bounds_at b p).2;
      False ↦
        scale_weak
          (mul w d)
          (carry_limit s k)
          ten
          (ceiling_display_leq n d w bound fits (ceil_quotient_bounds b p).2)
    }

theorem scaled_under_limit
      (s : HumanScale)
      (b : BinNat)
      (k : Nat)
      (fits : IsTrue (leq_nat (nat_of_bin b) (carry_limit s k)))
    : IsTrue (leq_nat (human_tenths s (scaled_at s b k)) (ten_times (carry_limit s k))) =
  scaled_under_limit_cases s b k fits (precision_flag b (bin_power (scale_base s) k))

theorem scaled_rounds_up
      (s : HumanScale) (b : BinNat) (k : Nat)
    : IsTrue (leq_nat (ten_times (nat_of_bin b)) (human_tenths s (scaled_at s b k))) =
  (scaled_display_ceil s b k (precision_flag b (bin_power (scale_base s) k))).1

theorem later_unit_order
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (k : Nat)
      (later : Nat)
      (inside : IsTrue (leq_nat (nat_of_bin b) (carry_limit s k)))
      (outside : IsTrue (lt_nat (carry_limit s k) (nat_of_bin c)))
    : IsTrue
        (leq_nat (human_tenths s (scaled_at s b k)) (human_tenths s (scaled_at s c later))) =
  let
    first : Nat = human_tenths s (scaled_at s b k);
    bound : Nat = ten_times (carry_limit s k);
    input : Nat = ten_times (nat_of_bin c);
    last : Nat = human_tenths s (scaled_at s c later)
  in
    (proof trans for leq_nat)
      first
      bound
      last
      (scaled_under_limit s b k inside)
      ((proof trans for leq_nat)
        bound
        input
        last
        (scale_weak
          (carry_limit s k)
          (nat_of_bin c)
          ten
          ((proof true_leq for lt_nat) (carry_limit s k) (nat_of_bin c) outside))
        (scaled_rounds_up s c later))

theorem cannot_skip_small_first
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (k : Nat)
      (order : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
      (first : Equal Bool (rank_flag s b k) False)
      (second : Equal Bool (rank_flag s c k) True)
    : Bottom =
  cannot_be_true
    (leq_nat (nat_of_bin b) (carry_limit s k))
    (reflect_carry_limit b s k False first)
    ((proof trans for leq_nat)
      (nat_of_bin b)
      (nat_of_bin c)
      (carry_limit s k)
      order
      (reflect_carry_limit c s k True second))

fn search_from (s : HumanScale) (b : BinNat) (k : Nat) (more : Nat) : Nat =
  rank_search b (scale_base s) (before_base s) k more

fn display_ordered (s : HumanScale) (a : HumanSize) (b : HumanSize) : Omega =
  IsTrue (leq_nat (human_tenths s a) (human_tenths s b))

theorem search_pair_cases
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (k : Nat)
      (more : Nat)
      (order : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
      (next : display_ordered
        s
        (scaled_at s b (search_from s b (Suc k) more))
        (scaled_at s c (search_from s c (Suc k) more)))
      (left : Bool)
      (right : Bool)
    : Equal Bool (rank_flag s b k) left
      → Equal Bool (rank_flag s c k) right
      → display_ordered s
        (scaled_at s b (rank_at s b k more left))
        (scaled_at s c (rank_at s c k more right)) =
  match left {
    True ↦
      match right {
        True ↦ λseen_b. λseen_c. same_unit_order s b c k order;
        False ↦
          λseen_b.
            λseen_c.
              later_unit_order
                s
                b
                c
                k
                (search_from s c (Suc k) more)
                (reflect_carry_limit b s k True seen_b)
                (reversed_false_leq
                  (nat_of_bin c)
                  (carry_limit s k)
                  (reflect_carry_limit c s k False seen_c))
      };
    False ↦
      match right {
        True ↦ λseen_b. λseen_c. absurd (cannot_skip_small_first s b c k order seen_b seen_c);
        False ↦ λseen_b. λseen_c. next
      }
  }

theorem search_pair
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (k : Nat)
      (fuel : Nat)
      (order : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
    : display_ordered s
        (scaled_at s b (search_from s b k fuel))
        (scaled_at s c (search_from s c k fuel)) =
  match fuel {
    Zero ↦ same_unit_order s b c k order;
    Suc more ↦
      search_pair_cases
        s
        b
        c
        k
        more
        order
        (search_pair s b c (Suc k) more order)
        (rank_flag s b k)
        (rank_flag s c k)
        Refl
        Refl
  }

theorem exact_before_any
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (right : Bool)
      (order : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
    : display_ordered s (HumanExact (nat_of_bin b)) (size_branch s c right) =
  (proof trans for leq_nat)
    (ten_times (nat_of_bin b))
    (ten_times (nat_of_bin c))
    (human_tenths s (size_branch s c right))
    (scale_weak (nat_of_bin b) (nat_of_bin c) ten order)
    (display_ceil s c right).1

theorem order_size_cases
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (order : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
      (left : Bool)
      (right : Bool)
    : Equal Bool (bin_leq (BinOf (scale_base s)) b) left
      → Equal Bool (bin_leq (BinOf (scale_base s)) c) right
      → display_ordered s (size_branch s b left) (size_branch s c right) =
  match left {
    False ↦ λseen_b. λseen_c. exact_before_any s b c right order;
    True ↦
      match right {
        True ↦ λseen_b. λseen_c. search_pair s b c one five order;
        False ↦
          λseen_b.
            λseen_c.
              let base : BinNat =
                BinOf (scale_base s)
              in
                absurd
                  (cannot_be_true
                    (leq_nat (human_base s) (nat_of_bin c))
                    (comparison_value base c False seen_c)
                    ((proof trans for leq_nat)
                      (human_base s)
                      (nat_of_bin b)
                      (nat_of_bin c)
                      (comparison_value base b True seen_b)
                      order))
      }
  }

pub theorem human_monotone
      (s : HumanScale)
      (b : BinNat)
      (c : BinNat)
      (ordered : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin c)))
    : IsTrue
        (leq_nat (human_tenths s (human_size_of s b)) (human_tenths s (human_size_of s c))) =
  order_size_cases
    s
    b
    c
    ordered
    (bin_leq (BinOf (scale_base s)) b)
    (bin_leq (BinOf (scale_base s)) c)
    Refl
    Refl
```

## Design notes

The `Nat` readings of the input and of the unit power are the semantic
model, not intermediates on the display path. Operationally, the module
reads out only small coefficients from binary results in the input domain.
It reuses `render_decimal` for those digits. `HumanIec` and `HumanIecI`
share a numeric path; only the suffix spelling differs.

An exact power at unit E is in domain. Coefficient saturation at E is not.
The total binary input type also admits values beyond the stated width;
there is no compatibility or performance promise for rendering them.
GNU coreutils 9.7 `numfmt` disagrees with exact rounding at certain large
IEC tenths boundaries. This package uses exact rounding rather than
replicating those discrepancies.

## References

- [Human-readable size scaling][contract] — Ken §89; normative scaling,
  rendering, and Completion laws.
- [Binary natural numbers][binary] — Ken §90; arithmetic carrier and proofs.
- [numfmt manual][numfmt] — GNU coreutils manual; client scale terminology.

[contract]: ../../../../spec/50-stdlib/89-human-size.md
[completion]: ../../../../spec/50-stdlib/89-human-size.md#3-completion-laws
[binary]: ../../../../spec/50-stdlib/90-binary-naturals.md
[numfmt]:
  https://www.gnu.org/software/coreutils/manual/html_node/numfmt-invocation.html

## Trust & derivation

The binary arithmetic is from `Data.Numeric.Binary`; its value laws
transport exact ceiling into `Nat`. The proof of rendering uses the
constructor equations and names the existing decimal renderer rather than
assuming a parser inverse. The implementation uses existing `Bytes` and
`Int` operations and their inherited primitive registrations. It adds no
primitive, axiom, class, or kernel rule.
