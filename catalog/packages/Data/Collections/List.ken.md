# List length and left fold

The canonical structural length and left fold of a `List` live below derived
collection, ordering, and text operations, so a client can use them without
inheriting their unrelated assumptions.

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
```

## Using it

Import `length` or `foldl` from `Data.Collections.List` when nothing else of the
richer package is needed. `Data.Collections.Derived` also re-exports the same
checked identities for its existing consumers.

```ken example
import Data.Collections.List (foldl, length)

const two_elements : Nat = length Bool (Cons Bool True (Cons Bool False (Nil Bool)))

fn joined (parts : List Bytes) : Bytes =
  foldl Bytes Bytes (λseen part. bytes_concat seen part) b"" parts
```

## Laws & proofs

The constructor equations of both functions follow by reducing the transparent
definitions.
`Data.Collections.Derived` proves the attached append-length law and the map,
take, drop, and indexed-lookup laws using this same definition.

## Design notes

Each recursion consumes exactly one `Cons` tail at each step. Keeping this
operation in a module with no catalog imports lets a client reuse the canonical
fold without loading the richer derived-collections dependency closure.

## References

None. These are direct structural folds over Ken's built-in `List`.

## Trust & derivation

The public API is the transparent, structurally recursive `length` and `foldl`. Its cold
roots-loaded trusted-base set equals a separately fresh compiler base set.
This module declares no axiom, primitive, foreign value, or additional
trusted entry. The longer list laws remain in `Data.Collections.Derived`,
which re-exports these definitions without creating second identities.
