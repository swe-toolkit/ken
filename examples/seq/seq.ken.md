# `seq`: print a sequence of integers

`seq [OPTION]... [FIRST [INCREMENT]] LAST` prints the integers FIRST,
FIRST + INCREMENT, and so on while they do not pass LAST, as GNU `seq` 9.7 does
with `LC_ALL=C`. FIRST and INCREMENT default to 1. It needs no access to files:

```sh
ken run examples/seq/seq.ken.md -- [OPTION]... [FIRST [INCREMENT]] LAST
```

| Option | Meaning |
|---|---|
| `-s SEP`, `--separator=SEP` | SEP between the values, not a newline |
| `-w`, `--equal-width` | zeros in front, so that all values are equally wide |
| `--help`, `--version` | print this tool's text and exit |

A negative INCREMENT counts down, and a sequence that starts past LAST
prints nothing: `seq 1 0` prints nothing and exits 0. SEP goes between
values, not after the last one, and one LF ends the output when a value was
printed, so `seq -s, 3` prints `1,2,3` and an LF. SEP defaults to LF. The
values are `Int`, which is arbitrary precision, so a sequence past 2^64
stays exact: `seq 18446744073709551615 18446744073709551617` prints the
three values.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Operands](#operands)
4. [The run](#the-run)
5. [Rendering and `-w`](#rendering-and--w)
6. [Output and exit codes](#output-and-exit-codes)
7. [Divergences from GNU seq](#divergences-from-gnu-seq)
8. [Authoring findings](#authoring-findings)

## The entry point

The tool touches no file, so it declares no right to any. `RootExecution Allow`
lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    Letters,
    LongText,
    MkDescribed,
    OwnText,
    Plain,
    Refusal,
    TwoDashes,
    ValueMustFollow,
    Valueless,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described,
    shape_of)

import Capability.Process.Report
  (Report, finish, finish_early, no_report, put_text, report_write, stop)

import Core.Classes.LawfulClasses (bool_and, bool_or)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (reverse)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Numeric.Nat.Order (max, sub)

import Data.Text.CountText (MkSigned, signed_count, without_blanks)

import Data.Text.Digits (is_digit)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.Translate (byte_member)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match read_command_line argv {
        Err ending ↦ finish_early NoAccess b"seq" ending;
        Ok job ↦
          match job {
            MkJob options found ↦ seq_run options found
          }
      }
  }
```

## Options

Options come before the operands: the first operand ends them, so an option after
it is an operand that is no number. Letters may share an argument, as in `-ws,`, and
a long name may be shortened. The arguments are read in order, and the first
`--help`, `--version` or refused option ends the run.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`, which stand in the order in which GNU lists the names if a start fits
several.

**A negative number ends the options too.** To the reader, `-3` is an option with the
letter `3`. So `with_mark` puts a `--` before the first argument that begins with a
dash and a digit or a point. It passes over the value of `-s`, which may look like
that: in `seq -s -5 3` the separator is `-5`.

```ken
-- The separator and whether -w was given.
data Options = MkOptions Bytes Bool

-- The tool's own name for each option. `Formats` is only known to be refused.
data Meaning = Separates | EqualWidth | Formats | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'w'
      Proved
      b"--equal-width"
      Valueless
      b"zeros in front, so that all are equally wide"
      EqualWidth)
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'f' Proved) (Nil UInt8))
      (Cons Bytes b"--format" (Nil Bytes))
      (ValueMustFollow b"FORMAT")
      (Nil Bytes)
      Formats)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      's'
      Proved
      b"--separator"
      (ValueMustFollow b"SEP")
      b"SEP between the values, not a newline"
      Separates)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: seq [OPTION]... [FIRST [INCREMENT]] LAST\n"
    (Cons
      Bytes
      b"Print the whole numbers from FIRST to LAST in steps of INCREMENT. Both are 1\n"
    (Cons Bytes b"if they are not given.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

data Job = MkJob Options Bounds

-- The options, and the operands, the last one first.
data Asked = MkAsked Options (List Bytes)

fn read_command_line (argv : List Bytes) : Result Ending Job =
  match read_described Meaning Asked b"seq" options True after_argument
    (MkAsked (MkOptions b"\n" False) (Nil Bytes))
    (with_mark argv) {
    Err ending ↦ Err Ending Job ending;
    Ok asked ↦
      match asked {
        MkAsked chosen operands ↦
          match bounds (reverse Bytes operands) {
            Err ending ↦ Err Ending Job ending;
            Ok found ↦ Ok Ending Job (MkJob chosen found)
          }
      }
  }

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked seen operands ↦
      match seen {
        MkOptions separator wide ↦
          match chosen {
            ChosenOperand operand ↦
              Ok Ending Asked (MkAsked seen (Cons Bytes operand operands));
            ChosenOption meaning value ↦
              match meaning {
                EqualWidth ↦ Ok Ending Asked (MkAsked (MkOptions separator True) operands);
                Separates ↦
                  match value {
                    Some text ↦ Ok Ending Asked (MkAsked (MkOptions text wide) operands);
                    -- Not reached: `-s` comes with a value, by its rule.
                    None ↦ Ok Ending Asked asked
                  };
                Formats ↦ Err Ending Asked (Refusal b"unsupported option '--format'");
                PrintsHelp ↦ Err Ending Asked (OwnText help_text);
                PrintsVersion ↦ Err Ending Asked (OwnText b"seq (Ken examples)\n")
              }
          }
      }
  }

fn with_mark (argv : List Bytes) : List Bytes =
  match argv {
    Nil ↦ argv;
    Cons first rest ↦
      match shape_of first {
        Plain ↦ argv;
        TwoDashes ↦ argv;
        LongText name ↦ Cons Bytes first (behind_option (wants_value name) rest);
        Letters letters ↦
          match is_numeric letters {
            True ↦ Cons Bytes b"--" argv;
            False ↦ Cons Bytes first (behind_option (ends_in_s letters) rest)
          }
      }
  }

fn behind_option (takes_next : Bool) (rest : List Bytes) : List Bytes =
  match takes_next {
    False ↦ with_mark rest;
    True ↦
      match rest {
        Nil ↦ rest;
        Cons value more ↦ Cons Bytes value (with_mark more)
      }
  }

-- A digit or a point.
fn is_numeric (letters : List UInt8) : Bool =
  match letters {
    Nil ↦ False;
    Cons first _ ↦ bool_or (is_digit first) (eq_int (uint8_to_int first) 46)
  }

-- Whether the first `s` is the last letter, so that the value is the next argument.
fn ends_in_s (letters : List UInt8) : Bool =
  match letters {
    Nil ↦ False;
    Cons letter more ↦
      match letter {
        115 ↦
          match more {
            Nil ↦ True;
            Cons _ _ ↦ False
          };
        _ ↦ ends_in_s more
      }
  }

-- A start of `separator` without a `=`.
fn wants_value (name : List UInt8) : Bool = is_start name (bytes_to_list b"separator")

fn is_start (start : List UInt8) (text : List UInt8) : Bool =
  match start {
    Nil ↦ True;
    Cons first more ↦
      match text {
        Nil ↦ False;
        Cons other rest ↦
          bool_and (eq_int (uint8_to_int first) (uint8_to_int other)) (is_start more rest)
      }
  }
```

## Operands

An operand is blanks, a sign and decimal digits, and only the digits are needed.
`signed_count` of `Data.Text.CountText` reads it. Each operand keeps its width for
`-w`: the length of its text without the blanks and a plus sign, so a minus sign and
leading zeros count.

GNU also takes numbers that are not whole, such as `1.5`, `1e3` and `inf`. The tool
refuses each operand that begins as a number does with a message of its own, and any
other text in GNU's words.

```ken
-- One parsed operand: its value, its text, and its width for -w.
data Number = MkNumber Int Bytes Nat

fn number_value (n : Number) : Int =
  match n {
    MkNumber value _ _ ↦ value
  }

fn number_width (n : Number) : Nat =
  match n {
    MkNumber _ _ width ↦ width
  }

-- FIRST, INCREMENT and LAST.
data Bounds = MkBounds Number Number Number

const one : Number = MkNumber 1 b"1" (Suc Zero)

fn bounds (operands : List Bytes) : Result Ending Bounds =
  match operands {
    Nil ↦ Err Ending Bounds (misuse b"seq" b"missing operand");
    Cons a more ↦
      match more {
        Nil ↦ with_numbers one_number one_number (number a);
        Cons b rest ↦
          match rest {
            Nil ↦ with_numbers (number a) one_number (number b);
            Cons c extra ↦
              match extra {
                Nil ↦ with_numbers (number a) (number b) (number c);
                Cons operand _ ↦
                  Err
                    Ending
                    Bounds
                    (misuse
                      b"seq"
                      (bytes_concat b"extra operand " (quote_operand_bytes operand)))
              }
          }
      }
  }

const one_number : Result Ending Number = Ok Ending Number one

-- The first operand that is refused is the one reported, and INCREMENT is refused if it
-- is zero.
fn with_numbers
      (first : Result Ending Number) (step : Result Ending Number) (last : Result Ending Number)
    : Result Ending Bounds =
  match first {
    Err ending ↦ Err Ending Bounds ending;
    Ok f ↦
      match step {
        Err ending ↦ Err Ending Bounds ending;
        Ok s ↦
          match eq_int (number_value s) 0 {
            True ↦ Err Ending Bounds (zero_increment s);
            False ↦
              match last {
                Err ending ↦ Err Ending Bounds ending;
                Ok l ↦ Ok Ending Bounds (MkBounds f s l)
              }
          }
      }
  }

fn zero_increment (step : Number) : Ending =
  match step {
    MkNumber _ text _ ↦
      misuse b"seq" (bytes_concat b"invalid Zero increment value: " (quote_operand_bytes text))
  }

fn number (text : Bytes) : Result Ending Number =
  let octets : List UInt8 =
    without_blanks (bytes_to_list text)
  in
    match signed_count text {
      Some read ↦
        match read {
          MkSigned _ value ↦
            Ok Ending Number (MkNumber value text (length UInt8 (without_plus octets)))
        };
      None ↦
        Err
          Ending
          Number
          (match begins_as_number (without_sign octets) {
            True ↦
              Refusal
                (bytes_concat b"only whole numbers are supported: " (quote_operand_bytes text));
            False ↦
              misuse
                b"seq"
                (bytes_concat b"invalid floating point argument: " (quote_operand_bytes text))
          })
    }

fn without_plus (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match first {
        43 ↦ rest;
        _ ↦ octets
      }
  }

fn without_sign (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match first {
        43 ↦ rest;
        45 ↦ rest;
        _ ↦ octets
      }
  }

-- A digit, a point, or the `i` of `inf` or the `n` of `nan` in either size.
fn begins_as_number (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first _ ↦ bool_or (is_digit first) (byte_member (bytes_to_list b".iInN") first)
  }
```

## The run

`Int` has no destructor, so the run cannot recurse on the count of values.
It is bounded by the operands instead. Each printed value lies between
FIRST and LAST, so with L the length of the wider operand text there are
at most 2 * 10^L + 1 values. A block of depth L runs ten blocks of one less
depth, down to a batch of 100 values at depth zero, so it covers up to
100 * 10^L values and reaches past LAST. A block does nothing once the
sequence has passed LAST, so the blocks left over cost little.

A batch renders up to 100 values without effects and writes them in one
write. Output still streams, 100 values at a time.

```ken
-- What the run needs at each value: the separator, the -w width (Zero
-- without -w), the increment and LAST.
data Plan = MkPlan Bytes Nat Int Int

-- Where the run is: the next value and whether a value was printed yet,
-- past LAST with that flag, or stopped by a failed write.
data Cursor = Going Int Bool | Ended Bool | Broken IOError

-- Every printed value lies between FIRST and LAST. With L the width of the
-- wider operand text, there are at most 2 * 10^L + 1 values, so a block of
-- depth L, which prints up to 100 * 10^L values, reaches past LAST.
proc seq_run (chosen : Options) (found : Bounds) : HostIO NoAccess ExitCode visits [Console] =
  match found {
    MkBounds first step last ↦
      match chosen {
        MkOptions sep wide ↦
          host_bind
            NoAccess
            Cursor
            ExitCode
            (block
              (plan sep wide first step last)
              (span first last)
              (Going (number_value first) False))
            (λend. seq_end end)
      }
  }

fn span (first : Number) (last : Number) : Nat = max (number_width first) (number_width last)

fn plan (sep : Bytes) (wide : Bool) (first : Number) (step : Number) (last : Number) : Plan =
  MkPlan
    sep
    (match wide {
      True ↦ span first last;
      False ↦ Zero
    })
    (number_value step)
    (number_value last)

-- A block of depth k prints up to 100 * 10^k values, as ten blocks of depth
-- k - 1. At depth zero it renders up to 100 values and writes them in one
-- write, since each console write costs far more than rendering a value. It
-- does nothing once the cursor has left Going.
proc block
      (p : Plan) (depth : Nat) (cursor : Cursor)
    : HostIO NoAccess Cursor
    visits [Console] =
  match cursor {
    Ended _ ↦ host_pure NoAccess Cursor cursor;
    Broken _ ↦ host_pure NoAccess Cursor cursor;
    Going _ _ ↦
      match depth {
        Zero ↦ flush (steps p hundred (MkBatch b"" cursor));
        Suc inner ↦ repeat ten (λc. block p inner c) cursor
      }
  }

proc repeat
      (times : Nat) (body : Cursor → HostIO NoAccess Cursor) (cursor : Cursor)
    : HostIO NoAccess Cursor
    visits [Console] =
  match times {
    Zero ↦ host_pure NoAccess Cursor cursor;
    Suc more ↦ host_bind NoAccess Cursor Cursor (body cursor) (λnext. repeat more body next)
  }

const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))

const hundred : Nat = mul ten ten

-- The output rendered so far in one batch, and where the run is.
data Batch = MkBatch Bytes Cursor

-- Writes a batch's output and gives its cursor, or Broken if the write
-- fails.
proc flush (batch : Batch) : HostIO NoAccess Cursor visits [Console] =
  match batch {
    MkBatch output cursor ↦
      host_bind
        NoAccess
        (Result IOError Unit)
        Cursor
        (put output)
        (λwritten.
          host_pure
            NoAccess
            Cursor
            (match written {
              Ok _ ↦ cursor;
              Err cause ↦ Broken cause
            }))
  }

fn steps (p : Plan) (times : Nat) (batch : Batch) : Batch =
  match times {
    Zero ↦ batch;
    Suc more ↦ steps p more (advance p batch)
  }

-- Renders the cursor's value, after SEP unless it is the first, or ends the
-- run once the value is past LAST.
fn advance (p : Plan) (batch : Batch) : Batch =
  match batch {
    MkBatch output cursor ↦
      match cursor {
        Ended _ ↦ batch;
        Broken _ ↦ batch;
        Going value printed ↦
          match p {
            MkPlan sep width step last ↦
              match past step last value {
                True ↦ MkBatch output (Ended printed);
                False ↦
                  MkBatch
                    (bytes_concat
                      output
                      (bytes_concat
                        (match printed {
                          True ↦ sep;
                          False ↦ b""
                        })
                        (render width value)))
                    (Going (add_int value step) True)
              }
          }
      }
  }
```

## Rendering and `-w`

Under `-w` every value is padded with zeros to one width, and a negative
value's zeros go after its minus sign. As in GNU `seq`, the width comes
from the FIRST and LAST operands as written, not from the printed values:
it is the length of the wider of the two, counting a minus sign and leading
zeros and not counting a plus sign. INCREMENT does not count. So
`seq -w -3 3` prints `-3` through `03`, `seq -w 1 4 10` prints `01`, `05`
and `09`, `seq -w 007 9` prints `007` through `009`, and `seq -w 1 100 5`
prints `1`.

`render_decimal` from `Capability.Parsing.Numeric` prints the digits, of a
number of any size from zero up.

```ken
fn past (step : Int) (last : Int) (value : Int) : Bool =
  match leq_int step 0 {
    True ↦ lt_int value last;
    False ↦ lt_int last value
  }

fn lt_int (a : Int) (b : Int) : Bool =
  match leq_int b a {
    True ↦ False;
    False ↦ True
  }

-- The decimal text of value: a minus sign for a negative value, then the
-- zeros that bring it to width, then the digits.
fn render (width : Nat) (value : Int) : Bytes =
  match lt_int value 0 {
    True ↦ bytes_concat b"-" (padded width (Suc Zero) (render_decimal (sub_int 0 value)));
    False ↦ padded width Zero (render_decimal value)
  }

-- The digits after `used` columns, preceded by the zeros that fill width.
fn padded (width : Nat) (used : Nat) (digits : List Char) : Bytes =
  bytes_concat
    (list_to_bytes (zeros (sub width (add used (length Char digits)))))
    (bytes_encode (list_char_to_string digits))

fn zeros (n : Nat) : List UInt8 =
  match n {
    Zero ↦ Nil UInt8;
    Suc more ↦ Cons UInt8 (48 : UInt8) (zeros more)
  }
```

## Output and exit codes

- **0:** The sequence was printed, or the text of `--help` or `--version`.
- **1:** An option or an operand was refused, INCREMENT is zero, or a write to
  stdout failed, which ends the run. Stderr says which, unless the reader of a pipe
  has gone.

A cursor still going after the outermost block would mean the bound above
was wrong; the run then stops with exit 1 rather than print a partial
sequence as complete.

```ken
-- One LF ends the output when a value was printed.
proc seq_end (end : Cursor) : HostIO NoAccess ExitCode visits [Console] =
  match end {
    Broken cause ↦ finish NoAccess b"seq" (report_write (Err IOError Unit cause) no_report);
    Going _ _ ↦ stop NoAccess b"seq" b"sequence exceeds the block bound";
    Ended printed ↦
      match printed {
        False ↦ host_pure NoAccess ExitCode ExitCode.Success;
        True ↦
          host_bind
            NoAccess
            Report
            ExitCode
            (put_text NoAccess b"\n" no_report)
            (finish NoAccess b"seq")
      }
  }

-- Writes to stdout. Empty output is not written, so it cannot fail.
proc put (output : Bytes) : HostIO NoAccess (Result IOError Unit) visits [Console] =
  match output {
    b"" ↦ host_pure NoAccess (Result IOError Unit) (Ok IOError Unit MkUnit);
    _ ↦ host_console NoAccess (Result IOError Unit) (write ConsoleStream.Stdout output)
  }
```

## Divergences from GNU seq

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, but for the
exact numbers:

- **Whole numbers only.** GNU accepts floating point: `seq 1.5`, `seq 1e2`,
  `seq 0x10` and `seq -w -.5 2` all print. The tool refuses an operand that begins as
  a number and is not a whole one with `seq: only whole numbers are supported:
  '1.5'` and exit 1. It says so of `5x` too, which GNU calls an `invalid floating
  point argument`.
- **`-f FORMAT` and `--format`** are refused with `seq: unsupported option
  '--format'` and exit 1.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **Closed standard output** takes the numbers, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **Exact where GNU rounds.** GNU keeps values exact past 2^64 only on its
  plain path, as in the 2^64 row in the introduction. Under `-w`, with a
  negative value, or with an increment past 2^64 it computes in
  `long double`, which is exact only to 2^64:
  `seq -w 18446744073709551615 18446744073709551617` prints
  `18446744073709551616` twice, and
  `seq -18446744073709551617 -18446744073709551615` starts at
  `-18446744073709551616`. The tool computes in `Int` and prints the exact
  values.
- **No negative zero.** GNU keeps a negative zero: `seq -w -0 1` prints
  `-0` and `01`. `Int` has none, so the tool prints `00` and `01`, and
  `seq -0 1` prints `0` and `1`.

## Authoring findings

- **A console write costs far more than rendering a value.** Writing each
  value on its own, `seq 10000` took 653 s in the debug interpreter, at a
  peak RSS of 57 MiB, against about 5 s to render 1000 values with the
  write removed. So the tool renders up to 100 values and writes them in one
  write, and `seq 10000` then took 36.5 s at 55 MiB, its 48894 octets equal
  to GNU's. Both runs were local, on a shared machine. The per-write cost
  was not traced to a crate.
- **No `Int` to `Nat` bridge, so every loop needs a structural bound.**
  `Int` has no destructor, so the sequence cannot recurse on the count of
  values. The tool bounds the run instead: each printed value lies between
  FIRST and LAST, so with L the length of the wider operand text there are
  at most 2 * 10^L + 1 values. A block of depth L runs ten blocks of one
  less depth, down to a batch of 100 values, so it covers up to 100 * 10^L
  values. A block does nothing once the sequence has passed LAST. A unary
  `Nat` count was not an option, because a large count would allocate all
  of its cells before the first value printed. The cause is the opaque
  `Int` noted in `catalog/packages/Capability/Parsing/Numeric.ken.md`
  section 4.
