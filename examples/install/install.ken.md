# `install`: copy files into place

`install` copies files to where they are to be used and gives each the mode that
was asked for, or makes directories, as GNU `install` 9.7 does with `LC_ALL=C`.
Run it from the directory that holds the files:

```sh
ken run examples/install/install.ken.md -- [OPTION]... SOURCE DEST
ken run examples/install/install.ken.md -- [OPTION]... SOURCE... DIRECTORY
ken run examples/install/install.ken.md -- [OPTION]... -t DIRECTORY SOURCE...
ken run examples/install/install.ken.md -- [OPTION]... -d DIRECTORY...
```

| Option | Effect |
|---|---|
| `-m`, `--mode=MODE` | give this mode, such as `644` or `u=rw,go=r`, and not 755 |
| `-d`, `--directory` | make directories, with all that are missing on the way |
| `-D` | make the directories on the way to DEST, or all of the one after `-t` |
| `-t`, `--target-directory=DIRECTORY` | copy every SOURCE into DIRECTORY |
| `-T`, `--no-target-directory` | take DEST as a name even if it is a directory |
| `-o`, `--owner=OWNER` | give the file to this user, a name or a number |
| `-g`, `--group=GROUP` | the same for the group |
| `-C`, `--compare` | leave a file alone that has the text, the mode and the owner already |
| `-p`, `--preserve-timestamps` | give the copy the times of its SOURCE |
| `-b`, `--backup[=HOW]` | rename the file that is there, so that its text stays |
| `-S`, `--suffix=SUFFIX` | the same, with this suffix in the place of `~` |
| `-v`, `--verbose` | print a line for each file and directory |
| `--debug` | the same, and how the contents were copied |
| `-c` | nothing |
| `-s`, `--strip` | [refused](#divergences-from-gnu) |
| `-Z`, `--context[=CTX]`, `--preserve-context`, `--strip-program=X` | nothing, some with a warning |
| `--help`, `--version` | print a text about the tool |

HOW is `none`, `simple`, `numbered`, or `existing` for a number if the file has
a backup with a number already. `VERSION_CONTROL` and `SIMPLE_BACKUP_SUFFIX` can
hold HOW and SUFFIX.

**The mode is that of MODE, or 755.** That of the source and the umask do not
count. A MODE of clauses starts from nothing, so `a+x` is 111.

Three things set `install` apart from `cp`. It never writes into a file that is
there: a program that is running keeps its text, and a link is replaced, not
followed. Until the new file [is whole](#the-new-file), nobody but its owner can
open it. And two sources with the same name do not overwrite each other's copy.

## Contents

1. [The data](#the-data)
2. [The program](#the-program)
3. [Options](#options)
4. [What was asked for](#what-was-asked-for)
5. [Where the files go](#where-the-files-go)
6. [One file](#one-file)
7. [What stands in the way](#what-stands-in-the-way)
8. [Two names of one file](#two-names-of-one-file)
9. [A file that is right already](#a-file-that-is-right-already)
10. [The old file goes](#the-old-file-goes)
11. [The new file](#the-new-file)
12. [The octets](#the-octets)
13. [Directories](#directories)
14. [What a path names](#what-a-path-names)
15. [Names and messages](#names-and-messages)
16. [Exit codes](#exit-codes)
17. [What another process can change](#what-another-process-can-change)
18. [Divergences from GNU](#divergences-from-gnu)
19. [Speed](#speed)
20. [Authoring findings](#authoring-findings)

## The data

These records go through the whole program. They stand first because in Ken
nothing above a `record` can use what comes below it.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (FS,
    change_entry_mode,
    change_entry_owner,
    change_mode,
    change_owner,
    create_private_directory,
    file_metadata,
    remove_file,
    rename_file,
    set_entry_times)

import Capability.Filesystem.Backup
  (Backup,
    MakeBackup,
    MkOldName,
    NoBackup,
    Numbering,
    OldName,
    backup_choice,
    backup_name,
    is_numbered,
    name_is_taken)

import Capability.Filesystem.Path.Name (base_name, dir_name)

import Capability.Filesystem.Path.Resolve (path_without_links)

import Capability.Filesystem.TreeWalk (name_below)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Ending,
    Given,
    GivenLetter,
    GivenLong,
    GivenOperand,
    LongText,
    Letters,
    MayTake,
    MkValuedName,
    MustTake,
    NoValue,
    OwnText,
    Plain,
    Refusal,
    Shape,
    Takes,
    TwoDashes,
    ValuedName,
    first_operand_ends,
    invalid_letter,
    misuse,
    read_valued_arguments,
    shape_of)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, put_text, stop, warn)

import Capability.System.Accounts (this_process)

import Capability.System.Buffer (BufferHandle)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.Host (identity_effective_group, identity_effective_user)

import Capability.System.IO
  (Again,
    CopiedToEnd,
    CopyEnd,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    ReadRangeComplete,
    ReadRangeEnd,
    ReadRangeEof,
    ReadRangeError,
    ReadRangeFailed,
    ReadRangeShort,
    ReadRangeStepFailed,
    SourceUnreadable,
    TargetUnwritable,
    Turn,
    copyToEnd,
    loop_doublings,
    readFileChunk,
    readRange,
    repeat_turns,
    writeAll)

import Capability.System.OwnerWords
  (BothShown,
    GroupShown,
    MkNewOwner,
    MkOwnerWords,
    NewOwner,
    NoneShown,
    OwnerWords,
    UserShown,
    find_owner,
    nobody_new)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resourceMetadata,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses
  (Ord_instance_Int, bool_and, bool_not, bool_or, bytes_deceq_eq, ord_leq_at)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (map, reverse)

import Data.Collections.OrderedTable (OrderedTable, empty, insert, lookup)

import Data.Filesystem.Metadata
  (metadata_accessed,
    metadata_device_major,
    metadata_device_minor,
    metadata_group,
    metadata_inode,
    metadata_kind,
    metadata_links,
    metadata_mode,
    metadata_modified,
    metadata_owner,
    metadata_size)

import Data.Filesystem.ModeChange
  (Action,
    Assign,
    Fixed,
    MkAction,
    ModeActions,
    NoMode,
    all_bits,
    given_mode,
    mode_number,
    no_bits,
    read_mode,
    replacing,
    settled_mode)

import Data.Filesystem.ModeText (MkModeBits, MkModeTriple, ModeBits, mode_bits_from_int)

import Data.Sums.Combinators (is_some)

import Data.Text.Lines (is_ascii_space)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)
```

What the arguments hold, and what follows from them:

```ken
-- Which lines are printed: -v and --debug.
data Says = Silent | EachCopy | EachStep

-- -b and --backup, HOW and SUFFIX.
record Saving {
  wanted : Bool, how : Option Bytes, suffix : Option Bytes
}

-- -d, -D, -T, -C, -p and --strip-program.
record Switches {
  directories :
    Bool, leading : Bool, exact : Bool, compared : Bool, timed : Bool, stripper : Bool
}

-- The operands and the warnings are held newest first.
record Settings {
  switches :
    Switches, says : Says, mode : Option
    Bytes, user : Option
    Bytes, group : Option
    Bytes, saving : Saving, into : Option
    Bytes, operands : List
    Bytes, warnings : List
    Bytes
}

-- How each file is made. `owner` has the numbers of -o and -g, and `compared` is False if -C
-- does not count.
record Manner {
  actions :
    List Action, owner : NewOwner, compared : Bool, timed : Bool, says : Says, backup : Backup
}
```

What the copies need, and what they leave:

```ken
data Kind = Regular | Directory | Link | Special

data Identity = MkIdentity Int Int (Option Int)

record Entry {
  kind : Kind, identity : Identity, metadata : FileMetadata
}

record Tools {
  cap : Cap FullAccess, manner : Manner, chunk : BufferHandle
}

-- What is to be copied, the name of the copy, and the path where it is made. `into` is the
-- directory if one was named, and not DEST itself.
record Task {
  source : Bytes, entry : Entry, name : Bytes, at : Bytes, into : Option Bytes
}

-- What is done to a file when its text is there.
record Touches {
  times : Option (Prod FileTime FileTime), owner : NewOwner, mode : Int
}

-- A file that this run has made.
data Made = MkMade Bytes Identity

-- The files that this run has made, by their inode numbers.
const MadeFiles : Type = OrderedTable Int Made (ord_leq_at Int Ord_instance_Int)

record Progress {
  report : Report, made : MadeFiles
}
```

## The program

The options are read first, then the tool looks at DEST, and then it says what
is wrong with MODE, OWNER or GROUP. That is GNU's order, and nothing has changed
yet when one of these ends the run.

```ken
proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console, System] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv environment working ↦
          match read_settings (first_operand_ends environment) argv {
            MkReading settings ending ↦
              host_bind
                FullAccess
                Report
                ExitCode
                (say_warnings (reverse Bytes settings.warnings) no_report)
                (λreport.
                  match ending {
                    Some reason ↦ finish_early FullAccess tool_name reason;
                    None ↦
                      match work_asked settings (backup_asked environment settings) {
                        Err reason ↦ finish_early FullAccess tool_name reason;
                        Ok asked ↦ placed cap working settings asked report
                      }
                  })
          }
      }
  }

const tool_name : Bytes = b"install"

proc say_warnings
      (warnings : List Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match warnings {
    Nil ↦ host_pure FullAccess Report report;
    Cons first rest ↦
      host_bind
        FullAccess
        Report
        Report
        (warn FullAccess tool_name first report)
        (say_warnings rest)
  }
```

## Options

`Capability.Process.Options` goes through the arguments. The table says what
each option changes, and the later one of two counts.

A long name may be shortened to any beginning that fits one name only. The table
has every name that GNU knows, so a beginning never means something here that it
does not mean to GNU.

**`-s` is refused** as soon as it is read. A file with symbols that should not be
there is worse than none.

```ken
-- What an option does to the settings, given its value if it has one.
const Setting : Type = Settings → Option Bytes → Result Ending Settings

const no_switches : Switches =
  {directories = False, leading = False, exact = False, compared = False, timed = False, stripper = False}

const no_settings : Settings =
  {switches = no_switches, says = Silent, mode = not_given, user = not_given, group = not_given, saving = no_saving, into = not_given, operands = no_text, warnings = no_text}

const no_saving : Saving = {wanted = False, how = not_given, suffix = not_given}

const not_given : Option Bytes = None Bytes

const no_text : List Bytes = Nil Bytes

fn switched
      (change : Switches → Switches) (seen : Settings) (_value : Option Bytes)
    : Result Ending Settings =
  Ok Ending Settings {seen | switches = change seen.switches}

const makes_directories : Setting = switched (λset. {set | directories = True})

const makes_leading : Setting = switched (λset. {set | leading = True})

const takes_name_exactly : Setting = switched (λset. {set | exact = True})

const compares : Setting = switched (λset. {set | compared = True})

const keeps_times : Setting = switched (λset. {set | timed = True})

const names_stripper : Setting = switched (λset. {set | stripper = True})

fn unchanged (seen : Settings) (_value : Option Bytes) : Result Ending Settings =
  Ok Ending Settings seen

-- `--debug` says all that `-v` does.
fn verbosely (seen : Settings) (_value : Option Bytes) : Result Ending Settings =
  Ok
    Ending
    Settings
    (match seen.says {
      Silent ↦ ({seen | says = EachCopy} : Settings);
      EachCopy ↦ seen;
      EachStep ↦ seen
    })

fn explaining (seen : Settings) (_value : Option Bytes) : Result Ending Settings =
  Ok Ending Settings {seen | says = EachStep}

fn with_mode (seen : Settings) (value : Option Bytes) : Result Ending Settings =
  Ok Ending Settings {seen | mode = value}

fn with_user (seen : Settings) (value : Option Bytes) : Result Ending Settings =
  Ok Ending Settings {seen | user = value}

fn with_group (seen : Settings) (value : Option Bytes) : Result Ending Settings =
  Ok Ending Settings {seen | group = value}

fn with_directory (seen : Settings) (value : Option Bytes) : Result Ending Settings =
  match seen.into {
    Some _ ↦ Err Ending Settings (Refusal b"multiple target directories specified");
    None ↦ Ok Ending Settings {seen | into = value}
  }

fn saved (change : Saving → Saving) (seen : Settings) : Result Ending Settings =
  Ok Ending Settings {seen | saving = change (wanting seen.saving)}

fn wanting (saving : Saving) : Saving = {saving | wanted = True}

fn with_backup (seen : Settings) (value : Option Bytes) : Result Ending Settings =
  saved
    (λsaving.
      match value {
        None ↦ saving;
        Some _ ↦ ({saving | how = value} : Saving)
      })
    seen

-- `-S` alone asks for backups too.
fn with_suffix (seen : Settings) (value : Option Bytes) : Result Ending Settings =
  saved (λsaving. {saving | suffix = value}) seen

fn warned (warning : Bytes) (seen : Settings) : Result Ending Settings =
  Ok Ending Settings {seen | warnings = Cons Bytes warning seen.warnings}

fn with_context (seen : Settings) (value : Option Bytes) : Result Ending Settings =
  match value {
    None ↦ Ok Ending Settings seen;
    Some _ ↦ warned b"warning: ignoring --context; it requires an SELinux-enabled kernel" seen
  }

fn keeping_context (seen : Settings) (_value : Option Bytes) : Result Ending Settings =
  warned b"WARNING: ignoring --preserve-context; this kernel is not SELinux-enabled" seen

fn unsupported
      (option : Bytes) (_seen : Settings) (_value : Option Bytes)
    : Result Ending Settings =
  Err Ending Settings (Refusal (around b"unsupported option '" option b"'"))

fn own_text (text : Bytes) (_seen : Settings) (_value : Option Bytes) : Result Ending Settings =
  Err Ending Settings (OwnText text)
```

The letters and the names:

```ken
-- A letter, whether it takes a value, and what it does.
data LetterMeaning = Known Takes Setting | Unknown

fn letter_meaning (letter : UInt8) : LetterMeaning =
  match letter {
    67 ↦ Known NoValue compares;
    68 ↦ Known NoValue makes_leading;
    83 ↦ Known MustTake with_suffix;
    84 ↦ Known NoValue takes_name_exactly;
    90 ↦ Known NoValue unchanged;
    98 ↦ Known NoValue with_backup;
    99 ↦ Known NoValue unchanged;
    100 ↦ Known NoValue makes_directories;
    103 ↦ Known MustTake with_group;
    109 ↦ Known MustTake with_mode;
    111 ↦ Known MustTake with_user;
    112 ↦ Known NoValue keeps_times;
    115 ↦ Known NoValue (unsupported b"-s");
    116 ↦ Known MustTake with_directory;
    118 ↦ Known NoValue verbosely;
    _ ↦ Unknown
  }

fn letter_takes (letter : UInt8) : Takes =
  match letter_meaning letter {
    Known takes _ ↦ takes;
    Unknown ↦ NoValue
  }

const long_names : List (ValuedName Setting) =
  Cons (ValuedName Setting) (MkValuedName Setting b"--backup" MayTake with_backup)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--compare" NoValue compares)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--context" MayTake with_context)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--debug" NoValue explaining)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--directory" NoValue makes_directories)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--group" MustTake with_group)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--mode" MustTake with_mode)
  (Cons
    (ValuedName Setting)
    (MkValuedName Setting b"--no-target-directory" NoValue takes_name_exactly)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--owner" MustTake with_user)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--preserve-timestamps" NoValue keeps_times)
  (Cons
    (ValuedName Setting)
    (MkValuedName Setting b"--preserve-context" NoValue keeping_context)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--strip" NoValue (unsupported b"--strip"))
  (Cons (ValuedName Setting) (MkValuedName Setting b"--strip-program" MustTake names_stripper)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--suffix" MustTake with_suffix)
  (Cons
    (ValuedName Setting)
    (MkValuedName Setting b"--target-directory" MustTake with_directory)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--verbose" NoValue verbosely)
  (Cons (ValuedName Setting) (MkValuedName Setting b"--help" NoValue (own_text help_text))
  (Cons
    (ValuedName Setting)
    (MkValuedName Setting b"--version" NoValue (own_text b"install (Ken examples)\n"))
  (Nil (ValuedName Setting)))))))))))))))))))

fn after_option (seen : Settings) (given : Given Setting) : Result Ending Settings =
  match given {
    GivenLetter letter value ↦
      match letter_meaning letter {
        Known _ change ↦ change seen value;
        Unknown ↦ Err Ending Settings (misuse tool_name (invalid_letter letter))
      };
    GivenLong change value ↦ change seen value;
    GivenOperand operand ↦
      Ok Ending Settings {seen | operands = Cons Bytes operand seen.operands}
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: install [OPTION]... SOURCE DEST\n"
    (Cons Bytes b"       install [OPTION]... SOURCE... DIRECTORY\n"
    (Cons Bytes b"       install [OPTION]... -t DIRECTORY SOURCE...\n"
    (Cons Bytes b"       install [OPTION]... -d DIRECTORY...\n"
    (Cons Bytes b"Copy SOURCE to DEST, or each SOURCE into DIRECTORY, and give the copies a\n"
    (Cons Bytes b"mode; or make directories.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -m, --mode=MODE             give this mode, as for chmod, and not 755\n"
    (Cons Bytes b"  -d, --directory             make each DIRECTORY and those on the way\n"
    (Cons
      Bytes
      b"  -D                          make the directories on the way to DEST, or all\n"
    (Cons Bytes b"                                of the one after -t\n"
    (Cons Bytes b"  -t, --target-directory=DIR  copy every SOURCE into DIR\n"
    (Cons Bytes b"  -T, --no-target-directory   take DEST as a name, never as a directory\n"
    (Cons
      Bytes
      b"  -o, --owner=OWNER           give the copies, or the directories, to this user\n"
    (Cons Bytes b"  -g, --group=GROUP           give them to this group\n"
    (Cons
      Bytes
      b"  -C, --compare               leave a file alone that has the text, the mode\n"
    (Cons Bytes b"                                and the owner already\n"
    (Cons Bytes b"  -p, --preserve-timestamps   give the copy the times of its SOURCE\n"
    (Cons Bytes b"  -b                          same as --backup\n"
    (Cons
      Bytes
      b"      --backup[=HOW]          rename the file that is there, so that it stays\n"
    (Cons Bytes b"  -S, --suffix=SUFFIX         put SUFFIX after the name of a backup, not ~\n"
    (Cons Bytes b"  -v, --verbose               print each copy and each new directory\n"
    (Cons Bytes b"      --debug                 the same, and how the contents were copied\n"
    (Cons Bytes b"  -c                          accepted, and does nothing\n"
    (Cons Bytes b"  -Z, --context[=CTX]         accepted, and does nothing\n"
    (Cons Bytes b"      --preserve-context      accepted, and does nothing\n"
    (Cons Bytes b"      --strip-program=PROGRAM accepted, and does nothing\n"
    (Cons Bytes b"      --help                  print this text\n"
    (Cons Bytes b"      --version               print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"HOW is none, simple, numbered, or existing for a number if the file has a\n"
    (Cons
      Bytes
      b"numbered backup already. VERSION_CONTROL and SIMPLE_BACKUP_SUFFIX can hold HOW\n"
    (Cons Bytes b"and SUFFIX. -s is not supported.\n"
    (Nil Bytes))))))))))))))))))))))))))))))))))
```

A warning comes even if a later argument ends the run. The reader of the options
gives only the reason then, and no settings. So `warnings_before` reads the
arguments once more, one at a time, up to the one that is wrong.

```ken
-- What was read, also if the arguments ended the run.
data Reading = MkReading Settings (Option Ending)

fn read_settings (first_ends : Bool) (argv : List Bytes) : Reading =
  match read_from first_ends no_settings argv {
    Ok settings ↦ MkReading settings (None Ending);
    Err ending ↦ MkReading (settings_before first_ends no_settings argv) (Some Ending ending)
  }

fn read_from
      (first_ends : Bool) (seen : Settings) (argv : List Bytes)
    : Result Ending Settings =
  read_valued_arguments
    Setting
    Settings
    tool_name
    long_names
    letter_takes
    first_ends
    after_option
    seen
    argv

-- The settings before the argument that ends the run. An option can be an argument alone, or
-- one together with its value. No operand is wrong, so `--` ends the search.
fn settings_before (first_ends : Bool) (seen : Settings) (argv : List Bytes) : Settings =
  match argv {
    Nil ↦ seen;
    Cons first rest ↦
      match is_only_operands first_ends (shape_of first) {
        True ↦ seen;
        False ↦
          match read_from first_ends seen (Cons Bytes first (Nil Bytes)) {
            Ok later ↦ settings_before first_ends later rest;
            Err _ ↦
              match rest {
                Nil ↦ seen;
                Cons value more ↦
                  match read_from first_ends seen
                    (Cons Bytes first (Cons Bytes value (Nil Bytes))) {
                    Ok later ↦ settings_before first_ends later more;
                    Err _ ↦ seen
                  }
              }
          }
      }
  }

fn is_only_operands (first_ends : Bool) (shape : Shape) : Bool =
  match shape {
    TwoDashes ↦ True;
    Plain ↦ first_ends;
    LongText _ ↦ False;
    Letters _ ↦ False
  }
```

## What was asked for

The options and the number of operands say what to do. What the options leave to
say comes in GNU's order.

```ken
-- Directories to make, or something to copy: sources into a directory, a source to a name, or
-- a first source and others to the last operand, which can be either.
data Work =
  MakeDirectories (List Bytes)
  | CopyInto Bytes (List Bytes)
  | CopyOnto Bytes Bytes
  | CopyToLast Bytes (List Bytes) Bytes

data Asked = MkAsked Work Backup

fn backup_asked
      (environment : List (Prod Bytes Bytes)) (settings : Settings)
    : Result Bytes Backup =
  match settings.saving.wanted {
    False ↦ Ok Bytes Backup NoBackup;
    True ↦ backup_choice tool_name environment settings.saving.how settings.saving.suffix
  }

fn work_asked (settings : Settings) (backup : Result Bytes Backup) : Result Ending Asked =
  match bool_and settings.switches.directories (is_some Bytes settings.into) {
    True ↦
      Err Ending Asked (Refusal b"target directory not allowed when installing a directory");
    False ↦
      match backup {
        Err problem ↦ Err Ending Asked (Refusal problem);
        Ok choice ↦
          match work_for settings {
            Err ending ↦ Err Ending Asked ending;
            Ok work ↦ Ok Ending Asked (MkAsked work choice)
          }
      }
  }

fn work_for (settings : Settings) : Result Ending Work =
  match settings.operands {
    Nil ↦ Err Ending Work (misuse tool_name b"missing file operand");
    Cons last earlier ↦
      match settings.switches.directories {
        True ↦ directories_asked settings.switches.exact (reverse Bytes settings.operands);
        False ↦
          match settings.into {
            None ↦ work_for_last settings.switches.exact last (reverse Bytes earlier);
            Some directory ↦
              match settings.switches.exact {
                True ↦
                  Err
                    Ending
                    Work
                    (Refusal
                      b"cannot combine --target-directory (-t) and --no-target-directory (-T)");
                False ↦ Ok Ending Work (CopyInto directory (reverse Bytes settings.operands))
              }
          }
      }
  }

-- With `-T` GNU takes no more than two operands, also for directories.
fn directories_asked (exact : Bool) (names : List Bytes) : Result Ending Work =
  match exact {
    False ↦ Ok Ending Work (MakeDirectories names);
    True ↦
      match names {
        Nil ↦ Ok Ending Work (MakeDirectories names);
        Cons _ more ↦
          match more {
            Nil ↦ Ok Ending Work (MakeDirectories names);
            Cons _ others ↦
              match others {
                Nil ↦ Ok Ending Work (MakeDirectories names);
                Cons third _ ↦ Err Ending Work (extra_operand third)
              }
          }
      }
  }

fn extra_operand (operand : Bytes) : Ending =
  misuse tool_name (bytes_concat b"extra operand " (shell_escape_always_bytes operand))

fn work_for_last (exact : Bool) (last : Bytes) (sources : List Bytes) : Result Ending Work =
  match sources {
    Nil ↦
      Err
        Ending
        Work
        (misuse
          tool_name
          (bytes_concat
            b"missing destination file operand after "
            (shell_escape_always_bytes last)));
    Cons source more ↦
      match exact {
        False ↦ Ok Ending Work (CopyToLast source more last);
        True ↦
          match more {
            Nil ↦ Ok Ending Work (CopyOnto source last);
            Cons _ others ↦
              Err
                Ending
                Work
                (extra_operand
                  (match others {
                    Nil ↦ last;
                    Cons third _ ↦ third
                  }))
          }
      }
  }
```

**Without MODE the actions are `usual_actions`**, which leave nothing of any
mode that was there before. With MODE they come from its text.
`Data.Filesystem.ModeChange` reads it and applies it. It also says which clauses
`chmod` would limit by the umask, and here that does not count.

```ken
const rwxr_xr_x : ModeBits =
  MkModeBits
    (MkModeTriple False False False)
    (MkModeTriple True True True)
    (MkModeTriple True False True)
    (MkModeTriple True False True)

const usual_actions : List Action = replacing rwxr_xr_x

-- An error is the text of a MODE that is none.
fn actions_asked (mode : Option Bytes) : Result Bytes (List Action) =
  match mode {
    None ↦ Ok Bytes (List Action) usual_actions;
    Some text ↦
      match read_mode text {
        NoMode ↦ Err Bytes (List Action) text;
        ModeActions _ actions ↦ Ok Bytes (List Action) actions
      }
  }

fn has_special_bits (mode : ModeBits) : Bool =
  match mode {
    MkModeBits special _ _ _ ↦
      match special {
        MkModeTriple user group sticky ↦ bool_or user (bool_or group sticky)
      }
  }
```

**OWNER and GROUP are each one name or one number.** `Capability.System.OwnerWords`
looks them up: a name counts before a number, and with a `+` in front it is always
the number. So `ann:staff` is no OWNER, and neither is an empty word.

`install` reads a number as the language C does, and `chown` does not: `01750` is
an octal number, and `0x3e8` one with hexadecimal digits. Each is 1000. The words
for an owner have decimal numbers only, so such a number is put into decimal
digits first.

```ken
-- The numbers for -o and -g, or what is wrong. GNU looks up the user first.
proc owner_asked
      (user : Option Bytes) (group : Option Bytes)
    : HostIO FullAccess (Result Bytes NewOwner)
    visits [System] =
  host_bind
    FullAccess
    (Result Bytes NewOwner)
    (Result Bytes NewOwner)
    (find_if_given b"user" (λword. MkOwnerWords (Some Bytes word) (None Bytes) False) user)
    (λfound_user.
      match found_user {
        Err _ ↦ host_pure FullAccess (Result Bytes NewOwner) found_user;
        Ok one ↦
          host_bind
            FullAccess
            (Result Bytes NewOwner)
            (Result Bytes NewOwner)
            (find_if_given
              b"group"
              (λword. MkOwnerWords (None Bytes) (Some Bytes word) False)
              group)
            (λfound_group.
              host_pure
                FullAccess
                (Result Bytes NewOwner)
                (match found_group {
                  Err _ ↦ found_group;
                  Ok other ↦ Ok Bytes NewOwner (user_and_group one other)
                }))
      })

fn user_and_group (one : NewOwner) (other : NewOwner) : NewOwner =
  match one {
    MkNewOwner user _ shown ↦
      match other {
        MkNewOwner _ group _ ↦ MkNewOwner user group shown
      }
  }

proc find_if_given
      (what : Bytes) (as_words : Bytes → OwnerWords) (given : Option Bytes)
    : HostIO FullAccess (Result Bytes NewOwner)
    visits [System] =
  match given {
    None ↦ host_pure FullAccess (Result Bytes NewOwner) (Ok Bytes NewOwner nobody_new);
    Some word ↦
      host_bind
        FullAccess
        (Result Bytes NewOwner)
        (Result Bytes NewOwner)
        (find_word as_words word)
        (λfound.
          host_pure
            FullAccess
            (Result Bytes NewOwner)
            (match found {
              Ok _ ↦ found;
              Err _ ↦
                Err
                  Bytes
                  NewOwner
                  (bytes_concat (around b"invalid " what b" ") (shell_escape_always_bytes word))
            }))
  }

proc find_word
      (as_words : Bytes → OwnerWords) (word : Bytes)
    : HostIO FullAccess (Result Bytes NewOwner)
    visits [System] =
  host_bind
    FullAccess
    (Result Bytes NewOwner)
    (Result Bytes NewOwner)
    (find_owner FullAccess word (as_words word))
    (λfound.
      match in_decimal_digits (without_blanks (bytes_to_list word)) {
        None ↦ host_pure FullAccess (Result Bytes NewOwner) found;
        Some number ↦
          match was_a_name word found {
            True ↦ host_pure FullAccess (Result Bytes NewOwner) found;
            False ↦ find_owner FullAccess word (as_words number)
          }
      })

-- A user that was found by a number is shown by it, without the 0 in front.
fn was_a_name (word : Bytes) (found : Result Bytes NewOwner) : Bool =
  match found {
    Err _ ↦ False;
    Ok owner ↦
      match owner {
        MkNewOwner _ _ shown ↦
          match shown {
            NoneShown ↦ False;
            GroupShown _ ↦ False;
            UserShown text ↦ bytes_deceq_eq text word;
            BothShown _ ↦ True
          }
      }
  }

-- A number that begins with a 0 and has more digits. If they are wrong, it is a `+` alone,
-- which is no number.
fn in_decimal_digits (octets : List UInt8) : Option Bytes =
  match octets {
    Nil ↦ None Bytes;
    Cons first rest ↦
      match first {
        43 ↦ after_plus rest;
        _ ↦ after_plus octets
      }
  }

fn after_plus (octets : List UInt8) : Option Bytes =
  match octets {
    Nil ↦ None Bytes;
    Cons first rest ↦
      match first {
        48 ↦
          match rest {
            Nil ↦ None Bytes;
            Cons second more ↦
              Some
                Bytes
                (match uint8_to_int second {
                  120 ↦ number_text 16 more;
                  88 ↦ number_text 16 more;
                  98 ↦ number_text 2 more;
                  66 ↦ number_text 2 more;
                  _ ↦ number_text 8 rest
                })
          };
        _ ↦ None Bytes
      }
  }

fn number_text (base : Int) (digits : List UInt8) : Bytes =
  match digits {
    Nil ↦ b"+";
    Cons _ _ ↦
      match number_of base 0 digits {
        None ↦ b"+";
        Some number ↦
          bytes_concat b"+" (bytes_encode (list_char_to_string (render_decimal number)))
      }
  }

fn number_of (base : Int) (so_far : Int) (digits : List UInt8) : Option Int =
  match digits {
    Nil ↦ Some Int so_far;
    Cons first rest ↦
      match digit_below base first {
        None ↦ None Int;
        Some digit ↦ number_of base (add_int (mul_int so_far base) digit) rest
      }
  }

fn digit_below (base : Int) (octet : UInt8) : Option Int =
  let digit : Int =
    digit_value (uint8_to_int octet)
  in
    match bool_and (leq_int 0 digit) (leq_int (add_int digit 1) base) {
      True ↦ Some Int digit;
      False ↦ None Int
    }

-- 0 to 9, `A` to `Z` and `a` to `z`. For any other octet it is below 0 or too large.
fn digit_value (octet : Int) : Int =
  match leq_int octet 57 {
    True ↦ sub_int octet 48;
    False ↦
      match leq_int octet 64 {
        True ↦ 99;
        False ↦
          match leq_int octet 96 {
            True ↦ sub_int octet 55;
            False ↦ sub_int octet 87
          }
      }
  }

fn without_blanks (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match is_ascii_space first {
        True ↦ without_blanks rest;
        False ↦ octets
      }
  }
```

`-C` looks at the nine permission bits only, so with a set-user-ID, set-group-ID
or sticky bit it does not count, and a warning says so.

```ken
-- Goes on with the manner, unless MODE, two options, OWNER or GROUP are wrong.
proc with_manner
      (settings : Settings)
      (backup : Backup)
      (report : Report)
      (go : Manner → Report → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console, System] =
  match actions_asked settings.mode {
    Err text ↦
      stop FullAccess tool_name (bytes_concat b"invalid mode " (quote_operand_bytes text));
    Ok actions ↦
      let
        special : Bool = has_special_bits (given_mode False actions);
        switches : Switches = settings.switches;
        manner_with : NewOwner → Manner =
          λowner.
            {actions = actions, owner = owner, compared = bool_and switches.compared
              (bool_not special), timed = switches.timed, says = settings.says, backup = backup}
      in
        host_bind
          FullAccess
          Report
          ExitCode
          (warn_if
            switches.stripper
            b"WARNING: ignoring --strip-program option as -s option was not specified"
            report)
          (λwarned_once.
            match bool_and switches.compared switches.timed {
              True ↦
                finish_early
                  FullAccess
                  tool_name
                  (misuse
                    tool_name
                    b"options --compare (-C) and --preserve-timestamps are mutually exclusive");
              False ↦
                host_bind
                  FullAccess
                  Report
                  ExitCode
                  (warn_if
                    (bool_and switches.compared special)
                    (bytes_concat
                      b"the --compare (-C) option is ignored when you specify a mode "
                      b"with non-permission bits")
                    warned_once)
                  (λwarned_twice.
                    host_bind
                      FullAccess
                      (Result Bytes NewOwner)
                      ExitCode
                      (owner_asked settings.user settings.group)
                      (λfound.
                        match found {
                          Err problem ↦ stop FullAccess tool_name problem;
                          Ok owner ↦ go (manner_with owner) warned_twice
                        }))
            })
  }

proc warn_if
      (wanted : Bool) (warning : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match wanted {
    False ↦ host_pure FullAccess Report report;
    True ↦ warn FullAccess tool_name warning report
  }
```

## Where the files go

With two operands the second one decides: a directory, or a link to one, takes
the source in, and anything else is the name of the copy. With `-t`, or with
more operands, there must be a directory. Only `-D` together with `-t` makes it.

`-D` makes the directories on the way to DEST before it looks at the source.

The directory is found once, before the first file. The link that leads to it can
be the very entry that goes: with a link `cur` to `.`, the copy of `new/cur` in
`cur` takes the place of that link. The later files still go into the directory
that it led to. GNU holds the directory open for that. Here `real_place` has the
path without the links, and the messages have the name as it was typed.

```ken
proc placed
      (cap : Cap FullAccess)
      (working : Bytes)
      (settings : Settings)
      (asked : Asked)
      (report : Report)
    : HostIO FullAccess ExitCode
    visits [FS, Console, System] =
  match asked {
    MkAsked work backup ↦
      let begin : (Manner → Report → HostIO FullAccess ExitCode) → HostIO FullAccess ExitCode =
        with_manner settings backup report
      in
        match work {
          MakeDirectories names ↦ begin (λmanner. make_directories cap manner names);
          CopyOnto source name ↦
            begin (λmanner. copy_onto cap manner settings.switches.leading source name);
          CopyInto directory sources ↦
            host_bind
              FullAccess
              (Result IOError Entry)
              ExitCode
              (follow_named cap directory)
              (λfound.
                match why_no_directory found {
                  None ↦ begin (λmanner. copy_into cap working manner directory sources);
                  Some cause ↦
                    match bool_and settings.switches.leading (can_be_made directory cause) {
                      True ↦
                        begin
                          (λmanner. make_and_copy_into cap working manner directory sources);
                      False ↦
                        stop
                          FullAccess
                          tool_name
                          (bytes_concat b"failed to access " (because directory cause))
                    }
                });
          CopyToLast source more last ↦
            host_bind
              FullAccess
              (Result IOError Entry)
              ExitCode
              (follow_named cap last)
              (λfound.
                match why_no_directory found {
                  None ↦
                    begin (λmanner. copy_into cap working manner last (Cons Bytes source more));
                  Some cause ↦
                    match more {
                      Nil ↦
                        begin
                          (λmanner. copy_onto cap manner settings.switches.leading source last);
                      Cons _ _ ↦
                        stop FullAccess tool_name (bytes_concat b"target " (because last cause))
                    }
                })
        }
  }

fn why_no_directory (found : Result IOError Entry) : Option IOError =
  match found {
    Err cause ↦ Some IOError cause;
    Ok entry ↦
      match is_directory entry.kind {
        True ↦ None IOError;
        False ↦ Some IOError IOError.NotDirectory
      }
  }

-- An empty name cannot be made.
fn can_be_made (name : Bytes) (cause : IOError) : Bool =
  bool_and (is_errno 2 cause) (bool_not (is_empty name))

proc copy_onto
      (cap : Cap FullAccess)
      (manner : Manner)
      (leading : Bool)
      (source : Bytes)
      (name : Bytes)
      (report : Report)
    : HostIO FullAccess ExitCode
    visits [FS, Console, System] =
  host_bind
    FullAccess
    Walked
    ExitCode
    (match leading {
      False ↦ host_pure FullAccess Walked (MkWalked True report);
      True ↦ make_all cap manner (ways_to (without_final_slashes name)) report
    })
    (λwalked.
      match walked {
        MkWalked ready later ↦
          match ready {
            False ↦ finish FullAccess tool_name later;
            True ↦
              with_tools
                cap
                manner
                later
                (λtools. install_file tools source name name (None Bytes) (nothing_made later))
          }
      })

proc make_and_copy_into
      (cap : Cap FullAccess)
      (working : Bytes)
      (manner : Manner)
      (directory : Bytes)
      (sources : List Bytes)
      (report : Report)
    : HostIO FullAccess ExitCode
    visits [FS, Console, System] =
  host_bind
    FullAccess
    Walked
    ExitCode
    (make_all cap manner (ways_to (bytes_concat (without_final_slashes directory) b"/")) report)
    (λwalked.
      match walked {
        MkWalked ready later ↦
          match ready {
            False ↦ finish FullAccess tool_name later;
            True ↦ copy_into cap working manner directory sources later
          }
      })

proc copy_into
      (cap : Cap FullAccess)
      (working : Bytes)
      (manner : Manner)
      (directory : Bytes)
      (sources : List Bytes)
      (report : Report)
    : HostIO FullAccess ExitCode
    visits [FS, Console, System] =
  host_bind
    FullAccess
    Bytes
    ExitCode
    (real_place cap working directory)
    (λplace.
      with_tools
        cap
        manner
        report
        (λtools. install_each tools directory place sources (nothing_made report)))

-- The path of a directory without links, seen from the working directory. If that cannot be
-- told, it is the path as it was given.
proc real_place
      (cap : Cap FullAccess) (working : Bytes) (directory : Bytes)
    : HostIO FullAccess Bytes
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Bytes)
    Bytes
    (path_without_links FullAccess cap working directory)
    (λfound.
      host_pure
        FullAccess
        Bytes
        (match found {
          Err _ ↦ directory;
          Ok place ↦ place
        }))

fn nothing_made (report : Report) : Progress =
  {report = report, made = empty Int Made Ord_instance_Int}

proc install_each
      (tools : Tools)
      (directory : Bytes)
      (place : Bytes)
      (sources : List Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, System] =
  match sources {
    Nil ↦ host_pure FullAccess Progress progress;
    Cons source rest ↦
      host_bind
        FullAccess
        Progress
        Progress
        (install_file
          tools
          source
          (inside directory (base_name source))
          (inside place (base_name source))
          (Some Bytes place)
          progress)
        (install_each tools directory place rest)
  }
```

One buffer serves every copy, since a run makes one at a time.

```ken
const chunk_capacity : Int = 65536

proc with_tools
      (cap : Cap FullAccess)
      (manner : Manner)
      (report : Report)
      (body : Tools → HostIO FullAccess Progress)
    : HostIO FullAccess ExitCode
    visits [FS, Console, System] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult Progress Progress))
    ExitCode
    (withBuffer
      FullAccess
      Progress
      Progress
      chunk_capacity
      (λbuffer.
        resource_as_error
          FullAccess
          Progress
          (body {cap = cap, manner = manner, chunk = buffer})))
    (λdone.
      match done {
        Err e ↦ stop FullAccess tool_name (resource_reason e);
        Ok bracket ↦
          match resource_bracket_end Progress bracket {
            ResourceReleased progress ↦ finish FullAccess tool_name progress.report;
            ResourceUnreleased _ e ↦ stop FullAccess tool_name (resource_reason e);
            ResourceNoValue e ↦ stop FullAccess tool_name (resource_reason e)
          }
      })
```

## One file

A source that cannot be copied is reported, and the later ones still are. A link is
followed. **What a pipe, a terminal or a device gives is copied** to its end, so
`install /dev/null f` makes an empty file. The tool waits until somebody writes into
a pipe, as GNU does. What is wrong with DEST is told before that.

```ken
proc install_file
      (tools : Tools)
      (source : Bytes)
      (name : Bytes)
      (at : Bytes)
      (into : Option Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, System] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Progress
    (follow_named tools.cap source)
    (λfound.
      match found {
        Err cause ↦ fail (cannot_stat source cause) progress;
        Ok entry ↦
          match is_directory entry.kind {
            True ↦
              fail
                (bytes_concat b"omitting directory " (shell_escape_always_bytes source))
                progress;
            False ↦
              install_text
                tools
                {source = source, entry = entry, name = name, at = at, into = into}
                progress
          }
      })

proc install_text
      (tools : Tools) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, System] =
  host_bind
    FullAccess
    Bool
    Progress
    (match tools.manner.compared {
      False ↦ host_pure FullAccess Bool False;
      True ↦ is_right_already tools task
    })
    (λright.
      match right {
        True ↦
          give_owner
            tools.cap
            task
            tools.manner.owner
            progress
            (host_pure FullAccess Progress progress);
        False ↦ meet_name tools task progress
      })
```

## What stands in the way

These checks only look, so nothing has changed yet when one of them refuses. The
entry itself counts, and not what a link leads to.

1. Source and copy are [the same file](#two-names-of-one-file).
2. The copy would replace a directory.
3. This run has just made that file. With numbered backups each copy has a name,
   so there it does not count.
4. The source would get lost, since it has the name of the backup.

With `-b` a directory in the way is refused only where the file would be made,
and an empty name is too. GNU's messages differ there.

```ken
-- What happens to the entry that has the name: nothing is there, it goes, it gets another
-- name, or it is a directory and the copy cannot be made.
data Clearing = IsFree | Removing | Renaming OldName | Barred IOError

proc meet_name
      (tools : Tools) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match is_empty task.name {
    True ↦ meet_directory tools task IOError.NotFound progress;
    False ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        Progress
        (look tools.cap task.at)
        (λfound.
          match found {
            Ok there ↦ meet_entry tools task there progress;
            Err cause ↦
              match is_errno 2 cause {
                True ↦ from_source tools task IsFree progress;
                False ↦ fail (cannot_stat task.name cause) progress
              }
          })
  }

proc meet_directory
      (tools : Tools) (task : Task) (cause : IOError) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match tools.manner.backup {
    MakeBackup _ _ ↦ from_source tools task (Barred cause) progress;
    NoBackup ↦
      fail
        (bytes_concat
          (around
            b"cannot overwrite directory "
            (shell_escape_always_bytes task.name)
            b" with ")
          (bytes_concat b"non-directory " (shell_escape_always_bytes task.source)))
        progress
  }

proc meet_entry
      (tools : Tools) (task : Task) (there : Entry) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    Bool
    Progress
    (is_same_entry tools.cap task there)
    (λsame.
      match same {
        True ↦
          fail
            (bytes_concat
              (shell_escape_always_bytes task.source)
              (around b" and " (shell_escape_always_bytes task.name) b" are the same file"))
            progress;
        False ↦
          match is_directory there.kind {
            True ↦ meet_directory tools task IOError.IsDirectory progress;
            False ↦ replace_entry tools task there progress
          }
      })

proc replace_entry
      (tools : Tools) (task : Task) (there : Entry) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let just_made : Bool =
    was_made task.name there.identity progress.made
  in
    match tools.manner.backup {
      NoBackup ↦
        match just_made {
          True ↦ fail (will_not_overwrite task) progress;
          False ↦ from_source tools task Removing progress
        };
      MakeBackup numbering suffix ↦
        match bool_and just_made (bool_not (is_numbered numbering)) {
          True ↦ fail (will_not_overwrite task) progress;
          False ↦ replace_with_backup tools task numbering suffix progress
        }
    }

fn will_not_overwrite (task : Task) : Bytes =
  bytes_concat
    (around b"will not overwrite just-created " (shell_escape_always_bytes task.name) b" with ")
    (shell_escape_always_bytes task.source)

fn was_made (name : Bytes) (identity : Identity) (made : MadeFiles) : Bool =
  match lookup Int Made Ord_instance_Int (inode_key identity) made {
    None ↦ False;
    Some entry ↦
      match entry {
        MkMade earlier known ↦ bool_and (bytes_deceq_eq earlier name) (same_file known identity)
      }
  }

fn inode_key (identity : Identity) : Int =
  match identity {
    MkIdentity _ _ inode ↦
      match inode {
        None ↦ 0;
        Some number ↦ number
      }
  }

proc replace_with_backup
      (tools : Tools)
      (task : Task)
      (numbering : Numbering)
      (suffix : Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    Bool
    Progress
    (match is_numbered numbering {
      True ↦ host_pure FullAccess Bool False;
      False ↦ is_the_backup tools.cap task (bytes_concat task.at suffix)
    })
    (λsource_goes.
      match source_goes {
        True ↦
          fail
            (bytes_concat
              (around
                b"backing up "
                (shell_escape_always_bytes task.name)
                b" might destroy source;  ")
              (bytes_concat (shell_escape_always_bytes task.source) b" not copied"))
            progress;
        False ↦
          host_bind
            FullAccess
            OldName
            Progress
            (backup_name FullAccess tools.cap numbering suffix task.at)
            (λchosen. from_source tools task (Renaming chosen) progress)
      })

-- Whether the source has the name of the backup, itself or through a link of that name.
proc is_the_backup
      (cap : Cap FullAccess) (task : Task) (backup : Bytes)
    : HostIO FullAccess Bool
    visits [FS] =
  match bytes_deceq_eq (base_name task.source) (base_name backup) {
    False ↦ host_pure FullAccess Bool False;
    True ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        Bool
        (follow cap backup)
        (λled. host_pure FullAccess Bool (is_still task.entry.identity led))
  }
```

## Two names of one file

A file is known by its device and inode numbers. If the source and the copy are
one file, GNU's rule is this:

- A source that is **a link** to the file in the way is refused: the link would
  lead to nothing for a moment, or for good.
- **The same entry** is refused, whichever way the two names are written.
- **Another hard link** is replaced. The source keeps its text.
- **A link in the way** is replaced as well, also if it leads to the source.

If the file has a second name, GNU compares the last component and the directory
that holds the entry. It does not follow a link to that directory, unless the
directory was an operand. So it takes `d/x` and `ld/x` for two entries if `ld`
is a link to `d`. Then the tool copies the file to its own place, and the text
stays, since [the source is open](#the-old-file-goes).

```ken
proc is_same_entry
      (cap : Cap FullAccess) (task : Task) (there : Entry)
    : HostIO FullAccess Bool
    visits [FS] =
  match same_file task.entry.identity there.identity {
    False ↦ host_pure FullAccess Bool False;
    True ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        Bool
        (look cap task.source)
        (λitself.
          match is_found_link itself {
            True ↦ host_pure FullAccess Bool True;
            False ↦
              match has_other_names there {
                False ↦ host_pure FullAccess Bool True;
                True ↦
                  match bytes_deceq_eq (base_name task.source) (base_name task.name) {
                    False ↦ host_pure FullAccess Bool False;
                    True ↦
                      share_directory
                        cap
                        task.source
                        (match task.into {
                          Some directory ↦ follow cap directory;
                          None ↦ holder cap task.at
                        })
                  }
              }
          })
  }

fn is_found_link (found : Result IOError Entry) : Bool =
  match found {
    Err _ ↦ False;
    Ok entry ↦ is_link entry.kind
  }

-- Whether the last component of a path is in that other directory.
proc share_directory
      (cap : Cap FullAccess)
      (path : Bytes)
      (look_at_other : HostIO FullAccess (Result IOError Entry))
    : HostIO FullAccess Bool
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Bool
    (holder cap path)
    (λfound.
      match found {
        Err _ ↦ host_pure FullAccess Bool False;
        Ok entry ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Bool
            look_at_other
            (λother. host_pure FullAccess Bool (is_still entry.identity other))
      })

-- The directory of the last component, or the link that stands for it. `lx/.` is where the
-- link `lx` leads to.
proc holder
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  let directory : Bytes =
    dir_name path
  in
    match base_name directory {
      b"." ↦ follow cap directory;
      _ ↦ look cap directory
    }
```

## A file that is right already

With `-C` a file is left alone, times and all, if there is nothing to do: it is
a plain file with the text, the mode, the owner and the group that the new one
would have. So a program that looks at the times does not take it for a new one.
If the source has a set-user-ID, set-group-ID or sticky bit, GNU copies all the
same, and so does this tool.

Without `-o` the new file would belong to the user of this process, and without
`-g` to its group. If one of them is given, the system is asked to give it also to
a file that is left alone. That changes nothing, but it can be refused. In a
directory that hands on its group the new file gets another one, and `-C` copies
each time, as with GNU.

If one of the two files cannot be read, they are not equal, and the copy will
say what is wrong.

```ken
proc is_right_already
      (tools : Tools) (task : Task)
    : HostIO FullAccess Bool
    visits [FS, System] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Bool
    (look_named tools.cap task.at)
    (λfound.
      match found {
        Err _ ↦ host_pure FullAccess Bool False;
        Ok there ↦
          match looks_right (given_mode False tools.manner.actions) task.entry there {
            False ↦ host_pure FullAccess Bool False;
            True ↦
              host_bind
                FullAccess
                (Result Bytes ProcessIdentity)
                Bool
                (this_process FullAccess)
                (λanswer.
                  match has_owner tools.manner.owner there answer {
                    False ↦ host_pure FullAccess Bool False;
                    True ↦ have_one_text tools task
                  })
          }
      })

fn looks_right (mode : ModeBits) (source : Entry) (there : Entry) : Bool =
  bool_and
    (bool_and
      (bool_and (is_plain source.kind) (is_plain there.kind))
      (bool_not (has_special_bits (entry_bits source))))
    (bool_and
      (eq_int (entry_mode there) (mode_number mode))
      (eq_int (metadata_size source.metadata) (metadata_size there.metadata)))

fn has_owner (owner : NewOwner) (there : Entry) (answer : Result Bytes ProcessIdentity) : Bool =
  match answer {
    Err _ ↦ False;
    Ok process ↦
      match owner {
        MkNewOwner user group _ ↦
          bool_and
            (is_number
              (or_that user (identity_effective_user process))
              (metadata_owner there.metadata))
            (is_number
              (or_that group (identity_effective_group process))
              (metadata_group there.metadata))
      }
  }

fn or_that (given : Option Int) (usual : Int) : Int =
  match given {
    None ↦ usual;
    Some number ↦ number
  }

fn is_number (number : Int) (known : Option Int) : Bool =
  match known {
    None ↦ False;
    Some other ↦ eq_int number other
  }

-- Opens both files, and compares them from the start.
proc have_one_text (tools : Tools) (task : Task) : HostIO FullAccess Bool visits [FS] =
  read_for_comparison
    tools.cap
    task.source
    (λleft.
      read_for_comparison
        tools.cap
        task.at
        (λright.
          host_bind
            FullAccess
            (Turn Int Bool)
            Bool
            (repeat_turns
              FullAccess
              Int
              Bool
              (compare_part left right tools.chunk)
              loop_doublings
              0)
            (λturn.
              host_pure
                FullAccess
                Bool
                (match turn {
                  Again _ ↦ False;
                  Done equal ↦ equal
                }))))

proc read_for_comparison
      (cap : Cap FullAccess)
      (path : Bytes)
      (body : Resource ResourceKind.FsHandle → HostIO FullAccess Bool)
    : HostIO FullAccess Bool
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult Bool Bool))
    Bool
    (withResource
      FullAccess
      Bool
      Bool
      cap
      path
      ResourceOpenMode.ResourceRead
      (λfile. resource_as_error FullAccess Bool (body file)))
    (λdone.
      host_pure
        FullAccess
        Bool
        (match done {
          Err _ ↦ False;
          Ok bracket ↦
            match resource_bracket_end Bool bracket {
              ResourceReleased equal ↦ equal;
              ResourceUnreleased _ _ ↦ False;
              ResourceNoValue _ ↦ False
            }
        }))

-- One part of each file, from this offset on. Two parts of different length count as
-- different, which can only cost a copy.
proc compare_part
      (left : Resource ResourceKind.FsHandle)
      (right : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
    : HostIO FullAccess (Turn Int Bool)
    visits [FS] =
  host_bind
    FullAccess
    InputChunk
    (Turn Int Bool)
    (readFileChunk FullAccess left buffer offset)
    (λone.
      host_bind
        FullAccess
        InputChunk
        (Turn Int Bool)
        (readFileChunk FullAccess right buffer offset)
        (λother. host_pure FullAccess (Turn Int Bool) (after_parts offset one other)))

fn after_parts (offset : Int) (one : InputChunk) (other : InputChunk) : Turn Int Bool =
  match one {
    InputFailed _ ↦ Done Int Bool False;
    InputEnd ↦
      match other {
        InputEnd ↦ Done Int Bool True;
        InputOctets _ ↦ Done Int Bool False;
        InputFailed _ ↦ Done Int Bool False
      };
    InputOctets octets ↦
      match other {
        InputEnd ↦ Done Int Bool False;
        InputFailed _ ↦ Done Int Bool False;
        InputOctets others ↦
          match bytes_deceq_eq octets others {
            True ↦ Again Int Bool (add_int offset (bytes_length octets));
            False ↦ Done Int Bool False
          }
      }
  }
```

## The old file goes

**The source is opened before anything goes.** If it does not open, nothing
changes. If it does, the copy can be made even if the old entry was the way to
the source, such as a link that is its own SOURCE. GNU removes or renames the
old entry first, and if it then cannot open the source, the old file is lost.

Then the old entry is removed, or renamed with `-b`, and only then is the new
file made. So for a moment the name is missing. **A copy that fails later**, on
a full disk for instance, costs the old file, as with GNU. With `-b` the old
file gets its name back then, but an older backup with the same name is gone. It
does not if the name leads through the old entry itself, as with `-bT f cur/cur`
where `cur` is a link to `.`. Nothing leads to `cur/cur` any more then, and the
link stays under the name `cur~`. That is what GNU leaves too.

```ken
-- What has become of the old entry. A backup has the path where it is.
data Cleared = WasFree | Removed | Renamed Bytes

proc from_source
      (tools : Tools) (task : Task) (clearing : Clearing) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  with_file
    Progress
    tools.cap
    task.source
    ResourceOpenMode.ResourceRead
    (λcause.
      host_bind
        FullAccess
        Progress
        Progress
        (announce tools.manner (copy_line task WasFree) progress)
        (fail
          (bytes_concat
            (around b"cannot open " (shell_escape_always_bytes task.source) b" for reading: ")
            (io_error_text cause))))
    (λwhy. fail (error_reading task.source why) progress)
    (λwhy done. fail (error_reading task.source why) done)
    (λinput.
      with_entry
        input
        task.source
        progress
        (λnow.
          match same_file task.entry.identity now.identity {
            False ↦ fail (was_replaced task.source) progress;
            True ↦ clear_name tools {task | entry = now} clearing input progress
          }))

proc clear_name
      (tools : Tools)
      (task : Task)
      (clearing : Clearing)
      (input : Resource ResourceKind.FsHandle)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let cleared : Cleared → HostIO FullAccess Progress =
    λhow.
      host_bind
        FullAccess
        Progress
        Progress
        (announce tools.manner (copy_line task how) progress)
        (make_file tools task how input)
  in
    match clearing {
      IsFree ↦ cleared WasFree;
      Barred cause ↦
        host_bind
          FullAccess
          Progress
          Progress
          (announce tools.manner (copy_line task WasFree) progress)
          (fail (cannot_create task.name cause));
      Removing ↦
        after_change
          (remove_file FullAccess tools.cap task.at)
          (λcause. fail (bytes_concat b"cannot remove " (because task.name cause)) progress)
          (cleared Removed);
      Renaming backup ↦
        host_bind
          FullAccess
          Bool
          Progress
          (name_is_taken FullAccess tools.cap backup)
          (λtaken.
            match backup {
              MkOldName chosen _ ↦
                match taken {
                  True ↦ fail (cannot_backup task.name IOError.AlreadyExists) progress;
                  False ↦
                    after_change
                      (rename_file FullAccess tools.cap task.at chosen)
                      (λcause. fail (cannot_backup task.name cause) progress)
                      (cleared (Renamed chosen))
                }
            })
    }

fn cannot_backup (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot backup " (because name cause)

-- Asks the host for a change, and goes on in one of two ways.
proc after_change
      (change : FS FullAccess (Result FileError Unit))
      (failed : IOError → HostIO FullAccess Progress)
      (next : HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Progress
    (host_fs FullAccess (Result FileError Unit) change)
    (λdone.
      match done {
        Err failure ↦ failed (cause_of failure);
        Ok _ ↦ next
      })
```

## The new file

The new file is made only if the name is free, so what another process puts
there is never written into. **It starts as a private file**, with 600: nobody
but its owner can open it. The octets come first, then the times, then the owner
and the group, and the mode is the last thing. So whoever reads the file by the
rights of MODE finds it whole, and nobody has a right that MODE does not give, but
for the owner. The owner may read and write it until the end, also with `-m 0`.
GNU does the same.

The owner comes before the mode, since Linux takes the set-user-ID and the
set-group-ID bit away from a file that changes hands. If the file cannot be given
to OWNER or GROUP, a message says so, and the file does not get its mode. So it
stays closed to all but the user who ran the tool.

`usual_mode_is_755` states that without MODE the host is asked for 755, which is
493. That holds for every source, whatever its mode is. The umask is no part of
what `last_touches` sees, and neither is the mode that the new file has got from
it.

```ken
fn last_touches (manner : Manner) (source : Entry) : Touches =
  {times = times_to_give
  manner.timed
  source, owner = manner.owner, mode = mode_of_file
  manner.actions}

fn mode_of_file (actions : List Action) : Int = mode_number (given_mode False actions)

fn times_to_give (timed : Bool) (source : Entry) : Option (Prod FileTime FileTime) =
  match timed {
    False ↦ None (Prod FileTime FileTime);
    True ↦
      Some
        (Prod FileTime FileTime)
        (MkProd
          FileTime
          FileTime
          (file_time (metadata_accessed source.metadata))
          (file_time (metadata_modified source.metadata)))
  }

fn file_time (time : Option Instant) : FileTime =
  match time {
    None ↦ FileTime.Unchanged;
    Some instant ↦ FileTime.At instant
  }

theorem no_mode_is_the_usual_one
    : Equal
        (Result Bytes (List Action))
        (actions_asked (None Bytes))
        (Ok Bytes (List Action) usual_actions) =
  Refl

theorem usual_mode_is_755
      (manner : Manner) (source : Entry)
    : Equal Int (mode_of (last_touches (with_usual_mode manner) source)) octal_755 =
  Proved

const octal_755 : Int = 493

fn with_usual_mode (manner : Manner) : Manner = {manner | actions = usual_actions}

fn mode_of (touches : Touches) : Int = touches.mode
```

What fails after the file was made is told from the inside to the outside: a
file that is not whole gives the old one its name back. A mode or an owner that
cannot be set does not, and neither do the times, which are only worth a warning.

```ken
-- Whether the file is whole.
data Written = MkWritten Bool Progress

proc make_file
      (tools : Tools)
      (task : Task)
      (how : Cleared)
      (input : Resource ResourceKind.FsHandle)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let broken : HostIO FullAccess Progress → HostIO FullAccess Written =
    as_written False
  in
    host_bind
      FullAccess
      Written
      Progress
      (with_file
        Written
        tools.cap
        task.at
        (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNewPrivate)
        (λcause. broken (not_created tools.cap task cause progress))
        (λwhy. broken (fail (error_writing task.name why) progress))
        (λwhy written.
          match written {
            MkWritten _ later ↦ broken (fail (error_writing task.name why) later)
          })
        (fill_file tools task input progress))
      (λwritten.
        match written {
          MkWritten is_whole later ↦
            match is_whole {
              True ↦ host_pure FullAccess Progress later;
              False ↦
                match how {
                  WasFree ↦ host_pure FullAccess Progress later;
                  Removed ↦ host_pure FullAccess Progress later;
                  Renamed backup ↦ take_back tools task backup later
                }
            }
        })

proc as_written
      (is_whole : Bool) (action : HostIO FullAccess Progress)
    : HostIO FullAccess Written
    visits [FS, Console] =
  host_bind
    FullAccess
    Progress
    Written
    action
    (λprogress. host_pure FullAccess Written (MkWritten is_whole progress))

proc take_back
      (tools : Tools) (task : Task) (backup : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  after_change
    (rename_file FullAccess tools.cap backup task.at)
    (λcause. fail (bytes_concat b"cannot un-backup " (because task.name cause)) progress)
    (announce
      tools.manner
      (bytes_concat (arrow_text (as_shown task backup) task.name) b" (unbackup)\n")
      progress)

proc fill_file
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (progress : Progress)
      (output : Resource ResourceKind.FsHandle)
    : HostIO FullAccess Written
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result Bytes Entry)
    Written
    (describe output)
    (λdescribed.
      match described {
        Err why ↦ as_written False (fail (cannot_examine task.name why) progress);
        Ok empty ↦
          host_bind
            FullAccess
            (Option Bytes)
            Written
            (match is_plain task.entry.kind {
              True ↦ copy_octets tools.chunk task input output;
              False ↦ copy_in_order tools.chunk task input output
            })
            (λproblem.
              match problem {
                Some message ↦ as_written False (fail message progress);
                None ↦
                  as_written
                    True
                    (touch_file
                      tools
                      task
                      empty.identity
                      (last_touches tools.manner task.entry)
                      (with_made task.name empty.identity progress))
              })
      })

fn with_made (name : Bytes) (identity : Identity) (progress : Progress) : Progress =
  {progress | made = insert Int Made Ord_instance_Int
    (inode_key identity)
    (MkMade name identity)
    progress.made}

proc touch_file
      (tools : Tools)
      (task : Task)
      (identity : Identity)
      (touches : Touches)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    Progress
    Progress
    (give_times tools.cap task touches.times progress)
    (λtimed.
      host_bind
        FullAccess
        (Result IOError Entry)
        Progress
        (look tools.cap task.at)
        (λfound.
          match is_still identity found {
            False ↦ fail (was_replaced task.name) timed;
            True ↦
              give_owner
                tools.cap
                task
                touches.owner
                timed
                (after_change
                  (change_entry_mode FullAccess tools.cap task.at touches.mode)
                  (λcause.
                    fail (cannot_change (shell_escape_always_bytes task.name) cause) timed)
                  (explain
                    tools.manner
                    b"copy offload: avoided, reflink: no, sparse detection: no\n"
                    timed))
          }))

-- Goes on if the file could be given to that user and that group, or if none was asked for.
proc give_owner
      (cap : Cap FullAccess)
      (task : Task)
      (owner : NewOwner)
      (progress : Progress)
      (next : HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match owner {
    MkNewOwner user group _ ↦
      match bool_or (is_some Int user) (is_some Int group) {
        False ↦ next;
        True ↦
          after_change
            (change_entry_owner FullAccess cap task.at user group)
            (λcause.
              fail
                (bytes_concat b"cannot change ownership of " (because task.name cause))
                progress)
            next
      }
  }

proc give_times
      (cap : Cap FullAccess)
      (task : Task)
      (times : Option (Prod FileTime FileTime))
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match times {
    None ↦ host_pure FullAccess Progress progress;
    Some both ↦
      match both {
        MkProd accessed modified ↦
          after_change
            (set_entry_times FullAccess cap task.at accessed modified)
            (λcause.
              reported
                progress
                (warn
                  FullAccess
                  tool_name
                  (bytes_concat b"preserving times for " (because task.name cause))
                  progress.report))
            (host_pure FullAccess Progress progress)
      }
  }

-- The host's reason, but for two spellings of a name that is free. `n/` asks for a
-- directory, and `n/.` for one that is there.
proc not_created
      (cap : Cap FullAccess) (task : Task) (cause : IOError) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let name : Bytes =
    task.name
  in
    match names_itself name {
      True ↦ fail (cannot_create name IOError.NotFound) progress;
      False ↦
        match bool_and (ends_in_slash name) (is_errno 2 cause) {
          False ↦ fail (cannot_create name cause) progress;
          True ↦
            host_bind
              FullAccess
              (Result IOError Entry)
              Progress
              (follow cap (dir_name task.at))
              (λfound.
                fail
                  (cannot_create
                    name
                    (match is_found_directory found {
                      True ↦ IOError.NotDirectory;
                      False ↦ cause
                    }))
                  progress)
        }
    }
```

## The octets

The file is copied with `readRange`, one buffer at a time. Each part is written
from the buffer it was read into. A pipe or a device has no offsets, so
`copyToEnd` reads it in order.

```ken
-- 2^53, below readRange's bound of 2^54 reads. A longer file is refused.
const range_length : Int = 9007199254740992

-- The answer is the message for a failure.
proc copy_octets
      (buffer : BufferHandle)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Result (ReadRangeError Unit ResourceError) (ReadRangeEnd Unit))
    (Option Bytes)
    (readRange
      FullAccess
      ResourceError
      Unit
      input
      buffer
      0
      range_length
      MkUnit
      (λoffset _ span. writeAll FullAccess output offset buffer span))
    (λended. host_pure FullAccess (Option Bytes) (copy_problem task ended))

fn copy_problem
      (task : Task) (ended : Result (ReadRangeError Unit ResourceError) (ReadRangeEnd Unit))
    : Option Bytes =
  match ended {
    Ok (ReadRangeEof _ _) ↦ None Bytes;
    Ok (ReadRangeComplete _) ↦ Some Bytes (error_reading task.source b"File too large");
    Ok (ReadRangeShort _ _) ↦ Some Bytes (error_reading task.source b"File too large");
    Err (ReadRangeFailed _ _ e) ↦ Some Bytes (error_reading task.source (resource_reason e));
    Err (ReadRangeStepFailed e) ↦ Some Bytes (error_writing task.name (resource_reason e))
  }

-- From a pipe, a terminal or a device, which has no place to read at.
proc copy_in_order
      (buffer : BufferHandle)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    CopyEnd
    (Option Bytes)
    (copyToEnd FullAccess input output buffer)
    (λended.
      host_pure
        FullAccess
        (Option Bytes)
        (match ended {
          CopiedToEnd ↦ None Bytes;
          SourceUnreadable e ↦ Some Bytes (error_reading task.source (resource_reason e));
          TargetUnwritable e ↦ Some Bytes (error_writing task.name (resource_reason e))
        }))
```

## Directories

`-d` makes each operand and all directories that are missing on the way. **Those
on the way get 755**, whatever MODE is, and so do those that `-D` makes. Only
the operand itself gets MODE, OWNER and GROUP, also if it is there already.

For a directory that is there, MODE counts only for the bits that it settles:
`-m u+x` gives the owner of a directory one right more and leaves the others
alone. That is `settled_mode`. Without MODE every bit is settled, which
`usual_directory_is_755` states.

A new directory is private until it has its mode. Its parent can hand on the
set-group-ID bit, and a mode that does not settle that bit keeps it.

```ken
-- The mode of the directories on the way. It leaves the first two bits.
const on_the_way : List Action =
  Cons Action (MkAction Assign all_bits (Fixed rwxr_xr_x False)) (Nil Action)

theorem usual_directory_is_755
      (now : ModeBits)
    : Equal ModeBits (settled_mode True usual_actions now) rwxr_xr_x =
  settled_mode::replaces True rwxr_xr_x now

proc make_directories
      (cap : Cap FullAccess) (manner : Manner) (names : List Bytes) (report : Report)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match names {
    Nil ↦ finish FullAccess tool_name report;
    Cons first rest ↦
      host_bind
        FullAccess
        Report
        ExitCode
        (make_directory cap manner first report)
        (make_directories cap manner rest)
  }

proc make_directory
      (cap : Cap FullAccess) (manner : Manner) (name : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match name {
    b"" ↦ cannot_make name IOError.NotFound report;
    _ ↦
      host_bind
        FullAccess
        Walked
        Report
        (make_all cap manner (ways_to (without_final_slashes name)) report)
        (λwalked.
          match walked {
            MkWalked ready later ↦
              match ready {
                False ↦ host_pure FullAccess Report later;
                True ↦ make_last cap manner name later
              }
          })
  }

-- A directory that cannot be made may be there already. If nothing is there, GNU says that its
-- mode cannot be changed. A name such as `f/`, where `f` is a file, is one that is there.
proc make_last
      (cap : Cap FullAccess) (manner : Manner) (name : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Report
    (host_fs FullAccess (Result FileError Unit) (create_private_directory FullAccess cap name))
    (λdone.
      match done {
        Ok _ ↦
          host_bind
            FullAccess
            Report
            Report
            (tell_directory manner name report)
            (settle_new cap manner.actions manner.owner name);
        Err failure ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Report
            (follow cap name)
            (λfound.
              match found {
                Err cause ↦
                  match is_errno 20 cause {
                    True ↦ cannot_make name (cause_of failure) report;
                    False ↦
                      complain
                        FullAccess
                        tool_name
                        (cannot_settle manner.owner name cause)
                        report
                  };
                Ok entry ↦
                  match is_directory entry.kind {
                    False ↦ cannot_make name (cause_of failure) report;
                    True ↦
                      settle_owner
                        (change_owner FullAccess cap name)
                        manner.owner
                        name
                        entry
                        report
                        (settle
                          cap
                          manner.actions
                          manner.owner
                          name
                          entry
                          (entry_bits entry)
                          report)
                  }
              })
      })

-- Whether every directory is there.
data Walked = MkWalked Bool Report

proc make_all
      (cap : Cap FullAccess) (manner : Manner) (ways : List Bytes) (report : Report)
    : HostIO FullAccess Walked
    visits [FS, Console] =
  match ways {
    Nil ↦ host_pure FullAccess Walked (MkWalked True report);
    Cons way rest ↦
      host_bind
        FullAccess
        (Result FileError Unit)
        Walked
        (host_fs
          FullAccess
          (Result FileError Unit)
          (create_private_directory FullAccess cap way))
        (λdone.
          match done {
            Ok _ ↦
              host_bind
                FullAccess
                Report
                Walked
                (host_bind
                  FullAccess
                  Report
                  Report
                  (tell_directory manner way report)
                  (settle_new cap on_the_way nobody_new way))
                (make_all cap manner rest);
            Err failure ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                Walked
                (look cap (bytes_concat way b"/."))
                (λinside_it.
                  match inside_it {
                    Ok _ ↦ make_all cap manner rest report;
                    Err cause ↦
                      host_bind
                        FullAccess
                        Report
                        Walked
                        (cannot_make
                          way
                          (match is_errno 2 cause {
                            True ↦ cause_of failure;
                            False ↦ cause
                          })
                          report)
                        (λlater. host_pure FullAccess Walked (MkWalked False later))
                  })
          })
  }

proc cannot_make
      (name : Bytes) (cause : IOError) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  complain
    FullAccess
    tool_name
    (around b"cannot create directory " (quote_operand_bytes name) (reason cause))
    report

proc tell_directory
      (manner : Manner) (name : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match is_silent manner.says {
    True ↦ host_pure FullAccess Report report;
    False ↦
      put_text
        FullAccess
        (around b"install: creating directory " (shell_escape_always_bytes name) b"\n")
        report
  }

-- A new directory has none of the nine permissions yet, but the first three bits can come
-- from its parent.
proc settle_new
      (cap : Cap FullAccess)
      (actions : List Action)
      (owner : NewOwner)
      (name : Bytes)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Report
    (look cap (without_final_slashes name))
    (λfound.
      match found {
        Err cause ↦ complain FullAccess tool_name (cannot_settle owner name cause) report;
        Ok entry ↦
          settle_owner
            (change_entry_owner FullAccess cap (without_final_slashes name))
            owner
            name
            entry
            report
            (settle cap actions owner name entry (only_special (entry_bits entry)) report)
      })

-- Gives a directory its owner, if it has another one, and goes on. `change` gives it to a user
-- and a group.
proc settle_owner
      (change : Option Int → Option Int → FS FullAccess (Result FileError Unit))
      (owner : NewOwner)
      (name : Bytes)
      (entry : Entry)
      (report : Report)
      (next : HostIO FullAccess Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match owner {
    MkNewOwner user group _ ↦
      match bool_and
        (is_or_stays user (metadata_owner entry.metadata))
        (is_or_stays group (metadata_group entry.metadata)) {
        True ↦ next;
        False ↦
          host_bind
            FullAccess
            (Result FileError Unit)
            Report
            (host_fs FullAccess (Result FileError Unit) (change user group))
            (λdone.
              match done {
                Ok _ ↦ next;
                Err failure ↦
                  complain
                    FullAccess
                    tool_name
                    (cannot_settle owner name (cause_of failure))
                    report
              })
      }
  }

fn is_or_stays (wanted : Option Int) (there : Option Int) : Bool =
  match wanted {
    None ↦ True;
    Some number ↦ is_number number there
  }

fn only_special (mode : ModeBits) : ModeBits =
  match mode {
    MkModeBits special _ _ _ ↦
      match no_bits {
        MkModeBits _ none _ _ ↦ MkModeBits special none none none
      }
  }

-- `before` is the mode that the actions start from. The host is asked only for a change.
proc settle
      (cap : Cap FullAccess)
      (actions : List Action)
      (owner : NewOwner)
      (name : Bytes)
      (entry : Entry)
      (before : ModeBits)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  let wanted : Int =
    mode_number (settled_mode True actions before)
  in
    match eq_int (entry_mode entry) wanted {
      True ↦ host_pure FullAccess Report report;
      False ↦
        host_bind
          FullAccess
          (Result FileError Unit)
          Report
          (host_fs FullAccess (Result FileError Unit) (change_mode FullAccess cap name wanted))
          (λdone.
            match done {
              Ok _ ↦ host_pure FullAccess Report report;
              Err failure ↦
                complain
                  FullAccess
                  tool_name
                  (cannot_settle owner name (cause_of failure))
                  report
            })
    }

-- What GNU says of a directory whatever has failed: the look at it, its owner or its mode.
fn cannot_settle (owner : NewOwner) (name : Bytes) (cause : IOError) : Bytes =
  match owner {
    MkNewOwner user group _ ↦
      match bool_or (is_some Int user) (is_some Int group) {
        True ↦
          around
            b"cannot change owner and permissions of "
            (quote_operand_bytes name)
            (reason cause);
        False ↦ cannot_change (quote_operand_bytes name) cause
      }
  }
```

## What a path names

`look` describes the entry itself, and `follow` what a link leads to. The host
takes an empty path for the working directory, and GNU finds no such file, so
the two procedures with `named` ask for the rest only.

```ken
fn entry_of (metadata : FileMetadata) : Entry =
  let
    kind : Kind = kind_of metadata;
    identity : Identity =
      MkIdentity
        (metadata_device_major metadata)
        (metadata_device_minor metadata)
        (metadata_inode metadata)
  in
    {kind = kind, identity = identity, metadata = metadata}

fn kind_of (metadata : FileMetadata) : Kind =
  match metadata_kind metadata {
    FileKind.KFile ↦ Regular;
    FileKind.KDirectory ↦ Directory;
    FileKind.KSymlink ↦ Link;
    FileKind.KOther ↦ Special;
    FileKind.KFifo ↦ Special;
    FileKind.KSocket ↦ Special;
    FileKind.KBlockDevice ↦ Special;
    FileKind.KCharDevice ↦ Special
  }

fn entry_mode (entry : Entry) : Int =
  match metadata_mode entry.metadata {
    Some mode ↦ mode;
    None ↦ 0
  }

fn entry_bits (entry : Entry) : ModeBits =
  match mode_bits_from_int (entry_mode entry) {
    Some mode ↦ mode;
    None ↦ no_bits
  }

-- Whether the file has a second name somewhere.
fn has_other_names (entry : Entry) : Bool =
  match metadata_links entry.metadata {
    None ↦ False;
    Some count ↦ leq_int 2 count
  }

fn is_directory (kind : Kind) : Bool =
  match kind {
    Regular ↦ False;
    Directory ↦ True;
    Link ↦ False;
    Special ↦ False
  }

fn is_plain (kind : Kind) : Bool =
  match kind {
    Regular ↦ True;
    Directory ↦ False;
    Link ↦ False;
    Special ↦ False
  }

fn is_link (kind : Kind) : Bool =
  match kind {
    Regular ↦ False;
    Directory ↦ False;
    Link ↦ True;
    Special ↦ False
  }

-- Without inode numbers two files cannot be told apart, so the answer is yes: then nothing is
-- copied and nothing is lost.
fn same_file (left : Identity) (right : Identity) : Bool =
  match left {
    MkIdentity left_major left_minor left_inode ↦
      match right {
        MkIdentity right_major right_minor right_inode ↦
          match bool_and (eq_int left_major right_major) (eq_int left_minor right_minor) {
            False ↦ False;
            True ↦
              match left_inode {
                None ↦ True;
                Some left_number ↦
                  match right_inode {
                    None ↦ True;
                    Some right_number ↦ eq_int left_number right_number
                  }
              }
          }
      }
  }

-- Whether a name has that file still.
fn is_still (identity : Identity) (found : Result IOError Entry) : Bool =
  match found {
    Err _ ↦ False;
    Ok entry ↦ same_file identity entry.identity
  }

fn is_found_directory (found : Result IOError Entry) : Bool =
  match found {
    Err _ ↦ False;
    Ok entry ↦ is_directory entry.kind
  }

proc look
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError FileMetadata)
    (Result IOError Entry)
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (λobserved.
      host_pure
        FullAccess
        (Result IOError Entry)
        (match observed {
          Ok metadata ↦ Ok IOError Entry (entry_of metadata);
          Err failure ↦ Err IOError Entry (cause_of failure)
        }))

proc look_named
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match path {
    b"" ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    _ ↦ look cap path
  }

proc follow_named
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match path {
    b"" ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    _ ↦ follow cap path
  }

proc follow
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    (Result IOError Entry)
    (look cap path)
    (λfound.
      match is_found_link found {
        True ↦ follow_link cap path;
        False ↦ host_pure FullAccess (Result IOError Entry) found
      })

-- Opening for metadata needs no permission on the file and does not wait for a pipe.
proc follow_link
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult (Result Bytes Entry) (Result Bytes Entry)))
    (Result IOError Entry)
    (withResource
      FullAccess
      (Result Bytes Entry)
      (Result Bytes Entry)
      cap
      path
      ResourceOpenMode.ResourceMetadata
      (λfile. resource_as_error FullAccess (Result Bytes Entry) (describe file)))
    (λdone.
      host_pure
        FullAccess
        (Result IOError Entry)
        (match done {
          Err failure ↦ Err IOError Entry (cause_of failure);
          Ok bracket ↦
            match resource_bracket_end (Result Bytes Entry) bracket {
              ResourceReleased described ↦ known_entry described;
              ResourceUnreleased described _ ↦ known_entry described;
              ResourceNoValue _ ↦ Err IOError Entry input_output
            }
        }))

fn known_entry (described : Result Bytes Entry) : Result IOError Entry =
  match described {
    Err _ ↦ Err IOError Entry input_output;
    Ok entry ↦ Ok IOError Entry entry
  }

const input_output : IOError = IOError.Other 5

-- What an open file is, or the reason why that is not known.
proc describe
      (file : Resource ResourceKind.FsHandle)
    : HostIO FullAccess (Result Bytes Entry)
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError FileMetadata)
    (Result Bytes Entry)
    (resourceMetadata FullAccess file)
    (λobserved.
      host_pure
        FullAccess
        (Result Bytes Entry)
        (match observed {
          Ok metadata ↦ Ok Bytes Entry (entry_of metadata);
          Err failure ↦ Err Bytes Entry (resource_reason failure)
        }))

proc with_entry
      (file : Resource ResourceKind.FsHandle)
      (name : Bytes)
      (progress : Progress)
      (go_on : Entry → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result Bytes Entry)
    Progress
    (describe file)
    (λdescribed.
      match described {
        Err why ↦ fail (cannot_examine name why) progress;
        Ok entry ↦ go_on entry
      })

-- Opens a file for `body` and closes it. `unopened` answers for a file that does not open,
-- and the other two for one that does not close: `lost` if the value of `body` is gone.
proc with_file
      (r : Type)
      (cap : Cap FullAccess)
      (path : Bytes)
      (mode : ResourceOpenMode)
      (unopened : IOError → HostIO FullAccess r)
      (lost : Bytes → HostIO FullAccess r)
      (unclosed : Bytes → r → HostIO FullAccess r)
      (body : Resource ResourceKind.FsHandle → HostIO FullAccess r)
    : HostIO FullAccess r
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult r r))
    r
    (withResource
      FullAccess
      r
      r
      cap
      path
      mode
      (λfile. resource_as_error FullAccess r (body file)))
    (λdone.
      match done {
        Err failure ↦ unopened (cause_of failure);
        Ok bracket ↦
          match resource_bracket_end r bracket {
            ResourceReleased value ↦ host_pure FullAccess r value;
            ResourceUnreleased value e ↦ unclosed (resource_reason e) value;
            ResourceNoValue e ↦ lost (resource_reason e)
          }
      })

fn is_errno (number : Int) (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

fn cause_of (failure : FileError) : IOError =
  match failure {
    MkFileError _ _ cause ↦ cause
  }
```

## Names and messages

The name inside a directory is the directory without the slashes at its end, a
slash, and the last component of the source.

```ken
fn inside (directory : Bytes) (name : Bytes) : Bytes = name_below directory name

fn without_final_slashes (path : Bytes) : Bytes =
  list_to_bytes (reverse UInt8 (skip_slashes (backwards path)))

fn backwards (path : Bytes) : List UInt8 = reverse UInt8 (bytes_to_list path)

fn skip_slashes (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        47 ↦ skip_slashes rest;
        _ ↦ octets
      }
  }

-- The directories on the way: each part of a path that ends before a slash. Of `a//b` that is
-- `a` alone.
fn ways_to (path : Bytes) : List Bytes = ways (bytes_to_list path) (Nil UInt8)

-- `before` has the octets so far, the last one first.
fn ways (octets : List UInt8) (before : List UInt8) : List Bytes =
  match octets {
    Nil ↦ Nil Bytes;
    Cons first rest ↦
      match first {
        47 ↦
          match is_name before {
            True ↦
              Cons
                Bytes
                (list_to_bytes (reverse UInt8 before))
                (ways rest (Cons UInt8 first before));
            False ↦ ways rest (Cons UInt8 first before)
          };
        _ ↦ ways rest (Cons UInt8 first before)
      }
  }

fn is_name (before : List UInt8) : Bool =
  match before {
    Nil ↦ False;
    Cons last _ ↦ bool_not (is_slash last)
  }

fn is_slash (octet : UInt8) : Bool = eq_int (uint8_to_int octet) 47

fn ends_in_slash (path : Bytes) : Bool =
  match backwards path {
    Nil ↦ False;
    Cons last _ ↦ is_slash last
  }

fn names_itself (path : Bytes) : Bool =
  match base_name path {
    b"" ↦ True;
    b"." ↦ True;
    b"/" ↦ True;
    _ ↦ False
  }

fn is_empty (name : Bytes) : Bool = eq_int (bytes_length name) 0
```

GNU quotes a name as a shell word, but in the messages about directories in
another way, with `\'` for an apostrophe. A failed write of a `-v` line does not
stop the copies. It is reported at the end.

```ken
-- What has gone, and the line for the copy.
fn copy_line (task : Task) (how : Cleared) : Bytes =
  let line : Bytes =
    arrow_text task.source task.name
  in
    match how {
      WasFree ↦ bytes_concat line b"\n";
      Removed ↦
        bytes_concat
          (around b"removed " (shell_escape_always_bytes task.name) b"\n")
          (bytes_concat line b"\n");
      Renamed backup ↦
        bytes_concat
          line
          (around b" (backup: " (shell_escape_always_bytes (as_shown task backup)) b")\n")
    }

-- The path of the backup with the directory as it was typed.
fn as_shown (task : Task) (backup : Bytes) : Bytes =
  match bytes_deceq_eq task.at task.name {
    True ↦ backup;
    False ↦ inside (dir_name task.name) (base_name backup)
  }

fn arrow_text (source : Bytes) (name : Bytes) : Bytes =
  around (shell_escape_always_bytes source) b" -> " (shell_escape_always_bytes name)

proc announce
      (manner : Manner) (text : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match is_silent manner.says {
    True ↦ host_pure FullAccess Progress progress;
    False ↦ reported progress (put_text FullAccess text progress.report)
  }

-- A line for `--debug` only.
proc explain
      (manner : Manner) (text : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match manner.says {
    Silent ↦ host_pure FullAccess Progress progress;
    EachCopy ↦ host_pure FullAccess Progress progress;
    EachStep ↦ announce manner text progress
  }

fn is_silent (says : Says) : Bool =
  match says {
    Silent ↦ True;
    EachCopy ↦ False;
    EachStep ↦ False
  }

proc fail
      (message : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  reported progress (complain FullAccess tool_name message progress.report)

proc reported
      (progress : Progress) (action : HostIO FullAccess Report)
    : HostIO FullAccess Progress
    visits [Console] =
  host_bind
    FullAccess
    Report
    Progress
    action
    (λreport. host_pure FullAccess Progress {progress | report = report})

fn reason (cause : IOError) : Bytes = bytes_concat b": " (io_error_text cause)

fn because (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat (shell_escape_always_bytes name) (reason cause)

fn cannot_create (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot create regular file " (because name cause)

fn cannot_stat (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot stat " (because name cause)

fn cannot_change (quoted : Bytes) (cause : IOError) : Bytes =
  around b"cannot change permissions of " quoted (reason cause)

fn cannot_examine (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"cannot fstat " (shell_escape_always_bytes name) b": ") why

fn was_replaced (name : Bytes) : Bytes =
  around
    b"skipping file "
    (shell_escape_always_bytes name)
    b", as it was replaced while being copied"

fn error_reading (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"error reading " (shell_escape_always_bytes name) b": ") why

fn error_writing (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (around b"error writing " (shell_escape_always_bytes name) b": ") why

-- A host error has the C library's text. Every other resource failure is the tool's own and has
-- no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

## Exit codes

- **0:** Every file is in place, every directory is there, and each has its mode
  and its owner. That is also so if times could not be set, which gives only a
  message.
- **1:** An option or operand was refused, something was not copied or made or
  did not get its mode or its owner, or standard output refused a `-v` line. The
  rest was done.

These are GNU's codes. `Capability.Process.Report` works them out.

## What another process can change

The tool looks at a name and then acts on it, and another process can change the
name in between. So the tool asks the files that it opened which ones they are.
What remains:

- **Whatever has the name goes** when the old entry is removed or renamed, also
  if it came there a moment before. If that is a directory, the removal fails.
- **A name that is taken again** after the removal is not written to. The tool
  says `File exists`, and the old file is gone.
- **Another file can get the mode, the owner or the times** if another process
  puts it under the name just before they are given, since Ken changes them by
  name. Before the owner and the mode the tool looks whether the name still leads
  to its file. A link that comes there is not followed.
- **A new directory** is changed by name as well. If a link takes its place, the
  link gets the owner, and what it leads to gets the mode.
- **With `-C`** a file can change after it was compared, and stays.

Each of these takes the right to write to the directory of the copy.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, except
where it says otherwise:

- **The number 4294967295** is refused as OWNER and as GROUP. GNU takes it and
  changes nothing, since for Linux it means that the number is to stay.
- **`-s` and `--strip`** are refused by name, and no file is touched. GNU runs the
  program `strip` for them. `--strip-program` is accepted with GNU's warning, since
  without `-s` it does nothing.
- **The source is opened first.** Where GNU has removed or renamed the
  destination and then cannot open the source, this tool has opened it before.
  If the source does not open, nothing changes, and there is no line `removed`
  or `(backup: …)`. If it does, the copy succeeds:
  - `install zero b`, where `zero` may not be read, leaves `b` alone. With GNU
    `b` is gone. A socket cannot be opened either.
  - `install p b` with a pipe `p` leaves `b` alone until somebody writes into `p`.
    With GNU `b` is gone while it waits.
  - `install la la`, where `la` leads to `a`, makes `la` a copy of `a`. GNU
    removes the link and then finds no source.
  - `install d/x ld/x`, where `ld` leads to `d` and `d/x` has a second name,
    makes `d/x` anew. GNU removes `d/x` and then finds no source. With `-b` it
    gives the file its name back.
  - `install -b l a`, where `l` leads to `a~`, copies the text of `a~`, and the
    old `a` is the new `a~`. With GNU the text of `a~` is lost.
- **`-D -t ''`** says `failed to access ''`. GNU does not find the sources then.
- **`--debug`** always says `copy offload: avoided, reflink: no, sparse
  detection: no`, which is true here. GNU has other words for its own ways to
  copy.
- **`--help` and `--version`** print the tool's own texts.
- **The mode of a new directory** is set in a second step, since Ken cannot make
  one with a mode of its choice. If the system refuses that, a message says so,
  the exit is 1, and the directory stays open to its owner only. GNU has made
  the directory with its mode and needs no second step, unless MODE has a
  set-user-ID, set-group-ID or sticky bit.
- **A new directory whose owner is refused** has mode 700. With GNU it has what MODE
  gives to the owner, and the sticky bit: 1700 for `-m 1777`, and 400 for `-m 444`.
  The message and the exit code are the same.
- **A pipe whose reader has gone.** Both make every copy. GNU is then ended by
  SIGPIPE, without a word. `ken` ignores that signal, so the tool reports `write
  error: Broken pipe` and exits 1.
- **A closed standard output** takes every `-v` line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **A name that gets too long** with the suffix of a backup is an error, `File
  name too long`, and nothing changes. GNU cuts a name that would have 255
  octets or more, so that two files can get one backup.
- **A number that is taken.** In a directory that may be searched but not
  listed, GNU does not end if `a.~1~` is there. The tool says `cannot backup
  'd/a': File exists`.
- **Holes in a sparse file** are written as zeros. The contents are equal, and
  only the space on the disk differs. No row has this.

## Speed

One run each with an optimized build of `ken`, on a busy machine. The time is
processor time, and about 1.6 s of each run is checking the program. No run took
more than 104 MiB of memory.

| Command | Time |
|---|---|
| a file of 1 octet | 1.8 s |
| a file of 1 MiB | 8.0 s |
| a file of 4 MiB | 27.4 s |
| `-C` with a file of 1 MiB that is right already | 27.2 s |
| 2,000 files of about 18 octets into an empty directory | 47.8 s |
| the same, over files of the same names | 54.3 s |
| `-b` for 500 of them | 30.5 s |
| `-d` for 1,000 directories below one | 7.5 s |

Nearly all of the time for a large file is the interpreter's cost for each
octet. With `-C` the two texts are compared octet by octet, so leaving a file
alone costs more than copying it again.

The files that a run has made are kept in a table that is searched by their
inode numbers. With a plain list the time would grow with the square of their
number.

## Authoring findings

- **No file can be created with a mode of the program's choice**, only as a
  private one, and no open file can be given a mode, an owner or times. For
  `install` the first is just right. The second is why another file can get the
  mode, [as said above](#what-another-process-can-change).
- **A name cannot be given only if it is free.** `rename_file` replaces what is
  there, so a backup with a number looks at the name first.
- **The reader of the options loses the settings** when an argument is wrong. So
  the warnings before that argument need a second reading.
- **The native build.** `ken native-build` refuses this page after some eleven
  minutes with `compile-time response specialization is infeasible`, since `a K
  capture has no closed static source coordinate`. The tool runs in the
  interpreter and makes no native claim.
- **`ken fmt` puts a whole record on one line**, so two of them here are wider
  than 100 columns.
- **Copied code.** `look`, `follow` and what stands around them follow
  `examples/cp`, as do `real_place` and the messages. The modes, the names of
  backups, the options and the report come from the catalog.
