# `Data.Text.PrintfFormat` — read a raw format into typed pieces

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A `printf` format selects conversions, fields and argument positions. Read
those choices without fetching an argument or interpreting backslash escapes.
An invalid directive remains a piece in order: an earlier stop can prevent the
client from reaching it. Separate operations read numeric operands and render
fields once the client has resolved width and precision.

## Definition

Scan the raw format into typed pieces without interpreting text escapes.

```ken
import Core.Classes.LawfulClasses
  (IsTrue, bool_and, bool_not, bool_or, uint8_deceq_eq, uint8_deceq_sound)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append, take)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_l)

import Data.Numeric.Nat.Order (sub, max)

import Data.Numeric.Binary
  (BinPos,
    PosOne,
    PosBit,
    BinNat,
    BinZero,
    BinOf,
    bin_of_nat,
    nat_of_bin,
    bin_add,
    bin_mul,
    bin_leq,
    bin_sub)

import Data.Text.Translate (byte_member)

pub data PrintfAmount = PrintfFixed (List UInt8) | PrintfArgument (Option (List UInt8))

pub data PrintfConversion =
  PrintfD
  | PrintfI
  | PrintfU
  | PrintfO
  | PrintfX
  | PrintfUpperX
  | PrintfC
  | PrintfS
  | PrintfB
  | PrintfQ

pub data PrintfDirective =
  MkPrintfDirective
    (Option (List UInt8))
    (List UInt8)
    (Option PrintfAmount)
    (Option PrintfAmount)
    (List UInt8)
    PrintfConversion

pub data PrintfFormatError = PrintfInvalidConversion | PrintfUnsupportedFloating

pub data PrintfPiece =
  PrintfText (List UInt8)
  | PrintfPercent
  | PrintfApply PrintfDirective
  | PrintfBad (List UInt8) PrintfFormatError

export PrintfFixed,
  PrintfArgument,
  PrintfD,
  PrintfI,
  PrintfU,
  PrintfO,
  PrintfX,
  PrintfUpperX,
  PrintfC,
  PrintfS,
  PrintfB,
  PrintfQ,
  MkPrintfDirective,
  PrintfInvalidConversion,
  PrintfUnsupportedFloating,
  PrintfText,
  PrintfPercent,
  PrintfApply,
  PrintfBad

pub fn scan_printf_format (input : Bytes) : List PrintfPiece =
  scan_from Zero (bytes_to_list input)

pub fn printf_piece_octets (piece : PrintfPiece) : List UInt8 =
  match piece {
    PrintfText xs ↦ xs;
    PrintfPercent ↦ Cons UInt8 percent (one percent);
    PrintfApply d ↦
      match d {
        MkPrintfDirective position flags width precision mods kind ↦
          Cons
            UInt8
            percent
            (append
              (prefix_octets position flags width precision mods)
              (one (conversion_octet kind)))
      };
    PrintfBad xs _ ↦ xs
  }

pub fn printf_pieces_octets (pieces : List PrintfPiece) : List UInt8 =
  match pieces {
    Nil ↦ Nil UInt8;
    Cons piece rest ↦ append (printf_piece_octets piece) (printf_pieces_octets rest)
  }

pub fn printf_text_valid (pieces : List PrintfPiece) : Bool =
  match pieces {
    Nil ↦ True;
    Cons piece rest ↦
      bool_and (piece_text_valid piece (printf_pieces_octets rest)) (printf_text_valid rest)
  }

fn scan_from (skip : Nat) (xs : List UInt8) : List PrintfPiece =
  match xs {
    Nil ↦ Nil PrintfPiece;
    Cons b rest ↦
      match skip {
        Suc k ↦ scan_from k rest;
        Zero ↦
          let piece : PrintfPiece =
            piece_at b rest
          in
            Cons
              PrintfPiece
              piece
              (scan_from (length UInt8 (tail (printf_piece_octets piece))) rest)
      }
  }

fn piece_at (b : UInt8) (rest : List UInt8) : PrintfPiece =
  piece_choice (uint8_deceq_eq b percent) b rest

fn piece_choice (opener : Bool) (b : UInt8) (rest : List UInt8) : PrintfPiece =
  match opener {
    True ↦ directive_at rest;
    False ↦ PrintfText (Cons UInt8 b (text_run (uint8_deceq_eq b slash) rest))
  }

fn directive_at (xs : List UInt8) : PrintfPiece = directive_choice (starts_with percent xs) xs

fn directive_choice (bare_percent : Bool) (xs : List UInt8) : PrintfPiece =
  match bare_percent {
    True ↦ PrintfPercent;
    False ↦ decorated_at xs
  }

fn decorated_at (xs : List UInt8) : PrintfPiece =
  let
    position : Option (List UInt8) = position_at xs;
    after_position : List UInt8 = after (position_octets position) xs;
    flags : List UInt8 = span (λb. byte_member flag_octets b) after_position;
    after_flags : List UInt8 = after flags after_position;
    width : Option PrintfAmount = width_at after_flags;
    after_width : List UInt8 = after (width_octets width) after_flags;
    precision : Option PrintfAmount = precision_at after_width;
    after_precision : List UInt8 = after (precision_octets precision) after_width;
    mods : List UInt8 = span (λb. byte_member modifier_octets b) after_precision
  in
    finish position flags width precision mods (after mods after_precision)

fn finish
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods remaining : List UInt8)
    : PrintfPiece =
  let prefix : List UInt8 =
    prefix_octets position flags width precision mods
  in
    match remaining {
      Nil ↦ bad prefix PrintfInvalidConversion;
      Cons c _ ↦
        finish_octet position flags width precision mods prefix c (conversion_at conversions c)
    }

fn finish_octet
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods prefix : List UInt8)
      (c : UInt8)
      (conversion : Option PrintfConversion)
    : PrintfPiece =
  let body : List UInt8 =
    append prefix (one c)
  in
    match conversion {
      Some k ↦
        finish_known
          (MkPrintfDirective position flags width precision mods k)
          body
          (valid_conversion k flags width precision mods);
      None ↦ bad body (float_error (byte_member float_octets c))
    }

fn finish_known (directive : PrintfDirective) (body : List UInt8) (valid : Bool) : PrintfPiece =
  match valid {
    True ↦ PrintfApply directive;
    False ↦ bad body PrintfInvalidConversion
  }

fn valid_conversion
      (k : PrintfConversion)
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods : List UInt8)
    : Bool =
  match k {
    PrintfD ↦ allowed_flags flags (bytes_to_list b"-+ 0'I");
    PrintfI ↦ allowed_flags flags (bytes_to_list b"-+ 0'I");
    PrintfU ↦ allowed_flags flags (bytes_to_list b"-+ 0'I");
    PrintfO ↦ allowed_flags flags (bytes_to_list b"-+ 0#");
    PrintfX ↦ allowed_flags flags (bytes_to_list b"-+ 0#");
    PrintfUpperX ↦ allowed_flags flags (bytes_to_list b"-+ 0#");
    PrintfC ↦
      bool_and (allowed_flags flags (bytes_to_list b"-+ ")) (absent PrintfAmount precision);
    PrintfS ↦ allowed_flags flags (bytes_to_list b"-+ ");
    PrintfB ↦ plain_prefix flags width precision mods;
    PrintfQ ↦ plain_prefix flags width precision mods
  }

fn allowed_flags (flags allowed : List UInt8) : Bool =
  match flags {
    Nil ↦ True;
    Cons f rest ↦ bool_and (byte_member allowed f) (allowed_flags rest allowed)
  }

fn plain_prefix
      (flags : List UInt8) (width precision : Option PrintfAmount) (mods : List UInt8)
    : Bool =
  bool_and
    (empty flags)
    (bool_and
      (absent PrintfAmount width)
      (bool_and (absent PrintfAmount precision) (empty mods)))

fn recognize
      (k : PrintfConversion) (rest : Option PrintfConversion) (same : Bool)
    : Option PrintfConversion =
  match same {
    True ↦ Some PrintfConversion k;
    False ↦ rest
  }

fn conversion_at (kinds : List PrintfConversion) (c : UInt8) : Option PrintfConversion =
  match kinds {
    Nil ↦ None PrintfConversion;
    Cons k rest ↦ recognize k (conversion_at rest c) (uint8_deceq_eq (conversion_octet k) c)
  }

fn float_error (floating : Bool) : PrintfFormatError =
  match floating {
    True ↦ PrintfUnsupportedFloating;
    False ↦ PrintfInvalidConversion
  }

fn bad (body : List UInt8) (error : PrintfFormatError) : PrintfPiece =
  PrintfBad (Cons UInt8 percent body) error

fn text_run (shielded : Bool) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match shielded {
        True ↦ Cons UInt8 c (text_run False rest);
        False ↦
          match bool_not (uint8_deceq_eq c percent) {
            True ↦ Cons UInt8 c (text_run (uint8_deceq_eq c slash) rest);
            False ↦ Nil UInt8
          }
      }
  }

fn piece_text_valid (piece : PrintfPiece) (remaining : List UInt8) : Bool =
  match piece {
    PrintfText text ↦ bool_and (bool_not (empty text)) (text_boundary False text remaining);
    PrintfPercent ↦ True;
    PrintfApply _ ↦ True;
    PrintfBad _ _ ↦ True
  }

fn text_boundary (shielded : Bool) (text remaining : List UInt8) : Bool =
  match text {
    Nil ↦ text_ends shielded remaining;
    Cons c rest ↦
      match shielded {
        True ↦ text_boundary False rest remaining;
        False ↦
          bool_and
            (bool_not (uint8_deceq_eq c percent))
            (text_boundary (uint8_deceq_eq c slash) rest remaining)
      }
  }

fn text_ends (shielded : Bool) (remaining : List UInt8) : Bool =
  match remaining {
    Nil ↦ True;
    Cons c _ ↦ bool_and (bool_not shielded) (uint8_deceq_eq c percent)
  }

fn prefix_octets
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods : List UInt8)
    : List UInt8 =
  append
    (position_octets position)
    (append flags (append (width_octets width) (append (precision_octets precision) mods)))

fn precision_at (xs : List UInt8) : Option PrintfAmount =
  precision_choice (starts_with dot xs) (tail xs)

fn precision_choice (dotted : Bool) (rest : List UInt8) : Option PrintfAmount =
  match dotted {
    True ↦ Some PrintfAmount (amount_at rest);
    False ↦ None PrintfAmount
  }

fn precision_octets (p : Option PrintfAmount) : List UInt8 =
  match p {
    None ↦ Nil UInt8;
    Some amount ↦ Cons UInt8 dot (amount_octets amount)
  }

fn width_at (xs : List UInt8) : Option PrintfAmount = width_choice (amount_at xs)

fn width_choice (amount : PrintfAmount) : Option PrintfAmount =
  match amount {
    PrintfFixed digits ↦
      match empty digits {
        True ↦ None PrintfAmount;
        False ↦ Some PrintfAmount (PrintfFixed digits)
      };
    PrintfArgument arg ↦ Some PrintfAmount (PrintfArgument arg)
  }

fn width_octets (w : Option PrintfAmount) : List UInt8 =
  match w {
    None ↦ Nil UInt8;
    Some amount ↦ amount_octets amount
  }

fn amount_at (xs : List UInt8) : PrintfAmount = amount_choice (starts_with star xs) xs

fn amount_choice (starred : Bool) (xs : List UInt8) : PrintfAmount =
  match starred {
    True ↦ PrintfArgument (position_at (tail xs));
    False ↦ PrintfFixed (span is_digit xs)
  }

fn amount_octets (a : PrintfAmount) : List UInt8 =
  match a {
    PrintfFixed digits ↦ digits;
    PrintfArgument p ↦ Cons UInt8 star (position_octets p)
  }

fn position_at (xs : List UInt8) : Option (List UInt8) =
  let digits : List UInt8 =
    span is_digit xs
  in
    position_choice digits (has_nonzero digits) (starts_with dollar (after digits xs))

fn position_choice (digits : List UInt8) (nonzero followed : Bool) : Option (List UInt8) =
  match nonzero {
    False ↦ None (List UInt8);
    True ↦
      match followed {
        True ↦ Some (List UInt8) digits;
        False ↦ None (List UInt8)
      }
  }

fn position_octets (p : Option (List UInt8)) : List UInt8 =
  match p {
    None ↦ Nil UInt8;
    Some digits ↦ append digits (one dollar)
  }

fn has_nonzero (digits : List UInt8) : Bool =
  match digits {
    Nil ↦ False;
    Cons d rest ↦ bool_or (bool_not (uint8_deceq_eq d (48 : UInt8))) (has_nonzero rest)
  }

fn span (accept : UInt8 → Bool) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match accept c {
        False ↦ Nil UInt8;
        True ↦ Cons UInt8 c (span accept rest)
      }
  }

fn after (prefix : List UInt8) (xs : List UInt8) : List UInt8 =
  match prefix {
    Nil ↦ xs;
    Cons _ more ↦ after more (tail xs)
  }

fn conversion_octet (kind : PrintfConversion) : UInt8 =
  match kind {
    PrintfD ↦ (100 : UInt8);
    PrintfI ↦ (105 : UInt8);
    PrintfU ↦ (117 : UInt8);
    PrintfO ↦ (111 : UInt8);
    PrintfX ↦ (120 : UInt8);
    PrintfUpperX ↦ (88 : UInt8);
    PrintfC ↦ (99 : UInt8);
    PrintfS ↦ (115 : UInt8);
    PrintfB ↦ (98 : UInt8);
    PrintfQ ↦ (113 : UInt8)
  }

const conversions : List PrintfConversion =
  Cons PrintfConversion PrintfD
  (Cons PrintfConversion PrintfI
  (Cons PrintfConversion PrintfU
  (Cons PrintfConversion PrintfO
  (Cons PrintfConversion PrintfX
  (Cons PrintfConversion PrintfUpperX
  (Cons PrintfConversion PrintfC
  (Cons PrintfConversion PrintfS
  (Cons PrintfConversion PrintfB
  (Cons PrintfConversion PrintfQ
  (Nil PrintfConversion))))))))))

const float_octets : List UInt8 = bytes_to_list b"aAeEfFgG"

const modifier_octets : List UInt8 = bytes_to_list b"hlLjtz"

const flag_octets : List UInt8 = bytes_to_list b"-+ 0#'I"

fn is_digit (c : UInt8) : Bool =
  let code : Int =
    uint8_to_int c
  in
    bool_and (leq_int (48 : Int) code) (leq_int code (57 : Int))

fn starts_with (byte : UInt8) (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ False;
    Cons b _ ↦ uint8_deceq_eq b byte
  }

fn tail (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons _ rest ↦ rest
  }

fn absent (a : Type) (x : Option a) : Bool =
  match x {
    None ↦ True;
    Some _ ↦ False
  }

fn empty (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons _ _ ↦ False
  }

fn append (prefix : List UInt8) (rest : List UInt8) : List UInt8 = list_append UInt8 prefix rest

fn one (c : UInt8) : List UInt8 = Cons UInt8 c (Nil UInt8)

const percent : UInt8 = (37 : UInt8)

const slash : UInt8 = (92 : UInt8)

const star : UInt8 = (42 : UInt8)

const dot : UInt8 = (46 : UInt8)

const dollar : UInt8 = (36 : UInt8)
```

Read integer operands into bounded binary values with a separate notice.

```ken
pub data PrintfInteger = PrintfNonNegative BinNat | PrintfNegative BinPos

pub data PrintfIntegerNotice =
  PrintfIntegerOK
  | PrintfExpectedNumeric
  | PrintfPartialNumeric
  | PrintfNumericRange
  | PrintfCharacterTail (List UInt8)

pub data PrintfRead a = MkPrintfRead a PrintfIntegerNotice

export PrintfNonNegative,
  PrintfNegative,
  PrintfIntegerOK,
  PrintfExpectedNumeric,
  PrintfPartialNumeric,
  PrintfNumericRange,
  PrintfCharacterTail,
  MkPrintfRead

pub fn read_printf_signed (input : Bytes) : PrintfRead PrintfInteger =
  read_signed_octets (bytes_to_list input)

pub fn read_printf_unsigned (input : Bytes) : PrintfRead BinNat =
  read_unsigned_octets (bytes_to_list input)

pub fn printf_signed_fits (v : PrintfInteger) : Bool =
  match v {
    PrintfNonNegative n ↦ bin_leq n signed_max;
    PrintfNegative p ↦ bin_leq (BinOf p) (BinOf signed_min)
  }

pub fn printf_unsigned_fits (n : BinNat) : Bool = bin_leq n unsigned_max

data Scanned = MkScanned Bool BinNat PrintfIntegerNotice

data DigitStart = NoDigits | DigitsAt Radix (List UInt8)

data SignSplit = MkSignSplit Bool (List UInt8)

data DigitRun = MkDigitRun BinNat (List UInt8)

data Radix = RadixTwo | RadixEight | RadixTen | RadixSixteen

data DigitRow = MkDigitRow Int BinNat

fn read_signed_octets (xs : List UInt8) : PrintfRead PrintfInteger = signed_of (scan_number xs)

fn read_unsigned_octets (xs : List UInt8) : PrintfRead BinNat = unsigned_of (scan_number xs)

fn signed_of (s : Scanned) : PrintfRead PrintfInteger =
  match s {
    MkScanned negative n notice ↦
      let v : PrintfInteger =
        signed_value negative n
      in
        settle_signed v notice (printf_signed_fits v)
  }

fn unsigned_of (s : Scanned) : PrintfRead BinNat =
  match s {
    MkScanned negative n notice ↦ settle_unsigned negative n notice (printf_unsigned_fits n)
  }

fn settle_signed
      (v : PrintfInteger) (notice : PrintfIntegerNotice) (fits : Bool)
    : PrintfRead PrintfInteger =
  match fits {
    True ↦ MkPrintfRead PrintfInteger v notice;
    False ↦
      match v {
        PrintfNonNegative _ ↦
          MkPrintfRead PrintfInteger (PrintfNonNegative signed_max) PrintfNumericRange;
        PrintfNegative _ ↦
          MkPrintfRead PrintfInteger (PrintfNegative signed_min) PrintfNumericRange
      }
  }

fn settle_unsigned
      (negative : Bool) (n : BinNat) (notice : PrintfIntegerNotice) (fits : Bool)
    : PrintfRead BinNat =
  match fits {
    True ↦ MkPrintfRead BinNat (wrapped negative n) notice;
    False ↦ MkPrintfRead BinNat unsigned_max PrintfNumericRange
  }

-- 2^64 - n for a negative n in range; zero stays zero
fn wrapped (negative : Bool) (n : BinNat) : BinNat =
  match negative {
    False ↦ n;
    True ↦
      match n {
        BinZero ↦ n;
        BinOf _ ↦ bin_sub unsigned_span n
      }
  }

fn signed_value (negative : Bool) (n : BinNat) : PrintfInteger =
  match n {
    BinZero ↦ PrintfNonNegative BinZero;
    BinOf p ↦
      match negative {
        False ↦ PrintfNonNegative n;
        True ↦ PrintfNegative p
      }
  }

fn scan_number (xs : List UInt8) : Scanned =
  match xs {
    Nil ↦ no_number;
    Cons c rest ↦
      match is_quote c {
        True ↦ character rest;
        False ↦ sign_at (skip_space xs)
      }
  }

fn character (rest : List UInt8) : Scanned =
  match rest {
    Nil ↦ no_number;
    Cons c tail ↦
      MkScanned
        False
        (octet_bits bit_weights (uint8_to_int c) BinZero)
        (match tail {
          Nil ↦ PrintfIntegerOK;
          Cons _ _ ↦ PrintfCharacterTail tail
        })
  }

fn is_quote (c : UInt8) : Bool = bool_or (code_is c (34 : Int)) (code_is c (39 : Int))

fn skip_space (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_space c {
        True ↦ skip_space rest;
        False ↦ xs
      }
  }

fn sign_at (xs : List UInt8) : Scanned = split_magnitude (sign_split xs)

fn split_magnitude (s : SignSplit) : Scanned =
  match s {
    MkSignSplit negative rest ↦ magnitude_at negative rest
  }

fn magnitude_at (negative : Bool) (xs : List UInt8) : Scanned =
  started negative (digit_start xs)

fn started (negative : Bool) (start : DigitStart) : Scanned =
  match start {
    NoDigits ↦ no_number;
    DigitsAt radix xs ↦ finish_number negative (digit_run radix BinZero xs)
  }

fn sign_split (xs : List UInt8) : SignSplit =
  match xs {
    Nil ↦ MkSignSplit False xs;
    Cons c rest ↦
      match code_is c (45 : Int) {
        True ↦ MkSignSplit True rest;
        False ↦
          match code_is c (43 : Int) {
            True ↦ MkSignSplit False rest;
            False ↦ MkSignSplit False xs
          }
      }
  }

fn digit_start (xs : List UInt8) : DigitStart =
  match xs {
    Nil ↦ NoDigits;
    Cons c rest ↦
      match is_radix_digit RadixTen c {
        False ↦ NoDigits;
        True ↦
          match code_is c (48 : Int) {
            True ↦ after_zero xs rest;
            False ↦ DigitsAt RadixTen xs
          }
      }
  }

fn after_zero (xs : List UInt8) (rest : List UInt8) : DigitStart =
  match rest {
    Nil ↦ DigitsAt RadixEight xs;
    Cons x more ↦
      match more {
        Nil ↦ DigitsAt RadixEight xs;
        Cons y _ ↦ prefixed_start xs more (prefixed_radix x y)
      }
  }

fn prefixed_start (xs : List UInt8) (more : List UInt8) (radix : Radix) : DigitStart =
  match radix {
    RadixEight ↦ DigitsAt radix xs;
    RadixTwo ↦ DigitsAt radix more;
    RadixSixteen ↦ DigitsAt radix more;
    RadixTen ↦ DigitsAt radix more
  }

fn prefixed_radix (x : UInt8) (y : UInt8) : Radix =
  match bool_and
    (bool_or (code_is x (120 : Int)) (code_is x (88 : Int)))
    (is_radix_digit RadixSixteen y) {
    True ↦ RadixSixteen;
    False ↦
      match bool_and
        (bool_or (code_is x (98 : Int)) (code_is x (66 : Int)))
        (is_radix_digit RadixTwo y) {
        True ↦ RadixTwo;
        False ↦ RadixEight
      }
  }

fn is_radix_digit (radix : Radix) (c : UInt8) : Bool =
  match radix_digit radix c {
    None ↦ False;
    Some _ ↦ True
  }

fn finish_number (negative : Bool) (run : DigitRun) : Scanned =
  match run {
    MkDigitRun n rest ↦
      MkScanned
        negative
        n
        (match rest {
          Nil ↦ PrintfIntegerOK;
          Cons _ _ ↦ PrintfPartialNumeric
        })
  }

fn digit_run (radix : Radix) (acc : BinNat) (xs : List UInt8) : DigitRun =
  match xs {
    Nil ↦ MkDigitRun acc (Nil UInt8);
    Cons c rest ↦
      match radix_digit radix c {
        None ↦ MkDigitRun acc xs;
        Some v ↦ digit_run radix (bin_add (bin_mul acc (radix_bin radix)) v) rest
      }
  }

fn radix_digit (radix : Radix) (c : UInt8) : Option BinNat =
  row_value (digit_rows radix) (uint8_to_int c)

fn row_value (rows : List DigitRow) (c : Int) : Option BinNat =
  match rows {
    Nil ↦ None BinNat;
    Cons r rest ↦
      match r {
        MkDigitRow code value ↦
          match eq_int c code {
            True ↦ Some BinNat value;
            False ↦ row_value rest c
          }
      }
  }

fn digit_rows (radix : Radix) : List DigitRow =
  match radix {
    RadixTwo ↦ binary_rows (Nil DigitRow);
    RadixEight ↦ binary_rows (octal_rows (Nil DigitRow));
    RadixTen ↦ binary_rows (octal_rows (decimal_rows (Nil DigitRow)));
    RadixSixteen ↦ binary_rows (octal_rows (decimal_rows (letter_rows (Nil DigitRow))))
  }

fn letter_rows (rest : List DigitRow) : List DigitRow =
  (Cons DigitRow (MkDigitRow (97 : Int) (bin_of_nat ten))
  (Cons DigitRow (MkDigitRow (98 : Int) (bin_of_nat (Suc ten)))
  (Cons DigitRow (MkDigitRow (99 : Int) (bin_of_nat (Suc (Suc ten))))
  (Cons DigitRow (MkDigitRow (100 : Int) (bin_of_nat (Suc (Suc (Suc ten)))))
  (Cons DigitRow (MkDigitRow (101 : Int) (bin_of_nat (Suc (Suc (Suc (Suc ten))))))
  (Cons DigitRow (MkDigitRow (102 : Int) (bin_of_nat (Suc (Suc (Suc (Suc (Suc ten)))))))
  (Cons DigitRow (MkDigitRow (65 : Int) (bin_of_nat ten))
  (Cons DigitRow (MkDigitRow (66 : Int) (bin_of_nat (Suc ten)))
  (Cons DigitRow (MkDigitRow (67 : Int) (bin_of_nat (Suc (Suc ten))))
  (Cons DigitRow (MkDigitRow (68 : Int) (bin_of_nat (Suc (Suc (Suc ten)))))
  (Cons DigitRow (MkDigitRow (69 : Int) (bin_of_nat (Suc (Suc (Suc (Suc ten))))))
  (Cons DigitRow (MkDigitRow (70 : Int) (bin_of_nat (Suc (Suc (Suc (Suc (Suc ten)))))))
  rest))))))))))))

fn decimal_rows (rest : List DigitRow) : List DigitRow =
  (Cons DigitRow (MkDigitRow (56 : Int) (bin_of_nat (Suc (Suc (Suc n5)))))
  (Cons DigitRow (MkDigitRow (57 : Int) (bin_of_nat (Suc (Suc (Suc (Suc n5))))))
  rest))

fn octal_rows (rest : List DigitRow) : List DigitRow =
  (Cons DigitRow (MkDigitRow (50 : Int) (bin_of_nat (Suc (Suc Zero))))
  (Cons DigitRow (MkDigitRow (51 : Int) (bin_of_nat (Suc (Suc (Suc Zero)))))
  (Cons DigitRow (MkDigitRow (52 : Int) (bin_of_nat (Suc (Suc (Suc (Suc Zero))))))
  (Cons DigitRow (MkDigitRow (53 : Int) (bin_of_nat n5))
  (Cons DigitRow (MkDigitRow (54 : Int) (bin_of_nat (Suc n5)))
  (Cons DigitRow (MkDigitRow (55 : Int) (bin_of_nat (Suc (Suc n5))))
  rest))))))

fn binary_rows (rest : List DigitRow) : List DigitRow =
  (Cons DigitRow (MkDigitRow (48 : Int) (bin_of_nat Zero))
  (Cons DigitRow (MkDigitRow (49 : Int) (bin_of_nat (Suc Zero)))
  rest))

fn radix_bin (radix : Radix) : BinNat =
  match radix {
    RadixTwo ↦ bin_two;
    RadixEight ↦ bin_eight;
    RadixTen ↦ bin_ten;
    RadixSixteen ↦ bin_sixteen
  }

fn octet_bits (weights : List Int) (c : Int) (acc : BinNat) : BinNat =
  match weights {
    Nil ↦ acc;
    Cons w rest ↦
      match leq_int w c {
        True ↦ octet_bits rest (sub_int c w) (bin_add (bin_mul acc bin_two) (BinOf PosOne));
        False ↦ octet_bits rest c (bin_mul acc bin_two)
      }
  }

const bit_weights : List Int =
  Cons
    Int
    (128 : Int)
    (Cons Int (64 : Int)
    (Cons Int (32 : Int)
    (Cons Int (16 : Int)
    (Cons Int (8 : Int)
    (Cons Int (4 : Int)
    (Cons Int (2 : Int)
    (Cons Int (1 : Int)
    (Nil Int))))))))

-- The same six octets as Data.Text.Lines.is_ascii_space, whose module
-- brings in trusted byte contracts.
fn is_space (c : UInt8) : Bool =
  match code_is c (32 : Int) {
    True ↦ True;
    False ↦ bool_and (leq_int (9 : Int) (uint8_to_int c)) (leq_int (uint8_to_int c) (13 : Int))
  }

fn code_is (c : UInt8) (n : Int) : Bool = eq_int (uint8_to_int c) n

const no_number : Scanned = MkScanned False BinZero PrintfExpectedNumeric

const signed_max : BinNat = BinOf (all_ones sixty_two)

const signed_min : BinPos = power_two (Suc sixty_two)

const unsigned_max : BinNat = BinOf (all_ones (Suc sixty_two))

const unsigned_span : BinNat = BinOf (power_two (Suc (Suc sixty_two)))

fn all_ones (n : Nat) : BinPos =
  match n {
    Zero ↦ PosOne;
    Suc m ↦ PosBit True (all_ones m)
  }

fn power_two (n : Nat) : BinPos =
  match n {
    Zero ↦ PosOne;
    Suc m ↦ PosBit False (power_two m)
  }

const sixty_two : Nat = add (mul n5 (mul (Suc (Suc Zero)) (Suc n5))) (Suc (Suc Zero))

const bin_sixteen : BinNat =
  BinOf (PosBit False (PosBit False (PosBit False (PosBit False PosOne))))

const bin_eight : BinNat = BinOf (PosBit False (PosBit False (PosBit False PosOne)))

const bin_ten : BinNat = BinOf (PosBit False (PosBit True (PosBit False PosOne)))

const bin_two : BinNat = BinOf (PosBit False PosOne)

const ten : Nat = nat_of_bin bin_ten

const n5 : Nat = Suc (Suc (Suc (Suc (Suc Zero))))
```

Render resolved fields, or pad a prefix and body supplied by the caller.
Decimal conversion builds least-significant-first digits and emits their
bytes in reverse order.

```ken
pub data PrintfAlignment = PrintfAlignRight | PrintfAlignLeft | PrintfZeroFill

pub data PrintfSignStyle = PrintfMinusOnly | PrintfSpaceSign | PrintfPlusSign

pub data PrintfUnsignedStyle = PrintfDecimal | PrintfOctal | PrintfLowerHex | PrintfUpperHex

pub data PrintfFieldSpec = MkPrintfFieldSpec Nat (Option Nat) Bool Bool Bool PrintfSignStyle

pub data PrintfFieldValue =
  PrintfSignedField PrintfInteger
  | PrintfUnsignedField PrintfUnsignedStyle BinNat
  | PrintfByteField UInt8
  | PrintfTextField (List UInt8)

export PrintfAlignRight,
  PrintfAlignLeft,
  PrintfZeroFill,
  PrintfMinusOnly,
  PrintfSpaceSign,
  PrintfPlusSign,
  PrintfDecimal,
  PrintfOctal,
  PrintfLowerHex,
  PrintfUpperHex,
  MkPrintfFieldSpec,
  PrintfSignedField,
  PrintfUnsignedField,
  PrintfByteField,
  PrintfTextField

pub fn render_printf_field (spec : PrintfFieldSpec) (v : PrintfFieldValue) : List UInt8 =
  match spec {
    MkPrintfFieldSpec width precision left zero alternate signs ↦
      pad_printf_octets
        width
        (field_align precision left zero v)
        (field_prefix alternate signs v)
        (field_body precision alternate v)
  }

pub fn pad_printf_octets
      (width : Nat) (align : PrintfAlignment) (prefix : List UInt8) (body : List UInt8)
    : List UInt8 =
  let gap : Nat =
    sub width (add (octets prefix) (octets body))
  in
    match align {
      PrintfAlignLeft ↦ list_append UInt8 (list_append UInt8 prefix body) (fill gap space_byte);
      PrintfZeroFill ↦
        list_append UInt8 prefix (list_append UInt8 (fill gap (48 : UInt8)) body);
      PrintfAlignRight ↦ list_append UInt8 (fill gap space_byte) (list_append UInt8 prefix body)
    }

pub const plain_field : PrintfFieldSpec =
  MkPrintfFieldSpec Zero (None Nat) False False False PrintfMinusOnly

data Digit = D0 | D1 | D2 | D3 | D4 | D5 | D6 | D7 | D8 | D9

fn field_align
      (precision : Option Nat) (left : Bool) (zero : Bool) (v : PrintfFieldValue)
    : PrintfAlignment =
  match left {
    True ↦ PrintfAlignLeft;
    False ↦
      match v {
        PrintfSignedField _ ↦ numeric_align precision zero;
        PrintfUnsignedField _ _ ↦ numeric_align precision zero;
        PrintfByteField _ ↦ PrintfAlignRight;
        PrintfTextField _ ↦ PrintfAlignRight
      }
  }

fn numeric_align (precision : Option Nat) (zero : Bool) : PrintfAlignment =
  match precision {
    Some _ ↦ PrintfAlignRight;
    None ↦
      match zero {
        True ↦ PrintfZeroFill;
        False ↦ PrintfAlignRight
      }
  }

fn field_prefix
      (alternate : Bool) (signs : PrintfSignStyle) (v : PrintfFieldValue)
    : List UInt8 =
  match v {
    PrintfSignedField i ↦
      match i {
        PrintfNegative _ ↦ Cons UInt8 (45 : UInt8) (Nil UInt8);
        PrintfNonNegative _ ↦
          match signs {
            PrintfMinusOnly ↦ Nil UInt8;
            PrintfSpaceSign ↦ Cons UInt8 (32 : UInt8) (Nil UInt8);
            PrintfPlusSign ↦ Cons UInt8 (43 : UInt8) (Nil UInt8)
          }
      };
    PrintfUnsignedField style n ↦
      match style {
        PrintfDecimal ↦ Nil UInt8;
        PrintfOctal ↦ Nil UInt8;
        PrintfLowerHex ↦ hex_mark alternate n (120 : UInt8);
        PrintfUpperHex ↦ hex_mark alternate n (88 : UInt8)
      };
    PrintfByteField _ ↦ Nil UInt8;
    PrintfTextField _ ↦ Nil UInt8
  }

fn hex_mark (alternate : Bool) (n : BinNat) (x : UInt8) : List UInt8 =
  match bool_and alternate (bool_not (is_zero n)) {
    True ↦ Cons UInt8 (48 : UInt8) (Cons UInt8 x (Nil UInt8));
    False ↦ Nil UInt8
  }

fn field_body (precision : Option Nat) (alternate : Bool) (v : PrintfFieldValue) : List UInt8 =
  match v {
    PrintfSignedField i ↦
      precise_digits
        precision
        (is_zero (magnitude i))
        (styled_digits PrintfDecimal (magnitude i));
    PrintfUnsignedField style n ↦ unsigned_body precision alternate style n;
    PrintfByteField c ↦ Cons UInt8 c (Nil UInt8);
    PrintfTextField xs ↦
      match precision {
        None ↦ xs;
        Some k ↦ take UInt8 k xs
      }
  }

fn unsigned_body
      (precision : Option Nat) (alternate : Bool) (style : PrintfUnsignedStyle) (n : BinNat)
    : List UInt8 =
  let ds : List UInt8 =
    precise_digits precision (is_zero n) (styled_digits style n)
  in
    match style {
      PrintfOctal ↦
        match alternate {
          True ↦ octal_mark ds;
          False ↦ ds
        };
      PrintfDecimal ↦ ds;
      PrintfLowerHex ↦ ds;
      PrintfUpperHex ↦ ds
    }

fn octal_mark (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ zero_octets;
    Cons c _ ↦
      match code_is c (48 : Int) {
        True ↦ xs;
        False ↦ Cons UInt8 (48 : UInt8) xs
      }
  }

fn precise_digits (precision : Option Nat) (zero : Bool) (ds : List UInt8) : List UInt8 =
  match precision {
    None ↦ ds;
    Some k ↦
      match zero {
        True ↦ fill k (48 : UInt8);
        False ↦ list_append UInt8 (fill (sub k (octets ds)) (48 : UInt8)) ds
      }
  }

fn styled_digits (style : PrintfUnsignedStyle) (n : BinNat) : List UInt8 =
  match style {
    PrintfDecimal ↦ text (bin_digits n) (Nil UInt8);
    PrintfOctal ↦
      match n {
        BinZero ↦ zero_octets;
        BinOf p ↦ octal_onto p (Nil UInt8)
      };
    PrintfLowerHex ↦
      match n {
        BinZero ↦ zero_octets;
        BinOf p ↦ hex_onto False p (Nil UInt8)
      };
    PrintfUpperHex ↦
      match n {
        BinZero ↦ zero_octets;
        BinOf p ↦ hex_onto True p (Nil UInt8)
      }
  }

fn is_zero (n : BinNat) : Bool =
  match n {
    BinZero ↦ True;
    BinOf _ ↦ False
  }

-- precision zero-extends the digits; precision 0 of the value 0 is empty
fn magnitude (v : PrintfInteger) : BinNat =
  match v {
    PrintfNonNegative n ↦ n;
    PrintfNegative p ↦ BinOf p
  }

fn text (ds : List Digit) (tail : List UInt8) : List UInt8 =
  match ds {
    Nil ↦ tail;
    Cons d rest ↦ text rest (Cons UInt8 (octet d) tail)
  }

fn bin_digits (n : BinNat) : List Digit =
  match n {
    BinZero ↦ Cons Digit D0 (Nil Digit);
    BinOf p ↦ pos_digits p
  }

fn pos_digits (p : BinPos) : List Digit =
  match p {
    PosOne ↦ Cons Digit D1 (Nil Digit);
    PosBit low high ↦ double_digits low (pos_digits high)
  }

fn double_digits (c : Bool) (ds : List Digit) : List Digit =
  match ds {
    Nil ↦
      match c {
        False ↦ Nil Digit;
        True ↦ Cons Digit D1 (Nil Digit)
      };
    Cons d rest ↦ Cons Digit (doubled_low c d) (double_digits (doubled_carry d) rest)
  }

fn doubled_carry (d : Digit) : Bool =
  match d {
    D0 ↦ False;
    D1 ↦ False;
    D2 ↦ False;
    D3 ↦ False;
    D4 ↦ False;
    D5 ↦ True;
    D6 ↦ True;
    D7 ↦ True;
    D8 ↦ True;
    D9 ↦ True
  }

fn doubled_low (c : Bool) (d : Digit) : Digit =
  match d {
    D0 ↦ pick c D0 D1;
    D1 ↦ pick c D2 D3;
    D2 ↦ pick c D4 D5;
    D3 ↦ pick c D6 D7;
    D4 ↦ pick c D8 D9;
    D5 ↦ pick c D0 D1;
    D6 ↦ pick c D2 D3;
    D7 ↦ pick c D4 D5;
    D8 ↦ pick c D6 D7;
    D9 ↦ pick c D8 D9
  }

fn pick (c : Bool) (even : Digit) (odd : Digit) : Digit =
  match c {
    False ↦ even;
    True ↦ odd
  }

fn hex_onto (upper : Bool) (p : BinPos) (tail : List UInt8) : List UInt8 =
  match p {
    PosOne ↦ Cons UInt8 (nibble_octet upper (bit_group True False False False)) tail;
    PosBit a p1 ↦
      match p1 {
        PosOne ↦ Cons UInt8 (nibble_octet upper (bit_group a True False False)) tail;
        PosBit b p2 ↦
          match p2 {
            PosOne ↦ Cons UInt8 (nibble_octet upper (bit_group a b True False)) tail;
            PosBit c p3 ↦
              match p3 {
                PosOne ↦ Cons UInt8 (nibble_octet upper (bit_group a b c True)) tail;
                PosBit d p4 ↦
                  hex_onto upper p4 (Cons UInt8 (nibble_octet upper (bit_group a b c d)) tail)
              }
          }
      }
  }

fn octal_onto (p : BinPos) (tail : List UInt8) : List UInt8 =
  match p {
    PosOne ↦ Cons UInt8 (49 : UInt8) tail;
    PosBit a p1 ↦
      match p1 {
        PosOne ↦ Cons UInt8 (nibble_octet False (bit_group a True False False)) tail;
        PosBit b p2 ↦
          match p2 {
            PosOne ↦ Cons UInt8 (nibble_octet False (bit_group a b True False)) tail;
            PosBit c p3 ↦
              octal_onto p3 (Cons UInt8 (nibble_octet False (bit_group a b c False)) tail)
          }
      }
  }

fn bit_group (b0 : Bool) (b1 : Bool) (b2 : Bool) (b3 : Bool) : Nat =
  add
    (chunk_bit b3 eight)
    (add (chunk_bit b2 four) (add (chunk_bit b1 (Suc (Suc Zero))) (chunk_bit b0 (Suc Zero))))

fn high_octet (upper : Bool) (n : Nat) : UInt8 =
  match upper {
    True ↦
      match n {
        Zero ↦ (65 : UInt8);
        Suc a ↦
          match a {
            Zero ↦ (66 : UInt8);
            Suc b ↦
              match b {
                Zero ↦ (67 : UInt8);
                Suc c ↦
                  match c {
                    Zero ↦ (68 : UInt8);
                    Suc d ↦
                      match d {
                        Zero ↦ (69 : UInt8);
                        Suc _ ↦ (70 : UInt8)
                      }
                  }
              }
          }
      };
    False ↦
      match n {
        Zero ↦ (97 : UInt8);
        Suc a ↦
          match a {
            Zero ↦ (98 : UInt8);
            Suc b ↦
              match b {
                Zero ↦ (99 : UInt8);
                Suc c ↦
                  match c {
                    Zero ↦ (100 : UInt8);
                    Suc d ↦
                      match d {
                        Zero ↦ (101 : UInt8);
                        Suc _ ↦ (102 : UInt8)
                      }
                  }
              }
          }
      }
  }

fn nibble_octet (upper : Bool) (n : Nat) : UInt8 =
  match n {
    Zero ↦ (48 : UInt8);
    Suc n1 ↦
      match n1 {
        Zero ↦ (49 : UInt8);
        Suc n2 ↦
          match n2 {
            Zero ↦ (50 : UInt8);
            Suc n3 ↦
              match n3 {
                Zero ↦ (51 : UInt8);
                Suc n4 ↦
                  match n4 {
                    Zero ↦ (52 : UInt8);
                    Suc m5 ↦
                      match m5 {
                        Zero ↦ (53 : UInt8);
                        Suc n6 ↦
                          match n6 {
                            Zero ↦ (54 : UInt8);
                            Suc n7 ↦
                              match n7 {
                                Zero ↦ (55 : UInt8);
                                Suc n8 ↦
                                  match n8 {
                                    Zero ↦ (56 : UInt8);
                                    Suc n9 ↦
                                      match n9 {
                                        Zero ↦ (57 : UInt8);
                                        Suc a ↦ high_octet upper a
                                      }
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

fn chunk_bit (b : Bool) (weight : Nat) : Nat =
  match b {
    False ↦ Zero;
    True ↦ weight
  }

fn digits_nat (ds : List Digit) : Nat =
  match ds {
    Nil ↦ Zero;
    Cons d rest ↦ add (mul (digits_nat rest) ten) (digit_nat d)
  }

fn digit_bin (d : Digit) : BinNat = bin_of_nat (digit_nat d)

fn digit_nat (d : Digit) : Nat =
  match d {
    D0 ↦ Zero;
    D1 ↦ Suc Zero;
    D2 ↦ Suc (Suc Zero);
    D3 ↦ Suc (Suc (Suc Zero));
    D4 ↦ Suc (Suc (Suc (Suc Zero)));
    D5 ↦ n5;
    D6 ↦ Suc n5;
    D7 ↦ Suc (Suc n5);
    D8 ↦ Suc (Suc (Suc n5));
    D9 ↦ Suc (Suc (Suc (Suc n5)))
  }

fn octet (d : Digit) : UInt8 =
  match d {
    D0 ↦ (48 : UInt8);
    D1 ↦ (49 : UInt8);
    D2 ↦ (50 : UInt8);
    D3 ↦ (51 : UInt8);
    D4 ↦ (52 : UInt8);
    D5 ↦ (53 : UInt8);
    D6 ↦ (54 : UInt8);
    D7 ↦ (55 : UInt8);
    D8 ↦ (56 : UInt8);
    D9 ↦ (57 : UInt8)
  }

fn bit_nat (b : Bool) : Nat =
  match b {
    False ↦ Zero;
    True ↦ Suc Zero
  }

fn fill (count : Nat) (byte : UInt8) : List UInt8 =
  match count {
    Zero ↦ Nil UInt8;
    Suc n ↦ Cons UInt8 byte (fill n byte)
  }

fn octets (xs : List UInt8) : Nat = length UInt8 xs

const zero_octets : List UInt8 = Cons UInt8 (48 : UInt8) (Nil UInt8)

const space_byte : UInt8 = (32 : UInt8)

const eight : Nat = Suc (Suc (Suc n5))

const four : Nat = Suc (Suc (Suc (Suc Zero)))
```

## Using it

In `%2$*1$d`, the value is argument two, the width is argument one, and
precision is absent. The scanner reports those choices without resolving
them. A `PrintfApply` stores parsed fields; its spelling is reconstructed
from the fields rather than retrieved from an original-source copy.

For `%d`, read a signed operand and retain both its binary value and notice.
Render that value with the resolved field spec. Width 5 and precision 3
render the integer 7 as `  007`: precision first supplies two zero digits,
then width supplies two spaces. For a field whose digits are already known,
`pad_printf_octets` accepts the prefix and body directly.

## Laws & proofs

Each phase keeps a prefix of its current input. The lossless proof joins
these cuts, checks that recognized conversions print the octet they read,
and identifies the scanned suffix with the unconsumed octets. The text
proof checks raw backslash pairing and the boundary against that suffix.

```ken
theorem after_empty
      (prefix : List UInt8)
    : Equal (List UInt8) (after prefix (Nil UInt8)) (Nil UInt8) =
  match prefix {
    Nil ↦ Proved;
    Cons _ more ↦ after_empty more
  }

theorem after_append
      (p q xs : List UInt8)
    : Equal (List UInt8) (after (append p q) xs) (after q (after p xs)) =
  match p {
    Nil ↦ Refl;
    Cons _ more ↦ after_append more q (tail xs)
  }

fn fits (p xs : List UInt8) : Omega = Equal (List UInt8) (append p (after p xs)) xs

theorem with_head
      (c : UInt8) (p xs : List UInt8) (fit : fits p xs)
    : fits (Cons UInt8 c p) (Cons UInt8 c xs) =
  cong (List UInt8) (List UInt8) (append p (after p xs)) xs (Cons UInt8 c) fit

theorem fits_join
      (p q xs : List UInt8) (a : fits p xs) (b : fits q (after p xs))
    : fits (append p q) xs =
  let
    left : List UInt8 = after (append p q) xs;
    right : List UInt8 = after q (after p xs);
    joined : Equal (List UInt8) (append p (append q right)) xs =
      trans
        (List UInt8)
        (append p (append q right))
        (append p (after p xs))
        xs
        (cong (List UInt8) (List UInt8) (append q right) (after p xs) (append p) b)
        a;
    assoc : Equal (List UInt8) (append (append p q) right) xs =
      trans
        (List UInt8)
        (append (append p q) right)
        (append p (append q right))
        xs
        ((proof assoc for list_append) UInt8 p q right)
        joined
  in
    J
      (λrest _. Equal (List UInt8) (append (append p q) rest) xs)
      assoc
      (sym (List UInt8) left right (after_append p q xs))

fn span_choice (take : Bool) (c : UInt8) (suffix : List UInt8) : List UInt8 =
  match take {
    True ↦ Cons UInt8 c suffix;
    False ↦ Nil UInt8
  }

theorem span_case_fits
      (take : Bool) (c : UInt8) (p xs : List UInt8) (fit : fits p xs)
    : fits (span_choice take c p) (Cons UInt8 c xs) =
  match take {
    True ↦ with_head c p xs fit;
    False ↦ Refl
  }

theorem span_fits (accept : UInt8 → Bool) (xs : List UInt8) : fits (span accept xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦ span_case_fits (accept c) c (span accept rest) rest (span_fits accept rest)
  }

theorem expected_head
      (byte : UInt8) (p xs : List UInt8)
    : Equal Bool (starts_with byte xs) True → fits p (tail xs) → fits (Cons UInt8 byte p) xs =
  match xs {
    Nil ↦ λno _. absurd no;
    Cons c rest ↦
      λyes fit.
        J
          (λactual _. fits (Cons UInt8 byte p) (Cons UInt8 actual rest))
          (with_head byte p rest fit)
          (sym UInt8 c byte (uint8_deceq_sound c byte yes))
  }

theorem position_choice_fits
      (digits xs : List UInt8) (nonzero followed : Bool) (fit : fits digits xs)
    : Equal Bool (starts_with dollar (after digits xs)) followed
      → fits (position_octets (position_choice digits nonzero followed)) xs =
  match nonzero {
    False ↦ λ_. Refl;
    True ↦
      match followed {
        False ↦ λ_. Refl;
        True ↦
          λyes.
            fits_join
              digits
              (one dollar)
              xs
              fit
              (expected_head dollar (Nil UInt8) (after digits xs) yes Refl)
      }
  }

theorem position_fits (xs : List UInt8) : fits (position_octets (position_at xs)) xs =
  let digits : List UInt8 =
    span is_digit xs
  in
    position_choice_fits
      digits
      xs
      (has_nonzero digits)
      (starts_with dollar (after digits xs))
      (span_fits is_digit xs)
      Refl

theorem amount_choice_fits
      (starred : Bool) (xs : List UInt8)
    : Equal Bool (starts_with star xs) starred
      → fits (amount_octets (amount_choice starred xs)) xs =
  match starred {
    False ↦ λ_. span_fits is_digit xs;
    True ↦
      λyes.
        expected_head
          star
          (position_octets (position_at (tail xs)))
          xs
          yes
          (position_fits (tail xs))
  }

theorem amount_fits (xs : List UInt8) : fits (amount_octets (amount_at xs)) xs =
  amount_choice_fits (starts_with star xs) xs Refl

theorem width_choice_spelling
      (a : PrintfAmount)
    : Equal (List UInt8) (width_octets (width_choice a)) (amount_octets a) =
  match a {
    PrintfFixed digits ↦
      match digits {
        Nil ↦ Proved;
        Cons _ _ ↦ Refl
      };
    PrintfArgument _ ↦ Refl
  }

theorem width_fits (xs : List UInt8) : fits (width_octets (width_at xs)) xs =
  let a : PrintfAmount =
    amount_at xs
  in
    J
      (λp _. fits p xs)
      (amount_fits xs)
      (sym
        (List UInt8)
        (width_octets (width_choice a))
        (amount_octets a)
        (width_choice_spelling a))

theorem precision_choice_fits
      (dotted : Bool) (xs : List UInt8)
    : Equal Bool (starts_with dot xs) dotted
      → fits (precision_octets (precision_choice dotted (tail xs))) xs =
  match dotted {
    False ↦ λ_. Refl;
    True ↦
      λyes.
        expected_head dot (amount_octets (amount_at (tail xs))) xs yes (amount_fits (tail xs))
  }

theorem precision_fits (xs : List UInt8) : fits (precision_octets (precision_at xs)) xs =
  precision_choice_fits (starts_with dot xs) xs Refl
```

```ken
fn first_octets (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c _ ↦ one c
  }

theorem first_fits (xs : List UInt8) : fits (first_octets xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons _ _ ↦ Refl
  }

theorem recognized_spelling
      (kinds : List PrintfConversion) (c : UInt8)
    : Equal (List UInt8) (recognized_octets c (conversion_at kinds c)) (one c) =
  match kinds {
    Nil ↦ Refl;
    Cons k rest ↦
      recognize_choice
        k
        c
        (conversion_at rest c)
        (uint8_deceq_eq (conversion_octet k) c)
        Refl
        (recognized_spelling rest c)
  }

fn recognized_octets (c : UInt8) (parsed : Option PrintfConversion) : List UInt8 =
  match parsed {
    None ↦ one c;
    Some k ↦ one (conversion_octet k)
  }

theorem recognize_choice
      (k : PrintfConversion) (c : UInt8) (rest : Option PrintfConversion) (same : Bool)
    : Equal Bool (uint8_deceq_eq (conversion_octet k) c) same
      → Equal (List UInt8) (recognized_octets c rest) (one c)
      → Equal (List UInt8) (recognized_octets c (recognize k rest same)) (one c) =
  match same {
    True ↦
      λyes _.
        cong
          UInt8
          (List UInt8)
          (conversion_octet k)
          c
          one
          (uint8_deceq_sound (conversion_octet k) c yes);
    False ↦ λ_ suffix. suffix
  }

theorem finish_known_shape
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods : List UInt8)
      (k : PrintfConversion)
      (c : UInt8)
      (valid : Bool)
    : Equal (List UInt8) (one (conversion_octet k)) (one c)
      → Equal
        (List UInt8)
        (printf_piece_octets
          (finish_known
            (MkPrintfDirective position flags width precision mods k)
            (append (prefix_octets position flags width precision mods) (one c))
            valid))
        (Cons
          UInt8
          percent
          (append (prefix_octets position flags width precision mods) (one c))) =
  match valid {
    False ↦ λ_. Refl;
    True ↦
      λspelling.
        cong
          (List UInt8)
          (List UInt8)
          (one (conversion_octet k))
          (one c)
          (λlast.
            Cons
              UInt8
              percent
              (append (prefix_octets position flags width precision mods) last))
          spelling
  }

theorem finish_octet_shape
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods : List UInt8)
      (c : UInt8)
      (parsed : Option PrintfConversion)
    : Equal (List UInt8) (recognized_octets c parsed) (one c)
      → Equal
        (List UInt8)
        (printf_piece_octets
          (finish_octet
            position
            flags
            width
            precision
            mods
            (prefix_octets position flags width precision mods)
            c
            parsed))
        (Cons
          UInt8
          percent
          (append (prefix_octets position flags width precision mods) (one c))) =
  match parsed {
    None ↦ λ_. Refl;
    Some k ↦
      finish_known_shape
        position
        flags
        width
        precision
        mods
        k
        c
        (valid_conversion k flags width precision mods)
  }

theorem finish_shape
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods left : List UInt8)
    : Equal
        (List UInt8)
        (printf_piece_octets (finish position flags width precision mods left))
        (Cons
          UInt8
          percent
          (append (prefix_octets position flags width precision mods) (first_octets left))) =
  match left {
    Nil ↦
      cong
        (List UInt8)
        (List UInt8)
        (prefix_octets position flags width precision mods)
        (append (prefix_octets position flags width precision mods) (Nil UInt8))
        (Cons UInt8 percent)
        (sym
          (List UInt8)
          (append (prefix_octets position flags width precision mods) (Nil UInt8))
          (prefix_octets position flags width precision mods)
          ((proof right_unit for list_append)
            UInt8
            (prefix_octets position flags width precision mods)));
    Cons c _ ↦
      finish_octet_shape
        position
        flags
        width
        precision
        mods
        c
        (conversion_at conversions c)
        (recognized_spelling conversions c)
  }

theorem decorated_fits
      (xs : List UInt8)
    : fits (printf_piece_octets (decorated_at xs)) (Cons UInt8 percent xs) =
  let
    position : Option (List UInt8) = position_at xs;
    p : List UInt8 = position_octets position;
    r1 : List UInt8 = after p xs;
    flags : List UInt8 = span (λb. byte_member flag_octets b) r1;
    r2 : List UInt8 = after flags r1;
    width : Option PrintfAmount = width_at r2;
    w : List UInt8 = width_octets width;
    r3 : List UInt8 = after w r2;
    precision : Option PrintfAmount = precision_at r3;
    pr : List UInt8 = precision_octets precision;
    r4 : List UInt8 = after pr r3;
    mods : List UInt8 = span (λb. byte_member modifier_octets b) r4;
    left : List UInt8 = after mods r4;
    prefix : List UInt8 = prefix_octets position flags width precision mods;
    suffix3 : Equal (List UInt8) (after (append pr mods) r3) left = after_append pr mods r3;
    suffix2 : Equal (List UInt8) (after (append w (append pr mods)) r2) left =
      trans
        (List UInt8)
        (after (append w (append pr mods)) r2)
        (after (append pr mods) r3)
        left
        (after_append w (append pr mods) r2)
        suffix3;
    suffix1 : Equal (List UInt8) (after (append flags (append w (append pr mods))) r1) left =
      trans
        (List UInt8)
        (after (append flags (append w (append pr mods))) r1)
        (after (append w (append pr mods)) r2)
        left
        (after_append flags (append w (append pr mods)) r1)
        suffix2;
    suffix : Equal (List UInt8) (after prefix xs) left =
      trans
        (List UInt8)
        (after prefix xs)
        (after (append flags (append w (append pr mods))) r1)
        left
        (after_append p (append flags (append w (append pr mods))) xs)
        suffix1;
    keep_prefix : fits prefix xs =
      fits_join
        p
        (append flags (append w (append pr mods)))
        xs
        (position_fits xs)
        (fits_join
          flags
          (append w (append pr mods))
          r1
          (span_fits (λb. byte_member flag_octets b) r1)
          (fits_join
            w
            (append pr mods)
            r2
            (width_fits r2)
            (fits_join
              pr
              mods
              r3
              (precision_fits r3)
              (span_fits (λb. byte_member modifier_octets b) r4))));
    keep_final : fits (first_octets left) (after prefix xs) =
      J
        (λsuffix _. fits (first_octets left) suffix)
        (first_fits left)
        (sym (List UInt8) (after prefix xs) left suffix);
    spelling : List UInt8 = Cons UInt8 percent (append prefix (first_octets left));
    built : fits spelling (Cons UInt8 percent xs) =
      with_head
        percent
        (append prefix (first_octets left))
        xs
        (fits_join prefix (first_octets left) xs keep_prefix keep_final)
  in
    J
      (λoctets _. fits octets (Cons UInt8 percent xs))
      built
      (sym
        (List UInt8)
        (printf_piece_octets (decorated_at xs))
        spelling
        (finish_shape position flags width precision mods left))

theorem directive_choice_fits
      (bare_percent : Bool) (xs : List UInt8)
    : Equal Bool (starts_with percent xs) bare_percent
      → fits (printf_piece_octets (directive_choice bare_percent xs)) (Cons UInt8 percent xs) =
  match bare_percent {
    False ↦ λ_. decorated_fits xs;
    True ↦
      λyes. with_head percent (one percent) xs (expected_head percent (Nil UInt8) xs yes Refl)
  }

theorem directive_fits
      (xs : List UInt8)
    : fits (printf_piece_octets (directive_at xs)) (Cons UInt8 percent xs) =
  directive_choice_fits (starts_with percent xs) xs Refl
```

```ken
theorem text_take_fits
      (stop : Bool) (c : UInt8) (run rest : List UInt8) (fit : fits run rest)
    : fits (span_choice (bool_not stop) c run) (Cons UInt8 c rest) =
  match stop {
    True ↦ Refl;
    False ↦ with_head c run rest fit
  }

theorem text_run_fits (shielded : Bool) (xs : List UInt8) : fits (text_run shielded xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦
      match shielded {
        True ↦ with_head c (text_run False rest) rest (text_run_fits False rest);
        False ↦
          text_take_fits
            (uint8_deceq_eq c percent)
            c
            (text_run (uint8_deceq_eq c slash) rest)
            rest
            (text_run_fits (uint8_deceq_eq c slash) rest)
      }
  }

theorem piece_choice_fits
      (opener : Bool) (b : UInt8) (rest : List UInt8)
    : Equal Bool (uint8_deceq_eq b percent) opener
      → fits (printf_piece_octets (piece_choice opener b rest)) (Cons UInt8 b rest) =
  match opener {
    True ↦
      λyes.
        J
          (λfirst _. fits (printf_piece_octets (directive_at rest)) (Cons UInt8 first rest))
          (directive_fits rest)
          (sym UInt8 b percent (uint8_deceq_sound b percent yes));
    False ↦
      λ_.
        with_head
          b
          (text_run (uint8_deceq_eq b slash) rest)
          rest
          (text_run_fits (uint8_deceq_eq b slash) rest)
  }

theorem shape_nonempty
      (xs appendix : List UInt8) (shape : Equal (List UInt8) xs (Cons UInt8 percent appendix))
    : IsTrue (bool_not (empty xs)) =
  J
    (λrun _. IsTrue (bool_not (empty run)))
    Proved
    (sym (List UInt8) xs (Cons UInt8 percent appendix) shape)

theorem finished_nonempty
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods left : List UInt8)
    : IsTrue
        (bool_not
          (empty (printf_piece_octets (finish position flags width precision mods left)))) =
  shape_nonempty
    (printf_piece_octets (finish position flags width precision mods left))
    (append (prefix_octets position flags width precision mods) (first_octets left))
    (finish_shape position flags width precision mods left)

theorem decorated_nonempty
      (xs : List UInt8)
    : IsTrue (bool_not (empty (printf_piece_octets (decorated_at xs)))) =
  let
    position : Option (List UInt8) = position_at xs;
    r1 : List UInt8 = after (position_octets position) xs;
    fs : List UInt8 = span (λb. byte_member flag_octets b) r1;
    r2 : List UInt8 = after fs r1;
    w : Option PrintfAmount = width_at r2;
    r3 : List UInt8 = after (width_octets w) r2;
    p : Option PrintfAmount = precision_at r3;
    r4 : List UInt8 = after (precision_octets p) r3;
    ms : List UInt8 = span (λb. byte_member modifier_octets b) r4
  in
    finished_nonempty position fs w p ms (after ms r4)

theorem directive_nonempty
      (bare_percent : Bool) (xs : List UInt8)
    : IsTrue (bool_not (empty (printf_piece_octets (directive_choice bare_percent xs)))) =
  match bare_percent {
    True ↦ Proved;
    False ↦ decorated_nonempty xs
  }

theorem piece_nonempty
      (opener : Bool) (b : UInt8) (rest : List UInt8)
    : IsTrue (bool_not (empty (printf_piece_octets (piece_choice opener b rest)))) =
  match opener {
    False ↦ Proved;
    True ↦ directive_nonempty (starts_with percent rest) rest
  }

fn skip_octets (n : Nat) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match n {
        Zero ↦ Cons UInt8 c rest;
        Suc k ↦ skip_octets k rest
      }
  }

theorem after_is_skip
      (p xs : List UInt8)
    : Equal (List UInt8) (after p xs) (skip_octets (length UInt8 p) xs) =
  match xs {
    Nil ↦ after_empty p;
    Cons c rest ↦
      match p {
        Nil ↦ Refl;
        Cons _ more ↦ after_is_skip more rest
      }
  }

theorem scan_join
      (b : UInt8) (rest octets rebuilt : List UInt8)
    : fits octets (Cons UInt8 b rest)
      → IsTrue (bool_not (empty octets))
      → Equal (List UInt8) rebuilt (skip_octets (length UInt8 (tail octets)) rest)
      → Equal (List UInt8) (append octets rebuilt) (Cons UInt8 b rest) =
  match octets {
    Nil ↦ λ_ no _. absurd no;
    Cons c p ↦
      λfit _ ih.
        let
          skipped : List UInt8 = skip_octets (length UInt8 p) rest;
          left : List UInt8 = after p rest;
          same : Equal (List UInt8) left rebuilt =
            trans
              (List UInt8)
              left
              skipped
              rebuilt
              (after_is_skip p rest)
              (sym (List UInt8) rebuilt skipped ih)
        in
          J
            (λsuffix _. Equal (List UInt8) (append (Cons UInt8 c p) suffix) (Cons UInt8 b rest))
            fit
            same
  }

theorem scan_octets
      (skip : Nat) (xs : List UInt8)
    : Equal (List UInt8) (printf_pieces_octets (scan_from skip xs)) (skip_octets skip xs) =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      match skip {
        Suc k ↦ scan_octets k rest;
        Zero ↦
          let
            piece : PrintfPiece = piece_at b rest;
            octets : List UInt8 = printf_piece_octets piece;
            skip_piece : Nat = length UInt8 (tail octets)
          in
            scan_join
              b
              rest
              octets
              (printf_pieces_octets (scan_from skip_piece rest))
              (piece_choice_fits (uint8_deceq_eq b percent) b rest Refl)
              (piece_nonempty (uint8_deceq_eq b percent) b rest)
              (scan_octets skip_piece rest)
      }
  }

theorem skip_zero (xs : List UInt8) : Equal (List UInt8) (skip_octets Zero xs) xs =
  match xs {
    Nil ↦ Proved;
    Cons _ _ ↦ Refl
  }

pub theorem printf_scan_lossless
      (input : Bytes)
    : Equal Bytes (list_to_bytes (printf_pieces_octets (scan_printf_format input))) input =
  let
    xs : List UInt8 = bytes_to_list input;
    rebuilt : List UInt8 = printf_pieces_octets (scan_from Zero xs);
    splice : Equal (List UInt8) rebuilt xs =
      trans (List UInt8) rebuilt (skip_octets Zero xs) xs (scan_octets Zero xs) (skip_zero xs)
  in
    trans
      Bytes
      (list_to_bytes rebuilt)
      (list_to_bytes xs)
      input
      (cong (List UInt8) Bytes rebuilt xs list_to_bytes splice)
      (bytes_list_roundtrip input)

theorem text_unshielded_run
      (stop : Bool) (c : UInt8) (rest : List UInt8) (run : List UInt8)
    : Equal Bool (uint8_deceq_eq c percent) stop
      → IsTrue (text_boundary (uint8_deceq_eq c slash) run (after run rest))
      → IsTrue
        (text_boundary
          False
          (span_choice (bool_not stop) c run)
          (after (span_choice (bool_not stop) c run) (Cons UInt8 c rest))) =
  match stop {
    True ↦ λyes _. yes;
    False ↦
      λno ih.
        J
          (λfound _.
            IsTrue
              (bool_and
                (bool_not found)
                (text_boundary (uint8_deceq_eq c slash) run (after run rest))))
          ih
          (sym Bool (uint8_deceq_eq c percent) False no)
  }

theorem text_run_valid
      (shielded : Bool) (xs : List UInt8)
    : IsTrue (text_boundary shielded (text_run shielded xs) (after (text_run shielded xs) xs)) =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦
      match shielded {
        True ↦ text_run_valid False rest;
        False ↦
          text_unshielded_run
            (uint8_deceq_eq c percent)
            c
            rest
            (text_run (uint8_deceq_eq c slash) rest)
            Refl
            (text_run_valid (uint8_deceq_eq c slash) rest)
      }
  }

theorem known_not_text
      (d : PrintfDirective) (body remaining : List UInt8) (valid : Bool)
    : IsTrue (piece_text_valid (finish_known d body valid) remaining) =
  match valid {
    True ↦ Proved;
    False ↦ Proved
  }

theorem finish_final_not_text
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods prefix : List UInt8)
      (c : UInt8)
      (parsed : Option PrintfConversion)
      (remaining : List UInt8)
    : IsTrue
        (piece_text_valid
          (finish_octet position flags width precision mods prefix c parsed)
          remaining) =
  match parsed {
    None ↦ Proved;
    Some k ↦
      known_not_text
        (MkPrintfDirective position flags width precision mods k)
        (append prefix (one c))
        remaining
        (valid_conversion k flags width precision mods)
  }

theorem finish_not_text
      (position : Option (List UInt8))
      (flags : List UInt8)
      (width precision : Option PrintfAmount)
      (mods left remaining : List UInt8)
    : IsTrue (piece_text_valid (finish position flags width precision mods left) remaining) =
  match left {
    Nil ↦ Proved;
    Cons c _ ↦
      finish_final_not_text
        position
        flags
        width
        precision
        mods
        (prefix_octets position flags width precision mods)
        c
        (conversion_at conversions c)
        remaining
  }

theorem decorated_not_text
      (xs remaining : List UInt8)
    : IsTrue (piece_text_valid (decorated_at xs) remaining) =
  let
    position : Option (List UInt8) = position_at xs;
    r1 : List UInt8 = after (position_octets position) xs;
    fs : List UInt8 = span (λb. byte_member flag_octets b) r1;
    r2 : List UInt8 = after fs r1;
    w : Option PrintfAmount = width_at r2;
    r3 : List UInt8 = after (width_octets w) r2;
    p : Option PrintfAmount = precision_at r3;
    r4 : List UInt8 = after (precision_octets p) r3;
    ms : List UInt8 = span (λb. byte_member modifier_octets b) r4
  in
    finish_not_text position fs w p ms (after ms r4) remaining

theorem directive_not_text
      (bare_percent : Bool) (xs remaining : List UInt8)
    : IsTrue (piece_text_valid (directive_choice bare_percent xs) remaining) =
  match bare_percent {
    True ↦ Proved;
    False ↦ decorated_not_text xs remaining
  }

theorem piece_cut_valid
      (opener : Bool) (c : UInt8) (rest : List UInt8)
    : Equal Bool (uint8_deceq_eq c percent) opener
      → IsTrue
        (piece_text_valid
          (piece_choice opener c rest)
          (after (tail (printf_piece_octets (piece_choice opener c rest))) rest)) =
  match opener {
    True ↦
      λ_.
        directive_not_text
          (starts_with percent rest)
          rest
          (after (tail (printf_piece_octets (directive_at rest))) rest);
    False ↦
      λno.
        let
          shielded : Bool = uint8_deceq_eq c slash;
          run : List UInt8 = text_run shielded rest;
          remaining : List UInt8 = after run rest
        in
          J
            (λfound _.
              IsTrue (bool_and (bool_not found) (text_boundary shielded run remaining)))
            (text_run_valid shielded rest)
            (sym Bool (uint8_deceq_eq c percent) False no)
  }

theorem scan_valid
      (skip : Nat) (xs : List UInt8)
    : IsTrue (printf_text_valid (scan_from skip xs)) =
  match xs {
    Nil ↦ Proved;
    Cons c rest ↦
      match skip {
        Suc k ↦ scan_valid k rest;
        Zero ↦
          let
            piece : PrintfPiece = piece_at c rest;
            cut : List UInt8 = tail (printf_piece_octets piece);
            n : Nat = length UInt8 cut;
            remaining : List UInt8 = after cut rest;
            more : List PrintfPiece = scan_from n rest;
            spelled : List UInt8 = printf_pieces_octets more;
            suffix : Equal (List UInt8) remaining spelled =
              trans
                (List UInt8)
                remaining
                (skip_octets n rest)
                spelled
                (after_is_skip cut rest)
                (sym (List UInt8) spelled (skip_octets n rest) (scan_octets n rest));
            valid : IsTrue (piece_text_valid piece spelled) =
              J
                (λxs _. IsTrue (piece_text_valid piece xs))
                (piece_cut_valid (uint8_deceq_eq c percent) c rest Refl)
                suffix
          in
            (proof intro for bool_and)
              (piece_text_valid piece spelled)
              (printf_text_valid more)
              valid
              (scan_valid n rest)
      }
  }

pub theorem printf_scan_text
      (input : Bytes)
    : IsTrue (printf_text_valid (scan_printf_format input)) =
  scan_valid Zero (bytes_to_list input)
```

The decimal laws relate binary magnitudes, their rendered digits and the
reader’s digit fold. A positive magnitude has a nonzero leading digit, so
reading its plain decimal spelling cannot select octal.

```ken
fn is_d0 (d : Digit) : Bool =
  match d {
    D0 ↦ True;
    D1 ↦ False;
    D2 ↦ False;
    D3 ↦ False;
    D4 ↦ False;
    D5 ↦ False;
    D6 ↦ False;
    D7 ↦ False;
    D8 ↦ False;
    D9 ↦ False
  }

theorem doubled_digit
      (c : Bool) (d : Digit)
    : Equal Nat
        (add (mul (bit_nat (doubled_carry d)) ten) (digit_nat (doubled_low c d)))
        (add (add (digit_nat d) (digit_nat d)) (bit_nat c)) =
  match c {
    False ↦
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
      };
    True ↦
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
  }

-- (a + b) + (c + d) = (a + c) + (b + d)
theorem add_swap
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat (add (add a b) (add c d)) (add (add a c) (add b d)) =
  match d {
    Zero ↦
      trans
        Nat
        (add (add a b) c)
        (add a (add b c))
        (add (add a c) b)
        (sym Nat (add a (add b c)) (add (add a b) c) ((proof assoc for add) a b c))
        (trans
          Nat
          (add a (add b c))
          (add a (add c b))
          (add (add a c) b)
          (cong Nat Nat (add b c) (add c b) (add a) ((proof comm for add) b c))
          ((proof assoc for add) a c b));
    Suc k ↦
      cong Nat Nat (add (add a b) (add c k)) (add (add a c) (add b k)) Suc (add_swap a b c k)
  }

theorem double_digits_value
      (c : Bool) (ds : List Digit)
    : Equal Nat
        (digits_nat (double_digits c ds))
        (add (add (digits_nat ds) (digits_nat ds)) (bit_nat c)) =
  match ds {
    Nil ↦
      match c {
        False ↦ Proved;
        True ↦ Proved
      };
    Cons d rest ↦
      let
        r : Nat = digits_nat rest;
        dn : Nat = digit_nat d;
        gb : Nat = bit_nat (doubled_carry d);
        low : Nat = digit_nat (doubled_low c d);
        cb : Nat = bit_nat c;
        big : Nat = mul r ten;
        inner : Nat = digits_nat (double_digits (doubled_carry d) rest);
        s1 : Nat = add (mul (add (add r r) gb) ten) low;
        s2 : Nat = add (add (add big big) (mul gb ten)) low;
        s3 : Nat = add (add big big) (add (mul gb ten) low);
        s4 : Nat = add (add big big) (add (add dn dn) cb);
        s5 : Nat = add (add (add big big) (add dn dn)) cb;
        goal : Nat = add (add (add big dn) (add big dn)) cb
      in
        trans
          Nat
          (add (mul inner ten) low)
          s1
          goal
          (cong
            Nat
            Nat
            inner
            (add (add r r) gb)
            (λv. add (mul v ten) low)
            (double_digits_value (doubled_carry d) rest))
          (trans
            Nat
            s1
            s2
            goal
            (cong
              Nat
              Nat
              (mul (add (add r r) gb) ten)
              (add (add big big) (mul gb ten))
              (λv. add v low)
              (trans
                Nat
                (mul (add (add r r) gb) ten)
                (add (mul (add r r) ten) (mul gb ten))
                (add (add big big) (mul gb ten))
                (mul_add_distrib_l (add r r) gb ten)
                (cong
                  Nat
                  Nat
                  (mul (add r r) ten)
                  (add big big)
                  (λv. add v (mul gb ten))
                  (mul_add_distrib_l r r ten))))
            (trans
              Nat
              s2
              s3
              goal
              (sym Nat s3 s2 ((proof assoc for add) (add big big) (mul gb ten) low))
              (trans
                Nat
                s3
                s4
                goal
                (cong
                  Nat
                  Nat
                  (add (mul gb ten) low)
                  (add (add dn dn) cb)
                  (add (add big big))
                  (doubled_digit c d))
                (trans
                  Nat
                  s4
                  s5
                  goal
                  ((proof assoc for add) (add big big) (add dn dn) cb)
                  (cong
                    Nat
                    Nat
                    (add (add big big) (add dn dn))
                    (add (add big dn) (add big dn))
                    (λv. add v cb)
                    (add_swap big big dn dn))))))
  }

theorem mul_two (n : Nat) : Equal Nat (mul (Suc (Suc Zero)) n) (add n n) =
  trans
    Nat
    (mul (Suc (Suc Zero)) n)
    (mul n (Suc (Suc Zero)))
    (add n n)
    ((proof comm for mul) (Suc (Suc Zero)) n)
    (cong Nat Nat (add Zero n) n (λv. add v n) ((proof zero_l for add) n))

theorem even_value
      (p : BinPos)
    : Equal Nat
        (nat_of_bin (BinOf (PosBit False p)))
        (add (nat_of_bin (BinOf p)) (nat_of_bin (BinOf p))) =
  trans
    Nat
    (nat_of_bin (BinOf (PosBit False p)))
    (mul (Suc (Suc Zero)) (nat_of_bin (BinOf p)))
    (add (nat_of_bin (BinOf p)) (nat_of_bin (BinOf p)))
    ((proof value for bin_mul) bin_two (BinOf p))
    (mul_two (nat_of_bin (BinOf p)))

theorem bit_value
      (low : Bool) (p : BinPos)
    : Equal Nat
        (nat_of_bin (BinOf (PosBit low p)))
        (add (add (nat_of_bin (BinOf p)) (nat_of_bin (BinOf p))) (bit_nat low)) =
  match low {
    False ↦ even_value p;
    True ↦
      cong
        Nat
        Nat
        (nat_of_bin (BinOf (PosBit False p)))
        (add (nat_of_bin (BinOf p)) (nat_of_bin (BinOf p)))
        Suc
        (even_value p)
  }

theorem pos_digits_value
      (p : BinPos)
    : Equal Nat (digits_nat (pos_digits p)) (nat_of_bin (BinOf p)) =
  match p {
    PosOne ↦ Proved;
    PosBit low high ↦
      let
        n : Nat = nat_of_bin (BinOf high);
        m : Nat = digits_nat (pos_digits high)
      in
        trans
          Nat
          (digits_nat (double_digits low (pos_digits high)))
          (add (add m m) (bit_nat low))
          (nat_of_bin (BinOf (PosBit low high)))
          (double_digits_value low (pos_digits high))
          (trans
            Nat
            (add (add m m) (bit_nat low))
            (add (add n n) (bit_nat low))
            (nat_of_bin (BinOf (PosBit low high)))
            (cong Nat Nat m n (λv. add (add v v) (bit_nat low)) (pos_digits_value high))
            (sym
              Nat
              (nat_of_bin (BinOf (PosBit low high)))
              (add (add n n) (bit_nat low))
              (bit_value low high)))
  }

-- Decimal round trip.
fn led (ds : List Digit) : Bool =
  match ds {
    Nil ↦ False;
    Cons d rest ↦
      match rest {
        Nil ↦ bool_not (is_d0 d);
        Cons _ _ ↦ led rest
      }
  }

theorem led_double_onto
      (rest : List Digit) (d : Digit) (c : Bool)
    : IsTrue (led (Cons Digit d rest)) → IsTrue (led (double_digits c (Cons Digit d rest))) =
  match rest {
    Nil ↦
      match d {
        D0 ↦ λh. absurd h;
        D1 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D2 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D3 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D4 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D5 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D6 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D7 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D8 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          };
        D9 ↦
          match c {
            False ↦ λh. Proved;
            True ↦ λh. Proved
          }
      };
    Cons e r ↦ λh. led_double_onto r e (doubled_carry d) h
  }

theorem led_double
      (c : Bool) (ds : List Digit)
    : IsTrue (led ds) → IsTrue (led (double_digits c ds)) =
  match ds {
    Nil ↦ λh. absurd h;
    Cons d rest ↦ led_double_onto rest d c
  }

theorem led_digits (p : BinPos) : IsTrue (led (pos_digits p)) =
  match p {
    PosOne ↦ Proved;
    PosBit low high ↦ led_double low (pos_digits high) (led_digits high)
  }

fn step (acc : BinNat) (d : Digit) : BinNat =
  bin_add (bin_mul acc (radix_bin RadixTen)) (digit_bin d)

fn ext (acc : BinNat) (ds : List Digit) : BinNat =
  match ds {
    Nil ↦ acc;
    Cons d rest ↦ step (ext acc rest) d
  }

theorem run_digit
      (acc : BinNat) (d : Digit) (xs : List UInt8)
    : Equal DigitRun
        (digit_run RadixTen acc (Cons UInt8 (octet d) xs))
        (digit_run RadixTen (step acc d) xs) =
  match d {
    D0 ↦ Refl;
    D1 ↦ Refl;
    D2 ↦ Refl;
    D3 ↦ Refl;
    D4 ↦ Refl;
    D5 ↦ Refl;
    D6 ↦ Refl;
    D7 ↦ Refl;
    D8 ↦ Refl;
    D9 ↦ Refl
  }

theorem run_text
      (ds : List Digit) (acc : BinNat) (xs : List UInt8)
    : Equal DigitRun
        (digit_run RadixTen acc (text ds xs))
        (digit_run RadixTen (ext acc ds) xs) =
  match ds {
    Nil ↦ Refl;
    Cons d rest ↦
      trans
        DigitRun
        (digit_run RadixTen acc (text rest (Cons UInt8 (octet d) xs)))
        (digit_run RadixTen (ext acc rest) (Cons UInt8 (octet d) xs))
        (digit_run RadixTen (step (ext acc rest) d) xs)
        (run_text rest acc (Cons UInt8 (octet d) xs))
        (run_digit (ext acc rest) d xs)
  }

theorem step_value
      (acc : BinNat) (d : Digit)
    : Equal Nat (nat_of_bin (step acc d)) (add (mul (nat_of_bin acc) ten) (digit_nat d)) =
  let
    p : BinNat = bin_mul acc bin_ten;
    q : BinNat = bin_of_nat (digit_nat d);
    m : Nat = mul (nat_of_bin acc) ten
  in
    trans
      Nat
      (nat_of_bin (bin_add p q))
      (add (nat_of_bin p) (nat_of_bin q))
      (add m (digit_nat d))
      ((proof value for bin_add) p q)
      (trans
        Nat
        (add (nat_of_bin p) (nat_of_bin q))
        (add m (nat_of_bin q))
        (add m (digit_nat d))
        (cong
          Nat
          Nat
          (nat_of_bin p)
          m
          (λv. add v (nat_of_bin q))
          ((proof value for bin_mul) acc bin_ten))
        (cong
          Nat
          Nat
          (nat_of_bin q)
          (digit_nat d)
          (add m)
          ((proof value for bin_of_nat) (digit_nat d))))

theorem ext_value (ds : List Digit) : Equal Nat (nat_of_bin (ext BinZero ds)) (digits_nat ds) =
  match ds {
    Nil ↦ Proved;
    Cons d rest ↦
      trans
        Nat
        (nat_of_bin (step (ext BinZero rest) d))
        (add (mul (nat_of_bin (ext BinZero rest)) ten) (digit_nat d))
        (add (mul (digits_nat rest) ten) (digit_nat d))
        (step_value (ext BinZero rest) d)
        (cong
          Nat
          Nat
          (nat_of_bin (ext BinZero rest))
          (digits_nat rest)
          (λv. add (mul v ten) (digit_nat d))
          (ext_value rest))
  }

theorem ext_digits (p : BinPos) : Equal BinNat (ext BinZero (pos_digits p)) (BinOf p) =
  let e : BinNat =
    ext BinZero (pos_digits p)
  in
    trans
      BinNat
      e
      (bin_of_nat (nat_of_bin e))
      (BinOf p)
      (sym BinNat (bin_of_nat (nat_of_bin e)) e ((proof value for nat_of_bin) e))
      (trans
        BinNat
        (bin_of_nat (nat_of_bin e))
        (bin_of_nat (nat_of_bin (BinOf p)))
        (BinOf p)
        (cong
          Nat
          BinNat
          (nat_of_bin e)
          (nat_of_bin (BinOf p))
          bin_of_nat
          (trans
            Nat
            (nat_of_bin e)
            (digits_nat (pos_digits p))
            (nat_of_bin (BinOf p))
            (ext_value (pos_digits p))
            (pos_digits_value p)))
        ((proof value for nat_of_bin) (BinOf p)))

theorem magnitude_text_onto
      (negative : Bool) (rest : List Digit) (d : Digit) (xs : List UInt8)
    : IsTrue (led (Cons Digit d rest))
      → Equal Scanned
        (magnitude_at negative (text (Cons Digit d rest) xs))
        (finish_number negative (digit_run RadixTen BinZero (text (Cons Digit d rest) xs))) =
  match rest {
    Nil ↦
      match d {
        D0 ↦ λh. absurd h;
        D1 ↦ λh. Refl;
        D2 ↦ λh. Refl;
        D3 ↦ λh. Refl;
        D4 ↦ λh. Refl;
        D5 ↦ λh. Refl;
        D6 ↦ λh. Refl;
        D7 ↦ λh. Refl;
        D8 ↦ λh. Refl;
        D9 ↦ λh. Refl
      };
    Cons e r ↦ λh. magnitude_text_onto negative r e (Cons UInt8 (octet d) xs) h
  }

theorem magnitude_text
      (negative : Bool) (ds : List Digit) (xs : List UInt8)
    : IsTrue (led ds)
      → Equal Scanned
        (magnitude_at negative (text ds xs))
        (finish_number negative (digit_run RadixTen BinZero (text ds xs))) =
  match ds {
    Nil ↦ λh. absurd h;
    Cons d rest ↦ magnitude_text_onto negative rest d xs
  }

theorem unsigned_text_onto
      (rest : List Digit) (d : Digit) (xs : List UInt8)
    : IsTrue (led (Cons Digit d rest))
      → Equal Scanned
        (scan_number (text (Cons Digit d rest) xs))
        (magnitude_at False (text (Cons Digit d rest) xs)) =
  match rest {
    Nil ↦
      match d {
        D0 ↦ λh. absurd h;
        D1 ↦ λh. Refl;
        D2 ↦ λh. Refl;
        D3 ↦ λh. Refl;
        D4 ↦ λh. Refl;
        D5 ↦ λh. Refl;
        D6 ↦ λh. Refl;
        D7 ↦ λh. Refl;
        D8 ↦ λh. Refl;
        D9 ↦ λh. Refl
      };
    Cons e r ↦ λh. unsigned_text_onto r e (Cons UInt8 (octet d) xs) h
  }

theorem unsigned_text
      (ds : List Digit) (xs : List UInt8)
    : IsTrue (led ds)
      → Equal Scanned (scan_number (text ds xs)) (magnitude_at False (text ds xs)) =
  match ds {
    Nil ↦ λh. absurd h;
    Cons d rest ↦ unsigned_text_onto rest d xs
  }

theorem magnitude_digits
      (negative : Bool) (p : BinPos)
    : Equal Scanned
        (magnitude_at negative (text (pos_digits p) (Nil UInt8)))
        (MkScanned negative (BinOf p) PrintfIntegerOK) =
  let xs : List UInt8 =
    text (pos_digits p) (Nil UInt8)
  in
    trans
      Scanned
      (magnitude_at negative xs)
      (finish_number negative (digit_run RadixTen BinZero xs))
      (MkScanned negative (BinOf p) PrintfIntegerOK)
      (magnitude_text negative (pos_digits p) (Nil UInt8) (led_digits p))
      (trans
        Scanned
        (finish_number negative (digit_run RadixTen BinZero xs))
        (finish_number negative (MkDigitRun (ext BinZero (pos_digits p)) (Nil UInt8)))
        (MkScanned negative (BinOf p) PrintfIntegerOK)
        (cong
          DigitRun
          Scanned
          (digit_run RadixTen BinZero xs)
          (MkDigitRun (ext BinZero (pos_digits p)) (Nil UInt8))
          (finish_number negative)
          (run_text (pos_digits p) BinZero (Nil UInt8)))
        (cong
          BinNat
          Scanned
          (ext BinZero (pos_digits p))
          (BinOf p)
          (λn. finish_number negative (MkDigitRun n (Nil UInt8)))
          (ext_digits p)))

theorem scan_digits
      (n : BinNat)
    : Equal Scanned
        (scan_number (text (bin_digits n) (Nil UInt8)))
        (MkScanned False n PrintfIntegerOK) =
  match n {
    BinZero ↦ Refl;
    BinOf p ↦
      trans
        Scanned
        (scan_number (text (pos_digits p) (Nil UInt8)))
        (magnitude_at False (text (pos_digits p) (Nil UInt8)))
        (MkScanned False (BinOf p) PrintfIntegerOK)
        (unsigned_text (pos_digits p) (Nil UInt8) (led_digits p))
        (magnitude_digits False p)
  }

theorem unpadded
      (xs : List UInt8) (n : Nat)
    : Equal (List UInt8) (list_append UInt8 (fill (sub Zero n) space_byte) xs) xs =
  cong
    Nat
    (List UInt8)
    (sub Zero n)
    Zero
    (λg. list_append UInt8 (fill g space_byte) xs)
    ((proof zero_left for sub) n)

-- the octets of a plain decimal field
theorem plain_signed
      (v : PrintfInteger)
    : Equal
        (List UInt8)
        (render_printf_field plain_field (PrintfSignedField v))
        (list_append
          UInt8
          (field_prefix False PrintfMinusOnly (PrintfSignedField v))
          (text (bin_digits (magnitude v)) (Nil UInt8))) =
  unpadded
    (list_append
      UInt8
      (field_prefix False PrintfMinusOnly (PrintfSignedField v))
      (text (bin_digits (magnitude v)) (Nil UInt8)))
    (add
      (octets (field_prefix False PrintfMinusOnly (PrintfSignedField v)))
      (octets (text (bin_digits (magnitude v)) (Nil UInt8))))

theorem settled_signed
      (v : PrintfInteger) (fits : IsTrue (printf_signed_fits v))
    : Equal
        (PrintfRead PrintfInteger)
        (settle_signed v PrintfIntegerOK (printf_signed_fits v))
        (MkPrintfRead PrintfInteger v PrintfIntegerOK) =
  cong
    Bool
    (PrintfRead PrintfInteger)
    (printf_signed_fits v)
    True
    (settle_signed v PrintfIntegerOK)
    fits

theorem settled_unsigned
      (n : BinNat) (fits : IsTrue (printf_unsigned_fits n))
    : Equal
        (PrintfRead BinNat)
        (settle_unsigned False n PrintfIntegerOK (printf_unsigned_fits n))
        (MkPrintfRead BinNat n PrintfIntegerOK) =
  cong
    Bool
    (PrintfRead BinNat)
    (printf_unsigned_fits n)
    True
    (settle_unsigned False n PrintfIntegerOK)
    fits

fn shown (v : PrintfInteger) : List UInt8 =
  list_append
    UInt8
    (field_prefix False PrintfMinusOnly (PrintfSignedField v))
    (text (bin_digits (magnitude v)) (Nil UInt8))

theorem read_shown
      (v : PrintfInteger)
    : IsTrue (printf_signed_fits v)
      → Equal
        (PrintfRead PrintfInteger)
        (read_signed_octets (shown v))
        (MkPrintfRead PrintfInteger v PrintfIntegerOK) =
  match v {
    PrintfNonNegative n ↦
      match n {
        BinZero ↦ λfits. Refl;
        BinOf p ↦
          λfits.
            trans
              (PrintfRead PrintfInteger)
              (signed_of (scan_number (text (pos_digits p) (Nil UInt8))))
              (signed_of (MkScanned False (BinOf p) PrintfIntegerOK))
              (MkPrintfRead PrintfInteger (PrintfNonNegative (BinOf p)) PrintfIntegerOK)
              (cong
                Scanned
                (PrintfRead PrintfInteger)
                (scan_number (text (pos_digits p) (Nil UInt8)))
                (MkScanned False (BinOf p) PrintfIntegerOK)
                signed_of
                (scan_digits (BinOf p)))
              (settled_signed (PrintfNonNegative (BinOf p)) fits)
      };
    PrintfNegative p ↦
      λfits.
        trans
          (PrintfRead PrintfInteger)
          (signed_of (magnitude_at True (text (pos_digits p) (Nil UInt8))))
          (signed_of (MkScanned True (BinOf p) PrintfIntegerOK))
          (MkPrintfRead PrintfInteger (PrintfNegative p) PrintfIntegerOK)
          (cong
            Scanned
            (PrintfRead PrintfInteger)
            (magnitude_at True (text (pos_digits p) (Nil UInt8)))
            (MkScanned True (BinOf p) PrintfIntegerOK)
            signed_of
            (magnitude_digits True p))
          (settled_signed (PrintfNegative p) fits)
  }

-- Public field laws.

pub theorem printf_signed_roundtrip
      (v : PrintfInteger) (fits : IsTrue (printf_signed_fits v))
    : Equal
        (PrintfRead PrintfInteger)
        (read_printf_signed
          (list_to_bytes (render_printf_field plain_field (PrintfSignedField v))))
        (MkPrintfRead PrintfInteger v PrintfIntegerOK) =
  let field : List UInt8 =
    render_printf_field plain_field (PrintfSignedField v)
  in
    trans
      (PrintfRead PrintfInteger)
      (read_signed_octets (bytes_to_list (list_to_bytes field)))
      (read_signed_octets field)
      (MkPrintfRead PrintfInteger v PrintfIntegerOK)
      (cong
        (List UInt8)
        (PrintfRead PrintfInteger)
        (bytes_to_list (list_to_bytes field))
        field
        read_signed_octets
        (list_bytes_roundtrip field))
      (trans
        (PrintfRead PrintfInteger)
        (read_signed_octets field)
        (read_signed_octets (shown v))
        (MkPrintfRead PrintfInteger v PrintfIntegerOK)
        (cong
          (List UInt8)
          (PrintfRead PrintfInteger)
          field
          (shown v)
          read_signed_octets
          (plain_signed v))
        (read_shown v fits))

pub theorem printf_unsigned_roundtrip
      (n : BinNat) (fits : IsTrue (printf_unsigned_fits n))
    : Equal
        (PrintfRead BinNat)
        (read_printf_unsigned
          (list_to_bytes
            (render_printf_field plain_field (PrintfUnsignedField PrintfDecimal n))))
        (MkPrintfRead BinNat n PrintfIntegerOK) =
  let
    field : List UInt8 = render_printf_field plain_field (PrintfUnsignedField PrintfDecimal n);
    ds : List UInt8 = text (bin_digits n) (Nil UInt8)
  in
    trans
      (PrintfRead BinNat)
      (read_unsigned_octets (bytes_to_list (list_to_bytes field)))
      (read_unsigned_octets field)
      (MkPrintfRead BinNat n PrintfIntegerOK)
      (cong
        (List UInt8)
        (PrintfRead BinNat)
        (bytes_to_list (list_to_bytes field))
        field
        read_unsigned_octets
        (list_bytes_roundtrip field))
      (trans
        (PrintfRead BinNat)
        (read_unsigned_octets field)
        (read_unsigned_octets ds)
        (MkPrintfRead BinNat n PrintfIntegerOK)
        (cong
          (List UInt8)
          (PrintfRead BinNat)
          field
          ds
          read_unsigned_octets
          (unpadded ds (add Zero (octets ds))))
        (trans
          (PrintfRead BinNat)
          (read_unsigned_octets ds)
          (unsigned_of (MkScanned False n PrintfIntegerOK))
          (MkPrintfRead BinNat n PrintfIntegerOK)
          (cong
            Scanned
            (PrintfRead BinNat)
            (scan_number ds)
            (MkScanned False n PrintfIntegerOK)
            unsigned_of
            (scan_digits n))
          (settled_unsigned n fits)))
```

The field proof computes the same padding gap for all three alignments and
uses list lengths to show that it fills exactly to the requested width
when the content is shorter.

```ken
theorem fill_length (n : Nat) (b : UInt8) : Equal Nat (octets (fill n b)) n =
  match n {
    Zero ↦ Proved;
    Suc m ↦ cong Nat Nat (octets (fill m b)) m Suc (fill_length m b)
  }

theorem gap_max (w : Nat) (n : Nat) : Equal Nat (add (sub w n) n) (max w n) =
  match n {
    Zero ↦
      match w {
        Zero ↦ Proved;
        Suc v ↦ Refl
      };
    Suc m ↦
      match w {
        Zero ↦ (proof zero_l for add) (Suc m);
        Suc v ↦ cong Nat Nat (add (sub v m) m) (max v m) Suc (gap_max v m)
      }
  }

-- (g + p) + b with the gap in any of three places
theorem pad_length
      (width : Nat) (align : PrintfAlignment) (prefix : List UInt8) (body : List UInt8)
    : Equal Nat
        (octets (pad_printf_octets width align prefix body))
        (max width (add (octets prefix) (octets body))) =
  let
    p : Nat = octets prefix;
    b : Nat = octets body;
    n : Nat = add p b;
    g : Nat = sub width n;
    spaces : List UInt8 = fill g (32 : UInt8);
    zeros : List UInt8 = fill g (48 : UInt8);
    whole : List UInt8 = list_append UInt8 prefix body
  in
    trans
      Nat
      (octets (pad_printf_octets width align prefix body))
      (add g n)
      (max width n)
      (match align {
        PrintfAlignRight ↦
          trans
            Nat
            (octets (list_append UInt8 spaces whole))
            (add (octets spaces) (octets whole))
            (add g n)
            ((proof length for list_append) UInt8 spaces whole)
            (trans
              Nat
              (add (octets spaces) (octets whole))
              (add g (octets whole))
              (add g n)
              (cong
                Nat
                Nat
                (octets spaces)
                g
                (λv. add v (octets whole))
                (fill_length g (32 : UInt8)))
              (cong
                Nat
                Nat
                (octets whole)
                n
                (add g)
                ((proof length for list_append) UInt8 prefix body)));
        PrintfAlignLeft ↦
          trans
            Nat
            (octets (list_append UInt8 whole spaces))
            (add (octets whole) (octets spaces))
            (add g n)
            ((proof length for list_append) UInt8 whole spaces)
            (trans
              Nat
              (add (octets whole) (octets spaces))
              (add n g)
              (add g n)
              (trans
                Nat
                (add (octets whole) (octets spaces))
                (add n (octets spaces))
                (add n g)
                (cong
                  Nat
                  Nat
                  (octets whole)
                  n
                  (λv. add v (octets spaces))
                  ((proof length for list_append) UInt8 prefix body))
                (cong Nat Nat (octets spaces) g (add n) (fill_length g (32 : UInt8))))
              ((proof comm for add) n g));
        PrintfZeroFill ↦
          trans
            Nat
            (octets (list_append UInt8 prefix (list_append UInt8 zeros body)))
            (add p (octets (list_append UInt8 zeros body)))
            (add g n)
            ((proof length for list_append) UInt8 prefix (list_append UInt8 zeros body))
            (trans
              Nat
              (add p (octets (list_append UInt8 zeros body)))
              (add p (add g b))
              (add g n)
              (cong
                Nat
                Nat
                (octets (list_append UInt8 zeros body))
                (add g b)
                (add p)
                (trans
                  Nat
                  (octets (list_append UInt8 zeros body))
                  (add (octets zeros) b)
                  (add g b)
                  ((proof length for list_append) UInt8 zeros body)
                  (cong Nat Nat (octets zeros) g (λv. add v b) (fill_length g (48 : UInt8)))))
              (trans
                Nat
                (add p (add g b))
                (add (add p g) b)
                (add g n)
                ((proof assoc for add) p g b)
                (trans
                  Nat
                  (add (add p g) b)
                  (add (add g p) b)
                  (add g n)
                  (cong Nat Nat (add p g) (add g p) (λv. add v b) ((proof comm for add) p g))
                  (sym Nat (add g (add p b)) (add (add g p) b) ((proof assoc for add) g p b)))))
      })
      (gap_max width n)

-- the shape of the public law: padding is a function of the unpadded field only
theorem pad_exact
      (width : Nat) (align : PrintfAlignment) (prefix : List UInt8) (body : List UInt8)
    : Equal Nat
        (octets (pad_printf_octets width align prefix body))
        (max width (octets (pad_printf_octets Zero align prefix body))) =
  let n : Nat =
    add (octets prefix) (octets body)
  in
    trans
      Nat
      (octets (pad_printf_octets width align prefix body))
      (max width n)
      (max width (octets (pad_printf_octets Zero align prefix body)))
      (pad_length width align prefix body)
      (cong
        Nat
        Nat
        n
        (octets (pad_printf_octets Zero align prefix body))
        (max width)
        (sym
          Nat
          (octets (pad_printf_octets Zero align prefix body))
          n
          (pad_length Zero align prefix body)))

pub theorem printf_render_width
      (width : Nat)
      (precision : Option Nat)
      (left : Bool)
      (zero : Bool)
      (alternate : Bool)
      (signs : PrintfSignStyle)
      (v : PrintfFieldValue)
    : Equal Nat
        (length
          UInt8
          (render_printf_field (MkPrintfFieldSpec width precision left zero alternate signs) v))
        (max
          width
          (length
            UInt8
            (render_printf_field
              (MkPrintfFieldSpec Zero precision left zero alternate signs)
              v))) =
  pad_exact
    width
    (field_align precision left zero v)
    (field_prefix alternate signs v)
    (field_body precision alternate v)

theorem signed_top : Equal Bool (printf_signed_fits (PrintfNonNegative signed_max)) True =
  Proved

theorem signed_above
    : Equal Bool (printf_signed_fits (PrintfNonNegative (BinOf signed_min))) False =
  Proved

theorem signed_bottom : Equal Bool (printf_signed_fits (PrintfNegative signed_min)) True =
  Proved

theorem signed_below
    : Equal Bool (printf_signed_fits (PrintfNegative (all_ones (Suc sixty_two)))) False =
  Proved

theorem unsigned_top : Equal Bool (printf_unsigned_fits unsigned_max) True = Proved

theorem unsigned_above : Equal Bool (printf_unsigned_fits unsigned_span) False = Proved
```

## Design notes

The scanner cuts the original octets. Text pieces retain backslash pairs;
only the client decodes them. The octets that emerge from decoding are not
fed back through this scanner.

The reader accumulates in `BinNat`, without converting a large operand to
unary `Nat`. A negative unsigned magnitude is subtracted from 2⁶⁴ only after
its range check passes; zero bypasses the subtraction. Decimal output builds
digits by doubling and adding the next binary bit. The round-trip proof
relates that conversion and the parser's decimal fold to their natural
values, and proves that a positive magnitude's leading digit is nonzero.
Only the laws, not the renderer, reason through the unary value of a large
binary operand. Six closed checks pin the machine limits separately from
the range premises of the round-trip laws.

## References

- [Printf formats][spec] — the format grammar and compatibility boundary.
- [Backslash escapes][escapes] — the separate byte decoder for format text
  and `%b`.

[spec]: ../../../../spec/50-stdlib/97-printf-format.md
[escapes]: ../../../../spec/50-stdlib/96-backslash-escape.md

## Trust & derivation

The [spec][spec] lists the public operations and five completion laws.
Private phase and splice lemmas carry the scanner argument on `List UInt8`.
The `Bytes` boundary uses the existing `bytes_list_roundtrip` and
`list_bytes_roundtrip`; byte equality uses `uint8_deceq_sound`, derived from
`int_eq_sound` and `uint8_int_retract`. Numeric laws reuse the binary and
natural arithmetic value proofs. The field-width proof computes the padding
gap and uses the list length laws for each of the three alignments.

The package adds no trusted identity. See the [conformance seed][seed] for
the exercised parser, numeric and field boundaries.

[seed]: ../../../../conformance/stdlib/text/seed-printf-format.md
