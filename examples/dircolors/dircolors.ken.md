# `dircolors`: write the colours of `ls` from a database

`dircolors [OPTION]... [FILE]` prints what GNU `dircolors` 9.7 prints when
`LC_ALL=C` is set: a command for the shell that sets `LS_COLORS`, which
`ls --color` reads. FILE is a database of colours, `-` stands for standard
input, and without one the tool uses its own database. Run it from a directory
that holds FILE:

```sh
eval "$(ken run examples/dircolors/dircolors.ken.md -- -b)"
```

| Option | What it prints |
|---|---|
| `-b`, `--sh`, `--bourne-shell` | the command for the Bourne shell and its relatives |
| `-c`, `--csh`, `--c-shell` | the command for the C shell |
| `-p`, `--print-database` | the tool's own database |
| `--print-ls-colors` | each setting on a line, in its colour |

Without an option, the last part of `SHELL` decides: `csh` and `tcsh` are C
shells, and all others are not. The last option for a shell wins.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [A line of the database](#a-line-of-the-database)
4. [Groups for terminals](#groups-for-terminals)
5. [Keywords](#keywords)
6. [The text for the shell](#the-text-for-the-shell)
7. [Reading the file](#reading-the-file)
8. [The database of the tool](#the-database-of-the-tool)
9. [The texts](#the-texts)
10. [Exit codes](#exit-codes)
11. [Divergences from GNU](#divergences-from-gnu)
12. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS APartial FollowWithinScope`: it
reads one file under the working directory. `RootExecution Allow` lets root
run it. `main` reads the options and then decides on one job.

```ken
program capabilities FS APartial FollowWithinScope, RootExecution Allow

import Capability.Console.Terminals (coloured_terminals)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Ending,
    Given,
    GivenLetter,
    GivenLong,
    GivenOperand,
    MayTake,
    MkValuedName,
    NoValue,
    OwnText,
    Refusal,
    Takes,
    ValuedName,
    first_operand_ends,
    invalid_letter,
    misuse,
    read_valued_arguments)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, put_text, stop)

import Capability.System.ErrorText (io_error_text, resource_io_error)

import Capability.System.IO
  (FileExceeded, FileFold, FileFolded, FileUnopenable, FileUnreadable, foldFile, foldStdin)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (list_append, map, reverse)

import Data.Collections.List (reverse_onto)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.ShellPattern (ByAnyPiece, fits)

const Environment : Type = List (Prod Bytes Bytes)

data Shell = Bourne | CShell

data Form = AsCommand Shell | AsTable

-- `WriteColours` has the operand, if there is one.
data Job = WriteDatabase | WriteColours Form (Option Bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv environment _ ↦
          match read_valued_arguments Flag Settings b"dircolors" long_names no_letter_takes
            (first_operand_ends environment)
            after_argument no_settings argv {
            Err ending ↦ finish_early APartial b"dircolors" ending;
            Ok settings ↦
              match job_of environment settings {
                Err ending ↦ finish_early APartial b"dircolors" ending;
                Ok job ↦ do_job cap (terminal_of environment) job
              }
          }
      }
  }

proc do_job
      (cap : Cap APartial) (terminal : Terminal) (job : Job)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match job {
    WriteDatabase ↦ print_all database;
    WriteColours form operand ↦
      match operand {
        None ↦ print_all (written form (settings_in (read_database terminal b"" database)));
        Some name ↦
          host_bind
            APartial
            (Result Bytes Bytes)
            ExitCode
            (contents_of cap name)
            (λread.
              match read {
                Err problem ↦ stop APartial b"dircolors" problem;
                Ok text ↦ print_or_complain form (read_database terminal name text)
              })
      }
  }

proc print_all (text : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Report
    ExitCode
    (put_text APartial text no_report)
    (finish APartial b"dircolors")

-- One line that is wrong is enough to print no colours at all.
proc print_or_complain
      (form : Form) (reading : Reading)
    : HostIO APartial ExitCode
    visits [Console] =
  match problems_in reading {
    Nil ↦ print_all (written form (settings_in reading));
    Cons first rest ↦ complain_of_all (Cons Bytes first rest) no_report
  }

proc complain_of_all
      (problems : List Bytes) (report : Report)
    : HostIO APartial ExitCode
    visits [Console] =
  match problems {
    Nil ↦ finish APartial b"dircolors" report;
    Cons first rest ↦
      host_bind
        APartial
        Report
        ExitCode
        (complain APartial b"dircolors" first report)
        (complain_of_all rest)
  }
```

## Options

GNU takes `--c`, though two names begin so, because both are the same option. So
it is a name of its own here. With a value GNU refuses it under its first full
name, `--csh`, and `after_argument` does that.

`--=` gives a value to no name at all, so it could be any option. GNU lists seven
names then. It leaves out `--sh`, which means the same as the first of them. For
this the two dashes alone are a name here. They reach it only with a `=`, since
without one they end the options.

```ken
data Flag = ForShell Shell | PrintsDatabase | PrintsTable | PrintsText Bytes | AnyOption

const long_names : List (ValuedName Flag) =
  Cons (ValuedName Flag) (MkValuedName Flag b"--bourne-shell" NoValue (ForShell Bourne))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--sh" NoValue (ForShell Bourne))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--csh" NoValue (ForShell CShell))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--c-shell" NoValue (ForShell CShell))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--c" MayTake (ForShell CShell))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--print-database" NoValue PrintsDatabase)
  (Cons (ValuedName Flag) (MkValuedName Flag b"--print-ls-colors" NoValue PrintsTable)
  (Cons (ValuedName Flag) (MkValuedName Flag b"--help" NoValue (PrintsText help_text))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--version" NoValue (PrintsText version_text))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--" MayTake AnyOption)
  (Nil (ValuedName Flag)))))))))))

fn no_letter_takes (_letter : UInt8) : Takes = NoValue

-- The shell if an option names one, `-p`, `--print-ls-colors`, and the operands, the last
-- one first.
data Settings = MkSettings (Option Shell) Bool Bool (List Bytes)

const no_settings : Settings = MkSettings (None Shell) False False (Nil Bytes)

fn after_argument (seen : Settings) (argument : Given Flag) : Result Ending Settings =
  match argument {
    GivenLong flag value ↦
      match value {
        None ↦ with_flag seen flag;
        Some text ↦ Err Ending Settings (misuse b"dircolors" (valued flag text))
      };
    GivenLetter letter _ ↦
      match letter {
        98 ↦ with_flag seen (ForShell Bourne);
        99 ↦ with_flag seen (ForShell CShell);
        112 ↦ with_flag seen PrintsDatabase;
        _ ↦ Err Ending Settings (misuse b"dircolors" (invalid_letter letter))
      };
    GivenOperand operand ↦
      match seen {
        MkSettings shell prints_database prints_table operands ↦
          Ok
            Ending
            Settings
            (MkSettings shell prints_database prints_table (Cons Bytes operand operands))
      }
  }

-- Why a value is wrong, for the two names that get as far as this with one.
fn valued (flag : Flag) (value : Bytes) : Bytes =
  let not_for_csh : Bytes =
    b"option '--csh' doesn't allow an argument"
  in
    match flag {
      ForShell _ ↦ not_for_csh;
      PrintsDatabase ↦ not_for_csh;
      PrintsTable ↦ not_for_csh;
      PrintsText _ ↦ not_for_csh;
      AnyOption ↦
        bytes_concat
          (bytes_concat b"option '--=" value)
          b"' is ambiguous; possibilities: '--bourne-shell' '--csh' '--c-shell' '--print-database' '--print-ls-colors' '--help' '--version'"
    }

fn with_flag (seen : Settings) (flag : Flag) : Result Ending Settings =
  match seen {
    MkSettings shell prints_database prints_table operands ↦
      match flag {
        ForShell named ↦
          Ok
            Ending
            Settings
            (MkSettings (Some Shell named) prints_database prints_table operands);
        PrintsDatabase ↦ Ok Ending Settings (MkSettings shell True prints_table operands);
        PrintsTable ↦ Ok Ending Settings (MkSettings shell prints_database True operands);
        PrintsText text ↦ Err Ending Settings (OwnText text);
        AnyOption ↦ Ok Ending Settings seen
      }
  }

fn job_of (environment : Environment) (settings : Settings) : Result Ending Job =
  match settings {
    MkSettings shell prints_database prints_table operands ↦
      match bool_and (is_some Shell shell) (bool_or prints_database prints_table) {
        True ↦
          refused
            b"the options to output non shell syntax,\nand to select a shell syntax are mutually exclusive";
        False ↦
          match bool_and prints_database prints_table {
            True ↦
              refused b"options --print-database and --print-ls-colors are mutually exclusive";
            False ↦
              match prints_database {
                True ↦ database_job (reverse Bytes operands);
                False ↦ colours_job environment shell prints_table (reverse Bytes operands)
              }
          }
      }
  }

fn refused (problem : Bytes) : Result Ending Job = Err Ending Job (misuse b"dircolors" problem)

fn database_job (operands : List Bytes) : Result Ending Job =
  match operands {
    Nil ↦ Ok Ending Job WriteDatabase;
    Cons first _ ↦
      refused
        (bytes_concat
          (extra_operand first)
          b"\nfile operands cannot be combined with --print-database (-p)")
  }

fn extra_operand (operand : Bytes) : Bytes =
  bytes_concat b"extra operand " (quote_operand_bytes operand)

fn colours_job
      (environment : Environment)
      (shell : Option Shell)
      (as_table : Bool)
      (operands : List Bytes)
    : Result Ending Job =
  match operands {
    Nil ↦ job_in_form environment shell as_table (None Bytes);
    Cons first rest ↦
      match rest {
        Nil ↦ job_in_form environment shell as_table (Some Bytes first);
        Cons second _ ↦ refused (extra_operand second)
      }
  }

fn job_in_form
      (environment : Environment)
      (shell : Option Shell)
      (as_table : Bool)
      (operand : Option Bytes)
    : Result Ending Job =
  match as_table {
    True ↦ Ok Ending Job (WriteColours AsTable operand);
    False ↦
      match shell {
        Some named ↦ Ok Ending Job (WriteColours (AsCommand named) operand);
        None ↦
          let path : Bytes =
            value_or_nothing b"SHELL" environment
          in
            match path {
              b"" ↦
                Err
                  Ending
                  Job
                  (Refusal b"no SHELL environment variable, and no shell type option given");
              _ ↦ Ok Ending Job (WriteColours (AsCommand (shell_at path)) operand)
            }
      }
  }

fn value_or_nothing (name : Bytes) (environment : Environment) : Bytes =
  match environment_value name environment {
    None ↦ b"";
    Some value ↦ value
  }
```

GNU looks at what follows the last slash, so a `SHELL` that ends in one names no
C shell.

```ken
fn shell_at (path : Bytes) : Shell =
  match after_last_slash (bytes_to_list path) {
    b"csh" ↦ CShell;
    b"tcsh" ↦ CShell;
    _ ↦ Bourne
  }

fn after_last_slash (octets : List UInt8) : Bytes = part_after (Nil UInt8) octets

-- `part` holds the octets since the last slash, the last one first.
fn part_after (part : List UInt8) (octets : List UInt8) : Bytes =
  match octets {
    Nil ↦ list_to_bytes (reverse UInt8 part);
    Cons first rest ↦
      match first {
        47 ↦ part_after (Nil UInt8) rest;
        _ ↦ part_after (Cons UInt8 first part) rest
      }
  }
```

## A line of the database

A line is a keyword, spaces, and a text. Spaces at both ends do not count, and
neither does what follows an octet 0. A `#` begins a comment, except inside the
keyword: `DIR 1#2` has the text `1`, and `.c# 3` is about names that end in
`.c#`.

```ken
-- `OneWord` is a keyword without a text.
data Line = NothingThere | OneWord | Words (List UInt8) (List UInt8)

fn read_line (octets : List UInt8) : Line =
  match from_a_word octets {
    Nil ↦ NothingThere;
    Cons first rest ↦
      match split_at_space (Nil UInt8) (Cons UInt8 first rest) {
        MkSplit word behind ↦
          match without_comment (from_a_word behind) {
            Nil ↦ OneWord;
            Cons next more ↦ Words word (Cons UInt8 next more)
          }
      }
  }

-- The octets from the first word on, or none if a comment comes first.
fn from_a_word (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match is_space first {
        True ↦ from_a_word rest;
        False ↦
          match first {
            35 ↦ Nil UInt8;
            _ ↦ octets
          }
      }
  }

fn is_space (octet : UInt8) : Bool =
  match octet {
    32 ↦ True;
    9 ↦ True;
    10 ↦ True;
    11 ↦ True;
    12 ↦ True;
    13 ↦ True;
    _ ↦ False
  }

data Split = MkSplit (List UInt8) (List UInt8)

-- `word` is what comes before `octets`, the last one first.
fn split_at_space (word : List UInt8) (octets : List UInt8) : Split =
  match octets {
    Nil ↦ MkSplit (reverse UInt8 word) octets;
    Cons first rest ↦
      match is_space first {
        True ↦ MkSplit (reverse UInt8 word) octets;
        False ↦ split_at_space (Cons UInt8 first word) rest
      }
  }

fn without_comment (octets : List UInt8) : List UInt8 =
  text_before_comment (Nil UInt8) (Nil UInt8) octets

-- `text` ends in no space, and `spaces` are those behind it. Both have the last octet first.
fn text_before_comment
      (text : List UInt8) (spaces : List UInt8) (octets : List UInt8)
    : List UInt8 =
  match octets {
    Nil ↦ reverse UInt8 text;
    Cons first rest ↦
      match is_space first {
        True ↦ text_before_comment text (Cons UInt8 first spaces) rest;
        False ↦
          match first {
            35 ↦ reverse UInt8 text;
            _ ↦
              text_before_comment
                (Cons UInt8 first (list_append UInt8 spaces text))
                (Nil UInt8)
                rest
          }
      }
  }
```

The lines of a text. A last line without an end counts too, and an octet 0 hides
the rest of its line.

```ken
fn lines_of (octets : List UInt8) : List (List UInt8) =
  cut_lines (Nil (List UInt8)) (Nil UInt8) False octets

-- `lines` holds the lines so far and `line` the octets of this one, both with the last one
-- first.
fn cut_lines
      (lines : List (List UInt8)) (line : List UInt8) (hidden : Bool) (octets : List UInt8)
    : List (List UInt8) =
  match octets {
    Nil ↦
      reverse_onto
        (List UInt8)
        lines
        (Cons (List UInt8) (reverse UInt8 line) (Nil (List UInt8)));
    Cons first rest ↦
      match first {
        10 ↦ cut_lines (Cons (List UInt8) (reverse UInt8 line) lines) (Nil UInt8) False rest;
        0 ↦ cut_lines lines line True rest;
        _ ↦
          match hidden {
            True ↦ cut_lines lines line True rest;
            False ↦ cut_lines lines (Cons UInt8 first line) False rest
          }
      }
  }
```

## Groups for terminals

`TERM` and `COLORTERM` have a [pattern](../../catalog/packages/Data/Text/ShellPattern.ken.md)
for the variable of the same name. Several such lines in a row begin a group,
which counts if one of the patterns fits. The lines before the first group
always count. A `TERM` that is unset or empty is taken for `none`, and a
`COLORTERM` that is unset for an empty one.

```ken
-- The values of `TERM` and `COLORTERM`.
data Terminal = MkTerminal (List UInt8) (List UInt8)

fn terminal_of (environment : Environment) : Terminal =
  let kind : Bytes =
    value_or_nothing b"TERM" environment
  in
    MkTerminal
      (bytes_to_list
        (match kind {
          b"" ↦ b"none";
          _ ↦ kind
        }))
      (bytes_to_list (value_or_nothing b"COLORTERM" environment))

-- Before the first group, in the patterns of one, or in its lines. The answer is whether a
-- pattern of the group fits.
data Place = BeforeGroups | InPatterns Bool | InLines Bool

fn after_pattern (place : Place) (fit : Bool) : Place =
  match place {
    BeforeGroups ↦ InPatterns fit;
    InPatterns earlier ↦ InPatterns (bool_or earlier fit);
    InLines _ ↦ InPatterns fit
  }

fn after_line (place : Place) : Place =
  match place {
    BeforeGroups ↦ BeforeGroups;
    InPatterns fit ↦ InLines fit;
    InLines fit ↦ InLines fit
  }

fn counts (place : Place) : Bool =
  match place {
    BeforeGroups ↦ True;
    InPatterns fit ↦ fit;
    InLines fit ↦ fit
  }

-- An unknown keyword is an error only in a group that counts.
fn is_strict (place : Place) : Bool =
  match place {
    BeforeGroups ↦ False;
    InPatterns fit ↦ fit;
    InLines fit ↦ fit
  }
```

Reading goes on after a line that is wrong, so all of them are reported.

```ken
-- A label of `ls` or the end of a name, and its colour.
data Setting = MkSetting Bytes Bytes

-- The settings and the problems have the last one first.
data Reading = MkReading Place (List Setting) (List Bytes)

fn settings_in (reading : Reading) : List Setting =
  match reading {
    MkReading _ settings _ ↦ reverse Setting settings
  }

fn problems_in (reading : Reading) : List Bytes =
  match reading {
    MkReading _ _ problems ↦ reverse Bytes problems
  }

fn read_database (terminal : Terminal) (name : Bytes) (text : Bytes) : Reading =
  read_lines
    terminal
    name
    1
    (lines_of (bytes_to_list text))
    (MkReading BeforeGroups (Nil Setting) (Nil Bytes))

fn read_lines
      (terminal : Terminal)
      (name : Bytes)
      (number : Int)
      (lines : List (List UInt8))
      (reading : Reading)
    : Reading =
  match lines {
    Nil ↦ reading;
    Cons first rest ↦
      read_lines
        terminal
        name
        (add_int number 1)
        rest
        (match read_line first {
          NothingThere ↦ reading;
          OneWord ↦ with_problem name number b"invalid line;  missing second token" reading;
          Words keyword text ↦ after_words terminal name number keyword text reading
        })
  }

fn with_problem (name : Bytes) (number : Int) (problem : Bytes) (reading : Reading) : Reading =
  match reading {
    MkReading place settings problems ↦
      MkReading
        place
        settings
        (Cons
          Bytes
          (bytes_join
            (Cons Bytes (shell_escape_bytes name)
            (Cons Bytes b":"
            (Cons Bytes (decimal number)
            (Cons Bytes b": "
            (Cons Bytes problem
            (Nil Bytes)))))))
          problems)
  }

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))

fn after_words
      (terminal : Terminal)
      (name : Bytes)
      (number : Int)
      (keyword : List UInt8)
      (text : List UInt8)
      (reading : Reading)
    : Reading =
  match reading {
    MkReading place settings problems ↦
      match meaning_of keyword {
        PatternForTerm ↦
          MkReading (after_pattern place (fits_term terminal text)) settings problems;
        PatternForColorterm ↦
          MkReading (after_pattern place (fits_colorterm terminal text)) settings problems;
        Ignored ↦ MkReading (after_line place) settings problems;
        Sets label ↦
          MkReading
            (after_line place)
            (match counts place {
              True ↦ Cons Setting (MkSetting label (list_to_bytes text)) settings;
              False ↦ settings
            })
            problems;
        Unknown ↦
          match is_strict place {
            False ↦ MkReading (after_line place) settings problems;
            True ↦
              with_problem
                name
                number
                (bytes_concat b"unrecognized keyword " (list_to_bytes keyword))
                (MkReading (after_line place) settings problems)
          }
      }
  }

fn fits_term (terminal : Terminal) (pattern : List UInt8) : Bool =
  match terminal {
    MkTerminal kind _ ↦ fits ByAnyPiece pattern kind
  }

fn fits_colorterm (terminal : Terminal) (pattern : List UInt8) : Bool =
  match terminal {
    MkTerminal _ colours ↦ fits ByAnyPiece pattern colours
  }
```

## Keywords

A keyword counts in small and in capital letters. One that begins with a dot or
a `*` is the end of a name, and keeps its letters. `ls` knows the others by
labels of two letters.

```ken
data Meaning = PatternForTerm | PatternForColorterm | Ignored | Sets Bytes | Unknown

fn meaning_of (keyword : List UInt8) : Meaning =
  match keyword {
    Nil ↦ Unknown;
    Cons first _ ↦
      match first {
        46 ↦ Sets (bytes_concat b"*" (list_to_bytes keyword));
        42 ↦ Sets (list_to_bytes keyword);
        _ ↦ meaning_of_word (list_to_bytes (map UInt8 UInt8 in_capitals keyword))
      }
  }

fn in_capitals (octet : UInt8) : UInt8 =
  match bool_and (leq_int 97 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 122) {
    True ↦ int_to_uint8_raw (sub_int (uint8_to_int octet) 32);
    False ↦ octet
  }

fn meaning_of_word (word : Bytes) : Meaning =
  match word {
    b"TERM" ↦ PatternForTerm;
    b"COLORTERM" ↦ PatternForColorterm;
    b"NORMAL" ↦ Sets b"no";
    b"NORM" ↦ Sets b"no";
    b"FILE" ↦ Sets b"fi";
    b"RESET" ↦ Sets b"rs";
    b"DIR" ↦ Sets b"di";
    b"LNK" ↦ Sets b"ln";
    b"LINK" ↦ Sets b"ln";
    b"SYMLINK" ↦ Sets b"ln";
    b"ORPHAN" ↦ Sets b"or";
    b"MISSING" ↦ Sets b"mi";
    b"FIFO" ↦ Sets b"pi";
    b"PIPE" ↦ Sets b"pi";
    b"SOCK" ↦ Sets b"so";
    b"BLK" ↦ Sets b"bd";
    b"BLOCK" ↦ Sets b"bd";
    b"CHR" ↦ Sets b"cd";
    b"CHAR" ↦ Sets b"cd";
    b"DOOR" ↦ Sets b"do";
    b"EXEC" ↦ Sets b"ex";
    b"LEFT" ↦ Sets b"lc";
    b"LEFTCODE" ↦ Sets b"lc";
    b"RIGHT" ↦ Sets b"rc";
    b"RIGHTCODE" ↦ Sets b"rc";
    b"END" ↦ Sets b"ec";
    b"ENDCODE" ↦ Sets b"ec";
    b"SUID" ↦ Sets b"su";
    b"SETUID" ↦ Sets b"su";
    b"SGID" ↦ Sets b"sg";
    b"SETGID" ↦ Sets b"sg";
    b"STICKY" ↦ Sets b"st";
    b"OTHER_WRITABLE" ↦ Sets b"ow";
    b"OWR" ↦ Sets b"ow";
    b"STICKY_OTHER_WRITABLE" ↦ Sets b"tw";
    b"OWT" ↦ Sets b"tw";
    b"CAPABILITY" ↦ Sets b"ca";
    b"MULTIHARDLINK" ↦ Sets b"mh";
    b"CLRTOEOL" ↦ Sets b"cl";
    b"OPTIONS" ↦ Ignored;
    b"COLOR" ↦ Ignored;
    b"EIGHTBIT" ↦ Ignored;
    _ ↦ Unknown
  }
```

## The text for the shell

The command has all settings between single quotes, each as `LABEL=COLOUR:`. A
`'` in a setting ends the quotes, stands behind a `\`, and begins them again. In
`LS_COLORS` a `:` or `=` that belongs to a text needs a `\` before it. If the
database has one there already, or a `^`, the tool adds none.

```ken
fn written (form : Form) (settings : List Setting) : Bytes =
  match form {
    AsTable ↦ bytes_join (map Setting Bytes table_line settings);
    AsCommand shell ↦
      let all : Bytes =
        bytes_join (map Setting Bytes assignment settings)
      in
        match shell {
          Bourne ↦ bytes_concat b"LS_COLORS='" (bytes_concat all b"';\nexport LS_COLORS\n");
          CShell ↦ bytes_concat b"setenv LS_COLORS '" (bytes_concat all b"'\n")
        }
  }

fn table_line (setting : Setting) : Bytes =
  match setting {
    MkSetting label colour ↦
      bytes_join
        (Cons Bytes b"\x1b["
        (Cons Bytes colour
        (Cons Bytes b"m"
        (Cons Bytes label
        (Cons Bytes b"\t"
        (Cons Bytes colour
        (Cons Bytes b"\x1b[0m\n"
        (Nil Bytes))))))))
  }

fn assignment (setting : Setting) : Bytes =
  match setting {
    MkSetting label colour ↦
      bytes_join
        (Cons Bytes (protected label)
        (Cons Bytes b"="
        (Cons Bytes (protected colour)
        (Cons Bytes b":"
        (Nil Bytes)))))
  }

fn protected (text : Bytes) : Bytes = bytes_join (protected_octets False (bytes_to_list text))

-- `is_protected`: whether a `\` or a `^` stands before the octets and counts for the next.
fn protected_octets (is_protected : Bool) (octets : List UInt8) : List Bytes =
  match octets {
    Nil ↦ Nil Bytes;
    Cons first rest ↦
      match first {
        39 ↦ Cons Bytes b"'\\''" (protected_octets False rest);
        92 ↦ Cons Bytes b"\\" (protected_octets (bool_not is_protected) rest);
        94 ↦ Cons Bytes b"^" (protected_octets (bool_not is_protected) rest);
        58 ↦ Cons Bytes (sign_in_text is_protected b":") (protected_octets False rest);
        61 ↦ Cons Bytes (sign_in_text is_protected b"=") (protected_octets False rest);
        _ ↦
          Cons
            Bytes
            (list_to_bytes (Cons UInt8 first (Nil UInt8)))
            (protected_octets False rest)
      }
  }

fn sign_in_text (is_protected : Bool) (sign : Bytes) : Bytes =
  match is_protected {
    True ↦ sign;
    False ↦ bytes_concat b"\\" sign
  }
```

## Reading the file

The host takes an empty name for the working directory, so the tool answers for
one itself.

```ken
proc contents_of
      (cap : Cap APartial) (name : Bytes)
    : HostIO APartial (Result Bytes Bytes)
    visits [FS, Console] =
  match name {
    b"" ↦
      host_pure
        APartial
        (Result Bytes Bytes)
        (Err Bytes Bytes (about name (io_error_text IOError.NotFound)));
    b"-" ↦
      host_bind
        APartial
        (FileFold (List Bytes))
        (Result Bytes Bytes)
        (foldStdin APartial (List Bytes) (Nil Bytes) with_chunk)
        (λended. host_pure APartial (Result Bytes Bytes) (text_or_problem name ended));
    _ ↦
      host_bind
        APartial
        (FileFold (List Bytes))
        (Result Bytes Bytes)
        (foldFile APartial (List Bytes) cap name (Nil Bytes) with_chunk)
        (λended. host_pure APartial (Result Bytes Bytes) (text_or_problem name ended))
  }

-- The last chunk comes first.
fn with_chunk (chunks : List Bytes) (chunk : Bytes) : List Bytes = Cons Bytes chunk chunks

fn text_or_problem (name : Bytes) (ended : FileFold (List Bytes)) : Result Bytes Bytes =
  match ended {
    FileFolded chunks ↦ Ok Bytes Bytes (bytes_join (reverse Bytes chunks));
    FileUnopenable cause ↦ Err Bytes Bytes (about name (io_error_text cause));
    FileUnreadable _ failure ↦ Err Bytes Bytes (read_error name (reason_of failure));
    FileExceeded _ ↦ Err Bytes Bytes (read_error name b"File too large")
  }

-- A failure without an error of the system is one of the tool's own.
fn reason_of (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn about (name : Bytes) (reason : Bytes) : Bytes =
  bytes_concat (shell_escape_bytes name) (bytes_concat b": " reason)

fn read_error (name : Bytes) (reason : Bytes) : Bytes =
  about name (bytes_concat b"read error: " reason)
```

## The database of the tool

The settings are those that GNU's `dircolors` prints, in the same order, and the
terminals are those of `Capability.Console.Terminals`. The tool reads its own
database as it reads a file. So `-p` prints what counts without a FILE, and a
copy of it with changes is a good start for one of your own.

```ken
const database : Bytes =
  bytes_join
    (Cons Bytes b"# Colours for `ls --color`, as `dircolors` reads them.\n"
    (Cons
      Bytes
      b"# To change them, save this text, edit it, and give its name to `dircolors`.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"# What follows is for terminals that show colours. They set COLORTERM to\n"
    (Cons Bytes b"# something, or their TERM fits one of these patterns.\n"
    (Cons Bytes b"COLORTERM ?*\n"
    (Cons Bytes (bytes_join (map Bytes Bytes term_line coloured_terminals))
    (Cons Bytes b"\n"
    (Cons Bytes b"# A colour is made of numbers with `;` between them:\n"
    (Cons Bytes b"#   0 nothing, 1 bold, 4 underlined, 5 blinking, 7 turned round, 8 hidden;\n"
    (Cons
      Bytes
      b"#   30 to 37 for the letters and 40 to 47 for what is behind them: black, red,\n"
    (Cons
      Bytes
      b"#   green, yellow, blue, magenta, cyan, white; 90 to 97 are brighter letters.\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"# The kinds of entries. NORMAL and FILE have no colour unless you give them one.\n"
    (Cons Bytes b"RESET 0\n"
    (Cons Bytes b"DIR 01;34\n"
    (Cons Bytes b"LINK 01;36 # with `target` a link looks like what it leads to\n"
    (Cons Bytes b"MULTIHARDLINK 00 # a file with several names\n"
    (Cons Bytes b"FIFO 40;33\n"
    (Cons Bytes b"SOCK 01;35\n"
    (Cons Bytes b"DOOR 01;35\n"
    (Cons Bytes b"BLK 40;33;01\n"
    (Cons Bytes b"CHR 40;33;01\n"
    (Cons Bytes b"ORPHAN 40;31;01 # a link that leads nowhere\n"
    (Cons Bytes b"MISSING 00 # what such a link leads to\n"
    (Cons Bytes b"SETUID 37;41\n"
    (Cons Bytes b"SETGID 30;43\n"
    (Cons Bytes b"CAPABILITY 00\n"
    (Cons Bytes b"STICKY_OTHER_WRITABLE 30;42\n"
    (Cons Bytes b"OTHER_WRITABLE 34;42\n"
    (Cons Bytes b"STICKY 37;44\n"
    (Cons Bytes b"EXEC 01;32\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"# The ends of names. Archives and packages:\n"
    (Cons Bytes (with_colour b"01;31" archives)
    (Cons Bytes b"\n# Pictures and films:\n"
    (Cons Bytes (with_colour b"01;35" pictures)
    (Cons Bytes b"\n# Sound:\n"
    (Cons Bytes (with_colour b"00;36" sounds)
    (Cons Bytes b"\n# Copies and leftovers:\n"
    (Cons Bytes (with_colour b"00;90" leftovers)
    (Nil Bytes))))))))))))))))))))))))))))))))))))))))))

fn term_line (pattern : Bytes) : Bytes = bytes_concat b"TERM " (bytes_concat pattern b"\n")

-- Each of the endings, which have one space between them, on a line with the colour.
fn with_colour (colour : Bytes) (endings : Bytes) : Bytes =
  let line_end : Bytes =
    bytes_concat b" " (bytes_concat colour b"\n")
  in
    bytes_concat
      (bytes_join (map UInt8 Bytes (space_as line_end) (bytes_to_list endings)))
      line_end

fn space_as (text : Bytes) (octet : UInt8) : Bytes =
  match octet {
    32 ↦ text;
    _ ↦ list_to_bytes (Cons UInt8 octet (Nil UInt8))
  }

const archives : Bytes =
  bytes_join
    (Cons Bytes b".7z .ace .alz .apk .arc .arj .bz .bz2 .cab .cpio .crate .deb "
    (Cons Bytes b".drpm .dwm .dz .ear .egg .esd .gz .jar .lha .lrz .lz .lz4 .lzh "
    (Cons Bytes b".lzma .lzo .pyz .rar .rpm .rz .sar .swm .t7z .tar .taz .tbz .tbz2 "
    (Cons Bytes b".tgz .tlz .txz .tz .tzo .tzst .udeb .war .whl .wim .xz .z .zip "
    (Cons Bytes b".zoo .zst"
    (Nil Bytes))))))

const pictures : Bytes =
  bytes_join
    (Cons Bytes b".avif .jpg .jpeg .jxl .mjpg .mjpeg .gif .bmp .pbm .pgm .ppm .tga "
    (Cons Bytes b".xbm .xpm .tif .tiff .png .svg .svgz .mng .pcx .mov .mpg .mpeg "
    (Cons Bytes b".m2v .mkv .webm .webp .ogm .mp4 .m4v .mp4v .vob .qt .nuv .wmv "
    (Cons Bytes b".asf .rm .rmvb .flc .avi .fli .flv .gl .dl .xcf .xwd .yuv .cgm "
    (Cons Bytes b".emf .ogv .ogx"
    (Nil Bytes))))))

const sounds : Bytes =
  bytes_join
    (Cons Bytes b".aac .au .flac .m4a .mid .midi .mka .mp3 .mpc .ogg .ra .wav .oga "
    (Cons Bytes b".opus .spx .xspf"
    (Nil Bytes)))

const leftovers : Bytes =
  bytes_join
    (Cons Bytes b"*~ *# .bak .crdownload .dpkg-dist .dpkg-new .dpkg-old .dpkg-tmp "
    (Cons Bytes b".old .orig .part .rej .rpmnew .rpmorig .rpmsave .swp .tmp "
    (Cons Bytes b".ucf-dist .ucf-new .ucf-old"
    (Nil Bytes))))
```

## The texts

```ken
const version_text : Bytes = b"dircolors (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: dircolors [OPTION]... [FILE]\n"
    (Cons Bytes b"Print a command that sets LS_COLORS, for the colours of `ls --color`.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -b, --sh, --bourne-shell  for the Bourne shell and its relatives\n"
    (Cons Bytes b"  -c, --csh, --c-shell      for the C shell\n"
    (Cons Bytes b"  -p, --print-database      print the tool's own database instead\n"
    (Cons Bytes b"      --print-ls-colors     print each setting in its colour instead\n"
    (Cons Bytes b"      --help                print this text\n"
    (Cons Bytes b"      --version             print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"FILE is a database like the one that -p prints, and - is standard input.\n"
    (Cons Bytes b"Without a FILE the tool uses its own. Without -b or -c, SHELL decides.\n"
    (Nil Bytes)))))))))))))
```

## Exit codes

- **0:** The colours, the database, or the text of `--help` or `--version` was
  printed.
- **1:** An argument was refused, `SHELL` was needed and not set, FILE could not
  be read or has a line that is wrong, or standard output could not be written.
  Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. All but the last have test rows:

- **The comments of the database** that `-p` prints are this tool's own. The
  settings and the terminals are the same, in the same order.
- **Some patterns with a list,** such as `[a-`, `[[.a.]-]` or `[a[:foo:]]`, can get
  another answer than from GNU. `Data.Text.ShellPattern` says which, under
  "Lists with another answer than in C".
- **`--help` and `--version`** print this tool's own text.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leads out of that directory fail with `Capability
  denied`. GNU follows them.
- **A named pipe** as FILE is refused with `read error: Illegal seek`, because a
  file is read at an offset. GNU reads it. Standard input may be a pipe.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word.
  `ken` ignores that signal, so the tool reports `write error: Broken pipe` and
  exits with 1.
- **Closed standard streams.** A closed standard input is empty, and a closed
  standard output takes everything, both with exit 0. GNU reports `Bad file
  descriptor` and exits with 1.
- **Sizes out of reach.** After 2^54 reads the tool prints `File too large` and
  exits with 1. A read of a file has up to 4,096 octets, so no file is that long.
  A pipe can give one octet at a time, and a read takes at least a microsecond, so
  the end is more than 500 years away. That is why this one has no row.

## Authoring findings

- **Most of the tool was there.** The patterns and the list of terminals come from
  `ls`, and both tools import them now. The options, the messages and the exit
  code come from the catalog too.
- **The tool reads its own database.** So there is one way from a database to the
  colours, and what `-p` prints cannot say something else than the tool does.
- **There is no native program.** `ken native-build` refuses the page after 21 s:

  ```text
  error[E0079]: ken native-build: unsupported checked-core expression lowering for
  decl:native-program::main [host_computation_argument]: the call argument at
  checked path [1, 1, 0, 1, 0, 1, 1, 1, 1, 18, 18, 18, 1, 1, 1, 1, 1, 0, 1, 1, 17,
  11, 3] performs a HostIO computation when the call is made; native code cannot
  defer it to where the callee uses it
  ```
