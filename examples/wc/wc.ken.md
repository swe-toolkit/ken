# `wc`: count lines, words and bytes

`wc [OPTION]... [FILE]...` prints the counts of each FILE and a total, as GNU
`wc` does with `LC_ALL=C`. With no FILE, or where FILE is `-`, it counts
standard input. FILE is any path:

```sh
ken run examples/wc/wc.ken.md -- [OPTION]... [FILE]...
```

| Option | Effect |
|---|---|
| `-l`, `--lines` | print the number of LFs |
| `-w`, `--words` | print the number of words |
| `-m`, `--chars` | print the number of characters, which are bytes here |
| `-c`, `--bytes` | print the number of bytes |
| `-L`, `--max-line-length` | print the width of the widest line |
| `--total=WHEN` | print a total `auto`, `always`, `only` or `never` |
| `--files0-from=F` | count the files that F names, each name ended by NUL |
| `--debug` | accepted, without effect |
| `--help`, `--version` | print this tool's text and exit |

The columns come in the order of the table, whatever the order of the options.
No option for a column means `-lwc`.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Counting](#counting)
4. [Names from a file](#names-from-a-file)
5. [The width of the columns](#the-width-of-the-columns)
6. [The operands in turn](#the-operands-in-turn)
7. [Reading](#reading)
8. [Output and messages](#output-and-messages)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU](#divergences-from-gnu)
11. [Memory and time](#memory-and-time)
12. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. The environment
matters for one name only, `POSIXLY_CORRECT`. If it is there, even empty, the
first operand ends the options and the byte 0xA0 does not separate words.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.TreeWalk (target_metadata)

import Capability.Parsing.Numeric (decimal_text)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    ValueMustFollow,
    Valueless,
    first_operand_ends,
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
    finish_early_without_reason,
    finish_without_reason,
    losses_never_end,
    no_report,
    put_piece,
    stop)

import Capability.System.ErrorText (io_error_text, resource_error_text)

import Capability.System.IO
  (FileExceeded, FileFold, FileFolded, FileUnopenable, FileUnreadable, foldFile, foldStdin)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (filter, list_append, reverse)

import Data.Filesystem.Metadata (metadata_kind, metadata_size)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          let posix : Bool =
            first_operand_ends env
          in
            match read_options posix argv {
              Err ending ↦ finish_early_without_reason ReadOnly b"wc" ending;
              Ok settings ↦ wc_settled cap posix settings
            }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, as in `-lw`.
The arguments are read in order. The first `--help`, `--version` or refused
option ends the reading, before any file is opened.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`, which stand in the order in which GNU lists the names if a start fits
several.

```ken
-- Whether to print lines, words, characters, bytes and the widest line.
data Columns = MkColumns Bool Bool Bool Bool Bool

data Column = LinesColumn | WordsColumn | CharsColumn | BytesColumn | WidestColumn

data When = Auto | Always | Only | Never

-- The columns, when to print the total, F, and the operands, newest first.
data Settings = MkSettings Columns When (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings (MkColumns False False False False False) Auto (None Bytes) (Nil Bytes)

data Valued = TotalOption | NamesOption

-- The tool's own name for each option.
data Meaning = Prints Column | Takes Valued | Ignored | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'c'
      Proved
      b"--bytes"
      Valueless
      b"print the number of bytes"
      (Prints BytesColumn))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'm'
      Proved
      b"--chars"
      Valueless
      b"print the number of characters, which are bytes"
      (Prints CharsColumn))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'l'
      Proved
      b"--lines"
      Valueless
      b"print the number of line ends"
      (Prints LinesColumn))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'w'
      Proved
      b"--words"
      Valueless
      b"print the number of words"
      (Prints WordsColumn))
  (Cons (Described Meaning) (only_name Meaning b"--debug" Valueless b"ignored" Ignored)
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Nil UInt8)
      (Cons Bytes b"--files0-from" (Nil Bytes))
      (ValueMustFollow b"F")
      (Cons Bytes b"count the files named in F, each name ended by NUL;"
      (Cons Bytes b"with - the names come from standard input"
      (Nil Bytes)))
      (Takes NamesOption))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'L'
      Proved
      b"--max-line-length"
      Valueless
      b"print the width of the widest line"
      (Prints WidestColumn))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--total"
      (ValueMustFollow b"WHEN")
      b"print a total: auto, always, only or never"
      (Takes TotalOption))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: wc [OPTION]... [FILE]...\n"
    (Cons Bytes b"       wc [OPTION]... --files0-from=F\n"
    (Cons Bytes b"Count each FILE, or standard input for - or no FILE. The default is -lwc.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

fn read_options (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described Meaning Settings b"wc" options posix after_argument no_settings argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand operand ↦ Ok Ending Settings (with_operand seen operand);
    ChosenOption meaning value ↦
      match meaning {
        Prints column ↦ Ok Ending Settings (with_column column seen);
        Takes option ↦
          match value {
            Some text ↦ with_value option seen text;
            -- Not reached: these options come with a value, by their rule.
            None ↦ Ok Ending Settings seen
          };
        Ignored ↦ Ok Ending Settings seen;
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"wc (Ken examples)\n")
      }
  }

fn with_column (column : Column) (seen : Settings) : Settings =
  match seen {
    MkSettings columns when names operands ↦
      match columns {
        MkColumns lines words chars octets widest ↦
          MkSettings
            (match column {
              LinesColumn ↦ MkColumns True words chars octets widest;
              WordsColumn ↦ MkColumns lines True chars octets widest;
              CharsColumn ↦ MkColumns lines words True octets widest;
              BytesColumn ↦ MkColumns lines words chars True widest;
              WidestColumn ↦ MkColumns lines words chars octets True
            })
            when
            names
            operands
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings columns when names operands ↦
      MkSettings columns when names (Cons Bytes operand operands)
  }
```

The last `--total` and the last `--files0-from` count. WHEN may be cut short
while it fits one word only, so `on` is `only` and `a` is ambiguous.

```ken
fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match seen {
    MkSettings columns when names operands ↦
      match option {
        NamesOption ↦ Ok Ending Settings (MkSettings columns when (Some Bytes value) operands);
        TotalOption ↦
          match filter WhenName (when_starts_with value) when_names {
            Nil ↦ Err Ending Settings (bad_when b"invalid" value);
            Cons only more ↦
              match more {
                Nil ↦ Ok Ending Settings (MkSettings columns (when_of only) names operands);
                Cons _ _ ↦ Err Ending Settings (bad_when b"ambiguous" value)
              }
          }
      }
  }

data WhenName = MkWhenName Bytes When

const when_names : List WhenName =
  Cons WhenName (MkWhenName b"auto" Auto)
  (Cons WhenName (MkWhenName b"always" Always)
  (Cons WhenName (MkWhenName b"only" Only)
  (Cons WhenName (MkWhenName b"never" Never)
  (Nil WhenName))))

fn when_of (entry : WhenName) : When =
  match entry {
    MkWhenName _ when ↦ when
  }

fn when_starts_with (text : Bytes) (entry : WhenName) : Bool =
  match entry {
    MkWhenName word _ ↦ is_start_of text word
  }

fn bad_when (what : Bytes) (value : Bytes) : Ending =
  misuse
    b"wc"
    (bytes_concat
      (bytes_concat what (around b" argument " (quote_operand_bytes value) b" for '--total'"))
      b"\nValid arguments are:\n  - 'auto'\n  - 'always'\n  - 'only'\n  - 'never'")

fn is_start_of (start : Bytes) (text : Bytes) : Bool =
  match bytes_slice text 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }
```

## Counting

A line is an LF, so text after the last LF is not a line. A word is a run of
bytes that are not separators: HT, LF, VT, FF, CR, SP and, without
`POSIXLY_CORRECT`, 0xA0. For the width a printable ASCII byte is 1 wide, HT goes
to the next multiple of 8, and LF, FF and CR end the line. Every other byte is 0
wide.

A `Tally` is what one chunk passes to the next. It says whether the last byte
was in a word and how wide the current line is so far, so it does not matter
where the input is cut. Each count has a scan of its own, which runs only if its
column is wanted. The number of bytes needs none.

```ken
-- The lines, the words, whether the last byte was in a word, the bytes, the
-- width of the current line, and that of the widest line that has ended.
data Tally = MkTally Int Int Bool Int Int Int

const nothing_seen : Tally = MkTally 0 0 False 0 0 0

fn count_chunk (columns : Columns) (posix : Bool) (seen : Tally) (chunk : Bytes) : Tally =
  match columns {
    MkColumns lines words _ _ widest ↦
      match either lines (either words widest) {
        False ↦ with_octets seen (bytes_length chunk);
        True ↦
          scanned
            lines
            words
            widest
            posix
            (with_octets seen (bytes_length chunk))
            (bytes_to_list chunk)
      }
  }

fn with_octets (seen : Tally) (more : Int) : Tally =
  match seen {
    MkTally lines words inside octets width widest ↦
      MkTally lines words inside (add_int octets more) width widest
  }

fn scanned
      (count_lines : Bool)
      (count_words : Bool)
      (measure : Bool)
      (posix : Bool)
      (seen : Tally)
      (text : List UInt8)
    : Tally =
  match seen {
    MkTally lines words inside octets width widest ↦
      match words_after count_words posix words inside text {
        MkWords words1 inside1 ↦
          match widths_after measure width widest text {
            MkWidths width1 widest1 ↦
              MkTally
                (match count_lines {
                  False ↦ lines;
                  True ↦ scan_lines lines text
                })
                words1
                inside1
                octets
                width1
                widest1
          }
      }
  }

fn words_after
      (wanted : Bool) (posix : Bool) (words : Int) (inside : Bool) (text : List UInt8)
    : Words =
  match wanted {
    False ↦ MkWords words inside;
    True ↦ scan_words posix words inside text
  }

fn widths_after (wanted : Bool) (width : Int) (widest : Int) (text : List UInt8) : Widths =
  match wanted {
    False ↦ MkWidths width widest;
    True ↦ scan_widths width widest text
  }

fn scan_lines (lines : Int) (text : List UInt8) : Int =
  match text {
    Nil ↦ lines;
    Cons octet rest ↦
      match octet {
        10 ↦ scan_lines (add_int lines 1) rest;
        _ ↦ scan_lines lines rest
      }
  }

data Words = MkWords Int Bool

-- A word is counted at its first byte.
fn scan_words (posix : Bool) (words : Int) (inside : Bool) (text : List UInt8) : Words =
  match text {
    Nil ↦ MkWords words inside;
    Cons octet rest ↦
      match is_separator posix octet {
        True ↦ scan_words posix words False rest;
        False ↦
          match inside {
            True ↦ scan_words posix words True rest;
            False ↦ scan_words posix (add_int words 1) True rest
          }
      }
  }

fn is_separator (posix : Bool) (octet : UInt8) : Bool =
  match octet {
    9 ↦ True;
    10 ↦ True;
    11 ↦ True;
    12 ↦ True;
    13 ↦ True;
    32 ↦ True;
    160 ↦
      match posix {
        True ↦ False;
        False ↦ True
      };
    _ ↦ False
  }

data Widths = MkWidths Int Int

fn scan_widths (width : Int) (widest : Int) (text : List UInt8) : Widths =
  match text {
    Nil ↦ MkWidths width widest;
    Cons octet rest ↦
      match octet {
        9 ↦ scan_widths (add_int width (sub_int 8 (mod_int width 8))) widest rest;
        10 ↦ scan_widths 0 (larger width widest) rest;
        12 ↦ scan_widths 0 (larger width widest) rest;
        13 ↦ scan_widths 0 (larger width widest) rest;
        _ ↦
          match is_printable (uint8_to_int octet) {
            True ↦ scan_widths (add_int width 1) widest rest;
            False ↦ scan_widths width widest rest
          }
      }
  }

fn is_printable (code : Int) : Bool =
  match leq_int 32 code {
    False ↦ False;
    True ↦ leq_int code 126
  }

fn larger (a : Int) (b : Int) : Int =
  match leq_int a b {
    True ↦ b;
    False ↦ a
  }

fn either (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ True;
    False ↦ b
  }
```

At the end of an operand its tally becomes `Sums`. The last line may have no end
and be the widest. A total adds the columns, except that its widest line is the
widest of all.

```ken
-- The lines, words and bytes, and the width of the widest line.
data Sums = MkSums Int Int Int Int

const no_sums : Sums = MkSums 0 0 0 0

fn sums_of (tally : Tally) : Sums =
  match tally {
    MkTally lines words _ octets width widest ↦ MkSums lines words octets (larger width widest)
  }

fn add_sums (total : Sums) (more : Sums) : Sums =
  match total {
    MkSums lines words octets widest ↦
      match more {
        MkSums lines1 words1 octets1 widest1 ↦
          MkSums
            (add_int lines lines1)
            (add_int words words1)
            (add_int octets octets1)
            (larger widest widest1)
      }
  }
```

## Names from a file

With `--files0-from=F` each name in F ends in a NUL, which the last name may
lack. An empty name is reported with its place in F and the run goes on. If the
names come from standard input, `-` cannot be one of them. All the names are
read before the first file is counted.

If reading the list fails part way, the names up to there are counted, also one
that has not ended. Then the failure is reported, and the total is printed if it
was asked for. If F is a regular file of at most 10 MiB, nothing is counted.

```ken
-- Standard input as no operand named it, a named operand, or only a message: for
-- a name that cannot be one, or for a list that could not be read to its end.
data Source = UnnamedInput | Named Bytes | Reported Bytes

-- The names that have ended and the bytes of the current one, newest first.
data Names = MkNames (List Bytes) (List UInt8)

const no_names : Names = MkNames (Nil Bytes) (Nil UInt8)

fn read_names (seen : Names) (chunk : Bytes) : Names =
  match seen {
    MkNames names current ↦ scan_names names current (bytes_to_list chunk)
  }

fn scan_names (names : List Bytes) (current : List UInt8) (text : List UInt8) : Names =
  match text {
    Nil ↦ MkNames names current;
    Cons octet rest ↦
      match octet {
        0 ↦ scan_names (Cons Bytes (name_of current) names) (Nil UInt8) rest;
        _ ↦ scan_names names (Cons UInt8 octet current) rest
      }
  }

fn name_of (current : List UInt8) : Bytes = list_to_bytes (reverse UInt8 current)

fn all_names (seen : Names) : List Bytes =
  match seen {
    MkNames names current ↦
      match current {
        Nil ↦ reverse Bytes names;
        Cons _ _ ↦ reverse Bytes (Cons Bytes (name_of current) names)
      }
  }

fn listed_sources (origin : Bytes) (place : Int) (names : List Bytes) : List Source =
  match names {
    Nil ↦ Nil Source;
    Cons name rest ↦
      Cons
        Source
        (listed_source origin place name)
        (listed_sources origin (add_int place 1) rest)
  }

fn listed_source (origin : Bytes) (place : Int) (name : Bytes) : Source =
  match name {
    b"" ↦
      Reported
        (bytes_join
          (Cons Bytes (shell_escape_bytes origin)
          (Cons Bytes b":"
          (Cons Bytes (decimal_text place)
          (Cons Bytes b": invalid zero-length file name"
          (Nil Bytes))))));
    b"-" ↦
      match origin {
        b"-" ↦ Reported b"when reading file names from stdin, no file name of '-' allowed";
        _ ↦ Named name
      };
    _ ↦ Named name
  }

-- The failure comes after the last name. It is not a source, so it plays no part
-- in the width or in whether there is a total.
fn with_failure (problem : Option Bytes) (sources : List Source) : List Source =
  match problem {
    None ↦ sources;
    Some message ↦ list_append Source sources (Cons Source (Reported message) (Nil Source))
  }

fn operand_sources (operands : List Bytes) (later : List Source) : List Source =
  match operands {
    Nil ↦ later;
    Cons name rest ↦ operand_sources rest (Cons Source (operand_source name) later)
  }

fn operand_source (name : Bytes) : Source =
  match name {
    b"" ↦ Reported b"invalid zero-length file name";
    _ ↦ Named name
  }
```

## The width of the columns

Every number in a run is right-aligned to one width, which is fixed before
anything is counted. It is 1 if there can be only one number, for
`--total=only`, and if the names came from standard input or from another list
that is not read whole first. Otherwise it is the number of digits in the sum of
the sizes of the regular files, and at least 7 if an operand is something else
that exists, such as a directory or standard input. Only the files' metadata is
read for this, so a file that cannot be opened counts too.

```ken
-- The columns, whether 0xA0 is part of a word, when to print the total, and
-- the width.
data Plan = MkPlan Columns Bool When Int

proc planned_width
      (cap : Cap ReadOnly) (least : Int) (sizes : Int) (sources : List Source)
    : HostIO ReadOnly Int
    visits [FS] =
  match sources {
    Nil ↦ host_pure ReadOnly Int (larger least (bytes_length (decimal_text sizes)));
    Cons source rest ↦
      match source {
        UnnamedInput ↦ planned_width cap 7 sizes rest;
        Reported _ ↦ planned_width cap least sizes rest;
        Named name ↦
          match name {
            b"-" ↦ planned_width cap 7 sizes rest;
            _ ↦
              host_bind
                ReadOnly
                (Result IOError FileMetadata)
                Int
                (target_metadata ReadOnly cap name)
                (λobserved.
                  match regular_size observed {
                    Absent ↦ planned_width cap least sizes rest;
                    Irregular ↦ planned_width cap 7 sizes rest;
                    Regular size ↦ planned_width cap least (add_int sizes size) rest
                  })
          }
      }
  }

data Extent = Absent | Irregular | Regular Int

fn regular_size (observed : Result IOError FileMetadata) : Extent =
  match observed {
    Err _ ↦ Absent;
    Ok metadata ↦
      match metadata {
        FileMetadata.MkFileMetadata size kind _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ ↦
          match kind {
            FileKind.KFile ↦ Regular size;
            FileKind.KDirectory ↦ Irregular;
            FileKind.KSymlink ↦ Irregular;
            FileKind.KOther ↦ Irregular;
            FileKind.KFifo ↦ Irregular;
            FileKind.KSocket ↦ Irregular;
            FileKind.KBlockDevice ↦ Irregular;
            FileKind.KCharDevice ↦ Irregular
          }
      }
  }

fn has_one_column (columns : Columns) : Bool =
  match columns {
    MkColumns lines words chars octets widest ↦
      eq_int
        (add_int
          (one_if lines)
          (add_int
            (one_if words)
            (add_int (one_if chars) (add_int (one_if octets) (one_if widest)))))
        1
  }

fn one_if (wanted : Bool) : Int =
  match wanted {
    True ↦ 1;
    False ↦ 0
  }

fn is_single (sources : List Source) : Bool =
  match sources {
    Nil ↦ False;
    Cons _ rest ↦
      match rest {
        Nil ↦ True;
        Cons _ _ ↦ False
      }
  }

fn is_only (when : When) : Bool =
  match when {
    Auto ↦ False;
    Always ↦ False;
    Only ↦ True;
    Never ↦ False
  }
```

## The operands in turn

`wc_settled` finds out what to count. Then `wc_each` counts one source after
another, printing each line as soon as it is known. An error is reported and the
run goes on. If standard output refuses a line, the later sources are still
counted, so that their errors are reported as well.

```ken
proc wc_settled
      (cap : Cap ReadOnly) (posix : Bool) (settings : Settings)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings chosen_columns when names operands ↦
      let columns : Columns =
        or_default chosen_columns
      in
        match names {
          None ↦
            wc_sources
              cap
              columns
              posix
              when
              False
              (match operands {
                Nil ↦ Cons Source UnnamedInput (Nil Source);
                Cons _ _ ↦ operand_sources operands (Nil Source)
              })
              (None Bytes);
          Some origin ↦
            match reverse Bytes operands {
              Cons operand _ ↦
                finish_early_without_reason
                  ReadOnly
                  b"wc"
                  (misuse
                    b"wc"
                    (around
                      b"extra operand "
                      (shell_escape_always_bytes operand)
                      b"\nfile operands cannot be combined with --files0-from"));
              Nil ↦
                host_bind
                  ReadOnly
                  Listing
                  ExitCode
                  (names_from cap origin)
                  (λlisting.
                    match listing {
                      Unlisted problem ↦ stop ReadOnly b"wc" problem;
                      Listed names problem as_it_goes ↦
                        wc_sources
                          cap
                          columns
                          posix
                          when
                          as_it_goes
                          (listed_sources origin 1 names)
                          problem
                    })
            }
        }
  }

fn or_default (columns : Columns) : Columns =
  match columns {
    MkColumns lines words chars octets widest ↦
      match bool_or lines (bool_or words (bool_or chars (bool_or octets widest))) {
        True ↦ columns;
        False ↦ MkColumns True True False True False
      }
  }

proc wc_sources
      (cap : Cap ReadOnly)
      (columns : Columns)
      (posix : Bool)
      (when : When)
      (as_it_goes : Bool)
      (sources : List Source)
      (problem : Option Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  host_bind
    ReadOnly
    Int
    ExitCode
    (match bool_or
      (bool_or as_it_goes (is_only when))
      (bool_and (is_single sources) (has_one_column columns)) {
      True ↦ host_pure ReadOnly Int 1;
      False ↦ planned_width cap 1 0 sources
    })
    (λwidth.
      wc_each
        cap
        (MkPlan columns posix when width)
        (MkProgress no_sums no_report)
        (totals_wanted when sources)
        (with_failure problem sources))

fn totals_wanted (when : When) (sources : List Source) : Bool =
  match when {
    Always ↦ True;
    Only ↦ True;
    Never ↦ False;
    Auto ↦
      match sources {
        Nil ↦ False;
        Cons _ _ ↦
          match is_single sources {
            True ↦ False;
            False ↦ True
          }
      }
  }

-- The total so far, and what has failed.
data Progress = MkProgress Sums Report

-- What came of one source: the counts, if it could be opened, and a message.
data Counted = MkCounted (Option Sums) (Option Bytes)

proc wc_each
      (cap : Cap ReadOnly)
      (plan : Plan)
      (progress : Progress)
      (total : Bool)
      (sources : List Source)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match sources {
    Nil ↦
      match progress {
        MkProgress sums report ↦
          host_bind
            ReadOnly
            Sent
            ExitCode
            (print_total plan sums total report)
            (λsent.
              match sent {
                RunEnds last ↦ finish_without_reason ReadOnly b"wc" last;
                StillOpen last ↦ finish_without_reason ReadOnly b"wc" last
              })
      };
    Cons source rest ↦
      host_bind
        ReadOnly
        Counted
        ExitCode
        (count_source cap plan source)
        (λcounted.
          host_bind
            ReadOnly
            Went
            ExitCode
            (print_counted plan source counted progress)
            (λwent.
              match went {
                GoneOn next ↦ wc_each cap plan next total rest;
                Halted last ↦ finish_without_reason ReadOnly b"wc" last
              }))
  }

-- After a source the run goes on, or standard output has ended it.
data Went = GoneOn Progress | Halted Report

proc print_counted
      (plan : Plan) (source : Source) (counted : Counted) (progress : Progress)
    : HostIO ReadOnly Went
    visits [Console] =
  match counted {
    MkCounted found problem ↦
      match progress {
        MkProgress total report ↦
          let sums : Sums =
            (match found {
              None ↦ no_sums;
              Some counts ↦ counts
            })
          in
            host_bind
              ReadOnly
              Sent
              Went
              (match found {
                None ↦ host_pure ReadOnly Sent (StillOpen report);
                Some _ ↦ print_source plan source sums report
              })
              (λsent.
                match sent {
                  RunEnds last ↦ host_pure ReadOnly Went (Halted last);
                  StillOpen later ↦
                    match problem {
                      None ↦
                        host_pure
                          ReadOnly
                          Went
                          (GoneOn (MkProgress (add_sums total sums) later));
                      Some message ↦
                        host_bind
                          ReadOnly
                          Report
                          Went
                          (complain ReadOnly b"wc" message later)
                          (λlast.
                            host_pure
                              ReadOnly
                              Went
                              (GoneOn (MkProgress (add_sums total sums) last)))
                    }
                })
      }
  }
```

## Reading

A file is read with `Capability.System.IO.foldFile`, and standard input with
`foldStdin`, 4096 bytes at a time. Both return the state they had reached when a
read fails, so what was counted before a failure is printed and is part of the
total. A second `-` finds standard input at its end and counts nothing.

An operand that cannot be opened has no line. One that opens and cannot be read,
such as a directory, has a line of zeros and a message.

```ken
proc count_source
      (cap : Cap ReadOnly) (plan : Plan) (source : Source)
    : HostIO ReadOnly Counted
    visits [FS, Console] =
  match plan {
    MkPlan columns posix _ _ ↦
      match source {
        Reported message ↦
          host_pure ReadOnly Counted (MkCounted (None Sums) (Some Bytes message));
        UnnamedInput ↦ count_stdin columns posix b"standard input";
        Named name ↦
          match name {
            b"-" ↦ count_stdin columns posix name;
            _ ↦
              host_bind
                ReadOnly
                (FileFold Tally)
                Counted
                (foldFile ReadOnly Tally cap name nothing_seen (count_chunk columns posix))
                (λfolded. host_pure ReadOnly Counted (counted name folded))
          }
      }
  }

proc count_stdin
      (columns : Columns) (posix : Bool) (name : Bytes)
    : HostIO ReadOnly Counted
    visits [Console] =
  host_bind
    ReadOnly
    (FileFold Tally)
    Counted
    (foldStdin ReadOnly Tally nothing_seen (count_chunk columns posix))
    (λfolded. host_pure ReadOnly Counted (counted name folded))

fn counted (name : Bytes) (folded : FileFold Tally) : Counted =
  match folded {
    FileFolded tally ↦ MkCounted (Some Sums (sums_of tally)) (None Bytes);
    FileUnopenable cause ↦
      MkCounted (None Sums) (Some Bytes (about name (io_error_text cause)));
    FileUnreadable tally failure ↦
      MkCounted
        (Some Sums (sums_of tally))
        (Some Bytes (about name (resource_error_text failure)));
    FileExceeded tally ↦
      MkCounted (Some Sums (sums_of tally)) (Some Bytes (about name too_large))
  }
```

GNU reads a list of names whole before it counts, if the list is a regular file of
at most 10 MiB. A failure there ends the run without a count. It reads any other
list as it goes: the names up to a failure are counted, and the columns are narrow,
because the sizes of the files are not known in time. Which of the two it is depends
on the list and not on how much of it was read, so the tool asks for its kind and
size. It asks through an open for metadata, which describes the file that a symbolic
link leads to.

`is_read_whole` decides, and a law states each of its three cases. The kernel does
not compute with `leq_int` on a size that is not known, so the laws about the size
take the comparison as their premise.

```ken
-- The names in a list, the message if it could not be read to its end, and
-- whether it is read as it goes. Or the message for a list that ends the run.
data Listing = Listed (List Bytes) (Option Bytes) Bool | Unlisted Bytes

proc names_from
      (cap : Cap ReadOnly) (origin : Bytes)
    : HostIO ReadOnly Listing
    visits [FS, Console] =
  match origin {
    b"" ↦ host_pure ReadOnly Listing (Unlisted (cannot_open origin IOError.NotFound));
    b"-" ↦
      host_bind
        ReadOnly
        (FileFold Names)
        Listing
        (foldStdin ReadOnly Names no_names read_names)
        (λfolded. host_pure ReadOnly Listing (listing origin folded False));
    _ ↦
      host_bind
        ReadOnly
        (FileFold Names)
        Listing
        (foldFile ReadOnly Names cap origin no_names read_names)
        (λfolded.
          host_bind
            ReadOnly
            (Result IOError FileMetadata)
            Listing
            (target_metadata ReadOnly cap origin)
            (λmetadata. host_pure ReadOnly Listing (listing origin folded (whole metadata))))
  }

fn listing (origin : Bytes) (folded : FileFold Names) (read_whole : Bool) : Listing =
  match folded {
    FileFolded names ↦ Listed (all_names names) (None Bytes) (bool_not read_whole);
    FileUnopenable cause ↦ Unlisted (cannot_open origin cause);
    FileUnreadable names failure ↦
      cut_short origin names (resource_error_text failure) read_whole;
    FileExceeded names ↦ cut_short origin names too_large read_whole
  }

fn cut_short (origin : Bytes) (names : Names) (why : Bytes) (read_whole : Bool) : Listing =
  match read_whole {
    False ↦ Listed (all_names names) (Some Bytes (read_error origin why)) True;
    True ↦
      Unlisted (bytes_concat b"cannot read file names from " (shell_escape_always_bytes origin))
  }

-- A list that cannot be described is read as it goes, as GNU does.
fn whole (metadata : Result IOError FileMetadata) : Bool =
  match metadata {
    Err _ ↦ False;
    Ok known ↦ is_read_whole (metadata_kind known) (metadata_size known)
  }

-- 10 MiB.
const largest_whole_list : Int = 10485760

-- Whether GNU reads a list of this kind and size whole before it counts.
fn is_read_whole (kind : FileKind) (size : Int) : Bool =
  match is_regular kind {
    False ↦ False;
    True ↦ leq_int size largest_whole_list
  }

fn is_regular (kind : FileKind) : Bool =
  match kind {
    FileKind.KFile ↦ True;
    FileKind.KDirectory ↦ False;
    FileKind.KSymlink ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

theorem a_list_that_cannot_be_described_is_not_read_whole
      (cause : IOError)
    : Equal Bool (whole (Err IOError FileMetadata cause)) False =
  Proved

theorem a_small_regular_list_is_read_whole
      (size : Int) (small : Equal Bool (leq_int size largest_whole_list) True)
    : Equal Bool (is_read_whole FileKind.KFile size) True =
  small

theorem a_large_regular_list_is_not_read_whole
      (size : Int) (large : Equal Bool (leq_int size largest_whole_list) False)
    : Equal Bool (is_read_whole FileKind.KFile size) False =
  large

theorem another_kind_of_list_is_not_read_whole
      (kind : FileKind) (size : Int) (other : Equal Bool (is_regular kind) False)
    : Equal Bool (is_read_whole kind size) False =
  cong
    Bool
    Bool
    (is_regular kind)
    False
    (λregular.
      match regular {
        False ↦ False;
        True ↦ leq_int size largest_whole_list
      })
    other

fn cannot_open (origin : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (around b"cannot open " (shell_escape_always_bytes origin) b" for reading: ")
    (io_error_text cause)

fn read_error (origin : Bytes) (why : Bytes) : Bytes =
  about origin (bytes_concat b"read error: " why)
```

## Output and messages

A name is printed raw after its counts, unless it holds an LF. Then it is
quoted, as every name is that needs it in a message. `Capability.Process.Report`
writes the lines and the messages, and gives the exit code. A failed write is
reported once, at the end, as `wc: write error`. If the reader of a pipe has gone,
the run ends at once and nothing is printed.

```ken
proc print_source
      (plan : Plan) (source : Source) (sums : Sums) (report : Report)
    : HostIO ReadOnly Sent
    visits [Console] =
  match plan {
    MkPlan columns _ when width ↦
      match is_only when {
        True ↦ host_pure ReadOnly Sent (StillOpen report);
        False ↦
          print_line
            (bytes_concat
              (count_line columns width sums)
              (match source {
                UnnamedInput ↦ b"";
                Reported _ ↦ b"";
                Named name ↦ bytes_concat b" " (line_name name)
              }))
            report
      }
  }

proc print_total
      (plan : Plan) (sums : Sums) (wanted : Bool) (report : Report)
    : HostIO ReadOnly Sent
    visits [Console] =
  match plan {
    MkPlan columns _ when width ↦
      match wanted {
        False ↦ host_pure ReadOnly Sent (StillOpen report);
        True ↦
          print_line
            (bytes_concat
              (count_line columns width sums)
              (match is_only when {
                True ↦ b"";
                False ↦ b" total"
              }))
            report
      }
  }

fn count_line (columns : Columns) (width : Int) (sums : Sums) : Bytes =
  match columns {
    MkColumns lines words chars octets widest ↦
      match sums {
        MkSums line_count word_count octet_count widest_line ↦
          spaced
            (column
              lines
              width
              line_count
              (column
                words
                width
                word_count
                (column
                  chars
                  width
                  octet_count
                  (column
                    octets
                    width
                    octet_count
                    (column widest width widest_line (Nil Bytes))))))
      }
  }

fn column (wanted : Bool) (width : Int) (count : Int) (later : List Bytes) : List Bytes =
  match wanted {
    False ↦ later;
    True ↦ Cons Bytes (right_aligned width (decimal_text count)) later
  }

fn spaced (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first rest ↦
      match rest {
        Nil ↦ first;
        Cons _ _ ↦ around first b" " (spaced rest)
      }
  }

-- No sum of sizes has more digits than there are spaces here.
fn right_aligned (width : Int) (digits : Bytes) : Bytes =
  match bytes_slice b"                                " 0
    (sub_int width (bytes_length digits)) {
    None ↦ digits;
    Some spaces ↦ bytes_concat spaces digits
  }

fn line_name (name : Bytes) : Bytes =
  match eq_int (scan_lines 0 (bytes_to_list name)) 0 {
    True ↦ name;
    False ↦ shell_escape_bytes name
  }

proc print_line (line : Bytes) (report : Report) : HostIO ReadOnly Sent visits [Console] =
  put_piece ReadOnly b"wc" losses_never_end (bytes_concat line b"\n") report

fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

const too_large : Bytes = b"File too large"
```

## Exit codes

- **0:** Every operand was counted, or `--help` or `--version` was printed.
- **1:** An option or operand was refused, an operand or F could not be opened
  or read, or standard output refused a write.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. All but the last six have test
rows:

- **Standard input that is a regular file** is aligned as a pipe is, because a
  program cannot ask for the size of its standard input. `wc < a` prints seven
  columns for each number, and `wc --files0-from=- < list` one. GNU uses the
  sizes in both.
- **`--help` and `--version`** print this tool's own text.
- **`--debug`** prints nothing. With `-l` GNU says on stderr which processor
  instructions it uses.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.
- **Names from standard input**, and from a list of more than 10 MiB, are all read
  before the first file is counted. GNU counts each file as its name arrives.
- **A list on standard input that is a regular file**, when a read fails, is
  treated as a pipe is: the names before the failure are counted, and the
  message is `wc: -: read error: REASON`. GNU counts nothing and prints
  `wc: cannot read file names from '-'`, but a program cannot ask what kind of
  file its standard input is.
- **The reason in a message about a list of more than 10 MiB** is the one the read
  failed with. GNU opens the names it has while it reads the list, and may print
  the reason of a later failure, such as `No such file or directory`.
- **Sizes out of reach.** An input that has not ended after 2^54 reads prints
  `File too large`.

## Memory and time

One run each with a debug build of `ken`, on a busy machine, of the same mixed
text of words and lines. The old tool is the one that this file replaces, which
took no options and kept `Data.Text.Lines.Counts`.

| Input | Old tool | This tool |
|---|---|---|
| 64 KiB | 77 MiB, 44 s | 80 MiB, 38 s |
| 256 KiB | 77 MiB, 140 s | 81 MiB, 114 s |

The memory is the peak resident size and does not grow with the file. It did not
grow in the old tool either: the evaluator holds a `Nat` in constant memory,
since `RT-NAT-EVAL-BINARY`. The time is processor time. About 12 s of each run
is checking the program. After that, an octet costs about 0.05 ms with `-c`, 0.13
ms with `-l`, 0.32 ms with `-w` or `-L`, and 0.39 ms with no option.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 60 s of processor time. The
  program equals `ken run` in exit status and output for 10 command lines: one and
  two FILEs, `-l`, `-w -L`, `-c`, `--total=only`, standard input, a missing FILE, a
  directory and an option it does not know. The rows of this tool's test run it
  under `ken run` only.
- **`Data.Text.Lines.Counts` does not fit.** Its separators do not include 0xA0
  and it has no line width, so the scans are written here. For
  `POSIXLY_CORRECT` they count what `count_bytes` counts.
- **`ken fmt` refuses a `match` on a `match` in parentheses.** The program
  checks, but the formatter stops with
  `formatter output does not parse: expected RParen, found RBrace`.
  `words_after` and `widths_after` are functions of their own for that reason.
