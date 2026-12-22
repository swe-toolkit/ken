# `cat`: write files and standard input, one after another

`cat [OPTION]... [FILE]...` writes each FILE to standard output in argument
order, as GNU `cat` does with `LC_ALL=C`. With no FILE, or where FILE is
`-`, it reads standard input. Run it from the directory that holds the
files:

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

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Long options](#long-options)
4. [Numbering and squeezing](#numbering-and-squeezing)
5. [The operands in turn](#the-operands-in-turn)
6. [Reading a file](#reading-a-file)
7. [Reading standard input](#reading-standard-input)
8. [Output and messages](#output-and-messages)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU cat](#divergences-from-gnu-cat)
11. [Time](#time)
12. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`: it can read files
under the working directory and cannot write them. `main` reads the
arguments, then prints a text of its own, refuses the arguments, or writes
the operands.

```ken
program capabilities FS APartial

import Capability.Console.Text (read, write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, freeze)

import Capability.System.ErrorText (io_error_errno, io_error_text)

import Capability.System.IO
  (ReadRangeComplete,
    ReadRangeEnd,
    ReadRangeEof,
    ReadRangeError,
    ReadRangeFailed,
    ReadRangeShort,
    ReadRangeStepFailed,
    readRange)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    release,
    withBuffer,
    withResource)

import Data.Collections.Derived (filter, list_append)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.Visible
  (MkVisibleMode,
    MkVisibleStep,
    VisibleMode,
    VisibleState,
    visible_finish,
    visible_start,
    visible_step)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match parse plain argv {
            Refused problem ↦
              complain
                (bytes_concat problem (t "\nTry 'cat --help' for more information."))
                (ExitCode.Failure 1);
            PrintText text ↦ print_text text;
            Run options operands ↦ cat_run cap options (or_standard_input operands)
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
                (MkVisibleMode (either v v0) (either tab tab0) (either ends ends0))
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

data Letter = MkLetter Int Switch

const letters : List Letter =
  Cons Letter (MkLetter (65 : Int) (Show True True True))
  (Cons Letter (MkLetter (98 : Int) NumberNonblank)
  (Cons Letter (MkLetter (101 : Int) (Show True False True))
  (Cons Letter (MkLetter (69 : Int) (Show False False True))
  (Cons Letter (MkLetter (110 : Int) Number)
  (Cons Letter (MkLetter (115 : Int) Squeeze)
  (Cons Letter (MkLetter (116 : Int) (Show True True False))
  (Cons Letter (MkLetter (84 : Int) (Show False True False))
  (Cons Letter (MkLetter (117 : Int) (Show False False False))
  (Cons Letter (MkLetter (118 : Int) (Show True False False))
  (Nil Letter))))))))))

fn letter_switch (table : List Letter) (letter : UInt8) : Option Switch =
  match table {
    Nil ↦ None Switch;
    Cons (MkLetter code switch) more ↦
      match is_byte letter code {
        True ↦ Some Switch switch;
        False ↦ letter_switch more letter
      }
  }

data Cluster = Switched Options | BadLetter UInt8

fn cluster (options : Options) (text : List UInt8) : Cluster =
  match text {
    Nil ↦ Switched options;
    Cons letter more ↦
      match letter_switch letters letter {
        None ↦ BadLetter letter;
        Some switch ↦ cluster (switched switch options) more
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | ShortOptions (List UInt8)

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
                False ↦ ShortOptions rest;
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption more
                  }
              }
          }
      }
  }

data Invocation = Refused Bytes | PrintText Bytes | Run Options (List Bytes)

fn parse (options : Options) (argv : List Bytes) : Invocation =
  match argv {
    Nil ↦ Run options (Nil Bytes);
    Cons argument rest ↦
      match argument_kind argument {
        Operand ↦ with_operand argument (parse options rest);
        EndOfOptions ↦ Run options rest;
        LongOption text ↦
          match long_option text {
            LongRefused problem ↦ Refused problem;
            LongText shown ↦ PrintText shown;
            LongSwitch switch ↦ parse (switched switch options) rest
          };
        ShortOptions text ↦
          match cluster options text {
            BadLetter letter ↦
              Refused
                (bytes_concat
                  (t "invalid option -- ")
                  (ticked (list_to_bytes (Cons UInt8 letter (Nil UInt8)))));
            Switched next ↦ parse next rest
          }
      }
  }

fn with_operand (operand : Bytes) (later : Invocation) : Invocation =
  match later {
    Refused problem ↦ Refused problem;
    PrintText text ↦ PrintText text;
    Run options operands ↦ Run options (Cons Bytes operand operands)
  }
```

## Long options

A long option may be shortened to any prefix that fits one name only, so
`--show-e` is `--show-ends`. A full name always means itself: `--number` is
not ambiguous, although `--number-nonblank` starts with it. No long option
takes an argument.

The table is in the order in which GNU lists the names when a prefix is
ambiguous.

```ken
data LongAction = LongSwitch Switch | LongText Bytes | LongRefused Bytes

data LongName = MkLongName Bytes LongAction

const long_names : List LongName =
  Cons
    LongName
    (MkLongName (t "number-nonblank") (LongSwitch NumberNonblank))
    (Cons LongName (MkLongName (t "number") (LongSwitch Number))
    (Cons LongName (MkLongName (t "squeeze-blank") (LongSwitch Squeeze))
    (Cons LongName (MkLongName (t "show-nonprinting") (LongSwitch (Show True False False)))
    (Cons LongName (MkLongName (t "show-ends") (LongSwitch (Show False False True)))
    (Cons LongName (MkLongName (t "show-tabs") (LongSwitch (Show False True False)))
    (Cons LongName (MkLongName (t "show-all") (LongSwitch (Show True True True)))
    (Cons LongName (MkLongName (t "help") (LongText help_text))
    (Cons LongName (MkLongName (t "version") (LongText (t "cat (Ken examples)\n")))
    (Nil LongName)))))))))

-- `text` is the argument without its two dashes.
fn long_option (text : List UInt8) : LongAction =
  match cut_at_equals text {
    MkCut name has_value ↦
      match full_name name long_names {
        Some found ↦ chosen found has_value;
        None ↦
          match filter LongName (starts_with name) long_names {
            Nil ↦ LongRefused (bytes_concat (t "unrecognized option ") (ticked (dashed text)));
            Cons only more ↦
              match more {
                Nil ↦ chosen only has_value;
                Cons _ _ ↦
                  LongRefused
                    (joined
                      (Cons Bytes (t "option ")
                      (Cons Bytes (ticked (dashed text))
                      (Cons Bytes (t " is ambiguous; possibilities:")
                      (Cons Bytes (possibilities (Cons LongName only more))
                      (Nil Bytes))))))
              }
          }
      }
  }

fn chosen (found : LongName) (has_value : Bool) : LongAction =
  match found {
    MkLongName name action ↦
      match has_value {
        False ↦ action;
        True ↦
          LongRefused
            (joined
              (Cons Bytes (t "option ")
              (Cons Bytes (ticked (bytes_concat (t "--") name))
              (Cons Bytes (t " doesn't allow an argument")
              (Nil Bytes)))))
      }
  }

-- The name before the first `=`, and whether there is one.
data Cut = MkCut (List UInt8) Bool

fn cut_at_equals (text : List UInt8) : Cut =
  match text {
    Nil ↦ MkCut (Nil UInt8) False;
    Cons c rest ↦
      match is_byte c (61 : Int) {
        True ↦ MkCut (Nil UInt8) True;
        False ↦
          match cut_at_equals rest {
            MkCut name has_value ↦ MkCut (Cons UInt8 c name) has_value
          }
      }
  }

fn full_name (name : List UInt8) (table : List LongName) : Option LongName =
  match table {
    Nil ↦ None LongName;
    Cons (MkLongName known action) more ↦
      match after name (bytes_to_list known) {
        None ↦ full_name name more;
        Some left ↦
          match left {
            Nil ↦ Some LongName (MkLongName known action);
            Cons _ _ ↦ full_name name more
          }
      }
  }

fn starts_with (name : List UInt8) (entry : LongName) : Bool =
  match entry {
    MkLongName known _ ↦
      match after name (bytes_to_list known) {
        None ↦ False;
        Some _ ↦ True
      }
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

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ t "";
    Cons (MkLongName name _) more ↦
      bytes_concat
        (t " ")
        (bytes_concat (ticked (bytes_concat (t "--") name)) (possibilities more))
  }

fn dashed (text : List UInt8) : Bytes = bytes_concat (t "--") (list_to_bytes text)

fn ticked (text : Bytes) : Bytes = bytes_concat (t "'") (bytes_concat text (t "'"))

const help_text : Bytes =
  joined
    (Cons Bytes (t "usage: cat [OPTION]... [FILE]...\n")
    (Cons Bytes (t "Write each FILE, or standard input for - or no FILE, to standard output.\n")
    (Cons Bytes (t "\n")
    (Cons Bytes (t "  -n, --number            number every line\n")
    (Cons Bytes (t "  -b, --number-nonblank   number lines that are not blank; overrides -n\n")
    (Cons Bytes (t "  -s, --squeeze-blank     write a run of blank lines as one\n")
    (Cons Bytes (t "  -v, --show-nonprinting  show non-printing bytes, except TAB and LF\n")
    (Cons Bytes (t "  -E, --show-ends         show $ before each LF\n")
    (Cons Bytes (t "  -T, --show-tabs         show TAB as ^I\n")
    (Cons Bytes (t "  -A, --show-all          the same as -vET\n")
    (Cons Bytes (t "  -e                      the same as -vE\n")
    (Cons Bytes (t "  -t                      the same as -vT\n")
    (Cons Bytes (t "  -u                      ignored\n")
    (Cons Bytes (t "      --help              print this text\n")
    (Cons Bytes (t "      --version           print the tool's name\n")
    (Nil Bytes))))))))))))))))

fn joined (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ t "";
    Cons first more ↦ bytes_concat first (joined more)
  }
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
                  match both squeeze after_blank {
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
  list_append
    UInt8
    (six_columns
      (bytes_to_list (t "      "))
      (bytes_encode (list_char_to_string (render_decimal number))))
    (bytes_to_list (t "\t"))

-- Prepends one space per slot until the text is six octets wide.
fn six_columns (slots : List UInt8) (digits : Bytes) : List UInt8 =
  match slots {
    Nil ↦ bytes_to_list digits;
    Cons _ more ↦
      match leq_int (6 : Int) (bytes_length digits) {
        True ↦ bytes_to_list digits;
        False ↦ six_columns more (bytes_concat (t " ") digits)
      }
  }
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
      match either squeeze (counts_text numbering) {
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
    MkVisibleMode v tab ends ↦ either v (either tab ends)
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
      (cap : Cap APartial) (options : Options) (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult Unit ExitCode))
    ExitCode
    (withBuffer APartial Unit ExitCode chunk_capacity (cat_buffered cap options operands))
    (λbuffered.
      match buffered {
        Ok (ResourceBracketOk code) ↦ host_pure APartial ExitCode code;
        Ok (ResourceBracketBodyError _) ↦ host_pure APartial ExitCode (ExitCode.Failure 1);
        Ok (ResourceBracketReleaseError _) ↦
          complain (t "cannot release the read buffer") (ExitCode.Failure 1);
        Ok (ResourceBracketBodyAndReleaseError _ _) ↦
          complain (t "cannot release the read buffer") (ExitCode.Failure 1);
        Err _ ↦ complain (t "cannot allocate the read buffer") (ExitCode.Failure 1)
      })

proc cat_buffered
      (cap : Cap APartial) (options : Options) (operands : List Bytes) (buffer : BufferHandle)
    : HostIO APartial (ResourceBodyResult Unit ExitCode)
    visits [FS, Console] =
  host_bind
    APartial
    ExitCode
    (ResourceBodyResult Unit ExitCode)
    (cat_each cap buffer options beginning ExitCode.Success operands)
    (λcode.
      host_pure APartial (ResourceBodyResult Unit ExitCode) (ResourceBodyOk Unit ExitCode code))

-- `code` is Success until an operand fails.
proc cat_each
      (cap : Cap APartial)
      (buffer : BufferHandle)
      (options : Options)
      (cursor : Cursor)
      (code : ExitCode)
      (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦ cat_end cursor code;
    Cons name rest ↦
      host_bind
        APartial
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
                APartial
                (Result IOError Unit)
                ExitCode
                (report (about name why))
                (λ_. cat_each cap buffer options next (ExitCode.Failure 1) rest)
          })
  }

proc cat_operand
      (cap : Cap APartial)
      (buffer : BufferHandle)
      (options : Options)
      (name : Bytes)
      (cursor : Cursor)
    : HostIO APartial Outcome
    visits [FS, Console] =
  match is_dash name {
    True ↦ read_stdin options read_doublings cursor stdin_too_long;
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

proc cat_end (cursor : Cursor) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  match cursor {
    MkCursor _ _ held ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (put (list_to_bytes (visible_finish held)))
        (λwritten.
          match written {
            Err cause ↦ write_failed cause;
            Ok _ ↦ host_pure APartial ExitCode code
          })
  }

-- Renders one chunk, writes it and passes the cursor on.
proc emit
      (options : Options) (cursor : Cursor) (chunk : Bytes)
    : HostIO APartial (Result IOError Cursor)
    visits [Console] =
  match chunk_rendered options cursor chunk {
    MkRendered output next ↦
      host_bind
        APartial
        (Result IOError Unit)
        (Result IOError Cursor)
        (put output)
        (λwritten.
          host_pure
            APartial
            (Result IOError Cursor)
            (match written {
              Err cause ↦ Err IOError Cursor cause;
              Ok _ ↦ Ok IOError Cursor next
            }))
  }
```

## Reading a file

A file is read with `readRange` from offset 0, one 4096-octet buffer at a
time, and each chunk is written before the next is read. A read that fails
part way returns the cursor after the last chunk, so the next operand's
first line gets the right number. The body closes the file while it still
has the cursor, so a failed close loses nothing either.

```ken
-- 2^53, below readRange's bound of 2^54 reads. A file this long is refused.
const range_length : Int = 9007199254740992

-- Why a step stopped the read.
data Stop = UnreadableChunk Cursor ResourceError | UnwritableChunk IOError

proc cat_file
      (cap : Cap APartial)
      (buffer : BufferHandle)
      (options : Options)
      (path : Bytes)
      (cursor : Cursor)
    : HostIO APartial Outcome
    visits [FS, Console] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Unit Outcome))
    Outcome
    (withResource
      APartial
      Unit
      Outcome
      cap
      path
      ResourceOpenMode.ResourceRead
      (cat_open options cursor buffer))
    (λopened.
      host_pure
        APartial
        Outcome
        (match opened {
          Err (MkFileError _ _ cause) ↦ Failed cursor (io_error_text cause);
          Ok bracket ↦ bracket_outcome bracket
        }))

proc cat_open
      (options : Options)
      (cursor : Cursor)
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult Unit Outcome)
    visits [FS, Console] =
  host_bind
    APartial
    (Result (ReadRangeError Cursor Stop) (ReadRangeEnd Cursor))
    (ResourceBodyResult Unit Outcome)
    (readRange
      APartial
      Stop
      Cursor
      file
      buffer
      (0 : Int)
      range_length
      cursor
      (cat_chunk options buffer))
    (λended.
      host_bind
        APartial
        (Result ResourceError Unit)
        (ResourceBodyResult Unit Outcome)
        (release APartial file)
        (λreleased.
          host_pure
            APartial
            (ResourceBodyResult Unit Outcome)
            (ResourceBodyOk Unit Outcome (closed_outcome (ended_outcome ended) released))))

proc cat_chunk
      (options : Options)
      (buffer : BufferHandle)
      (offset : Int)
      (cursor : Cursor)
      (span : BufferSpan)
    : HostIO APartial (Result Stop Cursor)
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError Bytes)
    (Result Stop Cursor)
    (freeze APartial buffer span)
    (λfrozen.
      match frozen {
        Err e ↦
          host_pure APartial (Result Stop Cursor) (Err Stop Cursor (UnreadableChunk cursor e));
        Ok octets ↦
          host_bind
            APartial
            (Result IOError Cursor)
            (Result Stop Cursor)
            (emit options cursor octets)
            (λwritten.
              host_pure
                APartial
                (Result Stop Cursor)
                (match written {
                  Err cause ↦ Err Stop Cursor (UnwritableChunk cause);
                  Ok next ↦ Ok Stop Cursor next
                }))
      })

-- End of file is the only success. Complete or Short would mean the file has
-- 2^53 octets or more; neither is reachable below that size, and both fail
-- closed.
fn ended_outcome (ended : Result (ReadRangeError Cursor Stop) (ReadRangeEnd Cursor)) : Outcome =
  match ended {
    Ok (ReadRangeEof _ next) ↦ Written next;
    Ok (ReadRangeComplete next) ↦ Failed next too_large;
    Ok (ReadRangeShort _ next) ↦ Failed next too_large;
    Err (ReadRangeFailed _ next e) ↦ Failed next (resource_reason e);
    Err (ReadRangeStepFailed (UnreadableChunk next e)) ↦ Failed next (resource_reason e);
    Err (ReadRangeStepFailed (UnwritableChunk cause)) ↦ WriteFailed cause
  }

-- A failed close is reported only if nothing failed before it.
fn closed_outcome (outcome : Outcome) (released : Result ResourceError Unit) : Outcome =
  match released {
    Ok _ ↦ outcome;
    Err e ↦
      match outcome {
        Written next ↦ Failed next (resource_reason e);
        Failed next why ↦ Failed next why;
        WriteFailed cause ↦ WriteFailed cause;
        Lost why ↦ Lost why
      }
  }

fn bracket_outcome (bracket : ResourceBracketResult Unit Outcome) : Outcome =
  match bracket {
    ResourceBracketOk outcome ↦ outcome;
    ResourceBracketBodyError _ ↦ Lost (t "Unrecognized error");
    ResourceBracketReleaseError e ↦ Lost (resource_reason e);
    ResourceBracketBodyAndReleaseError _ e ↦ Lost (resource_reason e)
  }
```

## Reading standard input

Standard input is read up to 4096 octets at a time, and each chunk is
written before the next read. The loop is structural recursion on a closed
depth, as in `readRange`: each level runs the level below it twice, so 54
levels make at most 2^54 reads. A second `-` finds standard input at its end
and adds nothing.

```ken
proc read_stdin
      (options : Options)
      (depth : Nat)
      (cursor : Cursor)
      (next : Cursor → HostIO APartial Outcome)
    : HostIO APartial Outcome
    visits [Console] =
  match depth {
    Zero ↦
      host_bind
        APartial
        (Result IOError ReadResult)
        Outcome
        (host_console
          APartial
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin chunk_capacity))
        (λobserved.
          match observed {
            Err cause ↦ host_pure APartial Outcome (Failed cursor (io_error_text cause));
            Ok ReadResult.Eof ↦ host_pure APartial Outcome (Written cursor);
            Ok (ReadResult.Chunk chunk) ↦
              host_bind
                APartial
                (Result IOError Cursor)
                Outcome
                (emit options cursor chunk)
                (λwritten.
                  match written {
                    Err cause ↦ host_pure APartial Outcome (WriteFailed cause);
                    Ok reached ↦ next reached
                  })
          });
    Suc half ↦ read_stdin options half cursor (λreached. read_stdin options half reached next)
  }

-- Reached only after 2^54 reads.
proc stdin_too_long (cursor : Cursor) : HostIO APartial Outcome visits [Console] =
  host_pure APartial Outcome (Failed cursor too_large)

const read_doublings : Nat = mul six (Suc (Suc (Suc six)))

const six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))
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
proc print_text (text : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (put text)
    (λwritten.
      match written {
        Err cause ↦ write_failed cause;
        Ok _ ↦ host_pure APartial ExitCode ExitCode.Success
      })

-- Writes `output` to stdout. Nothing is written for an empty output.
proc put (output : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure APartial (Result IOError Unit) (Ok IOError Unit MkUnit);
    False ↦ host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout output)
  }

proc write_failed (cause : IOError) : HostIO APartial ExitCode visits [Console] =
  match is_broken_pipe cause {
    True ↦ host_pure APartial ExitCode (ExitCode.Failure 1);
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
proc report (message : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (bytes_concat (t "cat: ") (bytes_concat message (t "\n"))))

-- Writes one line to stderr and exits with `code`, whether or not the line
-- could be written.
proc complain (message : Bytes) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure APartial ExitCode code)

const too_large : Bytes = t "File too large"

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match failure {
    ResourceError.ResourceHostIO cause ↦ io_error_text cause;
    ResourceError.ReleaseFailed _ _ cause ↦ io_error_text cause;
    ResourceError.Closed ↦ t "Unrecognized error";
    ResourceError.MalformedResource ↦ t "Unrecognized error";
    ResourceError.RightNotHeld _ _ ↦ t "Unrecognized error";
    ResourceError.ResourceKindMismatch _ _ ↦ t "Unrecognized error";
    ResourceError.BufferLimit ↦ t "Unrecognized error";
    ResourceError.AllocationFailed ↦ t "Unrecognized error";
    ResourceError.InvalidOffset ↦ t "Unrecognized error";
    ResourceError.InvalidBounds ↦ t "Unrecognized error";
    ResourceError.NoProgress ↦ t "Unrecognized error";
    ResourceError.MappingLimit ↦ t "Unrecognized error"
  }

fn either (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ True;
    False ↦ b
  }

fn both (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ b;
    False ↦ False
  }

fn is_newline (x : UInt8) : Bool = is_byte x (10 : Int)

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
- **Files outside the working directory.** Ken's host opens files only
  under the directory the tool was started in. An absolute path, a path with
  `..` and any symbolic link print `Capability denied`. GNU reads them; for a
  link to itself it prints `Too many levels of symbolic links`.
- **Named pipes.** `readRange` reads at an offset, which a pipe refuses:
  `cat: p: Illegal seek`. GNU reads the pipe. Standard input may be a pipe.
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
- **Sizes out of reach.** A file of 2^53 octets or more prints
  `File too large`, and `render_decimal` is specified for numbers below
  10^16. Neither can be tested.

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

## Authoring findings

- **No option parser in the catalog.** Clusters, `--`, prefixes of long
  names and GNU's four refusal messages are written here. `mkdir`, `sleep`,
  `timeout`, `basename` and `dirname` each hold a smaller version of the same
  code. A catalog package over a table of names would serve all of them.
- **No multi-line string literal.** A string may not contain a line break,
  so the help text is a list of lines joined at run time.
- **Two read loops.** `readRange` works on files only. The Console read has
  no matching loop in the catalog, so `read_stdin` repeats its doubling
  recursion, as `sort` does.
- **`readRange` now returns its state on failure.** An earlier version of
  this tool had to restart from the state the file began with. `-n` would
  have shown that at once as a wrong line number.
- **One octet at a time is slow, and the law that allows more is there.**
  Sending every octet through its own `visible_step` doubled the time of
  `-A`. `visible_chunked` is the reason the whole chunk may be sent at once.
- **The native build refuses it.** `ken native-build` stops with E0079 in
  `cat_each`: `read_stdin requires a host-lowered closure at formal
  parameter 4`. That parameter is the continuation of the doubling
  recursion. The tool runs in the interpreter and makes no native claim.
