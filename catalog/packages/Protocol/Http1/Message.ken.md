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
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_eq, bool_not, bool_or, leq_nat)

import Core.Logic.Compare (list_eq)

import Core.Logic.Transport (cong)

import Data.Collections.Derived (list_append)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order (sub, leq_nat_weaken_right)

import Protocol.Encoding.Varint (Octet, MkOctet)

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
      (pm : token m) × ((pt : target_ok t) × ((pf : IsTrue (fields_ok fs)) × body_agrees
          (declared_length fs)
          body))
  }

pub fn response_ok (r : Response) : Prop =
  match r {
    MkResponse status reason fs body ↦
      (ps : IsTrue (check_status status)) × ((pr : IsTrue (reason_ok reason)) × (pf : IsTrue
          (fields_ok fs)) × IsTrue
          (no_transfer fs))
  }

pub fn render_response (r : Response) (ok : response_ok r) : List Octet =
  match r {
    MkResponse status reason fs body ↦
      let framed_fields =
        without_length fs (MkField content_length_title (render_decimal (length Octet body)))
      in
        list_append
          Octet
          http11
          (Cons
            Octet
            sp
            (list_append
              Octet
              (render_decimal status)
              (Cons
                Octet
                sp
                (list_append
                  Octet
                  reason
                  (Cons Octet cr (Cons Octet lf (render_fields framed_fields body)))))))
  }

pub fn declared_response_length (wire : List Octet) : LengthDecl =
  finish_response_observation (scan UnlimitedHead (Version ResponseHead http11) wire)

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
          match same_name content_length name {
            True ↦ without_length rest canonical;
            False ↦ Cons Field f (without_length rest canonical)
          }
      }
  }

fn succ_decimal (digits : List Nat) : List Nat =
  match digits {
    Nil ↦ Cons Nat (Suc Zero) (Nil Nat);
    Cons d rest ↦
      match same_nat d n9 {
        True ↦ Cons Nat Zero (succ_decimal rest);
        False ↦ Cons Nat (Suc d) rest
      }
  }

fn decimal_rev (n : Nat) : List Nat =
  match n {
    Zero ↦ Cons Nat Zero (Nil Nat);
    Suc k ↦ succ_decimal (decimal_rev k)
  }

fn write_digits (digits : List Nat) (acc : List Octet) : List Octet =
  match digits {
    Nil ↦ acc;
    Cons d rest ↦ write_digits rest (Cons Octet (digit_octet d) acc)
  }

fn render_decimal (n : Nat) : List Octet = write_digits (decimal_rev n) (Nil Octet)

fn octet_eq (x : Octet) (y : Octet) : Bool =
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

fn is_value_edge (o : Octet) : Bool =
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

fn trim_front (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ Nil Octet;
    Cons o rest ↦
      match is_ows o {
        True ↦ trim_front rest;
        False ↦ Cons Octet o rest
      }
  }

fn trim_back (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ Nil Octet;
    Cons o rest ↦ trim_back_step o (trim_back rest)
  }

fn trim_back_step (o : Octet) (rest : List Octet) : List Octet =
  match rest {
    Nil ↦
      match is_ows o {
        True ↦ Nil Octet;
        False ↦ Cons Octet o (Nil Octet)
      };
    Cons x tail ↦ Cons Octet o (Cons Octet x tail)
  }

fn snoc (a : Type) (xs : List a) (x : a) : List a = list_append a xs (Cons a x (Nil a))

fn is_decimal (o : Octet) : Bool = within n48 n57 (octet_code o)

fn drop_zeroes (xs : List Octet) : List Octet =
  match xs {
    Nil ↦ Nil Octet;
    Cons o rest ↦
      match octet_eq o digit_zero {
        True ↦ drop_zeroes rest;
        False ↦ Cons Octet o rest
      }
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
      match same_name transfer_encoding name {
        True ↦ BadLength;
        False ↦
          match same_name content_length name {
            False ↦ acc;
            True ↦ add_length single acc (trim_back (trim_front value))
          }
      }
  }

fn add_length (single : Bool) (acc : Framing) (value : List Octet) : Framing =
  match word_ok is_decimal value {
    False ↦ BadLength;
    True ↦ merge_digits single acc (drop_zeroes value)
  }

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
    Cons o rest ↦ full_decimal (add (mul acc n10) (digit_nat o)) rest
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
  match classify_lengths False NoLength fs {
    BadLength ↦ ReadRefused RefusedMalformed;
    NoLength ↦ ReadRequest (MkRequest m t fs (Nil Octet)) rest;
    DecimalLength digits ↦
      match capped_decimal (Suc limit) (Suc limit) digits {
        Zero ↦ ReadRefused RefusedBodyTooLarge;
        Suc room ↦
          match split_exact (sub limit room) rest {
            SplitShort ↦ ReadIncomplete;
            SplitDone body after ↦ ReadRequest (MkRequest m t fs body) after
          }
      }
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

fn check_status (n : Nat) : Bool =
  bool_and
    (within n200 n599 n)
    (bool_not (bool_or (same_nat n n204) (bool_or (same_nat n n205) (same_nat n n304))))

fn same_nat (x : Nat) (y : Nat) : Bool = bool_and (leq_nat x y) (leq_nat y x)

fn after_version (tag : HeadTag) (o : Octet) : Advance =
  match tag {
    RequestHead m t ↦ expect_octet o cr (AwaitLf (FieldStart tag (Nil Field)));
    ResponseHead ↦ expect_octet o sp (StatusDigit n3 Zero)
  }

fn advance_status (pending : Nat) (status : Nat) (o : Octet) : Advance =
  match pending {
    Suc k ↦
      match is_decimal o {
        True ↦ ContinueHead (StatusDigit k (add (mul status n10) (digit_nat o)));
        False ↦ BadHead
      };
    Zero ↦
      match check_status status {
        True ↦ expect_octet o sp (ReasonWord (Nil Octet));
        False ↦ BadHead
      }
  }

fn advance_reason (reason : List Octet) (o : Octet) : Advance =
  match octet_eq o cr {
    True ↦
      match reason_ok reason {
        True ↦ ContinueHead (AwaitLf (FieldStart ResponseHead (Nil Field)));
        False ↦ BadHead
      };
    False ↦
      match bool_and (is_ascii o) (is_value o) {
        True ↦ ContinueHead (ReasonWord (snoc Octet reason o));
        False ↦ BadHead
      }
  }

fn advance_field (tag : HeadTag) (fs : List Field) (o : Octet) : Advance =
  match octet_eq o cr {
    True ↦ ContinueHead (HeadEnd tag fs);
    False ↦
      match is_tchar o {
        True ↦ ContinueHead (NameWord tag fs (Cons Octet o (Nil Octet)));
        False ↦ BadHead
      }
  }

fn advance_value
      (tag : HeadTag) (fs : List Field) (name : List Octet) (value : List Octet) (o : Octet)
    : Advance =
  match octet_eq o cr {
    True ↦
      ContinueHead
        (AwaitLf
          (FieldStart tag (snoc Field fs (MkField name (trim_back (trim_front value))))));
    False ↦
      match is_value o {
        True ↦ ContinueHead (ValueWord tag fs name (snoc Octet value o));
        False ↦ BadHead
      }
  }

fn advance (ph : Phase) (o : Octet) : Advance =
  match ph {
    MethodStart ↦
      match is_tchar o {
        True ↦ ContinueHead (MethodWord (Cons Octet o (Nil Octet)));
        False ↦ BadHead
      };
    MethodWord m ↦
      match octet_eq o sp {
        True ↦ ContinueHead (TargetStart m);
        False ↦
          match is_tchar o {
            True ↦ ContinueHead (MethodWord (snoc Octet m o));
            False ↦ BadHead
          }
      };
    TargetStart m ↦
      match is_target o {
        True ↦ ContinueHead (TargetWord m (Cons Octet o (Nil Octet)));
        False ↦ BadHead
      };
    TargetWord m t ↦
      match octet_eq o sp {
        True ↦ ContinueHead (Version (RequestHead m t) http11);
        False ↦
          match is_target o {
            True ↦ ContinueHead (TargetWord m (snoc Octet t o));
            False ↦ BadHead
          }
      };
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
      match octet_eq o colon {
        True ↦ ContinueHead (ValueWord tag fs n (Nil Octet));
        False ↦
          match is_tchar o {
            True ↦ ContinueHead (NameWord tag fs (snoc Octet n o));
            False ↦ BadHead
          }
      };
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

fn digit_octet (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet False False False False True True False False;
    Suc rest ↦ digit_octet_1 rest
  }

fn digit_octet_1 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet True False False False True True False False;
    Suc rest ↦ digit_octet_2 rest
  }

fn digit_octet_2 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet False True False False True True False False;
    Suc rest ↦ digit_octet_3 rest
  }

fn digit_octet_3 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet True True False False True True False False;
    Suc rest ↦ digit_octet_4 rest
  }

fn digit_octet_4 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet False False True False True True False False;
    Suc rest ↦ digit_octet_5 rest
  }

fn digit_octet_5 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet True False True False True True False False;
    Suc rest ↦ digit_octet_6 rest
  }

fn digit_octet_6 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet False True True False True True False False;
    Suc rest ↦ digit_octet_7 rest
  }

fn digit_octet_7 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet True True True False True True False False;
    Suc rest ↦ digit_octet_8 rest
  }

fn digit_octet_8 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet False False False True True True False False;
    Suc rest ↦ digit_octet_9 rest
  }

fn digit_octet_9 (d : Nat) : Octet =
  match d {
    Zero ↦ MkOctet True False False True True True False False;
    Suc rest ↦ digit_zero
  }
```

## 3. Using it

Pass separate head and body allowances to `read_request`. Incomplete means the
current input can be extended. A refusal distinguishes malformed input, head
exhaustion, and a declared body over budget. The response writer recomputes its
length from the body rather than trusting fields supplied by the caller.

## 4. Laws & proofs

The open completion laws are not yet checked in this work-in-progress entry.

## 5. Design notes

The head scanner charges an octet before inspecting it. It stops at the blank
CRLF, leaving body and pipeline bytes untouched. The request decision checks
all declaration spellings and agreement before arithmetic. During its decimal
fold the state is the room below the cap. An incoming digit spends nine times
the prior value, then the digit, to implement a multiply-add with saturation.
Only the observer constructs an unbounded declared length.

## 6. References

- Ken specification, chapter 75: operations, grammar, and completion laws.
- [RFC 9110 §5.6.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-5.6.2):
  the exact token alphabet.

## 7. Trust & derivation

The inputs are the structural `Octet` from `Protocol.Encoding.Varint`,
booleans, lists, and natural numbers. This package does not define a trusted
adapter from host bytes or use host effects.
