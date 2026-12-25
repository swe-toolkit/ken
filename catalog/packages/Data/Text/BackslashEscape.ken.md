# Backslash escapes

Decode raw bytes in the `echo -e`, `printf` format, or `printf` `%b` dialect.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Both tools read backslash escapes, but which bytes an escape consumes
can depend on where it appears. A leading `0` can mark an octal escape
rather than counting toward its width; a missing hex digit can be literal
text or an error. `decode_backslash_escapes` takes the dialect explicitly.
It returns the bytes emitted before exhaustion, a stop, or a malformed
escape, without coupling the decoder to a tool's output policy.

The contract is [§96](../../../../spec/50-stdlib/96-backslash-escape.md).

## Definition

`EscapeState` records where the decoder is in the text or within an
escape. Each byte gives either an emitted fragment and a next state or a
terminal outcome. Traversing this transition function yields the decoded
prefix and ending; an end-of-input transition finishes pending octal or
hex digits or reports an incomplete universal escape.

`decode_onto` makes that traversal with tail calls only, so a long text
needs no more stack than a short one. It keeps the bytes decoded so far
in reverse and turns them round once, at the end. `escape_output` and
`escape_end` say the same thing directly, in order, for the laws.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesPrimitiveContracts (bytes_concat_list_view)

import Data.Collections.Derived (list_append)

pub data EscapeDialect = EchoEscapes | PrintfFormatEscapes | PrintfArgumentEscapes

export EchoEscapes, PrintfFormatEscapes, PrintfArgumentEscapes

pub data EscapeError = MissingHexadecimal | InvalidUniversalCharacter Bytes

export MissingHexadecimal, InvalidUniversalCharacter

pub data EscapeEnd = Exhausted | Stopped | Malformed EscapeError

export Exhausted, Stopped, Malformed

pub data EscapeResult = MkEscapeResult Bytes EscapeEnd

export MkEscapeResult

pub fn decode_backslash_escapes (dialect : EscapeDialect) (text : Bytes) : EscapeResult =
  decode_onto dialect (Nil UInt8) EscapeText (bytes_to_list text)

data EscapeState =
  EscapeText
  | EscapeSlash
  | EscapeOctal Nat Int
  | EscapeHex
  | EscapeHexNext Int
  | EscapeUniversal Nat Int (List UInt8)

data EscapeStep = EscapeGo (List UInt8) EscapeState | EscapeHalt EscapeEnd

-- `done` holds the bytes decoded so far, last one first.
fn decode_onto
      (d : EscapeDialect) (done : List UInt8) (state : EscapeState) (xs : List UInt8)
    : EscapeResult =
  match xs {
    Nil ↦ decoded done (escape_last_output d state) (escape_last_end d state);
    Cons b rest ↦ follow_onto d done rest (escape_step d state b)
  }

fn follow_onto
      (d : EscapeDialect) (done : List UInt8) (rest : List UInt8) (step : EscapeStep)
    : EscapeResult =
  match step {
    EscapeGo out next ↦ decode_onto d (reverse_onto out done) next rest;
    EscapeHalt end ↦ decoded done (Nil UInt8) end
  }

fn decoded (done : List UInt8) (last : List UInt8) (end : EscapeEnd) : EscapeResult =
  MkEscapeResult (list_to_bytes (reverse_onto done last)) end

fn reverse_onto (xs : List UInt8) (acc : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ acc;
    Cons b rest ↦ reverse_onto rest (Cons UInt8 b acc)
  }

-- The laws speak about the next four functions; the decoder does not run them.
fn escape_output (d : EscapeDialect) (state : EscapeState) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ escape_last_output d state;
    Cons b rest ↦ follow_output d rest (escape_step d state b)
  }

fn follow_output (d : EscapeDialect) (rest : List UInt8) (step : EscapeStep) : List UInt8 =
  match step {
    EscapeGo out next ↦ list_append UInt8 out (escape_output d next rest);
    EscapeHalt end ↦ Nil UInt8
  }

fn escape_end (d : EscapeDialect) (state : EscapeState) (xs : List UInt8) : EscapeEnd =
  match xs {
    Nil ↦ escape_last_end d state;
    Cons b rest ↦ follow_end d rest (escape_step d state b)
  }

fn follow_end (d : EscapeDialect) (rest : List UInt8) (step : EscapeStep) : EscapeEnd =
  match step {
    EscapeGo out next ↦ escape_end d next rest;
    EscapeHalt end ↦ end
  }

fn escape_last_output (d : EscapeDialect) (state : EscapeState) : List UInt8 =
  match state {
    EscapeText ↦ Nil UInt8;
    EscapeSlash ↦ one slash_byte;
    EscapeOctal more value ↦ one (escape_octal_byte value);
    EscapeHex ↦
      match d {
        EchoEscapes ↦ Cons UInt8 slash_byte (one (120 : UInt8));
        PrintfFormatEscapes ↦ Nil UInt8;
        PrintfArgumentEscapes ↦ Nil UInt8
      };
    EscapeHexNext value ↦ one (int_to_uint8_raw value);
    EscapeUniversal more value seen ↦ Nil UInt8
  }

fn escape_last_end (d : EscapeDialect) (state : EscapeState) : EscapeEnd =
  match state {
    EscapeText ↦ Exhausted;
    EscapeSlash ↦ Exhausted;
    EscapeOctal more value ↦ Exhausted;
    EscapeHex ↦
      match d {
        EchoEscapes ↦ Exhausted;
        PrintfFormatEscapes ↦ Malformed MissingHexadecimal;
        PrintfArgumentEscapes ↦ Malformed MissingHexadecimal
      };
    EscapeHexNext value ↦ Exhausted;
    EscapeUniversal more value seen ↦ Malformed MissingHexadecimal
  }

fn escape_step (d : EscapeDialect) (state : EscapeState) (b : UInt8) : EscapeStep =
  match state {
    EscapeText ↦ text_step b (is_slash b);
    EscapeSlash ↦ slash_step d b (uint8_to_int b);
    EscapeOctal more value ↦ octal_step more value b (octal_digit b);
    EscapeHex ↦ hex_step d b (hex_digit b);
    EscapeHexNext value ↦ hex_next_step value b (hex_digit b);
    EscapeUniversal more value seen ↦
      universal_step more value (list_append UInt8 seen (one b)) (hex_digit b)
  }

fn text_step (b : UInt8) (slash : Bool) : EscapeStep =
  match slash {
    True ↦ EscapeGo (Nil UInt8) EscapeSlash;
    False ↦ EscapeGo (one b) EscapeText
  }

fn after (out : List UInt8) (b : UInt8) (slash : Bool) : EscapeStep =
  match slash {
    True ↦ EscapeGo out EscapeSlash;
    False ↦ EscapeGo (list_append UInt8 out (one b)) EscapeText
  }

fn octal_step (more : Nat) (value : Int) (b : UInt8) (digit : Option Int) : EscapeStep =
  match digit {
    None ↦ after (one (escape_octal_byte value)) b (is_slash b);
    Some k ↦
      match more {
        Zero ↦ EscapeGo (one (escape_octal_byte (octal_push value k))) EscapeText;
        Suc less ↦ EscapeGo (Nil UInt8) (EscapeOctal less (octal_push value k))
      }
  }

fn hex_step (d : EscapeDialect) (b : UInt8) (digit : Option Int) : EscapeStep =
  match digit {
    Some k ↦ EscapeGo (Nil UInt8) (EscapeHexNext k);
    None ↦
      match d {
        EchoEscapes ↦ after (Cons UInt8 slash_byte (one (120 : UInt8))) b (is_slash b);
        PrintfFormatEscapes ↦ EscapeHalt (Malformed MissingHexadecimal);
        PrintfArgumentEscapes ↦ EscapeHalt (Malformed MissingHexadecimal)
      }
  }

fn hex_next_step (value : Int) (b : UInt8) (digit : Option Int) : EscapeStep =
  match digit {
    Some k ↦ EscapeGo (one (int_to_uint8_raw (hex_push value k))) EscapeText;
    None ↦ after (one (int_to_uint8_raw value)) b (is_slash b)
  }

fn universal_step
      (more : Nat) (value : Int) (seen : List UInt8) (digit : Option Int)
    : EscapeStep =
  match digit {
    None ↦ EscapeHalt (Malformed MissingHexadecimal);
    Some k ↦
      match more {
        Suc less ↦ EscapeGo (Nil UInt8) (EscapeUniversal less (hex_push value k) seen);
        Zero ↦ universal_done seen (hex_push value k)
      }
  }

fn universal_done (seen : List UInt8) (value : Int) : EscapeStep =
  match in_range (55296 : Int) (57343 : Int) value {
    True ↦ EscapeHalt (Malformed (InvalidUniversalCharacter (list_to_bytes (lower_hex seen))));
    False ↦ EscapeGo (universal_output seen value) EscapeText
  }

fn universal_output (seen : List UInt8) (value : Int) : List UInt8 =
  match leq_int value (127 : Int) {
    True ↦ one (int_to_uint8_raw value);
    False ↦
      match leq_int value (2047 : Int) {
        True ↦ Cons UInt8 (utf8_lead (192 : Int) value (64 : Int)) (one (utf8_tail value));
        False ↦
          match leq_int value (65535 : Int) {
            True ↦
              Cons UInt8 (utf8_lead (224 : Int) value (4096 : Int))
              (Cons UInt8 (utf8_tail (div_int value (64 : Int)))
              (one (utf8_tail value)));
            False ↦
              match leq_int value (1114111 : Int) {
                True ↦
                  Cons UInt8 (utf8_lead (240 : Int) value (262144 : Int))
                  (Cons UInt8 (utf8_tail (div_int value (4096 : Int)))
                  (Cons UInt8 (utf8_tail (div_int value (64 : Int)))
                  (one (utf8_tail value))));
                False ↦ upper_hex seen
              }
          }
      }
  }

fn utf8_lead (mark : Int) (value : Int) (unit : Int) : UInt8 =
  int_to_uint8_raw (add_int mark (div_int value unit))

fn utf8_tail (value : Int) : UInt8 =
  int_to_uint8_raw (add_int (128 : Int) (mod_int value (64 : Int)))

fn lower_hex (xs : List UInt8) : List UInt8 = shift_letters (65 : Int) (70 : Int) (32 : Int) xs

fn upper_hex (xs : List UInt8) : List UInt8 =
  shift_letters (97 : Int) (102 : Int) (sub_int (0 : Int) (32 : Int)) xs

fn shift_letters (low : Int) (high : Int) (by : Int) (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons b rest ↦
      Cons
        UInt8
        (shift_letter by b (in_range low high (uint8_to_int b)))
        (shift_letters low high by rest)
  }

fn shift_letter (by : Int) (b : UInt8) (inside : Bool) : UInt8 =
  match inside {
    True ↦ int_to_uint8_raw (add_int (uint8_to_int b) by);
    False ↦ b
  }

fn slash_step (d : EscapeDialect) (b : UInt8) (code : Int) : EscapeStep =
  match control_escape code {
    Some out ↦ EscapeGo (one out) EscapeText;
    None ↦
      match eq_int code (99 : Int) {
        True ↦ EscapeHalt Stopped;
        False ↦
          match octal_digit b {
            Some k ↦ EscapeGo (Nil UInt8) (EscapeOctal (octal_room d (eq_int k (0 : Int))) k);
            None ↦
              match eq_int code (120 : Int) {
                True ↦ EscapeGo (Nil UInt8) EscapeHex;
                False ↦ slash_dialect_step d b code
              }
          }
      }
  }

fn octal_room (d : EscapeDialect) (zero : Bool) : Nat =
  match zero {
    False ↦ Suc Zero;
    True ↦
      match d {
        PrintfFormatEscapes ↦ Suc Zero;
        EchoEscapes ↦ Suc (Suc Zero);
        PrintfArgumentEscapes ↦ Suc (Suc Zero)
      }
  }

fn slash_dialect_step (d : EscapeDialect) (b : UInt8) (code : Int) : EscapeStep =
  match d {
    EchoEscapes ↦ EscapeGo (as_written b) EscapeText;
    PrintfFormatEscapes ↦ printf_step b code;
    PrintfArgumentEscapes ↦ printf_step b code
  }

fn printf_step (b : UInt8) (code : Int) : EscapeStep =
  match eq_int code (34 : Int) {
    True ↦ EscapeGo (one b) EscapeText;
    False ↦
      match eq_int code (117 : Int) {
        True ↦
          EscapeGo
            (Nil UInt8)
            (EscapeUniversal (Suc (Suc (Suc Zero))) (0 : Int) (as_written b));
        False ↦
          match eq_int code (85 : Int) {
            True ↦
              EscapeGo
                (Nil UInt8)
                (EscapeUniversal
                  (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))
                  (0 : Int)
                  (as_written b));
            False ↦ EscapeGo (as_written b) EscapeText
          }
      }
  }

fn control_escape (code : Int) : Option UInt8 =
  match eq_int code (97 : Int) {
    True ↦ Some UInt8 (7 : UInt8);
    False ↦
      match eq_int code (98 : Int) {
        True ↦ Some UInt8 (8 : UInt8);
        False ↦
          match eq_int code (101 : Int) {
            True ↦ Some UInt8 (27 : UInt8);
            False ↦
              match eq_int code (102 : Int) {
                True ↦ Some UInt8 (12 : UInt8);
                False ↦
                  match eq_int code (110 : Int) {
                    True ↦ Some UInt8 (10 : UInt8);
                    False ↦
                      match eq_int code (114 : Int) {
                        True ↦ Some UInt8 (13 : UInt8);
                        False ↦
                          match eq_int code (116 : Int) {
                            True ↦ Some UInt8 (9 : UInt8);
                            False ↦
                              match eq_int code (118 : Int) {
                                True ↦ Some UInt8 (11 : UInt8);
                                False ↦
                                  match eq_int code (92 : Int) {
                                    True ↦ Some UInt8 (92 : UInt8);
                                    False ↦ None UInt8
                                  }
                              }
                          }
                      }
                  }
              }
          }
      }
  }

fn in_range (low : Int) (high : Int) (n : Int) : Bool =
  bool_and (leq_int low n) (leq_int n high)

fn octal_digit (b : UInt8) : Option Int =
  match in_range (48 : Int) (55 : Int) (uint8_to_int b) {
    True ↦ Some Int (sub_int (uint8_to_int b) (48 : Int));
    False ↦ None Int
  }

fn hex_digit (b : UInt8) : Option Int =
  match in_range (48 : Int) (57 : Int) (uint8_to_int b) {
    True ↦ Some Int (sub_int (uint8_to_int b) (48 : Int));
    False ↦
      match in_range (97 : Int) (102 : Int) (uint8_to_int b) {
        True ↦ Some Int (sub_int (uint8_to_int b) (87 : Int));
        False ↦
          match in_range (65 : Int) (70 : Int) (uint8_to_int b) {
            True ↦ Some Int (sub_int (uint8_to_int b) (55 : Int));
            False ↦ None Int
          }
      }
  }

fn octal_push (value : Int) (k : Int) : Int = add_int (mul_int value (8 : Int)) k

fn hex_push (value : Int) (k : Int) : Int = add_int (mul_int value (16 : Int)) k

fn escape_octal_byte (value : Int) : UInt8 = int_to_uint8_raw (mod_int value byte_base)

fn is_slash (b : UInt8) : Bool = eq_int (uint8_to_int b) (92 : Int)

fn as_written (b : UInt8) : List UInt8 = Cons UInt8 slash_byte (one b)

fn one (b : UInt8) : List UInt8 = Cons UInt8 b (Nil UInt8)

const slash_byte : UInt8 = (92 : UInt8)
```

## Using it

Call `decode_backslash_escapes` on the bytes alone. For `5c 30 31 30 31`
(`\0101`), `EchoEscapes` and `PrintfArgumentEscapes` return `41` with
`Exhausted`. `PrintfFormatEscapes` returns `08 31` with `Exhausted`.
For `p\cx`, each returns `70` with `Stopped`; the caller suppresses any
later output, including an `echo` newline. In a `printf` dialect, `p\xg`
returns `70` with `Malformed MissingHexadecimal`; the caller can write the
prefix before reporting the error.

## Laws & proofs

`decode_onto_agrees` shows that the decoder returns the bytes of
`escape_output` and the ending of `escape_end`, for every dialect, state,
input and bytes already decoded. The laws below are proved about those two
functions and carried over by `decode_agrees`.

`decode_plain` follows the no-backslash condition through each scan step.
`decode_stop` shows that extending the input preserves a reached halt and
the bytes up to it; `decode_stop_reached` supplies the halt when a caller
appends `stop_escape` to plain bytes. These proofs use induction on the
structural byte view, plus the existing byte concatenation contract.

`decode_octal` proves the three-digit case by the finite digit constructors,
including the leading-zero dialect distinction and wrap modulo 256.
`decode_octal_roundtrip` uses the stated equality and byte-range premises
to recover a supplied byte. It does not extract digits from an abstract
`UInt8` or claim any arbitrary suffix will be left unconsumed.

```ken
pub fn backslash_free (text : Bytes) : Bool = escape_free (bytes_to_list text)

fn escape_free (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons b rest ↦ bool_and (bool_not (is_slash b)) (escape_free rest)
  }

theorem plain_output_case
      (d : EscapeDialect) (b : UInt8) (rest : List UInt8) (slash : Bool)
    : IsTrue (bool_not slash)
      → Equal (List UInt8) (escape_output d EscapeText rest) rest
      → Equal (List UInt8) (follow_output d rest (text_step b slash)) (Cons UInt8 b rest) =
  match slash {
    True ↦ λno. λih. absurd no;
    False ↦
      λno.
        λih.
          cong
            (List UInt8)
            (List UInt8)
            (escape_output d EscapeText rest)
            rest
            (Cons UInt8 b)
            ih
  }

theorem plain_output
      (d : EscapeDialect) (xs : List UInt8)
    : IsTrue (escape_free xs) → Equal (List UInt8) (escape_output d EscapeText xs) xs =
  match xs {
    Nil ↦ λfree. Proved;
    Cons b rest ↦
      λfree.
        plain_output_case
          d
          b
          rest
          (is_slash b)
          ((proof left for bool_and) (bool_not (is_slash b)) (escape_free rest) free)
          (plain_output
            d
            rest
            ((proof right for bool_and) (bool_not (is_slash b)) (escape_free rest) free))
  }

theorem plain_end_case
      (d : EscapeDialect) (b : UInt8) (rest : List UInt8) (slash : Bool)
    : IsTrue (bool_not slash)
      → Equal EscapeEnd (escape_end d EscapeText rest) Exhausted
      → Equal EscapeEnd (follow_end d rest (text_step b slash)) Exhausted =
  match slash {
    True ↦ λno. λih. absurd no;
    False ↦ λno. λih. ih
  }

theorem plain_end
      (d : EscapeDialect) (xs : List UInt8)
    : IsTrue (escape_free xs) → Equal EscapeEnd (escape_end d EscapeText xs) Exhausted =
  match xs {
    Nil ↦ λfree. Proved;
    Cons b rest ↦
      λfree.
        plain_end_case
          d
          b
          rest
          (is_slash b)
          ((proof left for bool_and) (bool_not (is_slash b)) (escape_free rest) free)
          (plain_end
            d
            rest
            ((proof right for bool_and) (bool_not (is_slash b)) (escape_free rest) free))
  }

fn escape_list_result (d : EscapeDialect) (xs : List UInt8) : EscapeResult =
  MkEscapeResult (list_to_bytes (escape_output d EscapeText xs)) (escape_end d EscapeText xs)

theorem reverse_onto_twice
      (xs : List UInt8) (acc : List UInt8) (tail : List UInt8)
    : Equal
        (List UInt8)
        (reverse_onto (reverse_onto xs acc) tail)
        (reverse_onto acc (list_append UInt8 xs tail)) =
  match xs {
    Nil ↦ Refl;
    Cons b rest ↦ reverse_onto_twice rest (Cons UInt8 b acc) tail
  }

theorem follow_onto_agrees
      (d : EscapeDialect) (done : List UInt8) (rest : List UInt8) (step : EscapeStep)
    : ((before : List UInt8)
        → (state : EscapeState)
        → Equal
        EscapeResult
        (decode_onto d before state rest)
        (decoded before (escape_output d state rest) (escape_end d state rest)))
      → Equal EscapeResult
        (follow_onto d done rest step)
        (decoded done (follow_output d rest step) (follow_end d rest step)) =
  match step {
    EscapeGo out next ↦
      λih.
        trans
          EscapeResult
          (decode_onto d (reverse_onto out done) next rest)
          (decoded (reverse_onto out done) (escape_output d next rest) (escape_end d next rest))
          (decoded
            done
            (list_append UInt8 out (escape_output d next rest))
            (escape_end d next rest))
          (ih (reverse_onto out done) next)
          (cong
            (List UInt8)
            EscapeResult
            (reverse_onto (reverse_onto out done) (escape_output d next rest))
            (reverse_onto done (list_append UInt8 out (escape_output d next rest)))
            (λoctets. MkEscapeResult (list_to_bytes octets) (escape_end d next rest))
            (reverse_onto_twice out done (escape_output d next rest)));
    EscapeHalt end ↦ λih. Refl
  }

theorem decode_onto_agrees
      (d : EscapeDialect) (done : List UInt8) (state : EscapeState) (xs : List UInt8)
    : Equal EscapeResult
        (decode_onto d done state xs)
        (decoded done (escape_output d state xs) (escape_end d state xs)) =
  match xs {
    Nil ↦ Refl;
    Cons b rest ↦
      follow_onto_agrees
        d
        done
        rest
        (escape_step d state b)
        (λbefore. λnext. decode_onto_agrees d before next rest)
  }

theorem decode_agrees
      (d : EscapeDialect) (text : Bytes)
    : Equal EscapeResult
        (decode_backslash_escapes d text)
        (escape_list_result d (bytes_to_list text)) =
  decode_onto_agrees d (Nil UInt8) EscapeText (bytes_to_list text)

theorem decode_view
      (d : EscapeDialect)
      (text : Bytes)
      (xs : List UInt8)
      (viewed : Equal (List UInt8) (bytes_to_list text) xs)
    : Equal EscapeResult (decode_backslash_escapes d text) (escape_list_result d xs) =
  trans
    EscapeResult
    (decode_backslash_escapes d text)
    (escape_list_result d (bytes_to_list text))
    (escape_list_result d xs)
    (decode_agrees d text)
    (cong (List UInt8) EscapeResult (bytes_to_list text) xs (escape_list_result d) viewed)

theorem result_cong
      (o1 : List UInt8)
      (o2 : List UInt8)
      (e1 : EscapeEnd)
      (e2 : EscapeEnd)
      (ho : Equal (List UInt8) o1 o2)
      (he : Equal EscapeEnd e1 e2)
    : Equal EscapeResult
        (MkEscapeResult (list_to_bytes o1) e1)
        (MkEscapeResult (list_to_bytes o2) e2) =
  trans
    EscapeResult
    (MkEscapeResult (list_to_bytes o1) e1)
    (MkEscapeResult (list_to_bytes o2) e1)
    (MkEscapeResult (list_to_bytes o2) e2)
    (cong (List UInt8) EscapeResult o1 o2 (λo. MkEscapeResult (list_to_bytes o) e1) ho)
    (cong EscapeEnd EscapeResult e1 e2 (λe. MkEscapeResult (list_to_bytes o2) e) he)

theorem decode_list_view
      (d : EscapeDialect) (xs : List UInt8)
    : Equal EscapeResult
        (decode_backslash_escapes d (list_to_bytes xs))
        (escape_list_result d xs) =
  decode_view d (list_to_bytes xs) xs (list_bytes_roundtrip xs)

pub theorem decode_plain
      (d : EscapeDialect) (text : Bytes) (free : IsTrue (backslash_free text))
    : Equal EscapeResult (decode_backslash_escapes d text) (MkEscapeResult text Exhausted) =
  trans
    EscapeResult
    (decode_backslash_escapes d text)
    (escape_list_result d (bytes_to_list text))
    (MkEscapeResult text Exhausted)
    (decode_agrees d text)
    (trans
      EscapeResult
      (escape_list_result d (bytes_to_list text))
      (MkEscapeResult (list_to_bytes (bytes_to_list text)) Exhausted)
      (MkEscapeResult text Exhausted)
      (result_cong
        (escape_output d EscapeText (bytes_to_list text))
        (bytes_to_list text)
        (escape_end d EscapeText (bytes_to_list text))
        Exhausted
        (plain_output d (bytes_to_list text) free)
        (plain_end d (bytes_to_list text) free))
      (cong
        Bytes
        EscapeResult
        (list_to_bytes (bytes_to_list text))
        text
        (λb. MkEscapeResult b Exhausted)
        (bytes_list_roundtrip text)))

fn end_stopped (end : EscapeEnd) : Bool =
  match end {
    Exhausted ↦ False;
    Stopped ↦ True;
    Malformed e ↦ False
  }

fn result_end (r : EscapeResult) : EscapeEnd =
  match r {
    MkEscapeResult out end ↦ end
  }

theorem last_never_stops
      (d : EscapeDialect) (state : EscapeState)
    : IsTrue (end_stopped (escape_last_end d state)) → Bottom =
  match state {
    EscapeText ↦ λs. s;
    EscapeSlash ↦ λs. s;
    EscapeOctal more value ↦ λs. s;
    EscapeHex ↦
      match d {
        EchoEscapes ↦ λs. s;
        PrintfFormatEscapes ↦ λs. s;
        PrintfArgumentEscapes ↦ λs. s
      };
    EscapeHexNext value ↦ λs. s;
    EscapeUniversal more value seen ↦ λs. s
  }

theorem stop_output_case
      (d : EscapeDialect) (xs : List UInt8) (more : List UInt8) (step : EscapeStep)
    : ((state : EscapeState)
        → IsTrue
        (end_stopped (escape_end d state xs))
        → Equal
        (List UInt8)
        (escape_output d state (list_append UInt8 xs more))
        (escape_output d state xs))
      → IsTrue (end_stopped (follow_end d xs (step)))
      → Equal
        (List UInt8)
        (follow_output d (list_append UInt8 xs more) (step))
        (follow_output d xs (step)) =
  match step {
    EscapeGo out next ↦
      λih.
        λs.
          cong
            (List UInt8)
            (List UInt8)
            (escape_output d next (list_append UInt8 xs more))
            (escape_output d next xs)
            (list_append UInt8 out)
            (ih next s);
    EscapeHalt end ↦ λih. λs. Proved
  }

theorem stop_output
      (d : EscapeDialect) (state : EscapeState) (xs : List UInt8) (more : List UInt8)
    : IsTrue (end_stopped (escape_end d state xs))
      → Equal
        (List UInt8)
        (escape_output d state (list_append UInt8 xs more))
        (escape_output d state xs) =
  match xs {
    Nil ↦ λs. absurd (last_never_stops d state s);
    Cons b rest ↦
      stop_output_case d rest more (escape_step d state b) (λnext. stop_output d next rest more)
  }

theorem stop_end_case
      (d : EscapeDialect) (xs : List UInt8) (more : List UInt8) (step : EscapeStep)
    : ((state : EscapeState)
        → IsTrue
        (end_stopped (escape_end d state xs))
        → Equal
        EscapeEnd
        (escape_end d state (list_append UInt8 xs more))
        (escape_end d state xs))
      → IsTrue (end_stopped (follow_end d xs (step)))
      → Equal EscapeEnd
        (follow_end d (list_append UInt8 xs more) (step))
        (follow_end d xs (step)) =
  match step {
    EscapeGo out next ↦ λih. λs. ih next s;
    EscapeHalt end ↦ λih. λs. Refl
  }

theorem stop_end
      (d : EscapeDialect) (state : EscapeState) (xs : List UInt8) (more : List UInt8)
    : IsTrue (end_stopped (escape_end d state xs))
      → Equal EscapeEnd
        (escape_end d state (list_append UInt8 xs more))
        (escape_end d state xs) =
  match xs {
    Nil ↦ λs. absurd (last_never_stops d state s);
    Cons b rest ↦
      stop_end_case d rest more (escape_step d state b) (λnext. stop_end d next rest more)
  }

theorem stopped_of
      (d : EscapeDialect)
      (xs : List UInt8)
      (out : Bytes)
      (stopped : Equal EscapeResult (escape_list_result d xs) (MkEscapeResult out Stopped))
    : IsTrue (end_stopped (escape_end d EscapeText xs)) =
  J
    (λr _. IsTrue (end_stopped (result_end r)))
    Proved
    (sym EscapeResult (escape_list_result d xs) (MkEscapeResult out Stopped) stopped)

theorem list_stop
      (d : EscapeDialect)
      (xs : List UInt8)
      (more : List UInt8)
      (out : Bytes)
      (stopped : Equal EscapeResult (escape_list_result d xs) (MkEscapeResult out Stopped))
    : Equal EscapeResult
        (escape_list_result d (list_append UInt8 xs more))
        (MkEscapeResult out Stopped) =
  let halted =
    stopped_of d xs out stopped
  in
    trans
      EscapeResult
      (escape_list_result d (list_append UInt8 xs more))
      (escape_list_result d xs)
      (MkEscapeResult out Stopped)
      (result_cong
        (escape_output d EscapeText (list_append UInt8 xs more))
        (escape_output d EscapeText xs)
        (escape_end d EscapeText (list_append UInt8 xs more))
        (escape_end d EscapeText xs)
        (stop_output d EscapeText xs more halted)
        (stop_end d EscapeText xs more halted))
      stopped

pub theorem decode_stop
      (d : EscapeDialect)
      (text : Bytes)
      (more : Bytes)
      (out : Bytes)
      (stopped : Equal
        EscapeResult
        (decode_backslash_escapes d text)
        (MkEscapeResult out Stopped))
    : Equal EscapeResult
        (decode_backslash_escapes d (bytes_concat text more))
        (MkEscapeResult out Stopped) =
  trans
    EscapeResult
    (decode_backslash_escapes d (bytes_concat text more))
    (escape_list_result d (list_append UInt8 (bytes_to_list text) (bytes_to_list more)))
    (MkEscapeResult out Stopped)
    (decode_view
      d
      (bytes_concat text more)
      (list_append UInt8 (bytes_to_list text) (bytes_to_list more))
      (bytes_concat_list_view text more))
    (list_stop
      d
      (bytes_to_list text)
      (bytes_to_list more)
      out
      (trans
        EscapeResult
        (escape_list_result d (bytes_to_list text))
        (decode_backslash_escapes d text)
        (MkEscapeResult out Stopped)
        (sym
          EscapeResult
          (decode_backslash_escapes d text)
          (escape_list_result d (bytes_to_list text))
          (decode_agrees d text))
        stopped))

pub theorem decode_stop_reached
      (d : EscapeDialect) (text : Bytes) (free : IsTrue (backslash_free text))
    : Equal EscapeResult
        (decode_backslash_escapes d (bytes_concat text stop_escape))
        (MkEscapeResult text Stopped) =
  trans
    EscapeResult
    (decode_backslash_escapes d (bytes_concat text stop_escape))
    (escape_list_result d (list_append UInt8 (bytes_to_list text) stop_list))
    (MkEscapeResult text Stopped)
    (decode_view
      d
      (bytes_concat text stop_escape)
      (list_append UInt8 (bytes_to_list text) stop_list)
      (trans
        (List UInt8)
        (bytes_to_list (bytes_concat text stop_escape))
        (list_append UInt8 (bytes_to_list text) (bytes_to_list stop_escape))
        (list_append UInt8 (bytes_to_list text) stop_list)
        (bytes_concat_list_view text stop_escape)
        (cong
          (List UInt8)
          (List UInt8)
          (bytes_to_list stop_escape)
          stop_list
          (list_append UInt8 (bytes_to_list text))
          (list_bytes_roundtrip stop_list))))
    (trans
      EscapeResult
      (escape_list_result d (list_append UInt8 (bytes_to_list text) stop_list))
      (MkEscapeResult (list_to_bytes (bytes_to_list text)) Stopped)
      (MkEscapeResult text Stopped)
      (result_cong
        (escape_output d EscapeText (list_append UInt8 (bytes_to_list text) stop_list))
        (bytes_to_list text)
        (escape_end d EscapeText (list_append UInt8 (bytes_to_list text) stop_list))
        Stopped
        (reach_output d (bytes_to_list text) free)
        (reach_end d (bytes_to_list text) free))
      (cong
        Bytes
        EscapeResult
        (list_to_bytes (bytes_to_list text))
        text
        (λb. MkEscapeResult b Stopped)
        (bytes_list_roundtrip text)))

pub const stop_escape : Bytes = list_to_bytes stop_list

const stop_list : List UInt8 = Cons UInt8 slash_byte (one (99 : UInt8))

theorem reach_output_case
      (d : EscapeDialect) (b : UInt8) (rest : List UInt8) (slash : Bool)
    : IsTrue (bool_not slash)
      → Equal (List UInt8) (escape_output d EscapeText (list_append UInt8 rest stop_list)) rest
      → Equal
        (List UInt8)
        (follow_output d (list_append UInt8 rest stop_list) (text_step b slash))
        (Cons UInt8 b rest) =
  match slash {
    True ↦ λno. λih. absurd no;
    False ↦
      λno.
        λih.
          cong
            (List UInt8)
            (List UInt8)
            (escape_output d EscapeText (list_append UInt8 rest stop_list))
            rest
            (Cons UInt8 b)
            ih
  }

theorem reach_output
      (d : EscapeDialect) (xs : List UInt8)
    : IsTrue (escape_free xs)
      → Equal (List UInt8) (escape_output d EscapeText (list_append UInt8 xs stop_list)) xs =
  match xs {
    Nil ↦ λfree. Proved;
    Cons b rest ↦
      λfree.
        reach_output_case
          d
          b
          rest
          (is_slash b)
          ((proof left for bool_and) (bool_not (is_slash b)) (escape_free rest) free)
          (reach_output
            d
            rest
            ((proof right for bool_and) (bool_not (is_slash b)) (escape_free rest) free))
  }

theorem reach_end_case
      (d : EscapeDialect) (b : UInt8) (rest : List UInt8) (slash : Bool)
    : IsTrue (bool_not slash)
      → Equal EscapeEnd (escape_end d EscapeText (list_append UInt8 rest stop_list)) Stopped
      → Equal EscapeEnd
        (follow_end d (list_append UInt8 rest stop_list) (text_step b slash))
        Stopped =
  match slash {
    True ↦ λno. λih. absurd no;
    False ↦ λno. λih. ih
  }

theorem reach_end
      (d : EscapeDialect) (xs : List UInt8)
    : IsTrue (escape_free xs)
      → Equal EscapeEnd (escape_end d EscapeText (list_append UInt8 xs stop_list)) Stopped =
  match xs {
    Nil ↦ λfree. Proved;
    Cons b rest ↦
      λfree.
        reach_end_case
          d
          b
          rest
          (is_slash b)
          ((proof left for bool_and) (bool_not (is_slash b)) (escape_free rest) free)
          (reach_end
            d
            rest
            ((proof right for bool_and) (bool_not (is_slash b)) (escape_free rest) free))
  }

pub data OctalDigit = Octal0 | Octal1 | Octal2 | Octal3 | Octal4 | Octal5 | Octal6 | Octal7

export Octal0, Octal1, Octal2, Octal3, Octal4, Octal5, Octal6, Octal7

pub fn octal_digit_value (k : OctalDigit) : Int =
  match k {
    Octal0 ↦ (0 : Int);
    Octal1 ↦ (1 : Int);
    Octal2 ↦ (2 : Int);
    Octal3 ↦ (3 : Int);
    Octal4 ↦ (4 : Int);
    Octal5 ↦ (5 : Int);
    Octal6 ↦ (6 : Int);
    Octal7 ↦ (7 : Int)
  }

fn octal_glyph (k : OctalDigit) : UInt8 =
  match k {
    Octal0 ↦ (48 : UInt8);
    Octal1 ↦ (49 : UInt8);
    Octal2 ↦ (50 : UInt8);
    Octal3 ↦ (51 : UInt8);
    Octal4 ↦ (52 : UInt8);
    Octal5 ↦ (53 : UInt8);
    Octal6 ↦ (54 : UInt8);
    Octal7 ↦ (55 : UInt8)
  }

pub fn octal_value (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : Int =
  octal_push
    (octal_push (octal_digit_value high) (octal_digit_value middle))
    (octal_digit_value low)

pub fn octal_escape (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : Bytes =
  list_to_bytes (octal_list_escape high middle low)

pub fn octal_byte (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : UInt8 =
  escape_octal_byte (octal_value high middle low)

fn octal_list_escape (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : List UInt8 =
  Cons UInt8 slash_byte
  (Cons UInt8 (octal_glyph high)
  (Cons UInt8 (octal_glyph middle)
  (Cons UInt8 (octal_glyph low)
  (Nil UInt8))))

fn byte_result (b : UInt8) : EscapeResult = MkEscapeResult (list_to_bytes (one b)) Exhausted

fn state_result (d : EscapeDialect) (state : EscapeState) (xs : List UInt8) : EscapeResult =
  MkEscapeResult (list_to_bytes (escape_output d state xs)) (escape_end d state xs)

theorem last_digit
      (d : EscapeDialect) (value : Int) (more : Nat) (low : OctalDigit)
    : Equal EscapeResult
        (state_result d (EscapeOctal more value) (one (octal_glyph low)))
        (byte_result (escape_octal_byte (octal_push value (octal_digit_value low)))) =
  match more {
    Zero ↦
      match low {
        Octal0 ↦ Refl;
        Octal1 ↦ Refl;
        Octal2 ↦ Refl;
        Octal3 ↦ Refl;
        Octal4 ↦ Refl;
        Octal5 ↦ Refl;
        Octal6 ↦ Refl;
        Octal7 ↦ Refl
      };
    Suc less ↦
      match low {
        Octal0 ↦ Refl;
        Octal1 ↦ Refl;
        Octal2 ↦ Refl;
        Octal3 ↦ Refl;
        Octal4 ↦ Refl;
        Octal5 ↦ Refl;
        Octal6 ↦ Refl;
        Octal7 ↦ Refl
      }
  }

theorem last_two
      (d : EscapeDialect) (value : Int) (more : Nat) (middle : OctalDigit) (low : OctalDigit)
    : Equal EscapeResult
        (state_result
          d
          (EscapeOctal (Suc more) value)
          (Cons UInt8 (octal_glyph middle) (one (octal_glyph low))))
        (byte_result
          (escape_octal_byte
            (octal_push
              (octal_push value (octal_digit_value middle))
              (octal_digit_value low)))) =
  match middle {
    Octal0 ↦ last_digit d (octal_push value (0 : Int)) more low;
    Octal1 ↦ last_digit d (octal_push value (1 : Int)) more low;
    Octal2 ↦ last_digit d (octal_push value (2 : Int)) more low;
    Octal3 ↦ last_digit d (octal_push value (3 : Int)) more low;
    Octal4 ↦ last_digit d (octal_push value (4 : Int)) more low;
    Octal5 ↦ last_digit d (octal_push value (5 : Int)) more low;
    Octal6 ↦ last_digit d (octal_push value (6 : Int)) more low;
    Octal7 ↦ last_digit d (octal_push value (7 : Int)) more low
  }

theorem octal_list
      (d : EscapeDialect) (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit)
    : Equal EscapeResult
        (state_result d EscapeText (octal_list_escape high middle low))
        (byte_result (escape_octal_byte (octal_value high middle low))) =
  match high {
    Octal0 ↦
      match d {
        EchoEscapes ↦ last_two EchoEscapes (0 : Int) (Suc Zero) middle low;
        PrintfFormatEscapes ↦ last_two PrintfFormatEscapes (0 : Int) Zero middle low;
        PrintfArgumentEscapes ↦ last_two PrintfArgumentEscapes (0 : Int) (Suc Zero) middle low
      };
    Octal1 ↦ last_two d (1 : Int) Zero middle low;
    Octal2 ↦ last_two d (2 : Int) Zero middle low;
    Octal3 ↦ last_two d (3 : Int) Zero middle low;
    Octal4 ↦ last_two d (4 : Int) Zero middle low;
    Octal5 ↦ last_two d (5 : Int) Zero middle low;
    Octal6 ↦ last_two d (6 : Int) Zero middle low;
    Octal7 ↦ last_two d (7 : Int) Zero middle low
  }

pub theorem decode_octal
      (d : EscapeDialect) (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit)
    : Equal EscapeResult
        (decode_backslash_escapes d (octal_escape high middle low))
        (MkEscapeResult
          (list_to_bytes (Cons UInt8 (octal_byte high middle low) (Nil UInt8)))
          Exhausted) =
  trans
    EscapeResult
    (decode_backslash_escapes d (octal_escape high middle low))
    (escape_list_result d (octal_list_escape high middle low))
    (byte_result (escape_octal_byte (octal_value high middle low)))
    (decode_list_view d (octal_list_escape high middle low))
    (octal_list d high middle low)

fn every_octal (p : OctalDigit → Bool) : Bool =
  bool_and
    (p Octal0)
    (bool_and
      (p Octal1)
      (bool_and
        (p Octal2)
        (bool_and
          (p Octal3)
          (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))

theorem every_octal_at
      (p : OctalDigit → Bool) (all : IsTrue (every_octal p)) (k : OctalDigit)
    : IsTrue (p k) =
  match k {
    Octal0 ↦
      (proof left for bool_and)
        (p Octal0)
        (bool_and
          (p Octal1)
          (bool_and
            (p Octal2)
            (bool_and
              (p Octal3)
              (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
        all;
    Octal1 ↦
      (proof left for bool_and)
        (p Octal1)
        (bool_and
          (p Octal2)
          (bool_and
            (p Octal3)
            (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))))
        ((proof right for bool_and)
          (p Octal0)
          (bool_and
            (p Octal1)
            (bool_and
              (p Octal2)
              (bool_and
                (p Octal3)
                (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
          all);
    Octal2 ↦
      (proof left for bool_and)
        (p Octal2)
        (bool_and
          (p Octal3)
          (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))
        ((proof right for bool_and)
          (p Octal1)
          (bool_and
            (p Octal2)
            (bool_and
              (p Octal3)
              (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))))
          ((proof right for bool_and)
            (p Octal0)
            (bool_and
              (p Octal1)
              (bool_and
                (p Octal2)
                (bool_and
                  (p Octal3)
                  (bool_and
                    (p Octal4)
                    (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
            all));
    Octal3 ↦
      (proof left for bool_and)
        (p Octal3)
        (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))
        ((proof right for bool_and)
          (p Octal2)
          (bool_and
            (p Octal3)
            (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))
          ((proof right for bool_and)
            (p Octal1)
            (bool_and
              (p Octal2)
              (bool_and
                (p Octal3)
                (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))))
            ((proof right for bool_and)
              (p Octal0)
              (bool_and
                (p Octal1)
                (bool_and
                  (p Octal2)
                  (bool_and
                    (p Octal3)
                    (bool_and
                      (p Octal4)
                      (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
              all)));
    Octal4 ↦
      (proof left for bool_and)
        (p Octal4)
        (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))
        ((proof right for bool_and)
          (p Octal3)
          (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))
          ((proof right for bool_and)
            (p Octal2)
            (bool_and
              (p Octal3)
              (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))
            ((proof right for bool_and)
              (p Octal1)
              (bool_and
                (p Octal2)
                (bool_and
                  (p Octal3)
                  (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))))
              ((proof right for bool_and)
                (p Octal0)
                (bool_and
                  (p Octal1)
                  (bool_and
                    (p Octal2)
                    (bool_and
                      (p Octal3)
                      (bool_and
                        (p Octal4)
                        (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
                all))));
    Octal5 ↦
      (proof left for bool_and)
        (p Octal5)
        (bool_and (p Octal6) (p Octal7))
        ((proof right for bool_and)
          (p Octal4)
          (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))
          ((proof right for bool_and)
            (p Octal3)
            (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))
            ((proof right for bool_and)
              (p Octal2)
              (bool_and
                (p Octal3)
                (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))
              ((proof right for bool_and)
                (p Octal1)
                (bool_and
                  (p Octal2)
                  (bool_and
                    (p Octal3)
                    (bool_and
                      (p Octal4)
                      (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))))
                ((proof right for bool_and)
                  (p Octal0)
                  (bool_and
                    (p Octal1)
                    (bool_and
                      (p Octal2)
                      (bool_and
                        (p Octal3)
                        (bool_and
                          (p Octal4)
                          (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
                  all)))));
    Octal6 ↦
      (proof left for bool_and)
        (p Octal6)
        (p Octal7)
        ((proof right for bool_and)
          (p Octal5)
          (bool_and (p Octal6) (p Octal7))
          ((proof right for bool_and)
            (p Octal4)
            (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))
            ((proof right for bool_and)
              (p Octal3)
              (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))
              ((proof right for bool_and)
                (p Octal2)
                (bool_and
                  (p Octal3)
                  (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))
                ((proof right for bool_and)
                  (p Octal1)
                  (bool_and
                    (p Octal2)
                    (bool_and
                      (p Octal3)
                      (bool_and
                        (p Octal4)
                        (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))))
                  ((proof right for bool_and)
                    (p Octal0)
                    (bool_and
                      (p Octal1)
                      (bool_and
                        (p Octal2)
                        (bool_and
                          (p Octal3)
                          (bool_and
                            (p Octal4)
                            (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
                    all))))));
    Octal7 ↦
      ((proof right for bool_and)
        (p Octal6)
        (p Octal7)
        ((proof right for bool_and)
          (p Octal5)
          (bool_and (p Octal6) (p Octal7))
          ((proof right for bool_and)
            (p Octal4)
            (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))
            ((proof right for bool_and)
              (p Octal3)
              (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))
              ((proof right for bool_and)
                (p Octal2)
                (bool_and
                  (p Octal3)
                  (bool_and (p Octal4) (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))
                ((proof right for bool_and)
                  (p Octal1)
                  (bool_and
                    (p Octal2)
                    (bool_and
                      (p Octal3)
                      (bool_and
                        (p Octal4)
                        (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7))))))
                  ((proof right for bool_and)
                    (p Octal0)
                    (bool_and
                      (p Octal1)
                      (bool_and
                        (p Octal2)
                        (bool_and
                          (p Octal3)
                          (bool_and
                            (p Octal4)
                            (bool_and (p Octal5) (bool_and (p Octal6) (p Octal7)))))))
                    all)))))))
  }

fn wraps_to_itself (n : Int) : Bool =
  bool_or (bool_not (leq_int n byte_limit)) (eq_int (mod_int n byte_base) n)

pub fn octal_is_byte (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : Bool =
  leq_int (octal_value high middle low) byte_limit

const byte_limit : Int = (255 : Int)

const byte_base : Int = (256 : Int)

theorem octal_wrap_checked
      (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit)
    : IsTrue (wraps_to_itself (octal_value high middle low)) =
  every_octal_at
    (λl. wraps_to_itself (octal_value high middle l))
    (every_octal_at
      (λm. every_octal (λl. wraps_to_itself (octal_value high m l)))
      (every_octal_at
        (λh. every_octal (λm. every_octal (λl. wraps_to_itself (octal_value h m l))))
        Proved
        high)
      middle)
    low

theorem or_resolve
      (a : Bool) (b : Bool)
    : IsTrue (bool_or (bool_not a) b) → IsTrue a → IsTrue b =
  match a {
    True ↦ λo. λt. o;
    False ↦ λo. λt. absurd t
  }

theorem octal_fits
      (high : OctalDigit)
      (middle : OctalDigit)
      (low : OctalDigit)
      (fits : IsTrue (octal_is_byte high middle low))
    : Equal Int
        (mod_int (octal_value high middle low) byte_base)
        (octal_value high middle low) =
  int_eq_sound
    (mod_int (octal_value high middle low) byte_base)
    (octal_value high middle low)
    (or_resolve
      (octal_is_byte high middle low)
      (eq_int (mod_int (octal_value high middle low) byte_base) (octal_value high middle low))
      (octal_wrap_checked high middle low)
      fits)

pub theorem decode_octal_roundtrip
      (d : EscapeDialect)
      (b : UInt8)
      (high : OctalDigit)
      (middle : OctalDigit)
      (low : OctalDigit)
      (written : Equal Int (uint8_to_int b) (octal_value high middle low))
      (fits : IsTrue (octal_is_byte high middle low))
    : Equal EscapeResult
        (decode_backslash_escapes d (octal_escape high middle low))
        (MkEscapeResult (list_to_bytes (Cons UInt8 b (Nil UInt8))) Exhausted) =
  trans
    EscapeResult
    (decode_backslash_escapes d (octal_escape high middle low))
    (byte_result (escape_octal_byte (octal_value high middle low)))
    (byte_result b)
    (decode_octal d high middle low)
    (cong
      UInt8
      EscapeResult
      (escape_octal_byte (octal_value high middle low))
      b
      byte_result
      (trans
        UInt8
        (int_to_uint8_raw (mod_int (octal_value high middle low) byte_base))
        (int_to_uint8_raw (uint8_to_int b))
        b
        (cong
          Int
          UInt8
          (mod_int (octal_value high middle low) byte_base)
          (uint8_to_int b)
          int_to_uint8_raw
          (trans
            Int
            (mod_int (octal_value high middle low) byte_base)
            (octal_value high middle low)
            (uint8_to_int b)
            (octal_fits high middle low fits)
            (sym Int (uint8_to_int b) (octal_value high middle low) written)))
        (uint8_int_retract b)))
```

## Design notes

The dialect is closed, so callers cannot construct unsupported mixtures
of escape rules. Input and output are `Bytes`: ordinary bytes, numeric
byte escapes, and embedded zero values need not be UTF-8. Universal
escapes emit the scalar's UTF-8 octets directly, without `String`'s NFC
normalization. The two `printf` dialects agree on these escapes, including
lower-case surrogate payloads and upper-case text for values too large
to be scalars. As specified in §96, the non-ASCII scalar output follows
GNU in a UTF-8 locale, not its C-locale fallback.

`Data.Text.OperandQuote` writes quoting for diagnostics; it is not a
reader and its private octal writer has a different domain. `tr` has its
own syntax. The package also leaves percent conversions, argument
selection, diagnostics and exit status to the client.

## References

- [Backslash escapes, §96](../../../../spec/50-stdlib/96-backslash-escape.md)
  — Ken contract, public signatures and five laws.
- [GNU Coreutils manual](https://www.gnu.org/software/coreutils/manual/)
  — tool-level user documentation; compatibility rows come from observing
  the GNU 9.7 binaries, not from their source.
- [RFC 3629](https://www.rfc-editor.org/rfc/rfc3629), F. Yergeau
  — scalar-to-octet UTF-8 encoding and its range.
- [Conformance seed][seed] — exact result bytes, endings and error payloads.

## Trust & derivation

The decoder uses ordinary list recursion, matching, and existing integer
and byte primitives. No law adds a trusted declaration. The proofs rely
on existing `int_eq_sound`, `uint8_int_retract`, `bytes_list_roundtrip`,
`list_bytes_roundtrip`, and `bytes_concat_list_view`. Unicode byte values
and exact error payloads are observable conformance rows, not consequences
of the five laws. Native clients also need lowering for the integer
quotient and remainder used here; this package does not add lowering.

[seed]: ../../../../conformance/stdlib/text/seed-backslash-escape.md
