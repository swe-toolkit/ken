# `expand`: convert tabs to spaces

`expand [OPTION]... [FILE]...` writes the FILEs to standard output with each tab
converted to spaces up to the next tab stop, as GNU `expand` 9.7 does with
`LC_ALL=C`. With no FILE, or where FILE is `-`, it reads standard input.

```sh
ken run examples/expand/expand.ken.md -- [OPTION]... [FILE]...
```

| Option | Meaning |
|---|---|
| `-t N`, `--tabs=N` | tab stops every N columns, instead of 8 |
| `-N` | the same as `-t N` |
| `-i`, `--initial` | convert only the tabs among the blanks at the start of a line |
| `--help`, `--version` | print this tool's text and exit |

[README.md](README.md) states what the tool prints, the laws behind the
output, the exit codes and the divergences from GNU. This file is the
program, section by section. The conversion itself is the catalog's
`Data.Text.Expand` (spec §80); the tool reads the options and the input, and
writes the result.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [The tab size](#the-tab-size)
4. [The operands in turn](#the-operands-in-turn)
5. [Messages](#messages)
6. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it.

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
    ValueMayFollow,
    ValueMustFollow,
    ValueRule,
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

import Data.Text.Expand (ExpandState, ExpandStep, MkExpandStep, expand_start, expand_step)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.TabStops
  (OneTabSize, SeveralTabStops, TabStops, no_tab_stops, read_tab_stops, tab_size)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"expand" ending;
            Ok job ↦
              match job {
                MkJob initial size operands ↦
                  expand_each
                    cap
                    (expand_step initial (columns size))
                    (MkProgress expand_start no_report)
                    operands
              }
          }
      }
  }
```

## Options

Options may come before or after the operands, and letters may share an argument,
as in `-it4`. After `--` every argument is an operand, and a lone `-` is one
anywhere. If `POSIXLY_CORRECT` is set, the first operand ends the options too. The
arguments are read in order, and the first `--help`, `--version` or refused option
ends the run. A tab size of 0 is found last, as in GNU, because it is asked for
when every argument has been read.

`Capability.Process.Options` does this, and makes the text of `--help` from
`named_options`, which stand in the order in which GNU lists the names if a start
fits several. A digit is an option too: it is the first digit of N, and the rest of
the argument follows it.

```ken
-- The tool's own name for each option. `SizeFrom` holds the digit.
data Meaning = InitialOnly | SizeIs | SizeFrom Bytes | PrintsHelp | PrintsVersion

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
      b"tab stops every N columns, not 8"
      SizeIs)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'i'
      Proved
      b"--initial"
      Valueless
      b"convert no tabs after the first other character of a line"
      InitialOnly)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))

const digit_options : List (Described Meaning) =
  Cons (Described Meaning) (only_letter Meaning '0' Proved more b"" (SizeFrom b"0"))
  (Cons (Described Meaning) (only_letter Meaning '1' Proved more b"" (SizeFrom b"1"))
  (Cons (Described Meaning) (only_letter Meaning '2' Proved more b"" (SizeFrom b"2"))
  (Cons (Described Meaning) (only_letter Meaning '3' Proved more b"" (SizeFrom b"3"))
  (Cons (Described Meaning) (only_letter Meaning '4' Proved more b"" (SizeFrom b"4"))
  (Cons (Described Meaning) (only_letter Meaning '5' Proved more b"" (SizeFrom b"5"))
  (Cons (Described Meaning) (only_letter Meaning '6' Proved more b"" (SizeFrom b"6"))
  (Cons (Described Meaning) (only_letter Meaning '7' Proved more b"" (SizeFrom b"7"))
  (Cons (Described Meaning) (only_letter Meaning '8' Proved more b"" (SizeFrom b"8"))
  (Cons (Described Meaning) (only_letter Meaning '9' Proved more b"" (SizeFrom b"9"))
  (Nil (Described Meaning)))))))))))

const more : ValueRule = ValueMayFollow b"N"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: expand [OPTION]... [FILE]...\n"
    (Cons Bytes b"Write each FILE with its tabs converted to spaces.\n"
    (Cons Bytes b"With no FILE, or if FILE is -, read standard input.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning named_options)
    (Cons Bytes b"\n"
    (Cons Bytes b"-N is the same as -t N.\n"
    (Nil Bytes))))))))

-- Whether `-i` was given, the tab stops so far, and the operands, the last one first.
data Asked = MkAsked Bool TabStops (List Bytes)

-- Whether only the blanks at the start of a line count, the tab size, and the operands.
data Job = MkJob Bool Int (List Bytes)

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described Meaning Asked b"expand" options posix after_argument
    (MkAsked False no_tab_stops (Nil Bytes))
    argv {
    Err ending ↦ Err Ending Job ending;
    Ok asked ↦ settled asked
  }

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked initial stops operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Asked (MkAsked initial stops (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match meaning {
            InitialOnly ↦ Ok Ending Asked (MkAsked True stops operands);
            SizeIs ↦ with_size (text_or_none value) asked;
            SizeFrom digit ↦ with_size (bytes_concat digit (text_or_none value)) asked;
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"expand (Ken examples)\n")
          }
      }
  }

fn text_or_none (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some text ↦ text
  }

fn with_size (text : Bytes) (asked : Asked) : Result Ending Asked =
  match asked {
    MkAsked initial stops operands ↦
      match read_tab_stops b"expand" (bytes_to_list text) stops {
        Err problem ↦ Err Ending Asked (Refusal problem);
        Ok next ↦ Ok Ending Asked (MkAsked initial next operands)
      }
  }

fn settled (asked : Asked) : Result Ending Job =
  match asked {
    MkAsked initial stops operands ↦
      match tab_size stops {
        Err problem ↦ Err Ending Job (Refusal problem);
        Ok size ↦
          match size {
            SeveralTabStops ↦ Err Ending Job (Refusal b"a list of tab stops is not supported");
            OneTabSize size ↦ Ok Ending Job (MkJob initial size (or_stdin operands))
          }
      }
  }

fn or_stdin (backwards : List Bytes) : List Bytes =
  match backwards {
    Nil ↦ Cons Bytes b"-" (Nil Bytes);
    Cons _ _ ↦ reverse Bytes backwards
  }
```

## The tab size

`Data.Text.TabStops` reads N, which may be a list of tab stops, and gives GNU's
message for each mistake in it. The tool takes one size, and a list ends the run
with a message of its own. Blanks and commas around a number do not make a list,
and neither do `/N` and `+N` alone.

`expand_step` takes the spacing as a `Nat`. `main` builds it once, and the same
`Nat` goes to every piece, as spec §80 §2 requires of a streaming client: one
spacing for the whole input. The `Nat` is unary, one cell for each column of
spacing, so a size below 2^63 that is still too large to build does not finish, on
any input.

```ken
fn columns (size : Int) : Nat = nat_of_bin (bin_of_digits (decimal_octets size))
```

## The operands in turn

The operands are one input: `expand_each` passes the state that each operand
leaves to the next one. So a tab at the start of a file goes to the stop that the
last line before it asks for, if that line has no newline. An operand that cannot
be read is reported, the ones after it are still converted, and the run exits with
1. The state is then that of the octets read before the failure.

`feedOperand` of `Capability.System.Operand` opens an operand, or takes standard
input for `-`, reads it in pieces of at most 4096 octets, and closes it. Each piece
goes through `expand_step`, and what it gives is written before the next one is
read. The `ExpandState`, the true column and whether the line so far is all blanks,
is carried from piece to piece, starting at `expand_start`. So a line that crosses
a read boundary is expanded as one line, which `expand_chunked` makes exact. The
end of the input writes nothing more: the state holds no octets.

```ken
-- The state after the last octet read, and what has failed so far.
data Progress = MkProgress ExpandState Report

-- What an operand comes to: the run goes on, perhaps with something to report, or standard
-- output has ended it.
data Outcome = GoesOn Progress (Option ResourceError) | Halts Report

proc expand_each
      (cap : Cap ReadOnly)
      (step : ExpandState → List UInt8 → ExpandStep)
      (progress : Progress)
      (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦
      match progress {
        MkProgress _ report ↦ finish ReadOnly b"expand" report
      };
    Cons operand rest ↦
      host_bind
        ReadOnly
        (OperandAnswer (Fed Progress Report))
        ExitCode
        (feedOperand ReadOnly Progress Report cap operand (expand_piece step) progress)
        (λanswer.
          match outcome_of progress answer {
            Halts report ↦ finish ReadOnly b"expand" report;
            GoesOn next problem ↦
              host_bind
                ReadOnly
                Progress
                ExitCode
                (reported operand next problem)
                (λlater. expand_each cap step later rest)
          })
  }

proc expand_piece
      (step : ExpandState → List UInt8 → ExpandStep) (progress : Progress) (piece : Bytes)
    : HostIO ReadOnly (Turn Progress Report)
    visits [Console] =
  match progress {
    MkProgress state report ↦
      match step state (bytes_to_list piece) {
        MkExpandStep emitted next ↦
          host_bind
            ReadOnly
            Sent
            (Turn Progress Report)
            (put_piece ReadOnly b"expand" lost_piece_ends (list_to_bytes emitted) report)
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

An operand that cannot be read prints `expand: NAME: REASON`, GNU's message.
REASON is the C library's text for the error the host gave, except where the
README's divergences say otherwise. NAME is quoted by `shell_escape_bytes`, as GNU
quotes a name in its messages: bare when it needs no quotes, so `nope` stays `nope`
and `a b` becomes `'a b'`.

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
              b"expand"
              (around (shell_escape_bytes operand) b": " (resource_error_text why))
              report)
            (λlater. host_pure ReadOnly Progress (MkProgress state later))
      }
  }
```

Output that cannot be written does not end the run at once, so later operands that
cannot be read are still named. The end of the run prints
`expand: write error: REASON`, without the reason if a message came after the last
lost output. GNU collects its output in 4096 octets. When more than that is lost at
once, it reports the loss and ends the run there, and so does the tool. If the
reader of a pipe has gone, the run ends at once.

```ken
const lost_piece_ends : PieceRule = MkPieceRule 4097 b"write error"
```

## Authoring findings

- **The spacing is unary.** `expand_step` takes the spacing as a `Nat`, so
  a large `-t` below 2^63 cannot be built and the run does not finish. A
  binary spacing in the package would let any size GNU accepts work.
- **Per-tab cost.** Each converted HT costs time linear in its column in
  the package (a known finding, its repair framed for Foundation). The
  tests keep the number of tabs small; the tool does not work around it.
- **Each digit is an option of its own** in the description, ten in all. The step
  gets the meaning of an option and not its letter, so the digit stands in the
  meaning.
