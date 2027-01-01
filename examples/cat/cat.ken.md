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
7. [Opening a file](#opening-a-file)
8. [Output and messages](#output-and-messages)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU cat](#divergences-from-gnu-cat)
11. [Time](#time)
12. [The theorems](#the-theorems)
13. [The proofs](#the-proofs)
14. [Authoring findings](#authoring-findings)

## What is proved

The kernel checks these theorems each time the page is checked. They hold for
every input, and there is no `Axiom` in them. They rest on what the prelude
states about its primitives, such as that octets survive the way through
`Bytes`. They speak of `printed`, which is all that is written if no read, write
or close fails.

- **`prints_line_by_line`**: for all options the program prints what a plain
  description says: take the lines, drop blank ones after a blank one if `-s` is
  given, and write each line, after its number if it gets one.
- **`copies_the_input`**: without options the output is the input.
- **`cuts_do_not_show`**: the output does not depend on where the input is cut
  into pieces, by the reads or by the operands.
- **`numbers_go_up_by_one`**: with `-n` the lines get 1, 2, 3 and so on.
- **`squeezed_lines_have_no_blank_pair`**,
  **`squeezed_output_has_no_blank_pair`**: `-s` leaves no two blank lines
  together.
- **`prints_only_visible_octets`**: with `-v` only octets that can be seen are
  printed, and LF and TAB. It asks that each octet of the input has a number
  from 0 to 255, which is so for every file, but which the kernel does not know.

**Not proved:**

- **That the program writes `printed`.** The theorems are about the functions
  that make the output. What is read and written, the messages and the exit code
  are not in them.
- **That GNU prints the same.** The recorded rows of this tool's test say that.
  They also compare how a number is laid out, which the theorems do not say:
  `label` stands on both sides. What the notation of `-v` is for each octet is
  in the laws of `Data.Text.Visible`.
- **That the system answers as one expects,** what other programs do to a file
  meanwhile, and signals.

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

import Capability.System.Buffer (BufferHandle)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readNextChunk,
    readStdinChunk,
    repeat_turns)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses
  (IsTrue, Ord_instance_Int, and_true, bool_and, bool_not, bool_or, or_left, or_right)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Binary.EveryOctet (all_octets, is_octet)

import Data.Collections.Derived (concat_map, list_append, map, reverse)

import Data.Collections.List (list_concat)

import Data.Text.Digits (all_digits, is_digit)

import Data.Text.Lines (is_newline, lines_concat, split_lines)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.Visible
  (MkVisibleMode,
    MkVisibleStep,
    VisibleMode,
    VisibleState,
    VisibleStep,
    is_visible,
    visible_all_off,
    visible_chunked,
    visible_finish,
    visible_kept,
    visible_line_feed,
    visible_list,
    visible_off,
    visible_start,
    visible_step,
    visible_under_v)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match read_command_line argv {
            Err ending ↦
              match ending {
                Refusal problem ↦ complain problem (ExitCode.Failure 1);
                RefusalWith code problem ↦ complain problem code;
                OwnText text ↦ print_text text
              };
            Ok asked ↦
              match asked {
                MkAsked settings operands ↦
                  cat_run cap settings (or_standard_input (reverse Bytes operands))
              }
          }
      }
  }

fn or_standard_input (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes (t "-") (Nil Bytes);
    Cons first rest ↦ Cons Bytes first rest
  }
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

-- No letter has two meanings.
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
-- How one operand ended. Written: all of it was written. Failed: it could
-- not be opened, read or closed, with the cursor after its last octet written
-- and the reason. WriteFailed: standard output failed. Lost: the file's
-- bracket failed in a way that carries no cursor; it does not occur while the
-- body closes the file itself and always returns its outcome.
data Outcome = Written Cursor | Failed Cursor Bytes | WriteFailed IOError | Lost Bytes

-- The client buffer's capacity in octets, and the size of a Console read.
const chunk_capacity : Int = 4096

-- One buffer serves every file. It is released after the last write.
proc cat_run
      (cap : Cap ReadOnly) (options : Options) (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Result ResourceError (ResourceBracketResult Unit ExitCode))
    ExitCode
    (withBuffer ReadOnly Unit ExitCode chunk_capacity (cat_buffered cap options operands))
    (λbuffered.
      match buffered {
        Ok (ResourceBracketOk code) ↦ host_pure ReadOnly ExitCode code;
        Ok (ResourceBracketBodyError _) ↦ host_pure ReadOnly ExitCode (ExitCode.Failure 1);
        Ok (ResourceBracketReleaseError _) ↦
          complain (t "cannot release the read buffer") (ExitCode.Failure 1);
        Ok (ResourceBracketBodyAndReleaseError _ _) ↦
          complain (t "cannot release the read buffer") (ExitCode.Failure 1);
        Err _ ↦ complain (t "cannot allocate the read buffer") (ExitCode.Failure 1)
      })

proc cat_buffered
      (cap : Cap ReadOnly) (options : Options) (operands : List Bytes) (buffer : BufferHandle)
    : HostIO ReadOnly (ResourceBodyResult Unit ExitCode)
    visits [FS, Console] =
  host_bind
    ReadOnly
    ExitCode
    (ResourceBodyResult Unit ExitCode)
    (cat_each cap buffer options beginning ExitCode.Success operands)
    (λcode.
      host_pure ReadOnly (ResourceBodyResult Unit ExitCode) (ResourceBodyOk Unit ExitCode code))

-- `code` is Success until an operand fails.
proc cat_each
      (cap : Cap ReadOnly)
      (buffer : BufferHandle)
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
        Outcome
        ExitCode
        (cat_operand cap buffer options name cursor)
        (λoutcome.
          match outcome {
            Written next ↦ cat_each cap buffer options next code rest;
            WriteFailed cause ↦ write_failed cause;
            Lost why ↦ complain (about name why) (ExitCode.Failure 1);
            Failed next why ↦
              host_bind
                ReadOnly
                (Result IOError Unit)
                ExitCode
                (report (about name why))
                (λ_. cat_each cap buffer options next (ExitCode.Failure 1) rest)
          })
  }

proc cat_operand
      (cap : Cap ReadOnly)
      (buffer : BufferHandle)
      (options : Options)
      (name : Bytes)
      (cursor : Cursor)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  match is_dash name {
    True ↦ copy options (readStdinChunk ReadOnly) cursor;
    False ↦ cat_file cap buffer options name cursor
  }

fn is_dash (name : Bytes) : Bool =
  match bytes_to_list name {
    Nil ↦ False;
    Cons dash rest ↦
      match rest {
        Cons _ _ ↦ False;
        Nil ↦ is_byte dash (45 : Int)
      }
  }

proc cat_end (cursor : Cursor) (code : ExitCode) : HostIO ReadOnly ExitCode visits [Console] =
  match cursor {
    MkCursor _ _ held ↦
      host_bind
        ReadOnly
        (Result IOError Unit)
        ExitCode
        (put (list_to_bytes (visible_finish held)))
        (λwritten.
          match written {
            Err cause ↦ write_failed cause;
            Ok _ ↦ host_pure ReadOnly ExitCode code
          })
  }

-- Renders one chunk, writes it and passes the cursor on.
proc emit
      (options : Options) (cursor : Cursor) (chunk : Bytes)
    : HostIO ReadOnly (Result IOError Cursor)
    visits [Console] =
  match chunk_rendered options cursor chunk {
    MkRendered output next ↦
      host_bind
        ReadOnly
        (Result IOError Unit)
        (Result IOError Cursor)
        (put output)
        (λwritten.
          host_pure
            ReadOnly
            (Result IOError Cursor)
            (match written {
              Err cause ↦ Err IOError Cursor cause;
              Ok _ ↦ Ok IOError Cursor next
            }))
  }
```

## Reading

A file and standard input are read alike, in order, a chunk of at most 4096
octets at a time, and each chunk is written before the next is read. So FILE may
also be a pipe or a terminal: `cat p`, `cat <(cmd)` and `cat /dev/stdin` wait
for their writer, as GNU's do. A read that fails part way returns the cursor
after the last chunk, so the next operand's first line gets the right number. A
second `-` finds standard input at its end and adds nothing.

`copy` is `repeat_turns` from `Capability.System.IO`. Its bound of 2^54 reads is
not reached by any real input, and an input that long would be refused.

```ken
proc copy
      (options : Options) (source : HostIO ReadOnly InputChunk) (cursor : Cursor)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Turn Cursor Outcome)
    Outcome
    (repeat_turns ReadOnly Cursor Outcome (copy_chunk options source) loop_doublings cursor)
    (λturn.
      host_pure
        ReadOnly
        Outcome
        (match turn {
          Done outcome ↦ outcome;
          Again reached ↦ Failed reached too_large
        }))

proc copy_chunk
      (options : Options) (source : HostIO ReadOnly InputChunk) (cursor : Cursor)
    : HostIO ReadOnly (Turn Cursor Outcome)
    visits [FS, Console] =
  host_bind
    ReadOnly
    InputChunk
    (Turn Cursor Outcome)
    source
    (λchunk.
      match chunk {
        InputEnd ↦
          host_pure ReadOnly (Turn Cursor Outcome) (Done Cursor Outcome (Written cursor));
        InputFailed e ↦
          host_pure
            ReadOnly
            (Turn Cursor Outcome)
            (Done Cursor Outcome (Failed cursor (resource_reason e)));
        InputOctets octets ↦
          host_bind
            ReadOnly
            (Result IOError Cursor)
            (Turn Cursor Outcome)
            (emit options cursor octets)
            (λwritten.
              host_pure
                ReadOnly
                (Turn Cursor Outcome)
                (match written {
                  Err cause ↦ Done Cursor Outcome (WriteFailed cause);
                  Ok next ↦ Again Cursor Outcome next
                }))
      })
```

## Opening a file

The bracket that closes the file keeps the cursor even when the close fails,
because the body hands over its outcome with `resource_as_error`. A failed close
is reported only if nothing failed before it.

```ken
proc cat_file
      (cap : Cap ReadOnly)
      (buffer : BufferHandle)
      (options : Options)
      (path : Bytes)
      (cursor : Cursor)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Result FileError (ResourceBracketResult Outcome Outcome))
    Outcome
    (withResource
      ReadOnly
      Outcome
      Outcome
      cap
      path
      ResourceOpenMode.ResourceRead
      (λfile.
        resource_as_error
          ReadOnly
          Outcome
          (copy options (readNextChunk ReadOnly file buffer) cursor)))
    (λopened.
      host_pure
        ReadOnly
        Outcome
        (match opened {
          Err (MkFileError _ _ cause) ↦ Failed cursor (io_error_text cause);
          Ok bracket ↦ closed_outcome (resource_bracket_end Outcome bracket)
        }))

fn closed_outcome (ended : ResourceEnd Outcome) : Outcome =
  match ended {
    ResourceReleased outcome ↦ outcome;
    ResourceNoValue e ↦ Lost (resource_reason e);
    ResourceUnreleased outcome e ↦
      match outcome {
        Written next ↦ Failed next (resource_reason e);
        Failed next why ↦ Failed next why;
        WriteFailed cause ↦ WriteFailed cause;
        Lost why ↦ Lost why
      }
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
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (put text)
    (λwritten.
      match written {
        Err cause ↦ write_failed cause;
        Ok _ ↦ host_pure ReadOnly ExitCode ExitCode.Success
      })

-- Writes `output` to stdout. Nothing is written for an empty output.
proc put (output : Bytes) : HostIO ReadOnly (Result IOError Unit) visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure ReadOnly (Result IOError Unit) (Ok IOError Unit MkUnit);
    False ↦ host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout output)
  }

proc write_failed (cause : IOError) : HostIO ReadOnly ExitCode visits [Console] =
  match is_broken_pipe cause {
    True ↦ host_pure ReadOnly ExitCode (ExitCode.Failure 1);
    False ↦
      complain (bytes_concat (t "write error: ") (io_error_text cause)) (ExitCode.Failure 1)
  }

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno (32 : Int)
  }

fn about (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (shell_escape_bytes name) (bytes_concat (t ": ") why)

-- Writes `cat: ` and one line to stderr.
proc report (message : Bytes) : HostIO ReadOnly (Result IOError Unit) visits [Console] =
  host_console
    ReadOnly
    (Result IOError Unit)
    (write ConsoleStream.Stderr (bytes_concat (t "cat: ") (bytes_concat message (t "\n"))))

-- Writes one line to stderr and exits with `code`, whether or not the line
-- could be written.
proc complain (message : Bytes) (code : ExitCode) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure ReadOnly ExitCode code)

const too_large : Bytes = t "File too large"

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ t "Unrecognized error"
  }

fn is_byte (b : UInt8) (code : Int) : Bool = eq_int (uint8_to_int b) code

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** every operand was written, or `--help` or `--version` was printed.
- **1:** an operand could not be opened, read or closed; an option was
  refused; a write to standard output failed; or the read buffer could not
  be had or released.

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
- **An empty name** names the working directory here, so it prints
  `cat: '': Is a directory`. GNU prints `No such file or directory`.
- **A pipe whose reader has gone.** GNU is ended by `SIGPIPE`, which a shell
  shows as 141. `ken` ignores that signal, so the tool exits 1. Neither
  prints anything.
- **Closed standard streams.** With standard input or output closed, GNU
  prints `Bad file descriptor` and exits 1. This tool exits 0; it sees an
  empty input, or a write that succeeds.
- **`POSIXLY_CORRECT`** is ignored. With it set, GNU takes every argument
  after the first operand as an operand, so `cat f -n` looks for a file `-n`.
- **Sizes out of reach.** An input that has not ended after 2^54 reads prints
  `File too large`. This cannot be tested.

## Time

Processor time on a shared machine, with the debug build of `ken` and 64
KiB of input. About 12 s of each run is checking the program.

| Run | Input | Time |
|---|---|---|
| `cat` | 3277 lines of text | 17 s |
| `cat -E` | 3277 lines of text | 64 s |
| `cat -n` | 3277 lines of text | 86 s |
| `cat -bsA` | 3277 lines of text | 97 s |
| `cat -A` | every octet 256 times | 63 s |

Every output equalled GNU's. The peak resident size was between 69 MB and
87 MB. A chunk is written before the next is read, so no operand is held
whole. The time per octet is the interpreter's cost for a list cell and a
few calls; it belongs to the runtime, not to this tool.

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

fn held_back (cursor : Cursor) : Octets =
  match cursor {
    MkCursor _ _ held ↦ visible_finish held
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
theorem prints_line_by_line
      (options : Options) (pieces : List Bytes)
    : Equal Octets
        (printed options pieces)
        (line_by_line options (split_lines (input_of pieces))) =
  match options {
    MkOptions numbering squeeze mode ↦
      match squeeze {
        True ↦
          by_octets
            (MkOptions numbering True mode)
            pieces
            (through_render (MkOptions numbering True mode));
        False ↦
          match numbering {
            EveryLine ↦
              by_octets
                (MkOptions EveryLine False mode)
                pieces
                (through_render (MkOptions EveryLine False mode));
            NonblankLines ↦
              by_octets
                (MkOptions NonblankLines False mode)
                pieces
                (through_render (MkOptions NonblankLines False mode));
            Unnumbered ↦ by_visible mode pieces
          }
      }
  }

theorem is_printed
      (options : Options) (pieces : List Bytes)
    : Equal Octets
        (line_by_line options (split_lines (input_of pieces)))
        (printed options pieces) =
  sym
    Octets
    (printed options pieces)
    (line_by_line options (split_lines (input_of pieces)))
    (prints_line_by_line options pieces)
```

**Without options the output is the input.**

```ken
theorem copies_the_input
      (pieces : List Bytes)
    : Equal Octets (printed plain pieces) (input_of pieces) =
  match pieces {
    Nil ↦ Proved;
    Cons piece more ↦
      cong
        Octets
        Octets
        (printed plain more)
        (input_of more)
        (list_append UInt8 (bytes_to_list piece))
        (copies_the_input more)
  }
```

**The cuts do not show.** Two readings of the same input print the same.

```ken
theorem cuts_do_not_show
      (options : Options)
      (some : List Bytes)
      (others : List Bytes)
      (same_input : Equal Octets (input_of some) (input_of others))
    : Equal Octets (printed options some) (printed options others) =
  J
    (λoutput _. Equal Octets (printed options some) output)
    (J
      (λinput _. Equal Octets (printed options some) (line_by_line options (split_lines input)))
      (prints_line_by_line options some)
      same_input)
    (is_printed options others)
```

**With `-n` the numbers go up by one from 1.** `with_numbers` writes them before
the lines one after another.

```ken
theorem numbers_go_up_by_one
      (mode : VisibleMode) (pieces : List Bytes)
    : Equal Octets
        (printed (MkOptions EveryLine False mode) pieces)
        (with_numbers
          first_number
          (map Octets Octets (visible_list mode) (split_lines (input_of pieces)))) =
  J
    (λlines _. Equal Octets (printed (MkOptions EveryLine False mode) pieces) lines)
    (prints_line_by_line (MkOptions EveryLine False mode) pieces)
    (every_line_counts mode (split_lines (input_of pieces)) first_number False)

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
theorem squeezed_lines_have_no_blank_pair
      (lines : List Octets)
    : IsTrue (no_blank_pair False (kept_lines True False lines)) =
  kept_apart lines False

theorem squeezed_output_has_no_blank_pair
      (pieces : List Bytes)
    : IsTrue (no_blank_pair False (split_lines (printed squeezes pieces))) =
  J
    (λlines _. IsTrue (no_blank_pair False lines))
    (squeezed_lines_have_no_blank_pair (split_lines (input_of pieces)))
    (kept_lines_come_back pieces)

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
theorem prints_only_visible_octets
      (numbering : Numbering)
      (squeeze : Bool)
      (tab_shown : Bool)
      (ends : Bool)
      (pieces : List Bytes)
      (octets : IsTrue (all_octets is_octet (input_of pieces)))
    : IsTrue
        (all_octets
          (is_visible False)
          (printed (MkOptions numbering squeeze (MkVisibleMode True tab_shown ends)) pieces)) =
  J
    (λoutput _. IsTrue (all_octets (is_visible False) output))
    (lines_visible
      (MkOptions numbering squeeze (MkVisibleMode True tab_shown ends))
      (line_visible tab_shown ends)
      (split_lines (input_of pieces))
      first_number
      False
      (known_lines (input_of pieces) octets))
    (is_printed (MkOptions numbering squeeze (MkVisibleMode True tab_shown ends)) pieces)
```

## The proofs

A step that replaces something in an equation is written with `J`: what the
equation says about `w`, a proof for the one side, and the proof that the other
side is equal.

### One octet more

`shown_from` is what is written for the octets from a cursor on. Each octet
gives its own output and the next cursor, and the rest follows from there.
`one_octet_then` and `render_in_parts` are all that the other proofs need to
know about `render`.

```ken
fn shown_from (options : Options) (cursor : Cursor) (octets : Octets) : Octets =
  after_step (render options cursor octets)

fn after_step (step : Step) : Octets =
  match step {
    MkStep emitted next ↦ list_append UInt8 emitted (held_back next)
  }

fn then_shown (options : Options) (step : Step) (rest : Octets) : Octets =
  match step {
    MkStep emitted next ↦ list_append UInt8 emitted (shown_from options next rest)
  }

theorem one_octet_then
      (options : Options) (cursor : Cursor) (x : UInt8) (rest : Octets)
    : Equal Octets
        (then_shown options (render_octet options cursor x) rest)
        (shown_from options cursor (Cons UInt8 x rest)) =
  step_then options (render_octet options cursor x) rest

theorem step_then
      (options : Options) (step : Step) (rest : Octets)
    : Equal Octets (then_shown options step rest) (after_step (render_on options step rest)) =
  match step {
    MkStep emitted next ↦ steps_then emitted (render options next rest)
  }

theorem steps_then
      (emitted : Octets) (later : Step)
    : Equal Octets
        (list_append UInt8 emitted (after_step later))
        (after_step (joined_step emitted later)) =
  match later {
    MkStep more last ↦ in_front emitted more (held_back last)
  }

fn render_on (options : Options) (step : Step) (rest : Octets) : Step =
  match step {
    MkStep emitted next ↦ joined_step emitted (render options next rest)
  }

fn joined_step (emitted : Octets) (later : Step) : Step =
  match later {
    MkStep more last ↦ MkStep (list_append UInt8 emitted more) last
  }

theorem in_front
      (a : Octets) (b : Octets) (c : Octets)
    : Equal Octets
        (list_append UInt8 a (list_append UInt8 b c))
        (list_append UInt8 (list_append UInt8 a b) c) =
  sym
    Octets
    (list_append UInt8 (list_append UInt8 a b) c)
    (list_append UInt8 a (list_append UInt8 b c))
    ((proof assoc for list_append) UInt8 a b c)

theorem render_in_parts
      (options : Options) (some : Octets) (others : Octets)
    : (cursor : Cursor)
      → Equal Octets
        (then_shown options (render options cursor some) others)
        (shown_from options cursor (list_append UInt8 some others)) =
  match some {
    Nil ↦ λcursor. Refl;
    Cons x rest ↦
      λcursor.
        J
          (λwhole _.
            Equal
              Octets
              (then_shown options (render options cursor (Cons UInt8 x rest)) others)
              whole)
          (parts_after
            options
            (render_octet options cursor x)
            rest
            others
            (render_in_parts options rest others))
          (one_octet_then options cursor x (list_append UInt8 rest others))
  }

theorem parts_after
      (options : Options)
      (step : Step)
      (rest : Octets)
      (others : Octets)
      (later : (cursor : Cursor)
        → Equal
        Octets
        (then_shown options (render options cursor rest) others)
        (shown_from options cursor (list_append UInt8 rest others)))
    : Equal Octets
        (then_shown options (render_on options step rest) others)
        (then_shown options step (list_append UInt8 rest others)) =
  match step {
    MkStep emitted next ↦
      J
        (λwhole _.
          Equal
            Octets
            (then_shown options (joined_step emitted (render options next rest)) others)
            (list_append UInt8 emitted whole))
        (joined_then options emitted (render options next rest) others)
        (later next)
  }

theorem joined_then
      (options : Options) (emitted : Octets) (later : Step) (others : Octets)
    : Equal Octets
        (then_shown options (joined_step emitted later) others)
        (list_append UInt8 emitted (then_shown options later others)) =
  match later {
    MkStep more last ↦
      (proof assoc for list_append) UInt8 emitted more (shown_from options last others)
  }
```

The same holds for `visible_step`, by the law `visible_chunked`. `line_from` is
what it gives for a line from any state, with the end of the line.

```ken
fn line_from (mode : VisibleMode) (held : VisibleState) (line : Octets) : Octets =
  closed (visible_step mode held line)

fn closed (step : VisibleStep) : Octets =
  match step {
    MkVisibleStep emitted next ↦ list_append UInt8 emitted (visible_finish next)
  }

fn then_line (mode : VisibleMode) (step : VisibleStep) (line : Octets) : Octets =
  match step {
    MkVisibleStep emitted next ↦ list_append UInt8 emitted (line_from mode next line)
  }

theorem line_in_parts
      (mode : VisibleMode) (held : VisibleState) (some : Octets) (others : Octets)
    : Equal Octets
        (then_line mode (visible_step mode held some) others)
        (line_from mode held (list_append UInt8 some others)) =
  J
    (λstep _. Equal Octets (then_line mode (visible_step mode held some) others) (closed step))
    (step_then_line mode (visible_step mode held some) others)
    (sym
      VisibleStep
      (visible_step mode held (list_append UInt8 some others))
      (two_steps mode (visible_step mode held some) others)
      (visible_chunked mode held some others))

fn two_steps (mode : VisibleMode) (step : VisibleStep) (line : Octets) : VisibleStep =
  match step {
    MkVisibleStep emitted next ↦ joined_visible emitted (visible_step mode next line)
  }

fn joined_visible (emitted : Octets) (later : VisibleStep) : VisibleStep =
  match later {
    MkVisibleStep more last ↦ MkVisibleStep (list_append UInt8 emitted more) last
  }

theorem step_then_line
      (mode : VisibleMode) (step : VisibleStep) (line : Octets)
    : Equal Octets (then_line mode step line) (closed (two_steps mode step line)) =
  match step {
    MkVisibleStep emitted next ↦ closed_joined emitted (visible_step mode next line)
  }

theorem closed_joined
      (emitted : Octets) (later : VisibleStep)
    : Equal Octets
        (list_append UInt8 emitted (closed later))
        (closed (joined_visible emitted later)) =
  match later {
    MkVisibleStep more last ↦ in_front emitted more (visible_finish last)
  }
```

An LF leaves nothing held, by the law `visible_line_feed`. So a line always
begins with a clear state.

```ken
theorem after_newline
      (mode : VisibleMode) (held : VisibleState) (x : UInt8) (newline : IsTrue (is_newline x))
    : Equal VisibleStep
        (MkVisibleStep (line_from mode held (one x)) visible_start)
        (visible_step mode held (one x)) =
  nothing_held (visible_step mode held (one x)) (visible_line_feed mode held x newline)

theorem nothing_held
      (step : VisibleStep)
    : Equal VisibleState (visible_kept step) visible_start
      → Equal VisibleStep (MkVisibleStep (closed step) visible_start) step =
  match step {
    MkVisibleStep emitted next ↦
      λclear.
        J
          (λstate _.
            Equal
              VisibleStep
              (MkVisibleStep (list_append UInt8 emitted (visible_finish state)) visible_start)
              (MkVisibleStep emitted state))
          (J
            (λkept _.
              Equal
                VisibleStep
                (MkVisibleStep (list_append UInt8 emitted (Nil UInt8)) visible_start)
                (MkVisibleStep kept visible_start))
            Refl
            ((proof right_unit for list_append) UInt8 emitted))
          (sym VisibleState next visible_start clear)
  }

fn one (x : UInt8) : Octets = Cons UInt8 x (Nil UInt8)
```

### From octets to lines

The proof goes through the input octet by octet. `Spot` says where the rest
begins: at the start of a line, or inside of one with a CR held or not.
`rest_printed` is what the plain description has for the rest. `Rest` says that
the program agrees with it, for every number and every spot.

```ken
fn Rest (options : Options) (rest : Octets) : Omega =
  (number : Int)
    → (spot : Spot)
    → Equal Octets
    (shown_from options (cursor_at number spot) rest)
    (rest_printed options number spot (split_lines rest))

data Spot = Begins Bool | Inside VisibleState

fn cursor_at (number : Int) (spot : Spot) : Cursor =
  match spot {
    Begins after_blank ↦ MkCursor number (LineStart after_blank) visible_start;
    Inside held ↦ MkCursor number MidLine held
  }

fn rest_printed
      (options : Options) (number : Int) (spot : Spot) (lines : List Octets)
    : Octets =
  match spot {
    Begins after_blank ↦ lines_printed options number after_blank lines;
    Inside held ↦ line_goes_on options number held lines
  }

fn lines_printed
      (options : Options) (number : Int) (after_blank : Bool) (lines : List Octets)
    : Octets =
  match options {
    MkOptions numbering squeeze mode ↦
      numbered_lines numbering mode number (kept_lines squeeze after_blank lines)
  }

fn line_goes_on
      (options : Options) (number : Int) (held : VisibleState) (lines : List Octets)
    : Octets =
  match lines {
    Nil ↦ visible_finish held;
    Cons line more ↦
      list_append
        UInt8
        (line_from (mode_of options) held line)
        (lines_printed options number False more)
  }

fn mode_of (options : Options) : VisibleMode =
  match options {
    MkOptions _ _ mode ↦ mode
  }
```

An octet can end a line or stay in it. `joined_line` is what `split_lines` does
with one octet before the rest.

```ken
fn joined_line (newline : Bool) (x : UInt8) (lines : List Octets) : List Octets =
  match newline {
    True ↦ Cons Octets (one x) lines;
    False ↦
      match lines {
        Nil ↦ Cons Octets (one x) (Nil Octets);
        Cons line more ↦ Cons Octets (Cons UInt8 x line) more
      }
  }

fn moved (number : Int) (place : Place) (step : VisibleStep) : Step =
  match step {
    MkVisibleStep emitted next ↦ MkStep emitted (MkCursor number place next)
  }

theorem ends_line
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (blank : Bool)
      (held : VisibleState)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Equal Octets
        (then_shown
          options
          (moved number (LineStart blank) (visible_step (mode_of options) held (one x)))
          rest)
        (list_append
          UInt8
          (line_from (mode_of options) held (one x))
          (lines_printed options number blank (split_lines rest))) =
  let line : Octets =
    line_from (mode_of options) held (one x)
  in
    J
      (λstep _.
        Equal
          Octets
          (then_shown options (moved number (LineStart blank) step) rest)
          (list_append UInt8 line (lines_printed options number blank (split_lines rest))))
      (J
        (λprinted _.
          Equal
            Octets
            (list_append UInt8 line (shown_from options (cursor_at number (Begins blank)) rest))
            (list_append UInt8 line printed))
        Refl
        (later number (Begins blank)))
      (after_newline (mode_of options) held x newline)

theorem stays_in_line
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (held : VisibleState)
      (x : UInt8)
    : Equal Octets
        (then_shown
          options
          (moved number MidLine (visible_step (mode_of options) held (one x)))
          rest)
        (line_goes_on options number held (joined_line False x (split_lines rest))) =
  J
    (λprinted _.
      Equal
        Octets
        (then_shown
          options
          (moved number MidLine (visible_step (mode_of options) held (one x)))
          rest)
        printed)
    (step_in_line options rest later number (visible_step (mode_of options) held (one x)))
    (octet_in_line options number held x (split_lines rest))

fn then_lines
      (options : Options) (number : Int) (step : VisibleStep) (lines : List Octets)
    : Octets =
  match lines {
    Nil ↦ closed step;
    Cons line more ↦
      list_append
        UInt8
        (then_line (mode_of options) step line)
        (lines_printed options number False more)
  }

theorem step_in_line
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (step : VisibleStep)
    : Equal Octets
        (then_shown options (moved number MidLine step) rest)
        (then_lines options number step (split_lines rest)) =
  match step {
    MkVisibleStep emitted next ↦
      J
        (λprinted _.
          Equal
            Octets
            (list_append
              UInt8
              emitted
              (shown_from options (cursor_at number (Inside next)) rest))
            printed)
        (J
          (λprinted _.
            Equal
              Octets
              (list_append
                UInt8
                emitted
                (shown_from options (cursor_at number (Inside next)) rest))
              (list_append UInt8 emitted printed))
          Refl
          (later number (Inside next)))
        (in_front_of_lines options number emitted next (split_lines rest))
  }

theorem in_front_of_lines
      (options : Options)
      (number : Int)
      (emitted : Octets)
      (next : VisibleState)
      (lines : List Octets)
    : Equal Octets
        (list_append UInt8 emitted (line_goes_on options number next lines))
        (then_lines options number (MkVisibleStep emitted next) lines) =
  match lines {
    Nil ↦ Refl;
    Cons line more ↦
      in_front
        emitted
        (line_from (mode_of options) next line)
        (lines_printed options number False more)
  }

theorem octet_in_line
      (options : Options) (number : Int) (held : VisibleState) (x : UInt8) (lines : List Octets)
    : Equal Octets
        (then_lines options number (visible_step (mode_of options) held (one x)) lines)
        (line_goes_on options number held (joined_line False x lines)) =
  match lines {
    Nil ↦ no_more_lines options number (line_from (mode_of options) held (one x));
    Cons line more ↦
      J
        (λprinted _.
          Equal
            Octets
            (then_lines
              options
              number
              (visible_step (mode_of options) held (one x))
              (Cons Octets line more))
            (list_append UInt8 printed (lines_printed options number False more)))
        Refl
        (line_in_parts (mode_of options) held (one x) line)
  }

theorem no_more_lines
      (options : Options) (number : Int) (octets : Octets)
    : Equal Octets octets
        (list_append UInt8 octets (lines_printed options number False (Nil Octets))) =
  match options {
    MkOptions _ _ _ ↦ nothing_behind octets
  }

theorem nothing_behind
      (octets : Octets)
    : Equal Octets octets (list_append UInt8 octets (Nil UInt8)) =
  sym
    Octets
    (list_append UInt8 octets (Nil UInt8))
    octets
    ((proof right_unit for list_append) UInt8 octets)
```

The first octet of a line may have a number before it. The line gets the same
number.

```ken
fn if_numbered (counted : Bool) (number : Int) (printed : Int → Octets) : Octets =
  match counted {
    False ↦ printed number;
    True ↦ list_append UInt8 (label number) (printed (add_int number (1 : Int)))
  }

fn if_labelled (counted : Bool) (number : Int) (step : Int → Step) : Step =
  match counted {
    False ↦ step number;
    True ↦ labelled number (step (add_int number (1 : Int)))
  }

theorem number_first
      (options : Options)
      (rest : Octets)
      (counted : Bool)
      (number : Int)
      (step : Int → Step)
      (printed : Int → Octets)
      (each : (n : Int) → Equal Octets (then_shown options (step n) rest) (printed n))
    : Equal Octets
        (then_shown options (if_labelled counted number step) rest)
        (if_numbered counted number printed) =
  match counted {
    False ↦ each number;
    True ↦
      J
        (λlater _.
          Equal
            Octets
            (then_shown options (labelled number (step (add_int number (1 : Int)))) rest)
            (list_append UInt8 (label number) later))
        (label_then options number (step (add_int number (1 : Int))) rest)
        (each (add_int number (1 : Int)))
  }

theorem label_then
      (options : Options) (number : Int) (step : Step) (rest : Octets)
    : Equal Octets
        (then_shown options (labelled number step) rest)
        (list_append UInt8 (label number) (then_shown options step rest)) =
  match step {
    MkStep emitted next ↦
      (proof assoc for list_append) UInt8 (label number) emitted (shown_from options next rest)
  }
```

At the start of a line an LF is a blank line, which is dropped or written.

```ken
fn drops (options : Options) (after_blank : Bool) (blank : Bool) : Bool =
  match options {
    MkOptions _ squeeze _ ↦ bool_and squeeze (bool_and after_blank blank)
  }

fn dropped_or_printed
      (options : Options)
      (number : Int)
      (dropped : Bool)
      (blank : Bool)
      (line : Octets)
      (more : List Octets)
    : Octets =
  match dropped {
    True ↦ lines_printed options number True more;
    False ↦
      if_numbered
        (gets_number (numbering_of options) blank)
        number
        (λn.
          list_append
            UInt8
            (visible_list (mode_of options) line)
            (lines_printed options n blank more))
  }

fn numbering_of (options : Options) : Numbering =
  match options {
    MkOptions numbering _ _ ↦ numbering
  }

theorem first_line
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
    : Equal Octets
        (dropped_or_printed
          options
          number
          (drops options after_blank (is_blank line))
          (is_blank line)
          line
          more)
        (lines_printed options number after_blank (Cons Octets line more)) =
  match options {
    MkOptions numbering squeeze mode ↦
      first_kept
        numbering
        squeeze
        mode
        number
        (bool_and squeeze (bool_and after_blank (is_blank line)))
        line
        more
  }

theorem first_kept
      (numbering : Numbering)
      (squeeze : Bool)
      (mode : VisibleMode)
      (number : Int)
      (dropped : Bool)
      (line : Octets)
      (more : List Octets)
    : Equal Octets
        (dropped_or_printed
          (MkOptions numbering squeeze mode)
          number
          dropped
          (is_blank line)
          line
          more)
        (numbered_lines numbering mode number (kept_first squeeze dropped line more)) =
  match dropped {
    True ↦ Refl;
    False ↦ Refl
  }

fn kept_first
      (squeeze : Bool) (dropped : Bool) (line : Octets) (more : List Octets)
    : List Octets =
  match dropped {
    True ↦ kept_lines squeeze True more;
    False ↦ Cons Octets line (kept_lines squeeze (is_blank line) more)
  }

theorem blank_at_start
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x True) rest)
        (lines_printed options number after_blank (Cons Octets (one x) (split_lines rest))) =
  J
    (λprinted _.
      Equal
        Octets
        (then_shown options (start_octet options number after_blank visible_start x True) rest)
        printed)
    (J
      (λblank _.
        Equal
          Octets
          (then_shown
            options
            (start_octet options number after_blank visible_start x True)
            rest)
          (dropped_or_printed
            options
            number
            (drops options after_blank blank)
            blank
            (one x)
            (split_lines rest)))
      (blank_line_is options rest number after_blank x newline later)
      (sym Bool (is_newline x) True newline))
    (first_line options number after_blank (one x) (split_lines rest))

fn start_octet
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Step =
  match options {
    MkOptions numbering squeeze mode ↦
      match newline {
        False ↦ numbered (counts_text numbering) mode number held x;
        True ↦
          match bool_and squeeze after_blank {
            True ↦ MkStep (Nil UInt8) (MkCursor number (LineStart after_blank) held);
            False ↦ blank_line (counts_blank numbering) mode number held x
          }
      }
  }

theorem blank_line_is
      (options : Options)
      (rest : Octets)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Rest options rest
      → Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x True) rest)
        (dropped_or_printed
          options
          number
          (drops options after_blank True)
          True
          (one x)
          (split_lines rest)) =
  match options {
    MkOptions numbering squeeze mode ↦
      match squeeze {
        False ↦ λlater. blank_printed numbering False mode rest later number x newline;
        True ↦
          match after_blank {
            True ↦ λlater. later number (Begins True);
            False ↦ λlater. blank_printed numbering True mode rest later number x newline
          }
      }
  }

theorem blank_printed
      (numbering : Numbering)
      (squeeze : Bool)
      (mode : VisibleMode)
      (rest : Octets)
      (later : Rest (MkOptions numbering squeeze mode) rest)
      (number : Int)
      (x : UInt8)
      (newline : IsTrue (is_newline x))
    : Equal Octets
        (then_shown
          (MkOptions numbering squeeze mode)
          (blank_line (counts_blank numbering) mode number visible_start x)
          rest)
        (dropped_or_printed
          (MkOptions numbering squeeze mode)
          number
          False
          True
          (one x)
          (split_lines rest)) =
  number_first
    (MkOptions numbering squeeze mode)
    rest
    (counts_blank numbering)
    number
    (λn. shown mode n (LineStart True) visible_start x)
    (λn.
      list_append
        UInt8
        (visible_list mode (one x))
        (lines_printed (MkOptions numbering squeeze mode) n True (split_lines rest)))
    (λn. ends_line (MkOptions numbering squeeze mode) rest later n True visible_start x newline)
```

Any other octet begins a line that is always written.

```ken
theorem text_at_start
      (options : Options)
      (rest : Octets)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (text : Equal Bool False (is_newline x))
    : Rest options rest
      → Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x False) rest)
        (lines_printed options number after_blank (joined_line False x (split_lines rest))) =
  λlater.
    J
      (λprinted _.
        Equal
          Octets
          (then_shown
            options
            (start_octet options number after_blank visible_start x False)
            rest)
          printed)
      (text_line_is options rest number after_blank x later)
      (text_lines options number after_blank x (split_lines rest) text)

fn text_printed (options : Options) (number : Int) (lines : List Octets) : Octets =
  if_numbered
    (counts_text (numbering_of options))
    number
    (λn. line_goes_on options n visible_start lines)

theorem text_line_is
      (options : Options) (rest : Octets) (number : Int) (after_blank : Bool) (x : UInt8)
    : Rest options rest
      → Equal Octets
        (then_shown options (start_octet options number after_blank visible_start x False) rest)
        (text_printed options number (joined_line False x (split_lines rest))) =
  match options {
    MkOptions numbering squeeze mode ↦
      λlater.
        number_first
          (MkOptions numbering squeeze mode)
          rest
          (counts_text numbering)
          number
          (λn. shown mode n MidLine visible_start x)
          (λn.
            line_goes_on
              (MkOptions numbering squeeze mode)
              n
              visible_start
              (joined_line False x (split_lines rest)))
          (λn. stays_in_line (MkOptions numbering squeeze mode) rest later n visible_start x)
  }

theorem text_lines
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (lines : List Octets)
      (text : Equal Bool False (is_newline x))
    : Equal Octets
        (text_printed options number (joined_line False x lines))
        (lines_printed options number after_blank (joined_line False x lines)) =
  match lines {
    Nil ↦ text_line options number after_blank (one x) (Nil Octets) text;
    Cons line more ↦ text_line options number after_blank (Cons UInt8 x line) more text
  }

theorem text_line
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
      (text : Equal Bool False (is_blank line))
    : Equal Octets
        (text_printed options number (Cons Octets line more))
        (lines_printed options number after_blank (Cons Octets line more)) =
  J
    (λprinted _. Equal Octets (text_printed options number (Cons Octets line more)) printed)
    (J
      (λblank _.
        Equal
          Octets
          (text_printed options number (Cons Octets line more))
          (dropped_or_printed options number (drops options after_blank blank) blank line more))
      (text_kept options number after_blank line more)
      text)
    (first_line options number after_blank line more)

theorem text_kept
      (options : Options)
      (number : Int)
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
    : Equal Octets
        (text_printed options number (Cons Octets line more))
        (dropped_or_printed options number (drops options after_blank False) False line more) =
  match options {
    MkOptions _ squeeze _ ↦
      match squeeze {
        False ↦ Refl;
        True ↦
          match after_blank {
            True ↦ Refl;
            False ↦ Refl
          }
      }
  }
```

Together they give the step for any octet, and by induction the whole input.

```ken
theorem render_line_by_line
      (options : Options) (octets : Octets)
    : Equal Octets
        (shown_from options beginning octets)
        (line_by_line options (split_lines octets)) =
  match options {
    MkOptions numbering squeeze mode ↦
      rest_is_printed (MkOptions numbering squeeze mode) octets (1 : Int) (Begins False)
  }

theorem rest_is_printed (options : Options) (octets : Octets) : Rest options octets =
  match octets {
    Nil ↦ nothing_left options;
    Cons x rest ↦
      λnumber spot.
        J
          (λshown _.
            Equal
              Octets
              shown
              (rest_printed options number spot (split_lines (Cons UInt8 x rest))))
          (any_octet options rest number spot x (rest_is_printed options rest))
          (one_octet_then options (cursor_at number spot) x rest)
  }

theorem nothing_left
      (options : Options) (number : Int) (spot : Spot)
    : Equal Octets
        (shown_from options (cursor_at number spot) (Nil UInt8))
        (rest_printed options number spot (split_lines (Nil UInt8))) =
  match options {
    MkOptions _ _ _ ↦
      match spot {
        Begins _ ↦ Proved;
        Inside _ ↦ Refl
      }
  }

theorem any_octet
      (options : Options) (rest : Octets) (number : Int) (spot : Spot) (x : UInt8)
    : Rest options rest
      → Equal Octets
        (then_shown options (render_octet options (cursor_at number spot) x) rest)
        (rest_printed options number spot (split_lines (Cons UInt8 x rest))) =
  match options {
    MkOptions numbering squeeze mode ↦
      match spot {
        Begins after_blank ↦
          λlater.
            octet_at_start
              (MkOptions numbering squeeze mode)
              rest
              later
              number
              after_blank
              x
              (is_newline x)
              Refl;
        Inside held ↦
          λlater.
            octet_inside
              (MkOptions numbering squeeze mode)
              rest
              later
              number
              held
              x
              (is_newline x)
              Refl
      }
  }

theorem octet_at_start
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (after_blank : Bool)
      (x : UInt8)
      (newline : Bool)
    : Equal Bool newline (is_newline x)
      → Equal Octets
        (then_shown
          options
          (start_octet options number after_blank visible_start x newline)
          rest)
        (lines_printed options number after_blank (joined_line newline x (split_lines rest))) =
  match newline {
    True ↦
      λis_so.
        blank_at_start
          options
          rest
          later
          number
          after_blank
          x
          (sym Bool True (is_newline x) is_so);
    False ↦ λis_so. text_at_start options rest number after_blank x is_so later
  }

theorem octet_inside
      (options : Options)
      (rest : Octets)
      (later : Rest options rest)
      (number : Int)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Equal Bool newline (is_newline x)
      → Equal Octets
        (then_shown
          options
          (moved number (place_after newline) (visible_step (mode_of options) held (one x)))
          rest)
        (line_goes_on options number held (joined_line newline x (split_lines rest))) =
  match newline {
    True ↦
      λis_so.
        ends_line options rest later number False held x (sym Bool True (is_newline x) is_so);
    False ↦ λ_. stays_in_line options rest later number held x
  }

fn place_after (newline : Bool) : Place =
  match newline {
    True ↦ LineStart False;
    False ↦ MidLine
  }
```

### From pieces to the input

`pieces_give` is the step from the pieces to the input, for anything that is
given by the cursor and the rest: it has to agree at the end, and for one piece
before any rest. The two lemmas behind it are this step for `render` and for
`visible_step`.

```ken
theorem pieces_give
      (options : Options)
      (given : Cursor → Octets → Octets)
      (at_end : (cursor : Cursor) → Equal Octets (held_back cursor) (given cursor (Nil UInt8)))
      (at_piece : (cursor : Cursor)
        → (piece : Bytes)
        → (rest : Octets)
        → Equal
        Octets
        (then_given given (chunk_rendered options cursor piece) rest)
        (given cursor (list_append UInt8 (bytes_to_list piece) rest)))
      (pieces : List Bytes)
    : (cursor : Cursor)
      → Equal Octets (printed_from options cursor pieces) (given cursor (input_of pieces)) =
  match pieces {
    Nil ↦ at_end;
    Cons piece more ↦
      λcursor.
        J
          (λwhole _.
            Equal Octets (then_pieces options (chunk_rendered options cursor piece) more) whole)
          (piece_then
            options
            given
            (chunk_rendered options cursor piece)
            more
            (pieces_give options given at_end at_piece more))
          (at_piece cursor piece (input_of more))
  }

fn then_given
      (given : Cursor → Octets → Octets) (rendered : Rendered) (rest : Octets)
    : Octets =
  match rendered {
    MkRendered output next ↦ list_append UInt8 (bytes_to_list output) (given next rest)
  }

fn then_pieces (options : Options) (rendered : Rendered) (more : List Bytes) : Octets =
  match rendered {
    MkRendered output next ↦
      list_append UInt8 (bytes_to_list output) (printed_from options next more)
  }

theorem piece_then
      (options : Options)
      (given : Cursor → Octets → Octets)
      (rendered : Rendered)
      (more : List Bytes)
      (later : (cursor : Cursor)
        → Equal
        Octets
        (printed_from options cursor more)
        (given cursor (input_of more)))
    : Equal Octets
        (then_pieces options rendered more)
        (then_given given rendered (input_of more)) =
  match rendered {
    MkRendered output next ↦
      J
        (λrest _.
          Equal
            Octets
            (list_append UInt8 (bytes_to_list output) (printed_from options next more))
            (list_append UInt8 (bytes_to_list output) rest))
        Refl
        (later next)
  }

theorem through_render
      (options : Options) (cursor : Cursor) (piece : Bytes) (rest : Octets)
    : Equal Octets
        (then_given
          (shown_from options)
          (as_rendered (render options cursor (bytes_to_list piece)))
          rest)
        (shown_from options cursor (list_append UInt8 (bytes_to_list piece) rest)) =
  J
    (λwhole _.
      Equal
        Octets
        (then_given
          (shown_from options)
          (as_rendered (render options cursor (bytes_to_list piece)))
          rest)
        whole)
    (rendered_then options (render options cursor (bytes_to_list piece)) rest)
    (render_in_parts options (bytes_to_list piece) rest cursor)

fn as_rendered (step : Step) : Rendered =
  match step {
    MkStep emitted next ↦ MkRendered (list_to_bytes emitted) next
  }

theorem rendered_then
      (options : Options) (step : Step) (rest : Octets)
    : Equal Octets
        (then_given (shown_from options) (as_rendered step) rest)
        (then_shown options step rest) =
  match step {
    MkStep emitted next ↦ as_bytes emitted (shown_from options next rest)
  }

theorem as_bytes
      (emitted : Octets) (rest : Octets)
    : Equal Octets
        (list_append UInt8 (bytes_to_list (list_to_bytes emitted)) rest)
        (list_append UInt8 emitted rest) =
  J
    (λoctets _.
      Equal
        Octets
        (list_append UInt8 (bytes_to_list (list_to_bytes emitted)) rest)
        (list_append UInt8 octets rest))
    Refl
    (list_bytes_roundtrip emitted)

fn line_at (mode : VisibleMode) (cursor : Cursor) (octets : Octets) : Octets =
  match cursor {
    MkCursor _ _ held ↦ line_from mode held octets
  }

theorem through_visible
      (mode : VisibleMode) (cursor : Cursor) (piece : Bytes) (rest : Octets)
    : Equal Octets
        (then_given (line_at mode) (without_lines mode cursor (bytes_to_list piece)) rest)
        (line_at mode cursor (list_append UInt8 (bytes_to_list piece) rest)) =
  match cursor {
    MkCursor number place held ↦
      J
        (λwhole _.
          Equal
            Octets
            (then_given
              (line_at mode)
              (as_visible number place (visible_step mode held (bytes_to_list piece)))
              rest)
            whole)
        (visible_then mode number place (visible_step mode held (bytes_to_list piece)) rest)
        (line_in_parts mode held (bytes_to_list piece) rest)
  }

fn as_visible (number : Int) (place : Place) (step : VisibleStep) : Rendered =
  match step {
    MkVisibleStep emitted next ↦ MkRendered (list_to_bytes emitted) (MkCursor number place next)
  }

theorem visible_then
      (mode : VisibleMode) (number : Int) (place : Place) (step : VisibleStep) (rest : Octets)
    : Equal Octets
        (then_given (line_at mode) (as_visible number place step) rest)
        (then_line mode step rest) =
  match step {
    MkVisibleStep emitted next ↦ as_bytes emitted (line_from mode next rest)
  }

theorem end_of_line
      (mode : VisibleMode) (cursor : Cursor)
    : Equal Octets (held_back cursor) (line_at mode cursor (Nil UInt8)) =
  match cursor {
    MkCursor _ _ _ ↦ Refl
  }
```

Without a line option a chunk goes through one `visible_step`, or is written as
it is. `render` would give the same.

```ken
theorem by_octets
      (options : Options)
      (pieces : List Bytes)
      (at_piece : (cursor : Cursor)
        → (piece : Bytes)
        → (rest : Octets)
        → Equal
        Octets
        (then_given (shown_from options) (chunk_rendered options cursor piece) rest)
        (shown_from options cursor (list_append UInt8 (bytes_to_list piece) rest)))
    : Equal Octets
        (printed options pieces)
        (line_by_line options (split_lines (input_of pieces))) =
  J
    (λlines _. Equal Octets (printed options pieces) lines)
    (pieces_give options (shown_from options) (λcursor. Refl) at_piece pieces beginning)
    (render_line_by_line options (input_of pieces))

theorem by_visible
      (mode : VisibleMode) (pieces : List Bytes)
    : Equal Octets
        (printed (unnumbered mode) pieces)
        (line_by_line (unnumbered mode) (split_lines (input_of pieces))) =
  J
    (λlines _. Equal Octets (printed (unnumbered mode) pieces) lines)
    (J
      (λshown _. Equal Octets (printed (unnumbered mode) pieces) shown)
      (any_mode mode pieces)
      (visible_is_render mode (input_of pieces) beginning))
    (render_line_by_line (unnumbered mode) (input_of pieces))

theorem any_mode
      (mode : VisibleMode) (pieces : List Bytes)
    : Equal Octets (printed (unnumbered mode) pieces) (visible_list mode (input_of pieces)) =
  match mode {
    MkVisibleMode v tab ends ↦
      match v {
        True ↦
          by_line
            (MkVisibleMode True tab ends)
            pieces
            (through_visible (MkVisibleMode True tab ends));
        False ↦
          match tab {
            True ↦
              by_line
                (MkVisibleMode False True ends)
                pieces
                (through_visible (MkVisibleMode False True ends));
            False ↦
              match ends {
                True ↦
                  by_line
                    (MkVisibleMode False False True)
                    pieces
                    (through_visible (MkVisibleMode False False True));
                False ↦ without_marks pieces
              }
          }
      }
  }

theorem by_line
      (mode : VisibleMode)
      (pieces : List Bytes)
      (at_piece : (cursor : Cursor)
        → (piece : Bytes)
        → (rest : Octets)
        → Equal
        Octets
        (then_given (line_at mode) (chunk_rendered (unnumbered mode) cursor piece) rest)
        (line_at mode cursor (list_append UInt8 (bytes_to_list piece) rest)))
    : Equal Octets (printed (unnumbered mode) pieces) (visible_list mode (input_of pieces)) =
  pieces_give (unnumbered mode) (line_at mode) (end_of_line mode) at_piece pieces beginning

theorem without_marks
      (pieces : List Bytes)
    : Equal Octets (printed plain pieces) (visible_list visible_off (input_of pieces)) =
  trans
    Octets
    (printed plain pieces)
    (input_of pieces)
    (visible_list visible_off (input_of pieces))
    (copies_the_input pieces)
    (sym
      Octets
      (visible_list visible_off (input_of pieces))
      (input_of pieces)
      (visible_all_off (input_of pieces)))

theorem visible_is_render
      (mode : VisibleMode) (octets : Octets)
    : (cursor : Cursor)
      → Equal Octets (line_at mode cursor octets) (shown_from (unnumbered mode) cursor octets) =
  match octets {
    Nil ↦ end_either_way mode;
    Cons x rest ↦
      λcursor.
        J
          (λshown _. Equal Octets (line_at mode cursor (Cons UInt8 x rest)) shown)
          (octet_either_way mode rest (visible_is_render mode rest) cursor x)
          (one_octet_then (unnumbered mode) cursor x rest)
  }

theorem end_either_way
      (mode : VisibleMode) (cursor : Cursor)
    : Equal Octets
        (line_at mode cursor (Nil UInt8))
        (shown_from (unnumbered mode) cursor (Nil UInt8)) =
  match cursor {
    MkCursor _ _ _ ↦ Refl
  }

fn Either (mode : VisibleMode) (rest : Octets) : Omega =
  (cursor : Cursor)
    → Equal Octets
    (line_at mode cursor rest)
    (shown_from (unnumbered mode) cursor rest)

theorem octet_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (cursor : Cursor)
      (x : UInt8)
    : Equal Octets
        (line_at mode cursor (Cons UInt8 x rest))
        (then_shown (unnumbered mode) (render_octet (unnumbered mode) cursor x) rest) =
  match cursor {
    MkCursor number place held ↦
      J
        (λline _.
          Equal
            Octets
            line
            (then_shown
              (unnumbered mode)
              (render_octet (unnumbered mode) (MkCursor number place held) x)
              rest))
        (place_either_way mode rest later number place held x (is_newline x) Refl)
        (line_in_parts mode held (one x) rest)
  }

theorem place_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (number : Int)
      (place : Place)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Equal Bool newline (is_newline x)
      → Equal Octets
        (then_line mode (visible_step mode held (one x)) rest)
        (then_shown
          (unnumbered mode)
          (render_octet (unnumbered mode) (MkCursor number place held) x)
          rest) =
  match place {
    MidLine ↦
      λ_.
        moved_either_way
          mode
          rest
          later
          number
          (after_octet x)
          (visible_step mode held (one x));
    LineStart after_blank ↦
      λis_so.
        J
          (λfound _.
            Equal
              Octets
              (then_line mode (visible_step mode held (one x)) rest)
              (then_shown
                (unnumbered mode)
                (start_octet (unnumbered mode) number after_blank held x found)
                rest))
          (start_either_way mode rest later number after_blank held x newline)
          is_so
  }

theorem start_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (number : Int)
      (after_blank : Bool)
      (held : VisibleState)
      (x : UInt8)
      (newline : Bool)
    : Equal Octets
        (then_line mode (visible_step mode held (one x)) rest)
        (then_shown
          (unnumbered mode)
          (start_octet (unnumbered mode) number after_blank held x newline)
          rest) =
  match newline {
    True ↦
      moved_either_way mode rest later number (LineStart True) (visible_step mode held (one x));
    False ↦ moved_either_way mode rest later number MidLine (visible_step mode held (one x))
  }

theorem moved_either_way
      (mode : VisibleMode)
      (rest : Octets)
      (later : Either mode rest)
      (number : Int)
      (place : Place)
      (step : VisibleStep)
    : Equal Octets
        (then_line mode step rest)
        (then_shown (unnumbered mode) (moved number place step) rest) =
  match step {
    MkVisibleStep emitted next ↦
      J
        (λshown _.
          Equal
            Octets
            (list_append UInt8 emitted (line_from mode next rest))
            (list_append UInt8 emitted shown))
        Refl
        (later (MkCursor number place next))
  }

fn unnumbered (mode : VisibleMode) : Options = MkOptions Unnumbered False mode
```

### Numbers and blank lines

With `-n` every line counts, blank or not. After `-s` a blank line is never
followed by another.

```ken
theorem every_line_counts
      (mode : VisibleMode) (lines : List Octets)
    : (number : Int)
      → (after_blank : Bool)
      → Equal Octets
        (lines_printed (MkOptions EveryLine False mode) number after_blank lines)
        (with_numbers number (map Octets Octets (visible_list mode) lines)) =
  match lines {
    Nil ↦ λnumber after_blank. Proved;
    Cons line more ↦
      λnumber after_blank.
        cong
          Octets
          Octets
          (lines_printed
            (MkOptions EveryLine False mode)
            (add_int number (1 : Int))
            (is_blank line)
            more)
          (with_numbers (add_int number (1 : Int)) (map Octets Octets (visible_list mode) more))
          (λrest.
            list_append UInt8 (label number) (list_append UInt8 (visible_list mode line) rest))
          (every_line_counts mode more (add_int number (1 : Int)) (is_blank line))
  }

theorem kept_apart
      (lines : List Octets)
    : (after_blank : Bool)
      → IsTrue (no_blank_pair after_blank (kept_lines True after_blank lines)) =
  match lines {
    Nil ↦ λafter_blank. Proved;
    Cons line more ↦
      λafter_blank.
        match after_blank {
          False ↦ kept_apart more (is_blank line);
          True ↦ apart_from_blank line more (is_blank line) Refl (kept_apart more)
        }
  }

theorem apart_from_blank
      (line : Octets) (more : List Octets) (blank : Bool)
    : Equal Bool blank (is_blank line)
      → ((after_blank : Bool)
          → IsTrue
          (no_blank_pair after_blank (kept_lines True after_blank more)))
      → IsTrue (no_blank_pair True (kept_first True (is_blank line) line more)) =
  match blank {
    True ↦
      λis_so later.
        J
          (λdropped _. IsTrue (no_blank_pair True (kept_first True dropped line more)))
          (later True)
          is_so;
    False ↦
      λis_so later.
        J
          (λdropped _. IsTrue (no_blank_pair True (kept_first True dropped line more)))
          (J (λfound _. IsTrue (no_second_blank found more)) (later False) is_so)
          is_so
  }

fn no_second_blank (blank : Bool) (more : List Octets) : Bool =
  match blank {
    True ↦ False;
    False ↦ no_blank_pair blank (kept_lines True blank more)
  }
```

The lines that `-s` keeps are found again when its output is split. That is so
for a whole list of lines, and for a first line before such a list. Each needs
the other.

```ken
theorem kept_lines_come_back
      (pieces : List Bytes)
    : Equal
        (List Octets)
        (kept_lines True False (split_lines (input_of pieces)))
        (split_lines (printed squeezes pieces)) =
  J
    (λoutput _.
      Equal
        (List Octets)
        (kept_lines True False (split_lines (input_of pieces)))
        (split_lines output))
    (split_again (input_of pieces) WholeList False)
  (J (λoutput _. Equal Octets output (printed squeezes pieces)) (is_printed squeezes pieces)
  (plain_lines first_number (kept_lines True False (split_lines (input_of pieces)))))

theorem plain_lines
      (number : Int) (lines : List Octets)
    : Equal Octets
        (numbered_lines Unnumbered visible_off number lines)
        (list_concat UInt8 lines) =
  match lines {
    Nil ↦ Proved;
    Cons line more ↦
      J
        (λrest _.
          Equal
            Octets
            (numbered_lines Unnumbered visible_off number (Cons Octets line more))
            (list_append UInt8 line rest))
        (J
          (λshown_line _.
            Equal
              Octets
              (numbered_lines Unnumbered visible_off number (Cons Octets line more))
              (list_append
                UInt8
                shown_line
                (numbered_lines Unnumbered visible_off number more)))
          Refl
          (visible_all_off line))
        (plain_lines number more)
  }

data Part = WholeList | FirstLine

fn SplitAgain (part : Part) (lines : List Octets) : Omega =
  match part {
    WholeList ↦ (after_blank : Bool) → ComesBack (kept_lines True after_blank lines);
    FirstLine ↦
      match lines {
        Nil ↦ Top;
        Cons line more ↦
          (after_blank : Bool) → ComesBack (Cons Octets line (kept_lines True after_blank more))
      }
  }

fn ComesBack (lines : List Octets) : Omega =
  Equal (List Octets) lines (split_lines (list_concat UInt8 lines))

theorem split_again (octets : Octets) : (part : Part) → SplitAgain part (split_lines octets) =
  match octets {
    Nil ↦ nothing_to_split;
    Cons x rest ↦ split_one_more x (is_newline x) (split_lines rest) Refl (split_again rest)
  }

theorem nothing_to_split (part : Part) : SplitAgain part (Nil Octets) =
  match part {
    WholeList ↦ λafter_blank. Proved;
    FirstLine ↦ Proved
  }

theorem split_one_more
      (x : UInt8)
      (newline : Bool)
      (lines : List Octets)
      (is_so : Equal Bool newline (is_newline x))
      (later : (part : Part) → SplitAgain part lines)
      (part : Part)
    : SplitAgain part (joined_line newline x lines) =
  match part {
    FirstLine ↦ first_again x newline lines is_so later;
    WholeList ↦
      whole_again x newline lines is_so later (first_again x newline lines is_so later)
  }

theorem split_first
      (x : UInt8) (newline : Bool) (is_so : Equal Bool newline (is_newline x)) (octets : Octets)
    : Equal
        (List Octets)
        (joined_line newline x (split_lines octets))
        (split_lines (Cons UInt8 x octets)) =
  J
    (λfound _.
      Equal
        (List Octets)
        (joined_line newline x (split_lines octets))
        (joined_line found x (split_lines octets)))
    Refl
    is_so

theorem first_again
      (x : UInt8) (newline : Bool) (lines : List Octets)
    : Equal Bool newline (is_newline x)
      → ((part : Part) → SplitAgain part lines)
      → SplitAgain FirstLine (joined_line newline x lines) =
  match newline {
    True ↦
      λis_so later after_blank.
        J
          (λoctets _.
            Equal
              (List Octets)
              (Cons Octets (one x) (kept_lines True after_blank lines))
              octets)
          (J
            (λagain _.
              Equal
                (List Octets)
                (Cons Octets (one x) (kept_lines True after_blank lines))
                (Cons Octets (one x) again))
            Refl
            (later WholeList after_blank))
          (split_first x True is_so (list_concat UInt8 (kept_lines True after_blank lines)));
    False ↦
      match lines {
        Nil ↦ λis_so later after_blank. split_first x False is_so (Nil UInt8);
        Cons line more ↦
          λis_so later after_blank.
            J
              (λoctets _.
                Equal
                  (List Octets)
                  (joined_line False x (Cons Octets line (kept_lines True after_blank more)))
                  octets)
              (J
                (λagain _.
                  Equal
                    (List Octets)
                    (joined_line False x (Cons Octets line (kept_lines True after_blank more)))
                    (joined_line False x again))
                Refl
                (later FirstLine after_blank))
              (split_first
                x
                False
                is_so
                (list_concat UInt8 (Cons Octets line (kept_lines True after_blank more))))
      }
  }

theorem whole_again
      (x : UInt8) (newline : Bool) (lines : List Octets)
    : Equal Bool newline (is_newline x)
      → ((part : Part) → SplitAgain part lines)
      → SplitAgain FirstLine (joined_line newline x lines)
      → SplitAgain WholeList (joined_line newline x lines) =
  match newline {
    True ↦
      λis_so later first after_blank.
        whole_or_rest
          (one x)
          lines
          first
          (later WholeList True)
          (bool_and after_blank (is_blank (one x)));
    False ↦
      match lines {
        Nil ↦
          λis_so later first after_blank.
            J
              (λblank _.
                ComesBack (kept_first True (bool_and after_blank blank) (one x) (Nil Octets)))
              (not_dropped after_blank (one x) (Nil Octets) (first (is_blank (one x))))
              is_so;
        Cons line more ↦
          λis_so later first after_blank.
            J
              (λblank _.
                ComesBack
                  (kept_first True (bool_and after_blank blank) (Cons UInt8 x line) more))
              (not_dropped
                after_blank
                (Cons UInt8 x line)
                more
                (first (is_blank (Cons UInt8 x line))))
              is_so
      }
  }

theorem whole_or_rest
      (line : Octets)
      (more : List Octets)
      (first : (after_blank : Bool)
        → ComesBack
        (Cons Octets line (kept_lines True after_blank more)))
      (rest : ComesBack (kept_lines True True more))
      (dropped : Bool)
    : ComesBack (kept_first True dropped line more) =
  match dropped {
    True ↦ rest;
    False ↦ first (is_blank line)
  }

theorem not_dropped
      (after_blank : Bool)
      (line : Octets)
      (more : List Octets)
      (whole : ComesBack (kept_first True False line more))
    : ComesBack (kept_first True (bool_and after_blank False) line more) =
  match after_blank {
    True ↦ whole;
    False ↦ whole
  }
```

### Octets that can be seen

A line is shown by `visible_under_v`. A number consists of spaces, digits and a
TAB.

```ken
theorem lines_visible
      (options : Options)
      (each : (line : Octets)
        → IsTrue
        (all_octets is_octet line)
        → IsTrue
        (all_octets (is_visible False) (visible_list (mode_of options) line)))
      (lines : List Octets)
    : (number : Int)
      → (after_blank : Bool)
      → IsTrue (all_lines is_octet lines)
      → IsTrue
        (all_octets (is_visible False) (lines_printed options number after_blank lines)) =
  match lines {
    Nil ↦ λnumber after_blank _. no_line_visible options number after_blank;
    Cons line more ↦
      λnumber after_blank known.
        J
          (λoutput _. IsTrue (all_octets (is_visible False) output))
          (first_visible
            options
            number
            (drops options after_blank (is_blank line))
            (is_blank line)
            line
            more
            (each
              line
              ((proof left for bool_and)
                (all_octets is_octet line)
                (all_lines is_octet more)
                known))
            (λnext blank.
              lines_visible
                options
                each
                more
                next
                blank
                ((proof right for bool_and)
                  (all_octets is_octet line)
                  (all_lines is_octet more)
                  known)))
          (first_line options number after_blank line more)
  }

theorem no_line_visible
      (options : Options) (number : Int) (after_blank : Bool)
    : IsTrue
        (all_octets
          (is_visible False)
          (lines_printed options number after_blank (Nil Octets))) =
  match options {
    MkOptions _ _ _ ↦ Proved
  }

theorem first_visible
      (options : Options)
      (number : Int)
      (dropped : Bool)
      (blank : Bool)
      (line : Octets)
      (more : List Octets)
      (this : IsTrue (all_octets (is_visible False) (visible_list (mode_of options) line)))
      (later : (next : Int)
        → (blank : Bool)
        → IsTrue
        (all_octets (is_visible False) (lines_printed options next blank more)))
    : IsTrue
        (all_octets
          (is_visible False)
          (dropped_or_printed options number dropped blank line more)) =
  match dropped {
    True ↦ later number True;
    False ↦
      number_visible
        (gets_number (numbering_of options) blank)
        number
        (λn.
          list_append
            UInt8
            (visible_list (mode_of options) line)
            (lines_printed options n blank more))
        (λn.
          (proof joined for all_octets)
            (is_visible False)
            (visible_list (mode_of options) line)
            (lines_printed options n blank more)
            this
            (later n blank))
  }

theorem number_visible
      (counted : Bool)
      (number : Int)
      (output : Int → Octets)
      (each : (n : Int) → IsTrue (all_octets (is_visible False) (output n)))
    : IsTrue (all_octets (is_visible False) (if_numbered counted number output)) =
  match counted {
    False ↦ each number;
    True ↦
      (proof joined for all_octets)
        (is_visible False)
        (label number)
        (output (add_int number (1 : Int)))
        (label_visible number)
        (each (add_int number (1 : Int)))
  }

theorem label_visible (number : Int) : IsTrue (all_octets (is_visible False) (label number)) =
  (proof joined for all_octets)
    (is_visible False)
    (spaces_before six_spaces (decimal_octets number))
    (list_append UInt8 (decimal_octets number) (one tab))
    (spaces_visible six_spaces (decimal_octets number) Proved)
    ((proof joined for all_octets)
      (is_visible False)
      (decimal_octets number)
      (one tab)
      (digits_visible (decimal_octets number) ((proof only_digits for decimal_octets) number))
      Proved)

theorem spaces_visible
      (spaces : Octets) (digits : Octets)
    : IsTrue (all_octets (is_visible False) spaces)
      → IsTrue (all_octets (is_visible False) (spaces_before spaces digits)) =
  match digits {
    Nil ↦ λall. all;
    Cons _ more ↦
      match spaces {
        Nil ↦ λ_. Proved;
        Cons first fewer ↦
          λall.
            spaces_visible
              fewer
              more
              ((proof right for bool_and)
                (is_visible False first)
                (all_octets (is_visible False) fewer)
                all)
      }
  }

theorem digits_visible
      (digits : Octets)
    : IsTrue (all_digits digits) → IsTrue (all_octets (is_visible False) digits) =
  match digits {
    Nil ↦ λ_. Proved;
    Cons x rest ↦
      λall.
        and_true
          (is_visible False x)
          (all_octets (is_visible False) rest)
          (digit_visible x ((proof left for bool_and) (is_digit x) (all_digits rest) all))
          (digits_visible rest ((proof right for bool_and) (is_digit x) (all_digits rest) all))
  }

theorem digit_visible (x : UInt8) (digit : IsTrue (is_digit x)) : IsTrue (is_visible False x) =
  let code : Int =
    uint8_to_int x
  in
    or_left
      (bool_and (leq_int 32 code) (leq_int code 126))
      (bool_or (is_newline x) (is_byte x 9))
      (and_true
        (leq_int 32 code)
        (leq_int code 126)
        ((Ord_instance_Int).trans
          32
          48
          code
          Proved
          ((proof left for bool_and) (leq_int 48 code) (leq_int code 57) digit))
        ((Ord_instance_Int).trans
          code
          57
          126
          ((proof right for bool_and) (leq_int 48 code) (leq_int code 57) digit)
          Proved))

theorem line_visible
      (tab_shown : Bool)
      (ends : Bool)
      (line : Octets)
      (known : IsTrue (all_octets is_octet line))
    : IsTrue
        (all_octets
          (is_visible False)
          (visible_list (MkVisibleMode True tab_shown ends) line)) =
  (proof wider for all_octets)
    (is_visible tab_shown)
    (is_visible False)
    (tab_or_not tab_shown)
    (visible_list (MkVisibleMode True tab_shown ends) line)
    (visible_under_v tab_shown ends line known)

theorem tab_or_not
      (tab_shown : Bool) (x : UInt8)
    : IsTrue (is_visible tab_shown x) → IsTrue (is_visible False x) =
  match tab_shown {
    False ↦ λvisible. visible;
    True ↦
      tab_as_well
        (bool_and (leq_int 32 (uint8_to_int x)) (leq_int (uint8_to_int x) 126))
        (is_newline x)
        (is_byte x 9)
  }

theorem tab_as_well
      (printable : Bool) (newline : Bool) (is_tab : Bool)
    : IsTrue (bool_or printable (bool_or newline False))
      → IsTrue (bool_or printable (bool_or newline is_tab)) =
  match printable {
    True ↦ λ_. Proved;
    False ↦
      match newline {
        True ↦ λ_. Proved;
        False ↦ λnone. absurd none
      }
  }

theorem known_lines
      (octets : Octets) (known : IsTrue (all_octets is_octet octets))
    : IsTrue (all_lines is_octet (split_lines octets)) =
  lines_of_all
    is_octet
    (split_lines octets)
    (J
      (λinput _. IsTrue (all_octets is_octet input))
      known
      (sym Octets (list_concat UInt8 (split_lines octets)) octets (lines_concat octets)))

fn all_lines (fits : UInt8 → Bool) (lines : List Octets) : Bool =
  match lines {
    Nil ↦ True;
    Cons line more ↦ bool_and (all_octets fits line) (all_lines fits more)
  }

theorem lines_of_all
      (fits : UInt8 → Bool) (lines : List Octets)
    : IsTrue (all_octets fits (list_concat UInt8 lines)) → IsTrue (all_lines fits lines) =
  match lines {
    Nil ↦ λ_. Proved;
    Cons line more ↦
      λall.
        let parts =
          (proof parts for all_octets) fits line (list_concat UInt8 more) all
        in
          and_true
            (all_octets fits line)
            (all_lines fits more)
            ((proof left for bool_and)
              (all_octets fits line)
              (all_octets fits (list_concat UInt8 more))
              parts)
            (lines_of_all
              fits
              more
              ((proof right for bool_and)
                (all_octets fits line)
                (all_octets fits (list_concat UInt8 more))
                parts))
  }
```

## Authoring findings

- **The theorems cost the program nothing.** The native program has the same
  size with and without them. Checking the page takes 1.8 s of processor time
  with an optimized `ken`, and took 1.4 s before.
- **A test that is as good as its definition.** The first version of
  `gets_number` used two functions of the program. The theorem held, and would
  have held with a wrong number under `-b` too.
- **`J` keeps a proof short.** It finds the two sides of an equation by itself,
  where `trans` and `cong` want them written out. The first version of the proofs
  had 2,500 lines, this one has under 2,000.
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
