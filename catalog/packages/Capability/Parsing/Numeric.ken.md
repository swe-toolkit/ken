# `Capability.Parsing.Numeric` — located decimal parsing

`Capability.Parsing.Numeric` parses decimal characters into arbitrary-precision `Int` values
and reports the exact character index of the first failure. Its formatting
floor is structural: decimal digits convert to characters and back without
crossing the opaque `String`/`List Char` conversion-and-retraction boundary.

## Contents

1. [Motivation](#1-motivation)
2. [Located errors](#2-located-errors)
3. [Decimal parsing](#3-decimal-parsing)
4. [Structural formatting](#4-structural-formatting)
5. [Checked examples](#5-checked-examples)
6. [Trust and derivation](#6-trust-and-derivation)

## 1. Motivation

Parsing is total: success is `Ok`, and failure is an ordinary `Err` value.
Locations count Unicode scalar values in the input `List Char`, never UTF-8
bytes. `Int` is arbitrary-precision, so there is deliberately no overflow
case.

## 2. Located diagnostics

Numeric failures now use the shared `Diagnostic` carrier directly. The caller
supplies a position-to-origin injection, so parsing preserves the exact
character index without inventing a source or argument identity. The two
numeric kinds map to stable diagnostic codes owned by this client package.

```ken
import Capability.Diagnostics.Core
  (ArgumentOrigin,
    Diagnostic,
    DiagnosticCode,
    MkByteRange,
    MkDiagnostic,
    MkDiagnosticCode,
    Origin,
    origin_argument_index,
    origin_range_end,
    origin_range_start)

import Core.Logic.Transport (cong, trans)

import Core.Classes.LawfulClasses (IsTrue, bool_and, charToInt)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.Digits (all_digits, is_digit, starts_with_digit)

pub const numeric_empty_input_code : DiagnosticCode =
  MkDiagnosticCode "text.numeric.empty-input"

pub const numeric_invalid_digit_code : DiagnosticCode =
  MkDiagnosticCode "text.numeric.invalid-digit"

data NumericErrorKind = EmptyInput | InvalidDigit

fn numeric_error_code (kind : NumericErrorKind) : DiagnosticCode =
  match kind {
    EmptyInput ↦ numeric_empty_input_code;
    InvalidDigit ↦ numeric_invalid_digit_code
  }

fn numeric_diagnostic
      (locate : Nat → Origin) (kind : NumericErrorKind) (position : Nat)
    : Diagnostic =
  MkDiagnostic (locate position) (numeric_error_code kind)

pub fn numeric_argument_origin (argument : Nat) (position : Nat) : Origin =
  ArgumentOrigin argument (MkByteRange position position)

theorem numeric_argument_origin_index_faithful
      (argument : Nat) (position : Nat)
    : Equal
        (Option Nat)
        (origin_argument_index (numeric_argument_origin argument position))
        (Some Nat argument) =
  Refl

theorem numeric_argument_origin_start_faithful
      (argument : Nat) (position : Nat)
    : Equal
        (Option Nat)
        (origin_range_start (numeric_argument_origin argument position))
        (Some Nat position) =
  Refl

theorem numeric_argument_origin_end_faithful
      (argument : Nat) (position : Nat)
    : Equal
        (Option Nat)
        (origin_range_end (numeric_argument_origin argument position))
        (Some Nat position) =
  Refl
```

## 3. Decimal parsing

`char_to_digit` uses the landed identity projection `charToInt` and the landed
integer order. The recursive worker carries both the character index and the
base-ten accumulator.

```ken
pub fn char_to_digit (c : Char) : Option Int =
  match bool_and (leq_int (48 : Int) (charToInt c)) (leq_int (charToInt c) (57 : Int)) {
    True ↦ Some Int (sub_int (charToInt c) (48 : Int));
    False ↦ None Int
  }

pub fn parse_digits_at
      (locate : Nat → Origin) (chars : List Char) (position : Nat) (accumulator : Int)
    : Result Diagnostic Int =
  match chars {
    Nil ↦ Ok Diagnostic Int accumulator;
    Cons c rest ↦
      match char_to_digit c {
        None ↦ Err Diagnostic Int (numeric_diagnostic locate InvalidDigit position);
        Some digit ↦
          parse_digits_at
            locate
            rest
            (Suc position)
            (add_int (mul_int accumulator (10 : Int)) digit)
      }
  }

pub fn parse_nat_chars (locate : Nat → Origin) (chars : List Char) : Result Diagnostic Int =
  match chars {
    Nil ↦ Err Diagnostic Int (numeric_diagnostic locate EmptyInput Zero);
    Cons c rest ↦ parse_digits_at locate (Cons Char c rest) Zero (0 : Int)
  }

pub fn negate_parsed (x : Result Diagnostic Int) : Result Diagnostic Int =
  match x {
    Err problem ↦ Err Diagnostic Int problem;
    Ok value ↦ Ok Diagnostic Int (sub_int (0 : Int) value)
  }

pub fn parse_int_chars (locate : Nat → Origin) (chars : List Char) : Result Diagnostic Int =
  match chars {
    Nil ↦ Err Diagnostic Int (numeric_diagnostic locate EmptyInput Zero);
    Cons c rest ↦
      match eq_int (charToInt c) (45 : Int) {
        True ↦
          match rest {
            Nil ↦ Err Diagnostic Int (numeric_diagnostic locate EmptyInput (Suc Zero));
            Cons d more ↦
              negate_parsed (parse_digits_at locate (Cons Char d more) (Suc Zero) (0 : Int))
          };
        False ↦ parse_digits_at locate (Cons Char c rest) Zero (0 : Int)
      }
  }

pub fn parse_nat (locate : Nat → Origin) (text : String) : Result Diagnostic Int =
  parse_nat_chars locate (string_to_list_char text)

pub fn parse_int (locate : Nat → Origin) (text : String) : Result Diagnostic Int =
  parse_int_chars locate (string_to_list_char text)
```

### Located parsing laws

The worker equations expose its exact position transition without assigning a
numeric meaning to the opaque accumulator. Entry-point equations distinguish
empty input, a bare sign, signed digits, and unsigned digits. Primitive guards
enter these laws only through their observed Boolean or `Option` values.

```ken
pub const numeric_zero_accumulator : Int = 0

pub const numeric_decimal_base : Int = 10

pub const numeric_minus_code : Int = 45

pub proof empty for parse_digits_at
      (locate : Nat → Origin) (position : Nat) (accumulator : Int)
    : Equal
        (Result Diagnostic Int)
        (parse_digits_at locate (Nil Char) position accumulator)
        (Ok Diagnostic Int accumulator) =
  Refl

pub proof invalid_digit for parse_digits_at
      (locate : Nat → Origin)
      (c : Char)
      (rest : List Char)
      (position : Nat)
      (accumulator : Int)
      (refused : Equal (Option Int) (char_to_digit c) (None Int))
    : Equal
        (Result Diagnostic Int)
        (parse_digits_at locate (Cons Char c rest) position accumulator)
        (Err Diagnostic Int (MkDiagnostic (locate position) numeric_invalid_digit_code)) =
  J
    (λchoice _.
      Equal
        (Result Diagnostic Int)
        (parse_digits_at locate (Cons Char c rest) position accumulator)
        (match choice {
          None ↦ Err Diagnostic Int (MkDiagnostic (locate position) numeric_invalid_digit_code);
          Some digit ↦
            parse_digits_at
              locate
              rest
              (Suc position)
              (add_int (mul_int accumulator numeric_decimal_base) digit)
        }))
    Refl
    refused

pub proof accepted_digit for parse_digits_at
      (locate : Nat → Origin)
      (c : Char)
      (rest : List Char)
      (position : Nat)
      (accumulator : Int)
      (digit : Int)
      (accepted : Equal (Option Int) (char_to_digit c) (Some Int digit))
    : Equal
        (Result Diagnostic Int)
        (parse_digits_at locate (Cons Char c rest) position accumulator)
        (parse_digits_at
          locate
          rest
          (Suc position)
          (add_int (mul_int accumulator numeric_decimal_base) digit)) =
  J
    (λchoice _.
      Equal
        (Result Diagnostic Int)
        (parse_digits_at locate (Cons Char c rest) position accumulator)
        (match choice {
          None ↦ Err Diagnostic Int (numeric_diagnostic locate InvalidDigit position);
          Some next_digit ↦
            parse_digits_at
              locate
              rest
              (Suc position)
              (add_int (mul_int accumulator numeric_decimal_base) next_digit)
        }))
    Refl
    accepted

pub proof empty for parse_nat_chars
      (locate : Nat → Origin)
    : Equal
        (Result Diagnostic Int)
        (parse_nat_chars locate (Nil Char))
        (Err Diagnostic Int (MkDiagnostic (locate Zero) numeric_empty_input_code)) =
  Refl

pub proof nonempty for parse_nat_chars
      (locate : Nat → Origin) (c : Char) (rest : List Char)
    : Equal
        (Result Diagnostic Int)
        (parse_nat_chars locate (Cons Char c rest))
        (parse_digits_at locate (Cons Char c rest) Zero numeric_zero_accumulator) =
  Refl

pub proof empty for parse_int_chars
      (locate : Nat → Origin)
    : Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Nil Char))
        (Err Diagnostic Int (MkDiagnostic (locate Zero) numeric_empty_input_code)) =
  Refl

pub proof bare_sign for parse_int_chars
      (locate : Nat → Origin)
      (sign : Char)
      (is_sign : Equal Bool (eq_int (charToInt sign) numeric_minus_code) True)
    : Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Cons Char sign (Nil Char)))
        (Err Diagnostic Int (MkDiagnostic (locate (Suc Zero)) numeric_empty_input_code)) =
  J
    (λchoice _.
      Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Cons Char sign (Nil Char)))
        (match choice {
          True ↦ Err Diagnostic Int (MkDiagnostic (locate (Suc Zero)) numeric_empty_input_code);
          False ↦
            parse_digits_at locate (Cons Char sign (Nil Char)) Zero numeric_zero_accumulator
        }))
    Refl
    is_sign

pub proof signed for parse_int_chars
      (locate : Nat → Origin)
      (sign : Char)
      (first : Char)
      (rest : List Char)
      (is_sign : Equal Bool (eq_int (charToInt sign) numeric_minus_code) True)
    : Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Cons Char sign (Cons Char first rest)))
        (negate_parsed
          (parse_digits_at locate (Cons Char first rest) (Suc Zero) numeric_zero_accumulator)) =
  J
    (λchoice _.
      Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Cons Char sign (Cons Char first rest)))
        (match choice {
          True ↦
            negate_parsed
              (parse_digits_at
                locate
                (Cons Char first rest)
                (Suc Zero)
                numeric_zero_accumulator);
          False ↦
            parse_digits_at
              locate
              (Cons Char sign (Cons Char first rest))
              Zero
              numeric_zero_accumulator
        }))
    Refl
    is_sign

pub proof unsigned for parse_int_chars
      (locate : Nat → Origin)
      (first : Char)
      (rest : List Char)
      (not_sign : Equal Bool (eq_int (charToInt first) numeric_minus_code) False)
    : Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Cons Char first rest))
        (parse_digits_at locate (Cons Char first rest) Zero numeric_zero_accumulator) =
  J
    (λchoice _.
      Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Cons Char first rest))
        (match choice {
          True ↦
            match rest {
              Nil ↦ Err Diagnostic Int (numeric_diagnostic locate EmptyInput (Suc Zero));
              Cons next more ↦
                negate_parsed
                  (parse_digits_at
                    locate
                    (Cons Char next more)
                    (Suc Zero)
                    numeric_zero_accumulator)
            };
          False ↦ parse_digits_at locate (Cons Char first rest) Zero numeric_zero_accumulator
        }))
    Refl
    not_sign
```

The private `numeric_chars_all_accepted` predicate follows the input spine and
requires every `char_to_digit` result to take its accepted branch.
`numeric_parse_succeeded` observes only whether a result is `Ok`. The attached
success proof inducts on the list and never states which opaque `Int` value the
worker returns.

```ken
fn numeric_digit_choice_accepted (choice : Option Int) (tail_accepted : Bool) : Bool =
  match choice {
    None ↦ False;
    Some digit ↦ tail_accepted
  }

fn numeric_chars_all_accepted (chars : List Char) : Bool =
  match chars {
    Nil ↦ True;
    Cons c rest ↦
      numeric_digit_choice_accepted (char_to_digit c) (numeric_chars_all_accepted rest)
  }

fn numeric_parse_succeeded (outcome : Result Diagnostic Int) : Prop =
  match outcome {
    Err problem ↦ Bottom;
    Ok value ↦ Top
  }

theorem numeric_all_accepted_choice
      (choice : Option Int) (tail_accepted : Bool)
    : (goal : Prop)
      → Equal Bool (numeric_digit_choice_accepted choice tail_accepted) True
      → ((digit : Int)
          → Equal
          (Option Int)
          choice
          (Some Int digit)
          → Equal
          Bool
          tail_accepted
          True
          → goal)
      → goal =
  match choice {
    None ↦ λgoal. λaccepted. λrecover. absurd accepted;
    Some digit ↦ λgoal. λaccepted. λrecover. recover digit Refl accepted
  }

proof all_accepted for parse_digits_at
      (locate : Nat → Origin) (chars : List Char) (position : Nat) (accumulator : Int)
    : Equal Bool (numeric_chars_all_accepted chars) True
      → numeric_parse_succeeded (parse_digits_at locate chars position accumulator) =
  match chars {
    Nil ↦ λaccepted. Proved;
    Cons c rest ↦
      λaccepted.
        numeric_all_accepted_choice
          (char_to_digit c)
          (numeric_chars_all_accepted rest)
          (numeric_parse_succeeded
            (parse_digits_at locate (Cons Char c rest) position accumulator))
          accepted
          (λdigit.
            λhead_accepted.
              λtail_accepted.
                J
                  (λrecursive _.
                    numeric_parse_succeeded recursive
                    → numeric_parse_succeeded
                      (parse_digits_at locate (Cons Char c rest) position accumulator))
                  (λsuccess. success)
                  ((proof accepted_digit for parse_digits_at)
                    locate
                    c
                    rest
                    position
                    accumulator
                    digit
                    head_accepted)
                  ((proof all_accepted for parse_digits_at)
                    locate
                    rest
                    (Suc position)
                    (add_int (mul_int accumulator numeric_decimal_base) digit)
                    tail_accepted))
  }
```

Three private witnesses keep the refusal branches distinct. The natural-number
entry point rejects at `Zero`; a bare sign rejects at `Suc Zero`; and an
accepted leading digit followed by a refused character reports `InvalidDigit`
at `Suc Zero`.

```ken
proof empty_refusal for parse_nat_chars
      (locate : Nat → Origin)
    : Equal
        (Result Diagnostic Int)
        (parse_nat_chars locate (Nil Char))
        (Err Diagnostic Int (numeric_diagnostic locate EmptyInput Zero)) =
  (proof empty for parse_nat_chars) locate

proof bare_sign_refusal for parse_int_chars
      (locate : Nat → Origin)
      (sign : Char)
      (is_sign : Equal Bool (eq_int (charToInt sign) numeric_minus_code) True)
    : Equal
        (Result Diagnostic Int)
        (parse_int_chars locate (Cons Char sign (Nil Char)))
        (Err Diagnostic Int (numeric_diagnostic locate EmptyInput (Suc Zero))) =
  (proof bare_sign for parse_int_chars) locate sign is_sign

proof nonzero_invalid_digit_refusal for parse_nat_chars
      (locate : Nat → Origin)
      (first : Char)
      (bad : Char)
      (digit : Int)
      (first_accepted : Equal (Option Int) (char_to_digit first) (Some Int digit))
      (bad_refused : Equal (Option Int) (char_to_digit bad) (None Int))
    : Equal
        (Result Diagnostic Int)
        (parse_nat_chars locate (Cons Char first (Cons Char bad (Nil Char))))
        (Err Diagnostic Int (numeric_diagnostic locate InvalidDigit (Suc Zero))) =
  trans
    (Result Diagnostic Int)
    (parse_nat_chars locate (Cons Char first (Cons Char bad (Nil Char))))
    (parse_digits_at
      locate
      (Cons Char first (Cons Char bad (Nil Char)))
      Zero
      numeric_zero_accumulator)
    (Err Diagnostic Int (numeric_diagnostic locate InvalidDigit (Suc Zero)))
    ((proof nonempty for parse_nat_chars) locate first (Cons Char bad (Nil Char)))
    (trans
      (Result Diagnostic Int)
      (parse_digits_at
        locate
        (Cons Char first (Cons Char bad (Nil Char)))
        Zero
        numeric_zero_accumulator)
      (parse_digits_at
        locate
        (Cons Char bad (Nil Char))
        (Suc Zero)
        (add_int (mul_int numeric_zero_accumulator numeric_decimal_base) digit))
      (Err Diagnostic Int (numeric_diagnostic locate InvalidDigit (Suc Zero)))
      ((proof accepted_digit for parse_digits_at)
        locate
        first
        (Cons Char bad (Nil Char))
        Zero
        numeric_zero_accumulator
        digit
        first_accepted)
      ((proof invalid_digit for parse_digits_at)
        locate
        bad
        (Nil Char)
        (Suc Zero)
        (add_int (mul_int numeric_zero_accumulator numeric_decimal_base) digit)
        bad_refused))
```

## 4. Structural formatting

The format direction uses an explicit digit carrier. This makes its verified
round trip a purely structural `List DecimalDigit`/`List Char` theorem. The
String-facing wrapper remains only a function; no universal String bijection
law is asserted. A total `show_int : Int → String` is a named fast-follow.
The prelude's `div_int` and `mod_int` now divide opaque `Int`, and
`render_decimal` below uses them, but `Int` still has no destructor or
`Int → Nat` bridge to drive a structural loop over all of its values. CC2 does
not fake that missing operation with a bounded table or a non-structural
loop.

```ken
data DecimalDigit : Type where {
  MkDecimalDigit :
    (value : Int)
    → (glyph : Char)
    → Equal (Option Int) (char_to_digit glyph) (Some Int value)
    → DecimalDigit
}

fn decimal_digit_value (digit : DecimalDigit) : Int =
  match digit {
    MkDecimalDigit value glyph valid ↦ value
  }

fn decimal_digit_to_char (digit : DecimalDigit) : Char =
  match digit {
    MkDecimalDigit value glyph valid ↦ glyph
  }

proof valid for decimal_digit_to_char
      (digit : DecimalDigit)
    : Equal
        (Option Int)
        (char_to_digit (decimal_digit_to_char digit))
        (Some Int (decimal_digit_value digit)) =
  match digit {
    MkDecimalDigit value glyph valid ↦ valid
  }

fn decimal_digit_values (digits : List DecimalDigit) : List Int =
  match digits {
    Nil ↦ Nil Int;
    Cons digit rest ↦ Cons Int (decimal_digit_value digit) (decimal_digit_values rest)
  }

fn format_digits (digits : List DecimalDigit) : List Char =
  match digits {
    Nil ↦ Nil Char;
    Cons digit rest ↦ Cons Char (decimal_digit_to_char digit) (format_digits rest)
  }

fn parsed_int_prepend (digit : Int) (parsed : Option (List Int)) : Option (List Int) =
  match parsed {
    None ↦ None (List Int);
    Some rest ↦ Some (List Int) (Cons Int digit rest)
  }

fn parse_digit_result
      (parsed_rest : Option (List Int)) (parsed_digit : Option Int)
    : Option (List Int) =
  match parsed_digit {
    None ↦ None (List Int);
    Some digit ↦ parsed_int_prepend digit parsed_rest
  }

pub fn parse_formatted_digits (chars : List Char) : Option (List Int) =
  match chars {
    Nil ↦ Some (List Int) (Nil Int);
    Cons c rest ↦ parse_digit_result (parse_formatted_digits rest) (char_to_digit c)
  }

fn show_digits (digits : List DecimalDigit) : String =
  list_char_to_string (format_digits digits)

theorem format_digits_roundtrip
      (digits : List DecimalDigit)
    : Equal
        (Option (List Int))
        (parse_formatted_digits (format_digits digits))
        (Some (List Int) (decimal_digit_values digits)) =
  match digits {
    Nil ↦ Proved;
    Cons digit rest ↦
      trans
        (Option (List Int))
        (parse_digit_result
          (parse_formatted_digits (format_digits rest))
          (char_to_digit (decimal_digit_to_char digit)))
        (parsed_int_prepend
          (decimal_digit_value digit)
          (parse_formatted_digits (format_digits rest)))
        (Some (List Int) (Cons Int (decimal_digit_value digit) (decimal_digit_values rest)))
        (cong
          (Option Int)
          (Option (List Int))
          (char_to_digit (decimal_digit_to_char digit))
          (Some Int (decimal_digit_value digit))
          (parse_digit_result (parse_formatted_digits (format_digits rest)))
          ((proof valid for decimal_digit_to_char) digit))
        (cong
          (Option (List Int))
          (Option (List Int))
          (parse_formatted_digits (format_digits rest))
          (Some (List Int) (decimal_digit_values rest))
          (parsed_int_prepend (decimal_digit_value digit))
          (format_digits_roundtrip rest))
  }
```

### Decimal rendering

`render_decimal` emits the unsigned decimal representation for every value
from zero up. The depth that bounds it leaves room for 2^64 digits, more than
any memory holds. A negative value gives `0`.

A tool prints octets. `decimal_octets` gives the same digits as octets, and
`signed_octets` is for every number: one below zero gets a minus sign and the
digits of its opposite. `decimal_text` is that as `Bytes`.

The laws establish that `render_decimal` and `decimal_octets` give the same
text, which has at least one digit and nothing else, and what `signed_octets`
puts before it. That the digits have the value of the number is not proved: it
needs laws about `div_int` and `mod_int`, and the catalog has none.
[`Data.Text.CountText`](../../Data/Text/CountText.ken.md) reads such a text
again.

```ken
pub fn is_decimal (c : Char) : Bool =
  bool_and (leq_int (48 : Int) (charToInt c)) (leq_int (charToInt c) (57 : Int))

pub fn all_decimal (cs : List Char) : Bool =
  match cs {
    Nil ↦ True;
    Cons c rest ↦ bool_and (is_decimal c) (all_decimal rest)
  }

pub fn render_decimal (value : Int) : List Char =
  digits_text (decimal_digits sixteen value (Nil Digit))

pub theorem render_decimal_digits (value : Int) : IsTrue (all_decimal (render_decimal value)) =
  digits_text_decimal (decimal_digits sixteen value (Nil Digit))

pub fn decimal_text (value : Int) : Bytes = list_to_bytes (signed_octets value)

pub fn signed_octets (value : Int) : List UInt8 =
  signed_from (leq_int numeric_zero_accumulator value) value

fn signed_from (natural : Bool) (value : Int) : List UInt8 =
  match natural {
    True ↦ decimal_octets value;
    False ↦ Cons UInt8 minus_octet (decimal_octets (sub_int numeric_zero_accumulator value))
  }

pub const minus_octet : UInt8 = 45

pub proof from_zero_up for signed_octets
      (value : Int) (natural : Equal Bool (leq_int numeric_zero_accumulator value) True)
    : Equal (List UInt8) (signed_octets value) (decimal_octets value) =
  cong
    Bool
    (List UInt8)
    (leq_int numeric_zero_accumulator value)
    True
    (λfound. signed_from found value)
    natural

pub proof below_zero for signed_octets
      (value : Int) (negative : Equal Bool (leq_int numeric_zero_accumulator value) False)
    : Equal
        (List UInt8)
        (signed_octets value)
        (Cons UInt8 minus_octet (decimal_octets (sub_int numeric_zero_accumulator value))) =
  cong
    Bool
    (List UInt8)
    (leq_int numeric_zero_accumulator value)
    False
    (λfound. signed_from found value)
    negative

pub fn decimal_octets (value : Int) : List UInt8 =
  digits_octets (decimal_digits sixteen value (Nil Digit))

pub proof only_digits for decimal_octets
      (value : Int)
    : IsTrue (all_digits (decimal_octets value)) =
  octets_are_digits (decimal_digits sixteen value (Nil Digit))

pub proof some_digit for decimal_octets
      (value : Int)
    : IsTrue (starts_with_digit (decimal_octets value)) =
  first_is_digit
    (decimal_digits sixteen value (Nil Digit))
    (some_digits sixteen value (Nil Digit))

pub proof same_text for decimal_octets
      (value : Int)
    : IsTrue (is_same_text (decimal_octets value) (render_decimal value)) =
  same_digits (decimal_digits sixteen value (Nil Digit))

-- Whether octets and characters have the same codes, one by one.

pub fn is_same_text (octets : List UInt8) (chars : List Char) : Bool =
  match octets {
    Nil ↦
      match chars {
        Nil ↦ True;
        Cons _ _ ↦ False
      };
    Cons octet more ↦
      match chars {
        Nil ↦ False;
        Cons c rest ↦
          bool_and (eq_int (uint8_to_int octet) (charToInt c)) (is_same_text more rest)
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

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixteen : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc four)))))))))))

const sixty_four : Nat = mul four sixteen

fn glyph_onto (glyph : List Char) (tail : List Char) : List Char =
  match glyph {
    Nil ↦ tail;
    Cons c rest ↦ Cons Char c tail
  }

fn digit_onto (d : Digit) (tail : List Char) : List Char =
  match d {
    D0 ↦ glyph_onto (string_to_list_char "0") tail;
    D1 ↦ glyph_onto (string_to_list_char "1") tail;
    D2 ↦ glyph_onto (string_to_list_char "2") tail;
    D3 ↦ glyph_onto (string_to_list_char "3") tail;
    D4 ↦ glyph_onto (string_to_list_char "4") tail;
    D5 ↦ glyph_onto (string_to_list_char "5") tail;
    D6 ↦ glyph_onto (string_to_list_char "6") tail;
    D7 ↦ glyph_onto (string_to_list_char "7") tail;
    D8 ↦ glyph_onto (string_to_list_char "8") tail;
    D9 ↦ glyph_onto (string_to_list_char "9") tail
  }

fn digit_of (value : Int) : Digit =
  match leq_int value (0 : Int) {
    True ↦ D0;
    False ↦
      match leq_int value (1 : Int) {
        True ↦ D1;
        False ↦
          match leq_int value (2 : Int) {
            True ↦ D2;
            False ↦
              match leq_int value (3 : Int) {
                True ↦ D3;
                False ↦
                  match leq_int value (4 : Int) {
                    True ↦ D4;
                    False ↦
                      match leq_int value (5 : Int) {
                        True ↦ D5;
                        False ↦
                          match leq_int value (6 : Int) {
                            True ↦ D6;
                            False ↦
                              match leq_int value (7 : Int) {
                                True ↦ D7;
                                False ↦
                                  match leq_int value (8 : Int) {
                                    True ↦ D8;
                                    False ↦ D9
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

-- The first sixteen digits go one step at a time. Only a longer number pays for
-- `leading_digits`, whose depth leaves room for 2^64 more.
fn decimal_digits (fuel : Nat) (value : Int) (acc : List Digit) : List Digit =
  match fuel {
    Zero ↦
      match leading_digits sixty_four value acc {
        MkUnprinted _ digits ↦ digits
      };
    Suc remaining ↦
      match leq_int value (9 : Int) {
        True ↦ Cons Digit (digit_of value) acc;
        False ↦
          decimal_digits
            remaining
            (div_int value (10 : Int))
            (Cons Digit (digit_of (mod_int value (10 : Int))) acc)
      }
  }

-- What is left of a number, and the digits already taken off its end.
data Unprinted : Type where {
  MkUnprinted : (rest : Int) → (digits : List Digit) → Unprinted
}

-- Takes up to 2^depth digits off the end of a number, at least one, and stops
-- when nothing is left. `Int` has no destructor, so the depth is what bounds
-- the recursion; each level runs the one below it twice.
fn leading_digits (depth : Nat) (value : Int) (acc : List Digit) : Unprinted =
  match depth {
    Zero ↦
      MkUnprinted
        (div_int value (10 : Int))
        (Cons Digit (digit_of (mod_int value (10 : Int))) acc);
    Suc less ↦
      match leading_digits less value acc {
        MkUnprinted rest digits ↦
          match leq_int rest (0 : Int) {
            True ↦ MkUnprinted rest digits;
            False ↦ leading_digits less rest digits
          }
      }
  }

fn digits_text (ds : List Digit) : List Char =
  match ds {
    Nil ↦ Nil Char;
    Cons d rest ↦ digit_onto d (digits_text rest)
  }

theorem digits_text_decimal (ds : List Digit) : Equal Bool (all_decimal (digits_text ds)) True =
  match ds {
    Nil ↦ Proved;
    Cons d rest ↦
      match d {
        D0 ↦ digits_text_decimal rest;
        D1 ↦ digits_text_decimal rest;
        D2 ↦ digits_text_decimal rest;
        D3 ↦ digits_text_decimal rest;
        D4 ↦ digits_text_decimal rest;
        D5 ↦ digits_text_decimal rest;
        D6 ↦ digits_text_decimal rest;
        D7 ↦ digits_text_decimal rest;
        D8 ↦ digits_text_decimal rest;
        D9 ↦ digits_text_decimal rest
      }
  }

fn digits_octets (ds : List Digit) : List UInt8 =
  match ds {
    Nil ↦ Nil UInt8;
    Cons d rest ↦ Cons UInt8 (digit_octet d) (digits_octets rest)
  }

fn digit_octet (d : Digit) : UInt8 =
  match d {
    D0 ↦ 48;
    D1 ↦ 49;
    D2 ↦ 50;
    D3 ↦ 51;
    D4 ↦ 52;
    D5 ↦ 53;
    D6 ↦ 54;
    D7 ↦ 55;
    D8 ↦ 56;
    D9 ↦ 57
  }

theorem octets_are_digits (ds : List Digit) : IsTrue (all_digits (digits_octets ds)) =
  match ds {
    Nil ↦ Proved;
    Cons d rest ↦
      (proof intro for bool_and)
        (is_digit (digit_octet d))
        (all_digits (digits_octets rest))
        (octet_is_digit d)
        (octets_are_digits rest)
  }

theorem octet_is_digit (d : Digit) : IsTrue (is_digit (digit_octet d)) =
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

theorem same_digits
      (ds : List Digit)
    : IsTrue (is_same_text (digits_octets ds) (digits_text ds)) =
  match ds {
    Nil ↦ Proved;
    Cons d rest ↦
      match d {
        D0 ↦ same_digits rest;
        D1 ↦ same_digits rest;
        D2 ↦ same_digits rest;
        D3 ↦ same_digits rest;
        D4 ↦ same_digits rest;
        D5 ↦ same_digits rest;
        D6 ↦ same_digits rest;
        D7 ↦ same_digits rest;
        D8 ↦ same_digits rest;
        D9 ↦ same_digits rest
      }
  }
```

There is a digit in every text: one step of `decimal_digits` and of
`leading_digits` puts one in front of those that are there.

```ken
fn has_digit (ds : List Digit) : Bool =
  match ds {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

theorem first_is_digit
      (ds : List Digit)
    : IsTrue (has_digit ds) → IsTrue (starts_with_digit (digits_octets ds)) =
  match ds {
    Nil ↦ λnone. absurd none;
    Cons d _ ↦ λ_. octet_is_digit d
  }

theorem some_digits
      (fuel : Nat)
    : (value : Int) → (acc : List Digit) → IsTrue (has_digit (decimal_digits fuel value acc)) =
  match fuel {
    Zero ↦
      λvalue.
        λacc.
          printed_digits
            (leading_digits sixty_four value acc)
            (some_printed sixty_four value acc);
    Suc less ↦
      λvalue. λacc. after_step less (leq_int value (9 : Int)) value acc (some_digits less)
  }

fn step_digits (less : Nat) (last : Bool) (value : Int) (acc : List Digit) : List Digit =
  match last {
    True ↦ Cons Digit (digit_of value) acc;
    False ↦
      decimal_digits
        less
        (div_int value (10 : Int))
        (Cons Digit (digit_of (mod_int value (10 : Int))) acc)
  }

theorem after_step
      (less : Nat)
      (last : Bool)
      (value : Int)
      (acc : List Digit)
      (below : (rest : Int)
        → (digits : List Digit)
        → IsTrue
        (has_digit (decimal_digits less rest digits)))
    : IsTrue (has_digit (step_digits less last value acc)) =
  match last {
    True ↦ Proved;
    False ↦
      below (div_int value (10 : Int)) (Cons Digit (digit_of (mod_int value (10 : Int))) acc)
  }

fn has_printed (left : Unprinted) : Bool =
  match left {
    MkUnprinted _ digits ↦ has_digit digits
  }

fn printed (left : Unprinted) : List Digit =
  match left {
    MkUnprinted _ digits ↦ digits
  }

theorem printed_digits
      (left : Unprinted)
    : IsTrue (has_printed left) → IsTrue (has_digit (printed left)) =
  match left {
    MkUnprinted _ _ ↦ λsome. some
  }

theorem some_printed
      (depth : Nat)
    : (value : Int)
      → (acc : List Digit)
      → IsTrue (has_printed (leading_digits depth value acc)) =
  match depth {
    Zero ↦ λvalue. λacc. Proved;
    Suc less ↦
      λvalue.
        λacc.
          second_half
            less
            (leading_digits less value acc)
            (some_printed less)
            (some_printed less value acc)
  }

fn again (less : Nat) (left : Unprinted) : Unprinted =
  match left {
    MkUnprinted rest digits ↦ again_if less (leq_int rest (0 : Int)) rest digits
  }

fn again_if (less : Nat) (done : Bool) (rest : Int) (digits : List Digit) : Unprinted =
  match done {
    True ↦ MkUnprinted rest digits;
    False ↦ leading_digits less rest digits
  }

theorem second_half
      (less : Nat)
      (left : Unprinted)
      (below : (value : Int)
        → (acc : List Digit)
        → IsTrue
        (has_printed (leading_digits less value acc)))
    : IsTrue (has_printed left) → IsTrue (has_printed (again less left)) =
  match left {
    MkUnprinted rest digits ↦ second_step less (leq_int rest (0 : Int)) rest digits below
  }

theorem second_step
      (less : Nat)
      (done : Bool)
      (rest : Int)
      (digits : List Digit)
      (below : (value : Int)
        → (acc : List Digit)
        → IsTrue
        (has_printed (leading_digits less value acc)))
    : IsTrue (has_digit digits) → IsTrue (has_printed (again_if less done rest digits)) =
  match done {
    True ↦ λsome. some;
    False ↦ λ_. below rest digits
  }
```

## 5. Checked examples

These cases pin the valid, empty, negative, and exact-index failure semantics.

```ken example
const digit_zero_result : Option Int = char_to_digit (48 : Int)

const digit_nine_result : Option Int = char_to_digit (57 : Int)

const letter_digit_result : Option Int = char_to_digit (120 : Int)

fn example_numeric_origin (position : Nat) : Origin =
  numeric_argument_origin (Suc (Suc Zero)) position

const parsed_decimal_result : Result Diagnostic Int = parse_nat example_numeric_origin "123"

const empty_input_result : Result Diagnostic Int = parse_nat example_numeric_origin ""

const bad_digit_result : Result Diagnostic Int = parse_nat example_numeric_origin "12x4"

const parsed_negative_result : Result Diagnostic Int = parse_int example_numeric_origin "-42"
```

## 6. Trust and derivation

**Public API:** the fourteen direct names are `char_to_digit`, `negate_parsed`,
`numeric_argument_origin`, `numeric_decimal_base`, `numeric_empty_input_code`,
`numeric_invalid_digit_code`, `numeric_minus_code`,
`numeric_zero_accumulator`, `parse_digits_at`, `parse_formatted_digits`,
`parse_int`, `parse_int_chars`, `parse_nat`, and `parse_nat_chars`. The nine
attached laws are `parse_digits_at::{accepted_digit, empty, invalid_digit}`,
`parse_int_chars::{bare_sign, empty, signed, unsigned}`, and
`parse_nat_chars::{empty, nonempty}`. The text of a number has `render_decimal`,
`is_decimal`, `all_decimal`, `decimal_octets`, `is_same_text`, `signed_octets`,
`minus_octet` and `decimal_text`, with the laws `render_decimal_digits`,
`decimal_octets::{only_digits, same_text, some_digit}` and
`signed_octets::{below_zero, from_zero_up}`.

**Derivation.** Parsing uses structural recursion on `List Char`, positions use
structural `Nat`, and values use the landed `charToInt`, `leq_int`, `eq_int`,
`add_int`, `mul_int`, and `sub_int` operations. The verified format law never
mentions `String` or consumes an opaque `Int`; `show_digits` is only a function
across the String boundary. `show_int : Int → String` remains deferred until a
sound Int-destruction substrate exists.

**Proof families.** Parsing dispatch laws split the same structural or
primitive-value guards as their subjects. The success characterization is a
structural induction on `List Char`; its recursive appeal advances the position
by one and preserves the accumulator expression without interpreting it.

**Trust delta:** zero. The package declares no primitive, postulate, opaque
constant, or `Axiom`.
