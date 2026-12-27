# List length, left fold, append and reversal

The canonical structural length, left fold, append, concatenation and reversal
of a `List` live below derived collection, ordering, and text operations, so a
client can use them without inheriting their unrelated assumptions.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Length is a fold on the built-in inductive `List`. Its computation requires
only the built-in `Nat` constructors; it needs no order, text conversion,
class instance, or catalog import. `foldl` takes the elements from the first to
the last, each with the state that came of those before it. That is the order in
which a reader sees the pieces of an input, so a law about reading can name it.

`list_append` joins two lists and `list_concat` joins a list of lists.
`reverse_onto xs later` is `xs` in reverse order with `later` behind it. A
program that collects its items newest first turns them round with it, in one
step for each item. All its calls are in tail position, so the length of the list
does not matter. `reverse` in `Data.Collections.Derived` is this function with an
empty `later`.

## Definition

```ken
pub fn length (a : Type) (xs : List a) : Nat =
  match xs {
    Nil ↦ Zero;
    Cons h t ↦ Suc (length a t)
  }

pub fn foldl (a : Type) (b : Type) (f : b → a → b) (z : b) (xs : List a) : b =
  match xs {
    Nil ↦ z;
    Cons h t ↦ foldl a b f (f z h) t
  }

pub fn list_append (a : Type) (xs : List a) (ys : List a) : List a =
  match xs {
    Nil ↦ ys;
    Cons x xs2 ↦ Cons a x (list_append a xs2 ys)
  }

pub fn list_concat (a : Type) (ws : List (List a)) : List a =
  match ws {
    Nil ↦ Nil a;
    Cons u rest ↦ list_append a u (list_concat a rest)
  }

pub fn reverse_onto (a : Type) (xs : List a) (later : List a) : List a =
  match xs {
    Nil ↦ later;
    Cons x rest ↦ reverse_onto a rest (Cons a x later)
  }
```

## Using it

Import these functions from `Data.Collections.List` when nothing else of the
richer package is needed. `Data.Collections.Derived` also re-exports the same
checked identities for its existing consumers. The laws of `reverse_onto` are not
found through that re-export: a client that needs `reverse_onto::twice` or
`reverse_onto::append` imports `reverse_onto` from here.

```ken example
import Data.Collections.List (foldl, length, reverse_onto)

const two_elements : Nat = length Bool (Cons Bool True (Cons Bool False (Nil Bool)))

fn joined (parts : List Bytes) : Bytes =
  foldl Bytes Bytes (λseen part. bytes_concat seen part) b"" parts

fn in_order (newest_first : List Bytes) : List Bytes =
  reverse_onto Bytes newest_first (Nil Bytes)
```

## Laws & proofs

The constructor equations of all five functions follow by reducing the
transparent definitions. `reverse_onto` has two more laws, each by induction on
the first list with the second one free. `reverse_onto::twice` says that
elements that are turned twice are in their own order again: they stand in front
of `later`, and `ys`, which was turned once, stands reversed in front of them.
`reverse_onto::append` says that `reverse_onto` only adds in front, so whatever is
behind `ys` stays where it is.

```ken
pub proof twice for reverse_onto
      (a : Type) (xs : List a) (ys : List a) (later : List a)
    : Equal
        (List a)
        (reverse_onto a (reverse_onto a xs ys) later)
        (reverse_onto a ys (list_append a xs later)) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦ reverse_onto::twice a rest (Cons a x ys) later
  }

pub proof append for reverse_onto
      (a : Type) (xs : List a) (ys : List a) (later : List a)
    : Equal
        (List a)
        (reverse_onto a xs (list_append a ys later))
        (list_append a (reverse_onto a xs ys) later) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦ reverse_onto::append a rest (Cons a x ys) later
  }
```

`Data.Collections.Derived` proves the attached append-length law and the map,
take, drop, and indexed-lookup laws using this same definition.

## Design notes

Each recursion consumes exactly one `Cons` tail at each step. Keeping these
operations in a module with no catalog imports lets a client reuse them without
loading the richer derived-collections dependency closure.

`foldl` and `reverse_onto` do their work before the recursive call. `length`,
`list_append` and `list_concat` do it afterwards, so they hold something for each
element of the list that they go through.

## References

None. These are direct structural folds over Ken's built-in `List`.

## Trust & derivation

The public API is the transparent, structurally recursive `length`, `foldl`,
`list_append`, `list_concat` and `reverse_onto`, with the attached proofs
`reverse_onto::twice` and `reverse_onto::append`. Its cold roots-loaded
trusted-base set equals a separately fresh compiler base set.
This module declares no axiom, primitive, foreign value, or additional
trusted entry. The longer list laws remain in `Data.Collections.Derived`,
which re-exports these definitions without creating second identities.
