# `date`: print the time in UTC

`date` prints the current time, or the time given with `-d @SECONDS`, in one
of the standard forms or in a `+FORMAT`, as GNU `date` 9.7 does with
`LC_ALL=C` and the zone UTC:

```sh
ken run examples/date/date.ken.md -- [-u] [-d @SECONDS] [-I[FMT]] [-R] [+FORMAT]
```

- `-u`, `--utc`, `--universal`: print UTC whatever `TZ` says.
- `-d @SECONDS`, `--date=@SECONDS`: print this time instead of the current
  one. SECONDS is a count since 1970-01-01 00:00:00 UTC, with an optional sign
  and an optional fraction.
- `-I[FMT]`, `--iso-8601[=FMT]`: ISO 8601. FMT is `date` (the default),
  `hours`, `minutes`, `seconds` or `ns`, or the start of one of them.
- `-R`, `--rfc-email`: the form used in email.
- `+FORMAT`: the text of FORMAT, with each directive replaced.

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

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution Allow`
lets root run it. It uses the interpreter and makes no native parity claim.

`main` checks the options first, then the zone, the time and the format, and
the first one it cannot accept ends the run. The clock is read only when
there is no `-d`. Its `Instant` counts nanoseconds, and an operand of `-d` is
read into the same unit, so both take one path from there.

```ken
program capabilities FS APartial, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_pure)

import Capability.Time.WallClock (wall_now)

import Data.Collections.Derived (list_append)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Time.TimeFormat (Moment, format_moment, format_problems, moment, read_date_format)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console, Clock] =
  match input {
    MkProcessInput argv environment _ ↦
      match invocation argv {
        Refused message ↦ complain message;
        Run utc chosen form ↦
          match zone_refusal utc environment {
            Some message ↦ complain message;
            None ↦
              match chosen {
                None ↦
                  host_bind
                    APartial
                    Instant
                    ExitCode
                    (host_clock APartial Instant wall_now)
                    (λnow.
                      match now {
                        Instant.MkInstant nanos ↦ show form b"now" nanos
                      });
                Some operand ↦
                  match operand_nanos (bytes_to_list operand) {
                    None ↦ complain (about b"date: invalid date " operand b"\n");
                    Some nanos ↦ show form operand nanos
                  }
              }
          }
      }
  }

-- `named` is what an out-of-range message calls the time.
proc show
      (form : Form) (named : Bytes) (nanos : Int)
    : HostIO APartial ExitCode
    visits [Console] =
  match moment nanos {
    None ↦ complain (about b"date: time " named b" is out of range\n");
    Some at ↦ show_moment form at (form_refusals form)
  }

proc show_moment
      (form : Form) (at : Moment) (messages : Bytes)
    : HostIO APartial ExitCode
    visits [Console] =
  match messages {
    b"" ↦ emit (bytes_concat (rendered form at) b"\n");
    _ ↦ complain messages
  }
```

## Options and operands

As in GNU, options may come before or after the operand, `--` ends them, the
last `-d` wins, and one cluster such as `-uR` holds several. `-d` takes the
rest of its cluster or the next argument, and `-I` takes only the rest of its
cluster. The arguments are read in order, so the first one that is refused is
the one reported.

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

-- Whether -u was given, the operand of -d, the form, and the operands.
data Options = MkOptions Bool (Option Bytes) (Option Form) (List Bytes)

data Invocation = Refused Bytes | Run Bool (Option Bytes) Form

-- What one argument leaves: options to go on with, options that still need
-- the operand of -d, or a message.
data Step = Continue Options | WantsDate Options | Stop Bytes

fn invocation (argv : List Bytes) : Invocation =
  match read_options (MkOptions False (None Bytes) (None Form) (Nil Bytes)) argv {
    Err message ↦ Refused message;
    Ok options ↦ settled options
  }

fn read_options (seen : Options) (argv : List Bytes) : Result Bytes Options =
  match argv {
    Nil ↦ Ok Bytes Options seen;
    Cons first rest ↦
      match first {
        b"--" ↦ Ok Bytes Options (with_operands seen rest);
        _ ↦
          match read_argument seen first {
            Stop message ↦ Err Bytes Options message;
            Continue options ↦ read_options options rest;
            WantsDate options ↦
              match rest {
                Nil ↦ Err Bytes Options usage;
                Cons operand more ↦ read_options (with_date options operand) more
              }
          }
      }
  }

fn read_argument (seen : Options) (argument : Bytes) : Step =
  match argument {
    b"--utc" ↦ Continue (with_utc seen);
    b"--universal" ↦ Continue (with_utc seen);
    b"--rfc-email" ↦ with_form seen Email;
    b"--iso-8601" ↦ with_form seen IsoDate;
    b"--date" ↦ WantsDate seen;
    _ ↦
      match after (bytes_to_list b"--date=") (bytes_to_list argument) {
        Some operand ↦ Continue (with_date seen (list_to_bytes operand));
        None ↦
          match after (bytes_to_list b"--iso-8601=") (bytes_to_list argument) {
            Some name ↦ with_iso seen name;
            None ↦
              match after (bytes_to_list b"-") (bytes_to_list argument) {
                None ↦ Continue (with_operands seen (Cons Bytes argument (Nil Bytes)));
                Some letters ↦
                  match letters {
                    Nil ↦ Continue (with_operands seen (Cons Bytes argument (Nil Bytes)));
                    Cons _ _ ↦ read_letters seen letters
                  }
              }
          }
      }
  }

-- An unknown long option stops here too, at its second dash.
fn read_letters (seen : Options) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        117 ↦ read_letters (with_utc seen) more;
        82 ↦
          match with_form seen Email {
            Continue options ↦ read_letters options more;
            WantsDate options ↦ WantsDate options;
            Stop message ↦ Stop message
          };
        73 ↦
          match more {
            Nil ↦ with_form seen IsoDate;
            Cons _ _ ↦ with_iso seen more
          };
        100 ↦
          match more {
            Nil ↦ WantsDate seen;
            Cons _ _ ↦ Continue (with_date seen (list_to_bytes more))
          };
        _ ↦ Stop usage
      }
  }

fn with_utc (seen : Options) : Options =
  match seen {
    MkOptions _ date form operands ↦ MkOptions True date form operands
  }

fn with_date (seen : Options) (operand : Bytes) : Options =
  match seen {
    MkOptions utc _ form operands ↦ MkOptions utc (Some Bytes operand) form operands
  }

fn with_operands (seen : Options) (more : List Bytes) : Options =
  match seen {
    MkOptions utc date form operands ↦ MkOptions utc date form (list_append Bytes operands more)
  }

fn with_form (seen : Options) (chosen : Form) : Step =
  match seen {
    MkOptions utc date form operands ↦
      match form {
        None ↦ Continue (MkOptions utc date (Some Form chosen) operands);
        Some _ ↦ Stop multiple_forms
      }
  }

fn with_iso (seen : Options) (name : List UInt8) : Step =
  match iso_form name {
    None ↦ Stop usage;
    Some form ↦ with_form seen form
  }

-- The five names begin with different letters, so the start of one names it.
fn iso_form (name : List UInt8) : Option Form =
  match name {
    Nil ↦ None Form;
    Cons first _ ↦
      match first {
        100 ↦ if_begins b"date" name IsoDate;
        104 ↦ if_begins b"hours" name IsoHours;
        109 ↦ if_begins b"minutes" name IsoMinutes;
        115 ↦ if_begins b"seconds" name IsoSeconds;
        110 ↦ if_begins b"ns" name IsoNanos;
        _ ↦ None Form
      }
  }

fn if_begins (whole : Bytes) (name : List UInt8) (form : Form) : Option Form =
  match after name (bytes_to_list whole) {
    None ↦ None Form;
    Some _ ↦ Some Form form
  }

-- What follows `prefix` in `text`, or None if `text` does not start with it.
fn after (prefix : List UInt8) (text : List UInt8) : Option (List UInt8) =
  match prefix {
    Nil ↦ Some (List UInt8) text;
    Cons p more ↦
      match text {
        Nil ↦ None (List UInt8);
        Cons c rest ↦
          match eq_int (uint8_to_int p) (uint8_to_int c) {
            False ↦ None (List UInt8);
            True ↦ after more rest
          }
      }
  }
```

The one operand is `+FORMAT`. The checks below are in GNU's order: an operand
too many, one without `+`, and then a form beside a format. Without `-d`, an
operand that lacks `+` asks GNU to set the clock, which this tool refuses.

```ken
fn settled (options : Options) : Invocation =
  match options {
    MkOptions utc date form operands ↦
      match operands {
        Nil ↦
          match form {
            None ↦ Run utc date Standard;
            Some chosen ↦ Run utc date chosen
          };
        Cons first more ↦
          match more {
            Cons extra _ ↦ Refused (about b"date: extra operand " extra (after_line try_help));
            Nil ↦
              match after (bytes_to_list b"+") (bytes_to_list first) {
                None ↦ Refused (not_a_format date first);
                Some template ↦
                  match form {
                    Some _ ↦ Refused multiple_forms;
                    None ↦ Run utc date (Template (list_to_bytes template))
                  }
              }
          }
      }
  }

fn not_a_format (date : Option Bytes) (operand : Bytes) : Bytes =
  match date {
    None ↦ usage;
    Some _ ↦
      about
        b"date: the argument "
        operand
        (bytes_concat
          b" lacks a leading '+';\nwhen using an option to specify date(s), any non-option\nargument must be a format string beginning with '+'"
          (after_line try_help))
  }

const usage : Bytes = b"usage: date [-u] [-d @SECONDS] [-I[FMT]] [-R] [+FORMAT]\n"

const multiple_forms : Bytes = b"date: multiple output formats specified\n"

const try_help : Bytes = b"Try 'date --help' for more information.\n"

fn after_line (line : Bytes) : Bytes = bytes_concat b"\n" line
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
    _ ↦ Some Bytes (about b"date: unsupported time zone TZ=" name b"; use -u to print UTC\n")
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

fn operand_nanos (operand : List UInt8) : Option Int =
  match after (bytes_to_list b"@") operand {
    None ↦ None Int;
    Some number ↦
      match after (bytes_to_list b"-") number {
        Some digits ↦ signed_nanos True (whole_part (0 : Int) False digits);
        None ↦
          match after (bytes_to_list b"+") number {
            Some digits ↦ signed_nanos False (whole_part (0 : Int) False digits);
            None ↦ signed_nanos False (whole_part (0 : Int) False number)
          }
      }
  }

fn signed_nanos (negative : Bool) (magnitude : Option Magnitude) : Option Int =
  match magnitude {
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

fn whole_part (seconds : Int) (started : Bool) (text : List UInt8) : Option Magnitude =
  match text {
    Nil ↦
      match started {
        False ↦ None Magnitude;
        True ↦ Some Magnitude (MkMagnitude (mul_int seconds billion) False)
      };
    Cons c rest ↦
      match digit c {
        Some d ↦ whole_part (add_int (mul_int seconds 10) d) True rest;
        None ↦
          match started {
            False ↦ None Magnitude;
            True ↦
              match c {
                46 ↦
                  match rest {
                    Nil ↦ None Magnitude;
                    Cons _ _ ↦ fraction (mul_int seconds billion) (100000000 : Int) False rest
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
    Cons c rest ↦
      match digit c {
        None ↦ None Magnitude;
        Some d ↦
          fraction
            (add_int nanos (mul_int d place))
            (div_int place 10)
            (lost place d dropped)
            rest
      }
  }

fn lost (place : Int) (d : Int) (dropped : Bool) : Bool =
  match place {
    0 ↦
      match d {
        0 ↦ dropped;
        _ ↦ True
      };
    _ ↦ dropped
  }

fn digit (c : UInt8) : Option Int =
  match leq_int 48 (uint8_to_int c) {
    False ↦ None Int;
    True ↦
      match leq_int (uint8_to_int c) 57 {
        False ↦ None Int;
        True ↦ Some Int (sub_int (uint8_to_int c) 48)
      }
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
message for each.

```ken
fn form_refusals (form : Form) : Bytes =
  match form {
    Template template ↦ refusals (format_problems (read_date_format template));
    Standard ↦ b"";
    Email ↦ b"";
    IsoDate ↦ b"";
    IsoHours ↦ b"";
    IsoMinutes ↦ b"";
    IsoSeconds ↦ b"";
    IsoNanos ↦ b""
  }

fn refusals (problems : List Bytes) : Bytes =
  match problems {
    Nil ↦ b"";
    Cons first rest ↦
      bytes_concat b"date: " (bytes_concat first (bytes_concat b"\n" (refusals rest)))
  }
```

## Output

The result is one write. A message names an argument, a zone or a directive
through `quote_operand_bytes`, which quotes as GNU does in the C locale, with
`\'` for an apostrophe and three octal digits for an octet outside ASCII.

```ken
proc emit (text : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match written {
        Err _ ↦ complain_with b"date: write error\n" (ExitCode.Failure 3);
        Ok _ ↦ host_pure APartial ExitCode ExitCode.Success
      })

proc complain (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  complain_with message (ExitCode.Failure 1)

-- Writes `message` to stderr and exits with `code`, or with 3 if that write
-- fails.
proc complain_with
      (message : Bytes) (code : ExitCode)
    : HostIO APartial ExitCode
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stderr message))
    (λwritten.
      host_pure
        APartial
        ExitCode
        (match written {
          Err _ ↦ ExitCode.Failure 3;
          Ok _ ↦ code
        }))

fn about (before : Bytes) (named : Bytes) (later : Bytes) : Bytes =
  bytes_concat before (bytes_concat (quote_operand_bytes named) later)
```

## Exit codes

- **0:** The time was printed.
- **1:** An argument, the zone, the time or a directive was refused. Stderr
  says which, and nothing is printed on stdout.
- **3:** A console write failed. For stdout, stderr is `date: write error`.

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
- **Other options** print the usage line and exit 1: `-r`, `-f`, `-s`,
  `--resolution`, `--rfc-3339`, `--debug`, `--help`, `--version`, shortened
  long names such as `--ut`, and an operand that sets the clock. For an
  unknown option, a missing operand of `-d` or an unknown FMT, GNU also exits
  1 but names the mistake.
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand, so `date +%Y -u` is refused.
- **Write errors.** GNU adds the C library's reason to `date: write error`
  and exits 1.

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
