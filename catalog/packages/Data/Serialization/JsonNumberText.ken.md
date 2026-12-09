# `JsonNumberText` — one JSON number leaf to `Json`'s numeric carrier

Convert the spelling of a `JsonText` number leaf to `JsonNumeric`, and a
`Float` back to a well-formed, marked number spelling.

## Contents

1. [Motivation](#1-motivation)
2. [Definition](#2-definition)
3. [Using it](#3-using-it)
4. [Laws & proofs](#4-laws--proofs)
5. [Design notes](#5-design-notes)
6. [References](#6-references)
7. [Trust & derivation](#7-trust--derivation)

## 1. Motivation

`Data.Serialization.JsonText` reads body octets and keeps every number as
its exact spelling. It never converts one, so it stays free of `Float`,
`String` and trust. A caller that wants `Json`'s numbers needs one more
step: decide whether a spelling is an exact integer or a binary64 value,
and convert it. This package is that step, for one leaf at a time.

An unmarked spelling such as `9007199254740993` becomes `JsonInt` with its
exact value; going through binary64 would round it. A spelling with a
fraction or exponent, such as `2.5` or `1E+2`, becomes `JsonFloat` through
the platform's `string_to_float`. The reverse turns a finite `Float` into
a spelling that is still marked, so `2.0` comes back as `2.0` and not `2`,
and a later read selects `JsonFloat` again.

The package walks no JSON structure and converts no string leaf or key.
There is no whole-value `JsonText` to `Json` bridge and no reverse
renderer for `JsonInt`.

## 2. Definition

`text_number_to_json` first checks the whole spelling against the number
grammar with `text_well_formed`; a failed check returns `NumberMalformed`
before any conversion runs. A well-formed spelling is ASCII. The private
`number_chars` view maps each octet to its character through
`intToChar (octet_value o)`. Then `number_has_marker` picks the path:

- without a marker, `parse_int_chars` reads the exact signed integer, so
  `-0` gives `JsonInt 0`;
- with a marker, `list_char_to_string` and `string_to_float` give the
  binary64 value, and `None` (an overflow) gives `NumberNotFinite`.

`json_float_to_text` calls `float_to_string`, whose `None` (NaN or an
infinity) gives `NumberNotFinite`. The printed characters pass through the
private `ascii_octets` view, which takes each character code in `0..127`
apart into seven bits by repeated remainder and division by 2.
`ensure_fraction` then appends `.0` to a printer result with no marker, and
the result is returned only if `text_well_formed` accepts it. A view
failure in either direction gives `NumberMalformed`; the gate and the
printer contract leave it unreachable.

The public declarations lead. The private gate, paths, character views and
result tags follow, and the proof lemmas come last.

```ken
import Capability.Diagnostics.Core (Diagnostic)

import Capability.Parsing.Numeric (parse_int_chars, numeric_argument_origin)

import Core.Classes.LawfulClasses (bool_and, charToInt, intToChar)

import Core.Logic.Conjunction (And, and_intro)

import Core.Logic.Not (Not)

import Core.Logic.Transport (cong, sym, trans)

import Data.Serialization.Json (JsonNumeric, JsonInt, JsonFloat)

import Data.Serialization.JsonText
  (JsonText,
    TextNumber,
    text_well_formed,
    number_has_marker,
    ensure_fraction,
    ensure_fraction_marked)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_value)

pub data NumberError : Type where {
  NumberMalformed : NumberError;
  NumberNotFinite : NumberError
}

export NumberMalformed, NumberNotFinite

pub fn text_number_to_json (spelling : List Octet) : Result NumberError JsonNumeric =
  read_gate (text_well_formed (TextNumber spelling)) spelling

pub fn json_float_to_text (x : Float) : Result NumberError (List Octet) =
  printed (float_to_string x)

pub theorem text_number_to_json_malformed
      (s : List Octet)
    : Equal Bool (text_well_formed (TextNumber s)) False
      → Equal NumberRead (text_number_to_json s) (Err NumberError JsonNumeric NumberMalformed) =
  gate_refuses (text_well_formed (TextNumber s)) s

pub theorem text_number_to_json_marked
      (s : List Octet) (n : Int)
    : Equal Bool (number_has_marker s) True
      → Not
        (Equal NumberRead (text_number_to_json s) (Ok NumberError JsonNumeric (JsonInt n))) =
  λmarked same.
    trans
      Bool
      False
      (int_tag (text_number_to_json s))
      True
      (sym
        Bool
        (int_tag (text_number_to_json s))
        False
        (gate_not_int (text_well_formed (TextNumber s)) s marked))
      (cong
        NumberRead
        Bool
        (text_number_to_json s)
        (Ok NumberError JsonNumeric (JsonInt n))
        int_tag
        same)

pub theorem text_number_to_json_unmarked
      (s : List Octet) (x : Float)
    : Equal Bool (number_has_marker s) False
      → Not
        (Equal NumberRead (text_number_to_json s) (Ok NumberError JsonNumeric (JsonFloat x))) =
  λunmarked same.
    trans
      Bool
      False
      (float_tag (text_number_to_json s))
      True
      (sym
        Bool
        (float_tag (text_number_to_json s))
        False
        (gate_not_float (text_well_formed (TextNumber s)) s unmarked))
      (cong
        NumberRead
        Bool
        (text_number_to_json s)
        (Ok NumberError JsonNumeric (JsonFloat x))
        float_tag
        same)

pub theorem json_float_to_text_spelling
      (x : Float) (s : List Octet)
    : Equal NumberWrite (json_float_to_text x) (Ok NumberError (List Octet) s)
      → And
        (Equal Bool (text_well_formed (TextNumber s)) True)
        (Equal Bool (number_has_marker s) True) =
  printed_spelling (float_to_string x) s

const NumberRead : Type = Result NumberError JsonNumeric

const NumberWrite : Type = Result NumberError (List Octet)

const read_malformed : NumberRead = Err NumberError JsonNumeric NumberMalformed

const write_malformed : NumberWrite = Err NumberError (List Octet) NumberMalformed

-- The grammar gate runs before the character view or any conversion.
fn read_gate (well_formed : Bool) (spelling : List Octet) : NumberRead =
  match well_formed {
    False ↦ read_malformed;
    True ↦ convert (number_chars spelling) (number_has_marker spelling)
  }

fn convert (chars : Option (List Char)) (marked : Bool) : NumberRead =
  match chars {
    None ↦ read_malformed;
    Some cs ↦
      match marked {
        True ↦ float_result (string_to_float (list_char_to_string cs));
        False ↦ int_result (parse_int_chars (numeric_argument_origin Zero) cs)
      }
  }

fn float_result (parsed : Option Float) : NumberRead =
  match parsed {
    Some x ↦ Ok NumberError JsonNumeric (JsonFloat x);
    None ↦ Err NumberError JsonNumeric NumberNotFinite
  }

fn int_result (parsed : Result Diagnostic Int) : NumberRead =
  match parsed {
    Ok n ↦ Ok NumberError JsonNumeric (JsonInt n);
    Err problem ↦ read_malformed
  }

fn number_chars (spelling : List Octet) : Option (List Char) =
  match spelling {
    Nil ↦ Some (List Char) (Nil Char);
    Cons o rest ↦ cons_char (intToChar (octet_value o)) (number_chars rest)
  }

fn cons_char (c : Option Char) (rest : Option (List Char)) : Option (List Char) =
  match c {
    None ↦ None (List Char);
    Some ch ↦
      match rest {
        None ↦ None (List Char);
        Some cs ↦ Some (List Char) (Cons Char ch cs)
      }
  }

fn printed (text : Option String) : NumberWrite =
  match text {
    None ↦ Err NumberError (List Octet) NumberNotFinite;
    Some str ↦ spelled (ascii_octets (string_to_list_char str))
  }

fn spelled (octets : Option (List Octet)) : NumberWrite =
  match octets {
    None ↦ write_malformed;
    Some os ↦ checked (ensure_fraction os)
  }

fn checked (spelling : List Octet) : NumberWrite =
  accept_if (text_well_formed (TextNumber spelling)) spelling

fn accept_if (well_formed : Bool) (spelling : List Octet) : NumberWrite =
  match well_formed {
    True ↦ Ok NumberError (List Octet) spelling;
    False ↦ write_malformed
  }

fn ascii_octets (cs : List Char) : Option (List Octet) =
  match cs {
    Nil ↦ Some (List Octet) (Nil Octet);
    Cons c rest ↦ cons_octet (ascii_octet (charToInt c)) (ascii_octets rest)
  }

fn cons_octet (o : Option Octet) (rest : Option (List Octet)) : Option (List Octet) =
  match o {
    None ↦ None (List Octet);
    Some octet ↦
      match rest {
        None ↦ None (List Octet);
        Some os ↦ Some (List Octet) (Cons Octet octet os)
      }
  }

fn ascii_octet (code : Int) : Option Octet =
  match bool_and (leq_int (0 : Int) code) (leq_int code (127 : Int)) {
    True ↦ Some Octet (seven_bits code);
    False ↦ None Octet
  }

-- Bits 0 through 6, least significant first; bit 7 of an ASCII code is 0.
fn seven_bits (n0 : Int) : Octet =
  let
    n1 = half n0;
    n2 = half n1;
    n3 = half n2;
    n4 = half n3;
    n5 = half n4;
    n6 = half n5
  in
    MkOctet
      (low_bit n0)
      (low_bit n1)
      (low_bit n2)
      (low_bit n3)
      (low_bit n4)
      (low_bit n5)
      (low_bit n6)
      False

fn low_bit (n : Int) : Bool = eq_int (mod_int n (2 : Int)) (1 : Int)

fn half (n : Int) : Int = div_int n (2 : Int)

-- Result tags: the laws compare tags, never numeric payloads.
fn int_tag (r : NumberRead) : Bool =
  match r {
    Ok v ↦
      match v {
        JsonInt n ↦ True;
        JsonFloat x ↦ False
      };
    Err e ↦ False
  }

fn float_tag (r : NumberRead) : Bool =
  match r {
    Ok v ↦
      match v {
        JsonInt n ↦ False;
        JsonFloat x ↦ True
      };
    Err e ↦ False
  }

fn write_is_ok (r : NumberWrite) : Bool =
  match r {
    Ok s ↦ True;
    Err e ↦ False
  }

fn written_or (r : NumberWrite) (fallback : List Octet) : List Octet =
  match r {
    Ok s ↦ s;
    Err e ↦ fallback
  }

theorem gate_refuses
      (well_formed : Bool) (s : List Octet)
    : Equal Bool well_formed False → Equal NumberRead (read_gate well_formed s) read_malformed =
  match well_formed {
    False ↦ λrefused. Proved;
    True ↦ λrefused. absurd refused
  }

theorem float_not_int
      (parsed : Option Float)
    : Equal Bool (int_tag (float_result parsed)) False =
  match parsed {
    Some x ↦ Proved;
    None ↦ Proved
  }

theorem int_not_float
      (parsed : Result Diagnostic Int)
    : Equal Bool (float_tag (int_result parsed)) False =
  match parsed {
    Ok n ↦ Proved;
    Err problem ↦ Proved
  }

theorem convert_not_int
      (chars : Option (List Char)) (marked : Bool)
    : Equal Bool marked True → Equal Bool (int_tag (convert chars marked)) False =
  match chars {
    None ↦ λm. Proved;
    Some cs ↦
      match marked {
        True ↦ λm. float_not_int (string_to_float (list_char_to_string cs));
        False ↦ λm. absurd m
      }
  }

theorem convert_not_float
      (chars : Option (List Char)) (marked : Bool)
    : Equal Bool marked False → Equal Bool (float_tag (convert chars marked)) False =
  match chars {
    None ↦ λm. Proved;
    Some cs ↦
      match marked {
        False ↦ λm. int_not_float (parse_int_chars (numeric_argument_origin Zero) cs);
        True ↦ λm. absurd m
      }
  }

theorem gate_not_int
      (well_formed : Bool) (s : List Octet)
    : Equal Bool (number_has_marker s) True
      → Equal Bool (int_tag (read_gate well_formed s)) False =
  match well_formed {
    False ↦ λmarked. Proved;
    True ↦ λmarked. convert_not_int (number_chars s) (number_has_marker s) marked
  }

theorem gate_not_float
      (well_formed : Bool) (s : List Octet)
    : Equal Bool (number_has_marker s) False
      → Equal Bool (float_tag (read_gate well_formed s)) False =
  match well_formed {
    False ↦ λunmarked. Proved;
    True ↦ λunmarked. convert_not_float (number_chars s) (number_has_marker s) unmarked
  }

theorem accept_spelling
      (well_formed : Bool) (sp : List Octet) (s : List Octet)
    : Equal Bool (text_well_formed (TextNumber sp)) well_formed
      → Equal Bool (number_has_marker sp) True
      → Equal NumberWrite (accept_if well_formed sp) (Ok NumberError (List Octet) s)
      → And
        (Equal Bool (text_well_formed (TextNumber s)) True)
        (Equal Bool (number_has_marker s) True) =
  match well_formed {
    True ↦
      λwf marked same.
        let back =
          sym
            (List Octet)
            sp
            s
            (cong
              NumberWrite
              (List Octet)
              (Ok NumberError (List Octet) sp)
              (Ok NumberError (List Octet) s)
              (λr. written_or r sp)
              same)
        in
          and_intro
            (Equal Bool (text_well_formed (TextNumber s)) True)
            (Equal Bool (number_has_marker s) True)
            (trans
              Bool
              (text_well_formed (TextNumber s))
              (text_well_formed (TextNumber sp))
              True
              (cong (List Octet) Bool s sp (λz. text_well_formed (TextNumber z)) back)
              wf)
            (trans
              Bool
              (number_has_marker s)
              (number_has_marker sp)
              True
              (cong (List Octet) Bool s sp number_has_marker back)
              marked);
    False ↦
      λwf marked same.
        absurd
          (cong
            NumberWrite
            Bool
            write_malformed
            (Ok NumberError (List Octet) s)
            write_is_ok
            same)
  }

theorem spelled_spelling
      (octets : Option (List Octet)) (s : List Octet)
    : Equal NumberWrite (spelled octets) (Ok NumberError (List Octet) s)
      → And
        (Equal Bool (text_well_formed (TextNumber s)) True)
        (Equal Bool (number_has_marker s) True) =
  match octets {
    None ↦
      λsame.
        absurd
          (cong
            NumberWrite
            Bool
            write_malformed
            (Ok NumberError (List Octet) s)
            write_is_ok
            same);
    Some os ↦
      accept_spelling
        (text_well_formed (TextNumber (ensure_fraction os)))
        (ensure_fraction os)
        s
        Refl
        (ensure_fraction_marked os)
  }

theorem printed_spelling
      (text : Option String) (s : List Octet)
    : Equal NumberWrite (printed text) (Ok NumberError (List Octet) s)
      → And
        (Equal Bool (text_well_formed (TextNumber s)) True)
        (Equal Bool (number_has_marker s) True) =
  match text {
    None ↦
      λsame.
        absurd
          (cong
            NumberWrite
            Bool
            (Err NumberError (List Octet) NumberNotFinite)
            (Ok NumberError (List Octet) s)
            write_is_ok
            same);
    Some str ↦ spelled_spelling (ascii_octets (string_to_list_char str)) s
  }
```

## 3. Using it

Read a body with `JsonText.read`, then convert each `TextNumber` leaf the
caller cares about:

- `text_number_to_json` on the octets of `2.5` gives
  `Ok (JsonFloat 2.5)`, and on `9007199254740993` gives
  `Ok (JsonInt 9007199254740993)` exactly;
- `-0` gives `Ok (JsonInt 0)`, while `-0.0` takes the binary64 path;
- `1e400` gives `Err NumberNotFinite`, because the value overflows;
- `1.` gives `Err NumberMalformed`. The prefix reader reports the same
  octets as `TextIncomplete`, because more input could still complete them.

Wrap a successful result in `JsonNumber` to build a `Json` value. In the
other direction, `json_float_to_text` on `2.0` gives the octets of `2.0`,
negative zero gives `-0.0`, and NaN or either infinity gives
`Err NumberNotFinite`. A successful output can be stored as a
`TextNumber` leaf and rendered by `JsonText.render`.

## 4. Laws & proofs

All four laws are structural. None compares numeric payloads, and none
needs a fact about `Float` or `String`.

- `text_number_to_json_malformed`: a spelling the gate rejects gives
  `NumberMalformed`. The proof cases on the gate's Boolean.
- `text_number_to_json_marked`: a marked spelling never gives
  `JsonInt`. The proof shows the result's integer tag is `False` on every
  path the marker allows, the overflow and view failures included, and
  compares it with the tag of `Ok (JsonInt n)`.
- `text_number_to_json_unmarked`: an unmarked spelling never gives
  `JsonFloat`, by the same argument with the float tag.
- `json_float_to_text_spelling`: a successful output is a well-formed,
  marked number spelling. Well-formedness is read off the output gate;
  the marker comes from `ensure_fraction_marked` in `JsonText`. Both
  facts are carried from the gated spelling to the output by the `Ok`
  payload equality.

These laws are what let a caller choose a consumer by marker class. They
do not say that printing then parsing returns the same `Float`: no
round-trip fact is registered.

## 5. Design notes

**The tag follows the spelling, not the value.** `2.0` and `1E+2` are
integral values, but their spellings are marked, so they become
`JsonFloat`. The reverse keeps the rule by appending `.0`, so a float stays
a float through a text round trip of its spelling.

**Integers stay exact.** The unmarked path reuses `parse_int_chars` from
`Capability.Parsing.Numeric`. It has no magnitude cutoff and no binary64
step. The spelling `-0` is `JsonInt 0`; `JsonText` alone keeps `0` and
`-0` apart.

**The character views are private and ASCII only.** Both directions see
only the number alphabet. `number_chars` uses `octet_value`, the one shared
octet reader in `Protocol.Encoding.Varint`. `ascii_octets` refuses any code
outside `0..127` instead of inventing a byte.

**What is not here.** A `JsonInt` renderer needs integer destruction that
`show_int` still waits on, and a whole-value bridge needs a string-leaf
policy. Each earns its own package when an application needs it.

## 6. References

- [Ken specification, §71.3](../../../../spec/50-stdlib/71-serialization.md#3-json-number-leaf-bridge)
  — the number-leaf bridge, its operations and its laws.
- [Ken specification, §71.2](../../../../spec/50-stdlib/71-serialization.md#2-json-text-codec)
  — the number grammar `text_well_formed` checks.
- [Ken specification, §18a.5.7.1](../../../../spec/10-kernel/18a-primitive-registry.md)
  — the binary64 text conversions.
- [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259) — the JSON number
  grammar.

## 7. Trust & derivation

1. **Public API.** `NumberError` with `NumberMalformed` and
   `NumberNotFinite`, the two operations `text_number_to_json` and
   `json_float_to_text`, and four checked laws:
   `text_number_to_json_malformed`, `text_number_to_json_marked`,
   `text_number_to_json_unmarked` and `json_float_to_text_spelling`.
2. **Derivation.** The operations call the prelude's `string_to_float`,
   `float_to_string`, `list_char_to_string` and `string_to_list_char`, and
   the providers' `parse_int_chars`, `intToChar`, `charToInt` and
   `octet_value`. The proofs use structural case analysis, `cong`, `sym`,
   `trans`, `and_intro` and `absurd`. They reach the conversions only as
   neutral subterms they never reduce.
3. **Trusted-base delta.** Zero. The package adds no axiom, primitive or
   round-trip fact, and no law's checked body depends on a trusted
   declaration about `Float`, `String` or `Int`.
4. **Validation.** The
   [elaborator checks](../../../../crates/ken-elaborator/tests/cat_serialization_json_number_text.rs)
   compare exact trusted identity sets across the load, walk each law's
   checked body for trusted dependencies, and run the §71.3 rows in the
   interpreter, including the refused twin that sends `2.5` to `JsonInt 2`.
   They are not conformance-runner execution or CI.
