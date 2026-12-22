# UTC civil date and time seed

This seed exercises [§92][spec] through `Data.Time.CivilDate`. It supplies
whole Unix seconds to the package and prints one LF-terminated row per
observation. The three product renderers do not themselves emit LF. The
`fields` adapter uses the package's projections to observe the same date,
clock, weekday and ordinal day as GNU's `%F %T %a %j`; it is not a formatting
language implementation.

## Expected bytes

GNU rows are observations of coreutils `date` 9.7 on x86-64 with `LC_ALL=C`
and `TZ=UTC0`. Each invocation exited 0 with empty stderr. Spaces inside
code spans are literal; `\n` denotes LF. In particular the default
one-digit day is preceded by two spaces after the month; the email form
uses a leading zero. These observations do not generalize to other locales,
time zones or year ranges.

GNU `date -u -d @-1.5 '+%s %F %T'` prints
`-2 1969-12-31 23:59:58\n`. The row below uses the already floored integer
−2; the package does not parse fractions. GNU writes extended-year dates
just outside the domain (`-001-12-31` and `+10000-01-01` with `%F`). The two
refusal rows intentionally assert Ken behavior instead of GNU parity there.

| Row | Oracle | Exact bytes |
|---|---|---|
| `epoch/fields` | `date -u -d @0 '+%F %T %a %j'` | `1970-01-01 00:00:00 Thu 001\n` |
| `epoch/default` | `date -u -d @0` | `Thu Jan  1 00:00:00 UTC 1970\n` |
| `epoch/email` | `date -u -d @0 -R` | `Thu, 01 Jan 1970 00:00:00 +0000\n` |
| `before_epoch/fields` | `date -u -d @-1 '+%F %T %a %j'` | `1969-12-31 23:59:59 Wed 365\n` |
| `leap_day/fields` | `date -u -d @951782400 '+%F %T %a %j'` | `2000-02-29 00:00:00 Tue 060\n` |
| `leap_day/default` | `date -u -d @951782400` | `Tue Feb 29 00:00:00 UTC 2000\n` |
| `leap_day/iso` | `date -u -d @951782400 -Iseconds` | `2000-02-29T00:00:00+00:00\n` |
| `leap_day/email` | `date -u -d @951782400 -R` | `Tue, 29 Feb 2000 00:00:00 +0000\n` |
| `leap_day/inverse` | Ken-only inverse check | `951782400\n` |
| `leap_roll/fields` | `date -u -d @951868800 '+%F %T %a %j'` | `2000-03-01 00:00:00 Wed 061\n` |
| `century_edge/fields` | `date -u -d @4107542399 '+%F %T %a %j'` | `2100-02-28 23:59:59 Sun 059\n` |
| `common_century/fields` | `date -u -d @4107542400 '+%F %T %a %j'` | `2100-03-01 00:00:00 Mon 060\n` |
| `end_leap_year/fields` | `date -u -d @1735689599 '+%F %T %a %j'` | `2024-12-31 23:59:59 Tue 366\n` |
| `year_1900/fields` | `date -u -d @-2208988800 '+%F %T %a %j'` | `1900-01-01 00:00:00 Mon 001\n` |
| `min_year/fields` | `date -u -d @-62167219200 '+%F %T %a %j'` | `0000-01-01 00:00:00 Sat 001\n` |
| `min_year/iso` | `date -u -d @-62167219200 -Iseconds` | `0000-01-01T00:00:00+00:00\n` |
| `max_year/fields` | `date -u -d @253402300799 '+%F %T %a %j'` | `9999-12-31 23:59:59 Fri 365\n` |
| `before_range/before_range` | Ken-only range check | `BeforeCivilRange\n` |
| `after_range/after_range` | Ken-only range check | `AfterCivilRange\n` |
| `floor_already_done/fields` | `date -u -d @-2 '+%F %T %a %j'` | `1969-12-31 23:59:58 Wed 365\n` |
| `direct_inverse/inverse` | Ken-only fields → second | `0\n` |
| `refuse_century_leap/fields` | Ken-only invalid Gregorian date | `InvalidCivilFields\n` |

## Executable fixture

Extract the `ken` fence into one `.ken` file within the checkout so the CLI
can resolve catalog imports. Run `ken run` on that file and compare the
complete stdout to the concatenation of the rows, not just the exit status.
The adapter writes once to Console and performs no filesystem or clock
operation.


```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Data.Time.CivilDate
  (CivilDay,
    UtcDateTime,
    UtcRangeError,
    AfterCivilRange,
    BeforeCivilRange,
    civil_ordinal_day,
    render_utc_default,
    render_utc_iso_seconds,
    render_utc_rfc_email,
    utc_clock,
    utc_clock_text,
    utc_date,
    utc_date_text,
    utc_from_fields,
    utc_from_unix,
    utc_to_unix,
    utc_weekday,
    weekday_abbrev)

fn text (n : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal n))

fn as_int (n : Nat) : Int =
  match n {
    Zero ↦ 0;
    Suc j ↦ add_int 1 (as_int j)
  }

fn day_of_year (n : Nat) : Bytes =
  let
    i : Int = as_int n;
    s : Bytes = text i
  in
    match leq_int i 9 {
      True ↦ bytes_concat b"00" s;
      False ↦
        match leq_int i 99 {
          True ↦ bytes_concat b"0" s;
          False ↦ s
        }
    }

fn civil_row (utc : UtcDateTime) : Bytes =
  let d : CivilDay =
    utc_date utc
  in
    bytes_concat
      (utc_date_text d)
      (bytes_concat
        b" "
        (bytes_concat
          (utc_clock_text (utc_clock utc))
          (bytes_concat
            b" "
            (bytes_concat
              (weekday_abbrev (utc_weekday utc))
              (bytes_concat b" " (day_of_year (civil_ordinal_day d)))))))

fn inverse_row (utc : UtcDateTime) : Bytes =
  let seconds : Int =
    utc_to_unix utc
  in
    match leq_int 0 seconds {
      True ↦ text seconds;
      False ↦ bytes_concat b"-" (text (sub_int 0 seconds))
    }

fn lines (xs : List Bytes) : Bytes =
  match xs {
    Nil ↦ b"";
    Cons row rest ↦ bytes_concat row (bytes_concat b"\n" (lines rest))
  }

fn sample (n : Int) (render : UtcDateTime → Bytes) : Bytes =
  match utc_from_unix n {
    Err BeforeCivilRange ↦ b"BeforeCivilRange\n";
    Err AfterCivilRange ↦ b"AfterCivilRange\n";
    Ok utc ↦ render utc
  }

const epoch : Bytes =
  sample
    0
    (λutc.
      lines
        (Cons Bytes (civil_row utc)
        (Cons Bytes (render_utc_default utc)
        (Cons Bytes (render_utc_rfc_email utc)
        (Nil Bytes)))))

const before_epoch : Bytes =
  sample (sub_int 0 1) (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const leap_day : Bytes =
  sample
    951782400
    (λutc.
      lines
        (Cons Bytes (civil_row utc)
        (Cons Bytes (render_utc_default utc)
        (Cons Bytes (render_utc_iso_seconds utc)
        (Cons Bytes (render_utc_rfc_email utc)
        (Cons Bytes (inverse_row utc)
        (Nil Bytes)))))))

const leap_roll : Bytes =
  sample 951868800 (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const century_edge : Bytes =
  sample 4107542399 (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const common_century : Bytes =
  sample 4107542400 (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const end_leap_year : Bytes =
  sample 1735689599 (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const year_1900 : Bytes =
  sample (sub_int 0 2208988800) (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const min_year : Bytes =
  sample
    (sub_int 0 62167219200)
    (λutc.
      lines (Cons Bytes (civil_row utc) (Cons Bytes (render_utc_iso_seconds utc) (Nil Bytes))))

const max_year : Bytes =
  sample 253402300799 (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const before_range : Bytes = sample (sub_int 0 62167219201) (λutc. lines (Nil Bytes))

const after_range : Bytes = sample 253402300800 (λutc. lines (Nil Bytes))

const floor_already_done : Bytes =
  sample (sub_int 0 2) (λutc. lines (Cons Bytes (civil_row utc) (Nil Bytes)))

const direct_inverse : Bytes =
  match utc_from_fields 1970 1 1 0 0 0 {
    None ↦ b"unexpected-refusal\n";
    Some utc ↦ lines (Cons Bytes (inverse_row utc) (Nil Bytes))
  }

const refuse_century_leap : Bytes =
  match utc_from_fields 2100 2 29 0 0 0 {
    None ↦ b"InvalidCivilFields\n";
    Some utc ↦ b"unexpected-acceptance\n"
  }

const seed : Bytes =
  bytes_concat
    epoch
    (bytes_concat
      before_epoch
      (bytes_concat
        leap_day
        (bytes_concat
          leap_roll
          (bytes_concat
            century_edge
            (bytes_concat
              common_century
              (bytes_concat
                end_leap_year
                (bytes_concat
                  year_1900
                  (bytes_concat
                    min_year
                    (bytes_concat
                      max_year
                      (bytes_concat
                        before_range
                        (bytes_concat
                          after_range
                          (bytes_concat
                            floor_already_done
                            (bytes_concat direct_inverse refuse_century_leap)))))))))))))

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout seed))
    (λwritten.
      match written {
        Ok done ↦ host_pure APartial ExitCode ExitCode.Success;
        Err reason ↦ host_pure APartial ExitCode (ExitCode.Failure 3)
      })
```

[spec]: ../../../spec/50-stdlib/92-civil-date.md
