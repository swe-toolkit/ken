# `cat`: write files and standard input, one after another

`cat [OPTION]... [FILE]...` writes each FILE to standard output in argument
order, as GNU `cat` does with `LC_ALL=C`. With no FILE, or where FILE is
`-`, it reads standard input. FILE is any path:

```sh
ken run examples/cat/cat.ken.md -- [OPTION]... [FILE]...
```

| Option | Effect |
|---|---|
| `-n`, `--number` | number every line |
| `-b`, `--number-nonblank` | number only lines that are not blank; overrides `-n` |
| `-s`, `--squeeze-blank` | write a run of blank lines as one |
| `-v`, `--show-nonprinting` | show non-printing bytes as `^X` and `M-X`, except TAB and LF |
| `-E`, `--show-ends` | show `$` before each LF |
| `-T`, `--show-tabs` | show TAB as `^I` |
| `-A`, `--show-all` | `-vET` |
| `-e`, `-t` | `-vE`, `-vT` |
| `-u` | accepted and ignored |
| `--help`, `--version` | print this tool's text and exit |

All operands are one stream. Line numbers, runs of blank lines and an
unfinished last line carry over from each operand to the next.

## Contents

1. [What is proved](#what-is-proved)
2. [The entry point](#the-entry-point)
3. [Options](#options)
4. [Numbering and squeezing](#numbering-and-squeezing)
5. [The operands in turn](#the-operands-in-turn)
6. [Reading](#reading)
7. [Output and messages](#output-and-messages)
8. [Exit codes](#exit-codes)
9. [Divergences from GNU cat](#divergences-from-gnu-cat)
10. [Time](#time)
11. [The theorems](#the-theorems)
12. [Authoring findings](#authoring-findings)

## What is proved

These theorems hold for every input, and there is no `Axiom` in them. Each is
stated in [The theorems](#the-theorems) as a claim, and proved in
[`cat_proof.ken.md`](cat_proof.ken.md). That file is the rest of this source. The
tool's test joins the two and checks them, so `ken check` on this page alone
checks the claims, and not the proofs.

**What the run of `main` ends with:**

- **`prints_every_operand`**: if the host refuses nothing and both outputs are
  open, standard output gets what all operands hold, in order, rendered as the
  options ask. Each operand that cannot be opened or read gets one message, and
  the others are still printed. The exit code is 0 exactly if none failed, and
  no file stays open. No operand may have more than about 2^55 octets.
- **`success_means_all_was_printed`**: if standard output is open and the exit
  code is 0, then no operand failed, all was printed, and there is no message.
  That holds also where the host refuses reads, writes or a buffer.

**What is printed:**

- **`prints_line_by_line`**: for all options it is what a plain description
  says: take the lines, drop blank ones after a blank one if `-s` is given, and
  write each line, after its number if it gets one.
- **`copies_the_input`**: without options it is the input.
- **`cuts_do_not_show`**: it does not depend on where the input is cut into
  pieces, by the reads or by the operands.
- **`numbers_go_up_by_one`**: with `-n` the lines get 1, 2, 3 and so on.
- **`squeezed_lines_have_no_blank_pair`**,
  **`squeezed_output_has_no_blank_pair`**: `-s` leaves no two blank lines
  together.
- **`prints_only_visible_octets`**: with `-v` it has only octets that can be
  seen, and LF and TAB. The theorem asks that each octet of the input has a
  number from 0 to 255, which is so for every file, but which the kernel does
  not know.

The theorems rest on what the prelude states about its primitives, such as that
octets survive the way through `Bytes`.

**Not proved:**

- **That the system answers as the model does.** In the model a file does not
  change while it is read, and standard output is none of the files. Other
  programs and signals do not occur.
- **What a run leaves behind if the host refuses something** and the exit code is
  not 0.
- **That GNU prints the same.** The recorded rows of this tool's test say that.
  They also compare what stands on both sides of a theorem: how a number is laid
  out (`label`), how a message reads (`about`), and which name means standard
  input. What the notation of `-v` is for each octet is in the laws of
  `Data.Text.Visible`.
- **What refused arguments, `--help` and `--version` print.**

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read, and cannot write one. It follows
every symbolic link. `RootExecution Allow` lets root run it. `main` reads the
arguments, then prints a text of its own, refuses the arguments, or writes the
operands.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (decimal_octets)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Refusal,
    RefusalWith,
    Valueless,
    fits_as_letter,
    letter_and_name,
    letters_once,
    only_letter,
    only_name,
    options_help,
    read_described)

import Capability.System.ErrorText (io_error_text, is_broken_pipe, resource_error_text)

import Capability.System.HostModel
  (AllGranted,
    HostAgrees,
    HostAnswers,
    MkModelFile,
    MkModelInput,
    MkModelOutput,
    ModelFile,
    ModelInput,
    ModelOutput,
    NeverRefuses,
    OpenBuffer,
    OpenFile,
    World,
    accepted,
    after,
    asked,
    buffer_chances,
    is_open,
    names_of,
    open_buffers,
    open_files,
    other_visited,
    read_chances,
    release_chances,
    run_host,
    says,
    standard_error,
    standard_input,
    standard_output)

import Capability.System.IO (Again, Done, Turn)

import Capability.System.Operand
  (Fed,
    FedToEnd,
    FedToFailure,
    FedUntil,
    NamedFile,
    NoFile,
    OperandAnswer,
    OperandKind,
    OperandRead,
    OperandUnclosed,
    OperandUnopened,
    StandardInput,
    feedOperand,
    operand_kind)

import Capability.System.OperandModel (most_turns)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or)

import Core.Logic.Conjunction (And)

import Data.Binary.BytesJoin (bytes_join)

import Data.Binary.EveryOctet (all_octets, is_octet)

import Data.Collections.Derived (concat_map, list_append, map, reverse)

import Data.Collections.List (length as list_length)

import Data.Numeric.Nat.Order (lt_nat)

import Data.Text.Lines (is_newline, split_lines)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.Visible
  (MkVisibleMode,
    MkVisibleStep,
    VisibleMode,
    VisibleState,
    is_visible,
    visible_finish,
    visible_list,
    visible_off,
    visible_start,
    visible_step)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦ cat cap (read_command_line argv)
      }
  }

proc cat
      (cap : Cap ReadOnly) (read : Result Ending Asked)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match read {
    Err ending ↦
      match ending {
        Refusal problem ↦ complain problem (ExitCode.Failure 1);
        RefusalWith code problem ↦ complain problem code;
        OwnText text ↦ print_text text
      };
    Ok asked ↦
      match asked {
        MkAsked options operands ↦
          cat_each cap options beginning ExitCode.Success (or_standard_input operands)
      }
  }

-- The operands stand last one first.
fn or_standard_input (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes standard_input_name (Nil Bytes);
    Cons _ _ ↦ reverse Bytes operands
  }

const standard_input_name : Bytes = b"-"
```

## Options

Options may come before, between or after the operands, until `--`. Every
argument after `--` is an operand. A lone `-` and an empty argument are
operands. Letters may share a cluster, as in `-ns`.

A long option may be shortened to any start that fits one name only, so
`--show-e` is `--show-ends`. A full name always means itself: `--number` is not
ambiguous, although `--number-nonblank` starts with it. No option takes a value.

The arguments are read left to right. The first `--help`, `--version` or
refused option ends the reading, before any operand is opened. A refusal
prints GNU's message and its `Try` line, and exits 1.

```ken
-- Which lines get a number.
data Numbering = Unnumbered | EveryLine | NonblankLines

-- The numbering, whether to squeeze blank lines, and the notation.
data Options = MkOptions Numbering Bool VisibleMode

const plain : Options = MkOptions Unnumbered False (MkVisibleMode False False False)

-- What one option does. Show adds -v, -T and -E, in that order.
data Switch = Number | NumberNonblank | Squeeze | Show Bool Bool Bool

fn switched (switch : Switch) (options : Options) : Options =
  match options {
    MkOptions numbering squeeze mode ↦
      match switch {
        Number ↦ MkOptions (at_least_every numbering) squeeze mode;
        NumberNonblank ↦ MkOptions NonblankLines squeeze mode;
        Squeeze ↦ MkOptions numbering True mode;
        Show v tab ends ↦
          match mode {
            MkVisibleMode v0 tab0 ends0 ↦
              MkOptions
                numbering
                squeeze
                (MkVisibleMode (bool_or v v0) (bool_or tab tab0) (bool_or ends ends0))
          }
      }
  }

-- -n does not undo -b, whichever comes first.
fn at_least_every (numbering : Numbering) : Numbering =
  match numbering {
    Unnumbered ↦ EveryLine;
    EveryLine ↦ EveryLine;
    NonblankLines ↦ NonblankLines
  }

-- The tool's own name for each option.
data Meaning = Switches Switch | PrintsHelp | PrintsVersion
```

`options` describes every option once. `Capability.Process.Options` reads the
arguments with it and makes the text of `--help` from it. A new option is a new
entry here. The entries stand in the order in which GNU lists the names if a
shortened one fits several.

```ken
const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (switch_as
      'b'
      Proved
      b"--number-nonblank"
      b"number lines that are not blank; overrides -n"
      NumberNonblank)
  (Cons (Described Meaning) (switch_as 'n' Proved b"--number" b"number every line" Number)
  (Cons
    (Described Meaning)
    (switch_as 's' Proved b"--squeeze-blank" b"write a run of blank lines as one" Squeeze)
  (Cons
    (Described Meaning)
    (switch_as
      'v'
      Proved
      b"--show-nonprinting"
      b"show non-printing bytes, except TAB and LF"
      (Show True False False))
  (Cons
    (Described Meaning)
    (switch_as 'E' Proved b"--show-ends" b"show $ before each LF" (Show False False True))
  (Cons
    (Described Meaning)
    (switch_as 'T' Proved b"--show-tabs" b"show TAB as ^I" (Show False True False))
  (Cons
    (Described Meaning)
    (switch_as 'A' Proved b"--show-all" b"the same as -vET" (Show True True True))
  (Cons (Described Meaning) (short_switch 'e' Proved b"the same as -vE" (Show True False True))
  (Cons (Described Meaning) (short_switch 't' Proved b"the same as -vT" (Show True True False))
  (Cons (Described Meaning) (short_switch 'u' Proved b"ignored" (Show False False False))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))))))))))

fn switch_as
      (short : Char)
      (fits : Equal Bool (fits_as_letter short) True)
      (long : Bytes)
      (text : Bytes)
      (switch : Switch)
    : Described Meaning =
  letter_and_name Meaning short fits long Valueless text (Switches switch)

fn short_switch
      (short : Char)
      (fits : Equal Bool (fits_as_letter short) True)
      (text : Bytes)
      (switch : Switch)
    : Described Meaning =
  only_letter Meaning short fits Valueless text (Switches switch)

-- The check of the table above: no letter stands in it twice.
theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved
```

`read_command_line` gives what the arguments ask for, or the text that ends the
run. It does no input or output.

```ken
-- The options, and the operands so far, the last one first.
data Asked = MkAsked Options (List Bytes)

fn read_command_line (argv : List Bytes) : Result Ending Asked =
  read_described
    Meaning
    Asked
    b"cat"
    options
    False
    after_argument
    (MkAsked plain (Nil Bytes))
    argv

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked settings operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Asked (MkAsked settings (Cons Bytes operand operands));
        ChosenOption meaning _ ↦
          match meaning {
            Switches switch ↦ Ok Ending Asked (MkAsked (switched switch settings) operands);
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"cat (Ken examples)\n")
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: cat [OPTION]... [FILE]...\n"
    (Cons Bytes b"Write each FILE, or standard input for - or no FILE, to standard output.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))
```

## Numbering and squeezing

A blank line is an LF at the start of a line. A line that holds only a CR
is not blank. With `-n` each line starts with its number, right-aligned in
six columns, and a TAB; a wider number is written whole. With `-b` a blank
line gets no number and does not advance the count. With `-s` a blank line
is dropped if the line before it was blank, and a dropped line takes no
number.

The number and its TAB are written as they are: `-T` changes only TABs from
the input. Each remaining octet goes through
`Data.Text.Visible.visible_step`. Under `-E` without `-v` that step holds a
CR back until the next octet shows whether it belongs to a CRLF. A held CR
is always inside a line, so a number, written only at a line start, never
overtakes one.

`Cursor` is all that one octet passes to the next. Chunks, files and
standard input are only different places to cut the stream, so the same
`Cursor` crosses every cut.

```ken
-- LineStart says whether the line before was blank.
data Place = LineStart Bool | MidLine

-- The next line's number, the place in the line, and the held CR.
data Cursor = MkCursor Int Place VisibleState

const beginning : Cursor = MkCursor (1 : Int) (LineStart False) visible_start

data Step = MkStep (List UInt8) Cursor

fn render (options : Options) (cursor : Cursor) (octets : List UInt8) : Step =
  match octets {
    Nil ↦ MkStep (Nil UInt8) cursor;
    Cons x rest ↦
      match render_octet options cursor x {
        MkStep first next ↦
          match render options next rest {
            MkStep more last ↦ MkStep (list_append UInt8 first more) last
          }
      }
  }

fn render_octet (options : Options) (cursor : Cursor) (x : UInt8) : Step =
  match options {
    MkOptions numbering squeeze mode ↦
      match cursor {
        MkCursor number place held ↦
          match place {
            MidLine ↦ shown mode number (after_octet x) held x;
            LineStart after_blank ↦
              match is_newline x {
                False ↦ numbered (counts_text numbering) mode number held x;
                True ↦
                  match bool_and squeeze after_blank {
                    True ↦ MkStep (Nil UInt8) cursor;
                    False ↦ blank_line (counts_blank numbering) mode number held x
                  }
              }
          }
      }
  }

fn after_octet (x : UInt8) : Place =
  match is_newline x {
    True ↦ LineStart False;
    False ↦ MidLine
  }

fn counts_text (numbering : Numbering) : Bool =
  match numbering {
    Unnumbered ↦ False;
    EveryLine ↦ True;
    NonblankLines ↦ True
  }

fn counts_blank (numbering : Numbering) : Bool =
  match numbering {
    Unnumbered ↦ False;
    EveryLine ↦ True;
    NonblankLines ↦ False
  }

-- The first octet of a line that is not blank.
fn numbered
      (counted : Bool) (mode : VisibleMode) (number : Int) (held : VisibleState) (x : UInt8)
    : Step =
  match counted {
    False ↦ shown mode number MidLine held x;
    True ↦ labelled number (shown mode (add_int number (1 : Int)) MidLine held x)
  }

-- A blank line that is written.
fn blank_line
      (counted : Bool) (mode : VisibleMode) (number : Int) (held : VisibleState) (x : UInt8)
    : Step =
  match counted {
    False ↦ shown mode number (LineStart True) held x;
    True ↦ labelled number (shown mode (add_int number (1 : Int)) (LineStart True) held x)
  }

fn shown
      (mode : VisibleMode) (number : Int) (place : Place) (held : VisibleState) (x : UInt8)
    : Step =
  match visible_step mode held (Cons UInt8 x (Nil UInt8)) {
    MkVisibleStep emitted next ↦ MkStep emitted (MkCursor number place next)
  }

fn labelled (number : Int) (step : Step) : Step =
  match step {
    MkStep emitted next ↦ MkStep (list_append UInt8 (label number) emitted) next
  }

fn label (number : Int) : List UInt8 =
  let digits : List UInt8 =
    decimal_octets number
  in
    list_append
      UInt8
      (spaces_before six_spaces digits)
      (list_append UInt8 digits (Cons UInt8 tab (Nil UInt8)))

-- One space less for each digit.
fn spaces_before (spaces : List UInt8) (digits : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ spaces;
    Cons _ more ↦
      match spaces {
        Nil ↦ Nil UInt8;
        Cons _ fewer ↦ spaces_before fewer more
      }
  }

const six_spaces : List UInt8 =
  Cons UInt8 32
  (Cons UInt8 32
  (Cons UInt8 32
  (Cons UInt8 32
  (Cons UInt8 32
  (Cons UInt8 32
  (Nil UInt8))))))

const tab : UInt8 = 9
```

Only `-n`, `-b` and `-s` need the lines. Without them a whole chunk goes
through one `visible_step`; the package's law `visible_chunked` says that
gives what one step per octet gives. With no option at all the chunk is
written as it was read. Both are for speed: see [Time](#time).

```ken
data Rendered = MkRendered Bytes Cursor

fn chunk_rendered (options : Options) (cursor : Cursor) (chunk : Bytes) : Rendered =
  match options {
    MkOptions numbering squeeze mode ↦
      match bool_or squeeze (counts_text numbering) {
        True ↦
          match render options cursor (bytes_to_list chunk) {
            MkStep emitted next ↦ MkRendered (list_to_bytes emitted) next
          };
        False ↦
          match changes_octets mode {
            False ↦ MkRendered chunk cursor;
            True ↦ without_lines mode cursor (bytes_to_list chunk)
          }
      }
  }

fn changes_octets (mode : VisibleMode) : Bool =
  match mode {
    MkVisibleMode v tab ends ↦ bool_or v (bool_or tab ends)
  }

-- The number and the place are not used without a line option, so they stay.
fn without_lines (mode : VisibleMode) (cursor : Cursor) (octets : List UInt8) : Rendered =
  match cursor {
    MkCursor number place held ↦
      match visible_step mode held octets {
        MkVisibleStep emitted next ↦
          MkRendered (list_to_bytes emitted) (MkCursor number place next)
      }
  }
```

## The operands in turn

An operand that fails is named on stderr. The later operands are still
written, from where it stopped, and the exit is 1. A failed write to
standard output stops the run at once. After the last operand a CR still
held is written as it is.

```ken
-- `code` is Success until an operand fails.
proc cat_each
      (cap : Cap ReadOnly)
      (options : Options)
      (cursor : Cursor)
      (code : ExitCode)
      (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦ cat_end cursor code;
    Cons name rest ↦
      host_bind
        ReadOnly
        (OperandAnswer (Fed Cursor IOError))
        ExitCode
        (feedOperand ReadOnly Cursor IOError cap name (write_piece options) cursor)
        (λanswer. cat_after cap options name code rest (outcome cursor answer))
  }

proc cat_after
      (cap : Cap ReadOnly)
      (options : Options)
      (name : Bytes)
      (code : ExitCode)
      (rest : List Bytes)
      (ended : Outcome)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match ended {
    WriteFailed cause ↦ write_failed cause;
    Copied next problem ↦
      match problem {
        None ↦ cat_each cap options next code rest;
        Some why ↦
          host_bind
            ReadOnly
            (Result IOError Unit)
            ExitCode
            (report (about name why))
            (λ_. cat_each cap options next (ExitCode.Failure 1) rest)
      }
  }

proc cat_end (cursor : Cursor) (code : ExitCode) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (put (list_to_bytes (held_back cursor)))
    (end_after code)

proc end_after
      (code : ExitCode) (written : Result IOError Unit)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match written {
    Err cause ↦ write_failed cause;
    Ok _ ↦ host_pure ReadOnly ExitCode code
  }

fn held_back (cursor : Cursor) : List UInt8 =
  match cursor {
    MkCursor _ _ held ↦ visible_finish held
  }
```

## Reading

`feedOperand` of `Capability.System.Operand` opens an operand, or takes standard
input for `-`, reads it in order, in pieces of at most 4096 octets, and closes it.
`write_piece` is all that `cat` does with a piece: it renders and writes it before
the next one is read. So FILE may also be a pipe or a terminal: `cat p`,
`cat <(cmd)` and `cat /dev/stdin` wait for their writer, as GNU's do.

A read that fails part way returns the cursor after the last piece, so the next
operand's first line gets the right number. A second `-` finds standard input at
its end and adds nothing. A failed close is reported only if no read failed
before it.

```ken
proc write_piece
      (options : Options) (cursor : Cursor) (piece : Bytes)
    : HostIO ReadOnly (Turn Cursor IOError)
    visits [Console] =
  write_rendered (chunk_rendered options cursor piece)

proc write_rendered
      (rendered : Rendered)
    : HostIO ReadOnly (Turn Cursor IOError)
    visits [Console] =
  match rendered {
    MkRendered output next ↦
      host_bind
        ReadOnly
        (Result IOError Unit)
        (Turn Cursor IOError)
        (put output)
        (λwritten. host_pure ReadOnly (Turn Cursor IOError) (written_turn next written))
  }

-- The next piece starts at the cursor that this one left.
fn written_turn (next : Cursor) (written : Result IOError Unit) : Turn Cursor IOError =
  match written {
    Err cause ↦ Done Cursor IOError cause;
    Ok _ ↦ Again Cursor IOError next
  }

-- How one operand ended: with the cursor after its last octet written and the failure to
-- report, if any, or because standard output failed.
data Outcome = Copied Cursor (Option ResourceError) | WriteFailed IOError

fn outcome (cursor : Cursor) (answer : OperandAnswer (Fed Cursor IOError)) : Outcome =
  match answer {
    OperandUnopened why ↦ Copied cursor (Some ResourceError why);
    OperandRead fed ↦ fed_outcome fed (None ResourceError);
    OperandUnclosed fed why ↦ fed_outcome fed (Some ResourceError why)
  }

fn fed_outcome (fed : Fed Cursor IOError) (closing : Option ResourceError) : Outcome =
  match fed {
    FedToEnd next ↦ Copied next closing;
    FedToFailure next why ↦ Copied next (Some ResourceError why);
    FedUntil cause ↦ WriteFailed cause
  }
```

## Output and messages

A failed operand prints `cat: NAME: REASON`. REASON is
`Capability.System.ErrorText.io_error_text`, the C library's text for the
host's error. NAME is quoted by `Data.Text.ShellEscape`, as GNU quotes it:
bare when it needs no quotes, so `nope` stays `nope` and `a b` becomes
`'a b'`. Standard input is named `-`.

A failed write prints `cat: write error: REASON`. If the reader of a pipe
has gone, nothing is printed.

```ken
proc print_text (text : Bytes) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly (Result IOError Unit) ExitCode (put text) (end_after ExitCode.Success)

proc put (output : Bytes) : HostIO ReadOnly (Result IOError Unit) visits [Console] =
  host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout output)

proc write_failed (cause : IOError) : HostIO ReadOnly ExitCode visits [Console] =
  fail_unless_silent (is_broken_pipe cause) (write_problem cause)

fn write_problem (cause : IOError) : Bytes =
  bytes_concat (t "write error: ") (io_error_text cause)

proc fail_unless_silent
      (silent : Bool) (message : Bytes)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match silent {
    True ↦ host_pure ReadOnly ExitCode (ExitCode.Failure 1);
    False ↦ complain message (ExitCode.Failure 1)
  }

fn about (name : Bytes) (why : ResourceError) : Bytes =
  bytes_concat (shell_escape_bytes name) (bytes_concat (t ": ") (resource_error_text why))

-- Writes `cat: ` and one line to stderr.
proc report (message : Bytes) : HostIO ReadOnly (Result IOError Unit) visits [Console] =
  host_console
    ReadOnly
    (Result IOError Unit)
    (write ConsoleStream.Stderr (message_line message))

fn message_line (message : Bytes) : Bytes =
  bytes_concat (t "cat: ") (bytes_concat message (t "\n"))

-- Writes one line to stderr and exits with `code`, whether or not the line
-- could be written.
proc complain (message : Bytes) (code : ExitCode) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure ReadOnly ExitCode code)

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** every operand was written, or `--help` or `--version` was printed.
- **1:** an operand could not be opened, read or closed; an option was
  refused; or a write to standard output failed.

These are GNU's codes. A failed write stops the run. A failed operand does
not.

## Divergences from GNU cat

Measured against GNU `cat` 9.7 with `LC_ALL=C`, except where a bullet says
otherwise.

- **`--help` and `--version`** print this tool's own text.
- **Reading a file that is being written.** `cat f >> f` does not end: each
  chunk written is there to be read. GNU prints
  `cat: f: input file is output file` and exits 1. Ken's Console says nothing
  about which file standard output is, so the tool cannot compare them.
- **A pipe whose reader has gone.** GNU is ended by `SIGPIPE`, which a shell
  shows as 141. `ken` ignores that signal, so the tool exits 1. Neither
  prints anything.
- **Closed standard streams.** With standard input or output closed, GNU
  prints `Bad file descriptor` and exits 1. This tool exits 0; it sees an
  empty input, or a write that succeeds.
- **`POSIXLY_CORRECT`** is ignored. With it set, GNU takes every argument
  after the first operand as an operand, so `cat f -n` looks for a file `-n`.
- **Sizes out of reach.** An input that has not ended after about 2^55 reads prints
  `File too large`. This cannot be tested.

## Time

Processor time of `ken run` with an optimized `ken` and 64 KiB of input. 1.6 s of
each run is checking the program.

| Run | Input | Time |
|---|---|---|
| `cat` | 4,605 lines of text | 1.7 s |
| `cat -E` | 4,605 lines of text | 4.1 s |
| `cat -n` | 4,605 lines of text | 6.5 s |
| `cat -bsA` | 4,605 lines of text | 7.3 s |
| `cat -A` | every octet 256 times | 5.5 s |

Every output equalled GNU's, and no run took more than 101 MB. A piece is written
before the next is read, so no operand is held whole. The time per octet is the
interpreter's cost for a list cell and a few calls. It belongs to the runtime,
not to this tool.

**Memory of a native build.** A line option makes the output of a whole piece
before it is written. With 65,536 nodes in the build's profile, `-n` has room for
about 720 lines in one piece of 4,096 octets. A file of shorter lines ends the
program by SIGABRT, and it names the limit on standard error. With 4,194,304
nodes a piece full of two-letter lines has room.

## The theorems

What the theorems speak of comes first. `printed` is what the loop of
[Reading](#reading) writes for an input that comes in these pieces, if no read,
write or close fails: piece by piece through `chunk_rendered`, and a CR that is
still held at the end.

```ken
fn printed (options : Options) (pieces : List Bytes) : Octets =
  printed_from options beginning pieces

fn printed_from (options : Options) (cursor : Cursor) (pieces : List Bytes) : Octets =
  match pieces {
    Nil ↦ held_back cursor;
    Cons piece rest ↦
      match chunk_rendered options cursor piece {
        MkRendered output next ↦
          list_append UInt8 (bytes_to_list output) (printed_from options next rest)
      }
  }

fn input_of (pieces : List Bytes) : Octets =
  concat_map Bytes UInt8 (λpiece. bytes_to_list piece) pieces

const Octets : Type = List UInt8
```

`line_by_line` is the plain description. It takes the lines of the whole input,
drops those that `-s` drops, and writes the rest, each after its number if it
gets one. It is too slow for a program, since it needs the whole input at once.
`split_lines` of `Data.Text.Lines` gives the lines, each with its LF, and a last
one that may have none. `visible_list` of `Data.Text.Visible` shows a line.

`gets_number` is written from the meaning of the options, and not with
`counts_text` and `counts_blank` of the program. Otherwise a fault there would
change both sides of the theorem.

```ken
fn line_by_line (options : Options) (lines : List Octets) : Octets =
  match options {
    MkOptions numbering squeeze mode ↦
      numbered_lines numbering mode (1 : Int) (kept_lines squeeze False lines)
  }

-- `after_blank`: whether the line before was blank.
fn kept_lines (squeeze : Bool) (after_blank : Bool) (lines : List Octets) : List Octets =
  match lines {
    Nil ↦ Nil Octets;
    Cons line rest ↦
      match bool_and squeeze (bool_and after_blank (is_blank line)) {
        True ↦ kept_lines squeeze True rest;
        False ↦ Cons Octets line (kept_lines squeeze (is_blank line) rest)
      }
  }

fn is_blank (line : Octets) : Bool =
  match line {
    Nil ↦ False;
    Cons first _ ↦ is_newline first
  }

fn numbered_lines
      (numbering : Numbering) (mode : VisibleMode) (number : Int) (lines : List Octets)
    : Octets =
  match lines {
    Nil ↦ Nil UInt8;
    Cons line rest ↦
      match gets_number numbering (is_blank line) {
        False ↦
          list_append
            UInt8
            (visible_list mode line)
            (numbered_lines numbering mode number rest);
        True ↦
          list_append
            UInt8
            (label number)
            (list_append
              UInt8
              (visible_list mode line)
              (numbered_lines numbering mode (add_int number (1 : Int)) rest))
      }
  }

fn gets_number (numbering : Numbering) (blank : Bool) : Bool =
  match numbering {
    Unnumbered ↦ False;
    EveryLine ↦ True;
    NonblankLines ↦ bool_not blank
  }
```

**The program prints what the plain description says,** for all options, every
input and every way in which it is cut into pieces.

```ken
const PrintsLineByLine : Prop =
  (options : Options)
    → (pieces : List Bytes)
    → Equal Octets
    (printed options pieces)
    (line_by_line options (split_lines (input_of pieces)))
```

**Without options the output is the input.**

```ken
const CopiesTheInput : Prop =
  (pieces : List Bytes) → Equal Octets (printed plain pieces) (input_of pieces)
```

**The cuts do not show.** Two readings of the same input print the same.

```ken
const CutsDoNotShow : Prop =
  (options : Options)
    → (some : List Bytes)
    → (others : List Bytes)
    → Equal Octets
    (input_of some)
    (input_of others)
    → Equal Octets
    (printed options some)
    (printed options others)
```

**With `-n` the numbers go up by one from 1.** `with_numbers` writes them before
the lines one after another.

```ken
const NumbersGoUpByOne : Prop =
  (mode : VisibleMode)
    → (pieces : List Bytes)
    → Equal Octets
    (printed (MkOptions EveryLine False mode) pieces)
    (with_numbers
      first_number
      (map Octets Octets (visible_list mode) (split_lines (input_of pieces))))

const first_number : Int = 1

fn with_numbers (number : Int) (lines : List Octets) : Octets =
  match lines {
    Nil ↦ Nil UInt8;
    Cons line rest ↦
      list_append
        UInt8
        (label number)
        (list_append UInt8 line (with_numbers (add_int number (1 : Int)) rest))
  }
```

**`-s` leaves no two blank lines together.** The first theorem speaks of the
lines that are kept, so with `prints_line_by_line` it covers all options. The
second speaks of the output itself, for `-s` alone.

```ken
const SqueezedLinesHaveNoBlankPair : Prop =
  (lines : List Octets) → IsTrue (no_blank_pair False (kept_lines True False lines))

const SqueezedOutputHasNoBlankPair : Prop =
  (pieces : List Bytes) → IsTrue (no_blank_pair False (split_lines (printed squeezes pieces)))

const squeezes : Options = MkOptions Unnumbered True visible_off

-- `after_blank`: whether the line before was blank.
fn no_blank_pair (after_blank : Bool) (lines : List Octets) : Bool =
  match lines {
    Nil ↦ True;
    Cons line rest ↦
      match bool_and after_blank (is_blank line) {
        True ↦ False;
        False ↦ no_blank_pair (is_blank line) rest
      }
  }
```

**With `-v` only octets that can be seen are printed,** from the space to the
tilde, and LF and TAB. A TAB is among them in any case, because one stands
behind each number. The kernel does not know by itself that an unknown octet has
a number from 0 to 255. So the theorem asks for it. Every octet that a file can
hold has such a number.

```ken
const PrintsOnlyVisibleOctets : Prop =
  (numbering : Numbering)
    → (squeeze : Bool)
    → (tab_shown : Bool)
    → (ends : Bool)
    → (pieces : List Bytes)
    → IsTrue
    (all_octets is_octet (input_of pieces))
    → IsTrue
    (all_octets
      (is_visible False)
      (printed (MkOptions numbering squeeze (MkVisibleMode True tab_shown ends)) pieces))
```

### The whole program

The claims above speak of `printed`. These two speak of `main`, as it runs
against the model of files and streams in `Capability.System.HostModel`.

`all_given` says what the operands give: the octets of each one, and why it
failed, if it did. An operand that cannot be opened gives no octets. One that
ends with an error gives those before the error.

```ken
-- What one operand gives: its name, its octets, and the failure behind them, if any.
data Given = MkGiven Bytes Octets (Option ResourceError)

-- What all operands give, one after another. `stands` is what stands under a name, and `input`
-- is what is left of standard input, with the error behind it, if any.
fn all_given
      (stands : Bytes → ResourceOpenMode → Result FileError ModelFile)
      (input : Octets)
      (end : Option IOError)
      (names : List Bytes)
    : List Given =
  match names {
    Nil ↦ Nil Given;
    Cons name rest ↦
      Cons
        Given
        (one_given stands input end name (operand_kind name))
        (all_given stands (input_after input (operand_kind name)) end rest)
  }

fn one_given
      (stands : Bytes → ResourceOpenMode → Result FileError ModelFile)
      (input : Octets)
      (end : Option IOError)
      (name : Bytes)
      (kind : OperandKind)
    : Given =
  match kind {
    StandardInput ↦ MkGiven name input (host_failure end);
    NoFile ↦ gives_nothing name IOError.NotFound;
    NamedFile ↦ file_gives name (stands name ResourceOpenMode.ResourceRead)
  }

-- A second `-` finds standard input at its end.
fn input_after (input : Octets) (kind : OperandKind) : Octets =
  match kind {
    StandardInput ↦ Nil UInt8;
    NoFile ↦ input;
    NamedFile ↦ input
  }

fn gives_nothing (name : Bytes) (cause : IOError) : Given =
  MkGiven name (Nil UInt8) (Some ResourceError (ResourceError.ResourceHostIO cause))

-- A file may end with an error, as a folder does, or a file with a bad sector.
fn file_gives (name : Bytes) (found : Result FileError ModelFile) : Given =
  match found {
    Err error ↦
      match error {
        MkFileError _ _ cause ↦ gives_nothing name cause
      };
    Ok file ↦
      match file {
        MkModelFile octets end _ ↦ MkGiven name octets end
      }
  }

fn host_failure (end : Option IOError) : Option ResourceError =
  match end {
    None ↦ None ResourceError;
    Some cause ↦ Some ResourceError (ResourceError.ResourceHostIO cause)
  }

-- What the names give in this world.
fn given_in (world : World) (cap : Nat) (names : List Bytes) : List Given =
  given_from (names_of world cap) (standard_input world) names

fn given_from
      (stands : Bytes → ResourceOpenMode → Result FileError ModelFile)
      (input : ModelInput)
      (names : List Bytes)
    : List Given =
  match input {
    MkModelInput octets end _ ↦ all_given stands octets end names
  }
```

`all_printed` is the plain description of a whole run: everything that the
operands gave, rendered by `printed`, and a message for each one that failed.
The exit code is 0 exactly if none did. How a message reads is not described
here: `about` and `message_line` are the program's own, and the recorded rows
compare them with GNU.

```ken
fn pieces_given (all : List Given) : List Bytes =
  match all {
    Nil ↦ Nil Bytes;
    Cons given rest ↦
      match given {
        MkGiven _ octets _ ↦ Cons Bytes (list_to_bytes octets) (pieces_given rest)
      }
  }

-- One line for each operand that failed.
fn messages (all : List Given) : Octets =
  match all {
    Nil ↦ Nil UInt8;
    Cons given rest ↦
      match given {
        MkGiven name _ failure ↦
          match failure {
            None ↦ messages rest;
            Some why ↦
              list_append UInt8 (bytes_to_list (message_line (about name why))) (messages rest)
          }
      }
  }

fn nothing_failed (all : List Given) : Bool =
  match all {
    Nil ↦ True;
    Cons given rest ↦
      match given {
        MkGiven _ _ failure ↦
          match failure {
            None ↦ nothing_failed rest;
            Some _ ↦ False
          }
      }
  }

-- No operand is longer than the loop can read, about 2^55 octets.
fn all_short (all : List Given) : Bool =
  match all {
    Nil ↦ True;
    Cons given rest ↦
      match given {
        MkGiven _ octets _ ↦
          bool_and (lt_nat (list_length UInt8 octets) most_turns) (all_short rest)
      }
  }

-- The names that the arguments ask for. `read_command_line` gives them last one first, and no
-- name means standard input.
fn names_asked (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes standard_input_name (Nil Bytes);
    Cons _ _ ↦ reverse Bytes operands
  }

-- What can be seen at the end: the exit code, standard output, standard error, the files and
-- buffers that are still open, and whether anything was asked that the model does not describe.
data Seen = MkSeen ExitCode Octets Octets (List OpenFile) (List OpenBuffer) Bool

fn seen (ended : Prod ExitCode World) : Seen =
  match ended {
    MkProd code last ↦
      MkSeen
        code
        (accepted (standard_output last))
        (accepted (standard_error last))
        (open_files last)
        (open_buffers last)
        (other_visited last)
  }

-- All that the operands gave, printed behind what stood there, a message for each that failed,
-- and no handle left.
fn all_printed (world : World) (options : Options) (all : List Given) : Seen =
  MkSeen
    (code_for (nothing_failed all))
    (list_append UInt8 (accepted (standard_output world)) (printed options (pieces_given all)))
    (list_append UInt8 (accepted (standard_error world)) (messages all))
    (open_files world)
    (open_buffers world)
    (other_visited world)

fn code_for (well : Bool) : ExitCode =
  match well {
    True ↦ ExitCode.Success;
    False ↦ ExitCode.Failure 1
  }
```

**If the host refuses nothing, a run ends as described.** The files may be
missing or end with an error. How many octets each read and each write takes is
left open. `all_short` asks that no operand is longer than the loop can read.

```ken
-- The host refuses no read, write, buffer or release, and both outputs are open. How many
-- octets each read and each write takes is left open.
fn NothingRefused (world : World) : Prop =
  And (NeverRefuses ResourceError (read_chances world))
  (And (AllGranted (buffer_chances world))
  (And (AllGranted (release_chances world))
  (And (ReadsOn (standard_input world))
  (And (WritesOn (standard_output world))
  (WritesOn (standard_error world))))))

fn ReadsOn (input : ModelInput) : Prop =
  match input {
    MkModelInput _ _ chances ↦ NeverRefuses IOError chances
  }

fn WritesOn (output : ModelOutput) : Prop =
  match output {
    MkModelOutput open _ chances ↦
      match open {
        False ↦ Bottom;
        True ↦ NeverRefuses IOError chances
      }
  }
```

```ken
const PrintsEveryOperand : Prop =
  (number : (k : ResourceKind) → Resource k → Nat)
    → (cap_number : Cap ReadOnly → Nat)
    → (host : HostAnswers ReadOnly World)
    → (agrees : HostAgrees ReadOnly World number cap_number host says)
    → (cap : Cap ReadOnly)
    → (arguments : List Bytes)
    → (environment : List (Prod Bytes Bytes))
    → (directory : Bytes)
    → (world : World)
    → (options : Options)
    → (operands : List Bytes)
    → Equal
    (Result Ending Asked)
    (read_command_line arguments)
    (Ok Ending Asked (MkAsked options operands))
    → IsTrue
    (all_short (given_in world (cap_number cap) (names_asked operands)))
    → NothingRefused world → Equal Seen
    (seen
      (run_host
        ReadOnly
        World
        ExitCode
        number
        cap_number
        host
        after
        world
        (main
          (MkProcessInput arguments environment directory)
          (ProgramCaps.MkProgramCaps ReadOnly cap))))
    (all_printed world options (given_in world (cap_number cap) (names_asked operands)))
```

**An exit code of 0 means that all was printed,** whatever the host refuses.
Standard output has to be open, since a closed one takes every write and drops
it.

```ken
fn SuccessMeans
      (world : World) (options : Options) (all : List Given) (ended : Prod ExitCode World)
    : Prop =
  match ended {
    MkProd code last ↦
      match code {
        ExitCode.Failure _ ↦ Top;
        ExitCode.Success ↦
          And (IsTrue (nothing_failed all))
          (And
            (Equal
              Octets
              (accepted (standard_output last))
              (list_append
                UInt8
                (accepted (standard_output world))
                (printed options (pieces_given all))))
          (Equal ModelOutput (standard_error last) (standard_error world)))
      }
  }

const SuccessMeansAllWasPrinted : Prop =
  (number : (k : ResourceKind) → Resource k → Nat)
    → (cap_number : Cap ReadOnly → Nat)
    → (host : HostAnswers ReadOnly World)
    → (agrees : HostAgrees ReadOnly World number cap_number host says)
    → (cap : Cap ReadOnly)
    → (arguments : List Bytes)
    → (environment : List (Prod Bytes Bytes))
    → (directory : Bytes)
    → (world : World)
    → (options : Options)
    → (operands : List Bytes)
    → Equal
    (Result Ending Asked)
    (read_command_line arguments)
    (Ok Ending Asked (MkAsked options operands))
    → Equal Bool
    (is_open (standard_output world))
    True → SuccessMeans world options
    (given_in world (cap_number cap) (names_asked operands))
    (run_host
      ReadOnly
      World
      ExitCode
      number
      cap_number
      host
      after
      world
      (main
        (MkProcessInput arguments environment directory)
        (ProgramCaps.MkProgramCaps ReadOnly cap)))
```

## Authoring findings

- **The theorems cost the program nothing.** They stand in a file of their own,
  so a run does not check them. The program got a few named steps, since a
  theorem cannot speak of a function without a name.
- **Two theorems, one proof.** What holds if nothing is refused and what an exit
  code of 0 means are proved together, with one switch for what may be assumed.
- **Two literals are never equal for the kernel.** Each `b"-"` or text in the
  source gets a constant of its own, also if it reads the same. So a theorem and
  the program have to take such a text from one definition, as they do with
  `standard_input_name`, `write_problem` and `message_line`.
- **The model's laws carry most of it.** That the pieces join to the whole input
  and that both handles are released is proved once, in
  `Capability.System.OperandModel`.
- **A test that is as good as its definition.** The first version of
  `gets_number` used two functions of the program. The theorem held, and would
  have held with a wrong number under `-b` too.
- **`J` keeps a proof short.** It finds the two sides of an equation by itself,
  where `trans` and `cong` want them written out. The first version of the proofs
  had 2,500 lines, this one has under 2,000.
- **The catalog reads the operands.** The first version of this tool opened,
  read and closed its files itself, with one buffer for the whole run.
  `feedOperand` took some 180 lines out of it, and the native program got 4
  percent smaller at the same speed. A buffer for each operand does not show in
  the time of 2,000 small files.
- **No test before an empty write.** The tool once skipped it, by asking for the
  length of the output. Writing nothing succeeds also on a full device and to a
  pipe whose reader has gone, so the question was superfluous.
- **Each option had stood in three places:** in a table of letters, in a table
  of names and in the help. The first version of this tool had a reader of its
  own for the two tables. Now one list serves all three, and the reader is that
  of `Capability.Process.Options`.
- **One octet at a time is slow, and the law that allows more is there.**
  Sending every octet through its own `visible_step` doubled the time of
  `-A`. `visible_chunked` is the reason the whole chunk may be sent at once.
- **The tool builds natively.** `ken native-build` took 87 s of processor time
  with a debug build of `ken`. The program equals `ken run` in exit status and
  output for five command lines: `-ns` with a FILE, a FILE and then standard
  input, a missing FILE before another one, 300,000 octets of every value, and
  `-A` on 5,000 of them. A row of this tool's test repeats that; the other rows
  run under `ken run` only. The 300,000 octets take the program 0.05 s and `ken
  run` 18 s.
