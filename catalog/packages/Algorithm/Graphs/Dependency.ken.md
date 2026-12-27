# Finite graph reachability and dependency order

A directed graph keeps Boolean adjacency separate from finite evidence. The
result is either an order covering every vertex with all edges forward, or a
cycle built from actual edges and a return walk.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

An adjacency function alone does not certify finite search, and a sequence of
vertices alone does not witness a walk. Supply a `Finite` certificate when
asking for reachability or a dependency order. A walk carries a checked proof
for each traversed edge. An order contains distinct, complete vertices and a
checked forward direction for every edge; otherwise the result is a real
cycle. These guarantees do not require a canonical order or a shortest path.

## 2. Definition

The public declarations follow the contract's order: graph and path evidence,
walk composition, predicate reachability, order predicates and certificates,
then their generic laws. Constructor exports make proof-carrying witnesses
available to clients. The private DFA encoding, search, ranking,
deduplication, sorting and proofs are given below.

```ken
import Core.Logic.Conjunction (and_fst, and_snd)

import Data.Finite.Finite (Finite, MkFinite, elements, covers)

import Core.Logic.Transport (cong, sym, trans)

import Core.Classes.LawfulClasses
  (DecEq, bool_or, bool_and, leq_nat, bool_cases, bool_eq_from_iff, or_cases, or_left, or_right)

import Data.Collections.Derived (is_sorted)

import Data.Collections.Derived as DC

import Data.Collections.Derived
  (list_append, filter, list_elem, list_elem_head, list_elem_later, list_elem_transport)

import Core.Logic.Or (Or, Inl, Inr)

import Data.Collections.List (length)

import Data.Numeric.Nat.Order (lt_nat, leq_nat_weaken_right)

import Data.Sums.Combinators (is_some)

import Algorithm.FormalLanguages.Dfa (Dfa, MkDfa, run, run_append)

import Algorithm.FormalLanguages.Reachability
  (find_word, reachable, find_word_sound, find_word_complete)

pub data Graph (q : Type) : Type where {
  MkGraph : (q → q → Bool) → Graph q
}

export MkGraph

pub fn edge (q : Type) (g : Graph q) (s : q) (t : q) : Bool =
  match g {
    MkGraph step ↦ step s t
  }

pub data Walk (q : Type) (g : Graph q) (s : q) : q → Type where {
  WalkHere : Walk q g s s;
  WalkStep : (u : q) → (v : q) → Equal Bool (edge q g u v) True → Walk q g s u → Walk q g s v
}

export WalkHere, WalkStep

pub data Cycle (q : Type) (g : Graph q) : Type where {
  MkCycle :
    (s : q) → (next : q) → Equal Bool (edge q g s next) True → Walk q g next s → Cycle q g
}

export MkCycle

pub data ReachWitness (q : Type) (g : Graph q) (s : q) (target : q → Bool) : Type where {
  MkReach : (t : q) → Equal Bool (target t) True → Walk q g s t → ReachWitness q g s target
}

export MkReach

pub fn walk_append
      (q : Type)
      (g : Graph q)
      (s : q)
      (t : q)
      (u : q)
      (first : Walk q g s t)
      (second : Walk q g t u)
    : Walk q g s u =
  match second {
    WalkHere ↦ first;
    WalkStep prev end e prefix ↦
      WalkStep q g s prev end e (walk_append q g s t prev first prefix)
  }

pub theorem walk_append_here_left
      (q : Type) (g : Graph q) (s : q) (u : q) (walk : Walk q g s u)
    : Equal (Walk q g s u) (walk_append q g s s u (WalkHere q g s) walk) walk =
  match walk {
    WalkHere ↦ Proved;
    WalkStep prev end e prefix ↦
      cong
        (Walk q g s prev)
        (Walk q g s end)
        (walk_append q g s s prev (WalkHere q g s) prefix)
        prefix
        (λw. WalkStep q g s prev end e w)
        (walk_append_here_left q g s prev prefix)
  }

pub theorem walk_append_assoc
      (q : Type)
      (g : Graph q)
      (s : q)
      (t : q)
      (u : q)
      (v : q)
      (first : Walk q g s t)
      (second : Walk q g t u)
      (third : Walk q g u v)
    : Equal
        (Walk q g s v)
        (walk_append q g s u v (walk_append q g s t u first second) third)
        (walk_append q g s t v first (walk_append q g t u v second third)) =
  match third {
    WalkHere ↦ Refl;
    WalkStep prev end e prefix ↦
      cong
        (Walk q g s prev)
        (Walk q g s end)
        (walk_append q g s u prev (walk_append q g s t u first second) prefix)
        (walk_append q g s t prev first (walk_append q g t u prev second prefix))
        (λw. WalkStep q g s prev end e w)
        (walk_append_assoc q g s t u prev first second prefix)
  }

pub fn graph_reachable
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Bool =
  reachable q q fq fq (graph_dfa q g s) target s

pub fn graph_find_walk
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Option (ReachWitness q g s target) =
  find_walk_selected q fq g s target (graph_find_word q fq g s target) Refl

pub theorem graph_reachable_complete
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (t : q)
      (target : q → Bool)
      (walk : Walk q g s t)
    : Equal Bool (target t) True → Equal Bool (graph_reachable q fq g s target) True =
  walk_reachable q fq g s t target walk

pub theorem graph_find_walk_some
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq g s target) True
      → Equal Bool
        (is_some (ReachWitness q g s target) (graph_find_walk q fq g s target))
        True =
  λreachable_true.
    trans
      Bool
      (is_some (ReachWitness q g s target) (graph_find_walk q fq g s target))
      (graph_reachable q fq g s target)
      True
      (selected_is_some q fq g s target (graph_find_word q fq g s target) Refl)
      reachable_true

pub theorem graph_reachable_along_walk
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (t : q)
      (target : q → Bool)
      (walk : Walk q g s t)
    : Equal Bool (graph_reachable q fq g t target) True
      → Equal Bool (graph_reachable q fq g s target) True =
  λreach_t.
    let witness =
      require_some
        (ReachWitness q g t target)
        (graph_find_walk q fq g t target)
        (graph_find_walk_some q fq g t target reach_t)
    in
      match witness {
        MkReach u hit suffix ↦
          graph_reachable_complete q fq g s u target (walk_append q g s t u walk suffix) hit
      }

pub theorem graph_reachable_target_monotone
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (target : q → Bool)
      (wider : q → Bool)
      (included : (v : q) → Equal Bool (target v) True → Equal Bool (wider v) True)
    : Equal Bool (graph_reachable q fq g s target) True
      → Equal Bool (graph_reachable q fq g s wider) True =
  λreach.
    let witness =
      require_some
        (ReachWitness q g s target)
        (graph_find_walk q fq g s target)
        (graph_find_walk_some q fq g s target reach)
    in
      match witness {
        MkReach t hit walk ↦ graph_reachable_complete q fq g s t wider walk (included t hit)
      }

pub fn target_or (q : Type) (p : q → Bool) (r : q → Bool) (v : q) : Bool = bool_or (p v) (r v)

pub theorem graph_reachable_target_or
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (p : q → Bool) (r : q → Bool)
    : Equal Bool
        (graph_reachable q fq g s (target_or q p r))
        (bool_or (graph_reachable q fq g s p) (graph_reachable q fq g s r)) =
  bool_eq_from_iff
    (graph_reachable q fq g s (target_or q p r))
    (bool_or (graph_reachable q fq g s p) (graph_reachable q fq g s r))
    (λreach.
      let witness =
        require_some
          (ReachWitness q g s (target_or q p r))
          (graph_find_walk q fq g s (target_or q p r))
          (graph_find_walk_some q fq g s (target_or q p r) reach)
      in
        match witness {
          MkReach t hit walk ↦
            or_cases
              (p t)
              (r t)
              (Equal
                Bool
                (bool_or (graph_reachable q fq g s p) (graph_reachable q fq g s r))
                True)
              hit
              (λhit_p.
                or_left
                  (graph_reachable q fq g s p)
                  (graph_reachable q fq g s r)
                  (graph_reachable_complete q fq g s t p walk hit_p))
              (λhit_r.
                or_right
                  (graph_reachable q fq g s p)
                  (graph_reachable q fq g s r)
                  (graph_reachable_complete q fq g s t r walk hit_r))
        })
    (λeither.
      or_cases
        (graph_reachable q fq g s p)
        (graph_reachable q fq g s r)
        (Equal Bool (graph_reachable q fq g s (target_or q p r)) True)
        either
        (graph_reachable_target_monotone q fq g s p (target_or q p r) (λv. or_left (p v) (r v)))
        (graph_reachable_target_monotone
          q
          fq
          g
          s
          r
          (target_or q p r)
          (λv. or_right (p v) (r v))))

pub fn target_never (q : Type) (v : q) : Bool = False

pub theorem graph_reachable_target_never
      (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_never q)) False =
  bool_eq_from_iff
    (graph_reachable q fq g s (target_never q))
    False
    (λreach.
      let witness =
        require_some
          (ReachWitness q g s (target_never q))
          (graph_find_walk q fq g s (target_never q))
          (graph_find_walk_some q fq g s (target_never q) reach)
      in
        match witness {
          MkReach t hit walk ↦ hit
        })
    (λnever. absurd never)

pub fn target_always (q : Type) (v : q) : Bool = True

pub theorem graph_reachable_target_always
      (q : Type) (fq : Finite q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (target_always q)) True =
  graph_reachable_complete q fq g s s (target_always q) (WalkHere q g s) Proved

pub theorem graph_reachable_graph_monotone
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (s : q)
      (target : q → Bool)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q g u v)
        True
        → Equal
        Bool
        (edge q h u v)
        True)
    : Equal Bool (graph_reachable q fq g s target) True
      → Equal Bool (graph_reachable q fq h s target) True =
  λreach.
    let witness =
      require_some
        (ReachWitness q g s target)
        (graph_find_walk q fq g s target)
        (graph_find_walk_some q fq g s target reach)
    in
      match witness {
        MkReach t hit walk ↦
          graph_reachable_complete q fq h s t target (walk_lift q g h included s t walk) hit
      }

pub theorem graph_reachable_edge_equiv
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (s : q)
      (target : q → Bool)
      (same : (u : q) → (v : q) → Equal Bool (edge q g u v) (edge q h u v))
    : Equal Bool (graph_reachable q fq g s target) (graph_reachable q fq h s target) =
  bool_eq_from_iff
    (graph_reachable q fq g s target)
    (graph_reachable q fq h s target)
    (graph_reachable_graph_monotone
      q
      fq
      g
      h
      s
      target
      (λu.
        λv.
          λpresent.
            trans
              Bool
              (edge q h u v)
              (edge q g u v)
              True
              (sym Bool (edge q g u v) (edge q h u v) (same u v))
              present))
    (graph_reachable_graph_monotone
      q
      fq
      h
      g
      s
      target
      (λu. λv. λpresent. trans Bool (edge q g u v) (edge q h u v) True (same u v) present))

pub theorem graph_reachable_trans
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq g s (d.eq t)) True
      → Equal Bool (graph_reachable q fq g t target) True
      → Equal Bool (graph_reachable q fq g s target) True =
  λreach_st.
    λreach_t.
      let witness =
        require_some
          (ReachWitness q g s (d.eq t))
          (graph_find_walk q fq g s (d.eq t))
          (graph_find_walk_some q fq g s (d.eq t) reach_st)
      in
        match witness {
          MkReach u hit walk ↦
            graph_reachable_along_walk
              q
              fq
              g
              s
              t
              target
              (walk_transport_end q g s u t (sym q t u (d.sound t u hit)) walk)
              reach_t
        }

pub fn graph_reverse (q : Type) (g : Graph q) : Graph q = MkGraph q (λs. λt. edge q g t s)

pub theorem graph_reverse_edge
      (q : Type) (g : Graph q) (s : q) (t : q)
    : Equal Bool (edge q (graph_reverse q g) s t) (edge q g t s) =
  Refl

pub fn walk_reverse
      (q : Type) (g : Graph q) (s : q) (t : q) (walk : Walk q g s t)
    : Walk q (graph_reverse q g) t s =
  match walk {
    WalkHere ↦ WalkHere q (graph_reverse q g) s;
    WalkStep prev end e prefix ↦
      walk_prepend q (graph_reverse q g) end prev s e (walk_reverse q g s prev prefix)
  }

pub theorem graph_reachable_reverse
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (t : q)
      (target : q → Bool)
      (walk : Walk q g s t)
    : Equal Bool (target s) True
      → Equal Bool (graph_reachable q fq (graph_reverse q g) t target) True =
  graph_reachable_complete q fq (graph_reverse q g) t s target (walk_reverse q g s t walk)

pub theorem walk_reverse_append
      (q : Type)
      (g : Graph q)
      (s : q)
      (t : q)
      (u : q)
      (first : Walk q g s t)
      (second : Walk q g t u)
    : Equal
        (Walk q (graph_reverse q g) u s)
        (walk_reverse q g s u (walk_append q g s t u first second))
        (walk_append
          q
          (graph_reverse q g)
          u
          t
          s
          (walk_reverse q g t u second)
          (walk_reverse q g s t first)) =
  match second {
    WalkHere ↦
      sym
        (Walk q (graph_reverse q g) t s)
        (walk_append
          q
          (graph_reverse q g)
          t
          t
          s
          (WalkHere q (graph_reverse q g) t)
          (walk_reverse q g s t first))
        (walk_reverse q g s t first)
        (walk_append_here_left q (graph_reverse q g) t s (walk_reverse q g s t first));
    WalkStep prev end e prefix ↦
      trans
        (Walk q (graph_reverse q g) end s)
        (walk_prepend
          q
          (graph_reverse q g)
          end
          prev
          s
          e
          (walk_reverse q g s prev (walk_append q g s t prev first prefix)))
        (walk_prepend
          q
          (graph_reverse q g)
          end
          prev
          s
          e
          (walk_append
            q
            (graph_reverse q g)
            prev
            t
            s
            (walk_reverse q g t prev prefix)
            (walk_reverse q g s t first)))
        (walk_append
          q
          (graph_reverse q g)
          end
          t
          s
          (walk_prepend q (graph_reverse q g) end prev t e (walk_reverse q g t prev prefix))
          (walk_reverse q g s t first))
        (cong
          (Walk q (graph_reverse q g) prev s)
          (Walk q (graph_reverse q g) end s)
          (walk_reverse q g s prev (walk_append q g s t prev first prefix))
          (walk_append
            q
            (graph_reverse q g)
            prev
            t
            s
            (walk_reverse q g t prev prefix)
            (walk_reverse q g s t first))
          (λw. walk_prepend q (graph_reverse q g) end prev s e w)
          (walk_reverse_append q g s t prev first prefix))
        (walk_prepend_append
          q
          (graph_reverse q g)
          end
          prev
          t
          s
          e
          (walk_reverse q g t prev prefix)
          (walk_reverse q g s t first))
  }

pub theorem graph_reverse_involutive
      (q : Type) (g : Graph q)
    : Equal (Graph q) (graph_reverse q (graph_reverse q g)) g =
  match g {
    MkGraph step ↦ graph_reverse_involutive_at q step
  }

pub theorem walk_reverse_involutive
      (q : Type) (step : q → q → Bool) (s : q) (t : q) (walk : Walk q (MkGraph q step) s t)
    : Equal
        (Walk q (MkGraph q step) s t)
        (walk_reverse
          q
          (graph_reverse q (MkGraph q step))
          t
          s
          (walk_reverse q (MkGraph q step) s t walk))
        walk =
  match walk {
    WalkHere ↦ walk_reverse_involutive_here q step s;
    WalkStep prev end e prefix ↦
      trans
        (Walk q (MkGraph q step) s end)
        (walk_reverse
          q
          (graph_reverse q (MkGraph q step))
          end
          s
          (walk_reverse
            q
            (MkGraph q step)
            s
            end
            (WalkStep q (MkGraph q step) s prev end e prefix)))
        (WalkStep
          q
          (MkGraph q step)
          s
          prev
          end
          e
          (walk_reverse
            q
            (graph_reverse q (MkGraph q step))
            prev
            s
            (walk_reverse q (MkGraph q step) s prev prefix)))
        (WalkStep q (MkGraph q step) s prev end e prefix)
        (walk_reverse_prepend
          q
          (graph_reverse q (MkGraph q step))
          end
          prev
          s
          e
          (walk_reverse q (MkGraph q step) s prev prefix))
        (cong
          (Walk q (MkGraph q step) s prev)
          (Walk q (MkGraph q step) s end)
          (walk_reverse
            q
            (graph_reverse q (MkGraph q step))
            prev
            s
            (walk_reverse q (MkGraph q step) s prev prefix))
          prefix
          (λw. WalkStep q (MkGraph q step) s prev end e w)
          (walk_reverse_involutive q step s prev prefix))
  }

pub theorem graph_reachable_reverse_swap
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool
        (graph_reachable q fq g s (d.eq t))
        (graph_reachable q fq (graph_reverse q g) t (d.eq s)) =
  bool_eq_from_iff
    (graph_reachable q fq g s (d.eq t))
    (graph_reachable q fq (graph_reverse q g) t (d.eq s))
    (graph_reachable_reverse_swap_true q fq d g s t)
    (λback.
      trans
        Bool
        (graph_reachable q fq g s (d.eq t))
        (graph_reachable q fq (graph_reverse q (graph_reverse q g)) s (d.eq t))
        True
        (cong
          (Graph q)
          Bool
          g
          (graph_reverse q (graph_reverse q g))
          (λh. graph_reachable q fq h s (d.eq t))
          (sym
            (Graph q)
            (graph_reverse q (graph_reverse q g))
            g
            (graph_reverse_involutive q g)))
        (graph_reachable_reverse_swap_true q fq d (graph_reverse q g) t s back))

pub fn graph_union (q : Type) (g : Graph q) (h : Graph q) : Graph q =
  MkGraph q (λs. λt. bool_or (edge q g s t) (edge q h s t))

pub theorem graph_union_edge
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q (graph_union q g h) s t) (bool_or (edge q g s t) (edge q h s t)) =
  Refl

pub theorem graph_union_edge_left
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q g s t) True → Equal Bool (edge q (graph_union q g h) s t) True =
  or_left (edge q g s t) (edge q h s t)

pub theorem graph_union_edge_right
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q h s t) True → Equal Bool (edge q (graph_union q g h) s t) True =
  or_right (edge q g s t) (edge q h s t)

pub fn graph_union_edge_cases
      (q : Type) (g : Graph q) (h : Graph q) (s : q) (t : q)
    : Equal Bool (edge q (graph_union q g h) s t) True
      → Or (Equal Bool (edge q g s t) True) (Equal Bool (edge q h s t) True) =
  bool_or_true_cases (edge q g s t) (edge q h s t)

pub theorem graph_union_reachable_left
      (q : Type) (fq : Finite q) (g : Graph q) (h : Graph q) (s : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq g s target) True
      → Equal Bool (graph_reachable q fq (graph_union q g h) s target) True =
  graph_reachable_graph_monotone
    q
    fq
    g
    (graph_union q g h)
    s
    target
    (graph_union_edge_left q g h)

pub theorem graph_union_reachable_right
      (q : Type) (fq : Finite q) (g : Graph q) (h : Graph q) (s : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq h s target) True
      → Equal Bool (graph_reachable q fq (graph_union q g h) s target) True =
  graph_reachable_graph_monotone
    q
    fq
    h
    (graph_union q g h)
    s
    target
    (graph_union_edge_right q g h)

pub theorem graph_union_reachable_comm
      (q : Type) (fq : Finite q) (g : Graph q) (h : Graph q) (s : q) (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q g h) s target)
        (graph_reachable q fq (graph_union q h g) s target) =
  bool_eq_from_iff
    (graph_reachable q fq (graph_union q g h) s target)
    (graph_reachable q fq (graph_union q h g) s target)
    (graph_reachable_graph_monotone
      q
      fq
      (graph_union q g h)
      (graph_union q h g)
      s
      target
      (graph_union_edge_swap q g h))
    (graph_reachable_graph_monotone
      q
      fq
      (graph_union q h g)
      (graph_union q g h)
      s
      target
      (graph_union_edge_swap q h g))

pub theorem graph_union_reachable_assoc
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (k : Graph q)
      (s : q)
      (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q (graph_union q g h) k) s target)
        (graph_reachable q fq (graph_union q g (graph_union q h k)) s target) =
  bool_eq_from_iff
    (graph_reachable q fq (graph_union q (graph_union q g h) k) s target)
    (graph_reachable q fq (graph_union q g (graph_union q h k)) s target)
    (graph_reachable_graph_monotone
      q
      fq
      (graph_union q (graph_union q g h) k)
      (graph_union q g (graph_union q h k))
      s
      target
      (graph_union_edge_regroup_right q g h k))
    (graph_reachable_graph_monotone
      q
      fq
      (graph_union q g (graph_union q h k))
      (graph_union q (graph_union q g h) k)
      s
      target
      (graph_union_edge_regroup_left q g h k))

pub theorem graph_union_reachable_absorb
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (h : Graph q)
      (s : q)
      (target : q → Bool)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q h u v)
        True
        → Equal
        Bool
        (edge q g u v)
        True)
    : Equal Bool
        (graph_reachable q fq (graph_union q g h) s target)
        (graph_reachable q fq g s target) =
  bool_eq_from_iff
    (graph_reachable q fq (graph_union q g h) s target)
    (graph_reachable q fq g s target)
    (graph_reachable_graph_monotone
      q
      fq
      (graph_union q g h)
      g
      s
      target
      (graph_union_edge_absorb q g h included))
    (graph_union_reachable_left q fq g h s target)

pub theorem graph_union_reachable_idem
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q g g) s target)
        (graph_reachable q fq g s target) =
  graph_union_reachable_absorb q fq g g s target (λu. λv. λpresent. present)

pub const graph_edgeless (q : Type) : Graph q = MkGraph q (λs. λt. False)

pub theorem graph_reachable_edgeless
      (q : Type) (fq : Finite q) (s : q) (target : q → Bool)
    : Equal Bool (graph_reachable q fq (graph_edgeless q) s target) (target s) =
  bool_eq_from_iff
    (graph_reachable q fq (graph_edgeless q) s target)
    (target s)
    (λreach.
      let witness =
        require_some
          (ReachWitness q (graph_edgeless q) s target)
          (graph_find_walk q fq (graph_edgeless q) s target)
          (graph_find_walk_some q fq (graph_edgeless q) s target reach)
      in
        match witness {
          MkReach t hit walk ↦ edgeless_walk_start q s t target walk hit
        })
    (λhit.
      graph_reachable_complete
        q
        fq
        (graph_edgeless q)
        s
        s
        target
        (WalkHere q (graph_edgeless q) s)
        hit)

pub theorem graph_union_reachable_edgeless
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Equal Bool
        (graph_reachable q fq (graph_union q g (graph_edgeless q)) s target)
        (graph_reachable q fq g s target) =
  graph_union_reachable_absorb q fq g (graph_edgeless q) s target (λu. λv. λnone. absurd none)

pub theorem graph_union_reachable_reverse_swap
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) s (d.eq t))
        (graph_reachable q fq (graph_union q g (graph_reverse q g)) t (d.eq s)) =
  trans
    Bool
    (graph_reachable q fq (graph_union q g (graph_reverse q g)) s (d.eq t))
    (graph_reachable q fq (graph_union q (graph_reverse q g) g) t (d.eq s))
    (graph_reachable q fq (graph_union q g (graph_reverse q g)) t (d.eq s))
    (trans
      Bool
      (graph_reachable q fq (graph_union q g (graph_reverse q g)) s (d.eq t))
      (graph_reachable q fq (graph_reverse q (graph_union q g (graph_reverse q g))) t (d.eq s))
      (graph_reachable q fq (graph_union q (graph_reverse q g) g) t (d.eq s))
      (graph_reachable_reverse_swap q fq d (graph_union q g (graph_reverse q g)) s t)
      (graph_reachable_edge_equiv
        q
        fq
        (graph_reverse q (graph_union q g (graph_reverse q g)))
        (graph_union q (graph_reverse q g) g)
        t
        (d.eq s)
        (λa. λb. Refl)))
    (graph_union_reachable_comm q fq (graph_reverse q g) g t (d.eq s))

pub fn contains (q : Type) (d : DecEq q) (x : q) (xs : List q) : Bool =
  match xs {
    Nil ↦ False;
    Cons y ys ↦ bool_or (d.eq x y) (contains q d x ys)
  }

pub fn before (q : Type) (d : DecEq q) (x : q) (y : q) (xs : List q) : Bool =
  match xs {
    Nil ↦ False;
    Cons head tail ↦
      match d.eq x head {
        True ↦
          match d.eq y head {
            True ↦ False;
            False ↦ contains q d y tail
          };
        False ↦
          match d.eq y head {
            True ↦ False;
            False ↦ before q d x y tail
          }
      }
  }

pub fn no_duplicates (q : Type) (d : DecEq q) (xs : List q) : Bool =
  match xs {
    Nil ↦ True;
    Cons x rest ↦
      match contains q d x rest {
        True ↦ False;
        False ↦ no_duplicates q d rest
      }
  }

pub fn all_vertices (q : Type) (d : DecEq q) (xs : List q) : Omega =
  (x : q) → Equal Bool (contains q d x xs) True

pub fn all_edges_forward (q : Type) (d : DecEq q) (g : Graph q) (xs : List q) : Omega =
  (x : q) → (y : q) → Equal Bool (edge q g x y) True → Equal Bool (before q d x y xs) True

pub data TopoOrder (q : Type) (d : DecEq q) (g : Graph q) : Type where {
  MkTopoOrder :
    (xs : List q)
    → Equal Bool (no_duplicates q d xs) True
    → all_vertices q d xs
    → all_edges_forward q d g xs
    → TopoOrder q d g
}

export MkTopoOrder

pub fn ordered_vertices
      (q : Type) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : List q =
  match order {
    MkTopoOrder xs unique complete forward ↦ xs
  }

pub theorem ordered_complete
      (q : Type) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : all_vertices q d (ordered_vertices q d g order) =
  match order {
    MkTopoOrder xs unique complete forward ↦ complete
  }

pub theorem ordered_unique
      (q : Type) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : Equal Bool (no_duplicates q d (ordered_vertices q d g order)) True =
  match order {
    MkTopoOrder xs unique complete forward ↦ unique
  }

pub theorem ordered_forward
      (q : Type) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : all_edges_forward q d g (ordered_vertices q d g order) =
  match order {
    MkTopoOrder xs unique complete forward ↦ forward
  }

pub fn topo_order_edge_antitone
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (h : Graph q)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q h u v)
        True
        → Equal
        Bool
        (edge q g u v)
        True)
    : TopoOrder q d g → TopoOrder q d h =
  λorder.
    MkTopoOrder
      q
      d
      h
      (ordered_vertices q d g order)
      (ordered_unique q d g order)
      (ordered_complete q d g order)
      (λx. λy. λhxy. ordered_forward q d g order x y (included x y hxy))

pub fn topo_order_reverse
      (q : Type) (d : DecEq q) (g : Graph q)
    : TopoOrder q d g → TopoOrder q d (graph_reverse q g) =
  λorder.
    MkTopoOrder
      q
      d
      (graph_reverse q g)
      (DC.reverse q (ordered_vertices q d g order))
      (nodup_perm
        q
        d
        (ordered_vertices q d g order)
        (DC.reverse q (ordered_vertices q d g order))
        (DC.reverse::perm q d.eq (ordered_vertices q d g order))
        (ordered_unique q d g order))
      (λx.
        trans
          Bool
          (contains q d x (DC.reverse q (ordered_vertices q d g order)))
          (contains q d x (ordered_vertices q d g order))
          True
          (sym
            Bool
            (contains q d x (ordered_vertices q d g order))
            (contains q d x (DC.reverse q (ordered_vertices q d g order)))
            (contains_reverse q d x (ordered_vertices q d g order)))
          (ordered_complete q d g order x))
      (λx.
        λy.
          λhxy.
            before_reverse_flip
              q
              d
              x
              y
              (ordered_vertices q d g order)
              (ordered_unique q d g order)
              (ordered_forward q d g order y x hxy))

pub theorem topo_order_reverse_vertices
      (q : Type) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : Equal
        (List q)
        (ordered_vertices q d (graph_reverse q g) (topo_order_reverse q d g order))
        (DC.reverse q (ordered_vertices q d g order)) =
  Refl

pub fn topo_order_union
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (h : Graph q)
      (order : TopoOrder q d g)
      (forward_h : all_edges_forward q d h (ordered_vertices q d g order))
    : TopoOrder q d (graph_union q g h) =
  MkTopoOrder
    q
    d
    (graph_union q g h)
    (ordered_vertices q d g order)
    (ordered_unique q d g order)
    (ordered_complete q d g order)
    (λx.
      λy.
        λpresent.
          match graph_union_edge_cases q g h x y present {
            Inl from_g ↦ ordered_forward q d g order x y from_g;
            Inr from_h ↦ forward_h x y from_h
          })

pub theorem topo_order_union_vertices
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (h : Graph q)
      (order : TopoOrder q d g)
      (forward_h : all_edges_forward q d h (ordered_vertices q d g order))
    : Equal
        (List q)
        (ordered_vertices q d (graph_union q g h) (topo_order_union q d g h order forward_h))
        (ordered_vertices q d g order) =
  Refl

pub theorem before_irreflexive
      (q : Type) (d : DecEq q) (x : q) (xs : List q)
    : Equal Bool (before q d x x xs) False =
  match xs {
    Nil ↦ Proved;
    Cons head tail ↦
      irreflexive_step q d x head tail (d.eq x head) (before_irreflexive q d x tail)
  }

pub theorem before_transitive
      (q : Type) (d : DecEq q) (x : q) (y : q) (z : q) (xs : List q)
    : Equal Bool (before q d x y xs) True
      → Equal Bool (before q d y z xs) True
      → Equal Bool (before q d x z xs) True =
  match xs {
    Nil ↦ λxy. λyz. absurd xy;
    Cons head tail ↦
      transitive_step
        q
        d
        x
        y
        z
        head
        tail
        (d.eq x head)
        (d.eq y head)
        (d.eq z head)
        (before_transitive q d x y z tail)
  }

pub theorem cycle_refutes_order
      (q : Type) (d : DecEq q) (g : Graph q)
    : TopoOrder q d g → Cycle q g → Bottom =
  λorder.
    λcycle.
      match order {
        MkTopoOrder xs unique cover forward ↦
          match cycle {
            MkCycle s next first back ↦
              absurd
                (trans
                  Bool
                  False
                  (before q d s s xs)
                  True
                  (sym Bool (before q d s s xs) False (before_irreflexive q d s xs))
                  (walk_before q d g xs forward s next s back (forward s next first)))
          }
      }

pub theorem ordered_walk_forward
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (order : TopoOrder q d g)
      (s : q)
      (next : q)
      (t : q)
      (first : Equal Bool (edge q g s next) True)
      (rest : Walk q g next t)
    : Equal Bool (before q d s t (ordered_vertices q d g order)) True =
  walk_before
    q
    d
    g
    (ordered_vertices q d g order)
    (ordered_forward q d g order)
    s
    next
    t
    rest
    (ordered_forward q d g order s next first)

pub theorem graph_reachable_antisymmetric
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (order : TopoOrder q d g)
      (s : q)
      (t : q)
    : Equal Bool (graph_reachable q fq g s (d.eq t)) True
      → Equal Bool (graph_reachable q fq g t (d.eq s)) True
      → Equal q s t =
  λreach_st.
    λreach_ts.
      let
        forth_witness =
          require_some
            (ReachWitness q g s (d.eq t))
            (graph_find_walk q fq g s (d.eq t))
            (graph_find_walk_some q fq g s (d.eq t) reach_st);
        back_witness =
          require_some
            (ReachWitness q g t (d.eq s))
            (graph_find_walk q fq g t (d.eq s))
            (graph_find_walk_some q fq g t (d.eq s) reach_ts)
      in
        match forth_witness {
          MkReach u hit_u forth ↦
            match back_witness {
              MkReach w hit_w back ↦
                walks_antisymmetric
                  q
                  d
                  g
                  order
                  s
                  t
                  (walk_transport_end q g s u t (sym q t u (d.sound t u hit_u)) forth)
                  (walk_transport_end q g t w s (sym q s w (d.sound s w hit_w)) back)
            }
        }

pub data OrderOrCycle (q : Type) (d : DecEq q) (g : Graph q) : Type where {
  HasOrder : TopoOrder q d g → OrderOrCycle q d g;
  HasCycle : Cycle q g → OrderOrCycle q d g
}

export HasOrder, HasCycle

pub fn dependency_order_or_cycle
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q)
    : OrderOrCycle q d g =
  match graph_cycle_decision q fq d g {
    Cycled cycle ↦ HasCycle q d g cycle;
    NoCycle no_cycles ↦
      HasOrder
        q
        d
        g
        (MkTopoOrder
          q
          d
          g
          (ordered_list q fq d g)
          (ordered_list_unique q fq d g)
          (ordered_list_covers q fq d g)
          (ordered_list_forward q fq d g no_cycles))
  }

pub fn order_found (q : Type) (d : DecEq q) (g : Graph q) (answer : OrderOrCycle q d g) : Bool =
  match answer {
    HasOrder order ↦ True;
    HasCycle cycle ↦ False
  }

pub theorem dependency_finds_order
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (order : TopoOrder q d g)
    : Equal Bool (order_found q d g (dependency_order_or_cycle q fq d g)) True =
  match dependency_order_or_cycle q fq d g {
    HasOrder found ↦ Proved;
    HasCycle cycle ↦ absurd (cycle_refutes_order q d g order cycle)
  }

pub theorem dependency_finds_cycle
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (cycle : Cycle q g)
    : Equal Bool (order_found q d g (dependency_order_or_cycle q fq d g)) False =
  match dependency_order_or_cycle q fq d g {
    HasOrder order ↦ absurd (cycle_refutes_order q d g order cycle);
    HasCycle found ↦ Proved
  }

pub theorem dependency_finds_order_edgeless
      (q : Type) (fq : Finite q) (d : DecEq q)
    : Equal Bool
        (order_found
          q
          d
          (graph_edgeless q)
          (dependency_order_or_cycle q fq d (graph_edgeless q)))
        True =
  match dependency_order_or_cycle q fq d (graph_edgeless q) {
    HasOrder found ↦ Proved;
    HasCycle cycle ↦
      match cycle {
        MkCycle s next first rest ↦ absurd first
      }
  }

pub theorem contains_sound
      (q : Type) (d : DecEq q) (x : q) (xs : List q)
    : Equal Bool (contains q d x xs) True → list_elem q x xs =
  match xs {
    Nil ↦ λh. absurd h;
    Cons y rest ↦
      λh.
        or_cases
          (d.eq x y)
          (contains q d x rest)
          (list_elem q x (Cons q y rest))
          h
          (λhere.
            list_elem_transport
              q
              y
              x
              (sym q x y (d.sound x y here))
              (Cons q y rest)
              (list_elem_head q y rest))
          (λlater. list_elem_later q x y rest (contains_sound q d x rest later))
  }

pub theorem contains_complete
      (q : Type) (d : DecEq q) (x : q) (xs : List q)
    : list_elem q x xs → Equal Bool (contains q d x xs) True =
  match xs {
    Nil ↦ λh. absurd h;
    Cons y rest ↦
      λh.
        elim_trunc
          (Equal Bool (contains q d x (Cons q y rest)) True)
          (λcase.
            match case {
              Inl same ↦ or_left (d.eq x y) (contains q d x rest) (d.complete x y same);
              Inr later ↦
                or_right (d.eq x y) (contains q d x rest) (contains_complete q d x rest later)
            })
          h
  }

pub fn graph_from_successors (q : Type) (d : DecEq q) (successors : q → List q) : Graph q =
  MkGraph q (λs. λt. contains q d t (successors s))

pub theorem graph_from_successors_sound
      (q : Type) (d : DecEq q) (successors : q → List q) (s : q) (t : q)
    : Equal Bool (edge q (graph_from_successors q d successors) s t) True
      → list_elem q t (successors s) =
  contains_sound q d t (successors s)

pub theorem graph_from_successors_complete
      (q : Type) (d : DecEq q) (successors : q → List q) (s : q) (t : q)
    : list_elem q t (successors s)
      → Equal Bool (edge q (graph_from_successors q d successors) s t) True =
  contains_complete q d t (successors s)

pub fn successors_append (q : Type) (f : q → List q) (g : q → List q) (v : q) : List q =
  list_append q (f v) (g v)

pub theorem graph_from_successors_append
      (q : Type) (d : DecEq q) (f : q → List q) (g : q → List q) (s : q) (t : q)
    : Equal Bool
        (edge q (graph_from_successors q d (successors_append q f g)) s t)
        (edge
          q
          (graph_union q (graph_from_successors q d f) (graph_from_successors q d g))
          s
          t) =
  contains_append q d t (f s) (g s)
```

## 3. Using it

A finite certificate need not have unique entries. For Boolean vertices,
`bool_finite` lists both values, and the checked Boolean equality dictionary
compares them. An edge from `True` to `False` makes the latter reachable from
the former, without making the reverse direction reachable. An order or a
cycle is chosen by the checked dependency operation, never by reading an
unchecked list as a path. `graph_edgeless q` keeps the vertices of `q` but
has no edges. Predicate reachability on it tests only the start vertex,
which is reachable by an empty walk.

```ken example
import Data.Finite.Finite (bool_finite)

import Core.Classes.LawfulClasses (DecEq_instance_Bool, bool_not)

const forward : Graph Bool =
  MkGraph
    Bool
    (λu.
      λv.
        match u {
          True ↦
            match v {
              True ↦ False;
              False ↦ True
            };
          False ↦ False
        })

const forward_result : OrderOrCycle Bool DecEq_instance_Bool forward =
  dependency_order_or_cycle Bool bool_finite DecEq_instance_Bool forward

const reaches_false : Bool = graph_reachable Bool bool_finite forward True (λv. bool_not v)
```

## 4. Laws & proofs

The order and cycle laws match on `dependency_order_or_cycle` and refute the
impossible arm with `cycle_refutes_order`, so they hold whatever the search
order. `dependency_finds_order_edgeless` needs no supplied order: on the
edgeless graph a cycle's first edge is `False`, which refutes the cycle arm.

`topo_order_reverse` rebuilds an order on the reversed graph using the
reversed vertex list. `DC.reverse::perm` carries distinctness and coverage
through the private `nodup_perm` and `contains_perm` proofs. For each
reversed edge, the original order gives the opposite `before` relation.
The private `before_reverse_flip` uses distinctness to reverse that relation:
when the original first endpoint is the head, it is absent from the tail
and moves to the end; when both endpoints are in the tail, the reversed
relation survives appending the head. `topo_order_reverse_vertices` exposes
the exact list by conversion, even for an open order.

`topo_order_union` keeps the left graph's ordered list when every edge of
the right graph goes forward in that same list. The uniqueness and
completeness proofs are reused. A union edge is handled by the left order
or by the supplied right-edge proof, according to `graph_union_edge_cases`.
`topo_order_union_vertices` reads off the unchanged list. With two orders
whose lists are equal, a client can transport the right-edge proof along
that equality and use the same transfer.

Reachability uses the existing finite-state decision with state and alphabet
both `q`. A candidate letter advances only on a checked edge; letters for
absent edges stutter. The private word-to-walk conversion discards those
stutters, so public `ReachWitness` always carries a real walk, and the
completeness proof turns any real walk back into a witness word. This is one
reachability fixed point, not another graph-specific search. Graph
monotonicity re-types the witness walk edge by edge: the private `walk_lift`
replaces each step's checked edge proof with the inclusion premise's proof for
the larger graph, and completeness then decides along the lifted walk.
`graph_reachable_edge_equiv` applies graph monotonicity in both directions.
Each inclusion transports the proof that an edge is `True` along the
pointwise edge equation, using `sym` when the equation points the other way.
`bool_eq_from_iff` then closes the Boolean equality. Because `Graph` has no
η, the law equates the reachability results, not the graphs themselves.

`graph_reachable_target_or` splits a search for `target_or q p r` into
one search per target. `graph_find_walk_some` and private `require_some`
recover the walk and its hit. `or_cases` splits that hit, and
`graph_reachable_complete` reuses the same walk for whichever target holds
at its end. `or_left` or `or_right` then gives the disjunction. Conversely,
`or_cases` selects a successful search, and `graph_reachable_target_monotone`
widens its target to `target_or q p r`. `bool_eq_from_iff` joins the two
directions. The named `target_or` lets the law state its target without a
lambda in the type; an equivalent client predicate works by conversion.

`graph_reachable_target_never` extracts a witness from any positive search.
Its hit gives `False = True` by conversion. In the reverse direction,
`absurd` eliminates the impossible premise. `bool_eq_from_iff` joins the two
directions. `graph_reachable_target_always`
applies `graph_reachable_complete` to the empty walk at the start vertex,
where `target_always` holds. Named targets keep both law types expressible
without a lambda; an equivalent client predicate works by conversion.

Transitivity extracts the first leg's witness with the private `require_some`,
turns its hit into `Equal q t u` by `d.sound` and `sym`, moves the walk's end
to `t` with the private `walk_transport_end`, and carries the second leg back
along that walk by `graph_reachable_along_walk`.
Reversal flips adjacency without a second graph representation. Induction on a
walk prepends each reversed edge to the reversed prefix; the existing private
`walk_prepend` retains the checked edge proof. Completeness turns that reversed
walk and a hit at its original start into reachability from its original end.
Reversal of an appended walk reverses the order of its parts. The checked
`walk_reverse_append` law inducts on the written second walk: the base case
uses symmetry of left `WalkHere` identity in the reversed graph, while the
step case lifts the induction hypothesis under private `walk_prepend` and
commutes that prepend across the appended walks with the private
`walk_prepend_append` lemma. The edge proof converts to the reversed edge by
the graph's definitional flip; neither a new edge premise nor finite evidence
is needed. Reversing a graph twice returns its original edge function. The
public graph law matches its representation before applying the private
`graph_reverse_involutive_at` lemma, since an open graph does not reduce to its
constructor. The walk law fixes a `MkGraph` representation and inducts on the
walk: `WalkHere` closes through `walk_reverse_involutive_here`, and each step
uses `walk_reverse_prepend` to expose the original last edge before lifting
the prefix induction hypothesis under `WalkStep`.
`graph_reachable_reverse_swap` lifts walk-taking reversal to both endpoint
decisions: private `graph_reachable_reverse_swap_true` extracts the witness
as transitivity does, moves its end to the decided target, and applies
`graph_reachable_reverse` with `d.complete s s Refl`. The converse applies
that helper to `graph_reverse q g`, carries the result back along
`graph_reverse_involutive` by `cong`, and closes with `bool_eq_from_iff`.

The union's edge equation reduces to `bool_or` at the two input edges.
Left and right inclusion reuse `or_left` and `or_right` at those edge terms.
The private Boolean case split constructs an untruncated `Or` for
`graph_union_edge_cases`: `Or` is Type-sorted, while `or_cases` eliminates
only into Omega. Both reachability laws reuse graph monotonicity with the
corresponding inclusion law as its edge-inclusion premise. Commutation applies
graph monotonicity in both directions, using the private
`graph_union_edge_swap` as each edge-inclusion premise; LawfulClasses'
public `bool_eq_from_iff` closes the resulting Boolean equality.
`graph_union_reachable_assoc` follows the same left/right inclusion route:
private `graph_union_edge_regroup_right` and `graph_union_edge_regroup_left`
each split the outer and then the inner union with `graph_union_edge_cases`,
rebuilding the edge with the left and right inclusion laws.
`graph_union_reachable_absorb` joins left inclusion with graph monotonicity
from the union back to `g`: the private `graph_union_edge_absorb` splits a
union edge with `graph_union_edge_cases`, keeps a `g` edge as it is, and sends
an `h` edge through the edge-inclusion premise. `graph_union_reachable_idem`
is that law at `h := g`, with the identity inclusion.

`graph_reachable_edgeless` extracts a witness with the private `require_some`.
The private `edgeless_walk_start` eliminates each `WalkStep` directly with
`absurd`: its edge proof reduces to `Equal Bool False True`. No induction
is needed. In the `WalkHere` case, the matched walk refines the endpoint
in the hit implication to the start. Completeness at `WalkHere` gives the
converse, and `bool_eq_from_iff` joins the two directions. The named
`graph_edgeless` constant lets the law type refer to the graph without a
lambda in the type; a client graph with the same body works by conversion.
Since every edge query on `graph_edgeless` reduces to `False`, it is the
least graph under edge inclusion and needs no separate public edge law.

`graph_union_reachable_edgeless` puts the edgeless graph on the right of the
union. It applies `graph_union_reachable_absorb`: the inclusion premise would
need an edgeless edge to be `True`, so `absurd` discharges it. On the left,
`bool_or False (edge q g u v)` reduces to `edge q g u v`, and reachability
reads the graph only through `edge`. That orientation holds by conversion
and needs no exported law. On the right, `bool_or (edge q g u v) False`
cannot reduce for an open graph.

`graph_union_reachable_reverse_swap` gives the undirected view: once a graph
is joined with its reverse, swapping the two vertices preserves the
reachability decision. The proof first swaps endpoints into the reversed
union. Its edges agree by `Refl` with the union that puts the reverse first:
both test the reverse edge before the original edge. Putting the original
first changes the order of the Boolean operands, so the last step uses
`graph_union_reachable_comm`, not conversion.

For successor lists, `contains` over `list_append` is the `bool_or` of
membership in the two inputs. Private `contains_append` inducts on the first
list; its Cons step carries the induction hypothesis by `cong` and uses
private `bool_or_regroup` to reassociate the results. The public
`graph_from_successors_append` law applies this equation to the two lists at
the source vertex, identifying the appended graph's edge with the union's.

For dependency order, a finite pair scan either constructs a cycle from an
edge and a return walk or returns a checked no-cycle condition for *all*
vertices using `Finite.covers`. An edge strictly increases the count of
ancestors in the supplied finite enumeration, even when that enumeration
repeats vertices. Deduplication produces a unique list, and the imported
`Derived.sort` permutation law preserves its coverage and uniqueness. Its
sorted law combines with strict rank growth to prove that every edge points
forward. The two membership laws connect `contains` to `Derived.list_elem`
using `DecEq.sound` and `DecEq.complete`. Irreflexivity and transitivity
of `before` use only repeated calls to the same `d.eq` and need no
uniqueness or coverage premise. The first edge of a `Cycle` and its
return `Walk` would force an order to place its start before itself;
only the `all_edges_forward` field is needed to derive the contradiction.
`walk_append` recurses on the second walk, preserving the first walk and
appending the second walk's final checked edge. Induction on that walk proves
left `WalkHere` identity: the base reduces, and congruence carries the prefix
hypothesis through the final `WalkStep`. Induction on the third walk likewise
proves associativity, preserving every edge; right `WalkHere` identity remains
a reduction, with no additional public theorem. An order's forward-edge
field places a walk's first edge ahead; the existing `walk_before` lemma
transports that ordering through the rest of the walk. The Boolean step
proofs reuse the private `before_step` scan helper.

```ken
fn graph_step_from (q : Type) (s : q) (x : q) (b : Bool) : q =
  match b {
    True ↦ x;
    False ↦ s
  }

fn graph_dfa (q : Type) (g : Graph q) (s : q) : Dfa q q =
  MkDfa q q (λv. λnext. graph_step_from q v next (edge q g v next)) s (λv. True)

fn graph_find_word
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool)
    : Option (List q) =
  find_word q q fq fq (graph_dfa q g s) target s

theorem graph_word_sound
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool) (w : List q)
    : Equal (Option (List q)) (graph_find_word q fq g s target) (Some (List q) w)
      → Equal Bool (target (run q q (graph_dfa q g s) s w)) True =
  find_word_sound q q fq fq (graph_dfa q g s) target s w

theorem graph_word_complete
      (q : Type) (fq : Finite q) (g : Graph q) (s : q) (target : q → Bool) (w : List q)
    : Equal Bool (target (run q q (graph_dfa q g s) s w)) True
      → Equal Bool (graph_reachable q fq g s target) True =
  find_word_complete q q fq fq (graph_dfa q g s) target s w

theorem direct_step
      (q : Type) (g : Graph q) (s : q) (t : q)
    : Equal Bool (edge q g s t) True
      → Equal q (run q q (graph_dfa q g s) s (Cons q t (Nil q))) t =
  λh.
    cong
      Bool
      q
      (edge q g s t)
      True
      (λb.
        match b {
          True ↦ t;
          False ↦ s
        })
      h

fn walk_word (q : Type) (g : Graph q) (s : q) (t : q) (walk : Walk q g s t) : List q =
  match walk {
    WalkHere ↦ Nil q;
    WalkStep u v e prefix ↦ list_append q (walk_word q g s u prefix) (Cons q v (Nil q))
  }

theorem walk_word_runs
      (q : Type) (g : Graph q) (s : q) (t : q) (walk : Walk q g s t)
    : Equal q (run q q (graph_dfa q g s) s (walk_word q g s t walk)) t =
  match walk {
    WalkHere ↦ Refl;
    WalkStep u v e prefix ↦
      trans
        q
        (run
          q
          q
          (graph_dfa q g s)
          s
          (list_append q (walk_word q g s u prefix) (Cons q v (Nil q))))
        (run
          q
          q
          (graph_dfa q g s)
          (run q q (graph_dfa q g s) s (walk_word q g s u prefix))
          (Cons q v (Nil q)))
        v
        (run_append q q (graph_dfa q g s) s (walk_word q g s u prefix) (Cons q v (Nil q)))
        (trans
          q
          (run
            q
            q
            (graph_dfa q g s)
            (run q q (graph_dfa q g s) s (walk_word q g s u prefix))
            (Cons q v (Nil q)))
          (run q q (graph_dfa q g s) u (Cons q v (Nil q)))
          v
          (cong
            q
            q
            (run q q (graph_dfa q g s) s (walk_word q g s u prefix))
            u
            (λstate. run q q (graph_dfa q g s) state (Cons q v (Nil q)))
            (walk_word_runs q g s u prefix))
          (direct_step q g u v e))
  }

theorem walk_reachable
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (t : q)
      (target : q → Bool)
      (walk : Walk q g s t)
    : Equal Bool (target t) True → Equal Bool (graph_reachable q fq g s target) True =
  λhit.
    graph_word_complete
      q
      fq
      g
      s
      target
      (walk_word q g s t walk)
      (trans
        Bool
        (target (run q q (graph_dfa q g s) s (walk_word q g s t walk)))
        (target t)
        True
        (cong
          q
          Bool
          (run q q (graph_dfa q g s) s (walk_word q g s t walk))
          t
          target
          (walk_word_runs q g s t walk))
        hit)

fn walk_prepend
      (q : Type)
      (g : Graph q)
      (s : q)
      (t : q)
      (u : q)
      (first : Equal Bool (edge q g s t) True)
      (suffix : Walk q g t u)
    : Walk q g s u =
  match suffix {
    WalkHere ↦ WalkStep q g s s t first (WalkHere q g s);
    WalkStep prev end e prefix ↦
      WalkStep q g s prev end e (walk_prepend q g s t prev first prefix)
  }

theorem walk_prepend_append
      (q : Type)
      (g : Graph q)
      (a : q)
      (b : q)
      (t : q)
      (c : q)
      (e : Equal Bool (edge q g a b) True)
      (front : Walk q g b t)
      (back : Walk q g t c)
    : Equal
        (Walk q g a c)
        (walk_prepend q g a b c e (walk_append q g b t c front back))
        (walk_append q g a t c (walk_prepend q g a b t e front) back) =
  match back {
    WalkHere ↦ Refl;
    WalkStep prev end step prefix ↦
      cong
        (Walk q g a prev)
        (Walk q g a end)
        (walk_prepend q g a b prev e (walk_append q g b t prev front prefix))
        (walk_append q g a t prev (walk_prepend q g a b t e front) prefix)
        (λw. WalkStep q g a prev end step w)
        (walk_prepend_append q g a b t prev e front prefix)
  }

theorem graph_reverse_involutive_at
      (q : Type) (step : q → q → Bool)
    : Equal (Graph q) (graph_reverse q (graph_reverse q (MkGraph q step))) (MkGraph q step) =
  Refl

theorem walk_reverse_involutive_here
      (q : Type) (step : q → q → Bool) (s : q)
    : Equal
        (Walk q (MkGraph q step) s s)
        (walk_reverse
          q
          (graph_reverse q (MkGraph q step))
          s
          s
          (walk_reverse q (MkGraph q step) s s (WalkHere q (MkGraph q step) s)))
        (WalkHere q (MkGraph q step) s) =
  Proved

theorem walk_reverse_prepend
      (q : Type)
      (g : Graph q)
      (a : q)
      (b : q)
      (c : q)
      (first : Equal Bool (edge q g a b) True)
      (suffix : Walk q g b c)
    : Equal
        (Walk q (graph_reverse q g) c a)
        (walk_reverse q g a c (walk_prepend q g a b c first suffix))
        (WalkStep q (graph_reverse q g) c b a first (walk_reverse q g b c suffix)) =
  match suffix {
    WalkHere ↦ Refl;
    WalkStep prev end e prefix ↦
      cong
        (Walk q (graph_reverse q g) prev a)
        (Walk q (graph_reverse q g) end a)
        (walk_reverse q g a prev (walk_prepend q g a b prev first prefix))
        (WalkStep q (graph_reverse q g) prev b a first (walk_reverse q g b prev prefix))
        (λw. walk_prepend q (graph_reverse q g) end prev a e w)
        (walk_reverse_prepend q g a b prev first prefix)
  }

fn walk_step_selected
      (q : Type) (g : Graph q) (s : q) (p : q) (x : q) (walk : Walk q g s p) (b : Bool)
    : Equal Bool (edge q g p x) b → Walk q g s (graph_step_from q p x b) =
  match b {
    True ↦ λeb. WalkStep q g s p x eb walk;
    False ↦ λeb. walk
  }

fn word_walk
      (q : Type) (g : Graph q) (s : q) (w : List q)
    : (p : q) → Walk q g s p → Walk q g s (run q q (graph_dfa q g s) p w) =
  match w {
    Nil ↦ λp. λwalk. walk;
    Cons x rest ↦
      λp.
        λwalk.
          word_walk
            q
            g
            s
            rest
            (graph_step_from q p x (edge q g p x))
            (walk_step_selected q g s p x walk (edge q g p x) Refl)
  }

fn found_walk
      (q : Type) (g : Graph q) (s : q) (w : List q)
    : Walk q g s (run q q (graph_dfa q g s) s w) =
  word_walk q g s w s (WalkHere q g s)

fn find_walk_selected
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (target : q → Bool)
      (picked : Option (List q))
    : Equal (Option (List q)) (graph_find_word q fq g s target) picked
      → Option (ReachWitness q g s target) =
  match picked {
    None ↦ λh. None (ReachWitness q g s target);
    Some w ↦
      λh.
        Some
          (ReachWitness q g s target)
          (MkReach
            q
            g
            s
            target
            (run q q (graph_dfa q g s) s w)
            (graph_word_sound q fq g s target w h)
            (found_walk q g s w))
  }

theorem selected_is_some
      (q : Type)
      (fq : Finite q)
      (g : Graph q)
      (s : q)
      (target : q → Bool)
      (picked : Option (List q))
    : (picked_eq : Equal (Option (List q)) (graph_find_word q fq g s target) picked)
      → Equal Bool
        (is_some
          (ReachWitness q g s target)
          (find_walk_selected q fq g s target picked picked_eq))
        (is_some (List q) picked) =
  match picked {
    None ↦ λh. Proved;
    Some w ↦ λh. Proved
  }

fn require_some (a : Type) (picked : Option a) : Equal Bool (is_some a picked) True → a =
  match picked {
    None ↦ λh. absurd h;
    Some value ↦ λh. value
  }

fn walk_transport_end
      (q : Type)
      (g : Graph q)
      (s : q)
      (t : q)
      (u : q)
      (same : Equal q t u)
      (walk : Walk q g s t)
    : Walk q g s u =
  J (λpoint _. Walk q g s point) walk same

theorem graph_reachable_reverse_swap_true
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q) (t : q)
    : Equal Bool (graph_reachable q fq g s (d.eq t)) True
      → Equal Bool (graph_reachable q fq (graph_reverse q g) t (d.eq s)) True =
  λreach.
    let witness =
      require_some
        (ReachWitness q g s (d.eq t))
        (graph_find_walk q fq g s (d.eq t))
        (graph_find_walk_some q fq g s (d.eq t) reach)
    in
      match witness {
        MkReach u hit walk ↦
          graph_reachable_reverse
            q
            fq
            g
            s
            t
            (d.eq s)
            (walk_transport_end q g s u t (sym q t u (d.sound t u hit)) walk)
            (d.complete s s Refl)
      }

theorem walks_antisymmetric
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (order : TopoOrder q d g)
      (s : q)
      (t : q)
      (forth : Walk q g s t)
    : Walk q g t s → Equal q s t =
  match forth {
    WalkHere ↦ λback. Refl;
    WalkStep u v e prefix ↦
      λback.
        absurd
          (cycle_refutes_order
            q
            d
            g
            order
            (MkCycle q g u v e (walk_append q g v s u back prefix)))
  }

fn walk_lift
      (q : Type)
      (g : Graph q)
      (h : Graph q)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q g u v)
        True
        → Equal
        Bool
        (edge q h u v)
        True)
      (s : q)
      (t : q)
      (walk : Walk q g s t)
    : Walk q h s t =
  match walk {
    WalkHere ↦ WalkHere q h s;
    WalkStep prev end e prefix ↦
      WalkStep q h s prev end (included prev end e) (walk_lift q g h included s prev prefix)
  }

fn bool_or_true_cases
      (b : Bool) (c : Bool)
    : Equal Bool (bool_or b c) True → Or (Equal Bool b True) (Equal Bool c True) =
  match b {
    True ↦ λh. Inl (Equal Bool True True) (Equal Bool c True) Proved;
    False ↦ λh. Inr (Equal Bool False True) (Equal Bool c True) h
  }

theorem graph_union_edge_swap
      (q : Type) (g : Graph q) (h : Graph q) (u : q) (v : q)
    : Equal Bool (edge q (graph_union q g h) u v) True
      → Equal Bool (edge q (graph_union q h g) u v) True =
  λpresent.
    match graph_union_edge_cases q g h u v present {
      Inl from_g ↦ graph_union_edge_right q h g u v from_g;
      Inr from_h ↦ graph_union_edge_left q h g u v from_h
    }

theorem graph_union_edge_regroup_right
      (q : Type) (g : Graph q) (h : Graph q) (k : Graph q) (u : q) (v : q)
    : Equal Bool (edge q (graph_union q (graph_union q g h) k) u v) True
      → Equal Bool (edge q (graph_union q g (graph_union q h k)) u v) True =
  λpresent.
    match graph_union_edge_cases q (graph_union q g h) k u v present {
      Inl from_gh ↦
        match graph_union_edge_cases q g h u v from_gh {
          Inl from_g ↦ graph_union_edge_left q g (graph_union q h k) u v from_g;
          Inr from_h ↦
            graph_union_edge_right
              q
              g
              (graph_union q h k)
              u
              v
              (graph_union_edge_left q h k u v from_h)
        };
      Inr from_k ↦
        graph_union_edge_right
          q
          g
          (graph_union q h k)
          u
          v
          (graph_union_edge_right q h k u v from_k)
    }

theorem graph_union_edge_regroup_left
      (q : Type) (g : Graph q) (h : Graph q) (k : Graph q) (u : q) (v : q)
    : Equal Bool (edge q (graph_union q g (graph_union q h k)) u v) True
      → Equal Bool (edge q (graph_union q (graph_union q g h) k) u v) True =
  λpresent.
    match graph_union_edge_cases q g (graph_union q h k) u v present {
      Inl from_g ↦
        graph_union_edge_left
          q
          (graph_union q g h)
          k
          u
          v
          (graph_union_edge_left q g h u v from_g);
      Inr from_hk ↦
        match graph_union_edge_cases q h k u v from_hk {
          Inl from_h ↦
            graph_union_edge_left
              q
              (graph_union q g h)
              k
              u
              v
              (graph_union_edge_right q g h u v from_h);
          Inr from_k ↦ graph_union_edge_right q (graph_union q g h) k u v from_k
        }
    }

theorem graph_union_edge_absorb
      (q : Type)
      (g : Graph q)
      (h : Graph q)
      (included : (u : q)
        → (v : q)
        → Equal
        Bool
        (edge q h u v)
        True
        → Equal
        Bool
        (edge q g u v)
        True)
      (u : q)
      (v : q)
    : Equal Bool (edge q (graph_union q g h) u v) True → Equal Bool (edge q g u v) True =
  λpresent.
    match graph_union_edge_cases q g h u v present {
      Inl from_g ↦ from_g;
      Inr from_h ↦ included u v from_h
    }

theorem edgeless_walk_start
      (q : Type) (s : q) (t : q) (target : q → Bool) (walk : Walk q (graph_edgeless q) s t)
    : Equal Bool (target t) True → Equal Bool (target s) True =
  match walk {
    WalkHere ↦ λhit. hit;
    WalkStep u v e prefix ↦ λhit. absurd e
  }

fn named (q : Type) (d : DecEq q) (x : q) (v : q) : Bool = d.eq v x

theorem edge_reach_trans
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (z : q) (x : q) (y : q)
    : Equal Bool (edge q g x y) True
      → Equal Bool (graph_reachable q fq g z (named q d x)) True
      → Equal Bool (graph_reachable q fq g z (named q d y)) True =
  λedge_xy.
    λreach_zx.
      let witness =
        require_some
          (ReachWitness q g z (named q d x))
          (graph_find_walk q fq g z (named q d x))
          (graph_find_walk_some q fq g z (named q d x) reach_zx)
      in
        match witness {
          MkReach t hit walk ↦
            walk_reachable
              q
              fq
              g
              z
              y
              (named q d y)
              (WalkStep q g z x y edge_xy (walk_transport_end q g z t x (d.sound t x hit) walk))
              (d.complete y y Refl)
        }

theorem graph_reachable_refl
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (s : q)
    : Equal Bool (graph_reachable q fq g s (named q d s)) True =
  walk_reachable q fq g s s (named q d s) (WalkHere q g s) (d.complete s s Refl)

fn cycle_from_hit
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (v : q)
      (u : q)
      (first : Equal Bool (edge q g v u) True)
      (back : Equal Bool (graph_reachable q fq g u (named q d v)) True)
    : Cycle q g =
  let witness =
    require_some
      (ReachWitness q g u (named q d v))
      (graph_find_walk q fq g u (named q d v))
      (graph_find_walk_some q fq g u (named q d v) back)
  in
    match witness {
      MkReach t hit walk ↦
        MkCycle q g v u first (walk_transport_end q g u t v (d.sound t v hit) walk)
    }

fn no_cycle_at (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (v : q) (u : q) : Omega =
  Equal Bool (edge q g v u) True → Equal Bool (graph_reachable q fq g u (named q d v)) False

theorem no_cycle_edge_false
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (v : q)
      (u : q)
      (edge_false : Equal Bool (edge q g v u) False)
    : no_cycle_at q fq d g v u =
  λedge_true.
    absurd
      (trans Bool True (edge q g v u) False (sym Bool (edge q g v u) True edge_true) edge_false)

theorem no_cycle_list_cons
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (v : q)
      (u : q)
      (rest : List q)
      (first : no_cycle_at q fq d g v u)
      (later : (x : q) → list_elem q x rest → no_cycle_at q fq d g v x)
      (x : q)
    : list_elem q x (Cons q u rest) → no_cycle_at q fq d g v x =
  λmember.
    elim_trunc
      (no_cycle_at q fq d g v x)
      (λcase.
        match case {
          Inl same ↦ J (λv2 _. no_cycle_at q fq d g v v2) first (sym q x u same);
          Inr tail ↦ later x tail
        })
      member

data RowResult
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (v : q) (ys : List q)
    : Type
    where {
  RowCycle : Cycle q g → RowResult q fq d g v ys;
  RowClear : ((x : q) → list_elem q x ys → no_cycle_at q fq d g v x) → RowResult q fq d g v ys
}

fn row_scan
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (v : q) (ys : List q)
    : RowResult q fq d g v ys =
  match ys {
    Nil ↦ RowClear q fq d g v (Nil q) (λx. λmember. absurd member);
    Cons u rest ↦ row_scan_edge q fq d g v u rest (edge q g v u) Refl
  }

fn row_scan_edge
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (v : q)
      (u : q)
      (rest : List q)
      (b : Bool)
    : Equal Bool (edge q g v u) b → RowResult q fq d g v (Cons q u rest) =
  match b {
    True ↦
      λeb. row_scan_reach q fq d g v u rest eb (graph_reachable q fq g u (named q d v)) Refl;
    False ↦
      λeb.
        match row_scan q fq d g v rest {
          RowCycle cycle ↦ RowCycle q fq d g v (Cons q u rest) cycle;
          RowClear later ↦
            RowClear
              q
              fq
              d
              g
              v
              (Cons q u rest)
              (no_cycle_list_cons q fq d g v u rest (no_cycle_edge_false q fq d g v u eb) later)
        }
  }

fn row_scan_reach
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (v : q)
      (u : q)
      (rest : List q)
      (edge_true : Equal Bool (edge q g v u) True)
      (b : Bool)
    : Equal Bool (graph_reachable q fq g u (named q d v)) b
      → RowResult q fq d g v (Cons q u rest) =
  match b {
    True ↦ λrb. RowCycle q fq d g v (Cons q u rest) (cycle_from_hit q fq d g v u edge_true rb);
    False ↦
      λrb.
        match row_scan q fq d g v rest {
          RowCycle cycle ↦ RowCycle q fq d g v (Cons q u rest) cycle;
          RowClear later ↦
            RowClear
              q
              fq
              d
              g
              v
              (Cons q u rest)
              (no_cycle_list_cons q fq d g v u rest (λedge_h. rb) later)
        }
  }

data ScanResult
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (xs : List q) (ys : List q)
    : Type
    where {
  ScanCycle : Cycle q g → ScanResult q fq d g xs ys;
  ScanClear :
    ((v : q) → list_elem q v xs → (u : q) → list_elem q u ys → no_cycle_at q fq d g v u)
    → ScanResult q fq d g xs ys
}

theorem scan_clear_cons
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (x : q)
      (rest : List q)
      (ys : List q)
      (first : (u : q) → list_elem q u ys → no_cycle_at q fq d g x u)
      (later : (v : q)
        → list_elem
        q
        v
        rest
        → (u : q)
        → list_elem
        q
        u
        ys
        → no_cycle_at
        q
        fq
        d
        g
        v
        u)
      (v : q)
    : list_elem q v (Cons q x rest) → (u : q) → list_elem q u ys → no_cycle_at q fq d g v u =
  λmember.
    elim_trunc
      ((u : q) → list_elem q u ys → no_cycle_at q fq d g v u)
      (λcase.
        match case {
          Inl same ↦
            J
              (λv2 _. (u : q) → list_elem q u ys → no_cycle_at q fq d g v2 u)
              first
              (sym q v x same);
          Inr tail ↦ later v tail
        })
      member

fn scan_pairs
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (xs : List q) (ys : List q)
    : ScanResult q fq d g xs ys =
  match xs {
    Nil ↦ ScanClear q fq d g (Nil q) ys (λv. λmember. absurd member);
    Cons v rest ↦
      match row_scan q fq d g v ys {
        RowCycle cycle ↦ ScanCycle q fq d g (Cons q v rest) ys cycle;
        RowClear first ↦
          match scan_pairs q fq d g rest ys {
            ScanCycle cycle ↦ ScanCycle q fq d g (Cons q v rest) ys cycle;
            ScanClear later ↦
              ScanClear
                q
                fq
                d
                g
                (Cons q v rest)
                ys
                (scan_clear_cons q fq d g v rest ys first later)
          }
      }
  }

data GraphCycleDecision (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) : Type where {
  Cycled : Cycle q g → GraphCycleDecision q fq d g;
  NoCycle : ((v : q) → (u : q) → no_cycle_at q fq d g v u) → GraphCycleDecision q fq d g
}

fn graph_cycle_decision
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q)
    : GraphCycleDecision q fq d g =
  match scan_pairs q fq d g (elements q fq) (elements q fq) {
    ScanCycle cycle ↦ Cycled q fq d g cycle;
    ScanClear clear ↦ NoCycle q fq d g (λv. λu. clear v (covers q fq v) u (covers q fq u))
  }

fn next_count (b : Bool) (n : Nat) : Nat =
  match b {
    True ↦ Suc n;
    False ↦ n
  }

fn step_list (a : Type) (x : a) (xs : List a) (b : Bool) : List a =
  match b {
    True ↦ Cons a x xs;
    False ↦ xs
  }

theorem step_list_length
      (a : Type) (x : a) (xs : List a) (b : Bool)
    : Equal Nat (length a (step_list a x xs b)) (next_count b (length a xs)) =
  match b {
    True ↦ Refl;
    False ↦ Refl
  }

theorem filter_length_cons
      (q : Type) (p : q → Bool) (x : q) (xs : List q)
    : Equal Nat
        (length q (filter q p (Cons q x xs)))
        (next_count (p x) (length q (filter q p xs))) =
  step_list_length q x (filter q p xs) (p x)

fn true_count (q : Type) (p : q → Bool) (xs : List q) : Nat =
  match xs {
    Nil ↦ Zero;
    Cons x tail ↦ next_count (p x) (true_count q p tail)
  }

theorem true_count_filter_length
      (q : Type) (p : q → Bool) (xs : List q)
    : Equal Nat (true_count q p xs) (length q (filter q p xs)) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      trans
        Nat
        (next_count (p x) (true_count q p rest))
        (next_count (p x) (length q (filter q p rest)))
        (length q (filter q p (Cons q x rest)))
        (cong
          Nat
          Nat
          (true_count q p rest)
          (length q (filter q p rest))
          (next_count (p x))
          (true_count_filter_length q p rest))
        (sym
          Nat
          (length q (filter q p (Cons q x rest)))
          (next_count (p x) (length q (filter q p rest)))
          (filter_length_cons q p x rest))
  }

theorem step_count_leq
      (pb : Bool) (qb : Bool) (n : Nat) (m : Nat)
    : (Equal Bool pb True → Equal Bool qb True)
      → Equal Bool (leq_nat n m) True
      → Equal Bool (leq_nat (next_count pb n) (next_count qb m)) True =
  match pb {
    True ↦
      match qb {
        True ↦ λsubset. λle. le;
        False ↦ λsubset. λle. absurd (subset Proved)
      };
    False ↦
      match qb {
        True ↦ λsubset. λle. leq_nat_weaken_right n m le;
        False ↦ λsubset. λle. le
      }
  }

theorem true_count_leq
      (q : Type)
      (p : q → Bool)
      (r : q → Bool)
      (subset : (x : q) → Equal Bool (p x) True → Equal Bool (r x) True)
      (xs : List q)
    : Equal Bool (leq_nat (true_count q p xs) (true_count q r xs)) True =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      step_count_leq
        (p x)
        (r x)
        (true_count q p rest)
        (true_count q r rest)
        (subset x)
        (true_count_leq q p r subset rest)
  }

theorem leq_to_lt_suc
      (n : Nat)
    : (m : Nat) → Equal Bool (leq_nat n m) True → Equal Bool (lt_nat n (Suc m)) True =
  match n {
    Zero ↦ λm. λh. Proved;
    Suc k ↦
      λm.
        match m {
          Zero ↦ λh. absurd h;
          Suc j ↦ λh. leq_to_lt_suc k j h
        }
  }

theorem lt_to_leq
      (n : Nat)
    : (m : Nat) → Equal Bool (lt_nat n m) True → Equal Bool (leq_nat n m) True =
  match n {
    Zero ↦ λm. λlt. Proved;
    Suc k ↦
      λm.
        match m {
          Zero ↦ λlt. absurd lt;
          Suc j ↦ λlt. lt_to_leq k j lt
        }
  }

theorem lt_right_suc
      (n : Nat) (m : Nat)
    : Equal Bool (lt_nat n m) True → Equal Bool (lt_nat n (Suc m)) True =
  λlt. leq_to_lt_suc n m (lt_to_leq n m lt)

theorem step_count_strict_tail
      (pb : Bool) (qb : Bool) (n : Nat) (m : Nat)
    : (Equal Bool pb True → Equal Bool qb True)
      → Equal Bool (lt_nat n m) True
      → Equal Bool (lt_nat (next_count pb n) (next_count qb m)) True =
  match pb {
    True ↦
      match qb {
        True ↦ λsubset. λlt. lt;
        False ↦ λsubset. λlt. absurd (subset Proved)
      };
    False ↦
      match qb {
        True ↦ λsubset. λlt. lt_right_suc n m lt;
        False ↦ λsubset. λlt. lt
      }
  }

theorem step_count_strict_head
      (pb : Bool) (qb : Bool) (n : Nat) (m : Nat)
    : Equal Bool pb False
      → Equal Bool qb True
      → Equal Bool (leq_nat n m) True
      → Equal Bool (lt_nat (next_count pb n) (next_count qb m)) True =
  match pb {
    True ↦ λpf. λqt. λle. absurd pf;
    False ↦
      match qb {
        True ↦ λpf. λqt. λle. leq_to_lt_suc n m le;
        False ↦ λpf. λqt. λle. absurd qt
      }
  }

theorem true_count_strict
      (q : Type)
      (p : q → Bool)
      (r : q → Bool)
      (subset : (v : q) → Equal Bool (p v) True → Equal Bool (r v) True)
      (xs : List q)
      (witness : q)
    : list_elem q witness xs
      → Equal Bool (p witness) False
      → Equal Bool (r witness) True
      → Equal Bool (lt_nat (true_count q p xs) (true_count q r xs)) True =
  match xs {
    Nil ↦ λmember. λpf. λqt. absurd member;
    Cons y rest ↦
      λmember.
        λpf.
          λqt.
            elim_trunc
              (Equal
                Bool
                (lt_nat (true_count q p (Cons q y rest)) (true_count q r (Cons q y rest)))
                True)
              (λcase.
                match case {
                  Inl same ↦
                    step_count_strict_head
                      (p y)
                      (r y)
                      (true_count q p rest)
                      (true_count q r rest)
                      (trans
                        Bool
                        (p y)
                        (p witness)
                        False
                        (sym Bool (p witness) (p y) (cong q Bool witness y p same))
                        pf)
                      (trans
                        Bool
                        (r y)
                        (r witness)
                        True
                        (sym Bool (r witness) (r y) (cong q Bool witness y r same))
                        qt)
                      (true_count_leq q p r subset rest);
                  Inr later ↦
                    step_count_strict_tail
                      (p y)
                      (r y)
                      (true_count q p rest)
                      (true_count q r rest)
                      (subset y)
                      (true_count_strict q p r subset rest witness later pf qt)
                })
              member
  }

theorem length_filter_strict
      (q : Type)
      (p : q → Bool)
      (r : q → Bool)
      (subset : (v : q) → Equal Bool (p v) True → Equal Bool (r v) True)
      (xs : List q)
      (witness : q)
    : list_elem q witness xs
      → Equal Bool (p witness) False
      → Equal Bool (r witness) True
      → Equal Bool (lt_nat (length q (filter q p xs)) (length q (filter q r xs))) True =
  λmember.
    λpf.
      λqt.
        let
          left = length q (filter q p xs);
          right = length q (filter q r xs);
          pc = true_count q p xs;
          rc = true_count q r xs
        in
          trans
            Bool
            (lt_nat left right)
            (lt_nat left rc)
            True
            (cong
              Nat
              Bool
              right
              rc
              (λv. lt_nat left v)
              (sym Nat rc right (true_count_filter_length q r xs)))
            (trans
              Bool
              (lt_nat left rc)
              (lt_nat pc rc)
              True
              (cong
                Nat
                Bool
                left
                pc
                (λv. lt_nat v rc)
                (sym Nat pc left (true_count_filter_length q p xs)))
              (true_count_strict q p r subset xs witness member pf qt))

fn ancestor (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (y : q) (z : q) : Bool =
  graph_reachable q fq g z (named q d y)

fn rank (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (y : q) : Nat =
  length q (filter q (ancestor q fq d g y) (elements q fq))

theorem edge_rank_strict
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (no_cycles : (v : q) → (u : q) → no_cycle_at q fq d g v u)
      (x : q)
      (y : q)
    : Equal Bool (edge q g x y) True
      → Equal Bool (lt_nat (rank q fq d g x) (rank q fq d g y)) True =
  λedge_xy.
    length_filter_strict
      q
      (ancestor q fq d g x)
      (ancestor q fq d g y)
      (λz. λreach_zx. edge_reach_trans q fq d g z x y edge_xy reach_zx)
      (elements q fq)
      y
      (covers q fq y)
      (no_cycles x y edge_xy)
      (graph_reachable_refl q fq d g y)

fn dedup_step (q : Type) (x : q) (tail : List q) (duplicate : Bool) : List q =
  match duplicate {
    True ↦ tail;
    False ↦ Cons q x tail
  }

fn dedup (q : Type) (d : DecEq q) (xs : List q) : List q =
  match xs {
    Nil ↦ Nil q;
    Cons x rest ↦ dedup_step q x (dedup q d rest) (contains q d x (dedup q d rest))
  }

fn nodup_step (duplicate : Bool) (tail_ok : Bool) : Bool =
  match duplicate {
    True ↦ False;
    False ↦ tail_ok
  }

theorem dedup_step_unique
      (q : Type) (d : DecEq q) (x : q) (tail : List q) (b : Bool)
    : Equal Bool (contains q d x tail) b
      → Equal Bool (no_duplicates q d tail) True
      → Equal Bool (no_duplicates q d (dedup_step q x tail b)) True =
  match b {
    True ↦ λeq. λvalid. valid;
    False ↦
      λeq.
        λvalid.
          trans
            Bool
            (no_duplicates q d (Cons q x tail))
            (no_duplicates q d tail)
            True
            (cong
              Bool
              Bool
              (contains q d x tail)
              False
              (λt. nodup_step t (no_duplicates q d tail))
              eq)
            valid
  }

theorem dedup_unique
      (q : Type) (d : DecEq q) (xs : List q)
    : Equal Bool (no_duplicates q d (dedup q d xs)) True =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      dedup_step_unique
        q
        d
        x
        (dedup q d rest)
        (contains q d x (dedup q d rest))
        Refl
        (dedup_unique q d rest)
  }

theorem dedup_step_head
      (q : Type) (d : DecEq q) (head : q) (tail : List q) (b : Bool)
    : Equal Bool (contains q d head tail) b → list_elem q head (dedup_step q head tail b) =
  match b {
    True ↦ λpresent. contains_sound q d head tail present;
    False ↦ λabsent. list_elem_head q head tail
  }

theorem dedup_step_later
      (q : Type) (x : q) (head : q) (tail : List q) (b : Bool)
    : list_elem q x tail → list_elem q x (dedup_step q head tail b) =
  match b {
    True ↦ λmember. member;
    False ↦ λmember. list_elem_later q x head tail member
  }

theorem dedup_preserves_member
      (q : Type) (d : DecEq q) (x : q) (xs : List q)
    : list_elem q x xs → list_elem q x (dedup q d xs) =
  match xs {
    Nil ↦ λmember. absurd member;
    Cons head rest ↦
      λmember.
        elim_trunc
          (list_elem q x (dedup q d (Cons q head rest)))
          (λcase.
            match case {
              Inl same ↦
                list_elem_transport
                  q
                  head
                  x
                  (sym q x head same)
                  (dedup q d (Cons q head rest))
                  (dedup_step_head
                    q
                    d
                    head
                    (dedup q d rest)
                    (contains q d head (dedup q d rest))
                    Refl);
              Inr later ↦
                dedup_step_later
                  q
                  x
                  head
                  (dedup q d rest)
                  (contains q d head (dedup q d rest))
                  (dedup_preserves_member q d x rest later)
            })
          member
  }

theorem dedup_covers
      (q : Type) (fq : Finite q) (d : DecEq q) (x : q)
    : Equal Bool (contains q d x (dedup q d (elements q fq))) True =
  contains_complete
    q
    d
    x
    (dedup q d (elements q fq))
    (dedup_preserves_member q d x (elements q fq) (covers q fq x))

fn is_positive (n : Nat) : Bool =
  match n {
    Zero ↦ False;
    Suc k ↦ True
  }

theorem is_positive_suc (n : Nat) : Equal Bool (is_positive (Suc n)) True = Proved

theorem positive_count_step_true
      (n : Nat)
    : Equal Bool (is_positive (next_count True n)) (bool_or True (is_positive n)) =
  is_positive_suc n

theorem positive_count_step_false
      (n : Nat)
    : Equal Bool (is_positive (next_count False n)) (bool_or False (is_positive n)) =
  cong Nat Bool n n is_positive Refl

theorem positive_count_step
      (b : Bool) (n : Nat)
    : Equal Bool (is_positive (next_count b n)) (bool_or b (is_positive n)) =
  match b {
    True ↦ positive_count_step_true n;
    False ↦ positive_count_step_false n
  }

fn count_at (q : Type) (d : DecEq q) (x : q) (xs : List q) : Nat = DC.count q d.eq x xs

theorem contains_count
      (q : Type) (d : DecEq q) (x : q) (xs : List q)
    : Equal Bool (contains q d x xs) (is_positive (count_at q d x xs)) =
  match xs {
    Nil ↦ Proved;
    Cons y rest ↦
      trans
        Bool
        (contains q d x (Cons q y rest))
        (bool_or (d.eq x y) (is_positive (count_at q d x rest)))
        (is_positive (count_at q d x (Cons q y rest)))
        (cong
          Bool
          Bool
          (contains q d x rest)
          (is_positive (count_at q d x rest))
          (λv. bool_or (d.eq x y) v)
          (contains_count q d x rest))
        (sym
          Bool
          (is_positive (count_at q d x (Cons q y rest)))
          (bool_or (d.eq x y) (is_positive (count_at q d x rest)))
          (positive_count_step (d.eq x y) (count_at q d x rest)))
  }

theorem contains_perm
      (q : Type)
      (d : DecEq q)
      (xs : List q)
      (ys : List q)
      (permutation : DC.Perm q d.eq xs ys)
      (x : q)
    : Equal Bool (contains q d x xs) (contains q d x ys) =
  trans
    Bool
    (contains q d x xs)
    (is_positive (count_at q d x xs))
    (contains q d x ys)
    (contains_count q d x xs)
    (trans
      Bool
      (is_positive (count_at q d x xs))
      (is_positive (count_at q d x ys))
      (contains q d x ys)
      (cong Nat Bool (count_at q d x xs) (count_at q d x ys) is_positive (permutation x))
      (sym
        Bool
        (contains q d x ys)
        (is_positive (count_at q d x ys))
        (contains_count q d x ys)))

data UniqueParts (q : Type) (d : DecEq q) (head : q) (tail : List q) : Type where {
  MkUniqueParts :
    Equal Bool (contains q d head tail) False
    → Equal Bool (no_duplicates q d tail) True
    → UniqueParts q d head tail
}

fn unique_parts_at
      (q : Type) (d : DecEq q) (head : q) (tail : List q) (b : Bool)
    : Equal Bool (contains q d head tail) b
      → Equal Bool (no_duplicates q d (Cons q head tail)) True
      → UniqueParts q d head tail =
  match b {
    True ↦
      λh.
        λvalid.
          absurd
            (trans
              Bool
              False
              (no_duplicates q d (Cons q head tail))
              True
              (sym
                Bool
                (no_duplicates q d (Cons q head tail))
                False
                (cong
                  Bool
                  Bool
                  (contains q d head tail)
                  True
                  (λv. nodup_step v (no_duplicates q d tail))
                  h))
              valid);
    False ↦
      λh.
        λvalid.
          MkUniqueParts
            q
            d
            head
            tail
            h
            (trans
              Bool
              (no_duplicates q d tail)
              (no_duplicates q d (Cons q head tail))
              True
              (sym
                Bool
                (no_duplicates q d (Cons q head tail))
                (no_duplicates q d tail)
                (cong
                  Bool
                  Bool
                  (contains q d head tail)
                  False
                  (λv. nodup_step v (no_duplicates q d tail))
                  h))
              valid)
  }

fn unique_parts
      (q : Type)
      (d : DecEq q)
      (head : q)
      (tail : List q)
      (valid : Equal Bool (no_duplicates q d (Cons q head tail)) True)
    : UniqueParts q d head tail =
  unique_parts_at q d head tail (contains q d head tail) Refl valid

theorem positive_false_zero (n : Nat) : Equal Bool (is_positive n) False → Equal Nat n Zero =
  match n {
    Zero ↦ λh. Proved;
    Suc k ↦ λh. absurd h
  }

theorem absent_count_zero
      (q : Type) (d : DecEq q) (x : q) (xs : List q)
    : Equal Bool (contains q d x xs) False → Equal Nat (count_at q d x xs) Zero =
  λabsent.
    positive_false_zero
      (count_at q d x xs)
      (trans
        Bool
        (is_positive (count_at q d x xs))
        (contains q d x xs)
        False
        (sym
          Bool
          (contains q d x xs)
          (is_positive (count_at q d x xs))
          (contains_count q d x xs))
        absent)

theorem bound_one_step
      (b : Bool) (n : Nat)
    : (Equal Bool b True → Equal Nat n Zero)
      → Equal Bool (leq_nat n (Suc Zero)) True
      → Equal Bool (leq_nat (next_count b n) (Suc Zero)) True =
  match b {
    True ↦
      λzero.
        λbound.
          trans
            Bool
            (leq_nat (Suc n) (Suc Zero))
            (leq_nat (Suc Zero) (Suc Zero))
            True
            (cong Nat Bool n Zero (λv. leq_nat (Suc v) (Suc Zero)) (zero Proved))
            Proved;
    False ↦ λzero. λbound. bound
  }

theorem count_other_zero
      (q : Type) (d : DecEq q) (x : q) (head : q) (tail : List q)
    : Equal Bool (contains q d head tail) False
      → Equal Bool (d.eq x head) True
      → Equal Nat (count_at q d x tail) Zero =
  λabsent.
    λsame.
      trans
        Nat
        (count_at q d x tail)
        (count_at q d head tail)
        Zero
        (cong q Nat x head (λv. count_at q d v tail) (d.sound x head same))
        (absent_count_zero q d head tail absent)

theorem nodup_count_leq_one
      (q : Type) (d : DecEq q) (xs : List q) (x : q)
    : Equal Bool (no_duplicates q d xs) True
      → Equal Bool (leq_nat (count_at q d x xs) (Suc Zero)) True =
  match xs {
    Nil ↦ λvalid. Proved;
    Cons head tail ↦
      λvalid.
        match unique_parts q d head tail valid {
          MkUniqueParts absent tail_valid ↦
            bound_one_step
              (d.eq x head)
              (count_at q d x tail)
              (count_other_zero q d x head tail absent)
              (nodup_count_leq_one q d tail x tail_valid)
        }
  }

theorem count_self_cons
      (q : Type) (d : DecEq q) (head : q) (tail : List q)
    : Equal Nat (count_at q d head (Cons q head tail)) (Suc (count_at q d head tail)) =
  cong
    Bool
    Nat
    (d.eq head head)
    True
    (λv. next_count v (count_at q d head tail))
    (d.complete head head Refl)

theorem positive_suc_bound_absurd
      (n : Nat)
    : Equal Bool (is_positive n) True → Equal Bool (leq_nat (Suc n) (Suc Zero)) True → Bottom =
  match n {
    Zero ↦ λpositive. λbounded. absurd positive;
    Suc k ↦ λpositive. λbounded. absurd bounded
  }

theorem head_absent_at
      (q : Type) (d : DecEq q) (head : q) (tail : List q) (b : Bool)
    : Equal Bool (contains q d head tail) b
      → Equal Bool (leq_nat (count_at q d head (Cons q head tail)) (Suc Zero)) True
      → Equal Bool (contains q d head tail) False =
  match b {
    True ↦
      λpresent.
        λbound.
          absurd
            (positive_suc_bound_absurd
              (count_at q d head tail)
              (trans
                Bool
                (is_positive (count_at q d head tail))
                (contains q d head tail)
                True
                (sym
                  Bool
                  (contains q d head tail)
                  (is_positive (count_at q d head tail))
                  (contains_count q d head tail))
                present)
              (trans
                Bool
                (leq_nat (Suc (count_at q d head tail)) (Suc Zero))
                (leq_nat (count_at q d head (Cons q head tail)) (Suc Zero))
                True
                (cong
                  Nat
                  Bool
                  (Suc (count_at q d head tail))
                  (count_at q d head (Cons q head tail))
                  (λn. leq_nat n (Suc Zero))
                  (sym
                    Nat
                    (count_at q d head (Cons q head tail))
                    (Suc (count_at q d head tail))
                    (count_self_cons q d head tail)))
                bound));
    False ↦ λabsent. λbound. absent
  }

theorem head_absent_from_bound
      (q : Type) (d : DecEq q) (head : q) (tail : List q)
    : Equal Bool (leq_nat (count_at q d head (Cons q head tail)) (Suc Zero)) True
      → Equal Bool (contains q d head tail) False =
  head_absent_at q d head tail (contains q d head tail) Refl

theorem step_bound_tail
      (b : Bool) (n : Nat)
    : Equal Bool (leq_nat (next_count b n) (Suc Zero)) True
      → Equal Bool (leq_nat n (Suc Zero)) True =
  match b {
    True ↦ λbound. leq_nat_weaken_right n Zero bound;
    False ↦ λbound. bound
  }

theorem count_bound_nodup
      (q : Type) (d : DecEq q) (xs : List q)
    : ((x : q) → Equal Bool (leq_nat (count_at q d x xs) (Suc Zero)) True)
      → Equal Bool (no_duplicates q d xs) True =
  match xs {
    Nil ↦ λall. Proved;
    Cons head tail ↦
      λall.
        let
          head_absent = head_absent_from_bound q d head tail (all head);
          tail_valid =
            count_bound_nodup
              q
              d
              tail
              (λx. step_bound_tail (d.eq x head) (count_at q d x tail) (all x))
        in
          trans
            Bool
            (no_duplicates q d (Cons q head tail))
            (no_duplicates q d tail)
            True
            (cong
              Bool
              Bool
              (contains q d head tail)
              False
              (λb. nodup_step b (no_duplicates q d tail))
              head_absent)
            tail_valid
  }

theorem nodup_perm
      (q : Type) (d : DecEq q) (xs : List q) (ys : List q) (permutation : DC.Perm q d.eq xs ys)
    : Equal Bool (no_duplicates q d xs) True → Equal Bool (no_duplicates q d ys) True =
  λunique.
    count_bound_nodup
      q
      d
      ys
      (λx.
        trans
          Bool
          (leq_nat (count_at q d x ys) (Suc Zero))
          (leq_nat (count_at q d x xs) (Suc Zero))
          True
          (cong
            Nat
            Bool
            (count_at q d x ys)
            (count_at q d x xs)
            (λn. leq_nat n (Suc Zero))
            (sym Nat (count_at q d x xs) (count_at q d x ys) (permutation x)))
          (nodup_count_leq_one q d xs x unique))

fn rank_leq (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (x : q) (y : q) : Bool =
  leq_nat (rank q fq d g x) (rank q fq d g y)

fn ordered_list (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) : List q =
  DC.sort q (rank_leq q fq d g) (dedup q d (elements q fq))

theorem ordered_list_sorted
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q)
    : is_sorted q (rank_leq q fq d g) (ordered_list q fq d g) =
  DC.sort::sorted
    q
    (rank_leq q fq d g)
    (λx. λy. (proof total for leq_nat) (rank q fq d g x) (rank q fq d g y))
    (dedup q d (elements q fq))

theorem ordered_list_unique
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q)
    : Equal Bool (no_duplicates q d (ordered_list q fq d g)) True =
  nodup_perm
    q
    d
    (dedup q d (elements q fq))
    (ordered_list q fq d g)
    (DC.sort::perm q (rank_leq q fq d g) (dedup q d (elements q fq)) d.eq)
    (dedup_unique q d (elements q fq))

theorem ordered_list_covers
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q)
    : all_vertices q d (ordered_list q fq d g) =
  λx.
    trans
      Bool
      (contains q d x (ordered_list q fq d g))
      (contains q d x (dedup q d (elements q fq)))
      True
      (sym
        Bool
        (contains q d x (dedup q d (elements q fq)))
        (contains q d x (ordered_list q fq d g))
        (contains_perm
          q
          d
          (dedup q d (elements q fq))
          (ordered_list q fq d g)
          (DC.sort::perm q (rank_leq q fq d g) (dedup q d (elements q fq)) d.eq)
          x))
      (dedup_covers q fq d x)

theorem sorted_head_le_member
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (head : q) (rest : List q) (x : q)
    : is_sorted q (rank_leq q fq d g) (Cons q head rest)
      → list_elem q x rest
      → Equal Bool (rank_leq q fq d g head x) True =
  match rest {
    Nil ↦ λsorted. λmember. absurd member;
    Cons next tail ↦
      λsorted.
        λmember.
          let
            le_head_next : Equal Bool (rank_leq q fq d g head next) True =
              and_fst
                (Equal Bool (rank_leq q fq d g head next) True)
                (is_sorted q (rank_leq q fq d g) (Cons q next tail))
                sorted;
            sorted_tail : is_sorted q (rank_leq q fq d g) (Cons q next tail) =
              and_snd
                (Equal Bool (rank_leq q fq d g head next) True)
                (is_sorted q (rank_leq q fq d g) (Cons q next tail))
                sorted
          in
            elim_trunc
              (Equal Bool (rank_leq q fq d g head x) True)
              (λcase.
                match case {
                  Inl same ↦
                    trans
                      Bool
                      (rank_leq q fq d g head x)
                      (rank_leq q fq d g head next)
                      True
                      (cong q Bool x next (λv. rank_leq q fq d g head v) same)
                      le_head_next;
                  Inr later ↦
                    (proof trans for leq_nat)
                      (rank q fq d g head)
                      (rank q fq d g next)
                      (rank q fq d g x)
                      le_head_next
                      (sorted_head_le_member q fq d g next tail x sorted_tail later)
                })
              member
  }

theorem successor_not_self_leq (n : Nat) : Equal Bool (leq_nat (Suc n) n) True → Bottom =
  match n {
    Zero ↦ λh. absurd h;
    Suc k ↦ λh. successor_not_self_leq k h
  }

theorem strict_excludes_reverse
      (a : Nat) (b : Nat)
    : Equal Bool (lt_nat a b) True → Equal Bool (leq_nat b a) True → Bottom =
  λstrict.
    λreverse.
      successor_not_self_leq
        a
        ((proof trans for leq_nat)
          (Suc a)
          b
          a
          ((proof to_leq_suc for lt_nat) a b strict)
          reverse)

fn before_step
      (q : Type)
      (d : DecEq q)
      (x : q)
      (y : q)
      (head : q)
      (tail : List q)
      (xb : Bool)
      (yb : Bool)
    : Bool =
  match xb {
    True ↦
      match yb {
        True ↦ False;
        False ↦ contains q d y tail
      };
    False ↦
      match yb {
        True ↦ False;
        False ↦ before q d x y tail
      }
  }

theorem before_cons
      (q : Type) (d : DecEq q) (x : q) (y : q) (head : q) (tail : List q)
    : Equal Bool
        (before q d x y (Cons q head tail))
        (before_step q d x y head tail (d.eq x head) (d.eq y head)) =
  Refl

theorem irreflexive_step
      (q : Type) (d : DecEq q) (x : q) (head : q) (tail : List q) (xb : Bool)
    : Equal Bool (before q d x x tail) False
      → Equal Bool (before_step q d x x head tail xb xb) False =
  match xb {
    True ↦ λrest. Proved;
    False ↦ λrest. rest
  }

theorem before_contains_later
      (q : Type) (d : DecEq q) (y : q) (z : q) (xs : List q)
    : Equal Bool (before q d y z xs) True → Equal Bool (contains q d z xs) True =
  match xs {
    Nil ↦ λyz. absurd yz;
    Cons head tail ↦
      contains_step
        q
        d
        y
        z
        head
        tail
        (d.eq y head)
        (d.eq z head)
        (before_contains_later q d y z tail)
  }

theorem contains_step
      (q : Type)
      (d : DecEq q)
      (y : q)
      (z : q)
      (head : q)
      (tail : List q)
      (yb : Bool)
      (zb : Bool)
      (rest : Equal Bool (before q d y z tail) True → Equal Bool (contains q d z tail) True)
    : Equal Bool (before_step q d y z head tail yb zb) True
      → Equal Bool (bool_or zb (contains q d z tail)) True =
  match yb {
    True ↦
      match zb {
        True ↦ λyz. absurd yz;
        False ↦ λyz. yz
      };
    False ↦
      match zb {
        True ↦ λyz. absurd yz;
        False ↦ λyz. rest yz
      }
  }

theorem transitive_step
      (q : Type)
      (d : DecEq q)
      (x : q)
      (y : q)
      (z : q)
      (head : q)
      (tail : List q)
      (xb : Bool)
      (yb : Bool)
      (zb : Bool)
      (rest : Equal
        Bool
        (before q d x y tail)
        True
        → Equal
        Bool
        (before q d y z tail)
        True
        → Equal
        Bool
        (before q d x z tail)
        True)
    : Equal Bool (before_step q d x y head tail xb yb) True
      → Equal Bool (before_step q d y z head tail yb zb) True
      → Equal Bool (before_step q d x z head tail xb zb) True =
  match xb {
    True ↦
      match yb {
        True ↦ λxy. λyz. absurd xy;
        False ↦
          match zb {
            True ↦ λxy. λyz. absurd yz;
            False ↦ λxy. λyz. before_contains_later q d y z tail yz
          }
      };
    False ↦
      match yb {
        True ↦ λxy. λyz. absurd xy;
        False ↦
          match zb {
            True ↦ λxy. λyz. absurd yz;
            False ↦ λxy. λyz. rest xy yz
          }
      }
  }

theorem walk_before
      (q : Type)
      (d : DecEq q)
      (g : Graph q)
      (xs : List q)
      (forward : all_edges_forward q d g xs)
      (x : q)
      (a : q)
      (b : q)
      (walk : Walk q g a b)
    : Equal Bool (before q d x a xs) True → Equal Bool (before q d x b xs) True =
  match walk {
    WalkHere ↦ λxa. xa;
    WalkStep u v e prefix ↦
      λxa.
        before_transitive
          q
          d
          x
          u
          v
          xs
          (walk_before q d g xs forward x a u prefix xa)
          (forward u v e)
  }

theorem member_tail_if_neq
      (q : Type) (d : DecEq q) (x : q) (head : q) (tail : List q)
    : Equal Bool (d.eq x head) False → list_elem q x (Cons q head tail) → list_elem q x tail =
  λdifferent.
    λmember.
      elim_trunc
        (list_elem q x tail)
        (λcase.
          match case {
            Inl same ↦
              absurd
                (trans
                  Bool
                  False
                  (d.eq x head)
                  True
                  (sym Bool (d.eq x head) False different)
                  (d.complete x head same));
            Inr later ↦ later
          })
        member

theorem sorted_tail
      (q : Type) (le : q → q → Bool) (head : q) (rest : List q)
    : is_sorted q le (Cons q head rest) → is_sorted q le rest =
  match rest {
    Nil ↦ λsorted. Proved;
    Cons next tail ↦
      λsorted.
        and_snd (Equal Bool (le head next) True) (is_sorted q le (Cons q next tail)) sorted
  }

theorem strict_equal_absurd
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (x : q) (y : q)
    : Equal q x y → Equal Bool (lt_nat (rank q fq d g x) (rank q fq d g y)) True → Bottom =
  λsame.
    λstrict.
      let
        rx = rank q fq d g x;
        ry = rank q fq d g y;
        self_strict =
          trans
            Bool
            (lt_nat ry ry)
            (lt_nat rx ry)
            True
            (sym
              Bool
              (lt_nat rx ry)
              (lt_nat ry ry)
              (cong Nat Bool rx ry (λr. lt_nat r ry) (cong q Nat x y (rank q fq d g) same)))
            strict
      in
        strict_excludes_reverse ry ry self_strict ((proof refl for leq_nat) ry)

fn eq_field (q : Type) (d : DecEq q) (x : q) (y : q) : Bool = d.eq x y

theorem sorted_strict_before
      (q : Type) (fq : Finite q) (d : DecEq q) (g : Graph q) (xs : List q) (x : q) (y : q)
    : is_sorted q (rank_leq q fq d g) xs
      → list_elem q x xs
      → list_elem q y xs
      → Equal Bool (lt_nat (rank q fq d g x) (rank q fq d g y)) True
      → Equal Bool (before q d x y xs) True =
  match xs {
    Nil ↦ λsorted. λmember_x. λmember_y. λstrict. absurd member_x;
    Cons head rest ↦
      λsorted.
        λmember_x.
          λmember_y.
            λstrict.
              trans
                Bool
                (before q d x y (Cons q head rest))
                (before_step q d x y head rest (eq_field q d x head) (eq_field q d y head))
                True
                (before_cons q d x y head rest)
                (sorted_strict_before_at
                  q
                  fq
                  d
                  g
                  head
                  rest
                  x
                  y
                  sorted
                  member_x
                  member_y
                  strict
                  (eq_field q d x head)
                  (eq_field q d y head)
                  Refl
                  Refl)
  }

theorem sorted_strict_before_at
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (head : q)
      (rest : List q)
      (x : q)
      (y : q)
      (sorted : is_sorted q (rank_leq q fq d g) (Cons q head rest))
      (member_x : list_elem q x (Cons q head rest))
      (member_y : list_elem q y (Cons q head rest))
      (strict : Equal Bool (lt_nat (rank q fq d g x) (rank q fq d g y)) True)
      (xb : Bool)
      (yb : Bool)
    : Equal Bool (eq_field q d x head) xb
      → Equal Bool (eq_field q d y head) yb
      → Equal Bool (before_step q d x y head rest xb yb) True =
  match xb {
    True ↦
      match yb {
        True ↦
          λhx.
            λhy.
              absurd
                (strict_equal_absurd
                  q
                  fq
                  d
                  g
                  x
                  y
                  (trans q x head y (d.sound x head hx) (sym q y head (d.sound y head hy)))
                  strict);
        False ↦
          λhx.
            λhy. contains_complete q d y rest (member_tail_if_neq q d y head rest hy member_y)
      };
    False ↦
      match yb {
        True ↦
          λhx.
            λhy.
              absurd
                (strict_excludes_reverse
                  (rank q fq d g x)
                  (rank q fq d g y)
                  strict
                  (trans
                    Bool
                    (rank_leq q fq d g y x)
                    (rank_leq q fq d g head x)
                    True
                    (cong q Bool y head (λv. rank_leq q fq d g v x) (d.sound y head hy))
                    (sorted_head_le_member
                      q
                      fq
                      d
                      g
                      head
                      rest
                      x
                      sorted
                      (member_tail_if_neq q d x head rest hx member_x))));
        False ↦
          λhx.
            λhy.
              sorted_strict_before
                q
                fq
                d
                g
                rest
                x
                y
                (sorted_tail q (rank_leq q fq d g) head rest sorted)
                (member_tail_if_neq q d x head rest hx member_x)
                (member_tail_if_neq q d y head rest hy member_y)
                strict
      }
  }

theorem ordered_list_forward
      (q : Type)
      (fq : Finite q)
      (d : DecEq q)
      (g : Graph q)
      (no_cycles : (v : q) → (u : q) → no_cycle_at q fq d g v u)
    : all_edges_forward q d g (ordered_list q fq d g) =
  λx.
    λy.
      λedge_xy.
        sorted_strict_before
          q
          fq
          d
          g
          (ordered_list q fq d g)
          x
          y
          (ordered_list_sorted q fq d g)
          (contains_sound q d x (ordered_list q fq d g) (ordered_list_covers q fq d g x))
          (contains_sound q d y (ordered_list q fq d g) (ordered_list_covers q fq d g y))
          (edge_rank_strict q fq d g no_cycles x y edge_xy)

theorem contains_append
      (q : Type) (d : DecEq q) (x : q) (xs : List q) (ys : List q)
    : Equal Bool
        (contains q d x (list_append q xs ys))
        (bool_or (contains q d x xs) (contains q d x ys)) =
  match xs {
    Nil ↦ Refl;
    Cons y rest ↦
      trans
        Bool
        (bool_or (d.eq x y) (contains q d x (list_append q rest ys)))
        (bool_or (d.eq x y) (bool_or (contains q d x rest) (contains q d x ys)))
        (bool_or (bool_or (d.eq x y) (contains q d x rest)) (contains q d x ys))
        (cong
          Bool
          Bool
          (contains q d x (list_append q rest ys))
          (bool_or (contains q d x rest) (contains q d x ys))
          (λc. bool_or (d.eq x y) c)
          (contains_append q d x rest ys))
        (bool_or_regroup (d.eq x y) (contains q d x rest) (contains q d x ys))
  }

theorem bool_or_regroup
      (b : Bool) (c : Bool) (e : Bool)
    : Equal Bool (bool_or b (bool_or c e)) (bool_or (bool_or b c) e) =
  match b {
    True ↦ Proved;
    False ↦ Refl
  }

theorem before_reverse_flip
      (q : Type) (d : DecEq q) (x : q) (y : q) (xs : List q)
    : Equal Bool (no_duplicates q d xs) True
      → Equal Bool (before q d y x xs) True
      → Equal Bool (before q d x y (DC.reverse q xs)) True =
  match xs {
    Nil ↦ λunique. λyx. absurd yx;
    Cons head tail ↦
      λunique.
        match unique_parts q d head tail unique {
          MkUniqueParts absent tail_unique ↦
            J
              (λturned _.
                Equal Bool (before q d y x (Cons q head tail)) True
                → Equal Bool (before q d x y turned) True)
              (reverse_flip_step
                q
                d
                x
                y
                head
                tail
                (before_reverse_flip q d x y tail tail_unique)
                (d.eq y head)
                (d.eq x head)
                (λsame.
                  trans
                    Bool
                    (contains q d y tail)
                    (contains q d head tail)
                    False
                    (cong q Bool y head (λv. contains q d v tail) (d.sound y head same))
                    absent)
                (λsame. cong Bool Bool (d.eq y head) True (λv. bool_or v False) same))
              (sym
                (List q)
                (DC.reverse q (Cons q head tail))
                (list_append q (DC.reverse q tail) (Cons q head (Nil q)))
                (DC.reverse::cons q head tail))
        }
  }

theorem reverse_flip_step
      (q : Type)
      (d : DecEq q)
      (x : q)
      (y : q)
      (head : q)
      (tail : List q)
      (rest : Equal
        Bool
        (before q d y x tail)
        True
        → Equal
        Bool
        (before q d x y (DC.reverse q tail))
        True)
      (yb : Bool)
      (xb : Bool)
    : (Equal Bool yb True → Equal Bool (contains q d y tail) False)
      → (Equal Bool yb True → Equal Bool (contains q d y (Cons q head (Nil q))) True)
      → Equal Bool (before_step q d y x head tail yb xb) True
      → Equal Bool
        (before q d x y (list_append q (DC.reverse q tail) (Cons q head (Nil q))))
        True =
  match yb {
    True ↦
      match xb {
        True ↦ λabsent. λhit. λyx. absurd yx;
        False ↦
          λabsent.
            λhit.
              λyx.
                before_append_found
                  q
                  d
                  x
                  y
                  (DC.reverse q tail)
                  (Cons q head (Nil q))
                  (trans
                    Bool
                    (contains q d x (DC.reverse q tail))
                    (contains q d x tail)
                    True
                    (sym
                      Bool
                      (contains q d x tail)
                      (contains q d x (DC.reverse q tail))
                      (contains_reverse q d x tail))
                    yx)
                  (trans
                    Bool
                    (contains q d y (DC.reverse q tail))
                    (contains q d y tail)
                    False
                    (sym
                      Bool
                      (contains q d y tail)
                      (contains q d y (DC.reverse q tail))
                      (contains_reverse q d y tail))
                    (absent Proved))
                  (hit Proved)
      };
    False ↦
      match xb {
        True ↦ λabsent. λhit. λyx. absurd yx;
        False ↦
          λabsent.
            λhit.
              λyx.
                before_append_left q d x y (DC.reverse q tail) (Cons q head (Nil q)) (rest yx)
      }
  }

theorem before_append_found
      (q : Type) (d : DecEq q) (x : q) (y : q) (xs : List q) (ys : List q)
    : Equal Bool (contains q d x xs) True
      → Equal Bool (contains q d y xs) False
      → Equal Bool (contains q d y ys) True
      → Equal Bool (before q d x y (list_append q xs ys)) True =
  match xs {
    Nil ↦ λhx. λhy. λhit. absurd hx;
    Cons head tail ↦
      append_found_step
        q
        d
        x
        y
        head
        tail
        ys
        (before_append_found q d x y tail ys)
        (d.eq x head)
        (d.eq y head)
  }

theorem append_found_step
      (q : Type)
      (d : DecEq q)
      (x : q)
      (y : q)
      (head : q)
      (tail : List q)
      (ys : List q)
      (rest : Equal
        Bool
        (contains q d x tail)
        True
        → Equal
        Bool
        (contains q d y tail)
        False
        → Equal
        Bool
        (contains q d y ys)
        True
        → Equal
        Bool
        (before q d x y (list_append q tail ys))
        True)
      (xb : Bool)
      (yb : Bool)
    : Equal Bool (bool_or xb (contains q d x tail)) True
      → Equal Bool (bool_or yb (contains q d y tail)) False
      → Equal Bool (contains q d y ys) True
      → Equal Bool (before_step q d x y head (list_append q tail ys) xb yb) True =
  match yb {
    True ↦ λhx. λhy. λhit. absurd hy;
    False ↦
      match xb {
        True ↦
          λhx.
            λhy.
              λhit.
                trans
                  Bool
                  (contains q d y (list_append q tail ys))
                  (bool_or (contains q d y tail) (contains q d y ys))
                  True
                  (contains_append q d y tail ys)
                  (or_right (contains q d y tail) (contains q d y ys) hit);
        False ↦ λhx. λhy. λhit. rest hx hy hit
      }
  }

theorem before_append_left
      (q : Type) (d : DecEq q) (x : q) (y : q) (xs : List q) (ys : List q)
    : Equal Bool (before q d x y xs) True
      → Equal Bool (before q d x y (list_append q xs ys)) True =
  match xs {
    Nil ↦ λxy. absurd xy;
    Cons head tail ↦
      append_left_step
        q
        d
        x
        y
        head
        tail
        ys
        (before_append_left q d x y tail ys)
        (d.eq x head)
        (d.eq y head)
  }

theorem append_left_step
      (q : Type)
      (d : DecEq q)
      (x : q)
      (y : q)
      (head : q)
      (tail : List q)
      (ys : List q)
      (rest : Equal
        Bool
        (before q d x y tail)
        True
        → Equal
        Bool
        (before q d x y (list_append q tail ys))
        True)
      (xb : Bool)
      (yb : Bool)
    : Equal Bool (before_step q d x y head tail xb yb) True
      → Equal Bool (before_step q d x y head (list_append q tail ys) xb yb) True =
  match xb {
    True ↦
      match yb {
        True ↦ λxy. absurd xy;
        False ↦
          λxy.
            trans
              Bool
              (contains q d y (list_append q tail ys))
              (bool_or (contains q d y tail) (contains q d y ys))
              True
              (contains_append q d y tail ys)
              (or_left (contains q d y tail) (contains q d y ys) xy)
      };
    False ↦
      match yb {
        True ↦ λxy. absurd xy;
        False ↦ λxy. rest xy
      }
  }

theorem contains_reverse
      (q : Type) (d : DecEq q) (x : q) (xs : List q)
    : Equal Bool (contains q d x xs) (contains q d x (DC.reverse q xs)) =
  contains_perm q d xs (DC.reverse q xs) (DC.reverse::perm q d.eq xs) x
```

## 5. Design notes

The graph does not carry a `Finite` certificate: the same adjacency may be
queried with different valid enumerations. No `DecEq` is required for `Graph`,
walks, cycles, or predicate reachability; it enters only when order predicates
compare and deduplicate vertices. The result is a tagged `Type` sum because
an order or cycle carries computationally relevant evidence, unlike an
`Omega`-sorted disjunction. Neither unrelated-vertex tie order nor a shortest
walk or simple cycle is prescribed. The finite pair scan considers potential
cycle edges; it does not duplicate reachability's fixed point. Walk
composition does not require finite evidence, and only a walk with a
checked first edge gives a strict ordering claim. Reversal preserves the
whole composed walk, not just its endpoints: a reversed two-part route cannot
be identified with a different shortcut route having the same endpoints. The
walk involution law states its equality at a matched graph representation;
clients with an open graph can transport along the graph law using a named
family rather than assuming data eta. An order restricted to fewer edges is
rebuilt from its projections, so its vertex list remains the input's by
conversion even for an open order.

## 6. References

- [Topological sorting](https://en.wikipedia.org/wiki/Topological_sorting) —
  Wikipedia; orientation to dependency order and cycle obstruction.
- [Reachability](https://en.wikipedia.org/wiki/Reachability) — Wikipedia;
  orientation to directed path existence.
- *Introduction to Algorithms* — Cormen, Leiserson, Rivest, and Stein;
  textbook context for graph walks and dependency order.

## 7. Trust & derivation

The behavioral contract is
[graphs §§1–27](../../../../spec/50-stdlib/62-graphs.md).
The [§1 seed](../../../../conformance/stdlib/graphs/seed-dependency.md)
covers the original graph and order behavior; the §2 seed covers the
cycle/order exclusion. The
[§3 seed](../../../../conformance/stdlib/graphs/seed-walk-composition-order.md)
checks two-edge walk composition, forward ordering, and the paired
reversed-order refusal. The
[§4 seed](../../../../conformance/stdlib/graphs/seed-walk-append-unit-assoc.md)
checks left unit, three positions of `WalkHere` in associativity, the
same-route control, and the other-route refusal in a package-owned test.
The [§5 seed](../../../../conformance/stdlib/graphs/seed-reachability-along-walk.md)
checks backwards transport of reachability along a real walk. The
[§6 seed](../../../../conformance/stdlib/graphs/seed-reachability-target-monotone.md)
checks a strict target widening and refuses the false converse on the same
chain. The
[§7 seed](../../../../conformance/stdlib/graphs/seed-reachability-graph-monotone.md)
adds one edge to the same chain and refuses the converse on the pair. The
[§8 seed](../../../../conformance/stdlib/graphs/seed-reachability-reverse.md)
checks graph and walk reversal on a directed chain. The
[§9 seed](../../../../conformance/stdlib/graphs/seed-walk-reverse-append.md)
is authored but has not been Ken-checked or officially conformance-run. The
[§11 seed](../../../../conformance/stdlib/graphs/seed-reachability-trans.md)
composes reachability through a middle vertex on a one-way chain and refuses
the reversed claim. The
[§12 seed](../../../../conformance/stdlib/graphs/seed-reachability-antisymmetric.md)
uses a one-way chain order to exclude backward reachability and refuses an
order on a two-cycle. The
[§13 seed](../../../../conformance/stdlib/graphs/seed-topo-order-edge-antitone.md)
removes a shortcut edge while keeping the ordered list and refuses inclusion
of an added backward edge. The §19
[seed](../../../../conformance/stdlib/graphs/seed-graph-union-reachable-absorb.md)
checks absorption with a proper subgraph, idempotence, and refusal when the
second graph adds an edge. The §20
[seed](../../../../conformance/stdlib/graphs/seed-graph-successor-append-union.md)
checks that an appended successor list has the union's edge, in both operand
orders, and that neither operand alone supplies the missing edge. The §21
[seed](../../../../conformance/stdlib/graphs/seed-topo-order-reverse.md)
checks the reversed vertex list on a one-way edge and refuses the original
list in the same proof form. The [§23 seed][edgeless-seed] is authored, not
officially conformance-run. It distinguishes an edgeless graph from a complete
graph on the same vertices and checks a start that already satisfies the
target. The [§24 seed][edge-equiv-seed] is authored, not officially
conformance-run. It applies the law to open meet graphs whose edges agree
by case analysis and refuses equal reachability from a one-way inclusion.
The [§26 seed][target-or-seed] splits an open disjunctive search and
refutes the corresponding conjunction on a one-edge graph. The
[§27 seed][target-constants-seed] checks generic clients of both
constant-target laws, the never-target open refusal, and swapped-constant
claims against closed loop-graph controls. The [§28 seed][union-swap-seed]
checks both directions in the union with the reverse, then refuses the same
swap on a one-way chain.

The public API exports six data families (`Graph`, `Walk`, `Cycle`,
`ReachWitness`, `TopoOrder`, `OrderOrCycle`) and eight
constructors (`MkGraph`, `WalkHere`, `WalkStep`, `MkCycle`, `MkReach`,
`MkTopoOrder`, `HasOrder`, `HasCycle`). Its twenty-four functions are `edge`,
`walk_append`, `graph_reachable`, `graph_find_walk`, `target_or`,
`target_never`, `target_always`, `graph_reverse`, `walk_reverse`, `graph_union`,
`graph_union_edge_cases`, `contains`, `before`, `no_duplicates`, `all_vertices`,
`all_edges_forward`,
`ordered_vertices`, `topo_order_edge_antitone`, `topo_order_reverse`,
`topo_order_union`, `dependency_order_or_cycle`, `order_found`,
`graph_from_successors`, and `successors_append`. Its one public constant is
`graph_edgeless`. Forty-eight kernel-checked theorems expose the laws, including
`dependency_finds_order`, `dependency_finds_cycle`,
`dependency_finds_order_edgeless`, the appended-list edge
equation, `topo_order_reverse_vertices`, `topo_order_union_vertices`,
`graph_reachable_edgeless`, `graph_reachable_edge_equiv`,
`graph_union_reachable_edgeless`, `graph_reachable_target_or`,
`graph_reachable_target_never`, `graph_reachable_target_always`, and
`graph_union_reachable_reverse_swap`. Every other helper is private to this
package.

| Reader task | Section |
|---|---|
| Find a graph path or decision | [Definition](#2-definition), [Using it](#3-using-it) |
| Reverse a graph, walk, or order | [Definition](#2-definition), [Laws & proofs](#4-laws--proofs) |
| Swap endpoints in the undirected view | [Laws & proofs](#4-laws--proofs) |
| Review order or cycle evidence | [Definition](#2-definition), [Laws & proofs](#4-laws--proofs) |
| Inspect search, proof and trust | [Laws & proofs](#4-laws--proofs), [Trust & derivation](#7-trust--derivation) |

The derivation uses the existing automata `reachable`/`find_word` and their
soundness/completeness laws, `Finite` coverage, and `Derived.sort` and its
sorted/permutation laws. The local graph encoding and all search and ordering
helpers are checked terms. The package adds no `Axiom`, primitive, foreign
binding, postulate or `trusted_base()` entry; this does not erase inherited
assumptions of imported providers. The existing graph seed and targeted
acceptance suite exercise the §1 behavior cases, generic law clients,
exact public ownership and the package-local trust delta. The separate
§3 package test root-loads walk composition and forward order, exercises the
§3 seed, and checks that their private proof dependency stays unimportable.
The §4 package test root-loads both walk laws, checks their generic public
types and zero local trust delta, and exercises the §4 seed's accepted and
refused clients. The §6 package test checks its complete accepted client,
including the independent reachability controls, and refuses the isolated
false converse. The §7 package test checks the accepted two-edge seed and
all nine graph-edge pairs before refusing the isolated graph-converse claim.
The §8 package test checks the four generic exports, flipped edge and walk
behavior, and reversed reachability on a three-vertex directed chain. The
§9 package test checks the premise-free generic law on arbitrary walks and
two different reversed routes with the same endpoints on a shortcut graph.
The §10 package test checks the graph and walk involution laws on generic
inputs and a closed directed chain, with their private proof helpers hidden
from imports. The §11 package test checks the generic transitivity law, a
reflexive client derived from public `graph_reachable_complete`, and the §11
seed's accepted and refused rows, with zero local trust delta. The §14
package test checks the generic successor-list exports and listed and unlisted
edges on a closed three-vertex client, including a false-edge refusal. The
union package test exercises the seven new generic exports, independent
closed reachability values, and both false-edge claims on a shared carrier.
The union-commutation package test checks the open law and both closed
operand orders, refuses the same-form claim that the union reaches only
where `g_only` does, and confirms both proof helpers remain private.
The union-grouping package test checks the open law and both closed groupings,
refuses the claim that the three-way union reaches only where
`graph_union g_only h_only` does, and confirms both regroup lemmas remain
private. The union-absorption package test applies both public laws to open
and closed graphs, compares exact trusted identities, and isolates the
added-edge inclusion refusal. The reverse-swap package test checks the open
law and both closed endpoint pairs on a directed chain, refuses swapping
without graph reversal,
and confirms the one-direction helper remains private. The successor-append
package test checks the open edge law, both operand orders and independent edge
values, refuses each operand-alone claim on a fresh accepted prefix, compares
exact trusted identities and keeps both proof helpers private. The edgeless
reachability package test checks the generic law and closed clients, refuses
the complete graph's result on the edgeless graph, and checks trusted
identity equality and the private helper's import boundary. The edge-equivalence
package test checks the generic law and the open seed row, refuses the
one-way-inclusion twin, and checks trusted identity equality. The edgeless
union package test checks the open right-unit law, left-unit conversion,
exact trusted identity equality, and refusal of the one-edge twin after
checking both independent reachability values. The disjunctive-target
package test checks the generic law and open seed application, refuses both
compute-only proofs and the conjunctive twin, and checks trusted identity
equality and `require_some`'s import boundary. The constant-target package
test checks both generic laws and the seed's accepted clients, refuses r1 at
its `Refl` token and r2/r3 inside their theorems, compares exact trusted
identities, and checks `require_some`'s import boundary. The symmetric-union
package test checks the generic law by selective import, compares exact
trusted identities, checks both endpoint decisions before and after joining
the chain with its reverse, and refuses the directed swap. The order-decision
package test checks the three exports and exact trusted identities, applies
both open laws, and distinguishes the order and cycle answers with closed
controls and refused twins. The §30 edgeless order-decision package test
checks the law by selective import, compares exact trusted identities and
checks `edgeless_walk_start`'s import boundary. It applies the law to open
evidence, shows by closed controls that the edgeless graph answers with an
order and the self-loop graph with a cycle, and refuses the self-loop
graph's order claim. These package tests stand in for neither official
conformance-runner execution nor CI, and do not establish execution of the §2
seed.

[edgeless-seed]: ../../../../conformance/stdlib/graphs/seed-reachability-edgeless.md
[edge-equiv-seed]: ../../../../conformance/stdlib/graphs/seed-reachability-edge-equiv.md
[target-or-seed]: ../../../../conformance/stdlib/graphs/seed-reachability-target-or.md
[target-constants-seed]: ../../../../conformance/stdlib/graphs/seed-reachability-constant-targets.md
[union-swap-seed]: ../../../../conformance/stdlib/graphs/seed-reachability-union-reverse-swap.md
