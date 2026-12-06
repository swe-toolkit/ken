# Natural-coefficient polynomials

Ordered monomials expose the result of distributing natural-coefficient
polynomials. A separate recursive Horner form collects like terms and decides
semantic equality. Substitution replaces variables in a single pass and
preserves evaluation and a positive equality decision under every total
environment. Substitutions also compose in a fixed order and have the variable
constructor as their identity map. Formal differentiation preserves equality
of polynomial functions. Expression powers are repeated products, with checked
differentiation, exponent-addition, exponent-multiplication and
power-of-a-product laws. These operations have kernel-checked generic laws.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A symbolic sum or product can be evaluated under a total environment without
requiring variable bounds. Distribution into monomials gives an inspectable,
ordered representation of that computation. A coefficient stores the
predecessor of a positive natural number; a zero constant contributes no
monomial. The ordered monomial representation does not sort variables or collect like
terms. A canonical Horner representation supports equality of expressions
that differ in their syntax and distributed monomial lists.

## 2. Definition

`Expr` builds constants, variables, sums and products. `Monomial` pairs a
positive coefficient with an ordered list of variable indices. The public
operations interpret either carrier, distribute products into monomial lists,
reify those lists and normalize by reification. The carriers and their five
constructors are exported alongside the public functions and laws; internal
products and proof bridges remain private. Public laws lead the definition,
so a reader can find each contract before its supporting proofs. The
additional `Poly` carrier stores coefficients in a recursive Horner form;
`canonicalize` builds it from distributed monomials, and `poly_eq` decides
whether two expressions denote the same value under every total environment.
Its three operations and seven original public laws follow their definitions
in the same module; the Horner helpers and proof invariants remain private.
Canonical equality is reflexive, symmetric and transitive, and it is preserved
under `EAdd` and `EMul` when both corresponding operand pairs compare equal.
Substitution is a simultaneous single pass: an inserted expression is not
substituted again. `compose_env` evaluates each
variable's replacement under the original environment, and two laws relate
that operation to evaluation
and the forward direction of polynomial equality. A further checked law says
that two substitutions whose images are canonically equal at every variable
give canonically equal results on the same expression. These laws do not claim
that substitution preserves a `False` answer. `compose_subst` applies its
second argument first and then its first argument to each inserted expression.
Two checked laws establish structural composition and constructor identity;
private expression congruence proofs support their inductive branches.
`deriv` differentiates each expression constructor structurally. Its three
checked laws say that equal polynomial functions have equal derivatives at
every environment, that `poly_eq` preserves a `True` answer after
differentiation, and that the two orders of differentiation evaluate equally.
Private Taylor, natural-arithmetic, and product-summand proofs support them.
The independent-variable law proves zero derivative under semantic invariance;
the derivative-after-substitution law proves equal evaluated derivatives when
the distinguished replacement has slope one and all other replacements have
slope zero at the given environment. `eval_coincidence` says that evaluation
depends only on the variables that occur: two environments that agree at every
index where `occurs` answers `True` give the expression equal values.
Likewise, `substitute_coincidence` gives structurally equal results when two
substitutions produce equal expressions at every occurring index.
`substitute_fresh` shows that a variable absent from all replacements used
in the expression is absent from the substituted result. `substitute_occurs`
follows it and gives the occurrence direction: a variable in the replacement
for an occurring index occurs in the result. `deriv_fresh` follows and
preserves absence under differentiation. `normalize_fresh` follows and
preserves absence under normalization.
`expr_pow_fresh` preserves absence at every exponent. The following law,
`expr_pow_occurs`, preserves occurrence at every positive exponent.
`deriv_absent_factor` pulls a left factor in which the variable does not occur
out of a derivative, up to `poly_eq`; `deriv_const_factor` is its literal case.
`deriv_absent_factor_right` gives the corresponding law for a right factor.
Three further public laws state that ordered normalization is transparent to
`poly_eq` itself, to differentiation, and to substitution. The latter two
follow from the first and the existing `poly_eq`-preservation laws.
`expr_pow` gives the unit constant at Zero and
accumulates products on the left. Its five checked canonical `poly_eq` laws
are `deriv_expr_pow` for differentiation, `expr_pow_add` for exponent addition,
`expr_pow_mul` for exponent multiplication through `expr_pow_add` and
`poly_eq_mul`, and `expr_pow_emul` for powers of products through `poly_eq_mul`,
`poly_eq_complete` and the private `mul_interchange`, and `poly_eq_expr_pow`
for a `poly_eq` base, by induction on the exponent through `poly_eq_mul`.
`substitute_expr_pow` states that substitution distributes over a power as a
structural `Equal Expr`, by induction through `cong`.
`deriv_iter` applies `deriv` a natural number of times. For a power of one
variable, as many derivatives as the exponent give the factorial of that
exponent up to `poly_eq`; one more derivative gives zero.
`deriv_iter_add` distributes repeated differentiation over a sum as a
structural `Equal Expr`.

```ken
import Core.Logic.Transport (cong, sym, trans)

import Core.Classes.LawfulClasses
  (IsTrue, bool_and, bool_or, leq_nat, or_cases, or_left, or_right)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_l, mul_add_distrib_r, factorial)

import Data.Numeric.Nat.Order (sub, leq_nat_add_left_bound, leq_nat_add_right_bound)

import Data.Collections.Derived (list_append)

pub fn normalize (e : Expr) : Expr = reify (monomials e)

pub theorem normalize_sound
      (env : Nat → Nat) (e : Expr)
    : Equal Nat (eval env (normalize e)) (eval env e) =
  trans
    Nat
    (eval env (reify (monomials e)))
    (eval_monomials env (monomials e))
    (eval env e)
    (reify_sound env (monomials e))
    (monomials_sound env e)

pub theorem normalize_idempotent (e : Expr) : Eq Expr (normalize (normalize e)) (normalize e) =
  cong
    (List Monomial)
    Expr
    (monomials (reify (monomials e)))
    (monomials e)
    reify
    (monomials_reify (monomials e))

pub data Expr = EConst Nat | EVar Nat | EAdd Expr Expr | EMul Expr Expr

export EConst, EVar, EAdd, EMul

pub fn eval (env : Nat → Nat) (e : Expr) : Nat =
  match e {
    EConst c ↦ c;
    EVar v ↦ env v;
    EAdd a b ↦ add (eval env a) (eval env b);
    EMul a b ↦ mul (eval env a) (eval env b)
  }

pub data Monomial = Mono Nat (List Nat)

export Mono

pub fn eval_monomial (env : Nat → Nat) (m : Monomial) : Nat =
  match m {
    Mono k vs ↦ mul (Suc k) (var_product env vs)
  }

pub fn eval_monomials (env : Nat → Nat) (ms : List Monomial) : Nat =
  match ms {
    Nil ↦ Zero;
    Cons m rest ↦ add (eval_monomial env m) (eval_monomials env rest)
  }

pub fn monomials (e : Expr) : List Monomial =
  match e {
    EConst c ↦
      match c {
        Zero ↦ Nil Monomial;
        Suc k ↦ Cons Monomial (Mono k (Nil Nat)) (Nil Monomial)
      };
    EVar v ↦ Cons Monomial (Mono Zero (Cons Nat v (Nil Nat))) (Nil Monomial);
    EAdd a b ↦ list_append Monomial (monomials a) (monomials b);
    EMul a b ↦ monomials_product (monomials a) (monomials b)
  }

pub theorem monomials_sound
      (env : Nat → Nat) (e : Expr)
    : Equal Nat (eval_monomials env (monomials e)) (eval env e) =
  match e {
    EConst c ↦
      match c {
        Zero ↦ Proved;
        Suc k ↦ (proof zero_l for add) (Suc k)
      };
    EVar v ↦
      trans
        Nat
        (mul (Suc Zero) (mul (env v) (Suc Zero)))
        (mul (env v) (Suc Zero))
        (env v)
        ((proof one_l for mul) (mul (env v) (Suc Zero)))
        ((proof one_r for mul) (env v));
    EAdd a b ↦
      trans
        Nat
        (eval_monomials env (list_append Monomial (monomials a) (monomials b)))
        (add (eval_monomials env (monomials a)) (eval_monomials env (monomials b)))
        (add (eval env a) (eval env b))
        (eval_monomials_append env (monomials a) (monomials b))
        (trans
          Nat
          (add (eval_monomials env (monomials a)) (eval_monomials env (monomials b)))
          (add (eval env a) (eval_monomials env (monomials b)))
          (add (eval env a) (eval env b))
          (cong
            Nat
            Nat
            (eval_monomials env (monomials a))
            (eval env a)
            (λt. add t (eval_monomials env (monomials b)))
            (monomials_sound env a))
          (cong
            Nat
            Nat
            (eval_monomials env (monomials b))
            (eval env b)
            (λt. add (eval env a) t)
            (monomials_sound env b)));
    EMul a b ↦
      trans
        Nat
        (eval_monomials env (monomials_product (monomials a) (monomials b)))
        (mul (eval_monomials env (monomials a)) (eval_monomials env (monomials b)))
        (mul (eval env a) (eval env b))
        (monomials_product_sound env (monomials a) (monomials b))
        (trans
          Nat
          (mul (eval_monomials env (monomials a)) (eval_monomials env (monomials b)))
          (mul (eval env a) (eval_monomials env (monomials b)))
          (mul (eval env a) (eval env b))
          (cong
            Nat
            Nat
            (eval_monomials env (monomials a))
            (eval env a)
            (λt. mul t (eval_monomials env (monomials b)))
            (monomials_sound env a))
          (cong
            Nat
            Nat
            (eval_monomials env (monomials b))
            (eval env b)
            (λt. mul (eval env a) t)
            (monomials_sound env b)))
  }

pub fn reify (ms : List Monomial) : Expr =
  match ms {
    Nil ↦ EConst Zero;
    Cons m rest ↦
      match m {
        Mono k vs ↦ EAdd (monomial_expr k vs) (reify rest)
      }
  }

pub theorem reify_sound
      (env : Nat → Nat) (ms : List Monomial)
    : Equal Nat (eval env (reify ms)) (eval_monomials env ms) =
  match ms {
    Nil ↦ Proved;
    Cons m rest ↦
      match m {
        Mono k vs ↦
          trans
            Nat
            (add (eval env (monomial_expr k vs)) (eval env (reify rest)))
            (add (mul (Suc k) (var_product env vs)) (eval env (reify rest)))
            (add (mul (Suc k) (var_product env vs)) (eval_monomials env rest))
            (cong
              Nat
              Nat
              (eval env (monomial_expr k vs))
              (mul (Suc k) (var_product env vs))
              (λt. add t (eval env (reify rest)))
              (monomial_expr_sound env k vs))
            (cong
              Nat
              Nat
              (eval env (reify rest))
              (eval_monomials env rest)
              (λt. add (mul (Suc k) (var_product env vs)) t)
              (reify_sound env rest))
      }
  }

pub theorem monomials_reify
      (ms : List Monomial)
    : Eq (List Monomial) (monomials (reify ms)) ms =
  match ms {
    Nil ↦ Proved;
    Cons m rest ↦
      match m {
        Mono k vs ↦
          trans
            (List Monomial)
            (list_append Monomial (monomials (monomial_expr k vs)) (monomials (reify rest)))
            (list_append
              Monomial
              (Cons Monomial (Mono k vs) (Nil Monomial))
              (monomials (reify rest)))
            (Cons Monomial (Mono k vs) rest)
            (cong
              (List Monomial)
              (List Monomial)
              (monomials (monomial_expr k vs))
              (Cons Monomial (Mono k vs) (Nil Monomial))
              (λx. list_append Monomial x (monomials (reify rest)))
              (monomial_expr_roundtrip k vs))
            (cong
              (List Monomial)
              (List Monomial)
              (monomials (reify rest))
              rest
              (λx. Cons Monomial (Mono k vs) x)
              (monomials_reify rest))
      }
  }

fn var_product (env : Nat → Nat) (vs : List Nat) : Nat =
  match vs {
    Nil ↦ Suc Zero;
    Cons v rest ↦ mul (env v) (var_product env rest)
  }

fn coefficient_product (a : Nat) (b : Nat) : Nat = add b (mul (Suc b) a)

fn monomial_product (m : Monomial) (n : Monomial) : Monomial =
  match m {
    Mono a vs ↦
      match n {
        Mono b ws ↦ Mono (coefficient_product a b) (list_append Nat vs ws)
      }
  }

fn scale_monomials (m : Monomial) (ns : List Monomial) : List Monomial =
  match ns {
    Nil ↦ Nil Monomial;
    Cons n rest ↦ Cons Monomial (monomial_product m n) (scale_monomials m rest)
  }

fn monomials_product (ms : List Monomial) (ns : List Monomial) : List Monomial =
  match ms {
    Nil ↦ Nil Monomial;
    Cons m rest ↦ list_append Monomial (scale_monomials m ns) (monomials_product rest ns)
  }

fn monomial_expr (k : Nat) (vs : List Nat) : Expr =
  match vs {
    Nil ↦ EConst (Suc k);
    Cons v rest ↦ EMul (EVar v) (monomial_expr k rest)
  }

theorem monomial_expr_roundtrip
      (k : Nat) (vs : List Nat)
    : Eq
        (List Monomial)
        (monomials (monomial_expr k vs))
        (Cons Monomial (Mono k vs) (Nil Monomial)) =
  match vs {
    Nil ↦ Refl;
    Cons v rest ↦
      cong
        (List Monomial)
        (List Monomial)
        (monomials (monomial_expr k rest))
        (Cons Monomial (Mono k rest) (Nil Monomial))
        (λx.
          monomials_product (Cons Monomial (Mono Zero (Cons Nat v (Nil Nat))) (Nil Monomial)) x)
        (monomial_expr_roundtrip k rest)
  }

theorem mul_swap_left
      (x : Nat) (y : Nat) (z : Nat)
    : Equal Nat (mul x (mul y z)) (mul y (mul x z)) =
  trans
    Nat
    (mul x (mul y z))
    (mul (mul x y) z)
    (mul y (mul x z))
    ((proof assoc for mul) x y z)
    (trans
      Nat
      (mul (mul x y) z)
      (mul (mul y x) z)
      (mul y (mul x z))
      (cong Nat Nat (mul x y) (mul y x) (λt. mul t z) ((proof comm for mul) x y))
      (sym Nat (mul y (mul x z)) (mul (mul y x) z) ((proof assoc for mul) y x z)))

theorem mul_interchange
      (x : Nat) (y : Nat) (z : Nat) (w : Nat)
    : Equal Nat (mul (mul x y) (mul z w)) (mul (mul x z) (mul y w)) =
  trans
    Nat
    (mul (mul x y) (mul z w))
    (mul x (mul y (mul z w)))
    (mul (mul x z) (mul y w))
    (sym
      Nat
      (mul x (mul y (mul z w)))
      (mul (mul x y) (mul z w))
      ((proof assoc for mul) x y (mul z w)))
    (trans
      Nat
      (mul x (mul y (mul z w)))
      (mul x (mul z (mul y w)))
      (mul (mul x z) (mul y w))
      (cong Nat Nat (mul y (mul z w)) (mul z (mul y w)) (λt. mul x t) (mul_swap_left y z w))
      ((proof assoc for mul) x z (mul y w)))

theorem coefficient_product_sound
      (a : Nat) (b : Nat)
    : Equal Nat (Suc (coefficient_product a b)) (mul (Suc a) (Suc b)) =
  cong
    Nat
    Nat
    (add b (mul (Suc b) a))
    (add (mul (Suc a) b) a)
    Suc
    (trans
      Nat
      (add b (mul (Suc b) a))
      (add b (add (mul a b) a))
      (add (mul (Suc a) b) a)
      (cong
        Nat
        Nat
        (mul (Suc b) a)
        (mul a (Suc b))
        (λt. add b t)
        ((proof comm for mul) (Suc b) a))
      (trans
        Nat
        (add b (add (mul a b) a))
        (add (add b (mul a b)) a)
        (add (mul (Suc a) b) a)
        ((proof assoc for add) b (mul a b) a)
        (cong
          Nat
          Nat
          (add b (mul a b))
          (mul (Suc a) b)
          (λt. add t a)
          (trans
            Nat
            (add b (mul a b))
            (add (mul b a) b)
            (mul (Suc a) b)
            (trans
              Nat
              (add b (mul a b))
              (add (mul a b) b)
              (add (mul b a) b)
              ((proof comm for add) b (mul a b))
              (cong Nat Nat (mul a b) (mul b a) (λt. add t b) ((proof comm for mul) a b)))
            ((proof comm for mul) b (Suc a))))))

theorem eval_monomials_append
      (env : Nat → Nat) (p : List Monomial) (q : List Monomial)
    : Equal Nat
        (eval_monomials env (list_append Monomial p q))
        (add (eval_monomials env p) (eval_monomials env q)) =
  match p {
    Nil ↦
      sym
        Nat
        (add Zero (eval_monomials env q))
        (eval_monomials env q)
        ((proof zero_l for add) (eval_monomials env q));
    Cons m rest ↦
      trans
        Nat
        (add (eval_monomial env m) (eval_monomials env (list_append Monomial rest q)))
        (add (eval_monomial env m) (add (eval_monomials env rest) (eval_monomials env q)))
        (add (add (eval_monomial env m) (eval_monomials env rest)) (eval_monomials env q))
        (cong
          Nat
          Nat
          (eval_monomials env (list_append Monomial rest q))
          (add (eval_monomials env rest) (eval_monomials env q))
          (λt. add (eval_monomial env m) t)
          (eval_monomials_append env rest q))
        ((proof assoc for add)
          (eval_monomial env m)
          (eval_monomials env rest)
          (eval_monomials env q))
  }

theorem var_product_append
      (env : Nat → Nat) (vs : List Nat) (ws : List Nat)
    : Equal Nat
        (var_product env (list_append Nat vs ws))
        (mul (var_product env vs) (var_product env ws)) =
  match vs {
    Nil ↦
      sym
        Nat
        (mul (Suc Zero) (var_product env ws))
        (var_product env ws)
        ((proof one_l for mul) (var_product env ws));
    Cons v rest ↦
      trans
        Nat
        (mul (env v) (var_product env (list_append Nat rest ws)))
        (mul (env v) (mul (var_product env rest) (var_product env ws)))
        (mul (mul (env v) (var_product env rest)) (var_product env ws))
        (cong
          Nat
          Nat
          (var_product env (list_append Nat rest ws))
          (mul (var_product env rest) (var_product env ws))
          (λt. mul (env v) t)
          (var_product_append env rest ws))
        ((proof assoc for mul) (env v) (var_product env rest) (var_product env ws))
  }

theorem monomial_product_sound
      (env : Nat → Nat) (m : Monomial) (n : Monomial)
    : Equal Nat
        (eval_monomial env (monomial_product m n))
        (mul (eval_monomial env m) (eval_monomial env n)) =
  match m {
    Mono a vs ↦
      match n {
        Mono b ws ↦
          trans
            Nat
            (mul (Suc (coefficient_product a b)) (var_product env (list_append Nat vs ws)))
            (mul (mul (Suc a) (Suc b)) (var_product env (list_append Nat vs ws)))
            (mul (mul (Suc a) (var_product env vs)) (mul (Suc b) (var_product env ws)))
            (cong
              Nat
              Nat
              (Suc (coefficient_product a b))
              (mul (Suc a) (Suc b))
              (λt. mul t (var_product env (list_append Nat vs ws)))
              (coefficient_product_sound a b))
            (trans
              Nat
              (mul (mul (Suc a) (Suc b)) (var_product env (list_append Nat vs ws)))
              (mul (mul (Suc a) (Suc b)) (mul (var_product env vs) (var_product env ws)))
              (mul (mul (Suc a) (var_product env vs)) (mul (Suc b) (var_product env ws)))
              (cong
                Nat
                Nat
                (var_product env (list_append Nat vs ws))
                (mul (var_product env vs) (var_product env ws))
                (λt. mul (mul (Suc a) (Suc b)) t)
                (var_product_append env vs ws))
              (mul_interchange (Suc a) (Suc b) (var_product env vs) (var_product env ws)))
      }
  }

theorem scale_monomials_sound
      (env : Nat → Nat) (m : Monomial) (ns : List Monomial)
    : Equal Nat
        (eval_monomials env (scale_monomials m ns))
        (mul (eval_monomial env m) (eval_monomials env ns)) =
  match ns {
    Nil ↦ Proved;
    Cons n rest ↦
      trans
        Nat
        (add
          (eval_monomial env (monomial_product m n))
          (eval_monomials env (scale_monomials m rest)))
        (add
          (mul (eval_monomial env m) (eval_monomial env n))
          (mul (eval_monomial env m) (eval_monomials env rest)))
        (mul (eval_monomial env m) (add (eval_monomial env n) (eval_monomials env rest)))
        (trans
          Nat
          (add
            (eval_monomial env (monomial_product m n))
            (eval_monomials env (scale_monomials m rest)))
          (add
            (mul (eval_monomial env m) (eval_monomial env n))
            (eval_monomials env (scale_monomials m rest)))
          (add
            (mul (eval_monomial env m) (eval_monomial env n))
            (mul (eval_monomial env m) (eval_monomials env rest)))
          (cong
            Nat
            Nat
            (eval_monomial env (monomial_product m n))
            (mul (eval_monomial env m) (eval_monomial env n))
            (λt. add t (eval_monomials env (scale_monomials m rest)))
            (monomial_product_sound env m n))
          (cong
            Nat
            Nat
            (eval_monomials env (scale_monomials m rest))
            (mul (eval_monomial env m) (eval_monomials env rest))
            (λt. add (mul (eval_monomial env m) (eval_monomial env n)) t)
            (scale_monomials_sound env m rest)))
        (sym
          Nat
          (mul (eval_monomial env m) (add (eval_monomial env n) (eval_monomials env rest)))
          (add
            (mul (eval_monomial env m) (eval_monomial env n))
            (mul (eval_monomial env m) (eval_monomials env rest)))
          (mul_add_distrib_r
            (eval_monomial env m)
            (eval_monomial env n)
            (eval_monomials env rest)))
  }

theorem monomials_product_sound
      (env : Nat → Nat) (ms : List Monomial) (ns : List Monomial)
    : Equal Nat
        (eval_monomials env (monomials_product ms ns))
        (mul (eval_monomials env ms) (eval_monomials env ns)) =
  match ms {
    Nil ↦
      sym
        Nat
        (mul Zero (eval_monomials env ns))
        Zero
        ((proof zero_l for mul) (eval_monomials env ns));
    Cons m rest ↦
      trans
        Nat
        (eval_monomials
          env
          (list_append Monomial (scale_monomials m ns) (monomials_product rest ns)))
        (add
          (eval_monomials env (scale_monomials m ns))
          (eval_monomials env (monomials_product rest ns)))
        (mul (add (eval_monomial env m) (eval_monomials env rest)) (eval_monomials env ns))
        (eval_monomials_append env (scale_monomials m ns) (monomials_product rest ns))
        (trans
          Nat
          (add
            (eval_monomials env (scale_monomials m ns))
            (eval_monomials env (monomials_product rest ns)))
          (add
            (mul (eval_monomial env m) (eval_monomials env ns))
            (mul (eval_monomials env rest) (eval_monomials env ns)))
          (mul (add (eval_monomial env m) (eval_monomials env rest)) (eval_monomials env ns))
          (trans
            Nat
            (add
              (eval_monomials env (scale_monomials m ns))
              (eval_monomials env (monomials_product rest ns)))
            (add
              (mul (eval_monomial env m) (eval_monomials env ns))
              (eval_monomials env (monomials_product rest ns)))
            (add
              (mul (eval_monomial env m) (eval_monomials env ns))
              (mul (eval_monomials env rest) (eval_monomials env ns)))
            (cong
              Nat
              Nat
              (eval_monomials env (scale_monomials m ns))
              (mul (eval_monomial env m) (eval_monomials env ns))
              (λt. add t (eval_monomials env (monomials_product rest ns)))
              (scale_monomials_sound env m ns))
            (cong
              Nat
              Nat
              (eval_monomials env (monomials_product rest ns))
              (mul (eval_monomials env rest) (eval_monomials env ns))
              (λt. add (mul (eval_monomial env m) (eval_monomials env ns)) t)
              (monomials_product_sound env rest ns)))
          (sym
            Nat
            (mul (add (eval_monomial env m) (eval_monomials env rest)) (eval_monomials env ns))
            (add
              (mul (eval_monomial env m) (eval_monomials env ns))
              (mul (eval_monomials env rest) (eval_monomials env ns)))
            (mul_add_distrib_l
              (eval_monomial env m)
              (eval_monomials env rest)
              (eval_monomials env ns))))
  }

theorem monomial_expr_sound
      (env : Nat → Nat) (k : Nat) (vs : List Nat)
    : Equal Nat (eval env (monomial_expr k vs)) (mul (Suc k) (var_product env vs)) =
  match vs {
    Nil ↦ sym Nat (add Zero (Suc k)) (Suc k) ((proof zero_l for add) (Suc k));
    Cons v rest ↦
      trans
        Nat
        (mul (env v) (eval env (monomial_expr k rest)))
        (mul (env v) (mul (Suc k) (var_product env rest)))
        (mul (Suc k) (mul (env v) (var_product env rest)))
        (cong
          Nat
          Nat
          (eval env (monomial_expr k rest))
          (mul (Suc k) (var_product env rest))
          (λt. mul (env v) t)
          (monomial_expr_sound env k rest))
        (mul_swap_left (env v) (Suc k) (var_product env rest))
  }

pub data Poly = PConst Nat | PHorner Poly Poly

export PConst, PHorner

pub fn eval_poly (env : Nat → Nat) (p : Poly) : Nat =
  match p {
    PConst c ↦ c;
    PHorner p0 q ↦ add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero))
  }

pub fn canonicalize (e : Expr) : Poly = canon (monomials_poly (monomials e))

pub fn poly_eq (e1 : Expr) (e2 : Expr) : Bool = poly_same (canonicalize e1) (canonicalize e2)

pub theorem canonicalize_sound
      (env : Nat → Nat) (e : Expr)
    : Equal Nat (eval_poly env (canonicalize e)) (eval env e) =
  trans
    Nat
    (eval_poly env (canon (monomials_poly (monomials e))))
    (eval_poly env (monomials_poly (monomials e)))
    (eval env e)
    (canon_sound (monomials_poly (monomials e)) env)
    (trans
      Nat
      (eval_poly env (monomials_poly (monomials e)))
      (eval_monomials env (monomials e))
      (eval env e)
      (monomials_poly_sound (monomials e) env)
      (monomials_sound env e))

pub theorem canonicalize_complete
      (e1 : Expr) (e2 : Expr) (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
    : Equal Poly (canonicalize e1) (canonicalize e2) =
  poly_complete
    (canonicalize e1)
    (canonicalize e2)
    (canon_canonical (monomials_poly (monomials e1)))
    (canon_canonical (monomials_poly (monomials e2)))
    (λenv.
      λhe.
        trans
          Nat
          (eval_poly env (canonicalize e1))
          (eval env e1)
          (eval_poly env (canonicalize e2))
          (canonicalize_sound env e1)
          (trans
            Nat
            (eval env e1)
            (eval env e2)
            (eval_poly env (canonicalize e2))
            (h env)
            (sym
              Nat
              (eval_poly env (canonicalize e2))
              (eval env e2)
              (canonicalize_sound env e2))))

pub theorem poly_eq_sound
      (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2)) (env : Nat → Nat)
    : Equal Nat (eval env e1) (eval env e2) =
  trans
    Nat
    (eval env e1)
    (eval_poly env (canonicalize e1))
    (eval env e2)
    (sym Nat (eval_poly env (canonicalize e1)) (eval env e1) (canonicalize_sound env e1))
    (trans
      Nat
      (eval_poly env (canonicalize e1))
      (eval_poly env (canonicalize e2))
      (eval env e2)
      (cong
        Poly
        Nat
        (canonicalize e1)
        (canonicalize e2)
        (λp. eval_poly env p)
        (poly_same_sound (canonicalize e1) (canonicalize e2) h))
      (canonicalize_sound env e2))

pub theorem poly_eq_complete
      (e1 : Expr) (e2 : Expr) (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
    : IsTrue (poly_eq e1 e2) =
  J
    (λy _. IsTrue (poly_same (canonicalize e1) y))
    (poly_same_refl (canonicalize e1))
    (canonicalize_complete e1 e2 h)

pub theorem poly_eq_false_refutes
      (e1 : Expr)
      (e2 : Expr)
      (hf : Equal Bool (poly_eq e1 e2) False)
      (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
    : Bottom =
  trans
    Bool
    False
    (poly_eq e1 e2)
    True
    (sym Bool (poly_eq e1 e2) False hf)
    (poly_eq_complete e1 e2 h)

pub theorem poly_eq_refl (e : Expr) : IsTrue (poly_eq e e) = poly_same_refl (canonicalize e)

pub theorem poly_eq_sym
      (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq e2 e1) =
  poly_eq_complete e2 e1 (λenv. sym Nat (eval env e1) (eval env e2) (poly_eq_sound e1 e2 h env))

pub theorem poly_eq_trans
      (e1 : Expr)
      (e2 : Expr)
      (e3 : Expr)
      (h12 : IsTrue (poly_eq e1 e2))
      (h23 : IsTrue (poly_eq e2 e3))
    : IsTrue (poly_eq e1 e3) =
  poly_eq_complete
    e1
    e3
    (λenv.
      trans
        Nat
        (eval env e1)
        (eval env e2)
        (eval env e3)
        (poly_eq_sound e1 e2 h12 env)
        (poly_eq_sound e2 e3 h23 env))

pub theorem poly_eq_add
      (a1 : Expr)
      (a2 : Expr)
      (b1 : Expr)
      (b2 : Expr)
      (ha : IsTrue (poly_eq a1 a2))
      (hb : IsTrue (poly_eq b1 b2))
    : IsTrue (poly_eq (EAdd a1 b1) (EAdd a2 b2)) =
  poly_eq_complete
    (EAdd a1 b1)
    (EAdd a2 b2)
    (λenv.
      add_cong
        (eval env a1)
        (eval env a2)
        (eval env b1)
        (eval env b2)
        (poly_eq_sound a1 a2 ha env)
        (poly_eq_sound b1 b2 hb env))

pub theorem poly_eq_mul
      (a1 : Expr)
      (a2 : Expr)
      (b1 : Expr)
      (b2 : Expr)
      (ha : IsTrue (poly_eq a1 a2))
      (hb : IsTrue (poly_eq b1 b2))
    : IsTrue (poly_eq (EMul a1 b1) (EMul a2 b2)) =
  poly_eq_complete
    (EMul a1 b1)
    (EMul a2 b2)
    (λenv.
      mul_cong
        (eval env a1)
        (eval env a2)
        (eval env b1)
        (eval env b2)
        (poly_eq_sound a1 a2 ha env)
        (poly_eq_sound b1 b2 hb env))

pub fn compose_env (env : Nat → Nat) (s : Nat → Expr) (v : Nat) : Nat = eval env (s v)

pub fn substitute (s : Nat → Expr) (e : Expr) : Expr =
  match e {
    EConst c ↦ EConst c;
    EVar v ↦ s v;
    EAdd a b ↦ EAdd (substitute s a) (substitute s b);
    EMul a b ↦ EMul (substitute s a) (substitute s b)
  }

pub theorem eval_substitute
      (env : Nat → Nat) (s : Nat → Expr) (e : Expr)
    : Equal Nat (eval env (substitute s e)) (eval (compose_env env s) e) =
  match e {
    EConst c ↦ Refl;
    EVar v ↦ Refl;
    EAdd a b ↦
      add_cong
        (eval env (substitute s a))
        (eval (compose_env env s) a)
        (eval env (substitute s b))
        (eval (compose_env env s) b)
        (eval_substitute env s a)
        (eval_substitute env s b);
    EMul a b ↦
      mul_cong
        (eval env (substitute s a))
        (eval (compose_env env s) a)
        (eval env (substitute s b))
        (eval (compose_env env s) b)
        (eval_substitute env s a)
        (eval_substitute env s b)
  }

pub theorem poly_eq_substitute
      (s : Nat → Expr) (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq (substitute s e1) (substitute s e2)) =
  poly_eq_complete
    (substitute s e1)
    (substitute s e2)
    (λenv.
      let composed : Nat → Nat =
        compose_env env s
      in
        trans
          Nat
          (eval env (substitute s e1))
          (eval composed e1)
          (eval env (substitute s e2))
          (eval_substitute env s e1)
          (trans
            Nat
            (eval composed e1)
            (eval composed e2)
            (eval env (substitute s e2))
            (poly_eq_sound e1 e2 h composed)
            (sym
              Nat
              (eval env (substitute s e2))
              (eval composed e2)
              (eval_substitute env s e2))))

pub theorem poly_eq_substitute_pointwise
      (s : Nat → Expr)
      (t : Nat → Expr)
      (e : Expr)
      (h : (v : Nat) → IsTrue (poly_eq (s v) (t v)))
    : IsTrue (poly_eq (substitute s e) (substitute t e)) =
  match e {
    EConst c ↦ poly_eq_refl (EConst c);
    EVar v ↦ h v;
    EAdd a b ↦
      poly_eq_add
        (substitute s a)
        (substitute t a)
        (substitute s b)
        (substitute t b)
        (poly_eq_substitute_pointwise s t a h)
        (poly_eq_substitute_pointwise s t b h);
    EMul a b ↦
      poly_eq_mul
        (substitute s a)
        (substitute t a)
        (substitute s b)
        (substitute t b)
        (poly_eq_substitute_pointwise s t a h)
        (poly_eq_substitute_pointwise s t b h)
  }

pub fn compose_subst (s : Nat → Expr) (t : Nat → Expr) (v : Nat) : Expr = substitute s (t v)

pub theorem substitute_compose
      (s : Nat → Expr) (t : Nat → Expr) (e : Expr)
    : Equal Expr (substitute s (substitute t e)) (substitute (compose_subst s t) e) =
  match e {
    EConst c ↦ Refl;
    EVar v ↦ Refl;
    EAdd a b ↦
      expr_add_cong
        (substitute s (substitute t a))
        (substitute (compose_subst s t) a)
        (substitute s (substitute t b))
        (substitute (compose_subst s t) b)
        (substitute_compose s t a)
        (substitute_compose s t b);
    EMul a b ↦
      expr_mul_cong
        (substitute s (substitute t a))
        (substitute (compose_subst s t) a)
        (substitute s (substitute t b))
        (substitute (compose_subst s t) b)
        (substitute_compose s t a)
        (substitute_compose s t b)
  }

pub theorem substitute_var (e : Expr) : Equal Expr (substitute EVar e) e =
  match e {
    EConst c ↦ Refl;
    EVar v ↦ Refl;
    EAdd a b ↦
      expr_add_cong
        (substitute EVar a)
        a
        (substitute EVar b)
        b
        (substitute_var a)
        (substitute_var b);
    EMul a b ↦
      expr_mul_cong
        (substitute EVar a)
        a
        (substitute EVar b)
        b
        (substitute_var a)
        (substitute_var b)
  }

pub fn deriv (v : Nat) (e : Expr) : Expr =
  match e {
    EConst c ↦ EConst Zero;
    EVar w ↦ var_deriv (nat_same v w);
    EAdd a b ↦ EAdd (deriv v a) (deriv v b);
    EMul a b ↦ EAdd (EMul (deriv v a) b) (EMul a (deriv v b))
  }

pub theorem deriv_respects_eval
      (v : Nat)
      (e1 : Expr)
      (e2 : Expr)
      (h : (env : Nat → Nat) → Equal Nat (eval env e1) (eval env e2))
      (env : Nat → Nat)
    : Equal Nat (eval env (deriv v e1)) (eval env (deriv v e2)) =
  let
    d1 : Nat = eval env (deriv v e1);
    d2 : Nat = eval env (deriv v e2);
    t : Nat = Suc (add d1 d2);
    r1 : Nat = taylor_rem v t env e1;
    r2 : Nat = taylor_rem v t env e2;
    bumped : Nat → Nat = bump_env v t env
  in
    deriv_extract
      (eval env e1)
      (eval env e2)
      t
      d1
      d2
      r1
      r2
      Proved
      (leq_nat_add_left_bound d1 d2)
      (leq_nat_add_right_bound d1 d2)
      (h env)
      (trans
        Nat
        (add (eval env e1) (mul t (add d1 (mul t r1))))
        (eval bumped e1)
        (add (eval env e2) (mul t (add d2 (mul t r2))))
        (sym
          Nat
          (eval bumped e1)
          (add (eval env e1) (mul t (add d1 (mul t r1))))
          (deriv_taylor v t env e1))
        (trans
          Nat
          (eval bumped e1)
          (eval bumped e2)
          (add (eval env e2) (mul t (add d2 (mul t r2))))
          (h bumped)
          (deriv_taylor v t env e2)))

pub theorem poly_eq_deriv
      (v : Nat) (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq (deriv v e1) (deriv v e2)) =
  poly_eq_complete
    (deriv v e1)
    (deriv v e2)
    (λenv. deriv_respects_eval v e1 e2 (λg. poly_eq_sound e1 e2 h g) env)

pub theorem deriv_commute
      (v : Nat) (w : Nat) (e : Expr) (env : Nat → Nat)
    : Equal Nat (eval env (deriv v (deriv w e))) (eval env (deriv w (deriv v e))) =
  match e {
    EConst c ↦ Proved;
    EVar u ↦
      trans
        Nat
        (eval env (deriv v (var_deriv (nat_same w u))))
        Zero
        (eval env (deriv w (var_deriv (nat_same v u))))
        (deriv_var_deriv_eval v (nat_same w u) env)
        (sym
          Nat
          (eval env (deriv w (var_deriv (nat_same v u))))
          Zero
          (deriv_var_deriv_eval w (nat_same v u) env));
    EAdd a b ↦
      add_cong
        (eval env (deriv v (deriv w a)))
        (eval env (deriv w (deriv v a)))
        (eval env (deriv v (deriv w b)))
        (eval env (deriv w (deriv v b)))
        (deriv_commute v w a env)
        (deriv_commute v w b env);
    EMul a b ↦
      trans
        Nat
        (add
          (add
            (mul (eval env (deriv v (deriv w a))) (eval env b))
            (mul (eval env (deriv w a)) (eval env (deriv v b))))
          (add
            (mul (eval env (deriv v a)) (eval env (deriv w b)))
            (mul (eval env a) (eval env (deriv v (deriv w b))))))
        (add
          (add
            (mul (eval env (deriv v (deriv w a))) (eval env b))
            (mul (eval env (deriv v a)) (eval env (deriv w b))))
          (add
            (mul (eval env (deriv w a)) (eval env (deriv v b)))
            (mul (eval env a) (eval env (deriv v (deriv w b))))))
        (add
          (add
            (mul (eval env (deriv w (deriv v a))) (eval env b))
            (mul (eval env (deriv v a)) (eval env (deriv w b))))
          (add
            (mul (eval env (deriv w a)) (eval env (deriv v b)))
            (mul (eval env a) (eval env (deriv w (deriv v b))))))
        (add_interchange
          (mul (eval env (deriv v (deriv w a))) (eval env b))
          (mul (eval env (deriv w a)) (eval env (deriv v b)))
          (mul (eval env (deriv v a)) (eval env (deriv w b)))
          (mul (eval env a) (eval env (deriv v (deriv w b)))))
        (add_cong
          (add
            (mul (eval env (deriv v (deriv w a))) (eval env b))
            (mul (eval env (deriv v a)) (eval env (deriv w b))))
          (add
            (mul (eval env (deriv w (deriv v a))) (eval env b))
            (mul (eval env (deriv v a)) (eval env (deriv w b))))
          (add
            (mul (eval env (deriv w a)) (eval env (deriv v b)))
            (mul (eval env a) (eval env (deriv v (deriv w b)))))
          (add
            (mul (eval env (deriv w a)) (eval env (deriv v b)))
            (mul (eval env a) (eval env (deriv w (deriv v b)))))
          (cong
            Nat
            Nat
            (mul (eval env (deriv v (deriv w a))) (eval env b))
            (mul (eval env (deriv w (deriv v a))) (eval env b))
            (λt. add t (mul (eval env (deriv v a)) (eval env (deriv w b))))
            (cong
              Nat
              Nat
              (eval env (deriv v (deriv w a)))
              (eval env (deriv w (deriv v a)))
              (λt. mul t (eval env b))
              (deriv_commute v w a env)))
          (cong
            Nat
            Nat
            (mul (eval env a) (eval env (deriv v (deriv w b))))
            (mul (eval env a) (eval env (deriv w (deriv v b))))
            (λt. add (mul (eval env (deriv w a)) (eval env (deriv v b))) t)
            (cong
              Nat
              Nat
              (eval env (deriv v (deriv w b)))
              (eval env (deriv w (deriv v b)))
              (λt. mul (eval env a) t)
              (deriv_commute v w b env))))
  }

pub theorem deriv_independent
      (v : Nat)
      (e : Expr)
      (env : Nat → Nat)
      (h : (env2 : Nat → Nat)
        → ((w : Nat) → (Equal Nat v w → Bottom) → Equal Nat (env2 w) (env w))
        → Equal
        Nat
        (eval env2 e)
        (eval env e))
    : Equal Nat (eval env (deriv v e)) Zero =
  let
    a : Nat = eval env e;
    d : Nat = eval env (deriv v e);
    t : Nat = Suc d;
    r : Nat = taylor_rem v t env e;
    bumped : Nat → Nat = bump_env v t env
  in
    deriv_extract
      a
      a
      t
      d
      Zero
      r
      Zero
      Proved
      ((proof refl for leq_nat) d)
      Proved
      Refl
      (trans
        Nat
        (add a (mul t (add d (mul t r))))
        (eval bumped e)
        a
        (sym Nat (eval bumped e) (add a (mul t (add d (mul t r)))) (deriv_taylor v t env e))
        (h bumped (λw. λhw. bump_env_off v t env w hw)))

pub fn occurs (v : Nat) (e : Expr) : Bool =
  match e {
    EConst c ↦ False;
    EVar w ↦ nat_same v w;
    EAdd a b ↦ bool_or (occurs v a) (occurs v b);
    EMul a b ↦ bool_or (occurs v a) (occurs v b)
  }

pub theorem deriv_absent
      (v : Nat) (e : Expr) (env : Nat → Nat)
    : Equal Bool (occurs v e) False → Equal Nat (eval env (deriv v e)) Zero =
  match e {
    EConst c ↦ λabsent. Proved;
    EVar w ↦ λabsent. cong Bool Nat (nat_same v w) False (λb. eval env (var_deriv b)) absent;
    EAdd a b ↦
      λabsent.
        add_cong
          (eval env (deriv v a))
          Zero
          (eval env (deriv v b))
          Zero
          (deriv_absent v a env (bool_or_false_left (occurs v a) (occurs v b) absent))
          (deriv_absent v b env (bool_or_false_right (occurs v a) (occurs v b) absent));
    EMul a b ↦
      λabsent.
        add_cong
          (mul (eval env (deriv v a)) (eval env b))
          Zero
          (mul (eval env a) (eval env (deriv v b)))
          Zero
          (trans
            Nat
            (mul (eval env (deriv v a)) (eval env b))
            (mul Zero (eval env b))
            Zero
            (cong
              Nat
              Nat
              (eval env (deriv v a))
              Zero
              (λt. mul t (eval env b))
              (deriv_absent v a env (bool_or_false_left (occurs v a) (occurs v b) absent)))
            ((proof zero_l for mul) (eval env b)))
          (cong
            Nat
            Nat
            (eval env (deriv v b))
            Zero
            (λt. mul (eval env a) t)
            (deriv_absent v b env (bool_or_false_right (occurs v a) (occurs v b) absent)))
  }

pub theorem eval_absent
      (v : Nat) (e : Expr) (env : Nat → Nat)
    : Equal Bool (occurs v e) False
      → (env2 : Nat → Nat)
      → ((w : Nat) → (Equal Nat v w → Bottom) → Equal Nat (env2 w) (env w))
      → Equal Nat (eval env2 e) (eval env e) =
  match e {
    EConst c ↦ λabsent. λenv2. λagree. Refl;
    EVar w ↦
      λabsent.
        λenv2.
          λagree.
            agree
              w
              (λsame.
                trans
                  Bool
                  False
                  (nat_same v w)
                  True
                  (sym Bool (nat_same v w) False absent)
                  (nat_same_complete v w same));
    EAdd a b ↦
      λabsent.
        λenv2.
          λagree.
            add_cong
              (eval env2 a)
              (eval env a)
              (eval env2 b)
              (eval env b)
              (eval_absent
                v
                a
                env
                (bool_or_false_left (occurs v a) (occurs v b) absent)
                env2
                agree)
              (eval_absent
                v
                b
                env
                (bool_or_false_right (occurs v a) (occurs v b) absent)
                env2
                agree);
    EMul a b ↦
      λabsent.
        λenv2.
          λagree.
            mul_cong
              (eval env2 a)
              (eval env a)
              (eval env2 b)
              (eval env b)
              (eval_absent
                v
                a
                env
                (bool_or_false_left (occurs v a) (occurs v b) absent)
                env2
                agree)
              (eval_absent
                v
                b
                env
                (bool_or_false_right (occurs v a) (occurs v b) absent)
                env2
                agree)
  }

pub theorem substitute_absent
      (v : Nat) (s : Nat → Expr) (e : Expr)
    : Equal Bool (occurs v e) False
      → ((w : Nat) → (Equal Nat v w → Bottom) → Equal Expr (s w) (EVar w))
      → Equal Expr (substitute s e) e =
  match e {
    EConst c ↦ λabsent. λfixed. Refl;
    EVar w ↦
      λabsent.
        λfixed.
          fixed
            w
            (λsame.
              trans
                Bool
                False
                (nat_same v w)
                True
                (sym Bool (nat_same v w) False absent)
                (nat_same_complete v w same));
    EAdd a b ↦
      λabsent.
        λfixed.
          expr_add_cong
            (substitute s a)
            a
            (substitute s b)
            b
            (substitute_absent
              v
              s
              a
              (bool_or_false_left (occurs v a) (occurs v b) absent)
              fixed)
            (substitute_absent
              v
              s
              b
              (bool_or_false_right (occurs v a) (occurs v b) absent)
              fixed);
    EMul a b ↦
      λabsent.
        λfixed.
          expr_mul_cong
            (substitute s a)
            a
            (substitute s b)
            b
            (substitute_absent
              v
              s
              a
              (bool_or_false_left (occurs v a) (occurs v b) absent)
              fixed)
            (substitute_absent
              v
              s
              b
              (bool_or_false_right (occurs v a) (occurs v b) absent)
              fixed)
  }

pub theorem eval_coincidence
      (e : Expr) (env1 : Nat → Nat) (env2 : Nat → Nat)
    : ((w : Nat) → Equal Bool (occurs w e) True → Equal Nat (env1 w) (env2 w))
      → Equal Nat (eval env1 e) (eval env2 e) =
  match e {
    EConst c ↦ λagree. Refl;
    EVar v ↦ λagree. agree v (nat_same_complete v v Refl);
    EAdd a b ↦
      λagree.
        add_cong
          (eval env1 a)
          (eval env2 a)
          (eval env1 b)
          (eval env2 b)
          (eval_coincidence a env1 env2 (λw. λh. agree w (or_left (occurs w a) (occurs w b) h)))
          (eval_coincidence
            b
            env1
            env2
            (λw. λh. agree w (or_right (occurs w a) (occurs w b) h)));
    EMul a b ↦
      λagree.
        mul_cong
          (eval env1 a)
          (eval env2 a)
          (eval env1 b)
          (eval env2 b)
          (eval_coincidence a env1 env2 (λw. λh. agree w (or_left (occurs w a) (occurs w b) h)))
          (eval_coincidence
            b
            env1
            env2
            (λw. λh. agree w (or_right (occurs w a) (occurs w b) h)))
  }

pub theorem substitute_coincidence
      (e : Expr) (s : Nat → Expr) (t : Nat → Expr)
    : ((w : Nat) → Equal Bool (occurs w e) True → Equal Expr (s w) (t w))
      → Equal Expr (substitute s e) (substitute t e) =
  match e {
    EConst c ↦ λagree. Refl;
    EVar v ↦ λagree. agree v (nat_same_complete v v Refl);
    EAdd a b ↦
      λagree.
        expr_add_cong
          (substitute s a)
          (substitute t a)
          (substitute s b)
          (substitute t b)
          (substitute_coincidence a s t (λw. λh. agree w (or_left (occurs w a) (occurs w b) h)))
          (substitute_coincidence
            b
            s
            t
            (λw. λh. agree w (or_right (occurs w a) (occurs w b) h)));
    EMul a b ↦
      λagree.
        expr_mul_cong
          (substitute s a)
          (substitute t a)
          (substitute s b)
          (substitute t b)
          (substitute_coincidence a s t (λw. λh. agree w (or_left (occurs w a) (occurs w b) h)))
          (substitute_coincidence
            b
            s
            t
            (λw. λh. agree w (or_right (occurs w a) (occurs w b) h)))
  }

pub theorem substitute_fresh
      (v : Nat) (s : Nat → Expr) (e : Expr)
    : ((w : Nat) → Equal Bool (occurs w e) True → Equal Bool (occurs v (s w)) False)
      → Equal Bool (occurs v (substitute s e)) False =
  match e {
    EConst c ↦ λfresh. Proved;
    EVar w ↦ λfresh. fresh w (nat_same_complete w w Refl);
    EAdd a b ↦
      λfresh.
        trans
          Bool
          (bool_or (occurs v (substitute s a)) (occurs v (substitute s b)))
          (bool_or False (occurs v (substitute s b)))
          False
          (cong
            Bool
            Bool
            (occurs v (substitute s a))
            False
            (λx. bool_or x (occurs v (substitute s b)))
            (substitute_fresh v s a (λw. λh. fresh w (or_left (occurs w a) (occurs w b) h))))
          (substitute_fresh v s b (λw. λh. fresh w (or_right (occurs w a) (occurs w b) h)));
    EMul a b ↦
      λfresh.
        trans
          Bool
          (bool_or (occurs v (substitute s a)) (occurs v (substitute s b)))
          (bool_or False (occurs v (substitute s b)))
          False
          (cong
            Bool
            Bool
            (occurs v (substitute s a))
            False
            (λx. bool_or x (occurs v (substitute s b)))
            (substitute_fresh v s a (λw. λh. fresh w (or_left (occurs w a) (occurs w b) h))))
          (substitute_fresh v s b (λw. λh. fresh w (or_right (occurs w a) (occurs w b) h)))
  }

pub theorem substitute_occurs
      (u : Nat) (w : Nat) (s : Nat → Expr) (e : Expr)
    : Equal Bool (occurs w e) True
      → Equal Bool (occurs u (s w)) True
      → Equal Bool (occurs u (substitute s e)) True =
  match e {
    EConst c ↦ λhw. λhu. absurd hw;
    EVar x ↦
      λhw.
        λhu.
          trans
            Bool
            (occurs u (s x))
            (occurs u (s w))
            True
            (cong Nat Bool x w (λy. occurs u (s y)) (sym Nat w x (nat_same_sound w x hw)))
            hu;
    EAdd a b ↦
      λhw.
        λhu.
          or_cases
            (occurs w a)
            (occurs w b)
            (Equal Bool (bool_or (occurs u (substitute s a)) (occurs u (substitute s b))) True)
            hw
            (λha.
              or_left
                (occurs u (substitute s a))
                (occurs u (substitute s b))
                (substitute_occurs u w s a ha hu))
            (λhb.
              or_right
                (occurs u (substitute s a))
                (occurs u (substitute s b))
                (substitute_occurs u w s b hb hu));
    EMul a b ↦
      λhw.
        λhu.
          or_cases
            (occurs w a)
            (occurs w b)
            (Equal Bool (bool_or (occurs u (substitute s a)) (occurs u (substitute s b))) True)
            hw
            (λha.
              or_left
                (occurs u (substitute s a))
                (occurs u (substitute s b))
                (substitute_occurs u w s a ha hu))
            (λhb.
              or_right
                (occurs u (substitute s a))
                (occurs u (substitute s b))
                (substitute_occurs u w s b hb hu))
  }

pub theorem deriv_fresh
      (u : Nat) (v : Nat) (e : Expr)
    : Equal Bool (occurs u e) False → Equal Bool (occurs u (deriv v e)) False =
  match e {
    EConst c ↦ λabsent. Proved;
    EVar w ↦ λabsent. var_deriv_fresh u (nat_same v w);
    EAdd a b ↦
      λabsent.
        bool_or_false_both
          (occurs u (deriv v a))
          (occurs u (deriv v b))
          (deriv_fresh u v a (bool_or_false_left (occurs u a) (occurs u b) absent))
          (deriv_fresh u v b (bool_or_false_right (occurs u a) (occurs u b) absent));
    EMul a b ↦
      λabsent.
        bool_or_false_both
          (bool_or (occurs u (deriv v a)) (occurs u b))
          (bool_or (occurs u a) (occurs u (deriv v b)))
          (bool_or_false_both
            (occurs u (deriv v a))
            (occurs u b)
            (deriv_fresh u v a (bool_or_false_left (occurs u a) (occurs u b) absent))
            (bool_or_false_right (occurs u a) (occurs u b) absent))
          (bool_or_false_both
            (occurs u a)
            (occurs u (deriv v b))
            (bool_or_false_left (occurs u a) (occurs u b) absent)
            (deriv_fresh u v b (bool_or_false_right (occurs u a) (occurs u b) absent)))
  }

pub theorem normalize_fresh
      (v : Nat) (e : Expr)
    : Equal Bool (occurs v e) False → Equal Bool (occurs v (normalize e)) False =
  monomials_fresh v e

pub theorem expr_pow_fresh
      (v : Nat) (e : Expr) (n : Nat)
    : Equal Bool (occurs v e) False → Equal Bool (occurs v (expr_pow e n)) False =
  match n {
    Zero ↦ λabsent. Proved;
    Suc k ↦
      λabsent.
        bool_or_false_both
          (occurs v (expr_pow e k))
          (occurs v e)
          (expr_pow_fresh v e k absent)
          absent
  }

pub theorem expr_pow_occurs
      (v : Nat) (e : Expr) (k : Nat)
    : Equal Bool (occurs v e) True → Equal Bool (occurs v (expr_pow e (Suc k))) True =
  λpresent. or_right (occurs v (expr_pow e k)) (occurs v e) present

pub theorem deriv_substitute
      (v : Nat)
      (s : Nat → Expr)
      (e : Expr)
      (env : Nat → Nat)
      (hv : Equal Nat (eval env (deriv v (s v))) (Suc Zero))
      (hw : (w : Nat) → (Equal Nat v w → Bottom) → Equal Nat (eval env (deriv v (s w))) Zero)
    : Equal Nat (eval env (deriv v (substitute s e))) (eval (compose_env env s) (deriv v e)) =
  match e {
    EConst c ↦ Proved;
    EVar w ↦
      deriv_substitute_var
        (eval env (deriv v (s w)))
        (compose_env env s)
        (nat_same v w)
        (λhs.
          trans
            Nat
            (eval env (deriv v (s w)))
            (eval env (deriv v (s v)))
            (Suc Zero)
            (cong
              Nat
              Nat
              w
              v
              (λu. eval env (deriv v (s u)))
              (sym Nat v w (nat_same_sound v w hs)))
            hv)
        (λhn. hw w (λheq. hn (nat_same_complete v w heq)));
    EAdd a b ↦
      add_cong
        (eval env (deriv v (substitute s a)))
        (eval (compose_env env s) (deriv v a))
        (eval env (deriv v (substitute s b)))
        (eval (compose_env env s) (deriv v b))
        (deriv_substitute v s a env hv hw)
        (deriv_substitute v s b env hv hw);
    EMul a b ↦
      add_cong
        (mul (eval env (deriv v (substitute s a))) (eval env (substitute s b)))
        (mul (eval (compose_env env s) (deriv v a)) (eval (compose_env env s) b))
        (mul (eval env (substitute s a)) (eval env (deriv v (substitute s b))))
        (mul (eval (compose_env env s) a) (eval (compose_env env s) (deriv v b)))
        (mul_cong
          (eval env (deriv v (substitute s a)))
          (eval (compose_env env s) (deriv v a))
          (eval env (substitute s b))
          (eval (compose_env env s) b)
          (deriv_substitute v s a env hv hw)
          (eval_substitute env s b))
        (mul_cong
          (eval env (substitute s a))
          (eval (compose_env env s) a)
          (eval env (deriv v (substitute s b)))
          (eval (compose_env env s) (deriv v b))
          (eval_substitute env s a)
          (deriv_substitute v s b env hv hw))
  }

pub theorem deriv_const_factor
      (v : Nat) (k : Nat) (e : Expr)
    : IsTrue (poly_eq (deriv v (EMul (EConst k) e)) (EMul (EConst k) (deriv v e))) =
  deriv_absent_factor v (EConst k) e Proved

pub theorem deriv_absent_factor
      (v : Nat) (c : Expr) (e : Expr) (absent : Equal Bool (occurs v c) False)
    : IsTrue (poly_eq (deriv v (EMul c e)) (EMul c (deriv v e))) =
  poly_eq_complete
    (deriv v (EMul c e))
    (EMul c (deriv v e))
    (λenv.
      trans
        Nat
        (add
          (mul (eval env (deriv v c)) (eval env e))
          (mul (eval env c) (eval env (deriv v e))))
        (add Zero (mul (eval env c) (eval env (deriv v e))))
        (mul (eval env c) (eval env (deriv v e)))
        (cong
          Nat
          Nat
          (mul (eval env (deriv v c)) (eval env e))
          Zero
          (λt. add t (mul (eval env c) (eval env (deriv v e))))
          (trans
            Nat
            (mul (eval env (deriv v c)) (eval env e))
            (mul Zero (eval env e))
            Zero
            (cong
              Nat
              Nat
              (eval env (deriv v c))
              Zero
              (λt. mul t (eval env e))
              (deriv_absent v c env absent))
            ((proof zero_l for mul) (eval env e))))
        ((proof zero_l for add) (mul (eval env c) (eval env (deriv v e)))))

pub theorem deriv_absent_factor_right
      (v : Nat) (c : Expr) (e : Expr) (absent : Equal Bool (occurs v c) False)
    : IsTrue (poly_eq (deriv v (EMul e c)) (EMul (deriv v e) c)) =
  poly_eq_complete
    (deriv v (EMul e c))
    (EMul (deriv v e) c)
    (λenv.
      cong
        Nat
        Nat
        (eval env (deriv v c))
        Zero
        (λt. add (mul (eval env (deriv v e)) (eval env c)) (mul (eval env e) t))
        (deriv_absent v c env absent))

pub theorem normalize_poly_eq (e : Expr) : IsTrue (poly_eq (normalize e) e) =
  poly_eq_complete (normalize e) e (λenv. normalize_sound env e)

pub theorem deriv_normalize
      (v : Nat) (e : Expr)
    : IsTrue (poly_eq (deriv v (normalize e)) (deriv v e)) =
  poly_eq_deriv v (normalize e) e (normalize_poly_eq e)

pub theorem substitute_normalize
      (s : Nat → Expr) (e : Expr)
    : IsTrue (poly_eq (substitute s (normalize e)) (substitute s e)) =
  poly_eq_substitute s (normalize e) e (normalize_poly_eq e)

pub theorem poly_eq_normalize
      (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq (normalize e1) (normalize e2)) =
  poly_eq_trans
    (normalize e1)
    e2
    (normalize e2)
    (poly_eq_trans (normalize e1) e1 e2 (normalize_poly_eq e1) h)
    (poly_eq_sym (normalize e2) e2 (normalize_poly_eq e2))

pub fn expr_pow (e : Expr) (n : Nat) : Expr =
  match n {
    Zero ↦ EConst (Suc Zero);
    Suc k ↦ EMul (expr_pow e k) e
  }

pub theorem deriv_expr_pow
      (v : Nat) (e : Expr) (n : Nat)
    : IsTrue
        (poly_eq
          (deriv v (expr_pow e (Suc n)))
          (EMul (EMul (EConst (Suc n)) (expr_pow e n)) (deriv v e))) =
  poly_eq_complete
    (deriv v (expr_pow e (Suc n)))
    (EMul (EMul (EConst (Suc n)) (expr_pow e n)) (deriv v e))
    (λenv. eval_deriv_expr_pow v e n env)

pub theorem expr_pow_add
      (e : Expr) (m : Nat) (n : Nat)
    : IsTrue (poly_eq (expr_pow e (add m n)) (EMul (expr_pow e m) (expr_pow e n))) =
  poly_eq_complete
    (expr_pow e (add m n))
    (EMul (expr_pow e m) (expr_pow e n))
    (λenv. eval_expr_pow_add e m env n)

pub theorem expr_pow_mul
      (e : Expr) (m : Nat) (n : Nat)
    : IsTrue (poly_eq (expr_pow e (mul m n)) (expr_pow (expr_pow e m) n)) =
  match n {
    Zero ↦ poly_eq_refl (EConst (Suc Zero));
    Suc k ↦
      poly_eq_trans
        (expr_pow e (add (mul m k) m))
        (EMul (expr_pow e (mul m k)) (expr_pow e m))
        (EMul (expr_pow (expr_pow e m) k) (expr_pow e m))
        (expr_pow_add e (mul m k) m)
        (poly_eq_mul
          (expr_pow e (mul m k))
          (expr_pow (expr_pow e m) k)
          (expr_pow e m)
          (expr_pow e m)
          (expr_pow_mul e m k)
          (poly_eq_refl (expr_pow e m)))
  }

pub theorem expr_pow_emul
      (a : Expr) (b : Expr) (n : Nat)
    : IsTrue (poly_eq (expr_pow (EMul a b) n) (EMul (expr_pow a n) (expr_pow b n))) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      poly_eq_trans
        (EMul (expr_pow (EMul a b) k) (EMul a b))
        (EMul (EMul (expr_pow a k) (expr_pow b k)) (EMul a b))
        (EMul (EMul (expr_pow a k) a) (EMul (expr_pow b k) b))
        (poly_eq_mul
          (expr_pow (EMul a b) k)
          (EMul (expr_pow a k) (expr_pow b k))
          (EMul a b)
          (EMul a b)
          (expr_pow_emul a b k)
          (poly_eq_refl (EMul a b)))
        (poly_eq_complete
          (EMul (EMul (expr_pow a k) (expr_pow b k)) (EMul a b))
          (EMul (EMul (expr_pow a k) a) (EMul (expr_pow b k) b))
          (λenv.
            mul_interchange
              (eval env (expr_pow a k))
              (eval env (expr_pow b k))
              (eval env a)
              (eval env b)))
  }

pub theorem poly_eq_expr_pow
      (n : Nat) (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq (expr_pow e1 n) (expr_pow e2 n)) =
  match n {
    Zero ↦ Proved;
    Suc k ↦ poly_eq_mul (expr_pow e1 k) (expr_pow e2 k) e1 e2 (poly_eq_expr_pow k e1 e2 h) h
  }

pub theorem substitute_expr_pow
      (s : Nat → Expr) (e : Expr) (n : Nat)
    : Equal Expr (substitute s (expr_pow e n)) (expr_pow (substitute s e) n) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      cong
        Expr
        Expr
        (substitute s (expr_pow e k))
        (expr_pow (substitute s e) k)
        (λx. EMul x (substitute s e))
        (substitute_expr_pow s e k)
  }

pub fn deriv_iter (v : Nat) (n : Nat) (e : Expr) : Expr =
  match n {
    Zero ↦ e;
    Suc k ↦ deriv_iter v k (deriv v e)
  }

pub theorem deriv_iter_var_pow
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v n (expr_pow (EVar v) n)) (EConst (factorial n))) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      poly_eq_trans
        (deriv_iter v k (deriv v (expr_pow (EVar v) (Suc k))))
        (EMul (EConst (Suc k)) (deriv_iter v k (expr_pow (EVar v) k)))
        (EConst (factorial (Suc k)))
        (deriv_iter_var_pow_step v k k)
        (poly_eq_trans
          (EMul (EConst (Suc k)) (deriv_iter v k (expr_pow (EVar v) k)))
          (EMul (EConst (Suc k)) (EConst (factorial k)))
          (EConst (factorial (Suc k)))
          (poly_eq_mul
            (EConst (Suc k))
            (EConst (Suc k))
            (deriv_iter v k (expr_pow (EVar v) k))
            (EConst (factorial k))
            (poly_eq_refl (EConst (Suc k)))
            (deriv_iter_var_pow v k))
          (poly_eq_complete
            (EMul (EConst (Suc k)) (EConst (factorial k)))
            (EConst (factorial (Suc k)))
            (λenv. Refl)))
  }

pub theorem deriv_iter_var_pow_vanishes
      (v : Nat) (n : Nat)
    : IsTrue (poly_eq (deriv_iter v (Suc n) (expr_pow (EVar v) n)) (EConst Zero)) =
  trans
    Bool
    (poly_eq (deriv_iter v (Suc n) (expr_pow (EVar v) n)) (EConst Zero))
    (poly_eq (deriv v (deriv_iter v n (expr_pow (EVar v) n))) (EConst Zero))
    True
    (cong
      Expr
      Bool
      (deriv_iter v (Suc n) (expr_pow (EVar v) n))
      (deriv v (deriv_iter v n (expr_pow (EVar v) n)))
      (λt. poly_eq t (EConst Zero))
      (deriv_iter_outer v n (expr_pow (EVar v) n)))
    (poly_eq_deriv
      v
      (deriv_iter v n (expr_pow (EVar v) n))
      (EConst (factorial n))
      (deriv_iter_var_pow v n))

pub theorem deriv_iter_add
      (v : Nat) (n : Nat) (a : Expr) (b : Expr)
    : Equal Expr (deriv_iter v n (EAdd a b)) (EAdd (deriv_iter v n a) (deriv_iter v n b)) =
  match n {
    Zero ↦ Refl;
    Suc k ↦ deriv_iter_add v k (deriv v a) (deriv v b)
  }

theorem expr_add_cong
      (a1 : Expr)
      (a2 : Expr)
      (b1 : Expr)
      (b2 : Expr)
      (p : Equal Expr a1 a2)
      (q : Equal Expr b1 b2)
    : Equal Expr (EAdd a1 b1) (EAdd a2 b2) =
  trans
    Expr
    (EAdd a1 b1)
    (EAdd a2 b1)
    (EAdd a2 b2)
    (cong Expr Expr a1 a2 (λx. EAdd x b1) p)
    (cong Expr Expr b1 b2 (λx. EAdd a2 x) q)

theorem expr_mul_cong
      (a1 : Expr)
      (a2 : Expr)
      (b1 : Expr)
      (b2 : Expr)
      (p : Equal Expr a1 a2)
      (q : Equal Expr b1 b2)
    : Equal Expr (EMul a1 b1) (EMul a2 b2) =
  trans
    Expr
    (EMul a1 b1)
    (EMul a2 b1)
    (EMul a2 b2)
    (cong Expr Expr a1 a2 (λx. EMul x b1) p)
    (cong Expr Expr b1 b2 (λx. EMul a2 x) q)

fn shift_env (env : Nat → Nat) (v : Nat) : Nat = env (Suc v)

fn add_const (c : Nat) (p : Poly) : Poly =
  match p {
    PConst d ↦ PConst (add c d);
    PHorner p0 q ↦ PHorner (add_const c p0) q
  }

fn add_poly (p : Poly) (r : Poly) : Poly =
  match p {
    PConst c ↦ add_const c r;
    PHorner p0 q ↦
      match r {
        PConst d ↦ PHorner (add_const d p0) q;
        PHorner r0 s ↦ PHorner (add_poly p0 r0) (add_poly q s)
      }
  }

fn var_poly (v : Nat) (c : Nat) : Poly =
  match v {
    Zero ↦ PHorner (PConst Zero) (PConst c);
    Suc w ↦ PHorner (var_poly w c) (PConst Zero)
  }

fn mul_var (p : Poly) (v : Nat) : Poly =
  match p {
    PConst c ↦ var_poly v c;
    PHorner p0 q ↦
      match v {
        Zero ↦ PHorner (PConst Zero) (PHorner p0 q);
        Suc w ↦ PHorner (mul_var p0 w) (mul_var q (Suc w))
      }
  }

fn vars_poly (vs : List Nat) (k : Nat) : Poly =
  match vs {
    Nil ↦ PConst (Suc k);
    Cons v rest ↦ mul_var (vars_poly rest k) v
  }

fn monomials_poly (ms : List Monomial) : Poly =
  match ms {
    Nil ↦ PConst Zero;
    Cons m rest ↦
      match m {
        Mono k vs ↦ add_poly (vars_poly vs k) (monomials_poly rest)
      }
  }

fn mk_horner (p : Poly) (q : Poly) : Poly =
  match q {
    PConst c ↦
      match c {
        Zero ↦
          match p {
            PConst d ↦ PConst d;
            PHorner p1 q1 ↦ PHorner (PHorner p1 q1) (PConst Zero)
          };
        Suc c1 ↦ PHorner p (PConst (Suc c1))
      };
    PHorner q1 q2 ↦ PHorner p (PHorner q1 q2)
  }

fn canon (p : Poly) : Poly =
  match p {
    PConst c ↦ PConst c;
    PHorner p0 q ↦ mk_horner (canon p0) (canon q)
  }

fn nondegenerate (p : Poly) (q : Poly) : Bool =
  match q {
    PConst c ↦
      match c {
        Zero ↦
          match p {
            PConst d ↦ False;
            PHorner p1 q1 ↦ True
          };
        Suc c1 ↦ True
      };
    PHorner q1 q2 ↦ True
  }

fn is_canonical (p : Poly) : Bool =
  match p {
    PConst c ↦ True;
    PHorner p0 q ↦ bool_and (nondegenerate p0 q) (bool_and (is_canonical p0) (is_canonical q))
  }

fn is_zero_poly (p : Poly) : Bool =
  match p {
    PConst c ↦
      match c {
        Zero ↦ True;
        Suc c1 ↦ False
      };
    PHorner p0 q ↦ False
  }

fn nat_same (a : Nat) (b : Nat) : Bool = bool_and (leq_nat a b) (leq_nat b a)

fn poly_same (p : Poly) (r : Poly) : Bool =
  match p {
    PConst c ↦
      match r {
        PConst d ↦ nat_same c d;
        PHorner r0 s ↦ False
      };
    PHorner p0 q ↦
      match r {
        PConst d ↦ False;
        PHorner r0 s ↦ bool_and (poly_same p0 r0) (poly_same q s)
      }
  }

fn cons_env (x : Nat) (g : Nat → Nat) (v : Nat) : Nat =
  match v {
    Zero ↦ x;
    Suc w ↦ g w
  }

fn one_env (v : Nat) : Nat = Suc Zero

theorem add_cong
      (a1 : Nat) (a2 : Nat) (b1 : Nat) (b2 : Nat) (p : Equal Nat a1 a2) (q : Equal Nat b1 b2)
    : Equal Nat (add a1 b1) (add a2 b2) =
  trans
    Nat
    (add a1 b1)
    (add a2 b1)
    (add a2 b2)
    (cong Nat Nat a1 a2 (λt. add t b1) p)
    (cong Nat Nat b1 b2 (λt. add a2 t) q)

theorem mul_cong
      (a1 : Nat) (a2 : Nat) (b1 : Nat) (b2 : Nat) (p : Equal Nat a1 a2) (q : Equal Nat b1 b2)
    : Equal Nat (mul a1 b1) (mul a2 b2) =
  trans
    Nat
    (mul a1 b1)
    (mul a2 b1)
    (mul a2 b2)
    (cong Nat Nat a1 a2 (λt. mul t b1) p)
    (cong Nat Nat b1 b2 (λt. mul a2 t) q)

theorem add_interchange
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat (add (add a b) (add c d)) (add (add a c) (add b d)) =
  trans
    Nat
    (add (add a b) (add c d))
    (add a (add b (add c d)))
    (add (add a c) (add b d))
    (sym
      Nat
      (add a (add b (add c d)))
      (add (add a b) (add c d))
      ((proof assoc for add) a b (add c d)))
    (trans
      Nat
      (add a (add b (add c d)))
      (add a (add c (add b d)))
      (add (add a c) (add b d))
      (cong
        Nat
        Nat
        (add b (add c d))
        (add c (add b d))
        (λt. add a t)
        (trans
          Nat
          (add b (add c d))
          (add (add b c) d)
          (add c (add b d))
          ((proof assoc for add) b c d)
          (trans
            Nat
            (add (add b c) d)
            (add (add c b) d)
            (add c (add b d))
            (cong Nat Nat (add b c) (add c b) (λt. add t d) ((proof comm for add) b c))
            (sym Nat (add c (add b d)) (add (add c b) d) ((proof assoc for add) c b d)))))
      ((proof assoc for add) a c (add b d)))

theorem add_swap_tail
      (d : Nat) (a : Nat) (m : Nat)
    : Equal Nat (add (add d a) m) (add (add a m) d) =
  trans
    Nat
    (add (add d a) m)
    (add (add a d) m)
    (add (add a m) d)
    (cong Nat Nat (add d a) (add a d) (λt. add t m) ((proof comm for add) d a))
    (trans
      Nat
      (add (add a d) m)
      (add a (add d m))
      (add (add a m) d)
      (sym Nat (add a (add d m)) (add (add a d) m) ((proof assoc for add) a d m))
      (trans
        Nat
        (add a (add d m))
        (add a (add m d))
        (add (add a m) d)
        (cong Nat Nat (add d m) (add m d) (λt. add a t) ((proof comm for add) d m))
        ((proof assoc for add) a m d)))

theorem mul_swap_right
      (q : Nat) (y : Nat) (x : Nat)
    : Equal Nat (mul (mul q y) x) (mul (mul q x) y) =
  trans
    Nat
    (mul (mul q y) x)
    (mul q (mul y x))
    (mul (mul q x) y)
    (sym Nat (mul q (mul y x)) (mul (mul q y) x) ((proof assoc for mul) q y x))
    (trans
      Nat
      (mul q (mul y x))
      (mul q (mul x y))
      (mul (mul q x) y)
      (cong Nat Nat (mul y x) (mul x y) (λt. mul q t) ((proof comm for mul) y x))
      ((proof assoc for mul) q x y))

theorem mul_rotate
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Nat (mul (mul a b) c) (mul a (mul c b)) =
  trans
    Nat
    (mul (mul a b) c)
    (mul a (mul b c))
    (mul a (mul c b))
    (sym Nat (mul a (mul b c)) (mul (mul a b) c) ((proof assoc for mul) a b c))
    (cong Nat Nat (mul b c) (mul c b) (λt. mul a t) ((proof comm for mul) b c))

theorem add_const_sound
      (p : Poly)
    : (env : Nat → Nat)
      → (c : Nat)
      → Equal Nat (eval_poly env (add_const c p)) (add c (eval_poly env p)) =
  match p {
    PConst d ↦ λenv. λc. Refl;
    PHorner p0 q ↦
      λenv.
        λc.
          trans
            Nat
            (add
              (eval_poly (shift_env env) (add_const c p0))
              (mul (eval_poly env q) (env Zero)))
            (add (add c (eval_poly (shift_env env) p0)) (mul (eval_poly env q) (env Zero)))
            (add c (add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero))))
            (cong
              Nat
              Nat
              (eval_poly (shift_env env) (add_const c p0))
              (add c (eval_poly (shift_env env) p0))
              (λt. add t (mul (eval_poly env q) (env Zero)))
              (add_const_sound p0 (shift_env env) c))
            (sym
              Nat
              (add c (add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero))))
              (add (add c (eval_poly (shift_env env) p0)) (mul (eval_poly env q) (env Zero)))
              ((proof assoc for add)
                c
                (eval_poly (shift_env env) p0)
                (mul (eval_poly env q) (env Zero))))
  }

theorem add_poly_sound
      (p : Poly)
    : (r : Poly)
      → (env : Nat → Nat)
      → Equal Nat (eval_poly env (add_poly p r)) (add (eval_poly env p) (eval_poly env r)) =
  match p {
    PConst c ↦ λr. λenv. add_const_sound r env c;
    PHorner p0 q ↦
      λr.
        match r {
          PConst d ↦
            λenv.
              trans
                Nat
                (add
                  (eval_poly (shift_env env) (add_const d p0))
                  (mul (eval_poly env q) (env Zero)))
                (add (add d (eval_poly (shift_env env) p0)) (mul (eval_poly env q) (env Zero)))
                (add (add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero))) d)
                (cong
                  Nat
                  Nat
                  (eval_poly (shift_env env) (add_const d p0))
                  (add d (eval_poly (shift_env env) p0))
                  (λt. add t (mul (eval_poly env q) (env Zero)))
                  (add_const_sound p0 (shift_env env) d))
                (add_swap_tail
                  d
                  (eval_poly (shift_env env) p0)
                  (mul (eval_poly env q) (env Zero)));
          PHorner r0 s ↦
            λenv.
              trans
                Nat
                (add
                  (eval_poly (shift_env env) (add_poly p0 r0))
                  (mul (eval_poly env (add_poly q s)) (env Zero)))
                (add
                  (add (eval_poly (shift_env env) p0) (eval_poly (shift_env env) r0))
                  (add (mul (eval_poly env q) (env Zero)) (mul (eval_poly env s) (env Zero))))
                (add
                  (add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero)))
                  (add (eval_poly (shift_env env) r0) (mul (eval_poly env s) (env Zero))))
                (add_cong
                  (eval_poly (shift_env env) (add_poly p0 r0))
                  (add (eval_poly (shift_env env) p0) (eval_poly (shift_env env) r0))
                  (mul (eval_poly env (add_poly q s)) (env Zero))
                  (add (mul (eval_poly env q) (env Zero)) (mul (eval_poly env s) (env Zero)))
                  (add_poly_sound p0 r0 (shift_env env))
                  (trans
                    Nat
                    (mul (eval_poly env (add_poly q s)) (env Zero))
                    (mul (add (eval_poly env q) (eval_poly env s)) (env Zero))
                    (add (mul (eval_poly env q) (env Zero)) (mul (eval_poly env s) (env Zero)))
                    (cong
                      Nat
                      Nat
                      (eval_poly env (add_poly q s))
                      (add (eval_poly env q) (eval_poly env s))
                      (λt. mul t (env Zero))
                      (add_poly_sound q s env))
                    (mul_add_distrib_l (eval_poly env q) (eval_poly env s) (env Zero))))
                (add_interchange
                  (eval_poly (shift_env env) p0)
                  (eval_poly (shift_env env) r0)
                  (mul (eval_poly env q) (env Zero))
                  (mul (eval_poly env s) (env Zero)))
        }
  }

theorem var_poly_sound
      (v : Nat)
    : (env : Nat → Nat) → (c : Nat) → Equal Nat (eval_poly env (var_poly v c)) (mul c (env v)) =
  match v {
    Zero ↦ λenv. λc. (proof zero_l for add) (mul c (env Zero));
    Suc w ↦
      λenv.
        λc.
          add_cong
            (eval_poly (shift_env env) (var_poly w c))
            (mul c (env (Suc w)))
            (mul Zero (env Zero))
            Zero
            (var_poly_sound w (shift_env env) c)
            ((proof zero_l for mul) (env Zero))
  }

theorem mul_var_sound
      (p : Poly)
    : (v : Nat)
      → (env : Nat → Nat)
      → Equal Nat (eval_poly env (mul_var p v)) (mul (eval_poly env p) (env v)) =
  match p {
    PConst c ↦ λv. λenv. var_poly_sound v env c;
    PHorner p0 q ↦
      λv.
        match v {
          Zero ↦ λenv. (proof zero_l for add) (mul (eval_poly env (PHorner p0 q)) (env Zero));
          Suc w ↦
            λenv.
              trans
                Nat
                (add
                  (eval_poly (shift_env env) (mul_var p0 w))
                  (mul (eval_poly env (mul_var q (Suc w))) (env Zero)))
                (add
                  (mul (eval_poly (shift_env env) p0) (env (Suc w)))
                  (mul (mul (eval_poly env q) (env (Suc w))) (env Zero)))
                (mul
                  (add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero)))
                  (env (Suc w)))
                (add_cong
                  (eval_poly (shift_env env) (mul_var p0 w))
                  (mul (eval_poly (shift_env env) p0) (env (Suc w)))
                  (mul (eval_poly env (mul_var q (Suc w))) (env Zero))
                  (mul (mul (eval_poly env q) (env (Suc w))) (env Zero))
                  (mul_var_sound p0 w (shift_env env))
                  (cong
                    Nat
                    Nat
                    (eval_poly env (mul_var q (Suc w)))
                    (mul (eval_poly env q) (env (Suc w)))
                    (λt. mul t (env Zero))
                    (mul_var_sound q (Suc w) env)))
                (trans
                  Nat
                  (add
                    (mul (eval_poly (shift_env env) p0) (env (Suc w)))
                    (mul (mul (eval_poly env q) (env (Suc w))) (env Zero)))
                  (add
                    (mul (eval_poly (shift_env env) p0) (env (Suc w)))
                    (mul (mul (eval_poly env q) (env Zero)) (env (Suc w))))
                  (mul
                    (add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero)))
                    (env (Suc w)))
                  (cong
                    Nat
                    Nat
                    (mul (mul (eval_poly env q) (env (Suc w))) (env Zero))
                    (mul (mul (eval_poly env q) (env Zero)) (env (Suc w)))
                    (λt. add (mul (eval_poly (shift_env env) p0) (env (Suc w))) t)
                    (mul_swap_right (eval_poly env q) (env (Suc w)) (env Zero)))
                  (sym
                    Nat
                    (mul
                      (add (eval_poly (shift_env env) p0) (mul (eval_poly env q) (env Zero)))
                      (env (Suc w)))
                    (add
                      (mul (eval_poly (shift_env env) p0) (env (Suc w)))
                      (mul (mul (eval_poly env q) (env Zero)) (env (Suc w))))
                    (mul_add_distrib_l
                      (eval_poly (shift_env env) p0)
                      (mul (eval_poly env q) (env Zero))
                      (env (Suc w)))))
        }
  }

theorem vars_poly_sound
      (vs : List Nat)
    : (k : Nat)
      → (env : Nat → Nat)
      → Equal Nat (eval_poly env (vars_poly vs k)) (eval_monomial env (Mono k vs)) =
  match vs {
    Nil ↦ λk. λenv. sym Nat (mul (Suc k) (Suc Zero)) (Suc k) ((proof one_r for mul) (Suc k));
    Cons v rest ↦
      λk.
        λenv.
          trans
            Nat
            (eval_poly env (mul_var (vars_poly rest k) v))
            (mul (eval_poly env (vars_poly rest k)) (env v))
            (mul (Suc k) (mul (env v) (var_product env rest)))
            (mul_var_sound (vars_poly rest k) v env)
            (trans
              Nat
              (mul (eval_poly env (vars_poly rest k)) (env v))
              (mul (mul (Suc k) (var_product env rest)) (env v))
              (mul (Suc k) (mul (env v) (var_product env rest)))
              (cong
                Nat
                Nat
                (eval_poly env (vars_poly rest k))
                (mul (Suc k) (var_product env rest))
                (λt. mul t (env v))
                (vars_poly_sound rest k env))
              (mul_rotate (Suc k) (var_product env rest) (env v)))
  }

theorem monomials_poly_sound
      (ms : List Monomial)
    : (env : Nat → Nat)
      → Equal Nat (eval_poly env (monomials_poly ms)) (eval_monomials env ms) =
  match ms {
    Nil ↦ λenv. Proved;
    Cons m rest ↦
      match m {
        Mono k vs ↦
          λenv.
            trans
              Nat
              (eval_poly env (add_poly (vars_poly vs k) (monomials_poly rest)))
              (add (eval_poly env (vars_poly vs k)) (eval_poly env (monomials_poly rest)))
              (add (eval_monomial env (Mono k vs)) (eval_monomials env rest))
              (add_poly_sound (vars_poly vs k) (monomials_poly rest) env)
              (add_cong
                (eval_poly env (vars_poly vs k))
                (eval_monomial env (Mono k vs))
                (eval_poly env (monomials_poly rest))
                (eval_monomials env rest)
                (vars_poly_sound vs k env)
                (monomials_poly_sound rest env))
      }
  }

theorem mk_horner_sound
      (q : Poly)
    : (p : Poly)
      → (env : Nat → Nat)
      → Equal Nat (eval_poly env (mk_horner p q)) (eval_poly env (PHorner p q)) =
  match q {
    PConst c ↦
      match c {
        Zero ↦
          λp.
            match p {
              PConst d ↦
                λenv.
                  sym
                    Nat
                    (add d (mul Zero (env Zero)))
                    d
                    (cong
                      Nat
                      Nat
                      (mul Zero (env Zero))
                      Zero
                      (λt. add d t)
                      ((proof zero_l for mul) (env Zero)));
              PHorner p1 q1 ↦ λenv. Refl
            };
        Suc c1 ↦ λp. λenv. Refl
      };
    PHorner q1 q2 ↦ λp. λenv. Refl
  }

theorem canon_sound
      (p : Poly)
    : (env : Nat → Nat) → Equal Nat (eval_poly env (canon p)) (eval_poly env p) =
  match p {
    PConst c ↦ λenv. Refl;
    PHorner p0 q ↦
      λenv.
        trans
          Nat
          (eval_poly env (mk_horner (canon p0) (canon q)))
          (eval_poly env (PHorner (canon p0) (canon q)))
          (eval_poly env (PHorner p0 q))
          (mk_horner_sound (canon q) (canon p0) env)
          (add_cong
            (eval_poly (shift_env env) (canon p0))
            (eval_poly (shift_env env) p0)
            (mul (eval_poly env (canon q)) (env Zero))
            (mul (eval_poly env q) (env Zero))
            (canon_sound p0 (shift_env env))
            (cong
              Nat
              Nat
              (eval_poly env (canon q))
              (eval_poly env q)
              (λt. mul t (env Zero))
              (canon_sound q env)))
  }

theorem mk_horner_canonical
      (q : Poly)
    : (p : Poly)
      → IsTrue (is_canonical p)
      → IsTrue (is_canonical q)
      → IsTrue (is_canonical (mk_horner p q)) =
  match q {
    PConst c ↦
      match c {
        Zero ↦
          λp.
            match p {
              PConst d ↦ λhp. λhq. Proved;
              PHorner p1 q1 ↦
                λhp.
                  λhq. (proof intro for bool_and) (is_canonical (PHorner p1 q1)) True hp Proved
            };
        Suc c1 ↦ λp. λhp. λhq. (proof intro for bool_and) (is_canonical p) True hp Proved
      };
    PHorner q1 q2 ↦
      λp.
        λhp.
          λhq. (proof intro for bool_and) (is_canonical p) (is_canonical (PHorner q1 q2)) hp hq
  }

theorem canon_canonical (p : Poly) : IsTrue (is_canonical (canon p)) =
  match p {
    PConst c ↦ Proved;
    PHorner p0 q ↦
      mk_horner_canonical (canon q) (canon p0) (canon_canonical p0) (canon_canonical q)
  }

theorem suc_leq_self (a : Nat) : IsTrue (leq_nat (Suc a) a) → Bottom =
  match a {
    Zero ↦ λh. h;
    Suc a2 ↦ λh. suc_leq_self a2 h
  }

theorem mul_positive
      (a : Nat) (b : Nat)
    : IsTrue (leq_nat (Suc Zero) a)
      → IsTrue (leq_nat (Suc Zero) b)
      → IsTrue (leq_nat (Suc Zero) (mul a b)) =
  match b {
    Zero ↦ λha. λhb. absurd hb;
    Suc b2 ↦
      λha.
        λhb.
          (proof trans for leq_nat)
            (Suc Zero)
            a
            (add (mul a b2) a)
            ha
            (leq_nat_add_right_bound (mul a b2) a)
  }

theorem mul_ge_right
      (q : Nat) (k : Nat)
    : IsTrue (leq_nat (Suc Zero) q) → IsTrue (leq_nat k (mul q k)) =
  match q {
    Zero ↦ λh. absurd h;
    Suc q2 ↦
      λh.
        J
          (λy _. IsTrue (leq_nat k y))
          (leq_nat_add_right_bound (mul k q2) k)
          ((proof comm for mul) k (Suc q2))
  }

theorem mul_cancel_positive
      (a : Nat) (b : Nat) (x : Nat)
    : IsTrue (leq_nat (Suc Zero) x) → Equal Nat (mul a x) (mul b x) → Equal Nat a b =
  match x {
    Zero ↦ λhx. λh. absurd hx;
    Suc k ↦ λhx. λh. (proof cancel_r for mul) a b k h
  }

theorem add_cancel_right
      (a : Nat) (b : Nat)
    : (c : Nat) → Equal Nat (add a c) (add b c) → Equal Nat a b =
  λc.
    match c {
      Zero ↦ λh. h;
      Suc c2 ↦
        λh.
          add_cancel_right
            a
            b
            c2
            (cong Nat Nat (Suc (add a c2)) (Suc (add b c2)) (λn. sub n (Suc Zero)) h)
    }

theorem add_cancel_left
      (a : Nat) (b : Nat) (c : Nat) (h : Equal Nat (add a b) (add a c))
    : Equal Nat b c =
  add_cancel_right
    b
    c
    a
    (trans
      Nat
      (add b a)
      (add a b)
      (add c a)
      ((proof comm for add) b a)
      (trans Nat (add a b) (add a c) (add c a) h ((proof comm for add) a c)))

theorem remainder_unique
      (x : Nat) (a : Nat) (b : Nat) (m : Nat)
    : (n : Nat)
      → IsTrue (leq_nat (Suc a) x)
      → IsTrue (leq_nat (Suc b) x)
      → Equal Nat (add a (mul x m)) (add b (mul x n))
      → Equal Nat a b =
  match m {
    Zero ↦
      λn.
        match n {
          Zero ↦ λha. λhb. λh. h;
          Suc n2 ↦
            λha.
              λhb.
                λh.
                  absurd
                    (suc_leq_self
                      a
                      ((proof trans for leq_nat)
                        (Suc a)
                        x
                        a
                        ha
                        (J
                          (λy _. IsTrue (leq_nat x y))
                          ((proof trans for leq_nat)
                            x
                            (add (mul x n2) x)
                            (add b (add (mul x n2) x))
                            (leq_nat_add_right_bound (mul x n2) x)
                            (leq_nat_add_right_bound b (add (mul x n2) x)))
                          (sym Nat a (add b (add (mul x n2) x)) h))))
        };
    Suc m2 ↦
      λn.
        match n {
          Zero ↦
            λha.
              λhb.
                λh.
                  absurd
                    (suc_leq_self
                      b
                      ((proof trans for leq_nat)
                        (Suc b)
                        x
                        b
                        hb
                        (J
                          (λy _. IsTrue (leq_nat x y))
                          ((proof trans for leq_nat)
                            x
                            (add (mul x m2) x)
                            (add a (add (mul x m2) x))
                            (leq_nat_add_right_bound (mul x m2) x)
                            (leq_nat_add_right_bound a (add (mul x m2) x)))
                          h)));
          Suc n2 ↦
            λha.
              λhb.
                λh.
                  remainder_unique
                    x
                    a
                    b
                    m2
                    n2
                    ha
                    hb
                    (add_cancel_right
                      (add a (mul x m2))
                      (add b (mul x n2))
                      x
                      (trans
                        Nat
                        (add (add a (mul x m2)) x)
                        (add a (add (mul x m2) x))
                        (add (add b (mul x n2)) x)
                        (sym
                          Nat
                          (add a (add (mul x m2) x))
                          (add (add a (mul x m2)) x)
                          ((proof assoc for add) a (mul x m2) x))
                        (trans
                          Nat
                          (add a (add (mul x m2) x))
                          (add b (add (mul x n2) x))
                          (add (add b (mul x n2)) x)
                          h
                          ((proof assoc for add) b (mul x n2) x))))
        }
  }

theorem cons_positive
      (x : Nat)
      (g : Nat → Nat)
      (hx : IsTrue (leq_nat (Suc Zero) x))
      (hg : (v : Nat) → IsTrue (leq_nat (Suc Zero) (g v)))
    : (v : Nat) → IsTrue (leq_nat (Suc Zero) (cons_env x g v)) =
  λv.
    match v {
      Zero ↦ hx;
      Suc w ↦ hg w
    }

theorem shift_cons_eval
      (x : Nat) (g : Nat → Nat) (p : Poly)
    : Equal Nat (eval_poly (shift_env (cons_env x g)) p) (eval_poly g p) =
  cong (Nat → Nat) Nat (shift_env (cons_env x g)) g (λe. eval_poly e p) (λv. Refl)

theorem horner_positive
      (q : Poly)
    : (p0 : Poly)
      → (IsTrue
          (is_canonical p0)
          → Equal
          Bool
          (is_zero_poly p0)
          False
          → (env : Nat → Nat)
          → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
          → IsTrue
          (leq_nat (Suc Zero) (eval_poly env p0)))
      → (IsTrue
          (is_canonical q)
          → Equal
          Bool
          (is_zero_poly q)
          False
          → (env : Nat → Nat)
          → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
          → IsTrue
          (leq_nat (Suc Zero) (eval_poly env q)))
      → IsTrue (is_canonical (PHorner p0 q))
      → (env : Nat → Nat)
      → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
      → IsTrue (leq_nat (Suc Zero) (eval_poly env (PHorner p0 q))) =
  match q {
    PConst c ↦
      match c {
        Zero ↦
          λp0.
            match p0 {
              PConst d ↦ λihp. λihq. λhc. absurd hc;
              PHorner a b ↦
                λihp.
                  λihq.
                    λhc.
                      λenv.
                        λhpos.
                          (proof trans for leq_nat)
                            (Suc Zero)
                            (eval_poly (shift_env env) (PHorner a b))
                            (add
                              (eval_poly (shift_env env) (PHorner a b))
                              (mul Zero (env Zero)))
                            (ihp
                              ((proof left for bool_and) (is_canonical (PHorner a b)) True hc)
                              Proved
                              (shift_env env)
                              (λv. hpos (Suc v)))
                            (leq_nat_add_left_bound
                              (eval_poly (shift_env env) (PHorner a b))
                              (mul Zero (env Zero)))
            };
        Suc c1 ↦
          λp0.
            λihp.
              λihq.
                λhc.
                  λenv.
                    λhpos.
                      (proof trans for leq_nat)
                        (Suc Zero)
                        (mul (Suc c1) (env Zero))
                        (add (eval_poly (shift_env env) p0) (mul (Suc c1) (env Zero)))
                        (mul_positive (Suc c1) (env Zero) Proved (hpos Zero))
                        (leq_nat_add_right_bound
                          (eval_poly (shift_env env) p0)
                          (mul (Suc c1) (env Zero)))
      };
    PHorner q1 q2 ↦
      λp0.
        λihp.
          λihq.
            λhc.
              λenv.
                λhpos.
                  (proof trans for leq_nat)
                    (Suc Zero)
                    (mul (eval_poly env (PHorner q1 q2)) (env Zero))
                    (add
                      (eval_poly (shift_env env) p0)
                      (mul (eval_poly env (PHorner q1 q2)) (env Zero)))
                    (mul_positive
                      (eval_poly env (PHorner q1 q2))
                      (env Zero)
                      (ihq
                        ((proof right for bool_and)
                          (is_canonical p0)
                          (is_canonical (PHorner q1 q2))
                          hc)
                        Proved
                        env
                        hpos)
                      (hpos Zero))
                    (leq_nat_add_right_bound
                      (eval_poly (shift_env env) p0)
                      (mul (eval_poly env (PHorner q1 q2)) (env Zero)))
  }

theorem canonical_positive
      (p : Poly)
    : IsTrue (is_canonical p)
      → Equal Bool (is_zero_poly p) False
      → (env : Nat → Nat)
      → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
      → IsTrue (leq_nat (Suc Zero) (eval_poly env p)) =
  match p {
    PConst c ↦
      match c {
        Zero ↦ λhc. λhz. absurd hz;
        Suc c1 ↦ λhc. λhz. λenv. λhpos. Proved
      };
    PHorner p0 q ↦
      λhc. λhz. horner_positive q p0 (canonical_positive p0) (canonical_positive q) hc
  }

theorem nonzero_horner_exceeds
      (a : Nat) (q : Nat) (b : Nat)
    : IsTrue (leq_nat (Suc Zero) q) → Equal Nat (add a (mul q (Suc b))) b → Bottom =
  λhq.
    λh.
      suc_leq_self
        b
        (J
          (λy _. IsTrue (leq_nat (Suc b) y))
          ((proof trans for leq_nat)
            (Suc b)
            (mul q (Suc b))
            (add a (mul q (Suc b)))
            (mul_ge_right q (Suc b) hq)
            (leq_nat_add_right_bound a (mul q (Suc b))))
          h)

theorem horner_const
      (q : Poly)
    : (p0 : Poly)
      → ((b : Nat)
          → IsTrue
          (is_canonical p0)
          → ((env : Nat → Nat)
            → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
            → Equal
            Nat
            (eval_poly env p0)
            b)
          → Equal
          Poly
          p0
          (PConst b))
      → (b : Nat)
      → IsTrue (is_canonical (PHorner p0 q))
      → ((env : Nat → Nat)
          → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
          → Equal
          Nat
          (eval_poly env (PHorner p0 q))
          b)
      → Equal Poly (PHorner p0 q) (PConst b) =
  match q {
    PConst c ↦
      match c {
        Zero ↦
          λp0.
            match p0 {
              PConst d ↦ λihc. λb. λhc. λh. absurd hc;
              PHorner a e ↦
                λihc.
                  λb.
                    λhc.
                      λh.
                        absurd
                          (ihc
                            b
                            ((proof left for bool_and) (is_canonical (PHorner a e)) True hc)
                            (λg.
                              λhg.
                                trans
                                  Nat
                                  (eval_poly g (PHorner a e))
                                  (eval_poly (shift_env (cons_env (Suc Zero) g)) (PHorner a e))
                                  b
                                  (sym
                                    Nat
                                    (eval_poly
                                      (shift_env (cons_env (Suc Zero) g))
                                      (PHorner a e))
                                    (eval_poly g (PHorner a e))
                                    (shift_cons_eval (Suc Zero) g (PHorner a e)))
                                  (h
                                    (cons_env (Suc Zero) g)
                                    (cons_positive (Suc Zero) g Proved hg))))
            };
        Suc c1 ↦
          λp0.
            λihc.
              λb.
                λhc.
                  λh.
                    absurd
                      (nonzero_horner_exceeds
                        (eval_poly (shift_env (cons_env (Suc b) one_env)) p0)
                        (Suc c1)
                        b
                        Proved
                        (h
                          (cons_env (Suc b) one_env)
                          (cons_positive (Suc b) one_env Proved (λv. Proved))))
      };
    PHorner q1 q2 ↦
      λp0.
        λihc.
          λb.
            λhc.
              λh.
                absurd
                  (nonzero_horner_exceeds
                    (eval_poly (shift_env (cons_env (Suc b) one_env)) p0)
                    (eval_poly (cons_env (Suc b) one_env) (PHorner q1 q2))
                    b
                    (canonical_positive
                      (PHorner q1 q2)
                      ((proof right for bool_and)
                        (is_canonical p0)
                        (is_canonical (PHorner q1 q2))
                        hc)
                      Proved
                      (cons_env (Suc b) one_env)
                      (cons_positive (Suc b) one_env Proved (λv. Proved)))
                    (h
                      (cons_env (Suc b) one_env)
                      (cons_positive (Suc b) one_env Proved (λv. Proved))))
  }

theorem const_complete
      (q : Poly)
    : (b : Nat)
      → IsTrue (is_canonical q)
      → ((env : Nat → Nat)
          → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
          → Equal
          Nat
          (eval_poly env q)
          b)
      → Equal Poly q (PConst b) =
  match q {
    PConst c ↦ λb. λhc. λh. cong Nat Poly c b PConst (h one_env (λv. Proved));
    PHorner p0 q0 ↦ horner_const q0 p0 (const_complete p0)
  }

theorem poly_complete
      (p : Poly)
    : (r : Poly)
      → IsTrue (is_canonical p)
      → IsTrue (is_canonical r)
      → ((env : Nat → Nat)
          → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
          → Equal
          Nat
          (eval_poly env p)
          (eval_poly env r))
      → Equal Poly p r =
  match p {
    PConst c ↦
      λr.
        λhp.
          λhr.
            λh.
              sym
                Poly
                r
                (PConst c)
                (const_complete r c hr (λenv. λhe. sym Nat c (eval_poly env r) (h env he)));
    PHorner p1 q1 ↦
      λr.
        match r {
          PConst d ↦ λhp. λhr. λh. const_complete (PHorner p1 q1) d hp h;
          PHorner p2 q2 ↦
            λhp.
              λhr.
                λh.
                  let
                    hc1 : IsTrue (bool_and (is_canonical p1) (is_canonical q1)) =
                      (proof right for bool_and)
                        (nondegenerate p1 q1)
                        (bool_and (is_canonical p1) (is_canonical q1))
                        hp;
                    hc2 : IsTrue (bool_and (is_canonical p2) (is_canonical q2)) =
                      (proof right for bool_and)
                        (nondegenerate p2 q2)
                        (bool_and (is_canonical p2) (is_canonical q2))
                        hr;
                    agree_head : (g : Nat → Nat)
                      → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (g v)))
                      → Equal Nat
                      (eval_poly g p1)
                      (eval_poly g p2) =
                      λg.
                        λhg.
                          let
                            separating_value : Nat =
                              Suc (add (eval_poly g p1) (eval_poly g p2));
                            separating_env : Nat → Nat = cons_env separating_value g
                          in
                            remainder_unique
                              separating_value
                              (eval_poly g p1)
                              (eval_poly g p2)
                              (eval_poly separating_env q1)
                              (eval_poly separating_env q2)
                              (leq_nat_add_left_bound (eval_poly g p1) (eval_poly g p2))
                              (leq_nat_add_right_bound (eval_poly g p1) (eval_poly g p2))
                              (trans
                                Nat
                                (add
                                  (eval_poly g p1)
                                  (mul separating_value (eval_poly separating_env q1)))
                                (add
                                  (eval_poly (shift_env separating_env) p1)
                                  (mul (eval_poly separating_env q1) separating_value))
                                (add
                                  (eval_poly g p2)
                                  (mul separating_value (eval_poly separating_env q2)))
                                (add_cong
                                  (eval_poly g p1)
                                  (eval_poly (shift_env separating_env) p1)
                                  (mul separating_value (eval_poly separating_env q1))
                                  (mul (eval_poly separating_env q1) separating_value)
                                  (sym
                                    Nat
                                    (eval_poly (shift_env separating_env) p1)
                                    (eval_poly g p1)
                                    (shift_cons_eval separating_value g p1))
                                  ((proof comm for mul)
                                    separating_value
                                    (eval_poly separating_env q1)))
                                (trans
                                  Nat
                                  (add
                                    (eval_poly (shift_env separating_env) p1)
                                    (mul (eval_poly separating_env q1) separating_value))
                                  (add
                                    (eval_poly (shift_env separating_env) p2)
                                    (mul (eval_poly separating_env q2) separating_value))
                                  (add
                                    (eval_poly g p2)
                                    (mul separating_value (eval_poly separating_env q2)))
                                  (h
                                    separating_env
                                    (cons_positive separating_value g Proved hg))
                                  (add_cong
                                    (eval_poly (shift_env separating_env) p2)
                                    (eval_poly g p2)
                                    (mul (eval_poly separating_env q2) separating_value)
                                    (mul separating_value (eval_poly separating_env q2))
                                    (shift_cons_eval separating_value g p2)
                                    ((proof comm for mul)
                                      (eval_poly separating_env q2)
                                      separating_value))));
                    agree_tail : (env : Nat → Nat)
                      → ((v : Nat) → IsTrue (leq_nat (Suc Zero) (env v)))
                      → Equal Nat
                      (eval_poly env q1)
                      (eval_poly env q2) =
                      λenv.
                        λhe.
                          mul_cancel_positive
                            (eval_poly env q1)
                            (eval_poly env q2)
                            (env Zero)
                            (he Zero)
                            (add_cancel_left
                              (eval_poly (shift_env env) p2)
                              (mul (eval_poly env q1) (env Zero))
                              (mul (eval_poly env q2) (env Zero))
                              (trans
                                Nat
                                (add
                                  (eval_poly (shift_env env) p2)
                                  (mul (eval_poly env q1) (env Zero)))
                                (add
                                  (eval_poly (shift_env env) p1)
                                  (mul (eval_poly env q1) (env Zero)))
                                (add
                                  (eval_poly (shift_env env) p2)
                                  (mul (eval_poly env q2) (env Zero)))
                                (cong
                                  Nat
                                  Nat
                                  (eval_poly (shift_env env) p2)
                                  (eval_poly (shift_env env) p1)
                                  (λt. add t (mul (eval_poly env q1) (env Zero)))
                                  (sym
                                    Nat
                                    (eval_poly (shift_env env) p1)
                                    (eval_poly (shift_env env) p2)
                                    (agree_head (shift_env env) (λv. he (Suc v)))))
                                (h env he)))
                  in
                    trans
                      Poly
                      (PHorner p1 q1)
                      (PHorner p2 q1)
                      (PHorner p2 q2)
                      (cong
                        Poly
                        Poly
                        p1
                        p2
                        (λt. PHorner t q1)
                        (poly_complete
                          p1
                          p2
                          ((proof left for bool_and) (is_canonical p1) (is_canonical q1) hc1)
                          ((proof left for bool_and) (is_canonical p2) (is_canonical q2) hc2)
                          agree_head))
                      (cong
                        Poly
                        Poly
                        q1
                        q2
                        (λt. PHorner p2 t)
                        (poly_complete
                          q1
                          q2
                          ((proof right for bool_and) (is_canonical p1) (is_canonical q1) hc1)
                          ((proof right for bool_and) (is_canonical p2) (is_canonical q2) hc2)
                          agree_tail))
        }
  }

theorem poly_same_sound (p : Poly) : (r : Poly) → IsTrue (poly_same p r) → Equal Poly p r =
  match p {
    PConst c ↦
      λr.
        match r {
          PConst d ↦
            λh.
              cong
                Nat
                Poly
                c
                d
                PConst
                ((proof antisym for leq_nat)
                  c
                  d
                  ((proof left for bool_and) (leq_nat c d) (leq_nat d c) h)
                  ((proof right for bool_and) (leq_nat c d) (leq_nat d c) h));
          PHorner r0 s ↦ λh. absurd h
        };
    PHorner p0 q ↦
      λr.
        match r {
          PConst d ↦ λh. absurd h;
          PHorner r0 s ↦
            λh.
              trans
                Poly
                (PHorner p0 q)
                (PHorner r0 q)
                (PHorner r0 s)
                (cong
                  Poly
                  Poly
                  p0
                  r0
                  (λt. PHorner t q)
                  (poly_same_sound
                    p0
                    r0
                    ((proof left for bool_and) (poly_same p0 r0) (poly_same q s) h)))
                (cong
                  Poly
                  Poly
                  q
                  s
                  (λt. PHorner r0 t)
                  (poly_same_sound
                    q
                    s
                    ((proof right for bool_and) (poly_same p0 r0) (poly_same q s) h)))
        }
  }

theorem poly_same_refl (p : Poly) : IsTrue (poly_same p p) =
  match p {
    PConst c ↦
      (proof intro for bool_and)
        (leq_nat c c)
        (leq_nat c c)
        ((proof refl for leq_nat) c)
        ((proof refl for leq_nat) c);
    PHorner p0 q ↦
      (proof intro for bool_and)
        (poly_same p0 p0)
        (poly_same q q)
        (poly_same_refl p0)
        (poly_same_refl q)
  }

theorem deriv_iter_outer
      (v : Nat) (n : Nat) (e : Expr)
    : Equal Expr (deriv_iter v (Suc n) e) (deriv v (deriv_iter v n e)) =
  match n {
    Zero ↦ Refl;
    Suc k ↦ deriv_iter_outer v k (deriv v e)
  }

theorem poly_eq_deriv_iter
      (v : Nat) (n : Nat) (e1 : Expr) (e2 : Expr) (h : IsTrue (poly_eq e1 e2))
    : IsTrue (poly_eq (deriv_iter v n e1) (deriv_iter v n e2)) =
  match n {
    Zero ↦ h;
    Suc k ↦ poly_eq_deriv_iter v k (deriv v e1) (deriv v e2) (poly_eq_deriv v e1 e2 h)
  }

theorem deriv_iter_const_factor
      (v : Nat) (n : Nat) (c : Nat) (e : Expr)
    : IsTrue
        (poly_eq (deriv_iter v n (EMul (EConst c) e)) (EMul (EConst c) (deriv_iter v n e))) =
  match n {
    Zero ↦ poly_eq_refl (EMul (EConst c) e);
    Suc k ↦
      poly_eq_trans
        (deriv_iter v k (deriv v (EMul (EConst c) e)))
        (deriv_iter v k (EMul (EConst c) (deriv v e)))
        (EMul (EConst c) (deriv_iter v k (deriv v e)))
        (poly_eq_deriv_iter
          v
          k
          (deriv v (EMul (EConst c) e))
          (EMul (EConst c) (deriv v e))
          (deriv_const_factor v c e))
        (deriv_iter_const_factor v k c (deriv v e))
  }

theorem deriv_var_pow_succ
      (v : Nat) (k : Nat)
    : IsTrue
        (poly_eq
          (deriv v (expr_pow (EVar v) (Suc k)))
          (EMul (EConst (Suc k)) (expr_pow (EVar v) k))) =
  poly_eq_trans
    (deriv v (expr_pow (EVar v) (Suc k)))
    (EMul (EMul (EConst (Suc k)) (expr_pow (EVar v) k)) (deriv v (EVar v)))
    (EMul (EConst (Suc k)) (expr_pow (EVar v) k))
    (deriv_expr_pow v (EVar v) k)
    (poly_eq_complete
      (EMul (EMul (EConst (Suc k)) (expr_pow (EVar v) k)) (deriv v (EVar v)))
      (EMul (EConst (Suc k)) (expr_pow (EVar v) k))
      (λenv.
        trans
          Nat
          (mul
            (mul (Suc k) (eval env (expr_pow (EVar v) k)))
            (eval env (var_deriv (nat_same v v))))
          (mul (mul (Suc k) (eval env (expr_pow (EVar v) k))) (Suc Zero))
          (mul (Suc k) (eval env (expr_pow (EVar v) k)))
          (cong
            Bool
            Nat
            (nat_same v v)
            True
            (λb. mul (mul (Suc k) (eval env (expr_pow (EVar v) k))) (eval env (var_deriv b)))
            (nat_same_complete v v Refl))
          ((proof one_r for mul) (mul (Suc k) (eval env (expr_pow (EVar v) k))))))

theorem deriv_iter_var_pow_step
      (v : Nat) (k : Nat) (j : Nat)
    : IsTrue
        (poly_eq
          (deriv_iter v j (deriv v (expr_pow (EVar v) (Suc k))))
          (EMul (EConst (Suc k)) (deriv_iter v j (expr_pow (EVar v) k)))) =
  poly_eq_trans
    (deriv_iter v j (deriv v (expr_pow (EVar v) (Suc k))))
    (deriv_iter v j (EMul (EConst (Suc k)) (expr_pow (EVar v) k)))
    (EMul (EConst (Suc k)) (deriv_iter v j (expr_pow (EVar v) k)))
    (poly_eq_deriv_iter
      v
      j
      (deriv v (expr_pow (EVar v) (Suc k)))
      (EMul (EConst (Suc k)) (expr_pow (EVar v) k))
      (deriv_var_pow_succ v k))
    (deriv_iter_const_factor v j (Suc k) (expr_pow (EVar v) k))

fn var_deriv (b : Bool) : Expr =
  match b {
    True ↦ EConst (Suc Zero);
    False ↦ EConst Zero
  }

theorem deriv_var_deriv_eval
      (v : Nat) (b : Bool) (env : Nat → Nat)
    : Equal Nat (eval env (deriv v (var_deriv b))) Zero =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem var_deriv_fresh (u : Nat) (b : Bool) : Equal Bool (occurs u (var_deriv b)) False =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem bool_or_false_both
      (a : Bool) (b : Bool)
    : Equal Bool a False → Equal Bool b False → Equal Bool (bool_or a b) False =
  match a {
    True ↦ λnone. absurd none;
    False ↦ λnone. λrest. rest
  }

theorem bool_or_false_left
      (a : Bool) (b : Bool)
    : Equal Bool (bool_or a b) False → Equal Bool a False =
  match a {
    True ↦ λnone. absurd none;
    False ↦ λnone. Proved
  }

theorem bool_or_false_right
      (a : Bool) (b : Bool)
    : Equal Bool (bool_or a b) False → Equal Bool b False =
  match a {
    True ↦ λnone. absurd none;
    False ↦ λnone. none
  }

theorem monomials_fresh
      (v : Nat) (e : Expr)
    : Equal Bool (occurs v e) False → Equal Bool (occurs v (reify (monomials e))) False =
  match e {
    EConst c ↦
      match c {
        Zero ↦ λabsent. Proved;
        Suc k ↦ λabsent. Proved
      };
    EVar w ↦
      λabsent.
        bool_or_false_both
          (bool_or (nat_same v w) False)
          False
          (bool_or_false_both (nat_same v w) False absent Proved)
          Proved;
    EAdd a b ↦
      λabsent.
        reify_append_fresh
          v
          (monomials a)
          (monomials b)
          (monomials_fresh v a (bool_or_false_left (occurs v a) (occurs v b) absent))
          (monomials_fresh v b (bool_or_false_right (occurs v a) (occurs v b) absent));
    EMul a b ↦
      λabsent.
        monomials_product_fresh
          v
          (monomials a)
          (monomials b)
          (monomials_fresh v a (bool_or_false_left (occurs v a) (occurs v b) absent))
          (monomials_fresh v b (bool_or_false_right (occurs v a) (occurs v b) absent))
  }

theorem reify_append_fresh
      (v : Nat) (ms : List Monomial) (ns : List Monomial)
    : Equal Bool (occurs v (reify ms)) False
      → Equal Bool (occurs v (reify ns)) False
      → Equal Bool (occurs v (reify (list_append Monomial ms ns))) False =
  match ms {
    Nil ↦ λleft. λright. right;
    Cons m rest ↦
      match m {
        Mono k vs ↦
          λleft.
            λright.
              bool_or_false_both
                (occurs v (monomial_expr k vs))
                (occurs v (reify (list_append Monomial rest ns)))
                (bool_or_false_left
                  (occurs v (monomial_expr k vs))
                  (occurs v (reify rest))
                  left)
                (reify_append_fresh
                  v
                  rest
                  ns
                  (bool_or_false_right
                    (occurs v (monomial_expr k vs))
                    (occurs v (reify rest))
                    left)
                  right)
      }
  }

theorem monomials_product_fresh
      (v : Nat) (ms : List Monomial) (ns : List Monomial)
    : Equal Bool (occurs v (reify ms)) False
      → Equal Bool (occurs v (reify ns)) False
      → Equal Bool (occurs v (reify (monomials_product ms ns))) False =
  match ms {
    Nil ↦ λleft. λright. Proved;
    Cons m rest ↦
      match m {
        Mono a vs ↦
          λleft.
            λright.
              reify_append_fresh
                v
                (scale_monomials (Mono a vs) ns)
                (monomials_product rest ns)
                (scale_monomials_fresh
                  v
                  a
                  vs
                  ns
                  (bool_or_false_left
                    (occurs v (monomial_expr a vs))
                    (occurs v (reify rest))
                    left)
                  right)
                (monomials_product_fresh
                  v
                  rest
                  ns
                  (bool_or_false_right
                    (occurs v (monomial_expr a vs))
                    (occurs v (reify rest))
                    left)
                  right)
      }
  }

theorem scale_monomials_fresh
      (v : Nat) (a : Nat) (vs : List Nat) (ns : List Monomial)
    : Equal Bool (occurs v (monomial_expr a vs)) False
      → Equal Bool (occurs v (reify ns)) False
      → Equal Bool (occurs v (reify (scale_monomials (Mono a vs) ns))) False =
  match ns {
    Nil ↦ λhead. λtail. Proved;
    Cons n rest ↦
      match n {
        Mono b ws ↦
          λhead.
            λtail.
              bool_or_false_both
                (occurs v (monomial_expr (coefficient_product a b) (list_append Nat vs ws)))
                (occurs v (reify (scale_monomials (Mono a vs) rest)))
                (monomial_expr_append_fresh
                  v
                  a
                  b
                  (coefficient_product a b)
                  vs
                  ws
                  head
                  (bool_or_false_left
                    (occurs v (monomial_expr b ws))
                    (occurs v (reify rest))
                    tail))
                (scale_monomials_fresh
                  v
                  a
                  vs
                  rest
                  head
                  (bool_or_false_right
                    (occurs v (monomial_expr b ws))
                    (occurs v (reify rest))
                    tail))
      }
  }

theorem monomial_expr_append_fresh
      (v : Nat) (k : Nat) (j : Nat) (c : Nat) (vs : List Nat) (ws : List Nat)
    : Equal Bool (occurs v (monomial_expr k vs)) False
      → Equal Bool (occurs v (monomial_expr j ws)) False
      → Equal Bool (occurs v (monomial_expr c (list_append Nat vs ws))) False =
  match vs {
    Nil ↦ λleft. λright. monomial_expr_coefficient_fresh v j c ws right;
    Cons w rest ↦
      λleft.
        λright.
          bool_or_false_both
            (nat_same v w)
            (occurs v (monomial_expr c (list_append Nat rest ws)))
            (bool_or_false_left (nat_same v w) (occurs v (monomial_expr k rest)) left)
            (monomial_expr_append_fresh
              v
              k
              j
              c
              rest
              ws
              (bool_or_false_right (nat_same v w) (occurs v (monomial_expr k rest)) left)
              right)
  }

theorem monomial_expr_coefficient_fresh
      (v : Nat) (k : Nat) (j : Nat) (ws : List Nat)
    : Equal Bool (occurs v (monomial_expr k ws)) False
      → Equal Bool (occurs v (monomial_expr j ws)) False =
  match ws {
    Nil ↦ λabsent. Proved;
    Cons w rest ↦
      λabsent.
        bool_or_false_both
          (nat_same v w)
          (occurs v (monomial_expr j rest))
          (bool_or_false_left (nat_same v w) (occurs v (monomial_expr k rest)) absent)
          (monomial_expr_coefficient_fresh
            v
            k
            j
            rest
            (bool_or_false_right (nat_same v w) (occurs v (monomial_expr k rest)) absent))
  }

fn bump_at (b : Bool) (x : Nat) (t : Nat) : Nat =
  match b {
    True ↦ add x t;
    False ↦ x
  }

fn bump_env (v : Nat) (t : Nat) (env : Nat → Nat) (w : Nat) : Nat =
  bump_at (nat_same v w) (env w) t

theorem nat_same_sound (a : Nat) (b : Nat) (h : IsTrue (nat_same a b)) : Equal Nat a b =
  (proof antisym for leq_nat)
    a
    b
    ((proof left for bool_and) (leq_nat a b) (leq_nat b a) h)
    ((proof right for bool_and) (leq_nat a b) (leq_nat b a) h)

theorem bump_at_off
      (b : Bool) (x : Nat) (t : Nat)
    : (IsTrue b → Bottom) → Equal Nat (bump_at b x t) x =
  match b {
    True ↦ λhb. absurd (hb Proved);
    False ↦ λhb. Refl
  }

theorem bump_env_off
      (v : Nat) (t : Nat) (env : Nat → Nat) (w : Nat) (hw : Equal Nat v w → Bottom)
    : Equal Nat (bump_env v t env w) (env w) =
  bump_at_off (nat_same v w) (env w) t (λhs. hw (nat_same_sound v w hs))

fn taylor_rem (v : Nat) (t : Nat) (env : Nat → Nat) (e : Expr) : Nat =
  match e {
    EConst c ↦ Zero;
    EVar w ↦ Zero;
    EAdd a b ↦ add (taylor_rem v t env a) (taylor_rem v t env b);
    EMul a b ↦
      add
        (add
          (mul (taylor_rem v t env a) (eval env b))
          (mul (eval env a) (taylor_rem v t env b)))
        (mul
          (add (eval env (deriv v a)) (mul t (taylor_rem v t env a)))
          (add (eval env (deriv v b)) (mul t (taylor_rem v t env b))))
  }

theorem nat_same_complete (a : Nat) (b : Nat) (h : Equal Nat a b) : IsTrue (nat_same a b) =
  trans
    Bool
    (nat_same a b)
    (nat_same a a)
    True
    (cong Nat Bool b a (λu. nat_same a u) (sym Nat a b h))
    ((proof intro for bool_and)
      (leq_nat a a)
      (leq_nat a a)
      ((proof refl for leq_nat) a)
      ((proof refl for leq_nat) a))

theorem deriv_substitute_var
      (x : Nat) (env : Nat → Nat) (b : Bool)
    : (IsTrue b → Equal Nat x (Suc Zero))
      → ((IsTrue b → Bottom) → Equal Nat x Zero)
      → Equal Nat x (eval env (var_deriv b)) =
  match b {
    True ↦ λht. λhf. ht Proved;
    False ↦ λht. λhf. hf (λp. p)
  }

theorem deriv_taylor
      (v : Nat) (t : Nat) (env : Nat → Nat) (e : Expr)
    : Equal Nat
        (eval (bump_env v t env) e)
        (add (eval env e) (mul t (add (eval env (deriv v e)) (mul t (taylor_rem v t env e))))) =
  match e {
    EConst c ↦ Refl;
    EVar w ↦ taylor_var (nat_same v w) env (env w) t;
    EAdd a b ↦
      trans
        Nat
        (add (eval (bump_env v t env) a) (eval (bump_env v t env) b))
        (add
          (add (eval env a) (mul t (add (eval env (deriv v a)) (mul t (taylor_rem v t env a)))))
          (add
            (eval env b)
            (mul t (add (eval env (deriv v b)) (mul t (taylor_rem v t env b))))))
        (add
          (add (eval env a) (eval env b))
          (mul
            t
            (add
              (add (eval env (deriv v a)) (eval env (deriv v b)))
              (mul t (add (taylor_rem v t env a) (taylor_rem v t env b))))))
        (add_cong
          (eval (bump_env v t env) a)
          (add (eval env a) (mul t (add (eval env (deriv v a)) (mul t (taylor_rem v t env a)))))
          (eval (bump_env v t env) b)
          (add (eval env b) (mul t (add (eval env (deriv v b)) (mul t (taylor_rem v t env b)))))
          (deriv_taylor v t env a)
          (deriv_taylor v t env b))
        (taylor_add_identity
          (eval env a)
          (eval env b)
          t
          (eval env (deriv v a))
          (eval env (deriv v b))
          (taylor_rem v t env a)
          (taylor_rem v t env b));
    EMul a b ↦
      trans
        Nat
        (mul (eval (bump_env v t env) a) (eval (bump_env v t env) b))
        (mul
          (add (eval env a) (mul t (add (eval env (deriv v a)) (mul t (taylor_rem v t env a)))))
          (add
            (eval env b)
            (mul t (add (eval env (deriv v b)) (mul t (taylor_rem v t env b))))))
        (add
          (mul (eval env a) (eval env b))
          (mul
            t
            (add
              (add
                (mul (eval env (deriv v a)) (eval env b))
                (mul (eval env a) (eval env (deriv v b))))
              (mul t (taylor_rem v t env (EMul a b))))))
        (mul_cong
          (eval (bump_env v t env) a)
          (add (eval env a) (mul t (add (eval env (deriv v a)) (mul t (taylor_rem v t env a)))))
          (eval (bump_env v t env) b)
          (add (eval env b) (mul t (add (eval env (deriv v b)) (mul t (taylor_rem v t env b)))))
          (deriv_taylor v t env a)
          (deriv_taylor v t env b))
        (taylor_mul_identity
          (eval env a)
          (eval env b)
          t
          (eval env (deriv v a))
          (eval env (deriv v b))
          (taylor_rem v t env a)
          (taylor_rem v t env b))
  }

theorem taylor_var
      (b : Bool) (env : Nat → Nat) (x : Nat) (t : Nat)
    : Equal Nat (bump_at b x t) (add x (mul t (add (eval env (var_deriv b)) (mul t Zero)))) =
  match b {
    True ↦
      poly_eq_sound
        (EAdd (EVar Zero) (EVar (Suc Zero)))
        (EAdd (EVar Zero) (EMul (EVar (Suc Zero)) (EConst (Suc Zero))))
        Proved
        (ring_env x t Zero Zero Zero Zero Zero);
    False ↦ Refl
  }

fn ring_env (a : Nat) (b : Nat) (c : Nat) (d : Nat) (e : Nat) (f : Nat) (g : Nat) : Nat → Nat =
  cons_env
    a
    (cons_env b (cons_env c (cons_env d (cons_env e (cons_env f (cons_env g one_env))))))

theorem taylor_add_identity
      (a : Nat) (b : Nat) (t : Nat) (da : Nat) (db : Nat) (ra : Nat) (rb : Nat)
    : Equal Nat
        (add (add a (mul t (add da (mul t ra)))) (add b (mul t (add db (mul t rb)))))
        (add (add a b) (mul t (add (add da db) (mul t (add ra rb))))) =
  poly_eq_sound
    (EAdd
      (EAdd (EVar Zero) (EMul ring_t (EAdd ring_da (EMul ring_t ring_ra))))
      (EAdd (EVar (Suc Zero)) (EMul ring_t (EAdd ring_db (EMul ring_t ring_rb)))))
    (EAdd
      (EAdd (EVar Zero) (EVar (Suc Zero)))
      (EMul ring_t (EAdd (EAdd ring_da ring_db) (EMul ring_t (EAdd ring_ra ring_rb)))))
    Proved
    (ring_env a b t da db ra rb)

theorem taylor_mul_identity
      (a : Nat) (b : Nat) (t : Nat) (da : Nat) (db : Nat) (ra : Nat) (rb : Nat)
    : Equal Nat
        (mul (add a (mul t (add da (mul t ra)))) (add b (mul t (add db (mul t rb)))))
        (add
          (mul a b)
          (mul
            t
            (add
              (add (mul da b) (mul a db))
              (mul
                t
                (add
                  (add (mul ra b) (mul a rb))
                  (mul (add da (mul t ra)) (add db (mul t rb)))))))) =
  poly_eq_sound
    (EMul
      (EAdd (EVar Zero) (EMul ring_t (EAdd ring_da (EMul ring_t ring_ra))))
      (EAdd (EVar (Suc Zero)) (EMul ring_t (EAdd ring_db (EMul ring_t ring_rb)))))
    (EAdd
      (EMul (EVar Zero) (EVar (Suc Zero)))
      (EMul
        ring_t
        (EAdd
          (EAdd (EMul ring_da (EVar (Suc Zero))) (EMul (EVar Zero) ring_db))
          (EMul
            ring_t
            (EAdd
              (EAdd (EMul ring_ra (EVar (Suc Zero))) (EMul (EVar Zero) ring_rb))
              (EMul
                (EAdd ring_da (EMul ring_t ring_ra))
                (EAdd ring_db (EMul ring_t ring_rb))))))))
    Proved
    (ring_env a b t da db ra rb)

const ring_t : Expr = EVar (Suc (Suc Zero))

const ring_da : Expr = EVar (Suc (Suc (Suc Zero)))

const ring_db : Expr = EVar (Suc (Suc (Suc (Suc Zero))))

const ring_ra : Expr = EVar (Suc (Suc (Suc (Suc (Suc Zero)))))

const ring_rb : Expr = EVar (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))

theorem deriv_extract
      (a1 : Nat)
      (a2 : Nat)
      (t : Nat)
      (d1 : Nat)
      (d2 : Nat)
      (r1 : Nat)
      (r2 : Nat)
      (ht : IsTrue (leq_nat (Suc Zero) t))
      (h1 : IsTrue (leq_nat (Suc d1) t))
      (h2 : IsTrue (leq_nat (Suc d2) t))
      (h0 : Equal Nat a1 a2)
      (h : Equal Nat (add a1 (mul t (add d1 (mul t r1)))) (add a2 (mul t (add d2 (mul t r2)))))
    : Equal Nat d1 d2 =
  remainder_unique
    t
    d1
    d2
    r1
    r2
    h1
    h2
    (mul_cancel_positive
      (add d1 (mul t r1))
      (add d2 (mul t r2))
      t
      ht
      (trans
        Nat
        (mul (add d1 (mul t r1)) t)
        (mul t (add d1 (mul t r1)))
        (mul (add d2 (mul t r2)) t)
        ((proof comm for mul) (add d1 (mul t r1)) t)
        (trans
          Nat
          (mul t (add d1 (mul t r1)))
          (mul t (add d2 (mul t r2)))
          (mul (add d2 (mul t r2)) t)
          (add_cancel_left
            a1
            (mul t (add d1 (mul t r1)))
            (mul t (add d2 (mul t r2)))
            (trans
              Nat
              (add a1 (mul t (add d1 (mul t r1))))
              (add a2 (mul t (add d2 (mul t r2))))
              (add a1 (mul t (add d2 (mul t r2))))
              h
              (cong Nat Nat a2 a1 (λu. add u (mul t (add d2 (mul t r2)))) (sym Nat a1 a2 h0))))
          ((proof comm for mul) t (add d2 (mul t r2))))))

theorem eval_deriv_expr_pow
      (v : Nat) (e : Expr) (n : Nat) (env : Nat → Nat)
    : Equal Nat
        (eval env (deriv v (expr_pow e (Suc n))))
        (mul (mul (Suc n) (eval env (expr_pow e n))) (eval env (deriv v e))) =
  match n {
    Zero ↦
      trans
        Nat
        (add (mul Zero (eval env e)) (mul (Suc Zero) (eval env (deriv v e))))
        (add Zero (mul (Suc Zero) (eval env (deriv v e))))
        (mul (Suc Zero) (eval env (deriv v e)))
        (cong
          Nat
          Nat
          (mul Zero (eval env e))
          Zero
          (λt. add t (mul (Suc Zero) (eval env (deriv v e))))
          ((proof zero_l for mul) (eval env e)))
        ((proof zero_l for add) (mul (Suc Zero) (eval env (deriv v e))));
    Suc k ↦
      trans
        Nat
        (add
          (mul (eval env (deriv v (expr_pow e (Suc k)))) (eval env e))
          (mul (mul (eval env (expr_pow e k)) (eval env e)) (eval env (deriv v e))))
        (add
          (mul
            (mul (mul (Suc k) (eval env (expr_pow e k))) (eval env (deriv v e)))
            (eval env e))
          (mul (mul (eval env (expr_pow e k)) (eval env e)) (eval env (deriv v e))))
        (mul
          (mul (Suc (Suc k)) (mul (eval env (expr_pow e k)) (eval env e)))
          (eval env (deriv v e)))
        (cong
          Nat
          Nat
          (eval env (deriv v (expr_pow e (Suc k))))
          (mul (mul (Suc k) (eval env (expr_pow e k))) (eval env (deriv v e)))
          (λt.
            add
              (mul t (eval env e))
              (mul (mul (eval env (expr_pow e k)) (eval env e)) (eval env (deriv v e))))
          (eval_deriv_expr_pow v e k env))
        (power_rule_identity
          (Suc k)
          (eval env (expr_pow e k))
          (eval env (deriv v e))
          (eval env e))
  }

theorem power_rule_identity
      (c : Nat) (p : Nat) (d : Nat) (x : Nat)
    : Equal Nat
        (add (mul (mul (mul c p) d) x) (mul (mul p x) d))
        (mul (mul (Suc c) (mul p x)) d) =
  poly_eq_sound
    (EAdd
      (EMul
        (EMul (EMul (EVar Zero) (EVar (Suc Zero))) (EVar (Suc (Suc Zero))))
        (EVar (Suc (Suc (Suc Zero)))))
      (EMul (EMul (EVar (Suc Zero)) (EVar (Suc (Suc (Suc Zero))))) (EVar (Suc (Suc Zero)))))
    (EMul
      (EMul
        (EAdd (EVar Zero) (EConst (Suc Zero)))
        (EMul (EVar (Suc Zero)) (EVar (Suc (Suc (Suc Zero))))))
      (EVar (Suc (Suc Zero))))
    Proved
    (ring_env c p d x Zero Zero Zero)

theorem eval_expr_pow_add
      (e : Expr) (m : Nat) (env : Nat → Nat) (n : Nat)
    : Equal Nat
        (eval env (expr_pow e (add m n)))
        (mul (eval env (expr_pow e m)) (eval env (expr_pow e n))) =
  match n {
    Zero ↦
      sym
        Nat
        (mul (eval env (expr_pow e m)) (Suc Zero))
        (eval env (expr_pow e m))
        ((proof one_r for mul) (eval env (expr_pow e m)));
    Suc k ↦
      trans
        Nat
        (mul (eval env (expr_pow e (add m k))) (eval env e))
        (mul (mul (eval env (expr_pow e m)) (eval env (expr_pow e k))) (eval env e))
        (mul (eval env (expr_pow e m)) (mul (eval env (expr_pow e k)) (eval env e)))
        (cong
          Nat
          Nat
          (eval env (expr_pow e (add m k)))
          (mul (eval env (expr_pow e m)) (eval env (expr_pow e k)))
          (λt. mul t (eval env e))
          (eval_expr_pow_add e m env k))
        (sym
          Nat
          (mul (eval env (expr_pow e m)) (mul (eval env (expr_pow e k)) (eval env e)))
          (mul (mul (eval env (expr_pow e m)) (eval env (expr_pow e k))) (eval env e))
          ((proof assoc for mul)
            (eval env (expr_pow e m))
            (eval env (expr_pow e k))
            (eval env e)))
  }
```

## 3. Using it

Construct an expression from the exported constructors and use a total
natural-valued environment. `normalize` distributes first and then reifies;
its shape retains summand order and the terminal zero expression. The
following client of the package's functions states a checked evaluation law.

```ken example
fn example_env (v : Nat) : Nat = Suc v

const example_expr : Expr = EAdd (EVar Zero) (EConst (Suc Zero))

theorem example_normalize_sound
    : Equal Nat (eval example_env (normalize example_expr)) (eval example_env example_expr) =
  normalize_sound example_env example_expr
```

Use `canonicalize` when structural agreement of the distributed list is not
enough. The following two expressions differ syntactically but represent the
same polynomial; their canonical forms agree and `poly_eq` answers `True`.

```ken example
const double_variable_by_addition : Expr = EAdd (EVar Zero) (EVar Zero)

const double_variable_by_product : Expr = EMul (EConst (Suc (Suc Zero))) (EVar Zero)

theorem example_canonical_equality
    : Equal Poly
        (canonicalize double_variable_by_addition)
        (canonicalize double_variable_by_product) =
  Refl

theorem example_decision
    : IsTrue (poly_eq double_variable_by_addition double_variable_by_product) =
  Proved
```

## 4. Laws & proofs

`deriv_iter_var_pow` inducts on the exponent. In the successor case,
`deriv_var_pow_succ` takes one derivative and removes the unit factor
from differentiating the variable itself. `poly_eq_deriv_iter` carries
that equality through the remaining derivatives, and
`deriv_iter_const_factor` pulls the successor coefficient outside them.
`poly_eq_mul` applies the induction hypothesis to the remaining power;
`poly_eq_complete` equates the resulting product with the successor
factorial by reduction. `deriv_iter_var_pow_vanishes` uses
`deriv_iter_outer` to put the extra derivative on the outside, then
uses `poly_eq_deriv` on the factorial law. A constant differentiates to
zero, so there is no second induction on the power.
`deriv_iter_add` inducts on the number of derivatives with both summands
generalised to their derivatives; each step is one reduction of `deriv`'s
`EAdd` arm, with no helper.

`monomials_reify` round-trips every ordered monomial list structurally. Its
private monomial-expression proof uses the predecessor coefficient spelling
that leaves a unit variable product unchanged. `normalize_idempotent` lifts
this round trip under `reify`, so repeated normalization has the same exact
`Expr` structure.

`monomials_sound` proceeds by structural induction on expressions. The
addition case uses a checked append-evaluation bridge. The multiplication
case distributes each left monomial across every right monomial and uses
separate checked proofs for coefficient multiplication, variable-list
concatenation, scaled batches and their sum. `reify_sound` proves its own
list induction using the monomial-expression evaluation lemma.
`normalize_sound` composes the two evaluation laws. These are proofs for
arbitrary expressions, lists and environments; the closed example only
illustrates one use site.

`canonicalize_sound` relates the Horner evaluator to the expression evaluator.
`canonicalize_complete` proves the converse at the form level: agreement under
all total environments identifies the same canonical `Poly`. The private
canonicity predicate and positivity lemmas prove that a nonzero canonical
polynomial remains positive under positive environments. The completeness
proof separates Horner heads with a sufficiently large value for variable
zero, cancels the positive multiplier to identify tails, and recurses over
both children. `poly_eq_sound` and `poly_eq_complete` link structural comparison
to semantic equality; `poly_eq_false_refutes` rules out a false answer when a
proof of agreement under every environment is supplied. It does not construct
an environment witnessing inequality.

`poly_eq_refl` applies the private reflexivity of the Horner comparison to the
canonical form. `poly_eq_sym` and `poly_eq_trans` turn their premises into
equal evaluations with `poly_eq_sound`, apply `sym` or `trans` over `Nat`, and
return through `poly_eq_complete`; they add no hypothesis beyond their
`poly_eq` premises.

`poly_eq_add` and `poly_eq_mul` turn each operand-pair premise into equal
evaluations with `poly_eq_sound`, combine them with the private Nat
`add_cong` or `mul_cong`, and return the result through `poly_eq_complete`;
they add no hypothesis beyond the two `poly_eq` premises.

`eval_substitute` follows the expression constructors: constant and variable
cases reduce directly, while the sum and product cases lift both induction
hypotheses with private addition and multiplication congruence. In
`poly_eq_substitute`, `poly_eq_sound` supplies equality under the composed
environment; `eval_substitute` transports each side to the substituted
expression, and `poly_eq_complete` yields the `True` decision. No proof of a
reverse implication is used or claimed.

`poly_eq_substitute_pointwise` inducts on the expression: a constant uses
`poly_eq_refl`, a variable returns the pointwise premise at that index, and
the sum and product cases combine the two induction hypotheses with
`poly_eq_add` or `poly_eq_mul`. It adds no hypothesis beyond the pointwise
premise and does not equate the two substitution maps.

`substitute_compose` inducts over the original expression and lifts the
induction hypotheses through `EAdd` and `EMul` with private congruence
proofs. `substitute_var` uses the same structural steps with `EVar` as the
identity map; neither theorem equates functions.

`deriv_respects_eval` proves a Taylor expansion by structural induction on an
expression, with a private natural-valued remainder. The arithmetic in its
addition and multiplication branches follows from `poly_eq_sound` applied to
polynomial identities. Equal evaluations at the original and bumped
environments cancel the base value and positive bump factor. Taking the bump
larger than both derivative values lets `remainder_unique` identify those
values. `poly_eq_deriv` applies this semantic result to `poly_eq_sound`, then
uses `poly_eq_complete` for the decision. `deriv_commute` inducts on the
expression: constants and twice-differentiated variables reduce to zero,
sums lift both induction hypotheses, and the product case uses the private
`add_interchange` proof to exchange the middle two summands before lifting
the two induction hypotheses over the outer summands. Its private variable
helper matches on the Boolean argument to `var_deriv`. None of these laws
equates derivative expression trees or uses `canonicalize_complete` as a
derivative theorem.

The independent-variable law reduces a semantic invariance premise to a
zero derivative at the chosen environment. The separate `occurs` decision
recurses over expression constructors and joins each child's syntactic
occurrence with `bool_or`. For `deriv_absent`, the variable case transports
its false decision through `var_deriv` without matching on a computed
`nat_same`; sums use both private false-`bool_or` eliminations with
`add_cong`. Products lift the recursive zero results through `cong` and
`trans`, using `zero_l for mul` for the left zero factor. Syntactic
absence is sufficient, not necessary: a variable can occur in a factor
multiplied by zero and be semantically unused. The `eval_absent` proof
inducts on the expression. The constant case is reflexive; the variable
case uses `nat_same_complete` to refute equality with the absent index.
Addition and multiplication restrict the false Boolean decision to both
operands, then combine the recursive equalities with `add_cong` and
`mul_cong`. Applying `eval_absent v e env absent` supplies exactly the
`h` premise of `deriv_independent`. Both Boolean eliminations stay
private; the checked conclusions concern evaluation, not structural
equality of derivatives. The `substitute_absent` proof inducts on the
expression in the same shape: the variable case applies the off-`v`
premise after refuting `v = w` with `nat_same_complete`, and sums and
products combine the restricted recursive equalities with the private
structural congruences. Its conclusion is structural `Equal Expr`, not
equality of evaluations.

The `eval_coincidence` proof inducts on the expression with the agreement
premise after the colon. The constant case is reflexive. The variable case
applies agreement at the variable itself, whose occurrence
`nat_same_complete` proves from `Refl`. Sums and products give each operand
a restricted agreement: an occurrence in the left operand lifts to the whole
expression through the public `or_left` of `Core.Classes.LawfulClasses`, and
one in the right operand through `or_right`. The recursive equalities combine
with `add_cong` and `mul_cong`. The single-variable `eval_absent` follows from
it, because an index equal to an occurring one would make the absent decision
`True`; it keeps its own export and proof.

The `substitute_coincidence` proof also inducts on the expression before
introducing agreement. `Refl` closes the constant case; the variable case
uses agreement with the occurrence proof `nat_same_complete v v Refl`.
For a sum or product, `or_left` and `or_right` lift occurrences in each
operand, and the private `expr_add_cong` and `expr_mul_cong` combine the
recursive equalities. If `v` is absent, any occurring index differs from
`v`, so the agreement away from `v` in `substitute_absent` suffices with
`t = EVar`. Then `substitute_var` identifies the result with the original
expression. `substitute_absent` keeps its own export and proof.

`substitute_fresh` inducts on the expression before introducing the freshness
premise. Constants contain no variables, and at a variable the premise
applies to its replacement. For a sum or product, `or_left` and `or_right`
lift each operand's occurrences to the whole expression. `cong` rewrites the
left operand's occurrence test to `False`; `bool_or False` then reduces to
the right operand's test, which the other induction hypothesis proves false.
The resulting absence proof supplies the premise of `eval_absent` or
`deriv_absent` on the substituted expression.

`substitute_occurs` uses the occurrence of a particular index in the source
expression. In the constant case that premise is impossible. At a variable,
`nat_same_sound` identifies the index, so the occurrence proof transports to
its replacement. In a sum or product, `or_cases` supplies the occurrence in
one operand. The proof recurses on that operand, then `or_left` or `or_right`
lifts the result to the rebuilt expression. This proof adds no helper.

`deriv_fresh` splits the absence premise at each binary constructor. For a
sum it combines the two induction hypotheses. For a product, the product
rule keeps both original factors as well as their derivatives, so the proof
combines the two original absence facts with both induction hypotheses.
The private `var_deriv_fresh` checks the two constant results of
`var_deriv`, and the private `bool_or_false_both` combines absence facts.
A client can pass the result to `deriv_absent` to show that a second
derivative in the absent variable evaluates to zero. The converse need
not hold: differentiating a lone variable produces a constant.

`normalize_fresh` applies the private `monomials_fresh` induction: if `v`
is absent from the source, it is absent from the expression rebuilt by
`reify (monomials e)`. Constants contribute no indices, and a variable
contributes only its own. For sums, `reify_append_fresh` carries absence
through list append. For products, `monomials_product_fresh` uses the same
append step to join lists made by `scale_monomials_fresh`.
`monomial_expr_append_fresh` combines the factors' index lists, and
`monomial_expr_coefficient_fresh` accounts for the change of coefficient:
`occurs` does not read it. All six helpers are private. The converse fails:
`EMul (EConst Zero) (EVar Zero)` contains variable `Zero`, but the zero
factor leaves no monomials, so normalization gives `EConst Zero`.

`expr_pow_fresh` uses induction on the exponent `n`. At `Zero`,
`expr_pow e Zero` computes to `EConst (Suc Zero)`, which contains no
variables, so `Proved` closes the goal. At `Suc k`, the power unfolds to
`EMul (expr_pow e k) e`. The private `bool_or_false_both` combines absence
from the smaller power by induction with absence from `e` by premise.

`expr_pow_occurs` needs only the successor case. In `EMul (expr_pow e k) e`,
`or_right` proves occurrence from the right factor `e`, regardless of the
smaller power. The law excludes exponent zero: `EVar Zero` contains variable
`Zero`, but its zeroth power is the constant one and contains no variables.

For derivative after substitution, induction on the expression uses the two
pointwise derivative premises on a variable. The product case reuses
`eval_substitute` for its underived factors, then lifts the induction
hypotheses through multiplication and addition
congruence. Both new comparison helpers remain private; no equality of
expression trees or every-environment substitution claim follows.

`deriv_absent_factor` proves canonical equality of a left factor without the
variable and its derivative by applying `poly_eq_complete` to their evaluations.
`deriv_absent` sends the factor's derivative to zero under `cong`, which leaves
a zero-left product that does not reduce for a variable environment;
`zero_l for mul` removes it, and `zero_l for add` finishes the `trans` chain.
`deriv_const_factor` is its literal case: `occurs v (EConst k)` computes to
`False`, so its premise is `Proved`.

For the right-factor mirror, `deriv_absent_factor_right` uses `cong` to
replace the evaluated derivative of the right factor with `Zero`. This puts
`Zero` on the right of the second product. That product reduces to `Zero`,
then the sum with `Zero` on the right reduces to its first summand. Neither
step needs a `zero_l` proof: natural multiplication and addition recurse on
their second argument.

For a literal right factor, the derivative already reduces to zero, so
`poly_eq_complete` with a reflexive evaluation suffices. For a general absent
right factor, §26's law uses `deriv_absent` to establish that zero before those
reductions. None of these laws equates the expression trees structurally.

The power-rule and exponent-addition proofs induct on the exponent at the
evaluation level and close through `poly_eq_complete`. The non-trivial
arithmetic step in the power rule reflects a closed expression identity
through `poly_eq_sound` at `ring_env`. The remaining steps use the existing
multiplication associativity, unit, and zero class proofs; no new Nat law is
required.

`poly_eq_expr_pow` inducts on the exponent: its zero case holds by
computation, and its successor case applies `poly_eq_mul` to the induction
hypothesis and the base premise. `substitute_expr_pow` inducts the same way,
and its successor case applies `cong` with `λx. EMul x (substitute s e)` to the
induction hypothesis, so the trees are structurally equal; `poly_eq` bases
do not have structurally equal powers.

`normalize_poly_eq` composes `normalize_sound` with `poly_eq_complete` to show
that the normalized expression and its source have the same polynomial
function. `deriv_normalize` and `substitute_normalize` apply the existing
preservation laws to that result; they add no hypotheses and do not export
value-level laws. `poly_eq_normalize` transports a `poly_eq` premise from
both source expressions to their normal forms. It composes
`normalize_poly_eq` on the left with `poly_eq_trans`, and uses
`poly_eq_sym` to reverse `normalize_poly_eq` on the right before the
outer transitivity step. It needs no further premise or proof helper.
Clients derive pointwise evaluation equalities with `poly_eq_sound` when
needed.

## 5. Design notes

A variable index is a `Nat`, and the evaluator's environment is a total
`Nat → Nat` function. Multiplying `Mono a vs` by `Mono b ws` concatenates
`vs` before `ws` and computes the predecessor coefficient as
`add b (mul (Suc b) a)`. This form makes the exact list round trip reducible
without assuming a new arithmetic rule. Distribution retains repetitions
and order; equal evaluation does not imply equal monomial lists. In
particular, `x₀+x₀` and `2·x₀` can evaluate equally but remain structurally
distinct. The §1 `normalize : Expr → Expr` remains this ordered, noncanonical
operation; §2's separate `canonicalize : Expr → Poly` merges like terms.
Substitution preserves the original expression constructors and inserts each
variable's image once;
evaluating the original expression under `compose_env` gives the same result
as evaluating its substitution under the given environment. To apply two
substitutions, `compose_subst s t` visits each `t` image with `s`; it does not
change the single-pass behavior of either substitution. Differentiation of a
product keeps both summands in left-then-right order; derivatives of different
expressions with equal evaluations need not have identical expression trees.

A `PHorner p q` reads `p` with variable indices shifted upward and adds `q`
multiplied by variable zero. Collapsing `PHorner (PConst c) (PConst Zero)`
removes a redundant constant node. The zero second child must remain when the
first child is nonconstant, because shifting a variable still changes its
index. Public constructors may build noncanonical values; `canonicalize`
produces canonical ones. Comparison uses both natural-number order directions
for coefficient equality, not a new trusted equality primitive.

## 6. References

- [Polynomial ring](https://en.wikipedia.org/wiki/Polynomial_ring) —
  Wikipedia; background on polynomial terms and coefficient domains. The
  natural-number carrier here is not a field and this representation does
  not collect terms.
- [Horner's method](https://en.wikipedia.org/wiki/Horner%27s_method) —
  Wikipedia; orientation on nested polynomial representations. This module's
  recursive form indexes multiple variables and is not an evaluation-cost
  guarantee.

## 7. Trust & derivation

The [contract](../../../../spec/50-stdlib/66-symbolic-algebra.md) §§1–32 and
its [distributed seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial.md),
[canonical-equality seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-canonical-equality.md),
[substitution seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-substitution.md),
[composition seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-substitution-composition.md),
[derivative seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-derivative.md),
[commutation seed](../../../../conformance/stdlib/symbolic-algebra/seed-derivative-commutation.md),
[independent-variable seed](../../../../conformance/stdlib/symbolic-algebra/seed-derivative-independent-variable.md),
[absent-variable seed](../../../../conformance/stdlib/symbolic-algebra/seed-derivative-absent-variable.md),
[evaluation-absent seed](../../../../conformance/stdlib/symbolic-algebra/seed-eval-absent-variable.md),
[substitution-absent seed](../../../../conformance/stdlib/symbolic-algebra/seed-substitute-absent-variable.md),
[substitution-occurrence seed],
[evaluation-coincidence seed](../../../../conformance/stdlib/symbolic-algebra/seed-eval-coincidence.md),
[substitution-coincidence seed](../../../../conformance/stdlib/symbolic-algebra/seed-substitute-coincidence.md),
[derivative-substitution seed](../../../../conformance/stdlib/symbolic-algebra/seed-derivative-substitution.md),
[constant-factor seed](../../../../conformance/stdlib/symbolic-algebra/seed-derivative-constant-factor.md),
[absent-factor seed](../../../../conformance/stdlib/symbolic-algebra/seed-derivative-absent-factor.md),
[expression-power seed](../../../../conformance/stdlib/symbolic-algebra/seed-expression-power.md),
[expression-power multiplication seed](../../../../conformance/stdlib/symbolic-algebra/seed-expression-power-multiplication.md),
[expression-power congruence seed](../../../../conformance/stdlib/symbolic-algebra/seed-expression-power-congruence.md),
[equivalence seed](
 ../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-equivalence.md),
[normalization-transparency seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-normalize-transparent.md),
[normalization-congruence seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-normalize-congruence.md),
[iterated derivative seed][deriv-iter-seed],
[congruence seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-congruence.md), and
[pointwise-congruence seed](../../../../conformance/stdlib/symbolic-algebra/seed-nat-polynomial-substitution-pointwise-congruence.md)
specify the public surface and the seed observations. The equivalence seed is
authored but has not been Ken-checked or executed by the official conformance
runner. The public API comprises
`Expr`, `Monomial`, `Poly`, their exported constructors, sixteen operations,
and fifty-two checked theorems. Horner, substitution, differentiation and
normalization expose no additional helpers. Definition locates the
implementations and law statements; Using it gives client idioms;
Laws & proofs traces the proof families; Design notes separates their
representations and limits.

[deriv-iter-seed]: ../../../../conformance/stdlib/symbolic-algebra/seed-iterated-derivative-power.md

The source derives evaluation from the checked natural arithmetic, logic
transport, Boolean conjunction, natural order and list-append definitions.
Private functions and lemmas implement distribution, Horner collection,
canonicity, positivity, substitution, differentiation and expression
congruence, and proof rearrangements.
The root-loaded acceptance target compares exact trusted-`GlobalId` sets
before and after loading the package on its providers. The §11 package test
applies all three laws at arbitrary expressions, accepts a `Proved` decision
for equal polynomials, and refuses a false decision with the same proof form.
Its closed examples are separate from any conformance seed and do not
establish official conformance execution. The §12 package test applies the
premise-free generic law under a selective import, checks its owner, checked
body and unchanged trusted-`GlobalId` identities, then checks the actual
constant-factor seed's complete accepted client before its isolated
`Proved` refusal. The accepted control retains the derivative on the right;
the refused claim drops it. The §25 package test applies the generic
absence-only law under a selective import, checks its owner, Transparent
body and exact trusted identities, and checks both accepted rows of the
actual absent-factor seed before its isolated refusal. The §26 package test
checks the right-factor law's selective import, owned Transparent body and
unchanged trusted identities, then checks the [right-factor seed][right-factor-seed]
and confirms that neither `Proved` nor the left-factor law closes its open row.
The §27 package test checks the [normalization-freshness seed], including the
open law application, the zero-factor controls and checked refutation, and
the refusal of the converse, without adding any trusted identities.
The §28 package test checks the [power-freshness seed]: the open law, the
zeroth-power and square controls, and the checked refutation and refusal of
the converse. The `cat_symbolic_algebra_expr_pow_occurs` package test checks
that the owned law cites `or_right`, and that loading the package and its
client leaves the exact set of trusted identities unchanged. The client
applies the law at an open exponent and at two, checks occurrence at two and
absence at zero by computation, and rejects the claim of occurrence at zero.
The test uses its own client, not the separate [power-occurrence seed].

[right-factor-seed]: ../../../../conformance/stdlib/symbolic-algebra/seed-derivative-absent-factor-right.md
[normalization-freshness seed]:
 ../../../../conformance/stdlib/symbolic-algebra/seed-normalize-fresh.md
[power-freshness seed]:
 ../../../../conformance/stdlib/symbolic-algebra/seed-expr-pow-fresh.md
[power-occurrence seed]:
 ../../../../conformance/stdlib/symbolic-algebra/seed-expr-pow-occurs.md
[substitution-occurrence seed]:
 ../../../../conformance/stdlib/symbolic-algebra/seed-substitute-occurs.md

The §13 package test applies the pointwise law under a selective import at
arbitrary substitutions and expression, checks its owner and unchanged
trusted-`GlobalId` identities, then accepts the law and a direct `Proved`
control under two pointwise-equal images and refuses a wrong-image claim and
its false image premise at their own proof sites. The §14 package test
selectively imports `occurs` and `deriv_absent`, checks owner-local Transparent
bodies and exact trusted identities, and applies the open law under a
syntactic-absence premise. The actual seed's absent-index `Proved` control
accepts; its occurring-index and occurring-but-unused-index claims refuse
at their own premise, with the rest of the expression held fixed. The
`cat_symbolic_algebra_eval_absent` package test checks the open evaluation
law, its use in `deriv_independent`, and an absent-variable fixture against
an isolated occurring-variable refusal. The
`cat_symbolic_algebra_substitute_absent` package test checks the open
structural law and exact trust identity set, then accepts absent sum and
product shapes and the changed present-variable value. Its isolated false
unchanged-value and false absence-premise claims refuse separately. The
`cat_symbolic_algebra_eval_coincidence` package test checks the open law, its
exact trust identity set and the `eval_absent` consequence, accepts two
environments that differ at two absent variables, and refuses the same
agreement proof once one of those variables occurs. The
`cat_symbolic_algebra_substitute_coincidence` package test checks exact trust
identities, the open law and its `substitute_absent` consequence, and the
closed substitution values both when the changed variables are absent and
when one occurs. The same agreement proof refuses in the latter case.
The `cat_symbolic_algebra_substitute_fresh` package test compares exact trust
identities, checks open uses with `eval_absent` and `deriv_absent`, and
separates a fresh variable from one introduced by a replacement. The latter
row refuses at the client's freshness premise, not at the law application.
The `cat_symbolic_algebra_substitute_occurs` package test checks exact trust
identities, the open and sum applications of the law, and the accepted
[substitution-occurrence seed]. Its isolated refusal shows that an unused
replacement need not introduce a variable.
The differentiation-freshness package test compares exact trusted identities,
checks the open second-derivative client, and applies `deriv_fresh` to a
product in which variable two is absent. For variable one, the false premise
and the independent claim about the derivative both refuse. These checks
use package clients and do not execute the separate conformance seed.

The normalization-congruence package test checks the new generic public
law under a selective import, compares exact trusted-`GlobalId` identity
sets, accepts a commuted-sum premise and law application, and rejects a
false distinct-variable premise at its own proof on a fresh accepted prefix.
It does not execute the separate conformance seed.

The expression-power congruence package test applies both laws at arbitrary
arguments under a selective import, checks their owners, owner-local
Transparent bodies and exact trusted-`GlobalId` identity sets, and accepts
the commuted-sum square congruence and the substituted square. It refuses a
congruence between distinct variables, a substitution claim with the
substitution dropped, and a structural equality of the commuted-sum squares,
each at its own proof on a fresh accepted prefix. It does not execute the
separate conformance seed.

The `cat_symbolic_algebra_deriv_iter_add` package test checks the §32 law's
owned Transparent body, exact trusted identities and open client, and the
closed values that separate it from the claim of the
[iterated-derivative sum seed] that differentiates only the first summand; it
uses its own client, not that seed.

[iterated-derivative sum seed]:
 ../../../../conformance/stdlib/symbolic-algebra/seed-iterated-derivative-add.md

Package tests are not official conformance-runner execution or CI. The
extension adds no Axiom, postulate, primitive or foreign operation; inherited
trust from the prelude and dependencies remains distinct from local trust.
