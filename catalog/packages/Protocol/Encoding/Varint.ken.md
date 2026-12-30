# Unsigned varints

Unsigned base-128 varints put a natural number on an octet stream in a
self-delimiting form. `encode` writes the canonical spelling; `decode` reads
one varint at the head of its input and reports a value with the untouched
remainder, incomplete input, or a malformed spelling. Three checked laws
cover the round trip, canonicality and strict prefixes. `octet_eq` is the
shared bit-by-bit octet comparison, with checked reflexivity and soundness
for single octets and for octet lists compared with `list_eq`.
`decode_within` reads the same spelling under a caller's cap and refuses a
larger length without building it; three more checked laws tie it to
`decode`. `from_host` and `to_host` convert between host `UInt8` lists and
octet lists, as unproved glue with no law.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Logs, queues, stores and wire protocols all need to write a length and
read it back from the front of a stream without knowing where the number
ends. A varint answers that with a continuation flag in every octet, so the
reader stops after the first final octet and leaves the rest of the input
alone. This is the Protocol Section's first package; its intended client
is the `kv_service` record log, through the length-prefixed framing that
follows it. It is pure: it works on `List Octet`, not on a host byte
stream.

## 2. Definition

An `Octet` is eight structural `Bool` fields. `bit0` is the least
significant bit, bits 0 through 6 carry one base-128 digit, and `bit7` is
the continuation flag: `True` means another digit follows and `False`
marks the final octet. `encode` writes digits least significant first,
sets the flag on every octet except the last, and omits redundant high
zero digits; zero is one all-`False` octet. There is no octet-count cap,
because `Nat` is unbounded.

`decode` returns `VarintIncomplete` on empty input. A final head octet
gives its digit and the untouched tail. A continuation octet decodes the
tail recursively: an incomplete or malformed result propagates, a tail
value of zero is a redundant high group and gives `VarintMalformed`, and
any other value is shifted under the head digit. The result constructors
carry the `Varint` prefix so they do not collide with other decoders'
exports.

`decode_within cap` reads with the same syntax and canonicality and takes
an inclusive cap as a plain `Nat`. Its result `VarintBounded` either wraps
exactly what `decode` would return, as `VarintWithin`, or is
`VarintOverCap`. An incomplete or malformed length stays wrapped, so a
torn or damaged length is never reported as over the cap. A canonical
length at most the cap gives the value with the untouched remainder, and
a larger one gives `VarintOverCap` with no value or remainder. The cap of
zero admits only a canonical zero.

`octet_value` reads all eight bits of an octet as an unsigned `Int` in
`0..255`: bit `i` contributes `2^i` when it is set. Bit 7 counts 128 here;
this is not a varint digit and not a host `UInt8` conversion. Byte-level
consumers such as the CRC-32 and JSON number bridges share this one copy.

`from_host` and `to_host` are the host-byte adapters. `from_host` turns each
`UInt8` into the octet with its code, keeping length and order;
`octet_of_code` does that for one `Int` code, saturating below 0 and above
255, so `octet_of_code 256` is the octet with code 255. `to_host` reads each
octet with `octet_value` and narrows it with `Data.Numeric.FixedWidth`'s
checked `intToUInt8`, which succeeds on every octet code, so it returns
`Some` of the list of the same length. They live here, beside `Octet`, so a
byte client imports them without the HTTP service closure. They are client
glue: no law states their round trip, and none would hold without a new
trusted fact about host bytes.

`octet_eq x y` is `True` exactly when all eight corresponding bits agree,
bit 7 included. It compares the structural bits, not numeric values or a
host representation. HTTP/1.1 framing and routing, RecordLog and JsonText
import this one comparison rather than keeping private copies.
`octet_eq_self` says every octet equals itself under it, and
`octet_eq_sound` turns a `True` comparison into equality of the octets.
`octets_eq_self` and `octets_eq_sound` say the same of octet lists compared
with `Core.Logic.Compare`'s `list_eq` and `octet_eq`, so a client that
compares names, methods or checksums does not keep its own copy of either
lemma.

`instance Ord Octet` compares the bits of two octets from bit 7 down to bit 0,
as one compares binary numbers. Its four laws are proved from the bits, without
the axioms that an order through `octet_value` would inherit from `Int`.

`octets_order` is the order of octet strings, and the one to take for the keys
of a `Data.Collections.OrderedTable`: the first octet that differs decides, and
a string stands before its extensions. `octets_order_agrees` says that it
decides every pair as the instance for lists does. It is the faster of the two,
because it passes over equal octets with `octet_eq` and asks for the order of
only one pair of octets. A table is tied to the order that it was made with, so
a client uses one of the two throughout.

The public declarations lead the source: `Octet`, `VarintResult`,
`octet_value`, the adapters `from_host`, `to_host` and `octet_of_code` with
their private step `remainder`, then `octet_eq`, `encode`, `decode`, then
`decode_encode`,
`encode_decode`, `incomplete_prefix`, `octet_eq_self`, `octet_eq_sound`,
`octets_eq_self` and `octets_eq_sound`, then `VarintBounded`,
`decode_within` and its laws `decode_within_agrees`,
`decode_within_refuses` and `decode_within_fits`. The two orders stand at the
end of the source: `instance Ord Octet` after its comparison `octet_leq` and its
lemmas, then `octets_order` and `octets_order_agrees` in front of their own
steps.
The private code follows: the bit helpers `push_bit` and `bit_int` behind
`octet_value`, then a canonical binary carrier (`BinPos`,
`BinNat`) with no leading zero bits, the reader result `Step`, the
seven-bit accumulator `Partial`, the reader and writer functions, and the
capped reader `bound`, `admit`, `fits`, `pos_dec` and `odd_of`. The proof
lemmas come last: the codec's, ending with the strict-prefix predicate
`final_last` and its three lemmas, then the capped reader's, then the bit
lemmas behind the single-octet laws, and `cons_eq` behind
`octets_eq_sound`. The package imports `Core.Logic.Transport`,
`Core.Logic.Conjunction`'s `And`, `Core.Logic.Compare`'s `list_eq`,
`list_compare` and `pair_compare_result_of`, `Core.Logic.OrdResult`'s
`OrdResult` with its constructors and `ord_result_leq`,
`Data.Collections.Derived`'s `list_append`, `Data.Numeric.FixedWidth`'s
`intToUInt8` and `Core.Classes.LawfulClasses`' `Ord`, `ord_leq_at`, the
instance for lists, `IsTrue`, `leq_nat`, `bool_eq`, `bool_and`, `bool_or` and
`and_cases`.

```ken
import Core.Classes.LawfulClasses
  (IsTrue, Ord, Ord_instance_List, and_cases, bool_and, bool_eq, bool_or, leq_nat, ord_leq_at)

import Core.Logic.Compare (list_compare, list_eq, pair_compare_result_of)

import Core.Logic.Conjunction (And)

import Core.Logic.OrdResult (OrdResult, Lt, Eq, Gt, ord_result_leq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Numeric.FixedWidth (intToUInt8)

pub data Octet : Type where {
  MkOctet :
    (bit0 : Bool)
    → (bit1 : Bool)
    → (bit2 : Bool)
    → (bit3 : Bool)
    → (bit4 : Bool)
    → (bit5 : Bool)
    → (bit6 : Bool)
    → (bit7 : Bool)
    → Octet
}

export MkOctet

pub data VarintResult : Type where {
  VarintValue : (value : Nat) → (rest : List Octet) → VarintResult;
  VarintIncomplete : VarintResult;
  VarintMalformed : VarintResult
}

export VarintValue, VarintIncomplete, VarintMalformed

pub fn octet_value (octet : Octet) : Int =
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

pub fn from_host (bytes : List UInt8) : List Octet =
  match bytes {
    Nil ↦ Nil Octet;
    Cons byte rest ↦ Cons Octet (octet_of_code (uint8_to_int byte)) (from_host rest)
  }

pub fn to_host (octets : List Octet) : Option (List UInt8) =
  match octets {
    Nil ↦ Some (List UInt8) (Nil UInt8);
    Cons octet rest ↦
      match intToUInt8 (octet_value octet) {
        None ↦ None (List UInt8);
        Some byte ↦
          match to_host rest {
            None ↦ None (List UInt8);
            Some tail ↦ Some (List UInt8) (Cons UInt8 byte tail)
          }
      }
  }

pub fn octet_of_code (number : Int) : Octet =
  let
    b7 = leq_int (128 : Int) number;
    r7 = remainder b7 number (128 : Int);
    b6 = leq_int (64 : Int) r7;
    r6 = remainder b6 r7 (64 : Int);
    b5 = leq_int (32 : Int) r6;
    r5 = remainder b5 r6 (32 : Int);
    b4 = leq_int (16 : Int) r5;
    r4 = remainder b4 r5 (16 : Int);
    b3 = leq_int (8 : Int) r4;
    r3 = remainder b3 r4 (8 : Int);
    b2 = leq_int (4 : Int) r3;
    r2 = remainder b2 r3 (4 : Int);
    b1 = leq_int (2 : Int) r2;
    r1 = remainder b1 r2 (2 : Int);
    b0 = leq_int (1 : Int) r1
  in
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7

fn remainder (take : Bool) (number : Int) (weight : Int) : Int =
  match take {
    True ↦ sub_int number weight;
    False ↦ number
  }

pub fn octet_eq (x : Octet) (y : Octet) : Bool =
  match x {
    MkOctet a b c d e f g h ↦
      match y {
        MkOctet i j k l m n p q ↦
          bool_and
            (bool_eq a i)
            (bool_and
              (bool_eq b j)
              (bool_and
                (bool_eq c k)
                (bool_and
                  (bool_eq d l)
                  (bool_and
                    (bool_eq e m)
                    (bool_and (bool_eq f n) (bool_and (bool_eq g p) (bool_eq h q)))))))
      }
  }

pub fn encode (n : Nat) : List Octet = octets_of P0 (bin_of_nat n)

pub fn decode (input : List Octet) : VarintResult = publish (read input)

pub theorem decode_encode
      (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode (list_append Octet (encode n) rest)) (VarintValue n rest) =
  trans
    VarintResult
    (decode (list_append Octet (encode n) rest))
    (publish (StepValue (bin_of_nat n) rest))
    (VarintValue n rest)
    (cong
      Step
      VarintResult
      (read (list_append Octet (octets_of P0 (bin_of_nat n)) rest))
      (StepValue (bin_of_nat n) rest)
      publish
      (read_octets (bin_of_nat n) rest))
    (cong
      Nat
      VarintResult
      (nat_of_bin (bin_of_nat n))
      n
      (λm. VarintValue m rest)
      (nat_bin_nat n))

pub theorem encode_decode
      (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal (List Octet) input (list_append Octet (encode n) rest) =
  publish_spelled input (read input) n rest (read_spelled input)

pub theorem incomplete_prefix
      (n : Nat) (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (encode n)
      → Equal VarintResult (decode pre) VarintIncomplete =
  λsplit.
    cong
      Step
      VarintResult
      (read pre)
      StepIncomplete
      publish
      (prefix_incomplete
        pre
        o
        post
        (J
          (λl _. final_last l)
          (octets_final_last P0 (bin_of_nat n))
          (sym (List Octet) (list_append Octet pre (Cons Octet o post)) (encode n) split)))

pub theorem octet_eq_self (x : Octet) : Equal Bool (octet_eq x x) True =
  match x {
    MkOctet a b c d e f g h ↦
      let
        from_h = bool_eq h h;
        from_g = bool_and (bool_eq g g) from_h;
        from_f = bool_and (bool_eq f f) from_g;
        from_e = bool_and (bool_eq e e) from_f;
        from_d = bool_and (bool_eq d d) from_e;
        from_c = bool_and (bool_eq c c) from_d;
        from_b = bool_and (bool_eq b b) from_c
      in
        and_bit_eq_self
          a
          from_b
          (and_bit_eq_self
            b
            from_c
            (and_bit_eq_self
              c
              from_d
              (and_bit_eq_self
                d
                from_e
                (and_bit_eq_self
                  e
                  from_f
                  (and_bit_eq_self f from_g (and_bit_eq_self g from_h (bit_eq_self h)))))))
  }

pub theorem octet_eq_sound
      (x : Octet)
    : (y : Octet) → Equal Bool (octet_eq x y) True → Equal Octet x y =
  match x {
    MkOctet a b c d e f g h ↦
      λy.
        match y {
          MkOctet i j k l m n p q ↦
            λsame.
              let
                from_h = bool_eq h q;
                from_g = bool_and (bool_eq g p) from_h;
                from_f = bool_and (bool_eq f n) from_g;
                from_e = bool_and (bool_eq e m) from_f;
                from_d = bool_and (bool_eq d l) from_e;
                from_c = bool_and (bool_eq c k) from_d;
                from_b = bool_and (bool_eq b j) from_c;
                after_a = bit_tail a i from_b same;
                after_b = bit_tail b j from_c after_a;
                after_c = bit_tail c k from_d after_b;
                after_d = bit_tail d l from_e after_c;
                after_e = bit_tail e m from_f after_d;
                after_f = bit_tail f n from_g after_e;
                after_g = bit_tail g p from_h after_f
              in
                octet_build
                  a
                  b
                  c
                  d
                  e
                  f
                  g
                  h
                  i
                  j
                  k
                  l
                  m
                  n
                  p
                  q
                  (bit_head a i from_b same)
                  (bit_head b j from_c after_a)
                  (bit_head c k from_d after_b)
                  (bit_head d l from_e after_c)
                  (bit_head e m from_f after_d)
                  (bit_head f n from_g after_e)
                  (bit_head g p from_h after_f)
                  (bool_eq_sound h q after_g)
        }
  }

pub theorem octets_eq_self (xs : List Octet) : Equal Bool (list_eq Octet octet_eq xs xs) True =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      J
        (λb _.
          Equal
            Bool
            (match b {
              True ↦ list_eq Octet octet_eq rest rest;
              False ↦ False
            })
            True)
        (octets_eq_self rest)
        (sym Bool (octet_eq x x) True (octet_eq_self x))
  }

pub theorem octets_eq_sound
      (xs : List Octet)
    : (ys : List Octet)
      → Equal Bool (list_eq Octet octet_eq xs ys) True
      → Equal (List Octet) xs ys =
  match xs {
    Nil ↦
      λys.
        match ys {
          Nil ↦ λh. Proved;
          Cons _ _ ↦ λh. absurd h
        };
    Cons x more ↦
      λys.
        match ys {
          Nil ↦ λh. absurd h;
          Cons y later ↦
            λh.
              match octet_eq x y eqn : e {
                True ↦
                  cons_eq
                    Octet
                    x
                    y
                    more
                    later
                    (octet_eq_sound x y e)
                    (octets_eq_sound
                      more
                      later
                      (J
                        (λb _.
                          Equal
                            Bool
                            (match b {
                              True ↦ list_eq Octet octet_eq more later;
                              False ↦ False
                            })
                            True)
                        h
                        e));
                False ↦
                  absurd
                    (J
                      (λb _.
                        Equal
                          Bool
                          (match b {
                            True ↦ list_eq Octet octet_eq more later;
                            False ↦ False
                          })
                          True)
                      h
                      e)
              }
        }
  }

pub data VarintBounded : Type where {
  VarintWithin : (result : VarintResult) → VarintBounded;
  VarintOverCap : VarintBounded
}

export VarintWithin, VarintOverCap

pub fn decode_within (cap : Nat) (input : List Octet) : VarintBounded = bound cap (read input)

pub theorem decode_within_agrees
      (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) True
      → Equal VarintBounded (decode_within cap input) (VarintWithin (VarintValue n rest)) =
  bound_agrees cap (read input) n rest

pub theorem decode_within_refuses
      (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) False
      → Equal VarintBounded (decode_within cap input) VarintOverCap =
  bound_refuses cap (read input) n rest

pub theorem decode_within_fits
      (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintBounded (decode_within cap input) (VarintWithin (VarintValue n rest))
      → Equal Bool (leq_nat n cap) True =
  λadmitted.
    J
      (λres _. Equal Bool (leq_nat (bounded_value res) cap) True)
      (bound_fits cap (read input))
      admitted

-- `push_bit b higher` places `b` below the bits already read into `higher`.
fn push_bit (b : Bool) (higher : Int) : Int = add_int (bit_int b) (mul_int (2 : Int) higher)

fn bit_int (b : Bool) : Int =
  match b {
    True ↦ (1 : Int);
    False ↦ (0 : Int)
  }

data BinPos : Type where {
  PosOne : BinPos;
  PosBit : (low : Bool) → (high : BinPos) → BinPos
}

data BinNat : Type where {
  BinZero : BinNat;
  BinOf : (p : BinPos) → BinNat
}

data Step : Type where {
  StepValue : (value : BinNat) → (rest : List Octet) → Step;
  StepIncomplete : Step;
  StepMalformed : Step
}

data Partial : Type where {
  P0 : Partial;
  P1 : (c0 : Bool) → Partial;
  P2 : (c0 : Bool) → (c1 : Bool) → Partial;
  P3 : (c0 : Bool) → (c1 : Bool) → (c2 : Bool) → Partial;
  P4 : (c0 : Bool) → (c1 : Bool) → (c2 : Bool) → (c3 : Bool) → Partial;
  P5 : (c0 : Bool) → (c1 : Bool) → (c2 : Bool) → (c3 : Bool) → (c4 : Bool) → Partial;
  P6 :
    (c0 : Bool) → (c1 : Bool) → (c2 : Bool) → (c3 : Bool) → (c4 : Bool) → (c5 : Bool) → Partial
}

fn publish (step : Step) : VarintResult =
  match step {
    StepValue v rest ↦ VarintValue (nat_of_bin v) rest;
    StepIncomplete ↦ VarintIncomplete;
    StepMalformed ↦ VarintMalformed
  }

fn read (input : List Octet) : Step =
  match input {
    Nil ↦ StepIncomplete;
    Cons o rest ↦
      match o {
        MkOctet b0 b1 b2 b3 b4 b5 b6 more ↦
          match more {
            False ↦ StepValue (group b0 b1 b2 b3 b4 b5 b6 BinZero) rest;
            True ↦ read_more b0 b1 b2 b3 b4 b5 b6 (read rest)
          }
      }
  }

fn read_more
      (b0 : Bool)
      (b1 : Bool)
      (b2 : Bool)
      (b3 : Bool)
      (b4 : Bool)
      (b5 : Bool)
      (b6 : Bool)
      (tail : Step)
    : Step =
  match tail {
    StepValue v rest ↦
      match v {
        BinZero ↦ StepMalformed;
        BinOf p ↦ StepValue (group b0 b1 b2 b3 b4 b5 b6 (BinOf p)) rest
      };
    StepIncomplete ↦ StepIncomplete;
    StepMalformed ↦ StepMalformed
  }

fn group
      (b0 : Bool)
      (b1 : Bool)
      (b2 : Bool)
      (b3 : Bool)
      (b4 : Bool)
      (b5 : Bool)
      (b6 : Bool)
      (high : BinNat)
    : BinNat =
  shift b0 (shift b1 (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 high))))))

fn shift (b : Bool) (v : BinNat) : BinNat =
  match v {
    BinZero ↦
      match b {
        True ↦ BinOf PosOne;
        False ↦ BinZero
      };
    BinOf p ↦ BinOf (PosBit b p)
  }

fn octets_of (acc : Partial) (v : BinNat) : List Octet =
  match v {
    BinZero ↦ Cons Octet (flush acc) (Nil Octet);
    BinOf p ↦ pos_octets acc p
  }

fn flush (acc : Partial) : Octet =
  match acc {
    P0 ↦ MkOctet False False False False False False False False;
    P1 c0 ↦ MkOctet c0 False False False False False False False;
    P2 c0 c1 ↦ MkOctet c0 c1 False False False False False False;
    P3 c0 c1 c2 ↦ MkOctet c0 c1 c2 False False False False False;
    P4 c0 c1 c2 c3 ↦ MkOctet c0 c1 c2 c3 False False False False;
    P5 c0 c1 c2 c3 c4 ↦ MkOctet c0 c1 c2 c3 c4 False False False;
    P6 c0 c1 c2 c3 c4 c5 ↦ MkOctet c0 c1 c2 c3 c4 c5 False False
  }

fn top (acc : Partial) : Octet =
  match acc {
    P0 ↦ MkOctet True False False False False False False False;
    P1 c0 ↦ MkOctet c0 True False False False False False False;
    P2 c0 c1 ↦ MkOctet c0 c1 True False False False False False;
    P3 c0 c1 c2 ↦ MkOctet c0 c1 c2 True False False False False;
    P4 c0 c1 c2 c3 ↦ MkOctet c0 c1 c2 c3 True False False False;
    P5 c0 c1 c2 c3 c4 ↦ MkOctet c0 c1 c2 c3 c4 True False False;
    P6 c0 c1 c2 c3 c4 c5 ↦ MkOctet c0 c1 c2 c3 c4 c5 True False
  }

fn pos_octets (acc : Partial) (p : BinPos) : List Octet =
  match p {
    PosOne ↦ Cons Octet (top acc) (Nil Octet);
    PosBit b q ↦
      match acc {
        P0 ↦ pos_octets (P1 b) q;
        P1 c0 ↦ pos_octets (P2 c0 b) q;
        P2 c0 c1 ↦ pos_octets (P3 c0 c1 b) q;
        P3 c0 c1 c2 ↦ pos_octets (P4 c0 c1 c2 b) q;
        P4 c0 c1 c2 c3 ↦ pos_octets (P5 c0 c1 c2 c3 b) q;
        P5 c0 c1 c2 c3 c4 ↦ pos_octets (P6 c0 c1 c2 c3 c4 b) q;
        P6 c0 c1 c2 c3 c4 c5 ↦ Cons Octet (MkOctet c0 c1 c2 c3 c4 c5 b True) (pos_octets P0 q)
      }
  }

fn prefix (acc : Partial) (v : BinNat) : BinNat =
  match acc {
    P0 ↦ v;
    P1 c0 ↦ shift c0 v;
    P2 c0 c1 ↦ shift c0 (shift c1 v);
    P3 c0 c1 c2 ↦ shift c0 (shift c1 (shift c2 v));
    P4 c0 c1 c2 c3 ↦ shift c0 (shift c1 (shift c2 (shift c3 v)));
    P5 c0 c1 c2 c3 c4 ↦ shift c0 (shift c1 (shift c2 (shift c3 (shift c4 v))));
    P6 c0 c1 c2 c3 c4 c5 ↦ shift c0 (shift c1 (shift c2 (shift c3 (shift c4 (shift c5 v)))))
  }

fn push_octets (acc : Partial) (b : Bool) (v : BinNat) : List Octet =
  match acc {
    P0 ↦ octets_of (P1 b) v;
    P1 c0 ↦ octets_of (P2 c0 b) v;
    P2 c0 c1 ↦ octets_of (P3 c0 c1 b) v;
    P3 c0 c1 c2 ↦ octets_of (P4 c0 c1 c2 b) v;
    P4 c0 c1 c2 c3 ↦ octets_of (P5 c0 c1 c2 c3 b) v;
    P5 c0 c1 c2 c3 c4 ↦ octets_of (P6 c0 c1 c2 c3 c4 b) v;
    P6 c0 c1 c2 c3 c4 c5 ↦ last_octets c0 c1 c2 c3 c4 c5 b v
  }

fn last_octets
      (c0 : Bool)
      (c1 : Bool)
      (c2 : Bool)
      (c3 : Bool)
      (c4 : Bool)
      (c5 : Bool)
      (b : Bool)
      (v : BinNat)
    : List Octet =
  match v {
    BinZero ↦ Cons Octet (MkOctet c0 c1 c2 c3 c4 c5 b False) (Nil Octet);
    BinOf p ↦ Cons Octet (MkOctet c0 c1 c2 c3 c4 c5 b True) (pos_octets P0 p)
  }

fn bin_of_nat (n : Nat) : BinNat =
  match n {
    Zero ↦ BinZero;
    Suc m ↦ BinOf (pos_of_pred m)
  }

fn pos_of_pred (m : Nat) : BinPos =
  match m {
    Zero ↦ PosOne;
    Suc k ↦ pos_succ (pos_of_pred k)
  }

fn pos_succ (p : BinPos) : BinPos =
  match p {
    PosOne ↦ PosBit False PosOne;
    PosBit b q ↦
      match b {
        False ↦ PosBit True q;
        True ↦ PosBit False (pos_succ q)
      }
  }

fn nat_of_bin (v : BinNat) : Nat =
  match v {
    BinZero ↦ Zero;
    BinOf p ↦ Suc (pos_pred p)
  }

fn pos_pred (p : BinPos) : Nat =
  match p {
    PosOne ↦ Zero;
    PosBit b q ↦
      match b {
        False ↦ Suc (double (pos_pred q));
        True ↦ double (Suc (pos_pred q))
      }
  }

fn double (n : Nat) : Nat =
  match n {
    Zero ↦ Zero;
    Suc m ↦ Suc (Suc (double m))
  }

fn bound (cap : Nat) (step : Step) : VarintBounded =
  match step {
    StepValue v rest ↦ admit (fits cap v) v rest;
    StepIncomplete ↦ VarintWithin VarintIncomplete;
    StepMalformed ↦ VarintWithin VarintMalformed
  }

fn admit (ok : Bool) (v : BinNat) (rest : List Octet) : VarintBounded =
  match ok {
    True ↦ VarintWithin (VarintValue (nat_of_bin v) rest);
    False ↦ VarintOverCap
  }

fn fits (cap : Nat) (v : BinNat) : Bool =
  match v {
    BinZero ↦ True;
    BinOf p ↦
      match cap {
        Zero ↦ False;
        Suc c ↦ fits c (pos_dec p)
      }
  }

fn pos_dec (p : BinPos) : BinNat =
  match p {
    PosOne ↦ BinZero;
    PosBit b q ↦
      match b {
        True ↦ BinOf (PosBit False q);
        False ↦ BinOf (odd_of (pos_dec q))
      }
  }

fn odd_of (d : BinNat) : BinPos =
  match d {
    BinZero ↦ PosOne;
    BinOf q ↦ PosBit True q
  }

theorem read_octets
      (v : BinNat) (rest : List Octet)
    : Equal Step (read (list_append Octet (octets_of P0 v) rest)) (StepValue v rest) =
  match v {
    BinZero ↦ Refl;
    BinOf p ↦ read_pos_octets P0 p rest
  }

theorem read_pos_octets
      (acc : Partial) (p : BinPos) (rest : List Octet)
    : Equal Step
        (read (list_append Octet (pos_octets acc p) rest))
        (StepValue (prefix acc (BinOf p)) rest) =
  match p {
    PosOne ↦
      match acc {
        P0 ↦ Refl;
        P1 c0 ↦ Refl;
        P2 c0 c1 ↦ Refl;
        P3 c0 c1 c2 ↦ Refl;
        P4 c0 c1 c2 c3 ↦ Refl;
        P5 c0 c1 c2 c3 c4 ↦ Refl;
        P6 c0 c1 c2 c3 c4 c5 ↦ Refl
      };
    PosBit b q ↦
      match acc {
        P0 ↦ read_pos_octets (P1 b) q rest;
        P1 c0 ↦ read_pos_octets (P2 c0 b) q rest;
        P2 c0 c1 ↦ read_pos_octets (P3 c0 c1 b) q rest;
        P3 c0 c1 c2 ↦ read_pos_octets (P4 c0 c1 c2 b) q rest;
        P4 c0 c1 c2 c3 ↦ read_pos_octets (P5 c0 c1 c2 c3 b) q rest;
        P5 c0 c1 c2 c3 c4 ↦ read_pos_octets (P6 c0 c1 c2 c3 c4 b) q rest;
        P6 c0 c1 c2 c3 c4 c5 ↦
          cong
            Step
            Step
            (read (list_append Octet (pos_octets P0 q) rest))
            (StepValue (BinOf q) rest)
            (read_more c0 c1 c2 c3 c4 c5 b)
            (read_pos_octets P0 q rest)
      }
  }

theorem pred_succ (p : BinPos) : Equal Nat (pos_pred (pos_succ p)) (Suc (pos_pred p)) =
  match p {
    PosOne ↦ Proved;
    PosBit b q ↦
      match b {
        False ↦ Refl;
        True ↦
          cong
            Nat
            Nat
            (pos_pred (pos_succ q))
            (Suc (pos_pred q))
            (λk. Suc (double k))
            (pred_succ q)
      }
  }

theorem pred_of_pos (m : Nat) : Equal Nat (pos_pred (pos_of_pred m)) m =
  match m {
    Zero ↦ Proved;
    Suc k ↦
      trans
        Nat
        (pos_pred (pos_succ (pos_of_pred k)))
        (Suc (pos_pred (pos_of_pred k)))
        (Suc k)
        (pred_succ (pos_of_pred k))
        (cong Nat Nat (pos_pred (pos_of_pred k)) k (λj. Suc j) (pred_of_pos k))
  }

theorem nat_bin_nat (n : Nat) : Equal Nat (nat_of_bin (bin_of_nat n)) n =
  match n {
    Zero ↦ Proved;
    Suc m ↦ cong Nat Nat (pos_pred (pos_of_pred m)) m (λj. Suc j) (pred_of_pos m)
  }

theorem pos_of_odd
      (k : Nat)
    : Equal BinPos (pos_of_pred (Suc (double k))) (PosBit False (pos_of_pred k)) =
  match k {
    Zero ↦ Refl;
    Suc j ↦
      cong
        BinPos
        BinPos
        (pos_of_pred (Suc (double j)))
        (PosBit False (pos_of_pred j))
        (λq. pos_succ (pos_succ q))
        (pos_of_odd j)
  }

theorem pos_of_even
      (k : Nat)
    : Equal BinPos (pos_of_pred (double (Suc k))) (PosBit True (pos_of_pred k)) =
  cong
    BinPos
    BinPos
    (pos_of_pred (Suc (double k)))
    (PosBit False (pos_of_pred k))
    (λq. pos_succ q)
    (pos_of_odd k)

theorem pos_round (p : BinPos) : Equal BinPos (pos_of_pred (pos_pred p)) p =
  match p {
    PosOne ↦ Proved;
    PosBit b q ↦
      match b {
        False ↦
          trans
            BinPos
            (pos_of_pred (Suc (double (pos_pred q))))
            (PosBit False (pos_of_pred (pos_pred q)))
            (PosBit False q)
            (pos_of_odd (pos_pred q))
            (cong
              BinPos
              BinPos
              (pos_of_pred (pos_pred q))
              q
              (λr. PosBit False r)
              (pos_round q));
        True ↦
          trans
            BinPos
            (pos_of_pred (double (Suc (pos_pred q))))
            (PosBit True (pos_of_pred (pos_pred q)))
            (PosBit True q)
            (pos_of_even (pos_pred q))
            (cong BinPos BinPos (pos_of_pred (pos_pred q)) q (λr. PosBit True r) (pos_round q))
      }
  }

theorem bin_nat_bin (v : BinNat) : Equal BinNat (bin_of_nat (nat_of_bin v)) v =
  match v {
    BinZero ↦ Proved;
    BinOf p ↦ cong BinPos BinNat (pos_of_pred (pos_pred p)) p (λq. BinOf q) (pos_round p)
  }

fn spelled (input : List Octet) (step : Step) : Prop =
  match step {
    StepValue v rest ↦ Equal (List Octet) input (list_append Octet (octets_of P0 v) rest);
    StepIncomplete ↦ Top;
    StepMalformed ↦ Top
  }

fn result_value (r : VarintResult) : Nat =
  match r {
    VarintValue v rest ↦ v;
    VarintIncomplete ↦ Zero;
    VarintMalformed ↦ Zero
  }

fn result_rest (r : VarintResult) : List Octet =
  match r {
    VarintValue v rest ↦ rest;
    VarintIncomplete ↦ Nil Octet;
    VarintMalformed ↦ Nil Octet
  }

fn bounded_value (b : VarintBounded) : Nat =
  match b {
    VarintWithin r ↦ result_value r;
    VarintOverCap ↦ Zero
  }

theorem publish_spelled
      (input : List Octet) (step : Step) (n : Nat) (rest : List Octet)
    : spelled input step
      → Equal VarintResult (publish step) (VarintValue n rest)
      → Equal (List Octet) input (list_append Octet (encode n) rest) =
  match step {
    StepValue v r ↦
      λsp.
        λdecoded.
          J
            (λres _.
              Equal
                (List Octet)
                input
                (list_append Octet (encode (result_value res)) (result_rest res)))
            (trans
              (List Octet)
              input
              (list_append Octet (octets_of P0 v) r)
              (list_append Octet (octets_of P0 (bin_of_nat (nat_of_bin v))) r)
              sp
              (cong
                BinNat
                (List Octet)
                v
                (bin_of_nat (nat_of_bin v))
                (λw. list_append Octet (octets_of P0 w) r)
                (sym BinNat (bin_of_nat (nat_of_bin v)) v (bin_nat_bin v))))
            decoded;
    StepIncomplete ↦ λsp. λdecoded. absurd decoded;
    StepMalformed ↦ λsp. λdecoded. absurd decoded
  }

theorem read_spelled (input : List Octet) : spelled input (read input) =
  match input {
    Nil ↦ Proved;
    Cons o rest ↦
      match o {
        MkOctet b0 b1 b2 b3 b4 b5 b6 more ↦
          match more {
            False ↦
              sym
                (List Octet)
                (list_append Octet (octets_of P0 (group b0 b1 b2 b3 b4 b5 b6 BinZero)) rest)
                (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) rest)
                (cong
                  (List Octet)
                  (List Octet)
                  (octets_of P0 (group b0 b1 b2 b3 b4 b5 b6 BinZero))
                  (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet))
                  (λl. list_append Octet l rest)
                  (final_octet b0 b1 b2 b3 b4 b5 b6));
            True ↦ more_spelled b0 b1 b2 b3 b4 b5 b6 rest (read rest) (read_spelled rest)
          }
      }
  }

theorem more_spelled
      (b0 : Bool)
      (b1 : Bool)
      (b2 : Bool)
      (b3 : Bool)
      (b4 : Bool)
      (b5 : Bool)
      (b6 : Bool)
      (rest : List Octet)
      (step : Step)
    : spelled rest step
      → spelled
        (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 True) rest)
        (read_more b0 b1 b2 b3 b4 b5 b6 step) =
  match step {
    StepValue v r ↦
      match v {
        BinZero ↦ λsp. Proved;
        BinOf p ↦
          λsp.
            cong
              (List Octet)
              (List Octet)
              rest
              (list_append Octet (pos_octets P0 p) r)
              (λl. Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 True) l)
              sp
      };
    StepIncomplete ↦ λsp. Proved;
    StepMalformed ↦ λsp. Proved
  }

theorem octets_shift
      (acc : Partial) (b : Bool) (v : BinNat)
    : Equal (List Octet) (octets_of acc (shift b v)) (push_octets acc b v) =
  match acc {
    P0 ↦
      match v {
        BinZero ↦
          match b {
            True ↦ Refl;
            False ↦ Refl
          };
        BinOf p ↦ Refl
      };
    P1 c0 ↦
      match v {
        BinZero ↦
          match b {
            True ↦ Refl;
            False ↦ Refl
          };
        BinOf p ↦ Refl
      };
    P2 c0 c1 ↦
      match v {
        BinZero ↦
          match b {
            True ↦ Refl;
            False ↦ Refl
          };
        BinOf p ↦ Refl
      };
    P3 c0 c1 c2 ↦
      match v {
        BinZero ↦
          match b {
            True ↦ Refl;
            False ↦ Refl
          };
        BinOf p ↦ Refl
      };
    P4 c0 c1 c2 c3 ↦
      match v {
        BinZero ↦
          match b {
            True ↦ Refl;
            False ↦ Refl
          };
        BinOf p ↦ Refl
      };
    P5 c0 c1 c2 c3 c4 ↦
      match v {
        BinZero ↦
          match b {
            True ↦ Refl;
            False ↦ Refl
          };
        BinOf p ↦ Refl
      };
    P6 c0 c1 c2 c3 c4 c5 ↦
      match v {
        BinZero ↦
          match b {
            True ↦ Refl;
            False ↦ Refl
          };
        BinOf p ↦ Refl
      }
  }

theorem final_octet
      (b0 : Bool) (b1 : Bool) (b2 : Bool) (b3 : Bool) (b4 : Bool) (b5 : Bool) (b6 : Bool)
    : Equal
        (List Octet)
        (octets_of P0 (group b0 b1 b2 b3 b4 b5 b6 BinZero))
        (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet)) =
  (trans
    (List Octet)
    (octets_of
      P0
      (shift b0 (shift b1 (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero))))))))
    (octets_of
      (P1 b0)
      (shift b1 (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero)))))))
    (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet))
    (octets_shift
      P0
      b0
      (shift b1 (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero)))))))
    (trans
      (List Octet)
      (octets_of
        (P1 b0)
        (shift b1 (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero)))))))
      (octets_of (P2 b0 b1) (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero))))))
      (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet))
      (octets_shift (P1 b0) b1 (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero))))))
      (trans
        (List Octet)
        (octets_of (P2 b0 b1) (shift b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero))))))
        (octets_of (P3 b0 b1 b2) (shift b3 (shift b4 (shift b5 (shift b6 BinZero)))))
        (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet))
        (octets_shift (P2 b0 b1) b2 (shift b3 (shift b4 (shift b5 (shift b6 BinZero)))))
        (trans
          (List Octet)
          (octets_of (P3 b0 b1 b2) (shift b3 (shift b4 (shift b5 (shift b6 BinZero)))))
          (octets_of (P4 b0 b1 b2 b3) (shift b4 (shift b5 (shift b6 BinZero))))
          (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet))
          (octets_shift (P3 b0 b1 b2) b3 (shift b4 (shift b5 (shift b6 BinZero))))
          (trans
            (List Octet)
            (octets_of (P4 b0 b1 b2 b3) (shift b4 (shift b5 (shift b6 BinZero))))
            (octets_of (P5 b0 b1 b2 b3 b4) (shift b5 (shift b6 BinZero)))
            (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet))
            (octets_shift (P4 b0 b1 b2 b3) b4 (shift b5 (shift b6 BinZero)))
            (trans
              (List Octet)
              (octets_of (P5 b0 b1 b2 b3 b4) (shift b5 (shift b6 BinZero)))
              (octets_of (P6 b0 b1 b2 b3 b4 b5) (shift b6 BinZero))
              (Cons Octet (MkOctet b0 b1 b2 b3 b4 b5 b6 False) (Nil Octet))
              (octets_shift (P5 b0 b1 b2 b3 b4) b5 (shift b6 BinZero))
              (octets_shift (P6 b0 b1 b2 b3 b4 b5) b6 BinZero)))))))

fn final_last (input : List Octet) : Prop =
  match input {
    Nil ↦ Top;
    Cons o rest ↦
      match o {
        MkOctet b0 b1 b2 b3 b4 b5 b6 more ↦
          match more {
            True ↦ final_last rest;
            False ↦
              match rest {
                Nil ↦ Top;
                Cons next later ↦ Equal Bool True False
              }
          }
      }
  }

theorem prefix_incomplete
      (pre : List Octet) (o : Octet) (post : List Octet)
    : final_last (list_append Octet pre (Cons Octet o post))
      → Equal Step (read pre) StepIncomplete =
  match pre {
    Nil ↦ λlast. Proved;
    Cons x rest ↦
      match x {
        MkOctet b0 b1 b2 b3 b4 b5 b6 more ↦
          match more {
            True ↦
              λlast.
                cong
                  Step
                  Step
                  (read rest)
                  StepIncomplete
                  (read_more b0 b1 b2 b3 b4 b5 b6)
                  (prefix_incomplete rest o post last);
            False ↦
              match rest {
                Nil ↦ λlast. absurd last;
                Cons r rs ↦ λlast. absurd last
              }
          }
      }
  }

theorem octets_final_last (acc : Partial) (v : BinNat) : final_last (octets_of acc v) =
  match v {
    BinZero ↦
      match acc {
        P0 ↦ Proved;
        P1 c0 ↦ Proved;
        P2 c0 c1 ↦ Proved;
        P3 c0 c1 c2 ↦ Proved;
        P4 c0 c1 c2 c3 ↦ Proved;
        P5 c0 c1 c2 c3 c4 ↦ Proved;
        P6 c0 c1 c2 c3 c4 c5 ↦ Proved
      };
    BinOf p ↦ pos_final_last acc p
  }

theorem pos_final_last (acc : Partial) (p : BinPos) : final_last (pos_octets acc p) =
  match p {
    PosOne ↦
      match acc {
        P0 ↦ Proved;
        P1 c0 ↦ Proved;
        P2 c0 c1 ↦ Proved;
        P3 c0 c1 c2 ↦ Proved;
        P4 c0 c1 c2 c3 ↦ Proved;
        P5 c0 c1 c2 c3 c4 ↦ Proved;
        P6 c0 c1 c2 c3 c4 c5 ↦ Proved
      };
    PosBit b q ↦
      match acc {
        P0 ↦ pos_final_last (P1 b) q;
        P1 c0 ↦ pos_final_last (P2 c0 b) q;
        P2 c0 c1 ↦ pos_final_last (P3 c0 c1 b) q;
        P3 c0 c1 c2 ↦ pos_final_last (P4 c0 c1 c2 b) q;
        P4 c0 c1 c2 c3 ↦ pos_final_last (P5 c0 c1 c2 c3 b) q;
        P5 c0 c1 c2 c3 c4 ↦ pos_final_last (P6 c0 c1 c2 c3 c4 b) q;
        P6 c0 c1 c2 c3 c4 c5 ↦ pos_final_last P0 q
      }
  }

theorem odd_pred
      (q : BinPos) (d : BinNat)
    : Equal Nat (nat_of_bin d) (pos_pred q)
      → Equal Nat (pos_pred (odd_of d)) (double (pos_pred q)) =
  match d {
    BinZero ↦ λh. cong Nat Nat Zero (pos_pred q) double h;
    BinOf r ↦ λh. cong Nat Nat (Suc (pos_pred r)) (pos_pred q) double h
  }

theorem dec_pred (p : BinPos) : Equal Nat (nat_of_bin (pos_dec p)) (pos_pred p) =
  match p {
    PosOne ↦ Proved;
    PosBit b q ↦
      match b {
        True ↦ Refl;
        False ↦
          cong
            Nat
            Nat
            (pos_pred (odd_of (pos_dec q)))
            (double (pos_pred q))
            (λk. Suc k)
            (odd_pred q (pos_dec q) (dec_pred q))
      }
  }

theorem fits_leq
      (cap : Nat) (v : BinNat)
    : Equal Bool (fits cap v) (leq_nat (nat_of_bin v) cap) =
  match v {
    BinZero ↦ Proved;
    BinOf p ↦
      match cap {
        Zero ↦ Proved;
        Suc c ↦
          trans
            Bool
            (fits c (pos_dec p))
            (leq_nat (nat_of_bin (pos_dec p)) c)
            (leq_nat (pos_pred p) c)
            (fits_leq c (pos_dec p))
            (cong Nat Bool (nat_of_bin (pos_dec p)) (pos_pred p) (λk. leq_nat k c) (dec_pred p))
      }
  }

theorem admit_value
      (cap : Nat) (v : BinNat) (rest : List Octet)
    : Equal Bool (leq_nat (nat_of_bin v) cap) True
      → Equal VarintBounded
        (admit (fits cap v) v rest)
        (VarintWithin (VarintValue (nat_of_bin v) rest)) =
  λh.
    J
      (λb _.
        Equal VarintBounded (admit b v rest) (VarintWithin (VarintValue (nat_of_bin v) rest)))
      Refl
      (sym
        Bool
        (fits cap v)
        True
        (trans Bool (fits cap v) (leq_nat (nat_of_bin v) cap) True (fits_leq cap v) h))

theorem admit_over
      (cap : Nat) (v : BinNat) (rest : List Octet)
    : Equal Bool (leq_nat (nat_of_bin v) cap) False
      → Equal VarintBounded (admit (fits cap v) v rest) VarintOverCap =
  λh.
    J
      (λb _. Equal VarintBounded (admit b v rest) VarintOverCap)
      Proved
      (sym
        Bool
        (fits cap v)
        False
        (trans Bool (fits cap v) (leq_nat (nat_of_bin v) cap) False (fits_leq cap v) h))

theorem bound_agrees
      (cap : Nat) (step : Step) (n : Nat) (rest : List Octet)
    : Equal VarintResult (publish step) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) True
      → Equal VarintBounded (bound cap step) (VarintWithin (VarintValue n rest)) =
  match step {
    StepValue v r ↦
      λdecoded.
        J
          (λres _.
            Equal Bool (leq_nat (result_value res) cap) True
            → Equal VarintBounded (bound cap (StepValue v r)) (VarintWithin res))
          (admit_value cap v r)
          decoded;
    StepIncomplete ↦ λdecoded. λh. absurd decoded;
    StepMalformed ↦ λdecoded. λh. absurd decoded
  }

theorem bound_refuses
      (cap : Nat) (step : Step) (n : Nat) (rest : List Octet)
    : Equal VarintResult (publish step) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) False
      → Equal VarintBounded (bound cap step) VarintOverCap =
  match step {
    StepValue v r ↦
      λdecoded.
        J
          (λres _.
            Equal Bool (leq_nat (result_value res) cap) False
            → Equal VarintBounded (bound cap (StepValue v r)) VarintOverCap)
          (admit_over cap v r)
          decoded;
    StepIncomplete ↦ λdecoded. λh. absurd decoded;
    StepMalformed ↦ λdecoded. λh. absurd decoded
  }

theorem admit_fits
      (cap : Nat) (v : BinNat) (rest : List Octet) (ok : Bool)
    : Equal Bool (fits cap v) ok
      → Equal Bool (leq_nat (bounded_value (admit ok v rest)) cap) True =
  match ok {
    True ↦
      λe.
        trans
          Bool
          (leq_nat (nat_of_bin v) cap)
          (fits cap v)
          True
          (sym Bool (fits cap v) (leq_nat (nat_of_bin v) cap) (fits_leq cap v))
          e;
    False ↦ λe. Proved
  }

theorem bound_fits
      (cap : Nat) (step : Step)
    : Equal Bool (leq_nat (bounded_value (bound cap step)) cap) True =
  match step {
    StepValue v r ↦ admit_fits cap v r (fits cap v) Refl;
    StepIncomplete ↦ Proved;
    StepMalformed ↦ Proved
  }

-- Bit equality: `bool_eq` is reflexive, a `True` result is equality, and
-- eight equal bits make equal octets.
theorem bit_eq_self (a : Bool) : Equal Bool (bool_eq a a) True =
  match a {
    True ↦ Proved;
    False ↦ Proved
  }

theorem and_bit_eq_self
      (a : Bool) (rest : Bool)
    : Equal Bool rest True → Equal Bool (bool_and (bool_eq a a) rest) True =
  match a {
    True ↦ λsame. same;
    False ↦ λsame. same
  }

theorem bit_head
      (a : Bool) (i : Bool) (rest : Bool)
    : Equal Bool (bool_and (bool_eq a i) rest) True → Equal Bool a i =
  λsame.
    and_cases (bool_eq a i) rest (Equal Bool a i) same (λhead. λtail. bool_eq_sound a i head)

theorem bit_tail
      (a : Bool) (i : Bool) (rest : Bool)
    : Equal Bool (bool_and (bool_eq a i) rest) True → Equal Bool rest True =
  λsame. and_cases (bool_eq a i) rest (Equal Bool rest True) same (λhead. λtail. tail)

theorem bool_eq_sound (a : Bool) : (b : Bool) → Equal Bool (bool_eq a b) True → Equal Bool a b =
  match a {
    True ↦ λb. λh. sym Bool b True h;
    False ↦
      λb.
        match b {
          True ↦ λh. absurd h;
          False ↦ λh. Proved
        }
  }

theorem octet_build
      (a : Bool)
      (b : Bool)
      (c : Bool)
      (d : Bool)
      (e : Bool)
      (f : Bool)
      (g : Bool)
      (h : Bool)
      (i : Bool)
      (j : Bool)
      (k : Bool)
      (l : Bool)
      (m : Bool)
      (n : Bool)
      (p : Bool)
      (q : Bool)
      (ea : Equal Bool a i)
      (eb : Equal Bool b j)
      (ec : Equal Bool c k)
      (ed : Equal Bool d l)
      (ee : Equal Bool e m)
      (ef : Equal Bool f n)
      (eg : Equal Bool g p)
      (eh : Equal Bool h q)
    : Equal Octet (MkOctet a b c d e f g h) (MkOctet i j k l m n p q) =
  J
    (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet z j k l m n p q))
    (J
      (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet a z k l m n p q))
      (J
        (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet a b z l m n p q))
        (J
          (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet a b c z m n p q))
          (J
            (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet a b c d z n p q))
            (J
              (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet a b c d e z p q))
              (J
                (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet a b c d e f z q))
                (J
                  (λz _. Equal Octet (MkOctet a b c d e f g h) (MkOctet a b c d e f g z))
                  Refl
                  eh)
                eg)
              ef)
            ee)
          ed)
        ec)
      eb)
    ea

theorem cons_eq
      (a : Type)
      (x : a)
      (y : a)
      (xs : List a)
      (ys : List a)
      (e1 : Equal a x y)
      (e2 : Equal (List a) xs ys)
    : Equal (List a) (Cons a x xs) (Cons a y ys) =
  J
    (λz _. Equal (List a) (Cons a x xs) (Cons a z ys))
    (cong (List a) (List a) xs ys (λw. Cons a x w) e2)
    e1

fn bit_leq (a : Bool) (b : Bool) (rest : Bool) : Bool =
  match a {
    True ↦
      match b {
        True ↦ rest;
        False ↦ False
      };
    False ↦
      match b {
        True ↦ True;
        False ↦ rest
      }
  }

fn octet_leq (x : Octet) (y : Octet) : Bool =
  match x {
    MkOctet a b c d e f g h ↦
      match y {
        MkOctet i j k l m n p q ↦
          bit_leq
            h
            q
            (bit_leq
              g
              p
              (bit_leq
                f
                n
                (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True)))))))
      }
  }

theorem bit_leq_refl (a : Bool) (rest : Bool) (h : IsTrue rest) : IsTrue (bit_leq a a rest) =
  match a {
    True ↦ h;
    False ↦ h
  }

theorem bit_leq_antisym
      (a : Bool) (there : Bool) (back : Bool)
    : (b : Bool)
      → IsTrue (bit_leq a b there)
      → IsTrue (bit_leq b a back)
      → And (Equal Bool a b) (And (IsTrue there) (IsTrue back)) =
  match a {
    True ↦
      λb.
        match b {
          True ↦ λh back_h. (Proved, (h, back_h));
          False ↦ λh _. absurd h
        };
    False ↦
      λb.
        match b {
          True ↦ λ_ h. absurd h;
          False ↦ λh back_h. (Proved, (h, back_h))
        }
  }

theorem bit_leq_trans
      (first : Bool)
      (second : Bool)
      (whole : Bool)
      (rest : IsTrue first → IsTrue second → IsTrue whole)
      (a : Bool)
    : (b : Bool)
      → (c : Bool)
      → IsTrue (bit_leq a b first)
      → IsTrue (bit_leq b c second)
      → IsTrue (bit_leq a c whole) =
  match a {
    True ↦
      λb.
        match b {
          True ↦
            λc.
              match c {
                True ↦ rest;
                False ↦ λ_ h. absurd h
              };
          False ↦ λc h _. absurd h
        };
    False ↦
      λb.
        match b {
          True ↦
            λc.
              match c {
                True ↦ λ_ _. Proved;
                False ↦ λ_ h. absurd h
              };
          False ↦
            λc.
              match c {
                True ↦ λ_ _. Proved;
                False ↦ rest
              }
        }
  }

theorem bit_leq_total
      (there : Bool) (back : Bool) (h : IsTrue (bool_or there back)) (a : Bool)
    : (b : Bool) → IsTrue (bool_or (bit_leq a b there) (bit_leq b a back)) =
  match a {
    True ↦
      λb.
        match b {
          True ↦ h;
          False ↦ Proved
        };
    False ↦
      λb.
        match b {
          True ↦ Proved;
          False ↦ h
        }
  }

theorem octet_leq_refl (x : Octet) : IsTrue (octet_leq x x) =
  match x {
    MkOctet a b c d e f g h ↦
      bit_leq_refl
        h
        (bit_leq
          g
          g
          (bit_leq
            f
            f
            (bit_leq e e (bit_leq d d (bit_leq c c (bit_leq b b (bit_leq a a True)))))))
        (bit_leq_refl
          g
          (bit_leq
            f
            f
            (bit_leq e e (bit_leq d d (bit_leq c c (bit_leq b b (bit_leq a a True))))))
          (bit_leq_refl
            f
            (bit_leq e e (bit_leq d d (bit_leq c c (bit_leq b b (bit_leq a a True)))))
            (bit_leq_refl
              e
              (bit_leq d d (bit_leq c c (bit_leq b b (bit_leq a a True))))
              (bit_leq_refl
                d
                (bit_leq c c (bit_leq b b (bit_leq a a True)))
                (bit_leq_refl
                  c
                  (bit_leq b b (bit_leq a a True))
                  (bit_leq_refl b (bit_leq a a True) (bit_leq_refl a True Proved)))))))
  }

theorem octet_leq_total
      (x : Octet) (y : Octet)
    : IsTrue (bool_or (octet_leq x y) (octet_leq y x)) =
  match x {
    MkOctet a b c d e f g h ↦
      match y {
        MkOctet i j k l m n p q ↦
          bit_leq_total
            (bit_leq
              g
              p
              (bit_leq
                f
                n
                (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True)))))))
            (bit_leq
              p
              g
              (bit_leq
                n
                f
                (bit_leq m e (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True)))))))
            (bit_leq_total
              (bit_leq
                f
                n
                (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True))))))
              (bit_leq
                n
                f
                (bit_leq m e (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True))))))
              (bit_leq_total
                (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True)))))
                (bit_leq m e (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True)))))
                (bit_leq_total
                  (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True))))
                  (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True))))
                  (bit_leq_total
                    (bit_leq c k (bit_leq b j (bit_leq a i True)))
                    (bit_leq k c (bit_leq j b (bit_leq i a True)))
                    (bit_leq_total
                      (bit_leq b j (bit_leq a i True))
                      (bit_leq j b (bit_leq i a True))
                      (bit_leq_total
                        (bit_leq a i True)
                        (bit_leq i a True)
                        (bit_leq_total True True Proved a i)
                        b
                        j)
                      c
                      k)
                    d
                    l)
                  e
                  m)
                f
                n)
              g
              p)
            h
            q
      }
  }

theorem octet_leq_trans
      (x : Octet) (y : Octet) (z : Octet)
    : IsTrue (octet_leq x y) → IsTrue (octet_leq y z) → IsTrue (octet_leq x z) =
  match x {
    MkOctet a b c d e f g h ↦
      match y {
        MkOctet i j k l m n p q ↦
          match z {
            MkOctet r s t u v w x2 y2 ↦
              bit_leq_trans
                (bit_leq
                  g
                  p
                  (bit_leq
                    f
                    n
                    (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True)))))))
                (bit_leq
                  p
                  x2
                  (bit_leq
                    n
                    w
                    (bit_leq m v (bit_leq l u (bit_leq k t (bit_leq j s (bit_leq i r True)))))))
                (bit_leq
                  g
                  x2
                  (bit_leq
                    f
                    w
                    (bit_leq e v (bit_leq d u (bit_leq c t (bit_leq b s (bit_leq a r True)))))))
                (bit_leq_trans
                  (bit_leq
                    f
                    n
                    (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True))))))
                  (bit_leq
                    n
                    w
                    (bit_leq m v (bit_leq l u (bit_leq k t (bit_leq j s (bit_leq i r True))))))
                  (bit_leq
                    f
                    w
                    (bit_leq e v (bit_leq d u (bit_leq c t (bit_leq b s (bit_leq a r True))))))
                  (bit_leq_trans
                    (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True)))))
                    (bit_leq m v (bit_leq l u (bit_leq k t (bit_leq j s (bit_leq i r True)))))
                    (bit_leq e v (bit_leq d u (bit_leq c t (bit_leq b s (bit_leq a r True)))))
                    (bit_leq_trans
                      (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True))))
                      (bit_leq l u (bit_leq k t (bit_leq j s (bit_leq i r True))))
                      (bit_leq d u (bit_leq c t (bit_leq b s (bit_leq a r True))))
                      (bit_leq_trans
                        (bit_leq c k (bit_leq b j (bit_leq a i True)))
                        (bit_leq k t (bit_leq j s (bit_leq i r True)))
                        (bit_leq c t (bit_leq b s (bit_leq a r True)))
                        (bit_leq_trans
                          (bit_leq b j (bit_leq a i True))
                          (bit_leq j s (bit_leq i r True))
                          (bit_leq b s (bit_leq a r True))
                          (bit_leq_trans
                            (bit_leq a i True)
                            (bit_leq i r True)
                            (bit_leq a r True)
                            (bit_leq_trans True True True (λ_ _. Proved) a i r)
                            b
                            j
                            s)
                          c
                          k
                          t)
                        d
                        l
                        u)
                      e
                      m
                      v)
                    f
                    n
                    w)
                  g
                  p
                  x2)
                h
                q
                y2
          }
      }
  }

theorem octet_leq_antisym
      (x : Octet)
    : (y : Octet) → IsTrue (octet_leq x y) → IsTrue (octet_leq y x) → Equal Octet x y =
  match x {
    MkOctet a b c d e f g h ↦
      λy.
        match y {
          MkOctet i j k l m n p q ↦
            λthere back.
              let
                at7 =
                  bit_leq_antisym
                    h
                    (bit_leq
                      g
                      p
                      (bit_leq
                        f
                        n
                        (bit_leq
                          e
                          m
                          (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True)))))))
                    (bit_leq
                      p
                      g
                      (bit_leq
                        n
                        f
                        (bit_leq
                          m
                          e
                          (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True)))))))
                    q
                    there
                    back;
                at6 =
                  bit_leq_antisym
                    g
                    (bit_leq
                      f
                      n
                      (bit_leq
                        e
                        m
                        (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True))))))
                    (bit_leq
                      n
                      f
                      (bit_leq
                        m
                        e
                        (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True))))))
                    p
                    at7.2.1
                    at7.2.2;
                at5 =
                  bit_leq_antisym
                    f
                    (bit_leq e m (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True)))))
                    (bit_leq m e (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True)))))
                    n
                    at6.2.1
                    at6.2.2;
                at4 =
                  bit_leq_antisym
                    e
                    (bit_leq d l (bit_leq c k (bit_leq b j (bit_leq a i True))))
                    (bit_leq l d (bit_leq k c (bit_leq j b (bit_leq i a True))))
                    m
                    at5.2.1
                    at5.2.2;
                at3 =
                  bit_leq_antisym
                    d
                    (bit_leq c k (bit_leq b j (bit_leq a i True)))
                    (bit_leq k c (bit_leq j b (bit_leq i a True)))
                    l
                    at4.2.1
                    at4.2.2;
                at2 =
                  bit_leq_antisym
                    c
                    (bit_leq b j (bit_leq a i True))
                    (bit_leq j b (bit_leq i a True))
                    k
                    at3.2.1
                    at3.2.2;
                at1 = bit_leq_antisym b (bit_leq a i True) (bit_leq i a True) j at2.2.1 at2.2.2;
                at0 = bit_leq_antisym a True True i at1.2.1 at1.2.2
              in
                octet_build
                  a
                  b
                  c
                  d
                  e
                  f
                  g
                  h
                  i
                  j
                  k
                  l
                  m
                  n
                  p
                  q
                  at0.1
                  at1.1
                  at2.1
                  at3.1
                  at4.1
                  at5.1
                  at6.1
                  at7.1
        }
  }

instance Ord Octet {
  leq = octet_leq;
  refl = octet_leq_refl;
  antisym = octet_leq_antisym;
  trans = octet_leq_trans;
  total = octet_leq_total
}

pub const octets_order : Ord (List Octet) =
  ord_with_leq (List Octet) list_order octets_leq octets_leq_agrees

pub theorem octets_order_agrees
      (xs : List Octet) (ys : List Octet)
    : Equal Bool
        (ord_leq_at (List Octet) octets_order xs ys)
        (ord_leq_at (List Octet) (Ord_instance_List Octet Ord_instance_Octet) xs ys) =
  octets_leq_agrees xs ys

fn octets_leq (xs : List Octet) (ys : List Octet) : Bool =
  match xs {
    Nil ↦ True;
    Cons x xs2 ↦
      match ys {
        Nil ↦ False;
        Cons y ys2 ↦
          match octet_eq x y {
            True ↦ octets_leq xs2 ys2;
            False ↦ octet_leq x y
          }
      }
  }

fn verdict (forward : Bool) (back : Bool) : OrdResult =
  match forward {
    True ↦
      match back {
        True ↦ Eq;
        False ↦ Lt
      };
    False ↦ Gt
  }

fn by_eq (same : Bool) (tail : Bool) (forward : Bool) : Bool =
  match same {
    True ↦ tail;
    False ↦ forward
  }

theorem head_agrees
      (tail : Bool)
      (compared : OrdResult)
      (rest : Equal Bool tail (ord_result_leq compared))
      (same : Bool)
      (forward : Bool)
      (back : Bool)
    : (IsTrue same → And (IsTrue forward) (IsTrue back))
      → (IsTrue forward → IsTrue back → IsTrue same)
      → Equal Bool
        (by_eq same tail forward)
        (ord_result_leq (pair_compare_result_of compared (verdict forward back))) =
  match same {
    True ↦
      match forward {
        True ↦
          match back {
            True ↦ λ_ _. rest;
            False ↦ λhit _. absurd ((hit Proved).2)
          };
        False ↦ λhit _. absurd ((hit Proved).1)
      };
    False ↦
      match forward {
        True ↦
          match back {
            True ↦ λ_ miss. absurd (miss Proved Proved);
            False ↦ λ_ _. Proved
          };
        False ↦ λ_ _. Proved
      }
  }

fn compared (x : Octet) (y : Octet) : OrdResult = verdict (octet_leq x y) (octet_leq y x)

theorem octet_leq_of_equal
      (x : Octet) (y : Octet) (same : Equal Octet x y)
    : And (IsTrue (octet_leq x y)) (IsTrue (octet_leq y x)) =
  J
    (λz _. And (IsTrue (octet_leq x z)) (IsTrue (octet_leq z x)))
    (octet_leq_refl x, octet_leq_refl x)
    same

const list_order : Ord (List Octet) = Ord_instance_List Octet Ord_instance_Octet

theorem octets_leq_agrees
      (xs : List Octet)
    : (ys : List Octet)
      → Equal Bool (octets_leq xs ys) (ord_leq_at (List Octet) list_order xs ys) =
  match xs {
    Nil ↦
      λys.
        match ys {
          Nil ↦ Proved;
          Cons _ _ ↦ Proved
        };
    Cons x xs2 ↦
      λys.
        match ys {
          Nil ↦ Proved;
          Cons y ys2 ↦
            head_agrees
              (octets_leq xs2 ys2)
              (list_compare Octet compared xs2 ys2)
              (octets_leq_agrees xs2 ys2)
              (octet_eq x y)
              (octet_leq x y)
              (octet_leq y x)
              (λhit. octet_leq_of_equal x y (octet_eq_sound x y hit))
              (λthere back.
                J
                  (λz _. IsTrue (octet_eq x z))
                  (octet_eq_self x)
                  (octet_leq_antisym x y there back))
        }
  }

fn ord_with_leq
      (a : Type)
      (d : Ord a)
      (leq : a → a → Bool)
      (agrees : (x : a) → (y : a) → Equal Bool (leq x y) (ord_leq_at a d x y))
    : Ord a =
  let
    reflexive = moved_refl a d leq agrees;
    antisymmetric = moved_antisym a d leq agrees;
    transitive = moved_trans a d leq agrees;
    either = moved_total a d leq agrees
  in
    {leq = leq, refl = reflexive, antisym = antisymmetric, trans = transitive, total = either}

theorem to_leq
      (a : Type)
      (d : Ord a)
      (leq : a → a → Bool)
      (agrees : (x : a) → (y : a) → Equal Bool (leq x y) (ord_leq_at a d x y))
      (x : a)
      (y : a)
      (below : IsTrue (ord_leq_at a d x y))
    : IsTrue (leq x y) =
  trans Bool (leq x y) (ord_leq_at a d x y) True (agrees x y) below

theorem from_leq
      (a : Type)
      (d : Ord a)
      (leq : a → a → Bool)
      (agrees : (x : a) → (y : a) → Equal Bool (leq x y) (ord_leq_at a d x y))
      (x : a)
      (y : a)
      (below : IsTrue (leq x y))
    : IsTrue (ord_leq_at a d x y) =
  trans
    Bool
    (ord_leq_at a d x y)
    (leq x y)
    True
    (sym Bool (leq x y) (ord_leq_at a d x y) (agrees x y))
    below

theorem moved_refl
      (a : Type)
      (d : Ord a)
      (leq : a → a → Bool)
      (agrees : (x : a) → (y : a) → Equal Bool (leq x y) (ord_leq_at a d x y))
      (x : a)
    : IsTrue (leq x x) =
  to_leq a d leq agrees x x (d.refl x)

theorem moved_antisym
      (a : Type)
      (d : Ord a)
      (leq : a → a → Bool)
      (agrees : (x : a) → (y : a) → Equal Bool (leq x y) (ord_leq_at a d x y))
      (x : a)
      (y : a)
      (there : IsTrue (leq x y))
      (back : IsTrue (leq y x))
    : Equal a x y =
  d.antisym x y (from_leq a d leq agrees x y there) (from_leq a d leq agrees y x back)

theorem moved_trans
      (a : Type)
      (d : Ord a)
      (leq : a → a → Bool)
      (agrees : (x : a) → (y : a) → Equal Bool (leq x y) (ord_leq_at a d x y))
      (x : a)
      (y : a)
      (z : a)
      (first : IsTrue (leq x y))
      (second : IsTrue (leq y z))
    : IsTrue (leq x z) =
  to_leq
    a
    d
    leq
    agrees
    x
    z
    (d.trans x y z (from_leq a d leq agrees x y first) (from_leq a d leq agrees y z second))

theorem moved_total
      (a : Type)
      (d : Ord a)
      (leq : a → a → Bool)
      (agrees : (x : a) → (y : a) → Equal Bool (leq x y) (ord_leq_at a d x y))
      (x : a)
      (y : a)
    : IsTrue (bool_or (leq x y) (leq y x)) =
  J
    (λforward _. IsTrue (bool_or forward (leq y x)))
    (J
      (λback _. IsTrue (bool_or (ord_leq_at a d x y) back))
      (d.total x y)
      (sym Bool (leq y x) (ord_leq_at a d y x) (agrees y x)))
    (sym Bool (leq x y) (ord_leq_at a d x y) (agrees x y))
```

## 3. Using it

A reader takes a length from the front of its input and keeps the payload
that follows. For any value and remainder, `decode_encode` gives both back:

```ken example
import Protocol.Encoding.Varint
  (Octet, VarintResult, VarintValue, encode, decode, decode_encode)

import Data.Collections.Derived (list_append)

theorem read_length_keeps_payload
      (n : Nat) (payload : List Octet)
    : Equal VarintResult
        (decode (list_append Octet (encode n) payload))
        (VarintValue n payload) =
  decode_encode n payload
```

A streaming reader that has received only part of an encoding applies
`incomplete_prefix` and waits for more input instead of reporting an
error.

A reader of a file that may be damaged calls `decode_within` with its
largest acceptable length. `decode_within_agrees` says an admitted length
is the value `decode` gives, with the same remainder, and
`decode_within_refuses` says a larger canonical length is refused rather
than returned or reported as damage. `decode_within_fits` lets a caller
rely on the cap for every value it is handed, without decoding again.

A parser that compares an input octet with a literal uses `octet_eq`.
A proof about that parser uses `octet_eq_self` to accept the literal
itself, and `octet_eq_sound` to learn that an accepted octet is the
literal. A parser that compares a whole name or method with `list_eq
Octet octet_eq` uses `octets_eq_self` and `octets_eq_sound` the same way.

## 4. Laws & proofs

Internally a value travels as a canonical binary number. `BinPos` is
`PosOne` or a low bit above a smaller positive number, and `BinNat` adds a
distinct zero, so leading zero bits cannot be written and the binary form
of a number is unique. `bin_of_nat` and `nat_of_bin` are mutually inverse
(`nat_bin_nat`, `bin_nat_bin`) by structural induction, with no arithmetic
import. The reader refuses a continuation octet whose tail reads as
`BinZero`, so every value it accepts is one `encode` produces; that single
refusal is the whole canonicality argument.

`decode_encode` reads the octet chunking of a binary value back to the
same value and remainder (`read_octets`, by induction on the chunking),
then converts back to `Nat` with `nat_bin_nat`. `encode_decode` uses the
private predicate `spelled`, which says that a successful read's input is
the encoding of its value followed by its remainder. `read_spelled` proves
it for every input by induction on the input; `publish_spelled` carries the
decoded equation through `J` to the public value and remainder, and the
incomplete and malformed arms are absurd.

`incomplete_prefix` uses the private predicate `final_last`: every octet
before the last of a list has its continuation flag set.
`octets_final_last` and `pos_final_last` prove it for every encoding by
induction on the binary value and the accumulator. The premise transports
it, by `J` over the reversed equation, to `pre` followed by a nonempty
suffix. `prefix_incomplete` then inducts on `pre`: a continuation octet
passes the tail's incomplete result through, and a final octet inside the
prefix would have a later octet after it, which `final_last` makes absurd.
The empty prefix reads as incomplete directly.

`decode_within` runs the same private `read` as `decode`, then `bound`
consults the cap only on a finished canonical value; the incomplete and
malformed steps pass through wrapped. `fits` compares the binary value
with the cap by peeling one successor from the cap and decrementing the
binary value with `pos_dec`, so it stops after at most `cap` steps and
`nat_of_bin` runs only on the admitted branch. `dec_pred` proves the
decrement is the predecessor, by induction on the binary value with
`odd_pred` for the borrow, and `fits_leq` then proves `fits cap v` is
`leq_nat (nat_of_bin v) cap` by induction on the value and the cap.
`admit_value` and `admit_over` turn that equation into the two outcomes
by `J` over the Boolean, and `bound_agrees` and `bound_refuses` carry the
public `decode` premise through `J` onto the reader's step; the
incomplete and malformed steps are absurd under it. For
`decode_within_fits`, `bounded_value` reads the number back out of a
bounded result, `bound_fits` shows it is always within the cap, and `J`
over the premise transports that to the returned value.

`octet_eq_self` splits the octet into its bits; `bit_eq_self` and
`and_bit_eq_self` show each `bool_eq` conjunct is `True` from bit 7 up.
`octet_eq_sound` splits both octets. `bit_tail` peels one conjunct off the
`True` premise at a time, `bit_head` and `bool_eq_sound` turn each peeled
conjunct into equality of the two bits, and `octet_build` rebuilds equal
octets from the eight bit equations by `J`.

`octets_eq_self` and `octets_eq_sound` follow `list_eq` one octet at a
time. Each rewrites the head comparison with `J`, because `list_eq`
matches on that comparison's result, which is not a constructor until it
is rewritten. `octets_eq_self` uses `octet_eq_self` at the head and
recursion on the tail. `octets_eq_sound` uses `octet_eq_sound` at the
head and recursion on the tails, and `cons_eq` joins the two equations;
a `False` head comparison or a length mismatch makes the premise absurd.

`octet_leq` is eight steps of `bit_leq`, which decides by its two bits when they
differ and passes on the answer for the lower bits when they agree. Each law of
the order is proved once for such a step, from the same law for the lower bits,
and is then applied eight times. For antisymmetry the step gives the equation of
its two bits, and `octet_build` joins the eight equations.

`octets_leq_agrees` follows two octet strings to the first place where they
differ. The instance for lists asks there whether each octet is at most the
other and makes an `OrdResult` of the two answers, `verdict`. `head_agrees`
goes through the answers that the three tests on a pair of octets can give. Two
of the combinations cannot happen: equal octets are at most each other
(`octet_leq_of_equal`), and octets that are at most each other are equal, by
antisymmetry. In all others the two orders give the same `Bool`. `ord_with_leq`
then carries the four laws of the instance for lists over to `octets_leq`,
because each speaks only about those answers.

## 5. Design notes

The structural octet keeps the digit and the continuation flag visible to
pattern matching, so the decoder needs no division and canonicality is a
structural fact. A bounded `Nat` digit or a finite index would carry a
range premise and division facts the catalog does not prove, and the
primitive `UInt8` has no bit the kernel can compute. The adapters between
`Octet` and `UInt8`, and so `Bytes`, live here as unproved glue for
byte-stream clients: `from_host` and `to_host` carry no law, and a law about
them would need a new trusted fact.

A fixed-width range such as a 64-bit limit, or a budget on input length,
is client policy rather than a decoding rule of this package. The cap of
`decode_within` is that policy's hook: the caller chooses it, and the
package only promises the cap is respected and agrees with `decode`.

Exceeding the cap is a separate outcome in a wrapper type rather than a
new `VarintResult` constructor or a reuse of `VarintMalformed`. Adding a
constructor would change an existing export, and an over-cap length is
well formed, just too large; a record reader must tell it apart from
damage and from a torn length.

The laws are about values, not cost. `decode` converts its result to a
unary `Nat`, so a ten-octet length declaring about 2^63 builds that many
cells. The capped reader keeps the length in binary form until it is
admitted, so its work depends on the octets read and the cap, not on the
size of a refused length. That is an algorithmic argument, not a checked
complexity, time or stack guarantee; a CLI test observes it once in
the interpreter.

The instance for lists would do as the order of octet strings, and costs more.
For each pair of octets up to the first difference it asks for the order in both
directions, and makes an `OrdResult` of the two answers. Keys often begin alike,
and then most of these pairs are equal. `octets_order` is for octets alone: the
same step for every element type would take the equality and the order as
functions, and in a compiled program that was slower.

## 6. References

- **Ken specification** —
  [Protocol encoding: unsigned varints](../../../../spec/50-stdlib/73-protocol-encoding.md)
  — the octet representation, decoding cases, the three Completion laws,
  and §§1.5–1.6 capped decoding with its three laws.
- **Collections provider** —
  [Derived collections](../../Data/Collections/Derived.ken.md)
  — `list_append`, the spelling of an encoding followed by its remainder.
- **Transport provider** —
  [Transport](../../Core/Logic/Transport.ken.md)
  — `cong`, `sym` and `trans` over equality.
- **Comparison provider** —
  [Structural comparison](../../Core/Logic/Compare.ken.md)
  — `list_eq`, the list comparison the two list-level laws are stated
  with, and `list_compare` and `pair_compare_result_of`, with which the proof
  of `octets_order_agrees` writes out the order of lists. The answers of both
  are those of [`OrdResult`](../../Core/Logic/OrdResult.ken.md).
- **Narrowing provider** —
  [Fixed-width integers](../../Data/Numeric/FixedWidth.ken.md)
  — `intToUInt8`, the checked narrowing behind `to_host`.
- **Order and Boolean provider** —
  [Lawful classes](../../Core/Classes/LawfulClasses.ken.md)
  — `leq_nat`, the order test the capped laws compare the cap with,
  `bool_eq`, `bool_and` and `and_cases` behind `octet_eq` and its laws, and
  `Ord` with its instance for lists.

## 7. Trust & derivation

1. **Public API.** `Octet` with `MkOctet`, `VarintResult` with
   `VarintValue`, `VarintIncomplete` and `VarintMalformed`,
   `VarintBounded` with `VarintWithin` and `VarintOverCap`, the octet
   reader `octet_value`, the host-byte adapters `from_host`, `to_host`
   and `octet_of_code`, the octet comparison `octet_eq`, the orders
   `instance Ord Octet` and `octets_order`, the three
   operations `encode`, `decode` and `decode_within`, and eleven checked
   laws: `decode_encode`, `encode_decode`, `incomplete_prefix`,
   `octet_eq_self`, `octet_eq_sound`, `octets_eq_self`, `octets_eq_sound`,
   `decode_within_agrees`, `decode_within_refuses`, `decode_within_fits`
   and `octets_order_agrees`.
2. **Derivation.** `Bool`, `Nat` and `List` are existing carriers. The
   private binary carrier, reader, writer and capped comparison are
   structural recursion; the proofs use `cong`, `sym`, `trans`, `J` and
   `absurd` only, and `leq_nat` is the provider's order test.
   `octet_value` folds the eight bits with the prelude's `add_int` and
   `mul_int`; no law mentions it. `from_host` and `to_host` are structural
   recursion over the list, with the prelude's `uint8_to_int` and
   `FixedWidth`'s `intToUInt8`; `octet_of_code` compares and subtracts
   with the prelude's `leq_int` and `sub_int`. No law mentions them.
   `octet_eq` is a conjunction of eight `bool_eq` tests, and its laws use
   `and_cases`, `sym`, `J` and `absurd`.
   `octet_leq` is eight nested case splits, and its laws are case splits
   on the bits. `octets_leq` is structural recursion on both lists, and the
   laws of `octets_order` are those of the instance for lists, carried over
   with `trans`, `sym` and `J`.
   The list-level laws are structural recursion on the left list over
   `list_eq`, using `cong`, `sym`, `J` and `absurd`.
3. **Trusted-base delta.** Zero: all eleven laws and the four of each
   order have checked proof bodies, and the package adds no `Axiom`,
   postulate, primitive or foreign operation. Inherited trust from the
   prelude and the providers stays distinct from local trust.
4. **Validation.** The
   [varint seed](../../../../conformance/stdlib/protocol-encoding/seed-varint.md)
   states the four vectors, the two nullary outcomes and their refused
   twins. The `cat_protocol_encoding_varint` package test compares exact
   trusted identity sets across the package load and its client, checks
   the three laws' owned Transparent bodies and open applications, the
   seed's closed rows, and each refused twin on its own fresh accepted
   prefix. It also applies `incomplete_prefix` to the split of the
   128 encoding after its first octet. For `octet_eq` it applies both laws
   at open arguments, compares `0x01` with itself and with the eight
   octets that differ from it at exactly one bit, and refuses each claim
   that one of those eight compares equal. For the list-level laws it
   applies both at open arguments, compares `[0x01, 0x80]` with itself,
   and refuses each claim that the shorter, high-bit-changed or reordered
   control compares equal. The
   [capped seed](../../../../conformance/stdlib/protocol-encoding/seed-bounded-decode.md)
   states the cap boundaries and the timed pair. The package test checks
   the capped laws' owned bodies and open applications, the at-cap,
   zero-cap and incomplete or malformed passthrough rows as kernel rows,
   and their refused twins. The `cat_protocol_encoding_bounded_decode`
   CLI test runs the timed pair in the interpreter: the capped read of
   the ten-octet 2^63 length prints its refusal within the deadline, and
   the uncapped decode-and-compare prints nothing by then. The
   `cat_ordered_table_runs` CLI test runs a table with `octets_order`, and
   compares pairs of keys by both orders, in the interpreter and as a
   compiled program. None of these tests is official conformance-runner
   execution or CI.
