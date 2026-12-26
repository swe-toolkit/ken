# `Data.Binary.BytesJoin` — join byte strings

`bytes_join` joins a list of byte strings into one, in order. The law
`bytes_join_octets` states that the octets of the result are the octets of the
parts.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A tool that writes a line or a message often has its text in pieces. The
primitive `bytes_concat` joins two. Joining many by putting each piece in front
of the text already joined copies every octet again for each piece before it.

## 2. Definition

`join_pairs` puts neighbours together in pairs, and `join_rounds` does so round
after round until one part is left. An octet is copied at most once in each
round, and each round halves the number of parts.

```ken
import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesPrimitiveContracts (bytes_concat_list_view)

import Data.Collections.Derived (list_append, list_concat, map)

import Data.Numeric.Nat.Arithmetic (mul)

pub fn bytes_join (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ list_to_bytes (Nil UInt8);
    Cons first more ↦ join_rounds round_limit first more
  }

-- 32 rounds, enough for 2^32 parts.
const round_limit : Nat =
  let four : Nat = Suc (Suc (Suc (Suc Zero))) in mul four (mul (Suc (Suc Zero)) four)

-- Joins `first` and the parts in `more`. If the rounds run out, the rest is joined
-- one by one.
fn join_rounds (rounds : Nat) (first : Bytes) (more : List Bytes) : Bytes =
  match more {
    Nil ↦ first;
    Cons second rest ↦
      match rounds {
        Zero ↦ bytes_concat first (join_rounds rounds second rest);
        Suc fewer ↦ join_rounds fewer (bytes_concat first second) (join_pairs rest)
      }
  }

fn join_pairs (parts : List Bytes) : List Bytes =
  match parts {
    Nil ↦ Nil Bytes;
    Cons first more ↦
      match more {
        Nil ↦ parts;
        Cons second rest ↦ Cons Bytes (bytes_concat first second) (join_pairs rest)
      }
  }
```

## 3. Using it

```ken example
const greeting : Bytes =
  bytes_join (Cons Bytes b"hello" (Cons Bytes b", " (Cons Bytes b"world" (Nil Bytes))))
```

## 4. Laws & proofs

`octets_of` is the right-hand side of the law. Each lemma follows the recursion of
the function it is about. `join_rounds_octets` holds for any number of rounds, so
the law needs no count of them.

```ken
pub theorem bytes_join_octets
      (parts : List Bytes)
    : Equal
        (List UInt8)
        (bytes_to_list (bytes_join parts))
        (list_concat UInt8 (map Bytes (List UInt8) bytes_to_list parts)) =
  match parts {
    Nil ↦ list_bytes_roundtrip (Nil UInt8);
    Cons first more ↦ join_rounds_octets round_limit first more
  }

fn octets_of (parts : List Bytes) : List UInt8 =
  list_concat UInt8 (map Bytes (List UInt8) bytes_to_list parts)

theorem join_rounds_octets
      (rounds : Nat) (first : Bytes) (more : List Bytes)
    : Equal
        (List UInt8)
        (bytes_to_list (join_rounds rounds first more))
        (octets_of (Cons Bytes first more)) =
  match rounds {
    Zero ↦ join_no_rounds_octets first more;
    Suc fewer ↦
      match more {
        Nil ↦ one_part_octets first;
        Cons second rest ↦
          let
            pair = bytes_concat first second;
            later_pairs = join_pairs rest
          in
            trans
              (List UInt8)
              (bytes_to_list (join_rounds fewer pair later_pairs))
              (octets_of (Cons Bytes pair later_pairs))
              (octets_of (Cons Bytes first (Cons Bytes second rest)))
              (join_rounds_octets fewer pair later_pairs)
              (join_pairs_octets (Cons Bytes first (Cons Bytes second rest)))
      }
  }

theorem join_no_rounds_octets
      (first : Bytes) (more : List Bytes)
    : Equal
        (List UInt8)
        (bytes_to_list (join_rounds Zero first more))
        (octets_of (Cons Bytes first more)) =
  match more {
    Nil ↦ one_part_octets first;
    Cons second rest ↦
      let joined_rest =
        join_rounds Zero second rest
      in
        trans
          (List UInt8)
          (bytes_to_list (bytes_concat first joined_rest))
          (list_append UInt8 (bytes_to_list first) (bytes_to_list joined_rest))
          (octets_of (Cons Bytes first (Cons Bytes second rest)))
          (bytes_concat_list_view first joined_rest)
          (cong
            (List UInt8)
            (List UInt8)
            (bytes_to_list joined_rest)
            (octets_of (Cons Bytes second rest))
            (λoctets. list_append UInt8 (bytes_to_list first) octets)
            (join_no_rounds_octets second rest))
  }

theorem one_part_octets
      (part : Bytes)
    : Equal (List UInt8) (bytes_to_list part) (octets_of (Cons Bytes part (Nil Bytes))) =
  sym
    (List UInt8)
    (list_append UInt8 (bytes_to_list part) (Nil UInt8))
    (bytes_to_list part)
    ((proof right_unit for list_append) UInt8 (bytes_to_list part))

theorem join_pairs_octets
      (parts : List Bytes)
    : Equal (List UInt8) (octets_of (join_pairs parts)) (octets_of parts) =
  match parts {
    Nil ↦ Proved;
    Cons first more ↦
      match more {
        Nil ↦ Refl;
        Cons second rest ↦
          let
            left = bytes_to_list first;
            right = bytes_to_list second;
            joined_rest = octets_of (join_pairs rest)
          in
            trans
              (List UInt8)
              (list_append UInt8 (bytes_to_list (bytes_concat first second)) joined_rest)
              (list_append UInt8 (list_append UInt8 left right) joined_rest)
              (list_append UInt8 left (list_append UInt8 right (octets_of rest)))
              (cong
                (List UInt8)
                (List UInt8)
                (bytes_to_list (bytes_concat first second))
                (list_append UInt8 left right)
                (λoctets. list_append UInt8 octets joined_rest)
                (bytes_concat_list_view first second))
              (trans
                (List UInt8)
                (list_append UInt8 (list_append UInt8 left right) joined_rest)
                (list_append UInt8 left (list_append UInt8 right joined_rest))
                (list_append UInt8 left (list_append UInt8 right (octets_of rest)))
                ((proof assoc for list_append) UInt8 left right joined_rest)
                (cong
                  (List UInt8)
                  (List UInt8)
                  joined_rest
                  (octets_of rest)
                  (λoctets. list_append UInt8 left (list_append UInt8 right octets))
                  (join_pairs_octets rest)))
      }
  }
```

## 5. Design notes

A list of more than 2^32 parts would not fit in memory, so `bytes_join` never runs
out of rounds. If it did, the rest would be joined one by one. So the law holds for
any number of rounds, and no proof has to count them.

The limit is a number and not the list itself, which would also be long enough. In a
native program the list would then stay in memory for as long as the join runs.

The result for no parts is written `list_to_bytes (Nil UInt8)` and not `b""`. They
are the same octets when a program runs. In a proof, `bytes_to_list b""` does not
compute.

## 6. References

None. The function and its law follow from the primitives' contracts.

## 7. Trust & derivation

The module declares no axiom and no primitive. The law uses two facts that were
already assumed: `bytes_concat_list_view` from
[`Data.Binary.BytesPrimitiveContracts`](BytesPrimitiveContracts.ken.md), and the
prelude's `list_bytes_roundtrip` for the list with no parts.
