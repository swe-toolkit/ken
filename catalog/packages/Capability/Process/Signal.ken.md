# Signal operands

`Capability.Process.Signal` reads a raw operand as an optional Linux signal
number. It is pure: parsing does not select a process, send a signal, or
produce a diagnostic. The public name table records names and aliases for
clients that need the recognized spellings.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Process tools use operands such as `TERM`, `sigterm`, `15`, and `RTMAX-30`.
The parser returns the number alone. A caller of `Capability.Process.Child`
checks separately whether its operation can express that number.

## Definition

The public reader and table come first; their laws precede the private
reader and its proof helpers. The byte fold changes only ASCII lowercase
letters. The dispatch distinguishes bare operands from operands with one
`SIG` prefix, so the bare decimal exit-status convention never leaks into
prefixed decimal parsing. See the [contract](#references) for the exact
value rules. The checked law declarations follow the table; the explanation
below distinguishes their proof evidence from external observations.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_or, uint8_deceq_eq)

import Core.Logic.And (Both)

import Core.Logic.Compare (list_eq)

import Core.Logic.Conjunction (And)

import Core.Logic.Transport (cong, trans)

import Data.Collections.Derived (list_all, list_append)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order (lt_nat, sub)

import Data.Text.Lines (is_ascii_space)

pub fn parse_signal (operand : List UInt8) : Option Nat = parse_folded (ascii_upper operand)

pub const signal_name_table : List (Prod (List UInt8) Nat) = table_exit

pub theorem parse_signal_bounded
      (xs : List UInt8) (n : Nat)
    : Equal (Option Nat) (parse_signal xs) (Some Nat n) → IsTrue (lt_nat n num65) =
  finish_bounded (bare_route (ascii_upper xs) (lead (ascii_upper xs))) n

pub theorem parse_signal_ascii_case
      (xs : List UInt8)
    : Equal (Option Nat) (parse_signal (ascii_upper xs)) (parse_signal xs) =
  cong
    (List UInt8)
    (Option Nat)
    (ascii_upper (ascii_upper xs))
    (ascii_upper xs)
    parse_folded
    (upper_list_stable xs)

pub theorem parse_signal_sig_prefix
      (xs : List UInt8)
    : Equal
        (Option Nat)
        (parse_signal (list_append UInt8 sig_prefix xs))
        (prefix_expected (ascii_upper xs) (lead (ascii_upper xs))) =
  prefix_case (ascii_upper xs) (lead (ascii_upper xs))

pub theorem parse_signal_decimal
      (xs : List UInt8)
    : IsTrue (digit_led (ascii_upper xs))
      → Equal (Option Nat) (parse_signal xs) (status_decimal xs) =
  decimal_case (ascii_upper xs) (lead (ascii_upper xs))

pub theorem parse_signal_sig_decimal_agrees
      (xs : List UInt8) (n : Nat)
    : Equal (Option Nat) (small_decimal xs) (Some Nat n)
      → And
        (Equal (Option Nat) (parse_signal (list_append UInt8 sig_prefix xs)) (Some Nat n))
        (Equal (Option Nat) (parse_signal xs) (Some Nat n)) =
  signal_agreement (ascii_upper xs) (lead (ascii_upper xs)) n

pub theorem parse_signal_leading_zero
      (xs : List UInt8)
    : IsTrue (digit_led (ascii_upper xs))
      → Equal (Option Nat) (parse_signal (Cons UInt8 zero_byte xs)) (parse_signal xs) =
  leading_zero_case (ascii_upper xs) (lead (ascii_upper xs))

pub theorem parse_signal_name_table : list_all SignalEntry named_proposition signal_name_table =
  names_from_exit

pub theorem parse_signal_rt
      (off : List UInt8)
    : And
        (Equal
          (Option Nat)
          (parse_signal (list_append UInt8 rt_min_prefix off))
          (rt_signal num34 off))
        (Equal
          (Option Nat)
          (parse_signal (list_append UInt8 rt_max_prefix off))
          (rt_signal num64 off)) =
  (Refl, Refl)

pub theorem parse_signal_names_exact
      (xs : List UInt8)
    : IsTrue (name_led (ascii_upper xs))
      → Equal (Option Nat) (parse_signal xs) (lookup_name (ascii_upper xs) signal_name_table) =
  exact_name_case (ascii_upper xs) (lead (ascii_upper xs))

pub theorem parse_signal_refuses_other
      (xs : List UInt8)
    : IsTrue (other_led (ascii_upper xs)) → Equal (Option Nat) (parse_signal xs) (None Nat) =
  other_case (ascii_upper xs) (lead (ascii_upper xs))

fn status_decimal (xs : List UInt8) : Option Nat =
  status_kind (ascii_upper xs) (lead (ascii_upper xs))

fn small_decimal (xs : List UInt8) : Option Nat =
  small_kind (ascii_upper xs) (lead (ascii_upper xs))

fn digit_led (xs : List UInt8) : Bool = digit_kind (lead xs)

fn name_led (xs : List UInt8) : Bool = name_kind (lead xs)

fn other_led (xs : List UInt8) : Bool = other_kind (lead xs)

fn prefix_expected (folded : List UInt8) (k : SignalLead) : Option Nat =
  match k {
    PrefixLead rest ↦ None Nat;
    DecimalLead ↦ small_kind folded k;
    RtMinLead off ↦ finish (bare_route folded k);
    RtMaxLead off ↦ finish (bare_route folded k);
    NameLead ↦ finish (bare_route folded k);
    OtherLead ↦ finish (bare_route folded k)
  }

fn rt_signal (base : Nat) (off : List UInt8) : Option Nat =
  finish (rt_raw base (ascii_upper off))

fn named_proposition (entry : SignalEntry) : Omega =
  match entry {
    MkProd name n ↦
      And
        (Equal (Option Nat) (parse_signal name) (Some Nat n))
        (Equal (Option Nat) (parse_signal (list_append UInt8 sig_prefix name)) (Some Nat n))
  }

fn status_kind (xs : List UInt8) (k : SignalLead) : Option Nat =
  match digit_kind k {
    False ↦ None Nat;
    True ↦ finish (decimal_raw False (read_digits xs))
  }

fn small_kind (xs : List UInt8) (k : SignalLead) : Option Nat =
  match digit_kind k {
    False ↦ None Nat;
    True ↦ finish (decimal_raw True (read_digits xs))
  }

fn digit_kind (k : SignalLead) : Bool =
  match k {
    PrefixLead rest ↦ False;
    DecimalLead ↦ True;
    RtMinLead off ↦ False;
    RtMaxLead off ↦ False;
    NameLead ↦ False;
    OtherLead ↦ False
  }

fn name_kind (k : SignalLead) : Bool =
  match k {
    PrefixLead rest ↦ False;
    DecimalLead ↦ False;
    RtMinLead off ↦ False;
    RtMaxLead off ↦ False;
    NameLead ↦ True;
    OtherLead ↦ False
  }

fn other_kind (k : SignalLead) : Bool =
  match k {
    PrefixLead rest ↦ False;
    DecimalLead ↦ False;
    RtMinLead off ↦ False;
    RtMaxLead off ↦ False;
    NameLead ↦ False;
    OtherLead ↦ True
  }

fn parse_folded (xs : List UInt8) : Option Nat = finish (bare_route xs (lead xs))

fn bare_route (xs : List UInt8) (kind : SignalLead) : Option Nat =
  match kind {
    PrefixLead after ↦ remainder True after (lead after);
    DecimalLead ↦ decimal_raw False (read_digits xs);
    RtMinLead off ↦ rt_raw num34 off;
    RtMaxLead off ↦ rt_raw num64 off;
    NameLead ↦ lookup_name xs signal_name_table;
    OtherLead ↦ None Nat
  }

fn remainder (prefixed : Bool) (xs : List UInt8) (kind : SignalLead) : Option Nat =
  match kind {
    PrefixLead after ↦ None Nat;
    DecimalLead ↦ decimal_raw prefixed (read_digits xs);
    RtMinLead off ↦ rt_raw num34 off;
    RtMaxLead off ↦ rt_raw num64 off;
    NameLead ↦ lookup_name xs signal_name_table;
    OtherLead ↦ None Nat
  }

fn decimal_raw (prefixed : Bool) (ds : Option (List Nat)) : Option Nat =
  match ds {
    None ↦ None Nat;
    Some digits ↦
      let small : Option Nat =
        bounded_digits num65 Zero digits
      in
        match prefixed {
          True ↦ small;
          False ↦ prefer_small small digits
        }
  }

fn prefer_small (small : Option Nat) (digits : List Nat) : Option Nat =
  match small {
    Some n ↦ Some Nat n;
    None ↦ status_beyond_small (drop_digit_zeros digits)
  }

fn status_beyond_small (digits : List Nat) : Option Nat =
  let count : Nat =
    length Nat digits
  in
    match bool_or
      (lt_nat count num10)
      (bool_and (lt_nat count num11) (lex_le digits max_status)) {
      False ↦ None Nat;
      True ↦
        let residue : Nat =
          low_byte Zero digits
        in
          match lt_nat residue num65 {
            True ↦ Some Nat residue;
            False ↦
              match lt_nat count num4 {
                False ↦ None Nat;
                True ↦
                  match bounded_digits num193 Zero digits {
                    Some n ↦ shell_status n;
                    None ↦ None Nat
                  }
              }
          }
    }

fn shell_status (n : Nat) : Option Nat =
  choose_within (bool_and (lt_nat num127 n) (lt_nat n num193)) (sub n num128)

fn low_byte (acc : Nat) (ds : List Nat) : Nat =
  match ds {
    Nil ↦ acc;
    Cons d rest ↦ low_byte (reduce_low_byte num10 (decimal_shift acc d)) rest
  }

fn reduce_low_byte (fuel : Nat) (n : Nat) : Nat =
  match fuel {
    Zero ↦ n;
    Suc more ↦
      match lt_nat n num256 {
        True ↦ n;
        False ↦ reduce_low_byte more (sub n num256)
      }
  }

fn drop_digit_zeros (ds : List Nat) : List Nat =
  match ds {
    Nil ↦ Nil Nat;
    Cons d rest ↦
      match d {
        Zero ↦ drop_digit_zeros rest;
        Suc k ↦ ds
      }
  }

fn lex_le (ds : List Nat) (limit : List Nat) : Bool =
  match ds {
    Nil ↦ True;
    Cons d rest ↦
      match limit {
        Nil ↦ False;
        Cons bound more ↦
          match lt_nat d bound {
            True ↦ True;
            False ↦
              match lt_nat bound d {
                True ↦ False;
                False ↦ lex_le rest more
              }
          }
      }
  }

fn bounded_digits (limit : Nat) (acc : Nat) (ds : List Nat) : Option Nat =
  match ds {
    Nil ↦ Some Nat acc;
    Cons d rest ↦
      let n : Nat =
        decimal_shift acc d
      in
        match lt_nat n limit {
          True ↦ bounded_digits limit n rest;
          False ↦ None Nat
        }
  }

fn decimal_shift (acc : Nat) (d : Nat) : Nat = add (mul acc num10) d

fn read_digits (xs : List UInt8) : Option (List Nat) =
  match xs {
    Nil ↦ Some (List Nat) (Nil Nat);
    Cons b rest ↦
      match digit_code b {
        True ↦ extend_digits (digit_number b) (read_digits rest);
        False ↦ None (List Nat)
      }
  }

fn extend_digits (d : Nat) (r : Option (List Nat)) : Option (List Nat) =
  match r {
    None ↦ None (List Nat);
    Some ds ↦ Some (List Nat) (Cons Nat d ds)
  }

fn digit_number (b : UInt8) : Nat =
  match code_is b (49 : Int) {
    True ↦ num1;
    False ↦
      match code_is b (50 : Int) {
        True ↦ num2;
        False ↦
          match code_is b (51 : Int) {
            True ↦ num3;
            False ↦
              match code_is b (52 : Int) {
                True ↦ num4;
                False ↦
                  match code_is b (53 : Int) {
                    True ↦ num5;
                    False ↦
                      match code_is b (54 : Int) {
                        True ↦ num6;
                        False ↦
                          match code_is b (55 : Int) {
                            True ↦ num7;
                            False ↦
                              match code_is b (56 : Int) {
                                True ↦ num8;
                                False ↦
                                  match code_is b (57 : Int) {
                                    True ↦ num9;
                                    False ↦ Zero
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

fn finish (out : Option Nat) : Option Nat =
  match out {
    None ↦ None Nat;
    Some n ↦ choose_within (lt_nat n num65) n
  }

fn choose_within (flag : Bool) (n : Nat) : Option Nat =
  match flag {
    True ↦ Some Nat n;
    False ↦ None Nat
  }

fn rt_raw (base : Nat) (off : List UInt8) : Option Nat =
  match off {
    Nil ↦ Some Nat base;
    Cons b rest ↦ rt_signed base (skip_rt_space off)
  }

fn rt_signed (base : Nat) (xs : List UInt8) : Option Nat =
  match xs {
    Nil ↦ None Nat;
    Cons b rest ↦
      match code_is b (45 : Int) {
        True ↦ rt_delta base True rest;
        False ↦
          match code_is b (43 : Int) {
            True ↦ rt_delta base False rest;
            False ↦ rt_delta base False xs
          }
      }
  }

fn rt_delta (base : Nat) (negative : Bool) (ds : List UInt8) : Option Nat =
  match ds {
    Nil ↦ None Nat;
    Cons b rest ↦
      match read_digits ds {
        None ↦ None Nat;
        Some digits ↦
          match bounded_digits num31 Zero digits {
            None ↦ None Nat;
            Some offset ↦
              let n : Nat =
                match negative {
                  True ↦ sub base offset;
                  False ↦ add base offset
                }
              in
                choose_within (bool_and (lt_nat num33 n) (lt_nat n num65)) n
          }
      }
  }

fn skip_rt_space (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons b rest ↦
      match is_ascii_space b {
        True ↦ skip_rt_space rest;
        False ↦ xs
      }
  }

fn lead (xs : List UInt8) : SignalLead =
  match strip_prefix sig_prefix xs {
    Some rest ↦ PrefixLead rest;
    None ↦
      match strip_prefix rt_min_prefix xs {
        Some rest ↦ RtMinLead rest;
        None ↦
          match strip_prefix rt_max_prefix xs {
            Some rest ↦ RtMaxLead rest;
            None ↦ byte_lead xs
          }
      }
  }

fn byte_lead (xs : List UInt8) : SignalLead =
  match xs {
    Nil ↦ OtherLead;
    Cons b rest ↦
      match digit_code b {
        True ↦ DecimalLead;
        False ↦
          match letter_code b {
            True ↦ NameLead;
            False ↦ OtherLead
          }
      }
  }

fn strip_prefix (prefix : List UInt8) (xs : List UInt8) : Option (List UInt8) =
  match prefix {
    Nil ↦ Some (List UInt8) xs;
    Cons p more ↦
      match xs {
        Nil ↦ None (List UInt8);
        Cons b rest ↦
          match uint8_deceq_eq p b {
            True ↦ strip_prefix more rest;
            False ↦ None (List UInt8)
          }
      }
  }

fn lookup_name (xs : List UInt8) (entries : List SignalEntry) : Option Nat =
  match entries {
    Nil ↦ None Nat;
    Cons entry rest ↦
      match entry {
        MkProd key n ↦
          match list_eq UInt8 uint8_deceq_eq xs key {
            True ↦ Some Nat n;
            False ↦ lookup_name xs rest
          }
      }
  }

data SignalLead =
  PrefixLead (List UInt8)
  | DecimalLead
  | RtMinLead (List UInt8)
  | RtMaxLead (List UInt8)
  | NameLead
  | OtherLead

fn ascii_upper (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons b rest ↦ Cons UInt8 (upper_byte b) (ascii_upper rest)
  }

fn upper_byte (b : UInt8) : UInt8 = choose_upper b (upper_lookup b)

fn choose_upper (b : UInt8) (u : Option Upper) : UInt8 =
  match u {
    None ↦ b;
    Some c ↦ upper_value c
  }

fn upper_lookup (b : UInt8) : Option Upper =
  match code_is b (97 : Int) {
    True ↦ Some Upper UpperA;
    False ↦
      match code_is b (98 : Int) {
        True ↦ Some Upper UpperB;
        False ↦
          match code_is b (99 : Int) {
            True ↦ Some Upper UpperC;
            False ↦
              match code_is b (100 : Int) {
                True ↦ Some Upper UpperD;
                False ↦
                  match code_is b (101 : Int) {
                    True ↦ Some Upper UpperE;
                    False ↦ upper_lookup_f b
                  }
              }
          }
      }
  }

fn upper_lookup_f (b : UInt8) : Option Upper =
  match code_is b (102 : Int) {
    True ↦ Some Upper UpperF;
    False ↦
      match code_is b (103 : Int) {
        True ↦ Some Upper UpperG;
        False ↦
          match code_is b (104 : Int) {
            True ↦ Some Upper UpperH;
            False ↦
              match code_is b (105 : Int) {
                True ↦ Some Upper UpperI;
                False ↦
                  match code_is b (106 : Int) {
                    True ↦ Some Upper UpperJ;
                    False ↦ upper_lookup_k b
                  }
              }
          }
      }
  }

fn upper_lookup_k (b : UInt8) : Option Upper =
  match code_is b (107 : Int) {
    True ↦ Some Upper UpperK;
    False ↦
      match code_is b (108 : Int) {
        True ↦ Some Upper UpperL;
        False ↦
          match code_is b (109 : Int) {
            True ↦ Some Upper UpperM;
            False ↦
              match code_is b (110 : Int) {
                True ↦ Some Upper UpperN;
                False ↦
                  match code_is b (111 : Int) {
                    True ↦ Some Upper UpperO;
                    False ↦ upper_lookup_p b
                  }
              }
          }
      }
  }

fn upper_lookup_p (b : UInt8) : Option Upper =
  match code_is b (112 : Int) {
    True ↦ Some Upper UpperP;
    False ↦
      match code_is b (113 : Int) {
        True ↦ Some Upper UpperQ;
        False ↦
          match code_is b (114 : Int) {
            True ↦ Some Upper UpperR;
            False ↦
              match code_is b (115 : Int) {
                True ↦ Some Upper UpperS;
                False ↦
                  match code_is b (116 : Int) {
                    True ↦ Some Upper UpperT;
                    False ↦ upper_lookup_u b
                  }
              }
          }
      }
  }

fn upper_lookup_u (b : UInt8) : Option Upper =
  match code_is b (117 : Int) {
    True ↦ Some Upper UpperU;
    False ↦
      match code_is b (118 : Int) {
        True ↦ Some Upper UpperV;
        False ↦
          match code_is b (119 : Int) {
            True ↦ Some Upper UpperW;
            False ↦
              match code_is b (120 : Int) {
                True ↦ Some Upper UpperX;
                False ↦
                  match code_is b (121 : Int) {
                    True ↦ Some Upper UpperY;
                    False ↦ upper_lookup_z b
                  }
              }
          }
      }
  }

fn upper_lookup_z (b : UInt8) : Option Upper =
  match code_is b (122 : Int) {
    True ↦ Some Upper UpperZ;
    False ↦ None Upper
  }

fn upper_value (u : Upper) : UInt8 =
  match u {
    UpperA ↦ (65 : UInt8);
    UpperB ↦ (66 : UInt8);
    UpperC ↦ (67 : UInt8);
    UpperD ↦ (68 : UInt8);
    UpperE ↦ (69 : UInt8);
    UpperF ↦ (70 : UInt8);
    UpperG ↦ (71 : UInt8);
    UpperH ↦ (72 : UInt8);
    UpperI ↦ (73 : UInt8);
    UpperJ ↦ (74 : UInt8);
    UpperK ↦ (75 : UInt8);
    UpperL ↦ (76 : UInt8);
    UpperM ↦ (77 : UInt8);
    UpperN ↦ (78 : UInt8);
    UpperO ↦ (79 : UInt8);
    UpperP ↦ (80 : UInt8);
    UpperQ ↦ (81 : UInt8);
    UpperR ↦ (82 : UInt8);
    UpperS ↦ (83 : UInt8);
    UpperT ↦ (84 : UInt8);
    UpperU ↦ (85 : UInt8);
    UpperV ↦ (86 : UInt8);
    UpperW ↦ (87 : UInt8);
    UpperX ↦ (88 : UInt8);
    UpperY ↦ (89 : UInt8);
    UpperZ ↦ (90 : UInt8)
  }

data Upper =
  UpperA
  | UpperB
  | UpperC
  | UpperD
  | UpperE
  | UpperF
  | UpperG
  | UpperH
  | UpperI
  | UpperJ
  | UpperK
  | UpperL
  | UpperM
  | UpperN
  | UpperO
  | UpperP
  | UpperQ
  | UpperR
  | UpperS
  | UpperT
  | UpperU
  | UpperV
  | UpperW
  | UpperX
  | UpperY
  | UpperZ

fn code_is (b : UInt8) (n : Int) : Bool = eq_int (uint8_to_int b) n

fn interval (a : Int) (b : Int) (c : Int) : Bool = bool_and (leq_int a c) (leq_int c b)

fn digit_code (b : UInt8) : Bool = interval (48 : Int) (57 : Int) (uint8_to_int b)

fn letter_code (b : UInt8) : Bool = interval (65 : Int) (90 : Int) (uint8_to_int b)

fn named (name : List UInt8) (n : Nat) : SignalEntry = MkProd (List UInt8) Nat name n

def SignalEntry = Prod (List UInt8) Nat

theorem upper_literal_stable
      (x : Upper)
    : Equal UInt8 (upper_byte (upper_value x)) (upper_value x) =
  match x {
    UpperA ↦ Proved;
    UpperB ↦ Proved;
    UpperC ↦ Proved;
    UpperD ↦ Proved;
    UpperE ↦ Proved;
    UpperF ↦ Proved;
    UpperG ↦ Proved;
    UpperH ↦ Proved;
    UpperI ↦ Proved;
    UpperJ ↦ Proved;
    UpperK ↦ Proved;
    UpperL ↦ Proved;
    UpperM ↦ Proved;
    UpperN ↦ Proved;
    UpperO ↦ Proved;
    UpperP ↦ Proved;
    UpperQ ↦ Proved;
    UpperR ↦ Proved;
    UpperS ↦ Proved;
    UpperT ↦ Proved;
    UpperU ↦ Proved;
    UpperV ↦ Proved;
    UpperW ↦ Proved;
    UpperX ↦ Proved;
    UpperY ↦ Proved;
    UpperZ ↦ Proved
  }

theorem upper_choice_stable
      (b : UInt8) (u : Option Upper)
    : Equal (Option Upper) (upper_lookup b) u
      → Equal UInt8 (upper_byte (choose_upper b u)) (choose_upper b u) =
  match u {
    None ↦ λe. cong (Option Upper) UInt8 (upper_lookup b) (None Upper) (choose_upper b) e;
    Some c ↦ λe. upper_literal_stable c
  }

theorem upper_list_stable
      (xs : List UInt8)
    : Equal (List UInt8) (ascii_upper (ascii_upper xs)) (ascii_upper xs) =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      trans
        (List UInt8)
        (Cons UInt8 (upper_byte (upper_byte b)) (ascii_upper (ascii_upper rest)))
        (Cons UInt8 (upper_byte b) (ascii_upper (ascii_upper rest)))
        (Cons UInt8 (upper_byte b) (ascii_upper rest))
        (cong
          UInt8
          (List UInt8)
          (upper_byte (upper_byte b))
          (upper_byte b)
          (λhead. Cons UInt8 head (ascii_upper (ascii_upper rest)))
          (upper_choice_stable b (upper_lookup b) Refl))
        (cong
          (List UInt8)
          (List UInt8)
          (ascii_upper (ascii_upper rest))
          (ascii_upper rest)
          (λtail. Cons UInt8 (upper_byte b) tail)
          (upper_list_stable rest))
  }

theorem choose_bounded
      (v : Nat) (flag : Bool) (n : Nat)
    : Equal Bool (lt_nat v num65) flag
      → Equal (Option Nat) (choose_within flag v) (Some Nat n)
      → IsTrue (lt_nat n num65) =
  match flag {
    False ↦ λguard. λok. absurd ok;
    True ↦ λguard. λok. J (λx _. IsTrue (lt_nat x num65)) guard ok
  }

theorem finish_bounded
      (out : Option Nat) (n : Nat)
    : Equal (Option Nat) (finish out) (Some Nat n) → IsTrue (lt_nat n num65) =
  match out {
    None ↦ λok. absurd ok;
    Some v ↦ choose_bounded v (lt_nat v num65) n Refl
  }

theorem prefix_case
      (xs : List UInt8) (k : SignalLead)
    : Equal (Option Nat) (finish (remainder True xs k)) (prefix_expected xs k) =
  match k {
    PrefixLead rest ↦ Proved;
    DecimalLead ↦ Refl;
    RtMinLead off ↦ Refl;
    RtMaxLead off ↦ Refl;
    NameLead ↦ Refl;
    OtherLead ↦ Proved
  }

theorem decimal_case
      (xs : List UInt8) (k : SignalLead)
    : IsTrue (digit_kind k) → Equal (Option Nat) (finish (bare_route xs k)) (status_kind xs k) =
  match k {
    PrefixLead rest ↦ λno. absurd no;
    DecimalLead ↦ λok. Refl;
    RtMinLead off ↦ λno. absurd no;
    RtMaxLead off ↦ λno. absurd no;
    NameLead ↦ λno. absurd no;
    OtherLead ↦ λno. absurd no
  }

theorem agreement_with
      (digits : List Nat) (small : Option Nat) (n : Nat)
    : Equal (Option Nat) (finish small) (Some Nat n)
      → Equal (Option Nat) (finish (prefer_small small digits)) (Some Nat n) =
  match small {
    None ↦ λno. absurd no;
    Some v ↦ λok. ok
  }

theorem agreement_digits
      (ds : Option (List Nat)) (n : Nat)
    : Equal (Option Nat) (finish (decimal_raw True ds)) (Some Nat n)
      → Equal (Option Nat) (finish (decimal_raw False ds)) (Some Nat n) =
  match ds {
    None ↦ λno. absurd no;
    Some digits ↦ agreement_with digits (bounded_digits num65 Zero digits) n
  }

theorem signal_agreement
      (xs : List UInt8) (k : SignalLead) (n : Nat)
    : Equal (Option Nat) (small_kind xs k) (Some Nat n)
      → And
        (Equal (Option Nat) (finish (remainder True xs k)) (Some Nat n))
        (Equal (Option Nat) (finish (bare_route xs k)) (Some Nat n)) =
  match k {
    PrefixLead rest ↦ λno. absurd no;
    DecimalLead ↦ λok. (ok, agreement_digits (read_digits xs) n ok);
    RtMinLead off ↦ λno. absurd no;
    RtMaxLead off ↦ λno. absurd no;
    NameLead ↦ λno. absurd no;
    OtherLead ↦ λno. absurd no
  }

theorem prefer_zero
      (small : Option Nat) (digits : List Nat)
    : Equal
        (Option Nat)
        (prefer_small small (Cons Nat Zero digits))
        (prefer_small small digits) =
  match small {
    None ↦ Refl;
    Some n ↦ Refl
  }

theorem decimal_zero
      (ds : Option (List Nat))
    : Equal
        (Option Nat)
        (finish (decimal_raw False (extend_digits Zero ds)))
        (finish (decimal_raw False ds)) =
  match ds {
    None ↦ Proved;
    Some digits ↦
      cong
        (Option Nat)
        (Option Nat)
        (prefer_small (bounded_digits num65 Zero digits) (Cons Nat Zero digits))
        (prefer_small (bounded_digits num65 Zero digits) digits)
        finish
        (prefer_zero (bounded_digits num65 Zero digits) digits)
  }

theorem leading_zero_case
      (xs : List UInt8) (k : SignalLead)
    : IsTrue (digit_kind k)
      → Equal
        (Option Nat)
        (finish (decimal_raw False (extend_digits Zero (read_digits xs))))
        (finish (bare_route xs k)) =
  match k {
    PrefixLead rest ↦ λno. absurd no;
    DecimalLead ↦ λok. decimal_zero (read_digits xs);
    RtMinLead off ↦ λno. absurd no;
    RtMaxLead off ↦ λno. absurd no;
    NameLead ↦ λno. absurd no;
    OtherLead ↦ λno. absurd no
  }

theorem other_case
      (xs : List UInt8) (k : SignalLead)
    : IsTrue (other_kind k) → Equal (Option Nat) (finish (bare_route xs k)) (None Nat) =
  match k {
    PrefixLead rest ↦ λno. absurd no;
    DecimalLead ↦ λno. absurd no;
    RtMinLead off ↦ λno. absurd no;
    RtMaxLead off ↦ λno. absurd no;
    NameLead ↦ λno. absurd no;
    OtherLead ↦ λok. Proved
  }

fn entry_in_range (entry : SignalEntry) : Omega =
  match entry {
    MkProd key n ↦ IsTrue (lt_nat n num65)
  }

fn name_value (hit : Bool) (n : Nat) (fallback : Option Nat) : Option Nat =
  match hit {
    True ↦ Some Nat n;
    False ↦ fallback
  }

theorem finish_some
      (n : Nat) (within : IsTrue (lt_nat n num65))
    : Equal (Option Nat) (finish (Some Nat n)) (Some Nat n) =
  cong Bool (Option Nat) (lt_nat n num65) True (λflag. choose_within flag n) within

theorem finish_name_value
      (n : Nat) (hit : Bool) (fallback : Option Nat)
    : IsTrue (lt_nat n num65)
      → Equal (Option Nat) (finish fallback) fallback
      → Equal (Option Nat) (finish (name_value hit n fallback)) (name_value hit n fallback) =
  match hit {
    True ↦ λrange. λprior. finish_some n range;
    False ↦ λrange. λprior. prior
  }

fn lookup_unchanged (xs : List UInt8) (entries : List SignalEntry) : Omega =
  Equal (Option Nat) (finish (lookup_name xs entries)) (lookup_name xs entries)

theorem finish_name_cons
      (xs : List UInt8) (entry : SignalEntry) (rest : List SignalEntry)
    : entry_in_range entry
      → lookup_unchanged xs rest
      → lookup_unchanged xs (Cons SignalEntry entry rest) =
  match entry {
    MkProd key n ↦
      finish_name_value n (list_eq UInt8 uint8_deceq_eq xs key) (lookup_name xs rest)
  }

theorem finish_lookup
      (xs : List UInt8) (entries : List SignalEntry)
    : list_all SignalEntry entry_in_range entries → lookup_unchanged xs entries =
  match entries {
    Nil ↦ λranges. Proved;
    Cons entry rest ↦
      λranges.
        elim_trunc
          (lookup_unchanged xs (Cons SignalEntry entry rest))
          (λrow.
            match row {
              Both range later ↦
                finish_name_cons xs entry rest range (finish_lookup xs rest later)
            })
          ranges
  }

theorem exact_name_case
      (xs : List UInt8) (k : SignalLead)
    : IsTrue (name_kind k)
      → Equal (Option Nat) (finish (bare_route xs k)) (lookup_name xs signal_name_table) =
  match k {
    PrefixLead rest ↦ λno. absurd no;
    DecimalLead ↦ λno. absurd no;
    RtMinLead off ↦ λno. absurd no;
    RtMaxLead off ↦ λno. absurd no;
    NameLead ↦ λok. finish_lookup xs signal_name_table ranges_from_exit;
    OtherLead ↦ λno. absurd no
  }

theorem all_named_cons
      (claim : SignalEntry → Omega) (entry : SignalEntry) (rest : List SignalEntry)
    : claim entry
      → list_all SignalEntry claim rest
      → list_all SignalEntry claim (Cons SignalEntry entry rest) =
  λhead. λtail. trunc_intro (Both (claim entry) (list_all SignalEntry claim rest) head tail)

theorem names_from_end : list_all SignalEntry named_proposition table_end = Proved

theorem ranges_from_end : list_all SignalEntry entry_in_range table_end = Proved

theorem names_from_sys : list_all SignalEntry named_proposition table_sys =
  all_named_cons named_proposition entry_sys table_end (Proved, Proved) names_from_end

theorem ranges_from_sys : list_all SignalEntry entry_in_range table_sys =
  all_named_cons entry_in_range entry_sys table_end Proved ranges_from_end

theorem names_from_pwr : list_all SignalEntry named_proposition table_pwr =
  all_named_cons named_proposition entry_pwr table_sys (Proved, Proved) names_from_sys

theorem ranges_from_pwr : list_all SignalEntry entry_in_range table_pwr =
  all_named_cons entry_in_range entry_pwr table_sys Proved ranges_from_sys

theorem names_from_poll : list_all SignalEntry named_proposition table_poll =
  all_named_cons named_proposition entry_poll table_pwr (Proved, Proved) names_from_pwr

theorem ranges_from_poll : list_all SignalEntry entry_in_range table_poll =
  all_named_cons entry_in_range entry_poll table_pwr Proved ranges_from_pwr

theorem names_from_io : list_all SignalEntry named_proposition table_io =
  all_named_cons named_proposition entry_io table_poll (Proved, Proved) names_from_poll

theorem ranges_from_io : list_all SignalEntry entry_in_range table_io =
  all_named_cons entry_in_range entry_io table_poll Proved ranges_from_poll

theorem names_from_winch : list_all SignalEntry named_proposition table_winch =
  all_named_cons named_proposition entry_winch table_io (Proved, Proved) names_from_io

theorem ranges_from_winch : list_all SignalEntry entry_in_range table_winch =
  all_named_cons entry_in_range entry_winch table_io Proved ranges_from_io

theorem names_from_prof : list_all SignalEntry named_proposition table_prof =
  all_named_cons named_proposition entry_prof table_winch (Proved, Proved) names_from_winch

theorem ranges_from_prof : list_all SignalEntry entry_in_range table_prof =
  all_named_cons entry_in_range entry_prof table_winch Proved ranges_from_winch

theorem names_from_vtalrm : list_all SignalEntry named_proposition table_vtalrm =
  all_named_cons named_proposition entry_vtalrm table_prof (Proved, Proved) names_from_prof

theorem ranges_from_vtalrm : list_all SignalEntry entry_in_range table_vtalrm =
  all_named_cons entry_in_range entry_vtalrm table_prof Proved ranges_from_prof

theorem names_from_xfsz : list_all SignalEntry named_proposition table_xfsz =
  all_named_cons named_proposition entry_xfsz table_vtalrm (Proved, Proved) names_from_vtalrm

theorem ranges_from_xfsz : list_all SignalEntry entry_in_range table_xfsz =
  all_named_cons entry_in_range entry_xfsz table_vtalrm Proved ranges_from_vtalrm

theorem names_from_xcpu : list_all SignalEntry named_proposition table_xcpu =
  all_named_cons named_proposition entry_xcpu table_xfsz (Proved, Proved) names_from_xfsz

theorem ranges_from_xcpu : list_all SignalEntry entry_in_range table_xcpu =
  all_named_cons entry_in_range entry_xcpu table_xfsz Proved ranges_from_xfsz

theorem names_from_urg : list_all SignalEntry named_proposition table_urg =
  all_named_cons named_proposition entry_urg table_xcpu (Proved, Proved) names_from_xcpu

theorem ranges_from_urg : list_all SignalEntry entry_in_range table_urg =
  all_named_cons entry_in_range entry_urg table_xcpu Proved ranges_from_xcpu

theorem names_from_ttou : list_all SignalEntry named_proposition table_ttou =
  all_named_cons named_proposition entry_ttou table_urg (Proved, Proved) names_from_urg

theorem ranges_from_ttou : list_all SignalEntry entry_in_range table_ttou =
  all_named_cons entry_in_range entry_ttou table_urg Proved ranges_from_urg

theorem names_from_ttin : list_all SignalEntry named_proposition table_ttin =
  all_named_cons named_proposition entry_ttin table_ttou (Proved, Proved) names_from_ttou

theorem ranges_from_ttin : list_all SignalEntry entry_in_range table_ttin =
  all_named_cons entry_in_range entry_ttin table_ttou Proved ranges_from_ttou

theorem names_from_tstp : list_all SignalEntry named_proposition table_tstp =
  all_named_cons named_proposition entry_tstp table_ttin (Proved, Proved) names_from_ttin

theorem ranges_from_tstp : list_all SignalEntry entry_in_range table_tstp =
  all_named_cons entry_in_range entry_tstp table_ttin Proved ranges_from_ttin

theorem names_from_stop : list_all SignalEntry named_proposition table_stop =
  all_named_cons named_proposition entry_stop table_tstp (Proved, Proved) names_from_tstp

theorem ranges_from_stop : list_all SignalEntry entry_in_range table_stop =
  all_named_cons entry_in_range entry_stop table_tstp Proved ranges_from_tstp

theorem names_from_cont : list_all SignalEntry named_proposition table_cont =
  all_named_cons named_proposition entry_cont table_stop (Proved, Proved) names_from_stop

theorem ranges_from_cont : list_all SignalEntry entry_in_range table_cont =
  all_named_cons entry_in_range entry_cont table_stop Proved ranges_from_stop

theorem names_from_cld : list_all SignalEntry named_proposition table_cld =
  all_named_cons named_proposition entry_cld table_cont (Proved, Proved) names_from_cont

theorem ranges_from_cld : list_all SignalEntry entry_in_range table_cld =
  all_named_cons entry_in_range entry_cld table_cont Proved ranges_from_cont

theorem names_from_chld : list_all SignalEntry named_proposition table_chld =
  all_named_cons named_proposition entry_chld table_cld (Proved, Proved) names_from_cld

theorem ranges_from_chld : list_all SignalEntry entry_in_range table_chld =
  all_named_cons entry_in_range entry_chld table_cld Proved ranges_from_cld

theorem names_from_stkflt : list_all SignalEntry named_proposition table_stkflt =
  all_named_cons named_proposition entry_stkflt table_chld (Proved, Proved) names_from_chld

theorem ranges_from_stkflt : list_all SignalEntry entry_in_range table_stkflt =
  all_named_cons entry_in_range entry_stkflt table_chld Proved ranges_from_chld

theorem names_from_term : list_all SignalEntry named_proposition table_term =
  all_named_cons named_proposition entry_term table_stkflt (Proved, Proved) names_from_stkflt

theorem ranges_from_term : list_all SignalEntry entry_in_range table_term =
  all_named_cons entry_in_range entry_term table_stkflt Proved ranges_from_stkflt

theorem names_from_alrm : list_all SignalEntry named_proposition table_alrm =
  all_named_cons named_proposition entry_alrm table_term (Proved, Proved) names_from_term

theorem ranges_from_alrm : list_all SignalEntry entry_in_range table_alrm =
  all_named_cons entry_in_range entry_alrm table_term Proved ranges_from_term

theorem names_from_pipe : list_all SignalEntry named_proposition table_pipe =
  all_named_cons named_proposition entry_pipe table_alrm (Proved, Proved) names_from_alrm

theorem ranges_from_pipe : list_all SignalEntry entry_in_range table_pipe =
  all_named_cons entry_in_range entry_pipe table_alrm Proved ranges_from_alrm

theorem names_from_usr2 : list_all SignalEntry named_proposition table_usr2 =
  all_named_cons named_proposition entry_usr2 table_pipe (Proved, Proved) names_from_pipe

theorem ranges_from_usr2 : list_all SignalEntry entry_in_range table_usr2 =
  all_named_cons entry_in_range entry_usr2 table_pipe Proved ranges_from_pipe

theorem names_from_segv : list_all SignalEntry named_proposition table_segv =
  all_named_cons named_proposition entry_segv table_usr2 (Proved, Proved) names_from_usr2

theorem ranges_from_segv : list_all SignalEntry entry_in_range table_segv =
  all_named_cons entry_in_range entry_segv table_usr2 Proved ranges_from_usr2

theorem names_from_usr1 : list_all SignalEntry named_proposition table_usr1 =
  all_named_cons named_proposition entry_usr1 table_segv (Proved, Proved) names_from_segv

theorem ranges_from_usr1 : list_all SignalEntry entry_in_range table_usr1 =
  all_named_cons entry_in_range entry_usr1 table_segv Proved ranges_from_segv

theorem names_from_kill : list_all SignalEntry named_proposition table_kill =
  all_named_cons named_proposition entry_kill table_usr1 (Proved, Proved) names_from_usr1

theorem ranges_from_kill : list_all SignalEntry entry_in_range table_kill =
  all_named_cons entry_in_range entry_kill table_usr1 Proved ranges_from_usr1

theorem names_from_fpe : list_all SignalEntry named_proposition table_fpe =
  all_named_cons named_proposition entry_fpe table_kill (Proved, Proved) names_from_kill

theorem ranges_from_fpe : list_all SignalEntry entry_in_range table_fpe =
  all_named_cons entry_in_range entry_fpe table_kill Proved ranges_from_kill

theorem names_from_bus : list_all SignalEntry named_proposition table_bus =
  all_named_cons named_proposition entry_bus table_fpe (Proved, Proved) names_from_fpe

theorem ranges_from_bus : list_all SignalEntry entry_in_range table_bus =
  all_named_cons entry_in_range entry_bus table_fpe Proved ranges_from_fpe

theorem names_from_iot : list_all SignalEntry named_proposition table_iot =
  all_named_cons named_proposition entry_iot table_bus (Proved, Proved) names_from_bus

theorem ranges_from_iot : list_all SignalEntry entry_in_range table_iot =
  all_named_cons entry_in_range entry_iot table_bus Proved ranges_from_bus

theorem names_from_abrt : list_all SignalEntry named_proposition table_abrt =
  all_named_cons named_proposition entry_abrt table_iot (Proved, Proved) names_from_iot

theorem ranges_from_abrt : list_all SignalEntry entry_in_range table_abrt =
  all_named_cons entry_in_range entry_abrt table_iot Proved ranges_from_iot

theorem names_from_trap : list_all SignalEntry named_proposition table_trap =
  all_named_cons named_proposition entry_trap table_abrt (Proved, Proved) names_from_abrt

theorem ranges_from_trap : list_all SignalEntry entry_in_range table_trap =
  all_named_cons entry_in_range entry_trap table_abrt Proved ranges_from_abrt

theorem names_from_ill : list_all SignalEntry named_proposition table_ill =
  all_named_cons named_proposition entry_ill table_trap (Proved, Proved) names_from_trap

theorem ranges_from_ill : list_all SignalEntry entry_in_range table_ill =
  all_named_cons entry_in_range entry_ill table_trap Proved ranges_from_trap

theorem names_from_quit : list_all SignalEntry named_proposition table_quit =
  all_named_cons named_proposition entry_quit table_ill (Proved, Proved) names_from_ill

theorem ranges_from_quit : list_all SignalEntry entry_in_range table_quit =
  all_named_cons entry_in_range entry_quit table_ill Proved ranges_from_ill

theorem names_from_int : list_all SignalEntry named_proposition table_int =
  all_named_cons named_proposition entry_int table_quit (Proved, Proved) names_from_quit

theorem ranges_from_int : list_all SignalEntry entry_in_range table_int =
  all_named_cons entry_in_range entry_int table_quit Proved ranges_from_quit

theorem names_from_hup : list_all SignalEntry named_proposition table_hup =
  all_named_cons named_proposition entry_hup table_int (Proved, Proved) names_from_int

theorem ranges_from_hup : list_all SignalEntry entry_in_range table_hup =
  all_named_cons entry_in_range entry_hup table_int Proved ranges_from_int

theorem names_from_exit : list_all SignalEntry named_proposition table_exit =
  all_named_cons named_proposition entry_exit table_hup (Proved, Proved) names_from_hup

theorem ranges_from_exit : list_all SignalEntry entry_in_range table_exit =
  all_named_cons entry_in_range entry_exit table_hup Proved ranges_from_hup

const sig_prefix : List UInt8 =
  (Cons UInt8 ch_s (Cons UInt8 ch_i (Cons UInt8 ch_g (Nil UInt8))))

const rt_min_prefix : List UInt8 =
  (Cons UInt8 ch_r
  (Cons UInt8 ch_t
  (Cons UInt8 ch_m
  (Cons UInt8 ch_i
  (Cons UInt8 ch_n
  (Nil UInt8))))))

const rt_max_prefix : List UInt8 =
  (Cons UInt8 ch_r
  (Cons UInt8 ch_t
  (Cons UInt8 ch_m
  (Cons UInt8 ch_a
  (Cons UInt8 ch_x
  (Nil UInt8))))))

const zero_byte : UInt8 = (48 : UInt8)

const max_status : List Nat =
  Cons Nat (Suc (Suc (Zero)))
  (Cons Nat (Suc (Zero))
  (Cons Nat (Suc (Suc (Suc (Suc (Zero)))))
  (Cons Nat (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Zero))))))))
  (Cons Nat num4
  (Cons Nat (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Zero)))))))))
  (Cons Nat (Suc (Suc (Suc (Zero))))
  (Cons Nat (Suc (Suc (Suc (Suc (Suc (Suc (Zero)))))))
  (Cons Nat (Suc (Suc (Suc (Suc (Zero)))))
  (Cons Nat (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Zero))))))))
  (Nil Nat))))))))))

const num0 : Nat = Zero

const num1 : Nat = Suc Zero

const num2 : Nat = Suc num1

const num3 : Nat = Suc num2

const num4 : Nat = Suc num3

const num5 : Nat = Suc num4

const num6 : Nat = Suc num5

const num7 : Nat = Suc num6

const num8 : Nat = Suc num7

const num9 : Nat = Suc num8

const num10 : Nat = Suc num9

const num11 : Nat = Suc num10

const num12 : Nat = Suc num11

const num13 : Nat = Suc num12

const num14 : Nat = Suc num13

const num15 : Nat = Suc num14

const num16 : Nat = Suc num15

const num17 : Nat = Suc num16

const num18 : Nat = Suc num17

const num19 : Nat = Suc num18

const num20 : Nat = Suc num19

const num21 : Nat = Suc num20

const num22 : Nat = Suc num21

const num23 : Nat = Suc num22

const num24 : Nat = Suc num23

const num25 : Nat = Suc num24

const num26 : Nat = Suc num25

const num27 : Nat = Suc num26

const num28 : Nat = Suc num27

const num29 : Nat = Suc num28

const num30 : Nat = Suc num29

const num31 : Nat = Suc num30

const num32 : Nat = Suc num31

const num33 : Nat = Suc num32

const num34 : Nat = Suc num33

const num63 : Nat = Suc (add num31 num31)

const num64 : Nat = Suc num63

const num65 : Nat = Suc num64

const num127 : Nat = Suc (add num63 num63)

const num128 : Nat = Suc num127

const num192 : Nat = add num128 num64

const num193 : Nat = Suc num192

const num255 : Nat = Suc (add num127 num127)

const num256 : Nat = Suc num255

const ch_1 : UInt8 = (49 : UInt8)

const ch_2 : UInt8 = (50 : UInt8)

const ch_a : UInt8 = (65 : UInt8)

const ch_b : UInt8 = (66 : UInt8)

const ch_c : UInt8 = (67 : UInt8)

const ch_d : UInt8 = (68 : UInt8)

const ch_e : UInt8 = (69 : UInt8)

const ch_f : UInt8 = (70 : UInt8)

const ch_g : UInt8 = (71 : UInt8)

const ch_h : UInt8 = (72 : UInt8)

const ch_i : UInt8 = (73 : UInt8)

const ch_k : UInt8 = (75 : UInt8)

const ch_l : UInt8 = (76 : UInt8)

const ch_m : UInt8 = (77 : UInt8)

const ch_n : UInt8 = (78 : UInt8)

const ch_o : UInt8 = (79 : UInt8)

const ch_p : UInt8 = (80 : UInt8)

const ch_q : UInt8 = (81 : UInt8)

const ch_r : UInt8 = (82 : UInt8)

const ch_s : UInt8 = (83 : UInt8)

const ch_t : UInt8 = (84 : UInt8)

const ch_u : UInt8 = (85 : UInt8)

const ch_v : UInt8 = (86 : UInt8)

const ch_w : UInt8 = (87 : UInt8)

const ch_x : UInt8 = (88 : UInt8)

const ch_y : UInt8 = (89 : UInt8)

const ch_z : UInt8 = (90 : UInt8)

const entry_exit : SignalEntry =
  named
    ((Cons UInt8 ch_e (Cons UInt8 ch_x (Cons UInt8 ch_i (Cons UInt8 ch_t (Nil UInt8))))))
    num0

const entry_hup : SignalEntry =
  named ((Cons UInt8 ch_h (Cons UInt8 ch_u (Cons UInt8 ch_p (Nil UInt8))))) num1

const entry_int : SignalEntry =
  named ((Cons UInt8 ch_i (Cons UInt8 ch_n (Cons UInt8 ch_t (Nil UInt8))))) num2

const entry_quit : SignalEntry =
  named
    ((Cons UInt8 ch_q (Cons UInt8 ch_u (Cons UInt8 ch_i (Cons UInt8 ch_t (Nil UInt8))))))
    num3

const entry_ill : SignalEntry =
  named ((Cons UInt8 ch_i (Cons UInt8 ch_l (Cons UInt8 ch_l (Nil UInt8))))) num4

const entry_trap : SignalEntry =
  named
    ((Cons UInt8 ch_t (Cons UInt8 ch_r (Cons UInt8 ch_a (Cons UInt8 ch_p (Nil UInt8))))))
    num5

const entry_abrt : SignalEntry =
  named
    ((Cons UInt8 ch_a (Cons UInt8 ch_b (Cons UInt8 ch_r (Cons UInt8 ch_t (Nil UInt8))))))
    num6

const entry_iot : SignalEntry =
  named ((Cons UInt8 ch_i (Cons UInt8 ch_o (Cons UInt8 ch_t (Nil UInt8))))) num6

const entry_bus : SignalEntry =
  named ((Cons UInt8 ch_b (Cons UInt8 ch_u (Cons UInt8 ch_s (Nil UInt8))))) num7

const entry_fpe : SignalEntry =
  named ((Cons UInt8 ch_f (Cons UInt8 ch_p (Cons UInt8 ch_e (Nil UInt8))))) num8

const entry_kill : SignalEntry =
  named
    ((Cons UInt8 ch_k (Cons UInt8 ch_i (Cons UInt8 ch_l (Cons UInt8 ch_l (Nil UInt8))))))
    num9

const entry_usr1 : SignalEntry =
  named
    ((Cons UInt8 ch_u (Cons UInt8 ch_s (Cons UInt8 ch_r (Cons UInt8 ch_1 (Nil UInt8))))))
    num10

const entry_segv : SignalEntry =
  named
    ((Cons UInt8 ch_s (Cons UInt8 ch_e (Cons UInt8 ch_g (Cons UInt8 ch_v (Nil UInt8))))))
    num11

const entry_usr2 : SignalEntry =
  named
    ((Cons UInt8 ch_u (Cons UInt8 ch_s (Cons UInt8 ch_r (Cons UInt8 ch_2 (Nil UInt8))))))
    num12

const entry_pipe : SignalEntry =
  named
    ((Cons UInt8 ch_p (Cons UInt8 ch_i (Cons UInt8 ch_p (Cons UInt8 ch_e (Nil UInt8))))))
    num13

const entry_alrm : SignalEntry =
  named
    ((Cons UInt8 ch_a (Cons UInt8 ch_l (Cons UInt8 ch_r (Cons UInt8 ch_m (Nil UInt8))))))
    num14

const entry_term : SignalEntry =
  named
    ((Cons UInt8 ch_t (Cons UInt8 ch_e (Cons UInt8 ch_r (Cons UInt8 ch_m (Nil UInt8))))))
    num15

const entry_stkflt : SignalEntry =
  named
    ((Cons UInt8 ch_s
    (Cons UInt8 ch_t
    (Cons UInt8 ch_k
    (Cons UInt8 ch_f
    (Cons UInt8 ch_l
    (Cons UInt8 ch_t
    (Nil UInt8))))))))
    num16

const entry_chld : SignalEntry =
  named
    ((Cons UInt8 ch_c (Cons UInt8 ch_h (Cons UInt8 ch_l (Cons UInt8 ch_d (Nil UInt8))))))
    num17

const entry_cld : SignalEntry =
  named ((Cons UInt8 ch_c (Cons UInt8 ch_l (Cons UInt8 ch_d (Nil UInt8))))) num17

const entry_cont : SignalEntry =
  named
    ((Cons UInt8 ch_c (Cons UInt8 ch_o (Cons UInt8 ch_n (Cons UInt8 ch_t (Nil UInt8))))))
    num18

const entry_stop : SignalEntry =
  named
    ((Cons UInt8 ch_s (Cons UInt8 ch_t (Cons UInt8 ch_o (Cons UInt8 ch_p (Nil UInt8))))))
    num19

const entry_tstp : SignalEntry =
  named
    ((Cons UInt8 ch_t (Cons UInt8 ch_s (Cons UInt8 ch_t (Cons UInt8 ch_p (Nil UInt8))))))
    num20

const entry_ttin : SignalEntry =
  named
    ((Cons UInt8 ch_t (Cons UInt8 ch_t (Cons UInt8 ch_i (Cons UInt8 ch_n (Nil UInt8))))))
    num21

const entry_ttou : SignalEntry =
  named
    ((Cons UInt8 ch_t (Cons UInt8 ch_t (Cons UInt8 ch_o (Cons UInt8 ch_u (Nil UInt8))))))
    num22

const entry_urg : SignalEntry =
  named ((Cons UInt8 ch_u (Cons UInt8 ch_r (Cons UInt8 ch_g (Nil UInt8))))) num23

const entry_xcpu : SignalEntry =
  named
    ((Cons UInt8 ch_x (Cons UInt8 ch_c (Cons UInt8 ch_p (Cons UInt8 ch_u (Nil UInt8))))))
    num24

const entry_xfsz : SignalEntry =
  named
    ((Cons UInt8 ch_x (Cons UInt8 ch_f (Cons UInt8 ch_s (Cons UInt8 ch_z (Nil UInt8))))))
    num25

const entry_vtalrm : SignalEntry =
  named
    ((Cons UInt8 ch_v
    (Cons UInt8 ch_t
    (Cons UInt8 ch_a
    (Cons UInt8 ch_l
    (Cons UInt8 ch_r
    (Cons UInt8 ch_m
    (Nil UInt8))))))))
    num26

const entry_prof : SignalEntry =
  named
    ((Cons UInt8 ch_p (Cons UInt8 ch_r (Cons UInt8 ch_o (Cons UInt8 ch_f (Nil UInt8))))))
    num27

const entry_winch : SignalEntry =
  named
    ((Cons UInt8 ch_w
    (Cons UInt8 ch_i
    (Cons UInt8 ch_n
    (Cons UInt8 ch_c
    (Cons UInt8 ch_h
    (Nil UInt8)))))))
    num28

const entry_io : SignalEntry = named ((Cons UInt8 ch_i (Cons UInt8 ch_o (Nil UInt8)))) num29

const entry_poll : SignalEntry =
  named
    ((Cons UInt8 ch_p (Cons UInt8 ch_o (Cons UInt8 ch_l (Cons UInt8 ch_l (Nil UInt8))))))
    num29

const entry_pwr : SignalEntry =
  named ((Cons UInt8 ch_p (Cons UInt8 ch_w (Cons UInt8 ch_r (Nil UInt8))))) num30

const entry_sys : SignalEntry =
  named ((Cons UInt8 ch_s (Cons UInt8 ch_y (Cons UInt8 ch_s (Nil UInt8))))) num31

const table_end : List SignalEntry = Nil SignalEntry

const table_sys : List SignalEntry = Cons SignalEntry entry_sys table_end

const table_pwr : List SignalEntry = Cons SignalEntry entry_pwr table_sys

const table_poll : List SignalEntry = Cons SignalEntry entry_poll table_pwr

const table_io : List SignalEntry = Cons SignalEntry entry_io table_poll

const table_winch : List SignalEntry = Cons SignalEntry entry_winch table_io

const table_prof : List SignalEntry = Cons SignalEntry entry_prof table_winch

const table_vtalrm : List SignalEntry = Cons SignalEntry entry_vtalrm table_prof

const table_xfsz : List SignalEntry = Cons SignalEntry entry_xfsz table_vtalrm

const table_xcpu : List SignalEntry = Cons SignalEntry entry_xcpu table_xfsz

const table_urg : List SignalEntry = Cons SignalEntry entry_urg table_xcpu

const table_ttou : List SignalEntry = Cons SignalEntry entry_ttou table_urg

const table_ttin : List SignalEntry = Cons SignalEntry entry_ttin table_ttou

const table_tstp : List SignalEntry = Cons SignalEntry entry_tstp table_ttin

const table_stop : List SignalEntry = Cons SignalEntry entry_stop table_tstp

const table_cont : List SignalEntry = Cons SignalEntry entry_cont table_stop

const table_cld : List SignalEntry = Cons SignalEntry entry_cld table_cont

const table_chld : List SignalEntry = Cons SignalEntry entry_chld table_cld

const table_stkflt : List SignalEntry = Cons SignalEntry entry_stkflt table_chld

const table_term : List SignalEntry = Cons SignalEntry entry_term table_stkflt

const table_alrm : List SignalEntry = Cons SignalEntry entry_alrm table_term

const table_pipe : List SignalEntry = Cons SignalEntry entry_pipe table_alrm

const table_usr2 : List SignalEntry = Cons SignalEntry entry_usr2 table_pipe

const table_segv : List SignalEntry = Cons SignalEntry entry_segv table_usr2

const table_usr1 : List SignalEntry = Cons SignalEntry entry_usr1 table_segv

const table_kill : List SignalEntry = Cons SignalEntry entry_kill table_usr1

const table_fpe : List SignalEntry = Cons SignalEntry entry_fpe table_kill

const table_bus : List SignalEntry = Cons SignalEntry entry_bus table_fpe

const table_iot : List SignalEntry = Cons SignalEntry entry_iot table_bus

const table_abrt : List SignalEntry = Cons SignalEntry entry_abrt table_iot

const table_trap : List SignalEntry = Cons SignalEntry entry_trap table_abrt

const table_ill : List SignalEntry = Cons SignalEntry entry_ill table_trap

const table_quit : List SignalEntry = Cons SignalEntry entry_quit table_ill

const table_int : List SignalEntry = Cons SignalEntry entry_int table_quit

const table_hup : List SignalEntry = Cons SignalEntry entry_hup table_int

const table_exit : List SignalEntry = Cons SignalEntry entry_exit table_hup
```

## Using it

A client holding a `Bytes` operand passes its `bytes_to_list` view to
`parse_signal`. `Some n` is a number in `0..64`, not evidence that a
subsequent effect accepts it; `None` is refusal. For example, `129` reads
as `Some 1`, but `SIG129` reads as `None`. `EXIT` reads as `Some 0`.

## Laws & proofs

The [Completion laws][laws] fix the two decimal routes and their overlap,
the single-prefix dispatch, case folding, the two real-time bases, and
name lookup and refusal. The
bound follows from the final range check. The private fold is idempotent
by induction on the operand: each changed byte is a known uppercase byte,
and an unchanged byte keeps its original lookup result. The leading-zero
law uses the initial zero accumulator in the small reader and strips
zeroes before the status fallback. The finite name proof checks a bare
and prefixed result for every row of the same table used by lookup.

## Design notes

The decimal reader validates each byte. The small route accumulates only
while the value is at most 64. The status fallback ignores leading zeroes,
checks significant length and the ten-digit ceiling, then folds the low
byte. Each low-byte step starts below 256 and forms at most `2559`, so
at most nine subtractions of 256 are needed. The `128..192` fallback
reads at most three significant digits, without forming the value of
an unbounded input as a unary natural. Real-time offsets never need a
magnitude above 30: a larger magnitude cannot yield a value in `34..64`
from either allowed base. This package is not a parser for diagnostics
or shell syntax.

[laws]: ../../../../spec/50-stdlib/88-signal-operand.md#completion-laws

## References

- [Signal operand contract](../../../../spec/50-stdlib/88-signal-operand.md).
- [Value seed](../../../../conformance/stdlib/process/seed-signal-operand.md).
  The GNU observations are binary I/O, not implementation-source contact.

## Trust & derivation

The package defines pure functions and checked proofs using existing
`UInt8`, `Nat`, equality, and list operations. It declares no axiom,
primitive, or new class and does not import `Capability.Process.Child`.
The inherited provider closure includes `Core.Classes.LawfulClasses` and,
through the `Data.Text.Lines` import of `is_ascii_space`, the four axioms
of `Data.Binary.BytesPrimitiveContracts` (`bytes_concat_list_view`,
`bytes_encode_ascii_octets`, `bytes_decode_encode`, `ascii_bytes_utf8`).
No declaration in this package depends on those four, and the package adds
no declaration to the trusted base.
