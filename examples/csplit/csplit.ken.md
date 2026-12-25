# `csplit`: cut a file at lines and at matches

`csplit [OPTION]... FILE PATTERN...` cuts FILE into numbered pieces at the
places that its patterns name, as GNU `csplit` 9.7 does with `LC_ALL=C`. It
prints the size of each piece. When FILE is `-`, it reads standard input. Run it
from the filesystem grant root:

```sh
ken run examples/csplit/csplit.ken.md -- [OPTION]... FILE PATTERN...
```

| Pattern | Where it cuts |
|---|---|
| `N` | before line N |
| `/REGEXP/` | before the next line that matches |
| `%REGEXP%` | there too, but what comes before is dropped |
| `/REGEXP/+N`, `/REGEXP/-N` | N lines after or before that; so with `%` |
| `{N}` | the pattern before it, N more times |
| `{*}` | the pattern before it, as often as the input allows |

| Option | Meaning |
|---|---|
| `-f PREFIX`, `--prefix=PREFIX` | names start with PREFIX instead of `xx` |
| `-n N`, `--digits=N` | at least N digits in a name instead of 2 |
| `-k`, `--keep-files` | keep the pieces after an error |
| `-s`, `-q`, `--silent`, `--quiet` | print no sizes |
| `-z`, `--elide-empty-files` | make no empty pieces |
| `--suppress-matched` | leave out the line at each cut |

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Long options](#long-options)
4. [Patterns](#patterns)
5. [Numbers](#numbers)
6. [Reading lines](#reading-lines)
7. [Writing a piece](#writing-a-piece)
8. [Cutting](#cutting)
9. [One piece after another](#one-piece-after-another)
10. [Files](#files)
11. [Loops](#loops)
12. [Messages](#messages)
13. [Exit codes](#exit-codes)
14. [Divergences from GNU](#divergences-from-gnu)
15. [Authoring findings](#authoring-findings)

## The entry point

The program writes and removes files under the working directory, so it declares
`program capabilities FS AFull FollowWithinScope`. It reads and writes through a
symbolic link that stays there. It reads the options, opens FILE, reads the
patterns, and only then makes the first piece. So a missing file is reported
before a bad pattern, as in GNU.

The expressions are read and searched by `Data.Text.BasicRegex`, whose search is
proved to find a match exactly when there is one. This file has no matching code
of its own.

```ken
program capabilities FS AFull FollowWithinScope

import Capability.Console.Text (read, write)

import Capability.Filesystem.Authority (remove_file)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, freeze)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    errno_text,
    io_error_text,
    resource_io_error,
    write_error_text)

import Capability.System.IO (readAt, writeBytesAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Collections.Derived (filter, reverse)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.BasicRegex
  (ByteClass, Item, basic_regex, basic_regex_error_text, basic_regex_search)

import Algorithm.FormalLanguages.Regex (Regex)

import Data.Text.Lines (split_lines)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

import Data.Text.Translate (byte_member)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match read_options no_settings argv {
            Err ending ↦ finish_early ending;
            Ok settings ↦ csplit_settled cap settings
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-` is
an operand. Letters may share a cluster, and `-f` and `-n` take the rest of
their cluster or the next argument. The arguments are read in order, so the
first one that is refused is the one reported.

```ken
-- The prefix, the digits, whether to keep the pieces after an error, to print
-- no sizes, to make no empty pieces and to leave out the line at a cut, and the
-- operands, newest first.
data Settings = MkSettings Bytes Int Bool Bool Bool Bool (List Bytes)

const no_settings : Settings = MkSettings b"xx" 2 False False False False (Nil Bytes)

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

data Switch = KeepSwitch | QuietSwitch | ElideSwitch | SuppressSwitch

data Valued = PrefixOption | DigitsOption

-- What one argument leaves: settings to go on with, an option that still needs
-- its value with the message for a missing one, or the end of the run.
data Step = Continue Settings | WantsValue Valued Settings Ending | Stop Ending

fn read_options (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match first {
        b"--" ↦ Ok Ending Settings (with_operands seen rest);
        _ ↦
          match read_argument seen first {
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options settings rest;
            WantsValue option settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings missing;
                Cons value more ↦
                  match with_value option settings value {
                    Err ending ↦ Err Ending Settings ending;
                    Ok changed ↦ read_options changed more
                  }
              }
          }
      }
  }

fn read_argument (seen : Settings) (argument : Bytes) : Step =
  match bytes_to_list argument {
    Nil ↦ Continue (with_operand seen argument);
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Continue (with_operand seen argument);
            Cons second name ↦
              match second {
                45 ↦ read_long seen argument (split_value name);
                _ ↦ read_letters seen rest
              }
          };
        _ ↦ Continue (with_operand seen argument)
      }
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        102 ↦ read_valued PrefixOption seen letter more;
        107 ↦ read_letters (with_switch KeepSwitch seen) more;
        110 ↦ read_valued DigitsOption seen letter more;
        113 ↦ read_letters (with_switch QuietSwitch seen) more;
        115 ↦ read_letters (with_switch QuietSwitch seen) more;
        122 ↦ read_letters (with_switch ElideSwitch seen) more;
        98 ↦ Stop (unsupported b"-b");
        _ ↦ Stop (misuse (around b"invalid option -- '" (single letter) b"'"))
      }
  }

fn read_valued
      (option : Valued) (seen : Settings) (letter : UInt8) (attached : List UInt8)
    : Step =
  match attached {
    Nil ↦
      WantsValue
        option
        seen
        (misuse (around b"option requires an argument -- '" (single letter) b"'"));
    Cons _ _ ↦ continued (with_value option seen (list_to_bytes attached))
  }

fn continued (changed : Result Ending Settings) : Step =
  match changed {
    Err ending ↦ Stop ending;
    Ok settings ↦ Continue settings
  }

fn single (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings prefix digits keep quiet elide suppress operands ↦
      match switch {
        KeepSwitch ↦ MkSettings prefix digits True quiet elide suppress operands;
        QuietSwitch ↦ MkSettings prefix digits keep True elide suppress operands;
        ElideSwitch ↦ MkSettings prefix digits keep quiet True suppress operands;
        SuppressSwitch ↦ MkSettings prefix digits keep quiet elide True operands
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings prefix digits keep quiet elide suppress operands ↦
      MkSettings prefix digits keep quiet elide suppress (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match seen {
    MkSettings prefix digits keep quiet elide suppress operands ↦
      match option {
        PrefixOption ↦
          Ok Ending Settings (MkSettings value digits keep quiet elide suppress operands);
        DigitsOption ↦
          match digits_value value {
            Err ending ↦ Err Ending Settings ending;
            Ok given ↦
              Ok Ending Settings (MkSettings prefix given keep quiet elide suppress operands)
          }
      }
  }
```

GNU takes any number of digits that its `int` can hold, and then fails when it
makes the first name, because Linux takes no name longer than 255. This tool
refuses more than 255 when it reads the option.

```ken
const digits_limit : Int = 255

fn digits_value (value : Bytes) : Result Ending Int =
  let invalid : Bytes → Result Ending Int =
    λwhy.
      Err
        Ending
        Int
        (Refusal
          (bytes_concat (bytes_concat b"invalid number: " (quote_operand_bytes value)) why))
  in
    match read_integer (bytes_to_list value) {
      NotInteger ↦ invalid b"";
      MkInteger _ number ↦
        match in_range 0 digits_limit number {
          True ↦ Ok Ending Int number;
          False ↦
            match in_range 0 2147483647 number {
              True ↦ invalid b": more than the limit of 255";
              False ↦ invalid (bytes_concat b": " (errno_text 75))
            }
        }
    }

fn in_range (least : Int) (most : Int) (number : Int) : Bool =
  match leq_int least number {
    False ↦ False;
    True ↦ leq_int number most
  }
```

## Long options

A long option may be shortened to any prefix that fits one name only, so `--d=3`
is `--digits=3`. The table has every name that GNU knows, in the order in which
GNU lists them when a prefix is ambiguous.

```ken
data LongKind = LongSwitch Switch | LongValued Valued | LongUnsupported | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--digits" (LongValued DigitsOption))
    (Cons LongName (MkLongName b"--quiet" (LongSwitch QuietSwitch))
    (Cons LongName (MkLongName b"--silent" (LongSwitch QuietSwitch))
    (Cons LongName (MkLongName b"--keep-files" (LongSwitch KeepSwitch))
    (Cons LongName (MkLongName b"--elide-empty-files" (LongSwitch ElideSwitch))
    (Cons LongName (MkLongName b"--prefix" (LongValued PrefixOption))
    (Cons LongName (MkLongName b"--suffix-format" LongUnsupported)
    (Cons LongName (MkLongName b"--suppress-matched" (LongSwitch SuppressSwitch))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"csplit (Ken examples)\n"))
    (Nil LongName))))))))))

-- A long option's name without its dashes, and what follows the first `=`.
data Long = MkLong (List UInt8) (Option Bytes)

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) (None Bytes);
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) (Some Bytes (list_to_bytes rest));
        _ ↦
          match split_value rest {
            MkLong name value ↦ MkLong (Cons UInt8 first name) value
          }
      }
  }

-- No name starts with another, so a full name is a prefix of itself only.
fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Stop (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Stop
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ bytes_deceq_eq (part name 0 (bytes_length start)) start
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }

fn chosen (seen : Settings) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongUnsupported ↦ Stop (unsupported name);
        LongSwitch switch ↦ without_value name value (Continue (with_switch switch seen));
        LongText text ↦ without_value name value (Stop (OwnText text));
        LongValued option ↦
          match value {
            Some given ↦ continued (with_value option seen given);
            None ↦
              WantsValue
                option
                seen
                (misuse (around b"option '" name b"' requires an argument"))
          }
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

const help_text : Bytes =
  joined
    (Cons Bytes b"usage: csplit [OPTION]... FILE PATTERN...\n"
    (Cons Bytes b"Cut FILE before the lines that each PATTERN names, into xx00, xx01, ...\n"
    (Cons Bytes b"FILE - is standard input.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -f, --prefix=PREFIX      start names with PREFIX instead of xx\n"
    (Cons Bytes b"  -n, --digits=N           at least N digits in a name instead of 2\n"
    (Cons Bytes b"  -k, --keep-files         keep the pieces after an error\n"
    (Cons Bytes b"  -s, -q, --silent, --quiet\n"
    (Cons Bytes b"                           print no sizes\n"
    (Cons Bytes b"  -z, --elide-empty-files  make no empty pieces\n"
    (Cons Bytes b"      --suppress-matched   leave out the line at each cut\n"
    (Cons Bytes b"      --help               print this text\n"
    (Cons Bytes b"      --version            print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"A PATTERN is a line number, /REGEXP/ or, to drop what comes before,\n"
    (Cons Bytes b"%REGEXP%. A number of lines after the expression, with + or -, moves\n"
    (Cons Bytes b"the cut. {N} repeats the pattern before it N times, and {*} for as long\n"
    (Cons Bytes b"as it matches.\n"
    (Nil Bytes)))))))))))))))))))

fn joined (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first more ↦ bytes_concat first (joined more)
  }
```

## Patterns

The patterns are read from left to right, and the first bad one ends the run
before a piece is made. A line number may not be smaller than the last one
before it. An equal one gets a warning and makes an empty piece. An expression
ends at the last delimiter in its argument, so `/a/b/` looks for `a/b`.

A line number appears in messages as a plain number, whatever its spelling was.
An expression appears as the whole argument.

```ken
-- A line, or an expression with its offset and whether to keep what comes
-- before the match.
data Place = AtLine Int | AtMatch Bool (Regex (Item ByteClass)) Int

data Times = MoreTimes Int | Always

-- The name for messages, the place, and the repetitions after the first use.
data Pattern = MkPattern Bytes Place Times

-- The warnings, and the patterns or the message that ends the run.
data Reading = MkReading (List Bytes) (Result Bytes (List Pattern))

-- `preceding` is the last line number that was read, or 0.
fn read_patterns (preceding : Int) (arguments : List Bytes) : Reading =
  match arguments {
    Nil ↦ no_more_patterns;
    Cons first rest ↦
      match read_place preceding first {
        Err refusal ↦ refused refusal;
        Ok place ↦
          warned
            preceding
            first
            place
            (match rest {
              Nil ↦ with_pattern first place (MoreTimes 0) no_more_patterns;
              Cons next more ↦
                match starts_with 123 next {
                  False ↦
                    with_pattern
                      first
                      place
                      (MoreTimes 0)
                      (read_patterns (line_reached preceding place) rest);
                  True ↦
                    match read_times next {
                      Err refusal ↦ refused refusal;
                      Ok times ↦
                        with_pattern
                          first
                          place
                          times
                          (read_patterns (line_reached preceding place) more)
                    }
                }
            })
      }
  }

const no_more_patterns : Reading = MkReading (Nil Bytes) (Ok Bytes (List Pattern) (Nil Pattern))

fn refused (refusal : Bytes) : Reading =
  MkReading (Nil Bytes) (Err Bytes (List Pattern) refusal)

fn with_pattern (text : Bytes) (place : Place) (times : Times) (reading : Reading) : Reading =
  match reading {
    MkReading warnings outcome ↦
      match outcome {
        Err _ ↦ reading;
        Ok patterns ↦
          MkReading
            warnings
            (Ok
              Bytes
              (List Pattern)
              (Cons Pattern (MkPattern (place_name text place) place times) patterns))
      }
  }

fn place_name (text : Bytes) (place : Place) : Bytes =
  match place {
    AtLine line ↦ around b"'" (decimal line) b"'";
    AtMatch _ _ _ ↦ quote_operand_bytes text
  }

fn line_reached (preceding : Int) (place : Place) : Int =
  match place {
    AtLine line ↦ line;
    AtMatch _ _ _ ↦ preceding
  }

fn warned (preceding : Int) (text : Bytes) (place : Place) (reading : Reading) : Reading =
  match place {
    AtMatch _ _ _ ↦ reading;
    AtLine line ↦
      match eq_int line preceding {
        False ↦ reading;
        True ↦
          match reading {
            MkReading warnings outcome ↦
              MkReading
                (Cons
                  Bytes
                  (around
                    b"warning: line number "
                    (quote_operand_bytes text)
                    b" is the same as preceding line number")
                  warnings)
                outcome
          }
      }
  }

fn read_place (preceding : Int) (text : Bytes) : Result Bytes Place =
  match bytes_to_list text {
    Nil ↦ Err Bytes Place (invalid_pattern text);
    Cons first rest ↦
      match first {
        47 ↦ read_expression True text first rest;
        37 ↦ read_expression False text first rest;
        _ ↦
          match unsigned (read_integer (Cons UInt8 first rest)) {
            None ↦ Err Bytes Place (invalid_pattern text);
            Some line ↦ line_place preceding text line
          }
      }
  }

fn invalid_pattern (text : Bytes) : Bytes =
  bytes_concat (quote_operand_bytes text) b": invalid pattern"

fn line_place (preceding : Int) (text : Bytes) (line : Int) : Result Bytes Place =
  match line {
    0 ↦ Err Bytes Place (bytes_concat text b": line number must be greater than zero");
    _ ↦
      match leq_int preceding line {
        True ↦ Ok Bytes Place (AtLine line);
        False ↦
          Err
            Bytes
            Place
            (bytes_concat
              (around b"line number " (quote_operand_bytes text) b" is smaller than")
              (bytes_concat b" preceding line number, " (decimal preceding)))
      }
  }

fn read_expression
      (keep : Bool) (text : Bytes) (delimiter : UInt8) (octets : List UInt8)
    : Result Bytes Place =
  match split_at_last delimiter octets {
    None ↦
      Err
        Bytes
        Place
        (bytes_concat text (around b": closing delimiter '" (single delimiter) b"' missing"));
    Some halves ↦
      match halves {
        MkHalves expression offset ↦
          match basic_regex expression {
            Err reason ↦
              Err
                Bytes
                Place
                (bytes_concat
                  (quote_operand_bytes text)
                  (bytes_concat
                    b": invalid regular expression: "
                    (basic_regex_error_text reason)));
            Ok read ↦
              match read_offset offset {
                None ↦
                  Err
                    Bytes
                    Place
                    (bytes_concat
                      (quote_operand_bytes text)
                      b": integer expected after delimiter");
                Some lines ↦ Ok Bytes Place (AtMatch keep read lines)
              }
          }
      }
  }

fn read_offset (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ Some Int 0;
    Cons _ _ ↦
      match read_integer octets {
        NotInteger ↦ None Int;
        MkInteger _ number ↦ limited (sub_int (sub_int 0 largest) 1) number
      }
  }

-- What comes before the last delimiter, and what comes after it.
data Halves = MkHalves (List UInt8) (List UInt8)

fn split_at_last (delimiter : UInt8) (octets : List UInt8) : Option Halves =
  match octets {
    Nil ↦ None Halves;
    Cons first rest ↦
      match split_at_last delimiter rest {
        Some later ↦
          match later {
            MkHalves before after ↦ Some Halves (MkHalves (Cons UInt8 first before) after)
          };
        None ↦
          match eq_int (uint8_to_int first) (uint8_to_int delimiter) {
            True ↦ Some Halves (MkHalves (Nil UInt8) rest);
            False ↦ None Halves
          }
      }
  }

fn starts_with (octet : Int) (text : Bytes) : Bool =
  match bytes_to_list text {
    Nil ↦ False;
    Cons first _ ↦ eq_int (uint8_to_int first) octet
  }

-- Reads `{N}` or `{*}`, whose brace is known to be there. GNU's message puts
-- the closing brace after the quotes.
fn read_times (text : Bytes) : Result Bytes Times =
  let inner : Int =
    sub_int (bytes_length text) 1
  in
    match part text inner 1 {
      b"}" ↦
        match part text 1 (sub_int inner 1) {
          b"*" ↦ Ok Bytes Times Always;
          _ ↦
            match unsigned (read_integer (bytes_to_list (part text 1 (sub_int inner 1)))) {
              Some times ↦ Ok Bytes Times (MoreTimes times);
              None ↦
                Err
                  Bytes
                  Times
                  (bytes_concat
                    (quote_operand_bytes (part text 0 inner))
                    b"}: integer required between '{' and '}'")
            }
        };
      _ ↦
        Err
          Bytes
          Times
          (bytes_concat (quote_operand_bytes text) b": '}' is required in repeat count")
    }
```

## Numbers

A number is decimal digits, with blanks and one sign before them if wanted. A
line number and a repeat count take no minus sign, not even in `-0`. In a
pattern, numbers beyond 64 bits are refused as GNU refuses them.

```ken
-- Whether there is a minus sign, and the number with its sign.
data Integer = NotInteger | MkInteger Bool Int

fn read_integer (octets : List UInt8) : Integer =
  match octets {
    Nil ↦ NotInteger;
    Cons first rest ↦
      match byte_member (bytes_to_list b" \t\n\x0b\x0c\r") first {
        True ↦ read_integer rest;
        False ↦
          match first {
            43 ↦ signed False (read_digits rest);
            45 ↦ signed True (read_digits rest);
            _ ↦ signed False (read_digits octets)
          }
      }
  }

fn signed (minus : Bool) (digits : Option Int) : Integer =
  match digits {
    None ↦ NotInteger;
    Some number ↦
      match minus {
        False ↦ MkInteger minus number;
        True ↦ MkInteger minus (sub_int 0 number)
      }
  }

fn read_digits (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ None Int;
    Cons _ _ ↦ more_digits 0 octets
  }

fn more_digits (number : Int) (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ Some Int number;
    Cons octet rest ↦
      let digit : Int =
        sub_int (uint8_to_int octet) 48
      in
        match in_range 0 9 digit {
          False ↦ None Int;
          True ↦ more_digits (add_int (mul_int number 10) digit) rest
        }
  }

const largest : Int = 9223372036854775807

fn unsigned (number : Integer) : Option Int =
  match number {
    NotInteger ↦ None Int;
    MkInteger minus value ↦
      match minus {
        True ↦ None Int;
        False ↦ limited 0 value
      }
  }

fn limited (least : Int) (number : Int) : Option Int =
  match in_range least largest number {
    True ↦ Some Int number;
    False ↦ None Int
  }

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))

-- Zeros before a number, up to this many digits.
fn padded (digits : Int) (number : Bytes) : Bytes =
  bytes_concat (zeros (sub_int digits (bytes_length number))) number

fn zeros (count : Int) : Bytes =
  match leq_int count 0 {
    True ↦ b"";
    False ↦ part (doubled eight b"0") 0 count
  }

-- 256 octets for `eight`, which is not below `digits_limit`.
fn doubled (times : Nat) (octets : Bytes) : Bytes =
  match times {
    Zero ↦ octets;
    Suc fewer ↦ doubled fewer (bytes_concat octets octets)
  }
```

## Reading lines

A line is its octets with the LF that ends it. The last line may have none. The
input arrives in chunks of at most 8192 octets. `Data.Text.Lines` cuts a chunk
into lines, and a line that crosses the end of a chunk is put together again.

The tool stands between two lines. `behind` are the lines that it has passed and
not written yet, because a later cut may still lie before them. `ahead` are the
lines that it has read and not passed.

```ken
const chunk_capacity : Int = 8192

data Chunk = EndOfInput | Octets Bytes | ReadFailed Bytes

-- Reads the chunk at an offset. Standard input ignores the offset.
const Source : Type = Int → HostIO AFull Chunk

-- The start of a line whose end has not been read, the offset of the next read,
-- and whether the input has ended.
data Supply = MkSupply Bytes Int Bool

-- `behind`, the newest first; `ahead`, the oldest first; the number of the last
-- line that was passed; and the supply.
data Text = MkText (List Bytes) (List Bytes) Int Supply

const at_the_start : Text = MkText (Nil Bytes) (Nil Bytes) 0 (MkSupply b"" 0 False)

-- Makes sure that there is a line ahead, unless the input has no more.
proc ready
      (source : Source) (text : Text)
    : HostIO AFull (Result Bytes Text)
    visits [FS, Console] =
  match text {
    MkText behind ahead passed supply ↦
      match ahead {
        Cons _ _ ↦ host_pure AFull (Result Bytes Text) (Ok Bytes Text text);
        Nil ↦
          match supply {
            MkSupply _ _ ended ↦
              match ended {
                True ↦ host_pure AFull (Result Bytes Text) (Ok Bytes Text text);
                False ↦
                  repeat
                    Supply
                    (Result Bytes Text)
                    (read_more source behind passed)
                    endless
                    supply
                    (λ_.
                      host_pure
                        AFull
                        (Result Bytes Text)
                        (Err Bytes Text (read_error (errno_text 27))))
              }
          }
      }
  }

proc read_more
      (source : Source) (behind : List Bytes) (passed : Int) (supply : Supply)
    : HostIO AFull (Turn Supply (Result Bytes Text))
    visits [FS, Console] =
  match supply {
    MkSupply started offset _ ↦
      host_bind
        AFull
        Chunk
        (Turn Supply (Result Bytes Text))
        (source offset)
        (λobserved.
          host_pure
            AFull
            (Turn Supply (Result Bytes Text))
            (match observed {
              ReadFailed why ↦
                Done Supply (Result Bytes Text) (Err Bytes Text (read_error why));
              EndOfInput ↦
                Done
                  Supply
                  (Result Bytes Text)
                  (Ok
                    Bytes
                    Text
                    (MkText behind (last_line started) passed (MkSupply b"" offset True)));
              Octets chunk ↦
                let after : Int =
                  add_int offset (bytes_length chunk)
                in
                  match finished_lines (split_lines (bytes_to_list chunk)) {
                    MkLines lines rest ↦
                      match lines {
                        Nil ↦
                          Again
                            Supply
                            (Result Bytes Text)
                            (MkSupply (bytes_concat started rest) after False);
                        Cons first more ↦
                          Done
                            Supply
                            (Result Bytes Text)
                            (Ok
                              Bytes
                              Text
                              (MkText
                                behind
                                (Cons Bytes (bytes_concat started first) more)
                                passed
                                (MkSupply rest after False)))
                      }
                  }
            }))
  }

fn read_error (why : Bytes) : Bytes = bytes_concat b"read error: " why

fn last_line (started : Bytes) : List Bytes =
  match started {
    b"" ↦ Nil Bytes;
    _ ↦ Cons Bytes started (Nil Bytes)
  }

-- The lines that end in a chunk, and what follows the last of them.
data Lines = MkLines (List Bytes) Bytes

-- Only the last record of `split_lines` can be without an LF.
fn finished_lines (records : List (List UInt8)) : Lines =
  match records {
    Nil ↦ MkLines (Nil Bytes) b"";
    Cons octets more ↦
      let line : Bytes =
        list_to_bytes octets
      in
        match more {
          Nil ↦
            match part line (sub_int (bytes_length line) 1) 1 {
              b"\n" ↦ MkLines (Cons Bytes line (Nil Bytes)) b"";
              _ ↦ MkLines (Nil Bytes) line
            };
          Cons _ _ ↦
            match finished_lines more {
              MkLines lines after ↦ MkLines (Cons Bytes line lines) after
            }
        }
  }

fn part (octets : Bytes) (start : Int) (length : Int) : Bytes =
  match bytes_slice octets start length {
    None ↦ octets;
    Some found ↦ found
  }

proc stdin_chunk (_offset : Int) : HostIO AFull Chunk visits [Console] =
  host_bind
    AFull
    (Result IOError ReadResult)
    Chunk
    (host_console AFull (Result IOError ReadResult) (read ConsoleStream.Stdin chunk_capacity))
    (λobserved.
      host_pure
        AFull
        Chunk
        (match observed {
          Err cause ↦ ReadFailed (io_error_text cause);
          Ok ReadResult.Eof ↦ EndOfInput;
          Ok (ReadResult.Chunk octets) ↦ Octets octets
        }))

proc file_chunk
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (offset : Int)
    : HostIO AFull Chunk
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError ReadProgress)
    Chunk
    (readAt AFull file offset buffer (MkBufferWindow 0 chunk_capacity))
    (λobserved.
      match observed {
        Err e ↦ host_pure AFull Chunk (ReadFailed (resource_reason e));
        Ok ReadProgress.ReadEof ↦ host_pure AFull Chunk EndOfInput;
        Ok (ReadProgress.ReadSome span _) ↦
          host_bind
            AFull
            (Result ResourceError Bytes)
            Chunk
            (freeze AFull buffer span)
            (λfrozen.
              host_pure
                AFull
                Chunk
                (match frozen {
                  Err e ↦ ReadFailed (resource_reason e);
                  Ok octets ↦ Octets octets
                }))
      })
```

## Writing a piece

A piece is written in blocks of 4096 octets, as GNU writes it. A line is gathered
with those before it while they fit in one block together. If they do not, every
full block is written at once, and the rest waits. What still waits at the end of
the piece is written when the piece is closed. A first line that fills a block
exactly does not wait.

The blocks decide which message a failed write gets. One that fails while the
piece is still being cut is a `write error for` the piece, and one that fails at
the end is reported like a failed close, with the name alone. 4096 octets is the
block of the file systems tried here. GNU may use another size on another one.

A writer takes which of the two it is, the offset in the piece and the octets, and
answers with a message if it fails. The lines that `%REGEXP%` skips go to a writer
that drops them.

```ken
data Moment = Cutting | Closing

const Writer : Type = Moment → Int → Bytes → HostIO AFull (Option Bytes)

const block : Int = 4096

-- The octets that wait to be written, and how many are written.
data Out = MkOut Bytes Int

const nothing_out : Out = MkOut b"" 0

fn out_size (out : Out) : Int =
  match out {
    MkOut waiting written ↦ add_int written (bytes_length waiting)
  }

proc add
      (writer : Writer) (out : Out) (line : Bytes)
    : HostIO AFull (Result Bytes Out)
    visits [FS, Console] =
  match out {
    MkOut waiting written ↦
      let more : Out =
        MkOut (bytes_concat waiting line) written
      in
        match waits (add_int written (bytes_length waiting)) more {
          True ↦ host_pure AFull (Result Bytes Out) (Ok Bytes Out more);
          False ↦
            repeat
              Out
              (Result Bytes Out)
              (write_full writer)
              endless
              more
              (λ_. host_pure AFull (Result Bytes Out) (Err Bytes Out (errno_text 27)))
        }
  }

-- Whether what is gathered fits in one block. `before` is the size of the piece
-- without the last line.
fn waits (before : Int) (gathered : Out) : Bool =
  match gathered {
    MkOut waiting _ ↦
      match before {
        0 ↦ leq_int (add_int (bytes_length waiting) 1) block;
        _ ↦ leq_int (bytes_length waiting) block
      }
  }

proc write_full
      (writer : Writer) (out : Out)
    : HostIO AFull (Turn Out (Result Bytes Out))
    visits [FS, Console] =
  match out {
    MkOut waiting written ↦
      let left : Int =
        sub_int (bytes_length waiting) block
      in
        match leq_int 0 left {
          False ↦ done Out (Result Bytes Out) (Ok Bytes Out out);
          True ↦
            host_bind
              AFull
              (Option Bytes)
              (Turn Out (Result Bytes Out))
              (writer Cutting written (part waiting 0 block))
              (λfailed.
                host_pure
                  AFull
                  (Turn Out (Result Bytes Out))
                  (match failed {
                    Some why ↦ Done Out (Result Bytes Out) (Err Bytes Out why);
                    None ↦
                      Again
                        Out
                        (Result Bytes Out)
                        (MkOut (part waiting block left) (add_int written block))
                  }))
        }
  }

proc add_all
      (writer : Writer) (out : Out) (lines : List Bytes)
    : HostIO AFull (Result Bytes Out)
    visits [FS, Console] =
  match lines {
    Nil ↦ host_pure AFull (Result Bytes Out) (Ok Bytes Out out);
    Cons line more ↦
      host_bind
        AFull
        (Result Bytes Out)
        (Result Bytes Out)
        (add writer out line)
        (λadded.
          match added {
            Err why ↦ host_pure AFull (Result Bytes Out) (Err Bytes Out why);
            Ok grown ↦ add_all writer grown more
          })
  }

fn drop_octets
      (_moment : Moment) (_offset : Int) (_octets : Bytes)
    : HostIO AFull (Option Bytes) =
  host_pure AFull (Option Bytes) (None Bytes)
```

## Cutting

One use of a pattern moves the tool to the next cut and writes the lines before
it. What happens there decides where the next search starts:

- After a match, the next search starts at the line after the matching one. With
  an offset of N lines after the match, it starts at the line after the cut. So
  the line at the cut is passed, and `/a/ '{*}'` does not find the same line
  again.
- After a line number the line at the cut is not passed. So `3 /a/` finds a match
  in line 3 and makes an empty piece.
- A line number at or before the cut that was made last makes an empty piece and
  moves nothing.

Without `--suppress-matched`, a line number needs a line after the last one
passed. With it, that line must be there before the cut and is not asked for
afterwards. So on 7 lines `8` is an error, but `--suppress-matched 8` is not.

```ken
-- Why a cut could not be made: the pattern found no place (`Refused`, or `Late`
-- if the piece is already closed), the input failed, or the piece did. After
-- `Unwritten`, the piece's size means nothing.
data Trouble = Refused Bytes | Late Bytes | Unreadable Bytes | Unwritten Bytes

-- `Moved`: the cut is made. `AllWritten`: the input is over, which ends the run
-- without an error.
data Move = Moved | AllWritten | Halted Trouble

data Passage = MkPassage Text Out Move

-- One use of a pattern. `repetition` is 0 for the first.
proc make_cut
      (source : Source)
      (suppress : Bool)
      (pattern : Pattern)
      (repetition : Int)
      (text : Text)
      (writer : Writer)
    : HostIO AFull Passage
    visits [FS, Console] =
  match pattern {
    MkPattern name place times ↦
      let repeated : Bytes =
        match repetition {
          0 ↦ b"";
          _ ↦ bytes_concat b" on repetition " (decimal repetition)
        }
      in
        match place {
          AtLine line ↦
            cut_at_line
              source
              suppress
              (Refused (around name b": line number out of range" repeated))
              (mul_int line (add_int repetition 1))
              text
              writer;
          AtMatch _ expression offset ↦
            cut_at_match
              source
              suppress
              expression
              offset
              (match times {
                Always ↦ AllWritten;
                MoreTimes _ ↦ Halted (Refused (around name b": match not found" repeated))
              })
              (Refused (bytes_concat name b": line number out of range"))
              text
              writer
        }
  }

proc cut_at_line
      (source : Source)
      (suppress : Bool)
      (missing : Trouble)
      (line : Int)
      (text : Text)
      (writer : Writer)
    : HostIO AFull Passage
    visits [FS, Console] =
  let cut : Text → HostIO AFull Passage =
    λstart. write_lines source writer start nothing_out (sub_int line (first_unwritten start))
  in
    match suppress {
      False ↦
        and_then
          (cut text)
          missing
          (λreached out. with_line source (if_late reached missing) reached out);
      True ↦
        and_then
          (with_line source missing text nothing_out)
          missing
          (λstart _.
            and_then (cut start) missing (λreached out. without_first source reached out))
    }

-- GNU removes an empty piece before it reports that no line follows the cut, but
-- after it if no line is left at all.
fn if_late (text : Text) (missing : Trouble) : Trouble =
  match text {
    MkText behind _ _ _ ↦
      match behind {
        Nil ↦ missing;
        Cons _ _ ↦
          match missing {
            Refused why ↦ Late why;
            Late _ ↦ missing;
            Unreadable _ ↦ missing;
            Unwritten _ ↦ missing
          }
      }
  }

-- Goes on after a cut that was made. If the input ended before it, there is no
-- line to cut at, and `missing` says so.
proc and_then
      (first : HostIO AFull Passage)
      (missing : Trouble)
      (next : Text → Out → HostIO AFull Passage)
    : HostIO AFull Passage
    visits [FS, Console] =
  host_bind
    AFull
    Passage
    Passage
    first
    (λpassage.
      match passage {
        MkPassage text out move ↦
          match move {
            Moved ↦ next text out;
            AllWritten ↦ host_pure AFull Passage (MkPassage text out (Halted missing));
            Halted _ ↦ host_pure AFull Passage passage
          }
      })

fn first_unwritten (text : Text) : Int =
  match text {
    MkText behind _ passed _ ↦ sub_int (add_int passed 1) (count_of behind)
  }

fn count_of (lines : List Bytes) : Int =
  match lines {
    Nil ↦ 0;
    Cons _ more ↦ add_int 1 (count_of more)
  }

-- Asks for a line ahead.
proc with_line
      (source : Source) (missing : Trouble) (text : Text) (out : Out)
    : HostIO AFull Passage
    visits [FS, Console] =
  host_bind
    AFull
    (Result Bytes Text)
    Passage
    (ready source text)
    (λobserved.
      host_pure
        AFull
        Passage
        (match observed {
          Err why ↦ MkPassage text out (Halted (Unreadable why));
          Ok fresh ↦
            match next_line fresh {
              None ↦ MkPassage fresh out (Halted missing);
              Some _ ↦ MkPassage fresh out Moved
            }
        }))

-- The line ahead, and the text without it.
data Next = MkNext Bytes (Bool → Text)

fn next_line (text : Text) : Option Next =
  match text {
    MkText behind ahead passed supply ↦
      match ahead {
        Nil ↦ None Next;
        Cons line more ↦
          Some
            Next
            (MkNext
              line
              (λkept.
                match kept {
                  True ↦ MkText (Cons Bytes line behind) more (add_int passed 1) supply;
                  False ↦ MkText behind more (add_int passed 1) supply
                }))
      }
  }

-- Passes the line at the cut, if there is one, and keeps it.
proc pass_line
      (source : Source) (text : Text) (out : Out)
    : HostIO AFull Passage
    visits [FS, Console] =
  host_bind
    AFull
    (Result Bytes Text)
    Passage
    (ready source text)
    (λobserved.
      host_pure
        AFull
        Passage
        (match observed {
          Err why ↦ MkPassage text out (Halted (Unreadable why));
          Ok fresh ↦
            match next_line fresh {
              None ↦ MkPassage fresh out Moved;
              Some next ↦
                match next {
                  MkNext _ past ↦ MkPassage (past True) out Moved
                }
            }
        }))

-- Leaves out the first line that is not written yet.
proc without_first
      (source : Source) (text : Text) (out : Out)
    : HostIO AFull Passage
    visits [FS, Console] =
  match text {
    MkText behind _ _ _ ↦
      match behind {
        Cons _ _ ↦ host_pure AFull Passage (MkPassage (forget_oldest text) out Moved);
        Nil ↦
          host_bind
            AFull
            Passage
            Passage
            (pass_line source text out)
            (λpassage.
              host_pure
                AFull
                Passage
                (match passage {
                  MkPassage reached kept move ↦ MkPassage (forget_oldest reached) kept move
                }))
      }
  }

fn forget_oldest (text : Text) : Text =
  match text {
    MkText behind ahead passed supply ↦
      match take_oldest 1 behind {
        MkTaken _ left ↦ MkText left ahead passed supply
      }
  }

-- Lines from the oldest on, and the lines that are left, the newest first.
data Taken = MkTaken (List Bytes) (List Bytes)

fn take_oldest (count : Int) (behind : List Bytes) : Taken =
  match behind {
    Nil ↦ MkTaken (Nil Bytes) behind;
    Cons _ _ ↦ take_first count (reverse Bytes behind)
  }

fn take_first (count : Int) (lines : List Bytes) : Taken =
  match lines {
    Nil ↦ MkTaken lines lines;
    Cons line more ↦
      match leq_int count 0 {
        True ↦ MkTaken (Nil Bytes) (reverse Bytes lines);
        False ↦
          match take_first (sub_int count 1) more {
            MkTaken taken left ↦ MkTaken (Cons Bytes line taken) left
          }
      }
  }

-- Writes this many of the lines that are not written yet, or fewer if the input
-- ends. A negative number is taken as 0.
proc write_lines
      (source : Source) (writer : Writer) (text : Text) (out : Out) (count : Int)
    : HostIO AFull Passage
    visits [FS, Console] =
  match text {
    MkText behind ahead passed supply ↦
      match take_oldest count behind {
        MkTaken lines left ↦
          host_bind
            AFull
            (Result Bytes Out)
            Passage
            (add_all writer out lines)
            (λadded.
              match added {
                Err why ↦ host_pure AFull Passage (MkPassage text out (Halted (Unwritten why)));
                Ok grown ↦
                  copy_lines
                    source
                    writer
                    (MkText left ahead passed supply)
                    grown
                    (Some Int (sub_int count (count_of behind)))
              })
      }
  }

-- Writes this many of the lines ahead, or all of them.
proc copy_lines
      (source : Source) (writer : Writer) (text : Text) (out : Out) (count : Option Int)
    : HostIO AFull Passage
    visits [FS, Console] =
  repeat
    Copying
    Passage
    (copy_line source writer)
    endless
    (MkCopying count text out)
    (λ_. host_pure AFull Passage (MkPassage text out (Halted (Unreadable (errno_text 27)))))

data Copying = MkCopying (Option Int) Text Out

proc copy_line
      (source : Source) (writer : Writer) (copying : Copying)
    : HostIO AFull (Turn Copying Passage)
    visits [FS, Console] =
  match copying {
    MkCopying count text out ↦
      match is_enough count {
        True ↦ done Copying Passage (MkPassage text out Moved);
        False ↦
          host_bind
            AFull
            (Result Bytes Text)
            (Turn Copying Passage)
            (ready source text)
            (λobserved.
              match observed {
                Err why ↦ done Copying Passage (MkPassage text out (Halted (Unreadable why)));
                Ok fresh ↦
                  match next_line fresh {
                    None ↦ done Copying Passage (MkPassage fresh out AllWritten);
                    Some next ↦
                      match next {
                        MkNext line past ↦
                          host_bind
                            AFull
                            (Result Bytes Out)
                            (Turn Copying Passage)
                            (add writer out line)
                            (λadded.
                              host_pure
                                AFull
                                (Turn Copying Passage)
                                (match added {
                                  Err why ↦
                                    Done
                                      Copying
                                      Passage
                                      (MkPassage fresh out (Halted (Unwritten why)));
                                  Ok grown ↦
                                    Again
                                      Copying
                                      Passage
                                      (MkCopying (one_less count) (past False) grown)
                                }))
                      }
                  }
              })
      }
  }

fn is_enough (count : Option Int) : Bool =
  match count {
    None ↦ False;
    Some number ↦ leq_int number 0
  }

fn one_less (count : Option Int) : Option Int =
  match count {
    None ↦ None Int;
    Some number ↦ Some Int (sub_int number 1)
  }

proc write_rest
      (source : Source) (text : Text) (writer : Writer)
    : HostIO AFull Passage
    visits [FS, Console] =
  match text {
    MkText behind ahead passed supply ↦
      host_bind
        AFull
        (Result Bytes Out)
        Passage
        (add_all writer nothing_out (reverse Bytes behind))
        (λadded.
          match added {
            Err why ↦
              host_pure AFull Passage (MkPassage text nothing_out (Halted (Unwritten why)));
            Ok grown ↦
              copy_lines source writer (MkText (Nil Bytes) ahead passed supply) grown (None Int)
          })
  }
```

A search goes from line to line. If the cut cannot lie before the match, a line
that does not match is written at once. With a negative offset it may still
belong to the next piece, so the tool holds it until the match is found.

```ken
proc cut_at_match
      (source : Source)
      (suppress : Bool)
      (expression : Regex (Item ByteClass))
      (offset : Int)
      (unmatched : Move)
      (missing : Trouble)
      (text : Text)
      (writer : Writer)
    : HostIO AFull Passage
    visits [FS, Console] =
  let hold : Bool =
    match leq_int 0 offset {
      True ↦ False;
      False ↦ True
    }
  in
    host_bind
      AFull
      Passage
      Passage
      (search source writer expression hold text)
      (λfound.
        match found {
          MkPassage reached out move ↦
            match move {
              Halted _ ↦ host_pure AFull Passage found;
              AllWritten ↦ not_found writer unmatched reached out;
              Moved ↦
                match reached {
                  MkText behind _ _ _ ↦
                    let count : Int =
                      add_int (count_of behind) offset
                    in
                      match leq_int 0 count {
                        False ↦
                          host_pure AFull Passage (MkPassage reached out (Halted missing));
                        True ↦
                          and_then
                            (write_lines source writer reached out count)
                            missing
                            (λcut grown. after_match source suppress cut grown)
                      }
                }
            }
        })

proc after_match
      (source : Source) (suppress : Bool) (text : Text) (out : Out)
    : HostIO AFull Passage
    visits [FS, Console] =
  host_bind
    AFull
    Passage
    Passage
    (pass_line source text out)
    (λpassage.
      host_pure
        AFull
        Passage
        (match suppress {
          False ↦ passage;
          True ↦
            match passage {
              MkPassage reached kept move ↦ MkPassage (forget_oldest reached) kept move
            }
        }))

-- No line matched, and there are no more. The lines that were held belong to
-- this piece.
proc not_found
      (writer : Writer) (unmatched : Move) (text : Text) (out : Out)
    : HostIO AFull Passage
    visits [FS, Console] =
  match text {
    MkText behind ahead passed supply ↦
      host_bind
        AFull
        (Result Bytes Out)
        Passage
        (add_all writer out (reverse Bytes behind))
        (λadded.
          host_pure
            AFull
            Passage
            (match added {
              Err why ↦ MkPassage text out (Halted (Unwritten why));
              Ok grown ↦ MkPassage (MkText (Nil Bytes) ahead passed supply) grown unmatched
            }))
  }

-- Stops with the matching line ahead, or with `AllWritten` at the end.
proc search
      (source : Source)
      (writer : Writer)
      (expression : Regex (Item ByteClass))
      (hold : Bool)
      (text : Text)
    : HostIO AFull Passage
    visits [FS, Console] =
  let go : Text → Out → HostIO AFull Passage =
    λstart out.
      repeat
        Copying
        Passage
        (search_line source writer expression hold)
        endless
        (MkCopying (None Int) start out)
        (λ_.
          host_pure AFull Passage (MkPassage start out (Halted (Unreadable (errno_text 27)))))
  in
    match hold {
      True ↦ go text nothing_out;
      False ↦
        and_then
          (write_lines source writer text nothing_out (behind_count text))
          (Unreadable (errno_text 5))
          go
    }

fn behind_count (text : Text) : Int =
  match text {
    MkText behind _ _ _ ↦ count_of behind
  }

proc search_line
      (source : Source)
      (writer : Writer)
      (expression : Regex (Item ByteClass))
      (hold : Bool)
      (copying : Copying)
    : HostIO AFull (Turn Copying Passage)
    visits [FS, Console] =
  match copying {
    MkCopying count text out ↦
      host_bind
        AFull
        (Result Bytes Text)
        (Turn Copying Passage)
        (ready source text)
        (λobserved.
          match observed {
            Err why ↦ done Copying Passage (MkPassage text out (Halted (Unreadable why)));
            Ok fresh ↦
              match next_line fresh {
                None ↦ done Copying Passage (MkPassage fresh out AllWritten);
                Some next ↦
                  match next {
                    MkNext line past ↦
                      match basic_regex_search expression (without_lf (bytes_to_list line)) {
                        True ↦ done Copying Passage (MkPassage fresh out Moved);
                        False ↦
                          match hold {
                            True ↦
                              host_pure
                                AFull
                                (Turn Copying Passage)
                                (Again Copying Passage (MkCopying count (past True) out));
                            False ↦
                              host_bind
                                AFull
                                (Result Bytes Out)
                                (Turn Copying Passage)
                                (add writer out line)
                                (λadded.
                                  host_pure
                                    AFull
                                    (Turn Copying Passage)
                                    (match added {
                                      Err why ↦
                                        Done
                                          Copying
                                          Passage
                                          (MkPassage fresh out (Halted (Unwritten why)));
                                      Ok grown ↦
                                        Again
                                          Copying
                                          Passage
                                          (MkCopying count (past False) grown)
                                    }))
                          }
                      }
                  }
              }
          })
  }

-- The expression sees a line without its LF, which can only be the last octet.
fn without_lf (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match octet {
        10 ↦ Nil UInt8;
        _ ↦ Cons UInt8 octet (without_lf rest)
      }
  }
```

## One piece after another

A piece's size is printed when the piece is closed, also when the cut that ended
it failed. With `-z` an empty piece is made, then removed, and the next piece
gets its number, so an old file of that name is gone as with GNU.

A piece that cannot be removed is reported, and the run goes on: the next piece is
written to the same file. That alone does not change the exit code. A piece that
is already gone is not reported.

After an error the pieces of this run are removed, unless `-k` is given. That
does not bring back a file that a piece has replaced.

```ken
data Manner = MkManner Bytes Int Bool Bool Bool Bool

-- The patterns that are left, how often the first of them was used, the pieces,
-- newest first, how many they are, what became of the lines for standard output,
-- and the text.
data Run = MkRun (List Pattern) Int (List Bytes) Int LostOutput Text

proc csplit_settled
      (cap : Cap AFull) (settings : Settings)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings prefix digits keep quiet elide suppress operands ↦
      match reverse Bytes operands {
        Nil ↦ finish_early (misuse b"missing operand");
        Cons file patterns ↦
          match patterns {
            Nil ↦
              finish_early
                (misuse (bytes_concat b"missing operand after " (quote_operand_bytes file)));
            Cons _ _ ↦
              with_input
                cap
                file
                (λbuffer source.
                  read_and_cut
                    cap
                    buffer
                    (MkManner prefix digits keep quiet elide suppress)
                    patterns
                    source)
          }
      }
  }

proc read_and_cut
      (cap : Cap AFull)
      (buffer : BufferHandle)
      (manner : Manner)
      (arguments : List Bytes)
      (source : Source)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match read_patterns 0 arguments {
    MkReading warnings outcome ↦
      host_bind
        AFull
        Unit
        ExitCode
        (report_all warnings)
        (λ_.
          match outcome {
            Err refusal ↦ complain refusal;
            Ok patterns ↦
              repeat
                Run
                ExitCode
                (next_piece cap buffer manner source)
                endless
                (MkRun patterns 0 (Nil Bytes) 0 NoneLost at_the_start)
                (λ_. complain (errno_text 27))
          })
  }

proc next_piece
      (cap : Cap AFull) (buffer : BufferHandle) (manner : Manner) (source : Source) (run : Run)
    : HostIO AFull (Turn Run ExitCode)
    visits [FS, Console] =
  match manner {
    MkManner prefix digits _ _ _ suppress ↦
      match run {
        MkRun patterns repetition made count output text ↦
          let name : Bytes =
            piece_name prefix digits count
          in
            match patterns {
              Nil ↦
                host_bind
                  AFull
                  Opened
                  (Turn Run ExitCode)
                  (in_file cap buffer name (write_rest source text))
                  (λopened. after_piece cap manner run name opened);
              Cons pattern _ ↦
                match keeps_lines pattern {
                  True ↦
                    host_bind
                      AFull
                      Opened
                      (Turn Run ExitCode)
                      (in_file
                        cap
                        buffer
                        name
                        (make_cut source suppress pattern repetition text))
                      (λopened. after_piece cap manner run name opened);
                  False ↦
                    host_bind
                      AFull
                      Passage
                      (Turn Run ExitCode)
                      (make_cut
                        source
                        suppress
                        pattern
                        repetition
                        text
                        (λmoment offset octets. drop_octets moment offset octets))
                      (λpassage. after_move cap manner (with_read_error passage run) passage)
                }
            }
      }
  }

fn keeps_lines (pattern : Pattern) : Bool =
  match pattern {
    MkPattern _ place _ ↦
      match place {
        AtLine _ ↦ True;
        AtMatch keep _ _ ↦ keep
      }
  }

fn piece_name (prefix : Bytes) (digits : Int) (count : Int) : Bytes =
  bytes_concat prefix (padded digits (decimal count))

-- Prints the size, or removes an empty piece, and then goes on. An empty piece at
-- which the run stops is removed after the reason is reported, or before a `Late`
-- one, also under `-k`.
proc after_piece
      (cap : Cap AFull) (manner : Manner) (run : Run) (name : Bytes) (opened : Opened)
    : HostIO AFull (Turn Run ExitCode)
    visits [FS, Console] =
  match opened {
    NotOpened why ↦ stop_run cap manner (with_message run) (Nil Bytes) why;
    WasOpened passage ↦
      match passage {
        MkPassage text out move ↦
          match is_unwritten move {
            True ↦ after_move cap manner (with_piece name run) passage;
            False ↦
              match manner {
                MkManner _ _ _ quiet elide _ ↦
                  match elided elide (out_size out) {
                    True ↦
                      match trouble_of move {
                        Some why ↦
                          stop_run
                            cap
                            manner
                            (with_read_error passage run)
                            (Cons Bytes name (Nil Bytes))
                            why;
                        None ↦
                          host_bind
                            AFull
                            Run
                            (Turn Run ExitCode)
                            (remove_all cap (Cons Bytes name (Nil Bytes)) run)
                            (λremoved. after_move cap manner removed passage)
                      };
                    False ↦
                      host_bind
                        AFull
                        (Result IOError Unit)
                        (Turn Run ExitCode)
                        (print_size quiet (out_size out))
                        (λwritten.
                          after_move
                            cap
                            manner
                            (with_write written (with_piece name (with_read_error passage run)))
                            passage)
                  }
              }
          }
      }
  }

fn is_unwritten (move : Move) : Bool =
  match move {
    Moved ↦ False;
    AllWritten ↦ False;
    Halted trouble ↦
      match trouble {
        Refused _ ↦ False;
        Late _ ↦ False;
        Unreadable _ ↦ False;
        Unwritten _ ↦ True
      }
  }

-- What to report before an empty piece is removed.
fn trouble_of (move : Move) : Option Bytes =
  match move {
    Moved ↦ None Bytes;
    AllWritten ↦ None Bytes;
    Halted trouble ↦
      match trouble {
        Refused why ↦ Some Bytes why;
        Late _ ↦ None Bytes;
        Unreadable why ↦ Some Bytes why;
        Unwritten why ↦ Some Bytes why
      }
  }

fn elided (elide : Bool) (size : Int) : Bool =
  match elide {
    False ↦ False;
    True ↦ eq_int size 0
  }

proc print_size
      (quiet : Bool) (size : Int)
    : HostIO AFull (Result IOError Unit)
    visits [Console] =
  match quiet {
    True ↦ host_pure AFull (Result IOError Unit) (Ok IOError Unit MkUnit);
    False ↦ put (bytes_concat (decimal size) b"\n")
  }

fn with_piece (name : Bytes) (run : Run) : Run =
  match run {
    MkRun patterns repetition made count output text ↦
      MkRun patterns repetition (Cons Bytes name made) (add_int count 1) output text
  }

fn with_write (written : Result IOError Unit) (run : Run) : Run =
  match run {
    MkRun patterns repetition made count output text ↦
      MkRun patterns repetition made count (after_write written output) text
  }

fn with_message (run : Run) : Run =
  match run {
    MkRun patterns repetition made count output text ↦
      MkRun patterns repetition made count (after_message output) text
  }

-- GNU reports a read error at once, and then prints the size of the piece.
fn with_read_error (passage : Passage) (run : Run) : Run =
  match passage {
    MkPassage _ _ move ↦
      match move {
        Moved ↦ run;
        AllWritten ↦ run;
        Halted trouble ↦
          match trouble {
            Refused _ ↦ run;
            Late _ ↦ run;
            Unreadable _ ↦ with_message run;
            Unwritten _ ↦ run
          }
      }
  }

proc after_move
      (cap : Cap AFull) (manner : Manner) (run : Run) (passage : Passage)
    : HostIO AFull (Turn Run ExitCode)
    visits [FS, Console] =
  match passage {
    MkPassage text _ move ↦
      match move {
        AllWritten ↦ ended False run;
        Moved ↦ host_pure AFull (Turn Run ExitCode) (Again Run ExitCode (next_use text run));
        Halted trouble ↦
          match trouble {
            Refused why ↦ stop_run cap manner run (Nil Bytes) why;
            Late why ↦ stop_run cap manner run (Nil Bytes) why;
            Unreadable why ↦ stop_run cap manner run (Nil Bytes) why;
            Unwritten why ↦ stop_run cap manner (with_message run) (Nil Bytes) why
          }
      }
  }

fn next_use (text : Text) (run : Run) : Run =
  match run {
    MkRun patterns repetition made count output _ ↦
      match patterns {
        Nil ↦ MkRun patterns 0 made count output text;
        Cons pattern more ↦
          match is_repeated pattern repetition {
            True ↦ MkRun patterns (add_int repetition 1) made count output text;
            False ↦ MkRun more 0 made count output text
          }
      }
  }

fn is_repeated (pattern : Pattern) (repetition : Int) : Bool =
  match pattern {
    MkPattern _ _ times ↦
      match times {
        Always ↦ True;
        MoreTimes number ↦ leq_int (add_int repetition 1) number
      }
  }

-- Reports why, and removes the empty piece and, without `-k`, the others. `run`
-- already tells what the report does to the reason for a lost size.
proc stop_run
      (cap : Cap AFull) (manner : Manner) (run : Run) (empty : List Bytes) (why : Bytes)
    : HostIO AFull (Turn Run ExitCode)
    visits [FS, Console] =
  match manner {
    MkManner _ _ keep _ _ _ ↦
      match run {
        MkRun _ _ made _ _ _ ↦
          host_bind
            AFull
            (Result IOError Unit)
            (Turn Run ExitCode)
            (report why)
            (λ_.
              host_bind
                AFull
                Run
                (Turn Run ExitCode)
                (remove_all cap empty run)
                (λreached.
                  match keep {
                    True ↦ ended True reached;
                    False ↦
                      host_bind
                        AFull
                        Run
                        (Turn Run ExitCode)
                        (remove_all cap made reached)
                        (λlast. ended True last)
                  }))
      }
  }

proc ended (failed : Bool) (run : Run) : HostIO AFull (Turn Run ExitCode) visits [Console] =
  match run {
    MkRun _ _ _ _ output _ ↦
      host_bind
        AFull
        ExitCode
        (Turn Run ExitCode)
        (finish failed output)
        (λcode. done Run ExitCode code)
  }

-- Why the file is still there, if it is.
proc remove (cap : Cap AFull) (name : Bytes) : HostIO AFull (Option Bytes) visits [FS] =
  host_bind
    AFull
    (Result FileError Unit)
    (Option Bytes)
    (host_fs AFull (Result FileError Unit) (remove_file AFull cap name))
    (λremoved.
      host_pure
        AFull
        (Option Bytes)
        (match removed {
          Ok _ ↦ None Bytes;
          Err (MkFileError _ _ cause) ↦
            match is_missing cause {
              True ↦ None Bytes;
              False ↦ Some Bytes (about name (io_error_text cause))
            }
        }))

fn is_missing (cause : IOError) : Bool =
  match cause {
    IOError.NotFound ↦ True;
    IOError.NotDirectory ↦ False;
    IOError.PermissionDenied ↦ False;
    IOError.CapabilityDenied ↦ False;
    IOError.BrokenPipe ↦ False;
    IOError.Interrupted ↦ False;
    IOError.AlreadyExists ↦ False;
    IOError.InvalidInput ↦ False;
    IOError.IsDirectory ↦ False;
    IOError.NotEmpty ↦ False;
    IOError.Unsupported ↦ False;
    IOError.Revoked ↦ False;
    IOError.Other _ ↦ False
  }

proc remove_all
      (cap : Cap AFull) (names : List Bytes) (run : Run)
    : HostIO AFull Run
    visits [FS, Console] =
  match names {
    Nil ↦ host_pure AFull Run run;
    Cons name more ↦
      host_bind
        AFull
        (Option Bytes)
        Run
        (remove cap name)
        (λfailed.
          match failed {
            None ↦ remove_all cap more run;
            Some why ↦
              host_bind
                AFull
                (Result IOError Unit)
                Run
                (report why)
                (λ_. remove_all cap more (with_message run))
          })
  }
```

## Files

Opening a piece's file empties it. As with GNU, nothing stops a piece from
taking the name of the input, and then the input can be lost:

- `csplit xx00 3` empties `xx00` before it has read it, reports that there is no
  line 3, and removes it.
- `csplit xx01 3` cuts a small `xx01` correctly, because it was read before it
  was emptied. Of a larger one only the start is kept, up to 8192 octets here
  and 8190 in GNU. Neither reports that the rest is gone.

Use another prefix for an input with such a name.

One buffer serves every read and every write, because a chunk leaves it as
`Bytes` before it is used again. A `withResource` or `withBuffer` whose release
fails keeps the body's error but not its value, so every body here returns its
result as an error.

GNU opens a directory, makes the first piece, and only then fails to read. The
host refuses to open one, so the tool goes on with an input that cannot be read.

```ken
proc with_input
      (cap : Cap AFull) (file : Bytes) (body : BufferHandle → Source → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      AFull
      ExitCode
      ExitCode
      chunk_capacity
      (λbuffer. as_error ExitCode (open_input cap file buffer (body buffer))))
    (λreleased.
      match released {
        Err e ↦ complain (resource_reason e);
        Ok bracket ↦ input_closed (bracket_end ExitCode bracket)
      })

proc open_input
      (cap : Cap AFull)
      (file : Bytes)
      (buffer : BufferHandle)
      (body : Source → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match file {
    b"-" ↦ body (λoffset. stdin_chunk offset);
    b"" ↦ complain (cannot_open file IOError.NotFound);
    _ ↦
      host_bind
        AFull
        (Result FileError (ResourceBracketResult ExitCode ExitCode))
        ExitCode
        (withResource
          AFull
          ExitCode
          ExitCode
          cap
          file
          ResourceOpenMode.ResourceRead
          (λopened. as_error ExitCode (body (λoffset. file_chunk opened buffer offset))))
        (λreleased.
          match released {
            Ok bracket ↦ input_closed (bracket_end ExitCode bracket);
            Err (MkFileError _ _ cause) ↦
              match is_directory cause {
                False ↦ complain (cannot_open file cause);
                True ↦ body (λoffset. unreadable cause offset)
              }
          })
  }

fn unreadable (cause : IOError) (_offset : Int) : HostIO AFull Chunk =
  host_pure AFull Chunk (ReadFailed (io_error_text cause))

fn is_directory (cause : IOError) : Bool =
  match cause {
    IOError.NotFound ↦ False;
    IOError.NotDirectory ↦ False;
    IOError.PermissionDenied ↦ False;
    IOError.CapabilityDenied ↦ False;
    IOError.BrokenPipe ↦ False;
    IOError.Interrupted ↦ False;
    IOError.AlreadyExists ↦ False;
    IOError.InvalidInput ↦ False;
    IOError.IsDirectory ↦ True;
    IOError.NotEmpty ↦ False;
    IOError.Unsupported ↦ False;
    IOError.Revoked ↦ False;
    IOError.Other _ ↦ False
  }

proc input_closed (closed : End ExitCode) : HostIO AFull ExitCode visits [Console] =
  match closed {
    MkEnd code unreleased ↦
      match unreleased {
        Some e ↦ complain (read_error (resource_reason e));
        None ↦
          host_pure
            AFull
            ExitCode
            (match code {
              None ↦ ExitCode.Failure 1;
              Some given ↦ given
            })
      }
  }

data Opened = NotOpened Bytes | WasOpened Passage

-- Makes the file, lets the body write its piece, and writes what still waits.
proc in_file
      (cap : Cap AFull)
      (buffer : BufferHandle)
      (name : Bytes)
      (body : Writer → HostIO AFull Passage)
    : HostIO AFull Opened
    visits [FS, Console] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult Passage Passage))
    Opened
    (withResource
      AFull
      Passage
      Passage
      cap
      name
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
      (λfile. as_error Passage (write_whole (file_writer name buffer file) body)))
    (λreleased.
      host_pure
        AFull
        Opened
        (match released {
          Err (MkFileError _ _ cause) ↦ NotOpened (about name (io_error_text cause));
          Ok bracket ↦ WasOpened (closed_piece name (bracket_end Passage bracket))
        }))

proc write_whole
      (writer : Writer) (body : Writer → HostIO AFull Passage)
    : HostIO AFull Passage
    visits [FS, Console] =
  host_bind
    AFull
    Passage
    Passage
    (body writer)
    (λpassage.
      match passage {
        MkPassage text out move ↦
          match is_unwritten move {
            True ↦ host_pure AFull Passage passage;
            False ↦
              match out {
                MkOut waiting written ↦
                  host_bind
                    AFull
                    (Option Bytes)
                    Passage
                    (writer Closing written waiting)
                    (λfailed.
                      host_pure
                        AFull
                        Passage
                        (match failed {
                          None ↦ passage;
                          Some why ↦ MkPassage text out (Halted (Unwritten why))
                        }))
              }
          }
      })

fn closed_piece (name : Bytes) (closed : End Passage) : Passage =
  match closed {
    MkEnd passage unreleased ↦
      let lost : Bytes → Passage =
        λwhy. MkPassage at_the_start nothing_out (Halted (Unwritten (about name why)))
      in
        match unreleased {
          Some e ↦ lost (resource_reason e);
          None ↦
            match passage {
              None ↦ lost (errno_text 5);
              Some given ↦ given
            }
        }
  }

proc file_writer
      (name : Bytes)
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
      (moment : Moment)
      (offset : Int)
      (octets : Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    (Option Bytes)
    (writeBytesAt AFull file offset buffer octets)
    (λwritten.
      host_pure
        AFull
        (Option Bytes)
        (match written {
          Err e ↦ Some Bytes (not_written moment name (resource_reason e));
          Ok _ ↦ None Bytes
        }))

fn not_written (moment : Moment) (name : Bytes) (why : Bytes) : Bytes =
  match moment {
    Cutting ↦
      bytes_concat (around b"write error for " (shell_escape_always_bytes name) b": ") why;
    Closing ↦ about name why
  }

-- The value a body returned, and the error of a failed release.
data End r = MkEnd (Option r) (Option ResourceError)

fn bracket_end (r : Type) (bracket : ResourceBracketResult r r) : End r =
  match bracket {
    ResourceBracketOk value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketBodyError value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketReleaseError e ↦ MkEnd r (None r) (Some ResourceError e);
    ResourceBracketBodyAndReleaseError value e ↦ MkEnd r (Some r value) (Some ResourceError e)
  }

proc as_error
      (r : Type) (action : HostIO AFull r)
    : HostIO AFull (ResourceBodyResult r r)
    visits [FS, Console] =
  host_bind
    AFull
    r
    (ResourceBodyResult r r)
    action
    (λvalue. host_pure AFull (ResourceBodyResult r r) (ResourceBodyErr r r value))
```

## Loops

The pieces, the lines of a piece and the chunks of a line have no known number.
`repeat` runs a step until it says `Done`. It is structural recursion on a depth:
each level runs the level below it twice, so 54 levels allow `2^54` steps. Every
step but the last passes a line, reads or writes an octet, or uses a pattern, so
no real run gets there.

```ken
data Turn s r = Again s | Done r

proc repeat
      (s : Type)
      (r : Type)
      (step : s → HostIO AFull (Turn s r))
      (depth : Nat)
      (state : s)
      (next : s → HostIO AFull r)
    : HostIO AFull r
    visits [FS, Console] =
  match depth {
    Suc half ↦ repeat s r step half state (λreached. repeat s r step half reached next);
    Zero ↦
      host_bind
        AFull
        (Turn s r)
        r
        (step state)
        (λturn.
          match turn {
            Done value ↦ host_pure AFull r value;
            Again reached ↦ next reached
          })
  }

fn done (s : Type) (r : Type) (value : r) : HostIO AFull (Turn s r) =
  host_pure AFull (Turn s r) (Done s r value)

const endless : Nat = mul six nine

const six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))

const eight : Nat = Suc (Suc six)

const nine : Nat = Suc eight
```

## Messages

Every message is one line that starts with `csplit: `. A pattern is quoted by
`Data.Text.OperandQuote`, and a file name by `shell_escape_bytes`, which adds
quotes only when a shell would need them. The name in `cannot open` is always
quoted, by `shell_escape_always_bytes`.

A size that cannot be printed does not stop the run, and is reported at the end.
The reason is left out if a message came after the last lost size. GNU prints the
sizes after its message for a pattern that finds no place, so that message leaves
the reason in.

```ken
proc finish (failed : Bool) (output : LostOutput) : HostIO AFull ExitCode visits [Console] =
  match write_error_text output {
    Some problem ↦ complain problem;
    None ↦
      host_pure
        AFull
        ExitCode
        (match failed {
          True ↦ ExitCode.Failure 1;
          False ↦ ExitCode.Success
        })
  }

proc finish_early (ending : Ending) : HostIO AFull ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        AFull
        (Result IOError Unit)
        ExitCode
        (put text)
        (λwritten. finish False (after_write written NoneLost))
  }

-- Reports the message and exits with 1, whether or not it could be written.
proc complain (text : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (report text)
    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1))

proc report_all (messages : List Bytes) : HostIO AFull Unit visits [Console] =
  match messages {
    Nil ↦ host_pure AFull Unit MkUnit;
    Cons first more ↦
      host_bind AFull (Result IOError Unit) Unit (report first) (λ_. report_all more)
  }

proc report (text : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console
    AFull
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"csplit: " text b"\n"))

proc put (text : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text)

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'csplit --help' for more information.")

fn unsupported (name : Bytes) : Ending = Refusal (around b"unsupported option '" name b"'")

fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

fn cannot_open (file : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (around b"cannot open " (shell_escape_always_bytes file) b" for reading: ")
    (io_error_text cause)

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

-- A resource failure that carries no host error is the tool's own.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }
```

## Exit codes

- **0:** The input was cut at every pattern, or a `{*}` came to its end. An empty
  piece that could not be removed does not change that.
- **1:** An option, operand or pattern was refused, and nothing was made. Or the
  input could not be opened or read, a pattern found no place to cut, a piece
  could not be written, or standard output refused a size. The pieces are
  removed unless `-k` is given. After a refused size they stay.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, except the
last:

- **`-b` and `--suffix-format`** are refused by name. With them GNU takes a
  `printf` format for the number.
- **Back-references** such as `\(a\)\1` are refused with `Back-references are not
  supported`. GNU searches for them.
- **Large repeat counts in an expression**, such as `a\{300\}`, are refused with
  `Regular expression too big`. The reader stops at 255, and GNU at 32767.
- **More than 255 digits** are refused with the limit in the message. GNU fails
  later, when it makes the first name.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leaves that directory fail with `Capability
  denied`, for FILE and for a piece. GNU follows them.
- **FILE that is a pipe** fails with `read error: Illegal seek`. GNU reads it.
  Standard input may be a pipe.
- **A closed standard input** reads as empty. GNU fails with `read error: Bad
  file descriptor`.
- **A pipe whose reader has gone.** The tool keeps the pieces, reports `write
  error: Broken pipe` and exits 1. GNU is ended by SIGPIPE and removes them.
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand.
- **An offset that takes the cut beyond 64 bits**, such as
  `/a/+9223372036854775807`. The tool counts on to the end of the input before
  it reports `line number out of range`. In GNU the sum overflows, so it reports
  the same error after the lines before the match. The size printed, and the
  piece that `-k` keeps, differ.
- **`--help` and `--version`** print this tool's own text.
- **A signal** ends the tool at once, and the pieces made so far stay. GNU
  removes them first. The tool does not claim signals.

## Authoring findings

- **What it costs in `ken run`.** With a debug build, on a busy machine, 2000
  lines of 18873 octets, cut with `/SEC/ '{*}'` into 21 pieces, took 99 s of
  processor time. One line took 18 s, nearly all of it for checking the program.
  Cutting the 2000 lines once by number took 31 s. So most of the time goes to
  the search, about 3.6 ms for each octet of a line. It grows evenly: a line of
  3000 octets took twice as long to search as one of 1500.
- **What it holds in memory.** The tool holds one chunk of input, the start of a
  line that crosses the end of a chunk, and up to 4096 octets that wait to be
  written. A line is held whole, however long it is. With a negative offset
  the lines since the last cut are held too, until the match is found. The peak
  resident size was 113 MiB for the 2000 lines and 107 MiB for one line.
- **The expression is prepared again for every line.** `basic_regex_search` takes
  the expression as it was read, and builds the form that the matcher uses each
  time. The package has no way to prepare it once.
- **The native build gave no answer.** `ken native-build` was stopped after 30
  minutes, with no program and no diagnostic. `examples/mv` behaves the same.
  The cause is not known. The tool makes no native claim.
- **Repeated helpers.** Other tools hold these too, and export none of them.
  `repeat` and `bracket_end` are in `split`, `as_error` in `split` and `tee`,
  and `stdin_chunk` and `file_chunk` in `split` and `unexpand`. The long options
  are read as in `mv`, `split` and `stat`. The catalog has no option parser, no
  loop whose step reads and writes, and no reader of standard input.
- **Names are simpler than in `split`.** They are decimal numbers with zeros
  before them, so nothing of `split`'s suffixes is needed.
