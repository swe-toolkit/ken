# Dimension-safe natural matrices

Natural vectors and row-major matrices carry dimensions in their `Vec` types;
all arithmetic is exact, and seventy-seven algebraic laws have checked proofs.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

An indexed vector makes shape mismatch a type error rather than a truncated
computation. A matrix is a vector of rows whose common column length is also
indexed. Products consequently accept only matching inner dimensions while
zero-row and zero-column matrices use the same operations as nonempty ones.

## 2. Definition

The canonical operations follow their contract: componentwise addition,
scaling, the zero vector and dot product, followed by matrix-vector
multiplication, transpose, matrix product and diagonal identity. Row-wise
matrix addition follows those operations and laws. Vector and matrix sum
laws cover commutativity, associativity and left and right cancellation. The
zero-sum laws show that each summand of a zero vector or matrix sum is itself zero.
The vector laws also cover four scaling identities, successor-scale
cancellation, four zero-vector unit laws and three
zero-annihilation laws, followed by the zero matrix,
its two unit laws for matrix addition and its action on every vector.
Three further laws establish that the zero matrix absorbs products on
both sides and that its transpose is zero. A zero self-dot conversely
identifies the vector as zero, using Nat Arithmetic's zero-sum inversion
laws and a private squared-head step. Without any premise, the squared dot
product is bounded by the product of the two self-dots. The trace analogue
bounds the squared cross trace by the product of the two self traces for
matrices of the same shape. `matrix_scale` maps vector scaling over rows.
Nine laws describe how it interacts with matrix
addition, factor arithmetic, the zero matrix, transpose and multiplication.
A tenth cancels successor scaling. `trace` sums the diagonal of a square
matrix by recursion on its dimension, adding the corner entry to the trace of
the trailing minor. Its five checked laws
make it additive over `matrix_add`, homogeneous under `matrix_scale`,
invariant under `transpose`, equal to the dimension on `identity` and zero
on `matrix_zero`. A sixth law exchanges factors of a product under the
trace, including rectangular factors. A seventh law moves the transpose
across the trace pairing of two matrices of the same shape. The self-dot
of a vector sum expands into two self-dots and twice the cross dot. The
named private stages build columns and row products; no second matrix
carrier or numeric primitive is needed.

```ken
import Data.Vector.Vector (Vec, VNil, VCons, map, zip_with, vec_zero_vnil)

import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic
  (add, add_cancel_r, mul, mul_add_distrib_l, mul_add_distrib_r)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Numeric.Nat.Order (leq_nat_add_mono)

pub fn vector_add (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) : Vec Nat n =
  zip_with Nat Nat Nat n add xs ys

pub fn vector_scale (n : Nat) (factor : Nat) (xs : Vec Nat n) : Vec Nat n =
  map Nat Nat n (mul factor) xs

pub fn vector_zero (n : Nat) : Vec Nat n = repeat Nat n Zero

pub fn dot (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) : Nat =
  match xs {
    VNil ↦ Zero;
    VCons k x tail_xs ↦
      match ys {
        VCons _ y tail_ys ↦ add (mul x y) (dot k tail_xs tail_ys)
      }
  }

pub fn matrix_vector
      (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m) (vector : Vec Nat n)
    : Vec Nat m =
  map (Vec Nat n) Nat m (λrow. dot n row vector) rows

pub fn transpose (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m) : Vec (Vec Nat m) n =
  match rows {
    VNil ↦ repeat (Vec Nat Zero) n (VNil Nat);
    VCons k row tail_rows ↦
      zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row (transpose k n tail_rows)
  }

pub fn matrix_product
      (m : Nat) (n : Nat) (p : Nat) (left : Vec (Vec Nat n) m) (right : Vec (Vec Nat p) n)
    : Vec (Vec Nat p) m =
  map (Vec Nat n) (Vec Nat p) m (row_product n p right) left

pub fn identity (n : Nat) : Vec (Vec Nat n) n =
  match n {
    Zero ↦ VNil (Vec Nat Zero);
    Suc k ↦
      VCons
        (Vec Nat (Suc k))
        k
        (VCons Nat k (Suc Zero) (repeat Nat k Zero))
        (map (Vec Nat k) (Vec Nat (Suc k)) k (prepend_zero k) (identity k))
  }

pub theorem dot_comm
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat (dot n xs ys) (dot n ys xs) =
  match xs {
    VNil ↦
      J
        (λys2 _. Equal Nat (dot Zero (VNil Nat) ys2) (dot Zero ys2 (VNil Nat)))
        Proved
        (vec_zero_vnil Nat ys);
    VCons k x tail_xs ↦
      match ys {
        VCons _ y tail_ys ↦
          trans
            Nat
            (add (mul x y) (dot k tail_xs tail_ys))
            (add (mul y x) (dot k tail_xs tail_ys))
            (add (mul y x) (dot k tail_ys tail_xs))
            (cong
              Nat
              Nat
              (mul x y)
              (mul y x)
              (λv. add v (dot k tail_xs tail_ys))
              ((proof comm for mul) x y))
            (cong
              Nat
              Nat
              (dot k tail_xs tail_ys)
              (dot k tail_ys tail_xs)
              (add (mul y x))
              (dot_comm k tail_xs tail_ys))
      }
  }

pub theorem dot_distrib
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n)
    : Equal Nat (dot n (vector_add n xs ys) zs) (add (dot n xs zs) (dot n ys zs)) =
  match xs {
    VNil ↦
      J (λys2 _. Equal Nat Zero (add Zero (dot Zero ys2 zs))) Proved (vec_zero_vnil Nat ys);
    VCons k x tail_xs ↦
      match ys {
        VCons _ y tail_ys ↦
          match zs {
            VCons _ z tail_zs ↦
              let
                left_factor = mul x z;
                right_factor = mul y z;
                left_tail_dot = dot k tail_xs tail_zs;
                right_tail_dot = dot k tail_ys tail_zs;
                combined_tail_dot = dot k (vector_add k tail_xs tail_ys) tail_zs
              in
                trans
                  Nat
                  (add (mul (add x y) z) combined_tail_dot)
                  (add (add left_factor right_factor) combined_tail_dot)
                  (add (add left_factor left_tail_dot) (add right_factor right_tail_dot))
                  (cong
                    Nat
                    Nat
                    (mul (add x y) z)
                    (add left_factor right_factor)
                    (λv. add v combined_tail_dot)
                    (mul_add_distrib_l x y z))
                  (trans
                    Nat
                    (add (add left_factor right_factor) combined_tail_dot)
                    (add (add left_factor right_factor) (add left_tail_dot right_tail_dot))
                    (add (add left_factor left_tail_dot) (add right_factor right_tail_dot))
                    (cong
                      Nat
                      Nat
                      combined_tail_dot
                      (add left_tail_dot right_tail_dot)
                      (add (add left_factor right_factor))
                      (dot_distrib k tail_xs tail_ys tail_zs))
                    (add_shuffle left_factor right_factor left_tail_dot right_tail_dot))
          }
      }
  }

pub theorem dot_scale
      (n : Nat) (x : Nat) (u : Vec Nat n) (c : Vec Nat n)
    : Equal Nat (dot n (vector_scale n x u) c) (mul x (dot n u c)) =
  match u {
    VNil ↦ Proved;
    VCons k y tail_u ↦
      match c {
        VCons _ z tail_c ↦
          let
            tail_dot = dot k tail_u tail_c;
            scaled_tail_dot = dot k (vector_scale k x tail_u) tail_c
          in
            trans
              Nat
              (add (mul (mul x y) z) scaled_tail_dot)
              (add (mul x (mul y z)) scaled_tail_dot)
              (mul x (add (mul y z) tail_dot))
              (cong
                Nat
                Nat
                (mul (mul x y) z)
                (mul x (mul y z))
                (λv. add v scaled_tail_dot)
                (sym Nat (mul x (mul y z)) (mul (mul x y) z) ((proof assoc for mul) x y z)))
              (trans
                Nat
                (add (mul x (mul y z)) scaled_tail_dot)
                (add (mul x (mul y z)) (mul x tail_dot))
                (mul x (add (mul y z) tail_dot))
                (cong
                  Nat
                  Nat
                  scaled_tail_dot
                  (mul x tail_dot)
                  (add (mul x (mul y z)))
                  (dot_scale k x tail_u tail_c))
                (sym
                  Nat
                  (mul x (add (mul y z) tail_dot))
                  (add (mul x (mul y z)) (mul x tail_dot))
                  (mul_add_distrib_r x (mul y z) tail_dot)))
      }
  }

pub theorem dot_distrib_right
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n)
    : Equal Nat (dot n xs (vector_add n ys zs)) (add (dot n xs ys) (dot n xs zs)) =
  trans
    Nat
    (dot n xs (vector_add n ys zs))
    (dot n (vector_add n ys zs) xs)
    (add (dot n xs ys) (dot n xs zs))
    (dot_comm n xs (vector_add n ys zs))
    (trans
      Nat
      (dot n (vector_add n ys zs) xs)
      (add (dot n ys xs) (dot n zs xs))
      (add (dot n xs ys) (dot n xs zs))
      (dot_distrib n ys zs xs)
      (trans
        Nat
        (add (dot n ys xs) (dot n zs xs))
        (add (dot n xs ys) (dot n zs xs))
        (add (dot n xs ys) (dot n xs zs))
        (cong Nat Nat (dot n ys xs) (dot n xs ys) (λv. add v (dot n zs xs)) (dot_comm n ys xs))
        (cong Nat Nat (dot n zs xs) (dot n xs zs) (add (dot n xs ys)) (dot_comm n zs xs))))

pub theorem dot_scale_right
      (n : Nat) (factor : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat (dot n xs (vector_scale n factor ys)) (mul factor (dot n xs ys)) =
  trans
    Nat
    (dot n xs (vector_scale n factor ys))
    (dot n (vector_scale n factor ys) xs)
    (mul factor (dot n xs ys))
    (dot_comm n xs (vector_scale n factor ys))
    (trans
      Nat
      (dot n (vector_scale n factor ys) xs)
      (mul factor (dot n ys xs))
      (mul factor (dot n xs ys))
      (dot_scale n factor ys xs)
      (cong Nat Nat (dot n ys xs) (dot n xs ys) (mul factor) (dot_comm n ys xs)))

pub theorem transpose_invol
      (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (transpose n m (transpose m n rows)) rows =
  match rows {
    VNil ↦ transpose_zero_repeat n;
    VCons k row rest ↦
      trans
        (Vec (Vec Nat n) (Suc k))
        (transpose n (Suc k) (transpose (Suc k) n (VCons (Vec Nat n) k row rest)))
        (VCons (Vec Nat n) k row (transpose n k (transpose k n rest)))
        (VCons (Vec Nat n) k row rest)
        (transpose_zip_cons k n row (transpose k n rest))
        (cong
          (Vec (Vec Nat n) k)
          (Vec (Vec Nat n) (Suc k))
          (transpose n k (transpose k n rest))
          rest
          (VCons (Vec Nat n) k row)
          (transpose_invol k n rest))
  }

pub theorem vector_identity
      (n : Nat) (v : Vec Nat n)
    : Equal (Vec Nat n) (matrix_vector n n (identity n) v) v =
  match v {
    VNil ↦ Proved;
    VCons k x tail ↦
      let
        head = dot (Suc k) (VCons Nat k (Suc Zero) (repeat Nat k Zero)) (VCons Nat k x tail);
        rest_rows = map (Vec Nat k) (Vec Nat (Suc k)) k (prepend_zero k) (identity k);
        old_tail = matrix_vector k (Suc k) rest_rows (VCons Nat k x tail);
        new_tail = matrix_vector k k (identity k) tail
      in
        trans
          (Vec Nat (Suc k))
          (VCons Nat k head old_tail)
          (VCons Nat k x new_tail)
          (VCons Nat k x tail)
          (trans
            (Vec Nat (Suc k))
            (VCons Nat k head old_tail)
            (VCons Nat k x old_tail)
            (VCons Nat k x new_tail)
            (cong
              Nat
              (Vec Nat (Suc k))
              head
              x
              (λv2. VCons Nat k v2 old_tail)
              (dot_one_head k x tail))
            (cong
              (Vec Nat k)
              (Vec Nat (Suc k))
              old_tail
              new_tail
              (VCons Nat k x)
              (matrix_vector_zero_prefix k k (identity k) x tail)))
          (cong
            (Vec Nat k)
            (Vec Nat (Suc k))
            new_tail
            tail
            (VCons Nat k x)
            (vector_identity k tail))
  }

pub theorem matrix_identity_right
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_product m n n a (identity n)) a =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = row_product n n (identity n) row;
        old_tail = matrix_product k n n rest (identity n)
      in
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k old_head old_tail)
          (VCons (Vec Nat n) k row old_tail)
          (VCons (Vec Nat n) k row rest)
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            old_head
            row
            (λv. VCons (Vec Nat n) k v old_tail)
            (row_right_identity n row))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            old_tail
            rest
            (VCons (Vec Nat n) k row)
            (matrix_identity_right k n rest))
  }

pub theorem matrix_identity_left
      (m : Nat) (n : Nat) (a : Vec (Vec Nat m) n)
    : Equal (Vec (Vec Nat m) n) (matrix_product n n m (identity n) a) a =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        whole = VCons (Vec Nat m) k row rest;
        old_head = row_product (Suc k) m whole (VCons Nat k (Suc Zero) (repeat Nat k Zero));
        old_tail =
          map
            (Vec Nat (Suc k))
            (Vec Nat m)
            k
            (row_product (Suc k) m whole)
            (map (Vec Nat k) (Vec Nat (Suc k)) k (prepend_zero k) (identity k));
        mid_tail = matrix_product k k m (identity k) rest
      in
        trans
          (Vec (Vec Nat m) (Suc k))
          (VCons (Vec Nat m) k old_head old_tail)
          (VCons (Vec Nat m) k row old_tail)
          (VCons (Vec Nat m) k row rest)
          (cong
            (Vec Nat m)
            (Vec (Vec Nat m) (Suc k))
            old_head
            row
            (λv. VCons (Vec Nat m) k v old_tail)
            (left_head k m row (transpose k m rest)))
          (cong
            (Vec (Vec Nat m) k)
            (Vec (Vec Nat m) (Suc k))
            old_tail
            rest
            (VCons (Vec Nat m) k row)
            (trans
              (Vec (Vec Nat m) k)
              old_tail
              mid_tail
              rest
              (left_tail_rows k m row rest k (identity k))
              (matrix_identity_left m k rest)))
  }

pub theorem matrix_product_assoc
      (m : Nat)
      (n : Nat)
      (p : Nat)
      (q : Nat)
      (a : Vec (Vec Nat n) m)
      (b : Vec (Vec Nat p) n)
      (c : Vec (Vec Nat q) p)
    : Equal
        (Vec (Vec Nat q) m)
        (matrix_product m p q (matrix_product m n p a b) c)
        (matrix_product m n q a (matrix_product n p q b c)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        bc = matrix_product n p q b c;
        old_head = row_product p q c (row_product n p b row);
        new_head = row_product n q bc row;
        old_tail = matrix_product k p q (matrix_product k n p rest b) c;
        new_tail = matrix_product k n q rest bc
      in
        trans
          (Vec (Vec Nat q) (Suc k))
          (VCons (Vec Nat q) k old_head old_tail)
          (VCons (Vec Nat q) k new_head old_tail)
          (VCons (Vec Nat q) k new_head new_tail)
          (cong
            (Vec Nat q)
            (Vec (Vec Nat q) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat q) k v old_tail)
            (row_product_assoc n p q row b c))
          (cong
            (Vec (Vec Nat q) k)
            (Vec (Vec Nat q) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat q) k new_head)
            (matrix_product_assoc k n p q rest b c))
  }

pub theorem matrix_vector_product
      (m : Nat)
      (n : Nat)
      (p : Nat)
      (a : Vec (Vec Nat n) m)
      (b : Vec (Vec Nat p) n)
      (x : Vec Nat p)
    : Equal
        (Vec Nat m)
        (matrix_vector m p (matrix_product m n p a b) x)
        (matrix_vector m n a (matrix_vector n p b x)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = dot p (row_product n p b row) x;
        new_head = dot n row (matrix_vector n p b x);
        old_tail = matrix_vector k p (matrix_product k n p rest b) x;
        new_tail = matrix_vector k n rest (matrix_vector n p b x)
      in
        trans
          (Vec Nat (Suc k))
          (VCons Nat k old_head old_tail)
          (VCons Nat k new_head old_tail)
          (VCons Nat k new_head new_tail)
          (cong
            Nat
            (Vec Nat (Suc k))
            old_head
            new_head
            (λv. VCons Nat k v old_tail)
            (dot_row_product n p row b x))
          (cong
            (Vec Nat k)
            (Vec Nat (Suc k))
            old_tail
            new_tail
            (VCons Nat k new_head)
            (matrix_vector_product k n p rest b x))
  }

pub theorem transpose_product
      (m : Nat) (n : Nat) (p : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n)
    : Equal
        (Vec (Vec Nat m) p)
        (transpose m p (matrix_product m n p a b))
        (matrix_product p n m (transpose n p b) (transpose m n a)) =
  match a {
    VNil ↦
      zero_width_repeat
        p
        (matrix_product p n Zero (transpose n p b) (transpose Zero n (VNil (Vec Nat n))));
    VCons k arow rest ↦
      let
        bt = transpose n p b;
        at_rest = transpose k n rest;
        head = row_product n p b arow;
        ih_lhs = transpose k p (matrix_product k n p rest b);
        ih_rhs = matrix_product p n k bt at_rest
      in
        trans
          (Vec (Vec Nat (Suc k)) p)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) p (prepend k) head ih_lhs)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) p (prepend k) head ih_rhs)
          (matrix_product p n (Suc k) bt (transpose (Suc k) n (VCons (Vec Nat n) k arow rest)))
          (cong
            (Vec (Vec Nat k) p)
            (Vec (Vec Nat (Suc k)) p)
            ih_lhs
            ih_rhs
            (λt. zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) p (prepend k) head t)
            (transpose_product k n p rest b))
          (zip_prepend_map k n p arow at_rest bt)
  }

pub fn matrix_add
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Vec (Vec Nat n) m =
  zip_with (Vec Nat n) (Vec Nat n) (Vec Nat n) m (vector_add n) a b

pub fn matrix_zero (m : Nat) (n : Nat) : Vec (Vec Nat n) m =
  repeat (Vec Nat n) m (vector_zero n)

pub fn matrix_scale
      (m : Nat) (n : Nat) (factor : Nat) (rows : Vec (Vec Nat n) m)
    : Vec (Vec Nat n) m =
  map (Vec Nat n) (Vec Nat n) m (vector_scale n factor) rows

pub fn trace (n : Nat) : Vec (Vec Nat n) n → Nat =
  match n {
    Zero ↦ λrows. Zero;
    Suc k ↦
      λrows.
        match rows {
          VCons _ row rest ↦ add (trace k (drop_column k k rest)) (row_head k row)
        }
  }

pub theorem matrix_product_distrib_left
      (m : Nat)
      (n : Nat)
      (p : Nat)
      (a : Vec (Vec Nat n) m)
      (b : Vec (Vec Nat p) n)
      (c : Vec (Vec Nat p) n)
    : Equal
        (Vec (Vec Nat p) m)
        (matrix_product m n p a (matrix_add n p b c))
        (matrix_add m p (matrix_product m n p a b) (matrix_product m n p a c)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = row_product n p (matrix_add n p b c) row;
        new_head = vector_add p (row_product n p b row) (row_product n p c row);
        old_tail = matrix_product k n p rest (matrix_add n p b c);
        new_tail = matrix_add k p (matrix_product k n p rest b) (matrix_product k n p rest c)
      in
        trans
          (Vec (Vec Nat p) (Suc k))
          (VCons (Vec Nat p) k old_head old_tail)
          (VCons (Vec Nat p) k new_head old_tail)
          (VCons (Vec Nat p) k new_head new_tail)
          (cong
            (Vec Nat p)
            (Vec (Vec Nat p) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat p) k v old_tail)
            (row_product_add n p row b c))
          (cong
            (Vec (Vec Nat p) k)
            (Vec (Vec Nat p) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat p) k new_head)
            (matrix_product_distrib_left k n p rest b c))
  }

pub theorem matrix_product_distrib_right
      (m : Nat)
      (n : Nat)
      (p : Nat)
      (a : Vec (Vec Nat n) m)
      (b : Vec (Vec Nat n) m)
      (c : Vec (Vec Nat p) n)
    : Equal
        (Vec (Vec Nat p) m)
        (matrix_product m n p (matrix_add m n a b) c)
        (matrix_add m p (matrix_product m n p a c) (matrix_product m n p b c)) =
  match a {
    VNil ↦ Proved;
    VCons k arow arest ↦
      match b {
        VCons _ brow brest ↦
          let
            old_head = row_product n p c (vector_add n arow brow);
            new_head = vector_add p (row_product n p c arow) (row_product n p c brow);
            old_tail = matrix_product k n p (matrix_add k n arest brest) c;
            new_tail =
              matrix_add k p (matrix_product k n p arest c) (matrix_product k n p brest c)
          in
            trans
              (Vec (Vec Nat p) (Suc k))
              (VCons (Vec Nat p) k old_head old_tail)
              (VCons (Vec Nat p) k new_head old_tail)
              (VCons (Vec Nat p) k new_head new_tail)
              (cong
                (Vec Nat p)
                (Vec (Vec Nat p) (Suc k))
                old_head
                new_head
                (λv. VCons (Vec Nat p) k v old_tail)
                (columns_add n p arow brow (transpose n p c)))
              (cong
                (Vec (Vec Nat p) k)
                (Vec (Vec Nat p) (Suc k))
                old_tail
                new_tail
                (VCons (Vec Nat p) k new_head)
                (matrix_product_distrib_right k n p arest brest c))
      }
  }

pub theorem matrix_vector_distrib
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector m n (matrix_add m n a b) x)
        (vector_add m (matrix_vector m n a x) (matrix_vector m n b x)) =
  match a {
    VNil ↦ Proved;
    VCons k arow arest ↦
      match b {
        VCons _ brow brest ↦
          let
            old_head = dot n (vector_add n arow brow) x;
            new_head = add (dot n arow x) (dot n brow x);
            old_tail = matrix_vector k n (matrix_add k n arest brest) x;
            new_tail = vector_add k (matrix_vector k n arest x) (matrix_vector k n brest x)
          in
            trans
              (Vec Nat (Suc k))
              (VCons Nat k old_head old_tail)
              (VCons Nat k new_head old_tail)
              (VCons Nat k new_head new_tail)
              (cong
                Nat
                (Vec Nat (Suc k))
                old_head
                new_head
                (λv. VCons Nat k v old_tail)
                (dot_distrib n arow brow x))
              (cong
                (Vec Nat k)
                (Vec Nat (Suc k))
                old_tail
                new_tail
                (VCons Nat k new_head)
                (matrix_vector_distrib k n arest brest x))
      }
  }

pub theorem transpose_add
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat m) n)
        (transpose m n (matrix_add m n a b))
        (matrix_add n m (transpose m n a) (transpose m n b)) =
  match a {
    VNil ↦
      zero_width_repeat
        n
        (matrix_add n Zero (transpose Zero n (VNil (Vec Nat n))) (transpose Zero n b));
    VCons k arow arest ↦
      match b {
        VCons _ brow brest ↦
          let
            at_rest = transpose k n arest;
            bt_rest = transpose k n brest;
            sum_row = vector_add n arow brow
          in
            trans
              (Vec (Vec Nat (Suc k)) n)
              (zip_with
                Nat
                (Vec Nat k)
                (Vec Nat (Suc k))
                n
                (prepend k)
                sum_row
                (transpose k n (matrix_add k n arest brest)))
              (zip_with
                Nat
                (Vec Nat k)
                (Vec Nat (Suc k))
                n
                (prepend k)
                sum_row
                (matrix_add n k at_rest bt_rest))
              (matrix_add
                n
                (Suc k)
                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) arow at_rest)
                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) brow bt_rest))
              (cong
                (Vec (Vec Nat k) n)
                (Vec (Vec Nat (Suc k)) n)
                (transpose k n (matrix_add k n arest brest))
                (matrix_add n k at_rest bt_rest)
                (λt. zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) sum_row t)
                (transpose_add k n arest brest))
              (zip_prepend_add k n arow brow at_rest bt_rest)
      }
  }

pub theorem matrix_add_comm
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_add m n a b) (matrix_add m n b a) =
  match a {
    VNil ↦
      J
        (λb2 _.
          Equal
            (Vec (Vec Nat n) Zero)
            (matrix_add Zero n (VNil (Vec Nat n)) b2)
            (matrix_add Zero n b2 (VNil (Vec Nat n))))
        Proved
        (vec_zero_vnil (Vec Nat n) b);
    VCons k arow arest ↦
      match b {
        VCons _ brow brest ↦
          trans
            (Vec (Vec Nat n) (Suc k))
            (VCons (Vec Nat n) k (vector_add n arow brow) (matrix_add k n arest brest))
            (VCons (Vec Nat n) k (vector_add n brow arow) (matrix_add k n arest brest))
            (VCons (Vec Nat n) k (vector_add n brow arow) (matrix_add k n brest arest))
            (cong
              (Vec Nat n)
              (Vec (Vec Nat n) (Suc k))
              (vector_add n arow brow)
              (vector_add n brow arow)
              (λrow. VCons (Vec Nat n) k row (matrix_add k n arest brest))
              (vector_add_comm n arow brow))
            (cong
              (Vec (Vec Nat n) k)
              (Vec (Vec Nat n) (Suc k))
              (matrix_add k n arest brest)
              (matrix_add k n brest arest)
              (λrest. VCons (Vec Nat n) k (vector_add n brow arow) rest)
              (matrix_add_comm k n arest brest))
      }
  }

pub theorem matrix_add_assoc
      (m : Nat)
      (n : Nat)
      (a : Vec (Vec Nat n) m)
      (b : Vec (Vec Nat n) m)
      (c : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat n) m)
        (matrix_add m n (matrix_add m n a b) c)
        (matrix_add m n a (matrix_add m n b c)) =
  match a {
    VNil ↦ Proved;
    VCons k arow arest ↦
      match b {
        VCons _ brow brest ↦
          match c {
            VCons _ crow crest ↦
              matrix_add_assoc_cons
                k
                n
                arow
                brow
                crow
                arest
                brest
                crest
                (matrix_add_assoc k n arest brest crest)
          }
      }
  }

pub theorem vector_add_comm
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal (Vec Nat n) (vector_add n xs ys) (vector_add n ys xs) =
  match xs {
    VNil ↦
      J
        (λys2 _.
          Equal
            (Vec Nat Zero)
            (vector_add Zero (VNil Nat) ys2)
            (vector_add Zero ys2 (VNil Nat)))
        Proved
        (vec_zero_vnil Nat ys);
    VCons k x tail_xs ↦
      match ys {
        VCons _ y tail_ys ↦
          trans
            (Vec Nat (Suc k))
            (VCons Nat k (add x y) (vector_add k tail_xs tail_ys))
            (VCons Nat k (add y x) (vector_add k tail_xs tail_ys))
            (VCons Nat k (add y x) (vector_add k tail_ys tail_xs))
            (cong
              Nat
              (Vec Nat (Suc k))
              (add x y)
              (add y x)
              (λv. VCons Nat k v (vector_add k tail_xs tail_ys))
              ((proof comm for add) x y))
            (cong
              (Vec Nat k)
              (Vec Nat (Suc k))
              (vector_add k tail_xs tail_ys)
              (vector_add k tail_ys tail_xs)
              (λtail. VCons Nat k (add y x) tail)
              (vector_add_comm k tail_xs tail_ys))
      }
  }

pub theorem vector_add_assoc
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n) (zs : Vec Nat n)
    : Equal
        (Vec Nat n)
        (vector_add n (vector_add n xs ys) zs)
        (vector_add n xs (vector_add n ys zs)) =
  match xs {
    VNil ↦ Proved;
    VCons k x tail_xs ↦
      match ys {
        VCons _ y tail_ys ↦
          match zs {
            VCons _ z tail_zs ↦
              vector_add_assoc_cons
                k
                x
                y
                z
                tail_xs
                tail_ys
                tail_zs
                (vector_add_assoc k tail_xs tail_ys tail_zs)
          }
      }
  }

pub theorem vector_scale_distrib
      (n : Nat) (x : Nat) (u : Vec Nat n) (v : Vec Nat n)
    : Equal
        (Vec Nat n)
        (vector_scale n x (vector_add n u v))
        (vector_add n (vector_scale n x u) (vector_scale n x v)) =
  match u {
    VNil ↦ Proved;
    VCons k a tail_u ↦
      match v {
        VCons _ b tail_v ↦
          vector_cons_eq
            k
            (mul x (add a b))
            (add (mul x a) (mul x b))
            (vector_scale k x (vector_add k tail_u tail_v))
            (vector_add k (vector_scale k x tail_u) (vector_scale k x tail_v))
            (mul_add_distrib_r x a b)
            (vector_scale_distrib k x tail_u tail_v)
      }
  }

pub theorem vector_scale_factor_distrib
      (n : Nat) (x : Nat) (y : Nat) (u : Vec Nat n)
    : Equal
        (Vec Nat n)
        (vector_scale n (add x y) u)
        (vector_add n (vector_scale n x u) (vector_scale n y u)) =
  match u {
    VNil ↦ Proved;
    VCons k a tail_u ↦
      vector_cons_eq
        k
        (mul (add x y) a)
        (add (mul x a) (mul y a))
        (vector_scale k (add x y) tail_u)
        (vector_add k (vector_scale k x tail_u) (vector_scale k y tail_u))
        (mul_add_distrib_l x y a)
        (vector_scale_factor_distrib k x y tail_u)
  }

pub theorem vector_scale_compose
      (n : Nat) (x : Nat) (y : Nat) (u : Vec Nat n)
    : Equal (Vec Nat n) (vector_scale n (mul x y) u) (vector_scale n x (vector_scale n y u)) =
  match u {
    VNil ↦ Proved;
    VCons k a tail_u ↦
      vector_cons_eq
        k
        (mul (mul x y) a)
        (mul x (mul y a))
        (vector_scale k (mul x y) tail_u)
        (vector_scale k x (vector_scale k y tail_u))
        (sym Nat (mul x (mul y a)) (mul (mul x y) a) ((proof assoc for mul) x y a))
        (vector_scale_compose k x y tail_u)
  }

pub theorem vector_scale_one
      (n : Nat) (u : Vec Nat n)
    : Equal (Vec Nat n) (vector_scale n (Suc Zero) u) u =
  match u {
    VNil ↦ Proved;
    VCons k a tail_u ↦
      vector_cons_eq
        k
        (mul (Suc Zero) a)
        a
        (vector_scale k (Suc Zero) tail_u)
        tail_u
        ((proof one_l for mul) a)
        (vector_scale_one k tail_u)
  }

pub theorem vector_add_zero_left
      (n : Nat) (u : Vec Nat n)
    : Equal (Vec Nat n) (vector_add n (vector_zero n) u) u =
  match u {
    VNil ↦ Proved;
    VCons k a tail_u ↦
      vector_cons_eq
        k
        (add Zero a)
        a
        (vector_add k (vector_zero k) tail_u)
        tail_u
        ((proof zero_l for add) a)
        (vector_add_zero_left k tail_u)
  }

pub theorem vector_add_zero_right
      (n : Nat) (u : Vec Nat n)
    : Equal (Vec Nat n) (vector_add n u (vector_zero n)) u =
  match u {
    VNil ↦ Proved;
    VCons k a tail_u ↦
      cong
        (Vec Nat k)
        (Vec Nat (Suc k))
        (vector_add k tail_u (vector_zero k))
        tail_u
        (VCons Nat k a)
        (vector_add_zero_right k tail_u)
  }

pub theorem vector_add_cancel_left
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → (zs : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n zs xs) (vector_add n zs ys)
      → Equal (Vec Nat n) xs ys =
  λxs ys zs sum_eq.
    vector_add_cancel_right
      n
      xs
      ys
      zs
      (trans
        (Vec Nat n)
        (vector_add n xs zs)
        (vector_add n zs ys)
        (vector_add n ys zs)
        (trans
          (Vec Nat n)
          (vector_add n xs zs)
          (vector_add n zs xs)
          (vector_add n zs ys)
          (vector_add_comm n xs zs)
          sum_eq)
        (vector_add_comm n zs ys))

pub theorem vector_add_cancel_right
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → (zs : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n xs zs) (vector_add n ys zs)
      → Equal (Vec Nat n) xs ys =
  match n {
    Zero ↦ λxs ys zs sum_eq. vec_zero_length_eq Nat xs ys;
    Suc k ↦
      λxs ys zs sum_eq.
        vector_add_cancel_cons
          k
          xs
          ys
          zs
          sum_eq
          (vector_add_cancel_right
            k
            (vec_tail Nat k xs)
            (vec_tail Nat k ys)
            (vec_tail Nat k zs))
  }

pub theorem vector_add_eq_zero_left
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n xs ys) (vector_zero n)
      → Equal (Vec Nat n) xs (vector_zero n) =
  match n {
    Zero ↦ λxs ys sum_zero. vec_zero_length_eq Nat xs (vector_zero Zero);
    Suc k ↦
      λxs ys sum_zero.
        vector_add_eq_zero_cons
          k
          xs
          ys
          sum_zero
          (vector_add_eq_zero_left k (vec_tail Nat k xs) (vec_tail Nat k ys))
  }

pub theorem vector_add_eq_zero_right
      (n : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → Equal (Vec Nat n) (vector_add n xs ys) (vector_zero n)
      → Equal (Vec Nat n) ys (vector_zero n) =
  λxs ys sum_zero.
    vector_add_eq_zero_left
      n
      ys
      xs
      (trans
        (Vec Nat n)
        (vector_add n ys xs)
        (vector_add n xs ys)
        (vector_zero n)
        (vector_add_comm n ys xs)
        sum_zero)

pub theorem vector_scale_cancel
      (n : Nat) (k : Nat)
    : (xs : Vec Nat n)
      → (ys : Vec Nat n)
      → Equal (Vec Nat n) (vector_scale n (Suc k) xs) (vector_scale n (Suc k) ys)
      → Equal (Vec Nat n) xs ys =
  map_injective Nat Nat (mul (Suc k)) (mul_cancel_left k) n

pub theorem vector_scale_zero
      (n : Nat) (u : Vec Nat n)
    : Equal (Vec Nat n) (vector_scale n Zero u) (vector_zero n) =
  match u {
    VNil ↦ Proved;
    VCons k a tail_u ↦
      vector_cons_eq
        k
        (mul Zero a)
        Zero
        (vector_scale k Zero tail_u)
        (vector_zero k)
        ((proof zero_l for mul) a)
        (vector_scale_zero k tail_u)
  }

pub theorem dot_zero_left
      (n : Nat) (xs : Vec Nat n)
    : Equal Nat (dot n (vector_zero n) xs) Zero =
  match xs {
    VNil ↦ Proved;
    VCons k x tail ↦
      trans
        Nat
        (add (mul Zero x) (dot k (repeat Nat k Zero) tail))
        (add Zero (dot k (repeat Nat k Zero) tail))
        Zero
        (cong
          Nat
          Nat
          (mul Zero x)
          Zero
          (λv. add v (dot k (repeat Nat k Zero) tail))
          ((proof zero_l for mul) x))
        (trans
          Nat
          (add Zero (dot k (repeat Nat k Zero) tail))
          (dot k (repeat Nat k Zero) tail)
          Zero
          ((proof zero_l for add) (dot k (repeat Nat k Zero) tail))
          (dot_zero_left k tail))
  }

pub theorem dot_zero_right
      (n : Nat) (xs : Vec Nat n)
    : Equal Nat (dot n xs (vector_zero n)) Zero =
  trans
    Nat
    (dot n xs (vector_zero n))
    (dot n (vector_zero n) xs)
    Zero
    (dot_comm n xs (vector_zero n))
    (dot_zero_left n xs)

pub theorem vector_zero_of_dot_self_zero
      (n : Nat) (v : Vec Nat n)
    : Equal Nat (dot n v v) Zero → Equal (Vec Nat n) v (vector_zero n) =
  match v {
    VNil ↦ λself_zero. Proved;
    VCons k x tail ↦
      λself_zero.
        vector_cons_eq
          k
          x
          Zero
          tail
          (vector_zero k)
          (mul_self_eq_zero x ((proof eq_zero_l for add) (mul x x) (dot k tail tail) self_zero))
          (vector_zero_of_dot_self_zero
            k
            tail
            ((proof eq_zero_r for add) (mul x x) (dot k tail tail) self_zero))
  }

pub theorem dot_cauchy_schwarz
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Bool
        (leq_nat (mul (dot n xs ys) (dot n xs ys)) (mul (dot n xs xs) (dot n ys ys)))
        True =
  match xs {
    VNil ↦ Proved;
    VCons k x tail_xs ↦
      match ys {
        VCons _ y tail_ys ↦
          let
            head_cross = mul x y;
            head_left = mul x x;
            head_right = mul y y;
            tail_cross = dot k tail_xs tail_ys;
            tail_left = dot k tail_xs tail_xs;
            tail_right = dot k tail_ys tail_ys;
            scaled_left = vector_scale k y tail_xs;
            scaled_right = vector_scale k x tail_ys;
            scaled_cross = dot k scaled_left scaled_right;
            mixed_cross = mul head_cross tail_cross;
            scaled_cross_value =
              trans
                Nat
                scaled_cross
                (mul y (dot k tail_xs scaled_right))
                mixed_cross
                (dot_scale k y tail_xs scaled_right)
                (trans
                  Nat
                  (mul y (dot k tail_xs scaled_right))
                  (mul y (mul x tail_cross))
                  mixed_cross
                  (cong
                    Nat
                    Nat
                    (dot k tail_xs scaled_right)
                    (mul x tail_cross)
                    (λz. mul y z)
                    (dot_scale_right k x tail_xs tail_ys))
                  (trans
                    Nat
                    (mul y (mul x tail_cross))
                    (mul (mul y x) tail_cross)
                    mixed_cross
                    ((proof assoc for mul) y x tail_cross)
                    (cong
                      Nat
                      Nat
                      (mul y x)
                      head_cross
                      (λz. mul z tail_cross)
                      ((proof comm for mul) y x))));
            scaled_left_value =
              trans
                Nat
                (dot k scaled_left scaled_left)
                (mul y (mul y tail_left))
                (mul tail_left head_right)
                (trans
                  Nat
                  (dot k scaled_left scaled_left)
                  (mul y (dot k tail_xs scaled_left))
                  (mul y (mul y tail_left))
                  (dot_scale k y tail_xs scaled_left)
                  (cong
                    Nat
                    Nat
                    (dot k tail_xs scaled_left)
                    (mul y tail_left)
                    (λz. mul y z)
                    (dot_scale_right k y tail_xs tail_xs)))
                (trans
                  Nat
                  (mul y (mul y tail_left))
                  (mul head_right tail_left)
                  (mul tail_left head_right)
                  ((proof assoc for mul) y y tail_left)
                  ((proof comm for mul) head_right tail_left));
            scaled_right_value =
              trans
                Nat
                (dot k scaled_right scaled_right)
                (mul x (mul x tail_right))
                (mul head_left tail_right)
                (trans
                  Nat
                  (dot k scaled_right scaled_right)
                  (mul x (dot k tail_ys scaled_right))
                  (mul x (mul x tail_right))
                  (dot_scale k x tail_ys scaled_right)
                  (cong
                    Nat
                    Nat
                    (dot k tail_ys scaled_right)
                    (mul x tail_right)
                    (λz. mul x z)
                    (dot_scale_right k x tail_ys tail_ys)))
                ((proof assoc for mul) x x tail_right);
            cross_bound =
              leq_transport
                (add scaled_cross scaled_cross)
                (add mixed_cross (mul tail_cross head_cross))
                (add (dot k scaled_left scaled_left) (dot k scaled_right scaled_right))
                (add (mul head_left tail_right) (mul tail_left head_right))
                (trans
                  Nat
                  (add scaled_cross scaled_cross)
                  (add mixed_cross scaled_cross)
                  (add mixed_cross (mul tail_cross head_cross))
                  (cong
                    Nat
                    Nat
                    scaled_cross
                    mixed_cross
                    (λz. add z scaled_cross)
                    scaled_cross_value)
                  (cong
                    Nat
                    Nat
                    scaled_cross
                    (mul tail_cross head_cross)
                    (λz. add mixed_cross z)
                    (trans
                      Nat
                      scaled_cross
                      mixed_cross
                      (mul tail_cross head_cross)
                      scaled_cross_value
                      ((proof comm for mul) head_cross tail_cross))))
                (trans
                  Nat
                  (add (dot k scaled_left scaled_left) (dot k scaled_right scaled_right))
                  (add (mul tail_left head_right) (mul head_left tail_right))
                  (add (mul head_left tail_right) (mul tail_left head_right))
                  (trans
                    Nat
                    (add (dot k scaled_left scaled_left) (dot k scaled_right scaled_right))
                    (add (mul tail_left head_right) (dot k scaled_right scaled_right))
                    (add (mul tail_left head_right) (mul head_left tail_right))
                    (cong
                      Nat
                      Nat
                      (dot k scaled_left scaled_left)
                      (mul tail_left head_right)
                      (λz. add z (dot k scaled_right scaled_right))
                      scaled_left_value)
                    (cong
                      Nat
                      Nat
                      (dot k scaled_right scaled_right)
                      (mul head_left tail_right)
                      (λz. add (mul tail_left head_right) z)
                      scaled_right_value))
                  ((proof comm for add) (mul tail_left head_right) (mul head_left tail_right)))
                (dot_two_leq_self_sum k scaled_left scaled_right);
            head_bound =
              leq_transport
                (mul head_cross head_cross)
                (mul head_cross head_cross)
                (mul head_cross head_cross)
                (mul head_left head_right)
                Refl
                (mul_shuffle x y x y)
                ((proof refl for leq_nat) (mul head_cross head_cross))
          in
            leq_transport
              (add
                (add (mul head_cross head_cross) (add mixed_cross (mul tail_cross head_cross)))
                (mul tail_cross tail_cross))
              (mul (add head_cross tail_cross) (add head_cross tail_cross))
              (add
                (add
                  (mul head_left head_right)
                  (add (mul head_left tail_right) (mul tail_left head_right)))
                (mul tail_left tail_right))
              (mul (add head_left tail_left) (add head_right tail_right))
              (sym
                Nat
                (mul (add head_cross tail_cross) (add head_cross tail_cross))
                (add
                  (add
                    (mul head_cross head_cross)
                    (add mixed_cross (mul tail_cross head_cross)))
                  (mul tail_cross tail_cross))
                (mul_add_expand head_cross tail_cross head_cross tail_cross))
              (sym
                Nat
                (mul (add head_left tail_left) (add head_right tail_right))
                (add
                  (add
                    (mul head_left head_right)
                    (add (mul head_left tail_right) (mul tail_left head_right)))
                  (mul tail_left tail_right))
                (mul_add_expand head_left tail_left head_right tail_right))
              (leq_nat_add_mono
                (add (mul head_cross head_cross) (add mixed_cross (mul tail_cross head_cross)))
                (add
                  (mul head_left head_right)
                  (add (mul head_left tail_right) (mul tail_left head_right)))
                (mul tail_cross tail_cross)
                (mul tail_left tail_right)
                (leq_nat_add_mono
                  (mul head_cross head_cross)
                  (mul head_left head_right)
                  (add mixed_cross (mul tail_cross head_cross))
                  (add (mul head_left tail_right) (mul tail_left head_right))
                  head_bound
                  cross_bound)
                (dot_cauchy_schwarz k tail_xs tail_ys))
      }
  }

pub theorem vector_scale_zero_vector
      (n : Nat) (factor : Nat)
    : Equal (Vec Nat n) (vector_scale n factor (vector_zero n)) (vector_zero n) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      cong
        (Vec Nat k)
        (Vec Nat (Suc k))
        (vector_scale k factor (vector_zero k))
        (vector_zero k)
        (VCons Nat k Zero)
        (vector_scale_zero_vector k factor)
  }

pub theorem matrix_vector_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec Nat m) (matrix_vector m n a (vector_zero n)) (vector_zero m) =
  trans
    (Vec Nat m)
    (matrix_vector m n a (vector_zero n))
    (matrix_vector m n a (vector_scale n Zero (vector_zero n)))
    (vector_zero m)
    (cong
      (Vec Nat n)
      (Vec Nat m)
      (vector_zero n)
      (vector_scale n Zero (vector_zero n))
      (matrix_vector m n a)
      (sym
        (Vec Nat n)
        (vector_scale n Zero (vector_zero n))
        (vector_zero n)
        (vector_scale_zero n (vector_zero n))))
    (trans
      (Vec Nat m)
      (matrix_vector m n a (vector_scale n Zero (vector_zero n)))
      (vector_scale m Zero (matrix_vector m n a (vector_zero n)))
      (vector_zero m)
      (matrix_vector_homogeneous m n Zero a (vector_zero n))
      (vector_scale_zero m (matrix_vector m n a (vector_zero n))))

pub theorem matrix_add_zero_left
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_add m n (matrix_zero m n) a) a =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      trans
        (Vec (Vec Nat n) (Suc k))
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vector_zero n) row)
          (matrix_add k n (matrix_zero k n) rest))
        (VCons (Vec Nat n) k row (matrix_add k n (matrix_zero k n) rest))
        (VCons (Vec Nat n) k row rest)
        (cong
          (Vec Nat n)
          (Vec (Vec Nat n) (Suc k))
          (vector_add n (vector_zero n) row)
          row
          (λr. VCons (Vec Nat n) k r (matrix_add k n (matrix_zero k n) rest))
          (vector_add_zero_left n row))
        (cong
          (Vec (Vec Nat n) k)
          (Vec (Vec Nat n) (Suc k))
          (matrix_add k n (matrix_zero k n) rest)
          rest
          (VCons (Vec Nat n) k row)
          (matrix_add_zero_left k n rest))
  }

pub theorem matrix_add_zero_right
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_add m n a (matrix_zero m n)) a =
  trans
    (Vec (Vec Nat n) m)
    (matrix_add m n a (matrix_zero m n))
    (matrix_add m n (matrix_zero m n) a)
    a
    (matrix_add_comm m n a (matrix_zero m n))
    (matrix_add_zero_left m n a)

pub theorem matrix_add_cancel_left
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → (c : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n c a) (matrix_add m n c b)
      → Equal (Vec (Vec Nat n) m) a b =
  λa b c sum_eq.
    matrix_add_cancel_right
      m
      n
      a
      b
      c
      (trans
        (Vec (Vec Nat n) m)
        (matrix_add m n a c)
        (matrix_add m n c b)
        (matrix_add m n b c)
        (trans
          (Vec (Vec Nat n) m)
          (matrix_add m n a c)
          (matrix_add m n c a)
          (matrix_add m n c b)
          (matrix_add_comm m n a c)
          sum_eq)
        (matrix_add_comm m n c b))

pub theorem matrix_add_cancel_right
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → (c : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n a c) (matrix_add m n b c)
      → Equal (Vec (Vec Nat n) m) a b =
  match m {
    Zero ↦ λa b c sum_eq. vec_zero_length_eq (Vec Nat n) a b;
    Suc k ↦
      λa b c sum_eq.
        matrix_add_cancel_cons
          k
          n
          a
          b
          c
          sum_eq
          (matrix_add_cancel_right
            k
            n
            (vec_tail (Vec Nat n) k a)
            (vec_tail (Vec Nat n) k b)
            (vec_tail (Vec Nat n) k c))
  }

pub theorem matrix_add_eq_zero_left
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n a b) (matrix_zero m n)
      → Equal (Vec (Vec Nat n) m) a (matrix_zero m n) =
  match m {
    Zero ↦ λa b sum_zero. vec_zero_length_eq (Vec Nat n) a (matrix_zero Zero n);
    Suc k ↦
      λa b sum_zero.
        matrix_add_eq_zero_cons
          k
          n
          a
          b
          sum_zero
          (matrix_add_eq_zero_left k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k b))
  }

pub theorem matrix_add_eq_zero_right
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_add m n a b) (matrix_zero m n)
      → Equal (Vec (Vec Nat n) m) b (matrix_zero m n) =
  λa b sum_zero.
    matrix_add_eq_zero_left
      m
      n
      b
      a
      (trans
        (Vec (Vec Nat n) m)
        (matrix_add m n b a)
        (matrix_add m n a b)
        (matrix_zero m n)
        (matrix_add_comm m n b a)
        sum_zero)

pub theorem matrix_scale_cancel
      (m : Nat) (n : Nat) (k : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → Equal (Vec (Vec Nat n) m) (matrix_scale m n (Suc k) a) (matrix_scale m n (Suc k) b)
      → Equal (Vec (Vec Nat n) m) a b =
  map_injective (Vec Nat n) (Vec Nat n) (vector_scale n (Suc k)) (vector_scale_cancel n k) m

pub theorem matrix_vector_zero_matrix
      (m : Nat) (n : Nat) (v : Vec Nat n)
    : Equal (Vec Nat m) (matrix_vector m n (matrix_zero m n) v) (vector_zero m) =
  match m {
    Zero ↦ Proved;
    Suc k ↦
      vector_cons_eq
        k
        (dot n (vector_zero n) v)
        Zero
        (matrix_vector k n (matrix_zero k n) v)
        (vector_zero k)
        (dot_zero_left n v)
        (matrix_vector_zero_matrix k n v)
  }

pub theorem matrix_product_zero_left
      (m : Nat) (n : Nat) (p : Nat) (b : Vec (Vec Nat p) n)
    : Equal (Vec (Vec Nat p) m) (matrix_product m n p (matrix_zero m n) b) (matrix_zero m p) =
  match m {
    Zero ↦ Proved;
    Suc k ↦
      let
        old_head = row_product n p b (vector_zero n);
        old_tail = matrix_product k n p (matrix_zero k n) b
      in
        trans
          (Vec (Vec Nat p) (Suc k))
          (VCons (Vec Nat p) k old_head old_tail)
          (VCons (Vec Nat p) k (vector_zero p) old_tail)
          (VCons (Vec Nat p) k (vector_zero p) (matrix_zero k p))
          (cong
            (Vec Nat p)
            (Vec (Vec Nat p) (Suc k))
            old_head
            (vector_zero p)
            (λr. VCons (Vec Nat p) k r old_tail)
            (columns_zero_row n p (transpose n p b)))
          (cong
            (Vec (Vec Nat p) k)
            (Vec (Vec Nat p) (Suc k))
            old_tail
            (matrix_zero k p)
            (VCons (Vec Nat p) k (vector_zero p))
            (matrix_product_zero_left k n p b))
  }

pub theorem matrix_product_zero_right
      (m : Nat) (n : Nat) (p : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat p) m) (matrix_product m n p a (matrix_zero n p)) (matrix_zero m p) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = row_product n p (matrix_zero n p) row;
        old_tail = matrix_product k n p rest (matrix_zero n p)
      in
        trans
          (Vec (Vec Nat p) (Suc k))
          (VCons (Vec Nat p) k old_head old_tail)
          (VCons (Vec Nat p) k (vector_zero p) old_tail)
          (VCons (Vec Nat p) k (vector_zero p) (matrix_zero k p))
          (cong
            (Vec Nat p)
            (Vec (Vec Nat p) (Suc k))
            old_head
            (vector_zero p)
            (λr. VCons (Vec Nat p) k r old_tail)
            (trans
              (Vec Nat p)
              old_head
              (row_product_columns n p row (matrix_zero p n))
              (vector_zero p)
              (cong
                (Vec (Vec Nat n) p)
                (Vec Nat p)
                (transpose n p (matrix_zero n p))
                (matrix_zero p n)
                (row_product_columns n p row)
                (transpose_zero n p))
              (zero_columns_row n p row)))
          (cong
            (Vec (Vec Nat p) k)
            (Vec (Vec Nat p) (Suc k))
            old_tail
            (matrix_zero k p)
            (VCons (Vec Nat p) k (vector_zero p))
            (matrix_product_zero_right k n p rest))
  }

pub theorem transpose_zero
      (m : Nat) (n : Nat)
    : Equal (Vec (Vec Nat m) n) (transpose m n (matrix_zero m n)) (matrix_zero n m) =
  match m {
    Zero ↦ zero_width_repeat n (matrix_zero n Zero);
    Suc k ↦
      let
        tail_columns = transpose k n (matrix_zero k n);
        zeros = matrix_zero n k
      in
        trans
          (Vec (Vec Nat (Suc k)) n)
          (zip_with
            Nat
            (Vec Nat k)
            (Vec Nat (Suc k))
            n
            (prepend k)
            (vector_zero n)
            tail_columns)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) (vector_zero n) zeros)
          (matrix_zero n (Suc k))
          (cong
            (Vec (Vec Nat k) n)
            (Vec (Vec Nat (Suc k)) n)
            tail_columns
            zeros
            (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) (vector_zero n))
            (transpose_zero k n))
          (trans
            (Vec (Vec Nat (Suc k)) n)
            (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) (vector_zero n) zeros)
            (map (Vec Nat k) (Vec Nat (Suc k)) n (prepend_zero k) zeros)
            (matrix_zero n (Suc k))
            (zip_zero_map n k zeros)
            (map_repeat (Vec Nat k) (Vec Nat (Suc k)) n (prepend_zero k) (vector_zero k)))
  }

pub theorem matrix_vector_additive
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n) (y : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector m n a (vector_add n x y))
        (vector_add m (matrix_vector m n a x) (matrix_vector m n a y)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = dot n row (vector_add n x y);
        new_head = add (dot n row x) (dot n row y);
        old_tail = matrix_vector k n rest (vector_add n x y);
        new_tail = vector_add k (matrix_vector k n rest x) (matrix_vector k n rest y)
      in
        trans
          (Vec Nat (Suc k))
          (VCons Nat k old_head old_tail)
          (VCons Nat k new_head old_tail)
          (VCons Nat k new_head new_tail)
          (cong
            Nat
            (Vec Nat (Suc k))
            old_head
            new_head
            (λv. VCons Nat k v old_tail)
            (dot_distrib_right n row x y))
          (cong
            (Vec Nat k)
            (Vec Nat (Suc k))
            old_tail
            new_tail
            (VCons Nat k new_head)
            (matrix_vector_additive k n rest x y))
  }

pub theorem matrix_vector_homogeneous
      (m : Nat) (n : Nat) (factor : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector m n a (vector_scale n factor x))
        (vector_scale m factor (matrix_vector m n a x)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = dot n row (vector_scale n factor x);
        new_head = mul factor (dot n row x);
        old_tail = matrix_vector k n rest (vector_scale n factor x);
        new_tail = vector_scale k factor (matrix_vector k n rest x)
      in
        trans
          (Vec Nat (Suc k))
          (VCons Nat k old_head old_tail)
          (VCons Nat k new_head old_tail)
          (VCons Nat k new_head new_tail)
          (cong
            Nat
            (Vec Nat (Suc k))
            old_head
            new_head
            (λv. VCons Nat k v old_tail)
            (dot_scale_right n factor row x))
          (cong
            (Vec Nat k)
            (Vec Nat (Suc k))
            old_tail
            new_tail
            (VCons Nat k new_head)
            (matrix_vector_homogeneous k n factor rest x))
  }

pub theorem transpose_adjoint
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n) (y : Vec Nat m)
    : Equal Nat
        (dot m (matrix_vector m n a x) y)
        (dot n x (matrix_vector n m (transpose m n a) y)) =
  match a {
    VNil ↦
      sym
        Nat
        (dot n x (matrix_vector n Zero (repeat (Vec Nat Zero) n (VNil Nat)) y))
        Zero
        (dot_zero_columns n x y);
    VCons k row tail ↦
      match y {
        VCons _ y0 ys ↦
          let
            row_dot = dot n row x;
            tail_dot = dot k (matrix_vector k n tail x) ys;
            tail_columns = transpose k n tail;
            tail_image = matrix_vector n k tail_columns ys;
            tail_adjoint = dot n x tail_image;
            scaled = vector_scale n y0 row;
            head = mul y0 (dot n x row)
          in
            trans
              Nat
              (add (mul row_dot y0) tail_dot)
              (add head tail_adjoint)
              (dot
                n
                x
                (matrix_vector
                  n
                  (Suc k)
                  (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row tail_columns)
                  (VCons Nat k y0 ys)))
              (trans
                Nat
                (add (mul row_dot y0) tail_dot)
                (add head tail_dot)
                (add head tail_adjoint)
                (cong
                  Nat
                  Nat
                  (mul row_dot y0)
                  head
                  (λv. add v tail_dot)
                  (trans
                    Nat
                    (mul row_dot y0)
                    (mul y0 row_dot)
                    head
                    ((proof comm for mul) row_dot y0)
                    (cong Nat Nat row_dot (dot n x row) (mul y0) (dot_comm n row x))))
                (cong
                  Nat
                  Nat
                  tail_dot
                  tail_adjoint
                  (add head)
                  (transpose_adjoint k n tail x ys)))
              (trans
                Nat
                (add head tail_adjoint)
                (dot n x (vector_add n scaled tail_image))
                (dot
                  n
                  x
                  (matrix_vector
                    n
                    (Suc k)
                    (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row tail_columns)
                    (VCons Nat k y0 ys)))
                (sym
                  Nat
                  (dot n x (vector_add n scaled tail_image))
                  (add head tail_adjoint)
                  (trans
                    Nat
                    (dot n x (vector_add n scaled tail_image))
                    (add (dot n x scaled) tail_adjoint)
                    (add head tail_adjoint)
                    (dot_distrib_right n x scaled tail_image)
                    (cong
                      Nat
                      Nat
                      (dot n x scaled)
                      head
                      (λv. add v tail_adjoint)
                      (dot_scale_right n y0 x row))))
                (cong
                  (Vec Nat n)
                  Nat
                  (vector_add n scaled tail_image)
                  (matrix_vector
                    n
                    (Suc k)
                    (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row tail_columns)
                    (VCons Nat k y0 ys))
                  (dot n x)
                  (sym
                    (Vec Nat n)
                    (matrix_vector
                      n
                      (Suc k)
                      (zip_with
                        Nat
                        (Vec Nat k)
                        (Vec Nat (Suc k))
                        n
                        (prepend k)
                        row
                        tail_columns)
                      (VCons Nat k y0 ys))
                    (vector_add n scaled tail_image)
                    (transpose_cons_image k n row tail_columns y0 ys))))
      }
  }

pub theorem transpose_identity
      (n : Nat)
    : Equal (Vec (Vec Nat n) n) (transpose n n (identity n)) (identity n) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      let
        first = VCons Nat k (Suc Zero) (repeat Nat k Zero);
        old_tail =
          transpose
            k
            (Suc k)
            (map (Vec Nat k) (Vec Nat (Suc k)) k (prepend_zero k) (identity k));
        new_tail = VCons (Vec Nat k) k (repeat Nat k Zero) (transpose k k (identity k));
        zipped_old =
          zip_with
            Nat
            (Vec Nat k)
            (Vec Nat (Suc k))
            k
            (prepend k)
            (repeat Nat k Zero)
            (transpose k k (identity k));
        zipped_mid =
          zip_with
            Nat
            (Vec Nat k)
            (Vec Nat (Suc k))
            k
            (prepend k)
            (repeat Nat k Zero)
            (identity k);
        mapped = map (Vec Nat k) (Vec Nat (Suc k)) k (prepend_zero k) (identity k);
        start_value =
          zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) (Suc k) (prepend k) first old_tail;
        after_zero = VCons (Vec Nat (Suc k)) k first zipped_old;
        after_ih = VCons (Vec Nat (Suc k)) k first zipped_mid;
        wanted = VCons (Vec Nat (Suc k)) k first mapped
      in
        trans
          (Vec (Vec Nat (Suc k)) (Suc k))
          start_value
          after_zero
          wanted
          (cong
            (Vec (Vec Nat k) (Suc k))
            (Vec (Vec Nat (Suc k)) (Suc k))
            old_tail
            new_tail
            (λtail. zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) (Suc k) (prepend k) first tail)
            (transpose_zero_prefix_rows k k (identity k)))
          (trans
            (Vec (Vec Nat (Suc k)) (Suc k))
            after_zero
            after_ih
            wanted
            (cong
              (Vec (Vec Nat (Suc k)) k)
              (Vec (Vec Nat (Suc k)) (Suc k))
              zipped_old
              zipped_mid
              (VCons (Vec Nat (Suc k)) k first)
              (cong
                (Vec (Vec Nat k) k)
                (Vec (Vec Nat (Suc k)) k)
                (transpose k k (identity k))
                (identity k)
                (λv.
                  zip_with
                    Nat
                    (Vec Nat k)
                    (Vec Nat (Suc k))
                    k
                    (prepend k)
                    (repeat Nat k Zero)
                    v)
                (transpose_identity k)))
            (cong
              (Vec (Vec Nat (Suc k)) k)
              (Vec (Vec Nat (Suc k)) (Suc k))
              zipped_mid
              mapped
              (VCons (Vec Nat (Suc k)) k first)
              (zip_zero_map k k (identity k))))
  }

pub theorem matrix_scale_distrib
      (m : Nat) (n : Nat) (x : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat n) m)
        (matrix_scale m n x (matrix_add m n a b))
        (matrix_add m n (matrix_scale m n x a) (matrix_scale m n x b)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      match b {
        VCons _ brow brest ↦
          let
            old_head = vector_scale n x (vector_add n row brow);
            new_head = vector_add n (vector_scale n x row) (vector_scale n x brow);
            old_tail = matrix_scale k n x (matrix_add k n rest brest);
            new_tail = matrix_add k n (matrix_scale k n x rest) (matrix_scale k n x brest)
          in
            trans
              (Vec (Vec Nat n) (Suc k))
              (VCons (Vec Nat n) k old_head old_tail)
              (VCons (Vec Nat n) k new_head old_tail)
              (VCons (Vec Nat n) k new_head new_tail)
              (cong
                (Vec Nat n)
                (Vec (Vec Nat n) (Suc k))
                old_head
                new_head
                (λv. VCons (Vec Nat n) k v old_tail)
                (vector_scale_distrib n x row brow))
              (cong
                (Vec (Vec Nat n) k)
                (Vec (Vec Nat n) (Suc k))
                old_tail
                new_tail
                (VCons (Vec Nat n) k new_head)
                (matrix_scale_distrib k n x rest brest))
      }
  }

pub theorem matrix_scale_factor_distrib
      (m : Nat) (n : Nat) (x : Nat) (y : Nat) (a : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat n) m)
        (matrix_scale m n (add x y) a)
        (matrix_add m n (matrix_scale m n x a) (matrix_scale m n y a)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = vector_scale n (add x y) row;
        new_head = vector_add n (vector_scale n x row) (vector_scale n y row);
        old_tail = matrix_scale k n (add x y) rest;
        new_tail = matrix_add k n (matrix_scale k n x rest) (matrix_scale k n y rest)
      in
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k old_head old_tail)
          (VCons (Vec Nat n) k new_head old_tail)
          (VCons (Vec Nat n) k new_head new_tail)
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat n) k v old_tail)
            (vector_scale_factor_distrib n x y row))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat n) k new_head)
            (matrix_scale_factor_distrib k n x y rest))
  }

pub theorem matrix_scale_compose
      (m : Nat) (n : Nat) (x : Nat) (y : Nat) (a : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat n) m)
        (matrix_scale m n (mul x y) a)
        (matrix_scale m n x (matrix_scale m n y a)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = vector_scale n (mul x y) row;
        new_head = vector_scale n x (vector_scale n y row);
        old_tail = matrix_scale k n (mul x y) rest;
        new_tail = matrix_scale k n x (matrix_scale k n y rest)
      in
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k old_head old_tail)
          (VCons (Vec Nat n) k new_head old_tail)
          (VCons (Vec Nat n) k new_head new_tail)
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat n) k v old_tail)
            (vector_scale_compose n x y row))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat n) k new_head)
            (matrix_scale_compose k n x y rest))
  }

pub theorem matrix_scale_one
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_scale m n (Suc Zero) a) (a) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = vector_scale n (Suc Zero) row;
        new_head = row;
        old_tail = matrix_scale k n (Suc Zero) rest;
        new_tail = rest
      in
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k old_head old_tail)
          (VCons (Vec Nat n) k new_head old_tail)
          (VCons (Vec Nat n) k new_head new_tail)
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat n) k v old_tail)
            (vector_scale_one n row))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat n) k new_head)
            (matrix_scale_one k n rest))
  }

pub theorem matrix_scale_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat n) m) (matrix_scale m n Zero a) (matrix_zero m n) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = vector_scale n Zero row;
        new_head = vector_zero n;
        old_tail = matrix_scale k n Zero rest;
        new_tail = matrix_zero k n
      in
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k old_head old_tail)
          (VCons (Vec Nat n) k new_head old_tail)
          (VCons (Vec Nat n) k new_head new_tail)
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat n) k v old_tail)
            (vector_scale_zero n row))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat n) k new_head)
            (matrix_scale_zero k n rest))
  }

pub theorem matrix_scale_zero_matrix
      (m : Nat) (n : Nat) (factor : Nat)
    : Equal (Vec (Vec Nat n) m) (matrix_scale m n factor (matrix_zero m n)) (matrix_zero m n) =
  match m {
    Zero ↦ Proved;
    Suc k ↦
      let
        old_head = vector_scale n factor (vector_zero n);
        new_head = vector_zero n;
        old_tail = matrix_scale k n factor (matrix_zero k n);
        new_tail = matrix_zero k n
      in
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k old_head old_tail)
          (VCons (Vec Nat n) k new_head old_tail)
          (VCons (Vec Nat n) k new_head new_tail)
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat n) k v old_tail)
            (vector_scale_zero_vector n factor))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat n) k new_head)
            (matrix_scale_zero_matrix k n factor))
  }

pub theorem transpose_scale
      (m : Nat) (n : Nat) (x : Nat) (a : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat m) n)
        (transpose m n (matrix_scale m n x a))
        (matrix_scale n m x (transpose m n a)) =
  match a {
    VNil ↦ zero_width_repeat n (matrix_scale n Zero x (transpose Zero n (VNil (Vec Nat n))));
    VCons k row rest ↦
      let
        old_tail = transpose k n (matrix_scale k n x rest);
        new_tail = matrix_scale n k x (transpose k n rest);
        scaled_row = vector_scale n x row
      in
        trans
          (Vec (Vec Nat (Suc k)) n)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) scaled_row old_tail)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) scaled_row new_tail)
          (matrix_scale
            n
            (Suc k)
            x
            (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row (transpose k n rest)))
          (cong
            (Vec (Vec Nat k) n)
            (Vec (Vec Nat (Suc k)) n)
            old_tail
            new_tail
            (λt. zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) scaled_row t)
            (transpose_scale k n x rest))
          (zip_prepend_scale k n x row (transpose k n rest))
  }

pub theorem matrix_product_scale
      (m : Nat) (n : Nat) (p : Nat) (x : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n)
    : Equal
        (Vec (Vec Nat p) m)
        (matrix_product m n p (matrix_scale m n x a) b)
        (matrix_scale m p x (matrix_product m n p a b)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        columns = transpose n p b;
        old_head = row_product n p b (vector_scale n x row);
        new_head = vector_scale p x (row_product n p b row);
        old_tail = matrix_product k n p (matrix_scale k n x rest) b;
        new_tail = matrix_scale k p x (matrix_product k n p rest b)
      in
        trans
          (Vec (Vec Nat p) (Suc k))
          (VCons (Vec Nat p) k old_head old_tail)
          (VCons (Vec Nat p) k new_head old_tail)
          (VCons (Vec Nat p) k new_head new_tail)
          (cong
            (Vec Nat p)
            (Vec (Vec Nat p) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat p) k v old_tail)
            (columns_scale n p x row columns))
          (cong
            (Vec (Vec Nat p) k)
            (Vec (Vec Nat p) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat p) k new_head)
            (matrix_product_scale k n p x rest b))
  }

pub theorem matrix_product_scale_right
      (m : Nat) (n : Nat) (p : Nat) (x : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat p) n)
    : Equal
        (Vec (Vec Nat p) m)
        (matrix_product m n p a (matrix_scale n p x b))
        (matrix_scale m p x (matrix_product m n p a b)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        columns = transpose n p b;
        scaled_columns = matrix_scale p n x columns;
        old_head = row_product n p (matrix_scale n p x b) row;
        new_head = vector_scale p x (row_product n p b row);
        old_tail = matrix_product k n p rest (matrix_scale n p x b);
        new_tail = matrix_scale k p x (matrix_product k n p rest b)
      in
        trans
          (Vec (Vec Nat p) (Suc k))
          (VCons (Vec Nat p) k old_head old_tail)
          (VCons (Vec Nat p) k new_head old_tail)
          (VCons (Vec Nat p) k new_head new_tail)
          (cong
            (Vec Nat p)
            (Vec (Vec Nat p) (Suc k))
            old_head
            new_head
            (λv. VCons (Vec Nat p) k v old_tail)
            (trans
              (Vec Nat p)
              (row_product_columns n p row (transpose n p (matrix_scale n p x b)))
              (row_product_columns n p row scaled_columns)
              new_head
              (cong
                (Vec (Vec Nat n) p)
                (Vec Nat p)
                (transpose n p (matrix_scale n p x b))
                scaled_columns
                (λt. row_product_columns n p row t)
                (transpose_scale n p x b))
              (columns_scale_right n p x row columns)))
          (cong
            (Vec (Vec Nat p) k)
            (Vec (Vec Nat p) (Suc k))
            old_tail
            new_tail
            (VCons (Vec Nat p) k new_head)
            (matrix_product_scale_right k n p x rest b))
  }

pub theorem matrix_vector_scale
      (m : Nat) (n : Nat) (factor : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector m n (matrix_scale m n factor a) x)
        (vector_scale m factor (matrix_vector m n a x)) =
  match a {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        old_head = dot n (vector_scale n factor row) x;
        new_head = mul factor (dot n row x);
        old_tail = matrix_vector k n (matrix_scale k n factor rest) x;
        new_tail = vector_scale k factor (matrix_vector k n rest x)
      in
        trans
          (Vec Nat (Suc k))
          (VCons Nat k old_head old_tail)
          (VCons Nat k new_head old_tail)
          (VCons Nat k new_head new_tail)
          (cong
            Nat
            (Vec Nat (Suc k))
            old_head
            new_head
            (λv. VCons Nat k v old_tail)
            (dot_scale n factor row x))
          (cong
            (Vec Nat k)
            (Vec Nat (Suc k))
            old_tail
            new_tail
            (VCons Nat k new_head)
            (matrix_vector_scale k n factor rest x))
  }

pub theorem trace_add
      (n : Nat)
    : (a : Vec (Vec Nat n) n)
      → (b : Vec (Vec Nat n) n)
      → Equal Nat (trace n (matrix_add n n a b)) (add (trace n a) (trace n b)) =
  match n {
    Zero ↦ λa. λb. Proved;
    Suc k ↦
      λa.
        λb.
          match a {
            VCons _ arow arest ↦
              match b {
                VCons _ brow brest ↦
                  match arow {
                    VCons _ x xs ↦
                      match brow {
                        VCons _ y ys ↦
                          let
                            da = drop_column k k arest;
                            db = drop_column k k brest;
                            ta = trace k da;
                            tb = trace k db;
                            old_minor = drop_column k k (matrix_add k (Suc k) arest brest)
                          in
                            trans
                              Nat
                              (add (trace k old_minor) (add x y))
                              (add (add ta tb) (add x y))
                              (add (add ta x) (add tb y))
                              (trans
                                Nat
                                (add (trace k old_minor) (add x y))
                                (add (trace k (matrix_add k k da db)) (add x y))
                                (add (add ta tb) (add x y))
                                (cong
                                  (Vec (Vec Nat k) k)
                                  Nat
                                  old_minor
                                  (matrix_add k k da db)
                                  (λminor. add (trace k minor) (add x y))
                                  (drop_column_add k k arest brest))
                                (cong
                                  Nat
                                  Nat
                                  (trace k (matrix_add k k da db))
                                  (add ta tb)
                                  (λsum. add sum (add x y))
                                  (trace_add k da db)))
                              (sym
                                Nat
                                (add (add ta x) (add tb y))
                                (add (add ta tb) (add x y))
                                (add_shuffle ta x tb y))
                      }
                  }
              }
          }
  }

pub theorem trace_scale
      (n : Nat) (x : Nat)
    : (a : Vec (Vec Nat n) n) → Equal Nat (trace n (matrix_scale n n x a)) (mul x (trace n a)) =
  match n {
    Zero ↦ λa. Proved;
    Suc k ↦
      λa.
        match a {
          VCons _ row rest ↦
            match row {
              VCons _ h t ↦
                let
                  minor = drop_column k k rest;
                  tm = trace k minor;
                  old_minor = drop_column k k (matrix_scale k (Suc k) x rest)
                in
                  trans
                    Nat
                    (add (trace k old_minor) (mul x h))
                    (add (mul x tm) (mul x h))
                    (mul x (add tm h))
                    (trans
                      Nat
                      (add (trace k old_minor) (mul x h))
                      (add (trace k (matrix_scale k k x minor)) (mul x h))
                      (add (mul x tm) (mul x h))
                      (cong
                        (Vec (Vec Nat k) k)
                        Nat
                        old_minor
                        (matrix_scale k k x minor)
                        (λm. add (trace k m) (mul x h))
                        (drop_column_scale k k x rest))
                      (cong
                        Nat
                        Nat
                        (trace k (matrix_scale k k x minor))
                        (mul x tm)
                        (λs. add s (mul x h))
                        (trace_scale k x minor)))
                    (sym
                      Nat
                      (mul x (add tm h))
                      (add (mul x tm) (mul x h))
                      (mul_add_distrib_r x tm h))
            }
        }
  }

pub theorem trace_transpose
      (n : Nat)
    : (a : Vec (Vec Nat n) n) → Equal Nat (trace n (transpose n n a)) (trace n a) =
  match n {
    Zero ↦ λa. Proved;
    Suc k ↦
      λa.
        match a {
          VCons _ row rest ↦
            match row {
              VCons _ h t ↦
                let
                  column = first_column k k rest;
                  minor = drop_column k k rest;
                  minor_t = transpose k k minor;
                  glued = zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) k (prepend k) t minor_t
                in
                  trans
                    Nat
                    (trace
                      (Suc k)
                      (zip_with
                        Nat
                        (Vec Nat k)
                        (Vec Nat (Suc k))
                        (Suc k)
                        (prepend k)
                        (VCons Nat k h t)
                        (transpose k (Suc k) rest)))
                    (add (trace k (drop_column k k glued)) h)
                    (add (trace k minor) h)
                    (cong
                      (Vec (Vec Nat k) (Suc k))
                      Nat
                      (transpose k (Suc k) rest)
                      (VCons (Vec Nat k) k column minor_t)
                      (λcols.
                        trace
                          (Suc k)
                          (zip_with
                            Nat
                            (Vec Nat k)
                            (Vec Nat (Suc k))
                            (Suc k)
                            (prepend k)
                            (VCons Nat k h t)
                            cols))
                      (transpose_column_split k k rest))
                    (trans
                      Nat
                      (add (trace k (drop_column k k glued)) h)
                      (add (trace k minor_t) h)
                      (add (trace k minor) h)
                      (cong
                        (Vec (Vec Nat k) k)
                        Nat
                        (drop_column k k glued)
                        minor_t
                        (λm. add (trace k m) h)
                        (drop_column_prepend k k t minor_t))
                      (cong
                        Nat
                        Nat
                        (trace k minor_t)
                        (trace k minor)
                        (λs. add s h)
                        (trace_transpose k minor)))
            }
        }
  }

pub theorem trace_identity (n : Nat) : Equal Nat (trace n (identity n)) n =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      let shifted =
        map (Vec Nat k) (Vec Nat (Suc k)) k (prepend_zero k) (identity k)
      in
        trans
          Nat
          (add (trace k (drop_column k k shifted)) (Suc Zero))
          (add (trace k (identity k)) (Suc Zero))
          (Suc k)
          (cong
            (Vec (Vec Nat k) k)
            Nat
            (drop_column k k shifted)
            (identity k)
            (λm. add (trace k m) (Suc Zero))
            (drop_column_prepend_zero k k (identity k)))
          (cong Nat Nat (trace k (identity k)) k (λs. add s (Suc Zero)) (trace_identity k))
  }

pub theorem trace_zero (n : Nat) : Equal Nat (trace n (matrix_zero n n)) Zero =
  let
    zeros = matrix_zero n n;
    scaled = matrix_scale n n Zero zeros
  in
    trans
      Nat
      (trace n zeros)
      (mul Zero (trace n zeros))
      Zero
      (trans
        Nat
        (trace n zeros)
        (trace n scaled)
        (mul Zero (trace n zeros))
        (cong
          (Vec (Vec Nat n) n)
          Nat
          zeros
          scaled
          (trace n)
          (sym (Vec (Vec Nat n) n) scaled zeros (matrix_scale_zero n n zeros)))
        (trace_scale n Zero zeros))
      ((proof zero_l for mul) (trace n zeros))

pub theorem trace_product_comm
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat m) n)
    : Equal Nat (trace m (matrix_product m n m a b)) (trace n (matrix_product n m n b a)) =
  let
    bt = transpose n m b;
    at = transpose m n a;
    swapped = trace n (matrix_product n m n b a)
  in
    trans
      Nat
      (trace m (matrix_product m n m a b))
      (row_dot_sum m n a bt)
      swapped
      (trace_row_dot_sum m n a bt)
      (trans
        Nat
        (row_dot_sum m n a bt)
        (row_dot_sum n m at (transpose m n bt))
        swapped
        (row_dot_sum_transpose m n a bt)
        (trans
          Nat
          (row_dot_sum n m at (transpose m n bt))
          (row_dot_sum n m at b)
          swapped
          (cong
            (Vec (Vec Nat m) n)
            Nat
            (transpose m n bt)
            b
            (row_dot_sum n m at)
            (transpose_invol n m b))
          (trans
            Nat
            (row_dot_sum n m at b)
            (row_dot_sum n m b at)
            swapped
            (row_dot_sum_comm n m at b)
            (sym Nat swapped (row_dot_sum n m b at) (trace_row_dot_sum n m b at)))))

pub theorem trace_transpose_swap
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) b)) =
  let
    bt = transpose m n b;
    at = transpose m n a;
    swapped = matrix_product n m n bt a;
    target = matrix_product n m n at b
  in
    trans
      Nat
      (trace m (matrix_product m n m a bt))
      (trace n swapped)
      (trace n target)
      (trace_product_comm m n a bt)
      (trans
        Nat
        (trace n swapped)
        (trace n (transpose n n swapped))
        (trace n target)
        (sym
          Nat
          (trace n (transpose n n swapped))
          (trace n swapped)
          (trace_transpose n swapped))
        (cong
          (Vec (Vec Nat n) n)
          Nat
          (transpose n n swapped)
          target
          (trace n)
          (trans
            (Vec (Vec Nat n) n)
            (transpose n n swapped)
            (matrix_product n m n at (transpose n m bt))
            target
            (transpose_product n m n bt a)
            (cong
              (Vec (Vec Nat n) m)
              (Vec (Vec Nat n) n)
              (transpose n m bt)
              b
              (λrows. matrix_product n m n at rows)
              (transpose_invol m n b)))))

pub theorem matrix_zero_of_trace_gram_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal Nat (trace m (matrix_product m n m a (transpose m n a))) Zero
      → Equal (Vec (Vec Nat n) m) a (matrix_zero m n) =
  λtrace_zero.
    row_dot_sum_self_zero
      m
      n
      a
      (trans
        Nat
        (row_dot_sum m n a a)
        (trace m (matrix_product m n m a (transpose m n a)))
        Zero
        (sym
          Nat
          (trace m (matrix_product m n m a (transpose m n a)))
          (row_dot_sum m n a a)
          (trans
            Nat
            (trace m (matrix_product m n m a (transpose m n a)))
            (row_dot_sum m n a (transpose n m (transpose m n a)))
            (row_dot_sum m n a a)
            (trace_row_dot_sum m n a (transpose n m (transpose m n a)))
            (cong
              (Vec (Vec Nat n) m)
              Nat
              (transpose n m (transpose m n a))
              a
              (row_dot_sum m n a)
              (transpose_invol m n a))))
        trace_zero)

pub theorem matrix_zero_of_gram_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat m) m) (matrix_product m n m a (transpose m n a)) (matrix_zero m m)
      → Equal (Vec (Vec Nat n) m) a (matrix_zero m n) =
  λgram_zero.
    let gram =
      matrix_product m n m a (transpose m n a)
    in
      matrix_zero_of_trace_gram_zero
        m
        n
        a
        (trans
          Nat
          (trace m gram)
          (trace m (matrix_zero m m))
          Zero
          (cong (Vec (Vec Nat m) m) Nat gram (matrix_zero m m) (trace m) gram_zero)
          (trace_zero m))

pub theorem transpose_gram
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat m) m)
        (transpose m m (matrix_product m n m a (transpose m n a)))
        (matrix_product m n m a (transpose m n a)) =
  trans
    (Vec (Vec Nat m) m)
    (transpose m m (matrix_product m n m a (transpose m n a)))
    (matrix_product m n m (transpose n m (transpose m n a)) (transpose m n a))
    (matrix_product m n m a (transpose m n a))
    (transpose_product m n m a (transpose m n a))
    (cong
      (Vec (Vec Nat n) m)
      (Vec (Vec Nat m) m)
      (transpose n m (transpose m n a))
      a
      (λrows. matrix_product m n m rows (transpose m n a))
      (transpose_invol m n a))

pub theorem matrix_vector_zero_of_gram_vector_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (v : Vec Nat n)
    : Equal
        (Vec Nat n)
        (matrix_vector n n (matrix_product n m n (transpose m n a) a) v)
        (vector_zero n)
      → Equal (Vec Nat m) (matrix_vector m n a v) (vector_zero m) =
  λgram_zero.
    let image =
      matrix_vector m n a v
    in
      vector_zero_of_dot_self_zero
        m
        image
        (trans
          Nat
          (dot m image image)
          (dot n v (matrix_vector n m (transpose m n a) image))
          Zero
          (transpose_adjoint m n a v image)
          (trans
            Nat
            (dot n v (matrix_vector n m (transpose m n a) image))
            (dot n v (vector_zero n))
            Zero
            (cong
              (Vec Nat n)
              Nat
              (matrix_vector n m (transpose m n a) image)
              (vector_zero n)
              (dot n v)
              (trans
                (Vec Nat n)
                (matrix_vector n m (transpose m n a) image)
                (matrix_vector n n (matrix_product n m n (transpose m n a) a) v)
                (vector_zero n)
                (sym
                  (Vec Nat n)
                  (matrix_vector n n (matrix_product n m n (transpose m n a) a) v)
                  (matrix_vector n m (transpose m n a) image)
                  (matrix_vector_product n m n (transpose m n a) a v))
                gram_zero))
            (dot_zero_right n v)))

pub theorem trace_cauchy_schwarz
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Bool
        (leq_nat
          (mul
            (trace m (matrix_product m n m a (transpose m n b)))
            (trace m (matrix_product m n m a (transpose m n b))))
          (mul
            (trace m (matrix_product m n m a (transpose m n a)))
            (trace m (matrix_product m n m b (transpose m n b)))))
        True =
  let
    cross = trace m (matrix_product m n m a (transpose m n b));
    left = trace m (matrix_product m n m a (transpose m n a));
    right = trace m (matrix_product m n m b (transpose m n b));
    flat_a = flatten_rows m n a;
    flat_b = flatten_rows m n b;
    flat_cross = dot (mul n m) flat_a flat_b;
    flat_left = dot (mul n m) flat_a flat_a;
    flat_right = dot (mul n m) flat_b flat_b
  in
    leq_transport
      (mul flat_cross flat_cross)
      (mul cross cross)
      (mul flat_left flat_right)
      (mul left right)
      (cong Nat Nat flat_cross cross (λz. mul z z) (flatten_dot_trace m n a b))
      (trans
        Nat
        (mul flat_left flat_right)
        (mul left flat_right)
        (mul left right)
        (cong Nat Nat flat_left left (λz. mul z flat_right) (flatten_dot_trace m n a a))
        (cong Nat Nat flat_right right (λz. mul left z) (flatten_dot_trace m n b b)))
      (dot_cauchy_schwarz (mul n m) flat_a flat_b)

pub theorem matrix_vector_frobenius_bound
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal Bool
        (leq_nat
          (dot m (matrix_vector m n a x) (matrix_vector m n a x))
          (mul (trace m (matrix_product m n m a (transpose m n a))) (dot n x x)))
        True =
  let
    image = matrix_vector m n a x;
    gram = trace m (matrix_product m n m a (transpose m n a));
    rows = row_dot_sum m n a a;
    length = dot n x x
  in
    leq_transport
      (dot m image image)
      (dot m image image)
      (mul rows length)
      (mul gram length)
      Refl
      (cong
        Nat
        Nat
        rows
        gram
        (λz. mul z length)
        (sym Nat gram rows (trace_gram_row_dot_sum m n a)))
      (matrix_vector_row_bound m n a x)

pub theorem dot_add_self_expand
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Nat
        (dot n (vector_add n xs ys) (vector_add n xs ys))
        (add (add (dot n xs xs) (mul (Suc (Suc Zero)) (dot n xs ys))) (dot n ys ys)) =
  let
    total = vector_add n xs ys;
    left = dot n xs xs;
    cross = dot n xs ys;
    right = dot n ys ys
  in
    trans
      Nat
      (dot n total total)
      (add (dot n xs total) (dot n ys total))
      (add (add left (mul (Suc (Suc Zero)) cross)) right)
      (dot_distrib n xs ys total)
      (trans
        Nat
        (add (dot n xs total) (dot n ys total))
        (add (add left cross) (add cross right))
        (add (add left (mul (Suc (Suc Zero)) cross)) right)
        (trans
          Nat
          (add (dot n xs total) (dot n ys total))
          (add (add left cross) (dot n ys total))
          (add (add left cross) (add cross right))
          (cong
            Nat
            Nat
            (dot n xs total)
            (add left cross)
            (λz. add z (dot n ys total))
            (dot_distrib_right n xs xs ys))
          (cong
            Nat
            Nat
            (dot n ys total)
            (add cross right)
            (add (add left cross))
            (trans
              Nat
              (dot n ys total)
              (add (dot n ys xs) right)
              (add cross right)
              (dot_distrib_right n ys xs ys)
              (cong Nat Nat (dot n ys xs) cross (λz. add z right) (dot_comm n ys xs)))))
        (trans
          Nat
          (add (add left cross) (add cross right))
          (add (add left (add cross cross)) right)
          (add (add left (mul (Suc (Suc Zero)) cross)) right)
          (add_regroup left cross cross right)
          (cong
            Nat
            Nat
            (add cross cross)
            (mul (Suc (Suc Zero)) cross)
            (λz. add (add left z) right)
            (sym
              Nat
              (mul (Suc (Suc Zero)) cross)
              (add cross cross)
              (trans
                Nat
                (mul (Suc (Suc Zero)) cross)
                (add (mul (Suc Zero) cross) cross)
                (add cross cross)
                (mul_suc_left (Suc Zero) cross)
                (cong
                  Nat
                  Nat
                  (mul (Suc Zero) cross)
                  cross
                  (λz. add z cross)
                  ((proof one_l for mul) cross)))))))

theorem matrix_add_assoc_cons
      (k : Nat)
      (n : Nat)
      (arow : Vec Nat n)
      (brow : Vec Nat n)
      (crow : Vec Nat n)
      (arest : Vec (Vec Nat n) k)
      (brest : Vec (Vec Nat n) k)
      (crest : Vec (Vec Nat n) k)
      (rest_eq : Equal
        (Vec (Vec Nat n) k)
        (matrix_add k n (matrix_add k n arest brest) crest)
        (matrix_add k n arest (matrix_add k n brest crest)))
    : Equal
        (Vec (Vec Nat n) (Suc k))
        (matrix_add
          (Suc k)
          n
          (matrix_add
            (Suc k)
            n
            (VCons (Vec Nat n) k arow arest)
            (VCons (Vec Nat n) k brow brest))
          (VCons (Vec Nat n) k crow crest))
        (matrix_add
          (Suc k)
          n
          (VCons (Vec Nat n) k arow arest)
          (matrix_add
            (Suc k)
            n
            (VCons (Vec Nat n) k brow brest)
            (VCons (Vec Nat n) k crow crest))) =
  let
    a = VCons (Vec Nat n) k arow arest;
    b = VCons (Vec Nat n) k brow brest;
    c = VCons (Vec Nat n) k crow crest;
    left_rest = matrix_add k n (matrix_add k n arest brest) crest;
    right_rest = matrix_add k n arest (matrix_add k n brest crest);
    left_row = vector_add n (vector_add n arow brow) crow;
    right_row = vector_add n arow (vector_add n brow crow);
    left_inner = VCons (Vec Nat n) k (vector_add n arow brow) (matrix_add k n arest brest);
    right_inner = VCons (Vec Nat n) k (vector_add n brow crow) (matrix_add k n brest crest);
    left_value = VCons (Vec Nat n) k left_row left_rest;
    middle_value = VCons (Vec Nat n) k right_row left_rest;
    right_value = VCons (Vec Nat n) k right_row right_rest
  in
    trans
      (Vec (Vec Nat n) (Suc k))
      (matrix_add (Suc k) n (matrix_add (Suc k) n a b) c)
      (matrix_add (Suc k) n left_inner c)
      (matrix_add (Suc k) n a (matrix_add (Suc k) n b c))
      (cong
        (Vec (Vec Nat n) (Suc k))
        (Vec (Vec Nat n) (Suc k))
        (matrix_add (Suc k) n a b)
        left_inner
        (λv. matrix_add (Suc k) n v c)
        (matrix_add_cons k n arow brow arest brest))
      (trans
        (Vec (Vec Nat n) (Suc k))
        (matrix_add (Suc k) n left_inner c)
        left_value
        (matrix_add (Suc k) n a (matrix_add (Suc k) n b c))
        (matrix_add_cons k n (vector_add n arow brow) crow (matrix_add k n arest brest) crest)
        (trans
          (Vec (Vec Nat n) (Suc k))
          left_value
          middle_value
          (matrix_add (Suc k) n a (matrix_add (Suc k) n b c))
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            left_row
            right_row
            (λrow. VCons (Vec Nat n) k row left_rest)
            (vector_add_assoc n arow brow crow))
          (trans
            (Vec (Vec Nat n) (Suc k))
            middle_value
            right_value
            (matrix_add (Suc k) n a (matrix_add (Suc k) n b c))
            (cong
              (Vec (Vec Nat n) k)
              (Vec (Vec Nat n) (Suc k))
              left_rest
              right_rest
              (λrest. VCons (Vec Nat n) k right_row rest)
              rest_eq)
            (sym
              (Vec (Vec Nat n) (Suc k))
              (matrix_add (Suc k) n a (matrix_add (Suc k) n b c))
              right_value
              (trans
                (Vec (Vec Nat n) (Suc k))
                (matrix_add (Suc k) n a (matrix_add (Suc k) n b c))
                (matrix_add (Suc k) n a right_inner)
                right_value
                (cong
                  (Vec (Vec Nat n) (Suc k))
                  (Vec (Vec Nat n) (Suc k))
                  (matrix_add (Suc k) n b c)
                  right_inner
                  (λv. matrix_add (Suc k) n a v)
                  (matrix_add_cons k n brow crow brest crest))
                (matrix_add_cons
                  k
                  n
                  arow
                  (vector_add n brow crow)
                  arest
                  (matrix_add k n brest crest)))))))

theorem matrix_add_cons
      (k : Nat)
      (n : Nat)
      (arow : Vec Nat n)
      (brow : Vec Nat n)
      (arest : Vec (Vec Nat n) k)
      (brest : Vec (Vec Nat n) k)
    : Equal
        (Vec (Vec Nat n) (Suc k))
        (matrix_add (Suc k) n (VCons (Vec Nat n) k arow arest) (VCons (Vec Nat n) k brow brest))
        (VCons (Vec Nat n) k (vector_add n arow brow) (matrix_add k n arest brest)) =
  Refl

theorem vector_add_assoc_cons
      (k : Nat)
      (x : Nat)
      (y : Nat)
      (z : Nat)
      (tail_xs : Vec Nat k)
      (tail_ys : Vec Nat k)
      (tail_zs : Vec Nat k)
      (tail_eq : Equal
        (Vec Nat k)
        (vector_add k (vector_add k tail_xs tail_ys) tail_zs)
        (vector_add k tail_xs (vector_add k tail_ys tail_zs)))
    : Equal
        (Vec Nat (Suc k))
        (vector_add
          (Suc k)
          (vector_add (Suc k) (VCons Nat k x tail_xs) (VCons Nat k y tail_ys))
          (VCons Nat k z tail_zs))
        (vector_add
          (Suc k)
          (VCons Nat k x tail_xs)
          (vector_add (Suc k) (VCons Nat k y tail_ys) (VCons Nat k z tail_zs))) =
  let
    xs = VCons Nat k x tail_xs;
    ys = VCons Nat k y tail_ys;
    zs = VCons Nat k z tail_zs;
    left_tail = vector_add k (vector_add k tail_xs tail_ys) tail_zs;
    right_tail = vector_add k tail_xs (vector_add k tail_ys tail_zs);
    left_inner = VCons Nat k (add x y) (vector_add k tail_xs tail_ys);
    right_inner = VCons Nat k (add y z) (vector_add k tail_ys tail_zs);
    left_value = VCons Nat k (add (add x y) z) left_tail;
    middle_value = VCons Nat k (add x (add y z)) left_tail;
    right_value = VCons Nat k (add x (add y z)) right_tail
  in
    trans
      (Vec Nat (Suc k))
      (vector_add (Suc k) (vector_add (Suc k) xs ys) zs)
      (vector_add (Suc k) left_inner zs)
      (vector_add (Suc k) xs (vector_add (Suc k) ys zs))
      (cong
        (Vec Nat (Suc k))
        (Vec Nat (Suc k))
        (vector_add (Suc k) xs ys)
        left_inner
        (λv. vector_add (Suc k) v zs)
        (vector_add_cons k x y tail_xs tail_ys))
      (trans
        (Vec Nat (Suc k))
        (vector_add (Suc k) left_inner zs)
        left_value
        (vector_add (Suc k) xs (vector_add (Suc k) ys zs))
        (vector_add_cons k (add x y) z (vector_add k tail_xs tail_ys) tail_zs)
        (trans
          (Vec Nat (Suc k))
          left_value
          middle_value
          (vector_add (Suc k) xs (vector_add (Suc k) ys zs))
          (cong
            Nat
            (Vec Nat (Suc k))
            (add (add x y) z)
            (add x (add y z))
            (λv. VCons Nat k v left_tail)
            (sym Nat (add x (add y z)) (add (add x y) z) ((proof assoc for add) x y z)))
          (trans
            (Vec Nat (Suc k))
            middle_value
            right_value
            (vector_add (Suc k) xs (vector_add (Suc k) ys zs))
            (cong
              (Vec Nat k)
              (Vec Nat (Suc k))
              left_tail
              right_tail
              (λtail. VCons Nat k (add x (add y z)) tail)
              tail_eq)
            (sym
              (Vec Nat (Suc k))
              (vector_add (Suc k) xs (vector_add (Suc k) ys zs))
              right_value
              (trans
                (Vec Nat (Suc k))
                (vector_add (Suc k) xs (vector_add (Suc k) ys zs))
                (vector_add (Suc k) xs right_inner)
                right_value
                (cong
                  (Vec Nat (Suc k))
                  (Vec Nat (Suc k))
                  (vector_add (Suc k) ys zs)
                  right_inner
                  (λv. vector_add (Suc k) xs v)
                  (vector_add_cons k y z tail_ys tail_zs))
                (vector_add_cons k x (add y z) tail_xs (vector_add k tail_ys tail_zs)))))))

theorem vector_add_cons
      (k : Nat) (x : Nat) (y : Nat) (tail_xs : Vec Nat k) (tail_ys : Vec Nat k)
    : Equal
        (Vec Nat (Suc k))
        (vector_add (Suc k) (VCons Nat k x tail_xs) (VCons Nat k y tail_ys))
        (VCons Nat k (add x y) (vector_add k tail_xs tail_ys)) =
  Refl

theorem vector_cons_eq
      (k : Nat)
      (left_head : Nat)
      (right_head : Nat)
      (left_tail : Vec Nat k)
      (right_tail : Vec Nat k)
      (head_eq : Equal Nat left_head right_head)
      (tail_eq : Equal (Vec Nat k) left_tail right_tail)
    : Equal
        (Vec Nat (Suc k))
        (VCons Nat k left_head left_tail)
        (VCons Nat k right_head right_tail) =
  trans
    (Vec Nat (Suc k))
    (VCons Nat k left_head left_tail)
    (VCons Nat k right_head left_tail)
    (VCons Nat k right_head right_tail)
    (cong Nat (Vec Nat (Suc k)) left_head right_head (λh. VCons Nat k h left_tail) head_eq)
    (cong (Vec Nat k) (Vec Nat (Suc k)) left_tail right_tail (VCons Nat k right_head) tail_eq)

fn prepend (n : Nat) (x : Nat) (column : Vec Nat n) : Vec Nat (Suc n) = VCons Nat n x column

fn prepend_zero (n : Nat) (row : Vec Nat n) : Vec Nat (Suc n) = VCons Nat n Zero row

fn repeat (a : Type) (n : Nat) (x : a) : Vec a n =
  match n {
    Zero ↦ VNil a;
    Suc k ↦ VCons a k x (repeat a k x)
  }

fn dot_with (n : Nat) (row : Vec Nat n) (column : Vec Nat n) : Nat = dot n row column

fn row_product_columns
      (n : Nat) (p : Nat) (row : Vec Nat n) (columns : Vec (Vec Nat n) p)
    : Vec Nat p =
  map (Vec Nat n) Nat p (dot_with n row) columns

fn row_product (n : Nat) (p : Nat) (right : Vec (Vec Nat p) n) (row : Vec Nat n) : Vec Nat p =
  row_product_columns n p row (transpose n p right)

fn row_times_columns
      (n : Nat) (p : Nat) (columns : Vec (Vec Nat n) p) (row : Vec Nat n)
    : Vec Nat p =
  row_product_columns n p row columns

fn row_dot_sum (m : Nat) (n : Nat) : Vec (Vec Nat n) m → Vec (Vec Nat n) m → Nat =
  match m {
    Zero ↦ λleft. λright. Zero;
    Suc k ↦
      λleft.
        λright.
          match left {
            VCons _ lrow lrest ↦
              match right {
                VCons _ rrow rrest ↦ add (row_dot_sum k n lrest rrest) (dot n lrow rrow)
              }
          }
  }

theorem trace_row_dot_sum
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (cols : Vec (Vec Nat n) m)
      → Equal Nat
        (trace m (map (Vec Nat n) (Vec Nat m) m (row_times_columns n m cols) a))
        (row_dot_sum m n a cols) =
  match m {
    Zero ↦ λa. λcols. Proved;
    Suc k ↦
      λa.
        λcols.
          match a {
            VCons _ arow rest ↦
              match cols {
                VCons _ c crest ↦
                  let
                    corner = dot n arow c;
                    old_minor =
                      drop_column
                        k
                        k
                        (map
                          (Vec Nat n)
                          (Vec Nat (Suc k))
                          k
                          (row_times_columns n (Suc k) (VCons (Vec Nat n) k c crest))
                          rest);
                    minor = map (Vec Nat n) (Vec Nat k) k (row_times_columns n k crest) rest
                  in
                    trans
                      Nat
                      (add (trace k old_minor) corner)
                      (add (trace k minor) corner)
                      (add (row_dot_sum k n rest crest) corner)
                      (cong
                        (Vec (Vec Nat k) k)
                        Nat
                        old_minor
                        minor
                        (λmm. add (trace k mm) corner)
                        (drop_column_columns_cons k k n c crest rest))
                      (cong
                        Nat
                        Nat
                        (trace k minor)
                        (row_dot_sum k n rest crest)
                        (λs. add s corner)
                        (trace_row_dot_sum k n rest crest))
              }
          }
  }

theorem trace_gram_row_dot_sum
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal Nat (trace m (matrix_product m n m a (transpose m n a))) (row_dot_sum m n a a) =
  trans
    Nat
    (trace m (matrix_product m n m a (transpose m n a)))
    (row_dot_sum m n a (transpose n m (transpose m n a)))
    (row_dot_sum m n a a)
    (trace_row_dot_sum m n a (transpose n m (transpose m n a)))
    (cong
      (Vec (Vec Nat n) m)
      Nat
      (transpose n m (transpose m n a))
      a
      (row_dot_sum m n a)
      (transpose_invol m n a))

theorem matrix_vector_row_bound
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (x : Vec Nat n)
      → Equal Bool
        (leq_nat
          (dot m (matrix_vector m n a x) (matrix_vector m n a x))
          (mul (row_dot_sum m n a a) (dot n x x)))
        True =
  match m {
    Zero ↦
      λa.
        λx.
          J
            (λa2 _.
              Equal
                Bool
                (leq_nat
                  (dot Zero (matrix_vector Zero n a2 x) (matrix_vector Zero n a2 x))
                  (mul (row_dot_sum Zero n a2 a2) (dot n x x)))
                True)
            Proved
            (vec_zero_vnil (Vec Nat n) a);
    Suc k ↦
      λa.
        λx.
          match a {
            VCons _ row rest ↦
              let
                entry = dot n row x;
                length = dot n x x;
                rest_image = dot k (matrix_vector k n rest x) (matrix_vector k n rest x);
                rest_rows = row_dot_sum k n rest rest;
                row_self = dot n row row
              in
                leq_transport
                  (add rest_image (mul entry entry))
                  (add (mul entry entry) rest_image)
                  (add (mul rest_rows length) (mul row_self length))
                  (mul (add rest_rows row_self) length)
                  ((proof comm for add) rest_image (mul entry entry))
                  (sym
                    Nat
                    (mul (add rest_rows row_self) length)
                    (add (mul rest_rows length) (mul row_self length))
                    (mul_add_distrib_l rest_rows row_self length))
                  (leq_nat_add_mono
                    rest_image
                    (mul rest_rows length)
                    (mul entry entry)
                    (mul row_self length)
                    (matrix_vector_row_bound k n rest x)
                    (dot_cauchy_schwarz n row x))
          }
  }

theorem drop_column_columns_cons
      (j : Nat)
      (k : Nat)
      (n : Nat)
      (c : Vec Nat n)
      (crest : Vec (Vec Nat n) k)
      (rows : Vec (Vec Nat n) j)
    : Equal
        (Vec (Vec Nat k) j)
        (drop_column
          j
          k
          (map
            (Vec Nat n)
            (Vec Nat (Suc k))
            j
            (row_times_columns n (Suc k) (VCons (Vec Nat n) k c crest))
            rows))
        (map (Vec Nat n) (Vec Nat k) j (row_times_columns n k crest) rows) =
  match rows {
    VNil ↦ Proved;
    VCons i r rs ↦
      cong
        (Vec (Vec Nat k) i)
        (Vec (Vec Nat k) (Suc i))
        (drop_column
          i
          k
          (map
            (Vec Nat n)
            (Vec Nat (Suc k))
            i
            (row_times_columns n (Suc k) (VCons (Vec Nat n) k c crest))
            rs))
        (map (Vec Nat n) (Vec Nat k) i (row_times_columns n k crest) rs)
        (VCons (Vec Nat k) i (row_product_columns n k r crest))
        (drop_column_columns_cons i k n c crest rs)
  }

theorem row_dot_sum_comm
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (c : Vec (Vec Nat n) m)
      → Equal Nat (row_dot_sum m n a c) (row_dot_sum m n c a) =
  match m {
    Zero ↦ λa. λc. Proved;
    Suc k ↦
      λa.
        λc.
          match a {
            VCons _ r rest ↦
              match c {
                VCons _ s srest ↦
                  trans
                    Nat
                    (add (row_dot_sum k n rest srest) (dot n r s))
                    (add (row_dot_sum k n srest rest) (dot n r s))
                    (add (row_dot_sum k n srest rest) (dot n s r))
                    (cong
                      Nat
                      Nat
                      (row_dot_sum k n rest srest)
                      (row_dot_sum k n srest rest)
                      (λz. add z (dot n r s))
                      (row_dot_sum_comm k n rest srest))
                    (cong
                      Nat
                      Nat
                      (dot n r s)
                      (dot n s r)
                      (add (row_dot_sum k n srest rest))
                      (dot_comm n r s))
              }
          }
  }

theorem row_dot_sum_self_zero
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal Nat (row_dot_sum m n a a) Zero → Equal (Vec (Vec Nat n) m) a (matrix_zero m n) =
  match a {
    VNil ↦ λsum_zero. Proved;
    VCons k row rest ↦
      λsum_zero.
        trans
          (Vec (Vec Nat n) (Suc k))
          (VCons (Vec Nat n) k row rest)
          (VCons (Vec Nat n) k (vector_zero n) rest)
          (VCons (Vec Nat n) k (vector_zero n) (matrix_zero k n))
          (cong
            (Vec Nat n)
            (Vec (Vec Nat n) (Suc k))
            row
            (vector_zero n)
            (λr. VCons (Vec Nat n) k r rest)
            (vector_zero_of_dot_self_zero
              n
              row
              ((proof eq_zero_r for add) (row_dot_sum k n rest rest) (dot n row row) sum_zero)))
          (cong
            (Vec (Vec Nat n) k)
            (Vec (Vec Nat n) (Suc k))
            rest
            (matrix_zero k n)
            (VCons (Vec Nat n) k (vector_zero n))
            (row_dot_sum_self_zero
              k
              n
              rest
              ((proof eq_zero_l for add) (row_dot_sum k n rest rest) (dot n row row) sum_zero)))
  }

theorem dot_zero_width (x : Vec Nat Zero) (y : Vec Nat Zero) : Equal Nat (dot Zero x y) Zero =
  J (λx2 _. Equal Nat (dot Zero x2 y) Zero) Proved (vec_zero_vnil Nat x)

theorem row_dot_sum_zero_width
      (n : Nat) (x : Vec (Vec Nat Zero) n)
    : (y : Vec (Vec Nat Zero) n) → Equal Nat (row_dot_sum n Zero x y) Zero =
  match x {
    VNil ↦ λy. Proved;
    VCons j xrow xrest ↦
      λy.
        match y {
          VCons _ yrow yrest ↦
            trans
              Nat
              (add (row_dot_sum j Zero xrest yrest) (dot Zero xrow yrow))
              (row_dot_sum j Zero xrest yrest)
              Zero
              (cong
                Nat
                Nat
                (dot Zero xrow yrow)
                Zero
                (add (row_dot_sum j Zero xrest yrest))
                (dot_zero_width xrow yrow))
              (row_dot_sum_zero_width j xrest yrest)
        }
  }

theorem row_dot_sum_prepend
      (n : Nat) (k : Nat) (r : Vec Nat n)
    : (s : Vec Nat n)
      → (x : Vec (Vec Nat k) n)
      → (y : Vec (Vec Nat k) n)
      → Equal Nat
        (row_dot_sum
          n
          (Suc k)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) r x)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) s y))
        (add (row_dot_sum n k x y) (dot n r s)) =
  match r {
    VNil ↦ λs. λx. λy. Proved;
    VCons j r0 rt ↦
      λs.
        λx.
          λy.
            match s {
              VCons _ s0 st ↦
                match x {
                  VCons _ x0 xt ↦
                    match y {
                      VCons _ y0 yt ↦
                        let
                          rest = row_dot_sum j k xt yt;
                          tail_dot = dot j rt st;
                          head_mul = mul r0 s0;
                          head_dot = dot k x0 y0
                        in
                          trans
                            Nat
                            (add
                              (row_dot_sum
                                j
                                (Suc k)
                                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) j (prepend k) rt xt)
                                (zip_with
                                  Nat
                                  (Vec Nat k)
                                  (Vec Nat (Suc k))
                                  j
                                  (prepend k)
                                  st
                                  yt))
                              (add head_mul head_dot))
                            (add (add rest tail_dot) (add head_mul head_dot))
                            (add (add rest head_dot) (add head_mul tail_dot))
                            (cong
                              Nat
                              Nat
                              (row_dot_sum
                                j
                                (Suc k)
                                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) j (prepend k) rt xt)
                                (zip_with
                                  Nat
                                  (Vec Nat k)
                                  (Vec Nat (Suc k))
                                  j
                                  (prepend k)
                                  st
                                  yt))
                              (add rest tail_dot)
                              (λz. add z (add head_mul head_dot))
                              (row_dot_sum_prepend j k rt st xt yt))
                            (trans
                              Nat
                              (add (add rest tail_dot) (add head_mul head_dot))
                              (add (add rest head_mul) (add tail_dot head_dot))
                              (add (add rest head_dot) (add head_mul tail_dot))
                              (add_shuffle rest tail_dot head_mul head_dot)
                              (trans
                                Nat
                                (add (add rest head_mul) (add tail_dot head_dot))
                                (add (add rest head_mul) (add head_dot tail_dot))
                                (add (add rest head_dot) (add head_mul tail_dot))
                                (cong
                                  Nat
                                  Nat
                                  (add tail_dot head_dot)
                                  (add head_dot tail_dot)
                                  (add (add rest head_mul))
                                  ((proof comm for add) tail_dot head_dot))
                                (sym
                                  Nat
                                  (add (add rest head_dot) (add head_mul tail_dot))
                                  (add (add rest head_mul) (add head_dot tail_dot))
                                  (add_shuffle rest head_dot head_mul tail_dot))))
                    }
                }
            }
  }

theorem row_dot_sum_transpose
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : (c : Vec (Vec Nat n) m)
      → Equal Nat (row_dot_sum m n a c) (row_dot_sum n m (transpose m n a) (transpose m n c)) =
  match a {
    VNil ↦
      λc.
        sym
          Nat
          (row_dot_sum n Zero (transpose Zero n (VNil (Vec Nat n))) (transpose Zero n c))
          Zero
          (row_dot_sum_zero_width n (transpose Zero n (VNil (Vec Nat n))) (transpose Zero n c));
    VCons k r rest ↦
      λc.
        match c {
          VCons _ s srest ↦
            let
              rest_t = transpose k n rest;
              srest_t = transpose k n srest
            in
              trans
                Nat
                (add (row_dot_sum k n rest srest) (dot n r s))
                (add (row_dot_sum n k rest_t srest_t) (dot n r s))
                (row_dot_sum
                  n
                  (Suc k)
                  (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) r rest_t)
                  (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) s srest_t))
                (cong
                  Nat
                  Nat
                  (row_dot_sum k n rest srest)
                  (row_dot_sum n k rest_t srest_t)
                  (λz. add z (dot n r s))
                  (row_dot_sum_transpose k n rest srest))
                (sym
                  Nat
                  (row_dot_sum
                    n
                    (Suc k)
                    (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) r rest_t)
                    (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) s srest_t))
                  (add (row_dot_sum n k rest_t srest_t) (dot n r s))
                  (row_dot_sum_prepend n k r s rest_t srest_t))
        }
  }

fn prepend_all (p : Nat) (q : Nat) (rest : Vec Nat p) (prefix : Vec Nat q) : Vec Nat (add p q) =
  match prefix {
    VNil ↦ rest;
    VCons k x tail ↦ VCons Nat (add p k) x (prepend_all p k rest tail)
  }

fn flatten_rows (m : Nat) (n : Nat) : Vec (Vec Nat n) m → Vec Nat (mul n m) =
  match m {
    Zero ↦ λrows. VNil Nat;
    Suc k ↦
      λrows.
        match rows {
          VCons _ row rest ↦ prepend_all (mul n k) n (flatten_rows k n rest) row
        }
  }

theorem dot_prepend_all
      (p : Nat) (q : Nat) (rest : Vec Nat p) (rest2 : Vec Nat p) (prefix : Vec Nat q)
    : (prefix2 : Vec Nat q)
      → Equal Nat
        (dot (add p q) (prepend_all p q rest prefix) (prepend_all p q rest2 prefix2))
        (add (dot p rest rest2) (dot q prefix prefix2)) =
  match prefix {
    VNil ↦
      λprefix2.
        sym
          Nat
          (dot p rest rest2)
          (dot p rest (prepend_all p Zero rest2 prefix2))
          (cong
            (Vec Nat Zero)
            Nat
            (VNil Nat)
            prefix2
            (λback. dot p rest (prepend_all p Zero rest2 back))
            (vec_zero_vnil Nat prefix2));
    VCons k x tail ↦
      λprefix2.
        match prefix2 {
          VCons _ y tail2 ↦
            let
              head = mul x y;
              rest_dot = dot p rest rest2;
              tail_dot = dot k tail tail2
            in
              trans
                Nat
                (add
                  head
                  (dot (add p k) (prepend_all p k rest tail) (prepend_all p k rest2 tail2)))
                (add head (add rest_dot tail_dot))
                (add rest_dot (add head tail_dot))
                (cong
                  Nat
                  Nat
                  (dot (add p k) (prepend_all p k rest tail) (prepend_all p k rest2 tail2))
                  (add rest_dot tail_dot)
                  (λz. add head z)
                  (dot_prepend_all p k rest rest2 tail tail2))
                (trans
                  Nat
                  (add head (add rest_dot tail_dot))
                  (add (add head rest_dot) tail_dot)
                  (add rest_dot (add head tail_dot))
                  ((proof assoc for add) head rest_dot tail_dot)
                  (trans
                    Nat
                    (add (add head rest_dot) tail_dot)
                    (add (add rest_dot head) tail_dot)
                    (add rest_dot (add head tail_dot))
                    (cong
                      Nat
                      Nat
                      (add head rest_dot)
                      (add rest_dot head)
                      (λz. add z tail_dot)
                      ((proof comm for add) head rest_dot))
                    (sym
                      Nat
                      (add rest_dot (add head tail_dot))
                      (add (add rest_dot head) tail_dot)
                      ((proof assoc for add) rest_dot head tail_dot))))
        }
  }

theorem flatten_row_dot_sum
      (m : Nat) (n : Nat)
    : (a : Vec (Vec Nat n) m)
      → (b : Vec (Vec Nat n) m)
      → Equal Nat
        (dot (mul n m) (flatten_rows m n a) (flatten_rows m n b))
        (row_dot_sum m n a b) =
  match m {
    Zero ↦ λa. λb. Proved;
    Suc k ↦
      λa.
        λb.
          match a {
            VCons _ arow arest ↦
              match b {
                VCons _ brow brest ↦
                  let row_dot =
                    dot n arow brow
                  in
                    trans
                      Nat
                      (dot
                        (mul n (Suc k))
                        (prepend_all (mul n k) n (flatten_rows k n arest) arow)
                        (prepend_all (mul n k) n (flatten_rows k n brest) brow))
                      (add
                        (dot (mul n k) (flatten_rows k n arest) (flatten_rows k n brest))
                        row_dot)
                      (add (row_dot_sum k n arest brest) row_dot)
                      (dot_prepend_all
                        (mul n k)
                        n
                        (flatten_rows k n arest)
                        (flatten_rows k n brest)
                        arow
                        brow)
                      (cong
                        Nat
                        Nat
                        (dot (mul n k) (flatten_rows k n arest) (flatten_rows k n brest))
                        (row_dot_sum k n arest brest)
                        (λs. add s row_dot)
                        (flatten_row_dot_sum k n arest brest))
              }
          }
  }

theorem flatten_dot_trace
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (dot (mul n m) (flatten_rows m n a) (flatten_rows m n b))
        (trace m (matrix_product m n m a (transpose m n b))) =
  trans
    Nat
    (dot (mul n m) (flatten_rows m n a) (flatten_rows m n b))
    (row_dot_sum m n a b)
    (trace m (matrix_product m n m a (transpose m n b)))
    (flatten_row_dot_sum m n a b)
    (sym
      Nat
      (trace m (matrix_product m n m a (transpose m n b)))
      (row_dot_sum m n a b)
      (trans
        Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (row_dot_sum m n a (transpose n m (transpose m n b)))
        (row_dot_sum m n a b)
        (trace_row_dot_sum m n a (transpose n m (transpose m n b)))
        (cong
          (Vec (Vec Nat n) m)
          Nat
          (transpose n m (transpose m n b))
          b
          (row_dot_sum m n a)
          (transpose_invol m n b))))

theorem swap_middle
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Nat (add (add a b) c) (add (add a c) b) =
  trans
    Nat
    (add (add a b) c)
    (add a (add b c))
    (add (add a c) b)
    (sym Nat (add a (add b c)) (add (add a b) c) ((proof assoc for add) a b c))
    (trans
      Nat
      (add a (add b c))
      (add a (add c b))
      (add (add a c) b)
      (cong Nat Nat (add b c) (add c b) (λz. add a z) ((proof comm for add) b c))
      ((proof assoc for add) a c b))

theorem add_shuffle
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat (add (add a b) (add c d)) (add (add a c) (add b d)) =
  trans
    Nat
    (add (add a b) (add c d))
    (add (add (add a b) c) d)
    (add (add a c) (add b d))
    ((proof assoc for add) (add a b) c d)
    (trans
      Nat
      (add (add (add a b) c) d)
      (add (add (add a c) b) d)
      (add (add a c) (add b d))
      (cong Nat Nat (add (add a b) c) (add (add a c) b) (λz. add z d) (swap_middle a b c))
      (sym
        Nat
        (add (add a c) (add b d))
        (add (add (add a c) b) d)
        ((proof assoc for add) (add a c) b d)))

theorem mul_self_eq_zero (x : Nat) : Equal Nat (mul x x) Zero → Equal Nat x Zero =
  match x {
    Zero ↦ λsquare_zero. Proved;
    Suc j ↦ λsquare_zero. absurd square_zero
  }

theorem dot_two_leq_self_sum
      (n : Nat) (xs : Vec Nat n) (ys : Vec Nat n)
    : Equal Bool
        (leq_nat (add (dot n xs ys) (dot n xs ys)) (add (dot n xs xs) (dot n ys ys)))
        True =
  match xs {
    VNil ↦ Proved;
    VCons k x tail_xs ↦
      match ys {
        VCons _ y tail_ys ↦
          let
            tail_cross = dot k tail_xs tail_ys;
            tail_left = dot k tail_xs tail_xs;
            tail_right = dot k tail_ys tail_ys
          in
            leq_transport
              (add (add (mul x y) (mul x y)) (add tail_cross tail_cross))
              (add (add (mul x y) tail_cross) (add (mul x y) tail_cross))
              (add (add (mul x x) (mul y y)) (add tail_left tail_right))
              (add (add (mul x x) tail_left) (add (mul y y) tail_right))
              (add_shuffle (mul x y) (mul x y) tail_cross tail_cross)
              (add_shuffle (mul x x) (mul y y) tail_left tail_right)
              (leq_nat_add_mono
                (add (mul x y) (mul x y))
                (add (mul x x) (mul y y))
                (add tail_cross tail_cross)
                (add tail_left tail_right)
                (two_mul_leq_squares x y)
                (dot_two_leq_self_sum k tail_xs tail_ys))
      }
  }

theorem two_mul_leq_squares
      (a : Nat)
    : (b : Nat)
      → Equal Bool (leq_nat (add (mul a b) (mul a b)) (add (mul a a) (mul b b))) True =
  match a {
    Zero ↦
      λb.
        leq_transport
          Zero
          (add (mul Zero b) (mul Zero b))
          (add (mul Zero Zero) (mul b b))
          (add (mul Zero Zero) (mul b b))
          (sym
            Nat
            (add (mul Zero b) (mul Zero b))
            Zero
            (cong Nat Nat (mul Zero b) Zero (λz. add z z) ((proof zero_l for mul) b)))
          Refl
          Proved;
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ Proved;
          Suc b2 ↦
            let
              cross = mul a2 b2;
              left_square = mul a2 a2;
              right_square = mul b2 b2;
              cross_step = Suc (add a2 b2);
              left_step = Suc (add a2 a2);
              right_step = Suc (add b2 b2)
            in
              leq_transport
                (add (add cross cross) (add cross_step cross_step))
                (add (mul (Suc a2) (Suc b2)) (mul (Suc a2) (Suc b2)))
                (add (add left_square right_square) (add left_step right_step))
                (add (mul (Suc a2) (Suc a2)) (mul (Suc b2) (Suc b2)))
                (trans
                  Nat
                  (add (add cross cross) (add cross_step cross_step))
                  (add (add cross cross_step) (add cross cross_step))
                  (add (mul (Suc a2) (Suc b2)) (mul (Suc a2) (Suc b2)))
                  (add_shuffle cross cross cross_step cross_step)
                  (cong
                    Nat
                    Nat
                    (add cross cross_step)
                    (mul (Suc a2) (Suc b2))
                    (λz. add z z)
                    (sym
                      Nat
                      (mul (Suc a2) (Suc b2))
                      (add cross cross_step)
                      (mul_suc_suc a2 b2))))
                (trans
                  Nat
                  (add (add left_square right_square) (add left_step right_step))
                  (add (add left_square left_step) (add right_square right_step))
                  (add (mul (Suc a2) (Suc a2)) (mul (Suc b2) (Suc b2)))
                  (add_shuffle left_square right_square left_step right_step)
                  (trans
                    Nat
                    (add (add left_square left_step) (add right_square right_step))
                    (add (mul (Suc a2) (Suc a2)) (add right_square right_step))
                    (add (mul (Suc a2) (Suc a2)) (mul (Suc b2) (Suc b2)))
                    (cong
                      Nat
                      Nat
                      (add left_square left_step)
                      (mul (Suc a2) (Suc a2))
                      (λz. add z (add right_square right_step))
                      (sym
                        Nat
                        (mul (Suc a2) (Suc a2))
                        (add left_square left_step)
                        (mul_suc_suc a2 a2)))
                    (cong
                      Nat
                      Nat
                      (add right_square right_step)
                      (mul (Suc b2) (Suc b2))
                      (λz. add (mul (Suc a2) (Suc a2)) z)
                      (sym
                        Nat
                        (mul (Suc b2) (Suc b2))
                        (add right_square right_step)
                        (mul_suc_suc b2 b2)))))
                (leq_nat_add_mono
                  (add cross cross)
                  (add left_square right_square)
                  (add cross_step cross_step)
                  (add left_step right_step)
                  (two_mul_leq_squares a2 b2)
                  (leq_transport
                    (add cross_step cross_step)
                    (add cross_step cross_step)
                    (add cross_step cross_step)
                    (add left_step right_step)
                    Refl
                    (cong
                      Nat
                      Nat
                      (add (Suc (add a2 b2)) (add a2 b2))
                      (add (Suc (add a2 a2)) (add b2 b2))
                      (λz. Suc z)
                      (trans
                        Nat
                        (add (Suc (add a2 b2)) (add a2 b2))
                        (Suc (add (add a2 b2) (add a2 b2)))
                        (add (Suc (add a2 a2)) (add b2 b2))
                        ((proof suc_l for add) (add a2 b2) (add a2 b2))
                        (trans
                          Nat
                          (Suc (add (add a2 b2) (add a2 b2)))
                          (Suc (add (add a2 a2) (add b2 b2)))
                          (add (Suc (add a2 a2)) (add b2 b2))
                          (cong
                            Nat
                            Nat
                            (add (add a2 b2) (add a2 b2))
                            (add (add a2 a2) (add b2 b2))
                            (λz. Suc z)
                            (add_shuffle a2 b2 a2 b2))
                          (sym
                            Nat
                            (add (Suc (add a2 a2)) (add b2 b2))
                            (Suc (add (add a2 a2) (add b2 b2)))
                            ((proof suc_l for add) (add a2 a2) (add b2 b2))))))
                    ((proof refl for leq_nat) (add cross_step cross_step))))
        }
  }

theorem mul_add_expand
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat
        (mul (add a b) (add c d))
        (add (add (mul a c) (add (mul a d) (mul b c))) (mul b d)) =
  trans
    Nat
    (mul (add a b) (add c d))
    (add (mul a (add c d)) (mul b (add c d)))
    (add (add (mul a c) (add (mul a d) (mul b c))) (mul b d))
    (mul_add_distrib_l a b (add c d))
    (trans
      Nat
      (add (mul a (add c d)) (mul b (add c d)))
      (add (add (mul a c) (mul a d)) (add (mul b c) (mul b d)))
      (add (add (mul a c) (add (mul a d) (mul b c))) (mul b d))
      (trans
        Nat
        (add (mul a (add c d)) (mul b (add c d)))
        (add (add (mul a c) (mul a d)) (mul b (add c d)))
        (add (add (mul a c) (mul a d)) (add (mul b c) (mul b d)))
        (cong
          Nat
          Nat
          (mul a (add c d))
          (add (mul a c) (mul a d))
          (λz. add z (mul b (add c d)))
          (mul_add_distrib_r a c d))
        (cong
          Nat
          Nat
          (mul b (add c d))
          (add (mul b c) (mul b d))
          (λz. add (add (mul a c) (mul a d)) z)
          (mul_add_distrib_r b c d)))
      (add_regroup (mul a c) (mul a d) (mul b c) (mul b d)))

theorem add_regroup
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat (add (add a b) (add c d)) (add (add a (add b c)) d) =
  trans
    Nat
    (add (add a b) (add c d))
    (add (add (add a b) c) d)
    (add (add a (add b c)) d)
    ((proof assoc for add) (add a b) c d)
    (cong
      Nat
      Nat
      (add (add a b) c)
      (add a (add b c))
      (λz. add z d)
      (sym Nat (add a (add b c)) (add (add a b) c) ((proof assoc for add) a b c)))

theorem mul_shuffle
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat (mul (mul a b) (mul c d)) (mul (mul a c) (mul b d)) =
  trans
    Nat
    (mul (mul a b) (mul c d))
    (mul a (mul b (mul c d)))
    (mul (mul a c) (mul b d))
    (sym
      Nat
      (mul a (mul b (mul c d)))
      (mul (mul a b) (mul c d))
      ((proof assoc for mul) a b (mul c d)))
    (trans
      Nat
      (mul a (mul b (mul c d)))
      (mul a (mul c (mul b d)))
      (mul (mul a c) (mul b d))
      (cong
        Nat
        Nat
        (mul b (mul c d))
        (mul c (mul b d))
        (λz. mul a z)
        (trans
          Nat
          (mul b (mul c d))
          (mul (mul b c) d)
          (mul c (mul b d))
          ((proof assoc for mul) b c d)
          (trans
            Nat
            (mul (mul b c) d)
            (mul (mul c b) d)
            (mul c (mul b d))
            (cong Nat Nat (mul b c) (mul c b) (λz. mul z d) ((proof comm for mul) b c))
            (sym Nat (mul c (mul b d)) (mul (mul c b) d) ((proof assoc for mul) c b d)))))
      ((proof assoc for mul) a c (mul b d)))

theorem mul_suc_suc
      (a : Nat) (b : Nat)
    : Equal Nat (mul (Suc a) (Suc b)) (add (mul a b) (Suc (add a b))) =
  cong
    Nat
    Nat
    (add (mul (Suc a) b) a)
    (add (mul a b) (add a b))
    (λz. Suc z)
    (trans
      Nat
      (add (mul (Suc a) b) a)
      (add (add (mul a b) b) a)
      (add (mul a b) (add a b))
      (cong Nat Nat (mul (Suc a) b) (add (mul a b) b) (λz. add z a) (mul_suc_left a b))
      (trans
        Nat
        (add (add (mul a b) b) a)
        (add (mul a b) (add b a))
        (add (mul a b) (add a b))
        (sym
          Nat
          (add (mul a b) (add b a))
          (add (add (mul a b) b) a)
          ((proof assoc for add) (mul a b) b a))
        (cong Nat Nat (add b a) (add a b) (λz. add (mul a b) z) ((proof comm for add) b a))))

theorem mul_suc_left (a : Nat) (b : Nat) : Equal Nat (mul (Suc a) b) (add (mul a b) b) =
  trans
    Nat
    (mul (Suc a) b)
    (add (mul a b) (mul (Suc Zero) b))
    (add (mul a b) b)
    (mul_add_distrib_l a (Suc Zero) b)
    (cong Nat Nat (mul (Suc Zero) b) b (λz. add (mul a b) z) ((proof one_l for mul) b))

theorem leq_transport
      (a : Nat)
      (a2 : Nat)
      (b : Nat)
      (b2 : Nat)
      (left : Equal Nat a a2)
      (right : Equal Nat b b2)
      (bounded : Equal Bool (leq_nat a b) True)
    : Equal Bool (leq_nat a2 b2) True =
  trans
    Bool
    (leq_nat a2 b2)
    (leq_nat a b)
    True
    (trans
      Bool
      (leq_nat a2 b2)
      (leq_nat a b2)
      (leq_nat a b)
      (cong Nat Bool a2 a (λz. leq_nat z b2) (sym Nat a a2 left))
      (cong Nat Bool b2 b (leq_nat a) (sym Nat b b2 right)))
    bounded

theorem transpose_zip_cons_empty
      (k : Nat)
    : Equal
        (Vec (Vec Nat Zero) (Suc k))
        (transpose
          Zero
          (Suc k)
          (zip_with
            Nat
            (Vec Nat k)
            (Vec Nat (Suc k))
            Zero
            (prepend k)
            (VNil Nat)
            (VNil (Vec Nat k))))
        (VCons (Vec Nat Zero) k (VNil Nat) (transpose Zero k (VNil (Vec Nat k)))) =
  Refl

theorem transpose_zip_cons
      (k : Nat) (n : Nat) (row : Vec Nat n) (columns : Vec (Vec Nat k) n)
    : Equal
        (Vec (Vec Nat n) (Suc k))
        (transpose
          n
          (Suc k)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row columns))
        (VCons (Vec Nat n) k row (transpose n k columns)) =
  match row {
    VNil ↦
      J
        (λcolumns2 _.
          Equal
            (Vec (Vec Nat Zero) (Suc k))
            (transpose
              Zero
              (Suc k)
              (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) Zero (prepend k) (VNil Nat) columns2))
            (VCons (Vec Nat Zero) k (VNil Nat) (transpose Zero k columns2)))
        (transpose_zip_cons_empty k)
        (vec_zero_vnil (Vec Nat k) columns);
    VCons t x rest_row ↦
      match columns {
        VCons _ col rest_columns ↦
          let
            old_tail =
              transpose
                t
                (Suc k)
                (zip_with
                  Nat
                  (Vec Nat k)
                  (Vec Nat (Suc k))
                  t
                  (prepend k)
                  rest_row
                  rest_columns);
            new_tail = VCons (Vec Nat t) k rest_row (transpose t k rest_columns);
            head_column = VCons Nat k x col
          in
            cong
              (Vec (Vec Nat t) (Suc k))
              (Vec (Vec Nat (Suc t)) (Suc k))
              old_tail
              new_tail
              (λtail.
                zip_with Nat (Vec Nat t) (Vec Nat (Suc t)) (Suc k) (prepend t) head_column tail)
              (transpose_zip_cons k t rest_row rest_columns)
      }
  }

theorem transpose_zero_repeat
      (n : Nat)
    : Equal
        (Vec (Vec Nat n) Zero)
        (transpose n Zero (repeat (Vec Nat Zero) n (VNil Nat)))
        (VNil (Vec Nat n)) =
  match n {
    Zero ↦ Proved;
    Suc k ↦ Proved
  }

theorem dot_one_head
      (n : Nat) (x : Nat) (tail : Vec Nat n)
    : Equal Nat
        (dot (Suc n) (VCons Nat n (Suc Zero) (repeat Nat n Zero)) (VCons Nat n x tail))
        x =
  trans
    Nat
    (add (mul (Suc Zero) x) (dot n (repeat Nat n Zero) tail))
    (add x (dot n (repeat Nat n Zero) tail))
    x
    (cong
      Nat
      Nat
      (mul (Suc Zero) x)
      x
      (λv. add v (dot n (repeat Nat n Zero) tail))
      ((proof one_l for mul) x))
    (cong Nat Nat (dot n (repeat Nat n Zero) tail) Zero (add x) (dot_zero_left n tail))

theorem dot_zero_prefix
      (n : Nat) (x : Nat) (row : Vec Nat n) (tail : Vec Nat n)
    : Equal Nat (dot (Suc n) (VCons Nat n Zero row) (VCons Nat n x tail)) (dot n row tail) =
  trans
    Nat
    (add (mul Zero x) (dot n row tail))
    (add Zero (dot n row tail))
    (dot n row tail)
    (cong Nat Nat (mul Zero x) Zero (λv. add v (dot n row tail)) ((proof zero_l for mul) x))
    ((proof zero_l for add) (dot n row tail))

theorem matrix_vector_zero_prefix
      (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m) (x : Nat) (tail : Vec Nat n)
    : Equal
        (Vec Nat m)
        (matrix_vector
          m
          (Suc n)
          (map (Vec Nat n) (Vec Nat (Suc n)) m (prepend_zero n) rows)
          (VCons Nat n x tail))
        (matrix_vector m n rows tail) =
  match rows {
    VNil ↦ Proved;
    VCons k row rest ↦
      let
        left_tail =
          matrix_vector
            k
            (Suc n)
            (map (Vec Nat n) (Vec Nat (Suc n)) k (prepend_zero n) rest)
            (VCons Nat n x tail);
        right_tail = matrix_vector k n rest tail;
        old_head = dot (Suc n) (VCons Nat n Zero row) (VCons Nat n x tail);
        new_head = dot n row tail
      in
        trans
          (Vec Nat (Suc k))
          (VCons Nat k old_head left_tail)
          (VCons Nat k new_head left_tail)
          (VCons Nat k new_head right_tail)
          (cong
            Nat
            (Vec Nat (Suc k))
            old_head
            new_head
            (λv. VCons Nat k v left_tail)
            (dot_zero_prefix n x row tail))
          (cong
            (Vec Nat k)
            (Vec Nat (Suc k))
            left_tail
            right_tail
            (VCons Nat k new_head)
            (matrix_vector_zero_prefix k n rest x tail))
  }

theorem transpose_zero_prefix_rows
      (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat m) (Suc n))
        (transpose m (Suc n) (map (Vec Nat n) (Vec Nat (Suc n)) m (prepend_zero n) rows))
        (VCons (Vec Nat m) n (repeat Nat m Zero) (transpose m n rows)) =
  match rows {
    VNil ↦ Refl;
    VCons k row rest ↦
      let
        old_tail =
          transpose k (Suc n) (map (Vec Nat n) (Vec Nat (Suc n)) k (prepend_zero n) rest);
        new_tail = VCons (Vec Nat k) n (repeat Nat k Zero) (transpose k n rest);
        head_row = VCons Nat n Zero row
      in
        cong
          (Vec (Vec Nat k) (Suc n))
          (Vec (Vec Nat (Suc k)) (Suc n))
          old_tail
          new_tail
          (λtail. zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) (Suc n) (prepend k) head_row tail)
          (transpose_zero_prefix_rows k n rest)
  }

theorem zip_zero_map
      (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat (Suc n)) m)
        (zip_with Nat (Vec Nat n) (Vec Nat (Suc n)) m (prepend n) (repeat Nat m Zero) rows)
        (map (Vec Nat n) (Vec Nat (Suc n)) m (prepend_zero n) rows) =
  match rows {
    VNil ↦ Proved;
    VCons k row rest ↦
      cong
        (Vec (Vec Nat (Suc n)) k)
        (Vec (Vec Nat (Suc n)) (Suc k))
        (zip_with Nat (Vec Nat n) (Vec Nat (Suc n)) k (prepend n) (repeat Nat k Zero) rest)
        (map (Vec Nat n) (Vec Nat (Suc n)) k (prepend_zero n) rest)
        (VCons (Vec Nat (Suc n)) k (VCons Nat n Zero row))
        (zip_zero_map k n rest)
  }

theorem map_cong
      (a : Type)
      (b : Type)
      (n : Nat)
      (f : a → b)
      (g : a → b)
      (agree : (x : a) → Equal b (f x) (g x))
      (xs : Vec a n)
    : Equal (Vec b n) (map a b n f xs) (map a b n g xs) =
  match xs {
    VNil ↦ Proved;
    VCons k x tail ↦
      let
        ltail = map a b k f tail;
        rtail = map a b k g tail
      in
        trans
          (Vec b (Suc k))
          (VCons b k (f x) ltail)
          (VCons b k (g x) ltail)
          (VCons b k (g x) rtail)
          (cong b (Vec b (Suc k)) (f x) (g x) (λv. VCons b k v ltail) (agree x))
          (cong
            (Vec b k)
            (Vec b (Suc k))
            ltail
            rtail
            (VCons b k (g x))
            (map_cong a b k f g agree tail))
  }

theorem map_repeat
      (a : Type) (b : Type) (n : Nat) (f : a → b) (x : a)
    : Equal (Vec b n) (map a b n f (repeat a n x)) (repeat b n (f x)) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      cong
        (Vec b k)
        (Vec b (Suc k))
        (map a b k f (repeat a k x))
        (repeat b k (f x))
        (VCons b k (f x))
        (map_repeat a b k f x)
  }

theorem row_right_identity
      (n : Nat) (row : Vec Nat n)
    : Equal (Vec Nat n) (row_product n n (identity n) row) row =
  let
    cols = transpose n n (identity n);
    f : Vec Nat n → Nat = λcolumn. dot n row column;
    g : Vec Nat n → Nat = λcolumn. dot n column row;
    with_cols = map (Vec Nat n) Nat n f cols;
    with_rows = map (Vec Nat n) Nat n f (identity n);
    reversed = map (Vec Nat n) Nat n g (identity n)
  in
    trans
      (Vec Nat n)
      with_cols
      with_rows
      row
      (cong
        (Vec (Vec Nat n) n)
        (Vec Nat n)
        cols
        (identity n)
        (map (Vec Nat n) Nat n f)
        (transpose_identity n))
      (trans
        (Vec Nat n)
        with_rows
        reversed
        row
        (map_cong (Vec Nat n) Nat n f g (λcol. dot_comm n row col) (identity n))
        (vector_identity n row))

theorem left_head_empty
      (k : Nat)
    : Equal
        (Vec Nat Zero)
        (row_product_columns
          (Suc k)
          Zero
          (VCons Nat k (Suc Zero) (repeat Nat k Zero))
          (zip_with
            Nat
            (Vec Nat k)
            (Vec Nat (Suc k))
            Zero
            (prepend k)
            (VNil Nat)
            (VNil (Vec Nat k))))
        (VNil Nat) =
  Proved

theorem left_head
      (k : Nat) (n : Nat) (row : Vec Nat n) (columns : Vec (Vec Nat k) n)
    : Equal
        (Vec Nat n)
        (row_product_columns
          (Suc k)
          n
          (VCons Nat k (Suc Zero) (repeat Nat k Zero))
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row columns))
        row =
  match row {
    VNil ↦
      J
        (λcs _.
          Equal
            (Vec Nat Zero)
            (row_product_columns
              (Suc k)
              Zero
              (VCons Nat k (Suc Zero) (repeat Nat k Zero))
              (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) Zero (prepend k) (VNil Nat) cs))
            (VNil Nat))
        (left_head_empty k)
        (vec_zero_vnil (Vec Nat k) columns);
    VCons t x tail_row ↦
      match columns {
        VCons _ col tail_cols ↦
          let
            unit = VCons Nat k (Suc Zero) (repeat Nat k Zero);
            first = dot (Suc k) unit (VCons Nat k x col);
            old_tail =
              row_product_columns
                (Suc k)
                t
                unit
                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) t (prepend k) tail_row tail_cols)
          in
            trans
              (Vec Nat (Suc t))
              (VCons Nat t first old_tail)
              (VCons Nat t x old_tail)
              (VCons Nat t x tail_row)
              (cong
                Nat
                (Vec Nat (Suc t))
                first
                x
                (λv. VCons Nat t v old_tail)
                (dot_one_head k x col))
              (cong
                (Vec Nat t)
                (Vec Nat (Suc t))
                old_tail
                tail_row
                (VCons Nat t x)
                (left_head k t tail_row tail_cols))
      }
  }

theorem zero_prefix_columns
      (k : Nat) (p : Nat) (r : Vec Nat k) (row : Vec Nat p) (columns : Vec (Vec Nat k) p)
    : Equal
        (Vec Nat p)
        (row_product_columns
          (Suc k)
          p
          (VCons Nat k Zero r)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) p (prepend k) row columns))
        (row_product_columns k p r columns) =
  match row {
    VNil ↦
      J
        (λcs _.
          Equal
            (Vec Nat Zero)
            (row_product_columns
              (Suc k)
              Zero
              (VCons Nat k Zero r)
              (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) Zero (prepend k) (VNil Nat) cs))
            (row_product_columns k Zero r cs))
        Proved
        (vec_zero_vnil (Vec Nat k) columns);
    VCons t x tail_row ↦
      match columns {
        VCons _ col tail_cols ↦
          let
            prefixed = VCons Nat k Zero r;
            old_head = dot (Suc k) prefixed (VCons Nat k x col);
            new_head = dot k r col;
            old_tail =
              row_product_columns
                (Suc k)
                t
                prefixed
                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) t (prepend k) tail_row tail_cols);
            new_tail = row_product_columns k t r tail_cols
          in
            trans
              (Vec Nat (Suc t))
              (VCons Nat t old_head old_tail)
              (VCons Nat t new_head old_tail)
              (VCons Nat t new_head new_tail)
              (cong
                Nat
                (Vec Nat (Suc t))
                old_head
                new_head
                (λv. VCons Nat t v old_tail)
                (dot_zero_prefix k x r col))
              (cong
                (Vec Nat t)
                (Vec Nat (Suc t))
                old_tail
                new_tail
                (VCons Nat t new_head)
                (zero_prefix_columns k t r tail_row tail_cols))
      }
  }

theorem left_tail_rows
      (k : Nat)
      (m : Nat)
      (row : Vec Nat m)
      (rest : Vec (Vec Nat m) k)
      (j : Nat)
      (rows : Vec (Vec Nat k) j)
    : Equal
        (Vec (Vec Nat m) j)
        (map
          (Vec Nat (Suc k))
          (Vec Nat m)
          j
          (row_product (Suc k) m (VCons (Vec Nat m) k row rest))
          (map (Vec Nat k) (Vec Nat (Suc k)) j (prepend_zero k) rows))
        (map (Vec Nat k) (Vec Nat m) j (row_product k m rest) rows) =
  match rows {
    VNil ↦ Proved;
    VCons i r more ↦
      let
        whole = VCons (Vec Nat m) k row rest;
        old_head = row_product (Suc k) m whole (VCons Nat k Zero r);
        new_head = row_product k m rest r;
        old_tail =
          map
            (Vec Nat (Suc k))
            (Vec Nat m)
            i
            (row_product (Suc k) m whole)
            (map (Vec Nat k) (Vec Nat (Suc k)) i (prepend_zero k) more);
        new_tail = map (Vec Nat k) (Vec Nat m) i (row_product k m rest) more
      in
        trans
          (Vec (Vec Nat m) (Suc i))
          (VCons (Vec Nat m) i old_head old_tail)
          (VCons (Vec Nat m) i new_head old_tail)
          (VCons (Vec Nat m) i new_head new_tail)
          (cong
            (Vec Nat m)
            (Vec (Vec Nat m) (Suc i))
            old_head
            new_head
            (λv. VCons (Vec Nat m) i v old_tail)
            (zero_prefix_columns k m r row (transpose k m rest)))
          (cong
            (Vec (Vec Nat m) i)
            (Vec (Vec Nat m) (Suc i))
            old_tail
            new_tail
            (VCons (Vec Nat m) i new_head)
            (left_tail_rows k m row rest i more))
  }

theorem columns_empty_row
      (p : Nat) (columns : Vec (Vec Nat Zero) p)
    : Equal (Vec Nat p) (row_product_columns Zero p (VNil Nat) columns) (repeat Nat p Zero) =
  match columns {
    VNil ↦ Proved;
    VCons j col rest ↦
      cong
        (Vec Nat j)
        (Vec Nat (Suc j))
        (row_product_columns Zero j (VNil Nat) rest)
        (repeat Nat j Zero)
        (VCons Nat j Zero)
        (columns_empty_row j rest)
  }

theorem columns_zero_row
      (n : Nat) (q : Nat) (columns : Vec (Vec Nat n) q)
    : Equal
        (Vec Nat q)
        (row_product_columns n q (repeat Nat n Zero) columns)
        (repeat Nat q Zero) =
  match columns {
    VNil ↦ Proved;
    VCons j col rest ↦
      let
        old_head = dot n (repeat Nat n Zero) col;
        old_tail = row_product_columns n j (repeat Nat n Zero) rest;
        zeros = repeat Nat j Zero
      in
        trans
          (Vec Nat (Suc j))
          (VCons Nat j old_head old_tail)
          (VCons Nat j Zero old_tail)
          (VCons Nat j Zero zeros)
          (cong
            Nat
            (Vec Nat (Suc j))
            old_head
            Zero
            (λv. VCons Nat j v old_tail)
            (dot_zero_left n col))
          (cong
            (Vec Nat j)
            (Vec Nat (Suc j))
            old_tail
            zeros
            (VCons Nat j Zero)
            (columns_zero_row n j rest))
  }

theorem zero_columns_row
      (n : Nat) (p : Nat) (row : Vec Nat n)
    : Equal (Vec Nat p) (row_product_columns n p row (matrix_zero p n)) (vector_zero p) =
  match p {
    Zero ↦ Proved;
    Suc j ↦
      vector_cons_eq
        j
        (dot n row (vector_zero n))
        Zero
        (row_product_columns n j row (matrix_zero j n))
        (vector_zero j)
        (dot_zero_right n row)
        (zero_columns_row n j row)
  }

theorem columns_cons
      (k : Nat)
      (p : Nat)
      (x : Nat)
      (rest_row : Vec Nat k)
      (b : Vec Nat p)
      (columns : Vec (Vec Nat k) p)
    : Equal
        (Vec Nat p)
        (row_product_columns
          (Suc k)
          p
          (VCons Nat k x rest_row)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) p (prepend k) b columns))
        (vector_add p (vector_scale p x b) (row_product_columns k p rest_row columns)) =
  match b {
    VNil ↦
      J
        (λcs _.
          Equal
            (Vec Nat Zero)
            (row_product_columns
              (Suc k)
              Zero
              (VCons Nat k x rest_row)
              (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) Zero (prepend k) (VNil Nat) cs))
            (vector_add
              Zero
              (vector_scale Zero x (VNil Nat))
              (row_product_columns k Zero rest_row cs)))
        Proved
        (vec_zero_vnil (Vec Nat k) columns);
    VCons j y tail_b ↦
      match columns {
        VCons _ col tail_cols ↦
          let
            head_value = add (mul x y) (dot k rest_row col);
            old_tail =
              row_product_columns
                (Suc k)
                j
                (VCons Nat k x rest_row)
                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) j (prepend k) tail_b tail_cols);
            new_tail =
              vector_add
                j
                (vector_scale j x tail_b)
                (row_product_columns k j rest_row tail_cols)
          in
            cong
              (Vec Nat j)
              (Vec Nat (Suc j))
              old_tail
              new_tail
              (VCons Nat j head_value)
              (columns_cons k j x rest_row tail_b tail_cols)
      }
  }

theorem columns_scale
      (n : Nat) (q : Nat) (x : Nat) (u : Vec Nat n) (columns : Vec (Vec Nat n) q)
    : Equal
        (Vec Nat q)
        (row_product_columns n q (vector_scale n x u) columns)
        (vector_scale q x (row_product_columns n q u columns)) =
  match columns {
    VNil ↦ Proved;
    VCons j col rest ↦
      let
        old_head = dot n (vector_scale n x u) col;
        new_head = mul x (dot n u col);
        old_tail = row_product_columns n j (vector_scale n x u) rest;
        new_tail = vector_scale j x (row_product_columns n j u rest)
      in
        trans
          (Vec Nat (Suc j))
          (VCons Nat j old_head old_tail)
          (VCons Nat j new_head old_tail)
          (VCons Nat j new_head new_tail)
          (cong
            Nat
            (Vec Nat (Suc j))
            old_head
            new_head
            (λv. VCons Nat j v old_tail)
            (dot_scale n x u col))
          (cong
            (Vec Nat j)
            (Vec Nat (Suc j))
            old_tail
            new_tail
            (VCons Nat j new_head)
            (columns_scale n j x u rest))
  }

theorem columns_scale_right
      (n : Nat) (q : Nat) (x : Nat) (u : Vec Nat n) (columns : Vec (Vec Nat n) q)
    : Equal
        (Vec Nat q)
        (row_product_columns n q u (matrix_scale q n x columns))
        (vector_scale q x (row_product_columns n q u columns)) =
  match columns {
    VNil ↦ Proved;
    VCons j col rest ↦
      let
        old_head = dot n u (vector_scale n x col);
        new_head = mul x (dot n u col);
        old_tail = row_product_columns n j u (matrix_scale j n x rest);
        new_tail = vector_scale j x (row_product_columns n j u rest)
      in
        trans
          (Vec Nat (Suc j))
          (VCons Nat j old_head old_tail)
          (VCons Nat j new_head old_tail)
          (VCons Nat j new_head new_tail)
          (cong
            Nat
            (Vec Nat (Suc j))
            old_head
            new_head
            (λv. VCons Nat j v old_tail)
            (dot_scale_right n x u col))
          (cong
            (Vec Nat j)
            (Vec Nat (Suc j))
            old_tail
            new_tail
            (VCons Nat j new_head)
            (columns_scale_right n j x u rest))
  }

theorem columns_add
      (n : Nat) (q : Nat) (u : Vec Nat n) (v : Vec Nat n) (columns : Vec (Vec Nat n) q)
    : Equal
        (Vec Nat q)
        (row_product_columns n q (vector_add n u v) columns)
        (vector_add q (row_product_columns n q u columns) (row_product_columns n q v columns)) =
  match columns {
    VNil ↦ Proved;
    VCons j col rest ↦
      let
        old_head = dot n (vector_add n u v) col;
        new_head = add (dot n u col) (dot n v col);
        old_tail = row_product_columns n j (vector_add n u v) rest;
        new_tail =
          vector_add j (row_product_columns n j u rest) (row_product_columns n j v rest)
      in
        trans
          (Vec Nat (Suc j))
          (VCons Nat j old_head old_tail)
          (VCons Nat j new_head old_tail)
          (VCons Nat j new_head new_tail)
          (cong
            Nat
            (Vec Nat (Suc j))
            old_head
            new_head
            (λw. VCons Nat j w old_tail)
            (dot_distrib n u v col))
          (cong
            (Vec Nat j)
            (Vec Nat (Suc j))
            old_tail
            new_tail
            (VCons Nat j new_head)
            (columns_add n j u v rest))
  }

theorem row_product_assoc_empty
      (p : Nat) (q : Nat) (c : Vec (Vec Nat q) p)
    : Equal
        (Vec Nat q)
        (row_product p q c (row_product Zero p (VNil (Vec Nat p)) (VNil Nat)))
        (row_product Zero q (VNil (Vec Nat q)) (VNil Nat)) =
  let
    inner = row_product Zero p (VNil (Vec Nat p)) (VNil Nat);
    zeros_p = repeat Nat p Zero;
    cols = transpose p q c;
    rhs = row_product Zero q (VNil (Vec Nat q)) (VNil Nat)
  in
    trans
      (Vec Nat q)
      (row_product_columns p q inner cols)
      (row_product_columns p q zeros_p cols)
      rhs
      (cong
        (Vec Nat p)
        (Vec Nat q)
        inner
        zeros_p
        (λw. row_product_columns p q w cols)
        (columns_empty_row p (transpose Zero p (VNil (Vec Nat p)))))
      (trans
        (Vec Nat q)
        (row_product_columns p q zeros_p cols)
        (repeat Nat q Zero)
        rhs
        (columns_zero_row p q cols)
        (sym
          (Vec Nat q)
          rhs
          (repeat Nat q Zero)
          (columns_empty_row q (transpose Zero q (VNil (Vec Nat q))))))

theorem row_product_assoc
      (n : Nat)
      (p : Nat)
      (q : Nat)
      (a : Vec Nat n)
      (b : Vec (Vec Nat p) n)
      (c : Vec (Vec Nat q) p)
    : Equal
        (Vec Nat q)
        (row_product p q c (row_product n p b a))
        (row_product n q (matrix_product n p q b c) a) =
  match a {
    VNil ↦
      J
        (λbs _.
          Equal
            (Vec Nat q)
            (row_product p q c (row_product Zero p bs (VNil Nat)))
            (row_product Zero q (matrix_product Zero p q bs c) (VNil Nat)))
        (row_product_assoc_empty p q c)
        (vec_zero_vnil (Vec Nat p) b);
    VCons k x tail_a ↦
      match b {
        VCons _ brow tail_b ↦
          let
            cols = transpose p q c;
            scaled = vector_scale p x brow;
            rest_product = row_product k p tail_b tail_a;
            inner =
              row_product (Suc k) p (VCons (Vec Nat p) k brow tail_b) (VCons Nat k x tail_a);
            split = vector_add p scaled rest_product;
            head_image = row_product_columns p q brow cols;
            rest_bc = matrix_product k p q tail_b c;
            step0 = row_product_columns p q inner cols;
            step1 = row_product_columns p q split cols;
            step2 =
              vector_add
                q
                (row_product_columns p q scaled cols)
                (row_product_columns p q rest_product cols);
            step3 =
              vector_add
                q
                (vector_scale q x head_image)
                (row_product_columns p q rest_product cols);
            step4 = vector_add q (vector_scale q x head_image) (row_product k q rest_bc tail_a);
            goal_rhs =
              row_product
                (Suc k)
                q
                (matrix_product (Suc k) p q (VCons (Vec Nat p) k brow tail_b) c)
                (VCons Nat k x tail_a)
          in
            trans
              (Vec Nat q)
              step0
              step1
              goal_rhs
              (cong
                (Vec Nat p)
                (Vec Nat q)
                inner
                split
                (λw. row_product_columns p q w cols)
                (columns_cons k p x tail_a brow (transpose k p tail_b)))
              (trans
                (Vec Nat q)
                step1
                step2
                goal_rhs
                (columns_add p q scaled rest_product cols)
                (trans
                  (Vec Nat q)
                  step2
                  step3
                  goal_rhs
                  (cong
                    (Vec Nat q)
                    (Vec Nat q)
                    (row_product_columns p q scaled cols)
                    (vector_scale q x head_image)
                    (λw. vector_add q w (row_product_columns p q rest_product cols))
                    (columns_scale p q x brow cols))
                  (trans
                    (Vec Nat q)
                    step3
                    step4
                    goal_rhs
                    (cong
                      (Vec Nat q)
                      (Vec Nat q)
                      (row_product_columns p q rest_product cols)
                      (row_product k q rest_bc tail_a)
                      (vector_add q (vector_scale q x head_image))
                      (row_product_assoc k p q tail_a tail_b c))
                    (sym
                      (Vec Nat q)
                      goal_rhs
                      step4
                      (columns_cons
                        k
                        q
                        x
                        tail_a
                        (row_product p q c brow)
                        (transpose k q rest_bc))))))
      }
  }

theorem dot_row_product_empty
      (p : Nat) (x : Vec Nat p)
    : Equal Nat (dot p (row_product Zero p (VNil (Vec Nat p)) (VNil Nat)) x) Zero =
  let
    inner = row_product Zero p (VNil (Vec Nat p)) (VNil Nat);
    zeros = repeat Nat p Zero
  in
    trans
      Nat
      (dot p inner x)
      (dot p zeros x)
      Zero
      (cong
        (Vec Nat p)
        Nat
        inner
        zeros
        (λw. dot p w x)
        (columns_empty_row p (transpose Zero p (VNil (Vec Nat p)))))
      (dot_zero_left p x)

theorem dot_row_product
      (n : Nat) (p : Nat) (row : Vec Nat n) (b : Vec (Vec Nat p) n) (x : Vec Nat p)
    : Equal Nat (dot p (row_product n p b row) x) (dot n row (matrix_vector n p b x)) =
  match row {
    VNil ↦
      J
        (λbs _.
          Equal
            Nat
            (dot p (row_product Zero p bs (VNil Nat)) x)
            (dot Zero (VNil Nat) (matrix_vector Zero p bs x)))
        (dot_row_product_empty p x)
        (vec_zero_vnil (Vec Nat p) b);
    VCons k y tail_row ↦
      match b {
        VCons _ brow tail_b ↦
          let
            cols = transpose k p tail_b;
            scaled = vector_scale p y brow;
            rest = row_product k p tail_b tail_row;
            inner =
              row_product (Suc k) p (VCons (Vec Nat p) k brow tail_b) (VCons Nat k y tail_row);
            split = vector_add p scaled rest;
            tail_mv = matrix_vector k p tail_b x;
            step0 = dot p inner x;
            step1 = dot p split x;
            step2 = add (dot p scaled x) (dot p rest x);
            step3 = add (mul y (dot p brow x)) (dot p rest x);
            goal = add (mul y (dot p brow x)) (dot k tail_row tail_mv)
          in
            trans
              Nat
              step0
              step1
              goal
              (cong
                (Vec Nat p)
                Nat
                inner
                split
                (λw. dot p w x)
                (columns_cons k p y tail_row brow cols))
              (trans
                Nat
                step1
                step2
                goal
                (dot_distrib p scaled rest x)
                (trans
                  Nat
                  step2
                  step3
                  goal
                  (cong
                    Nat
                    Nat
                    (dot p scaled x)
                    (mul y (dot p brow x))
                    (λv. add v (dot p rest x))
                    (dot_scale p y brow x))
                  (cong
                    Nat
                    Nat
                    (dot p rest x)
                    (dot k tail_row tail_mv)
                    (add (mul y (dot p brow x)))
                    (dot_row_product k p tail_row tail_b x))))
      }
  }

theorem zero_width_repeat
      (p : Nat) (v : Vec (Vec Nat Zero) p)
    : Equal (Vec (Vec Nat Zero) p) (repeat (Vec Nat Zero) p (VNil Nat)) v =
  match v {
    VNil ↦ Proved;
    VCons j col rest ↦
      let zeros =
        repeat (Vec Nat Zero) j (VNil Nat)
      in
        trans
          (Vec (Vec Nat Zero) (Suc j))
          (VCons (Vec Nat Zero) j (VNil Nat) zeros)
          (VCons (Vec Nat Zero) j col zeros)
          (VCons (Vec Nat Zero) j col rest)
          (cong
            (Vec Nat Zero)
            (Vec (Vec Nat Zero) (Suc j))
            (VNil Nat)
            col
            (λh. VCons (Vec Nat Zero) j h zeros)
            (vec_zero_vnil Nat col))
          (cong
            (Vec (Vec Nat Zero) j)
            (Vec (Vec Nat Zero) (Suc j))
            zeros
            rest
            (VCons (Vec Nat Zero) j col)
            (zero_width_repeat j rest))
  }

theorem zip_prepend_map
      (k : Nat)
      (n : Nat)
      (p : Nat)
      (arow : Vec Nat n)
      (at_rest : Vec (Vec Nat k) n)
      (bt : Vec (Vec Nat n) p)
    : Equal
        (Vec (Vec Nat (Suc k)) p)
        (zip_with
          Nat
          (Vec Nat k)
          (Vec Nat (Suc k))
          p
          (prepend k)
          (row_product_columns n p arow bt)
          (map (Vec Nat n) (Vec Nat k) p (row_product n k at_rest) bt))
        (map
          (Vec Nat n)
          (Vec Nat (Suc k))
          p
          (row_product
            n
            (Suc k)
            (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) arow at_rest))
          bt) =
  match bt {
    VNil ↦ Proved;
    VCons j col rest ↦
      let
        zipped = zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) arow at_rest;
        tail_cols = row_product n k at_rest col;
        old_head = VCons Nat k (dot n arow col) tail_cols;
        mid_head = VCons Nat k (dot n col arow) tail_cols;
        new_head = row_product n (Suc k) zipped col;
        old_tail =
          zip_with
            Nat
            (Vec Nat k)
            (Vec Nat (Suc k))
            j
            (prepend k)
            (row_product_columns n j arow rest)
            (map (Vec Nat n) (Vec Nat k) j (row_product n k at_rest) rest);
        new_tail = map (Vec Nat n) (Vec Nat (Suc k)) j (row_product n (Suc k) zipped) rest
      in
        trans
          (Vec (Vec Nat (Suc k)) (Suc j))
          (VCons (Vec Nat (Suc k)) j old_head old_tail)
          (VCons (Vec Nat (Suc k)) j new_head old_tail)
          (VCons (Vec Nat (Suc k)) j new_head new_tail)
          (cong
            (Vec Nat (Suc k))
            (Vec (Vec Nat (Suc k)) (Suc j))
            old_head
            new_head
            (λv. VCons (Vec Nat (Suc k)) j v old_tail)
            (trans
              (Vec Nat (Suc k))
              old_head
              mid_head
              new_head
              (cong
                Nat
                (Vec Nat (Suc k))
                (dot n arow col)
                (dot n col arow)
                (λv. VCons Nat k v tail_cols)
                (dot_comm n arow col))
              (sym
                (Vec Nat (Suc k))
                new_head
                mid_head
                (cong
                  (Vec (Vec Nat n) (Suc k))
                  (Vec Nat (Suc k))
                  (transpose n (Suc k) zipped)
                  (VCons (Vec Nat n) k arow (transpose n k at_rest))
                  (λw. row_product_columns n (Suc k) col w)
                  (transpose_zip_cons k n arow at_rest)))))
          (cong
            (Vec (Vec Nat (Suc k)) j)
            (Vec (Vec Nat (Suc k)) (Suc j))
            old_tail
            new_tail
            (VCons (Vec Nat (Suc k)) j new_head)
            (zip_prepend_map k n j arow at_rest rest))
  }

theorem dot_zero_columns
      (n : Nat) (x : Vec Nat n) (y : Vec Nat Zero)
    : Equal Nat (dot n x (matrix_vector n Zero (repeat (Vec Nat Zero) n (VNil Nat)) y)) Zero =
  match x {
    VNil ↦ Proved;
    VCons k x0 tail ↦
      let rest =
        dot k tail (matrix_vector k Zero (repeat (Vec Nat Zero) k (VNil Nat)) y)
      in
        trans
          Nat
          (add (mul x0 Zero) rest)
          rest
          Zero
          ((proof zero_l for add) rest)
          (dot_zero_columns k tail y)
  }

theorem transpose_cons_image
      (k : Nat)
      (n : Nat)
      (row : Vec Nat n)
      (columns : Vec (Vec Nat k) n)
      (y0 : Nat)
      (ys : Vec Nat k)
    : Equal
        (Vec Nat n)
        (matrix_vector
          n
          (Suc k)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) row columns)
          (VCons Nat k y0 ys))
        (vector_add n (vector_scale n y0 row) (matrix_vector n k columns ys)) =
  match row {
    VNil ↦ Proved;
    VCons j r rest ↦
      match columns {
        VCons _ column tail_columns ↦
          let
            column_dot = dot k column ys;
            old_tail =
              matrix_vector
                j
                (Suc k)
                (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) j (prepend k) rest tail_columns)
                (VCons Nat k y0 ys);
            new_tail = vector_add j (vector_scale j y0 rest) (matrix_vector j k tail_columns ys)
          in
            trans
              (Vec Nat (Suc j))
              (VCons Nat j (add (mul r y0) column_dot) old_tail)
              (VCons Nat j (add (mul y0 r) column_dot) old_tail)
              (VCons Nat j (add (mul y0 r) column_dot) new_tail)
              (cong
                Nat
                (Vec Nat (Suc j))
                (mul r y0)
                (mul y0 r)
                (λv. VCons Nat j (add v column_dot) old_tail)
                ((proof comm for mul) r y0))
              (cong
                (Vec Nat j)
                (Vec Nat (Suc j))
                old_tail
                new_tail
                (VCons Nat j (add (mul y0 r) column_dot))
                (transpose_cons_image k j rest tail_columns y0 ys))
      }
  }

theorem columns_add_right
      (n : Nat) (q : Nat) (row : Vec Nat n) (cs : Vec (Vec Nat n) q) (ds : Vec (Vec Nat n) q)
    : Equal
        (Vec Nat q)
        (row_product_columns n q row (matrix_add q n cs ds))
        (vector_add q (row_product_columns n q row cs) (row_product_columns n q row ds)) =
  match cs {
    VNil ↦ Proved;
    VCons j ccol crest ↦
      match ds {
        VCons _ dcol drest ↦
          let
            old_head = dot n row (vector_add n ccol dcol);
            new_head = add (dot n row ccol) (dot n row dcol);
            old_tail = row_product_columns n j row (matrix_add j n crest drest);
            new_tail =
              vector_add
                j
                (row_product_columns n j row crest)
                (row_product_columns n j row drest)
          in
            trans
              (Vec Nat (Suc j))
              (VCons Nat j old_head old_tail)
              (VCons Nat j new_head old_tail)
              (VCons Nat j new_head new_tail)
              (cong
                Nat
                (Vec Nat (Suc j))
                old_head
                new_head
                (λw. VCons Nat j w old_tail)
                (dot_distrib_right n row ccol dcol))
              (cong
                (Vec Nat j)
                (Vec Nat (Suc j))
                old_tail
                new_tail
                (VCons Nat j new_head)
                (columns_add_right n j row crest drest))
      }
  }

theorem row_product_add
      (n : Nat) (p : Nat) (row : Vec Nat n) (b : Vec (Vec Nat p) n) (c : Vec (Vec Nat p) n)
    : Equal
        (Vec Nat p)
        (row_product n p (matrix_add n p b c) row)
        (vector_add p (row_product n p b row) (row_product n p c row)) =
  trans
    (Vec Nat p)
    (row_product_columns n p row (transpose n p (matrix_add n p b c)))
    (row_product_columns n p row (matrix_add p n (transpose n p b) (transpose n p c)))
    (vector_add
      p
      (row_product_columns n p row (transpose n p b))
      (row_product_columns n p row (transpose n p c)))
    (cong
      (Vec (Vec Nat n) p)
      (Vec Nat p)
      (transpose n p (matrix_add n p b c))
      (matrix_add p n (transpose n p b) (transpose n p c))
      (λt. row_product_columns n p row t)
      (transpose_add n p b c))
    (columns_add_right n p row (transpose n p b) (transpose n p c))

theorem zip_prepend_scale
      (k : Nat) (n : Nat) (x : Nat) (r : Vec Nat n) (t : Vec (Vec Nat k) n)
    : Equal
        (Vec (Vec Nat (Suc k)) n)
        (zip_with
          Nat
          (Vec Nat k)
          (Vec Nat (Suc k))
          n
          (prepend k)
          (vector_scale n x r)
          (matrix_scale n k x t))
        (matrix_scale
          n
          (Suc k)
          x
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) r t)) =
  match r {
    VNil ↦ Proved;
    VCons j h tail_r ↦
      match t {
        VCons _ c tail_t ↦
          cong
            (Vec (Vec Nat (Suc k)) j)
            (Vec (Vec Nat (Suc k)) (Suc j))
            (zip_with
              Nat
              (Vec Nat k)
              (Vec Nat (Suc k))
              j
              (prepend k)
              (vector_scale j x tail_r)
              (matrix_scale j k x tail_t))
            (matrix_scale
              j
              (Suc k)
              x
              (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) j (prepend k) tail_r tail_t))
            (VCons (Vec Nat (Suc k)) j (VCons Nat k (mul x h) (vector_scale k x c)))
            (zip_prepend_scale k j x tail_r tail_t)
      }
  }

theorem zip_prepend_add
      (k : Nat)
      (n : Nat)
      (r1 : Vec Nat n)
      (r2 : Vec Nat n)
      (t1 : Vec (Vec Nat k) n)
      (t2 : Vec (Vec Nat k) n)
    : Equal
        (Vec (Vec Nat (Suc k)) n)
        (zip_with
          Nat
          (Vec Nat k)
          (Vec Nat (Suc k))
          n
          (prepend k)
          (vector_add n r1 r2)
          (matrix_add n k t1 t2))
        (matrix_add
          n
          (Suc k)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) r1 t1)
          (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) n (prepend k) r2 t2)) =
  match r1 {
    VNil ↦ Proved;
    VCons j x1 r1_tail ↦
      match r2 {
        VCons _ x2 r2_tail ↦
          match t1 {
            VCons _ c1 t1_tail ↦
              match t2 {
                VCons _ c2 t2_tail ↦
                  cong
                    (Vec (Vec Nat (Suc k)) j)
                    (Vec (Vec Nat (Suc k)) (Suc j))
                    (zip_with
                      Nat
                      (Vec Nat k)
                      (Vec Nat (Suc k))
                      j
                      (prepend k)
                      (vector_add j r1_tail r2_tail)
                      (matrix_add j k t1_tail t2_tail))
                    (matrix_add
                      j
                      (Suc k)
                      (zip_with Nat (Vec Nat k) (Vec Nat (Suc k)) j (prepend k) r1_tail t1_tail)
                      (zip_with
                        Nat
                        (Vec Nat k)
                        (Vec Nat (Suc k))
                        j
                        (prepend k)
                        r2_tail
                        t2_tail))
                    (VCons (Vec Nat (Suc k)) j (VCons Nat k (add x1 x2) (vector_add k c1 c2)))
                    (zip_prepend_add k j r1_tail r2_tail t1_tail t2_tail)
              }
          }
      }
  }

theorem drop_column_add
      (m : Nat) (n : Nat) (a : Vec (Vec Nat (Suc n)) m) (b : Vec (Vec Nat (Suc n)) m)
    : Equal
        (Vec (Vec Nat n) m)
        (drop_column m n (matrix_add m (Suc n) a b))
        (matrix_add m n (drop_column m n a) (drop_column m n b)) =
  match a {
    VNil ↦ Proved;
    VCons j r rs ↦
      match b {
        VCons _ s ss ↦
          match r {
            VCons _ x xs ↦
              match s {
                VCons _ y ys ↦
                  cong
                    (Vec (Vec Nat n) j)
                    (Vec (Vec Nat n) (Suc j))
                    (drop_column j n (matrix_add j (Suc n) rs ss))
                    (matrix_add j n (drop_column j n rs) (drop_column j n ss))
                    (VCons (Vec Nat n) j (vector_add n xs ys))
                    (drop_column_add j n rs ss)
              }
          }
      }
  }

theorem drop_column_scale
      (m : Nat) (n : Nat) (x : Nat) (a : Vec (Vec Nat (Suc n)) m)
    : Equal
        (Vec (Vec Nat n) m)
        (drop_column m n (matrix_scale m (Suc n) x a))
        (matrix_scale m n x (drop_column m n a)) =
  match a {
    VNil ↦ Proved;
    VCons j r rs ↦
      match r {
        VCons _ h t ↦
          cong
            (Vec (Vec Nat n) j)
            (Vec (Vec Nat n) (Suc j))
            (drop_column j n (matrix_scale j (Suc n) x rs))
            (matrix_scale j n x (drop_column j n rs))
            (VCons (Vec Nat n) j (vector_scale n x t))
            (drop_column_scale j n x rs)
      }
  }

theorem transpose_column_split
      (m : Nat) (n : Nat) (rows : Vec (Vec Nat (Suc n)) m)
    : Equal
        (Vec (Vec Nat m) (Suc n))
        (transpose m (Suc n) rows)
        (VCons (Vec Nat m) n (first_column m n rows) (transpose m n (drop_column m n rows))) =
  match rows {
    VNil ↦ Refl;
    VCons j r rs ↦
      match r {
        VCons _ x xs ↦
          cong
            (Vec (Vec Nat j) (Suc n))
            (Vec (Vec Nat (Suc j)) (Suc n))
            (transpose j (Suc n) rs)
            (VCons (Vec Nat j) n (first_column j n rs) (transpose j n (drop_column j n rs)))
            (λcols.
              zip_with
                Nat
                (Vec Nat j)
                (Vec Nat (Suc j))
                (Suc n)
                (prepend j)
                (VCons Nat n x xs)
                cols)
            (transpose_column_split j n rs)
      }
  }

theorem drop_column_prepend
      (m : Nat) (n : Nat) (col : Vec Nat m) (rows : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat n) m)
        (drop_column m n (zip_with Nat (Vec Nat n) (Vec Nat (Suc n)) m (prepend n) col rows))
        rows =
  match col {
    VNil ↦ vec_zero_vnil (Vec Nat n) rows;
    VCons j x xs ↦
      match rows {
        VCons _ r rs ↦
          cong
            (Vec (Vec Nat n) j)
            (Vec (Vec Nat n) (Suc j))
            (drop_column j n (zip_with Nat (Vec Nat n) (Vec Nat (Suc n)) j (prepend n) xs rs))
            rs
            (VCons (Vec Nat n) j r)
            (drop_column_prepend j n xs rs)
      }
  }

theorem drop_column_prepend_zero
      (m : Nat) (n : Nat) (rows : Vec (Vec Nat n) m)
    : Equal
        (Vec (Vec Nat n) m)
        (drop_column m n (map (Vec Nat n) (Vec Nat (Suc n)) m (prepend_zero n) rows))
        rows =
  match rows {
    VNil ↦ Proved;
    VCons j r rs ↦
      cong
        (Vec (Vec Nat n) j)
        (Vec (Vec Nat n) (Suc j))
        (drop_column j n (map (Vec Nat n) (Vec Nat (Suc n)) j (prepend_zero n) rs))
        rs
        (VCons (Vec Nat n) j r)
        (drop_column_prepend_zero j n rs)
  }

fn drop_column (m : Nat) (n : Nat) (rows : Vec (Vec Nat (Suc n)) m) : Vec (Vec Nat n) m =
  map (Vec Nat (Suc n)) (Vec Nat n) m (row_tail n) rows

fn first_column (m : Nat) (n : Nat) (rows : Vec (Vec Nat (Suc n)) m) : Vec Nat m =
  map (Vec Nat (Suc n)) Nat m (row_head n) rows

fn row_tail (n : Nat) (row : Vec Nat (Suc n)) : Vec Nat n =
  match row {
    VCons _ x rest ↦ rest
  }

fn row_head (n : Nat) (row : Vec Nat (Suc n)) : Nat =
  match row {
    VCons _ x rest ↦ x
  }

theorem vector_add_cancel_cons
      (k : Nat)
      (xs : (Vec Nat (Suc k)))
      (ys : (Vec Nat (Suc k)))
      (zs : (Vec Nat (Suc k)))
      (sum_eq : Equal (Vec Nat (Suc k)) (vector_add (Suc k) xs zs) (vector_add (Suc k) ys zs))
      (tails_cancel : Equal
        (Vec Nat k)
        (vector_add k (vec_tail Nat k xs) (vec_tail Nat k zs))
        (vector_add k (vec_tail Nat k ys) (vec_tail Nat k zs))
        → Equal
        (Vec Nat k)
        (vec_tail Nat k xs)
        (vec_tail Nat k ys))
    : Equal (Vec Nat (Suc k)) xs ys =
  vec_cons_eq_eta
    Nat
    k
    xs
    ys
    (add_cancel_r
      (vec_head Nat k xs)
      (vec_head Nat k ys)
      (vec_head Nat k zs)
      (cong
        (Vec Nat (Suc k))
        Nat
        (VCons
          Nat
          k
          (add (vec_head Nat k xs) (vec_head Nat k zs))
          (vector_add k (vec_tail Nat k xs) (vec_tail Nat k zs)))
        (VCons
          Nat
          k
          (add (vec_head Nat k ys) (vec_head Nat k zs))
          (vector_add k (vec_tail Nat k ys) (vec_tail Nat k zs)))
        (vec_head Nat k)
        (vector_add_cons_sums k xs ys zs sum_eq)))
    (tails_cancel
      (cong
        (Vec Nat (Suc k))
        (Vec Nat k)
        (VCons
          Nat
          k
          (add (vec_head Nat k xs) (vec_head Nat k zs))
          (vector_add k (vec_tail Nat k xs) (vec_tail Nat k zs)))
        (VCons
          Nat
          k
          (add (vec_head Nat k ys) (vec_head Nat k zs))
          (vector_add k (vec_tail Nat k ys) (vec_tail Nat k zs)))
        (vec_tail Nat k)
        (vector_add_cons_sums k xs ys zs sum_eq)))

theorem matrix_add_cancel_cons
      (k : Nat)
      (n : Nat)
      (a : (Vec (Vec Nat n) (Suc k)))
      (b : (Vec (Vec Nat n) (Suc k)))
      (c : (Vec (Vec Nat n) (Suc k)))
      (sum_eq : Equal
        (Vec (Vec Nat n) (Suc k))
        (matrix_add (Suc k) n a c)
        (matrix_add (Suc k) n b c))
      (tails_cancel : Equal
        (Vec (Vec Nat n) k)
        (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k c))
        (matrix_add k n (vec_tail (Vec Nat n) k b) (vec_tail (Vec Nat n) k c))
        → Equal
        (Vec (Vec Nat n) k)
        (vec_tail (Vec Nat n) k a)
        (vec_tail (Vec Nat n) k b))
    : Equal (Vec (Vec Nat n) (Suc k)) a b =
  vec_cons_eq_eta
    (Vec Nat n)
    k
    a
    b
    (vector_add_cancel_right
      n
      (vec_head (Vec Nat n) k a)
      (vec_head (Vec Nat n) k b)
      (vec_head (Vec Nat n) k c)
      (cong
        (Vec (Vec Nat n) (Suc k))
        (Vec Nat n)
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vec_head (Vec Nat n) k a) (vec_head (Vec Nat n) k c))
          (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k c)))
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vec_head (Vec Nat n) k b) (vec_head (Vec Nat n) k c))
          (matrix_add k n (vec_tail (Vec Nat n) k b) (vec_tail (Vec Nat n) k c)))
        (vec_head (Vec Nat n) k)
        (matrix_add_cons_sums k n a b c sum_eq)))
    (tails_cancel
      (cong
        (Vec (Vec Nat n) (Suc k))
        (Vec (Vec Nat n) k)
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vec_head (Vec Nat n) k a) (vec_head (Vec Nat n) k c))
          (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k c)))
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vec_head (Vec Nat n) k b) (vec_head (Vec Nat n) k c))
          (matrix_add k n (vec_tail (Vec Nat n) k b) (vec_tail (Vec Nat n) k c)))
        (vec_tail (Vec Nat n) k)
        (matrix_add_cons_sums k n a b c sum_eq)))

theorem vector_add_eq_zero_cons
      (k : Nat)
      (xs : Vec Nat (Suc k))
      (ys : Vec Nat (Suc k))
      (sum_zero : Equal (Vec Nat (Suc k)) (vector_add (Suc k) xs ys) (vector_zero (Suc k)))
      (tail_zero : Equal
        (Vec Nat k)
        (vector_add k (vec_tail Nat k xs) (vec_tail Nat k ys))
        (vector_zero k)
        → Equal
        (Vec Nat k)
        (vec_tail Nat k xs)
        (vector_zero k))
    : Equal (Vec Nat (Suc k)) xs (vector_zero (Suc k)) =
  let
    head_sum = add (vec_head Nat k xs) (vec_head Nat k ys);
    tail_sum = vector_add k (vec_tail Nat k xs) (vec_tail Nat k ys);
    cons_zero =
      trans
        (Vec Nat (Suc k))
        (VCons Nat k head_sum tail_sum)
        (vector_add (Suc k) xs ys)
        (vector_zero (Suc k))
        (sym
          (Vec Nat (Suc k))
          (vector_add (Suc k) xs ys)
          (VCons Nat k head_sum tail_sum)
          (vector_add_view k xs ys))
        sum_zero
  in
    vec_cons_eq_eta
      Nat
      k
      xs
      (vector_zero (Suc k))
      ((proof eq_zero_l for add)
        (vec_head Nat k xs)
        (vec_head Nat k ys)
        (cong
          (Vec Nat (Suc k))
          Nat
          (VCons Nat k head_sum tail_sum)
          (vector_zero (Suc k))
          (vec_head Nat k)
          cons_zero))
      (tail_zero
        (cong
          (Vec Nat (Suc k))
          (Vec Nat k)
          (VCons Nat k head_sum tail_sum)
          (vector_zero (Suc k))
          (vec_tail Nat k)
          cons_zero))

theorem matrix_add_eq_zero_cons
      (k : Nat)
      (n : Nat)
      (a : Vec (Vec Nat n) (Suc k))
      (b : Vec (Vec Nat n) (Suc k))
      (sum_zero : Equal
        (Vec (Vec Nat n) (Suc k))
        (matrix_add (Suc k) n a b)
        (matrix_zero (Suc k) n))
      (tail_zero : Equal
        (Vec (Vec Nat n) k)
        (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k b))
        (matrix_zero k n)
        → Equal
        (Vec (Vec Nat n) k)
        (vec_tail (Vec Nat n) k a)
        (matrix_zero k n))
    : Equal (Vec (Vec Nat n) (Suc k)) a (matrix_zero (Suc k) n) =
  let
    head_sum = vector_add n (vec_head (Vec Nat n) k a) (vec_head (Vec Nat n) k b);
    tail_sum = matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k b);
    cons_zero =
      trans
        (Vec (Vec Nat n) (Suc k))
        (VCons (Vec Nat n) k head_sum tail_sum)
        (matrix_add (Suc k) n a b)
        (matrix_zero (Suc k) n)
        (sym
          (Vec (Vec Nat n) (Suc k))
          (matrix_add (Suc k) n a b)
          (VCons (Vec Nat n) k head_sum tail_sum)
          (matrix_add_view k n a b))
        sum_zero
  in
    vec_cons_eq_eta
      (Vec Nat n)
      k
      a
      (matrix_zero (Suc k) n)
      (vector_add_eq_zero_left
        n
        (vec_head (Vec Nat n) k a)
        (vec_head (Vec Nat n) k b)
        (cong
          (Vec (Vec Nat n) (Suc k))
          (Vec Nat n)
          (VCons (Vec Nat n) k head_sum tail_sum)
          (matrix_zero (Suc k) n)
          (vec_head (Vec Nat n) k)
          cons_zero))
      (tail_zero
        (cong
          (Vec (Vec Nat n) (Suc k))
          (Vec (Vec Nat n) k)
          (VCons (Vec Nat n) k head_sum tail_sum)
          (matrix_zero (Suc k) n)
          (vec_tail (Vec Nat n) k)
          cons_zero))

theorem vec_zero_length_eq
      (a : Type) (xs : Vec a Zero) (ys : Vec a Zero)
    : Equal (Vec a Zero) xs ys =
  trans
    (Vec a Zero)
    xs
    (VNil a)
    ys
    (sym (Vec a Zero) (VNil a) xs (vec_zero_vnil a xs))
    (vec_zero_vnil a ys)

theorem vec_cons_eq_eta
      (a : Type)
      (k : Nat)
      (xs : Vec a (Suc k))
      (ys : Vec a (Suc k))
      (head_eq : Equal a (vec_head a k xs) (vec_head a k ys))
      (tail_eq : Equal (Vec a k) (vec_tail a k xs) (vec_tail a k ys))
    : Equal (Vec a (Suc k)) xs ys =
  trans
    (Vec a (Suc k))
    xs
    (VCons a k (vec_head a k ys) (vec_tail a k ys))
    ys
    (trans
      (Vec a (Suc k))
      xs
      (VCons a k (vec_head a k xs) (vec_tail a k xs))
      (VCons a k (vec_head a k ys) (vec_tail a k ys))
      (vec_eta a k xs)
      (trans
        (Vec a (Suc k))
        (VCons a k (vec_head a k xs) (vec_tail a k xs))
        (VCons a k (vec_head a k ys) (vec_tail a k xs))
        (VCons a k (vec_head a k ys) (vec_tail a k ys))
        (cong
          a
          (Vec a (Suc k))
          (vec_head a k xs)
          (vec_head a k ys)
          (λh. VCons a k h (vec_tail a k xs))
          head_eq)
        (cong
          (Vec a k)
          (Vec a (Suc k))
          (vec_tail a k xs)
          (vec_tail a k ys)
          (VCons a k (vec_head a k ys))
          tail_eq)))
    (sym (Vec a (Suc k)) ys (VCons a k (vec_head a k ys) (vec_tail a k ys)) (vec_eta a k ys))

fn vec_head (a : Type) (k : Nat) (xs : Vec a (Suc k)) : a =
  match xs {
    VCons _ x rest ↦ x
  }

fn vec_tail (a : Type) (k : Nat) (xs : Vec a (Suc k)) : Vec a k =
  match xs {
    VCons _ x rest ↦ rest
  }

theorem vec_eta
      (a : Type) (k : Nat) (xs : Vec a (Suc k))
    : Equal (Vec a (Suc k)) xs (VCons a k (vec_head a k xs) (vec_tail a k xs)) =
  vec_cons_case_holds a (Suc k) xs

theorem vec_cons_case_holds (a : Type) (n : Nat) (xs : Vec a n) : vec_cons_case a n xs =
  match xs {
    VNil ↦ Proved;
    VCons k x rest ↦ Refl
  }

fn vec_cons_case (a : Type) (n : Nat) : Vec a n → Prop =
  match n {
    Zero ↦ λxs. Top;
    Suc k ↦ λxs. Equal (Vec a (Suc k)) xs (VCons a k (vec_head a k xs) (vec_tail a k xs))
  }

theorem vector_add_view
      (k : Nat) (xs : Vec Nat (Suc k)) (zs : Vec Nat (Suc k))
    : Equal
        (Vec Nat (Suc k))
        (vector_add (Suc k) xs zs)
        (VCons
          Nat
          k
          (add (vec_head Nat k xs) (vec_head Nat k zs))
          (vector_add k (vec_tail Nat k xs) (vec_tail Nat k zs))) =
  trans
    (Vec Nat (Suc k))
    (vector_add (Suc k) xs zs)
    (vector_add (Suc k) (VCons Nat k (vec_head Nat k xs) (vec_tail Nat k xs)) zs)
    (vector_add
      (Suc k)
      (VCons Nat k (vec_head Nat k xs) (vec_tail Nat k xs))
      (VCons Nat k (vec_head Nat k zs) (vec_tail Nat k zs)))
    (cong
      (Vec Nat (Suc k))
      (Vec Nat (Suc k))
      xs
      (VCons Nat k (vec_head Nat k xs) (vec_tail Nat k xs))
      (λrow. vector_add (Suc k) row zs)
      (vec_eta Nat k xs))
    (cong
      (Vec Nat (Suc k))
      (Vec Nat (Suc k))
      zs
      (VCons Nat k (vec_head Nat k zs) (vec_tail Nat k zs))
      (vector_add (Suc k) (VCons Nat k (vec_head Nat k xs) (vec_tail Nat k xs)))
      (vec_eta Nat k zs))

theorem vector_add_cons_sums
      (k : Nat)
      (xs : Vec Nat (Suc k))
      (ys : Vec Nat (Suc k))
      (zs : Vec Nat (Suc k))
      (sum_eq : Equal (Vec Nat (Suc k)) (vector_add (Suc k) xs zs) (vector_add (Suc k) ys zs))
    : Equal
        (Vec Nat (Suc k))
        (VCons
          Nat
          k
          (add (vec_head Nat k xs) (vec_head Nat k zs))
          (vector_add k (vec_tail Nat k xs) (vec_tail Nat k zs)))
        (VCons
          Nat
          k
          (add (vec_head Nat k ys) (vec_head Nat k zs))
          (vector_add k (vec_tail Nat k ys) (vec_tail Nat k zs))) =
  trans
    (Vec Nat (Suc k))
    (VCons
      Nat
      k
      (add (vec_head Nat k xs) (vec_head Nat k zs))
      (vector_add k (vec_tail Nat k xs) (vec_tail Nat k zs)))
    (vector_add (Suc k) xs zs)
    (VCons
      Nat
      k
      (add (vec_head Nat k ys) (vec_head Nat k zs))
      (vector_add k (vec_tail Nat k ys) (vec_tail Nat k zs)))
    (sym
      (Vec Nat (Suc k))
      (vector_add (Suc k) xs zs)
      (VCons
        Nat
        k
        (add (vec_head Nat k xs) (vec_head Nat k zs))
        (vector_add k (vec_tail Nat k xs) (vec_tail Nat k zs)))
      (vector_add_view k xs zs))
    (trans
      (Vec Nat (Suc k))
      (vector_add (Suc k) xs zs)
      (vector_add (Suc k) ys zs)
      (VCons
        Nat
        k
        (add (vec_head Nat k ys) (vec_head Nat k zs))
        (vector_add k (vec_tail Nat k ys) (vec_tail Nat k zs)))
      sum_eq
      (vector_add_view k ys zs))

theorem matrix_add_view
      (k : Nat) (n : Nat) (a : (Vec (Vec Nat n) (Suc k))) (c : (Vec (Vec Nat n) (Suc k)))
    : Equal
        (Vec (Vec Nat n) (Suc k))
        (matrix_add (Suc k) n a c)
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vec_head (Vec Nat n) k a) (vec_head (Vec Nat n) k c))
          (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k c))) =
  trans
    (Vec (Vec Nat n) (Suc k))
    (matrix_add (Suc k) n a c)
    (matrix_add
      (Suc k)
      n
      (VCons (Vec Nat n) k (vec_head (Vec Nat n) k a) (vec_tail (Vec Nat n) k a))
      c)
    (matrix_add
      (Suc k)
      n
      (VCons (Vec Nat n) k (vec_head (Vec Nat n) k a) (vec_tail (Vec Nat n) k a))
      (VCons (Vec Nat n) k (vec_head (Vec Nat n) k c) (vec_tail (Vec Nat n) k c)))
    (cong
      (Vec (Vec Nat n) (Suc k))
      (Vec (Vec Nat n) (Suc k))
      a
      (VCons (Vec Nat n) k (vec_head (Vec Nat n) k a) (vec_tail (Vec Nat n) k a))
      (λrows. matrix_add (Suc k) n rows c)
      (vec_eta (Vec Nat n) k a))
    (cong
      (Vec (Vec Nat n) (Suc k))
      (Vec (Vec Nat n) (Suc k))
      c
      (VCons (Vec Nat n) k (vec_head (Vec Nat n) k c) (vec_tail (Vec Nat n) k c))
      (matrix_add
        (Suc k)
        n
        (VCons (Vec Nat n) k (vec_head (Vec Nat n) k a) (vec_tail (Vec Nat n) k a)))
      (vec_eta (Vec Nat n) k c))

theorem matrix_add_cons_sums
      (k : Nat)
      (n : Nat)
      (a : (Vec (Vec Nat n) (Suc k)))
      (b : (Vec (Vec Nat n) (Suc k)))
      (c : (Vec (Vec Nat n) (Suc k)))
      (sum_eq : Equal
        (Vec (Vec Nat n) (Suc k))
        (matrix_add (Suc k) n a c)
        (matrix_add (Suc k) n b c))
    : Equal
        (Vec (Vec Nat n) (Suc k))
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vec_head (Vec Nat n) k a) (vec_head (Vec Nat n) k c))
          (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k c)))
        (VCons
          (Vec Nat n)
          k
          (vector_add n (vec_head (Vec Nat n) k b) (vec_head (Vec Nat n) k c))
          (matrix_add k n (vec_tail (Vec Nat n) k b) (vec_tail (Vec Nat n) k c))) =
  trans
    (Vec (Vec Nat n) (Suc k))
    (VCons
      (Vec Nat n)
      k
      (vector_add n (vec_head (Vec Nat n) k a) (vec_head (Vec Nat n) k c))
      (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k c)))
    (matrix_add (Suc k) n a c)
    (VCons
      (Vec Nat n)
      k
      (vector_add n (vec_head (Vec Nat n) k b) (vec_head (Vec Nat n) k c))
      (matrix_add k n (vec_tail (Vec Nat n) k b) (vec_tail (Vec Nat n) k c)))
    (sym
      (Vec (Vec Nat n) (Suc k))
      (matrix_add (Suc k) n a c)
      (VCons
        (Vec Nat n)
        k
        (vector_add n (vec_head (Vec Nat n) k a) (vec_head (Vec Nat n) k c))
        (matrix_add k n (vec_tail (Vec Nat n) k a) (vec_tail (Vec Nat n) k c)))
      (matrix_add_view k n a c))
    (trans
      (Vec (Vec Nat n) (Suc k))
      (matrix_add (Suc k) n a c)
      (matrix_add (Suc k) n b c)
      (VCons
        (Vec Nat n)
        k
        (vector_add n (vec_head (Vec Nat n) k b) (vec_head (Vec Nat n) k c))
        (matrix_add k n (vec_tail (Vec Nat n) k b) (vec_tail (Vec Nat n) k c)))
      sum_eq
      (matrix_add_view k n b c))

theorem map_injective
      (a : Type)
      (b : Type)
      (f : a → b)
      (injective : (x : a) → (y : a) → Equal b (f x) (f y) → Equal a x y)
      (n : Nat)
    : (xs : Vec a n)
      → (ys : Vec a n)
      → Equal (Vec b n) (map a b n f xs) (map a b n f ys)
      → Equal (Vec a n) xs ys =
  match n {
    Zero ↦ λxs ys image_eq. vec_zero_length_eq a xs ys;
    Suc j ↦
      λxs ys image_eq.
        let
          left_cons = VCons b j (f (vec_head a j xs)) (map a b j f (vec_tail a j xs));
          right_cons = VCons b j (f (vec_head a j ys)) (map a b j f (vec_tail a j ys));
          cons_eq : Equal (Vec b (Suc j)) left_cons right_cons =
            trans
              (Vec b (Suc j))
              left_cons
              (map a b (Suc j) f xs)
              right_cons
              (sym (Vec b (Suc j)) (map a b (Suc j) f xs) left_cons (map_view a b j f xs))
              (trans
                (Vec b (Suc j))
                (map a b (Suc j) f xs)
                (map a b (Suc j) f ys)
                right_cons
                image_eq
                (map_view a b j f ys))
        in
          vec_cons_eq_eta
            a
            j
            xs
            ys
            (injective
              (vec_head a j xs)
              (vec_head a j ys)
              (cong (Vec b (Suc j)) b left_cons right_cons (vec_head b j) cons_eq))
            (map_injective
              a
              b
              f
              injective
              j
              (vec_tail a j xs)
              (vec_tail a j ys)
              (cong (Vec b (Suc j)) (Vec b j) left_cons right_cons (vec_tail b j) cons_eq))
  }

theorem map_view
      (a : Type) (b : Type) (j : Nat) (f : a → b) (xs : Vec a (Suc j))
    : Equal
        (Vec b (Suc j))
        (map a b (Suc j) f xs)
        (VCons b j (f (vec_head a j xs)) (map a b j f (vec_tail a j xs))) =
  cong
    (Vec a (Suc j))
    (Vec b (Suc j))
    xs
    (VCons a j (vec_head a j xs) (vec_tail a j xs))
    (map a b (Suc j) f)
    (vec_eta a j xs)

theorem mul_cancel_left
      (k : Nat) (x : Nat) (y : Nat)
    : Equal Nat (mul (Suc k) x) (mul (Suc k) y) → Equal Nat x y =
  λproduct_eq.
    (proof cancel_r for mul)
      x
      y
      k
      (trans
        Nat
        (mul x (Suc k))
        (mul (Suc k) x)
        (mul y (Suc k))
        ((proof comm for mul) x (Suc k))
        (trans
          Nat
          (mul (Suc k) x)
          (mul (Suc k) y)
          (mul y (Suc k))
          product_eq
          ((proof comm for mul) (Suc k) y)))
```

## 3. Using it

A one-component vector is a row, a column or both; its dot product has one
contribution. Here the identity has one row containing one.

```ken example
import Data.Vector.Vector (Vec, VNil, VCons)

import Algorithm.LinearAlgebra.NatMatrix (dot, identity)

const one : Nat = Suc Zero

const singleton : Vec Nat one = VCons Nat Zero one (VNil Nat)

theorem singleton_dot : Equal Nat (dot one singleton singleton) one = Proved

theorem singleton_identity
    : Equal
        (Vec (Vec Nat one) one)
        (identity one)
        (VCons (Vec Nat one) Zero singleton (VNil (Vec Nat one))) =
  Refl
```

## 4. Laws & proofs

`dot_comm` transports the right empty vector to `VNil`, then commutes each
paired product and applies the tail induction. `dot_distrib` uses the checked
natural-number distribution law, its induction hypothesis and a private
four-term addition shuffle. The shuffle derives only from checked `add`
associativity and commutativity; it does not add a shared export.

`transpose_invol` proves the column-prepend step then inducts over rows.
`vector_identity` reduces a diagonal head dot to its head value, proves that
zero-prefixed trailing rows ignore the added coordinate, and recurses.
`transpose_identity` inducts on the dimension: transposing the zero-prefixed
trailing rows gives a zero row above the transposed smaller identity, and the
induction hypothesis restores that identity. `matrix_identity_right` uses
this public law to replace the identity's columns by its rows, applies
`dot_comm` pointwise to each right-identity row, and lifts the row proof
across the matrix. `matrix_identity_left` instead selects the
head row with the first unit row and removes the zero-prefixed coordinate
from each trailing row. `matrix_product_assoc` distributes column products
over vector sums and scaling. The public `dot_scale` proof uses the checked
natural-number right-distribution law. `matrix_vector_product` distributes a
row's dot product across the right matrix's column products, then lifts the
result across the left matrix by induction on its rows. `transpose_product`
induces on left rows, lifts its tail hypothesis over prepended columns and
commutes each head dot product to reverse the factor order. Its zero-row case
uses the checked empty-width transport. These are generic, indexed proof terms;
the closed example only illustrates their operations.

`matrix_product_distrib_left` lifts a row's sum through transpose and column
products, then recurses over rows. `matrix_product_distrib_right` uses the
existing column-add proof on each pair of summed left rows.
`matrix_vector_distrib` uses the checked dot distributivity law for each row.
`transpose_add` lifts its tail induction through column prepending, with the
empty-width transport handling zero rows. Right-argument dot distribution,
column addition, row-product addition and the prepend bridge stay private.
These four proofs cover arbitrary indexed matrices, including zero dimensions.

`vector_add_comm` commutes each natural sum and recurses on aligned tails;
`matrix_add_comm` lifts this equality across rows. The associativity proofs
rewrite both nested additions through explicit one-level cons equations before
using `cong` and `trans`: a right-nested `zip_with` stays stuck on its inner
result rather than converting to a `VCons` by itself. `vector_add_assoc` reverses
the checked natural associativity proof with `sym` to match the displayed
left-grouped-to-right-grouped direction; `matrix_add_assoc` lifts the vector
step and recursive row equality. These proofs include zero indices.
Right cancellation for vector addition recurses on the dimension, using
private head and tail views to bring each
sum into cons form. It cancels each head with `add_cancel_r` and combines
head and tail equalities with the private vector eta bridge. Right
cancellation for matrix addition applies the vector law to each head row
and recurses on the remaining rows. Both proofs cover zero dimensions.
The public left-cancellation laws commute each side of their premise with
`vector_add_comm` or `matrix_add_comm`, then apply the corresponding right law
without a helper or second induction.

The left zero-sum laws use the same cons views. For vectors, `add::eq_zero_l`
extracts a zero head and induction extracts a zero tail; the private eta
bridge combines them. For matrices, the vector law extracts a zero head row
and induction handles the remaining rows. The right forms commute the
operands and apply the left laws without a second induction. These laws
also hold for zero dimensions.

Scaling by a successor is injective, entry by entry. The private
`map_injective` lifts an injective entry function through vector `map` by
recursion on the dimension. The private `mul_cancel_left` commutes both
products and applies the public `mul::cancel_r`. `vector_scale_cancel` uses
these steps; `matrix_scale_cancel` uses the vector law as each row's
injectivity. Cancellation by `Zero` would be false: both `[1, 2]` and
`[3, 4]` scale to `[0, 0]` at that factor.

The four scaling laws lift checked Nat arithmetic through each `VCons` head
and recurse on its tail. Scaling a vector sum uses right distribution;
scaling by a sum of factors uses left distribution. Composition reverses
the written Nat associativity proof to match nested scaling, while scaling
by one uses left identity. A private cons-equality bridge combines equal
heads and tails. All four statements also hold for empty vectors.

`vector_zero` repeats the natural zero at each indexed position without
exporting the generic repetition helper. Left addition with the zero vector
uses the checked natural left-zero law at each head; right addition reduces
its right-zero head and transports the tail proof. Scaling by zero uses the
checked natural multiplication left-zero law. The dot-zero law uses the same
checked recursive proof as the zero-row stages, with the new zero-vector name
in its public statement. All four unit laws include empty vectors and
introduce no premise. `dot_zero_right` composes dot commutativity and the
left dot-zero law. Conversely, a vector whose self-dot is zero must be the
zero vector: Nat Arithmetic's `add::eq_zero_l` and `add::eq_zero_r`
isolate the squared head and the tail self-dot; private `mul_self_eq_zero`
discharges the squared head, and `vector_cons_eq` assembles the inductive
result.

`dot_cauchy_schwarz` inducts on the first vector. In the successor case,
expanding both products separates the head, cross and tail terms. The head
terms are equal by rearranging factors; the induction hypothesis bounds the
tail terms. For the cross terms, `dot_two_leq_self_sum` bounds twice the dot
of two scaled tails by the sum of their self-dots. That vector bound lifts the
scalar inequality `two_mul_leq_squares` along the tails. The proof rewrites
the scaled dots with `dot_scale` and `dot_scale_right`, then combines the
three bounds with Nat Order's `leq_nat_add_mono`.

`trace_cauchy_schwarz` flattens each matrix to a vector of length `mul n m`.
The private flattening lemmas express its dot product as a sum of row dots.
`trace_row_dot_sum` and `transpose_invol` identify that sum with the
cross trace, and the same correspondence gives the two self traces.
`leq_transport` carries the vector bound back across these equalities.
Even when the bound is tight on each row, it can be strict for the matrix:
`[[1], [0]]` and `[[0], [1]]` give a squared cross trace of zero and a
self-trace product of one.

`matrix_vector_frobenius_bound` bounds the squared length of the image by
applying `dot_cauchy_schwarz` to each row and the input vector. The private
`matrix_vector_row_bound` adds each row's bound to the tail bound, then
factors out the input's squared length. `trace_gram_row_dot_sum` identifies
the remaining sum of row self-dots with the Gram trace. The proof needs
neither a square matrix nor nonzero dimensions.

`vector_scale_zero_vector` inducts on the written length;
the multiplication head reduces to zero. `matrix_vector_zero` transports
the zero input through `matrix_vector_homogeneous` and zero scaling at both
dimensions. These three zero-annihilation laws need no new helper or premise.
`matrix_zero` repeats the zero vector as every row through the private
`repeat`. `matrix_add_zero_left` lifts the row-level left unit across rows,
`matrix_add_zero_right` composes `matrix_add_comm` with it, and
`matrix_vector_zero_matrix` inducts on the written row count with
`dot_zero_left` at each row. These laws include zero dimensions and need
no new helper or premise. The left product-zero law recurses over the
zero rows, using the existing private `columns_zero_row` to show that
each row product is zero. The right law recurses over the left matrix,
using the private `zero_columns_row` after `transpose_zero` has shown
that the zero right factor has zero columns. `transpose_zero` handles
zero rows with `zero_width_repeat` and the successor with `zip_zero_map`
and the private `map_repeat`; every dimension, including zero, is covered.

`dot_distrib_right` and `dot_scale_right` commute the dot product with
`dot_comm`, apply `dot_distrib` or `dot_scale`, and commute each product
back; with the first-argument laws they make `dot` bilinear.

`matrix_vector_additive` uses `dot_distrib_right` to transport each row's
head, then transports the tail by induction. `matrix_vector_homogeneous`
uses `dot_scale_right` in the same position. The two results
hold for any row and column counts, including zero.

`matrix_scale_distrib`, `matrix_scale_factor_distrib`,
`matrix_scale_compose`, `matrix_scale_one` and `matrix_scale_zero` lift the
corresponding checked vector-scaling proofs over rows. The last of these
sets the factor to zero. In `matrix_scale_zero_matrix`, the input matrix
is zero and the factor is arbitrary. The empty matrix needs no row proof;
for a nonempty matrix, `vector_scale_zero_vector` restores the head row
and the induction hypothesis restores the remaining rows. `transpose_scale`
lifts its tail proof through column prepending; private
`zip_prepend_scale` shows that prepending and row scaling agree.
`matrix_product_scale` lifts the private `columns_scale` head proof over
rows. `matrix_product_scale_right` first uses `transpose_scale` to scale
the columns of its right factor, then applies private
`columns_scale_right`, whose head uses public `dot_scale_right`. Both
product laws include zero dimensions and preserve the factor's position.

`matrix_vector_scale` uses `dot_scale` for each scaled row's head and
lifts the tail induction through `VCons`. It compares empty vectors on
zero rows; no additional proof helper or premise is needed.

The four trace laws induct on the dimension with their square matrices after
the colon, so each successor case sees rows of the successor width.
`trace_add` and `trace_scale` move the minor through the row-wise sum or
scaling with private `drop_column_add` or `drop_column_scale`, apply the
induction hypothesis to the minors and regroup with private `add_shuffle` or
the reversed `mul_add_distrib_r`. `trace_transpose` uses private
`transpose_column_split` to expose the transposed first column. The corner is
unchanged, private `drop_column_prepend` removes the prepended column, and the
hypothesis at the minor closes the step. `trace_identity` drops the zero
column with private `drop_column_prepend_zero`; adding the unit corner on the
right reduces to the successor. All four laws hold at dimension zero and need
no premise. `trace_zero` needs no induction: `matrix_scale_zero` rewrites the
zero matrix as its own scaling by zero, `trace_scale` moves that factor out
of the trace, and the public `proof zero_l for mul` closes `mul Zero` over the
open trace, which does not reduce because `mul` recurses on its second
argument.

The product trace law identifies each product's diagonal with a private sum
of row-wise dot products. Transposing both inputs exchanges the row and
column indices without assuming square factors; `transpose_invol` removes
the double transpose, and `dot_comm` swaps each row's factors before the
final trace correspondence. `trace_transpose` alone cannot exchange the
rectangular dimensions, since it only applies to square results.

`trace_transpose_swap` uses `trace_product_comm` to exchange the factors
and move from the `m`-by-`m` trace to the `n`-by-`n` trace. It applies
`trace_transpose` in reverse to introduce a transpose of that square
product. Then `transpose_product` reverses the product under the
transpose, and `transpose_invol` removes the double transpose of the
second input matrix. Congruence carries the last two steps through
`trace`. The proof needs no new helper and covers zero dimensions.

## 5. Design notes

A matrix is `Vec (Vec Nat n) m`, not a list plus an unchecked width. `transpose`
keeps columns and rows in source order. `identity` places `Suc Zero` on the
diagonal and `Zero` elsewhere. Left identity and product associativity have
distinct generic proofs from right identity. Matrix-vector compatibility and
transposed-product reversal connect the same operations without adding a new
matrix carrier; the row, empty-width and prepend proof stages stay private.
`matrix_add` adds rows with `vector_add`; it neither truncates nor broadcasts,
and the matrix sum laws hold for arbitrary well-typed dimensions. The
vector sum laws supply commutativity, associativity and left and right
cancellation, plus a zero-sum law for each summand. Matrix-vector application also
preserves a sum or scaling in its vector argument;
this differs from adding matrices while keeping the vector fixed. Vector
scaling acts on an indexed sum, distributes a sum of factors, composes
factors and leaves a vector unchanged when its factor is one. The zero
vector is the additive unit on either side, and scaling by zero or dotting
with a zero vector gives zero. Dotting on either side by the zero vector,
scaling the zero vector, and applying any matrix to a zero input all
return the corresponding zero. No nonzero natural component can have a
zero square, so a zero self-dot characterizes the zero vector rather than
merely following from it. Multiplication by a zero matrix likewise returns
a zero matrix on either side, and transposing the zero matrix preserves
zero entries while exchanging its dimensions. The named
`dot_with` helper passes the row's dot product to `map` without a
lambda-headed application in a proof goal. `trace` takes its square matrix
after the colon: matching on the dimension then refines the matrix's type,
which a binder before the colon would not receive. It adds the corner entry
on the right because natural addition recurses on its second argument. A
rational-valued or approximate matrix would require a different statement of
equality and is not implied
by natural-number arithmetic.

## 6. References

- [Matrix multiplication](https://en.wikipedia.org/wiki/Matrix_multiplication)
  — Wikipedia; orientation for inner dimensions, ordered products and identity.
- [Vector space](https://en.wikipedia.org/wiki/Vector_space) — Wikipedia;
  background on operations over scalars, not a claim that `Nat` is a field.

## 7. Trust & derivation

The [contract](../../../../spec/50-stdlib/65-linear-algebra.md) §§1–33 owns
eighty-nine public names across twelve operations and seventy-seven laws. The
[original seed](../../../../conformance/stdlib/linear-algebra/seed-nat-matrix.md),
[distributivity seed](../../../../conformance/stdlib/linear-algebra/seed-matrix-sum-distributivity.md),
[sum-law seed](../../../../conformance/stdlib/linear-algebra/seed-vector-matrix-sum-comm-assoc.md),
[matrix-vector linearity seed](../../../../conformance/stdlib/linear-algebra/seed-matrix-vector-linearity.md)
[transpose adjoint seed](../../../../conformance/stdlib/linear-algebra/seed-transpose-adjoint.md),
[identity symmetry seed](../../../../conformance/stdlib/linear-algebra/seed-identity-symmetric.md)
and [vector-scaling seed](../../../../conformance/stdlib/linear-algebra/seed-vector-scale-action.md),
along with the [zero-vector seed](../../../../conformance/stdlib/linear-algebra/seed-vector-zero-unit.md),
provide finite behavioral clients. The zero-vector seed is authored but not
Ken-checked or officially conformance-run. The module reuses the published
`Data.Vector.Vector` carrier and natural arithmetic. `repeat`, column
prepending, row products and proof bridges remain private. The new
`dot_zero_columns` and `transpose_cons_image` helpers are not public; the
§15 laws `dot_distrib_right` and `dot_scale_right` are public and follow
`dot_scale`. The
`map_repeat` and `zero_columns_row` steps also remain private. The scaling
proof's `vector_cons_eq` also remains private. `vector_zero`,
`vector_add_zero_left`, `vector_add_zero_right`, `vector_scale_zero` and
`dot_zero_left` are public in source order. The §11 laws `dot_zero_right`,
`vector_scale_zero_vector` and `matrix_vector_zero` retain their relative
order. The converse `vector_zero_of_dot_self_zero` follows
`dot_zero_right` directly. `dot_cauchy_schwarz` follows
`vector_zero_of_dot_self_zero` directly; its eight proof helpers stay private
and follow `mul_self_eq_zero`. `matrix_zero` follows `matrix_add`. The §12
laws `matrix_add_zero_left`, `matrix_add_zero_right` and
`matrix_vector_zero_matrix` follow `matrix_vector_zero` in that order.
The three §13 laws `matrix_product_zero_left`,
`matrix_product_zero_right`, and `transpose_zero` follow
`matrix_vector_zero_matrix`. The natural `mul_self_eq_zero` step remains
private, as does the reused `vector_cons_eq`. The two zero-sum steps
are imported from Nat Arithmetic as `add::eq_zero_l` and `add::eq_zero_r`.
`matrix_scale` follows `matrix_zero`. The eight §16 laws follow
`transpose_identity`, with the §26 law `matrix_scale_zero_matrix` immediately
after `matrix_scale_zero`. The two §16 proof helpers stay private.
`matrix_vector_scale` follows `matrix_product_scale_right` as a public law,
uses `dot_scale` for its row step and adds no private helper. `trace` follows
`matrix_scale`, and its public law family follows `matrix_vector_scale`.
`trace_zero` follows `trace_identity` and adds no helper;
`trace_product_comm` follows `trace_zero`, and its nine row-pairing helpers
stay private. `trace_transpose_swap` follows `trace_product_comm` and adds
no helper. The four Gram laws are
`matrix_zero_of_trace_gram_zero`, `matrix_zero_of_gram_zero`,
`transpose_gram` and `matrix_vector_zero_of_gram_vector_zero`. The first
uses `trace_row_dot_sum` and `transpose_invol` to rewrite the Gram trace as
a sum of row self-dots. The private `row_dot_sum_self_zero` splits the zero
sum using the two Nat Arithmetic laws and applies
`vector_zero_of_dot_self_zero` to each row. The second lifts the zero-product
premise through `trace` by congruence and uses `trace_zero` to obtain the
premise of the first law. The third uses `transpose_product` and
`transpose_invol` to prove symmetry of the product. The fourth rewrites its
premise with `matrix_vector_product`, uses `transpose_adjoint` and
`dot_zero_right` to make the self-dot of `a v` zero, and concludes
`a v = 0` with `vector_zero_of_dot_self_zero`. It uses `transpose a × a`,
not `a × transpose a`, and adds no helper. None of the four laws requires a
square input or introduces a Gram operation. After
`matrix_vector_zero_of_gram_vector_zero` come `trace_cauchy_schwarz` and
`matrix_vector_frobenius_bound`. Then `dot_add_self_expand` ends the public
block. It reuses the private `add_regroup` and `mul_suc_left` and adds no
helper. The five flattening and trace correspondence helpers stay private,
as do the two helpers for the Frobenius bound. The trace helpers for the
corner entry, the minor and their transport steps also stay private.
`vector_add_cancel_left` and `vector_add_cancel_right` follow
`vector_add_zero_right` in that order; `matrix_add_cancel_left` and
`matrix_add_cancel_right` follow `matrix_add_zero_right` in that order. The
left laws commute their premise and apply the right law, adding no helper.
The right laws' private projection, cons-view and eta proofs use the public
Nat `add_cancel_r` and cancel each matrix row by the checked vector law.
Each §23 zero-sum pair follows the corresponding right-cancellation law,
left form first. Their
private `vector_add_eq_zero_cons` and `matrix_add_eq_zero_cons` follow
`matrix_add_cancel_cons`. `vector_scale_cancel` follows
`vector_add_eq_zero_right`, and `matrix_scale_cancel` follows
`matrix_add_eq_zero_right`. The scaling proofs' `map_injective`, `map_view`
and `mul_cancel_left` helpers remain private. All seventy-seven laws have
checked bodies.
This package adds no Axiom, postulate, primitive, `Float` or trusted-base
entry; dependencies retain their own trust posture. Root-loaded acceptance
tests check generic imports, closed values and indexed relations,
isolated refused claims, and the exact trusted-identity set. The
indexed-sum package test checks the authored positive client and four
isolated refusals; the matrix-vector linearity test checks its authored
accepted client and isolated refusal. The transpose adjoint test checks
its complete accepted seed, including both independently
computed dot values, and refuses the swapped-input claim. The vector-scaling
seed checks both sides of all four laws against independent values and isolates
a dropped factor. The zero-vector package test checks open law types and
length-two values, then refuses a false scale-zero equality after accepting
a same-form scale-one control. The matrix-vector scale package test checks
the open-dimension law, both closed values at `[9, 21]` and an isolated
same-form false `[3, 7]` claim. The [zero-annihilation
seed](../../../../conformance/stdlib/linear-algebra/seed-zero-annihilation.md)
is authored, not officially conformance-run; its package-owned test checks
all three open laws, fixed nonzero matrix values and the isolated false
same-form `Refl` claim. The [zero-matrix
seed](../../../../conformance/stdlib/linear-algebra/seed-matrix-zero-unit.md)
is authored, not officially conformance-run; its package-owned test checks
all six public-law applications, the closed zero-matrix value, a same-form
accepted control and an isolated false-result refusal. The [product-zero
seed](../../../../conformance/stdlib/linear-algebra/seed-matrix-product-zero.md)
is authored, not officially conformance-run. Its package test checks three
open law types and closed product and transpose applications, then accepts
a same-form zero-factor control before refusing a false identity-factor
result. The dot-self-zero package test checks the public generic law, the
zero and nonzero closed controls, two isolated false Nat premises and the
three private import boundaries. The right-linearity package test checks
both public generic law types, transparent ownership and exact
trusted-identity preservation. Its closed conformance client is separate;
this package test does not execute that client. The
[trace seed](../../../../conformance/stdlib/linear-algebra/seed-matrix-trace.md)
is authored, not officially conformance-run; its package test checks the
four open law types, the closed 3 × 3 values and both isolated
refusals. The [trace-zero seed][trace-zero-seed] is authored, not officially
conformance-run. Its package test checks the open law and closed trace
values, then isolates three false claims that the trace of the zero matrix
is the dimension. The trace-product-commutation seed is authored but not
officially conformance-run; `cat_linear_algebra_trace_product_comm` applies
its generic law, checks rectangular and square trace and product values,
and isolates the false square product-equality claim. The matrix package
test also checks generic and closed right-cancellation clients, both
zero-dimensional cases, the exact trusted-identity set and an isolated
false sum premise. The package test for the [left-cancellation
seed][left-cancel-seed] checks both open laws, the closed shared-summand rows,
the unshared-sum controls and the isolated refusals r1–r7. The
[scale-cancellation seed](../../../../conformance/stdlib/linear-algebra/seed-scale-cancel.md)
states generic successor-factor applications and contrasts inhabited
factor-zero premises with false conclusions. The matrix package test checks
both generic scale-cancellation laws, factor-two values, empty vectors,
private-helper imports and the exact trusted-identity set; it refuses the
same-form factor-zero vector and matrix claims on fresh accepted prefixes.
The [Gram trace seed][gram-seed] checks the trace boundary on zero and
one-entry inputs, a rectangular zero input, and symmetry of the Gram product
of a non-symmetric matrix. The package test checks these clients and their
isolated refusals. The [Gram kernel seed][gram-kernel-seed] is authored,
not officially conformance-run. Its package test checks an open client and
closed counterexample controls, then isolates the compute-only refusals
and the false claim that the input vector is zero. The
[Gram zero seed][gram-zero-seed] is authored, not officially conformance-run.
Its package test checks the open zero-product implication, both compute-only
refusals, and the arbitrary-product twin with checked counterexample controls.
The [zero-matrix scaling seed][scale-zero-matrix-seed] checks the law with
an open row count and contrasts the scaled identity with the zero matrix.
The matrix package test checks these clients and their isolated refusals.
The [Cauchy–Schwarz seed][cauchy-schwarz-seed] applies the law to open vectors
and contrasts a strict bound for orthogonal vectors with equality for parallel
vectors. The package test checks those clients and refuses the same-form
orthogonal equality. The [trace bound seed][trace-cauchy-schwarz-seed]
covers open and rectangular cases, including two tight row bounds with a
strict matrix bound. Its package test checks corresponding clients and
refusals without loading the seed file, and measures unchanged trusted
identities after loading NatMatrix and the accepted client. The
[Frobenius bound seed][frobenius-seed] pairs an open application with strict
and tight closed bounds. Its package test checks both cases, isolates the
false equality and reversed bound, and checks exact trusted identities.
The [trace transpose seed][trace-transpose-swap-seed] contrasts the shared
trace pairing with a right-hand self-pairing. Its
[package test][trace-transpose-swap-test] checks the open and zero-dimensional
applications, the closed values and the two isolated self-pairing refusals.
These tests use root-loaded exports and are not official conformance-runner
runs or claims of CI, publication or landing.

[gram-seed]: ../../../../conformance/stdlib/linear-algebra/seed-gram-trace-zero.md
[gram-kernel-seed]: ../../../../conformance/stdlib/linear-algebra/seed-gram-kernel.md
[gram-zero-seed]: ../../../../conformance/stdlib/linear-algebra/seed-gram-zero.md
[trace-zero-seed]: ../../../../conformance/stdlib/linear-algebra/seed-trace-zero.md
[left-cancel-seed]: ../../../../conformance/stdlib/linear-algebra/seed-add-cancel-left.md
[scale-zero-matrix-seed]: ../../../../conformance/stdlib/linear-algebra/seed-matrix-scale-zero-matrix.md
[cauchy-schwarz-seed]: ../../../../conformance/stdlib/linear-algebra/seed-dot-cauchy-schwarz.md
[trace-cauchy-schwarz-seed]: ../../../../conformance/stdlib/linear-algebra/seed-trace-cauchy-schwarz.md
[frobenius-seed]: ../../../../conformance/stdlib/linear-algebra/seed-matrix-vector-frobenius-bound.md
[trace-transpose-swap-seed]: ../../../../conformance/stdlib/linear-algebra/seed-trace-transpose-swap.md
[trace-transpose-swap-test]: ../../../../crates/ken-elaborator/tests/cat_linear_algebra_trace_transpose_swap.rs
