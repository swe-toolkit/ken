# HTTP/1.1 message framing

Read one length-framed HTTP/1.1 request or write an ordinary response.

## Contents

- [Motivation](#1-motivation)
- [Definition](#2-definition)
- [Using it](#3-using-it)
- [Laws & proofs](#4-laws--proofs)
- [Design notes](#5-design-notes)
- [References](#6-references)
- [Trust & derivation](#7-trust--derivation)

## 1. Motivation

A stream reader needs to distinguish an incomplete message from a refused
one. This package frames one request and returns the untouched suffix. It
uses structural octets and does not open a socket or decide routing.

## 2. Definition

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or, leq_nat)

import Core.Logic.Compare (list_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order
  (sub,
    lt_nat,
    leq_nat_weaken_right,
    leq_nat_add_right_bound,
    leq_nat_add_left_bound,
    leq_nat_add_mono,
    leq_nat_mul_right_mono)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_eq)

pub data Field : Type where {
  MkField : (name : List Octet) → (value : List Octet) → Field
}

export MkField

pub data Request : Type where {
  MkRequest :
    (method : List Octet)
    → (target : List Octet)
    → (fields : List Field)
    → (body : List Octet)
    → Request
}

export MkRequest

pub data Allowance : Type where {
  MkAllowance : (head : Nat) → (body : Nat) → Allowance
}

export MkAllowance

pub data Refusal : Type where {
  RefusedMalformed : Refusal;
  RefusedHeadTooLarge : Refusal;
  RefusedBodyTooLarge : Refusal
}

export RefusedMalformed, RefusedHeadTooLarge, RefusedBodyTooLarge

pub data ReadOutcome : Type where {
  ReadRequest : (request : Request) → (rest : List Octet) → ReadOutcome;
  ReadIncomplete : ReadOutcome;
  ReadRefused : (reason : Refusal) → ReadOutcome
}

export ReadRequest, ReadIncomplete, ReadRefused

pub data LengthDecl : Type where {
  LengthNone : LengthDecl;
  LengthIs : (n : Nat) → LengthDecl;
  LengthBad : LengthDecl
}

export LengthNone, LengthIs, LengthBad

pub data Response : Type where {
  MkResponse :
    (status : Nat)
    → (reason : List Octet)
    → (fields : List Field)
    → (body : List Octet)
    → Response
}

export MkResponse

pub fn read_request (allowance : Allowance) (input : List Octet) : ReadOutcome =
  match allowance {
    MkAllowance h b ↦ finish_request b (scan (LimitedHead h) MethodStart input)
  }

pub fn render_request (r : Request) : List Octet =
  match r {
    MkRequest m t fs body ↦ render_through m t fs body
  }

pub fn render_head (r : Request) : List Octet =
  match r {
    MkRequest m t fs body ↦ render_through m t fs (Nil Octet)
  }

pub fn declared_length (fields : List Field) : LengthDecl =
  observe_length (classify_lengths False NoLength fields)

pub fn token (xs : List Octet) : Prop = IsTrue (word_ok is_tchar xs)

pub fn target_ok (xs : List Octet) : Prop = IsTrue (word_ok is_target xs)

pub fn value_ok (xs : List Octet) : Prop = IsTrue (value_allowed xs)

pub fn request_ok (r : Request) : Prop =
  match r {
    MkRequest m t fs body ↦
      (pm : token m)
        × ((pt : target_ok t)
            × ((pf : IsTrue (fields_ok fs)) × body_agrees (declared_length fs) body))
  }

pub fn response_ok (r : Response) : Prop =
  match r {
    MkResponse status reason fs body ↦
      (ps : IsTrue (check_status status))
        × ((pr : IsTrue (reason_ok reason))
            × (pf : IsTrue (fields_ok fs))
            × IsTrue (no_transfer fs))
  }

pub fn render_response (r : Response) (ok : response_ok r) : List Octet =
  match r {
    MkResponse status reason fs body ↦
      render_response_line
        status
        reason
        (render_fields (without_length fs (canonical_length_field body)) body)
  }

pub fn declared_response_length (wire : List Octet) : LengthDecl =
  finish_response_observation (scan UnlimitedHead (Version ResponseHead http11) wire)

pub data ReplyStatus : Type where {
  StatusOk : ReplyStatus;
  StatusBadRequest : ReplyStatus;
  StatusNotFound : ReplyStatus;
  StatusConflict : ReplyStatus;
  StatusContentTooLarge : ReplyStatus;
  StatusHeaderFieldsTooLarge : ReplyStatus;
  StatusInternalError : ReplyStatus
}

export StatusOk,
  StatusBadRequest,
  StatusNotFound,
  StatusConflict,
  StatusContentTooLarge,
  StatusHeaderFieldsTooLarge,
  StatusInternalError

pub fn status_code (s : ReplyStatus) : Nat =
  match s {
    StatusOk ↦ n200;
    StatusBadRequest ↦ n400;
    StatusNotFound ↦ n404;
    StatusConflict ↦ n409;
    StatusContentTooLarge ↦ n413;
    StatusHeaderFieldsTooLarge ↦ n431;
    StatusInternalError ↦ n500
  }

pub fn refusal_status (why : Refusal) : ReplyStatus =
  match why {
    RefusedMalformed ↦ StatusBadRequest;
    RefusedHeadTooLarge ↦ StatusHeaderFieldsTooLarge;
    RefusedBodyTooLarge ↦ StatusContentTooLarge
  }

pub fn reply_fields_ok (fs : List Field) : Prop =
  (pf : IsTrue (fields_ok fs)) × IsTrue (no_transfer fs)

pub fn status_reply
      (s : ReplyStatus) (fs : List Field) (ok : reply_fields_ok fs) (body : List Octet)
    : List Octet =
  render_response
    (MkResponse (status_code s) (Nil Octet) fs body)
    (status_code_ok s, (Proved, ok))

-- Every roster code passes `check_status`, so no caller supplies status
-- evidence. A new constructor needs a new arm here.
theorem status_code_ok (s : ReplyStatus) : IsTrue (check_status (status_code s)) =
  match s {
    StatusOk ↦ Proved;
    StatusBadRequest ↦ Proved;
    StatusNotFound ↦ Proved;
    StatusConflict ↦ Proved;
    StatusContentTooLarge ↦ Proved;
    StatusHeaderFieldsTooLarge ↦ Proved;
    StatusInternalError ↦ Proved
  }

fn fields_ok (fields : List Field) : Bool =
  match fields {
    Nil ↦ True;
    Cons f rest ↦
      match f {
        MkField name value ↦
          bool_and (word_ok is_tchar name) (bool_and (value_allowed value) (fields_ok rest))
      }
  }

fn no_transfer (fields : List Field) : Bool =
  match fields {
    Nil ↦ True;
    Cons f rest ↦
      match f {
        MkField name value ↦
          bool_and (bool_not (same_name transfer_encoding name)) (no_transfer rest)
      }
  }

fn body_agrees (decl : LengthDecl) (body : List Octet) : Prop =
  match decl {
    LengthNone ↦ Equal (List Octet) body (Nil Octet);
    LengthIs n ↦ Equal Nat (length Octet body) n;
    LengthBad ↦ Equal Bool True False
  }

fn without_length (fields : List Field) (canonical : Field) : List Field =
  match fields {
    Nil ↦ Cons Field canonical (Nil Field);
    Cons f rest ↦
      match f {
        MkField name v ↦
          keep_field (same_name content_length name) f (without_length rest canonical)
      }
  }

data Digit : Type where {
  D0 : Digit;
  D1 : Digit;
  D2 : Digit;
  D3 : Digit;
  D4 : Digit;
  D5 : Digit;
  D6 : Digit;
  D7 : Digit;
  D8 : Digit;
  D9 : Digit
}

fn digit_value (d : Digit) : Nat =
  match d {
    D0 ↦ Zero;
    D1 ↦ n1;
    D2 ↦ n2;
    D3 ↦ n3;
    D4 ↦ n4;
    D5 ↦ n5;
    D6 ↦ n6;
    D7 ↦ n7;
    D8 ↦ n8;
    D9 ↦ n9
  }

fn digit_byte (d : Digit) : Octet =
  match d {
    D0 ↦ MkOctet False False False False True True False False;
    D1 ↦ MkOctet True False False False True True False False;
    D2 ↦ MkOctet False True False False True True False False;
    D3 ↦ MkOctet True True False False True True False False;
    D4 ↦ MkOctet False False True False True True False False;
    D5 ↦ MkOctet True False True False True True False False;
    D6 ↦ MkOctet False True True False True True False False;
    D7 ↦ MkOctet True True True False True True False False;
    D8 ↦ MkOctet False False False True True True False False;
    D9 ↦ MkOctet True False False True True True False False
  }

fn next_digit (d : Digit) : Digit =
  match d {
    D0 ↦ D1;
    D1 ↦ D2;
    D2 ↦ D3;
    D3 ↦ D4;
    D4 ↦ D5;
    D5 ↦ D6;
    D6 ↦ D7;
    D7 ↦ D8;
    D8 ↦ D9;
    D9 ↦ D0
  }

fn digit_wrap (d : Digit) : Bool =
  match d {
    D0 ↦ False;
    D1 ↦ False;
    D2 ↦ False;
    D3 ↦ False;
    D4 ↦ False;
    D5 ↦ False;
    D6 ↦ False;
    D7 ↦ False;
    D8 ↦ False;
    D9 ↦ True
  }

fn succ_decimal (digits : List Digit) : List Digit =
  match digits {
    Nil ↦ Cons Digit D1 (Nil Digit);
    Cons d rest ↦
      match digit_wrap d {
        True ↦ Cons Digit D0 (succ_decimal rest);
        False ↦ Cons Digit (next_digit d) rest
      }
  }

fn decimal_rev (n : Nat) : List Digit =
  match n {
    Zero ↦ Cons Digit D0 (Nil Digit);
    Suc k ↦ succ_decimal (decimal_rev k)
  }

fn write_digits (digits : List Digit) (acc : List Octet) : List Octet =
  match digits {
    Nil ↦ acc;
    Cons d rest ↦ write_digits rest (Cons Octet (digit_byte d) acc)
  }

fn render_decimal (n : Nat) : List Octet = write_digits (decimal_rev n) (Nil Octet)

fn bit_push (n : Nat) (b : Bool) : Nat =
  match b {
    False ↦ add n n;
    True ↦ Suc (add n n)
  }

fn octet_code (o : Octet) : Nat =
  match o {
    MkOctet a b c d e f g h ↦
      bit_push
        (bit_push
          (bit_push (bit_push (bit_push (bit_push (bit_push (bit_push Zero h) g) f) e) d) c)
          b)
        a
  }

fn within (lo : Nat) (hi : Nat) (n : Nat) : Bool = bool_and (leq_nat lo n) (leq_nat n hi)

fn is_tchar (o : Octet) : Bool =
  let n =
    octet_code o
  in
    bool_or
      (within n48 n57 n)
      (bool_or (within n65 n90 n) (bool_or (within n97 n122 n) (has_octet o tchar_punctuation)))

fn has_octet (o : Octet) (xs : List Octet) : Bool =
  match xs {
    Nil ↦ False;
    Cons x more ↦ bool_or (octet_eq x o) (has_octet o more)
  }

fn is_target (o : Octet) : Bool = within n33 n126 (octet_code o)

fn is_value_edge (o : Octet) : Bool = bool_and (bool_not (is_ows o)) (value_visible o)

fn value_visible (o : Octet) : Bool =
  match o {
    MkOctet a b c d e f g h ↦ bool_or h (is_target o)
  }

fn is_ows (o : Octet) : Bool = bool_or (octet_eq o sp) (octet_eq o htab)

fn is_value (o : Octet) : Bool = bool_or (is_value_edge o) (is_ows o)

fn is_ascii (o : Octet) : Bool =
  match o {
    MkOctet a b c d e f g h ↦ bool_not h
  }

fn all_octets (p : Octet → Bool) (xs : List Octet) : Bool =
  match xs {
    Nil ↦ True;
    Cons o more ↦ bool_and (p o) (all_octets p more)
  }

fn word_ok (p : Octet → Bool) (xs : List Octet) : Bool =
  match xs {
    Nil ↦ False;
    Cons o rest ↦ bool_and (p o) (all_octets p rest)
  }

fn last_value_edge (o : Octet) (xs : List Octet) : Bool =
  match xs {
    Nil ↦ is_value_edge o;
    Cons x rest ↦ last_value_edge x rest
  }

fn value_allowed (xs : List Octet) : Bool =
  match xs {
    Nil ↦ True;
    Cons o rest ↦
      bool_and (is_value_edge o) (bool_and (all_octets is_value rest) (last_value_edge o rest))
  }

fn reason_ok (xs : List Octet) : Bool = bool_and (value_allowed xs) (all_octets is_ascii xs)

fn fold_letter (o : Octet) : Octet =
  match within n65 n90 (octet_code o) {
    False ↦ o;
    True ↦
      match o {
        MkOctet a b c d e f g h ↦ MkOctet a b c d e True g h
      }
  }

fn same_name (lower : List Octet) (xs : List Octet) : Bool =
  match lower {
    Nil ↦
      match xs {
        Nil ↦ True;
        Cons o tail ↦ False
      };
    Cons x more ↦
      match xs {
        Nil ↦ False;
        Cons o tail ↦ bool_and (octet_eq x (fold_letter o)) (same_name more tail)
      }
  }

fn trim_if (ows : Bool) (keep : List Octet) (drop : Bool → List Octet) : List Octet =
  match ows {
    True ↦ drop True;
    False ↦ keep
  }

fn trim_front (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ Nil Octet;
    Cons o rest ↦ trim_if (is_ows o) (Cons Octet o rest) (λignored. trim_front rest)
  }

fn trim_back (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ Nil Octet;
    Cons o rest ↦ trim_back_step o (trim_back rest)
  }

fn trim_back_step (o : Octet) (rest : List Octet) : List Octet =
  match rest {
    Nil ↦ trim_if (is_ows o) (Cons Octet o (Nil Octet)) (λignored. Nil Octet);
    Cons x tail ↦ Cons Octet o (Cons Octet x tail)
  }

fn snoc (a : Type) (xs : List a) (x : a) : List a = list_append a xs (Cons a x (Nil a))

fn is_decimal (o : Octet) : Bool = within n48 n57 (octet_code o)

fn drop_zeroes (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ Nil Octet;
    Cons o rest ↦ drop_zero_if (octet_eq o digit_zero) o rest
  }

data Framing : Type where {
  NoLength : Framing;
  DecimalLength : (digits : List Octet) → Framing;
  BadLength : Framing
}

fn classify_lengths (single : Bool) (acc : Framing) (fields : List Field) : Framing =
  match fields {
    Nil ↦ acc;
    Cons f rest ↦ classify_lengths single (classify_field single acc f) rest
  }

fn classify_field (single : Bool) (acc : Framing) (f : Field) : Framing =
  match f {
    MkField name value ↦
      classify_by_flags
        (same_name transfer_encoding name)
        (same_name content_length name)
        single
        acc
        value
  }

fn add_length (single : Bool) (acc : Framing) (value : List Octet) : Framing =
  classify_digits single acc value (word_ok is_decimal value)

fn merge_digits (single : Bool) (acc : Framing) (digits : List Octet) : Framing =
  match acc {
    NoLength ↦ DecimalLength digits;
    BadLength ↦ BadLength;
    DecimalLength prior ↦
      match single {
        True ↦ BadLength;
        False ↦
          match list_eq Octet octet_eq prior digits {
            False ↦ BadLength;
            True ↦ DecimalLength prior
          }
      }
  }

fn digit_nat (o : Octet) : Nat = sub (octet_code o) n48

fn full_decimal (acc : Nat) (digits : List Octet) : Nat =
  match digits {
    Nil ↦ acc;
    Cons o rest ↦ full_decimal (decimal_step acc o) rest
  }

fn observe_length (decl : Framing) : LengthDecl =
  match decl {
    NoLength ↦ LengthNone;
    DecimalLength digits ↦ LengthIs (full_decimal Zero digits);
    BadLength ↦ LengthBad
  }

fn spend_nines (room : Nat) (groups : Nat) : Nat =
  match groups {
    Zero ↦ room;
    Suc g ↦
      match room {
        Zero ↦ Zero;
        Suc r ↦ spend_nines (sub r n8) g
      }
  }

fn capped_step (cap : Nat) (room : Nat) (o : Octet) : Nat =
  sub (spend_nines room (sub cap room)) (digit_nat o)

fn capped_decimal (cap : Nat) (room : Nat) (digits : List Octet) : Nat =
  match room {
    Zero ↦ Zero;
    Suc r ↦
      match digits {
        Nil ↦ Suc r;
        Cons o rest ↦ capped_decimal cap (capped_step cap (Suc r) o) rest
      }
  }

theorem spend_nines_leq
      (groups : Nat)
    : (room : Nat) → IsTrue (leq_nat (spend_nines room groups) room) =
  match groups {
    Zero ↦ λroom. (proof refl for leq_nat) room;
    Suc g ↦
      λroom.
        match room {
          Zero ↦ Proved;
          Suc r ↦
            let spent =
              sub r n8
            in
              (proof trans for leq_nat)
                (spend_nines spent g)
                spent
                (Suc r)
                (spend_nines_leq g spent)
                (leq_nat_weaken_right spent r ((proof leq_left for sub) r n8))
        }
  }

theorem capped_step_leq
      (cap : Nat) (room : Nat) (o : Octet)
    : IsTrue (leq_nat (capped_step cap room o) room) =
  let
    groups = sub cap room;
    spent = spend_nines room groups;
    units = digit_nat o
  in
    (proof trans for leq_nat)
      (sub spent units)
      spent
      room
      ((proof leq_left for sub) spent units)
      (spend_nines_leq groups room)

theorem capped_decimal_leq
      (cap : Nat) (digits : List Octet)
    : (room : Nat) → IsTrue (leq_nat (capped_decimal cap room digits) room) =
  match digits {
    Nil ↦
      λroom.
        match room {
          Zero ↦ Proved;
          Suc r ↦ (proof refl for leq_nat) (Suc r)
        };
    Cons o rest ↦
      λroom.
        match room {
          Zero ↦ Proved;
          Suc r ↦
            let remaining =
              capped_step cap (Suc r) o
            in
              (proof trans for leq_nat)
                (capped_decimal cap remaining rest)
                remaining
                (Suc r)
                (capped_decimal_leq cap rest remaining)
                (capped_step_leq cap (Suc r) o)
        }
  }

data Split : Type where {
  SplitDone : (body : List Octet) → (rest : List Octet) → Split;
  SplitShort : Split
}

fn split_exact (count : Nat) (input : List Octet) : Split =
  match count {
    Zero ↦ SplitDone (Nil Octet) input;
    Suc k ↦
      match input {
        Nil ↦ SplitShort;
        Cons o rest ↦ split_cons o (split_exact k rest)
      }
  }

fn split_cons (o : Octet) (s : Split) : Split =
  match s {
    SplitDone body rest ↦ SplitDone (Cons Octet o body) rest;
    SplitShort ↦ SplitShort
  }

theorem split_body_append
      (body : List Octet) (rest : List Octet)
    : Equal Split
        (split_exact (length Octet body) (list_append Octet body rest))
        (SplitDone body rest) =
  match body {
    Nil ↦ Refl;
    Cons o more ↦
      cong
        Split
        Split
        (split_exact (length Octet more) (list_append Octet more rest))
        (SplitDone more rest)
        (split_cons o)
        (split_body_append more rest)
  }

fn read_body
      (m : List Octet) (t : List Octet) (fs : List Field) (limit : Nat) (rest : List Octet)
    : ReadOutcome =
  read_framed m t fs limit rest (classify_lengths False NoLength fs)

fn read_framed
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (limit : Nat)
      (rest : List Octet)
      (framing : Framing)
    : ReadOutcome =
  match framing {
    BadLength ↦ ReadRefused RefusedMalformed;
    NoLength ↦ ReadRequest (MkRequest m t fs (Nil Octet)) rest;
    DecimalLength digits ↦
      read_sized m t fs limit rest (capped_decimal (Suc limit) (Suc limit) digits)
  }

fn render_fields (fields : List Field) (tail : List Octet) : List Octet =
  match fields {
    Nil ↦ Cons Octet cr (Cons Octet lf tail);
    Cons f rest ↦ render_field f (render_fields rest tail)
  }

fn render_field (f : Field) (tail : List Octet) : List Octet =
  match f {
    MkField n v ↦
      list_append
        Octet
        n
        (Cons
          Octet
          colon
          (Cons Octet sp (list_append Octet v (Cons Octet cr (Cons Octet lf tail)))))
  }

fn render_through
      (m : List Octet) (t : List Octet) (fields : List Field) (tail : List Octet)
    : List Octet =
  list_append
    Octet
    m
    (Cons
      Octet
      sp
      (list_append
        Octet
        t
        (Cons
          Octet
          sp
          (list_append
            Octet
            http11
            (Cons Octet cr (Cons Octet lf (render_fields fields tail)))))))

data HeadTag : Type where {
  RequestHead : (method : List Octet) → (target : List Octet) → HeadTag;
  ResponseHead : HeadTag
}

data Phase : Type where {
  MethodStart : Phase;
  MethodWord : (method : List Octet) → Phase;
  TargetStart : (method : List Octet) → Phase;
  TargetWord : (method : List Octet) → (target : List Octet) → Phase;
  Version : (tag : HeadTag) → (pending : List Octet) → Phase;
  StatusDigit : (pending : Nat) → (status : Nat) → Phase;
  ReasonWord : (reason : List Octet) → Phase;
  AwaitLf : (next : Phase) → Phase;
  FieldStart : (tag : HeadTag) → (fields : List Field) → Phase;
  NameWord : (tag : HeadTag) → (fields : List Field) → (name : List Octet) → Phase;
  ValueWord :
    (tag : HeadTag)
    → (fields : List Field)
    → (name : List Octet)
    → (value : List Octet)
    → Phase;
  HeadEnd : (tag : HeadTag) → (fields : List Field) → Phase
}

data Advance : Type where {
  ContinueHead : (next : Phase) → Advance;
  FinishHead : (tag : HeadTag) → (fields : List Field) → Advance;
  BadHead : Advance
}

fn expect_octet (o : Octet) (expected : Octet) (next : Phase) : Advance =
  match octet_eq o expected {
    True ↦ ContinueHead next;
    False ↦ BadHead
  }

fn status_has_body (n : Nat) : Bool =
  bool_not (bool_or (same_nat n n204) (bool_or (same_nat n n205) (same_nat n n304)))

fn check_status (n : Nat) : Bool = bool_and (within n200 n599 n) (status_has_body n)

fn same_nat (x : Nat) (y : Nat) : Bool = bool_and (leq_nat x y) (leq_nat y x)

fn after_version (tag : HeadTag) (o : Octet) : Advance =
  match tag {
    RequestHead m t ↦ expect_octet o cr (AwaitLf (FieldStart tag (Nil Field)));
    ResponseHead ↦ expect_octet o sp (StatusDigit n3 Zero)
  }

fn advance_status (pending : Nat) (status : Nat) (o : Octet) : Advance =
  match pending {
    Suc k ↦
      advance_if (is_decimal o) (StatusDigit k (decimal_step status o)) (λignored. BadHead);
    Zero ↦ after_status (check_status status) o
  }

fn after_status (ok : Bool) (o : Octet) : Advance =
  match ok {
    True ↦ expect_octet o sp (ReasonWord (Nil Octet));
    False ↦ BadHead
  }

fn reason_byte (o : Octet) : Bool = bool_and (is_ascii o) (is_value o)

fn advance_reason (reason : List Octet) (o : Octet) : Advance =
  advance_if
    (reason_byte o)
    (ReasonWord (snoc Octet reason o))
    (λignored. after_reason (octet_eq o cr) (reason_ok reason))

fn after_reason (has_cr : Bool) (ok : Bool) : Advance =
  match has_cr {
    False ↦ BadHead;
    True ↦ advance_if ok (AwaitLf (FieldStart ResponseHead (Nil Field))) (λignored. BadHead)
  }

fn advance_if (ok : Bool) (next : Phase) (otherwise : Bool → Advance) : Advance =
  match ok {
    True ↦ ContinueHead next;
    False ↦ otherwise False
  }

fn advance_field (tag : HeadTag) (fs : List Field) (o : Octet) : Advance =
  advance_if
    (is_tchar o)
    (NameWord tag fs (Cons Octet o (Nil Octet)))
    (λignored. expect_octet o cr (HeadEnd tag fs))

fn advance_value
      (tag : HeadTag) (fs : List Field) (name : List Octet) (value : List Octet) (o : Octet)
    : Advance =
  advance_if
    (is_value o)
    (ValueWord tag fs name (snoc Octet value o))
    (λignored.
      expect_octet
        o
        cr
        (AwaitLf
          (FieldStart tag (snoc Field fs (MkField name (trim_back (trim_front value)))))))

fn advance (ph : Phase) (o : Octet) : Advance =
  match ph {
    MethodStart ↦
      advance_if (is_tchar o) (MethodWord (Cons Octet o (Nil Octet))) (λignored. BadHead);
    MethodWord m ↦
      advance_if
        (is_tchar o)
        (MethodWord (snoc Octet m o))
        (λignored. expect_octet o sp (TargetStart m));
    TargetStart m ↦
      advance_if (is_target o) (TargetWord m (Cons Octet o (Nil Octet))) (λignored. BadHead);
    TargetWord m t ↦
      advance_if
        (is_target o)
        (TargetWord m (snoc Octet t o))
        (λignored. expect_octet o sp (Version (RequestHead m t) http11));
    Version tag pending ↦
      match pending {
        Nil ↦ after_version tag o;
        Cons x tail ↦ expect_octet o x (Version tag tail)
      };
    StatusDigit pending status ↦ advance_status pending status o;
    ReasonWord reason ↦ advance_reason reason o;
    AwaitLf next ↦ expect_octet o lf next;
    FieldStart tag fs ↦ advance_field tag fs o;
    NameWord tag fs n ↦
      advance_if
        (is_tchar o)
        (NameWord tag fs (snoc Octet n o))
        (λignored. expect_octet o colon (ValueWord tag fs n (Nil Octet)));
    ValueWord tag fs n v ↦ advance_value tag fs n v o;
    HeadEnd tag fs ↦
      match octet_eq o lf {
        True ↦ FinishHead tag fs;
        False ↦ BadHead
      }
  }

data HeadBudget : Type where {
  UnlimitedHead : HeadBudget;
  LimitedHead : (room : Nat) → HeadBudget
}

data HeadScan : Type where {
  ScannedHead : (tag : HeadTag) → (fields : List Field) → (rest : List Octet) → HeadScan;
  ShortHead : HeadScan;
  RefusedHead : (reason : Refusal) → HeadScan
}

fn scan (budget : HeadBudget) (ph : Phase) (input : List Octet) : HeadScan =
  with_head_octet
    budget
    (λroom.
      match input {
        Nil ↦ ShortHead;
        Cons o rest ↦ dispatch_head (advance ph o) rest (λnext. scan room next rest)
      })

fn with_head_octet (budget : HeadBudget) (k : HeadBudget → HeadScan) : HeadScan =
  match budget {
    UnlimitedHead ↦ k UnlimitedHead;
    LimitedHead n ↦
      match n {
        Zero ↦ RefusedHead RefusedHeadTooLarge;
        Suc r ↦ k (LimitedHead r)
      }
  }

fn dispatch_head (a : Advance) (rest : List Octet) (k : Phase → HeadScan) : HeadScan =
  match a {
    ContinueHead next ↦ k next;
    FinishHead tag fs ↦ ScannedHead tag fs rest;
    BadHead ↦ RefusedHead RefusedMalformed
  }

fn finish_request (limit : Nat) (head : HeadScan) : ReadOutcome =
  match head {
    ShortHead ↦ ReadIncomplete;
    RefusedHead reason ↦ ReadRefused reason;
    ScannedHead tag fs rest ↦
      match tag {
        RequestHead m t ↦ read_body m t fs limit rest;
        ResponseHead ↦ ReadRefused RefusedMalformed
      }
  }

fn finish_response_observation (head : HeadScan) : LengthDecl =
  match head {
    ShortHead ↦ LengthBad;
    RefusedHead reason ↦ LengthBad;
    ScannedHead tag fs rest ↦
      match tag {
        ResponseHead ↦ observe_length (classify_lengths True NoLength fs);
        RequestHead m t ↦ LengthBad
      }
  }

const n1 : Nat = Suc Zero

const n2 : Nat = Suc n1

const n3 : Nat = Suc n2

const n4 : Nat = Suc n3

const n5 : Nat = Suc n4

const n6 : Nat = Suc n5

const n7 : Nat = Suc n6

const n8 : Nat = Suc n7

const n9 : Nat = Suc n8

const n10 : Nat = add n8 n2

const n16 : Nat = add n8 n8

const n32 : Nat = add n16 n16

const n33 : Nat = add n32 n1

const n48 : Nat = add n32 n16

const n57 : Nat = add n32 (add n16 n9)

const n64 : Nat = add n32 n32

const n65 : Nat = add n64 n1

const n90 : Nat = add n64 (add n16 n10)

const n97 : Nat = add n64 n33

const n122 : Nat = add n64 (add n32 (add n16 n10))

const n126 : Nat = add n64 (add n32 (add n16 (add n8 n6)))

const n128 : Nat = add n64 n64

const n200 : Nat = add n128 (add n64 n8)

const n204 : Nat = add n128 (add n64 (add n8 n4))

const n205 : Nat = add n128 (add n64 (add n8 n5))

const n256 : Nat = add n128 n128

const n304 : Nat = add n256 n48

const n400 : Nat = add n256 (add n128 n16)

const n404 : Nat = add n400 n4

const n409 : Nat = add n400 n9

const n413 : Nat = add n400 (add n8 n5)

const n431 : Nat = add n400 (add n16 (add n8 n7))

const n500 : Nat = add n400 (add n64 (add n32 n4))

const n512 : Nat = add n256 n256

const n599 : Nat = add n512 (add n64 (add n16 n7))

const sp : Octet = MkOctet False False False False False True False False

const htab : Octet = MkOctet True False False True False False False False

const cr : Octet = MkOctet True False True True False False False False

const lf : Octet = MkOctet False True False True False False False False

const colon : Octet = MkOctet False True False True True True False False

const digit_zero : Octet = MkOctet False False False False True True False False

const http11 : List Octet =
  Cons
    Octet
    (MkOctet False False False True False False True False)
    (Cons
      Octet
      (MkOctet False False True False True False True False)
      (Cons
        Octet
        (MkOctet False False True False True False True False)
        (Cons
          Octet
          (MkOctet False False False False True False True False)
          (Cons
            Octet
            (MkOctet True True True True False True False False)
            (Cons
              Octet
              (MkOctet True False False False True True False False)
              (Cons
                Octet
                (MkOctet False True True True False True False False)
                (Cons
                  Octet
                  (MkOctet True False False False True True False False)
                  (Nil Octet))))))))

const tchar_punctuation : List Octet =
  Cons
    Octet
    (MkOctet True False False False False True False False)
    (Cons
      Octet
      (MkOctet True True False False False True False False)
      (Cons
        Octet
        (MkOctet False False True False False True False False)
        (Cons
          Octet
          (MkOctet True False True False False True False False)
          (Cons
            Octet
            (MkOctet False True True False False True False False)
            (Cons
              Octet
              (MkOctet True True True False False True False False)
              (Cons
                Octet
                (MkOctet False True False True False True False False)
                (Cons
                  Octet
                  (MkOctet True True False True False True False False)
                  (Cons
                    Octet
                    (MkOctet True False True True False True False False)
                    (Cons
                      Octet
                      (MkOctet False True True True False True False False)
                      (Cons
                        Octet
                        (MkOctet False True True True True False True False)
                        (Cons
                          Octet
                          (MkOctet True True True True True False True False)
                          (Cons
                            Octet
                            (MkOctet False False False False False True True False)
                            (Cons
                              Octet
                              (MkOctet False False True True True True True False)
                              (Cons
                                Octet
                                (MkOctet False True True True True True True False)
                                (Nil Octet)))))))))))))))

const content_length : List Octet =
  Cons
    Octet
    (MkOctet True True False False False True True False)
    (Cons
      Octet
      (MkOctet True True True True False True True False)
      (Cons
        Octet
        (MkOctet False True True True False True True False)
        (Cons
          Octet
          (MkOctet False False True False True True True False)
          (Cons
            Octet
            (MkOctet True False True False False True True False)
            (Cons
              Octet
              (MkOctet False True True True False True True False)
              (Cons
                Octet
                (MkOctet False False True False True True True False)
                (Cons
                  Octet
                  (MkOctet True False True True False True False False)
                  (Cons
                    Octet
                    (MkOctet False False True True False True True False)
                    (Cons
                      Octet
                      (MkOctet True False True False False True True False)
                      (Cons
                        Octet
                        (MkOctet False True True True False True True False)
                        (Cons
                          Octet
                          (MkOctet True True True False False True True False)
                          (Cons
                            Octet
                            (MkOctet False False True False True True True False)
                            (Cons
                              Octet
                              (MkOctet False False False True False True True False)
                              (Nil Octet))))))))))))))

const transfer_encoding : List Octet =
  Cons
    Octet
    (MkOctet False False True False True True True False)
    (Cons
      Octet
      (MkOctet False True False False True True True False)
      (Cons
        Octet
        (MkOctet True False False False False True True False)
        (Cons
          Octet
          (MkOctet False True True True False True True False)
          (Cons
            Octet
            (MkOctet True True False False True True True False)
            (Cons
              Octet
              (MkOctet False True True False False True True False)
              (Cons
                Octet
                (MkOctet True False True False False True True False)
                (Cons
                  Octet
                  (MkOctet False True False False True True True False)
                  (Cons
                    Octet
                    (MkOctet True False True True False True False False)
                    (Cons
                      Octet
                      (MkOctet True False True False False True True False)
                      (Cons
                        Octet
                        (MkOctet False True True True False True True False)
                        (Cons
                          Octet
                          (MkOctet True True False False False True True False)
                          (Cons
                            Octet
                            (MkOctet True True True True False True True False)
                            (Cons
                              Octet
                              (MkOctet False False True False False True True False)
                              (Cons
                                Octet
                                (MkOctet True False False True False True True False)
                                (Cons
                                  Octet
                                  (MkOctet False True True True False True True False)
                                  (Cons
                                    Octet
                                    (MkOctet True True True False False True True False)
                                    (Nil Octet)))))))))))))))))

const content_length_title : List Octet =
  Cons
    Octet
    (MkOctet True True False False False False True False)
    (Cons
      Octet
      (MkOctet True True True True False True True False)
      (Cons
        Octet
        (MkOctet False True True True False True True False)
        (Cons
          Octet
          (MkOctet False False True False True True True False)
          (Cons
            Octet
            (MkOctet True False True False False True True False)
            (Cons
              Octet
              (MkOctet False True True True False True True False)
              (Cons
                Octet
                (MkOctet False False True False True True True False)
                (Cons
                  Octet
                  (MkOctet True False True True False True False False)
                  (Cons
                    Octet
                    (MkOctet False False True True False False True False)
                    (Cons
                      Octet
                      (MkOctet True False True False False True True False)
                      (Cons
                        Octet
                        (MkOctet False True True True False True True False)
                        (Cons
                          Octet
                          (MkOctet True True True False False True True False)
                          (Cons
                            Octet
                            (MkOctet False False True False True True True False)
                            (Cons
                              Octet
                              (MkOctet False False False True False True True False)
                              (Nil Octet))))))))))))))

fn scan_exact (s : Nat) (ph : Phase) (head : List Octet) (rest : List Octet) : HeadScan =
  scan (LimitedHead (add s (length Octet head))) ph (list_append Octet head rest)

theorem append_nil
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
        (append_nil rest)
  }

theorem snoc_append
      (acc : List Octet) (o : Octet) (tail : List Octet)
    : Equal
        (List Octet)
        (list_append Octet (snoc Octet acc o) tail)
        (list_append Octet acc (Cons Octet o tail)) =
  match acc {
    Nil ↦ Refl;
    Cons x rest ↦
      cong
        (List Octet)
        (List Octet)
        (list_append Octet (snoc Octet rest o) tail)
        (list_append Octet rest (Cons Octet o tail))
        (λr. Cons Octet x r)
        (snoc_append rest o tail)
  }

theorem scan_one
      (s : Nat)
      (ph : Phase)
      (next : Phase)
      (o : Octet)
      (head : List Octet)
      (rest : List Octet)
      (keeps : Equal Advance (advance ph o) (ContinueHead next))
    : Equal HeadScan (scan_exact s ph (Cons Octet o head) rest) (scan_exact s next head rest) =
  let
    input = list_append Octet head rest;
    budget = LimitedHead (add s (length Octet head))
  in
    cong
      Advance
      HeadScan
      (advance ph o)
      (ContinueHead next)
      (λa. dispatch_head a input (λp. scan budget p input))
      keeps

fn allowed_octets (p : Octet → Bool) (xs : List Octet) : Prop =
  match xs {
    Nil ↦ Top;
    Cons o rest ↦ (p_o : IsTrue (p o)) × allowed_octets p rest
  }

theorem scan_word
      (mk : List Octet → Phase)
      (p : Octet → Bool)
      (keeps : (acc : List Octet)
        → (o : Octet)
        → IsTrue
        (p o)
        → Equal
        Advance
        (advance (mk acc) o)
        (ContinueHead (mk (snoc Octet acc o))))
      (s : Nat)
      (head : List Octet)
      (rest : List Octet)
      (xs : List Octet)
    : (acc : List Octet)
      → allowed_octets p xs
      → Equal HeadScan
        (scan_exact s (mk acc) (list_append Octet xs head) rest)
        (scan_exact s (mk (list_append Octet acc xs)) head rest) =
  match xs {
    Nil ↦
      λacc.
        λevidence.
          cong
            (List Octet)
            HeadScan
            acc
            (list_append Octet acc (Nil Octet))
            (λa. scan_exact s (mk a) head rest)
            (sym (List Octet) (list_append Octet acc (Nil Octet)) acc (append_nil acc));
    Cons o more ↦
      λacc.
        λevidence.
          let
            next_acc = snoc Octet acc o;
            next_head = list_append Octet more head;
            stepped = scan_exact s (mk next_acc) next_head rest;
            walked = scan_exact s (mk (list_append Octet next_acc more)) head rest;
            done = scan_exact s (mk (list_append Octet acc (Cons Octet o more))) head rest
          in
            trans
              HeadScan
              (scan_exact s (mk acc) (Cons Octet o next_head) rest)
              stepped
              done
              (scan_one s (mk acc) (mk next_acc) o next_head rest (keeps acc o evidence.1))
              (trans
                HeadScan
                stepped
                walked
                done
                (scan_word mk p keeps s head rest more next_acc evidence.2)
                (cong
                  (List Octet)
                  HeadScan
                  (list_append Octet next_acc more)
                  (list_append Octet acc (Cons Octet o more))
                  (λa. scan_exact s (mk a) head rest)
                  (snoc_append acc o more)))
  }

theorem checked_octets
      (p : Octet → Bool) (xs : List Octet)
    : IsTrue (all_octets p xs) → allowed_octets p xs =
  match xs {
    Nil ↦ λh. Proved;
    Cons o tail ↦
      λh.
        ((proof left for bool_and) (p o) (all_octets p tail) h,
          checked_octets p tail ((proof right for bool_and) (p o) (all_octets p tail) h))
  }

theorem accepted_advance
      (ok : Bool)
    : (next : Phase)
      → (otherwise : Bool → Advance)
      → IsTrue ok
      → Equal Advance (advance_if ok next otherwise) (ContinueHead next) =
  match ok {
    True ↦ λnext. λotherwise. λh. Refl;
    False ↦ λnext. λotherwise. λh. absurd h
  }

theorem scan_nonempty
      (start : Phase)
      (mk : List Octet → Phase)
      (p : Octet → Bool)
      (first : (o : Octet)
        → IsTrue
        (p o)
        → Equal
        Advance
        (advance start o)
        (ContinueHead (mk (Cons Octet o (Nil Octet)))))
      (keeps : (acc : List Octet)
        → (o : Octet)
        → IsTrue
        (p o)
        → Equal
        Advance
        (advance (mk acc) o)
        (ContinueHead (mk (snoc Octet acc o))))
      (s : Nat)
      (head : List Octet)
      (rest : List Octet)
      (xs : List Octet)
    : IsTrue (word_ok p xs)
      → Equal HeadScan
        (scan_exact s start (list_append Octet xs head) rest)
        (scan_exact s (mk xs) head rest) =
  match xs {
    Nil ↦ λh. absurd h;
    Cons o more ↦
      λh.
        let
          next_acc = Cons Octet o (Nil Octet);
          next_head = list_append Octet more head;
          head_is_valid = (proof left for bool_and) (p o) (all_octets p more) h;
          tail_is_valid = (proof right for bool_and) (p o) (all_octets p more) h
        in
          trans
            HeadScan
            (scan_exact s start (Cons Octet o next_head) rest)
            (scan_exact s (mk next_acc) next_head rest)
            (scan_exact s (mk (Cons Octet o more)) head rest)
            (scan_one s start (mk next_acc) o next_head rest (first o head_is_valid))
            (scan_word
              mk
              p
              keeps
              s
              head
              rest
              more
              next_acc
              (checked_octets p more tail_is_valid))
  }

theorem first_method
      (o : Octet) (h : IsTrue (is_tchar o))
    : Equal Advance
        (advance MethodStart o)
        (ContinueHead (MethodWord (Cons Octet o (Nil Octet)))) =
  accepted_advance (is_tchar o) (MethodWord (Cons Octet o (Nil Octet))) (λignored. BadHead) h

theorem keep_method
      (xs : List Octet) (o : Octet) (h : IsTrue (is_tchar o))
    : Equal Advance (advance (MethodWord xs) o) (ContinueHead (MethodWord (snoc Octet xs o))) =
  accepted_advance
    (is_tchar o)
    (MethodWord (snoc Octet xs o))
    (λignored. expect_octet o sp (TargetStart xs))
    h

theorem first_target
      (m : List Octet) (o : Octet) (h : IsTrue (is_target o))
    : Equal Advance
        (advance (TargetStart m) o)
        (ContinueHead (TargetWord m (Cons Octet o (Nil Octet)))) =
  accepted_advance (is_target o) (TargetWord m (Cons Octet o (Nil Octet))) (λignored. BadHead) h

theorem keep_target
      (m : List Octet) (xs : List Octet) (o : Octet) (h : IsTrue (is_target o))
    : Equal Advance
        (advance (TargetWord m xs) o)
        (ContinueHead (TargetWord m (snoc Octet xs o))) =
  accepted_advance
    (is_target o)
    (TargetWord m (snoc Octet xs o))
    (λignored. expect_octet o sp (Version (RequestHead m xs) http11))
    h

theorem first_name
      (tag : HeadTag) (fs : List Field) (o : Octet) (h : IsTrue (is_tchar o))
    : Equal Advance
        (advance (FieldStart tag fs) o)
        (ContinueHead (NameWord tag fs (Cons Octet o (Nil Octet)))) =
  accepted_advance
    (is_tchar o)
    (NameWord tag fs (Cons Octet o (Nil Octet)))
    (λignored. expect_octet o cr (HeadEnd tag fs))
    h

theorem keep_name
      (tag : HeadTag) (fs : List Field) (xs : List Octet) (o : Octet) (h : IsTrue (is_tchar o))
    : Equal Advance
        (advance (NameWord tag fs xs) o)
        (ContinueHead (NameWord tag fs (snoc Octet xs o))) =
  accepted_advance
    (is_tchar o)
    (NameWord tag fs (snoc Octet xs o))
    (λignored. expect_octet o colon (ValueWord tag fs xs (Nil Octet)))
    h

theorem keep_value
      (tag : HeadTag)
      (fs : List Field)
      (name : List Octet)
      (xs : List Octet)
      (o : Octet)
      (h : IsTrue (is_value o))
    : Equal Advance
        (advance (ValueWord tag fs name xs) o)
        (ContinueHead (ValueWord tag fs name (snoc Octet xs o))) =
  accepted_advance
    (is_value o)
    (ValueWord tag fs name (snoc Octet xs o))
    (λignored.
      expect_octet
        o
        cr
        (AwaitLf (FieldStart tag (snoc Field fs (MkField name (trim_back (trim_front xs)))))))
    h

theorem scan_request_line
      (s : Nat)
      (m : List Octet)
      (t : List Octet)
      (fields_wire : List Octet)
      (rest : List Octet)
      (pm : token m)
      (pt : target_ok t)
    : Equal HeadScan
        (scan_exact
          s
          MethodStart
          (list_append
            Octet
            m
            (Cons
              Octet
              sp
              (list_append
                Octet
                t
                (Cons
                  Octet
                  sp
                  (list_append Octet http11 (Cons Octet cr (Cons Octet lf fields_wire)))))))
          rest)
        (scan_exact s (FieldStart (RequestHead m t) (Nil Field)) fields_wire rest) =
  let
    after_target =
      Cons Octet sp (list_append Octet http11 (Cons Octet cr (Cons Octet lf fields_wire)));
    after_method = Cons Octet sp (list_append Octet t after_target);
    start = scan_exact s MethodStart (list_append Octet m after_method) rest;
    target_start = scan_exact s (TargetStart m) (list_append Octet t after_target) rest;
    fields_start = scan_exact s (FieldStart (RequestHead m t) (Nil Field)) fields_wire rest
  in
    trans
      HeadScan
      start
      target_start
      fields_start
      (scan_nonempty
        MethodStart
        MethodWord
        is_tchar
        first_method
        keep_method
        s
        after_method
        rest
        m
        pm)
      (scan_nonempty
        (TargetStart m)
        (TargetWord m)
        is_target
        (first_target m)
        (keep_target m)
        s
        after_target
        rest
        t
        pt)

theorem false_of_not (b : Bool) : IsTrue (bool_not b) → Equal Bool b False =
  match b {
    True ↦ λh. absurd h;
    False ↦ λh. Proved
  }

theorem edge_not_ows (o : Octet) (h : IsTrue (is_value_edge o)) : Equal Bool (is_ows o) False =
  false_of_not (is_ows o) ((proof left for bool_and) (bool_not (is_ows o)) (value_visible o) h)

theorem or_from_left (a : Bool) : (b : Bool) → IsTrue a → IsTrue (bool_or a b) =
  match a {
    True ↦ λb. λh. Proved;
    False ↦ λb. λh. absurd h
  }

theorem canonical_value_octets (xs : List Octet) : value_ok xs → allowed_octets is_value xs =
  match xs {
    Nil ↦ λh. Proved;
    Cons o rest ↦
      λh.
        let
          tail_ok = bool_and (all_octets is_value rest) (last_value_edge o rest);
          edge = (proof left for bool_and) (is_value_edge o) tail_ok h;
          tail = (proof right for bool_and) (is_value_edge o) tail_ok h
        in
          (or_from_left (is_value_edge o) (is_ows o) edge,
            checked_octets
              is_value
              rest
              ((proof left for bool_and)
                (all_octets is_value rest)
                (last_value_edge o rest)
                tail))
  }

theorem trim_front_canonical
      (xs : List Octet)
    : value_ok xs → Equal (List Octet) (trim_front xs) xs =
  match xs {
    Nil ↦ λh. Proved;
    Cons o rest ↦
      λh.
        let
          keep = Cons Octet o rest;
          tail_ok = bool_and (all_octets is_value rest) (last_value_edge o rest);
          edge = (proof left for bool_and) (is_value_edge o) tail_ok h
        in
          cong
            Bool
            (List Octet)
            (is_ows o)
            False
            (λows. trim_if ows keep (λignored. trim_front rest))
            (edge_not_ows o edge)
  }

theorem trim_back_canonical_tail
      (xs : List Octet)
    : (o : Octet)
      → IsTrue (last_value_edge o xs)
      → Equal (List Octet) (trim_back (Cons Octet o xs)) (Cons Octet o xs) =
  match xs {
    Nil ↦
      λo.
        λedge.
          cong
            Bool
            (List Octet)
            (is_ows o)
            False
            (λows. trim_if ows (Cons Octet o (Nil Octet)) (λignored. Nil Octet))
            (edge_not_ows o edge);
    Cons p more ↦
      λo.
        λedge.
          cong
            (List Octet)
            (List Octet)
            (trim_back (Cons Octet p more))
            (Cons Octet p more)
            (trim_back_step o)
            (trim_back_canonical_tail more p edge)
  }

theorem trim_back_canonical
      (xs : List Octet)
    : value_ok xs → Equal (List Octet) (trim_back xs) xs =
  match xs {
    Nil ↦ λh. Proved;
    Cons o rest ↦
      λh.
        let both =
          (proof right for bool_and)
            (is_value_edge o)
            (bool_and (all_octets is_value rest) (last_value_edge o rest))
            h
        in
          trim_back_canonical_tail
            rest
            o
            ((proof right for bool_and)
              (all_octets is_value rest)
              (last_value_edge o rest)
              both)
  }

theorem trim_canonical
      (xs : List Octet) (h : value_ok xs)
    : Equal (List Octet) (trim_back (trim_front xs)) xs =
  trans
    (List Octet)
    (trim_back (trim_front xs))
    (trim_back xs)
    xs
    (cong (List Octet) (List Octet) (trim_front xs) xs trim_back (trim_front_canonical xs h))
    (trim_back_canonical xs h)

theorem scan_field
      (s : Nat)
      (tag : HeadTag)
      (fs : List Field)
      (name : List Octet)
      (value : List Octet)
      (tail : List Octet)
      (rest : List Octet)
      (pn : token name)
      (pv : value_ok value)
    : Equal HeadScan
        (scan_exact s (FieldStart tag fs) (render_field (MkField name value) tail) rest)
        (scan_exact s (FieldStart tag (snoc Field fs (MkField name value))) tail rest) =
  let
    after_val = Cons Octet cr (Cons Octet lf tail);
    val_wire = list_append Octet value after_val;
    after_name = Cons Octet colon (Cons Octet sp val_wire);
    value_scan = ValueWord tag fs name;
    before = scan_exact s (FieldStart tag fs) (list_append Octet name after_name) rest;
    after_n = scan_exact s (NameWord tag fs name) after_name rest;
    after_v = scan_exact s (value_scan (Cons Octet sp value)) after_val rest;
    done = scan_exact s (FieldStart tag (snoc Field fs (MkField name value))) tail rest
  in
    trans
      HeadScan
      before
      after_n
      done
      (scan_nonempty
        (FieldStart tag fs)
        (NameWord tag fs)
        is_tchar
        (first_name tag fs)
        (keep_name tag fs)
        s
        after_name
        rest
        name
        pn)
      (trans
        HeadScan
        after_n
        after_v
        done
        (scan_word
          value_scan
          is_value
          (keep_value tag fs name)
          s
          after_val
          rest
          value
          (Cons Octet sp (Nil Octet))
          (canonical_value_octets value pv))
        (cong
          (List Octet)
          HeadScan
          (trim_back (trim_front value))
          value
          (λv. scan_exact s (FieldStart tag (snoc Field fs (MkField name v))) tail rest)
          (trim_canonical value pv)))

theorem scan_one_field_head
      (s : Nat)
      (m : List Octet)
      (t : List Octet)
      (name : List Octet)
      (value : List Octet)
      (rest : List Octet)
      (pm : token m)
      (pt : target_ok t)
      (pn : token name)
      (pv : value_ok value)
    : Equal HeadScan
        (scan_exact
          s
          MethodStart
          (render_head
            (MkRequest m t (Cons Field (MkField name value) (Nil Field)) (Nil Octet)))
          rest)
        (ScannedHead (RequestHead m t) (Cons Field (MkField name value) (Nil Field)) rest) =
  let
    tag = RequestHead m t;
    fs = Cons Field (MkField name value) (Nil Field);
    end = Cons Octet cr (Cons Octet lf (Nil Octet));
    fields_wire = render_fields fs (Nil Octet);
    start = scan_exact s MethodStart (render_head (MkRequest m t fs (Nil Octet))) rest;
    fields_start = scan_exact s (FieldStart tag (Nil Field)) fields_wire rest;
    done = ScannedHead tag fs rest
  in
    trans
      HeadScan
      start
      fields_start
      done
      (scan_request_line s m t fields_wire rest pm pt)
      (scan_field s tag (Nil Field) name value end rest pn pv)

theorem absent_framing
      (framing : Framing)
    : Equal LengthDecl (observe_length framing) LengthNone → Equal Framing framing NoLength =
  match framing {
    NoLength ↦ λh. Proved;
    DecimalLength ds ↦ λh. absurd h;
    BadLength ↦ λh. absurd h
  }

pub theorem read_render_one_field
      (s : Nat)
      (bb : Nat)
      (method : List Octet)
      (target : List Octet)
      (name : List Octet)
      (value : List Octet)
      (rest : List Octet)
      (pm : token method)
      (pt : target_ok target)
      (pn : token name)
      (pv : value_ok value)
      (pl : Equal
        LengthDecl
        (declared_length (Cons Field (MkField name value) (Nil Field)))
        LengthNone)
    : Equal ReadOutcome
        (read_request
          (MkAllowance
            (add
              s
              (length
                Octet
                (render_head
                  (MkRequest
                    method
                    target
                    (Cons Field (MkField name value) (Nil Field))
                    (Nil Octet)))))
            bb)
          (list_append
            Octet
            (render_request
              (MkRequest
                method
                target
                (Cons Field (MkField name value) (Nil Field))
                (Nil Octet)))
            rest))
        (ReadRequest
          (MkRequest method target (Cons Field (MkField name value) (Nil Field)) (Nil Octet))
          rest) =
  let
    fs = Cons Field (MkField name value) (Nil Field);
    req = MkRequest method target fs (Nil Octet);
    head = render_head req;
    framing = classify_lengths False NoLength fs;
    done = ScannedHead (RequestHead method target) fs rest
  in
    trans
      ReadOutcome
      (finish_request bb (scan_exact s MethodStart head rest))
      (read_framed method target fs bb rest framing)
      (ReadRequest req rest)
      (cong
        HeadScan
        ReadOutcome
        (scan_exact s MethodStart head rest)
        done
        (finish_request bb)
        (scan_one_field_head s method target name value rest pm pt pn pv))
      (cong
        Framing
        ReadOutcome
        framing
        NoLength
        (read_framed method target fs bb rest)
        (absent_framing framing pl))

theorem scan_fields
      (s : Nat) (tag : HeadTag) (rest : List Octet) (fs : List Field)
    : (seen : List Field)
      → IsTrue (fields_ok fs)
      → Equal HeadScan
        (scan_exact s (FieldStart tag seen) (render_fields fs (Nil Octet)) rest)
        (ScannedHead tag (list_append Field seen fs) rest) =
  match fs {
    Nil ↦
      λseen.
        λok.
          cong
            (List Field)
            HeadScan
            seen
            (list_append Field seen (Nil Field))
            (λfields. ScannedHead tag fields rest)
            (sym
              (List Field)
              (list_append Field seen (Nil Field))
              seen
              ((proof right_unit for list_append) Field seen));
    Cons f tail ↦
      λseen.
        match f {
          MkField name value ↦
            λok.
              let
                field = MkField name value;
                name_good = word_ok is_tchar name;
                value_good = value_allowed value;
                tail_good = fields_ok tail;
                pn = (proof left for bool_and) name_good (bool_and value_good tail_good) ok;
                pv_pt = (proof right for bool_and) name_good (bool_and value_good tail_good) ok;
                pv = (proof left for bool_and) value_good tail_good pv_pt;
                pt = (proof right for bool_and) value_good tail_good pv_pt;
                seen_with = snoc Field seen field;
                remaining_wire = render_fields tail (Nil Octet);
                start =
                  scan_exact s (FieldStart tag seen) (render_field field remaining_wire) rest;
                advanced = scan_exact s (FieldStart tag seen_with) remaining_wire rest;
                scanned = ScannedHead tag (list_append Field seen_with tail) rest;
                done = ScannedHead tag (list_append Field seen (Cons Field field tail)) rest
              in
                trans
                  HeadScan
                  start
                  advanced
                  done
                  (scan_field s tag seen name value remaining_wire rest pn pv)
                  (trans
                    HeadScan
                    advanced
                    scanned
                    done
                    (scan_fields s tag rest tail seen_with pt)
                    (cong
                      (List Field)
                      HeadScan
                      (list_append Field seen_with tail)
                      (list_append Field seen (Cons Field field tail))
                      (λfields. ScannedHead tag fields rest)
                      ((proof assoc for list_append)
                        Field
                        seen
                        (Cons Field field (Nil Field))
                        tail)))
        }
  }

theorem scan_canonical_head
      (s : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
      (pm : token m)
      (pt : target_ok t)
      (pf : IsTrue (fields_ok fs))
    : Equal HeadScan
        (scan_exact s MethodStart (render_head (MkRequest m t fs body)) rest)
        (ScannedHead (RequestHead m t) fs rest) =
  let
    tag = RequestHead m t;
    fields_wire = render_fields fs (Nil Octet)
  in
    trans
      HeadScan
      (scan_exact s MethodStart (render_head (MkRequest m t fs body)) rest)
      (scan_exact s (FieldStart tag (Nil Field)) fields_wire rest)
      (ScannedHead tag fs rest)
      (scan_request_line s m t fields_wire rest pm pt)
      (scan_fields s tag rest fs (Nil Field) pf)

theorem sub_twice
      (a : Nat)
    : (cap : Nat) → (b : Nat) → Equal Nat (sub (sub cap a) b) (sub cap (add b a)) =
  match a {
    Zero ↦ λcap. λb. Refl;
    Suc k ↦
      λcap.
        λb.
          match cap {
            Zero ↦ (proof zero_left for sub) b;
            Suc c ↦ sub_twice k c b
          }
  }

theorem sub_zero_implies_leq
      (cap : Nat)
    : (a : Nat) → Equal Nat (sub cap a) Zero → IsTrue (leq_nat cap a) =
  match cap {
    Zero ↦ λa. λh. Proved;
    Suc c ↦
      λa.
        match a {
          Zero ↦ λh. absurd h;
          Suc k ↦ λh. sub_zero_implies_leq c k h
        }
  }

theorem sub_strip_suffix (a : Nat) (r : Nat) : Equal Nat (sub (add r a) a) r =
  match a {
    Zero ↦ Refl;
    Suc k ↦ sub_strip_suffix k r
  }

theorem sub_nonzero_leq
      (cap : Nat)
    : (a : Nat) → (r : Nat) → Equal Nat (sub cap a) (Suc r) → IsTrue (leq_nat a cap) =
  match cap {
    Zero ↦
      λa.
        λr.
          λh.
            absurd
              (trans
                Nat
                Zero
                (sub Zero a)
                (Suc r)
                (sym Nat (sub Zero a) Zero ((proof zero_left for sub) a))
                h);
    Suc c ↦
      λa.
        match a {
          Zero ↦ λr. λh. Proved;
          Suc k ↦ λr. λh. sub_nonzero_leq c k r h
        }
  }

theorem sub_mirror_positive
      (cap : Nat) (a : Nat) (r : Nat) (h : Equal Nat (sub cap a) (Suc r))
    : Equal Nat (sub cap (Suc r)) a =
  let
    without = sub cap a;
    sum = add (Suc r) a;
    eq =
      trans
        Nat
        sum
        (add without a)
        cap
        (cong Nat Nat (Suc r) without (λx. add x a) (sym Nat without (Suc r) h))
        ((proof add_cancel for sub) a cap (sub_nonzero_leq cap a r h))
  in
    trans
      Nat
      (sub cap (Suc r))
      (sub (add a (Suc r)) (Suc r))
      a
      (cong
        Nat
        Nat
        cap
        (add a (Suc r))
        (λx. sub x (Suc r))
        (trans
          Nat
          cap
          sum
          (add a (Suc r))
          (sym Nat sum cap eq)
          ((proof comm for add) (Suc r) a)))
      (sub_strip_suffix (Suc r) a)

theorem spend_nines_exact
      (a : Nat)
    : (room : Nat) → Equal Nat (spend_nines room a) (sub room (mul n9 a)) =
  match a {
    Zero ↦ λroom. Refl;
    Suc k ↦
      λroom.
        match room {
          Zero ↦
            sym
              Nat
              (sub Zero (mul n9 (Suc k)))
              Zero
              ((proof zero_left for sub) (mul n9 (Suc k)));
          Suc r ↦
            trans
              Nat
              (spend_nines (sub r n8) k)
              (sub (sub (Suc r) n9) (mul n9 k))
              (sub (Suc r) (mul n9 (Suc k)))
              (spend_nines_exact k (sub r n8))
              (sub_twice n9 (Suc r) (mul n9 k))
        }
  }

fn decimal_shift (n : Nat) : Nat = add (mul n9 n) n

fn decimal_step (acc : Nat) (o : Octet) : Nat = add (decimal_shift acc) (digit_nat o)

theorem decimal_step_grows (acc : Nat) (o : Octet) : IsTrue (leq_nat acc (decimal_step acc o)) =
  let tens =
    add (mul n9 acc) acc
  in
    (proof trans for leq_nat)
      acc
      tens
      (decimal_step acc o)
      (leq_nat_add_right_bound (mul n9 acc) acc)
      (leq_nat_add_left_bound tens (digit_nat o))

theorem cap_step_exact
      (cap : Nat) (a : Nat) (o : Octet) (r : Nat) (h : Equal Nat (sub cap a) (Suc r))
    : Equal Nat (capped_step cap (Suc r) o) (sub cap (decimal_step a o)) =
  let
    room = Suc r;
    digit = digit_nat o;
    shift = mul n9 a;
    estimate = sub cap room;
    mid = sub (spend_nines room a) digit;
    spent = sub (sub room shift) digit;
    unshifted = sub (sub cap (add shift a)) digit
  in
    trans
      Nat
      (capped_step cap room o)
      mid
      (sub cap (decimal_step a o))
      (cong
        Nat
        Nat
        estimate
        a
        (λx. sub (spend_nines room x) digit)
        (sub_mirror_positive cap a r h))
      (trans
        Nat
        mid
        spent
        (sub cap (decimal_step a o))
        (cong
          Nat
          Nat
          (spend_nines room a)
          (sub room shift)
          (λx. sub x digit)
          (spend_nines_exact a room))
        (trans
          Nat
          spent
          unshifted
          (sub cap (decimal_step a o))
          (trans
            Nat
            spent
            (sub (sub (sub cap a) shift) digit)
            unshifted
            (cong
              Nat
              Nat
              room
              (sub cap a)
              (λx. sub (sub x shift) digit)
              (sym Nat (sub cap a) room h))
            (cong
              Nat
              Nat
              (sub (sub cap a) shift)
              (sub cap (add shift a))
              (λx. sub x digit)
              (sub_twice a cap shift)))
          (trans
            Nat
            unshifted
            (sub cap (add digit (add shift a)))
            (sub cap (decimal_step a o))
            (sub_twice (add shift a) cap digit)
            (cong
              Nat
              Nat
              (add digit (add shift a))
              (decimal_step a o)
              (sub cap)
              ((proof comm for add) digit (add shift a))))))

theorem capped_empty
      (room : Nat) (cap : Nat)
    : Equal Nat (capped_decimal cap room (Nil Octet)) room =
  match room {
    Zero ↦ Proved;
    Suc r ↦ Refl
  }

theorem capped_cons_exact
      (cap : Nat)
      (a : Nat)
      (o : Octet)
      (rest : List Octet)
      (ih : Equal
        Nat
        (capped_decimal cap (sub cap (decimal_step a o)) rest)
        (sub cap (full_decimal (decimal_step a o) rest)))
      (room : Nat)
    : Equal Nat (sub cap a) room
      → Equal Nat
        (capped_decimal cap room (Cons Octet o rest))
        (sub cap (full_decimal a (Cons Octet o rest))) =
  match room {
    Zero ↦
      λh.
        let
          b = decimal_step a o;
          vanishes =
            (proof saturates for sub)
              cap
              b
              ((proof trans for leq_nat)
                cap
                a
                b
                (sub_zero_implies_leq cap a h)
                (decimal_step_grows a o));
          cap_b = sub cap b
        in
          trans
            Nat
            Zero
            (capped_decimal cap cap_b rest)
            (sub cap (full_decimal b rest))
            (cong
              Nat
              Nat
              Zero
              cap_b
              (λx. capped_decimal cap x rest)
              (sym Nat cap_b Zero vanishes))
            ih;
    Suc r ↦
      λh.
        let
          b = decimal_step a o;
          initial = capped_step cap (Suc r) o;
          cap_b = sub cap b
        in
          trans
            Nat
            (capped_decimal cap initial rest)
            (capped_decimal cap cap_b rest)
            (sub cap (full_decimal b rest))
            (cong
              Nat
              Nat
              initial
              cap_b
              (λx. capped_decimal cap x rest)
              (cap_step_exact cap a o r h))
            ih
  }

theorem capped_decimal_exact
      (digits : List Octet)
    : (cap : Nat)
      → (a : Nat)
      → Equal Nat (capped_decimal cap (sub cap a) digits) (sub cap (full_decimal a digits)) =
  match digits {
    Nil ↦ λcap. λa. capped_empty (sub cap a) cap;
    Cons o rest ↦
      λcap.
        λa.
          capped_cons_exact
            cap
            a
            o
            rest
            (capped_decimal_exact rest cap (decimal_step a o))
            (sub cap a)
            Refl
  }

fn finish_split (m : List Octet) (t : List Octet) (fs : List Field) (p : Split) : ReadOutcome =
  match p {
    SplitShort ↦ ReadIncomplete;
    SplitDone body after ↦ ReadRequest (MkRequest m t fs body) after
  }

fn read_sized
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (limit : Nat)
      (rest : List Octet)
      (room : Nat)
    : ReadOutcome =
  match room {
    Zero ↦ ReadRefused RefusedBodyTooLarge;
    Suc r ↦ finish_split m t fs (split_exact (sub limit r) rest)
  }

fn read_count
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (limit : Nat)
      (rest : List Octet)
      (n : Nat)
    : ReadOutcome =
  read_sized m t fs limit rest (sub (Suc limit) n)

theorem sub_positive
      (cap : Nat)
    : (n : Nat) → IsTrue (leq_nat n cap) → Equal Nat (sub (Suc cap) n) (Suc (sub cap n)) =
  match cap {
    Zero ↦
      λn.
        match n {
          Zero ↦ λh. Proved;
          Suc k ↦ λh. absurd h
        };
    Suc b ↦
      λn.
        match n {
          Zero ↦ λh. Refl;
          Suc k ↦ λh. sub_positive b k h
        }
  }

theorem read_count_fits
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (limit : Nat)
      (rest : List Octet)
      (n : Nat)
      (fits : IsTrue (leq_nat n limit))
    : Equal ReadOutcome
        (read_count m t fs limit rest n)
        (finish_split m t fs (split_exact n rest)) =
  let
    room = Suc (sub limit n);
    f = read_sized m t fs limit rest;
    count = sub limit (sub limit n)
  in
    trans
      ReadOutcome
      (read_count m t fs limit rest n)
      (f room)
      (finish_split m t fs (split_exact n rest))
      (cong Nat ReadOutcome (sub (Suc limit) n) room f (sub_positive limit n fits))
      (cong
        Nat
        ReadOutcome
        count
        n
        (λx. finish_split m t fs (split_exact x rest))
        (sub_mirror_positive (Suc limit) n (sub limit n) (sub_positive limit n fits)))

fn read_observed
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (limit : Nat)
      (rest : List Octet)
      (decl : LengthDecl)
    : ReadOutcome =
  match decl {
    LengthBad ↦ ReadRefused RefusedMalformed;
    LengthNone ↦ ReadRequest (MkRequest m t fs (Nil Octet)) rest;
    LengthIs n ↦ read_count m t fs limit rest n
  }

theorem outcome_refl (x : ReadOutcome) : Equal ReadOutcome x x = Refl

theorem read_framed_exact
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (limit : Nat)
      (rest : List Octet)
      (framing : Framing)
    : Equal ReadOutcome
        (read_framed m t fs limit rest framing)
        (read_observed m t fs limit rest (observe_length framing)) =
  match framing {
    NoLength ↦ outcome_refl (ReadRequest (MkRequest m t fs (Nil Octet)) rest);
    BadLength ↦ outcome_refl (ReadRefused RefusedMalformed);
    DecimalLength digits ↦
      cong
        Nat
        ReadOutcome
        (capped_decimal (Suc limit) (Suc limit) digits)
        (sub (Suc limit) (full_decimal Zero digits))
        (read_sized m t fs limit rest)
        (capped_decimal_exact digits (Suc limit) Zero)
  }

theorem append_cons_wire
      (o : Octet)
      (left : List Octet)
      (right : List Octet)
      (rest : List Octet)
      (h : Equal (List Octet) (list_append Octet left rest) right)
    : Equal (List Octet) (list_append Octet (Cons Octet o left) rest) (Cons Octet o right) =
  cong (List Octet) (List Octet) (list_append Octet left rest) right (Cons Octet o) h

theorem append_list_wire
      (xs : List Octet)
      (left : List Octet)
      (right : List Octet)
      (rest : List Octet)
      (h : Equal (List Octet) (list_append Octet left rest) right)
    : Equal
        (List Octet)
        (list_append Octet (list_append Octet xs left) rest)
        (list_append Octet xs right) =
  trans
    (List Octet)
    (list_append Octet (list_append Octet xs left) rest)
    (list_append Octet xs (list_append Octet left rest))
    (list_append Octet xs right)
    ((proof assoc for list_append) Octet xs left rest)
    (cong
      (List Octet)
      (List Octet)
      (list_append Octet left rest)
      right
      (list_append Octet xs)
      h)

theorem append_field_wire
      (f : Field)
      (left : List Octet)
      (right : List Octet)
      (rest : List Octet)
      (h : Equal (List Octet) (list_append Octet left rest) right)
    : Equal (List Octet) (list_append Octet (render_field f left) rest) (render_field f right) =
  match f {
    MkField n v ↦
      let
        end_left = Cons Octet cr (Cons Octet lf left);
        end_right = Cons Octet cr (Cons Octet lf right);
        val_left = list_append Octet v end_left;
        val_right = list_append Octet v end_right;
        padded_left = Cons Octet sp val_left;
        padded_right = Cons Octet sp val_right
      in
        append_list_wire
          n
          (Cons Octet colon padded_left)
          (Cons Octet colon padded_right)
          rest
          (append_cons_wire
            colon
            padded_left
            padded_right
            rest
            (append_cons_wire
              sp
              val_left
              val_right
              rest
              (append_list_wire
                v
                end_left
                end_right
                rest
                (append_cons_wire
                  cr
                  (Cons Octet lf left)
                  (Cons Octet lf right)
                  rest
                  (append_cons_wire lf left right rest h)))))
  }

theorem append_fields_wire
      (fs : List Field) (tail : List Octet) (rest : List Octet)
    : Equal
        (List Octet)
        (list_append Octet (render_fields fs tail) rest)
        (render_fields fs (list_append Octet tail rest)) =
  match fs {
    Nil ↦ Refl;
    Cons f later ↦
      append_field_wire
        f
        (render_fields later tail)
        (render_fields later (list_append Octet tail rest))
        rest
        (append_fields_wire later tail rest)
  }

theorem append_request_wire
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (tail : List Octet)
      (rest : List Octet)
    : Equal
        (List Octet)
        (list_append Octet (render_through m t fs tail) rest)
        (render_through m t fs (list_append Octet tail rest)) =
  let
    p = render_fields fs tail;
    q = render_fields fs (list_append Octet tail rest);
    crlf_p = Cons Octet cr (Cons Octet lf p);
    crlf_q = Cons Octet cr (Cons Octet lf q);
    ver_p = list_append Octet http11 crlf_p;
    ver_q = list_append Octet http11 crlf_q;
    tar_p = list_append Octet t (Cons Octet sp ver_p);
    tar_q = list_append Octet t (Cons Octet sp ver_q)
  in
    append_list_wire
      m
      (Cons Octet sp tar_p)
      (Cons Octet sp tar_q)
      rest
      (append_cons_wire
        sp
        tar_p
        tar_q
        rest
        (append_list_wire
          t
          (Cons Octet sp ver_p)
          (Cons Octet sp ver_q)
          rest
          (append_cons_wire
            sp
            ver_p
            ver_q
            rest
            (append_list_wire
              http11
              crlf_p
              crlf_q
              rest
              (append_cons_wire
                cr
                (Cons Octet lf p)
                (Cons Octet lf q)
                rest
                (append_cons_wire lf p q rest (append_fields_wire fs tail rest)))))))

theorem request_wire_parts
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
    : Equal
        (List Octet)
        (list_append Octet (render_request (MkRequest m t fs body)) rest)
        (list_append
          Octet
          (render_head (MkRequest m t fs body))
          (list_append Octet body rest)) =
  let
    after = list_append Octet body rest;
    head = render_head (MkRequest m t fs body)
  in
    trans
      (List Octet)
      (list_append Octet (render_through m t fs body) rest)
      (render_through m t fs after)
      (list_append Octet head after)
      (append_request_wire m t fs body rest)
      (sym
        (List Octet)
        (list_append Octet head after)
        (render_through m t fs after)
        (append_request_wire m t fs (Nil Octet) after))

theorem headed_request
      (s : Nat)
      (bb : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          (list_append Octet (render_head (MkRequest m t fs body)) rest))
        (read_observed m t fs bb rest (declared_length fs)) =
  let
    head = render_head (MkRequest m t fs body);
    raw = classify_lengths False NoLength fs;
    scanned = ScannedHead (RequestHead m t) fs rest
  in
    trans
      ReadOutcome
      (finish_request bb (scan_exact s MethodStart head rest))
      (read_framed m t fs bb rest raw)
      (read_observed m t fs bb rest (observe_length raw))
      (cong
        HeadScan
        ReadOutcome
        (scan_exact s MethodStart head rest)
        scanned
        (finish_request bb)
        (scan_canonical_head s m t fs body rest ok.1 ok.2.1 ok.2.2.1))
      (read_framed_exact m t fs bb rest raw)

theorem read_observed_roundtrip
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
      (bb : Nat)
      (fits : IsTrue (leq_nat (length Octet body) bb))
      (decl : LengthDecl)
    : body_agrees decl body
      → Equal ReadOutcome
        (read_observed m t fs bb (list_append Octet body rest) decl)
        (ReadRequest (MkRequest m t fs body) rest) =
  match decl {
    LengthBad ↦ λp. absurd p;
    LengthNone ↦
      λp.
        let
          after = list_append Octet body rest;
          empty = Nil Octet;
          req = MkRequest m t fs empty
        in
          trans
            ReadOutcome
            (ReadRequest req after)
            (ReadRequest req rest)
            (ReadRequest (MkRequest m t fs body) rest)
            (cong
              (List Octet)
              ReadOutcome
              body
              empty
              (λxs. ReadRequest req (list_append Octet xs rest))
              p)
            (cong
              (List Octet)
              ReadOutcome
              empty
              body
              (λxs. ReadRequest (MkRequest m t fs xs) rest)
              (sym (List Octet) body empty p));
    LengthIs n ↦
      λp.
        let
          after = list_append Octet body rest;
          size = length Octet body;
          f = finish_split m t fs;
          done = ReadRequest (MkRequest m t fs body) rest
        in
          trans
            ReadOutcome
            (read_count m t fs bb after n)
            (read_count m t fs bb after size)
            done
            (cong Nat ReadOutcome n size (read_count m t fs bb after) (sym Nat size n p))
            (trans
              ReadOutcome
              (read_count m t fs bb after size)
              (f (split_exact size after))
              done
              (read_count_fits m t fs bb after size fits)
              (cong
                Split
                ReadOutcome
                (split_exact size after)
                (SplitDone body rest)
                f
                (split_body_append body rest)))
  }

theorem read_observed_oversize
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
      (bb : Nat)
      (too_large : IsTrue (lt_nat bb (length Octet body)))
      (decl : LengthDecl)
    : body_agrees decl body
      → Equal ReadOutcome
        (read_observed m t fs bb rest decl)
        (ReadRefused RefusedBodyTooLarge) =
  match decl {
    LengthBad ↦ λp. absurd p;
    LengthNone ↦
      λp.
        let size =
          length Octet body
        in
          absurd
            ((proof zero_right_absurd for lt_nat)
              bb
              (trans
                Bool
                (lt_nat bb Zero)
                (lt_nat bb size)
                True
                (cong
                  Nat
                  Bool
                  Zero
                  size
                  (lt_nat bb)
                  (cong
                    (List Octet)
                    Nat
                    (Nil Octet)
                    body
                    (length Octet)
                    (sym (List Octet) body (Nil Octet) p)))
                too_large));
    LengthIs n ↦
      λp.
        let
          size = length Octet body;
          f = read_sized m t fs bb rest;
          cap = Suc bb;
          too_large_bound = (proof to_leq_suc for lt_nat) bb size too_large
        in
          trans
            ReadOutcome
            (read_count m t fs bb rest n)
            (read_count m t fs bb rest size)
            (ReadRefused RefusedBodyTooLarge)
            (cong Nat ReadOutcome n size (read_count m t fs bb rest) (sym Nat size n p))
            (cong
              Nat
              ReadOutcome
              (sub cap size)
              Zero
              f
              ((proof saturates for sub) cap size too_large_bound))
  }

pub theorem read_render_request
      (s : Nat)
      (bb : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          (list_append Octet (render_request (MkRequest m t fs body)) rest))
        (ReadRequest (MkRequest m t fs body) rest) =
  let
    r = MkRequest m t fs body;
    head = render_head r;
    allowance = MkAllowance (add s (length Octet head)) bb;
    after = list_append Octet body rest;
    joined = list_append Octet head after;
    end = ReadRequest r rest
  in
    trans
      ReadOutcome
      (read_request allowance (list_append Octet (render_request r) rest))
      (read_request allowance joined)
      end
      (cong
        (List Octet)
        ReadOutcome
        (list_append Octet (render_request r) rest)
        joined
        (read_request allowance)
        (request_wire_parts m t fs body rest))
      (trans
        ReadOutcome
        (read_request allowance joined)
        (read_observed m t fs bb after (declared_length fs))
        end
        (headed_request s bb m t fs body after ok)
        (read_observed_roundtrip m t fs body rest bb fits (declared_length fs) ok.2.2.2))

pub theorem read_body_over_allowance
      (s : Nat)
      (bb : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (too_large : Equal Bool (lt_nat bb (length Octet body)) True)
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          (list_append Octet (render_head (MkRequest m t fs body)) rest))
        (ReadRefused RefusedBodyTooLarge) =
  let
    head = render_head (MkRequest m t fs body);
    allowance = MkAllowance (add s (length Octet head)) bb
  in
    trans
      ReadOutcome
      (read_request allowance (list_append Octet head rest))
      (read_observed m t fs bb rest (declared_length fs))
      (ReadRefused RefusedBodyTooLarge)
      (headed_request s bb m t fs body rest ok)
      (read_observed_oversize m t fs body rest bb too_large (declared_length fs) ok.2.2.2)

data CutKind : Type where {
  CutInput : CutKind;
  CutAllowance : CutKind
}

fn cut_budget (kind : CutKind) (room : Nat) (pre : List Octet) : HeadBudget =
  match kind {
    CutInput ↦ LimitedHead room;
    CutAllowance ↦ LimitedHead (length Octet pre)
  }

fn cut_input (kind : CutKind) (pre : List Octet) (rest : List Octet) : List Octet =
  match kind {
    CutInput ↦ pre;
    CutAllowance ↦ list_append Octet pre rest
  }

fn cut_stop (kind : CutKind) : HeadScan =
  match kind {
    CutInput ↦ ShortHead;
    CutAllowance ↦ RefusedHead RefusedHeadTooLarge
  }

fn cut_scan
      (kind : CutKind) (room : Nat) (pre : List Octet) (ph : Phase) (rest : List Octet)
    : HeadScan =
  scan (cut_budget kind room pre) ph (cut_input kind pre rest)

fn cut_advance
      (kind : CutKind) (room : Nat) (pre : List Octet) (rest : List Octet) (a : Advance)
    : HeadScan =
  dispatch_head a (cut_input kind pre rest) (λnext. cut_scan kind room pre next rest)

theorem cut_nil
      (kind : CutKind) (room : Nat) (ph : Phase) (rest : List Octet)
    : Equal HeadScan (cut_scan kind (Suc room) (Nil Octet) ph rest) (cut_stop kind) =
  match kind {
    CutInput ↦ Proved;
    CutAllowance ↦ Proved
  }

theorem cut_cons
      (kind : CutKind)
      (room : Nat)
      (x : Octet)
      (pre : List Octet)
      (ph : Phase)
      (rest : List Octet)
    : Equal HeadScan
        (cut_scan kind (Suc room) (Cons Octet x pre) ph rest)
        (cut_advance kind room pre rest (advance ph x)) =
  match kind {
    CutInput ↦ Refl;
    CutAllowance ↦ Refl
  }

fn full_cut_scan
      (room : Nat) (pre : List Octet) (o : Octet) (post : List Octet) (ph : Phase)
    : HeadScan =
  scan (LimitedHead room) ph (list_append Octet pre (Cons Octet o post))

theorem cut_dispatch
      (room : Nat)
      (kind : CutKind)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (rest : List Octet)
      (tag : HeadTag)
      (fs : List Field)
      (body : List Octet)
      (goal : ReadOutcome)
      (bb : Nat)
      (on_finish : (h : HeadTag)
        → (fields : List Field)
        → Equal
        HeadScan
        (ScannedHead h fields (list_append Octet pre (Cons Octet o post)))
        (ScannedHead tag fs body)
        → Equal
        ReadOutcome
        (finish_request bb (ScannedHead h fields (cut_input kind pre rest)))
        goal)
      (on_continue : (next : Phase)
        → Equal
        HeadScan
        (full_cut_scan room pre o post next)
        (ScannedHead tag fs body)
        → Equal
        ReadOutcome
        (finish_request bb (cut_scan kind room pre next rest))
        goal)
      (a : Advance)
    : Equal HeadScan
        (dispatch_head
          a
          (list_append Octet pre (Cons Octet o post))
          (full_cut_scan room pre o post))
        (ScannedHead tag fs body)
      → Equal ReadOutcome (finish_request bb (cut_advance kind room pre rest a)) goal =
  match a {
    BadHead ↦ λh. absurd h;
    FinishHead h fields ↦ on_finish h fields;
    ContinueHead next ↦ on_continue next
  }

theorem cut_from_complete
      (pre : List Octet)
    : (kind : CutKind)
      → (o : Octet)
      → (post : List Octet)
      → (rest : List Octet)
      → (tag : HeadTag)
      → (fs : List Field)
      → (body : List Octet)
      → (goal : ReadOutcome)
      → (bb : Nat)
      → Equal ReadOutcome (finish_request bb (cut_stop kind)) goal
      → ((tail : List Octet)
          → (h : HeadTag)
          → (fields : List Field)
          → Equal
          HeadScan
          (ScannedHead h fields (list_append Octet tail (Cons Octet o post)))
          (ScannedHead tag fs body)
          → Equal
          ReadOutcome
          (finish_request bb (ScannedHead h fields (cut_input kind tail rest)))
          goal)
      → (ph : Phase)
      → (room : Nat)
      → Equal HeadScan (full_cut_scan room pre o post ph) (ScannedHead tag fs body)
      → Equal ReadOutcome (finish_request bb (cut_scan kind room pre ph rest)) goal =
  match pre {
    Nil ↦
      λkind.
        λo.
          λpost.
            λrest.
              λtag.
                λfs.
                  λbody.
                    λgoal.
                      λbb.
                        λon_stop.
                          λon_finish.
                            λph.
                              λroom.
                                match room {
                                  Zero ↦ λknown. absurd known;
                                  Suc r ↦
                                    λknown.
                                      let stopped =
                                        cut_scan kind (Suc r) (Nil Octet) ph rest
                                      in
                                        trans
                                          ReadOutcome
                                          (finish_request bb stopped)
                                          (finish_request bb (cut_stop kind))
                                          goal
                                          (cong
                                            HeadScan
                                            ReadOutcome
                                            stopped
                                            (cut_stop kind)
                                            (finish_request bb)
                                            (cut_nil kind r ph rest))
                                          on_stop
                                };
    Cons x tail ↦
      λkind.
        λo.
          λpost.
            λrest.
              λtag.
                λfs.
                  λbody.
                    λgoal.
                      λbb.
                        λon_stop.
                          λon_finish.
                            λph.
                              λroom.
                                match room {
                                  Zero ↦ λknown. absurd known;
                                  Suc r ↦
                                    λknown.
                                      let
                                        first =
                                          cut_scan kind (Suc r) (Cons Octet x tail) ph rest;
                                        advanced = cut_advance kind r tail rest (advance ph x)
                                      in
                                        trans
                                          ReadOutcome
                                          (finish_request bb first)
                                          (finish_request bb advanced)
                                          goal
                                          (cong
                                            HeadScan
                                            ReadOutcome
                                            first
                                            advanced
                                            (finish_request bb)
                                            (cut_cons kind r x tail ph rest))
                                          (cut_dispatch
                                            r
                                            kind
                                            tail
                                            o
                                            post
                                            rest
                                            tag
                                            fs
                                            body
                                            goal
                                            bb
                                            (on_finish tail)
                                            (λphase.
                                              cut_from_complete
                                                tail
                                                kind
                                                o
                                                post
                                                rest
                                                tag
                                                fs
                                                body
                                                goal
                                                bb
                                                on_stop
                                                on_finish
                                                phase
                                                r)
                                            (advance ph x)
                                            known)
                                }
  }

fn head_rest (h : HeadScan) : List Octet =
  match h {
    ScannedHead tag fs rest ↦ rest;
    ShortHead ↦ Nil Octet;
    RefusedHead why ↦ Nil Octet
  }

theorem strict_append_not_empty
      (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (Nil Octet) → Bottom =
  match pre {
    Nil ↦ λh. h;
    Cons x xs ↦ λh. h
  }

theorem no_early_head_end
      (o : Octet)
      (post : List Octet)
      (tag : HeadTag)
      (fs : List Field)
      (bb : Nat)
      (rest : List Octet)
      (tail : List Octet)
      (h : HeadTag)
      (fields : List Field)
      (known : Equal
        HeadScan
        (ScannedHead h fields (list_append Octet tail (Cons Octet o post)))
        (ScannedHead tag fs (Nil Octet)))
    : Equal ReadOutcome
        (finish_request bb (ScannedHead h fields (list_append Octet tail rest)))
        (ReadRefused RefusedHeadTooLarge) =
  let suffix =
    list_append Octet tail (Cons Octet o post)
  in
    absurd
      (strict_append_not_empty
        tail
        o
        post
        (cong
          HeadScan
          (List Octet)
          (ScannedHead h fields suffix)
          (ScannedHead tag fs (Nil Octet))
          head_rest
          known))

fn probe_full (s : Nat) (xs : List Octet) : HeadScan =
  scan (LimitedHead (add s (length Octet xs))) MethodStart xs

theorem cut_complete
      (s : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (split : Equal
        (List Octet)
        (list_append Octet pre (Cons Octet o post))
        (render_head (MkRequest m t fs body)))
    : Equal HeadScan
        (full_cut_scan
          (add s (length Octet (list_append Octet pre (Cons Octet o post))))
          pre
          o
          post
          MethodStart)
        (ScannedHead (RequestHead m t) fs (Nil Octet)) =
  let
    wire = list_append Octet pre (Cons Octet o post);
    head = render_head (MkRequest m t fs body);
    empty = Nil Octet;
    probe = probe_full s;
    done = ScannedHead (RequestHead m t) fs empty
  in
    trans
      HeadScan
      (probe wire)
      (probe head)
      done
      (cong (List Octet) HeadScan wire head probe split)
      (trans
        HeadScan
        (probe head)
        (scan_exact s MethodStart head empty)
        done
        (cong
          (List Octet)
          HeadScan
          head
          (list_append Octet head empty)
          (scan (LimitedHead (add s (length Octet head))) MethodStart)
          (sym (List Octet) (list_append Octet head empty) head (append_nil head)))
        (scan_canonical_head s m t fs body empty ok.1 ok.2.1 ok.2.2.1))

fn with_remainder (rest : List Octet) (head : HeadScan) : HeadScan =
  match head {
    ScannedHead tag fs original ↦ ScannedHead tag fs rest;
    ShortHead ↦ ShortHead;
    RefusedHead why ↦ RefusedHead why
  }

theorem split_strict
      (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal Split
        (split_exact (length Octet (list_append Octet pre (Cons Octet o post))) pre)
        SplitShort =
  match pre {
    Nil ↦ Proved;
    Cons x tail ↦
      let n =
        length Octet (list_append Octet tail (Cons Octet o post))
      in
        cong
          Split
          Split
          (split_exact n tail)
          SplitShort
          (split_cons x)
          (split_strict tail o post)
  }

theorem read_partial_body
      (bb : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (fits : IsTrue (leq_nat (length Octet body) bb))
      (split : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) body)
      (decl : LengthDecl)
    : body_agrees decl body
      → Equal ReadOutcome (read_observed m t fs bb pre decl) ReadIncomplete =
  match decl {
    LengthBad ↦ λp. absurd p;
    LengthNone ↦
      λp.
        absurd
          (strict_append_not_empty
            pre
            o
            post
            (trans
              (List Octet)
              (list_append Octet pre (Cons Octet o post))
              body
              (Nil Octet)
              split
              p));
    LengthIs n ↦
      λp.
        let
          size = length Octet body;
          wire = list_append Octet pre (Cons Octet o post);
          total = length Octet wire;
          f = finish_split m t fs
        in
          trans
            ReadOutcome
            (read_count m t fs bb pre n)
            (read_count m t fs bb pre size)
            ReadIncomplete
            (cong Nat ReadOutcome n size (read_count m t fs bb pre) (sym Nat size n p))
            (trans
              ReadOutcome
              (read_count m t fs bb pre size)
              (f (split_exact size pre))
              ReadIncomplete
              (read_count_fits m t fs bb pre size fits)
              (cong
                Split
                ReadOutcome
                (split_exact size pre)
                SplitShort
                f
                (trans
                  Split
                  (split_exact size pre)
                  (split_exact total pre)
                  SplitShort
                  (cong
                    (List Octet)
                    Split
                    body
                    wire
                    (λxs. split_exact (length Octet xs) pre)
                    (sym (List Octet) wire body split))
                  (split_strict pre o post))))
  }

theorem partial_at_body
      (bb : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (o : Octet)
      (post : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : IsTrue (leq_nat (length Octet body) bb))
      (pre : List Octet)
      (tag : HeadTag)
      (fields : List Field)
      (known : Equal
        HeadScan
        (ScannedHead tag fields (list_append Octet pre (Cons Octet o post)))
        (ScannedHead (RequestHead m t) fs body))
    : Equal ReadOutcome (finish_request bb (ScannedHead tag fields pre)) ReadIncomplete =
  let
    wire = list_append Octet pre (Cons Octet o post);
    first = ScannedHead tag fields wire;
    done = ScannedHead (RequestHead m t) fs body;
    current = read_framed m t fs bb pre (classify_lengths False NoLength fs);
    observed = read_observed m t fs bb pre (declared_length fs)
  in
    trans
      ReadOutcome
      (finish_request bb (ScannedHead tag fields pre))
      current
      ReadIncomplete
      (cong
        HeadScan
        ReadOutcome
        first
        done
        (λhead. finish_request bb (with_remainder pre head))
        known)
      (trans
        ReadOutcome
        current
        observed
        ReadIncomplete
        (read_framed_exact m t fs bb pre (classify_lengths False NoLength fs))
        (read_partial_body
          bb
          m
          t
          fs
          body
          pre
          o
          post
          fits
          (cong HeadScan (List Octet) first done head_rest known)
          (declared_length fs)
          ok.2.2.2))

theorem scan_whole_request
      (s : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (split : Equal
        (List Octet)
        (list_append Octet pre (Cons Octet o post))
        (render_request (MkRequest m t fs body)))
    : Equal HeadScan
        (full_cut_scan
          (add s (length Octet (render_head (MkRequest m t fs body))))
          pre
          o
          post
          MethodStart)
        (ScannedHead (RequestHead m t) fs body) =
  let
    req = MkRequest m t fs body;
    wire = list_append Octet pre (Cons Octet o post);
    joined = list_append Octet (render_head req) body;
    run = scan (LimitedHead (add s (length Octet (render_head req)))) MethodStart;
    done = ScannedHead (RequestHead m t) fs body
  in
    trans
      HeadScan
      (run wire)
      (run joined)
      done
      (cong
        (List Octet)
        HeadScan
        wire
        joined
        run
        (trans
          (List Octet)
          wire
          (render_request req)
          joined
          split
          (sym
            (List Octet)
            joined
            (render_request req)
            (append_request_wire m t fs (Nil Octet) body))))
      (scan_canonical_head s m t fs body body ok.1 ok.2.1 ok.2.2.1)

pub theorem read_render_incomplete_prefix
      (s : Nat)
      (bb : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (fits : Equal Bool (leq_nat (length Octet body) bb) True)
      (split : Equal
        (List Octet)
        (list_append Octet pre (Cons Octet o post))
        (render_request (MkRequest m t fs body)))
    : Equal ReadOutcome
        (read_request
          (MkAllowance (add s (length Octet (render_head (MkRequest m t fs body)))) bb)
          pre)
        ReadIncomplete =
  let
    tag = RequestHead m t;
    room = add s (length Octet (render_head (MkRequest m t fs body)))
  in
    cut_from_complete
      pre
      CutInput
      o
      post
      (Nil Octet)
      tag
      fs
      body
      ReadIncomplete
      bb
      (outcome_refl ReadIncomplete)
      (partial_at_body bb m t fs body o post ok fits)
      MethodStart
      room
      (scan_whole_request s m t fs body ok pre o post split)

theorem read_head_cut
      (bb : Nat)
      (m : List Octet)
      (t : List Octet)
      (fs : List Field)
      (body : List Octet)
      (pre : List Octet)
      (o : Octet)
      (post : List Octet)
      (rest : List Octet)
      (ok : request_ok (MkRequest m t fs body))
      (split : Equal
        (List Octet)
        (list_append Octet pre (Cons Octet o post))
        (render_head (MkRequest m t fs body)))
    : Equal ReadOutcome
        (read_request (MkAllowance (length Octet pre) bb) (list_append Octet pre rest))
        (ReadRefused RefusedHeadTooLarge) =
  let
    tag = RequestHead m t;
    room = add Zero (length Octet (list_append Octet pre (Cons Octet o post)));
    refuse = ReadRefused RefusedHeadTooLarge
  in
    cut_from_complete
      pre
      CutAllowance
      o
      post
      rest
      tag
      fs
      (Nil Octet)
      refuse
      bb
      (outcome_refl refuse)
      (no_early_head_end o post tag fs bb rest)
      MethodStart
      room
      (cut_complete Zero m t fs body pre o post ok split)

pub theorem read_head_over_allowance
      (bb : Nat) (r : Request)
    : (pre : List Octet)
      → (o : Octet)
      → (post : List Octet)
      → (rest : List Octet)
      → request_ok r
      → Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (render_head r)
      → Equal ReadOutcome
        (read_request (MkAllowance (length Octet pre) bb) (list_append Octet pre rest))
        (ReadRefused RefusedHeadTooLarge) =
  match r {
    MkRequest m t fs body ↦ read_head_cut bb m t fs body
  }

fn unlimited_after (input : List Octet) (a : Advance) : HeadScan =
  dispatch_head a input (λnext. scan UnlimitedHead next input)

fn limited_after (room : Nat) (input : List Octet) (a : Advance) : HeadScan =
  dispatch_head a input (λnext. scan (LimitedHead room) next input)

theorem lift_advance
      (room : Nat)
      (input : List Octet)
      (tag : HeadTag)
      (fs : List Field)
      (rest : List Octet)
      (lift : (next : Phase)
        → Equal
        HeadScan
        (scan (LimitedHead room) next input)
        (ScannedHead tag fs rest)
        → Equal
        HeadScan
        (scan UnlimitedHead next input)
        (ScannedHead tag fs rest))
      (a : Advance)
    : Equal HeadScan (limited_after room input a) (ScannedHead tag fs rest)
      → Equal HeadScan (unlimited_after input a) (ScannedHead tag fs rest) =
  match a {
    ContinueHead next ↦ lift next;
    BadHead ↦ λh. h;
    FinishHead h fields ↦ λp. p
  }

theorem lift_complete
      (room : Nat)
    : (input : List Octet)
      → (phase : Phase)
      → (tag : HeadTag)
      → (fs : List Field)
      → (rest : List Octet)
      → Equal HeadScan (scan (LimitedHead room) phase input) (ScannedHead tag fs rest)
      → Equal HeadScan (scan UnlimitedHead phase input) (ScannedHead tag fs rest) =
  match room {
    Zero ↦ λinput. λphase. λtag. λfs. λrest. λh. absurd h;
    Suc r ↦
      λinput.
        match input {
          Nil ↦ λphase. λtag. λfs. λrest. λh. h;
          Cons x tail ↦
            λphase.
              λtag.
                λfs.
                  λrest.
                    lift_advance
                      r
                      tail
                      tag
                      fs
                      rest
                      (λnext. lift_complete r tail next tag fs rest)
                      (advance phase x)
        }
  }

theorem is_true_eq (b : Bool) : IsTrue b → Equal Bool b True =
  match b {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem without_length_ok
      (fs : List Field)
    : (last : Field)
      → IsTrue (fields_ok fs)
      → IsTrue (fields_ok (Cons Field last (Nil Field)))
      → IsTrue (fields_ok (without_length fs last)) =
  match fs {
    Nil ↦ λlast. λok. λfinal. final;
    Cons f tail ↦
      λlast.
        match f {
          MkField name value ↦
            λok.
              λfinal.
                let
                  n = word_ok is_tchar name;
                  v = value_allowed value;
                  rest_ok = fields_ok tail;
                  pair = (proof right for bool_and) n (bool_and v rest_ok) ok;
                  h =
                    without_length_ok
                      tail
                      last
                      ((proof right for bool_and) v rest_ok pair)
                      final
                in
                  filter_field_ok
                    (same_name content_length name)
                    name
                    value
                    (without_length tail last)
                    ((proof left for bool_and) n (bool_and v rest_ok) ok)
                    ((proof left for bool_and) v rest_ok pair)
                    h
        }
  }

fn keep_field (drop : Bool) (f : Field) (fs : List Field) : List Field =
  match drop {
    True ↦ fs;
    False ↦ Cons Field f fs
  }

theorem filter_field_ok
      (drop : Bool)
      (name : List Octet)
      (value : List Octet)
      (fs : List Field)
      (pn : token name)
      (pv : value_ok value)
      (pf : IsTrue (fields_ok fs))
    : IsTrue (fields_ok (keep_field drop (MkField name value) fs)) =
  match drop {
    True ↦ pf;
    False ↦
      (proof intro for bool_and)
        (word_ok is_tchar name)
        (bool_and (value_allowed value) (fields_ok fs))
        pn
        ((proof intro for bool_and) (value_allowed value) (fields_ok fs) pv pf)
  }

theorem ordinary_field_keeps
      (name : List Octet)
      (value : List Octet)
      (not_transfer : Equal Bool (same_name transfer_encoding name) False)
      (not_length : Equal Bool (same_name content_length name) False)
    : Equal Framing (classify_field True NoLength (MkField name value)) NoLength =
  classify_field_flags
    (same_name transfer_encoding name)
    (same_name content_length name)
    value
    not_transfer
    not_length

fn classify_by_flags
      (transfer : Bool)
      (length_name : Bool)
      (single : Bool)
      (acc : Framing)
      (value : List Octet)
    : Framing =
  match transfer {
    True ↦ BadLength;
    False ↦
      match length_name {
        False ↦ acc;
        True ↦ add_length single acc (trim_back (trim_front value))
      }
  }

theorem classify_field_flags
      (transfer : Bool) (length_name : Bool) (value : List Octet)
    : Equal Bool transfer False
      → Equal Bool length_name False
      → Equal Framing (classify_by_flags transfer length_name True NoLength value) NoLength =
  match transfer {
    True ↦ λpt. λpl. absurd pt;
    False ↦
      match length_name {
        True ↦ λpt. λpl. absurd pl;
        False ↦ λpt. λpl. Proved
      }
  }

theorem classify_retained
      (drop : Bool)
      (name : List Octet)
      (value : List Octet)
      (fs : List Field)
      (pt : Equal Bool (same_name transfer_encoding name) False)
    : Equal Bool (same_name content_length name) drop
      → Equal Framing
        (classify_lengths True NoLength (keep_field drop (MkField name value) fs))
        (classify_lengths True NoLength fs) =
  match drop {
    True ↦ λh. framing_refl (classify_lengths True NoLength fs);
    False ↦
      λh.
        cong
          Framing
          Framing
          (classify_field True NoLength (MkField name value))
          NoLength
          (λacc. classify_lengths True acc fs)
          (ordinary_field_keeps name value pt h)
  }

theorem framing_refl (f : Framing) : Equal Framing f f = Refl

theorem bool_refl (b : Bool) : Equal Bool b b = Refl

theorem classify_filtered
      (fs : List Field)
    : (last : Field)
      → IsTrue (no_transfer fs)
      → Equal Framing
        (classify_lengths True NoLength (without_length fs last))
        (classify_field True NoLength last) =
  match fs {
    Nil ↦ λlast. λh. framing_refl (classify_field True NoLength last);
    Cons f tail ↦
      λlast.
        match f {
          MkField name value ↦
            λh.
              let
                transfer = same_name transfer_encoding name;
                drop = same_name content_length name;
                next = without_length tail last;
                not_transfer =
                  false_of_not
                    transfer
                    ((proof left for bool_and) (bool_not transfer) (no_transfer tail) h)
              in
                trans
                  Framing
                  (classify_lengths
                    True
                    NoLength
                    (without_length (Cons Field (MkField name value) tail) last))
                  (classify_lengths True NoLength next)
                  (classify_field True NoLength last)
                  (classify_retained drop name value next not_transfer (bool_refl drop))
                  (classify_filtered
                    tail
                    last
                    ((proof right for bool_and) (bool_not transfer) (no_transfer tail) h))
        }
  }

theorem digit_read (d : Digit) : Equal Nat (digit_nat (digit_byte d)) (digit_value d) =
  match d {
    D0 ↦ Proved;
    D1 ↦ Proved;
    D2 ↦ Proved;
    D3 ↦ Proved;
    D4 ↦ Proved;
    D5 ↦ Proved;
    D6 ↦ Proved;
    D7 ↦ Proved;
    D8 ↦ Proved;
    D9 ↦ Proved
  }

theorem digit_grammar (d : Digit) : IsTrue (is_decimal (digit_byte d)) =
  match d {
    D0 ↦ Proved;
    D1 ↦ Proved;
    D2 ↦ Proved;
    D3 ↦ Proved;
    D4 ↦ Proved;
    D5 ↦ Proved;
    D6 ↦ Proved;
    D7 ↦ Proved;
    D8 ↦ Proved;
    D9 ↦ Proved
  }

theorem digit_edge (d : Digit) : IsTrue (is_value_edge (digit_byte d)) =
  match d {
    D0 ↦ Proved;
    D1 ↦ Proved;
    D2 ↦ Proved;
    D3 ↦ Proved;
    D4 ↦ Proved;
    D5 ↦ Proved;
    D6 ↦ Proved;
    D7 ↦ Proved;
    D8 ↦ Proved;
    D9 ↦ Proved
  }

theorem nat_refl (n : Nat) : Equal Nat n n = Refl

fn decimal_number (ds : List Digit) : Nat =
  match ds {
    Nil ↦ Zero;
    Cons d rest ↦ add (decimal_shift (decimal_number rest)) (digit_value d)
  }

theorem shift_suc (a : Nat) : Equal Nat (decimal_shift (Suc a)) (add (decimal_shift a) n10) =
  let
    x = mul n9 a;
    u = add (add x n9) a;
    v = add (add x a) n9
  in
    trans
      Nat
      (decimal_shift (Suc a))
      (Suc u)
      (add (decimal_shift a) n10)
      (nat_refl (Suc u))
      (cong
        Nat
        Nat
        u
        v
        Suc
        (trans
          Nat
          u
          (add x (add n9 a))
          v
          (sym Nat (add x (add n9 a)) u ((proof assoc for add) x n9 a))
          (trans
            Nat
            (add x (add n9 a))
            (add x (add a n9))
            v
            (cong Nat Nat (add n9 a) (add a n9) (add x) ((proof comm for add) n9 a))
            ((proof assoc for add) x a n9))))

theorem carry_value
      (a : Nat) (b : Nat) (h : Equal Nat b (Suc a))
    : Equal Nat (decimal_shift b) (Suc (add (decimal_shift a) n9)) =
  trans
    Nat
    (decimal_shift b)
    (decimal_shift (Suc a))
    (add (decimal_shift a) n10)
    (cong Nat Nat b (Suc a) decimal_shift h)
    (shift_suc a)

theorem digit_suc_value
      (d : Digit)
      (rest : List Digit)
      (ih : Equal Nat (decimal_number (succ_decimal rest)) (Suc (decimal_number rest)))
    : Equal Nat
        (decimal_number (succ_decimal (Cons Digit d rest)))
        (Suc (decimal_number (Cons Digit d rest))) =
  match d {
    D0 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) Zero));
    D1 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n1));
    D2 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n2));
    D3 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n3));
    D4 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n4));
    D5 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n5));
    D6 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n6));
    D7 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n7));
    D8 ↦ nat_refl (Suc (add (decimal_shift (decimal_number rest)) n8));
    D9 ↦ carry_value (decimal_number rest) (decimal_number (succ_decimal rest)) ih
  }

theorem succ_decimal_value
      (ds : List Digit)
    : Equal Nat (decimal_number (succ_decimal ds)) (Suc (decimal_number ds)) =
  match ds {
    Nil ↦ Proved;
    Cons d rest ↦ digit_suc_value d rest (succ_decimal_value rest)
  }

theorem decimal_rev_value (n : Nat) : Equal Nat (decimal_number (decimal_rev n)) n =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      trans
        Nat
        (decimal_number (succ_decimal (decimal_rev k)))
        (Suc (decimal_number (decimal_rev k)))
        (Suc k)
        (succ_decimal_value (decimal_rev k))
        (cong Nat Nat (decimal_number (decimal_rev k)) k Suc (decimal_rev_value k))
  }

theorem write_decimal_value
      (ds : List Digit)
    : (acc : List Octet)
      → Equal Nat
        (full_decimal Zero (write_digits ds acc))
        (full_decimal (decimal_number ds) acc) =
  match ds {
    Nil ↦ λacc. nat_refl (full_decimal Zero acc);
    Cons d rest ↦
      λacc.
        let
          prior = decimal_number rest;
          decoded = digit_nat (digit_byte d);
          value = digit_value d;
          wire = Cons Octet (digit_byte d) acc
        in
          trans
            Nat
            (full_decimal Zero (write_digits rest wire))
            (full_decimal prior wire)
            (full_decimal (add (decimal_shift prior) value) acc)
            (write_decimal_value rest wire)
            (cong
              Nat
              Nat
              decoded
              value
              (λx. full_decimal (add (decimal_shift prior) x) acc)
              (digit_read d))
  }

theorem render_decimal_value (n : Nat) : Equal Nat (full_decimal Zero (render_decimal n)) n =
  trans
    Nat
    (full_decimal Zero (render_decimal n))
    (decimal_number (decimal_rev n))
    n
    (write_decimal_value (decimal_rev n) (Nil Octet))
    (decimal_rev_value n)

fn positive_rev (ds : List Digit) : Bool =
  match ds {
    Nil ↦ False;
    Cons d rest ↦
      match rest {
        Nil ↦ bool_not (octet_eq (digit_byte d) digit_zero);
        Cons x more ↦ positive_rev rest
      }
  }

theorem positive_cons
      (rest : List Digit) (d : Digit)
    : IsTrue (positive_rev rest) → IsTrue (positive_rev (Cons Digit d rest)) =
  match rest {
    Nil ↦ λh. absurd h;
    Cons x tail ↦ λh. h
  }

theorem successor_head_positive
      (d : Digit) (rest : List Digit) (carry : IsTrue (positive_rev (succ_decimal rest)))
    : IsTrue (positive_rev rest) → IsTrue (positive_rev (succ_decimal (Cons Digit d rest))) =
  match d {
    D0 ↦ positive_cons rest D1;
    D1 ↦ positive_cons rest D2;
    D2 ↦ positive_cons rest D3;
    D3 ↦ positive_cons rest D4;
    D4 ↦ positive_cons rest D5;
    D5 ↦ positive_cons rest D6;
    D6 ↦ positive_cons rest D7;
    D7 ↦ positive_cons rest D8;
    D8 ↦ positive_cons rest D9;
    D9 ↦ λh. positive_cons (succ_decimal rest) D0 carry
  }

theorem successor_single_positive
      (d : Digit)
    : IsTrue (positive_rev (succ_decimal (Cons Digit d (Nil Digit)))) =
  match d {
    D0 ↦ Proved;
    D1 ↦ Proved;
    D2 ↦ Proved;
    D3 ↦ Proved;
    D4 ↦ Proved;
    D5 ↦ Proved;
    D6 ↦ Proved;
    D7 ↦ Proved;
    D8 ↦ Proved;
    D9 ↦ Proved
  }

theorem successor_positive
      (ds : List Digit)
    : IsTrue (positive_rev ds) → IsTrue (positive_rev (succ_decimal ds)) =
  match ds {
    Nil ↦ λh. absurd h;
    Cons d rest ↦ λh. successor_positive_tail rest d h
  }

theorem successor_positive_tail
      (rest : List Digit)
    : (d : Digit)
      → IsTrue (positive_rev (Cons Digit d rest))
      → IsTrue (positive_rev (succ_decimal (Cons Digit d rest))) =
  match rest {
    Nil ↦ λd. λh. successor_single_positive d;
    Cons x tail ↦
      λd. λh. successor_head_positive d (Cons Digit x tail) (successor_positive_tail tail x h) h
  }

theorem decimal_rev_positive (n : Nat) : IsTrue (positive_rev (decimal_rev (Suc n))) =
  match n {
    Zero ↦ Proved;
    Suc k ↦ successor_positive (decimal_rev (Suc k)) (decimal_rev_positive k)
  }

fn drop_zero_if (is_zero : Bool) (o : Octet) (rest : List Octet) : List Octet =
  match is_zero {
    True ↦ drop_zeroes rest;
    False ↦ Cons Octet o rest
  }

theorem keep_nonzero_byte
      (o : Octet) (acc : List Octet) (h : Equal Bool (octet_eq o digit_zero) False)
    : Equal (List Octet) (drop_zeroes (Cons Octet o acc)) (Cons Octet o acc) =
  cong Bool (List Octet) (octet_eq o digit_zero) False (λz. drop_zero_if z o acc) h

theorem positive_written
      (ds : List Digit)
    : (acc : List Octet)
      → IsTrue (positive_rev ds)
      → Equal (List Octet) (drop_zeroes (write_digits ds acc)) (write_digits ds acc) =
  match ds {
    Nil ↦ λacc. λh. absurd h;
    Cons d rest ↦ λacc. λh. positive_written_tail rest d acc h
  }

theorem positive_written_tail
      (rest : List Digit)
    : (d : Digit)
      → (acc : List Octet)
      → IsTrue (positive_rev (Cons Digit d rest))
      → Equal
        (List Octet)
        (drop_zeroes (write_digits (Cons Digit d rest) acc))
        (write_digits (Cons Digit d rest) acc) =
  match rest {
    Nil ↦
      λd.
        λacc.
          λh.
            keep_nonzero_byte
              (digit_byte d)
              acc
              (false_of_not (octet_eq (digit_byte d) digit_zero) h);
    Cons x tail ↦ λd. λacc. λh. positive_written_tail tail x (Cons Octet (digit_byte d) acc) h
  }

theorem render_normalized_value
      (n : Nat)
    : Equal Nat (full_decimal Zero (drop_zeroes (render_decimal n))) n =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      trans
        Nat
        (full_decimal Zero (drop_zeroes (render_decimal (Suc k))))
        (full_decimal Zero (render_decimal (Suc k)))
        (Suc k)
        (cong
          (List Octet)
          Nat
          (drop_zeroes (render_decimal (Suc k)))
          (render_decimal (Suc k))
          (full_decimal Zero)
          (positive_written (decimal_rev (Suc k)) (Nil Octet) (decimal_rev_positive k)))
        (render_decimal_value (Suc k))
  }

theorem write_octets_good
      (ds : List Digit) (p : Octet → Bool) (accept : (d : Digit) → IsTrue (p (digit_byte d)))
    : (acc : List Octet)
      → IsTrue (all_octets p acc)
      → IsTrue (all_octets p (write_digits ds acc)) =
  match ds {
    Nil ↦ λacc. λh. h;
    Cons d rest ↦
      λacc.
        λh.
          write_octets_good
            rest
            p
            accept
            (Cons Octet (digit_byte d) acc)
            ((proof intro for bool_and) (p (digit_byte d)) (all_octets p acc) (accept d) h)
  }

theorem write_word_good
      (ds : List Digit) (p : Octet → Bool) (accept : (d : Digit) → IsTrue (p (digit_byte d)))
    : (x : Octet)
      → (acc : List Octet)
      → IsTrue (all_octets p (Cons Octet x acc))
      → IsTrue (word_ok p (write_digits ds (Cons Octet x acc))) =
  match ds {
    Nil ↦ λx. λacc. λh. h;
    Cons d rest ↦
      λx.
        λacc.
          λh.
            write_word_good
              rest
              p
              accept
              (digit_byte d)
              (Cons Octet x acc)
              ((proof intro for bool_and)
                (p (digit_byte d))
                (all_octets p (Cons Octet x acc))
                (accept d)
                h)
  }

theorem positive_word_good
      (ds : List Digit) (p : Octet → Bool) (accept : (d : Digit) → IsTrue (p (digit_byte d)))
    : IsTrue (positive_rev ds) → IsTrue (word_ok p (write_digits ds (Nil Octet))) =
  match ds {
    Nil ↦ λh. absurd h;
    Cons d rest ↦
      λh.
        write_word_good
          rest
          p
          accept
          (digit_byte d)
          (Nil Octet)
          ((proof intro for bool_and) (p (digit_byte d)) True (accept d) Proved)
  }

theorem render_decimal_grammar (n : Nat) : IsTrue (word_ok is_decimal (render_decimal n)) =
  match n {
    Zero ↦ Proved;
    Suc k ↦
      positive_word_good (decimal_rev (Suc k)) is_decimal digit_grammar (decimal_rev_positive k)
  }

theorem all_edges_last
      (rest : List Octet)
    : (o : Octet)
      → IsTrue (is_value_edge o)
      → IsTrue (all_octets is_value_edge rest)
      → IsTrue (last_value_edge o rest) =
  match rest {
    Nil ↦ λo. λedge. λh. edge;
    Cons x tail ↦
      λo.
        λedge.
          λh.
            all_edges_last
              tail
              x
              ((proof left for bool_and) (is_value_edge x) (all_octets is_value_edge tail) h)
              ((proof right for bool_and) (is_value_edge x) (all_octets is_value_edge tail) h)
  }

theorem all_edges_value
      (xs : List Octet)
    : IsTrue (all_octets is_value_edge xs) → IsTrue (all_octets is_value xs) =
  match xs {
    Nil ↦ λh. h;
    Cons o tail ↦
      λh.
        let
          p = is_value_edge o;
          q = all_octets is_value_edge tail
        in
          (proof intro for bool_and)
            (is_value o)
            (all_octets is_value tail)
            (or_from_left p (is_ows o) ((proof left for bool_and) p q h))
            (all_edges_value tail ((proof right for bool_and) p q h))
  }

theorem all_edges_canonical
      (xs : List Octet)
    : IsTrue (all_octets is_value_edge xs) → value_ok xs =
  match xs {
    Nil ↦ λh. h;
    Cons o tail ↦
      λh.
        let
          edge = is_value_edge o;
          tail_edges = all_octets is_value_edge tail;
          first = (proof left for bool_and) edge tail_edges h;
          remaining = (proof right for bool_and) edge tail_edges h
        in
          (proof intro for bool_and)
            edge
            (bool_and (all_octets is_value tail) (last_value_edge o tail))
            first
            ((proof intro for bool_and)
              (all_octets is_value tail)
              (last_value_edge o tail)
              (all_edges_value tail remaining)
              (all_edges_last tail o first remaining))
  }

theorem render_decimal_canonical (n : Nat) : value_ok (render_decimal n) =
  all_edges_canonical
    (render_decimal n)
    (write_octets_good (decimal_rev n) is_value_edge digit_edge (Nil Octet) Proved)

theorem digit_value_bound (d : Digit) : IsTrue (leq_nat (digit_value d) n9) =
  match d {
    D0 ↦ Proved;
    D1 ↦ Proved;
    D2 ↦ Proved;
    D3 ↦ Proved;
    D4 ↦ Proved;
    D5 ↦ Proved;
    D6 ↦ Proved;
    D7 ↦ Proved;
    D8 ↦ Proved;
    D9 ↦ Proved
  }

theorem shift_mono
      (a : Nat) (b : Nat) (h : IsTrue (leq_nat a b))
    : IsTrue (leq_nat (decimal_shift a) (decimal_shift b)) =
  let
    x = mul n9 a;
    y = mul n9 b;
    u = mul a n9;
    v = mul b n9
  in
    leq_nat_add_mono
      x
      y
      a
      b
      (trans
        Bool
        (leq_nat x y)
        (leq_nat u v)
        True
        (trans
          Bool
          (leq_nat x y)
          (leq_nat u y)
          (leq_nat u v)
          (cong Nat Bool x u (λk. leq_nat k y) ((proof comm for mul) n9 a))
          (cong Nat Bool y v (leq_nat u) ((proof comm for mul) n9 b)))
        (leq_nat_mul_right_mono a b n8 h))
      h

theorem dec_cons_lower
      (d : Digit)
      (ds : List Digit)
      (bound : Nat)
      (h : IsTrue (leq_nat bound (decimal_number ds)))
    : IsTrue (leq_nat (decimal_shift bound) (decimal_number (Cons Digit d ds))) =
  let step =
    decimal_shift (decimal_number ds)
  in
    (proof trans for leq_nat)
      (decimal_shift bound)
      step
      (add step (digit_value d))
      (shift_mono bound (decimal_number ds) h)
      (leq_nat_add_left_bound step (digit_value d))

theorem dec_cons_upper
      (d : Digit)
      (ds : List Digit)
      (bound : Nat)
      (h : IsTrue (leq_nat (decimal_number ds) bound))
    : IsTrue (leq_nat (decimal_number (Cons Digit d ds)) (add (decimal_shift bound) n9)) =
  leq_nat_add_mono
    (decimal_shift (decimal_number ds))
    (decimal_shift bound)
    (digit_value d)
    n9
    (shift_mono (decimal_number ds) bound h)
    (digit_value_bound d)

theorem digit_positive_value
      (d : Digit)
    : IsTrue (bool_not (octet_eq (digit_byte d) digit_zero))
      → IsTrue (leq_nat n1 (digit_value d)) =
  match d {
    D0 ↦ λh. absurd h;
    D1 ↦ λh. Proved;
    D2 ↦ λh. Proved;
    D3 ↦ λh. Proved;
    D4 ↦ λh. Proved;
    D5 ↦ λh. Proved;
    D6 ↦ λh. Proved;
    D7 ↦ λh. Proved;
    D8 ↦ λh. Proved;
    D9 ↦ λh. Proved
  }

theorem positive_number_tail
      (ds : List Digit)
    : (d : Digit)
      → IsTrue (positive_rev (Cons Digit d ds))
      → IsTrue (leq_nat n1 (decimal_number (Cons Digit d ds))) =
  match ds {
    Nil ↦
      λd.
        λh.
          (proof trans for leq_nat)
            n1
            (digit_value d)
            (decimal_number (Cons Digit d (Nil Digit)))
            (digit_positive_value d h)
            (leq_nat_add_right_bound Zero (digit_value d));
    Cons x tail ↦
      λd.
        λh.
          let ds1 =
            Cons Digit x tail
          in
            (proof trans for leq_nat)
              n1
              n10
              (decimal_number (Cons Digit d ds1))
              Proved
              (dec_cons_lower d ds1 n1 (positive_number_tail tail x h))
  }

theorem positive_number
      (ds : List Digit)
    : IsTrue (positive_rev ds) → IsTrue (leq_nat n1 (decimal_number ds)) =
  match ds {
    Nil ↦ λh. absurd h;
    Cons d tail ↦ positive_number_tail tail d
  }

const n99 : Nat = add (decimal_shift n9) n9

const n100 : Nat = decimal_shift n10

const n1000 : Nat = decimal_shift n100

theorem short_status_impossible
      (n : Nat) (min : IsTrue (leq_nat n200 n)) (max : IsTrue (leq_nat n n99))
    : Bottom =
  (proof trans for leq_nat) n200 n n99 min max

theorem long_status_impossible
      (n : Nat) (min : IsTrue (leq_nat n1000 n)) (max : IsTrue (leq_nat n n599))
    : Bottom =
  (proof trans for leq_nat) n1000 n n599 min max

theorem status_rev_width
      (ds : List Digit)
    : IsTrue (positive_rev ds)
      → IsTrue (leq_nat n200 (decimal_number ds))
      → IsTrue (leq_nat (decimal_number ds) n599)
      → Equal Nat (length Digit ds) n3 =
  match ds {
    Nil ↦ λpos. λlo. λhi. absurd lo;
    Cons d rest ↦
      match rest {
        Nil ↦
          λpos.
            λlo.
              λhi.
                absurd
                  (short_status_impossible
                    (decimal_number (Cons Digit d (Nil Digit)))
                    lo
                    ((proof trans for leq_nat)
                      (decimal_number (Cons Digit d (Nil Digit)))
                      n9
                      n99
                      (dec_cons_upper d (Nil Digit) Zero Proved)
                      Proved));
        Cons e tail ↦
          match tail {
            Nil ↦
              λpos.
                λlo.
                  λhi.
                    absurd
                      (short_status_impossible
                        (decimal_number (Cons Digit d (Cons Digit e (Nil Digit))))
                        lo
                        (dec_cons_upper
                          d
                          (Cons Digit e (Nil Digit))
                          n9
                          (dec_cons_upper e (Nil Digit) Zero Proved)));
            Cons f more ↦
              match more {
                Nil ↦ λpos. λlo. λhi. Proved;
                Cons g end ↦
                  λpos.
                    λlo.
                      λhi.
                        let
                          msd = Cons Digit g end;
                          three = Cons Digit f msd;
                          two = Cons Digit e three;
                          all = Cons Digit d two
                        in
                          absurd
                            (long_status_impossible
                              (decimal_number all)
                              (dec_cons_lower
                                d
                                two
                                n100
                                (dec_cons_lower
                                  e
                                  three
                                  n10
                                  (dec_cons_lower f msd n1 (positive_number msd pos))))
                              hi)
              }
          }
      }
  }

theorem write_digits_length
      (ds : List Digit)
    : (acc : List Octet)
      → Equal Nat
        (length Octet (write_digits ds acc))
        (add (length Octet acc) (length Digit ds)) =
  match ds {
    Nil ↦ λacc. nat_refl (length Octet acc);
    Cons d tail ↦
      λacc.
        let
          start = length Octet acc;
          n = length Digit tail;
          next = Cons Octet (digit_byte d) acc
        in
          trans
            Nat
            (length Octet (write_digits tail next))
            (add (Suc start) n)
            (Suc (add start n))
            (write_digits_length tail next)
            ((proof suc_l for add) start n)
  }

theorem decimal_width
      (n : Nat)
    : Equal Nat (length Octet (render_decimal n)) (length Digit (decimal_rev n)) =
  let
    ds = decimal_rev n;
    size = length Digit ds
  in
    trans
      Nat
      (length Octet (render_decimal n))
      (add Zero size)
      size
      (write_digits_length ds (Nil Octet))
      ((proof zero_l for add) size)

theorem status_digits_positive
      (n : Nat)
    : IsTrue (leq_nat n200 n) → IsTrue (positive_rev (decimal_rev n)) =
  match n {
    Zero ↦ λlo. absurd lo;
    Suc k ↦ λlo. decimal_rev_positive k
  }

theorem reflect_decimal_bounds
      (low : Nat)
      (high : Nat)
      (n : Nat)
      (ds : List Digit)
      (value : Equal Nat (decimal_number ds) n)
      (bound : IsTrue (within low high n))
    : IsTrue (within low high (decimal_number ds)) =
  let number =
    decimal_number ds
  in
    trans
      Bool
      (within low high number)
      (within low high n)
      True
      (cong Nat Bool number n (within low high) value)
      bound

theorem status_width_for_digits
      (ds : List Digit)
      (positive : IsTrue (positive_rev ds))
      (bound : IsTrue (within n200 n599 (decimal_number ds)))
    : Equal Nat (length Digit ds) n3 =
  let
    lo = leq_nat n200 (decimal_number ds);
    hi = leq_nat (decimal_number ds) n599
  in
    status_rev_width
      ds
      positive
      ((proof left for bool_and) lo hi bound)
      ((proof right for bool_and) lo hi bound)

theorem status_width_in_range
      (n : Nat) (bound : IsTrue (within n200 n599 n))
    : Equal Nat (length Digit (decimal_rev n)) n3 =
  status_width_for_digits
    (decimal_rev n)
    (status_digits_positive
      n
      ((proof left for bool_and) (leq_nat n200 n) (leq_nat n n599) bound))
    (reflect_decimal_bounds n200 n599 n (decimal_rev n) (decimal_rev_value n) bound)

theorem status_decimal_width
      (n : Nat) (ok : IsTrue (check_status n))
    : Equal Nat (length Octet (render_decimal n)) n3 =
  trans
    Nat
    (length Octet (render_decimal n))
    (length Digit (decimal_rev n))
    n3
    (decimal_width n)
    (status_width_in_range
      n
      ((proof left for bool_and) (within n200 n599 n) (status_has_body n) ok))

theorem keep_status_digit
      (k : Nat) (a : Nat) (o : Octet) (ok : IsTrue (is_decimal o))
    : Equal Advance
        (advance (StatusDigit (Suc k) a) o)
        (ContinueHead (StatusDigit k (decimal_step a o))) =
  accepted_advance (is_decimal o) (StatusDigit k (decimal_step a o)) (λignored. BadHead) ok

theorem status_separator
      (ok : Bool)
    : IsTrue ok → Equal Advance (after_status ok sp) (ContinueHead (ReasonWord (Nil Octet))) =
  match ok {
    True ↦ λh. Proved;
    False ↦ λh. absurd h
  }

theorem scan_status_digits
      (digits : List Octet)
    : (s : Nat)
      → (a : Nat)
      → (tail : List Octet)
      → (body : List Octet)
      → IsTrue (all_octets is_decimal digits)
      → Equal HeadScan
        (scan_exact
          s
          (StatusDigit (length Octet digits) a)
          (list_append Octet digits tail)
          body)
        (scan_exact s (StatusDigit Zero (full_decimal a digits)) tail body) =
  match digits {
    Nil ↦ λs. λa. λtail. λbody. λh. Refl;
    Cons o more ↦
      λs.
        λa.
          λtail.
            λbody.
              λh.
                let
                  n = length Octet more;
                  wire = list_append Octet more tail;
                  next = decimal_step a o;
                  good =
                    (proof left for bool_and) (is_decimal o) (all_octets is_decimal more) h;
                  remains =
                    (proof right for bool_and) (is_decimal o) (all_octets is_decimal more) h
                in
                  trans
                    HeadScan
                    (scan_exact s (StatusDigit (Suc n) a) (Cons Octet o wire) body)
                    (scan_exact s (StatusDigit n next) wire body)
                    (scan_exact s (StatusDigit Zero (full_decimal next more)) tail body)
                    (scan_one
                      s
                      (StatusDigit (Suc n) a)
                      (StatusDigit n next)
                      o
                      wire
                      body
                      (keep_status_digit n a o good))
                    (scan_status_digits more s next tail body remains)
  }

theorem scan_encoded_status
      (s : Nat) (n : Nat) (tail : List Octet) (body : List Octet) (ok : IsTrue (check_status n))
    : Equal HeadScan
        (scan_exact
          s
          (StatusDigit n3 Zero)
          (list_append Octet (render_decimal n) (Cons Octet sp tail))
          body)
        (scan_exact s (ReasonWord (Nil Octet)) tail body) =
  let
    digits = render_decimal n;
    remaining = Cons Octet sp tail;
    wire = list_append Octet digits remaining;
    count = length Octet digits;
    decoded = full_decimal Zero digits;
    start = scan_exact s (StatusDigit n3 Zero) wire body;
    middle = scan_exact s (StatusDigit count Zero) wire body;
    parsed = scan_exact s (StatusDigit Zero decoded) remaining body;
    sp_at = scan_exact s (StatusDigit Zero n) remaining body;
    done = scan_exact s (ReasonWord (Nil Octet)) tail body
  in
    trans
      HeadScan
      start
      middle
      done
      (cong
        Nat
        HeadScan
        n3
        count
        (λx. scan_exact s (StatusDigit x Zero) wire body)
        (sym Nat count n3 (status_decimal_width n ok)))
      (trans
        HeadScan
        middle
        parsed
        done
        (scan_status_digits
          digits
          s
          Zero
          remaining
          body
          (write_octets_good (decimal_rev n) is_decimal digit_grammar (Nil Octet) Proved))
        (trans
          HeadScan
          parsed
          sp_at
          done
          (cong
            Nat
            HeadScan
            decoded
            n
            (λx. scan_exact s (StatusDigit Zero x) remaining body)
            (render_decimal_value n))
          (scan_one
            s
            (StatusDigit Zero n)
            (ReasonWord (Nil Octet))
            sp
            tail
            body
            (status_separator (check_status n) ok))))

theorem reason_octets_aux
      (xs : List Octet)
    : IsTrue (all_octets is_ascii xs)
      → allowed_octets is_value xs
      → allowed_octets reason_byte xs =
  match xs {
    Nil ↦ λa. λv. Proved;
    Cons o rest ↦
      λa.
        λv.
          let
            first = (proof left for bool_and) (is_ascii o) (all_octets is_ascii rest) a;
            remains = (proof right for bool_and) (is_ascii o) (all_octets is_ascii rest) a
          in
            ((proof intro for bool_and) (is_ascii o) (is_value o) first v.1,
              reason_octets_aux rest remains v.2)
  }

theorem reason_octets
      (xs : List Octet) (ok : IsTrue (reason_ok xs))
    : allowed_octets reason_byte xs =
  let
    v = value_allowed xs;
    ascii = all_octets is_ascii xs
  in
    reason_octets_aux
      xs
      ((proof right for bool_and) v ascii ok)
      (canonical_value_octets xs ((proof left for bool_and) v ascii ok))

theorem keep_reason
      (xs : List Octet) (o : Octet) (h : IsTrue (reason_byte o))
    : Equal Advance (advance (ReasonWord xs) o) (ContinueHead (ReasonWord (snoc Octet xs o))) =
  accepted_advance
    (reason_byte o)
    (ReasonWord (snoc Octet xs o))
    (λignored. after_reason (octet_eq o cr) (reason_ok xs))
    h

theorem reason_end
      (reason : List Octet) (ok : IsTrue (reason_ok reason))
    : Equal Advance
        (advance (ReasonWord reason) cr)
        (ContinueHead (AwaitLf (FieldStart ResponseHead (Nil Field)))) =
  accepted_advance
    (reason_ok reason)
    (AwaitLf (FieldStart ResponseHead (Nil Field)))
    (λignored. BadHead)
    ok

fn render_response_line (n : Nat) (reason : List Octet) (tail : List Octet) : List Octet =
  list_append
    Octet
    http11
    (Cons
      Octet
      sp
      (list_append
        Octet
        (render_decimal n)
        (Cons Octet sp (list_append Octet reason (Cons Octet cr (Cons Octet lf tail))))))

theorem scan_response_line
      (s : Nat)
      (n : Nat)
      (reason : List Octet)
      (tail : List Octet)
      (body : List Octet)
      (ps : IsTrue (check_status n))
      (pr : IsTrue (reason_ok reason))
    : Equal HeadScan
        (scan_exact s (Version ResponseHead http11) (render_response_line n reason tail) body)
        (scan_exact s (FieldStart ResponseHead (Nil Field)) tail body) =
  let
    head_end = Cons Octet cr (Cons Octet lf tail);
    reason_wire = list_append Octet reason head_end;
    status_wire = list_append Octet (render_decimal n) (Cons Octet sp reason_wire);
    fs = FieldStart ResponseHead (Nil Field);
    goal = scan_exact s fs tail body;
    reason_start = scan_exact s (ReasonWord (Nil Octet)) reason_wire body;
    reason_done = scan_exact s (ReasonWord reason) head_end body
  in
    trans
      HeadScan
      (scan_exact s (StatusDigit n3 Zero) status_wire body)
      reason_start
      goal
      (scan_encoded_status s n reason_wire body ps)
      (trans
        HeadScan
        reason_start
        reason_done
        goal
        (scan_word
          ReasonWord
          reason_byte
          keep_reason
          s
          head_end
          body
          reason
          (Nil Octet)
          (reason_octets reason pr))
        (scan_one
          s
          (ReasonWord reason)
          (AwaitLf fs)
          cr
          (Cons Octet lf tail)
          body
          (reason_end reason pr)))

theorem append_response_wire
      (n : Nat) (reason : List Octet) (fs : List Field) (body : List Octet)
    : Equal
        (List Octet)
        (list_append Octet (render_response_line n reason (render_fields fs (Nil Octet))) body)
        (render_response_line n reason (render_fields fs body)) =
  let
    a = render_fields fs (Nil Octet);
    b = render_fields fs body;
    a_line = Cons Octet cr (Cons Octet lf a);
    b_line = Cons Octet cr (Cons Octet lf b);
    a_reason = list_append Octet reason a_line;
    b_reason = list_append Octet reason b_line;
    status = render_decimal n;
    a_status = list_append Octet status (Cons Octet sp a_reason);
    b_status = list_append Octet status (Cons Octet sp b_reason)
  in
    append_list_wire
      http11
      (Cons Octet sp a_status)
      (Cons Octet sp b_status)
      body
      (append_cons_wire
        sp
        a_status
        b_status
        body
        (append_list_wire
          status
          (Cons Octet sp a_reason)
          (Cons Octet sp b_reason)
          body
          (append_cons_wire
            sp
            a_reason
            b_reason
            body
            (append_list_wire
              reason
              a_line
              b_line
              body
              (append_cons_wire
                cr
                (Cons Octet lf a)
                (Cons Octet lf b)
                body
                (append_cons_wire lf a b body (append_fields_wire fs (Nil Octet) body)))))))

theorem scan_rendered_response
      (n : Nat)
      (reason : List Octet)
      (fs : List Field)
      (body : List Octet)
      (ps : IsTrue (check_status n))
      (pr : IsTrue (reason_ok reason))
      (pf : IsTrue (fields_ok fs))
    : Equal HeadScan
        (scan
          UnlimitedHead
          (Version ResponseHead http11)
          (render_response_line n reason (render_fields fs body)))
        (ScannedHead ResponseHead fs body) =
  let
    phase = Version ResponseHead http11;
    fw = render_fields fs (Nil Octet);
    head = render_response_line n reason fw;
    wire = list_append Octet head body;
    actual = render_response_line n reason (render_fields fs body);
    fields = FieldStart ResponseHead (Nil Field);
    done = ScannedHead ResponseHead fs body
  in
    trans
      HeadScan
      (scan UnlimitedHead phase actual)
      (scan UnlimitedHead phase wire)
      done
      (cong
        (List Octet)
        HeadScan
        actual
        wire
        (scan UnlimitedHead phase)
        (sym (List Octet) wire actual (append_response_wire n reason fs body)))
      (lift_complete
        (add Zero (length Octet head))
        wire
        phase
        ResponseHead
        fs
        body
        (trans
          HeadScan
          (scan_exact Zero phase head body)
          (scan_exact Zero fields fw body)
          done
          (scan_response_line Zero n reason fw body ps pr)
          (scan_fields Zero ResponseHead body fs (Nil Field) pf)))

fn canonical_length_field (body : List Octet) : Field =
  MkField content_length_title (render_decimal (length Octet body))

theorem canonical_length_ok
      (body : List Octet)
    : IsTrue (fields_ok (Cons Field (canonical_length_field body) (Nil Field))) =
  let v =
    render_decimal (length Octet body)
  in
    (proof intro for bool_and)
      (value_allowed v)
      True
      (render_decimal_canonical (length Octet body))
      Proved

fn classify_digits
      (single : Bool) (acc : Framing) (value : List Octet) (valid : Bool)
    : Framing =
  match valid {
    False ↦ BadLength;
    True ↦ merge_digits single acc (drop_zeroes value)
  }

theorem length_digit_spelling
      (n : Nat)
    : Equal Framing
        (classify_field True NoLength (MkField content_length_title (render_decimal n)))
        (DecimalLength (drop_zeroes (render_decimal n))) =
  let
    value = render_decimal n;
    trimmed = trim_back (trim_front value);
    plain = classify_digits True NoLength value;
    good = word_ok is_decimal value;
    raw = DecimalLength (drop_zeroes value)
  in
    trans
      Framing
      (add_length True NoLength trimmed)
      (add_length True NoLength value)
      raw
      (cong
        (List Octet)
        Framing
        trimmed
        value
        (add_length True NoLength)
        (trim_canonical value (render_decimal_canonical n)))
      (cong Bool Framing good True plain (is_true_eq good (render_decimal_grammar n)))

theorem serialized_fields_length
      (fs : List Field) (body : List Octet) (pt : IsTrue (no_transfer fs))
    : Equal LengthDecl
        (observe_length
          (classify_lengths True NoLength (without_length fs (canonical_length_field body))))
        (LengthIs (length Octet body)) =
  let
    canonical = canonical_length_field body;
    framed = without_length fs canonical;
    checked = classify_lengths True NoLength framed;
    final = classify_field True NoLength canonical;
    n = length Octet body;
    number = full_decimal Zero (drop_zeroes (render_decimal n));
    done = LengthIs n
  in
    trans
      LengthDecl
      (observe_length checked)
      (observe_length final)
      done
      (cong Framing LengthDecl checked final observe_length (classify_filtered fs canonical pt))
      (trans
        LengthDecl
        (observe_length final)
        (LengthIs number)
        done
        (cong
          Framing
          LengthDecl
          final
          (DecimalLength (drop_zeroes (render_decimal n)))
          observe_length
          (length_digit_spelling n))
        (cong Nat LengthDecl number n LengthIs (render_normalized_value n)))

pub theorem render_response_content_length
      (status : Nat)
      (reason : List Octet)
      (fields : List Field)
      (body : List Octet)
      (ok : response_ok (MkResponse status reason fields body))
    : Equal LengthDecl
        (declared_response_length (render_response (MkResponse status reason fields body) ok))
        (LengthIs (length Octet body)) =
  let
    canonical = canonical_length_field body;
    framed = without_length fields canonical;
    wire = render_response (MkResponse status reason fields body) ok;
    actual = scan UnlimitedHead (Version ResponseHead http11) wire;
    scanned = ScannedHead ResponseHead framed body;
    exact = LengthIs (length Octet body)
  in
    trans
      LengthDecl
      (finish_response_observation actual)
      (finish_response_observation scanned)
      exact
      (cong
        HeadScan
        LengthDecl
        actual
        scanned
        finish_response_observation
        (scan_rendered_response
          status
          reason
          framed
          body
          ok.1
          ok.2.1
          (without_length_ok fields canonical ok.2.2.1 (canonical_length_ok body))))
      (serialized_fields_length fields body ok.2.2.2)
```

## 3. Using it

Pass separate head and body allowances to `read_request`. Incomplete means the
current input can be extended. A refusal distinguishes malformed input, head
exhaustion, and a declared body over budget. The response writer recomputes its
length from the body rather than trusting fields supplied by the caller.

A service answers with `status_reply`, naming a `ReplyStatus` rather than a
code. `refusal_status` gives the reply for each refusal. The package proves
the status and the empty reason. The caller proves its field list once with
`reply_fields_ok`, usually `(Proved, Proved)` for a closed list, and reuses
that proof for every status and body.

## 4. Laws & proofs

- `read_render_one_field` and `read_render_request` preserve the canonical
  fields and the untouched suffix. The field proof treats empty values and
  other canonical values with the same trimming lemmas.
- `read_render_incomplete_prefix` follows the successful head scan up to the
  cut. If the head was already complete, exact-length splitting establishes
  that the partial body is short.
- `read_head_over_allowance` proves refusal before the delimiter, regardless
  of the suffix. `read_body_over_allowance` uses saturation to prove refusal
  before any body split.
- `render_response_content_length` re-scans the serialized head. It combines
  the decimal carry proof with proofs that the status and fields parse, that
  supplied length fields do not survive, and that exactly the generated
  length is observed.

## 5. Design notes

The head scanner charges an octet before inspecting it. It stops at the blank
CRLF, leaving body and pipeline bytes untouched. The request decision checks
all declaration spellings and agreement before arithmetic. During its decimal
fold the state is the room below `Suc b`. An incoming digit spends nine times
the prior value, then the digit, to implement a multiply-add with saturation.
Each group subtracts at most nine from the room, stopping at zero; it never
constructs the product. `capped_decimal_leq` checks that the fold never
increases the room, and `capped_decimal_exact` relates it to the unbounded
observer. The reader never calls that observer.

## 6. References

- Ken specification, chapter 75: operations, grammar, and completion laws.
- [RFC 9110 §5.6.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-5.6.2):
  the exact token alphabet.

## 7. Trust & derivation

The inputs are the structural `Octet` from `Protocol.Encoding.Varint`,
booleans, lists, and natural numbers. Octet comparisons use Varint's shared
`octet_eq`. This package does not define a trusted
adapter from host bytes or use host effects.
