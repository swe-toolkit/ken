# `sleep`: wait for a time

`sleep NUMBER[SUFFIX]...` waits for the sum of its operands, as GNU
`sleep` 9.7 does with `LC_ALL=C`. It writes the same stderr and exits with
the same status. Run it with no filesystem access needed:

```sh
ken run examples/sleep/sleep.ken.md -- NUMBER[SUFFIX]...
ken run examples/sleep/sleep.ken.md -- OPTION
```

A NUMBER is decimal, with an optional fraction: `5`, `0.25`, `.5` and `1.`
are all accepted. A SUFFIX of `s`, `m`, `h` or `d` scales it to seconds,
minutes, hours or days; with no SUFFIX it counts seconds. `sleep 1.5m 30`
waits two minutes. An operand outside that grammar is reported, every
operand is checked, and the run exits 1 without waiting: `sleep 0 x y`
reports `'x'` and `'y'` and exits 1.

`--help` and `--version` are the only options. They print this tool's text
and exit.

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

The program declares `program capabilities FS ReadOnly`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution
Allow` lets root run it. The clock is not a filesystem authority:
`monotonic_now` and `sleep_until` come from `Capability.Time.Monotonic`
and visit `Clock` through `host_clock`.

`main` refuses an empty argument list, then reads the options, then the
operands. A refused option or operand ends the run before the clock is
read.

```ken
program capabilities FS ReadOnly, RootExecution Allow

import Capability.Process.Exit (host_bind, host_clock, host_pure)

import Capability.Process.Options (Ending, first_operand_ends, misuse, read_operands)

import Capability.Process.Report (finish_early, stop)

import Capability.Time.Monotonic (monotonic_now, sleep_until)

import Data.Binary.BytesJoin (bytes_join)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Time.DurationText (DecimalSeconds, MkDecimalSeconds, parse_duration)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console, Clock] =
  match input {
    MkProcessInput argv env _ ↦
      match argv {
        Nil ↦ refuse b"missing operand";
        Cons _ _ ↦
          match read_operands b"sleep" help_text version_text (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"sleep" ending;
            Ok operands ↦
              match reading operands {
                Invalid names ↦ refuse (invalid_lines names);
                Valid total ↦ wait total
              }
          }
      }
  }

proc refuse (problem : Bytes) : HostIO ReadOnly ExitCode visits [Console] =
  finish_early ReadOnly b"sleep" (misuse b"sleep" problem)
```

GNU checks for a missing operand before it reads options, and only when
there are no arguments at all. So `sleep --` has no operand to add, waits
for nothing, and exits 0, and the tool does the same.

## Options

`read_operands` of `Capability.Process.Options` reads the arguments, as for
every tool that has no options of its own. An option may stand anywhere among
the operands, until `--`, so any other argument that starts with `-` and is not
`-` alone is refused, even after an operand: `sleep 0 -x` prints
`invalid option -- 'x'`. That holds for a negative number too: `sleep -1` prints
`invalid option -- '1'`. The first option that is refused is the one named,
before any operand is read: `sleep x -y` names `-y` and not `x`. After `--`
every argument is an operand, so `sleep -- -1` reports `-1` as an invalid time
interval. If `POSIXLY_CORRECT` is in the environment, the first operand ends the
options as `--` does.

```ken
const version_text : Bytes = b"sleep (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: sleep NUMBER[SUFFIX]...\n"
    (Cons Bytes b"   or: sleep OPTION\n"
    (Cons Bytes b"Wait for the sum of the NUMBERs, which may have a fraction. SUFFIX is s for\n"
    (Cons Bytes b"seconds, as without one, m for minutes, h for hours or d for days.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"      --help     print this text\n"
    (Cons Bytes b"      --version  print the tool's name\n"
    (Nil Bytes))))))))
```

## Operands

Each operand goes to `parse_duration` from `Data.Time.DurationText` as its
raw bytes. It returns the operand's exact value, `MkDecimalSeconds c k`
for `c / 10^k` seconds, or `None` for an operand outside the grammar.
`reading` either sums every operand or collects the ones refused, in
argument order, so that each is reported once and the run waits for
nothing.

`Data.Text.CountText`, which reads the numbers of most tools, does not fit
here: it reads whole numbers, and `1.5m` has a fraction.

```ken
data Reading = Valid DecimalSeconds | Invalid (List Bytes)

fn reading (operands : List Bytes) : Reading =
  match operands {
    Nil ↦ Valid (MkDecimalSeconds (0 : Int) Zero);
    Cons operand rest ↦ combine operand (parse_duration (bytes_to_list operand)) (reading rest)
  }

fn combine (operand : Bytes) (parsed : Option DecimalSeconds) (later : Reading) : Reading =
  match parsed {
    None ↦
      match later {
        Valid _ ↦ Invalid (Cons Bytes operand (Nil Bytes));
        Invalid names ↦ Invalid (Cons Bytes operand names)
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
proc wait (total : DecimalSeconds) : HostIO ReadOnly ExitCode visits [Console, Clock] =
  host_bind
    ReadOnly
    MonotonicInstant
    ExitCode
    (host_clock ReadOnly MonotonicInstant monotonic_now)
    (λnow.
      match now {
        MonotonicInstant.MkMonotonicInstant reading ↦
          wait_until (add_int reading (nanoseconds total))
      })

proc wait_until (deadline : Int) : HostIO ReadOnly ExitCode visits [Console, Clock] =
  match leq_int deadline last_deadline {
    False ↦ stop ReadOnly b"sleep" b"time interval too long for the clock";
    True ↦
      host_bind
        ReadOnly
        Unit
        ExitCode
        (host_clock
          ReadOnly
          Unit
          (sleep_until (Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant deadline))))
        (λ_. host_pure ReadOnly ExitCode ExitCode.Success)
  }

-- 2^64 − 1, the last deadline `sleep_until` admits.
const last_deadline : Int = sub_int (mul_int (4294967296 : Int) (4294967296 : Int)) (1 : Int)
```

## Messages and exit codes

- **0:** The tool waited for the sum of the operands, or there was none, or it
  printed the text of `--help` or `--version`.
- **1:** An option was refused, there was no argument, or an operand was
  not a time interval; stderr says so, then gives GNU's `Try` line, and
  the tool does not wait. Or the deadline was past the clock's range, and
  stderr says so without a `Try` line. Or the text of an option could not be
  written.

Each refused operand gets its own line, quoted by `quote_operand_bytes`
from `Data.Text.OperandQuote` as GNU quotes it in the C locale: in single
quotes, with `\'` and `\\` for an apostrophe and a backslash and the C
escapes or three octal digits for the other bytes. So `it's` is reported
as `'it\'s'` and `n<LF>l` as `'n\nl'`:

    sleep: invalid time interval 'it\'s'
    Try 'sleep --help' for more information.

```ken
-- The lines for the refused operands. The first has no `sleep: ` yet, and none has one at
-- the end.
fn invalid_lines (names : List Bytes) : Bytes =
  match names {
    Nil ↦ b"";
    Cons name rest ↦
      bytes_concat
        (bytes_concat b"invalid time interval " (quote_operand_bytes name))
        (match rest {
          Nil ↦ b"";
          Cons _ _ ↦ bytes_concat b"\nsleep: " (invalid_lines rest)
        })
  }
```

## Divergences from GNU sleep

- **Numbers `strtod` reads.** GNU reads a NUMBER with `strtod`, so it
  also accepts an exponent (`1e-9`), a hexadecimal number (`0x0p0`),
  `inf`, a sign (`+1`, `-- -0`), and leading white space (`' 0'`). The §86
  grammar refuses each, and the tool reports it as an invalid time interval
  and exits 1 at once. `sleep inf` waits forever under GNU.
- **A total past the clock.** A total that would put the deadline at or
  past 2^64 nanoseconds on the monotonic clock, about 584 years after its
  baseline, exits 1 with `sleep: time interval too long for the clock`.
  GNU clamps such a total and waits for a very long time.
- **`--help` and `--version`** print this tool's own text.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 5 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  400 generated command lines. The rows of the test run it in the interpreter only.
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
