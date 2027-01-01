# `unexpand`: convert spaces to tabs

`unexpand [OPTION]... [FILE]...` writes the FILEs to standard output with runs of
blanks converted to tabs, as GNU `unexpand` 9.7 does with `LC_ALL=C`. Only the
blanks at the start of a line are converted, unless `-a` or `-t` asks for all of
them. With no FILE, or where FILE is `-`, it reads standard input.

```sh
ken run examples/unexpand/unexpand.ken.md -- [OPTION]... [FILE]...
```

| Option | Meaning |
|---|---|
| `-a`, `--all` | convert every run of blanks |
| `-t N`, `--tabs=N` | tab stops every N columns, instead of 8, and `-a` |
| `-N` | tab stops every N columns, without `-a` |
| `--first-only` | convert only the blanks at the start of a line, whatever `-a` and `-t` say |
| `--help`, `--version` | print this tool's text and exit |

The conversion is the catalog's `unexpand_step` and `unexpand_finish` from
`Data.Text.Unexpand` (spec §81). This file reads the options and the input
and writes the result; it does no column arithmetic.

## Contents

1. [What the output satisfies](#what-the-output-satisfies)
2. [The program](#the-program)
3. [Options](#options)
4. [The tab size](#the-tab-size)
5. [The operands in turn](#the-operands-in-turn)
6. [Messages](#messages)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## What the output satisfies

`Data.Text.Unexpand` proves these laws of the two functions the tool calls:

- `unexpand_round_trip`: expanding the output gives the expansion of the
  input, so no line changes the columns its text stands in. The law takes
  facts about the bytes HT and SP as premises, which the kernel cannot
  compute, and this file does not discharge them.
- `unexpand_chunked`: stepping two chunks in turn gives what one step over
  both gives. So it does not matter where a read ends, or where one FILE
  ends and the next begins.

A run of SPs is written only when it reaches a tab stop or ends. The state
between two chunks holds the SPs still undecided, and `unexpand_finish`
writes them after the last input.

## The program

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. It also
[builds natively](#authoring-findings).

`main` reads all the options before it opens a file. It builds the tab size once,
and every piece of every input is converted with it.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Parsing.Numeric (decimal_octets)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Refusal,
    ValueMustFollow,
    Valueless,
    first_operand_ends,
    letter_and_name,
    only_letter,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (MkPieceRule,
    PieceRule,
    Report,
    RunEnds,
    Sent,
    StillOpen,
    complain,
    finish,
    finish_early,
    no_report,
    put_piece)

import Capability.System.ErrorText (resource_error_text)

import Capability.System.IO (Again, Done, Turn)

import Capability.System.Operand
  (Fed,
    FedToEnd,
    FedToFailure,
    FedUntil,
    OperandAnswer,
    OperandRead,
    OperandUnclosed,
    OperandUnopened,
    feedOperand)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.Binary (bin_of_digits, nat_of_bin)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.TabStops
  (MkTabStops,
    OneTabSize,
    SeveralTabStops,
    TabStops,
    largest_stop,
    no_tab_stops,
    read_tab_stops,
    tab_size)

import Data.Text.Unexpand
  (MkUnexpandStep, UnexpandState, UnexpandStep, unexpand_finish, unexpand_start, unexpand_step)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"unexpand" ending;
            Ok job ↦
              match job {
                MkJob all size operands ↦
                  unexpand_each
                    cap
                    (unexpand_step all (columns size))
                    (MkProgress unexpand_start no_report)
                    operands
              }
          }
      }
  }
```

## Options

Options may come before or after the operands, and letters may share an argument,
as in `-at4`. After `--` every argument is an operand, and a lone `-` is one
anywhere. If `POSIXLY_CORRECT` is set, the first operand ends the options too. The
arguments are read in order, and the first `--help`, `--version` or refused option
ends the run. A tab size of 0 is found last, as in GNU, because it is asked for
when every argument has been read.

`Capability.Process.Options` does this, and makes the text of `--help` from
`named_options`, which stand in the order in which GNU lists the names if a start
fits several.

**Digits are options too, one each.** So `-48` is the N 48, and so is `-4 -8`, and
another letter may stand after them, as in `-8a`. A comma ends the number, and the
next digit begins another one.

```ken
-- The tool's own name for each option.
data Meaning =
  SizeIs
  | AllBlanks
  | FirstOnly
  | Digit Int
  | NumberEnds
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  list_append (Described Meaning) named_options digit_options

const named_options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      't'
      Proved
      b"--tabs"
      (ValueMustFollow b"N")
      b"tab stops every N columns, not 8, and convert all blanks"
      SizeIs)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'a'
      Proved
      b"--all"
      Valueless
      b"convert all blanks, not only those at the start of a line"
      AllBlanks)
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--first-only"
      Valueless
      b"convert only the blanks at the start of a line"
      FirstOnly)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))

const digit_options : List (Described Meaning) =
  Cons (Described Meaning) (only_letter Meaning '0' Proved Valueless b"" (Digit 0))
  (Cons (Described Meaning) (only_letter Meaning '1' Proved Valueless b"" (Digit 1))
  (Cons (Described Meaning) (only_letter Meaning '2' Proved Valueless b"" (Digit 2))
  (Cons (Described Meaning) (only_letter Meaning '3' Proved Valueless b"" (Digit 3))
  (Cons (Described Meaning) (only_letter Meaning '4' Proved Valueless b"" (Digit 4))
  (Cons (Described Meaning) (only_letter Meaning '5' Proved Valueless b"" (Digit 5))
  (Cons (Described Meaning) (only_letter Meaning '6' Proved Valueless b"" (Digit 6))
  (Cons (Described Meaning) (only_letter Meaning '7' Proved Valueless b"" (Digit 7))
  (Cons (Described Meaning) (only_letter Meaning '8' Proved Valueless b"" (Digit 8))
  (Cons (Described Meaning) (only_letter Meaning '9' Proved Valueless b"" (Digit 9))
  (Cons (Described Meaning) (only_letter Meaning ',' Proved Valueless b"" NumberEnds)
  (Nil (Described Meaning))))))))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: unexpand [OPTION]... [FILE]...\n"
    (Cons
      Bytes
      b"Write each FILE with the blanks at the start of its lines converted to tabs.\n"
    (Cons Bytes b"With no FILE, or if FILE is -, read standard input.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning named_options)
    (Cons Bytes b"\n"
    (Cons Bytes b"-N gives tab stops every N columns, and does not turn on -a.\n"
    (Nil Bytes))))))))

-- What counts as asked for: `-a`, or a `-t`; and `--first-only`.
data Runs = MkRuns Bool Bool

-- The runs, the tab stops so far, the number that digits have begun, and the operands, the
-- last one first.
data Asked = MkAsked Runs TabStops (Option Int) (List Bytes)

-- Whether all blanks are converted, the tab size, and the operands.
data Job = MkJob Bool Int (List Bytes)

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described Meaning Asked b"unexpand" options posix after_argument
    (MkAsked (MkRuns False False) no_tab_stops (None Int) (Nil Bytes))
    argv {
    Err ending ↦ Err Ending Job ending;
    Ok asked ↦ settled (number_ended asked)
  }

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked runs stops number operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Asked (MkAsked runs stops number (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match meaning {
            SizeIs ↦ with_size value (MkAsked (with_all runs) stops number operands);
            AllBlanks ↦ Ok Ending Asked (MkAsked (with_all runs) stops number operands);
            FirstOnly ↦ Ok Ending Asked (MkAsked (with_first_only runs) stops number operands);
            Digit digit ↦
              match with_digit number digit {
                None ↦ Err Ending Asked (Refusal b"tab stop value is too large");
                Some more ↦ Ok Ending Asked (MkAsked runs stops (Some Int more) operands)
              };
            NumberEnds ↦ Ok Ending Asked (number_ended asked);
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"unexpand (Ken examples)\n")
          }
      }
  }

fn with_all (runs : Runs) : Runs =
  match runs {
    MkRuns _ first_only ↦ MkRuns True first_only
  }

fn with_first_only (runs : Runs) : Runs =
  match runs {
    MkRuns all _ ↦ MkRuns all True
  }

-- The number with one more digit, or nothing if it is too large.
fn with_digit (number : Option Int) (digit : Int) : Option Int =
  let next : Int =
    match number {
      None ↦ digit;
      Some before ↦ add_int (mul_int before 10) digit
    }
  in
    match leq_int next largest_stop {
      True ↦ Some Int next;
      False ↦ None Int
    }

-- A number that digits have begun becomes a tab stop.
fn number_ended (asked : Asked) : Asked =
  match asked {
    MkAsked runs stops number operands ↦
      match number {
        None ↦ asked;
        Some stop ↦
          match stops {
            MkTabStops backwards every later ↦
              MkAsked
                runs
                (MkTabStops (Cons Int stop backwards) every later)
                (None Int)
                operands
          }
      }
  }

-- `-t` comes always with a value, by its rule.
fn with_size (value : Option Bytes) (asked : Asked) : Result Ending Asked =
  match value {
    None ↦ Ok Ending Asked asked;
    Some text ↦
      match asked {
        MkAsked runs stops number operands ↦
          match read_tab_stops b"unexpand" (bytes_to_list text) stops {
            Err problem ↦ Err Ending Asked (Refusal problem);
            Ok next ↦ Ok Ending Asked (MkAsked runs next number operands)
          }
      }
  }

fn settled (asked : Asked) : Result Ending Job =
  match asked {
    MkAsked runs stops _ operands ↦
      match tab_size stops {
        Err problem ↦ Err Ending Job (Refusal problem);
        Ok size ↦
          match size {
            SeveralTabStops ↦ Err Ending Job (Refusal b"a list of tab stops is not supported");
            OneTabSize size ↦ Ok Ending Job (MkJob (converts_all runs) size (or_stdin operands))
          }
      }
  }

fn converts_all (runs : Runs) : Bool =
  match runs {
    MkRuns all first_only ↦
      match first_only {
        True ↦ False;
        False ↦ all
      }
  }

fn or_stdin (backwards : List Bytes) : List Bytes =
  match backwards {
    Nil ↦ Cons Bytes b"-" (Nil Bytes);
    Cons _ _ ↦ reverse Bytes backwards
  }
```

## The tab size

`Data.Text.TabStops` reads the N of `-t`, which may be a list of tab stops, and
gives GNU's message for each mistake in it. The tool takes one size, and a list
ends the run with a message of its own. Blanks and commas around a number do not
make a list, and neither do `/N` and `+N` alone.

`unexpand_step` takes the size as a `Nat`, one cell for each column. A size below
2^63 that is too large to build does not finish, on any input.

```ken
fn columns (size : Int) : Nat = nat_of_bin (bin_of_digits (decimal_octets size))
```

## The operands in turn

The operands are one input. `unexpand_each` passes the state that each operand
leaves to the next one and calls `unexpand_finish` once, after the last. An operand
that cannot be read is reported, the ones after it are still converted, and the run
exits with 1. The state is then that of the octets read before the failure: for a
file that does not open, the state it was given.

`feedOperand` of `Capability.System.Operand` opens an operand, or takes standard
input for `-`, reads it in pieces of at most 4096 octets, and closes it. Each piece
goes through `unexpand_step`, and what it gives is written before the next one is
read, so memory does not grow with the input. A second `-` finds standard input at
its end and adds nothing.

```ken
-- The state after the last octet read, and what has failed so far.
data Progress = MkProgress UnexpandState Report

-- What an operand comes to: the run goes on, perhaps with something to report, or standard
-- output has ended it.
data Outcome = GoesOn Progress (Option ResourceError) | Halts Report

proc unexpand_each
      (cap : Cap ReadOnly)
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (progress : Progress)
      (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦
      match progress {
        MkProgress state report ↦
          host_bind
            ReadOnly
            Sent
            ExitCode
            (put (unexpand_finish state) report)
            (λsent.
              match sent {
                StillOpen last ↦ finish ReadOnly b"unexpand" last;
                RunEnds last ↦ finish ReadOnly b"unexpand" last
              })
      };
    Cons operand rest ↦
      host_bind
        ReadOnly
        (OperandAnswer (Fed Progress Report))
        ExitCode
        (feedOperand ReadOnly Progress Report cap operand (unexpand_piece step) progress)
        (λanswer.
          match outcome_of progress answer {
            Halts report ↦ finish ReadOnly b"unexpand" report;
            GoesOn next problem ↦
              host_bind
                ReadOnly
                Progress
                ExitCode
                (reported operand next problem)
                (λlater. unexpand_each cap step later rest)
          })
  }

proc unexpand_piece
      (step : UnexpandState → List UInt8 → UnexpandStep) (progress : Progress) (piece : Bytes)
    : HostIO ReadOnly (Turn Progress Report)
    visits [Console] =
  match progress {
    MkProgress state report ↦
      match step state (bytes_to_list piece) {
        MkUnexpandStep emitted next ↦
          host_bind
            ReadOnly
            Sent
            (Turn Progress Report)
            (put emitted report)
            (λsent.
              host_pure
                ReadOnly
                (Turn Progress Report)
                (match sent {
                  StillOpen later ↦ Again Progress Report (MkProgress next later);
                  RunEnds last ↦ Done Progress Report last
                }))
      }
  }

-- As in GNU, a failed close is reported in place of a failed read.
fn outcome_of (before : Progress) (answer : OperandAnswer (Fed Progress Report)) : Outcome =
  match answer {
    OperandUnopened why ↦ GoesOn before (Some ResourceError why);
    OperandRead fed ↦ after_reading fed (None ResourceError);
    OperandUnclosed fed why ↦ after_reading fed (Some ResourceError why)
  }

fn after_reading (fed : Fed Progress Report) (unclosed : Option ResourceError) : Outcome =
  match fed {
    FedUntil report ↦ Halts report;
    FedToEnd progress ↦ GoesOn progress unclosed;
    FedToFailure progress why ↦
      match unclosed {
        None ↦ GoesOn progress (Some ResourceError why);
        Some _ ↦ GoesOn progress unclosed
      }
  }
```

## Messages

An operand that cannot be read prints `unexpand: NAME: REASON`, GNU's message.
REASON is the C library's text for the error the host gave. NAME is quoted by
`shell_escape_bytes`, as GNU quotes a name in its messages: bare when it needs
no quotes, so `nope` stays `nope` and `a b` becomes `'a b'`.

```ken
proc reported
      (operand : Bytes) (progress : Progress) (problem : Option ResourceError)
    : HostIO ReadOnly Progress
    visits [Console] =
  match problem {
    None ↦ host_pure ReadOnly Progress progress;
    Some why ↦
      match progress {
        MkProgress state report ↦
          host_bind
            ReadOnly
            Report
            Progress
            (complain
              ReadOnly
              b"unexpand"
              (around (shell_escape_bytes operand) b": " (resource_error_text why))
              report)
            (λlater. host_pure ReadOnly Progress (MkProgress state later))
      }
  }
```

Output that cannot be written does not end the run at once, so later operands that
cannot be read are still named. The end of the run prints
`unexpand: write error: REASON`, without the reason if a message came after the last
lost output. GNU collects its output in 4096 octets. When more than that is lost at
once, it reports the loss and ends the run there, and so does the tool. If the
reader of a pipe has gone, the run ends at once.

```ken
const lost_piece_ends : PieceRule = MkPieceRule 4097 b"write error"

proc put (octets : List UInt8) (report : Report) : HostIO ReadOnly Sent visits [Console] =
  put_piece ReadOnly b"unexpand" lost_piece_ends (list_to_bytes octets) report
```

## Exit codes

- **0:** Every input was read and converted, or the text of `--help` or `--version`
  was written.
- **1:** An option or a tab size was refused, and nothing was converted; or
  an input could not be read, and the others were converted; or output could
  not be written. Stderr says which, unless the reader of a pipe has gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Lists of tab stops** are refused with `unexpand: a list of tab stops is not
  supported` and exit 1. Such a list is `-t 2,4`, `-t 2 -t 4`, `-t 2,/4` or `-2,4`.
- **`--help` and `--version`** print this tool's own text.
- **Large sizes.** A size below 2^63 that is too large to build as a `Nat`
  does not finish. GNU stops with `memory exhausted`.
- **A stop that is too large, with a `/` or `+` at once after it,** makes GNU repeat
  its messages, for some texts without end. The tool gives each once.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **Closed standard streams.** A closed standard input reads as empty, and a closed
  standard output takes every write, with exit 0. GNU prints `Bad file descriptor`
  for either and exits 1.
- **An input that does not end.** After almost 2^55 reads it is reported with `File
  too large`. Under `ken run` a read of a single octet took 0.09 seconds of
  processor time, so that is over 50 million years away.

## Authoring findings

- **A failed release drops the body's value.** `withResource` returns the
  body's error beside the release error, but not the body's value. A client
  that needs the value has to return it as an error, as `convert_file` does.
- **The tab size is unary.** `unexpand_step` takes it as a `Nat`, so a large
  size cannot be built. A binary size in the package would let any size GNU
  accepts work.
- **Long lines are slow.** `unexpand_step` works out the distance to the
  next stop from the column, one step for each column, for every octet. So
  the time for a line grows with the square of its width: on the catalog at
  `3ce2bbccd` with the debug build, a line of 500 columns took 63 s and one
  of 1000 was stopped after 75 s, on a busy machine where a short line took
  34 s. The test of the read boundary keeps its columns small with BS. The
  repair belongs to the package.
- **Copied code.** The options loop is copied from `examples/sort`, and `after`
  and `equals` from `examples/numfmt`. No catalog function matches a literal
  against an argument. The digits are read by `Data.Numeric.Binary` instead of
  the arithmetic in `examples/expand`.
- **The tool builds natively, and its memory is limited.** The resource profile that
  `ken native-build` is given fixes the memory of the program, and the program gives
  most of it back from one piece of 4,096 octets to the next. With 65,536 nodes in
  each region it converts more than a million octets of short lines. A single line
  holds up to 16,245 octets with `-a`. A TAB needs more than a letter, and the
  program ends in a file with 1,450 of them in a row. It then prints `ken native
  trap: capacity exhausted: invocation nodes: limit 65536, requested 65537` and ends
  by SIGABRT. Up to there its output and exit code equal GNU's for 7 command lines:
  one and two FILEs, an empty one, a missing one, `-a`, `-t 4` and an N that is no
  number. The rows of this tool's test run it under `ken run` only, which has no
  such limit.
