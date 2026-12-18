# `seq`: print a sequence of integers

`seq [-s SEP] [-w] [FIRST [INCREMENT]] LAST` prints the integers FIRST,
FIRST + INCREMENT, and so on while they do not pass LAST, as GNU `seq` does
with `LC_ALL=C`. FIRST and INCREMENT default to 1. Run it with no
filesystem access needed:

```sh
ken run examples/seq/seq.ken.md -- [-s SEP] [-w] [FIRST [INCREMENT]] LAST
```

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

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem. It uses the
interpreter and makes no native parity claim. `main` reads the options and
the operands, and anything it cannot accept ends with the usage line and
exit 2.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Diagnostics.Core (Diagnostic)

import Capability.Parsing.Numeric (parse_int_chars, parse_nat_chars, numeric_argument_origin)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Core.Classes.LawfulClasses (intToChar)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (mul)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  match caps {
    ProgramCaps.MkProgramCaps _ ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation default_options argv {
            Usage ↦ usage;
            Run options operands ↦
              match bounds operands {
                None ↦ usage;
                Some found ↦ seq_run options found
              }
          }
      }
  }

proc usage : HostIO APartial ExitCode visits [Console] =
  complain (t "usage: seq [-s SEP] [-w] [FIRST [INCREMENT]] LAST") (ExitCode.Failure 2)
```

## Options

Options come before the operands. `-s` takes the rest of its cluster or
the next argument as SEP, `-w` may share a cluster with it (`-ws,`), and
`--` ends the options. An argument that is a dash followed by a digit is a
negative operand, as `-3` is, and the first operand ends the options, so an
option after it is an invalid operand. A lone dash and an empty argument
are operands, and both fail to parse. A long option is not supported.

```ken
-- The separator and whether -w was given.
data Options = MkOptions Bytes Bool

const default_options : Options = MkOptions (t "\n") False

data Invocation = Usage | Run Options (List Bytes)

data Argument = Operand | EndOfOptions | LongOption | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons dash rest ↦
      match is_byte dash (45 : Int) {
        False ↦ Operand;
        True ↦
          match rest {
            Nil ↦ Operand;
            Cons second more ↦
              match is_byte second (45 : Int) {
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption
                  };
                False ↦
                  match is_digit_byte second {
                    True ↦ Operand;
                    False ↦ ShortOptions rest
                  }
              }
          }
      }
  }

fn is_digit_byte (b : UInt8) : Bool =
  and_bool (leq_int (48 : Int) (uint8_to_int b)) (leq_int (uint8_to_int b) (57 : Int))

-- What one option cluster leaves: options complete, options still waiting
-- for the separator in the next argument, or an unsupported letter.
data Cluster = Settled Options | AwaitsSeparator Options | Unsupported

-- The letters of one cluster, left to right. `w` sets -w. `s` takes the rest
-- of the cluster as SEP when there is a rest, and the next argument
-- otherwise.
fn cluster (options : Options) (letters : List UInt8) : Cluster =
  match letters {
    Nil ↦ Settled options;
    Cons letter more ↦
      match options {
        MkOptions sep _ ↦
          match is_byte letter (119 : Int) {
            True ↦ cluster (MkOptions sep True) more;
            False ↦
              match is_byte letter (115 : Int) {
                False ↦ Unsupported;
                True ↦
                  match more {
                    Nil ↦ AwaitsSeparator options;
                    Cons _ _ ↦ Settled (with_separator options (list_to_bytes more))
                  }
              }
          }
      }
  }

fn with_separator (options : Options) (sep : Bytes) : Options =
  match options {
    MkOptions _ wide ↦ MkOptions sep wide
  }

-- Options come first. The first operand ends them, so every argument after
-- it is an operand too, as in GNU seq.
fn invocation (options : Options) (argv : List Bytes) : Invocation =
  match argv {
    Nil ↦ Run options (Nil Bytes);
    Cons argument rest ↦
      match argument_kind argument {
        Operand ↦ Run options argv;
        EndOfOptions ↦ Run options rest;
        LongOption ↦ Usage;
        ShortOptions letters ↦
          match cluster options letters {
            Unsupported ↦ Usage;
            Settled next ↦ invocation next rest;
            AwaitsSeparator next ↦
              match rest {
                Nil ↦ Usage;
                Cons sep more ↦ invocation (with_separator next sep) more
              }
          }
      }
  }
```

## Operands

An operand is an optional sign and one or more decimal digits.
`Capability.Parsing.Numeric.parse_int_chars` parses a minus sign and the
digits. It takes no plus sign, so a leading plus is dropped here and the
rest goes through `parse_nat_chars`, which refuses a second sign. Each
operand keeps its text and its width for `-w`: the length of the text
without a leading plus, so a minus sign and leading zeros count.

```ken
-- One parsed operand: its value, its text, and its width for -w, which is
-- the length of its text without a leading plus sign.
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

const one : Number = MkNumber (1 : Int) (t "1") (Suc Zero)

fn bounds (operands : List Bytes) : Option Bounds =
  match operands {
    Nil ↦ None Bounds;
    Cons a more ↦
      match more {
        Nil ↦ bounds_of (Some Number one) (Some Number one) (number a);
        Cons b rest ↦
          match rest {
            Nil ↦ bounds_of (number a) (Some Number one) (number b);
            Cons c extra ↦
              match extra {
                Nil ↦ bounds_of (number a) (number b) (number c);
                Cons _ _ ↦ None Bounds
              }
          }
      }
  }

fn bounds_of
      (first : Option Number) (step : Option Number) (last : Option Number)
    : Option Bounds =
  match first {
    None ↦ None Bounds;
    Some f ↦
      match step {
        None ↦ None Bounds;
        Some s ↦
          match last {
            None ↦ None Bounds;
            Some l ↦ Some Bounds (MkBounds f s l)
          }
      }
  }

fn number (text : Bytes) : Option Number =
  match chars_of (bytes_to_list text) {
    None ↦ None Number;
    Some chars ↦ number_chars text chars
  }

fn number_chars (text : Bytes) (chars : List Char) : Option Number =
  match chars {
    Nil ↦ None Number;
    Cons c rest ↦
      match eqChar c '+' {
        True ↦ number_from text rest (parse_nat_chars (numeric_argument_origin Zero) rest);
        False ↦
          number_from
            text
            (Cons Char c rest)
            (parse_int_chars (numeric_argument_origin Zero) (Cons Char c rest))
      }
  }

fn number_from
      (text : Bytes) (counted : List Char) (parsed : Result Diagnostic Int)
    : Option Number =
  match parsed {
    Err _ ↦ None Number;
    Ok value ↦ Some Number (MkNumber value text (length Char counted))
  }

-- Each byte as the character with its code. intToChar has an Option
-- result, though every byte value is a scalar.
fn chars_of (bytes : List UInt8) : Option (List Char) =
  match bytes {
    Nil ↦ Some (List Char) (Nil Char);
    Cons b rest ↦
      match intToChar (uint8_to_int b) {
        None ↦ None (List Char);
        Some c ↦
          match chars_of rest {
            None ↦ None (List Char);
            Some cs ↦ Some (List Char) (Cons Char c cs)
          }
      }
  }

fn max_nat (a : Nat) (b : Nat) : Nat =
  match a {
    Zero ↦ b;
    Suc a1 ↦
      match b {
        Zero ↦ a;
        Suc b1 ↦ Suc (max_nat a1 b1)
      }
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
-- without -w), the increment, LAST, and the digit bound.
data Plan = MkPlan Bytes Nat Int Int Nat

-- Where the run is: the next value and whether a value was printed yet,
-- past LAST with that flag, or stopped by a failed write.
data Cursor = Going Int Bool | Ended Bool | Broken

-- The wider operand text bounds the digits of every printed value, since
-- each lies between FIRST and LAST. With L that width, there are at most
-- 2 * 10^L + 1 values, so a block of depth L, which prints up to 100 * 10^L
-- values, reaches past LAST.
proc seq_run (options : Options) (found : Bounds) : HostIO APartial ExitCode visits [Console] =
  match found {
    MkBounds first step last ↦
      match eq_int (number_value step) (0 : Int) {
        True ↦
          match step {
            MkNumber _ text _ ↦
              complain
                (bytes_concat
                  (t "seq: invalid Zero increment value: '")
                  (bytes_concat text (t "'")))
                (ExitCode.Failure 1)
          };
        False ↦
          match options {
            MkOptions sep wide ↦
              host_bind
                APartial
                Cursor
                ExitCode
                (block
                  (plan sep wide first step last)
                  (span first last)
                  (Going (number_value first) False))
                (λend. seq_end end)
          }
      }
  }

fn span (first : Number) (last : Number) : Nat =
  max_nat (number_width first) (number_width last)

fn plan (sep : Bytes) (wide : Bool) (first : Number) (step : Number) (last : Number) : Plan =
  MkPlan
    sep
    (match wide {
      True ↦ span first last;
      False ↦ Zero
    })
    (number_value step)
    (number_value last)
    (Suc (span first last))

-- A block of depth k prints up to 100 * 10^k values, as ten blocks of depth
-- k - 1. At depth zero it renders up to 100 values and writes them in one
-- write, since each console write costs far more than rendering a value. It
-- does nothing once the cursor has left Going.
proc block
      (p : Plan) (depth : Nat) (cursor : Cursor)
    : HostIO APartial Cursor
    visits [Console] =
  match cursor {
    Ended _ ↦ host_pure APartial Cursor cursor;
    Broken ↦ host_pure APartial Cursor cursor;
    Going _ _ ↦
      match depth {
        Zero ↦ flush (steps p hundred (MkBatch (t "") cursor));
        Suc inner ↦ repeat ten (λc. block p inner c) cursor
      }
  }

proc repeat
      (times : Nat) (body : Cursor → HostIO APartial Cursor) (cursor : Cursor)
    : HostIO APartial Cursor
    visits [Console] =
  match times {
    Zero ↦ host_pure APartial Cursor cursor;
    Suc more ↦ host_bind APartial Cursor Cursor (body cursor) (λnext. repeat more body next)
  }

const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))

const hundred : Nat = mul ten ten

-- The output rendered so far in one batch, and where the run is.
data Batch = MkBatch Bytes Cursor

-- Writes a batch's output and gives its cursor, or Broken if the write
-- fails.
proc flush (batch : Batch) : HostIO APartial Cursor visits [Console] =
  match batch {
    MkBatch output cursor ↦
      host_bind
        APartial
        Bool
        Cursor
        (put output)
        (λwritten.
          host_pure
            APartial
            Cursor
            (match written {
              True ↦ cursor;
              False ↦ Broken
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
        Broken ↦ batch;
        Going value printed ↦
          match p {
            MkPlan sep width step last fuel ↦
              match past step last value {
                True ↦ MkBatch output (Ended printed);
                False ↦
                  MkBatch
                    (bytes_concat
                      output
                      (bytes_concat
                        (match printed {
                          True ↦ sep;
                          False ↦ t ""
                        })
                        (render width fuel value)))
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

The digits are rendered here with `div_int` and `mod_int`. Their fuel is
the same operand width bound, so it does not run out before the digits
do.

```ken
fn past (step : Int) (last : Int) (value : Int) : Bool =
  match leq_int step (0 : Int) {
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
fn render (width : Nat) (fuel : Nat) (value : Int) : Bytes =
  match lt_int value (0 : Int) {
    True ↦
      list_to_bytes
        (Cons
          UInt8
          (45 : UInt8)
          (padded width (Suc Zero) (digits fuel (sub_int (0 : Int) value) (Nil UInt8))));
    False ↦ list_to_bytes (padded width Zero (digits fuel value (Nil UInt8)))
  }

-- The digits after `used` columns, preceded by the zeros that fill width.
fn padded (width : Nat) (used : Nat) (ds : List UInt8) : List UInt8 =
  append_bytes (zeros (minus width (add_nat used (length UInt8 ds)))) ds

fn minus (a : Nat) (b : Nat) : Nat =
  match b {
    Zero ↦ a;
    Suc b1 ↦
      match a {
        Zero ↦ Zero;
        Suc a1 ↦ minus a1 b1
      }
  }

fn add_nat (a : Nat) (b : Nat) : Nat =
  match a {
    Zero ↦ b;
    Suc a1 ↦ Suc (add_nat a1 b)
  }

fn zeros (n : Nat) : List UInt8 =
  match n {
    Zero ↦ Nil UInt8;
    Suc more ↦ Cons UInt8 (48 : UInt8) (zeros more)
  }

fn append_bytes (xs : List UInt8) (ys : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ ys;
    Cons x rest ↦ Cons UInt8 x (append_bytes rest ys)
  }

-- The decimal digits of a value that is not negative. The fuel is the digit
-- bound from the operand widths, so it does not run out first.
fn digits (fuel : Nat) (value : Int) (acc : List UInt8) : List UInt8 =
  match fuel {
    Zero ↦ acc;
    Suc more ↦
      match leq_int value (9 : Int) {
        True ↦ Cons UInt8 (digit_byte digit_table value) acc;
        False ↦
          digits
            more
            (div_int value (10 : Int))
            (Cons UInt8 (digit_byte digit_table (mod_int value (10 : Int))) acc)
      }
  }

-- There is no Int to UInt8 conversion, so a digit's byte is looked up in
-- the table of the ten digit bytes.
const digit_table : List UInt8 = bytes_to_list b"0123456789"

fn digit_byte (table : List UInt8) (d : Int) : UInt8 =
  match table {
    Nil ↦ (48 : UInt8);
    Cons b rest ↦
      match eq_int d (0 : Int) {
        True ↦ b;
        False ↦ digit_byte rest (sub_int d (1 : Int))
      }
  }
```

## Output and exit codes

- **0:** The sequence was printed.
- **1:** INCREMENT is zero. Stderr is `seq: invalid Zero increment value:`
  and the operand as given in quotes, the first line GNU prints.
- **2:** Invalid invocation: no LAST, more than three operands, an operand
  that is not an integer, an unsupported option, or `-s` with no SEP.
  Stderr is the usage line.
- **3:** A write to stdout failed.

A cursor still going after the outermost block would mean the bound above
was wrong; the run then stops with exit 1 rather than print a partial
sequence as complete.

```ken
-- One LF ends the output when a value was printed.
proc seq_end (end : Cursor) : HostIO APartial ExitCode visits [Console] =
  match end {
    Broken ↦ complain (t "cannot write output") (ExitCode.Failure 3);
    Going _ _ ↦ complain (t "sequence exceeds the block bound") (ExitCode.Failure 1);
    Ended printed ↦
      match printed {
        False ↦ host_pure APartial ExitCode ExitCode.Success;
        True ↦
          host_bind
            APartial
            Bool
            ExitCode
            (put (t "\n"))
            (λwritten.
              match written {
                True ↦ host_pure APartial ExitCode ExitCode.Success;
                False ↦ complain (t "cannot write output") (ExitCode.Failure 3)
              })
      }
  }

-- Writes to stdout and says whether the write succeeded. Empty output is
-- not written.
proc put (output : Bytes) : HostIO APartial Bool visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure APartial Bool True;
    False ↦ put_bytes output
  }

proc put_bytes (output : Bytes) : HostIO APartial Bool visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Bool
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout output))
    (λwritten.
      host_pure
        APartial
        Bool
        (match written {
          Err _ ↦ False;
          Ok _ ↦ True
        }))

-- Writes one line to stderr and exits with `code`, or with 3 if the write
-- fails.
proc complain (message : Bytes) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λwritten.
      host_pure
        APartial
        ExitCode
        (match written {
          Err _ ↦ ExitCode.Failure 3;
          Ok _ ↦ code
        }))

fn is_byte (b : UInt8) (code : Int) : Bool = eq_int (uint8_to_int b) code

fn t (text : String) : Bytes = bytes_encode text
```

## Divergences from GNU seq

- **Integers only.** GNU accepts floating point: `seq 1.5`, `seq 1e2`,
  `seq 0x10` and `seq -w -.5 2` all print. The tool exits 2 with the usage
  line for any operand that is not an optional sign and decimal digits,
  leading or trailing blanks included.
- **Exit codes.** GNU exits 1 for every invalid invocation and for a write
  error. The tool exits 2 and 3, as the other tools here do.
- **Messages.** The usage line replaces GNU's error and `Try 'seq --help'`
  lines. The zero-increment message is GNU's first line only.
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
- **Not supported:** `-f FORMAT` and the long options `--separator`,
  `--equal-width`, `--format`, `--help` and `--version`.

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
- **`render_decimal` is specified only below 10^16.** The catalog renderer
  in `Capability.Parsing.Numeric` runs on a fixed digit fuel, and its
  package states its output only below 10^16, so it cannot carry the 2^64
  row. The tool renders locally with `div_int` and `mod_int`, and its fuel
  is the same operand width bound. A total `show_int` is the package's
  named fast-follow.
- **No `Int` to `UInt8` conversion, and `intToChar` returns an `Option`.**
  A digit's output byte comes from the byte string `b"0123456789"`, walked
  by the digit value. Turning operand bytes into the `List Char` the parser
  takes goes through `intToChar`, whose `None` case cannot happen for a byte
  but must still be handled.
