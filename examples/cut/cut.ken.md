# `cut`: write selected parts of each line

`cut OPTION... [FILE]...` writes the octets or the fields of each line that a
LIST names, as GNU `cut` 9.7 does with `LC_ALL=C`. With no FILE, or where FILE is
`-`, it reads standard input. Run it from the directory that holds the files:

```sh
ken run examples/cut/cut.ken.md -- OPTION... [FILE]...
```

| Option | Effect |
|---|---|
| `-b LIST`, `--bytes=LIST` | write only these octets |
| `-c LIST`, `--characters=LIST` | the same, since a character is an octet here |
| `-f LIST`, `--fields=LIST` | write only these fields, and each line without a delimiter |
| `-d C`, `--delimiter=C` | fields end at the octet C, not at a tab |
| `-s`, `--only-delimited` | write no line without a delimiter |
| `--output-delimiter=TEXT` | write TEXT between the parts |
| `--complement` | write what LIST does not name |
| `-z`, `--zero-terminated` | lines end in NUL instead of LF |
| `-n` | taken and ignored, as in GNU |
| `--help`, `--version` | print this tool's text and exit |

LIST is numbers and ranges with a comma, a blank or a tab between them: `N`,
`N-M`, `N-` and `-M`. The parts are written in the order of the line, each once,
whatever the order of LIST. That, and that [the pieces in which the input arrives
do not show](#where-the-reads-split-does-not-show), is proved here.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Long options](#long-options)
4. [Lists](#lists)
5. [What a list names](#what-a-list-names)
6. [One octet at a time](#one-octet-at-a-time)
7. [Where the reads split does not show](#where-the-reads-split-does-not-show)
8. [Only the named positions count](#only-the-named-positions-count)
9. [The operands in turn](#the-operands-in-turn)
10. [Reading](#reading)
11. [Output and messages](#output-and-messages)
12. [Exit codes](#exit-codes)
13. [Divergences from GNU](#divergences-from-gnu)
14. [Time and memory](#time-and-memory)
15. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial FollowWithinScope`: it
can read files under the working directory and cannot write them, and it follows
a symbolic link that stays under that directory. `RootExecution Allow` lets root
run it. If `POSIXLY_CORRECT` is in the environment, even empty, the first
operand ends the options.

```ken
program capabilities FS APartial FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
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
    repeat_turns)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, list_append, reverse)

import Data.Collections.List (reverse_onto)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_command (is_some Bytes (environment_value b"POSIXLY_CORRECT" env)) argv {
            Err ending ↦ finish_early ending;
            Ok job ↦ cut_buffered cap job
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster. `-b`, `-c`,
`-d` and `-f` take the rest of theirs as the value, or else the next argument, so
`-sf1` is `-s -f 1`. The arguments are read in order. The first `--help`,
`--version` or refused option ends the reading.

Only one of `-b`, `-c` and `-f` may be given, and only once. Of the other options
the last counts. An empty `-d` is the octet NUL, and so is an empty
`--output-delimiter`.

What the options need of each other is looked at after all of them, and LIST
after that, so `-f a -x` is refused for the `-x`.

```ken
-- What the positions of a LIST count.
data Counted = Octets | Fields

data Flag = Complement | OnlyDelimited | NulEnds | Ignored

-- An option with a value.
data Valued = Listing Counted | Delimiter | Joiner

-- The LIST, the delimiter and the text between the parts, if they were given, then
-- --complement, -s and -z, and the operands, newest first.
data Seen =
  MkSeen
    (Option (Prod Counted Bytes))
    (Option UInt8)
    (Option (List UInt8))
    Bool Bool Bool
    (List Bytes)

const nothing_seen : Seen =
  MkSeen
    (None (Prod Counted Bytes))
    (None UInt8)
    (None (List UInt8))
    False
    False
    False
    (Nil Bytes)

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

-- What one argument leaves: options to go on with, an option that still needs its
-- value with the message for a missing one, or the end of the run.
data Step = Continue Seen | WantsValue Valued Seen Bytes | Stop Ending

-- How to cut, and the operands in order.
data Job = MkJob Plan (List Bytes)

fn read_command (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_options posix nothing_seen argv {
    Err ending ↦ Err Ending Job ending;
    Ok seen ↦ job_of seen
  }

fn read_options (posix : Bool) (seen : Seen) (argv : List Bytes) : Result Ending Seen =
  match argv {
    Nil ↦ Ok Ending Seen seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Ending Seen (with_operands seen argv);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Ending Seen (with_operands seen rest);
        ShortOptions letters ↦
          match read_letters seen letters {
            Stop ending ↦ Err Ending Seen ending;
            Continue next ↦ read_options posix next rest;
            WantsValue option next missing ↦
              match rest {
                Nil ↦ Err Ending Seen (Refusal missing);
                Cons value more ↦
                  match with_value option next value {
                    Err ending ↦ Err Ending Seen ending;
                    Ok changed ↦ read_options posix changed more
                  }
              }
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Stop ending ↦ Err Ending Seen ending;
            Continue next ↦ read_options posix next rest;
            WantsValue option next missing ↦
              match rest {
                Nil ↦ Err Ending Seen (Refusal missing);
                Cons value more ↦
                  match with_value option next value {
                    Err ending ↦ Err Ending Seen ending;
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

fn read_letters (seen : Seen) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        98 ↦ letter_value (Listing Octets) seen letter more;
        99 ↦ letter_value (Listing Octets) seen letter more;
        100 ↦ letter_value Delimiter seen letter more;
        102 ↦ letter_value (Listing Fields) seen letter more;
        110 ↦ read_letters (with_flag Ignored seen) more;
        115 ↦ read_letters (with_flag OnlyDelimited seen) more;
        122 ↦ read_letters (with_flag NulEnds seen) more;
        _ ↦ Stop (misuse (around b"invalid option -- '" (one_octet letter) b"'"))
      }
  }

fn letter_value (option : Valued) (seen : Seen) (letter : UInt8) (value : List UInt8) : Step =
  match value {
    Nil ↦
      WantsValue
        option
        seen
        (with_hint (around b"option requires an argument -- '" (one_octet letter) b"'"));
    Cons _ _ ↦ after_value (with_value option seen (list_to_bytes value))
  }

fn after_value (read : Result Ending Seen) : Step =
  match read {
    Err ending ↦ Stop ending;
    Ok seen ↦ Continue seen
  }

fn with_value (option : Valued) (seen : Seen) (value : Bytes) : Result Ending Seen =
  match seen {
    MkSeen list delimiter joiner complement only nul operands ↦
      match option {
        Listing counted ↦
          match list {
            Some _ ↦ Err Ending Seen (misuse b"only one list may be specified");
            None ↦
              Ok
                Ending
                Seen
                (MkSeen
                  (Some (Prod Counted Bytes) (MkProd Counted Bytes counted value))
                  delimiter
                  joiner
                  complement
                  only
                  nul
                  operands)
          };
        Delimiter ↦
          match single_octet (bytes_to_list value) {
            None ↦ Err Ending Seen (misuse b"the delimiter must be a single character");
            Some octet ↦
              Ok
                Ending
                Seen
                (MkSeen list (Some UInt8 octet) joiner complement only nul operands)
          };
        Joiner ↦
          Ok
            Ending
            Seen
            (MkSeen
              list
              delimiter
              (Some (List UInt8) (text_or_nul (bytes_to_list value)))
              complement
              only
              nul
              operands)
      }
  }

fn single_octet (value : List UInt8) : Option UInt8 =
  match value {
    Nil ↦ Some UInt8 0;
    Cons octet more ↦
      match more {
        Nil ↦ Some UInt8 octet;
        Cons _ _ ↦ None UInt8
      }
  }

fn text_or_nul (value : List UInt8) : List UInt8 =
  match value {
    Nil ↦ Cons UInt8 0 (Nil UInt8);
    Cons _ _ ↦ value
  }

fn with_flag (flag : Flag) (seen : Seen) : Seen =
  match seen {
    MkSeen list delimiter joiner complement only nul operands ↦
      match flag {
        Complement ↦ MkSeen list delimiter joiner True only nul operands;
        OnlyDelimited ↦ MkSeen list delimiter joiner complement True nul operands;
        NulEnds ↦ MkSeen list delimiter joiner complement only True operands;
        Ignored ↦ seen
      }
  }

fn with_operand (seen : Seen) (operand : Bytes) : Seen =
  match seen {
    MkSeen list delimiter joiner complement only nul operands ↦
      MkSeen list delimiter joiner complement only nul (Cons Bytes operand operands)
  }

fn with_operands (seen : Seen) (more : List Bytes) : Seen =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn job_of (seen : Seen) : Result Ending Job =
  match seen {
    MkSeen list delimiter joiner complement only nul operands ↦
      match list {
        None ↦
          Err Ending Job (misuse b"you must specify a list of bytes, characters, or fields");
        Some given ↦
          match given {
            MkProd counted text ↦
              match manner counted delimiter joiner only {
                Err ending ↦ Err Ending Job ending;
                Ok (MkProd how between) ↦
                  match read_list counted NoPart (bytes_to_list text) {
                    Err problem ↦ Err Ending Job (misuse problem);
                    Ok ranges ↦
                      Ok
                        Ending
                        Job
                        (MkJob
                          (MkPlan ranges complement (MkRule how between (line_end nul)))
                          (names_of operands))
                  }
              }
          }
      }
  }

fn line_end (nul : Bool) : UInt8 =
  match nul {
    True ↦ 0;
    False ↦ 10
  }

fn names_of (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes b"-" (Nil Bytes);
    Cons _ _ ↦ reverse Bytes operands
  }

-- How the lines are cut, and the text between the parts. Octets have a text between them only
-- if --output-delimiter gives one.
fn manner
      (counted : Counted)
      (delimiter : Option UInt8)
      (joiner : Option (List UInt8))
      (only : Bool)
    : Result Ending (Prod How (List UInt8)) =
  match counted {
    Fields ↦
      let octet : UInt8 =
        (match delimiter {
          None ↦ 9;
          Some given ↦ given
        })
      in
        Ok
          Ending
          (Prod How (List UInt8))
          (MkProd
            How
            (List UInt8)
            (ByField octet only)
            (match joiner {
              None ↦ Cons UInt8 octet (Nil UInt8);
              Some text ↦ text
            }));
    Octets ↦
      match delimiter {
        Some _ ↦
          Err
            Ending
            (Prod How (List UInt8))
            (misuse b"an input delimiter may be specified only when operating on fields");
        None ↦
          match only {
            True ↦
              Err
                Ending
                (Prod How (List UInt8))
                (misuse
                  b"suppressing non-delimited lines makes sense\n\tonly when operating on fields");
            False ↦
              Ok
                Ending
                (Prod How (List UInt8))
                (match joiner {
                  None ↦ MkProd How (List UInt8) ByOctet (Nil UInt8);
                  Some text ↦ MkProd How (List UInt8) ByRun text
                })
          }
      }
  }

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn misuse (problem : Bytes) : Ending = Refusal (with_hint problem)

fn with_hint (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'cut --help' for more information."
```

## Long options

A long option may be shortened to any prefix that fits one name only, so
`--only` is `--only-delimited`. The table is in the order in which GNU lists the
names when a prefix is ambiguous.

```ken
data LongKind = LongValue Valued | LongFlag Flag | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--bytes" (LongValue (Listing Octets)))
    (Cons LongName (MkLongName b"--characters" (LongValue (Listing Octets)))
    (Cons LongName (MkLongName b"--fields" (LongValue (Listing Fields)))
    (Cons LongName (MkLongName b"--delimiter" (LongValue Delimiter))
    (Cons LongName (MkLongName b"--only-delimited" (LongFlag OnlyDelimited))
    (Cons LongName (MkLongName b"--output-delimiter" (LongValue Joiner))
    (Cons LongName (MkLongName b"--complement" (LongFlag Complement))
    (Cons LongName (MkLongName b"--zero-terminated" (LongFlag NulEnds))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"cut (Ken examples)\n"))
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
fn read_long (seen : Seen) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Stop (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen_option seen only value;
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

fn chosen_option (seen : Seen) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongValue option ↦
          match value {
            None ↦
              WantsValue
                option
                seen
                (with_hint (around b"option '" name b"' requires an argument"));
            Some given ↦ after_value (with_value option seen given)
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

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: cut OPTION... [FILE]...\n"
    (Cons Bytes b"Write the parts of each line that LIST names, from each FILE or from\n"
    (Cons Bytes b"standard input for - or no FILE. Give one of -b, -c and -f.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -b, --bytes=LIST             write only these bytes\n"
    (Cons Bytes b"  -c, --characters=LIST        the same; a character is a byte\n"
    (Cons Bytes b"  -f, --fields=LIST            write only these fields\n"
    (Cons Bytes b"  -d, --delimiter=C            fields end at C, not at a tab\n"
    (Cons Bytes b"  -s, --only-delimited         write no line that has no delimiter\n"
    (Cons Bytes b"      --output-delimiter=TEXT  write TEXT between the parts\n"
    (Cons Bytes b"      --complement             write what LIST does not name\n"
    (Cons Bytes b"  -z, --zero-terminated        lines end in NUL, not in a newline\n"
    (Cons Bytes b"  -n                           ignored\n"
    (Cons Bytes b"      --help                   print this text\n"
    (Cons Bytes b"      --version                print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"LIST is numbers from 1 and ranges N-M, N- and -M, with commas between them.\n"
    (Nil Bytes))))))))))))))))))
```

## Lists

A comma, a blank or a tab ends a part of LIST, and no part may be empty. A part
is a number or a range. The largest number is 2^64 - 2, as in GNU. `Int` has no
largest value, so the bound is only a comparison.

The text is read from the left, and the first octet that shows a fault gives the
message. A bad octet is shown with all that follows it, and a number that is too
large with all of its digits.

```ken
-- The positions from the first through the second number, or from the number on.
data Range = Through Int Int | Onward Int

-- What was read of one part. A number comes with the text that starts at its first digit.
-- After a dash comes the number before it, and with a second number 1 for a missing one.
data Part =
  NoPart
  | Number Int (List UInt8)
  | Dashed (Option Int)
  | Ranging Int Int (List UInt8)

const largest : Int = 18446744073709551614

fn read_list (counted : Counted) (part : Part) (text : List UInt8) : Result Bytes (List Range) =
  match text {
    Nil ↦
      match range_of counted part {
        Err problem ↦ Err Bytes (List Range) problem;
        Ok range ↦ Ok Bytes (List Range) (Cons Range range (Nil Range))
      };
    Cons octet rest ↦
      match list_octet octet {
        Separator ↦
          match range_of counted part {
            Err problem ↦ Err Bytes (List Range) problem;
            Ok range ↦
              match read_list counted NoPart rest {
                Err problem ↦ Err Bytes (List Range) problem;
                Ok ranges ↦ Ok Bytes (List Range) (Cons Range range ranges)
              }
          };
        Dash ↦
          match after_dash counted part {
            Err problem ↦ Err Bytes (List Range) problem;
            Ok next ↦ read_list counted next rest
          };
        Digit value ↦
          match after_digit counted part value text {
            Err problem ↦ Err Bytes (List Range) problem;
            Ok next ↦ read_list counted next rest
          };
        Stranger ↦ Err Bytes (List Range) (bad_value counted (list_to_bytes text))
      }
  }

data ListOctet = Separator | Dash | Digit Int | Stranger

fn list_octet (octet : UInt8) : ListOctet =
  match octet {
    9 ↦ Separator;
    32 ↦ Separator;
    44 ↦ Separator;
    45 ↦ Dash;
    _ ↦
      match is_digit octet {
        True ↦ Digit (sub_int (uint8_to_int octet) 48);
        False ↦ Stranger
      }
  }

fn is_digit (octet : UInt8) : Bool =
  bool_and (leq_int 48 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 57)

fn range_of (counted : Counted) (part : Part) : Result Bytes Range =
  match part {
    NoPart ↦ Err Bytes Range (from_one counted);
    Number number _ ↦
      match eq_int number 0 {
        True ↦ Err Bytes Range (from_one counted);
        False ↦ Ok Bytes Range (Through number number)
      };
    Dashed first ↦
      match first {
        None ↦ Err Bytes Range b"invalid range with no endpoint: -";
        Some number ↦ Ok Bytes Range (Onward number)
      };
    Ranging first last _ ↦
      match leq_int first last {
        True ↦ Ok Bytes Range (Through first last);
        False ↦ Err Bytes Range b"invalid decreasing range"
      }
  }

fn after_dash (counted : Counted) (part : Part) : Result Bytes Part =
  match part {
    NoPart ↦ Ok Bytes Part (Dashed (None Int));
    Number number _ ↦
      match eq_int number 0 {
        True ↦ Err Bytes Part (from_one counted);
        False ↦ Ok Bytes Part (Dashed (Some Int number))
      };
    Dashed _ ↦ Err Bytes Part (bad_range counted);
    Ranging _ _ _ ↦ Err Bytes Part (bad_range counted)
  }

fn after_digit
      (counted : Counted) (part : Part) (value : Int) (text : List UInt8)
    : Result Bytes Part =
  match part {
    NoPart ↦ Ok Bytes Part (Number value text);
    Number number start ↦
      match longer counted number value start {
        Err problem ↦ Err Bytes Part problem;
        Ok more ↦ Ok Bytes Part (Number more start)
      };
    Dashed first ↦
      Ok
        Bytes
        Part
        (Ranging
          (match first {
            None ↦ 1;
            Some number ↦ number
          })
          value
          text);
    Ranging first number start ↦
      match longer counted number value start {
        Err problem ↦ Err Bytes Part problem;
        Ok more ↦ Ok Bytes Part (Ranging first more start)
      }
  }

fn longer
      (counted : Counted) (number : Int) (value : Int) (start : List UInt8)
    : Result Bytes Int =
  let more : Int =
    add_int (mul_int number 10) value
  in
    match leq_int more largest {
      True ↦ Ok Bytes Int more;
      False ↦ Err Bytes Int (too_large counted (list_to_bytes (leading_digits start)))
    }

fn leading_digits (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match is_digit octet {
        True ↦ Cons UInt8 octet (leading_digits rest);
        False ↦ Nil UInt8
      }
  }

fn from_one (counted : Counted) : Bytes =
  match counted {
    Octets ↦ b"byte/character positions are numbered from 1";
    Fields ↦ b"fields are numbered from 1"
  }

fn bad_range (counted : Counted) : Bytes =
  match counted {
    Octets ↦ b"invalid byte or character range";
    Fields ↦ b"invalid field range"
  }

fn bad_value (counted : Counted) (text : Bytes) : Bytes =
  bytes_concat
    (match counted {
      Octets ↦ b"invalid byte/character position ";
      Fields ↦ b"invalid field value "
    })
    (quote_operand_bytes text)

fn too_large (counted : Counted) (digits : Bytes) : Bytes =
  around
    (match counted {
      Octets ↦ b"byte/character offset ";
      Fields ↦ b"field number "
    })
    (quote_operand_bytes digits)
    b" is too large"
```

## What a list names

A list is asked about one position at a time: does a range hold it? So nothing is
built for the positions, and a large number costs no more than a small one.

`--output-delimiter` with `-b` or `-c` puts its text between the parts. GNU joins
ranges that overlap to one part, and leaves two that only touch: `1-2,3-4` gives
`ab-cd` and `1-3,2-4` gives `abcd`. In other words, two neighbours belong to one
part exactly if some range holds both. That needs no sorted list. With
`--complement` a part is all that lies between two named positions.

```ken
fn holds (place : Int) (range : Range) : Bool =
  match range {
    Through first last ↦
      match leq_int first place {
        True ↦ leq_int place last;
        False ↦ False
      };
    Onward first ↦ leq_int first place
  }

-- Whether the range holds the place and the one before it.
fn holds_both (place : Int) (range : Range) : Bool =
  match range {
    Through first last ↦
      match leq_int place first {
        True ↦ False;
        False ↦ leq_int place last
      };
    Onward first ↦ bool_not (leq_int place first)
  }

fn some_range (test : Range → Bool) (ranges : List Range) : Bool =
  match ranges {
    Nil ↦ False;
    Cons range rest ↦
      match test range {
        True ↦ True;
        False ↦ some_range test rest
      }
  }

fn is_named (ranges : List Range) (place : Int) : Bool = some_range (holds place) ranges

fn is_joined (ranges : List Range) (place : Int) : Bool = some_range (holds_both place) ranges

-- Octets, octets with a text between the parts, or fields with their delimiter and whether
-- -s was given.
data How = ByOctet | ByRun | ByField UInt8 Bool

-- With the text between the parts and the octet that ends a line.
data Rule = MkRule How (List UInt8) UInt8

-- The list, and whether --complement was given.
data Plan = MkPlan (List Range) Bool Rule

fn is_chosen (complement : Bool) (ranges : List Range) (place : Int) : Bool =
  turned complement (is_named ranges place)

fn turned (complement : Bool) (named : Bool) : Bool =
  match complement {
    True ↦ bool_not named;
    False ↦ named
  }

-- Whether a chosen octet starts a part. Asked only if there is a text between the parts.
fn starts_part (how : How) (complement : Bool) (ranges : List Range) (place : Int) : Bool =
  match how {
    ByOctet ↦ False;
    ByRun ↦
      match complement {
        True ↦ is_named ranges (sub_int place 1);
        False ↦ bool_not (is_joined ranges place)
      };
    ByField _ _ ↦ False
  }
```

## One octet at a time

`pass` takes a piece of the input and where the last one ended. It gives the
octets to write now and where this one ends. `closing` gives what to write when
the input ends. An octet or a field is written as it comes. Only the first field
of a line is held, until its end shows whether the line has a delimiter. So the
tool holds one chunk and at most one line, and the first line is answered as
soon as it has arrived.

A last line that has not ended is ended, as in GNU.

**If the delimiter is the octet that ends the lines,** as with `-d $'\n'`, the
whole input is one line and its lines are the fields. A delimiter at the very end
of the input then starts no further field. So the next field starts with its
first octet and not with the delimiter before it. That is `Between`.

**If the input ends right after the first delimiter of a line,** GNU does not
always write the end of that line:

| Lines end in | Delimiter | Without `-s` | With `-s` |
|---|---|---|---|
| LF | another octet | written | written |
| NUL | another octet | only if the first field was written | only if it was not |
| the delimiter | | written | only if the first field was written |

So `printf 'a:' | cut -z -d: -f2` prints nothing, and with `-s` one NUL. Nothing
in GNU's help says so. The tool does as GNU does.

```ken
-- Where in a line the input stands. By octets: how many octets the line has, and whether one
-- was written. By fields: the first field with its last octet first; between two fields, after
-- the field of that number; or inside a field that is written or not. The last Bool of each
-- says whether a field was written before the next octet.
data Place =
  AtOctet Int Bool
  | FirstField (List UInt8)
  | Between Int Bool
  | InField Int Bool Bool

data Passed = MkPassed (List UInt8) Place

fn pass
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (place : Place)
      (text : List UInt8)
    : Passed =
  match text {
    Nil ↦ MkPassed (Nil UInt8) place;
    Cons octet rest ↦
      pass_on chosen starts rule (pass_octet chosen starts rule place octet) rest
  }

-- What follows the octets that are already passed.
fn pass_on
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (passed : Passed)
      (rest : List UInt8)
    : Passed =
  match passed {
    MkPassed written place ↦
      match written {
        Nil ↦ pass chosen starts rule place rest;
        Cons _ _ ↦ after written (pass chosen starts rule place rest)
      }
  }

fn after (written : List UInt8) (passed : Passed) : Passed =
  match passed {
    MkPassed more place ↦ MkPassed (list_append UInt8 written more) place
  }

fn pass_octet
      (chosen : Int → Bool) (starts : Int → Bool) (rule : Rule) (place : Place) (octet : UInt8)
    : Passed =
  match rule {
    MkRule how joiner end ↦
      match place {
        AtOctet count written ↦
          match is_same octet end {
            True ↦ MkPassed (Cons UInt8 end (Nil UInt8)) (AtOctet 0 False);
            False ↦
              let next : Int =
                add_int count 1
              in
                match chosen next {
                  False ↦ MkPassed (Nil UInt8) (AtOctet next written);
                  True ↦
                    match starts next {
                      False ↦ MkPassed (Cons UInt8 octet (Nil UInt8)) (AtOctet next True);
                      True ↦
                        joined
                          written
                          joiner
                          (MkPassed (Cons UInt8 octet (Nil UInt8)) (AtOctet next True))
                    }
                }
          };
        FirstField held ↦
          match is_delimiter how octet {
            True ↦ first_ended held (chosen 1);
            False ↦
              match is_same octet end {
                True ↦ MkPassed (undelimited how end held) (FirstField (Nil UInt8));
                False ↦ MkPassed (Nil UInt8) (FirstField (Cons UInt8 octet held))
              }
          };
        Between number written ↦
          let shown : Bool =
            chosen (add_int number 1)
          in
            joined
              (bool_and written shown)
              joiner
              (field_octet how end (add_int number 1) shown (bool_or written shown) octet);
        InField number shown written ↦ field_octet how end number shown written octet
      }
  }

fn joined (yes : Bool) (joiner : List UInt8) (passed : Passed) : Passed =
  match yes {
    True ↦ after joiner passed;
    False ↦ passed
  }

fn first_ended (held : List UInt8) (shown : Bool) : Passed =
  match shown {
    True ↦ MkPassed (reverse UInt8 held) (Between 1 True);
    False ↦ MkPassed (Nil UInt8) (Between 1 False)
  }

fn field_octet
      (how : How) (end : UInt8) (number : Int) (shown : Bool) (written : Bool) (octet : UInt8)
    : Passed =
  match is_delimiter how octet {
    True ↦ MkPassed (Nil UInt8) (Between number written);
    False ↦
      match is_same octet end {
        True ↦ MkPassed (Cons UInt8 end (Nil UInt8)) (FirstField (Nil UInt8));
        False ↦
          MkPassed
            (match shown {
              True ↦ Cons UInt8 octet (Nil UInt8);
              False ↦ Nil UInt8
            })
            (InField number shown written)
      }
  }

-- A line without a delimiter.
fn undelimited (how : How) (end : UInt8) (held : List UInt8) : List UInt8 =
  match only_delimited how {
    True ↦ Nil UInt8;
    False ↦ reverse_onto UInt8 held (Cons UInt8 end (Nil UInt8))
  }

fn is_delimiter (how : How) (octet : UInt8) : Bool =
  match how {
    ByOctet ↦ False;
    ByRun ↦ False;
    ByField delimiter _ ↦ is_same octet delimiter
  }

fn only_delimited (how : How) : Bool =
  match how {
    ByOctet ↦ False;
    ByRun ↦ False;
    ByField _ only ↦ only
  }

fn is_same (a : UInt8) (b : UInt8) : Bool = eq_int (uint8_to_int a) (uint8_to_int b)

fn at_start (rule : Rule) : Place =
  match rule {
    MkRule how _ _ ↦
      match how {
        ByOctet ↦ AtOctet 0 False;
        ByRun ↦ AtOctet 0 False;
        ByField _ _ ↦ FirstField (Nil UInt8)
      }
  }

-- Whether a line that ends right after its first delimiter, with the input, gets its end.
fn is_ended_after_first (how : How) (end : UInt8) (written : Bool) : Bool =
  match only_delimited how {
    False ↦
      match bool_or (is_delimiter how end) (is_same end 10) {
        True ↦ True;
        False ↦ written
      };
    True ↦
      match is_delimiter how end {
        True ↦ written;
        False ↦
          match is_same end 10 {
            True ↦ True;
            False ↦ bool_not written
          }
      }
  }

fn closing (chosen : Int → Bool) (rule : Rule) (place : Place) : List UInt8 =
  match rule {
    MkRule how joiner end ↦
      match place {
        AtOctet count _ ↦
          match eq_int count 0 {
            True ↦ Nil UInt8;
            False ↦ Cons UInt8 end (Nil UInt8)
          };
        FirstField held ↦
          match held {
            Nil ↦ Nil UInt8;
            Cons _ _ ↦ undelimited how end held
          };
        Between number written ↦
          list_append
            UInt8
            (match is_delimiter how end {
              True ↦ Nil UInt8;
              False ↦
                match bool_and written (chosen (add_int number 1)) {
                  True ↦ joiner;
                  False ↦ Nil UInt8
                }
            })
            (match eq_int number 1 {
              False ↦ Cons UInt8 end (Nil UInt8);
              True ↦
                match is_ended_after_first how end written {
                  True ↦ Cons UInt8 end (Nil UInt8);
                  False ↦ Nil UInt8
                }
            });
        InField _ _ _ ↦ Cons UInt8 end (Nil UInt8)
      }
  }
```

## Where the reads split does not show

`reads_do_not_show` is about any number of reads. The tool cuts chunk by chunk,
hands the place from one chunk to the next, and closes the last line at the end.
That writes the octets that one pass over the whole input and its closing give.
So two ways to split the same input write the same. It holds for every option and
from every place, because nothing is asked of `chosen`, `starts` and the rule.

```ken
fn written (passed : Passed) : List UInt8 =
  match passed {
    MkPassed octets _ ↦ octets
  }

fn left (passed : Passed) : Place =
  match passed {
    MkPassed _ place ↦ place
  }

-- What the chunks and the end of the input give in turn.
fn written_by_chunks
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (place : Place)
      (chunks : List (List UInt8))
    : List UInt8 =
  match chunks {
    Nil ↦ closing chosen rule place;
    Cons chunk later ↦
      list_append
        UInt8
        (written (pass chosen starts rule place chunk))
        (written_by_chunks
          chosen
          starts
          rule
          (left (pass chosen starts rule place chunk))
          later)
  }

fn all_of (chunks : List (List UInt8)) : List UInt8 =
  match chunks {
    Nil ↦ Nil UInt8;
    Cons chunk later ↦ list_append UInt8 chunk (all_of later)
  }

fn with_closing (chosen : Int → Bool) (rule : Rule) (passed : Passed) : List UInt8 =
  match passed {
    MkPassed octets place ↦ list_append UInt8 octets (closing chosen rule place)
  }

-- What a second text adds.
fn then_pass
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (passed : Passed)
      (text : List UInt8)
    : Passed =
  match passed {
    MkPassed octets place ↦ after octets (pass chosen starts rule place text)
  }

theorem reads_do_not_show
      (chosen : Int → Bool) (starts : Int → Bool) (rule : Rule) (chunks : List (List UInt8))
    : (place : Place)
      → Equal
        (List UInt8)
        (written_by_chunks chosen starts rule place chunks)
        (with_closing chosen rule (pass chosen starts rule place (all_of chunks))) =
  match chunks {
    Nil ↦ λplace. Refl;
    Cons chunk later ↦
      λplace.
        trans
          (List UInt8)
          (list_append
            UInt8
            (written (pass chosen starts rule place chunk))
            (written_by_chunks
              chosen
              starts
              rule
              (left (pass chosen starts rule place chunk))
              later))
          (with_closing
            chosen
            rule
            (then_pass chosen starts rule (pass chosen starts rule place chunk) (all_of later)))
          (with_closing
            chosen
            rule
            (pass chosen starts rule place (list_append UInt8 chunk (all_of later))))
          (chunk_then_rest
            chosen
            starts
            rule
            later
            (reads_do_not_show chosen starts rule later)
            (pass chosen starts rule place chunk))
          (cong
            Passed
            (List UInt8)
            (then_pass chosen starts rule (pass chosen starts rule place chunk) (all_of later))
            (pass chosen starts rule place (list_append UInt8 chunk (all_of later)))
            (with_closing chosen rule)
            (two_passes chosen starts rule chunk (all_of later) place))
  }

theorem chunk_then_rest
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (later : List (List UInt8))
      (rest : (place : Place)
        → Equal
        (List UInt8)
        (written_by_chunks chosen starts rule place later)
        (with_closing chosen rule (pass chosen starts rule place (all_of later))))
      (passed : Passed)
    : Equal
        (List UInt8)
        (list_append
          UInt8
          (written passed)
          (written_by_chunks chosen starts rule (left passed) later))
        (with_closing chosen rule (then_pass chosen starts rule passed (all_of later))) =
  match passed {
    MkPassed octets place ↦
      trans
        (List UInt8)
        (list_append UInt8 octets (written_by_chunks chosen starts rule place later))
        (list_append
          UInt8
          octets
          (with_closing chosen rule (pass chosen starts rule place (all_of later))))
        (with_closing chosen rule (after octets (pass chosen starts rule place (all_of later))))
        (cong
          (List UInt8)
          (List UInt8)
          (written_by_chunks chosen starts rule place later)
          (with_closing chosen rule (pass chosen starts rule place (all_of later)))
          (list_append UInt8 octets)
          (rest place))
        (closing_after chosen rule octets (pass chosen starts rule place (all_of later)))
  }

theorem closing_after
      (chosen : Int → Bool) (rule : Rule) (octets : List UInt8) (passed : Passed)
    : Equal
        (List UInt8)
        (list_append UInt8 octets (with_closing chosen rule passed))
        (with_closing chosen rule (after octets passed)) =
  match passed {
    MkPassed more place ↦
      sym
        (List UInt8)
        (list_append UInt8 (list_append UInt8 octets more) (closing chosen rule place))
        (list_append UInt8 octets (list_append UInt8 more (closing chosen rule place)))
        ((proof assoc for list_append) UInt8 octets more (closing chosen rule place))
  }

theorem two_passes
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (a : List UInt8)
      (b : List UInt8)
    : (place : Place)
      → Equal Passed
        (then_pass chosen starts rule (pass chosen starts rule place a) b)
        (pass chosen starts rule place (list_append UInt8 a b)) =
  match a {
    Nil ↦ λplace. after_nothing (pass chosen starts rule place b);
    Cons octet rest ↦
      λplace.
        after_octet
          chosen
          starts
          rule
          rest
          b
          (two_passes chosen starts rule rest b)
          (pass_octet chosen starts rule place octet)
  }

theorem after_nothing (passed : Passed) : Equal Passed (after (Nil UInt8) passed) passed =
  match passed {
    MkPassed _ _ ↦ Refl
  }

theorem after_octet
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (rest : List UInt8)
      (b : List UInt8)
      (later : (place : Place)
        → Equal
        Passed
        (then_pass chosen starts rule (pass chosen starts rule place rest) b)
        (pass chosen starts rule place (list_append UInt8 rest b)))
      (passed : Passed)
    : Equal Passed
        (then_pass chosen starts rule (pass_on chosen starts rule passed rest) b)
        (pass_on chosen starts rule passed (list_append UInt8 rest b)) =
  match passed {
    MkPassed octets place ↦
      match octets {
        Nil ↦ later place;
        Cons first others ↦
          trans
            Passed
            (then_pass
              chosen
              starts
              rule
              (after (Cons UInt8 first others) (pass chosen starts rule place rest))
              b)
            (after
              (Cons UInt8 first others)
              (then_pass chosen starts rule (pass chosen starts rule place rest) b))
            (after
              (Cons UInt8 first others)
              (pass chosen starts rule place (list_append UInt8 rest b)))
            (pass_after
              chosen
              starts
              rule
              b
              (Cons UInt8 first others)
              (pass chosen starts rule place rest))
            (cong
              Passed
              Passed
              (then_pass chosen starts rule (pass chosen starts rule place rest) b)
              (pass chosen starts rule place (list_append UInt8 rest b))
              (after (Cons UInt8 first others))
              (later place))
      }
  }

theorem pass_after
      (chosen : Int → Bool)
      (starts : Int → Bool)
      (rule : Rule)
      (b : List UInt8)
      (octets : List UInt8)
      (passed : Passed)
    : Equal Passed
        (then_pass chosen starts rule (after octets passed) b)
        (after octets (then_pass chosen starts rule passed b)) =
  match passed {
    MkPassed more place ↦ after_twice octets more (pass chosen starts rule place b)
  }

theorem after_twice
      (octets : List UInt8) (more : List UInt8) (passed : Passed)
    : Equal Passed
        (after (list_append UInt8 octets more) passed)
        (after octets (after more passed)) =
  match passed {
    MkPassed last place ↦
      cong
        (List UInt8)
        Passed
        (list_append UInt8 (list_append UInt8 octets more) last)
        (list_append UInt8 octets (list_append UInt8 more last))
        (λall. MkPassed all place)
        ((proof assoc for list_append) UInt8 octets more last)
  }
```

## Only the named positions count

`whole_output` is what the tool writes for an input that arrives in these chunks.
Two lists that name the same positions write the same, by fields and by octets.
If octets have a text between the parts, the two lists must also agree on which
neighbours lie in one range, because GNU keeps `1-2,3-4` and `1-4` apart there.

`order_does_not_count` exchanges two neighbours anywhere in a list, with every
option. Such steps lead from a list to every other order of it.
`number_does_not_count` is about a range that comes twice.

```ken
fn whole_output (plan : Plan) (chunks : List (List UInt8)) : List UInt8 =
  match plan {
    MkPlan ranges complement rule ↦
      match rule {
        MkRule how _ _ ↦
          written_by_chunks
            (is_chosen complement ranges)
            (starts_part how complement ranges)
            rule
            (at_start rule)
            chunks
      }
  }

theorem only_named_positions_count
      (a : List Range)
      (b : List Range)
      (complement : Bool)
      (how : How)
      (joiner : List UInt8)
      (end : UInt8)
      (chunks : List (List UInt8))
      (same : (place : Int) → Equal Bool (is_named a place) (is_named b place))
    : IsTrue (needs_no_runs how)
      → Equal
        (List UInt8)
        (whole_output (MkPlan a complement (MkRule how joiner end)) chunks)
        (whole_output (MkPlan b complement (MkRule how joiner end)) chunks) =
  match how {
    ByOctet ↦
      λ_.
        same_functions
          (MkRule ByOctet joiner end)
          chunks
          (is_chosen complement a)
          (is_chosen complement b)
          (λ_. False)
          (λ_. False)
          (same_choice a b complement same)
          (λ_. Proved);
    ByRun ↦ λno. absurd no;
    ByField delimiter only ↦
      λ_.
        same_functions
          (MkRule (ByField delimiter only) joiner end)
          chunks
          (is_chosen complement a)
          (is_chosen complement b)
          (λ_. False)
          (λ_. False)
          (same_choice a b complement same)
          (λ_. Proved)
  }

fn needs_no_runs (how : How) : Bool =
  match how {
    ByOctet ↦ True;
    ByRun ↦ False;
    ByField _ _ ↦ True
  }

theorem same_positions_and_runs_count
      (a : List Range)
      (b : List Range)
      (complement : Bool)
      (how : How)
      (joiner : List UInt8)
      (end : UInt8)
      (chunks : List (List UInt8))
      (same : (place : Int) → Equal Bool (is_named a place) (is_named b place))
      (runs : (place : Int) → Equal Bool (is_joined a place) (is_joined b place))
    : Equal
        (List UInt8)
        (whole_output (MkPlan a complement (MkRule how joiner end)) chunks)
        (whole_output (MkPlan b complement (MkRule how joiner end)) chunks) =
  same_functions
    (MkRule how joiner end)
    chunks
    (is_chosen complement a)
    (is_chosen complement b)
    (starts_part how complement a)
    (starts_part how complement b)
    (same_choice a b complement same)
    (same_starts a b complement how same runs)

theorem same_functions
      (rule : Rule)
      (chunks : List (List UInt8))
      (chosen_a : Int → Bool)
      (chosen_b : Int → Bool)
      (starts_a : Int → Bool)
      (starts_b : Int → Bool)
      (chosen_same : (place : Int) → Equal Bool (chosen_a place) (chosen_b place))
      (starts_same : (place : Int) → Equal Bool (starts_a place) (starts_b place))
    : Equal
        (List UInt8)
        (written_by_chunks chosen_a starts_a rule (at_start rule) chunks)
        (written_by_chunks chosen_b starts_b rule (at_start rule) chunks) =
  trans
    (List UInt8)
    (written_by_chunks chosen_a starts_a rule (at_start rule) chunks)
    (written_by_chunks chosen_b starts_a rule (at_start rule) chunks)
    (written_by_chunks chosen_b starts_b rule (at_start rule) chunks)
    (cong
      (Int → Bool)
      (List UInt8)
      chosen_a
      chosen_b
      (λchosen. written_by_chunks chosen starts_a rule (at_start rule) chunks)
      chosen_same)
    (cong
      (Int → Bool)
      (List UInt8)
      starts_a
      starts_b
      (λstarts. written_by_chunks chosen_b starts rule (at_start rule) chunks)
      starts_same)

theorem same_choice
      (a : List Range)
      (b : List Range)
      (complement : Bool)
      (same : (place : Int) → Equal Bool (is_named a place) (is_named b place))
      (place : Int)
    : Equal Bool (is_chosen complement a place) (is_chosen complement b place) =
  cong Bool Bool (is_named a place) (is_named b place) (turned complement) (same place)

theorem same_starts
      (a : List Range)
      (b : List Range)
      (complement : Bool)
      (how : How)
      (same : (place : Int) → Equal Bool (is_named a place) (is_named b place))
      (runs : (place : Int) → Equal Bool (is_joined a place) (is_joined b place))
      (place : Int)
    : Equal Bool (starts_part how complement a place) (starts_part how complement b place) =
  match how {
    ByOctet ↦ Proved;
    ByRun ↦
      match complement {
        True ↦ same (sub_int place 1);
        False ↦ cong Bool Bool (is_joined a place) (is_joined b place) bool_not (runs place)
      };
    ByField _ _ ↦ Proved
  }

theorem order_does_not_count
      (front : List Range)
      (first : Range)
      (second : Range)
      (rest : List Range)
      (complement : Bool)
      (how : How)
      (joiner : List UInt8)
      (end : UInt8)
      (chunks : List (List UInt8))
    : Equal
        (List UInt8)
        (whole_output
          (MkPlan
            (list_append Range front (Cons Range first (Cons Range second rest)))
            complement
            (MkRule how joiner end))
          chunks)
        (whole_output
          (MkPlan
            (list_append Range front (Cons Range second (Cons Range first rest)))
            complement
            (MkRule how joiner end))
          chunks) =
  same_positions_and_runs_count
    (list_append Range front (Cons Range first (Cons Range second rest)))
    (list_append Range front (Cons Range second (Cons Range first rest)))
    complement
    how
    joiner
    end
    chunks
    (λplace. exchanged (holds place) first second rest front)
    (λplace. exchanged (holds_both place) first second rest front)

theorem number_does_not_count
      (range : Range)
      (rest : List Range)
      (complement : Bool)
      (how : How)
      (joiner : List UInt8)
      (end : UInt8)
      (chunks : List (List UInt8))
    : Equal
        (List UInt8)
        (whole_output
          (MkPlan (Cons Range range (Cons Range range rest)) complement (MkRule how joiner end))
          chunks)
        (whole_output
          (MkPlan (Cons Range range rest) complement (MkRule how joiner end))
          chunks) =
  same_positions_and_runs_count
    (Cons Range range (Cons Range range rest))
    (Cons Range range rest)
    complement
    how
    joiner
    end
    chunks
    (λplace. or_repeats (holds place range) (is_named rest place))
    (λplace. or_repeats (holds_both place range) (is_joined rest place))

theorem exchanged
      (test : Range → Bool)
      (first : Range)
      (second : Range)
      (rest : List Range)
      (front : List Range)
    : Equal Bool
        (some_range test (list_append Range front (Cons Range first (Cons Range second rest))))
        (some_range
          test
          (list_append Range front (Cons Range second (Cons Range first rest)))) =
  match front {
    Nil ↦ or_swaps (test first) (test second) (some_range test rest);
    Cons range others ↦
      cong
        Bool
        Bool
        (some_range test (list_append Range others (Cons Range first (Cons Range second rest))))
        (some_range test (list_append Range others (Cons Range second (Cons Range first rest))))
        (bool_or (test range))
        (exchanged test first second rest others)
  }

theorem or_swaps
      (a : Bool) (b : Bool) (c : Bool)
    : Equal Bool (bool_or a (bool_or b c)) (bool_or b (bool_or a c)) =
  match a {
    True ↦
      match b {
        True ↦ Proved;
        False ↦ Proved
      };
    False ↦
      match b {
        True ↦ Proved;
        False ↦ Refl
      }
  }

theorem or_repeats (a : Bool) (b : Bool) : Equal Bool (bool_or a (bool_or a b)) (bool_or a b) =
  match a {
    True ↦ Proved;
    False ↦ Refl
  }
```

## The operands in turn

A FILE that cannot be opened or read is reported, and the run goes on with the
next. If a read fails later, the line that was begun is ended first, and the
message comes after it. Each FILE starts a new line, and with it a new input for
`-d $'\n'`.

```ken
-- Whether every operand was fine, and the record of standard output.
data Progress = MkProgress Bool Output

-- One buffer serves every file.
proc cut_buffered
      (cap : Cap APartial) (job : Job)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match job {
    MkJob plan names ↦
      host_bind
        APartial
        (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
        ExitCode
        (withBuffer
          APartial
          ExitCode
          ExitCode
          chunk_capacity
          (λbuffer.
            resource_as_error
              APartial
              ExitCode
              (cut_each cap plan buffer (MkProgress True nothing_written) names)))
        (λdone.
          match done {
            Err e ↦ complain (resource_reason e);
            Ok bracket ↦
              match resource_bracket_end ExitCode bracket {
                ResourceReleased code ↦ host_pure APartial ExitCode code;
                ResourceUnreleased _ e ↦ complain (resource_reason e);
                ResourceNoValue e ↦ complain (resource_reason e)
              }
          })
  }

proc cut_each
      (cap : Cap APartial)
      (plan : Plan)
      (buffer : BufferHandle)
      (progress : Progress)
      (names : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match names {
    Nil ↦
      match progress {
        MkProgress fine output ↦ finish fine output
      };
    Cons name rest ↦
      host_bind
        APartial
        Went
        ExitCode
        (cut_operand cap plan buffer progress name)
        (λwent.
          match went {
            Halted halt ↦ give_up halt;
            GoneOn next ↦ cut_each cap plan buffer next rest
          })
  }

data Went = GoneOn Progress | Halted Halt

proc cut_operand
      (cap : Cap APartial)
      (plan : Plan)
      (buffer : BufferHandle)
      (progress : Progress)
      (name : Bytes)
    : HostIO APartial Went
    visits [FS, Console] =
  match name {
    b"-" ↦ cut_source plan (λ_. readStdinChunk APartial) name progress;
    b"" ↦ failed name (io_error_text IOError.NotFound) progress;
    _ ↦
      host_bind
        APartial
        (Result FileError (ResourceBracketResult Went Went))
        Went
        (withResource
          APartial
          Went
          Went
          cap
          name
          ResourceOpenMode.ResourceRead
          (λfile.
            resource_as_error
              APartial
              Went
              (cut_source
                plan
                (λoffset. readFileChunk APartial file buffer offset)
                name
                progress)))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦ failed name (io_error_text cause) progress;
            Ok bracket ↦
              match resource_bracket_end Went bracket {
                ResourceReleased went ↦ host_pure APartial Went went;
                ResourceUnreleased went e ↦ not_closed name e went;
                ResourceNoValue e ↦ not_closed name e (GoneOn progress)
              }
          })
  }

-- Failing to close a file is reported as failing to read it.
proc not_closed
      (name : Bytes) (e : ResourceError) (went : Went)
    : HostIO APartial Went
    visits [Console] =
  match went {
    Halted halt ↦ host_pure APartial Went (Halted halt);
    GoneOn progress ↦ failed name (resource_reason e) progress
  }

proc cut_source
      (plan : Plan) (source : Source) (name : Bytes) (progress : Progress)
    : HostIO APartial Went
    visits [FS, Console] =
  match progress {
    MkProgress fine output ↦
      host_bind
        APartial
        Copied
        Went
        (copy plan source (MkCopying (first_place plan) 0 output))
        (λcopied.
          match copied {
            CopyHalted halt ↦ host_pure APartial Went (Halted halt);
            MkCopied last problem ↦
              match problem {
                None ↦ host_pure APartial Went (GoneOn (MkProgress fine last));
                Some why ↦ failed name why (MkProgress fine last)
              }
          })
  }

proc failed
      (name : Bytes) (why : Bytes) (progress : Progress)
    : HostIO APartial Went
    visits [Console] =
  match progress {
    MkProgress _ output ↦
      host_bind
        APartial
        (Result IOError Unit)
        Went
        (report (around (shell_escape_bytes name) b": " why))
        (λ_. host_pure APartial Went (GoneOn (MkProgress False (with_message output))))
  }
```

## Reading

A chunk is at most 4096 octets. What it gives is written before the next is read.
`copy` is `repeat_turns` from `Capability.System.IO`, with its bound of 2^54 reads.
A `withResource` or `withBuffer` whose release fails keeps the body's error but not
its value, so every body here returns its result with `resource_as_error`.

```ken
const chunk_capacity : Int = 4096

-- Reads the chunk at an offset, which standard input ignores.
const Source : Type = Int → HostIO APartial InputChunk

-- Where the last chunk ended, the offset of the next read, and the record of standard output.
data Copying = MkCopying Place Int Output

-- The record of standard output, and why a read failed. Or standard output ended the run.
data Copied = MkCopied Output (Option Bytes) | CopyHalted Halt

fn first_place (plan : Plan) : Place =
  match plan {
    MkPlan _ _ rule ↦ at_start rule
  }

-- What to write of a chunk, and where it ends.
data Selected = MkSelected Bytes Place

fn cut_chunk (plan : Plan) (place : Place) (chunk : Bytes) : Selected =
  match plan {
    MkPlan ranges complement rule ↦
      match rule {
        MkRule how _ _ ↦
          match pass
            (is_chosen complement ranges)
            (starts_part how complement ranges)
            rule place
            (bytes_to_list chunk) {
            MkPassed octets next ↦ MkSelected (list_to_bytes octets) next
          }
      }
  }

fn cut_end (plan : Plan) (place : Place) : Bytes =
  match plan {
    MkPlan ranges complement rule ↦
      list_to_bytes (closing (is_chosen complement ranges) rule place)
  }

proc copy
      (plan : Plan) (source : Source) (copying : Copying)
    : HostIO APartial Copied
    visits [FS, Console] =
  host_bind
    APartial
    (Turn Copying Copied)
    Copied
    (repeat_turns APartial Copying Copied (copy_turn plan source) loop_doublings copying)
    (λturn.
      host_pure
        APartial
        Copied
        (match turn {
          Done copied ↦ copied;
          Again reached ↦ too_long reached
        }))

proc copy_turn
      (plan : Plan) (source : Source) (copying : Copying)
    : HostIO APartial (Turn Copying Copied)
    visits [FS, Console] =
  match copying {
    MkCopying place offset output ↦
      host_bind
        APartial
        InputChunk
        (Turn Copying Copied)
        (source offset)
        (λobserved.
          match observed {
            InputEnd ↦ copy_end (cut_end plan place) output (None Bytes);
            InputFailed e ↦
              copy_end (cut_end plan place) output (Some Bytes (resource_reason e));
            InputOctets chunk ↦
              match cut_chunk plan place chunk {
                MkSelected text next ↦
                  host_bind
                    APartial
                    (Result Halt Output)
                    (Turn Copying Copied)
                    (put text output)
                    (λsent.
                      host_pure
                        APartial
                        (Turn Copying Copied)
                        (match sent {
                          Err halt ↦ Done Copying Copied (CopyHalted halt);
                          Ok last ↦
                            Again
                              Copying
                              Copied
                              (MkCopying next (add_int offset (bytes_length chunk)) last)
                        }))
              }
          })
  }

proc copy_end
      (text : Bytes) (output : Output) (problem : Option Bytes)
    : HostIO APartial (Turn Copying Copied)
    visits [Console] =
  host_bind
    APartial
    (Result Halt Output)
    (Turn Copying Copied)
    (put text output)
    (λsent.
      host_pure
        APartial
        (Turn Copying Copied)
        (Done
          Copying
          Copied
          (match sent {
            Err halt ↦ CopyHalted halt;
            Ok last ↦ MkCopied last problem
          })))

fn too_long (reached : Copying) : Copied =
  match reached {
    MkCopying _ _ output ↦ MkCopied output (Some Bytes b"File too large")
  }
```

## Output and messages

Text that standard output refuses is recorded as in
`Capability.System.ErrorText`, and the run goes on. The end of the run reports
the loss as `cut: write error`, with the reason unless a message came after the
last lost text.

GNU collects its output in 4096 octets. When more than that is lost at once, it
reports the loss and ends the run there. So the record also counts the octets
since the last message. If the reader of a pipe has gone, the run ends at once and
nothing is printed.

```ken
-- The octets written since the last message, and what was lost.
data Output = MkOutput Int LostOutput

const nothing_written : Output = MkOutput 0 NoneLost

-- Why standard output ends the run.
data Halt = ReaderGone | Refused IOError

proc put
      (text : Bytes) (output : Output)
    : HostIO APartial (Result Halt Output)
    visits [Console] =
  match text {
    b"" ↦ host_pure APartial (Result Halt Output) (Ok Halt Output output);
    _ ↦
      host_bind
        APartial
        (Result IOError Unit)
        (Result Halt Output)
        (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λsent.
          host_pure
            APartial
            (Result Halt Output)
            (match output {
              MkOutput before lost ↦
                recorded (add_int before (bytes_length text)) sent (after_write sent lost)
            }))
  }

fn recorded
      (total : Int) (sent : Result IOError Unit) (lost : LostOutput)
    : Result Halt Output =
  match sent {
    Ok _ ↦ Ok Halt Output (MkOutput total lost);
    Err cause ↦
      match is_broken_pipe cause {
        True ↦ Err Halt Output ReaderGone;
        False ↦
          match leq_int total 4096 {
            True ↦ Ok Halt Output (MkOutput total lost);
            False ↦ Err Halt Output (Refused cause)
          }
      }
  }

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno 32
  }

fn with_message (output : Output) : Output =
  match output {
    MkOutput _ lost ↦ MkOutput 0 (after_message lost)
  }

proc finish (fine : Bool) (output : Output) : HostIO APartial ExitCode visits [Console] =
  match output {
    MkOutput _ lost ↦
      match write_error_text lost {
        Some problem ↦ complain problem;
        None ↦
          host_pure
            APartial
            ExitCode
            (match fine {
              True ↦ ExitCode.Success;
              False ↦ ExitCode.Failure 1
            })
      }
  }

proc give_up (halt : Halt) : HostIO APartial ExitCode visits [Console] =
  match halt {
    ReaderGone ↦ host_pure APartial ExitCode (ExitCode.Failure 1);
    Refused cause ↦ complain (bytes_concat b"write error: " (io_error_text cause))
  }

proc finish_early (ending : Ending) : HostIO APartial ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        APartial
        (Result Halt Output)
        ExitCode
        (put text nothing_written)
        (λsent.
          match sent {
            Err halt ↦ give_up halt;
            Ok output ↦ finish True output
          })
  }

-- Writes `cut: ` and the message to stderr.
proc report (message : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"cut: " message b"\n"))

-- Reports the message and exits with 1, whether or not it could be written.
proc complain (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (after_it : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after_it)
```

## Exit codes

- **0:** Every operand was read and all its parts were written, or `--help` or
  `--version` was printed.
- **1:** An option or LIST was refused, an operand could not be opened or read, or
  standard output refused a write.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. All but the last have test rows:

- **`--help` and `--version`** print this tool's own text.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leads out of that directory fail with
  `Capability denied`. GNU follows them.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **A named pipe** prints `p: Illegal seek`, because a file is read at an offset.
  GNU reads it. Standard input may be a pipe.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.
- **Sizes out of reach.** After `2^54` reads the tool prints `File too large` and
  exits 1. No file is that long, since a full read has 4096 octets. A pipe can
  give one octet at a time, and then a read takes about 0.1 s, so the end is more
  than 50 million years away. That is why this one has no row.

## Time and memory

One run each with a debug build of `ken`, on a busy machine, of lines of 16 octets
with one tab. The time is processor time, and about 12 s of each run is checking
the program. Every output equalled GNU's.

| Run | Input | Time | Peak memory |
|---|---|---|---|
| `-b1` | 64 KiB | 56 s | 88 MiB |
| `-b1` | 256 KiB | 184 s | 88 MiB |
| `-b1-` | 64 KiB | 61 s | 95 MiB |
| `-f2` | 64 KiB | 61 s | 92 MiB |
| `-f 18446744073709551614-` | 64 KiB | 54 s | 88 MiB |
| `-b` with 100 numbers | 16 KiB | 65 s | 91 MiB |

An octet costs about 0.7 ms, however large the numbers in LIST are. Under `-b`
and `-c` each range of LIST adds about 0.03 ms for each octet that no earlier range
holds, and under `-f` it does so once for each field.

The peak is that of the checking. After its first read, a run with `-b1` holds at
most 5.0 MiB more on 64 KiB and 5.1 MiB more on 256 KiB. So 192 KiB more input takes
0.1 MiB more memory. That is the reading loop's: `repeat_turns` keeps one old state
for each doubling that is not finished, so the growth is with the logarithm of the
number of reads.

The test compares 24 KiB with 80 KiB, because a run on 256 KiB comes too near the
time that a test may take. Its limit is the 56 KiB of input that are added. There
`-b1` and `-sf1` each take 41 KB more. A tool that keeps what it has read goes over
that limit.

The native program that the debug build makes needs 2.5 s and 33 MiB for `-b1` on
1 MiB, and 20 s and 40 MiB on 8 MiB. It keeps about 4 KiB for each read, also when
nothing is printed. The tool holds no more than here, so that is the runtime's.

## Authoring findings

- **The laws of `Data.Text.Lines` do not serve here.** Its `fields` takes a
  predicate on `Nat` and a whole line. A position up to 2^64 - 2 cannot be a `Nat`
  that is built, and a tool that prints as it reads has no whole line. Its text also
  ends lines at an LF only. So `pass` is written here, for `Int` and any end of a
  line. No law of that package had to change.
- **No arithmetic on `Int` can be proved.** The catalog has the order laws of
  `Int` and none for `add_int`. A tool that sorts LIST and drops each range that the
  line has passed would ask one range for each octet. Its proof needs that the next
  position is larger than the last. So each octet asks the whole list.
- **Pointwise equality is enough for equal functions.** `same_functions` gives its
  hypotheses to `cong` as equalities of functions, and the checker takes them. This
  is why `pass` has `chosen` and `starts` as parameters.
- **A constructor called `Pair`** is refused as ambiguous where it is used, because
  the prelude has a `Pair`. The declaration itself is taken without a word.
- **The tool builds natively,** in 7 minutes with a debug build of `ken` on a busy
  machine. That program equals GNU in all 662 recorded rows and in 1232 random
  command lines on random input. The test's rows run it under `ken run` only.
- **Copied code.** The option loop, the proof about the reads and the record of
  output follow `examples/head`. No catalog package holds an option parser.
