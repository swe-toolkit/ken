# `Regex` — whole-word, infix, and longest-prefix matching

Describe a finite-word language over symbol classes, then decide membership or
search for a contiguous member without growing the expression.

## Contents

- [Motivation](#1-motivation)
- [Definition](#2-definition)
- [Using it](#3-using-it)
- [Laws & proofs](#4-laws--proofs)
- [Design notes](#5-design-notes)
- [References](#6-references)
- [Trust & derivation](#7-trust--derivation)

## 1. Motivation

An atom describes a class of symbols, not just a literal. A caller supplies
`has` to interpret the class data. A class for all symbols and a class for all
except one symbol each take one atom; neither enumerates the alphabet.

Use `regex_matches` to decide the whole word, or `regex_search` to accept any
contiguous part of the word, including the empty part. Use
`regex_longest_prefix` for the length of the longest accepted prefix, if any.
All three use the same independent language definition, `regex_lang`.

## 2. Definition

`Split` and `Pieces` witness concatenation and repetition. `Infix` witnesses
search as a factorisation into a prefix, a matching word, and a suffix. The
public propositions truncate this evidence; they do not choose a split, piece
list, or occurrence.

```ken
import Data.Collections.Derived (list_append, list_concat, list_all)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (leq_nat_weaken_right)

import Core.Logic.And (And, Both)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.Transport (cong, trans, sym)

import Core.Classes.LawfulClasses
  (bool_or, bool_and, or_left, or_right, or_cases, and_true, and_cases, leq_nat)

pub data Regex c =
  Fail
  | Eps
  | Sym c
  | Alt (Regex c) (Regex c)
  | Cat (Regex c) (Regex c)
  | Star (Regex c)

export Fail, Eps, Sym, Alt, Cat, Star

pub data Split (a : Type) (p : List a → Omega) (r : List a → Omega) (w : List a) : Type where {
  MkSplit :
    (u : List a)
    → (v : List a)
    → Equal (List a) (list_append a u v) w
    → p u
    → r v
    → Split a p r w
}

export MkSplit

pub data Pieces (a : Type) (p : List a → Omega) (w : List a) : Type where {
  MkPieces :
    (ws : List (List a))
    → Equal (List a) (list_concat a ws) w
    → list_all (List a) p ws
    → Pieces a p w
}

export MkPieces

pub data Infix (a : Type) (p : List a → Omega) (w : List a) : Type where {
  MkInfix :
    (before : List a)
    → (found : List a)
    → (after : List a)
    → Equal (List a) (list_append a before (list_append a found after)) w
    → p found
    → Infix a p w
}

export MkInfix

pub fn regex_lang (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) : List a → Omega =
  match r {
    Fail ↦ λw. Bottom;
    Eps ↦ λw. Equal (List a) w (Nil a);
    Sym s ↦
      λw.
        match w {
          Nil ↦ Bottom;
          Cons x rest ↦ (‖ And (Equal Bool (has s x) True) (Equal (List a) rest (Nil a)) ‖)
        };
    Alt r1 r2 ↦ λw. (‖ Or (regex_lang a c has r1 w) (regex_lang a c has r2 w) ‖);
    Cat r1 r2 ↦ λw. (‖ Split a (regex_lang a c has r1) (regex_lang a c has r2) w ‖);
    Star r1 ↦ λw. (‖ Pieces a (regex_lang a c has r1) w ‖)
  }
```

### Matching and search

The private state keeps the same tree as the expression. An atom's mark says
whether it just matched the last symbol. Inner nodes store empty acceptance
where it is not constant and whether a nonempty match can end there now.
`shift` reads these summaries from child roots and visits each subtree once.
Whole-word matching enables entry only before the first symbol; search
enables entry at each symbol and returns on the first acceptance.

```ken
data Marked c =
  MFail
  | MEps
  | MSym Bool c
  | MAlt Bool Bool (Marked c) (Marked c)
  | MCat Bool Bool (Marked c) (Marked c)
  | MStar Bool (Marked c)

pub fn regex_matches
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : Bool =
  match w {
    Nil ↦ empty c (start c r);
    Cons x rest ↦ run a c has (shift a c has x True (start c r)) rest
  }

pub fn regex_search
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : Bool =
  match empty c (start c r) {
    True ↦ True;
    False ↦ scan a c has (start c r) w
  }

fn empty (c : Type) (m : Marked c) : Bool =
  match m {
    MFail ↦ False;
    MEps ↦ True;
    MSym _ _ ↦ False;
    MAlt e _ _ _ ↦ e;
    MCat e _ _ _ ↦ e;
    MStar _ _ ↦ True
  }

fn final (c : Type) (m : Marked c) : Bool =
  match m {
    MFail ↦ False;
    MEps ↦ False;
    MSym b _ ↦ b;
    MAlt _ f _ _ ↦ f;
    MCat _ f _ _ ↦ f;
    MStar f _ ↦ f
  }

fn m_alt (c : Type) (l : Marked c) (r : Marked c) : Marked c =
  MAlt c (bool_or (empty c l) (empty c r)) (bool_or (final c l) (final c r)) l r

fn m_cat (c : Type) (l : Marked c) (r : Marked c) : Marked c =
  MCat
    c
    (bool_and (empty c l) (empty c r))
    (bool_or (bool_and (final c l) (empty c r)) (final c r))
    l
    r

fn m_star (c : Type) (m : Marked c) : Marked c = MStar c (final c m) m

fn start (c : Type) (r : Regex c) : Marked c =
  match r {
    Fail ↦ MFail c;
    Eps ↦ MEps c;
    Sym s ↦ MSym c False s;
    Alt r1 r2 ↦ m_alt c (start c r1) (start c r2);
    Cat r1 r2 ↦ m_cat c (start c r1) (start c r2);
    Star r1 ↦ m_star c (start c r1)
  }

fn shift
      (a : Type) (c : Type) (has : c → a → Bool) (x : a) (i : Bool) (m : Marked c)
    : Marked c =
  match m {
    MFail ↦ MFail c;
    MEps ↦ MEps c;
    MSym _ s ↦ MSym c (bool_and i (has s x)) s;
    MAlt _ _ l r ↦ m_alt c (shift a c has x i l) (shift a c has x i r);
    MCat _ _ l r ↦
      m_cat
        c
        (shift a c has x i l)
        (shift a c has x (bool_or (bool_and i (empty c l)) (final c l)) r);
    MStar _ r ↦ m_star c (shift a c has x (bool_or i (final c r)) r)
  }

fn run (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c) (w : List a) : Bool =
  match w {
    Nil ↦ final c m;
    Cons x rest ↦ run a c has (shift a c has x False m) rest
  }

pub fn regex_longest_prefix
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : Option Nat =
  let best : Option Nat =
    record_prefix (empty c (start c r)) Zero (None Nat)
  in
    match w {
      Nil ↦ best;
      Cons x rest ↦ longest a c has (shift a c has x True (start c r)) rest (Suc Zero) best
    }

fn longest
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (w : List a)
      (n : Nat)
      (best : Option Nat)
    : Option Nat =
  let now : Option Nat =
    record_prefix (final c m) n best
  in
    match w {
      Nil ↦ now;
      Cons x rest ↦ longest a c has (shift a c has x False m) rest (Suc n) now
    }

pub data PrefixOf (a : Type) (p : List a → Omega) (w : List a) (n : Nat) : Type where {
  MkPrefixOf :
    (found : List a)
    → (after : List a)
    → Equal (List a) (list_append a found after) w
    → Equal Nat (length a found) n
    → p found
    → PrefixOf a p w n
}

export MkPrefixOf

fn record_prefix (accepts : Bool) (n : Nat) (best : Option Nat) : Option Nat =
  match accepts {
    True ↦ Some Nat n;
    False ↦ best
  }

fn scan (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c) (w : List a) : Bool =
  match final c m {
    True ↦ True;
    False ↦
      match w {
        Nil ↦ False;
        Cons x rest ↦ scan a c has (shift a c has x True m) rest
      }
  }
```

## 3. Using it

For literal symbols take `c = a` and supply equality as `has`. To match an
all-symbol class, return `True` for that class; to exclude a symbol, negate
the literal test. The same expression can be matched or searched without
introducing an all-symbol class for the search itself.

```ken example
import Core.Classes.LawfulClasses (bool_eq)

const needle : Regex Bool = Cat Bool (Sym Bool True) (Sym Bool False)

const word : List Bool = Cons Bool False (Cons Bool True (Cons Bool False (Nil Bool)))

theorem whole_word_rejects : Equal Bool (regex_matches Bool Bool bool_eq needle word) False =
  Proved

theorem infix_accepts : Equal Bool (regex_search Bool Bool bool_eq needle word) True = Proved
```

## 4. Laws & proofs

The completion laws are `regex_matches_sound`, `regex_matches_complete`,
`regex_search_sound`, and `regex_search_complete`. Soundness turns a `True`
result into independent language evidence. Completeness accepts whenever
that evidence exists. The search pair relates the result to truncated
`Infix` evidence, not to membership of the entire input.

### Word evidence

The proofs move a consumed symbol across `Split` and `Pieces` witnesses.
A concatenation can have an empty left side, and repetition can have empty
pieces before its first nonempty one. Neither case requires the matcher to
enumerate decompositions.

```ken
theorem carry (t : Type) (p : t → Omega) (s : t) (u : t) (e : Equal t s u) (ps : p s) : p u =
  J (λu2 _. p u2) ps e

theorem use_or (p : Omega) (q : Omega) (g : Omega) : (‖ Or p q ‖) → (p → g) → (q → g) → g =
  λh.
    λf.
      λk.
        elim_trunc
          g
          (λo.
            match o {
              Inl hp ↦ f hp;
              Inr hq ↦ k hq
            })
          h

theorem use_and (p : Omega) (q : Omega) (g : Omega) : (‖ And p q ‖) → (p → q → g) → g =
  λh.
    λf.
      elim_trunc
        g
        (λb.
          match b {
            Both hp hq ↦ f hp hq
          })
        h

theorem use_split
      (a : Type) (p : List a → Omega) (r : List a → Omega) (w : List a) (g : Omega)
    : (‖ Split a p r w ‖)
      → ((u : List a) → (v : List a) → Equal (List a) (list_append a u v) w → p u → r v → g)
      → g =
  λh.
    λf.
      elim_trunc
        g
        (λs.
          match s {
            MkSplit u v e hp hr ↦ f u v e hp hr
          })
        h

theorem in_left (p : Omega) (q : Omega) : p → (‖ Or p q ‖) = λh. trunc_intro (Inl p q h)

theorem in_right (p : Omega) (q : Omega) : q → (‖ Or p q ‖) = λh. trunc_intro (Inr p q h)

theorem in_both (p : Omega) (q : Omega) : p → q → (‖ And p q ‖) =
  λh. λk. trunc_intro (Both p q h k)

theorem in_split
      (a : Type) (p : List a → Omega) (r : List a → Omega) (w : List a)
    : (u : List a)
      → (v : List a)
      → Equal (List a) (list_append a u v) w
      → p u
      → r v
      → (‖ Split a p r w ‖) =
  λu. λv. λe. λhp. λhr. trunc_intro (MkSplit a p r w u v e hp hr)

fn head_or (a : Type) (other : a) (l : List a) : a =
  match l {
    Nil ↦ other;
    Cons y _ ↦ y
  }

fn tail (a : Type) (l : List a) : List a =
  match l {
    Nil ↦ Nil a;
    Cons _ ys ↦ ys
  }

fn after (a : Type) (p : List a → Omega) (x : a) (u : List a) : Omega = p (Cons a x u)

theorem split_head
      (a : Type) (p : List a → Omega) (r : List a → Omega) (x : a) (w : List a) (u : List a)
    : (v : List a)
      → Equal (List a) (list_append a u v) (Cons a x w)
      → p u
      → r v
      → (‖ Or (‖ And (p (Nil a)) (r (Cons a x w)) ‖) (‖ Split a (after a p x) r w ‖) ‖) =
  match u {
    Nil ↦
      λv.
        λe.
          λhp.
            λhr.
              in_left
                (‖ And (p (Nil a)) (r (Cons a x w)) ‖)
                (‖ Split a (after a p x) r w ‖)
                (in_both
                  (p (Nil a))
                  (r (Cons a x w))
                  hp
                  (carry (List a) r v (Cons a x w) e hr));
    Cons y u2 ↦
      λv.
        λe.
          λhp.
            λhr.
              in_right
                (‖ And (p (Nil a)) (r (Cons a x w)) ‖)
                (‖ Split a (after a p x) r w ‖)
                (in_split
                  a
                  (after a p x)
                  r
                  w
                  u2
                  v
                  (cong
                    (List a)
                    (List a)
                    (Cons a y (list_append a u2 v))
                    (Cons a x w)
                    (tail a)
                    e)
                  (carry
                    a
                    (λz. p (Cons a z u2))
                    y
                    x
                    (cong
                      (List a)
                      a
                      (Cons a y (list_append a u2 v))
                      (Cons a x w)
                      (head_or a y)
                      e)
                    hp)
                  hr)
  }

theorem split_grow
      (a : Type) (p : List a → Omega) (r : List a → Omega) (x : a) (w : List a)
    : (‖ Split a (after a p x) r w ‖) → (‖ Split a p r (Cons a x w) ‖) =
  λh.
    use_split
      a
      (after a p x)
      r
      w
      (‖ Split a p r (Cons a x w) ‖)
      h
      (λu.
        λv.
          λe.
            λhp.
              λhr.
                in_split
                  a
                  p
                  r
                  (Cons a x w)
                  (Cons a x u)
                  v
                  (cong (List a) (List a) (list_append a u v) w (λl. Cons a x l) e)
                  hp
                  hr)

fn many (a : Type) (p : List a → Omega) (w : List a) : Omega = (‖ Pieces a p w ‖)

theorem many_head
      (a : Type) (p : List a → Omega) (x : a) (w : List a) (ws : List (List a))
    : Equal (List a) (list_concat a ws) (Cons a x w)
      → list_all (List a) p ws
      → (‖ Split a (after a p x) (many a p) w ‖) =
  match ws {
    Nil ↦ λe. λall. absurd e;
    Cons u rest ↦
      match u {
        Nil ↦
          λe.
            λall.
              use_and
                (p (Nil a))
                (list_all (List a) p rest)
                (‖ Split a (after a p x) (many a p) w ‖)
                all
                (λhp. λhs. many_head a p x w rest e hs);
        Cons y u2 ↦
          λe.
            λall.
              use_and
                (p (Cons a y u2))
                (list_all (List a) p rest)
                (‖ Split a (after a p x) (many a p) w ‖)
                all
                (λhp.
                  λhs.
                    in_split
                      a
                      (after a p x)
                      (many a p)
                      w
                      u2
                      (list_concat a rest)
                      (cong
                        (List a)
                        (List a)
                        (Cons a y (list_append a u2 (list_concat a rest)))
                        (Cons a x w)
                        (tail a)
                        e)
                      (carry
                        a
                        (λz. p (Cons a z u2))
                        y
                        x
                        (cong
                          (List a)
                          a
                          (Cons a y (list_append a u2 (list_concat a rest)))
                          (Cons a x w)
                          (head_or a y)
                          e)
                        hp)
                      (trunc_intro (MkPieces a p (list_concat a rest) rest Refl hs)))
      }
  }

theorem many_cons
      (a : Type)
      (p : List a → Omega)
      (u : List a)
      (v : List a)
      (w : List a)
      (e : Equal (List a) (list_append a u v) w)
    : p u → many a p v → many a p w =
  λhp.
    λhs.
      elim_trunc
        (many a p w)
        (λps.
          match ps {
            MkPieces ws ec all ↦
              trunc_intro
                (MkPieces
                  a
                  p
                  w
                  (Cons (List a) u ws)
                  (trans
                    (List a)
                    (list_append a u (list_concat a ws))
                    (list_append a u v)
                    w
                    (cong (List a) (List a) (list_concat a ws) v (λl. list_append a u l) ec)
                    e)
                  (in_both (p u) (list_all (List a) p ws) hp all))
          })
        hs
```

### State invariant

Erasing the initial state gives the input expression. `shift_keeps` proves
that a step preserves that erasure, independently of its marks. A separate
invariant (`clean`) ties the stored summaries to the node's children.

```ken
fn unmark (c : Type) (m : Marked c) : Regex c =
  match m {
    MFail ↦ Fail c;
    MEps ↦ Eps c;
    MSym _ s ↦ Sym c s;
    MAlt _ _ l r ↦ Alt c (unmark c l) (unmark c r);
    MCat _ _ l r ↦ Cat c (unmark c l) (unmark c r);
    MStar _ r ↦ Star c (unmark c r)
  }

theorem cong2
      (t : Type)
      (u : Type)
      (v : Type)
      (f : t → u → v)
      (x : t)
      (y : t)
      (p : u)
      (q : u)
      (e : Equal t x y)
      (k : Equal u p q)
    : Equal v (f x p) (f y q) =
  trans v (f x p) (f y p) (f y q) (cong t v x y (λz. f z p) e) (cong u v p q (f y) k)

theorem shift_keeps
      (a : Type) (c : Type) (has : c → a → Bool) (x : a) (m : Marked c)
    : (i : Bool) → Equal (Regex c) (unmark c (shift a c has x i m)) (unmark c m) =
  match m {
    MFail ↦ λi. Proved;
    MEps ↦ λi. Proved;
    MSym b s ↦ λi. Refl;
    MAlt e f l r ↦
      λi.
        cong2
          (Regex c)
          (Regex c)
          (Regex c)
          (λp. λq. Alt c p q)
          (unmark c (shift a c has x i l))
          (unmark c l)
          (unmark c (shift a c has x i r))
          (unmark c r)
          (shift_keeps a c has x l i)
          (shift_keeps a c has x r i);
    MCat e f l r ↦
      λi.
        cong2
          (Regex c)
          (Regex c)
          (Regex c)
          (λp. λq. Cat c p q)
          (unmark c (shift a c has x i l))
          (unmark c l)
          (unmark c (shift a c has x (bool_or (bool_and i (empty c l)) (final c l)) r))
          (unmark c r)
          (shift_keeps a c has x l i)
          (shift_keeps a c has x r (bool_or (bool_and i (empty c l)) (final c l)));
    MStar f r ↦
      λi.
        cong
          (Regex c)
          (Regex c)
          (unmark c (shift a c has x (bool_or i (final c r)) r))
          (unmark c r)
          (λq. Star c q)
          (shift_keeps a c has x r (bool_or i (final c r)))
  }

theorem start_keeps (c : Type) (r : Regex c) : Equal (Regex c) (unmark c (start c r)) r =
  match r {
    Fail ↦ Proved;
    Eps ↦ Proved;
    Sym s ↦ Refl;
    Alt p q ↦
      cong2
        (Regex c)
        (Regex c)
        (Regex c)
        (λy. λz. Alt c y z)
        (unmark c (start c p))
        p
        (unmark c (start c q))
        q
        (start_keeps c p)
        (start_keeps c q);
    Cat p q ↦
      cong2
        (Regex c)
        (Regex c)
        (Regex c)
        (λy. λz. Cat c y z)
        (unmark c (start c p))
        p
        (unmark c (start c q))
        q
        (start_keeps c p)
        (start_keeps c q);
    Star p ↦ cong (Regex c) (Regex c) (unmark c (start c p)) p (λz. Star c z) (start_keeps c p)
  }

fn clean (c : Type) (m : Marked c) : Marked c =
  match m {
    MFail ↦ MFail c;
    MEps ↦ MEps c;
    MSym b s ↦ MSym c b s;
    MAlt _ _ l r ↦ m_alt c (clean c l) (clean c r);
    MCat _ _ l r ↦ m_cat c (clean c l) (clean c r);
    MStar _ r ↦ m_star c (clean c r)
  }

theorem shift_clean
      (a : Type) (c : Type) (has : c → a → Bool) (x : a) (m : Marked c)
    : (i : Bool) → Equal (Marked c) (clean c (shift a c has x i m)) (shift a c has x i m) =
  match m {
    MFail ↦ λi. Proved;
    MEps ↦ λi. Proved;
    MSym b s ↦ λi. Refl;
    MAlt e f l r ↦
      λi.
        cong2
          (Marked c)
          (Marked c)
          (Marked c)
          (m_alt c)
          (clean c (shift a c has x i l))
          (shift a c has x i l)
          (clean c (shift a c has x i r))
          (shift a c has x i r)
          (shift_clean a c has x l i)
          (shift_clean a c has x r i);
    MCat e f l r ↦
      λi.
        cong2
          (Marked c)
          (Marked c)
          (Marked c)
          (m_cat c)
          (clean c (shift a c has x i l))
          (shift a c has x i l)
          (clean c (shift a c has x (bool_or (bool_and i (empty c l)) (final c l)) r))
          (shift a c has x (bool_or (bool_and i (empty c l)) (final c l)) r)
          (shift_clean a c has x l i)
          (shift_clean a c has x r (bool_or (bool_and i (empty c l)) (final c l)));
    MStar f r ↦
      λi.
        cong
          (Marked c)
          (Marked c)
          (clean c (shift a c has x (bool_or i (final c r)) r))
          (shift a c has x (bool_or i (final c r)) r)
          (m_star c)
          (shift_clean a c has x r (bool_or i (final c r)))
  }

theorem start_clean
      (c : Type) (r : Regex c)
    : Equal (Marked c) (clean c (start c r)) (start c r) =
  match r {
    Fail ↦ Proved;
    Eps ↦ Proved;
    Sym s ↦ Refl;
    Alt p q ↦
      cong2
        (Marked c)
        (Marked c)
        (Marked c)
        (m_alt c)
        (clean c (start c p))
        (start c p)
        (clean c (start c q))
        (start c q)
        (start_clean c p)
        (start_clean c q);
    Cat p q ↦
      cong2
        (Marked c)
        (Marked c)
        (Marked c)
        (m_cat c)
        (clean c (start c p))
        (start c p)
        (clean c (start c q))
        (start c q)
        (start_clean c p)
        (start_clean c q);
    Star p ↦
      cong (Marked c) (Marked c) (clean c (start c p)) (start c p) (m_star c) (start_clean c p)
  }
```

### Meaning of marked state

The residual predicate describes how a match already in progress can finish.
`reach` also permits a fresh match when the entry bit is set. The empty-word
lemmas recover the two Boolean summaries from these meanings in both
directions.

```ken
fn residual (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c) : List a → Omega =
  match m {
    MFail ↦ λw. Bottom;
    MEps ↦ λw. Bottom;
    MSym b s ↦ λw. (‖ And (Equal Bool b True) (Equal (List a) w (Nil a)) ‖);
    MAlt _ _ l r ↦ λw. (‖ Or (residual a c has l w) (residual a c has r w) ‖);
    MCat _ _ l r ↦
      λw.
        (‖ Or
          (‖ Split a (residual a c has l) (regex_lang a c has (unmark c r)) w ‖)
          (residual a c has r w) ‖);
    MStar _ r ↦
      λw. (‖ Split a (residual a c has r) (many a (regex_lang a c has (unmark c r))) w ‖)
  }

fn reach
      (a : Type) (c : Type) (has : c → a → Bool) (i : Bool) (m : Marked c) (w : List a)
    : Omega =
  (‖ Or
    (residual a c has m w)
    (‖ And (Equal Bool i True) (regex_lang a c has (unmark c m) w) ‖) ‖)

theorem reach_mark
      (a : Type) (c : Type) (has : c → a → Bool) (i : Bool) (m : Marked c) (w : List a)
    : residual a c has m w → reach a c has i m w =
  in_left
    (residual a c has m w)
    (‖ And (Equal Bool i True) (regex_lang a c has (unmark c m) w) ‖)

theorem reach_enter
      (a : Type) (c : Type) (has : c → a → Bool) (i : Bool) (m : Marked c) (w : List a)
    : Equal Bool i True → regex_lang a c has (unmark c m) w → reach a c has i m w =
  λhi.
    λh.
      in_right
        (residual a c has m w)
        (‖ And (Equal Bool i True) (regex_lang a c has (unmark c m) w) ‖)
        (in_both (Equal Bool i True) (regex_lang a c has (unmark c m) w) hi h)

theorem use_reach
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (i : Bool)
      (m : Marked c)
      (w : List a)
      (g : Omega)
    : reach a c has i m w
      → (residual a c has m w → g)
      → (Equal Bool i True → regex_lang a c has (unmark c m) w → g)
      → g =
  λh.
    λf.
      λk.
        use_or
          (residual a c has m w)
          (‖ And (Equal Bool i True) (regex_lang a c has (unmark c m) w) ‖)
          g
          h
          f
          (λb. use_and (Equal Bool i True) (regex_lang a c has (unmark c m) w) g b k)

theorem empty_sound
      (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c)
    : Equal Bool (empty c (clean c m)) True
      → regex_lang a c has (unmark c (clean c m)) (Nil a) =
  match m {
    MFail ↦ λh. absurd h;
    MEps ↦ λh. Proved;
    MSym b s ↦ λh. absurd h;
    MAlt e f l r ↦
      λh.
        or_cases
          (empty c (clean c l))
          (empty c (clean c r))
          (regex_lang a c has (unmark c (clean c (MAlt c e f l r))) (Nil a))
          h
          (λp.
            in_left
              (regex_lang a c has (unmark c (clean c l)) (Nil a))
              (regex_lang a c has (unmark c (clean c r)) (Nil a))
              (empty_sound a c has l p))
          (λp.
            in_right
              (regex_lang a c has (unmark c (clean c l)) (Nil a))
              (regex_lang a c has (unmark c (clean c r)) (Nil a))
              (empty_sound a c has r p));
    MCat e f l r ↦
      λh.
        and_cases
          (empty c (clean c l))
          (empty c (clean c r))
          (regex_lang a c has (unmark c (clean c (MCat c e f l r))) (Nil a))
          h
          (λp.
            λq.
              in_split
                a
                (regex_lang a c has (unmark c (clean c l)))
                (regex_lang a c has (unmark c (clean c r)))
                (Nil a)
                (Nil a)
                (Nil a)
                Proved
                (empty_sound a c has l p)
                (empty_sound a c has r q));
    MStar f r ↦
      λh.
        trunc_intro
          (MkPieces
            a
            (regex_lang a c has (unmark c (clean c r)))
            (Nil a)
            (Nil (List a))
            Proved
            Proved)
  }

theorem append_nil_left
      (a : Type) (u : List a) (v : List a)
    : Equal (List a) (list_append a u v) (Nil a) → Equal (List a) u (Nil a) =
  match u {
    Nil ↦ λe. Proved;
    Cons y ys ↦ λe. absurd e
  }

theorem append_nil_right
      (a : Type) (u : List a) (v : List a)
    : Equal (List a) (list_append a u v) (Nil a) → Equal (List a) v (Nil a) =
  match u {
    Nil ↦ λe. e;
    Cons y ys ↦ λe. absurd e
  }

theorem empty_complete
      (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c)
    : regex_lang a c has (unmark c (clean c m)) (Nil a)
      → Equal Bool (empty c (clean c m)) True =
  match m {
    MFail ↦ λh. absurd h;
    MEps ↦ λh. Proved;
    MSym b s ↦ λh. absurd h;
    MAlt e f l r ↦
      λh.
        use_or
          (regex_lang a c has (unmark c (clean c l)) (Nil a))
          (regex_lang a c has (unmark c (clean c r)) (Nil a))
          (Equal Bool (empty c (clean c (MAlt c e f l r))) True)
          h
          (λp. or_left (empty c (clean c l)) (empty c (clean c r)) (empty_complete a c has l p))
          (λp.
            or_right (empty c (clean c l)) (empty c (clean c r)) (empty_complete a c has r p));
    MCat e f l r ↦
      λh.
        use_split
          a
          (regex_lang a c has (unmark c (clean c l)))
          (regex_lang a c has (unmark c (clean c r)))
          (Nil a)
          (Equal Bool (empty c (clean c (MCat c e f l r))) True)
          h
          (λu.
            λv.
              λe2.
                λp.
                  λq.
                    and_true
                      (empty c (clean c l))
                      (empty c (clean c r))
                      (empty_complete
                        a
                        c
                        has
                        l
                        (carry
                          (List a)
                          (regex_lang a c has (unmark c (clean c l)))
                          u
                          (Nil a)
                          (append_nil_left a u v e2)
                          p))
                      (empty_complete
                        a
                        c
                        has
                        r
                        (carry
                          (List a)
                          (regex_lang a c has (unmark c (clean c r)))
                          v
                          (Nil a)
                          (append_nil_right a u v e2)
                          q)));
    MStar f r ↦ λh. Proved
  }

theorem final_sound
      (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c)
    : Equal Bool (final c (clean c m)) True → residual a c has (clean c m) (Nil a) =
  match m {
    MFail ↦ λh. absurd h;
    MEps ↦ λh. absurd h;
    MSym b s ↦ λh. in_both (Equal Bool b True) (Equal (List a) (Nil a) (Nil a)) h Proved;
    MAlt e f l r ↦
      λh.
        or_cases
          (final c (clean c l))
          (final c (clean c r))
          (residual a c has (clean c (MAlt c e f l r)) (Nil a))
          h
          (λp.
            in_left
              (residual a c has (clean c l) (Nil a))
              (residual a c has (clean c r) (Nil a))
              (final_sound a c has l p))
          (λp.
            in_right
              (residual a c has (clean c l) (Nil a))
              (residual a c has (clean c r) (Nil a))
              (final_sound a c has r p));
    MCat e f l r ↦
      λh.
        or_cases
          (bool_and (final c (clean c l)) (empty c (clean c r)))
          (final c (clean c r))
          (residual a c has (clean c (MCat c e f l r)) (Nil a))
          h
          (λb.
            and_cases
              (final c (clean c l))
              (empty c (clean c r))
              (residual a c has (clean c (MCat c e f l r)) (Nil a))
              b
              (λp.
                λq.
                  in_left
                    (‖ Split
                      a
                      (residual a c has (clean c l))
                      (regex_lang a c has (unmark c (clean c r)))
                      (Nil a) ‖)
                    (residual a c has (clean c r) (Nil a))
                    (in_split
                      a
                      (residual a c has (clean c l))
                      (regex_lang a c has (unmark c (clean c r)))
                      (Nil a)
                      (Nil a)
                      (Nil a)
                      Proved
                      (final_sound a c has l p)
                      (empty_sound a c has r q))))
          (λp.
            in_right
              (‖ Split
                a
                (residual a c has (clean c l))
                (regex_lang a c has (unmark c (clean c r)))
                (Nil a) ‖)
              (residual a c has (clean c r) (Nil a))
              (final_sound a c has r p));
    MStar f r ↦
      λh.
        in_split
          a
          (residual a c has (clean c r))
          (many a (regex_lang a c has (unmark c (clean c r))))
          (Nil a)
          (Nil a)
          (Nil a)
          Proved
          (final_sound a c has r h)
          (trunc_intro
            (MkPieces
              a
              (regex_lang a c has (unmark c (clean c r)))
              (Nil a)
              (Nil (List a))
              Proved
              Proved))
  }

theorem final_complete
      (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c)
    : residual a c has (clean c m) (Nil a) → Equal Bool (final c (clean c m)) True =
  match m {
    MFail ↦ λh. absurd h;
    MEps ↦ λh. absurd h;
    MSym b s ↦
      λh.
        use_and
          (Equal Bool b True)
          (Equal (List a) (Nil a) (Nil a))
          (Equal Bool b True)
          h
          (λp. λq. p);
    MAlt e f l r ↦
      λh.
        use_or
          (residual a c has (clean c l) (Nil a))
          (residual a c has (clean c r) (Nil a))
          (Equal Bool (final c (clean c (MAlt c e f l r))) True)
          h
          (λp. or_left (final c (clean c l)) (final c (clean c r)) (final_complete a c has l p))
          (λp.
            or_right (final c (clean c l)) (final c (clean c r)) (final_complete a c has r p));
    MCat e f l r ↦
      λh.
        use_or
          (‖ Split
            a
            (residual a c has (clean c l))
            (regex_lang a c has (unmark c (clean c r)))
            (Nil a) ‖)
          (residual a c has (clean c r) (Nil a))
          (Equal Bool (final c (clean c (MCat c e f l r))) True)
          h
          (λs.
            use_split
              a
              (residual a c has (clean c l))
              (regex_lang a c has (unmark c (clean c r)))
              (Nil a)
              (Equal Bool (final c (clean c (MCat c e f l r))) True)
              s
              (λu.
                λv.
                  λe2.
                    λp.
                      λq.
                        or_left
                          (bool_and (final c (clean c l)) (empty c (clean c r)))
                          (final c (clean c r))
                          (and_true
                            (final c (clean c l))
                            (empty c (clean c r))
                            (final_complete
                              a
                              c
                              has
                              l
                              (carry
                                (List a)
                                (residual a c has (clean c l))
                                u
                                (Nil a)
                                (append_nil_left a u v e2)
                                p))
                            (empty_complete
                              a
                              c
                              has
                              r
                              (carry
                                (List a)
                                (regex_lang a c has (unmark c (clean c r)))
                                v
                                (Nil a)
                                (append_nil_right a u v e2)
                                q)))))
          (λp.
            or_right
              (bool_and (final c (clean c l)) (empty c (clean c r)))
              (final c (clean c r))
              (final_complete a c has r p));
    MStar f r ↦
      λh.
        use_split
          a
          (residual a c has (clean c r))
          (many a (regex_lang a c has (unmark c (clean c r))))
          (Nil a)
          (Equal Bool (final c (clean c (MStar c f r))) True)
          h
          (λu.
            λv.
              λe2.
                λp.
                  λq.
                    final_complete
                      a
                      c
                      has
                      r
                      (carry
                        (List a)
                        (residual a c has (clean c r))
                        u
                        (Nil a)
                        (append_nil_left a u v e2)
                        p))
  }
```

### Single-symbol correctness

The step proofs transport that residual meaning across one input symbol.
In a concatenation the right side can start after a left match or through
an empty left side. In a star the child can restart after a completed piece.

```ken
theorem shift_sound
      (a : Type) (c : Type) (has : c → a → Bool) (x : a) (m : Marked c)
    : (i : Bool)
      → (w : List a)
      → residual a c has (shift a c has x i (clean c m)) w
      → reach a c has i (clean c m) (Cons a x w) =
  match m {
    MFail ↦ λi. λw. λh. absurd h;
    MEps ↦ λi. λw. λh. absurd h;
    MSym b s ↦
      λi.
        λw.
          λh.
            use_and
              (Equal Bool (bool_and i (has s x)) True)
              (Equal (List a) w (Nil a))
              (reach a c has i (MSym c b s) (Cons a x w))
              h
              (λp.
                λq.
                  and_cases
                    i
                    (has s x)
                    (reach a c has i (MSym c b s) (Cons a x w))
                    p
                    (λhi.
                      λhs.
                        reach_enter
                          a
                          c
                          has
                          i
                          (MSym c b s)
                          (Cons a x w)
                          hi
                          (in_both
                            (Equal Bool (has s x) True)
                            (Equal (List a) w (Nil a))
                            hs
                            q)));
    MAlt e f l r ↦
      λi.
        λw.
          λh.
            use_or
              (residual a c has (shift a c has x i (clean c l)) w)
              (residual a c has (shift a c has x i (clean c r)) w)
              (reach a c has i (clean c (MAlt c e f l r)) (Cons a x w))
              h
              (λp.
                use_reach
                  a
                  c
                  has
                  i
                  (clean c l)
                  (Cons a x w)
                  (reach a c has i (clean c (MAlt c e f l r)) (Cons a x w))
                  (shift_sound a c has x l i w p)
                  (λk.
                    reach_mark
                      a
                      c
                      has
                      i
                      (clean c (MAlt c e f l r))
                      (Cons a x w)
                      (in_left
                        (residual a c has (clean c l) (Cons a x w))
                        (residual a c has (clean c r) (Cons a x w))
                        k))
                  (λhi.
                    λk.
                      reach_enter
                        a
                        c
                        has
                        i
                        (clean c (MAlt c e f l r))
                        (Cons a x w)
                        hi
                        (in_left
                          (regex_lang a c has (unmark c (clean c l)) (Cons a x w))
                          (regex_lang a c has (unmark c (clean c r)) (Cons a x w))
                          k)))
              (λp.
                use_reach
                  a
                  c
                  has
                  i
                  (clean c r)
                  (Cons a x w)
                  (reach a c has i (clean c (MAlt c e f l r)) (Cons a x w))
                  (shift_sound a c has x r i w p)
                  (λk.
                    reach_mark
                      a
                      c
                      has
                      i
                      (clean c (MAlt c e f l r))
                      (Cons a x w)
                      (in_right
                        (residual a c has (clean c l) (Cons a x w))
                        (residual a c has (clean c r) (Cons a x w))
                        k))
                  (λhi.
                    λk.
                      reach_enter
                        a
                        c
                        has
                        i
                        (clean c (MAlt c e f l r))
                        (Cons a x w)
                        hi
                        (in_right
                          (regex_lang a c has (unmark c (clean c l)) (Cons a x w))
                          (regex_lang a c has (unmark c (clean c r)) (Cons a x w))
                          k)));
    MCat e f l r ↦
      λi.
        λw.
          λh.
            cat_sound
              a
              c
              has
              x
              (clean c l)
              (clean c r)
              i
              w
              (λj. λu. shift_sound a c has x l j u)
              (λj. λu. shift_sound a c has x r j u)
              (empty_sound a c has l)
              (final_sound a c has l)
              h;
    MStar f r ↦
      λi.
        λw.
          λh.
            star_sound
              a
              c
              has
              x
              (clean c r)
              i
              w
              (λj. λu. shift_sound a c has x r j u)
              (final_sound a c has r)
              h
  }

fn enter (c : Type) (i : Bool) (l : Marked c) : Bool =
  bool_or (bool_and i (empty c l)) (final c l)

theorem cat_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (l : Marked c)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (ihl : (j : Bool)
        → (u : List a)
        → residual
        a
        c
        has
        (shift a c has x j l)
        u
        → reach
        a
        c
        has
        j
        l
        (Cons a x u))
      (ihr : (j : Bool)
        → (u : List a)
        → residual
        a
        c
        has
        (shift a c has x j r)
        u
        → reach
        a
        c
        has
        j
        r
        (Cons a x u))
      (nul : Equal Bool (empty c l) True → regex_lang a c has (unmark c l) (Nil a))
      (fin : Equal Bool (final c l) True → residual a c has l (Nil a))
    : residual a c has (shift a c has x i (m_cat c l r)) w
      → reach a c has i (m_cat c l r) (Cons a x w) =
  λh.
    use_or
      (‖ Split
        a
        (residual a c has (shift a c has x i l))
        (regex_lang a c has (unmark c (shift a c has x (enter c i l) r)))
        w ‖)
      (residual a c has (shift a c has x (enter c i l) r) w)
      (reach a c has i (m_cat c l r) (Cons a x w))
      h
      (λs.
        use_split
          a
          (residual a c has (shift a c has x i l))
          (regex_lang a c has (unmark c (shift a c has x (enter c i l) r)))
          w
          (reach a c has i (m_cat c l r) (Cons a x w))
          s
          (λu.
            λv.
              λe.
                λp.
                  λq0.
                    use_reach
                      a
                      c
                      has
                      i
                      l
                      (Cons a x u)
                      (reach a c has i (m_cat c l r) (Cons a x w))
                      (ihl i u p)
                      (λk.
                        reach_mark
                          a
                          c
                          has
                          i
                          (m_cat c l r)
                          (Cons a x w)
                          (in_left
                            (‖ Split
                              a
                              (residual a c has l)
                              (regex_lang a c has (unmark c r))
                              (Cons a x w) ‖)
                            (residual a c has r (Cons a x w))
                            (in_split
                              a
                              (residual a c has l)
                              (regex_lang a c has (unmark c r))
                              (Cons a x w)
                              (Cons a x u)
                              v
                              (cong (List a) (List a) (list_append a u v) w (λz. Cons a x z) e)
                              k
                              (same_lang a c has x r (enter c i l) v q0))))
                      (λhi.
                        λk.
                          reach_enter
                            a
                            c
                            has
                            i
                            (m_cat c l r)
                            (Cons a x w)
                            hi
                            (in_split
                              a
                              (regex_lang a c has (unmark c l))
                              (regex_lang a c has (unmark c r))
                              (Cons a x w)
                              (Cons a x u)
                              v
                              (cong (List a) (List a) (list_append a u v) w (λz. Cons a x z) e)
                              k
                              (same_lang a c has x r (enter c i l) v q0)))))
      (λp.
        use_reach
          a
          c
          has
          (enter c i l)
          r
          (Cons a x w)
          (reach a c has i (m_cat c l r) (Cons a x w))
          (ihr (enter c i l) w p)
          (λk.
            reach_mark
              a
              c
              has
              i
              (m_cat c l r)
              (Cons a x w)
              (in_right
                (‖ Split
                  a
                  (residual a c has l)
                  (regex_lang a c has (unmark c r))
                  (Cons a x w) ‖)
                (residual a c has r (Cons a x w))
                k))
          (λhj.
            λk.
              or_cases
                (bool_and i (empty c l))
                (final c l)
                (reach a c has i (m_cat c l r) (Cons a x w))
                hj
                (λb.
                  and_cases
                    i
                    (empty c l)
                    (reach a c has i (m_cat c l r) (Cons a x w))
                    b
                    (λhi.
                      λhe.
                        reach_enter
                          a
                          c
                          has
                          i
                          (m_cat c l r)
                          (Cons a x w)
                          hi
                          (in_split
                            a
                            (regex_lang a c has (unmark c l))
                            (regex_lang a c has (unmark c r))
                            (Cons a x w)
                            (Nil a)
                            (Cons a x w)
                            Refl
                            (nul he)
                            k)))
                (λhf.
                  reach_mark
                    a
                    c
                    has
                    i
                    (m_cat c l r)
                    (Cons a x w)
                    (in_left
                      (‖ Split
                        a
                        (residual a c has l)
                        (regex_lang a c has (unmark c r))
                        (Cons a x w) ‖)
                      (residual a c has r (Cons a x w))
                      (in_split
                        a
                        (residual a c has l)
                        (regex_lang a c has (unmark c r))
                        (Cons a x w)
                        (Nil a)
                        (Cons a x w)
                        Refl
                        (fin hf)
                        k)))))

theorem same_lang
      (a : Type) (c : Type) (has : c → a → Bool) (x : a) (m : Marked c) (i : Bool) (w : List a)
    : regex_lang a c has (unmark c (shift a c has x i m)) w
      → regex_lang a c has (unmark c m) w =
  carry
    (Regex c)
    (λr. regex_lang a c has r w)
    (unmark c (shift a c has x i m))
    (unmark c m)
    (shift_keeps a c has x m i)

theorem lang_same
      (a : Type) (c : Type) (has : c → a → Bool) (x : a) (m : Marked c) (i : Bool) (w : List a)
    : regex_lang a c has (unmark c m) w
      → regex_lang a c has (unmark c (shift a c has x i m)) w =
  carry
    (Regex c)
    (λr. regex_lang a c has r w)
    (unmark c m)
    (unmark c (shift a c has x i m))
    (sym (Regex c) (unmark c (shift a c has x i m)) (unmark c m) (shift_keeps a c has x m i))

fn again (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c) : List a → Omega =
  many a (regex_lang a c has (unmark c m))

theorem star_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (ih : (j : Bool)
        → (u : List a)
        → residual
        a
        c
        has
        (shift a c has x j r)
        u
        → reach
        a
        c
        has
        j
        r
        (Cons a x u))
      (fin : Equal Bool (final c r) True → residual a c has r (Nil a))
    : residual a c has (shift a c has x i (m_star c r)) w
      → reach a c has i (m_star c r) (Cons a x w) =
  λh.
    use_split
      a
      (residual a c has (shift a c has x (bool_or i (final c r)) r))
      (again a c has (shift a c has x (bool_or i (final c r)) r))
      w
      (reach a c has i (m_star c r) (Cons a x w))
      h
      (λu.
        λv.
          λe.
            λp.
              λq0.
                star_step
                  a
                  c
                  has
                  x
                  r
                  i
                  w
                  u
                  v
                  e
                  fin
                  (carry
                    (Regex c)
                    (λz. many a (regex_lang a c has z) v)
                    (unmark c (shift a c has x (bool_or i (final c r)) r))
                    (unmark c r)
                    (shift_keeps a c has x r (bool_or i (final c r)))
                    q0)
                  (ih (bool_or i (final c r)) u p))

theorem star_step
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (u : List a)
      (v : List a)
      (e : Equal (List a) (list_append a u v) w)
      (fin : Equal Bool (final c r) True → residual a c has r (Nil a))
      (q : again a c has r v)
    : reach a c has (bool_or i (final c r)) r (Cons a x u)
      → reach a c has i (m_star c r) (Cons a x w) =
  λh.
    use_reach
      a
      c
      has
      (bool_or i (final c r))
      r
      (Cons a x u)
      (reach a c has i (m_star c r) (Cons a x w))
      h
      (λk.
        reach_mark
          a
          c
          has
          i
          (m_star c r)
          (Cons a x w)
          (in_split
            a
            (residual a c has r)
            (again a c has r)
            (Cons a x w)
            (Cons a x u)
            v
            (cong (List a) (List a) (list_append a u v) w (λz. Cons a x z) e)
            k
            q))
      (λhj.
        λk.
          or_cases
            i
            (final c r)
            (reach a c has i (m_star c r) (Cons a x w))
            hj
            (λhi.
              reach_enter
                a
                c
                has
                i
                (m_star c r)
                (Cons a x w)
                hi
                (many_cons
                  a
                  (regex_lang a c has (unmark c r))
                  (Cons a x u)
                  v
                  (Cons a x w)
                  (cong (List a) (List a) (list_append a u v) w (λz. Cons a x z) e)
                  k
                  q))
            (λhf.
              reach_mark
                a
                c
                has
                i
                (m_star c r)
                (Cons a x w)
                (in_split
                  a
                  (residual a c has r)
                  (again a c has r)
                  (Cons a x w)
                  (Nil a)
                  (Cons a x w)
                  Refl
                  (fin hf)
                  (many_cons
                    a
                    (regex_lang a c has (unmark c r))
                    (Cons a x u)
                    v
                    (Cons a x w)
                    (cong (List a) (List a) (list_append a u v) w (λz. Cons a x z) e)
                    k
                    q))))

theorem shift_complete
      (a : Type) (c : Type) (has : c → a → Bool) (x : a) (m : Marked c)
    : (i : Bool)
      → (w : List a)
      → reach a c has i (clean c m) (Cons a x w)
      → residual a c has (shift a c has x i (clean c m)) w =
  match m {
    MFail ↦
      λi. λw. λh. use_reach a c has i (MFail c) (Cons a x w) Bottom h (λk. k) (λhi. λk. k);
    MEps ↦
      λi.
        λw. λh. use_reach a c has i (MEps c) (Cons a x w) Bottom h (λk. k) (λhi. λk. absurd k);
    MSym b s ↦
      λi.
        λw.
          λh.
            use_reach
              a
              c
              has
              i
              (MSym c b s)
              (Cons a x w)
              (residual a c has (shift a c has x i (MSym c b s)) w)
              h
              (λk.
                use_and
                  (Equal Bool b True)
                  (Equal (List a) (Cons a x w) (Nil a))
                  (residual a c has (shift a c has x i (MSym c b s)) w)
                  k
                  (λp. λq. absurd q))
              (λhi.
                λk.
                  use_and
                    (Equal Bool (has s x) True)
                    (Equal (List a) w (Nil a))
                    (residual a c has (shift a c has x i (MSym c b s)) w)
                    k
                    (λp.
                      λq.
                        in_both
                          (Equal Bool (bool_and i (has s x)) True)
                          (Equal (List a) w (Nil a))
                          (and_true i (has s x) hi p)
                          q));
    MAlt e f l r ↦
      λi.
        λw.
          λh.
            use_reach
              a
              c
              has
              i
              (clean c (MAlt c e f l r))
              (Cons a x w)
              (residual a c has (shift a c has x i (clean c (MAlt c e f l r))) w)
              h
              (λk.
                use_or
                  (residual a c has (clean c l) (Cons a x w))
                  (residual a c has (clean c r) (Cons a x w))
                  (residual a c has (shift a c has x i (clean c (MAlt c e f l r))) w)
                  k
                  (λp.
                    in_left
                      (residual a c has (shift a c has x i (clean c l)) w)
                      (residual a c has (shift a c has x i (clean c r)) w)
                      (shift_complete
                        a
                        c
                        has
                        x
                        l
                        i
                        w
                        (reach_mark a c has i (clean c l) (Cons a x w) p)))
                  (λp.
                    in_right
                      (residual a c has (shift a c has x i (clean c l)) w)
                      (residual a c has (shift a c has x i (clean c r)) w)
                      (shift_complete
                        a
                        c
                        has
                        x
                        r
                        i
                        w
                        (reach_mark a c has i (clean c r) (Cons a x w) p))))
              (λhi.
                λk.
                  use_or
                    (regex_lang a c has (unmark c (clean c l)) (Cons a x w))
                    (regex_lang a c has (unmark c (clean c r)) (Cons a x w))
                    (residual a c has (shift a c has x i (clean c (MAlt c e f l r))) w)
                    k
                    (λp.
                      in_left
                        (residual a c has (shift a c has x i (clean c l)) w)
                        (residual a c has (shift a c has x i (clean c r)) w)
                        (shift_complete
                          a
                          c
                          has
                          x
                          l
                          i
                          w
                          (reach_enter a c has i (clean c l) (Cons a x w) hi p)))
                    (λp.
                      in_right
                        (residual a c has (shift a c has x i (clean c l)) w)
                        (residual a c has (shift a c has x i (clean c r)) w)
                        (shift_complete
                          a
                          c
                          has
                          x
                          r
                          i
                          w
                          (reach_enter a c has i (clean c r) (Cons a x w) hi p))));
    MCat e f l r ↦
      λi.
        λw.
          λh.
            cat_complete
              a
              c
              has
              x
              (clean c l)
              (clean c r)
              i
              w
              (λj. λu. shift_complete a c has x l j u)
              (λj. λu. shift_complete a c has x r j u)
              (empty_complete a c has l)
              (final_complete a c has l)
              h;
    MStar f r ↦
      λi.
        λw.
          λh.
            star_complete
              a
              c
              has
              x
              (clean c r)
              i
              w
              (λj. λu. shift_complete a c has x r j u)
              (final_complete a c has r)
              h
  }

theorem cat_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (l : Marked c)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (ihl : (j : Bool)
        → (u : List a)
        → reach
        a
        c
        has
        j
        l
        (Cons a x u)
        → residual
        a
        c
        has
        (shift a c has x j l)
        u)
      (ihr : (j : Bool)
        → (u : List a)
        → reach
        a
        c
        has
        j
        r
        (Cons a x u)
        → residual
        a
        c
        has
        (shift a c has x j r)
        u)
      (nul : regex_lang a c has (unmark c l) (Nil a) → Equal Bool (empty c l) True)
      (fin : residual a c has l (Nil a) → Equal Bool (final c l) True)
    : reach a c has i (m_cat c l r) (Cons a x w)
      → residual a c has (shift a c has x i (m_cat c l r)) w =
  λh.
    use_reach
      a
      c
      has
      i
      (m_cat c l r)
      (Cons a x w)
      (residual a c has (shift a c has x i (m_cat c l r)) w)
      h
      (λk.
        use_or
          (‖ Split a (residual a c has l) (regex_lang a c has (unmark c r)) (Cons a x w) ‖)
          (residual a c has r (Cons a x w))
          (residual a c has (shift a c has x i (m_cat c l r)) w)
          k
          (λs.
            cat_enter
              a
              c
              has
              x
              l
              r
              i
              w
              (residual a c has l)
              ihr
              (λp. or_right (bool_and i (empty c l)) (final c l) (fin p))
              (λu. λp. ihl i u (reach_mark a c has i l (Cons a x u) p))
              s)
          (λp.
            cat_right
              a
              c
              has
              x
              l
              r
              i
              w
              (ihr (enter c i l) w (reach_mark a c has (enter c i l) r (Cons a x w) p))))
      (λhi.
        λs.
          cat_enter
            a
            c
            has
            x
            l
            r
            i
            w
            (regex_lang a c has (unmark c l))
            ihr
            (λp.
              or_left (bool_and i (empty c l)) (final c l) (and_true i (empty c l) hi (nul p)))
            (λu. λp. ihl i u (reach_enter a c has i l (Cons a x u) hi p))
            s)

theorem cat_right
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (l : Marked c)
      (r : Marked c)
      (i : Bool)
      (w : List a)
    : residual a c has (shift a c has x (enter c i l) r) w
      → residual a c has (shift a c has x i (m_cat c l r)) w =
  in_right
    (‖ Split
      a
      (residual a c has (shift a c has x i l))
      (regex_lang a c has (unmark c (shift a c has x (enter c i l) r)))
      w ‖)
    (residual a c has (shift a c has x (enter c i l) r) w)

theorem cat_enter
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (l : Marked c)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (p : List a → Omega)
      (ihr : (j : Bool)
        → (u : List a)
        → reach
        a
        c
        has
        j
        r
        (Cons a x u)
        → residual
        a
        c
        has
        (shift a c has x j r)
        u)
      (atend : p (Nil a) → Equal Bool (enter c i l) True)
      (inside : (u : List a) → p (Cons a x u) → residual a c has (shift a c has x i l) u)
    : (‖ Split a p (regex_lang a c has (unmark c r)) (Cons a x w) ‖)
      → residual a c has (shift a c has x i (m_cat c l r)) w =
  λs.
    use_split
      a
      p
      (regex_lang a c has (unmark c r))
      (Cons a x w)
      (residual a c has (shift a c has x i (m_cat c l r)) w)
      s
      (λu.
        λv.
          λe.
            λhp.
              λhq.
                use_or
                  (‖ And (p (Nil a)) (regex_lang a c has (unmark c r) (Cons a x w)) ‖)
                  (‖ Split a (after a p x) (regex_lang a c has (unmark c r)) w ‖)
                  (residual a c has (shift a c has x i (m_cat c l r)) w)
                  (split_head a p (regex_lang a c has (unmark c r)) x w u v e hp hq)
                  (λb.
                    use_and
                      (p (Nil a))
                      (regex_lang a c has (unmark c r) (Cons a x w))
                      (residual a c has (shift a c has x i (m_cat c l r)) w)
                      b
                      (λhn.
                        λhr.
                          cat_right
                            a
                            c
                            has
                            x
                            l
                            r
                            i
                            w
                            (ihr
                              (enter c i l)
                              w
                              (reach_enter
                                a
                                c
                                has
                                (enter c i l)
                                r
                                (Cons a x w)
                                (atend hn)
                                hr))))
                  (λt.
                    use_split
                      a
                      (after a p x)
                      (regex_lang a c has (unmark c r))
                      w
                      (residual a c has (shift a c has x i (m_cat c l r)) w)
                      t
                      (λu2.
                        λv2.
                          λe2.
                            λhp2.
                              λhq2.
                                in_left
                                  (‖ Split
                                    a
                                    (residual a c has (shift a c has x i l))
                                    (regex_lang
                                      a
                                      c
                                      has
                                      (unmark c (shift a c has x (enter c i l) r)))
                                    w ‖)
                                  (residual a c has (shift a c has x (enter c i l) r) w)
                                  (in_split
                                    a
                                    (residual a c has (shift a c has x i l))
                                    (regex_lang
                                      a
                                      c
                                      has
                                      (unmark c (shift a c has x (enter c i l) r)))
                                    w
                                    u2
                                    v2
                                    e2
                                    (inside u2 hp2)
                                    (lang_same a c has x r (enter c i l) v2 hq2)))))

theorem star_into
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (p : List a → Omega)
      (inside : (u : List a)
        → p
        (Cons a x u)
        → residual
        a
        c
        has
        (shift a c has x (bool_or i (final c r)) r)
        u)
    : (‖ Split a (after a p x) (again a c has r) w ‖)
      → residual a c has (shift a c has x i (m_star c r)) w =
  λs.
    use_split
      a
      (after a p x)
      (again a c has r)
      w
      (residual a c has (shift a c has x i (m_star c r)) w)
      s
      (λu.
        λv.
          λe.
            λhp.
              λhq.
                in_split
                  a
                  (residual a c has (shift a c has x (bool_or i (final c r)) r))
                  (again a c has (shift a c has x (bool_or i (final c r)) r))
                  w
                  u
                  v
                  e
                  (inside u hp)
                  (carry
                    (Regex c)
                    (λz. many a (regex_lang a c has z) v)
                    (unmark c r)
                    (unmark c (shift a c has x (bool_or i (final c r)) r))
                    (sym
                      (Regex c)
                      (unmark c (shift a c has x (bool_or i (final c r)) r))
                      (unmark c r)
                      (shift_keeps a c has x r (bool_or i (final c r))))
                    hq))

theorem star_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (ih : (j : Bool)
        → (u : List a)
        → reach
        a
        c
        has
        j
        r
        (Cons a x u)
        → residual
        a
        c
        has
        (shift a c has x j r)
        u)
      (fin : residual a c has r (Nil a) → Equal Bool (final c r) True)
    : reach a c has i (m_star c r) (Cons a x w)
      → residual a c has (shift a c has x i (m_star c r)) w =
  λh.
    use_reach
      a
      c
      has
      i
      (m_star c r)
      (Cons a x w)
      (residual a c has (shift a c has x i (m_star c r)) w)
      h
      (λs.
        use_split
          a
          (residual a c has r)
          (again a c has r)
          (Cons a x w)
          (residual a c has (shift a c has x i (m_star c r)) w)
          s
          (λu.
            λv.
              λe.
                λhp.
                  λhq.
                    use_or
                      (‖ And (residual a c has r (Nil a)) (again a c has r (Cons a x w)) ‖)
                      (‖ Split a (after a (residual a c has r) x) (again a c has r) w ‖)
                      (residual a c has (shift a c has x i (m_star c r)) w)
                      (split_head a (residual a c has r) (again a c has r) x w u v e hp hq)
                      (λb.
                        use_and
                          (residual a c has r (Nil a))
                          (again a c has r (Cons a x w))
                          (residual a c has (shift a c has x i (m_star c r)) w)
                          b
                          (λhn.
                            λhm.
                              star_enter
                                a
                                c
                                has
                                x
                                r
                                i
                                w
                                ih
                                (or_right i (final c r) (fin hn))
                                hm))
                      (star_into
                        a
                        c
                        has
                        x
                        r
                        i
                        w
                        (residual a c has r)
                        (λu2.
                          λhp2.
                            ih
                              (bool_or i (final c r))
                              u2
                              (reach_mark
                                a
                                c
                                has
                                (bool_or i (final c r))
                                r
                                (Cons a x u2)
                                hp2)))))
      (λhi. λhm. star_enter a c has x r i w ih (or_left i (final c r) hi) hm)

theorem star_enter
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (r : Marked c)
      (i : Bool)
      (w : List a)
      (ih : (j : Bool)
        → (u : List a)
        → reach
        a
        c
        has
        j
        r
        (Cons a x u)
        → residual
        a
        c
        has
        (shift a c has x j r)
        u)
      (hj : Equal Bool (bool_or i (final c r)) True)
    : again a c has r (Cons a x w) → residual a c has (shift a c has x i (m_star c r)) w =
  λh.
    star_into
      a
      c
      has
      x
      r
      i
      w
      (regex_lang a c has (unmark c r))
      (λu.
        λhp.
          ih
            (bool_or i (final c r))
            u
            (reach_enter a c has (bool_or i (final c r)) r (Cons a x u) hj hp))
      (elim_trunc
        (‖ Split a (after a (regex_lang a c has (unmark c r)) x) (again a c has r) w ‖)
        (λps.
          match ps {
            MkPieces ws ec all ↦ many_head a (regex_lang a c has (unmark c r)) x w ws ec all
          })
        h)
```

### Whole-word laws

Induction on the word composes the step equivalence. The initial marks give
no residual match before the input starts.

```ken
theorem step_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (i : Bool)
      (m : Marked c)
      (ok : Equal (Marked c) (clean c m) m)
      (w : List a)
    : residual a c has (shift a c has x i m) w → reach a c has i m (Cons a x w) =
  carry
    (Marked c)
    (λz. residual a c has (shift a c has x i z) w → reach a c has i z (Cons a x w))
    (clean c m)
    m
    ok
    (shift_sound a c has x m i w)

theorem step_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (x : a)
      (i : Bool)
      (m : Marked c)
      (ok : Equal (Marked c) (clean c m) m)
      (w : List a)
    : reach a c has i m (Cons a x w) → residual a c has (shift a c has x i m) w =
  carry
    (Marked c)
    (λz. reach a c has i z (Cons a x w) → residual a c has (shift a c has x i z) w)
    (clean c m)
    m
    ok
    (shift_complete a c has x m i w)

theorem end_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (ok : Equal (Marked c) (clean c m) m)
    : Equal Bool (final c m) True → residual a c has m (Nil a) =
  carry
    (Marked c)
    (λz. Equal Bool (final c z) True → residual a c has z (Nil a))
    (clean c m)
    m
    ok
    (final_sound a c has m)

theorem end_complete
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (ok : Equal (Marked c) (clean c m) m)
    : residual a c has m (Nil a) → Equal Bool (final c m) True =
  carry
    (Marked c)
    (λz. residual a c has z (Nil a) → Equal Bool (final c z) True)
    (clean c m)
    m
    ok
    (final_complete a c has m)

theorem run_sound
      (a : Type) (c : Type) (has : c → a → Bool) (w : List a)
    : (m : Marked c)
      → Equal (Marked c) (clean c m) m
      → Equal Bool (run a c has m w) True
      → residual a c has m w =
  match w {
    Nil ↦ λm. λok. end_sound a c has m ok;
    Cons x rest ↦
      λm.
        λok.
          λh.
            use_reach
              a
              c
              has
              False
              m
              (Cons a x rest)
              (residual a c has m (Cons a x rest))
              (step_sound
                a
                c
                has
                x
                False
                m
                ok
                rest
                (run_sound
                  a
                  c
                  has
                  rest
                  (shift a c has x False m)
                  (shift_clean a c has x m False)
                  h))
              (λk. k)
              (λhi. λk. absurd hi)
  }

theorem run_complete
      (a : Type) (c : Type) (has : c → a → Bool) (w : List a)
    : (m : Marked c)
      → Equal (Marked c) (clean c m) m
      → residual a c has m w
      → Equal Bool (run a c has m w) True =
  match w {
    Nil ↦ λm. λok. end_complete a c has m ok;
    Cons x rest ↦
      λm.
        λok.
          λh.
            run_complete
              a
              c
              has
              rest
              (shift a c has x False m)
              (shift_clean a c has x m False)
              (step_complete
                a
                c
                has
                x
                False
                m
                ok
                rest
                (reach_mark a c has False m (Cons a x rest) h))
  }

theorem start_quiet
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c)
    : (w : List a) → residual a c has (start c r) w → Bottom =
  match r {
    Fail ↦ λw. λh. h;
    Eps ↦ λw. λh. h;
    Sym s ↦
      λw.
        λh.
          use_and
            (Equal Bool False True)
            (Equal (List a) w (Nil a))
            Bottom
            h
            (λp. λq. absurd p);
    Alt p q ↦
      λw.
        λh.
          use_or
            (residual a c has (start c p) w)
            (residual a c has (start c q) w)
            Bottom
            h
            (start_quiet a c has p w)
            (start_quiet a c has q w);
    Cat p q ↦
      λw.
        λh.
          use_or
            (‖ Split
              a
              (residual a c has (start c p))
              (regex_lang a c has (unmark c (start c q)))
              w ‖)
            (residual a c has (start c q) w)
            Bottom
            h
            (λs.
              use_split
                a
                (residual a c has (start c p))
                (regex_lang a c has (unmark c (start c q)))
                w
                Bottom
                s
                (λu. λv. λe. λhp. λhq. start_quiet a c has p u hp))
            (start_quiet a c has q w);
    Star p ↦
      λw.
        λh.
          use_split
            a
            (residual a c has (start c p))
            (again a c has (start c p))
            w
            Bottom
            h
            (λu. λv. λe. λhp. λhq. start_quiet a c has p u hp)
  }

theorem start_lang
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : regex_lang a c has (unmark c (start c r)) w → regex_lang a c has r w =
  carry (Regex c) (λz. regex_lang a c has z w) (unmark c (start c r)) r (start_keeps c r)

theorem lang_start
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : regex_lang a c has r w → regex_lang a c has (unmark c (start c r)) w =
  carry
    (Regex c)
    (λz. regex_lang a c has z w)
    r
    (unmark c (start c r))
    (sym (Regex c) (unmark c (start c r)) r (start_keeps c r))

theorem nil_sound
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c)
    : Equal Bool (empty c (start c r)) True → regex_lang a c has r (Nil a) =
  λh.
    start_lang
      a
      c
      has
      r
      (Nil a)
      (carry
        (Marked c)
        (λz. Equal Bool (empty c z) True → regex_lang a c has (unmark c z) (Nil a))
        (clean c (start c r))
        (start c r)
        (start_clean c r)
        (empty_sound a c has (start c r))
        h)

theorem nil_complete
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c)
    : regex_lang a c has r (Nil a) → Equal Bool (empty c (start c r)) True =
  λh.
    carry
      (Marked c)
      (λz. regex_lang a c has (unmark c z) (Nil a) → Equal Bool (empty c z) True)
      (clean c (start c r))
      (start c r)
      (start_clean c r)
      (empty_complete a c has (start c r))
      (lang_start a c has r (Nil a) h)

pub theorem regex_matches_sound
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : Equal Bool (regex_matches a c has r w) True → regex_lang a c has r w =
  match w {
    Nil ↦ nil_sound a c has r;
    Cons x rest ↦
      λh.
        use_reach
          a
          c
          has
          True
          (start c r)
          (Cons a x rest)
          (regex_lang a c has r (Cons a x rest))
          (step_sound
            a
            c
            has
            x
            True
            (start c r)
            (start_clean c r)
            rest
            (run_sound
              a
              c
              has
              rest
              (shift a c has x True (start c r))
              (shift_clean a c has x (start c r) True)
              h))
          (λk. absurd (start_quiet a c has r (Cons a x rest) k))
          (λhi. λk. start_lang a c has r (Cons a x rest) k)
  }

pub theorem regex_matches_complete
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : regex_lang a c has r w → Equal Bool (regex_matches a c has r w) True =
  match w {
    Nil ↦ nil_complete a c has r;
    Cons x rest ↦
      λh.
        run_complete
          a
          c
          has
          rest
          (shift a c has x True (start c r))
          (shift_clean a c has x (start c r) True)
          (step_complete
            a
            c
            has
            x
            True
            (start c r)
            (start_clean c r)
            rest
            (reach_enter
              a
              c
              has
              True
              (start c r)
              (Cons a x rest)
              Proved
              (lang_start a c has r (Cons a x rest) h)))
  }
```

### Prefix laws

After each step, `run` would accept exactly when that prefix reaches the
current final mark. The longest-prefix observer saves the corresponding
length. Induction over the input transfers this fact to saved lengths;
induction over any accepted prefix shows that the saved length reaches
or exceeds it. The existing whole-word laws provide the language
witnesses in both directions.

```ken
fn prefix_witness (p : Nat → Omega) (best : Option Nat) : Omega =
  match best {
    None ↦ Top;
    Some n ↦ p n
  }

fn prefix_bound (k : Nat) (best : Option Nat) : Omega =
  match best {
    None ↦ Bottom;
    Some n ↦ Equal Bool (leq_nat k n) True
  }

theorem record_prefix_keeps
      (p : Option Nat → Omega) (ok : Bool) (n : Nat) (best : Option Nat)
    : p best → (Equal Bool ok True → p (Some Nat n)) → p (record_prefix ok n best) =
  match ok {
    True ↦ λprior. λcurrent. current Proved;
    False ↦ λprior. λcurrent. prior
  }

theorem scan_prefixes
      (a : Type) (c : Type) (has : c → a → Bool) (p : Option Nat → Omega) (w : List a)
    : (m : Marked c)
      → (n : Nat)
      → (best : Option Nat)
      → p best
      → ((u : List a)
          → (v : List a)
          → Equal
          (List a)
          (list_append a u v)
          w
          → Equal
          Bool
          (run a c has m u)
          True
          → p
          (Some Nat (add n (length a u))))
      → p (longest a c has m w n best) =
  match w {
    Nil ↦
      λm.
        λn.
          λbest.
            λprior.
              λcurrent.
                record_prefix_keeps p (final c m) n best prior (current (Nil a) (Nil a) Proved);
    Cons x rest ↦
      λm.
        λn.
          λbest.
            λprior.
              λcurrent.
                scan_prefixes
                  a
                  c
                  has
                  p
                  rest
                  (shift a c has x False m)
                  (Suc n)
                  (record_prefix (final c m) n best)
                  (record_prefix_keeps
                    p
                    (final c m)
                    n
                    best
                    prior
                    (current (Nil a) (Cons a x rest) Refl))
                  (λu.
                    λv.
                      λeq.
                        λok.
                          carry
                            Nat
                            (λk. p (Some Nat k))
                            (Suc (add n (length a u)))
                            (add (Suc n) (length a u))
                            (sym
                              Nat
                              (add (Suc n) (length a u))
                              (Suc (add n (length a u)))
                              ((proof suc_l for add) n (length a u)))
                            (current
                              (Cons a x u)
                              v
                              (cong (List a) (List a) (list_append a u v) rest (Cons a x) eq)
                              ok))
  }

theorem prefix_add_bound
      (k : Nat) (n : Nat) (extra : Nat)
    : Equal Bool (leq_nat k n) True → Equal Bool (leq_nat k (add n extra)) True =
  match extra {
    Zero ↦ λle. le;
    Suc j ↦ λle. leq_nat_weaken_right k (add n j) (prefix_add_bound k n j le)
  }

theorem kept_bound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (w : List a)
      (m : Marked c)
      (k : Nat)
      (n : Nat)
      (best : Option Nat)
    : Equal Bool (leq_nat k n) True
      → prefix_bound k best
      → prefix_bound k (longest a c has m w n best) =
  λle.
    λprior.
      scan_prefixes
        a
        c
        has
        (prefix_bound k)
        w
        m
        n
        best
        prior
        (λu. λv. λeq. λok. prefix_add_bound k n (length a u) le)

fn after_recording
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (w : List a)
      (m : Marked c)
      (n : Nat)
      (recorded : Option Nat)
    : Option Nat =
  match w {
    Nil ↦ recorded;
    Cons x rest ↦ longest a c has (shift a c has x False m) rest (Suc n) recorded
  }

theorem bound_after_hit
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (w : List a)
      (m : Marked c)
      (n : Nat)
      (best : Option Nat)
      (ok : Bool)
    : Equal Bool ok True
      → prefix_bound n (after_recording a c has w m n (record_prefix ok n best)) =
  match ok {
    False ↦ λyes. absurd yes;
    True ↦
      match w {
        Nil ↦ λyes. (proof refl for leq_nat) n;
        Cons x rest ↦
          λyes.
            kept_bound
              a
              c
              has
              rest
              (shift a c has x False m)
              n
              (Suc n)
              (Some Nat n)
              (leq_nat_weaken_right n n ((proof refl for leq_nat) n))
              ((proof refl for leq_nat) n)
      }
  }

theorem hit_bound
      (a : Type) (c : Type) (has : c → a → Bool) (found : List a)
    : (after : List a)
      → (m : Marked c)
      → (n : Nat)
      → (best : Option Nat)
      → Equal Bool (run a c has m found) True
      → prefix_bound
        (add n (length a found))
        (longest a c has m (list_append a found after) n best) =
  match found {
    Nil ↦ λafter. λm. λn. λbest. λok. bound_after_hit a c has after m n best (final c m) ok;
    Cons x rest ↦
      λafter.
        λm.
          λn.
            λbest.
              λok.
                carry
                  Nat
                  (λk.
                    prefix_bound
                      k
                      (longest a c has m (Cons a x (list_append a rest after)) n best))
                  (add (Suc n) (length a rest))
                  (Suc (add n (length a rest)))
                  ((proof suc_l for add) n (length a rest))
                  (hit_bound
                    a
                    c
                    has
                    rest
                    after
                    (shift a c has x False m)
                    (Suc n)
                    (record_prefix (final c m) n best)
                    ok)
  }

theorem first_index (n : Nat) : Equal Nat (add (Suc Zero) n) (Suc n) =
  trans
    Nat
    (add (Suc Zero) n)
    (Suc (add Zero n))
    (Suc n)
    ((proof suc_l for add) Zero n)
    (cong Nat Nat (add Zero n) n Suc ((proof zero_l for add) n))

theorem all_word_prefixes
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (r : Regex c)
      (p : Option Nat → Omega)
      (w : List a)
    : p (None Nat)
      → ((u : List a)
          → (v : List a)
          → Equal
          (List a)
          (list_append a u v)
          w
          → regex_lang
          a
          c
          has
          r
          u
          → p
          (Some Nat (length a u)))
      → p (regex_longest_prefix a c has r w) =
  match w {
    Nil ↦
      λprior.
        λwitness.
          record_prefix_keeps
            p
            (empty c (start c r))
            Zero
            (None Nat)
            prior
            (λok. witness (Nil a) (Nil a) Proved (nil_sound a c has r ok));
    Cons x xs ↦
      λprior.
        λwitness.
          scan_prefixes
            a
            c
            has
            p
            xs
            (shift a c has x True (start c r))
            (Suc Zero)
            (record_prefix (empty c (start c r)) Zero (None Nat))
            (record_prefix_keeps
              p
              (empty c (start c r))
              Zero
              (None Nat)
              prior
              (λok. witness (Nil a) (Cons a x xs) Refl (nil_sound a c has r ok)))
            (λu.
              λv.
                λeq.
                  λok.
                    carry
                      Nat
                      (λj. p (Some Nat j))
                      (Suc (length a u))
                      (add (Suc Zero) (length a u))
                      (sym
                        Nat
                        (add (Suc Zero) (length a u))
                        (Suc (length a u))
                        (first_index (length a u)))
                      (witness
                        (Cons a x u)
                        v
                        (cong (List a) (List a) (list_append a u v) xs (Cons a x) eq)
                        (regex_matches_sound a c has r (Cons a x u) ok)))
  }

theorem prefix_of_intro
      (a : Type) (p : List a → Omega) (w : List a) (u : List a) (v : List a)
    : Equal (List a) (list_append a u v) w → p u → ‖ PrefixOf a p w (length a u) ‖ =
  λsplit. λmember. trunc_intro (MkPrefixOf a p w (length a u) u v split Refl member)

pub theorem regex_longest_prefix_sound
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) (n : Nat)
    : Equal (Option Nat) (regex_longest_prefix a c has r w) (Some Nat n)
      → ‖ PrefixOf a (regex_lang a c has r) w n ‖ =
  λeq.
    let member : Nat → Omega =
      λk. ‖ PrefixOf a (regex_lang a c has r) w k ‖
    in
      carry
        (Option Nat)
        (prefix_witness member)
        (regex_longest_prefix a c has r w)
        (Some Nat n)
        eq
        (all_word_prefixes
          a
          c
          has
          r
          (prefix_witness member)
          w
          Proved
          (prefix_of_intro a (regex_lang a c has r) w))

theorem recorded_zero
      (ok : Bool)
    : Equal Bool ok True
      → Equal (Option Nat) (record_prefix ok Zero (None Nat)) (Some Nat Zero) =
  match ok {
    True ↦ λyes. Proved;
    False ↦ λyes. absurd yes
  }

theorem empty_prefix_bound
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : Equal Bool (empty c (start c r)) True
      → prefix_bound Zero (regex_longest_prefix a c has r w) =
  match w {
    Nil ↦
      λok.
        carry
          (Option Nat)
          (prefix_bound Zero)
          (Some Nat Zero)
          (record_prefix (empty c (start c r)) Zero (None Nat))
          (sym
            (Option Nat)
            (record_prefix (empty c (start c r)) Zero (None Nat))
            (Some Nat Zero)
            (recorded_zero (empty c (start c r)) ok))
          Proved;
    Cons x xs ↦
      λok.
        kept_bound
          a
          c
          has
          xs
          (shift a c has x True (start c r))
          Zero
          (Suc Zero)
          (record_prefix (empty c (start c r)) Zero (None Nat))
          Proved
          (carry
            (Option Nat)
            (prefix_bound Zero)
            (Some Nat Zero)
            (record_prefix (empty c (start c r)) Zero (None Nat))
            (sym
              (Option Nat)
              (record_prefix (empty c (start c r)) Zero (None Nat))
              (Some Nat Zero)
              (recorded_zero (empty c (start c r)) ok))
            Proved)
  }

theorem prefix_length_bound
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (u : List a)
    : (v : List a)
      → regex_lang a c has r u
      → prefix_bound (length a u) (regex_longest_prefix a c has r (list_append a u v)) =
  match u {
    Nil ↦ λv. λh. empty_prefix_bound a c has r v (nil_complete a c has r h);
    Cons x xs ↦
      λv.
        λh.
          let whole : List a =
            Cons a x (list_append a xs v)
          in
            carry
              Nat
              (λj. prefix_bound j (regex_longest_prefix a c has r whole))
              (add (Suc Zero) (length a xs))
              (Suc (length a xs))
              (first_index (length a xs))
              (hit_bound
                a
                c
                has
                xs
                v
                (shift a c has x True (start c r))
                (Suc Zero)
                (record_prefix (empty c (start c r)) Zero (None Nat))
                (regex_matches_complete a c has r (Cons a x xs) h))
  }

theorem all_prefixes_bounded
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) (k : Nat)
    : ‖ PrefixOf a (regex_lang a c has r) w k ‖
      → prefix_bound k (regex_longest_prefix a c has r w) =
  λh.
    elim_trunc
      (prefix_bound k (regex_longest_prefix a c has r w))
      (λwitness.
        match witness {
          MkPrefixOf u v split size member ↦
            carry
              Nat
              (λj. prefix_bound j (regex_longest_prefix a c has r w))
              (length a u)
              k
              size
              (carry
                (List a)
                (λz. prefix_bound (length a u) (regex_longest_prefix a c has r z))
                (list_append a u v)
                w
                split
                (prefix_length_bound a c has r u v member))
        })
      h

pub theorem regex_longest_prefix_longest
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) (n : Nat) (k : Nat)
    : Equal (Option Nat) (regex_longest_prefix a c has r w) (Some Nat n)
      → ‖ PrefixOf a (regex_lang a c has r) w k ‖
      → Equal Bool (leq_nat k n) True =
  λeq.
    λwitness.
      carry
        (Option Nat)
        (prefix_bound k)
        (regex_longest_prefix a c has r w)
        (Some Nat n)
        eq
        (all_prefixes_bounded a c has r w k witness)

pub theorem regex_longest_prefix_none
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) (k : Nat)
    : Equal (Option Nat) (regex_longest_prefix a c has r w) (None Nat)
      → ‖ PrefixOf a (regex_lang a c has r) w k ‖
      → Bottom =
  λeq.
    λwitness.
      carry
        (Option Nat)
        (prefix_bound k)
        (regex_longest_prefix a c has r w)
        (None Nat)
        eq
        (all_prefixes_bounded a c has r w k witness)
```

### Infix laws

A scan can finish a match already in progress or find a fresh infix in the
remaining word. The initial state excludes the first alternative. The
converse consumes the prefix and the matched word of a supplied witness;
if the expression accepts the empty word, search succeeds without scanning.

```ken
fn anything (a : Type) (w : List a) : Omega = Equal Bool True True

fn contains (a : Type) (p : List a → Omega) (w : List a) : Omega = (‖ Infix a p w ‖)

fn found_by (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c) (w : List a) : Omega =
  (‖ Or
    (‖ Split a (residual a c has m) (anything a) w ‖)
    (contains a (regex_lang a c has (unmark c m)) w) ‖)

theorem scan_prefix
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (w : List a)
      (u : List a)
      (v : List a)
      (e : Equal (List a) (list_append a u v) w)
    : residual a c has m u → found_by a c has m w =
  λh.
    in_left
      (‖ Split a (residual a c has m) (anything a) w ‖)
      (contains a (regex_lang a c has (unmark c m)) w)
      (in_split a (residual a c has m) (anything a) w u v e h Proved)

theorem scan_infix
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (w : List a)
      (b : List a)
      (u : List a)
      (v : List a)
      (e : Equal (List a) (list_append a b (list_append a u v)) w)
    : regex_lang a c has (unmark c m) u → found_by a c has m w =
  λh.
    in_right
      (‖ Split a (residual a c has m) (anything a) w ‖)
      (contains a (regex_lang a c has (unmark c m)) w)
      (trunc_intro (MkInfix a (regex_lang a c has (unmark c m)) w b u v e h))

theorem use_infix
      (a : Type) (p : List a → Omega) (w : List a) (g : Omega)
    : contains a p w
      → ((b : List a)
          → (u : List a)
          → (v : List a)
          → Equal
          (List a)
          (list_append a b (list_append a u v))
          w
          → p
          u
          → g)
      → g =
  λh.
    λf.
      elim_trunc
        g
        (λs.
          match s {
            MkInfix b u v e hp ↦ f b u v e hp
          })
        h

theorem scan_sound
      (a : Type) (c : Type) (has : c → a → Bool) (w : List a)
    : (m : Marked c)
      → Equal (Marked c) (clean c m) m
      → Equal Bool (scan a c has m w) True
      → found_by a c has m w =
  match w {
    Nil ↦ λm. λok. nil_scan_sound a c has m (end_sound a c has m ok) (final c m) Refl;
    Cons x rest ↦
      λm.
        λok.
          cons_scan_sound
            a
            c
            has
            m
            x
            rest
            ok
            (end_sound a c has m ok)
            (scan_sound a c has rest (shift a c has x True m) (shift_clean a c has x m True))
            (final c m)
            Refl
  }

fn scan_on
      (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c) (w : List a) (b : Bool)
    : Bool =
  match b {
    True ↦ True;
    False ↦
      match w {
        Nil ↦ False;
        Cons x rest ↦ scan a c has (shift a c has x True m) rest
      }
  }

theorem nil_scan_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (fin : Equal Bool (final c m) True → residual a c has m (Nil a))
      (b : Bool)
    : Equal Bool (final c m) b
      → Equal Bool (scan_on a c has m (Nil a) b) True
      → found_by a c has m (Nil a) =
  match b {
    True ↦ λe. λh. scan_prefix a c has m (Nil a) (Nil a) (Nil a) Proved (fin e);
    False ↦ λe. λh. absurd h
  }

theorem cons_scan_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (x : a)
      (rest : List a)
      (ok : Equal (Marked c) (clean c m) m)
      (fin : Equal Bool (final c m) True → residual a c has m (Nil a))
      (ih : Equal
        Bool
        (scan a c has (shift a c has x True m) rest)
        True
        → found_by
        a
        c
        has
        (shift a c has x True m)
        rest)
      (b : Bool)
    : Equal Bool (final c m) b
      → Equal Bool (scan_on a c has m (Cons a x rest) b) True
      → found_by a c has m (Cons a x rest) =
  match b {
    True ↦ λe. λh. scan_prefix a c has m (Cons a x rest) (Nil a) (Cons a x rest) Refl (fin e);
    False ↦
      λe.
        λh.
          use_or
            (‖ Split a (residual a c has (shift a c has x True m)) (anything a) rest ‖)
            (contains a (regex_lang a c has (unmark c (shift a c has x True m))) rest)
            (found_by a c has m (Cons a x rest))
            (ih h)
            (λs.
              use_split
                a
                (residual a c has (shift a c has x True m))
                (anything a)
                rest
                (found_by a c has m (Cons a x rest))
                s
                (λu.
                  λv.
                    λe2.
                      λhp.
                        λhq.
                          use_reach
                            a
                            c
                            has
                            True
                            m
                            (Cons a x u)
                            (found_by a c has m (Cons a x rest))
                            (step_sound a c has x True m ok u hp)
                            (scan_prefix
                              a
                              c
                              has
                              m
                              (Cons a x rest)
                              (Cons a x u)
                              v
                              (cong
                                (List a)
                                (List a)
                                (list_append a u v)
                                rest
                                (λz. Cons a x z)
                                e2))
                            (λhi.
                              scan_infix
                                a
                                c
                                has
                                m
                                (Cons a x rest)
                                (Nil a)
                                (Cons a x u)
                                v
                                (cong
                                  (List a)
                                  (List a)
                                  (list_append a u v)
                                  rest
                                  (λz. Cons a x z)
                                  e2))))
            (λs.
              use_infix
                a
                (regex_lang a c has (unmark c (shift a c has x True m)))
                rest
                (found_by a c has m (Cons a x rest))
                s
                (λb2.
                  λu.
                    λv.
                      λe2.
                        λhp.
                          scan_infix
                            a
                            c
                            has
                            m
                            (Cons a x rest)
                            (Cons a x b2)
                            u
                            v
                            (cong
                              (List a)
                              (List a)
                              (list_append a b2 (list_append a u v))
                              rest
                              (λz. Cons a x z)
                              e2)
                            (same_lang a c has x m True u hp)))
  }

theorem scan_hit
      (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c) (w : List a) (b : Bool)
    : Equal Bool b True → Equal Bool (scan_on a c has m w b) True =
  match b {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem scan_later
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (m : Marked c)
      (x : a)
      (rest : List a)
      (b : Bool)
    : Equal Bool (scan a c has (shift a c has x True m) rest) True
      → Equal Bool (scan_on a c has m (Cons a x rest) b) True =
  match b {
    True ↦ λh. Proved;
    False ↦ λh. h
  }

theorem scan_nil
      (a : Type) (c : Type) (has : c → a → Bool) (m : Marked c)
    : Equal Bool (final c m) True → Equal Bool (scan a c has m (Nil a)) True =
  scan_hit a c has m (Nil a) (final c m)

theorem scan_here
      (a : Type) (c : Type) (has : c → a → Bool) (w : List a)
    : (m : Marked c)
      → Equal (Marked c) (clean c m) m
      → (u : List a)
      → (v : List a)
      → Equal (List a) (list_append a u v) w
      → residual a c has m u
      → Equal Bool (scan a c has m w) True =
  match w {
    Nil ↦
      λm.
        λok.
          λu.
            λv.
              λe.
                λh.
                  scan_nil
                    a
                    c
                    has
                    m
                    (end_complete
                      a
                      c
                      has
                      m
                      ok
                      (carry
                        (List a)
                        (residual a c has m)
                        u
                        (Nil a)
                        (append_nil_left a u v e)
                        h));
    Cons x rest ↦
      λm.
        λok.
          λu.
            λv.
              λe.
                λh.
                  use_or
                    (‖ And (residual a c has m (Nil a)) (anything a (Cons a x rest)) ‖)
                    (‖ Split a (after a (residual a c has m) x) (anything a) rest ‖)
                    (Equal Bool (scan a c has m (Cons a x rest)) True)
                    (split_head a (residual a c has m) (anything a) x rest u v e h Proved)
                    (λb.
                      use_and
                        (residual a c has m (Nil a))
                        (anything a (Cons a x rest))
                        (Equal Bool (scan a c has m (Cons a x rest)) True)
                        b
                        (λhp.
                          λhq.
                            scan_hit
                              a
                              c
                              has
                              m
                              (Cons a x rest)
                              (final c m)
                              (end_complete a c has m ok hp)))
                    (λs.
                      use_split
                        a
                        (after a (residual a c has m) x)
                        (anything a)
                        rest
                        (Equal Bool (scan a c has m (Cons a x rest)) True)
                        s
                        (λu2.
                          λv2.
                            λe2.
                              λhp.
                                λhq.
                                  scan_later
                                    a
                                    c
                                    has
                                    m
                                    x
                                    rest
                                    (final c m)
                                    (scan_here
                                      a
                                      c
                                      has
                                      rest
                                      (shift a c has x True m)
                                      (shift_clean a c has x m True)
                                      u2
                                      v2
                                      e2
                                      (step_complete
                                        a
                                        c
                                        has
                                        x
                                        True
                                        m
                                        ok
                                        u2
                                        (reach_mark a c has True m (Cons a x u2) hp)))))
  }

theorem scan_there
      (a : Type) (c : Type) (has : c → a → Bool) (b : List a)
    : (w : List a)
      → (m : Marked c)
      → Equal (Marked c) (clean c m) m
      → (y : a)
      → (u : List a)
      → (v : List a)
      → Equal (List a) (list_append a b (Cons a y (list_append a u v))) w
      → regex_lang a c has (unmark c m) (Cons a y u)
      → Equal Bool (scan a c has m w) True =
  match b {
    Nil ↦
      λw.
        λm.
          λok.
            λy.
              λu.
                λv.
                  λe.
                    λh.
                      carry
                        (List a)
                        (λz. Equal Bool (scan a c has m z) True)
                        (Cons a y (list_append a u v))
                        w
                        e
                        (scan_later
                          a
                          c
                          has
                          m
                          y
                          (list_append a u v)
                          (final c m)
                          (scan_here
                            a
                            c
                            has
                            (list_append a u v)
                            (shift a c has y True m)
                            (shift_clean a c has y m True)
                            u
                            v
                            Refl
                            (step_complete
                              a
                              c
                              has
                              y
                              True
                              m
                              ok
                              u
                              (reach_enter a c has True m (Cons a y u) Proved h))));
    Cons x b2 ↦
      λw.
        λm.
          λok.
            λy.
              λu.
                λv.
                  λe.
                    λh.
                      carry
                        (List a)
                        (λz. Equal Bool (scan a c has m z) True)
                        (Cons a x (list_append a b2 (Cons a y (list_append a u v))))
                        w
                        e
                        (scan_later
                          a
                          c
                          has
                          m
                          x
                          (list_append a b2 (Cons a y (list_append a u v)))
                          (final c m)
                          (scan_there
                            a
                            c
                            has
                            b2
                            (list_append a b2 (Cons a y (list_append a u v)))
                            (shift a c has x True m)
                            (shift_clean a c has x m True)
                            y
                            u
                            v
                            Refl
                            (lang_same a c has x m True (Cons a y u) h)))
  }

fn search_on
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) (b : Bool)
    : Bool =
  match b {
    True ↦ True;
    False ↦ scan a c has (start c r) w
  }

pub theorem regex_search_sound
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : Equal Bool (regex_search a c has r w) True → (‖ Infix a (regex_lang a c has r) w ‖) =
  search_sound a c has r w (nil_sound a c has r) (empty c (start c r)) Refl

theorem search_sound
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (r : Regex c)
      (w : List a)
      (nul : Equal Bool (empty c (start c r)) True → regex_lang a c has r (Nil a))
      (b : Bool)
    : Equal Bool (empty c (start c r)) b
      → Equal Bool (search_on a c has r w b) True
      → contains a (regex_lang a c has r) w =
  match b {
    True ↦
      λe. λh. trunc_intro (MkInfix a (regex_lang a c has r) w (Nil a) (Nil a) w Refl (nul e));
    False ↦
      λe.
        λh.
          use_or
            (‖ Split a (residual a c has (start c r)) (anything a) w ‖)
            (contains a (regex_lang a c has (unmark c (start c r))) w)
            (contains a (regex_lang a c has r) w)
            (scan_sound a c has w (start c r) (start_clean c r) h)
            (λs.
              use_split
                a
                (residual a c has (start c r))
                (anything a)
                w
                (contains a (regex_lang a c has r) w)
                s
                (λu. λv. λe2. λhp. λhq. absurd (start_quiet a c has r u hp)))
            (carry
              (Regex c)
              (λz. contains a (regex_lang a c has z) w)
              (unmark c (start c r))
              r
              (start_keeps c r))
  }

pub theorem regex_search_complete
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a)
    : (‖ Infix a (regex_lang a c has r) w ‖) → Equal Bool (regex_search a c has r w) True =
  λh.
    use_infix
      a
      (regex_lang a c has r)
      w
      (Equal Bool (regex_search a c has r w) True)
      h
      (λb. λu. λv. search_found a c has r w b v u)

theorem search_found
      (a : Type)
      (c : Type)
      (has : c → a → Bool)
      (r : Regex c)
      (w : List a)
      (b : List a)
      (v : List a)
      (u : List a)
    : Equal (List a) (list_append a b (list_append a u v)) w
      → regex_lang a c has r u
      → Equal Bool (regex_search a c has r w) True =
  match u {
    Nil ↦ λe. λh. search_hit a c has r w (empty c (start c r)) (nil_complete a c has r h);
    Cons y u2 ↦
      λe.
        λh.
          search_scan
            a
            c
            has
            r
            w
            (empty c (start c r))
            (scan_there
              a
              c
              has
              b
              w
              (start c r)
              (start_clean c r)
              y
              u2
              v
              e
              (lang_start a c has r (Cons a y u2) h))
  }

theorem search_hit
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) (b : Bool)
    : Equal Bool b True → Equal Bool (search_on a c has r w b) True =
  match b {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem search_scan
      (a : Type) (c : Type) (has : c → a → Bool) (r : Regex c) (w : List a) (b : Bool)
    : Equal Bool (scan a c has (start c r) w) True → Equal Bool (search_on a c has r w b) True =
  match b {
    True ↦ λh. Proved;
    False ↦ λh. h
  }
```

## 5. Design notes

The matcher does not construct derivative expressions. For an expression of
`m` nodes and a word of `n` symbols, initialization is proportional to `m`,
and the walk does at most `n` steps of work proportional to `m`, plus the
cost of the supplied membership tests. The state holds a fixed number of
Booleans per node; this is not a bound on the caller's word or the runtime's
allocation and reclamation policy.

The prefix scan additionally keeps its current and last accepting lengths.
Anchors can be represented by a client's own begin and end symbols. Parsing
regex syntax and choosing among different starts are outside this package.

## 6. References

- [Regular expression](https://en.wikipedia.org/wiki/Regular_expression) —
  Wikipedia; orientation to regular-language constructors.
- *Introduction to Automata Theory, Languages, and Computation* — Hopcroft,
  Motwani, and Ullman; background on regular languages and finite words.
- [Formal languages §4](../../../../spec/50-stdlib/61-formal-languages.md#4-regular-expressions-and-linear-matching)
  — the public denotation, decisions, and completion laws.

## 7. Trust & derivation

The checked definitions use `List`, `Bool`, equality, truncation, structural
recursion, and shared list, Boolean, and natural-number operations. No
local axiom, primitive, foreign declaration, or trusted identity is added.
The state, transition, and size invariant are private; clients use the
seven public laws rather than depending on a representation.

The [Boolean seed](../../../../conformance/stdlib/formal-languages/seed-regex.md)
covers whole-word and infix cases. The
[span seed](../../../../conformance/stdlib/text/seed-basic-regex-match-span.md)
also covers direct longest-prefix observations.
