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

The calendar is the catalog's `Data.Time.CivilDate`, and
`Data.Text.PercentTemplate` splits FORMAT. This file reads the arguments, the
zone and the clock, and gives each directive its value and padding.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [The zone](#the-zone)
4. [The time](#the-time)
5. [The forms](#the-forms)
6. [Refused directives](#refused-directives)
7. [Flags and widths](#flags-and-widths)
8. [Directives](#directives)
9. [Names](#names)
10. [Output](#output)
11. [Exit codes](#exit-codes)
12. [Divergences from GNU](#divergences-from-gnu)
13. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem. It uses the interpreter
and makes no native parity claim.

`main` checks the options first, then the zone, the time and the format, and
the first one it cannot accept ends the run. The clock is read only when
there is no `-d`. Its `Instant` counts nanoseconds, and an operand of `-d` is
read into the same unit, so both take one path from there.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_pure)

import Capability.Time.WallClock (wall_now)

import Core.Classes.LawfulClasses (bool_or)

import Data.Collections.Derived (list_append)

import Data.Numeric.Binary (nat_of_bin)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.PercentTemplate
  (MkPercentPrefix,
    PercentDirective,
    PercentLiteral,
    PercentPrefix,
    PercentSegment,
    PercentUnfinished,
    date_percent_dialect,
    percent_segment_octets,
    scan_percent_template)

import Data.Text.Translate (byte_member, translate_bytes)

import Data.Time.CivilDate
  (Friday,
    Monday,
    Saturday,
    Sunday,
    Thursday,
    Tuesday,
    UtcDateTime,
    Wednesday,
    Weekday,
    civil_hour,
    civil_minute,
    civil_month,
    civil_month_day,
    civil_ordinal_day,
    civil_second,
    civil_year,
    render_utc_default,
    render_utc_iso_seconds,
    render_utc_rfc_email,
    utc_clock,
    utc_clock_text,
    utc_date,
    utc_date_text,
    utc_from_unix,
    utc_weekday)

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
  match environment {
    Nil ↦ b"";
    Cons entry rest ↦
      match entry {
        MkProd name value ↦
          match name {
            b"TZ" ↦ value;
            _ ↦ zone rest
          }
      }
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

A moment is the whole second at or before the count, the nanoseconds after
that second, and the second's UTC fields. `div_int` rounds toward zero, so a
negative count with a remainder needs one second less. `utc_from_unix`
refuses a second outside the years 0000 to 9999.

```ken
data Moment = MkMoment Int Int UtcDateTime

fn moment (nanos : Int) : Option Moment =
  let seconds : Int =
    second_before nanos (div_int nanos billion)
  in
    match utc_from_unix seconds {
      Err _ ↦ None Moment;
      Ok utc ↦ Some Moment (MkMoment seconds (sub_int nanos (mul_int seconds billion)) utc)
    }

fn second_before (nanos : Int) (truncated : Int) : Int =
  match leq_int (mul_int truncated billion) nanos {
    True ↦ truncated;
    False ↦ sub_int truncated 1
  }
```

## The forms

Three forms are renderings of the calendar package, and `-I` alone prints its
date. The others are formats of the directives below.

```ken
fn rendered (form : Form) (at : Moment) : Bytes =
  match at {
    MkMoment _ _ utc ↦
      match form {
        Standard ↦ render_utc_default utc;
        Email ↦ render_utc_rfc_email utc;
        IsoDate ↦ utc_date_text (utc_date utc);
        IsoHours ↦ formatted b"%FT%H%:z" at;
        IsoMinutes ↦ formatted b"%FT%R%:z" at;
        IsoSeconds ↦ render_utc_iso_seconds utc;
        IsoNanos ↦ formatted b"%FT%T,%N%:z" at;
        Template template ↦ formatted template at
      }
  }

fn formatted (template : Bytes) (at : Moment) : Bytes =
  segments_text at (scan_percent_template date_percent_dialect template)

fn segments_text (at : Moment) (segments : List PercentSegment) : Bytes =
  match segments {
    Nil ↦ b"";
    Cons first rest ↦ bytes_concat (segment_text at first) (segments_text at rest)
  }
```

`scan_percent_template` splits a format into text, directives and unfinished
directives, such as a `%` at the end. By its `percent_scan_lossless` law the
spellings of the segments join up to the format, so nothing between the
directives is lost. An unfinished directive prints as it was written, and so
does one with an unknown letter.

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

## Refused directives

The tool does not support the ISO week date (`%G`, `%g`, `%V`), the week
numbers `%U` and `%W`, the quarter `%q`, the flag `+`, or the modifiers `E`
and `O`. GNU gives each a meaning, so printing one as an unknown directive
would be wrong output. A width over 1048576 is refused too, unless the flag
`-` makes it unused. Each refused directive in a format gets one message, and
then nothing is printed.

```ken
fn form_refusals (form : Form) : Bytes =
  match form {
    Template template ↦ refusals (scan_percent_template date_percent_dialect template);
    Standard ↦ b"";
    Email ↦ b"";
    IsoDate ↦ b"";
    IsoHours ↦ b"";
    IsoMinutes ↦ b"";
    IsoSeconds ↦ b"";
    IsoNanos ↦ b""
  }

fn refusals (segments : List PercentSegment) : Bytes =
  match segments {
    Nil ↦ b"";
    Cons first rest ↦ bytes_concat (refusal first) (refusals rest)
  }

fn refusal (segment : PercentSegment) : Bytes =
  match segment {
    PercentLiteral _ ↦ b"";
    PercentUnfinished prefix ↦ prefix_refusal prefix (spelling segment);
    PercentDirective prefix letter ↦
      match byte_member (bytes_to_list b"GgVUWq") letter {
        True ↦ unsupported (spelling segment);
        False ↦ prefix_refusal prefix (spelling segment)
      }
  }

fn prefix_refusal (prefix : PercentPrefix) (written : Bytes) : Bytes =
  match prefix {
    MkPercentPrefix flags _ _ modifiers ↦
      match bool_or
        (byte_member flags (43 : UInt8))
        (bool_or (byte_member modifiers (69 : UInt8)) (byte_member modifiers (79 : UInt8))) {
        True ↦ unsupported written;
        False ↦
          match too_wide (style_of prefix) {
            True ↦ about b"date: field too wide in directive " written b"\n";
            False ↦ b""
          }
      }
  }

fn unsupported (written : Bytes) : Bytes = about b"date: unsupported directive " written b"\n"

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

## Flags and widths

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

-- `value` is never negative and has at most twelve digits here, inside the
-- range `render_decimal` is specified for.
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

## Directives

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
    78 ↦ nanoseconds style at written;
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
  match at {
    MkMoment seconds _ _ ↦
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
into spaces, and `-` drops them. `%-N` with nothing else prints all nine
digits, since GNU reads that one spelling as the clock's resolution.

```ken
fn nanoseconds (style : Style) (at : Moment) (written : Bytes) : Bytes =
  let
    digits : Bytes = number_field plain Zeros 9 b"" (nanos_of at) b"";
    places : Int = width_or style 9;
    kept : List UInt8 = first_octets places (bytes_to_list digits);
    short : Bytes = list_to_bytes (without_end_zeros kept)
  in
    match written {
      b"%-N" ↦ digits;
      _ ↦
        match style_fill style {
          NoFill ↦ short;
          Spaces ↦ bytes_concat short (copies b" " (sub_int places (bytes_length short)));
          Zeros ↦ with_zeros kept (sub_int places 9);
          OwnFill ↦ with_zeros kept (sub_int places 9)
        }
    }

fn with_zeros (digits : List UInt8) (count : Int) : Bytes =
  bytes_concat (list_to_bytes digits) (copies b"0" count)

fn nanos_of (at : Moment) : Int =
  match at {
    MkMoment _ nanos _ ↦ nanos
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
    (joined
      (Cons Bytes b"-"
      (Cons Bytes (two_digits plain (month at))
      (Cons Bytes b"-"
      (Cons Bytes (two_digits plain (day at))
      (Nil Bytes))))))

fn slashed_date (year_style : Style) (at : Moment) : Bytes =
  joined
    (Cons Bytes (two_digits plain (month at))
    (Cons Bytes b"/"
    (Cons Bytes (two_digits plain (day at))
    (Cons Bytes b"/"
    (Cons Bytes (two_digits year_style (mod_int (year at) 100))
    (Nil Bytes))))))

fn fill_only (style : Style) : Style = MkStyle (style_fill style) (None Int) False False

fn date_and_time (at : Moment) : Bytes =
  joined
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

fn time_text (at : Moment) : Bytes = utc_clock_text (utc_clock (utc_of at))

fn hour_and_minute (at : Moment) : Bytes =
  joined
    (Cons Bytes (two_digits plain (hour at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (minute at))
    (Nil Bytes))))

fn twelve_hour_time (at : Moment) : Bytes =
  joined
    (Cons Bytes (two_digits plain (hour_of_twelve at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (minute at))
    (Cons Bytes b":"
    (Cons Bytes (two_digits plain (second at))
    (Cons Bytes b" "
    (Cons Bytes (half_of_day at)
    (Nil Bytes))))))))

fn joined (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first rest ↦ bytes_concat first (joined rest)
  }
```

The fields come from the calendar package as `BinNat` and `Nat`, and every
one is below 1000 except the year, which it gives as an `Int`.

```ken
fn utc_of (at : Moment) : UtcDateTime =
  match at {
    MkMoment _ _ utc ↦ utc
  }

fn year (at : Moment) : Int = civil_year (utc_date (utc_of at))

fn month (at : Moment) : Int = int_of_nat (civil_month (utc_date (utc_of at)))

fn day (at : Moment) : Int = int_of_nat (civil_month_day (utc_date (utc_of at)))

fn day_of_year (at : Moment) : Int = int_of_nat (civil_ordinal_day (utc_date (utc_of at)))

fn hour (at : Moment) : Int = int_of_nat (nat_of_bin (civil_hour (utc_clock (utc_of at))))

fn minute (at : Moment) : Int = int_of_nat (nat_of_bin (civil_minute (utc_clock (utc_of at))))

fn second (at : Moment) : Int = int_of_nat (nat_of_bin (civil_second (utc_clock (utc_of at))))

fn int_of_nat (n : Nat) : Int =
  match n {
    Zero ↦ 0;
    Suc less ↦ add_int 1 (int_of_nat less)
  }

-- 12, 1, 2 and on to 11, twice a day.
fn hour_of_twelve (at : Moment) : Int = add_int (mod_int (add_int (hour at) 11) 12) 1

-- Sunday is 0.
fn weekday_number (at : Moment) : Int =
  match utc_weekday (utc_of at) {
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

## Names

`^` puts a name in capitals. `#` does so for the names of days and months,
and puts `AM`, `PM` and `UTC` in small letters.

```ken
fn weekday_name (at : Moment) : Bytes =
  match utc_weekday (utc_of at) {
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
- **Write errors.** GNU adds the C library's reason to `date: write error`
  and exits 1.

## Authoring findings

- **The calendar's proofs are checked at every run.** `ken run` checks the
  whole import closure first. For this tool that is about a minute of
  processor time with the debug build, nearly all of it in
  `Data.Time.CivilDate`, and printing takes a small part of a second. The
  tests check the tool once and run the checked program for many rows.
- **The calendar's fields need a conversion.** `civil_year` is an `Int`, the
  clock's fields are `BinNat`, and the month and the days are `Nat`. The
  package converts each of them to `Int` for its own renderings but does not
  export that, so `int_of_nat` is written again here.
- **Month names are written here.** The package exports the abbreviations of
  the weekdays but not those of the months, and full names of neither.
- **A literal match needs `_` for the rest,** not a name, and a match on
  constructors takes neither. So a value that a `_` arm uses is passed to a
  function first, as in `named_zone_refusal`, and the arms of `Form` and
  `Fill` are all written out.
