# `touch`: set the times of files

`touch` sets the access time and the modification time of files, and makes an
empty file for each name that is missing, as GNU `touch` 9.7 does with
`LC_ALL=C`. Run it with filesystem write access:

```sh
ken run examples/touch/touch.ken.md -- [OPTION]... FILE...
```

Both times become now, unless an option names another time.

| Option | Effect |
|---|---|
| `-a` | set only the access time |
| `-m` | set only the modification time |
| `--time=WORD` | `atime`, `access` or `use` is `-a`; `mtime` or `modify` is `-m` |
| `-c`, `--no-create` | make no file |
| `-h`, `--no-dereference` | set the times of a link itself, and make no file |
| `-r FILE`, `--reference=FILE` | take both times from FILE |
| `-t STAMP` | set the time `[[CC]YY]MMDDhhmm[.ss]` |
| `-d DATE`, `--date=DATE` | set the time DATE |
| `-f` | nothing; it is there for old scripts |
| `--help`, `--version` | print this tool's text and exit |

DATE is a number of seconds since 1970 such as `@1577934245.5`, or a calendar
date such as `2020-01-02` or `2020-01-02 03:04:05.5 +02:00`. The section
[Dates](#dates) has the whole form.

**Every FILE must be under the working directory, and its path relative.** The
host refuses the others with `Capability denied`.

**A date without a zone is a date in UTC.** If `TZ` names another zone, the tool
refuses such a date, since it would set a wrong time.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [Which time to set](#which-time-to-set)
4. [Dates](#dates)
5. [From a date to a time](#from-a-date-to-a-time)
6. [Touching a file](#touching-a-file)
7. [Messages and exit codes](#messages-and-exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## The program

The options say which times to set and where they come from. Then the tool goes
through the files in order. One that fails gets a message, and the others are
still done.

`FollowWithinScope` lets the host go through a link, if it stays in the working
directory. The clock gives only the year for a STAMP without one. It does not
give the time "now": that is left to the host, as
[Which time to set](#which-time-to-set) explains.

```ken
program capabilities FS AFull FollowWithinScope

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (FS, file_metadata, set_entry_times, set_times, writeFile)

import Capability.Filesystem.Path.Name (dir_name)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_fs, host_pure)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    resourceMetadata,
    withResource)

import Capability.Time.WallClock (wall_now)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (sym)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, reverse)

import Data.Filesystem.Metadata (metadata_accessed, metadata_modified)

import Data.Numeric.Binary (bin_to_int)

import Data.Numeric.Nat.Arithmetic (nat_to_int)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

import Data.Time.CivilDate
  (UtcDateTime,
    civil_hour,
    civil_minute,
    civil_month,
    civil_month_day,
    civil_second,
    civil_year,
    utc_clock,
    utc_date,
    utc_from_unix)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console, Clock] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          host_bind
            AFull
            Instant
            ExitCode
            (host_clock AFull Instant wall_now)
            (λnow.
              match read_options
                (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
                now no_settings argv {
                Err ending ↦ finish_early ending;
                Ok settings ↦ run_settings cap (or_empty (environment_value b"TZ" env)) settings
              })
      }
  }

proc run_settings
      (cap : Cap AFull) (zone : Bytes) (settings : Settings)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings switches sources operands ↦
      match wanted_time zone sources {
        Err ending ↦ finish_early ending;
        Ok wanted ↦
          host_bind
            AFull
            (Result Ending Times)
            ExitCode
            (times_wanted cap switches wanted)
            (λfound.
              match found {
                Err ending ↦ finish_early ending;
                Ok times ↦
                  match reverse Bytes operands {
                    Nil ↦ finish_early (misuse b"missing file operand");
                    Cons first rest ↦ touch_all cap switches times False (Cons Bytes first rest)
                  }
              })
      }
  }

proc touch_all
      (cap : Cap AFull)
      (switches : Switches)
      (times : Times)
      (failed : Bool)
      (paths : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match paths {
    Nil ↦
      host_pure
        AFull
        ExitCode
        (match failed {
          True ↦ ExitCode.Failure 1;
          False ↦ ExitCode.Success
        });
    Cons path rest ↦
      host_bind
        AFull
        (Option Bytes)
        ExitCode
        (touch cap switches times path)
        (λproblem.
          match problem {
            None ↦ touch_all cap switches times failed rest;
            Some message ↦
              host_bind
                AFull
                Unit
                ExitCode
                (complain message)
                (λ_. touch_all cap switches times True rest)
          })
  }
```

## Options

Options may come before or after a FILE, until `--`. If `POSIXLY_CORRECT` is set,
even to nothing, the first FILE ends them. Letters may share a cluster, and `-d`,
`-r` and `-t` take the rest of their cluster or the next argument.

`-a`, `-m` and `--time` add up, so `-a -m` sets both times, like neither. Of
several `-d` the last one counts, and so it is with `-r` and `-t`.

As in GNU, a STAMP and a WORD are read as soon as they are met. So a wrong one is
reported before a later wrong option, and a wrong STAMP also if another follows. A
DATE is read when all options are known.

```ken
-- Make no file, act on a link itself, set the access time, set the modification time.
data Switches = MkSwitches Bool Bool Bool Bool

-- What `-t`, `-d` and `-r` said.
data Sources = MkSources (Option Instant) (Option Bytes) (Option Bytes)

-- The operands come newest first.
data Settings = MkSettings Switches Sources (List Bytes)

const no_settings : Settings =
  MkSettings
    (MkSwitches False False False False)
    (MkSources (None Instant) (None Bytes) (None Bytes))
    (Nil Bytes)

-- Why the arguments ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

data Switch = NoCreateSwitch | EntrySwitch | AccessSwitch | ModificationSwitch | OldSwitch

data Valued = StampOption | DateOption | ReferenceOption | TimeOption

-- What one argument leaves: the settings or the end of the run, or an option that waits
-- for its value, with the refusal for a missing one.
data Step = Done (Result Ending Settings) | WantsValue Valued Settings Ending

fn read_options
      (posix : Bool) (now : Instant) (seen : Settings) (argv : List Bytes)
    : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Ending Settings (with_operands seen argv);
            False ↦ read_options posix now (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Ending Settings (with_operands seen rest);
        ShortOptions letters ↦ read_step posix now (read_letters now seen letters) rest;
        LongOption name ↦ read_step posix now (read_long now seen first (split_value name)) rest
      }
  }

fn read_step
      (posix : Bool) (now : Instant) (step : Step) (rest : List Bytes)
    : Result Ending Settings =
  match step {
    Done outcome ↦
      match outcome {
        Err ending ↦ Err Ending Settings ending;
        Ok settings ↦ read_options posix now settings rest
      };
    WantsValue option settings missing ↦
      match rest {
        Nil ↦ Err Ending Settings missing;
        Cons value more ↦
          match with_value now option value settings {
            Err ending ↦ Err Ending Settings ending;
            Ok later ↦ read_options posix now later more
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

fn read_letters (now : Instant) (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Done (Ok Ending Settings seen);
    Cons letter more ↦
      match letter {
        97 ↦ read_letters now (with_switch AccessSwitch seen) more;
        99 ↦ read_letters now (with_switch NoCreateSwitch seen) more;
        102 ↦ read_letters now (with_switch OldSwitch seen) more;
        104 ↦ read_letters now (with_switch EntrySwitch seen) more;
        109 ↦ read_letters now (with_switch ModificationSwitch seen) more;
        100 ↦ letter_value now DateOption b"d" more seen;
        114 ↦ letter_value now ReferenceOption b"r" more seen;
        116 ↦ letter_value now StampOption b"t" more seen;
        _ ↦
          Done
            (Err
              Ending
              Settings
              (misuse
                (around
                  b"invalid option -- '"
                  (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                  b"'")))
      }
  }

fn letter_value
      (now : Instant) (option : Valued) (letter : Bytes) (more : List UInt8) (seen : Settings)
    : Step =
  match more {
    Nil ↦
      WantsValue option seen (misuse (around b"option requires an argument -- '" letter b"'"));
    Cons _ _ ↦ Done (with_value now option (list_to_bytes more) seen)
  }

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings switches sources operands ↦
      MkSettings (switched switch switches) sources operands
  }

fn switched (switch : Switch) (switches : Switches) : Switches =
  match switches {
    MkSwitches no_create entry access modification ↦
      match switch {
        NoCreateSwitch ↦ MkSwitches True entry access modification;
        EntrySwitch ↦ MkSwitches no_create True access modification;
        AccessSwitch ↦ MkSwitches no_create entry True modification;
        ModificationSwitch ↦ MkSwitches no_create entry access True;
        OldSwitch ↦ switches
      }
  }

fn with_value
      (now : Instant) (option : Valued) (value : Bytes) (seen : Settings)
    : Result Ending Settings =
  match seen {
    MkSettings switches sources operands ↦
      match sources {
        MkSources stamp date reference ↦
          match option {
            DateOption ↦
              Ok
                Ending
                Settings
                (MkSettings switches (MkSources stamp (Some Bytes value) reference) operands);
            ReferenceOption ↦
              Ok
                Ending
                Settings
                (MkSettings switches (MkSources stamp date (Some Bytes value)) operands);
            StampOption ↦
              match read_stamp now (bytes_to_list value) {
                None ↦ Err Ending Settings (invalid_date value);
                Some given ↦
                  Ok
                    Ending
                    Settings
                    (MkSettings
                      switches
                      (MkSources (Some Instant given) date reference)
                      operands)
              };
            TimeOption ↦
              match time_word value {
                Err ending ↦ Err Ending Settings ending;
                Ok switch ↦ Ok Ending Settings (with_switch switch seen)
              }
          }
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings switches sources operands ↦
      MkSettings switches sources (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn misuse (problem : Bytes) : Ending = Refusal (bytes_concat problem try_help)

const try_help : Bytes = b"\nTry 'touch --help' for more information."

fn invalid_date (written : Bytes) : Ending =
  Refusal (bytes_concat b"invalid date format " (quote_operand_bytes written))

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

fn or_empty (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some given ↦ given
  }
```

### Long options

A long option may be shortened to any prefix that fits one name only, so `--ref`
is `--reference`. The table has the order in which GNU lists the names when a
prefix is ambiguous. A WORD may be shortened too, if all words that fit mean the
same time.

```ken
data LongKind = LongSwitch Switch | LongValued Valued | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--time" (LongValued TimeOption))
    (Cons LongName (MkLongName b"--no-create" (LongSwitch NoCreateSwitch))
    (Cons LongName (MkLongName b"--date" (LongValued DateOption))
    (Cons LongName (MkLongName b"--reference" (LongValued ReferenceOption))
    (Cons LongName (MkLongName b"--no-dereference" (LongSwitch EntrySwitch))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText version_text))
    (Nil LongName)))))))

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
fn read_long (now : Instant) (seen : Settings) (argument : Bytes) (long : Long) : Step =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ stop (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen now seen only value;
            Cons _ _ ↦
              stop
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
  }

fn stop (ending : Ending) : Step = Done (Err Ending Settings ending)

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ starts_with start name
  }

fn starts_with (start : Bytes) (whole : Bytes) : Bool =
  match bytes_slice whole 0 (bytes_length start) {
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

fn chosen (now : Instant) (seen : Settings) (found : LongName) (value : Option Bytes) : Step =
  match found {
    MkLongName name kind ↦
      match kind {
        LongSwitch switch ↦
          without_value name value (Done (Ok Ending Settings (with_switch switch seen)));
        LongText text ↦ without_value name value (stop (OwnText text));
        LongValued option ↦
          match value {
            None ↦
              WantsValue
                option
                seen
                (misuse (around b"option '" name b"' requires an argument"));
            Some given ↦ Done (with_value now option given seen)
          }
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

-- Only the empty WORD fits words for both times.
fn time_word (word : Bytes) : Result Ending Switch =
  match word {
    b"" ↦ Err Ending Switch (wrong_word b"ambiguous" word);
    _ ↦
      match bool_or
        (starts_with word b"atime")
        (bool_or (starts_with word b"access") (starts_with word b"use")) {
        True ↦ Ok Ending Switch AccessSwitch;
        False ↦
          match bool_or (starts_with word b"mtime") (starts_with word b"modify") {
            True ↦ Ok Ending Switch ModificationSwitch;
            False ↦ Err Ending Switch (wrong_word b"invalid" word)
          }
      }
  }

fn wrong_word (what : Bytes) (word : Bytes) : Ending =
  misuse
    (bytes_join
      (Cons Bytes what
      (Cons Bytes b" argument "
      (Cons Bytes (quote_operand_bytes word)
      (Cons Bytes b" for '--time'\nValid arguments are:\n"
      (Cons Bytes b"  - 'atime', 'access', 'use'\n"
      (Cons Bytes b"  - 'mtime', 'modify'"
      (Nil Bytes))))))))

const version_text : Bytes = b"touch (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: touch [OPTION]... FILE...\n"
    (Cons Bytes b"Set the access and modification times of each FILE to now, and make\n"
    (Cons Bytes b"an empty file for a name that is missing.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -a                     set only the access time\n"
    (Cons Bytes b"  -m                     set only the modification time\n"
    (Cons Bytes b"      --time=WORD        atime, access, use: -a; mtime, modify: -m\n"
    (Cons Bytes b"  -c, --no-create        make no file\n"
    (Cons Bytes b"  -h, --no-dereference   set the times of a link itself; make no file\n"
    (Cons Bytes b"  -r, --reference=FILE   take both times from FILE\n"
    (Cons Bytes b"  -t [[CC]YY]MMDDhhmm[.ss]  set this time\n"
    (Cons Bytes b"  -d, --date=DATE        set this time: @SECONDS, or a date such as\n"
    (Cons Bytes b"                         '2020-01-02 03:04:05.5 +02:00'\n"
    (Cons Bytes b"  -f                     nothing\n"
    (Cons Bytes b"      --help             print this text\n"
    (Cons Bytes b"      --version          print the tool's name\n"
    (Nil Bytes)))))))))))))))))
```

## Which time to set

`-t` cannot stand beside `-d` or `-r`. `-d` beside `-r` would name a time relative
to the times of FILE. This tool reads no such DATE, and refuses `-d` there.

**"Now" goes to the host as `FileTime.Now`.** The tool does not read the clock and
pass the result on. The difference counts for a file that belongs to somebody
else: Linux lets a user who may write it set both times to now, and refuses that
user every other time.

A time that is not to be set is `FileTime.Unchanged`, so the host leaves it as it
is.

```ken
data Wanted = WantNow | WantTime Instant | WantTimesOf Bytes

fn wanted_time (zone : Bytes) (sources : Sources) : Result Ending Wanted =
  match sources {
    MkSources stamp date reference ↦
      match stamp {
        Some given ↦
          match bool_or (is_some Bytes date) (is_some Bytes reference) {
            True ↦ Err Ending Wanted (misuse b"cannot specify times from more than one source");
            False ↦ in_utc zone given
          };
        None ↦
          match date {
            Some written ↦
              match reference {
                Some _ ↦ Err Ending Wanted (invalid_date written);
                None ↦ wanted_date zone written
              };
            None ↦
              match reference {
                Some name ↦ Ok Ending Wanted (WantTimesOf name);
                None ↦ Ok Ending Wanted WantNow
              }
          }
      }
  }

fn wanted_date (zone : Bytes) (written : Bytes) : Result Ending Wanted =
  match read_date (bytes_to_list written) {
    None ↦ Err Ending Wanted (invalid_date written);
    Some dated ↦
      match dated {
        SinceEpoch instant ↦ Ok Ending Wanted (WantTime instant);
        OnCalendar stamp has_zone ↦
          match instant_of stamp {
            None ↦ Err Ending Wanted (invalid_date written);
            Some instant ↦
              match has_zone {
                True ↦ Ok Ending Wanted (WantTime instant);
                False ↦ in_utc zone instant
              }
          }
      }
  }

-- For a date without a zone. An unset TZ counts as an empty one, which is UTC.
fn in_utc (zone : Bytes) (instant : Instant) : Result Ending Wanted =
  match zone {
    b"" ↦ Ok Ending Wanted (WantTime instant);
    b"UTC" ↦ Ok Ending Wanted (WantTime instant);
    b"UTC0" ↦ Ok Ending Wanted (WantTime instant);
    _ ↦
      Err
        Ending
        Wanted
        (Refusal
          (around
            b"unsupported time zone TZ="
            (quote_operand_bytes zone)
            b" for a date without a zone"))
  }

-- The access time and the modification time.
data Times = MkTimes FileTime FileTime

proc times_wanted
      (cap : Cap AFull) (switches : Switches) (wanted : Wanted)
    : HostIO AFull (Result Ending Times)
    visits [FS] =
  match wanted {
    WantNow ↦
      host_pure
        AFull
        (Result Ending Times)
        (Ok Ending Times (selected switches FileTime.Now FileTime.Now));
    WantTime instant ↦
      host_pure
        AFull
        (Result Ending Times)
        (Ok Ending Times (selected switches (FileTime.At instant) (FileTime.At instant)));
    WantTimesOf name ↦
      host_bind
        AFull
        (Result IOError FileMetadata)
        (Result Ending Times)
        (attributes cap (acts_on_entry switches) name)
        (λfound.
          host_pure
            AFull
            (Result Ending Times)
            (match found {
              Err cause ↦ Err Ending Times (no_attributes name cause);
              Ok metadata ↦
                match metadata_accessed metadata {
                  None ↦ Err Ending Times (no_attributes name IOError.Unsupported);
                  Some accessed ↦
                    match metadata_modified metadata {
                      None ↦ Err Ending Times (no_attributes name IOError.Unsupported);
                      Some modified ↦
                        Ok
                          Ending
                          Times
                          (selected switches (FileTime.At accessed) (FileTime.At modified))
                    }
                }
            }))
  }

fn no_attributes (name : Bytes) (cause : IOError) : Ending =
  Refusal (file_problem b"failed to get attributes of " name cause)

-- With neither `-a` nor `-m`, both times are set.
fn selected (switches : Switches) (accessed : FileTime) (modified : FileTime) : Times =
  match switches {
    MkSwitches _ _ access modification ↦
      match access {
        True ↦
          match modification {
            True ↦ MkTimes accessed modified;
            False ↦ MkTimes accessed FileTime.Unchanged
          };
        False ↦
          match modification {
            True ↦ MkTimes FileTime.Unchanged modified;
            False ↦ MkTimes accessed modified
          }
      }
  }

fn acts_on_entry (switches : Switches) : Bool =
  match switches {
    MkSwitches _ entry _ _ ↦ entry
  }
```

`file_metadata` describes a link itself. For the file that a link leads to, the
tool opens the name for metadata, which needs no permission on the file.

```ken
proc attributes
      (cap : Cap AFull) (of_entry : Bool) (name : Bytes)
    : HostIO AFull (Result IOError FileMetadata)
    visits [FS] =
  match name {
    b"" ↦
      host_pure AFull (Result IOError FileMetadata) (Err IOError FileMetadata IOError.NotFound);
    _ ↦ attributes_of cap of_entry name
  }

proc attributes_of
      (cap : Cap AFull) (of_entry : Bool) (name : Bytes)
    : HostIO AFull (Result IOError FileMetadata)
    visits [FS] =
  match of_entry {
    True ↦
      host_bind
        AFull
        (Result FileError FileMetadata)
        (Result IOError FileMetadata)
        (host_fs AFull (Result FileError FileMetadata) (file_metadata AFull cap name))
        (λfound.
          host_pure
            AFull
            (Result IOError FileMetadata)
            (match found {
              Err problem ↦ Err IOError FileMetadata (cause_of problem);
              Ok metadata ↦ Ok IOError FileMetadata metadata
            }));
    False ↦
      with_file
        (Result IOError FileMetadata)
        cap
        name
        ResourceOpenMode.ResourceMetadata
        (λcause. Err IOError FileMetadata cause)
        describe
  }

proc describe
      (file : Resource ResourceKind.FsHandle)
    : HostIO AFull (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError FileMetadata)
    (Result IOError FileMetadata)
    (resourceMetadata AFull file)
    (λfound.
      host_pure
        AFull
        (Result IOError FileMetadata)
        (match found {
          Ok metadata ↦ Ok IOError FileMetadata metadata;
          Err problem ↦
            Err
              IOError
              FileMetadata
              (match resource_io_error problem {
                Some cause ↦ cause;
                None ↦ input_output
              })
        }))

-- Opens a file, uses it and closes it. `unopened` is the answer if it does not open.
proc with_file
      (r : Type)
      (cap : Cap AFull)
      (name : Bytes)
      (mode : ResourceOpenMode)
      (unopened : IOError → r)
      (body : Resource ResourceKind.FsHandle → HostIO AFull r)
    : HostIO AFull r
    visits [FS] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult r r))
    r
    (withResource
      AFull
      r
      r
      cap
      name
      mode
      (λfile.
        host_bind
          AFull
          r
          (ResourceBodyResult r r)
          (body file)
          (λvalue. host_pure AFull (ResourceBodyResult r r) (ResourceBodyErr r r value))))
    (λdone.
      host_pure
        AFull
        r
        (match done {
          Err problem ↦ unopened (cause_of problem);
          Ok bracket ↦
            match bracket {
              ResourceBracketOk value ↦ value;
              ResourceBracketBodyError value ↦ value;
              ResourceBracketReleaseError _ ↦ unopened input_output;
              ResourceBracketBodyAndReleaseError value _ ↦ value
            }
        }))

fn cause_of (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ cause ↦ cause
  }

-- EIO, for an error of the handle that names no cause of the host.
const input_output : IOError = IOError.Other 5
```

## Dates

A STAMP has 8, 10 or 12 digits and may end in `.` and two more:

- With 8 digits, `MMDDhhmm`, the year is this one, in UTC.
- With 10, the first two are the year. `69` to `99` mean 1969 to 1999, and `00`
  to `68` mean 2000 to 2068.
- With 12, the first four are the year.
- The second may be `60`, which is the first second of the next minute.

A DATE is one of these, with blanks before or after it if need be:

- `@N` or `@N.F`, a number of seconds since 1970-01-01 00:00:00 UTC. A sign may
  follow the `@`, and blanks may stand between the two.
- `YYYY-MM-DD`, alone or with a time `hh:mm`, `hh:mm:ss` or `hh:mm:ss.F` after a
  `T` or blanks. Each number but the year may have one digit instead of two.
- After the date or the time, `Z` or `UTC`. After a time also an offset `+hh`,
  `+hhmm` or `+hh:mm`, or the same with `-`, of at most 24 hours. Blanks may stand
  before it.

`,` serves for the `.` before a fraction. Digits after the ninth are cut, so the
time is the last nanosecond that is not later than DATE, also before 1970. In a
DATE the second `60` is refused.

GNU reads many more forms, such as `yesterday`. The tool refuses them with the
text that GNU has for a date it cannot read.

```ken
-- Year, month, day, hour, minute, second and nanosecond, as they are written.
data CivilTime = MkCivilTime Int Int Int Int Int Int Int

-- A written time, and by how many seconds the time meant is later than the same
-- figures in UTC. For the zone +02:00 this is -7200. For the second 60, which stands
-- here as 59, it is 1.
data Stamp = MkStamp CivilTime Int

fn read_stamp (now : Instant) (text : List UInt8) : Option Instant =
  match digits_first text {
    MkDigits value how_many rest ↦
      match stamp_second rest {
        None ↦ None Instant;
        Some second ↦
          match how_many {
            8 ↦
              match year_of now {
                None ↦ None Instant;
                Some year ↦ stamp_instant year value second
              };
            10 ↦ stamp_instant (full_year (div_int value 100000000)) value second;
            12 ↦ stamp_instant (div_int value 100000000) value second;
            _ ↦ None Instant
          }
      }
  }

fn full_year (two_digits : Int) : Int =
  match leq_int 69 two_digits {
    True ↦ add_int 1900 two_digits;
    False ↦ add_int 2000 two_digits
  }

fn stamp_second (text : List UInt8) : Option Int =
  match text {
    Nil ↦ Some Int 0;
    Cons first rest ↦
      match first {
        46 ↦
          match digits_first rest {
            MkDigits second how_many after ↦
              match how_many {
                2 ↦
                  match after {
                    Nil ↦ Some Int second;
                    Cons _ _ ↦ None Int
                  };
                _ ↦ None Int
              }
          };
        _ ↦ None Int
      }
  }

-- The last eight digits of `value` are month, day, hour and minute.
fn stamp_instant (year : Int) (value : Int) (second : Int) : Option Instant =
  let written : Int → CivilTime =
    λat.
      MkCivilTime
        year
        (two_digits_at value 1000000)
        (two_digits_at value 10000)
        (two_digits_at value 100)
        (two_digits_at value 1)
        at
        0
  in
    match second {
      60 ↦ instant_of (MkStamp (written 59) 1);
      _ ↦ instant_of (MkStamp (written second) 0)
    }

fn two_digits_at (value : Int) (place : Int) : Int = mod_int (div_int value place) 100

-- A DATE is a time by itself, or figures of the calendar. The `Bool` says whether a zone
-- was written.
data Dated = SinceEpoch Instant | OnCalendar Stamp Bool

fn read_date (text : List UInt8) : Option Dated =
  match skip_blanks text {
    Nil ↦ None Dated;
    Cons first rest ↦
      match first {
        64 ↦ read_seconds (skip_blanks rest);
        _ ↦ read_calendar (Cons UInt8 first rest)
      }
  }
```

### Seconds since 1970

The seconds, rounded down, must fit in 64 bits with a sign, as in GNU. The file
system may hold less. The host then sets the nearest time that it can.

```ken
fn read_seconds (text : List UInt8) : Option Dated =
  match text {
    Nil ↦ None Dated;
    Cons first rest ↦
      match first {
        45 ↦ signed_seconds True rest;
        43 ↦ signed_seconds False rest;
        _ ↦ signed_seconds False text
      }
  }

fn signed_seconds (negative : Bool) (text : List UInt8) : Option Dated =
  match digits_first text {
    MkDigits seconds how_many after ↦
      match how_many {
        0 ↦ None Dated;
        _ ↦
          match read_fraction after {
            None ↦ None Dated;
            Some fraction ↦
              match fraction {
                MkFraction nanos dropped rest ↦
                  match skip_blanks rest {
                    Cons _ _ ↦ None Dated;
                    Nil ↦
                      since_epoch
                        (signed_nanos
                          negative
                          (add_int (mul_int seconds billion) nanos)
                          dropped)
                  }
              }
          }
      }
  }

-- A negative number whose digits were cut is a little less than what is left of it.
fn signed_nanos (negative : Bool) (nanos : Int) (dropped : Bool) : Int =
  match negative {
    False ↦ nanos;
    True ↦
      match dropped {
        False ↦ sub_int 0 nanos;
        True ↦ sub_int (sub_int 0 nanos) 1
      }
  }

fn since_epoch (nanos : Int) : Option Dated =
  let seconds : Int =
    whole_seconds nanos
  in
    match bool_and
      (leq_int (sub_int 0 9223372036854775808) seconds)
      (leq_int seconds 9223372036854775807) {
      True ↦ Some Dated (SinceEpoch (Instant.MkInstant nanos));
      False ↦ None Dated
    }
```

### Calendar dates

```ken
fn read_calendar (text : List UInt8) : Option Dated =
  match digits_first text {
    MkDigits year how_many after_year ↦
      match how_many {
        4 ↦
          match number_after 45 after_year {
            None ↦ None Dated;
            Some (MkNumber month after_month) ↦
              match number_after 45 after_month {
                None ↦ None Dated;
                Some (MkNumber day after_day) ↦ read_after_date (MkDay year month day) after_day
              }
          };
        _ ↦ None Dated
      }
  }

data Day = MkDay Int Int Int

-- A digit here comes after a blank, since the day has taken all the digits before one.
fn read_after_date (day : Day) (text : List UInt8) : Option Dated =
  match text {
    Nil ↦ on_calendar day 0 0 0 0 NoZone;
    Cons mark after_mark ↦
      match mark {
        84 ↦ read_time day after_mark;
        _ ↦
          match skip_blanks text {
            Nil ↦ on_calendar day 0 0 0 0 NoZone;
            Cons first rest ↦
              match digit first {
                Some _ ↦ read_time day (Cons UInt8 first rest);
                None ↦
                  match read_zone (Cons UInt8 first rest) {
                    ZoneWord ↦ on_calendar day 0 0 0 0 ZoneWord;
                    Offset _ ↦ None Dated;
                    NoZone ↦ None Dated;
                    WrongZone ↦ None Dated
                  }
              }
          }
      }
  }

fn read_time (day : Day) (text : List UInt8) : Option Dated =
  match short_number text {
    None ↦ None Dated;
    Some (MkNumber hour after_hour) ↦
      match number_after 58 after_hour {
        None ↦ None Dated;
        Some (MkNumber minute after_minute) ↦
          match number_after 58 after_minute {
            None ↦ on_calendar day hour minute 0 0 (read_zone (skip_blanks after_minute));
            Some (MkNumber second after_second) ↦
              match read_fraction after_second {
                None ↦ None Dated;
                Some (MkFraction nanos _ rest) ↦
                  on_calendar day hour minute second nanos (read_zone (skip_blanks rest))
              }
          }
      }
  }

fn on_calendar
      (day : Day) (hour : Int) (minute : Int) (second : Int) (nanos : Int) (zone : Zone)
    : Option Dated =
  match day {
    MkDay year month date ↦
      let written : CivilTime =
        MkCivilTime year month date hour minute second nanos
      in
        match zone {
          WrongZone ↦ None Dated;
          NoZone ↦ Some Dated (OnCalendar (MkStamp written 0) False);
          ZoneWord ↦ Some Dated (OnCalendar (MkStamp written 0) True);
          Offset seconds ↦ Some Dated (OnCalendar (MkStamp written (sub_int 0 seconds)) True)
        }
  }

-- What a date ends in: nothing, `Z` or `UTC`, an offset in seconds, or anything else.
data Zone = NoZone | ZoneWord | Offset Int | WrongZone

fn read_zone (text : List UInt8) : Zone =
  match list_to_bytes (without_last_blanks text) {
    b"" ↦ NoZone;
    b"Z" ↦ ZoneWord;
    b"UTC" ↦ ZoneWord;
    _ ↦
      match text {
        Nil ↦ NoZone;
        Cons sign rest ↦
          match sign {
            43 ↦ read_offset 1 rest;
            45 ↦ read_offset (sub_int 0 1) rest;
            _ ↦ WrongZone
          }
      }
  }

fn read_offset (sign : Int) (text : List UInt8) : Zone =
  match digits_first text {
    MkDigits value how_many rest ↦
      match how_many {
        4 ↦ offset_of sign (div_int value 100) (mod_int value 100) rest;
        2 ↦
          match rest {
            Nil ↦ offset_of sign value 0 rest;
            Cons mark after ↦
              match mark {
                58 ↦
                  match digits_first after {
                    MkDigits minutes how_many_minutes last ↦
                      match how_many_minutes {
                        2 ↦ offset_of sign value minutes last;
                        _ ↦ WrongZone
                      }
                  };
                _ ↦ offset_of sign value 0 rest
              }
          };
        _ ↦ WrongZone
      }
  }

fn offset_of (sign : Int) (hours : Int) (minutes : Int) (rest : List UInt8) : Zone =
  let all_minutes : Int =
    add_int (mul_int hours 60) minutes
  in
    match skip_blanks rest {
      Cons _ _ ↦ WrongZone;
      Nil ↦
        match leq_int all_minutes 1440 {
          False ↦ WrongZone;
          True ↦ Offset (mul_int sign (mul_int all_minutes 60))
        }
    }
```

### Digits and blanks

```ken
-- The number that the digits at the start of a text give, how many they are, and what
-- follows them.
data Digits = MkDigits Int Int (List UInt8)

fn digits_first (text : List UInt8) : Digits = more_digits 0 0 text

fn more_digits (value : Int) (how_many : Int) (text : List UInt8) : Digits =
  match text {
    Nil ↦ MkDigits value how_many text;
    Cons first rest ↦
      match digit first {
        None ↦ MkDigits value how_many text;
        Some figure ↦ more_digits (add_int (mul_int value 10) figure) (add_int how_many 1) rest
      }
  }

fn digit (octet : UInt8) : Option Int =
  match bool_and (leq_int 48 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 57) {
    False ↦ None Int;
    True ↦ Some Int (sub_int (uint8_to_int octet) 48)
  }

data Number = MkNumber Int (List UInt8)

-- A number of one digit or two.
fn short_number (text : List UInt8) : Option Number =
  match digits_first text {
    MkDigits value how_many rest ↦
      match bool_and (leq_int 1 how_many) (leq_int how_many 2) {
        True ↦ Some Number (MkNumber value rest);
        False ↦ None Number
      }
  }

fn number_after (mark : Int) (text : List UInt8) : Option Number =
  match text {
    Nil ↦ None Number;
    Cons first rest ↦
      match eq_int (uint8_to_int first) mark {
        True ↦ short_number rest;
        False ↦ None Number
      }
  }

-- The nanoseconds of a fraction, whether a digit other than 0 was cut, and what follows.
data Fraction = MkFraction Int Bool (List UInt8)

fn read_fraction (text : List UInt8) : Option Fraction =
  match text {
    Nil ↦ Some Fraction (MkFraction 0 False text);
    Cons mark rest ↦
      match bool_or (eq_int (uint8_to_int mark) 46) (eq_int (uint8_to_int mark) 44) {
        False ↦ Some Fraction (MkFraction 0 False text);
        True ↦
          match rest {
            Nil ↦ None Fraction;
            Cons first _ ↦
              match digit first {
                None ↦ None Fraction;
                Some _ ↦ Some Fraction (fraction_digits 100000000 0 False rest)
              }
          }
      }
  }

-- `place` is what a 1 in the next digit counts, in nanoseconds: 0 after the ninth.
fn fraction_digits (place : Int) (nanos : Int) (dropped : Bool) (text : List UInt8) : Fraction =
  match text {
    Nil ↦ MkFraction nanos dropped text;
    Cons first rest ↦
      match digit first {
        None ↦ MkFraction nanos dropped text;
        Some figure ↦
          fraction_digits
            (div_int place 10)
            (add_int nanos (mul_int figure place))
            (bool_or dropped (bool_and (eq_int place 0) (leq_int 1 figure)))
            rest
      }
  }

fn skip_blanks (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match is_blank first {
        True ↦ skip_blanks rest;
        False ↦ text
      }
  }

fn without_last_blanks (text : List UInt8) : List UInt8 =
  reverse UInt8 (skip_blanks (reverse UInt8 text))

-- A space, a tab, a line feed, or one of the three controls after it.
fn is_blank (octet : UInt8) : Bool =
  bool_or
    (eq_int (uint8_to_int octet) 32)
    (bool_and (leq_int 9 (uint8_to_int octet)) (leq_int (uint8_to_int octet) 13))
```

## From a date to a time

A date becomes a number of days by arithmetic. Nothing before that has asked whether
there is such a date. The tool then **reads the result back**: it asks the calendar
of `Data.Time.CivilDate` which date and time the result has, and goes on only if
that is what was written.

This is also how it finds a date that does not exist. For February 30 the arithmetic
gives a day in March, for the hour 24 the next day, and neither reads as it was
written. The calendar holds the years 0000 to 9999.

The calendar goes through the months of its 400 years to find a day, and this takes
nearly all of the time that a run with a date needs. So the tool asks it only once,
and the way there does not use the calendar.

```ken
fn instant_of (stamp : Stamp) : Option Instant =
  match stamp {
    MkStamp written later ↦ confirmed written later (instant_by_count written later)
  }

fn instant_by_count (written : CivilTime) (later : Int) : Instant =
  match written {
    MkCivilTime year month day hour minute second nanos ↦
      let
        minutes : Int =
          add_int
            (mul_int (add_int (mul_int (days_by_count year month day) 24) hour) 60)
            minute;
        seconds : Int = add_int (add_int (mul_int minutes 60) second) later
      in
        Instant.MkInstant (add_int (mul_int seconds billion) nanos)
  }

-- Days since 1970-01-01. Years and months count from March here, so that a leap day is
-- the last day of its year. 400 more years, which are 146,097 days, keep the numbers
-- positive. From March on the months have 31, 30, 31, 30 and 31 days, 153 in five
-- months, and then the same again.
fn days_by_count (year : Int) (month : Int) (day : Int) : Int =
  let
    since_march : Int = mod_int (add_int month 9) 12;
    years : Int = sub_int (add_int year 400) (div_int since_march 10);
    leap_days : Int =
      add_int (sub_int (div_int years 4) (div_int years 100)) (div_int years 400);
    earlier_months : Int = div_int (add_int (mul_int 153 since_march) 2) 5
  in
    sub_int
      (add_int (add_int (mul_int 365 years) leap_days) (add_int earlier_months day))
      865566

fn confirmed (written : CivilTime) (later : Int) (instant : Instant) : Option Instant =
  if_so (reads_as written (civil_time later instant)) instant

fn if_so (agrees : Bool) (instant : Instant) : Option Instant =
  match agrees {
    True ↦ Some Instant instant;
    False ↦ None Instant
  }

-- The figures that the calendar gives for a time, `later` seconds before it.
fn civil_time (later : Int) (instant : Instant) : Option CivilTime =
  match instant {
    Instant.MkInstant nanos ↦
      let seconds : Int =
        whole_seconds nanos
      in
        match utc_from_unix (sub_int seconds later) {
          Err _ ↦ None CivilTime;
          Ok utc ↦ Some CivilTime (figures utc (sub_int nanos (mul_int seconds billion)))
        }
  }

fn figures (utc : UtcDateTime) (nanos : Int) : CivilTime =
  MkCivilTime
    (civil_year (utc_date utc))
    (nat_to_int (civil_month (utc_date utc)))
    (nat_to_int (civil_month_day (utc_date utc)))
    (bin_to_int (civil_hour (utc_clock utc)))
    (bin_to_int (civil_minute (utc_clock utc)))
    (bin_to_int (civil_second (utc_clock utc)))
    nanos

fn reads_as (written : CivilTime) (found : Option CivilTime) : Bool =
  match found {
    None ↦ False;
    Some read ↦ same_figures read written
  }

fn same_figures (one : CivilTime) (other : CivilTime) : Bool =
  match one {
    MkCivilTime year month day hour minute second nanos ↦
      match other {
        MkCivilTime year2 month2 day2 hour2 minute2 second2 nanos2 ↦
          bool_and
            (eq_int year year2)
            (bool_and
              (eq_int month month2)
              (bool_and
                (eq_int day day2)
                (bool_and
                  (eq_int hour hour2)
                  (bool_and
                    (eq_int minute minute2)
                    (bool_and (eq_int second second2) (eq_int nanos nanos2))))))
      }
  }

-- The second in which a time lies. `div_int` rounds toward zero.
fn whole_seconds (nanos : Int) : Int =
  let rounded : Int =
    div_int nanos billion
  in
    match leq_int (mul_int rounded billion) nanos {
      True ↦ rounded;
      False ↦ sub_int rounded 1
    }

const billion : Int = 1000000000

fn year_of (now : Instant) : Option Int =
  match civil_time 0 now {
    None ↦ None Int;
    Some read ↦
      match read {
        MkCivilTime year _ _ _ _ _ _ ↦ Some Int year
      }
  }
```

### The law

`the_date_is_the_written_one` says: **whenever a stamp gives an instant, the
calendar gives for that instant exactly the seven figures that were written**, from
the year to the nanosecond. For a stamp with a zone, the figures are those of a
clock in that zone.

So a fault in the arithmetic cannot set a wrong time. The tool would refuse the date.
Two things are left to the tests:

- **That every date gives an instant.** They set times on ordinary dates and at the
  ends of months, centuries and the range.
- **That figures and zone are read as they were meant.** The law starts from the
  stamp. It does not know that `+02:00` stands for -7200 seconds, nor which digits
  are the month.

```ken
theorem the_date_is_the_written_one
      (stamp : Stamp) (instant : Instant)
    : Equal (Option Instant) (instant_of stamp) (Some Instant instant)
      → Equal
        (Option CivilTime)
        (civil_time (later_of stamp) instant)
        (Some CivilTime (written_of stamp)) =
  match stamp {
    MkStamp written later ↦
      confirmed_is_written
        written
        later
        (instant_by_count written later)
        instant
        (reads_as written (civil_time later (instant_by_count written later)))
        Refl
  }

fn written_of (stamp : Stamp) : CivilTime =
  match stamp {
    MkStamp written _ ↦ written
  }

fn later_of (stamp : Stamp) : Int =
  match stamp {
    MkStamp _ later ↦ later
  }
```

An instant comes from `confirmed`, which compares the two dates. The next two
theorems follow a true answer of that comparison back to the equality.

```ken
theorem confirmed_is_written
      (written : CivilTime)
      (later : Int)
      (confirmed_instant : Instant)
      (instant : Instant)
      (agrees : Bool)
    : Equal Bool agrees (reads_as written (civil_time later confirmed_instant))
      → Equal (Option Instant) (if_so agrees confirmed_instant) (Some Instant instant)
      → Equal (Option CivilTime) (civil_time later instant) (Some CivilTime written) =
  match agrees {
    False ↦ λ_. λnothing. absurd nothing;
    True ↦
      λagreed.
        λsame.
          J
            (λother _.
              Equal (Option CivilTime) (civil_time later other) (Some CivilTime written))
            (read_date_is_written
              written
              (civil_time later confirmed_instant)
              (sym Bool True (reads_as written (civil_time later confirmed_instant)) agreed))
            same
  }

theorem read_date_is_written
      (written : CivilTime) (found : Option CivilTime)
    : Equal Bool (reads_as written found) True
      → Equal (Option CivilTime) found (Some CivilTime written) =
  match found {
    None ↦ λnothing. absurd nothing;
    Some read ↦ same_figures_are_equal read written
  }

theorem same_figures_are_equal
      (one : CivilTime) (other : CivilTime)
    : Equal Bool (same_figures one other) True → Equal CivilTime one other =
  match one {
    MkCivilTime year month day hour minute second nanos ↦
      match other {
        MkCivilTime year2 month2 day2 hour2 minute2 second2 nanos2 ↦
          match eq_int year year2 eqn : years {
            False ↦ λno. absurd no;
            True ↦
              match eq_int month month2 eqn : months {
                False ↦ λno. absurd no;
                True ↦
                  match eq_int day day2 eqn : days {
                    False ↦ λno. absurd no;
                    True ↦
                      match eq_int hour hour2 eqn : hours {
                        False ↦ λno. absurd no;
                        True ↦
                          match eq_int minute minute2 eqn : minutes {
                            False ↦ λno. absurd no;
                            True ↦
                              match eq_int second second2 eqn : seconds {
                                False ↦ λno. absurd no;
                                True ↦
                                  λlast.
                                    (int_eq_sound year year2 years,
                                      (int_eq_sound month month2 months,
                                        (int_eq_sound day day2 days,
                                          (int_eq_sound hour hour2 hours,
                                            (int_eq_sound minute minute2 minutes,
                                              (int_eq_sound second second2 seconds,
                                                int_eq_sound nanos nanos2 last))))))
                              }
                          }
                      }
                  }
              }
          }
      }
  }
```

## Touching a file

Without `-c` and `-h` the tool first makes the file, if the name is missing, and
then sets the times. **An existing file is never emptied**, also not if another
process makes it at the same moment: with `CreateOrKeep` the host makes the file
only if nothing is there, in one step, and otherwise leaves what is there
unopened. That call follows a link, so `touch` on a link to a missing name makes
that name.

A new file has the mode 0666 less the bits of the umask. If only one time was
asked for, the other is the moment at which the file was made.

With `-h` the times of a link itself are set. After a `/` or `/.` at the end of
the path the kernel looks through the link all the same, and so does the tool.

```ken
-- What went wrong, or `None`.
proc touch
      (cap : Cap AFull) (switches : Switches) (times : Times) (path : Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match path {
    b"-" ↦
      host_pure AFull (Option Bytes) (Some Bytes b"cannot set the times of standard output");
    b"" ↦ host_pure AFull (Option Bytes) (no_name switches);
    _ ↦
      match switches {
        MkSwitches no_create entry _ _ ↦
          match bool_or no_create entry {
            True ↦
              host_bind
                AFull
                (Result FileError Unit)
                (Option Bytes)
                (host_fs
                  AFull
                  (Result FileError Unit)
                  (set_both cap (bool_and entry (bool_not (names_directory path))) times path))
                (λchanged.
                  host_pure AFull (Option Bytes) (after_change no_create path changed));
            False ↦ make_and_set cap times path
          }
      }
  }

-- The host takes an empty path for the working directory. The kernel, and so GNU, finds
-- nothing there.
fn no_name (switches : Switches) : Option Bytes =
  match switches {
    MkSwitches no_create entry _ _ ↦
      match no_create {
        True ↦ None Bytes;
        False ↦
          match entry {
            True ↦ Some Bytes (not_set b"" IOError.NotFound);
            False ↦ Some Bytes (not_opened b"" IOError.NotFound)
          }
      }
  }

proc set_both
      (cap : Cap AFull) (entry : Bool) (times : Times) (path : Bytes)
    : FS AFull (Result FileError Unit)
    visits [FS] =
  match times {
    MkTimes accessed modified ↦
      match entry {
        True ↦ set_entry_times AFull cap path accessed modified;
        False ↦ set_times AFull cap path accessed modified
      }
  }

-- With `-c` a missing file is no error.
fn after_change
      (no_create : Bool) (path : Bytes) (changed : Result FileError Unit)
    : Option Bytes =
  match changed {
    Ok _ ↦ None Bytes;
    Err problem ↦
      match bool_and no_create (is_errno 2 (cause_of problem)) {
        True ↦ None Bytes;
        False ↦ Some Bytes (not_set path (cause_of problem))
      }
  }

proc make_and_set
      (cap : Cap AFull) (times : Times) (path : Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  host_bind
    AFull
    (Result FileError Unit)
    (Option Bytes)
    (host_fs AFull (Result FileError Unit) (writeFile cap path CreatePolicy.CreateOrKeep b""))
    (λmade.
      host_bind
        AFull
        (Result FileError Unit)
        (Option Bytes)
        (host_fs AFull (Result FileError Unit) (set_both cap False times path))
        (λchanged.
          match changed {
            Ok _ ↦ host_pure AFull (Option Bytes) (None Bytes);
            Err problem ↦ explain cap path made (cause_of problem)
          }))
```

### Which error to report

It does not matter that the file could not be made, or not be opened, as long as
its times could be set. A directory is an example, and a file that its owner may
not write.

If the times could not be set either, GNU blames the opening if that failed, with
`cannot touch`, and otherwise the setting. A directory does not count as a failed
opening. The tool has not opened an existing file, so it tries that now. This
changes nothing in the file, and the error decides which message is right.

The kernel opens no path that ends in a slash for writing. If the directory before
the last name can be reached, it says `Is a directory`, whatever has the name. The
host has another reason there, so the tool looks at that directory itself.

```ken
proc explain
      (cap : Cap AFull) (path : Bytes) (made : Result FileError Unit) (unset : IOError)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match made {
    Err problem ↦
      match ends_in_slash path {
        True ↦
          host_bind
            AFull
            (Result FileError FileMetadata)
            (Option Bytes)
            (host_fs
              AFull
              (Result FileError FileMetadata)
              (file_metadata AFull cap (bytes_concat (dir_name path) b"/.")))
            (λfound.
              host_pure
                AFull
                (Option Bytes)
                (match found {
                  Err unreachable ↦ Some Bytes (not_opened path (cause_of unreachable));
                  Ok _ ↦ Some Bytes (not_set path unset)
                }));
        False ↦
          host_pure
            AFull
            (Option Bytes)
            (match is_directory_answer (cause_of problem) {
              True ↦ Some Bytes (not_set path unset);
              False ↦ Some Bytes (not_opened path (cause_of problem))
            })
      };
    Ok _ ↦
      with_file
        (Option Bytes)
        cap
        path
        ResourceOpenMode.ResourceWriteExisting
        (λcause. Some Bytes (not_opened path cause))
        (λ_. host_pure AFull (Option Bytes) (Some Bytes (not_set path unset)))
  }

-- EISDIR, and EINVAL, which is the host's answer for the working directory itself.
fn is_directory_answer (cause : IOError) : Bool =
  bool_or (is_errno 21 cause) (is_errno 22 cause)

fn is_errno (number : Int) (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

fn not_opened (path : Bytes) (cause : IOError) : Bytes =
  file_problem b"cannot touch " path cause

fn not_set (path : Bytes) (cause : IOError) : Bytes =
  file_problem b"setting times of " path cause

fn ends_in_slash (path : Bytes) : Bool =
  match reverse UInt8 (bytes_to_list path) {
    Nil ↦ False;
    Cons last _ ↦
      match last {
        47 ↦ True;
        _ ↦ False
      }
  }

-- The path ends in `/` or `/.`.
fn names_directory (path : Bytes) : Bool =
  match reverse UInt8 (bytes_to_list path) {
    Nil ↦ False;
    Cons last before ↦
      match last {
        47 ↦ True;
        46 ↦ ends_in_slash (list_to_bytes (reverse UInt8 before));
        _ ↦ False
      }
  }
```

## Messages and exit codes

- **0:** Every FILE was done, or left out because of `-c`. Or `--help` or
  `--version` was printed.
- **1:** An argument was refused, and then no FILE was touched. Or a FILE could not
  be made or its times not be set.

These are GNU's codes. A message quotes the name of a file as a shell word, and a
date or a WORD as GNU quotes an operand.

```ken
proc finish_early (ending : Ending) : HostIO AFull ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain_and_fail problem;
    OwnText text ↦
      host_bind
        AFull
        (Result IOError Unit)
        ExitCode
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λwritten.
          match written {
            Ok _ ↦ host_pure AFull ExitCode ExitCode.Success;
            Err cause ↦ complain_and_fail (bytes_concat b"write error: " (io_error_text cause))
          })
  }

proc complain_and_fail (message : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    Unit
    ExitCode
    (complain message)
    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1))

-- The exit code does not depend on whether the message could be written.
proc complain (message : Bytes) : HostIO AFull Unit visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Unit
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"touch: " message b"\n")))
    (λ_. host_pure AFull Unit MkUnit)

fn file_problem (what : Bytes) (path : Bytes) (cause : IOError) : Bytes =
  bytes_concat what (around (shell_escape_always_bytes path) b": " (io_error_text cause))
```

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`touch -`** sets the times of the file that is standard output. No host
  operation does that, so the tool refuses `-`. It does not make a file of that
  name, and `./-` does.
- **Other spellings of a date.** GNU reads `now`, `yesterday`, `2 Jan 2020`, an
  empty DATE, `20200102` and many more. The tool says `invalid date format` for
  every DATE that is not in one of the forms under [Dates](#dates).
- **`-d` with `-r`.** GNU counts a relative DATE from the times of FILE. The tool
  refuses every DATE there, also one that is not relative, and does not look at FILE.
- **Zones.** For a date without a zone, a `TZ` other than `UTC`, `UTC0` or an empty
  one is an error. An unset `TZ` counts as UTC, whatever the system's own zone is.
  With `-r`, for `@N`, for a date with a zone and for "now", `TZ` does not matter.
- **The old form `touch MMDDhhmm[YY] FILE`.** GNU reads the first word as a date if
  `_POSIX2_VERSION` names an old standard, such as `199209`. The tool does not look
  at that variable, and the word is always the name of a file.
- **Only paths under the working directory.** An absolute path and a path through
  `..` fail with `Capability denied`, also if they lead back inside, and so does a
  path that a link leads outside. With `-c` this holds for a missing file too, where
  GNU is silent.
- **A link to a file whose text ends in a slash,** such as `s -> f/`. The message is
  `cannot touch 's': Not a directory`, and GNU's begins with `setting times of`. Both
  exit with 1 and change nothing.
- **A pipe whose reader has gone,** for `--help` and `--version`. GNU is ended by
  SIGPIPE without a word. `ken` ignores that signal, so the tool reports `write
  error: Broken pipe` and exits 1, as GNU does where SIGPIPE is ignored.
- **A closed standard output** takes the text of `--help` and `--version`, with exit
  0. GNU prints `write error: Bad file descriptor` and exits 1.
- **`--help` and `--version`** print this tool's own text.

## Authoring findings

- **The law needs no law about division.** The kernel computes with numbers that it
  knows, and has no equation such as `(a + b) - b = a` for others. A direct proof that
  the arithmetic is the calendar's way backwards would need several. Reading the result
  back and comparing gives the guarantee without them, and the proof is only about the
  comparison.
- **The calendar walks.** `utc_from_unix` takes time in proportion to the place of the
  year in its 400: about a second for 1999 on the machine where this was measured, and
  next to nothing for 2026. `utc_from_fields` and `utc_to_unix` walk too. With them a
  run took four such walks for one date.
- **`CreateOrKeep` and not `CreateNew`.** `CreateNew` stops at a link to a missing name
  and says that something is there.
- **No native build.** `ken native-build` refuses this page after about 20 seconds. The
  first refusal is in `Data.Time.CivilDate`, where a constructor stands as a function:
  `constructor_arity_mismatch` for `After`. The tool runs under `ken run` and makes no
  native claim.
- **Copied code.** The option loop follows `examples/ln`, and `with_file` follows
  `examples/cp`. No catalog package holds them.
