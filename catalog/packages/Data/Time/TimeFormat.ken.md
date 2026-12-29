# The text of a time

`Data.Time.TimeFormat` writes a time in UTC as a format says, such as `%Y-%m-%d
%H:%M`. It knows the directives, flags and widths of GNU `date` in the C locale,
but for a few that it refuses by name.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`date +FORMAT` and `ls --time-style=+FORMAT` take the same formats. The calendar
is in [`Data.Time.CivilDate`](CivilDate.ken.md), and
[`Data.Text.PercentTemplate`](../Text/PercentTemplate.ken.md) splits a format.
This package is what lies between: it gives each directive its value and its
padding.

## Definition

`moment` takes a count of nanoseconds since 1970 apart, and `read_format` reads
a format once for any number of moments. `format_problems` has what is refused
in it. A format with a problem still has a text, but it is not the one that GNU
gives. So ask for the problems first.

```ken
import Capability.Parsing.Numeric (render_decimal)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_or)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (list_append, list_concat, map)

import Data.Numeric.Binary (BinNat, bin_to_int, int_to_bin)

import Data.Numeric.Nat.Arithmetic (mul, nat_to_int)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.PercentTemplate
  (MkPercentPrefix,
    PercentDirective,
    PercentLiteral,
    PercentPrefix,
    PercentSegment,
    PercentUnfinished,
    date_percent_dialect,
    percent_scan_lossless,
    percent_segment_octets,
    percent_segments_octets,
    scan_percent_template)

import Data.Text.Translate (byte_member, translate_bytes)

import Data.Time.CivilDate
  (CivilDay,
    CivilFields,
    CivilYmd,
    Friday,
    Monday,
    Saturday,
    Sunday,
    Thursday,
    Tuesday,
    Wednesday,
    Weekday,
    civil_fields,
    civil_ordinal_day,
    find_day,
    weekday_of_day)

-- A format, split into text and directives.
data Format = MkFormat (List PercentSegment)

export Format

pub fn read_format (text : Bytes) : Format =
  MkFormat (scan_percent_template date_percent_dialect text)

-- As `date` reads a format: `%-N` has as many digits as the clock can tell, which are nine.

pub fn read_date_format (text : Bytes) : Format =
  MkFormat
    (map
      PercentSegment
      PercentSegment
      with_resolution
      (scan_percent_template date_percent_dialect text))

fn with_resolution (segment : PercentSegment) : PercentSegment =
  match spelling segment {
    b"%-N" ↦
      PercentDirective
        (MkPercentPrefix (Nil UInt8) (Nil UInt8) (None (List UInt8)) (Nil UInt8))
        (78 : UInt8);
    _ ↦ segment
  }

pub fn format_moment (format : Format) (at : Moment) : Bytes =
  match format {
    MkFormat segments ↦ bytes_join (map PercentSegment Bytes (segment_text at) segments)
  }
```

### Days and moments

A moment is a day, the seconds since its midnight, and the nanoseconds after the
last of these. `div_int` rounds toward zero, so a time before 1970 needs a
division of its own.

The calendar's part is the slow one: it takes some milliseconds for each day in
an interpreted program. So a tool that writes many times can ask for each day
once, with `day_number` and `day_numbered`, and then for the moments in it.

```ken
-- The number of a day, counted from 1970-01-01, and what the calendar says of it.
data Day = MkDay Int CivilDay CivilFields Weekday

-- The seconds since midnight, and the nanoseconds.
data Moment = MkMoment Day Int Int

export Day, Moment

pub fn moment (nanos : Int) : Option Moment =
  match day_numbered (day_number nanos) {
    None ↦ None Moment;
    Some day ↦ Some Moment (moment_in day nanos)
  }

pub fn day_number (nanos : Int) : Int = whole_part nanos nanos_in_day

pub fn number_of (day : Day) : Int =
  match day {
    MkDay number _ _ _ ↦ number
  }

-- None outside the years 0000 to 9999.

pub fn day_numbered (number : Int) : Option Day =
  let since_year_0 : Int =
    add_int number 719528
  in
    match bool_and (leq_int 0 since_year_0) (leq_int since_year_0 3652424) {
      False ↦ None Day;
      True ↦
        let
          count : BinNat = int_to_bin twenty_four since_year_0;
          date : CivilDay = find_day count
        in
          Some Day (MkDay number date (civil_fields date) (weekday_of_day count))
    }

-- `nanos` has to lie in that day.

pub fn moment_in (day : Day) (nanos : Int) : Moment =
  let
    in_day : Int = sub_int nanos (mul_int (day_number nanos) nanos_in_day);
    seconds : Int = div_int in_day billion
  in
    MkMoment day seconds (sub_int in_day (mul_int seconds billion))

fn whole_part (count : Int) (part : Int) : Int =
  match leq_int 0 count {
    True ↦ div_int count part;
    False ↦ sub_int 0 (div_int (add_int (sub_int 0 count) (sub_int part 1)) part)
  }

const billion : Int = 1000000000

const nanos_in_day : Int = 86400000000000

const twenty_four : Nat =
  mul (mul three (Suc (Suc Zero))) (mul (Suc (Suc Zero)) (Suc (Suc Zero)))

fn day_of (at : Moment) : Day =
  match at {
    MkMoment day _ _ ↦ day
  }

fn fields_of (at : Moment) : CivilFields =
  match day_of at {
    MkDay _ _ fields _ ↦ fields
  }

fn second_of (at : Moment) : Int =
  match at {
    MkMoment _ seconds _ ↦ seconds
  }
```

### Segments

A segment of a format is text, a directive, or an unfinished directive, such as
a `%` at the end. An unfinished directive prints as it was written, and so does
one with an unknown letter.

```ken
fn segment_text (at : Moment) (segment : PercentSegment) : Bytes =
  match segment {
    PercentLiteral octets ↦ list_to_bytes octets;
    PercentUnfinished prefix ↦ as_written (style_of prefix) (spelling segment);
    PercentDirective prefix letter ↦
      directive_text at (style_of prefix) (colons_of prefix) letter (spelling segment)
  }

fn spelling (segment : PercentSegment) : Bytes = list_to_bytes (percent_segment_octets segment)

fn as_written (style : Style) (written : Bytes) : Bytes =
  text_field style (uppered (style_upper style) written)
```

### Refused directives

The ISO week date (`%G`, `%g`, `%V`), the week numbers `%U` and `%W`, the
quarter `%q`, the flag `+`, and the modifiers `E` and `O` are not supported. GNU
gives each a meaning, so printing one as an unknown directive would be wrong
output. A width over 1048576 is refused too, unless the flag `-` makes it
unused. There is one message for each refused directive.

```ken
pub fn format_problems (format : Format) : List Bytes =
  match format {
    MkFormat segments ↦ refusals segments
  }

fn refusals (segments : List PercentSegment) : List Bytes =
  match segments {
    Nil ↦ Nil Bytes;
    Cons first rest ↦
      match refusal first {
        None ↦ refusals rest;
        Some problem ↦ Cons Bytes problem (refusals rest)
      }
  }

fn refusal (segment : PercentSegment) : Option Bytes =
  match segment {
    PercentLiteral _ ↦ None Bytes;
    PercentUnfinished prefix ↦ prefix_refusal prefix (spelling segment);
    PercentDirective prefix letter ↦
      match byte_member (bytes_to_list b"GgVUWq") letter {
        True ↦ unsupported (spelling segment);
        False ↦ prefix_refusal prefix (spelling segment)
      }
  }

fn prefix_refusal (prefix : PercentPrefix) (written : Bytes) : Option Bytes =
  match prefix {
    MkPercentPrefix flags _ _ modifiers ↦
      match bool_or
        (byte_member flags (43 : UInt8))
        (bool_or (byte_member modifiers (69 : UInt8)) (byte_member modifiers (79 : UInt8))) {
        True ↦ unsupported written;
        False ↦
          match too_wide (style_of prefix) {
            True ↦
              Some
                Bytes
                (bytes_concat b"field too wide in directive " (quote_operand_bytes written));
            False ↦ None Bytes
          }
      }
  }

fn unsupported (written : Bytes) : Option Bytes =
  Some Bytes (bytes_concat b"unsupported directive " (quote_operand_bytes written))

fn too_wide (style : Style) : Bool =
  match style {
    MkStyle fill width _ _ ↦
      match fill {
        NoFill ↦ False;
        OwnFill ↦ wider_than_limit width;
        Spaces ↦ wider_than_limit width;
        Zeros ↦ wider_than_limit width
      }
  }

fn wider_than_limit (width : Option Int) : Bool =
  match width {
    None ↦ False;
    Some places ↦ leq_int 1048577 places
  }
```

### Flags and widths

Of the flags `-`, `_` and `0`, which choose the padding, the last one counts.
`^` and `#` change the case of some directives. A width replaces the
directive's own, even a larger one: `%1H` prints `1` where `%H` prints `01`.

```ken
-- The directive's own padding, none, spaces or zeros.
data Fill = OwnFill | NoFill | Spaces | Zeros

-- The padding, the width, and whether `^` and `#` were given.
data Style = MkStyle Fill (Option Int) Bool Bool

const plain : Style = MkStyle OwnFill (None Int) False False

fn style_of (prefix : PercentPrefix) : Style =
  match prefix {
    MkPercentPrefix flags width _ _ ↦
      MkStyle
        (fill_of OwnFill flags)
        (width_of width)
        (byte_member flags (94 : UInt8))
        (byte_member flags (35 : UInt8))
  }

fn fill_of (earlier : Fill) (flags : List UInt8) : Fill =
  match flags {
    Nil ↦ earlier;
    Cons flag rest ↦
      match flag {
        45 ↦ fill_of NoFill rest;
        95 ↦ fill_of Spaces rest;
        48 ↦ fill_of Zeros rest;
        _ ↦ fill_of earlier rest
      }
  }

fn width_of (digits : List UInt8) : Option Int =
  match digits {
    Nil ↦ None Int;
    Cons _ _ ↦ Some Int (width_value (0 : Int) digits)
  }

fn width_value (seen : Int) (digits : List UInt8) : Int =
  match digits {
    Nil ↦ seen;
    Cons c rest ↦ width_value (add_int (mul_int seen 10) (sub_int (uint8_to_int c) 48)) rest
  }

fn style_fill (style : Style) : Fill =
  match style {
    MkStyle fill _ _ _ ↦ fill
  }

fn style_upper (style : Style) : Bool =
  match style {
    MkStyle _ _ upper _ ↦ upper
  }

fn style_swap (style : Style) : Bool =
  match style {
    MkStyle _ _ _ swap ↦ swap
  }

fn width_or (style : Style) (own : Int) : Int =
  match style {
    MkStyle _ width _ _ ↦
      match width {
        None ↦ own;
        Some places ↦ places
      }
  }

fn colons_of (prefix : PercentPrefix) : List UInt8 =
  match prefix {
    MkPercentPrefix _ _ _ modifiers ↦ modifiers
  }
```

Text is padded on the left to the width, with spaces, or with zeros under
`0`. A number has its own width and padding. Zeros go between its sign and
its digits, spaces before the sign, and the width counts the sign and any
suffix, such as the minutes of `%:z`.

```ken
fn text_field (style : Style) (text : Bytes) : Bytes =
  let missing : Int =
    sub_int (width_or style 0) (bytes_length text)
  in
    match style_fill style {
      NoFill ↦ text;
      Zeros ↦ bytes_concat (copies b"0" missing) text;
      Spaces ↦ bytes_concat (copies b" " missing) text;
      OwnFill ↦ bytes_concat (copies b" " missing) text
    }

fn number_field
      (style : Style)
      (own_fill : Fill)
      (own_width : Int)
      (sign : Bytes)
      (value : Int)
      (suffix : Bytes)
    : Bytes =
  let
    digits : Bytes = bytes_concat (decimal value) suffix;
    missing : Int =
      sub_int (width_or style own_width) (add_int (bytes_length sign) (bytes_length digits))
  in
    match fill_or (style_fill style) own_fill {
      Zeros ↦ bytes_concat sign (bytes_concat (copies b"0" missing) digits);
      Spaces ↦ bytes_concat (copies b" " missing) (bytes_concat sign digits);
      NoFill ↦ bytes_concat sign digits;
      OwnFill ↦ bytes_concat sign digits
    }

fn fill_or (fill : Fill) (own : Fill) : Fill =
  match fill {
    OwnFill ↦ own;
    NoFill ↦ NoFill;
    Spaces ↦ Spaces;
    Zeros ↦ Zeros
  }

-- `value` is never negative here.
fn decimal (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))

-- `count` copies of `text`, or none if `count` is not positive. Each level
-- doubles the text, so 21 levels cover every accepted width.
fn copies (text : Bytes) (count : Int) : Bytes = doubled_copies copy_levels text count

fn doubled_copies (levels : Nat) (text : Bytes) (count : Int) : Bytes =
  match levels {
    Zero ↦ b"";
    Suc fewer ↦
      match leq_int count 0 {
        True ↦ b"";
        False ↦
          bytes_concat
            (match mod_int count 2 {
              0 ↦ b"";
              _ ↦ text
            })
            (doubled_copies fewer (bytes_concat text text) (div_int count 2))
      }
  }

const copy_levels : Nat = mul three (Suc (mul three (Suc (Suc Zero))))

const three : Nat = Suc (Suc (Suc Zero))
```

### Directives

```ken
fn directive_text
      (at : Moment) (style : Style) (colons : List UInt8) (letter : UInt8) (written : Bytes)
    : Bytes =
  match letter {
    -- Dates
    67 ↦ two_digits style (div_int (year at) 100);
    121 ↦ two_digits style (mod_int (year at) 100);
    89 ↦ number_field style Zeros 4 b"" (year at) b"";
    109 ↦ two_digits style (month at);
    100 ↦ two_digits style (day at);
    101 ↦ number_field style Spaces 2 b"" (day at) b"";
    106 ↦ number_field style Zeros 3 b"" (day_of_year at) b"";
    117 ↦ number_field style Zeros 1 b"" (weekday_from_monday at) b"";
    119 ↦ number_field style Zeros 1 b"" (weekday_number at) b"";
    -- Times
    72 ↦ two_digits style (hour at);
    107 ↦ number_field style Spaces 2 b"" (hour at) b"";
    73 ↦ two_digits style (hour_of_twelve at);
    108 ↦ number_field style Spaces 2 b"" (hour_of_twelve at) b"";
    77 ↦ two_digits style (minute at);
    83 ↦ two_digits style (second at);
    115 ↦ unix_seconds style at;
    78 ↦ nanoseconds style at;
    122 ↦ offset style colons written;
    -- Names
    97 ↦ text_field style (uppered (either_case style) (shortened (weekday_name at)));
    65 ↦ text_field style (uppered (either_case style) (weekday_name at));
    98 ↦ text_field style (uppered (either_case style) (shortened (month_name at)));
    104 ↦ text_field style (uppered (either_case style) (shortened (month_name at)));
    66 ↦ text_field style (uppered (either_case style) (month_name at));
    112 ↦ text_field style (lowered (style_swap style) (half_of_day at));
    80 ↦ text_field style (lowered True (half_of_day at));
    90 ↦ text_field style (lowered (style_swap style) b"UTC");
    -- Several fields
    99 ↦ text_field style (uppered (style_upper style) (date_and_time at));
    68 ↦ text_field style (slashed_date (fill_only style) at);
    120 ↦ text_field style (slashed_date plain at);
    70 ↦ full_date style at;
    114 ↦ text_field style (twelve_hour_time at);
    82 ↦ text_field style (hour_and_minute at);
    84 ↦ text_field style (time_text at);
    88 ↦ text_field style (time_text at);
    -- Characters
    110 ↦ text_field style b"\n";
    116 ↦ text_field style b"\t";
    37 ↦ text_field style b"%";
    _ ↦ as_written style written
  }

fn two_digits (style : Style) (value : Int) : Bytes = number_field style Zeros 2 b"" value b""

fn unix_seconds (style : Style) (at : Moment) : Bytes =
  match day_of at {
    MkDay number _ _ _ ↦
      let seconds : Int =
        add_int (mul_int number 86400) (second_of at)
      in
        match leq_int 0 seconds {
          True ↦ number_field style Zeros 1 b"" seconds b"";
          False ↦ number_field style Zeros 1 b"-" (sub_int 0 seconds) b""
        }
  }
```

`%z` is the offset of the zone, always zero here. One colon adds the minutes,
two add the seconds, and three print the shortest exact form. More are an
unknown directive.

```ken
fn offset (style : Style) (colons : List UInt8) (written : Bytes) : Bytes =
  match list_to_bytes colons {
    b"" ↦ number_field style Zeros 5 b"+" 0 b"";
    b":" ↦ number_field style Zeros 6 b"+" 0 b":00";
    b"::" ↦ number_field style Zeros 9 b"+" 0 b":00:00";
    b":::" ↦ number_field style Zeros 3 b"+" 0 b"";
    _ ↦ as_written style written
  }
```

`%N` is a fraction, so it is cut and padded on the right. A width keeps that
many digits, and a width over nine adds zeros. `_` turns the zeros at the end
into spaces, and `-` drops them.

```ken
fn nanoseconds (style : Style) (at : Moment) : Bytes =
  let
    digits : Bytes = number_field plain Zeros 9 b"" (nanos_of at) b"";
    places : Int = width_or style 9;
    kept : List UInt8 = first_octets places (bytes_to_list digits);
    short : Bytes = list_to_bytes (without_end_zeros kept)
  in
    match style_fill style {
      NoFill ↦ short;
      Spaces ↦ bytes_concat short (copies b" " (sub_int places (bytes_length short)));
      Zeros ↦ with_zeros kept (sub_int places 9);
      OwnFill ↦ with_zeros kept (sub_int places 9)
    }

fn with_zeros (digits : List UInt8) (count : Int) : Bytes =
  bytes_concat (list_to_bytes digits) (copies b"0" count)

fn nanos_of (at : Moment) : Int =
  match at {
    MkMoment _ _ nanos ↦ nanos
  }

fn first_octets (count : Int) (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match leq_int count 0 {
        True ↦ Nil UInt8;
        False ↦ Cons UInt8 c (first_octets (sub_int count 1) rest)
      }
  }

-- Drops the zeros at the end but keeps the first digit.
fn without_end_zeros (digits : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ Nil UInt8;
    Cons first rest ↦ Cons UInt8 first (without_zeros rest)
  }

fn without_zeros (digits : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match without_zeros rest {
        Cons d more ↦ Cons UInt8 c (Cons UInt8 d more);
        Nil ↦
          match c {
            48 ↦ Nil UInt8;
            _ ↦ Cons UInt8 c (Nil UInt8)
          }
      }
  }
```

The compound directives are padded as one text. The padding flags also reach
the year of `%D`, so `%-D` prints `02/03/5`, and the year of `%F`, whose width
is what the rest of the date leaves. `%c` prints the year without padding.

```ken
fn full_date (style : Style) (at : Moment) : Bytes =
  number_field
    style
    Zeros
    (match style_fill style {
      OwnFill ↦ 10;
      NoFill ↦ 0;
      Spaces ↦ 0;
      Zeros ↦ 0
    })
    b""
    (year at)
    (bytes_join
      (Cons Bytes b"-"
      (Cons Bytes (two_digits plain (month at))
      (Cons Bytes b"-"
      (Cons Bytes (two_digits plain (day at))
      (Nil Bytes))))))

fn slashed_date (year_style : Style) (at : Moment) : Bytes =
  bytes_join
    (Cons Bytes (two_digits plain (month at))
    (Cons Bytes b"/"
    (Cons Bytes (two_digits plain (day at))
    (Cons Bytes b"/"
    (Cons Bytes (two_digits year_style (mod_int (year at) 100))
    (Nil Bytes))))))

fn fill_only (style : Style) : Style = MkStyle (style_fill style) (None Int) False False

fn date_and_time (at : Moment) : Bytes =
  bytes_join
    (Cons Bytes (shortened (weekday_name at))
    (Cons Bytes b" "
    (Cons Bytes (shortened (month_name at))
    (Cons Bytes b" "
    (Cons Bytes (number_field plain Spaces 2 b"" (day at) b"")
    (Cons Bytes b" "
    (Cons Bytes (time_text at)
    (Cons Bytes b" "
    (Cons Bytes (decimal (year at))
    (Nil Bytes))))))))))

fn time_text (at : Moment) : Bytes =
  bytes_join
    (Cons Bytes (two_digits plain (hour at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (minute at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (second at))
    (Nil Bytes))))))

fn hour_and_minute (at : Moment) : Bytes =
  bytes_join
    (Cons Bytes (two_digits plain (hour at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (minute at))
    (Nil Bytes))))

fn twelve_hour_time (at : Moment) : Bytes =
  bytes_join
    (Cons Bytes (two_digits plain (hour_of_twelve at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (minute at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (second at))
    (Cons Bytes b" "
    (Cons Bytes (half_of_day at)
    (Nil Bytes))))))))
```

The fields of the date come from the calendar package as a `BinNat` and two
`Nat`s.

```ken
fn year (at : Moment) : Int =
  match fields_of at {
    CivilYmd found _ _ ↦ bin_to_int found
  }

fn month (at : Moment) : Int =
  match fields_of at {
    CivilYmd _ found _ ↦ nat_to_int found
  }

fn day (at : Moment) : Int =
  match fields_of at {
    CivilYmd _ _ found ↦ nat_to_int found
  }

fn day_of_year (at : Moment) : Int =
  match day_of at {
    MkDay _ date _ _ ↦ nat_to_int (civil_ordinal_day date)
  }

fn hour (at : Moment) : Int = div_int (second_of at) 3600

fn minute (at : Moment) : Int = mod_int (div_int (second_of at) 60) 60

fn second (at : Moment) : Int = mod_int (second_of at) 60

-- 12, 1, 2 and on to 11, twice a day.
fn hour_of_twelve (at : Moment) : Int = add_int (mod_int (add_int (hour at) 11) 12) 1

fn weekday_at (at : Moment) : Weekday =
  match day_of at {
    MkDay _ _ _ weekday ↦ weekday
  }

-- Sunday is 0.
fn weekday_number (at : Moment) : Int =
  match weekday_at at {
    Sunday ↦ 0;
    Monday ↦ 1;
    Tuesday ↦ 2;
    Wednesday ↦ 3;
    Thursday ↦ 4;
    Friday ↦ 5;
    Saturday ↦ 6
  }

-- Monday is 1 and Sunday is 7.
fn weekday_from_monday (at : Moment) : Int =
  add_int (mod_int (add_int (weekday_number at) 6) 7) 1
```

### Names

`^` puts a name in capitals. `#` does so for the names of days and months,
and puts `AM`, `PM` and `UTC` in small letters.

```ken
fn weekday_name (at : Moment) : Bytes =
  match weekday_at at {
    Sunday ↦ b"Sunday";
    Monday ↦ b"Monday";
    Tuesday ↦ b"Tuesday";
    Wednesday ↦ b"Wednesday";
    Thursday ↦ b"Thursday";
    Friday ↦ b"Friday";
    Saturday ↦ b"Saturday"
  }

fn month_name (at : Moment) : Bytes =
  match month at {
    1 ↦ b"January";
    2 ↦ b"February";
    3 ↦ b"March";
    4 ↦ b"April";
    5 ↦ b"May";
    6 ↦ b"June";
    7 ↦ b"July";
    8 ↦ b"August";
    9 ↦ b"September";
    10 ↦ b"October";
    11 ↦ b"November";
    _ ↦ b"December"
  }

fn half_of_day (at : Moment) : Bytes =
  match leq_int 12 (hour at) {
    True ↦ b"PM";
    False ↦ b"AM"
  }

-- The first three letters. Every name has at least three.
fn shortened (name : Bytes) : Bytes = list_to_bytes (first_octets 3 (bytes_to_list name))

fn either_case (style : Style) : Bool = bool_or (style_upper style) (style_swap style)

fn uppered (change : Bool) (text : Bytes) : Bytes =
  match change {
    False ↦ text;
    True ↦ translate_bytes small_letters capital_letters text
  }

fn lowered (change : Bool) (text : Bytes) : Bytes =
  match change {
    False ↦ text;
    True ↦ translate_bytes capital_letters small_letters text
  }

const small_letters : List UInt8 = bytes_to_list b"abcdefghijklmnopqrstuvwxyz"

const capital_letters : List UInt8 = bytes_to_list b"ABCDEFGHIJKLMNOPQRSTUVWXYZ"
```

## Using it

A tool reads the format of its user once, and stops if something in it is
refused.

```ken example
fn stamp (format : Bytes) (nanos : Int) : Result Bytes Bytes =
  let read : Format =
    read_format format
  in
    match format_problems read {
      Cons problem _ ↦ Err Bytes Bytes problem;
      Nil ↦
        match moment nanos {
          None ↦ Err Bytes Bytes b"the time is out of range";
          Some at ↦ Ok Bytes Bytes (format_moment read at)
        }
    }
```

## Laws & proofs

Text in a format is copied: a format that has no directive gives itself,
whatever the time is. The proof goes through the segments. Splitting loses
nothing, which is `percent_scan_lossless`, and joining them again adds nothing.

```ken
pub fn is_only_text (format : Format) : Bool =
  match format {
    MkFormat segments ↦ only_text segments
  }

fn only_text (segments : List PercentSegment) : Bool =
  match segments {
    Nil ↦ True;
    Cons first rest ↦
      match first {
        PercentLiteral _ ↦ only_text rest;
        PercentUnfinished _ ↦ False;
        PercentDirective _ _ ↦ False
      }
  }

pub proof copies_text for format_moment
      (text : Bytes) (at : Moment) (plain : IsTrue (is_only_text (read_format text)))
    : Equal Bytes (format_moment (read_format text) at) text =
  let
    segments : List PercentSegment = scan_percent_template date_percent_dialect text;
    parts : List Bytes = map PercentSegment Bytes (segment_text at) segments;
    whole : Bytes = bytes_join parts;
    octets : List UInt8 = percent_segments_octets segments
  in
    trans
      Bytes
      whole
      (list_to_bytes octets)
      text
      (trans
        Bytes
        whole
        (list_to_bytes (bytes_to_list whole))
        (list_to_bytes octets)
        (sym Bytes (list_to_bytes (bytes_to_list whole)) whole (bytes_list_roundtrip whole))
        (cong
          (List UInt8)
          Bytes
          (bytes_to_list whole)
          octets
          list_to_bytes
          (trans
            (List UInt8)
            (bytes_to_list whole)
            (list_concat UInt8 (map Bytes (List UInt8) bytes_to_list parts))
            octets
            (bytes_join::octets parts)
            (texts_are_kept at segments plain))))
      (percent_scan_lossless date_percent_dialect text)

theorem texts_are_kept
      (at : Moment) (segments : List PercentSegment)
    : IsTrue (only_text segments)
      → Equal
        (List UInt8)
        (list_concat
          UInt8
          (map
            Bytes
            (List UInt8)
            bytes_to_list
            (map PercentSegment Bytes (segment_text at) segments)))
        (percent_segments_octets segments) =
  match segments {
    Nil ↦ λ_. Proved;
    Cons first rest ↦
      match first {
        PercentUnfinished _ ↦ λimpossible. absurd impossible;
        PercentDirective _ _ ↦ λimpossible. absurd impossible;
        PercentLiteral octets ↦
          λplain.
            text_then
              octets
              (list_concat
                UInt8
                (map
                  Bytes
                  (List UInt8)
                  bytes_to_list
                  (map PercentSegment Bytes (segment_text at) rest)))
              (percent_segments_octets rest)
              (texts_are_kept at rest plain)
      }
  }

theorem text_then
      (octets : List UInt8)
      (found : List UInt8)
      (wanted : List UInt8)
      (same : Equal (List UInt8) found wanted)
    : Equal
        (List UInt8)
        (list_append UInt8 (bytes_to_list (list_to_bytes octets)) found)
        (list_append UInt8 octets wanted) =
  trans
    (List UInt8)
    (list_append UInt8 (bytes_to_list (list_to_bytes octets)) found)
    (list_append UInt8 octets found)
    (list_append UInt8 octets wanted)
    (cong
      (List UInt8)
      (List UInt8)
      (bytes_to_list (list_to_bytes octets))
      octets
      (λtaken. list_append UInt8 taken found)
      (list_bytes_roundtrip octets))
    (cong (List UInt8) (List UInt8) found wanted (list_append UInt8 octets) same)
```

## Design notes

**Only UTC.** A tool that shows local times has to say so itself if `TZ` names
another zone. `%z` and `%Z` always print UTC.

**The years 0000 to 9999.** They are the range of `utc_from_unix` too. `moment`
gives `None` for a time outside, and the tool decides what stands in its place.

**The time of day is counted here, not in the calendar package.** Its
`CivilClock` has the laws, but reading it takes four divisions of binary numbers
for each time.

**The names of the months are written here.** The calendar package has the
abbreviations of the weekdays only, and full names of neither.

**No law is about the value of a directive.** The date itself has the laws of
[`Data.Time.CivilDate`](CivilDate.ken.md). That `%H` writes the hour and not the
minute is shown by the tests, against recorded answers of GNU `date` and `ls`.

## References

- [Date conversion
  specifiers](https://www.gnu.org/software/coreutils/manual/html_node/Date-conversion-specifiers.html)
  and the pages after it, in the GNU coreutils manual.
- Recorded answers of GNU coreutils 9.7 were the source for flags, widths and
  case.

## Trust & derivation

All declarations are transparent checked terms. The package adds no postulate
and no primitive, so its `trusted_base()` delta is empty. The consumers are
`examples/date` and `examples/ls`.
