# `tail`: write the last part of files

`tail [OPTION]... [FILE]...` writes the last 10 lines of each FILE, as GNU `tail`
9.7 does with `LC_ALL=C`. With more than one FILE, a header with its name comes
before each. With no FILE, or where FILE is `-`, it reads standard input. Run it
from the directory that holds the files:

```sh
ken run examples/tail/tail.ken.md -- [OPTION]... [FILE]...
```

| Option | Effect |
|---|---|
| `-n N`, `--lines=N` | write the last N lines; with `+N`, from line N on |
| `-c N`, `--bytes=N` | write the last N octets; with `+N`, from octet N on |
| `-q`, `--quiet`, `--silent` | write no headers |
| `-v`, `--verbose` | write a header also for one FILE |
| `-z`, `--zero-terminated` | lines end in NUL instead of LF |
| `--retry`, `--pid=PID` | print a warning, because they only matter when following |
| `-s N`, `--max-unchanged-stats=N` | check N and ignore it, for the same reason |
| `-f`, `-F`, `--follow[=HOW]` | refused: this tool does not follow a file yet |
| `--help`, `--version` | print this tool's text and exit |

A line keeps its end, and text after the last end is a line too. N can be of any
size, and a large N costs no more than a small one that asks for the same text.
A large file is [read from its end](#reading). What is written [does not depend on
how the input arrives in pieces](#where-the-reads-split-does-not-show), and that is
proved here.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [The old form](#the-old-form)
4. [Long options](#long-options)
5. [Numbers](#numbers)
6. [Before the first file](#before-the-first-file)
7. [The last items](#the-last-items)
8. [Where the reads split does not show](#where-the-reads-split-does-not-show)
9. [From an item on](#from-an-item-on)
10. [The operands in turn](#the-operands-in-turn)
11. [Reading](#reading)
12. [Output and messages](#output-and-messages)
13. [Exit codes](#exit-codes)
14. [Divergences from GNU](#divergences-from-gnu)
15. [Time and memory](#time-and-memory)
16. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial FollowWithinScope`: it
can read files under the working directory and cannot write them, and it follows
a symbolic link that stays under that directory.

If `POSIXLY_CORRECT` is in the environment, even empty, the first operand ends the
options. If `_POSIX2_VERSION` is a number from 200112 to 200808, a first argument
`+N` is a file name.

```ken
program capabilities FS APartial FollowWithinScope

import Capability.Console.Text (write)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow)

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
    readAt,
    readFileChunk,
    readStdinChunk,
    repeat_turns,
    spanBytes)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resourceMetadata,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, list_append)

import Data.Filesystem.Metadata (metadata_kind, metadata_size)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_arguments (rules_of env) argv {
            Err ending ↦ finish_early ending;
            Ok settings ↦ tail_settled cap settings
          }
      }
  }

-- Whether an operand ends the options, and whether a first `+N` is a number.
data Rules = MkRules Bool Bool

fn rules_of (env : List (Prod Bytes Bytes)) : Rules =
  MkRules
    (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
    (match environment_value b"_POSIX2_VERSION" env {
      None ↦ True;
      Some text ↦
        match whole_number text {
          None ↦ True;
          Some version ↦ bool_or (leq_int version 200111) (leq_int 200809 version)
        }
    })
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-n`, `-c`
and `-s` take the rest of theirs as the value, or else the next argument, so
`-qn2` is `-q -n 2`. The arguments are read in order. The first `--help`,
`--version` or refused option ends the reading, before any file is opened.

The last of `-n` and `-c` counts, and so does the last of `-q` and `-v`, and of
`-f`, `-F` and `--follow`.

```ken
-- What N counts.
data Counted = Lines | Octets

-- Which part to write: from the item with this number on, or the last so many.
data Amount = FromStart Int | FromEnd Int

data Headers = IfSeveral | Never | Always

data FollowWay = ByDescriptor | ByName

-- How to follow, and whether --retry and --pid were given.
data Follow = MkFollow (Option FollowWay) Bool Bool

-- What N counts, which part to write, the headers, the octet that ends a line,
-- the options for following, and the operands, newest first.
data Settings = MkSettings Counted Amount Headers UInt8 Follow (List Bytes)

const no_settings : Settings =
  MkSettings Lines (FromEnd 10) IfSeveral 10 (MkFollow (None FollowWay) False False) (Nil Bytes)

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

-- The options that take a value.
data Valued = AmountOf Counted | SecondsOf | PidOf | StatsOf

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
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options posix settings rest;
            WantsValue valued settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings (Refusal missing);
                Cons value more ↦
                  match with_value valued settings value {
                    Err ending ↦ Err Ending Settings ending;
                    Ok changed ↦ read_options posix changed more
                  }
              }
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options posix settings rest;
            WantsValue valued settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings (Refusal missing);
                Cons value more ↦
                  match with_value valued settings value {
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

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        70 ↦ read_letters (with_retry (with_follow ByName seen)) more;
        99 ↦ letter_value (AmountOf Octets) seen letter more;
        102 ↦ read_letters (with_follow ByDescriptor seen) more;
        110 ↦ letter_value (AmountOf Lines) seen letter more;
        113 ↦ read_letters (with_headers Never seen) more;
        115 ↦ letter_value SecondsOf seen letter more;
        118 ↦ read_letters (with_headers Always seen) more;
        122 ↦ read_letters (with_nul seen) more;
        _ ↦
          match is_digit letter {
            True ↦
              Stop
                (Refusal
                  (bytes_concat b"option used in invalid context -- " (one_octet letter)));
            False ↦ Stop (misuse (around b"invalid option -- '" (one_octet letter) b"'"))
          }
      }
  }

fn letter_value
      (valued : Valued) (seen : Settings) (letter : UInt8) (value : List UInt8)
    : Step =
  match value {
    Nil ↦
      WantsValue
        valued
        seen
        (with_hint (around b"option requires an argument -- '" (one_octet letter) b"'"));
    Cons _ _ ↦ after_value (with_value valued seen (list_to_bytes value))
  }

fn after_value (read : Result Ending Settings) : Step =
  match read {
    Err ending ↦ Stop ending;
    Ok settings ↦ Continue settings
  }

fn with_value (valued : Valued) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match valued {
    AmountOf counted ↦
      match parse_amount value {
        GoodAmount amount ↦ Ok Ending Settings (with_amount counted amount seen);
        NoAmount shown ↦
          invalid
            (match counted {
              Lines ↦ b"number of lines";
              Octets ↦ b"number of bytes"
            })
            shown
            b""
      };
    SecondsOf ↦
      match is_seconds value {
        True ↦ Ok Ending Settings seen;
        False ↦ invalid b"number of seconds" value b""
      };
    PidOf ↦
      match whole_number value {
        None ↦ invalid b"PID" value b"";
        Some pid ↦
          match leq_int pid largest_pid {
            True ↦ Ok Ending Settings (with_pid seen);
            False ↦ invalid b"PID" value b": Value too large for defined data type"
          }
      };
    StatsOf ↦
      match whole_number value {
        None ↦ invalid b"maximum number of unchanged stats between opens" value b"";
        Some _ ↦ Ok Ending Settings seen
      }
  }

-- 2^31 - 1.
const largest_pid : Int = 2147483647

fn invalid (what : Bytes) (value : Bytes) (why : Bytes) : Result Ending Settings =
  Err
    Ending
    Settings
    (Refusal
      (bytes_concat
        (around b"invalid " what b": ")
        (bytes_concat (quote_operand_bytes value) why)))

fn with_amount (counted : Counted) (amount : Amount) (seen : Settings) : Settings =
  match seen {
    MkSettings _ _ headers end follow operands ↦
      MkSettings counted amount headers end follow operands
  }

fn with_headers (headers : Headers) (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount _ end follow operands ↦
      MkSettings counted amount headers end follow operands
  }

fn with_nul (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount headers _ follow operands ↦
      MkSettings counted amount headers 0 follow operands
  }

fn with_follow (way : FollowWay) (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount headers end follow operands ↦
      match follow {
        MkFollow _ retry pid ↦
          MkSettings
            counted
            amount
            headers
            end
            (MkFollow (Some FollowWay way) retry pid)
            operands
      }
  }

fn with_retry (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount headers end follow operands ↦
      match follow {
        MkFollow way _ pid ↦
          MkSettings counted amount headers end (MkFollow way True pid) operands
      }
  }

fn with_pid (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount headers end follow operands ↦
      match follow {
        MkFollow way retry _ ↦
          MkSettings counted amount headers end (MkFollow way retry True) operands
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings counted amount headers end follow operands ↦
      MkSettings counted amount headers end follow (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn one_octet (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn misuse (problem : Bytes) : Ending = Refusal (with_hint problem)

fn with_hint (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'tail --help' for more information."
```

## The old form

The first argument may be a `-` or a `+`, a number, `b`, `c` or `l` for what it
counts, and `f` to follow. Each part may be left out: the number is then 10 and
it counts lines, and `b` counts blocks of 512 octets. So `-3` is `-n 3`, `+2c`
is `-c +2` and `-l` is `-n 10`. With `-` this is the last part, and with `+` it
starts there.

This is only read if at most one operand follows, alone or after `--`, and no other
option. Otherwise `+2` is a file name, `-l` is no option, and a digit after `-` is
refused. `-c` alone is the option `-c`. The number and what it comes to must stay
below 2^64.

```ken
fn read_arguments (rules : Rules) (argv : List Bytes) : Result Ending Settings =
  match rules {
    MkRules posix plus_counts ↦
      match old_form plus_counts argv {
        Some read ↦ read;
        None ↦ read_options posix no_settings argv
      }
  }

fn old_form (plus_counts : Bool) (argv : List Bytes) : Option (Result Ending Settings) =
  match argv {
    Nil ↦ None (Result Ending Settings);
    Cons first rest ↦
      match old_operands rest {
        None ↦ None (Result Ending Settings);
        Some operands ↦
          match old_amount plus_counts first {
            NotOld ↦ None (Result Ending Settings);
            BadOld ending ↦ Some (Result Ending Settings) (Err Ending Settings ending);
            OldAmount counted amount follows ↦
              let settings : Settings =
                with_operands (with_amount counted amount no_settings) operands
              in
                Some
                  (Result Ending Settings)
                  (Ok
                    Ending
                    Settings
                    (match follows {
                      False ↦ settings;
                      True ↦ with_follow ByDescriptor settings
                    }))
          }
      }
  }

-- The operands after the first argument, if there is at most one and no option.
fn old_operands (rest : List Bytes) : Option (List Bytes) =
  match rest {
    Nil ↦ Some (List Bytes) rest;
    Cons second more ↦
      match argument_kind second {
        Operand ↦ at_most_one rest;
        EndOfOptions ↦ at_most_one more;
        ShortOptions _ ↦ None (List Bytes);
        LongOption _ ↦ None (List Bytes)
      }
  }

fn at_most_one (operands : List Bytes) : Option (List Bytes) =
  match operands {
    Nil ↦ Some (List Bytes) operands;
    Cons _ more ↦
      match more {
        Nil ↦ Some (List Bytes) operands;
        Cons _ _ ↦ None (List Bytes)
      }
  }

-- What is counted, which part to write, and whether to follow.
data OldRead = NotOld | BadOld Ending | OldAmount Counted Amount Bool

fn old_amount (plus_counts : Bool) (argument : Bytes) : OldRead =
  match argument {
    b"-" ↦ NotOld;
    b"-c" ↦ NotOld;
    _ ↦
      match bytes_to_list argument {
        Nil ↦ NotOld;
        Cons sign text ↦
          match sign {
            43 ↦
              match plus_counts {
                True ↦ old_unit argument (λnumber. FromStart number) (read_digits False 0 text);
                False ↦ NotOld
              };
            45 ↦ old_unit argument (λnumber. FromEnd number) (read_digits False 0 text);
            _ ↦ NotOld
          }
      }
  }

fn old_unit (argument : Bytes) (make : Int → Amount) (digits : Digits) : OldRead =
  match digits {
    MkDigits started number letters ↦
      let count : Int =
        (match started {
          True ↦ number;
          False ↦ 10
        })
      in
        match letters {
          Nil ↦ old_end argument make Lines count 1 letters;
          Cons letter more ↦
            match letter {
              98 ↦ old_end argument make Octets count 512 more;
              99 ↦ old_end argument make Octets count 1 more;
              108 ↦ old_end argument make Lines count 1 more;
              _ ↦ old_end argument make Lines count 1 letters
            }
        }
  }

fn old_end
      (argument : Bytes)
      (make : Int → Amount)
      (counted : Counted)
      (count : Int)
      (scale : Int)
      (letters : List UInt8)
    : OldRead =
  match list_to_bytes letters {
    b"" ↦ old_in_range argument make counted count scale False;
    b"f" ↦ old_in_range argument make counted count scale True;
    _ ↦ NotOld
  }

fn old_in_range
      (argument : Bytes)
      (make : Int → Amount)
      (counted : Counted)
      (count : Int)
      (scale : Int)
      (follows : Bool)
    : OldRead =
  let problem : Bytes =
    bytes_concat b"invalid number: " (quote_operand_bytes argument)
  in
    match leq_int count largest_count {
      False ↦ BadOld (Refusal (bytes_concat problem b": Numerical result out of range"));
      True ↦
        match leq_int (mul_int count scale) largest_count {
          False ↦ BadOld (Refusal problem);
          True ↦ OldAmount counted (make (mul_int count scale)) follows
        }
    }

-- 2^64 - 1.
const largest_count : Int = 18446744073709551615
```

## Long options

A long option may be shortened to any prefix that fits one name only, so `--li`
is `--lines`, and so may the words `descriptor` and `name` after `--follow=`. The
table is in the order in which GNU lists the names when a prefix is ambiguous. GNU
also takes `---disable-inotify` and `---presume-input-pipe`, which its help does not
name. They change nothing that can be seen, so they are taken and ignored here.

```ken
data LongKind =
  LongValue Valued
  | LongFollow
  | LongRetry
  | LongHeaders Headers
  | LongNul
  | LongIgnored
  | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons LongName (MkLongName b"--bytes" (LongValue (AmountOf Octets)))
  (Cons LongName (MkLongName b"--follow" LongFollow)
  (Cons LongName (MkLongName b"--lines" (LongValue (AmountOf Lines)))
  (Cons LongName (MkLongName b"--max-unchanged-stats" (LongValue StatsOf))
  (Cons LongName (MkLongName b"---disable-inotify" LongIgnored)
  (Cons LongName (MkLongName b"--pid" (LongValue PidOf))
  (Cons LongName (MkLongName b"---presume-input-pipe" LongIgnored)
  (Cons LongName (MkLongName b"--quiet" (LongHeaders Never))
  (Cons LongName (MkLongName b"--retry" LongRetry)
  (Cons LongName (MkLongName b"--silent" (LongHeaders Never))
  (Cons LongName (MkLongName b"--sleep-interval" (LongValue SecondsOf))
  (Cons LongName (MkLongName b"--verbose" (LongHeaders Always))
  (Cons LongName (MkLongName b"--zero-terminated" LongNul)
  (Cons LongName (MkLongName b"--help" (LongText help_text))
  (Cons LongName (MkLongName b"--version" (LongText b"tail (Ken examples)\n"))
  (Nil LongName)))))))))))))))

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

fn chosen (seen : Settings) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongValue valued ↦
          match value {
            None ↦
              WantsValue
                valued
                seen
                (with_hint (around b"option '" name b"' requires an argument"));
            Some given ↦ after_value (with_value valued seen given)
          };
        LongFollow ↦
          match value {
            None ↦ Continue (with_follow ByDescriptor seen);
            Some word ↦ follow_word seen word
          };
        LongRetry ↦ without_value name value (Continue (with_retry seen));
        LongHeaders headers ↦ without_value name value (Continue (with_headers headers seen));
        LongNul ↦ without_value name value (Continue (with_nul seen));
        LongIgnored ↦ without_value name value (Continue seen);
        LongText text ↦ without_value name value (Stop (OwnText text))
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

fn follow_word (seen : Settings) (word : Bytes) : Step =
  match word {
    b"" ↦ bad_follow b"ambiguous argument " word;
    _ ↦
      match is_start_of word b"descriptor" {
        True ↦ Continue (with_follow ByDescriptor seen);
        False ↦
          match is_start_of word b"name" {
            True ↦ Continue (with_follow ByName seen);
            False ↦ bad_follow b"invalid argument " word
          }
      }
  }

fn bad_follow (problem : Bytes) (word : Bytes) : Step =
  Stop
    (misuse
      (around
        problem
        (quote_operand_bytes word)
        b" for '--follow'\nValid arguments are:\n  - 'descriptor'\n  - 'name'"))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: tail [OPTION]... [FILE]...\n"
    (Cons
      Bytes
      b"Write the last 10 lines of each FILE, or of standard input for - or no FILE.\n"
    (Cons Bytes b"With more than one FILE, a header with its name comes before each.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -n, --lines=[+]N       write the last N lines; with +, from line N on\n"
    (Cons Bytes b"  -c, --bytes=[+]N       write the last N bytes; with +, from byte N on\n"
    (Cons Bytes b"  -q, --quiet, --silent  write no headers\n"
    (Cons Bytes b"  -v, --verbose          always write headers\n"
    (Cons Bytes b"  -z, --zero-terminated  lines end in NUL, not in a newline\n"
    (Cons Bytes b"      --help             print this text\n"
    (Cons Bytes b"      --version          print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"These follow a file as it grows, which this tool does not do yet:\n"
    (Cons Bytes b"  -f, --follow[=descriptor|name], -F\n"
    (Cons Bytes b"These are read, and matter only when following:\n"
    (Cons Bytes b"  --retry, --pid=PID, -s, --sleep-interval=N, --max-unchanged-stats=N\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"N may end in b (512), K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n"
    (Nil Bytes)))))))))))))))))))
```

## Numbers

The N of `-n` and `-c` is decimal digits, after a `+` to start at item N. A `-`
before it changes nothing. As in GNU, blanks and one `+` may come before the
digits of a number that has no `+` as its first character. N may end in a unit,
and without the `+` a unit with nothing before it means one of it: `b` is 512, a
letter is a power of 1024, also written with `iB`, and a letter with `B` or `D`
is a power of 1000. `K` and `M` may be small.

Numbers are `Int`, which has no largest value.

```ken
-- A number, or what the message for a bad one shows: the text without its `-`.
data ParsedAmount = GoodAmount Amount | NoAmount Bytes

fn parse_amount (text : Bytes) : ParsedAmount =
  match bytes_to_list text {
    Nil ↦ amount_of (λnumber. FromEnd number) text;
    Cons first rest ↦
      match first {
        43 ↦ amount_of (λnumber. FromStart number) text;
        45 ↦ amount_of (λnumber. FromEnd number) (list_to_bytes rest);
        _ ↦ amount_of (λnumber. FromEnd number) text
      }
  }

fn amount_of (make : Int → Amount) (text : Bytes) : ParsedAmount =
  match parse_size text {
    None ↦ NoAmount text;
    Some number ↦ GoodAmount (make number)
  }

-- Whether there was a digit, the number, and what follows it.
data Digits = MkDigits Bool Int (List UInt8)

fn read_digits (started : Bool) (number : Int) (text : List UInt8) : Digits =
  match text {
    Nil ↦ MkDigits started number text;
    Cons octet rest ↦
      match is_digit octet {
        False ↦ MkDigits started number text;
        True ↦
          read_digits True (add_int (mul_int number 10) (sub_int (uint8_to_int octet) 48)) rest
      }
  }

fn is_digit (octet : UInt8) : Bool =
  match leq_int 48 (uint8_to_int octet) {
    False ↦ False;
    True ↦ leq_int (uint8_to_int octet) 57
  }

fn read_number (text : List UInt8) : Digits =
  match text {
    Nil ↦ MkDigits False 0 text;
    Cons first rest ↦
      match first {
        9 ↦ read_number rest;
        10 ↦ read_number rest;
        11 ↦ read_number rest;
        12 ↦ read_number rest;
        13 ↦ read_number rest;
        32 ↦ read_number rest;
        43 ↦ read_digits False 0 rest;
        _ ↦ read_digits False 0 text
      }
  }

-- Digits alone, as for --pid.
fn whole_number (text : Bytes) : Option Int =
  match read_number (bytes_to_list text) {
    MkDigits started number rest ↦
      match started {
        False ↦ None Int;
        True ↦
          match rest {
            Nil ↦ Some Int number;
            Cons _ _ ↦ None Int
          }
      }
  }

fn parse_size (text : Bytes) : Option Int =
  match read_number (bytes_to_list text) {
    MkDigits started number rest ↦
      match started {
        True ↦
          match rest {
            Nil ↦ Some Int number;
            Cons letter more ↦ in_units number letter (list_to_bytes more)
          };
        False ↦
          match bytes_to_list text {
            Nil ↦ None Int;
            Cons letter more ↦ in_units 1 letter (list_to_bytes more)
          }
      }
  }

fn in_units (number : Int) (letter : UInt8) (ending : Bytes) : Option Int =
  match letter {
    98 ↦
      match ending {
        b"" ↦ Some Int (mul_int number 512);
        _ ↦ None Int
      };
    _ ↦
      match ending {
        b"" ↦ scaled number 1024 letter unit_letters;
        b"iB" ↦ scaled number 1024 letter unit_letters;
        b"B" ↦ scaled number 1000 letter unit_letters;
        b"D" ↦ scaled number 1000 letter unit_letters;
        _ ↦ None Int
      }
  }

-- The number times the base, once for each unit up to and with the letter's.
fn scaled (number : Int) (base : Int) (letter : UInt8) (units : List Bytes) : Option Int =
  match units {
    Nil ↦ None Int;
    Cons unit larger ↦
      let product : Int =
        mul_int number base
      in
        match has_octet letter (bytes_to_list unit) {
          True ↦ Some Int product;
          False ↦ scaled product base letter larger
        }
  }

fn has_octet (octet : UInt8) (text : List UInt8) : Bool =
  match text {
    Nil ↦ False;
    Cons first rest ↦
      match is_same first octet {
        True ↦ True;
        False ↦ has_octet octet rest
      }
  }

fn is_same (a : UInt8) (b : UInt8) : Bool = eq_int (uint8_to_int a) (uint8_to_int b)

const unit_letters : List Bytes =
  Cons Bytes b"Kk"
  (Cons Bytes b"Mm"
  (Cons Bytes b"G"
  (Cons Bytes b"T"
  (Cons Bytes b"P"
  (Cons Bytes b"E"
  (Cons Bytes b"Z"
  (Cons Bytes b"Y"
  (Cons Bytes b"R"
  (Cons Bytes b"Q"
  (Nil Bytes))))))))))
```

The N of `-s` is a time in seconds, as C writes a floating-point number: `.5`,
`1e3`, `0x1p3` or `inf`. It may not be less than 0. Nothing uses its value yet, so it
is only checked.

```ken
fn is_seconds (text : Bytes) : Bool = signed_seconds (bytes_to_list text)

fn signed_seconds (text : List UInt8) : Bool =
  match text {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        9 ↦ signed_seconds rest;
        10 ↦ signed_seconds rest;
        11 ↦ signed_seconds rest;
        12 ↦ signed_seconds rest;
        13 ↦ signed_seconds rest;
        32 ↦ signed_seconds rest;
        43 ↦ seconds_from False rest;
        45 ↦ seconds_from True rest;
        _ ↦ seconds_from False text
      }
  }

fn seconds_from (negative : Bool) (text : List UInt8) : Bool =
  match bool_or (spells (bytes_to_list b"inf") text) (spells (bytes_to_list b"infinity") text) {
    True ↦ bool_not negative;
    False ↦
      match after_0x text {
        None ↦
          seconds_end negative 101 (read_mantissa is_digit (MkMantissa False False True) text);
        Some digits ↦
          seconds_end
            negative
            112
            (read_mantissa is_hex_digit (MkMantissa False False True) digits)
      }
  }

-- Whether the text is this word of small letters, in letters of either size.
fn spells (word : List UInt8) (text : List UInt8) : Bool =
  match word {
    Nil ↦
      match text {
        Nil ↦ True;
        Cons _ _ ↦ False
      };
    Cons letter later ↦
      match text {
        Nil ↦ False;
        Cons octet rest ↦ bool_and (is_letter letter octet) (spells later rest)
      }
  }

fn is_letter (letter : UInt8) (octet : UInt8) : Bool =
  bool_or
    (is_same letter octet)
    (eq_int (uint8_to_int letter) (add_int (uint8_to_int octet) 32))

fn after_0x (text : List UInt8) : Option (List UInt8) =
  match text {
    Nil ↦ None (List UInt8);
    Cons zero more ↦
      match more {
        Nil ↦ None (List UInt8);
        Cons letter rest ↦
          match bool_and (is_same zero 48) (is_letter 120 letter) {
            False ↦ None (List UInt8);
            True ↦ Some (List UInt8) rest
          }
      }
  }

fn is_hex_digit (octet : UInt8) : Bool =
  bool_or (is_digit octet) (has_octet octet (bytes_to_list b"abcdefABCDEF"))

-- Whether there was a point, whether there was a digit, and whether every digit was
-- 0.
data Mantissa = MkMantissa Bool Bool Bool

data MantissaEnd = MkMantissaEnd Mantissa (List UInt8)

fn read_mantissa (digit : UInt8 → Bool) (seen : Mantissa) (text : List UInt8) : MantissaEnd =
  match text {
    Nil ↦ MkMantissaEnd seen text;
    Cons octet rest ↦
      match seen {
        MkMantissa point some_digit zero ↦
          match digit octet {
            True ↦
              read_mantissa
                digit
                (MkMantissa point True (bool_and zero (is_same octet 48)))
                rest;
            False ↦
              match bool_and (is_same octet 46) (bool_not point) {
                True ↦ read_mantissa digit (MkMantissa True some_digit zero) rest;
                False ↦ MkMantissaEnd seen text
              }
          }
      }
  }

fn seconds_end (negative : Bool) (exponent : UInt8) (read : MantissaEnd) : Bool =
  match read {
    MkMantissaEnd (MkMantissa _ some_digit zero) rest ↦
      bool_and
        (bool_and some_digit (bool_or zero (bool_not negative)))
        (match rest {
          Nil ↦ True;
          Cons letter power ↦ bool_and (is_letter exponent letter) (is_exponent power)
        })
  }

fn is_exponent (text : List UInt8) : Bool =
  match text {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        43 ↦ all_digits False rest;
        45 ↦ all_digits False rest;
        _ ↦ all_digits False text
      }
  }

fn all_digits (started : Bool) (text : List UInt8) : Bool =
  match text {
    Nil ↦ started;
    Cons octet rest ↦ bool_and (is_digit octet) (all_digits True rest)
  }
```

## Before the first file

The options for following are checked, and then the run ends with a message. If it
does not follow, `--retry` and `--pid` each give a warning, once.

With a count of 0 nothing is ever written, so no file is opened, and even one that is
missing is not reported. GNU does the same from `+N` with N = 2^64 - 1 on, since no
input has that many items.

```ken
proc tail_settled
      (cap : Cap APartial) (settings : Settings)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings counted amount headers end follow operands ↦
      let names : List Bytes =
        (match operands {
          Nil ↦ Cons Bytes b"-" (Nil Bytes);
          Cons _ _ ↦ turned Bytes operands (Nil Bytes)
        })
      in
        match follow {
          MkFollow way retry pid ↦
            match way {
              Some how ↦ complain (cannot_follow how names);
              None ↦
                host_bind
                  APartial
                  Unit
                  ExitCode
                  (warn_if
                    retry
                    b"warning: --retry ignored; --retry is useful only when following")
                  (λ_.
                    host_bind
                      APartial
                      Unit
                      ExitCode
                      (warn_if
                        pid
                        b"warning: PID ignored; --pid=PID is useful only when following")
                      (λ_.
                        match writes_nothing amount {
                          True ↦ host_pure APartial ExitCode ExitCode.Success;
                          False ↦
                            tail_buffered
                              cap
                              (MkPlan
                                (match counted {
                                  Lines ↦ Through end;
                                  Octets ↦ EachOctet
                                })
                                amount
                                (match headers {
                                  Never ↦ False;
                                  Always ↦ True;
                                  IfSeveral ↦ is_several names
                                })
                                (failure_ends_run counted amount))
                              names
                        }))
            }
        }
  }

fn cannot_follow (way : FollowWay) (names : List Bytes) : Bytes =
  match way {
    ByDescriptor ↦ b"following a file is not supported";
    ByName ↦
      match has_name b"-" names {
        True ↦ b"cannot follow '-' by name";
        False ↦ b"following a file is not supported"
      }
  }

fn has_name (name : Bytes) (names : List Bytes) : Bool =
  match names {
    Nil ↦ False;
    Cons first rest ↦ bool_or (bytes_deceq_eq first name) (has_name name rest)
  }

proc warn_if (given : Bool) (warning : Bytes) : HostIO APartial Unit visits [Console] =
  match given {
    False ↦ host_pure APartial Unit MkUnit;
    True ↦
      host_bind
        APartial
        (Result IOError Unit)
        Unit
        (report warning)
        (λ_. host_pure APartial Unit MkUnit)
  }

fn writes_nothing (amount : Amount) : Bool =
  match amount {
    FromEnd count ↦ leq_int count 0;
    FromStart number ↦ leq_int largest_count number
  }

fn is_several (names : List Bytes) : Bool =
  match names {
    Nil ↦ False;
    Cons _ rest ↦
      match rest {
        Nil ↦ False;
        Cons _ _ ↦ True
      }
  }

fn turned (a : Type) (items : List a) (later : List a) : List a =
  match items {
    Nil ↦ later;
    Cons first rest ↦ turned a rest (Cons a first later)
  }
```

## The last items

The input is a row of *items*. Under `-n` an item is a line, and under `-c` it is
one octet, so both options are one function. `take_back` goes through a text from its
last octet to its first and collects what belongs to the last items. The first octet
that it meets, the last of the input, belongs to the last item whether it ends a line
or not. After that, an octet that ends an item is the end of the item before. If all
items are found then, it is not taken, and nothing before it is.

It gives the octets that it took, in the order of the text, and what is still wanted
before them.

```ken
-- An item is one octet, or a text through the next octet of this value.
data Item = EachOctet | Through UInt8

-- How many items are still wanted, with the one that the scan is in.
data Left = ItemsLeft Int | AllFound

-- Whether the scan is still at the end of the input, where an octet does not end the
-- item before.
data Want = AtTheEnd Int | Inside Left

data Taken = MkTaken Want (List UInt8)

fn take_back (item : Item) (text : List UInt8) (want : Want) : Taken =
  match text {
    Nil ↦ MkTaken want (Nil UInt8);
    Cons octet rest ↦ take_octet (ends_item item octet) octet (take_back item rest want)
  }

fn take_octet (ends : Bool) (octet : UInt8) (taken : Taken) : Taken =
  match taken {
    MkTaken want octets ↦ with_octet (before ends want) octet octets
  }

fn with_octet (want : Want) (octet : UInt8) (octets : List UInt8) : Taken =
  match want {
    AtTheEnd _ ↦ MkTaken want (Cons UInt8 octet octets);
    Inside left ↦
      match left {
        ItemsLeft _ ↦ MkTaken want (Cons UInt8 octet octets);
        AllFound ↦ MkTaken want octets
      }
  }

fn before (ends : Bool) (want : Want) : Want =
  match want {
    AtTheEnd count ↦ Inside (ItemsLeft count);
    Inside left ↦ Inside (count_down ends left)
  }

fn count_down (ends : Bool) (left : Left) : Left =
  match ends {
    False ↦ left;
    True ↦ found_one left
  }

fn found_one (left : Left) : Left =
  match left {
    AllFound ↦ AllFound;
    ItemsLeft count ↦
      match leq_int count 1 {
        True ↦ AllFound;
        False ↦ ItemsLeft (sub_int count 1)
      }
  }

fn ends_item (item : Item) (octet : UInt8) : Bool =
  match item {
    EachOctet ↦ True;
    Through end ↦ eq_int (uint8_to_int octet) (uint8_to_int end)
  }

fn last_items (item : Item) (count : Int) (text : List UInt8) : List UInt8 =
  octets_of (take_back item text (AtTheEnd count))

fn want_of (taken : Taken) : Want =
  match taken {
    MkTaken want _ ↦ want
  }

fn octets_of (taken : Taken) : List UInt8 =
  match taken {
    MkTaken _ octets ↦ octets
  }
```

The tool has the input in pieces, the newest first, and `needed` gives those
that hold the last items. It stops at the piece in which the last wanted item
starts, and cuts that one. The pieces before it are not looked at, so they need
not have been read.

```ken
fn needed (item : Item) (pieces : List Bytes) (want : Want) : List Bytes =
  match pieces {
    Nil ↦ Nil Bytes;
    Cons piece older ↦ needed_after item piece older (take_back item (bytes_to_list piece) want)
  }

fn needed_after
      (item : Item) (piece : Bytes) (older : List Bytes) (taken : Taken)
    : List Bytes =
  match taken {
    MkTaken want octets ↦
      match want {
        AtTheEnd _ ↦ Cons Bytes piece (needed item older want);
        Inside left ↦
          match left {
            ItemsLeft _ ↦ Cons Bytes piece (needed item older want);
            AllFound ↦ Cons Bytes (list_to_bytes octets) (Nil Bytes)
          }
      }
  }

-- The text of pieces that are listed with the newest first.
fn in_order (pieces : List Bytes) : List UInt8 =
  match pieces {
    Nil ↦ Nil UInt8;
    Cons piece older ↦ list_append UInt8 (in_order older) (bytes_to_list piece)
  }
```

## Where the reads split does not show

`last_items` of the whole input is what must be written. Two laws say that the tool
writes that, however the reads cut the input:

- **From the end.** `needed_is_last`: what `needed` gives for the blocks of a file is
  the last items of the file. The blocks can have any lengths.
- **From the start.** `reads_do_not_show`: the same, if the pieces were kept while
  they arrived. The tool trims what it keeps with `needed` now and then, and the law
  holds whenever it does so.

So both ways of reading write the same text. A count is only compared and lowered by
1, and nothing about numbers is needed.

The first step is to scan a text in two parts. The scan of the first part goes on
from where that of the second part ended.

```ken
fn taken_onto (taken : Taken) (later : List UInt8) : Taken =
  match taken {
    MkTaken want octets ↦ MkTaken want (list_append UInt8 octets later)
  }

fn go_back (item : Item) (text : List UInt8) (taken : Taken) : Taken =
  match taken {
    MkTaken want octets ↦ taken_onto (take_back item text want) octets
  }

theorem back_in_two
      (item : Item) (a : List UInt8) (b : List UInt8) (want : Want)
    : Equal Taken
        (take_back item (list_append UInt8 a b) want)
        (go_back item a (take_back item b want)) =
  match a {
    Nil ↦ nothing_to_go item (take_back item b want);
    Cons octet rest ↦
      trans
        Taken
        (take_octet
          (ends_item item octet)
          octet
          (take_back item (list_append UInt8 rest b) want))
        (take_octet (ends_item item octet) octet (go_back item rest (take_back item b want)))
        (go_back item (Cons UInt8 octet rest) (take_back item b want))
        (cong
          Taken
          Taken
          (take_back item (list_append UInt8 rest b) want)
          (go_back item rest (take_back item b want))
          (take_octet (ends_item item octet) octet)
          (back_in_two item rest b want))
        (octet_goes_back item octet rest (take_back item b want))
  }

theorem nothing_to_go
      (item : Item) (taken : Taken)
    : Equal Taken taken (go_back item (Nil UInt8) taken) =
  match taken {
    MkTaken _ _ ↦ Refl
  }

theorem octet_goes_back
      (item : Item) (octet : UInt8) (rest : List UInt8) (taken : Taken)
    : Equal Taken
        (take_octet (ends_item item octet) octet (go_back item rest taken))
        (go_back item (Cons UInt8 octet rest) taken) =
  match taken {
    MkTaken want later ↦
      octet_onto (ends_item item octet) octet (take_back item rest want) later
  }

theorem octet_onto
      (ends : Bool) (octet : UInt8) (taken : Taken) (later : List UInt8)
    : Equal Taken
        (take_octet ends octet (taken_onto taken later))
        (taken_onto (take_octet ends octet taken) later) =
  match taken {
    MkTaken want octets ↦ with_octet_onto (before ends want) octet octets later
  }

theorem with_octet_onto
      (want : Want) (octet : UInt8) (octets : List UInt8) (later : List UInt8)
    : Equal Taken
        (with_octet want octet (list_append UInt8 octets later))
        (taken_onto (with_octet want octet octets) later) =
  match want {
    AtTheEnd _ ↦ Refl;
    Inside left ↦
      match left {
        ItemsLeft _ ↦ Refl;
        AllFound ↦ Refl
      }
  }
```

Until all items are found, a scan takes its whole text. After that it takes nothing.

```ken
fn whole_unless_found (want : Want) (text : List UInt8) (octets : List UInt8) : Omega =
  match want {
    AtTheEnd _ ↦ Equal (List UInt8) octets text;
    Inside left ↦
      match left {
        ItemsLeft _ ↦ Equal (List UInt8) octets text;
        AllFound ↦ Equal Bool True True
      }
  }

fn whole_so_far (text : List UInt8) (taken : Taken) : Omega =
  whole_unless_found (want_of taken) text (octets_of taken)

theorem taken_whole
      (item : Item) (text : List UInt8) (want : Want)
    : whole_so_far text (take_back item text want) =
  match text {
    Nil ↦ nothing_is_whole want;
    Cons octet rest ↦
      octet_whole
        (ends_item item octet)
        octet
        rest
        (take_back item rest want)
        (taken_whole item rest want)
  }

theorem nothing_is_whole (want : Want) : whole_unless_found want (Nil UInt8) (Nil UInt8) =
  match want {
    AtTheEnd _ ↦ Proved;
    Inside left ↦
      match left {
        ItemsLeft _ ↦ Proved;
        AllFound ↦ Proved
      }
  }

theorem octet_whole
      (ends : Bool) (octet : UInt8) (rest : List UInt8) (taken : Taken)
    : whole_so_far rest taken
      → whole_so_far (Cons UInt8 octet rest) (take_octet ends octet taken) =
  match taken {
    MkTaken want octets ↦
      match want {
        AtTheEnd _ ↦ λsame. cong (List UInt8) (List UInt8) octets rest (Cons UInt8 octet) same;
        Inside left ↦
          match left {
            AllFound ↦ λ_. found_whole ends octet rest octets;
            ItemsLeft count ↦
              λsame. left_whole (count_down ends (ItemsLeft count)) octet rest octets same
          }
      }
  }

theorem found_whole
      (ends : Bool) (octet : UInt8) (rest : List UInt8) (octets : List UInt8)
    : whole_so_far
        (Cons UInt8 octet rest)
        (with_octet (Inside (count_down ends AllFound)) octet octets) =
  match ends {
    True ↦ Proved;
    False ↦ Proved
  }

theorem left_whole
      (left : Left)
      (octet : UInt8)
      (rest : List UInt8)
      (octets : List UInt8)
      (same : Equal (List UInt8) octets rest)
    : whole_so_far (Cons UInt8 octet rest) (with_octet (Inside left) octet octets) =
  match left {
    AllFound ↦ Proved;
    ItemsLeft _ ↦ cong (List UInt8) (List UInt8) octets rest (Cons UInt8 octet) same
  }

theorem nothing_after_found
      (item : Item) (text : List UInt8)
    : Equal Taken
        (take_back item text (Inside AllFound))
        (MkTaken (Inside AllFound) (Nil UInt8)) =
  match text {
    Nil ↦ Refl;
    Cons octet rest ↦
      trans
        Taken
        (take_octet (ends_item item octet) octet (take_back item rest (Inside AllFound)))
        (take_octet (ends_item item octet) octet (MkTaken (Inside AllFound) (Nil UInt8)))
        (MkTaken (Inside AllFound) (Nil UInt8))
        (cong
          Taken
          Taken
          (take_back item rest (Inside AllFound))
          (MkTaken (Inside AllFound) (Nil UInt8))
          (take_octet (ends_item item octet) octet)
          (nothing_after_found item rest))
        (found_stays (ends_item item octet) octet)
  }

theorem found_stays
      (ends : Bool) (octet : UInt8)
    : Equal Taken
        (take_octet ends octet (MkTaken (Inside AllFound) (Nil UInt8)))
        (MkTaken (Inside AllFound) (Nil UInt8)) =
  match ends {
    True ↦ Refl;
    False ↦ Refl
  }
```

These give the law for reading from the end.

```ken
theorem needed_is_last
      (item : Item) (pieces : List Bytes)
    : (want : Want)
      → Equal
        (List UInt8)
        (in_order (needed item pieces want))
        (octets_of (take_back item (in_order pieces) want)) =
  match pieces {
    Nil ↦ λwant. Proved;
    Cons piece older ↦
      λwant.
        trans
          (List UInt8)
          (in_order (needed item (Cons Bytes piece older) want))
          (octets_of
            (go_back item (in_order older) (take_back item (bytes_to_list piece) want)))
          (octets_of
            (take_back item (list_append UInt8 (in_order older) (bytes_to_list piece)) want))
          (piece_is_last
            item
            piece
            older
            (needed_is_last item older)
            (take_back item (bytes_to_list piece) want)
            (taken_whole item (bytes_to_list piece) want))
          (sym
            (List UInt8)
            (octets_of
              (take_back item (list_append UInt8 (in_order older) (bytes_to_list piece)) want))
            (octets_of
              (go_back item (in_order older) (take_back item (bytes_to_list piece) want)))
            (cong
              Taken
              (List UInt8)
              (take_back item (list_append UInt8 (in_order older) (bytes_to_list piece)) want)
              (go_back item (in_order older) (take_back item (bytes_to_list piece) want))
              octets_of
              (back_in_two item (in_order older) (bytes_to_list piece) want)))
  }

theorem piece_is_last
      (item : Item)
      (piece : Bytes)
      (older : List Bytes)
      (earlier : (want : Want)
        → Equal
        (List UInt8)
        (in_order (needed item older want))
        (octets_of (take_back item (in_order older) want)))
      (taken : Taken)
    : whole_so_far (bytes_to_list piece) taken
      → Equal
        (List UInt8)
        (in_order (needed_after item piece older taken))
        (octets_of (go_back item (in_order older) taken)) =
  match taken {
    MkTaken want octets ↦
      match want {
        AtTheEnd count ↦
          λsame. kept_piece item piece older earlier (AtTheEnd count) octets same;
        Inside left ↦
          match left {
            ItemsLeft count ↦
              λsame. kept_piece item piece older earlier (Inside (ItemsLeft count)) octets same;
            AllFound ↦ λ_. cut_piece item older octets
          }
      }
  }

theorem kept_piece
      (item : Item)
      (piece : Bytes)
      (older : List Bytes)
      (earlier : (want : Want)
        → Equal
        (List UInt8)
        (in_order (needed item older want))
        (octets_of (take_back item (in_order older) want)))
      (want : Want)
      (octets : List UInt8)
      (same : Equal (List UInt8) octets (bytes_to_list piece))
    : Equal
        (List UInt8)
        (list_append UInt8 (in_order (needed item older want)) (bytes_to_list piece))
        (octets_of (taken_onto (take_back item (in_order older) want) octets)) =
  trans
    (List UInt8)
    (list_append UInt8 (in_order (needed item older want)) (bytes_to_list piece))
    (list_append UInt8 (octets_of (take_back item (in_order older) want)) (bytes_to_list piece))
    (octets_of (taken_onto (take_back item (in_order older) want) octets))
    (cong
      (List UInt8)
      (List UInt8)
      (in_order (needed item older want))
      (octets_of (take_back item (in_order older) want))
      (λtext. list_append UInt8 text (bytes_to_list piece))
      (earlier want))
    (trans
      (List UInt8)
      (list_append
        UInt8
        (octets_of (take_back item (in_order older) want))
        (bytes_to_list piece))
      (list_append UInt8 (octets_of (take_back item (in_order older) want)) octets)
      (octets_of (taken_onto (take_back item (in_order older) want) octets))
      (cong
        (List UInt8)
        (List UInt8)
        (bytes_to_list piece)
        octets
        (list_append UInt8 (octets_of (take_back item (in_order older) want)))
        (sym (List UInt8) octets (bytes_to_list piece) same))
      (onto_octets (take_back item (in_order older) want) octets))

theorem onto_octets
      (taken : Taken) (later : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (octets_of taken) later)
        (octets_of (taken_onto taken later)) =
  match taken {
    MkTaken _ _ ↦ Refl
  }

theorem cut_piece
      (item : Item) (older : List Bytes) (octets : List UInt8)
    : Equal
        (List UInt8)
        (bytes_to_list (list_to_bytes octets))
        (octets_of (taken_onto (take_back item (in_order older) (Inside AllFound)) octets)) =
  trans
    (List UInt8)
    (bytes_to_list (list_to_bytes octets))
    octets
    (octets_of (taken_onto (take_back item (in_order older) (Inside AllFound)) octets))
    (list_bytes_roundtrip octets)
    (sym
      (List UInt8)
      (octets_of (taken_onto (take_back item (in_order older) (Inside AllFound)) octets))
      octets
      (cong
        Taken
        (List UInt8)
        (take_back item (in_order older) (Inside AllFound))
        (MkTaken (Inside AllFound) (Nil UInt8))
        (λtaken. octets_of (taken_onto taken octets))
        (nothing_after_found item (in_order older))))
```

What is dropped while the input still arrives must not be needed later. More
text after a piece can only mean that fewer items are wanted from it.
`ahead steps want` is the want after `steps` more items were found, and a scan
keeps that lead, though it may change in number.

```ken
fn counted_down (steps : Nat) (left : Left) : Left =
  match steps {
    Zero ↦ left;
    Suc fewer ↦ counted_down fewer (found_one left)
  }

fn ahead (steps : Nat) (want : Want) : Want =
  match want {
    Inside left ↦ Inside (counted_down steps left);
    AtTheEnd count ↦
      match steps {
        Zero ↦ want;
        Suc fewer ↦ Inside (counted_down fewer (ItemsLeft count))
      }
  }

fn ahead_after (ends : Bool) (steps : Nat) (want : Want) : Nat =
  match want {
    Inside _ ↦ steps;
    AtTheEnd _ ↦
      match steps {
        Zero ↦ Zero;
        Suc fewer ↦
          match ends {
            True ↦ Suc fewer;
            False ↦ fewer
          }
      }
  }

theorem one_more_down
      (steps : Nat)
    : (left : Left)
      → Equal Left (found_one (counted_down steps left)) (counted_down steps (found_one left)) =
  match steps {
    Zero ↦ λleft. Refl;
    Suc fewer ↦ λleft. one_more_down fewer (found_one left)
  }

theorem down_then_down
      (ends : Bool) (steps : Nat) (left : Left)
    : Equal Left
        (count_down ends (counted_down steps left))
        (counted_down steps (count_down ends left)) =
  match ends {
    False ↦ Refl;
    True ↦ one_more_down steps left
  }

theorem still_ahead
      (ends : Bool) (steps : Nat) (want : Want)
    : Equal Want
        (before ends (ahead steps want))
        (ahead (ahead_after ends steps want) (before ends want)) =
  match want {
    Inside left ↦
      cong
        Left
        Want
        (count_down ends (counted_down steps left))
        (counted_down steps (count_down ends left))
        (λat. Inside at)
        (down_then_down ends steps left);
    AtTheEnd count ↦
      match steps {
        Zero ↦ Refl;
        Suc fewer ↦
          match ends {
            False ↦ Refl;
            True ↦
              cong
                Left
                Want
                (found_one (counted_down fewer (ItemsLeft count)))
                (counted_down fewer (found_one (ItemsLeft count)))
                (λat. Inside at)
                (one_more_down fewer (ItemsLeft count))
          }
      }
  }

theorem found_is_ahead (steps : Nat) : Equal Left (counted_down steps AllFound) AllFound =
  match steps {
    Zero ↦ Proved;
    Suc fewer ↦ found_is_ahead fewer
  }

theorem want_after_octet
      (ends : Bool) (octet : UInt8) (taken : Taken)
    : Equal Want (want_of (take_octet ends octet taken)) (before ends (want_of taken)) =
  match taken {
    MkTaken want octets ↦ want_kept (before ends want) octet octets
  }

theorem want_kept
      (want : Want) (octet : UInt8) (octets : List UInt8)
    : Equal Want (want_of (with_octet want octet octets)) want =
  match want {
    AtTheEnd _ ↦ Refl;
    Inside left ↦
      match left {
        ItemsLeft _ ↦ Refl;
        AllFound ↦ Proved
      }
  }

fn ahead_over (item : Item) (text : List UInt8) (steps : Nat) (want : Want) : Nat =
  match text {
    Nil ↦ steps;
    Cons octet rest ↦
      ahead_after
        (ends_item item octet)
        (ahead_over item rest steps want)
        (want_of (take_back item rest want))
  }

theorem ahead_over_text
      (item : Item) (text : List UInt8) (steps : Nat) (want : Want)
    : Equal Want
        (want_of (take_back item text (ahead steps want)))
        (ahead (ahead_over item text steps want) (want_of (take_back item text want))) =
  match text {
    Nil ↦ Refl;
    Cons octet rest ↦
      trans
        Want
        (want_of
          (take_octet (ends_item item octet) octet (take_back item rest (ahead steps want))))
        (before
          (ends_item item octet)
          (ahead (ahead_over item rest steps want) (want_of (take_back item rest want))))
        (ahead
          (ahead_over item (Cons UInt8 octet rest) steps want)
          (want_of (take_octet (ends_item item octet) octet (take_back item rest want))))
        (trans
          Want
          (want_of
            (take_octet (ends_item item octet) octet (take_back item rest (ahead steps want))))
          (before (ends_item item octet) (want_of (take_back item rest (ahead steps want))))
          (before
            (ends_item item octet)
            (ahead (ahead_over item rest steps want) (want_of (take_back item rest want))))
          (want_after_octet
            (ends_item item octet)
            octet
            (take_back item rest (ahead steps want)))
          (cong
            Want
            Want
            (want_of (take_back item rest (ahead steps want)))
            (ahead (ahead_over item rest steps want) (want_of (take_back item rest want)))
            (before (ends_item item octet))
            (ahead_over_text item rest steps want)))
        (trans
          Want
          (before
            (ends_item item octet)
            (ahead (ahead_over item rest steps want) (want_of (take_back item rest want))))
          (ahead
            (ahead_over item (Cons UInt8 octet rest) steps want)
            (before (ends_item item octet) (want_of (take_back item rest want))))
          (ahead
            (ahead_over item (Cons UInt8 octet rest) steps want)
            (want_of (take_octet (ends_item item octet) octet (take_back item rest want))))
          (still_ahead
            (ends_item item octet)
            (ahead_over item rest steps want)
            (want_of (take_back item rest want)))
          (cong
            Want
            Want
            (before (ends_item item octet) (want_of (take_back item rest want)))
            (want_of (take_octet (ends_item item octet) octet (take_back item rest want)))
            (ahead (ahead_over item (Cons UInt8 octet rest) steps want))
            (sym
              Want
              (want_of (take_octet (ends_item item octet) octet (take_back item rest want)))
              (before (ends_item item octet) (want_of (take_back item rest want)))
              (want_after_octet (ends_item item octet) octet (take_back item rest want)))))
  }
```

A scan that starts after more text is ahead of one that starts at the end.

```ken
fn ends_passed (ends : Bool) (steps : Nat) : Nat =
  match steps {
    Zero ↦ Suc Zero;
    Suc fewer ↦
      match ends {
        True ↦ Suc (Suc fewer);
        False ↦ Suc fewer
      }
  }

fn steps_over (item : Item) (text : List UInt8) : Nat =
  match text {
    Nil ↦ Zero;
    Cons octet rest ↦ ends_passed (ends_item item octet) (steps_over item rest)
  }

theorem one_further
      (ends : Bool) (steps : Nat) (count : Int)
    : Equal Want
        (before ends (ahead steps (AtTheEnd count)))
        (ahead (ends_passed ends steps) (AtTheEnd count)) =
  match steps {
    Zero ↦ Refl;
    Suc fewer ↦
      match ends {
        False ↦ Refl;
        True ↦
          cong
            Left
            Want
            (found_one (counted_down fewer (ItemsLeft count)))
            (counted_down fewer (found_one (ItemsLeft count)))
            (λat. Inside at)
            (one_more_down fewer (ItemsLeft count))
      }
  }

theorem want_is_ahead
      (item : Item) (text : List UInt8) (count : Int)
    : Equal Want
        (want_of (take_back item text (AtTheEnd count)))
        (ahead (steps_over item text) (AtTheEnd count)) =
  match text {
    Nil ↦ Refl;
    Cons octet rest ↦
      trans
        Want
        (want_of
          (take_octet (ends_item item octet) octet (take_back item rest (AtTheEnd count))))
        (before (ends_item item octet) (want_of (take_back item rest (AtTheEnd count))))
        (ahead (ends_passed (ends_item item octet) (steps_over item rest)) (AtTheEnd count))
        (want_after_octet (ends_item item octet) octet (take_back item rest (AtTheEnd count)))
        (trans
          Want
          (before (ends_item item octet) (want_of (take_back item rest (AtTheEnd count))))
          (before (ends_item item octet) (ahead (steps_over item rest) (AtTheEnd count)))
          (ahead (ends_passed (ends_item item octet) (steps_over item rest)) (AtTheEnd count))
          (cong
            Want
            Want
            (want_of (take_back item rest (AtTheEnd count)))
            (ahead (steps_over item rest) (AtTheEnd count))
            (before (ends_item item octet))
            (want_is_ahead item rest count))
          (one_further (ends_item item octet) (steps_over item rest) count))
  }
```

So a scan that is ahead takes the same from the last items of a text as from the
whole text, and `last_of_last` follows: the last items can stand for the text,
whatever comes after it.

```ken
theorem taken_is_enough
      (item : Item) (text : List UInt8) (steps : Nat) (want : Want)
    : Equal
        (List UInt8)
        (octets_of (take_back item (octets_of (take_back item text want)) (ahead steps want)))
        (octets_of (take_back item text (ahead steps want))) =
  match text {
    Nil ↦ Proved;
    Cons octet rest ↦
      octet_is_enough
        item
        octet
        rest
        steps
        want
        (take_back item rest want)
        (taken_whole item rest want)
        (ahead_over_text item rest steps want)
        (taken_is_enough item rest steps want)
  }

-- `taken` stands for what the first scan took of `rest`.
theorem octet_is_enough
      (item : Item)
      (octet : UInt8)
      (rest : List UInt8)
      (steps : Nat)
      (want : Want)
      (taken : Taken)
    : whole_so_far rest taken
      → Equal Want
        (want_of (take_back item rest (ahead steps want)))
        (ahead (ahead_over item rest steps want) (want_of taken))
      → Equal
        (List UInt8)
        (octets_of (take_back item (octets_of taken) (ahead steps want)))
        (octets_of (take_back item rest (ahead steps want)))
      → Equal
        (List UInt8)
        (octets_of
          (take_back
            item
            (octets_of (take_octet (ends_item item octet) octet taken))
            (ahead steps want)))
        (octets_of (take_back item (Cons UInt8 octet rest) (ahead steps want))) =
  match taken {
    MkTaken more octets ↦
      match more {
        AtTheEnd _ ↦ λsame. λ_. λ_. same_scan item octet octets rest (ahead steps want) same;
        Inside left ↦
          match left {
            AllFound ↦
              λ_.
                λscan.
                  λearlier.
                    trans
                      (List UInt8)
                      (octets_of
                        (take_back
                          item
                          (octets_of
                            (with_octet
                              (Inside (count_down (ends_item item octet) AllFound))
                              octet
                              octets))
                          (ahead steps want)))
                      (octets_of (take_back item octets (ahead steps want)))
                      (octets_of (take_back item (Cons UInt8 octet rest) (ahead steps want)))
                      (cong
                        Left
                        (List UInt8)
                        (count_down (ends_item item octet) AllFound)
                        AllFound
                        (λat.
                          octets_of
                            (take_back
                              item
                              (octets_of (with_octet (Inside at) octet octets))
                              (ahead steps want)))
                        (none_after_all (ends_item item octet)))
                      (found_is_enough
                        item
                        octet
                        rest
                        octets
                        (ahead steps want)
                        AllFound
                        (ahead_over item rest steps want)
                        scan
                        (none_after_all (ends_item item octet))
                        earlier);
            ItemsLeft count ↦
              λsame.
                λscan.
                  λearlier.
                    left_is_enough
                      item
                      octet
                      rest
                      octets
                      (ahead steps want)
                      (ItemsLeft count)
                      (ahead_over item rest steps want)
                      same
                      scan
                      earlier
                      (count_down (ends_item item octet) (ItemsLeft count))
                      Refl
          }
      }
  }

theorem none_after_all (ends : Bool) : Equal Left (count_down ends AllFound) AllFound =
  match ends {
    False ↦ Proved;
    True ↦ Proved
  }

theorem same_scan
      (item : Item)
      (octet : UInt8)
      (octets : List UInt8)
      (rest : List UInt8)
      (want : Want)
      (same : Equal (List UInt8) octets rest)
    : Equal
        (List UInt8)
        (octets_of (take_back item (Cons UInt8 octet octets) want))
        (octets_of (take_back item (Cons UInt8 octet rest) want)) =
  cong
    (List UInt8)
    (List UInt8)
    octets
    rest
    (λtext. octets_of (take_back item (Cons UInt8 octet text) want))
    same

theorem left_is_enough
      (item : Item)
      (octet : UInt8)
      (rest : List UInt8)
      (octets : List UInt8)
      (want : Want)
      (left : Left)
      (steps : Nat)
      (same : Equal (List UInt8) octets rest)
      (scan : Equal Want (want_of (take_back item rest want)) (ahead steps (Inside left)))
      (earlier : Equal
        (List UInt8)
        (octets_of (take_back item octets want))
        (octets_of (take_back item rest want)))
      (next : Left)
    : Equal Left (count_down (ends_item item octet) left) next
      → Equal
        (List UInt8)
        (octets_of (take_back item (octets_of (with_octet (Inside next) octet octets)) want))
        (octets_of (take_back item (Cons UInt8 octet rest) want)) =
  match next {
    AllFound ↦
      λfound. found_is_enough item octet rest octets want left steps scan found earlier;
    ItemsLeft _ ↦ λ_. same_scan item octet octets rest want same
  }

-- An octet that is not taken after an earlier start is not taken after a later one.
theorem found_is_enough
      (item : Item)
      (octet : UInt8)
      (rest : List UInt8)
      (octets : List UInt8)
      (want : Want)
      (left : Left)
      (steps : Nat)
      (scan : Equal Want (want_of (take_back item rest want)) (ahead steps (Inside left)))
      (found : Equal Left (count_down (ends_item item octet) left) AllFound)
      (earlier : Equal
        (List UInt8)
        (octets_of (take_back item octets want))
        (octets_of (take_back item rest want)))
    : Equal
        (List UInt8)
        (octets_of (take_back item octets want))
        (octets_of (take_back item (Cons UInt8 octet rest) want)) =
  trans
    (List UInt8)
    (octets_of (take_back item octets want))
    (octets_of (take_back item rest want))
    (octets_of (take_back item (Cons UInt8 octet rest) want))
    earlier
    (sym
      (List UInt8)
      (octets_of (take_octet (ends_item item octet) octet (take_back item rest want)))
      (octets_of (take_back item rest want))
      (octet_not_taken
        (ends_item item octet)
        octet
        (take_back item rest want)
        (all_found
          (ends_item item octet)
          steps
          left
          (want_of (take_back item rest want))
          scan
          found)))

theorem octet_not_taken
      (ends : Bool) (octet : UInt8) (taken : Taken)
    : Equal Want (before ends (want_of taken)) (Inside AllFound)
      → Equal (List UInt8) (octets_of (take_octet ends octet taken)) (octets_of taken) =
  match taken {
    MkTaken want octets ↦
      λfound.
        cong
          Want
          (List UInt8)
          (before ends want)
          (Inside AllFound)
          (λat. octets_of (with_octet at octet octets))
          found
  }

theorem all_found
      (ends : Bool)
      (steps : Nat)
      (left : Left)
      (want : Want)
      (scan : Equal Want want (ahead steps (Inside left)))
      (found : Equal Left (count_down ends left) AllFound)
    : Equal Want (before ends want) (Inside AllFound) =
  trans
    Want
    (before ends want)
    (Inside (count_down ends (counted_down steps left)))
    (Inside AllFound)
    (cong Want Want want (Inside (counted_down steps left)) (before ends) scan)
    (cong
      Left
      Want
      (count_down ends (counted_down steps left))
      AllFound
      (λat. Inside at)
      (trans
        Left
        (count_down ends (counted_down steps left))
        (counted_down steps (count_down ends left))
        AllFound
        (down_then_down ends steps left)
        (trans
          Left
          (counted_down steps (count_down ends left))
          (counted_down steps AllFound)
          AllFound
          (cong Left Left (count_down ends left) AllFound (counted_down steps) found)
          (found_is_ahead steps))))

theorem last_of_last
      (item : Item) (count : Int) (text : List UInt8) (later : List UInt8)
    : Equal
        (List UInt8)
        (last_items item count (list_append UInt8 (last_items item count text) later))
        (last_items item count (list_append UInt8 text later)) =
  trans
    (List UInt8)
    (last_items item count (list_append UInt8 (last_items item count text) later))
    (octets_of
      (go_back item (last_items item count text) (take_back item later (AtTheEnd count))))
    (last_items item count (list_append UInt8 text later))
    (in_two item count (last_items item count text) later)
    (trans
      (List UInt8)
      (octets_of
        (go_back item (last_items item count text) (take_back item later (AtTheEnd count))))
      (octets_of (go_back item text (take_back item later (AtTheEnd count))))
      (last_items item count (list_append UInt8 text later))
      (enough_before
        item
        count
        text
        (steps_over item later)
        (take_back item later (AtTheEnd count))
        (want_is_ahead item later count))
      (sym
        (List UInt8)
        (last_items item count (list_append UInt8 text later))
        (octets_of (go_back item text (take_back item later (AtTheEnd count))))
        (in_two item count text later)))

theorem in_two
      (item : Item) (count : Int) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (last_items item count (list_append UInt8 a b))
        (octets_of (go_back item a (take_back item b (AtTheEnd count)))) =
  cong
    Taken
    (List UInt8)
    (take_back item (list_append UInt8 a b) (AtTheEnd count))
    (go_back item a (take_back item b (AtTheEnd count)))
    octets_of
    (back_in_two item a b (AtTheEnd count))

theorem enough_before
      (item : Item) (count : Int) (text : List UInt8) (steps : Nat) (taken : Taken)
    : Equal Want (want_of taken) (ahead steps (AtTheEnd count))
      → Equal
        (List UInt8)
        (octets_of (go_back item (last_items item count text) taken))
        (octets_of (go_back item text taken)) =
  match taken {
    MkTaken want octets ↦
      λreached.
        trans
          (List UInt8)
          (octets_of (taken_onto (take_back item (last_items item count text) want) octets))
          (list_append
            UInt8
            (octets_of (take_back item (last_items item count text) want))
            octets)
          (octets_of (taken_onto (take_back item text want) octets))
          (sym
            (List UInt8)
            (list_append
              UInt8
              (octets_of (take_back item (last_items item count text) want))
              octets)
            (octets_of (taken_onto (take_back item (last_items item count text) want) octets))
            (onto_octets (take_back item (last_items item count text) want) octets))
          (trans
            (List UInt8)
            (list_append
              UInt8
              (octets_of (take_back item (last_items item count text) want))
              octets)
            (list_append UInt8 (octets_of (take_back item text want)) octets)
            (octets_of (taken_onto (take_back item text want) octets))
            (cong
              (List UInt8)
              (List UInt8)
              (octets_of (take_back item (last_items item count text) want))
              (octets_of (take_back item text want))
              (λtext_before. list_append UInt8 text_before octets)
              (J
                (λat _.
                  Equal
                    (List UInt8)
                    (octets_of (take_back item (last_items item count text) at))
                    (octets_of (take_back item text at)))
                (taken_is_enough item text steps (AtTheEnd count))
                (sym Want want (ahead steps (AtTheEnd count)) reached)))
            (onto_octets (take_back item text want) octets))
  }
```

`held` is what the tool keeps after some pieces have arrived, the newest first. Each
comes with whether the tool trims after it.

```ken
data Arrival = MkArrival Bytes Bool

fn held (item : Item) (count : Int) (arrivals : List Arrival) : List Bytes =
  match arrivals {
    Nil ↦ Nil Bytes;
    Cons arrival earlier ↦
      match arrival {
        MkArrival piece trimmed ↦
          match trimmed {
            False ↦ Cons Bytes piece (held item count earlier);
            True ↦ needed item (Cons Bytes piece (held item count earlier)) (AtTheEnd count)
          }
      }
  }

fn arrived (arrivals : List Arrival) : List UInt8 =
  match arrivals {
    Nil ↦ Nil UInt8;
    Cons arrival earlier ↦
      match arrival {
        MkArrival piece _ ↦ list_append UInt8 (arrived earlier) (bytes_to_list piece)
      }
  }

theorem held_is_enough
      (item : Item) (count : Int) (arrivals : List Arrival)
    : (later : List UInt8)
      → Equal
        (List UInt8)
        (last_items item count (list_append UInt8 (in_order (held item count arrivals)) later))
        (last_items item count (list_append UInt8 (arrived arrivals) later)) =
  match arrivals {
    Nil ↦ λlater. Refl;
    Cons arrival earlier ↦
      match arrival {
        MkArrival piece trimmed ↦
          match trimmed {
            False ↦
              piece_joins
                item
                count
                (in_order (held item count earlier))
                (arrived earlier)
                (bytes_to_list piece)
                (held_is_enough item count earlier);
            True ↦
              λlater.
                trans
                  (List UInt8)
                  (last_items
                    item
                    count
                    (list_append
                      UInt8
                      (in_order
                        (needed
                          item
                          (Cons Bytes piece (held item count earlier))
                          (AtTheEnd count)))
                      later))
                  (last_items
                    item
                    count
                    (list_append
                      UInt8
                      (list_append
                        UInt8
                        (in_order (held item count earlier))
                        (bytes_to_list piece))
                      later))
                  (last_items
                    item
                    count
                    (list_append
                      UInt8
                      (list_append UInt8 (arrived earlier) (bytes_to_list piece))
                      later))
                  (trimming_is_safe
                    item
                    count
                    (Cons Bytes piece (held item count earlier))
                    later)
                  (piece_joins
                    item
                    count
                    (in_order (held item count earlier))
                    (arrived earlier)
                    (bytes_to_list piece)
                    (held_is_enough item count earlier)
                    later)
          }
      }
  }

theorem piece_joins
      (item : Item)
      (count : Int)
      (a : List UInt8)
      (b : List UInt8)
      (piece : List UInt8)
      (same : (later : List UInt8)
        → Equal
        (List UInt8)
        (last_items item count (list_append UInt8 a later))
        (last_items item count (list_append UInt8 b later)))
      (later : List UInt8)
    : Equal
        (List UInt8)
        (last_items item count (list_append UInt8 (list_append UInt8 a piece) later))
        (last_items item count (list_append UInt8 (list_append UInt8 b piece) later)) =
  trans
    (List UInt8)
    (last_items item count (list_append UInt8 (list_append UInt8 a piece) later))
    (last_items item count (list_append UInt8 a (list_append UInt8 piece later)))
    (last_items item count (list_append UInt8 (list_append UInt8 b piece) later))
    (cong
      (List UInt8)
      (List UInt8)
      (list_append UInt8 (list_append UInt8 a piece) later)
      (list_append UInt8 a (list_append UInt8 piece later))
      (last_items item count)
      ((proof assoc for list_append) UInt8 a piece later))
    (trans
      (List UInt8)
      (last_items item count (list_append UInt8 a (list_append UInt8 piece later)))
      (last_items item count (list_append UInt8 b (list_append UInt8 piece later)))
      (last_items item count (list_append UInt8 (list_append UInt8 b piece) later))
      (same (list_append UInt8 piece later))
      (cong
        (List UInt8)
        (List UInt8)
        (list_append UInt8 b (list_append UInt8 piece later))
        (list_append UInt8 (list_append UInt8 b piece) later)
        (last_items item count)
        (sym
          (List UInt8)
          (list_append UInt8 (list_append UInt8 b piece) later)
          (list_append UInt8 b (list_append UInt8 piece later))
          ((proof assoc for list_append) UInt8 b piece later))))

theorem trimming_is_safe
      (item : Item) (count : Int) (pieces : List Bytes) (later : List UInt8)
    : Equal
        (List UInt8)
        (last_items
          item
          count
          (list_append UInt8 (in_order (needed item pieces (AtTheEnd count))) later))
        (last_items item count (list_append UInt8 (in_order pieces) later)) =
  trans
    (List UInt8)
    (last_items
      item
      count
      (list_append UInt8 (in_order (needed item pieces (AtTheEnd count))) later))
    (last_items item count (list_append UInt8 (last_items item count (in_order pieces)) later))
    (last_items item count (list_append UInt8 (in_order pieces) later))
    (cong
      (List UInt8)
      (List UInt8)
      (in_order (needed item pieces (AtTheEnd count)))
      (last_items item count (in_order pieces))
      (λtext. last_items item count (list_append UInt8 text later))
      (needed_is_last item pieces (AtTheEnd count)))
    (last_of_last item count (in_order pieces) later)

theorem reads_do_not_show
      (item : Item) (count : Int) (arrivals : List Arrival)
    : Equal
        (List UInt8)
        (in_order (needed item (held item count arrivals) (AtTheEnd count)))
        (last_items item count (arrived arrivals)) =
  trans
    (List UInt8)
    (in_order (needed item (held item count arrivals) (AtTheEnd count)))
    (last_items item count (in_order (held item count arrivals)))
    (last_items item count (arrived arrivals))
    (needed_is_last item (held item count arrivals) (AtTheEnd count))
    (trans
      (List UInt8)
      (last_items item count (in_order (held item count arrivals)))
      (last_items
        item
        count
        (list_append UInt8 (in_order (held item count arrivals)) (Nil UInt8)))
      (last_items item count (arrived arrivals))
      (nothing_joins item count (in_order (held item count arrivals)))
      (trans
        (List UInt8)
        (last_items
          item
          count
          (list_append UInt8 (in_order (held item count arrivals)) (Nil UInt8)))
        (last_items item count (list_append UInt8 (arrived arrivals) (Nil UInt8)))
        (last_items item count (arrived arrivals))
        (held_is_enough item count arrivals (Nil UInt8))
        (sym
          (List UInt8)
          (last_items item count (arrived arrivals))
          (last_items item count (list_append UInt8 (arrived arrivals) (Nil UInt8)))
          (nothing_joins item count (arrived arrivals)))))

theorem nothing_joins
      (item : Item) (count : Int) (text : List UInt8)
    : Equal
        (List UInt8)
        (last_items item count text)
        (last_items item count (list_append UInt8 text (Nil UInt8))) =
  cong
    (List UInt8)
    (List UInt8)
    text
    (list_append UInt8 text (Nil UInt8))
    (last_items item count)
    (sym
      (List UInt8)
      (list_append UInt8 text (Nil UInt8))
      text
      ((proof right_unit for list_append) UInt8 text))
```

## From an item on

`-n +N` and `-c +N` skip N - 1 items and write the rest as it comes. Once nothing is
left to skip, a piece is written as it was read.

```ken
-- The items that are still to skip, or none.
data Skip = SkipItems Int | SkipNone

data Rest = MkRest Skip (List UInt8)

fn skip_text (item : Item) (skip : Skip) (text : List UInt8) : Rest =
  match skip {
    SkipNone ↦ MkRest SkipNone text;
    SkipItems count ↦ skip_items item count text
  }

fn skip_items (item : Item) (count : Int) (text : List UInt8) : Rest =
  match text {
    Nil ↦ MkRest (SkipItems count) (Nil UInt8);
    Cons octet rest ↦ skip_octet item (ends_item item octet) count rest
  }

fn skip_octet (item : Item) (ends : Bool) (count : Int) (rest : List UInt8) : Rest =
  match ends {
    False ↦ skip_items item count rest;
    True ↦ skip_ended item (leq_int count 1) count rest
  }

fn skip_ended (item : Item) (last : Bool) (count : Int) (rest : List UInt8) : Rest =
  match last {
    True ↦ MkRest SkipNone rest;
    False ↦ skip_items item (sub_int count 1) rest
  }

-- What to write of a piece, and what is still to skip after it.
data Written = MkWritten Bytes Skip

fn skip_piece (item : Item) (skip : Skip) (piece : Bytes) : Written =
  match skip {
    SkipNone ↦ MkWritten piece SkipNone;
    SkipItems count ↦ rest_as_bytes (skip_items item count (bytes_to_list piece))
  }

fn rest_as_bytes (rest : Rest) : Written =
  match rest {
    MkRest skip octets ↦ MkWritten (list_to_bytes octets) skip
  }
```

`splits_do_not_show` is the law for these: what is written of the pieces, one after
the other, is what `skip_text` leaves of the whole input.

```ken
fn written_in_turn (item : Item) (skip : Skip) (pieces : List Bytes) : List UInt8 =
  match pieces {
    Nil ↦ Nil UInt8;
    Cons piece later ↦ written_then item later (skip_piece item skip piece)
  }

fn written_then (item : Item) (later : List Bytes) (written : Written) : List UInt8 =
  match written {
    MkWritten text skip ↦
      list_append UInt8 (bytes_to_list text) (written_in_turn item skip later)
  }

fn joined (pieces : List Bytes) : List UInt8 =
  match pieces {
    Nil ↦ Nil UInt8;
    Cons piece later ↦ list_append UInt8 (bytes_to_list piece) (joined later)
  }

fn rest_of (rest : Rest) : List UInt8 =
  match rest {
    MkRest _ octets ↦ octets
  }

-- What is left of one text and of another that follows it.
fn rest_then (item : Item) (rest : Rest) (later : List UInt8) : List UInt8 =
  match rest {
    MkRest skip octets ↦ list_append UInt8 octets (rest_of (skip_text item skip later))
  }

theorem splits_do_not_show
      (item : Item) (pieces : List Bytes)
    : (skip : Skip)
      → Equal
        (List UInt8)
        (written_in_turn item skip pieces)
        (rest_of (skip_text item skip (joined pieces))) =
  match pieces {
    Nil ↦
      λskip.
        match skip {
          SkipNone ↦ Proved;
          SkipItems _ ↦ Proved
        };
    Cons piece later ↦
      λskip.
        match skip {
          SkipNone ↦
            cong
              (List UInt8)
              (List UInt8)
              (written_in_turn item SkipNone later)
              (joined later)
              (list_append UInt8 (bytes_to_list piece))
              (splits_do_not_show item later SkipNone);
          SkipItems count ↦
            trans
              (List UInt8)
              (written_then
                item
                later
                (rest_as_bytes (skip_items item count (bytes_to_list piece))))
              (rest_then item (skip_items item count (bytes_to_list piece)) (joined later))
              (rest_of
                (skip_items
                  item
                  count
                  (list_append UInt8 (bytes_to_list piece) (joined later))))
              (piece_then
                item
                later
                (splits_do_not_show item later)
                (skip_items item count (bytes_to_list piece)))
              (skip_in_two item (bytes_to_list piece) (joined later) count)
        }
  }

theorem piece_then
      (item : Item)
      (later : List Bytes)
      (same : (skip : Skip)
        → Equal
        (List UInt8)
        (written_in_turn item skip later)
        (rest_of (skip_text item skip (joined later))))
      (rest : Rest)
    : Equal
        (List UInt8)
        (written_then item later (rest_as_bytes rest))
        (rest_then item rest (joined later)) =
  match rest {
    MkRest skip octets ↦
      trans
        (List UInt8)
        (list_append
          UInt8
          (bytes_to_list (list_to_bytes octets))
          (written_in_turn item skip later))
        (list_append UInt8 octets (written_in_turn item skip later))
        (list_append UInt8 octets (rest_of (skip_text item skip (joined later))))
        (cong
          (List UInt8)
          (List UInt8)
          (bytes_to_list (list_to_bytes octets))
          octets
          (λtext. list_append UInt8 text (written_in_turn item skip later))
          (list_bytes_roundtrip octets))
        (cong
          (List UInt8)
          (List UInt8)
          (written_in_turn item skip later)
          (rest_of (skip_text item skip (joined later)))
          (list_append UInt8 octets)
          (same skip))
  }

theorem skip_in_two
      (item : Item) (a : List UInt8) (b : List UInt8)
    : (count : Int)
      → Equal
        (List UInt8)
        (rest_then item (skip_items item count a) b)
        (rest_of (skip_items item count (list_append UInt8 a b))) =
  match a {
    Nil ↦ λcount. Refl;
    Cons octet rest ↦
      λcount.
        skip_octet_in_two item rest b (skip_in_two item rest b) count (ends_item item octet)
  }

theorem skip_octet_in_two
      (item : Item)
      (rest : List UInt8)
      (b : List UInt8)
      (same : (count : Int)
        → Equal
        (List UInt8)
        (rest_then item (skip_items item count rest) b)
        (rest_of (skip_items item count (list_append UInt8 rest b))))
      (count : Int)
      (ends : Bool)
    : Equal
        (List UInt8)
        (rest_then item (skip_octet item ends count rest) b)
        (rest_of (skip_octet item ends count (list_append UInt8 rest b))) =
  match ends {
    False ↦ same count;
    True ↦ skip_ended_in_two item rest b same count (leq_int count 1)
  }

theorem skip_ended_in_two
      (item : Item)
      (rest : List UInt8)
      (b : List UInt8)
      (same : (count : Int)
        → Equal
        (List UInt8)
        (rest_then item (skip_items item count rest) b)
        (rest_of (skip_items item count (list_append UInt8 rest b))))
      (count : Int)
      (last : Bool)
    : Equal
        (List UInt8)
        (rest_then item (skip_ended item last count rest) b)
        (rest_of (skip_ended item last count (list_append UInt8 rest b))) =
  match last {
    True ↦ Refl;
    False ↦ same (sub_int count 1)
  }
```

## The operands in turn

A file that cannot be opened is reported and has no header. One that opens and
cannot be read, such as a directory, has a header and a message. The run goes on
after both, but for one case: as in GNU, a failed read ends the run with `-c`, and
with `-n +N` where nothing is skipped. The first header has no empty line before it.

```ken
-- The item, which part to write, whether to write headers, and whether a failed read
-- ends the run.
data Plan = MkPlan Item Amount Bool Bool

-- GNU goes on after a read that fails while it looks for the start. It looks for the
-- start of an octet only if a file has no such offset.
fn failure_ends_run (counted : Counted) (amount : Amount) : Bool =
  match counted {
    Octets ↦
      match amount {
        FromEnd count ↦ leq_int count largest_offset;
        FromStart number ↦ leq_int (sub_int number 1) largest_offset
      };
    Lines ↦
      match amount {
        FromEnd _ ↦ False;
        FromStart number ↦ leq_int number 1
      }
  }

-- 2^63 - 1.
const largest_offset : Int = 9223372036854775807

-- Whether a header has been written, whether every operand was fine, and the record
-- of standard output.
data Progress = MkProgress Bool Bool Output

-- One buffer serves every file.
proc tail_buffered
      (cap : Cap APartial) (plan : Plan) (names : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      APartial
      ExitCode
      ExitCode
      block_size
      (λbuffer.
        resource_as_error
          APartial
          ExitCode
          (tail_each cap plan buffer (MkProgress False True nothing_written) names)))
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

proc tail_each
      (cap : Cap APartial)
      (plan : Plan)
      (buffer : BufferHandle)
      (progress : Progress)
      (names : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match names {
    Nil ↦ end_run progress;
    Cons name rest ↦
      host_bind
        APartial
        Went
        ExitCode
        (tail_operand cap plan buffer progress name)
        (λwent.
          match went {
            Halted halt ↦ give_up halt;
            LastOne last ↦ end_run last;
            GoneOn next ↦ tail_each cap plan buffer next rest
          })
  }

proc end_run (progress : Progress) : HostIO APartial ExitCode visits [Console] =
  match progress {
    MkProgress _ fine output ↦ finish fine output
  }

-- After an operand the run goes on, or ends as after the last one, or stops because
-- of standard output.
data Went = GoneOn Progress | LastOne Progress | Halted Halt

proc tail_operand
      (cap : Cap APartial)
      (plan : Plan)
      (buffer : BufferHandle)
      (progress : Progress)
      (name : Bytes)
    : HostIO APartial Went
    visits [FS, Console] =
  match name {
    b"-" ↦
      tail_source
        plan
        (stream_way plan)
        (λ_. readStdinChunk APartial)
        b"standard input"
        progress;
    b"" ↦ failed (cannot_open name IOError.NotFound) progress;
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
          (λfile. resource_as_error APartial Went (tail_file plan name progress buffer file)))
        (λdone.
          match done {
            Err (MkFileError _ _ cause) ↦ failed (cannot_open name cause) progress;
            Ok bracket ↦
              match resource_bracket_end Went bracket {
                ResourceReleased went ↦ host_pure APartial Went went;
                ResourceUnreleased went e ↦ not_closed name e went;
                ResourceNoValue e ↦ not_closed name e (GoneOn progress)
              }
          })
  }

proc tail_file
      (plan : Plan)
      (name : Bytes)
      (progress : Progress)
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial Went
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError FileMetadata)
    Went
    (resourceMetadata APartial file)
    (λdescribed.
      tail_source
        plan
        (file_way plan (known_size described))
        (read_file file buffer)
        name
        progress)

-- Failing to close a file is reported as failing to read it.
proc not_closed
      (name : Bytes) (e : ResourceError) (went : Went)
    : HostIO APartial Went
    visits [Console] =
  match went {
    Halted halt ↦ host_pure APartial Went (Halted halt);
    LastOne progress ↦ host_pure APartial Went (LastOne progress);
    GoneOn progress ↦ failed (cannot_read name (resource_reason e)) progress
  }

-- Writes the header and then the wanted part of one source.
proc tail_source
      (plan : Plan) (way : Way) (source : Source) (name : Bytes) (progress : Progress)
    : HostIO APartial Went
    visits [FS, Console] =
  match plan {
    MkPlan item _ headers ends_run ↦
      match progress {
        MkProgress headed fine output ↦
          host_bind
            APartial
            (Result Halt Output)
            Went
            (match headers {
              False ↦ host_pure APartial (Result Halt Output) (Ok Halt Output output);
              True ↦ put (header headed name) output
            })
            (λput_header.
              match put_header {
                Err halt ↦ host_pure APartial Went (Halted halt);
                Ok ready ↦
                  host_bind
                    APartial
                    Copied
                    Went
                    (go_way item source way ready)
                    (λcopied.
                      match copied {
                        CopyHalted halt ↦ host_pure APartial Went (Halted halt);
                        MkCopied last problem ↦
                          let next : Progress =
                            MkProgress (bool_or headed headers) fine last
                          in
                            match problem {
                              None ↦ host_pure APartial Went (GoneOn next);
                              Some why ↦ not_read ends_run (cannot_read name why) next
                            }
                      })
              })
      }
  }

fn header (headed : Bool) (name : Bytes) : Bytes =
  bytes_concat
    (match headed {
      False ↦ b"";
      True ↦ b"\n"
    })
    (around b"==> " name b" <==\n")

proc not_read
      (ends_run : Bool) (problem : Bytes) (progress : Progress)
    : HostIO APartial Went
    visits [Console] =
  host_bind
    APartial
    Went
    Went
    (failed problem progress)
    (λwent.
      host_pure
        APartial
        Went
        (match went {
          Halted halt ↦ went;
          LastOne _ ↦ went;
          GoneOn next ↦
            match ends_run {
              False ↦ went;
              True ↦ LastOne next
            }
        }))

proc failed (problem : Bytes) (progress : Progress) : HostIO APartial Went visits [Console] =
  match progress {
    MkProgress headed _ output ↦
      host_bind
        APartial
        (Result IOError Unit)
        Went
        (report problem)
        (λ_. host_pure APartial Went (GoneOn (MkProgress headed False (with_message output))))
  }

fn cannot_open (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (around b"cannot open " (shell_escape_always_bytes name) b" for reading: ")
    (io_error_text cause)

fn cannot_read (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"error reading " (shell_escape_always_bytes name) b": ") why
```

## Reading

There are three ways to the text that is wanted:

- **Copy.** Every `+N`, and the last octets of a large file. A file is read from an
  offset, so `-c` never reads what it skips. The lines of a file and all items of
  standard input are skipped as they are read. The tool holds one chunk.
- **Hold.** The last items of standard input, or of a file of at most 4096
  octets. The tool keeps chunks and trims them with `needed` when at least 16
  have come since it last did, and at least as many as it then kept. So it holds
  at most twice what may still be written and 64 KiB, and no octet is scanned
  often.
- **Look back.** The last lines of a larger file. Blocks of 4096 octets are read
  from the end until `take_back` finds the start. That part of its block is
  written, and the file is copied from the end of the block on. So the tool
  holds one block here, however many lines are wanted. A last line that has
  grown since is written as it is then.

A size of 0 can mean that the system does not say, as for the files in `/proc`, and a
few files give a size of 4096 whatever they hold. That is why a file up to that size
is held. If a block comes back shorter than the size promised, the file is held too,
from its start.

The last octet that a file can have is at the offset 2^63 - 2. Linux refuses a
read whose offset and length together pass 2^63 - 1, and any read at that
offset. So `read_file` asks for fewer octets there. At the end it reads the last
octet instead and drops it, since a folder must still fail to be read. `-c +N`
starts at the octet N of any file, and N may be of any size.

```ken
const block_size : Int = 4096

data Way = Copy Skip Int | Hold Int | LookBack Int Int

fn stream_way (plan : Plan) : Way =
  match plan {
    MkPlan _ amount _ _ ↦
      match amount {
        FromStart number ↦ Copy (skip_before number) 0;
        FromEnd count ↦ Hold count
      }
  }

fn skip_before (number : Int) : Skip =
  match leq_int number 1 {
    True ↦ SkipNone;
    False ↦ SkipItems (sub_int number 1)
  }

fn file_way (plan : Plan) (size : Int) : Way =
  match plan {
    MkPlan item amount _ _ ↦
      match item {
        EachOctet ↦
          match amount {
            FromStart number ↦ Copy SkipNone (at_least_0 (sub_int number 1));
            FromEnd count ↦
              match leq_int size block_size {
                True ↦ Hold count;
                False ↦ Copy SkipNone (at_least_0 (sub_int size count))
              }
          };
        Through _ ↦
          match amount {
            FromStart _ ↦ stream_way plan;
            FromEnd count ↦
              match leq_int size block_size {
                True ↦ Hold count;
                False ↦ LookBack count size
              }
          }
      }
  }

fn at_least_0 (number : Int) : Int =
  match leq_int number 0 {
    True ↦ 0;
    False ↦ number
  }

-- 0 if the file does not have a size to go by.
fn known_size (described : Result ResourceError FileMetadata) : Int =
  match described {
    Err _ ↦ 0;
    Ok metadata ↦
      match metadata_kind metadata {
        FileKind.KFile ↦ metadata_size metadata;
        FileKind.KDirectory ↦ 0;
        FileKind.KFifo ↦ 0;
        FileKind.KSocket ↦ 0;
        FileKind.KBlockDevice ↦ 0;
        FileKind.KCharDevice ↦ 0;
        FileKind.KSymlink ↦ 0;
        FileKind.KOther ↦ 0
      }
  }

-- Reads the chunk at an offset. Standard input ignores the offset.
const Source : Type = Int → HostIO APartial InputChunk

proc read_file
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (offset : Int)
    : HostIO APartial InputChunk
    visits [FS] =
  let left : Int =
    sub_int largest_offset offset
  in
    match leq_int block_size left {
      True ↦ readFileChunk APartial file buffer offset;
      False ↦
        match leq_int left 0 {
          True ↦
            host_bind
              APartial
              InputChunk
              InputChunk
              (read_last file buffer (sub_int largest_offset 1) 1)
              (λobserved. host_pure APartial InputChunk (no_octets observed));
          False ↦ read_last file buffer offset left
        }
    }

fn no_octets (observed : InputChunk) : InputChunk =
  match observed {
    InputEnd ↦ observed;
    InputOctets _ ↦ InputEnd;
    InputFailed _ ↦ observed
  }

-- Reads at most `count` octets, as `readFileChunk` reads a whole buffer.
proc read_last
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (count : Int)
    : HostIO APartial InputChunk
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError ReadProgress)
    InputChunk
    (readAt APartial file offset buffer (MkBufferWindow 0 count))
    (λobserved.
      match observed {
        Err error ↦ host_pure APartial InputChunk (InputFailed error);
        Ok ReadProgress.ReadEof ↦ host_pure APartial InputChunk InputEnd;
        Ok (ReadProgress.ReadSome span _) ↦
          host_bind
            APartial
            (Result ResourceError Bytes)
            InputChunk
            (spanBytes APartial buffer span)
            (λfrozen.
              host_pure
                APartial
                InputChunk
                (match frozen {
                  Err error ↦ InputFailed error;
                  Ok octets ↦ InputOctets octets
                }))
      })

-- The record of standard output, and why a read failed. Or standard output ended the
-- run.
data Copied = MkCopied Output (Option Bytes) | CopyHalted Halt

proc go_way
      (item : Item) (source : Source) (way : Way) (output : Output)
    : HostIO APartial Copied
    visits [FS, Console] =
  match way {
    Copy skip offset ↦ copy item source skip offset output;
    Hold count ↦ hold item count source output;
    LookBack count size ↦
      host_bind
        APartial
        Found
        Copied
        (look_back item count source size)
        (λfound.
          match found {
            Shrunk ↦ hold item count source output;
            Unread why ↦ host_pure APartial Copied (MkCopied output (Some Bytes why));
            MkFound text offset ↦
              host_bind
                APartial
                (Result Halt Output)
                Copied
                (put text output)
                (λsent.
                  match sent {
                    Err halt ↦ host_pure APartial Copied (CopyHalted halt);
                    Ok next ↦ copy item source SkipNone offset next
                  })
          })
  }
```

Each way is a loop of `repeat_turns` from `Capability.System.IO`, with its bound of
2^54 reads. A `withResource` or `withBuffer` whose release fails keeps the body's
error but not its value, so every body here returns its result with
`resource_as_error`.

```ken
-- What is still to skip, the offset of the next read, and the record of standard
-- output.
data Copying = MkCopying Skip Int Output

proc copy
      (item : Item) (source : Source) (skip : Skip) (offset : Int) (output : Output)
    : HostIO APartial Copied
    visits [FS, Console] =
  host_bind
    APartial
    (Turn Copying Copied)
    Copied
    (repeat_turns
      APartial
      Copying
      Copied
      (copy_turn item source)
      loop_doublings
      (MkCopying skip offset output))
    (λturn.
      host_pure
        APartial
        Copied
        (match turn {
          Done copied ↦ copied;
          Again (MkCopying _ _ last) ↦ MkCopied last (Some Bytes too_long)
        }))

const too_long : Bytes = b"File too large"

proc copy_turn
      (item : Item) (source : Source) (copying : Copying)
    : HostIO APartial (Turn Copying Copied)
    visits [FS, Console] =
  match copying {
    MkCopying skip offset output ↦
      host_bind
        APartial
        InputChunk
        (Turn Copying Copied)
        (source offset)
        (λobserved.
          match observed {
            InputEnd ↦ copied (MkCopied output (None Bytes));
            InputFailed e ↦ copied (MkCopied output (Some Bytes (resource_reason e)));
            InputOctets chunk ↦
              match skip_piece item skip chunk {
                MkWritten text still ↦
                  host_bind
                    APartial
                    (Result Halt Output)
                    (Turn Copying Copied)
                    (put text output)
                    (λsent.
                      match sent {
                        Err halt ↦ copied (CopyHalted halt);
                        Ok last ↦
                          host_pure
                            APartial
                            (Turn Copying Copied)
                            (Again
                              Copying
                              Copied
                              (MkCopying still (add_int offset (bytes_length chunk)) last))
                      })
              }
          })
  }

fn copied (value : Copied) : HostIO APartial (Turn Copying Copied) =
  host_pure APartial (Turn Copying Copied) (Done Copying Copied value)

-- The chunks that are held, the newest first, how many came since they were trimmed,
-- at how many to trim them again, and the offset of the next read.
data Holding = MkHolding (List Bytes) Int Int Int

-- What is left to write, the oldest first, or why a read failed.
data HeldParts = MkHeldParts (List Bytes) | HoldFailed Bytes

proc hold
      (item : Item) (count : Int) (source : Source) (output : Output)
    : HostIO APartial Copied
    visits [FS, Console] =
  host_bind
    APartial
    (Turn Holding HeldParts)
    Copied
    (repeat_turns
      APartial
      Holding
      HeldParts
      (hold_turn item count source)
      loop_doublings
      (MkHolding (Nil Bytes) 0 fewest_new 0))
    (λturn.
      match turn {
        Again _ ↦ host_pure APartial Copied (MkCopied output (Some Bytes too_long));
        Done (HoldFailed why) ↦ host_pure APartial Copied (MkCopied output (Some Bytes why));
        Done (MkHeldParts parts) ↦ put_each parts output
      })

const fewest_new : Int = 16

proc hold_turn
      (item : Item) (count : Int) (source : Source) (holding : Holding)
    : HostIO APartial (Turn Holding HeldParts)
    visits [FS, Console] =
  match holding {
    MkHolding pieces new limit offset ↦
      host_bind
        APartial
        InputChunk
        (Turn Holding HeldParts)
        (source offset)
        (λobserved.
          host_pure
            APartial
            (Turn Holding HeldParts)
            (match observed {
              InputEnd ↦
                Done
                  Holding
                  HeldParts
                  (MkHeldParts
                    (turned Bytes (needed item pieces (AtTheEnd count)) (Nil Bytes)));
              InputFailed e ↦ Done Holding HeldParts (HoldFailed (resource_reason e));
              InputOctets chunk ↦
                Again
                  Holding
                  HeldParts
                  (held_with
                    item
                    count
                    (Cons Bytes chunk pieces)
                    (add_int new 1)
                    limit
                    (add_int offset (bytes_length chunk)))
            }))
  }

fn held_with
      (item : Item) (count : Int) (pieces : List Bytes) (new : Int) (limit : Int) (offset : Int)
    : Holding =
  match leq_int limit new {
    False ↦ MkHolding pieces new limit offset;
    True ↦ trimmed_to (needed item pieces (AtTheEnd count)) offset
  }

fn trimmed_to (pieces : List Bytes) (offset : Int) : Holding =
  MkHolding pieces 0 (at_least_new (how_many 0 pieces)) offset

fn at_least_new (number : Int) : Int =
  match leq_int number fewest_new {
    True ↦ fewest_new;
    False ↦ number
  }

fn how_many (counted : Int) (pieces : List Bytes) : Int =
  match pieces {
    Nil ↦ counted;
    Cons _ rest ↦ how_many (add_int counted 1) rest
  }

proc put_each (parts : List Bytes) (output : Output) : HostIO APartial Copied visits [Console] =
  match parts {
    Nil ↦ host_pure APartial Copied (MkCopied output (None Bytes));
    Cons part later ↦
      host_bind
        APartial
        (Result Halt Output)
        Copied
        (put part output)
        (λsent.
          match sent {
            Err halt ↦ host_pure APartial Copied (CopyHalted halt);
            Ok next ↦ put_each later next
          })
  }

-- What is wanted before an offset, and that offset.
data Looking = MkLooking Want Int

-- The part of a block that is wanted, and the offset at which the block ends. Or the
-- file is shorter than its size was, or a read failed.
data Found = MkFound Bytes Int | Shrunk | Unread Bytes

proc look_back
      (item : Item) (count : Int) (source : Source) (size : Int)
    : HostIO APartial Found
    visits [FS, Console] =
  host_bind
    APartial
    (Turn Looking Found)
    Found
    (repeat_turns
      APartial
      Looking
      Found
      (look_turn item source)
      loop_doublings
      (MkLooking (AtTheEnd count) size))
    (λturn.
      host_pure
        APartial
        Found
        (match turn {
          Done found ↦ found;
          Again _ ↦ Unread too_long
        }))

proc look_turn
      (item : Item) (source : Source) (looking : Looking)
    : HostIO APartial (Turn Looking Found)
    visits [FS, Console] =
  match looking {
    MkLooking want end ↦
      let start : Int =
        at_least_0 (sub_int end block_size)
      in
        match leq_int end 0 {
          True ↦ host_pure APartial (Turn Looking Found) (Done Looking Found (MkFound b"" 0));
          False ↦
            host_bind
              APartial
              InputChunk
              (Turn Looking Found)
              (source start)
              (λobserved.
                host_pure
                  APartial
                  (Turn Looking Found)
                  (match observed {
                    InputEnd ↦ Done Looking Found Shrunk;
                    InputFailed e ↦ Done Looking Found (Unread (resource_reason e));
                    InputOctets chunk ↦
                      match bytes_slice chunk 0 (sub_int end start) {
                        None ↦ Done Looking Found Shrunk;
                        Some block ↦
                          looked (take_back item (bytes_to_list block) want) start end
                      }
                  }))
        }
  }

fn looked (taken : Taken) (start : Int) (end : Int) : Turn Looking Found =
  match taken {
    MkTaken want octets ↦
      match want {
        AtTheEnd _ ↦ Again Looking Found (MkLooking want start);
        Inside left ↦
          match left {
            ItemsLeft _ ↦ Again Looking Found (MkLooking want start);
            AllFound ↦ Done Looking Found (MkFound (list_to_bytes octets) end)
          }
      }
  }
```

## Output and messages

Text that standard output refuses is recorded as in
`Capability.System.ErrorText`, and the run goes on. The end of the run reports
the loss as `tail: write error`, with the reason unless a message came after the
last lost text.

GNU collects its output in 4096 octets. When more than that is lost at once, it
says `tail: error writing 'standard output'` and ends the run there. So the
record also counts the octets since the last message. If the reader of a pipe has
gone, the run ends at once and nothing is printed.

```ken
data Output = MkOutput Int LostOutput

const nothing_written : Output = MkOutput 0 NoneLost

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
          match leq_int 4096 total {
            True ↦ Err Halt Output (Refused cause);
            False ↦ Ok Halt Output (MkOutput total lost)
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
    Refused cause ↦
      complain (bytes_concat b"error writing 'standard output': " (io_error_text cause))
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

proc report (message : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"tail: " message b"\n"))

proc complain (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))

fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (after_it : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after_it)
```

## Exit codes

- **0:** The wanted part of every operand was written, or `--help` or `--version` was
  printed.
- **1:** An option was refused, an operand could not be opened or read, or
  standard output refused a write.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. All but the last two have test
rows:

- **Following a file.** `-f`, `-F` and `--follow` are read and checked, and then
  the run ends with `following a file is not supported` and exit 1. No file is
  opened.
- **Exactly 4096 octets that are lost at once** are reported at once. GNU does
  that too when they are the text of one operand and nothing came before. When
  they include a header or a second operand, it says `write error` at the end.
- **`-c +N` beyond the last offset of the file system** prints nothing, as for
  any N after the end of the file. Up to N = 2^63, GNU reports
  `cannot seek to relative offset` and ends the run with exit 1. On ext4 that
  starts at 16 TiB. The host does not say where the limit is.
- **The last octets below 2^63.** `-c +N` that starts there writes them. GNU asks
  for a whole buffer, which Linux refuses there, and so it reports
  `error reading 'f': Invalid argument` with exit 1. Few file systems hold such
  a file; tmpfs does.
- **A `-s` below 0 that C rounds to 0**, such as `-1e-400`, is refused. GNU
  takes it.
- **`--help` and `--version`** print this tool's own text.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leads out of that directory fail with
  `Capability denied`. GNU follows them.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **A named pipe** prints `error reading 'p': Illegal seek`, because a file is
  read at an offset. GNU reads it. Standard input may be a pipe.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.
- **Standard input is read from where it stands to its end,** also when it is a
  file. GNU looks for the last lines from the end of that file. Both write the
  same and leave the file at its end.
- **Sizes out of reach.** After `2^54` reads the tool prints `File too large`
  and exits 1. No file is that long, since a full read has 4096 octets and a
  file has fewer than 2^63. A pipe can give one octet at a time, and then a read
  takes about 5 ms, so the end is about three million years away. That is why
  this one has no row.

## Time and memory

One run each with a debug build of `ken`, on a busy machine, of lines of 32
octets. The time is processor time, and about 14 s of each run is checking the
program. Every output equalled GNU's.

| Arguments | Input | Time | Peak memory |
|---|---|---:|---:|
| `-n 0` | file, 64 KiB | 14 s | 86 MiB |
| `-n 10` | file, 64 KiB | 16 s | 90 MiB |
| `-n 10` | file, 1 MiB | 16 s | 89 MiB |
| `-n 1000` | file, 1 MiB | 21 s | 92 MiB |
| `-n 99999999999` | file, 256 KiB | 67 s | 91 MiB |
| `-c 100000` | file, 256 KiB | 17 s | 89 MiB |
| `-n +2` | file, 64 KiB | 16 s | 90 MiB |
| `-n +2` | file, 256 KiB | 20 s | 89 MiB |
| `-n 10` | pipe, 1 MiB | 26 s | 89 MiB |
| `-n 99999999999` | pipe, 256 KiB | 134 s | 91 MiB |
| `-c 100000` | pipe, 256 KiB | 79 s | 90 MiB |

A block that is scanned costs about 0.8 s, which is the interpreter's cost for a
list cell and a few calls for each octet. `-n N` of a file scans the blocks that
hold the last N lines, and `-c N` of a file scans none. From a pipe, the blocks
that are held are scanned again each time they have doubled, and once at the
end.

## Authoring findings

- **`Data.Text.Lines` serves `-n N` only.** Its `tail_step` ends a line at an
  LF, so it cannot serve `-z`, and its count is a `Nat`, which would have to be
  built from the digits of N. It also goes from the first octet to the last, and
  a scan from the end needs the other direction. So `take_back` is written here,
  for lines and octets alike.
- **No arithmetic on `Int` can be proved.** The catalog has the order laws of
  `Int` and none for `add_int` or `sub_int`. So the laws here compare how often
  a count was lowered and never the counts, and that `-c N` of a file starts at
  its size less N is not proved.
- **Three loops are written out.** `repeat_turns` takes a state and a result
  type, so the state of each loop needs a type of its own.
- **Copied code.** The option loop, the numbers and the messages follow
  `examples/head`, and the environment `examples/uniq`. No catalog package holds
  an option parser.
- **There is no native program.** `ken native-build` checks the tool, and after
  about four minutes of processor time it refuses:

  ```text
  error[E0079]: ken native-build: unsupported checked-core expression lowering
  for decl:native-program::tail_each [host_computation_as_data]: the call at
  checked path [...] performs a HostIO computation where it is built; native code
  cannot keep the computation as data
  ```

  The tool runs in the interpreter and makes no native claim.
