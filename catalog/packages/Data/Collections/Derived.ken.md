# `Collections` — derived collection, string, and byte views

The derived `List`/`Nat` combinator floor (`spec/30-surface/37-strings-collections.md
§2.4/§2.5/§2.5.1/§4.1), the CAT-3 structural/verified-sort/projection-abstraction
slices, the 5 derived `String` ops built on top of the real
`string_to_list_char`/`list_char_to_string` round trip. Every combinator here
is a termination-checked recursive derived definition over the real generic
eliminator — zero new kernel feature, zero `trusted_base()` delta anywhere in
this file. The `Bytes` structural view also supplies `bytes_nat_length`, an
ordinary fold through `bytes_to_list` with no cached length or local `Axiom`.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws  proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [Findings](#6-findings)
7. [References](#7-references)
8. [Trust  derivation](#8-trust--derivation)

## 1. Motivation

`spec/30-surface/37-strings-collections.md §2.4/§2.5/§2.5.1/§4.1` (WP
`L3-strings-surface`, slice 2/2 of the string surface — slice 1,
`L3-strings-roundtrip`, landed the real `string_to_list_char`/
`list_char_to_string` round trip this package rides) needs a `List`/`Nat`
combinator floor and five derived `String` operations, stated once as
ordinary checked Ken rather than re-derived per consumer. The floor has seven
combinators. Saturating `Nat` subtraction is the canonical
`sub` operation imported from `Data.Numeric.Nat.Order` and described in `§4.5`
below.
Every combinator, law, and string op is a termination-checked recursive
`declare_def` (upgrading opaque to transparent on `sct_check` success) over
the real generic eliminator — a `match` on `List`/`Nat` lowers to a real
`Term::Elim{fam}` (`34 §3`); there is no `elim_List`/`elim_Nat` constant, and
no native interpreter primitive is added for any of these combinators
(Approach A, Architect ruling `evt_4k1yqah3yvpds`: a native primitive would
grow the tested-not-trusted reduction surface for a trivially structural
fold, a subsume-don't-proliferate violation).

## 2. Definition

`OrdResult` is the canonical 3-way comparison result (`§2.5.1`), imported
from `Core.Logic.OrdResult`. Structural `Pair` and `List` comparison lives in
`Core.Logic.Compare`, below both collection packages and lawful class
instances, so every consumer reuses the same provider identities. The landed
`Ord Char` (`catalog/packages/Core/Classes/LawfulClasses.ken.md`) is
`leq`-only — no `compare` method — so `compare_char` below packages its existing
`eqChar` and `leqChar` operations into the canonical result type.

The first four of the seven floor combinators are `list_append`
(deliberately a distinct name from the landed `Bytes`-domain `append`,
FS-effect, `crates/ken-elaborator/src/bytes.rs` — this is the pure
`List a -> List a -> List a` op and must not shadow or be shadowed by it),
`nth`, public `take`, and private `drop`. Public `take` retains the original
structural recursion and has attached length, membership, sorted-prefix,
filtered-prefix, prefix-composition and saturation proofs. `take::saturated`
states `take n xs = xs` whenever `length xs ≤ n`. The canonical `length`,
`foldl`, `list_append`, `list_concat` and `reverse_onto` come from the trust-free
`Data.Collections.List` module and are re-exported here with the same checked
identities. The laws of `reverse_onto` stay with it there: a client that needs
them imports the function from `Data.Collections.List`. `list_eq` and
`list_compare` are imported from
the canonical comparison provider; `sub` is imported from the canonical Nat
order provider and described in `§4.5`, next to the string ops that need it.

```ken
import Core.Function.Combinators (comp, idf)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (leq_nat_weaken_right, min, sub)

import Core.Logic.Compare (list_compare, list_eq)

import Core.Classes.LawfulClasses
  (DecEq, IsTrue, bool_and, bool_or, bool_leq, bool_false_of_not_true, leq_nat, leqChar)

import Core.Logic.And (And as Conj)

import Core.Logic.Conjunction (And, and_intro, and_fst, and_snd)

import Core.Logic.Or (Or, Inl, Inr)

import Core.Logic.OrdResult
  (OrdResult,
    Lt,
    Eq,
    Gt,
    ord_eq,
    ord_lt,
    ord_gt,
    ord_result_leq,
    ord_result_dispatch2,
    ord_result_elim,
    ord_result_elim2)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.List (foldl, length, list_append, list_concat, reverse_onto)

export foldl, length, list_append, list_concat, reverse_onto, zip

pub fn list_all (t : Type) (p : t → Omega) (xs : List t) : Omega =
  match xs {
    Nil ↦ Equal Bool True True;
    Cons y rest ↦ (‖ Conj (p y) (list_all t p rest) ‖)
  }

pub fn nth (a : Type) (n : Nat) (xs : List a) : Option a =
  match xs {
    Nil ↦ None a;
    Cons h t ↦
      match n {
        Zero ↦ Some a h;
        Suc m ↦ nth a m t
      }
  }

pub fn take (a : Type) (n : Nat) (xs : List a) : List a =
  match n {
    Zero ↦ Nil a;
    Suc m ↦
      match xs {
        Nil ↦ Nil a;
        Cons h t ↦ Cons a h (take a m t)
      }
  }

fn drop (a : Type) (n : Nat) (xs : List a) : List a =
  match n {
    Zero ↦ xs;
    Suc m ↦
      match xs {
        Nil ↦ Nil a;
        Cons h t ↦ drop a m t
      }
  }
```

`list_concat` flattens a list of lists without choosing a special element
or altering their order. `list_all` demands a proposition for every element,
with truncated conjunction preserving its Ω result. Both support finite-word
regular-expression denotation without deciding element equality.

Membership in a generic list is an Ω proposition rather than a Boolean test
or a position. Its truncated disjunction permits proofs about members without
supplying an equality decision or extracting a list index. These lemmas lift
membership through mapping, append, concatenated mapping, and equality.
The filter theorems also characterize membership after selection without
deciding equality on the element type: a selected member was present in
the input and satisfies the predicate, and an input member satisfying
the predicate is selected. Their `And` is the imported Ω conjunction
from `Core.Logic.Conjunction`, not the separate Type-valued `Conj` carrier.
The structural `is_sorted` predicate uses that same Ω conjunction for
adjacent elements and recurses on the tail; empty and singleton lists are
vacuously sorted. Its checked definition adds no trusted-base entry.

`list_elem` states that an element is in a list. `contains` decides it, for a
type with a lawful equality. It goes through the list from the front and stops at
the first equal element.

```ken
pub fn list_elem (a : Type) (x : a) (xs : List a) : Omega =
  match xs {
    Nil ↦ Bottom;
    Cons y rest ↦ ‖ Or (Equal a x y) (list_elem a x rest) ‖
  }

-- The equality is written out, `λy. λz. d.eq y z`, because the native compiler
-- takes a function as an argument only if it can see its body.

pub fn contains (a : Type) (d : DecEq a) (x : a) (xs : List a) : Bool =
  mem a (λy. λz. d.eq y z) x xs

pub theorem list_elem_head (a : Type) (x : a) (rest : List a) : list_elem a x (Cons a x rest) =
  trunc_intro (Inl (Equal a x x) (list_elem a x rest) Refl)

pub theorem list_elem_later
      (a : Type) (x : a) (y : a) (rest : List a)
    : list_elem a x rest → list_elem a x (Cons a y rest) =
  λlater. trunc_intro (Inr (Equal a x y) (list_elem a x rest) later)

pub theorem list_elem_map
      (a : Type) (b : Type) (f : a → b) (x : a) (xs : List a)
    : list_elem a x xs → list_elem b (f x) (map a b f xs) =
  match xs {
    Nil ↦ λmember. absurd member;
    Cons y rest ↦
      λmember.
        elim_trunc
          (list_elem b (f x) (map a b f (Cons a y rest)))
          (λcase.
            match case {
              Inl same ↦
                trunc_intro
                  (Inl
                    (Equal b (f x) (f y))
                    (list_elem b (f x) (map a b f rest))
                    (cong a b x y f same));
              Inr later ↦
                trunc_intro
                  (Inr
                    (Equal b (f x) (f y))
                    (list_elem b (f x) (map a b f rest))
                    (list_elem_map a b f x rest later))
            })
          member
  }

pub theorem list_elem_append_left
      (a : Type) (x : a) (xs : List a) (ys : List a)
    : list_elem a x xs → list_elem a x (list_append a xs ys) =
  match xs {
    Nil ↦ λmember. absurd member;
    Cons y rest ↦
      λmember.
        elim_trunc
          (list_elem a x (list_append a (Cons a y rest) ys))
          (λcase.
            match case {
              Inl same ↦
                trunc_intro (Inl (Equal a x y) (list_elem a x (list_append a rest ys)) same);
              Inr later ↦
                trunc_intro
                  (Inr
                    (Equal a x y)
                    (list_elem a x (list_append a rest ys))
                    (list_elem_append_left a x rest ys later))
            })
          member
  }

pub theorem list_elem_append_right
      (a : Type) (x : a) (xs : List a) (ys : List a)
    : list_elem a x ys → list_elem a x (list_append a xs ys) =
  match xs {
    Nil ↦ λmember. member;
    Cons y rest ↦
      λmember.
        list_elem_later
          a
          x
          y
          (list_append a rest ys)
          (list_elem_append_right a x rest ys member)
  }

pub theorem list_elem_concat_map
      (a : Type) (b : Type) (f : a → List b) (y : b) (x : a) (xs : List a)
    : list_elem a x xs → list_elem b y (f x) → list_elem b y (concat_map a b f xs) =
  match xs {
    Nil ↦ λmember. λinner. absurd member;
    Cons z rest ↦
      λmember.
        λinner.
          elim_trunc
            (list_elem b y (concat_map a b f (Cons a z rest)))
            (λcase.
              match case {
                Inl same ↦
                  list_elem_append_left
                    b
                    y
                    (f z)
                    (concat_map a b f rest)
                    (J (λw _. list_elem b y (f w)) inner same);
                Inr later ↦
                  list_elem_append_right
                    b
                    y
                    (f z)
                    (concat_map a b f rest)
                    (list_elem_concat_map a b f y x rest later inner)
              })
            member
  }

pub theorem list_elem_transport
      (a : Type) (x : a) (y : a) (same : Equal a x y) (xs : List a)
    : list_elem a x xs → list_elem a y xs =
  match xs {
    Nil ↦ λmember. absurd member;
    Cons z rest ↦
      λmember.
        elim_trunc
          (list_elem a y (Cons a z rest))
          (λcase.
            match case {
              Inl here ↦
                trunc_intro
                  (Inl
                    (Equal a y z)
                    (list_elem a y rest)
                    (trans a y x z (sym a x y same) here));
              Inr later ↦
                trunc_intro
                  (Inr
                    (Equal a y z)
                    (list_elem a y rest)
                    (list_elem_transport a x y same rest later))
            })
          member
  }

pub theorem list_elem_filter_sound
      (a : Type) (keep : a → Bool) (x : a) (xs : List a)
    : list_elem a x (filter a keep xs) → And (list_elem a x xs) (Equal Bool (keep x) True) =
  match xs {
    Nil ↦ λmember. absurd member;
    Cons h rest ↦
      λmember.
        list_elem_filter_sound_cons
          a
          keep
          x
          h
          rest
          (list_elem_filter_sound a keep x rest)
          (keep h)
          Refl
          member
  }

pub theorem list_elem_filter_complete
      (a : Type) (keep : a → Bool) (x : a) (xs : List a)
    : list_elem a x xs → Equal Bool (keep x) True → list_elem a x (filter a keep xs) =
  match xs {
    Nil ↦ λmember. λkept. absurd member;
    Cons h rest ↦
      λmember.
        λkept.
          elim_trunc
            (list_elem a x (filter a keep (Cons a h rest)))
            (λcase.
              match case {
                Inl same ↦
                  list_elem_filter_cons_head
                    a
                    keep
                    x
                    h
                    rest
                    same
                    (keep h)
                    Refl
                    (trans
                      Bool
                      (keep h)
                      (keep x)
                      True
                      (cong a Bool h x keep (sym a x h same))
                      kept);
                Inr later ↦
                  list_elem_filter_cons_later
                    a
                    keep
                    x
                    h
                    rest
                    (list_elem_filter_complete a keep x rest later kept)
                    (keep h)
                    Refl
              })
            member
  }

fn filter_keep_step (a : Type) (h : a) (kept : List a) (decision : Bool) : List a =
  match decision {
    True ↦ Cons a h kept;
    False ↦ kept
  }

theorem filter_keep_step_append
      (a : Type)
      (h : a)
      (whole : List a)
      (left : List a)
      (right : List a)
      (split : Equal (List a) whole (list_append a left right))
      (decision : Bool)
    : Equal
        (List a)
        (filter_keep_step a h whole decision)
        (list_append a (filter_keep_step a h left decision) right) =
  match decision {
    True ↦ cong (List a) (List a) whole (list_append a left right) (λrest. Cons a h rest) split;
    False ↦ split
  }

theorem filter_keep_step_length
      (a : Type)
      (h : a)
      (kept : List a)
      (n : Nat)
      (bounded : IsTrue (leq_nat (length a kept) n))
      (decision : Bool)
    : IsTrue (leq_nat (length a (filter_keep_step a h kept decision)) (Suc n)) =
  match decision {
    True ↦ bounded;
    False ↦ leq_nat_weaken_right (length a kept) n bounded
  }

theorem list_elem_filter_sound_cons
      (a : Type)
      (keep : a → Bool)
      (x : a)
      (h : a)
      (rest : List a)
      (ih : list_elem
        a
        x
        (filter a keep rest)
        → And
        (list_elem a x rest)
        (Equal Bool (keep x) True))
      (decision : Bool)
    : Equal Bool (keep h) decision
      → list_elem a x (filter_keep_step a h (filter a keep rest) decision)
      → And (list_elem a x (Cons a h rest)) (Equal Bool (keep x) True) =
  match decision {
    True ↦
      λkept.
        λmember.
          elim_trunc
            (And (list_elem a x (Cons a h rest)) (Equal Bool (keep x) True))
            (λcase.
              match case {
                Inl same ↦
                  and_intro
                    (list_elem a x (Cons a h rest))
                    (Equal Bool (keep x) True)
                    (trunc_intro (Inl (Equal a x h) (list_elem a x rest) same))
                    (trans Bool (keep x) (keep h) True (cong a Bool x h keep same) kept);
                Inr later ↦
                  and_intro
                    (list_elem a x (Cons a h rest))
                    (Equal Bool (keep x) True)
                    (list_elem_later
                      a
                      x
                      h
                      rest
                      (and_fst (list_elem a x rest) (Equal Bool (keep x) True) (ih later)))
                    (and_snd (list_elem a x rest) (Equal Bool (keep x) True) (ih later))
              })
            member;
    False ↦
      λkept.
        λmember.
          and_intro
            (list_elem a x (Cons a h rest))
            (Equal Bool (keep x) True)
            (list_elem_later
              a
              x
              h
              rest
              (and_fst (list_elem a x rest) (Equal Bool (keep x) True) (ih member)))
            (and_snd (list_elem a x rest) (Equal Bool (keep x) True) (ih member))
  }

theorem list_elem_filter_cons_head
      (a : Type)
      (keep : a → Bool)
      (x : a)
      (h : a)
      (rest : List a)
      (same : Equal a x h)
      (decision : Bool)
    : Equal Bool (keep h) decision
      → Equal Bool decision True
      → list_elem a x (filter_keep_step a h (filter a keep rest) decision) =
  match decision {
    True ↦
      λkept. λyes. trunc_intro (Inl (Equal a x h) (list_elem a x (filter a keep rest)) same);
    False ↦ λkept. λyes. absurd yes
  }

theorem list_elem_filter_cons_later
      (a : Type)
      (keep : a → Bool)
      (x : a)
      (h : a)
      (rest : List a)
      (later : list_elem a x (filter a keep rest))
      (decision : Bool)
    : Equal Bool (keep h) decision
      → list_elem a x (filter_keep_step a h (filter a keep rest) decision) =
  match decision {
    True ↦ λkept. list_elem_later a x h (filter a keep rest) later;
    False ↦ λkept. later
  }
```

## 3. Using it

This package builds up in four layers, each riding the one before: the
floor above; `§4.1`'s structural ops (`map`/`filter`/`mem`/`min`) and the canonical
`length` imported from `Data.Collections.List`;
`§4.3`'s verified `List Bool` insertion sort, a caller-facing example of
proving a concrete instantiation of the generic `sort`/`insert` sound and
permutation-preserving; and `§4.6`'s 5 derived `String` ops
(`concat`/`slice`/`char_at`/`eq`/`compare`), which every later catalog
package that manipulates `String` values reaches for directly. Every proof
term in `§4` uses `cong`/`sym`/`trans` from
`catalog/packages/Core/Logic/Transport.ken.md`, so a consumer loads Transport
before this file.

## 4. Laws  proofs

### 4.1 CAT-3 D1 — structural list operations

Ordinary transparent recursive definitions over `List`/`Nat`; no primitive
or postulated law is added. `take_drop_decomposition`, `map_length`, and
`length_take_min` are the three original proof-returning laws. The public
`take::length` delegates to the unchanged private `length_take_min`; public
`take::member`, `take::sorted` and `take::filter_prefix` characterize its
ordered prefix without testing value equality. `take::prefix` states that the
k-prefix of an n-prefix is the k-prefix whenever k ≤ n. `take::saturated`
states that taking at least the list's length returns the same list. With
`take::map`, taking a prefix commutes with mapping its elements. The proof
inducts on the bound, then splits on the list at a successor bound. Zero and
`Nil` reduce to empty-list equalities closed by `Proved`; the `Cons` case
lifts the tail equality under the mapped head. The public
`list_append::length` and private `length_drop` laws hold for any element type
and list. The append law uses the canonical addition laws because `add`
recurses on its second argument. The private `mem_filter` theorem characterizes
membership through this module's `filter`:
given `compat`, a matching head has the same predicate result as `x`.
The private `mem_filter_sound` theorem needs no compatibility premise:
membership after filtering implies membership before filtering. Both laws
range over any element type, comparator, predicate, query and list; neither
adds a wrapper or a new trust assumption. The two attached `nth` laws connect
successful lookup and out-of-bounds lookup to the structural `length` fold in
both directions.

The `map::id`, `map::fusion`, and `map::append` proofs use structural
induction and `cong` to lift the tail equation under `Cons`. The first two
cite `idf` and `comp` from `Core.Function.Combinators`; all three live beside
the operation they justify. The `filter::append` proof inducts on the first
list. Its private `filter_keep_step_append` helper passes the computed head
predicate as a Boolean decision and lifts the tail equation through either
branch of `filter_keep_step`.

Migrated here per the attached-proof ownership rule — an attached proof
`f::law` belongs to the module that defines `f` — the three `list_append`
monoid laws `left_unit`/`assoc`/`right_unit` are proved beside `list_append`
as well, so every `Monoid (List a)` instance cites the one canonical
function-level proof. Left unit is definitional: `list_append (Nil a) x`
iota-reduces to `x`, so the goal stays `Eq`-shaped and closes by `Refl`.
Assoc is induction on the first list — base reduces both sides to the neutral
`list_append a ys zs` (`Refl`), step lifts the tail IH under `Cons a h` with
`cong`. Right unit is induction on the list — base reduces both sides to the
constructor `Nil a`, which observationally collapses to `Top` and closes by
`Proved`; step is `cong` under `Cons a h` on the tail IH.

```ken
pub fn map (a : Type) (b : Type) (f : a → b) (xs : List a) : List b =
  match xs {
    Nil ↦ Nil b;
    Cons h t ↦ Cons b (f h) (map a b f t)
  }

pub proof id for map (a : Type) (xs : List a) : Equal (List a) (map a a (idf a) xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦ cong (List a) (List a) (map a a (idf a) t) t (Cons a h) ((proof id for map) a t)
  }

pub proof fusion for map
      (a : Type) (b : Type) (c : Type) (g : b → c) (h : a → b) (xs : List a)
    : Equal (List c) (map a c (comp a b c g h) xs) (map b c g (map a b h xs)) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        (List c)
        (List c)
        (map a c (comp a b c g h) rest)
        (map b c g (map a b h rest))
        (Cons c (g (h x)))
        ((proof fusion for map) a b c g h rest)
  }

pub proof append for map
      (a : Type) (b : Type) (f : a → b) (xs : List a) (ys : List a)
    : Equal
        (List b)
        (map a b f (list_append a xs ys))
        (list_append b (map a b f xs) (map a b f ys)) =
  match xs {
    Nil ↦ Refl;
    Cons head tail ↦
      cong
        (List b)
        (List b)
        (map a b f (list_append a tail ys))
        (list_append b (map a b f tail) (map a b f ys))
        (Cons b (f head))
        ((proof append for map) a b f tail ys)
  }

pub fn filter (a : Type) (p : a → Bool) (xs : List a) : List a =
  match xs {
    Nil ↦ Nil a;
    Cons h t ↦
      match p h {
        True ↦ Cons a h (filter a p t);
        False ↦ filter a p t
      }
  }

pub proof append for filter
      (a : Type) (keep : a → Bool) (xs : List a) (ys : List a)
    : Equal
        (List a)
        (filter a keep (list_append a xs ys))
        (list_append a (filter a keep xs) (filter a keep ys)) =
  match xs {
    Nil ↦ Refl;
    Cons head tail ↦
      filter_keep_step_append
        a
        head
        (filter a keep (list_append a tail ys))
        (filter a keep tail)
        (filter a keep ys)
        ((proof append for filter) a keep tail ys)
        (keep head)
  }

pub proof length for filter
      (a : Type) (keep : a → Bool) (xs : List a)
    : IsTrue (leq_nat (length a (filter a keep xs)) (length a xs)) =
  match xs {
    Nil ↦ Proved;
    Cons head tail ↦
      filter_keep_step_length
        a
        head
        (filter a keep tail)
        (length a tail)
        ((proof length for filter) a keep tail)
        (keep head)
  }

pub proof empty_if_none for filter
      (a : Type) (p : a → Bool) (xs : List a)
    : ((y : a) → list_elem a y xs → Equal Bool (p y) False)
      → Equal (List a) (filter a p xs) (Nil a) =
  match xs {
    Nil ↦ λnone. Proved;
    Cons h t ↦
      λnone.
        derived_filter_none_cons
          a
          p
          h
          t
          (none h (list_elem_head a h t))
          ((proof empty_if_none for filter)
            a
            p
            t
            (λy. λmember. none y (list_elem_later a y h t member)))
  }

theorem derived_filter_none_cons
      (a : Type)
      (p : a → Bool)
      (h : a)
      (t : List a)
      (skip : Equal Bool (p h) False)
      (tail_empty : Equal (List a) (filter a p t) (Nil a))
    : Equal (List a) (filter a p (Cons a h t)) (Nil a) =
  trans
    (List a)
    (filter a p (Cons a h t))
    (filter a p t)
    (Nil a)
    (J
      (λdecision _.
        Equal (List a) (filter_keep_step a h (filter a p t) decision) (filter a p t))
      Refl
      (sym Bool (p h) False skip))
    tail_empty

pub fn is_sorted (a : Type) (leq : a → a → Bool) (xs : List a) : Omega =
  match xs {
    Nil ↦ Top;
    Cons x xs2 ↦
      match xs2 {
        Nil ↦ Top;
        Cons y r ↦ And (Equal Bool (leq x y) True) (is_sorted a leq xs2)
      }
  }

fn mem (a : Type) (eqf : a → a → Bool) (x : a) (xs : List a) : Bool =
  match xs {
    Nil ↦ False;
    Cons h t ↦
      match eqf x h {
        True ↦ True;
        False ↦ mem a eqf x t
      }
  }

pub proof some_below_length for nth
      (a : Type) (n : Nat) (xs : List a)
    : (v : a)
      → Equal (Option a) (nth a n xs) (Some a v)
      → IsTrue (leq_nat (Suc n) (length a xs)) =
  match xs {
    Nil ↦ λv. λh. absurd h;
    Cons head tail ↦
      match n {
        Zero ↦ λv. λh. Proved;
        Suc n2 ↦ λv. λh. (proof some_below_length for nth) a n2 tail v h
      }
  }

pub proof at_or_beyond_is_none for nth
      (a : Type) (n : Nat) (xs : List a)
    : IsTrue (leq_nat (length a xs) n) → Equal (Option a) (nth a n xs) (None a) =
  match xs {
    Nil ↦ λh. Proved;
    Cons head tail ↦
      match n {
        Zero ↦ λh. absurd h;
        Suc n2 ↦ λh. (proof at_or_beyond_is_none for nth) a n2 tail h
      }
  }

theorem take_drop_decomposition
      (a : Type) (n : Nat) (xs : List a)
    : Equal (List a) (list_append a (take a n xs) (drop a n xs)) xs =
  match n {
    Zero ↦ Refl;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons h t ↦
          cong
            (List a)
            (List a)
            (list_append a (take a m t) (drop a m t))
            t
            (Cons a h)
            (take_drop_decomposition a m t)
      }
  }

pub proof left_unit for list_append
      (a : Type) (xs : List a)
    : Equal (List a) (list_append a (Nil a) xs) xs =
  Refl

pub proof assoc for list_append
      (a : Type) (xs : List a) (ys : List a) (zs : List a)
    : Equal
        (List a)
        (list_append a (list_append a xs ys) zs)
        (list_append a xs (list_append a ys zs)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      cong
        (List a)
        (List a)
        (list_append a (list_append a t ys) zs)
        (list_append a t (list_append a ys zs))
        (Cons a h)
        ((proof assoc for list_append) a t ys zs)
  }

pub proof right_unit for list_append
      (a : Type) (xs : List a)
    : Equal (List a) (list_append a xs (Nil a)) xs =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      cong
        (List a)
        (List a)
        (list_append a t (Nil a))
        t
        (Cons a h)
        ((proof right_unit for list_append) a t)
  }

theorem bool_and_false_right (b : Bool) : Equal Bool (bool_and b False) False =
  match b {
    True ↦ Proved;
    False ↦ Proved
  }

theorem mem_filter_head_true
      (a : Type)
      (eqf : a → a → Bool)
      (p : a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (eb : Equal Bool (p h) True)
    : Equal Bool
        (mem a eqf x (filter a p (Cons a h t)))
        (mem a eqf x (Cons a h (filter a p t))) =
  cong
    Bool
    Bool
    (p h)
    True
    (λq.
      mem
        a
        eqf
        x
        (match q {
          True ↦ Cons a h (filter a p t);
          False ↦ filter a p t
        }))
    eb

theorem mem_filter_head_false
      (a : Type)
      (eqf : a → a → Bool)
      (p : a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (eb : Equal Bool (p h) False)
    : Equal Bool (mem a eqf x (filter a p (Cons a h t))) (mem a eqf x (filter a p t)) =
  cong
    Bool
    Bool
    (p h)
    False
    (λq.
      mem
        a
        eqf
        x
        (match q {
          True ↦ Cons a h (filter a p t);
          False ↦ filter a p t
        }))
    eb

theorem mem_cons_head_true
      (a : Type)
      (eqf : a → a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (ec : Equal Bool (eqf x h) True)
    : Equal Bool (mem a eqf x (Cons a h t)) True =
  cong
    Bool
    Bool
    (eqf x h)
    True
    (λq.
      match q {
        True ↦ True;
        False ↦ mem a eqf x t
      })
    ec

theorem mem_cons_head_false
      (a : Type)
      (eqf : a → a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (ec : Equal Bool (eqf x h) False)
    : Equal Bool (mem a eqf x (Cons a h t)) (mem a eqf x t) =
  cong
    Bool
    Bool
    (eqf x h)
    False
    (λq.
      match q {
        True ↦ True;
        False ↦ mem a eqf x t
      })
    ec

theorem mem_filter_cons_case
      (a : Type)
      (eqf : a → a → Bool)
      (p : a → Bool)
      (x : a)
      (compat : (y : a) → IsTrue (eqf x y) → Equal Bool (p y) (p x))
      (h : a)
      (t : List a)
      (ih : Equal Bool (mem a eqf x (filter a p t)) (bool_and (mem a eqf x t) (p x)))
      (b : Bool)
      (c : Bool)
    : Equal Bool (p h) b
      → Equal Bool (eqf x h) c
      → Equal Bool
        (mem a eqf x (filter a p (Cons a h t)))
        (bool_and (mem a eqf x (Cons a h t)) (p x)) =
  match b {
    True ↦
      match c {
        True ↦
          λeb.
            λec.
              trans
                Bool
                (mem a eqf x (filter a p (Cons a h t)))
                (mem a eqf x (Cons a h (filter a p t)))
                (bool_and (mem a eqf x (Cons a h t)) (p x))
                (mem_filter_head_true a eqf p x h t eb)
                (trans
                  Bool
                  (mem a eqf x (Cons a h (filter a p t)))
                  True
                  (bool_and (mem a eqf x (Cons a h t)) (p x))
                  (mem_cons_head_true a eqf x h (filter a p t) ec)
                  (trans
                    Bool
                    True
                    (p x)
                    (bool_and (mem a eqf x (Cons a h t)) (p x))
                    (trans Bool True (p h) (p x) (sym Bool (p h) True eb) (compat h ec))
                    (sym
                      Bool
                      (bool_and (mem a eqf x (Cons a h t)) (p x))
                      (p x)
                      (cong
                        Bool
                        Bool
                        (mem a eqf x (Cons a h t))
                        True
                        (λq. bool_and q (p x))
                        (mem_cons_head_true a eqf x h t ec)))));
        False ↦
          λeb.
            λec.
              trans
                Bool
                (mem a eqf x (filter a p (Cons a h t)))
                (mem a eqf x (Cons a h (filter a p t)))
                (bool_and (mem a eqf x (Cons a h t)) (p x))
                (mem_filter_head_true a eqf p x h t eb)
                (trans
                  Bool
                  (mem a eqf x (Cons a h (filter a p t)))
                  (mem a eqf x (filter a p t))
                  (bool_and (mem a eqf x (Cons a h t)) (p x))
                  (mem_cons_head_false a eqf x h (filter a p t) ec)
                  (trans
                    Bool
                    (mem a eqf x (filter a p t))
                    (bool_and (mem a eqf x t) (p x))
                    (bool_and (mem a eqf x (Cons a h t)) (p x))
                    ih
                    (sym
                      Bool
                      (bool_and (mem a eqf x (Cons a h t)) (p x))
                      (bool_and (mem a eqf x t) (p x))
                      (cong
                        Bool
                        Bool
                        (mem a eqf x (Cons a h t))
                        (mem a eqf x t)
                        (λq. bool_and q (p x))
                        (mem_cons_head_false a eqf x h t ec)))))
      };
    False ↦
      match c {
        True ↦
          λeb.
            λec.
              trans
                Bool
                (mem a eqf x (filter a p (Cons a h t)))
                False
                (bool_and (mem a eqf x (Cons a h t)) (p x))
                (trans
                  Bool
                  (mem a eqf x (filter a p (Cons a h t)))
                  (bool_and (mem a eqf x t) (p x))
                  False
                  (trans
                    Bool
                    (mem a eqf x (filter a p (Cons a h t)))
                    (mem a eqf x (filter a p t))
                    (bool_and (mem a eqf x t) (p x))
                    (mem_filter_head_false a eqf p x h t eb)
                    ih)
                  (trans
                    Bool
                    (bool_and (mem a eqf x t) (p x))
                    (bool_and (mem a eqf x t) False)
                    False
                    (cong
                      Bool
                      Bool
                      (p x)
                      False
                      (λq. bool_and (mem a eqf x t) q)
                      (trans Bool (p x) (p h) False (sym Bool (p h) (p x) (compat h ec)) eb))
                    (bool_and_false_right (mem a eqf x t))))
                (sym
                  Bool
                  (bool_and (mem a eqf x (Cons a h t)) (p x))
                  False
                  (trans
                    Bool
                    (bool_and (mem a eqf x (Cons a h t)) (p x))
                    (p x)
                    False
                    (cong
                      Bool
                      Bool
                      (mem a eqf x (Cons a h t))
                      True
                      (λq. bool_and q (p x))
                      (mem_cons_head_true a eqf x h t ec))
                    (trans Bool (p x) (p h) False (sym Bool (p h) (p x) (compat h ec)) eb)));
        False ↦
          λeb.
            λec.
              trans
                Bool
                (mem a eqf x (filter a p (Cons a h t)))
                (mem a eqf x (filter a p t))
                (bool_and (mem a eqf x (Cons a h t)) (p x))
                (mem_filter_head_false a eqf p x h t eb)
                (trans
                  Bool
                  (mem a eqf x (filter a p t))
                  (bool_and (mem a eqf x t) (p x))
                  (bool_and (mem a eqf x (Cons a h t)) (p x))
                  ih
                  (sym
                    Bool
                    (bool_and (mem a eqf x (Cons a h t)) (p x))
                    (bool_and (mem a eqf x t) (p x))
                    (cong
                      Bool
                      Bool
                      (mem a eqf x (Cons a h t))
                      (mem a eqf x t)
                      (λq. bool_and q (p x))
                      (mem_cons_head_false a eqf x h t ec))))
      }
  }

theorem mem_filter
      (a : Type)
      (eqf : a → a → Bool)
      (p : a → Bool)
      (x : a)
      (compat : (y : a) → IsTrue (eqf x y) → Equal Bool (p y) (p x))
      (xs : List a)
    : Equal Bool (mem a eqf x (filter a p xs)) (bool_and (mem a eqf x xs) (p x)) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      mem_filter_cons_case
        a
        eqf
        p
        x
        compat
        h
        t
        (mem_filter a eqf p x compat t)
        (p h)
        (eqf x h)
        (Refl)
        (Refl)
  }

theorem mem_filter_sound_cons_case
      (a : Type)
      (eqf : a → a → Bool)
      (p : a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (ih : IsTrue (mem a eqf x (filter a p t)) → IsTrue (mem a eqf x t))
      (b : Bool)
      (c : Bool)
    : Equal Bool (p h) b
      → Equal Bool (eqf x h) c
      → IsTrue (mem a eqf x (filter a p (Cons a h t)))
      → IsTrue (mem a eqf x (Cons a h t)) =
  match c {
    True ↦ λeb. λec. λhm. mem_cons_head_true a eqf x h t ec;
    False ↦
      match b {
        True ↦
          λeb.
            λec.
              λhm.
                trans
                  Bool
                  (mem a eqf x (Cons a h t))
                  (mem a eqf x t)
                  True
                  (mem_cons_head_false a eqf x h t ec)
                  (ih
                    (trans
                      Bool
                      (mem a eqf x (filter a p t))
                      (mem a eqf x (filter a p (Cons a h t)))
                      True
                      (sym
                        Bool
                        (mem a eqf x (filter a p (Cons a h t)))
                        (mem a eqf x (filter a p t))
                        (trans
                          Bool
                          (mem a eqf x (filter a p (Cons a h t)))
                          (mem a eqf x (Cons a h (filter a p t)))
                          (mem a eqf x (filter a p t))
                          (mem_filter_head_true a eqf p x h t eb)
                          (mem_cons_head_false a eqf x h (filter a p t) ec)))
                      hm));
        False ↦
          λeb.
            λec.
              λhm.
                trans
                  Bool
                  (mem a eqf x (Cons a h t))
                  (mem a eqf x t)
                  True
                  (mem_cons_head_false a eqf x h t ec)
                  (ih
                    (trans
                      Bool
                      (mem a eqf x (filter a p t))
                      (mem a eqf x (filter a p (Cons a h t)))
                      True
                      (sym
                        Bool
                        (mem a eqf x (filter a p (Cons a h t)))
                        (mem a eqf x (filter a p t))
                        (mem_filter_head_false a eqf p x h t eb))
                      hm))
      }
  }

theorem mem_filter_sound
      (a : Type) (eqf : a → a → Bool) (p : a → Bool) (x : a) (xs : List a)
    : IsTrue (mem a eqf x (filter a p xs)) → IsTrue (mem a eqf x xs) =
  match xs {
    Nil ↦ λhm. absurd hm;
    Cons h t ↦
      mem_filter_sound_cons_case
        a
        eqf
        p
        x
        h
        t
        (mem_filter_sound a eqf p x t)
        (p h)
        (eqf x h)
        (Refl)
        (Refl)
  }

pub proof length for list_append
      (a : Type) (xs : List a) (ys : List a)
    : Equal Nat (length a (list_append a xs ys)) (add (length a xs) (length a ys)) =
  match xs {
    Nil ↦ sym Nat (add Zero (length a ys)) (length a ys) ((proof zero_l for add) (length a ys));
    Cons head tail ↦
      trans
        Nat
        (length a (list_append a (Cons a head tail) ys))
        (Suc (add (length a tail) (length a ys)))
        (add (length a (Cons a head tail)) (length a ys))
        (cong
          Nat
          Nat
          (length a (list_append a tail ys))
          (add (length a tail) (length a ys))
          Suc
          (list_append::length a tail ys))
        (sym
          Nat
          (add (Suc (length a tail)) (length a ys))
          (Suc (add (length a tail) (length a ys)))
          ((proof suc_l for add) (length a tail) (length a ys)))
  }

theorem length_drop
      (a : Type) (n : Nat) (xs : List a)
    : Equal Nat (length a (drop a n xs)) (sub (length a xs) n) =
  match n {
    Zero ↦ Refl;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons head tail ↦ length_drop a m tail
      }
  }

theorem map_length
      (a : Type) (b : Type) (f : a → b) (xs : List a)
    : Equal Nat (length b (map a b f xs)) (length a xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦ cong Nat Nat (length b (map a b f t)) (length a t) Suc (map_length a b f t)
  }

theorem length_take_min
      (a : Type) (n : Nat) (xs : List a)
    : Equal Nat (length a (take a n xs)) (min n (length a xs)) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons h t ↦
          cong Nat Nat (length a (take a m t)) (min m (length a t)) Suc (length_take_min a m t)
      }
  }

pub proof length for take
      (a : Type) (n : Nat) (xs : List a)
    : Equal Nat (length a (take a n xs)) (min n (length a xs)) =
  length_take_min a n xs

pub proof member for take
      (a : Type) (n : Nat) (xs : List a) (y : a)
    : list_elem a y (take a n xs) → list_elem a y xs =
  match n {
    Zero ↦ λmember. absurd member;
    Suc m ↦
      match xs {
        Nil ↦ λmember. absurd member;
        Cons h t ↦
          λmember.
            elim_trunc
              (list_elem a y (Cons a h t))
              (λcase.
                match case {
                  Inl same ↦ trunc_intro (Inl (Equal a y h) (list_elem a y t) same);
                  Inr later ↦ list_elem_later a y h t ((proof member for take) a m t y later)
                })
              member
      }
  }

pub proof sorted for take
      (a : Type) (le : a → a → Bool) (n : Nat) (xs : List a)
    : is_sorted a le xs → is_sorted a le (take a n xs) =
  match n {
    Zero ↦ λsorted_xs. Proved;
    Suc m ↦
      match xs {
        Nil ↦ λsorted_xs. Proved;
        Cons h t ↦
          λsorted_xs.
            derived_take_sorted_cons
              a
              le
              h
              t
              m
              sorted_xs
              ((proof sorted for take) a le m t (derived_take_sorted_tail a le h t sorted_xs))
      }
  }

pub proof filter_prefix for take
      (a : Type) (p : a → Bool) (n : Nat) (xs : List a)
    : Equal
        (List a)
        (filter a p (take a n xs))
        (take a (length a (filter a p (take a n xs))) (filter a p xs)) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons h t ↦
          derived_take_filter_step
            a
            h
            (filter a p (take a m t))
            (filter a p t)
            ((proof filter_prefix for take) a p m t)
            (p h)
      }
  }

pub proof prefix for take
      (a : Type) (k : Nat) (n : Nat) (xs : List a)
    : Equal Bool (leq_nat k n) True → Equal (List a) (take a k (take a n xs)) (take a k xs) =
  match k {
    Zero ↦ λbounded. Proved;
    Suc j ↦
      match n {
        Zero ↦ λbounded. absurd bounded;
        Suc p ↦
          match xs {
            Nil ↦ λbounded. Proved;
            Cons h t ↦
              λbounded.
                cong
                  (List a)
                  (List a)
                  (take a j (take a p t))
                  (take a j t)
                  (λrest. Cons a h rest)
                  ((proof prefix for take) a j p t bounded)
          }
      }
  }

pub proof saturated for take
      (a : Type) (n : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) n) True → Equal (List a) (take a n xs) xs =
  match n {
    Zero ↦
      match xs {
        Nil ↦ λcovered. Proved;
        Cons h t ↦ λcovered. absurd covered
      };
    Suc m ↦
      match xs {
        Nil ↦ λcovered. Proved;
        Cons h t ↦
          λcovered.
            cong
              (List a)
              (List a)
              (take a m t)
              t
              (λrest. Cons a h rest)
              ((proof saturated for take) a m t covered)
      }
  }

pub proof map for take
      (a : Type) (b : Type) (f : a → b) (n : Nat) (xs : List a)
    : Equal (List b) (map a b f (take a n xs)) (take b n (map a b f xs)) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons h t ↦
          cong
            (List b)
            (List b)
            (map a b f (take a m t))
            (take b m (map a b f t))
            (Cons b (f h))
            ((proof map for take) a b f m t)
      }
  }

theorem derived_take_sorted_tail
      (a : Type) (le : a → a → Bool) (h : a) (t : List a)
    : is_sorted a le (Cons a h t) → is_sorted a le t =
  match t {
    Nil ↦ λsorted_xs. Proved;
    Cons j rest ↦
      λsorted_xs. and_snd (Equal Bool (le h j) True) (is_sorted a le (Cons a j rest)) sorted_xs
  }

theorem derived_take_sorted_cons
      (a : Type) (le : a → a → Bool) (h : a) (t : List a) (n : Nat)
    : is_sorted a le (Cons a h t)
      → is_sorted a le (take a n t)
      → is_sorted a le (Cons a h (take a n t)) =
  match n {
    Zero ↦ λsorted_xs. λsorted_tail. Proved;
    Suc m ↦
      match t {
        Nil ↦ λsorted_xs. λsorted_tail. Proved;
        Cons j rest ↦
          λsorted_xs.
            λsorted_tail.
              and_intro
                (Equal Bool (le h j) True)
                (is_sorted a le (take a (Suc m) (Cons a j rest)))
                (and_fst (Equal Bool (le h j) True) (is_sorted a le (Cons a j rest)) sorted_xs)
                sorted_tail
      }
  }

theorem derived_take_filter_step
      (a : Type)
      (h : a)
      (selected : List a)
      (all : List a)
      (prefix : Equal (List a) selected (take a (length a selected) all))
      (decision : Bool)
    : Equal
        (List a)
        (filter_keep_step a h selected decision)
        (take
          a
          (length a (filter_keep_step a h selected decision))
          (filter_keep_step a h all decision)) =
  match decision {
    True ↦
      cong
        (List a)
        (List a)
        selected
        (take a (length a selected) all)
        (λrest. Cons a h rest)
        prefix;
    False ↦ prefix
  }
```

```ken example
theorem derived_example_length_drop_generic
      (a : Type) (n : Nat) (xs : List a)
    : Equal Nat (length a (drop a n xs)) (sub (length a xs) n) =
  length_drop a n xs
```

```ken example
theorem derived_example_filter_membership_generic_consumer
      (a : Type)
      (eqf : a → a → Bool)
      (p : a → Bool)
      (x : a)
      (compat : (y : a) → IsTrue (eqf x y) → Equal Bool (p y) (p x))
      (xs : List a)
    : Equal Bool (mem a eqf x (filter a p xs)) (bool_and (mem a eqf x xs) (p x)) =
  mem_filter a eqf p x compat xs

theorem derived_example_filter_sound_generic_consumer
      (a : Type)
      (eqf : a → a → Bool)
      (p : a → Bool)
      (x : a)
      (xs : List a)
      (membership : IsTrue (mem a eqf x (filter a p xs)))
    : IsTrue (mem a eqf x xs) =
  mem_filter_sound a eqf p x xs membership
```

```ken example
fn derived_example_equal_any (x : Nat) (y : Nat) : Bool = True

fn derived_example_equal_nat (x : Nat) (y : Nat) : Bool =
  match x {
    Zero ↦
      match y {
        Zero ↦ True;
        Suc k ↦ False
      };
    Suc k ↦
      match y {
        Zero ↦ False;
        Suc j ↦ derived_example_equal_nat k j
      }
  }

fn derived_example_is_zero (y : Nat) : Bool =
  match y {
    Zero ↦ True;
    Suc k ↦ False
  }

const derived_example_x : Nat = Suc Zero

const derived_example_xs : List Nat = Cons Nat Zero (Nil Nat)

const derived_example_unconstrained_left : Bool =
  mem
    Nat
    derived_example_equal_any
    derived_example_x
    (filter Nat derived_example_is_zero derived_example_xs)

const derived_example_unconstrained_right : Bool =
  bool_and
    (mem Nat derived_example_equal_any derived_example_x derived_example_xs)
    (derived_example_is_zero derived_example_x)

const derived_example_nat_equality_left : Bool =
  mem
    Nat
    derived_example_equal_nat
    derived_example_x
    (filter Nat derived_example_is_zero derived_example_xs)

const derived_example_nat_equality_right : Bool =
  bool_and
    (mem Nat derived_example_equal_nat derived_example_x derived_example_xs)
    (derived_example_is_zero derived_example_x)

theorem derived_example_unconstrained_left_true
    : Equal Bool derived_example_unconstrained_left True =
  Proved

theorem derived_example_unconstrained_right_false
    : Equal Bool derived_example_unconstrained_right False =
  Proved

theorem derived_example_nat_equality_left_false
    : Equal Bool derived_example_nat_equality_left False =
  Proved

theorem derived_example_nat_equality_right_false
    : Equal Bool derived_example_nat_equality_right False =
  Proved

theorem derived_example_compatible_nat_equality
    : Equal Bool derived_example_nat_equality_left derived_example_nat_equality_right =
  Proved
```

### 4.2 DS-4 — five more `List` combinators completing the floor

`reverse`/`zip`/`concat_map`/`range`/`foldl`, each an ordinary
structural-recursion `fn` in the same style as `§4.1` — zero new kernel
feature, zero `trusted_base()` delta. `reverse` is `reverse_onto` with nothing
behind it, so it takes one step for each element and only calls in tail
position: a list of any length can be reversed. It does not unfold to
`list_append` at a `Cons`. The checked `reverse::cons` law states that equation,
and a proof that goes through a list element by element uses it at each step.
`reverse::append` reverses two joined lists: each is reversed, and they change
places. Its instance at a list of one element says that the last element comes
first. `reverse::perm` preserves each element count for any comparator, and
`reverse::involutive` recovers a list from its reversed view.
The exported `zip` truncates at the shorter list (`Nil` on either empty), NOT the
length-indexed `Vec` zip:
this is ordinary non-dependent recursion carrying none of the
sibling-convoy/dependent-match capability gate that a length-indexed zip
would need — fully mechanical. Its projection proofs split both lists:
when either is empty, both endpoints reduce to `Nil`; when both have heads,
the pair projection reduces and `cong` lifts the tail proof under `Cons`.
`concat_map` retains its two structural
(`Nil`/`Cons`) equations and a private distributivity proof over
`list_append`. Its step lifts the tail
induction hypothesis through head-list append, then reverses
`list_append::assoc` to meet the other side. There is no bespoke length law:
that would need a `sum` combinator not in this floor
(subsume-don't-proliferate).
`range n` produces `[0, 1, .., n-1]` via a `start`-threaded helper
(`range_from`) so the recursion is structural on `n` while the contents
count up. `foldl` comes from `Data.Collections.List` and is re-exported here. It
ships with only its two structural equations — no `foldl`/`foldr` relationship
law, since `foldr` is not in this floor and inventing one solely to state a law
here would be exactly the proliferation this package avoids elsewhere.

```ken
pub fn reverse (a : Type) (xs : List a) : List a = reverse_onto a xs (Nil a)

pub proof cons for reverse
      (a : Type) (x : a) (rest : List a)
    : Equal
        (List a)
        (reverse a (Cons a x rest))
        (list_append a (reverse a rest) (Cons a x (Nil a))) =
  reverse_onto::append a rest (Nil a) (Cons a x (Nil a))

theorem reverse_onto_joined
      (a : Type) (xs : List a) (ys : List a) (later : List a)
    : Equal
        (List a)
        (reverse_onto a (list_append a xs ys) later)
        (reverse_onto a ys (reverse_onto a xs later)) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦ reverse_onto_joined a rest ys (Cons a x later)
  }

pub proof append for reverse
      (a : Type) (xs : List a) (ys : List a)
    : Equal
        (List a)
        (reverse a (list_append a xs ys))
        (list_append a (reverse a ys) (reverse a xs)) =
  trans
    (List a)
    (reverse a (list_append a xs ys))
    (reverse_onto a ys (reverse a xs))
    (list_append a (reverse a ys) (reverse a xs))
    (reverse_onto_joined a xs ys (Nil a))
    (reverse_onto::append a ys (Nil a) (reverse a xs))

pub proof involutive for reverse
      (a : Type) (xs : List a)
    : Equal (List a) (reverse a (reverse a xs)) xs =
  trans
    (List a)
    (reverse a (reverse a xs))
    (list_append a xs (Nil a))
    xs
    (reverse_onto::twice a xs (Nil a) (Nil a))
    (list_append::right_unit a xs)

pub proof perm for reverse
      (a : Type) (eqf : a → a → Bool) (xs : List a)
    : Perm a eqf xs (reverse a xs) =
  match xs {
    Nil ↦ λq. Proved;
    Cons h t ↦
      λq.
        trans
          Nat
          (count a eqf q (Cons a h t))
          (add (count a eqf q t) (count a eqf q (Cons a h (Nil a))))
          (count a eqf q (reverse a (Cons a h t)))
          (count_cons_case a eqf q h t (eqf q h) Refl)
          (trans
            Nat
            (add (count a eqf q t) (count a eqf q (Cons a h (Nil a))))
            (add (count a eqf q (reverse a t)) (count a eqf q (Cons a h (Nil a))))
            (count a eqf q (reverse a (Cons a h t)))
            (cong
              Nat
              Nat
              (count a eqf q t)
              (count a eqf q (reverse a t))
              (λn. add n (count a eqf q (Cons a h (Nil a))))
              (reverse::perm a eqf t q))
            (sym
              Nat
              (count a eqf q (reverse a (Cons a h t)))
              (add (count a eqf q (reverse a t)) (count a eqf q (Cons a h (Nil a))))
              (trans
                Nat
                (count a eqf q (reverse a (Cons a h t)))
                (count a eqf q (list_append a (reverse a t) (Cons a h (Nil a))))
                (add (count a eqf q (reverse a t)) (count a eqf q (Cons a h (Nil a))))
                (cong
                  (List a)
                  Nat
                  (reverse a (Cons a h t))
                  (list_append a (reverse a t) (Cons a h (Nil a)))
                  (count a eqf q)
                  (reverse::cons a h t))
                (list_append::count a eqf q (reverse a t) (Cons a h (Nil a))))))
  }

theorem append_length_snoc
      (a : Type) (xs : List a) (y : a)
    : Equal Nat (length a (list_append a xs (Cons a y (Nil a)))) (Suc (length a xs)) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      cong
        Nat
        Nat
        (length a (list_append a t (Cons a y (Nil a))))
        (Suc (length a t))
        Suc
        (append_length_snoc a t y)
  }

pub theorem reverse_length
      (a : Type) (xs : List a)
    : Equal Nat (length a (reverse a xs)) (length a xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      let turned_tail : List a =
        list_append a (reverse a t) (Cons a h (Nil a))
      in
        trans
          Nat
          (length a (reverse a (Cons a h t)))
          (length a turned_tail)
          (Suc (length a t))
          (cong
            (List a)
            Nat
            (reverse a (Cons a h t))
            turned_tail
            (length a)
            (reverse::cons a h t))
          (trans
            Nat
            (length a turned_tail)
            (Suc (length a (reverse a t)))
            (Suc (length a t))
            (append_length_snoc a (reverse a t) h)
            (cong Nat Nat (length a (reverse a t)) (length a t) Suc (reverse_length a t)))
  }

fn zip (a : Type) (b : Type) (xs : List a) (ys : List b) : List (Pair a b) =
  match xs {
    Nil ↦ Nil (Pair a b);
    Cons h t ↦
      match ys {
        Nil ↦ Nil (Pair a b);
        Cons h2 t2 ↦ Cons (Pair a b) (mk_pair a b h h2) (zip a b t t2)
      }
  }

theorem zip_length
      (a : Type) (b : Type) (xs : List a) (ys : List b)
    : Equal Nat (length (Pair a b) (zip a b xs ys)) (min (length a xs) (length b ys)) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      match ys {
        Nil ↦ Proved;
        Cons h2 t2 ↦
          cong
            Nat
            Nat
            (length (Pair a b) (zip a b t t2))
            (min (length a t) (length b t2))
            Suc
            (zip_length a b t t2)
      }
  }

theorem zip_fst
      (a : Type) (b : Type) (xs : List a) (ys : List b)
    : Equal
        (List a)
        (map (Pair a b) a (pair_fst a b) (zip a b xs ys))
        (take a (length b ys) xs) =
  match xs {
    Nil ↦
      match ys {
        Nil ↦ Proved;
        Cons h2 t2 ↦ Proved
      };
    Cons h t ↦
      match ys {
        Nil ↦ Proved;
        Cons h2 t2 ↦
          cong
            (List a)
            (List a)
            (map (Pair a b) a (pair_fst a b) (zip a b t t2))
            (take a (length b t2) t)
            (Cons a h)
            (zip_fst a b t t2)
      }
  }

theorem zip_snd
      (a : Type) (b : Type) (xs : List a) (ys : List b)
    : Equal
        (List b)
        (map (Pair a b) b (pair_snd a b) (zip a b xs ys))
        (take b (length a xs) ys) =
  match xs {
    Nil ↦
      match ys {
        Nil ↦ Proved;
        Cons h2 t2 ↦ Proved
      };
    Cons h t ↦
      match ys {
        Nil ↦ Proved;
        Cons h2 t2 ↦
          cong
            (List b)
            (List b)
            (map (Pair a b) b (pair_snd a b) (zip a b t t2))
            (take b (length a t) t2)
            (Cons b h2)
            (zip_snd a b t t2)
      }
  }

pub fn concat_map (a : Type) (b : Type) (f : a → List b) (xs : List a) : List b =
  match xs {
    Nil ↦ Nil b;
    Cons h t ↦ list_append b (f h) (concat_map a b f t)
  }

pub theorem concat_map_append
      (a : Type) (b : Type) (f : a → List b) (xs : List a) (ys : List a)
    : Equal
        (List b)
        (concat_map a b f (list_append a xs ys))
        (list_append b (concat_map a b f xs) (concat_map a b f ys)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      let
        head_segment = f h;
        mapped_tail = concat_map a b f t;
        mapped_suffix = concat_map a b f ys;
        mapped_appended_tail = concat_map a b f (list_append a t ys);
        right_associated = list_append b head_segment (list_append b mapped_tail mapped_suffix);
        left_associated = list_append b (list_append b head_segment mapped_tail) mapped_suffix
      in
        trans
          (List b)
          (list_append b head_segment mapped_appended_tail)
          right_associated
          left_associated
          (cong
            (List b)
            (List b)
            mapped_appended_tail
            (list_append b mapped_tail mapped_suffix)
            (λw. list_append b head_segment w)
            (concat_map_append a b f t ys))
          (sym
            (List b)
            left_associated
            right_associated
            ((proof assoc for list_append) b head_segment mapped_tail mapped_suffix))
  }

fn range_from (start : Nat) (n : Nat) : List Nat =
  match n {
    Zero ↦ Nil Nat;
    Suc m ↦ Cons Nat start (range_from (Suc start) m)
  }

fn range (n : Nat) : List Nat = range_from Zero n

theorem range_from_length
      (start : Nat) (n : Nat)
    : Equal Nat (length Nat (range_from start n)) n =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      cong
        Nat
        Nat
        (length Nat (range_from (Suc start) m))
        m
        Suc
        (range_from_length (Suc start) m)
  }

theorem range_length (n : Nat) : Equal Nat (length Nat (range n)) n = range_from_length Zero n
```

The length laws count the generated elements. The content laws identify each
in-bounds element: the first element is `start`, and advancing the index
advances the threaded starting value. Specializing to `Zero` gives the
index as the value of each element of `range n`.

```ken
theorem range_from_nth
      (start : Nat) (n : Nat)
    : (i : Nat)
      → IsTrue (leq_nat (Suc i) n)
      → Equal (Option Nat) (nth Nat i (range_from start n)) (Some Nat (add start i)) =
  match n {
    Zero ↦ λi. λbelow. absurd below;
    Suc m ↦
      λi.
        match i {
          Zero ↦ λbelow. Refl;
          Suc i2 ↦
            λbelow.
              trans
                (Option Nat)
                (nth Nat i2 (range_from (Suc start) m))
                (Some Nat (add (Suc start) i2))
                (Some Nat (add start (Suc i2)))
                (range_from_nth (Suc start) m i2 below)
                (cong
                  Nat
                  (Option Nat)
                  (add (Suc start) i2)
                  (Suc (add start i2))
                  (Some Nat)
                  ((proof suc_l for add) start i2))
        }
  }

theorem range_nth
      (n : Nat) (i : Nat)
    : IsTrue (leq_nat (Suc i) n) → Equal (Option Nat) (nth Nat i (range n)) (Some Nat i) =
  λbelow.
    trans
      (Option Nat)
      (nth Nat i (range n))
      (Some Nat (add Zero i))
      (Some Nat i)
      (range_from_nth Zero n i below)
      (cong Nat (Option Nat) (add Zero i) i (Some Nat) ((proof zero_l for add) i))
```

### 4.3 CAT-3 D2 — generic insertion sort and `List Bool` laws

`Perm` is the public comparator-indexed count/multiset equality surface —
an ordinary `Prop`-valued function over an explicit comparator, never a raw
proof-relevant inductive family — not the older prelude truncation
relation; a consumer that loads this package gets the executable
comparator-indexed form the verified `List Bool` carrier needs. `insert`/
`sort` are the ordinary transparent generic combinators; the proofs below
specialize them to `List Bool` under `bool_leq`, showing the specialized
`sort_bool` (a direct case-split implementation, not `sort` applied to
`bool_leq`) is both order-preserving (`sort_bool_sorted`) and a genuine
permutation of its input (`sort_bool_perm`, via the two count-preservation
lemmas for `True`/`False`). The generic `insert` preserves every count
for any comparator, and `sort` preserves counts and is sorted when the
comparator is total. Their new
membership and length laws hold without comparator hypotheses; stable-class
laws preserve each equal-cost class's input order when the comparator is
also transitive. `sort::take_append` states that selecting a prefix after
sorting an append equals sorting and selecting a prefix after each part has
first been sorted and truncated at the same bound; it needs totality and
transitivity, not a premise about the bound or the input lists.
`insert::map` and `sort::map` commute with mapping when `f` carries `le1` to
`le2`: every comparison gives the same Boolean before and after mapping.
Thus even tied elements follow the same insertion decisions. Inserting into
`Nil` gives identical singleton lists whose mapped element is abstract, so
`Refl` closes that case. On `Cons`, the private decision lemma rules out
mixed comparisons and uses the tail equality when both comparisons are
false. Sorting then uses `insert::map` at each step; its `Nil` equality
reduces and closes with `Proved`.
`sort::sorted_fixed` shows that sorting an already sorted list leaves it
unchanged, without assuming totality or transitivity. The proof fixes the
sorted tail by induction, then uses the head-order fact to show that
insertion keeps the head in place.
`list_sorted_head_bounded` makes the transitivity premise
explicit when extending an adjacent order fact to a later list member.

```ken
pub fn eq_from_ord (a : Type) (le : a → a → Bool) (x : a) (y : a) : Bool =
  bool_and (le x y) (le y x)

pub fn count (a : Type) (eqf : a → a → Bool) (x : a) (xs : List a) : Nat =
  match xs {
    Nil ↦ Zero;
    Cons h t ↦
      match eqf x h {
        True ↦ Suc (count a eqf x t);
        False ↦ count a eqf x t
      }
  }

pub fn Perm (a : Type) (eqf : a → a → Bool) (xs : List a) (ys : List a) : Prop =
  (x : a) → Equal Nat (count a eqf x xs) (count a eqf x ys)

pub fn insert (a : Type) (le : a → a → Bool) (x : a) (xs : List a) : List a =
  match xs {
    Nil ↦ Cons a x (Nil a);
    Cons h t ↦
      match le x h {
        True ↦ Cons a x (Cons a h t);
        False ↦ Cons a h (insert a le x t)
      }
  }

pub fn sort (a : Type) (le : a → a → Bool) (xs : List a) : List a =
  match xs {
    Nil ↦ Nil a;
    Cons h t ↦ insert a le h (sort a le t)
  }

pub proof sorted for insert
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (x : a)
      (xs : List a)
    : is_sorted a le xs → is_sorted a le (insert a le x xs) =
  match xs {
    Nil ↦ λsorted_xs. Proved;
    Cons h t ↦
      derived_sort_insert_sorted_cons_case
        a
        le
        total
        x
        h
        t
        (insert::sorted a le total x t)
        (le x h)
        Refl
  }

pub proof sorted for sort
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (xs : List a)
    : is_sorted a le (sort a le xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦ insert::sorted a le total h (sort a le t) (sort::sorted a le total t)
  }

pub proof count for insert
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a) (eqf : a → a → Bool) (q : a)
    : Equal Nat (count a eqf q (Cons a x xs)) (count a eqf q (insert a le x xs)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      derived_sort_insert_count_cons_case
        a
        le
        x
        h
        t
        eqf
        q
        (insert::count a le x t eqf q)
        (le x h)
        Refl
  }

pub proof perm for sort
      (a : Type) (le : a → a → Bool) (xs : List a) (eqf : a → a → Bool)
    : Perm a eqf xs (sort a le xs) =
  match xs {
    Nil ↦ λq. Proved;
    Cons h t ↦
      λq.
        let
          original_count = count a eqf q (Cons a h t);
          tail_sorted_count = count a eqf q (Cons a h (sort a le t));
          final_count = count a eqf q (insert a le h (sort a le t));
          tail_counts_equal =
            derived_sort_count_cons_cong a eqf q h t (sort a le t) (sort::perm a le t eqf q);
          insertion_counts_equal = insert::count a le h (sort a le t) eqf q
        in
          trans
            Nat
            original_count
            tail_sorted_count
            final_count
            tail_counts_equal
            insertion_counts_equal
  }

pub proof member for insert
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a) (y : a)
    : list_elem a y (insert a le x xs) → list_elem a y (Cons a x xs) =
  match xs {
    Nil ↦ λmember. member;
    Cons h t ↦
      derived_insert_member_cons_case
        a
        le
        x
        h
        t
        y
        ((proof member for insert) a le x t y)
        (le x h)
        Refl
  }

pub proof length for insert
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : Equal Nat (length a (insert a le x xs)) (Suc (length a xs)) =
  derived_length_from_equal_count
    a
    x
    (insert a le x xs)
    (Cons a x xs)
    (sym
      Nat
      (count a (derived_always_true a) x (Cons a x xs))
      (count a (derived_always_true a) x (insert a le x xs))
      ((proof count for insert) a le x xs (derived_always_true a) x))

pub proof length for sort
      (a : Type) (le : a → a → Bool) (xs : List a)
    : Equal Nat (length a (sort a le xs)) (length a xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      derived_length_from_equal_count
        a
        h
        (sort a le (Cons a h t))
        (Cons a h t)
        (sym
          Nat
          (count a (derived_always_true a) h (Cons a h t))
          (count a (derived_always_true a) h (sort a le (Cons a h t)))
          ((proof perm for sort) a le (Cons a h t) (derived_always_true a) h))
  }

pub proof member for sort
      (a : Type) (le : a → a → Bool) (xs : List a) (y : a)
    : list_elem a y (sort a le xs) → list_elem a y xs =
  match xs {
    Nil ↦ λmember. absurd member;
    Cons h t ↦
      λmember.
        derived_sort_member_cons
          a
          h
          t
          (sort a le t)
          y
          ((proof member for sort) a le t y)
          ((proof member for insert) a le h (sort a le t) y member)
  }

pub proof member_complete for sort
      (a : Type) (le : a → a → Bool) (xs : List a) (y : a)
    : list_elem a y xs → list_elem a y (sort a le xs) =
  match xs {
    Nil ↦ λmember. absurd member;
    Cons h t ↦
      λmember.
        insert_member_complete
          a
          le
          h
          (sort a le t)
          y
          (derived_sort_member_cons
            a
            h
            (sort a le t)
            t
            y
            ((proof member_complete for sort) a le t y)
            member)
  }

pub proof stable_class for insert
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (w : a)
      (x : a)
      (xs : List a)
    : Equal
        (List a)
        (filter a (eq_from_ord a le w) (insert a le x xs))
        (filter a (eq_from_ord a le w) (Cons a x xs)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      derived_filter_insert_class_cons_case
        a
        le
        transitive
        w
        x
        h
        t
        ((proof stable_class for insert) a le total transitive w x t)
        (le x h)
        Refl
  }

pub proof stable_class for sort
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (w : a)
      (xs : List a)
    : Equal
        (List a)
        (filter a (eq_from_ord a le w) (sort a le xs))
        (filter a (eq_from_ord a le w) xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      trans
        (List a)
        (filter a (eq_from_ord a le w) (insert a le h (sort a le t)))
        (filter_keep_step
          a
          h
          (filter a (eq_from_ord a le w) (sort a le t))
          (eq_from_ord a le w h))
        (filter_keep_step a h (filter a (eq_from_ord a le w) t) (eq_from_ord a le w h))
        ((proof stable_class for insert) a le total transitive w h (sort a le t))
        (cong
          (List a)
          (List a)
          (filter a (eq_from_ord a le w) (sort a le t))
          (filter a (eq_from_ord a le w) t)
          (λselected. filter_keep_step a h selected (eq_from_ord a le w h))
          ((proof stable_class for sort) a le total transitive w t))
  }

pub proof comparator_cong for insert
      (a : Type)
      (le1 : a → a → Bool)
      (le2 : a → a → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 x y))
      (x : a)
      (xs : List a)
    : Equal (List a) (insert a le1 x xs) (insert a le2 x xs) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      J
        (λr _.
          Equal
            (List a)
            (insert a le1 x (Cons a h t))
            (match le2 x h {
              True ↦ Cons a x (Cons a h t);
              False ↦ Cons a h r
            }))
        (J
          (λd _.
            Equal
              (List a)
              (insert a le1 x (Cons a h t))
              (match d {
                True ↦ Cons a x (Cons a h t);
                False ↦ Cons a h (insert a le1 x t)
              }))
          Refl
          (same_le x h))
        (insert::comparator_cong a le1 le2 same_le x t)
  }

pub proof comparator_cong for sort
      (a : Type)
      (le1 : a → a → Bool)
      (le2 : a → a → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 x y))
      (xs : List a)
    : Equal (List a) (sort a le1 xs) (sort a le2 xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      trans
        (List a)
        (insert a le1 h (sort a le1 t))
        (insert a le2 h (sort a le1 t))
        (insert a le2 h (sort a le2 t))
        ((proof comparator_cong for insert) a le1 le2 same_le h (sort a le1 t))
        (cong
          (List a)
          (List a)
          (sort a le1 t)
          (sort a le2 t)
          (insert a le2 h)
          (sort::comparator_cong a le1 le2 same_le t))
  }

pub proof take_append for sort
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (k : Nat)
      (xs : List a)
      (ys : List a)
    : Equal
        (List a)
        (take a k (sort a le (list_append a xs ys)))
        (take
          a
          k
          (sort a le (list_append a (take a k (sort a le xs)) (take a k (sort a le ys))))) =
  trans
    (List a)
    (take a k (sort a le (list_append a xs ys)))
    (take a k (sort a le (list_append a (take a k (sort a le xs)) ys)))
    (take a k (sort a le (list_append a (take a k (sort a le xs)) (take a k (sort a le ys)))))
    (trans
      (List a)
      (take a k (sort a le (list_append a xs ys)))
      (take a k (sort a le (list_append a (take a k (sort a le xs)) (sort a le ys))))
      (take a k (sort a le (list_append a (take a k (sort a le xs)) ys)))
      (trans
        (List a)
        (take a k (sort a le (list_append a xs ys)))
        (take a k (sort a le (list_append a (sort a le xs) (sort a le ys))))
        (take a k (sort a le (list_append a (take a k (sort a le xs)) (sort a le ys))))
        (cong
          (List a)
          (List a)
          (sort a le (list_append a xs ys))
          (sort a le (list_append a (sort a le xs) (sort a le ys)))
          (take a k)
          (trans
            (List a)
            (sort a le (list_append a xs ys))
            (sort a le (list_append a (sort a le xs) ys))
            (sort a le (list_append a (sort a le xs) (sort a le ys)))
            (derived_sort_append_sorted_left a le total transitive xs ys)
            (derived_sort_append_sort_right a le total (sort a le xs) ys)))
        (derived_take_sort_cut_left
          a
          le
          total
          transitive
          k
          (sort a le xs)
          (sort a le ys)
          ((proof sorted for sort) a le total xs)
          ((proof sorted for sort) a le total ys)))
      (sym
        (List a)
        (take a k (sort a le (list_append a (take a k (sort a le xs)) ys)))
        (take a k (sort a le (list_append a (take a k (sort a le xs)) (sort a le ys))))
        (cong
          (List a)
          (List a)
          (sort a le (list_append a (take a k (sort a le xs)) ys))
          (sort a le (list_append a (take a k (sort a le xs)) (sort a le ys)))
          (take a k)
          (derived_sort_append_sort_right a le total (take a k (sort a le xs)) ys))))
    (derived_take_sort_cut_right a le total k (take a k (sort a le xs)) ys)

pub proof map for insert
      (a : Type)
      (b : Type)
      (f : a → b)
      (le1 : a → a → Bool)
      (le2 : b → b → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 (f x) (f y)))
      (x : a)
      (xs : List a)
    : Equal (List b) (map a b f (insert a le1 x xs)) (insert b le2 (f x) (map a b f xs)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      derived_map_insert_choice
        a
        b
        f
        le1
        le2
        x
        h
        t
        ((proof map for insert) a b f le1 le2 same_le x t)
        (le1 x h)
        (le2 (f x) (f h))
        (same_le x h)
  }

pub proof map for sort
      (a : Type)
      (b : Type)
      (f : a → b)
      (le1 : a → a → Bool)
      (le2 : b → b → Bool)
      (same_le : (x : a) → (y : a) → Equal Bool (le1 x y) (le2 (f x) (f y)))
      (xs : List a)
    : Equal (List b) (map a b f (sort a le1 xs)) (sort b le2 (map a b f xs)) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      trans
        (List b)
        (map a b f (insert a le1 h (sort a le1 t)))
        (insert b le2 (f h) (map a b f (sort a le1 t)))
        (insert b le2 (f h) (sort b le2 (map a b f t)))
        ((proof map for insert) a b f le1 le2 same_le h (sort a le1 t))
        (cong
          (List b)
          (List b)
          (map a b f (sort a le1 t))
          (sort b le2 (map a b f t))
          (insert b le2 (f h))
          ((proof map for sort) a b f le1 le2 same_le t))
  }

pub proof sorted_fixed for sort
      (a : Type) (le : a → a → Bool) (xs : List a)
    : is_sorted a le xs → Equal (List a) (sort a le xs) xs =
  match xs {
    Nil ↦ λsorted_xs. Proved;
    Cons h t ↦
      λsorted_xs.
        trans
          (List a)
          (sort a le (Cons a h t))
          (insert a le h t)
          (Cons a h t)
          (cong
            (List a)
            (List a)
            (sort a le t)
            t
            (insert a le h)
            ((proof sorted_fixed for sort)
              a
              le
              t
              (derived_sort_sorted_tail a le h t sorted_xs)))
          (derived_insert_head_ordered a le h t (derived_sort_sorted_head a le h t sorted_xs))
  }

theorem derived_meet
      (t : Type) (p : t) (m : t) (q : t) (left : Equal t p m) (right : Equal t q m)
    : Equal t p q =
  trans t p m q left (sym t q m right)

theorem derived_insert_cons_true
      (a : Type) (le : a → a → Bool) (x : a) (h : a) (t : List a)
    : Equal Bool (le x h) True
      → Equal (List a) (insert a le x (Cons a h t)) (Cons a x (Cons a h t)) =
  λbefore.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a x (Cons a h t);
            False ↦ Cons a h (insert a le x t)
          })
          (Cons a x (Cons a h t)))
      Refl
      (sym Bool (le x h) True before)

theorem derived_insert_cons_false
      (a : Type) (le : a → a → Bool) (x : a) (h : a) (t : List a)
    : Equal Bool (le x h) False
      → Equal (List a) (insert a le x (Cons a h t)) (Cons a h (insert a le x t)) =
  λafter.
    J
      (λdecision _.
        Equal
          (List a)
          (match decision {
            True ↦ Cons a x (Cons a h t);
            False ↦ Cons a h (insert a le x t)
          })
          (Cons a h (insert a le x t)))
      Refl
      (sym Bool (le x h) False after)

fn derived_map_insert_left
      (a : Type)
      (b : Type)
      (f : a → b)
      (le1 : a → a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (d : Bool)
    : List b =
  map
    a
    b
    f
    (match d {
      True ↦ Cons a x (Cons a h t);
      False ↦ Cons a h (insert a le1 x t)
    })

fn derived_map_insert_right
      (a : Type)
      (b : Type)
      (f : a → b)
      (le2 : b → b → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (d : Bool)
    : List b =
  match d {
    True ↦ Cons b (f x) (Cons b (f h) (map a b f t));
    False ↦ Cons b (f h) (insert b le2 (f x) (map a b f t))
  }

theorem derived_map_insert_choice
      (a : Type)
      (b : Type)
      (f : a → b)
      (le1 : a → a → Bool)
      (le2 : b → b → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (rest : Equal (List b) (map a b f (insert a le1 x t)) (insert b le2 (f x) (map a b f t)))
      (d1 : Bool)
      (d2 : Bool)
    : Equal Bool d1 d2
      → Equal
        (List b)
        (derived_map_insert_left a b f le1 x h t d1)
        (derived_map_insert_right a b f le2 x h t d2) =
  match d1 {
    True ↦
      match d2 {
        True ↦ λsame. Refl;
        False ↦ λsame. absurd same
      };
    False ↦
      match d2 {
        True ↦ λsame. absurd same;
        False ↦
          λsame.
            cong
              (List b)
              (List b)
              (map a b f (insert a le1 x t))
              (insert b le2 (f x) (map a b f t))
              (Cons b (f h))
              rest
      }
  }

theorem derived_insert_head_ordered
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : derived_sort_head_ordered a le x xs → Equal (List a) (insert a le x xs) (Cons a x xs) =
  match xs {
    Nil ↦ λbefore. Refl;
    Cons h t ↦ λbefore. derived_insert_cons_true a le x h t before
  }

theorem derived_le_false_after
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (p : a)
      (q : a)
      (r : a)
      (decision : Bool)
    : Equal Bool (le q r) decision
      → Equal Bool (le p q) True
      → Equal Bool (le p r) False
      → Equal Bool (le q r) False =
  match decision {
    True ↦
      λcomparison.
        λp_before_q.
          λp_after_r.
            absurd
              (trans
                Bool
                True
                (le p r)
                False
                (sym Bool (le p r) True (transitive p q r p_before_q comparison))
                p_after_r);
    False ↦ λcomparison. λp_before_q. λp_after_r. comparison
  }

theorem derived_insert_commute_cons_case
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (h : a)
      (x : a)
      (w : a)
      (rest : List a)
      (after : Equal Bool (le x h) False)
      (ih : Equal
        (List a)
        (insert a le h (insert a le x rest))
        (insert a le x (insert a le h rest)))
      (decision : Bool)
    : Equal Bool (le h w) decision
      → Equal
        (List a)
        (insert a le h (insert a le x (Cons a w rest)))
        (insert a le x (insert a le h (Cons a w rest))) =
  match decision {
    True ↦
      λh_before_w.
        let
          h_before_x = derived_sort_right_of_left_false a le total x h after;
          ordered =
            derived_sort_head_after_insert a le h x (Cons a w rest) h_before_x h_before_w
        in
          derived_meet
            (List a)
            (insert a le h (insert a le x (Cons a w rest)))
            (Cons a h (insert a le x (Cons a w rest)))
            (insert a le x (insert a le h (Cons a w rest)))
            (derived_insert_head_ordered a le h (insert a le x (Cons a w rest)) ordered)
            (trans
              (List a)
              (insert a le x (insert a le h (Cons a w rest)))
              (insert a le x (Cons a h (Cons a w rest)))
              (Cons a h (insert a le x (Cons a w rest)))
              (cong
                (List a)
                (List a)
                (insert a le h (Cons a w rest))
                (Cons a h (Cons a w rest))
                (insert a le x)
                (derived_insert_cons_true a le h w rest h_before_w))
              (derived_insert_cons_false a le x h (Cons a w rest) after));
    False ↦
      λh_after_w.
        let
          h_before_x = derived_sort_right_of_left_false a le total x h after;
          x_after_w =
            derived_le_false_after a le transitive h x w (le x w) Refl h_before_x h_after_w
        in
          derived_meet
            (List a)
            (insert a le h (insert a le x (Cons a w rest)))
            (Cons a w (insert a le x (insert a le h rest)))
            (insert a le x (insert a le h (Cons a w rest)))
            (trans
              (List a)
              (insert a le h (insert a le x (Cons a w rest)))
              (Cons a w (insert a le h (insert a le x rest)))
              (Cons a w (insert a le x (insert a le h rest)))
              (trans
                (List a)
                (insert a le h (insert a le x (Cons a w rest)))
                (insert a le h (Cons a w (insert a le x rest)))
                (Cons a w (insert a le h (insert a le x rest)))
                (cong
                  (List a)
                  (List a)
                  (insert a le x (Cons a w rest))
                  (Cons a w (insert a le x rest))
                  (insert a le h)
                  (derived_insert_cons_false a le x w rest x_after_w))
                (derived_insert_cons_false a le h w (insert a le x rest) h_after_w))
              (cong
                (List a)
                (List a)
                (insert a le h (insert a le x rest))
                (insert a le x (insert a le h rest))
                (Cons a w)
                ih))
            (trans
              (List a)
              (insert a le x (insert a le h (Cons a w rest)))
              (insert a le x (Cons a w (insert a le h rest)))
              (Cons a w (insert a le x (insert a le h rest)))
              (cong
                (List a)
                (List a)
                (insert a le h (Cons a w rest))
                (Cons a w (insert a le h rest))
                (insert a le x)
                (derived_insert_cons_false a le h w rest h_after_w))
              (derived_insert_cons_false a le x w (insert a le h rest) x_after_w))
  }

theorem derived_insert_commute
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (h : a)
      (x : a)
      (ws : List a)
    : Equal Bool (le x h) False
      → Equal (List a) (insert a le h (insert a le x ws)) (insert a le x (insert a le h ws)) =
  match ws {
    Nil ↦
      λafter.
        derived_meet
          (List a)
          (insert a le h (insert a le x (Nil a)))
          (Cons a h (Cons a x (Nil a)))
          (insert a le x (insert a le h (Nil a)))
          (derived_insert_cons_true
            a
            le
            h
            x
            (Nil a)
            (derived_sort_right_of_left_false a le total x h after))
          (derived_insert_cons_false a le x h (Nil a) after);
    Cons w rest ↦
      λafter.
        derived_insert_commute_cons_case
          a
          le
          total
          transitive
          h
          x
          w
          rest
          after
          (derived_insert_commute a le total transitive h x rest after)
          (le h w)
          Refl
  }

theorem derived_sort_insert_append_cons_case
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (x : a)
      (h : a)
      (t : List a)
      (zs : List a)
      (ih : Equal
        (List a)
        (sort a le (list_append a (insert a le x t) zs))
        (insert a le x (sort a le (list_append a t zs))))
      (decision : Bool)
    : Equal Bool (le x h) decision
      → Equal
        (List a)
        (sort a le (list_append a (insert a le x (Cons a h t)) zs))
        (insert a le x (sort a le (list_append a (Cons a h t) zs))) =
  match decision {
    True ↦
      λbefore.
        cong
          (List a)
          (List a)
          (insert a le x (Cons a h t))
          (Cons a x (Cons a h t))
          (λinserted. sort a le (list_append a inserted zs))
          (derived_insert_cons_true a le x h t before);
    False ↦
      λafter.
        trans
          (List a)
          (sort a le (list_append a (insert a le x (Cons a h t)) zs))
          (insert a le h (insert a le x (sort a le (list_append a t zs))))
          (insert a le x (sort a le (list_append a (Cons a h t) zs)))
          (trans
            (List a)
            (sort a le (list_append a (insert a le x (Cons a h t)) zs))
            (sort a le (list_append a (Cons a h (insert a le x t)) zs))
            (insert a le h (insert a le x (sort a le (list_append a t zs))))
            (cong
              (List a)
              (List a)
              (insert a le x (Cons a h t))
              (Cons a h (insert a le x t))
              (λinserted. sort a le (list_append a inserted zs))
              (derived_insert_cons_false a le x h t after))
            (cong
              (List a)
              (List a)
              (sort a le (list_append a (insert a le x t) zs))
              (insert a le x (sort a le (list_append a t zs)))
              (insert a le h)
              ih))
          (derived_insert_commute
            a
            le
            total
            transitive
            h
            x
            (sort a le (list_append a t zs))
            after)
  }

theorem derived_sort_insert_append
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (x : a)
      (xs : List a)
      (zs : List a)
    : Equal
        (List a)
        (sort a le (list_append a (insert a le x xs) zs))
        (insert a le x (sort a le (list_append a xs zs))) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      derived_sort_insert_append_cons_case
        a
        le
        total
        transitive
        x
        h
        t
        zs
        (derived_sort_insert_append a le total transitive x t zs)
        (le x h)
        Refl
  }

theorem derived_sort_append_sorted_left
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (xs : List a)
      (zs : List a)
    : Equal
        (List a)
        (sort a le (list_append a xs zs))
        (sort a le (list_append a (sort a le xs) zs)) =
  match xs {
    Nil ↦ Refl;
    Cons h t ↦
      trans
        (List a)
        (sort a le (list_append a (Cons a h t) zs))
        (insert a le h (sort a le (list_append a (sort a le t) zs)))
        (sort a le (list_append a (sort a le (Cons a h t)) zs))
        (cong
          (List a)
          (List a)
          (sort a le (list_append a t zs))
          (sort a le (list_append a (sort a le t) zs))
          (insert a le h)
          (derived_sort_append_sorted_left a le total transitive t zs))
        (sym
          (List a)
          (sort a le (list_append a (insert a le h (sort a le t)) zs))
          (insert a le h (sort a le (list_append a (sort a le t) zs)))
          (derived_sort_insert_append a le total transitive h (sort a le t) zs))
  }

theorem derived_sort_append_sort_right
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (xs : List a)
      (ys : List a)
    : Equal
        (List a)
        (sort a le (list_append a xs ys))
        (sort a le (list_append a xs (sort a le ys))) =
  match xs {
    Nil ↦
      sym
        (List a)
        (sort a le (sort a le ys))
        (sort a le ys)
        ((proof sorted_fixed for sort)
          a
          le
          (sort a le ys)
          ((proof sorted for sort) a le total ys));
    Cons h t ↦
      cong
        (List a)
        (List a)
        (sort a le (list_append a t ys))
        (sort a le (list_append a t (sort a le ys)))
        (insert a le h)
        (derived_sort_append_sort_right a le total t ys)
  }

theorem derived_take_cons_take
      (a : Type) (n : Nat) (h : a) (t : List a)
    : Equal (List a) (take a n (Cons a h (take a n t))) (take a n (Cons a h t)) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      cong
        (List a)
        (List a)
        (take a m (take a (Suc m) t))
        (take a m t)
        (λrest. Cons a h rest)
        ((proof prefix for take)
          a
          m
          (Suc m)
          t
          (leq_nat_weaken_right m m ((proof refl for leq_nat) m)))
  }

theorem derived_take_insert_cut_cons_case
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (m : Nat)
      (h : a)
      (t : List a)
      (ih : Equal (List a) (take a m (insert a le x t)) (take a m (insert a le x (take a m t))))
      (decision : Bool)
    : Equal Bool (le x h) decision
      → Equal
        (List a)
        (take a (Suc m) (insert a le x (Cons a h t)))
        (take a (Suc m) (insert a le x (take a (Suc m) (Cons a h t)))) =
  match decision {
    True ↦
      λbefore.
        derived_meet
          (List a)
          (take a (Suc m) (insert a le x (Cons a h t)))
          (Cons a x (take a m (Cons a h t)))
          (take a (Suc m) (insert a le x (take a (Suc m) (Cons a h t))))
          (cong
            (List a)
            (List a)
            (insert a le x (Cons a h t))
            (Cons a x (Cons a h t))
            (take a (Suc m))
            (derived_insert_cons_true a le x h t before))
          (trans
            (List a)
            (take a (Suc m) (insert a le x (Cons a h (take a m t))))
            (Cons a x (take a m (Cons a h (take a m t))))
            (Cons a x (take a m (Cons a h t)))
            (cong
              (List a)
              (List a)
              (insert a le x (Cons a h (take a m t)))
              (Cons a x (Cons a h (take a m t)))
              (take a (Suc m))
              (derived_insert_cons_true a le x h (take a m t) before))
            (cong
              (List a)
              (List a)
              (take a m (Cons a h (take a m t)))
              (take a m (Cons a h t))
              (λrest. Cons a x rest)
              (derived_take_cons_take a m h t)));
    False ↦
      λafter.
        derived_meet
          (List a)
          (take a (Suc m) (insert a le x (Cons a h t)))
          (Cons a h (take a m (insert a le x (take a m t))))
          (take a (Suc m) (insert a le x (take a (Suc m) (Cons a h t))))
          (trans
            (List a)
            (take a (Suc m) (insert a le x (Cons a h t)))
            (Cons a h (take a m (insert a le x t)))
            (Cons a h (take a m (insert a le x (take a m t))))
            (cong
              (List a)
              (List a)
              (insert a le x (Cons a h t))
              (Cons a h (insert a le x t))
              (take a (Suc m))
              (derived_insert_cons_false a le x h t after))
            (cong
              (List a)
              (List a)
              (take a m (insert a le x t))
              (take a m (insert a le x (take a m t)))
              (λrest. Cons a h rest)
              ih))
          (cong
            (List a)
            (List a)
            (insert a le x (Cons a h (take a m t)))
            (Cons a h (insert a le x (take a m t)))
            (take a (Suc m))
            (derived_insert_cons_false a le x h (take a m t) after))
  }

theorem derived_take_insert_cut
      (a : Type) (le : a → a → Bool) (x : a) (n : Nat) (xs : List a)
    : Equal (List a) (take a n (insert a le x xs)) (take a n (insert a le x (take a n xs))) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Refl;
        Cons h t ↦
          derived_take_insert_cut_cons_case
            a
            le
            x
            m
            h
            t
            (derived_take_insert_cut a le x m t)
            (le x h)
            Refl
      }
  }

theorem derived_take_sort_cut_right
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (k : Nat)
      (xs : List a)
      (ys : List a)
    : Equal
        (List a)
        (take a k (sort a le (list_append a xs ys)))
        (take a k (sort a le (list_append a xs (take a k (sort a le ys))))) =
  match xs {
    Nil ↦
      sym
        (List a)
        (take a k (sort a le (take a k (sort a le ys))))
        (take a k (sort a le ys))
        (trans
          (List a)
          (take a k (sort a le (take a k (sort a le ys))))
          (take a k (take a k (sort a le ys)))
          (take a k (sort a le ys))
          (cong
            (List a)
            (List a)
            (sort a le (take a k (sort a le ys)))
            (take a k (sort a le ys))
            (take a k)
            ((proof sorted_fixed for sort)
              a
              le
              (take a k (sort a le ys))
              ((proof sorted for take)
                a
                le
                k
                (sort a le ys)
                ((proof sorted for sort) a le total ys))))
          ((proof prefix for take) a k k (sort a le ys) ((proof refl for leq_nat) k)));
    Cons x t ↦
      trans
        (List a)
        (take a k (insert a le x (sort a le (list_append a t ys))))
        (take
          a
          k
          (insert a le x (take a k (sort a le (list_append a t (take a k (sort a le ys)))))))
        (take a k (insert a le x (sort a le (list_append a t (take a k (sort a le ys))))))
        (trans
          (List a)
          (take a k (insert a le x (sort a le (list_append a t ys))))
          (take a k (insert a le x (take a k (sort a le (list_append a t ys)))))
          (take
            a
            k
            (insert a le x (take a k (sort a le (list_append a t (take a k (sort a le ys)))))))
          (derived_take_insert_cut a le x k (sort a le (list_append a t ys)))
          (cong
            (List a)
            (List a)
            (take a k (sort a le (list_append a t ys)))
            (take a k (sort a le (list_append a t (take a k (sort a le ys)))))
            (λcut. take a k (insert a le x cut))
            (derived_take_sort_cut_right a le total k t ys)))
        (sym
          (List a)
          (take a k (insert a le x (sort a le (list_append a t (take a k (sort a le ys))))))
          (take
            a
            k
            (insert a le x (take a k (sort a le (list_append a t (take a k (sort a le ys)))))))
          (derived_take_insert_cut
            a
            le
            x
            k
            (sort a le (list_append a t (take a k (sort a le ys))))))
  }

theorem derived_sorted_skip_second
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (p : a)
      (q : a)
      (rest : List a)
    : is_sorted a le (Cons a p (Cons a q rest)) → is_sorted a le (Cons a p rest) =
  match rest {
    Nil ↦ λsorted_input. Proved;
    Cons r more ↦
      λsorted_input.
        let
          p_before_q = derived_sort_sorted_head a le p (Cons a q (Cons a r more)) sorted_input;
          tail_sorted = derived_sort_sorted_tail a le p (Cons a q (Cons a r more)) sorted_input;
          q_before_r = derived_sort_sorted_head a le q (Cons a r more) tail_sorted;
          rest_sorted = derived_sort_sorted_tail a le q (Cons a r more) tail_sorted
        in
          derived_sort_sorted_cons
            a
            le
            p
            (Cons a r more)
            rest_sorted
            (transitive p q r p_before_q q_before_r)
  }

theorem derived_sort_append_head
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (p : a)
      (l : List a)
      (zs : List a)
    : is_sorted a le (Cons a p l)
      → is_sorted a le zs
      → derived_sort_head_ordered a le p zs
      → derived_sort_head_ordered a le p (sort a le (list_append a l zs)) =
  match l {
    Nil ↦
      λsorted_l.
        λsorted_zs.
          λp_before_zs.
            J
              (λlist _. derived_sort_head_ordered a le p list)
              p_before_zs
              (sym
                (List a)
                (sort a le zs)
                zs
                ((proof sorted_fixed for sort) a le zs sorted_zs));
    Cons q rest ↦
      λsorted_l.
        λsorted_zs.
          λp_before_zs.
            derived_sort_head_after_insert
              a
              le
              p
              q
              (sort a le (list_append a rest zs))
              (derived_sort_sorted_head a le p (Cons a q rest) sorted_l)
              (derived_sort_append_head
                a
                le
                transitive
                p
                rest
                zs
                (derived_sorted_skip_second a le transitive p q rest sorted_l)
                sorted_zs
                p_before_zs)
  }

theorem derived_sort_append_right_first
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (p : a)
      (l : List a)
      (z : a)
      (zs : List a)
    : is_sorted a le (Cons a p l)
      → is_sorted a le (Cons a z zs)
      → Equal Bool (le p z) False
      → Equal
        (List a)
        (sort a le (list_append a (Cons a p l) (Cons a z zs)))
        (Cons a z (sort a le (list_append a (Cons a p l) zs))) =
  match l {
    Nil ↦
      λsorted_l.
        λsorted_z.
          λp_after_z.
            derived_meet
              (List a)
              (insert a le p (sort a le (Cons a z zs)))
              (Cons a z (insert a le p zs))
              (Cons a z (insert a le p (sort a le zs)))
              (trans
                (List a)
                (insert a le p (sort a le (Cons a z zs)))
                (insert a le p (Cons a z zs))
                (Cons a z (insert a le p zs))
                (cong
                  (List a)
                  (List a)
                  (sort a le (Cons a z zs))
                  (Cons a z zs)
                  (insert a le p)
                  ((proof sorted_fixed for sort) a le (Cons a z zs) sorted_z))
                (derived_insert_cons_false a le p z zs p_after_z))
              (cong
                (List a)
                (List a)
                (sort a le zs)
                zs
                (λsorted_rest. Cons a z (insert a le p sorted_rest))
                ((proof sorted_fixed for sort)
                  a
                  le
                  zs
                  (derived_sort_sorted_tail a le z zs sorted_z)));
    Cons q rest ↦
      λsorted_l.
        λsorted_z.
          λp_after_z.
            let q_after_z =
              derived_le_false_after
                a
                le
                transitive
                p
                q
                z
                (le q z)
                Refl
                (derived_sort_sorted_head a le p (Cons a q rest) sorted_l)
                p_after_z
            in
              trans
                (List a)
                (insert a le p (sort a le (list_append a (Cons a q rest) (Cons a z zs))))
                (insert a le p (Cons a z (sort a le (list_append a (Cons a q rest) zs))))
                (Cons a z (insert a le p (sort a le (list_append a (Cons a q rest) zs))))
                (cong
                  (List a)
                  (List a)
                  (sort a le (list_append a (Cons a q rest) (Cons a z zs)))
                  (Cons a z (sort a le (list_append a (Cons a q rest) zs)))
                  (insert a le p)
                  (derived_sort_append_right_first
                    a
                    le
                    transitive
                    q
                    rest
                    z
                    zs
                    (derived_sort_sorted_tail a le p (Cons a q rest) sorted_l)
                    sorted_z
                    q_after_z))
                (derived_insert_cons_false
                  a
                  le
                  p
                  z
                  (sort a le (list_append a (Cons a q rest) zs))
                  p_after_z)
  }

theorem derived_take_sort_append_nil
      (a : Type) (le : a → a → Bool) (k : Nat) (l : List a)
    : is_sorted a le l
      → Equal (List a) (take a k (sort a le (list_append a l (Nil a)))) (take a k l) =
  λsorted_l.
    trans
      (List a)
      (take a k (sort a le (list_append a l (Nil a))))
      (take a k (sort a le l))
      (take a k l)
      (cong
        (List a)
        (List a)
        (list_append a l (Nil a))
        l
        (λappended. take a k (sort a le appended))
        ((proof right_unit for list_append) a l))
      (cong
        (List a)
        (List a)
        (sort a le l)
        l
        (take a k)
        ((proof sorted_fixed for sort) a le l sorted_l))

theorem derived_take_sort_cut_left_cons_case
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (m : Nat)
      (p : a)
      (l : List a)
      (z : a)
      (zs : List a)
      (ih : (l2 : List a)
        → (zs2 : List a)
        → is_sorted
        a
        le
        l2
        → is_sorted
        a
        le
        zs2
        → Equal
        (List a)
        (take a m (sort a le (list_append a l2 zs2)))
        (take a m (sort a le (list_append a (take a m l2) zs2))))
      (sorted_l : is_sorted a le (Cons a p l))
      (sorted_z : is_sorted a le (Cons a z zs))
      (decision : Bool)
    : Equal Bool (le p z) decision
      → Equal
        (List a)
        (take a (Suc m) (sort a le (list_append a (Cons a p l) (Cons a z zs))))
        (take a (Suc m) (sort a le (list_append a (Cons a p (take a m l)) (Cons a z zs)))) =
  match decision {
    True ↦
      λp_before_z.
        let cut_sorted =
          (proof sorted for take) a le (Suc m) (Cons a p l) sorted_l
        in
          trans
            (List a)
            (take a (Suc m) (sort a le (list_append a (Cons a p l) (Cons a z zs))))
            (Cons a p (take a m (sort a le (list_append a l (Cons a z zs)))))
            (take a (Suc m) (sort a le (list_append a (Cons a p (take a m l)) (Cons a z zs))))
            (cong
              (List a)
              (List a)
              (sort a le (list_append a (Cons a p l) (Cons a z zs)))
              (Cons a p (sort a le (list_append a l (Cons a z zs))))
              (take a (Suc m))
              (derived_insert_head_ordered
                a
                le
                p
                (sort a le (list_append a l (Cons a z zs)))
                (derived_sort_append_head
                  a
                  le
                  transitive
                  p
                  l
                  (Cons a z zs)
                  sorted_l
                  sorted_z
                  p_before_z)))
            (derived_meet
              (List a)
              (Cons a p (take a m (sort a le (list_append a l (Cons a z zs)))))
              (Cons a p (take a m (sort a le (list_append a (take a m l) (Cons a z zs)))))
              (take a (Suc m) (sort a le (list_append a (Cons a p (take a m l)) (Cons a z zs))))
              (cong
                (List a)
                (List a)
                (take a m (sort a le (list_append a l (Cons a z zs))))
                (take a m (sort a le (list_append a (take a m l) (Cons a z zs))))
                (λrest. Cons a p rest)
                (ih l (Cons a z zs) (derived_sort_sorted_tail a le p l sorted_l) sorted_z))
              (cong
                (List a)
                (List a)
                (sort a le (list_append a (Cons a p (take a m l)) (Cons a z zs)))
                (Cons a p (sort a le (list_append a (take a m l) (Cons a z zs))))
                (take a (Suc m))
                (derived_insert_head_ordered
                  a
                  le
                  p
                  (sort a le (list_append a (take a m l) (Cons a z zs)))
                  (derived_sort_append_head
                    a
                    le
                    transitive
                    p
                    (take a m l)
                    (Cons a z zs)
                    cut_sorted
                    sorted_z
                    p_before_z))));
    False ↦
      λp_after_z.
        let
          cut_sorted = (proof sorted for take) a le (Suc m) (Cons a p l) sorted_l;
          zs_sorted = derived_sort_sorted_tail a le z zs sorted_z
        in
          trans
            (List a)
            (take a (Suc m) (sort a le (list_append a (Cons a p l) (Cons a z zs))))
            (Cons a z (take a m (sort a le (list_append a (Cons a p l) zs))))
            (take a (Suc m) (sort a le (list_append a (Cons a p (take a m l)) (Cons a z zs))))
            (cong
              (List a)
              (List a)
              (sort a le (list_append a (Cons a p l) (Cons a z zs)))
              (Cons a z (sort a le (list_append a (Cons a p l) zs)))
              (take a (Suc m))
              (derived_sort_append_right_first
                a
                le
                transitive
                p
                l
                z
                zs
                sorted_l
                sorted_z
                p_after_z))
            (derived_meet
              (List a)
              (Cons a z (take a m (sort a le (list_append a (Cons a p l) zs))))
              (Cons a z (take a m (sort a le (list_append a (Cons a p (take a m l)) zs))))
              (take a (Suc m) (sort a le (list_append a (Cons a p (take a m l)) (Cons a z zs))))
              (cong
                (List a)
                (List a)
                (take a m (sort a le (list_append a (Cons a p l) zs)))
                (take a m (sort a le (list_append a (Cons a p (take a m l)) zs)))
                (λrest. Cons a z rest)
                (derived_meet
                  (List a)
                  (take a m (sort a le (list_append a (Cons a p l) zs)))
                  (take a m (sort a le (list_append a (take a m (Cons a p l)) zs)))
                  (take a m (sort a le (list_append a (Cons a p (take a m l)) zs)))
                  (ih (Cons a p l) zs sorted_l zs_sorted)
                  (trans
                    (List a)
                    (take a m (sort a le (list_append a (Cons a p (take a m l)) zs)))
                    (take a m (sort a le (list_append a (take a m (Cons a p (take a m l))) zs)))
                    (take a m (sort a le (list_append a (take a m (Cons a p l)) zs)))
                    (ih (Cons a p (take a m l)) zs cut_sorted zs_sorted)
                    (cong
                      (List a)
                      (List a)
                      (take a m (Cons a p (take a m l)))
                      (take a m (Cons a p l))
                      (λprefix. take a m (sort a le (list_append a prefix zs)))
                      (derived_take_cons_take a m p l)))))
              (cong
                (List a)
                (List a)
                (sort a le (list_append a (Cons a p (take a m l)) (Cons a z zs)))
                (Cons a z (sort a le (list_append a (Cons a p (take a m l)) zs)))
                (take a (Suc m))
                (derived_sort_append_right_first
                  a
                  le
                  transitive
                  p
                  (take a m l)
                  z
                  zs
                  cut_sorted
                  sorted_z
                  p_after_z)))
  }

theorem derived_take_sort_cut_left
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (k : Nat)
      (l : List a)
      (zs : List a)
    : is_sorted a le l
      → is_sorted a le zs
      → Equal
        (List a)
        (take a k (sort a le (list_append a l zs)))
        (take a k (sort a le (list_append a (take a k l) zs))) =
  match k {
    Zero ↦ λsorted_l. λsorted_zs. Proved;
    Suc m ↦
      match l {
        Nil ↦ λsorted_l. λsorted_zs. Refl;
        Cons p rest ↦
          match zs {
            Nil ↦
              λsorted_l.
                λsorted_zs.
                  derived_meet
                    (List a)
                    (take a (Suc m) (sort a le (list_append a (Cons a p rest) (Nil a))))
                    (take a (Suc m) (Cons a p rest))
                    (take
                      a
                      (Suc m)
                      (sort a le (list_append a (take a (Suc m) (Cons a p rest)) (Nil a))))
                    (derived_take_sort_append_nil a le (Suc m) (Cons a p rest) sorted_l)
                    (trans
                      (List a)
                      (take
                        a
                        (Suc m)
                        (sort a le (list_append a (take a (Suc m) (Cons a p rest)) (Nil a))))
                      (take a (Suc m) (take a (Suc m) (Cons a p rest)))
                      (take a (Suc m) (Cons a p rest))
                      (derived_take_sort_append_nil
                        a
                        le
                        (Suc m)
                        (take a (Suc m) (Cons a p rest))
                        ((proof sorted for take) a le (Suc m) (Cons a p rest) sorted_l))
                      ((proof prefix for take)
                        a
                        (Suc m)
                        (Suc m)
                        (Cons a p rest)
                        ((proof refl for leq_nat) (Suc m))));
            Cons z more ↦
              λsorted_l.
                λsorted_zs.
                  derived_take_sort_cut_left_cons_case
                    a
                    le
                    total
                    transitive
                    m
                    p
                    rest
                    z
                    more
                    (derived_take_sort_cut_left a le total transitive m)
                    sorted_l
                    sorted_zs
                    (le p z)
                    Refl
          }
      }
  }

theorem derived_class_order
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (w : a)
      (x : a)
      (h : a)
    : IsTrue (eq_from_ord a le w x) → IsTrue (eq_from_ord a le w h) → Equal Bool (le x h) True =
  λpx.
    λph.
      transitive
        x
        w
        h
        ((proof right for bool_and) (le w x) (le x w) px)
        ((proof left for bool_and) (le w h) (le h w) ph)

theorem derived_class_exclusive
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (w : a)
      (x : a)
      (h : a)
      (cmp_false : Equal Bool (le x h) False)
    : IsTrue (eq_from_ord a le w x) → IsTrue (eq_from_ord a le w h) → Bottom =
  λpx.
    λph.
      trans
        Bool
        False
        (le x h)
        True
        (sym Bool (le x h) False cmp_false)
        (derived_class_order a le transitive w x h px ph)

fn derived_always_true (a : Type) (x : a) (y : a) : Bool = True

theorem derived_count_true_length
      (a : Type) (q : a) (xs : List a)
    : Equal Nat (count a (derived_always_true a) q xs) (length a xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      cong
        Nat
        Nat
        (count a (derived_always_true a) q t)
        (length a t)
        Suc
        (derived_count_true_length a q t)
  }

theorem derived_keep_commutes
      (a : Type) (x : a) (h : a) (ys : List a) (first : Bool)
    : (second : Bool)
      → (IsTrue first → IsTrue second → Bottom)
      → Equal
        (List a)
        (filter_keep_step a h (filter_keep_step a x ys first) second)
        (filter_keep_step a x (filter_keep_step a h ys second) first) =
  match first {
    True ↦
      λsecond.
        match second {
          True ↦ λexclusive. absurd (exclusive Proved Proved);
          False ↦ λexclusive. Refl
        };
    False ↦ λsecond. λexclusive. Refl
  }

theorem derived_length_from_equal_count
      (a : Type)
      (q : a)
      (xs : List a)
      (ys : List a)
      (same_count : Equal
        Nat
        (count a (derived_always_true a) q xs)
        (count a (derived_always_true a) q ys))
    : Equal Nat (length a xs) (length a ys) =
  trans
    Nat
    (length a xs)
    (count a (derived_always_true a) q xs)
    (length a ys)
    (sym
      Nat
      (count a (derived_always_true a) q xs)
      (length a xs)
      (derived_count_true_length a q xs))
    (trans
      Nat
      (count a (derived_always_true a) q xs)
      (count a (derived_always_true a) q ys)
      (length a ys)
      same_count
      (derived_count_true_length a q ys))

theorem derived_insert_member_swap
      (a : Type) (x : a) (h : a) (t : List a) (y : a)
    : list_elem a y (Cons a x t) → list_elem a y (Cons a x (Cons a h t)) =
  λmember.
    elim_trunc
      (list_elem a y (Cons a x (Cons a h t)))
      (λcase.
        match case {
          Inl same_x ↦ trunc_intro (Inl (Equal a y x) (list_elem a y (Cons a h t)) same_x);
          Inr later ↦ list_elem_later a y x (Cons a h t) (list_elem_later a y h t later)
        })
      member

theorem derived_insert_member_false
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (y : a)
      (ih : list_elem a y (insert a le x t) → list_elem a y (Cons a x t))
    : list_elem a y (Cons a h (insert a le x t)) → list_elem a y (Cons a x (Cons a h t)) =
  λmember.
    elim_trunc
      (list_elem a y (Cons a x (Cons a h t)))
      (λcase.
        match case {
          Inl same_h ↦
            list_elem_later
              a
              y
              x
              (Cons a h t)
              (trunc_intro (Inl (Equal a y h) (list_elem a y t) same_h));
          Inr later ↦ derived_insert_member_swap a x h t y (ih later)
        })
      member

theorem derived_insert_member_cons_case
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (y : a)
      (ih : list_elem a y (insert a le x t) → list_elem a y (Cons a x t))
      (decision : Bool)
    : Equal Bool (le x h) decision
      → list_elem a y (insert a le x (Cons a h t))
      → list_elem a y (Cons a x (Cons a h t)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λd _.
            list_elem
              a
              y
              (match d {
                True ↦ Cons a x (Cons a h t);
                False ↦ Cons a h (insert a le x t)
              })
            → list_elem a y (Cons a x (Cons a h t)))
          (λmember. member)
          (sym Bool (le x h) True comparison);
    False ↦
      λcomparison.
        J
          (λd _.
            list_elem
              a
              y
              (match d {
                True ↦ Cons a x (Cons a h t);
                False ↦ Cons a h (insert a le x t)
              })
            → list_elem a y (Cons a x (Cons a h t)))
          (derived_insert_member_false a le x h t y ih)
          (sym Bool (le x h) False comparison)
  }

theorem insert_member_complete
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a) (y : a)
    : list_elem a y (Cons a x xs) → list_elem a y (insert a le x xs) =
  match xs {
    Nil ↦ λmember. member;
    Cons h t ↦
      insert_member_complete_step a le x h t y (insert_member_complete a le x t y) (le x h) Refl
  }

theorem insert_member_complete_step
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (y : a)
      (insert_tail : list_elem a y (Cons a x t) → list_elem a y (insert a le x t))
      (decision : Bool)
    : Equal Bool (le x h) decision
      → list_elem a y (Cons a x (Cons a h t))
      → list_elem a y (insert a le x (Cons a h t)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λd _.
            list_elem a y (Cons a x (Cons a h t))
            → list_elem
              a
              y
              (match d {
                True ↦ Cons a x (Cons a h t);
                False ↦ Cons a h (insert a le x t)
              }))
          (λmember. member)
          (sym Bool (le x h) True comparison);
    False ↦
      λcomparison.
        J
          (λd _.
            list_elem a y (Cons a x (Cons a h t))
            → list_elem
              a
              y
              (match d {
                True ↦ Cons a x (Cons a h t);
                False ↦ Cons a h (insert a le x t)
              }))
          (λmember.
            elim_trunc
              (list_elem a y (Cons a h (insert a le x t)))
              (λplace.
                match place {
                  Inl same_x ↦
                    list_elem_later
                      a
                      y
                      h
                      (insert a le x t)
                      (insert_tail (trunc_intro (Inl (Equal a y x) (list_elem a y t) same_x)));
                  Inr others ↦
                    elim_trunc
                      (list_elem a y (Cons a h (insert a le x t)))
                      (λlater.
                        match later {
                          Inl same_h ↦
                            trunc_intro
                              (Inl (Equal a y h) (list_elem a y (insert a le x t)) same_h);
                          Inr tail_member ↦
                            list_elem_later
                              a
                              y
                              h
                              (insert a le x t)
                              (insert_tail (list_elem_later a y x t tail_member))
                        })
                      others
                })
              member)
          (sym Bool (le x h) False comparison)
  }

theorem derived_sort_member_cons
      (a : Type)
      (h : a)
      (t : List a)
      (sorted_tail : List a)
      (y : a)
      (ih : list_elem a y sorted_tail → list_elem a y t)
    : list_elem a y (Cons a h sorted_tail) → list_elem a y (Cons a h t) =
  λmember.
    elim_trunc
      (list_elem a y (Cons a h t))
      (λcase.
        match case {
          Inl same_h ↦ trunc_intro (Inl (Equal a y h) (list_elem a y t) same_h);
          Inr later ↦ list_elem_later a y h t (ih later)
        })
      member

theorem derived_filter_insert_class_false
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (w : a)
      (x : a)
      (h : a)
      (t : List a)
      (ih : Equal
        (List a)
        (filter a (eq_from_ord a le w) (insert a le x t))
        (filter_keep_step a x (filter a (eq_from_ord a le w) t) (eq_from_ord a le w x)))
      (comparison : Equal Bool (le x h) False)
    : Equal
        (List a)
        (filter_keep_step
          a
          h
          (filter a (eq_from_ord a le w) (insert a le x t))
          (eq_from_ord a le w h))
        (filter_keep_step
          a
          x
          (filter a (eq_from_ord a le w) (Cons a h t))
          (eq_from_ord a le w x)) =
  trans
    (List a)
    (filter_keep_step
      a
      h
      (filter a (eq_from_ord a le w) (insert a le x t))
      (eq_from_ord a le w h))
    (filter_keep_step
      a
      h
      (filter_keep_step a x (filter a (eq_from_ord a le w) t) (eq_from_ord a le w x))
      (eq_from_ord a le w h))
    (filter_keep_step
      a
      x
      (filter_keep_step a h (filter a (eq_from_ord a le w) t) (eq_from_ord a le w h))
      (eq_from_ord a le w x))
    (cong
      (List a)
      (List a)
      (filter a (eq_from_ord a le w) (insert a le x t))
      (filter_keep_step a x (filter a (eq_from_ord a le w) t) (eq_from_ord a le w x))
      (λselected. filter_keep_step a h selected (eq_from_ord a le w h))
      ih)
    (derived_keep_commutes
      a
      x
      h
      (filter a (eq_from_ord a le w) t)
      (eq_from_ord a le w x)
      (eq_from_ord a le w h)
      (derived_class_exclusive a le transitive w x h comparison))

theorem derived_filter_insert_class_cons_case
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (w : a)
      (x : a)
      (h : a)
      (t : List a)
      (ih : Equal
        (List a)
        (filter a (eq_from_ord a le w) (insert a le x t))
        (filter_keep_step a x (filter a (eq_from_ord a le w) t) (eq_from_ord a le w x)))
      (decision : Bool)
    : Equal Bool (le x h) decision
      → Equal
        (List a)
        (filter a (eq_from_ord a le w) (insert a le x (Cons a h t)))
        (filter_keep_step
          a
          x
          (filter a (eq_from_ord a le w) (Cons a h t))
          (eq_from_ord a le w x)) =
  match decision {
    True ↦
      λcomparison.
        J
          (λd _.
            Equal
              (List a)
              (filter
                a
                (eq_from_ord a le w)
                (match d {
                  True ↦ Cons a x (Cons a h t);
                  False ↦ Cons a h (insert a le x t)
                }))
              (filter_keep_step
                a
                x
                (filter a (eq_from_ord a le w) (Cons a h t))
                (eq_from_ord a le w x)))
          Refl
          (sym Bool (le x h) True comparison);
    False ↦
      λcomparison.
        J
          (λd _.
            Equal
              (List a)
              (filter
                a
                (eq_from_ord a le w)
                (match d {
                  True ↦ Cons a x (Cons a h t);
                  False ↦ Cons a h (insert a le x t)
                }))
              (filter_keep_step
                a
                x
                (filter a (eq_from_ord a le w) (Cons a h t))
                (eq_from_ord a le w x)))
          (derived_filter_insert_class_false a le transitive w x h t ih comparison)
          (sym Bool (le x h) False comparison)
  }

fn derived_sort_head_ordered (a : Type) (le : a → a → Bool) (x : a) (xs : List a) : Prop =
  match xs {
    Nil ↦ Top;
    Cons h t ↦ Equal Bool (le x h) True
  }

theorem derived_sort_sorted_cons
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : is_sorted a le xs → derived_sort_head_ordered a le x xs → is_sorted a le (Cons a x xs) =
  match xs {
    Nil ↦ λsorted_xs. λhead_before. Proved;
    Cons h t ↦
      λsorted_xs.
        λhead_before.
          and_intro
            (Equal Bool (le x h) True)
            (is_sorted a le (Cons a h t))
            head_before
            sorted_xs
  }

theorem derived_sort_sorted_tail
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : is_sorted a le (Cons a x xs) → is_sorted a le xs =
  match xs {
    Nil ↦ λsorted_input. Proved;
    Cons h t ↦
      λsorted_input.
        and_snd (Equal Bool (le x h) True) (is_sorted a le (Cons a h t)) sorted_input
  }

theorem derived_sort_sorted_head
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : is_sorted a le (Cons a x xs) → derived_sort_head_ordered a le x xs =
  match xs {
    Nil ↦ λsorted_input. Proved;
    Cons h t ↦
      λsorted_input.
        and_fst (Equal Bool (le x h) True) (is_sorted a le (Cons a h t)) sorted_input
  }

theorem derived_sort_right_of_left_false
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (x : a)
      (y : a)
      (left_false : Equal Bool (le x y) False)
    : Equal Bool (le y x) True =
  trans
    Bool
    (le y x)
    (bool_or (le x y) (le y x))
    True
    (sym
      Bool
      (bool_or (le x y) (le y x))
      (le y x)
      (cong Bool Bool (le x y) False (λdecision. bool_or decision (le y x)) left_false))
    (total x y)

theorem derived_sort_head_after_insert_cons_case
      (a : Type) (le : a → a → Bool) (h : a) (x : a) (y : a) (ys : List a) (decision : Bool)
    : Equal Bool (le x y) decision
      → Equal Bool (le h x) True
      → derived_sort_head_ordered a le h (Cons a y ys)
      → derived_sort_head_ordered a le h (insert a le x (Cons a y ys)) =
  match decision {
    True ↦
      λcomparison.
        λh_before_x.
          λh_before_y.
            J
              (λchoice _.
                derived_sort_head_ordered
                  a
                  le
                  h
                  (match choice {
                    True ↦ Cons a x (Cons a y ys);
                    False ↦ Cons a y (insert a le x ys)
                  }))
              h_before_x
              (sym Bool (le x y) True comparison);
    False ↦
      λcomparison.
        λh_before_x.
          λh_before_y.
            J
              (λchoice _.
                derived_sort_head_ordered
                  a
                  le
                  h
                  (match choice {
                    True ↦ Cons a x (Cons a y ys);
                    False ↦ Cons a y (insert a le x ys)
                  }))
              h_before_y
              (sym Bool (le x y) False comparison)
  }

theorem derived_sort_head_after_insert
      (a : Type) (le : a → a → Bool) (h : a) (x : a) (xs : List a)
    : Equal Bool (le h x) True
      → derived_sort_head_ordered a le h xs
      → derived_sort_head_ordered a le h (insert a le x xs) =
  match xs {
    Nil ↦ λh_before_x. λh_before_xs. h_before_x;
    Cons y ys ↦
      λh_before_x.
        λh_before_y.
          derived_sort_head_after_insert_cons_case
            a
            le
            h
            x
            y
            ys
            (le x y)
            Refl
            h_before_x
            h_before_y
  }

theorem derived_sort_insert_sorted_cons_case
      (a : Type)
      (le : a → a → Bool)
      (total : (x : a) → (y : a) → IsTrue (bool_or (le x y) (le y x)))
      (x : a)
      (h : a)
      (t : List a)
      (ih : is_sorted a le t → is_sorted a le (insert a le x t))
      (decision : Bool)
    : Equal Bool (le x h) decision
      → is_sorted a le (Cons a h t)
      → is_sorted a le (insert a le x (Cons a h t)) =
  match decision {
    True ↦
      λcomparison.
        λsorted_xs.
          J
            (λdecision _.
              is_sorted
                a
                le
                (match decision {
                  True ↦ Cons a x (Cons a h t);
                  False ↦ Cons a h (insert a le x t)
                }))
            (derived_sort_sorted_cons a le x (Cons a h t) sorted_xs comparison)
            (sym Bool (le x h) True comparison);
    False ↦
      λcomparison.
        λsorted_xs.
          let
            tail_is_sorted = derived_sort_sorted_tail a le h t sorted_xs;
            inserted_tail_is_sorted = ih tail_is_sorted;
            h_before_x = derived_sort_right_of_left_false a le total x h comparison;
            h_before_tail = derived_sort_sorted_head a le h t sorted_xs;
            h_before_inserted_tail =
              derived_sort_head_after_insert a le h x t h_before_x h_before_tail;
            branch_is_sorted =
              derived_sort_sorted_cons
                a
                le
                h
                (insert a le x t)
                inserted_tail_is_sorted
                h_before_inserted_tail
          in
            J
              (λdecision _.
                is_sorted
                  a
                  le
                  (match decision {
                    True ↦ Cons a x (Cons a h t);
                    False ↦ Cons a h (insert a le x t)
                  }))
              branch_is_sorted
              (sym Bool (le x h) False comparison)
  }

theorem derived_sort_count_cons_cong
      (a : Type)
      (eqf : a → a → Bool)
      (q : a)
      (h : a)
      (xs : List a)
      (ys : List a)
      (counts_equal : Equal Nat (count a eqf q xs) (count a eqf q ys))
    : Equal Nat (count a eqf q (Cons a h xs)) (count a eqf q (Cons a h ys)) =
  match eqf q h eqn : occurrence {
    True ↦
      J
        (λdecision _.
          Equal
            Nat
            (match decision {
              True ↦ Suc (count a eqf q xs);
              False ↦ count a eqf q xs
            })
            (match decision {
              True ↦ Suc (count a eqf q ys);
              False ↦ count a eqf q ys
            }))
        (cong Nat Nat (count a eqf q xs) (count a eqf q ys) Suc counts_equal)
        (sym Bool (eqf q h) True occurrence);
    False ↦
      J
        (λdecision _.
          Equal
            Nat
            (match decision {
              True ↦ Suc (count a eqf q xs);
              False ↦ count a eqf q xs
            })
            (match decision {
              True ↦ Suc (count a eqf q ys);
              False ↦ count a eqf q ys
            }))
        counts_equal
        (sym Bool (eqf q h) False occurrence)
  }

fn derived_sort_count_after_two
      (tail_count : Nat) (first_occurs : Bool) (second_occurs : Bool)
    : Nat =
  match first_occurs {
    True ↦
      Suc
        (match second_occurs {
          True ↦ Suc tail_count;
          False ↦ tail_count
        });
    False ↦
      match second_occurs {
        True ↦ Suc tail_count;
        False ↦ tail_count
      }
  }

theorem derived_sort_count_swap_decisions
      (tail_count : Nat) (x_occurs : Bool) (y_occurs : Bool)
    : Equal Nat
        (derived_sort_count_after_two tail_count x_occurs y_occurs)
        (derived_sort_count_after_two tail_count y_occurs x_occurs) =
  match x_occurs {
    True ↦
      match y_occurs {
        True ↦ Refl;
        False ↦ Refl
      };
    False ↦
      match y_occurs {
        True ↦ Refl;
        False ↦ Refl
      }
  }

theorem derived_sort_count_cons_swap
      (a : Type) (eqf : a → a → Bool) (q : a) (x : a) (y : a) (xs : List a)
    : Equal Nat
        (count a eqf q (Cons a x (Cons a y xs)))
        (count a eqf q (Cons a y (Cons a x xs))) =
  derived_sort_count_swap_decisions (count a eqf q xs) (eqf q x) (eqf q y)

theorem derived_sort_insert_count_cons_case
      (a : Type)
      (le : a → a → Bool)
      (x : a)
      (h : a)
      (t : List a)
      (eqf : a → a → Bool)
      (q : a)
      (ih : Equal Nat (count a eqf q (Cons a x t)) (count a eqf q (insert a le x t)))
      (decision : Bool)
    : Equal Bool (le x h) decision
      → Equal Nat
        (count a eqf q (Cons a x (Cons a h t)))
        (count a eqf q (insert a le x (Cons a h t))) =
  match decision {
    True ↦
      λcomparison.
        J
          (λdecision _.
            Equal
              Nat
              (count a eqf q (Cons a x (Cons a h t)))
              (count
                a
                eqf
                q
                (match decision {
                  True ↦ Cons a x (Cons a h t);
                  False ↦ Cons a h (insert a le x t)
                })))
          Refl
          (sym Bool (le x h) True comparison);
    False ↦
      λcomparison.
        let
          swapped_count = derived_sort_count_cons_swap a eqf q x h t;
          recursive_count = ih;
          inserted_count =
            derived_sort_count_cons_cong
              a
              eqf
              q
              h
              (Cons a x t)
              (insert a le x t)
              recursive_count;
          branch_count =
            trans
              Nat
              (count a eqf q (Cons a x (Cons a h t)))
              (count a eqf q (Cons a h (Cons a x t)))
              (count a eqf q (Cons a h (insert a le x t)))
              swapped_count
              inserted_count
        in
          J
            (λdecision _.
              Equal
                Nat
                (count a eqf q (Cons a x (Cons a h t)))
                (count
                  a
                  eqf
                  q
                  (match decision {
                    True ↦ Cons a x (Cons a h t);
                    False ↦ Cons a h (insert a le x t)
                  })))
            branch_count
            (sym Bool (le x h) False comparison)
  }

fn bool_head_leq (x : Bool) (xs : List Bool) : Prop =
  match xs {
    Nil ↦ Top;
    Cons h t ↦ Equal Bool (bool_leq x h) True
  }

proof false for bool_head_leq (xs : List Bool) : bool_head_leq False xs =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦ Proved
  }

theorem bool_cons_sorted
      (x : Bool) (xs : List Bool)
    : is_sorted Bool bool_leq xs
      → bool_head_leq x xs
      → is_sorted Bool bool_leq (Cons Bool x xs) =
  match xs {
    Nil ↦ λh. λhb. Proved;
    Cons h t ↦
      λhxs.
        λhb.
          and_intro
            (Equal Bool (bool_leq x h) True)
            (is_sorted Bool bool_leq (Cons Bool h t))
            hb
            hxs
  }

proof tail for is_sorted
      (x : Bool) (xs : List Bool)
    : is_sorted Bool bool_leq (Cons Bool x xs) → is_sorted Bool bool_leq xs =
  match xs {
    Nil ↦ λh. Proved;
    Cons h t ↦
      λhCons.
        and_snd (Equal Bool (bool_leq x h) True) (is_sorted Bool bool_leq (Cons Bool h t)) hCons
  }

fn insert_true_bool (xs : List Bool) : List Bool =
  match xs {
    Nil ↦ Cons Bool True (Nil Bool);
    Cons h t ↦
      match h {
        True ↦ Cons Bool True (Cons Bool True t);
        False ↦ Cons Bool False (insert_true_bool t)
      }
  }

fn sort_bool (xs : List Bool) : List Bool =
  match xs {
    Nil ↦ Nil Bool;
    Cons h t ↦
      match h {
        False ↦ Cons Bool False (sort_bool t);
        True ↦ insert_true_bool (sort_bool t)
      }
  }

theorem sorted_insert_true_bool
      (xs : List Bool)
    : is_sorted Bool bool_leq xs → is_sorted Bool bool_leq (insert_true_bool xs) =
  match xs {
    Nil ↦ λh. Proved;
    Cons h t ↦
      match h {
        True ↦ λhxs. bool_cons_sorted True (Cons Bool True t) hxs Proved;
        False ↦
          λhxs.
            bool_cons_sorted
              False
              (insert_true_bool t)
              (sorted_insert_true_bool t ((proof tail for is_sorted) False t hxs))
              ((proof false for bool_head_leq) (insert_true_bool t))
      }
  }

theorem sort_bool_sorted (xs : List Bool) : is_sorted Bool bool_leq (sort_bool xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      match h {
        False ↦
          let
            sorted_tail = sort_bool t;
            tail_is_sorted = sort_bool_sorted t;
            false_precedes_tail = (proof false for bool_head_leq) sorted_tail
          in
            bool_cons_sorted False sorted_tail tail_is_sorted false_precedes_tail;
        True ↦
          let
            sorted_tail = sort_bool t;
            tail_is_sorted = sort_bool_sorted t
          in
            sorted_insert_true_bool sorted_tail tail_is_sorted
      }
  }

theorem insert_true_bool_count_false
      (xs : List Bool)
    : Equal Nat
        (count Bool (eq_from_ord Bool bool_leq) False (insert_true_bool xs))
        (count Bool (eq_from_ord Bool bool_leq) False xs) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      match h {
        True ↦ Refl;
        False ↦
          cong
            Nat
            Nat
            (count Bool (eq_from_ord Bool bool_leq) False (insert_true_bool t))
            (count Bool (eq_from_ord Bool bool_leq) False t)
            Suc
            (insert_true_bool_count_false t)
      }
  }

theorem insert_true_bool_count_true
      (xs : List Bool)
    : Equal Nat
        (count Bool (eq_from_ord Bool bool_leq) True (insert_true_bool xs))
        (Suc (count Bool (eq_from_ord Bool bool_leq) True xs)) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      match h {
        True ↦ Refl;
        False ↦ insert_true_bool_count_true t
      }
  }

theorem sort_bool_count_false
      (xs : List Bool)
    : Equal Nat
        (count Bool (eq_from_ord Bool bool_leq) False xs)
        (count Bool (eq_from_ord Bool bool_leq) False (sort_bool xs)) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      match h {
        False ↦
          cong
            Nat
            Nat
            (count Bool (eq_from_ord Bool bool_leq) False t)
            (count Bool (eq_from_ord Bool bool_leq) False (sort_bool t))
            Suc
            (sort_bool_count_false t);
        True ↦
          trans
            Nat
            (count Bool (eq_from_ord Bool bool_leq) False t)
            (count Bool (eq_from_ord Bool bool_leq) False (sort_bool t))
            (count Bool (eq_from_ord Bool bool_leq) False (insert_true_bool (sort_bool t)))
            (sort_bool_count_false t)
            (sym
              Nat
              (count Bool (eq_from_ord Bool bool_leq) False (insert_true_bool (sort_bool t)))
              (count Bool (eq_from_ord Bool bool_leq) False (sort_bool t))
              (insert_true_bool_count_false (sort_bool t)))
      }
  }

theorem sort_bool_count_true
      (xs : List Bool)
    : Equal Nat
        (count Bool (eq_from_ord Bool bool_leq) True xs)
        (count Bool (eq_from_ord Bool bool_leq) True (sort_bool xs)) =
  match xs {
    Nil ↦ Proved;
    Cons h t ↦
      match h {
        False ↦ sort_bool_count_true t;
        True ↦
          trans
            Nat
            (Suc (count Bool (eq_from_ord Bool bool_leq) True t))
            (Suc (count Bool (eq_from_ord Bool bool_leq) True (sort_bool t)))
            (count Bool (eq_from_ord Bool bool_leq) True (insert_true_bool (sort_bool t)))
            (cong
              Nat
              Nat
              (count Bool (eq_from_ord Bool bool_leq) True t)
              (count Bool (eq_from_ord Bool bool_leq) True (sort_bool t))
              Suc
              (sort_bool_count_true t))
            (sym
              Nat
              (count Bool (eq_from_ord Bool bool_leq) True (insert_true_bool (sort_bool t)))
              (Suc (count Bool (eq_from_ord Bool bool_leq) True (sort_bool t)))
              (insert_true_bool_count_true (sort_bool t)))
      }
  }

theorem sort_bool_perm
      (xs : List Bool)
    : Perm Bool (eq_from_ord Bool bool_leq) xs (sort_bool xs) =
  match xs {
    Nil ↦
      λq.
        match q {
          False ↦ Proved;
          True ↦ Proved
        };
    Cons h t ↦
      λq.
        match q {
          False ↦ sort_bool_count_false (Cons Bool h t);
          True ↦ sort_bool_count_true (Cons Bool h t)
        }
  }
```

#### Filtered order and occurrence counting

Filtered order and occurrence counting are generic properties of lists, not of
event timestamps. `filter_sorted` preserves sorting across dropped elements
when the comparator is transitive. The public `filter_starts_after` proof
retains the head-order fact through filtering a sorted tail; the public
`list_sorted_head_bounded` lifts head order to any tail member when the
comparator is transitive. EventTrace
uses it when distributing a window across a merge. The public sorted-cons,
tail and head bridges reuse the existing private sorted-head proof family.
`count_cons`, `count_left_first` and `count_right_first` account for a
predicate-recognized occurrence without requiring a comparator or sorted input.
The public `list_append::count` proof inducts on the left list and uses
`count_left_first` to preserve every occurrence across concatenation, including
duplicates; the intermediate case-split and arithmetic helpers remain private.

```ken
pub fn starts_after (a : Type) (le : a → a → Bool) (h : a) (xs : List a) : Prop =
  derived_sort_head_ordered a le h xs

pub theorem list_sorted_cons
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : is_sorted a le xs → starts_after a le x xs → is_sorted a le (Cons a x xs) =
  derived_sort_sorted_cons a le x xs

pub theorem list_sorted_tail
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : is_sorted a le (Cons a x xs) → is_sorted a le xs =
  derived_sort_sorted_tail a le x xs

pub theorem list_sorted_head
      (a : Type) (le : a → a → Bool) (x : a) (xs : List a)
    : is_sorted a le (Cons a x xs) → starts_after a le x xs =
  derived_sort_sorted_head a le x xs

pub theorem list_sorted_head_bounded
      (a : Type)
      (le : a → a → Bool)
      (transitive : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (head : a)
      (tail : List a)
    : is_sorted a le (Cons a head tail)
      → (y : a)
      → list_elem a y tail
      → Equal Bool (le head y) True =
  match tail {
    Nil ↦ λordered. λy. λmember. absurd member;
    Cons next rest ↦
      λordered.
        λy.
          λmember.
            elim_trunc
              (Equal Bool (le head y) True)
              (λcase.
                match case {
                  Inl same ↦
                    J
                      (λv _. Equal Bool (le head v) True)
                      (and_fst
                        (Equal Bool (le head next) True)
                        (is_sorted a le (Cons a next rest))
                        ordered)
                      (sym a y next same);
                  Inr later ↦
                    transitive
                      head
                      next
                      y
                      (and_fst
                        (Equal Bool (le head next) True)
                        (is_sorted a le (Cons a next rest))
                        ordered)
                      (list_sorted_head_bounded
                        a
                        le
                        transitive
                        next
                        rest
                        (and_snd
                          (Equal Bool (le head next) True)
                          (is_sorted a le (Cons a next rest))
                          ordered)
                        y
                        later)
                })
              member
  }

theorem starts_after_trans
      (a : Type)
      (le : a → a → Bool)
      (le_trans : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (x : a)
      (y : a)
      (zs : List a)
    : Equal Bool (le x y) True → starts_after a le y zs → starts_after a le x zs =
  match zs {
    Nil ↦ λxy. λyz. Proved;
    Cons z r ↦ λxy. λyz. le_trans x y z xy yz
  }

theorem filter_starts_after_cons
      (a : Type)
      (le : a → a → Bool)
      (le_trans : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (keep : a → Bool)
      (x : a)
      (y : a)
      (ys : List a)
      (ih : starts_after a le y (filter a keep ys))
      (xy : Equal Bool (le x y) True)
      (decision : Bool)
    : Equal Bool (keep y) decision → starts_after a le x (filter a keep (Cons a y ys)) =
  match decision {
    True ↦
      λkept.
        J
          (λchoice _.
            starts_after
              a
              le
              x
              (match choice {
                True ↦ Cons a y (filter a keep ys);
                False ↦ filter a keep ys
              }))
          xy
          (sym Bool (keep y) True kept);
    False ↦
      λdropped.
        J
          (λchoice _.
            starts_after
              a
              le
              x
              (match choice {
                True ↦ Cons a y (filter a keep ys);
                False ↦ filter a keep ys
              }))
          (starts_after_trans a le le_trans x y (filter a keep ys) xy ih)
          (sym Bool (keep y) False dropped)
  }

pub theorem filter_starts_after
      (a : Type)
      (le : a → a → Bool)
      (le_trans : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (keep : a → Bool)
      (x : a)
      (xs : List a)
    : is_sorted a le (Cons a x xs) → starts_after a le x (filter a keep xs) =
  match xs {
    Nil ↦ λsorted_input. Proved;
    Cons y ys ↦
      λsorted_input.
        filter_starts_after_cons
          a
          le
          le_trans
          keep
          x
          y
          ys
          (filter_starts_after
            a
            le
            le_trans
            keep
            y
            ys
            (list_sorted_tail a le x (Cons a y ys) sorted_input))
          (list_sorted_head a le x (Cons a y ys) sorted_input)
          (keep y)
          Refl
  }

theorem filter_sorted_cons
      (a : Type)
      (le : a → a → Bool)
      (keep : a → Bool)
      (y : a)
      (ys : List a)
      (ih : is_sorted a le (filter a keep ys))
      (head_before : starts_after a le y (filter a keep ys))
      (decision : Bool)
    : Equal Bool (keep y) decision → is_sorted a le (filter a keep (Cons a y ys)) =
  match decision {
    True ↦
      λkept.
        J
          (λchoice _.
            is_sorted
              a
              le
              (match choice {
                True ↦ Cons a y (filter a keep ys);
                False ↦ filter a keep ys
              }))
          (list_sorted_cons a le y (filter a keep ys) ih head_before)
          (sym Bool (keep y) True kept);
    False ↦
      λdropped.
        J
          (λchoice _.
            is_sorted
              a
              le
              (match choice {
                True ↦ Cons a y (filter a keep ys);
                False ↦ filter a keep ys
              }))
          ih
          (sym Bool (keep y) False dropped)
  }

pub theorem filter_sorted
      (a : Type)
      (le : a → a → Bool)
      (le_trans : (x : a)
        → (y : a)
        → (z : a)
        → Equal
        Bool
        (le x y)
        True
        → Equal
        Bool
        (le y z)
        True
        → Equal
        Bool
        (le x z)
        True)
      (keep : a → Bool)
      (xs : List a)
    : is_sorted a le xs → is_sorted a le (filter a keep xs) =
  match xs {
    Nil ↦ λsorted_input. Proved;
    Cons y ys ↦
      λsorted_input.
        filter_sorted_cons
          a
          le
          keep
          y
          ys
          (filter_sorted a le le_trans keep ys (list_sorted_tail a le y ys sorted_input))
          (filter_starts_after a le le_trans keep y ys sorted_input)
          (keep y)
          Refl
  }

theorem count_cons_case
      (a : Type) (eqf : a → a → Bool) (q : a) (x : a) (xs : List a) (decision : Bool)
    : Equal Bool (eqf q x) decision
      → Equal Nat
        (count a eqf q (Cons a x xs))
        (add (count a eqf q xs) (count a eqf q (Cons a x (Nil a)))) =
  match decision {
    True ↦
      λmatched.
        J
          (λchoice _.
            Equal
              Nat
              (match choice {
                True ↦ Suc (count a eqf q xs);
                False ↦ count a eqf q xs
              })
              (add
                (count a eqf q xs)
                (match choice {
                  True ↦ Suc (count a eqf q (Nil a));
                  False ↦ count a eqf q (Nil a)
                })))
          Refl
          (sym Bool (eqf q x) True matched);
    False ↦
      λunmatched.
        J
          (λchoice _.
            Equal
              Nat
              (match choice {
                True ↦ Suc (count a eqf q xs);
                False ↦ count a eqf q xs
              })
              (add
                (count a eqf q xs)
                (match choice {
                  True ↦ Suc (count a eqf q (Nil a));
                  False ↦ count a eqf q (Nil a)
                })))
          Refl
          (sym Bool (eqf q x) False unmatched)
  }

pub theorem count_cons
      (a : Type) (eqf : a → a → Bool) (q : a) (x : a) (xs : List a)
    : Equal Nat
        (count a eqf q (Cons a x xs))
        (add (count a eqf q xs) (count a eqf q (Cons a x (Nil a)))) =
  count_cons_case a eqf q x xs (eqf q x) Refl

theorem add_right_comm
      (m : Nat) (n : Nat) (k : Nat)
    : Equal Nat (add (add m n) k) (add (add m k) n) =
  match n {
    Zero ↦ Refl;
    Suc rest ↦
      trans
        Nat
        (add (add m (Suc rest)) k)
        (Suc (add (add m rest) k))
        (add (add m k) (Suc rest))
        ((proof suc_l for add) (add m rest) k)
        (cong Nat Nat (add (add m rest) k) (add (add m k) rest) Suc (add_right_comm m rest k))
  }

pub theorem count_left_first
      (a : Type)
      (eqf : a → a → Bool)
      (q : a)
      (x : a)
      (xt : List a)
      (merged : List a)
      (ys : List a)
      (merged_count : Equal
        Nat
        (count a eqf q merged)
        (add (count a eqf q xt) (count a eqf q ys)))
    : Equal Nat
        (count a eqf q (Cons a x merged))
        (add (count a eqf q (Cons a x xt)) (count a eqf q ys)) =
  trans
    Nat
    (count a eqf q (Cons a x merged))
    (add (count a eqf q merged) (count a eqf q (Cons a x (Nil a))))
    (add (count a eqf q (Cons a x xt)) (count a eqf q ys))
    (count_cons a eqf q x merged)
    (trans
      Nat
      (add (count a eqf q merged) (count a eqf q (Cons a x (Nil a))))
      (add (add (count a eqf q xt) (count a eqf q ys)) (count a eqf q (Cons a x (Nil a))))
      (add (count a eqf q (Cons a x xt)) (count a eqf q ys))
      (cong
        Nat
        Nat
        (count a eqf q merged)
        (add (count a eqf q xt) (count a eqf q ys))
        (λj. add j (count a eqf q (Cons a x (Nil a))))
        merged_count)
      (trans
        Nat
        (add (add (count a eqf q xt) (count a eqf q ys)) (count a eqf q (Cons a x (Nil a))))
        (add (add (count a eqf q xt) (count a eqf q (Cons a x (Nil a)))) (count a eqf q ys))
        (add (count a eqf q (Cons a x xt)) (count a eqf q ys))
        (add_right_comm
          (count a eqf q xt)
          (count a eqf q ys)
          (count a eqf q (Cons a x (Nil a))))
        (cong
          Nat
          Nat
          (add (count a eqf q xt) (count a eqf q (Cons a x (Nil a))))
          (count a eqf q (Cons a x xt))
          (λj. add j (count a eqf q ys))
          (sym
            Nat
            (count a eqf q (Cons a x xt))
            (add (count a eqf q xt) (count a eqf q (Cons a x (Nil a))))
            (count_cons a eqf q x xt)))))

pub proof count for list_append
      (a : Type) (eqf : a → a → Bool) (q : a) (xs : List a)
    : (ys : List a)
      → Equal Nat
        (count a eqf q (list_append a xs ys))
        (add (count a eqf q xs) (count a eqf q ys)) =
  match xs {
    Nil ↦
      λys.
        sym
          Nat
          (add Zero (count a eqf q ys))
          (count a eqf q ys)
          ((proof zero_l for add) (count a eqf q ys));
    Cons x xt ↦
      λys.
        count_left_first
          a
          eqf
          q
          x
          xt
          (list_append a xt ys)
          ys
          (list_append::count a eqf q xt ys)
  }

pub theorem count_right_first
      (a : Type)
      (eqf : a → a → Bool)
      (q : a)
      (left_count : Nat)
      (y : a)
      (yt : List a)
      (merged : List a)
      (merged_count : Equal Nat (count a eqf q merged) (add left_count (count a eqf q yt)))
    : Equal Nat
        (count a eqf q (Cons a y merged))
        (add left_count (count a eqf q (Cons a y yt))) =
  match eqf q y eqn : occurrence {
    True ↦
      J
        (λdecision _.
          Equal
            Nat
            (match decision {
              True ↦ Suc (count a eqf q merged);
              False ↦ count a eqf q merged
            })
            (add
              left_count
              (match decision {
                True ↦ Suc (count a eqf q yt);
                False ↦ count a eqf q yt
              })))
        (cong
          Nat
          Nat
          (count a eqf q merged)
          (add left_count (count a eqf q yt))
          Suc
          merged_count)
        (sym Bool (eqf q y) True occurrence);
    False ↦
      J
        (λdecision _.
          Equal
            Nat
            (match decision {
              True ↦ Suc (count a eqf q merged);
              False ↦ count a eqf q merged
            })
            (add
              left_count
              (match decision {
                True ↦ Suc (count a eqf q yt);
                False ↦ count a eqf q yt
              })))
        merged_count
        (sym Bool (eqf q y) False occurrence)
  }
```

### 4.4 CAT-3 D3 — projection-abstraction classes

Ordinary class records over the landed right-nested Σ record machinery.
The concrete lens is intentionally over `Pair Bool Bool` only — a
polymorphic `Lens s a` / `Iso a b` and quotient-carrier views need surface
support that is not part of this slice. Every law field below closes by
`Refl`, since each concrete operation (`fst_pair_bool_bool`,
`set_fst_pair_bool_bool`, the two `Bool`-identity functions) reduces
definitionally once applied.

```ken
class View A {
  project : A → A
}

class Lens A {
  get : Pair Bool Bool → Bool;
  set : Bool → Pair Bool Bool → Pair Bool Bool;
  get_set : (a : Bool) → (s : Pair Bool Bool) → Equal Bool (get (set a s)) a;
  set_get : (s : Pair Bool Bool) → Equal (Pair Bool Bool) (set (get s) s) s;
  set_set :
    (a : Bool)
    → (b : Bool)
    → (s : Pair Bool Bool)
    → Equal (Pair Bool Bool) (set b (set a s)) (set b s)
}

class Iso A {
  to : Bool → Bool;
  from : Bool → Bool;
  to_from : (x : Bool) → Equal Bool (to (from x)) x;
  from_to : (x : Bool) → Equal Bool (from (to x)) x
}

class Representation A {
  encode : Bool → Bool;
  decode : Bool → Bool;
  roundtrip : (x : Bool) → Equal Bool (decode (encode x)) x
}

def TrueBool = {b : Bool | Equal Bool b True}

class RefinementView A {
  project : TrueBool → Bool
}

class IndexedView A {
  project : Pair Bool Bool → Bool → Bool
}

class SetoidMorphism A {
  project : Bool → Bool;
  respects : (x : Bool) → (y : Bool) → (Equal Bool x y) → Equal Bool (project x) (project y)
}

fn id_bool (x : Bool) : Bool = x

fn fst_pair_bool_bool (p : Pair Bool Bool) : Bool = pair_fst Bool Bool p

fn set_fst_pair_bool_bool (a : Bool) (p : Pair Bool Bool) : Pair Bool Bool =
  mk_pair Bool Bool a (pair_snd Bool Bool p)

theorem fst_lens_get_set
      (a : Bool) (s : Pair Bool Bool)
    : Equal Bool (fst_pair_bool_bool (set_fst_pair_bool_bool a s)) a =
  Refl

theorem fst_lens_set_get
      (s : Pair Bool Bool)
    : Equal (Pair Bool Bool) (set_fst_pair_bool_bool (fst_pair_bool_bool s) s) s =
  Refl

proof set_set for set_fst_pair_bool_bool
      (a : Bool) (b : Bool) (s : Pair Bool Bool)
    : Equal
        (Pair Bool Bool)
        (set_fst_pair_bool_bool b (set_fst_pair_bool_bool a s))
        (set_fst_pair_bool_bool b s) =
  Refl

instance View Bool {
  project = id_bool
}

instance Lens Unit {
  get = fst_pair_bool_bool;
  set = set_fst_pair_bool_bool;
  get_set = fst_lens_get_set;
  set_get = fst_lens_set_get;
  set_set = proof set_set for set_fst_pair_bool_bool
}

fn bool_iso_to (x : Bool) : Bool = x

fn bool_iso_from (x : Bool) : Bool = x

theorem bool_iso_to_from (x : Bool) : Equal Bool (bool_iso_to (bool_iso_from x)) x = Refl

theorem bool_iso_from_to (x : Bool) : Equal Bool (bool_iso_from (bool_iso_to x)) x = Refl

instance Iso Unit {
  to = bool_iso_to;
  from = bool_iso_from;
  to_from = bool_iso_to_from;
  from_to = bool_iso_from_to
}

instance Representation Unit {
  encode = bool_iso_to;
  decode = bool_iso_from;
  roundtrip = bool_iso_from_to
}

fn true_refinement_project (x : {b : Bool | Equal Bool b True}) : Bool = x

instance RefinementView Unit {
  project = true_refinement_project
}

fn bool_pair_index_project (p : Pair Bool Bool) (ix : Bool) : Bool =
  match ix {
    False ↦ pair_fst Bool Bool p;
    True ↦ pair_snd Bool Bool p
  }

instance IndexedView Unit {
  project = bool_pair_index_project
}

proof respects for id_bool
      (x : Bool) (y : Bool)
    : Equal Bool x y → Equal Bool (id_bool x) (id_bool y) =
  λp. p

instance SetoidMorphism Unit {
  project = id_bool;
  respects = proof respects for id_bool
}
```

### 4.5 The remaining floor combinators

`sub`, imported from the canonical `Data.Numeric.Nat.Order` provider, is
saturating `Nat` monus and never underflows. `§4.6`'s `slice` needs exactly
this structural computation for its length. The imported `list_eq` and
`list_compare` complete the seven-combinator floor from `§1`.
`compare_char` is a faithful 3-way repackaging of the landed `leqChar`/`eqChar`
(`crates/ken-elaborator/src/decimal_char.rs`, Rust-side primitives — not
catalog declarations, so their own names are untouched by this catalog's
casing convention), not a re-derivation of `Char` comparison (settled input
#4, `docs/program/wp/L3-strings-surface.md §2`): `eqChar` decides equality
directly; otherwise `Lt`/`Gt` follow from `leqChar`'s antisymmetry and
totality (both landed `Ord Char` laws, by transport from `Ord Int`).

```ken
fn compare_char (a : Char) (b : Char) : OrdResult =
  match eqChar a b {
    True ↦ ord_eq;
    False ↦
      match leqChar a b {
        True ↦ ord_lt;
        False ↦ ord_gt
      }
  }
```

### 4.6 The 5 derived `String` ops

Routed through the real `string_to_list_char`/`list_char_to_string` round
trip (slice 1). These ship as plain functions — `eq`/`compare` are
tested-not-trusted Boolean/decision ops, not lawful `DecEq String`/
`Ord String` instances (that transport needs a lawful `DecEq Char`, not yet
landed — a tracked follow-on; filing these as proof-carrying instances now
would over-claim the trust level). `slice` clamps by construction: `drop`
past the end yields `Nil`, `take` past the end stops at the end, and the
length `sub j i` saturates at `0` when `j < i` — never an underflow,
never stuck. `char_at` is total and honest about absence — `Option Char`,
never a sentinel or a partial index. `eq` is codepoint-wise equality over
the scalar sequence, riding the landed `eqChar` — this is never
NFC-normalization equality (ADR 0010 §3: that identifies distinct scalar
sequences, so over the codepoint carrier it is non-canonical — a lawful
`DecEq` for it would inhabit `Bottom`). `compare` is 3-way, codepoint-wise
lexicographic order — the more fundamental op, subsuming `<=`/`<`/`==`
(a `leq`-only interface cannot cheaply recover a 3-way result).

```ken
fn concat (a : String) (b : String) : String =
  list_char_to_string (list_append Char (string_to_list_char a) (string_to_list_char b))

fn slice (i : Nat) (j : Nat) (s : String) : String =
  let
    characters = string_to_list_char s;
    suffix = drop Char i characters;
    slice_width = sub j i;
    selected_window = take Char slice_width suffix
  in
    list_char_to_string selected_window

fn char_at (i : Nat) (s : String) : Option Char = nth Char i (string_to_list_char s)

fn eq (a : String) (b : String) : Bool =
  list_eq Char eqChar (string_to_list_char a) (string_to_list_char b)

fn compare (a : String) (b : String) : OrdResult =
  list_compare Char compare_char (string_to_list_char a) (string_to_list_char b)

theorem concat_char_count
      (a : String)
      (b : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string
            (list_append Char (string_to_list_char a) (string_to_list_char b))))
        (list_append Char (string_to_list_char a) (string_to_list_char b)))
    : Equal Nat
        (length Char (string_to_list_char (concat a b)))
        (add (length Char (string_to_list_char a)) (length Char (string_to_list_char b))) =
  let
    joined_chars = list_append Char (string_to_list_char a) (string_to_list_char b);
    joined_view : Equal (List Char) (string_to_list_char (concat a b)) joined_chars =
      concat_view a b h;
    view_count : Equal Nat
      (length Char (string_to_list_char (concat a b)))
      (length Char joined_chars) =
      cong
        (List Char)
        Nat
        (string_to_list_char (concat a b))
        joined_chars
        (length Char)
        joined_view
  in
    trans
      Nat
      (length Char (string_to_list_char (concat a b)))
      (length Char joined_chars)
      (add (length Char (string_to_list_char a)) (length Char (string_to_list_char b)))
      view_count
      (list_append::length Char (string_to_list_char a) (string_to_list_char b))

theorem slice_char_count
      (i : Nat)
      (j : Nat)
      (s : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string (take Char (sub j i) (drop Char i (string_to_list_char s)))))
        (take Char (sub j i) (drop Char i (string_to_list_char s))))
    : Equal Nat
        (length Char (string_to_list_char (slice i j s)))
        (min (sub j i) (sub (length Char (string_to_list_char s)) i)) =
  let
    characters = string_to_list_char s;
    suffix = drop Char i characters;
    slice_width = sub j i;
    selected_window = take Char slice_width suffix;
    window_view : Equal (List Char) (string_to_list_char (slice i j s)) selected_window =
      slice_view i j s h;
    view_count : Equal Nat
      (length Char (string_to_list_char (slice i j s)))
      (length Char selected_window) =
      cong
        (List Char)
        Nat
        (string_to_list_char (slice i j s))
        selected_window
        (length Char)
        window_view;
    selected_count : Equal Nat
      (length Char selected_window)
      (min slice_width (length Char suffix)) =
      length_take_min Char slice_width suffix;
    suffix_count : Equal Nat (length Char suffix) (sub (length Char characters) i) =
      length_drop Char i characters
  in
    trans
      Nat
      (length Char (string_to_list_char (slice i j s)))
      (length Char selected_window)
      (min slice_width (sub (length Char characters) i))
      view_count
      (trans
        Nat
        (length Char selected_window)
        (min slice_width (length Char suffix))
        (min slice_width (sub (length Char characters) i))
        selected_count
        (cong
          Nat
          Nat
          (length Char suffix)
          (sub (length Char characters) i)
          (min slice_width)
          suffix_count))

theorem concat_view
      (a : String)
      (b : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string
            (list_append Char (string_to_list_char a) (string_to_list_char b))))
        (list_append Char (string_to_list_char a) (string_to_list_char b)))
    : Equal
        (List Char)
        (string_to_list_char (concat a b))
        (list_append Char (string_to_list_char a) (string_to_list_char b)) =
  h

theorem slice_view
      (i : Nat)
      (j : Nat)
      (s : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string (take Char (sub j i) (drop Char i (string_to_list_char s)))))
        (take Char (sub j i) (drop Char i (string_to_list_char s))))
    : Equal
        (List Char)
        (string_to_list_char (slice i j s))
        (take Char (sub j i) (drop Char i (string_to_list_char s))) =
  h
```

The count laws apply to the specific assembled character list only when its
encode-then-decode round trip preserves that list. Their proofs lift the
corresponding view equality through `length` and use the generic append,
take, and drop length laws. The view equalities themselves restate their
explicit premises after unfolding the transparent string operations. NFC
normalization happens when a literal is admitted: a decomposed list such as
`['e', U+301]` is the view of no String literal. That is why the laws require
the assembled list's round trip as a premise. No closed term currently
discharges the round-trip premise; these laws apply to a consumer that obtains
it (e.g., from a future conditional section certificate, an operator TCB
decision). Neither count law claims an unconditional equation for arbitrary
strings. `list_char_to_string` is conversion-opaque: even for ASCII or `Nil`,
`string_to_list_char (list_char_to_string cs)` does not reduce definitionally
to `cs`, and the count equations do not close by `Refl`.

```ken example
theorem derived_example_concat_char_count_generic
      (a : String)
      (b : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string
            (list_append Char (string_to_list_char a) (string_to_list_char b))))
        (list_append Char (string_to_list_char a) (string_to_list_char b)))
    : Equal Nat
        (length Char (string_to_list_char (concat a b)))
        (add (length Char (string_to_list_char a)) (length Char (string_to_list_char b))) =
  concat_char_count a b h

theorem derived_example_slice_char_count_generic
      (i : Nat)
      (j : Nat)
      (s : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string (take Char (sub j i) (drop Char i (string_to_list_char s)))))
        (take Char (sub j i) (drop Char i (string_to_list_char s))))
    : Equal Nat
        (length Char (string_to_list_char (slice i j s)))
        (min (sub j i) (sub (length Char (string_to_list_char s)) i)) =
  slice_char_count i j s h

theorem derived_example_concat_view_generic
      (a : String)
      (b : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string
            (list_append Char (string_to_list_char a) (string_to_list_char b))))
        (list_append Char (string_to_list_char a) (string_to_list_char b)))
    : Equal
        (List Char)
        (string_to_list_char (concat a b))
        (list_append Char (string_to_list_char a) (string_to_list_char b)) =
  concat_view a b h

theorem derived_example_slice_view_generic
      (i : Nat)
      (j : Nat)
      (s : String)
      (h : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string (take Char (sub j i) (drop Char i (string_to_list_char s)))))
        (take Char (sub j i) (drop Char i (string_to_list_char s))))
    : Equal
        (List Char)
        (string_to_list_char (slice i j s))
        (take Char (sub j i) (drop Char i (string_to_list_char s))) =
  slice_view i j s h
```

```ken reject
theorem derived_reject_unconditional_concat_char_count
      (a : String) (b : String)
    : Equal Nat
        (length Char (string_to_list_char (concat a b)))
        (add (length Char (string_to_list_char a)) (length Char (string_to_list_char b))) =
  Refl
```

```ken reject
theorem derived_reject_unconditional_slice_char_count
      (i : Nat) (j : Nat) (s : String)
    : Equal Nat
        (length Char (string_to_list_char (slice i j s)))
        (min (sub j i) (sub (length Char (string_to_list_char s)) i)) =
  Refl
```

```ken reject
const derived_nfc_base : String = "e"

const derived_nfc_mark : String = "\u{301}"

theorem derived_reject_round_trip_not_definitional
    : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string
            (list_append
              Char
              (string_to_list_char derived_nfc_base)
              (string_to_list_char derived_nfc_mark))))
        (list_append
          Char
          (string_to_list_char derived_nfc_base)
          (string_to_list_char derived_nfc_mark)) =
  Refl
```

The same round-trip obstruction occurs with ASCII, independently of NFC.
At literal admission, however, decomposed and composed spellings have the
same normalized character view.

```ken reject
const derived_ascii_left : String = "a"

const derived_ascii_right : String = "b"

theorem derived_reject_ascii_round_trip_not_definitional
    : Equal
        (List Char)
        (string_to_list_char
          (list_char_to_string
            (list_append
              Char
              (string_to_list_char derived_ascii_left)
              (string_to_list_char derived_ascii_right))))
        (list_append
          Char
          (string_to_list_char derived_ascii_left)
          (string_to_list_char derived_ascii_right)) =
  Refl
```

```ken example
const derived_nfc_decomposed_literal : String = "e\u{301}"

const derived_nfc_composed_literal : String = "\u{e9}"

theorem derived_example_nfc_literal_admission
    : Equal
        (List Char)
        (string_to_list_char derived_nfc_decomposed_literal)
        (string_to_list_char derived_nfc_composed_literal) =
  Refl
```

### 4.7 The derived `Bytes` structural fold

`bytes_nat_length` is ordinary checked Ken over the `List UInt8` view. It
reuses the already-termination-checked generic `length` fold above; the only
trusted cost is the fixed `Bytes ↔ List UInt8` primitive pair and its two
registered round-trip propositions. This definition adds no primitive,
postulate, cached-`Nat` carrier, or `Axiom`.

```ken
pub fn bytes_nat_length (bs : Bytes) : Nat = length UInt8 (bytes_to_list bs)
```

The following checked owner examples instantiate private CAT-3 structural,
sortedness, and lens laws, then evaluate two concrete slice inputs. They are
not tangled or exported. No general slice law is proved here. Each rejected
false proof has a matching checked use of its private operations; the take/drop,
sortedness, permutation, and lens controls differ only in their claimed endpoint.

```ken example
fn derived_example_cat3_to_true (x : Nat) : Bool = True

fn derived_example_cat3_nat_eq_all (x : Nat) (y : Nat) : Bool = True

theorem derived_example_cat3_take_drop
    : Equal
        (List Bool)
        (list_append
          Bool
          (take Bool (Suc Zero) (Cons Bool True (Cons Bool False (Nil Bool))))
          (drop Bool (Suc Zero) (Cons Bool True (Cons Bool False (Nil Bool)))))
        (Cons Bool True (Cons Bool False (Nil Bool))) =
  take_drop_decomposition Bool (Suc Zero) (Cons Bool True (Cons Bool False (Nil Bool)))

theorem derived_example_cat3_map_length
    : Equal Nat
        (length
          Bool
          (map
            Nat
            Bool
            derived_example_cat3_to_true
            (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))))
        (length Nat (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))) =
  map_length
    Nat
    Bool
    derived_example_cat3_to_true
    (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))

theorem derived_example_cat3_length_take_min
    : Equal Nat
        (length Nat (take Nat (Suc Zero) (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))))
        (min (Suc Zero) (length Nat (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat))))) =
  length_take_min Nat (Suc Zero) (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))

theorem derived_example_cat3_filter_mem
    : Equal Bool
        (mem
          Nat
          derived_example_cat3_nat_eq_all
          Zero
          (filter Nat derived_example_cat3_to_true (Cons Nat (Suc Zero) (Nil Nat))))
        True =
  Proved

theorem derived_example_cat3_take_drop_negative_control
    : Equal
        (List Bool)
        (list_append
          Bool
          (take Bool (Suc Zero) (Cons Bool True (Nil Bool)))
          (drop Bool (Suc Zero) (Cons Bool True (Nil Bool))))
        (Cons Bool True (Nil Bool)) =
  take_drop_decomposition Bool (Suc Zero) (Cons Bool True (Nil Bool))
```

```ken reject
theorem derived_reject_cat3_wrong_take_drop
    : Equal
        (List Bool)
        (list_append
          Bool
          (take Bool (Suc Zero) (Cons Bool True (Nil Bool)))
          (drop Bool (Suc Zero) (Cons Bool True (Nil Bool))))
        (Nil Bool) =
  take_drop_decomposition Bool (Suc Zero) (Cons Bool True (Nil Bool))
```

```ken example
theorem derived_example_cat3_sort_bool_sorted
    : is_sorted Bool bool_leq
        (sort_bool (Cons Bool True (Cons Bool False (Cons Bool True (Nil Bool))))) =
  sort_bool_sorted (Cons Bool True (Cons Bool False (Cons Bool True (Nil Bool))))

theorem derived_example_cat3_sort_bool_perm
    : Perm Bool
        (eq_from_ord Bool bool_leq)
        (Cons Bool True (Cons Bool False (Cons Bool True (Nil Bool))))
        (sort_bool (Cons Bool True (Cons Bool False (Cons Bool True (Nil Bool))))) =
  sort_bool_perm (Cons Bool True (Cons Bool False (Cons Bool True (Nil Bool))))

theorem derived_example_cat3_sorted_negative_control
    : is_sorted Bool bool_leq (Cons Bool False (Cons Bool True (Nil Bool))) =
  sort_bool_sorted (Cons Bool True (Cons Bool False (Nil Bool)))
```

```ken reject
theorem derived_reject_cat3_bad_sorted
    : is_sorted Bool bool_leq (Cons Bool True (Cons Bool False (Nil Bool))) =
  sort_bool_sorted (Cons Bool True (Cons Bool False (Nil Bool)))
```

```ken reject
theorem derived_reject_cat3_bad_perm
    : Perm Bool
        (eq_from_ord Bool bool_leq)
        (Cons Bool True (Cons Bool False (Cons Bool True (Nil Bool))))
        (Nil Bool) =
  sort_bool_perm (Cons Bool True (Cons Bool False (Cons Bool True (Nil Bool))))
```

```ken example
theorem derived_example_cat3_lens_get_set
    : Equal Bool
        (fst_pair_bool_bool (set_fst_pair_bool_bool False (mk_pair Bool Bool True True)))
        False =
  fst_lens_get_set False (mk_pair Bool Bool True True)

theorem derived_example_cat3_lens_set_get
    : Equal
        (Pair Bool Bool)
        (set_fst_pair_bool_bool
          (fst_pair_bool_bool (mk_pair Bool Bool True False))
          (mk_pair Bool Bool True False))
        (mk_pair Bool Bool True False) =
  fst_lens_set_get (mk_pair Bool Bool True False)

theorem derived_example_cat3_lens_set_set
    : Equal
        (Pair Bool Bool)
        (set_fst_pair_bool_bool
          False
          (set_fst_pair_bool_bool True (mk_pair Bool Bool True False)))
        (set_fst_pair_bool_bool False (mk_pair Bool Bool True False)) =
  set_fst_pair_bool_bool::set_set True False (mk_pair Bool Bool True False)

theorem derived_example_cat3_indexed_project
    : Equal Bool (bool_pair_index_project (mk_pair Bool Bool True False) True) False =
  Proved

theorem derived_example_cat3_setoid_project : Equal Bool (id_bool True) (id_bool True) =
  id_bool::respects True True Proved
```

```ken reject
theorem derived_reject_cat3_wrong_lens_get_set
    : Equal Bool
        (fst_pair_bool_bool (set_fst_pair_bool_bool False (mk_pair Bool Bool True True)))
        True =
  fst_lens_get_set False (mk_pair Bool Bool True True)
```

```ken example
const derived_example_cat3_slice_ordinary : String =
  slice (Suc Zero) (Suc (Suc (Suc Zero))) "abcde"

const derived_example_cat3_slice_underflow : String =
  slice (Suc (Suc (Suc Zero))) (Suc Zero) "abcde"
```

These owner-local string examples exercise the private derived operations. The
clamp example takes its upper index as an argument so a host can check the
99-step unary input on a stated-stack thread without giving the CLI's fence
checker that deep a term. They are checked declarations, not package exports.

```ken example
const derived_example_l3_concat_ascii : String = concat "ab" "cd"

const derived_example_l3_concat_multibyte : String = concat "世" "界"

const derived_example_l3_slice_ordinary : String =
  slice (Suc Zero) (Suc (Suc (Suc Zero))) "abcde"

fn derived_example_l3_slice_clamp (upper : Nat) : String = slice Zero upper "abc"

const derived_example_l3_slice_underflow : String = slice (Suc (Suc Zero)) (Suc Zero) "abc"

const derived_example_l3_char_at_found : Option Char = char_at (Suc Zero) "abc"

const derived_example_l3_char_at_oob : Option Char =
  char_at (Suc (Suc (Suc (Suc (Suc Zero))))) "abc"

const derived_example_l3_char_at_empty : Option Char = char_at Zero ""

const derived_example_l3_eq_equal : Bool = eq "abc" "abc"

const derived_example_l3_eq_codepoint : Bool = eq "abc" "abd"

const derived_example_l3_eq_length : Bool = eq "ab" "abc"

const derived_example_l3_compare_prefix : OrdResult = compare "a" "ab"

const derived_example_l3_compare_lex : OrdResult = compare "ab" "b"

const derived_example_l3_compare_greater : OrdResult = compare "b" "a"

const derived_example_l3_compare_equal : OrdResult = compare "ab" "ab"

const derived_example_l3_slice_concat : String = slice Zero (Suc (Suc Zero)) (concat "ab" "cd")
```

This checked String-key observation keeps the private Char comparator in its
owning package. The list comparison and result projection are imported public
operations; the example is not a package export.

```ken example
const derived_example_string_key_order_alpha_beta : Bool =
  ord_result_leq
    (list_compare Char compare_char (string_to_list_char "alpha") (string_to_list_char "beta"))
```

The checked length examples use the private `range` and public `zip`
operations inside this package. The range rejection changes only the claimed
endpoint: the same proof that establishes length `n` cannot establish length
`Suc n`.

```ken example
theorem derived_example_range_length (n : Nat) : Equal Nat (length Nat (range n)) n =
  range_length n

const derived_example_range_two_length : Nat = length Nat (range (Suc (Suc Zero)))
```

```ken reject
theorem derived_reject_range_length_off_by_one
      (n : Nat)
    : Equal Nat (length Nat (range n)) (Suc n) =
  range_length n
```

```ken example
theorem derived_example_zip3v2_length
    : Equal Nat
        (length
          (Pair Nat Nat)
          (zip
            Nat
            Nat
            (Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))
            (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))))
        (Suc (Suc Zero)) =
  zip_length
    Nat
    Nat
    (Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))
    (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat)))

const derived_example_zip3v2_length_value : Nat =
  length
    (Pair Nat Nat)
    (zip
      Nat
      Nat
      (Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat))))
      (Cons Nat Zero (Cons Nat (Suc Zero) (Nil Nat))))
```

These checked obligation shapes use the public comparator-indexed `Perm`.
The constrained form takes the comparator from the imported lawful `Ord Int`
dictionary; the explicit form receives it as an argument.

```ken example
import Core.Classes.LawfulClasses (Ord)

fn derived_example_sort_obligation_explicit
      (cmp : Int → Int → Bool) (ys : List Int) (xs : List Int)
    : Prop =
  And (is_sorted Int cmp ys) (Perm Int cmp ys xs)

fn derived_example_sort_obligation_via_ord
      (ys : List Int) (xs : List Int)
    : Prop
    where Ord Int =
  And (is_sorted Int (d.leq) ys) (Perm Int (d.leq) ys xs)
```

## 5. Design notes

**Package dependency.** The CAT-3 proof terms in `§4.1`–`§4.3` use `cong`/
`sym`/`trans`, so harnesses and consumers load
`catalog/packages/Core/Logic/Transport.ken.md` before this file. The dependency is
proof-only and adds no trusted-base delta.

**SCT sound zone.** Every recursive call in this package is an applied call
whose decreasing argument is a strict subterm of a matched argument (the
`Cons` tail and/or the `Suc` predecessor) — squarely in the termination
checker's sound zone, never leaning on its unapplied-self-reference /
recursion-through-opaque-map over-accept hole.

**Deliverability honesty.** `String` is canonical with respect to `List Char`:
the landed String-side retraction makes `string_to_list_char` injective
(ADR 0010 §2). Therefore `DecEq String`/`Ord String` instances are soundly
deliverable later — but that transport additionally needs a lawful `DecEq
Char`, which is now landed in `Core/Classes/LawfulClasses`. Filing
`eq`/`compare` as proof-carrying instances here would still over-claim the
trust level; this package ships the functions only, honestly.

## 6. Findings

- **Kernel-reduction defect:** none.
- **Abstraction candidate:** `§4.1` now proves private `mem_filter` with an
  explicit comparator/predicate compatibility premise, and proves private
  `mem_filter_sound` without that premise. Both address this module's `filter`;
  neither publishes a new wrapper.
- **Runtime-performance characteristic (non-blocking, forward-tracked).**
  `crates/ken-elaborator/tests/l3_strings_surface_acceptance.rs`'s
  `derived_string_ops_reduce_over_real_roundtrip` test exercises the pinned
  `slice 0 99 "abc"` equivalent-to-`"abc"` conformance case
  (`conformance/surface/collections/seed-collections.md` DS-AC3). Evaluating
  a `take`/`drop`-style structural recursion at a unary-`Nat` depth of ~99
  costs noticeably more than linear time in the current `ken-interp`
  evaluator (empirically ~O(n^3.5–4) in the recursion depth `n`, not
  exponential — a correct value, just slow: this one test takes on the
  order of a few CPU-minutes at `n = 99`, versus sub-millisecond at
  `n <= 40`). This is a pre-existing characteristic of `ken-interp`'s
  reduction strategy for deep unary-`Nat` recursion under nested `match` (no
  prior test exercised `Nat` depths anywhere near this range), **not** a bug
  introduced by this package's derived definitions (the combinators are
  correct and match the spec's mandated shapes exactly), and **not** a
  soundness concern (the interpreter is the tested-not-trusted ring — a
  wrong value, never a false proof, and the value here is correct). Flagged
  to the language-leader/Architect as a forward-tracked `ken-interp`
  performance finding; not a blocker for this package.

## 7. References

None — this entry's design is Ken-native, not consulted from an external
reference implementation.

## 8. Trust  derivation

1. **Spec / WP.** `spec/30-surface/37-strings-collections.md §2.4/§2.5/
   §2.5.1/§4.1`; WP `L3-strings-surface` (this package, slice 2/2);
   `L3-strings-roundtrip` (slice 1, the native round trip this rides).
2. **Public API.** Operations: `bytes_nat_length`, `concat_map`, `contains`,
   `count`, `eq_from_ord`, `filter`, `length`, `list_append`, `list_concat`, `list_all`,
   `map`, `nth`, `reverse`, `reverse_onto`, `take`, `zip`.
   Attached proofs: `list_append::assoc`, `list_append::left_unit`,
   `list_append::right_unit`, `list_append::length`, `list_append::count`,
   `map::append`,
   `map::fusion`, `map::id`, `filter::append`, `filter::length`,
   `filter::empty_if_none`, `take::length`, `take::member`, `take::sorted`,
   `take::filter_prefix`, `take::prefix`, `take::saturated`, `take::map`,
   `nth::at_or_beyond_is_none`,
   `nth::some_below_length`, `reverse::append`, `reverse::cons`,
   `reverse::involutive`, `reverse::perm`.
   Generic sorting adds
   the operations `Perm`, `insert`, and `sort`, with attached proofs
   `insert::sorted`, `insert::count`, `insert::member`, `insert::length`,
   `insert::stable_class`, `insert::comparator_cong`, `insert::map`,
   `sort::sorted`, `sort::perm`, `sort::length`, `sort::member`,
   `sort::stable_class`, `sort::comparator_cong`, `sort::take_append`,
   `sort::map`, and `sort::sorted_fixed`. The public
   `list_sorted_head_bounded` carries its transitivity premise, the
   public `reverse_length` gives the length of a reversed list, and the
   public `concat_map_append` distributes `concat_map` over `list_append`.
   All other definitions in this package are package-local;
   `cat_derived_pub_export.rs` is the authoritative inventory, and
   publishing another name is a separate change to both.
3. **Source map.**

   | Task | Section |
   |---|---|
   | See the floor's first four combinators | [Definition](#2-definition) |
   | See how the layers build on each other | [Using it](#3-using-it) |
   | Structural laws, verified sort, projection classes, the string ops | [Laws  proofs](#4-laws--proofs) |
   | Package dependency, SCT sound zone, deliverability honesty | [Design notes](#5-design-notes) |

4. **Derivation path.** Every combinator, law, and string op is a
   `declare_def` (checked, upgraded opaque to transparent on `sct_check`
   success) or an ordinary `fn`; `OrdResult` is a checked `data` inductive
   (kernel-admitted by positivity), never a primitive or postulated
   declaration. No native interpreter primitive is added for any list
   combinator/law or string op (Approach A, Architect ruling
   `evt_4k1yqah3yvpds`) — deriving trivially structural folds keeps the
   audited primitive set small (subsume-don't-proliferate).
5. **`trusted_base()` delta.** **Zero beyond imported providers.** Every
   proof in this package is a genuine, kernel-checked term; no law field is
   postulated here. The roots-loaded provider closure already contains five
   opaque assumptions: `Ord Int`'s `refl`, `antisym`, `trans`, and `total`, and
   `StringBijection`'s `string_to_list_char_retraction`. The private
   `concat_map_append` proof uses structural induction and the checked
   `list_append::assoc`, `cong`, `sym`, and `trans` proofs, not these axioms.
   The generic sort's sortedness proof consumes an explicit totality premise;
   the stable-class proofs also consume transitivity. Neither adds an axiom
   nor invokes the inherited `Ord Int` assumptions.
6. **Proof families.** `map::id`, `map::fusion`, and `map::append` induct
   over `List`, lifting the tail proof under `Cons` with `cong`. `§4.1`/`§4.2`
   also use structural induction + `cong`/`trans` under the head constructor.
   Private `mem_filter` and `mem_filter_sound` split named predicate/comparator
   outcomes and use `cong` over this module's `filter` branch, with
   compatibility needed only for the first law. `list_append::count` combines
   list induction with `count_left_first` and the canonical `add` zero law;
   `list_append::length` combines list induction with the canonical `add`
   successor law; `length_drop`
   splits the bound and the list. The two conditional string count laws lift
   their view equalities with `cong` and compose the corresponding generic
   append/take/drop length laws; the view lemmas pass their explicit list
   round-trip premises through the transparent string definitions.
   `list_concat` folds nested lists with `list_append`; `list_all` builds an
   Ω-valued conjunction through `Core.Logic.And`. `concat_map_append` lifts
   the IH under `list_append` and uses `list_append::assoc` in reverse.
   The `nth` bounds proofs split the list before the index so lookup,
   length, and order reduce together. `§4.3`:
   generic `insert::count` preserves every count with any comparator and
   `sort::perm` composes the tail and insertion equalities. The generic
   `insert::sorted` and `sort::sorted` use only comparator totality; public
   insert/sort member, length and stable-class proofs supply the sorted-prefix
   selector with a reusable checked foundation. The `take` proofs induct on
   the bound and input, delegating length to `length_take_min` and commuting
   filtering with the selected prefix, and `take::prefix` inducts on both
   bounds and the input, refuting a longer outer bound from its premise.
   `take::saturated` inducts on the bound and list, refuting the Zero/Cons
   bound and lifting the Suc/Cons recursion under `cong`.
   Private decision-variable helpers rewrite applied comparator branches without
   relying on a proof-side match to refine the goal. The separate `List Bool`
   proofs case-split under `bool_leq`, closing by `Proved`/`Refl`/`cong`/
   `trans`/`sym`. `§4.4`: every law field closes by
   `Refl` (each concrete operation reduces definitionally once applied, no
   case-split needed).
7. **Consumers.** `Application.CommandLine.ArgParse`,
   `Capability.Filesystem.Path.Posix`, `Data.Binary.BytesPrimitiveContracts`,
   `Data.Collections.NonEmpty`, and `Tooling.Testing.Property` import the
   checked `map`; `Core.Classes.LawfulFunctors` uses `map` with its `id` and
   `fusion` laws in `Functor List`. `Core.Classes.EffectfulClasses` cites
   these and `map::append` through a qualified alias, while
   `Capability.Parsing.Parsing` uses `map::append` for byte-code lists.
   Derived's `map_length` and filter-membership laws use its structural
   operations locally. `Algorithm.Optimization.Argmin` imports `take`,
   `sort`, and `map` for stable least-k selection. It uses `sort::map` and
   `take::map` to move selection across a map under a composed cost.
   `Algorithm.FormalLanguages.Regex` imports `list_concat` and `list_all`
   for concatenation and repetition evidence.
   `Application.Configuration.Decoder` imports this module wholesale.
   `catalog/packages/Data/Collections/Map.ken` (the proved `Map`/`Set`
   BST) depends on its `list_append`.
   `crates/ken-elaborator/tests/cat1_lawful_functors_package.rs`,
   `ds3_sum_combinators_acceptance.rs`, `ds4_list_combinators_acceptance.rs`,
   `ds7_applicative_monad_acceptance.rs`, `ds8_traversable_acceptance.rs`,
   `either_catalog_package_acceptance.rs`, `es2_acceptance.rs`,
   `l3_strings_surface_acceptance.rs`, `map_build_acceptance.rs`, and
   `cat3_collections_package.rs` all load this package as a cross-file
   prerequisite for their own consuming packages; `crates/ken-cli/tests/rosetta.rs`
   concatenates it (after `Transport.ken.md`'s tangled source) ahead of
   several rosetta examples that reuse it per the DRY rule.
8. **Validation evidence.**
   `crates/ken-elaborator/tests/cat_derived_string_view_laws.rs` checks five
   private owner-local generic consumers and exact before/after trust
   identities; `cat_derived_pub_export.rs` checks public attached-law use.
   The paired reject fences refuse unconditional count equations and the
   non-definitional round-trip premise for both ASCII and the decomposed NFC
   pair, while the literal-admission example checks their canonical view.
   `crates/ken-elaborator/tests/cat_derived_filter_membership_law.rs` —
   pins both private checked contracts to this module's `filter`
   and distinguishes incompatible from compatible concrete equations.
   `crates/ken-elaborator/tests/cat_derived_sort_laws.rs` — pins four
   attached public raw contracts to Derived's own `insert`/`sort`, checks
   generic consumers and a total versus non-total comparator on one fixture.
   `crates/ken-elaborator/tests/cat3_collections_package.rs` — confirms the
   CAT-3 D1/D2/D3 surface elaborates with zero `trusted_base()` delta, that
   every law is proof-returning (not a bare `Prop` wrapper) and postulates
   nothing, and that `§4.4`'s classes stay capitalized (no stray lowercase
   `View`-style declaration reintroduced).
   `crates/ken-elaborator/tests/ds4_list_combinators_acceptance.rs` —
   confirms the DS-4 combinators register as real globals and the file
   postulates nothing.
   `crates/ken-elaborator/tests/l3_strings_surface_acceptance.rs` —
   confirms the 5 derived `String` ops reduce over the real round trip.
