# Verified Euclidean greatest common divisor

This package presents Euclid's algorithm over unary natural numbers.  Its
headline operation is `divides_gcd`: every common divisor of the two inputs
also divides their computed gcd.  An explicit structural fuel argument makes
the subtraction-based decrease visible to Ken's termination checker.

## Definition

The package reuses canonical addition, multiplication, and right
multiplication distributivity from `Nat` arithmetic and imports the canonical
`leq_nat` identity from its class-owning provider. Saturating subtraction, its
cancellation and zero-left laws, and order bounds come from the `Nat` order
facade. Equality transport comes from `Core.Logic.Transport`;
`subst_divides` uses its public `subst` to move a quotient witness.
The three data carriers come first in loader dependency order. `divides_gcd`
is then the first function in the uninterrupted checked function/proof run,
followed by its increasingly fundamental implementation support.

The package exports `Divides` with its constructor `MkDivides`, `gcd`, the
contract functions `divides_gcd`, `gcd_divides_left`, and `gcd_divides_right`,
and the attached proofs `gcd::comm` and `gcd::zero_r`. The commutation proof
uses the imported `leq_nat_add_right_bound`, antisymmetry of `leq_nat`, and
`mul::zero_l`.

```ken
import Core.Classes.LawfulClasses (leq_nat)

import Core.Logic.Transport (cong, subst, sym, trans)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_r)

import Data.Numeric.Nat.Order
  (leq_nat_successor_bound,
    leq_nat_weaken_right,
    leq_nat_add_right_bound,
    sub,
    mul_sub_distrib_r)

pub data Divides (d : Nat) (n : Nat) : Type where {
  MkDivides : (quotient : Nat) → Equal Nat n (mul d quotient) → Divides d n
}

export MkDivides

data BoolView (value : Bool) : Type where {
  BoolIsTrue : Equal Bool value True → BoolView value;
  BoolIsFalse : Equal Bool value False → BoolView value
}

data GcdSpec (a : Nat) (b : Nat) (g : Nat) : Type where {
  MkGcdSpec :
    Divides g a
    → Divides g b
    → ((d : Nat) → Divides d a → Divides d b → Divides d g)
    → GcdSpec a b g
}

pub fn divides_gcd
      (d : Nat) (a : Nat) (b : Nat) (da : Divides d a) (db : Divides d b)
    : Divides d (gcd a b) =
  gcd_spec_greatest a b (gcd a b) (gcd_spec a b) d da db

pub fn gcd_divides_left (a : Nat) (b : Nat) : Divides (gcd a b) a =
  gcd_spec_left a b (gcd a b) (gcd_spec a b)

pub fn gcd_divides_right (a : Nat) (b : Nat) : Divides (gcd a b) b =
  gcd_spec_right a b (gcd a b) (gcd_spec a b)

pub proof comm for gcd (a : Nat) (b : Nat) : Equal Nat (gcd a b) (gcd b a) =
  divides_antisym
    (gcd a b)
    (gcd b a)
    (divides_gcd (gcd a b) b a (gcd_divides_right a b) (gcd_divides_left a b))
    (divides_gcd (gcd b a) a b (gcd_divides_right b a) (gcd_divides_left b a))

pub proof zero_r for gcd (a : Nat) : Equal Nat (gcd a Zero) a =
  divides_antisym
    (gcd a Zero)
    a
    (gcd_divides_left a Zero)
    (divides_gcd a a Zero (divides_self a) (divides_zero a))

fn gcd_spec (a : Nat) (b : Nat) : GcdSpec a b (gcd a b) =
  gcd_fuel_spec
    (Suc (add a b))
    a
    b
    (leq_nat_weaken_right (add a b) (add a b) ((proof refl for leq_nat) (add a b)))

fn gcd_fuel_spec
      (fuel : Nat)
    : (a : Nat)
      → (b : Nat)
      → Equal Bool (leq_nat (add a b) fuel) True
      → GcdSpec a b (gcd_fuel fuel a b) =
  match fuel {
    Zero ↦
      λa.
        λb.
          match b {
            Zero ↦
              match a {
                Zero ↦
                  λbound.
                    MkGcdSpec
                      Zero
                      Zero
                      Zero
                      (divides_zero Zero)
                      (divides_zero Zero)
                      (λd. λda. λdb. da);
                Suc a2 ↦ λbound. absurd bound
              };
            Suc b2 ↦ λbound. absurd bound
          };
    Suc fuel2 ↦
      λa.
        match a {
          Zero ↦
            λb. λbound. MkGcdSpec Zero b b (divides_zero b) (divides_self b) (λd. λda. λdb. db);
          Suc a2 ↦
            λb.
              match b {
                Zero ↦
                  λbound.
                    MkGcdSpec
                      (Suc a2)
                      Zero
                      (Suc a2)
                      (divides_self (Suc a2))
                      (divides_zero (Suc a2))
                      (λd. λda. λdb. da);
                Suc b2 ↦
                  λbound.
                    match bool_view (leq_nat (Suc a2) (Suc b2)) {
                      BoolIsTrue order ↦
                        let
                          g = gcd_fuel fuel2 (Suc a2) (sub (Suc b2) (Suc a2));
                          recurse =
                            gcd_fuel_spec
                              fuel2
                              (Suc a2)
                              (sub (Suc b2) (Suc a2))
                              (fuel_bound_sub_right a2 b2 fuel2 order bound);
                          ga = gcd_spec_left (Suc a2) (sub (Suc b2) (Suc a2)) g recurse;
                          gr = gcd_spec_right (Suc a2) (sub (Suc b2) (Suc a2)) g recurse;
                          greatest =
                            gcd_spec_greatest (Suc a2) (sub (Suc b2) (Suc a2)) g recurse;
                          branch_spec =
                            MkGcdSpec
                              (Suc a2)
                              (Suc b2)
                              g
                              ga
                              (subst_divides
                                g
                                (add (sub (Suc b2) (Suc a2)) (Suc a2))
                                (Suc b2)
                                ((proof add_cancel for sub) (Suc a2) (Suc b2) order)
                                (divides_add g (sub (Suc b2) (Suc a2)) (Suc a2) gr ga))
                              (λd.
                                λda. λdb. greatest d da (divides_sub d (Suc b2) (Suc a2) db da))
                        in
                          J
                            (λdecision _.
                              GcdSpec
                                (Suc a2)
                                (Suc b2)
                                (match decision {
                                  True ↦ gcd_fuel fuel2 (Suc a2) (sub (Suc b2) (Suc a2));
                                  False ↦ gcd_fuel fuel2 (sub (Suc a2) (Suc b2)) (Suc b2)
                                }))
                            branch_spec
                            (sym Bool (leq_nat (Suc a2) (Suc b2)) True order);
                      BoolIsFalse order ↦
                        let
                          g = gcd_fuel fuel2 (sub (Suc a2) (Suc b2)) (Suc b2);
                          recurse =
                            gcd_fuel_spec
                              fuel2
                              (sub (Suc a2) (Suc b2))
                              (Suc b2)
                              (fuel_bound_sub_left a2 b2 fuel2 order bound);
                          gr = gcd_spec_left (sub (Suc a2) (Suc b2)) (Suc b2) g recurse;
                          gb = gcd_spec_right (sub (Suc a2) (Suc b2)) (Suc b2) g recurse;
                          greatest =
                            gcd_spec_greatest (sub (Suc a2) (Suc b2)) (Suc b2) g recurse;
                          branch_spec =
                            MkGcdSpec
                              (Suc a2)
                              (Suc b2)
                              g
                              (subst_divides
                                g
                                (add (sub (Suc a2) (Suc b2)) (Suc b2))
                                (Suc a2)
                                ((proof add_cancel for sub)
                                  (Suc b2)
                                  (Suc a2)
                                  (leq_not_flip (Suc a2) (Suc b2) order))
                                (divides_add g (sub (Suc a2) (Suc b2)) (Suc b2) gr gb))
                              gb
                              (λd.
                                λda. λdb. greatest d (divides_sub d (Suc a2) (Suc b2) da db) db)
                        in
                          J
                            (λdecision _.
                              GcdSpec
                                (Suc a2)
                                (Suc b2)
                                (match decision {
                                  True ↦ gcd_fuel fuel2 (Suc a2) (sub (Suc b2) (Suc a2));
                                  False ↦ gcd_fuel fuel2 (sub (Suc a2) (Suc b2)) (Suc b2)
                                }))
                            branch_spec
                            (sym Bool (leq_nat (Suc a2) (Suc b2)) False order)
                    }
              }
        }
  }

fn gcd_spec_greatest
      (a : Nat) (b : Nat) (g : Nat) (spec : GcdSpec a b g)
    : (d : Nat) → Divides d a → Divides d b → Divides d g =
  match spec {
    MkGcdSpec left right greatest ↦ greatest
  }

fn gcd_spec_right (a : Nat) (b : Nat) (g : Nat) (spec : GcdSpec a b g) : Divides g b =
  match spec {
    MkGcdSpec left right greatest ↦ right
  }

fn gcd_spec_left (a : Nat) (b : Nat) (g : Nat) (spec : GcdSpec a b g) : Divides g a =
  match spec {
    MkGcdSpec left right greatest ↦ left
  }

pub fn gcd (a : Nat) (b : Nat) : Nat = gcd_fuel (Suc (add a b)) a b

fn gcd_fuel (fuel : Nat) (a : Nat) (b : Nat) : Nat =
  match fuel {
    Zero ↦ Zero;
    Suc fuel2 ↦
      match a {
        Zero ↦ b;
        Suc a2 ↦
          match b {
            Zero ↦ a;
            Suc b2 ↦
              match leq_nat a b {
                True ↦ gcd_fuel fuel2 a (sub b a);
                False ↦ gcd_fuel fuel2 (sub a b) b
              }
          }
      }
  }

theorem fuel_bound_sub_right
      (a : Nat)
      (b : Nat)
      (fuel : Nat)
      (order : Equal Bool (leq_nat (Suc a) (Suc b)) True)
      (bound : Equal Bool (leq_nat (add (Suc a) (Suc b)) (Suc fuel)) True)
    : Equal Bool (leq_nat (add (Suc a) (sub (Suc b) (Suc a))) fuel) True =
  trans
    Bool
    (leq_nat (add (Suc a) (sub (Suc b) (Suc a))) fuel)
    (leq_nat (Suc b) fuel)
    True
    (cong
      Nat
      Bool
      (add (Suc a) (sub (Suc b) (Suc a)))
      (Suc b)
      (λz. leq_nat z fuel)
      (trans
        Nat
        (add (Suc a) (sub (Suc b) (Suc a)))
        (add (sub (Suc b) (Suc a)) (Suc a))
        (Suc b)
        ((proof comm for add) (Suc a) (sub (Suc b) (Suc a)))
        ((proof add_cancel for sub) (Suc a) (Suc b) order)))
    (leq_right_of_positive_sum a (Suc b) fuel bound)

theorem fuel_bound_sub_left
      (a : Nat)
      (b : Nat)
      (fuel : Nat)
      (order : Equal Bool (leq_nat (Suc a) (Suc b)) False)
      (bound : Equal Bool (leq_nat (add (Suc a) (Suc b)) (Suc fuel)) True)
    : Equal Bool (leq_nat (add (sub (Suc a) (Suc b)) (Suc b)) fuel) True =
  trans
    Bool
    (leq_nat (add (sub (Suc a) (Suc b)) (Suc b)) fuel)
    (leq_nat (Suc a) fuel)
    True
    (cong
      Nat
      Bool
      (add (sub (Suc a) (Suc b)) (Suc b))
      (Suc a)
      (λz. leq_nat z fuel)
      ((proof add_cancel for sub) (Suc b) (Suc a) (leq_not_flip (Suc a) (Suc b) order)))
    (leq_left_of_sum (Suc a) b fuel bound)

theorem leq_right_of_positive_sum
      (a : Nat)
      (b : Nat)
      (bound : Nat)
      (h : Equal Bool (leq_nat (add (Suc a) b) (Suc bound)) True)
    : Equal Bool (leq_nat b bound) True =
  leq_left_of_sum
    b
    a
    bound
    (trans
      Bool
      (leq_nat (add b a) bound)
      (leq_nat (add (Suc a) b) (Suc bound))
      True
      (sym
        Bool
        (leq_nat (add (Suc a) b) (Suc bound))
        (leq_nat (add b a) bound)
        (cong
          Nat
          Bool
          (add (Suc a) b)
          (add b (Suc a))
          (λz. leq_nat z (Suc bound))
          ((proof comm for add) (Suc a) b)))
      h)

theorem leq_left_of_sum
      (a : Nat)
    : (b : Nat)
      → (bound : Nat)
      → Equal Bool (leq_nat (add a b) bound) True
      → Equal Bool (leq_nat a bound) True =
  λb.
    match b {
      Zero ↦ λbound. λh. h;
      Suc b2 ↦
        λbound.
          match bound {
            Zero ↦ λh. absurd h;
            Suc bound2 ↦ λh. leq_nat_weaken_right a bound2 (leq_left_of_sum a b2 bound2 h)
          }
    }

theorem leq_not_flip
      (a : Nat)
    : (b : Nat) → Equal Bool (leq_nat a b) False → Equal Bool (leq_nat b a) True =
  match a {
    Zero ↦ λb. λh. absurd (sym Bool True False h);
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. Proved;
          Suc b2 ↦ λh. leq_not_flip a2 b2 h
        }
  }

theorem divides_antisym (x : Nat) : (y : Nat) → Divides x y → Divides y x → Equal Nat x y =
  match x {
    Zero ↦
      λy.
        match y {
          Zero ↦ λxy. λyx. Proved;
          Suc y2 ↦ λxy. λyx. absurd (zero_divides_successor y2 xy)
        };
    Suc x2 ↦
      λy.
        match y {
          Zero ↦ λxy. λyx. absurd (zero_divides_successor x2 yx);
          Suc y2 ↦
            λxy.
              λyx.
                (proof antisym for leq_nat)
                  (Suc x2)
                  (Suc y2)
                  (divides_successor_bound (Suc x2) y2 xy)
                  (divides_successor_bound (Suc y2) x2 yx)
        }
  }

theorem divides_successor_bound
      (d : Nat) (n : Nat) (h : Divides d (Suc n))
    : Equal Bool (leq_nat d (Suc n)) True =
  match h {
    MkDivides q e ↦ multiple_successor_bound d n q e
  }

theorem multiple_successor_bound
      (d : Nat) (n : Nat)
    : (q : Nat) → Equal Nat (Suc n) (mul d q) → Equal Bool (leq_nat d (Suc n)) True =
  λq.
    match q {
      Zero ↦ λe. absurd e;
      Suc q2 ↦
        λe.
          trans
            Bool
            (leq_nat d (Suc n))
            (leq_nat d (mul d (Suc q2)))
            True
            (cong Nat Bool (Suc n) (mul d (Suc q2)) (λz. leq_nat d z) e)
            (leq_nat_add_right_bound (mul d q2) d)
    }

theorem zero_divides_successor (n : Nat) (h : Divides Zero (Suc n)) : Bottom =
  match h {
    MkDivides q e ↦ absurd (trans Nat (Suc n) (mul Zero q) Zero e ((proof zero_l for mul) q))
  }

fn divides_sub
      (d : Nat) (x : Nat) (y : Nat) (dx : Divides d x) (dy : Divides d y)
    : Divides d (sub x y) =
  match dx {
    MkDivides qx ex ↦
      match dy {
        MkDivides qy ey ↦
          MkDivides
            d
            (sub x y)
            (sub qx qy)
            (trans
              Nat
              (sub x y)
              (sub (mul d qx) y)
              (mul d (sub qx qy))
              (cong Nat Nat x (mul d qx) (λz. sub z y) ex)
              (trans
                Nat
                (sub (mul d qx) y)
                (sub (mul d qx) (mul d qy))
                (mul d (sub qx qy))
                (cong Nat Nat y (mul d qy) (λz. sub (mul d qx) z) ey)
                (sym
                  Nat
                  (mul d (sub qx qy))
                  (sub (mul d qx) (mul d qy))
                  (mul_sub_distrib_r d qx qy))))
      }
  }

fn divides_add
      (d : Nat) (x : Nat) (y : Nat) (dx : Divides d x) (dy : Divides d y)
    : Divides d (add x y) =
  match dx {
    MkDivides qx ex ↦
      match dy {
        MkDivides qy ey ↦
          MkDivides
            d
            (add x y)
            (add qx qy)
            (trans
              Nat
              (add x y)
              (add (mul d qx) y)
              (mul d (add qx qy))
              (cong Nat Nat x (mul d qx) (λz. add z y) ex)
              (trans
                Nat
                (add (mul d qx) y)
                (add (mul d qx) (mul d qy))
                (mul d (add qx qy))
                (cong Nat Nat y (mul d qy) (λz. add (mul d qx) z) ey)
                (sym
                  Nat
                  (mul d (add qx qy))
                  (add (mul d qx) (mul d qy))
                  (mul_add_distrib_r d qx qy))))
      }
  }

fn divides_self (d : Nat) : Divides d d =
  match d {
    Zero ↦ MkDivides Zero Zero Zero Proved;
    Suc d2 ↦
      MkDivides
        (Suc d2)
        (Suc d2)
        (Suc Zero)
        (cong
          Nat
          Nat
          d2
          (add Zero d2)
          Suc
          (sym Nat (add Zero d2) d2 ((proof zero_l for add) d2)))
  }

fn divides_zero (d : Nat) : Divides d Zero = MkDivides d Zero Zero Proved

fn subst_divides
      (d : Nat) (x : Nat) (y : Nat) (p : Equal Nat x y) (dx : Divides d x)
    : Divides d y =
  subst Nat x y (λn. Divides d n) p dx

fn bool_view (value : Bool) : BoolView value =
  match value {
    True ↦ BoolIsTrue True Proved;
    False ↦ BoolIsFalse False Proved
  }
```

The shared order laws remain usable at open arguments outside their owner:

```ken example
theorem gcd_example_canonical_successor (n : Nat) : Equal Bool (leq_nat n (Suc n)) True =
  leq_nat_successor_bound n

theorem gcd_example_canonical_weakening
      (a : Nat)
    : (b : Nat) → Equal Bool (leq_nat a b) True → Equal Bool (leq_nat a (Suc b)) True =
  λb. λbound. leq_nat_weaken_right a b bound
```

## Laws and proofs

`gcd_fuel_spec` packages all three obligations in one invariant.  Its
specializations `gcd_divides_left` and `gcd_divides_right` produce the two
quotient witnesses required by the divisibility contract.  Given quotient
witnesses for any common divisor, the headline `divides_gcd` constructs the
witness that the divisor also divides the computed gcd.  These declarations
are `fn` rather than `theorem` because `Divides` deliberately retains its
quotient as proof-relevant data in `Type`.

`gcd::comm` applies the contract with the input witnesses exchanged to show
that each gcd divides the other. Divisibility antisymmetry turns those two
witnesses into equality, so the law does not depend on how the fuel search
computes the gcd.

`gcd::zero_r` takes the same route. `gcd_divides_left` shows that `gcd a Zero`
divides `a`, and `divides_gcd` applied to the witnesses that `a` divides `a`
and `Zero` shows the converse, so antisymmetry gives equality. The left form
`gcd Zero b = b` follows from `gcd::comm` and `gcd::zero_r` by `trans`.

## Trust and derivation

`gcd_fuel` is structural on its explicit fuel. The public fuel is one more
than the sum of the inputs; every positive subtraction step strictly lowers
that sum. `Divides` is witness-bearing data, and the required laws are checked
proof terms. `add`, its algebraic laws, `mul`, and `mul_add_distrib_r` retain
their Arithmetic identities; `leq_nat` comes directly from LawfulClasses;
`sub`, its cancellation and zero-left laws, right weakening, the successor
bound, `leq_nat_add_right_bound`, and multiplication over truncated
subtraction retain their Order identities. The subtraction-distribution
proof is imported rather than repeated privately. Equality transport uses
`cong`, `subst`,
`sym`, and `trans` from their canonical provider. This package introduces no
axiom,
postulate, primitive, foreign declaration, or local replacement for those
providers.
