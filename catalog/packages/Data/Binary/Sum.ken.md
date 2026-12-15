# `Data.Binary.Sum` — BSD and System V byte checksums

Compute either `sum` checksum from a byte list, or carry its accumulator
from one input chunk to the next.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A `sum` client need not hold the whole input in memory. Each algorithm
keeps one bounded integer accumulator, initialized to zero. BSD rotates
its accumulator before adding each byte. System V adds the bytes and
folds the high bits into the low bits after the last chunk. Neither
checksum is intended for cryptographic integrity.

## 2. Definition

```ken
import Data.Collections.Derived (list_append)

pub fn bsd_sum_step (s : Int) (byte : UInt8) : Int =
  let rotated =
    add_int (div_int s (2 : Int)) (mul_int (mod_int s (2 : Int)) (32768 : Int))
  in
    mod_int (add_int rotated (uint8_to_int byte)) (65536 : Int)

pub fn bsd_sum_from (s : Int) (bytes : List UInt8) : Int =
  match bytes {
    Nil ↦ s;
    Cons byte rest ↦ bsd_sum_from (bsd_sum_step s byte) rest
  }

pub fn bsd_sum (bytes : List UInt8) : Int = bsd_sum_from (0 : Int) bytes

pub fn sysv_total_step (t : Int) (byte : UInt8) : Int =
  mod_int (add_int t (uint8_to_int byte)) (4294967296 : Int)

pub fn sysv_total_from (t : Int) (bytes : List UInt8) : Int =
  match bytes {
    Nil ↦ t;
    Cons byte rest ↦ sysv_total_from (sysv_total_step t byte) rest
  }

pub fn sysv_finish (t : Int) : Int =
  let r =
    add_int (mod_int t (65536 : Int)) (div_int t (65536 : Int))
  in
    add_int (mod_int r (65536 : Int)) (div_int r (65536 : Int))

pub fn sysv_sum (bytes : List UInt8) : Int = sysv_finish (sysv_total_from (0 : Int) bytes)

pub fn sum_blocks (block_size : Int) (byte_count : Int) : Int =
  div_int (add_int byte_count (sub_int block_size (1 : Int))) block_size
```

## 3. Using it

Use `bsd_sum` or `sysv_sum` when the input is already a list. For a
stream, call the corresponding `_from` function with the state returned
by the preceding chunk. A BSD state is already the checksum; call
`sysv_finish` on the final System V total, not on each chunk. For example,
`abc` followed by LF gives 8288 in BSD mode and 304 in System V mode,
whether LF is read separately or in the same chunk.

The client counts bytes independently. Given a nonnegative byte count,
call `sum_blocks` with a positive block size: 1024 for BSD, 512 for
System V. For 513 bytes this gives 1 and 2 respectively. Format the
checksum, block count and optional filename in the client.

## 4. Laws & proofs

The two chunking laws are proved by structural recursion on the first
list. The empty case returns the original accumulator. In the nonempty
case the recursive call advances the accumulator by the head byte.
The System V law compares totals before finishing, so it can be used at
any chunk boundary.

```ken
pub theorem bsd_sum_chunked
      (s : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int
        (bsd_sum_from s (list_append UInt8 xs ys))
        (bsd_sum_from (bsd_sum_from s xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons byte rest ↦ bsd_sum_chunked (bsd_sum_step s byte) rest ys
  }

pub theorem sysv_sum_chunked
      (t : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int
        (sysv_total_from t (list_append UInt8 xs ys))
        (sysv_total_from (sysv_total_from t xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons byte rest ↦ sysv_sum_chunked (sysv_total_step t byte) rest ys
  }
```

The range, System V permutation and least-block properties in §82 are
contracts, not checked theorems or assumed facts in this module.

## 5. Design notes

BSD states reached from zero fit in 16 bits. System V totals reached
from zero fit in 32 bits, even for long inputs: reduction modulo 2^32
happens at every step, before the two final carry folds. The byte count
is outside both states. Neither algorithm reuses the base-257 fold of
`Data.Binary.Checksum`.

## 6. References

- [§82, Byte checksums for `sum`](../../../../spec/50-stdlib/82-byte-sum.md)
  — operation contracts, measured examples and the proof boundary.
- [§18a, Primitive registry](../../../../spec/10-kernel/18a-primitive-registry.md)
  — primitive integer operations used by the definitions.
- GNU coreutils 9.7 `sum` — black-box output observations listed in §82;
  no GNU source used in the derivation.

## 7. Trust & derivation

The definitions use existing `Int` and `UInt8` primitives, `List`, and
`list_append` from `Data.Collections.Derived`. Both proof bodies use
only recursion and reflexivity; they do not invoke any inherited order
axioms or prove facts about primitive arithmetic. The module declares
no new axioms or primitives. Its intended client is `examples/sum`.
