# `sleep`: wait for a time

`sleep [--] NUMBER[SUFFIX]...` waits for the sum of its operands, as GNU
`sleep` 9.7 does with `LC_ALL=C`. It writes the same stderr and exits with
the same status. Run it with no filesystem access needed:

```sh
ken run examples/sleep/sleep.ken.md -- [--] NUMBER[SUFFIX]...
```

A NUMBER is decimal, with an optional fraction: `5`, `0.25`, `.5` and `1.`
are all accepted. A SUFFIX of `s`, `m`, `h` or `d` scales it to seconds,
minutes, hours or days; with no SUFFIX it counts seconds. `sleep 1.5m 30`
waits two minutes. An operand outside that grammar is reported, every
operand is checked, and the run exits 1 without waiting: `sleep 0 x y`
reports `'x'` and `'y'` and exits 1.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Operands](#operands)
4. [The total in nanoseconds](#the-total-in-nanoseconds)
5. [Waiting](#waiting)
6. [Messages and exit codes](#messages-and-exit-codes)
7. [Divergences from GNU sleep](#divergences-from-gnu-sleep)
8. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution
Allow` lets root run it. The clock is not a filesystem authority:
`monotonic_now` and `sleep_until` come from `Capability.Time.Monotonic`
and visit `Clock` through `host_clock`. The tool runs in the interpreter
and makes no native parity claim.

`main` refuses an empty argument list, then reads the options, then the
operands. A refused option or operand ends the run before the clock is
read.

```ken
program capabilities FS APartial, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_pure)

import Capability.Time.Monotonic (monotonic_now, sleep_until)

import Data.Text.OperandQuote (quote_operand_list)

import Data.Time.DurationText (DecimalSeconds, MkDecimalSeconds, parse_duration)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console, Clock] =
  match input {
    MkProcessInput argv _ _ ↦
      match argv {
        Nil ↦ refuse (t "sleep: missing operand\n");
        Cons _ _ ↦
          match parse argv {
            Refused problem ↦ refuse problem;
            Parsed operands ↦
              match reading operands {
                Invalid names ↦ refuse (invalid_lines names);
                Valid total ↦ wait total
              }
          }
      }
  }
```

GNU checks for a missing operand before it reads options, and only when
there are no arguments at all. So `sleep --` has no operand to add, waits
for nothing, and exits 0, and the tool does the same.

## Options

`sleep` has no options of its own. GNU reads options anywhere among the
operands, until `--`, so any argument that starts with `-` and is not `-`
alone or `--` is refused, even after an operand: `sleep 0 -x` prints
`invalid option -- 'x'`. A cluster such as `-xy` names its first letter,
and so does a negative number: `sleep -1` prints `invalid option -- '1'`.
An argument that starts with `--` and has more after it is a long option,
refused as `unrecognized option '--foo'`. The first refused option in
argument order is the one named, and it is named before any operand is
read: `sleep x -y` names `-y` and not `x`. Every argument after `--` is an
operand, so `sleep -- -1` reports `-1` as an invalid time interval.

```ken
data Argument = Operand | EndOfOptions | LongOption | ShortOption UInt8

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
                False ↦ ShortOption second;
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption
                  }
              }
          }
      }
  }

data Parse = Parsed (List Bytes) | Refused Bytes

fn parse (args : List Bytes) : Parse =
  match args {
    Nil ↦ Parsed (Nil Bytes);
    Cons argument rest ↦
      match argument_kind argument {
        Operand ↦
          match parse rest {
            Refused problem ↦ Refused problem;
            Parsed operands ↦ Parsed (Cons Bytes argument operands)
          };
        EndOfOptions ↦ Parsed rest;
        LongOption ↦
          Refused
            (bytes_concat (t "sleep: unrecognized option '") (bytes_concat argument (t "'\n")));
        ShortOption letter ↦
          Refused
            (bytes_concat
              (t "sleep: invalid option -- '")
              (bytes_concat (one_byte letter) (t "'\n")))
      }
  }
```

## Operands

Each operand goes to `parse_duration` from `Data.Time.DurationText` as its
raw bytes. It returns the operand's exact value, `MkDecimalSeconds c k`
for `c / 10^k` seconds, or `None` for an operand outside the grammar.
`reading` either sums every operand or collects the ones refused, in
argument order, so that each is reported once and the run waits for
nothing.

```ken
data Reading = Valid DecimalSeconds | Invalid (List (List UInt8))

fn reading (operands : List Bytes) : Reading =
  match operands {
    Nil ↦ Valid (MkDecimalSeconds (0 : Int) Zero);
    Cons operand rest ↦
      combine (bytes_to_list operand) (parse_duration (bytes_to_list operand)) (reading rest)
  }

fn combine (operand : List UInt8) (parsed : Option DecimalSeconds) (later : Reading) : Reading =
  match parsed {
    None ↦
      match later {
        Valid _ ↦ Invalid (Cons (List UInt8) operand (Nil (List UInt8)));
        Invalid names ↦ Invalid (Cons (List UInt8) operand names)
      };
    Some value ↦
      match later {
        Valid sum ↦ Valid (add_seconds value sum);
        Invalid names ↦ Invalid names
      }
  }
```

The sum is exact. Two values with `j` and `k` fraction digits are added
over the larger count: a value with fewer digits has its coefficient
multiplied by ten for each digit it lacks. `add_scaled` peels one fraction
digit from both sides at once, since `c / 10^(j+1) + d / 10^(k+1)` is
`(c / 10^j + d / 10^k) / 10`, and scales the other side when one count
reaches zero.

```ken
fn add_seconds (a : DecimalSeconds) (b : DecimalSeconds) : DecimalSeconds =
  match a {
    MkDecimalSeconds c j ↦
      match b {
        MkDecimalSeconds d k ↦ add_scaled c j d k
      }
  }

fn add_scaled (c : Int) (j : Nat) (d : Int) (k : Nat) : DecimalSeconds =
  match j {
    Zero ↦ MkDecimalSeconds (add_int (mul_int c (power_of_ten k)) d) k;
    Suc fewer_j ↦
      match k {
        Zero ↦ MkDecimalSeconds (add_int c (mul_int d (power_of_ten j))) j;
        Suc fewer_k ↦
          match add_scaled c fewer_j d fewer_k {
            MkDecimalSeconds sum digits ↦ MkDecimalSeconds sum (Suc digits)
          }
      }
  }

fn power_of_ten (k : Nat) : Int =
  match k {
    Zero ↦ (1 : Int);
    Suc fewer ↦ mul_int (10 : Int) (power_of_ten fewer)
  }
```

## The total in nanoseconds

The clock counts nanoseconds, so the total `c / 10^k` seconds is
`c × 10^(9−k)` nanoseconds when `k ≤ 9`, and otherwise `c / 10^(k−9)`
rounded up, so that the tool never wakes early: `sleep 0.000000000001`
waits one nanosecond. `in_nanoseconds` counts the nine places down
together with the fraction digits, so it needs no subtraction on `Nat`.

```ken
fn nanoseconds (total : DecimalSeconds) : Int =
  match total {
    MkDecimalSeconds c k ↦ in_nanoseconds c k nine_places
  }

fn in_nanoseconds (c : Int) (k : Nat) (places : Nat) : Int =
  match k {
    Zero ↦ mul_int c (power_of_ten places);
    Suc fewer_k ↦
      match places {
        Zero ↦ divide_rounding_up c (power_of_ten k);
        Suc fewer_places ↦ in_nanoseconds c fewer_k fewer_places
      }
  }

-- For c ≥ 0 and d > 0.
fn divide_rounding_up (c : Int) (d : Int) : Int = div_int (sub_int (add_int c d) (1 : Int)) d

-- Nine nested `Suc`: a `(9 : Nat)` literal is refused here (see the
-- authoring findings).
const nine_places : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))
```

## Waiting

The deadline is the clock's reading plus the total. `sleep_until` admits
a deadline `d` with `0 ≤ d < 2^64` nanoseconds and refuses any other, so
the tool checks the range first and reports a deadline past it in its own
words, without waiting. A reading is never negative and the total never
is, so only the upper end needs a check. With a total of zero the deadline
has already been reached, and `sleep_until` returns at once.

```ken
proc wait (total : DecimalSeconds) : HostIO APartial ExitCode visits [Console, Clock] =
  host_bind
    APartial
    MonotonicInstant
    ExitCode
    (host_clock APartial MonotonicInstant monotonic_now)
    (λnow.
      match now {
        MonotonicInstant.MkMonotonicInstant reading ↦
          wait_until (add_int reading (nanoseconds total))
      })

proc wait_until (deadline : Int) : HostIO APartial ExitCode visits [Console, Clock] =
  match leq_int deadline last_deadline {
    False ↦ say (t "sleep: time interval too long for the clock\n") (ExitCode.Failure 1);
    True ↦
      host_bind
        APartial
        Unit
        ExitCode
        (host_clock
          APartial
          Unit
          (sleep_until (Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant deadline))))
        (λ_. host_pure APartial ExitCode ExitCode.Success)
  }

-- 2^64 − 1, the last deadline `sleep_until` admits.
const last_deadline : Int = sub_int (mul_int (4294967296 : Int) (4294967296 : Int)) (1 : Int)
```

## Messages and exit codes

- **0:** The tool waited for the sum of the operands, or there was none.
- **1:** An option was refused, there was no argument, or an operand was
  not a time interval; stderr says so, then gives GNU's `Try` line, and
  the tool does not wait. Or the deadline was past the clock's range, and
  stderr says so without a `Try` line.

Each refused operand gets its own line, quoted by `quote_operand_list`
from `Data.Text.OperandQuote` as GNU quotes it in the C locale: in single
quotes, with `\'` and `\\` for an apostrophe and a backslash and the C
escapes or three octal digits for the other bytes. So `it's` is reported
as `'it\'s'` and `n<LF>l` as `'n\nl'`:

    sleep: invalid time interval 'it\'s'
    Try 'sleep --help' for more information.

```ken
fn invalid_lines (names : List (List UInt8)) : Bytes =
  match names {
    Nil ↦ list_to_bytes (Nil UInt8);
    Cons name rest ↦
      bytes_concat
        (bytes_concat
          (t "sleep: invalid time interval ")
          (bytes_concat (list_to_bytes (quote_operand_list name)) (t "\n")))
        (invalid_lines rest)
  }

proc refuse (problem : Bytes) : HostIO APartial ExitCode visits [Console] =
  say
    (bytes_concat problem (t "Try 'sleep --help' for more information.\n"))
    (ExitCode.Failure 1)

-- Writes `message` to stderr and exits with `code`. A failure to write it
-- is not reported.
proc say (message : Bytes) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stderr message))
    (λ_. host_pure APartial ExitCode code)

fn one_byte (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Divergences from GNU sleep

- **Numbers `strtod` reads.** GNU reads a NUMBER with `strtod`, so it
  also accepts an exponent (`1e-9`), a hexadecimal number (`0x0p0`),
  `inf`, and leading white space (`' 0'`). The §86 grammar refuses each,
  and the tool reports it as an invalid time interval and exits 1 at once.
  `sleep inf` waits forever under GNU.
- **A total past the clock.** A total that would put the deadline at or
  past 2^64 nanoseconds on the monotonic clock, about 584 years after its
  baseline, exits 1 with `sleep: time interval too long for the clock`.
  GNU clamps such a total and waits for a very long time.
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand, so `sleep 0 -x` reports `-x` as an invalid time interval.
- **Long options.** GNU takes `--help` and `--version`, and any
  abbreviation of them. The tool refuses them as GNU refuses an unknown
  long option, with `unrecognized option '--help'`, the `Try` line, and
  exit 1.

## Authoring findings

- **No conversion to nanoseconds in the catalog.** `Data.Time.DurationText`
  returns exact decimal seconds and leaves the conversion to the client,
  as §86 says. The conversion and the exact sum of two values are written
  here with `Int` operations and recursion on `Nat`; neither needed a
  missing catalog function. A second client of the parser would write the
  same two functions, so they are candidates for that package.
- **The deadline range is the client's check.** `sleep_until` refuses a
  deadline outside `0 ≤ d < 2^64` by ending the run, with no `Err` to
  match (spec `38-ffi-io.md` §1.15). The tool therefore compares the
  deadline itself before it calls the host, and the bound `2^64 − 1` is
  spelled as a product, since the catalog exports no name for it.
- **A `Nat` literal is refused.** A numeric literal has a meaning only at
  the built-in numeric types (spec `35-numbers.md` §4), and `Nat` is not one
  of them. `const nine_places : Nat = (9 : Nat)` fails `ken check` with a
  type mismatch at the literal, so `nine_places` is nine nested `Suc`
  applications.
