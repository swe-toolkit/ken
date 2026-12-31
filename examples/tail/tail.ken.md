# `tail`: write the last part of files

`tail [OPTION]... [FILE]...` writes the last 10 lines of each FILE, as GNU `tail`
9.7 does with `LC_ALL=C`. With more than one FILE, a header with its name comes
before each. With no FILE, or where FILE is `-`, it reads standard input. FILE is
any path:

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
| `-f`, `--follow` | go on writing what is added to each FILE |
| `--follow=name` | the same, for the file that FILE names at the time |
| `-F` | `--follow=name --retry` |
| `--retry` | look again for a FILE that cannot be opened |
| `-s N`, `--sleep-interval=N` | wait N seconds between two looks at the files; 1 without it |
| `--max-unchanged-stats=N` | check N and ignore it |
| `--pid=PID` | print a warning; with `-f`, refused |
| `--help`, `--version` | print this tool's text and exit |

A line keeps its end, and text after the last end is a line too. N can be of any
size, and a large N costs no more than a small one that asks for the same text.
A large file is [read from its end](#reading). What is written [does not depend on
how the input arrives in pieces](#where-the-reads-split-does-not-show), and that is
proved here. So is [what one look at a file does](#one-look-at-a-file) while the tool
follows it.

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
12. [One look at a file](#one-look-at-a-file)
13. [Following](#following)
14. [Output and messages](#output-and-messages)
15. [Exit codes](#exit-codes)
16. [Divergences from GNU](#divergences-from-gnu)
17. [Time and memory](#time-and-memory)
18. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it.

If `POSIXLY_CORRECT` is in the environment, even empty, the first operand ends the
options. `_POSIX2_VERSION` says which [old forms](#the-old-form) the first
argument may have. If it is a number from 200112 to 200808, `+N` is a file name.
Only if it is below 200112 are a lone `-` and `-c` old forms.

```ken
program capabilities FS APartial "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_fs, host_pure)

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
    readNextChunk,
    readStdinChunk,
    repeat_turns,
    spanBytes)

import Capability.System.Resource
  (ResourceBracketResult,
    ResourceEnd,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resourceMetadata,
    release,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Capability.Time.Monotonic (monotonic_now, sleep_until)

import Core.Classes.LawfulClasses
  (DecEq_instance_Bytes, DecEq_instance_UInt8, bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (contains, filter, list_append)

import Data.Filesystem.Metadata
  (metadata_device_major,
    metadata_device_minor,
    metadata_inode,
    metadata_kind,
    metadata_size,
    metadata_special_major,
    metadata_special_minor)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_operand_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console, Clock] =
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

-- Which first arguments are read in the old way: all of them, all but a lone `-` and
-- `-c`, or of those only the ones with a `-`.
data OldForms = EveryForm | NoBareForm | OnlyMinus

-- Whether an operand ends the options, and the old forms.
data Rules = MkRules Bool OldForms

fn rules_of (env : List (Prod Bytes Bytes)) : Rules =
  MkRules
    (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
    (match environment_value b"_POSIX2_VERSION" env {
      None ↦ NoBareForm;
      Some text ↦
        match version_of text {
          None ↦ NoBareForm;
          Some version ↦
            match leq_int version 200111 {
              True ↦ EveryForm;
              False ↦
                match leq_int 200809 version {
                  True ↦ NoBareForm;
                  False ↦ OnlyMinus
                }
            }
        }
    })

-- A version may have a `-`, which makes it an early one.
fn version_of (text : Bytes) : Option Int =
  match whole_number text {
    Some version ↦ Some Int version;
    None ↦
      match without_blanks (bytes_to_list text) {
        Nil ↦ None Int;
        Cons first rest ↦
          match first {
            45 ↦
              match read_digits False 0 rest {
                MkDigits started number after ↦
                  match after {
                    Nil ↦
                      match started {
                        True ↦ Some Int (sub_int 0 number);
                        False ↦ None Int
                      };
                    Cons _ _ ↦ None Int
                  }
              };
            _ ↦ None Int
          }
      }
  }

fn without_blanks (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ text;
    Cons first rest ↦
      match first {
        9 ↦ without_blanks rest;
        10 ↦ without_blanks rest;
        11 ↦ without_blanks rest;
        12 ↦ without_blanks rest;
        13 ↦ without_blanks rest;
        32 ↦ without_blanks rest;
        _ ↦ text
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-n`, `-c`
and `-s` take the rest of theirs as the value, or else the next argument, so
`-qn2` is `-q -n 2`. The arguments are read in order. The first `--help`,
`--version` or refused option ends the reading, before any file is opened.

The last of `-n` and `-c` counts, and so does the last of `-q` and `-v`, and of
`-f`, `-F` and `--follow`. But a `+` stays: once one `-n` or `-c` has it, the
later ones start at item N too, with whatever sign. So `-n +3 -n 2` is `-n +2`,
and `-n +3 -c -2` is `-c +2`.

```ken
-- What N counts.
data Counted = Lines | Octets

-- Which part to write: from the item with this number on, or the last so many.
data Amount = FromStart Int | FromEnd Int

data Headers = IfSeveral | Never | Always

data FollowWay = ByDescriptor | ByName

-- Whether --pid was given, and with which processes. One 0 among them means none.
data Waiting = NoPid | PidZero | ForProcess

-- How to follow, whether --retry was given, --pid, and the nanoseconds between looks.
data Follow = MkFollow (Option FollowWay) Bool Waiting Int

-- What N counts, which part to write, the headers, the octet that ends a line,
-- the options for following, and the operands, newest first.
data Settings = MkSettings Counted Amount Headers UInt8 Follow (List Bytes)

const no_settings : Settings =
  MkSettings
    Lines
    (FromEnd 10)
    IfSeveral
    10
    (MkFollow (None FollowWay) False NoPid one_second)
    (Nil Bytes)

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
      match nanoseconds value {
        Some interval ↦ Ok Ending Settings (with_interval interval seen);
        None ↦ invalid b"number of seconds" value b""
      };
    PidOf ↦
      match whole_number value {
        None ↦ invalid b"PID" value b"";
        Some pid ↦
          match leq_int pid largest_pid {
            True ↦ Ok Ending Settings (with_pid (eq_int pid 0) seen);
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
    MkSettings _ earlier headers end follow operands ↦
      MkSettings counted (after_earlier earlier amount) headers end follow operands
  }

fn after_earlier (earlier : Amount) (amount : Amount) : Amount =
  match earlier {
    FromEnd _ ↦ amount;
    FromStart _ ↦
      match amount {
        FromStart _ ↦ amount;
        FromEnd number ↦ FromStart number
      }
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

fn follow_with (change : Follow → Follow) (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount headers end follow operands ↦
      MkSettings counted amount headers end (change follow) operands
  }

fn with_follow (way : FollowWay) (seen : Settings) : Settings =
  follow_with
    (λfollow.
      match follow {
        MkFollow _ retry pid interval ↦ MkFollow (Some FollowWay way) retry pid interval
      })
    seen

fn with_retry (seen : Settings) : Settings =
  follow_with
    (λfollow.
      match follow {
        MkFollow way _ pid interval ↦ MkFollow way True pid interval
      })
    seen

fn with_interval (interval : Int) (seen : Settings) : Settings =
  follow_with
    (λfollow.
      match follow {
        MkFollow way retry pid _ ↦ MkFollow way retry pid interval
      })
    seen

fn with_pid (is_zero : Bool) (seen : Settings) : Settings =
  follow_with
    (λfollow.
      match follow {
        MkFollow way retry pid interval ↦ MkFollow way retry (one_more_pid is_zero pid) interval
      })
    seen

fn one_more_pid (is_zero : Bool) (pid : Waiting) : Waiting =
  match is_zero {
    True ↦ PidZero;
    False ↦
      match pid {
        NoPid ↦ ForProcess;
        PidZero ↦ PidZero;
        ForProcess ↦ ForProcess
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
refused. A lone `-` is standard input and `-c` is the option, unless
`_POSIX2_VERSION` is below 200112. Then they are old forms too, the last 10 lines
and the last 10 octets. The number and what it comes to must stay below 2^64.

```ken
fn read_arguments (rules : Rules) (argv : List Bytes) : Result Ending Settings =
  match rules {
    MkRules posix forms ↦
      match old_form forms argv {
        Some read ↦ read;
        None ↦ read_options posix no_settings argv
      }
  }

fn old_form (forms : OldForms) (argv : List Bytes) : Option (Result Ending Settings) =
  match argv {
    Nil ↦ None (Result Ending Settings);
    Cons first rest ↦
      match old_operands rest {
        None ↦ None (Result Ending Settings);
        Some operands ↦
          match old_amount forms first {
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

fn old_amount (forms : OldForms) (argument : Bytes) : OldRead =
  match bytes_to_list argument {
    Nil ↦ NotOld;
    Cons sign text ↦
      match sign {
        43 ↦
          match forms {
            OnlyMinus ↦ NotOld;
            EveryForm ↦ from_start argument text;
            NoBareForm ↦ from_start argument text
          };
        45 ↦
          match forms {
            EveryForm ↦ from_end argument text;
            OnlyMinus ↦ unless_bare argument text;
            NoBareForm ↦ unless_bare argument text
          };
        _ ↦ NotOld
      }
  }

fn unless_bare (argument : Bytes) (text : List UInt8) : OldRead =
  match argument {
    b"-" ↦ NotOld;
    b"-c" ↦ NotOld;
    _ ↦ from_end argument text
  }

fn from_start (argument : Bytes) (text : List UInt8) : OldRead =
  old_unit argument (λnumber. FromStart number) (read_digits False 0 text)

fn from_end (argument : Bytes) (text : List UInt8) : OldRead =
  old_unit argument (λnumber. FromEnd number) (read_digits False 0 text)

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
    (Cons Bytes b"  -f, --follow[=HOW]     go on writing what is added to each FILE; HOW is\n"
    (Cons Bytes b"                         descriptor, the default, or name\n"
    (Cons Bytes b"  -F                     --follow=name --retry\n"
    (Cons Bytes b"      --retry            look for a FILE again that cannot be opened\n"
    (Cons Bytes b"  -s, --sleep-interval=N wait N seconds between two looks, 1 if not given\n"
    (Cons Bytes b"      --max-unchanged-stats=N, --pid=PID\n"
    (Cons Bytes b"                         are read; following with a PID is refused\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"N may end in b (512), K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n"
    (Nil Bytes))))))))))))))))))))))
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
        match contains UInt8 DecEq_instance_UInt8 letter (bytes_to_list unit) {
          True ↦ Some Int product;
          False ↦ scaled product base letter larger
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
`1e3`, `0x1p3` or `inf`. It may not be less than 0. The clock counts nanoseconds, so
that is what `nanoseconds` gives, rounded up. An endless or very long time is
`endless`, which is past the last moment that the clock knows.

```ken
fn nanoseconds (text : Bytes) : Option Int = signed_seconds (bytes_to_list text)

fn signed_seconds (text : List UInt8) : Option Int =
  match text {
    Nil ↦ None Int;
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

fn seconds_from (negative : Bool) (text : List UInt8) : Option Int =
  match bool_or (spells (bytes_to_list b"inf") text) (spells (bytes_to_list b"infinity") text) {
    True ↦
      match negative {
        True ↦ None Int;
        False ↦ Some Int endless
      };
    False ↦
      match after_0x text {
        None ↦ seconds_end negative 101 10 1 (read_mantissa is_digit 10 no_mantissa text);
        Some digits ↦
          seconds_end negative 112 2 4 (read_mantissa is_hex_digit 16 no_mantissa digits)
      }
  }

const one_second : Int = 1000000000

-- 2^64.
const endless : Int = 18446744073709551616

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
  match is_digit octet {
    True ↦ True;
    False ↦ contains UInt8 DecEq_instance_UInt8 octet (bytes_to_list b"abcdefABCDEF")
  }

-- The value of a digit of base 10 or 16.
fn digit_value (octet : UInt8) : Int =
  match leq_int (uint8_to_int octet) 57 {
    True ↦ sub_int (uint8_to_int octet) 48;
    False ↦
      match leq_int (uint8_to_int octet) 70 {
        True ↦ sub_int (uint8_to_int octet) 55;
        False ↦ sub_int (uint8_to_int octet) 87
      }
  }

-- Whether there was a point, whether there was a digit, the digits as one number, and
-- how many of them came after the point.
data Mantissa = MkMantissa Bool Bool Int Int

const no_mantissa : Mantissa = MkMantissa False False 0 0

data MantissaEnd = MkMantissaEnd Mantissa (List UInt8)

fn read_mantissa
      (digit : UInt8 → Bool) (base : Int) (seen : Mantissa) (text : List UInt8)
    : MantissaEnd =
  match text {
    Nil ↦ MkMantissaEnd seen text;
    Cons octet rest ↦
      match seen {
        MkMantissa point some_digit number places ↦
          match digit octet {
            True ↦
              read_mantissa
                digit
                base
                (MkMantissa
                  point
                  True
                  (add_int (mul_int number base) (digit_value octet))
                  (match point {
                    True ↦ add_int places 1;
                    False ↦ places
                  }))
                rest;
            False ↦
              match bool_and (is_same octet 46) (bool_not point) {
                True ↦ read_mantissa digit base (MkMantissa True some_digit number places) rest;
                False ↦ MkMantissaEnd seen text
              }
          }
      }
  }

-- The exponent is a power of `base`, and each digit after the point is worth `each` of
-- them.
fn seconds_end
      (negative : Bool) (letter : UInt8) (base : Int) (each : Int) (read : MantissaEnd)
    : Option Int =
  match read {
    MkMantissaEnd (MkMantissa _ some_digit number places) rest ↦
      match bool_and some_digit (bool_or (eq_int number 0) (bool_not negative)) {
        False ↦ None Int;
        True ↦
          match exponent_of letter rest {
            None ↦ None Int;
            Some exponent ↦
              Some
                Int
                (at_most
                  endless
                  (times_power
                    (mul_int number one_second)
                    base
                    (sub_int exponent (mul_int places each))))
          }
      }
  }

fn exponent_of (letter : UInt8) (text : List UInt8) : Option Int =
  match text {
    Nil ↦ Some Int 0;
    Cons first power ↦
      match bool_and (is_letter letter first) (is_exponent power) {
        False ↦ None Int;
        True ↦ Some Int (signed_number power)
      }
  }

fn signed_number (text : List UInt8) : Int =
  match text {
    Nil ↦ 0;
    Cons first rest ↦
      match first {
        43 ↦ digits_as_number 0 rest;
        45 ↦ sub_int 0 (digits_as_number 0 rest);
        _ ↦ digits_as_number 0 text
      }
  }

fn digits_as_number (number : Int) (text : List UInt8) : Int =
  match text {
    Nil ↦ number;
    Cons octet rest ↦ digits_as_number (add_int (mul_int number 10) (digit_value octet)) rest
  }

-- A number times a power of the base, rounded up. An argument has at most 2^17 octets,
-- and a hexadecimal digit is worth 4 of base 2, so the digits come to less than 2^20. A
-- power outside that range makes any number but 0 endless, or next to nothing.
fn times_power (number : Int) (base : Int) (exponent : Int) : Int =
  match eq_int number 0 {
    True ↦ 0;
    False ↦
      match leq_int 0 exponent {
        True ↦
          match leq_int exponent largest_exponent {
            True ↦ mul_int number (power power_levels base exponent);
            False ↦ endless
          };
        False ↦
          match leq_int (sub_int 0 exponent) largest_exponent {
            True ↦ divided_up number (power power_levels base (sub_int 0 exponent));
            False ↦ 1
          }
      }
  }

-- 2^20 - 1.
const largest_exponent : Int = 1048575

const power_levels : Nat =
  let five : Nat = Suc (Suc (Suc (Suc (Suc Zero)))) in mul five (Suc (Suc (Suc (Suc Zero))))

-- Each level halves the exponent.
fn power (levels : Nat) (base : Int) (exponent : Int) : Int =
  match levels {
    Zero ↦ 1;
    Suc less ↦
      match eq_int exponent 0 {
        True ↦ 1;
        False ↦
          let rest : Int =
            power less (mul_int base base) (div_int exponent 2)
          in
            match eq_int (mod_int exponent 2) 0 {
              True ↦ rest;
              False ↦ mul_int base rest
            }
      }
  }

-- For a number of at least 0 and a divisor above 0.
fn divided_up (number : Int) (divisor : Int) : Int =
  div_int (sub_int (add_int number divisor) 1) divisor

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

If the run does not follow, `--retry` and `--pid` each give a warning, once. If
it does, `-` cannot be followed by name, and a process cannot be waited for. A
PID of 0 stands for no process, also among others.

With a count of 0 and nothing to follow, nothing is ever written, so no file is
opened, and even one that is missing is not reported. GNU does the same from
`+N` with N = 2^64 - 1 on, since no input has that many items.

```ken
proc tail_settled
      (cap : Cap APartial) (settings : Settings)
    : HostIO APartial ExitCode
    visits [FS, Console, Clock] =
  match settings {
    MkSettings counted amount headers end follow operands ↦
      let
        names : List Bytes =
          (match operands {
            Nil ↦ Cons Bytes b"-" (Nil Bytes);
            Cons _ _ ↦ turned Bytes operands (Nil Bytes)
          });
        plan : Plan =
          MkPlan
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
            (failure_ends_run counted amount)
      in
        match follow {
          MkFollow way retry pid interval ↦
            match way {
              Some how ↦ tail_and_follow cap plan how retry pid interval names;
              None ↦ tail_once cap plan retry pid names
            }
        }
  }

proc tail_once
      (cap : Cap APartial) (plan : Plan) (retry : Bool) (pid : Waiting) (names : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console, Clock] =
  host_bind
    APartial
    Unit
    ExitCode
    (warn_if retry b"warning: --retry ignored; --retry is useful only when following")
    (λ_.
      host_bind
        APartial
        Unit
        ExitCode
        (warn_if
          (match pid {
            NoPid ↦ False;
            PidZero ↦ True;
            ForProcess ↦ True
          })
          b"warning: PID ignored; --pid=PID is useful only when following")
        (λ_.
          match writes_nothing (amount_wanted plan) {
            True ↦ host_pure APartial ExitCode ExitCode.Success;
            False ↦
              with_one_buffer
                (λbuffer.
                  tail_each cap plan buffer (MkProgress False True nothing_written) names)
          }))

fn amount_wanted (plan : Plan) : Amount =
  match plan {
    MkPlan _ amount _ _ ↦ amount
  }

proc tail_and_follow
      (cap : Cap APartial)
      (plan : Plan)
      (way : FollowWay)
      (retry : Bool)
      (pid : Waiting)
      (interval : Int)
      (names : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console, Clock] =
  match following_refused way pid names {
    Some problem ↦ complain problem;
    None ↦
      host_bind
        APartial
        Unit
        ExitCode
        (warn_if
          (match way {
            ByDescriptor ↦ retry;
            ByName ↦ False
          })
          b"warning: --retry only effective for the initial open")
        (λ_. with_one_buffer (follow_names cap plan way retry interval names))
  }

fn following_refused (way : FollowWay) (pid : Waiting) (names : List Bytes) : Option Bytes =
  let no_process : Option Bytes =
    (match pid {
      NoPid ↦ None Bytes;
      PidZero ↦ None Bytes;
      ForProcess ↦ Some Bytes b"following until a process ends is not supported"
    })
  in
    match way {
      ByDescriptor ↦ no_process;
      ByName ↦
        match contains Bytes DecEq_instance_Bytes b"-" names {
          True ↦ Some Bytes b"cannot follow '-' by name";
          False ↦ no_process
        }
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
after both, but for one case: a failed read ends the run with `-c`, and with
`-n +N` where nothing is skipped. GNU does the same, but on tmpfs it goes on
after a folder with `-c N`, as the [divergences](#divergences-from-gnu) say. The
first header has no empty line before it.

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
proc with_one_buffer
      (run : BufferHandle → HostIO APartial ExitCode)
    : HostIO APartial ExitCode
    visits [FS, Console, Clock] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      APartial
      ExitCode
      ExitCode
      block_size
      (λbuffer. resource_as_error APartial ExitCode (run buffer)))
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
            GoneOn next _ ↦ tail_each cap plan buffer next rest
          })
  }

proc end_run (progress : Progress) : HostIO APartial ExitCode visits [Console] =
  match progress {
    MkProgress _ fine output ↦ finish fine output
  }

-- After an operand the run goes on, or ends as after the last one, or stops because
-- of standard output. The number is the offset after the last octet that was read.
data Went = GoneOn Progress Int | LastOne Progress | Halted Halt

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
                ResourceNoValue e ↦ not_closed name e (GoneOn progress 0)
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
      tail_opened
        plan
        (file_way plan (known_size described))
        name
        progress
        buffer
        file
        described)

-- Goes the way through a file. A pipe and a terminal have no offsets, so they are read as
-- standard input is.
proc tail_opened
      (plan : Plan)
      (way : Way)
      (name : Bytes)
      (progress : Progress)
      (buffer : BufferHandle)
      (file : Resource ResourceKind.FsHandle)
      (described : Result ResourceError FileMetadata)
    : HostIO APartial Went
    visits [FS, Console] =
  match has_offsets described {
    True ↦ tail_source plan way (read_file file buffer) name progress;
    False ↦
      tail_source plan (stream_way plan) (λ_. readNextChunk APartial file buffer) name progress
  }

fn has_offsets (described : Result ResourceError FileMetadata) : Bool =
  match described {
    Err _ ↦ True;
    Ok metadata ↦
      match metadata_kind metadata {
        FileKind.KFile ↦ True;
        FileKind.KDirectory ↦ True;
        FileKind.KBlockDevice ↦ True;
        FileKind.KSymlink ↦ True;
        FileKind.KOther ↦ True;
        FileKind.KFifo ↦ False;
        FileKind.KSocket ↦ False;
        FileKind.KCharDevice ↦ False
      }
  }

-- Failing to close a file is reported as failing to read it.
proc not_closed
      (name : Bytes) (e : ResourceError) (went : Went)
    : HostIO APartial Went
    visits [Console] =
  match went {
    Halted halt ↦ host_pure APartial Went (Halted halt);
    LastOne progress ↦ host_pure APartial Went (LastOne progress);
    GoneOn progress _ ↦ failed (cannot_read name (resource_reason e)) progress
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
                        MkCopied last problem offset ↦
                          let next : Progress =
                            MkProgress (bool_or headed headers) fine last
                          in
                            match problem {
                              None ↦ host_pure APartial Went (GoneOn next offset);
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
          GoneOn next _ ↦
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
        (λ_. host_pure APartial Went (GoneOn (MkProgress headed False (with_message output)) 0))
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

- **Copy.** Every `+N`, and the last octets of a large file. A file is read from
  an offset, so `-c` never reads what it skips. The lines of a file and all
  items of standard input and of a pipe are skipped as they are read. The tool
  holds one chunk.
- **Hold.** The last items of standard input or of a pipe, or of a file of at
  most 4096 octets. The tool keeps chunks and trims them with `needed` when at
  least 16 have come since it last did, and at least as many as it then kept. So
  it holds at most twice what may still be written and 64 KiB, and no octet is
  scanned often.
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

fn at_most (limit : Int) (number : Int) : Int =
  match leq_int number limit {
    True ↦ number;
    False ↦ limit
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

-- The record of standard output, why a read failed, and the offset after the last octet
-- read. Or standard output ended the run.
data Copied = MkCopied Output (Option Bytes) Int | CopyHalted Halt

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
            Unread why ↦ host_pure APartial Copied (MkCopied output (Some Bytes why) 0);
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

Each way is a loop of `repeat_turns` from `Capability.System.IO`. That loop puts
all its levels around every step, and each level makes a step slower. So
`repeat_growing` makes one turn, then 2, then 4, and so on. A loop of a few
turns then has a few levels, and after 2^54 - 1 turns it gives up.

A `withResource` or `withBuffer` whose release fails keeps the body's error but
not its value, so every body here returns its result with `resource_as_error`.

```ken
fn repeat_growing
      (s : Type) (r : Type) (step : s → HostIO APartial (Turn s r)) (state : s)
    : HostIO APartial (Turn s r) =
  repeat_more s r step loop_doublings Zero state

-- `doublings` more times twice as many turns, from 2 to the power `made` on.
fn repeat_more
      (s : Type)
      (r : Type)
      (step : s → HostIO APartial (Turn s r))
      (doublings : Nat)
      (made : Nat)
      (state : s)
    : HostIO APartial (Turn s r) =
  match doublings {
    Zero ↦ host_pure APartial (Turn s r) (Again s r state);
    Suc fewer ↦
      host_bind
        APartial
        (Turn s r)
        (Turn s r)
        (repeat_turns APartial s r step made state)
        (λturn.
          match turn {
            Done value ↦ host_pure APartial (Turn s r) turn;
            Again reached ↦ repeat_more s r step fewer (Suc made) reached
          })
  }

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
    (repeat_growing Copying Copied (copy_turn item source) (MkCopying skip offset output))
    (λturn.
      host_pure
        APartial
        Copied
        (match turn {
          Done copied ↦ copied;
          Again (MkCopying _ offset last) ↦ MkCopied last (Some Bytes too_long) offset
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
            InputEnd ↦ copied (MkCopied output (None Bytes) offset);
            InputFailed e ↦ copied (MkCopied output (Some Bytes (resource_reason e)) offset);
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

-- What is left to write, the oldest first, and the offset of its end. Or why a read
-- failed.
data HeldParts = MkHeldParts (List Bytes) Int | HoldFailed Bytes

proc hold
      (item : Item) (count : Int) (source : Source) (output : Output)
    : HostIO APartial Copied
    visits [FS, Console] =
  host_bind
    APartial
    (Turn Holding HeldParts)
    Copied
    (repeat_growing
      Holding
      HeldParts
      (hold_turn item count source)
      (MkHolding (Nil Bytes) 0 fewest_new 0))
    (λturn.
      match turn {
        Again _ ↦ host_pure APartial Copied (MkCopied output (Some Bytes too_long) 0);
        Done (HoldFailed why) ↦ host_pure APartial Copied (MkCopied output (Some Bytes why) 0);
        Done (MkHeldParts parts offset) ↦ put_each parts offset output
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
                    (turned Bytes (needed item pieces (AtTheEnd count)) (Nil Bytes))
                    offset);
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

proc put_each
      (parts : List Bytes) (offset : Int) (output : Output)
    : HostIO APartial Copied
    visits [Console] =
  match parts {
    Nil ↦ host_pure APartial Copied (MkCopied output (None Bytes) offset);
    Cons part later ↦
      host_bind
        APartial
        (Result Halt Output)
        Copied
        (put part output)
        (λsent.
          match sent {
            Err halt ↦ host_pure APartial Copied (CopyHalted halt);
            Ok next ↦ put_each later offset next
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
    (repeat_growing Looking Found (look_turn item source) (MkLooking (AtTheEnd count) size))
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

## One look at a file

A tool that follows files looks at each of them, sleeps, and looks again. `one_look`
decides what one look does. It knows which file is open, the offset after the last
octet that was written, the size at the last look, the size now, and what the name
leads to now. It gives the acts in their order:

- **The same size** as at the last look: nothing.
- **Another size,** not below the offset: write from the offset on.
- **A size below the offset:** say that the file was truncated, and write all of it.
- **After that,** if the file is followed by name and the name leads elsewhere or
  nowhere: go over to the new file, or give up the open one.

The host is asked about the name first and about the open file after that. So
the octets that were written to a file before its name was seen to lead
elsewhere are all written out, and before any of the new file.

```ken
-- The device and the inode.
data Identity = MkIdentity Int Int (Option Int)

-- What a name leads to.
data NameSeen = LeadsTo Identity | NotAFile | Unreachable IOError

-- The offset after the last octet that was written, and the size at the last look.
data Position = MkPosition Int Int

data Act = SayTruncated | WriteFrom Int | GoOver | LeaveFolder | LeaveLost IOError

fn one_look
      (way : FollowWay) (held : Identity) (at : Position) (size : Int) (name : NameSeen)
    : List Act =
  list_append Act (size_acts at size) (name_acts way held name)

fn size_acts (at : Position) (size : Int) : List Act =
  match at {
    MkPosition offset seen ↦ acts_for (eq_int size seen) (leq_int offset size) offset
  }

fn acts_for (is_seen : Bool) (reaches : Bool) (offset : Int) : List Act =
  match is_seen {
    True ↦ Nil Act;
    False ↦
      match reaches {
        True ↦ Cons Act (WriteFrom offset) (Nil Act);
        False ↦ Cons Act SayTruncated (Cons Act (WriteFrom file_start) (Nil Act))
      }
  }

const file_start : Int = 0

fn name_acts (way : FollowWay) (held : Identity) (name : NameSeen) : List Act =
  match way {
    ByDescriptor ↦ Nil Act;
    ByName ↦
      match name {
        LeadsTo found ↦ over_unless (same_file held found);
        NotAFile ↦ Cons Act LeaveFolder (Nil Act);
        Unreachable cause ↦ Cons Act (LeaveLost cause) (Nil Act)
      }
  }

fn over_unless (is_held : Bool) : List Act =
  match is_held {
    True ↦ Nil Act;
    False ↦ Cons Act GoOver (Nil Act)
  }

fn same_file (one : Identity) (other : Identity) : Bool =
  match one {
    MkIdentity major minor inode ↦
      match other {
        MkIdentity other_major other_minor other_inode ↦
          bool_and
            (bool_and (eq_int major other_major) (eq_int minor other_minor))
            (same_inode inode other_inode)
      }
  }

-- A host that gives no inode cannot show that a file is another one.
fn same_inode (one : Option Int) (other : Option Int) : Bool =
  match one {
    None ↦ True;
    Some inode ↦
      match other {
        None ↦ True;
        Some other_inode ↦ eq_int inode other_inode
      }
  }
```

The laws hold for every file, offset and size. A file that is still the same and has
the same size does nothing:

```ken
theorem no_change_no_act
      (way : FollowWay)
      (held : Identity)
      (found : Identity)
      (offset : Int)
      (seen : Int)
      (size : Int)
      (is_held : Equal Bool (same_file held found) True)
      (is_seen : Equal Bool (eq_int size seen) True)
    : Equal
        (List Act)
        (one_look way held (MkPosition offset seen) size (LeadsTo found))
        (Nil Act) =
  trans
    (List Act)
    (one_look way held (MkPosition offset seen) size (LeadsTo found))
    (name_acts way held (LeadsTo found))
    (Nil Act)
    (cong
      Bool
      (List Act)
      (eq_int size seen)
      True
      (λgiven.
        list_append
          Act
          (acts_for given (leq_int offset size) offset)
          (name_acts way held (LeadsTo found)))
      is_seen)
    (held_no_act way held found is_held)

theorem held_no_act
      (way : FollowWay)
      (held : Identity)
      (found : Identity)
      (is_held : Equal Bool (same_file held found) True)
    : Equal (List Act) (name_acts way held (LeadsTo found)) (Nil Act) =
  match way {
    ByDescriptor ↦ Proved;
    ByName ↦ cong Bool (List Act) (same_file held found) True over_unless is_held
  }
```

A file that has become shorter is written again from its start:

```ken
theorem shorter_starts_again
      (offset : Int)
      (seen : Int)
      (size : Int)
      (is_new : Equal Bool (eq_int size seen) False)
      (is_short : Equal Bool (leq_int offset size) False)
    : Equal
        (List Act)
        (size_acts (MkPosition offset seen) size)
        (Cons Act SayTruncated (Cons Act (WriteFrom file_start) (Nil Act))) =
  trans
    (List Act)
    (acts_for (eq_int size seen) (leq_int offset size) offset)
    (acts_for False (leq_int offset size) offset)
    (Cons Act SayTruncated (Cons Act (WriteFrom file_start) (Nil Act)))
    (cong
      Bool
      (List Act)
      (eq_int size seen)
      False
      (λgiven. acts_for given (leq_int offset size) offset)
      is_new)
    (cong
      Bool
      (List Act)
      (leq_int offset size)
      False
      (λgiven. acts_for False given offset)
      is_short)
```

When another file has taken the name, the open one is finished first. The look
does what it does for a file that is followed by its descriptor, whatever the
name leads to, and only then goes over. The same holds for a name that leads
nowhere or to no file:

```ken
theorem finished_first
      (held : Identity)
      (at : Position)
      (size : Int)
      (found : Identity)
      (is_other : Equal Bool (same_file held found) False)
    : Equal
        (List Act)
        (one_look ByName held at size (LeadsTo found))
        (list_append
          Act
          (one_look ByDescriptor held at size (LeadsTo found))
          (Cons Act GoOver (Nil Act))) =
  trans
    (List Act)
    (one_look ByName held at size (LeadsTo found))
    (list_append Act (size_acts at size) (Cons Act GoOver (Nil Act)))
    (list_append
      Act
      (one_look ByDescriptor held at size (LeadsTo found))
      (Cons Act GoOver (Nil Act)))
    (cong
      Bool
      (List Act)
      (same_file held found)
      False
      (λgiven. list_append Act (size_acts at size) (over_unless given))
      is_other)
    (then_the_name at size (Cons Act GoOver (Nil Act)))

theorem finished_before_lost
      (held : Identity) (at : Position) (size : Int) (cause : IOError)
    : Equal
        (List Act)
        (one_look ByName held at size (Unreachable cause))
        (list_append
          Act
          (one_look ByDescriptor held at size (Unreachable cause))
          (Cons Act (LeaveLost cause) (Nil Act))) =
  then_the_name at size (Cons Act (LeaveLost cause) (Nil Act))

theorem finished_before_folder
      (held : Identity) (at : Position) (size : Int)
    : Equal
        (List Act)
        (one_look ByName held at size NotAFile)
        (list_append
          Act
          (one_look ByDescriptor held at size NotAFile)
          (Cons Act LeaveFolder (Nil Act))) =
  then_the_name at size (Cons Act LeaveFolder (Nil Act))

theorem then_the_name
      (at : Position) (size : Int) (last : List Act)
    : Equal
        (List Act)
        (list_append Act (size_acts at size) last)
        (list_append Act (list_append Act (size_acts at size) (Nil Act)) last) =
  nothing_between (size_acts at size) last

theorem nothing_between
      (acts : List Act) (last : List Act)
    : Equal
        (List Act)
        (list_append Act acts last)
        (list_append Act (list_append Act acts (Nil Act)) last) =
  match acts {
    Nil ↦ nothing_is_same last;
    Cons act more ↦
      cong
        (List Act)
        (List Act)
        (list_append Act more last)
        (list_append Act (list_append Act more (Nil Act)) last)
        (λgiven. Cons Act act given)
        (nothing_between more last)
  }

theorem nothing_is_same (acts : List Act) : Equal (List Act) acts acts = Refl
```

## Following

A name that is followed is in one of these states:

- **Unopened:** its turn has not come yet.
- **Opened:** the tool holds the file.
- **Shut:** the tool closed the file to open it again at once.
- **Away:** there is nothing to hold, and the tool goes on looking for the name.
- **GivenUp:** the tool does not look any more.

A name that is missing at the start is given up unless `--retry` is given. A
name that was followed and has gone is looked for without `--retry` too, as long
as another file is open. A folder is given up without `--retry`. The run ends
with exit 1 when no file is open and there is nothing to look for.

GNU names a header by the place of the operand, and at first it takes the last
operand for the one that was written last. So the tool keeps the place, not the
name.

```ken
data State =
  Unopened
  | Opened (Resource ResourceKind.FsHandle) Identity Position
  | Shut Identity Position
  | Away Why
  | GivenUp

-- Why nothing is held: the name was not there, could not be opened, led to something
-- that is no file, or led to another file.
data Why = Missing | Refusing | AtFolder | Replaced

data Watch = MkWatch Bytes State

-- The names that this look is done with, newest first, and those that are left; the place
-- of the name written last; what was written; whether a file was opened inside others that
-- stay open since the last time all were closed; and whether that was in this look. In
-- the first look, when the names are opened, only the last of these holds.
data Round = MkRound (List Watch) (List Watch) Int Progress Bool Bool

-- What stays the same: the way, whether --retry was given, the time between looks, and
-- how to write.
data Follower = MkFollower (Cap APartial) BufferHandle Plan FollowWay Bool Int

-- The run is over, the next name is to be opened, or all files are to be closed.
data Answer = Ended ExitCode | OpenNext Round | CloseAll Round

proc follow_names
      (cap : Cap APartial)
      (plan : Plan)
      (way : FollowWay)
      (retry : Bool)
      (interval : Int)
      (names : List Bytes)
      (buffer : BufferHandle)
    : HostIO APartial ExitCode
    visits [FS, Console, Clock] =
  host_bind
    APartial
    (Turn Round ExitCode)
    ExitCode
    (repeat_growing
      Round
      ExitCode
      (from_outside
        (MkFollower cap buffer plan way retry interval)
        (list_append Bytes names names))
      (MkRound
        (Nil Watch)
        (all_unopened names)
        (sub_int (how_many 0 names) 1)
        (MkProgress False True nothing_written)
        False
        True))
    (λturn.
      match turn {
        Done code ↦ host_pure APartial ExitCode code;
        Again _ ↦ complain too_long
      })

fn all_unopened (names : List Bytes) : List Watch =
  match names {
    Nil ↦ Nil Watch;
    Cons name rest ↦ Cons Watch (MkWatch name Unopened) (all_unopened rest)
  }
```

### Files inside files

Ken opens a file for the time that a function runs, so a file that is opened
later is closed earlier. To hold several files, each is opened inside the ones
before it. A file that takes a name is opened inside all of them, and the one it
replaces is closed with `release`. So the other files stay open, and nothing
that is written to them is missed.

Each level makes every step inside it a little slower, so the tool also goes
back. After the first look in which no file was opened, it closes all files and
opens them again, each at the offset where it was, if it is still the same file.
It does so at once when no file is open: with one operand there is never more
than one level. And it does so at the end of a look when there are twice as many
levels as names. A file that is followed by its descriptor cannot be opened
again, but there each name is opened once at most.

```ken
-- One time through: every file is opened inside this, and all are closed at its end.
proc from_outside
      (follower : Follower) (levels : List Bytes) (round : Round)
    : HostIO APartial (Turn Round ExitCode)
    visits [FS, Console, Clock] =
  host_bind
    APartial
    Answer
    (Turn Round ExitCode)
    (follow_inside follower levels True round)
    (λanswer.
      host_pure
        APartial
        (Turn Round ExitCode)
        (match answer {
          Ended code ↦ Done Round ExitCode code;
          OpenNext next ↦ Again Round ExitCode (all_shut next);
          CloseAll next ↦ Again Round ExitCode (all_shut next)
        }))

fn all_shut (round : Round) : Round =
  match round {
    MkRound past later last progress moved busy ↦
      MkRound
        (Nil Watch)
        (shut_each (turned Watch past later))
        last
        progress
        False
        (is_first_look moved busy)
  }

fn is_first_look (moved : Bool) (busy : Bool) : Bool = bool_and busy (bool_not moved)

fn shut_each (watches : List Watch) : List Watch =
  match watches {
    Nil ↦ Nil Watch;
    Cons watch rest ↦
      Cons
        Watch
        (match watch {
          MkWatch name state ↦
            match state {
              Opened _ held at ↦ MkWatch name (Shut held at);
              Unopened ↦ watch;
              Shut _ _ ↦ watch;
              Away _ ↦ watch;
              GivenUp ↦ watch
            }
        })
        (shut_each rest)
  }

-- Looks until a file must be opened, and does that inside the files that are open.
-- `levels` has one element for each level that may still be made. `outside` says that no
-- file is open around this.
proc follow_inside
      (follower : Follower) (levels : List Bytes) (outside : Bool) (round : Round)
    : HostIO APartial Answer
    visits [FS, Console, Clock] =
  host_bind
    APartial
    Answer
    Answer
    (look_on follower (has_any levels) round)
    (λanswer.
      match answer {
        Ended _ ↦ host_pure APartial Answer answer;
        CloseAll _ ↦ host_pure APartial Answer answer;
        OpenNext next ↦
          match levels {
            Nil ↦ host_pure APartial Answer (CloseAll next);
            Cons _ fewer ↦
              match bool_or outside (holds_any next) {
                False ↦ host_pure APartial Answer (CloseAll next);
                True ↦ open_next follower fewer outside next
              }
          }
      })

fn has_any (levels : List Bytes) : Bool =
  match levels {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

fn holds_any (round : Round) : Bool =
  match round {
    MkRound past later _ _ _ _ ↦ bool_or (any_open past) (any_open later)
  }

fn any_open (watches : List Watch) : Bool =
  match watches {
    Nil ↦ False;
    Cons watch rest ↦
      match watch {
        MkWatch _ state ↦ bool_or (is_open state) (any_open rest)
      }
  }

fn is_open (state : State) : Bool =
  match state {
    Opened _ _ _ ↦ True;
    Unopened ↦ False;
    Shut _ _ ↦ False;
    Away _ ↦ False;
    GivenUp ↦ False
  }

proc open_next
      (follower : Follower) (fewer : List Bytes) (outside : Bool) (round : Round)
    : HostIO APartial Answer
    visits [FS, Console, Clock] =
  match round {
    MkRound past later last progress moved busy ↦
      match later {
        Nil ↦ host_pure APartial Answer (CloseAll round);
        Cons watch rest ↦
          match watch {
            MkWatch name state ↦
              match name {
                b"-" ↦
                  host_bind
                    APartial
                    Settled
                    Answer
                    (stream_to_end follower progress)
                    (go_on_inside follower fewer outside name past rest last moved busy);
                b"" ↦
                  host_bind
                    APartial
                    Settled
                    Answer
                    (not_opened follower name state progress IOError.NotFound)
                    (go_on_inside follower fewer outside name past rest last moved busy);
                _ ↦
                  match follower {
                    MkFollower cap _ _ _ _ _ ↦
                      host_bind
                        APartial
                        (Result FileError (ResourceBracketResult Answer Answer))
                        Answer
                        (withResource
                          APartial
                          Answer
                          Answer
                          cap
                          name
                          ResourceOpenMode.ResourceRead
                          (λfile.
                            resource_as_error
                              APartial
                              Answer
                              (host_bind
                                APartial
                                Settled
                                Answer
                                (opened follower name state progress file)
                                (go_on_inside
                                  follower
                                  fewer
                                  False
                                  name
                                  past
                                  rest
                                  last
                                  moved
                                  busy))))
                        (λdone.
                          match done {
                            Err (MkFileError _ _ cause) ↦
                              host_bind
                                APartial
                                Settled
                                Answer
                                (not_opened follower name state progress cause)
                                (go_on_inside
                                  follower
                                  fewer
                                  outside
                                  name
                                  past
                                  rest
                                  last
                                  moved
                                  busy);
                            Ok bracket ↦ inner_answer (resource_bracket_end Answer bracket)
                          })
                  }
              }
          }
      }
  }

-- A file that was only read and cannot be closed has lost nothing.
proc inner_answer (inner : ResourceEnd Answer) : HostIO APartial Answer visits [Console] =
  match inner {
    ResourceReleased answer ↦ host_pure APartial Answer answer;
    ResourceUnreleased answer _ ↦ host_pure APartial Answer answer;
    ResourceNoValue e ↦
      host_bind
        APartial
        ExitCode
        Answer
        (complain (resource_reason e))
        (λcode. host_pure APartial Answer (Ended code))
  }

-- What came of a name: its new state and what was written, or the end of the run.
data Settled = MkSettled State Progress | RunOver ExitCode

-- Goes on with the names after this one. A file that has just taken a name is looked at
-- first, so what it holds is written at once.
proc go_on_inside
      (follower : Follower)
      (fewer : List Bytes)
      (outside : Bool)
      (name : Bytes)
      (past : List Watch)
      (rest : List Watch)
      (last : Int)
      (moved : Bool)
      (busy : Bool)
      (settled : Settled)
    : HostIO APartial Answer
    visits [FS, Console, Clock] =
  match settled {
    RunOver code ↦ host_pure APartial Answer (Ended code);
    MkSettled state progress ↦
      let watch : Watch =
        MkWatch name state
      in
        follow_inside
          follower
          fewer
          outside
          (match is_unread state {
            True ↦ MkRound past (Cons Watch watch rest) last progress moved busy;
            False ↦ MkRound (Cons Watch watch past) rest last progress moved busy
          })
  }

fn is_unread (state : State) : Bool =
  match state {
    Opened _ _ (MkPosition _ seen) ↦ eq_int seen never_seen;
    Unopened ↦ False;
    Shut _ _ ↦ False;
    Away _ ↦ False;
    GivenUp ↦ False
  }

-- No file has this size, so the first look always writes.
const never_seen : Int = sub_int 0 1
```

### Opening a name

The first time, the wanted part is written as without `-f`, and the file is
followed from where that ended. Only a regular file can be followed, and
`/dev/null`, with which `tail -f /dev/null` waits until it is stopped. A file
that takes a name later is written from its start.

```ken
proc opened
      (follower : Follower)
      (name : Bytes)
      (state : State)
      (progress : Progress)
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial Settled
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError FileMetadata)
    Settled
    (resourceMetadata APartial file)
    (λdescribed.
      match state {
        Unopened ↦ opened_first follower name progress file described;
        Shut held at ↦
          match file_identity described {
            None ↦ closed_folder follower name progress file;
            Some found ↦
              match same_file held found {
                True ↦ host_pure APartial Settled (MkSettled (Opened file held at) progress);
                False ↦ taken_over name Replaced progress file found
              }
          };
        Away why ↦
          match file_identity described {
            None ↦ closed_folder follower name progress file;
            Some found ↦ taken_over name why progress file found
          };
        Opened _ _ _ ↦ host_pure APartial Settled (MkSettled state progress);
        GivenUp ↦ host_pure APartial Settled (MkSettled state progress)
      })

-- None if it cannot be followed.
fn file_identity (described : Result ResourceError FileMetadata) : Option Identity =
  match described {
    Err _ ↦ None Identity;
    Ok metadata ↦
      match metadata_kind metadata {
        FileKind.KFile ↦ Some Identity (identity_of metadata);
        FileKind.KCharDevice ↦
          match is_null_device metadata {
            True ↦ Some Identity (identity_of metadata);
            False ↦ None Identity
          };
        FileKind.KDirectory ↦ None Identity;
        FileKind.KFifo ↦ None Identity;
        FileKind.KSocket ↦ None Identity;
        FileKind.KBlockDevice ↦ None Identity;
        FileKind.KSymlink ↦ None Identity;
        FileKind.KOther ↦ None Identity
      }
  }

fn identity_of (metadata : FileMetadata) : Identity =
  MkIdentity
    (metadata_device_major metadata)
    (metadata_device_minor metadata)
    (metadata_inode metadata)

-- `/dev/null` is the device 1, 3 on Linux. It is always empty, so it is followed as a
-- file that does not change.
fn is_null_device (metadata : FileMetadata) : Bool =
  bool_and
    (is_number 1 (metadata_special_major metadata))
    (is_number 3 (metadata_special_minor metadata))

fn is_number (wanted : Int) (found : Option Int) : Bool =
  match found {
    None ↦ False;
    Some number ↦ eq_int number wanted
  }

proc taken_over
      (name : Bytes)
      (why : Why)
      (progress : Progress)
      (file : Resource ResourceKind.FsHandle)
      (found : Identity)
    : HostIO APartial Settled
    visits [Console] =
  said
    (bytes_concat
      (shell_escape_always_bytes name)
      (match why {
        Missing ↦ b" has appeared;  following new file";
        Refusing ↦ b" has become accessible";
        AtFolder ↦ b" has become accessible";
        Replaced ↦ b" has been replaced;  following new file"
      }))
    (Opened file found (MkPosition 0 never_seen))
    progress

proc said
      (message : Bytes) (state : State) (progress : Progress)
    : HostIO APartial Settled
    visits [Console] =
  match progress {
    MkProgress headed _ output ↦
      host_bind
        APartial
        (Result IOError Unit)
        Settled
        (report message)
        (λ_.
          host_pure
            APartial
            Settled
            (MkSettled state (MkProgress headed False (with_message output))))
  }

proc opened_first
      (follower : Follower)
      (name : Bytes)
      (progress : Progress)
      (file : Resource ResourceKind.FsHandle)
      (described : Result ResourceError FileMetadata)
    : HostIO APartial Settled
    visits [FS, Console] =
  match follower {
    MkFollower _ buffer plan way retry _ ↦
      host_bind
        APartial
        Went
        Settled
        (tail_opened
          plan
          (first_way plan (known_size described))
          name
          progress
          buffer
          file
          described)
        (λwent.
          match went {
            Halted halt ↦ run_over (give_up halt);
            LastOne ended ↦ run_over (end_run ended);
            GoneOn next offset ↦
              unless_lost
                next
                (match file_identity described {
                  Some found ↦
                    host_pure
                      APartial
                      Settled
                      (MkSettled (Opened file found (MkPosition offset offset)) next);
                  None ↦
                    host_bind
                      APartial
                      (Result ResourceError Unit)
                      Settled
                      (release APartial file)
                      (λ_.
                        said
                          (bytes_concat
                            (shell_escape_operand_bytes name)
                            (bytes_concat
                              b": cannot follow end of this type of file"
                              (match retry {
                                True ↦ b"";
                                False ↦ giving_up
                              })))
                          (at_folder way retry)
                          next)
                })
          })
  }

const giving_up : Bytes = b"; giving up on this name"

-- With --retry, a name is looked for again only if files are followed by name.
fn at_folder (way : FollowWay) (retry : Bool) : State =
  match way {
    ByDescriptor ↦ GivenUp;
    ByName ↦
      match retry {
        True ↦ Away AtFolder;
        False ↦ GivenUp
      }
  }

-- A count of 0 writes nothing of what is there.
fn first_way (plan : Plan) (size : Int) : Way =
  match plan {
    MkPlan _ amount _ _ ↦
      match amount {
        FromStart _ ↦ file_way plan size;
        FromEnd count ↦
          match leq_int count 0 {
            True ↦ Copy SkipNone size;
            False ↦ file_way plan size
          }
      }
  }

proc run_over (ending : HostIO APartial ExitCode) : HostIO APartial Settled visits [Console] =
  host_bind APartial ExitCode Settled ending (λcode. host_pure APartial Settled (RunOver code))

-- Text that standard output refused ends a run that follows.
proc unless_lost
      (progress : Progress) (next : HostIO APartial Settled)
    : HostIO APartial Settled
    visits [FS, Console] =
  match progress {
    MkProgress _ _ output ↦
      match has_lost output {
        False ↦ next;
        True ↦ run_over (finish False output)
      }
  }

fn has_lost (output : Output) : Bool =
  match output {
    MkOutput _ lost ↦ is_some Bytes (write_error_text lost)
  }

-- The name leads to something that is no file, which it did not do before.
proc closed_folder
      (follower : Follower)
      (name : Bytes)
      (progress : Progress)
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial Settled
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError Unit)
    Settled
    (release APartial file)
    (λ_. found_folder follower name progress)

proc found_folder
      (follower : Follower) (name : Bytes) (progress : Progress)
    : HostIO APartial Settled
    visits [Console] =
  match follower {
    MkFollower _ _ _ way retry _ ↦
      let next : State =
        at_folder way retry
      in
        said
          (bytes_concat
            (shell_escape_always_bytes name)
            (bytes_concat
              b" has been replaced with an untailable file"
              (match next {
                GivenUp ↦ giving_up;
                Away _ ↦ b"";
                Unopened ↦ b"";
                Opened _ _ _ ↦ b"";
                Shut _ _ ↦ b""
              })))
          next
          progress
  }

proc not_opened
      (follower : Follower)
      (name : Bytes)
      (state : State)
      (progress : Progress)
      (cause : IOError)
    : HostIO APartial Settled
    visits [Console] =
  match state {
    Unopened ↦
      match follower {
        MkFollower _ _ _ _ retry _ ↦
          said
            (cannot_open name cause)
            (match retry {
              True ↦ Away (why_not cause);
              False ↦ GivenUp
            })
            progress
      };
    Shut _ _ ↦ lost follower name progress cause;
    Away why ↦
      match why {
        Replaced ↦ lost follower name progress cause;
        Missing ↦ host_pure APartial Settled (MkSettled (Away (why_not cause)) progress);
        Refusing ↦ host_pure APartial Settled (MkSettled (Away (why_not cause)) progress);
        AtFolder ↦ host_pure APartial Settled (MkSettled (Away (why_not cause)) progress)
      };
    Opened _ _ _ ↦ lost follower name progress cause;
    GivenUp ↦ host_pure APartial Settled (MkSettled state progress)
  }

fn why_not (cause : IOError) : Why =
  match io_error_errno cause {
    None ↦ Refusing;
    Some errno ↦
      match eq_int errno 2 {
        True ↦ Missing;
        False ↦ Refusing
      }
  }

-- A name whose file was followed leads nowhere.
proc lost
      (follower : Follower) (name : Bytes) (progress : Progress) (cause : IOError)
    : HostIO APartial Settled
    visits [Console] =
  match follower {
    MkFollower _ _ _ _ retry _ ↦
      said
        (bytes_concat
          (match retry {
            True ↦ bytes_concat (shell_escape_always_bytes name) b" has become inaccessible: ";
            False ↦ bytes_concat (shell_escape_operand_bytes name) b": "
          })
          (io_error_text cause))
        (Away (why_not cause))
        progress
  }

-- Standard input is written to its end. The host cannot say whether it is a file.
proc stream_to_end
      (follower : Follower) (progress : Progress)
    : HostIO APartial Settled
    visits [FS, Console] =
  match follower {
    MkFollower _ _ plan _ _ _ ↦
      host_bind
        APartial
        Went
        Settled
        (tail_source
          plan
          (first_stream_way plan)
          (λ_. readStdinChunk APartial)
          b"standard input"
          progress)
        (λwent.
          match went {
            Halted halt ↦ run_over (give_up halt);
            LastOne ended ↦ run_over (end_run ended);
            GoneOn next _ ↦
              unless_lost
                next
                (said (bytes_concat b"cannot follow standard input" giving_up) GivenUp next)
          })
  }

-- With a count of 0 every octet is read and skipped.
fn first_stream_way (plan : Plan) : Way =
  match plan {
    MkPlan _ amount _ _ ↦
      match amount {
        FromStart _ ↦ stream_way plan;
        FromEnd count ↦
          match leq_int count 0 {
            True ↦ Copy (SkipItems endless) 0;
            False ↦ stream_way plan
          }
      }
  }
```

### Looking

One step looks at one name. After the last name the tool sleeps and starts again.

```ken
proc look_on
      (follower : Follower) (has_room : Bool) (round : Round)
    : HostIO APartial Answer
    visits [FS, Console, Clock] =
  host_bind
    APartial
    (Turn Round Answer)
    Answer
    (repeat_growing Round Answer (look_step follower has_room) round)
    (λturn.
      match turn {
        Done answer ↦ host_pure APartial Answer answer;
        Again _ ↦
          host_bind
            APartial
            ExitCode
            Answer
            (complain too_long)
            (λcode. host_pure APartial Answer (Ended code))
      })

fn look_again (round : Round) : HostIO APartial (Turn Round Answer) =
  host_pure APartial (Turn Round Answer) (Again Round Answer round)

fn look_ends (answer : Answer) : HostIO APartial (Turn Round Answer) =
  host_pure APartial (Turn Round Answer) (Done Round Answer answer)

proc look_step
      (follower : Follower) (has_room : Bool) (round : Round)
    : HostIO APartial (Turn Round Answer)
    visits [FS, Console, Clock] =
  match round {
    MkRound past later last progress moved busy ↦
      match later {
        Nil ↦ end_look follower has_room (turned Watch past later) last progress moved busy;
        Cons watch rest ↦
          let passed : Round =
            MkRound (Cons Watch watch past) rest last progress moved busy
          in
            match watch {
              MkWatch name state ↦
                match state {
                  Unopened ↦ look_ends (OpenNext round);
                  Shut _ _ ↦ look_ends (OpenNext round);
                  GivenUp ↦ look_again passed;
                  Away why ↦
                    host_bind
                      APartial
                      NameSeen
                      (Turn Round Answer)
                      (name_seen follower name)
                      (look_for follower has_room round passed name why);
                  Opened file held at ↦ look_at follower has_room round name file held at
                }
            }
      }
  }

-- With no room, a file that has come waits for the end of this look.
fn open_soon (has_room : Bool) (round : Round) : HostIO APartial (Turn Round Answer) =
  match round {
    MkRound past later last progress _ _ ↦
      match has_room {
        True ↦ look_ends (OpenNext (MkRound past later last progress True True));
        False ↦
          match later {
            Nil ↦ look_again round;
            Cons watch rest ↦
              look_again (MkRound (Cons Watch watch past) rest last progress True True)
          }
      }
  }

proc look_for
      (follower : Follower)
      (has_room : Bool)
      (round : Round)
      (passed : Round)
      (name : Bytes)
      (why : Why)
      (seen : NameSeen)
    : HostIO APartial (Turn Round Answer)
    visits [FS, Console] =
  match round {
    MkRound past later last progress moved busy ↦
      match seen {
        LeadsTo _ ↦ open_soon has_room round;
        NotAFile ↦
          match why {
            AtFolder ↦ look_again passed;
            Missing ↦ settle round (found_folder follower name progress);
            Refusing ↦ settle round (found_folder follower name progress);
            Replaced ↦ settle round (found_folder follower name progress)
          };
        Unreachable cause ↦ settle round (not_opened follower name (Away why) progress cause)
      }
  }

-- Puts the new state of the name that is looked at in its place.
proc settle
      (round : Round) (settling : HostIO APartial Settled)
    : HostIO APartial (Turn Round Answer)
    visits [FS, Console] =
  host_bind
    APartial
    Settled
    (Turn Round Answer)
    settling
    (λsettled.
      match settled {
        RunOver code ↦ look_ends (Ended code);
        MkSettled state next ↦ look_again (after_name round state next)
      })

fn after_name (round : Round) (state : State) (progress : Progress) : Round =
  match round {
    MkRound past later last _ moved busy ↦
      match later {
        Nil ↦ MkRound past later last progress moved busy;
        Cons watch rest ↦
          match watch {
            MkWatch name _ ↦
              MkRound (Cons Watch (MkWatch name state) past) rest last progress moved busy
          }
      }
  }
```

The name is opened to see what it leads to, because only that follows a link and
shows whether the file may be read, as in GNU. A named pipe is not opened, since
that would wait for its writer.

```ken
proc name_seen (follower : Follower) (name : Bytes) : HostIO APartial NameSeen visits [FS] =
  match follower {
    MkFollower cap _ _ _ _ _ ↦
      match name {
        b"" ↦ host_pure APartial NameSeen (Unreachable IOError.NotFound);
        _ ↦
          host_bind
            APartial
            (Result FileError FileMetadata)
            NameSeen
            (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap name))
            (λentry.
              match entry {
                Err (MkFileError _ _ cause) ↦ host_pure APartial NameSeen (Unreachable cause);
                Ok metadata ↦
                  match is_fifo (metadata_kind metadata) {
                    True ↦ host_pure APartial NameSeen NotAFile;
                    False ↦ opened_to_see cap name
                  }
              })
      }
  }

fn is_fifo (kind : FileKind) : Bool =
  match kind {
    FileKind.KFifo ↦ True;
    FileKind.KFile ↦ False;
    FileKind.KDirectory ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False;
    FileKind.KSymlink ↦ False;
    FileKind.KOther ↦ False
  }

proc opened_to_see (cap : Cap APartial) (name : Bytes) : HostIO APartial NameSeen visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult NameSeen NameSeen))
    NameSeen
    (withResource
      APartial
      NameSeen
      NameSeen
      cap
      name
      ResourceOpenMode.ResourceRead
      (λfile.
        resource_as_error
          APartial
          NameSeen
          (host_bind
            APartial
            (Result ResourceError FileMetadata)
            NameSeen
            (resourceMetadata APartial file)
            (λdescribed.
              host_pure
                APartial
                NameSeen
                (match file_identity described {
                  None ↦ NotAFile;
                  Some found ↦ LeadsTo found
                })))))
    (λdone.
      host_pure
        APartial
        NameSeen
        (match done {
          Err (MkFileError _ _ cause) ↦ Unreachable cause;
          Ok bracket ↦
            match resource_bracket_end NameSeen bracket {
              ResourceReleased seen ↦ seen;
              ResourceUnreleased seen _ ↦ seen;
              ResourceNoValue _ ↦ NotAFile
            }
        }))

proc look_at
      (follower : Follower)
      (has_room : Bool)
      (round : Round)
      (name : Bytes)
      (file : Resource ResourceKind.FsHandle)
      (held : Identity)
      (at : Position)
    : HostIO APartial (Turn Round Answer)
    visits [FS, Console] =
  match follower {
    MkFollower _ _ _ way _ _ ↦
      host_bind
        APartial
        NameSeen
        (Turn Round Answer)
        (match way {
          ByDescriptor ↦ host_pure APartial NameSeen (LeadsTo held);
          ByName ↦ name_seen follower name
        })
        (λseen.
          host_bind
            APartial
            (Result ResourceError FileMetadata)
            (Turn Round Answer)
            (resourceMetadata APartial file)
            (λdescribed.
              let size : Int =
                size_now at described
              in
                act_on
                  follower
                  has_room
                  name
                  file
                  held
                  size
                  (one_look way held at size seen)
                  (offset_of at)
                  round))
  }

fn offset_of (at : Position) : Int =
  match at {
    MkPosition offset _ ↦ offset
  }

-- A file that does not tell its size has not changed.
fn size_now (at : Position) (described : Result ResourceError FileMetadata) : Int =
  match described {
    Ok metadata ↦ metadata_size metadata;
    Err _ ↦
      match at {
        MkPosition _ seen ↦ seen
      }
  }

-- Does the acts of one look in turn.
proc act_on
      (follower : Follower)
      (has_room : Bool)
      (name : Bytes)
      (file : Resource ResourceKind.FsHandle)
      (held : Identity)
      (size : Int)
      (acts : List Act)
      (offset : Int)
      (round : Round)
    : HostIO APartial (Turn Round Answer)
    visits [FS, Console] =
  match round {
    MkRound past later last progress moved busy ↦
      match acts {
        Nil ↦
          look_again (after_name round (Opened file held (MkPosition offset size)) progress);
        Cons act more ↦
          match act {
            SayTruncated ↦
              host_bind
                APartial
                Settled
                (Turn Round Answer)
                (said
                  (bytes_concat (shell_escape_operand_bytes name) b": file truncated")
                  GivenUp
                  progress)
                (λsettled.
                  match settled {
                    RunOver code ↦ look_ends (Ended code);
                    MkSettled _ next ↦
                      act_on
                        follower
                        has_room
                        name
                        file
                        held
                        size
                        more
                        offset
                        (MkRound past later last next moved busy)
                  });
            WriteFrom start ↦
              host_bind
                APartial
                NowWritten
                (Turn Round Answer)
                (write_from follower name file start (place past) last progress)
                (λwritten.
                  match written {
                    WritingOver code ↦ look_ends (Ended code);
                    MkWrittenTo next_last next reached ↦
                      act_on
                        follower
                        has_room
                        name
                        file
                        held
                        size
                        more
                        reached
                        (MkRound past later next_last next moved busy)
                  });
            GoOver ↦
              host_bind
                APartial
                (Result ResourceError Unit)
                (Turn Round Answer)
                (release APartial file)
                (λ_. open_soon has_room (in_place round (Away Replaced)));
            LeaveFolder ↦ settle round (closed_folder follower name progress file);
            LeaveLost cause ↦
              host_bind
                APartial
                (Result ResourceError Unit)
                (Turn Round Answer)
                (release APartial file)
                (λ_. settle round (lost follower name progress cause))
          }
      }
  }

-- The same round, with a new state for the name that is looked at.
fn in_place (round : Round) (state : State) : Round =
  match round {
    MkRound past later last progress moved busy ↦
      match later {
        Nil ↦ round;
        Cons watch rest ↦
          match watch {
            MkWatch name _ ↦
              MkRound past (Cons Watch (MkWatch name state) rest) last progress moved busy
          }
      }
  }

fn place (past : List Watch) : Int =
  match past {
    Nil ↦ 0;
    Cons _ more ↦ add_int (place more) 1
  }

-- The place written last, what was written, and the offset after it. Or the run is over.
data NowWritten = MkWrittenTo Int Progress Int | WritingOver ExitCode

-- Writes a file from an offset to its end. There is a header only if there is text, and
-- another name was written last.
proc write_from
      (follower : Follower)
      (name : Bytes)
      (file : Resource ResourceKind.FsHandle)
      (start : Int)
      (here : Int)
      (last : Int)
      (progress : Progress)
    : HostIO APartial NowWritten
    visits [FS, Console] =
  match follower {
    MkFollower _ buffer plan _ _ _ ↦
      host_bind
        APartial
        InputChunk
        NowWritten
        (read_file file buffer start)
        (λobserved.
          match observed {
            InputEnd ↦ host_pure APartial NowWritten (MkWrittenTo last progress start);
            InputFailed e ↦ not_written name (resource_reason e) last progress start;
            InputOctets chunk ↦
              match progress {
                MkProgress headed fine output ↦
                  let headers : Bool =
                    bool_and (has_headers plan) (bool_not (eq_int here last))
                  in
                    host_bind
                      APartial
                      (Result Halt Output)
                      NowWritten
                      (put
                        (match headers {
                          True ↦ bytes_concat (header headed name) chunk;
                          False ↦ chunk
                        })
                        (counted_anew output))
                      (λsent.
                        match sent {
                          Err halt ↦ writing_over (give_up halt);
                          Ok next ↦
                            host_bind
                              APartial
                              Copied
                              NowWritten
                              (copy
                                EachOctet
                                (read_file file buffer)
                                SkipNone
                                (add_int start (bytes_length chunk))
                                next)
                              (all_written name here (bool_or headed headers) fine)
                        })
              }
          })
  }

fn has_headers (plan : Plan) : Bool =
  match plan {
    MkPlan _ _ headers _ ↦ headers
  }

-- What earlier looks wrote is out of the way.
fn counted_anew (output : Output) : Output =
  match output {
    MkOutput _ lost ↦ MkOutput 0 lost
  }

proc all_written
      (name : Bytes) (here : Int) (headed : Bool) (fine : Bool) (copied : Copied)
    : HostIO APartial NowWritten
    visits [Console] =
  match copied {
    CopyHalted halt ↦ writing_over (give_up halt);
    MkCopied output problem reached ↦
      let next : Progress =
        MkProgress headed fine output
      in
        match has_lost output {
          True ↦ writing_over (finish False output);
          False ↦
            match problem {
              None ↦ host_pure APartial NowWritten (MkWrittenTo here next reached);
              Some why ↦ not_written name why here next reached
            }
        }
  }

proc writing_over
      (ending : HostIO APartial ExitCode)
    : HostIO APartial NowWritten
    visits [Console] =
  host_bind
    APartial
    ExitCode
    NowWritten
    ending
    (λcode. host_pure APartial NowWritten (WritingOver code))

proc not_written
      (name : Bytes) (why : Bytes) (last : Int) (progress : Progress) (reached : Int)
    : HostIO APartial NowWritten
    visits [Console] =
  host_bind
    APartial
    Settled
    NowWritten
    (said (cannot_read name why) GivenUp progress)
    (λsettled.
      host_pure
        APartial
        NowWritten
        (match settled {
          RunOver code ↦ WritingOver code;
          MkSettled _ next ↦ MkWrittenTo last next reached
        }))
```

### Between two looks

After the first look, in which the names were opened, the tool looks again at
once, as GNU does.

```ken
proc end_look
      (follower : Follower)
      (has_room : Bool)
      (watches : List Watch)
      (last : Int)
      (progress : Progress)
      (moved : Bool)
      (busy : Bool)
    : HostIO APartial (Turn Round Answer)
    visits [Console, Clock] =
  match follower {
    MkFollower _ _ _ way retry interval ↦
      match any_left retry watches {
        False ↦
          host_bind
            APartial
            ExitCode
            (Turn Round Answer)
            (complain b"no files remaining")
            (λcode. look_ends (Ended code));
        True ↦
          let next : Round =
            MkRound (Nil Watch) watches last progress moved False
          in
            match may_close way moved busy has_room {
              True ↦ look_ends (CloseAll next);
              False ↦
                match is_first_look moved busy {
                  True ↦ look_again next;
                  False ↦
                    host_bind
                      APartial
                      Unit
                      (Turn Round Answer)
                      (sleep_for interval)
                      (λ_. look_again next)
                }
            }
      }
  }

fn any_left (retry : Bool) (watches : List Watch) : Bool =
  match watches {
    Nil ↦ False;
    Cons watch rest ↦
      match watch {
        MkWatch _ state ↦
          bool_or
            (match state {
              Opened _ _ _ ↦ True;
              Away _ ↦ retry;
              Unopened ↦ True;
              Shut _ _ ↦ True;
              GivenUp ↦ False
            })
            (any_left retry rest)
      }
  }

-- Whether to close all files after this look and open them again.
fn may_close (way : FollowWay) (moved : Bool) (busy : Bool) (has_room : Bool) : Bool =
  match way {
    ByDescriptor ↦ False;
    ByName ↦ bool_and moved (bool_not (bool_and busy has_room))
  }

proc sleep_for (interval : Int) : HostIO APartial Unit visits [Clock] =
  host_bind
    APartial
    MonotonicInstant
    Unit
    (host_clock APartial MonotonicInstant monotonic_now)
    (λnow.
      match now {
        MonotonicInstant.MkMonotonicInstant reading ↦
          host_clock
            APartial
            Unit
            (sleep_until
              (Deadline.MkDeadline
                (MonotonicInstant.MkMonotonicInstant
                  (at_most last_moment (add_int reading interval)))))
      })

-- 2^64 - 1, the last moment to which the clock can sleep.
const last_moment : Int = 18446744073709551615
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
  standard output refused a write. Or the tool followed, and no file was left to
  follow.

These are GNU's codes. A run that follows does not end by itself with 0.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`, and with `---disable-inotify` for the
options that follow. All have test rows, but for the last two and where it says so:

- **Following standard input.** With `-f` it is written to its end, and then
  `cannot follow standard input; giving up on this name` is printed. GNU follows
  it if it is a file, and ends quietly with exit 0 if it is a pipe. Ken's host
  cannot yet tell the two apart. `RT-CONSOLE-STANDARD-INPUT-METADATA` brings
  that.
- **`--pid` with an option that follows** is refused, unless a PID is 0. GNU
  goes on until the process has ended. Ken's host cannot yet ask whether a
  process still runs.
- **A lost write while following** ends the run with the message for it and exit
  1. GNU goes on after some of them.
- **When a name is looked at.** GNU, without inotify, looks at a name only after
  several looks in which its file did not change. This tool looks at it every
  time. So it goes over to a new file sooner, and what is written to the old
  file after that is not written out. If another file grew in the same look, the
  order of the two can differ.
- **A file that is emptied while several are followed.** Both report
  `file truncated`. Without inotify, GNU then writes the header of that file with
  nothing under it, unless it was the last one that was written. The tool writes
  a header only before octets, as GNU does with inotify.
- **Events between two looks.** What is over before the tool looks again is not
  reported. GNU with inotify may see it.
- **A named pipe that takes a followed name** is reported as an untailable file,
  since opening it would wait for its writer. GNU follows it.
- **Closing and opening again.** After a file was replaced, the tool closes the
  other files and opens them again. If one is written to and then replaced
  between its last look and that moment, those octets are lost. A test cannot
  reach that moment, so this has no row.
- **A folder and `-c N` on tmpfs.** GNU goes on after a folder there, and ends
  the run on ext4. This tool always ends it. The rows were measured on ext4.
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
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **A reader that goes while nothing is written.** GNU looks at a pipe that it
  writes to, and ends as soon as nobody reads it. Ken's host cannot ask that, so
  the tool learns it at its next write. After `tail -f f | head -n 1` it goes on
  until `f` changes.
- **Following a named pipe or a terminal.** With `-f` it is written to its end,
  and then `cannot follow end of this type of file; giving up on this name` is
  printed. GNU goes on with what a later writer gives.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.
- **Standard input is read from where it stands to its end,** also when it is a
  file. GNU looks for the last lines from the end of that file. Both write the
  same and leave the file at its end.
- **Sizes out of reach.** After `2^54` reads the tool prints `File too large`
  and exits 1. No file is that long, since a full read has 4096 octets and a
  file has fewer than 2^63. A pipe can give one octet at a time, and then a read
  takes about 5 ms, so the end is about three million years away. A tool that
  follows ends in the same way after as many steps, with one for each name and
  one more in every look. That is why this one has no row.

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

While the tool follows, a look takes this much processor time, with the same
debug build:

| Files | `-F`, nothing changed |
|---:|---:|
| 1 | 24 ms |
| 4 | 84 ms |
| 16 | 380 ms |

The memory does not grow with the looks, but for a few levels of the loop, at
most 54.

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
- **`repeat_growing` is written here.** `repeat_turns` puts all its 54 levels
  around every step. One look at one file took 51 ms with it and takes 24 ms
  with this loop, 16 files took 857 ms and take 380 ms, and copying 4 MiB took
  91 s and takes 86 s. A copy of 64 KiB takes the same with both.
- **A file can be held only inside a function.** `withResource` closes files in
  the reverse order, so a file that is replaced cannot make room for its
  successor while others stay open. That is why the tool opens files inside
  files and goes back at times. Each level costs about 0.1 ms for each operation
  in it.
- **`old` is a keyword.** A parameter of that name is refused with
  `expected Eq, found LParen`, which does not say so.
- **No number literal in a type.** A law that needs the offset 0 names a
  constant for it, here `file_start`.
- **Copied code.** The option loop, the numbers and the messages follow
  `examples/head`, and the environment `examples/uniq`. No catalog package holds
  an option parser.
- **There is no native program.** `ken native-build` checks the tool and then
  refuses it:

  ```text
  error[E0079]: ken native-build: unsupported checked-core expression lowering
  for decl:native-program::tail_each [host_computation_as_data]: the call at
  checked path [...] performs a HostIO computation where it is built; native code
  cannot keep the computation as data
  ```

  This is the first refusal. The tool runs in the interpreter and makes no native
  claim.
