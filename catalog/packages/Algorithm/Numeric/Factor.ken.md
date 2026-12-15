# Prime factorisation of natural numbers

`factors` returns prime factors in nondecreasing order, with repetitions.
The list is empty for zero and one. The package provides proofs about
product, primality and order alongside the computation.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A client that reports the factors of a natural number needs multiplicity
and order, not just one divisor. It can print the list as returned, or
count equal neighbours to print exponents. Parsing and formatting stay
outside this package.

## 2. Definition

`factors` projects a factor list from a private certified search. `Prime`
uses Gcd's `Divides` witness rather than a new divisibility predicate.
`list_product` uses one as the empty product.

```ken
import Core.Classes.LawfulClasses (leq_nat)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.Conjunction (And, and_intro)

import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order
  (sub,
    lt_nat,
    leq_nat_mul_right_mono,
    mul_sub_distrib_r,
    leq_nat_add_left_bound,
    leq_nat_add_right_bound,
    leq_nat_add_mono,
    leq_nat_suc_add_right,
    leq_nat_successor_bound)

import Data.Collections.Derived (list_elem, is_sorted)

import Algorithm.Numeric.Gcd (Divides, MkDivides)

pub fn factors (n : Nat) : List Nat = run_values n (Suc (Suc Zero)) (factor_spec n)

pub data Prime (p : Nat) : Type where {
  MkPrime :
    Equal Bool (leq_nat (Suc (Suc Zero)) p) True
    → ((d : Nat) → Divides d p → Or (Equal Nat d (Suc Zero)) (Equal Nat d p))
    → Prime p
}

export MkPrime

pub fn list_product (xs : List Nat) : Nat =
  match xs {
    Nil ↦ Suc Zero;
    Cons x rest ↦ mul x (list_product rest)
  }
```

### Public laws

The product law takes a positive-input proof. `factor_prime` returns a
Type-valued witness; `factor_sorted` asserts adjacent nondecreasing
order. `factor_zero` independently pins the value on zero.

```ken
pub theorem factor_product
      (n : Nat) (positive : Equal Bool (leq_nat (Suc Zero) n) True)
    : Equal Nat (list_product (factors n)) n =
  run_product n (Suc (Suc Zero)) (factor_spec n) positive

pub fn factor_prime (n : Nat) (p : Nat) (member : list_elem Nat p (factors n)) : Prime p =
  run_prime n (Suc (Suc Zero)) (factor_spec n) p member

pub theorem factor_sorted (n : Nat) : is_sorted Nat leq_nat (factors n) =
  run_sorted n (Suc (Suc Zero)) (factor_spec n)

pub theorem factor_zero : Equal (List Nat) (factors Zero) (Nil Nat) = Proved
```

### Trial division and its bound

Search starts at two. The invariant `skipped n d` excludes all divisors
of `n` from two up to but not including `d`. A failed trial extends that
interval. A successful trial supplies a quotient, outputs `d`, and
continues at the same `d`; any smaller divisor of the quotient would
also divide `n`. The cases with no fuel and with `d` above a remaining
value greater than one are contradictions under the bound and invariant,
not arbitrary output branches.

The measure is `n + (n - d)` with saturating subtraction. A divide step
strictly decreases `n` without increasing `n - d`. In a failed trial
`d` is strictly below `n` because `n` divides itself, so advancing
strictly decreases `n - d`. The two bounds justify recursion on the
remaining fuel using only existing Nat arithmetic and order laws.

```ken
fn factor_spec (n : Nat) : FactorRun n (Suc (Suc Zero)) =
  factor_fuel (Suc (add n n)) n (Suc (Suc Zero)) Proved (skip_start n) (start_fuel n)

fn factor_fuel
      (fuel : Nat)
    : (n : Nat)
      → (d : Nat)
      → Equal Bool (leq_nat (Suc (Suc Zero)) d) True
      → skipped n d
      → Equal Bool (leq_nat (measure n d) fuel) True
      → FactorRun n d =
  match fuel {
    Zero ↦
      λn.
        match n {
          Zero ↦ λd lo prior bound. empty_zero d;
          Suc n2 ↦
            λd lo prior bound.
              absurd
                ((proof trans for leq_nat)
                  (Suc n2)
                  (measure (Suc n2) d)
                  Zero
                  (leq_nat_add_left_bound (Suc n2) (sub (Suc n2) d))
                  bound)
        };
    Suc rest ↦
      λn.
        match n {
          Zero ↦ λd lo prior bound. empty_zero d;
          Suc n1 ↦
            match n1 {
              Zero ↦ λd lo prior bound. empty_one d;
              Suc n2 ↦
                λd lo prior bound.
                  match inspect (leq_nat d (Suc (Suc n2))) {
                    FactorNo too_high ↦
                      absurd
                        (prior
                          (Suc (Suc n2))
                          (two_below n2)
                          (leq_flip_false d (Suc (Suc n2)) too_high)
                          (divides_self (Suc (Suc n2))));
                    FactorYes inside ↦
                      match positive_quotient (Suc n2) d (leq_lower_successor (Suc Zero) d lo) {
                        FactorMiss failed ↦
                          weaken_run
                            (Suc (Suc n2))
                            d
                            (factor_fuel
                              rest
                              (Suc (Suc n2))
                              (Suc d)
                              ((proof trans for leq_nat)
                                (Suc (Suc Zero))
                                d
                                (Suc d)
                                lo
                                (leq_nat_successor_bound d))
                              (advance_skipped (Suc (Suc n2)) d prior failed)
                              (next_fuel
                                (Suc (Suc n2))
                                d
                                rest
                                (failed_trial_strict (Suc (Suc n2)) d inside failed)
                                bound));
                        FactorHit k same ↦
                          prepend_run
                            (Suc (Suc n2))
                            d
                            k
                            same
                            (least_prime
                              (Suc (Suc n2))
                              d
                              lo
                              prior
                              (MkDivides d (Suc (Suc n2)) (Suc k) same))
                            (factor_fuel
                              rest
                              (Suc k)
                              d
                              lo
                              (divide_skipped (Suc (Suc n2)) d (Suc k) same prior)
                              (divide_fuel
                                (Suc (Suc n2))
                                d
                                (Suc k)
                                rest
                                (rewrite_leq_right
                                  (mul d (Suc k))
                                  (Suc (Suc n2))
                                  (Suc (Suc k))
                                  (sym Nat (Suc (Suc n2)) (mul d (Suc k)) same)
                                  (quotient_smaller k d lo))
                                bound))
                      }
                  }
            }
        }
  }

fn skipped (n : Nat) (d : Nat) : Omega =
  (c : Nat)
    → Equal Bool
    (leq_nat (Suc (Suc Zero)) c)
    True → Equal Bool
    (leq_nat (Suc c) d)
    True → Divides c n → Bottom

theorem two_below (n : Nat) : Equal Bool (leq_nat (Suc (Suc Zero)) (Suc (Suc n))) True =
  (proof refl for leq_nat) Zero

theorem skip_start (n : Nat) : skipped n (Suc (Suc Zero)) =
  λc lower upper h. order_conflict c (Suc (Suc Zero)) lower upper

theorem advance_skipped
      (n : Nat) (d : Nat) (prior : skipped n d) (failed : Divides d n → Bottom)
    : skipped n (Suc d) =
  λc lower upper h.
    match inspect (leq_nat (Suc c) d) {
      FactorYes less ↦ prior c lower less h;
      FactorNo not_less ↦
        let same : Equal Nat c d =
          (proof antisym for leq_nat)
            c
            d
            upper
            ((proof false_reverse_leq for lt_nat)
              c
              d
              (trans
                Bool
                (lt_nat c d)
                (leq_nat (Suc c) d)
                False
                ((proof leq_suc for lt_nat) c d)
                not_less))
        in
          failed (J (λz _. Divides z n) h same)
    }

theorem divide_skipped
      (n : Nat) (d : Nat) (q : Nat) (same : Equal Nat n (mul d q)) (prior : skipped n d)
    : skipped q d =
  λc lower upper h. prior c lower upper (divides_multiple n d q same c h)

theorem failed_trial_strict
      (n : Nat)
      (d : Nat)
      (inside : Equal Bool (leq_nat d n) True)
      (failed : Divides d n → Bottom)
    : Equal Bool (leq_nat (Suc d) n) True =
  match inspect (leq_nat n d) {
    FactorNo not_back ↦ leq_flip_false n d not_back;
    FactorYes back ↦
      absurd
        (failed
          (J
            (λz _. Divides d z)
            (divides_self d)
            ((proof antisym for leq_nat) d n inside back)))
  }

fn measure (n : Nat) (d : Nat) : Nat = add n (sub n d)

theorem start_fuel
      (n : Nat)
    : Equal Bool (leq_nat (measure n (Suc (Suc Zero))) (Suc (add n n))) True =
  (proof trans for leq_nat)
    (measure n (Suc (Suc Zero)))
    (add n n)
    (Suc (add n n))
    (leq_nat_add_mono
      n
      n
      (sub n (Suc (Suc Zero)))
      n
      ((proof refl for leq_nat) n)
      ((proof leq_left for sub) n (Suc (Suc Zero))))
    (leq_nat_successor_bound (add n n))

theorem divide_fuel
      (n : Nat)
      (d : Nat)
      (q : Nat)
      (fuel : Nat)
      (smaller : Equal Bool (leq_nat (Suc q) n) True)
      (bound : Equal Bool (leq_nat (measure n d) (Suc fuel)) True)
    : Equal Bool (leq_nat (measure q d) fuel) True =
  (proof trans for leq_nat)
    (Suc (measure q d))
    (measure n d)
    (Suc fuel)
    (rewrite_leq_left
      (add (Suc q) (sub q d))
      (Suc (measure q d))
      (measure n d)
      (sym Nat (Suc (measure q d)) (add (Suc q) (sub q d)) (succ_sum_left q (sub q d)))
      (leq_nat_add_mono
        (Suc q)
        n
        (sub q d)
        (sub n d)
        smaller
        ((proof left_mono for sub) q n d (leq_lower_successor q n smaller))))
    bound

theorem next_fuel
      (n : Nat)
      (d : Nat)
      (fuel : Nat)
      (smaller : Equal Bool (leq_nat (Suc d) n) True)
      (bound : Equal Bool (leq_nat (measure n d) (Suc fuel)) True)
    : Equal Bool (leq_nat (measure n (Suc d)) fuel) True =
  (proof trans for leq_nat)
    (Suc (measure n (Suc d)))
    (measure n d)
    (Suc fuel)
    (leq_nat_add_mono
      n
      n
      (Suc (sub n (Suc d)))
      (sub n d)
      ((proof refl for leq_nat) n)
      ((proof suc_decreases for sub) n d smaller))
    bound

theorem quotient_smaller
      (k : Nat) (d : Nat) (lower : Equal Bool (leq_nat (Suc (Suc Zero)) d) True)
    : Equal Bool (leq_nat (Suc (Suc k)) (mul d (Suc k))) True =
  (proof trans for leq_nat)
    (Suc (Suc k))
    (mul (Suc (Suc Zero)) (Suc k))
    (mul d (Suc k))
    (twice_bound k)
    (leq_nat_mul_right_mono (Suc (Suc Zero)) d k lower)

theorem twice_bound
      (k : Nat)
    : Equal Bool (leq_nat (Suc (Suc k)) (mul (Suc (Suc Zero)) (Suc k))) True =
  rewrite_leq_right
    (add (Suc k) (Suc k))
    (mul (Suc (Suc Zero)) (Suc k))
    (Suc (Suc k))
    (sym Nat (mul (Suc (Suc Zero)) (Suc k)) (add (Suc k) (Suc k)) (double_mul (Suc k)))
    (leq_nat_add_mono
      (Suc k)
      (Suc k)
      (Suc Zero)
      (Suc k)
      ((proof refl for leq_nat) (Suc k))
      Proved)

theorem double_mul (q : Nat) : Equal Nat (mul (Suc (Suc Zero)) q) (add q q) =
  trans
    Nat
    (mul (Suc (Suc Zero)) q)
    (mul q (Suc (Suc Zero)))
    (add q q)
    ((proof comm for mul) (Suc (Suc Zero)) q)
    (cong Nat Nat (add Zero q) q (λz. add z q) ((proof zero_l for add) q))

theorem succ_sum_left (x : Nat) (y : Nat) : Equal Nat (Suc (add x y)) (add (Suc x) y) =
  sym Nat (add (Suc x) y) (Suc (add x y)) ((proof suc_l for add) x y)
```

### Private quotient search

A positive divisor is repeatedly subtracted from the dividend. Exact
results carry the multiplication equation; inexact results rule out a
`Divides` witness. The fuel bound decreases with every subtraction.
For a positive dividend, an exact quotient is positive.

```ken
fn positive_quotient
      (n : Nat) (d : Nat) (positive : Equal Bool (leq_nat (Suc Zero) d) True)
    : PosQuotient d n =
  match quotient (Suc n) d positive {
    FactorExact x exact ↦ keep_positive n d x exact;
    FactorInexact failed ↦ FactorMiss d n failed
  }

data PosQuotient (d : Nat) (n : Nat) : Type where {
  FactorHit : (k : Nat) → Equal Nat (Suc n) (mul d (Suc k)) → PosQuotient d n;
  FactorMiss : (Divides d (Suc n) → Bottom) → PosQuotient d n
}

fn keep_positive (n : Nat) (d : Nat) (q : Nat) : Equal Nat (Suc n) (mul d q) → PosQuotient d n =
  match q {
    Zero ↦ λe. absurd e;
    Suc k ↦ λe. FactorHit d n k e
  }

fn quotient
      (n : Nat) (d : Nat) (positive : Equal Bool (leq_nat (Suc Zero) d) True)
    : Quotient d n =
  quotient_fuel (Suc n) n d positive ((proof refl for leq_nat) (Suc n))

data Quotient (d : Nat) (n : Nat) : Type where {
  FactorExact : (q : Nat) → Equal Nat n (mul d q) → Quotient d n;
  FactorInexact : (Divides d n → Bottom) → Quotient d n
}

fn quotient_fuel
      (fuel : Nat)
    : (n : Nat)
      → (d : Nat)
      → Equal Bool (leq_nat (Suc Zero) d) True
      → Equal Bool (leq_nat (Suc n) fuel) True
      → Quotient d n =
  match fuel {
    Zero ↦ λn d positive bound. absurd bound;
    Suc rest ↦
      λn.
        match n {
          Zero ↦ λd positive bound. FactorExact d Zero Zero Proved;
          Suc small ↦
            λd positive bound.
              match inspect (leq_nat d (Suc small)) {
                FactorNo below ↦
                  FactorInexact
                    d
                    (Suc small)
                    (λh.
                      absurd
                        (trans
                          Bool
                          False
                          (leq_nat d (Suc small))
                          True
                          (sym Bool (leq_nat d (Suc small)) False below)
                          (positive_multiple_bound d small h)));
                FactorYes enough ↦
                  lift_quotient
                    (Suc small)
                    d
                    enough
                    (quotient_fuel
                      rest
                      (sub (Suc small) d)
                      d
                      positive
                      ((proof trans for leq_nat)
                        (Suc (sub (Suc small) d))
                        (Suc small)
                        rest
                        ((proof right_antitone for sub) (Suc small) (Suc Zero) d positive)
                        bound))
              }
        }
  }

fn lift_quotient
      (n : Nat)
      (d : Nat)
      (enough : Equal Bool (leq_nat d n) True)
      (small : Quotient d (sub n d))
    : Quotient d n =
  match small {
    FactorExact q eqn ↦
      FactorExact
        d
        n
        (Suc q)
        (trans
          Nat
          n
          (add (sub n d) d)
          (mul d (Suc q))
          (sym Nat (add (sub n d) d) n ((proof add_cancel for sub) d n enough))
          (cong Nat Nat (sub n d) (mul d q) (λz. add z d) eqn));
    FactorInexact no_factor ↦ FactorInexact d n (λh. no_factor (subtract_divisor d n h))
  }

fn subtract_divisor (d : Nat) (n : Nat) (h : Divides d n) : Divides d (sub n d) =
  match h {
    MkDivides q eqn ↦
      MkDivides
        d
        (sub n d)
        (sub q (Suc Zero))
        (trans
          Nat
          (sub n d)
          (sub (mul d q) (mul d (Suc Zero)))
          (mul d (sub q (Suc Zero)))
          (J
            (λz _. Equal Nat (sub n d) (sub z (mul d (Suc Zero))))
            (cong
              Nat
              Nat
              d
              (mul d (Suc Zero))
              (λz. sub n z)
              (sym Nat (mul d (Suc Zero)) d ((proof one_r for mul) d)))
            eqn)
          (sym
            Nat
            (mul d (sub q (Suc Zero)))
            (sub (mul d q) (mul d (Suc Zero)))
            (mul_sub_distrib_r d q (Suc Zero))))
  }

theorem positive_multiple_bound
      (d : Nat) (n : Nat)
    : Divides d (Suc n) → Equal Bool (leq_nat d (Suc n)) True =
  λh.
    match h {
      MkDivides q eqn ↦ multiple_bound d n q eqn
    }

theorem multiple_bound
      (d : Nat) (n : Nat)
    : (q : Nat) → Equal Nat (Suc n) (mul d q) → Equal Bool (leq_nat d (Suc n)) True =
  λq.
    match q {
      Zero ↦ λeqn. absurd eqn;
      Suc k ↦
        λeqn.
          rewrite_leq_right
            (mul d (Suc k))
            (Suc n)
            d
            (sym Nat (Suc n) (mul d (Suc k)) eqn)
            (leq_nat_add_right_bound (mul d k) d)
    }
```

### Search certificate and member extraction

A private run certificate records the output list, product for a
positive input, member primality, sortedness, and a lower bound on the
head, if any. Prepending the current divisor preserves order by the
head bound. Advancing the candidate weakens that bound by one without
changing the list. To get a `Prime` from truncated list membership,
`prime_cons` first decides whether the queried value is the head. Only
in the unequal case does it eliminate the truncation, and then solely
to prove the Omega-valued membership of the tail.

```ken
data FactorRun (n : Nat) (d : Nat) : Type where {
  MkFactorRun :
    (xs : List Nat)
    → (Equal Bool (leq_nat (Suc Zero) n) True → Equal Nat (list_product xs) n)
    → ((p : Nat) → list_elem Nat p xs → Prime p)
    → is_sorted Nat leq_nat xs
    → floor_bound d xs
    → FactorRun n d
}

fn floor_bound (d : Nat) (xs : List Nat) : Omega =
  match xs {
    Nil ↦ Top;
    Cons x rest ↦ Equal Bool (leq_nat d x) True
  }

fn run_values (n : Nat) (d : Nat) (run : FactorRun n d) : List Nat =
  match run {
    MkFactorRun xs _ _ _ _ ↦ xs
  }

theorem run_product
      (n : Nat) (d : Nat) (run : FactorRun n d)
    : Equal Bool (leq_nat (Suc Zero) n) True → Equal Nat (list_product (run_values n d run)) n =
  match run {
    MkFactorRun xs product _ _ _ ↦ product
  }

fn run_prime
      (n : Nat) (d : Nat) (run : FactorRun n d)
    : (p : Nat) → list_elem Nat p (run_values n d run) → Prime p =
  match run {
    MkFactorRun xs _ primes _ _ ↦ primes
  }

theorem run_sorted
      (n : Nat) (d : Nat) (run : FactorRun n d)
    : is_sorted Nat leq_nat (run_values n d run) =
  match run {
    MkFactorRun xs _ _ sorted _ ↦ sorted
  }

fn empty_zero (d : Nat) : FactorRun Zero d =
  MkFactorRun
    Zero
    d
    (Nil Nat)
    (λpositive. absurd positive)
    (λp member. absurd member)
    Proved
    Proved

fn empty_one (d : Nat) : FactorRun (Suc Zero) d =
  MkFactorRun
    (Suc Zero)
    d
    (Nil Nat)
    (λpositive. Proved)
    (λp member. absurd member)
    Proved
    Proved

fn weaken_run (n : Nat) (d : Nat) (run : FactorRun n (Suc d)) : FactorRun n d =
  match run {
    MkFactorRun xs product primes sorted floor ↦
      MkFactorRun n d xs product primes sorted (weaken_floor d xs floor)
  }

theorem weaken_floor (d : Nat) (xs : List Nat) : floor_bound (Suc d) xs → floor_bound d xs =
  match xs {
    Nil ↦ λfloor. floor;
    Cons x rest ↦ λfloor. leq_lower_successor d x floor
  }

fn prepend_run
      (n : Nat)
      (d : Nat)
      (k : Nat)
      (same : Equal Nat n (mul d (Suc k)))
      (prime : Prime d)
      (run : FactorRun (Suc k) d)
    : FactorRun n d =
  match run {
    MkFactorRun xs product primes sorted floor ↦
      MkFactorRun
        n
        d
        (Cons Nat d xs)
        (λpositive. cons_product n d k same xs (product Proved))
        (prime_cons d xs prime primes)
        (sorted_cons d xs sorted floor)
        ((proof refl for leq_nat) d)
  }

theorem cons_product
      (n : Nat)
      (d : Nat)
      (k : Nat)
      (same : Equal Nat n (mul d (Suc k)))
      (xs : List Nat)
      (product : Equal Nat (list_product xs) (Suc k))
    : Equal Nat (mul d (list_product xs)) n =
  trans
    Nat
    (mul d (list_product xs))
    (mul d (Suc k))
    n
    (cong Nat Nat (list_product xs) (Suc k) (λz. mul d z) product)
    (sym Nat n (mul d (Suc k)) same)

theorem sorted_cons
      (d : Nat) (xs : List Nat)
    : is_sorted Nat leq_nat xs → floor_bound d xs → is_sorted Nat leq_nat (Cons Nat d xs) =
  match xs {
    Nil ↦ λsorted floor. Proved;
    Cons x rest ↦
      λsorted floor.
        and_intro
          (Equal Bool (leq_nat d x) True)
          (is_sorted Nat leq_nat (Cons Nat x rest))
          floor
          sorted
  }

fn prime_cons
      (d : Nat)
      (xs : List Nat)
      (prime : Prime d)
      (primes : (p : Nat) → list_elem Nat p xs → Prime p)
    : (p : Nat) → list_elem Nat p (Cons Nat d xs) → Prime p =
  λp member.
    match inspect (leq_nat p d) {
      FactorNo no ↦ primes p (not_head p d xs (λh. different p d no h) member);
      FactorYes pd ↦
        match inspect (leq_nat d p) {
          FactorNo no ↦
            primes p (not_head p d xs (λh. different d p no (sym Nat p d h)) member);
          FactorYes dp ↦ J (λz _. Prime z) prime ((proof antisym for leq_nat) d p dp pd)
        }
    }

theorem not_head
      (p : Nat)
      (d : Nat)
      (xs : List Nat)
      (apart : Equal Nat p d → Bottom)
      (member : list_elem Nat p (Cons Nat d xs))
    : list_elem Nat p xs =
  elim_trunc
    (list_elem Nat p xs)
    (λchoice.
      match choice {
        Inl same ↦ absurd (apart same);
        Inr later ↦ later
      })
    member

theorem different
      (a : Nat) (b : Nat) (bad : Equal Bool (leq_nat a b) False) (h : Equal Nat a b)
    : Bottom =
  absurd
    (trans
      Bool
      False
      (leq_nat a b)
      True
      (sym Bool (leq_nat a b) False bad)
      (rewrite_leq_right a b a h ((proof refl for leq_nat) a)))
```

### Least divisor is prime

If a smaller non-unit divisor divides the chosen divisor, divisibility
transitivity makes it divide the remaining value, contradicting the
search invariant. A divisor of the quotient likewise gives a divisor
of the remaining value. All witnesses use the unchanged Gcd family.

```ken
fn least_prime
      (n : Nat)
      (d : Nat)
      (lower : Equal Bool (leq_nat (Suc (Suc Zero)) d) True)
      (prior : skipped n d)
      (h : Divides d n)
    : Prime d =
  MkPrime d lower (least_cases n d lower prior h)

fn least_cases
      (n : Nat)
      (d : Nat)
      (lower : Equal Bool (leq_nat (Suc (Suc Zero)) d) True)
      (prior : skipped n d)
      (h : Divides d n)
    : (c : Nat) → Divides c d → Or (Equal Nat c (Suc Zero)) (Equal Nat c d) =
  λc.
    match c {
      Zero ↦ λdiv. absurd (zero_not_divisor d lower div);
      Suc tail ↦
        match tail {
          Zero ↦ λdiv. Inl (Equal Nat (Suc Zero) (Suc Zero)) (Equal Nat (Suc Zero) d) Proved;
          Suc rest ↦
            λdiv.
              match inspect (leq_nat (Suc (Suc (Suc rest))) d) {
                FactorYes smaller ↦
                  absurd
                    (prior
                      (Suc (Suc rest))
                      Proved
                      smaller
                      (divides_trans (Suc (Suc rest)) d n div h));
                FactorNo not_less ↦
                  Inr
                    (Equal Nat (Suc (Suc rest)) (Suc Zero))
                    (Equal Nat (Suc (Suc rest)) d)
                    ((proof antisym for leq_nat)
                      (Suc (Suc rest))
                      d
                      (divisor_bounded (Suc (Suc rest)) d lower div)
                      ((proof false_reverse_leq for lt_nat)
                        (Suc (Suc rest))
                        d
                        (trans
                          Bool
                          (lt_nat (Suc (Suc rest)) d)
                          (leq_nat (Suc (Suc (Suc rest))) d)
                          False
                          ((proof leq_suc for lt_nat) (Suc (Suc rest)) d)
                          not_less)))
              }
        }
    }

theorem divisor_bounded
      (c : Nat) (d : Nat)
    : Equal Bool (leq_nat (Suc (Suc Zero)) d) True
      → Divides c d
      → Equal Bool (leq_nat c d) True =
  match d {
    Zero ↦ λlo h. absurd lo;
    Suc k ↦ λlo h. positive_multiple_bound c k h
  }

theorem zero_not_divisor
      (d : Nat)
    : Equal Bool (leq_nat (Suc (Suc Zero)) d) True → Divides Zero d → Bottom =
  match d {
    Zero ↦ λlo h. absurd lo;
    Suc k ↦
      λlo h.
        match h {
          MkDivides q eqn ↦
            absurd (trans Nat (Suc k) (mul Zero q) Zero eqn ((proof zero_l for mul) q))
        }
  }

fn divides_self (d : Nat) : Divides d d =
  MkDivides d d (Suc Zero) (sym Nat (mul d (Suc Zero)) d ((proof one_r for mul) d))

fn divides_trans
      (a : Nat) (b : Nat) (c : Nat) (first : Divides a b) (second : Divides b c)
    : Divides a c =
  match first {
    MkDivides k ab ↦
      match second {
        MkDivides q bc ↦
          MkDivides
            a
            c
            (mul k q)
            (trans
              Nat
              c
              (mul b q)
              (mul a (mul k q))
              bc
              (trans
                Nat
                (mul b q)
                (mul (mul a k) q)
                (mul a (mul k q))
                (cong Nat Nat b (mul a k) (λz. mul z q) ab)
                (sym Nat (mul a (mul k q)) (mul (mul a k) q) ((proof assoc for mul) a k q))))
      }
  }

fn divides_multiple
      (n : Nat) (d : Nat) (q : Nat) (same : Equal Nat n (mul d q)) (c : Nat) (h : Divides c q)
    : Divides c n =
  match h {
    MkDivides k qeq ↦
      J
        (λz _. Divides c z)
        (divides_trans c q (mul d q) h (MkDivides q (mul d q) d ((proof comm for mul) d q)))
        (sym Nat n (mul d q) same)
  }

data BoolCase (b : Bool) : Type where {
  FactorYes : Equal Bool b True → BoolCase b;
  FactorNo : Equal Bool b False → BoolCase b
}

fn inspect (b : Bool) : BoolCase b =
  match b {
    True ↦ FactorYes True Proved;
    False ↦ FactorNo False Proved
  }

theorem order_conflict
      (a : Nat)
      (b : Nat)
      (forward : Equal Bool (leq_nat b a) True)
      (backward : Equal Bool (leq_nat (Suc a) b) True)
    : Bottom =
  lt_not_leq a b ((proof from_leq_suc for lt_nat) a b backward) forward

theorem lt_not_leq
      (a : Nat)
      (b : Nat)
      (strict : Equal Bool (lt_nat a b) True)
      (reverse : Equal Bool (leq_nat b a) True)
    : Bottom =
  absurd
    (trans
      Bool
      False
      (lt_nat a b)
      True
      (sym Bool (lt_nat a b) False ((proof leq_not_lt for lt_nat) b a reverse))
      strict)

theorem leq_lower_successor
      (a : Nat) (b : Nat) (h : Equal Bool (leq_nat (Suc a) b) True)
    : Equal Bool (leq_nat a b) True =
  (proof trans for leq_nat) a (Suc a) b (leq_nat_successor_bound a) h

theorem leq_flip_false
      (a : Nat)
    : (b : Nat) → Equal Bool (leq_nat a b) False → Equal Bool (leq_nat (Suc b) a) True =
  match a {
    Zero ↦ λb h. absurd h;
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. Proved;
          Suc b2 ↦ λh. leq_flip_false a2 b2 h
        }
  }

theorem rewrite_leq_left
      (a : Nat) (b : Nat) (k : Nat) (h : Equal Nat a b)
    : Equal Bool (leq_nat a k) True → Equal Bool (leq_nat b k) True =
  λok. J (λz _. Equal Bool (leq_nat z k) True) ok h

theorem rewrite_leq_right
      (a : Nat) (b : Nat) (k : Nat) (h : Equal Nat a b)
    : Equal Bool (leq_nat k a) True → Equal Bool (leq_nat k b) True =
  λok. J (λz _. Equal Bool (leq_nat k z) True) ok h
```

## 3. Using it

For 12, `factors` gives `[2, 2, 3]`; for 360 it gives
`[2, 2, 2, 3, 3, 5]`. Both zero and one give the empty list, whose
product is one. The product law does not claim that the empty list
multiplies to zero.

## 4. Laws & proofs

The proof bodies for the four public laws are checked in §2. The
search's bound and the certificate are both private; users provide
neither fuel nor a termination proof.

## 5. Design notes

This is trial division over structural naturals, without a fixed-width
input limit or a performance promise for large inputs. The quotient
helper is private. A checked uniqueness law is deferred: it needs
Euclid's lemma and supporting Gcd laws outside this package's contract.

## 6. References

- [§32, Prime factorisation of Nat][factor-spec] gives the contract.
- [`Algorithm.Numeric.Gcd`](Gcd.ken.md) supplies `Divides`.

## 7. Trust & derivation

The factor search and its proofs use structural recursion, existing Nat
arithmetic and order, and checked equality transport. Nothing is added
to the trusted base. GNU coreutils 9.7 binary output was used only to
measure the command's behavior; no GNU source was used.

[factor-spec]: ../../../../spec/50-stdlib/68-numerical.md#32-prime-factorisation-of-nat
