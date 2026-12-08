# CRC-32 checksums

`crc32` computes the standard reflected IEEE CRC-32 of a list of octets,
the checksum used by Ethernet, zlib, gzip and PNG. The running register
can be carried across chunks with `crc32_update` and finished once with
`crc32_final`; two checked laws say that chunking never changes the
result. `crc32_octets` and `crc32_value` read a checksum as its four
stored octets or as a number.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A record log that is read back after a crash needs to notice a record
whose octets were damaged on the way to the disk or while they sat there.
A checksum stored beside each record does that: the reader recomputes the
checksum of the octets it found and compares it with the stored one. A
cyclic redundancy check is the usual choice for this job. It is cheap,
it detects every single-bit error and every burst of up to 32 flipped
bits, and the reflected IEEE polynomial is the one most tools already
compute. The intended client is the `kv_service` record log, which frames
its records with `Protocol.Encoding.Frame`.

A CRC detects accidental corruption. A matching checksum is not a proof
that two records are equal, and it says nothing about who wrote a record:
anyone can compute a CRC for any octets they choose.

A writer often produces a record in pieces, and a reader may meet it in
pieces too. The register therefore stays open between chunks: each
`crc32_update` continues from the register the previous one returned, and
the complement that finishes a checksum is applied once, after the last
chunk. The laws in §4 say that any way of cutting the input into chunks
gives the one-shot checksum.

This package works on `List Octet`, the octet type of
`Protocol.Encoding.Varint`. `Data.Binary.Checksum` is a separate
package: a rolling modular checksum over host bytes, with no CRC
structure.

## 2. Definition

The package uses `bool_not` from the lawful classes, `cong` for one
proof, `list_append` from the derived collections, and the octet type
from Varint.

```ken
import Core.Classes.LawfulClasses (bool_not)

import Core.Logic.Transport (cong)

import Data.Collections.Derived (list_append)

import Protocol.Encoding.Varint (Octet, MkOctet)
```

### The register

A `Crc32` is 32 `Bool` fields. `bit0` is the least significant bit and
`bit31` the most significant. The same type holds the running register
and a finished checksum.

```ken
pub data Crc32 : Type where {
  MkCrc32 :
    (bit0 : Bool)
    → (bit1 : Bool)
    → (bit2 : Bool)
    → (bit3 : Bool)
    → (bit4 : Bool)
    → (bit5 : Bool)
    → (bit6 : Bool)
    → (bit7 : Bool)
    → (bit8 : Bool)
    → (bit9 : Bool)
    → (bit10 : Bool)
    → (bit11 : Bool)
    → (bit12 : Bool)
    → (bit13 : Bool)
    → (bit14 : Bool)
    → (bit15 : Bool)
    → (bit16 : Bool)
    → (bit17 : Bool)
    → (bit18 : Bool)
    → (bit19 : Bool)
    → (bit20 : Bool)
    → (bit21 : Bool)
    → (bit22 : Bool)
    → (bit23 : Bool)
    → (bit24 : Bool)
    → (bit25 : Bool)
    → (bit26 : Bool)
    → (bit27 : Bool)
    → (bit28 : Bool)
    → (bit29 : Bool)
    → (bit30 : Bool)
    → (bit31 : Bool)
    → Crc32
}

export MkCrc32
```

### Computing a checksum

`crc32` computes a finished checksum in one shot: it starts from the
initial register, feeds every octet with `crc32_update`, and applies
`crc32_final`. A caller working in chunks uses those steps directly,
passing the unfinished register from one `crc32_update` to the next and
calling `crc32_final` once, after the last chunk. `crc32_update` feeds the
octets in list order through the private `step_octet` described under
[Bit and octet steps](#bit-and-octet-steps), and returns the register
unchanged for empty input. `crc32_final` complements all 32 bits. The
register starts with every bit set, `0xFFFFFFFF`.

```ken
pub fn crc32 (input : List Octet) : Crc32 = crc32_final (crc32_update crc32_init input)

pub fn crc32_update (register : Crc32) (input : List Octet) : Crc32 =
  match input {
    Nil ↦ register;
    Cons octet rest ↦ crc32_update (step_octet register octet) rest
  }

pub fn crc32_final (register : Crc32) : Crc32 =
  match register {
    MkCrc32
    r0
    r1
    r2
    r3
    r4
    r5
    r6
    r7
    r8
    r9
    r10
    r11
    r12
    r13
    r14
    r15
    r16
    r17
    r18
    r19
    r20
    r21
    r22
    r23
    r24
    r25
    r26
    r27
    r28
    r29
    r30
    r31 ↦
      MkCrc32
        (bool_not r0)
        (bool_not r1)
        (bool_not r2)
        (bool_not r3)
        (bool_not r4)
        (bool_not r5)
        (bool_not r6)
        (bool_not r7)
        (bool_not r8)
        (bool_not r9)
        (bool_not r10)
        (bool_not r11)
        (bool_not r12)
        (bool_not r13)
        (bool_not r14)
        (bool_not r15)
        (bool_not r16)
        (bool_not r17)
        (bool_not r18)
        (bool_not r19)
        (bool_not r20)
        (bool_not r21)
        (bool_not r22)
        (bool_not r23)
        (bool_not r24)
        (bool_not r25)
        (bool_not r26)
        (bool_not r27)
        (bool_not r28)
        (bool_not r29)
        (bool_not r30)
        (bool_not r31)
  }

pub const crc32_init : Crc32 =
  MkCrc32
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
    True
```

### Reading a checksum

`crc32_octets` is the stored form: four octets, least significant first.
The first octet holds bits 0 through 7, with bit 0 at `MkOctet`
position 0, and so on up to bits 24 through 31 in the fourth octet.

```ken
pub fn crc32_octets (value : Crc32) : List Octet =
  match value {
    MkCrc32
    r0
    r1
    r2
    r3
    r4
    r5
    r6
    r7
    r8
    r9
    r10
    r11
    r12
    r13
    r14
    r15
    r16
    r17
    r18
    r19
    r20
    r21
    r22
    r23
    r24
    r25
    r26
    r27
    r28
    r29
    r30
    r31 ↦
      Cons
        Octet
        (MkOctet r0 r1 r2 r3 r4 r5 r6 r7)
        (Cons
          Octet
          (MkOctet r8 r9 r10 r11 r12 r13 r14 r15)
          (Cons
            Octet
            (MkOctet r16 r17 r18 r19 r20 r21 r22 r23)
            (Cons Octet (MkOctet r24 r25 r26 r27 r28 r29 r30 r31) (Nil Octet))))
  }
```

`crc32_value` is the number those bits spell: bit `i` contributes `2^i`
when it is set. It reads the stored octets as a little-endian number, so
the two views always agree. Bit 31 is an ordinary bit, not a sign, and
the result is never negative. `little_endian_int` weights each octet by
256 per position, `octet_int` reads one octet from bit 7 down to bit 0,
and `push_bit b higher` places `b` below the bits already read into
`higher`.

```ken
pub fn crc32_value (value : Crc32) : Int = little_endian_int (crc32_octets value)

fn little_endian_int (octets : List Octet) : Int =
  match octets {
    Nil ↦ (0 : Int);
    Cons octet rest ↦ add_int (octet_int octet) (mul_int (256 : Int) (little_endian_int rest))
  }

fn octet_int (octet : Octet) : Int =
  match octet {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      push_bit
        b0
        (push_bit
          b1
          (push_bit
            b2
            (push_bit b3 (push_bit b4 (push_bit b5 (push_bit b6 (push_bit b7 (0 : Int))))))))
  }

fn push_bit (b : Bool) (higher : Int) : Int = add_int (bit_int b) (mul_int (2 : Int) higher)

fn bit_int (b : Bool) : Int =
  match b {
    True ↦ (1 : Int);
    False ↦ (0 : Int)
  }
```

Neither reading finalizes its input. To store a finished checksum, read
`crc32_octets` of the value `crc32` or `crc32_final` returned. For the
nine octets of the ASCII text `123456789`, the standard check input, the
checksum is `0xCBF43926`: `crc32_value` gives `3421780262`, and
`crc32_octets` gives the octets `26 39 F4 CB` in hexadecimal.

### The laws

`crc32_update_append` says that feeding two lists one after the other
reaches the same register as feeding their concatenation, from any
starting register. A reader may therefore cut any chunk in two, even
after earlier chunks were processed.

```ken
pub theorem crc32_update_append
      (register : Crc32) (xs : List Octet) (ys : List Octet)
    : Equal Crc32
        (crc32_update register (list_append Octet xs ys))
        (crc32_update (crc32_update register xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons octet rest ↦ crc32_update_append (step_octet register octet) rest ys
  }
```

`crc32_append` relates a one-shot checksum to the same input processed
in two chunks, with no complement between them.

```ken
pub theorem crc32_append
      (xs : List Octet) (ys : List Octet)
    : Equal Crc32
        (crc32 (list_append Octet xs ys))
        (crc32_final (crc32_update (crc32_update crc32_init xs) ys)) =
  let
    one_shot = crc32_update crc32_init (list_append Octet xs ys);
    chunked = crc32_update (crc32_update crc32_init xs) ys
  in
    cong Crc32 Crc32 one_shot chunked crc32_final (crc32_update_append crc32_init xs ys)
```

### Bit and octet steps

The register is updated one input bit at a time, using only Boolean
rewiring, with no integer arithmetic. These private steps are what
`crc32_update` applies to each octet.

`step_octet` feeds the eight bits of one octet to `step_bit`, least
significant first. That order is what makes this the reflected CRC. All
eight bits count: the high bit of an octet has no special role here,
unlike in Varint.

```ken
fn step_octet (register : Crc32) (octet : Octet) : Crc32 =
  match octet {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      step_bit
        (step_bit
          (step_bit
            (step_bit (step_bit (step_bit (step_bit (step_bit register b0) b1) b2) b3) b4)
            b5)
          b6)
        b7
  }
```

`step_bit` feeds one input bit. The feedback bit is the input bit XOR
the register's bit 0, the bit about to be shifted out. The register
shifts right by one, so each bit moves down one place and bit 31 is
filled with `False`. When the feedback is `True`, the shifted register is
XORed with the reflected polynomial `0xEDB88320`, whose set bits are
positions 5, 8, 9, 15, 19, 20, 21, 23, 24, 26, 27, 29, 30 and 31. Bit 31
of the shifted register is `False`, so after the XOR it is the feedback
itself.

```ken
fn step_bit (register : Crc32) (input : Bool) : Crc32 =
  match register {
    MkCrc32
    r0
    r1
    r2
    r3
    r4
    r5
    r6
    r7
    r8
    r9
    r10
    r11
    r12
    r13
    r14
    r15
    r16
    r17
    r18
    r19
    r20
    r21
    r22
    r23
    r24
    r25
    r26
    r27
    r28
    r29
    r30
    r31 ↦
      let feedback =
        bool_xor r0 input
      in
        MkCrc32
          r1
          r2
          r3
          r4
          r5
          (bool_xor r6 feedback)
          r7
          r8
          (bool_xor r9 feedback)
          (bool_xor r10 feedback)
          r11
          r12
          r13
          r14
          r15
          (bool_xor r16 feedback)
          r17
          r18
          r19
          (bool_xor r20 feedback)
          (bool_xor r21 feedback)
          (bool_xor r22 feedback)
          r23
          (bool_xor r24 feedback)
          (bool_xor r25 feedback)
          r26
          (bool_xor r27 feedback)
          (bool_xor r28 feedback)
          r29
          (bool_xor r30 feedback)
          (bool_xor r31 feedback)
          feedback
  }
```

The step needs exclusive or, which is built here from the shared
`bool_not`: XOR with `True` negates, and XOR with `False` leaves the
other bit alone.

```ken
fn bool_xor (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ bool_not b;
    False ↦ b
  }
```

## 3. Using it

A log writer that produces a record as a header, a body and a trailer can
feed the three pieces as they are ready and finish once. The result is
the checksum of the whole record. The first step is `crc32_append` with
the header as the first chunk; the second cuts the rest at the body with
`crc32_update_append`, starting from the register the header left.

```ken example
import Core.Logic.Transport (cong, trans)

import Data.Collections.Derived (list_append)

import Protocol.Encoding.Crc32
  (Crc32, crc32_init, crc32_update, crc32_final, crc32, crc32_update_append, crc32_append)

import Protocol.Encoding.Varint (Octet)

theorem three_chunks
      (header : List Octet) (body : List Octet) (trailer : List Octet)
    : Equal Crc32
        (crc32 (list_append Octet header (list_append Octet body trailer)))
        (crc32_final
          (crc32_update (crc32_update (crc32_update crc32_init header) body) trailer)) =
  let
    after_header = crc32_update crc32_init header;
    rest = list_append Octet body trailer;
    split_rest = crc32_update after_header rest;
    fed_in_order = crc32_update (crc32_update after_header body) trailer
  in
    trans
      Crc32
      (crc32 (list_append Octet header rest))
      (crc32_final split_rest)
      (crc32_final fed_in_order)
      (crc32_append header rest)
      (cong
        Crc32
        Crc32
        split_rest
        fed_in_order
        crc32_final
        (crc32_update_append after_header body trailer))
```

To store a checksum beside a record, write `crc32_octets (crc32 record)`.
To check a record read back, compute the same expression over the octets
found and compare the two four-octet lists. A mismatch means the record
or its stored checksum was damaged; a match means no damage this check
can detect.

## 4. Laws & proofs

`crc32_update_append` is proved by induction on the first list. When it
is empty, both sides reduce to `crc32_update register ys`, so `Refl`
closes the goal. When it is `Cons octet rest`, both sides first feed
`octet` to `register`, and the goal becomes the same law for `rest` from
the register `step_octet register octet`, which is the recursive call.
The bit and octet steps are never inspected: the law holds for any step
function, which is why it does not pin the polynomial.

`crc32_append` unfolds `crc32` on the left to
`crc32_final (crc32_update crc32_init (list_append Octet xs ys))`, names
the two registers being compared, and applies `crc32_final` to both sides
of `crc32_update_append crc32_init xs ys` with `cong`.

## 5. Design notes

The register is a record of 32 Booleans rather than an integer. The
recurrence is then fixed Boolean rewiring that the reader can check
against the polynomial's bit positions, and the package needs no
bitwise-integer primitive. Only `crc32_value` uses integer arithmetic, to
read the finished bits as a number.

Updating one bit at a time is the slowest way to compute a CRC. Table
methods process a whole octet per lookup, but they need a 256-entry table
of 32-bit values that a reader cannot check by eye, and the laws do not
depend on how the step is computed. This package chooses the form that
states the polynomial directly.

The checksum and the running register share one type. Keeping them apart
would stop a caller from finalizing twice or from continuing after
finalizing, but it would also double the API for a log client that only
stores and compares finished values. Instead, the names and the laws make
the protocol plain: `crc32_update` takes and returns unfinished
registers, and `crc32_final` is applied once.

The two laws say nothing about the polynomial, the initial value or the
final complement: they would hold for any per-octet step. Those choices
are pinned by known answers instead, as the validation in §7 describes.

## 6. References

- **Ken specification** —
  [Protocol encoding: reflected IEEE CRC-32](../../../../spec/50-stdlib/73-protocol-encoding.md)
  — §3: the register, the bit step, the stored forms and the two laws.
- **Octet provider** —
  [Unsigned varints](Varint.ken.md)
  — `Octet` and `MkOctet`.
- **Boolean provider** —
  [Lawful classes](../../Core/Classes/LawfulClasses.ken.md)
  — `bool_not`.
- **Collections provider** —
  [Derived collections](../../Data/Collections/Derived.ken.md)
  — `list_append`.
- **Transport provider** —
  [Transport](../../Core/Logic/Transport.ken.md)
  — `cong`, and `trans` in the usage example.
- **Cyclic redundancy check** — Wikipedia —
  <https://en.wikipedia.org/wiki/Cyclic_redundancy_check>
  — orientation: polynomial division, reflected forms and what a CRC
  detects.
- **A Painless Guide to CRC Error Detection Algorithms** — Ross N.
  Williams, 1993 — <http://www.ross.net/crc/download/crc_v3.txt>
  — the parameter model (width, polynomial, reflection, initial value,
  final XOR) and the `123456789` check value.
- **RFC 1952: GZIP file format specification version 4.3** — P. Deutsch,
  IETF, 1996 — <https://www.rfc-editor.org/rfc/rfc1952>
  — §8 describes this CRC with the same initial value and final
  complement.

## 7. Trust & derivation

1. **Public API.** `Crc32` with `MkCrc32`; the operations `crc32_init`,
   `crc32_update`, `crc32_final`, `crc32`, `crc32_octets` and
   `crc32_value`; and two checked laws, `crc32_update_append` and
   `crc32_append`. The bit and octet steps, `bool_xor` and the integer
   helpers are private.
2. **Source map.**

   | Reader task | Section |
   |---|---|
   | Read the register and its bit order | [The register](#the-register) |
   | Check the bit step against the polynomial | [Bit and octet steps](#bit-and-octet-steps) |
   | Compute a checksum in one shot or in chunks | [Computing a checksum](#computing-a-checksum), [§3](#3-using-it) |
   | Store or compare a checksum | [Reading a checksum](#reading-a-checksum), [§3](#3-using-it) |
   | Read the two laws | [The laws](#the-laws) |
   | Follow the proofs | [§4](#4-laws--proofs) |
   | See why the register is Boolean | [§5](#5-design-notes) |
   | Check trust and validation | [§7](#7-trust--derivation), items 4 and 5 |

3. **Derivation.** `Bool`, `List`, `Int` and Varint's `Octet` are
   existing carriers. The register update is structural recursion on the
   input list over the private Boolean step, whose exclusive or is built
   from the lawful classes' `bool_not`. `crc32_value` uses the
   built-in `add_int` and `mul_int`. The proofs use `Refl`, the recursive
   law and `cong` only; the usage example also uses `trans`.
4. **Trusted-base delta.** Zero: both laws have checked proof bodies, and
   the package adds no `Axiom`, postulate, primitive or foreign
   operation. Inherited trust from the prelude and the providers stays
   distinct from local trust.
5. **Validation.** The
   [CRC-32 seed](../../../../conformance/stdlib/protocol-encoding/seed-crc32.md)
   states four known answers: the empty input, the `123456789` check value
   and its stored octets, a pair of inputs that differ in one bit, and a
   two-chunk computation that matches the one-shot result. The
   `cat_protocol_encoding_crc32` package test compares exact trusted
   identity sets across the package load, checks that both laws are owned
   checked bodies reaching no forbidden identity, applies both laws to
   open clients, and evaluates each seed row in the interpreter through
   `crc32_value` and `crc32_octets`. These known answers are what pin the
   polynomial, the initial value, the final complement and the stored
   order, which the laws leave open. The package test is not an official
   conformance run or CI.
