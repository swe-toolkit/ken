# `pr`: split text into pages

`pr` writes text files as pages with a header, as GNU `pr` 9.7 does for one column
of text with `LC_ALL=C` and the zone UTC:

```sh
ken run examples/pr/pr.ken.md -- [+FIRST[:LAST]] [OPTION]... [FILE]...
```

| Option | Effect |
|---|---|
| `+FIRST[:LAST]`, `--pages=FIRST[:LAST]` | write only these pages |
| `-d`, `--double-space` | write a blank line after each line |
| `-F`, `-f`, `--form-feed` | end a page with a form feed, not with blank lines |
| `-h TITLE`, `--header=TITLE` | put TITLE in the header in place of the file's name |
| `-l LINES`, `--length=LINES` | the length of a page, 66 without this option |
| `-n[SEP][DIGITS]`, `--number-lines[=[SEP][DIGITS]]` | number the lines, in DIGITS places (5) and then SEP (a tab) |
| `-N NUMBER`, `--first-line-number=NUMBER` | give this number to the first line that is written |
| `-o MARGIN`, `--indent=MARGIN` | start each line with so many spaces |
| `-r`, `--no-file-warnings` | do not say which files cannot be opened |
| `-t`, `--omit-header` | write no header and no blank lines around a page, but keep form feeds |
| `-T`, `--omit-pagination` | as `-t`, and leave out form feeds |
| `--help`, `--version` | print this tool's text and exit |

With no FILE, or where FILE is `-`, it reads standard input. A file is read and
written a piece at a time, so it need not fit in memory, and neither need a line.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Numbers in arguments](#numbers-in-arguments)
4. [The pages to write](#the-pages-to-write)
5. [The layout of a page](#the-layout-of-a-page)
6. [Pieces of text](#pieces-of-text)
7. [Where the text stands](#where-the-text-stands)
8. [Line numbers](#line-numbers)
9. [The header](#the-header)
10. [The time in the header](#the-time-in-the-header)
11. [The files in turn](#the-files-in-turn)
12. [Reading and writing](#reading-and-writing)
13. [Messages](#messages)
14. [Exit codes](#exit-codes)
15. [Divergences from GNU](#divergences-from-gnu)
16. [Time and memory](#time-and-memory)
17. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it.

All arguments are read before the first file is opened, so a wrong one leaves
nothing written.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Arguments (process_arguments)

import Capability.Process.Environment (environment_value, process_environment)

import Capability.Process.Exit (host_bind, host_clock, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Refusal,
    ValueMayFollow,
    ValueMustFollow,
    ValueRule,
    Valueless,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (Report,
    RunEnds,
    Sent,
    StillOpen,
    complain,
    finish,
    finish_early,
    losses_never_end,
    no_report,
    put_piece,
    report_failure,
    stop,
    warn)

import Capability.System.Buffer (BufferHandle)

import Capability.System.ErrorText (io_error_text, resource_error_text)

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
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resourceMetadata,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Capability.Time.WallClock (wall_now)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or)

import Data.Binary.BytesJoin (around, bytes_join, one_octet)

import Data.Collections.Derived (reverse)

import Data.Filesystem.Metadata (metadata_modified)

import Data.Sums.Combinators (is_some)

import Data.Text.CountText (Counted, MkCounted, MkSigned, leading_count, signed_count)

import Data.Text.Digits (starts_with_digit)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Time.CivilDate (utc_clock, utc_clock_text, utc_date, utc_date_text, utc_from_unix)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console, Clock] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match read_arguments (process_arguments input) {
        Err ending ↦ finish_early ReadOnly b"pr" ending;
        Ok options ↦
          match unknown_zone options (environment_value b"TZ" (process_environment input)) {
            Some problem ↦ stop ReadOnly b"pr" problem;
            None ↦
              run
                cap
                options
                (is_some
                  Bytes
                  (environment_value b"POSIXLY_CORRECT" (process_environment input)))
          }
      }
  }
```

## Options

Options and `+FIRST` may stand before, between and after the FILEs, until `--`,
whatever `POSIXLY_CORRECT` says. Letters may share an argument, as in `-tn5`. `-h`,
`-l`, `-N` and `-o` take the rest of their argument or the next one, and `-n` takes
only the rest of its own. Where an option is given twice, the last one counts, but
`-n` without a separator or a width keeps the earlier one.

`-1` is accepted, once, since one column is what the tool writes. Every other
option of GNU is refused by its name.

The arguments are read in order, and the first one that is refused is reported.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several, and every name that GNU knows is there. So a start never means
something here that it does not mean to GNU.

**A page range is an operand to the reader.** It gives `+2` to the tool as it
gives a FILE, and does not say whether `--` came before. Behind `--` it is a
FILE. So `read_arguments` looks for that `--` first: what stands before it can
be read by itself. In `pr -h -- f` it cannot, since `-h` lacks its value. There
`--` is the title, and the search goes on.

```ken
-- The length of a page; for `-t` and `-T`, whether a form feed is kept; `-d`; `-F`.
data Look = MkLook Int (Option Bool) Bool Bool

-- `-n` with its separator and width; `-N`; `-o`; `-h`.
data Marks = MkMarks (Option Numbering) (Option Int) Int (Option Bytes)

data Numbering = MkNumbering Bytes Int

-- The first page to write, and the last.
data Range = MkRange Int (Option Int)

-- `-r`, and whether `-1` was given.
data Switches = MkSwitches Bool Bool

-- The FILEs stand in reverse.
data Options = MkOptions Look Marks (Option Range) Switches (List Bytes)

const no_options : Options =
  MkOptions
    (MkLook 66 (None Bool) False False)
    (MkMarks (None Numbering) (None Int) 0 (None Bytes))
    (None Range)
    (MkSwitches False False)
    (Nil Bytes)

data Switch = DoubleSwitch | FeedSwitch | QuietSwitch | PlainSwitch | NoFeedSwitch

data Need = ForPages | ForLength | ForTitle | ForNumber | ForMargin

-- The tool's own name for each option. `Unsupported` holds what the message shows.
data Meaning =
  Sets Switch
  | Takes Need
  | Numbers
  | OneColumn
  | Unsupported Bytes
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--pages"
      (ValueMustFollow b"FIRST[:LAST]")
      b"write only these pages, as +FIRST[:LAST] does"
      (Takes ForPages))
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Cons UInt8 (letter '1' Proved) (Nil UInt8))
        (Nil Bytes)
        Valueless
        (Nil Bytes)
        OneColumn)
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '0' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-0")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '2' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-2")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '3' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-3")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '4' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-4")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '5' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-5")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '6' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-6")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '7' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-7")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '8' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-8")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '9' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-9")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--columns" (Nil Bytes))
        (ValueMustFollow b"")
        b"--columns")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'a' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-a")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--across" (Nil Bytes)) Valueless b"--across")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'c' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-c")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--show-control-chars" (Nil Bytes))
        Valueless
        b"--show-control-chars")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'd'
        Proved
        b"--double-space"
        Valueless
        b"write a blank line after each line"
        (Sets DoubleSwitch))
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'D' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-D")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--date-format" (Nil Bytes))
        (ValueMustFollow b"")
        b"--date-format")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'e' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-e")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--expand-tabs" (Nil Bytes))
        (ValueMayFollow b"")
        b"--expand-tabs")
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Cons UInt8 (letter 'F' Proved) (Cons UInt8 (letter 'f' Proved) (Nil UInt8)))
        (Cons Bytes b"--form-feed" (Nil Bytes))
        Valueless
        (Cons Bytes b"end a page with a form feed, not with blank lines" (Nil Bytes))
        (Sets FeedSwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'h'
        Proved
        b"--header"
        (ValueMustFollow b"TITLE")
        b"put TITLE in the header, not the file's name"
        (Takes ForTitle))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'i' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-i")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--output-tabs" (Nil Bytes))
        (ValueMayFollow b"")
        b"--output-tabs")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'J' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-J")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--join-lines" (Nil Bytes)) Valueless b"--join-lines")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'l'
        Proved
        b"--length"
        (ValueMustFollow b"LINES")
        b"the length of a page (66)"
        (Takes ForLength))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'm' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-m")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--merge" (Nil Bytes)) Valueless b"--merge")
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Cons UInt8 (letter 'n' Proved) (Nil UInt8))
        (Cons Bytes b"--number-lines" (Nil Bytes))
        (ValueMayFollow b"[SEP][DIGITS]")
        (Cons Bytes b"number the lines, in DIGITS places (5) and then SEP"
        (Cons Bytes b"(a tab)"
        (Nil Bytes)))
        Numbers)
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'N'
        Proved
        b"--first-line-number"
        (ValueMustFollow b"NUMBER")
        b"give NUMBER to the first line that is written"
        (Takes ForNumber))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'o'
        Proved
        b"--indent"
        (ValueMustFollow b"MARGIN")
        b"start each line with so many spaces"
        (Takes ForMargin))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'r'
        Proved
        b"--no-file-warnings"
        Valueless
        b"do not say which files cannot be opened"
        (Sets QuietSwitch))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 's' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-s")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--separator" (Nil Bytes))
        (ValueMayFollow b"")
        b"--separator")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'S' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-S")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--sep-string" (Nil Bytes))
        (ValueMayFollow b"")
        b"--sep-string")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        't'
        Proved
        b"--omit-header"
        Valueless
        b"write no header and no blank lines around a page"
        (Sets PlainSwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'T'
        Proved
        b"--omit-pagination"
        Valueless
        b"as -t, and leave out form feeds"
        (Sets NoFeedSwitch))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'v' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-v")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--show-nonprinting" (Nil Bytes))
        Valueless
        b"--show-nonprinting")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'w' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-w")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--width" (Nil Bytes)) (ValueMustFollow b"") b"--width")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'W' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-W")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--page-width" (Nil Bytes))
        (ValueMustFollow b"")
        b"--page-width")
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning)))))))))))))))))))))))))))))))))))))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: pr [+FIRST[:LAST]] [OPTION]... [FILE]...\n"
    (Cons
      Bytes
      b"Write each FILE, or standard input for - or no FILE, as pages with a header.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))

-- The arguments before a `--` or before the end, and those after it.
data Part = MkPart (List Bytes) (List Bytes)

fn read_arguments (argv : List Bytes) : Result Ending Options =
  first_that_reads (parts (Nil Bytes) argv)

-- `before` holds the arguments that were passed, the last one first.
fn parts (before : List Bytes) (argv : List Bytes) : List Part =
  match argv {
    Nil ↦ Cons Part (MkPart (reverse Bytes before) argv) (Nil Part);
    Cons first rest ↦
      match first {
        b"--" ↦
          Cons Part (MkPart (reverse Bytes before) rest) (parts (Cons Bytes first before) rest);
        _ ↦ parts (Cons Bytes first before) rest
      }
  }

-- The last part has all arguments, so its refusal is the one to report.
fn first_that_reads (candidates : List Part) : Result Ending Options =
  match candidates {
    -- Not reached: there is always a last part.
    Nil ↦ Ok Ending Options no_options;
    Cons part others ↦
      match part {
        MkPart before files ↦
          match read_options before {
            Ok seen ↦ Ok Ending Options (with_files seen files);
            Err ending ↦
              match others {
                Nil ↦ Err Ending Options ending;
                Cons _ _ ↦ first_that_reads others
              }
          }
      }
  }

fn read_options (argv : List Bytes) : Result Ending Options =
  read_described Meaning Options b"pr" options False after_argument no_options argv

fn after_argument (seen : Options) (chosen : Chosen Meaning) : Result Ending Options =
  match chosen {
    ChosenOperand argument ↦ pages_or_file seen argument;
    ChosenOption meaning value ↦
      match meaning {
        Sets switch ↦ Ok Ending Options (with_switch switch seen);
        Takes need ↦
          match value {
            Some text ↦ supply need seen text;
            -- Not reached: these options come with a value, by their rule.
            None ↦ Ok Ending Options seen
          };
        Numbers ↦ read_numbering seen value;
        OneColumn ↦
          match one_column_given seen {
            True ↦ not_supported b"-1";
            False ↦ Ok Ending Options (with_one_column seen)
          };
        Unsupported shown ↦ not_supported shown;
        PrintsHelp ↦ Err Ending Options (OwnText help_text);
        PrintsVersion ↦ Err Ending Options (OwnText b"pr (Ken examples)\n")
      }
  }

fn not_supported (shown : Bytes) : Result Ending Options =
  refusal (around b"option " shown b" is not supported")

fn refusal (problem : Bytes) : Result Ending Options = Err Ending Options (Refusal problem)
```

These functions put one more thing into the options.

```ken
fn with_switch (switch : Switch) (seen : Options) : Options =
  match switch {
    DoubleSwitch ↦ with_look seen (look_double (look_of seen));
    FeedSwitch ↦ with_look seen (look_feed (look_of seen));
    PlainSwitch ↦ with_look seen (look_plain True (look_of seen));
    NoFeedSwitch ↦ with_look seen (look_plain False (look_of seen));
    QuietSwitch ↦ with_quiet seen
  }

fn look_of (seen : Options) : Look =
  match seen {
    MkOptions look _ _ _ _ ↦ look
  }

fn with_look (seen : Options) (look : Look) : Options =
  match seen {
    MkOptions _ marks range switches files ↦ MkOptions look marks range switches files
  }

fn look_length (length : Int) (look : Look) : Look =
  match look {
    MkLook _ plain double feed ↦ MkLook length plain double feed
  }

fn look_plain (keeps_feeds : Bool) (look : Look) : Look =
  match look {
    MkLook length _ double feed ↦ MkLook length (Some Bool keeps_feeds) double feed
  }

fn look_double (look : Look) : Look =
  match look {
    MkLook length plain _ feed ↦ MkLook length plain True feed
  }

fn look_feed (look : Look) : Look =
  match look {
    MkLook length plain double _ ↦ MkLook length plain double True
  }

fn marks_of (seen : Options) : Marks =
  match seen {
    MkOptions _ marks _ _ _ ↦ marks
  }

fn with_marks (seen : Options) (marks : Marks) : Options =
  match seen {
    MkOptions look _ range switches files ↦ MkOptions look marks range switches files
  }

fn marks_numbering (numbering : Numbering) (marks : Marks) : Marks =
  match marks {
    MkMarks _ number margin title ↦ MkMarks (Some Numbering numbering) number margin title
  }

fn marks_number (number : Int) (marks : Marks) : Marks =
  match marks {
    MkMarks numbering _ margin title ↦ MkMarks numbering (Some Int number) margin title
  }

fn marks_margin (margin : Int) (marks : Marks) : Marks =
  match marks {
    MkMarks numbering number _ title ↦ MkMarks numbering number margin title
  }

fn marks_title (title : Bytes) (marks : Marks) : Marks =
  match marks {
    MkMarks numbering number margin _ ↦ MkMarks numbering number margin (Some Bytes title)
  }

fn with_range (seen : Options) (range : Range) : Options =
  match seen {
    MkOptions look marks _ switches files ↦
      MkOptions look marks (Some Range range) switches files
  }

fn with_quiet (seen : Options) : Options =
  match seen {
    MkOptions look marks range (MkSwitches _ column) files ↦
      MkOptions look marks range (MkSwitches True column) files
  }

fn with_one_column (seen : Options) : Options =
  match seen {
    MkOptions look marks range (MkSwitches quiet _) files ↦
      MkOptions look marks range (MkSwitches quiet True) files
  }

fn one_column_given (seen : Options) : Bool =
  match seen {
    MkOptions _ _ _ (MkSwitches _ column) _ ↦ column
  }

fn with_file (seen : Options) (file : Bytes) : Options =
  match seen {
    MkOptions look marks range switches files ↦
      MkOptions look marks range switches (Cons Bytes file files)
  }

fn with_files (seen : Options) (files : List Bytes) : Options =
  match files {
    Nil ↦ seen;
    Cons file more ↦ with_files (with_file seen file) more
  }
```

## Numbers in arguments

`Data.Text.CountText` reads the numbers: blanks and a sign may stand before the
digits, and nothing after them. The size is not limited when it is read, so that
a number that is too large is told from one that is none. LINES is at least 1,
MARGIN at least 0, and none of the three is more than 2147483647.

`-n` takes its first octet as SEP, unless that is a digit. What follows is DIGITS.
Only the long name can come with an empty value, and GNU refuses that.

```ken
fn whole_number (text : Bytes) : Option Int =
  match signed_count text {
    None ↦ None Int;
    Some (MkSigned _ number) ↦ Some Int number
  }

const largest : Int = 2147483647

const least_number : Int = sub_int 0 2147483648

fn supply (need : Need) (seen : Options) (value : Bytes) : Result Ending Options =
  match need {
    ForPages ↦
      match read_range b"--pages" (bytes_to_list value) {
        Pages range ↦ Ok Ending Options (with_range seen range);
        WrongPages problem ↦ refusal problem;
        NoPages ↦ refusal (around b"invalid page range '" value b"'")
      };
    ForTitle ↦ Ok Ending Options (with_marks seen (marks_title value (marks_of seen)));
    ForLength ↦
      match whole_number value {
        None ↦ wrong_length value b"";
        Some lines ↦
          match leq_int 1 lines {
            False ↦ wrong_length value b": Numerical result out of range";
            True ↦
              match leq_int lines largest {
                False ↦ wrong_length value too_large;
                True ↦ Ok Ending Options (with_look seen (look_length lines (look_of seen)))
              }
          }
      };
    ForMargin ↦
      match limited b"'-o MARGIN' invalid line offset: " 0 value {
        Err problem ↦ refusal problem;
        Ok margin ↦ Ok Ending Options (with_marks seen (marks_margin margin (marks_of seen)))
      };
    ForNumber ↦
      match limited b"'-N NUMBER' invalid starting line number: " least_number value {
        Err problem ↦ refusal problem;
        Ok number ↦ Ok Ending Options (with_marks seen (marks_number number (marks_of seen)))
      }
  }

fn limited (what : Bytes) (least : Int) (value : Bytes) : Result Bytes Int =
  match whole_number value {
    None ↦ Err Bytes Int (bytes_concat what (quote_operand_bytes value));
    Some number ↦
      match bool_and (leq_int least number) (leq_int number largest) {
        True ↦ Ok Bytes Int number;
        False ↦
          Err Bytes Int (bytes_concat what (bytes_concat (quote_operand_bytes value) too_large))
      }
  }

fn wrong_length (value : Bytes) (why : Bytes) : Result Ending Options =
  refusal
    (bytes_concat
      b"'-l PAGE_LENGTH' invalid number of lines: "
      (bytes_concat (quote_operand_bytes value) why))

const too_large : Bytes = b": Value too large for defined data type"

fn read_numbering (seen : Options) (value : Option Bytes) : Result Ending Options =
  match numbering_of (marks_of seen) {
    MkNumbering separator width ↦
      match value {
        None ↦ numbered seen separator width;
        Some text ↦
          match bytes_to_list text {
            Nil ↦ Err Ending Options (misuse b"pr" b"'-n': Invalid argument: ''");
            Cons first more ↦
              match starts_with_digit (Cons UInt8 first more) {
                True ↦ read_width seen separator text;
                False ↦
                  match more {
                    Nil ↦ numbered seen (one_octet first) width;
                    Cons _ _ ↦ read_width seen (one_octet first) (list_to_bytes more)
                  }
              }
          }
      }
  }

fn read_width (seen : Options) (separator : Bytes) (digits : Bytes) : Result Ending Options =
  match whole_number digits {
    None ↦ wrong_width digits b"";
    Some width ↦
      match leq_int 1 width {
        False ↦ wrong_width digits b"";
        True ↦
          match leq_int width largest {
            False ↦ wrong_width digits too_large;
            True ↦ numbered seen separator width
          }
      }
  }

fn wrong_width (digits : Bytes) (why : Bytes) : Result Ending Options =
  Err
    Ending
    Options
    (misuse
      b"pr"
      (bytes_concat
        b"'-n' extra characters or invalid number in the argument: "
        (bytes_concat (quote_operand_bytes digits) why)))

fn numbered (seen : Options) (separator : Bytes) (width : Int) : Result Ending Options =
  Ok
    Ending
    Options
    (with_marks seen (marks_numbering (MkNumbering separator width) (marks_of seen)))

-- What `-n` alone means after the options so far.
fn numbering_of (marks : Marks) : Numbering =
  match marks {
    MkMarks numbering _ _ _ ↦
      match numbering {
        None ↦ MkNumbering b"\t" 5;
        Some earlier ↦ earlier
      }
  }
```

## The pages to write

An argument that starts with `+` is a range of pages, if there was none before it.
It is refused if it holds no number where one is due. But if its first number is 0,
or has something else than `:` after it, or if LAST is less than FIRST, the argument
is taken as the name of a file, as by GNU. So `pr +3:2 f` says that there is no file
`+3:2`, and goes on with `f`.

`--pages` takes the same texts, but of several the last one counts, and what would
name a file is refused. The number of a page has no limit but 2^64 - 1.

```ken
-- What a text says of the pages: a range, nothing that is one, or a mistake with its
-- message.
data PagesRead = Pages Range | NoPages | WrongPages Bytes

fn pages_or_file (seen : Options) (argument : Bytes) : Result Ending Options =
  let file : Result Ending Options =
    Ok Ending Options (with_file seen argument)
  in
    match bytes_to_list argument {
      Nil ↦ file;
      Cons first text ↦
        match first {
          43 ↦
            match range_given seen {
              True ↦ file;
              False ↦
                match read_range b"+" text {
                  Pages range ↦ Ok Ending Options (with_range seen range);
                  NoPages ↦ file;
                  WrongPages problem ↦ refusal problem
                }
            };
          _ ↦ file
        }
    }

-- `what` is the name of the option in the messages.
fn read_range (what : Bytes) (text : List UInt8) : PagesRead =
  match leading_count text {
    None ↦ wrong_pages b"invalid " what text b"";
    Some (MkCounted first rest) ↦
      match rest {
        Nil ↦ from_page what text first;
        Cons mark last ↦
          match largest_page_exceeded first {
            True ↦ wrong_pages b"invalid suffix in " what text b"";
            False ↦
              match mark {
                58 ↦
                  match first {
                    0 ↦ NoPages;
                    _ ↦ to_page what text first (leading_count last)
                  };
                _ ↦ NoPages
              }
          }
      }
  }

fn from_page (what : Bytes) (text : List UInt8) (first : Int) : PagesRead =
  match largest_page_exceeded first {
    True ↦ wrong_pages b"" what text b" too large";
    False ↦
      match first {
        0 ↦ NoPages;
        _ ↦ Pages (MkRange first (None Int))
      }
  }

fn to_page
      (what : Bytes) (text : List UInt8) (first : Int) (found : Option Counted)
    : PagesRead =
  match found {
    None ↦ wrong_pages b"invalid " what text b"";
    Some (MkCounted last rest) ↦
      match rest {
        Cons _ _ ↦ wrong_pages b"invalid suffix in " what text b"";
        Nil ↦
          match largest_page_exceeded last {
            True ↦ wrong_pages b"" what text b" too large";
            False ↦
              match leq_int first last {
                False ↦ NoPages;
                True ↦ Pages (MkRange first (Some Int last))
              }
          }
      }
  }

fn range_given (seen : Options) : Bool =
  match seen {
    MkOptions _ _ range _ _ ↦ is_some Range range
  }

fn largest_page_exceeded (page : Int) : Bool = bool_not (leq_int page 18446744073709551615)

fn wrong_pages (before : Bytes) (what : Bytes) (text : List UInt8) (after : Bytes) : PagesRead =
  WrongPages
    (bytes_concat
      (around before what b" argument ")
      (bytes_concat (around b"'" (list_to_bytes text) b"'") after))
```

## The layout of a page

A page has five lines before its text and five after it. On a page of 10 lines or
less there is no room for them. It is written as with `-t`, and so it keeps its form
feeds, even with `-T`.

With `-d` a page holds half as many lines, and at least one.

```ken
-- How many lines of text a page holds; how many lines each of them takes; whether
-- there is a header, or else whether form feeds are kept; whether `-F` was given.
data Layout = MkLayout Int Int Frame

data Frame = Headed Bool | Plain Bool

fn layout_of (look : Look) : Layout =
  match look {
    MkLook length plain double feed ↦
      match leq_int length 10 {
        True ↦ spaced double length (Plain True);
        False ↦
          match plain {
            Some keeps_feeds ↦ spaced double length (Plain keeps_feeds);
            None ↦ spaced double (sub_int length 10) (Headed feed)
          }
      }
  }

fn spaced (double : Bool) (room : Int) (frame : Frame) : Layout =
  match double {
    False ↦ MkLayout room 1 frame;
    True ↦
      match leq_int room 1 {
        True ↦ MkLayout 1 2 frame;
        False ↦ MkLayout (div_int room 2) 2 frame
      }
  }
```

## Pieces of text

Four octets mean something: a newline, a form feed, a backspace and a tab. The tab
matters only for the backspace. So a chunk of input is cut into pieces, and the text
between them is written as it stands.

```ken
data Piece = Text Bytes | NewLine | FormFeed | Backspace

fn pieces (chunk : Bytes) : List Piece = cut chunk (bytes_to_list chunk) 0 0

-- `start` is where the text before `at` began, and `octets` stand from `at` on.
fn cut (chunk : Bytes) (octets : List UInt8) (start : Int) (at : Int) : List Piece =
  match octets {
    Nil ↦ text_before chunk start at (Nil Piece);
    Cons octet more ↦
      match octet {
        10 ↦ cut_at chunk start at NewLine (cut chunk more (add_int at 1) (add_int at 1));
        12 ↦ cut_at chunk start at FormFeed (cut chunk more (add_int at 1) (add_int at 1));
        8 ↦ cut_at chunk start at Backspace (cut chunk more (add_int at 1) (add_int at 1));
        _ ↦ cut chunk more start (add_int at 1)
      }
  }

fn cut_at
      (chunk : Bytes) (start : Int) (at : Int) (mark : Piece) (later : List Piece)
    : List Piece =
  text_before chunk start at (Cons Piece mark later)

fn text_before (chunk : Bytes) (start : Int) (at : Int) (later : List Piece) : List Piece =
  match eq_int start at {
    True ↦ later;
    False ↦
      match bytes_slice chunk start (sub_int at start) {
        None ↦ later;
        Some text ↦ Cons Piece (Text text) later
      }
  }
```

A backspace is written only if the column before it is not 0, counted from the start
of the text. A printable octet moves the column on by one, a tab moves it to the next
multiple of 8, and a control character or an octet over 126 does not move it.

```ken
fn column_after (column : Int) (text : Bytes) : Int = columns column (bytes_to_list text)

fn columns (column : Int) (text : List UInt8) : Int =
  match text {
    Nil ↦ column;
    Cons octet more ↦
      match octet {
        9 ↦ columns (mul_int (add_int (div_int column 8) 1) 8) more;
        _ ↦
          match is_printable octet {
            True ↦ columns (add_int column 1) more;
            False ↦ columns column more
          }
      }
  }

fn is_printable (octet : UInt8) : Bool =
  bool_and (leq_int 32 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 126)
```

## Where the text stands

`Place` says where the reading stands between two pieces. A page is opened only by a
piece that belongs on it, so nothing is written after the last one, and an empty file
has no page.

A form feed ends its page. One newline directly after it is dropped. After a page
that ended because it was full, one form feed is dropped, since the page has ended
already.

```ken
data Place = Between Gap | AtLine Int | InLine Int Int Bytes

-- How the page before ended, or that there was none.
data Gap = NoGap | AfterFeed | AfterFullPage

-- `AtLine n`: a page is open, and n lines stand on it. `InLine n column text`: the
-- next line has begun, and `column` is where its last piece, `text`, began.
--
-- With the place go the number of the last page opened and that of the next line.
data Spot = MkSpot Place Int Int

const at_the_start : Spot = MkSpot (Between NoGap) 0 1

-- What stays the same while one file is read: the layout, the pages, `-n`, `-N`, the
-- margin, and the header up to the page number.
data Sheet = MkSheet Layout Range (Option Numbering) (Option Int) Bytes Heading

-- The output for some pieces, and either where the text stands after them, or the
-- pieces that are left after the last page to write.
data Paged = Going Bytes Spot | Finished Bytes (List Piece)

fn page_pieces (sheet : Sheet) (spot : Spot) (written : Bytes) (text : List Piece) : Paged =
  match text {
    Nil ↦ Going written spot;
    Cons piece more ↦
      match step sheet spot piece {
        None ↦ Finished written text;
        Some (MkPrinted output next) ↦ page_pieces sheet next (bytes_concat written output) more
      }
  }

data Printed = MkPrinted Bytes Spot

-- `None` if the piece belongs on a page after the last one to write.
fn step (sheet : Sheet) (spot : Spot) (piece : Piece) : Option Printed =
  match spot {
    MkSpot place page number ↦
      match place {
        AtLine lines ↦ Some Printed (on_page sheet page number place piece);
        InLine lines column text ↦ Some Printed (on_page sheet page number place piece);
        Between gap ↦
          match bool_and (is_last sheet page) (bool_not (is_dropped_newline gap piece)) {
            True ↦ None Printed;
            False ↦
              match dropped gap piece {
                Some next ↦ Some Printed (MkPrinted b"" (MkSpot (Between next) page number));
                None ↦ Some Printed (open_page sheet (add_int page 1) number piece)
              }
          }
      }
  }

fn is_dropped_newline (gap : Gap) (piece : Piece) : Bool =
  match gap {
    NoGap ↦ False;
    AfterFullPage ↦ False;
    AfterFeed ↦ is_newline piece
  }

fn is_newline (piece : Piece) : Bool =
  match piece {
    NewLine ↦ True;
    Text _ ↦ False;
    FormFeed ↦ False;
    Backspace ↦ False
  }

-- The gap after a piece that belongs on no page, or `None`.
fn dropped (gap : Gap) (piece : Piece) : Option Gap =
  match gap {
    NoGap ↦ None Gap;
    AfterFeed ↦
      match is_newline piece {
        True ↦ Some Gap NoGap;
        False ↦ None Gap
      };
    AfterFullPage ↦
      match piece {
        FormFeed ↦ Some Gap AfterFeed;
        NewLine ↦ None Gap;
        Text _ ↦ None Gap;
        Backspace ↦ None Gap
      }
  }

fn is_last (sheet : Sheet) (page : Int) : Bool =
  match sheet {
    MkSheet _ (MkRange _ last) _ _ _ _ ↦
      match last {
        None ↦ False;
        Some final ↦ leq_int final page
      }
  }

-- Whether the page is written, and not passed over.
fn is_shown (sheet : Sheet) (page : Int) : Bool =
  match sheet {
    MkSheet _ (MkRange first _) _ _ _ _ ↦ leq_int first page
  }

fn if_shown (sheet : Sheet) (page : Int) (output : Bytes) : Bytes =
  match is_shown sheet page {
    True ↦ output;
    False ↦ b""
  }

fn open_page (sheet : Sheet) (page : Int) (number : Int) (piece : Piece) : Printed =
  match on_page sheet page (number_on_opening sheet page number) (AtLine 0) piece {
    MkPrinted output next ↦
      MkPrinted (bytes_concat (if_shown sheet page (header_of sheet page)) output) next
  }

fn on_page
      (sheet : Sheet) (page : Int) (number : Int) (place : Place) (piece : Piece)
    : Printed =
  match place {
    Between _ ↦ MkPrinted b"" (MkSpot place page number);
    AtLine lines ↦
      match piece {
        NewLine ↦
          line_ended sheet page number lines (bytes_concat (line_start sheet number) b"\n");
        FormFeed ↦ page_ended sheet page number b"" lines True;
        Backspace ↦
          MkPrinted
            (if_shown sheet page (line_start sheet number))
            (MkSpot (InLine lines 0 b"") page number);
        Text text ↦
          MkPrinted
            (if_shown sheet page (bytes_concat (line_start sheet number) text))
            (MkSpot (InLine lines 0 text) page number)
      };
    InLine lines column before ↦
      match piece {
        NewLine ↦ line_ended sheet page number lines b"\n";
        FormFeed ↦ page_ended sheet page (add_int number 1) b"\n" (add_int lines 1) False;
        Text text ↦
          MkPrinted
            (if_shown sheet page text)
            (MkSpot (InLine lines (column_after column before) text) page number);
        Backspace ↦
          let reached : Int =
            column_after column before
          in
            match leq_int 1 reached {
              False ↦ MkPrinted b"" (MkSpot (InLine lines 0 b"") page number);
              True ↦
                MkPrinted
                  (if_shown sheet page b"\x08")
                  (MkSpot (InLine lines (sub_int reached 1) b"") page number)
            }
      }
  }
```

A newline ends a line, and with `-d` it also writes the blank line. The last
line that a page has room for ends the page too.

```ken
fn line_ended
      (sheet : Sheet) (page : Int) (number : Int) (lines : Int) (ending : Bytes)
    : Printed =
  match sheet {
    MkSheet (MkLayout room each frame) _ _ _ _ _ ↦
      let
        output : Bytes = bytes_concat ending (blank_lines (sub_int each 1));
        now : Int = add_int lines 1
      in
        match leq_int room now {
          False ↦
            MkPrinted
              (if_shown sheet page output)
              (MkSpot (AtLine now) page (add_int number 1));
          True ↦
            MkPrinted
              (if_shown sheet page (bytes_concat output (full_page_end room each frame)))
              (MkSpot (Between AfterFullPage) page (add_int number 1))
        }
  }

fn full_page_end (room : Int) (each : Int) (frame : Frame) : Bytes =
  match frame {
    Plain _ ↦ b"";
    Headed feed ↦
      match feed {
        True ↦ b"\x0c";
        False ↦ blank_lines 5
      }
  }

-- A form feed ends the page. `ended_by_newline` says how its last line ended.
fn page_ended
      (sheet : Sheet)
      (page : Int)
      (number : Int)
      (before : Bytes)
      (lines : Int)
      (ended_by_newline : Bool)
    : Printed =
  match sheet {
    MkSheet (MkLayout room each frame) _ _ _ _ _ ↦
      MkPrinted
        (if_shown
          sheet
          page
          (bytes_concat
            before
            (match frame {
              Headed feed ↦ short_page_end room each feed lines ended_by_newline;
              Plain keeps_feeds ↦
                match keeps_feeds {
                  True ↦ b"\x0c";
                  False ↦ b""
                }
            })))
        (MkSpot (Between AfterFeed) page number)
  }
```

A page with a header that ends before it is full is filled with blank lines, and then
come the five at its end. With `-F` a form feed stands in their place. Before it GNU
still writes one blank line on a page without text. With `-d` it writes two there. If
there is text, `-d` gives one blank line after the last line, and one more if that
line ended with a newline.

```ken
fn short_page_end
      (room : Int) (each : Int) (feed : Bool) (lines : Int) (ended_by_newline : Bool)
    : Bytes =
  match feed {
    False ↦
      blank_lines
        (add_int 5 (sub_int (mul_int room each) (lines_used each lines ended_by_newline)));
    True ↦
      match lines {
        0 ↦ bytes_concat (blank_lines each) b"\x0c";
        _ ↦ bytes_concat (blank_lines (sub_int each 1)) b"\x0c"
      }
  }

-- A last line without a newline has no blank line after it.
fn lines_used (each : Int) (lines : Int) (ended_by_newline : Bool) : Int =
  match bool_and (eq_int each 2) (bool_not ended_by_newline) {
    True ↦ sub_int (mul_int lines each) 1;
    False ↦ mul_int lines each
  }
```

The input may end on an open page. That page is written to its end like one that a
form feed ends, but without the form feed that `-t` would keep. If the input ends
before the first page to write, GNU says so, and that is no failure.

```ken
-- The last output, and what to report.
data LastOutput = MkLastOutput Bytes (Option Bytes)

fn input_ended (sheet : Sheet) (spot : Spot) : LastOutput =
  match spot {
    MkSpot place page number ↦
      match place {
        Between _ ↦ MkLastOutput b"" (missing_page sheet (add_int page 1));
        AtLine lines ↦ last_page_ended sheet page b"" lines True;
        InLine lines _ _ ↦ last_page_ended sheet page b"\n" (add_int lines 1) False
      }
  }

fn last_page_ended
      (sheet : Sheet) (page : Int) (before : Bytes) (lines : Int) (ended_by_newline : Bool)
    : LastOutput =
  match sheet {
    MkSheet (MkLayout room each frame) _ _ _ _ _ ↦
      MkLastOutput
        (if_shown
          sheet
          page
          (bytes_concat
            before
            (match frame {
              Plain _ ↦ b"";
              Headed feed ↦ short_page_end room each feed lines ended_by_newline
            })))
        (missing_page sheet page)
  }

-- `page` is the page on which the input ended, or would have gone on.
fn missing_page (sheet : Sheet) (page : Int) : Option Bytes =
  match is_shown sheet page {
    True ↦ None Bytes;
    False ↦
      match sheet {
        MkSheet _ (MkRange first _) _ _ _ _ ↦
          Some
            Bytes
            (bytes_concat
              b"starting page number "
              (bytes_concat
                (decimal first)
                (bytes_concat b" exceeds page count " (decimal page))))
      }
  }
```

## Line numbers

The lines of a file are counted from 1, those on pages that are passed over too.
With `-N`, the first line that is written has that number instead. A number is a
whole number of 32 bits, as in GNU: 2147483647 is followed by -2147483648. If it is
wider than DIGITS, only its last digits are written.

```ken
fn number_on_opening (sheet : Sheet) (page : Int) (number : Int) : Int =
  match sheet {
    MkSheet _ (MkRange first _) _ start _ _ ↦
      match start {
        None ↦ number;
        Some given ↦
          match eq_int page first {
            True ↦ given;
            False ↦ number
          }
      }
  }

-- The margin and the number.
fn line_start (sheet : Sheet) (number : Int) : Bytes =
  match sheet {
    MkSheet _ _ numbering _ margin _ ↦
      match numbering {
        None ↦ margin;
        Some (MkNumbering separator width) ↦
          bytes_concat
            margin
            (bytes_concat (last_places width (decimal (in_32_bits number))) separator)
      }
  }

fn in_32_bits (number : Int) : Int =
  match leq_int number largest {
    True ↦ number;
    False ↦
      let past : Int =
        sub_int number 2147483648
      in
        sub_int (sub_int past (mul_int (div_int past 4294967296) 4294967296)) 2147483648
  }

fn last_places (width : Int) (digits : Bytes) : Bytes =
  match leq_int (bytes_length digits) width {
    True ↦ bytes_concat (copies (sub_int width (bytes_length digits)) b" ") digits;
    False ↦
      match bytes_slice digits (sub_int (bytes_length digits) width) width {
        None ↦ digits;
        Some places ↦ places
      }
  }

-- `render_decimal` is for numbers that are not negative.
fn decimal (number : Int) : Bytes =
  match leq_int 0 number {
    True ↦ digits_of number;
    False ↦ bytes_concat b"-" (digits_of (sub_int 0 number))
  }

fn digits_of (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
```

`copies` doubles a text that is half as long, so a wide margin or a long page takes
few steps.

```ken
fn blank_lines (count : Int) : Bytes = copies count b"\n"

fn copies (count : Int) (unit : Bytes) : Bytes = copies_in loop_doublings count unit

-- `halvings` only bounds the recursion.
fn copies_in (halvings : Nat) (count : Int) (unit : Bytes) : Bytes =
  match leq_int count 0 {
    True ↦ b"";
    False ↦
      match halvings {
        Zero ↦ b"";
        Suc fewer ↦
          let
            half : Int = div_int count 2;
            text : Bytes = copies_in fewer half unit
          in
            match eq_int (add_int half half) count {
              True ↦ bytes_concat text text;
              False ↦ bytes_concat unit (bytes_concat text text)
            }
      }
  }
```

## The header

The header is 72 columns wide, or wider if its three parts need it: the time, the
title, and the page. The title stands in the middle of what the other two leave, one
column further left if that cannot be split evenly. At least one space stands on each
side of it. Control characters count as no column, and every octet over 127 as one.

The margin of `-o` stands before the header, and before the first of the two blank
lines above it, but not before the second.

```ken
-- The margin, the time and the title, as they stand on every page, and the columns
-- that the time and the title take.
data Heading = MkHeading Bytes Bytes Bytes Int

fn heading_of (margin : Bytes) (time : Bytes) (title : Bytes) : Heading =
  MkHeading margin time title (add_int (width_of time) (width_of title))

fn width_of (text : Bytes) : Int = header_columns 0 (bytes_to_list text)

fn header_columns (so_far : Int) (text : List UInt8) : Int =
  match text {
    Nil ↦ so_far;
    Cons octet more ↦
      match bool_or (is_printable octet) (leq_int 128 (uint8_to_int octet)) {
        True ↦ header_columns (add_int so_far 1) more;
        False ↦ header_columns so_far more
      }
  }

fn header_of (sheet : Sheet) (page : Int) : Bytes =
  match sheet {
    MkSheet (MkLayout _ _ frame) _ _ _ _ heading ↦
      match frame {
        Plain _ ↦ b"";
        Headed _ ↦
          match heading {
            MkHeading margin time title taken ↦
              let
                last : Bytes = bytes_concat b"Page " (decimal page);
                free : Int = sub_int (sub_int 72 taken) (bytes_length last);
                left : Int = div_int free 2
              in
                bytes_join
                  (Cons Bytes margin
                  (Cons Bytes b"\n\n"
                  (Cons Bytes margin
                  (Cons Bytes time
                  (Cons Bytes (gap_of left)
                  (Cons Bytes title
                  (Cons Bytes (gap_of (sub_int free left))
                  (Cons Bytes last
                  (Cons Bytes b"\n\n\n"
                  (Nil Bytes))))))))))
          }
      }
  }

fn gap_of (columns_free : Int) : Bytes =
  match leq_int columns_free 1 {
    True ↦ b" ";
    False ↦ copies columns_free b" "
  }
```

## The time in the header

The header of a file has the time of its last change, and that of standard input the
time when its reading begins. It looks like `2026-03-04 05:06`, or like
`Mar  4 05:06 2026` if `POSIXLY_CORRECT` is in the environment.

The tool knows only UTC. If `TZ` names another zone, a header would have a wrong
time, so the tool refuses to write one. An unset or empty `TZ`, `UTC` and `UTC0` are
accepted. Without a header `TZ` is not looked at.

```ken
fn unknown_zone (options : Options) (zone : Option Bytes) : Option Bytes =
  match has_header (layout_of (look_of options)) {
    False ↦ None Bytes;
    True ↦
      match zone {
        None ↦ None Bytes;
        Some name ↦
          match name {
            b"" ↦ None Bytes;
            b"UTC" ↦ None Bytes;
            b"UTC0" ↦ None Bytes;
            _ ↦
              Some
                Bytes
                (bytes_concat
                  b"unsupported time zone TZ="
                  (bytes_concat (quote_operand_bytes name) b"; use TZ=UTC, or -t"))
          }
      }
  }

fn has_header (layout : Layout) : Bool =
  match layout {
    MkLayout _ _ frame ↦
      match frame {
        Headed _ ↦ True;
        Plain _ ↦ False
      }
  }

-- `None` for a time outside the years 0000 to 9999.
fn time_text (posix : Bool) (time : Instant) : Option Bytes =
  match time {
    Instant.MkInstant nanos ↦
      match utc_from_unix (second_before nanos (div_int nanos 1000000000)) {
        Err _ ↦ None Bytes;
        Ok utc ↦
          let
            date : Bytes = utc_date_text (utc_date utc);
            clock : Bytes = part 0 5 (utc_clock_text (utc_clock utc))
          in
            match posix {
              False ↦ Some Bytes (bytes_concat date (bytes_concat b" " clock));
              True ↦
                Some
                  Bytes
                  (bytes_join
                    (Cons Bytes (month_name (part 5 2 date))
                    (Cons Bytes b" "
                    (Cons Bytes (day_text (part 8 2 date))
                    (Cons Bytes b" "
                    (Cons Bytes clock
                    (Cons Bytes b" "
                    (Cons Bytes (part 0 4 date)
                    (Nil Bytes)))))))))
            }
      }
  }

-- `div_int` rounds towards zero, so a time before 1970 may need one second less.
fn second_before (nanos : Int) (truncated : Int) : Int =
  match leq_int (mul_int truncated 1000000000) nanos {
    True ↦ truncated;
    False ↦ sub_int truncated 1
  }

fn part (start : Int) (length : Int) (text : Bytes) : Bytes =
  match bytes_slice text start length {
    None ↦ b"";
    Some found ↦ found
  }

fn month_name (month : Bytes) : Bytes =
  match month {
    b"01" ↦ b"Jan";
    b"02" ↦ b"Feb";
    b"03" ↦ b"Mar";
    b"04" ↦ b"Apr";
    b"05" ↦ b"May";
    b"06" ↦ b"Jun";
    b"07" ↦ b"Jul";
    b"08" ↦ b"Aug";
    b"09" ↦ b"Sep";
    b"10" ↦ b"Oct";
    b"11" ↦ b"Nov";
    _ ↦ b"Dec"
  }

-- A day under 10 has a space in front.
fn day_text (day : Bytes) : Bytes =
  match part 0 1 day {
    b"0" ↦ bytes_concat b" " (part 1 1 day);
    _ ↦ day
  }
```

## The files in turn

A file that cannot be opened is reported, or with `-r` only counted as a failure, and
the next one follows. But a file that opens and then cannot be read, as a directory,
ends the run, and the files after it are not written. This is what GNU does.

If the last page to write comes before the end of standard input, the rest is kept.
A second `-` goes on there. At the end of standard input, a further `-` is empty.

```ken
-- What is unread of standard input, and what failed.
data Progress = MkProgress (List Piece) Report

data Outcome = GoOn Progress | EndNow Progress

proc run
      (cap : Cap ReadOnly) (options : Options) (posix : Bool)
    : HostIO ReadOnly ExitCode
    visits [FS, Console, Clock] =
  host_bind
    ReadOnly
    (Result ResourceError (ResourceBracketResult Unit ExitCode))
    ExitCode
    (withBuffer
      ReadOnly
      Unit
      ExitCode
      4096
      (λbuffer.
        host_bind
          ReadOnly
          ExitCode
          (ResourceBodyResult Unit ExitCode)
          (each_file
            cap
            buffer
            options
            posix
            (files_of options)
            (MkProgress (Nil Piece) no_report))
          (λcode.
            host_pure
              ReadOnly
              (ResourceBodyResult Unit ExitCode)
              (ResourceBodyOk Unit ExitCode code))))
    (λdone.
      match done {
        Err e ↦ stop ReadOnly b"pr" (resource_error_text e);
        Ok bracket ↦
          match bracket {
            ResourceBracketOk code ↦ host_pure ReadOnly ExitCode code;
            ResourceBracketBodyError _ ↦ host_pure ReadOnly ExitCode (ExitCode.Failure 1);
            ResourceBracketReleaseError e ↦ stop ReadOnly b"pr" (resource_error_text e);
            ResourceBracketBodyAndReleaseError _ e ↦ stop ReadOnly b"pr" (resource_error_text e)
          }
      })

fn files_of (options : Options) : List Bytes =
  match options {
    MkOptions _ _ _ _ files ↦
      match files {
        Nil ↦ Cons Bytes b"-" (Nil Bytes);
        Cons _ _ ↦ reverse Bytes files
      }
  }

proc each_file
      (cap : Cap ReadOnly)
      (buffer : BufferHandle)
      (options : Options)
      (posix : Bool)
      (files : List Bytes)
      (progress : Progress)
    : HostIO ReadOnly ExitCode
    visits [FS, Console, Clock] =
  match files {
    Nil ↦ finish_progress progress;
    Cons name rest ↦
      host_bind
        ReadOnly
        Outcome
        ExitCode
        (match name {
          b"-" ↦ standard_input options posix progress;
          _ ↦ named_file cap buffer options posix name progress
        })
        (λoutcome.
          match outcome {
            GoOn next ↦ each_file cap buffer options posix rest next;
            EndNow next ↦ finish_progress next
          })
  }

proc finish_progress (progress : Progress) : HostIO ReadOnly ExitCode visits [Console] =
  match progress {
    MkProgress _ report ↦ finish ReadOnly b"pr" report
  }

proc standard_input
      (options : Options) (posix : Bool) (progress : Progress)
    : HostIO ReadOnly Outcome
    visits [FS, Console, Clock] =
  match has_header (layout_of (look_of options)) {
    False ↦ standard_pages options b"" progress;
    True ↦
      host_bind
        ReadOnly
        Instant
        Outcome
        (host_clock ReadOnly Instant wall_now)
        (λnow.
          match time_text posix now {
            None ↦ unreadable b"-" out_of_range progress;
            Some time ↦ standard_pages options time progress
          })
  }

proc standard_pages
      (options : Options) (time : Bytes) (progress : Progress)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  match progress {
    MkProgress unread report ↦
      host_bind
        ReadOnly
        Reached
        Outcome
        (write_pages (sheet_of options time b"") (readStdinChunk ReadOnly) unread report)
        (outcome_of b"-")
  }

proc named_file
      (cap : Cap ReadOnly)
      (buffer : BufferHandle)
      (options : Options)
      (posix : Bool)
      (name : Bytes)
      (progress : Progress)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  match name {
    b"" ↦ unopenable options name IOError.NotFound progress;
    _ ↦
      match has_header (layout_of (look_of options)) {
        False ↦ file_pages cap buffer options b"" name progress;
        True ↦
          host_bind
            ReadOnly
            (Result IOError (Option Instant))
            Outcome
            (last_change cap name)
            (λanswer.
              match answer {
                Err cause ↦ unopenable options name cause progress;
                Ok changed ↦
                  match file_time posix changed {
                    None ↦ unreadable name out_of_range progress;
                    Some time ↦ file_pages cap buffer options time name progress
                  }
              })
      }
  }

fn file_time (posix : Bool) (changed : Option Instant) : Option Bytes =
  match changed {
    None ↦ None Bytes;
    Some time ↦ time_text posix time
  }

const out_of_range : Bytes = b"its time cannot be written"

proc file_pages
      (cap : Cap ReadOnly)
      (buffer : BufferHandle)
      (options : Options)
      (time : Bytes)
      (name : Bytes)
      (progress : Progress)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  match progress {
    MkProgress unread report ↦
      host_bind
        ReadOnly
        (Result FileError (ResourceBracketResult Reached Reached))
        Outcome
        (withResource
          ReadOnly
          Reached
          Reached
          cap
          name
          ResourceOpenMode.ResourceRead
          (λfile.
            resource_as_error
              ReadOnly
              Reached
              (write_pages
                (sheet_of options time name)
                (readNextChunk ReadOnly file buffer)
                (Nil Piece)
                report)))
        (λopened.
          match opened {
            Err (MkFileError _ _ cause) ↦ unopenable options name cause progress;
            Ok bracket ↦
              match resource_bracket_end Reached bracket {
                ResourceReleased reached ↦ outcome_of name (with_unread unread reached);
                ResourceUnreleased reached e ↦
                  outcome_of
                    name
                    (with_unread unread (failed_release reached (resource_error_text e)));
                ResourceNoValue e ↦ unreadable name (resource_error_text e) progress
              }
          })
  }

proc outcome_of (name : Bytes) (reached : Reached) : HostIO ReadOnly Outcome visits [Console] =
  match reached {
    MkReached how unread report ↦
      match how {
        AllWritten ↦ host_pure ReadOnly Outcome (GoOn (MkProgress unread report));
        ReaderGone ↦ host_pure ReadOnly Outcome (EndNow (MkProgress unread report));
        ReadFailed why ↦ unreadable name why (MkProgress unread report)
      }
  }

proc unopenable
      (options : Options) (name : Bytes) (cause : IOError) (progress : Progress)
    : HostIO ReadOnly Outcome
    visits [Console] =
  match progress {
    MkProgress unread report ↦
      match is_quiet options {
        True ↦ host_pure ReadOnly Outcome (GoOn (MkProgress unread (report_failure report)));
        False ↦
          host_bind
            ReadOnly
            Report
            Outcome
            (complain ReadOnly b"pr" (about name (io_error_text cause)) report)
            (λlater. host_pure ReadOnly Outcome (GoOn (MkProgress unread later)))
      }
  }

proc unreadable
      (name : Bytes) (why : Bytes) (progress : Progress)
    : HostIO ReadOnly Outcome
    visits [Console] =
  match progress {
    MkProgress unread report ↦
      host_bind
        ReadOnly
        Report
        Outcome
        (complain ReadOnly b"pr" (about name why) report)
        (λlater. host_pure ReadOnly Outcome (EndNow (MkProgress unread later)))
  }

fn is_quiet (options : Options) : Bool =
  match options {
    MkOptions _ _ _ (MkSwitches quiet _) _ ↦ quiet
  }
```

The time is that of the file itself, also when `name` is a link to it.

```ken
proc last_change
      (cap : Cap ReadOnly) (name : Bytes)
    : HostIO ReadOnly (Result IOError (Option Instant))
    visits [FS] =
  host_bind
    ReadOnly
    (Result FileError (ResourceBracketResult ResourceError (Option Instant)))
    (Result IOError (Option Instant))
    (withResource
      ReadOnly
      ResourceError
      (Option Instant)
      cap
      name
      ResourceOpenMode.ResourceMetadata
      (λfile.
        host_bind
          ReadOnly
          (Result ResourceError FileMetadata)
          (ResourceBodyResult ResourceError (Option Instant))
          (resourceMetadata ReadOnly file)
          (λanswer.
            host_pure
              ReadOnly
              (ResourceBodyResult ResourceError (Option Instant))
              (match answer {
                Err e ↦ ResourceBodyErr ResourceError (Option Instant) e;
                Ok metadata ↦
                  ResourceBodyOk ResourceError (Option Instant) (metadata_modified metadata)
              }))))
    (λopened.
      host_pure
        ReadOnly
        (Result IOError (Option Instant))
        (match opened {
          Err (MkFileError _ _ cause) ↦ Err IOError (Option Instant) cause;
          Ok bracket ↦
            match bracket {
              ResourceBracketOk time ↦ Ok IOError (Option Instant) time;
              ResourceBracketBodyError _ ↦ Ok IOError (Option Instant) (None Instant);
              ResourceBracketReleaseError _ ↦ Ok IOError (Option Instant) (None Instant);
              ResourceBracketBodyAndReleaseError _ _ ↦
                Ok IOError (Option Instant) (None Instant)
            }
        }))
```

## Reading and writing

`write_pages` is `repeat_turns` from `Capability.System.IO`. One turn reads at most
4096 octets, cuts them, and writes what they give before the next turn reads.

After a failed write the reading goes on, because GNU's messages about later files
still come. But if the reader of the output has gone, the run ends at once, so that
`pr | head` ends when the input does not.

The loop makes at most 2^54 reads. Past that the run would end with
`File too large` and exit 1. No real run gets there: a read of a single
octet took 0.1 seconds of processor time, so the bound is over 50 million years away.

```ken
-- How the reading of a file ended.
data How = AllWritten | ReaderGone | ReadFailed Bytes

-- That, the pieces that were read and belong to no page that is written, and what
-- failed.
data Reached = MkReached How (List Piece) Report

-- Where the text stands, the pieces to write before the next read, and what failed.
data Reading = MkReading Spot (List Piece) Report

proc write_pages
      (sheet : Sheet)
      (source : HostIO ReadOnly InputChunk)
      (unread : List Piece)
      (report : Report)
    : HostIO ReadOnly Reached
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Turn Reading Reached)
    Reached
    (repeat_turns
      ReadOnly
      Reading
      Reached
      (write_chunk sheet source)
      loop_doublings
      (MkReading at_the_start unread report))
    (λturn.
      host_pure
        ReadOnly
        Reached
        (match turn {
          Done reached ↦ reached;
          Again (MkReading _ left now) ↦ MkReached (ReadFailed b"File too large") left now
        }))

proc write_chunk
      (sheet : Sheet) (source : HostIO ReadOnly InputChunk) (reading : Reading)
    : HostIO ReadOnly (Turn Reading Reached)
    visits [FS, Console] =
  match reading {
    MkReading spot unread report ↦
      match unread {
        Cons _ _ ↦ write_paged report (page_pieces sheet spot b"" unread);
        Nil ↦
          host_bind
            ReadOnly
            InputChunk
            (Turn Reading Reached)
            source
            (λchunk.
              match chunk {
                InputOctets octets ↦
                  write_paged report (page_pieces sheet spot b"" (pieces octets));
                InputEnd ↦ write_end (input_ended sheet spot) report;
                InputFailed e ↦
                  host_pure
                    ReadOnly
                    (Turn Reading Reached)
                    (Done
                      Reading
                      Reached
                      (MkReached (ReadFailed (resource_error_text e)) (Nil Piece) report))
              })
      }
  }

proc write_paged
      (report : Report) (paged : Paged)
    : HostIO ReadOnly (Turn Reading Reached)
    visits [Console] =
  match paged {
    Going output spot ↦
      host_bind
        ReadOnly
        Sent
        (Turn Reading Reached)
        (put_piece ReadOnly b"pr" losses_never_end output report)
        (λsent.
          host_pure
            ReadOnly
            (Turn Reading Reached)
            (match sent {
              RunEnds later ↦ Done Reading Reached (MkReached ReaderGone (Nil Piece) later);
              StillOpen later ↦ Again Reading Reached (MkReading spot (Nil Piece) later)
            }));
    Finished output left ↦
      host_bind
        ReadOnly
        Sent
        (Turn Reading Reached)
        (put_piece ReadOnly b"pr" losses_never_end output report)
        (λsent.
          host_pure
            ReadOnly
            (Turn Reading Reached)
            (Done Reading Reached (after_last_page left sent)))
  }

fn after_last_page (left : List Piece) (sent : Sent) : Reached =
  match sent {
    RunEnds later ↦ MkReached ReaderGone left later;
    StillOpen later ↦ MkReached AllWritten left later
  }

proc write_end
      (ending : LastOutput) (report : Report)
    : HostIO ReadOnly (Turn Reading Reached)
    visits [Console] =
  match ending {
    MkLastOutput output past_the_end ↦
      match past_the_end {
        None ↦ write_paged report (Finished output (Nil Piece));
        Some problem ↦
          host_bind
            ReadOnly
            Report
            (Turn Reading Reached)
            (warn ReadOnly b"pr" problem report)
            (λlater.
              host_pure
                ReadOnly
                (Turn Reading Reached)
                (Done Reading Reached (MkReached AllWritten (Nil Piece) later)))
      }
  }

fn with_unread (unread : List Piece) (reached : Reached) : Reached =
  match reached {
    MkReached how _ report ↦ MkReached how unread report
  }

-- An error from before counts more than that of the release.
fn failed_release (reached : Reached) (why : Bytes) : Reached =
  match reached {
    MkReached how unread report ↦
      match how {
        AllWritten ↦ MkReached (ReadFailed why) unread report;
        ReaderGone ↦ reached;
        ReadFailed _ ↦ reached
      }
  }

fn sheet_of (options : Options) (time : Bytes) (name : Bytes) : Sheet =
  match options {
    MkOptions look (MkMarks numbering number margin title) range _ _ ↦
      let indent : Bytes =
        copies margin b" "
      in
        MkSheet
          (layout_of look)
          (match range {
            None ↦ MkRange 1 (None Int);
            Some given ↦ given
          })
          numbering
          number
          indent
          (heading_of
            indent
            time
            (match title {
              None ↦ name;
              Some given ↦ given
            }))
  }
```

## Messages

A file's name is quoted by `Data.Text.ShellEscape`, as by GNU, which writes it
bare if it needs no quotes. A wrong number is quoted by
`Data.Text.OperandQuote`, and a wrong range of pages stands between ticks as it
is. `Capability.Process.Report` writes the messages and gives the exit code.

```ken
fn about (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat
    (match name {
      b"-" ↦ b"'standard input'";
      _ ↦ shell_escape_bytes name
    })
    (bytes_concat b": " why)
```

## Exit codes

- **0:** Every file was written. A first page past the end of a file is reported
  and is no failure.
- **1:** An argument was refused, a file could not be opened or read, or
  standard output could not be written. Stderr says which, except with `-r` for
  a file that cannot be opened.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Options that are not supported.** Several columns (`-2`, `-a`, `-m`), `-c`,
  `-D`, `-e`, `-i`, `-J`, `-s`, `-S`, `-v`, `-w` and `-W` and their long names are
  refused by name, with exit 1, and nothing is written.
- **`--help` and `--version`** print this tool's own text.
- **The time zone.** A `TZ` other than UTC is refused, with exit 1, if pages have a
  header, even if no file has one. GNU writes the time of that zone.
- **A reader that goes away.** GNU dies of SIGPIPE. `ken` ignores that signal, so the
  tool stops reading and exits with 1. Neither prints anything about it.
- **A standard output that is closed, or open only for reading,** takes every
  write, and the tool exits 0. GNU prints `pr: write error: Bad file descriptor`
  and exits 1.
- **A closed standard input** reads as empty, with exit 0. GNU prints
  `pr: 'standard input': Bad file descriptor` and exits 1.
- **A time after the year 9999** cannot be written in a header, so the file is
  refused and the run ends. GNU writes the year.

A margin, a line number or the blank lines of a page are put together in memory
before they are written, so `-o 2147483647` needs more than 2 GiB for each line.
GNU writes the margin a space at a time.

## Time and memory

Measured under `ken run`, with a debug build of `ken` on a busy machine:

- **Memory** does not grow with the file. With `-t -n` the resident size was
  118,544 KiB for a file of 64 KiB and 109,736 KiB for one of 256 KiB.
- **Time.** 64 KiB of text took 32 s of processor time, about half a millisecond
  for each octet, and 256 KiB took 136 s.
- **Before the first read** a run checks the tool, for about 60 s of processor
  time. That is as long as for `date`, which imports the same calendar.

## Authoring findings

- **The tool builds natively.** `ken native-build` took under four minutes with a
  debug build of `ken` on a busy machine. The program printed the same octets as
  GNU for whole pages, `-l`, `-h`, `-n`, `-d`, `-o`, two files, a link and
  standard input. No row runs it. Earlier versions of `ken` refused `foldl` from
  `Data.Collections.List`, so the tool has two short loops of its own in place of
  it, and then `each_file`.
- **`render_decimal` is for numbers from zero up.** It writes a negative one as
  `0`, so `decimal` puts the sign in front itself.
