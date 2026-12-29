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

The package uses the Boolean functions and `DecEq Bool` from the lawful
classes, the transport lemmas for its proofs, `list_append` from the
derived collections, and the octet type from Varint.

```ken
import Core.Classes.LawfulClasses (DecEq_instance_Bool, IsTrue, bool_and, bool_eq, bool_not)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_value)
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
octets in list order and returns the register unchanged for empty input.
It works on four bits at a time, as described under
[Four bits at a time](#four-bits-at-a-time). What it computes is stated by
[Bit and octet steps](#bit-and-octet-steps), and `crc32_update_by_bits` in
[§4](#4-laws--proofs) proves that the two agree. `crc32_final` complements
all 32 bits. The register starts with every bit set, `0xFFFFFFFF`.

```ken
pub fn crc32 (input : List Octet) : Crc32 = crc32_final (crc32_update crc32_init input)

pub fn crc32_update (register : Crc32) (input : List Octet) : Crc32 =
  bits_of (update_halves (halves_of register) input)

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
      Cons Octet (MkOctet r0 r1 r2 r3 r4 r5 r6 r7)
      (Cons Octet (MkOctet r8 r9 r10 r11 r12 r13 r14 r15)
      (Cons Octet (MkOctet r16 r17 r18 r19 r20 r21 r22 r23)
      (Cons Octet (MkOctet r24 r25 r26 r27 r28 r29 r30 r31)
      (Nil Octet))))
  }
```

`crc32_value` is the number those bits spell: bit `i` contributes `2^i`
when it is set. It reads the stored octets as a little-endian number, so
the two views always agree. Bit 31 is an ordinary bit, not a sign, and
the result is never negative. `little_endian_int` weights each octet by
256 per position, and `octet_value` from `Protocol.Encoding.Varint` reads
one octet's eight bits as an unsigned value.

```ken
pub fn crc32_value (value : Crc32) : Int = little_endian_int (crc32_octets value)

fn little_endian_int (octets : List Octet) : Int =
  match octets {
    Nil ↦ (0 : Int);
    Cons octet rest ↦ add_int (octet_value octet) (mul_int (256 : Int) (little_endian_int rest))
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
  let
    start = halves_of register;
    between = update_halves start xs
  in
    trans
      Crc32
      (bits_of (update_halves start (list_append Octet xs ys)))
      (bits_of (update_halves between ys))
      (bits_of (update_halves (halves_of (bits_of between)) ys))
      (cong
        Halves
        Crc32
        (update_halves start (list_append Octet xs ys))
        (update_halves between ys)
        bits_of
        (update_halves_append start xs ys))
      (cong
        Halves
        Crc32
        between
        (halves_of (bits_of between))
        (λh. bits_of (update_halves h ys))
        (sym Halves (halves_of (bits_of between)) between (halves_of_bits between)))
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

The definition of the checksum updates the register one input bit at a
time, using only Boolean rewiring, with no integer arithmetic. `update_bits`
feeds a list in this way. No program runs it: it states what `crc32_update`
computes, in a form that a reader can compare with the polynomial.

```ken
fn update_bits (register : Crc32) (input : List Octet) : Crc32 =
  match input {
    Nil ↦ register;
    Cons octet rest ↦ update_bits (step_octet register octet) rest
  }
```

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
the register's bit 0, the bit about to be shifted out. `shift_bit` shifts
the register right by one, so each bit moves down one place and bit 31 is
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
      shift_bit register (bool_xor r0 input)
  }

fn shift_bit (register : Crc32) (feedback : Bool) : Crc32 =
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

### Four bits at a time

A step by bits takes the whole register apart and builds it again for every
bit. The form that runs takes four bits at once. A `Half` is one of the
sixteen values of four bits: `X5` has bits 0 and 2 set, and `XA` has bits 1
and 3 set. `Halves` is a register of eight of them, the least significant
first.

```ken
data Half = X0 | X1 | X2 | X3 | X4 | X5 | X6 | X7 | X8 | X9 | XA | XB | XC | XD | XE | XF

data Halves = MkHalves Half Half Half Half Half Half Half Half

fn update_halves (register : Halves) (input : List Octet) : Halves =
  match input {
    Nil ↦ register;
    Cons octet rest ↦ update_halves (feed_octet register octet) rest
  }

fn feed_octet (register : Halves) (octet : Octet) : Halves =
  match octet {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      feed_half (feed_half register (half_of b0 b1 b2 b3)) (half_of b4 b5 b6 b7)
  }

fn feed_half (register : Halves) (input : Half) : Halves =
  match register {
    MkHalves r0 r1 r2 r3 r4 r5 r6 r7 ↦ shift_half (half_xor r0 input) r1 r2 r3 r4 r5 r6 r7
  }
```

Four steps by bits shift the register by one `Half`. The four feedback bits
are the `Half` that leaves the register XOR the input. They decide what the
other seven are XORed with, and what comes in at the top. `shift_half` has
one arm for each of the sixteen feedbacks. Its constants are the polynomial
after four steps: for the feedback `X1` they spell `0x1DB71064`, for `X2`
`0x3B6E20C8`, and so on.

```ken
fn shift_half
      (feedback : Half)
      (r1 : Half)
      (r2 : Half)
      (r3 : Half)
      (r4 : Half)
      (r5 : Half)
      (r6 : Half)
      (r7 : Half)
    : Halves =
  match feedback {
    X0 ↦ MkHalves r1 r2 r3 r4 r5 r6 r7 X0;
    X1 ↦ MkHalves (flip4 r1) (flip6 r2) r3 (flip1 r4) (flip7 r5) (flipB r6) (flipD r7) X1;
    X2 ↦ MkHalves (flip8 r1) (flipC r2) r3 (flip2 r4) (flipE r5) (flip6 r6) (flipB r7) X3;
    X3 ↦ MkHalves (flipC r1) (flipA r2) r3 (flip3 r4) (flip9 r5) (flipD r6) (flip6 r7) X2;
    X4 ↦ MkHalves r1 (flip9 r2) (flip1 r3) (flip4 r4) (flipC r5) (flipD r6) (flip6 r7) X7;
    X5 ↦
      MkHalves (flip4 r1) (flipF r2) (flip1 r3) (flip5 r4) (flipB r5) (flip6 r6) (flipB r7) X6;
    X6 ↦
      MkHalves (flip8 r1) (flip5 r2) (flip1 r3) (flip6 r4) (flip2 r5) (flipB r6) (flipD r7) X4;
    X7 ↦ MkHalves (flipC r1) (flip3 r2) (flip1 r3) (flip7 r4) (flip5 r5) r6 r7 X5;
    X8 ↦ MkHalves r1 (flip2 r2) (flip3 r3) (flip8 r4) (flip8 r5) (flipB r6) (flipD r7) XE;
    X9 ↦ MkHalves (flip4 r1) (flip4 r2) (flip3 r3) (flip9 r4) (flipF r5) r6 r7 XF;
    XA ↦
      MkHalves (flip8 r1) (flipE r2) (flip3 r3) (flipA r4) (flip6 r5) (flipD r6) (flip6 r7) XD;
    XB ↦
      MkHalves (flipC r1) (flip8 r2) (flip3 r3) (flipB r4) (flip1 r5) (flip6 r6) (flipB r7) XC;
    XC ↦ MkHalves r1 (flipB r2) (flip2 r3) (flipC r4) (flip4 r5) (flip6 r6) (flipB r7) X9;
    XD ↦
      MkHalves (flip4 r1) (flipD r2) (flip2 r3) (flipD r4) (flip3 r5) (flipD r6) (flip6 r7) X8;
    XE ↦ MkHalves (flip8 r1) (flip7 r2) (flip2 r3) (flipE r4) (flipA r5) r6 r7 XA;
    XF ↦
      MkHalves (flipC r1) (flip1 r2) (flip2 r3) (flipF r4) (flipD r5) (flipB r6) (flipD r7) XB
  }
```

`half_xor h mask` is the XOR of four bits with four bits. For a mask that is
known it is one of fifteen fixed exchanges: `flip5` exchanges each value with
the one that differs from it in bits 0 and 2.

```ken
fn half_xor (h : Half) (mask : Half) : Half =
  match mask {
    X0 ↦ h;
    X1 ↦ flip1 h;
    X2 ↦ flip2 h;
    X3 ↦ flip3 h;
    X4 ↦ flip4 h;
    X5 ↦ flip5 h;
    X6 ↦ flip6 h;
    X7 ↦ flip7 h;
    X8 ↦ flip8 h;
    X9 ↦ flip9 h;
    XA ↦ flipA h;
    XB ↦ flipB h;
    XC ↦ flipC h;
    XD ↦ flipD h;
    XE ↦ flipE h;
    XF ↦ flipF h
  }

fn flip1 (h : Half) : Half =
  match h {
    X0 ↦ X1;
    X1 ↦ X0;
    X2 ↦ X3;
    X3 ↦ X2;
    X4 ↦ X5;
    X5 ↦ X4;
    X6 ↦ X7;
    X7 ↦ X6;
    X8 ↦ X9;
    X9 ↦ X8;
    XA ↦ XB;
    XB ↦ XA;
    XC ↦ XD;
    XD ↦ XC;
    XE ↦ XF;
    XF ↦ XE
  }

fn flip2 (h : Half) : Half =
  match h {
    X0 ↦ X2;
    X1 ↦ X3;
    X2 ↦ X0;
    X3 ↦ X1;
    X4 ↦ X6;
    X5 ↦ X7;
    X6 ↦ X4;
    X7 ↦ X5;
    X8 ↦ XA;
    X9 ↦ XB;
    XA ↦ X8;
    XB ↦ X9;
    XC ↦ XE;
    XD ↦ XF;
    XE ↦ XC;
    XF ↦ XD
  }

fn flip3 (h : Half) : Half =
  match h {
    X0 ↦ X3;
    X1 ↦ X2;
    X2 ↦ X1;
    X3 ↦ X0;
    X4 ↦ X7;
    X5 ↦ X6;
    X6 ↦ X5;
    X7 ↦ X4;
    X8 ↦ XB;
    X9 ↦ XA;
    XA ↦ X9;
    XB ↦ X8;
    XC ↦ XF;
    XD ↦ XE;
    XE ↦ XD;
    XF ↦ XC
  }

fn flip4 (h : Half) : Half =
  match h {
    X0 ↦ X4;
    X1 ↦ X5;
    X2 ↦ X6;
    X3 ↦ X7;
    X4 ↦ X0;
    X5 ↦ X1;
    X6 ↦ X2;
    X7 ↦ X3;
    X8 ↦ XC;
    X9 ↦ XD;
    XA ↦ XE;
    XB ↦ XF;
    XC ↦ X8;
    XD ↦ X9;
    XE ↦ XA;
    XF ↦ XB
  }

fn flip5 (h : Half) : Half =
  match h {
    X0 ↦ X5;
    X1 ↦ X4;
    X2 ↦ X7;
    X3 ↦ X6;
    X4 ↦ X1;
    X5 ↦ X0;
    X6 ↦ X3;
    X7 ↦ X2;
    X8 ↦ XD;
    X9 ↦ XC;
    XA ↦ XF;
    XB ↦ XE;
    XC ↦ X9;
    XD ↦ X8;
    XE ↦ XB;
    XF ↦ XA
  }

fn flip6 (h : Half) : Half =
  match h {
    X0 ↦ X6;
    X1 ↦ X7;
    X2 ↦ X4;
    X3 ↦ X5;
    X4 ↦ X2;
    X5 ↦ X3;
    X6 ↦ X0;
    X7 ↦ X1;
    X8 ↦ XE;
    X9 ↦ XF;
    XA ↦ XC;
    XB ↦ XD;
    XC ↦ XA;
    XD ↦ XB;
    XE ↦ X8;
    XF ↦ X9
  }

fn flip7 (h : Half) : Half =
  match h {
    X0 ↦ X7;
    X1 ↦ X6;
    X2 ↦ X5;
    X3 ↦ X4;
    X4 ↦ X3;
    X5 ↦ X2;
    X6 ↦ X1;
    X7 ↦ X0;
    X8 ↦ XF;
    X9 ↦ XE;
    XA ↦ XD;
    XB ↦ XC;
    XC ↦ XB;
    XD ↦ XA;
    XE ↦ X9;
    XF ↦ X8
  }

fn flip8 (h : Half) : Half =
  match h {
    X0 ↦ X8;
    X1 ↦ X9;
    X2 ↦ XA;
    X3 ↦ XB;
    X4 ↦ XC;
    X5 ↦ XD;
    X6 ↦ XE;
    X7 ↦ XF;
    X8 ↦ X0;
    X9 ↦ X1;
    XA ↦ X2;
    XB ↦ X3;
    XC ↦ X4;
    XD ↦ X5;
    XE ↦ X6;
    XF ↦ X7
  }

fn flip9 (h : Half) : Half =
  match h {
    X0 ↦ X9;
    X1 ↦ X8;
    X2 ↦ XB;
    X3 ↦ XA;
    X4 ↦ XD;
    X5 ↦ XC;
    X6 ↦ XF;
    X7 ↦ XE;
    X8 ↦ X1;
    X9 ↦ X0;
    XA ↦ X3;
    XB ↦ X2;
    XC ↦ X5;
    XD ↦ X4;
    XE ↦ X7;
    XF ↦ X6
  }

fn flipA (h : Half) : Half =
  match h {
    X0 ↦ XA;
    X1 ↦ XB;
    X2 ↦ X8;
    X3 ↦ X9;
    X4 ↦ XE;
    X5 ↦ XF;
    X6 ↦ XC;
    X7 ↦ XD;
    X8 ↦ X2;
    X9 ↦ X3;
    XA ↦ X0;
    XB ↦ X1;
    XC ↦ X6;
    XD ↦ X7;
    XE ↦ X4;
    XF ↦ X5
  }

fn flipB (h : Half) : Half =
  match h {
    X0 ↦ XB;
    X1 ↦ XA;
    X2 ↦ X9;
    X3 ↦ X8;
    X4 ↦ XF;
    X5 ↦ XE;
    X6 ↦ XD;
    X7 ↦ XC;
    X8 ↦ X3;
    X9 ↦ X2;
    XA ↦ X1;
    XB ↦ X0;
    XC ↦ X7;
    XD ↦ X6;
    XE ↦ X5;
    XF ↦ X4
  }

fn flipC (h : Half) : Half =
  match h {
    X0 ↦ XC;
    X1 ↦ XD;
    X2 ↦ XE;
    X3 ↦ XF;
    X4 ↦ X8;
    X5 ↦ X9;
    X6 ↦ XA;
    X7 ↦ XB;
    X8 ↦ X4;
    X9 ↦ X5;
    XA ↦ X6;
    XB ↦ X7;
    XC ↦ X0;
    XD ↦ X1;
    XE ↦ X2;
    XF ↦ X3
  }

fn flipD (h : Half) : Half =
  match h {
    X0 ↦ XD;
    X1 ↦ XC;
    X2 ↦ XF;
    X3 ↦ XE;
    X4 ↦ X9;
    X5 ↦ X8;
    X6 ↦ XB;
    X7 ↦ XA;
    X8 ↦ X5;
    X9 ↦ X4;
    XA ↦ X7;
    XB ↦ X6;
    XC ↦ X1;
    XD ↦ X0;
    XE ↦ X3;
    XF ↦ X2
  }

fn flipE (h : Half) : Half =
  match h {
    X0 ↦ XE;
    X1 ↦ XF;
    X2 ↦ XC;
    X3 ↦ XD;
    X4 ↦ XA;
    X5 ↦ XB;
    X6 ↦ X8;
    X7 ↦ X9;
    X8 ↦ X6;
    X9 ↦ X7;
    XA ↦ X4;
    XB ↦ X5;
    XC ↦ X2;
    XD ↦ X3;
    XE ↦ X0;
    XF ↦ X1
  }

fn flipF (h : Half) : Half =
  match h {
    X0 ↦ XF;
    X1 ↦ XE;
    X2 ↦ XD;
    X3 ↦ XC;
    X4 ↦ XB;
    X5 ↦ XA;
    X6 ↦ X9;
    X7 ↦ X8;
    X8 ↦ X7;
    X9 ↦ X6;
    XA ↦ X5;
    XB ↦ X4;
    XC ↦ X3;
    XD ↦ X2;
    XE ↦ X1;
    XF ↦ X0
  }
```

`half_of` packs four bits, least significant first, and `half_bit0` to
`half_bit3` read them. `halves_of` and `bits_of` convert a whole register.
`crc32_update` does so once for each chunk, not for each octet.

```ken
fn half_of (b0 : Bool) (b1 : Bool) (b2 : Bool) (b3 : Bool) : Half =
  match b0 {
    True ↦
      match b1 {
        True ↦
          match b2 {
            True ↦
              match b3 {
                True ↦ XF;
                False ↦ X7
              };
            False ↦
              match b3 {
                True ↦ XB;
                False ↦ X3
              }
          };
        False ↦
          match b2 {
            True ↦
              match b3 {
                True ↦ XD;
                False ↦ X5
              };
            False ↦
              match b3 {
                True ↦ X9;
                False ↦ X1
              }
          }
      };
    False ↦
      match b1 {
        True ↦
          match b2 {
            True ↦
              match b3 {
                True ↦ XE;
                False ↦ X6
              };
            False ↦
              match b3 {
                True ↦ XA;
                False ↦ X2
              }
          };
        False ↦
          match b2 {
            True ↦
              match b3 {
                True ↦ XC;
                False ↦ X4
              };
            False ↦
              match b3 {
                True ↦ X8;
                False ↦ X0
              }
          }
      }
  }

fn half_bit0 (h : Half) : Bool =
  match h {
    X0 ↦ False;
    X1 ↦ True;
    X2 ↦ False;
    X3 ↦ True;
    X4 ↦ False;
    X5 ↦ True;
    X6 ↦ False;
    X7 ↦ True;
    X8 ↦ False;
    X9 ↦ True;
    XA ↦ False;
    XB ↦ True;
    XC ↦ False;
    XD ↦ True;
    XE ↦ False;
    XF ↦ True
  }

fn half_bit1 (h : Half) : Bool =
  match h {
    X0 ↦ False;
    X1 ↦ False;
    X2 ↦ True;
    X3 ↦ True;
    X4 ↦ False;
    X5 ↦ False;
    X6 ↦ True;
    X7 ↦ True;
    X8 ↦ False;
    X9 ↦ False;
    XA ↦ True;
    XB ↦ True;
    XC ↦ False;
    XD ↦ False;
    XE ↦ True;
    XF ↦ True
  }

fn half_bit2 (h : Half) : Bool =
  match h {
    X0 ↦ False;
    X1 ↦ False;
    X2 ↦ False;
    X3 ↦ False;
    X4 ↦ True;
    X5 ↦ True;
    X6 ↦ True;
    X7 ↦ True;
    X8 ↦ False;
    X9 ↦ False;
    XA ↦ False;
    XB ↦ False;
    XC ↦ True;
    XD ↦ True;
    XE ↦ True;
    XF ↦ True
  }

fn half_bit3 (h : Half) : Bool =
  match h {
    X0 ↦ False;
    X1 ↦ False;
    X2 ↦ False;
    X3 ↦ False;
    X4 ↦ False;
    X5 ↦ False;
    X6 ↦ False;
    X7 ↦ False;
    X8 ↦ True;
    X9 ↦ True;
    XA ↦ True;
    XB ↦ True;
    XC ↦ True;
    XD ↦ True;
    XE ↦ True;
    XF ↦ True
  }

fn halves_of (register : Crc32) : Halves =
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
      MkHalves
        (half_of r0 r1 r2 r3)
        (half_of r4 r5 r6 r7)
        (half_of r8 r9 r10 r11)
        (half_of r12 r13 r14 r15)
        (half_of r16 r17 r18 r19)
        (half_of r20 r21 r22 r23)
        (half_of r24 r25 r26 r27)
        (half_of r28 r29 r30 r31)
  }

fn bits_of (register : Halves) : Crc32 =
  match register {
    MkHalves r0 r1 r2 r3 r4 r5 r6 r7 ↦
      MkCrc32
        (half_bit0 r0)
        (half_bit1 r0)
        (half_bit2 r0)
        (half_bit3 r0)
        (half_bit0 r1)
        (half_bit1 r1)
        (half_bit2 r1)
        (half_bit3 r1)
        (half_bit0 r2)
        (half_bit1 r2)
        (half_bit2 r2)
        (half_bit3 r2)
        (half_bit0 r3)
        (half_bit1 r3)
        (half_bit2 r3)
        (half_bit3 r3)
        (half_bit0 r4)
        (half_bit1 r4)
        (half_bit2 r4)
        (half_bit3 r4)
        (half_bit0 r5)
        (half_bit1 r5)
        (half_bit2 r5)
        (half_bit3 r5)
        (half_bit0 r6)
        (half_bit1 r6)
        (half_bit2 r6)
        (half_bit3 r6)
        (half_bit0 r7)
        (half_bit1 r7)
        (half_bit2 r7)
        (half_bit3 r7)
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

`crc32_update_by_bits` says that the form that runs computes the form by
bits, for every register and every input. The proof goes from four bits to
an octet and from there to a list.

### Checks over all halves

`Four` is four bits as plain Booleans, and `four_of` reads those of a
`Half`. A property of four Booleans that can be computed is proved by
computing it for all sixteen cases: `every_four` does so, and
`every_four_at` uses the result for any four bits. `every_half` does the
same for a `Half`.

```ken
data Four = MkFour Bool Bool Bool Bool

fn four_of (h : Half) : Four = MkFour (half_bit0 h) (half_bit1 h) (half_bit2 h) (half_bit3 h)

fn four_eq (x : Four) (y : Four) : Bool =
  match x {
    MkFour a b c d ↦
      match y {
        MkFour i j k l ↦
          bool_and (bool_eq a i) (bool_and (bool_eq b j) (bool_and (bool_eq c k) (bool_eq d l)))
      }
  }

theorem four_eq_sound (x : Four) : (y : Four) → IsTrue (four_eq x y) → Equal Four x y =
  match x {
    MkFour a b c d ↦
      λy.
        match y {
          MkFour i j k l ↦
            λsame.
              let
                from_c = bool_and (bool_eq c k) (bool_eq d l);
                from_b = bool_and (bool_eq b j) from_c;
                after_a = bool_and::right (bool_eq a i) from_b same;
                after_b = bool_and::right (bool_eq b j) from_c after_a
              in
                ((DecEq_instance_Bool).sound a i (bool_and::left (bool_eq a i) from_b same),
                  (DecEq_instance_Bool).sound b j (bool_and::left (bool_eq b j) from_c after_a),
                  (DecEq_instance_Bool).sound
                    c
                    k
                    (bool_and::left (bool_eq c k) (bool_eq d l) after_b),
                  (DecEq_instance_Bool).sound
                    d
                    l
                    (bool_and::right (bool_eq c k) (bool_eq d l) after_b))
        }
  }

fn either (p : Bool → Bool) : Bool = bool_and (p True) (p False)

theorem either_at (p : Bool → Bool) (all : IsTrue (either p)) (b : Bool) : IsTrue (p b) =
  match b {
    True ↦ bool_and::left (p True) (p False) all;
    False ↦ bool_and::right (p True) (p False) all
  }

fn every_four (p : Bool → Bool → Bool → Bool → Bool) : Bool =
  either (λa. either (λb. either (λc. either (p a b c))))

theorem every_four_at
      (p : Bool → Bool → Bool → Bool → Bool)
      (all : IsTrue (every_four p))
      (a : Bool)
      (b : Bool)
      (c : Bool)
      (d : Bool)
    : IsTrue (p a b c d) =
  either_at
    (p a b c)
    (either_at
      (λz. either (p a b z))
      (either_at
        (λy. either (λz. either (p a y z)))
        (either_at (λx. either (λy. either (λz. either (p x y z)))) all a)
        b)
      c)
    d

theorem half_of_bits
      (h : Half)
    : Equal Half (half_of (half_bit0 h) (half_bit1 h) (half_bit2 h) (half_bit3 h)) h =
  match h {
    X0 ↦ Proved;
    X1 ↦ Proved;
    X2 ↦ Proved;
    X3 ↦ Proved;
    X4 ↦ Proved;
    X5 ↦ Proved;
    X6 ↦ Proved;
    X7 ↦ Proved;
    X8 ↦ Proved;
    X9 ↦ Proved;
    XA ↦ Proved;
    XB ↦ Proved;
    XC ↦ Proved;
    XD ↦ Proved;
    XE ↦ Proved;
    XF ↦ Proved
  }

fn every_half (p : Half → Bool) : Bool = every_four (λa b c d. p (half_of a b c d))

theorem every_half_at
      (p : Half → Bool) (all : IsTrue (every_half p)) (h : Half)
    : IsTrue (p h) =
  J
    (λx _. IsTrue (p x))
    (every_four_at
      (λa b c d. p (half_of a b c d))
      all
      (half_bit0 h)
      (half_bit1 h)
      (half_bit2 h)
      (half_bit3 h))
    (half_of_bits h)
```

Two facts are proved in this way. Packing four bits and reading them gives
the same bits, and `half_xor` is the XOR of each bit.

```ken
theorem bits_of_half
      (a : Bool) (b : Bool) (c : Bool) (d : Bool)
    : Equal Four (four_of (half_of a b c d)) (MkFour a b c d) =
  four_eq_sound
    (four_of (half_of a b c d))
    (MkFour a b c d)
    (every_four_at
      (λw x y z. four_eq (four_of (half_of w x y z)) (MkFour w x y z))
      Proved
      a
      b
      c
      d)

fn four_xor (h : Half) (mask : Half) : Four =
  MkFour
    (bool_xor (half_bit0 h) (half_bit0 mask))
    (bool_xor (half_bit1 h) (half_bit1 mask))
    (bool_xor (half_bit2 h) (half_bit2 mask))
    (bool_xor (half_bit3 h) (half_bit3 mask))

fn xor_agrees (h : Half) (mask : Half) : Bool =
  four_eq (four_of (half_xor h mask)) (four_xor h mask)

theorem half_xor_bits
      (h : Half) (mask : Half)
    : Equal Four (four_of (half_xor h mask)) (four_xor h mask) =
  four_eq_sound
    (four_of (half_xor h mask))
    (four_xor h mask)
    (every_half_at (xor_agrees h) (every_half_at (λx. every_half (xor_agrees x)) Proved h) mask)
```

### Four shifts at once

`shift_by_masks` is `shift_half` with its constants as functions of the
feedback: `mask0` to `mask6` for the seven halves that move down, and `mask7`
for the one that comes in. The two agree in each of the sixteen arms.

```ken
fn mask0 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ X4;
    X2 ↦ X8;
    X3 ↦ XC;
    X4 ↦ X0;
    X5 ↦ X4;
    X6 ↦ X8;
    X7 ↦ XC;
    X8 ↦ X0;
    X9 ↦ X4;
    XA ↦ X8;
    XB ↦ XC;
    XC ↦ X0;
    XD ↦ X4;
    XE ↦ X8;
    XF ↦ XC
  }

fn mask1 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ X6;
    X2 ↦ XC;
    X3 ↦ XA;
    X4 ↦ X9;
    X5 ↦ XF;
    X6 ↦ X5;
    X7 ↦ X3;
    X8 ↦ X2;
    X9 ↦ X4;
    XA ↦ XE;
    XB ↦ X8;
    XC ↦ XB;
    XD ↦ XD;
    XE ↦ X7;
    XF ↦ X1
  }

fn mask2 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ X0;
    X2 ↦ X0;
    X3 ↦ X0;
    X4 ↦ X1;
    X5 ↦ X1;
    X6 ↦ X1;
    X7 ↦ X1;
    X8 ↦ X3;
    X9 ↦ X3;
    XA ↦ X3;
    XB ↦ X3;
    XC ↦ X2;
    XD ↦ X2;
    XE ↦ X2;
    XF ↦ X2
  }

fn mask3 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ X1;
    X2 ↦ X2;
    X3 ↦ X3;
    X4 ↦ X4;
    X5 ↦ X5;
    X6 ↦ X6;
    X7 ↦ X7;
    X8 ↦ X8;
    X9 ↦ X9;
    XA ↦ XA;
    XB ↦ XB;
    XC ↦ XC;
    XD ↦ XD;
    XE ↦ XE;
    XF ↦ XF
  }

fn mask4 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ X7;
    X2 ↦ XE;
    X3 ↦ X9;
    X4 ↦ XC;
    X5 ↦ XB;
    X6 ↦ X2;
    X7 ↦ X5;
    X8 ↦ X8;
    X9 ↦ XF;
    XA ↦ X6;
    XB ↦ X1;
    XC ↦ X4;
    XD ↦ X3;
    XE ↦ XA;
    XF ↦ XD
  }

fn mask5 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ XB;
    X2 ↦ X6;
    X3 ↦ XD;
    X4 ↦ XD;
    X5 ↦ X6;
    X6 ↦ XB;
    X7 ↦ X0;
    X8 ↦ XB;
    X9 ↦ X0;
    XA ↦ XD;
    XB ↦ X6;
    XC ↦ X6;
    XD ↦ XD;
    XE ↦ X0;
    XF ↦ XB
  }

fn mask6 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ XD;
    X2 ↦ XB;
    X3 ↦ X6;
    X4 ↦ X6;
    X5 ↦ XB;
    X6 ↦ XD;
    X7 ↦ X0;
    X8 ↦ XD;
    X9 ↦ X0;
    XA ↦ X6;
    XB ↦ XB;
    XC ↦ XB;
    XD ↦ X6;
    XE ↦ X0;
    XF ↦ XD
  }

fn mask7 (feedback : Half) : Half =
  match feedback {
    X0 ↦ X0;
    X1 ↦ X1;
    X2 ↦ X3;
    X3 ↦ X2;
    X4 ↦ X7;
    X5 ↦ X6;
    X6 ↦ X4;
    X7 ↦ X5;
    X8 ↦ XE;
    X9 ↦ XF;
    XA ↦ XD;
    XB ↦ XC;
    XC ↦ X9;
    XD ↦ X8;
    XE ↦ XA;
    XF ↦ XB
  }

fn shift_by_masks
      (feedback : Half)
      (r1 : Half)
      (r2 : Half)
      (r3 : Half)
      (r4 : Half)
      (r5 : Half)
      (r6 : Half)
      (r7 : Half)
    : Halves =
  MkHalves
    (half_xor r1 (mask0 feedback))
    (half_xor r2 (mask1 feedback))
    (half_xor r3 (mask2 feedback))
    (half_xor r4 (mask3 feedback))
    (half_xor r5 (mask4 feedback))
    (half_xor r6 (mask5 feedback))
    (half_xor r7 (mask6 feedback))
    (mask7 feedback)

theorem shift_half_masks
      (feedback : Half)
      (r1 : Half)
      (r2 : Half)
      (r3 : Half)
      (r4 : Half)
      (r5 : Half)
      (r6 : Half)
      (r7 : Half)
    : Equal Halves
        (shift_half feedback r1 r2 r3 r4 r5 r6 r7)
        (shift_by_masks feedback r1 r2 r3 r4 r5 r6 r7) =
  match feedback {
    X0 ↦ Refl;
    X1 ↦ Refl;
    X2 ↦ Refl;
    X3 ↦ Refl;
    X4 ↦ Refl;
    X5 ↦ Refl;
    X6 ↦ Refl;
    X7 ↦ Refl;
    X8 ↦ Refl;
    X9 ↦ Refl;
    XA ↦ Refl;
    XB ↦ Refl;
    XC ↦ Refl;
    XD ↦ Refl;
    XE ↦ Refl;
    XF ↦ Refl
  }
```

`four_shifts` is `shift_bit` four times. Each bit of its result is one bit of
the old register, or none, XOR a bit that depends only on the feedback. It is
therefore enough to know the result for a register `filled` with one bit:
`masked_shifts` computes it for both bits and all feedbacks.
`shift_by_masks_bits` then takes the 32 bits one by one. The four bits that
leave the register, `z0` to `z3`, do not matter. The equations are grouped by
four bits, in `Fours`, so that none of them stands deep inside a tuple.

```ken
fn four_shifts (register : Crc32) (f0 : Bool) (f1 : Bool) (f2 : Bool) (f3 : Bool) : Crc32 =
  shift_bit (shift_bit (shift_bit (shift_bit register f0) f1) f2) f3

fn filled (a : Bool) : Crc32 =
  MkCrc32 a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a

fn masked (feedback : Half) (a : Bool) : Crc32 =
  MkCrc32
    (bool_xor a (half_bit0 (mask0 feedback)))
    (bool_xor a (half_bit1 (mask0 feedback)))
    (bool_xor a (half_bit2 (mask0 feedback)))
    (bool_xor a (half_bit3 (mask0 feedback)))
    (bool_xor a (half_bit0 (mask1 feedback)))
    (bool_xor a (half_bit1 (mask1 feedback)))
    (bool_xor a (half_bit2 (mask1 feedback)))
    (bool_xor a (half_bit3 (mask1 feedback)))
    (bool_xor a (half_bit0 (mask2 feedback)))
    (bool_xor a (half_bit1 (mask2 feedback)))
    (bool_xor a (half_bit2 (mask2 feedback)))
    (bool_xor a (half_bit3 (mask2 feedback)))
    (bool_xor a (half_bit0 (mask3 feedback)))
    (bool_xor a (half_bit1 (mask3 feedback)))
    (bool_xor a (half_bit2 (mask3 feedback)))
    (bool_xor a (half_bit3 (mask3 feedback)))
    (bool_xor a (half_bit0 (mask4 feedback)))
    (bool_xor a (half_bit1 (mask4 feedback)))
    (bool_xor a (half_bit2 (mask4 feedback)))
    (bool_xor a (half_bit3 (mask4 feedback)))
    (bool_xor a (half_bit0 (mask5 feedback)))
    (bool_xor a (half_bit1 (mask5 feedback)))
    (bool_xor a (half_bit2 (mask5 feedback)))
    (bool_xor a (half_bit3 (mask5 feedback)))
    (bool_xor a (half_bit0 (mask6 feedback)))
    (bool_xor a (half_bit1 (mask6 feedback)))
    (bool_xor a (half_bit2 (mask6 feedback)))
    (bool_xor a (half_bit3 (mask6 feedback)))
    (half_bit0 (mask7 feedback))
    (half_bit1 (mask7 feedback))
    (half_bit2 (mask7 feedback))
    (half_bit3 (mask7 feedback))

data Fours = MkFours Four Four Four Four Four Four Four Four

fn fours_of (register : Crc32) : Fours =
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
      MkFours
        (MkFour r0 r1 r2 r3)
        (MkFour r4 r5 r6 r7)
        (MkFour r8 r9 r10 r11)
        (MkFour r12 r13 r14 r15)
        (MkFour r16 r17 r18 r19)
        (MkFour r20 r21 r22 r23)
        (MkFour r24 r25 r26 r27)
        (MkFour r28 r29 r30 r31)
  }

fn joined_fours (groups : Fours) : Crc32 =
  match groups {
    MkFours g0 g1 g2 g3 g4 g5 g6 g7 ↦
      MkCrc32
        (four_bit0 g0)
        (four_bit1 g0)
        (four_bit2 g0)
        (four_bit3 g0)
        (four_bit0 g1)
        (four_bit1 g1)
        (four_bit2 g1)
        (four_bit3 g1)
        (four_bit0 g2)
        (four_bit1 g2)
        (four_bit2 g2)
        (four_bit3 g2)
        (four_bit0 g3)
        (four_bit1 g3)
        (four_bit2 g3)
        (four_bit3 g3)
        (four_bit0 g4)
        (four_bit1 g4)
        (four_bit2 g4)
        (four_bit3 g4)
        (four_bit0 g5)
        (four_bit1 g5)
        (four_bit2 g5)
        (four_bit3 g5)
        (four_bit0 g6)
        (four_bit1 g6)
        (four_bit2 g6)
        (four_bit3 g6)
        (four_bit0 g7)
        (four_bit1 g7)
        (four_bit2 g7)
        (four_bit3 g7)
  }

fn four_bit0 (group : Four) : Bool =
  match group {
    MkFour b0 b1 b2 b3 ↦ b0
  }

fn four_bit1 (group : Four) : Bool =
  match group {
    MkFour b0 b1 b2 b3 ↦ b1
  }

fn four_bit2 (group : Four) : Bool =
  match group {
    MkFour b0 b1 b2 b3 ↦ b2
  }

fn four_bit3 (group : Four) : Bool =
  match group {
    MkFour b0 b1 b2 b3 ↦ b3
  }

theorem masked_shifts
      (feedback : Half) (a : Bool)
    : Equal Fours
        (fours_of (masked feedback a))
        (fours_of
          (four_shifts
            (filled a)
            (half_bit0 feedback)
            (half_bit1 feedback)
            (half_bit2 feedback)
            (half_bit3 feedback))) =
  match a {
    True ↦
      match feedback {
        X0 ↦ Refl;
        X1 ↦ Refl;
        X2 ↦ Refl;
        X3 ↦ Refl;
        X4 ↦ Refl;
        X5 ↦ Refl;
        X6 ↦ Refl;
        X7 ↦ Refl;
        X8 ↦ Refl;
        X9 ↦ Refl;
        XA ↦ Refl;
        XB ↦ Refl;
        XC ↦ Refl;
        XD ↦ Refl;
        XE ↦ Refl;
        XF ↦ Refl
      };
    False ↦
      match feedback {
        X0 ↦ Refl;
        X1 ↦ Refl;
        X2 ↦ Refl;
        X3 ↦ Refl;
        X4 ↦ Refl;
        X5 ↦ Refl;
        X6 ↦ Refl;
        X7 ↦ Refl;
        X8 ↦ Refl;
        X9 ↦ Refl;
        XA ↦ Refl;
        XB ↦ Refl;
        XC ↦ Refl;
        XD ↦ Refl;
        XE ↦ Refl;
        XF ↦ Refl
      }
  }

theorem shift_by_masks_fours
      (feedback : Half)
      (z0 : Bool)
      (z1 : Bool)
      (z2 : Bool)
      (z3 : Bool)
      (r1 : Half)
      (r2 : Half)
      (r3 : Half)
      (r4 : Half)
      (r5 : Half)
      (r6 : Half)
      (r7 : Half)
    : Equal Fours
        (fours_of (bits_of (shift_by_masks feedback r1 r2 r3 r4 r5 r6 r7)))
        (fours_of
          (four_shifts
            (MkCrc32
              z0
              z1
              z2
              z3
              (half_bit0 r1)
              (half_bit1 r1)
              (half_bit2 r1)
              (half_bit3 r1)
              (half_bit0 r2)
              (half_bit1 r2)
              (half_bit2 r2)
              (half_bit3 r2)
              (half_bit0 r3)
              (half_bit1 r3)
              (half_bit2 r3)
              (half_bit3 r3)
              (half_bit0 r4)
              (half_bit1 r4)
              (half_bit2 r4)
              (half_bit3 r4)
              (half_bit0 r5)
              (half_bit1 r5)
              (half_bit2 r5)
              (half_bit3 r5)
              (half_bit0 r6)
              (half_bit1 r6)
              (half_bit2 r6)
              (half_bit3 r6)
              (half_bit0 r7)
              (half_bit1 r7)
              (half_bit2 r7)
              (half_bit3 r7))
            (half_bit0 feedback)
            (half_bit1 feedback)
            (half_bit2 feedback)
            (half_bit3 feedback))) =
  ((J
    (λb _.Equal Bool (half_bit0 (half_xor r1 (mask0 feedback))) b)
    (half_xor_bits r1 (mask0 feedback)).1
    (masked_shifts feedback (half_bit0 r1)).1.1,
    J
      (λb _.Equal Bool (half_bit1 (half_xor r1 (mask0 feedback))) b)
      (half_xor_bits r1 (mask0 feedback)).2.1
      (masked_shifts feedback (half_bit1 r1)).1.2.1,
    J
      (λb _.Equal Bool (half_bit2 (half_xor r1 (mask0 feedback))) b)
      (half_xor_bits r1 (mask0 feedback)).2.2.1
      (masked_shifts feedback (half_bit2 r1)).1.2.2.1,
    J
      (λb _.Equal Bool (half_bit3 (half_xor r1 (mask0 feedback))) b)
      (half_xor_bits r1 (mask0 feedback)).2.2.2
      (masked_shifts feedback (half_bit3 r1)).1.2.2.2),
    (J
      (λb _.Equal Bool (half_bit0 (half_xor r2 (mask1 feedback))) b)
      (half_xor_bits r2 (mask1 feedback)).1
      (masked_shifts feedback (half_bit0 r2)).2.1.1,
      J
        (λb _.Equal Bool (half_bit1 (half_xor r2 (mask1 feedback))) b)
        (half_xor_bits r2 (mask1 feedback)).2.1
        (masked_shifts feedback (half_bit1 r2)).2.1.2.1,
      J
        (λb _.Equal Bool (half_bit2 (half_xor r2 (mask1 feedback))) b)
        (half_xor_bits r2 (mask1 feedback)).2.2.1
        (masked_shifts feedback (half_bit2 r2)).2.1.2.2.1,
      J
        (λb _.Equal Bool (half_bit3 (half_xor r2 (mask1 feedback))) b)
        (half_xor_bits r2 (mask1 feedback)).2.2.2
        (masked_shifts feedback (half_bit3 r2)).2.1.2.2.2),
    (J
      (λb _.Equal Bool (half_bit0 (half_xor r3 (mask2 feedback))) b)
      (half_xor_bits r3 (mask2 feedback)).1
      (masked_shifts feedback (half_bit0 r3)).2.2.1.1,
      J
        (λb _.Equal Bool (half_bit1 (half_xor r3 (mask2 feedback))) b)
        (half_xor_bits r3 (mask2 feedback)).2.1
        (masked_shifts feedback (half_bit1 r3)).2.2.1.2.1,
      J
        (λb _.Equal Bool (half_bit2 (half_xor r3 (mask2 feedback))) b)
        (half_xor_bits r3 (mask2 feedback)).2.2.1
        (masked_shifts feedback (half_bit2 r3)).2.2.1.2.2.1,
      J
        (λb _.Equal Bool (half_bit3 (half_xor r3 (mask2 feedback))) b)
        (half_xor_bits r3 (mask2 feedback)).2.2.2
        (masked_shifts feedback (half_bit3 r3)).2.2.1.2.2.2),
    (J
      (λb _.Equal Bool (half_bit0 (half_xor r4 (mask3 feedback))) b)
      (half_xor_bits r4 (mask3 feedback)).1
      (masked_shifts feedback (half_bit0 r4)).2.2.2.1.1,
      J
        (λb _.Equal Bool (half_bit1 (half_xor r4 (mask3 feedback))) b)
        (half_xor_bits r4 (mask3 feedback)).2.1
        (masked_shifts feedback (half_bit1 r4)).2.2.2.1.2.1,
      J
        (λb _.Equal Bool (half_bit2 (half_xor r4 (mask3 feedback))) b)
        (half_xor_bits r4 (mask3 feedback)).2.2.1
        (masked_shifts feedback (half_bit2 r4)).2.2.2.1.2.2.1,
      J
        (λb _.Equal Bool (half_bit3 (half_xor r4 (mask3 feedback))) b)
        (half_xor_bits r4 (mask3 feedback)).2.2.2
        (masked_shifts feedback (half_bit3 r4)).2.2.2.1.2.2.2),
    (J
      (λb _.Equal Bool (half_bit0 (half_xor r5 (mask4 feedback))) b)
      (half_xor_bits r5 (mask4 feedback)).1
      (masked_shifts feedback (half_bit0 r5)).2.2.2.2.1.1,
      J
        (λb _.Equal Bool (half_bit1 (half_xor r5 (mask4 feedback))) b)
        (half_xor_bits r5 (mask4 feedback)).2.1
        (masked_shifts feedback (half_bit1 r5)).2.2.2.2.1.2.1,
      J
        (λb _.Equal Bool (half_bit2 (half_xor r5 (mask4 feedback))) b)
        (half_xor_bits r5 (mask4 feedback)).2.2.1
        (masked_shifts feedback (half_bit2 r5)).2.2.2.2.1.2.2.1,
      J
        (λb _.Equal Bool (half_bit3 (half_xor r5 (mask4 feedback))) b)
        (half_xor_bits r5 (mask4 feedback)).2.2.2
        (masked_shifts feedback (half_bit3 r5)).2.2.2.2.1.2.2.2),
    (J
      (λb _.Equal Bool (half_bit0 (half_xor r6 (mask5 feedback))) b)
      (half_xor_bits r6 (mask5 feedback)).1
      (masked_shifts feedback (half_bit0 r6)).2.2.2.2.2.1.1,
      J
        (λb _.Equal Bool (half_bit1 (half_xor r6 (mask5 feedback))) b)
        (half_xor_bits r6 (mask5 feedback)).2.1
        (masked_shifts feedback (half_bit1 r6)).2.2.2.2.2.1.2.1,
      J
        (λb _.Equal Bool (half_bit2 (half_xor r6 (mask5 feedback))) b)
        (half_xor_bits r6 (mask5 feedback)).2.2.1
        (masked_shifts feedback (half_bit2 r6)).2.2.2.2.2.1.2.2.1,
      J
        (λb _.Equal Bool (half_bit3 (half_xor r6 (mask5 feedback))) b)
        (half_xor_bits r6 (mask5 feedback)).2.2.2
        (masked_shifts feedback (half_bit3 r6)).2.2.2.2.2.1.2.2.2),
    (J
      (λb _.Equal Bool (half_bit0 (half_xor r7 (mask6 feedback))) b)
      (half_xor_bits r7 (mask6 feedback)).1
      (masked_shifts feedback (half_bit0 r7)).2.2.2.2.2.2.1.1,
      J
        (λb _.Equal Bool (half_bit1 (half_xor r7 (mask6 feedback))) b)
        (half_xor_bits r7 (mask6 feedback)).2.1
        (masked_shifts feedback (half_bit1 r7)).2.2.2.2.2.2.1.2.1,
      J
        (λb _.Equal Bool (half_bit2 (half_xor r7 (mask6 feedback))) b)
        (half_xor_bits r7 (mask6 feedback)).2.2.1
        (masked_shifts feedback (half_bit2 r7)).2.2.2.2.2.2.1.2.2.1,
      J
        (λb _.Equal Bool (half_bit3 (half_xor r7 (mask6 feedback))) b)
        (half_xor_bits r7 (mask6 feedback)).2.2.2
        (masked_shifts feedback (half_bit3 r7)).2.2.2.2.2.2.1.2.2.2),
    (masked_shifts feedback True).2.2.2.2.2.2.2)

theorem shift_by_masks_bits
      (feedback : Half)
      (z0 : Bool)
      (z1 : Bool)
      (z2 : Bool)
      (z3 : Bool)
      (r1 : Half)
      (r2 : Half)
      (r3 : Half)
      (r4 : Half)
      (r5 : Half)
      (r6 : Half)
      (r7 : Half)
    : Equal Crc32
        (bits_of (shift_by_masks feedback r1 r2 r3 r4 r5 r6 r7))
        (four_shifts
          (MkCrc32
            z0
            z1
            z2
            z3
            (half_bit0 r1)
            (half_bit1 r1)
            (half_bit2 r1)
            (half_bit3 r1)
            (half_bit0 r2)
            (half_bit1 r2)
            (half_bit2 r2)
            (half_bit3 r2)
            (half_bit0 r3)
            (half_bit1 r3)
            (half_bit2 r3)
            (half_bit3 r3)
            (half_bit0 r4)
            (half_bit1 r4)
            (half_bit2 r4)
            (half_bit3 r4)
            (half_bit0 r5)
            (half_bit1 r5)
            (half_bit2 r5)
            (half_bit3 r5)
            (half_bit0 r6)
            (half_bit1 r6)
            (half_bit2 r6)
            (half_bit3 r6)
            (half_bit0 r7)
            (half_bit1 r7)
            (half_bit2 r7)
            (half_bit3 r7))
          (half_bit0 feedback)
          (half_bit1 feedback)
          (half_bit2 feedback)
          (half_bit3 feedback)) =
  cong
    Fours
    Crc32
    (fours_of (bits_of (shift_by_masks feedback r1 r2 r3 r4 r5 r6 r7)))
    (fours_of
      (four_shifts
        (MkCrc32
          z0
          z1
          z2
          z3
          (half_bit0 r1)
          (half_bit1 r1)
          (half_bit2 r1)
          (half_bit3 r1)
          (half_bit0 r2)
          (half_bit1 r2)
          (half_bit2 r2)
          (half_bit3 r2)
          (half_bit0 r3)
          (half_bit1 r3)
          (half_bit2 r3)
          (half_bit3 r3)
          (half_bit0 r4)
          (half_bit1 r4)
          (half_bit2 r4)
          (half_bit3 r4)
          (half_bit0 r5)
          (half_bit1 r5)
          (half_bit2 r5)
          (half_bit3 r5)
          (half_bit0 r6)
          (half_bit1 r6)
          (half_bit2 r6)
          (half_bit3 r6)
          (half_bit0 r7)
          (half_bit1 r7)
          (half_bit2 r7)
          (half_bit3 r7))
        (half_bit0 feedback)
        (half_bit1 feedback)
        (half_bit2 feedback)
        (half_bit3 feedback)))
    joined_fours
    (shift_by_masks_fours feedback z0 z1 z2 z3 r1 r2 r3 r4 r5 r6 r7)
```

### From four bits to a list

```ken
fn step_four (register : Crc32) (input : Four) : Crc32 =
  match input {
    MkFour b0 b1 b2 b3 ↦ step_bit (step_bit (step_bit (step_bit register b0) b1) b2) b3
  }

fn shifts_by (register : Crc32) (feedback : Four) : Crc32 =
  match feedback {
    MkFour f0 f1 f2 f3 ↦ four_shifts register f0 f1 f2 f3
  }

theorem feed_half_bits
      (register : Halves) (input : Half)
    : Equal Crc32
        (bits_of (feed_half register input))
        (step_four (bits_of register) (four_of input)) =
  match register {
    MkHalves r0 r1 r2 r3 r4 r5 r6 r7 ↦
      let
        feedback = half_xor r0 input;
        before = bits_of (MkHalves r0 r1 r2 r3 r4 r5 r6 r7);
        f0 = bool_xor (half_bit0 r0) (half_bit0 input);
        f1 = bool_xor (half_bit1 r0) (half_bit1 input);
        f2 = bool_xor (half_bit2 r0) (half_bit2 input);
        f3 = bool_xor (half_bit3 r0) (half_bit3 input);
        after = four_shifts before f0 f1 f2 f3;
        by_masks = bits_of (shift_by_masks feedback r1 r2 r3 r4 r5 r6 r7)
      in
        trans
          Crc32
          (bits_of (shift_half feedback r1 r2 r3 r4 r5 r6 r7))
          by_masks
          after
          (cong
            Halves
            Crc32
            (shift_half feedback r1 r2 r3 r4 r5 r6 r7)
            (shift_by_masks feedback r1 r2 r3 r4 r5 r6 r7)
            bits_of
            (shift_half_masks feedback r1 r2 r3 r4 r5 r6 r7))
          (trans
            Crc32
            by_masks
            (four_shifts
              before
              (half_bit0 feedback)
              (half_bit1 feedback)
              (half_bit2 feedback)
              (half_bit3 feedback))
            after
            (shift_by_masks_bits
              feedback
              (half_bit0 r0)
              (half_bit1 r0)
              (half_bit2 r0)
              (half_bit3 r0)
              r1
              r2
              r3
              r4
              r5
              r6
              r7)
            (cong
              Four
              Crc32
              (four_of feedback)
              (four_xor r0 input)
              (shifts_by before)
              (half_xor_bits r0 input)))
  }

theorem feed_bits
      (register : Halves) (b0 : Bool) (b1 : Bool) (b2 : Bool) (b3 : Bool)
    : Equal Crc32
        (bits_of (feed_half register (half_of b0 b1 b2 b3)))
        (step_four (bits_of register) (MkFour b0 b1 b2 b3)) =
  trans
    Crc32
    (bits_of (feed_half register (half_of b0 b1 b2 b3)))
    (step_four (bits_of register) (four_of (half_of b0 b1 b2 b3)))
    (step_four (bits_of register) (MkFour b0 b1 b2 b3))
    (feed_half_bits register (half_of b0 b1 b2 b3))
    (cong
      Four
      Crc32
      (four_of (half_of b0 b1 b2 b3))
      (MkFour b0 b1 b2 b3)
      (step_four (bits_of register))
      (bits_of_half b0 b1 b2 b3))

theorem feed_octet_bits
      (register : Halves) (octet : Octet)
    : Equal Crc32 (bits_of (feed_octet register octet)) (step_octet (bits_of register) octet) =
  match octet {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      let
        low = feed_half register (half_of b0 b1 b2 b3);
        high = MkFour b4 b5 b6 b7;
        stepped = step_four (bits_of register) (MkFour b0 b1 b2 b3)
      in
        trans
          Crc32
          (bits_of (feed_half low (half_of b4 b5 b6 b7)))
          (step_four (bits_of low) high)
          (step_four stepped high)
          (feed_bits low b4 b5 b6 b7)
          (cong
            Crc32
            Crc32
            (bits_of low)
            stepped
            (λc. step_four c high)
            (feed_bits register b0 b1 b2 b3))
  }

theorem update_halves_bits
      (register : Halves) (input : List Octet)
    : Equal Crc32
        (bits_of (update_halves register input))
        (update_bits (bits_of register) input) =
  match input {
    Nil ↦ Refl;
    Cons octet rest ↦
      let
        fed = feed_octet register octet;
        stepped = step_octet (bits_of register) octet
      in
        trans
          Crc32
          (bits_of (update_halves fed rest))
          (update_bits (bits_of fed) rest)
          (update_bits stepped rest)
          (update_halves_bits fed rest)
          (cong
            Crc32
            Crc32
            (bits_of fed)
            stepped
            (λc. update_bits c rest)
            (feed_octet_bits register octet))
  }

theorem fours_of_halves
      (register : Crc32)
    : Equal Fours (fours_of (bits_of (halves_of register))) (fours_of register) =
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
      (bits_of_half r0 r1 r2 r3,
        bits_of_half r4 r5 r6 r7,
        bits_of_half r8 r9 r10 r11,
        bits_of_half r12 r13 r14 r15,
        bits_of_half r16 r17 r18 r19,
        bits_of_half r20 r21 r22 r23,
        bits_of_half r24 r25 r26 r27,
        bits_of_half r28 r29 r30 r31)
  }

theorem bits_of_halves
      (register : Crc32)
    : Equal Crc32 (bits_of (halves_of register)) register =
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
      let whole =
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
          r31
      in
        cong
          Fours
          Crc32
          (fours_of (bits_of (halves_of whole)))
          (fours_of whole)
          joined_fours
          (fours_of_halves whole)
  }

theorem crc32_update_by_bits
      (register : Crc32) (input : List Octet)
    : Equal Crc32 (crc32_update register input) (update_bits register input) =
  trans
    Crc32
    (crc32_update register input)
    (update_bits (bits_of (halves_of register)) input)
    (update_bits register input)
    (update_halves_bits (halves_of register) input)
    (cong
      Crc32
      Crc32
      (bits_of (halves_of register))
      register
      (λc. update_bits c input)
      (bits_of_halves register))
```

### The law of chunks

`update_halves_append` is proved by induction on the first list. When it
is empty, both sides reduce to the same term, so `Refl` closes the goal.
Otherwise both sides first feed the first octet, and the goal becomes the
same law for the rest of the list. For `crc32_update_append` one step more is
needed: between two chunks the register is converted to bits and back, and
`halves_of_bits` says that this changes nothing. The octet step is never
inspected, so these laws do not pin the polynomial.

```ken
theorem update_halves_append
      (register : Halves) (xs : List Octet) (ys : List Octet)
    : Equal Halves
        (update_halves register (list_append Octet xs ys))
        (update_halves (update_halves register xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons octet rest ↦ update_halves_append (feed_octet register octet) rest ys
  }

theorem halves_of_bits
      (register : Halves)
    : Equal Halves (halves_of (bits_of register)) register =
  match register {
    MkHalves r0 r1 r2 r3 r4 r5 r6 r7 ↦
      (half_of_bits r0,
        half_of_bits r1,
        half_of_bits r2,
        half_of_bits r3,
        half_of_bits r4,
        half_of_bits r5,
        half_of_bits r6,
        half_of_bits r7)
  }
```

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

Updating one bit at a time is the slowest way to compute a CRC, and a
table for four bits holds constants that a reader cannot check by eye. The
package has both. The form by bits states the polynomial directly, the form
with the table runs, and the theorem that joins them makes a wrong constant
an error in the package. A table for whole octets would halve the number of
steps again, but it has 256 entries.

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
  — `IsTrue`, `bool_and`, `bool_eq`, `bool_not` and `DecEq Bool`.
- **Collections provider** —
  [Derived collections](../../Data/Collections/Derived.ken.md)
  — `list_append`.
- **Transport provider** —
  [Transport](../../Core/Logic/Transport.ken.md)
  — `cong`, `sym` and `trans`.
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
   `crc32_append`. Both forms of the update, the theorem that joins them,
   `bool_xor` and the integer helpers are private.
2. **Source map.**

   | Reader task | Section |
   |---|---|
   | Read the register and its bit order | [The register](#the-register) |
   | Check the bit step against the polynomial | [Bit and octet steps](#bit-and-octet-steps) |
   | Compute a checksum in one shot or in chunks | [Computing a checksum](#computing-a-checksum), [§3](#3-using-it) |
   | Store or compare a checksum | [Reading a checksum](#reading-a-checksum), [§3](#3-using-it) |
   | Read the two laws | [The laws](#the-laws) |
   | Follow the proofs | [§4](#4-laws--proofs) |
   | Read the form that runs | [Four bits at a time](#four-bits-at-a-time) |
   | See why the register is Boolean | [§5](#5-design-notes) |
   | Check trust and validation | [§7](#7-trust--derivation), items 4 and 5 |

3. **Derivation.** `Bool`, `List`, `Int` and Varint's `Octet` are
   existing carriers. The register update is structural recursion on the
   input list, over sixteen values for four bits, and is proved equal to
   the update by Boolean steps, whose exclusive or is built from the
   lawful classes' `bool_not`. `crc32_value` uses the built-in `add_int`
   and `mul_int`. The proofs use case splits, `J`, `cong`, `sym` and
   `trans`, and the lawful `DecEq Bool`.
4. **Trusted-base delta.** Zero: all laws have checked proof bodies, and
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
