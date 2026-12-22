# 92. UTC civil dates and times

`Data.Time.CivilDate` converts whole signed Unix seconds into UTC dates and
clock fields, and validated UTC fields back into Unix seconds. It is pure.
It does not read a wall clock, interpret a time zone, handle leap seconds,
parse date operands, or implement a formatting language.

## 1. Admitted UTC values

Unix second 0 is 1970-01-01 00:00:00 UTC. The proleptic Gregorian calendar
extends backward through year 0000. A year divisible by 4 is leap unless
divisible by 100 but not by 400. Thus 0000 and 2000 are leap; 1900 and 2100
are not. Month lengths in order are 31, 28 or 29, 31, 30, 31, 30, 31, 31,
30, 31, 30, 31. Every day has exactly 86400 seconds. Date fields are
one-based within a year and month; clock fields are zero-based. The ordinal
day within a year is one-based (Jan 1 is 1).

`utc_from_unix : Int → Result UtcRangeError UtcDateTime` accepts seconds
from −62167219200 through 253402300799 inclusive. The endpoints are
0000-01-01 00:00:00 and 9999-12-31 23:59:59. An earlier input returns
`Err BeforeCivilRange`; a later input returns `Err AfterCivilRange`. There
is no wrap, clamp, partial output, or alternate year width. The error is a
value, not a clock or host fault.

To split an accepted second `n`, let `s = n + 62167219200`. Divide `s` by
86400: the nonnegative quotient is the day offset from 0000-01-01 and the
remainder is the second within that day. Split that remainder by 3600, then
split the residual by 60. The resulting hour, minute and second recompose
as `3600·hour + 60·minute + second`. In particular Unix second −1 is the
last second of the preceding UTC day, not a negative within-day offset.

`utc_from_fields` takes six `Int` arguments in year, month, day, hour,
minute, second order and returns `Option UtcDateTime`. An out-of-range year,
month, day or clock field returns `None`; invalid Gregorian dates such as
2100-02-29 are refused, not normalized. `utc_to_unix : UtcDateTime → Int`
sums the day offset times 86400 and the second of the day, then subtracts
the epoch shift. It accepts only the package's checked UTC value.

[`wall_now`][clock] supplies an `Instant` with signed nanoseconds, not the
whole-second input to this package. If a client starts with a fractional
Unix time, flooring precedes this boundary: −1.5 seconds becomes −2. The
package does not consume fractions or implement the client's flooring.

## 2. Calendar and weekday views

The mathematical day API uses a nonnegative `BinNat` ordinal, with
0000-01-01 at zero. `date_of_day` selects a `CivilDay` and `civil_day_number`
ranks that date by summing the preceding month lengths and the zero-based
offset in the selected month. The ordinal functions express the calendar
law without a signed arithmetic dependency. They extend beyond year 9999;
only the two `UtcDateTime` input functions limit the year.

The calendar repeats in 400-year eras. Each has 97 leap years and 146097
days. The month at an ordinal is selected within its era. `civil_fields`
exposes `CivilYmd year month day`: `year` is a `BinNat`, and `month` and
`day` are one-based `Nat` fields. `civil_year` converts that binary year
to `Int`.

`civil_fields_next` is independent of ordinal conversion. It uses
`civil_leap`, which tests divisibility by 4, 100 and 400, and `month_days`,
which gives the twelve lengths in §1 (zero for a month outside 1–12).
It increments the day if it fits, otherwise returns day 1 of the next
month, or 1 January of the next year after December. It does not consult
the conversion layout or the ordinal rank. The zero-day and field-step
laws connect this rule to the fields returned by `date_of_day`.

`weekday_of_day` reads the ordinal modulo seven, with day zero Saturday.
`weekday_next` follows Saturday, Sunday, Monday, Tuesday, Wednesday,
Thursday, Friday, Saturday. This gives Thursday at Unix second 0.
The UTC result exposes a `CivilDay`, `CivilClock`, and `Weekday`; the
calendar projections include year, month, day of month, its month's length,
and ordinal day of year. The clock projections expose hour, minute and
second. These are not assertions about civil clocks outside UTC.

## 3. Renderings

The renderers consume `UtcDateTime` and return `Bytes`, with ASCII digits,
English three-letter month and weekday abbreviations, and no trailing LF.
Year has four digits; minutes, seconds and hours have two. The literals
`UTC`, `T`, and the UTC offset spellings below are fixed:

- `render_utc_default`: `Wdy Mon dd hh:mm:ss UTC yyyy`, with the day
  space-padded to two characters. For example `Thu Jan  1 00:00:00 UTC 1970`.
- `render_utc_iso_seconds`: `yyyy-mm-ddThh:mm:ss+00:00`, with a two-digit
  month and day. The offset is `+00:00`, not `Z`.
- `render_utc_rfc_email`: `Wdy, dd Mon yyyy hh:mm:ss +0000`, with a two-digit
  day and offset `+0000`.

For Unix second 951782400 the three outputs are respectively
`Tue Feb 29 00:00:00 UTC 2000`, `2000-02-29T00:00:00+00:00`, and
`Tue, 29 Feb 2000 00:00:00 +0000`. `utc_date_text` and `utc_clock_text`
are the `yyyy-mm-dd` and `hh:mm:ss` components. The email rendering is not
an HTTP `Date` header.

## 4. Completion laws

These are the package's checked completion laws. `bin_add n (BinOf PosOne)`
is day `n + 1`. The day and weekday laws quantify over every binary ordinal,
so in particular over every day and adjacent pair within 0000–9999. The
clock bound assumes a second of the day below 86400. The clock recomposition
law holds without the bound.

```ken ignore
pub theorem civil_fields_zero
    : Equal CivilFields
        (civil_fields (date_of_day BinZero))
        (CivilYmd BinZero (Suc Zero) (Suc Zero))

pub theorem civil_fields_step
      (n : BinNat)
    : Equal CivilFields
        (civil_fields (date_of_day (bin_add n (BinOf PosOne))))
        (civil_fields_next (civil_fields (date_of_day n)))

pub theorem civil_day_rank (n : BinNat) : Equal BinNat (civil_day_number (date_of_day n)) n

pub theorem civil_day_step
      (n : BinNat)
    : Equal CivilDay (date_of_day (bin_add n (BinOf PosOne))) (civil_day_next (date_of_day n))

pub theorem civil_date_valid (n : BinNat) : IsTrue (civil_day_valid (date_of_day n))

pub theorem civil_month_in_year
      (date : CivilDay)
    : IsTrue (leq_nat (civil_month date) civil_month_count)

pub theorem civil_day_in_month
      (n : BinNat)
    : IsTrue (leq_nat (civil_month_day (date_of_day n)) (civil_month_length (date_of_day n)))

pub theorem civil_clock_bounds
      (seconds : BinNat) (inside : IsTrue (clock_second_in_range seconds))
    : IsTrue (civil_clock_valid (clock_of_second_of_day seconds))

pub theorem civil_clock_recompose
      (seconds : BinNat)
    : Equal BinNat (second_of_day (clock_of_second_of_day seconds)) seconds

pub theorem civil_weekday_step
      (n : BinNat)
    : Equal Weekday
        (weekday_of_day (bin_add n (BinOf PosOne)))
        (weekday_next (weekday_of_day n))
```

- `civil_fields_zero` anchors the readable fields at 0000-01-01.
- `civil_fields_step` equates the fields at ordinal `n + 1` with the
  independent Gregorian successor of the fields at `n`. Together with
  the zero-day law, it fixes the fields for every binary ordinal,
  including common centuries, leap centuries and era carry.
- `civil_day_rank` lets the client recover the exact ordinal from a date.
- `civil_day_step` relates ordinal conversion to the structural successor
  on the layout. On its own it does not fix the Gregorian rule.
- `civil_date_valid` rules out a missing month or a day past its width;
  `civil_month_in_year` and `civil_day_in_month` give the corresponding
  bounds on the actual projections. Month and day are positive by their
  successor constructions; `civil_month_count` is twelve.
- `civil_clock_bounds` proves hour < 24 and minute and second < 60;
  `civil_clock_recompose` recovers the original offset rather than just a
  representable clock value.
- `civil_weekday_step` ties the weekday progression to the same ordinal.

The epoch and renderings are covered by the [executable seed][seed], which
compares the signed boundary and presentation against GNU `date` byte for
byte inside the admitted domain. The two just-outside rows are Ken refusals,
not GNU agreement claims. The completion theorems concern calendar, weekday
and clock arithmetic, not an abstract theorem about the opaque signed `Int`
bridge or about byte rendering.

[clock]: ../../catalog/packages/Capability/Time/WallClock.ken.md
[seed]: ../../conformance/stdlib/time/seed-civil-date.md
