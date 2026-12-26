# `wc`: count lines, words and bytes

`wc [OPTION]... [FILE]...` prints the counts of each FILE and a total, as GNU
`wc` does with `LC_ALL=C`. With no FILE, or where FILE is `-`, it counts
standard input. Run it from the directory that holds the files:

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
3. [Long options](#long-options)
4. [Counting](#counting)
5. [Names from a file](#names-from-a-file)
6. [The width of the columns](#the-width-of-the-columns)
7. [The operands in turn](#the-operands-in-turn)
8. [Reading](#reading)
9. [Output and messages](#output-and-messages)
10. [Exit codes](#exit-codes)
11. [Divergences from GNU](#divergences-from-gnu)
12. [Memory and time](#memory-and-time)
13. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial FollowWithinScope`: it
can read files under the working directory and cannot write them, and it follows
a symbolic link that stays under that directory. The environment matters for one
name only, `POSIXLY_CORRECT`. If it is there, even empty, the first operand ends
the options and the byte 0xA0 does not separate words.

```ken
program capabilities FS APartial FollowWithinScope

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.IO
  (FileExceeded, FileFold, FileFolded, FileUnopenable, FileUnreadable, foldFile, foldStdin)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    resourceMetadata,
    withResource)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Core.Logic.Transport (cong)

import Data.Collections.Derived (filter, list_append)

import Data.Filesystem.Metadata (metadata_kind, metadata_size)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          let posix : Bool =
            is_set b"POSIXLY_CORRECT" env
          in
            match read_options posix no_settings argv {
              Err ending ↦ finish_early ending;
              Ok settings ↦ wc_settled cap posix settings
            }
      }
  }

fn is_set (name : Bytes) (env : List (Prod Bytes Bytes)) : Bool =
  match env {
    Nil ↦ False;
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦
          match bytes_deceq_eq key name {
            True ↦ True;
            False ↦ is_set name rest
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, as in `-lw`.
The arguments are read in order. The first `--help`, `--version` or refused
option ends the reading, before any file is opened.

```ken
-- Whether to print lines, words, characters, bytes and the widest line.
data Columns = MkColumns Bool Bool Bool Bool Bool

data Column = LinesColumn | WordsColumn | CharsColumn | BytesColumn | WidestColumn

data When = Auto | Always | Only | Never

-- The columns, when to print the total, F, and the operands, newest first.
data Settings = MkSettings Columns When (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings (MkColumns False False False False False) Auto (None Bytes) (Nil Bytes)

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

data Valued = TotalOption | NamesOption

-- What one argument leaves: settings to go on with, an option that still needs
-- its value with the message for a missing one, or the end of the run.
data Step = Continue Settings | WantsValue Valued Settings Bytes | Stop Ending

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Ending Settings (with_operands seen argv);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Ending Settings (with_operands seen rest);
        ShortOptions letters ↦
          match read_letters seen letters {
            Err ending ↦ Err Ending Settings ending;
            Ok settings ↦ read_options posix settings rest
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options posix settings rest;
            WantsValue option settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings (Refusal missing);
                Cons value more ↦
                  match with_value option settings value {
                    Err ending ↦ Err Ending Settings ending;
                    Ok changed ↦ read_options posix changed more
                  }
              }
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Operand;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption name
                  };
                _ ↦ ShortOptions rest
              }
          };
        _ ↦ Operand
      }
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Result Ending Settings =
  match letters {
    Nil ↦ Ok Ending Settings seen;
    Cons letter more ↦
      match letter {
        76 ↦ read_letters (with_column WidestColumn seen) more;
        99 ↦ read_letters (with_column BytesColumn seen) more;
        108 ↦ read_letters (with_column LinesColumn seen) more;
        109 ↦ read_letters (with_column CharsColumn seen) more;
        119 ↦ read_letters (with_column WordsColumn seen) more;
        _ ↦
          Err
            Ending
            Settings
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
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

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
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
    (bytes_concat
      (bytes_concat what (around b" argument " (quote_operand_bytes value) b" for '--total'"))
      b"\nValid arguments are:\n  - 'auto'\n  - 'always'\n  - 'only'\n  - 'never'")

fn is_start_of (start : Bytes) (text : Bytes) : Bool =
  match bytes_slice text 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'wc --help' for more information.")
```

## Long options

A long option may be shortened to any prefix that fits one name only, so `--lin`
is `--lines`. The table is in the order in which GNU lists the names when a
prefix is ambiguous.

```ken
data LongKind = LongColumn Column | LongValued Valued | LongIgnored | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--bytes" (LongColumn BytesColumn))
    (Cons LongName (MkLongName b"--chars" (LongColumn CharsColumn))
    (Cons LongName (MkLongName b"--lines" (LongColumn LinesColumn))
    (Cons LongName (MkLongName b"--words" (LongColumn WordsColumn))
    (Cons LongName (MkLongName b"--debug" LongIgnored)
    (Cons LongName (MkLongName b"--files0-from" (LongValued NamesOption))
    (Cons LongName (MkLongName b"--max-line-length" (LongColumn WidestColumn))
    (Cons LongName (MkLongName b"--total" (LongValued TotalOption))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"wc (Ken examples)\n"))
    (Nil LongName))))))))))

-- A long option's name without its dashes, and what follows the first `=`.
data Long = MkLong (List UInt8) (Option Bytes)

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) (None Bytes);
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) (Some Bytes (list_to_bytes rest));
        _ ↦
          match split_value rest {
            MkLong name value ↦ MkLong (Cons UInt8 first name) value
          }
      }
  }

-- No name starts with another, so a full name is a prefix of itself only.
fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Stop (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Stop
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ is_start_of start name
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }

fn chosen (seen : Settings) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongValued option ↦
          match value {
            None ↦
              WantsValue
                option
                seen
                (refusal_text (misuse (around b"option '" name b"' requires an argument")));
            Some given ↦
              match with_value option seen given {
                Err ending ↦ Stop ending;
                Ok settings ↦ Continue settings
              }
          };
        LongColumn column ↦ without_value name value (Continue (with_column column seen));
        LongIgnored ↦ without_value name value (Continue seen);
        LongText text ↦ without_value name value (Stop (OwnText text))
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

fn refusal_text (ending : Ending) : Bytes =
  match ending {
    Refusal text ↦ text;
    OwnText text ↦ text
  }

const help_text : Bytes =
  joined
    (Cons Bytes b"usage: wc [OPTION]... [FILE]...\n"
    (Cons Bytes b"       wc [OPTION]... --files0-from=F\n"
    (Cons Bytes b"Count each FILE, or standard input for - or no FILE. The default is -lwc.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -l, --lines            print the number of line ends\n"
    (Cons Bytes b"  -w, --words            print the number of words\n"
    (Cons Bytes b"  -m, --chars            print the number of characters, which are bytes\n"
    (Cons Bytes b"  -c, --bytes            print the number of bytes\n"
    (Cons Bytes b"  -L, --max-line-length  print the width of the widest line\n"
    (Cons Bytes b"      --total=WHEN       print a total: auto, always, only or never\n"
    (Cons
      Bytes
      b"      --files0-from=F    count the files named in F, each name ended by NUL;\n"
    (Cons Bytes b"                         with - the names come from standard input\n"
    (Cons Bytes b"      --debug            ignored\n"
    (Cons Bytes b"      --help             print this text\n"
    (Cons Bytes b"      --version          print the tool's name\n"
    (Nil Bytes))))))))))))))))

fn joined (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first more ↦ bytes_concat first (joined more)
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

fn name_of (current : List UInt8) : Bytes = list_to_bytes (turned UInt8 current (Nil UInt8))

fn all_names (seen : Names) : List Bytes =
  match seen {
    MkNames names current ↦
      match current {
        Nil ↦ turned Bytes names (Nil Bytes);
        Cons _ _ ↦ turned Bytes (Cons Bytes (name_of current) names) (Nil Bytes)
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
        (joined
          (Cons Bytes (shell_escape_bytes origin)
          (Cons Bytes b":"
          (Cons Bytes (decimal place)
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

fn turned (a : Type) (items : List a) (later : List a) : List a =
  match items {
    Nil ↦ later;
    Cons item rest ↦ turned a rest (Cons a item later)
  }
```

## The width of the columns

Every number in a run is right-aligned to one width, which is fixed before
anything is counted. It is 1 if there can be only one number, for
`--total=only`, and if the names came from standard input or from another list
that is not read whole first. Otherwise it is the
number of digits in the sum of the sizes of the regular files, and at least 7 if
an operand is something else that exists, such as a directory, a symbolic link or
standard input. Only the files' metadata is read for this, so a file that cannot be opened
counts too.

```ken
-- The columns, whether 0xA0 is part of a word, when to print the total, and
-- the width.
data Plan = MkPlan Columns Bool When Int

proc planned_width
      (cap : Cap APartial) (least : Int) (sizes : Int) (sources : List Source)
    : HostIO APartial Int
    visits [FS] =
  match sources {
    Nil ↦ host_pure APartial Int (larger least (bytes_length (decimal sizes)));
    Cons source rest ↦
      match source {
        UnnamedInput ↦ planned_width cap 7 sizes rest;
        Reported _ ↦ planned_width cap least sizes rest;
        Named name ↦
          match name {
            b"-" ↦ planned_width cap 7 sizes rest;
            _ ↦
              host_bind
                APartial
                (Result FileError FileMetadata)
                Int
                (host_fs
                  APartial
                  (Result FileError FileMetadata)
                  (file_metadata APartial cap name))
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

fn regular_size (observed : Result FileError FileMetadata) : Extent =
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

fn both (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ b;
    False ↦ False
  }
```

## The operands in turn

`wc_settled` finds out what to count. Then `wc_each` counts one source after
another, printing each line as soon as it is known. An error is reported and the
run goes on. If standard output refuses a line, the later ones are not written,
but the sources are still read, so that their errors are reported as well.

```ken
proc wc_settled
      (cap : Cap APartial) (posix : Bool) (settings : Settings)
    : HostIO APartial ExitCode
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
            match turned Bytes operands (Nil Bytes) {
              Cons operand _ ↦
                finish_early
                  (misuse
                    (around
                      b"extra operand "
                      (shell_escape_always_bytes operand)
                      b"\nfile operands cannot be combined with --files0-from"));
              Nil ↦
                host_bind
                  APartial
                  Listing
                  ExitCode
                  (names_from cap origin)
                  (λlisting.
                    match listing {
                      Unlisted problem ↦ complain problem;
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
      match either lines (either words (either chars (either octets widest))) {
        True ↦ columns;
        False ↦ MkColumns True True False True False
      }
  }

proc wc_sources
      (cap : Cap APartial)
      (columns : Columns)
      (posix : Bool)
      (when : When)
      (as_it_goes : Bool)
      (sources : List Source)
      (problem : Option Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    Int
    ExitCode
    (match either
      (either as_it_goes (is_only when))
      (both (is_single sources) (has_one_column columns)) {
      True ↦ host_pure APartial Int 1;
      False ↦ planned_width cap 1 0 sources
    })
    (λwidth.
      wc_each
        cap
        (MkPlan columns posix when width)
        (MkProgress no_sums True Open)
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

-- Open: every line so far was written. Refused: one was not. Gone: nobody
-- reads standard output any more.
data Output = Open | Refused | Gone

-- The total so far, whether every source was read, and standard output.
data Progress = MkProgress Sums Bool Output

-- What came of one source: the counts, if it could be opened, and a message.
data Counted = MkCounted (Option Sums) (Option Bytes)

proc wc_each
      (cap : Cap APartial)
      (plan : Plan)
      (progress : Progress)
      (total : Bool)
      (sources : List Source)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match sources {
    Nil ↦
      match progress {
        MkProgress sums fine output ↦
          host_bind
            APartial
            Output
            ExitCode
            (print_total plan sums total output)
            (λlast. finish fine last)
      };
    Cons source rest ↦
      host_bind
        APartial
        Counted
        ExitCode
        (count_source cap plan source)
        (λcounted.
          host_bind
            APartial
            Progress
            ExitCode
            (print_counted plan source counted progress)
            (λnext.
              match next {
                MkProgress _ _ output ↦
                  match output {
                    Open ↦ wc_each cap plan next total rest;
                    Refused ↦ wc_each cap plan next total rest;
                    Gone ↦ finish False Gone
                  }
              }))
  }

proc finish (fine : Bool) (output : Output) : HostIO APartial ExitCode visits [Console] =
  match output {
    Gone ↦ host_pure APartial ExitCode (ExitCode.Failure 1);
    Refused ↦ complain b"write error";
    Open ↦
      host_pure
        APartial
        ExitCode
        (match fine {
          True ↦ ExitCode.Success;
          False ↦ ExitCode.Failure 1
        })
  }

proc print_counted
      (plan : Plan) (source : Source) (counted : Counted) (progress : Progress)
    : HostIO APartial Progress
    visits [Console] =
  match counted {
    MkCounted found problem ↦
      match progress {
        MkProgress total fine output ↦
          let sums : Sums =
            (match found {
              None ↦ no_sums;
              Some counts ↦ counts
            })
          in
            host_bind
              APartial
              Output
              Progress
              (match found {
                None ↦ host_pure APartial Output output;
                Some _ ↦ print_source plan source sums output
              })
              (λsent.
                match problem {
                  None ↦
                    host_pure APartial Progress (MkProgress (add_sums total sums) fine sent);
                  Some message ↦
                    host_bind
                      APartial
                      (Result IOError Unit)
                      Progress
                      (report message)
                      (λ_.
                        host_pure
                          APartial
                          Progress
                          (MkProgress (add_sums total sums) False sent))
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
      (cap : Cap APartial) (plan : Plan) (source : Source)
    : HostIO APartial Counted
    visits [FS, Console] =
  match plan {
    MkPlan columns posix _ _ ↦
      match source {
        Reported message ↦
          host_pure APartial Counted (MkCounted (None Sums) (Some Bytes message));
        UnnamedInput ↦ count_stdin columns posix b"standard input";
        Named name ↦
          match name {
            b"-" ↦ count_stdin columns posix name;
            _ ↦
              host_bind
                APartial
                (FileFold Tally)
                Counted
                (foldFile APartial Tally cap name nothing_seen (count_chunk columns posix))
                (λfolded. host_pure APartial Counted (counted name folded))
          }
      }
  }

proc count_stdin
      (columns : Columns) (posix : Bool) (name : Bytes)
    : HostIO APartial Counted
    visits [Console] =
  host_bind
    APartial
    (FileFold Tally)
    Counted
    (foldStdin APartial Tally nothing_seen (count_chunk columns posix))
    (λfolded. host_pure APartial Counted (counted name folded))

fn counted (name : Bytes) (folded : FileFold Tally) : Counted =
  match folded {
    FileFolded tally ↦ MkCounted (Some Sums (sums_of tally)) (None Bytes);
    FileUnopenable cause ↦
      MkCounted (None Sums) (Some Bytes (about name (io_error_text cause)));
    FileUnreadable tally failure ↦
      MkCounted (Some Sums (sums_of tally)) (Some Bytes (about name (resource_reason failure)));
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
      (cap : Cap APartial) (origin : Bytes)
    : HostIO APartial Listing
    visits [FS, Console] =
  match origin {
    b"" ↦ host_pure APartial Listing (Unlisted (cannot_open origin IOError.NotFound));
    b"-" ↦
      host_bind
        APartial
        (FileFold Names)
        Listing
        (foldStdin APartial Names no_names read_names)
        (λfolded. host_pure APartial Listing (listing origin folded False));
    _ ↦
      host_bind
        APartial
        (FileFold Names)
        Listing
        (foldFile APartial Names cap origin no_names read_names)
        (λfolded.
          host_bind
            APartial
            (Option FileMetadata)
            Listing
            (described cap origin)
            (λmetadata. host_pure APartial Listing (listing origin folded (whole metadata))))
  }

fn listing (origin : Bytes) (folded : FileFold Names) (read_whole : Bool) : Listing =
  match folded {
    FileFolded names ↦ Listed (all_names names) (None Bytes) (negated read_whole);
    FileUnopenable cause ↦ Unlisted (cannot_open origin cause);
    FileUnreadable names failure ↦ cut_short origin names (resource_reason failure) read_whole;
    FileExceeded names ↦ cut_short origin names too_large read_whole
  }

fn cut_short (origin : Bytes) (names : Names) (why : Bytes) (read_whole : Bool) : Listing =
  match read_whole {
    False ↦ Listed (all_names names) (Some Bytes (read_error origin why)) True;
    True ↦
      Unlisted (bytes_concat b"cannot read file names from " (shell_escape_always_bytes origin))
  }

-- A list that cannot be described is read as it goes, as GNU does.
fn whole (metadata : Option FileMetadata) : Bool =
  match metadata {
    None ↦ False;
    Some known ↦ is_read_whole (metadata_kind known) (metadata_size known)
  }

proc described
      (cap : Cap APartial) (origin : Bytes)
    : HostIO APartial (Option FileMetadata)
    visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult ResourceError FileMetadata))
    (Option FileMetadata)
    (withResource
      APartial
      ResourceError
      FileMetadata
      cap
      origin
      ResourceOpenMode.ResourceMetadata
      describe)
    (λopened.
      host_pure
        APartial
        (Option FileMetadata)
        (match opened {
          Err _ ↦ None FileMetadata;
          Ok bracket ↦
            match bracket {
              ResourceBracketOk metadata ↦ Some FileMetadata metadata;
              ResourceBracketBodyError _ ↦ None FileMetadata;
              ResourceBracketReleaseError _ ↦ None FileMetadata;
              ResourceBracketBodyAndReleaseError _ _ ↦ None FileMetadata
            }
        }))

proc describe
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult ResourceError FileMetadata)
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError FileMetadata)
    (ResourceBodyResult ResourceError FileMetadata)
    (resourceMetadata APartial file)
    (λanswer.
      host_pure
        APartial
        (ResourceBodyResult ResourceError FileMetadata)
        (match answer {
          Err e ↦ ResourceBodyErr ResourceError FileMetadata e;
          Ok metadata ↦ ResourceBodyOk ResourceError FileMetadata metadata
        }))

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

fn negated (value : Bool) : Bool =
  match value {
    True ↦ False;
    False ↦ True
  }

theorem a_list_that_cannot_be_described_is_not_read_whole
    : Equal Bool (whole (None FileMetadata)) False =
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
quoted, as every name is that needs it in a message. A failed write is reported
once, at the end, as `wc: write error`. If the reader of a pipe has gone, the
run ends at once and nothing is printed.

```ken
proc print_source
      (plan : Plan) (source : Source) (sums : Sums) (output : Output)
    : HostIO APartial Output
    visits [Console] =
  match plan {
    MkPlan columns _ when width ↦
      match is_only when {
        True ↦ host_pure APartial Output output;
        False ↦
          print_line
            (bytes_concat
              (count_line columns width sums)
              (match source {
                UnnamedInput ↦ b"";
                Reported _ ↦ b"";
                Named name ↦ bytes_concat b" " (line_name name)
              }))
            output
      }
  }

proc print_total
      (plan : Plan) (sums : Sums) (wanted : Bool) (output : Output)
    : HostIO APartial Output
    visits [Console] =
  match plan {
    MkPlan columns _ when width ↦
      match wanted {
        False ↦ host_pure APartial Output output;
        True ↦
          print_line
            (bytes_concat
              (count_line columns width sums)
              (match is_only when {
                True ↦ b"";
                False ↦ b" total"
              }))
            output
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
    True ↦ Cons Bytes (right_aligned width (decimal count)) later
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

-- A number has at most as many digits as the longest row of spaces here: a
-- width is 7 or the length of a `decimal`, which writes 16 digits.
fn right_aligned (width : Int) (digits : Bytes) : Bytes =
  match bytes_slice b"                " 0 (sub_int width (bytes_length digits)) {
    None ↦ digits;
    Some spaces ↦ bytes_concat spaces digits
  }

fn line_name (name : Bytes) : Bytes =
  match eq_int (scan_lines 0 (bytes_to_list name)) 0 {
    True ↦ name;
    False ↦ shell_escape_bytes name
  }

fn decimal (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))

proc print_line (line : Bytes) (output : Output) : HostIO APartial Output visits [Console] =
  match output {
    Refused ↦ host_pure APartial Output Refused;
    Gone ↦ host_pure APartial Output Gone;
    Open ↦ put (bytes_concat line b"\n")
  }

proc put (text : Bytes) : HostIO APartial Output visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Output
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure
        APartial
        Output
        (match written {
          Ok _ ↦ Open;
          Err cause ↦
            match is_broken_pipe cause {
              True ↦ Gone;
              False ↦ Refused
            }
        }))

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno 32
  }

proc finish_early (ending : Ending) : HostIO APartial ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦ host_bind APartial Output ExitCode (put text) (λoutput. finish True output)
  }

-- Writes `wc: ` and the message to stderr.
proc report (message : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"wc: " message b"\n"))

-- Reports the message and exits with 1, whether or not it could be written.
proc complain (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))

fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

const too_large : Bytes = b"File too large"

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }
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
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leads out of that directory fail with
  `Capability denied`. GNU follows them.
- **A symbolic link** makes the columns at least seven wide, because
  `file_metadata` describes the link itself. GNU uses the size of the file that
  the link leads to.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **A named pipe** has a line of zeros and the message `Illegal seek`, because
  `foldFile` reads at an offset. GNU counts it. Standard input may be a pipe.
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

- **The native build gave no answer.** `ken native-build` was stopped after 51
  minutes of processor time, with no program and no diagnostic. Its memory stayed
  at 370 MB. Without the option loop this tool still had no answer after 10
  minutes. The cause is not known. The tool runs in the interpreter and makes no
  native claim.
- **`Data.Text.Lines.Counts` does not fit.** Its separators do not include 0xA0
  and it has no line width, so the scans are written here. For
  `POSIXLY_CORRECT` they count what `count_bytes` counts.
- **One pattern in each `match` for a lookup.** In `is_set`, the arm
  `Cons (MkProd key _) rest` would double the time of a `ken run` for each
  further entry of the environment.
- **`ken fmt` refuses a `match` on a `match` in parentheses.** The program
  checks, but the formatter stops with
  `formatter output does not parse: expected RParen, found RBrace`.
  `words_after` and `widths_after` are functions of their own for that reason.
- **Copied code.** The option loop follows `examples/cat`, and `is_set` follows
  `examples/env`. No catalog package holds an option parser.
