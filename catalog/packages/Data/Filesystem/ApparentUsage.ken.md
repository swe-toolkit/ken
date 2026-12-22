# Apparent disk usage

Total an ordered forest by byte size, with optional first-visit filtering.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A directory with no remaining bytes is different from a directory already
visited. The former still has a row; the latter and all of its children
are skipped. The distinction is made before any row is produced.

## Definition

`WalkFile` stands for any non-directory entry, including a symlink
recorded as a leaf. It contributes the size supplied by the caller.
`WalkDirectory` has no size field. The final recursive field of each
constructor is its next sibling; the top-level siblings are operands.
`first_visits` never inspects a path label. It records a fresh identity
before processing the children, shares the resulting state with the next
sibling, and does not visit the subtree of a seen directory.

```ken
import Algorithm.Graphs.Dependency (contains)

import Core.Classes.LawfulClasses (DecEq, IsTrue)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Numeric.Binary (BinNat, BinZero, bin_add, nat_of_bin)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Sums.Combinators (is_some)

pub data Walk p k =
  WalkEnd
  | WalkFile p BinNat (Option k) (Walk p k)
  | WalkDirectory p (Option k) (Walk p k) (Walk p k)

export WalkEnd, WalkFile, WalkDirectory

pub data WalkLine p = WalkRow Nat Bool BinNat p

export WalkRow

pub fn first_visits (p : Type) (k : Type) (d : DecEq k) (w : Walk p k) : Walk p k =
  kept_walk p k (visit_from p k d w (Nil k))

pub fn walk_total (p : Type) (k : Type) (w : Walk p k) : BinNat =
  match w {
    WalkEnd ↦ BinZero;
    WalkFile path size identity rest ↦ bin_add size (walk_total p k rest);
    WalkDirectory path identity children rest ↦
      bin_add (walk_total p k children) (walk_total p k rest)
  }

pub fn walk_lines (p : Type) (k : Type) (w : Walk p k) : List (WalkLine p) =
  walk_lines_at p k w Zero

pub fn walk_lines_at (p : Type) (k : Type) (w : Walk p k) (depth : Nat) : List (WalkLine p) =
  match w {
    WalkEnd ↦ Nil (WalkLine p);
    WalkFile path size identity rest ↦
      Cons (WalkLine p) (WalkRow p depth False size path) (walk_lines_at p k rest depth);
    WalkDirectory path identity children rest ↦
      list_append
        (WalkLine p)
        (walk_lines_at p k children (Suc depth))
        (Cons
          (WalkLine p)
          (WalkRow p depth True (walk_total p k children) path)
          (walk_lines_at p k rest depth))
  }

pub data WalkVisit p k = WalkVisited (Walk p k) (List k)

export WalkVisited

pub fn kept_walk (p : Type) (k : Type) (v : WalkVisit p k) : Walk p k =
  match v {
    WalkVisited w seen ↦ w
  }

pub fn kept_seen (p : Type) (k : Type) (v : WalkVisit p k) : List k =
  match v {
    WalkVisited w seen ↦ seen
  }

pub fn visit_from
      (p : Type) (k : Type) (d : DecEq k) (w : Walk p k) (seen : List k)
    : WalkVisit p k =
  match w {
    WalkEnd ↦ WalkVisited p k (WalkEnd p k) seen;
    WalkFile path size identity rest ↦
      pick_visit
        p
        k
        (walk_seen k d identity seen)
        (λunused. visit_from p k d rest seen)
        (λunused.
          keep_file p k path size identity (visit_from p k d rest (remember k identity seen)));
    WalkDirectory path identity children rest ↦
      pick_visit
        p
        k
        (walk_seen k d identity seen)
        (λunused. visit_from p k d rest seen)
        (λunused.
          let inner : WalkVisit p k =
            visit_from p k d children (remember k identity seen)
          in
            keep_directory
              p
              k
              path
              identity
              inner
              (visit_from p k d rest (kept_seen p k inner)))
  }

fn pick_visit
      (p : Type)
      (k : Type)
      (seen : Bool)
      (skip : Unit → WalkVisit p k)
      (keep : Unit → WalkVisit p k)
    : WalkVisit p k =
  match seen {
    True ↦ skip MkUnit;
    False ↦ keep MkUnit
  }

fn keep_file
      (p : Type) (k : Type) (path : p) (size : BinNat) (id : Option k) (tail : WalkVisit p k)
    : WalkVisit p k =
  WalkVisited p k (WalkFile p k path size id (kept_walk p k tail)) (kept_seen p k tail)

fn keep_directory
      (p : Type)
      (k : Type)
      (path : p)
      (id : Option k)
      (inner : WalkVisit p k)
      (tail : WalkVisit p k)
    : WalkVisit p k =
  WalkVisited
    p
    k
    (WalkDirectory p k path id (kept_walk p k inner) (kept_walk p k tail))
    (kept_seen p k tail)

pub fn walk_seen (k : Type) (d : DecEq k) (id : Option k) (seen : List k) : Bool =
  match id {
    None ↦ False;
    Some key ↦ contains k d key seen
  }

pub fn remember (k : Type) (id : Option k) (seen : List k) : List k =
  match id {
    None ↦ seen;
    Some key ↦ Cons k key seen
  }

pub fn walk_check
      (p : Type) (k : Type) (d : DecEq k) (w : Walk p k) (seen : List k)
    : Option (List k) =
  match w {
    WalkEnd ↦ checked k seen;
    WalkFile path size id rest ↦
      pick_check
        k
        (walk_seen k d id seen)
        (λunused. walk_check p k d rest (remember k id seen));
    WalkDirectory path id children rest ↦
      pick_check
        k
        (walk_seen k d id seen)
        (λunused.
          check_then
            k
            (walk_check p k d children (remember k id seen))
            (λnext. walk_check p k d rest next))
  }

fn pick_check (k : Type) (hit : Bool) (fresh : Unit → Option (List k)) : Option (List k) =
  match hit {
    True ↦ duplicate k MkUnit;
    False ↦ fresh MkUnit
  }

fn check_then
      (k : Type) (first : Option (List k)) (next : List k → Option (List k))
    : Option (List k) =
  match first {
    None ↦ duplicate k MkUnit;
    Some seen ↦ next seen
  }

pub fn checked (k : Type) (seen : List k) : Option (List k) = Some (List k) seen

fn duplicate (k : Type) (u : Unit) : Option (List k) = None (List k)

pub fn walk_distinct (p : Type) (k : Type) (d : DecEq k) (w : Walk p k) : Bool =
  is_some (List k) (walk_check p k d w (Nil k))

pub fn walk_nat_sum (p : Type) (k : Type) (w : Walk p k) : Nat =
  match w {
    WalkEnd ↦ Zero;
    WalkFile path size id rest ↦ add (nat_of_bin size) (walk_nat_sum p k rest);
    WalkDirectory path id children rest ↦
      add (walk_nat_sum p k children) (walk_nat_sum p k rest)
  }

pub fn operand_line_total (p : Type) (rows : List (WalkLine p)) : BinNat =
  match rows {
    Nil ↦ BinZero;
    Cons row rest ↦
      match row {
        WalkRow depth directory total path ↦
          match depth {
            Zero ↦ bin_add total (operand_line_total p rest);
            Suc more ↦ operand_line_total p rest
          }
      }
  }
```

## Using it

An already walked file contributes five bytes. A caller can pass a total
within the [§89][human] domain directly to `human_size`.

```ken example
import Data.Numeric.Binary (bin_of_digits)

const sample_walk : Walk Bytes Int =
  WalkFile Bytes Int b"file" (bin_of_digits (bytes_to_list b"5")) (None Int) (WalkEnd Bytes Int)

const sample_total : BinNat = walk_total Bytes Int sample_walk
```

## Laws & proofs

The [Completion laws in §91][completion] separate first visits from
reporting. The four equations for leaves and directories cover both
identity decisions. On a directory's first visit the children receive
its recorded identity, and their final state reaches the next sibling.

```ken
pub theorem walk_skip_file
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (size : BinNat)
      (id : Option k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) True)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkFile p k path size id rest) seen)
        (visit_from p k d rest seen) =
  cong
    Bool
    (WalkVisit p k)
    (walk_seen k d id seen)
    True
    (λhit.
      pick_visit
        p
        k
        hit
        (λunused. visit_from p k d rest seen)
        (λunused. keep_file p k path size id (visit_from p k d rest (remember k id seen))))
    known

pub theorem walk_keep_file
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (size : BinNat)
      (id : Option k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) False)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkFile p k path size id rest) seen)
        ((keep_file p k path size id (visit_from p k d rest (remember k id seen)))) =
  cong
    Bool
    (WalkVisit p k)
    (walk_seen k d id seen)
    False
    (λhit.
      pick_visit
        p
        k
        hit
        (λunused. visit_from p k d rest seen)
        (λunused. keep_file p k path size id (visit_from p k d rest (remember k id seen))))
    known

pub theorem walk_skip_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) True)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkDirectory p k path id children rest) seen)
        (visit_from p k d rest seen) =
  cong
    Bool
    (WalkVisit p k)
    (walk_seen k d id seen)
    True
    (λhit.
      pick_visit
        p
        k
        hit
        (λunused. visit_from p k d rest seen)
        (λunused.
          let inner : WalkVisit p k =
            visit_from p k d children (remember k id seen)
          in
            keep_directory p k path id inner (visit_from p k d rest (kept_seen p k inner))))
    known

fn keep_from_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
    : WalkVisit p k =
  let inner : WalkVisit p k =
    visit_from p k d children (remember k id seen)
  in
    keep_directory p k path id inner (visit_from p k d rest (kept_seen p k inner))

pub theorem walk_keep_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
      (known : Equal Bool (walk_seen k d id seen) False)
    : Equal
        (WalkVisit p k)
        (visit_from p k d (WalkDirectory p k path id children rest) seen)
        ((keep_from_directory p k d path id children rest seen)) =
  cong
    Bool
    (WalkVisit p k)
    (walk_seen k d id seen)
    False
    (λhit.
      pick_visit
        p
        k
        hit
        (λunused. visit_from p k d rest seen)
        (λunused.
          let inner : WalkVisit p k =
            visit_from p k d children (remember k id seen)
          in
            keep_directory p k path id inner (visit_from p k d rest (kept_seen p k inner))))
    known
```

`walk_check` validates without pruning: it rejects a repeat and otherwise
returns the final seen state. Induction on the input shows that it accepts
the filtered result with the same seen state. Conversely, a successful
check implies that the filter preserves the input forest and the seen
state. Neither law defines distinctness as a fixed point of the filter.

```ken
fn check_visit (p : Type) (k : Type) (d : DecEq k) (seen : List k) (v : WalkVisit p k) : Omega =
  Equal
    (Option (List k))
    (walk_check p k d (kept_walk p k v) seen)
    (checked k (kept_seen p k v))

theorem check_continue
      (k : Type)
      (c : Option (List k))
      (seen : List k)
      (end : List k)
      (f : List k → Option (List k))
      (here : Equal (Option (List k)) c (checked k seen))
      (later : Equal (Option (List k)) (f seen) (checked k end))
    : Equal (Option (List k)) (check_then k c f) (checked k end) =
  trans
    (Option (List k))
    (check_then k c f)
    (f seen)
    (checked k end)
    (cong (Option (List k)) (Option (List k)) c (checked k seen) (λr. check_then k r f) here)
    later

theorem check_fresh
      (k : Type)
      (b : Bool)
      (f : Unit → Option (List k))
      (end : List k)
      (fresh : Equal Bool b False)
      (check : Equal (Option (List k)) (f MkUnit) (checked k end))
    : Equal (Option (List k)) (pick_check k b f) (checked k end) =
  trans
    (Option (List k))
    (pick_check k b f)
    (f MkUnit)
    (checked k end)
    (cong Bool (Option (List k)) b False (λflag. pick_check k flag f) fresh)
    check

theorem distinct_file
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (size : BinNat)
      (id : Option k)
      (rest : Walk p k)
      (seen : List k)
      (on_rest : (s : List k) → check_visit p k d s (visit_from p k d rest s))
      (hit : Bool)
    : Equal Bool (walk_seen k d id seen) hit
      → check_visit p k d seen (visit_from p k d (WalkFile p k path size id rest) seen) =
  match hit {
    True ↦
      λknown.
        J
          (λv _. check_visit p k d seen v)
          (on_rest seen)
          (sym
            (WalkVisit p k)
            (visit_from p k d (WalkFile p k path size id rest) seen)
            (visit_from p k d rest seen)
            (walk_skip_file p k d path size id rest seen known));
    False ↦
      λfresh.
        let
          start : List k = remember k id seen;
          tail : WalkVisit p k = visit_from p k d rest start
        in
          J
            (λv _. check_visit p k d seen v)
            (check_fresh
              k
              (walk_seen k d id seen)
              (λunused. walk_check p k d (kept_walk p k tail) start)
              (kept_seen p k tail)
              fresh
              (on_rest start))
            (sym
              (WalkVisit p k)
              (visit_from p k d (WalkFile p k path size id rest) seen)
              (keep_file p k path size id tail)
              (walk_keep_file p k d path size id rest seen fresh))
  }

theorem distinct_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
      (on_children : (s : List k) → check_visit p k d s (visit_from p k d children s))
      (on_rest : (s : List k) → check_visit p k d s (visit_from p k d rest s))
      (hit : Bool)
    : Equal Bool (walk_seen k d id seen) hit
      → check_visit p k d seen
        (visit_from p k d (WalkDirectory p k path id children rest) seen) =
  match hit {
    True ↦
      λknown.
        J
          (λv _. check_visit p k d seen v)
          (on_rest seen)
          (sym
            (WalkVisit p k)
            (visit_from p k d (WalkDirectory p k path id children rest) seen)
            (visit_from p k d rest seen)
            (walk_skip_directory p k d path id children rest seen known));
    False ↦
      λfresh.
        let
          start : List k = remember k id seen;
          inner : WalkVisit p k = visit_from p k d children start;
          next : List k = kept_seen p k inner;
          tail : WalkVisit p k = visit_from p k d rest next;
          child_check : Option (List k) = walk_check p k d (kept_walk p k inner) start;
          later : List k → Option (List k) = λs. walk_check p k d (kept_walk p k tail) s
        in
          J
            (λv _. check_visit p k d seen v)
            (check_fresh
              k
              (walk_seen k d id seen)
              (λunused. check_then k child_check later)
              (kept_seen p k tail)
              fresh
              (check_continue
                k
                child_check
                next
                (kept_seen p k tail)
                later
                (on_children start)
                (on_rest next)))
            (sym
              (WalkVisit p k)
              (visit_from p k d (WalkDirectory p k path id children rest) seen)
              (keep_directory p k path id inner tail)
              (walk_keep_directory p k d path id children rest seen fresh))
  }

theorem walk_prune_check
      (p : Type) (k : Type) (d : DecEq k) (w : Walk p k)
    : (seen : List k) → check_visit p k d seen (visit_from p k d w seen) =
  match w {
    WalkEnd ↦ λseen. Refl;
    WalkFile path size id rest ↦
      λseen.
        distinct_file
          p
          k
          d
          path
          size
          id
          rest
          seen
          (walk_prune_check p k d rest)
          (walk_seen k d id seen)
          Refl;
    WalkDirectory path id children rest ↦
      λseen.
        distinct_directory
          p
          k
          d
          path
          id
          children
          rest
          seen
          (walk_prune_check p k d children)
          (walk_prune_check p k d rest)
          (walk_seen k d id seen)
          Refl
  }

pub theorem walk_first_visits_distinct
      (p : Type) (k : Type) (d : DecEq k) (w : Walk p k)
    : IsTrue (walk_distinct p k d (first_visits p k d w)) =
  let
    start : List k = Nil k;
    v : WalkVisit p k = visit_from p k d w start
  in
    cong
      (Option (List k))
      Bool
      (walk_check p k d (kept_walk p k v) start)
      (checked k (kept_seen p k v))
      (is_some (List k))
      (walk_prune_check p k d w start)

theorem check_choose
      (k : Type)
      (b : Bool)
      (flag : Bool)
      (f : Unit → Option (List k))
      (known : Equal Bool b flag)
    : Equal (Option (List k)) (pick_check k b f) (pick_check k flag f) =
  cong Bool (Option (List k)) b flag (λchoice. pick_check k choice f) known

theorem checked_not_duplicate
      (k : Type)
      (r : Option (List k))
      (end : List k)
      (failed : Equal (Option (List k)) r (duplicate k MkUnit))
      (passed : Equal (Option (List k)) r (checked k end))
    : Bottom =
  let no : Option (List k) =
    duplicate k MkUnit
  in
    cong
      (Option (List k))
      Bool
      no
      (checked k end)
      (is_some (List k))
      (trans (Option (List k)) no r (checked k end) (sym (Option (List k)) r no failed) passed)

theorem fixed_file
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (size : BinNat)
      (id : Option k)
      (rest : Walk p k)
      (seen : List k)
      (end : List k)
      (on_rest : (s : List k)
        → (t : List k)
        → Equal
        (Option (List k))
        (walk_check p k d rest s)
        (checked k t)
        → Equal
        (WalkVisit p k)
        (visit_from p k d rest s)
        (WalkVisited p k rest t))
      (hit : Bool)
    : Equal Bool (walk_seen k d id seen) hit
      → Equal
        (Option (List k))
        (walk_check p k d (WalkFile p k path size id rest) seen)
        (checked k end)
      → Equal
        (WalkVisit p k)
        (visit_from p k d (WalkFile p k path size id rest) seen)
        (WalkVisited p k (WalkFile p k path size id rest) end) =
  match hit {
    True ↦
      λknown.
        λvalid.
          let
            tail : Unit → Option (List k) = λunused. walk_check p k d rest (remember k id seen);
            flag : Bool = walk_seen k d id seen
          in
            absurd
              (checked_not_duplicate
                k
                (pick_check k flag tail)
                end
                (check_choose k flag True tail known)
                valid);
    False ↦
      λfresh.
        λvalid.
          let
            start : List k = remember k id seen;
            tail : Unit → Option (List k) = λunused. walk_check p k d rest start;
            flag : Bool = walk_seen k d id seen;
            verdict : Option (List k) = pick_check k flag tail;
            actual : WalkVisit p k = visit_from p k d rest start;
            wanted : WalkVisit p k = WalkVisited p k rest end;
            advance : Equal (Option (List k)) (tail MkUnit) (checked k end) =
              trans
                (Option (List k))
                (tail MkUnit)
                verdict
                (checked k end)
                (sym
                  (Option (List k))
                  verdict
                  (tail MkUnit)
                  (check_choose k flag False tail fresh))
                valid
          in
            trans
              (WalkVisit p k)
              (visit_from p k d (WalkFile p k path size id rest) seen)
              (keep_file p k path size id actual)
              (keep_file p k path size id wanted)
              (walk_keep_file p k d path size id rest seen fresh)
              (cong
                (WalkVisit p k)
                (WalkVisit p k)
                actual
                wanted
                (keep_file p k path size id)
                (on_rest start end advance))
  }

fn visits_fit (p : Type) (k : Type) (d : DecEq k) (w : Walk p k) : Omega =
  (seen : List k)
    → (end : List k)
    → Equal
    (Option (List k))
    (walk_check p k d w seen)
    (checked k end)
    → Equal
    (WalkVisit p k)
    (visit_from p k d w seen)
    (WalkVisited p k w end)

theorem fixed_whole_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
      (end : List k)
      (on_children : visits_fit p k d children)
      (on_rest : visits_fit p k d rest)
      (answer : Option (List k))
    : Equal (Option (List k)) (walk_check p k d children (remember k id seen)) answer
      → Equal (Option (List k)) (check_then k answer (walk_check p k d rest)) (checked k end)
      → Equal
        (WalkVisit p k)
        (keep_from_directory p k d path id children rest seen)
        (WalkVisited p k (WalkDirectory p k path id children rest) end) =
  match answer {
    None ↦
      λchild_eq. λvalid. absurd (checked_not_duplicate k (duplicate k MkUnit) end Proved valid);
    Some next ↦
      λchild_eq.
        λvalid.
          let
            start : List k = remember k id seen;
            inner : WalkVisit p k = visit_from p k d children start;
            child : WalkVisit p k = WalkVisited p k children next;
            tail : WalkVisit p k = visit_from p k d rest next;
            wanted : WalkVisit p k = WalkVisited p k rest end
          in
            trans
              (WalkVisit p k)
              (keep_from_directory p k d path id children rest seen)
              (keep_directory p k path id child tail)
              (keep_directory p k path id child wanted)
              (cong
                (WalkVisit p k)
                (WalkVisit p k)
                inner
                child
                (λverdict.
                  keep_directory
                    p
                    k
                    path
                    id
                    verdict
                    (visit_from p k d rest (kept_seen p k verdict)))
                (on_children start next child_eq))
              (cong
                (WalkVisit p k)
                (WalkVisit p k)
                tail
                wanted
                (keep_directory p k path id child)
                (on_rest next end valid))
  }

theorem fixed_directory
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (seen : List k)
      (end : List k)
      (on_children : visits_fit p k d children)
      (on_rest : visits_fit p k d rest)
      (hit : Bool)
    : Equal Bool (walk_seen k d id seen) hit
      → Equal
        (Option (List k))
        (walk_check p k d (WalkDirectory p k path id children rest) seen)
        (checked k end)
      → Equal
        (WalkVisit p k)
        (visit_from p k d (WalkDirectory p k path id children rest) seen)
        (WalkVisited p k (WalkDirectory p k path id children rest) end) =
  match hit {
    True ↦
      λknown.
        λvalid.
          let
            step : Unit → Option (List k) =
              λunused.
                check_then
                  k
                  (walk_check p k d children (remember k id seen))
                  (walk_check p k d rest);
            flag : Bool = walk_seen k d id seen
          in
            absurd
              (checked_not_duplicate
                k
                (pick_check k flag step)
                end
                (check_choose k flag True step known)
                valid);
    False ↦
      λfresh.
        λvalid.
          let
            entry : Walk p k = WalkDirectory p k path id children rest;
            answer : Option (List k) = walk_check p k d children (remember k id seen);
            step : Unit → Option (List k) =
              λunused. check_then k answer (walk_check p k d rest);
            flag : Bool = walk_seen k d id seen;
            verdict : Option (List k) = pick_check k flag step;
            advance : Equal (Option (List k)) (step MkUnit) (checked k end) =
              trans
                (Option (List k))
                (step MkUnit)
                verdict
                (checked k end)
                (sym
                  (Option (List k))
                  verdict
                  (step MkUnit)
                  (check_choose k flag False step fresh))
                valid
          in
            trans
              (WalkVisit p k)
              (visit_from p k d entry seen)
              (keep_from_directory p k d path id children rest seen)
              (WalkVisited p k entry end)
              (walk_keep_directory p k d path id children rest seen fresh)
              (fixed_whole_directory
                p
                k
                d
                path
                id
                children
                rest
                seen
                end
                on_children
                on_rest
                (walk_check p k d children (remember k id seen))
                Refl
                advance)
  }

fn checked_seen (k : Type) (r : Option (List k)) : List k =
  match r {
    None ↦ Nil k;
    Some seen ↦ seen
  }

theorem fixed_checked_walk
      (p : Type) (k : Type) (d : DecEq k) (w : Walk p k)
    : visits_fit p k d w =
  match w {
    WalkEnd ↦
      λseen.
        λend.
          λvalid.
            cong
              (Option (List k))
              (WalkVisit p k)
              (checked k seen)
              (checked k end)
              (λr. WalkVisited p k (WalkEnd p k) (checked_seen k r))
              valid;
    WalkFile path size id rest ↦
      λseen.
        λend.
          fixed_file
            p
            k
            d
            path
            size
            id
            rest
            seen
            end
            (fixed_checked_walk p k d rest)
            (walk_seen k d id seen)
            Refl;
    WalkDirectory path id children rest ↦
      λseen.
        λend.
          fixed_directory
            p
            k
            d
            path
            id
            children
            rest
            seen
            end
            (fixed_checked_walk p k d children)
            (fixed_checked_walk p k d rest)
            (walk_seen k d id seen)
            Refl
  }

theorem fixed_from_pass
      (p : Type) (k : Type) (d : DecEq k) (w : Walk p k) (r : Option (List k))
    : Equal (Option (List k)) (walk_check p k d w (Nil k)) r
      → IsTrue (is_some (List k) r)
      → Equal (Walk p k) (first_visits p k d w) w =
  match r {
    None ↦ λchecked_result. λimpossible. absurd impossible;
    Some end ↦
      λchecked_result.
        λpassed.
          cong
            (WalkVisit p k)
            (Walk p k)
            (visit_from p k d w (Nil k))
            (WalkVisited p k w end)
            (kept_walk p k)
            (fixed_checked_walk p k d w (Nil k) end checked_result)
  }

pub theorem walk_first_visits_fixed
      (p : Type)
      (k : Type)
      (d : DecEq k)
      (w : Walk p k)
      (distinct : IsTrue (walk_distinct p k d w))
    : Equal (Walk p k) (first_visits p k d w) w =
  fixed_from_pass p k d w (walk_check p k d w (Nil k)) Refl distinct
```

The postorder equation identifies the directory row's child total. The
operand-sum proof shows that deeper rows never contribute a second time.
Binary addition's value law connects the result to the `Nat` sum.

```ken
pub theorem walk_directory_line
      (p : Type)
      (k : Type)
      (path : p)
      (id : Option k)
      (children : Walk p k)
      (rest : Walk p k)
      (depth : Nat)
    : Equal
        (List (WalkLine p))
        (walk_lines_at p k (WalkDirectory p k path id children rest) depth)
        (list_append
          (WalkLine p)
          (walk_lines_at p k children (Suc depth))
          (Cons
            (WalkLine p)
            (WalkRow p depth True (walk_total p k children) path)
            (walk_lines_at p k rest depth))) =
  Refl

theorem deep_lines_outside_sum
      (p : Type) (k : Type) (w : Walk p k)
    : (depth : Nat)
      → (suffix : List (WalkLine p))
      → Equal BinNat
        (operand_line_total
          p
          (list_append (WalkLine p) (walk_lines_at p k w (Suc depth)) suffix))
        (operand_line_total p suffix) =
  match w {
    WalkEnd ↦ λdepth. λsuffix. Refl;
    WalkFile path size id rest ↦ λdepth. λsuffix. deep_lines_outside_sum p k rest depth suffix;
    WalkDirectory path id children rest ↦
      λdepth.
        λsuffix.
          let
            row : WalkLine p = WalkRow p (Suc depth) True (walk_total p k children) path;
            before : List (WalkLine p) = walk_lines_at p k children (Suc (Suc depth));
            after : List (WalkLine p) = walk_lines_at p k rest (Suc depth);
            tail : List (WalkLine p) = Cons (WalkLine p) row after;
            combined : List (WalkLine p) = list_append (WalkLine p) tail suffix;
            left : List (WalkLine p) = list_append (WalkLine p) before combined;
            right : List (WalkLine p) =
              list_append (WalkLine p) (list_append (WalkLine p) before tail) suffix
          in
            trans
              BinNat
              (operand_line_total p right)
              (operand_line_total p left)
              (operand_line_total p suffix)
              (cong
                (List (WalkLine p))
                BinNat
                right
                left
                (operand_line_total p)
                ((proof assoc for list_append) (WalkLine p) before tail suffix))
              (trans
                BinNat
                (operand_line_total p left)
                (operand_line_total p combined)
                (operand_line_total p suffix)
                (deep_lines_outside_sum p k children (Suc depth) combined)
                (deep_lines_outside_sum p k rest depth suffix))
  }

pub theorem walk_operand_sum
      (p : Type) (k : Type) (w : Walk p k)
    : Equal BinNat (operand_line_total p (walk_lines p k w)) (walk_total p k w) =
  match w {
    WalkEnd ↦ Proved;
    WalkFile path size id rest ↦
      cong
        BinNat
        BinNat
        (operand_line_total p (walk_lines p k rest))
        (walk_total p k rest)
        (bin_add size)
        (walk_operand_sum p k rest);
    WalkDirectory path id children rest ↦
      let
        row : WalkLine p = WalkRow p Zero True (walk_total p k children) path;
        suffix : List (WalkLine p) = Cons (WalkLine p) row (walk_lines p k rest)
      in
        trans
          BinNat
          (operand_line_total
            p
            (list_append (WalkLine p) (walk_lines_at p k children (Suc Zero)) suffix))
          (operand_line_total p suffix)
          (bin_add (walk_total p k children) (walk_total p k rest))
          (deep_lines_outside_sum p k children Zero suffix)
          (cong
            BinNat
            BinNat
            (operand_line_total p (walk_lines p k rest))
            (walk_total p k rest)
            (bin_add (walk_total p k children))
            (walk_operand_sum p k rest))
  }

pub theorem walk_total_meaning
      (p : Type) (k : Type) (w : Walk p k)
    : Equal Nat (nat_of_bin (walk_total p k w)) (walk_nat_sum p k w) =
  match w {
    WalkEnd ↦ Proved;
    WalkFile path size id rest ↦
      let
        b : BinNat = walk_total p k rest;
        a : Nat = nat_of_bin size;
        n : Nat = nat_of_bin b;
        m : Nat = walk_nat_sum p k rest
      in
        trans
          Nat
          (nat_of_bin (bin_add size b))
          (add a n)
          (add a m)
          ((proof value for bin_add) size b)
          (cong Nat Nat n m (add a) (walk_total_meaning p k rest));
    WalkDirectory path id children rest ↦
      let
        c : BinNat = walk_total p k children;
        r : BinNat = walk_total p k rest;
        a : Nat = nat_of_bin c;
        b : Nat = nat_of_bin r;
        x : Nat = walk_nat_sum p k children;
        y : Nat = walk_nat_sum p k rest
      in
        trans
          Nat
          (nat_of_bin (bin_add c r))
          (add a b)
          (add x y)
          ((proof value for bin_add) c r)
          (trans
            Nat
            (add a b)
            (add x b)
            (add x y)
            (cong Nat Nat a x (λn. add n b) (walk_total_meaning p k children))
            (cong Nat Nat b y (add x) (walk_total_meaning p k rest)))
  }
```

## Design notes

A missing identity always allows a visit and never changes the seen state
at that entry. This is Ken's choice; there is no GNU oracle row for
missing identity. It can count bytes twice, but does not hide an entry
because its key is missing.

A filesystem client uses device major, device minor and inode as its key.
It supplies the equality dictionary and prepares its own path labels.
Filter the walk before producing totals and lines to collapse duplicates;
pass the original walk to count every link. This package does not parse
options, format output, or perform filesystem operations.

The seen list takes worst-case quadratic membership work in the number
of entries, assuming constant-cost key comparisons. Postorder assembly
copies child row lists and recomputes child totals; on a deep chain those
traversals can also be quadratic. Sizes stay binary at run time;
`walk_nat_sum` is a proof view, not a report-time computation.

## References

- [Apparent disk usage][contract] — the Ken contract for walk aggregation.
- [Binary natural numbers][binary] — the size carrier and arithmetic.
- [Human-readable size scaling][human] — formatting bounded binary totals.

[contract]: ../../../../spec/50-stdlib/91-apparent-usage.md
[completion]: ../../../../spec/50-stdlib/91-apparent-usage.md#4-completion-laws
[binary]: ../../../../spec/50-stdlib/90-binary-naturals.md
[human]: ../../../../spec/50-stdlib/89-human-size.md

## Trust & derivation

The laws use the supplied `DecEq` dictionary, kernel-checked binary
addition and list operations, and equality transport. The package adds
no postulate, primitive, or host call. The client's identity choice and
the truth of its walked input are outside these proofs.
