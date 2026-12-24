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
4. [Long options](#long-options)
5. [What is compared](#what-is-compared)
6. [Groups](#groups)
7. [Lines from chunks](#lines-from-chunks)
8. [Copying](#copying)
9. [Files](#files)
10. [Messages](#messages)
11. [Exit codes](#exit-codes)
12. [Divergences from GNU](#divergences-from-gnu)
13. [What is proved elsewhere](#what-is-proved-elsewhere)
14. [Memory and time](#memory-and-time)
15. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS AFull`: it reads INPUT and creates
or empties OUTPUT, both under the working directory. Two names in the
environment matter. If `POSIXLY_CORRECT` is there, even empty, the first operand
ends the options. If `_POSIX2_VERSION` is a number from 200112 to 200808, `+N`
is a file name.

```ken
program capabilities FS AFull

import Capability.Console.Text (read, write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, freeze)

import Capability.System.ErrorText (io_error_text, resource_io_error)

import Capability.System.IO (readAt, writeBytesAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Collections.Derived (filter)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_body, shell_escape_bytes, shell_escape_double)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match settled (read_options (rules_of env) no_settings argv) {
            Err ending ↦ finish_early ending;
            Ok job ↦ with_buffer (uniq_job cap job)
          }
      }
  }

-- Whether an operand ends the options, and whether `+N` is a number.
data Rules = MkRules Bool Bool

fn rules_of (env : List (Prod Bytes Bytes)) : Rules =
  MkRules
    (match variable b"POSIXLY_CORRECT" env {
      None ↦ False;
      Some _ ↦ True
    })
    (match variable b"_POSIX2_VERSION" env {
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

fn variable (name : Bytes) (env : List (Prod Bytes Bytes)) : Option Bytes =
  match env {
    Nil ↦ None Bytes;
    Cons entry rest ↦
      match entry {
        MkProd key value ↦
          match bytes_deceq_eq key name {
            True ↦ Some Bytes value;
            False ↦ variable name rest
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, as in `-ci`,
and the value of `-f`, `-s` or `-w` may follow its letter, as in `-cf1`. The
arguments are read in order. The first `--help`, `--version`, refused option or
third operand ends the reading, before any file is opened.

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

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

data Numbered = FieldsOption | CharsOption | WidthOption

-- What one argument leaves: settings to go on with, an option that still needs
-- its value with the message for a missing one, or the end of the run.
data Step = Continue Settings | WantsValue Numbered Settings Bytes | Stop Ending

fn read_options (rules : Rules) (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind rules first {
        Operand ends ↦
          match ends {
            True ↦ with_operands seen argv;
            False ↦
              match with_operand seen first {
                Err ending ↦ Err Ending Settings ending;
                Ok settings ↦ read_options rules settings rest
              }
          };
        EndOfOptions ↦ with_operands seen rest;
        Options step ↦
          match step seen {
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options rules settings rest;
            WantsValue option settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings (Refusal missing);
                Cons value more ↦
                  match with_number option settings value {
                    Err ending ↦ Err Ending Settings ending;
                    Ok changed ↦ read_options rules changed more
                  }
              }
          }
      }
  }

-- An operand, with whether it ends the options, or what options do.
data Argument = Operand Bool | EndOfOptions | Options (Settings → Step)

fn argument_kind (rules : Rules) (argument : Bytes) : Argument =
  match rules {
    MkRules posix plus ↦
      match bytes_to_list argument {
        Nil ↦ Operand posix;
        Cons first rest ↦
          match first {
            43 ↦
              match plus {
                False ↦ Operand posix;
                True ↦
                  match digits_value rest {
                    None ↦ Operand posix;
                    Some count ↦ Options (λseen. Continue (set_number CharsOption count seen))
                  }
              };
            45 ↦
              match rest {
                Nil ↦ Operand posix;
                Cons second name ↦
                  match second {
                    45 ↦
                      match name {
                        Nil ↦ EndOfOptions;
                        Cons _ _ ↦ Options (λseen. read_long seen argument (split_value name))
                      };
                    _ ↦ Options (λseen. read_letters seen rest)
                  }
              };
            _ ↦ Operand posix
          }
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
            (misuse (bytes_concat b"extra operand " (quote_operand_bytes operand)));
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

fn with_operands (seen : Settings) (more : List Bytes) : Result Ending Settings =
  match more {
    Nil ↦ Ok Ending Settings seen;
    Cons operand rest ↦
      match with_operand seen operand {
        Err ending ↦ Err Ending Settings ending;
        Ok settings ↦ with_operands settings rest
      }
  }

data Flag =
  CountFlag
  | RepeatedFlag
  | UniqueFlag
  | AllFlag Method
  | GroupFlag Method
  | FoldFlag
  | NulFlag

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match digit_of letter {
        Some digit ↦ read_letters (with_digit digit seen) more;
        None ↦
          match letter {
            68 ↦ read_letters (with_flag (AllFlag Unspaced) seen) more;
            99 ↦ read_letters (with_flag CountFlag seen) more;
            100 ↦ read_letters (with_flag RepeatedFlag seen) more;
            102 ↦ letter_value FieldsOption letter seen more;
            105 ↦ read_letters (with_flag FoldFlag seen) more;
            115 ↦ letter_value CharsOption letter seen more;
            117 ↦ read_letters (with_flag UniqueFlag seen) more;
            119 ↦ letter_value WidthOption letter seen more;
            122 ↦ read_letters (with_flag NulFlag seen) more;
            _ ↦ Stop (misuse (around b"invalid option -- '" (one_octet letter) b"'"))
          }
      }
  }

fn letter_value
      (option : Numbered) (letter : UInt8) (seen : Settings) (more : List UInt8)
    : Step =
  match more {
    Nil ↦
      WantsValue
        option
        seen
        (misuse_text (around b"option requires an argument -- '" (one_octet letter) b"'"));
    Cons _ _ ↦ stepped (with_number option seen (list_to_bytes more))
  }

fn stepped (changed : Result Ending Settings) : Step =
  match changed {
    Err ending ↦ Stop ending;
    Ok settings ↦ Continue settings
  }

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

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

fn misuse (problem : Bytes) : Ending = Refusal (misuse_text problem)

fn misuse_text (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'uniq --help' for more information."
```

When all the arguments are read, the choice of lines is settled. `-c` cannot be
used with `-D`, and `--group` with none of the four. `-d` and `-u` together
leave no group to print, but `-u` with `-D` leaves out the last line of each
group.

```ken
-- Every group's first line. That line of chosen groups: whether those of one
-- line, whether larger ones, and whether with the count. The lines of the
-- larger groups, with or without the last. Every line.
data Report = Firsts | Chosen Bool Bool Bool | Repeats Method Bool | Groups Method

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
            True ↦ Err Ending Report (misuse b"--group is mutually exclusive with -c/-d/-D/-u");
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
                    (misuse b"printing all duplicated lines and repeat counts is meaningless");
                False ↦ Ok Ending Report (Repeats method (negated unique))
              };
            None ↦
              match either (either count repeated) unique {
                False ↦ Ok Ending Report Firsts;
                True ↦ Ok Ending Report (Chosen (negated repeated) (negated unique) count)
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

## Long options

A long option may be shortened to any prefix that fits one name only, so `--co`
is `--count`. The table is in the order in which GNU lists the names when a
prefix is ambiguous. A METHOD may be cut short in the same way, and only `=`
gives it: in `--group both`, `both` is an operand.

```ken
data Choice = AllChoice | GroupChoice

data LongKind = LongFlag Flag | LongNumber Numbered | LongMethod Choice | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--count" (LongFlag CountFlag))
    (Cons LongName (MkLongName b"--repeated" (LongFlag RepeatedFlag))
    (Cons LongName (MkLongName b"--all-repeated" (LongMethod AllChoice))
    (Cons LongName (MkLongName b"--group" (LongMethod GroupChoice))
    (Cons LongName (MkLongName b"--ignore-case" (LongFlag FoldFlag))
    (Cons LongName (MkLongName b"--unique" (LongFlag UniqueFlag))
    (Cons LongName (MkLongName b"--skip-fields" (LongNumber FieldsOption))
    (Cons LongName (MkLongName b"--skip-chars" (LongNumber CharsOption))
    (Cons LongName (MkLongName b"--check-chars" (LongNumber WidthOption))
    (Cons LongName (MkLongName b"--zero-terminated" (LongFlag NulFlag))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"uniq (Ken examples)\n"))
    (Nil LongName))))))))))))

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
            Nil ↦ chosen_long seen only value;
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

fn is_start_of (start : Bytes) (text : Bytes) : Bool =
  match bytes_slice text 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }

fn chosen_long (seen : Settings) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongNumber option ↦
          match value {
            None ↦
              WantsValue
                option
                seen
                (misuse_text (around b"option '" name b"' requires an argument"));
            Some given ↦ stepped (with_number option seen given)
          };
        LongMethod choice ↦
          match value {
            None ↦ Continue (with_flag (default_flag choice) seen);
            Some given ↦ read_method seen name choice given
          };
        LongFlag flag ↦ without_value name value (Continue (with_flag flag seen));
        LongText text ↦ without_value name value (Stop (OwnText text))
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

data MethodName = MkMethodName Bytes Flag

fn default_flag (choice : Choice) : Flag =
  match choice {
    AllChoice ↦ AllFlag Unspaced;
    GroupChoice ↦ GroupFlag Separated
  }

fn method_names (choice : Choice) : List MethodName =
  match choice {
    AllChoice ↦
      Cons MethodName (MkMethodName b"none" (AllFlag Unspaced))
      (Cons MethodName (MkMethodName b"prepend" (AllFlag Prepended))
      (Cons MethodName (MkMethodName b"separate" (AllFlag Separated))
      (Nil MethodName)));
    GroupChoice ↦
      Cons MethodName (MkMethodName b"prepend" (GroupFlag Prepended))
      (Cons MethodName (MkMethodName b"append" (GroupFlag Appended))
      (Cons MethodName (MkMethodName b"separate" (GroupFlag Separated))
      (Cons MethodName (MkMethodName b"both" (GroupFlag Surrounded))
      (Nil MethodName))))
  }

fn read_method (seen : Settings) (name : Bytes) (choice : Choice) (value : Bytes) : Step =
  match filter MethodName (method_starts_with value) (method_names choice) {
    Nil ↦ Stop (bad_method b"invalid" name choice value);
    Cons only more ↦
      match more {
        Nil ↦
          match only {
            MkMethodName _ flag ↦ Continue (with_flag flag seen)
          };
        Cons _ _ ↦ Stop (bad_method b"ambiguous" name choice value)
      }
  }

fn method_starts_with (start : Bytes) (entry : MethodName) : Bool =
  match entry {
    MkMethodName word _ ↦ is_start_of start word
  }

fn bad_method (what : Bytes) (name : Bytes) (choice : Choice) (value : Bytes) : Ending =
  misuse
    (joined
      (Cons Bytes what
      (Cons Bytes b" argument "
      (Cons Bytes (quote_operand_bytes value)
      (Cons Bytes b" for '"
      (Cons Bytes name
      (Cons Bytes b"'\nValid arguments are:"
      (Cons Bytes (method_list (method_names choice))
      (Nil Bytes)))))))))

fn method_list (names : List MethodName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkMethodName word _ ↦ bytes_concat (around b"\n  - '" word b"'") (method_list more)
      }
  }

const help_text : Bytes =
  joined
    (Cons Bytes b"usage: uniq [OPTION]... [INPUT [OUTPUT]]\n"
    (Cons Bytes b"Print the first line of each group of adjacent equal lines.\n"
    (Cons Bytes b"INPUT is standard input and OUTPUT standard output, unless named.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -c, --count                  print the size of the group before the line\n"
    (Cons Bytes b"  -d, --repeated               print only groups of two or more lines\n"
    (Cons Bytes b"  -u, --unique                 print only groups of one line\n"
    (Cons Bytes b"  -D, --all-repeated[=METHOD]  print every line of groups of two or more;\n"
    (Cons Bytes b"                               METHOD: none, prepend or separate\n"
    (Cons
      Bytes
      b"      --group[=METHOD]         print every line, with empty lines around groups;\n"
    (Cons Bytes b"                               METHOD: separate, prepend, append or both\n"
    (Cons Bytes b"  -f, --skip-fields=N          do not compare the first N fields\n"
    (Cons Bytes b"  -s, --skip-chars=N           do not compare the first N bytes after them\n"
    (Cons Bytes b"  -w, --check-chars=N          compare at most N bytes\n"
    (Cons Bytes b"  -i, --ignore-case            compare A to Z as a to z\n"
    (Cons Bytes b"  -z, --zero-terminated        end lines with NUL instead of LF\n"
    (Cons Bytes b"      --help                   print this text\n"
    (Cons Bytes b"      --version                print the tool's name\n"
    (Nil Bytes)))))))))))))))))))

fn joined (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first more ↦ bytes_concat first (joined more)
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
- `Chosen` prints it when the next group starts or the input ends.
- `Repeats` prints the line before the current one, if both are in one group,
  and a group's last line when the group ends.
- `Groups` prints every line at once.

```ken
-- The line held, the group's key, and the number of its lines so far.
data Group = NoGroup | MkGroup Bytes Bytes Int

-- Whether a group was printed whose lines the methods space, and the group.
data Seen = MkSeen Bool Group

-- What is seen now, and what to print, newest first.
data Turn = MkTurn Seen (List Bytes)

fn after_line (plan : Plan) (seen : Seen) (line : Bytes) (out : List Bytes) : Turn =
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
    : Turn =
  match report {
    Firsts ↦ MkTurn (MkSeen spaced (MkGroup line key 1)) (Cons Bytes (with_end nul line) out);
    Chosen _ _ _ ↦ MkTurn (MkSeen spaced (MkGroup line key 1)) out;
    Repeats _ _ ↦ MkTurn (MkSeen spaced (MkGroup line key 1)) out;
    Groups method ↦
      MkTurn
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
    : Turn =
  match group {
    NoGroup ↦ MkTurn (MkSeen spaced group) out;
    MkGroup held key count ↦
      let more : Int =
        add_int count 1
      in
        match report {
          Firsts ↦ MkTurn (MkSeen spaced group) out;
          Chosen _ _ _ ↦ MkTurn (MkSeen spaced (MkGroup held key more)) out;
          Repeats method _ ↦
            MkTurn
              (MkSeen True (MkGroup line key more))
              (Cons
                Bytes
                (with_end nul held)
                (match count {
                  1 ↦ gap method nul spaced out;
                  _ ↦ out
                }));
          Groups _ ↦ MkTurn (MkSeen spaced group) (Cons Bytes (with_end nul line) out)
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
        Chosen single larger counted ↦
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
            MkTurn next more ↦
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
        True ↦ last_output plan (MkTurn seen (Nil Bytes));
        False ↦ last_output plan (after_line plan seen text (Nil Bytes))
      }
  }

fn last_output (plan : Plan) (turn : Turn) : Bytes =
  match turn {
    MkTurn (MkSeen spaced group) out ↦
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
    Chosen _ _ _ ↦ b"";
    Repeats _ _ ↦ b"";
    Groups method ↦
      match both (closes method) spaced {
        False ↦ b"";
        True ↦ with_end nul b""
      }
  }
```

## Copying

`copy` reads a chunk, writes what it causes to be printed, and goes on. It is
given the reading and the writing as functions, so files and standard streams
share one loop. The loop is structural recursion on a closed depth, as in
`Capability.System.IO.readRange`: each level runs the level below it twice, so
54 levels make at most 2^54 reads.

```ken
data Chunk = Octets Bytes | EndOfInput | ReadFailed Bytes

-- The chunk at an offset.
const Source : Type = Int → HostIO AFull Chunk

-- Writes at an offset. None if all was written, or else the reason.
const Writer : Type = Int → Bytes → HostIO AFull (Option Bytes)

-- The offset of the next read, that of the next write, and what is carried.
data Place = MkPlace Int Int Carry

data Outcome = Copied | Unreadable Bytes | Unwritable Bytes

proc copy
      (plan : Plan)
      (source : Source)
      (writer : Writer)
      (depth : Nat)
      (place : Place)
      (next : Place → HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [FS, Console] =
  match depth {
    Suc half ↦
      copy plan source writer half place (λreached. copy plan source writer half reached next);
    Zero ↦
      match place {
        MkPlace offset written carry ↦
          host_bind
            AFull
            Chunk
            Outcome
            (source offset)
            (λchunk.
              match chunk {
                EndOfInput ↦
                  send writer written (at_end plan carry) (host_pure AFull Outcome Copied);
                ReadFailed why ↦
                  send
                    writer
                    written
                    (at_failure plan carry)
                    (host_pure AFull Outcome (Unreadable why));
                Octets octets ↦
                  match take_chunk plan carry octets {
                    MkTaken carried out ↦
                      send
                        writer
                        written
                        out
                        (next
                          (MkPlace
                            (add_int offset (bytes_length octets))
                            (add_int written (bytes_length out))
                            carried))
                  }
              })
      }
  }

-- Goes on with `later` once `text` is written.
proc send
      (writer : Writer) (offset : Int) (text : Bytes) (later : HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [FS, Console] =
  match eq_int (bytes_length text) 0 {
    True ↦ later;
    False ↦
      host_bind
        AFull
        (Option Bytes)
        Outcome
        (writer offset text)
        (λfailed.
          match failed {
            None ↦ later;
            Some why ↦ host_pure AFull Outcome (Unwritable why)
          })
  }

-- Reached only after 2^54 reads.
fn too_long (_place : Place) : HostIO AFull Outcome =
  host_pure AFull Outcome (Unreadable too_large)

const too_large : Bytes = b"File too large"

const doublings : Nat = mul six (Suc (Suc (Suc six)))

const six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))

-- The octets asked for in one read, and the size of the buffer.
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
as an error.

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
      (λbuffer. as_error ExitCode (body buffer)))
    (λdone.
      match done {
        Err e ↦ complain (resource_reason e);
        Ok bracket ↦
          match bracket_end ExitCode bracket {
            MkEnd code _ ↦
              host_pure
                AFull
                ExitCode
                (match code {
                  None ↦ ExitCode.Failure 1;
                  Some given ↦ given
                })
          }
      })

proc uniq_job
      (cap : Cap AFull) (job : Job) (buffer : BufferHandle)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match job {
    MkJob plan input output ↦
      match input {
        b"-" ↦ to_output cap plan input output buffer (λoffset. stdin_chunk offset);
        b"" ↦ complain (about input (io_error_text IOError.NotFound));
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
              input
              ResourceOpenMode.ResourceRead
              (λfile.
                as_error
                  ExitCode
                  (to_output cap plan input output buffer (file_chunk file buffer))))
            (λdone.
              match done {
                Err (MkFileError _ _ cause) ↦ complain (about input (io_error_text cause));
                Ok bracket ↦
                  match bracket_end ExitCode bracket {
                    MkEnd code unreleased ↦
                      match unreleased {
                        Some e ↦ complain (read_error input (resource_reason e));
                        None ↦
                          host_pure
                            AFull
                            ExitCode
                            (match code {
                              None ↦ ExitCode.Failure 1;
                              Some given ↦ given
                            })
                      }
                  }
              })
      }
  }

proc to_output
      (cap : Cap AFull)
      (plan : Plan)
      (input : Bytes)
      (output : Bytes)
      (buffer : BufferHandle)
      (source : Source)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match output {
    b"-" ↦
      host_bind
        AFull
        Outcome
        ExitCode
        (copy_all plan source (λ_ text. put text))
        (λoutcome. finish input outcome);
    b"" ↦ complain (about output (io_error_text IOError.NotFound));
    _ ↦
      host_bind
        AFull
        (Result FileError (ResourceBracketResult Outcome Outcome))
        ExitCode
        (withResource
          AFull
          Outcome
          Outcome
          cap
          output
          (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
          (λfile. as_error Outcome (copy_all plan source (write_file file buffer))))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦ complain (about output (io_error_text cause));
            Ok bracket ↦ finish input (closed_output (bracket_end Outcome bracket))
          })
  }

proc copy_all
      (plan : Plan) (source : Source) (writer : Writer)
    : HostIO AFull Outcome
    visits [FS, Console] =
  copy plan source writer doublings (MkPlace 0 0 nothing_seen) (λplace. too_long place)

-- A failed close is a failed write, unless something failed before it.
fn closed_output (ended : End Outcome) : Outcome =
  match ended {
    MkEnd outcome unreleased ↦
      match outcome {
        Some (Unreadable why) ↦ Unreadable why;
        Some (Unwritable why) ↦ Unwritable why;
        Some Copied ↦
          match unreleased {
            None ↦ Copied;
            Some e ↦ Unwritable (resource_reason e)
          };
        None ↦
          match unreleased {
            None ↦ Unwritable b"Unrecognized error";
            Some e ↦ Unwritable (resource_reason e)
          }
      }
  }

proc finish (input : Bytes) (outcome : Outcome) : HostIO AFull ExitCode visits [Console] =
  match outcome {
    Copied ↦ host_pure AFull ExitCode ExitCode.Success;
    Unreadable why ↦ complain (read_error input why);
    Unwritable why ↦ complain (bytes_concat b"write error: " why)
  }

-- The value a body returned, and the error of a failed release.
data End r = MkEnd (Option r) (Option ResourceError)

fn bracket_end (r : Type) (bracket : ResourceBracketResult r r) : End r =
  match bracket {
    ResourceBracketOk value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketBodyError value ↦ MkEnd r (Some r value) (None ResourceError);
    ResourceBracketReleaseError e ↦ MkEnd r (None r) (Some ResourceError e);
    ResourceBracketBodyAndReleaseError value e ↦ MkEnd r (Some r value) (Some ResourceError e)
  }

proc as_error
      (r : Type) (action : HostIO AFull r)
    : HostIO AFull (ResourceBodyResult r r)
    visits [FS, Console] =
  host_bind
    AFull
    r
    (ResourceBodyResult r r)
    action
    (λvalue. host_pure AFull (ResourceBodyResult r r) (ResourceBodyErr r r value))
```

Standard input has no offset, so its source ignores the one it is given.

```ken
proc stdin_chunk (_offset : Int) : HostIO AFull Chunk visits [Console] =
  host_bind
    AFull
    (Result IOError ReadResult)
    Chunk
    (host_console AFull (Result IOError ReadResult) (read ConsoleStream.Stdin chunk_capacity))
    (λobserved.
      host_pure
        AFull
        Chunk
        (match observed {
          Err cause ↦ ReadFailed (io_error_text cause);
          Ok ReadResult.Eof ↦ EndOfInput;
          Ok (ReadResult.Chunk octets) ↦ Octets octets
        }))

proc file_chunk
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (offset : Int)
    : HostIO AFull Chunk
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError ReadProgress)
    Chunk
    (readAt AFull file offset buffer (MkBufferWindow 0 chunk_capacity))
    (λobserved.
      match observed {
        Err e ↦ host_pure AFull Chunk (ReadFailed (resource_reason e));
        Ok ReadProgress.ReadEof ↦ host_pure AFull Chunk EndOfInput;
        Ok (ReadProgress.ReadSome span _) ↦
          host_bind
            AFull
            (Result ResourceError Bytes)
            Chunk
            (freeze AFull buffer span)
            (λfrozen.
              host_pure
                AFull
                Chunk
                (match frozen {
                  Err e ↦ ReadFailed (resource_reason e);
                  Ok octets ↦ Octets octets
                }))
      })
```

`writeBytesAt` takes at most what the buffer holds. A long line makes a longer
text, so `write_file` cuts it into pieces, with the same kind of loop.

```ken
proc write_file
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (text : Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  write_pieces
    file
    buffer
    doublings
    offset
    text
    (λ_ _. host_pure AFull (Option Bytes) (Some Bytes too_large))

proc write_pieces
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (depth : Nat)
      (offset : Int)
      (text : Bytes)
      (next : Int → Bytes → HostIO AFull (Option Bytes))
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match depth {
    Suc half ↦
      write_pieces
        file
        buffer
        half
        offset
        text
        (λreached left. write_pieces file buffer half reached left next);
    Zero ↦
      let left : Int =
        sub_int (bytes_length text) chunk_capacity
      in
        match leq_int left 0 {
          True ↦
            write_piece file buffer offset text (host_pure AFull (Option Bytes) (None Bytes));
          False ↦
            write_piece
              file
              buffer
              offset
              (part text 0 chunk_capacity)
              (next (add_int offset chunk_capacity) (part text chunk_capacity left))
        }
  }

proc write_piece
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (piece : Bytes)
      (later : HostIO AFull (Option Bytes))
    : HostIO AFull (Option Bytes)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    (Option Bytes)
    (writeBytesAt AFull file offset buffer piece)
    (λwritten.
      match written {
        Err e ↦ host_pure AFull (Option Bytes) (Some Bytes (resource_reason e));
        Ok _ ↦ later
      })

proc put (text : Bytes) : HostIO AFull (Option Bytes) visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    (Option Bytes)
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure
        AFull
        (Option Bytes)
        (match written {
          Ok _ ↦ None Bytes;
          Err cause ↦ Some Bytes (io_error_text cause)
        }))
```

## Messages

A name is printed bare in a message unless it needs quotes, but always in quotes
after `error reading`. The reason is the C library's text for the host's error.

```ken
proc finish_early (ending : Ending) : HostIO AFull ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        AFull
        (Option Bytes)
        ExitCode
        (put text)
        (λfailed.
          finish
            b"-"
            (match failed {
              None ↦ Copied;
              Some why ↦ Unwritable why
            }))
  }

-- Writes `uniq: ` and the message to stderr and exits with 1, whether or not it
-- could be written.
proc complain (message : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"uniq: " message b"\n")))
    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1))

fn about (name : Bytes) (why : Bytes) : Bytes = around (shell_escape_bytes name) b": " why

fn read_error (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"error reading " (quoted name) b": ") why

-- The name in quotes, whether it needs them or not.
fn quoted (name : Bytes) : Bytes =
  let octets : List UInt8 =
    bytes_to_list name
  in
    match shell_escape_double octets {
      True ↦ around b"\"" name b"\"";
      False ↦ list_to_bytes (Cons UInt8 39 (shell_escape_body False octets))
    }

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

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
  or a write failed. Stderr says which.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link fail with `Capability denied`. GNU follows them.
- **A named pipe** as INPUT or OUTPUT fails with `Illegal seek` once its other
  end is open, because files are read and written at an offset. GNU reads it and
  writes to it. Standard input and output may be pipes.
- **A new OUTPUT whose name ends in `/`** gives `No such file or directory`.
  GNU gives `Is a directory`.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool prints `write error: Broken pipe` and exits 1.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.

Two limits have no row. An input that takes 2^54 reads or more prints `File too large`,
and `render_decimal`, which writes the counts, is specified for numbers below
10^16.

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

- **The native build gave no answer.** `ken native-build` was stopped after 40
  minutes, with no program and no diagnostic. The same happened with
  `examples/wc` and `examples/mv`. Whether the cause is the same is not known.
  The tool runs in the interpreter and makes no native claim.
- **Copied code.** The option loop follows `examples/wc`, `with_buffer`,
  `bracket_end` and `as_error` follow `examples/split`, and the loop over chunks
  follows `examples/unexpand`. No catalog package holds an option parser, a loop
  over standard input or a write of more octets than a buffer holds.
