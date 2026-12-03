# `Ord Nat` — the reader-facing order facade and `Nat` operations

`Nat` is inductive and kernel-proved, so its total order is a real,
zero-`Axiom` dictionary. The canonical relation, laws, and dictionary live with
the `Ord` class in `Core.Classes.LawfulClasses`. This entry re-exports that
surface under the natural-number path and keeps the small `Nat` operations
`min`, `max`, `sub`, `compare`, and strict `lt_nat` beside their readers.

## Contents

1. [Motivation](#1-motivation)
2. [Canonical order facade](#2-canonical-order-facade)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Natural numbers have a structural total order: it is reflexive,
antisymmetric, transitive, and total. The class-owning package defines that
single canonical dictionary for the compiler-floor `Nat` identity. This entry
re-exports the class surface without redeclaration, so generic code sees the
same dictionary through either package path. It also provides the everyday
operations `min`, `max`, `sub`, `compare`, and `lt_nat`.

## 2. Canonical order facade

`Core.Classes.LawfulClasses` is the defined-at home of the canonical `Ord Nat`
component. A facade import binds the names for this package's own definitions;
the matching export republishes the same provider identities to consumers. A
re-export never mints an `Order.leq_nat` alias, and instance carry keeps the
single class-owned dictionary available through this path.

```ken
import Core.Classes.LawfulClasses (Ord, IsTrue, bool_or, leq_nat)

import Core.Logic.Transport (cong, sym, trans)

import Core.Logic.OrdResult (OrdResult, Lt, Eq, Gt, ord_result_flip)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_l)

export Core.Classes.LawfulClasses (Ord, IsTrue, bool_or, leq_nat)
```

`min` and `max` follow `leq_nat`'s recursion directly. Their meet and
join proofs split structural inputs before binding the order premises.
The paired-successor branches reuse those premises at smaller
arguments; a positive bound against `Zero` contradicts its premise.
`sub` is saturating natural-number subtraction; `compare` returns the
three-way result `OrdResult` from `Core.Logic.OrdResult`.
`compare::add_cancel_r` says that adding the same right summand to both
operands leaves this result unchanged. Induction on the summand works
because `add` recurses on the right and comparing two successors reduces
to comparing their predecessors.
Strict `lt_nat` recurses on its right argument so the checked
successor-order bridge has the same reduction order:

```ken
pub fn min (m : Nat) (n : Nat) : Nat =
  match m {
    Zero ↦ Zero;
    Suc m2 ↦
      match n {
        Zero ↦ Zero;
        Suc n2 ↦ Suc (min m2 n2)
      }
  }

pub proof zero_left for min (n : Nat) : Equal Nat (min Zero n) Zero = Proved

pub proof leq_left for min (m : Nat) (n : Nat) : IsTrue (leq_nat (min m n) m) =
  match m {
    Zero ↦ Proved;
    Suc m2 ↦
      match n {
        Zero ↦ Proved;
        Suc n2 ↦ proof leq_left for min m2 n2
      }
  }

pub proof leq_right for min (m : Nat) (n : Nat) : IsTrue (leq_nat (min m n) n) =
  match m {
    Zero ↦ Proved;
    Suc m2 ↦
      match n {
        Zero ↦ Proved;
        Suc n2 ↦ proof leq_right for min m2 n2
      }
  }

pub proof greatest for min
      (k : Nat) (m : Nat) (n : Nat)
    : IsTrue (leq_nat k m) → IsTrue (leq_nat k n) → IsTrue (leq_nat k (min m n)) =
  match k {
    Zero ↦ λhm. λhn. Proved;
    Suc k2 ↦
      match m {
        Zero ↦ λhm. λhn. absurd hm;
        Suc m2 ↦
          match n {
            Zero ↦ λhm. λhn. absurd hn;
            Suc n2 ↦ λhm. λhn. (proof greatest for min) k2 m2 n2 hm hn
          }
      }
  }

pub proof comm for min (m : Nat) (n : Nat) : Equal Nat (min m n) (min n m) =
  match m {
    Zero ↦
      match n {
        Zero ↦ Proved;
        Suc n2 ↦ Proved
      };
    Suc m2 ↦
      match n {
        Zero ↦ Proved;
        Suc n2 ↦ cong Nat Nat (min m2 n2) (min n2 m2) Suc ((proof comm for min) m2 n2)
      }
  }

pub proof assoc for min
      (k : Nat) (m : Nat) (n : Nat)
    : Equal Nat (min (min k m) n) (min k (min m n)) =
  match k {
    Zero ↦ Proved;
    Suc k2 ↦
      match m {
        Zero ↦ Proved;
        Suc m2 ↦
          match n {
            Zero ↦ Proved;
            Suc n2 ↦
              cong
                Nat
                Nat
                (min (min k2 m2) n2)
                (min k2 (min m2 n2))
                Suc
                ((proof assoc for min) k2 m2 n2)
          }
      }
  }

pub proof absorb for min (m : Nat) (n : Nat) : Equal Nat (min m (max m n)) m =
  match m {
    Zero ↦ Proved;
    Suc m2 ↦
      match n {
        Zero ↦ cong Nat Nat (min m2 m2) m2 Suc ((proof idempotent for min) m2);
        Suc n2 ↦ cong Nat Nat (min m2 (max m2 n2)) m2 Suc ((proof absorb for min) m2 n2)
      }
  }

proof idempotent for min (n : Nat) : Equal Nat (min n n) n =
  match n {
    Zero ↦ Proved;
    Suc n2 ↦ cong Nat Nat (min n2 n2) n2 Suc ((proof idempotent for min) n2)
  }

pub proof distrib for min
      (m : Nat) (n : Nat) (k : Nat)
    : Equal Nat (min m (max n k)) (max (min m n) (min m k)) =
  match m {
    Zero ↦ Proved;
    Suc m2 ↦
      match n {
        Zero ↦ Refl;
        Suc n2 ↦
          match k {
            Zero ↦ Refl;
            Suc k2 ↦
              cong
                Nat
                Nat
                (min m2 (max n2 k2))
                (max (min m2 n2) (min m2 k2))
                Suc
                ((proof distrib for min) m2 n2 k2)
          }
      }
  }

pub fn max (m : Nat) (n : Nat) : Nat =
  match m {
    Zero ↦ n;
    Suc m2 ↦
      match n {
        Zero ↦ m;
        Suc n2 ↦ Suc (max m2 n2)
      }
  }

pub proof zero_left for max (n : Nat) : Equal Nat (max Zero n) n = Refl

pub proof left_leq for max (m : Nat) (n : Nat) : IsTrue (leq_nat m (max m n)) =
  match m {
    Zero ↦ Proved;
    Suc m2 ↦
      match n {
        Zero ↦ proof refl for leq_nat (Suc m2);
        Suc n2 ↦ proof left_leq for max m2 n2
      }
  }

pub proof right_leq for max (m : Nat) (n : Nat) : IsTrue (leq_nat n (max m n)) =
  match m {
    Zero ↦ proof refl for leq_nat n;
    Suc m2 ↦
      match n {
        Zero ↦ Proved;
        Suc n2 ↦ proof right_leq for max m2 n2
      }
  }

pub proof least for max
      (k : Nat) (m : Nat) (n : Nat)
    : IsTrue (leq_nat m k) → IsTrue (leq_nat n k) → IsTrue (leq_nat (max m n) k) =
  match m {
    Zero ↦
      match n {
        Zero ↦ λhm. λhn. Proved;
        Suc n2 ↦ λhm. λhn. hn
      };
    Suc m2 ↦
      match n {
        Zero ↦ λhm. λhn. hm;
        Suc n2 ↦
          match k {
            Zero ↦ λhm. λhn. absurd hm;
            Suc k2 ↦ λhm. λhn. (proof least for max) k2 m2 n2 hm hn
          }
      }
  }

pub proof comm for max (m : Nat) (n : Nat) : Equal Nat (max m n) (max n m) =
  match m {
    Zero ↦
      match n {
        Zero ↦ Proved;
        Suc n2 ↦ Refl
      };
    Suc m2 ↦
      match n {
        Zero ↦ Refl;
        Suc n2 ↦ cong Nat Nat (max m2 n2) (max n2 m2) Suc ((proof comm for max) m2 n2)
      }
  }

pub proof assoc for max
      (k : Nat) (m : Nat) (n : Nat)
    : Equal Nat (max (max k m) n) (max k (max m n)) =
  match k {
    Zero ↦ Refl;
    Suc k2 ↦
      match m {
        Zero ↦ Refl;
        Suc m2 ↦
          match n {
            Zero ↦ Refl;
            Suc n2 ↦
              cong
                Nat
                Nat
                (max (max k2 m2) n2)
                (max k2 (max m2 n2))
                Suc
                ((proof assoc for max) k2 m2 n2)
          }
      }
  }

pub proof absorb for max (m : Nat) (n : Nat) : Equal Nat (max m (min m n)) m =
  match m {
    Zero ↦ Proved;
    Suc m2 ↦
      match n {
        Zero ↦ Refl;
        Suc n2 ↦ cong Nat Nat (max m2 (min m2 n2)) m2 Suc ((proof absorb for max) m2 n2)
      }
  }

pub proof distrib for max
      (m : Nat) (n : Nat) (k : Nat)
    : Equal Nat (max m (min n k)) (min (max m n) (max m k)) =
  match m {
    Zero ↦ Refl;
    Suc m2 ↦
      match n {
        Zero ↦
          sym Nat (min (Suc m2) (max (Suc m2) k)) (Suc m2) ((proof absorb for min) (Suc m2) k);
        Suc n2 ↦
          match k {
            Zero ↦
              sym
                Nat
                (Suc (min (max m2 n2) m2))
                (Suc m2)
                (cong
                  Nat
                  Nat
                  (min (max m2 n2) m2)
                  m2
                  Suc
                  (trans
                    Nat
                    (min (max m2 n2) m2)
                    (min m2 (max m2 n2))
                    m2
                    ((proof comm for min) (max m2 n2) m2)
                    ((proof absorb for min) m2 n2)));
            Suc k2 ↦
              cong
                Nat
                Nat
                (max m2 (min n2 k2))
                (min (max m2 n2) (max m2 k2))
                Suc
                ((proof distrib for max) m2 n2 k2)
          }
      }
  }

pub fn sub (a : Nat) (b : Nat) : Nat =
  match b {
    Zero ↦ a;
    Suc n ↦
      match a {
        Zero ↦ Zero;
        Suc m ↦ sub m n
      }
  }

pub proof zero_right for sub (a : Nat) : Equal Nat (sub a Zero) a = Refl

pub proof self_is_zero for sub (n : Nat) : Equal Nat (sub n n) Zero =
  match n {
    Zero ↦ Proved;
    Suc n2 ↦ proof self_is_zero for sub n2
  }

pub proof zero_left for sub (b : Nat) : Equal Nat (sub Zero b) Zero =
  match b {
    Zero ↦ Proved;
    Suc b2 ↦ Proved
  }

pub proof saturates for sub
      (a : Nat)
    : (b : Nat) → IsTrue (leq_nat a b) → Equal Nat (sub a b) Zero =
  match a {
    Zero ↦
      λb.
        match b {
          Zero ↦ λh. Proved;
          Suc b2 ↦ λh. Proved
        };
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. absurd h;
          Suc b2 ↦ λh. proof saturates for sub a2 b2 h
        }
  }

pub proof suc_decreases for sub
      (a : Nat)
    : (b : Nat)
      → IsTrue (leq_nat (Suc b) a)
      → IsTrue (leq_nat (Suc (sub a (Suc b))) (sub a b)) =
  match a {
    Zero ↦ λb. λh. absurd h;
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. proof refl for leq_nat a2;
          Suc b2 ↦ λh. proof suc_decreases for sub a2 b2 h
        }
  }

pub proof add_cancel for sub
      (a : Nat)
    : (b : Nat) → IsTrue (leq_nat a b) → Equal Nat (add (sub b a) a) b =
  match a {
    Zero ↦ λb. λh. Refl;
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. absurd h;
          Suc b2 ↦
            λh. cong Nat Nat (add (sub b2 a2) a2) b2 Suc ((proof add_cancel for sub) a2 b2 h)
        }
  }

pub proof leq_left for sub (a : Nat) : (k : Nat) → IsTrue (leq_nat (sub a k) a) =
  match a {
    Zero ↦
      λk.
        match k {
          Zero ↦ Proved;
          Suc k2 ↦ Proved
        };
    Suc a2 ↦
      λk.
        match k {
          Zero ↦ (proof refl for leq_nat) (Suc a2);
          Suc k2 ↦ leq_nat_weaken_right (sub a2 k2) a2 ((proof leq_left for sub) a2 k2)
        }
  }

pub proof left_mono for sub
      (a : Nat)
    : (b : Nat) → (k : Nat) → IsTrue (leq_nat a b) → IsTrue (leq_nat (sub a k) (sub b k)) =
  match a {
    Zero ↦
      λb.
        λk.
          match k {
            Zero ↦ λh. Proved;
            Suc k2 ↦ λh. Proved
          };
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λk. λh. absurd h;
          Suc b2 ↦
            λk.
              match k {
                Zero ↦ λh. h;
                Suc k2 ↦ λh. (proof left_mono for sub) a2 b2 k2 h
              }
        }
  }

pub proof right_antitone for sub
      (a : Nat)
    : (k : Nat) → (l : Nat) → IsTrue (leq_nat k l) → IsTrue (leq_nat (sub a l) (sub a k)) =
  λk.
    match k {
      Zero ↦ λl. λh. (proof leq_left for sub) a l;
      Suc k2 ↦
        λl.
          match l {
            Zero ↦ λh. absurd h;
            Suc l2 ↦
              match a {
                Zero ↦ λh. Proved;
                Suc a2 ↦ λh. (proof right_antitone for sub) a2 k2 l2 h
              }
          }
    }

pub theorem mul_sub_distrib_r
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Nat (mul a (sub b c)) (sub (mul a b) (mul a c)) =
  match c {
    Zero ↦ Refl;
    Suc c2 ↦
      match b {
        Zero ↦
          sym Nat (sub Zero (mul a (Suc c2))) Zero ((proof zero_left for sub) (mul a (Suc c2)));
        Suc b2 ↦
          trans
            Nat
            (mul a (sub b2 c2))
            (sub (mul a b2) (mul a c2))
            (sub (add (mul a b2) a) (add (mul a c2) a))
            (mul_sub_distrib_r a b2 c2)
            (sym
              Nat
              (sub (add (mul a b2) a) (add (mul a c2) a))
              (sub (mul a b2) (mul a c2))
              (sub_add_same (mul a b2) (mul a c2) a))
      }
  }

pub theorem mul_sub_distrib_l
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Nat (mul (sub a b) c) (sub (mul a c) (mul b c)) =
  trans
    Nat
    (mul (sub a b) c)
    (mul c (sub a b))
    (sub (mul a c) (mul b c))
    ((proof comm for mul) (sub a b) c)
    (trans
      Nat
      (mul c (sub a b))
      (sub (mul c a) (mul c b))
      (sub (mul a c) (mul b c))
      (mul_sub_distrib_r c a b)
      (trans
        Nat
        (sub (mul c a) (mul c b))
        (sub (mul a c) (mul c b))
        (sub (mul a c) (mul b c))
        (cong Nat Nat (mul c a) (mul a c) (λv. sub v (mul c b)) ((proof comm for mul) c a))
        (cong Nat Nat (mul c b) (mul b c) (λv. sub (mul a c) v) ((proof comm for mul) c b))))

theorem sub_add_same
      (x : Nat) (y : Nat) (z : Nat)
    : Equal Nat (sub (add x z) (add y z)) (sub x y) =
  match z {
    Zero ↦ Refl;
    Suc z2 ↦ sub_add_same x y z2
  }

pub fn compare (a : Nat) (b : Nat) : OrdResult =
  match leq_nat a b {
    True ↦
      match leq_nat b a {
        True ↦ Eq;
        False ↦ Lt
      };
    False ↦ Gt
  }

pub fn lt_nat (a : Nat) (b : Nat) : Bool =
  match b {
    Zero ↦ False;
    Suc b2 ↦
      match a {
        Zero ↦ True;
        Suc a2 ↦ lt_nat a2 b2
      }
  }

pub proof swap for compare
      (a : Nat)
    : (b : Nat) → Equal OrdResult (compare b a) (ord_result_flip (compare a b)) =
  match a {
    Zero ↦
      λb.
        match b {
          Zero ↦ Proved;
          Suc b2 ↦ Proved
        };
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ Proved;
          Suc b2 ↦ (proof swap for compare) a2 b2
        }
  }

pub proof self_eq for compare (n : Nat) : Equal OrdResult (compare n n) Eq =
  match n {
    Zero ↦ Proved;
    Suc n2 ↦ proof self_eq for compare n2
  }

pub proof add_cancel_r for compare
      (a : Nat) (b : Nat) (c : Nat)
    : Equal OrdResult (compare (add a c) (add b c)) (compare a b) =
  match c {
    Zero ↦ Refl;
    Suc c2 ↦ proof add_cancel_r for compare a b c2
  }

pub proof mul_cancel_r for compare
      (a : Nat) (b : Nat) (k : Nat)
    : Equal OrdResult (compare (mul a (Suc k)) (mul b (Suc k))) (compare a b) =
  trans
    OrdResult
    (compare_bits
      (leq_nat (mul a (Suc k)) (mul b (Suc k)))
      (leq_nat (mul b (Suc k)) (mul a (Suc k))))
    (compare_bits (leq_nat a b) (leq_nat (mul b (Suc k)) (mul a (Suc k))))
    (compare_bits (leq_nat a b) (leq_nat b a))
    (cong
      Bool
      OrdResult
      (leq_nat (mul a (Suc k)) (mul b (Suc k)))
      (leq_nat a b)
      (λu. compare_bits u (leq_nat (mul b (Suc k)) (mul a (Suc k))))
      (leq_nat_mul_right_equiv a b k))
    (cong
      Bool
      OrdResult
      (leq_nat (mul b (Suc k)) (mul a (Suc k)))
      (leq_nat b a)
      (compare_bits (leq_nat a b))
      (leq_nat_mul_right_equiv b a k))

fn compare_bits (forward : Bool) (backward : Bool) : OrdResult =
  match forward {
    True ↦
      match backward {
        True ↦ Eq;
        False ↦ Lt
      };
    False ↦ Gt
  }

proof from_lt for compare
      (a : Nat) (b : Nat)
    : Equal Bool (lt_nat a b) True → Equal OrdResult (compare a b) Lt =
  match a {
    Zero ↦
      match b {
        Zero ↦ λh. absurd h;
        Suc b2 ↦ λh. Proved
      };
    Suc a2 ↦
      match b {
        Zero ↦ λh. absurd h;
        Suc b2 ↦ λh. (proof from_lt for compare) a2 b2 h
      }
  }

proof flip_lt for compare
      (a : Nat) (b : Nat)
    : Equal OrdResult (compare a b) Lt → Equal OrdResult (compare b a) Gt =
  match a {
    Zero ↦
      match b {
        Zero ↦ λh. absurd h;
        Suc b2 ↦ λh. Proved
      };
    Suc a2 ↦
      match b {
        Zero ↦ λh. absurd h;
        Suc b2 ↦ λh. (proof flip_lt for compare) a2 b2 h
      }
  }

pub proof lt_implies_leq for compare
      (a : Nat)
    : (b : Nat) → Equal OrdResult (compare a b) Lt → IsTrue (leq_nat a b) =
  match a {
    Zero ↦ λb. λh. Proved;
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. absurd h;
          Suc b2 ↦ λh. (proof lt_implies_leq for compare) a2 b2 h
        }
  }

pub proof eq_implies_equal for compare
      (a : Nat)
    : (b : Nat) → Equal OrdResult (compare a b) Eq → Equal Nat a b =
  match a {
    Zero ↦
      λb.
        match b {
          Zero ↦ λh. (proof antisym for leq_nat) Zero Zero Proved Proved;
          Suc b2 ↦ λh. absurd h
        };
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. absurd h;
          Suc b2 ↦
            λh.
              let
                equal_tail = (proof eq_implies_equal for compare) a2 b2 h;
                tail_leq_forward : IsTrue (leq_nat a2 b2) =
                  J (λb' _. IsTrue (leq_nat a2 b')) ((proof refl for leq_nat) a2) equal_tail;
                tail_leq_reverse : IsTrue (leq_nat b2 a2) =
                  J (λb' _. IsTrue (leq_nat b' a2)) ((proof refl for leq_nat) a2) equal_tail
              in
                (proof antisym for leq_nat) (Suc a2) (Suc b2) tail_leq_forward tail_leq_reverse
        }
  }

pub proof gt_implies_reverse_leq for compare
      (a : Nat)
    : (b : Nat) → Equal OrdResult (compare a b) Gt → IsTrue (leq_nat b a) =
  match a {
    Zero ↦
      λb.
        match b {
          Zero ↦ λh. Proved;
          Suc b2 ↦ λh. absurd h
        };
    Suc a2 ↦
      λb.
        match b {
          Zero ↦ λh. Proved;
          Suc b2 ↦ λh. (proof gt_implies_reverse_leq for compare) a2 b2 h
        }
  }

pub proof leq_suc for lt_nat
      (left : Nat) (right : Nat)
    : Equal Bool (lt_nat left right) (leq_nat (Suc left) right) =
  match right {
    Zero ↦ Proved;
    Suc right2 ↦
      match left {
        Zero ↦ Proved;
        Suc left2 ↦ (proof leq_suc for lt_nat) left2 right2
      }
  }

pub proof from_leq_suc for lt_nat
      (a : Nat)
    : (b : Nat) → IsTrue (leq_nat (Suc a) b) → Equal Bool (lt_nat a b) True =
  λb.
    match b {
      Zero ↦ λh. absurd h;
      Suc b2 ↦
        match a {
          Zero ↦ λh. Proved;
          Suc a2 ↦ λh. (proof from_leq_suc for lt_nat) a2 b2 h
        }
    }

pub proof to_leq_suc for lt_nat
      (a : Nat)
    : (b : Nat) → Equal Bool (lt_nat a b) True → IsTrue (leq_nat (Suc a) b) =
  λb.
    match b {
      Zero ↦ λh. absurd h;
      Suc b2 ↦
        match a {
          Zero ↦ λh. Proved;
          Suc a2 ↦ λh. (proof to_leq_suc for lt_nat) a2 b2 h
        }
    }

pub proof false_reverse_leq for lt_nat
      (a : Nat)
    : (b : Nat) → Equal Bool (lt_nat a b) False → IsTrue (leq_nat b a) =
  λb.
    match b {
      Zero ↦ λh. Proved;
      Suc b2 ↦
        match a {
          Zero ↦ λh. absurd h;
          Suc a2 ↦ λh. (proof false_reverse_leq for lt_nat) a2 b2 h
        }
    }

pub proof true_leq for lt_nat
      (m : Nat) (n : Nat)
    : Equal Bool (lt_nat m n) True → IsTrue (leq_nat m n) =
  λh.
    (proof trans for leq_nat)
      m
      (Suc m)
      n
      (leq_nat_successor_bound m)
      ((proof to_leq_suc for lt_nat) m n h)

pub proof leq_not_lt for lt_nat
      (m : Nat)
    : (n : Nat) → IsTrue (leq_nat m n) → Equal Bool (lt_nat n m) False =
  match m {
    Zero ↦ λn. λh. Proved;
    Suc m2 ↦
      λn.
        match n {
          Zero ↦ λh. absurd h;
          Suc n2 ↦ λh. (proof leq_not_lt for lt_nat) m2 n2 h
        }
  }

pub proof self_suc for lt_nat (n : Nat) : Equal Bool (lt_nat n (Suc n)) True =
  match n {
    Zero ↦ Proved;
    Suc n2 ↦ (proof self_suc for lt_nat) n2
  }

pub proof trans for lt_nat
      (left : Nat)
      (middle : Nat)
      (right : Nat)
      (first : Equal Bool (lt_nat left middle) True)
      (second : Equal Bool (lt_nat middle right) True)
    : Equal Bool (lt_nat left right) True =
  let
    left_to_middle : Equal Bool (leq_nat (Suc left) middle) True =
      trans
        Bool
        (leq_nat (Suc left) middle)
        (lt_nat left middle)
        True
        (sym
          Bool
          (lt_nat left middle)
          (leq_nat (Suc left) middle)
          ((proof leq_suc for lt_nat) left middle))
        first;
    middle_to_right : Equal Bool (leq_nat (Suc middle) right) True =
      trans
        Bool
        (leq_nat (Suc middle) right)
        (lt_nat middle right)
        True
        (sym
          Bool
          (lt_nat middle right)
          (leq_nat (Suc middle) right)
          ((proof leq_suc for lt_nat) middle right))
        second;
    left_to_middle_suc : Equal Bool (leq_nat (Suc left) (Suc middle)) True =
      (proof trans for leq_nat)
        (Suc left)
        middle
        (Suc middle)
        left_to_middle
        (leq_nat_successor_bound middle);
    left_to_right : Equal Bool (leq_nat (Suc left) right) True =
      (proof trans for leq_nat) (Suc left) (Suc middle) right left_to_middle_suc middle_to_right
  in
    trans
      Bool
      (lt_nat left right)
      (leq_nat (Suc left) right)
      True
      ((proof leq_suc for lt_nat) left right)
      left_to_right

pub proof shrink_suc for lt_nat
      (fuel : Nat)
    : (x : Nat)
      → (y : Nat)
      → Equal Bool (lt_nat x y) True
      → Equal Bool (lt_nat y (Suc fuel)) True
      → Equal Bool (lt_nat x fuel) True =
  match fuel {
    Zero ↦
      λx.
        λy.
          match y {
            Zero ↦ λsmaller. λbounded. absurd smaller;
            Suc y2 ↦ λsmaller. λbounded. absurd bounded
          };
    Suc fuel2 ↦
      λx.
        λy.
          match y {
            Zero ↦ λsmaller. λbounded. absurd smaller;
            Suc y2 ↦
              match x {
                Zero ↦ λsmaller. λbounded. Proved;
                Suc x2 ↦
                  λsmaller. λbounded. (proof shrink_suc for lt_nat) fuel2 x2 y2 smaller bounded
              }
          }
  }

pub proof zero_right_absurd for lt_nat (n : Nat) : Equal Bool (lt_nat n Zero) True → Bottom =
  λbound. absurd bound

pub proof zero_add_suc for lt_nat
      (n : Nat) (rest : Nat)
    : Equal Bool (lt_nat Zero (add (Suc n) rest)) True =
  match rest {
    Zero ↦ Proved;
    Suc rest2 ↦ Proved
  }

pub proof zero_from_leq_suc for lt_nat
      (witness : Nat)
    : (larger : Nat)
      → IsTrue (leq_nat (Suc witness) larger)
      → Equal Bool (lt_nat Zero larger) True =
  λlarger.
    match larger {
      Zero ↦ λordered. absurd ordered;
      Suc larger2 ↦ λordered. Proved
    }

pub proof zero_add_positive for lt_nat
      (n : Nat) (rest : Nat)
    : Equal Bool (lt_nat Zero n) True → Equal Bool (lt_nat Zero (add n rest)) True =
  match n {
    Zero ↦ λpositive. absurd positive;
    Suc n2 ↦ λpositive. (proof zero_add_suc for lt_nat) n2 rest
  }

pub proof zero_not_empty for lt_nat
      (n : Nat)
    : Equal Bool (lt_nat Zero n) True → Equal Nat n Zero → Bottom =
  λpositive.
    λempty.
      absurd
        (trans
          Bool
          True
          (lt_nat Zero n)
          False
          (sym Bool (lt_nat Zero n) True positive)
          (cong Nat Bool n Zero (lt_nat Zero) empty))

pub proof add_cancel_r for lt_nat
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Bool (lt_nat (add a c) (add b c)) (lt_nat a b) =
  match c {
    Zero ↦ Refl;
    Suc c2 ↦ proof add_cancel_r for lt_nat a b c2
  }
```

Self-comparison reduces structurally to the same comparison on predecessor
arguments. The other two private proofs split both arguments: equal and
reversed zero cases contradict the supplied premise, while paired successors
reuse the premise at smaller arguments.

The attached strict-order laws connect `lt_nat` to `leq_nat`, prove
transitivity and successor bounds, and exclude impossible zero and empty
cases. A true strict comparison entails the non-strict comparison; a
non-strict comparison excludes a strict comparison in reverse. The successor
and right-weakening laws make the elementary steps of the canonical order
available to other packages. Addition recurses on its second argument. Its
first bound carries an induction hypothesis through a successor
using the canonical order's transitivity; the second bound reduces directly to
its induction hypothesis. `leq_nat_add_mono` combines a bound on each summand
using the public `leq_nat_add_right_equiv`, commuting the fixed left summand
for the second step.

```ken
pub theorem leq_nat_successor_bound (n : Nat) : Equal Bool (leq_nat n (Suc n)) True =
  match n {
    Zero ↦ Proved;
    Suc rest ↦ leq_nat_successor_bound rest
  }

pub theorem leq_nat_weaken_right
      (a : Nat)
    : (b : Nat) → Equal Bool (leq_nat a b) True → Equal Bool (leq_nat a (Suc b)) True =
  match a {
    Zero ↦ λb. λbounded. Proved;
    Suc earlier ↦
      λb.
        match b {
          Zero ↦ λbounded. absurd bounded;
          Suc later ↦ λbounded. leq_nat_weaken_right earlier later bounded
        }
  }

pub theorem leq_nat_add_left_bound (a : Nat) (b : Nat) : Equal Bool (leq_nat a (add a b)) True =
  match b {
    Zero ↦ (proof refl for leq_nat) a;
    Suc rest ↦
      (proof trans for leq_nat)
        a
        (add a rest)
        (Suc (add a rest))
        (leq_nat_add_left_bound a rest)
        (leq_nat_successor_bound (add a rest))
  }

pub theorem leq_nat_add_right_bound
      (a : Nat) (b : Nat)
    : Equal Bool (leq_nat b (add a b)) True =
  match b {
    Zero ↦ Proved;
    Suc rest ↦ leq_nat_add_right_bound a rest
  }

pub theorem leq_nat_suc_add_right
      (smaller : Nat) (larger : Nat) (rest : Nat)
    : IsTrue (leq_nat (Suc smaller) larger)
      → IsTrue (leq_nat (Suc (add smaller rest)) (add larger rest)) =
  match rest {
    Zero ↦ λh. h;
    Suc rest2 ↦ λh. leq_nat_suc_add_right smaller larger rest2 h
  }

pub theorem leq_nat_add_mono
      (a : Nat)
      (b : Nat)
      (c : Nat)
      (d : Nat)
      (left : Equal Bool (leq_nat a b) True)
      (right : Equal Bool (leq_nat c d) True)
    : Equal Bool (leq_nat (add a c) (add b d)) True =
  (proof trans for leq_nat)
    (add a c)
    (add b c)
    (add b d)
    (trans
      Bool
      (leq_nat (add a c) (add b c))
      (leq_nat a b)
      True
      (leq_nat_add_right_equiv a b c)
      left)
    (trans
      Bool
      (leq_nat (add b c) (add b d))
      (leq_nat c d)
      True
      (trans
        Bool
        (leq_nat (add b c) (add b d))
        (leq_nat (add c b) (add d b))
        (leq_nat c d)
        (leq_nat_cong_two
          (add b c)
          (add c b)
          (add b d)
          (add d b)
          ((proof comm for add) b c)
          ((proof comm for add) b d))
        (leq_nat_add_right_equiv c d b))
      right)

pub theorem leq_nat_add_right_equiv
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Bool (leq_nat (add a c) (add b c)) (leq_nat a b) =
  match c {
    Zero ↦ Refl;
    Suc rest ↦ leq_nat_add_right_equiv a b rest
  }
```

## 3. Using it

```ken example
proof two_leq_three for leq_nat : IsTrue (leq_nat (Suc (Suc Zero)) (Suc (Suc (Suc Zero)))) =
  Proved

const min_of_two_and_three : Nat = min (Suc (Suc Zero)) (Suc (Suc (Suc Zero)))

const max_of_two_and_three : Nat = max (Suc (Suc Zero)) (Suc (Suc (Suc Zero)))

theorem order_example_zero_lt_one : Equal Bool (lt_nat Zero (Suc Zero)) True =
  (proof self_suc for lt_nat) Zero

theorem order_example_strict_entails_nonstrict
      (m : Nat) (n : Nat)
    : Equal Bool (lt_nat m n) True → IsTrue (leq_nat m n) =
  (proof true_leq for lt_nat) m n

theorem order_example_nonstrict_excludes_reverse
      (m : Nat) (n : Nat)
    : IsTrue (leq_nat m n) → Equal Bool (lt_nat n m) False =
  (proof leq_not_lt for lt_nat) m n

const compare_two_three : OrdResult = compare (Suc (Suc Zero)) (Suc (Suc (Suc Zero)))

const compare_three_three : OrdResult = compare (Suc (Suc (Suc Zero))) (Suc (Suc (Suc Zero)))
```

A consumer asks for `Ord Nat` through an ordinary constraint. Resolution uses
the single dictionary carried by the facade; no generated private global or
Order-local declaration is part of the interface:

```ken example
fn carried_nat_leq (x : Nat) (y : Nat) : Bool where Ord Nat = d.leq x y

const ord_nat_leq : Bool = carried_nat_leq (Suc Zero) (Suc (Suc Zero))
```

The two addition bounds are exported checked facts for generic natural-number
arguments, with no change to the canonical `Ord Nat` dictionary:

```ken example
theorem order_example_left_add_bound
      (a : Nat) (b : Nat)
    : Equal Bool (leq_nat a (add a b)) True =
  leq_nat_add_left_bound a b

theorem order_example_right_add_bound
      (a : Nat) (b : Nat)
    : Equal Bool (leq_nat b (add a b)) True =
  leq_nat_add_right_bound a b

theorem order_example_converse_premise : Equal Bool (leq_nat (Suc Zero) (Suc Zero)) True =
  Proved
```

## 4. Laws & proofs

Positive-factor order transport follows from structural order on `Nat`.
Adding the same summand on the right preserves the Boolean comparison in both
directions. Multiplication by `Suc k` distributes the successor step into a
common right summand; the existing multiplication unit law removes the extra
unit factor. The induction therefore proves an equality of Boolean order
results, which supplies both public implications without an order axiom. The
checked directions form the
[Nat prerequisites for exact rationals](../../../../../spec/50-stdlib/64-rational.md#4-nat-prerequisite-surface).

```ken
pub theorem leq_nat_mul_right_cancel
      (a : Nat)
      (b : Nat)
      (k : Nat)
      (scaled : Equal Bool (leq_nat (mul a (Suc k)) (mul b (Suc k))) True)
    : Equal Bool (leq_nat a b) True =
  trans
    Bool
    (leq_nat a b)
    (leq_nat (mul a (Suc k)) (mul b (Suc k)))
    True
    (sym
      Bool
      (leq_nat (mul a (Suc k)) (mul b (Suc k)))
      (leq_nat a b)
      (leq_nat_mul_right_equiv a b k))
    scaled

pub theorem leq_nat_mul_right_mono
      (a : Nat) (b : Nat) (k : Nat) (ab : Equal Bool (leq_nat a b) True)
    : Equal Bool (leq_nat (mul a (Suc k)) (mul b (Suc k))) True =
  trans
    Bool
    (leq_nat (mul a (Suc k)) (mul b (Suc k)))
    (leq_nat a b)
    True
    (leq_nat_mul_right_equiv a b k)
    ab

theorem leq_nat_mul_right_equiv
      (a : Nat)
    : (b : Nat)
      → (k : Nat)
      → Equal Bool (leq_nat (mul a (Suc k)) (mul b (Suc k))) (leq_nat a b) =
  match a {
    Zero ↦
      λb.
        λk.
          cong
            Nat
            Bool
            (mul Zero (Suc k))
            Zero
            (λx. leq_nat x (mul b (Suc k)))
            ((proof zero_l for mul) (Suc k));
    Suc a2 ↦
      λb.
        match b {
          Zero ↦
            λk.
              cong
                Nat
                Bool
                (mul Zero (Suc k))
                Zero
                (λx. leq_nat (mul (Suc a2) (Suc k)) x)
                ((proof zero_l for mul) (Suc k));
          Suc b2 ↦
            λk.
              trans
                Bool
                (leq_nat (mul (Suc a2) (Suc k)) (mul (Suc b2) (Suc k)))
                (leq_nat (mul a2 (Suc k)) (mul b2 (Suc k)))
                (leq_nat a2 b2)
                (trans
                  Bool
                  (leq_nat (mul (Suc a2) (Suc k)) (mul (Suc b2) (Suc k)))
                  (leq_nat (add (mul a2 (Suc k)) (Suc k)) (add (mul b2 (Suc k)) (Suc k)))
                  (leq_nat (mul a2 (Suc k)) (mul b2 (Suc k)))
                  (leq_nat_cong_two
                    (mul (Suc a2) (Suc k))
                    (add (mul a2 (Suc k)) (Suc k))
                    (mul (Suc b2) (Suc k))
                    (add (mul b2 (Suc k)) (Suc k))
                    (mul_right_suc a2 k)
                    (mul_right_suc b2 k))
                  (leq_nat_add_right_equiv (mul a2 (Suc k)) (mul b2 (Suc k)) (Suc k)))
                (leq_nat_mul_right_equiv a2 b2 k)
        }
  }

theorem mul_right_suc
      (a : Nat) (k : Nat)
    : Equal Nat (mul (Suc a) (Suc k)) (add (mul a (Suc k)) (Suc k)) =
  trans
    Nat
    (mul (Suc a) (Suc k))
    (add (mul a (Suc k)) (mul (Suc Zero) (Suc k)))
    (add (mul a (Suc k)) (Suc k))
    (mul_add_distrib_l a (Suc Zero) (Suc k))
    (cong
      Nat
      Nat
      (mul (Suc Zero) (Suc k))
      (Suc k)
      (λx. add (mul a (Suc k)) x)
      ((proof one_l for mul) (Suc k)))

theorem leq_nat_cong_two
      (a : Nat) (a2 : Nat) (b : Nat) (b2 : Nat) (left : Equal Nat a a2) (right : Equal Nat b b2)
    : Equal Bool (leq_nat a b) (leq_nat a2 b2) =
  trans
    Bool
    (leq_nat a b)
    (leq_nat a2 b)
    (leq_nat a2 b2)
    (cong Nat Bool a a2 (λx. leq_nat x b) left)
    (cong Nat Bool b b2 (leq_nat a2) right)
```

The public successor bound proves `n ≤ Suc n`; right weakening extends any
`a ≤ b` to `a ≤ Suc b`. The public addition bounds connect the canonical order
to the canonical addition operation. For any `a` and `b`, both `a` and `b` are
at most `add a b`; the strict-successor bound preserves `Suc smaller ≤ larger`
under addition on the right. None needs a new order dictionary.

`min`/`max`/`sub` earn their place with three exported computation facts:
`min::zero_left`, `max::zero_left`, and `sub::zero_right`.

`min::zero_left` closes with `Proved`: `min Zero n` reduces to the literal
`Zero`
regardless of `n` (both sides collapse to the same nullary constructor,
`§1` of `catalog/guide/proof-techniques.ken.md`). `max::zero_left` and
`sub::zero_right` close with `Refl`: `max Zero n`'s recursive definition and
`sub`'s own `b = Zero` branch make `n`/`a` (an abstract, stuck variable)
appear literally unchanged on the reduced side without any further
constructor-level reduction — the goal stays `Eq`-shaped, not collapsed to
`Top`.

The subtraction laws use structural induction. `self_is_zero` and
`zero_left` close the two zero endpoints. `saturates` proves that `sub a b`
is `Zero` whenever `a ≤ b`, while `suc_decreases` proves
`Suc (sub a (Suc b)) ≤ sub a b` whenever `Suc b ≤ a`. The cancellation
law proves `add (sub b a) a = b` given `a ≤ b`: the zero case reduces
directly, and the successor case lifts the tail equality under `Suc` with
`cong`.

These conditional subtraction laws carry their Boolean hypotheses as `IsTrue`
propositions, matching this package's order examples and letting downstream
consumers pass canonical `leq_nat` evidence without restating the underlying
Boolean equation.
The four `min`/`max` bounds use the same form. The two public tightness
proofs complete these bounds: any common lower bound lies below `min`, and
`max` lies below every common upper bound. The public `min::comm` and
`max::comm` proofs swap the two Nat operands by structural recursion,
without changing the operations. The public `min::assoc` and `max::assoc`
proofs regroup three operands by structural recursion, reducing Zero
arms with `Proved` for `min` and `Refl` for `max`. The public
`min::absorb` and `max::absorb` proofs show that a nested opposite
extremum restores its left operand without an order hypothesis. The
successor/zero branch of `min::absorb` reuses a private checked
idempotence step; that helper is not another exported law. The public
`min::distrib` and `max::distrib` selectors prove the two mixed extremum
identities by structural recursion; the successor/zero branch of
`max::distrib` also reuses the checked `min::comm` and `min::absorb` proofs.
The private `compare` proofs
establish the missing result directions: self-comparison is `Eq`, a strict
left side gives `Lt`, and `Lt` reverses to `Gt`. The three public `compare`
agreements return the forward order for `Lt`, propositional equality for `Eq`,
and the reverse order for `Gt`. The equality proof recurses through the two
`Nat` arguments, transports reflexivity along the tail equality to recover
both order directions, and applies `leq_nat::antisym` at each step.

The three attached `sub` proofs follow the truncated subtraction recursion:
`sub::leq_left` bounds a difference by its minuend, `sub::left_mono`
preserves order in the minuend, and `sub::right_antitone` reverses order
in the subtrahend. `mul_sub_distrib_r` recurses on that subtrahend,
using the private `sub_add_same` to cancel a common summand in the
successor case. `mul_sub_distrib_l` follows from the right law and the
checked commutativity of multiplication.

`self_is_zero` needs its induction: `sub`'s structural recursion does not reduce
for an abstract `n` matched against itself, so `Refl` alone cannot close the
goal. That is asserted here, not merely asserted about:

```ken reject
-- Fails: `Refl` cannot prove `sub n n = Zero` for abstract `n`, because
-- `sub` does not reduce until induction exposes `n`.
proof self_is_zero_wrong for sub (n : Nat) : Equal Nat (sub n n) Zero = Refl
```

Right weakening cannot be reversed. At `a = Suc Zero`, `b = Zero`, the
converse's premise is true (checked above) but its conclusion is false:

```ken reject
theorem order_reject_weaken_converse
    : Equal Bool (leq_nat (Suc Zero) (Suc Zero)) True
      → Equal Bool (leq_nat (Suc Zero) Zero) True =
  λforward. Proved
```

## 5. Design notes

**The facade preserves one identity.** The canonical relation, attached proofs,
Boolean bridge, and dictionary are declared with the `Ord` class. This package
imports the relation for its own `compare` implementation and re-exports the
same identities for readers. A facade export changes reachability, not
provenance, so it cannot create a second comparator or dictionary.

**Local operations keep computation direct.** `min`, `max`, `sub`,
`compare`, and `lt_nat` remain structural definitions in this package.
Their computation rules stay visible beside their laws: `compare` consumes
the imported canonical `leq_nat`, while strict `lt_nat` recurses on its right
argument and its bridge exposes the canonical successor relation.

## 6. References

- **Wikipedia** — [Total order](https://en.wikipedia.org/wiki/Total_order)
  — general orientation on the reflexive/antisymmetric/transitive/total
  axioms this entry's `Ord Nat` instantiates.
- **Lean 4 core** — `Nat.le` and its `LinearOrder`/`Nat`-specific decidable
  order instances (`Init/Data/Nat/Basic.lean`, part of the Lean 4
  repository, Apache-2.0) — <https://github.com/leanprover/lean4> —
  consulted for the general shape of a structural `Nat` order (no source
  copied, `CLEAN-ROOM.md`).

## 7. Trust & derivation

1. **Public API.** This facade re-exports `Ord`, `IsTrue`, `bool_or`, and
   `leq_nat` with their provider identities. It exports its defined-at `min`,
   `max`, `sub`, `compare`, and `lt_nat` operations; their three zero computation
   facts; fifteen attached `lt_nat` proofs; the successor and right-weakening
   laws; two non-strict addition bounds, `leq_nat_suc_add_right`, two-sided
   `leq_nat_add_mono`, and `leq_nat_add_right_equiv`; the two
   positive-right-multiplication order transports;
   the six `min`/`max` bounds
   and their eight selectors (`comm`, `assoc`, `absorb`, and `distrib` for each);
   the three `compare` agreements; the eight inductive `sub` proofs,
   including `sub::add_cancel`, `sub::leq_left`, `sub::left_mono`, and
   `sub::right_antitone`; `mul_sub_distrib_l` and `mul_sub_distrib_r`;
   and `compare::swap`, `compare::self_eq`, `compare::add_cancel_r`, and
   `compare::mul_cancel_r`. `compare` returns the canonical `Core.Logic.OrdResult` identity.
2. **Source map.**

   | Task | Section |
   |---|---|
   | Find the canonical surface | [Canonical order facade](#2-canonical-order-facade) |
   | Use the carried dictionary | [Using it](#3-using-it) |
   | Check the local computation facts | [Laws & proofs](#4-laws--proofs) |
   | Apply positive-factor order laws | [Laws & proofs](#4-laws--proofs) |
   | Understand facade identity | [Design notes](#5-design-notes) |

3. **Derivation path.** The imported `leq_nat` and carried `Ord Nat` dictionary
   come from `Core.Classes.LawfulClasses`. The facade republishes their existing
   identities. `min`, `max`, `sub`, `compare`, and `lt_nat` are ordinary
   recursive functions; `compare` uses the imported relation, and `lt_nat` is
   linked to its successor relation by a checked attached proof. Both
   positive-scaling order laws use
   the same canonical comparator and the imported checked multiplication
   proofs; they do not introduce another order identity or dictionary.
4. **`trusted_base()` delta.** **Zero.** Re-exporting a checked identity adds no
   declaration or trust. The local operations introduce no `Axiom`, primitive,
   or postulate.
5. **Proof families.** The provider owns the structural `Nat` order proofs. This
   package's checked laws use structural recursion for the strict-order and
   successor/weakening/addition bounds, `min`/`max` bounds and their
   commutativity, associativity, absorption and distribution selectors, and
   subtraction theory, including cancellation and both directions of
   monotonicity. The two multiplication/subtraction distribution laws
   use induction and commutativity. The `compare` agreements use case
   analysis on the canonical relation. The equality arm closes through
   `leq_nat::antisym`. The order-scaling family proves equality of Boolean
   comparisons by induction and transports it in both directions through
   checked `Equal Bool` proofs; its private helpers are not exported.
6. **Consumers.** Generic ordered algorithms can resolve `Ord Nat` through this
   facade; direct callers can selectively import the local arithmetic and
   comparison operations and strict-order proofs, including subtraction's
   checked cancellation and monotonicity laws. Geometry and gcd clients
   reuse these laws and the multiplication/subtraction distribution theorems
   instead of carrying private copies. Natural-point orientation uses
   `compare::add_cancel_r` to cancel the common term in both cross sums
   after a unit translation. Consumers of exact rational values
   can import both positive-scaling order directions without constructing a
   new `Ord Nat`. NatMatrix's Cauchy–Schwarz law imports `leq_nat_add_mono`.
7. **Validation evidence.** Deferred-boundary and compatibility-root identity
   controls check the carried dictionary, canonical relation and bridge
   identities, zero local registration, zero trust delta, examples, and
   rejection fences. The [geometry associativity seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-associativity.md)
   applies both public `min` and `max` associativity selectors to the same
   three natural arguments; its package test root-loads the checked laws.
   The [geometry absorption seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-absorption.md)
   applies both public absorption selectors and independently checks their
   Nat results; its package-owned test root-loads the checked proofs. The
   [geometry distribution seed](../../../../conformance/stdlib/geometry/seed-box-intersect-hull-distributivity.md)
   applies both public distribution selectors; its package-owned test checks
   their generic clients and exact trusted GlobalId inventory. These
   candidate-local checks are not official conformance-runner execution, CI,
   publication, landing or landed trust. These controls are not Strict
   evidence; Strict closure and the identity assertions rerun after
   `LANG-MOD-CANONICAL-PAIR-PACKAGE`.
