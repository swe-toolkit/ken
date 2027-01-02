# `uniq`: print adjacent equal lines once

`uniq [OPTION]... [INPUT [OUTPUT]]` prints the first line of each group of
adjacent equal lines, as GNU `uniq` does with `LC_ALL=C`. With no INPUT, or
where INPUT is `-`, it reads standard input. With no OUTPUT, or where OUTPUT is
`-`, it writes to standard output. Run it from the directory that holds the
files:

```sh
ken run examples/uniq/uniq.ken.md -- [OPTION]... [INPUT [OUTPUT]]
```

| Option | Effect |
|---|---|
| `-c`, `--count` | put the number of lines in the group before the line |
| `-d`, `--repeated` | print only groups of two or more lines |
| `-u`, `--unique` | print only groups of one line |
| `-D`, `--all-repeated[=METHOD]` | print every line of the groups of two or more |
| `--group[=METHOD]` | print every line, with empty lines around the groups |
| `-f N`, `--skip-fields=N` | do not compare the first N fields |
| `-s N`, `--skip-chars=N` | do not compare the first N bytes after the fields |
| `-w N`, `--check-chars=N` | compare at most N bytes |
| `-i`, `--ignore-case` | compare `A` to `Z` as `a` to `z` |
| `-z`, `--zero-terminated` | end lines with NUL instead of LF |
| `--help`, `--version` | print this tool's text and exit |

`-N` is an old form of `-f N`, and `+N` of `-s N`.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Numbers](#numbers)
4. [What is compared](#what-is-compared)
5. [Groups](#groups)
6. [Lines from chunks](#lines-from-chunks)
7. [Copying](#copying)
8. [Files](#files)
9. [Messages](#messages)
10. [Exit codes](#exit-codes)
11. [Divergences from GNU](#divergences-from-gnu)
12. [What is proved elsewhere](#what-is-proved-elsewhere)
13. [Memory and time](#memory-and-time)
14. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`: it
reads INPUT and creates or empties OUTPUT, wherever its user may, and it follows
every symbolic link. `RootExecution Allow` lets root run it. Two names in the
environment matter. If `POSIXLY_CORRECT` is there, even empty, the first operand
ends the options. If `_POSIX2_VERSION` is a number from 200112 to 200808, `+N`
is a file name.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_pure)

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
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_letter,
    only_name,
    options_help,
    read_described_with_own)

import Capability.Process.Report (failure, finish_early, stop)

import Capability.Process.Word (MkWord, Word, by_word)

import Capability.System.Buffer (BufferHandle)

import Capability.System.ErrorText
  (errno_text, io_error_text, is_broken_pipe, resource_io_error)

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
    writeNextBytes)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match settled (read_options (rules_of env) argv) {
            Err ending ↦ finish_early FullAccess b"uniq" ending;
            Ok job ↦ with_buffer (uniq_job cap job)
          }
      }
  }

-- Whether an operand ends the options, and whether `+N` is a number.
data Rules = MkRules Bool Bool

fn rules_of (env : List (Prod Bytes Bytes)) : Rules =
  MkRules
    (first_operand_ends env)
    (match environment_value b"_POSIX2_VERSION" env {
      None ↦ True;
      Some text ↦
        match number_of text {
          None ↦ True;
          Some version ↦
            match leq_int 200112 version {
              False ↦ True;
              True ↦ leq_int 200809 version
            }
        }
    })
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. The arguments are read in order. The first
`--help`, `--version`, refused option or third operand ends the reading, before any
file is opened.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several. `+N` is no option by its rules, so the tool claims it with `plus_number`.
After `--`, or after the operand that ended the options, `+1` is a file name.

A METHOD may be cut short, as the name of an option may, and only `=` gives it: in
`--group both`, `both` is an operand.

```ken
-- The empty lines around groups: none, one before each group, one after each,
-- one between two, or one before each and one at the end.
data Method = Unspaced | Prepended | Appended | Separated | Surrounded

-- -c, -d, -u, the method of -D and that of --group.
data Picks = MkPicks Bool Bool Bool (Option Method) (Option Method)

-- The fields to skip, whether that number is still open for a digit as in
-- `-1 -2`, the bytes to skip, the most to compare, and whether case is ignored.
data Match = MkMatch Int Bool Int (Option Int) Bool

-- Also whether NUL ends lines, and the operands, newest first.
data Settings = MkSettings Picks Match Bool (List Bytes)

const no_settings : Settings =
  MkSettings
    (MkPicks False False False (None Method) (None Method))
    (MkMatch 0 False 0 (None Int) False)
    False
    (Nil Bytes)

data Numbered = FieldsOption | CharsOption | WidthOption

data Flag =
  CountFlag
  | RepeatedFlag
  | UniqueFlag
  | AllFlag Method
  | GroupFlag Method
  | FoldFlag
  | NulFlag

-- The tool's own name for each option.
data Meaning =
  Sets Flag
  | NumberOf Numbered
  | RepeatsBy
  | GroupsBy
  | DigitOf Int
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'c'
      Proved
      b"--count"
      Valueless
      b"print the size of the group before the line"
      (Sets CountFlag))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'd'
        Proved
        b"--repeated"
        Valueless
        b"print only groups of two or more lines"
        (Sets RepeatedFlag))
    (Cons
      (Described Meaning)
      (only_letter
        Meaning
        'D'
        Proved
        Valueless
        b"print every line of groups of two or more"
        (Sets (AllFlag Unspaced)))
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Nil UInt8)
        (Cons Bytes b"--all-repeated" (Nil Bytes))
        (ValueMayFollow b"METHOD")
        (Cons Bytes b"the same; METHOD: none, prepend or separate" (Nil Bytes))
        RepeatsBy)
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Nil UInt8)
        (Cons Bytes b"--group" (Nil Bytes))
        (ValueMayFollow b"METHOD")
        (Cons Bytes b"print every line, with empty lines around groups;"
        (Cons Bytes b"METHOD: separate, prepend, append or both"
        (Nil Bytes)))
        GroupsBy)
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'i'
        Proved
        b"--ignore-case"
        Valueless
        b"compare A to Z as a to z"
        (Sets FoldFlag))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'u'
        Proved
        b"--unique"
        Valueless
        b"print only groups of one line"
        (Sets UniqueFlag))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'f'
        Proved
        b"--skip-fields"
        (ValueMustFollow b"N")
        b"do not compare the first N fields"
        (NumberOf FieldsOption))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        's'
        Proved
        b"--skip-chars"
        (ValueMustFollow b"N")
        b"do not compare the first N bytes after them"
        (NumberOf CharsOption))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'w'
        Proved
        b"--check-chars"
        (ValueMustFollow b"N")
        b"compare at most N bytes"
        (NumberOf WidthOption))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'z'
        Proved
        b"--zero-terminated"
        Valueless
        b"end lines with NUL instead of LF"
        (Sets NulFlag))
    (Cons (Described Meaning) (digit (letter '0' Proved) 0)
    (Cons (Described Meaning) (digit (letter '1' Proved) 1)
    (Cons (Described Meaning) (digit (letter '2' Proved) 2)
    (Cons (Described Meaning) (digit (letter '3' Proved) 3)
    (Cons (Described Meaning) (digit (letter '4' Proved) 4)
    (Cons (Described Meaning) (digit (letter '5' Proved) 5)
    (Cons (Described Meaning) (digit (letter '6' Proved) 6)
    (Cons (Described Meaning) (digit (letter '7' Proved) 7)
    (Cons (Described Meaning) (digit (letter '8' Proved) 8)
    (Cons (Described Meaning) (digit (letter '9' Proved) 9)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning))))))))))))))))))))))))

-- A digit of the old form of -f. It has no line in the help.
fn digit (octet : UInt8) (value : Int) : Described Meaning =
  MkDescribed
    Meaning
    (Cons UInt8 octet (Nil UInt8))
    (Nil Bytes)
    Valueless
    (Nil Bytes)
    (DigitOf value)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: uniq [OPTION]... [INPUT [OUTPUT]]\n"
    (Cons Bytes b"Print the first line of each group of adjacent equal lines.\n"
    (Cons Bytes b"INPUT is standard input and OUTPUT standard output, unless named.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

fn read_options (rules : Rules) (argv : List Bytes) : Result Ending Settings =
  match rules {
    MkRules posix plus ↦
      read_described_with_own
        Meaning
        Settings
        b"uniq"
        options
        posix
        (plus_number plus)
        after_argument
        no_settings
        argv
  }

-- `+N`, if it is a number here.
fn plus_number
      (plus : Bool) (seen : Settings) (argument : Bytes)
    : Option (Result Ending Settings) =
  match plus {
    False ↦ None (Result Ending Settings);
    True ↦
      match bytes_to_list argument {
        Nil ↦ None (Result Ending Settings);
        Cons first rest ↦
          match first {
            43 ↦
              match digits_value rest {
                None ↦ None (Result Ending Settings);
                Some count ↦
                  Some
                    (Result Ending Settings)
                    (Ok Ending Settings (set_number CharsOption count seen))
              };
            _ ↦ None (Result Ending Settings)
          }
      }
  }

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand operand ↦ with_operand seen operand;
    ChosenOption meaning value ↦
      match meaning {
        Sets flag ↦ Ok Ending Settings (with_flag flag seen);
        NumberOf option ↦ with_number option seen (or_empty value);
        RepeatsBy ↦ with_method b"--all-repeated" repeat_methods (AllFlag Unspaced) seen value;
        GroupsBy ↦ with_method b"--group" group_methods (GroupFlag Separated) seen value;
        DigitOf number ↦ Ok Ending Settings (with_digit number seen);
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"uniq (Ken examples)\n")
      }
  }

-- -f, -s and -w come with a value, by their rule.
fn or_empty (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some given ↦ given
  }

const repeat_methods : List (Word Flag) =
  Cons (Word Flag) (method b"none" (AllFlag Unspaced))
  (Cons (Word Flag) (method b"prepend" (AllFlag Prepended))
  (Cons (Word Flag) (method b"separate" (AllFlag Separated))
  (Nil (Word Flag))))

const group_methods : List (Word Flag) =
  Cons (Word Flag) (method b"prepend" (GroupFlag Prepended))
  (Cons (Word Flag) (method b"append" (GroupFlag Appended))
  (Cons (Word Flag) (method b"separate" (GroupFlag Separated))
  (Cons (Word Flag) (method b"both" (GroupFlag Surrounded))
  (Nil (Word Flag)))))

fn method (name : Bytes) (flag : Flag) : Word Flag = MkWord Flag name (None Bytes) flag

fn with_method
      (option : Bytes)
      (methods : List (Word Flag))
      (usual : Flag)
      (seen : Settings)
      (value : Option Bytes)
    : Result Ending Settings =
  match value {
    None ↦ Ok Ending Settings (with_flag usual seen);
    Some given ↦
      match by_word Flag b"uniq" methods option given {
        Err problem ↦ Err Ending Settings (Refusal problem);
        Ok flag ↦ Ok Ending Settings (with_flag flag seen)
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Result Ending Settings =
  match seen {
    MkSettings picks compared nul operands ↦
      match is_pair operands {
        True ↦
          Err
            Ending
            Settings
            (misuse b"uniq" (bytes_concat b"extra operand " (quote_operand_bytes operand)));
        False ↦ Ok Ending Settings (MkSettings picks compared nul (Cons Bytes operand operands))
      }
  }

fn is_pair (operands : List Bytes) : Bool =
  match operands {
    Nil ↦ False;
    Cons _ rest ↦
      match rest {
        Nil ↦ False;
        Cons _ _ ↦ True
      }
  }

fn with_flag (flag : Flag) (seen : Settings) : Settings =
  match seen {
    MkSettings picks compared nul operands ↦
      match picks {
        MkPicks count repeated unique all group ↦
          match flag {
            CountFlag ↦
              MkSettings (MkPicks True repeated unique all group) compared nul operands;
            RepeatedFlag ↦
              MkSettings (MkPicks count True unique all group) compared nul operands;
            UniqueFlag ↦
              MkSettings (MkPicks count repeated True all group) compared nul operands;
            AllFlag method ↦
              MkSettings
                (MkPicks count repeated unique (Some Method method) group)
                compared
                nul
                operands;
            GroupFlag method ↦
              MkSettings
                (MkPicks count repeated unique all (Some Method method))
                compared
                nul
                operands;
            FoldFlag ↦
              match compared {
                MkMatch fields open chars width _ ↦
                  MkSettings picks (MkMatch fields open chars width True) nul operands
              };
            NulFlag ↦ MkSettings picks compared True operands
          }
      }
  }
```

When all the arguments are read, the choice of lines is settled. `-c` cannot be
used with `-D`, and `--group` with none of the four. `-d` and `-u` together
leave no group to print, but `-u` with `-D` leaves out the last line of each
group.

```ken
-- Every group's first line. That line of chosen groups: whether those of one
-- line, whether larger ones, and whether with the count. The lines of the
-- larger groups, with or without the last. Every line.
data Report = Firsts | OfSize Bool Bool Bool | Repeats Method Bool | Groups Method

-- What to print, what to compare, and whether NUL ends lines.
data Plan = MkPlan Report Match Bool

-- The plan, INPUT and OUTPUT.
data Job = MkJob Plan Bytes Bytes

fn settled (chosen : Result Ending Settings) : Result Ending Job =
  match chosen {
    Err ending ↦ Err Ending Job ending;
    Ok settings ↦
      match settings {
        MkSettings picks compared nul operands ↦
          match report_of picks {
            Err ending ↦ Err Ending Job ending;
            Ok report ↦
              let plan : Plan =
                MkPlan report compared nul
              in
                match operands {
                  Nil ↦ Ok Ending Job (MkJob plan b"-" b"-");
                  Cons last earlier ↦
                    match earlier {
                      Nil ↦ Ok Ending Job (MkJob plan last b"-");
                      Cons first _ ↦ Ok Ending Job (MkJob plan first last)
                    }
                }
          }
      }
  }

fn report_of (picks : Picks) : Result Ending Report =
  match picks {
    MkPicks count repeated unique all group ↦
      match group {
        Some method ↦
          match either (either count repeated) (either unique (is_some all)) {
            True ↦
              Err
                Ending
                Report
                (misuse b"uniq" b"--group is mutually exclusive with -c/-d/-D/-u");
            False ↦ Ok Ending Report (Groups method)
          };
        None ↦
          match all {
            Some method ↦
              match count {
                True ↦
                  Err
                    Ending
                    Report
                    (misuse
                      b"uniq"
                      b"printing all duplicated lines and repeat counts is meaningless");
                False ↦ Ok Ending Report (Repeats method (negated unique))
              };
            None ↦
              match either (either count repeated) unique {
                False ↦ Ok Ending Report Firsts;
                True ↦ Ok Ending Report (OfSize (negated repeated) (negated unique) count)
              }
          }
      }
  }

fn is_some (method : Option Method) : Bool =
  match method {
    None ↦ False;
    Some _ ↦ True
  }

fn either (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ True;
    False ↦ b
  }

fn negated (a : Bool) : Bool =
  match a {
    True ↦ False;
    False ↦ True
  }
```

## Numbers

A number may have white space before it and a `+`. It may have a `-` only if it
is zero. There is no largest number.

Digits among the letters are the old form of `-f`. They add up to one number
across letters and arguments, so `-1 -c -2` skips 12 fields. After an `-f` the
next digit starts a new number.

```ken
fn number_of (text : Bytes) : Option Int = signed_number (bytes_to_list text)

fn signed_number (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ None Int;
    Cons octet rest ↦
      match octet {
        9 ↦ signed_number rest;
        10 ↦ signed_number rest;
        11 ↦ signed_number rest;
        12 ↦ signed_number rest;
        13 ↦ signed_number rest;
        32 ↦ signed_number rest;
        43 ↦ digits_value rest;
        45 ↦
          match digits_value rest {
            None ↦ None Int;
            Some value ↦
              match eq_int value 0 {
                True ↦ Some Int 0;
                False ↦ None Int
              }
          };
        _ ↦ digits_value octets
      }
  }

fn digits_value (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ None Int;
    Cons _ _ ↦ more_digits 0 octets
  }

fn more_digits (value : Int) (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ Some Int value;
    Cons octet rest ↦
      match digit_of octet {
        None ↦ None Int;
        Some digit ↦ more_digits (add_int (mul_int value 10) digit) rest
      }
  }

fn digit_of (octet : UInt8) : Option Int =
  let digit : Int =
    sub_int (uint8_to_int octet) 48
  in
    match leq_int 0 digit {
      False ↦ None Int;
      True ↦
        match leq_int digit 9 {
          False ↦ None Int;
          True ↦ Some Int digit
        }
    }

fn with_digit (digit : Int) (seen : Settings) : Settings =
  match seen {
    MkSettings picks compared nul operands ↦
      match compared {
        MkMatch fields open chars width fold ↦
          MkSettings
            picks
            (MkMatch
              (match open {
                True ↦ add_int (mul_int fields 10) digit;
                False ↦ digit
              })
              True
              chars
              width
              fold)
            nul
            operands
      }
  }

fn with_number (option : Numbered) (seen : Settings) (text : Bytes) : Result Ending Settings =
  match number_of text {
    Some count ↦ Ok Ending Settings (set_number option count seen);
    None ↦
      Err
        Ending
        Settings
        (Refusal
          (bytes_concat
            text
            (match option {
              FieldsOption ↦ b": invalid number of fields to skip";
              CharsOption ↦ b": invalid number of bytes to skip";
              WidthOption ↦ b": invalid number of bytes to compare"
            })))
  }

fn set_number (option : Numbered) (count : Int) (seen : Settings) : Settings =
  match seen {
    MkSettings picks compared nul operands ↦
      match compared {
        MkMatch fields open chars width fold ↦
          MkSettings
            picks
            (match option {
              FieldsOption ↦ MkMatch count False chars width fold;
              CharsOption ↦ MkMatch fields open count width fold;
              WidthOption ↦ MkMatch fields open chars (Some Int count) fold
            })
            nul
            operands
      }
  }
```

## What is compared

Two lines are equal if their keys are the same bytes. A key is what is left of a
line after the fields and then the bytes to skip, cut to the bytes to compare. A
field is a run of blanks and then a run of other bytes, so the blanks before the
next field stay in the key. HT, LF and SP are blanks; an LF can be in a line
only with `-z`.

```ken
fn key_of (compared : Match) (line : Bytes) : Bytes =
  match compared {
    MkMatch fields _ chars width fold ↦
      let
        length : Int = bytes_length line;
        start : Int =
          smaller
            length
            (add_int
              chars
              (match eq_int fields 0 {
                True ↦ 0;
                False ↦ after_fields fields 0 False (bytes_to_list line)
              }));
        rest : Int = sub_int length start;
        key : Bytes =
          part
            line
            start
            (match width {
              None ↦ rest;
              Some most ↦ smaller most rest
            })
      in
        match fold {
          False ↦ key;
          True ↦ list_to_bytes (lower_case (bytes_to_list key))
        }
  }

-- The place after `left` more fields. `at` is the place of the first octet
-- here, and `inside` says whether the current field has got past its blanks.
fn after_fields (left : Int) (at : Int) (inside : Bool) (octets : List UInt8) : Int =
  match octets {
    Nil ↦ at;
    Cons octet rest ↦
      match is_blank octet {
        False ↦ after_fields left (add_int at 1) True rest;
        True ↦
          match inside {
            False ↦ after_fields left (add_int at 1) False rest;
            True ↦
              match eq_int left 1 {
                True ↦ at;
                False ↦ after_fields (sub_int left 1) (add_int at 1) False rest
              }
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

fn lower_case (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦ Cons UInt8 (lower octet) (lower_case rest)
  }

-- Only `A` to `Z` change.
fn lower (octet : UInt8) : UInt8 =
  let code : Int =
    uint8_to_int octet
  in
    match both (leq_int 65 code) (leq_int code 90) {
      False ↦ octet;
      True ↦ int_to_uint8_raw (add_int code 32)
    }

fn smaller (a : Int) (b : Int) : Int =
  match leq_int a b {
    True ↦ a;
    False ↦ b
  }

-- The octets from `start`, which must be in the text with `length` more.
fn part (text : Bytes) (start : Int) (length : Int) : Bytes =
  match bytes_slice text start length {
    None ↦ text;
    Some found ↦ found
  }
```

## Groups

A line joins the group before it if its key is that group's key. Only one line
of the group is held: the first one, or for `-D` the latest, because `-u` may
leave out the last. What a line causes to be printed depends on the report:

- `Firsts` prints a group's first line at once.
- `OfSize` prints it when the next group starts or the input ends.
- `Repeats` prints the line before the current one, if both are in one group,
  and a group's last line when the group ends.
- `Groups` prints every line at once.

```ken
-- The line held, the group's key, and the number of its lines so far.
data Group = NoGroup | MkGroup Bytes Bytes Int

-- Whether a group was printed whose lines the methods space, and the group.
data Seen = MkSeen Bool Group

-- What is seen now, and what to print, newest first.
data Printed = MkPrinted Seen (List Bytes)

fn after_line (plan : Plan) (seen : Seen) (line : Bytes) (out : List Bytes) : Printed =
  match plan {
    MkPlan report compared nul ↦
      match seen {
        MkSeen spaced group ↦
          let key : Bytes =
            key_of compared line
          in
            match group {
              NoGroup ↦ first_line report nul spaced line key out;
              MkGroup held current count ↦
                match bytes_deceq_eq key current {
                  True ↦ next_line report nul spaced group line out;
                  False ↦
                    first_line report nul spaced line key (group_ended report nul group out)
                }
            }
      }
  }

fn first_line
      (report : Report)
      (nul : Bool)
      (spaced : Bool)
      (line : Bytes)
      (key : Bytes)
      (out : List Bytes)
    : Printed =
  match report {
    Firsts ↦
      MkPrinted (MkSeen spaced (MkGroup line key 1)) (Cons Bytes (with_end nul line) out);
    OfSize _ _ _ ↦ MkPrinted (MkSeen spaced (MkGroup line key 1)) out;
    Repeats _ _ ↦ MkPrinted (MkSeen spaced (MkGroup line key 1)) out;
    Groups method ↦
      MkPrinted
        (MkSeen True (MkGroup line key 1))
        (Cons Bytes (with_end nul line) (gap method nul spaced out))
  }

fn next_line
      (report : Report)
      (nul : Bool)
      (spaced : Bool)
      (group : Group)
      (line : Bytes)
      (out : List Bytes)
    : Printed =
  match group {
    NoGroup ↦ MkPrinted (MkSeen spaced group) out;
    MkGroup held key count ↦
      let more : Int =
        add_int count 1
      in
        match report {
          Firsts ↦ MkPrinted (MkSeen spaced group) out;
          OfSize _ _ _ ↦ MkPrinted (MkSeen spaced (MkGroup held key more)) out;
          Repeats method _ ↦
            MkPrinted
              (MkSeen True (MkGroup line key more))
              (Cons
                Bytes
                (with_end nul held)
                (match count {
                  1 ↦ gap method nul spaced out;
                  _ ↦ out
                }));
          Groups _ ↦ MkPrinted (MkSeen spaced group) (Cons Bytes (with_end nul line) out)
        }
  }

fn group_ended (report : Report) (nul : Bool) (group : Group) (out : List Bytes) : List Bytes =
  match group {
    NoGroup ↦ out;
    MkGroup held _ count ↦
      match report {
        Firsts ↦ out;
        Groups _ ↦ out;
        Repeats _ whole ↦
          match whole {
            False ↦ out;
            True ↦
              match count {
                1 ↦ out;
                _ ↦ Cons Bytes (with_end nul held) out
              }
          };
        OfSize single larger counted ↦
          match by_size single larger count {
            False ↦ out;
            True ↦
              Cons
                Bytes
                (with_end
                  nul
                  (match counted {
                    False ↦ held;
                    True ↦ around (right_aligned (decimal count)) b" " held
                  }))
                out
          }
      }
  }

fn by_size (single : Bool) (larger : Bool) (count : Int) : Bool =
  match count {
    1 ↦ single;
    _ ↦ larger
  }

-- The empty line before a group, if the method has one there.
fn gap (method : Method) (nul : Bool) (spaced : Bool) (out : List Bytes) : List Bytes =
  let wanted : Bool =
    (match method {
      Unspaced ↦ False;
      Prepended ↦ True;
      Surrounded ↦ True;
      Appended ↦ spaced;
      Separated ↦ spaced
    })
  in
    match wanted {
      False ↦ out;
      True ↦ Cons Bytes (with_end nul b"") out
    }

fn with_end (nul : Bool) (line : Bytes) : Bytes =
  bytes_concat
    line
    (match nul {
      True ↦ b"\0";
      False ↦ b"\n"
    })

-- At least seven columns wide.
fn right_aligned (digits : Bytes) : Bytes =
  match bytes_slice b"       " 0 (sub_int 7 (bytes_length digits)) {
    None ↦ digits;
    Some spaces ↦ bytes_concat spaces digits
  }

fn decimal (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))
```

## Lines from chunks

The input arrives in chunks, and a line may cross from one into the next. So the
state between two chunks holds the text after the last line end. A last line
without an end counts as a line, and gets one when it is printed.

```ken
-- The groups so far, and the text of the line that has not ended.
data Carry = MkCarry Seen Bytes

const nothing_seen : Carry = MkCarry (MkSeen False NoGroup) b""

-- What to carry on, and what to print.
data Taken = MkTaken Carry Bytes

fn take_chunk (plan : Plan) (carry : Carry) (chunk : Bytes) : Taken =
  match carry {
    MkCarry seen text ↦ take_lines plan seen text chunk 0 0 (bytes_to_list chunk) (Nil Bytes)
  }

-- `text` and the chunk from `start` are the current line; `at` is the place of
-- the first octet of `octets` in the chunk.
fn take_lines
      (plan : Plan)
      (seen : Seen)
      (text : Bytes)
      (chunk : Bytes)
      (start : Int)
      (at : Int)
      (octets : List UInt8)
      (out : List Bytes)
    : Taken =
  match octets {
    Nil ↦
      MkTaken
        (MkCarry seen (bytes_concat text (part chunk start (sub_int at start))))
        (in_order out b"");
    Cons octet rest ↦
      match ends_line plan octet {
        False ↦ take_lines plan seen text chunk start (add_int at 1) rest out;
        True ↦
          match after_line plan seen
            (bytes_concat text (part chunk start (sub_int at start)))
            out {
            MkPrinted next more ↦
              take_lines plan next b"" chunk (add_int at 1) (add_int at 1) rest more
          }
      }
  }

fn ends_line (plan : Plan) (octet : UInt8) : Bool =
  match octet {
    10 ↦
      match plan {
        MkPlan _ _ nul ↦ negated nul
      };
    0 ↦
      match plan {
        MkPlan _ _ nul ↦ nul
      };
    _ ↦ False
  }

fn in_order (newest_first : List Bytes) (later : Bytes) : Bytes =
  match newest_first {
    Nil ↦ later;
    Cons text rest ↦ in_order rest (bytes_concat text later)
  }
```

At the end of the input the last group ends. If a read fails instead, the line
that has not ended is dropped and the last group is not completed. The empty
line after the last group of `append` and `both` is printed in either case.

```ken
fn at_end (plan : Plan) (carry : Carry) : Bytes =
  match carry {
    MkCarry seen text ↦
      match eq_int (bytes_length text) 0 {
        True ↦ last_output plan (MkPrinted seen (Nil Bytes));
        False ↦ last_output plan (after_line plan seen text (Nil Bytes))
      }
  }

fn last_output (plan : Plan) (turn : Printed) : Bytes =
  match turn {
    MkPrinted (MkSeen spaced group) out ↦
      match plan {
        MkPlan report _ nul ↦
          in_order (group_ended report nul group out) (last_gap report nul spaced)
      }
  }

fn at_failure (plan : Plan) (carry : Carry) : Bytes =
  match carry {
    MkCarry (MkSeen spaced _) _ ↦
      match plan {
        MkPlan report _ nul ↦ last_gap report nul spaced
      }
  }

fn closes (method : Method) : Bool =
  match method {
    Unspaced ↦ False;
    Prepended ↦ False;
    Separated ↦ False;
    Appended ↦ True;
    Surrounded ↦ True
  }

fn both (a : Bool) (b : Bool) : Bool =
  match a {
    True ↦ b;
    False ↦ False
  }

fn last_gap (report : Report) (nul : Bool) (spaced : Bool) : Bytes =
  match report {
    Firsts ↦ b"";
    OfSize _ _ _ ↦ b"";
    Repeats _ _ ↦ b"";
    Groups method ↦
      match both (closes method) spaced {
        False ↦ b"";
        True ↦ with_end nul b""
      }
  }
```

## Copying

`copy_chunk` reads a chunk, writes what it causes to be printed, and goes on. It is
given the reading and the writing as functions, so files and standard streams
share one loop, `repeat_turns` from `Capability.System.IO`.

```ken
-- Reads the next chunk.
const Source : Type = HostIO FullAccess InputChunk

-- None if all was written, or else how the run ends.
const Writer : Type = Bytes → HostIO FullAccess (Option Outcome)

-- `Unread`: nobody reads the pipe that the output goes to.
data Outcome = Copied | Unreadable Bytes | Unwritable Bytes | Unread

proc copy_all
      (plan : Plan) (source : Source) (writer : Writer)
    : HostIO FullAccess Outcome
    visits [FS, Console] =
  host_bind
    FullAccess
    (Turn Carry Outcome)
    Outcome
    (repeat_turns
      FullAccess
      Carry
      Outcome
      (copy_chunk plan source writer)
      loop_doublings
      nothing_seen)
    (λturn.
      host_pure
        FullAccess
        Outcome
        (match turn {
          Done outcome ↦ outcome;
          Again _ ↦ Unreadable file_too_large
        }))

proc copy_chunk
      (plan : Plan) (source : Source) (writer : Writer) (carry : Carry)
    : HostIO FullAccess (Turn Carry Outcome)
    visits [FS, Console] =
  host_bind
    FullAccess
    InputChunk
    (Turn Carry Outcome)
    source
    (λchunk.
      match chunk {
        InputEnd ↦ send writer (at_end plan carry) (Done Carry Outcome Copied);
        InputFailed e ↦
          send
            writer
            (at_failure plan carry)
            (Done Carry Outcome (Unreadable (resource_reason e)));
        InputOctets octets ↦
          match take_chunk plan carry octets {
            MkTaken carried out ↦ send writer out (Again Carry Outcome carried)
          }
      })

-- Goes on with `turn` once `text` is written.
proc send
      (writer : Writer) (text : Bytes) (turn : Turn Carry Outcome)
    : HostIO FullAccess (Turn Carry Outcome)
    visits [FS, Console] =
  match eq_int (bytes_length text) 0 {
    True ↦ host_pure FullAccess (Turn Carry Outcome) turn;
    False ↦
      host_bind
        FullAccess
        (Option Outcome)
        (Turn Carry Outcome)
        (writer text)
        (λfailed.
          host_pure
            FullAccess
            (Turn Carry Outcome)
            (match failed {
              None ↦ turn;
              Some outcome ↦ Done Carry Outcome outcome
            }))
  }

const file_too_large : Bytes = errno_text 27

-- The size of the buffer, and so the most octets that a read gives.
const chunk_capacity : Int = 4096
```

## Files

INPUT is opened first, then OUTPUT, and then the first chunk is read. So no
OUTPUT is made if INPUT cannot be opened, and one is made if INPUT is a
directory, which opens but cannot be read. If both name one file, it is empty
when it is read. The host takes an empty name for the working directory, so the
tool answers for one itself.

One buffer serves the reads and the writes, because a chunk leaves it as `Bytes`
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
        Err e ↦ stop FullAccess b"uniq" (resource_reason e);
        Ok bracket ↦
          host_pure
            FullAccess
            ExitCode
            (match resource_bracket_end ExitCode bracket {
              ResourceReleased code ↦ code;
              ResourceUnreleased code _ ↦ code;
              ResourceNoValue _ ↦ ExitCode.Failure 1
            })
      })

proc uniq_job
      (cap : Cap FullAccess) (job : Job) (buffer : BufferHandle)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match job {
    MkJob plan input output ↦
      match input {
        b"-" ↦ to_output cap plan input output buffer (readStdinChunk FullAccess);
        b"" ↦ stop FullAccess b"uniq" (about input (io_error_text IOError.NotFound));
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
              input
              ResourceOpenMode.ResourceRead
              (λfile.
                resource_as_error
                  FullAccess
                  ExitCode
                  (to_output
                    cap
                    plan
                    input
                    output
                    buffer
                    (readNextChunk FullAccess file buffer))))
            (λdone.
              match done {
                Err (MkFileError _ _ cause) ↦
                  stop FullAccess b"uniq" (about input (io_error_text cause));
                Ok bracket ↦
                  match resource_bracket_end ExitCode bracket {
                    ResourceReleased code ↦ host_pure FullAccess ExitCode code;
                    ResourceUnreleased _ e ↦
                      stop FullAccess b"uniq" (read_error input (resource_reason e));
                    ResourceNoValue e ↦
                      stop FullAccess b"uniq" (read_error input (resource_reason e))
                  }
              })
      }
  }

proc to_output
      (cap : Cap FullAccess)
      (plan : Plan)
      (input : Bytes)
      (output : Bytes)
      (buffer : BufferHandle)
      (source : Source)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match output {
    b"-" ↦
      host_bind
        FullAccess
        Outcome
        ExitCode
        (copy_all plan source put)
        (λoutcome. end_with input outcome);
    b"" ↦ stop FullAccess b"uniq" (about output (io_error_text IOError.NotFound));
    _ ↦
      host_bind
        FullAccess
        (Result FileError (ResourceBracketResult Outcome Outcome))
        ExitCode
        (withResource
          FullAccess
          Outcome
          Outcome
          cap
          output
          (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
          (λfile.
            resource_as_error
              FullAccess
              Outcome
              (copy_all plan source (write_file file buffer))))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦
              stop FullAccess b"uniq" (about output (io_error_text cause));
            Ok bracket ↦ end_with input (closed_output (resource_bracket_end Outcome bracket))
          })
  }

-- A failed close is a failed write, unless something failed before it.
fn closed_output (ended : ResourceEnd Outcome) : Outcome =
  match ended {
    ResourceReleased outcome ↦ outcome;
    ResourceNoValue e ↦ Unwritable (resource_reason e);
    ResourceUnreleased outcome e ↦
      match outcome {
        Copied ↦ Unwritable (resource_reason e);
        Unreadable why ↦ Unreadable why;
        Unwritable why ↦ Unwritable why;
        Unread ↦ Unread
      }
  }

proc end_with
      (input : Bytes) (outcome : Outcome)
    : HostIO FullAccess ExitCode
    visits [Console] =
  match outcome {
    Copied ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Unreadable why ↦ stop FullAccess b"uniq" (read_error input why);
    Unwritable why ↦ stop FullAccess b"uniq" (bytes_concat b"write error: " why);
    Unread ↦ host_pure FullAccess ExitCode failure
  }
```

`writeNextBytes` takes at most what the buffer holds. A long line makes a longer
text, so `write_file` cuts it into pieces and repeats `write_piece`.

```ken
proc write_file
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (text : Bytes)
    : HostIO FullAccess (Option Outcome)
    visits [FS] =
  host_bind
    FullAccess
    (Turn Bytes (Option Outcome))
    (Option Outcome)
    (repeat_turns
      FullAccess
      Bytes
      (Option Outcome)
      (write_piece file buffer)
      loop_doublings
      text)
    (λturn.
      host_pure
        FullAccess
        (Option Outcome)
        (match turn {
          Done failed ↦ failed;
          Again _ ↦ Some Outcome (Unwritable file_too_large)
        }))

proc write_piece
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (text : Bytes)
    : HostIO FullAccess (Turn Bytes (Option Outcome))
    visits [FS] =
  let
    left : Int = sub_int (bytes_length text) chunk_capacity;
    last : Bool = leq_int left 0
  in
    host_bind
      FullAccess
      (Result ResourceError Unit)
      (Turn Bytes (Option Outcome))
      (writeNextBytes
        FullAccess
        file
        buffer
        (match last {
          True ↦ text;
          False ↦ part text 0 chunk_capacity
        }))
      (λwritten.
        host_pure
          FullAccess
          (Turn Bytes (Option Outcome))
          (match written {
            Err e ↦ Done Bytes (Option Outcome) (Some Outcome (Unwritable (resource_reason e)));
            Ok _ ↦
              match last {
                True ↦ Done Bytes (Option Outcome) (None Outcome);
                False ↦ Again Bytes (Option Outcome) (part text chunk_capacity left)
              }
          }))

proc put (text : Bytes) : HostIO FullAccess (Option Outcome) visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    (Option Outcome)
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure
        FullAccess
        (Option Outcome)
        (match written {
          Ok _ ↦ None Outcome;
          Err cause ↦
            match is_broken_pipe cause {
              True ↦ Some Outcome Unread;
              False ↦ Some Outcome (Unwritable (io_error_text cause))
            }
        }))
```

## Messages

A name is printed bare in a message unless it needs quotes, but always in quotes
after `error reading`. The reason is the C library's text for the host's error.

```ken
fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

fn read_error (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"error reading " (shell_escape_always_bytes name) b": ") why

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }
```

## Exit codes

- **0:** The input was read to its end and everything was written, or `--help`
  or `--version` was printed.
- **1:** An option or operand was refused, a file could not be opened or read,
  or a write failed. Stderr says which, unless nobody reads the pipe that the
  output goes to.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **A new OUTPUT whose name ends in `/`** gives `No such file or directory`.
  GNU gives `Is a directory`.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything about it.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.

One limit has no row. An input that takes more than 2^54 reads prints
`File too large`, with exit 1. No real run gets there. Under `ken run` a read of a
single octet took 0.05 seconds of processor time, so the limit is over 20 million
years away. A text is written to a file in at most 2^54 pieces of 4096 octets, and
no memory holds one that is longer.

## What is proved elsewhere

`Algorithm.Sorting.Dedup` defines `dedup` on a whole list and proves four laws
of it: the output is a subsequence of the input, it has no two equal neighbors,
every input line has an equal one in it, and after sorting it has no equal lines
at all. This tool does not import it, because `dedup` needs all the lines at
once.

The definition still says what the tool must print. Without options the output
is `dedup` of the lines, with equality of keys as the comparator: `after_line`
compares each line with the key of the group's first line, as `dedup_after`
compares it with the last line kept. That comparator is an equivalence, which
the third and fourth laws ask for. Nothing here proves that the tool does this.
The rows test it. A proof would need two laws:

- **Streaming.** A step on a chunk that returns the lines to print and the group
  to go on with. Stepping through the chunks in turn and then ending gives
  `dedup` of all the lines, wherever the chunks are cut.
- **Grouping.** `dedup` drops the lines that repeat, so it says nothing of `-c`,
  `-d`, `-u`, `-D` or `--group`. For those the law must be about a function that
  splits a list into its groups, of which `dedup` keeps the first lines.

## Memory and time

The tool holds one line of the group, the group's key, the text of the line
being read, one chunk, and what the chunk causes to be printed. One run each
with `-c` and a debug build of `ken`, on a busy machine, on lines of 18 bytes:

| Input | One long group | All lines different |
|---|---|---|
| 64 KiB | 80 MiB, 49 s | 81 MiB, 48 s |
| 256 KiB | 80 MiB, 156 s | 81 MiB, 153 s |

The memory is the peak resident size and does not grow with the file. An empty
file takes 77 MiB. A file that is one line of 256 KiB takes 80 MiB, though the
tool has to hold that line. The time is processor time. About 13 s of each run
is checking the program, and after that an octet costs about 0.5 ms. The tool
that this file replaces took 954 MiB and 78 s for 64 KiB.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 63 s of processor time.
  The program answered as GNU does for 2,000 made-up command lines: output,
  messages, exit status and the files. They cover each option, files, standard
  input, and what is refused. The rows of this tool's test run it in the
  interpreter only.
- **Copied code.** `with_buffer` follows `examples/split`. No catalog package holds a
  write of more octets than a buffer holds.
