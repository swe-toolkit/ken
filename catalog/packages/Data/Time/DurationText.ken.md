# Duration text

`Data.Time.DurationText` reads one `sleep` duration operand from its raw
bytes into an exact decimal number of seconds. It accepts a decimal number with
an optional `s`, `m`, `h` or `d` suffix and refuses everything else. The
result keeps every fraction digit the operand wrote, so the client decides how
to round.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `sleep` tool takes one or more duration operands such as `5`,
`0.25`, `1.5m` or `2d`. This package is the pure reading of one operand. It
decodes no text and reads no clock: the client sums operands, converts them to
clock nanoseconds, checks the deadline range, waits, and writes diagnostics.

The result is exact. `MkDecimalSeconds c k` stands for `c / 10^k` seconds, and
the parser never rounds, so an operand with more than nine fraction digits
still reaches the client unrounded. The laws give the result of every operand
in the grammar and prove that every other operand is refused.

The contract is spec §86,
[Duration text](../../../../spec/50-stdlib/86-duration-text.md).

## Definition

### The result

`MkDecimalSeconds coefficient fraction_digits` is the duration
`coefficient / 10^fraction_digits` seconds. The parser emits only nonnegative
coefficients and does not normalize: `1.50` gives `MkDecimalSeconds 150 2`,
not `MkDecimalSeconds 15 1`. Equal durations can therefore have different
pairs, and the laws compare pairs, not rational values.

`parse_duration` reads the operand byte by byte from `duration_start` and
finishes on the state that the last byte leaves. A client with a `Bytes`
operand passes `bytes_to_list` of it.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_or)

import Core.Logic.And (Both)

import Core.Logic.Conjunction (And, and_intro)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_all, list_append)

import Data.Collections.List (length)

import Data.Sums.Combinators (is_some)

pub data DecimalSeconds : Type where {
  MkDecimalSeconds : (coefficient : Int) → (fraction_digits : Nat) → DecimalSeconds
}

export MkDecimalSeconds

pub fn parse_duration (operand : List UInt8) : Option DecimalSeconds =
  duration_finish (duration_scan duration_start operand)
```

### Byte classes

An operand is a `number` followed by at most one suffix:

```text
number  = digit+ | digit* "." digit*
suffix  = "s" | "m" | "h" | "d"
```

A dotted number needs at least one digit on one of its two sides, so `.5` and
`0.` are numbers and `.` is not. A digit is ASCII `0` to `9`, codes 48 to 57.

`duration_class` sorts a byte into one of four classes: a digit, the dot, one
of the four suffixes with its unit, or any other byte. It tests the digit
range first and then compares the code with each named constant, so the
classes of the constants themselves follow by computation. Every other test in
the package reads the class, not the code.

```ken
const duration_s : UInt8 = (115 : UInt8)

const duration_m : UInt8 = (109 : UInt8)

const duration_h : UInt8 = (104 : UInt8)

const duration_d : UInt8 = (100 : UInt8)

const duration_dot : UInt8 = (46 : UInt8)

const duration_minute_scale : Int = (60 : Int)

const duration_hour_scale : Int = (3600 : Int)

const duration_day_scale : Int = (86400 : Int)

data DurationUnit = UnitSeconds | UnitMinutes | UnitHours | UnitDays

data DurationByte = DigitByte | DotByte | SuffixByte DurationUnit | OtherByte

fn duration_digit_code (n : Int) : Bool = bool_and (leq_int (48 : Int) n) (leq_int n (57 : Int))

fn duration_is_digit (b : UInt8) : Omega =
  Equal Bool (duration_digit_code (uint8_to_int b)) True

fn duration_code_is (n : Int) (b : UInt8) : Bool = eq_int n (uint8_to_int b)

fn duration_other_class (n : Int) : DurationByte =
  match duration_code_is n duration_dot {
    True ↦ DotByte;
    False ↦
      match duration_code_is n duration_s {
        True ↦ SuffixByte UnitSeconds;
        False ↦
          match duration_code_is n duration_m {
            True ↦ SuffixByte UnitMinutes;
            False ↦
              match duration_code_is n duration_h {
                True ↦ SuffixByte UnitHours;
                False ↦
                  match duration_code_is n duration_d {
                    True ↦ SuffixByte UnitDays;
                    False ↦ OtherByte
                  }
              }
          }
      }
  }

fn duration_class_with (digit : Bool) (n : Int) : DurationByte =
  match digit {
    True ↦ DigitByte;
    False ↦ duration_other_class n
  }

fn duration_class (b : UInt8) : DurationByte =
  duration_class_with (duration_digit_code (uint8_to_int b)) (uint8_to_int b)
```

### The reader

`duration_step` moves the reader across one byte from its class. The four
states are:

- `WholePart acc seen` reads the digits before any dot. `acc` is the value
  of the digits so far, and `seen` says whether there has been one.
- `FractionPart acc k seen` reads the digits after the dot. `k` counts them.
- `SuffixRead u acc k` has read a suffix after a number that has a digit.
- `Refused` has read a byte that the grammar does not allow there.

Each digit replaces `acc` by `acc * 10 + d`, where `d` is the byte's code
minus 48, whichever side of the dot it is on. That is `duration_shift`, and
`digits_value` folds it over a list of digits from zero. A suffix moves to
`SuffixRead` only after a digit has been seen; any byte after a suffix refuses.

`duration_finish` gives `None` for `Refused` and for a number with no digit.
A number gives its value and fraction count. A suffix multiplies the whole
coefficient by its scale and keeps the count, so `1.5m` gives
`MkDecimalSeconds 900 1`, ninety seconds. The scale for `s` returns the
coefficient unchanged rather than multiplying it by one.

```ken
fn duration_shift (acc : Int) (b : UInt8) : Int =
  add_int (mul_int acc (10 : Int)) (sub_int (uint8_to_int b) (48 : Int))

fn digits_from (acc : Int) (xs : List UInt8) : Int =
  match xs {
    Nil ↦ acc;
    Cons b rest ↦ digits_from (duration_shift acc b) rest
  }

fn digits_value (xs : List UInt8) : Int = digits_from (0 : Int) xs

fn unit_scale (u : DurationUnit) (c : Int) : Int =
  match u {
    UnitSeconds ↦ c;
    UnitMinutes ↦ mul_int duration_minute_scale c;
    UnitHours ↦ mul_int duration_hour_scale c;
    UnitDays ↦ mul_int duration_day_scale c
  }

data DurationState =
  WholePart Int Bool
  | FractionPart Int Nat Bool
  | SuffixRead DurationUnit Int Nat
  | Refused

const duration_start : DurationState = WholePart (0 : Int) False

fn after_suffix (seen : Bool) (u : DurationUnit) (acc : Int) (k : Nat) : DurationState =
  match seen {
    True ↦ SuffixRead u acc k;
    False ↦ Refused
  }

fn duration_step (s : DurationState) (c : DurationByte) (b : UInt8) : DurationState =
  match s {
    WholePart acc seen ↦
      match c {
        DigitByte ↦ WholePart (duration_shift acc b) True;
        DotByte ↦ FractionPart acc Zero seen;
        SuffixByte u ↦ after_suffix seen u acc Zero;
        OtherByte ↦ Refused
      };
    FractionPart acc k seen ↦
      match c {
        DigitByte ↦ FractionPart (duration_shift acc b) (Suc k) True;
        DotByte ↦ Refused;
        SuffixByte u ↦ after_suffix seen u acc k;
        OtherByte ↦ Refused
      };
    SuffixRead u acc k ↦ Refused;
    Refused ↦ Refused
  }

fn duration_scan (s : DurationState) (xs : List UInt8) : DurationState =
  match xs {
    Nil ↦ s;
    Cons b rest ↦ duration_scan (duration_step s (duration_class b) b) rest
  }

fn number_result (seen : Bool) (acc : Int) (k : Nat) : Option DecimalSeconds =
  match seen {
    True ↦ Some DecimalSeconds (MkDecimalSeconds acc k);
    False ↦ None DecimalSeconds
  }

fn duration_finish (s : DurationState) : Option DecimalSeconds =
  match s {
    WholePart acc seen ↦ number_result seen acc Zero;
    FractionPart acc k seen ↦ number_result seen acc k;
    SuffixRead u acc k ↦ Some DecimalSeconds (MkDecimalSeconds (unit_scale u acc) k);
    Refused ↦ None DecimalSeconds
  }
```

## Using it

A client passes each operand to `parse_duration` and treats `None` as an
invalid operand. To convert a result to nanoseconds rounding up, it takes
`c × 10^(9−k)` when `k ≤ 9`, and the ceiling of `c / 10^(k−9)` otherwise.

The laws compose. A number of whole minutes is sixty times its digit value,
from the integer half of `duration_decimal_value` and the minute part of
`duration_suffix_scale`:

```ken example
theorem duration_example_minutes
      (a : List UInt8)
      (digits : list_all UInt8 duration_is_digit a)
      (nonempty : duration_nonempty a)
      (number : IsTrue (is_number_text a))
    : Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte a duration_m))
        (Some
          DecimalSeconds
          (MkDecimalSeconds (mul_int duration_minute_scale (digits_value a)) Zero)) =
  (duration_suffix_scale
    a
    (digits_value a)
    Zero
    number
    (duration_decimal_value.2 a digits nonempty)).1
```

## Laws & proofs

### Helpers in the law statements

`duration_nonempty` holds for a nonempty list and `duration_append_byte`
appends one byte. `is_number_text` recognizes `number` with its own
three-mode machine: digits before a dot, digits after it, and not a number.
It reads the same byte classes but carries no value and never consults the
parser. `is_duration_text` is the full grammar as §86 states it: the whole
input is a number, or its last byte is a suffix and the bytes before it are a
number. `last_byte` splits off that last byte.

```ken
fn duration_nonempty (xs : List UInt8) : Omega =
  match xs {
    Nil ↦ Equal Bool True False;
    Cons b rest ↦ Equal Bool True True
  }

fn duration_append_byte (xs : List UInt8) (b : UInt8) : List UInt8 =
  list_append UInt8 xs (Cons UInt8 b (Nil UInt8))

data NumberMode = WholeDigits Bool | FractionDigits Bool | NotNumber

fn number_step (m : NumberMode) (c : DurationByte) : NumberMode =
  match m {
    WholeDigits seen ↦
      match c {
        DigitByte ↦ WholeDigits True;
        DotByte ↦ FractionDigits seen;
        SuffixByte u ↦ NotNumber;
        OtherByte ↦ NotNumber
      };
    FractionDigits seen ↦
      match c {
        DigitByte ↦ FractionDigits True;
        DotByte ↦ NotNumber;
        SuffixByte u ↦ NotNumber;
        OtherByte ↦ NotNumber
      };
    NotNumber ↦ NotNumber
  }

fn number_scan (m : NumberMode) (xs : List UInt8) : NumberMode =
  match xs {
    Nil ↦ m;
    Cons b rest ↦ number_scan (number_step m (duration_class b)) rest
  }

fn number_accepts (m : NumberMode) : Bool =
  match m {
    WholeDigits seen ↦ seen;
    FractionDigits seen ↦ seen;
    NotNumber ↦ False
  }

fn is_number_text (xs : List UInt8) : Bool = number_accepts (number_scan (WholeDigits False) xs)

data LastByte = NoLastByte | LastByteAfter (List UInt8) UInt8

fn last_byte_onto (b : UInt8) (split : LastByte) : LastByte =
  match split {
    NoLastByte ↦ LastByteAfter (Nil UInt8) b;
    LastByteAfter prefix last ↦ LastByteAfter (Cons UInt8 b prefix) last
  }

fn last_byte (xs : List UInt8) : LastByte =
  match xs {
    Nil ↦ NoLastByte;
    Cons b rest ↦ last_byte_onto b (last_byte rest)
  }

fn is_suffix_class (c : DurationByte) : Bool =
  match c {
    DigitByte ↦ False;
    DotByte ↦ False;
    SuffixByte u ↦ True;
    OtherByte ↦ False
  }

fn suffixed_number (split : LastByte) : Bool =
  match split {
    NoLastByte ↦ False;
    LastByteAfter prefix last ↦
      bool_and (is_suffix_class (duration_class last)) (is_number_text prefix)
  }

fn is_duration_text (xs : List UInt8) : Bool =
  bool_or (is_number_text xs) (suffixed_number (last_byte xs))
```

### The four laws

The reader is a left fold over the bytes, so reading `t` followed by a byte is
one step from the state that `t` leaves (`scan_append`). The number mode of
that state is the recognizer's mode on `t` (`scan_mode`), so the premise
`is_number_text t` says the state is a number with a digit. From such a state
a suffix byte scales the result by its unit (`suffix_after_number`), which
gives `duration_default_seconds` and `duration_suffix_scale`.

`duration_decimal_value` walks the digits on each side of the dot with
`whole_digits` and `fraction_digits`, and `digits_append` joins the two
values. `duration_refuses_outside_grammar` takes the last byte of the operand
apart with `rebuild_last`, and `final_byte` compares the parser's verdict on
the last step with the grammar's, for every state and byte class.

```ken
pub theorem duration_default_seconds
      (t : List UInt8) (number : IsTrue (is_number_text t))
    : Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_s))
        (parse_duration t) =
  trans
    (Option DecimalSeconds)
    (parse_duration (duration_append_byte t duration_s))
    (duration_scaled UnitSeconds (parse_duration t))
    (parse_duration t)
    (suffix_parse t duration_s UnitSeconds Proved number)
    (scaled_seconds (parse_duration t))

pub theorem duration_suffix_scale
      (t : List UInt8)
      (c : Int)
      (k : Nat)
      (number : IsTrue (is_number_text t))
      (seconds : Equal
        (Option DecimalSeconds)
        (parse_duration t)
        (Some DecimalSeconds (MkDecimalSeconds c k)))
    : And
        (Equal
          (Option DecimalSeconds)
          (parse_duration (duration_append_byte t duration_m))
          (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_minute_scale c) k)))
      (And
        (Equal
          (Option DecimalSeconds)
          (parse_duration (duration_append_byte t duration_h))
          (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_hour_scale c) k)))
      (Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_d))
        (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_day_scale c) k)))) =
  and_intro
    (Equal
      (Option DecimalSeconds)
      (parse_duration (duration_append_byte t duration_m))
      (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_minute_scale c) k)))
    (And
      (Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_h))
        (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_hour_scale c) k)))
      (Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_d))
        (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_day_scale c) k))))
    (scaled_suffix t duration_m UnitMinutes c k Proved number seconds)
    (and_intro
      (Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_h))
        (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_hour_scale c) k)))
      (Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t duration_d))
        (Some DecimalSeconds (MkDecimalSeconds (mul_int duration_day_scale c) k)))
      (scaled_suffix t duration_h UnitHours c k Proved number seconds)
      (scaled_suffix t duration_d UnitDays c k Proved number seconds))

pub theorem duration_decimal_value
    : And
        ((a : List UInt8)
          → (b : List UInt8)
          → list_all
          UInt8
          duration_is_digit
          a
          → list_all
          UInt8
          duration_is_digit
          b
          → duration_nonempty
          (list_append UInt8 a b)
          → Equal
          (Option DecimalSeconds)
          (parse_duration (list_append UInt8 (duration_append_byte a duration_dot) b))
          (Some
            DecimalSeconds
            (MkDecimalSeconds (digits_value (list_append UInt8 a b)) (length UInt8 b))))
        ((a : List UInt8)
          → list_all
          UInt8
          duration_is_digit
          a
          → duration_nonempty
          a
          → Equal
          (Option DecimalSeconds)
          (parse_duration a)
          (Some DecimalSeconds (MkDecimalSeconds (digits_value a) Zero))) =
  and_intro
    ((a : List UInt8)
      → (b : List UInt8)
      → list_all
      UInt8
      duration_is_digit
      a
      → list_all
      UInt8
      duration_is_digit
      b
      → duration_nonempty
      (list_append UInt8 a b)
      → Equal
      (Option DecimalSeconds)
      (parse_duration (list_append UInt8 (duration_append_byte a duration_dot) b))
      (Some
        DecimalSeconds
        (MkDecimalSeconds (digits_value (list_append UInt8 a b)) (length UInt8 b))))
    ((a : List UInt8)
      → list_all
      UInt8
      duration_is_digit
      a
      → duration_nonempty
      a
      → Equal
      (Option DecimalSeconds)
      (parse_duration a)
      (Some DecimalSeconds (MkDecimalSeconds (digits_value a) Zero)))
    dotted_value
    integer_value

pub theorem duration_refuses_outside_grammar
      (t : List UInt8)
    : Equal Bool (is_some DecimalSeconds (parse_duration t)) (is_duration_text t) =
  J
    (λys _. Equal Bool (is_some DecimalSeconds (parse_duration ys)) (is_duration_text ys))
    (refuses_split (last_byte t))
    (rebuild_last t)
```

### Byte classes and scans

`digit_class` turns the digit premise into the class `DigitByte`, and
`digit_scan` takes one digit step with it. `scan_append` and
`number_scan_append` split a scan at a concatenation. `step_mode` says that
forgetting the values of a state commutes with a step, and `scan_mode` lifts
it to a whole scan.

```ken
fn number_mode (s : DurationState) : NumberMode =
  match s {
    WholePart acc seen ↦ WholeDigits seen;
    FractionPart acc k seen ↦ FractionDigits seen;
    SuffixRead u acc k ↦ NotNumber;
    Refused ↦ NotNumber
  }

theorem digit_class
      (b : UInt8) (digit : duration_is_digit b)
    : Equal DurationByte (duration_class b) DigitByte =
  J
    (λv _. Equal DurationByte (duration_class_with v (uint8_to_int b)) DigitByte)
    Proved
    (sym Bool (duration_digit_code (uint8_to_int b)) True digit)

theorem digit_scan
      (s : DurationState) (b : UInt8) (rest : List UInt8) (digit : duration_is_digit b)
    : Equal DurationState
        (duration_scan s (Cons UInt8 b rest))
        (duration_scan (duration_step s DigitByte b) rest) =
  cong
    DurationByte
    DurationState
    (duration_class b)
    DigitByte
    (λc. duration_scan (duration_step s c b) rest)
    (digit_class b digit)

theorem scan_append
      (s : DurationState) (xs : List UInt8) (ys : List UInt8)
    : Equal DurationState
        (duration_scan s (list_append UInt8 xs ys))
        (duration_scan (duration_scan s xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons b rest ↦ scan_append (duration_step s (duration_class b) b) rest ys
  }

theorem number_scan_append
      (m : NumberMode) (xs : List UInt8) (ys : List UInt8)
    : Equal NumberMode
        (number_scan m (list_append UInt8 xs ys))
        (number_scan (number_scan m xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons b rest ↦ number_scan_append (number_step m (duration_class b)) rest ys
  }

theorem suffix_mode
      (u : DurationUnit) (acc : Int) (k : Nat) (seen : Bool)
    : Equal NumberMode (number_mode (after_suffix seen u acc k)) NotNumber =
  match seen {
    True ↦ Proved;
    False ↦ Proved
  }

theorem step_mode_whole
      (acc : Int) (seen : Bool) (b : UInt8) (c : DurationByte)
    : Equal NumberMode
        (number_mode (duration_step (WholePart acc seen) c b))
        (number_step (WholeDigits seen) c) =
  match c {
    DigitByte ↦ Proved;
    DotByte ↦ Refl;
    SuffixByte u ↦ suffix_mode u acc Zero seen;
    OtherByte ↦ Proved
  }

theorem step_mode_fraction
      (acc : Int) (k : Nat) (seen : Bool) (b : UInt8) (c : DurationByte)
    : Equal NumberMode
        (number_mode (duration_step (FractionPart acc k seen) c b))
        (number_step (FractionDigits seen) c) =
  match c {
    DigitByte ↦ Proved;
    DotByte ↦ Proved;
    SuffixByte u ↦ suffix_mode u acc k seen;
    OtherByte ↦ Proved
  }

theorem step_mode
      (c : DurationByte) (b : UInt8) (s : DurationState)
    : Equal NumberMode (number_mode (duration_step s c b)) (number_step (number_mode s) c) =
  match s {
    WholePart acc seen ↦ step_mode_whole acc seen b c;
    FractionPart acc k seen ↦ step_mode_fraction acc k seen b c;
    SuffixRead u acc k ↦ Proved;
    Refused ↦ Proved
  }

theorem scan_mode
      (s : DurationState) (xs : List UInt8)
    : Equal NumberMode (number_mode (duration_scan s xs)) (number_scan (number_mode s) xs) =
  match xs {
    Nil ↦ Refl;
    Cons b rest ↦
      trans
        NumberMode
        (number_mode (duration_scan (duration_step s (duration_class b) b) rest))
        (number_scan (number_mode (duration_step s (duration_class b) b)) rest)
        (number_scan (number_step (number_mode s) (duration_class b)) rest)
        (scan_mode (duration_step s (duration_class b) b) rest)
        (cong
          NumberMode
          NumberMode
          (number_mode (duration_step s (duration_class b) b))
          (number_step (number_mode s) (duration_class b))
          (λm. number_scan m rest)
          (step_mode (duration_class b) b s))
  }

theorem number_state
      (t : List UInt8) (number : IsTrue (is_number_text t))
    : IsTrue (number_accepts (number_mode (duration_scan duration_start t))) =
  J
    (λm _. IsTrue (number_accepts m))
    number
    (sym
      NumberMode
      (number_mode (duration_scan duration_start t))
      (number_scan (WholeDigits False) t)
      (scan_mode duration_start t))
```

### Suffixes

`duration_scaled` applies a unit's scale to a result. `suffix_parse` rewrites
a parse of `t` followed by a suffix byte to the scaled parse of `t`, and
`scaled_suffix` reads the scaled pair from the parse of `t`.

```ken
fn duration_scaled (u : DurationUnit) (o : Option DecimalSeconds) : Option DecimalSeconds =
  match o {
    None ↦ None DecimalSeconds;
    Some d ↦
      match d {
        MkDecimalSeconds c k ↦ Some DecimalSeconds (MkDecimalSeconds (unit_scale u c) k)
      }
  }

theorem suffix_after_seen
      (u : DurationUnit) (b : UInt8) (acc : Int) (k : Nat) (seen : Bool)
    : IsTrue seen
      → Equal
        (Option DecimalSeconds)
        (duration_finish (after_suffix seen u acc k))
        (duration_scaled u (number_result seen acc k)) =
  match seen {
    True ↦ λh. Refl;
    False ↦ λh. absurd h
  }

theorem suffix_after_number
      (u : DurationUnit) (b : UInt8) (s : DurationState)
    : IsTrue (number_accepts (number_mode s))
      → Equal
        (Option DecimalSeconds)
        (duration_finish (duration_step s (SuffixByte u) b))
        (duration_scaled u (duration_finish s)) =
  match s {
    WholePart acc seen ↦ suffix_after_seen u b acc Zero seen;
    FractionPart acc k seen ↦ suffix_after_seen u b acc k seen;
    SuffixRead v acc k ↦ λh. absurd h;
    Refused ↦ λh. absurd h
  }

theorem scaled_seconds_value
      (d : DecimalSeconds)
    : Equal
        (Option DecimalSeconds)
        (duration_scaled UnitSeconds (Some DecimalSeconds d))
        (Some DecimalSeconds d) =
  match d {
    MkDecimalSeconds c k ↦ Refl
  }

theorem scaled_seconds
      (o : Option DecimalSeconds)
    : Equal (Option DecimalSeconds) (duration_scaled UnitSeconds o) o =
  match o {
    None ↦ Proved;
    Some d ↦ scaled_seconds_value d
  }

theorem suffix_parse
      (t : List UInt8)
      (b : UInt8)
      (u : DurationUnit)
      (suffix_class : Equal DurationByte (duration_class b) (SuffixByte u))
      (number : IsTrue (is_number_text t))
    : Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t b))
        (duration_scaled u (parse_duration t)) =
  trans
    (Option DecimalSeconds)
    (parse_duration (duration_append_byte t b))
    (duration_finish (duration_step (duration_scan duration_start t) (SuffixByte u) b))
    (duration_scaled u (parse_duration t))
    (cong
      DurationState
      (Option DecimalSeconds)
      (duration_scan duration_start (duration_append_byte t b))
      (duration_step (duration_scan duration_start t) (SuffixByte u) b)
      duration_finish
      (trans
        DurationState
        (duration_scan duration_start (duration_append_byte t b))
        (duration_step (duration_scan duration_start t) (duration_class b) b)
        (duration_step (duration_scan duration_start t) (SuffixByte u) b)
        (scan_append duration_start t (Cons UInt8 b (Nil UInt8)))
        (cong
          DurationByte
          DurationState
          (duration_class b)
          (SuffixByte u)
          (λc. duration_step (duration_scan duration_start t) c b)
          suffix_class)))
    (suffix_after_number u b (duration_scan duration_start t) (number_state t number))

theorem scaled_suffix
      (t : List UInt8)
      (b : UInt8)
      (u : DurationUnit)
      (c : Int)
      (k : Nat)
      (suffix_class : Equal DurationByte (duration_class b) (SuffixByte u))
      (number : IsTrue (is_number_text t))
      (seconds : Equal
        (Option DecimalSeconds)
        (parse_duration t)
        (Some DecimalSeconds (MkDecimalSeconds c k)))
    : Equal
        (Option DecimalSeconds)
        (parse_duration (duration_append_byte t b))
        (Some DecimalSeconds (MkDecimalSeconds (unit_scale u c) k)) =
  trans
    (Option DecimalSeconds)
    (parse_duration (duration_append_byte t b))
    (duration_scaled u (parse_duration t))
    (Some DecimalSeconds (MkDecimalSeconds (unit_scale u c) k))
    (suffix_parse t b u suffix_class number)
    (cong
      (Option DecimalSeconds)
      (Option DecimalSeconds)
      (parse_duration t)
      (Some DecimalSeconds (MkDecimalSeconds c k))
      (duration_scaled u)
      seconds)
```

### Decimal values

`digit_count k xs` is `k` plus the length of `xs`, counted the way the reader
counts fraction digits. A dotted operand with no digit before the dot is
`fraction_only_value`; with one, `dotted_after_digits` reads both sides.

```ken
fn digit_count (k : Nat) (xs : List UInt8) : Nat =
  match xs {
    Nil ↦ k;
    Cons b rest ↦ digit_count (Suc k) rest
  }

theorem whole_digits
      (acc : Int) (xs : List UInt8)
    : list_all UInt8 duration_is_digit xs
      → Equal DurationState
        (duration_scan (WholePart acc True) xs)
        (WholePart (digits_from acc xs) True) =
  match xs {
    Nil ↦ λdigits. Refl;
    Cons b rest ↦
      λdigits.
        elim_trunc
          (Equal
            DurationState
            (duration_scan (WholePart acc True) (Cons UInt8 b rest))
            (WholePart (digits_from acc (Cons UInt8 b rest)) True))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  DurationState
                  (duration_scan (WholePart acc True) (Cons UInt8 b rest))
                  (duration_scan (WholePart (duration_shift acc b) True) rest)
                  (WholePart (digits_from (duration_shift acc b) rest) True)
                  (digit_scan (WholePart acc True) b rest first)
                  (whole_digits (duration_shift acc b) rest others)
            })
          digits
  }

theorem fraction_digits
      (acc : Int) (k : Nat) (xs : List UInt8)
    : list_all UInt8 duration_is_digit xs
      → Equal DurationState
        (duration_scan (FractionPart acc k True) xs)
        (FractionPart (digits_from acc xs) (digit_count k xs) True) =
  match xs {
    Nil ↦ λdigits. Refl;
    Cons b rest ↦
      λdigits.
        elim_trunc
          (Equal
            DurationState
            (duration_scan (FractionPart acc k True) (Cons UInt8 b rest))
            (FractionPart
              (digits_from acc (Cons UInt8 b rest))
              (digit_count k (Cons UInt8 b rest))
              True))
          (λpair.
            match pair {
              Both first others ↦
                trans
                  DurationState
                  (duration_scan (FractionPart acc k True) (Cons UInt8 b rest))
                  (duration_scan (FractionPart (duration_shift acc b) (Suc k) True) rest)
                  (FractionPart
                    (digits_from (duration_shift acc b) rest)
                    (digit_count (Suc k) rest)
                    True)
                  (digit_scan (FractionPart acc k True) b rest first)
                  (fraction_digits (duration_shift acc b) (Suc k) rest others)
            })
          digits
  }

theorem count_suc
      (k : Nat) (xs : List UInt8)
    : Equal Nat (digit_count (Suc k) xs) (Suc (digit_count k xs)) =
  match xs {
    Nil ↦ Refl;
    Cons b rest ↦ count_suc (Suc k) rest
  }

theorem count_length (xs : List UInt8) : Equal Nat (digit_count Zero xs) (length UInt8 xs) =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      trans
        Nat
        (digit_count (Suc Zero) rest)
        (Suc (digit_count Zero rest))
        (Suc (length UInt8 rest))
        (count_suc Zero rest)
        (cong Nat Nat (digit_count Zero rest) (length UInt8 rest) Suc (count_length rest))
  }

theorem digits_append
      (acc : Int) (xs : List UInt8) (ys : List UInt8)
    : Equal Int
        (digits_from acc (list_append UInt8 xs ys))
        (digits_from (digits_from acc xs) ys) =
  match xs {
    Nil ↦ Refl;
    Cons b rest ↦ digits_append (duration_shift acc b) rest ys
  }

theorem finished_fraction
      (acc : Int) (k : Nat) (n : Nat) (count : Equal Nat k n)
    : Equal
        (Option DecimalSeconds)
        (duration_finish (FractionPart acc k True))
        (Some DecimalSeconds (MkDecimalSeconds acc n)) =
  cong Nat (Option DecimalSeconds) k n (λj. Some DecimalSeconds (MkDecimalSeconds acc j)) count

theorem integer_value
      (a : List UInt8)
    : list_all UInt8 duration_is_digit a
      → duration_nonempty a
      → Equal
        (Option DecimalSeconds)
        (parse_duration a)
        (Some DecimalSeconds (MkDecimalSeconds (digits_value a) Zero)) =
  match a {
    Nil ↦ λdigits. λnonempty. absurd nonempty;
    Cons b rest ↦
      λdigits.
        λnonempty.
          elim_trunc
            (Equal
              (Option DecimalSeconds)
              (parse_duration (Cons UInt8 b rest))
              (Some DecimalSeconds (MkDecimalSeconds (digits_value (Cons UInt8 b rest)) Zero)))
            (λpair.
              match pair {
                Both first others ↦
                  cong
                    DurationState
                    (Option DecimalSeconds)
                    (duration_scan duration_start (Cons UInt8 b rest))
                    (WholePart (digits_value (Cons UInt8 b rest)) True)
                    duration_finish
                    (trans
                      DurationState
                      (duration_scan duration_start (Cons UInt8 b rest))
                      (duration_scan (WholePart (duration_shift (0 : Int) b) True) rest)
                      (WholePart (digits_from (duration_shift (0 : Int) b) rest) True)
                      (digit_scan duration_start b rest first)
                      (whole_digits (duration_shift (0 : Int) b) rest others))
              })
            digits
  }

theorem dotted_after_digits
      (acc : Int)
      (a : List UInt8)
      (b : List UInt8)
      (digits_a : list_all UInt8 duration_is_digit a)
      (digits_b : list_all UInt8 duration_is_digit b)
    : Equal DurationState
        (duration_scan
          (WholePart acc True)
          (list_append UInt8 (duration_append_byte a duration_dot) b))
        (FractionPart (digits_from (digits_from acc a) b) (digit_count Zero b) True) =
  trans
    DurationState
    (duration_scan
      (WholePart acc True)
      (list_append UInt8 (duration_append_byte a duration_dot) b))
    (duration_scan (duration_scan (WholePart acc True) (duration_append_byte a duration_dot)) b)
    (FractionPart (digits_from (digits_from acc a) b) (digit_count Zero b) True)
    (scan_append (WholePart acc True) (duration_append_byte a duration_dot) b)
    (trans
      DurationState
      (duration_scan
        (duration_scan (WholePart acc True) (duration_append_byte a duration_dot))
        b)
      (duration_scan (FractionPart (digits_from acc a) Zero True) b)
      (FractionPart (digits_from (digits_from acc a) b) (digit_count Zero b) True)
      (cong
        DurationState
        DurationState
        (duration_scan (WholePart acc True) (duration_append_byte a duration_dot))
        (FractionPart (digits_from acc a) Zero True)
        (λs. duration_scan s b)
        (trans
          DurationState
          (duration_scan (WholePart acc True) (duration_append_byte a duration_dot))
          (duration_scan
            (duration_scan (WholePart acc True) a)
            (Cons UInt8 duration_dot (Nil UInt8)))
          (FractionPart (digits_from acc a) Zero True)
          (scan_append (WholePart acc True) a (Cons UInt8 duration_dot (Nil UInt8)))
          (cong
            DurationState
            DurationState
            (duration_scan (WholePart acc True) a)
            (WholePart (digits_from acc a) True)
            (λs. duration_scan s (Cons UInt8 duration_dot (Nil UInt8)))
            (whole_digits acc a digits_a))))
      (fraction_digits (digits_from acc a) Zero b digits_b))

theorem fraction_only_value
      (b : List UInt8)
    : list_all UInt8 duration_is_digit (Nil UInt8)
      → list_all UInt8 duration_is_digit b
      → duration_nonempty (list_append UInt8 (Nil UInt8) b)
      → Equal
        (Option DecimalSeconds)
        (parse_duration (list_append UInt8 (duration_append_byte (Nil UInt8) duration_dot) b))
        (Some
          DecimalSeconds
          (MkDecimalSeconds
            (digits_value (list_append UInt8 (Nil UInt8) b))
            (length UInt8 b))) =
  match b {
    Nil ↦ λdigits_a. λdigits_b. λnonempty. absurd nonempty;
    Cons y rest ↦
      λdigits_a.
        λdigits_b.
          λnonempty.
            elim_trunc
              (Equal
                (Option DecimalSeconds)
                (parse_duration
                  (list_append
                    UInt8
                    (duration_append_byte (Nil UInt8) duration_dot)
                    (Cons UInt8 y rest)))
                (Some
                  DecimalSeconds
                  (MkDecimalSeconds
                    (digits_value (Cons UInt8 y rest))
                    (length UInt8 (Cons UInt8 y rest)))))
              (λpair.
                match pair {
                  Both first others ↦
                    trans
                      (Option DecimalSeconds)
                      (parse_duration (Cons UInt8 duration_dot (Cons UInt8 y rest)))
                      (duration_finish
                        (FractionPart
                          (digits_value (Cons UInt8 y rest))
                          (digit_count (Suc Zero) rest)
                          True))
                      (Some
                        DecimalSeconds
                        (MkDecimalSeconds
                          (digits_value (Cons UInt8 y rest))
                          (length UInt8 (Cons UInt8 y rest))))
                      (cong
                        DurationState
                        (Option DecimalSeconds)
                        (duration_scan
                          duration_start
                          (Cons UInt8 duration_dot (Cons UInt8 y rest)))
                        (FractionPart
                          (digits_value (Cons UInt8 y rest))
                          (digit_count (Suc Zero) rest)
                          True)
                        duration_finish
                        (trans
                          DurationState
                          (duration_scan
                            (FractionPart (0 : Int) Zero False)
                            (Cons UInt8 y rest))
                          (duration_scan
                            (FractionPart (duration_shift (0 : Int) y) (Suc Zero) True)
                            rest)
                          (FractionPart
                            (digits_from (duration_shift (0 : Int) y) rest)
                            (digit_count (Suc Zero) rest)
                            True)
                          (digit_scan (FractionPart (0 : Int) Zero False) y rest first)
                          (fraction_digits
                            (duration_shift (0 : Int) y)
                            (Suc Zero)
                            rest
                            others)))
                      (finished_fraction
                        (digits_value (Cons UInt8 y rest))
                        (digit_count (Suc Zero) rest)
                        (Suc (length UInt8 rest))
                        (trans
                          Nat
                          (digit_count (Suc Zero) rest)
                          (Suc (digit_count Zero rest))
                          (Suc (length UInt8 rest))
                          (count_suc Zero rest)
                          (cong
                            Nat
                            Nat
                            (digit_count Zero rest)
                            (length UInt8 rest)
                            Suc
                            (count_length rest))))
                })
              digits_b
  }

theorem dotted_value
      (a : List UInt8) (b : List UInt8)
    : list_all UInt8 duration_is_digit a
      → list_all UInt8 duration_is_digit b
      → duration_nonempty (list_append UInt8 a b)
      → Equal
        (Option DecimalSeconds)
        (parse_duration (list_append UInt8 (duration_append_byte a duration_dot) b))
        (Some
          DecimalSeconds
          (MkDecimalSeconds (digits_value (list_append UInt8 a b)) (length UInt8 b))) =
  match a {
    Nil ↦ fraction_only_value b;
    Cons x rest ↦
      λdigits_a.
        λdigits_b.
          λnonempty.
            elim_trunc
              (Equal
                (Option DecimalSeconds)
                (parse_duration
                  (list_append UInt8 (duration_append_byte (Cons UInt8 x rest) duration_dot) b))
                (Some
                  DecimalSeconds
                  (MkDecimalSeconds
                    (digits_value (list_append UInt8 (Cons UInt8 x rest) b))
                    (length UInt8 b))))
              (λpair.
                match pair {
                  Both first others ↦
                    trans
                      (Option DecimalSeconds)
                      (parse_duration
                        (list_append
                          UInt8
                          (duration_append_byte (Cons UInt8 x rest) duration_dot)
                          b))
                      (duration_finish
                        (FractionPart
                          (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                          (digit_count Zero b)
                          True))
                      (Some
                        DecimalSeconds
                        (MkDecimalSeconds
                          (digits_value (list_append UInt8 (Cons UInt8 x rest) b))
                          (length UInt8 b)))
                      (cong
                        DurationState
                        (Option DecimalSeconds)
                        (duration_scan
                          duration_start
                          (list_append
                            UInt8
                            (duration_append_byte (Cons UInt8 x rest) duration_dot)
                            b))
                        (FractionPart
                          (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                          (digit_count Zero b)
                          True)
                        duration_finish
                        (trans
                          DurationState
                          (duration_scan
                            duration_start
                            (Cons
                              UInt8
                              x
                              (list_append UInt8 (duration_append_byte rest duration_dot) b)))
                          (duration_scan
                            (WholePart (duration_shift (0 : Int) x) True)
                            (list_append UInt8 (duration_append_byte rest duration_dot) b))
                          (FractionPart
                            (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                            (digit_count Zero b)
                            True)
                          (digit_scan
                            duration_start
                            x
                            (list_append UInt8 (duration_append_byte rest duration_dot) b)
                            first)
                          (dotted_after_digits
                            (duration_shift (0 : Int) x)
                            rest
                            b
                            others
                            digits_b)))
                      (trans
                        (Option DecimalSeconds)
                        (duration_finish
                          (FractionPart
                            (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                            (digit_count Zero b)
                            True))
                        (Some
                          DecimalSeconds
                          (MkDecimalSeconds
                            (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                            (length UInt8 b)))
                        (Some
                          DecimalSeconds
                          (MkDecimalSeconds
                            (digits_value (list_append UInt8 (Cons UInt8 x rest) b))
                            (length UInt8 b)))
                        (finished_fraction
                          (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                          (digit_count Zero b)
                          (length UInt8 b)
                          (count_length b))
                        (cong
                          Int
                          (Option DecimalSeconds)
                          (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                          (digits_value (list_append UInt8 (Cons UInt8 x rest) b))
                          (λv. Some DecimalSeconds (MkDecimalSeconds v (length UInt8 b)))
                          (sym
                            Int
                            (digits_from
                              (duration_shift (0 : Int) x)
                              (list_append UInt8 rest b))
                            (digits_from (digits_from (duration_shift (0 : Int) x) rest) b)
                            (digits_append (duration_shift (0 : Int) x) rest b))))
                })
              digits_a
  }
```

### Refusal

`final_byte` is a case analysis over the four states and four byte classes.
`last_of_append` and `rebuild_last` move between an operand and its split at
the last byte, and `refuses_after` assembles the comparison for an operand
with a last byte.

```ken
theorem final_dot
      (acc : Int) (seen : Bool)
    : Equal Bool (is_some DecimalSeconds (number_result seen acc Zero)) (bool_or seen False) =
  match seen {
    True ↦ Proved;
    False ↦ Proved
  }

theorem final_suffix
      (u : DurationUnit) (acc : Int) (k : Nat) (seen : Bool)
    : Equal Bool (is_some DecimalSeconds (duration_finish (after_suffix seen u acc k))) seen =
  match seen {
    True ↦ Proved;
    False ↦ Proved
  }

theorem final_whole
      (acc : Int) (seen : Bool) (b : UInt8) (c : DurationByte)
    : Equal Bool
        (is_some DecimalSeconds (duration_finish (duration_step (WholePart acc seen) c b)))
        (bool_or
          (number_accepts (number_step (WholeDigits seen) c))
          (bool_and (is_suffix_class c) seen)) =
  match c {
    DigitByte ↦ Proved;
    DotByte ↦ final_dot acc seen;
    SuffixByte u ↦ final_suffix u acc Zero seen;
    OtherByte ↦ Proved
  }

theorem final_fraction
      (acc : Int) (k : Nat) (seen : Bool) (b : UInt8) (c : DurationByte)
    : Equal Bool
        (is_some DecimalSeconds (duration_finish (duration_step (FractionPart acc k seen) c b)))
        (bool_or
          (number_accepts (number_step (FractionDigits seen) c))
          (bool_and (is_suffix_class c) seen)) =
  match c {
    DigitByte ↦ Proved;
    DotByte ↦ Proved;
    SuffixByte u ↦ final_suffix u acc k seen;
    OtherByte ↦ Proved
  }

theorem final_refused
      (c : DurationByte)
    : Equal Bool False
        (bool_or
          (number_accepts (number_step NotNumber c))
          (bool_and (is_suffix_class c) False)) =
  match c {
    DigitByte ↦ Proved;
    DotByte ↦ Proved;
    SuffixByte u ↦ Proved;
    OtherByte ↦ Proved
  }

theorem final_byte
      (c : DurationByte) (b : UInt8) (s : DurationState)
    : Equal Bool
        (is_some DecimalSeconds (duration_finish (duration_step s c b)))
        (bool_or
          (number_accepts (number_step (number_mode s) c))
          (bool_and (is_suffix_class c) (number_accepts (number_mode s)))) =
  match s {
    WholePart acc seen ↦ final_whole acc seen b c;
    FractionPart acc k seen ↦ final_fraction acc k seen b c;
    SuffixRead u acc k ↦ final_refused c;
    Refused ↦ final_refused c
  }

fn rebuild_split (split : LastByte) : List UInt8 =
  match split {
    NoLastByte ↦ Nil UInt8;
    LastByteAfter prefix last ↦ duration_append_byte prefix last
  }

theorem last_of_append
      (prefix : List UInt8) (last : UInt8)
    : Equal LastByte
        (last_byte (duration_append_byte prefix last))
        (LastByteAfter prefix last) =
  match prefix {
    Nil ↦ Refl;
    Cons b rest ↦
      cong
        LastByte
        LastByte
        (last_byte (duration_append_byte rest last))
        (LastByteAfter rest last)
        (λsplit. last_byte_onto b split)
        (last_of_append rest last)
  }

theorem rebuild_onto
      (b : UInt8) (split : LastByte)
    : Equal
        (List UInt8)
        (rebuild_split (last_byte_onto b split))
        (Cons UInt8 b (rebuild_split split)) =
  match split {
    NoLastByte ↦ Refl;
    LastByteAfter prefix last ↦ Refl
  }

theorem rebuild_last (xs : List UInt8) : Equal (List UInt8) (rebuild_split (last_byte xs)) xs =
  match xs {
    Nil ↦ Proved;
    Cons b rest ↦
      trans
        (List UInt8)
        (rebuild_split (last_byte_onto b (last_byte rest)))
        (Cons UInt8 b (rebuild_split (last_byte rest)))
        (Cons UInt8 b rest)
        (rebuild_onto b (last_byte rest))
        (cong
          (List UInt8)
          (List UInt8)
          (rebuild_split (last_byte rest))
          rest
          (λys. Cons UInt8 b ys)
          (rebuild_last rest))
  }

fn final_verdict (m : NumberMode) (c : DurationByte) : Bool =
  bool_or (number_accepts (number_step m c)) (bool_and (is_suffix_class c) (number_accepts m))

theorem refuses_after
      (prefix : List UInt8) (last : UInt8)
    : Equal Bool
        (is_some DecimalSeconds (parse_duration (duration_append_byte prefix last)))
        (is_duration_text (duration_append_byte prefix last)) =
  trans
    Bool
    (is_some DecimalSeconds (parse_duration (duration_append_byte prefix last)))
    (final_verdict (number_scan (WholeDigits False) prefix) (duration_class last))
    (is_duration_text (duration_append_byte prefix last))
    (trans
      Bool
      (is_some DecimalSeconds (parse_duration (duration_append_byte prefix last)))
      (is_some
        DecimalSeconds
        (duration_finish
          (duration_step (duration_scan duration_start prefix) (duration_class last) last)))
      (final_verdict (number_scan (WholeDigits False) prefix) (duration_class last))
      (cong
        DurationState
        Bool
        (duration_scan duration_start (duration_append_byte prefix last))
        (duration_step (duration_scan duration_start prefix) (duration_class last) last)
        (λs. is_some DecimalSeconds (duration_finish s))
        (scan_append duration_start prefix (Cons UInt8 last (Nil UInt8))))
      (trans
        Bool
        (is_some
          DecimalSeconds
          (duration_finish
            (duration_step (duration_scan duration_start prefix) (duration_class last) last)))
        (final_verdict
          (number_mode (duration_scan duration_start prefix))
          (duration_class last))
        (final_verdict (number_scan (WholeDigits False) prefix) (duration_class last))
        (final_byte (duration_class last) last (duration_scan duration_start prefix))
        (cong
          NumberMode
          Bool
          (number_mode (duration_scan duration_start prefix))
          (number_scan (WholeDigits False) prefix)
          (λm. final_verdict m (duration_class last))
          (scan_mode duration_start prefix))))
    (sym
      Bool
      (is_duration_text (duration_append_byte prefix last))
      (final_verdict (number_scan (WholeDigits False) prefix) (duration_class last))
      (trans
        Bool
        (is_duration_text (duration_append_byte prefix last))
        (bool_or
          (number_accepts (number_scan (WholeDigits False) (duration_append_byte prefix last)))
          (suffixed_number (LastByteAfter prefix last)))
        (final_verdict (number_scan (WholeDigits False) prefix) (duration_class last))
        (cong
          LastByte
          Bool
          (last_byte (duration_append_byte prefix last))
          (LastByteAfter prefix last)
          (λsplit.
            bool_or
              (number_accepts
                (number_scan (WholeDigits False) (duration_append_byte prefix last)))
              (suffixed_number split))
          (last_of_append prefix last))
        (cong
          NumberMode
          Bool
          (number_scan (WholeDigits False) (duration_append_byte prefix last))
          (number_scan (number_scan (WholeDigits False) prefix) (Cons UInt8 last (Nil UInt8)))
          (λm. bool_or (number_accepts m) (suffixed_number (LastByteAfter prefix last)))
          (number_scan_append (WholeDigits False) prefix (Cons UInt8 last (Nil UInt8))))))

theorem refuses_split
      (split : LastByte)
    : Equal Bool
        (is_some DecimalSeconds (parse_duration (rebuild_split split)))
        (is_duration_text (rebuild_split split)) =
  match split {
    NoLastByte ↦ Proved;
    LastByteAfter prefix last ↦ refuses_after prefix last
  }
```

## Design notes

**One reader, a separate recognizer.** The parser is a single left fold whose
step takes the byte's class as an argument, so each byte costs one step and
one recursive call. The number recognizer is a second, smaller fold with no
values. Keeping them separate is what gives
`duration_refuses_outside_grammar` content: it compares two definitions, and
a reader that accepted a leading `+` or a lone `.` would disagree with the
recognizer on that operand.

**Classes, not codes.** Every byte test goes through `duration_class`, which
compares codes once. The proofs case-split on a class, never on an integer,
so they need no fact about the order of integer codes. The digit premise of
`duration_decimal_value` is the digit-range test, and `digit_class` turns it
into the class by rewriting the one Boolean that `duration_class` reads first.

**No normalization.** The parser keeps leading and trailing zeros in the
fraction, as §86 requires: `00.0010s` gives `MkDecimalSeconds 10 4`, and
`0.` gives `MkDecimalSeconds 0 0`.

**GNU divergences.** GNU coreutils also accepts `+0`, leading spaces,
exponents, hexadecimal and `inf`. §86 refuses them, and so does this parser.

## References

- [Duration text](../../../../spec/50-stdlib/86-duration-text.md), spec §86:
  the grammar, the result and the four Completion laws.

## Trust & derivation

1. **Spec.** Spec §86,
   [Duration text](../../../../spec/50-stdlib/86-duration-text.md).
2. **Public API.** `DecimalSeconds` and `MkDecimalSeconds`, `parse_duration`,
   and the theorems `duration_default_seconds`, `duration_suffix_scale`,
   `duration_decimal_value` and `duration_refuses_outside_grammar`. Every
   other declaration is private, including the helpers that §86 names as
   notation in the law statements.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Parse an operand | [The result](#the-result) |
   | Read the byte grammar | [Byte classes](#byte-classes) |
   | Follow the reader's states | [The reader](#the-reader) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8` or a case analysis on constructors. Byte classes use the
   primitives `uint8_to_int`, `leq_int` and `eq_int`, and values use
   `add_int`, `mul_int` and `sub_int`. The package uses `list_append` and
   `list_all` from `Data.Collections.Derived`; `length` from
   `Data.Collections.List`; `is_some` from `Data.Sums.Combinators`; `IsTrue`,
   `bool_and` and `bool_or` from `Core.Classes.LawfulClasses`; `And` and
   `and_intro` from `Core.Logic.Conjunction`; `Both` from `Core.Logic.And`;
   and `cong`, `sym` and `trans` from `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. The classes of the five byte
   constants follow by kernel computation of the primitives on literals; no
   proof uses a fact about an abstract byte's code beyond the digit premise.
6. **Proof families.** `duration_default_seconds` and `duration_suffix_scale`
   rest on `suffix_parse`, `scan_append`, `scan_mode` and
   `suffix_after_number`. `duration_decimal_value` rests on `whole_digits`,
   `fraction_digits`, `digits_append` and `count_length`.
   `duration_refuses_outside_grammar` rests on `final_byte`, `scan_mode`,
   `last_of_append` and `rebuild_last`.
7. **Consumers.** The coreutils `sleep` client.
8. **Validation.** A targeted elaborator test checks the trust identity set
   and the four laws at their stated types, evaluates the seed's rows, and
   runs mutation controls for a leading `+` and a lone `.`.
