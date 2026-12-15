# Length-prefixed frames

A frame is a payload preceded by the canonical varint encoding of its octet
length. `frame` writes one; `unframe` reads one frame at the head of its input
and reports the payload with the untouched remainder, incomplete input, or a
malformed length. Three checked laws cover the round trip, canonicality and
strict prefixes. `unframe_within` reads under a caller's cap on the
declared payload length and refuses a larger declaration without building
it; two more checked laws tie it to `unframe`.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A record log stores one record after another on a single octet stream. To
read a record back, the reader has to know where it ends without
interpreting its contents, and it has to tell a record that is still being
written from a stream that is damaged. A length prefix answers both: the
reader decodes the length, takes exactly that many octets, and leaves the
rest of the input alone. If the stream stops partway through, the reader
reports incomplete input and waits. The intended client is the
`kv_service` record log, which must wait rather than fail on a torn tail.
Frame builds on `Protocol.Encoding.Varint` for the length and adds no
change to that package.

## 2. Definition

`frame payload` is the canonical varint encoding of `length Octet payload`
followed by the payload unchanged. The length counts octets, and the empty
payload still has a prefix: the one-octet encoding of zero.

`unframe` decodes one length at the head of its input and maps Varint's
three outcomes. An incomplete length, including empty input, gives
`FrameIncomplete`. A malformed length gives `FrameMalformed`, and the reader
does not try to resynchronize. A length `n` with remainder `mid` takes the
first `n` octets of `mid`: if fewer have arrived the result is
`FrameIncomplete`, and otherwise it is `FrameValue` with those octets as the
payload and every later octet as the remainder. Neither the payload nor the
remainder is interpreted, so only a malformed length is malformed. The
result constructors carry the `Frame` prefix so they do not collide with
other decoders' exports.

`unframe_within cap` applies an inclusive `Nat` cap to the declared
payload length, not to the prefix, the total input or the payload that
has arrived. It reads the length with Varint's `decode_within`. A wrapped
incomplete or malformed length gives `FrameWithin FrameIncomplete` or
`FrameWithin FrameMalformed`. An over-cap length gives `FrameOverCap`
without looking at the payload, even when the payload is absent or
short. An admitted length takes the payload exactly as `unframe` does and
wraps the result in `FrameWithin`.

The public declarations lead the source: `FrameResult`, `frame`, `unframe`,
then `unframe_frame`, `frame_canonical` and `frame_incomplete_prefix`,
then `FrameBounded`, `unframe_within`, `unframe_within_agrees` and
`unframe_within_refuses`. The private reader follows: `route` maps a
varint result, `route_within` maps a bounded one, `take_payload` takes the
declared number of octets, and `cons_payload` puts a taken octet in front
of the payload. The proof lemmas come last, grouped by law. The package
imports `leq_nat`, `cong`, `sym` and `trans`, `list_append` and its
attached `list_append::assoc`, `length`, and Varint's octet, result
types, codec, capped reader and the five laws its proofs use.

```ken
import Core.Classes.LawfulClasses (leq_nat)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (length)

import Protocol.Encoding.Varint
  (Octet,
    VarintResult,
    VarintValue,
    VarintIncomplete,
    VarintMalformed,
    encode,
    decode,
    decode_encode,
    encode_decode,
    incomplete_prefix,
    VarintBounded,
    VarintWithin,
    VarintOverCap,
    decode_within,
    decode_within_agrees,
    decode_within_refuses)

pub data FrameResult : Type where {
  FrameValue : (payload : List Octet) → (rest : List Octet) → FrameResult;
  FrameIncomplete : FrameResult;
  FrameMalformed : FrameResult
}

export FrameValue, FrameIncomplete, FrameMalformed

pub fn frame (payload : List Octet) : List Octet =
  list_append Octet (encode (length Octet payload)) payload

pub fn unframe (input : List Octet) : FrameResult = route (decode input)

pub theorem unframe_frame
      (payload : List Octet) (rest : List Octet)
    : Equal FrameResult
        (unframe (list_append Octet (frame payload) rest))
        (FrameValue payload rest) =
  trans
    FrameResult
    (unframe (list_append Octet (frame payload) rest))
    (route
      (decode
        (list_append Octet (encode (length Octet payload)) (list_append Octet payload rest))))
    (FrameValue payload rest)
    (cong
      (List Octet)
      FrameResult
      (list_append Octet (list_append Octet (encode (length Octet payload)) payload) rest)
      (list_append Octet (encode (length Octet payload)) (list_append Octet payload rest))
      unframe
      (list_append::assoc Octet (encode (length Octet payload)) payload rest))
    (trans
      FrameResult
      (route
        (decode
          (list_append Octet (encode (length Octet payload)) (list_append Octet payload rest))))
      (route (VarintValue (length Octet payload) (list_append Octet payload rest)))
      (FrameValue payload rest)
      (cong
        VarintResult
        FrameResult
        (decode
          (list_append Octet (encode (length Octet payload)) (list_append Octet payload rest)))
        (VarintValue (length Octet payload) (list_append Octet payload rest))
        route
        (decode_encode (length Octet payload) (list_append Octet payload rest)))
      (take_payload_length payload rest))

pub theorem frame_canonical
      (input : List Octet) (payload : List Octet) (rest : List Octet)
    : Equal FrameResult (unframe input) (FrameValue payload rest)
      → Equal (List Octet) input (list_append Octet (frame payload) rest) =
  read_canonical input payload rest (decode input) Refl

pub theorem frame_incomplete_prefix
      (payload : List Octet) (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (frame payload)
      → Equal FrameResult (unframe pre) FrameIncomplete =
  cut_cases
    o
    post
    payload
    (Equal FrameResult (unframe pre) FrameIncomplete)
    (encode (length Octet payload))
    pre
    (λc. λin_length. length_cut payload pre o c in_length)
    (λc. λat_length. λin_payload. payload_cut payload pre c o post at_length in_payload)

pub data FrameBounded : Type where {
  FrameWithin : (result : FrameResult) → FrameBounded;
  FrameOverCap : FrameBounded
}

export FrameWithin, FrameOverCap

pub fn unframe_within (cap : Nat) (input : List Octet) : FrameBounded =
  route_within (decode_within cap input)

pub theorem unframe_within_agrees
      (cap : Nat) (input : List Octet) (n : Nat) (mid : List Octet)
    : Equal VarintResult (decode input) (VarintValue n mid)
      → Equal Bool (leq_nat n cap) True
      → Equal FrameBounded (unframe_within cap input) (FrameWithin (unframe input)) =
  λdecoded.
    λfits.
      trans
        FrameBounded
        (unframe_within cap input)
        (FrameWithin (route (VarintValue n mid)))
        (FrameWithin (unframe input))
        (cong
          VarintBounded
          FrameBounded
          (decode_within cap input)
          (VarintWithin (VarintValue n mid))
          route_within
          (decode_within_agrees cap input n mid decoded fits))
        (cong
          VarintResult
          FrameBounded
          (VarintValue n mid)
          (decode input)
          (λr. FrameWithin (route r))
          (sym VarintResult (decode input) (VarintValue n mid) decoded))

pub theorem unframe_within_refuses
      (cap : Nat) (input : List Octet) (n : Nat) (mid : List Octet)
    : Equal VarintResult (decode input) (VarintValue n mid)
      → Equal Bool (leq_nat n cap) False
      → Equal FrameBounded (unframe_within cap input) FrameOverCap =
  λdecoded.
    λover.
      cong
        VarintBounded
        FrameBounded
        (decode_within cap input)
        VarintOverCap
        route_within
        (decode_within_refuses cap input n mid decoded over)

fn route (r : VarintResult) : FrameResult =
  match r {
    VarintValue n rest ↦ take_payload n rest;
    VarintIncomplete ↦ FrameIncomplete;
    VarintMalformed ↦ FrameMalformed
  }

fn route_within (b : VarintBounded) : FrameBounded =
  match b {
    VarintWithin r ↦ FrameWithin (route r);
    VarintOverCap ↦ FrameOverCap
  }

fn take_payload (n : Nat) (input : List Octet) : FrameResult =
  match n {
    Zero ↦ FrameValue (Nil Octet) input;
    Suc m ↦
      match input {
        Nil ↦ FrameIncomplete;
        Cons o r ↦ cons_payload o (take_payload m r)
      }
  }

fn cons_payload (o : Octet) (r : FrameResult) : FrameResult =
  match r {
    FrameValue p rest ↦ FrameValue (Cons Octet o p) rest;
    FrameIncomplete ↦ FrameIncomplete;
    FrameMalformed ↦ FrameMalformed
  }

theorem take_payload_length
      (payload : List Octet) (rest : List Octet)
    : Equal FrameResult
        (take_payload (length Octet payload) (list_append Octet payload rest))
        (FrameValue payload rest) =
  match payload {
    Nil ↦ Refl;
    Cons o t ↦
      cong
        FrameResult
        FrameResult
        (take_payload (length Octet t) (list_append Octet t rest))
        (FrameValue t rest)
        (cons_payload o)
        (take_payload_length t rest)
  }

fn payload_split (mid : List Octet) (r : FrameResult) : Prop =
  match r {
    FrameValue p rest ↦ Equal (List Octet) mid (list_append Octet p rest);
    FrameIncomplete ↦ Top;
    FrameMalformed ↦ Top
  }

fn payload_length (n : Nat) (r : FrameResult) : Prop =
  match r {
    FrameValue p rest ↦ Equal Nat (length Octet p) n;
    FrameIncomplete ↦ Top;
    FrameMalformed ↦ Top
  }

theorem cons_split
      (o : Octet) (mid : List Octet) (r : FrameResult)
    : payload_split mid r → payload_split (Cons Octet o mid) (cons_payload o r) =
  match r {
    FrameValue p rest ↦
      λsplit.
        cong (List Octet) (List Octet) mid (list_append Octet p rest) (Cons Octet o) split;
    FrameIncomplete ↦ λsplit. Proved;
    FrameMalformed ↦ λsplit. Proved
  }

theorem cons_length
      (o : Octet) (m : Nat) (r : FrameResult)
    : payload_length m r → payload_length (Suc m) (cons_payload o r) =
  match r {
    FrameValue p rest ↦ λlen. cong Nat Nat (length Octet p) m (λk. Suc k) len;
    FrameIncomplete ↦ λlen. Proved;
    FrameMalformed ↦ λlen. Proved
  }

theorem take_split (n : Nat) (mid : List Octet) : payload_split mid (take_payload n mid) =
  match n {
    Zero ↦ Refl;
    Suc m ↦
      match mid {
        Nil ↦ Proved;
        Cons o r ↦ cons_split o r (take_payload m r) (take_split m r)
      }
  }

theorem take_length (n : Nat) (mid : List Octet) : payload_length n (take_payload n mid) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match mid {
        Nil ↦ Proved;
        Cons o r ↦ cons_length o m (take_payload m r) (take_length m r)
      }
  }

theorem value_canonical
      (input : List Octet)
      (payload : List Octet)
      (rest : List Octet)
      (n : Nat)
      (mid : List Octet)
    : Equal (List Octet) input (list_append Octet (encode n) mid)
      → Equal (List Octet) mid (list_append Octet payload rest)
      → Equal Nat (length Octet payload) n
      → Equal (List Octet) input (list_append Octet (frame payload) rest) =
  λspelled.
    λsplit.
      λlen.
        let
          declared = length Octet payload;
          payload_rest = list_append Octet payload rest;
          payload_follows : Equal
            (List Octet)
            (list_append Octet (encode n) mid)
            (list_append Octet (encode n) payload_rest) =
            cong
              (List Octet)
              (List Octet)
              mid
              payload_rest
              (λl. list_append Octet (encode n) l)
              split;
          length_agrees : Equal
            (List Octet)
            (list_append Octet (encode n) payload_rest)
            (list_append Octet (encode declared) payload_rest) =
            cong
              Nat
              (List Octet)
              n
              declared
              (λk. list_append Octet (encode k) payload_rest)
              (sym Nat declared n len);
          regrouped =
            sym
              (List Octet)
              (list_append Octet (list_append Octet (encode declared) payload) rest)
              (list_append Octet (encode declared) payload_rest)
              (list_append::assoc Octet (encode declared) payload rest)
        in
          trans
            (List Octet)
            input
            (list_append Octet (encode n) mid)
            (list_append Octet (frame payload) rest)
            spelled
            (trans
              (List Octet)
              (list_append Octet (encode n) mid)
              (list_append Octet (encode n) payload_rest)
              (list_append Octet (frame payload) rest)
              payload_follows
              (trans
                (List Octet)
                (list_append Octet (encode n) payload_rest)
                (list_append Octet (encode declared) payload_rest)
                (list_append Octet (frame payload) rest)
                length_agrees
                regrouped))

theorem read_canonical
      (input : List Octet) (payload : List Octet) (rest : List Octet) (r : VarintResult)
    : Equal VarintResult (decode input) r
      → Equal FrameResult (route r) (FrameValue payload rest)
      → Equal (List Octet) input (list_append Octet (frame payload) rest) =
  match r {
    VarintValue n mid ↦
      λdecoded.
        λtaken.
          value_canonical
            input
            payload
            rest
            n
            mid
            (encode_decode input n mid decoded)
            (J (λres _. payload_split mid res) (take_split n mid) taken)
            (J (λres _. payload_length n res) (take_length n mid) taken);
    VarintIncomplete ↦ λdecoded. λtaken. absurd taken;
    VarintMalformed ↦ λdecoded. λtaken. absurd taken
  }

fn head_or (fallback : Octet) (l : List Octet) : Octet =
  match l {
    Nil ↦ fallback;
    Cons h t ↦ h
  }

fn tail_of (l : List Octet) : List Octet =
  match l {
    Nil ↦ Nil Octet;
    Cons h t ↦ t
  }

theorem cons_cong
      (p : Octet) (x : Octet) (l : List Octet) (r : List Octet)
    : Equal Octet p x
      → Equal (List Octet) l r
      → Equal (List Octet) (Cons Octet p l) (Cons Octet x r) =
  λhead.
    λtail.
      trans
        (List Octet)
        (Cons Octet p l)
        (Cons Octet x l)
        (Cons Octet x r)
        (cong Octet (List Octet) p x (λy. Cons Octet y l) head)
        (cong (List Octet) (List Octet) l r (Cons Octet x) tail)

theorem cut_cases
      (o : Octet)
      (post : List Octet)
      (ys : List Octet)
      (goal : Prop)
      (xs : List Octet)
      (pre : List Octet)
    : ((c : List Octet) → Equal (List Octet) (list_append Octet pre (Cons Octet o c)) xs → goal)
      → ((c : List Octet)
          → Equal
          (List Octet)
          pre
          (list_append Octet xs c)
          → Equal
          (List Octet)
          (list_append Octet c (Cons Octet o post))
          ys
          → goal)
      → Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (list_append Octet xs ys)
      → goal =
  match xs {
    Nil ↦ λin_length. λin_payload. λsplit. in_payload pre Refl split;
    Cons x xt ↦
      match pre {
        Nil ↦
          λin_length.
            λin_payload.
              λsplit.
                in_length
                  xt
                  (cong
                    Octet
                    (List Octet)
                    o
                    x
                    (λy. Cons Octet y xt)
                    (cong
                      (List Octet)
                      Octet
                      (Cons Octet o post)
                      (Cons Octet x (list_append Octet xt ys))
                      (head_or o)
                      split));
        Cons p pt ↦
          λin_length.
            λin_payload.
              λsplit.
                let
                  heads_agree =
                    cong
                      (List Octet)
                      Octet
                      (Cons Octet p (list_append Octet pt (Cons Octet o post)))
                      (Cons Octet x (list_append Octet xt ys))
                      (head_or p)
                      split;
                  tails_agree =
                    cong
                      (List Octet)
                      (List Octet)
                      (Cons Octet p (list_append Octet pt (Cons Octet o post)))
                      (Cons Octet x (list_append Octet xt ys))
                      tail_of
                      split
                in
                  cut_cases
                    o
                    post
                    ys
                    goal
                    xt
                    pt
                    (λc.
                      λshorter.
                        in_length
                          c
                          (cons_cong
                            p
                            x
                            (list_append Octet pt (Cons Octet o c))
                            xt
                            heads_agree
                            shorter))
                    (λc.
                      λat_length.
                        λin_tail.
                          in_payload
                            c
                            (cons_cong p x pt (list_append Octet xt c) heads_agree at_length)
                            in_tail)
                    tails_agree
      }
  }

theorem take_short
      (c : List Octet) (o : Octet) (post : List Octet)
    : Equal FrameResult
        (take_payload (length Octet (list_append Octet c (Cons Octet o post))) c)
        FrameIncomplete =
  match c {
    Nil ↦ Proved;
    Cons x t ↦
      cong
        FrameResult
        FrameResult
        (take_payload (length Octet (list_append Octet t (Cons Octet o post))) t)
        FrameIncomplete
        (cons_payload x)
        (take_short t o post)
  }

theorem length_cut
      (payload : List Octet) (pre : List Octet) (o : Octet) (c : List Octet)
    : Equal
        (List Octet)
        (list_append Octet pre (Cons Octet o c))
        (encode (length Octet payload))
      → Equal FrameResult (unframe pre) FrameIncomplete =
  λin_length.
    cong
      VarintResult
      FrameResult
      (decode pre)
      VarintIncomplete
      route
      (incomplete_prefix (length Octet payload) pre o c in_length)

theorem payload_cut
      (payload : List Octet) (pre : List Octet) (c : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet) pre (list_append Octet (encode (length Octet payload)) c)
      → Equal (List Octet) (list_append Octet c (Cons Octet o post)) payload
      → Equal FrameResult (unframe pre) FrameIncomplete =
  λat_length.
    λin_payload.
      let
        declared = length Octet payload;
        length_read =
          cong
            VarintResult
            FrameResult
            (decode (list_append Octet (encode declared) c))
            (VarintValue declared c)
            route
            (decode_encode declared c);
        payload_short : Equal FrameResult (take_payload declared c) FrameIncomplete =
          J
            (λl _. Equal FrameResult (take_payload (length Octet l) c) FrameIncomplete)
            (take_short c o post)
            in_payload
      in
        J
          (λl _. Equal FrameResult (unframe l) FrameIncomplete)
          (trans
            FrameResult
            (unframe (list_append Octet (encode declared) c))
            (take_payload declared c)
            FrameIncomplete
            length_read
            payload_short)
          (sym (List Octet) pre (list_append Octet (encode declared) c) at_length)
```

## 3. Using it

A log reader decodes the record just written and finds the next record's
octets untouched behind it. For any payload and remainder, `unframe_frame`
gives both back:

```ken example
import Protocol.Encoding.Frame (FrameResult, FrameValue, frame, unframe, unframe_frame)

import Protocol.Encoding.Varint (Octet)

import Data.Collections.Derived (list_append)

theorem read_record_keeps_next
      (entry : List Octet) (following : List Octet)
    : Equal FrameResult
        (unframe (list_append Octet (frame entry) following))
        (FrameValue entry following) =
  unframe_frame entry following
```

When a read succeeds, `frame_canonical` rebuilds the consumed input from
the returned payload and remainder. When only a strict prefix of a frame
has arrived, `frame_incomplete_prefix` says the reader reports
`FrameIncomplete` and should wait for more input.

A log reader that may meet a damaged file calls `unframe_within` with its
largest acceptable record. `unframe_within_agrees` says an admitted
length reads exactly as `unframe` reads it, including a torn payload as
`FrameIncomplete`, and `unframe_within_refuses` says a larger declaration
is reported as `FrameOverCap` instead of a request for more octets.

## 4. Laws & proofs

`unframe_frame` reassociates the input with `list_append::assoc` so the
encoded length stands alone at the front, reads it back with Varint's
`decode_encode`, and finishes with `take_payload_length`: taking
`length Octet payload` octets from the payload followed by any remainder
returns that payload and remainder, by induction on the payload.

`frame_canonical` first generalizes the decoded length: `read_canonical`
takes any `r` with `decode input = r` and is applied to `decode input` with
`Refl`, so no proof matches on the computed decode. In the value case
`VarintValue n mid`, two private predicates on `FrameResult` record what a
successful take means. `payload_split` says the taken payload followed by
the remainder is `mid`, and `payload_length` says the payload has length
`n`. `take_split` and `take_length` prove them for every take by induction
on `n` and `mid`, and `J` over the read equation carries them to the
reported payload and remainder. Varint's `encode_decode` gives
`input = encode n ++ mid`, and `value_canonical` rewrites `mid`, replaces
`n` by the payload's length, and regroups with `list_append::assoc`. The
incomplete and malformed arms are absurd, because a take that never
started cannot equal a `FrameValue`.

`frame_incomplete_prefix` splits the cut. `cut_cases` inducts on the
encoded length: when `pre ++ (o :: post)` equals the length followed by the
payload, either the cut falls inside the length, so `pre ++ (o :: c)` is the
length for some `c`, or `pre` is the length followed by some `c` with
`c ++ (o :: post)` equal to the payload. The private `head_or`, `tail_of`
and `cons_cong` relate the heads and tails of two equal lists. In the first
case, `length_cut` applies Varint's `incomplete_prefix`. In the second,
`payload_cut` reads the length with `decode_encode`, and `take_short`
shows by induction on `c` that taking more octets than `c` holds is
incomplete. An empty payload has no cut at the end of its length, because
the nonempty suffix must then lie inside the payload.

`unframe_within` is `route_within` after Varint's `decode_within`, so both
capped laws are one step of congruence. `unframe_within_refuses` applies
`route_within` to `decode_within_refuses`. `unframe_within_agrees` applies
it to `decode_within_agrees`, which reduces to `FrameWithin (route
(VarintValue n mid))`, and rewrites `VarintValue n mid` back to
`decode input` with the reversed premise, which is `FrameWithin (unframe
input)` by definition.

## 5. Design notes

`FrameResult` is a new type rather than `VarintResult`, because a varint
value carries a number and a frame carries a payload. It keeps Varint's
three outcomes. A short payload is incomplete, not malformed: the octets
may still arrive, and the record log treats its torn tail exactly that
way. Any octets are a valid payload, so the length is the only place a
frame can be malformed.

The laws are about values, not resource use. Varint's `decode` builds its
result as a structural `Nat`, so a damaged length can declare a very large
number before any payload octet is examined, and `unframe` is not a
bounded reader for untrusted or damaged input. `unframe_within` is: it
refuses a declaration over the cap before converting it or splitting a
payload, and an admitted split visits at most the admitted length's
octets. That is an algorithmic argument from Varint's capped reader, not
a checked complexity, time or stack guarantee, and the cap does not bound
the scan for the length prefix or any upstream I/O.

`FrameBounded` wraps `FrameResult` rather than adding a constructor, for
the reason Varint gives: an over-cap declaration is well formed, the
reader must tell it from damage and from a torn record, and the existing
type and laws do not change.

The laws hold over `List Octet` only. A client reading host `Bytes` relies
on Varint's `from_host`, an unproved adapter from `UInt8` to `Octet`, and
the reverse adapter `to_host` is likewise unproved client glue. Frame adds
no bridge, trusted fact or proof about host bytes.

## 6. References

- **Ken specification** —
  [Protocol encoding: length-prefixed frames](../../../../spec/50-stdlib/73-protocol-encoding.md)
  — §2: the reader's outcome mapping, the three Completion laws and the
  host-byte boundary; §§2.4–2.5 capped unframing and its two laws.
- **Length codec** —
  [Unsigned varints](Varint.ken.md)
  — `Octet`, `encode`, `decode`, `decode_within` and the five laws the
  frame proofs use.
- **Collections providers** —
  [Derived collections](../../Data/Collections/Derived.ken.md) and
  [Lists](../../Data/Collections/List.ken.md)
  — `list_append` with `list_append::assoc`, and `length`.
- **Transport provider** —
  [Transport](../../Core/Logic/Transport.ken.md)
  — `cong`, `sym` and `trans` over equality.
- **Order provider** —
  [Lawful classes](../../Core/Classes/LawfulClasses.ken.md)
  — `leq_nat`, in the capped laws' premises.

## 7. Trust & derivation

1. **Public API.** `FrameResult` with `FrameValue`, `FrameIncomplete` and
   `FrameMalformed`, `FrameBounded` with `FrameWithin` and `FrameOverCap`,
   the three operations `frame`, `unframe` and `unframe_within`, and five
   checked laws: `unframe_frame`, `frame_canonical`,
   `frame_incomplete_prefix`, `unframe_within_agrees` and
   `unframe_within_refuses`.
2. **Derivation.** `List`, `Nat` and Varint's `Octet` are existing
   carriers. The reader is structural recursion on the declared length and
   the input, and the capped reader is Varint's; the proofs use Varint's
   five laws, `list_append::assoc`, `cong`, `sym`, `trans`, `J` and
   `absurd` only.
3. **Trusted-base delta.** Zero: all five laws have checked proof bodies,
   and the package adds no `Axiom`, postulate, primitive or foreign
   operation. Inherited trust from the prelude and the providers stays
   distinct from local trust.
4. **Validation.** The
   [frame seed](../../../../conformance/stdlib/protocol-encoding/seed-frame.md)
   states the three read-back vectors, the incomplete and malformed
   boundaries and their refused twins. The `cat_protocol_encoding_frame`
   package test compares exact trusted identity sets across the package
   load and its client, checks the three laws' owned Transparent bodies
   and open applications, the seed's closed rows, and each refused twin on
   its own fresh accepted prefix. For the
   [capped seed](../../../../conformance/stdlib/protocol-encoding/seed-bounded-decode.md)
   it checks the two capped laws' owned bodies and open applications, the
   128-octet frame at caps 127, 128 and 129, over-cap precedence over a
   missing payload, the zero-length payload and the incomplete or
   malformed passthrough as kernel rows, with their refused twins. The
   package test is not official conformance-runner execution or CI.
