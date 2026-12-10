# Pure connection framing

Frame bytes in order and retain an unfinished suffix for the next read.

## Contents

- [Motivation](#1-motivation)
- [Definition](#2-definition)
- [Using it](#3-using-it)
- [Laws & proofs](#4-laws--proofs)
- [Design notes](#5-design-notes)
- [References](#6-references)
- [Trust & derivation](#7-trust--derivation)

## 1. Motivation

Frame bytes in order and retain an unfinished suffix for the next read.

## 2. Definition

```ken
import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add)

import Core.Classes.LawfulClasses (IsTrue, leq_nat)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_value)

import Data.Numeric.FixedWidth (intToUInt8)

import Data.Numeric.Nat.Order (leq_nat_weaken_right)

import Protocol.Http1.Message
  (Request,
    MkRequest,
    Field,
    Refusal,
    ReadOutcome,
    ReadRequest,
    ReadIncomplete,
    ReadRefused,
    Allowance,
    MkAllowance,
    read_request,
    render_request,
    render_head,
    request_ok,
    read_render_request,
    read_render_incomplete_prefix)

pub const Wire : Type = List Octet

-- One framing decision on a peer's buffered octets.

pub data Frame (q : Type) (r : Type) : Type where {
  Framed : (item : q) → (rest : List Octet) → Frame q r;
  Partial : Frame q r;
  Refused : (reason : r) → Frame q r
}

-- How a drain of the buffer ends: keep octets for the next read, or close.

pub data Ending (r : Type) : Type where {
  Hold : (kept : List Octet) → Ending r;
  Close : (reason : Option r) → Ending r
}

pub data Drained (q : Type) (r : Type) : Type where {
  MkDrained : (items : List q) → (ending : Ending r) → Drained q r
}

export Framed, Partial, Refused

export Hold, Close

export MkDrained

-- The connection step: frame the buffered octets followed by the new read.

pub fn step
      (q : Type)
      (r : Type)
      (reader : List Octet → Frame q r)
      (buffered : List Octet)
      (read : List Octet)
    : Drained q r =
  let input =
    list_append Octet buffered read
  in
    drain q r reader (Suc (length Octet input)) input

-- Continue a drain with the next read, as the shell does between reads.

pub fn resume
      (q : Type)
      (r : Type)
      (reader : List Octet → Frame q r)
      (fuel : Nat)
      (first : Drained q r)
      (next : List Octet)
    : Drained q r =
  match first {
    MkDrained items ending ↦
      match ending {
        Hold kept ↦ prepend q r items (drain q r reader fuel (list_append Octet kept next));
        Close reason ↦ MkDrained q r items (Close r reason)
      }
  }

pub fn drain
      (q : Type) (r : Type) (reader : List Octet → Frame q r) (fuel : Nat) (input : List Octet)
    : Drained q r =
  match fuel {
    Zero ↦ MkDrained q r (Nil q) (Close r (None r));
    Suc more ↦ drain_on q r reader more input (reader input)
  }

-- After a framed item, an empty remainder holds nothing without asking the reader.
fn drain_after
      (q : Type) (r : Type) (reader : List Octet → Frame q r) (more : Nat) (rest : List Octet)
    : Drained q r =
  match rest {
    Nil ↦ MkDrained q r (Nil q) (Hold r (Nil Octet));
    Cons first later ↦ drain q r reader more rest
  }

fn drain_on
      (q : Type)
      (r : Type)
      (reader : List Octet → Frame q r)
      (more : Nat)
      (input : List Octet)
      (decision : Frame q r)
    : Drained q r =
  match decision {
    Framed item rest ↦ prepend q r (Cons q item (Nil q)) (drain_after q r reader more rest);
    Partial ↦ MkDrained q r (Nil q) (Hold r input);
    Refused reason ↦ MkDrained q r (Nil q) (Close r (Some r reason))
  }

fn prepend (q : Type) (r : Type) (front : List q) (d : Drained q r) : Drained q r =
  match d {
    MkDrained items ending ↦ MkDrained q r (list_append q front items) ending
  }

pub fn http1_reader (allowance : Allowance) (input : List Octet) : Frame Request Refusal =
  http1_decision (read_request allowance input)

fn http1_decision (outcome : ReadOutcome) : Frame Request Refusal =
  match outcome {
    ReadRequest request rest ↦ Framed Request Refusal request rest;
    ReadIncomplete ↦ Partial Request Refusal;
    ReadRefused reason ↦ Refused Request Refusal reason
  }

pub fn answer_all
      (s : Type) (q : Type) (answer : s → q → Pair s (List Octet)) (state : s) (items : List q)
    : Pair s (List (List Octet)) =
  match items {
    Nil ↦ mk_pair s (List (List Octet)) state (Nil (List Octet));
    Cons item later ↦
      let
        first = answer state item;
        rest = answer_all s q answer (pair_fst s (List Octet) first) later
      in
        mk_pair
          s
          (List (List Octet))
          (pair_fst s (List (List Octet)) rest)
          (Cons
            (List Octet)
            (pair_snd s (List Octet) first)
            (pair_snd s (List (List Octet)) rest))
  }

pub fn framed_stable (q : Type) (r : Type) (reader : List Octet → Frame q r) : Prop =
  (input : List Octet)
    → (more : List Octet)
    → (item : q)
    → (rest : List Octet)
    → Equal
    (Frame q r)
    (reader input)
    (Framed q r item rest)
    → Equal
    (Frame q r)
    (reader (list_append Octet input more))
    (Framed q r item (list_append Octet rest more))

pub fn refused_stable (q : Type) (r : Type) (reader : List Octet → Frame q r) : Prop =
  (input : List Octet)
    → (more : List Octet)
    → (reason : r)
    → Equal
    (Frame q r)
    (reader input)
    (Refused q r reason)
    → Equal
    (Frame q r)
    (reader (list_append Octet input more))
    (Refused q r reason)

pub fn progress (q : Type) (r : Type) (reader : List Octet → Frame q r) : Prop =
  (input : List Octet)
    → (item : q)
    → (rest : List Octet)
    → Equal
    (Frame q r)
    (reader input)
    (Framed q r item rest)
    → Equal Bool
    (leq_nat (Suc (length Octet rest)) (length Octet input))
    True

pub fn from_host (bytes : List UInt8) : Wire =
  match bytes {
    Nil ↦ Nil Octet;
    Cons byte rest ↦ Cons Octet (octet_of_code (uint8_to_int byte)) (from_host rest)
  }

pub fn to_host (wire : Wire) : Option (List UInt8) =
  match wire {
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

-- Visible ASCII text (codes 32..126) as wire octets. Each character is
-- compared against the visible codes and counted up from space, so the
-- result reduces in the kernel without Int arithmetic.

pub fn visible_text (text : String) (ok : IsTrue (visible text)) : Wire =
  visible_chars (string_to_list_char text)

pub fn visible (text : String) : Bool = visible_chars_ok (string_to_list_char text)

fn visible_chars (cs : List Char) : Wire =
  match cs {
    Nil ↦ Nil Octet;
    Cons c rest ↦
      Cons Octet (visible_scan c visible_after_space space_octet) (visible_chars rest)
  }

fn visible_chars_ok (cs : List Char) : Bool =
  match cs {
    Nil ↦ True;
    Cons c rest ↦
      match leq_int (32 : Int) c {
        False ↦ False;
        True ↦
          match leq_int c (126 : Int) {
            False ↦ False;
            True ↦ visible_chars_ok rest
          }
      }
  }

fn visible_scan (c : Char) (thresholds : List Char) (here : Octet) : Octet =
  match thresholds {
    Nil ↦ here;
    Cons t rest ↦
      match leq_int t c {
        True ↦ visible_scan c rest (octet_succ here);
        False ↦ here
      }
  }

const visible_after_space : List Char =
  string_to_list_char
    "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"

const space_octet : Octet = MkOctet False False False False False True False False

fn octet_succ (o : Octet) : Octet =
  match o {
    MkOctet b0 b1 b2 b3 b4 b5 b6 b7 ↦
      match b0 {
        False ↦ MkOctet True b1 b2 b3 b4 b5 b6 b7;
        True ↦
          match b1 {
            False ↦ MkOctet False True b2 b3 b4 b5 b6 b7;
            True ↦
              match b2 {
                False ↦ MkOctet False False True b3 b4 b5 b6 b7;
                True ↦
                  match b3 {
                    False ↦ MkOctet False False False True b4 b5 b6 b7;
                    True ↦
                      match b4 {
                        False ↦ MkOctet False False False False True b5 b6 b7;
                        True ↦
                          match b5 {
                            False ↦ MkOctet False False False False False True b6 b7;
                            True ↦
                              match b6 {
                                False ↦ MkOctet False False False False False False True b7;
                                True ↦
                                  match b7 {
                                    False ↦
                                      MkOctet False False False False False False False True;
                                    True ↦
                                      MkOctet False False False False False False False False
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

pub theorem pipelining
      (q : Type)
      (r : Type)
      (rd : Wire → Frame q r)
      (fs : framed_stable q r rd)
      (rs : refused_stable q r rd)
      (p : progress q r rd)
      (xs : Wire)
      (ys : Wire)
      (items : List q)
      (more : List q)
      (ending : Ending r)
    : Equal
        (Drained q r)
        (step q r rd (Nil Octet) xs)
        (MkDrained q r items (Hold r (Nil Octet)))
      → Equal (Drained q r) (step q r rd (Nil Octet) ys) (MkDrained q r more ending)
      → Equal
        (Drained q r)
        (step q r rd (Nil Octet) (list_append Octet xs ys))
        (MkDrained q r (list_append q items more) ending) =
  λfirst.
    λsecond.
      let
        joined = list_append Octet xs ys;
        fuel = Suc (length Octet joined);
        lhs = step q r rd (Nil Octet) joined;
        batch = step q r rd (Nil Octet) xs;
        held = MkDrained q r items (Hold r (Nil Octet));
        extend : Drained q r → Drained q r = λd. resume q r rd fuel d ys;
        all = MkDrained q r (list_append q items more) ending;
        later = step q r rd (Nil Octet) ys;
        more_fuel = drain q r rd fuel ys;
        same = drain_fuel_adequate q r rd p fuel ys (appended_right_bound ys xs)
      in
        trans
          (Drained q r)
          lhs
          (extend batch)
          all
          (sym (Drained q r) (extend batch) lhs (chunking q r rd fs rs p xs ys))
          (trans
            (Drained q r)
            (extend batch)
            (extend held)
            all
            (cong (Drained q r) (Drained q r) batch held extend first)
            (cong
              (Drained q r)
              (Drained q r)
              more_fuel
              (MkDrained q r more ending)
              (prepend q r items)
              (trans (Drained q r) more_fuel later (MkDrained q r more ending) same second)))

pub theorem chunking
      (q : Type)
      (r : Type)
      (rd : Wire → Frame q r)
      (fs : framed_stable q r rd)
      (rs : refused_stable q r rd)
      (p : progress q r rd)
      (xs : Wire)
      (ys : Wire)
    : Equal
        (Drained q r)
        (resume
          q
          r
          rd
          (Suc (length Octet (list_append Octet xs ys)))
          (step q r rd (Nil Octet) xs)
          ys)
        (step q r rd (Nil Octet) (list_append Octet xs ys)) =
  let
    f = Suc (length Octet xs);
    g = Suc (length Octet (list_append Octet xs ys));
    ample = (proof refl for leq_nat) g
  in
    chunk_fueled q r rd fs rs p f g g xs ys ((proof refl for leq_nat) f) ample ample

pub theorem refusal_closes
      (q : Type)
      (r : Type)
      (rd : Wire → Frame q r)
      (fs : framed_stable q r rd)
      (rs : refused_stable q r rd)
      (p : progress q r rd)
      (xs : Wire)
      (ys : Wire)
      (items : List q)
      (reason : r)
    : Equal
        (Drained q r)
        (step q r rd (Nil Octet) xs)
        (MkDrained q r items (Close r (Some r reason)))
      → Equal
        (Drained q r)
        (step q r rd (Nil Octet) (list_append Octet xs ys))
        (MkDrained q r items (Close r (Some r reason))) =
  λfirst.
    let
      joined = list_append Octet xs ys;
      extend : Drained q r → Drained q r = λd. resume q r rd (Suc (length Octet joined)) d ys;
      batch = step q r rd (Nil Octet) xs;
      closed = MkDrained q r items (Close r (Some r reason));
      lhs = step q r rd (Nil Octet) joined
    in
      trans
        (Drained q r)
        lhs
        (extend batch)
        closed
        (sym (Drained q r) (extend batch) lhs (chunking q r rd fs rs p xs ys))
        (cong (Drained q r) (Drained q r) batch closed extend first)

pub theorem replies_append
      (s : Type)
      (q : Type)
      (answer : s → q → Pair s Wire)
      (state : s)
      (xs : List q)
      (ys : List q)
    : Equal
        (Pair s (List Wire))
        (answer_all s q answer state (list_append q xs ys))
        (mk_pair
          s
          (List Wire)
          (pair_fst
            s
            (List Wire)
            (answer_all
              s
              q
              answer
              (pair_fst s (List Wire) (answer_all s q answer state xs))
              ys))
          (list_append
            Wire
            (pair_snd s (List Wire) (answer_all s q answer state xs))
            (pair_snd
              s
              (List Wire)
              (answer_all
                s
                q
                answer
                (pair_fst s (List Wire) (answer_all s q answer state xs))
                ys)))) =
  match xs {
    Nil ↦ continue_after_empty s (answer_all s q answer state ys);
    Cons item tail ↦
      let
        answered = answer state item;
        updated = pair_fst s Wire answered;
        reply = pair_snd s Wire answered;
        left = answer_all s q answer updated (list_append q tail ys);
        first = answer_all s q answer updated tail;
        right = continue_answers s q answer first ys;
        add_reply = prefix_reply s reply
      in
        trans
          (Pair s (List Wire))
          (add_reply left)
          (add_reply right)
          (continue_answers s q answer (add_reply first) ys)
          (cong
            (Pair s (List Wire))
            (Pair s (List Wire))
            left
            right
            add_reply
            (replies_append s q answer updated tail ys))
          (append_after_reply s q answer reply first ys)
  }

-- Law 1 instance: two pipelined requests, read in two pieces split strictly
-- inside the second request, frame exactly as the same octets read whole.

pub theorem split_two_pipelined
      (f : Nat)
      (h : Nat)
      (bb : Nat)
      (s1 : Nat)
      (s2 : Nat)
      (m1 : List Octet)
      (t1 : List Octet)
      (fs1 : List Field)
      (body1 : List Octet)
      (m2 : List Octet)
      (t2 : List Octet)
      (fs2 : List Field)
      (body2 : List Octet)
      (p : Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (ok1 : request_ok (MkRequest m1 t1 fs1 body1))
      (fits1 : Equal Bool (leq_nat (length Octet body1) bb) True)
      (eh1 : Equal Nat h (add s1 (length Octet (render_head (MkRequest m1 t1 fs1 body1)))))
      (ok2 : request_ok (MkRequest m2 t2 fs2 body2))
      (fits2 : Equal Bool (leq_nat (length Octet body2) bb) True)
      (eh2 : Equal Nat h (add s2 (length Octet (render_head (MkRequest m2 t2 fs2 body2)))))
      (split : Equal
        (List Octet)
        (list_append Octet (Cons Octet p pre) (Cons Octet o post))
        (render_request (MkRequest m2 t2 fs2 body2)))
    : Equal
        (Drained Request Refusal)
        (resume
          Request
          Refusal
          (http1_reader (MkAllowance h bb))
          (Suc (Suc (Suc f)))
          (drain
            Request
            Refusal
            (http1_reader (MkAllowance h bb))
            (Suc (Suc (Suc f)))
            (list_append Octet (render_request (MkRequest m1 t1 fs1 body1)) (Cons Octet p pre)))
          (Cons Octet o post))
        (drain
          Request
          Refusal
          (http1_reader (MkAllowance h bb))
          (Suc (Suc (Suc f)))
          (list_append
            Octet
            (list_append Octet (render_request (MkRequest m1 t1 fs1 body1)) (Cons Octet p pre))
            (Cons Octet o post))) =
  let
    rd = http1_reader (MkAllowance h bb);
    r1 = MkRequest m1 t1 fs1 body1;
    r2 = MkRequest m2 t2 fs2 body2;
    w1 = render_request r1;
    first_read = Cons Octet p pre;
    second_read = Cons Octet o post;
    tail_y = Cons Octet p (list_append Octet pre second_read);
    one1 = Cons Request r1 (Nil Request);
    both =
      MkDrained
        Request
        Refusal
        (Cons Request r1 (Cons Request r2 (Nil Request)))
        (Hold Refusal (Nil Octet));
    held = MkDrained Request Refusal one1 (Hold Refusal first_read);
    f1 = Suc f;
    f2 = Suc f1;
    f3 = Suc f2;
    tail_in : Equal (List Octet) tail_y (list_append Octet (render_request r2) (Nil Octet)) =
      trans
        (List Octet)
        tail_y
        (render_request r2)
        (list_append Octet (render_request r2) (Nil Octet))
        split
        (sym
          (List Octet)
          (list_append Octet (render_request r2) (Nil Octet))
          (render_request r2)
          (append_nil_octets (render_request r2)));
    tail_rd : Equal
      (Frame Request Refusal)
      (rd tail_y)
      (Framed Request Refusal r2 (Nil Octet)) =
      trans
        (Frame Request Refusal)
        (rd tail_y)
        (rd (list_append Octet (render_request r2) (Nil Octet)))
        (Framed Request Refusal r2 (Nil Octet))
        (cong
          (List Octet)
          (Frame Request Refusal)
          tail_y
          (list_append Octet (render_request r2) (Nil Octet))
          rd
          tail_in)
        (http1_complete h bb s2 m2 t2 fs2 body2 (Nil Octet) ok2 fits2 eh2);
    tail2 : (g : Nat)
      → Equal
      (Drained Request Refusal)
      (drain Request Refusal rd (Suc g) tail_y)
      (MkDrained Request Refusal (Cons Request r2 (Nil Request)) (Hold Refusal (Nil Octet))) =
      λg. drain_framed Request Refusal rd g tail_y r2 (Nil Octet) tail_rd;
    first_eq : Equal
      (Drained Request Refusal)
      (drain Request Refusal rd f3 (list_append Octet w1 first_read))
      held =
      trans
        (Drained Request Refusal)
        (drain Request Refusal rd f3 (list_append Octet w1 first_read))
        (prepend Request Refusal one1 (drain Request Refusal rd f2 first_read))
        held
        (drain_framed
          Request
          Refusal
          rd
          f2
          (list_append Octet w1 first_read)
          r1
          first_read
          (http1_complete h bb s1 m1 t1 fs1 body1 first_read ok1 fits1 eh1))
        (cong
          (Drained Request Refusal)
          (Drained Request Refusal)
          (drain Request Refusal rd f2 first_read)
          (MkDrained Request Refusal (Nil Request) (Hold Refusal first_read))
          (prepend Request Refusal one1)
          (drain_partial
            Request
            Refusal
            rd
            f1
            first_read
            (http1_prefix h bb s2 m2 t2 fs2 body2 first_read o post ok2 fits2 eh2 split)));
    left_eq : Equal
      (Drained Request Refusal)
      (resume
        Request
        Refusal
        rd
        f3
        (drain Request Refusal rd f3 (list_append Octet w1 first_read))
        second_read)
      both =
      trans
        (Drained Request Refusal)
        (resume
          Request
          Refusal
          rd
          f3
          (drain Request Refusal rd f3 (list_append Octet w1 first_read))
          second_read)
        (prepend Request Refusal one1 (drain Request Refusal rd f3 tail_y))
        both
        (cong
          (Drained Request Refusal)
          (Drained Request Refusal)
          (drain Request Refusal rd f3 (list_append Octet w1 first_read))
          held
          (λd. resume Request Refusal rd f3 d second_read)
          first_eq)
        (cong
          (Drained Request Refusal)
          (Drained Request Refusal)
          (drain Request Refusal rd f3 tail_y)
          (MkDrained Request Refusal (Cons Request r2 (Nil Request)) (Hold Refusal (Nil Octet)))
          (prepend Request Refusal one1)
          (tail2 f2));
    right_eq : Equal
      (Drained Request Refusal)
      (drain
        Request
        Refusal
        rd
        f3
        (list_append Octet (list_append Octet w1 first_read) second_read))
      both =
      trans
        (Drained Request Refusal)
        (drain
          Request
          Refusal
          rd
          f3
          (list_append Octet (list_append Octet w1 first_read) second_read))
        (drain Request Refusal rd f3 (list_append Octet w1 tail_y))
        both
        (cong
          (List Octet)
          (Drained Request Refusal)
          (list_append Octet (list_append Octet w1 first_read) second_read)
          (list_append Octet w1 tail_y)
          (drain Request Refusal rd f3)
          (append_assoc_octets w1 first_read second_read))
        (trans
          (Drained Request Refusal)
          (drain Request Refusal rd f3 (list_append Octet w1 tail_y))
          (prepend Request Refusal one1 (drain Request Refusal rd f2 tail_y))
          both
          (drain_framed
            Request
            Refusal
            rd
            f2
            (list_append Octet w1 tail_y)
            r1
            tail_y
            (http1_complete h bb s1 m1 t1 fs1 body1 tail_y ok1 fits1 eh1))
          (cong
            (Drained Request Refusal)
            (Drained Request Refusal)
            (drain Request Refusal rd f2 tail_y)
            (MkDrained
              Request
              Refusal
              (Cons Request r2 (Nil Request))
              (Hold Refusal (Nil Octet)))
            (prepend Request Refusal one1)
            (tail2 f1)))
  in
    trans
      (Drained Request Refusal)
      (resume
        Request
        Refusal
        rd
        f3
        (drain Request Refusal rd f3 (list_append Octet w1 first_read))
        second_read)
      both
      (drain
        Request
        Refusal
        rd
        f3
        (list_append Octet (list_append Octet w1 first_read) second_read))
      left_eq
      (sym
        (Drained Request Refusal)
        (drain
          Request
          Refusal
          rd
          f3
          (list_append Octet (list_append Octet w1 first_read) second_read))
        both
        right_eq)

pub theorem incomplete_holds
      (q : Type)
      (r : Type)
      (reader : List Octet → Frame q r)
      (input : List Octet)
      (e : Equal (Frame q r) (reader input) (Partial q r))
    : Equal
        (Drained q r)
        (step q r reader (Nil Octet) input)
        (MkDrained q r (Nil q) (Hold r input)) =
  drain_partial q r reader (length Octet input) input e

pub theorem drain_fuel_adequate
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (p : progress q r reader)
      (f : Nat)
      (input : Wire)
    : Equal Bool (leq_nat (Suc (length Octet input)) f) True
      → Equal
        (Drained q r)
        (drain q r reader f input)
        (drain q r reader (Suc (length Octet input)) input) =
  λenough.
    fuel_agrees
      q
      r
      reader
      p
      f
      (Suc (length Octet input))
      input
      enough
      ((proof refl for leq_nat) (Suc (length Octet input)))

theorem appended_right_bound
      (ys : Wire) (xs : Wire)
    : Equal Bool (leq_nat (length Octet ys) (length Octet (list_append Octet xs ys))) True =
  match xs {
    Nil ↦ (proof refl for leq_nat) (length Octet ys);
    Cons o rest ↦
      leq_nat_weaken_right
        (length Octet ys)
        (length Octet (list_append Octet rest ys))
        (appended_right_bound ys rest)
  }

-- Compare independently fueled batches. All three supplies are bounded:
-- one for the first chunk, one for the combined bytes, one for resume.
theorem chunk_fueled
      (q : Type)
      (r : Type)
      (rd : Wire → Frame q r)
      (fs : framed_stable q r rd)
      (rs : refused_stable q r rd)
      (p : progress q r rd)
      (f : Nat)
    : (g : Nat)
      → (h : Nat)
      → (xs : Wire)
      → (ys : Wire)
      → Equal Bool (leq_nat (Suc (length Octet xs)) f) True
      → Equal Bool (leq_nat (Suc (length Octet (list_append Octet xs ys))) g) True
      → Equal Bool (leq_nat (Suc (length Octet (list_append Octet xs ys))) h) True
      → Equal
        (Drained q r)
        (resume q r rd h (drain q r rd f xs) ys)
        (drain q r rd g (list_append Octet xs ys)) =
  match f {
    Zero ↦ λg. λh. λxs. λys. λbf. λbg. λbh. absurd bf;
    Suc earlier ↦
      λg.
        match g {
          Zero ↦ λh. λxs. λys. λbf. λbg. λbh. absurd bg;
          Suc other ↦
            λh.
              λxs.
                λys.
                  λbf.
                    λbg.
                      λbh.
                        let
                          joined = list_append Octet xs ys;
                          left = drain_on q r rd earlier xs;
                          right = drain_on q r rd other joined;
                          decide : (d : Frame q r)
                            → Equal
                            (Frame q r)
                            (rd xs)
                            d → Equal
                            (Drained q r)
                            (resume q r rd h (left d) ys)
                            (right (rd joined)) =
                            λd.
                              match d {
                                Partial ↦
                                  λe.
                                    J
                                      (λbatch _.
                                        Equal
                                          (Drained q r)
                                          (prepend q r (Nil q) batch)
                                          (right (rd joined)))
                                      (prepend_nil_drained q r (right (rd joined)))
                                      (sym
                                        (Drained q r)
                                        (drain q r rd h joined)
                                        (right (rd joined))
                                        (fuel_agrees q r rd p h (Suc other) joined bh bg));
                                Refused why ↦
                                  λe.
                                    sym
                                      (Drained q r)
                                      (right (rd joined))
                                      (right (Refused q r why))
                                      (cong
                                        (Frame q r)
                                        (Drained q r)
                                        (rd joined)
                                        (Refused q r why)
                                        right
                                        (rs xs ys why e));
                                Framed item rest ↦
                                  λe.
                                    let
                                      extended = list_append Octet rest ys;
                                      fe = fs xs ys item rest e;
                                      cons_item = prepend q r (Cons q item (Nil q));
                                      after : (tail : Wire)
                                        → Equal
                                        (Frame q r)
                                        (rd xs)
                                        (Framed q r item tail)
                                        → Equal
                                        (Frame q r)
                                        (rd joined)
                                        (Framed q r item (list_append Octet tail ys))
                                        → Equal
                                        (Drained q r)
                                        (resume q r rd h (drain_after q r rd earlier tail) ys)
                                        (drain_after q r rd other (list_append Octet tail ys)) =
                                        λtail.
                                          match tail {
                                            Nil ↦
                                              λfirst.
                                                λwhole.
                                                  let bg2 =
                                                    (proof trans for leq_nat)
                                                      (Suc (length Octet ys))
                                                      (length Octet joined)
                                                      other
                                                      (p joined item ys whole)
                                                      bg
                                                  in
                                                    trans
                                                      (Drained q r)
                                                      (prepend q r (Nil q) (drain q r rd h ys))
                                                      (drain q r rd h ys)
                                                      (drain_after q r rd other ys)
                                                      (prepend_nil_drained
                                                        q
                                                        r
                                                        (drain q r rd h ys))
                                                      (chunk_after_empty
                                                        q
                                                        r
                                                        rd
                                                        p
                                                        other
                                                        h
                                                        (empty_after_frame
                                                          q
                                                          r
                                                          rd
                                                          rs
                                                          p
                                                          xs
                                                          item
                                                          (Nil Octet)
                                                          first)
                                                        ys
                                                        bg2
                                                        ((proof trans for leq_nat)
                                                          (Suc (length Octet ys))
                                                          (Suc (length Octet joined))
                                                          h
                                                          (leq_nat_weaken_right
                                                            (Suc (length Octet ys))
                                                            (length Octet joined)
                                                            (p joined item ys whole))
                                                          bh));
                                            Cons o later ↦
                                              λfirst.
                                                λwhole.
                                                  let
                                                    rest0 = Cons Octet o later;
                                                    rest1 =
                                                      Cons Octet o (list_append Octet later ys);
                                                    small0 = Suc (length Octet rest0);
                                                    small1 = Suc (length Octet rest1);
                                                    len0 = length Octet xs;
                                                    len1 = length Octet joined;
                                                    less0 = p xs item rest0 first;
                                                    less1 = p joined item rest1 whole
                                                  in
                                                    chunk_fueled
                                                      q
                                                      r
                                                      rd
                                                      fs
                                                      rs
                                                      p
                                                      earlier
                                                      other
                                                      h
                                                      rest0
                                                      ys
                                                      ((proof trans for leq_nat)
                                                        small0
                                                        len0
                                                        earlier
                                                        less0
                                                        bf)
                                                      ((proof trans for leq_nat)
                                                        small1
                                                        len1
                                                        other
                                                        less1
                                                        bg)
                                                      ((proof trans for leq_nat)
                                                        small1
                                                        (Suc len1)
                                                        h
                                                        (leq_nat_weaken_right small1 len1 less1)
                                                        bh)
                                          };
                                      before = drain_after q r rd earlier rest;
                                      resumed = resume q r rd h before ys;
                                      finished = drain_after q r rd other extended;
                                      left_side = resume q r rd h (cons_item before) ys;
                                      framed_full = Framed q r item extended;
                                      go =
                                        trans
                                          (Drained q r)
                                          left_side
                                          (cons_item resumed)
                                          (cons_item finished)
                                          (resume_cons q r rd h item before ys)
                                          (cong
                                            (Drained q r)
                                            (Drained q r)
                                            resumed
                                            finished
                                            cons_item
                                            (after rest e fe))
                                    in
                                      trans
                                        (Drained q r)
                                        left_side
                                        (right framed_full)
                                        (right (rd joined))
                                        go
                                        (sym
                                          (Drained q r)
                                          (right (rd joined))
                                          (right framed_full)
                                          (cong
                                            (Frame q r)
                                            (Drained q r)
                                            (rd joined)
                                            framed_full
                                            right
                                            fe))
                              }
                        in
                          decide (rd xs) Refl
        }
  }

-- Lifting a single item through resume preserves its position in the batch.
theorem resume_cons
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (h : Nat)
      (item : q)
      (batch : Drained q r)
      (ys : Wire)
    : Equal
        (Drained q r)
        (resume q r reader h (prepend q r (Cons q item (Nil q)) batch) ys)
        (prepend q r (Cons q item (Nil q)) (resume q r reader h batch ys)) =
  match batch {
    MkDrained items ending ↦
      match ending {
        Close reason ↦ Refl;
        Hold kept ↦
          let check : (d : Drained q r)
            → Equal
            (Drained q r)
            (prepend q r (Cons q item items) d)
            (prepend q r (Cons q item (Nil q)) (prepend q r items d)) =
            λd.
              match d {
                MkDrained more stop ↦ Refl
              }
          in
            check (drain q r reader h (list_append Octet kept ys))
      }
  }

-- The empty-input call in an explicit resume can occur after an exact
-- frame boundary. Progress rules out framing there and refusal stability
-- rules out refusal there if any input has already framed.
theorem empty_after_frame
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (rs : refused_stable q r reader)
      (p : progress q r reader)
      (xs : Wire)
      (item : q)
      (rest : Wire)
      (framed : Equal (Frame q r) (reader xs) (Framed q r item rest))
    : Equal (Frame q r) (reader (Nil Octet)) (Partial q r) =
  let decide : (d : Frame q r)
    → Equal
    (Frame q r)
    (reader (Nil Octet))
    d → Equal
    (Frame q r)
    (reader (Nil Octet))
    (Partial q r) =
    λd.
      match d {
        Partial ↦ λe. e;
        Framed v tail ↦ λe. absurd (p (Nil Octet) v tail e);
        Refused why ↦
          λe.
            absurd
              (refused_is_not_framed
                q
                r
                why
                item
                rest
                (trans
                  (Frame q r)
                  (Refused q r why)
                  (reader xs)
                  (Framed q r item rest)
                  (sym (Frame q r) (reader xs) (Refused q r why) (rs (Nil Octet) xs why e))
                  framed))
      }
  in
    decide (reader (Nil Octet)) Refl

theorem refused_is_not_framed
      (q : Type) (r : Type) (reason : r) (item : q) (rest : Wire)
    : Equal (Frame q r) (Refused q r reason) (Framed q r item rest) → Bottom =
  λe.
    J
      (λd _.
        match d {
          Refused why ↦ Top;
          Partial ↦ Bottom;
          Framed v tail ↦ Bottom
        })
      Proved
      e

-- Once the first drain ends on an exact item boundary, the residual is
-- precisely the extension, not an extra call on an empty remainder.
theorem chunk_after_empty
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (p : progress q r reader)
      (g : Nat)
      (h : Nat)
      (e : Equal (Frame q r) (reader (Nil Octet)) (Partial q r))
    : (ys : Wire)
      → Equal Bool (leq_nat (Suc (length Octet ys)) g) True
      → Equal Bool (leq_nat (Suc (length Octet ys)) h) True
      → Equal (Drained q r) (drain q r reader h ys) (drain_after q r reader g ys) =
  λys.
    match ys {
      Nil ↦ λbg. λbh. resume_empty q r reader p h e bh;
      Cons o rest ↦ λbg. λbh. fuel_agrees q r reader p h g (Cons Octet o rest) bh bg
    }

theorem resume_empty
      (q : Type)
      (r : Type)
      (reader : Wire → Frame q r)
      (p : progress q r reader)
      (h : Nat)
      (e : Equal (Frame q r) (reader (Nil Octet)) (Partial q r))
      (bound : Equal Bool (leq_nat (Suc Zero) h) True)
    : Equal
        (Drained q r)
        (drain q r reader h (Nil Octet))
        (MkDrained q r (Nil q) (Hold r (Nil Octet))) =
  trans
    (Drained q r)
    (drain q r reader h (Nil Octet))
    (drain q r reader (Suc Zero) (Nil Octet))
    (MkDrained q r (Nil q) (Hold r (Nil Octet)))
    (drain_fuel_adequate q r reader p h (Nil Octet) bound)
    (drain_partial q r reader Zero (Nil Octet) e)

-- Compare two sufficient fuel supplies. In the framed branch progress puts
-- the recursively needed bound below both predecessor fuels.
theorem fuel_agrees
      (q : Type) (r : Type) (reader : Wire → Frame q r) (p : progress q r reader) (f : Nat)
    : (g : Nat)
      → (input : Wire)
      → Equal Bool (leq_nat (Suc (length Octet input)) f) True
      → Equal Bool (leq_nat (Suc (length Octet input)) g) True
      → Equal (Drained q r) (drain q r reader f input) (drain q r reader g input) =
  match f {
    Zero ↦ λg. λinput. λleft. λright. absurd left;
    Suc previous ↦
      λg.
        match g {
          Zero ↦ λinput. λleft. λright. absurd right;
          Suc other ↦
            λinput.
              λleft.
                λright.
                  let decide : (d : Frame q r)
                    → Equal
                    (Frame q r)
                    (reader input)
                    d → Equal
                    (Drained q r)
                    (drain_on q r reader previous input d)
                    (drain_on q r reader other input d) =
                    λd.
                      match d {
                        Partial ↦ λe. Refl;
                        Refused reason ↦ λe. Refl;
                        Framed item rest ↦
                          let after : (tail : Wire)
                            → Equal
                            (Frame q r)
                            (reader input)
                            (Framed q r item tail)
                            → Equal
                            (Drained q r)
                            (drain_after q r reader previous tail)
                            (drain_after q r reader other tail) =
                            λtail.
                              match tail {
                                Nil ↦ λe. Refl;
                                Cons octet later ↦
                                  λe.
                                    let
                                      shorter = p input item (Cons Octet octet later) e;
                                      needed = Suc (length Octet (Cons Octet octet later));
                                      bound = length Octet input;
                                      left_bound =
                                        (proof trans for leq_nat)
                                          needed
                                          bound
                                          previous
                                          shorter
                                          left;
                                      right_bound =
                                        (proof trans for leq_nat)
                                          needed
                                          bound
                                          other
                                          shorter
                                          right
                                    in
                                      fuel_agrees
                                        q
                                        r
                                        reader
                                        p
                                        previous
                                        other
                                        (Cons Octet octet later)
                                        left_bound
                                        right_bound
                              }
                          in
                            λe.
                              cong
                                (Drained q r)
                                (Drained q r)
                                (drain_after q r reader previous rest)
                                (drain_after q r reader other rest)
                                (prepend q r (Cons q item (Nil q)))
                                (after rest e)
                      }
                  in
                    decide (reader input) Refl
        }
  }

theorem append_after_reply
      (s : Type)
      (q : Type)
      (answer : s → q → Pair s Wire)
      (wire : Wire)
      (first : Pair s (List Wire))
      (ys : List q)
    : Equal
        (Pair s (List Wire))
        (prefix_reply s wire (continue_answers s q answer first ys))
        (continue_answers s q answer (prefix_reply s wire first) ys) =
  Refl

theorem continue_after_empty
      (s : Type) (batch : Pair s (List Wire))
    : Equal
        (Pair s (List Wire))
        batch
        (mk_pair s (List Wire) (pair_fst s (List Wire) batch) (pair_snd s (List Wire) batch)) =
  Refl

fn continue_answers
      (s : Type)
      (q : Type)
      (answer : s → q → Pair s Wire)
      (first : Pair s (List Wire))
      (ys : List q)
    : Pair s (List Wire) =
  let next =
    answer_all s q answer (pair_fst s (List Wire) first) ys
  in
    mk_pair
      s
      (List Wire)
      (pair_fst s (List Wire) next)
      (list_append Wire (pair_snd s (List Wire) first) (pair_snd s (List Wire) next))

fn prefix_reply (s : Type) (wire : Wire) (batch : Pair s (List Wire)) : Pair s (List Wire) =
  mk_pair
    s
    (List Wire)
    (pair_fst s (List Wire) batch)
    (Cons Wire wire (pair_snd s (List Wire) batch))

theorem http1_complete
      (h : Nat)
      (bb : Nat)
      (s : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
      (eh : Equal Nat h (add s (length Octet (render_head (MkRequest m t fs body)))))
    : Equal
        (Frame Request Refusal)
        (http1_reader
          (MkAllowance h bb)
          (list_append Octet (render_request (MkRequest m t fs body)) rest))
        (Framed Request Refusal (MkRequest m t fs body) rest) =
  let
    wire = list_append Octet (render_request (MkRequest m t fs body)) rest;
    roomy = add s (length Octet (render_head (MkRequest m t fs body)))
  in
    cong
      ReadOutcome
      (Frame Request Refusal)
      (read_request (MkAllowance h bb) wire)
      (ReadRequest (MkRequest m t fs body) rest)
      http1_decision
      (trans
        ReadOutcome
        (read_request (MkAllowance h bb) wire)
        (read_request (MkAllowance roomy bb) wire)
        (ReadRequest (MkRequest m t fs body) rest)
        (cong Nat ReadOutcome h roomy (λn. read_request (MkAllowance n bb) wire) eh)
        (read_render_request s bb m t fs body rest ok fits))

theorem http1_prefix
      (h : Nat)
      (bb : Nat)
      (s : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
      (eh : Equal Nat h (add s (length Octet (render_head (MkRequest m t fs body)))))
      (split : Equal
        (List Octet)
        (list_append Octet pre (Cons Octet o post))
        (render_request (MkRequest m t fs body)))
    : Equal
        (Frame Request Refusal)
        (http1_reader (MkAllowance h bb) pre)
        (Partial Request Refusal) =
  let roomy =
    add s (length Octet (render_head (MkRequest m t fs body)))
  in
    cong
      ReadOutcome
      (Frame Request Refusal)
      (read_request (MkAllowance h bb) pre)
      ReadIncomplete
      http1_decision
      (trans
        ReadOutcome
        (read_request (MkAllowance h bb) pre)
        (read_request (MkAllowance roomy bb) pre)
        ReadIncomplete
        (cong Nat ReadOutcome h roomy (λn. read_request (MkAllowance n bb) pre) eh)
        (read_render_incomplete_prefix s bb m t fs body pre o post ok fits split))

theorem drain_framed
      (q : Type)
      (r : Type)
      (reader : List Octet → Frame q r)
      (more : Nat)
      (input : List Octet)
      (item : q)
      (rest : List Octet)
      (e : Equal (Frame q r) (reader input) (Framed q r item rest))
    : Equal
        (Drained q r)
        (drain q r reader (Suc more) input)
        (prepend q r (Cons q item (Nil q)) (drain_after q r reader more rest)) =
  cong
    (Frame q r)
    (Drained q r)
    (reader input)
    (Framed q r item rest)
    (drain_on q r reader more input)
    e

theorem drain_partial
      (q : Type)
      (r : Type)
      (reader : List Octet → Frame q r)
      (more : Nat)
      (input : List Octet)
      (e : Equal (Frame q r) (reader input) (Partial q r))
    : Equal
        (Drained q r)
        (drain q r reader (Suc more) input)
        (MkDrained q r (Nil q) (Hold r input)) =
  cong (Frame q r) (Drained q r) (reader input) (Partial q r) (drain_on q r reader more input) e

theorem prepend_nil_drained
      (q : Type) (r : Type) (batch : Drained q r)
    : Equal (Drained q r) (prepend q r (Nil q) batch) batch =
  match batch {
    MkDrained items stop ↦ Refl
  }

theorem append_nil_octets
      (xs : List Octet)
    : Equal (List Octet) (list_append Octet xs (Nil Octet)) xs =
  match xs {
    Nil ↦ Proved;
    Cons o rest ↦
      cong
        (List Octet)
        (List Octet)
        (list_append Octet rest (Nil Octet))
        rest
        (λtail. Cons Octet o tail)
        (append_nil_octets rest)
  }

theorem append_assoc_octets
      (xs : List Octet) (ys : List Octet) (zs : List Octet)
    : Equal
        (List Octet)
        (list_append Octet (list_append Octet xs ys) zs)
        (list_append Octet xs (list_append Octet ys zs)) =
  match xs {
    Nil ↦ Refl;
    Cons o rest ↦
      cong
        (List Octet)
        (List Octet)
        (list_append Octet (list_append Octet rest ys) zs)
        (list_append Octet rest (list_append Octet ys zs))
        (λtail. Cons Octet o tail)
        (append_assoc_octets rest ys zs)
  }
```

## 3. Using it

Use `step` for one read and `resume` to combine two pure drains.

Write a fixed protocol token as wire octets with `visible_text`, for
example `visible_text "Content-Type" Proved`. The proof argument checks
that every character is visible ASCII (codes 32 to 126). The octets reduce
during checking, so a client can prove facts about its field list by
computation.

## 4. Laws & proofs

`drain_fuel_adequate` uses `progress` to bound the fuel consumed before
holding or refusing. `chunking`, `pipelining`, and `refusal_closes` also
require the reader's framed and refused decisions to survive extension.
`incomplete_holds` uses only a `Partial` decision. `replies_append` concerns
an ordered fold with explicit handler state, independent of framing.

`split_two_pipelined` uses the HTTP rendering and strict-prefix laws at
fixed explicit fuel. It does not prove the generic reader premises for
arbitrary HTTP input.

## 5. Design notes

The reader owns framing; application handlers own reply policy.

## 6. References

[Stream-service lifecycle, §76](../../../../spec/50-stdlib/76-application-stream-service-lifecycle.md).

## 7. Trust & derivation

No new axioms or primitives.
