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
| `-M`, `--month-sort` | compare by the name of a month, as `JAN` |
| `-V`, `--version-sort` | compare with runs of digits as numbers |
| `--sort=WORD` | the same as the option for `numeric`, `human-numeric`, `month` or `version` |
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
| `--help`, `--version` | print this tool's text and exit |

`-S`, `-T`, `--parallel`, `--batch-size` and `--compress-program` set how GNU
`sort` uses memory, disks and processors. Their arguments are checked and have
no other effect. `+N -M` is an old form of `-k`. GNU `sort` has five more
options, `-g`, `-R`, `--random-source`, `--debug` and `--files0-from`, which
this tool refuses.

All these orders are [one order](#one-order), made from the options and proved
to be total and transitive. So the result is the one of the catalog's reference
sort, and lines that compare equal keep their order.

## Contents

1. [The program](#the-program)
2. [Options and operands](#options-and-operands)
3. [Options with a value](#options-with-a-value)
4. [Long options](#long-options)
5. [Numbers in options](#numbers-in-options)
6. [How a key is written](#how-a-key-is-written)
7. [What the options ask for](#what-the-options-ask-for)
8. [Where a key is in a line](#where-a-key-is-in-a-line)
9. [What a key is worth](#what-a-key-is-worth)
10. [One order](#one-order)
11. [Sorting, merging and checking](#sorting-merging-and-checking)
12. [Lines from chunks](#lines-from-chunks)
13. [Reading](#reading)
14. [Writing](#writing)
15. [Messages](#messages)
16. [Exit codes](#exit-codes)
17. [Divergences from GNU](#divergences-from-gnu)
18. [Time and memory](#time-and-memory)
19. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS AFull FollowWithinScope`. It reads
files and creates or replaces the one of `-o`, all under the working directory,
also through a symbolic link that stays there.

```ken
program capabilities FS AFull FollowWithinScope

import Algorithm.Sorting.Comparators
  (Total, Transitive, all_equivalent, by_key, then_by, turned)

import Algorithm.Sorting.Dedup (dedup)

import Algorithm.Sorting.MergeSort (merge, merge_sort, merge_sort_agrees)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.Buffer (BufferHandle)

import Capability.System.ErrorText
  (NoneLost,
    after_write,
    errno_text,
    io_error_errno,
    io_error_text,
    resource_io_error,
    write_error_text)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readFileChunk,
    readStdinChunk,
    repeat_turns,
    setLength,
    writeBytesAt)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses
  (Ord,
    Ord_instance_Int,
    Ord_instance_List,
    bool_and,
    bool_not,
    bool_or,
    bytes_deceq_eq,
    bytes_ord_leq,
    uint8_deceq_eq)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (eq_from_ord, filter, list_append, map, reverse, sort)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.VersionOrder (version_key)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_arguments (rules_of env) no_settings argv {
            Err ending ↦ finish_early ending;
            Ok settings ↦
              match job_of settings {
                Err ending ↦ finish_early ending;
                Ok job ↦ with_buffer (run_job cap job)
              }
          }
      }
  }
```

## Options and operands

Options and operands may come in any order. The arguments are read from left to
right, and the first one that is refused ends the run. After `--` every argument
is an operand, and a lone `-` is one anywhere.

Two names in the environment change this. If `POSIXLY_CORRECT` is set, even to
nothing, the first operand ends the options. If `_POSIX2_VERSION` is a number
from 200112 to 200808, `+N` is a file name and not a key.

```ken
-- Whether an operand ends the options, and whether `+N` is a key.
data Rules = MkRules Bool Bool

fn rules_of (env : List (Prod Bytes Bytes)) : Rules =
  MkRules
    (match environment_value b"POSIXLY_CORRECT" env {
      None ↦ False;
      Some _ ↦ True
    })
    (match environment_value b"_POSIX2_VERSION" env {
      None ↦ True;
      Some text ↦
        match count_at (bytes_to_list text) {
          NoCount ↦ True;
          MkCount version rest ↦
            bool_not
              (bool_and
                (is_empty rest)
                (bool_and (leq_int 200112 version) (leq_int version 200808)))
        }
    })

fn is_empty (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons _ _ ↦ False
  }
```

Every option without a value is kept as its letter. The letters, the keys and
the operands are held with the last one first.

```ken
-- The letters, the keys, the separator, the file of -o, the program of
-- --compress-program, and the operands.
data Settings =
  MkSettings (List UInt8) (List Key) (Option UInt8) (Option Bytes) (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings (Nil UInt8) (Nil Key) (None UInt8) (None Bytes) (None Bytes) (Nil Bytes)

-- Why the options ended the run: an exit code and a refusal, or a text for stdout.
data Ending = Refusal ExitCode Bytes | OwnText Bytes

-- What an option leaves: settings, or a wish for the next argument as its value, with
-- the message if there is none.
data Step = Continue Settings | WantsValue Valued Settings Ending | Stop Ending

fn read_arguments
      (rules : Rules) (seen : Settings) (argv : List Bytes)
    : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind rules seen first {
        Operand ends ↦
          match ends {
            True ↦ Ok Ending Settings (with_operands seen argv);
            False ↦ read_arguments rules (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Ending Settings (with_operands seen rest);
        OldKey start ↦
          match rest {
            Nil ↦ Ok Ending Settings (with_key seen (MkKey start (None Edge)));
            Cons second more ↦
              match old_end second {
                NoOldEnd ↦ read_arguments rules (with_key seen (MkKey start (None Edge))) rest;
                BadOldEnd problem ↦ Err Ending Settings (trouble problem);
                OldEnd end ↦
                  read_arguments rules (with_key seen (MkKey start (Some Edge end))) more
              }
          };
        Options step ↦
          match step {
            Stop ending ↦ Err Ending Settings ending;
            Continue next ↦ read_arguments rules next rest;
            WantsValue option next lacking ↦
              match rest {
                Nil ↦ Err Ending Settings lacking;
                Cons value more ↦
                  match with_value option next value {
                    Err ending ↦ Err Ending Settings ending;
                    Ok later ↦ read_arguments rules later more
                  }
              }
          }
      }
  }

-- `Operand True` ends the options.
data Argument = Operand Bool | EndOfOptions | OldKey Edge | Options Step

fn argument_kind (rules : Rules) (seen : Settings) (argument : Bytes) : Argument =
  match rules {
    MkRules posix old_keys ↦
      match bytes_to_list argument {
        Nil ↦ Operand posix;
        Cons first rest ↦
          match first {
            45 ↦
              match rest {
                Nil ↦ Operand posix;
                Cons second name ↦
                  match second {
                    45 ↦
                      match name {
                        Nil ↦ EndOfOptions;
                        Cons _ _ ↦ Options (read_long seen argument (split_value name))
                      };
                    _ ↦ Options (read_letters seen rest)
                  }
              };
            43 ↦
              match old_keys {
                False ↦ Operand posix;
                True ↦
                  match old_start rest {
                    None ↦ Operand posix;
                    Some start ↦ OldKey start
                  }
              };
            _ ↦ Operand posix
          }
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings letters keys separator output compressor operands ↦
      MkSettings letters keys separator output compressor (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (operands : List Bytes) : Settings =
  match operands {
    Nil ↦ seen;
    Cons first rest ↦ with_operands (with_operand seen first) rest
  }

fn with_key (seen : Settings) (key : Key) : Settings =
  match seen {
    MkSettings letters keys separator output compressor operands ↦
      MkSettings letters (Cons Key key keys) separator output compressor operands
  }
```

Letters may share an argument. A letter with a value takes the rest of the
argument, or else the next one. `-c` and `-C` exclude each other at once.

```ken
data Letter = Flag | Takes Valued | Missing | Unknown

fn letter_kind (letter : UInt8) : Letter =
  match letter {
    107 ↦ Takes KeyText;
    116 ↦ Takes Separator;
    111 ↦ Takes Output;
    83 ↦ Takes (MemorySize b"-S");
    84 ↦ Takes Unused;
    103 ↦ Missing;
    82 ↦ Missing;
    _ ↦
      match has letter b"bcCdfhimMnrsuVz" {
        True ↦ Flag;
        False ↦ Unknown
      }
  }

fn has (octet : UInt8) (letters : Bytes) : Bool = contains octet (bytes_to_list letters)

fn contains (octet : UInt8) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match uint8_deceq_eq octet first {
        True ↦ True;
        False ↦ contains octet rest
      }
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter_kind letter {
        Unknown ↦ Stop (misuse (around b"invalid option -- '" (one_octet letter) b"'"));
        Missing ↦ Stop (missing (bytes_concat b"-" (one_octet letter)));
        Flag ↦
          match with_letter seen letter {
            Err ending ↦ Stop ending;
            Ok next ↦ read_letters next more
          };
        Takes option ↦
          match more {
            Nil ↦
              WantsValue
                option
                seen
                (misuse (around b"option requires an argument -- '" (one_octet letter) b"'"));
            Cons _ _ ↦ stepped (with_value option seen (list_to_bytes more))
          }
      }
  }

fn stepped (changed : Result Ending Settings) : Step =
  match changed {
    Err ending ↦ Stop ending;
    Ok next ↦ Continue next
  }

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn with_letter (seen : Settings) (letter : UInt8) : Result Ending Settings =
  match seen {
    MkSettings letters keys separator output compressor operands ↦
      let all : List UInt8 =
        Cons UInt8 letter letters
      in
        match bool_and (contains 99 all) (contains 67 all) {
          True ↦ Err Ending Settings (incompatible b"cC");
          False ↦ Ok Ending Settings (MkSettings all keys separator output compressor operands)
        }
  }

fn incompatible (letters : Bytes) : Ending =
  trouble (around b"options '-" letters b"' are incompatible")

fn missing (option : Bytes) : Ending =
  trouble (around b"option '" option b"' is not supported yet")

fn trouble (problem : Bytes) : Ending = Refusal (ExitCode.Failure 2) problem

fn misuse (problem : Bytes) : Ending = trouble (with_hint problem)

fn with_hint (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'sort --help' for more information."

fn around (before : Bytes) (text : Bytes) (after_it : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after_it)
```

## Options with a value

`-t` takes one octet, or `\0` for the octet NUL. It may be repeated with the
same octet only, and `-o` with the same name only. The words of `--sort` and
`--check` may be shortened to any start that fits one meaning, and a wrong word
ends the run with exit code 1.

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
  | SortWord
  | CheckWord
  | Unused

fn with_value (option : Valued) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match option {
    KeyText ↦
      match read_key value {
        Err ending ↦ Err Ending Settings ending;
        Ok key ↦ Ok Ending Settings (with_key seen key)
      };
    Separator ↦ with_separator seen (separator_of value);
    Output ↦ with_output seen value;
    MemorySize name ↦ if_accepted seen (memory_size_problem name value);
    Parallel ↦ if_accepted seen (parallel_problem value);
    BatchSize ↦ if_accepted seen (batch_size_problem value);
    CompressProgram ↦ with_program seen value;
    SortWord ↦ with_word seen b"--sort" sort_words value;
    CheckWord ↦ with_word seen b"--check" check_words value;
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
        MkSettings letters keys separator output compressor operands ↦
          let next : Settings =
            MkSettings letters keys (Some UInt8 octet) output compressor operands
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

fn with_output (seen : Settings) (name : Bytes) : Result Ending Settings =
  match seen {
    MkSettings letters keys separator output compressor operands ↦
      match agrees output name {
        False ↦ Err Ending Settings (trouble b"multiple output files specified");
        True ↦
          Ok
            Ending
            Settings
            (MkSettings letters keys separator (Some Bytes name) compressor operands)
      }
  }

fn with_program (seen : Settings) (name : Bytes) : Result Ending Settings =
  match seen {
    MkSettings letters keys separator output compressor operands ↦
      match agrees compressor name {
        False ↦ Err Ending Settings (trouble b"multiple compress programs specified");
        True ↦
          Ok
            Ending
            Settings
            (MkSettings letters keys separator output (Some Bytes name) operands)
      }
  }

fn agrees (earlier : Option Bytes) (name : Bytes) : Bool =
  match earlier {
    None ↦ True;
    Some held ↦ bytes_deceq_eq held name
  }

-- A word, and the letter that it stands for.
data Word = MkWord Bytes UInt8

const sort_words : List Word =
  Cons Word (MkWord b"general-numeric" 103)
  (Cons Word (MkWord b"human-numeric" 104)
  (Cons Word (MkWord b"month" 77)
  (Cons Word (MkWord b"numeric" 110)
  (Cons Word (MkWord b"random" 82)
  (Cons Word (MkWord b"version" 86)
  (Nil Word))))))

const check_words : List Word =
  Cons Word (MkWord b"quiet" 67)
  (Cons Word (MkWord b"silent" 67)
  (Cons Word (MkWord b"diagnose-first" 99)
  (Nil Word)))

fn with_word
      (seen : Settings) (option : Bytes) (words : List Word) (value : Bytes)
    : Result Ending Settings =
  match filter Word (word_starts_with value) words {
    Nil ↦ Err Ending Settings (bad_word b"invalid" option words value);
    Cons first more ↦
      match first {
        MkWord name letter ↦
          match more {
            Cons _ _ ↦ Err Ending Settings (bad_word b"ambiguous" option words value);
            Nil ↦
              match letter_kind letter {
                Flag ↦ with_letter seen letter;
                Missing ↦ Err Ending Settings (missing (around option b"=" name));
                Takes _ ↦ Err Ending Settings (missing (around option b"=" name));
                Unknown ↦ Err Ending Settings (missing (around option b"=" name))
              }
          }
      }
  }

fn word_starts_with (start : Bytes) (word : Word) : Bool =
  match word {
    MkWord name _ ↦ starts_with start name
  }

fn starts_with (start : Bytes) (text : Bytes) : Bool =
  match bytes_slice text 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

fn bad_word (what : Bytes) (option : Bytes) (words : List Word) (value : Bytes) : Ending =
  Refusal
    (ExitCode.Failure 1)
    (with_hint
      (bytes_join
        (Cons Bytes what
        (Cons Bytes b" argument "
        (Cons Bytes (quote_operand_bytes value)
        (Cons Bytes (around b" for '" option b"'\nValid arguments are:")
        (Cons Bytes (word_list (None UInt8) words)
        (Nil Bytes))))))))

-- Words with one meaning share a line.
fn word_list (above : Option UInt8) (words : List Word) : Bytes =
  match words {
    Nil ↦ b"";
    Cons word more ↦
      match word {
        MkWord name letter ↦
          bytes_concat
            (around
              (match is_same above letter {
                True ↦ b", '";
                False ↦ b"\n  - '"
              })
              name
              b"'")
            (word_list (Some UInt8 letter) more)
      }
  }

fn is_same (held : Option UInt8) (octet : UInt8) : Bool =
  match held {
    None ↦ False;
    Some other ↦ uint8_deceq_eq other octet
  }
```

## Long options

A long option may be shortened to any start that fits one name only. The table
is in the order in which GNU lists the names if a start fits several. A full
name fits itself, also where a longer one starts with it, as `--version-sort`
does with `--version`.

```ken
-- LongMaybe takes a value only after `=`.
data LongKind = LongFlag UInt8 | LongValue Valued | LongMaybe | LongText Bytes | LongMissing

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--ignore-leading-blanks" (LongFlag 98))
    (Cons LongName (MkLongName b"--check" LongMaybe)
    (Cons LongName (MkLongName b"--compress-program" (LongValue CompressProgram))
    (Cons LongName (MkLongName b"--debug" LongMissing)
    (Cons LongName (MkLongName b"--dictionary-order" (LongFlag 100))
    (Cons LongName (MkLongName b"--ignore-case" (LongFlag 102))
    (Cons LongName (MkLongName b"--files0-from" LongMissing)
    (Cons LongName (MkLongName b"--general-numeric-sort" LongMissing)
    (Cons LongName (MkLongName b"--ignore-nonprinting" (LongFlag 105))
    (Cons LongName (MkLongName b"--key" (LongValue KeyText))
    (Cons LongName (MkLongName b"--merge" (LongFlag 109))
    (Cons LongName (MkLongName b"--month-sort" (LongFlag 77))
    (Cons LongName (MkLongName b"--numeric-sort" (LongFlag 110))
    (Cons LongName (MkLongName b"--human-numeric-sort" (LongFlag 104))
    (Cons LongName (MkLongName b"--version-sort" (LongFlag 86))
    (Cons LongName (MkLongName b"--random-sort" LongMissing)
    (Cons LongName (MkLongName b"--random-source" LongMissing)
    (Cons LongName (MkLongName b"--sort" (LongValue SortWord))
    (Cons LongName (MkLongName b"--output" (LongValue Output))
    (Cons LongName (MkLongName b"--reverse" (LongFlag 114))
    (Cons LongName (MkLongName b"--stable" (LongFlag 115))
    (Cons LongName (MkLongName b"--batch-size" (LongValue BatchSize))
    (Cons LongName (MkLongName b"--buffer-size" (LongValue (MemorySize b"--buffer-size")))
    (Cons LongName (MkLongName b"--field-separator" (LongValue Separator))
    (Cons LongName (MkLongName b"--temporary-directory" (LongValue Unused))
    (Cons LongName (MkLongName b"--unique" (LongFlag 117))
    (Cons LongName (MkLongName b"--zero-terminated" (LongFlag 122))
    (Cons LongName (MkLongName b"--parallel" (LongValue Parallel))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"sort (Ken examples)\n"))
    (Nil LongName))))))))))))))))))))))))))))))

-- A long option's name without its dashes, and the text after `=`.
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

fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      let start : Bytes =
        bytes_concat b"--" (list_to_bytes octets)
      in
        match candidates start {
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

fn candidates (start : Bytes) : List LongName =
  match filter LongName (long_is start) long_names {
    Nil ↦ filter LongName (long_starts_with start) long_names;
    Cons full _ ↦ Cons LongName full (Nil LongName)
  }

fn long_is (text : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ bytes_deceq_eq name text
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ starts_with start name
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
        LongFlag letter ↦ without_value name value (stepped (with_letter seen letter));
        LongText text ↦ without_value name value (Stop (OwnText text));
        LongMissing ↦ Stop (missing name);
        LongMaybe ↦
          match value {
            None ↦ stepped (with_letter seen 99);
            Some text ↦ stepped (with_value CheckWord seen text)
          };
        LongValue option ↦
          match value {
            None ↦
              WantsValue
                option
                seen
                (misuse (around b"option '" name b"' requires an argument"));
            Some text ↦ stepped (with_value option seen text)
          }
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: sort [OPTION]... [FILE]...\n"
    (Cons Bytes b"Write the lines of every FILE, sorted together, to standard output.\n"
    (Cons Bytes b"With no FILE, or where FILE is -, read standard input.\n\n"
    (Cons Bytes b"What is compared:\n"
    (Cons Bytes b"  -k, --key=F[.C][LETTERS][,F[.C][LETTERS]]  from field F, octet C, to\n"
    (Cons Bytes b"                                 field F, octet C; LETTERS are bdfhiMnrV\n"
    (Cons Bytes b"  -t, --field-separator=C        fields end at C\n"
    (Cons Bytes b"  -b, --ignore-leading-blanks    leave out blanks at the start\n"
    (Cons Bytes b"  -d, --dictionary-order         only blanks, letters and digits\n"
    (Cons Bytes b"  -i, --ignore-nonprinting       only printable characters\n"
    (Cons Bytes b"  -f, --ignore-case              small letters as large ones\n\n"
    (Cons Bytes b"The order:\n"
    (Cons Bytes b"  -n, --numeric-sort             by numbers\n"
    (Cons Bytes b"  -h, --human-numeric-sort       by numbers with a size letter, as 2K\n"
    (Cons Bytes b"  -M, --month-sort               by months, as JAN\n"
    (Cons Bytes b"  -V, --version-sort             with runs of digits as numbers\n"
    (Cons Bytes b"      --sort=WORD                numeric, human-numeric, month, version\n"
    (Cons Bytes b"  -r, --reverse                  the largest first\n"
    (Cons Bytes b"  -s, --stable                   lines with equal keys keep their order\n\n"
    (Cons Bytes b"What is done:\n"
    (Cons Bytes b"  -c, --check                    say where the input is not in order\n"
    (Cons Bytes b"  -C, --check=quiet              the same by the exit code only\n"
    (Cons Bytes b"  -m, --merge                    merge sorted files\n"
    (Cons Bytes b"  -u, --unique                   keep the first of equal lines\n"
    (Cons Bytes b"  -o, --output=FILE              write to FILE\n"
    (Cons Bytes b"  -z, --zero-terminated          lines end with NUL\n\n"
    (Cons Bytes b"Checked and otherwise without effect: -S, --buffer-size=SIZE,\n"
    (Cons Bytes b"-T, --temporary-directory=DIR, --parallel=N, --batch-size=N,\n"
    (Cons Bytes b"--compress-program=PROGRAM.\n\n"
    (Cons Bytes b"      --help                     print this text and exit\n"
    (Cons Bytes b"      --version                  print the version and exit\n"
    (Nil Bytes))))))))))))))))))))))))))))))))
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

data Key = MkKey Edge (Option Edge)

-- What was read, and the text after it.
data Edged = MkEdged Edge (List UInt8)

fn read_key (value : Bytes) : Result Ending Key =
  match read_edge value True (bytes_to_list value) {
    Err ending ↦ Err Ending Key ending;
    Ok (MkEdged start rest) ↦
      match rest {
        Nil ↦ Ok Ending Key (MkKey start (None Edge));
        Cons comma more ↦
          match comma {
            44 ↦
              match read_edge value False more {
                Err ending ↦ Err Ending Key ending;
                Ok (MkEdged end after) ↦
                  match after {
                    Nil ↦ Ok Ending Key (MkKey start (Some Edge end));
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
                        False ↦ with_key_letters (MkPlace field octet) (Nil UInt8) after
                      }
                  };
                _ ↦ with_key_letters (whole_field starts field) (Nil UInt8) rest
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

fn with_key_letters
      (place : Place) (letters : List UInt8) (text : List UInt8)
    : Result Ending Edged =
  match text {
    Nil ↦ Ok Ending Edged (MkEdged (MkEdge place letters) text);
    Cons first rest ↦
      match has first ordering_letters {
        True ↦ with_key_letters place (Cons UInt8 first letters) rest;
        False ↦
          match letter_kind first {
            Missing ↦ Err Ending Edged (missing (bytes_concat b"-" (one_octet first)));
            Flag ↦ Ok Ending Edged (MkEdged (MkEdge place letters) text);
            Takes _ ↦ Ok Ending Edged (MkEdged (MkEdge place letters) text);
            Unknown ↦ Ok Ending Edged (MkEdged (MkEdge place letters) text)
          }
      }
  }

const ordering_letters : Bytes = b"bdfhiMnrV"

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
                  Ok Bytes Edged (with_old_letters (MkPlace fields octets) (Nil UInt8) after)
              };
            _ ↦ Ok Bytes Edged (with_old_letters (MkPlace fields 0) (Nil UInt8) rest)
          }
      }
  }

fn with_old_letters (place : Place) (letters : List UInt8) (text : List UInt8) : Edged =
  match text {
    Nil ↦ MkEdged (MkEdge place letters) text;
    Cons first rest ↦
      match has first ordering_letters {
        True ↦ with_old_letters place (Cons UInt8 first letters) rest;
        False ↦ MkEdged (MkEdge place letters) text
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

-- How the text of a key is read. The flag is that of `f`.
data Reading = AsText Kept Bool | AsVersion Kept Bool | AsNumber Bool | AsMonth

-- Where a key begins and ends, each with the flag of `b`, and how it is read.
data KeyRule = MkKeyRule Place Bool (Option Limit) Reading

data Limit = MkLimit Place Bool

-- The separator, the keys, which of them are in reverse, and the last comparison:
-- none, or one that is in reverse or not.
data Order = MkOrder (Option UInt8) (List KeyRule) (List Bool) (Option Bool)

-- Checking has the flag of `-C`.
data Work = Sorting | Merging | Checking Bool

-- What to do, the order, the flags of `-u` and `-z`, the file of `-o`, and the inputs.
data Job = MkJob Work Order Bool Bool (Option Bytes) (List Bytes)

fn job_of (settings : Settings) : Result Ending Job =
  match settings {
    MkSettings letters keys separator output _ operands ↦
      match rules_for letters (reverse Key keys) {
        Err ending ↦ Err Ending Job ending;
        Ok lettered ↦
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
                    (map Lettered KeyRule rule_of lettered)
                    (map Lettered Bool in_reverse lettered)
                    (last_comparison letters lettered))
                  (contains 117 letters)
                  (contains 122 letters)
                  output
                  (match operands {
                    Nil ↦ Cons Bytes b"-" (Nil Bytes);
                    Cons _ _ ↦ reverse Bytes operands
                  }))
          }
      }
  }

fn work_of
      (letters : List UInt8) (output : Option Bytes) (operands : List Bytes)
    : Result Ending Work =
  let
    loud : Bool = contains 99 letters;
    quiet : Bool = contains 67 letters;
    letter : Bytes =
      (match loud {
        True ↦ b"c";
        False ↦ b"C"
      })
  in
    match bool_or loud quiet {
      False ↦
        Ok
          Ending
          Work
          (match contains 109 letters {
            True ↦ Merging;
            False ↦ Sorting
          });
      True ↦
        match second_of operands {
          Some extra ↦
            Err
              Ending
              Work
              (trouble
                (bytes_concat
                  (around b"extra operand " (quote_operand_bytes extra) b" not allowed with -")
                  letter));
          None ↦
            match output {
              Some _ ↦ Err Ending Work (incompatible (bytes_concat letter b"o"));
              None ↦ Ok Ending Work (Checking quiet)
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
  match bool_and (bool_or (contains 115 letters) (contains 117 letters)) (any_key keys) {
    True ↦ None Bool;
    False ↦ Some Bool (contains 114 letters)
  }

fn any_key (keys : List Lettered) : Bool =
  match keys {
    Nil ↦ False;
    Cons _ _ ↦ True
  }
```

`rules_for` gives each key its letters and refuses those that do not go
together: only `d`, `i` and `V` go with each other, and `b`, `f` and `r` with
all. The options are refused only if a key takes them or if there is no key.

```ken
-- A key and all the letters that count for it.
data Lettered = MkLettered Key (List UInt8)

fn rules_for (letters : List UInt8) (keys : List Key) : Result Ending (List Lettered) =
  let given : List UInt8 =
    filter UInt8 (λletter. has letter ordering_letters) letters
  in
    match keys {
      Cons _ _ ↦ all_lettered given keys;
      Nil ↦
        match is_empty (filter UInt8 (λletter.bool_not (uint8_deceq_eq letter 114)) given) {
          True ↦ Ok Ending (List Lettered) (Nil Lettered);
          False ↦ all_lettered given (Cons Key whole_line (Nil Key))
        }
    }

const whole_line : Key = MkKey (MkEdge (MkPlace 1 1) (Nil UInt8)) (None Edge)

fn all_lettered (given : List UInt8) (keys : List Key) : Result Ending (List Lettered) =
  match keys {
    Nil ↦ Ok Ending (List Lettered) (Nil Lettered);
    Cons key more ↦
      match with_letters_for given key {
        MkLettered whole letters ↦
          match clash letters {
            Some named ↦ Err Ending (List Lettered) (incompatible named);
            None ↦
              match all_lettered given more {
                Err ending ↦ Err Ending (List Lettered) ending;
                Ok later ↦
                  Ok Ending (List Lettered) (Cons Lettered (MkLettered whole letters) later)
              }
          }
      }
  }

fn with_letters_for (given : List UInt8) (key : Key) : Lettered =
  match key {
    MkKey (MkEdge start start_letters) end ↦
      match list_append UInt8 start_letters (end_letters end) {
        Cons first more ↦ MkLettered key (Cons UInt8 first more);
        Nil ↦
          MkLettered
            (MkKey
              (MkEdge start given)
              (match end {
                None ↦ None Edge;
                Some (MkEdge place _) ↦ Some Edge (MkEdge place given)
              }))
            given
      }
  }

fn end_letters (end : Option Edge) : List UInt8 =
  match end {
    None ↦ Nil UInt8;
    Some (MkEdge _ letters) ↦ letters
  }

-- The letters to name in a refusal, if there is one. `i` is not named beside `d`.
fn clash (letters : List UInt8) : Option Bytes =
  let
    texts : Bytes = held_of b"diV" letters;
    named : Bytes =
      held_of
        (match contains 100 letters {
          True ↦ b"dfhMnV";
          False ↦ b"fhiMnV"
        })
        letters
  in
    match leq_int
      (add_int (bytes_length (held_of b"hMn" letters)) (at_most_one (bytes_length texts)))
      1 {
      True ↦ None Bytes;
      False ↦ Some Bytes named
    }

fn at_most_one (count : Int) : Int =
  match leq_int 1 count {
    True ↦ 1;
    False ↦ 0
  }

-- Those of `wanted` that are among the letters.
fn held_of (wanted : Bytes) (letters : List UInt8) : Bytes =
  list_to_bytes (filter UInt8 (λletter. contains letter letters) (bytes_to_list wanted))

fn in_reverse (lettered : Lettered) : Bool =
  match lettered {
    MkLettered _ letters ↦ contains 114 letters
  }

fn rule_of (lettered : Lettered) : KeyRule =
  match lettered {
    MkLettered (MkKey (MkEdge start start_letters) end) letters ↦
      MkKeyRule
        start
        (contains 98 start_letters)
        (match end {
          None ↦ None Limit;
          Some (MkEdge place letters_there) ↦
            Some Limit (MkLimit place (contains 98 letters_there))
        })
        (reading_of letters)
  }

fn reading_of (letters : List UInt8) : Reading =
  let
    fold : Bool = contains 102 letters;
    kept : Kept =
      (match contains 100 letters {
        True ↦ Dictionary;
        False ↦
          match contains 105 letters {
            True ↦ Printing;
            False ↦ AllOctets
          }
      })
  in
    match contains 110 letters {
      True ↦ AsNumber False;
      False ↦
        match contains 104 letters {
          True ↦ AsNumber True;
          False ↦
            match contains 77 letters {
              True ↦ AsMonth;
              False ↦
                match contains 86 letters {
                  True ↦ AsVersion kept fold;
                  False ↦ AsText kept fold
                }
            }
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
fn key_text (separator : Option UInt8) (rule : KeyRule) (line : Bytes) : Bytes =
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
          True ↦ part line start (sub_int end start);
          False ↦ b""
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
| `-M` | 1 to 12, or 0 without a month | none |
| `-n` | 0, and the count of digits before the point | the digits, without the point |
| `-h` | the size letter, and the count of digits before the point | the digits, without the point |

A number is written without the zeros at its start and at the end of its
fraction. More digits before the point make a larger number. If the counts
agree, the points line up, and the digits order the two as text. So the length
of a number is not bounded and no digit is lost. Zero has no sign and no size.

```ken
-- Numbers, and then text.
data Magnitude = MkMagnitude (List Int) Bytes

data Value = Below Magnitude | Above Magnitude

fn value_of (separator : Option UInt8) (line : Bytes) (rule : KeyRule) : Value =
  match rule {
    MkKeyRule _ _ _ reading ↦
      let text : Bytes =
        key_text separator rule line
      in
        match reading {
          AsText kept fold ↦ Above (MkMagnitude (Nil Int) (compared_text kept fold text));
          AsVersion kept fold ↦
            Above (MkMagnitude (version_key (compared_text kept fold text)) b"");
          AsMonth ↦
            Above
              (MkMagnitude
                (Cons
                  Int
                  (month_of (first_three (without_blanks (bytes_to_list text))))
                  (Nil Int))
                b"");
          AsNumber sized ↦ number_value sized (without_blanks (bytes_to_list text))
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
fn number_value (sized : Bool) (text : List UInt8) : Value =
  match text {
    Nil ↦ Above zero;
    Cons first rest ↦
      match first {
        45 ↦
          match number_of sized rest {
            None ↦ Above zero;
            Some size ↦ Below size
          };
        _ ↦
          match number_of sized text {
            None ↦ Above zero;
            Some size ↦ Above size
          }
      }
  }

const zero : Magnitude = MkMagnitude (Nil Int) b""

-- None for zero.
fn number_of (sized : Bool) (text : List UInt8) : Option Magnitude =
  match split_digits (without_zeros text) {
    MkSplit whole after ↦
      match split_fraction after {
        MkSplit fraction later ↦
          match list_append UInt8 whole fraction {
            Nil ↦ None Magnitude;
            Cons first more ↦
              Some
                Magnitude
                (MkMagnitude
                  (Cons
                    Int
                    (match sized {
                      True ↦ size_rank later;
                      False ↦ 0
                    })
                  (Cons Int (bytes_length (list_to_bytes whole))
                  (Nil Int)))
                  (list_to_bytes (Cons UInt8 first more)))
          }
      }
  }

-- The digits at the start of a text, and what follows.
data Split = MkSplit (List UInt8) (List UInt8)

fn split_digits (text : List UInt8) : Split =
  match text {
    Nil ↦ MkSplit (Nil UInt8) text;
    Cons first rest ↦
      match is_digit first {
        False ↦ MkSplit (Nil UInt8) text;
        True ↦
          match split_digits rest {
            MkSplit digits after ↦ MkSplit (Cons UInt8 first digits) after
          }
      }
  }

fn split_fraction (text : List UInt8) : Split =
  match text {
    Nil ↦ MkSplit (Nil UInt8) text;
    Cons first rest ↦
      match first {
        46 ↦
          match split_digits rest {
            MkSplit digits after ↦ MkSplit (without_last_zeros digits) after
          };
        _ ↦ MkSplit (Nil UInt8) text
      }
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

-- What one line needs: how it is read, the comparator, and the flags of `-u` and `-z`.
data Plan = MkPlan (Bytes → Entry) (Entry → Entry → Bool) Bool Bool

fn plan_of (order : Order) (unique : Bool) (nul : Bool) : Plan =
  match order {
    MkOrder separator rules reversals last ↦
      MkPlan (entry_of separator rules) (entry_leq reversals last) unique nul
  }

fn entry_of (separator : Option UInt8) (rules : List KeyRule) (line : Bytes) : Entry =
  MkEntry (map KeyRule Value (value_of separator line) rules) line

fn take_chunk (plan : Plan) (carry : Carry) (chunk : Bytes) : Turn Carry Carry =
  match plan {
    MkPlan _ _ _ nul ↦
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
    MkPlan read le unique _ ↦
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
      (body : BufferHandle → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      AFull
      ExitCode
      ExitCode
      chunk_capacity
      (λbuffer. resource_as_error AFull ExitCode (body buffer)))
    (λdone.
      match done {
        Err e ↦ complain (resource_reason e);
        Ok bracket ↦
          host_pure
            AFull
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
      (cap : Cap AFull) (job : Job) (buffer : BufferHandle)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match job {
    MkJob work order unique nul output inputs ↦
      let plan : Plan =
        plan_of order unique nul
      in
        match work {
          Checking quiet ↦ check_input cap plan buffer quiet inputs;
          Sorting ↦ arrange cap plan buffer False output inputs;
          Merging ↦ arrange cap plan buffer True output inputs
        }
  }

proc arrange
      (cap : Cap AFull)
      (plan : Plan)
      (buffer : BufferHandle)
      (merges : Bool)
      (output : Option Bytes)
      (inputs : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  host_bind
    AFull
    (Option Bytes)
    ExitCode
    (first_unreadable cap inputs)
    (λmissing_input.
      match missing_input {
        Some problem ↦ complain problem;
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
                (host_pure AFull (Option Bytes) (None Bytes))
                (λ_ text. put text);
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
      (cap : Cap AFull)
      (name : Bytes)
      (mode : ResourceOpenMode)
      (body : Resource ResourceKind.FsHandle → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match name {
    b"" ↦ complain (about b"open failed: " name (io_error_text IOError.NotFound));
    _ ↦
      host_bind
        AFull
        (Result FileError (ResourceBracketResult ExitCode ExitCode))
        ExitCode
        (withResource
          AFull
          ExitCode
          ExitCode
          cap
          name
          mode
          (λfile. resource_as_error AFull ExitCode (body file)))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦ refused_output cap name cause;
            Ok bracket ↦
              match resource_bracket_end ExitCode bracket {
                ResourceReleased code ↦ host_pure AFull ExitCode code;
                ResourceNoValue e ↦ complain (write_error e);
                ResourceUnreleased code e ↦
                  match code {
                    ExitCode.Success ↦ complain (write_error e);
                    ExitCode.Failure _ ↦ host_pure AFull ExitCode code
                  }
              }
          })
  }

-- The kernel takes a name with a slash at its end for a folder, if the folder that it would
-- be in is there. The host tells the reason why there is none.
proc refused_output
      (cap : Cap AFull) (name : Bytes) (cause : IOError)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match reverse UInt8 (bytes_to_list name) {
    Nil ↦ cannot_open name cause;
    Cons last rest ↦
      match last {
        47 ↦
          host_bind
            AFull
            (Result FileError FileMetadata)
            ExitCode
            (host_fs
              AFull
              (Result FileError FileMetadata)
              (file_metadata AFull cap (folder_of (without_last_name False rest))))
            (λfolder.
              match folder {
                Err _ ↦ cannot_open name cause;
                Ok found ↦
                  match metadata_kind found {
                    FileKind.KDirectory ↦
                      complain (about b"open failed: " name (errno_text 21));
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

proc cannot_open (name : Bytes) (cause : IOError) : HostIO AFull ExitCode visits [Console] =
  complain (about b"open failed: " name (io_error_text cause))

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
-- for the working directory, so the tool answers for one itself.
proc first_unreadable
      (cap : Cap AFull) (inputs : List Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match inputs {
    Nil ↦ host_pure AFull (Option Bytes) (None Bytes);
    Cons name more ↦
      match name {
        b"-" ↦ first_unreadable cap more;
        b"" ↦
          host_pure
            AFull
            (Option Bytes)
            (Some Bytes (about b"cannot read: " name (io_error_text IOError.NotFound)));
        _ ↦
          host_bind
            AFull
            (Result FileError (ResourceBracketResult Unit Unit))
            (Option Bytes)
            (withResource
              AFull
              Unit
              Unit
              cap
              name
              ResourceOpenMode.ResourceRead
              (λ_. resource_as_error AFull Unit (host_pure AFull Unit MkUnit)))
            (λopened.
              match opened {
                Ok _ ↦ first_unreadable cap more;
                Err (MkFileError _ _ cause) ↦
                  host_pure
                    AFull
                    (Option Bytes)
                    (Some Bytes (about b"cannot read: " name (io_error_text cause)))
              })
      }
  }
```

`read_input` reads one input to its end, or until a check is done.

```ken
-- The chunk at an offset.
const Source : Type = Int → HostIO AFull InputChunk

-- The offset of the next read, and what is carried.
data Position = MkPosition Int Carry

proc read_input
      (cap : Cap AFull) (plan : Plan) (buffer : BufferHandle) (seen : Seen) (name : Bytes)
    : HostIO AFull (Result Bytes Seen)
    visits [FS, Console] =
  match name {
    b"-" ↦ read_all plan name seen (λ_. readStdinChunk AFull);
    b"" ↦
      host_pure
        AFull
        (Result Bytes Seen)
        (Err Bytes Seen (about b"open failed: " name (io_error_text IOError.NotFound)));
    _ ↦
      host_bind
        AFull
        (Result FileError (ResourceBracketResult (Result Bytes Seen) (Result Bytes Seen)))
        (Result Bytes Seen)
        (withResource
          AFull
          (Result Bytes Seen)
          (Result Bytes Seen)
          cap
          name
          ResourceOpenMode.ResourceRead
          (λfile.
            resource_as_error
              AFull
              (Result Bytes Seen)
              (read_all plan name seen (readFileChunk AFull file buffer))))
        (λdone.
          host_pure
            AFull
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
      (plan : Plan) (name : Bytes) (seen : Seen) (source : Source)
    : HostIO AFull (Result Bytes Seen)
    visits [FS, Console] =
  host_bind
    AFull
    (Turn Position (Result Bytes Seen))
    (Result Bytes Seen)
    (repeat_turns
      AFull
      Position
      (Result Bytes Seen)
      (read_chunk plan name source)
      loop_doublings
      (MkPosition 0 (MkCarry seen b"")))
    (λturn.
      host_pure
        AFull
        (Result Bytes Seen)
        (match turn {
          Done read ↦ read;
          Again _ ↦ Err Bytes Seen (about b"read failed: " name (errno_text 27))
        }))

proc read_chunk
      (plan : Plan) (name : Bytes) (source : Source) (position : Position)
    : HostIO AFull (Turn Position (Result Bytes Seen))
    visits [FS, Console] =
  match position {
    MkPosition offset carry ↦
      host_bind
        AFull
        InputChunk
        (Turn Position (Result Bytes Seen))
        (source offset)
        (λchunk.
          host_pure
            AFull
            (Turn Position (Result Bytes Seen))
            (match chunk {
              InputEnd ↦ Done Position (Result Bytes Seen) (Ok Bytes Seen (at_end plan carry));
              InputFailed e ↦
                Done
                  Position
                  (Result Bytes Seen)
                  (Err Bytes Seen (about b"read failed: " name (resource_reason e)));
              InputOctets octets ↦
                match take_chunk plan carry octets {
                  Done (MkCarry finished _) ↦
                    Done Position (Result Bytes Seen) (Ok Bytes Seen finished);
                  Again next ↦
                    Again
                      Position
                      (Result Bytes Seen)
                      (MkPosition (add_int offset (bytes_length octets)) next)
                }
            }))
  }

proc check_input
      (cap : Cap AFull)
      (plan : Plan)
      (buffer : BufferHandle)
      (quiet : Bool)
      (inputs : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match inputs {
    Nil ↦ host_pure AFull ExitCode ExitCode.Success;
    Cons name _ ↦
      host_bind
        AFull
        (Result Bytes Seen)
        ExitCode
        (read_input cap plan buffer (Checks (Unbroken (None Entry) 0)) name)
        (λread.
          match read {
            Err problem ↦ complain problem;
            Ok seen ↦
              match seen {
                Collected _ ↦ host_pure AFull ExitCode ExitCode.Success;
                Checks checked ↦
                  match checked {
                    Unbroken _ _ ↦ host_pure AFull ExitCode ExitCode.Success;
                    Disorder number line ↦
                      match quiet {
                        True ↦ host_pure AFull ExitCode (ExitCode.Failure 1);
                        False ↦ tell (disorder plan name number line) (ExitCode.Failure 1)
                      }
                  }
              }
          })
  }

fn disorder (plan : Plan) (name : Bytes) (number : Int) (line : Bytes) : Bytes =
  match plan {
    MkPlan _ _ _ nul ↦
      bytes_join
        (Cons Bytes (shell_escape_bytes name)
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
      (cap : Cap AFull)
      (plan : Plan)
      (buffer : BufferHandle)
      (merges : Bool)
      (lists : List (List Entry))
      (inputs : List Bytes)
    : HostIO AFull (Result Bytes (List (List Entry)))
    visits [FS, Console] =
  match inputs {
    Nil ↦
      host_pure AFull (Result Bytes (List (List Entry))) (Ok Bytes (List (List Entry)) lists);
    Cons name more ↦
      match begin_list merges lists {
        MkLists present earlier ↦
          host_bind
            AFull
            (Result Bytes Seen)
            (Result Bytes (List (List Entry)))
            (read_input cap plan buffer (Collected present) name)
            (λread.
              match read {
                Err problem ↦
                  host_pure
                    AFull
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
    MkPlan _ le unique _ ↦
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

```ken
-- What came of a write. ReaderGone is for a pipe that nobody reads any more.
data Written = AllWritten | NotWritten Bytes | ReaderGone

-- Writes at an offset.
const Writer : Type = Int → Bytes → HostIO AFull Written

-- The text that waits, whether its last line has 4,096 octets or more, and the entries
-- after it.
data Waiting = MkWaiting Bytes Bool (List Entry)

fn fill (nul : Bool) (text : Bytes) (long : Bool) (entries : List Entry) : Waiting =
  match entries {
    Nil ↦ MkWaiting text long entries;
    Cons entry rest ↦
      match leq_int (bytes_length text) chunk_capacity {
        False ↦ MkWaiting text long entries;
        True ↦
          let line : Bytes =
            with_end nul (entry_line entry)
          in
            fill nul (bytes_concat text line) (leq_int chunk_capacity (bytes_length line)) rest
      }
  }

-- The offset of the next write, and what waits.
data Unwritten = MkUnwritten Int Waiting

proc read_and_write
      (cap : Cap AFull)
      (plan : Plan)
      (buffer : BufferHandle)
      (merges : Bool)
      (inputs : List Bytes)
      (output : Bytes)
      (prepare : HostIO AFull (Option Bytes))
      (writer : Writer)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  host_bind
    AFull
    (Result Bytes (List (List Entry)))
    ExitCode
    (read_inputs cap plan buffer merges (Nil (List Entry)) inputs)
    (λread.
      match read {
        Err problem ↦ complain problem;
        Ok lists ↦
          host_bind
            AFull
            (Option Bytes)
            ExitCode
            prepare
            (λrefused.
              match refused {
                Some problem ↦ complain problem;
                None ↦ write_entries plan output writer (arranged plan merges lists)
              })
      })

proc emptied
      (name : Bytes) (file : Resource ResourceKind.FsHandle)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    (Option Bytes)
    (setLength AFull file 0)
    (λdone.
      host_pure
        AFull
        (Option Bytes)
        (match done {
          Ok _ ↦ None Bytes;
          Err e ↦
            Some
              Bytes
              (around (shell_escape_bytes name) b": error truncating: " (resource_reason e))
        }))

proc write_entries
      (plan : Plan) (output : Bytes) (writer : Writer) (entries : List Entry)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match plan {
    MkPlan _ _ _ nul ↦
      host_bind
        AFull
        (Turn Unwritten Written)
        ExitCode
        (repeat_turns
          AFull
          Unwritten
          Written
          (write_next nul output writer)
          loop_doublings
          (MkUnwritten 0 (fill nul b"" False entries)))
        (λturn.
          match turn {
            Done written ↦
              match written {
                AllWritten ↦ host_pure AFull ExitCode ExitCode.Success;
                NotWritten problem ↦ complain problem;
                ReaderGone ↦ host_pure AFull ExitCode (ExitCode.Failure 2)
              };
            Again _ ↦ complain (write_problem b"write" output (errno_text 27))
          })
  }

proc write_next
      (nul : Bool) (output : Bytes) (writer : Writer) (unwritten : Unwritten)
    : HostIO AFull (Turn Unwritten Written)
    visits [FS, Console] =
  match unwritten {
    MkUnwritten offset (MkWaiting text long entries) ↦
      let
        left : Int = sub_int (bytes_length text) chunk_capacity;
        last : Bool = leq_int left 0;
        piece : Bytes =
          (match last {
            True ↦ text;
            False ↦ part text 0 chunk_capacity
          });
        call : Bytes =
          (match bool_and last (bool_not (bool_and long (eq_int left 0))) {
            True ↦ b"fflush";
            False ↦ b"write"
          })
      in
        match text {
          b"" ↦ host_pure AFull (Turn Unwritten Written) (Done Unwritten Written AllWritten);
          _ ↦
            host_bind
              AFull
              Written
              (Turn Unwritten Written)
              (writer offset piece)
              (λwritten.
                host_pure
                  AFull
                  (Turn Unwritten Written)
                  (match written {
                    NotWritten why ↦
                      Done Unwritten Written (NotWritten (write_problem call output why));
                    ReaderGone ↦ Done Unwritten Written ReaderGone;
                    AllWritten ↦
                      match last {
                        True ↦ Done Unwritten Written AllWritten;
                        False ↦
                          Again
                            Unwritten
                            Written
                            (MkUnwritten
                              (add_int offset chunk_capacity)
                              (fill nul (part text chunk_capacity left) long entries))
                      }
                  }))
        }
  }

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
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (text : Bytes)
    : HostIO AFull Written
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    Written
    (writeBytesAt AFull file offset buffer text)
    (λwritten.
      host_pure
        AFull
        Written
        (match written {
          Ok _ ↦ AllWritten;
          Err e ↦ NotWritten (resource_reason e)
        }))

proc put (text : Bytes) : HostIO AFull Written visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Written
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure
        AFull
        Written
        (match written {
          Ok _ ↦ AllWritten;
          Err cause ↦
            match is_broken_pipe cause {
              True ↦ ReaderGone;
              False ↦ NotWritten (io_error_text cause)
            }
        }))

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some number ↦ eq_int number 32
  }
```

## Messages

A name is printed bare in a message unless it needs quotes. The reason is the C
library's text for the host's error.

```ken
proc finish_early (ending : Ending) : HostIO AFull ExitCode visits [Console] =
  match ending {
    Refusal code problem ↦ tell (bytes_concat problem b"\n") code;
    OwnText text ↦
      host_bind
        AFull
        (Result IOError Unit)
        ExitCode
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λwritten.
          match write_error_text (after_write written NoneLost) {
            None ↦ host_pure AFull ExitCode ExitCode.Success;
            Some problem ↦ complain problem
          })
  }

proc complain (problem : Bytes) : HostIO AFull ExitCode visits [Console] =
  tell (bytes_concat problem b"\n") (ExitCode.Failure 2)

-- Writes `sort: ` and the message to stderr and ends with this code, whether or not it
-- could be written.
proc tell (message : Bytes) (code : ExitCode) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat b"sort: " message)))
    (λ_. host_pure AFull ExitCode code)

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

- **Five options are refused:** `-g`, `-R`, `--random-source`, `--debug` and
  `--files0-from`, their long names, and `g` and `R` in a key. The message is
  `sort: option '-g' is not supported yet`, with exit code 2.
- **`--help` and `--version`** print this tool's own text.
- **All input is held in memory,** except by `-c` and `-C`. GNU puts what does
  not fit into files in the directory of `-T`. This tool makes no such file, so
  it does not matter whether that directory exists.
- **Only paths under the working directory,** also for `-o`. An absolute path, a
  path through `..` and a symbolic link that leads out of that directory fail
  with `Capability denied`. GNU follows them.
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
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 2. Neither prints anything.
- **A named pipe** as an input fails with `read failed: p: Illegal seek`,
  because a file is read at an offset. As the file of `-o` it fails with
  `p: error truncating: Invalid argument`. GNU reads and writes it. Both wait
  until another program opens its other end. Standard input may be a pipe.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit code 0. GNU prints
  `Bad file descriptor` and exits 2.

## Time and memory

One run each with an optimized build of `ken`, on a busy machine, of lines of
about 29 octets: a word, a number and two more words, in no order. The time is
processor time, and 5.3 s of each run is checking the program. Every output
equalled GNU's.

| Options | 64 KiB | 128 KiB | Twice the input takes |
|---|---|---|---|
| none | 10.7 s, 78 MiB | 17.9 s, 83 MiB | 2.3 times as long |
| `-n` | 19.6 s, 82 MiB | 39.9 s, 90 MiB | 2.4 times as long |
| `-k2,2n -k1,1` | 23.1 s, 91 MiB | 43.6 s, 106 MiB | 2.2 times as long |

The last column leaves out the time of an empty file. An empty file takes 72
MiB, so an octet of these files costs between 90 and 310 bytes. The test holds
the bound of 1 KiB for each octet that is added.

Reading 64 KiB and cutting it into lines takes about 2 s. The rest is reading
the keys and comparing. A comparison of whole lines costs more than one of short
keys, since `bytes_ord_leq` goes through both to the end of the shorter one.
Under `-n` these files are ordered that way too, because every line begins with
a word and so has the number zero.

Short lines cost more, since every line has an entry of its own. 65,536 lines of
one letter, 128 KiB, take 125 s and 225 MiB, about 1.2 KiB for each octet. They
do not exhaust the stack.

## Authoring findings

- **Loops over a chunk carry no long text.** `Bytes` is copied when it is handed
  on, so a loop that passed the held text on at each octet would cost the length
  of the line for each octet of it. `cut_lines` returns the pieces, and they are
  joined once.
- **The proof has the shape of the order.** An order that is made of `by_key`,
  `turned` and `then_by` has its laws from the same parts in the same places. A
  new option that reads a value from a key needs no proof at all.
- **Keys before comparing.** Each order of GNU `sort` is an order of values that
  can be read from one line alone. So the comparator does not know the options,
  only which keys are in reverse.
- **Reserved words.** `program`, `law` and `result` cannot be names.
