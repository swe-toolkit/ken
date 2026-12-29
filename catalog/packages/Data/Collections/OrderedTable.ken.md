# Ordered table

A table from keys to values that stays fast. Insertion, look-up and removal
each compare one key per level of a tree, and the number of levels grows with
the logarithm of the number of entries, whatever the order of the insertions.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A service that remembers a value for each key needs a table. A list of pairs
is correct but slow: every look-up walks it from the front. A plain search
tree is fast only when the keys arrive in a random order. Dates and counters
arrive sorted, and then each new key goes below the last one and the tree is a
list again.

This table keeps its tree balanced: at every node the two sides differ in
depth by one level at most. A tree of 16,000 entries has at most 27 levels.
The balance, the order of the keys and the answers of a look-up are proved,
and the laws hold for every table that a program can build.

## 2. Definition

### The table and its operations

`OrderedTable k v leq` is a table with keys in `k` and values in `v`, in the
order `leq`. Its one constructor pairs a tree with the evidence that the tree
is `Valid`: its keys are in order and its two sides are balanced everywhere.
The constructor is private, so every table is valid, and no law below asks for
a premise about the table.

The order is part of the type. A table built with one order cannot be searched
with another.

Each operation takes the order as a dictionary `d : Ord k`. `insert` replaces
the value when the key is present. `update` computes the new value from the one
that the key had, or from `None`, and walks the tree once where a look-up and an
insertion would walk it twice. `delete` leaves the table as it is when the key is
absent. `to_list` gives the entries with ascending keys. `size` counts
the entries, and `depth` counts the levels of the tree. All operations return
new values and leave their arguments usable.

```ken
import Core.Classes.LawfulClasses
  (IsTrue, Ord, bool_false_of_not_true, bool_or, leq_nat, ord_leq_at)

import Core.Logic.Conjunction (And)

import Core.Logic.Not (Not)

import Core.Logic.OrdResult (OrdResult, Lt, Eq, Gt)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (max, leq_nat_add_mono)

pub data OrderedTable (k : Type) (v : Type) (leq : k → k → Bool) : Type where {
  MkOrderedTable : (tree : Tree k v) → Valid k v leq tree → OrderedTable k v leq
}

pub fn empty (k : Type) (v : Type) (d : Ord k) : OrderedTable k v (ord_leq_at k d) =
  MkOrderedTable k v (ord_leq_at k d) (Leaf k v) (Proved, Proved)

pub fn insert
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (t : OrderedTable k v (ord_leq_at k d))
    : OrderedTable k v (ord_leq_at k d) =
  match t {
    MkOrderedTable tree valid ↦
      MkOrderedTable
        k
        v
        (ord_leq_at k d)
        (settled k v (put k v (λa b. d.leq a b) key val tree))
        (put_valid k v d key val tree valid)
  }

pub fn update
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (change : Option v → v)
      (t : OrderedTable k v (ord_leq_at k d))
    : OrderedTable k v (ord_leq_at k d) =
  match t {
    MkOrderedTable tree valid ↦
      MkOrderedTable
        k
        v
        (ord_leq_at k d)
        (settled k v (alter k v (λa b. d.leq a b) key change tree))
        (J
          (λs _. Valid k v (ord_leq_at k d) (settled k v s))
          (put_valid k v d key (change (search k v (ord_leq_at k d) key tree)) tree valid)
          (sym
            (Resized k v)
            (alter k v (ord_leq_at k d) key change tree)
            (put k v (ord_leq_at k d) key (change (search k v (ord_leq_at k d) key tree)) tree)
            (alter_is_put k v (ord_leq_at k d) key change tree)))
  }

pub fn delete
      (k : Type) (v : Type) (d : Ord k) (key : k) (t : OrderedTable k v (ord_leq_at k d))
    : OrderedTable k v (ord_leq_at k d) =
  match t {
    MkOrderedTable tree valid ↦
      MkOrderedTable
        k
        v
        (ord_leq_at k d)
        (settled k v (remove k v (λa b. d.leq a b) key tree))
        (remove_valid k v d key tree valid)
  }

pub fn lookup
      (k : Type) (v : Type) (d : Ord k) (key : k) (t : OrderedTable k v (ord_leq_at k d))
    : Option v =
  match t {
    MkOrderedTable tree _ ↦ search k v (λa b. d.leq a b) key tree
  }

pub fn to_list
      (k : Type) (v : Type) (d : Ord k) (t : OrderedTable k v (ord_leq_at k d))
    : List (Pair k v) =
  match t {
    MkOrderedTable tree _ ↦ entries k v tree
  }

pub fn size (k : Type) (v : Type) (d : Ord k) (t : OrderedTable k v (ord_leq_at k d)) : Nat =
  match t {
    MkOrderedTable tree _ ↦ tree_size k v tree
  }

pub fn depth (k : Type) (v : Type) (d : Ord k) (t : OrderedTable k v (ord_leq_at k d)) : Nat =
  match t {
    MkOrderedTable tree _ ↦ tree_depth k v tree
  }
```

### The tree

A `Node` holds an entry between two subtrees, with a `Mark` that says which
side is one level deeper: `LeftHigh`, `Level` or `RightHigh`. The mark is all
that rebalancing needs, so no depth is stored and no number is compared.

`side leq a b` compares two keys with at most two calls of `leq`: `Lt` when `a`
comes first, `Eq` when each is below or equal to the other, `Gt` when `b` comes
first.

```ken
data Mark = LeftHigh | Level | RightHigh

data Tree k v = Leaf | Node Mark (Tree k v) k v (Tree k v)

fn side (k : Type) (leq : k → k → Bool) (a : k) (b : k) : OrdResult =
  match leq a b {
    True ↦
      match leq b a {
        True ↦ Eq;
        False ↦ Lt
      };
    False ↦ Gt
  }

fn search (k : Type) (v : Type) (leq : k → k → Bool) (key : k) (t : Tree k v) : Option v =
  match t {
    Leaf ↦ None v;
    Node _ l k2 v2 r ↦
      match side k leq key k2 {
        Lt ↦ search k v leq key l;
        Eq ↦ Some v v2;
        Gt ↦ search k v leq key r
      }
  }

fn entries (k : Type) (v : Type) (t : Tree k v) : Entries k v =
  match t {
    Leaf ↦ Nil (Pair k v);
    Node _ l key val r ↦
      list_append
        (Pair k v)
        (entries k v l)
        (Cons (Pair k v) (mk_pair k v key val) (entries k v r))
  }

fn tree_size (k : Type) (v : Type) (t : Tree k v) : Nat =
  match t {
    Leaf ↦ Zero;
    Node _ l _ _ r ↦ Suc (add (tree_size k v l) (tree_size k v r))
  }

fn tree_depth (k : Type) (v : Type) (t : Tree k v) : Nat =
  match t {
    Leaf ↦ Zero;
    Node _ l _ _ r ↦ Suc (max (tree_depth k v l) (tree_depth k v r))
  }
```

### Rebalancing

An operation changes the depth of a subtree by one level at most, and its
caller must know whether it did. A `Resized` tree says so. After an insertion,
`Low` means that the depth is unchanged and `High` that it is one more. After a
removal, `High` means that the depth is unchanged and `Low` that it is one less.

`rotate_right` receives a left side that is two levels deeper than the right
one and moves entries across. The usual rotation lifts the left child. When the
left child leans to the right, its right child is lifted instead, and its two
subtrees are shared between the new sides. The two marks then follow from the
lifted node's own mark. `rotate_left` is the mirror image. The branches for a
missing child cannot occur in a balanced tree; they return the node unchanged.

```ken
data Resized k v = Low (Tree k v) | High (Tree k v)

fn settled (k : Type) (v : Type) (s : Resized k v) : Tree k v =
  match s {
    Low t ↦ t;
    High t ↦ t
  }

fn mark_left (inner : Mark) : Mark =
  match inner {
    LeftHigh ↦ Level;
    Level ↦ Level;
    RightHigh ↦ LeftHigh
  }

fn mark_right (inner : Mark) : Mark =
  match inner {
    LeftHigh ↦ RightHigh;
    Level ↦ Level;
    RightHigh ↦ Level
  }

fn rotate_right
      (k : Type) (v : Type) (l : Tree k v) (key : k) (val : v) (r : Tree k v)
    : Resized k v =
  match l {
    Leaf ↦ Low k v (Node k v LeftHigh l key val r);
    Node m ll lk lv lr ↦
      match m {
        LeftHigh ↦ Low k v (Node k v Level ll lk lv (Node k v Level lr key val r));
        Level ↦ High k v (Node k v RightHigh ll lk lv (Node k v LeftHigh lr key val r));
        RightHigh ↦
          match lr {
            Leaf ↦ Low k v (Node k v LeftHigh l key val r);
            Node inner a mk mv b ↦
              Low
                k
                v
                (Node k v Level (Node k v (mark_left inner) ll lk lv a) mk mv
                (Node k v (mark_right inner) b key val
                r))
          }
      }
  }

fn rotate_left
      (k : Type) (v : Type) (l : Tree k v) (key : k) (val : v) (r : Tree k v)
    : Resized k v =
  match r {
    Leaf ↦ Low k v (Node k v RightHigh l key val r);
    Node m rl rk rv rr ↦
      match m {
        RightHigh ↦ Low k v (Node k v Level (Node k v Level l key val rl) rk rv rr);
        Level ↦ High k v (Node k v LeftHigh (Node k v RightHigh l key val rl) rk rv rr);
        LeftHigh ↦
          match rl {
            Leaf ↦ Low k v (Node k v RightHigh l key val r);
            Node inner a mk mv b ↦
              Low
                k
                v
                (Node k v Level (Node k v (mark_left inner) l key val a) mk mv
                (Node k v (mark_right inner) b rk rv
                rr))
          }
      }
  }
```

`raise_left` and `raise_right` rebuild a node after one side may have gained a
level, and `lower_left` and `lower_right` after one side may have lost one.
Each looks at the mark and rotates only when the change falls on the side that
makes the difference two.

```ken
fn raise_left
      (k : Type) (v : Type) (m : Mark) (s : Resized k v) (key : k) (val : v) (r : Tree k v)
    : Resized k v =
  match s {
    Low l ↦ Low k v (Node k v m l key val r);
    High l ↦
      match m {
        LeftHigh ↦ rotate_right k v l key val r;
        Level ↦ High k v (Node k v LeftHigh l key val r);
        RightHigh ↦ Low k v (Node k v Level l key val r)
      }
  }

fn raise_right
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (s : Resized k v)
    : Resized k v =
  match s {
    Low r ↦ Low k v (Node k v m l key val r);
    High r ↦
      match m {
        LeftHigh ↦ Low k v (Node k v Level l key val r);
        Level ↦ High k v (Node k v RightHigh l key val r);
        RightHigh ↦ rotate_left k v l key val r
      }
  }

fn lower_left
      (k : Type) (v : Type) (m : Mark) (s : Resized k v) (key : k) (val : v) (r : Tree k v)
    : Resized k v =
  match s {
    High l ↦ High k v (Node k v m l key val r);
    Low l ↦
      match m {
        LeftHigh ↦ Low k v (Node k v Level l key val r);
        Level ↦ High k v (Node k v RightHigh l key val r);
        RightHigh ↦ rotate_left k v l key val r
      }
  }

fn lower_right
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (s : Resized k v)
    : Resized k v =
  match s {
    High r ↦ High k v (Node k v m l key val r);
    Low r ↦
      match m {
        LeftHigh ↦ rotate_right k v l key val r;
        Level ↦ High k v (Node k v LeftHigh l key val r);
        RightHigh ↦ Low k v (Node k v Level l key val r)
      }
  }
```

### Insertion and removal

`put` goes down to the place of the key and rebuilds the nodes on the way back.
`alter` does the same with a value that it computes when it is there.
`remove` does the same, and at the node to be removed `glue` closes the gap: it
takes the first entry of the right side and puts it in the middle.

```ken
fn put
      (k : Type) (v : Type) (leq : k → k → Bool) (key : k) (val : v) (t : Tree k v)
    : Resized k v =
  match t {
    Leaf ↦ High k v (Node k v Level (Leaf k v) key val (Leaf k v));
    Node m l k2 v2 r ↦
      match side k leq key k2 {
        Lt ↦ raise_left k v m (put k v leq key val l) k2 v2 r;
        Eq ↦ Low k v (Node k v m l key val r);
        Gt ↦ raise_right k v m l k2 v2 (put k v leq key val r)
      }
  }

fn alter
      (k : Type)
      (v : Type)
      (leq : k → k → Bool)
      (key : k)
      (change : Option v → v)
      (t : Tree k v)
    : Resized k v =
  match t {
    Leaf ↦ High k v (Node k v Level (Leaf k v) key (change (None v)) (Leaf k v));
    Node m l k2 v2 r ↦
      match side k leq key k2 {
        Lt ↦ raise_left k v m (alter k v leq key change l) k2 v2 r;
        Eq ↦ Low k v (Node k v m l key (change (Some v v2)) r);
        Gt ↦ raise_right k v m l k2 v2 (alter k v leq key change r)
      }
  }

data Taken k v = MkTaken k v (Resized k v)

fn take_first
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (r : Tree k v)
    : Taken k v =
  match l {
    Leaf ↦ MkTaken k v key val (Low k v r);
    Node ml ll lk lv lr ↦
      match take_first k v ml ll lk lv lr {
        MkTaken fk fv rest ↦ MkTaken k v fk fv (lower_left k v m rest key val r)
      }
  }

fn glue (k : Type) (v : Type) (m : Mark) (l : Tree k v) (r : Tree k v) : Resized k v =
  match r {
    Leaf ↦ Low k v l;
    Node mr rl rk rv rr ↦
      match take_first k v mr rl rk rv rr {
        MkTaken fk fv rest ↦ lower_right k v m l fk fv rest
      }
  }

fn remove (k : Type) (v : Type) (leq : k → k → Bool) (key : k) (t : Tree k v) : Resized k v =
  match t {
    Leaf ↦ High k v (Leaf k v);
    Node m l k2 v2 r ↦
      match side k leq key k2 {
        Lt ↦ lower_left k v m (remove k v leq key l) k2 v2 r;
        Eq ↦ glue k v m l r;
        Gt ↦ lower_right k v m l k2 v2 (remove k v leq key r)
      }
  }
```

### What makes a tree valid

`Below leq a b` says that `a` comes strictly before `b`. A list of entries is
`Sorted` when each key comes strictly before every later one, so a key cannot
occur twice. A tree is in order when its entries are sorted. Stated over the
entries, the condition does not mention the shape of the tree, and a rotation
keeps it because it keeps the entries.

```ken
const Entries (k : Type) (v : Type) : Type = List (Pair k v)

fn Below (k : Type) (leq : k → k → Bool) (a : k) (b : k) : Prop =
  Equal OrdResult (side k leq a b) Lt

fn Above (k : Type) (v : Type) (leq : k → k → Bool) (a : k) (xs : Entries k v) : Prop =
  match xs {
    Nil ↦ Top;
    Cons e rest ↦ And (Below k leq a (pair_fst k v e)) (Above k v leq a rest)
  }

fn Sorted (k : Type) (v : Type) (leq : k → k → Bool) (xs : Entries k v) : Prop =
  match xs {
    Nil ↦ Top;
    Cons e rest ↦ And (Above k v leq (pair_fst k v e) rest) (Sorted k v leq rest)
  }
```

`Tall t n` says that `t` has `n` levels and that every mark in it tells the
truth: for `LeftHigh` the right side has one level less than the left one, for
`Level` both have the same depth, and for `RightHigh` the left side has one
level less. `one_less p n` is `p` at the number before `n`, and is false for
zero. A tree is `Balanced` when it is `Tall` for its own depth.

```ken
fn one_less (p : Nat → Prop) (n : Nat) : Prop =
  match n {
    Zero ↦ Bottom;
    Suc b ↦ p b
  }

fn on_left (m : Mark) (p : Nat → Prop) (n : Nat) : Prop =
  match m {
    LeftHigh ↦ p n;
    Level ↦ p n;
    RightHigh ↦ one_less p n
  }

fn on_right (m : Mark) (p : Nat → Prop) (n : Nat) : Prop =
  match m {
    LeftHigh ↦ one_less p n;
    Level ↦ p n;
    RightHigh ↦ p n
  }

fn Tall (k : Type) (v : Type) (t : Tree k v) (n : Nat) : Prop =
  match t {
    Leaf ↦
      match n {
        Zero ↦ Top;
        Suc _ ↦ Bottom
      };
    Node m l _ _ r ↦
      match n {
        Zero ↦ Bottom;
        Suc b ↦ And (on_left m (λh. Tall k v l h) b) (on_right m (λh. Tall k v r h) b)
      }
  }

fn Balanced (k : Type) (v : Type) (t : Tree k v) : Prop = Tall k v t (tree_depth k v t)

fn Valid (k : Type) (v : Type) (leq : k → k → Bool) (t : Tree k v) : Prop =
  And (Sorted k v leq (entries k v t)) (Balanced k v t)
```

## 3. Using it

Name the order once, and give it to every operation:

```ken example
import Core.Classes.LawfulClasses (Ord_instance_Nat)

const one : Nat = Suc Zero

const two : Nat = Suc one

const Names : Type = OrderedTable Nat Bool (ord_leq_at Nat Ord_instance_Nat)

const names : Names =
  insert
    Nat
    Bool
    Ord_instance_Nat
    two
    True
    (insert Nat Bool Ord_instance_Nat one False (empty Nat Bool Ord_instance_Nat))

theorem finds_two
    : Equal (Option Bool) (lookup Nat Bool Ord_instance_Nat two names) (Some Bool True) =
  Proved

theorem misses_zero
    : Equal (Option Bool) (lookup Nat Bool Ord_instance_Nat Zero names) (None Bool) =
  Proved

theorem deletes_one
    : Equal
        (Option Bool)
        (lookup Nat Bool Ord_instance_Nat one (delete Nat Bool Ord_instance_Nat one names))
        (None Bool) =
  Proved
```

A key type needs a lawful `Ord` instance. Lists have one when their elements
do, so a key that is a list of octets needs no further proof.

Two keys that are below or equal to each other are the same key. An `Ord`
instance guarantees that they are then equal, so nothing is lost when `insert`
replaces an entry.

## 4. Laws & proofs

### 4.1 The laws of the table

`lookup_in` is the plain look-up in a list of entries: it reads the whole list
and answers with the first entry of the key. `Ascending` says that each entry
of a list comes strictly before the next one. The law about `depth` uses
`two_to n`, the power of two, and `half n`, which rounds down.

```ken
pub fn lookup_in (k : Type) (v : Type) (d : Ord k) (key : k) (xs : List (Pair k v)) : Option v =
  match xs {
    Nil ↦ None v;
    Cons e rest ↦
      lookup_case
        k
        v
        (pair_snd k v e)
        (lookup_in k v d key rest)
        (side k (ord_leq_at k d) key (pair_fst k v e))
  }

fn lookup_case (k : Type) (v : Type) (val : v) (later : Option v) (r : OrdResult) : Option v =
  match r {
    Lt ↦ later;
    Eq ↦ Some v val;
    Gt ↦ later
  }

pub fn NextAfter (k : Type) (v : Type) (d : Ord k) (key : k) (rest : List (Pair k v)) : Prop =
  match rest {
    Nil ↦ Top;
    Cons next _ ↦
      And
        (IsTrue (d.leq key (pair_fst k v next)))
        (Equal Bool (d.leq (pair_fst k v next) key) False)
  }

pub fn Ascending (k : Type) (v : Type) (d : Ord k) (xs : List (Pair k v)) : Prop =
  match xs {
    Nil ↦ Top;
    Cons e rest ↦ And (NextAfter k v d (pair_fst k v e) rest) (Ascending k v d rest)
  }

pub fn two_to (n : Nat) : Nat =
  match n {
    Zero ↦ Suc Zero;
    Suc b ↦ add (two_to b) (two_to b)
  }

pub fn half (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc b ↦
      match b {
        Zero ↦ Zero;
        Suc c ↦ Suc (half c)
      }
  }
```

An empty table answers `None`. After `insert`, the key has the new value and
every other key has its old answer. `update` is `insert` with the value that
`change` gives for the look-up, so these laws hold for it as well. After
`delete`, the key is missing and every other key has its old answer.

```ken
pub proof missing for empty
      (k : Type) (v : Type) (d : Ord k) (key : k)
    : Equal (Option v) (lookup k v d key (empty k v d)) (None v) =
  Proved

pub theorem lookup_inserted
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (t : OrderedTable k v (ord_leq_at k d))
    : Equal (Option v) (lookup k v d key (insert k v d key val t)) (Some v val) =
  match t {
    MkOrderedTable tree valid ↦
      trans
        (Option v)
        (search k v (ord_leq_at k d) key (settled k v (put k v (ord_leq_at k d) key val tree)))
        (lookup_in k v d key (put_in k v d key val (entries k v tree)))
        (Some v val)
        (search_put k v d key key val tree valid)
        (lookup_put_same k v d key val (entries k v tree))
  }

pub theorem lookup_not_inserted
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (other : k)
      (apart : Not (Equal k other key))
      (t : OrderedTable k v (ord_leq_at k d))
    : Equal (Option v) (lookup k v d other (insert k v d key val t)) (lookup k v d other t) =
  match t {
    MkOrderedTable tree valid ↦
      trans
        (Option v)
        (search
          k
          v
          (ord_leq_at k d)
          other
          (settled k v (put k v (ord_leq_at k d) key val tree)))
        (lookup_in k v d other (put_in k v d key val (entries k v tree)))
        (search k v (ord_leq_at k d) other tree)
        (search_put k v d other key val tree valid)
        (trans
          (Option v)
          (lookup_in k v d other (put_in k v d key val (entries k v tree)))
          (lookup_in k v d other (entries k v tree))
          (search k v (ord_leq_at k d) other tree)
          (lookup_put_other k v d key val other apart (entries k v tree))
          (sym
            (Option v)
            (search k v (ord_leq_at k d) other tree)
            (lookup_in k v d other (entries k v tree))
            (search_entries k v d other tree valid.1)))
  }

pub theorem updated_is_inserted
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (change : Option v → v)
      (t : OrderedTable k v (ord_leq_at k d))
    : Equal
        (OrderedTable k v (ord_leq_at k d))
        (update k v d key change t)
        (insert k v d key (change (lookup k v d key t)) t) =
  match t {
    MkOrderedTable tree valid ↦
      let
        now = alter k v (ord_leq_at k d) key change tree;
        val = change (search k v (ord_leq_at k d) key tree);
        then_put = put k v (ord_leq_at k d) key val tree;
        same = alter_is_put k v (ord_leq_at k d) key change tree
      in
        same_tree
          k
          v
          (ord_leq_at k d)
          (settled k v now)
          (settled k v then_put)
          (cong (Resized k v) (Tree k v) now then_put (settled k v) same)
          (J
            (λs _. Valid k v (ord_leq_at k d) (settled k v s))
            (put_valid k v d key val tree valid)
            (sym (Resized k v) now then_put same))
          (put_valid k v d key val tree valid)
  }

pub theorem lookup_deleted
      (k : Type) (v : Type) (d : Ord k) (key : k) (t : OrderedTable k v (ord_leq_at k d))
    : Equal (Option v) (lookup k v d key (delete k v d key t)) (None v) =
  match t {
    MkOrderedTable tree valid ↦
      trans
        (Option v)
        (search k v (ord_leq_at k d) key (settled k v (remove k v (ord_leq_at k d) key tree)))
        (lookup_in k v d key (drop_in k v d key (entries k v tree)))
        (None v)
        (search_removed k v d key key tree valid)
        (lookup_drop_same k v d key (entries k v tree) valid.1)
  }

pub theorem lookup_not_deleted
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (other : k)
      (apart : Not (Equal k other key))
      (t : OrderedTable k v (ord_leq_at k d))
    : Equal (Option v) (lookup k v d other (delete k v d key t)) (lookup k v d other t) =
  match t {
    MkOrderedTable tree valid ↦
      trans
        (Option v)
        (search k v (ord_leq_at k d) other (settled k v (remove k v (ord_leq_at k d) key tree)))
        (lookup_in k v d other (drop_in k v d key (entries k v tree)))
        (search k v (ord_leq_at k d) other tree)
        (search_removed k v d other key tree valid)
        (trans
          (Option v)
          (lookup_in k v d other (drop_in k v d key (entries k v tree)))
          (lookup_in k v d other (entries k v tree))
          (search k v (ord_leq_at k d) other tree)
          (lookup_drop_other k v d key other apart (entries k v tree))
          (sym
            (Option v)
            (search k v (ord_leq_at k d) other tree)
            (lookup_in k v d other (entries k v tree))
            (search_entries k v d other tree valid.1)))
  }
```

The list of a table is strictly ascending, so it is in order and has each key
once. A look-up in the table is the look-up in its list, so the list leaves out
nothing. The last law bounds the depth: `2^(half depth)` is at most one more
than the number of entries.

```ken
pub proof ascending for to_list
      (k : Type) (v : Type) (d : Ord k) (t : OrderedTable k v (ord_leq_at k d))
    : Ascending k v d (to_list k v d t) =
  match t {
    MkOrderedTable tree valid ↦ sorted_ascending k v d (entries k v tree) valid.1
  }

pub theorem lookup_listed
      (k : Type) (v : Type) (d : Ord k) (key : k) (t : OrderedTable k v (ord_leq_at k d))
    : Equal (Option v) (lookup k v d key t) (lookup_in k v d key (to_list k v d t)) =
  match t {
    MkOrderedTable tree valid ↦ search_entries k v d key tree valid.1
  }

pub proof logarithmic for depth
      (k : Type) (v : Type) (d : Ord k) (t : OrderedTable k v (ord_leq_at k d))
    : IsTrue (leq_nat (two_to (half (depth k v d t))) (Suc (size k v d t))) =
  match t {
    MkOrderedTable tree valid ↦ tall_wide k v tree (tree_depth k v tree) valid.2
  }
```

The proofs reduce the tree to its sorted list of entries. Sections 4.2 and 4.3
prove the laws for sorted lists. Section 4.4 shows that `put`, `remove` and
`search` do to the tree what the list operations do to its entries. Section 4.5
shows that the results are balanced, and section 4.6 derives the depth bound.

### 4.2 Comparing two keys

`sided` is `side` with the two answers of `leq` as arguments, so that a proof
can split on them. An `Ord` instance makes `side` a strict order: a key is `Eq`
only to itself, exchanging the keys exchanges `Lt` and `Gt`, and `Below` is
transitive.

```ken
fn sided (there : Bool) (back : Bool) : OrdResult =
  match there {
    True ↦
      match back {
        True ↦ Eq;
        False ↦ Lt
      };
    False ↦ Gt
  }

theorem sided_parts
      (there : Bool)
    : (back : Bool)
      → Equal OrdResult (sided there back) Lt
      → And (Equal Bool there True) (Equal Bool back False) =
  match there {
    True ↦
      λback.
        match back {
          True ↦ λh. absurd h;
          False ↦ λ_. (Proved, Proved)
        };
    False ↦ λback h. absurd h
  }

theorem sided_same
      (there : Bool)
    : (back : Bool)
      → Equal OrdResult (sided there back) Eq
      → And (Equal Bool there True) (Equal Bool back True) =
  match there {
    True ↦
      λback.
        match back {
          True ↦ λ_. (Proved, Proved);
          False ↦ λh. absurd h
        };
    False ↦ λback h. absurd h
  }

theorem sided_flip_lt
      (there : Bool)
    : (back : Bool)
      → Equal OrdResult (sided there back) Lt
      → Equal OrdResult (sided back there) Gt =
  match there {
    True ↦
      λback.
        match back {
          True ↦ λh. absurd h;
          False ↦ λ_. Proved
        };
    False ↦ λback h. absurd h
  }

theorem sided_flip_gt
      (there : Bool)
    : (back : Bool)
      → IsTrue (bool_or there back)
      → Equal OrdResult (sided there back) Gt
      → Equal OrdResult (sided back there) Lt =
  match there {
    True ↦
      λback.
        match back {
          True ↦ λ_ h. absurd h;
          False ↦ λ_ h. absurd h
        };
    False ↦
      λback.
        match back {
          True ↦ λ_ _. Proved;
          False ↦ λt _. absurd t
        }
  }

theorem side_same
      (k : Type) (d : Ord k) (a : k)
    : Equal OrdResult (side k (ord_leq_at k d) a a) Eq =
  J (λb _. Equal OrdResult (sided b b) Eq) Proved (sym Bool (d.leq a a) True (d.refl a))

theorem side_equal
      (k : Type)
      (d : Ord k)
      (a : k)
      (b : k)
      (h : Equal OrdResult (side k (ord_leq_at k d) a b) Eq)
    : Equal k a b =
  let both = sided_same (d.leq a b) (d.leq b a) h in d.antisym a b both.1 both.2

theorem below_flip
      (k : Type) (d : Ord k) (a : k) (b : k) (h : Below k (ord_leq_at k d) a b)
    : Equal OrdResult (side k (ord_leq_at k d) b a) Gt =
  sided_flip_lt (d.leq a b) (d.leq b a) h

theorem gt_flip
      (k : Type)
      (d : Ord k)
      (a : k)
      (b : k)
      (h : Equal OrdResult (side k (ord_leq_at k d) a b) Gt)
    : Below k (ord_leq_at k d) b a =
  sided_flip_gt (d.leq a b) (d.leq b a) (d.total a b) h

theorem true_not_false (b : Bool) : Equal Bool b True → Equal Bool b False → Bottom =
  match b {
    True ↦ λ_ h. h;
    False ↦ λh _. h
  }

theorem below_trans
      (k : Type)
      (d : Ord k)
      (a : k)
      (b : k)
      (c : k)
      (ab : Below k (ord_leq_at k d) a b)
      (bc : Below k (ord_leq_at k d) b c)
    : Below k (ord_leq_at k d) a c =
  let
    first = sided_parts (d.leq a b) (d.leq b a) ab;
    second = sided_parts (d.leq b c) (d.leq c b) bc;
    there = d.trans a b c first.1 second.1;
    back =
      bool_false_of_not_true
        (d.leq c a)
        (λca. true_not_false (d.leq c b) (d.trans c a b ca first.1) second.2)
  in
    J
      (λp _. Equal OrdResult (sided p (d.leq c a)) Lt)
      (J (λq _. Equal OrdResult (sided True q) Lt) Proved (sym Bool (d.leq c a) False back))
      (sym Bool (d.leq a c) True there)
```

### 4.3 The sorted list

`put_in` and `drop_in` are insertion and removal in a sorted list. They serve
only the proofs. Each is written with a function of the comparison's outcome,
`put_case` and `drop_case`, so that a proof can state one lemma for all three
outcomes.

```ken
fn put_case
      (k : Type)
      (v : Type)
      (key : k)
      (val : v)
      (e : Pair k v)
      (rest : Entries k v)
      (later : Entries k v)
      (r : OrdResult)
    : Entries k v =
  match r {
    Lt ↦ Cons (Pair k v) (mk_pair k v key val) (Cons (Pair k v) e rest);
    Eq ↦ Cons (Pair k v) (mk_pair k v key val) rest;
    Gt ↦ Cons (Pair k v) e later
  }

fn put_in
      (k : Type) (v : Type) (d : Ord k) (key : k) (val : v) (xs : Entries k v)
    : Entries k v =
  match xs {
    Nil ↦ Cons (Pair k v) (mk_pair k v key val) (Nil (Pair k v));
    Cons e rest ↦
      put_case
        k
        v
        key
        val
        e
        rest
        (put_in k v d key val rest)
        (side k (ord_leq_at k d) key (pair_fst k v e))
  }

fn drop_case
      (k : Type)
      (v : Type)
      (e : Pair k v)
      (rest : Entries k v)
      (later : Entries k v)
      (r : OrdResult)
    : Entries k v =
  match r {
    Lt ↦ Cons (Pair k v) e rest;
    Eq ↦ rest;
    Gt ↦ Cons (Pair k v) e later
  }

fn drop_in (k : Type) (v : Type) (d : Ord k) (key : k) (xs : Entries k v) : Entries k v =
  match xs {
    Nil ↦ Nil (Pair k v);
    Cons e rest ↦
      drop_case
        k
        v
        e
        rest
        (drop_in k v d key rest)
        (side k (ord_leq_at k d) key (pair_fst k v e))
  }
```

`Under xs b` is the mirror image of `Above`: every key of `xs` comes before `b`.
A sorted list that is split at an entry has the first part under that entry and
the rest above it.

```ken
fn Under (k : Type) (v : Type) (leq : k → k → Bool) (xs : Entries k v) (b : k) : Prop =
  match xs {
    Nil ↦ Top;
    Cons e rest ↦ And (Below k leq (pair_fst k v e) b) (Under k v leq rest b)
  }

theorem above_trans
      (k : Type)
      (v : Type)
      (d : Ord k)
      (a : k)
      (b : k)
      (ab : Below k (ord_leq_at k d) a b)
      (xs : Entries k v)
    : Above k v (ord_leq_at k d) b xs → Above k v (ord_leq_at k d) a xs =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh. (below_trans k d a b (pair_fst k v e) ab h.1, above_trans k v d a b ab rest h.2)
  }

theorem under_trans
      (k : Type)
      (v : Type)
      (d : Ord k)
      (a : k)
      (b : k)
      (ab : Below k (ord_leq_at k d) a b)
      (xs : Entries k v)
    : Under k v (ord_leq_at k d) xs a → Under k v (ord_leq_at k d) xs b =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh. (below_trans k d (pair_fst k v e) a b h.1 ab, under_trans k v d a b ab rest h.2)
  }

theorem above_left
      (k : Type) (v : Type) (d : Ord k) (a : k) (xs : Entries k v) (ys : Entries k v)
    : Above k v (ord_leq_at k d) a (list_append (Pair k v) xs ys)
      → Above k v (ord_leq_at k d) a xs =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦ λh. (h.1, above_left k v d a rest ys h.2)
  }

theorem above_right
      (k : Type) (v : Type) (d : Ord k) (a : k) (xs : Entries k v) (ys : Entries k v)
    : Above k v (ord_leq_at k d) a (list_append (Pair k v) xs ys)
      → Above k v (ord_leq_at k d) a ys =
  match xs {
    Nil ↦ λh. h;
    Cons e rest ↦ λh. above_right k v d a rest ys h.2
  }

theorem sorted_left
      (k : Type) (v : Type) (d : Ord k) (xs : Entries k v) (ys : Entries k v)
    : Sorted k v (ord_leq_at k d) (list_append (Pair k v) xs ys)
      → Sorted k v (ord_leq_at k d) xs =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh. (above_left k v d (pair_fst k v e) rest ys h.1, sorted_left k v d rest ys h.2)
  }

theorem sorted_right
      (k : Type) (v : Type) (d : Ord k) (xs : Entries k v) (ys : Entries k v)
    : Sorted k v (ord_leq_at k d) (list_append (Pair k v) xs ys)
      → Sorted k v (ord_leq_at k d) ys =
  match xs {
    Nil ↦ λh. h;
    Cons e rest ↦ λh. sorted_right k v d rest ys h.2
  }

theorem sorted_under
      (k : Type) (v : Type) (d : Ord k) (xs : Entries k v) (m : Pair k v) (ys : Entries k v)
    : Sorted k v (ord_leq_at k d) (list_append (Pair k v) xs (Cons (Pair k v) m ys))
      → Under k v (ord_leq_at k d) xs (pair_fst k v m) =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh.
        ((above_right k v d (pair_fst k v e) rest (Cons (Pair k v) m ys) h.1).1,
          sorted_under k v d rest m ys h.2)
  }
```

Both operations keep the list sorted.

```ken
theorem put_above_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (a : k)
      (key : k)
      (val : v)
      (e : Pair k v)
      (rest : Entries k v)
      (akey : Below k (ord_leq_at k d) a key)
      (ae : Below k (ord_leq_at k d) a (pair_fst k v e))
      (ar : Above k v (ord_leq_at k d) a rest)
      (tail : Above k v (ord_leq_at k d) a (put_in k v d key val rest))
      (r : OrdResult)
    : Above k v (ord_leq_at k d) a (put_case k v key val e rest (put_in k v d key val rest) r) =
  match r {
    Lt ↦ (akey, (ae, ar));
    Eq ↦ (akey, ar);
    Gt ↦ (ae, tail)
  }

theorem put_above
      (k : Type)
      (v : Type)
      (d : Ord k)
      (a : k)
      (key : k)
      (val : v)
      (akey : Below k (ord_leq_at k d) a key)
      (xs : Entries k v)
    : Above k v (ord_leq_at k d) a xs → Above k v (ord_leq_at k d) a (put_in k v d key val xs) =
  match xs {
    Nil ↦ λ_. (akey, Proved);
    Cons e rest ↦
      λh.
        put_above_case
          k
          v
          d
          a
          key
          val
          e
          rest
          akey
          h.1
          h.2
          (put_above k v d a key val akey rest h.2)
          (side k (ord_leq_at k d) key (pair_fst k v e))
  }

theorem put_sorted_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (e : Pair k v)
      (rest : Entries k v)
      (above : Above k v (ord_leq_at k d) (pair_fst k v e) rest)
      (asc : Sorted k v (ord_leq_at k d) rest)
      (tail : Sorted k v (ord_leq_at k d) (put_in k v d key val rest))
      (r : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) r
      → Sorted k v
        (ord_leq_at k d)
        (put_case k v key val e rest (put_in k v d key val rest) r) =
  match r {
    Lt ↦ λh. ((h, above_trans k v d key (pair_fst k v e) h rest above), (above, asc));
    Eq ↦
      λh.
        (J
          (λa _.Above k v (ord_leq_at k d) a rest)
          above
          (sym k key (pair_fst k v e) (side_equal k d key (pair_fst k v e) h)),
          asc);
    Gt ↦
      λh.
        (put_above
          k
          v
          d
          (pair_fst k v e)
          key
          val
          (gt_flip k d key (pair_fst k v e) h)
          rest
          above,
          tail)
  }

theorem put_sorted
      (k : Type) (v : Type) (d : Ord k) (key : k) (val : v) (xs : Entries k v)
    : Sorted k v (ord_leq_at k d) xs → Sorted k v (ord_leq_at k d) (put_in k v d key val xs) =
  match xs {
    Nil ↦ λ_. (Proved, Proved);
    Cons e rest ↦
      λh.
        put_sorted_case
          k
          v
          d
          key
          val
          e
          rest
          h.1
          h.2
          (put_sorted k v d key val rest h.2)
          (side k (ord_leq_at k d) key (pair_fst k v e))
          Refl
  }

theorem drop_above_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (a : k)
      (key : k)
      (e : Pair k v)
      (rest : Entries k v)
      (ae : Below k (ord_leq_at k d) a (pair_fst k v e))
      (ar : Above k v (ord_leq_at k d) a rest)
      (tail : Above k v (ord_leq_at k d) a (drop_in k v d key rest))
      (r : OrdResult)
    : Above k v (ord_leq_at k d) a (drop_case k v e rest (drop_in k v d key rest) r) =
  match r {
    Lt ↦ (ae, ar);
    Eq ↦ ar;
    Gt ↦ (ae, tail)
  }

theorem drop_above
      (k : Type) (v : Type) (d : Ord k) (a : k) (key : k) (xs : Entries k v)
    : Above k v (ord_leq_at k d) a xs → Above k v (ord_leq_at k d) a (drop_in k v d key xs) =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh.
        drop_above_case
          k
          v
          d
          a
          key
          e
          rest
          h.1
          h.2
          (drop_above k v d a key rest h.2)
          (side k (ord_leq_at k d) key (pair_fst k v e))
  }

theorem drop_sorted_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (e : Pair k v)
      (rest : Entries k v)
      (above : Above k v (ord_leq_at k d) (pair_fst k v e) rest)
      (asc : Sorted k v (ord_leq_at k d) rest)
      (tail : Sorted k v (ord_leq_at k d) (drop_in k v d key rest))
      (r : OrdResult)
    : Sorted k v (ord_leq_at k d) (drop_case k v e rest (drop_in k v d key rest) r) =
  match r {
    Lt ↦ (above, asc);
    Eq ↦ asc;
    Gt ↦ (drop_above k v d (pair_fst k v e) key rest above, tail)
  }

theorem drop_sorted
      (k : Type) (v : Type) (d : Ord k) (key : k) (xs : Entries k v)
    : Sorted k v (ord_leq_at k d) xs → Sorted k v (ord_leq_at k d) (drop_in k v d key xs) =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh.
        drop_sorted_case
          k
          v
          d
          key
          e
          rest
          h.1
          h.2
          (drop_sorted k v d key rest h.2)
          (side k (ord_leq_at k d) key (pair_fst k v e))
  }
```

The four laws of the look-up follow by induction on the list. Only the law for a
removed key needs the list to be sorted: a second entry of the same key would
appear once the first one is gone.

```ken
theorem lookup_in_above
      (k : Type) (v : Type) (d : Ord k) (key : k) (xs : Entries k v)
    : Above k v (ord_leq_at k d) key xs → Equal (Option v) (lookup_in k v d key xs) (None v) =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh.
        J
          (λr _.
            Equal
              (Option v)
              (lookup_case k v (pair_snd k v e) (lookup_in k v d key rest) r)
              (None v))
          (lookup_in_above k v d key rest h.2)
          (sym OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) Lt h.1)
  }

theorem lookup_in_here
      (k : Type) (v : Type) (d : Ord k) (key : k) (val : v) (rest : Entries k v)
    : Equal
        (Option v)
        (lookup_in k v d key (Cons (Pair k v) (mk_pair k v key val) rest))
        (Some v val) =
  J
    (λr _. Equal (Option v) (lookup_case k v val (lookup_in k v d key rest) r) (Some v val))
    Refl
    (sym OrdResult (side k (ord_leq_at k d) key key) Eq (side_same k d key))

theorem lookup_in_past
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (e : Pair k v)
      (rest : Entries k v)
      (h : Equal OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) Gt)
    : Equal
        (Option v)
        (lookup_in k v d key (Cons (Pair k v) e rest))
        (lookup_in k v d key rest) =
  J
    (λr _.
      Equal
        (Option v)
        (lookup_case k v (pair_snd k v e) (lookup_in k v d key rest) r)
        (lookup_in k v d key rest))
    Refl
    (sym OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) Gt h)

theorem lookup_in_skip
      (k : Type)
      (v : Type)
      (d : Ord k)
      (other : k)
      (e : Pair k v)
      (rest : Entries k v)
      (apart : Not (Equal k other (pair_fst k v e)))
      (r : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) other (pair_fst k v e)) r
      → Equal
        (Option v)
        (lookup_case k v (pair_snd k v e) (lookup_in k v d other rest) r)
        (lookup_in k v d other rest) =
  match r {
    Lt ↦ λ_. Refl;
    Eq ↦ λh. absurd (apart (side_equal k d other (pair_fst k v e) h));
    Gt ↦ λ_. Refl
  }

theorem lookup_in_other
      (k : Type)
      (v : Type)
      (d : Ord k)
      (other : k)
      (e : Pair k v)
      (rest : Entries k v)
      (apart : Not (Equal k other (pair_fst k v e)))
    : Equal
        (Option v)
        (lookup_in k v d other (Cons (Pair k v) e rest))
        (lookup_in k v d other rest) =
  lookup_in_skip k v d other e rest apart (side k (ord_leq_at k d) other (pair_fst k v e)) Refl

theorem lookup_put_same_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (e : Pair k v)
      (rest : Entries k v)
      (tail : Equal (Option v) (lookup_in k v d key (put_in k v d key val rest)) (Some v val))
      (r : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) r
      → Equal
        (Option v)
        (lookup_in k v d key (put_case k v key val e rest (put_in k v d key val rest) r))
        (Some v val) =
  match r {
    Lt ↦ λ_. lookup_in_here k v d key val (Cons (Pair k v) e rest);
    Eq ↦ λ_. lookup_in_here k v d key val rest;
    Gt ↦
      λh.
        trans
          (Option v)
          (lookup_in k v d key (Cons (Pair k v) e (put_in k v d key val rest)))
          (lookup_in k v d key (put_in k v d key val rest))
          (Some v val)
          (lookup_in_past k v d key e (put_in k v d key val rest) h)
          tail
  }

theorem lookup_put_same
      (k : Type) (v : Type) (d : Ord k) (key : k) (val : v) (xs : Entries k v)
    : Equal (Option v) (lookup_in k v d key (put_in k v d key val xs)) (Some v val) =
  match xs {
    Nil ↦ lookup_in_here k v d key val (Nil (Pair k v));
    Cons e rest ↦
      lookup_put_same_case
        k
        v
        d
        key
        val
        e
        rest
        (lookup_put_same k v d key val rest)
        (side k (ord_leq_at k d) key (pair_fst k v e))
        Refl
  }

theorem lookup_put_other_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (other : k)
      (apart : Not (Equal k other key))
      (e : Pair k v)
      (rest : Entries k v)
      (tail : Equal
        (Option v)
        (lookup_in k v d other (put_in k v d key val rest))
        (lookup_in k v d other rest))
      (r : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) r
      → Equal
        (Option v)
        (lookup_in k v d other (put_case k v key val e rest (put_in k v d key val rest) r))
        (lookup_in k v d other (Cons (Pair k v) e rest)) =
  match r {
    Lt ↦ λ_. lookup_in_other k v d other (mk_pair k v key val) (Cons (Pair k v) e rest) apart;
    Eq ↦
      λh.
        trans
          (Option v)
          (lookup_in k v d other (Cons (Pair k v) (mk_pair k v key val) rest))
          (lookup_in k v d other rest)
          (lookup_in k v d other (Cons (Pair k v) e rest))
          (lookup_in_other k v d other (mk_pair k v key val) rest apart)
          (sym
            (Option v)
            (lookup_in k v d other (Cons (Pair k v) e rest))
            (lookup_in k v d other rest)
            (lookup_in_other
              k
              v
              d
              other
              e
              rest
              (J (λa _. Not (Equal k other a)) apart (side_equal k d key (pair_fst k v e) h))));
    Gt ↦
      λ_.
        cong
          (Option v)
          (Option v)
          (lookup_in k v d other (put_in k v d key val rest))
          (lookup_in k v d other rest)
          (λlater.
            lookup_case
              k
              v
              (pair_snd k v e)
              later
              (side k (ord_leq_at k d) other (pair_fst k v e)))
          tail
  }

theorem lookup_put_other
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (other : k)
      (apart : Not (Equal k other key))
      (xs : Entries k v)
    : Equal
        (Option v)
        (lookup_in k v d other (put_in k v d key val xs))
        (lookup_in k v d other xs) =
  match xs {
    Nil ↦ lookup_in_other k v d other (mk_pair k v key val) (Nil (Pair k v)) apart;
    Cons e rest ↦
      lookup_put_other_case
        k
        v
        d
        key
        val
        other
        apart
        e
        rest
        (lookup_put_other k v d key val other apart rest)
        (side k (ord_leq_at k d) key (pair_fst k v e))
        Refl
  }

theorem lookup_drop_same_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (e : Pair k v)
      (rest : Entries k v)
      (above : Above k v (ord_leq_at k d) (pair_fst k v e) rest)
      (tail : Equal (Option v) (lookup_in k v d key (drop_in k v d key rest)) (None v))
      (r : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) r
      → Equal
        (Option v)
        (lookup_in k v d key (drop_case k v e rest (drop_in k v d key rest) r))
        (None v) =
  match r {
    Lt ↦
      λh.
        lookup_in_above
          k
          v
          d
          key
          (Cons (Pair k v) e rest)
          (h, above_trans k v d key (pair_fst k v e) h rest above);
    Eq ↦
      λh.
        lookup_in_above
          k
          v
          d
          key
          rest
          (J
            (λa _. Above k v (ord_leq_at k d) a rest)
            above
            (sym k key (pair_fst k v e) (side_equal k d key (pair_fst k v e) h)));
    Gt ↦
      λh.
        trans
          (Option v)
          (lookup_in k v d key (Cons (Pair k v) e (drop_in k v d key rest)))
          (lookup_in k v d key (drop_in k v d key rest))
          (None v)
          (lookup_in_past k v d key e (drop_in k v d key rest) h)
          tail
  }

theorem lookup_drop_same
      (k : Type) (v : Type) (d : Ord k) (key : k) (xs : Entries k v)
    : Sorted k v (ord_leq_at k d) xs
      → Equal (Option v) (lookup_in k v d key (drop_in k v d key xs)) (None v) =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh.
        lookup_drop_same_case
          k
          v
          d
          key
          e
          rest
          h.1
          (lookup_drop_same k v d key rest h.2)
          (side k (ord_leq_at k d) key (pair_fst k v e))
          Refl
  }

theorem lookup_drop_other_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (other : k)
      (apart : Not (Equal k other key))
      (e : Pair k v)
      (rest : Entries k v)
      (tail : Equal
        (Option v)
        (lookup_in k v d other (drop_in k v d key rest))
        (lookup_in k v d other rest))
      (r : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) r
      → Equal
        (Option v)
        (lookup_in k v d other (drop_case k v e rest (drop_in k v d key rest) r))
        (lookup_in k v d other (Cons (Pair k v) e rest)) =
  match r {
    Lt ↦ λ_. Refl;
    Eq ↦
      λh.
        sym
          (Option v)
          (lookup_in k v d other (Cons (Pair k v) e rest))
          (lookup_in k v d other rest)
          (lookup_in_other
            k
            v
            d
            other
            e
            rest
            (J (λa _. Not (Equal k other a)) apart (side_equal k d key (pair_fst k v e) h)));
    Gt ↦
      λ_.
        cong
          (Option v)
          (Option v)
          (lookup_in k v d other (drop_in k v d key rest))
          (lookup_in k v d other rest)
          (λlater.
            lookup_case
              k
              v
              (pair_snd k v e)
              later
              (side k (ord_leq_at k d) other (pair_fst k v e)))
          tail
  }

theorem lookup_drop_other
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (other : k)
      (apart : Not (Equal k other key))
      (xs : Entries k v)
    : Equal
        (Option v)
        (lookup_in k v d other (drop_in k v d key xs))
        (lookup_in k v d other xs) =
  match xs {
    Nil ↦ Proved;
    Cons e rest ↦
      lookup_drop_other_case
        k
        v
        d
        key
        other
        apart
        e
        rest
        (lookup_drop_other k v d key other apart rest)
        (side k (ord_leq_at k d) key (pair_fst k v e))
        Refl
  }
```

### 4.4 The tree does what the list does

`joined` puts an entry between two lists, as a node does. Rotations keep the
entries because `list_append` is associative, and so do the four functions that
rebuild a node.

```ken
theorem same (a : Type) (x : a) : Equal a x x = Refl

fn joined
      (k : Type) (v : Type) (before : Entries k v) (key : k) (val : v) (after : Entries k v)
    : Entries k v =
  list_append (Pair k v) before (Cons (Pair k v) (mk_pair k v key val) after)

theorem joined_assoc
      (k : Type)
      (v : Type)
      (a : Entries k v)
      (k1 : k)
      (v1 : v)
      (b : Entries k v)
      (k2 : k)
      (v2 : v)
      (c : Entries k v)
    : Equal
        (Entries k v)
        (joined k v (joined k v a k1 v1 b) k2 v2 c)
        (joined k v a k1 v1 (joined k v b k2 v2 c)) =
  (proof assoc for list_append)
    (Pair k v)
    a
    (Cons (Pair k v) (mk_pair k v k1 v1) b)
    (Cons (Pair k v) (mk_pair k v k2 v2) c)

theorem middle_out
      (k : Type)
      (v : Type)
      (a : Entries k v)
      (k1 : k)
      (v1 : v)
      (b : Entries k v)
      (k2 : k)
      (v2 : v)
      (c : Entries k v)
      (k3 : k)
      (v3 : v)
      (e : Entries k v)
    : Equal
        (Entries k v)
        (joined k v (joined k v a k1 v1 b) k2 v2 (joined k v c k3 v3 e))
        (joined k v (joined k v a k1 v1 (joined k v b k2 v2 c)) k3 v3 e) =
  trans
    (Entries k v)
    (joined k v (joined k v a k1 v1 b) k2 v2 (joined k v c k3 v3 e))
    (joined k v (joined k v (joined k v a k1 v1 b) k2 v2 c) k3 v3 e)
    (joined k v (joined k v a k1 v1 (joined k v b k2 v2 c)) k3 v3 e)
    (sym
      (Entries k v)
      (joined k v (joined k v (joined k v a k1 v1 b) k2 v2 c) k3 v3 e)
      (joined k v (joined k v a k1 v1 b) k2 v2 (joined k v c k3 v3 e))
      (joined_assoc k v (joined k v a k1 v1 b) k2 v2 c k3 v3 e))
    (cong
      (Entries k v)
      (Entries k v)
      (joined k v (joined k v a k1 v1 b) k2 v2 c)
      (joined k v a k1 v1 (joined k v b k2 v2 c))
      (λx. joined k v x k3 v3 e)
      (joined_assoc k v a k1 v1 b k2 v2 c))

fn listed (k : Type) (v : Type) (s : Resized k v) : Entries k v = entries k v (settled k v s)

theorem rotate_right_entries
      (k : Type) (v : Type) (l : Tree k v) (key : k) (val : v) (r : Tree k v)
    : Equal
        (Entries k v)
        (entries k v (settled k v (rotate_right k v l key val r)))
        (joined k v (entries k v l) key val (entries k v r)) =
  match l {
    Leaf ↦ same (Entries k v) (joined k v (Nil (Pair k v)) key val (entries k v r));
    Node m ll lk lv lr ↦
      match m {
        LeftHigh ↦
          sym
            (Entries k v)
            (joined
              k
              v
              (joined k v (entries k v ll) lk lv (entries k v lr))
              key
              val
              (entries k v r))
            (joined
              k
              v
              (entries k v ll)
              lk
              lv
              (joined k v (entries k v lr) key val (entries k v r)))
            (joined_assoc k v (entries k v ll) lk lv (entries k v lr) key val (entries k v r));
        Level ↦
          sym
            (Entries k v)
            (joined
              k
              v
              (joined k v (entries k v ll) lk lv (entries k v lr))
              key
              val
              (entries k v r))
            (joined
              k
              v
              (entries k v ll)
              lk
              lv
              (joined k v (entries k v lr) key val (entries k v r)))
            (joined_assoc k v (entries k v ll) lk lv (entries k v lr) key val (entries k v r));
        RightHigh ↦
          match lr {
            Leaf ↦
              same
                (Entries k v)
                (joined
                  k
                  v
                  (joined k v (entries k v ll) lk lv (Nil (Pair k v)))
                  key
                  val
                  (entries k v r));
            Node inner a mk mv b ↦
              middle_out
                k
                v
                (entries k v ll)
                lk
                lv
                (entries k v a)
                mk
                mv
                (entries k v b)
                key
                val
                (entries k v r)
          }
      }
  }

theorem rotate_left_entries
      (k : Type) (v : Type) (l : Tree k v) (key : k) (val : v) (r : Tree k v)
    : Equal
        (Entries k v)
        (entries k v (settled k v (rotate_left k v l key val r)))
        (joined k v (entries k v l) key val (entries k v r)) =
  match r {
    Leaf ↦ same (Entries k v) (joined k v (entries k v l) key val (Nil (Pair k v)));
    Node m rl rk rv rr ↦
      match m {
        RightHigh ↦
          joined_assoc k v (entries k v l) key val (entries k v rl) rk rv (entries k v rr);
        Level ↦
          joined_assoc k v (entries k v l) key val (entries k v rl) rk rv (entries k v rr);
        LeftHigh ↦
          match rl {
            Leaf ↦
              same
                (Entries k v)
                (joined
                  k
                  v
                  (entries k v l)
                  key
                  val
                  (joined k v (Nil (Pair k v)) rk rv (entries k v rr)));
            Node inner a mk mv b ↦
              trans
                (Entries k v)
                (joined
                  k
                  v
                  (joined k v (entries k v l) key val (entries k v a))
                  mk
                  mv
                  (joined k v (entries k v b) rk rv (entries k v rr)))
                (joined
                  k
                  v
                  (joined
                    k
                    v
                    (entries k v l)
                    key
                    val
                    (joined k v (entries k v a) mk mv (entries k v b)))
                  rk
                  rv
                  (entries k v rr))
                (joined
                  k
                  v
                  (entries k v l)
                  key
                  val
                  (joined
                    k
                    v
                    (joined k v (entries k v a) mk mv (entries k v b))
                    rk
                    rv
                    (entries k v rr)))
                (middle_out
                  k
                  v
                  (entries k v l)
                  key
                  val
                  (entries k v a)
                  mk
                  mv
                  (entries k v b)
                  rk
                  rv
                  (entries k v rr))
                (joined_assoc
                  k
                  v
                  (entries k v l)
                  key
                  val
                  (joined k v (entries k v a) mk mv (entries k v b))
                  rk
                  rv
                  (entries k v rr))
          }
      }
  }

theorem raise_left_entries
      (k : Type) (v : Type) (m : Mark) (s : Resized k v) (key : k) (val : v) (r : Tree k v)
    : Equal
        (Entries k v)
        (listed k v (raise_left k v m s key val r))
        (joined k v (listed k v s) key val (entries k v r)) =
  match s {
    Low l ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
    High l ↦
      match m {
        LeftHigh ↦ rotate_right_entries k v l key val r;
        Level ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
        RightHigh ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r))
      }
  }

theorem raise_right_entries
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (s : Resized k v)
    : Equal
        (Entries k v)
        (listed k v (raise_right k v m l key val s))
        (joined k v (entries k v l) key val (listed k v s)) =
  match s {
    Low r ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
    High r ↦
      match m {
        LeftHigh ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
        Level ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
        RightHigh ↦ rotate_left_entries k v l key val r
      }
  }

theorem lower_left_entries
      (k : Type) (v : Type) (m : Mark) (s : Resized k v) (key : k) (val : v) (r : Tree k v)
    : Equal
        (Entries k v)
        (listed k v (lower_left k v m s key val r))
        (joined k v (listed k v s) key val (entries k v r)) =
  match s {
    High l ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
    Low l ↦
      match m {
        LeftHigh ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
        Level ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
        RightHigh ↦ rotate_left_entries k v l key val r
      }
  }

theorem lower_right_entries
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (s : Resized k v)
    : Equal
        (Entries k v)
        (listed k v (lower_right k v m l key val s))
        (joined k v (entries k v l) key val (listed k v s)) =
  match s {
    High r ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
    Low r ↦
      match m {
        LeftHigh ↦ rotate_right_entries k v l key val r;
        Level ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r));
        RightHigh ↦ same (Entries k v) (joined k v (entries k v l) key val (entries k v r))
      }
  }
```

Taking the first entry and gluing two sides keep the entries as well.
`taken_left` and `taken_right` name the steps that `take_first` and `glue` make
with the entry that was taken.

```ken
fn taken_left
      (k : Type) (v : Type) (m : Mark) (key : k) (val : v) (r : Tree k v) (found : Taken k v)
    : Taken k v =
  match found {
    MkTaken fk fv rest ↦ MkTaken k v fk fv (lower_left k v m rest key val r)
  }

fn taken_right
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (found : Taken k v)
    : Resized k v =
  match found {
    MkTaken fk fv rest ↦ lower_right k v m l fk fv rest
  }

fn taken_entries (k : Type) (v : Type) (found : Taken k v) : Entries k v =
  match found {
    MkTaken fk fv rest ↦ Cons (Pair k v) (mk_pair k v fk fv) (listed k v rest)
  }

theorem taken_left_entries
      (k : Type) (v : Type) (m : Mark) (key : k) (val : v) (r : Tree k v) (found : Taken k v)
    : Equal
        (Entries k v)
        (taken_entries k v (taken_left k v m key val r found))
        (joined k v (taken_entries k v found) key val (entries k v r)) =
  match found {
    MkTaken fk fv rest ↦
      cong
        (Entries k v)
        (Entries k v)
        (listed k v (lower_left k v m rest key val r))
        (joined k v (listed k v rest) key val (entries k v r))
        (λx. Cons (Pair k v) (mk_pair k v fk fv) x)
        (lower_left_entries k v m rest key val r)
  }

theorem taken_right_entries
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (found : Taken k v)
    : Equal
        (Entries k v)
        (listed k v (taken_right k v m l found))
        (list_append (Pair k v) (entries k v l) (taken_entries k v found)) =
  match found {
    MkTaken fk fv rest ↦ lower_right_entries k v m l fk fv rest
  }

theorem take_first_entries
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (r : Tree k v)
    : Equal
        (Entries k v)
        (taken_entries k v (take_first k v m l key val r))
        (joined k v (entries k v l) key val (entries k v r)) =
  match l {
    Leaf ↦ same (Entries k v) (Cons (Pair k v) (mk_pair k v key val) (entries k v r));
    Node ml ll lk lv lr ↦
      trans
        (Entries k v)
        (taken_entries k v (taken_left k v m key val r (take_first k v ml ll lk lv lr)))
        (joined k v (taken_entries k v (take_first k v ml ll lk lv lr)) key val (entries k v r))
        (joined
          k
          v
          (joined k v (entries k v ll) lk lv (entries k v lr))
          key
          val
          (entries k v r))
        (taken_left_entries k v m key val r (take_first k v ml ll lk lv lr))
        (cong
          (Entries k v)
          (Entries k v)
          (taken_entries k v (take_first k v ml ll lk lv lr))
          (joined k v (entries k v ll) lk lv (entries k v lr))
          (λx. joined k v x key val (entries k v r))
          (take_first_entries k v ml ll lk lv lr))
  }

theorem glue_entries
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (r : Tree k v)
    : Equal
        (Entries k v)
        (listed k v (glue k v m l r))
        (list_append (Pair k v) (entries k v l) (entries k v r)) =
  match r {
    Leaf ↦
      sym
        (Entries k v)
        (list_append (Pair k v) (entries k v l) (Nil (Pair k v)))
        (entries k v l)
        ((proof right_unit for list_append) (Pair k v) (entries k v l));
    Node mr rl rk rv rr ↦
      trans
        (Entries k v)
        (listed k v (taken_right k v m l (take_first k v mr rl rk rv rr)))
        (list_append
          (Pair k v)
          (entries k v l)
          (taken_entries k v (take_first k v mr rl rk rv rr)))
        (list_append
          (Pair k v)
          (entries k v l)
          (joined k v (entries k v rl) rk rv (entries k v rr)))
        (taken_right_entries k v m l (take_first k v mr rl rk rv rr))
        (cong
          (Entries k v)
          (Entries k v)
          (taken_entries k v (take_first k v mr rl rk rv rr))
          (joined k v (entries k v rl) rk rv (entries k v rr))
          (λx. list_append (Pair k v) (entries k v l) x)
          (take_first_entries k v mr rl rk rv rr))
  }
```

A list operation passes the part of the list that is under its key, and it never
reaches the part behind an entry that comes after its key. These are the two
ways in which a search tree leaves out one side.

```ken
theorem after_under
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (e : Pair k v)
      (h : Below k (ord_leq_at k d) (pair_fst k v e) key)
    : Equal OrdResult (side k (ord_leq_at k d) key (pair_fst k v e)) Gt =
  below_flip k d (pair_fst k v e) key h

theorem under_at
      (k : Type)
      (v : Type)
      (d : Ord k)
      (before : Entries k v)
      (key : k)
      (k2 : k)
      (h : Equal k key k2)
    : Under k v (ord_leq_at k d) before k2 → Under k v (ord_leq_at k d) before key =
  λu. J (λa _. Under k v (ord_leq_at k d) before a) u (sym k key k2 h)

theorem put_past
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (before : Entries k v)
      (rest : Entries k v)
    : Under k v (ord_leq_at k d) before key
      → Equal
        (Entries k v)
        (put_in k v d key val (list_append (Pair k v) before rest))
        (list_append (Pair k v) before (put_in k v d key val rest)) =
  match before {
    Nil ↦ λ_. same (Entries k v) (put_in k v d key val rest);
    Cons e more ↦
      λh.
        trans
          (Entries k v)
          (put_in k v d key val (Cons (Pair k v) e (list_append (Pair k v) more rest)))
          (Cons (Pair k v) e (put_in k v d key val (list_append (Pair k v) more rest)))
          (Cons (Pair k v) e (list_append (Pair k v) more (put_in k v d key val rest)))
          (cong
            OrdResult
            (Entries k v)
            (side k (ord_leq_at k d) key (pair_fst k v e))
            Gt
            (put_case
              k
              v
              key
              val
              e
              (list_append (Pair k v) more rest)
              (put_in k v d key val (list_append (Pair k v) more rest)))
            (after_under k v d key e h.1))
          (cong
            (Entries k v)
            (Entries k v)
            (put_in k v d key val (list_append (Pair k v) more rest))
            (list_append (Pair k v) more (put_in k v d key val rest))
            (λx. Cons (Pair k v) e x)
            (put_past k v d key val more rest h.2))
  }

theorem drop_past
      (k : Type) (v : Type) (d : Ord k) (key : k) (before : Entries k v) (rest : Entries k v)
    : Under k v (ord_leq_at k d) before key
      → Equal
        (Entries k v)
        (drop_in k v d key (list_append (Pair k v) before rest))
        (list_append (Pair k v) before (drop_in k v d key rest)) =
  match before {
    Nil ↦ λ_. same (Entries k v) (drop_in k v d key rest);
    Cons e more ↦
      λh.
        trans
          (Entries k v)
          (drop_in k v d key (Cons (Pair k v) e (list_append (Pair k v) more rest)))
          (Cons (Pair k v) e (drop_in k v d key (list_append (Pair k v) more rest)))
          (Cons (Pair k v) e (list_append (Pair k v) more (drop_in k v d key rest)))
          (cong
            OrdResult
            (Entries k v)
            (side k (ord_leq_at k d) key (pair_fst k v e))
            Gt
            (drop_case
              k
              v
              e
              (list_append (Pair k v) more rest)
              (drop_in k v d key (list_append (Pair k v) more rest)))
            (after_under k v d key e h.1))
          (cong
            (Entries k v)
            (Entries k v)
            (drop_in k v d key (list_append (Pair k v) more rest))
            (list_append (Pair k v) more (drop_in k v d key rest))
            (λx. Cons (Pair k v) e x)
            (drop_past k v d key more rest h.2))
  }

theorem lookup_past
      (k : Type) (v : Type) (d : Ord k) (key : k) (before : Entries k v) (rest : Entries k v)
    : Under k v (ord_leq_at k d) before key
      → Equal
        (Option v)
        (lookup_in k v d key (list_append (Pair k v) before rest))
        (lookup_in k v d key rest) =
  match before {
    Nil ↦ λ_. same (Option v) (lookup_in k v d key rest);
    Cons e more ↦
      λh.
        trans
          (Option v)
          (lookup_in k v d key (Cons (Pair k v) e (list_append (Pair k v) more rest)))
          (lookup_in k v d key (list_append (Pair k v) more rest))
          (lookup_in k v d key rest)
          (lookup_in_past
            k
            v
            d
            key
            e
            (list_append (Pair k v) more rest)
            (after_under k v d key e h.1))
          (lookup_past k v d key more rest h.2)
  }

theorem put_before_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (e : Pair k v)
      (more : Entries k v)
      (after : Entries k v)
      (tail : Equal
        (Entries k v)
        (put_in k v d key val (list_append (Pair k v) more after))
        (list_append (Pair k v) (put_in k v d key val more) after))
      (r : OrdResult)
    : Equal
        (Entries k v)
        (put_case
          k
          v
          key
          val
          e
          (list_append (Pair k v) more after)
          (put_in k v d key val (list_append (Pair k v) more after))
          r)
        (list_append
          (Pair k v)
          (put_case k v key val e more (put_in k v d key val more) r)
          after) =
  match r {
    Lt ↦
      same
        (Entries k v)
        (Cons (Pair k v) (mk_pair k v key val)
        (Cons (Pair k v) e
        (list_append (Pair k v) more after)));
    Eq ↦
      same
        (Entries k v)
        (Cons (Pair k v) (mk_pair k v key val) (list_append (Pair k v) more after));
    Gt ↦
      cong
        (Entries k v)
        (Entries k v)
        (put_in k v d key val (list_append (Pair k v) more after))
        (list_append (Pair k v) (put_in k v d key val more) after)
        (λx. Cons (Pair k v) e x)
        tail
  }

theorem put_before
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (m : Pair k v)
      (rest : Entries k v)
      (h : Below k (ord_leq_at k d) key (pair_fst k v m))
      (before : Entries k v)
    : Equal
        (Entries k v)
        (put_in k v d key val (list_append (Pair k v) before (Cons (Pair k v) m rest)))
        (list_append (Pair k v) (put_in k v d key val before) (Cons (Pair k v) m rest)) =
  match before {
    Nil ↦
      cong
        OrdResult
        (Entries k v)
        (side k (ord_leq_at k d) key (pair_fst k v m))
        Lt
        (put_case k v key val m rest (put_in k v d key val rest))
        h;
    Cons e more ↦
      put_before_case
        k
        v
        d
        key
        val
        e
        more
        (Cons (Pair k v) m rest)
        (put_before k v d key val m rest h more)
        (side k (ord_leq_at k d) key (pair_fst k v e))
  }

theorem drop_before_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (e : Pair k v)
      (more : Entries k v)
      (after : Entries k v)
      (tail : Equal
        (Entries k v)
        (drop_in k v d key (list_append (Pair k v) more after))
        (list_append (Pair k v) (drop_in k v d key more) after))
      (r : OrdResult)
    : Equal
        (Entries k v)
        (drop_case
          k
          v
          e
          (list_append (Pair k v) more after)
          (drop_in k v d key (list_append (Pair k v) more after))
          r)
        (list_append (Pair k v) (drop_case k v e more (drop_in k v d key more) r) after) =
  match r {
    Lt ↦ same (Entries k v) (Cons (Pair k v) e (list_append (Pair k v) more after));
    Eq ↦ same (Entries k v) (list_append (Pair k v) more after);
    Gt ↦
      cong
        (Entries k v)
        (Entries k v)
        (drop_in k v d key (list_append (Pair k v) more after))
        (list_append (Pair k v) (drop_in k v d key more) after)
        (λx. Cons (Pair k v) e x)
        tail
  }

theorem drop_before
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (m : Pair k v)
      (rest : Entries k v)
      (h : Below k (ord_leq_at k d) key (pair_fst k v m))
      (before : Entries k v)
    : Equal
        (Entries k v)
        (drop_in k v d key (list_append (Pair k v) before (Cons (Pair k v) m rest)))
        (list_append (Pair k v) (drop_in k v d key before) (Cons (Pair k v) m rest)) =
  match before {
    Nil ↦
      cong
        OrdResult
        (Entries k v)
        (side k (ord_leq_at k d) key (pair_fst k v m))
        Lt
        (drop_case k v m rest (drop_in k v d key rest))
        h;
    Cons e more ↦
      drop_before_case
        k
        v
        d
        key
        e
        more
        (Cons (Pair k v) m rest)
        (drop_before k v d key m rest h more)
        (side k (ord_leq_at k d) key (pair_fst k v e))
  }

theorem lookup_before
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (after : Entries k v)
      (above : Above k v (ord_leq_at k d) key after)
      (before : Entries k v)
    : Equal
        (Option v)
        (lookup_in k v d key (list_append (Pair k v) before after))
        (lookup_in k v d key before) =
  match before {
    Nil ↦ lookup_in_above k v d key after above;
    Cons e more ↦
      cong
        (Option v)
        (Option v)
        (lookup_in k v d key (list_append (Pair k v) more after))
        (lookup_in k v d key more)
        (λlater.
          lookup_case k v (pair_snd k v e) later (side k (ord_leq_at k d) key (pair_fst k v e)))
        (lookup_before k v d key after above more)
  }
```

With these, each operation on a tree in order matches its list operation, by
induction on the tree and a split on the comparison at the node.

```ken
fn put_node
      (k : Type)
      (v : Type)
      (m : Mark)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (key : k)
      (val : v)
      (left : Resized k v)
      (right : Resized k v)
      (o : OrdResult)
    : Resized k v =
  match o {
    Lt ↦ raise_left k v m left k2 v2 r;
    Eq ↦ Low k v (Node k v m l key val r);
    Gt ↦ raise_right k v m l k2 v2 right
  }

theorem put_entries_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (m : Mark)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (asc : Sorted k v (ord_leq_at k d) (joined k v (entries k v l) k2 v2 (entries k v r)))
      (left : Equal
        (Entries k v)
        (listed k v (put k v (ord_leq_at k d) key val l))
        (put_in k v d key val (entries k v l)))
      (right : Equal
        (Entries k v)
        (listed k v (put k v (ord_leq_at k d) key val r))
        (put_in k v d key val (entries k v r)))
      (o : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key k2) o
      → Equal
        (Entries k v)
        (listed
          k
          v
          (put_node
            k
            v
            m
            l
            k2
            v2
            r
            key
            val
            (put k v (ord_leq_at k d) key val l)
            (put k v (ord_leq_at k d) key val r)
            o))
        (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r))) =
  let
    here = mk_pair k v k2 v2;
    under = sorted_under k v d (entries k v l) here (entries k v r) asc
  in
    match o {
      Lt ↦
        λh.
          trans
            (Entries k v)
            (listed k v (raise_left k v m (put k v (ord_leq_at k d) key val l) k2 v2 r))
            (joined k v (listed k v (put k v (ord_leq_at k d) key val l)) k2 v2 (entries k v r))
            (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
            (raise_left_entries k v m (put k v (ord_leq_at k d) key val l) k2 v2 r)
            (trans
              (Entries k v)
              (joined
                k
                v
                (listed k v (put k v (ord_leq_at k d) key val l))
                k2
                v2
                (entries k v r))
              (joined k v (put_in k v d key val (entries k v l)) k2 v2 (entries k v r))
              (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
              (cong
                (Entries k v)
                (Entries k v)
                (listed k v (put k v (ord_leq_at k d) key val l))
                (put_in k v d key val (entries k v l))
                (λx. joined k v x k2 v2 (entries k v r))
                left)
              (sym
                (Entries k v)
                (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
                (joined k v (put_in k v d key val (entries k v l)) k2 v2 (entries k v r))
                (put_before k v d key val here (entries k v r) h (entries k v l))));
      Eq ↦
        λh.
          sym
            (Entries k v)
            (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
            (joined k v (entries k v l) key val (entries k v r))
            (trans
              (Entries k v)
              (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
              (list_append
                (Pair k v)
                (entries k v l)
                (put_in k v d key val (Cons (Pair k v) here (entries k v r))))
              (joined k v (entries k v l) key val (entries k v r))
              (put_past
                k
                v
                d
                key
                val
                (entries k v l)
                (Cons (Pair k v) here (entries k v r))
                (under_at k v d (entries k v l) key k2 (side_equal k d key k2 h) under))
              (cong
                OrdResult
                (Entries k v)
                (side k (ord_leq_at k d) key k2)
                Eq
                (λo.
                  list_append
                    (Pair k v)
                    (entries k v l)
                    (put_case
                      k
                      v
                      key
                      val
                      here
                      (entries k v r)
                      (put_in k v d key val (entries k v r))
                      o))
                h));
      Gt ↦
        λh.
          trans
            (Entries k v)
            (listed k v (raise_right k v m l k2 v2 (put k v (ord_leq_at k d) key val r)))
            (joined k v (entries k v l) k2 v2 (listed k v (put k v (ord_leq_at k d) key val r)))
            (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
            (raise_right_entries k v m l k2 v2 (put k v (ord_leq_at k d) key val r))
            (trans
              (Entries k v)
              (joined
                k
                v
                (entries k v l)
                k2
                v2
                (listed k v (put k v (ord_leq_at k d) key val r)))
              (joined k v (entries k v l) k2 v2 (put_in k v d key val (entries k v r)))
              (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
              (cong
                (Entries k v)
                (Entries k v)
                (listed k v (put k v (ord_leq_at k d) key val r))
                (put_in k v d key val (entries k v r))
                (λx. joined k v (entries k v l) k2 v2 x)
                right)
              (sym
                (Entries k v)
                (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
                (joined k v (entries k v l) k2 v2 (put_in k v d key val (entries k v r)))
                (trans
                  (Entries k v)
                  (put_in k v d key val (joined k v (entries k v l) k2 v2 (entries k v r)))
                  (list_append
                    (Pair k v)
                    (entries k v l)
                    (put_in k v d key val (Cons (Pair k v) here (entries k v r))))
                  (joined k v (entries k v l) k2 v2 (put_in k v d key val (entries k v r)))
                  (put_past
                    k
                    v
                    d
                    key
                    val
                    (entries k v l)
                    (Cons (Pair k v) here (entries k v r))
                    (under_trans k v d k2 key (gt_flip k d key k2 h) (entries k v l) under))
                  (cong
                    OrdResult
                    (Entries k v)
                    (side k (ord_leq_at k d) key k2)
                    Gt
                    (λo.
                      list_append
                        (Pair k v)
                        (entries k v l)
                        (put_case
                          k
                          v
                          key
                          val
                          here
                          (entries k v r)
                          (put_in k v d key val (entries k v r))
                          o))
                    h))))
    }

theorem put_entries
      (k : Type) (v : Type) (d : Ord k) (key : k) (val : v) (t : Tree k v)
    : Sorted k v (ord_leq_at k d) (entries k v t)
      → Equal
        (Entries k v)
        (listed k v (put k v (ord_leq_at k d) key val t))
        (put_in k v d key val (entries k v t)) =
  match t {
    Leaf ↦ λ_. same (Entries k v) (Cons (Pair k v) (mk_pair k v key val) (Nil (Pair k v)));
    Node m l k2 v2 r ↦
      λasc.
        put_entries_case
          k
          v
          d
          key
          val
          m
          l
          k2
          v2
          r
          asc
          (put_entries
            k
            v
            d
            key
            val
            l
            (sorted_left
              k
              v
              d
              (entries k v l)
              (Cons (Pair k v) (mk_pair k v k2 v2) (entries k v r))
              asc))
          (put_entries
            k
            v
            d
            key
            val
            r
            (sorted_right
              k
              v
              d
              (entries k v l)
              (Cons (Pair k v) (mk_pair k v k2 v2) (entries k v r))
              asc).2)
          (side k (ord_leq_at k d) key k2)
          Refl
  }

fn remove_node
      (k : Type)
      (v : Type)
      (m : Mark)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (left : Resized k v)
      (right : Resized k v)
      (o : OrdResult)
    : Resized k v =
  match o {
    Lt ↦ lower_left k v m left k2 v2 r;
    Eq ↦ glue k v m l r;
    Gt ↦ lower_right k v m l k2 v2 right
  }

theorem remove_entries_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (m : Mark)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (asc : Sorted k v (ord_leq_at k d) (joined k v (entries k v l) k2 v2 (entries k v r)))
      (left : Equal
        (Entries k v)
        (listed k v (remove k v (ord_leq_at k d) key l))
        (drop_in k v d key (entries k v l)))
      (right : Equal
        (Entries k v)
        (listed k v (remove k v (ord_leq_at k d) key r))
        (drop_in k v d key (entries k v r)))
      (o : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key k2) o
      → Equal
        (Entries k v)
        (listed
          k
          v
          (remove_node
            k
            v
            m
            l
            k2
            v2
            r
            (remove k v (ord_leq_at k d) key l)
            (remove k v (ord_leq_at k d) key r)
            o))
        (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r))) =
  let
    here = mk_pair k v k2 v2;
    under = sorted_under k v d (entries k v l) here (entries k v r) asc
  in
    match o {
      Lt ↦
        λh.
          trans
            (Entries k v)
            (listed k v (lower_left k v m (remove k v (ord_leq_at k d) key l) k2 v2 r))
            (joined k v (listed k v (remove k v (ord_leq_at k d) key l)) k2 v2 (entries k v r))
            (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
            (lower_left_entries k v m (remove k v (ord_leq_at k d) key l) k2 v2 r)
            (trans
              (Entries k v)
              (joined
                k
                v
                (listed k v (remove k v (ord_leq_at k d) key l))
                k2
                v2
                (entries k v r))
              (joined k v (drop_in k v d key (entries k v l)) k2 v2 (entries k v r))
              (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
              (cong
                (Entries k v)
                (Entries k v)
                (listed k v (remove k v (ord_leq_at k d) key l))
                (drop_in k v d key (entries k v l))
                (λx. joined k v x k2 v2 (entries k v r))
                left)
              (sym
                (Entries k v)
                (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
                (joined k v (drop_in k v d key (entries k v l)) k2 v2 (entries k v r))
                (drop_before k v d key here (entries k v r) h (entries k v l))));
      Eq ↦
        λh.
          trans
            (Entries k v)
            (listed k v (glue k v m l r))
            (list_append (Pair k v) (entries k v l) (entries k v r))
            (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
            (glue_entries k v m l r)
            (sym
              (Entries k v)
              (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
              (list_append (Pair k v) (entries k v l) (entries k v r))
              (trans
                (Entries k v)
                (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
                (list_append
                  (Pair k v)
                  (entries k v l)
                  (drop_in k v d key (Cons (Pair k v) here (entries k v r))))
                (list_append (Pair k v) (entries k v l) (entries k v r))
                (drop_past
                  k
                  v
                  d
                  key
                  (entries k v l)
                  (Cons (Pair k v) here (entries k v r))
                  (under_at k v d (entries k v l) key k2 (side_equal k d key k2 h) under))
                (cong
                  OrdResult
                  (Entries k v)
                  (side k (ord_leq_at k d) key k2)
                  Eq
                  (λo.
                    list_append
                      (Pair k v)
                      (entries k v l)
                      (drop_case
                        k
                        v
                        here
                        (entries k v r)
                        (drop_in k v d key (entries k v r))
                        o))
                  h)));
      Gt ↦
        λh.
          trans
            (Entries k v)
            (listed k v (lower_right k v m l k2 v2 (remove k v (ord_leq_at k d) key r)))
            (joined k v (entries k v l) k2 v2 (listed k v (remove k v (ord_leq_at k d) key r)))
            (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
            (lower_right_entries k v m l k2 v2 (remove k v (ord_leq_at k d) key r))
            (trans
              (Entries k v)
              (joined
                k
                v
                (entries k v l)
                k2
                v2
                (listed k v (remove k v (ord_leq_at k d) key r)))
              (joined k v (entries k v l) k2 v2 (drop_in k v d key (entries k v r)))
              (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
              (cong
                (Entries k v)
                (Entries k v)
                (listed k v (remove k v (ord_leq_at k d) key r))
                (drop_in k v d key (entries k v r))
                (λx. joined k v (entries k v l) k2 v2 x)
                right)
              (sym
                (Entries k v)
                (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
                (joined k v (entries k v l) k2 v2 (drop_in k v d key (entries k v r)))
                (trans
                  (Entries k v)
                  (drop_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
                  (list_append
                    (Pair k v)
                    (entries k v l)
                    (drop_in k v d key (Cons (Pair k v) here (entries k v r))))
                  (joined k v (entries k v l) k2 v2 (drop_in k v d key (entries k v r)))
                  (drop_past
                    k
                    v
                    d
                    key
                    (entries k v l)
                    (Cons (Pair k v) here (entries k v r))
                    (under_trans k v d k2 key (gt_flip k d key k2 h) (entries k v l) under))
                  (cong
                    OrdResult
                    (Entries k v)
                    (side k (ord_leq_at k d) key k2)
                    Gt
                    (λo.
                      list_append
                        (Pair k v)
                        (entries k v l)
                        (drop_case
                          k
                          v
                          here
                          (entries k v r)
                          (drop_in k v d key (entries k v r))
                          o))
                    h))))
    }

theorem remove_entries
      (k : Type) (v : Type) (d : Ord k) (key : k) (t : Tree k v)
    : Sorted k v (ord_leq_at k d) (entries k v t)
      → Equal
        (Entries k v)
        (listed k v (remove k v (ord_leq_at k d) key t))
        (drop_in k v d key (entries k v t)) =
  match t {
    Leaf ↦ λ_. same (Entries k v) (Nil (Pair k v));
    Node m l k2 v2 r ↦
      λasc.
        remove_entries_case
          k
          v
          d
          key
          m
          l
          k2
          v2
          r
          asc
          (remove_entries
            k
            v
            d
            key
            l
            (sorted_left
              k
              v
              d
              (entries k v l)
              (Cons (Pair k v) (mk_pair k v k2 v2) (entries k v r))
              asc))
          (remove_entries
            k
            v
            d
            key
            r
            (sorted_right
              k
              v
              d
              (entries k v l)
              (Cons (Pair k v) (mk_pair k v k2 v2) (entries k v r))
              asc).2)
          (side k (ord_leq_at k d) key k2)
          Refl
  }

fn search_case
      (v : Type) (val : v) (left : Option v) (right : Option v) (o : OrdResult)
    : Option v =
  match o {
    Lt ↦ left;
    Eq ↦ Some v val;
    Gt ↦ right
  }

theorem search_entries_case
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (asc : Sorted k v (ord_leq_at k d) (joined k v (entries k v l) k2 v2 (entries k v r)))
      (left : Equal
        (Option v)
        (search k v (ord_leq_at k d) key l)
        (lookup_in k v d key (entries k v l)))
      (right : Equal
        (Option v)
        (search k v (ord_leq_at k d) key r)
        (lookup_in k v d key (entries k v r)))
      (o : OrdResult)
    : Equal OrdResult (side k (ord_leq_at k d) key k2) o
      → Equal
        (Option v)
        (search_case
          v
          v2
          (search k v (ord_leq_at k d) key l)
          (search k v (ord_leq_at k d) key r)
          o)
        (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r))) =
  let
    here = mk_pair k v k2 v2;
    under = sorted_under k v d (entries k v l) here (entries k v r) asc;
    above =
      (sorted_right
        k
        v
        d
        (entries k v l)
        (Cons (Pair k v) (mk_pair k v k2 v2) (entries k v r))
        asc).1
  in
    match o {
      Lt ↦
        λh.
          trans
            (Option v)
            (search k v (ord_leq_at k d) key l)
            (lookup_in k v d key (entries k v l))
            (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
            left
            (sym
              (Option v)
              (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
              (lookup_in k v d key (entries k v l))
              (lookup_before
                k
                v
                d
                key
                (Cons (Pair k v) here (entries k v r))
                (h, above_trans k v d key k2 h (entries k v r) above)
                (entries k v l)));
      Eq ↦
        λh.
          sym
            (Option v)
            (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
            (Some v v2)
            (trans
              (Option v)
              (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
              (lookup_in k v d key (Cons (Pair k v) here (entries k v r)))
              (Some v v2)
              (lookup_past
                k
                v
                d
                key
                (entries k v l)
                (Cons (Pair k v) here (entries k v r))
                (under_at k v d (entries k v l) key k2 (side_equal k d key k2 h) under))
              (cong
                OrdResult
                (Option v)
                (side k (ord_leq_at k d) key k2)
                Eq
                (lookup_case k v v2 (lookup_in k v d key (entries k v r)))
                h));
      Gt ↦
        λh.
          trans
            (Option v)
            (search k v (ord_leq_at k d) key r)
            (lookup_in k v d key (entries k v r))
            (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
            right
            (sym
              (Option v)
              (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
              (lookup_in k v d key (entries k v r))
              (trans
                (Option v)
                (lookup_in k v d key (joined k v (entries k v l) k2 v2 (entries k v r)))
                (lookup_in k v d key (Cons (Pair k v) here (entries k v r)))
                (lookup_in k v d key (entries k v r))
                (lookup_past
                  k
                  v
                  d
                  key
                  (entries k v l)
                  (Cons (Pair k v) here (entries k v r))
                  (under_trans k v d k2 key (gt_flip k d key k2 h) (entries k v l) under))
                (lookup_in_past k v d key here (entries k v r) h)))
    }

theorem search_entries
      (k : Type) (v : Type) (d : Ord k) (key : k) (t : Tree k v)
    : Sorted k v (ord_leq_at k d) (entries k v t)
      → Equal
        (Option v)
        (search k v (ord_leq_at k d) key t)
        (lookup_in k v d key (entries k v t)) =
  match t {
    Leaf ↦ λ_. same (Option v) (None v);
    Node m l k2 v2 r ↦
      λasc.
        search_entries_case
          k
          v
          d
          key
          l
          k2
          v2
          r
          asc
          (search_entries
            k
            v
            d
            key
            l
            (sorted_left
              k
              v
              d
              (entries k v l)
              (Cons (Pair k v) (mk_pair k v k2 v2) (entries k v r))
              asc))
          (search_entries
            k
            v
            d
            key
            r
            (sorted_right
              k
              v
              d
              (entries k v l)
              (Cons (Pair k v) (mk_pair k v k2 v2) (entries k v r))
              asc).2)
          (side k (ord_leq_at k d) key k2)
          Refl
  }
```

### 4.5 Balance

`Grown s n` reads a `Resized` tree after an insertion into a tree of depth `n`,
and `Shrunk s n` after a removal from one. The proofs are case splits on the
marks. No arithmetic is needed, because `Tall` relates the two depths by
construction.

```ken
fn Grown (k : Type) (v : Type) (s : Resized k v) (n : Nat) : Prop =
  match s {
    Low t ↦ Tall k v t n;
    High t ↦ Tall k v t (Suc n)
  }

fn Shrunk (k : Type) (v : Type) (s : Resized k v) (n : Nat) : Prop =
  match s {
    Low t ↦ one_less (Tall k v t) n;
    High t ↦ Tall k v t n
  }

theorem on_left_map
      (p : Nat → Prop) (q : Nat → Prop) (f : (n : Nat) → p n → q n) (m : Mark)
    : (n : Nat) → on_left m p n → on_left m q n =
  match m {
    LeftHigh ↦ f;
    Level ↦ f;
    RightHigh ↦
      λn.
        match n {
          Zero ↦ λh. h;
          Suc b ↦ f b
        }
  }

theorem on_right_map
      (p : Nat → Prop) (q : Nat → Prop) (f : (n : Nat) → p n → q n) (m : Mark)
    : (n : Nat) → on_right m p n → on_right m q n =
  match m {
    LeftHigh ↦
      λn.
        match n {
          Zero ↦ λh. h;
          Suc b ↦ f b
        };
    Level ↦ f;
    RightHigh ↦ f
  }

theorem rotate_right_tall
      (k : Type) (v : Type) (l : Tree k v) (key : k) (val : v) (r : Tree k v) (n : Nat)
    : Tall k v l (Suc (Suc n))
      → Tall k v r n
      → Grown k v (rotate_right k v l key val r) (Suc (Suc n)) =
  match l {
    Leaf ↦ λh _. absurd h;
    Node m ll lk lv lr ↦
      match m {
        LeftHigh ↦ λh hr. (h.1, (h.2, hr));
        Level ↦ λh hr. (h.1, (h.2, hr));
        RightHigh ↦
          match lr {
            Leaf ↦ λh _. absurd h.2;
            Node inner a mk mv b ↦
              match inner {
                LeftHigh ↦ λh hr. ((h.1, h.2.1), (h.2.2, hr));
                Level ↦ λh hr. ((h.1, h.2.1), (h.2.2, hr));
                RightHigh ↦ λh hr. ((h.1, h.2.1), (h.2.2, hr))
              }
          }
      }
  }

theorem rotate_left_tall
      (k : Type) (v : Type) (l : Tree k v) (key : k) (val : v) (r : Tree k v) (n : Nat)
    : Tall k v l n
      → Tall k v r (Suc (Suc n))
      → Grown k v (rotate_left k v l key val r) (Suc (Suc n)) =
  match r {
    Leaf ↦ λ_ h. absurd h;
    Node m rl rk rv rr ↦
      match m {
        RightHigh ↦ λhl h. ((hl, h.1), h.2);
        Level ↦ λhl h. ((hl, h.1), h.2);
        LeftHigh ↦
          match rl {
            Leaf ↦ λ_ h. absurd h.1;
            Node inner a mk mv b ↦
              match inner {
                LeftHigh ↦ λhl h. ((hl, h.1.1), (h.1.2, h.2));
                Level ↦ λhl h. ((hl, h.1.1), (h.1.2, h.2));
                RightHigh ↦ λhl h. ((hl, h.1.1), (h.1.2, h.2))
              }
          }
      }
  }

theorem raise_left_tall
      (k : Type) (v : Type) (m : Mark) (s : Resized k v) (key : k) (val : v) (r : Tree k v)
    : (n : Nat)
      → on_left m (Grown k v s) n
      → on_right m (Tall k v r) n
      → Grown k v (raise_left k v m s key val r) (Suc n) =
  match s {
    Low l ↦
      match m {
        LeftHigh ↦ λn hl hr. (hl, hr);
        Level ↦ λn hl hr. (hl, hr);
        RightHigh ↦ λn hl hr. (hl, hr)
      };
    High l ↦
      match m {
        LeftHigh ↦
          λn.
            match n {
              Zero ↦ λ_ hr. absurd hr;
              Suc b ↦ λhl hr. rotate_right_tall k v l key val r b hl hr
            };
        Level ↦ λn hl hr. (hl, hr);
        RightHigh ↦
          λn.
            match n {
              Zero ↦ λhl _. absurd hl;
              Suc b ↦ λhl hr. (hl, hr)
            }
      }
  }

theorem raise_right_tall
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (s : Resized k v)
    : (n : Nat)
      → on_left m (Tall k v l) n
      → on_right m (Grown k v s) n
      → Grown k v (raise_right k v m l key val s) (Suc n) =
  match s {
    Low r ↦
      match m {
        LeftHigh ↦ λn hl hr. (hl, hr);
        Level ↦ λn hl hr. (hl, hr);
        RightHigh ↦ λn hl hr. (hl, hr)
      };
    High r ↦
      match m {
        LeftHigh ↦
          λn.
            match n {
              Zero ↦ λ_ hr. absurd hr;
              Suc b ↦ λhl hr. (hl, hr)
            };
        Level ↦ λn hl hr. (hl, hr);
        RightHigh ↦
          λn.
            match n {
              Zero ↦ λhl _. absurd hl;
              Suc b ↦ λhl hr. rotate_left_tall k v l key val r b hl hr
            }
      }
  }

theorem grown_shrunk
      (k : Type) (v : Type) (s : Resized k v) (n : Nat)
    : Grown k v s n → Shrunk k v s (Suc n) =
  match s {
    Low t ↦ λh. h;
    High t ↦ λh. h
  }

theorem lower_left_tall
      (k : Type) (v : Type) (m : Mark) (s : Resized k v) (key : k) (val : v) (r : Tree k v)
    : (n : Nat)
      → on_left m (Shrunk k v s) n
      → on_right m (Tall k v r) n
      → Shrunk k v (lower_left k v m s key val r) (Suc n) =
  match s {
    High l ↦
      match m {
        LeftHigh ↦ λn hl hr. (hl, hr);
        Level ↦ λn hl hr. (hl, hr);
        RightHigh ↦ λn hl hr. (hl, hr)
      };
    Low l ↦
      match m {
        LeftHigh ↦
          λn.
            match n {
              Zero ↦ λhl _. absurd hl;
              Suc b ↦ λhl hr. (hl, hr)
            };
        Level ↦
          λn.
            match n {
              Zero ↦ λhl _. absurd hl;
              Suc b ↦ λhl hr. (hl, hr)
            };
        RightHigh ↦
          λn.
            match n {
              Zero ↦ λhl _. absurd hl;
              Suc b ↦
                match b {
                  Zero ↦ λhl _. absurd hl;
                  Suc c ↦
                    λhl hr.
                      grown_shrunk
                        k
                        v
                        (rotate_left k v l key val r)
                        (Suc (Suc c))
                        (rotate_left_tall k v l key val r c hl hr)
                }
            }
      }
  }

theorem lower_right_tall
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (s : Resized k v)
    : (n : Nat)
      → on_left m (Tall k v l) n
      → on_right m (Shrunk k v s) n
      → Shrunk k v (lower_right k v m l key val s) (Suc n) =
  match s {
    High r ↦
      match m {
        LeftHigh ↦ λn hl hr. (hl, hr);
        Level ↦ λn hl hr. (hl, hr);
        RightHigh ↦ λn hl hr. (hl, hr)
      };
    Low r ↦
      match m {
        RightHigh ↦
          λn.
            match n {
              Zero ↦ λ_ hr. absurd hr;
              Suc b ↦ λhl hr. (hl, hr)
            };
        Level ↦
          λn.
            match n {
              Zero ↦ λ_ hr. absurd hr;
              Suc b ↦ λhl hr. (hl, hr)
            };
        LeftHigh ↦
          λn.
            match n {
              Zero ↦ λ_ hr. absurd hr;
              Suc b ↦
                match b {
                  Zero ↦ λ_ hr. absurd hr;
                  Suc c ↦
                    λhl hr.
                      grown_shrunk
                        k
                        v
                        (rotate_right k v l key val r)
                        (Suc (Suc c))
                        (rotate_right_tall k v l key val r c hl hr)
                }
            }
      }
  }

theorem put_tall_case
      (k : Type)
      (v : Type)
      (leq : k → k → Bool)
      (key : k)
      (val : v)
      (m : Mark)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (n : Nat)
      (hl : on_left m (Tall k v l) n)
      (hr : on_right m (Tall k v r) n)
      (gl : on_left m (Grown k v (put k v leq key val l)) n)
      (gr : on_right m (Grown k v (put k v leq key val r)) n)
      (o : OrdResult)
    : Grown k v
        (put_node k v m l k2 v2 r key val (put k v leq key val l) (put k v leq key val r) o)
        (Suc n) =
  match o {
    Lt ↦ raise_left_tall k v m (put k v leq key val l) k2 v2 r n gl hr;
    Eq ↦ (hl, hr);
    Gt ↦ raise_right_tall k v m l k2 v2 (put k v leq key val r) n hl gr
  }

theorem put_tall
      (k : Type) (v : Type) (leq : k → k → Bool) (key : k) (val : v) (t : Tree k v)
    : (n : Nat) → Tall k v t n → Grown k v (put k v leq key val t) n =
  match t {
    Leaf ↦
      λn.
        match n {
          Zero ↦ λ_. (Proved, Proved);
          Suc _ ↦ λh. absurd h
        };
    Node m l k2 v2 r ↦
      λn.
        match n {
          Zero ↦ λh. absurd h;
          Suc b ↦
            λh.
              put_tall_case
                k
                v
                leq
                key
                val
                m
                l
                k2
                v2
                r
                b
                h.1
                h.2
                (on_left_map
                  (Tall k v l)
                  (Grown k v (put k v leq key val l))
                  (put_tall k v leq key val l)
                  m
                  b
                  h.1)
                (on_right_map
                  (Tall k v r)
                  (Grown k v (put k v leq key val r))
                  (put_tall k v leq key val r)
                  m
                  b
                  h.2)
                (side k leq key k2)
        }
  }
```

```ken
fn TakenTall (k : Type) (v : Type) (found : Taken k v) (n : Nat) : Prop =
  match found {
    MkTaken _ _ rest ↦ Shrunk k v rest n
  }

theorem taken_left_tall
      (k : Type)
      (v : Type)
      (m : Mark)
      (key : k)
      (val : v)
      (r : Tree k v)
      (found : Taken k v)
      (n : Nat)
    : on_left m (TakenTall k v found) n
      → on_right m (Tall k v r) n
      → TakenTall k v (taken_left k v m key val r found) (Suc n) =
  match found {
    MkTaken fk fv rest ↦ λhl hr. lower_left_tall k v m rest key val r n hl hr
  }

theorem taken_right_tall
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (found : Taken k v) (n : Nat)
    : on_left m (Tall k v l) n
      → on_right m (TakenTall k v found) n
      → Shrunk k v (taken_right k v m l found) (Suc n) =
  match found {
    MkTaken fk fv rest ↦ λhl hr. lower_right_tall k v m l fk fv rest n hl hr
  }

theorem leaf_right_tall
      (k : Type) (v : Type) (m : Mark) (r : Tree k v)
    : (n : Nat) → on_left m (Tall k v (Leaf k v)) n → on_right m (Tall k v r) n → Tall k v r n =
  match m {
    LeftHigh ↦
      λn.
        match n {
          Zero ↦ λ_ hr. absurd hr;
          Suc b ↦ λhl _. absurd hl
        };
    Level ↦ λn _ hr. hr;
    RightHigh ↦ λn _ hr. hr
  }

theorem leaf_left_tall
      (k : Type) (v : Type) (m : Mark) (l : Tree k v)
    : (n : Nat) → on_left m (Tall k v l) n → on_right m (Tall k v (Leaf k v)) n → Tall k v l n =
  match m {
    LeftHigh ↦ λn hl _. hl;
    Level ↦ λn hl _. hl;
    RightHigh ↦
      λn.
        match n {
          Zero ↦ λhl _. absurd hl;
          Suc b ↦ λ_ hr. absurd hr
        }
  }

theorem take_first_tall
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (key : k) (val : v) (r : Tree k v)
    : (n : Nat)
      → on_left m (Tall k v l) n
      → on_right m (Tall k v r) n
      → TakenTall k v (take_first k v m l key val r) (Suc n) =
  match l {
    Leaf ↦ λn hl hr. leaf_right_tall k v m r n hl hr;
    Node ml ll lk lv lr ↦
      λn hl hr.
        taken_left_tall
          k
          v
          m
          key
          val
          r
          (take_first k v ml ll lk lv lr)
          n
          (on_left_map
            (Tall k v (Node k v ml ll lk lv lr))
            (TakenTall k v (take_first k v ml ll lk lv lr))
            (λh.
              match h {
                Zero ↦ λe. absurd e;
                Suc b ↦ λe. take_first_tall k v ml ll lk lv lr b e.1 e.2
              })
            m
            n
            hl)
          hr
  }

theorem glue_tall
      (k : Type) (v : Type) (m : Mark) (l : Tree k v) (r : Tree k v)
    : (n : Nat)
      → on_left m (Tall k v l) n
      → on_right m (Tall k v r) n
      → Shrunk k v (glue k v m l r) (Suc n) =
  match r {
    Leaf ↦ λn hl hr. leaf_left_tall k v m l n hl hr;
    Node mr rl rk rv rr ↦
      λn hl hr.
        taken_right_tall
          k
          v
          m
          l
          (take_first k v mr rl rk rv rr)
          n
          hl
          (on_right_map
            (Tall k v (Node k v mr rl rk rv rr))
            (TakenTall k v (take_first k v mr rl rk rv rr))
            (λh.
              match h {
                Zero ↦ λe. absurd e;
                Suc b ↦ λe. take_first_tall k v mr rl rk rv rr b e.1 e.2
              })
            m
            n
            hr)
  }

theorem remove_tall_case
      (k : Type)
      (v : Type)
      (leq : k → k → Bool)
      (key : k)
      (m : Mark)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (n : Nat)
      (hl : on_left m (Tall k v l) n)
      (hr : on_right m (Tall k v r) n)
      (sl : on_left m (Shrunk k v (remove k v leq key l)) n)
      (sr : on_right m (Shrunk k v (remove k v leq key r)) n)
      (o : OrdResult)
    : Shrunk k v
        (remove_node k v m l k2 v2 r (remove k v leq key l) (remove k v leq key r) o)
        (Suc n) =
  match o {
    Lt ↦ lower_left_tall k v m (remove k v leq key l) k2 v2 r n sl hr;
    Eq ↦ glue_tall k v m l r n hl hr;
    Gt ↦ lower_right_tall k v m l k2 v2 (remove k v leq key r) n hl sr
  }

theorem remove_tall
      (k : Type) (v : Type) (leq : k → k → Bool) (key : k) (t : Tree k v)
    : (n : Nat) → Tall k v t n → Shrunk k v (remove k v leq key t) n =
  match t {
    Leaf ↦ λn h. h;
    Node m l k2 v2 r ↦
      λn.
        match n {
          Zero ↦ λh. absurd h;
          Suc b ↦
            λh.
              remove_tall_case
                k
                v
                leq
                key
                m
                l
                k2
                v2
                r
                b
                h.1
                h.2
                (on_left_map
                  (Tall k v l)
                  (Shrunk k v (remove k v leq key l))
                  (remove_tall k v leq key l)
                  m
                  b
                  h.1)
                (on_right_map
                  (Tall k v r)
                  (Shrunk k v (remove k v leq key r))
                  (remove_tall k v leq key r)
                  m
                  b
                  h.2)
                (side k leq key k2)
        }
  }
```

A tree that is `Tall` for some number has that depth, so the results are
`Balanced`. Together with section 4.4 this makes them valid.

```ken
fn DepthIs (depth : Nat) (n : Nat) : Prop = Equal Nat depth n

theorem max_same (n : Nat) : Equal Nat (max n n) n =
  match n {
    Zero ↦ Proved;
    Suc b ↦ cong Nat Nat (max b b) b (λx. Suc x) (max_same b)
  }

theorem max_left (n : Nat) : Equal Nat (max (Suc n) n) (Suc n) =
  match n {
    Zero ↦ Proved;
    Suc b ↦ cong Nat Nat (max (Suc b) b) (Suc b) (λx. Suc x) (max_left b)
  }

theorem max_right (n : Nat) : Equal Nat (max n (Suc n)) (Suc n) =
  match n {
    Zero ↦ Proved;
    Suc b ↦ cong Nat Nat (max b (Suc b)) (Suc b) (λx. Suc x) (max_right b)
  }

theorem max_of
      (a : Nat) (b : Nat) (c : Nat) (d : Nat) (ac : Equal Nat a c) (bd : Equal Nat b d)
    : Equal Nat (max a b) (max c d) =
  trans
    Nat
    (max a b)
    (max c b)
    (max c d)
    (cong Nat Nat a c (λx. max x b) ac)
    (cong Nat Nat b d (λx. max c x) bd)

theorem marked_depth
      (dl : Nat) (dr : Nat) (m : Mark)
    : (n : Nat)
      → on_left m (DepthIs dl) n
      → on_right m (DepthIs dr) n
      → Equal Nat (max dl dr) n =
  match m {
    LeftHigh ↦
      λn.
        match n {
          Zero ↦ λ_ hr. absurd hr;
          Suc b ↦
            λhl hr.
              trans
                Nat
                (max dl dr)
                (max (Suc b) b)
                (Suc b)
                (max_of dl dr (Suc b) b hl hr)
                (max_left b)
        };
    Level ↦ λn hl hr. trans Nat (max dl dr) (max n n) n (max_of dl dr n n hl hr) (max_same n);
    RightHigh ↦
      λn.
        match n {
          Zero ↦ λhl _. absurd hl;
          Suc b ↦
            λhl hr.
              trans
                Nat
                (max dl dr)
                (max b (Suc b))
                (Suc b)
                (max_of dl dr b (Suc b) hl hr)
                (max_right b)
        }
  }

theorem tall_depth
      (k : Type) (v : Type) (t : Tree k v)
    : (n : Nat) → Tall k v t n → Equal Nat (tree_depth k v t) n =
  match t {
    Leaf ↦
      λn.
        match n {
          Zero ↦ λ_. Proved;
          Suc _ ↦ λh. absurd h
        };
    Node m l _ _ r ↦
      λn.
        match n {
          Zero ↦ λh. absurd h;
          Suc b ↦
            λh.
              cong
                Nat
                Nat
                (max (tree_depth k v l) (tree_depth k v r))
                b
                (λx. Suc x)
                (marked_depth
                  (tree_depth k v l)
                  (tree_depth k v r)
                  m
                  b
                  (on_left_map
                    (Tall k v l)
                    (DepthIs (tree_depth k v l))
                    (tall_depth k v l)
                    m
                    b
                    h.1)
                  (on_right_map
                    (Tall k v r)
                    (DepthIs (tree_depth k v r))
                    (tall_depth k v r)
                    m
                    b
                    h.2))
        }
  }

theorem tall_balanced
      (k : Type) (v : Type) (t : Tree k v) (n : Nat) (h : Tall k v t n)
    : Balanced k v t =
  J (λm _. Tall k v t m) h (sym Nat (tree_depth k v t) n (tall_depth k v t n h))

theorem grown_balanced
      (k : Type) (v : Type) (s : Resized k v) (n : Nat)
    : Grown k v s n → Balanced k v (settled k v s) =
  match s {
    Low t ↦ λh. tall_balanced k v t n h;
    High t ↦ λh. tall_balanced k v t (Suc n) h
  }

theorem shrunk_balanced
      (k : Type) (v : Type) (s : Resized k v)
    : (n : Nat) → Shrunk k v s n → Balanced k v (settled k v s) =
  match s {
    Low t ↦
      λn.
        match n {
          Zero ↦ λh. absurd h;
          Suc b ↦ λh. tall_balanced k v t b h
        };
    High t ↦ λn h. tall_balanced k v t n h
  }

theorem put_balanced
      (k : Type)
      (v : Type)
      (leq : k → k → Bool)
      (key : k)
      (val : v)
      (t : Tree k v)
      (h : Balanced k v t)
    : Balanced k v (settled k v (put k v leq key val t)) =
  grown_balanced
    k
    v
    (put k v leq key val t)
    (tree_depth k v t)
    (put_tall k v leq key val t (tree_depth k v t) h)

theorem remove_balanced
      (k : Type) (v : Type) (leq : k → k → Bool) (key : k) (t : Tree k v) (h : Balanced k v t)
    : Balanced k v (settled k v (remove k v leq key t)) =
  shrunk_balanced
    k
    v
    (remove k v leq key t)
    (tree_depth k v t)
    (remove_tall k v leq key t (tree_depth k v t) h)

theorem put_valid
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (val : v)
      (t : Tree k v)
      (h : Valid k v (ord_leq_at k d) t)
    : Valid k v (ord_leq_at k d) (settled k v (put k v (ord_leq_at k d) key val t)) =
  (J
    (λxs _.Sorted k v (ord_leq_at k d) xs)
    (put_sorted k v d key val (entries k v t) h.1)
    (sym
      (Entries k v)
      (listed k v (put k v (ord_leq_at k d) key val t))
      (put_in k v d key val (entries k v t))
      (put_entries k v d key val t h.1)),
    put_balanced k v (ord_leq_at k d) key val t h.2)

theorem remove_valid
      (k : Type)
      (v : Type)
      (d : Ord k)
      (key : k)
      (t : Tree k v)
      (h : Valid k v (ord_leq_at k d) t)
    : Valid k v (ord_leq_at k d) (settled k v (remove k v (ord_leq_at k d) key t)) =
  (J
    (λxs _.Sorted k v (ord_leq_at k d) xs)
    (drop_sorted k v d key (entries k v t) h.1)
    (sym
      (Entries k v)
      (listed k v (remove k v (ord_leq_at k d) key t))
      (drop_in k v d key (entries k v t))
      (remove_entries k v d key t h.1)),
    remove_balanced k v (ord_leq_at k d) key t h.2)
```

### 4.6 Depth and size

A tree of depth `n + 2` has two sides of depth `n` at least, so it has more than
twice as many entries as the smallest tree of depth `n`. `Wide t n` states the
bound for a tree of depth `n`.

```ken
theorem two_to_step (n : Nat) : IsTrue (leq_nat (two_to (half n)) (two_to (half (Suc n)))) =
  match n {
    Zero ↦ Proved;
    Suc b ↦
      match b {
        Zero ↦ Proved;
        Suc c ↦
          leq_nat_add_mono
            (two_to (half c))
            (two_to (half (Suc c)))
            (two_to (half c))
            (two_to (half (Suc c)))
            (two_to_step c)
            (two_to_step c)
      }
  }

fn Wide (k : Type) (v : Type) (t : Tree k v) (n : Nat) : Prop =
  IsTrue (leq_nat (two_to (half n)) (Suc (tree_size k v t)))

theorem wide_node
      (a : Nat)
      (b : Nat)
      (c : Nat)
      (ha : IsTrue (leq_nat c (Suc a)))
      (hb : IsTrue (leq_nat c (Suc b)))
    : IsTrue (leq_nat (add c c) (Suc (Suc (add a b)))) =
  J
    (λx _. IsTrue (leq_nat (add c c) (Suc x)))
    (leq_nat_add_mono c (Suc a) c (Suc b) ha hb)
    ((proof suc_l for add) a b)

theorem wide_step
      (k : Type) (v : Type) (t : Tree k v) (n : Nat) (h : Wide k v t (Suc n))
    : Wide k v t n =
  (proof trans for leq_nat)
    (two_to (half n))
    (two_to (half (Suc n)))
    (Suc (tree_size k v t))
    (two_to_step n)
    h

theorem wide_sides
      (k : Type) (v : Type) (l : Tree k v) (r : Tree k v) (m : Mark)
    : (n : Nat)
      → on_left m (Wide k v l) (Suc n)
      → on_right m (Wide k v r) (Suc n)
      → And (Wide k v l n) (Wide k v r n) =
  match m {
    LeftHigh ↦ λn hl hr. (wide_step k v l n hl, hr);
    Level ↦ λn hl hr. (wide_step k v l n hl, wide_step k v r n hr);
    RightHigh ↦ λn hl hr. (hl, wide_step k v r n hr)
  }

theorem tall_wide
      (k : Type) (v : Type) (t : Tree k v)
    : (n : Nat) → Tall k v t n → Wide k v t n =
  match t {
    Leaf ↦
      λn.
        match n {
          Zero ↦ λ_. Proved;
          Suc _ ↦ λh. absurd h
        };
    Node m l key val r ↦
      λn.
        match n {
          Zero ↦ λh. absurd h;
          Suc b ↦
            match b {
              Zero ↦ λ_. Proved;
              Suc c ↦
                λh.
                  let sides =
                    wide_sides
                      k
                      v
                      l
                      r
                      m
                      c
                      (on_left_map (Tall k v l) (Wide k v l) (tall_wide k v l) m (Suc c) h.1)
                      (on_right_map (Tall k v r) (Wide k v r) (tall_wide k v r) m (Suc c) h.2)
                  in
                    wide_node
                      (tree_size k v l)
                      (tree_size k v r)
                      (two_to (half c))
                      sides.1
                      sides.2
            }
        }
  }
```

### 4.7 From the tree to the table

The last lemmas put the parts together for the laws of section 4.1.
`alter_is_put` says that `alter` computes the same tree as `put` with the changed
value: at each node both go to the same side. `same_tree` joins two tables that
have equal trees; their evidence does not count, because two proofs of one
proposition are equal.

```ken
theorem alter_case
      (k : Type)
      (v : Type)
      (leq : k → k → Bool)
      (key : k)
      (change : Option v → v)
      (m : Mark)
      (l : Tree k v)
      (k2 : k)
      (v2 : v)
      (r : Tree k v)
      (left : Equal
        (Resized k v)
        (alter k v leq key change l)
        (put k v leq key (change (search k v leq key l)) l))
      (right : Equal
        (Resized k v)
        (alter k v leq key change r)
        (put k v leq key (change (search k v leq key r)) r))
      (o : OrdResult)
    : Equal
        (Resized k v)
        (put_node
          k
          v
          m
          l
          k2
          v2
          r
          key
          (change (Some v v2))
          (alter k v leq key change l)
          (alter k v leq key change r)
          o)
        (put_node
          k
          v
          m
          l
          k2
          v2
          r
          key
          (change (search_case v v2 (search k v leq key l) (search k v leq key r) o))
          (put
            k
            v
            leq
            key
            (change (search_case v v2 (search k v leq key l) (search k v leq key r) o))
            l)
          (put
            k
            v
            leq
            key
            (change (search_case v v2 (search k v leq key l) (search k v leq key r) o))
            r)
          o) =
  match o {
    Lt ↦
      cong
        (Resized k v)
        (Resized k v)
        (alter k v leq key change l)
        (put k v leq key (change (search k v leq key l)) l)
        (λs. raise_left k v m s k2 v2 r)
        left;
    Eq ↦ Refl;
    Gt ↦
      cong
        (Resized k v)
        (Resized k v)
        (alter k v leq key change r)
        (put k v leq key (change (search k v leq key r)) r)
        (λs. raise_right k v m l k2 v2 s)
        right
  }

theorem alter_is_put
      (k : Type)
      (v : Type)
      (leq : k → k → Bool)
      (key : k)
      (change : Option v → v)
      (t : Tree k v)
    : Equal
        (Resized k v)
        (alter k v leq key change t)
        (put k v leq key (change (search k v leq key t)) t) =
  match t {
    Leaf ↦ Refl;
    Node m l k2 v2 r ↦
      alter_case
        k
        v
        leq
        key
        change
        m
        l
        k2
        v2
        r
        (alter_is_put k v leq key change l)
        (alter_is_put k v leq key change r)
        (side k leq key k2)
  }

theorem same_tree
      (k : Type)
      (v : Type)
      (leq : k → k → Bool)
      (a : Tree k v)
      (b : Tree k v)
      (same : Equal (Tree k v) a b)
    : (x : Valid k v leq a)
      → (y : Valid k v leq b)
      → Equal (OrderedTable k v leq) (MkOrderedTable k v leq a x) (MkOrderedTable k v leq b y) =
  J
    (λt _.
      (x : Valid k v leq a)
        → (y : Valid k v leq t)
        → Equal
        (OrderedTable k v leq)
        (MkOrderedTable k v leq a x)
        (MkOrderedTable k v leq t y))
    (λx y. Refl)
    same

theorem above_next
      (k : Type) (v : Type) (d : Ord k) (key : k) (rest : Entries k v)
    : Above k v (ord_leq_at k d) key rest → NextAfter k v d key rest =
  match rest {
    Nil ↦ λ_. Proved;
    Cons next _ ↦
      λh. sided_parts (d.leq key (pair_fst k v next)) (d.leq (pair_fst k v next) key) h.1
  }

theorem sorted_ascending
      (k : Type) (v : Type) (d : Ord k) (xs : Entries k v)
    : Sorted k v (ord_leq_at k d) xs → Ascending k v d xs =
  match xs {
    Nil ↦ λ_. Proved;
    Cons e rest ↦
      λh. (above_next k v d (pair_fst k v e) rest h.1, sorted_ascending k v d rest h.2)
  }

theorem search_put
      (k : Type)
      (v : Type)
      (d : Ord k)
      (wanted : k)
      (key : k)
      (val : v)
      (t : Tree k v)
      (h : Valid k v (ord_leq_at k d) t)
    : Equal
        (Option v)
        (search k v (ord_leq_at k d) wanted (settled k v (put k v (ord_leq_at k d) key val t)))
        (lookup_in k v d wanted (put_in k v d key val (entries k v t))) =
  trans
    (Option v)
    (search k v (ord_leq_at k d) wanted (settled k v (put k v (ord_leq_at k d) key val t)))
    (lookup_in k v d wanted (listed k v (put k v (ord_leq_at k d) key val t)))
    (lookup_in k v d wanted (put_in k v d key val (entries k v t)))
    (search_entries
      k
      v
      d
      wanted
      (settled k v (put k v (ord_leq_at k d) key val t))
      (put_valid k v d key val t h).1)
    (cong
      (Entries k v)
      (Option v)
      (listed k v (put k v (ord_leq_at k d) key val t))
      (put_in k v d key val (entries k v t))
      (lookup_in k v d wanted)
      (put_entries k v d key val t h.1))

theorem search_removed
      (k : Type)
      (v : Type)
      (d : Ord k)
      (wanted : k)
      (key : k)
      (t : Tree k v)
      (h : Valid k v (ord_leq_at k d) t)
    : Equal
        (Option v)
        (search k v (ord_leq_at k d) wanted (settled k v (remove k v (ord_leq_at k d) key t)))
        (lookup_in k v d wanted (drop_in k v d key (entries k v t))) =
  trans
    (Option v)
    (search k v (ord_leq_at k d) wanted (settled k v (remove k v (ord_leq_at k d) key t)))
    (lookup_in k v d wanted (listed k v (remove k v (ord_leq_at k d) key t)))
    (lookup_in k v d wanted (drop_in k v d key (entries k v t)))
    (search_entries
      k
      v
      d
      wanted
      (settled k v (remove k v (ord_leq_at k d) key t))
      (remove_valid k v d key t h).1)
    (cong
      (Entries k v)
      (Option v)
      (listed k v (remove k v (ord_leq_at k d) key t))
      (drop_in k v d key (entries k v t))
      (lookup_in k v d wanted)
      (remove_entries k v d key t h.1))
```

## 5. Design notes

**Balance by height.** The two sides of a node differ by one level at most, and
a node stores which side is deeper. Storing the sizes of the sides would make
`size` immediate, but the balance proofs would then need multiplication. A
red-black tree stores as little as this one, and its removal has more cases.

**Order stated over the entries.** A search tree is usually called ordered when
all keys of the left side are below the node's key and all keys of the right
side above it, at each node. Every rotation then needs its own proof of order.
Here the order is a property of the list of entries, which a rotation does not
change.

**Evidence inside the type.** The table carries its own proof of validity. A
program cannot pass a tree that breaks the order, and the laws need no premise.
The evidence is erased before a program runs.

**The order as a function.** The public operations take the dictionary, and the
recursive ones below them take only its comparison. A recursive function that
passes a dictionary down cannot be compiled to native code today.

**Two unary numbers.** `size` and `depth` are `Nat` values that are computed by a
walk over the whole tree. They state the depth law and are meant for checks, not
for the inner loop of a program.

**Relation to `Data.Collections.Map`.** That package has an unbalanced tree and
carries the laws of sets and relations. Its operations are private. A program
that needs a table imports this one.

## 6. References

- **AVL tree**, Wikipedia, <https://en.wikipedia.org/wiki/AVL_tree>: the height
  condition, the rotations and the bound on the depth.
- **An algorithm for the organization of information**, G. M. Adelson-Velsky and
  E. M. Landis, 1962: the original description of trees balanced by height.
- **Purely Functional Data Structures**, Chris Okasaki, Cambridge University
  Press, 1998: search trees whose operations return new trees and share the
  unchanged parts.

## 7. Trust & derivation

**Contract.** `spec/50-stdlib/52-map.md` names the operations.

**Public names.** The type `OrderedTable`, the operations `empty`, `insert`,
`update`, `delete`, `lookup`, `to_list`, `size` and `depth`, and these laws:

| Law | Statement |
|---|---|
| `empty::missing` | an empty table has no entry |
| `lookup_inserted` | the key just inserted has the new value |
| `lookup_not_inserted` | an insertion changes no other key |
| `updated_is_inserted` | an update is the insertion of the changed value |
| `lookup_deleted` | the key just deleted is missing |
| `lookup_not_deleted` | a removal changes no other key |
| `to_list::ascending` | the entries are strictly ascending |
| `lookup_listed` | a look-up agrees with the list of entries |
| `depth::logarithmic` | `2^(half depth)` is at most `size + 1` |

`lookup_in`, `Ascending`, `NextAfter`, `two_to` and `half` are public because the
laws are stated with them. The tree, its constructors and `MkOrderedTable` are
private.

**Source map.**

| Reader task | Section |
|---|---|
| Use a table | [2](#2-definition), first part, and [3](#3-using-it) |
| Read what is guaranteed | [4.1](#41-the-laws-of-the-table) |
| Understand the rotations | [2](#2-definition), "Rebalancing" |
| Follow the proofs | [4.2](#42-comparing-two-keys) to [4.7](#47-from-the-tree-to-the-table) |

**Derivation.** The trees, marks and lists are ordinary inductive types, and
every operation is a checked definition by structural recursion. The order comes
from the `Ord` dictionary of `Core.Classes.LawfulClasses`.

**`trusted_base()` delta: zero.** The package has no `Axiom`, primitive or
foreign declaration. A table inherits what its `Ord` instance assumes: the
instance for `Nat` is proved, and the one for `Int` rests on axioms about the
built-in integers.
