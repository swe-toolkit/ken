# Numbers as people write them

`Data.Text.CountText` reads a number from the octets of an argument: `10`,
`+5`, `007`, `-3`, and with a unit `10K` or `3MB`. The caller names the units,
and gets a number of any size or nothing.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

Many command line tools take a count or a size: `head -n 20`, `split -b 10M`,
`nice -n -5`. They agree on how digits are written and differ in the rest. One
has units and another has none, `dd` takes `M` but not `m`, one takes a minus
sign, and each has limits and messages of its own.

So this package reads digits, signs and units, and the units are data. A limit
stays in the tool, because only the tool can say what is wrong with a number
that is too large. Numbers are `Int`, which has no largest value, so none is cut
off on the way to that limit.

## Definition

### Numbers

| Function | Before the digits | After them |
|---|---|---|
| `leading_digits` | nothing | anything, given back |
| `leading_count` | blanks, then one `+` | anything, given back |
| `whole_count` | blanks, then one `+` | nothing |
| `signed_count` | blanks, then one `+` or `-` | nothing |

There must be a digit, and zeros in front do not change a number. Blanks are the
six octets of `is_ascii_space`. `signed_count` also says whether there was a
minus sign, because some tools refuse `-0`.

```ken
import Capability.Parsing.Numeric (decimal_octets, decimal_text, minus_octet, signed_octets)

import Core.Classes.LawfulClasses (DecEq_instance_UInt8, IsTrue, bool_and, bool_not, bool_or)

import Core.Logic.Compare (list_eq)

import Core.Logic.Or (Inl, Inr, Or)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (contains, list_append)

import Data.Sums.Combinators (is_some)

import Data.Text.Digits (all_digits, is_digit, starts_with_digit)

import Data.Text.Lines (is_ascii_space)

-- A number, and the octets after it.

pub data Counted = MkCounted Int (List UInt8)

pub fn leading_digits (text : List UInt8) : Option Counted =
  match text {
    Nil ↦ None Counted;
    Cons first _ ↦ digits_if (is_digit first) text
  }

pub fn leading_count (text : List UInt8) : Option Counted =
  match text {
    Nil ↦ None Counted;
    Cons first rest ↦ count_at (is_digit first) (is_ascii_space first) first rest
  }

pub fn whole_count (text : Bytes) : Option Int = whole (leading_count (bytes_to_list text))

-- Whether there was a minus sign, and the number with its sign.

pub data Signed = MkSigned Bool Int

pub fn signed_count (text : Bytes) : Option Signed = signed_from (bytes_to_list text)

pub fn without_blanks (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ text;
    Cons first rest ↦
      match is_ascii_space first {
        True ↦ without_blanks rest;
        False ↦ text
      }
  }
```

The helpers take the answers to `is_digit`, `is_ascii_space` and the two signs as
arguments, so that a proof can look at each answer.

```ken
fn digits_if (digit : Bool) (text : List UInt8) : Option Counted =
  match digit {
    False ↦ None Counted;
    True ↦ Some Counted (more_digits zero text)
  }

const zero : Int = 0

fn more_digits (number : Int) (text : List UInt8) : Counted =
  match text {
    Nil ↦ MkCounted number text;
    Cons first rest ↦
      match is_digit first {
        False ↦ MkCounted number text;
        True ↦ more_digits (with_digit number first) rest
      }
  }

fn with_digit (number : Int) (octet : UInt8) : Int =
  add_int (mul_int number 10) (sub_int (uint8_to_int octet) 48)

fn count_at (digit : Bool) (blank : Bool) (first : UInt8) (rest : List UInt8) : Option Counted =
  match digit {
    True ↦ Some Counted (more_digits zero (Cons UInt8 first rest));
    False ↦
      match blank {
        True ↦ leading_count rest;
        False ↦ after_plus (is_plus first) rest
      }
  }

fn is_plus (octet : UInt8) : Bool = eq_int (uint8_to_int octet) 43

fn after_plus (plus : Bool) (rest : List UInt8) : Option Counted =
  match plus {
    True ↦ leading_digits rest;
    False ↦ None Counted
  }

fn whole (counted : Option Counted) : Option Int =
  match counted {
    None ↦ None Int;
    Some found ↦ nothing_after found
  }

fn nothing_after (found : Counted) : Option Int =
  match found {
    MkCounted number rest ↦
      match rest {
        Nil ↦ Some Int number;
        Cons _ _ ↦ None Int
      }
  }

fn signed_from (text : List UInt8) : Option Signed =
  match text {
    Nil ↦ None Signed;
    Cons first rest ↦ signed_at (is_digit first) (is_ascii_space first) first rest
  }

fn signed_at (digit : Bool) (blank : Bool) (first : UInt8) (rest : List UInt8) : Option Signed =
  match digit {
    True ↦ with_sign False (whole (leading_count (Cons UInt8 first rest)));
    False ↦
      match blank {
        True ↦ signed_from rest;
        False ↦ after_sign (is_minus first) first rest
      }
  }

fn is_minus (octet : UInt8) : Bool = eq_int (uint8_to_int octet) 45

fn after_sign (minus : Bool) (first : UInt8) (rest : List UInt8) : Option Signed =
  match minus {
    True ↦ with_sign True (whole (leading_digits rest));
    False ↦ with_sign False (whole (leading_count (Cons UInt8 first rest)))
  }

fn with_sign (minus : Bool) (number : Option Int) : Option Signed =
  match number {
    None ↦ None Signed;
    Some value ↦
      match minus {
        True ↦ Some Signed (MkSigned True (sub_int zero value));
        False ↦ Some Signed (MkSigned False value)
      }
  }
```

### Units

A list of units has two kinds:

- **`NamedUnit name factor`** is one name and what it is worth, such as `b` and
  512.
- **`PowerUnit letters`** is the next power. In a list, the first `PowerUnit` is
  the first power, the second one the second power, and so on. Only `PowerUnit`s
  are counted, so a `NamedUnit` can stand anywhere. Each of `letters` names the
  power, and so `PowerUnit b"Kk"` takes both `K` and `k`. A tool that has no
  letter for a power writes `PowerUnit b""`, which keeps its place.

| Name | Worth, for the n-th power |
|---|---|
| the letter, or the letter and `iB` | 1024 to the n |
| the letter and `B` or `D` | 1000 to the n |

`scale_of` finds a unit by its whole name, and the first one in the list counts.
The empty name is worth 1. `whole_size` reads a number as `leading_count` does,
with a unit after it. A unit with nothing before it means one of it, so `K` is
1024.

`size_units` has the units of `head`, `split` and `tail`.

```ken
pub data SizeUnit = NamedUnit Bytes Int | PowerUnit Bytes

export MkCounted, MkSigned, NamedUnit, PowerUnit

pub fn whole_size (units : List SizeUnit) (text : Bytes) : Option Int =
  let octets : List UInt8 =
    bytes_to_list text
  in
    match leading_count octets {
      Some counted ↦
        match counted {
          MkCounted number rest ↦ times number (scale_named units rest)
        };
      None ↦
        match octets {
          Nil ↦ None Int;
          Cons _ _ ↦ scale_named units octets
        }
    }

pub fn scale_of (units : List SizeUnit) (name : Bytes) : Option Int =
  scale_named units (bytes_to_list name)

pub const size_units : List SizeUnit =
  Cons SizeUnit (NamedUnit b"b" 512)
  (Cons SizeUnit (PowerUnit b"Kk")
  (Cons SizeUnit (PowerUnit b"Mm")
  (Cons SizeUnit (PowerUnit b"G")
  (Cons SizeUnit (PowerUnit b"T")
  (Cons SizeUnit (PowerUnit b"P")
  (Cons SizeUnit (PowerUnit b"E")
  (Cons SizeUnit (PowerUnit b"Z")
  (Cons SizeUnit (PowerUnit b"Y")
  (Cons SizeUnit (PowerUnit b"R")
  (Cons SizeUnit (PowerUnit b"Q")
  (Nil SizeUnit)))))))))))

fn times (number : Int) (scale : Option Int) : Option Int =
  match scale {
    None ↦ None Int;
    Some factor ↦ Some Int (mul_int number factor)
  }

fn scale_named (units : List SizeUnit) (name : List UInt8) : Option Int =
  match name {
    Nil ↦ Some Int 1;
    Cons letter ending ↦ unit_scale 1 1 units letter ending
  }

-- `small` and `large` are the power of 1000 and of 1024 that the list has reached.
fn unit_scale
      (small : Int) (large : Int) (units : List SizeUnit) (letter : UInt8) (ending : List UInt8)
    : Option Int =
  match units {
    Nil ↦ None Int;
    Cons unit others ↦
      match unit {
        NamedUnit name factor ↦
          if_named
            (is_named name letter ending)
            factor
            (unit_scale small large others letter ending);
        PowerUnit letters ↦
          if_power
            (is_power letters letter)
            (base_of (list_to_bytes ending))
            (mul_int small 1000)
            (mul_int large 1024)
            (unit_scale (mul_int small 1000) (mul_int large 1024) others letter ending)
      }
  }

fn if_named (named : Bool) (factor : Int) (otherwise : Option Int) : Option Int =
  match named {
    True ↦ Some Int factor;
    False ↦ otherwise
  }

fn if_power
      (power : Bool) (base : Option Base) (small : Int) (large : Int) (otherwise : Option Int)
    : Option Int =
  match power {
    False ↦ otherwise;
    True ↦
      match base {
        None ↦ otherwise;
        Some chosen ↦
          match chosen {
            Large ↦ Some Int large;
            Small ↦ Some Int small
          }
      }
  }

fn is_named (name : Bytes) (letter : UInt8) (ending : List UInt8) : Bool =
  list_eq UInt8 (DecEq_instance_UInt8).eq (bytes_to_list name) (Cons UInt8 letter ending)

fn is_power (letters : Bytes) (letter : UInt8) : Bool =
  contains UInt8 DecEq_instance_UInt8 letter (bytes_to_list letters)

data Base = Large | Small

-- What stands after the letter of a power.
fn base_of (ending : Bytes) : Option Base =
  match ending {
    b"" ↦ Some Base Large;
    b"iB" ↦ Some Base Large;
    b"B" ↦ Some Base Small;
    b"D" ↦ Some Base Small;
    _ ↦ None Base
  }
```

## Using it

A tool gives its own units. These are some of `dd`, which takes `M` but not `m`,
and where `w` is two octets:

```ken example
const block_units : List SizeUnit =
  Cons SizeUnit (NamedUnit b"w" 2)
  (Cons SizeUnit (PowerUnit b"Kk")
  (Cons SizeUnit (PowerUnit b"M")
  (Nil SizeUnit)))

fn block_size (text : Bytes) : Option Int = whole_size block_units text
```

A limit, or a rule about the sign, comes after the reading. This one is for a
count that may be written as `-0` but not below zero:

```ken example
fn not_below_zero (text : Bytes) : Option Int =
  match signed_count text {
    None ↦ None Int;
    Some found ↦
      match found {
        MkSigned _ number ↦
          match leq_int 0 number {
            True ↦ Some Int number;
            False ↦ None Int
          }
      }
  }
```

## Laws & proofs

### What digits are worth

`decimal_value` is what digits are worth, read from left to right. One more digit
at the end makes ten times as much, and the digit. The reader gives this value,
and the octets from the first one that is no digit.

```ken
pub fn decimal_value (digits : List UInt8) : Int = value_from zero digits

fn value_from (number : Int) (digits : List UInt8) : Int =
  match digits {
    Nil ↦ number;
    Cons first rest ↦ value_from (with_digit number first) rest
  }

const ten : Int = 10

const code_of_0 : Int = 48

pub proof one_more_digit for decimal_value
      (digits : List UInt8) (last : UInt8)
    : Equal Int
        (decimal_value (list_append UInt8 digits (Cons UInt8 last (Nil UInt8))))
        (add_int (mul_int (decimal_value digits) ten) (sub_int (uint8_to_int last) code_of_0)) =
  one_more_from digits zero last

theorem one_more_from
      (digits : List UInt8)
    : (number : Int)
      → (last : UInt8)
      → Equal Int
        (value_from number (list_append UInt8 digits (Cons UInt8 last (Nil UInt8))))
        (add_int
          (mul_int (value_from number digits) ten)
          (sub_int (uint8_to_int last) code_of_0)) =
  match digits {
    Nil ↦ λnumber. λlast. Refl;
    Cons first more ↦ λnumber. λlast. one_more_from more (with_digit number first) last
  }

pub proof digits_are_read for leading_count
      (digits : List UInt8)
      (rest : List UInt8)
      (some : IsTrue (starts_with_digit digits))
      (all : IsTrue (all_digits digits))
      (stop : Equal Bool (starts_with_digit rest) False)
    : Equal
        (Option Counted)
        (leading_count (list_append UInt8 digits rest))
        (Some Counted (MkCounted (decimal_value digits) rest)) =
  trans
    (Option Counted)
    (leading_count (list_append UInt8 digits rest))
    (Some Counted (more_digits zero (list_append UInt8 digits rest)))
    (Some Counted (MkCounted (decimal_value digits) rest))
    (count_begins digits rest some)
    (cong
      Counted
      (Option Counted)
      (more_digits zero (list_append UInt8 digits rest))
      (MkCounted (decimal_value digits) rest)
      (Some Counted)
      (reads_digits digits zero rest all stop))

theorem count_begins
      (digits : List UInt8) (rest : List UInt8)
    : IsTrue (starts_with_digit digits)
      → Equal
        (Option Counted)
        (leading_count (list_append UInt8 digits rest))
        (Some Counted (more_digits zero (list_append UInt8 digits rest))) =
  match digits {
    Nil ↦ λnone. absurd none;
    Cons first more ↦
      cong
        Bool
        (Option Counted)
        (is_digit first)
        True
        (λdigit. count_at digit (is_ascii_space first) first (list_append UInt8 more rest))
  }

theorem reads_digits
      (digits : List UInt8)
    : (number : Int)
      → (rest : List UInt8)
      → IsTrue (all_digits digits)
      → Equal Bool (starts_with_digit rest) False
      → Equal Counted
        (more_digits number (list_append UInt8 digits rest))
        (MkCounted (value_from number digits) rest) =
  match digits {
    Nil ↦ λnumber. λrest. λ_. λstop. stops number rest stop;
    Cons first more ↦
      λnumber.
        λrest.
          λall.
            λstop.
              reads_digit
                (is_digit first)
                first
                more
                number
                rest
                (λothers. reads_digits more (with_digit number first) rest others stop)
                all
  }

-- One step of `more_digits`.
fn digit_step (digit : Bool) (number : Int) (first : UInt8) (rest : List UInt8) : Counted =
  match digit {
    False ↦ MkCounted number (Cons UInt8 first rest);
    True ↦ more_digits (with_digit number first) rest
  }

theorem reads_digit
      (digit : Bool)
      (first : UInt8)
      (more : List UInt8)
      (number : Int)
      (rest : List UInt8)
      (later : IsTrue
        (all_digits more)
        → Equal
        Counted
        (more_digits (with_digit number first) (list_append UInt8 more rest))
        (MkCounted (value_from (with_digit number first) more) rest))
    : IsTrue (bool_and digit (all_digits more))
      → Equal Counted
        (digit_step digit number first (list_append UInt8 more rest))
        (MkCounted (value_from (with_digit number first) more) rest) =
  match digit {
    True ↦ later;
    False ↦ λall. absurd all
  }

theorem stops
      (number : Int) (rest : List UInt8)
    : Equal Bool (starts_with_digit rest) False
      → Equal Counted (more_digits number rest) (MkCounted number rest) =
  match rest {
    Nil ↦ λ_. Refl;
    Cons first more ↦
      cong Bool Counted (is_digit first) False (λdigit. digit_step digit number first more)
  }
```

### The text of a number

`decimal_text` of `Capability.Parsing.Numeric` prints a number, and these laws
join it with the readers. For every `Int`, `signed_count` reads the printed text
again: it gives the sign, and what the printed digits are worth. `whole_count`
does so from zero up.

**What is not proved** is that the printed digits are worth the number itself. It
needs laws about `div_int` and `mod_int`, with which the digits are made, and the
catalog has none. For a given number the kernel computes it: `reads_back` turns
that into the whole round trip, and the examples below do so for ten numbers.

```ken
pub proof printed_number for signed_count
      (value : Int)
    : Equal
        (Option Signed)
        (signed_count (decimal_text value))
        (Some Signed (MkSigned (is_below_zero value) (printed_worth value))) =
  printed_case (leq_int zero value) value Refl

pub proof printed_number for whole_count
      (value : Int) (natural : Equal Bool (leq_int zero value) True)
    : Equal
        (Option Int)
        (whole_count (decimal_text value))
        (Some Int (decimal_value (decimal_octets value))) =
  trans
    (Option Int)
    (whole_count (decimal_text value))
    (whole (leading_count (decimal_octets value)))
    (Some Int (decimal_value (decimal_octets value)))
    (cong
      (List UInt8)
      (Option Int)
      (bytes_to_list (decimal_text value))
      (decimal_octets value)
      (λoctets. whole (leading_count octets))
      (octets_of_text
        value
        (decimal_octets value)
        ((proof from_zero_up for signed_octets) value natural)))
    (whole_digits
      (decimal_octets value)
      ((proof some_digit for decimal_octets) value)
      ((proof only_digits for decimal_octets) value))

pub proof reads_back for signed_count
      (value : Int) (worth : Equal Int (printed_worth value) value)
    : Equal
        (Option Signed)
        (signed_count (decimal_text value))
        (Some Signed (MkSigned (is_below_zero value) value)) =
  trans
    (Option Signed)
    (signed_count (decimal_text value))
    (Some Signed (MkSigned (is_below_zero value) (printed_worth value)))
    (Some Signed (MkSigned (is_below_zero value) value))
    ((proof printed_number for signed_count) value)
    (cong
      Int
      (Option Signed)
      (printed_worth value)
      value
      (λnumber. Some Signed (MkSigned (is_below_zero value) number))
      worth)

pub fn is_below_zero (value : Int) : Bool = bool_not (leq_int zero value)

-- What the digits of the text are worth, with the sign before them.

pub fn printed_worth (value : Int) : Int = worth_from (leq_int zero value) value

fn worth_from (natural : Bool) (value : Int) : Int =
  match natural {
    True ↦ decimal_value (decimal_octets value);
    False ↦ sub_int zero (decimal_value (opposite value))
  }

fn opposite (value : Int) : List UInt8 = decimal_octets (sub_int zero value)
```

```ken example
fn round_trip (value : Int) : Omega =
  Equal
    (Option Signed)
    (signed_count (decimal_text value))
    (Some Signed (MkSigned (is_below_zero value) value))

const none : Int = 0

theorem none_back : round_trip none = (proof reads_back for signed_count) none Proved

const seven : Int = 7

theorem seven_back : round_trip seven = (proof reads_back for signed_count) seven Proved

const first_of_two : Int = 10

theorem first_of_two_back : round_trip first_of_two =
  (proof reads_back for signed_count) first_of_two Proved

const last_of_two : Int = 99

theorem last_of_two_back : round_trip last_of_two =
  (proof reads_back for signed_count) last_of_two Proved

const two_to_16 : Int = 65536

theorem two_to_16_back : round_trip two_to_16 =
  (proof reads_back for signed_count) two_to_16 Proved

const a_billion : Int = 1234567890

theorem a_billion_back : round_trip a_billion =
  (proof reads_back for signed_count) a_billion Proved

const two_to_64 : Int = 18446744073709551616

theorem two_to_64_back : round_trip two_to_64 =
  (proof reads_back for signed_count) two_to_64 Proved

const forty_one_digits : Int = 10000000000000000000000000000000000000007

theorem forty_one_digits_back : round_trip forty_one_digits =
  (proof reads_back for signed_count) forty_one_digits Proved

const minus_one : Int = sub_int 0 1

theorem minus_one_back : round_trip minus_one =
  (proof reads_back for signed_count) minus_one Proved

const minus_two_to_64 : Int = sub_int 0 18446744073709551616

theorem minus_two_to_64_back : round_trip minus_two_to_64 =
  (proof reads_back for signed_count) minus_two_to_64 Proved
```

The proof looks at the sign. From zero up, the text is digits, and the reader
begins with one. Below zero it is a minus sign, which the reader takes off, and
then the digits of the opposite.

```ken
theorem printed_case
      (natural : Bool) (value : Int)
    : Equal Bool (leq_int zero value) natural
      → Equal
        (Option Signed)
        (signed_count (decimal_text value))
        (Some Signed (MkSigned (bool_not natural) (worth_from natural value))) =
  match natural {
    True ↦
      λis_natural.
        trans
          (Option Signed)
          (signed_count (decimal_text value))
          (signed_from (decimal_octets value))
          (Some Signed (MkSigned False (worth_from True value)))
          (signed_octets_read
            value
            (decimal_octets value)
            ((proof from_zero_up for signed_octets) value is_natural))
          (signed_digits
            (decimal_octets value)
            ((proof some_digit for decimal_octets) value)
            ((proof only_digits for decimal_octets) value));
    False ↦
      λis_negative.
        trans
          (Option Signed)
          (signed_count (decimal_text value))
          (signed_from (Cons UInt8 minus_octet (opposite value)))
          (Some Signed (MkSigned True (worth_from False value)))
          (signed_octets_read
            value
            (Cons UInt8 minus_octet (opposite value))
            ((proof below_zero for signed_octets) value is_negative))
          (cong
            (Option Int)
            (Option Signed)
            (whole (leading_digits (opposite value)))
            (Some Int (decimal_value (opposite value)))
            (with_sign True)
            (whole_bare_digits
              (opposite value)
              ((proof some_digit for decimal_octets) (sub_int zero value))
              ((proof only_digits for decimal_octets) (sub_int zero value))))
  }

theorem signed_octets_read
      (value : Int)
      (octets : List UInt8)
      (same : Equal (List UInt8) (signed_octets value) octets)
    : Equal (Option Signed) (signed_count (decimal_text value)) (signed_from octets) =
  cong
    (List UInt8)
    (Option Signed)
    (bytes_to_list (decimal_text value))
    octets
    signed_from
    (octets_of_text value octets same)

theorem octets_of_text
      (value : Int)
      (octets : List UInt8)
      (same : Equal (List UInt8) (signed_octets value) octets)
    : Equal (List UInt8) (bytes_to_list (decimal_text value)) octets =
  trans
    (List UInt8)
    (bytes_to_list (decimal_text value))
    (signed_octets value)
    octets
    (list_bytes_roundtrip (signed_octets value))
    same

theorem signed_digits
      (digits : List UInt8)
      (some : IsTrue (starts_with_digit digits))
      (all : IsTrue (all_digits digits))
    : Equal
        (Option Signed)
        (signed_from digits)
        (Some Signed (MkSigned False (decimal_value digits))) =
  trans
    (Option Signed)
    (signed_from digits)
    (with_sign False (whole (leading_count digits)))
    (Some Signed (MkSigned False (decimal_value digits)))
    (signed_begins digits some)
    (cong
      (Option Int)
      (Option Signed)
      (whole (leading_count digits))
      (Some Int (decimal_value digits))
      (with_sign False)
      (whole_digits digits some all))

theorem signed_begins
      (text : List UInt8)
    : IsTrue (starts_with_digit text)
      → Equal
        (Option Signed)
        (signed_from text)
        (with_sign False (whole (leading_count text))) =
  match text {
    Nil ↦ λnone. absurd none;
    Cons first rest ↦
      cong
        Bool
        (Option Signed)
        (is_digit first)
        True
        (λdigit. signed_at digit (is_ascii_space first) first rest)
  }

theorem whole_digits
      (digits : List UInt8)
      (some : IsTrue (starts_with_digit digits))
      (all : IsTrue (all_digits digits))
    : Equal (Option Int) (whole (leading_count digits)) (Some Int (decimal_value digits)) =
  whole_of (leading_count digits) digits (digits_count digits some) all

theorem whole_bare_digits
      (digits : List UInt8)
      (some : IsTrue (starts_with_digit digits))
      (all : IsTrue (all_digits digits))
    : Equal (Option Int) (whole (leading_digits digits)) (Some Int (decimal_value digits)) =
  whole_of (leading_digits digits) digits (digits_lead digits some) all

theorem digits_count
      (text : List UInt8)
    : IsTrue (starts_with_digit text)
      → Equal (Option Counted) (leading_count text) (Some Counted (more_digits zero text)) =
  match text {
    Nil ↦ λnone. absurd none;
    Cons first rest ↦
      cong
        Bool
        (Option Counted)
        (is_digit first)
        True
        (λdigit. count_at digit (is_ascii_space first) first rest)
  }

theorem digits_lead
      (text : List UInt8)
    : IsTrue (starts_with_digit text)
      → Equal (Option Counted) (leading_digits text) (Some Counted (more_digits zero text)) =
  match text {
    Nil ↦ λnone. absurd none;
    Cons first rest ↦
      cong
        Bool
        (Option Counted)
        (is_digit first)
        True
        (λdigit. digits_if digit (Cons UInt8 first rest))
  }

-- Nothing is left after digits alone.
theorem whole_of
      (counted : Option Counted)
      (digits : List UInt8)
      (read : Equal (Option Counted) counted (Some Counted (more_digits zero digits)))
      (all : IsTrue (all_digits digits))
    : Equal (Option Int) (whole counted) (Some Int (decimal_value digits)) =
  trans
    (Option Int)
    (whole counted)
    (nothing_after (more_digits zero digits))
    (Some Int (decimal_value digits))
    (cong
      (Option Counted)
      (Option Int)
      counted
      (Some Counted (more_digits zero digits))
      whole
      read)
    (cong
      Counted
      (Option Int)
      (more_digits zero digits)
      (MkCounted (decimal_value digits) (Nil UInt8))
      nothing_after
      (trans
        Counted
        (more_digits zero digits)
        (more_digits zero (list_append UInt8 digits (Nil UInt8)))
        (MkCounted (decimal_value digits) (Nil UInt8))
        (cong
          (List UInt8)
          Counted
          digits
          (list_append UInt8 digits (Nil UInt8))
          (more_digits zero)
          (sym
            (List UInt8)
            (list_append UInt8 digits (Nil UInt8))
            digits
            ((proof right_unit for list_append) UInt8 digits)))
        (reads_digits digits zero (Nil UInt8) all Proved)))
```

### What is given back

For every text, what `leading_digits` and `leading_count` give back is an end of
it: the text itself, or an end of what follows its first octet. So no octet
changes its place, and none is lost after the number.

```ken
pub fn is_end (rest : List UInt8) (text : List UInt8) : Omega =
  match text {
    Nil ↦ Equal (List UInt8) rest (Nil UInt8);
    Cons _ more ↦ ‖ Or (Equal (List UInt8) rest text) (is_end rest more) ‖
  }

pub fn rest_is_end (text : List UInt8) (counted : Option Counted) : Omega =
  match counted {
    None ↦ Top;
    Some found ↦ found_end text found
  }

fn found_end (text : List UInt8) (found : Counted) : Omega =
  match found {
    MkCounted _ rest ↦ is_end rest text
  }

pub proof rest_is_the_end for leading_digits
      (text : List UInt8)
    : rest_is_end text (leading_digits text) =
  match text {
    Nil ↦ Proved;
    Cons first more ↦ digits_end (is_digit first) (Cons UInt8 first more)
  }

pub proof rest_is_the_end for leading_count
      (text : List UInt8)
    : rest_is_end text (leading_count text) =
  match text {
    Nil ↦ Proved;
    Cons first more ↦
      count_end
        (is_digit first)
        (is_ascii_space first)
        first
        more
        ((proof rest_is_the_end for leading_count) more)
  }

theorem digits_end
      (digit : Bool) (text : List UInt8)
    : rest_is_end text (digits_if digit text) =
  match digit {
    False ↦ Proved;
    True ↦ more_end text zero
  }

theorem count_end
      (digit : Bool)
      (blank : Bool)
      (first : UInt8)
      (more : List UInt8)
      (later : rest_is_end more (leading_count more))
    : rest_is_end (Cons UInt8 first more) (count_at digit blank first more) =
  match digit {
    True ↦ more_end (Cons UInt8 first more) zero;
    False ↦
      match blank {
        True ↦ later_end first more (leading_count more) later;
        False ↦ plus_end (is_plus first) first more
      }
  }

theorem plus_end
      (plus : Bool) (first : UInt8) (more : List UInt8)
    : rest_is_end (Cons UInt8 first more) (after_plus plus more) =
  match plus {
    True ↦
      later_end
        first
        more
        (leading_digits more)
        ((proof rest_is_the_end for leading_digits) more);
    False ↦ Proved
  }

theorem more_end
      (text : List UInt8)
    : (number : Int) → found_end text (more_digits number text) =
  match text {
    Nil ↦ λ_. Proved;
    Cons first more ↦
      λnumber.
        step_end (is_digit first) number first more (more_end more (with_digit number first))
  }

theorem step_end
      (digit : Bool)
      (number : Int)
      (first : UInt8)
      (more : List UInt8)
      (later : found_end more (more_digits (with_digit number first) more))
    : found_end (Cons UInt8 first more) (digit_step digit number first more) =
  match digit {
    False ↦ end_of_itself (Cons UInt8 first more);
    True ↦ later_found first more (more_digits (with_digit number first) more) later
  }

theorem end_of_itself (text : List UInt8) : is_end text text =
  match text {
    Nil ↦ Proved;
    Cons first more ↦
      trunc_intro
        (Inl
          (Equal (List UInt8) (Cons UInt8 first more) (Cons UInt8 first more))
          (is_end (Cons UInt8 first more) more)
          Refl)
  }

theorem later_end
      (first : UInt8) (more : List UInt8) (counted : Option Counted)
    : rest_is_end more counted → rest_is_end (Cons UInt8 first more) counted =
  match counted {
    None ↦ λ_. Proved;
    Some found ↦ later_found first more found
  }

theorem later_found
      (first : UInt8) (more : List UInt8) (found : Counted)
    : found_end more found → found_end (Cons UInt8 first more) found =
  match found {
    MkCounted _ rest ↦
      λends.
        trunc_intro
          (Inr (Equal (List UInt8) rest (Cons UInt8 first more)) (is_end rest more) ends)
  }
```

### Which units there are

`names_scale` says whether a name is empty, or one unit of the list has it:
letter by letter for a `NamedUnit`, and for a `PowerUnit` one of its letters with
nothing, `iB`, `B` or `D` after it. `scale_of` takes exactly these names. It
refuses every other one, and no unit hides a later one with a different name.

```ken
pub proof named_only for scale_of
      (units : List SizeUnit) (name : Bytes)
    : Equal Bool (is_some Int (scale_of units name)) (names_scale units name) =
  named_list units (bytes_to_list name)

pub fn names_scale (units : List SizeUnit) (name : Bytes) : Bool =
  known_name units (bytes_to_list name)

fn known_name (units : List SizeUnit) (name : List UInt8) : Bool =
  match name {
    Nil ↦ True;
    Cons letter ending ↦ is_known units letter ending
  }

fn is_known (units : List SizeUnit) (letter : UInt8) (ending : List UInt8) : Bool =
  match units {
    Nil ↦ False;
    Cons unit others ↦ bool_or (knows unit letter ending) (is_known others letter ending)
  }

fn knows (unit : SizeUnit) (letter : UInt8) (ending : List UInt8) : Bool =
  match unit {
    NamedUnit name _ ↦ is_named name letter ending;
    PowerUnit letters ↦
      bool_and (is_power letters letter) (is_some Base (base_of (list_to_bytes ending)))
  }

theorem named_list
      (units : List SizeUnit) (name : List UInt8)
    : Equal Bool (is_some Int (scale_named units name)) (known_name units name) =
  match name {
    Nil ↦ Proved;
    Cons letter ending ↦ known_scale units letter ending 1 1
  }

theorem known_scale
      (units : List SizeUnit)
    : (letter : UInt8)
      → (ending : List UInt8)
      → (small : Int)
      → (large : Int)
      → Equal Bool
        (is_some Int (unit_scale small large units letter ending))
        (is_known units letter ending) =
  match units {
    Nil ↦ λletter. λending. λsmall. λlarge. Proved;
    Cons unit others ↦
      λletter.
        λending.
          λsmall.
            λlarge.
              match unit {
                NamedUnit name factor ↦
                  named_case
                    (is_named name letter ending)
                    factor
                    (unit_scale small large others letter ending)
                    (is_known others letter ending)
                    (known_scale others letter ending small large);
                PowerUnit letters ↦
                  power_case
                    (is_power letters letter)
                    (base_of (list_to_bytes ending))
                    (mul_int small 1000)
                    (mul_int large 1024)
                    (unit_scale (mul_int small 1000) (mul_int large 1024) others letter ending)
                    (is_known others letter ending)
                    (known_scale others letter ending (mul_int small 1000) (mul_int large 1024))
              }
  }

theorem named_case
      (named : Bool)
      (factor : Int)
      (otherwise : Option Int)
      (known : Bool)
      (later : Equal Bool (is_some Int otherwise) known)
    : Equal Bool (is_some Int (if_named named factor otherwise)) (bool_or named known) =
  match named {
    True ↦ Proved;
    False ↦ later
  }

theorem power_case
      (power : Bool)
      (base : Option Base)
      (small : Int)
      (large : Int)
      (otherwise : Option Int)
      (known : Bool)
      (later : Equal Bool (is_some Int otherwise) known)
    : Equal Bool
        (is_some Int (if_power power base small large otherwise))
        (bool_or (bool_and power (is_some Base base)) known) =
  match power {
    False ↦ later;
    True ↦
      match base {
        None ↦ later;
        Some chosen ↦
          match chosen {
            Large ↦ Proved;
            Small ↦ Proved
          }
      }
  }
```

What a unit is worth has no law: the names are `Bytes`, and the kernel does not
look into a literal of that type.

## Design notes

**Nothing instead of a reason.** The readers give `None` for every text that is
no number, and the caller says what was wrong, because each tool has its own
words. `parse_nat` of `Capability.Parsing.Numeric` is for a caller that wants the
place of the first bad character.

**The text after a number is a list.** A caller looks at its first octet, and
goes on from there. The functions that take a whole argument take `Bytes`.

**Octal and hexadecimal numbers** are not read, because the tools that take them
do not agree on when a `0` in front changes the base.

## References

- [Block size](https://www.gnu.org/software/coreutils/manual/html_node/Block-size.html)
  in the manual of GNU coreutils: the letters, and when a power is one of 1000.
- [`head`](https://www.gnu.org/software/coreutils/manual/html_node/head-invocation.html)
  in the same manual: the units of `size_units`.
- [`Capability.Parsing.Numeric`](../../Capability/Parsing/Numeric.ken.md) prints
  numbers, and reads characters with the place of an error.

## Trust & derivation

Every function is a structural recursion on `List UInt8` or `List SizeUnit`, over
the prelude's `Int` operations, `uint8_to_int`, `bytes_to_list` and
`list_to_bytes`. The digit tests are those of [`Data.Text.Digits`](Digits.ken.md),
and the blank test is that of [`Data.Text.Lines`](Lines.ken.md).

The package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. The laws about printed text rest on `list_bytes_roundtrip`, the fact that
a list of octets survives the way through `Bytes`. The four axioms of
[`Data.Binary.BytesPrimitiveContracts`](../Binary/BytesPrimitiveContracts.ken.md)
are loaded through the `Data.Text.Lines` import of `is_ascii_space`, and no law
here uses them.

**Public names.** `Counted` with `MkCounted`, `Signed` with `MkSigned`,
`SizeUnit` with `NamedUnit` and `PowerUnit`; `leading_digits`, `leading_count`,
`whole_count`, `signed_count`, `without_blanks`, `whole_size`, `scale_of`,
`size_units`; for the laws `decimal_value`, `printed_worth`, `is_below_zero`, `is_end`,
`rest_is_end` and `names_scale`. The laws are `decimal_value::one_more_digit`,
`leading_count::{digits_are_read, rest_is_the_end}`,
`leading_digits::rest_is_the_end`, `signed_count::{printed_number, reads_back}`,
`whole_count::printed_number` and `scale_of::named_only`.

**Consumers.** `examples/base32`, `examples/base64`, `examples/basenc`,
`examples/date`, `examples/head`, `examples/nproc`, `examples/pr`, `examples/seq`,
`examples/split`, `examples/tail`, `examples/touch`, `examples/truncate`,
[`Capability.System.OwnerWords`](../../Capability/System/OwnerWords.ken.md) and
[`Data.Text.TabStops`](TabStops.ken.md).
