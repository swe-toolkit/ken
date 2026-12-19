# `OperandQuote` — C-locale diagnostic operands

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A directory operand in a `mkdir` diagnostic can contain arbitrary bytes.
Quote the operand without decoding it or letting it insert a control byte
into the diagnostic. This is not shell quoting or `cat -v` rendering.

## Definition

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, Ord, Ord_instance_Int)

import Core.Logic.Transport (cong, sym)

import Data.Collections.Derived (list_append)

pub fn quote_operand_bytes (b : Bytes) : Bytes =
  list_to_bytes (quote_operand_list (bytes_to_list b))

pub fn quote_operand_list (xs : List UInt8) : List UInt8 =
  Cons UInt8 tick_byte (list_append UInt8 (quote_operand_body xs) operand_tick)

pub fn quote_operand_body (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons x rest ↦ list_append UInt8 (quote_operand_byte x) (quote_operand_body rest)
  }

pub fn quote_operand_byte (b : UInt8) : List UInt8 =
  byte_form
    b
    (operand_printable b)
    (operand_code b tick_code)
    (operand_code b backslash_code)
    (operand_named b)

fn byte_form
      (b : UInt8) (fits : Bool) (tick : Bool) (slash : Bool) (named : Bool)
    : List UInt8 =
  match fits {
    True ↦ printable_form b tick slash;
    False ↦ unprintable_form b named
  }

fn printable_form (b : UInt8) (tick : Bool) (slash : Bool) : List UInt8 =
  match tick {
    True ↦ escape tick_byte;
    False ↦
      match slash {
        True ↦ escape backslash_byte;
        False ↦ singleton b
      }
  }

fn unprintable_form (b : UInt8) (named : Bool) : List UInt8 =
  match named {
    True ↦ escape (operand_letter b);
    False ↦ octal_form b
  }

fn octal_form (b : UInt8) : List UInt8 =
  let n =
    uint8_to_int b
  in
    Cons UInt8 backslash_byte
    (Cons UInt8 (operand_digit (div_int n octal_square))
    (Cons UInt8 (operand_digit (mod_int (div_int n octal_base) octal_base))
    (singleton (operand_digit (mod_int n octal_base)))))

fn operand_letter (b : UInt8) : UInt8 =
  letter_table
    (operand_code b (7 : Int))
    (operand_code b (8 : Int))
    (operand_code b (9 : Int))
    (operand_code b (10 : Int))
    (operand_code b (11 : Int))
    (operand_code b (12 : Int))

fn letter_table
      (c0 : Bool) (c1 : Bool) (c2 : Bool) (c3 : Bool) (c4 : Bool) (c5 : Bool)
    : UInt8 =
  match c0 {
    True ↦ (97 : UInt8);
    False ↦
      match c1 {
        True ↦ (98 : UInt8);
        False ↦
          match c2 {
            True ↦ (116 : UInt8);
            False ↦
              match c3 {
                True ↦ (110 : UInt8);
                False ↦
                  match c4 {
                    True ↦ (118 : UInt8);
                    False ↦
                      match c5 {
                        True ↦ (102 : UInt8);
                        False ↦ (114 : UInt8)
                      }
                  }
              }
          }
      }
  }

fn operand_digit (n : Int) : UInt8 =
  digit_table
    (eq_int n (0 : Int))
    (eq_int n (1 : Int))
    (eq_int n (2 : Int))
    (eq_int n (3 : Int))
    (eq_int n (4 : Int))
    (eq_int n (5 : Int))
    (eq_int n (6 : Int))

fn digit_table
      (c0 : Bool) (c1 : Bool) (c2 : Bool) (c3 : Bool) (c4 : Bool) (c5 : Bool) (c6 : Bool)
    : UInt8 =
  match c0 {
    True ↦ (48 : UInt8);
    False ↦
      match c1 {
        True ↦ (49 : UInt8);
        False ↦
          match c2 {
            True ↦ (50 : UInt8);
            False ↦
              match c3 {
                True ↦ (51 : UInt8);
                False ↦
                  match c4 {
                    True ↦ (52 : UInt8);
                    False ↦
                      match c5 {
                        True ↦ (53 : UInt8);
                        False ↦
                          match c6 {
                            True ↦ (54 : UInt8);
                            False ↦ (55 : UInt8)
                          }
                      }
                  }
              }
          }
      }
  }

fn escape (b : UInt8) : List UInt8 = Cons UInt8 backslash_byte (singleton b)

fn singleton (b : UInt8) : List UInt8 = Cons UInt8 b (Nil UInt8)

const operand_tick : List UInt8 = singleton tick_byte

fn operand_printable (b : UInt8) : Bool =
  in_interval printable_low printable_high (uint8_to_int b)

fn operand_named (b : UInt8) : Bool = in_interval named_low named_high (uint8_to_int b)

fn in_interval (lo : Int) (hi : Int) (n : Int) : Bool = bool_and (leq_int lo n) (leq_int n hi)

fn operand_code (b : UInt8) (n : Int) : Bool = eq_int (uint8_to_int b) n

const tick_byte : UInt8 = (39 : UInt8)

const backslash_byte : UInt8 = (92 : UInt8)

const tick_code : Int = (39 : Int)

const backslash_code : Int = (92 : Int)

const printable_low : Int = (32 : Int)

const printable_high : Int = (126 : Int)

const named_low : Int = (7 : Int)

const named_high : Int = (13 : Int)

const octal_base : Int = (8 : Int)

const octal_square : Int = (64 : Int)
```

## Using it

Pass the operand to `quote_operand_bytes` when assembling a diagnostic.
The result includes both apostrophes, even for the empty operand. The
client supplies the program name, message, punctuation, and error text.
Use `quote_operand_list` if the operand is already a list of bytes.

## Laws & proofs

The equations characterize the wrapper, the independent per-byte forms,
and the `Bytes` adapter. The printable proof uses the literal leaves of
both escape tables and list induction.

```ken
fn operand_all_printable (xs : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons x rest ↦ bool_and (operand_printable x) (operand_all_printable rest)
  }

pub theorem quote_operand_wrapped
      (xs : List UInt8)
    : Equal
        (List UInt8)
        (quote_operand_list xs)
        (Cons UInt8 tick_byte (list_append UInt8 (quote_operand_body xs) operand_tick)) =
  Refl

pub theorem quote_operand_body_nil
    : Equal (List UInt8) (quote_operand_body (Nil UInt8)) (Nil UInt8) =
  Proved

pub theorem quote_operand_body_cons
      (x : UInt8) (rest : List UInt8)
    : Equal
        (List UInt8)
        (quote_operand_body (Cons UInt8 x rest))
        (list_append UInt8 (quote_operand_byte x) (quote_operand_body rest)) =
  Refl

theorem false_from_refutation (b : Bool) : (IsTrue b → Bottom) → IsTrue (bool_not b) =
  match b {
    True ↦ λno. absurd (no Proved);
    False ↦ λno. Proved
  }

theorem code_suffices
      (b : UInt8)
      (n : Int)
      (pred : Int → Bool)
      (hit : IsTrue (operand_code b n))
      (good : IsTrue (pred n))
    : IsTrue (pred (uint8_to_int b)) =
  J
    (λv _. IsTrue (pred v))
    good
    (sym Int (uint8_to_int b) n (int_eq_sound (uint8_to_int b) n hit))

theorem named_excludes_printable
      (b : UInt8) (named : IsTrue (operand_named b))
    : IsTrue (bool_not (operand_printable b)) =
  let code =
    uint8_to_int b
  in
    false_from_refutation
      (operand_printable b)
      (λfits.
        absurd
          ((Ord_instance_Int).trans
            printable_low
            code
            named_high
            ((proof left for bool_and)
              (leq_int printable_low code)
              (leq_int code printable_high)
              fits)
            ((proof right for bool_and)
              (leq_int named_low code)
              (leq_int code named_high)
              named)))

theorem plain_case
      (b : UInt8) (fits : Bool) (tick : Bool) (slash : Bool) (named : Bool)
    : IsTrue fits
      → IsTrue (bool_not tick)
      → IsTrue (bool_not slash)
      → Equal (List UInt8) (byte_form b fits tick slash named) (singleton b) =
  match fits {
    False ↦ λyes. λnt. λns. absurd yes;
    True ↦
      match tick {
        True ↦ λyes. λnt. λns. absurd nt;
        False ↦
          match slash {
            True ↦ λyes. λnt. λns. absurd ns;
            False ↦ λyes. λnt. λns. Refl
          }
      }
  }

theorem tick_case
      (b : UInt8) (fits : Bool) (tick : Bool) (slash : Bool) (named : Bool)
    : IsTrue fits
      → IsTrue tick
      → Equal (List UInt8) (byte_form b fits tick slash named) (escape tick_byte) =
  match fits {
    False ↦ λyes. λhit. absurd yes;
    True ↦
      match tick {
        False ↦ λyes. λhit. absurd hit;
        True ↦ λyes. λhit. Refl
      }
  }

theorem backslash_case
      (b : UInt8) (fits : Bool) (tick : Bool) (slash : Bool) (named : Bool)
    : IsTrue fits
      → IsTrue (bool_not tick)
      → IsTrue slash
      → Equal (List UInt8) (byte_form b fits tick slash named) (escape backslash_byte) =
  match fits {
    False ↦ λyes. λnt. λhit. absurd yes;
    True ↦
      match tick {
        True ↦ λyes. λnt. λhit. absurd nt;
        False ↦
          match slash {
            False ↦ λyes. λnt. λhit. absurd hit;
            True ↦ λyes. λnt. λhit. Refl
          }
      }
  }

theorem named_case
      (b : UInt8) (fits : Bool) (tick : Bool) (slash : Bool) (named : Bool)
    : IsTrue (bool_not fits)
      → IsTrue named
      → Equal (List UInt8) (byte_form b fits tick slash named) (escape (operand_letter b)) =
  match fits {
    True ↦ λno. λhit. absurd no;
    False ↦
      match named {
        False ↦ λno. λhit. absurd hit;
        True ↦ λno. λhit. Refl
      }
  }

theorem octal_case
      (b : UInt8) (fits : Bool) (tick : Bool) (slash : Bool) (named : Bool)
    : IsTrue (bool_not fits)
      → IsTrue (bool_not named)
      → Equal (List UInt8) (byte_form b fits tick slash named) (octal_form b) =
  match fits {
    True ↦ λno. λnn. absurd no;
    False ↦
      match named {
        True ↦ λno. λnn. absurd nn;
        False ↦ λno. λnn. Refl
      }
  }

pub theorem quote_operand_plain
      (b : UInt8)
      (fits : IsTrue (operand_printable b))
      (not_tick : IsTrue (bool_not (operand_code b tick_code)))
      (not_slash : IsTrue (bool_not (operand_code b backslash_code)))
    : Equal (List UInt8) (quote_operand_byte b) (Cons UInt8 b (Nil UInt8)) =
  plain_case
    b
    (operand_printable b)
    (operand_code b tick_code)
    (operand_code b backslash_code)
    (operand_named b)
    fits
    not_tick
    not_slash

pub theorem quote_operand_tick
      (b : UInt8) (tick : IsTrue (operand_code b tick_code))
    : Equal
        (List UInt8)
        (quote_operand_byte b)
        (Cons UInt8 backslash_byte (Cons UInt8 tick_byte (Nil UInt8))) =
  tick_case
    b
    (operand_printable b)
    (operand_code b tick_code)
    (operand_code b backslash_code)
    (operand_named b)
    (code_suffices b tick_code (in_interval printable_low printable_high) tick Proved)
    tick

pub theorem quote_operand_backslash
      (b : UInt8) (slash : IsTrue (operand_code b backslash_code))
    : Equal
        (List UInt8)
        (quote_operand_byte b)
        (Cons UInt8 backslash_byte (Cons UInt8 backslash_byte (Nil UInt8))) =
  backslash_case
    b
    (operand_printable b)
    (operand_code b tick_code)
    (operand_code b backslash_code)
    (operand_named b)
    (code_suffices b backslash_code (in_interval printable_low printable_high) slash Proved)
    (code_suffices b backslash_code (λn. bool_not (eq_int n tick_code)) slash Proved)
    slash

pub theorem quote_operand_named
      (b : UInt8) (named : IsTrue (operand_named b))
    : Equal
        (List UInt8)
        (quote_operand_byte b)
        (Cons UInt8 backslash_byte (Cons UInt8 (operand_letter b) (Nil UInt8))) =
  named_case
    b
    (operand_printable b)
    (operand_code b tick_code)
    (operand_code b backslash_code)
    (operand_named b)
    (named_excludes_printable b named)
    named

pub theorem quote_operand_octal
      (b : UInt8)
      (unprintable : IsTrue (bool_not (operand_printable b)))
      (unnamed : IsTrue (bool_not (operand_named b)))
    : Equal
        (List UInt8)
        (quote_operand_byte b)
        (Cons UInt8 backslash_byte
        (Cons UInt8 (operand_digit (div_int (uint8_to_int b) octal_square))
        (Cons UInt8 (operand_digit (mod_int (div_int (uint8_to_int b) octal_base) octal_base))
        (Cons UInt8 (operand_digit (mod_int (uint8_to_int b) octal_base))
        (Nil UInt8))))) =
  octal_case
    b
    (operand_printable b)
    (operand_code b tick_code)
    (operand_code b backslash_code)
    (operand_named b)
    unprintable
    unnamed

theorem digit_table_printable
      (c0 : Bool) (c1 : Bool) (c2 : Bool) (c3 : Bool) (c4 : Bool) (c5 : Bool) (c6 : Bool)
    : IsTrue (operand_printable (digit_table c0 c1 c2 c3 c4 c5 c6)) =
  match c0 {
    True ↦ Proved;
    False ↦
      match c1 {
        True ↦ Proved;
        False ↦
          match c2 {
            True ↦ Proved;
            False ↦
              match c3 {
                True ↦ Proved;
                False ↦
                  match c4 {
                    True ↦ Proved;
                    False ↦
                      match c5 {
                        True ↦ Proved;
                        False ↦
                          match c6 {
                            True ↦ Proved;
                            False ↦ Proved
                          }
                      }
                  }
              }
          }
      }
  }

theorem operand_digit_printable (n : Int) : IsTrue (operand_printable (operand_digit n)) =
  digit_table_printable
    (eq_int n (0 : Int))
    (eq_int n (1 : Int))
    (eq_int n (2 : Int))
    (eq_int n (3 : Int))
    (eq_int n (4 : Int))
    (eq_int n (5 : Int))
    (eq_int n (6 : Int))

theorem letter_table_printable
      (c0 : Bool) (c1 : Bool) (c2 : Bool) (c3 : Bool) (c4 : Bool) (c5 : Bool)
    : IsTrue (operand_printable (letter_table c0 c1 c2 c3 c4 c5)) =
  match c0 {
    True ↦ Proved;
    False ↦
      match c1 {
        True ↦ Proved;
        False ↦
          match c2 {
            True ↦ Proved;
            False ↦
              match c3 {
                True ↦ Proved;
                False ↦
                  match c4 {
                    True ↦ Proved;
                    False ↦
                      match c5 {
                        True ↦ Proved;
                        False ↦ Proved
                      }
                  }
              }
          }
      }
  }

theorem operand_letter_printable (b : UInt8) : IsTrue (operand_printable (operand_letter b)) =
  letter_table_printable
    (operand_code b (7 : Int))
    (operand_code b (8 : Int))
    (operand_code b (9 : Int))
    (operand_code b (10 : Int))
    (operand_code b (11 : Int))
    (operand_code b (12 : Int))

theorem cons_printable
      (b : UInt8)
      (rest : List UInt8)
      (head_ok : IsTrue (operand_printable b))
      (rest_ok : IsTrue (operand_all_printable rest))
    : IsTrue (operand_all_printable (Cons UInt8 b rest)) =
  (proof intro for bool_and) (operand_printable b) (operand_all_printable rest) head_ok rest_ok

theorem escape_printable
      (b : UInt8) (ok : IsTrue (operand_printable b))
    : IsTrue (operand_all_printable (escape b)) =
  cons_printable backslash_byte (singleton b) Proved (cons_printable b (Nil UInt8) ok Proved)

theorem octal_printable (b : UInt8) : IsTrue (operand_all_printable (octal_form b)) =
  let
    n = uint8_to_int b;
    high = div_int n octal_square;
    middle = mod_int (div_int n octal_base) octal_base;
    low = mod_int n octal_base
  in
    cons_printable
      backslash_byte
      (Cons UInt8 (operand_digit high)
      (Cons UInt8 (operand_digit middle)
      (singleton (operand_digit low))))
      Proved
      (cons_printable
        (operand_digit high)
        (Cons UInt8 (operand_digit middle) (singleton (operand_digit low)))
        (operand_digit_printable high)
        (cons_printable
          (operand_digit middle)
          (singleton (operand_digit low))
          (operand_digit_printable middle)
          (cons_printable
            (operand_digit low)
            (Nil UInt8)
            (operand_digit_printable low)
            Proved)))

theorem byte_form_printable
      (b : UInt8) (fits : Bool) (tick : Bool) (slash : Bool) (named : Bool)
    : (IsTrue fits → IsTrue (operand_printable b))
      → IsTrue (operand_all_printable (byte_form b fits tick slash named)) =
  match fits {
    True ↦
      match tick {
        True ↦ λlift. Proved;
        False ↦
          match slash {
            True ↦ λlift. Proved;
            False ↦ λlift. cons_printable b (Nil UInt8) (lift Proved) Proved
          }
      };
    False ↦
      match named {
        True ↦ λlift. escape_printable (operand_letter b) (operand_letter_printable b);
        False ↦ λlift. octal_printable b
      }
  }

theorem byte_printable (b : UInt8) : IsTrue (operand_all_printable (quote_operand_byte b)) =
  byte_form_printable
    b
    (operand_printable b)
    (operand_code b tick_code)
    (operand_code b backslash_code)
    (operand_named b)
    (λfits. fits)

theorem append_printable
      (xs : List UInt8) (ys : List UInt8)
    : IsTrue (operand_all_printable xs)
      → IsTrue (operand_all_printable ys)
      → IsTrue (operand_all_printable (list_append UInt8 xs ys)) =
  match xs {
    Nil ↦ λpx. λpy. py;
    Cons b rest ↦
      λpx.
        λpy.
          cons_printable
            b
            (list_append UInt8 rest ys)
            ((proof left for bool_and) (operand_printable b) (operand_all_printable rest) px)
            (append_printable
              rest
              ys
              ((proof right for bool_and) (operand_printable b) (operand_all_printable rest) px)
              py)
  }

theorem body_printable
      (xs : List UInt8)
    : IsTrue (operand_all_printable (quote_operand_body xs)) =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      append_printable
        (quote_operand_byte b)
        (quote_operand_body rest)
        (byte_printable b)
        (body_printable rest)
  }

pub theorem quote_operand_printable
      (xs : List UInt8)
    : IsTrue (operand_all_printable (quote_operand_list xs)) =
  cons_printable
    tick_byte
    (list_append UInt8 (quote_operand_body xs) operand_tick)
    Proved
    (append_printable (quote_operand_body xs) operand_tick (body_printable xs) Proved)

pub theorem quote_operand_bytes_list
      (b : Bytes)
    : Equal Bytes
        (quote_operand_bytes b)
        (list_to_bytes (quote_operand_list (bytes_to_list b))) =
  Refl
```

## Design notes

The octal digits are computed from the byte code, but their rendered
bytes come from a closed table. The proof that the output is printable
therefore does not assume a bound on the code of an abstract `UInt8`.
Distinct, prefix-free spellings are checked by the catalog census over
concrete bytes; injectivity is not an exported theorem. There is no decoder.

## References

- [Operand quoting](../../../../spec/50-stdlib/86-operand-quoting.md) states
  the byte grammar and the ten Completion laws.

## Trust & derivation

This entry adds no trusted identity. The branch equations use the
existing `int_eq_sound` and the transitivity field of `Ord Int` to
reason about code tests. Printability uses closed literal computation
and induction on lists.
