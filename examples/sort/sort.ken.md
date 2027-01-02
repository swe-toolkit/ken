# `sort`: order, check and merge lines

`sort [OPTION]... [FILE]...` writes the lines of every FILE, sorted together, to
standard output, as GNU `sort` 9.7 does with `LC_ALL=C`. With no FILE, or where
FILE is `-`, it reads standard input. Run it from the directory that holds the
files:

```sh
ken run examples/sort/sort.ken.md -- [OPTION]... [FILE]...
```

| Option | Effect |
|---|---|
| `-k KEY`, `--key=KEY` | compare this part of the lines; may be given several times |
| `-t C`, `--field-separator=C` | fields end at the octet C, not where blanks begin |
| `-n`, `--numeric-sort` | compare by the number at the start |
| `-h`, `--human-numeric-sort` | compare numbers with a size letter, as `2K` and `1G` |
| `-g`, `--general-numeric-sort` | compare numbers as `1.5e-2`, `0x1F`, `inf` and `nan` |
| `-M`, `--month-sort` | compare by the name of a month, as `JAN` |
| `-V`, `--version-sort` | compare with runs of digits as numbers |
| `-R`, `--random-sort` | a random order that keeps lines with equal keys together |
| `--random-source=FILE` | take the random octets from FILE; the same octets give the same order |
| `--sort=WORD` | the same as the option for `numeric`, `human-numeric`, `general-numeric`, `month`, `version` or `random` |
| `-b`, `--ignore-leading-blanks` | leave out blanks at the start |
| `-d`, `--dictionary-order` | compare only blanks, letters and digits |
| `-i`, `--ignore-nonprinting` | compare only printable characters |
| `-f`, `--ignore-case` | compare `a` to `z` as `A` to `Z` |
| `-r`, `--reverse` | the largest first |
| `-s`, `--stable` | leave lines with equal keys in their order |
| `-u`, `--unique` | keep the first of the lines that compare equal |
| `-c`, `--check` | write nothing, but say where the input is not in order |
| `-C`, `--check=quiet` | the same without a message |
| `-m`, `--merge` | merge inputs that are sorted already |
| `-o FILE`, `--output=FILE` | write to FILE, which may be an input too |
| `-z`, `--zero-terminated` | lines end with NUL, not with LF |
| `--files0-from=FILE` | sort the files that FILE names, each name ended by NUL |
| `--debug` | mark the part of each line that is compared, and warn of doubtful options |
| `--help`, `--version` | print this tool's text and exit |

`-S`, `-T`, `--parallel`, `--batch-size` and `--compress-program` set how GNU
`sort` uses memory, disks and processors. Their arguments are checked and have
no other effect. Two old forms are taken too: `+N -M` for `-k`, and `-y` with or
without a number, which does nothing. These are all the options of GNU `sort`.

All these orders are [one order](#one-order), made from the options and proved
to be total and transitive. So the result is the one of the catalog's reference
sort, and lines that compare equal keep their order.

## Contents

1. [The program](#the-program)
2. [Options and operands](#options-and-operands)
3. [Options with a value](#options-with-a-value)
4. [The help](#the-help)
5. [Numbers in options](#numbers-in-options)
6. [How a key is written](#how-a-key-is-written)
7. [What the options ask for](#what-the-options-ask-for)
8. [Where a key is in a line](#where-a-key-is-in-a-line)
9. [What a key is worth](#what-a-key-is-worth)
10. [Floating numbers](#floating-numbers)
11. [Random order](#random-order)
12. [What `--debug` marks](#what---debug-marks)
13. [What `--debug` warns of](#what---debug-warns-of)
14. [One order](#one-order)
15. [Sorting, merging and checking](#sorting-merging-and-checking)
16. [Lines from chunks](#lines-from-chunks)
17. [File names from a file](#file-names-from-a-file)
18. [Reading](#reading)
19. [Writing](#writing)
20. [Messages](#messages)
21. [Exit codes](#exit-codes)
22. [Divergences from GNU](#divergences-from-gnu)
23. [Time and memory](#time-and-memory)
24. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`: it
reads files and creates or replaces the one of `-o`, wherever its user may, and
it follows every symbolic link. `RootExecution Allow` lets root run it.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Algorithm.Sorting.Comparators
  (Total, Transitive, all_equivalent, by_key, then_by, turned)

import Algorithm.Sorting.Dedup (dedup)

import Algorithm.Sorting.MergeSort (merge, merge_sort, merge_sort_agrees)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Filesystem.TreeWalk (target_metadata)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_entropy, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    EndedByDashes,
    EndedByOperand,
    Ending,
    HelpLine,
    MkDescribed,
    MkRefused,
    OptionsEnd,
    OwnText,
    Refusal,
    RefusalWith,
    ValueMayFollow,
    ValueMustFollow,
    Valueless,
    help_column,
    help_text,
    letter,
    letter_and_name,
    misuse,
    only_letter,
    only_name,
    option_lines,
    read_described_with_own_operands)

import Capability.Process.Report (finish_early_with, stop_with)

import Capability.Process.Word (MkWord, Word, by_word)

import Capability.System.Buffer (BufferHandle)

import Capability.System.Entropy (random_bytes)

import Capability.System.ErrorText
  (errno_text, io_error_errno, io_error_text, resource_io_error)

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
    repeat_turns,
    setLength,
    writeNextBytes)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    resourceMetadata,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses
  (DecEq_instance_UInt8,
    Ord,
    Ord_instance_Int,
    Ord_instance_List,
    bool_and,
    bool_not,
    bool_or,
    bytes_deceq_eq,
    bytes_ord_leq,
    uint8_deceq_eq)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (around, bytes_join, one_octet)

import Data.Binary.BytesPrefix (starts_with)

import Data.Collections.Derived (contains, eq_from_ord, filter, list_append, map, reverse, sort)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

import Data.Text.VersionOrder (version_key)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_arguments (rules_of env) argv {
            Err ending ↦ finish_early_with FullAccess b"sort" 2 ending;
            Ok settings ↦ with_buffer (run cap settings)
          }
      }
  }

-- The names of --files0-from are read first. Then the options are looked at together, and
-- --debug warns. Then the random octets are read, and the operands are looked at.
proc run
      (cap : Cap FullAccess) (settings : Settings) (buffer : BufferHandle)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result Ending Settings)
    ExitCode
    (with_named_inputs cap buffer settings)
    (λnamed.
      match named {
        Err ending ↦ finish_early_with FullAccess b"sort" 2 ending;
        Ok whole ↦
          match keys_of whole {
            Err ending ↦ finish_early_with FullAccess b"sort" 2 ending;
            Ok keys ↦
              host_bind
                FullAccess
                (Result IOError Unit)
                ExitCode
                (warn whole keys)
                (λ_. run_with cap buffer whole keys)
          }
      })

proc run_with
      (cap : Cap FullAccess)
      (buffer : BufferHandle)
      (settings : Settings)
      (keys : List Lettered)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result Bytes Int)
    ExitCode
    (random_number cap buffer settings keys)
    (λread.
      match read {
        Err problem ↦ stop_with FullAccess b"sort" 2 problem;
        Ok random ↦
          match job_of settings keys random {
            Err ending ↦ finish_early_with FullAccess b"sort" 2 ending;
            Ok job ↦ run_job cap job buffer
          }
      })
```

## Options and operands

Options and operands may come in any order. The arguments are read from left to
right, and the first one that is refused ends the run. After `--` every argument
is an operand, and a lone `-` is one anywhere.

Two names in the environment change this. `POSIXLY_CORRECT` counts if it is set,
even to nothing, and `_POSIX2_VERSION` if it is a number from 200112 to 200808.

- **`POSIXLY_CORRECT` alone:** the first operand ends the options. After it only
  `-o` with a name is still one, and not even that after `--`, `-c` or `-C`.
- **`_POSIX2_VERSION` alone:** `+N` is a file name, unless an end `-M` follows.
  After one such pair, every later `+N` is a key.
- **Both:** the first operand ends the options, `-o` too, and `+N` is always a
  file name.

```ken
-- When `+N` is a key: always, only with an end after it, or never.
data OldKeys = AlwaysKey | KeyWithEnd | NeverKey

-- Whether an operand ends the options, and when `+N` is a key.
data Rules = MkRules Bool OldKeys

fn rules_of (env : List (Prod Bytes Bytes)) : Rules =
  let posix : Bool =
    is_some Bytes (environment_value b"POSIXLY_CORRECT" env)
  in
    MkRules
      posix
      (match is_newer_version (environment_value b"_POSIX2_VERSION" env) {
        False ↦ AlwaysKey;
        True ↦
          match posix {
            True ↦ NeverKey;
            False ↦ KeyWithEnd
          }
      })

fn is_newer_version (held : Option Bytes) : Bool =
  match held {
    None ↦ False;
    Some text ↦
      match count_at (bytes_to_list text) {
        NoCount ↦ False;
        MkCount version rest ↦
          bool_and (is_empty rest) (bool_and (leq_int 200112 version) (leq_int version 200808))
      }
  }

fn is_empty (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons _ _ ↦ False
  }
```

`Capability.Process.Options` reads the arguments and makes the lines of `--help`
from `options`. They stand in the order in which GNU lists the names if a start
fits several. `+N` is no option by its rules, so the tool claims it, and what
belongs to it.

Every option without a value is kept as its letter. The letters, the keys and
the operands are held with the last one first.

```ken
-- The letters, the keys, the separator, the other choices, and the operands.
data Settings = MkSettings (List UInt8) (List Key) (Option UInt8) Choices (List Bytes)

-- The file of -o, the program of --compress-program, the files of --random-source and
-- --files0-from, and whether there is a --debug.
data Choices = MkChoices (Option Bytes) (Option Bytes) (Option Bytes) (Option Bytes) Bool

const no_settings : Settings =
  MkSettings
    (Nil UInt8)
    (Nil Key)
    (None UInt8)
    (MkChoices (None Bytes) (None Bytes) (None Bytes) (None Bytes) False)
    (Nil Bytes)

-- Why an argument ends the run. The exit code is 2.
fn trouble (problem : Bytes) : Ending = Refusal problem

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings letters keys separator choices operands ↦
      MkSettings letters keys separator choices (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (operands : List Bytes) : Settings =
  match operands {
    Nil ↦ seen;
    Cons first rest ↦ with_operands (with_operand seen first) rest
  }

fn with_key (seen : Settings) (key : Key) : Settings =
  match seen {
    MkSettings letters keys separator choices operands ↦
      MkSettings letters (Cons Key key keys) separator choices operands
  }
```

The options by name. Letters may share an argument. `-c` and `-C` exclude each
other at once.

```ken
-- The tables of the help, and one that has no line there.
data Topic = Compared | Ordered | DoneWith | WithoutEffect | Own | Unlisted

-- The tool's own name for each option. OldSize is `-y`.
data Meaning =
  Sets UInt8
  | Takes Valued
  | ChecksBy
  | WarnsOfDoubt
  | OldSize
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'b'
      Proved
      b"--ignore-leading-blanks"
      Valueless
      b"leave out blanks at the start"
      (Sets 98))
  (Cons
    (Described Meaning)
    (only_letter Meaning 'c' Proved Valueless b"say where the input is not in order" (Sets 99))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Nil UInt8)
      (Cons Bytes b"--check" (Nil Bytes))
      (ValueMayFollow b"WORD")
      (Cons Bytes b"the same, or by the exit code only;"
      (Cons Bytes b"WORD: diagnose-first, quiet or silent"
      (Nil Bytes)))
      ChecksBy)
  (Cons
    (Described Meaning)
    (only_letter Meaning 'C' Proved Valueless b"the same as --check=quiet" (Sets 67))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--compress-program"
      (ValueMustFollow b"PROGRAM")
      b"compress temporary files with PROGRAM"
      (Takes CompressProgram))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Nil UInt8)
      (Cons Bytes b"--debug" (Nil Bytes))
      Valueless
      (Cons Bytes b"mark the part of each line that is compared,"
      (Cons Bytes b"and warn of doubtful options"
      (Nil Bytes)))
      WarnsOfDoubt)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'd'
      Proved
      b"--dictionary-order"
      Valueless
      b"only blanks, letters and digits"
      (Sets 100))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'f'
      Proved
      b"--ignore-case"
      Valueless
      b"small letters as large ones"
      (Sets 102))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Nil UInt8)
      (Cons Bytes b"--files0-from" (Nil Bytes))
      (ValueMustFollow b"FILE")
      (Cons Bytes b"sort the files that FILE names, each name"
      (Cons Bytes b"ended by NUL; for -, read standard input"
      (Nil Bytes)))
      (Takes NamesFile))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'g'
      Proved
      b"--general-numeric-sort"
      Valueless
      b"by numbers as 1e3, 0x1F, inf and nan"
      (Sets 103))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'i'
      Proved
      b"--ignore-nonprinting"
      Valueless
      b"only printable characters"
      (Sets 105))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'k' Proved) (Nil UInt8))
      (Cons Bytes b"--key" (Nil Bytes))
      (ValueMustFollow b"F[.C][LETTERS][,F[.C][LETTERS]]")
      (Cons Bytes b"from field F, octet C, to field F,"
      (Cons Bytes b"octet C; LETTERS are bdfghiMnRrV"
      (Nil Bytes)))
      (Takes KeyText))
  (Cons
    (Described Meaning)
    (letter_and_name Meaning 'm' Proved b"--merge" Valueless b"merge sorted files" (Sets 109))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'M'
      Proved
      b"--month-sort"
      Valueless
      b"by months, as JAN"
      (Sets 77))
  (Cons
    (Described Meaning)
    (letter_and_name Meaning 'n' Proved b"--numeric-sort" Valueless b"by numbers" (Sets 110))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'h'
      Proved
      b"--human-numeric-sort"
      Valueless
      b"by numbers with a size letter, as 2K"
      (Sets 104))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'V'
      Proved
      b"--version-sort"
      Valueless
      b"with runs of digits as numbers"
      (Sets 86))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'R'
      Proved
      b"--random-sort"
      Valueless
      b"at random, with equal keys together"
      (Sets 82))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--random-source"
      (ValueMustFollow b"FILE")
      b"take 16 random octets from FILE"
      (Takes RandomSource))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Nil UInt8)
      (Cons Bytes b"--sort" (Nil Bytes))
      (ValueMustFollow b"WORD")
      (Cons Bytes b"by WORD: general-numeric, human-numeric,"
      (Cons Bytes b"month, numeric, random or version"
      (Nil Bytes)))
      (Takes SortWord))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'o'
      Proved
      b"--output"
      (ValueMustFollow b"FILE")
      b"write to FILE"
      (Takes Output))
  (Cons
    (Described Meaning)
    (letter_and_name Meaning 'r' Proved b"--reverse" Valueless b"the largest first" (Sets 114))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      's'
      Proved
      b"--stable"
      Valueless
      b"lines with equal keys keep their order"
      (Sets 115))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--batch-size"
      (ValueMustFollow b"N")
      b"merge at most N inputs at once"
      (Takes BatchSize))
  (Cons
    (Described Meaning)
    (only_letter
      Meaning
      'S'
      Proved
      (ValueMustFollow b"SIZE")
      b"hold at most SIZE in memory"
      (Takes (MemorySize b"-S")))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--buffer-size"
      (ValueMustFollow b"SIZE")
      b"the same as -S SIZE"
      (Takes (MemorySize b"--buffer-size")))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      't'
      Proved
      b"--field-separator"
      (ValueMustFollow b"C")
      b"fields end at C"
      (Takes Separator))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'T'
      Proved
      b"--temporary-directory"
      (ValueMustFollow b"DIR")
      b"put temporary files into DIR"
      (Takes Unused))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'u'
      Proved
      b"--unique"
      Valueless
      b"keep the first of equal lines"
      (Sets 117))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'z'
      Proved
      b"--zero-terminated"
      Valueless
      b"lines end with NUL"
      (Sets 122))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--parallel"
      (ValueMustFollow b"N")
      b"run N sorts at once"
      (Takes Parallel))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'y' Proved) (Nil UInt8))
      (Nil Bytes)
      (ValueMayFollow b"SIZE")
      (Nil Bytes)
      OldSize)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text and exit" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the version and exit" PrintsVersion)
  (Nil (Described Meaning)))))))))))))))))))))))))))))))))))

fn with_letter (seen : Settings) (letter_code : UInt8) : Result Ending Settings =
  match seen {
    MkSettings letters keys separator choices operands ↦
      let all : List UInt8 =
        Cons UInt8 letter_code letters
      in
        match bool_and (has_octet 99 all) (has_octet 67 all) {
          True ↦ Err Ending Settings (incompatible b"cC");
          False ↦ Ok Ending Settings (MkSettings all keys separator choices operands)
        }
  }

fn incompatible (letters : Bytes) : Ending =
  trouble (around b"options '-" letters b"' are incompatible")

fn has (octet : UInt8) (letters : Bytes) : Bool = has_octet octet (bytes_to_list letters)

fn has_octet (octet : UInt8) (octets : List UInt8) : Bool =
  contains UInt8 DecEq_instance_UInt8 octet octets

fn with_option
      (meaning : Meaning) (value : Option Bytes) (seen : Settings)
    : Result Ending Settings =
  match meaning {
    Sets letter_code ↦ with_letter seen letter_code;
    Takes option ↦ with_value option seen (or_empty value);
    ChecksBy ↦
      match value {
        None ↦ with_letter seen 99;
        Some word ↦ with_word seen b"--check" check_words word
      };
    WarnsOfDoubt ↦ with_choice seen with_debug;
    OldSize ↦ Ok Ending Settings seen;
    PrintsHelp ↦ Err Ending Settings (OwnText help);
    PrintsVersion ↦ Err Ending Settings (OwnText b"sort (Ken examples)\n")
  }

-- The options with `Takes` come with a value, by their rule.
fn or_empty (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some given ↦ given
  }
```

An argument `+N` may be the start of an old key, and the next one its end. `-y` takes
the next argument only if that holds nothing but digits; any other is read as if `-y`
were not there. So the state says what the next argument may belong to.

```ken
-- Nothing, or the key that `+N` in this argument starts, or the `-y` before it.
data Awaited = NothingAwaited | KeyEnd Bytes Edge | OldNumber

-- When `+N` is a key from here on, what is awaited, and the settings without it.
data Progress = MkProgress OldKeys Awaited Settings

fn read_arguments (rules : Rules) (argv : List Bytes) : Result Ending Settings =
  match rules {
    MkRules posix old_keys ↦
      match read_described_with_own_operands
      Meaning
      Progress b"sort" options
      posix
      own_argument
      after_argument
      behind_the_options
        (MkProgress old_keys NothingAwaited no_settings)
        argv {
        Err ending ↦ Err Ending Settings ending;
        Ok last ↦ at_the_end last
      }
  }

-- What belongs to the argument before it, or starts an old key.
fn own_argument (seen : Progress) (argument : Bytes) : Option (Result Ending Progress) =
  match seen {
    MkProgress old_keys awaited settings ↦
      match awaited {
        NothingAwaited ↦ started_key old_keys settings argument;
        OldNumber ↦
          match only_digits (bytes_to_list argument) {
            True ↦
              Some
                (Result Ending Progress)
                (Ok Ending Progress (MkProgress old_keys NothingAwaited settings));
            False ↦ started_key old_keys settings argument
          };
        KeyEnd first start ↦
          match old_end argument {
            NoOldEnd ↦
              started_key old_keys (with_lone_key old_keys settings first start) argument;
            BadOldEnd problem ↦
              Some (Result Ending Progress) (Err Ending Progress (trouble problem));
            -- After one pair every `+N` is a key.
            OldEnd end ↦
              Some
                (Result Ending Progress)
                (Ok
                  Ending
                  Progress
                  (MkProgress
                    AlwaysKey
                    NothingAwaited
                    (with_key settings (MkKey True start (Some Edge end)))))
          }
      }
  }

fn started_key
      (old_keys : OldKeys) (settings : Settings) (argument : Bytes)
    : Option (Result Ending Progress) =
  match old_keys {
    NeverKey ↦ None (Result Ending Progress);
    AlwaysKey ↦ if_started argument old_keys settings (start_of argument);
    KeyWithEnd ↦ if_started argument old_keys settings (start_of argument)
  }

fn if_started
      (argument : Bytes) (old_keys : OldKeys) (settings : Settings) (read : Option Edge)
    : Option (Result Ending Progress) =
  match read {
    None ↦ None (Result Ending Progress);
    Some start ↦
      Some
        (Result Ending Progress)
        (Ok Ending Progress (MkProgress old_keys (KeyEnd argument start) settings))
  }

fn start_of (argument : Bytes) : Option Edge =
  match bytes_to_list argument {
    Nil ↦ None Edge;
    Cons first rest ↦
      match first {
        43 ↦ old_start rest;
        _ ↦ None Edge
      }
  }

fn only_digits (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first rest ↦ bool_and (is_digit first) (only_digits rest)
  }

-- The settings once nothing more can belong to what was awaited.
fn settled (seen : Progress) : Settings =
  match seen {
    MkProgress old_keys awaited settings ↦
      match awaited {
        NothingAwaited ↦ settings;
        OldNumber ↦ settings;
        KeyEnd first start ↦ with_lone_key old_keys settings first start
      }
  }

-- `+N` without an end, as a key or as an operand.
fn with_lone_key
      (old_keys : OldKeys) (seen : Settings) (argument : Bytes) (start : Edge)
    : Settings =
  match old_keys {
    AlwaysKey ↦ with_key seen (MkKey True start (None Edge));
    KeyWithEnd ↦ with_operand seen argument;
    NeverKey ↦ with_operand seen argument
  }

fn after_argument (seen : Progress) (chosen : Chosen Meaning) : Result Ending Progress =
  match seen {
    MkProgress old_keys _ _ ↦
      match chosen {
        ChosenOperand operand ↦
          Ok
            Ending
            Progress
            (MkProgress old_keys NothingAwaited (with_operand (settled seen) operand));
        ChosenOption meaning value ↦
          match with_option meaning value (settled seen) {
            Err ending ↦ Err Ending Progress ending;
            Ok next ↦
              Ok Ending Progress (MkProgress old_keys (awaited_after meaning value) next)
          }
      }
  }

fn awaited_after (meaning : Meaning) (value : Option Bytes) : Awaited =
  match meaning {
    OldSize ↦
      match value {
        None ↦ OldNumber;
        Some _ ↦ NothingAwaited
      };
    Sets _ ↦ NothingAwaited;
    Takes _ ↦ NothingAwaited;
    ChecksBy ↦ NothingAwaited;
    WarnsOfDoubt ↦ NothingAwaited;
    PrintsHelp ↦ NothingAwaited;
    PrintsVersion ↦ NothingAwaited
  }

-- `-y` as the last argument lacks its value.
fn at_the_end (last : Progress) : Result Ending Settings =
  match last {
    MkProgress _ awaited _ ↦
      match awaited {
        OldNumber ↦ Err Ending Settings (misuse b"sort" b"option requires an argument -- 'y'");
        NothingAwaited ↦ Ok Ending Settings (settled last);
        KeyEnd _ _ ↦ Ok Ending Settings (settled last)
      }
  }
```

With `POSIXLY_CORRECT` the first operand ends the options, but for `-o`.

```ken
fn behind_the_options (seen : Progress) (end : OptionsEnd) : Result Ending Progress =
  match seen {
    MkProgress old_keys _ _ ↦
      match end {
        EndedByDashes operands ↦ with_all_read old_keys (with_operands (settled seen) operands);
        EndedByOperand operands ↦
          match takes_late_output old_keys (settled seen) {
            False ↦ with_all_read old_keys (with_operands (settled seen) operands);
            True ↦
              match read_late_outputs (settled seen) operands {
                Err ending ↦ Err Ending Progress ending;
                Ok next ↦ with_all_read old_keys next
              }
          }
      }
  }

fn with_all_read (old_keys : OldKeys) (settings : Settings) : Result Ending Progress =
  Ok Ending Progress (MkProgress old_keys NothingAwaited settings)

-- Whether `-o` still counts after the first operand, where that ends the options.
fn takes_late_output (old_keys : OldKeys) (seen : Settings) : Bool =
  match old_keys {
    AlwaysKey ↦
      match seen {
        MkSettings letters _ _ _ _ ↦
          match checking_letter letters {
            None ↦ True;
            Some _ ↦ False
          }
      };
    KeyWithEnd ↦ False;
    NeverKey ↦ False
  }

fn read_late_outputs (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match late_output first {
        None ↦ read_late_outputs (with_operand seen first) rest;
        Some attached ↦
          match attached {
            b"" ↦
              match rest {
                Nil ↦ Ok Ending Settings (with_operand seen first);
                Cons name more ↦
                  match with_value Output seen name {
                    Err ending ↦ Err Ending Settings ending;
                    Ok next ↦ read_late_outputs next more
                  }
              };
            _ ↦
              match with_value Output seen attached {
                Err ending ↦ Err Ending Settings ending;
                Ok next ↦ read_late_outputs next rest
              }
          }
      }
  }

-- What follows `-o` in the argument.
fn late_output (argument : Bytes) : Option Bytes =
  match starts_with b"-o" argument {
    False ↦ None Bytes;
    True ↦ Some Bytes (part argument 2 (sub_int (bytes_length argument) 2))
  }
```

## Options with a value

`-t` takes one octet, or `\0` for the octet NUL. It may be repeated with the
same octet only, and `-o`, `--compress-program` and `--random-source` with the
same name only. Of several `--files0-from` the last one counts. The words of
`--sort` and `--check` may be shortened to any start that fits one meaning, and a
wrong word ends the run with exit code 1.

```ken
-- An option that takes a value. MemorySize has the option's name for messages.
data Valued =
  KeyText
  | Separator
  | Output
  | MemorySize Bytes
  | Parallel
  | BatchSize
  | CompressProgram
  | RandomSource
  | NamesFile
  | SortWord
  | Unused

fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match option {
    KeyText ↦
      match read_key value {
        Err ending ↦ Err Ending Settings ending;
        Ok key ↦ Ok Ending Settings (with_key seen key)
      };
    Separator ↦ with_separator seen (separator_of value);
    Output ↦ with_choice seen (with_output value);
    MemorySize name ↦ if_accepted seen (memory_size_problem name value);
    Parallel ↦ if_accepted seen (parallel_problem value);
    BatchSize ↦ if_accepted seen (batch_size_problem value);
    CompressProgram ↦ with_choice seen (with_compressor value);
    RandomSource ↦ with_choice seen (with_source value);
    NamesFile ↦ with_choice seen (with_names_file value);
    SortWord ↦ with_word seen b"--sort" sort_words value;
    Unused ↦ Ok Ending Settings seen
  }

fn if_accepted (seen : Settings) (problem : Option Bytes) : Result Ending Settings =
  match problem {
    None ↦ Ok Ending Settings seen;
    Some text ↦ Err Ending Settings (trouble text)
  }

fn separator_of (value : Bytes) : Result Bytes UInt8 =
  match value {
    b"\\0" ↦ Ok Bytes UInt8 0;
    _ ↦
      match bytes_to_list value {
        Nil ↦ Err Bytes UInt8 b"empty tab";
        Cons octet more ↦
          match more {
            Nil ↦ Ok Bytes UInt8 octet;
            Cons _ _ ↦
              Err Bytes UInt8 (bytes_concat b"multi-character tab " (quote_operand_bytes value))
          }
      }
  }

fn with_separator (seen : Settings) (read : Result Bytes UInt8) : Result Ending Settings =
  match read {
    Err problem ↦ Err Ending Settings (trouble problem);
    Ok octet ↦
      match seen {
        MkSettings letters keys separator choices operands ↦
          let next : Settings =
            MkSettings letters keys (Some UInt8 octet) choices operands
          in
            match separator {
              None ↦ Ok Ending Settings next;
              Some earlier ↦
                match uint8_deceq_eq earlier octet {
                  True ↦ Ok Ending Settings next;
                  False ↦ Err Ending Settings (trouble b"incompatible tabs")
                }
            }
      }
  }

fn with_choice
      (seen : Settings) (change : Choices → Result Bytes Choices)
    : Result Ending Settings =
  match seen {
    MkSettings letters keys separator choices operands ↦
      match change choices {
        Err problem ↦ Err Ending Settings (trouble problem);
        Ok next ↦ Ok Ending Settings (MkSettings letters keys separator next operands)
      }
  }

fn with_output (name : Bytes) (choices : Choices) : Result Bytes Choices =
  match choices {
    MkChoices output compressor source names debug ↦
      match agrees output name {
        False ↦ Err Bytes Choices b"multiple output files specified";
        True ↦ Ok Bytes Choices (MkChoices (Some Bytes name) compressor source names debug)
      }
  }

fn with_compressor (name : Bytes) (choices : Choices) : Result Bytes Choices =
  match choices {
    MkChoices output compressor source names debug ↦
      match agrees compressor name {
        False ↦ Err Bytes Choices b"multiple compress programs specified";
        True ↦ Ok Bytes Choices (MkChoices output (Some Bytes name) source names debug)
      }
  }

fn with_source (name : Bytes) (choices : Choices) : Result Bytes Choices =
  match choices {
    MkChoices output compressor source names debug ↦
      match agrees source name {
        False ↦ Err Bytes Choices b"multiple random sources specified";
        True ↦ Ok Bytes Choices (MkChoices output compressor (Some Bytes name) names debug)
      }
  }

fn with_names_file (name : Bytes) (choices : Choices) : Result Bytes Choices =
  match choices {
    MkChoices output compressor source _ debug ↦
      Ok Bytes Choices (MkChoices output compressor source (Some Bytes name) debug)
  }

fn with_debug (choices : Choices) : Result Bytes Choices =
  match choices {
    MkChoices output compressor source names _ ↦
      Ok Bytes Choices (MkChoices output compressor source names True)
  }

fn agrees (earlier : Option Bytes) (name : Bytes) : Bool =
  match earlier {
    None ↦ True;
    Some held ↦ bytes_deceq_eq held name
  }

-- The letters that the words stand for.
const sort_words : List (Word UInt8) =
  Cons (Word UInt8) (word b"general-numeric" 103)
  (Cons (Word UInt8) (word b"human-numeric" 104)
  (Cons (Word UInt8) (word b"month" 77)
  (Cons (Word UInt8) (word b"numeric" 110)
  (Cons (Word UInt8) (word b"random" 82)
  (Cons (Word UInt8) (word b"version" 86)
  (Nil (Word UInt8)))))))

const check_words : List (Word UInt8) =
  Cons (Word UInt8) (MkWord UInt8 b"quiet" (Some Bytes b"silent") 67)
  (Cons (Word UInt8) (word b"diagnose-first" 99)
  (Nil (Word UInt8)))

fn word (name : Bytes) (letter_code : UInt8) : Word UInt8 =
  MkWord UInt8 name (None Bytes) letter_code

-- A wrong word has an exit code of its own.
fn with_word
      (seen : Settings) (option : Bytes) (words : List (Word UInt8)) (value : Bytes)
    : Result Ending Settings =
  match by_word UInt8 b"sort" words option value {
    Err problem ↦ Err Ending Settings (RefusalWith (ExitCode.Failure 1) problem);
    Ok letter_code ↦ with_letter seen letter_code
  }

fn is_same (held : Option UInt8) (octet : UInt8) : Bool =
  match held {
    None ↦ False;
    Some other ↦ uint8_deceq_eq other octet
  }
```

## The help

The options of each table come from `options`, by their topic.

```ken
fn topic_of (meaning : Meaning) : Topic =
  match meaning {
    Sets letter_code ↦
      match has letter_code b"bdif" {
        True ↦ Compared;
        False ↦
          match has letter_code b"nhgMVRrs" {
            True ↦ Ordered;
            False ↦ DoneWith
          }
      };
    Takes option ↦
      match option {
        KeyText ↦ Compared;
        Separator ↦ Compared;
        Output ↦ DoneWith;
        MemorySize _ ↦ WithoutEffect;
        Parallel ↦ WithoutEffect;
        BatchSize ↦ WithoutEffect;
        CompressProgram ↦ WithoutEffect;
        RandomSource ↦ Ordered;
        NamesFile ↦ DoneWith;
        SortWord ↦ Ordered;
        Unused ↦ WithoutEffect
      };
    ChecksBy ↦ DoneWith;
    WarnsOfDoubt ↦ DoneWith;
    OldSize ↦ Unlisted;
    PrintsHelp ↦ Own;
    PrintsVersion ↦ Own
  }

fn is_topic (left : Topic) (right : Topic) : Bool =
  eq_int (topic_number left) (topic_number right)

fn topic_number (topic : Topic) : Int =
  match topic {
    Compared ↦ 0;
    Ordered ↦ 1;
    DoneWith ↦ 2;
    WithoutEffect ↦ 3;
    Own ↦ 4;
    Unlisted ↦ 5
  }

fn is_about (topic : Topic) (option : Described Meaning) : Bool =
  match option {
    MkDescribed _ _ _ _ meaning ↦ is_topic topic (topic_of meaning);
    MkRefused _ _ _ ↦ False
  }

fn table (topic : Topic) : List HelpLine =
  option_lines Meaning (filter (Described Meaning) (is_about topic) options)

-- All tables have the column of the widest label in this one.
fn topic_text (topic : Topic) : Bytes = help_text (help_column (table Ordered)) (table topic)

const help : Bytes =
  bytes_join
    (Cons Bytes b"usage: sort [OPTION]... [FILE]...\n"
    (Cons Bytes b"Write the lines of every FILE, sorted together, to standard output.\n"
    (Cons Bytes b"With no FILE, or where FILE is -, read standard input.\n"
    (Cons Bytes b"\nWhat is compared:\n"
    (Cons Bytes (topic_text Compared)
    (Cons Bytes b"\nThe order:\n"
    (Cons Bytes (topic_text Ordered)
    (Cons Bytes b"\nWhat is done:\n"
    (Cons Bytes (topic_text DoneWith)
    (Cons Bytes b"\nChecked and otherwise without effect:\n"
    (Cons Bytes (topic_text WithoutEffect)
    (Cons Bytes b"\n"
    (Cons Bytes (topic_text Own)
    (Nil Bytes))))))))))))))
```

## Numbers in options

A number may have white space and a `+` in front. It has no upper bound here: a
field number that is larger than any line is only a field that no line has.

```ken
-- A number and the text after it.
data Count = NoCount | MkCount Int (List UInt8)

fn count_at (text : List UInt8) : Count =
  match text {
    Nil ↦ NoCount;
    Cons first rest ↦
      match first {
        43 ↦ first_digit rest;
        _ ↦
          match has first b" \t\n\x0b\x0c\r" {
            True ↦ count_at rest;
            False ↦ first_digit text
          }
      }
  }

fn first_digit (text : List UInt8) : Count =
  match text {
    Nil ↦ NoCount;
    Cons first _ ↦
      match is_digit first {
        False ↦ NoCount;
        True ↦ more_digits 0 text
      }
  }

fn more_digits (value : Int) (text : List UInt8) : Count =
  match text {
    Nil ↦ MkCount value text;
    Cons first rest ↦
      match is_digit first {
        False ↦ MkCount value text;
        True ↦ more_digits (add_int (mul_int value 10) (sub_int (uint8_to_int first) 48)) rest
      }
  }

fn is_digit (octet : UInt8) : Bool = is_within 48 57 octet

fn is_within (low : Int) (high : Int) (octet : UInt8) : Bool =
  bool_and (leq_int low (uint8_to_int octet)) (leq_int (uint8_to_int octet) high)
```

The size of `-S` counts KiB unless a letter follows. `b` is for octets, `%` for
a part of the memory, and `K` to `Q` for powers of 1024. Without digits the
letter alone counts for one. `--parallel` and `--batch-size` take a plain
number. A number that does not fit in 64 bits is refused.

```ken
-- 2^64.
const word_limit : Int = 18446744073709551616

fn memory_size_problem (name : Bytes) (value : Bytes) : Option Bytes =
  let text : List UInt8 =
    bytes_to_list value
  in
    match count_at text {
      MkCount size rest ↦ scaled_problem name value size rest;
      NoCount ↦
        match text {
          Nil ↦ Some Bytes (bad_number name value);
          Cons letter _ ↦
            match scale_of letter {
              None ↦ Some Bytes (bad_number name value);
              Some _ ↦ scaled_problem name value 1 text
            }
        }
    }

fn scaled_problem
      (name : Bytes) (value : Bytes) (size : Int) (rest : List UInt8)
    : Option Bytes =
  match rest {
    Nil ↦ if_too_large name value (mul_int size 1024);
    Cons letter more ↦
      match more {
        Cons _ _ ↦ Some Bytes (bad_suffix name value);
        Nil ↦
          match scale_of letter {
            Some scale ↦ if_too_large name value (mul_int size scale);
            None ↦
              match bool_and (has letter b"b%") (fits_a_word size) {
                True ↦ None Bytes;
                False ↦ Some Bytes (bad_suffix name value)
              }
          }
      }
  }

fn fits_a_word (size : Int) : Bool = bool_not (leq_int word_limit size)

fn if_too_large (name : Bytes) (value : Bytes) (size : Int) : Option Bytes =
  match fits_a_word size {
    True ↦ None Bytes;
    False ↦ Some Bytes (too_large name value)
  }

fn scale_of (letter : UInt8) : Option Int =
  match letter {
    107 ↦ Some Int 1024;
    75 ↦ Some Int 1024;
    109 ↦ Some Int 1048576;
    77 ↦ Some Int 1048576;
    103 ↦ Some Int 1073741824;
    71 ↦ Some Int 1073741824;
    116 ↦ Some Int 1099511627776;
    84 ↦ Some Int 1099511627776;
    80 ↦ Some Int 1125899906842624;
    69 ↦ Some Int 1152921504606846976;
    _ ↦
      match has letter b"ZYRQ" {
        True ↦ Some Int word_limit;
        False ↦ None Int
      }
  }

fn parallel_problem (value : Bytes) : Option Bytes =
  match plain_number b"--parallel" value {
    Err problem ↦ Some Bytes problem;
    Ok count ↦
      match eq_int count 0 {
        True ↦ Some Bytes b"number in parallel must be nonzero";
        False ↦
          match fits_a_word count {
            True ↦ None Bytes;
            False ↦ Some Bytes b"memory exhausted"
          }
      }
  }

fn batch_size_problem (value : Bytes) : Option Bytes =
  match plain_number b"--batch-size" value {
    Err problem ↦ Some Bytes problem;
    Ok count ↦
      match leq_int 2 count {
        True ↦ if_too_large b"--batch-size" value count;
        False ↦
          Some
            Bytes
            (bytes_concat
              (bad_number b"--batch-size" value)
              b"\nsort: minimum --batch-size argument is '2'")
      }
  }

fn plain_number (name : Bytes) (value : Bytes) : Result Bytes Int =
  match count_at (bytes_to_list value) {
    NoCount ↦ Err Bytes Int (bad_number name value);
    MkCount count rest ↦
      match rest {
        Nil ↦ Ok Bytes Int count;
        Cons _ _ ↦ Err Bytes Int (bad_suffix name value)
      }
  }

fn bad_number (name : Bytes) (value : Bytes) : Bytes =
  bytes_concat (around b"invalid " name b" argument '") (bytes_concat value b"'")

fn bad_suffix (name : Bytes) (value : Bytes) : Bytes =
  bytes_concat (around b"invalid suffix in " name b" argument '") (bytes_concat value b"'")

fn too_large (name : Bytes) (value : Bytes) : Bytes =
  bytes_concat name (around b" argument '" value b"' too large")
```

## How a key is written

A key is `F[.C][LETTERS][,F[.C][LETTERS]]`: where it begins and where it ends.
Fields and octets are counted from 1. Without a `C` the key begins at the start
of its field, and it ends at the end of its field. A `C` of 0 is allowed at the
end only and means the same.

The letters are those of the ordering options. They may stand in both places and
count for the whole key, except `b`: it leaves out blanks where it stands.

```ken
-- A field and an octet in it. As the end of a key, octet 0 is the end of the field.
data Place = MkPlace Int Int

-- A place and the letters after it.
data Edge = MkEdge Place (List UInt8)

-- The flag is for the old form.
data Key = MkKey Bool Edge (Option Edge)

-- What was read, and the text after it.
data Edged = MkEdged Edge (List UInt8)

fn read_key (value : Bytes) : Result Ending Key =
  match read_edge value True (bytes_to_list value) {
    Err ending ↦ Err Ending Key ending;
    Ok (MkEdged start rest) ↦
      match rest {
        Nil ↦ Ok Ending Key (MkKey False start (None Edge));
        Cons comma more ↦
          match comma {
            44 ↦
              match read_edge value False more {
                Err ending ↦ Err Ending Key ending;
                Ok (MkEdged end after) ↦
                  match after {
                    Nil ↦ Ok Ending Key (MkKey False start (Some Edge end));
                    Cons _ _ ↦ Err Ending Key (bad_key b"stray character in field spec" value)
                  }
              };
            _ ↦ Err Ending Key (bad_key b"stray character in field spec" value)
          }
      }
  }

fn read_edge (value : Bytes) (starts : Bool) (text : List UInt8) : Result Ending Edged =
  match count_at text {
    NoCount ↦
      Err
        Ending
        Edged
        (trouble
          (no_count
            (match starts {
              True ↦ b"at field start";
              False ↦ b"after ','"
            })
            text));
    MkCount field rest ↦
      match eq_int field 0 {
        True ↦ Err Ending Edged (bad_key b"field number is zero" value);
        False ↦
          match rest {
            Nil ↦ Ok Ending Edged (MkEdged (MkEdge (whole_field starts field) rest) rest);
            Cons dot more ↦
              match dot {
                46 ↦
                  match count_at more {
                    NoCount ↦ Err Ending Edged (trouble (no_count b"after '.'" more));
                    MkCount octet after ↦
                      match bool_and starts (eq_int octet 0) {
                        True ↦ Err Ending Edged (bad_key b"character offset is zero" value);
                        False ↦
                          Ok
                            Ending
                            Edged
                            (with_key_letters (MkPlace field octet) (Nil UInt8) after)
                      }
                  };
                _ ↦
                  Ok Ending Edged (with_key_letters (whole_field starts field) (Nil UInt8) rest)
              }
          }
      }
  }

fn whole_field (starts : Bool) (field : Int) : Place =
  MkPlace
    field
    (match starts {
      True ↦ 1;
      False ↦ 0
    })

fn with_key_letters (place : Place) (letters : List UInt8) (text : List UInt8) : Edged =
  match text {
    Nil ↦ MkEdged (MkEdge place letters) text;
    Cons first rest ↦
      match has first ordering_letters {
        True ↦ with_key_letters place (Cons UInt8 first letters) rest;
        False ↦ MkEdged (MkEdge place letters) text
      }
  }

const ordering_letters : Bytes = b"bdfghiMnRrV"

fn no_count (place : Bytes) (text : List UInt8) : Bytes =
  bytes_concat
    (around b"invalid number " place b": invalid count at start of ")
    (quote_operand_bytes (list_to_bytes text))

fn bad_key (what : Bytes) (value : Bytes) : Ending =
  trouble
    (bytes_concat
      (bytes_concat what b": invalid field specification ")
      (quote_operand_bytes value))
```

The old form is `+F[.C][LETTERS]`, and `-F[.C][LETTERS]` in the very next
argument for the end. It counts from 0, and says how many fields and octets are
passed. So `-1` ends the key with the first field, and `-0` does too. An
argument with `+` that is not such a key is an operand. After a key, one with
`-` and a digit has to be its end.

```ken
data OldEnding = NoOldEnd | BadOldEnd Bytes | OldEnd Edge

fn old_start (text : List UInt8) : Option Edge =
  match read_passed text {
    Err _ ↦ None Edge;
    Ok (MkEdged (MkEdge (MkPlace fields octets) letters) rest) ↦
      match rest {
        Nil ↦ Some Edge (MkEdge (MkPlace (add_int fields 1) (add_int octets 1)) letters);
        Cons _ _ ↦ None Edge
      }
  }

fn old_end (argument : Bytes) : OldEnding =
  match bytes_to_list argument {
    Nil ↦ NoOldEnd;
    Cons first text ↦
      match bool_and (uint8_deceq_eq first 45) (begins_with_digit text) {
        False ↦ NoOldEnd;
        True ↦
          match read_passed text {
            Err problem ↦ BadOldEnd problem;
            Ok (MkEdged (MkEdge (MkPlace fields octets) letters) rest) ↦
              match rest {
                Nil ↦
                  OldEnd
                    (MkEdge
                      (match eq_int octets 0 {
                        True ↦
                          MkPlace
                            (match fields {
                              0 ↦ 1;
                              _ ↦ fields
                            })
                            0;
                        False ↦ MkPlace (add_int fields 1) octets
                      })
                      letters);
                Cons _ _ ↦
                  BadOldEnd
                    (bytes_concat
                      b"stray character in field spec: invalid field specification "
                      (quote_operand_bytes argument))
              }
          }
      }
  }

fn begins_with_digit (text : List UInt8) : Bool =
  match text {
    Nil ↦ False;
    Cons first _ ↦ is_digit first
  }

fn read_passed (text : List UInt8) : Result Bytes Edged =
  match count_at text {
    NoCount ↦ Err Bytes Edged b"";
    MkCount fields rest ↦
      match rest {
        Nil ↦ Ok Bytes Edged (MkEdged (MkEdge (MkPlace fields 0) rest) rest);
        Cons dot more ↦
          match dot {
            46 ↦
              match count_at more {
                NoCount ↦ Err Bytes Edged (no_count b"after '.'" more);
                MkCount octets after ↦
                  Ok Bytes Edged (with_key_letters (MkPlace fields octets) (Nil UInt8) after)
              };
            _ ↦ Ok Bytes Edged (with_key_letters (MkPlace fields 0) (Nil UInt8) rest)
          }
      }
  }
```

## What the options ask for

A key without letters of its own takes all the ordering letters that were given
as options. A key with a letter of its own takes none of them. If there is no
key, but an ordering letter other than `r`, the whole line is the key.

After the keys, whole lines are compared by their octets, in reverse under `-r`.
That last comparison is left out under `-s` and `-u` if there is a key.

```ken
-- What is compared of the text of a key.
data Kept = AllOctets | Dictionary | Printing

-- How the text of a key is read. The flag is that of `f`, and that of AsNumber is for `-h`.
data Reading =
  AsText Kept Bool
  | AsVersion Kept Bool
  | AsRandom Kept Bool
  | AsNumber Bool
  | AsFloating
  | AsMonth

-- Where a key begins and ends, each with the flag of `b`, and how it is read.
data KeyRule = MkKeyRule Place Bool (Option Limit) Reading

data Limit = MkLimit Place Bool

-- The separator, the random number of -R, the keys, which of them are in reverse, and the
-- last comparison: none, or one that is in reverse or not.
data Order = MkOrder (Option UInt8) Int (List KeyRule) (List Bool) (Option Bool)

-- Checking has the flag of `-C`.
data Work = Sorting | Merging | Checking Bool

-- What to do, the order, the flags of `--debug`, `-u` and `-z`, the file of `-o`, and the
-- inputs.
data Job = MkJob Work Order Bool Bool Bool (Option Bytes) (List Bytes)

-- The keys with the letters that count for them, or why the options do not go together.
fn keys_of (settings : Settings) : Result Ending (List Lettered) =
  match settings {
    MkSettings letters keys _ choices _ ↦
      match rules_for letters (reverse Key keys) {
        Err ending ↦ Err Ending (List Lettered) ending;
        Ok lettered ↦
          match beside_debug letters choices {
            None ↦ Ok Ending (List Lettered) lettered;
            Some option ↦
              Err Ending (List Lettered) (incompatible (bytes_concat option b" --debug"))
          }
      }
  }

-- An option that does not go with `--debug`, if both are there.
fn beside_debug (letters : List UInt8) (choices : Choices) : Option Bytes =
  match choices {
    MkChoices output _ _ _ debug ↦
      match debug {
        False ↦ None Bytes;
        True ↦
          match checking_letter letters {
            Some letter ↦ Some Bytes letter;
            None ↦
              match output {
                None ↦ None Bytes;
                Some _ ↦ Some Bytes b"o"
              }
          }
      }
  }

fn checking_letter (letters : List UInt8) : Option Bytes =
  match has_octet 99 letters {
    True ↦ Some Bytes b"c";
    False ↦
      match has_octet 67 letters {
        True ↦ Some Bytes b"C";
        False ↦ None Bytes
      }
  }

fn job_of (settings : Settings) (keys : List Lettered) (random : Int) : Result Ending Job =
  match settings {
    MkSettings letters _ separator (MkChoices output _ _ _ debug) operands ↦
      match work_of letters output operands {
        Err ending ↦ Err Ending Job ending;
        Ok work ↦
          Ok
            Ending
            Job
            (MkJob
              work
              (MkOrder
                separator
                random
                (map Lettered KeyRule rule_of keys)
                (map Lettered Bool in_reverse keys)
                (last_comparison letters keys))
              debug
              (has_octet 117 letters)
              (has_octet 122 letters)
              output
              (match operands {
                Nil ↦ Cons Bytes b"-" (Nil Bytes);
                Cons _ _ ↦ reverse Bytes operands
              }))
      }
  }

fn work_of
      (letters : List UInt8) (output : Option Bytes) (operands : List Bytes)
    : Result Ending Work =
  match checking_letter letters {
    None ↦
      Ok
        Ending
        Work
        (match has_octet 109 letters {
          True ↦ Merging;
          False ↦ Sorting
        });
    Some letter ↦
      match second_of operands {
        Some extra ↦
          Err
            Ending
            Work
            (trouble
              (bytes_concat
                (around
                  b"extra operand "
                  (shell_escape_always_bytes extra)
                  b" not allowed with -")
                letter));
        None ↦
          match output {
            Some _ ↦ Err Ending Work (incompatible (bytes_concat letter b"o"));
            None ↦ Ok Ending Work (Checking (has_octet 67 letters))
          }
      }
  }

-- The second operand, where the last one comes first.
fn second_of (operands : List Bytes) : Option Bytes =
  match reverse Bytes operands {
    Nil ↦ None Bytes;
    Cons _ more ↦
      match more {
        Nil ↦ None Bytes;
        Cons second _ ↦ Some Bytes second
      }
  }

fn last_comparison (letters : List UInt8) (keys : List Lettered) : Option Bool =
  match bool_and (bool_or (has_octet 115 letters) (has_octet 117 letters)) (any_key keys) {
    True ↦ None Bool;
    False ↦ Some Bool (has_octet 114 letters)
  }

fn any_key (keys : List Lettered) : Bool =
  match keys {
    Nil ↦ False;
    Cons _ _ ↦ True
  }
```

`rules_for` gives each key its letters and refuses those that do not go
together: only `d`, `i`, `R` and `V` go with each other, and `b`, `f` and `r`
with all. The options are refused only if a key takes them or if there is no
key.

```ken
-- A key and all the letters that count for it. The flag says that they are those of the
-- options.
data Lettered = MkLettered Key (List UInt8) Bool

fn rules_for (letters : List UInt8) (keys : List Key) : Result Ending (List Lettered) =
  let given : List UInt8 =
    filter UInt8 (λletter. has letter ordering_letters) letters
  in
    match keys {
      Cons _ _ ↦ all_lettered given keys;
      Nil ↦
        match is_empty (without 114 given) {
          True ↦ Ok Ending (List Lettered) (Nil Lettered);
          False ↦ all_lettered given (Cons Key whole_line (Nil Key))
        }
    }

const whole_line : Key = MkKey False (MkEdge (MkPlace 1 1) (Nil UInt8)) (None Edge)

fn all_lettered (given : List UInt8) (keys : List Key) : Result Ending (List Lettered) =
  match keys {
    Nil ↦ Ok Ending (List Lettered) (Nil Lettered);
    Cons key more ↦
      match with_letters_for given key {
        MkLettered whole letters taken ↦
          match clash letters {
            Some named ↦ Err Ending (List Lettered) (incompatible named);
            None ↦
              match all_lettered given more {
                Err ending ↦ Err Ending (List Lettered) ending;
                Ok later ↦
                  Ok
                    Ending
                    (List Lettered)
                    (Cons Lettered (MkLettered whole letters taken) later)
              }
          }
      }
  }

fn with_letters_for (given : List UInt8) (key : Key) : Lettered =
  match key {
    MkKey is_old (MkEdge start start_letters) end ↦
      match list_append UInt8 start_letters (end_letters end) {
        Cons first more ↦ MkLettered key (Cons UInt8 first more) False;
        Nil ↦
          MkLettered
            (MkKey
              is_old
              (MkEdge start given)
              (match end {
                None ↦ None Edge;
                Some (MkEdge place _) ↦ Some Edge (MkEdge place given)
              }))
            given
            True
      }
  }

fn end_letters (end : Option Edge) : List UInt8 =
  match end {
    None ↦ Nil UInt8;
    Some (MkEdge _ letters) ↦ letters
  }

-- The letters to name in a refusal, if there is one.
fn clash (letters : List UInt8) : Option Bytes =
  match leq_int
    (add_int
      (bytes_length (held_of b"ghMn" letters))
      (at_most_one (bytes_length (held_of b"diRV" letters))))
    1 {
    True ↦ None Bytes;
    False ↦ Some Bytes (held_of b"dfghiMnRV" (effective letters))
  }

-- `i` has no effect beside `d`, and no message names it.
fn effective (letters : List UInt8) : List UInt8 =
  match has_octet 100 letters {
    True ↦ without 105 letters;
    False ↦ letters
  }

fn without (octet : UInt8) (letters : List UInt8) : List UInt8 =
  filter UInt8 (λletter. bool_not (uint8_deceq_eq letter octet)) letters

fn at_most_one (count : Int) : Int =
  match leq_int 1 count {
    True ↦ 1;
    False ↦ 0
  }

-- Those of `wanted` that are among the letters.
fn held_of (wanted : Bytes) (letters : List UInt8) : Bytes =
  list_to_bytes (filter UInt8 (λletter. has_octet letter letters) (bytes_to_list wanted))

fn in_reverse (lettered : Lettered) : Bool =
  match lettered {
    MkLettered _ letters _ ↦ has_octet 114 letters
  }

fn rule_of (lettered : Lettered) : KeyRule =
  match lettered {
    MkLettered (MkKey _ (MkEdge start start_letters) end) letters _ ↦
      MkKeyRule
        start
        (has_octet 98 start_letters)
        (match end {
          None ↦ None Limit;
          Some (MkEdge place letters_there) ↦
            Some Limit (MkLimit place (has_octet 98 letters_there))
        })
        (reading_of letters)
  }

fn reading_of (letters : List UInt8) : Reading =
  let
    fold : Bool = has_octet 102 letters;
    kept : Kept =
      (match has_octet 100 letters {
        True ↦ Dictionary;
        False ↦
          match has_octet 105 letters {
            True ↦ Printing;
            False ↦ AllOctets
          }
      })
  in
    match held_of b"ghMnR" letters {
      b"g" ↦ AsFloating;
      b"h" ↦ AsNumber True;
      b"M" ↦ AsMonth;
      b"n" ↦ AsNumber False;
      b"R" ↦ AsRandom kept fold;
      _ ↦
        match has_octet 86 letters {
          True ↦ AsVersion kept fold;
          False ↦ AsText kept fold
        }
    }
```

## Where a key is in a line

Without `-t`, a field is a run of blanks and the run of other octets after it.
So the blanks before a word belong to its field. Under `-z` a line can hold a
LF, which is a blank here. With `-t`, every separator ends a field and belongs
to none.

`past_fields` passes a number of fields and gives the place where the next one
begins, or the end of the line. Every place is held with the text from there on,
so nothing is looked up in the line twice.

```ken
-- An offset in the line, and the octets from there on.
data Rest = MkRest Int (List UInt8)

fn past_fields (separator : Option UInt8) (fields : Int) (rest : Rest) : Rest =
  match leq_int fields 0 {
    True ↦ rest;
    False ↦
      match rest {
        MkRest at octets ↦
          match separator {
            None ↦ past_words fields False at octets;
            Some octet ↦ past_separators octet fields at octets
          }
      }
  }

-- `inside` says whether the word of the present field has begun.
fn past_words (fields : Int) (inside : Bool) (at : Int) (octets : List UInt8) : Rest =
  match octets {
    Nil ↦ MkRest at octets;
    Cons first rest ↦
      match is_blank first {
        False ↦ past_words fields True (add_int at 1) rest;
        True ↦
          match inside {
            False ↦ past_words fields False (add_int at 1) rest;
            True ↦
              match leq_int fields 1 {
                True ↦ MkRest at octets;
                False ↦ past_words (sub_int fields 1) False (add_int at 1) rest
              }
          }
      }
  }

fn past_separators (separator : UInt8) (fields : Int) (at : Int) (octets : List UInt8) : Rest =
  match octets {
    Nil ↦ MkRest at octets;
    Cons first rest ↦
      match uint8_deceq_eq first separator {
        False ↦ past_separators separator fields (add_int at 1) rest;
        True ↦
          match leq_int fields 1 {
            True ↦ MkRest (add_int at 1) rest;
            False ↦ past_separators separator (sub_int fields 1) (add_int at 1) rest
          }
      }
  }

fn is_blank (octet : UInt8) : Bool =
  match octet {
    9 ↦ True;
    10 ↦ True;
    32 ↦ True;
    _ ↦ False
  }

fn past_blanks (wanted : Bool) (rest : Rest) : Rest =
  match wanted {
    False ↦ rest;
    True ↦
      match rest {
        MkRest at octets ↦ after_blanks at octets
      }
  }

fn after_blanks (at : Int) (octets : List UInt8) : Rest =
  match octets {
    Nil ↦ MkRest at octets;
    Cons first rest ↦
      match is_blank first {
        True ↦ after_blanks (add_int at 1) rest;
        False ↦ MkRest at octets
      }
  }

fn past_octets (count : Int) (rest : Rest) : Rest =
  match rest {
    MkRest at octets ↦ after_octets count at octets
  }

fn after_octets (count : Int) (at : Int) (octets : List UInt8) : Rest =
  match octets {
    Nil ↦ MkRest at octets;
    Cons _ rest ↦
      match leq_int count 0 {
        True ↦ MkRest at octets;
        False ↦ after_octets (sub_int count 1) (add_int at 1) rest
      }
  }

fn offset_of (rest : Rest) : Int =
  match rest {
    MkRest at _ ↦ at
  }
```

A `C` counts from the start of the field and can lead past its end. A key that
ends before it begins is empty.

```ken
-- Where a part of a line begins and ends. The end is not before the beginning.
data Span = MkSpan Int Int

fn spanned (line : Bytes) (span : Span) : Bytes =
  match span {
    MkSpan start end ↦ part line start (sub_int end start)
  }

fn key_span (separator : Option UInt8) (rule : KeyRule) (line : Bytes) : Span =
  match rule {
    MkKeyRule (MkPlace field octet) skips limit _ ↦
      let
        whole : Rest = MkRest 0 (bytes_to_list line);
        start : Int =
          offset_of
            (past_octets
              (sub_int octet 1)
              (past_blanks skips (past_fields separator (sub_int field 1) whole)));
        end : Int =
          (match limit {
            None ↦ bytes_length line;
            Some found ↦ end_of separator found whole
          })
      in
        match leq_int start end {
          True ↦ MkSpan start end;
          False ↦ MkSpan start start
        }
  }

fn end_of (separator : Option UInt8) (limit : Limit) (whole : Rest) : Int =
  match limit {
    MkLimit (MkPlace field octet) skips ↦
      match eq_int octet 0 {
        True ↦ offset_of (past_field_text separator field whole);
        False ↦
          offset_of
            (past_octets
              octet
              (past_blanks skips (past_fields separator (sub_int field 1) whole)))
      }
  }

-- The end of the field with this number, before the separator that ends it.
fn past_field_text (separator : Option UInt8) (field : Int) (whole : Rest) : Rest =
  match separator {
    None ↦ past_fields separator field whole;
    Some octet ↦
      match past_fields separator (sub_int field 1) whole {
        MkRest at octets ↦ before_separator octet at octets
      }
  }

fn before_separator (separator : UInt8) (at : Int) (octets : List UInt8) : Rest =
  match octets {
    Nil ↦ MkRest at octets;
    Cons first rest ↦
      match uint8_deceq_eq first separator {
        True ↦ MkRest at octets;
        False ↦ before_separator separator (add_int at 1) rest
      }
  }

fn part (text : Bytes) (start : Int) (length : Int) : Bytes =
  match bytes_slice text start length {
    None ↦ b"";
    Some found ↦ found
  }
```

## What a key is worth

Each key of each line is read once, before anything is compared, into a `Value`.
Two values compare by their numbers, and then by their text. A value `Below`
zero comes before every one that is not, and the larger it is, the earlier it
comes.

| Reading | Numbers | Text |
|---|---|---|
| text | none | what is left of the key's text |
| `-V` | the numbers of `version_key` | none |
| `-R` | a [random function](#random-order) of the text | what is left of the key's text |
| `-M` | 1 to 12, or 0 without a month | none |
| `-n` | 0, and the place of the point | the digits |
| `-h` | the rank of the size letter, and the place of the point | the digits |
| `-g` | 0, and the place of the point | the digits |
| `-g`, not finite | from 1 for `inf` to 4 for a text without a number | none |

The digits of a number are those from its first to its last that is not zero.
The place of the point is counted from the first of them. A point that stands
further to the right makes a larger number. If the places agree, the digits
order the two as text. So the length of a number is not bounded and no digit is
lost. Zero has no sign and no size.

```ken
-- Numbers, and then text.
data Magnitude = MkMagnitude (List Int) Bytes

data Value = Below Magnitude | Above Magnitude

fn value_of (separator : Option UInt8) (random : Int) (line : Bytes) (rule : KeyRule) : Value =
  match rule {
    MkKeyRule _ _ _ reading ↦
      let text : Bytes =
        spanned line (key_span separator rule line)
      in
        match reading {
          AsText kept fold ↦ Above (MkMagnitude (Nil Int) (compared_text kept fold text));
          AsVersion kept fold ↦
            Above (MkMagnitude (version_key (compared_text kept fold text)) b"");
          AsRandom kept fold ↦ random_value random (compared_text kept fold text);
          AsMonth ↦
            Above
              (MkMagnitude
                (Cons
                  Int
                  (month_of (first_three (without_blanks (bytes_to_list text))))
                  (Nil Int))
                b"");
          AsNumber sized ↦
            number_value (Above zero) (number_at sized (without_blanks (bytes_to_list text)));
          AsFloating ↦
            number_value
              (Below (MkMagnitude (Cons Int 4 (Nil Int)) b""))
              (floating_at (bytes_to_list text))
        }
  }

fn without_blanks (text : List UInt8) : List UInt8 =
  match after_blanks 0 text {
    MkRest _ octets ↦ octets
  }

fn compared_text (kept : Kept) (fold : Bool) (text : Bytes) : Bytes =
  match kept {
    AllOctets ↦
      match fold {
        False ↦ text;
        True ↦ upper_text text
      };
    Dictionary ↦ kept_text is_dictionary fold text;
    Printing ↦ kept_text (is_within 32 126) fold text
  }

fn kept_text (keeps : UInt8 → Bool) (fold : Bool) (text : Bytes) : Bytes =
  let left : Bytes =
    list_to_bytes (filter UInt8 keeps (bytes_to_list text))
  in
    match fold {
      False ↦ left;
      True ↦ upper_text left
    }

fn is_dictionary (octet : UInt8) : Bool =
  bool_or
    (is_blank octet)
    (bool_or (is_digit octet) (bool_or (is_within 65 90 octet) (is_within 97 122 octet)))

fn upper_text (text : Bytes) : Bytes =
  list_to_bytes (map UInt8 UInt8 upper (bytes_to_list text))

fn upper (octet : UInt8) : UInt8 =
  match is_within 97 122 octet {
    True ↦ int_to_uint8_raw (sub_int (uint8_to_int octet) 32);
    False ↦ octet
  }
```

`-n` and `-h` read an optional `-`, digits, and a fraction after a point. The
number ends at the first octet that does not fit, so `1,000` and `1e2` are one.
A key without a digit is zero, and so is `+4`. The octet after the number can be
a size letter for `-h`. The letter counts before the digits, so `2M` is more
than `4000K`.

```ken
-- What a number is worth. A finite one is None if it is zero.
data Worth = Finite (Option Magnitude) | Infinite | NotANumber

-- Whether a number has a minus sign, what it is worth, and the text after it.
data Number = NoNumber | MkNumber Bool Worth (List UInt8)

fn number_value (without_number : Value) (number : Number) : Value =
  match number {
    NoNumber ↦ without_number;
    MkNumber negative worth _ ↦
      match worth {
        Finite magnitude ↦
          match magnitude {
            None ↦ Above zero;
            Some size ↦ signed_value negative size
          };
        Infinite ↦ signed_value negative (MkMagnitude (Cons Int 1 (Nil Int)) b"");
        NotANumber ↦
          Below
            (MkMagnitude
              (Cons
                Int
                (match negative {
                  True ↦ 3;
                  False ↦ 2
                })
                (Nil Int))
              b"")
      }
  }

fn signed_value (negative : Bool) (size : Magnitude) : Value =
  match negative {
    True ↦ Below size;
    False ↦ Above size
  }

const zero : Magnitude = MkMagnitude (Nil Int) b""

fn number_at (sized : Bool) (text : List UInt8) : Number =
  match text {
    Nil ↦ NoNumber;
    Cons first rest ↦
      match first {
        45 ↦ digits_at sized True rest;
        _ ↦ digits_at sized False text
      }
  }

fn digits_at (sized : Bool) (negative : Bool) (text : List UInt8) : Number =
  match split_number is_digit text {
    MkFigures whole fraction later ↦
      match list_append UInt8 whole fraction {
        Nil ↦ NoNumber;
        Cons _ _ ↦
          let rank : Int =
            (match sized {
              True ↦ size_rank later;
              False ↦ 0
            })
          in
            MkNumber
              negative
              (Finite (magnitude_of rank whole fraction 0))
              (match rank {
                0 ↦ later;
                _ ↦ without_first later
              })
      }
  }

-- The digits before and after the point, and what follows them.
data Figures = MkFigures (List UInt8) (List UInt8) (List UInt8)

fn split_number (is_figure : UInt8 → Bool) (text : List UInt8) : Figures =
  match split_run is_figure text {
    MkSplit whole after ↦
      match after {
        Nil ↦ MkFigures whole (Nil UInt8) after;
        Cons first rest ↦
          match first {
            46 ↦
              match split_run is_figure rest {
                MkSplit fraction later ↦ MkFigures whole fraction later
              };
            _ ↦ MkFigures whole (Nil UInt8) after
          }
      }
  }

-- The octets at the start of a text that `keeps` accepts, and what follows them.
data Split = MkSplit (List UInt8) (List UInt8)

fn split_run (keeps : UInt8 → Bool) (text : List UInt8) : Split =
  match text {
    Nil ↦ MkSplit (Nil UInt8) text;
    Cons first rest ↦
      match keeps first {
        False ↦ MkSplit (Nil UInt8) text;
        True ↦
          match split_run keeps rest {
            MkSplit run after ↦ MkSplit (Cons UInt8 first run) after
          }
      }
  }

-- A number from its decimal digits and a power of ten. None for zero.
fn magnitude_of
      (rank : Int) (whole : List UInt8) (fraction : List UInt8) (exponent : Int)
    : Option Magnitude =
  let
    all : List UInt8 = list_append UInt8 whole fraction;
    kept : List UInt8 = without_zeros all
  in
    match kept {
      Nil ↦ None Magnitude;
      Cons _ _ ↦
        Some
          Magnitude
          (MkMagnitude
            (Cons Int rank
            (Cons
              Int
              (add_int
                (sub_int (length_of whole) (sub_int (length_of all) (length_of kept)))
                exponent)
            (Nil Int)))
            (list_to_bytes (without_last_zeros kept)))
    }

fn length_of (octets : List UInt8) : Int = bytes_length (list_to_bytes octets)

fn without_first (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons _ rest ↦ rest
  }

fn without_zeros (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        48 ↦ without_zeros rest;
        _ ↦ text
      }
  }

fn without_last_zeros (digits : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match without_last_zeros rest {
        Cons second more ↦ Cons UInt8 first (Cons UInt8 second more);
        Nil ↦
          match first {
            48 ↦ Nil UInt8;
            _ ↦ Cons UInt8 first (Nil UInt8)
          }
      }
  }

fn size_rank (after : List UInt8) : Int =
  match after {
    Nil ↦ 0;
    Cons letter _ ↦
      match letter {
        107 ↦ 1;
        _ ↦ place_of letter 1 (bytes_to_list b"KMGTPEZYRQ")
      }
  }

-- The place of an octet in a list, counted from `at`, or 0.
fn place_of (octet : UInt8) (at : Int) (octets : List UInt8) : Int =
  match octets {
    Nil ↦ 0;
    Cons first rest ↦
      match uint8_deceq_eq octet first {
        True ↦ at;
        False ↦ place_of octet (add_int at 1) rest
      }
  }
```

A month is told by its first three letters, large or small. What follows does
not matter.

```ken
fn first_three (text : List UInt8) : Bytes = upper_text (part (list_to_bytes text) 0 3)

fn month_of (name : Bytes) : Int =
  match name {
    b"JAN" ↦ 1;
    b"FEB" ↦ 2;
    b"MAR" ↦ 3;
    b"APR" ↦ 4;
    b"MAY" ↦ 5;
    b"JUN" ↦ 6;
    b"JUL" ↦ 7;
    b"AUG" ↦ 8;
    b"SEP" ↦ 9;
    b"OCT" ↦ 10;
    b"NOV" ↦ 11;
    b"DEC" ↦ 12;
    _ ↦ 0
  }
```

## Floating numbers

`-g` reads what the C library reads as a number. White space and a sign may
stand in front. Then there is one of these, in small or large letters:

- decimal digits, with or without a point and a power of ten, as `1.5e-2`
- `0x` and hexadecimal digits, with or without a point and a power of two, as
  `0x1.8p3`
- `inf` or `infinity`
- `nan`, also with a word in parentheses

A key without a number comes first, then `nan`, then the numbers from `-inf` to
`inf`. The numbers are compared as they are written, without rounding. But a
number that is too large or too small for GNU's `long double` is infinite or
zero, as it is there.

A power of two is a decimal number with an end, since 2^-1 is 5/10. So a
hexadecimal number has decimal digits too, and one order serves both. The power
is computed only if the count of digits leaves the size of the number open,
because 2 to the power of a billion has too many digits.

```ken
fn floating_at (text : List UInt8) : Number =
  match text {
    Nil ↦ NoNumber;
    Cons first rest ↦
      match first {
        43 ↦ unsigned_at False rest;
        45 ↦ unsigned_at True rest;
        _ ↦
          match is_space first {
            True ↦ floating_at rest;
            False ↦ unsigned_at False text
          }
      }
  }

fn is_space (octet : UInt8) : Bool = bool_or (is_within 9 13 octet) (uint8_deceq_eq octet 32)

fn unsigned_at (negative : Bool) (text : List UInt8) : Number =
  match after_word b"INF" text {
    Some rest ↦
      MkNumber
        negative
        Infinite
        (match after_word b"INITY" rest {
          Some later ↦ later;
          None ↦ rest
        });
    None ↦
      match after_word b"NAN" text {
        Some rest ↦ MkNumber negative NotANumber (after_parentheses rest);
        None ↦
          match after_word b"0X" text {
            None ↦ decimal_at negative text;
            Some rest ↦
              match hexadecimal_at negative rest {
                NoNumber ↦ decimal_at negative text;
                MkNumber signed worth later ↦ MkNumber signed worth later
              }
          }
      }
  }

-- The text after a word, which is given in large letters, if the text begins with it.
fn after_word (word : Bytes) (text : List UInt8) : Option (List UInt8) =
  after_letters (bytes_to_list word) text

fn after_letters (word : List UInt8) (text : List UInt8) : Option (List UInt8) =
  match word {
    Nil ↦ Some (List UInt8) text;
    Cons letter more ↦
      match text {
        Nil ↦ None (List UInt8);
        Cons first rest ↦
          match uint8_deceq_eq (upper first) letter {
            False ↦ None (List UInt8);
            True ↦ after_letters more rest
          }
      }
  }

fn after_parentheses (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ text;
    Cons first rest ↦
      match first {
        40 ↦
          match split_run is_word rest {
            MkSplit _ after ↦
              match after {
                Nil ↦ text;
                Cons last later ↦
                  match last {
                    41 ↦ later;
                    _ ↦ text
                  }
              }
          };
        _ ↦ text
      }
  }

fn is_word (octet : UInt8) : Bool =
  bool_or (bool_or (is_digit octet) (uint8_deceq_eq octet 95)) (is_within 65 90 (upper octet))

fn decimal_at (negative : Bool) (text : List UInt8) : Number =
  match split_number is_digit text {
    MkFigures whole fraction after ↦
      match list_append UInt8 whole fraction {
        Nil ↦ NoNumber;
        Cons _ _ ↦
          match power_at 69 after {
            MkPower exponent later ↦
              MkNumber negative (fitted (magnitude_of 0 whole fraction exponent)) later
          }
      }
  }

fn hexadecimal_at (negative : Bool) (text : List UInt8) : Number =
  match split_number is_hexadecimal text {
    MkFigures whole fraction after ↦
      match list_append UInt8 whole fraction {
        Nil ↦ NoNumber;
        Cons first more ↦
          match power_at 80 after {
            MkPower exponent later ↦
              MkNumber
                negative
                (hexadecimal_worth
                  (without_zeros (Cons UInt8 first more))
                  (sub_int exponent (mul_int 4 (length_of fraction))))
                later
          }
      }
  }

fn is_hexadecimal (octet : UInt8) : Bool =
  bool_or (is_digit octet) (is_within 65 70 (upper octet))

-- An exponent, and the text after it. It is 0 if the text does not begin with one.
data Power = MkPower Int (List UInt8)

fn power_at (letter : UInt8) (text : List UInt8) : Power =
  match text {
    Nil ↦ MkPower 0 text;
    Cons first rest ↦
      match uint8_deceq_eq (upper first) letter {
        False ↦ MkPower 0 text;
        True ↦
          match signed_digits rest {
            NoCount ↦ MkPower 0 text;
            MkCount exponent later ↦ MkPower exponent later
          }
      }
  }

fn signed_digits (text : List UInt8) : Count =
  match text {
    Nil ↦ NoCount;
    Cons first rest ↦
      match first {
        43 ↦ first_digit rest;
        45 ↦
          match first_digit rest {
            NoCount ↦ NoCount;
            MkCount value later ↦ MkCount (sub_int 0 value) later
          };
        _ ↦ first_digit text
      }
  }

-- What GNU has for a number of this size. The place of the point tells it, unless it is that
-- of a limit. Only then the exact limit is worked out, since it has thousands of digits.
fn fitted (size : Option Magnitude) : Worth =
  match size {
    None ↦ Finite size;
    Some magnitude ↦
      match magnitude_leq (from_place 4933) magnitude {
        True ↦
          match magnitude_leq (from_place 4934) magnitude {
            True ↦ Infinite;
            False ↦
              match reaches infinite_from magnitude {
                True ↦ Infinite;
                False ↦ Finite size
              }
          };
        False ↦
          match magnitude_leq (from_place (sub_int 0 4949)) magnitude {
            True ↦ Finite size;
            False ↦
              match magnitude_leq (from_place (sub_int 0 4950)) magnitude {
                False ↦ Finite (None Magnitude);
                True ↦
                  match stays_within zero_up_to magnitude {
                    True ↦ Finite (None Magnitude);
                    False ↦ Finite size
                  }
              }
          }
      }
  }

-- Not more than any number with the point at this place or further to the right.
fn from_place (place : Int) : Magnitude =
  MkMagnitude (Cons Int 0 (Cons Int place (Nil Int))) b""

fn reaches (limit : Option Magnitude) (magnitude : Magnitude) : Bool =
  match limit {
    None ↦ True;
    Some least ↦ magnitude_leq least magnitude
  }

fn stays_within (limit : Option Magnitude) (magnitude : Magnitude) : Bool =
  match limit {
    None ↦ False;
    Some most ↦ magnitude_leq magnitude most
  }

-- 2^16384 less half of the last place, (2^65 - 1) * 2^16319, is about 1.19e4932. GNU rounds it
-- up to 2^16384, which is too large.
const infinite_from : Option Magnitude = times_power_of_two 36893488147419103231 16319

-- Half of the smallest number, about 1.82e-4951. GNU rounds it down to zero.
const zero_up_to : Option Magnitude = times_power_of_two 1 (sub_int 0 16446)

-- What hexadecimal digits are worth, times a power of two. The first digit is not zero, so
-- the number lies between 2^(top - 4) and 2^top.
fn hexadecimal_worth (digits : List UInt8) (exponent : Int) : Worth =
  let top : Int =
    add_int exponent (mul_int 4 (length_of digits))
  in
    match digits {
      Nil ↦ Finite (None Magnitude);
      Cons _ _ ↦
        match leq_int 16388 top {
          True ↦ Infinite;
          False ↦
            match leq_int top (sub_int 0 16446) {
              True ↦ Finite (None Magnitude);
              False ↦ fitted (times_power_of_two (hexadecimal_value 0 digits) exponent)
            }
        }
    }

fn hexadecimal_value (value : Int) (digits : List UInt8) : Int =
  match digits {
    Nil ↦ value;
    Cons digit rest ↦
      hexadecimal_value
        (add_int
          (mul_int value 16)
          (match is_digit digit {
            True ↦ sub_int (uint8_to_int digit) 48;
            False ↦ sub_int (uint8_to_int (upper digit)) 55
          }))
        rest
  }

-- 2^-n is 5^n divided by 10^n.
fn times_power_of_two (value : Int) (exponent : Int) : Option Magnitude =
  match leq_int 0 exponent {
    True ↦ whole_magnitude (mul_int value (raised loop_doublings 2 exponent)) 0;
    False ↦
      whole_magnitude (mul_int value (raised loop_doublings 5 (sub_int 0 exponent))) exponent
  }

fn whole_magnitude (value : Int) (exponent : Int) : Option Magnitude =
  magnitude_of 0 (bytes_to_list (decimal value)) (Nil UInt8) exponent

-- A power. The depth is enough for an exponent below 2^54.
fn raised (depth : Nat) (base : Int) (exponent : Int) : Int =
  match depth {
    Zero ↦ 1;
    Suc less ↦
      match leq_int exponent 0 {
        True ↦ 1;
        False ↦
          let rest : Int =
            raised less (mul_int base base) (div_int exponent 2)
          in
            match eq_int (mod_int exponent 2) 1 {
              True ↦ mul_int base rest;
              False ↦ rest
            }
      }
  }
```

## Random order

`-R` orders by a function of the key's text and of 16 random octets. So lines
with equal keys stay together, and the same 16 octets give the same order. They
come from the start of the file of `--random-source`, or from the host.

`scrambled` takes the octets as a number `key`, whose upper half goes into every
step. It first makes one number of the text, as the value of a polynomial. Then
it adds and cubes a few times, so that texts that differ little do not end up in
related places. All this is done modulo the prime 2^127 - 1. For four or five
keys, 60,000 random numbers gave every order about equally often. This is a
shuffle and no secret: nobody has examined whether the order gives the octets
away.

Two texts can come to the same number. Then the texts decide, so different keys
are never equal.

```ken
fn random_value (key : Int) (text : Bytes) : Value =
  Above (MkMagnitude (Cons Int (scrambled key text) (Nil Int)) text)

fn scrambled (key : Int) (text : Bytes) : Int =
  let step : Int =
    add_int 256 (div_int key word_limit)
  in
    cubed four_rounds step (absorbed step (mod_int key word_limit) (bytes_to_list text))

fn absorbed (step : Int) (value : Int) (octets : List UInt8) : Int =
  match octets {
    Nil ↦ value;
    Cons octet rest ↦
      absorbed
        step
        (mod_int (add_int (mul_int value step) (add_int (uint8_to_int octet) 1)) large_prime)
        rest
  }

fn cubed (rounds : List Int) (step : Int) (value : Int) : Int =
  match rounds {
    Nil ↦ value;
    Cons round more ↦
      let sum : Int =
        add_int value (add_int step round)
      in
        cubed more step (mod_int (mul_int sum (mul_int sum sum)) large_prime)
  }

const four_rounds : List Int = Cons Int 0 (Cons Int 1 (Cons Int 2 (Cons Int 3 (Nil Int))))

-- 2^127 - 1.
const large_prime : Int = 170141183460469231731687303715884105727
```

The octets are read before any input, and only if a key asks for them.

```ken
proc random_number
      (cap : Cap FullAccess)
      (buffer : BufferHandle)
      (settings : Settings)
      (keys : List Lettered)
    : HostIO FullAccess (Result Bytes Int)
    visits [FS, Entropy] =
  match some_key is_random keys {
    False ↦ host_pure FullAccess (Result Bytes Int) (Ok Bytes Int 0);
    True ↦
      match random_source settings {
        None ↦
          host_bind
            FullAccess
            (Result IOError Bytes)
            (Result Bytes Int)
            (host_entropy FullAccess (Result IOError Bytes) (random_bytes random_octets))
            (λgiven.
              host_pure
                FullAccess
                (Result Bytes Int)
                (match given {
                  Err cause ↦
                    Err
                      Bytes
                      Int
                      (bytes_concat b"cannot get random numbers: " (io_error_text cause));
                  Ok octets ↦ Ok Bytes Int (number_from 0 (bytes_to_list octets))
                }));
        Some name ↦ read_random cap buffer name
      }
  }

const random_octets : Int = 16

fn number_from (value : Int) (octets : List UInt8) : Int =
  match octets {
    Nil ↦ value;
    Cons octet rest ↦ number_from (add_int (mul_int value 256) (uint8_to_int octet)) rest
  }

fn is_random (key : Lettered) : Bool =
  match key {
    MkLettered _ letters _ ↦ has_octet 82 letters
  }

fn some_key (holds : Lettered → Bool) (keys : List Lettered) : Bool =
  match keys {
    Nil ↦ False;
    Cons first more ↦
      match holds first {
        True ↦ True;
        False ↦ some_key holds more
      }
  }

fn random_source (settings : Settings) : Option Bytes =
  match settings {
    MkSettings _ _ _ (MkChoices _ _ source _ _) _ ↦ source
  }

proc read_random
      (cap : Cap FullAccess) (buffer : BufferHandle) (name : Bytes)
    : HostIO FullAccess (Result Bytes Int)
    visits [FS] =
  match name {
    b"" ↦
      host_pure
        FullAccess
        (Result Bytes Int)
        (Err Bytes Int (about b"open failed: " name (io_error_text IOError.NotFound)));
    _ ↦
      host_bind
        FullAccess
        (Result FileError (ResourceBracketResult InputChunk InputChunk))
        (Result Bytes Int)
        (withResource
          FullAccess
          InputChunk
          InputChunk
          cap
          name
          ResourceOpenMode.ResourceRead
          (λfile.
            resource_as_error FullAccess InputChunk (readNextChunk FullAccess file buffer)))
        (λdone.
          host_pure
            FullAccess
            (Result Bytes Int)
            (match done {
              Err (MkFileError _ _ cause) ↦
                Err Bytes Int (about b"open failed: " name (io_error_text cause));
              Ok bracket ↦
                match resource_bracket_end InputChunk bracket {
                  ResourceReleased chunk ↦ random_from name chunk;
                  ResourceUnreleased chunk _ ↦ random_from name chunk;
                  ResourceNoValue e ↦ random_from name (InputFailed e)
                }
            }))
  }

fn random_from (name : Bytes) (chunk : InputChunk) : Result Bytes Int =
  match chunk {
    InputEnd ↦ too_few name;
    InputFailed e ↦
      Err
        Bytes
        Int
        (bytes_concat
          (quote_operand_bytes name)
          (bytes_concat b": read error: " (resource_reason e)));
    InputOctets octets ↦
      match bytes_slice octets 0 random_octets {
        None ↦ too_few name;
        Some first ↦ Ok Bytes Int (number_from 0 (bytes_to_list first))
      }
  }

fn too_few (name : Bytes) : Result Bytes Int =
  Err Bytes Int (bytes_concat (quote_operand_bytes name) b": end of file")
```

## What `--debug` marks

Under `--debug` each line is written with a TAB as `>`. Under it there is a line
for each key, with `_` under the octets that are compared. The last comparison
has such a line too, if there is one. A key that has nothing to compare is shown
by `^` where it would begin.

For a number and a month only their own octets are marked, not the blanks before
them. Every octet is one column wide except the control characters, which take
no room.

```ken
-- What is written for a line, and how many of the octets at its end are marks.
data Shown = MkShown Bytes Int

fn plain_line (nul : Bool) (line : Bytes) : Shown = MkShown (with_end nul line) 0

fn marked_line
      (separator : Option UInt8) (rules : List KeyRule) (last : Option Bool) (line : Bytes)
    : Shown =
  let marks : Bytes =
    bytes_concat
      (bytes_join
        (map KeyRule Bytes (λrule. marks_under line (marked_span separator line rule)) rules))
      (match last {
        None ↦ b"";
        Some _ ↦ marks_under line (MkSpan 0 (bytes_length line))
      })
  in
    MkShown
      (around (list_to_bytes (map UInt8 UInt8 visible_tab (bytes_to_list line))) b"\n" marks)
      (bytes_length marks)

fn visible_tab (octet : UInt8) : UInt8 =
  match octet {
    9 ↦ 62;
    _ ↦ octet
  }

fn marks_under (line : Bytes) (span : Span) : Bytes =
  match span {
    MkSpan start _ ↦
      let under : Bytes =
        drawn 95 (spanned line span)
      in
        around
          (drawn 32 (part line 0 start))
          (match under {
            b"" ↦ b"^ no match for key";
            _ ↦ under
          })
          b"\n"
  }

-- The octet once for each column of the text.
fn drawn (mark : UInt8) (text : Bytes) : Bytes =
  list_to_bytes (map UInt8 UInt8 (λ_. mark) (filter UInt8 has_width (bytes_to_list text)))

fn has_width (octet : UInt8) : Bool =
  match octet {
    9 ↦ True;
    127 ↦ False;
    _ ↦ leq_int 32 (uint8_to_int octet)
  }

fn marked_span (separator : Option UInt8) (line : Bytes) (rule : KeyRule) : Span =
  match rule {
    MkKeyRule _ _ _ reading ↦
      let
        span : Span = key_span separator rule line;
        octets : List UInt8 = bytes_to_list (spanned line span);
        bare : List UInt8 = without_blanks octets;
        number : Number → Span = λfound. narrowed span octets bare (number_length bare found)
      in
        match reading {
          AsText _ _ ↦ span;
          AsVersion _ _ ↦ span;
          AsRandom _ _ ↦ span;
          AsNumber sized ↦ number (number_at sized bare);
          AsFloating ↦ number (floating_at bare);
          AsMonth ↦
            narrowed
              span
              octets
              bare
              (match month_of (first_three bare) {
                0 ↦ 0;
                _ ↦ 3
              })
        }
  }

fn number_length (text : List UInt8) (number : Number) : Int =
  match number {
    NoNumber ↦ 0;
    MkNumber _ _ rest ↦ sub_int (length_of text) (length_of rest)
  }

-- So many octets after the blanks at the start of a part.
fn narrowed (span : Span) (octets : List UInt8) (bare : List UInt8) (length : Int) : Span =
  match span {
    MkSpan start _ ↦
      let begin : Int =
        add_int start (sub_int (length_of octets) (length_of bare))
      in
        MkSpan begin (add_int begin length)
  }
```

## What `--debug` warns of

Before any input is read, `--debug` warns on standard error of options that may
do something else than what is meant. The first line says that text is compared
by octets, which is always so here. Then each key is looked at:

- **An old key** is shown in the new form.
- **A key that ends in an earlier field** than it begins is always empty.
- **Blanks before a field** belong to it unless `-t` is given. The warning is
  for a key in which they count: because it begins there without `b`, or because
  it ends at an octet without `b`. A number or a month passes them itself, but
  not if the key begins at a later octet than the first. If the key begins in
  field 1 and ends at an octet of field 1, its place is that of columns, and
  blanks do not matter.
- **A number in more than one field** may take a separator for a part of it.

The last lines are about the signs in numbers, and about the options that no key
takes. A `b` of the options counts as taken by a key that has `b` in both places
itself.

```ken
fn warnings (settings : Settings) (keys : List Lettered) : List Bytes =
  match settings {
    MkSettings letters given separator _ _ ↦
      let written : List Lettered =
        (match given {
          Nil ↦ Nil Lettered;
          Cons _ _ ↦ keys
        })
      in
        Cons
          Bytes
          b"text ordering performed using simple byte comparison"
          (list_append
            Bytes
            (keys_warnings separator 1 written)
            (list_append
              Bytes
              (number_warnings separator keys written)
              (unused_warnings (effective letters) keys (last_comparison letters keys))))
  }

fn keys_warnings (separator : Option UInt8) (number : Int) (keys : List Lettered) : List Bytes =
  match keys {
    Nil ↦ Nil Bytes;
    Cons key more ↦
      list_append
        Bytes
        (old_key_warning key)
        (list_append
          Bytes
          (key_warnings separator (decimal number) (rule_of key))
          (keys_warnings separator (add_int number 1) more))
  }

fn old_key_warning (key : Lettered) : List Bytes =
  match key {
    MkLettered (MkKey is_old (MkEdge (MkPlace field _) _) end) _ _ ↦
      let
        passed : Bytes = bytes_concat b"+" (decimal (sub_int field 1));
        ending : Bytes → Bytes =
          λmark.
            (match end {
              None ↦ b"";
              Some (MkEdge (MkPlace last _) _) ↦ bytes_concat mark (decimal last)
            })
      in
        match is_old {
          False ↦ Nil Bytes;
          True ↦
            Cons
              Bytes
              (bytes_concat
                (around b"obsolescent key '" (bytes_concat passed (ending b" -")) b"' used; ")
                (around
                  b"consider '-k "
                  (bytes_concat (decimal field) (ending b","))
                  b"' instead"))
              (Nil Bytes)
        }
  }

fn key_warnings (separator : Option UInt8) (number : Bytes) (rule : KeyRule) : List Bytes =
  match is_backwards rule {
    True ↦
      Cons Bytes (around b"key " number b" has zero width and will be ignored") (Nil Bytes);
    False ↦
      list_append
        Bytes
        (warned
          (counts_blanks separator rule)
          (around
            b"leading blanks are significant in key "
            number
            b"; consider also specifying 'b'"))
        (warned
          (is_wide_number rule)
          (around b"key " number b" is numeric and spans multiple fields"))
  }

fn warned (applies : Bool) (text : Bytes) : List Bytes =
  match applies {
    False ↦ Nil Bytes;
    True ↦ Cons Bytes text (Nil Bytes)
  }

fn is_backwards (rule : KeyRule) : Bool =
  match rule {
    MkKeyRule (MkPlace field _) _ limit _ ↦
      match limit {
        None ↦ False;
        Some (MkLimit (MkPlace last _) _) ↦ bool_not (leq_int field last)
      }
  }

fn counts_blanks (separator : Option UInt8) (rule : KeyRule) : Bool =
  match rule {
    MkKeyRule (MkPlace field octet) skips limit reading ↦
      let
        at_start : Bool =
          bool_and
            (bool_not skips)
            (bool_not (bool_and (passes_blanks reading) (leq_int octet 1)));
        at_end : Bool =
          (match limit {
            None ↦ False;
            Some (MkLimit (MkPlace _ last) skips_there) ↦
              bool_and (leq_int 1 last) (bool_not skips_there)
          });
        in_columns : Bool =
          (match limit {
            None ↦ False;
            Some (MkLimit (MkPlace last_field last) _) ↦
              bool_and (eq_int field 1) (bool_and (eq_int last_field 1) (leq_int 1 last))
          })
      in
        match separator {
          Some _ ↦ False;
          None ↦ bool_and (bool_not in_columns) (bool_or at_start at_end)
        }
  }

fn passes_blanks (reading : Reading) : Bool =
  match reading {
    AsMonth ↦ True;
    AsNumber _ ↦ True;
    AsFloating ↦ True;
    AsText _ _ ↦ False;
    AsVersion _ _ ↦ False;
    AsRandom _ _ ↦ False
  }

fn is_wide_number (rule : KeyRule) : Bool =
  match rule {
    MkKeyRule (MkPlace field _) _ limit reading ↦
      bool_and
        (bool_and (passes_blanks reading) (bool_not (is_month reading)))
        (match limit {
          None ↦ True;
          Some (MkLimit (MkPlace last _) _) ↦ bool_not (leq_int last field)
        })
  }

fn is_month (reading : Reading) : Bool =
  match reading {
    AsMonth ↦ True;
    AsNumber _ ↦ False;
    AsFloating ↦ False;
    AsText _ _ ↦ False;
    AsVersion _ _ ↦ False;
    AsRandom _ _ ↦ False
  }

-- `written` are the keys without the one that stands for the whole line.
fn number_warnings
      (separator : Option UInt8) (keys : List Lettered) (written : List Lettered)
    : List Bytes =
  let
    wide : Bool = some_key (λkey. is_wide_number (rule_of key)) written;
    wide_floating : Bool =
      some_key (λkey. bool_and (has_letter 103 key) (is_wide_number (rule_of key))) written;
    number : Bool =
      some_key
        (λkey. bool_or (has_letter 103 key) (bool_or (has_letter 104 key) (has_letter 110 key)))
        keys;
    point : Bool = bool_and wide (is_same separator 46)
  in
    list_append
      Bytes
      (warned
        (bool_and wide (is_same separator 45))
        b"field separator '-' is treated as a minus sign in numbers")
      (list_append
        Bytes
        (warned
          (bool_and wide_floating (is_same separator 43))
          b"field separator '+' is treated as a plus sign in numbers")
        (list_append
          Bytes
          (warned point b"field separator '.' is treated as a decimal point in numbers")
          (warned
            (bool_and number (bool_not point))
            b"numbers use '.' as a decimal point in this locale")))

fn has_letter (letter : UInt8) (key : Lettered) : Bool =
  match key {
    MkLettered _ letters _ ↦ has_octet letter letters
  }

fn unused_warnings
      (letters : List UInt8) (keys : List Lettered) (last : Option Bool)
    : List Bytes =
  let
    unused : List UInt8 =
      filter UInt8 (λletter. bool_not (some_key (takes_letter letter) keys)) letters;
    only_last : Bool = bool_and (has_octet 114 unused) (is_some Bool last);
    ignored : Bytes =
      held_of
        ordering_letters
        (match only_last {
          True ↦ without 114 unused;
          False ↦ unused
        })
  in
    match any_key keys {
      False ↦ Nil Bytes;
      True ↦
        list_append
          Bytes
          (match bytes_length ignored {
            0 ↦ Nil Bytes;
            1 ↦ Cons Bytes (around b"option '-" ignored b"' is ignored") (Nil Bytes);
            _ ↦ Cons Bytes (around b"options '-" ignored b"' are ignored") (Nil Bytes)
          })
          (warned only_last b"option '-r' only applies to last-resort comparison")
    }

fn takes_letter (letter : UInt8) (key : Lettered) : Bool =
  match key {
    MkLettered (MkKey _ (MkEdge _ start_letters) end) letters taken ↦
      match taken {
        True ↦ True;
        False ↦
          bool_and
            (has_octet letter (effective letters))
            (bool_or
              (bool_not (uint8_deceq_eq letter 98))
              (bool_and (has_octet 98 start_letters) (has_octet 98 (end_letters end))))
      }
  }

proc warn
      (settings : Settings) (keys : List Lettered)
    : HostIO FullAccess (Result IOError Unit)
    visits [Console] =
  match settings {
    MkSettings _ _ _ (MkChoices _ _ _ _ debug) _ ↦
      match debug {
        False ↦ host_pure FullAccess (Result IOError Unit) (Ok IOError Unit MkUnit);
        True ↦
          host_console
            FullAccess
            (Result IOError Unit)
            (write
              ConsoleStream.Stderr
              (bytes_join
                (map
                  Bytes
                  Bytes
                  (λtext. around b"sort: " text b"\n")
                  (warnings settings keys))))
      }
  }
```

## One order

Everything the tool does with lines follows one comparator, `entry_leq`.
`turned`, `by_key` and `then_by` from
[`Algorithm.Sorting.Comparators`](../../catalog/packages/Algorithm/Sorting/Comparators.ken.md)
make it from the orders of the catalog. First, two values:

```ken
fn number_list_leq (x : List Int) (y : List Int) : Bool =
  (Ord_instance_List Int Ord_instance_Int).leq x y

fn magnitude_numbers (magnitude : Magnitude) : List Int =
  match magnitude {
    MkMagnitude numbers _ ↦ numbers
  }

fn magnitude_text (magnitude : Magnitude) : Bytes =
  match magnitude {
    MkMagnitude _ text ↦ text
  }

const magnitude_leq : Magnitude → Magnitude → Bool =
  then_by
    Magnitude
    (by_key Magnitude (List Int) magnitude_numbers number_list_leq)
    (by_key Magnitude Bytes magnitude_text bytes_ord_leq)

fn value_leq (x : Value) (y : Value) : Bool =
  match x {
    Below m ↦
      match y {
        Below n ↦ magnitude_leq n m;
        Above _ ↦ True
      };
    Above m ↦
      match y {
        Below _ ↦ False;
        Above n ↦ magnitude_leq m n
      }
  }
```

An `Entry` is a line with the values of its keys. The keys decide in turn, each
forwards or in reverse, as `reversals` says. If they find no difference, the
lines themselves are compared, unless there is no last comparison.

```ken
data Entry = MkEntry (List Value) Bytes

fn entry_values (entry : Entry) : List Value =
  match entry {
    MkEntry values _ ↦ values
  }

fn entry_line (entry : Entry) : Bytes =
  match entry {
    MkEntry _ line ↦ line
  }

fn first_value (values : List Value) : Value =
  match values {
    Nil ↦ Above zero;
    Cons first _ ↦ first
  }

fn later_values (values : List Value) : List Value =
  match values {
    Nil ↦ Nil Value;
    Cons _ rest ↦ rest
  }

fn values_leq (reversals : List Bool) : List Value → List Value → Bool =
  match reversals {
    Nil ↦ all_equivalent (List Value);
    Cons reversed more ↦
      then_by
        (List Value)
        (by_key (List Value) Value first_value (turned Value value_leq reversed))
        (by_key (List Value) (List Value) later_values (values_leq more))
  }

fn last_leq (last : Option Bool) : Entry → Entry → Bool =
  match last {
    None ↦ all_equivalent Entry;
    Some reversed ↦ turned Entry (by_key Entry Bytes entry_line bytes_ord_leq) reversed
  }

fn entry_leq (reversals : List Bool) (last : Option Bool) : Entry → Entry → Bool =
  then_by Entry (by_key Entry (List Value) entry_values (values_leq reversals)) (last_leq last)
```

The order is total and transitive for every list of keys and every last
comparison. The proofs follow its parts: the laws of the catalog's orders, a
case for each pair of signs, and an induction on the keys.

```ken
theorem magnitude_total : Total Magnitude magnitude_leq =
  then_by::total
    Magnitude
    (by_key Magnitude (List Int) magnitude_numbers number_list_leq)
    (by_key Magnitude Bytes magnitude_text bytes_ord_leq)
    (by_key::total
      Magnitude
      (List Int)
      magnitude_numbers
      number_list_leq
      (Ord_instance_List Int Ord_instance_Int).total)
    (by_key::total Magnitude Bytes magnitude_text bytes_ord_leq bytes_ord_leq::total)

theorem magnitude_transitive : Transitive Magnitude magnitude_leq =
  then_by::transitive
    Magnitude
    (by_key Magnitude (List Int) magnitude_numbers number_list_leq)
    (by_key Magnitude Bytes magnitude_text bytes_ord_leq)
    (by_key::transitive
      Magnitude
      (List Int)
      magnitude_numbers
      number_list_leq
      (Ord_instance_List Int Ord_instance_Int).trans)
    (by_key::transitive Magnitude Bytes magnitude_text bytes_ord_leq bytes_ord_leq::trans)

theorem value_total : Total Value value_leq =
  λx.
    match x {
      Below m ↦
        λy.
          match y {
            Below n ↦ magnitude_total n m;
            Above _ ↦ Proved
          };
      Above m ↦
        λy.
          match y {
            Below _ ↦ Proved;
            Above n ↦ magnitude_total m n
          }
    }

theorem value_transitive : Transitive Value value_leq =
  λx.
    match x {
      Below m ↦
        λy.
          match y {
            Below n ↦
              λz.
                match z {
                  Below k ↦ λfirst. λsecond. magnitude_transitive k n m second first;
                  Above _ ↦ λ_. λ_. Proved
                };
            Above _ ↦
              λz.
                match z {
                  Below _ ↦ λ_. λimpossible. absurd impossible;
                  Above _ ↦ λ_. λ_. Proved
                }
          };
      Above m ↦
        λy.
          match y {
            Below _ ↦ λ_. λimpossible. λ_. absurd impossible;
            Above n ↦
              λz.
                match z {
                  Below _ ↦ λ_. λimpossible. absurd impossible;
                  Above k ↦ magnitude_transitive m n k
                }
          }
    }

theorem values_total (reversals : List Bool) : Total (List Value) (values_leq reversals) =
  match reversals {
    Nil ↦ all_equivalent::total (List Value);
    Cons reversed more ↦
      then_by::total
        (List Value)
        (by_key (List Value) Value first_value (turned Value value_leq reversed))
        (by_key (List Value) (List Value) later_values (values_leq more))
        (by_key::total
          (List Value)
          Value
          first_value
          (turned Value value_leq reversed)
          (turned::total Value value_leq value_total reversed))
        (by_key::total
          (List Value)
          (List Value)
          later_values
          (values_leq more)
          (values_total more))
  }

theorem values_transitive
      (reversals : List Bool)
    : Transitive (List Value) (values_leq reversals) =
  match reversals {
    Nil ↦ all_equivalent::transitive (List Value);
    Cons reversed more ↦
      then_by::transitive
        (List Value)
        (by_key (List Value) Value first_value (turned Value value_leq reversed))
        (by_key (List Value) (List Value) later_values (values_leq more))
        (by_key::transitive
          (List Value)
          Value
          first_value
          (turned Value value_leq reversed)
          (turned::transitive Value value_leq value_transitive reversed))
        (by_key::transitive
          (List Value)
          (List Value)
          later_values
          (values_leq more)
          (values_transitive more))
  }

theorem last_total (last : Option Bool) : Total Entry (last_leq last) =
  match last {
    None ↦ all_equivalent::total Entry;
    Some reversed ↦
      turned::total
        Entry
        (by_key Entry Bytes entry_line bytes_ord_leq)
        (by_key::total Entry Bytes entry_line bytes_ord_leq bytes_ord_leq::total)
        reversed
  }

theorem last_transitive (last : Option Bool) : Transitive Entry (last_leq last) =
  match last {
    None ↦ all_equivalent::transitive Entry;
    Some reversed ↦
      turned::transitive
        Entry
        (by_key Entry Bytes entry_line bytes_ord_leq)
        (by_key::transitive Entry Bytes entry_line bytes_ord_leq bytes_ord_leq::trans)
        reversed
  }

theorem entry_total
      (reversals : List Bool) (last : Option Bool)
    : Total Entry (entry_leq reversals last) =
  then_by::total
    Entry
    (by_key Entry (List Value) entry_values (values_leq reversals))
    (last_leq last)
    (by_key::total
      Entry
      (List Value)
      entry_values
      (values_leq reversals)
      (values_total reversals))
    (last_total last)

theorem entry_transitive
      (reversals : List Bool) (last : Option Bool)
    : Transitive Entry (entry_leq reversals last) =
  then_by::transitive
    Entry
    (by_key Entry (List Value) entry_values (values_leq reversals))
    (last_leq last)
    (by_key::transitive
      Entry
      (List Value)
      entry_values
      (values_leq reversals)
      (values_transitive reversals))
    (last_transitive last)
```

## Sorting, merging and checking

`sorted_entries` sorts with the catalog's `merge_sort`. Under `-u` it then keeps
the first entry of each group of equivalent ones with `dedup`. That is the first
in the input, since `merge_sort` leaves equivalent entries in their order.

```ken
fn sorted_entries
      (le : Entry → Entry → Bool) (unique : Bool) (entries : List Entry)
    : List Entry =
  first_of_each le unique (merge_sort Entry le entries)

fn first_of_each
      (le : Entry → Entry → Bool) (unique : Bool) (entries : List Entry)
    : List Entry =
  match unique {
    False ↦ entries;
    True ↦ dedup Entry (eq_from_ord Entry le) entries
  }
```

`sorted_entries_agree` states the result for every list of keys: it is what the
same steps give with the catalog's reference `sort` in place of `merge_sort`. So
the laws of that sort in `Data.Collections.Derived` hold of the entries before
`-u` drops any. `sort::sorted` says that they are in order, `sort::perm` that
none is lost or added, and `sort::stable_class` that equivalent ones keep the
order of the input. The theorem does not say that a value is what GNU reads from
a line. The test checks that against recorded output.

```ken
theorem sorted_entries_agree
      (reversals : List Bool) (last : Option Bool) (unique : Bool) (entries : List Entry)
    : Equal
        (List Entry)
        (sorted_entries (entry_leq reversals last) unique entries)
        (first_of_each
          (entry_leq reversals last)
          unique
          (sort Entry (entry_leq reversals last) entries)) =
  cong
    (List Entry)
    (List Entry)
    (merge_sort Entry (entry_leq reversals last) entries)
    (sort Entry (entry_leq reversals last) entries)
    (first_of_each (entry_leq reversals last) unique)
    (merge_sort_agrees
      Entry
      (entry_leq reversals last)
      (entry_total reversals last)
      (entry_transitive reversals last)
      entries)
```

Under `-m` the inputs are merged from the last one to the first, two at a time.
Each step takes the smaller of two first entries, and the one of the earlier
input if they are equivalent. So the result takes the smallest of all first
entries each time, as GNU does, also where an input is not in order.

```ken
fn merged_entries
      (le : Entry → Entry → Bool) (unique : Bool) (inputs : List (List Entry))
    : List Entry =
  first_of_each le unique (merge_all le inputs)

fn merge_all (le : Entry → Entry → Bool) (inputs : List (List Entry)) : List Entry =
  match inputs {
    Nil ↦ Nil Entry;
    Cons first more ↦ merge Entry le first (merge_all le more)
  }
```

Under `-c` and `-C` each entry is compared with the one before it as soon as it
is read. Under `-u` an equivalent neighbour is out of order too. After the first
such entry nothing more is read.

```ken
-- What a check knows: the last entry and its number, or the number and the line that is
-- out of order.
data Checked = Unbroken (Option Entry) Int | Disorder Int Bytes

fn check_entry
      (le : Entry → Entry → Bool) (unique : Bool) (checked : Checked) (entry : Entry)
    : Checked =
  match checked {
    Disorder number line ↦ Disorder number line;
    Unbroken earlier count ↦
      let next : Int =
        add_int count 1
      in
        match in_order le unique earlier entry {
          True ↦ Unbroken (Some Entry entry) next;
          False ↦ Disorder next (entry_line entry)
        }
  }

fn in_order
      (le : Entry → Entry → Bool) (unique : Bool) (earlier : Option Entry) (entry : Entry)
    : Bool =
  match earlier {
    None ↦ True;
    Some before ↦
      match le before entry {
        False ↦ False;
        True ↦
          match unique {
            False ↦ True;
            True ↦ bool_not (le entry before)
          }
      }
  }
```

## Lines from chunks

The input arrives in chunks. A line is cut out of its chunk as one value of
`Bytes`, and what a chunk leaves of its last line is held until the next chunk
ends it. A last line without an end counts as a line, and gets one when it is
written.

`cut_lines` goes through a chunk once. The text that is held is joined only
after that, so a line that spans many chunks costs no more for each octet than a
short one.

```ken
-- The lines that end in the chunk, the last one first, and the text after them.
data Cut = MkCut (List Bytes) Bytes

-- The chunk from `start` is the present line. `at` is the place of the first of `octets`.
fn cut_lines
      (end : UInt8)
      (chunk : Bytes)
      (start : Int)
      (at : Int)
      (octets : List UInt8)
      (found : List Bytes)
    : Cut =
  match octets {
    Nil ↦ MkCut found (part chunk start (sub_int at start));
    Cons octet rest ↦
      let next : Int =
        add_int at 1
      in
        match uint8_deceq_eq octet end {
          False ↦ cut_lines end chunk start next rest found;
          True ↦
            cut_lines
              end
              chunk
              next
              next
              rest
              (Cons Bytes (part chunk start (sub_int at start)) found)
        }
  }

fn line_end (nul : Bool) : UInt8 =
  match nul {
    True ↦ 0;
    False ↦ 10
  }

-- The lines in their order, with `text` in front of the first one.
fn joined_lines (text : Bytes) (found : List Bytes) : List Bytes =
  match reverse Bytes found {
    Nil ↦ Nil Bytes;
    Cons first more ↦ Cons Bytes (bytes_concat text first) more
  }
```

`Seen` is what the lines before have come to, and `take_chunk` goes on with a
chunk. A check that has found its line is done.

```ken
-- Entries, the last one first, or a check.
data Seen = Collected (List Entry) | Checks Checked

-- What is seen, and the text of the line that has not ended.
data Carry = MkCarry Seen Bytes

-- What one line needs: how it is read, the comparator, how it is written, and the flags of
-- `-u` and `-z`.
data Plan = MkPlan (Bytes → Entry) (Entry → Entry → Bool) (Bytes → Shown) Bool Bool

fn plan_of (order : Order) (debug : Bool) (unique : Bool) (nul : Bool) : Plan =
  match order {
    MkOrder separator random rules reversals last ↦
      MkPlan
        (entry_of separator random rules)
        (entry_leq reversals last)
        (match debug {
          True ↦ marked_line separator rules last;
          False ↦ plain_line nul
        })
        unique
        nul
  }

fn entry_of
      (separator : Option UInt8) (random : Int) (rules : List KeyRule) (line : Bytes)
    : Entry =
  MkEntry (map KeyRule Value (value_of separator random line) rules) line

fn take_chunk (plan : Plan) (carry : Carry) (chunk : Bytes) : Turn Carry Carry =
  match plan {
    MkPlan _ _ _ _ nul ↦
      match carry {
        MkCarry seen text ↦
          match cut_lines (line_end nul) chunk 0 0 (bytes_to_list chunk) (Nil Bytes) {
            MkCut found left ↦
              match found {
                Nil ↦ Again Carry Carry (MkCarry seen (bytes_concat text left));
                Cons _ _ ↦
                  turn_of (MkCarry (take_lines plan seen (joined_lines text found)) left)
              }
          }
      }
  }

fn turn_of (carry : Carry) : Turn Carry Carry =
  match carry {
    MkCarry seen _ ↦
      match seen {
        Collected _ ↦ Again Carry Carry carry;
        Checks checked ↦
          match checked {
            Unbroken _ _ ↦ Again Carry Carry carry;
            Disorder _ _ ↦ Done Carry Carry carry
          }
      }
  }

fn take_lines (plan : Plan) (seen : Seen) (lines : List Bytes) : Seen =
  match lines {
    Nil ↦ seen;
    Cons line more ↦ take_lines plan (take_line plan seen line) more
  }

fn take_line (plan : Plan) (seen : Seen) (line : Bytes) : Seen =
  match plan {
    MkPlan read le _ unique _ ↦
      match seen {
        Collected entries ↦ Collected (Cons Entry (read line) entries);
        Checks checked ↦ Checks (check_entry le unique checked (read line))
      }
  }

fn at_end (plan : Plan) (carry : Carry) : Seen =
  match carry {
    MkCarry seen text ↦
      match text {
        b"" ↦ seen;
        _ ↦ take_line plan seen text
      }
  }
```

## File names from a file

`--files0-from=F` names a file in which every name ends with NUL. The last one
may lack it. With `-` for F the names come from standard input. No name can be
`-` or empty, and there can be no operand beside this option. The names are read
as lines are, and take the place of the operands.

```ken
proc with_named_inputs
      (cap : Cap FullAccess) (buffer : BufferHandle) (settings : Settings)
    : HostIO FullAccess (Result Ending Settings)
    visits [FS, Console] =
  match settings {
    MkSettings letters keys separator choices operands ↦
      match choices {
        MkChoices _ _ _ names _ ↦
          match names {
            None ↦ host_pure FullAccess (Result Ending Settings) (Ok Ending Settings settings);
            Some file ↦
              match reverse Bytes operands {
                Cons extra _ ↦
                  host_pure
                    FullAccess
                    (Result Ending Settings)
                    (Err
                      Ending
                      Settings
                      (misuse
                        b"sort"
                        (around
                          b"extra operand "
                          (shell_escape_always_bytes extra)
                          b"\nfile operands cannot be combined with --files0-from")));
                Nil ↦
                  host_bind
                    FullAccess
                    (Result Bytes Seen)
                    (Result Ending Settings)
                    (read_input
                      cap
                      names_plan
                      buffer
                      (λ_.
                        bytes_concat
                          b"cannot read file names from "
                          (shell_escape_always_bytes file))
                      (Collected (Nil Entry))
                      file)
                    (λread.
                      host_pure
                        FullAccess
                        (Result Ending Settings)
                        (match names_in file read {
                          Err problem ↦ Err Ending Settings (trouble problem);
                          Ok inputs ↦
                            Ok
                              Ending
                              Settings
                              (MkSettings letters keys separator choices inputs)
                        }))
              }
          }
      }
  }

-- A name is an entry without keys.
const names_plan : Plan =
  MkPlan (λname. MkEntry (Nil Value) name) (all_equivalent Entry) (plain_line True) False True

-- The names, the last one first.
fn names_in (file : Bytes) (read : Result Bytes Seen) : Result Bytes (List Bytes) =
  match read {
    Err problem ↦ Err Bytes (List Bytes) problem;
    Ok seen ↦
      let names : List Bytes =
        map Entry Bytes entry_line (collected seen)
      in
        match names {
          Nil ↦
            Err
              Bytes
              (List Bytes)
              (bytes_concat b"no input from " (shell_escape_always_bytes file));
          Cons _ _ ↦
            match refused_name file 1 (reverse Bytes names) {
              Some problem ↦ Err Bytes (List Bytes) problem;
              None ↦ Ok Bytes (List Bytes) names
            }
        }
  }

fn refused_name (file : Bytes) (place : Int) (names : List Bytes) : Option Bytes =
  match names {
    Nil ↦ None Bytes;
    Cons name more ↦
      match name {
        b"-" ↦ Some Bytes b"when reading file names from stdin, no file name of '-' allowed";
        b"" ↦
          Some
            Bytes
            (bytes_concat
              (shell_escape_bytes file)
              (around b":" (decimal place) b": invalid zero-length file name"));
        _ ↦ refused_name file (add_int place 1) more
      }
  }
```

## Reading

GNU `sort` looks at every operand before it reads any, then opens the file of
`-o`, and reads after that. So a missing input is reported before a folder that
cannot be read, and it leaves the file of `-o` as it was. That file is made if
it is missing, but it is emptied only when all input has been read. So it can be
an input too.

One buffer serves the reads and the writes, since a chunk leaves it as `Bytes`
before it is used again. A `withResource` or `withBuffer` whose release fails
keeps the body's error but not its value, so every body here returns its result
as an error, with `resource_as_error` from `Capability.System.Resource`.

```ken
proc with_buffer
      (body : BufferHandle → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      FullAccess
      ExitCode
      ExitCode
      chunk_capacity
      (λbuffer. resource_as_error FullAccess ExitCode (body buffer)))
    (λdone.
      match done {
        Err e ↦ stop_with FullAccess b"sort" 2 (resource_reason e);
        Ok bracket ↦
          host_pure
            FullAccess
            ExitCode
            (match resource_bracket_end ExitCode bracket {
              ResourceReleased code ↦ code;
              ResourceUnreleased code _ ↦ code;
              ResourceNoValue _ ↦ ExitCode.Failure 2
            })
      })

-- The size of the buffer, and so the most octets that a read gives.
const chunk_capacity : Int = 4096

proc run_job
      (cap : Cap FullAccess) (job : Job) (buffer : BufferHandle)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match job {
    MkJob work order debug unique nul output inputs ↦
      let plan : Plan =
        plan_of order debug unique nul
      in
        match work {
          Checking quiet ↦ check_input cap plan buffer quiet inputs;
          Sorting ↦ arrange cap plan buffer False output inputs;
          Merging ↦ arrange cap plan buffer True output inputs
        }
  }

proc arrange
      (cap : Cap FullAccess)
      (plan : Plan)
      (buffer : BufferHandle)
      (merges : Bool)
      (output : Option Bytes)
      (inputs : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  host_bind
    FullAccess
    (Option Bytes)
    ExitCode
    (first_unreadable cap inputs)
    (λmissing_input.
      match missing_input {
        Some problem ↦ stop_with FullAccess b"sort" 2 problem;
        None ↦
          match output {
            None ↦
              read_and_write
                cap
                plan
                buffer
                merges
                inputs
                b"'standard output'"
                (host_pure FullAccess (Option Bytes) (None Bytes))
                put;
            Some name ↦
              with_file
                cap
                name
                (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrKeep)
                (λfile.
                  read_and_write
                    cap
                    plan
                    buffer
                    merges
                    inputs
                    (shell_escape_bytes name)
                    (emptied name file)
                    (write_piece file buffer))
          }
      })

-- Opens the file of -o and runs the body with it. A failed close is a failed write, unless
-- something failed before it.
proc with_file
      (cap : Cap FullAccess)
      (name : Bytes)
      (mode : ResourceOpenMode)
      (body : Resource ResourceKind.FsHandle → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match name {
    b"" ↦
      stop_with
        FullAccess
        b"sort"
        2
        (about b"open failed: " name (io_error_text IOError.NotFound));
    _ ↦
      host_bind
        FullAccess
        (Result FileError (ResourceBracketResult ExitCode ExitCode))
        ExitCode
        (withResource
          FullAccess
          ExitCode
          ExitCode
          cap
          name
          mode
          (λfile. resource_as_error FullAccess ExitCode (body file)))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦ refused_output cap name cause;
            Ok bracket ↦
              match resource_bracket_end ExitCode bracket {
                ResourceReleased code ↦ host_pure FullAccess ExitCode code;
                ResourceNoValue e ↦ stop_with FullAccess b"sort" 2 (write_error e);
                ResourceUnreleased code e ↦
                  match code {
                    ExitCode.Success ↦ stop_with FullAccess b"sort" 2 (write_error e);
                    ExitCode.Failure _ ↦ host_pure FullAccess ExitCode code
                  }
              }
          })
  }

-- The kernel takes a name with a slash at its end for a folder, if the folder that it would
-- be in is there. The host tells the reason why there is none.
proc refused_output
      (cap : Cap FullAccess) (name : Bytes) (cause : IOError)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match reverse UInt8 (bytes_to_list name) {
    Nil ↦ cannot_open name cause;
    Cons last rest ↦
      match last {
        47 ↦
          host_bind
            FullAccess
            (Result FileError FileMetadata)
            ExitCode
            (host_fs
              FullAccess
              (Result FileError FileMetadata)
              (file_metadata FullAccess cap (folder_of (without_last_name False rest))))
            (λfolder.
              match folder {
                Err _ ↦ cannot_open name cause;
                Ok found ↦
                  match metadata_kind found {
                    FileKind.KDirectory ↦
                      stop_with
                        FullAccess
                        b"sort"
                        2
                        (about b"open failed: " name (errno_text 21));
                    FileKind.KFile ↦ cannot_open name cause;
                    FileKind.KFifo ↦ cannot_open name cause;
                    FileKind.KSocket ↦ cannot_open name cause;
                    FileKind.KBlockDevice ↦ cannot_open name cause;
                    FileKind.KCharDevice ↦ cannot_open name cause;
                    FileKind.KSymlink ↦ cannot_open name cause;
                    FileKind.KOther ↦ cannot_open name cause
                  }
              });
        _ ↦ cannot_open name cause
      }
  }

proc cannot_open
      (name : Bytes) (cause : IOError)
    : HostIO FullAccess ExitCode
    visits [Console] =
  stop_with FullAccess b"sort" 2 (about b"open failed: " name (io_error_text cause))

-- A name from its end, without its last part. `named` says that a part of that was seen.
fn without_last_name (named : Bool) (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        47 ↦
          match named {
            True ↦ octets;
            False ↦ without_last_name False rest
          };
        _ ↦ without_last_name True rest
      }
  }

fn folder_of (backwards : List UInt8) : Bytes =
  match backwards {
    Nil ↦ b".";
    Cons _ _ ↦ list_to_bytes (reverse UInt8 backwards)
  }

fn write_error (failure : ResourceError) : Bytes =
  bytes_concat b"write error: " (resource_reason failure)

-- The message for the first input that cannot be opened. The host takes an empty name
-- for the working directory, so the tool answers for one itself. A named pipe is not
-- opened here, since that would take it from its writer.
proc first_unreadable
      (cap : Cap FullAccess) (inputs : List Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match inputs {
    Nil ↦ host_pure FullAccess (Option Bytes) (None Bytes);
    Cons name more ↦
      match name {
        b"-" ↦ first_unreadable cap more;
        b"" ↦
          host_pure
            FullAccess
            (Option Bytes)
            (Some Bytes (about b"cannot read: " name (io_error_text IOError.NotFound)));
        _ ↦
          host_bind
            FullAccess
            (Option Bytes)
            (Option Bytes)
            (unreadable cap name)
            (λproblem.
              match problem {
                None ↦ first_unreadable cap more;
                Some _ ↦ host_pure FullAccess (Option Bytes) problem
              })
      }
  }

proc unreadable
      (cap : Cap FullAccess) (name : Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileMetadata)
    (Option Bytes)
    (target_metadata FullAccess cap name)
    (λfound.
      match is_pipe found {
        True ↦ host_pure FullAccess (Option Bytes) (None Bytes);
        False ↦
          host_bind
            FullAccess
            (Result FileError (ResourceBracketResult Unit Unit))
            (Option Bytes)
            (withResource
              FullAccess
              Unit
              Unit
              cap
              name
              ResourceOpenMode.ResourceRead
              (λ_. resource_as_error FullAccess Unit (host_pure FullAccess Unit MkUnit)))
            (λopened.
              host_pure
                FullAccess
                (Option Bytes)
                (match opened {
                  Ok _ ↦ None Bytes;
                  Err (MkFileError _ _ cause) ↦
                    Some Bytes (about b"cannot read: " name (io_error_text cause))
                }))
      })

fn is_pipe (found : Result IOError FileMetadata) : Bool =
  match found {
    Err _ ↦ False;
    Ok metadata ↦
      match metadata_kind metadata {
        FileKind.KFifo ↦ True;
        FileKind.KFile ↦ False;
        FileKind.KDirectory ↦ False;
        FileKind.KSocket ↦ False;
        FileKind.KBlockDevice ↦ False;
        FileKind.KCharDevice ↦ False;
        FileKind.KSymlink ↦ False;
        FileKind.KOther ↦ False
      }
  }
```

`read_input` reads one input to its end, or until a check is done. `refused`
makes the message for a failed read from its reason.

```ken
-- Reads the next chunk.
const Source : Type = HostIO FullAccess InputChunk

proc read_input
      (cap : Cap FullAccess)
      (plan : Plan)
      (buffer : BufferHandle)
      (refused : Bytes → Bytes)
      (seen : Seen)
      (name : Bytes)
    : HostIO FullAccess (Result Bytes Seen)
    visits [FS, Console] =
  match name {
    b"-" ↦ read_all plan refused seen (readStdinChunk FullAccess);
    b"" ↦
      host_pure
        FullAccess
        (Result Bytes Seen)
        (Err Bytes Seen (about b"open failed: " name (io_error_text IOError.NotFound)));
    _ ↦
      host_bind
        FullAccess
        (Result FileError (ResourceBracketResult (Result Bytes Seen) (Result Bytes Seen)))
        (Result Bytes Seen)
        (withResource
          FullAccess
          (Result Bytes Seen)
          (Result Bytes Seen)
          cap
          name
          ResourceOpenMode.ResourceRead
          (λfile.
            resource_as_error
              FullAccess
              (Result Bytes Seen)
              (read_all plan refused seen (readNextChunk FullAccess file buffer))))
        (λdone.
          host_pure
            FullAccess
            (Result Bytes Seen)
            (match done {
              Err (MkFileError _ _ cause) ↦
                Err Bytes Seen (about b"open failed: " name (io_error_text cause));
              Ok bracket ↦
                match resource_bracket_end (Result Bytes Seen) bracket {
                  ResourceReleased read ↦ read;
                  ResourceUnreleased _ e ↦
                    Err Bytes Seen (about b"close failed: " name (resource_reason e));
                  ResourceNoValue e ↦
                    Err Bytes Seen (about b"close failed: " name (resource_reason e))
                }
            }))
  }

proc read_all
      (plan : Plan) (refused : Bytes → Bytes) (seen : Seen) (source : Source)
    : HostIO FullAccess (Result Bytes Seen)
    visits [FS, Console] =
  host_bind
    FullAccess
    (Turn Carry (Result Bytes Seen))
    (Result Bytes Seen)
    (repeat_turns
      FullAccess
      Carry
      (Result Bytes Seen)
      (read_chunk plan refused source)
      loop_doublings
      (MkCarry seen b""))
    (λturn.
      host_pure
        FullAccess
        (Result Bytes Seen)
        (match turn {
          Done read ↦ read;
          Again _ ↦ Err Bytes Seen (refused (errno_text 27))
        }))

proc read_chunk
      (plan : Plan) (refused : Bytes → Bytes) (source : Source) (carry : Carry)
    : HostIO FullAccess (Turn Carry (Result Bytes Seen))
    visits [FS, Console] =
  host_bind
    FullAccess
    InputChunk
    (Turn Carry (Result Bytes Seen))
    source
    (λchunk.
      host_pure
        FullAccess
        (Turn Carry (Result Bytes Seen))
        (match chunk {
          InputEnd ↦ Done Carry (Result Bytes Seen) (Ok Bytes Seen (at_end plan carry));
          InputFailed e ↦
            Done Carry (Result Bytes Seen) (Err Bytes Seen (refused (resource_reason e)));
          InputOctets octets ↦
            match take_chunk plan carry octets {
              Done (MkCarry finished _) ↦
                Done Carry (Result Bytes Seen) (Ok Bytes Seen finished);
              Again next ↦ Again Carry (Result Bytes Seen) next
            }
        }))

proc check_input
      (cap : Cap FullAccess)
      (plan : Plan)
      (buffer : BufferHandle)
      (quiet : Bool)
      (inputs : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match inputs {
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons name _ ↦
      host_bind
        FullAccess
        (Result Bytes Seen)
        ExitCode
        (read_input
          cap
          plan
          buffer
          (about b"read failed: " name)
          (Checks (Unbroken (None Entry) 0))
          name)
        (λread.
          match read {
            Err problem ↦ stop_with FullAccess b"sort" 2 problem;
            Ok seen ↦
              match seen {
                Collected _ ↦ host_pure FullAccess ExitCode ExitCode.Success;
                Checks checked ↦
                  match checked {
                    Unbroken _ _ ↦ host_pure FullAccess ExitCode ExitCode.Success;
                    Disorder number line ↦
                      match quiet {
                        True ↦ host_pure FullAccess ExitCode (ExitCode.Failure 1);
                        False ↦ tell (disorder plan name number line) (ExitCode.Failure 1)
                      }
                  }
              }
          })
  }

fn disorder (plan : Plan) (name : Bytes) (number : Int) (line : Bytes) : Bytes =
  match plan {
    MkPlan _ _ _ _ nul ↦
      bytes_join
        (Cons Bytes name
        (Cons Bytes (around b":" (decimal number) b": disorder: ")
        (Cons Bytes (with_end nul line)
        (Nil Bytes))))
  }

fn decimal (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))

fn with_end (nul : Bool) (line : Bytes) : Bytes = bytes_concat line (one_octet (line_end nul))
```

The entries of all inputs are one list for a sort. For a merge each input gives
a list of its own.

```ken
-- The lists of entries, the last input first. A sort has one list.
proc read_inputs
      (cap : Cap FullAccess)
      (plan : Plan)
      (buffer : BufferHandle)
      (merges : Bool)
      (lists : List (List Entry))
      (inputs : List Bytes)
    : HostIO FullAccess (Result Bytes (List (List Entry)))
    visits [FS, Console] =
  match inputs {
    Nil ↦
      host_pure
        FullAccess
        (Result Bytes (List (List Entry)))
        (Ok Bytes (List (List Entry)) lists);
    Cons name more ↦
      match begin_list merges lists {
        MkLists present earlier ↦
          host_bind
            FullAccess
            (Result Bytes Seen)
            (Result Bytes (List (List Entry)))
            (read_input cap plan buffer (about b"read failed: " name) (Collected present) name)
            (λread.
              match read {
                Err problem ↦
                  host_pure
                    FullAccess
                    (Result Bytes (List (List Entry)))
                    (Err Bytes (List (List Entry)) problem);
                Ok seen ↦
                  read_inputs
                    cap
                    plan
                    buffer
                    merges
                    (Cons (List Entry) (collected seen) earlier)
                    more
              })
      }
  }

-- The list that an input goes on with, and the finished ones.
data Lists = MkLists (List Entry) (List (List Entry))

fn begin_list (merges : Bool) (lists : List (List Entry)) : Lists =
  match merges {
    True ↦ MkLists (Nil Entry) lists;
    False ↦
      match lists {
        Nil ↦ MkLists (Nil Entry) (Nil (List Entry));
        Cons present earlier ↦ MkLists present earlier
      }
  }

fn collected (seen : Seen) : List Entry =
  match seen {
    Collected entries ↦ entries;
    Checks _ ↦ Nil Entry
  }

fn arranged (plan : Plan) (merges : Bool) (lists : List (List Entry)) : List Entry =
  match plan {
    MkPlan _ le _ unique _ ↦
      let inputs : List (List Entry) =
        reverse (List Entry) (map (List Entry) (List Entry) (reverse Entry) lists)
      in
        match merges {
          True ↦ merged_entries le unique inputs;
          False ↦
            match inputs {
              Nil ↦ Nil Entry;
              Cons all _ ↦ sorted_entries le unique all
            }
        }
  }
```

## Writing

The lines are written in pieces of 4,096 octets. `fill` puts lines together
until there is more than one piece, or no line is left.

If a write fails, GNU says either `write failed` or `fflush failed`. The second
is for the octets that were still in its buffer at the end. Those are the last
piece, unless it is a full one and its last line has filled it alone. In that
case GNU has written it at once. If the reader of a pipe has gone, the run ends
without a message.

Under `--debug` GNU does not notice a write that fails while it puts out marks.
It then drops the 4,096 octets of its buffer and the one that did not fit, and
goes on. So it says `write failed` only if a later write fails within a line of
the input. This tool stops at the first failure, and `noticed_later` works out
which of the two GNU would say, if every later write fails as well.

```ken
-- What came of a write. ReaderGone is for a pipe that nobody reads any more.
data Written = AllWritten | NotWritten Bytes | ReaderGone

const Writer : Type = Bytes → HostIO FullAccess Written

-- The text that waits, whether its last line has 4,096 octets or more, how many octets at
-- its end are marks, and the entries after it.
data Waiting = MkWaiting Bytes Bool Int (List Entry)

fn fill (show : Bytes → Shown) (waiting : Waiting) : Waiting =
  match waiting {
    MkWaiting text long marks entries ↦ filled show text long marks entries
  }

fn filled
      (show : Bytes → Shown) (text : Bytes) (long : Bool) (marks : Int) (entries : List Entry)
    : Waiting =
  match entries {
    Nil ↦ MkWaiting text long marks entries;
    Cons entry rest ↦
      match leq_int (bytes_length text) chunk_capacity {
        False ↦ MkWaiting text long marks entries;
        True ↦
          match show (entry_line entry) {
            MkShown shown under ↦
              filled
                show
                (bytes_concat text shown)
                (bool_and (eq_int under 0) (leq_int chunk_capacity (bytes_length shown)))
                under
                rest
          }
      }
  }

proc read_and_write
      (cap : Cap FullAccess)
      (plan : Plan)
      (buffer : BufferHandle)
      (merges : Bool)
      (inputs : List Bytes)
      (output : Bytes)
      (prepare : HostIO FullAccess (Option Bytes))
      (writer : Writer)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result Bytes (List (List Entry)))
    ExitCode
    (read_inputs cap plan buffer merges (Nil (List Entry)) inputs)
    (λread.
      match read {
        Err problem ↦ stop_with FullAccess b"sort" 2 problem;
        Ok lists ↦
          host_bind
            FullAccess
            (Option Bytes)
            ExitCode
            prepare
            (λrefused.
              match refused {
                Some problem ↦ stop_with FullAccess b"sort" 2 problem;
                None ↦ write_entries plan output writer (arranged plan merges lists)
              })
      })

proc emptied
      (name : Bytes) (file : Resource ResourceKind.FsHandle)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    (Option Bytes)
    (without_text file)
    (λdone.
      host_pure
        FullAccess
        (Option Bytes)
        (match done {
          Ok _ ↦ None Bytes;
          Err e ↦
            Some
              Bytes
              (around (shell_escape_bytes name) b": error truncating: " (resource_reason e))
        }))

-- Only a regular file has a length. GNU writes to a pipe or a device as it is.
proc without_text
      (file : Resource ResourceKind.FsHandle)
    : HostIO FullAccess (Result ResourceError Unit)
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError FileMetadata)
    (Result ResourceError Unit)
    (resourceMetadata FullAccess file)
    (λobserved.
      match observed {
        Err e ↦ host_pure FullAccess (Result ResourceError Unit) (Err ResourceError Unit e);
        Ok metadata ↦
          match is_regular metadata {
            True ↦ setLength FullAccess file 0;
            False ↦
              host_pure FullAccess (Result ResourceError Unit) (Ok ResourceError Unit MkUnit)
          }
      })

fn is_regular (metadata : FileMetadata) : Bool =
  match metadata_kind metadata {
    FileKind.KFile ↦ True;
    FileKind.KDirectory ↦ False;
    FileKind.KSymlink ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

proc write_entries
      (plan : Plan) (output : Bytes) (writer : Writer) (entries : List Entry)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match plan {
    MkPlan _ _ show _ _ ↦
      host_bind
        FullAccess
        (Turn Waiting Written)
        ExitCode
        (repeat_turns
          FullAccess
          Waiting
          Written
          (write_next show output writer)
          loop_doublings
          (fill show (MkWaiting b"" False 0 entries)))
        (λturn.
          match turn {
            Done written ↦
              match written {
                AllWritten ↦ host_pure FullAccess ExitCode ExitCode.Success;
                NotWritten problem ↦ stop_with FullAccess b"sort" 2 problem;
                ReaderGone ↦ host_pure FullAccess ExitCode (ExitCode.Failure 2)
              };
            Again _ ↦
              stop_with FullAccess b"sort" 2 (write_problem b"write" output (errno_text 27))
          })
  }

proc write_next
      (show : Bytes → Shown) (output : Bytes) (writer : Writer) (waiting : Waiting)
    : HostIO FullAccess (Turn Waiting Written)
    visits [FS, Console] =
  match waiting {
    MkWaiting text long marks entries ↦
      let
        left : Int = sub_int (bytes_length text) chunk_capacity;
        last : Bool = leq_int left 0;
        piece : Bytes =
          (match last {
            True ↦ text;
            False ↦ part text 0 chunk_capacity
          });
        noticed : Bool =
          (match last {
            True ↦ bool_and long (eq_int left 0);
            False ↦
              bool_or
                (bool_not (leq_int left marks))
                (noticed_later show (held_by_gnu (bytes_length text)) entries)
          });
        call : Bytes =
          (match noticed {
            True ↦ b"write";
            False ↦ b"fflush"
          })
      in
        match text {
          b"" ↦ host_pure FullAccess (Turn Waiting Written) (Done Waiting Written AllWritten);
          _ ↦
            host_bind
              FullAccess
              Written
              (Turn Waiting Written)
              (writer piece)
              (λwritten.
                host_pure
                  FullAccess
                  (Turn Waiting Written)
                  (match written {
                    NotWritten why ↦
                      Done Waiting Written (NotWritten (write_problem call output why));
                    ReaderGone ↦ Done Waiting Written ReaderGone;
                    AllWritten ↦
                      match last {
                        True ↦ Done Waiting Written AllWritten;
                        False ↦
                          Again
                            Waiting
                            Written
                            (fill
                              show
                              (MkWaiting (part text chunk_capacity left) long marks entries))
                      }
                  }))
        }
  }

-- `held` is the count of octets in GNU's buffer after a failure that it did not notice.
fn noticed_later (show : Bytes → Shown) (held : Int) (entries : List Entry) : Bool =
  match entries {
    Nil ↦ False;
    Cons entry more ↦
      match show (entry_line entry) {
        MkShown shown marks ↦
          let with_line : Int =
            add_int held (sub_int (bytes_length shown) marks)
          in
            match leq_int with_line chunk_capacity {
              False ↦ True;
              True ↦ noticed_later show (held_by_gnu (add_int with_line marks)) more
            }
      }
  }

fn held_by_gnu (octets : Int) : Int = mod_int octets (add_int chunk_capacity 1)

fn write_problem (call : Bytes) (output : Bytes) (why : Bytes) : Bytes =
  bytes_join
    (Cons Bytes call
    (Cons Bytes b" failed: "
    (Cons Bytes output
    (Cons Bytes b": "
    (Cons Bytes why
    (Cons Bytes b"\nsort: write error"
    (Nil Bytes)))))))

proc write_piece
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (text : Bytes)
    : HostIO FullAccess Written
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    Written
    (writeNextBytes FullAccess file buffer text)
    (λwritten.
      host_pure
        FullAccess
        Written
        (match written {
          Ok _ ↦ AllWritten;
          Err e ↦
            match resource_io_error e {
              None ↦ NotWritten (resource_reason e);
              Some cause ↦ failed_write cause
            }
        }))

proc put (text : Bytes) : HostIO FullAccess Written visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Written
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure
        FullAccess
        Written
        (match written {
          Ok _ ↦ AllWritten;
          Err cause ↦ failed_write cause
        }))

fn failed_write (cause : IOError) : Written =
  match is_broken_pipe cause {
    True ↦ ReaderGone;
    False ↦ NotWritten (io_error_text cause)
  }

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some number ↦ eq_int number 32
  }
```

## Messages

A name is printed bare in a message unless it needs quotes, and always bare by
`-c`. The reason is the C library's text for the host's error.

```ken
-- Writes `sort: ` and the message to stderr and ends with this code, whether or not it
-- could be written.
proc tell (message : Bytes) (code : ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console
      FullAccess
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat b"sort: " message)))
    (λ_. host_pure FullAccess ExitCode code)

fn about (what : Bytes) (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat what (around (shell_escape_bytes name) b": " why)

-- A host error has the C library's text. Every other resource failure is the tool's own and
-- has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }
```

## Exit codes

- **0:** Everything was written, or the input is in order.
- **1:** `-c` or `-C` found a line that is out of order, or a word after
  `--sort` or `--check` is not one of theirs.
- **2:** An option was refused, a file could not be opened, read or written, or
  the reader of standard output has gone. Only the last has no message.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **`-g` does not round.** GNU rounds each number to its `long double`, which
  holds about 19 digits. Two numbers that differ only after them are equal there
  and not here.
- **The order of `-R`** for a given source is this tool's own.
- **All input is held in memory,** except by `-c` and `-C`. GNU puts what does
  not fit into files in the directory of `-T`. This tool makes no such file, so
  it does not matter whether that directory exists.
- **`-m` with `-o` and an input that cannot be read** leaves the file of `-o` as
  it was. GNU has emptied it by then.
- **Three limits of the machine.** GNU refuses a `--batch-size` above the limit
  of open files, a `--parallel` for which it does not get the memory, and a
  percentage of `-S` whose part of the memory does not fit in 64 bits. The host
  does not tell the tool about these limits. So it refuses only a number that
  does not fit in 64 bits itself, for `--batch-size` without GNU's second line,
  which names the limit.
- **An octet number near 2^64** in a key, as in `-k1.18446744073709551615`,
  leads past the end of the line, as every number does that is too large. GNU
  adds it to an address, which overflows, and compares octets that are not in
  the line.
- **A field number of 2^64 - 1 or more** in an old key, as in
  `+18446744073709551615`, is a field that no line has. GNU adds one, which
  overflows, and takes the first field. `--debug` names the number as it is
  written, where GNU names one that fits in 64 bits.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 2. Neither prints anything.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit code 0. GNU prints
  `Bad file descriptor` and exits 2.

## Time and memory

One run each with an optimized build of `ken`, on a busy machine, of lines of
about 29 octets: a word, a number and two more words, in no order. The time is
processor time, and 5.5 s of each run is checking the program. Every output
equalled GNU's, except that of `-R`, which had the same lines.

| Options | 64 KiB | 128 KiB | Twice the input takes |
|---|---|---|---|
| none | 11.0 s, 82 MiB | 18.2 s, 87 MiB | 2.3 times as long |
| `-n` | 20.7 s, 87 MiB | 42.2 s, 94 MiB | 2.4 times as long |
| `-k2,2n -k1,1` | 24.9 s, 96 MiB | 50.4 s, 112 MiB | 2.3 times as long |
| `-k2,2g` | 24.3 s, 92 MiB | 47.7 s, 103 MiB | 2.2 times as long |
| `-R` | 13.7 s, 91 MiB | 25.3 s, 101 MiB | 2.4 times as long |

The last column leaves out the time of an empty file. An empty file takes 76
MiB, so an octet of these files costs between 85 and 320 bytes. The test holds
the bound of 1 KiB for each octet that is added.

Reading 64 KiB and cutting it into lines takes about 2 s. The rest is reading
the keys and comparing. A comparison of whole lines costs more than one of short
keys, since `bytes_ord_leq` goes through both to the end of the shorter one.
Under `-n` these files are ordered that way too, because every line begins with
a word and so has the number zero.

Short lines cost more, since every line has an entry of its own. 65,536 lines of
one letter, 128 KiB, take 125 s and 225 MiB, about 1.2 KiB for each octet. They
do not exhaust the stack.

Under `-g` a hexadecimal number with a very small power of two is slow, because
it has as many decimal digits: `0x1p-16000` has 11,184 and takes about 0.8 s.

## Authoring findings

- **Loops over a chunk carry no long text.** `Bytes` is copied when it is handed
  on, so a loop that passed the held text on at each octet would cost the length
  of the line for each octet of it. `cut_lines` returns the pieces, and they are
  joined once.
- **The proof has the shape of the order.** An order that is made of `by_key`,
  `turned` and `then_by` has its laws from the same parts in the same places. A
  new option that reads a value from a key needs no proof at all: `-g` and `-R`
  came later, and no theorem changed.
- **Keys before comparing.** Each order of GNU `sort` is an order of values that
  can be read from one line alone. So the comparator does not know the options,
  only which keys are in reverse.
- **Reserved words.** `program`, `law` and `result` cannot be names.
