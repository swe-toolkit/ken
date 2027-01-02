# `date`: print the time in UTC

`date` prints the current time, or the time given with `-d @SECONDS`, in one
of the standard forms or in a `+FORMAT`, as GNU `date` 9.7 does with
`LC_ALL=C` and the zone UTC:

```sh
ken run examples/date/date.ken.md -- [-u] [-d @SECONDS] [-I[FMT]] [-R] [+FORMAT]
```

- `-u`, `--uct`, `--utc`, `--universal`: print UTC whatever `TZ` says.
- `-d @SECONDS`, `--date=@SECONDS`: print this time instead of the current
  one. SECONDS is a count since 1970-01-01 00:00:00 UTC, with an optional sign
  and an optional fraction.
- `-I[FMT]`, `--iso-8601[=FMT]`: ISO 8601. FMT is `date` (the default),
  `hours`, `minutes`, `seconds` or `ns`, or the start of one of them.
- `-R`, `--rfc-email`, `--rfc-822`, `--rfc-2822`: the form used in email.
- `+FORMAT`: the text of FORMAT, with each directive replaced.
- `--help`, `--version`: a text about the tool.

The calendar is the catalog's `Data.Time.CivilDate`, and `Data.Time.TimeFormat`
writes FORMAT, with the value and the padding of each directive. This file reads
the arguments, the zone and the clock.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [The zone](#the-zone)
4. [The time](#the-time)
5. [The forms](#the-forms)
6. [Output](#output)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution Allow`
lets root run it. The rows of its test run it in the interpreter; the
[findings](#authoring-findings) say what was seen of the native program.

`main` checks the options first, then the zone, the time and the format, and
the first one it cannot accept ends the run. The clock is read only when
there is no `-d`. Its `Instant` counts nanoseconds, and an operand of `-d` is
read into the same unit, so both take one path from there.

```ken
program capabilities FS ReadOnly, RootExecution Allow

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_clock)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Refusal,
    ValueMayFollow,
    ValueMustFollow,
    ValueRule,
    Valueless,
    first_operand_ends,
    letter,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, finish, finish_early, no_report, put_text, stop)

import Capability.Process.Word (MkWord, Word, by_word)

import Capability.Time.WallClock (wall_now)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Binary.BytesPrefix (starts_with)

import Data.Collections.Derived (reverse)

import Data.Text.CountText (MkCounted, leading_digits)

import Data.Text.Digits (is_digit)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Time.TimeFormat (Moment, format_moment, format_problems, moment, read_date_format)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console, Clock] =
  match input {
    MkProcessInput argv environment _ ↦
      match read_options (first_operand_ends environment) argv {
        Err ending ↦ finish_early ReadOnly b"date" ending;
        Ok options ↦
          match wanted options {
            Err ending ↦ finish_early ReadOnly b"date" ending;
            Ok want ↦
              match want {
                MkWanted utc date form ↦
                  match zone_refusal utc environment {
                    Some problem ↦ stop ReadOnly b"date" problem;
                    None ↦ print_time date form
                  }
              }
          }
      }
  }

proc print_time
      (date : Option Bytes) (form : Form)
    : HostIO ReadOnly ExitCode
    visits [Console, Clock] =
  match date {
    None ↦
      host_bind
        ReadOnly
        Instant
        ExitCode
        (host_clock ReadOnly Instant wall_now)
        (λnow.
          match now {
            Instant.MkInstant nanos ↦ show form b"now" nanos
          });
    Some operand ↦
      match operand_nanos operand {
        None ↦
          stop ReadOnly b"date" (bytes_concat b"invalid date " (quote_operand_bytes operand));
        Some nanos ↦ show form operand nanos
      }
  }

-- `named` is what an out-of-range message calls the time.
proc show
      (form : Form) (named : Bytes) (nanos : Int)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match moment nanos {
    None ↦
      stop ReadOnly b"date" (around b"time " (quote_operand_bytes named) b" is out of range");
    Some at ↦
      match form_problems form {
        Nil ↦ emit (bytes_concat (rendered form at) b"\n");
        Cons first more ↦ stop ReadOnly b"date" (one_line_each first more)
      }
  }
```

## Options and operands

As in GNU, options may come before or after the operand, and `--` ends them. If
`POSIXLY_CORRECT` is set, even to nothing, the first operand ends them too. The
last `-d` wins. `-d` takes the rest of its argument or the next one, and `-I` only
the rest of its own. The arguments are read in order, so the first one that is
refused is the one reported.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several. Options of GNU that the tool does not have are in the list too, without a
line in the help. So a start such as `--r` is ambiguous here as it is there.

```ken
data Form =
  Standard
  | Email
  | IsoDate
  | IsoHours
  | IsoMinutes
  | IsoSeconds
  | IsoNanos
  | Template Bytes

-- Whether -u was given, the operand of -d, the form, and the operands, the last one first.
data Options = MkOptions Bool (Option Bytes) (Option Form) (List Bytes)

const no_options : Options = MkOptions False (None Bytes) (None Form) (Nil Bytes)

-- The tool's own name for each option.
data Meaning =
  TakesDate
  | TakesUtc
  | WritesEmail
  | WritesIso
  | Unsupported Bytes
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'd' Proved) (Nil UInt8))
      (Cons Bytes b"--date" (Nil Bytes))
      (ValueMustFollow b"@SECONDS")
      (Cons Bytes b"print this time: seconds since 1970, with"
      (Cons Bytes b"an optional sign and fraction"
      (Nil Bytes)))
      TakesDate)
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--debug" (Nil Bytes)) Valueless b"--debug")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'f' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-f")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--file" (Nil Bytes)) (ValueMustFollow b"") b"--file")
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Cons UInt8 (letter 'I' Proved) (Nil UInt8))
        (Cons Bytes b"--iso-8601" (Nil Bytes))
        (ValueMayFollow b"FMT")
        (Cons Bytes b"print the form of ISO 8601, up to FMT:"
        (Cons Bytes b"date (the default), hours, minutes, seconds"
        (Cons Bytes b"or ns"
        (Nil Bytes))))
        WritesIso)
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'r' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-r")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--reference" (Nil Bytes))
        (ValueMustFollow b"")
        b"--reference")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--resolution" (Nil Bytes)) Valueless b"--resolution")
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Cons UInt8 (letter 'R' Proved) (Nil UInt8))
        (Cons Bytes b"--rfc-email"
        (Cons Bytes b"--rfc-822"
        (Cons Bytes b"--rfc-2822"
        (Nil Bytes))))
        Valueless
        (Cons Bytes b"print the form used in email" (Nil Bytes))
        WritesEmail)
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--rfc-3339" (Nil Bytes))
        (ValueMustFollow b"")
        b"--rfc-3339")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 's' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-s")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--set" (Nil Bytes)) (ValueMustFollow b"") b"--set")
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Cons UInt8 (letter 'u' Proved) (Nil UInt8))
        (Cons Bytes b"--uct" (Cons Bytes b"--utc" (Cons Bytes b"--universal" (Nil Bytes))))
        Valueless
        (Cons Bytes b"print UTC whatever TZ says" (Nil Bytes))
        TakesUtc)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning))))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: date [OPTION]... [+FORMAT]\n"
    (Cons Bytes b"Print the current time in UTC, in the form of FORMAT.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))

fn read_options (posix : Bool) (argv : List Bytes) : Result Ending Options =
  read_described Meaning Options b"date" options posix after_argument no_options argv

fn after_argument (seen : Options) (chosen : Chosen Meaning) : Result Ending Options =
  match seen {
    MkOptions utc date form operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Options (MkOptions utc date form (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match meaning {
            TakesDate ↦ Ok Ending Options (MkOptions utc value form operands);
            TakesUtc ↦ Ok Ending Options (MkOptions True date form operands);
            WritesEmail ↦ with_form seen Email;
            WritesIso ↦
              match iso_form value {
                Err problem ↦ Err Ending Options (Refusal problem);
                Ok chosen_form ↦ with_form seen chosen_form
              };
            Unsupported shown ↦
              Err Ending Options (Refusal (around b"unsupported option '" shown b"'"));
            PrintsHelp ↦ Err Ending Options (OwnText help_text);
            PrintsVersion ↦ Err Ending Options (OwnText b"date (Ken examples)\n")
          }
      }
  }

fn with_form (seen : Options) (chosen : Form) : Result Ending Options =
  match seen {
    MkOptions utc date form operands ↦
      match form {
        None ↦ Ok Ending Options (MkOptions utc date (Some Form chosen) operands);
        Some _ ↦ Err Ending Options two_forms
      }
  }

const two_forms : Ending = Refusal b"multiple output formats specified"

fn iso_form (word : Option Bytes) : Result Bytes Form =
  match word {
    None ↦ Ok Bytes Form IsoDate;
    Some given ↦ by_word Form b"date" iso_words b"--iso-8601" given
  }

-- In the order in which GNU lists them.
const iso_words : List (Word Form) =
  Cons (Word Form) (MkWord Form b"hours" (None Bytes) IsoHours)
  (Cons (Word Form) (MkWord Form b"minutes" (None Bytes) IsoMinutes)
  (Cons (Word Form) (MkWord Form b"date" (None Bytes) IsoDate)
  (Cons (Word Form) (MkWord Form b"seconds" (None Bytes) IsoSeconds)
  (Cons (Word Form) (MkWord Form b"ns" (None Bytes) IsoNanos)
  (Nil (Word Form))))))
```

The one operand is `+FORMAT`. The checks below are in GNU's order: an operand
too many, one without `+`, and then a form beside a format. Without `-d`, an
operand that lacks `+` asks GNU to set the clock, which this tool refuses.

```ken
-- Whether -u was given, the operand of -d, and what to print.
data Wanted = MkWanted Bool (Option Bytes) Form

fn wanted (options : Options) : Result Ending Wanted =
  match options {
    MkOptions utc date form newest_first ↦
      match reverse Bytes newest_first {
        Nil ↦ Ok Ending Wanted (MkWanted utc date (form_or_standard form));
        Cons first more ↦
          match more {
            Cons extra _ ↦
              Err
                Ending
                Wanted
                (misuse b"date" (bytes_concat b"extra operand " (quote_operand_bytes extra)));
            Nil ↦
              match starts_with b"+" first {
                False ↦ Err Ending Wanted (not_a_format date first);
                True ↦
                  match form {
                    Some _ ↦ Err Ending Wanted two_forms;
                    None ↦ Ok Ending Wanted (MkWanted utc date (Template (without_first first)))
                  }
              }
          }
      }
  }

fn form_or_standard (form : Option Form) : Form =
  match form {
    None ↦ Standard;
    Some chosen ↦ chosen
  }

fn not_a_format (date : Option Bytes) (operand : Bytes) : Ending =
  match date {
    None ↦ Refusal b"setting the clock is not supported";
    Some _ ↦
      misuse
        b"date"
        (around
          b"the argument "
          (quote_operand_bytes operand)
          b" lacks a leading '+';\nwhen using an option to specify date(s), any non-option\nargument must be a format string beginning with '+'")
  }

fn without_first (text : Bytes) : Bytes =
  match bytes_slice text 1 (sub_int (bytes_length text) 1) {
    None ↦ b"";
    Some rest ↦ rest
  }
```

## The zone

The tool knows only UTC. Without `-u`, a `TZ` that names another zone is an
error, since UTC printed there would be a wrong local time. An unset or empty
`TZ`, `UTC` and `UTC0` are accepted.

```ken
fn zone_refusal (utc : Bool) (environment : List (Prod Bytes Bytes)) : Option Bytes =
  match utc {
    True ↦ None Bytes;
    False ↦ named_zone_refusal (zone environment)
  }

fn named_zone_refusal (name : Bytes) : Option Bytes =
  match name {
    b"" ↦ None Bytes;
    b"UTC" ↦ None Bytes;
    b"UTC0" ↦ None Bytes;
    _ ↦
      Some
        Bytes
        (around
          b"unsupported time zone TZ="
          (quote_operand_bytes name)
          b"; use -u to print UTC")
  }

-- The value of TZ, or no octets when it is unset.
fn zone (environment : List (Prod Bytes Bytes)) : Bytes =
  match environment_value b"TZ" environment {
    None ↦ b"";
    Some value ↦ value
  }
```

## The time

The operand of `-d` is `@`, an optional `-` or `+`, digits, and an optional
`.` with more digits. It becomes a count of nanoseconds, rounded down: past
the ninth digit of the fraction only whether a digit is not zero matters, and
only for a negative time. So `@-1.0000000001` is one nanosecond before second
-1, as in GNU.

```ken
-- The count of nanoseconds without its sign, and whether a digit that is not
-- zero was dropped after it.
data Magnitude = MkMagnitude Int Bool

fn operand_nanos (operand : Bytes) : Option Int =
  match bytes_to_list operand {
    Nil ↦ None Int;
    Cons at number ↦
      match at {
        64 ↦ signed number;
        _ ↦ None Int
      }
  }

fn signed (number : List UInt8) : Option Int =
  match number {
    Nil ↦ None Int;
    Cons first digits ↦
      match first {
        45 ↦ signed_nanos True (magnitude digits);
        43 ↦ signed_nanos False (magnitude digits);
        _ ↦ signed_nanos False (magnitude number)
      }
  }

fn signed_nanos (negative : Bool) (read : Option Magnitude) : Option Int =
  match read {
    None ↦ None Int;
    Some (MkMagnitude nanos dropped) ↦
      match negative {
        False ↦ Some Int nanos;
        True ↦
          match dropped {
            False ↦ Some Int (sub_int 0 nanos);
            True ↦ Some Int (sub_int (sub_int 0 nanos) 1)
          }
      }
  }

fn magnitude (text : List UInt8) : Option Magnitude =
  match leading_digits text {
    None ↦ None Magnitude;
    Some counted ↦
      match counted {
        MkCounted seconds rest ↦
          match rest {
            Nil ↦ Some Magnitude (MkMagnitude (mul_int seconds billion) False);
            Cons point figures ↦
              match point {
                46 ↦
                  match figures {
                    Nil ↦ None Magnitude;
                    Cons _ _ ↦ fraction (mul_int seconds billion) 100000000 False figures
                  };
                _ ↦ None Magnitude
              }
          }
      }
  }

-- `place` is the value of the next digit in nanoseconds, and 0 past the ninth.
fn fraction
      (nanos : Int) (place : Int) (dropped : Bool) (text : List UInt8)
    : Option Magnitude =
  match text {
    Nil ↦ Some Magnitude (MkMagnitude nanos dropped);
    Cons figure rest ↦
      match is_digit figure {
        False ↦ None Magnitude;
        True ↦
          let worth : Int =
            sub_int (uint8_to_int figure) 48
          in
            fraction
              (add_int nanos (mul_int worth place))
              (div_int place 10)
              (lost place worth dropped)
              rest
      }
  }

fn lost (place : Int) (worth : Int) (dropped : Bool) : Bool =
  match place {
    0 ↦
      match worth {
        0 ↦ dropped;
        _ ↦ True
      };
    _ ↦ dropped
  }

const billion : Int = 1000000000
```

The count then goes to `moment` of `Data.Time.TimeFormat`, which refuses a time
outside the years 0000 to 9999.

## The forms

Each form is a format, which `Data.Time.TimeFormat` writes. Its page has the
directives, the flags and the widths.

```ken
fn rendered (form : Form) (at : Moment) : Bytes =
  match form {
    Standard ↦ formatted b"%a %b %e %H:%M:%S UTC %Y" at;
    Email ↦ formatted b"%a, %d %b %Y %H:%M:%S %z" at;
    IsoDate ↦ formatted b"%F" at;
    IsoHours ↦ formatted b"%FT%H%:z" at;
    IsoMinutes ↦ formatted b"%FT%R%:z" at;
    IsoSeconds ↦ formatted b"%FT%T%:z" at;
    IsoNanos ↦ formatted b"%FT%T,%N%:z" at;
    Template template ↦ formatted template at
  }

fn formatted (template : Bytes) (at : Moment) : Bytes =
  format_moment (read_date_format template) at
```

A FORMAT with a directive that the package refuses prints nothing. There is one
line for each.

```ken
fn form_problems (form : Form) : List Bytes =
  match form {
    Template template ↦ format_problems (read_date_format template);
    Standard ↦ Nil Bytes;
    Email ↦ Nil Bytes;
    IsoDate ↦ Nil Bytes;
    IsoHours ↦ Nil Bytes;
    IsoMinutes ↦ Nil Bytes;
    IsoSeconds ↦ Nil Bytes;
    IsoNanos ↦ Nil Bytes
  }

-- The first line gets the name of the tool from `stop`.
fn one_line_each (first : Bytes) (more : List Bytes) : Bytes =
  match more {
    Nil ↦ first;
    Cons next rest ↦ around first b"\ndate: " (one_line_each next rest)
  }
```

## Output

`Capability.Process.Report` writes the messages and ends the run. The result is
one write. If it fails, the message is `date: write error: REASON`. A message names
an argument, a zone or a directive through `quote_operand_bytes`, which quotes as
GNU does in the C locale, with `\'` for an apostrophe and three octal digits for
an octet outside ASCII.

```ken
proc emit (text : Bytes) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    Report
    ExitCode
    (put_text ReadOnly text no_report)
    (finish ReadOnly b"date")
```

## Exit codes

- **0:** The time was printed, or the text of `--help` or `--version`.
- **1:** An argument, the zone, the time or a directive was refused. Stderr
  says which, and nothing is printed on stdout. Or the time could not be
  written, and stderr is `date: write error: REASON`.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Only UTC.** Without `-u`, a `TZ` other than an empty one, `UTC` or `UTC0`
  ends the run with
  `date: unsupported time zone TZ='EST5'; use -u to print UTC`. That includes
  other spellings of UTC, such as `Etc/UTC` and `GMT0`. With `TZ` unset the
  tool prints UTC and does not read `/etc/localtime`, where GNU prints the
  machine's zone. With `TZ` empty GNU names the zone `Universal` in the
  standard form, and the tool names it `UTC`.
- **Only `@` times.** GNU also reads dates in many spellings, and an empty
  one as the start of today. Beside `@` it accepts spaces, more than one sign
  and a `,` for the `.`. The tool prints `date: invalid date 'now'`, GNU's
  message for a date it cannot read.
- **Years 0000 to 9999.** A time outside them prints
  `date: time '@253402300800' is out of range`. GNU prints such years, and
  has the same message, without the `@`, for a time past its own limit.
- **Refused directives.** `%G`, `%g`, `%V`, `%U`, `%W`, `%q`, the flag `+` and
  the modifiers `E` and `O` print
  `date: unsupported directive '%G'`, one line for each. GNU prints a value.
  An unfinished or unknown directive with `+`, `E` or `O` in it, such as `%+`,
  is refused too, where GNU prints it as it was written.
- **Wide fields.** A width over 1048576 prints
  `date: field too wide in directive '%1048577d'`. GNU prints a field of any
  width.
- **Other options** are refused: `-r`, `-f`, `-s`, `--resolution`, `--rfc-3339` and
  `--debug` print `date: unsupported option '-r'`. An operand that sets the clock
  prints `date: setting the clock is not supported`. Both exit 1.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.

## Authoring findings

- **The calendar's proofs are checked at every run.** `ken run` checks the
  whole import closure first. For this tool that is about a minute of
  processor time with the debug build, nearly all of it in
  `Data.Time.CivilDate`, and printing takes a small part of a second. The
  tests check the tool once and run the checked program for many rows.
- **A literal match needs `_` for the rest,** not a name, and a match on
  constructors takes neither. So a value that a `_` arm uses is passed to a
  function first, as in `named_zone_refusal`, and the arms of `Form`
  are all written out.
- **The tool builds natively.** `ken native-build` took 25 s of processor time.
  The program answered as GNU does for 2,100 made-up command lines, but for what
  this page lists. Most of them are refused.
- **Seconds with a fraction are read in two tools.** `touch` has the same reading of
  a fraction in nanoseconds. It belongs in the catalog.
