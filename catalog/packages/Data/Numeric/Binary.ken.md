# Binary natural numbers

Pure natural-number arithmetic on a canonical bit representation.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A small number often fits conveniently in structural `Nat`. Large counts
need a representation that is compact in their bit width. `BinNat` provides
that representation without changing which natural number a value denotes.
The bit operations below work on the representation directly; their laws
relate the result to ordinary structural arithmetic.

## Definition

`BinZero` is zero. `BinOf` wraps a positive value, whose low bit is carried
by `PosBit` and whose highest, implicit one is `PosOne`. `bin_put` omits a
leading zero when extending a value with no higher bits. There is exactly
one bit representation per natural number.

Addition joins the low bits and carries into the higher bits. Multiplication
shifts the high product and adds the other operand for a set low bit.
Comparison descends to the high bits, carrying whether equality there would
put the complete numbers in order. Division appends a dividend bit to the
previous remainder, compares that value with the divisor, and subtracts
once if the next quotient bit is set.

```ken
import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_r, two_to)

import Core.Classes.LawfulClasses (leq_nat, IsTrue)

import Data.Numeric.Nat.Order (lt_nat)

pub data BinPos : Type where {
  PosOne : BinPos;
  PosBit : (low : Bool) → (high : BinPos) → BinPos
}

export PosOne, PosBit

pub data BinNat : Type where {
  BinZero : BinNat;
  BinOf : (p : BinPos) → BinNat
}

export BinZero, BinOf

fn bin_put (bit : Bool) (high : BinNat) : BinNat =
  match high {
    BinZero ↦
      match bit {
        False ↦ BinZero;
        True ↦ BinOf PosOne
      };
    BinOf p ↦ BinOf (PosBit bit p)
  }

fn pos_succ (p : BinPos) : BinPos =
  match p {
    PosOne ↦ PosBit False PosOne;
    PosBit bit high ↦
      match bit {
        False ↦ PosBit True high;
        True ↦ PosBit False (pos_succ high)
      }
  }

fn bin_succ (b : BinNat) : BinNat =
  match b {
    BinZero ↦ BinOf PosOne;
    BinOf p ↦ BinOf (pos_succ p)
  }

pub fn bin_of_nat (n : Nat) : BinNat =
  match n {
    Zero ↦ BinZero;
    Suc m ↦ bin_succ (bin_of_nat m)
  }

pub fn nat_of_bin (n : BinNat) : Nat =
  match n {
    BinZero ↦ Zero;
    BinOf p ↦ nat_of_pos p
  }

fn nat_of_pos (p : BinPos) : Nat =
  match p {
    PosOne ↦ Suc Zero;
    PosBit bit high ↦
      let doubled : Nat =
        double_nat (nat_of_pos high)
      in
        match bit {
          False ↦ doubled;
          True ↦ Suc doubled
        }
  }

fn double_nat (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc m ↦ Suc (Suc (double_nat m))
  }

pub fn bin_width (n : BinNat) : Nat =
  match n {
    BinZero ↦ Zero;
    BinOf p ↦ pos_width p
  }

fn pos_width (p : BinPos) : Nat = Suc (pos_depth p)

fn pos_depth (p : BinPos) : Nat =
  match p {
    PosOne ↦ Zero;
    PosBit _ high ↦ Suc (pos_depth high)
  }

fn pos_add (a : BinPos) (b : BinPos) : BinPos =
  match a {
    PosOne ↦ pos_succ b;
    PosBit low_a high_a ↦
      match b {
        PosOne ↦ pos_succ a;
        PosBit low_b high_b ↦
          let high_sum : BinPos =
            pos_add high_a high_b
          in
            match low_a {
              False ↦ PosBit low_b high_sum;
              True ↦
                match low_b {
                  False ↦ PosBit True high_sum;
                  True ↦ PosBit False (pos_succ high_sum)
                }
            }
      }
  }

pub fn bin_add (a : BinNat) (b : BinNat) : BinNat =
  match a {
    BinZero ↦ b;
    BinOf p ↦
      match b {
        BinZero ↦ a;
        BinOf q ↦ BinOf (pos_add p q)
      }
  }

fn pos_mul (a : BinPos) (b : BinPos) : BinPos =
  match a {
    PosOne ↦ b;
    PosBit low high ↦
      let shifted : BinPos =
        PosBit False (pos_mul high b)
      in
        match low {
          False ↦ shifted;
          True ↦ pos_add shifted b
        }
  }

pub fn bin_mul (a : BinNat) (b : BinNat) : BinNat =
  match a {
    BinZero ↦ BinZero;
    BinOf p ↦
      match b {
        BinZero ↦ BinZero;
        BinOf q ↦ BinOf (pos_mul p q)
      }
  }

fn admits_equal_high (inclusive : Bool) (left : Bool) (right : Bool) : Bool =
  match left {
    False ↦
      match right {
        False ↦ inclusive;
        True ↦ True
      };
    True ↦
      match right {
        False ↦ False;
        True ↦ inclusive
      }
  }

fn pos_order (inclusive : Bool) (a : BinPos) (b : BinPos) : Bool =
  match a {
    PosOne ↦
      match b {
        PosOne ↦ inclusive;
        PosBit _ _ ↦ True
      };
    PosBit low_a high_a ↦
      match b {
        PosOne ↦ False;
        PosBit low_b high_b ↦ pos_order (admits_equal_high inclusive low_a low_b) high_a high_b
      }
  }

pub fn bin_leq (a : BinNat) (b : BinNat) : Bool =
  match a {
    BinZero ↦ True;
    BinOf p ↦
      match b {
        BinZero ↦ False;
        BinOf q ↦ pos_order True p q
      }
  }

-- Private: difference under the division digit’s ordered guard.
fn pos_sub (a : BinPos) (b : BinNat) : BinNat =
  match b {
    BinZero ↦ BinOf a;
    BinOf q ↦
      match a {
        PosOne ↦ BinZero;
        PosBit low_a high_a ↦
          match q {
            PosOne ↦
              match low_a {
                True ↦ BinOf (PosBit False high_a);
                False ↦ bin_put True (pos_sub high_a b)
              };
            PosBit low_b high_b ↦
              match low_a {
                True ↦
                  match low_b {
                    True ↦ bin_put False (pos_sub high_a (BinOf high_b));
                    False ↦ bin_put True (pos_sub high_a (BinOf high_b))
                  };
                False ↦
                  match low_b {
                    False ↦ bin_put False (pos_sub high_a (BinOf high_b));
                    True ↦ bin_put True (pos_sub high_a (BinOf (pos_succ high_b)))
                  }
              }
          }
      }
  }

pub fn bin_sub (a : BinNat) (b : BinNat) : BinNat =
  match a {
    BinZero ↦ BinZero;
    BinOf p ↦ pos_sub p b
  }

pub fn bin_divmod (n : BinNat) (d : BinPos) : (q : BinNat) × BinNat =
  match n {
    BinZero ↦ (BinZero, BinZero);
    BinOf p ↦ pos_divmod p (BinOf d)
  }

fn pos_divmod (n : BinPos) (d : BinNat) : (q : BinNat) × BinNat =
  match n {
    PosOne ↦ division_step d BinZero (BinOf PosOne);
    PosBit low high ↦
      let prefix : (q : BinNat) × BinNat =
        pos_divmod high d
      in
        division_step d prefix.1 (bin_put low prefix.2)
  }

fn division_step (d : BinNat) (q : BinNat) (candidate : BinNat) : (out : BinNat) × BinNat =
  select_division_digit d q candidate (bin_leq d candidate)

fn select_division_digit
      (d : BinNat) (q : BinNat) (candidate : BinNat) (take : Bool)
    : (out : BinNat) × BinNat =
  match take {
    True ↦ (bin_put True q, bin_sub candidate d);
    False ↦ (bin_put False q, candidate)
  }

const bin_ten : BinNat = BinOf (PosBit False (PosBit True (PosBit False PosOne)))

pub fn bin_of_digits (bytes : List UInt8) : BinNat = digits_fold BinZero bytes

fn digits_fold (acc : BinNat) (bytes : List UInt8) : BinNat =
  match bytes {
    Nil ↦ acc;
    Cons byte rest ↦
      digits_fold (bin_add (bin_mul acc bin_ten) (bin_of_nat (digit_value byte))) rest
  }

fn digit_value (b : UInt8) : Nat = digit_code (uint8_to_int b)

fn digit_code (c : Int) : Nat =
  match eq_int c (49 : Int) {
    True ↦ Suc Zero;
    False ↦
      match eq_int c (50 : Int) {
        True ↦ Suc (Suc Zero);
        False ↦
          match eq_int c (51 : Int) {
            True ↦ Suc (Suc (Suc Zero));
            False ↦
              match eq_int c (52 : Int) {
                True ↦ Suc (Suc (Suc (Suc Zero)));
                False ↦
                  match eq_int c (53 : Int) {
                    True ↦ Suc (Suc (Suc (Suc (Suc Zero))));
                    False ↦
                      match eq_int c (54 : Int) {
                        True ↦ Suc (Suc (Suc (Suc (Suc (Suc Zero)))));
                        False ↦
                          match eq_int c (55 : Int) {
                            True ↦ Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))));
                            False ↦
                              match eq_int c (56 : Int) {
                                True ↦ Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))));
                                False ↦
                                  match eq_int c (57 : Int) {
                                    True ↦
                                      Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))));
                                    False ↦ Zero
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }
```

A host reports sizes, counts and times as `Int`. `int_to_bin` takes the low
`bits` bits of such a number, so the caller states how wide it can be. It
halves the number once per bit and stops when nothing is left. A negative
number gives zero. `bin_to_int` goes the other way, for a number of any size.

```ken
pub fn int_to_bin (bits : Nat) (value : Int) : BinNat =
  match bits {
    Zero ↦ BinZero;
    Suc fewer ↦
      match leq_int value 0 {
        True ↦ BinZero;
        False ↦ bin_put (eq_int (mod_int value 2) 1) (int_to_bin fewer (div_int value 2))
      }
  }

pub fn bin_to_int (n : BinNat) : Int =
  match n {
    BinZero ↦ 0;
    BinOf p ↦ pos_to_int p
  }

fn pos_to_int (p : BinPos) : Int =
  match p {
    PosOne ↦ 1;
    PosBit low high ↦
      let doubled : Int =
        mul_int 2 (pos_to_int high)
      in
        match low {
          False ↦ doubled;
          True ↦ add_int doubled 1
        }
  }
```

## Using it

Build a large input from decimal bytes. `bin_of_digits` does not validate
input: a non-digit contributes zero at its place. Use a validated digit
sequence for a numeral. Divide using a `BinPos` so zero is never a divisor.
The pair contains the quotient first and the remainder second.

```ken example
const input : BinNat = bin_of_digits (bytes_to_list b"1101")

const two : BinPos = PosBit False PosOne

const halves : (q : BinNat) × BinNat = bin_divmod input two
```

`halves` represents 550 and 1. Use `nat_of_bin` to read out a small result
in `Nat` if needed. Keep large values binary for subsequent arithmetic.

A size that a host reports has at most 64 bits. `int_to_bin` takes that width,
and drops the higher bits of a number that has more.

```ken example
const width : Nat = nat_of_bin (bin_of_digits (bytes_to_list b"64"))

const size : BinNat = int_to_bin width 4294967296

const doubled_size : Int = bin_to_int (bin_mul size (BinOf two))
```

`doubled_size` is 8589934592.

## Laws & proofs

The conversion laws prove both round trips between `BinNat` and `Nat`. The
arithmetic laws reflect addition, multiplication and order into structural
`Nat`. For a positive quotient digit, exact reconstruction of the guarded
subtraction gives the division step equation. The incoming strict remainder
bound ensures that at most one subtraction is needed and proves the next
remainder bound.

The conversions from and to `Int` have no law. Ken computes `div_int` and
`mod_int` on literals but has no law about either, so nothing relates the
bits of `int_to_bin bits n` to `n`, and this package adds no axiom for it.
The round trip is tested on chosen numbers instead, from 0 to `2^64 - 1`.

```ken
theorem pos_succ_value (p : BinPos) : Equal Nat (nat_of_pos (pos_succ p)) (Suc (nat_of_pos p)) =
  match p {
    PosOne ↦ Proved;
    PosBit low high ↦
      match low {
        False ↦ Refl;
        True ↦
          cong
            Nat
            Nat
            (nat_of_pos (pos_succ high))
            (Suc (nat_of_pos high))
            double_nat
            (pos_succ_value high)
      }
  }

theorem bin_succ_value (b : BinNat) : Equal Nat (nat_of_bin (bin_succ b)) (Suc (nat_of_bin b)) =
  match b {
    BinZero ↦ Proved;
    BinOf p ↦ pos_succ_value p
  }

pub proof value for bin_of_nat (n : Nat) : Equal Nat (nat_of_bin (bin_of_nat n)) n =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      trans
        Nat
        (nat_of_bin (bin_of_nat (Suc m)))
        (Suc (nat_of_bin (bin_of_nat m)))
        (Suc m)
        (bin_succ_value (bin_of_nat m))
        (cong Nat Nat (nat_of_bin (bin_of_nat m)) m Suc ((proof value for bin_of_nat) m))
  }

theorem double_sum
      (a : Nat) (b : Nat)
    : Equal Nat (double_nat (add a b)) (add (double_nat a) (double_nat b)) =
  match b {
    Zero ↦ Refl;
    Suc n ↦
      cong
        Nat
        Nat
        (double_nat (add a n))
        (add (double_nat a) (double_nat n))
        (λx. Suc (Suc x))
        (double_sum a n)
  }

theorem double_eq_add (n : Nat) : Equal Nat (double_nat n) (add n n) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      cong
        Nat
        Nat
        (Suc (double_nat m))
        (add (Suc m) m)
        Suc
        (trans
          Nat
          (Suc (double_nat m))
          (Suc (add m m))
          (add (Suc m) m)
          (cong Nat Nat (double_nat m) (add m m) Suc (double_eq_add m))
          (sym Nat (add (Suc m) m) (Suc (add m m)) ((proof suc_l for add) m m)))
  }

theorem add_one_left (n : Nat) : Equal Nat (Suc n) (add (Suc Zero) n) =
  trans
    Nat
    (Suc n)
    (Suc (add Zero n))
    (add (Suc Zero) n)
    (cong Nat Nat n (add Zero n) Suc (sym Nat (add Zero n) n ((proof zero_l for add) n)))
    (sym Nat (add (Suc Zero) n) (Suc (add Zero n)) ((proof suc_l for add) Zero n))

theorem double_join_sum
      (a : Nat) (b : Nat) (sum : Nat) (same : Equal Nat sum (add a b))
    : Equal Nat (double_nat sum) (add (double_nat a) (double_nat b)) =
  trans
    Nat
    (double_nat sum)
    (double_nat (add a b))
    (add (double_nat a) (double_nat b))
    (cong Nat Nat sum (add a b) double_nat same)
    (double_sum a b)

theorem join_sum_left_suc
      (a : Nat) (b : Nat) (sum : Nat) (same : Equal Nat sum (add a b))
    : Equal Nat (Suc sum) (add (Suc a) b) =
  trans
    Nat
    (Suc sum)
    (Suc (add a b))
    (add (Suc a) b)
    (cong Nat Nat sum (add a b) Suc same)
    (sym Nat (add (Suc a) b) (Suc (add a b)) ((proof suc_l for add) a b))

theorem pos_add_value
      (a : BinPos) (b : BinPos)
    : Equal Nat (nat_of_pos (pos_add a b)) (add (nat_of_pos a) (nat_of_pos b)) =
  match a {
    PosOne ↦
      trans
        Nat
        (nat_of_pos (pos_succ b))
        (Suc (nat_of_pos b))
        (add (Suc Zero) (nat_of_pos b))
        (pos_succ_value b)
        (add_one_left (nat_of_pos b));
    PosBit low_a high_a ↦
      match b {
        PosOne ↦ pos_succ_value (PosBit low_a high_a);
        PosBit low_b high_b ↦
          let
            x : Nat = double_nat (nat_of_pos high_a);
            y : Nat = double_nat (nat_of_pos high_b);
            q : BinPos = pos_add high_a high_b;
            sum : Nat = double_nat (nat_of_pos q);
            high_eq : Equal Nat sum (add x y) =
              double_join_sum
                (nat_of_pos high_a)
                (nat_of_pos high_b)
                (nat_of_pos q)
                (pos_add_value high_a high_b)
          in
            match low_a {
              False ↦
                match low_b {
                  False ↦ high_eq;
                  True ↦ cong Nat Nat sum (add x y) Suc high_eq
                };
              True ↦
                match low_b {
                  False ↦ join_sum_left_suc x y sum high_eq;
                  True ↦
                    trans
                      Nat
                      (double_nat (nat_of_pos (pos_succ q)))
                      (Suc (Suc sum))
                      (Suc (add (Suc x) y))
                      (cong
                        Nat
                        Nat
                        (nat_of_pos (pos_succ q))
                        (Suc (nat_of_pos q))
                        double_nat
                        (pos_succ_value q))
                      (cong
                        Nat
                        Nat
                        (Suc sum)
                        (add (Suc x) y)
                        Suc
                        (join_sum_left_suc x y sum high_eq))
                }
            }
      }
  }

pub proof value for bin_add
      (a : BinNat) (b : BinNat)
    : Equal Nat (nat_of_bin (bin_add a b)) (add (nat_of_bin a) (nat_of_bin b)) =
  match a {
    BinZero ↦
      sym Nat (add Zero (nat_of_bin b)) (nat_of_bin b) ((proof zero_l for add) (nat_of_bin b));
    BinOf p ↦
      match b {
        BinZero ↦ Refl;
        BinOf q ↦ pos_add_value p q
      }
  }

theorem double_product
      (x : Nat) (y : Nat)
    : Equal Nat (double_nat (mul x y)) (mul x (double_nat y)) =
  trans
    Nat
    (double_nat (mul x y))
    (add (mul x y) (mul x y))
    (mul x (double_nat y))
    (double_eq_add (mul x y))
    (sym
      Nat
      (mul x (double_nat y))
      (add (mul x y) (mul x y))
      (trans
        Nat
        (mul x (double_nat y))
        (mul x (add y y))
        (add (mul x y) (mul x y))
        (cong Nat Nat (double_nat y) (add y y) (mul x) (double_eq_add y))
        (mul_add_distrib_r x y y)))

theorem pos_mul_value_right
      (a : BinPos) (b : BinPos)
    : Equal Nat (nat_of_pos (pos_mul a b)) (mul (nat_of_pos b) (nat_of_pos a)) =
  match a {
    PosOne ↦
      sym
        Nat
        (mul (nat_of_pos b) (Suc Zero))
        (nat_of_pos b)
        ((proof one_r for mul) (nat_of_pos b));
    PosBit low high ↦
      let
        x : Nat = nat_of_pos b;
        y : Nat = nat_of_pos high;
        product : BinPos = pos_mul high b;
        shifted : Nat = double_nat (nat_of_pos product);
        doubled_y : Nat = double_nat y;
        scaled_eq : Equal Nat shifted (mul x doubled_y) =
          trans
            Nat
            shifted
            (double_nat (mul x y))
            (mul x doubled_y)
            (cong
              Nat
              Nat
              (nat_of_pos product)
              (mul x y)
              double_nat
              (pos_mul_value_right high b))
            (double_product x y)
      in
        match low {
          False ↦ scaled_eq;
          True ↦
            trans
              Nat
              (nat_of_pos (pos_add (PosBit False product) b))
              (add shifted x)
              (add (mul x doubled_y) x)
              (pos_add_value (PosBit False product) b)
              (cong Nat Nat shifted (mul x doubled_y) (λv. add v x) scaled_eq)
        }
  }

pub proof value for bin_mul
      (a : BinNat) (b : BinNat)
    : Equal Nat (nat_of_bin (bin_mul a b)) (mul (nat_of_bin a) (nat_of_bin b)) =
  match a {
    BinZero ↦ sym Nat (mul Zero (nat_of_bin b)) Zero ((proof zero_l for mul) (nat_of_bin b));
    BinOf p ↦
      match b {
        BinZero ↦ Proved;
        BinOf q ↦
          trans
            Nat
            (nat_of_pos (pos_mul p q))
            (mul (nat_of_pos q) (nat_of_pos p))
            (mul (nat_of_pos p) (nat_of_pos q))
            (pos_mul_value_right p q)
            ((proof comm for mul) (nat_of_pos q) (nat_of_pos p))
      }
  }

const ten_nat : Nat = nat_of_bin bin_ten

fn decimal_fold (acc : Nat) (bytes : List UInt8) : Nat =
  match bytes {
    Nil ↦ acc;
    Cons byte rest ↦ decimal_fold (add (mul acc ten_nat) (digit_value byte)) rest
  }

theorem append_digit_value
      (acc : BinNat) (d : Nat)
    : Equal Nat
        (nat_of_bin (bin_add (bin_mul acc bin_ten) (bin_of_nat d)))
        (add (mul (nat_of_bin acc) ten_nat) d) =
  let
    p : BinNat = bin_mul acc bin_ten;
    digit : BinNat = bin_of_nat d;
    p_nat : Nat = nat_of_bin p;
    d_nat : Nat = nat_of_bin digit;
    product : Nat = mul (nat_of_bin acc) ten_nat
  in
    trans
      Nat
      (nat_of_bin (bin_add p digit))
      (add p_nat d_nat)
      (add product d)
      ((proof value for bin_add) p digit)
      (trans
        Nat
        (add p_nat d_nat)
        (add p_nat d)
        (add product d)
        (cong Nat Nat d_nat d (add p_nat) ((proof value for bin_of_nat) d))
        (cong Nat Nat p_nat product (λv. add v d) ((proof value for bin_mul) acc bin_ten)))

theorem digits_fold_value
      (acc : BinNat) (bytes : List UInt8)
    : Equal Nat (nat_of_bin (digits_fold acc bytes)) (decimal_fold (nat_of_bin acc) bytes) =
  match bytes {
    Nil ↦ Refl;
    Cons byte rest ↦
      let
        digit : Nat = digit_value byte;
        next : BinNat = bin_add (bin_mul acc bin_ten) (bin_of_nat digit);
        next_nat : Nat = add (mul (nat_of_bin acc) ten_nat) digit
      in
        trans
          Nat
          (nat_of_bin (digits_fold next rest))
          (decimal_fold (nat_of_bin next) rest)
          (decimal_fold next_nat rest)
          (digits_fold_value next rest)
          (cong
            Nat
            Nat
            (nat_of_bin next)
            next_nat
            (λv. decimal_fold v rest)
            (append_digit_value acc digit))
  }

pub proof value for bin_of_digits
      (bytes : List UInt8)
    : Equal Nat (nat_of_bin (bin_of_digits bytes)) (decimal_fold Zero bytes) =
  digits_fold_value BinZero bytes

fn nat_order (inclusive : Bool) (x : Nat) (y : Nat) : Bool =
  match inclusive {
    True ↦ leq_nat x y;
    False ↦ lt_nat x y
  }

fn bit_value (b : Bool) (n : Nat) : Nat =
  match b {
    False ↦ double_nat n;
    True ↦ Suc (double_nat n)
  }

theorem lt_low_00
      (x : Nat) (y : Nat)
    : Equal Bool (lt_nat (double_nat x) (double_nat y)) (lt_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ lt_low_00 x_pos y_pos
      }
  }

theorem lt_low_01
      (x : Nat) (y : Nat)
    : Equal Bool (lt_nat (double_nat x) (Suc (double_nat y))) (leq_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ lt_low_01 x_pos y_pos
      }
  }

theorem lt_low_10
      (x : Nat) (y : Nat)
    : Equal Bool (lt_nat (Suc (double_nat x)) (double_nat y)) (lt_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ lt_low_10 x_pos y_pos
      }
  }

theorem lt_low_11
      (x : Nat) (y : Nat)
    : Equal Bool (lt_nat (Suc (double_nat x)) (Suc (double_nat y))) (lt_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ lt_low_11 x_pos y_pos
      }
  }

theorem leq_low_00
      (x : Nat) (y : Nat)
    : Equal Bool (leq_nat (double_nat x) (double_nat y)) (leq_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ leq_low_00 x_pos y_pos
      }
  }

theorem leq_low_01
      (x : Nat) (y : Nat)
    : Equal Bool (leq_nat (double_nat x) (Suc (double_nat y))) (leq_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ leq_low_01 x_pos y_pos
      }
  }

theorem leq_low_10
      (x : Nat) (y : Nat)
    : Equal Bool (leq_nat (Suc (double_nat x)) (double_nat y)) (lt_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ leq_low_10 x_pos y_pos
      }
  }

theorem leq_low_11
      (x : Nat) (y : Nat)
    : Equal Bool (leq_nat (Suc (double_nat x)) (Suc (double_nat y))) (leq_nat x y) =
  match x {
    Zero ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ Proved
      };
    Suc x_pos ↦
      match y {
        Zero ↦ Proved;
        Suc y_pos ↦ leq_low_11 x_pos y_pos
      }
  }

theorem nat_order_bits
      (inclusive : Bool) (a : Bool) (b : Bool) (x : Nat) (y : Nat)
    : Equal Bool
        (nat_order inclusive (bit_value a x) (bit_value b y))
        (nat_order (admits_equal_high inclusive a b) x y) =
  match inclusive {
    False ↦
      match a {
        False ↦
          match b {
            False ↦ lt_low_00 x y;
            True ↦ lt_low_01 x y
          };
        True ↦
          match b {
            False ↦ lt_low_10 x y;
            True ↦ lt_low_11 x y
          }
      };
    True ↦
      match a {
        False ↦
          match b {
            False ↦ leq_low_00 x y;
            True ↦ leq_low_01 x y
          };
        True ↦
          match b {
            False ↦ leq_low_10 x y;
            True ↦ leq_low_11 x y
          }
      }
  }

fn pred_nat (x : Nat) : Nat =
  match x {
    Zero ↦ Zero;
    Suc y ↦ y
  }

theorem pos_positive (p : BinPos) : Equal Nat (nat_of_pos p) (Suc (pred_nat (nat_of_pos p))) =
  match p {
    PosOne ↦ Proved;
    PosBit low high ↦
      match low {
        True ↦ Refl;
        False ↦ even_positive (nat_of_pos high) (pos_positive high)
      }
  }

theorem even_positive
      (x : Nat)
    : Equal Nat x (Suc (pred_nat x))
      → Equal Nat (double_nat x) (Suc (pred_nat (double_nat x))) =
  match x {
    Zero ↦ λimpossible. absurd impossible;
    Suc y ↦ λpositive. Refl
  }

theorem one_below_bit
      (inclusive : Bool) (low : Bool) (x : Nat)
    : Equal Nat x (Suc (pred_nat x))
      → Equal Bool True (nat_order inclusive (Suc Zero) (bit_value low x)) =
  match x {
    Zero ↦ λimpossible. absurd impossible;
    Suc y ↦
      λpositive.
        match inclusive {
          False ↦
            match low {
              False ↦ Proved;
              True ↦ Proved
            };
          True ↦
            match low {
              False ↦ Proved;
              True ↦ Proved
            }
        }
  }

theorem bit_above_one
      (inclusive : Bool) (low : Bool) (x : Nat)
    : Equal Nat x (Suc (pred_nat x))
      → Equal Bool False (nat_order inclusive (bit_value low x) (Suc Zero)) =
  match x {
    Zero ↦ λimpossible. absurd impossible;
    Suc y ↦
      λpositive.
        match inclusive {
          False ↦
            match low {
              False ↦ Proved;
              True ↦ Proved
            };
          True ↦
            match low {
              False ↦ Proved;
              True ↦ Proved
            }
        }
  }

theorem one_order
      (inclusive : Bool)
    : Equal Bool inclusive (nat_order inclusive (Suc Zero) (Suc Zero)) =
  match inclusive {
    False ↦ Proved;
    True ↦ Proved
  }

theorem pos_order_value
      (inclusive : Bool) (a : BinPos) (b : BinPos)
    : Equal Bool (pos_order inclusive a b) (nat_order inclusive (nat_of_pos a) (nat_of_pos b)) =
  match a {
    PosOne ↦
      match b {
        PosOne ↦ one_order inclusive;
        PosBit low high ↦ one_below_bit inclusive low (nat_of_pos high) (pos_positive high)
      };
    PosBit low_a high_a ↦
      match b {
        PosOne ↦ bit_above_one inclusive low_a (nat_of_pos high_a) (pos_positive high_a);
        PosBit low_b high_b ↦
          let
            tie : Bool = admits_equal_high inclusive low_a low_b;
            x : Nat = nat_of_pos high_a;
            y : Nat = nat_of_pos high_b;
            joined : Bool = nat_order inclusive (bit_value low_a x) (bit_value low_b y);
            higher : Bool = nat_order tie x y
          in
            trans
              Bool
              (pos_order tie high_a high_b)
              higher
              joined
              (pos_order_value tie high_a high_b)
              (sym Bool joined higher (nat_order_bits inclusive low_a low_b x y))
      }
  }

theorem positive_not_leq_zero
      (x : Nat)
    : Equal Nat x (Suc (pred_nat x)) → Equal Bool False (leq_nat x Zero) =
  match x {
    Zero ↦ λimpossible. absurd impossible;
    Suc y ↦ λpositive. Proved
  }

pub proof value for bin_leq
      (a : BinNat) (b : BinNat)
    : Equal Bool (bin_leq a b) (leq_nat (nat_of_bin a) (nat_of_bin b)) =
  match a {
    BinZero ↦ Proved;
    BinOf p ↦
      match b {
        BinZero ↦ positive_not_leq_zero (nat_of_pos p) (pos_positive p);
        BinOf q ↦ pos_order_value True p q
      }
  }

fn in_width_interval (count_minus_one : Nat) (n : Nat) : Omega =
  within_double (two_to count_minus_one) n

fn within_double (start : Nat) (n : Nat) : Omega =
  (lo : IsTrue (leq_nat start n)) × IsTrue (lt_nat n (double_nat start))

fn width_facts (width : Nat) (n : Nat) : Omega =
  match width {
    Zero ↦ Equal Nat n Zero;
    Suc rest ↦ in_width_interval rest n
  }

theorem shift_width
      (low : Bool) (depth : Nat) (n : Nat) (fits : in_width_interval depth n)
    : in_width_interval (Suc depth) (bit_value low n) =
  J
    (λstart _. within_double start (bit_value low n))
    (shift_double low (two_to depth) n fits)
    (double_eq_add (two_to depth))

theorem shift_double
      (low : Bool) (start : Nat) (n : Nat) (fits : within_double start n)
    : within_double (double_nat start) (bit_value low n) =
  let end : Nat =
    double_nat start
  in
    match low {
      False ↦
        (trans
          Bool
          (leq_nat end (double_nat n))
          (leq_nat start n)
          True
          (leq_low_00 start n)
          fits.1,
          trans
            Bool
            (lt_nat (double_nat n) (double_nat end))
            (lt_nat n end)
            True
            (lt_low_00 n end)
            fits.2);
      True ↦
        (trans
          Bool
          (leq_nat end (Suc (double_nat n)))
          (leq_nat start n)
          True
          (leq_low_01 start n)
          fits.1,
          trans
            Bool
            (lt_nat (Suc (double_nat n)) (double_nat end))
            (lt_nat n end)
            True
            (lt_low_10 n end)
            fits.2)
    }

theorem width_pos (p : BinPos) : in_width_interval (pos_depth p) (nat_of_pos p) =
  match p {
    PosOne ↦ (Proved, Proved);
    PosBit low high ↦ shift_width low (pos_depth high) (nat_of_pos high) (width_pos high)
  }

pub proof bounds for bin_width (b : BinNat) : width_facts (bin_width b) (nat_of_bin b) =
  match b {
    BinZero ↦ Proved;
    BinOf p ↦ width_pos p
  }

theorem double_bin_successor
      (b : BinNat)
    : Equal BinNat (bin_succ (bin_succ (bin_put False b))) (bin_put False (bin_succ b)) =
  match b {
    BinZero ↦ Refl;
    BinOf p ↦ Refl
  }

theorem odd_bin_successor
      (b : BinNat)
    : Equal BinNat (bin_succ (bin_put False b)) (bin_put True b) =
  match b {
    BinZero ↦ Proved;
    BinOf p ↦ Refl
  }

theorem double_into_binary
      (n : Nat)
    : Equal BinNat (bin_of_nat (double_nat n)) (bin_put False (bin_of_nat n)) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      trans
        BinNat
        (bin_of_nat (double_nat (Suc m)))
        (bin_succ (bin_succ (bin_put False (bin_of_nat m))))
        (bin_put False (bin_of_nat (Suc m)))
        (cong
          BinNat
          BinNat
          (bin_of_nat (double_nat m))
          (bin_put False (bin_of_nat m))
          (λb. bin_succ (bin_succ b))
          (double_into_binary m))
        (double_bin_successor (bin_of_nat m))
  }

theorem bit_into_binary
      (low : Bool) (n : Nat)
    : Equal BinNat (bin_of_nat (bit_value low n)) (bin_put low (bin_of_nat n)) =
  match low {
    False ↦ double_into_binary n;
    True ↦
      trans
        BinNat
        (bin_of_nat (Suc (double_nat n)))
        (bin_succ (bin_put False (bin_of_nat n)))
        (bin_put True (bin_of_nat n))
        (cong
          BinNat
          BinNat
          (bin_of_nat (double_nat n))
          (bin_put False (bin_of_nat n))
          bin_succ
          (double_into_binary n))
        (odd_bin_successor (bin_of_nat n))
  }

theorem pos_into_binary (p : BinPos) : Equal BinNat (bin_of_nat (nat_of_pos p)) (BinOf p) =
  match p {
    PosOne ↦ Proved;
    PosBit low high ↦
      let n : Nat =
        nat_of_pos high
      in
        trans
          BinNat
          (bin_of_nat (nat_of_pos (PosBit low high)))
          (bin_put low (bin_of_nat n))
          (BinOf (PosBit low high))
          (bit_into_binary low n)
          (cong BinNat BinNat (bin_of_nat n) (BinOf high) (bin_put low) (pos_into_binary high))
  }

pub proof value for nat_of_bin (b : BinNat) : Equal BinNat (bin_of_nat (nat_of_bin b)) b =
  match b {
    BinZero ↦ Proved;
    BinOf p ↦ pos_into_binary p
  }

theorem bin_put_value
      (low : Bool) (high : BinNat)
    : Equal Nat (nat_of_bin (bin_put low high)) (bit_value low (nat_of_bin high)) =
  match high {
    BinZero ↦
      match low {
        False ↦ Proved;
        True ↦ Proved
      };
    BinOf positive ↦ Refl
  }

theorem bit_sum_00
      (r : Nat) (b : Nat)
    : Equal Nat (add (double_nat r) (double_nat b)) (double_nat (add r b)) =
  sym Nat (double_nat (add r b)) (add (double_nat r) (double_nat b)) (double_sum r b)

theorem bit_sum_01
      (r : Nat) (b : Nat)
    : Equal Nat (add (double_nat r) (Suc (double_nat b))) (Suc (double_nat (add r b))) =
  cong Nat Nat (add (double_nat r) (double_nat b)) (double_nat (add r b)) Suc (bit_sum_00 r b)

theorem bit_sum_10
      (r : Nat) (b : Nat)
    : Equal Nat (add (Suc (double_nat r)) (double_nat b)) (Suc (double_nat (add r b))) =
  trans
    Nat
    (add (Suc (double_nat r)) (double_nat b))
    (Suc (add (double_nat r) (double_nat b)))
    (Suc (double_nat (add r b)))
    ((proof suc_l for add) (double_nat r) (double_nat b))
    (cong
      Nat
      Nat
      (add (double_nat r) (double_nat b))
      (double_nat (add r b))
      Suc
      (bit_sum_00 r b))

theorem bit_sum_11
      (r : Nat) (b : Nat)
    : Equal Nat (add (Suc (double_nat r)) (Suc (double_nat b))) (double_nat (add r (Suc b))) =
  cong
    Nat
    Nat
    (add (Suc (double_nat r)) (double_nat b))
    (Suc (double_nat (add r b)))
    Suc
    (bit_sum_10 r b)

theorem subtract_with_bit
      (rb : Bool)
      (qb : Bool)
      (a : Nat)
      (b : Nat)
      (remainder : BinNat)
      (calculation : Equal Nat (add (bit_value rb (nat_of_bin remainder)) (bit_value qb b)) a)
    : Equal Nat (add (nat_of_bin (bin_put rb remainder)) (bit_value qb b)) a =
  let
    r : Nat = nat_of_bin remainder;
    divisor : Nat = bit_value qb b
  in
    trans
      Nat
      (add (nat_of_bin (bin_put rb remainder)) divisor)
      (add (bit_value rb r) divisor)
      a
      (cong
        Nat
        Nat
        (nat_of_bin (bin_put rb remainder))
        (bit_value rb r)
        (λx. add x divisor)
        (bin_put_value rb remainder))
      calculation

theorem low_bits_bound
      (qa : Bool)
      (na : Bool)
      (q : Nat)
      (n : Nat)
      (ordered : IsTrue (leq_nat (bit_value qa q) (bit_value na n)))
    : IsTrue (nat_order (admits_equal_high True qa na) q n) =
  let
    low_order : Bool = leq_nat (bit_value qa q) (bit_value na n);
    high_order : Bool = nat_order (admits_equal_high True qa na) q n
  in
    trans
      Bool
      high_order
      low_order
      True
      (sym Bool low_order high_order (nat_order_bits True qa na q n))
      ordered

theorem positive_has_one
      (x : Nat)
    : Equal Nat x (Suc (pred_nat x)) → IsTrue (leq_nat (Suc Zero) x) =
  match x {
    Zero ↦ λimpossible. absurd impossible;
    Suc y ↦ λpositive. Proved
  }

theorem one_cannot_contain_bit
      (low : Bool)
      (x : Nat)
      (positive : Equal Nat x (Suc (pred_nat x)))
      (ordered : IsTrue (leq_nat (bit_value low x) (Suc Zero)))
    : Bottom =
  let comparison : Bool =
    leq_nat (bit_value low x) (Suc Zero)
  in
    trans Bool False comparison True (bit_above_one True low x positive) ordered

theorem sub_one_from_even
      (high : Nat) (rem : BinNat) (exact : Equal Nat (add (nat_of_bin rem) (Suc Zero)) high)
    : Equal Nat (add (nat_of_bin (bin_put True rem)) (Suc Zero)) (double_nat high) =
  let
    unscaled : Nat = nat_of_bin rem;
    doubled : Nat = double_nat (add unscaled (Suc Zero))
  in
    trans
      Nat
      (add (nat_of_bin (bin_put True rem)) (Suc Zero))
      doubled
      (double_nat high)
      (cong
        Nat
        Nat
        (nat_of_bin (bin_put True rem))
        (Suc (double_nat unscaled))
        Suc
        (bin_put_value True rem))
      (cong Nat Nat (add unscaled (Suc Zero)) high double_nat exact)

theorem sub_even_even
      (x : Nat) (y : Nat) (rem : BinNat) (exact : Equal Nat (add (nat_of_bin rem) y) x)
    : Equal Nat (add (nat_of_bin (bin_put False rem)) (double_nat y)) (double_nat x) =
  let r : Nat =
    nat_of_bin rem
  in
    subtract_with_bit
      False
      False
      (double_nat x)
      y
      rem
      (trans
        Nat
        (add (double_nat r) (double_nat y))
        (double_nat (add r y))
        (double_nat x)
        (bit_sum_00 r y)
        (cong Nat Nat (add r y) x double_nat exact))

theorem sub_odd_odd
      (x : Nat) (y : Nat) (rem : BinNat) (exact : Equal Nat (add (nat_of_bin rem) y) x)
    : Equal Nat
        (add (nat_of_bin (bin_put False rem)) (Suc (double_nat y)))
        (Suc (double_nat x)) =
  let r : Nat =
    nat_of_bin rem
  in
    subtract_with_bit
      False
      True
      (Suc (double_nat x))
      y
      rem
      (trans
        Nat
        (add (double_nat r) (Suc (double_nat y)))
        (Suc (double_nat (add r y)))
        (Suc (double_nat x))
        (bit_sum_01 r y)
        (cong Nat Nat (add r y) x (λz. Suc (double_nat z)) exact))

theorem sub_odd_even
      (x : Nat) (y : Nat) (rem : BinNat) (exact : Equal Nat (add (nat_of_bin rem) y) x)
    : Equal Nat (add (nat_of_bin (bin_put True rem)) (double_nat y)) (Suc (double_nat x)) =
  let r : Nat =
    nat_of_bin rem
  in
    subtract_with_bit
      True
      False
      (Suc (double_nat x))
      y
      rem
      (trans
        Nat
        (add (Suc (double_nat r)) (double_nat y))
        (Suc (double_nat (add r y)))
        (Suc (double_nat x))
        (bit_sum_10 r y)
        (cong Nat Nat (add r y) x (λz. Suc (double_nat z)) exact))

theorem sub_even_odd
      (x : Nat) (y : Nat) (rem : BinNat) (exact : Equal Nat (add (nat_of_bin rem) (Suc y)) x)
    : Equal Nat (add (nat_of_bin (bin_put True rem)) (Suc (double_nat y))) (double_nat x) =
  let r : Nat =
    nat_of_bin rem
  in
    subtract_with_bit
      True
      True
      (double_nat x)
      y
      rem
      (trans
        Nat
        (add (Suc (double_nat r)) (Suc (double_nat y)))
        (double_nat (add r (Suc y)))
        (double_nat x)
        (bit_sum_11 r y)
        (cong Nat Nat (add r (Suc y)) x double_nat exact))

theorem pos_sub_value
      (a : BinPos) (b : BinNat)
    : IsTrue (leq_nat (nat_of_bin b) (nat_of_pos a))
      → Equal Nat (add (nat_of_bin (pos_sub a b)) (nat_of_bin b)) (nat_of_pos a) =
  match b {
    BinZero ↦ λordered. Refl;
    BinOf q ↦
      match a {
        PosOne ↦
          match q {
            PosOne ↦ λordered. Proved;
            PosBit q_low q_high ↦
              λordered.
                absurd
                  (one_cannot_contain_bit
                    q_low
                    (nat_of_pos q_high)
                    (pos_positive q_high)
                    ordered)
          };
        PosBit a_low a_high ↦
          match q {
            PosOne ↦
              match a_low {
                True ↦ λordered. Refl;
                False ↦
                  λordered.
                    sub_one_from_even
                      (nat_of_pos a_high)
                      (pos_sub a_high (BinOf PosOne))
                      (pos_sub_value
                        a_high
                        (BinOf PosOne)
                        (positive_has_one (nat_of_pos a_high) (pos_positive a_high)))
              };
            PosBit q_low q_high ↦
              let
                x : Nat = nat_of_pos a_high;
                y : Nat = nat_of_pos q_high;
                right : BinNat = BinOf q_high;
                rem : BinNat = pos_sub a_high right
              in
                match a_low {
                  False ↦
                    match q_low {
                      False ↦
                        λordered.
                          sub_even_even
                            x
                            y
                            rem
                            (pos_sub_value
                              a_high
                              right
                              (low_bits_bound False False y x ordered));
                      True ↦
                        λordered.
                          let
                            successor : BinPos = pos_succ q_high;
                            next_y : Nat = nat_of_pos successor;
                            r : BinNat = pos_sub a_high (BinOf successor);
                            r_nat : Nat = nat_of_bin r;
                            next_eq : Equal Nat next_y (Suc y) = pos_succ_value q_high;
                            fits : IsTrue (leq_nat (Suc y) x) =
                              (proof to_leq_suc for lt_nat)
                                y
                                x
                                (low_bits_bound True False y x ordered);
                            high_fits : IsTrue (leq_nat next_y x) =
                              trans
                                Bool
                                (leq_nat next_y x)
                                (leq_nat (Suc y) x)
                                True
                                (cong Nat Bool next_y (Suc y) (λv. leq_nat v x) next_eq)
                                fits
                          in
                            sub_even_odd
                              x
                              y
                              r
                              (trans
                                Nat
                                (add r_nat (Suc y))
                                (add r_nat next_y)
                                x
                                (cong
                                  Nat
                                  Nat
                                  (Suc y)
                                  next_y
                                  (add r_nat)
                                  (sym Nat next_y (Suc y) next_eq))
                                (pos_sub_value a_high (BinOf successor) high_fits))
                    };
                  True ↦
                    match q_low {
                      False ↦
                        λordered.
                          sub_odd_even
                            x
                            y
                            rem
                            (pos_sub_value
                              a_high
                              right
                              (low_bits_bound False True y x ordered));
                      True ↦
                        λordered.
                          sub_odd_odd
                            x
                            y
                            rem
                            (pos_sub_value a_high right (low_bits_bound True True y x ordered))
                    }
                }
          }
      }
  }

pub proof value for bin_sub
      (a : BinNat) (b : BinNat)
    : IsTrue (leq_nat (nat_of_bin b) (nat_of_bin a))
      → Equal Nat (add (nat_of_bin (bin_sub a b)) (nat_of_bin b)) (nat_of_bin a) =
  match a {
    BinZero ↦
      match b {
        BinZero ↦ λfits. Proved;
        BinOf p ↦
          λfits.
            absurd
              (trans
                Bool
                False
                (leq_nat (nat_of_pos p) Zero)
                True
                (positive_not_leq_zero (nat_of_pos p) (pos_positive p))
                fits)
      };
    BinOf p ↦ pos_sub_value p b
  }

fn quotient (parts : (q : BinNat) × BinNat) : BinNat = parts.1

fn remainder (parts : (q : BinNat) × BinNat) : BinNat = parts.2

fn internal_split (n : Nat) (d : Nat) (parts : (q : BinNat) × BinNat) : Omega =
  (balance : Equal
    Nat
    (add (mul d (nat_of_bin (quotient parts))) (nat_of_bin (remainder parts)))
    n)
    × IsTrue (lt_nat (nat_of_bin (remainder parts)) d)

theorem sum_with_low
      (low : Bool) (p : Nat) (r : Nat)
    : Equal Nat (add (double_nat p) (bit_value low r)) (bit_value low (add p r)) =
  match low {
    False ↦ bit_sum_00 p r;
    True ↦ bit_sum_01 p r
  }

theorem digit_shift_balance
      (low : Bool) (d : Nat) (q : Nat) (r : Nat)
    : Equal Nat
        (add (mul d (double_nat q)) (bit_value low r))
        (bit_value low (add (mul d q) r)) =
  let
    product : Nat = mul d q;
    doubled_product : Nat = double_nat product;
    scaled_product : Nat = mul d (double_nat q);
    low_r : Nat = bit_value low r
  in
    trans
      Nat
      (add scaled_product low_r)
      (add doubled_product low_r)
      (bit_value low (add product r))
      (cong
        Nat
        Nat
        scaled_product
        doubled_product
        (λx. add x low_r)
        (sym Nat doubled_product scaled_product (double_product d q)))
      (sum_with_low low product r)

theorem append_division_digit
      (low : Bool)
      (n : Nat)
      (d : Nat)
      (q : BinNat)
      (r : BinNat)
      (balance : Equal Nat (add (mul d (nat_of_bin q)) (nat_of_bin r)) n)
    : Equal Nat
        (add (mul d (double_nat (nat_of_bin q))) (nat_of_bin (bin_put low r)))
        (bit_value low n) =
  let
    scaled : Nat = mul d (double_nat (nat_of_bin q));
    r_nat : Nat = nat_of_bin r;
    prefix : Nat = add (mul d (nat_of_bin q)) r_nat;
    candidate : Nat = nat_of_bin (bin_put low r);
    candidate_val : Nat = bit_value low r_nat
  in
    trans
      Nat
      (add scaled candidate)
      (add scaled candidate_val)
      (bit_value low n)
      (cong Nat Nat candidate candidate_val (add scaled) (bin_put_value low r))
      (trans
        Nat
        (add scaled candidate_val)
        (bit_value low prefix)
        (bit_value low n)
        (digit_shift_balance low d (nat_of_bin q) r_nat)
        (cong Nat Nat prefix n (bit_value low) balance))

theorem bit_below_double_equiv
      (low : Bool) (r : Nat) (d : Nat)
    : Equal Bool (lt_nat (bit_value low r) (double_nat d)) (lt_nat r d) =
  match low {
    False ↦ lt_low_00 r d;
    True ↦ lt_low_10 r d
  }

theorem bit_below_double
      (low : Bool) (r : Nat) (d : Nat) (below : IsTrue (lt_nat r d))
    : IsTrue (lt_nat (bit_value low r) (double_nat d)) =
  trans
    Bool
    (lt_nat (bit_value low r) (double_nat d))
    (lt_nat r d)
    True
    (bit_below_double_equiv low r d)
    below

theorem candidate_bound
      (low : Bool) (r : BinNat) (d : Nat) (below : IsTrue (lt_nat (nat_of_bin r) d))
    : IsTrue (lt_nat (nat_of_bin (bin_put low r)) (double_nat d)) =
  let
    candidate : Nat = nat_of_bin (bin_put low r);
    scaled : Nat = bit_value low (nat_of_bin r);
    end : Nat = double_nat d
  in
    trans
      Bool
      (lt_nat candidate end)
      (lt_nat scaled end)
      True
      (cong Nat Bool candidate scaled (λv. lt_nat v end) (bin_put_value low r))
      (bit_below_double low (nat_of_bin r) d below)

theorem false_leq_reverse_lt
      (d : Nat) (c : Nat)
    : Equal Bool (leq_nat d c) False → IsTrue (lt_nat c d) =
  match d {
    Zero ↦ λcontradiction. absurd contradiction;
    Suc d0 ↦
      match c {
        Zero ↦ λnot_enough. Proved;
        Suc c0 ↦ false_leq_reverse_lt d0 c0
      }
  }

theorem remainder_below_divisor
      (r : Nat)
      (d : Nat)
      (c : Nat)
      (residual : Equal Nat (add r d) c)
      (candidate_small : IsTrue (lt_nat c (double_nat d)))
    : IsTrue (lt_nat r d) =
  let
    with_d : Bool = lt_nat (add r d) (add d d);
    less : Bool = lt_nat c (double_nat d)
  in
    trans
      Bool
      (lt_nat r d)
      with_d
      True
      (sym Bool with_d (lt_nat r d) ((proof add_cancel_r for lt_nat) r d d))
      (trans
        Bool
        with_d
        less
        True
        (trans
          Bool
          with_d
          (lt_nat c (add d d))
          less
          (cong Nat Bool (add r d) c (λx. lt_nat x (add d d)) residual)
          (cong
            Nat
            Bool
            (add d d)
            (double_nat d)
            (lt_nat c)
            (sym Nat (double_nat d) (add d d) (double_eq_add d))))
        candidate_small)

theorem balance_after_subtract
      (q : Nat) (r : Nat) (d : Nat) (c : Nat) (residual : Equal Nat (add r d) c)
    : Equal Nat (add (mul d (Suc q)) r) (add (mul d q) c) =
  let product : Nat =
    mul d q
  in
    trans
      Nat
      (add (add product d) r)
      (add product (add d r))
      (add product c)
      (sym
        Nat
        (add product (add d r))
        (add (add product d) r)
        ((proof assoc for add) product d r))
      (cong
        Nat
        Nat
        (add d r)
        c
        (add product)
        (trans Nat (add d r) (add r d) c ((proof comm for add) d r) residual))

theorem positive_zero_lt (d : Nat) : Equal Nat d (Suc (pred_nat d)) → IsTrue (lt_nat Zero d) =
  match d {
    Zero ↦ λimpossible. absurd impossible;
    Suc rest ↦ λpositive. Proved
  }

theorem comparison_reflects
      (a : BinNat) (b : BinNat) (test : Bool) (measured : Equal Bool (bin_leq a b) test)
    : Equal Bool (leq_nat (nat_of_bin a) (nat_of_bin b)) test =
  let
    binary : Bool = bin_leq a b;
    unary : Bool = leq_nat (nat_of_bin a) (nat_of_bin b)
  in
    trans
      Bool
      unary
      binary
      test
      (sym Bool binary unary ((proof value for bin_leq) a b))
      measured

theorem quotient_shift
      (next : Bool)
      (d : Nat)
      (q : BinNat)
      (r : Nat)
      (n : Nat)
      (balance : Equal Nat (add (mul d (bit_value next (nat_of_bin q))) r) n)
    : Equal Nat (add (mul d (nat_of_bin (bin_put next q))) r) n =
  let
    binary_value : Nat = nat_of_bin (bin_put next q);
    shifted_value : Nat = bit_value next (nat_of_bin q)
  in
    trans
      Nat
      (add (mul d binary_value) r)
      (add (mul d shifted_value) r)
      n
      (cong Nat Nat binary_value shifted_value (λv. add (mul d v) r) (bin_put_value next q))
      balance

theorem digit_step_correct
      (d : BinNat)
      (q : BinNat)
      (candidate : BinNat)
      (n : Nat)
      (balance : Equal
        Nat
        (add (mul (nat_of_bin d) (double_nat (nat_of_bin q))) (nat_of_bin candidate))
        n)
      (guard : IsTrue (lt_nat (nat_of_bin candidate) (double_nat (nat_of_bin d))))
      (test : Bool)
    : Equal Bool (bin_leq d candidate) test
      → internal_split n (nat_of_bin d) (select_division_digit d q candidate test) =
  let
    divisor : Nat = nat_of_bin d;
    c : Nat = nat_of_bin candidate;
    twice_q : Nat = double_nat (nat_of_bin q)
  in
    match test {
      False ↦
        λmeasured.
          (quotient_shift False divisor q c n balance,
            false_leq_reverse_lt divisor c (comparison_reflects d candidate False measured));
      True ↦
        λmeasured.
          let
            rem : BinNat = bin_sub candidate d;
            r : Nat = nat_of_bin rem;
            exact : Equal Nat (add r divisor) c =
              (proof value for bin_sub)
                candidate
                d
                (comparison_reflects d candidate True measured);
            local : Equal Nat (add (mul divisor (Suc twice_q)) r) n =
              trans
                Nat
                (add (mul divisor (Suc twice_q)) r)
                (add (mul divisor twice_q) c)
                n
                (balance_after_subtract twice_q r divisor c exact)
                balance
          in
            (quotient_shift True divisor q r n local,
              remainder_below_divisor r divisor c exact guard)
    }

theorem div_extend
      (low : Bool)
      (n : Nat)
      (d : BinNat)
      (prior : (q : BinNat) × BinNat)
      (invariant : internal_split n (nat_of_bin d) prior)
    : internal_split
        (bit_value low n)
        (nat_of_bin d)
        (division_step d (quotient prior) (bin_put low (remainder prior))) =
  let
    divisor : Nat = nat_of_bin d;
    q : BinNat = quotient prior;
    r : BinNat = remainder prior;
    candidate : BinNat = bin_put low r
  in
    digit_step_correct
      d
      q
      candidate
      (bit_value low n)
      (append_division_digit low n divisor q r invariant.1)
      (candidate_bound low r divisor invariant.2)
      (bin_leq d candidate)
      Refl

const zero_split : (q : BinNat) × BinNat = (BinZero, BinZero)

theorem zero_division (d : BinPos) : internal_split Zero (nat_of_pos d) zero_split =
  (Proved, positive_zero_lt (nat_of_pos d) (pos_positive d))

theorem positive_division
      (n : BinPos) (d : BinPos)
    : internal_split (nat_of_pos n) (nat_of_pos d) (pos_divmod n (BinOf d)) =
  match n {
    PosOne ↦ div_extend True Zero (BinOf d) zero_split (zero_division d);
    PosBit low high ↦
      div_extend
        low
        (nat_of_pos high)
        (BinOf d)
        (pos_divmod high (BinOf d))
        (positive_division high d)
  }

fn division_facts (n : BinNat) (d : BinPos) (parts : (q : BinNat) × BinNat) : Omega =
  (balance : Equal
    Nat
    (nat_of_bin n)
    (add (mul (nat_of_bin (quotient parts)) (nat_of_pos d)) (nat_of_bin (remainder parts))))
    × IsTrue (lt_nat (nat_of_bin (remainder parts)) (nat_of_pos d))

theorem reflect_division
      (n : BinNat)
      (d : BinPos)
      (parts : (q : BinNat) × BinNat)
      (invariant : internal_split (nat_of_bin n) (nat_of_pos d) parts)
    : division_facts n d parts =
  let
    v : Nat = nat_of_bin n;
    a : Nat = nat_of_pos d;
    q : Nat = nat_of_bin (quotient parts);
    r : Nat = nat_of_bin (remainder parts)
  in
    (trans
      Nat
      v
      (add (mul a q) r)
      (add (mul q a) r)
      (sym Nat (add (mul a q) r) v invariant.1)
      (cong Nat Nat (mul a q) (mul q a) (λb.add b r) ((proof comm for mul) a q)),
      invariant.2)

pub proof value for bin_divmod (n : BinNat) (d : BinPos) : division_facts n d (bin_divmod n d) =
  match n {
    BinZero ↦ reflect_division BinZero d zero_split (zero_division d);
    BinOf p ↦ reflect_division (BinOf p) d (pos_divmod p (BinOf d)) (positive_division p d)
  }
```

## Design notes

The digit comparison uses the existing `UInt8` to `Int` operation and
recognizes the ASCII digit codes with `eq_int`. That finite classifier is
shared by the binary fold and its natural specification. The folded value
is not converted to `Int` or `Nat` to classify the next digit.

The comparison proof distinguishes agreement on the higher bits from the
strict case selected by different lower bits. The same facts about doubled
naturals support the width bounds and the subtraction borrow guard.

## References

- [Binary natural numbers](../../../../spec/50-stdlib/90-binary-naturals.md)
  — Ken §90; normative carrier, operation contracts, and law list.
- [Binary number](https://en.wikipedia.org/wiki/Binary_number) — a general
  introduction to positional binary representation and carries.
- [The Art of Computer Programming][taocp] — Donald E. Knuth, volume 2,
  §4.3; background on multiple-precision arithmetic.

[taocp]: https://www-cs-faculty.stanford.edu/~knuth/taocp.html

## Trust & derivation

The carrier and its operations are ordinary Ken data and functions. The
proofs use `Core.Logic.Transport` and the existing `Nat` arithmetic and
order facts. The digit observation and the conversions from and to `Int` use
existing `UInt8` and `Int` primitives. There is no new primitive, kernel rule,
class, or axiom.
`Data.Text.HumanSize` uses the binary operations for size scaling.
