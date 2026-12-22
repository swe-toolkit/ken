# Data.Time.CivilDate

Convert whole Unix seconds to proleptic Gregorian UTC and back.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A wall clock supplies an elapsed time, not a calendar date. UTC removes
time-zone rules from that conversion, but month boundaries still need the
Gregorian leap rule. `utc_from_unix` turns a whole Unix second into calendar
and clock fields. It distinguishes a time before year 0000 from a time after
year 9999. `utc_from_fields` checks a civil input before `utc_to_unix` converts
it back. The renderers take only a checked UTC value.

## Definition

### Quotient, remainder, and one-step carry

The binary division proof gives a balance equation and a strict bound on the
remainder. Two such decompositions of the same number are equal: remove one
copy of the divisor when both quotients are positive, and use the remainder
bound when just one is zero. This makes the proofs of day and weekday carry
independent of how binary division computes its result.

```ken
import Capability.Parsing.Numeric (render_decimal)

import Data.Collections.Derived (list_append, nth)

import Core.Classes.LawfulClasses (IsTrue, bool_and, leq_nat)

import Core.Logic.Transport (cong, sym, trans)

import Data.Numeric.Nat.Arithmetic (add, add_cancel_r, mul)

import Data.Numeric.Nat.Order
  (lt_nat, leq_nat_add_left_bound, leq_nat_add_right_bound, leq_nat_mul_right_mono)

import Data.Numeric.Binary
  (BinNat,
    BinZero,
    BinOf,
    BinPos,
    PosOne,
    PosBit,
    bin_add,
    bin_mul,
    bin_divmod,
    bin_of_nat,
    nat_of_bin)

fn quo (parts : (q : BinNat) × BinNat) : BinNat = parts.1

fn rem (parts : (q : BinNat) × BinNat) : BinNat = parts.2

fn division (n : BinNat) (d : BinPos) (qr : (q : BinNat) × BinNat) : Omega =
  (bond : Equal
    Nat
    (nat_of_bin n)
    (add (mul (nat_of_bin (BinOf d)) (nat_of_bin (quo qr))) (nat_of_bin (rem qr))))
    × IsTrue (lt_nat (nat_of_bin (rem qr)) (nat_of_bin (BinOf d)))

proof division_view for bin_divmod (n : BinNat) (d : BinPos) : division n d (bin_divmod n d) =
  let
    qr : (q : BinNat) × BinNat = bin_divmod n d;
    z : Nat = nat_of_bin (rem qr);
    q : Nat = nat_of_bin (quo qr);
    k : Nat = nat_of_bin (BinOf d);
    facts : (bond : Equal Nat (nat_of_bin n) (add (mul q k) z)) × IsTrue (lt_nat z k) =
      (proof value for bin_divmod) n d
  in
    (trans
      Nat
      (nat_of_bin n)
      (add (mul q k) z)
      (add (mul k q) z)
      facts.1
      (cong Nat Nat (mul q k) (mul k q) (λx.add x z) ((proof comm for mul) q k)),
      facts.2)

theorem add_exchange
      (x : Nat) (a : Nat) (b : Nat)
    : Equal Nat (add (add x a) b) (add (add x b) a) =
  trans
    Nat
    (add (add x a) b)
    (add x (add a b))
    (add (add x b) a)
    (sym Nat (add x (add a b)) (add (add x a) b) ((proof assoc for add) x a b))
    (trans
      Nat
      (add x (add a b))
      (add x (add b a))
      (add (add x b) a)
      (cong Nat Nat (add a b) (add b a) (add x) ((proof comm for add) a b))
      ((proof assoc for add) x b a))

theorem residue_lt_block_sum
      (d : Nat) (r : Nat) (x : Nat) (s : Nat) (inside : IsTrue (lt_nat r d))
    : IsTrue (lt_nat r (add (add x d) s)) =
  let
    a : Nat = add (add x d) s;
    b : Nat = add (add d x) s;
    ap : Equal Nat a b =
      cong Nat Nat (add x d) (add d x) (λv. add v s) ((proof comm for add) x d);
    le : IsTrue (leq_nat d b) =
      (proof trans for leq_nat)
        d
        (add d x)
        b
        (leq_nat_add_left_bound d x)
        (leq_nat_add_left_bound (add d x) s);
    between : IsTrue (leq_nat (Suc r) b) =
      (proof trans for leq_nat) (Suc r) d b ((proof to_leq_suc for lt_nat) r d inside) le;
    strict : IsTrue (lt_nat r b) = (proof from_leq_suc for lt_nat) r b between
  in
    trans Bool (lt_nat r a) (lt_nat r b) True (cong Nat Bool a b (lt_nat r) ap) strict

theorem empty_block_conflict
      (d : Nat)
      (r : Nat)
      (p : Nat)
      (s : Nat)
      (inside : IsTrue (lt_nat r d))
      (same : Equal Nat (add Zero r) (add (add (mul d p) d) s))
    : Bottom =
  let
    right : Nat = add (add (mul d p) d) s;
    e : Equal Nat r right =
      trans Nat r (add Zero r) right (sym Nat (add Zero r) r ((proof zero_l for add) r)) same;
    strict : IsTrue (lt_nat r right) = residue_lt_block_sum d r (mul d p) s inside;
    reflexive : IsTrue (leq_nat r r) = (proof refl for leq_nat) r;
    diagonal : IsTrue (lt_nat r r) =
      trans Bool (lt_nat r r) (lt_nat r right) True (cong Nat Bool r right (lt_nat r) e) strict
  in
    absurd
      (trans
        Bool
        False
        (lt_nat r r)
        True
        (sym Bool (lt_nat r r) False ((proof leq_not_lt for lt_nat) r r reflexive))
        diagonal)

theorem unique_pair
      (d : Nat) (q : Nat)
    : (p : Nat)
      → (r : Nat)
      → (s : Nat)
      → IsTrue (lt_nat r d)
      → IsTrue (lt_nat s d)
      → Equal Nat (add (mul d q) r) (add (mul d p) s)
      → ((quotients : Equal Nat q p) × Equal Nat r s) =
  match q {
    Zero ↦
      λp.
        match p {
          Zero ↦
            λr s small_r small_s same.
              (Proved,
                trans
                  Nat
                  r
                  (add Zero r)
                  s
                  (sym Nat (add Zero r) r ((proof zero_l for add) r))
                  (trans Nat (add Zero r) (add Zero s) s same ((proof zero_l for add) s)));
          Suc p0 ↦
            λr s small_r small_s same. absurd (empty_block_conflict d r p0 s small_r same)
        };
    Suc q0 ↦
      λp.
        match p {
          Zero ↦
            λr s small_r small_s same.
              absurd
                (empty_block_conflict
                  d
                  s
                  q0
                  r
                  small_s
                  (sym Nat (add (add (mul d q0) d) r) (add Zero s) same));
          Suc p0 ↦
            λr s small_r small_s same.
              let
                x : Nat = mul d q0;
                y : Nat = mul d p0;
                lhs : Nat = add (add x r) d;
                rhs : Nat = add (add y s) d;
                eq_outer : Equal Nat lhs rhs =
                  trans
                    Nat
                    lhs
                    (add (add x d) r)
                    rhs
                    (add_exchange x r d)
                    (trans
                      Nat
                      (add (add x d) r)
                      (add (add y d) s)
                      rhs
                      same
                      (add_exchange y d s));
                eq_inner : Equal Nat (add x r) (add y s) =
                  add_cancel_r (add x r) (add y s) d eq_outer;
                prior : (quotients : Equal Nat q0 p0) × Equal Nat r s =
                  unique_pair d q0 p0 r s small_r small_s eq_inner
              in
                (cong Nat Nat q0 p0 Suc prior.1, prior.2)
        }
  }

const one_bin : BinNat = BinOf PosOne

fn bin_next (x : BinNat) : BinNat = bin_add x one_bin

theorem bin_next_value (x : BinNat) : Equal Nat (nat_of_bin (bin_next x)) (Suc (nat_of_bin x)) =
  (proof value for bin_add) x one_bin

theorem bin_from_value
      (x : BinNat) (y : BinNat) (e : Equal Nat (nat_of_bin x) (nat_of_bin y))
    : Equal BinNat x y =
  trans
    BinNat
    x
    (bin_of_nat (nat_of_bin x))
    y
    (sym BinNat (bin_of_nat (nat_of_bin x)) x ((proof value for nat_of_bin) x))
    (trans
      BinNat
      (bin_of_nat (nat_of_bin x))
      (bin_of_nat (nat_of_bin y))
      y
      (cong Nat BinNat (nat_of_bin x) (nat_of_bin y) bin_of_nat e)
      ((proof value for nat_of_bin) y))

fn day_parts (q : BinNat) (r : BinNat) : (quot : BinNat) × BinNat = (q, r)

theorem division_certifies
      (n : BinNat)
      (d : BinPos)
      (q : BinNat)
      (r : BinNat)
      (bounds : division n d (day_parts q r))
    : (quotient : Equal BinNat (quo (bin_divmod n d)) q)
      × Equal BinNat (rem (bin_divmod n d)) r =
  let
    observed : (x : BinNat) × BinNat = bin_divmod n d;
    n0 : Nat = nat_of_bin n;
    d0 : Nat = nat_of_bin (BinOf d);
    u : BinNat = quo observed;
    v : BinNat = rem observed;
    actual : division n d observed = (proof division_view for bin_divmod) n d;
    l : Nat = add (mul d0 (nat_of_bin u)) (nat_of_bin v);
    k : Nat = add (mul d0 (nat_of_bin q)) (nat_of_bin r);
    unique : (qq : Equal Nat (nat_of_bin u) (nat_of_bin q))
      × Equal Nat (nat_of_bin v) (nat_of_bin r) =
      unique_pair
        d0
        (nat_of_bin u)
        (nat_of_bin q)
        (nat_of_bin v)
        (nat_of_bin r)
        actual.2
        bounds.2
        (trans Nat l n0 k (sym Nat n0 l actual.1) bounds.1)
  in
    (bin_from_value u q unique.1, bin_from_value v r unique.2)

fn inside_parts (parts : (q : BinNat) × BinNat) : (q : BinNat) × BinNat =
  day_parts (quo parts) (bin_next (rem parts))

fn carried_parts (parts : (q : BinNat) × BinNat) : (q : BinNat) × BinNat =
  day_parts (bin_next (quo parts)) BinZero

theorem stay_spec
      (n : BinNat)
      (d : BinPos)
      (parts : (q : BinNat) × BinNat)
      (prior : division n d parts)
      (still : IsTrue (lt_nat (Suc (nat_of_bin (rem parts))) (nat_of_bin (BinOf d))))
    : division (bin_next n) d (inside_parts parts) =
  let
    n0 : Nat = nat_of_bin n;
    next : Nat = nat_of_bin (bin_next n);
    r : Nat = nat_of_bin (rem parts);
    r2 : Nat = nat_of_bin (bin_next (rem parts));
    blocks : Nat = mul (nat_of_bin (BinOf d)) (nat_of_bin (quo parts));
    residual : Equal Nat r2 (Suc r) = bin_next_value (rem parts);
    size : Nat = nat_of_bin (BinOf d)
  in
    (trans
      Nat
      next
      (Suc n0)
      (add blocks r2)
      (bin_next_value n)
      (trans
        Nat
        (Suc n0)
        (add blocks (Suc r))
        (add blocks r2)
        (cong Nat Nat n0 (add blocks r) Suc prior.1)
        (cong Nat Nat (Suc r) r2 (add blocks) (sym Nat r2 (Suc r) residual))),
      trans
        Bool
        (lt_nat r2 size)
        (lt_nat (Suc r) size)
        True
        (cong Nat Bool r2 (Suc r) (λv.lt_nat v size) residual)
        still)

theorem right_at_width
      (r : Nat)
      (d : Nat)
      (was : IsTrue (lt_nat r d))
      (fills : Equal Bool (lt_nat (Suc r) d) False)
    : Equal Nat (Suc r) d =
  (proof antisym for leq_nat)
    (Suc r)
    d
    ((proof to_leq_suc for lt_nat) r d was)
    ((proof false_reverse_leq for lt_nat) (Suc r) d fills)

theorem carry_spec
      (n : BinNat)
      (d : BinPos)
      (parts : (q : BinNat) × BinNat)
      (prior : division n d parts)
      (fills : Equal Bool (lt_nat (Suc (nat_of_bin (rem parts))) (nat_of_bin (BinOf d))) False)
      (positive : IsTrue (lt_nat Zero (nat_of_bin (BinOf d))))
    : division (bin_next n) d (carried_parts parts) =
  let
    n0 : Nat = nat_of_bin n;
    next : Nat = nat_of_bin (bin_next n);
    q : Nat = nat_of_bin (quo parts);
    q2 : Nat = nat_of_bin (bin_next (quo parts));
    r : Nat = nat_of_bin (rem parts);
    size : Nat = nat_of_bin (BinOf d);
    blocks : Nat = mul size q;
    step : Equal Nat (Suc n0) (add blocks (Suc r)) = cong Nat Nat n0 (add blocks r) Suc prior.1;
    reaches_end : Equal Nat (Suc r) size = right_at_width r size prior.2 fills;
    advances_q : Equal Nat q2 (Suc q) = bin_next_value (quo parts)
  in
    (trans
      Nat
      next
      (Suc n0)
      (mul size q2)
      (bin_next_value n)
      (trans
        Nat
        (Suc n0)
        (add blocks (Suc r))
        (mul size q2)
        step
        (trans
          Nat
          (add blocks (Suc r))
          (mul size (Suc q))
          (mul size q2)
          (cong Nat Nat (Suc r) size (add blocks) reaches_end)
          (cong Nat Nat (Suc q) q2 (mul size) (sym Nat q2 (Suc q) advances_q)))),
      positive)
```

### Locating a day within ordered months

A cut returns either a day offset within a month or the residual after that
month. A scan combines cuts to select a month and offset. Ranking sums the
preceding month lengths, without consulting the scan. Successor increments
the offset, or goes to the first day of the next month; it never calls the
scan, rank, or conversion.

```ken
data Cut = Here Nat | After Nat

fn advance_here (c : Cut) : Cut =
  match c {
    Here r ↦ Here (Suc r);
    After r ↦ After r
  }

fn cut (width : Nat) : Nat → Cut =
  match width {
    Zero ↦ After;
    Suc tail ↦
      λn.
        match n {
          Zero ↦ Here Zero;
          Suc n0 ↦ advance_here (cut tail n0)
        }
  }

fn cut_meaning (width : Nat) (n : Nat) (part : Cut) : Omega =
  match part {
    Here r ↦ (in_range : IsTrue (lt_nat r width)) × Equal Nat n r;
    After r ↦ Equal Nat n (add r width)
  }

theorem cut_advance
      (width : Nat) (n : Nat) (part : Cut)
    : cut_meaning width n part → cut_meaning (Suc width) (Suc n) (advance_here part) =
  match part {
    Here r ↦ λfacts. (facts.1, cong Nat Nat n r Suc facts.2);
    After r ↦ λeq. cong Nat Nat n (add r width) Suc eq
  }

theorem cut_value (width : Nat) : (n : Nat) → cut_meaning width n (cut width n) =
  match width {
    Zero ↦ λn. Refl;
    Suc w0 ↦
      λn.
        match n {
          Zero ↦ (Proved, Proved);
          Suc n0 ↦ cut_advance w0 n0 (cut w0 n0) (cut_value w0 n0)
        }
  }

theorem cut_here
      (width : Nat)
    : (n : Nat) → IsTrue (lt_nat n width) → Equal Cut (cut width n) (Here n) =
  match width {
    Zero ↦ λn small. absurd ((proof zero_right_absurd for lt_nat) n small);
    Suc w0 ↦
      λn.
        match n {
          Zero ↦ λsmall. Proved;
          Suc n0 ↦
            λsmall. cong Cut Cut (cut w0 n0) (Here n0) advance_here (cut_here w0 n0 small)
        }
  }

theorem cut_after (width : Nat) (r : Nat) : Equal Cut (cut width (add r width)) (After r) =
  match width {
    Zero ↦ Refl;
    Suc w0 ↦ cong Cut Cut (cut w0 (add r w0)) (After r) advance_here (cut_after w0 r)
  }

data Position = At Nat Nat | Past Nat

fn following_span (found : Position) : Position =
  match found {
    At j k ↦ At (Suc j) k;
    Past k ↦ Past k
  }

fn locate (widths : List Nat) (n : Nat) : Position =
  match widths {
    Nil ↦ Past n;
    Cons w ws ↦ locate_cut ws (cut w n)
  }

fn locate_cut (ws : List Nat) (part : Cut) : Position =
  match part {
    Here r ↦ At Zero r;
    After r ↦ following_span (locate ws r)
  }

fn burden (widths : List Nat) : Nat =
  match widths {
    Nil ↦ Zero;
    Cons w ws ↦ add (burden ws) w
  }

fn width_at (widths : List Nat) (i : Nat) : Nat =
  match widths {
    Nil ↦ Zero;
    Cons w ws ↦
      match i {
        Zero ↦ w;
        Suc j ↦ width_at ws j
      }
  }

fn span_rank (widths : List Nat) (i : Nat) (j : Nat) : Nat =
  match widths {
    Nil ↦ j;
    Cons w ws ↦
      match i {
        Zero ↦ j;
        Suc tail ↦ add (span_rank ws tail j) w
      }
  }

fn locate_meaning (widths : List Nat) (n : Nat) (pos : Position) : Omega =
  match pos {
    At i j ↦
      (in_range : IsTrue (lt_nat j (width_at widths i))) × Equal Nat n (span_rank widths i j);
    Past r ↦ Equal Nat n (add r (burden widths))
  }

theorem rank_past
      (r : Nat) (w : Nat) (z : Nat)
    : Equal Nat (add (add r z) w) (add r (add z w)) =
  sym Nat (add r (add z w)) (add (add r z) w) ((proof assoc for add) r z w)

theorem skip_span
      (w : Nat)
      (ws : List Nat)
      (n : Nat)
      (r : Nat)
      (pos : Position)
      (eq : Equal Nat n (add r w))
    : locate_meaning ws r pos → locate_meaning (Cons Nat w ws) n (following_span pos) =
  match pos {
    At i j ↦
      λprior.
        (prior.1,
          trans
            Nat
            n
            (add r w)
            (add (span_rank ws i j) w)
            eq
            (cong Nat Nat r (span_rank ws i j) (λx.add x w) prior.2));
    Past k ↦
      λprior.
        trans
          Nat
          n
          (add r w)
          (add k (add (burden ws) w))
          eq
          (trans
            Nat
            (add r w)
            (add (add k (burden ws)) w)
            (add k (add (burden ws) w))
            (cong Nat Nat r (add k (burden ws)) (λx. add x w) prior)
            (rank_past k w (burden ws)))
  }

theorem locate_value (widths : List Nat) (n : Nat) : locate_meaning widths n (locate widths n) =
  match widths {
    Nil ↦ Refl;
    Cons w ws ↦ locate_cut_value w ws n (cut w n) (cut_value w n)
  }

theorem locate_cut_value
      (w : Nat) (ws : List Nat) (n : Nat) (part : Cut)
    : cut_meaning w n part → locate_meaning (Cons Nat w ws) n (locate_cut ws part) =
  match part {
    Here r ↦ λfacts. facts;
    After r ↦ λeq. skip_span w ws n r (locate ws r) eq (locate_value ws r)
  }

fn first_span (widths : List Nat) : Position =
  match widths {
    Nil ↦ Past Zero;
    Cons w ws ↦ first_span_head w ws
  }

fn first_span_head (w : Nat) (ws : List Nat) : Position =
  match w {
    Zero ↦ following_span (first_span ws);
    Suc size ↦ At Zero Zero
  }

fn within_successor (ws : List Nat) (j : Nat) (fits : Bool) : Position =
  match fits {
    True ↦ At Zero j;
    False ↦ following_span (first_span ws)
  }

fn span_successor (widths : List Nat) (i : Nat) (j : Nat) : Position =
  match widths {
    Nil ↦ Past (Suc j);
    Cons w ws ↦
      match i {
        Zero ↦ within_successor ws (Suc j) (lt_nat (Suc j) w);
        Suc i0 ↦ following_span (span_successor ws i0 j)
      }
  }

fn position_successor (widths : List Nat) (pos : Position) : Position =
  match pos {
    At i j ↦ span_successor widths i j;
    Past n ↦ Past (Suc n)
  }

theorem locate_first
      (widths : List Nat)
    : Equal Position (locate widths Zero) (first_span widths) =
  match widths {
    Nil ↦ Proved;
    Cons w ws ↦ locate_first_head ws w
  }

theorem locate_first_head
      (ws : List Nat) (w : Nat)
    : Equal Position (locate_cut ws (cut w Zero)) (first_span_head w ws) =
  match w {
    Zero ↦
      cong Position Position (locate ws Zero) (first_span ws) following_span (locate_first ws);
    Suc w0 ↦ Refl
  }

theorem bump_in_span
      (w : Nat) (j : Nat) (ws : List Nat) (choice : Bool)
    : Equal Bool (lt_nat (Suc j) w) choice
      → IsTrue (lt_nat j w)
      → Equal Position (locate_cut ws (cut w (Suc j))) (within_successor ws (Suc j) choice) =
  match choice {
    True ↦
      λfits was_in.
        cong
          Cut
          Position
          (cut w (Suc j))
          (Here (Suc j))
          (locate_cut ws)
          (cut_here w (Suc j) fits);
    False ↦
      λfits was_in.
        let
          next : Nat = Suc j;
          end_lower : IsTrue (leq_nat next w) = (proof to_leq_suc for lt_nat) j w was_in;
          end_upper : IsTrue (leq_nat w next) =
            (proof false_reverse_leq for lt_nat) next w fits;
          at_end : Equal Nat next w = (proof antisym for leq_nat) next w end_lower end_upper;
          from_zero : Equal Nat next (add Zero w) =
            trans
              Nat
              next
              w
              (add Zero w)
              at_end
              (sym Nat (add Zero w) w ((proof zero_l for add) w));
          drops : Equal Cut (cut w next) (After Zero) =
            trans
              Cut
              (cut w next)
              (cut w (add Zero w))
              (After Zero)
              (cong Nat Cut next (add Zero w) (cut w) from_zero)
              (cut_after w Zero)
        in
          trans
            Position
            (locate_cut ws (cut w next))
            (following_span (locate ws Zero))
            (following_span (first_span ws))
            (cong Cut Position (cut w next) (After Zero) (locate_cut ws) drops)
            (cong
              Position
              Position
              (locate ws Zero)
              (first_span ws)
              following_span
              (locate_first ws))
  }

theorem next_inside
      (w : Nat) (ws : List Nat) (n : Nat) (j : Nat) (facts : cut_meaning w n (Here j))
    : Equal Position (locate (Cons Nat w ws) (Suc n)) (span_successor (Cons Nat w ws) Zero j) =
  trans
    Position
    (locate_cut ws (cut w (Suc n)))
    (locate_cut ws (cut w (Suc j)))
    (within_successor ws (Suc j) (lt_nat (Suc j) w))
    (cong Nat Position n j (λv. locate_cut ws (cut w (Suc v))) facts.2)
    (bump_in_span w j ws (lt_nat (Suc j) w) Refl facts.1)

theorem next_over
      (w : Nat)
      (ws : List Nat)
      (n : Nat)
      (j : Nat)
      (prior : Position)
      (meaning : cut_meaning w n (After j))
      (step : Equal Position (locate ws (Suc j)) (position_successor ws prior))
    : Equal Position
        (locate (Cons Nat w ws) (Suc n))
        (following_span (position_successor ws prior)) =
  let
    at_next : Equal Nat (Suc n) (add (Suc j) w) =
      trans
        Nat
        (Suc n)
        (Suc (add j w))
        (add (Suc j) w)
        (cong Nat Nat n (add j w) Suc meaning)
        (sym Nat (add (Suc j) w) (Suc (add j w)) ((proof suc_l for add) j w));
    after_w : Equal Cut (cut w (Suc n)) (After (Suc j)) =
      trans
        Cut
        (cut w (Suc n))
        (cut w (add (Suc j) w))
        (After (Suc j))
        (cong Nat Cut (Suc n) (add (Suc j) w) (cut w) at_next)
        (cut_after w (Suc j))
  in
    trans
      Position
      (locate_cut ws (cut w (Suc n)))
      (following_span (locate ws (Suc j)))
      (following_span (position_successor ws prior))
      (cong Cut Position (cut w (Suc n)) (After (Suc j)) (locate_cut ws) after_w)
      (cong
        Position
        Position
        (locate ws (Suc j))
        (position_successor ws prior)
        following_span
        step)

theorem following_successor
      (w : Nat) (ws : List Nat) (pos : Position)
    : Equal Position
        (following_span (position_successor ws pos))
        (position_successor (Cons Nat w ws) (following_span pos)) =
  match pos {
    At i j ↦ Refl;
    Past n ↦ Refl
  }

theorem locate_step
      (widths : List Nat) (n : Nat)
    : Equal Position (locate widths (Suc n)) (position_successor widths (locate widths n)) =
  match widths {
    Nil ↦ Refl;
    Cons w ws ↦ locate_cut_step w ws n (cut w n) (cut_value w n)
  }

theorem locate_cut_step
      (w : Nat) (ws : List Nat) (n : Nat) (part : Cut)
    : cut_meaning w n part
      → Equal Position
        (locate (Cons Nat w ws) (Suc n))
        (position_successor (Cons Nat w ws) (locate_cut ws part)) =
  match part {
    Here j ↦ λfacts. next_inside w ws n j facts;
    After j ↦
      λfacts.
        trans
          Position
          (locate (Cons Nat w ws) (Suc n))
          (following_span (position_successor ws (locate ws j)))
          (position_successor (Cons Nat w ws) (following_span (locate ws j)))
          (next_over w ws n j (locate ws j) facts (locate_step ws j))
          (following_successor w ws (locate ws j))
  }
```

### Splitting the calendar at 400-year boundaries

The ordinal divides into a Gregorian era and its residual day. The local
successor is lifted to that representation: when the last month ends, it
advances the era and starts the new era on its first day. The proofs apply to
any positive period whose size equals the sum of its month widths.

```ken
data CivilDay = EraDay BinNat Position

fn day_at (ws : List Nat) (parts : (q : BinNat) × BinNat) : CivilDay =
  EraDay (quo parts) (locate ws (nat_of_bin (rem parts)))

fn calendar_read (ws : List Nat) (width : BinPos) (n : BinNat) : CivilDay =
  day_at ws (bin_divmod n width)

fn prefix_rank (ws : List Nat) (p : Position) : Nat =
  match p {
    At i j ↦ span_rank ws i j;
    Past r ↦ add r (burden ws)
  }

fn calendar_rank (ws : List Nat) (width : BinPos) (date : CivilDay) : Nat =
  match date {
    EraDay era pos ↦ add (mul (nat_of_bin (BinOf width)) (nat_of_bin era)) (prefix_rank ws pos)
  }

theorem found_rank
      (ws : List Nat) (r : Nat) (p : Position)
    : locate_meaning ws r p → Equal Nat r (prefix_rank ws p) =
  match p {
    At i j ↦ λfacts. facts.2;
    Past over ↦ λfacts. facts
  }

theorem calendar_inverse
      (ws : List Nat) (d : BinPos) (n : BinNat)
    : Equal Nat (calendar_rank ws d (calendar_read ws d n)) (nat_of_bin n) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod n d;
    r : Nat = nat_of_bin (rem parts);
    p : Position = locate ws r;
    start : Nat = mul (nat_of_bin (BinOf d)) (nat_of_bin (quo parts));
    facts : division n d parts = (proof division_view for bin_divmod) n d
  in
    sym
      Nat
      (nat_of_bin n)
      (add start (prefix_rank ws p))
      (trans
        Nat
        (nat_of_bin n)
        (add start r)
        (add start (prefix_rank ws p))
        facts.1
        (cong Nat Nat r (prefix_rank ws p) (add start) (found_rank ws r p (locate_value ws r))))

fn carry_date (ws : List Nat) (era : BinNat) (p : Position) : CivilDay =
  match p {
    At i j ↦ EraDay era (At i j);
    Past over ↦ EraDay (bin_next era) (first_span ws)
  }

fn successor_date (ws : List Nat) (date : CivilDay) : CivilDay =
  match date {
    EraDay era p ↦ carry_date ws era (position_successor ws p)
  }

theorem past_not_inside
      (ws : List Nat)
      (r : Nat)
      (over : Nat)
      (size : Equal Nat r (add over (burden ws)))
      (inside : IsTrue (lt_nat r (burden ws)))
    : Bottom =
  let
    d : Nat = burden ws;
    end : Nat = add over d;
    lower : IsTrue (leq_nat d r) =
      trans
        Bool
        (leq_nat d r)
        (leq_nat d end)
        True
        (cong Nat Bool r end (leq_nat d) size)
        (leq_nat_add_right_bound over d);
    no : Equal Bool (lt_nat r d) False = (proof leq_not_lt for lt_nat) d r lower
  in
    absurd (trans Bool False (lt_nat r d) True (sym Bool (lt_nat r d) False no) inside)

theorem carry_inside
      (ws : List Nat)
      (era : BinNat)
      (r : Nat)
      (p : Position)
      (inside : IsTrue (lt_nat r (burden ws)))
    : locate_meaning ws r p → Equal CivilDay (carry_date ws era p) (EraDay era p) =
  match p {
    At i j ↦ λfacts. Refl;
    Past over ↦ λfacts. absurd (past_not_inside ws r over facts inside)
  }

theorem locate_end
      (ws : List Nat) (r : Nat)
    : Equal Position (locate ws (add r (burden ws))) (Past r) =
  match ws {
    Nil ↦ Refl;
    Cons w rest ↦
      let
        z : Nat = add r (burden rest);
        full : Nat = add r (add (burden rest) w);
        shape : Equal Nat full (add z w) = (proof assoc for add) r (burden rest) w
      in
        trans
          Position
          (locate_cut rest (cut w full))
          (following_span (locate rest z))
          (Past r)
          (trans
            Position
            (locate_cut rest (cut w full))
            (locate_cut rest (cut w (add z w)))
            (following_span (locate rest z))
            (cong Nat Position full (add z w) (λv. locate_cut rest (cut w v)) shape)
            (cong Cut Position (cut w (add z w)) (After z) (locate_cut rest) (cut_after w z)))
          (cong Position Position (locate rest z) (Past r) following_span (locate_end rest r))
  }

theorem exhausted
      (ws : List Nat) (n : Nat) (at_end : Equal Nat n (burden ws))
    : Equal Position (locate ws n) (Past Zero) =
  let
    d : Nat = burden ws;
    eq : Equal Nat n (add Zero d) =
      trans Nat n d (add Zero d) at_end (sym Nat (add Zero d) d ((proof zero_l for add) d))
  in
    trans
      Position
      (locate ws n)
      (locate ws (add Zero d))
      (Past Zero)
      (cong Nat Position n (add Zero d) (locate ws) eq)
      (locate_end ws Zero)

fn show_day (ws : List Nat) (era : BinNat) (r : Nat) : CivilDay = EraDay era (locate ws r)

theorem look_equal
      (ws : List Nat)
      (p : (q : BinNat) × BinNat)
      (q0 : BinNat)
      (r : BinNat)
      (eqs : (q_eq : Equal BinNat (quo p) q0) × Equal BinNat (rem p) r)
    : Equal CivilDay (day_at ws p) (show_day ws q0 (nat_of_bin r)) =
  let
    c : BinNat = quo p;
    x : BinNat = rem p
  in
    trans
      CivilDay
      (show_day ws c (nat_of_bin x))
      (show_day ws q0 (nat_of_bin x))
      (show_day ws q0 (nat_of_bin r))
      (cong BinNat CivilDay c q0 (λt. show_day ws t (nat_of_bin x)) eqs.1)
      (cong BinNat CivilDay x r (λt. show_day ws q0 (nat_of_bin t)) eqs.2)

theorem successor_locate
      (ws : List Nat) (era : BinNat) (r : Nat)
    : Equal CivilDay
        (carry_date ws era (locate ws (Suc r)))
        (successor_date ws (show_day ws era r)) =
  cong
    Position
    CivilDay
    (locate ws (Suc r))
    (position_successor ws (locate ws r))
    (carry_date ws era)
    (locate_step ws r)

theorem same_era
      (ws : List Nat)
      (era : BinNat)
      (rem0 : BinNat)
      (fits : IsTrue (lt_nat (Suc (nat_of_bin rem0)) (burden ws)))
    : Equal CivilDay
        (show_day ws era (nat_of_bin (bin_next rem0)))
        (successor_date ws (show_day ws era (nat_of_bin rem0))) =
  let
    r : Nat = nat_of_bin rem0;
    r2 : Nat = nat_of_bin (bin_next rem0);
    p : Position = locate ws (Suc r);
    prefix : CivilDay = show_day ws era (Suc r);
    lifted : CivilDay = carry_date ws era p
  in
    trans
      CivilDay
      (show_day ws era r2)
      prefix
      (successor_date ws (show_day ws era r))
      (cong Nat CivilDay r2 (Suc r) (show_day ws era) (bin_next_value rem0))
      (trans
        CivilDay
        prefix
        lifted
        (successor_date ws (show_day ws era r))
        (sym
          CivilDay
          lifted
          prefix
          (carry_inside ws era (Suc r) p fits (locate_value ws (Suc r))))
        (successor_locate ws era r))

theorem entered_era
      (ws : List Nat) (era : BinNat) (r : Nat) (ends : Equal Nat (Suc r) (burden ws))
    : Equal CivilDay (show_day ws (bin_next era) Zero) (successor_date ws (show_day ws era r)) =
  let
    a : CivilDay = show_day ws (bin_next era) Zero;
    b : CivilDay = EraDay (bin_next era) (first_span ws);
    c : CivilDay = carry_date ws era (locate ws (Suc r));
    e : Equal Position (locate ws (Suc r)) (Past Zero) = exhausted ws (Suc r) ends
  in
    trans
      CivilDay
      a
      b
      (successor_date ws (show_day ws era r))
      (cong
        Position
        CivilDay
        (locate ws Zero)
        (first_span ws)
        (EraDay (bin_next era))
        (locate_first ws))
      (trans
        CivilDay
        b
        c
        (successor_date ws (show_day ws era r))
        (sym
          CivilDay
          c
          b
          (cong Position CivilDay (locate ws (Suc r)) (Past Zero) (carry_date ws era) e))
        (successor_locate ws era r))

theorem calendar_step_case
      (ws : List Nat)
      (d : BinPos)
      (n : BinNat)
      (layout_ok : Equal Nat (nat_of_bin (BinOf d)) (burden ws))
      (positive : IsTrue (lt_nat Zero (nat_of_bin (BinOf d))))
      (fits : Bool)
    : Equal Bool (lt_nat (Suc (nat_of_bin (rem (bin_divmod n d)))) (nat_of_bin (BinOf d))) fits
      → Equal CivilDay
        (calendar_read ws d (bin_next n))
        (successor_date ws (calendar_read ws d n)) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod n d;
    next : BinNat = bin_next n;
    observed : (q : BinNat) × BinNat = bin_divmod next d;
    era : BinNat = quo parts;
    offset : BinNat = rem parts;
    r : Nat = nat_of_bin offset;
    size : Nat = nat_of_bin (BinOf d);
    prior : division n d parts = (proof division_view for bin_divmod) n d;
    goal : CivilDay = successor_date ws (show_day ws era r)
  in
    match fits {
      True ↦
        λfits_width.
          let
            smaller : IsTrue (lt_nat (Suc r) (burden ws)) =
              trans
                Bool
                (lt_nat (Suc r) (burden ws))
                (lt_nat (Suc r) size)
                True
                (cong
                  Nat
                  Bool
                  (burden ws)
                  size
                  (lt_nat (Suc r))
                  (sym Nat size (burden ws) layout_ok))
                fits_width;
            spec : division next d (inside_parts parts) = stay_spec n d parts prior fits_width
          in
            trans
              CivilDay
              (day_at ws observed)
              (show_day ws era (nat_of_bin (bin_next offset)))
              goal
              (look_equal
                ws
                observed
                era
                (bin_next offset)
                (division_certifies next d era (bin_next offset) spec))
              (same_era ws era offset smaller);
      False ↦
        λfills_width.
          let
            ended : Equal Nat (Suc r) (burden ws) =
              trans
                Nat
                (Suc r)
                size
                (burden ws)
                (right_at_width r size prior.2 fills_width)
                layout_ok;
            spec : division next d (carried_parts parts) =
              carry_spec n d parts prior fills_width positive
          in
            trans
              CivilDay
              (day_at ws observed)
              (show_day ws (bin_next era) Zero)
              goal
              (look_equal
                ws
                observed
                (bin_next era)
                BinZero
                (division_certifies next d (bin_next era) BinZero spec))
              (entered_era ws era r ended)
    }

theorem calendar_step
      (ws : List Nat)
      (d : BinPos)
      (n : BinNat)
      (layout_ok : Equal Nat (nat_of_bin (BinOf d)) (burden ws))
      (positive : IsTrue (lt_nat Zero (nat_of_bin (BinOf d))))
    : Equal CivilDay
        (calendar_read ws d (bin_next n))
        (successor_date ws (calendar_read ws d n)) =
  calendar_step_case
    ws
    d
    n
    layout_ok
    positive
    (lt_nat (Suc (nat_of_bin (rem (bin_divmod n d)))) (nat_of_bin (BinOf d)))
    Refl
```

### The Gregorian month sequence

Month lengths and the leap rule determine the layout: a four-year group
begins with a leap year unless it opens a century that is not the start of an
era. A century has this first group and 24 ordinary four-year groups. An era
has one century starting with a leap year, then three without. Repetition
computes the size by binary multiplication, not by counting unary days.

```ken
data CalendarLayout =
  MonthDays BinPos
  | CalendarJoin CalendarLayout CalendarLayout
  | CalendarRepeat Nat CalendarLayout

fn repeat_widths (n : Nat) (ws : List Nat) : List Nat =
  match n {
    Zero ↦ Nil Nat;
    Suc k ↦ list_append Nat ws (repeat_widths k ws)
  }

fn list_widths (layout : CalendarLayout) : List Nat =
  match layout {
    MonthDays d ↦ Cons Nat (nat_of_bin (BinOf d)) (Nil Nat);
    CalendarJoin left right ↦ list_append Nat (list_widths left) (list_widths right);
    CalendarRepeat n block ↦ repeat_widths n (list_widths block)
  }

fn layout_days (layout : CalendarLayout) : BinNat =
  match layout {
    MonthDays d ↦ BinOf d;
    CalendarJoin left right ↦ bin_add (layout_days right) (layout_days left);
    CalendarRepeat n block ↦ bin_mul (layout_days block) (bin_of_nat n)
  }

theorem burden_append
      (left : List Nat) (right : List Nat)
    : Equal Nat (burden (list_append Nat left right)) (add (burden right) (burden left)) =
  match left {
    Nil ↦ Refl;
    Cons w ws ↦
      let
        l : Nat = burden ws;
        r : Nat = burden right;
        whole : Nat = burden (list_append Nat ws right)
      in
        trans
          Nat
          (add whole w)
          (add (add r l) w)
          (add r (add l w))
          (cong Nat Nat whole (add r l) (λv. add v w) (burden_append ws right))
          (sym Nat (add r (add l w)) (add (add r l) w) ((proof assoc for add) r l w))
  }

theorem burden_repeat
      (n : Nat) (ws : List Nat)
    : Equal Nat (burden (repeat_widths n ws)) (mul (burden ws) n) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      let
        u : Nat = burden ws;
        prior : List Nat = repeat_widths k ws
      in
        trans
          Nat
          (burden (list_append Nat ws prior))
          (add (burden prior) u)
          (add (mul u k) u)
          (burden_append ws prior)
          (cong Nat Nat (burden prior) (mul u k) (λv. add v u) (burden_repeat k ws))
  }

theorem layout_days_value
      (layout : CalendarLayout)
    : Equal Nat (nat_of_bin (layout_days layout)) (burden (list_widths layout)) =
  match layout {
    MonthDays p ↦
      sym
        Nat
        (add Zero (nat_of_bin (BinOf p)))
        (nat_of_bin (BinOf p))
        ((proof zero_l for add) (nat_of_bin (BinOf p)));
    CalendarJoin left right ↦
      join_days_value left right (layout_days_value left) (layout_days_value right);
    CalendarRepeat n block ↦ repeat_days_value n block (layout_days_value block)
  }

theorem join_days_value
      (left : CalendarLayout)
      (right : CalendarLayout)
      (eq_l : Equal Nat (nat_of_bin (layout_days left)) (burden (list_widths left)))
      (eq_r : Equal Nat (nat_of_bin (layout_days right)) (burden (list_widths right)))
    : Equal Nat
        (nat_of_bin (bin_add (layout_days right) (layout_days left)))
        (burden (list_append Nat (list_widths left) (list_widths right))) =
  let
    l : Nat = nat_of_bin (layout_days left);
    r : Nat = nat_of_bin (layout_days right);
    l1 : Nat = burden (list_widths left);
    r1 : Nat = burden (list_widths right);
    exact : Nat = burden (list_append Nat (list_widths left) (list_widths right));
    sums : Equal Nat (add r l) (add r1 l1) =
      trans
        Nat
        (add r l)
        (add r1 l)
        (add r1 l1)
        (cong Nat Nat r r1 (λv. add v l) eq_r)
        (cong Nat Nat l l1 (add r1) eq_l)
  in
    trans
      Nat
      (nat_of_bin (bin_add (layout_days right) (layout_days left)))
      (add r l)
      exact
      ((proof value for bin_add) (layout_days right) (layout_days left))
      (trans
        Nat
        (add r l)
        (add r1 l1)
        exact
        sums
        (sym Nat exact (add r1 l1) (burden_append (list_widths left) (list_widths right))))

theorem repeat_days_value
      (n : Nat)
      (block : CalendarLayout)
      (eq_block : Equal Nat (nat_of_bin (layout_days block)) (burden (list_widths block)))
    : Equal Nat
        (nat_of_bin (bin_mul (layout_days block) (bin_of_nat n)))
        (burden (repeat_widths n (list_widths block))) =
  let
    b : Nat = nat_of_bin (layout_days block);
    c : Nat = nat_of_bin (bin_of_nat n);
    d : Nat = burden (list_widths block);
    exact : Nat = burden (repeat_widths n (list_widths block));
    equal : Equal Nat (mul b c) (mul d n) =
      trans
        Nat
        (mul b c)
        (mul b n)
        (mul d n)
        (cong Nat Nat c n (mul b) ((proof value for bin_of_nat) n))
        (cong Nat Nat b d (λv. mul v n) eq_block)
  in
    trans
      Nat
      (nat_of_bin (bin_mul (layout_days block) (bin_of_nat n)))
      (mul b c)
      exact
      ((proof value for bin_mul) (layout_days block) (bin_of_nat n))
      (trans
        Nat
        (mul b c)
        (mul d n)
        exact
        equal
        (sym Nat exact (mul d n) (burden_repeat n (list_widths block))))

const m28 : BinPos = (PosBit False (PosBit False (PosBit True (PosBit True PosOne))))

const m29 : BinPos = (PosBit True (PosBit False (PosBit True (PosBit True PosOne))))

const m30 : BinPos = (PosBit False (PosBit True (PosBit True (PosBit True PosOne))))

const m31 : BinPos = (PosBit True (PosBit True (PosBit True (PosBit True PosOne))))

const months_in_year : BinPos = (PosBit False (PosBit False (PosBit True PosOne)))

const three : Nat = nat_of_bin (BinOf (PosBit True PosOne))

const twenty_four : Nat =
  nat_of_bin (BinOf (PosBit False (PosBit False (PosBit False (PosBit True PosOne)))))

fn after_january (leap : Bool) : CalendarLayout =
  let feb : BinPos =
    match leap {
      True ↦ m29;
      False ↦ m28
    }
  in
    CalendarJoin (MonthDays feb)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (CalendarJoin (MonthDays m31)
    (CalendarJoin (MonthDays m30)
    (MonthDays m31))))))))))

fn year_layout (leap : Bool) : CalendarLayout =
  CalendarJoin (MonthDays m31) (after_january leap)

fn four_year_layout (lead_leap : Bool) : CalendarLayout =
  CalendarJoin (year_layout lead_leap) (CalendarRepeat three (year_layout False))

fn century_layout (lead_leap : Bool) : CalendarLayout =
  CalendarJoin (four_year_layout lead_leap) (CalendarRepeat twenty_four (four_year_layout True))

const after_first_january : CalendarLayout =
  CalendarJoin (after_january True)
  (CalendarJoin (CalendarRepeat three (year_layout False))
  (CalendarJoin (CalendarRepeat twenty_four (four_year_layout True))
  (CalendarRepeat three (century_layout False))))

const era_layout : CalendarLayout = CalendarJoin (MonthDays m31) after_first_january

const era_widths : List Nat = list_widths era_layout

fn as_positive (b : BinNat) : BinPos =
  match b {
    BinZero ↦ PosOne;
    BinOf p ↦ p
  }

fn total_positive (other : BinNat) (first : BinPos) : BinPos =
  as_positive (bin_add other (BinOf first))

theorem width_identity
      (other : BinNat) (first : BinPos)
    : Equal BinNat (BinOf (total_positive other first)) (bin_add other (BinOf first)) =
  match other {
    BinZero ↦ Refl;
    BinOf x ↦ Refl
  }

const cycle_days : BinPos = total_positive (layout_days after_first_january) m31

theorem rooted_cycle_size
      (rest : CalendarLayout) (head : BinPos)
    : Equal Nat
        (nat_of_bin (BinOf (total_positive (layout_days rest) head)))
        (burden (list_widths (CalendarJoin (MonthDays head) rest))) =
  let
    width : BinNat = BinOf (total_positive (layout_days rest) head);
    raw : BinNat = layout_days (CalendarJoin (MonthDays head) rest)
  in
    trans
      Nat
      (nat_of_bin width)
      (nat_of_bin raw)
      (burden (list_widths (CalendarJoin (MonthDays head) rest)))
      (cong BinNat Nat width raw nat_of_bin (width_identity (layout_days rest) head))
      (layout_days_value (CalendarJoin (MonthDays head) rest))

theorem rooted_cycle_nonempty
      (rest : CalendarLayout)
      (head : BinPos)
      (start : IsTrue (lt_nat Zero (nat_of_bin (BinOf head))))
    : IsTrue (lt_nat Zero (nat_of_bin (BinOf (total_positive (layout_days rest) head)))) =
  let
    a : BinNat = layout_days rest;
    b : BinNat = BinOf head;
    exact : BinNat = BinOf (total_positive a head);
    x : Nat = nat_of_bin a;
    y : Nat = nat_of_bin b;
    s : Nat = nat_of_bin exact;
    v : Nat = add x y;
    size : Equal Nat s v =
      trans
        Nat
        s
        (nat_of_bin (bin_add a b))
        v
        (cong BinNat Nat exact (bin_add a b) nat_of_bin (width_identity a head))
        ((proof value for bin_add) a b);
    less : IsTrue (lt_nat Zero v) =
      (proof from_leq_suc for lt_nat)
        Zero
        v
        ((proof trans for leq_nat)
          (Suc Zero)
          y
          v
          ((proof to_leq_suc for lt_nat) Zero y start)
          (leq_nat_add_right_bound x y))
  in
    trans Bool (lt_nat Zero s) (lt_nat Zero v) True (cong Nat Bool s v (lt_nat Zero) size) less

pub data UtcRangeError = BeforeCivilRange | AfterCivilRange

export BeforeCivilRange, AfterCivilRange

export CivilDay

pub fn date_of_day (n : BinNat) : CivilDay = calendar_read era_widths cycle_days n

fn day_number (date : CivilDay) : Nat = calendar_rank era_widths cycle_days date

pub fn civil_day_next (date : CivilDay) : CivilDay = successor_date era_widths date

theorem civil_day_inverse (n : BinNat) : Equal Nat (day_number (date_of_day n)) (nat_of_bin n) =
  calendar_inverse era_widths cycle_days n

pub theorem civil_day_step
      (n : BinNat)
    : Equal CivilDay (date_of_day (bin_add n (BinOf PosOne))) (civil_day_next (date_of_day n)) =
  calendar_step
    era_widths
    cycle_days
    n
    (rooted_cycle_size after_first_january m31)
    (rooted_cycle_nonempty after_first_january m31 Proved)
```

### Ranking and validity

The public inverse sums in binary. Its meaning is the same as the structural
rank used in the proofs. Validity rules out the scan's exhausted case for a
binary division remainder within its period.

```ken
fn span_rank_binary (ws : List Nat) (i : Nat) (j : Nat) : BinNat =
  match ws {
    Nil ↦ bin_of_nat j;
    Cons w rest ↦
      match i {
        Zero ↦ bin_of_nat j;
        Suc k ↦ bin_add (span_rank_binary rest k j) (bin_of_nat w)
      }
  }

theorem add_values
      (a : BinNat)
      (b : BinNat)
      (x : Nat)
      (y : Nat)
      (ex : Equal Nat (nat_of_bin a) x)
      (ey : Equal Nat (nat_of_bin b) y)
    : Equal Nat (nat_of_bin (bin_add a b)) (add x y) =
  let
    u : Nat = nat_of_bin a;
    v : Nat = nat_of_bin b
  in
    trans
      Nat
      (nat_of_bin (bin_add a b))
      (add u v)
      (add x y)
      ((proof value for bin_add) a b)
      (trans
        Nat
        (add u v)
        (add x v)
        (add x y)
        (cong Nat Nat u x (λa0. add a0 v) ex)
        (cong Nat Nat v y (add x) ey))

theorem span_rank_value
      (ws : List Nat)
    : (i : Nat)
      → (j : Nat)
      → Equal Nat (nat_of_bin (span_rank_binary ws i j)) (span_rank ws i j) =
  match ws {
    Nil ↦ λi j. (proof value for bin_of_nat) j;
    Cons w rest ↦
      λi.
        match i {
          Zero ↦ λj. (proof value for bin_of_nat) j;
          Suc k ↦
            λj.
              add_values
                (span_rank_binary rest k j)
                (bin_of_nat w)
                (span_rank rest k j)
                w
                (span_rank_value rest k j)
                ((proof value for bin_of_nat) w)
        }
  }

fn local_binary (ws : List Nat) (pos : Position) : BinNat =
  match pos {
    At i j ↦ span_rank_binary ws i j;
    Past over ↦ bin_of_nat (add over (burden ws))
  }

theorem local_binary_value
      (ws : List Nat) (pos : Position)
    : Equal Nat (nat_of_bin (local_binary ws pos)) (prefix_rank ws pos) =
  match pos {
    At i j ↦ span_rank_value ws i j;
    Past over ↦ (proof value for bin_of_nat) (add over (burden ws))
  }

fn rank_binary (ws : List Nat) (width : BinPos) (date : CivilDay) : BinNat =
  match date {
    EraDay era pos ↦ bin_add (bin_mul (BinOf width) era) (local_binary ws pos)
  }

theorem rank_binary_value
      (ws : List Nat) (width : BinPos) (date : CivilDay)
    : Equal Nat (nat_of_bin (rank_binary ws width date)) (calendar_rank ws width date) =
  match date {
    EraDay era pos ↦
      add_values
        (bin_mul (BinOf width) era)
        (local_binary ws pos)
        (mul (nat_of_bin (BinOf width)) (nat_of_bin era))
        (prefix_rank ws pos)
        ((proof value for bin_mul) (BinOf width) era)
        (local_binary_value ws pos)
  }

pub fn civil_day_number (date : CivilDay) : BinNat = rank_binary era_widths cycle_days date

pub theorem civil_day_rank (n : BinNat) : Equal BinNat (civil_day_number (date_of_day n)) n =
  let
    date : CivilDay = date_of_day n;
    ordinal : BinNat = civil_day_number date
  in
    bin_from_value
      ordinal
      n
      (trans
        Nat
        (nat_of_bin ordinal)
        (day_number date)
        (nat_of_bin n)
        (rank_binary_value era_widths cycle_days date)
        (civil_day_inverse n))

fn valid_position (ws : List Nat) (p : Position) : Bool =
  match p {
    At i j ↦ lt_nat j (width_at ws i);
    Past over ↦ False
  }

theorem position_valid
      (ws : List Nat) (off : Nat) (p : Position) (inside : IsTrue (lt_nat off (burden ws)))
    : locate_meaning ws off p → IsTrue (valid_position ws p) =
  match p {
    At i j ↦ λfacts. facts.1;
    Past over ↦ λfacts. absurd (past_not_inside ws off over facts inside)
  }

fn date_valid_in (ws : List Nat) (date : CivilDay) : Bool =
  match date {
    EraDay era pos ↦ valid_position ws pos
  }

theorem date_validity
      (ws : List Nat)
      (d : BinPos)
      (n : BinNat)
      (layout_ok : Equal Nat (nat_of_bin (BinOf d)) (burden ws))
    : IsTrue (date_valid_in ws (calendar_read ws d n)) =
  let
    parts : (q : BinNat) × BinNat = bin_divmod n d;
    r : Nat = nat_of_bin (rem parts);
    pos : Position = locate ws r;
    facts : division n d parts = (proof division_view for bin_divmod) n d;
    d0 : Nat = nat_of_bin (BinOf d);
    d1 : Nat = burden ws;
    under : IsTrue (lt_nat r d1) =
      trans
        Bool
        (lt_nat r d1)
        (lt_nat r d0)
        True
        (cong Nat Bool d1 d0 (lt_nat r) (sym Nat d0 d1 layout_ok))
        facts.2
  in
    position_valid ws r pos under (locate_value ws r)

pub fn civil_day_valid (date : CivilDay) : Bool = date_valid_in era_widths date

pub theorem civil_date_valid (n : BinNat) : IsTrue (civil_day_valid (date_of_day n)) =
  date_validity era_widths cycle_days n (rooted_cycle_size after_first_january m31)
```

### Weekdays and clock fields

Ordinal day zero was a Saturday. Weekdays cycle through the remainder modulo
seven. The clock splits a within-day offset into full hours, then full
minutes and seconds. Its bounds and recomposition use the same binary
division facts as the date.

```ken
pub data Weekday = Saturday | Sunday | Monday | Tuesday | Wednesday | Thursday | Friday

export Saturday, Sunday, Monday, Tuesday, Wednesday, Thursday, Friday

pub fn weekday_next (w : Weekday) : Weekday =
  match w {
    Saturday ↦ Sunday;
    Sunday ↦ Monday;
    Monday ↦ Tuesday;
    Tuesday ↦ Wednesday;
    Wednesday ↦ Thursday;
    Thursday ↦ Friday;
    Friday ↦ Saturday
  }

fn week_turn (days : Nat) : Weekday =
  match days {
    Zero ↦ Saturday;
    Suc prior ↦ weekday_next (week_turn prior)
  }

const seven_days : BinPos = PosBit True (PosBit True PosOne)

pub fn weekday_of_day (n : BinNat) : Weekday =
  week_turn (nat_of_bin (rem (bin_divmod n seven_days)))

theorem weekday_stay
      (n : BinNat)
      (fits : IsTrue
        (lt_nat
          (Suc (nat_of_bin (rem (bin_divmod n seven_days))))
          (nat_of_bin (BinOf seven_days))))
    : Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  let
    part : (q : BinNat) × BinNat = bin_divmod n seven_days;
    prior : division n seven_days part = (proof division_view for bin_divmod) n seven_days;
    now : BinNat = bin_next n;
    q : BinNat = quo part;
    r : BinNat = rem part;
    actual : BinNat = rem (bin_divmod now seven_days);
    correct : division now seven_days (inside_parts part) =
      stay_spec n seven_days part prior fits;
    equal : (qq : Equal BinNat (quo (bin_divmod now seven_days)) q)
      × Equal BinNat actual (bin_next r) =
      division_certifies now seven_days q (bin_next r) correct
  in
    trans
      Weekday
      (week_turn (nat_of_bin actual))
      (week_turn (nat_of_bin (bin_next r)))
      (week_turn (Suc (nat_of_bin r)))
      (cong BinNat Weekday actual (bin_next r) (λx. week_turn (nat_of_bin x)) equal.2)
      (cong
        Nat
        Weekday
        (nat_of_bin (bin_next r))
        (Suc (nat_of_bin r))
        week_turn
        (bin_next_value r))

theorem week_cycle : Equal Weekday (week_turn (nat_of_bin (BinOf seven_days))) Saturday = Proved

theorem weekday_carry
      (n : BinNat)
      (fills : Equal
        Bool
        (lt_nat
          (Suc (nat_of_bin (rem (bin_divmod n seven_days))))
          (nat_of_bin (BinOf seven_days)))
        False)
    : Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  let
    part : (q : BinNat) × BinNat = bin_divmod n seven_days;
    prior : division n seven_days part = (proof division_view for bin_divmod) n seven_days;
    now : BinNat = bin_next n;
    q : BinNat = bin_next (quo part);
    r : Nat = nat_of_bin (rem part);
    actual : BinNat = rem (bin_divmod now seven_days);
    d : Nat = nat_of_bin (BinOf seven_days);
    end : Equal Nat (Suc r) d = right_at_width r d prior.2 fills;
    correct : division now seven_days (carried_parts part) =
      carry_spec n seven_days part prior fills Proved;
    equal : (qq : Equal BinNat (quo (bin_divmod now seven_days)) q)
      × Equal BinNat actual BinZero =
      division_certifies now seven_days q BinZero correct
  in
    trans
      Weekday
      (week_turn (nat_of_bin actual))
      Saturday
      (week_turn (Suc r))
      (cong BinNat Weekday actual BinZero (λx. week_turn (nat_of_bin x)) equal.2)
      (sym
        Weekday
        (week_turn (Suc r))
        Saturday
        (trans
          Weekday
          (week_turn (Suc r))
          (week_turn d)
          Saturday
          (cong Nat Weekday (Suc r) d week_turn end)
          week_cycle))

theorem weekday_step_case
      (n : BinNat) (fits : Bool)
    : Equal Bool
        (lt_nat
          (Suc (nat_of_bin (rem (bin_divmod n seven_days))))
          (nat_of_bin (BinOf seven_days)))
        fits
      → Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  match fits {
    True ↦ weekday_stay n;
    False ↦ weekday_carry n
  }

pub theorem civil_weekday_step
      (n : BinNat)
    : Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n)) =
  weekday_step_case
    n
    (lt_nat (Suc (nat_of_bin (rem (bin_divmod n seven_days)))) (nat_of_bin (BinOf seven_days)))
    Refl

const seconds_per_day : BinPos =
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit True
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit False
  (PosBit True
  (PosBit False
  PosOne))))))))))))))))

const seconds_per_hour : BinPos =
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit False
  (PosBit True
  (PosBit True
  PosOne)))))))))))

const seconds_per_minute : BinPos =
  (PosBit False (PosBit False (PosBit True (PosBit True (PosBit True PosOne)))))

const hours_per_day : BinPos = PosBit False (PosBit False (PosBit False (PosBit True PosOne)))

data CivilClock = ClockFields BinNat BinNat BinNat

export CivilClock

fn clock_from_parts (h : BinNat) (ms : (q : BinNat) × BinNat) : CivilClock =
  ClockFields h (quo ms) (rem ms)

fn clock_from_hours (hm : (q : BinNat) × BinNat) : CivilClock =
  clock_from_parts (quo hm) (bin_divmod (rem hm) seconds_per_minute)

pub fn clock_of_second_of_day (n : BinNat) : CivilClock =
  clock_from_hours (bin_divmod n seconds_per_hour)

pub fn civil_hour (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ h
  }

pub fn civil_minute (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ m
  }

pub fn civil_second (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ s
  }

fn join_parts (d : BinPos) (q : BinNat) (r : BinNat) : BinNat = bin_add (bin_mul (BinOf d) q) r

pub fn second_of_day (clock : CivilClock) : BinNat =
  match clock {
    ClockFields h m s ↦ join_parts seconds_per_hour h (join_parts seconds_per_minute m s)
  }

theorem join_matches_division
      (n : BinNat) (d : BinPos) (parts : (q : BinNat) × BinNat) (spec : division n d parts)
    : Equal BinNat (join_parts d (quo parts) (rem parts)) n =
  let
    r : BinNat = rem parts;
    q : BinNat = quo parts;
    left : BinNat = join_parts d q r;
    product : BinNat = bin_mul (BinOf d) q;
    size : Nat = mul (nat_of_bin (BinOf d)) (nat_of_bin q);
    n0 : Nat = nat_of_bin n;
    means : Equal Nat (nat_of_bin left) (add size (nat_of_bin r)) =
      add_values product r size (nat_of_bin r) ((proof value for bin_mul) (BinOf d) q) Refl
  in
    bin_from_value
      left
      n
      (trans
        Nat
        (nat_of_bin left)
        (add size (nat_of_bin r))
        n0
        means
        (sym Nat n0 (add size (nat_of_bin r)) spec.1))

pub theorem civil_clock_recompose
      (seconds : BinNat)
    : Equal BinNat (second_of_day (clock_of_second_of_day seconds)) seconds =
  let
    hm : (q : BinNat) × BinNat = bin_divmod seconds seconds_per_hour;
    h : BinNat = quo hm;
    remainder : BinNat = rem hm;
    ms : (q : BinNat) × BinNat = bin_divmod remainder seconds_per_minute;
    rest : BinNat = join_parts seconds_per_minute (quo ms) (rem ms);
    min_spec : division remainder seconds_per_minute ms =
      (proof division_view for bin_divmod) remainder seconds_per_minute;
    hour_spec : division seconds seconds_per_hour hm =
      (proof division_view for bin_divmod) seconds seconds_per_hour
  in
    trans
      BinNat
      (join_parts seconds_per_hour h rest)
      (join_parts seconds_per_hour h remainder)
      seconds
      (cong
        BinNat
        BinNat
        rest
        remainder
        (join_parts seconds_per_hour h)
        (join_matches_division remainder seconds_per_minute ms min_spec))
      (join_matches_division seconds seconds_per_hour hm hour_spec)

fn bin_small (x : BinNat) (width : BinPos) : Bool =
  lt_nat (nat_of_bin x) (nat_of_bin (BinOf width))

pub fn clock_second_in_range (seconds : BinNat) : Bool = bin_small seconds seconds_per_day

pub fn civil_clock_valid (clock : CivilClock) : Bool =
  match clock {
    ClockFields h m s ↦
      bool_and
        (bin_small h hours_per_day)
        (bool_and (bin_small m seconds_per_minute) (bin_small s seconds_per_minute))
  }

theorem under_product
      (n : Nat)
      (base : Nat)
      (q : Nat)
      (r : Nat)
      (cap : Nat)
      (k : Nat)
      (eq : Equal Nat n (add (mul (Suc k) q) r))
      (cap_shape : Equal Nat base (mul (Suc k) cap))
      (fits : IsTrue (lt_nat n base))
      (test : Bool)
    : Equal Bool (lt_nat q cap) test → IsTrue (lt_nat q cap) =
  match test {
    True ↦ λh. h;
    False ↦
      λh.
        let
          d : Nat = Suc k;
          left : Nat = mul d cap;
          right : Nat = mul d q;
          summed : Nat = add right r;
          ordered : IsTrue (leq_nat cap q) = (proof false_reverse_leq for lt_nat) q cap h;
          scaled : IsTrue (leq_nat (mul cap d) (mul q d)) =
            leq_nat_mul_right_mono cap q k ordered;
          left_comm : Equal Nat left (mul cap d) = (proof comm for mul) d cap;
          right_comm : Equal Nat (mul q d) right = (proof comm for mul) q d;
          ordered_product : IsTrue (leq_nat left right) =
            trans
              Bool
              (leq_nat left right)
              (leq_nat (mul cap d) (mul q d))
              True
              (trans
                Bool
                (leq_nat left right)
                (leq_nat (mul cap d) right)
                (leq_nat (mul cap d) (mul q d))
                (cong Nat Bool left (mul cap d) (λv. leq_nat v right) left_comm)
                (cong
                  Nat
                  Bool
                  right
                  (mul q d)
                  (leq_nat (mul cap d))
                  (sym Nat (mul q d) right right_comm)))
              scaled;
          bounded_sum : IsTrue (leq_nat left summed) =
            (proof trans for leq_nat)
              left
              right
              summed
              ordered_product
              (leq_nat_add_left_bound right r);
          reverse : IsTrue (leq_nat base n) =
            trans
              Bool
              (leq_nat base n)
              (leq_nat left summed)
              True
              (trans
                Bool
                (leq_nat base n)
                (leq_nat left n)
                (leq_nat left summed)
                (cong Nat Bool base left (λv. leq_nat v n) cap_shape)
                (cong Nat Bool n summed (leq_nat left) eq))
              bounded_sum;
          no : Equal Bool (lt_nat n base) False = (proof leq_not_lt for lt_nat) base n reverse
        in
          absurd
            (trans Bool False (lt_nat n base) True (sym Bool (lt_nat n base) False no) fits)
  }

theorem parts_under
      (n : BinNat)
      (d : BinPos)
      (parts : (q : BinNat) × BinNat)
      (limit : BinPos)
      (cap : BinPos)
      (k : Nat)
      (divisor : Equal Nat (nat_of_bin (BinOf d)) (Suc k))
      (limit_shape : Equal
        Nat
        (nat_of_bin (BinOf limit))
        (mul (nat_of_bin (BinOf d)) (nat_of_bin (BinOf cap))))
      (spec : division n d parts)
      (inside : IsTrue (bin_small n limit))
    : IsTrue (bin_small (quo parts) cap) =
  let
    d0 : Nat = nat_of_bin (BinOf d);
    q : Nat = nat_of_bin (quo parts);
    r : Nat = nat_of_bin (rem parts);
    cap0 : Nat = nat_of_bin (BinOf cap);
    edge : Nat = nat_of_bin (BinOf limit);
    p : Equal Nat (nat_of_bin n) (add (mul (Suc k) q) r) =
      trans
        Nat
        (nat_of_bin n)
        (add (mul d0 q) r)
        (add (mul (Suc k) q) r)
        spec.1
        (cong Nat Nat d0 (Suc k) (λv. add (mul v q) r) divisor);
    bound : Equal Nat edge (mul (Suc k) cap0) =
      trans
        Nat
        edge
        (mul d0 cap0)
        (mul (Suc k) cap0)
        limit_shape
        (cong Nat Nat d0 (Suc k) (λv. mul v cap0) divisor)
  in
    under_product (nat_of_bin n) edge q r cap0 k p bound inside (lt_nat q cap0) Refl

fn pred_small (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc k ↦ k
  }

theorem product_size
      (d : BinPos)
      (k : BinPos)
      (target : BinPos)
      (e : Equal BinNat (BinOf target) (bin_mul (BinOf d) (BinOf k)))
    : Equal Nat
        (nat_of_bin (BinOf target))
        (mul (nat_of_bin (BinOf d)) (nat_of_bin (BinOf k))) =
  trans
    Nat
    (nat_of_bin (BinOf target))
    (nat_of_bin (bin_mul (BinOf d) (BinOf k)))
    (mul (nat_of_bin (BinOf d)) (nat_of_bin (BinOf k)))
    (cong BinNat Nat (BinOf target) (bin_mul (BinOf d) (BinOf k)) nat_of_bin e)
    ((proof value for bin_mul) (BinOf d) (BinOf k))

theorem hours_partition
    : Equal BinNat
        (BinOf seconds_per_day)
        (bin_mul (BinOf seconds_per_hour) (BinOf hours_per_day)) =
  Refl

theorem minutes_partition
    : Equal BinNat
        (BinOf seconds_per_hour)
        (bin_mul (BinOf seconds_per_minute) (BinOf seconds_per_minute)) =
  Refl

pub theorem civil_clock_bounds
      (seconds : BinNat) (inside : IsTrue (clock_second_in_range seconds))
    : IsTrue (civil_clock_valid (clock_of_second_of_day seconds)) =
  let
    hm : (q : BinNat) × BinNat = bin_divmod seconds seconds_per_hour;
    rm : BinNat = rem hm;
    ms : (q : BinNat) × BinNat = bin_divmod rm seconds_per_minute;
    facts_h : division seconds seconds_per_hour hm =
      (proof division_view for bin_divmod) seconds seconds_per_hour;
    facts_m : division rm seconds_per_minute ms =
      (proof division_view for bin_divmod) rm seconds_per_minute;
    hours : IsTrue (bin_small (quo hm) hours_per_day) =
      parts_under
        seconds
        seconds_per_hour
        hm
        seconds_per_day
        hours_per_day
        (pred_small (nat_of_bin (BinOf seconds_per_hour)))
        Proved
        (product_size seconds_per_hour hours_per_day seconds_per_day hours_partition)
        facts_h
        inside;
    minutes : IsTrue (bin_small (quo ms) seconds_per_minute) =
      parts_under
        rm
        seconds_per_minute
        ms
        seconds_per_hour
        seconds_per_minute
        (pred_small (nat_of_bin (BinOf seconds_per_minute)))
        Proved
        (product_size seconds_per_minute seconds_per_minute seconds_per_hour minutes_partition)
        facts_m
        facts_h.2
  in
    (proof intro for bool_and)
      (bin_small (quo hm) hours_per_day)
      (bool_and (bin_small (quo ms) seconds_per_minute) (bin_small (rem ms) seconds_per_minute))
      hours
      ((proof intro for bool_and)
        (bin_small (quo ms) seconds_per_minute)
        (bin_small (rem ms) seconds_per_minute)
        minutes
        facts_m.2)
```

### Whole-second boundary and renderers

The signed boundary shifts accepted Unix seconds by the positive epoch
offset. Its bounded bit fold consumes at most 39 bits. Once split into day
and second of day, the conversion runs in the proof domain above.

```ken
const thirty_nine : Nat =
  nat_of_bin
    (BinOf (PosBit True (PosBit True (PosBit True (PosBit False (PosBit False PosOne))))))

fn month_slot (pos : Position) : Nat =
  match pos {
    At slot day ↦ slot;
    Past over ↦ Zero
  }

fn month_parts (date : CivilDay) : (q : BinNat) × BinNat =
  match date {
    EraDay era pos ↦ bin_divmod (bin_of_nat (month_slot pos)) months_in_year
  }

fn civil_month_offset (date : CivilDay) : Nat = nat_of_bin (rem (month_parts date))

pub fn civil_month (date : CivilDay) : Nat = Suc (civil_month_offset date)

pub fn civil_month_day (date : CivilDay) : Nat =
  match date {
    EraDay era pos ↦
      match pos {
        At slot day ↦ Suc day;
        Past over ↦ Suc Zero
      }
  }

pub fn civil_month_length (date : CivilDay) : Nat =
  match date {
    EraDay era pos ↦
      match pos {
        At slot day ↦ width_at era_widths slot;
        Past over ↦ Zero
      }
  }

theorem month_day_bound
      (date : CivilDay)
    : IsTrue (civil_day_valid date)
      → IsTrue (leq_nat (civil_month_day date) (civil_month_length date)) =
  match date {
    EraDay era pos ↦ month_day_bound_at era pos
  }

theorem month_day_bound_at
      (era : BinNat) (pos : Position)
    : IsTrue (civil_day_valid (EraDay era pos))
      → IsTrue
        (leq_nat (civil_month_day (EraDay era pos)) (civil_month_length (EraDay era pos))) =
  match pos {
    At slot day ↦ λfits. (proof to_leq_suc for lt_nat) day (width_at era_widths slot) fits;
    Past over ↦ λfits. absurd fits
  }

pub theorem civil_day_in_month
      (n : BinNat)
    : IsTrue (leq_nat (civil_month_day (date_of_day n)) (civil_month_length (date_of_day n))) =
  month_day_bound (date_of_day n) (civil_date_valid n)

theorem civil_month_bound_at
      (era : BinNat) (pos : Position)
    : IsTrue (leq_nat (civil_month (EraDay era pos)) (nat_of_bin (BinOf months_in_year))) =
  let
    n : BinNat = bin_of_nat (month_slot pos);
    parts : (q : BinNat) × BinNat = bin_divmod n months_in_year;
    facts : division n months_in_year parts =
      (proof division_view for bin_divmod) n months_in_year
  in
    (proof to_leq_suc for lt_nat)
      (nat_of_bin (rem parts))
      (nat_of_bin (BinOf months_in_year))
      facts.2

pub const civil_month_count : Nat = nat_of_bin (BinOf months_in_year)

pub theorem civil_month_in_year
      (date : CivilDay)
    : IsTrue (leq_nat (civil_month date) civil_month_count) =
  match date {
    EraDay era pos ↦ civil_month_bound_at era pos
  }

fn with_low_bit (bit : Bool) (higher : BinNat) : BinNat =
  match higher {
    BinZero ↦
      match bit {
        True ↦ one_bin;
        False ↦ BinZero
      };
    BinOf p ↦ BinOf (PosBit bit p)
  }

fn bounded_int_bits (fuel : Nat) (value : Int) : BinNat =
  match fuel {
    Zero ↦ BinZero;
    Suc more ↦
      match leq_int value 0 {
        True ↦ BinZero;
        False ↦
          with_low_bit (leq_int 1 (mod_int value 2)) (bounded_int_bits more (div_int value 2))
      }
  }

fn pos_to_int (p : BinPos) : Int =
  match p {
    PosOne ↦ 1;
    PosBit bit more ↦
      add_int
        (mul_int 2 (pos_to_int more))
        (match bit {
          True ↦ 1;
          False ↦ 0
        })
  }

fn binary_to_int (n : BinNat) : Int =
  match n {
    BinZero ↦ 0;
    BinOf p ↦ pos_to_int p
  }

fn natural_to_int (n : Nat) : Int =
  match n {
    Zero ↦ 0;
    Suc more ↦ add_int 1 (natural_to_int more)
  }

pub fn civil_year (date : CivilDay) : Int =
  match date {
    EraDay era pos ↦
      add_int (mul_int 400 (binary_to_int era)) (binary_to_int (quo (month_parts date)))
  }

pub fn civil_leap_year (year : Int) : Bool =
  match eq_int (mod_int year 4) 0 {
    False ↦ False;
    True ↦
      match eq_int (mod_int year 100) 0 {
        False ↦ True;
        True ↦ eq_int (mod_int year 400) 0
      }
  }

pub fn civil_ordinal_day (date : CivilDay) : Nat =
  span_rank
    (list_widths (year_layout (civil_leap_year (civil_year date))))
    (civil_month_offset date)
    (civil_month_day date)

data UtcDateTime = UtcFields CivilDay CivilClock Weekday

export UtcDateTime

pub fn utc_date (utc : UtcDateTime) : CivilDay =
  match utc {
    UtcFields d c w ↦ d
  }

pub fn utc_clock (utc : UtcDateTime) : CivilClock =
  match utc {
    UtcFields d c w ↦ c
  }

pub fn utc_weekday (utc : UtcDateTime) : Weekday =
  match utc {
    UtcFields d c w ↦ w
  }

const epoch_shift : Int = 62167219200

const last_unix_second : Int = 253402300799

fn from_day_clock (ordinal : BinNat) (offset : BinNat) : UtcDateTime =
  UtcFields (date_of_day ordinal) (clock_of_second_of_day offset) (weekday_of_day ordinal)

fn utc_of_shifted (seconds : BinNat) : UtcDateTime =
  let parts : (q : BinNat) × BinNat =
    bin_divmod seconds seconds_per_day
  in
    from_day_clock (quo parts) (rem parts)

pub fn utc_from_unix (seconds : Int) : Result UtcRangeError UtcDateTime =
  match leq_int (sub_int 0 epoch_shift) seconds {
    False ↦ Err UtcRangeError UtcDateTime BeforeCivilRange;
    True ↦
      match leq_int seconds last_unix_second {
        False ↦ Err UtcRangeError UtcDateTime AfterCivilRange;
        True ↦
          Ok
            UtcRangeError
            UtcDateTime
            (utc_of_shifted (bounded_int_bits thirty_nine (add_int seconds epoch_shift)))
      }
  }

pub fn utc_to_unix (utc : UtcDateTime) : Int =
  let all_seconds : BinNat =
    join_parts seconds_per_day (civil_day_number (utc_date utc)) (second_of_day (utc_clock utc))
  in
    sub_int (binary_to_int all_seconds) epoch_shift

fn int_in_range (lo : Int) (value : Int) (hi : Int) : Bool =
  bool_and (leq_int lo value) (leq_int value hi)

fn fields_in_range
      (year : Int) (month : Int) (day : Int) (hour : Int) (minute : Int) (second : Int)
    : Bool =
  bool_and
    (int_in_range 0 year 9999)
    (bool_and
      (int_in_range 1 month 12)
      (bool_and
        (int_in_range 1 day 31)
        (bool_and
          (int_in_range 0 hour 23)
          (bool_and (int_in_range 0 minute 59) (int_in_range 0 second 59)))))

pub fn utc_from_fields
      (year : Int) (month : Int) (day : Int) (hour : Int) (minute : Int) (second : Int)
    : Option UtcDateTime =
  match fields_in_range year month day hour minute second {
    False ↦ None UtcDateTime;
    True ↦
      let
        era : BinNat = bounded_int_bits thirty_nine (div_int year 400);
        month_in_era : Int = add_int (mul_int (mod_int year 400) 12) (sub_int month 1);
        slot : Nat = nat_of_bin (bounded_int_bits thirty_nine month_in_era);
        date : CivilDay =
          EraDay era (At slot (nat_of_bin (bounded_int_bits thirty_nine (sub_int day 1))));
        clock : CivilClock =
          ClockFields
            (bounded_int_bits thirty_nine hour)
            (bounded_int_bits thirty_nine minute)
            (bounded_int_bits thirty_nine second)
      in
        match civil_day_valid date {
          False ↦ None UtcDateTime;
          True ↦
            Some UtcDateTime (UtcFields date clock (weekday_of_day (civil_day_number date)))
        }
  }

fn decimal_bytes (n : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal n))

fn pad2 (n : Int) : Bytes =
  let s : Bytes =
    decimal_bytes n
  in
    match leq_int n 9 {
      True ↦ bytes_concat b"0" s;
      False ↦ s
    }

fn pad3 (n : Int) : Bytes =
  match leq_int n 99 {
    True ↦ bytes_concat b"0" (pad2 n);
    False ↦ pad2 n
  }

fn pad4 (n : Int) : Bytes =
  match leq_int n 999 {
    True ↦ bytes_concat b"0" (pad3 n);
    False ↦ pad3 n
  }

fn space_day (n : Int) : Bytes =
  let s : Bytes =
    decimal_bytes n
  in
    match leq_int n 9 {
      True ↦ bytes_concat b" " s;
      False ↦ s
    }

fn join_text (xs : List Bytes) : Bytes =
  match xs {
    Nil ↦ b"";
    Cons x rest ↦ bytes_concat x (join_text rest)
  }

pub fn weekday_abbrev (w : Weekday) : Bytes =
  match w {
    Saturday ↦ b"Sat";
    Sunday ↦ b"Sun";
    Monday ↦ b"Mon";
    Tuesday ↦ b"Tue";
    Wednesday ↦ b"Wed";
    Thursday ↦ b"Thu";
    Friday ↦ b"Fri"
  }

fn month_abbrev (date : CivilDay) : Bytes =
  match nth Bytes (civil_month_offset date) month_names {
    None ↦ b"";
    Some name ↦ name
  }

pub fn utc_clock_text (clock : CivilClock) : Bytes =
  join_text
    (Cons Bytes (pad2 (binary_to_int (civil_hour clock)))
    (Cons Bytes (b":")
    (Cons Bytes (pad2 (binary_to_int (civil_minute clock)))
    (Cons Bytes (b":")
    (Cons Bytes (pad2 (binary_to_int (civil_second clock)))
    (Nil Bytes))))))

pub fn utc_date_text (date : CivilDay) : Bytes =
  join_text
    (Cons Bytes (pad4 (civil_year date))
    (Cons Bytes (b"-")
    (Cons Bytes (pad2 (natural_to_int (civil_month date)))
    (Cons Bytes (b"-")
    (Cons Bytes (pad2 (natural_to_int (civil_month_day date)))
    (Nil Bytes))))))

pub fn render_utc_default (utc : UtcDateTime) : Bytes =
  let d : CivilDay =
    utc_date utc
  in
    join_text
      (Cons Bytes (weekday_abbrev (utc_weekday utc))
      (Cons Bytes (b" ")
      (Cons Bytes (month_abbrev d)
      (Cons Bytes (b" ")
      (Cons Bytes (space_day (natural_to_int (civil_month_day d)))
      (Cons Bytes (b" ")
      (Cons Bytes (utc_clock_text (utc_clock utc))
      (Cons Bytes (b" UTC ")
      (Cons Bytes (pad4 (civil_year d))
      (Nil Bytes))))))))))

pub fn render_utc_iso_seconds (utc : UtcDateTime) : Bytes =
  join_text
    (Cons Bytes (utc_date_text (utc_date utc))
    (Cons Bytes (b"T")
    (Cons Bytes (utc_clock_text (utc_clock utc))
    (Cons Bytes (b"+00:00")
    (Nil Bytes)))))

pub fn render_utc_rfc_email (utc : UtcDateTime) : Bytes =
  let d : CivilDay =
    utc_date utc
  in
    join_text
      (Cons Bytes (weekday_abbrev (utc_weekday utc))
      (Cons Bytes (b", ")
      (Cons Bytes (pad2 (natural_to_int (civil_month_day d)))
      (Cons Bytes (b" ")
      (Cons Bytes (month_abbrev d)
      (Cons Bytes (b" ")
      (Cons Bytes (pad4 (civil_year d))
      (Cons Bytes (b" ")
      (Cons Bytes (utc_clock_text (utc_clock utc))
      (Cons Bytes (b" +0000")
      (Nil Bytes)))))))))))

const month_names : List Bytes =
  (Cons Bytes (b"Jan")
  (Cons Bytes (b"Feb")
  (Cons Bytes (b"Mar")
  (Cons Bytes (b"Apr")
  (Cons Bytes (b"May")
  (Cons Bytes (b"Jun")
  (Cons Bytes (b"Jul")
  (Cons Bytes (b"Aug")
  (Cons Bytes (b"Sep")
  (Cons Bytes (b"Oct")
  (Cons Bytes (b"Nov")
  (Cons Bytes (b"Dec")
  (Nil Bytes)))))))))))))
```

## Using it

A tool with a whole signed Unix second calls `utc_from_unix`. On `Ok`, it can
read the three parts with `utc_date`, `utc_clock`, and `utc_weekday`, or emit
one of the three byte renderings. On `Err`, it can report which end of the
admitted range was crossed. The package emits no line ending. After obtaining
a validated UTC value from `utc_from_fields` or `utc_from_unix`, call
`utc_to_unix` to recover the second.

## Laws & proofs

The [completion laws][spec] cover full day-rank inversion, the independent
calendar step, month and day validity, clock bounds and recomposition, and
weekday step. Each has a checked body in the definition. The day laws hold for
every binary day ordinal; the Unix entry points impose the four-digit year
range. The clock bounds assume a second offset below 86400; recomposition does
not need that assumption. The laws concern the structural arithmetic, not an
abstract signed-`Int` conversion theorem. The [seed] exercises the signed
boundary and rendering byte for byte.

## Design notes

The day scan and inverse walk at most one era, up to 4800 months. The scan
uses a unary residual only within that era (less than 146097 days); absolute
time, era sizes and the executable inverse use binary values. The layout is
built from repeated groups. A caller should not infer that rendering or
conversion has constant cost in the residual day from the bounded domain.

The mathematical day API has no upper-year cutoff. The year limit belongs to
the Unix and civil-field entry points, keeping out-of-range input distinct
from a valid four-digit result. Neither `second_of_day` nor the ordinary day
ordinal includes leap seconds. The package does not read the clock, parse
an operand, round a fractional Unix timestamp, or apply a time-zone rule.

## References

- [§92: UTC civil dates and times][spec]
- [§90: Binary naturals][binary]
- [`date` 9.7 C-locale black-box observations][seed]

## Trust & derivation

The package adds no axiom, effect, primitive, or host operation. The proofs
use checked binary and natural arithmetic and equality transport. Boundary
arithmetic and rendering use existing `Int`, byte, and decimal operations;
the seed tests that layer rather than treating its execution as a proof.
The first intended caller is `examples/date`.

[spec]: ../../../../spec/50-stdlib/92-civil-date.md
[binary]: ../../../../spec/50-stdlib/90-binary-naturals.md
[seed]: ../../../../conformance/stdlib/time/seed-civil-date.md
