# `cp`: copy files and directory trees

`cp` copies each SOURCE to DEST, or into DEST when that is a directory, as GNU
`cp` 9.7 does with `LC_ALL=C`. Run it from the directory that holds the files:

```sh
ken run examples/cp/cp.ken.md -- [OPTION]... SOURCE DEST
ken run examples/cp/cp.ken.md -- [OPTION]... SOURCE... DIRECTORY
ken run examples/cp/cp.ken.md -- [OPTION]... -t DIRECTORY SOURCE...
```

| Option | Effect |
|---|---|
| `-a`, `--archive` | `-dR --preserve=all`: a copy that is like its source in all that Ken can set |
| `-r`, `-R`, `--recursive` | copy directories and all that is in them |
| `-P`, `--no-dereference` | copy a link as a link; this is usual with `-r` |
| `-L`, `--dereference` | copy what a link leads to |
| `-H` | the same, but only for a SOURCE and not for links in a directory |
| `-d` | `-P --preserve=links` |
| `-p` | `--preserve=mode,ownership,timestamps` |
| `--preserve[=LIST]` | keep these attributes, or those of `-p` |
| `--no-preserve=LIST` | do not keep these |
| `-l`, `--link` | make hard links in the place of copies |
| `-s`, `--symbolic-link` | make symbolic links in the place of copies |
| `-f`, `--force` | replace a file that cannot be opened for writing |
| `--remove-destination` | replace every file that is there, and do not write into it |
| `-i`, `--interactive` | ask before a file goes |
| `-n`, `--no-clobber` | leave an existing file alone, without a message |
| `-u`, `--update[=WHICH]` | which files may go: `older` (without a word), `all`, `none`, or `none-fail` with a message for each |
| `-b`, `--backup[=HOW]` | rename the file that is there, so that its text stays |
| `-S`, `--suffix=SUFFIX` | the same, with this suffix in the place of `~` |
| `-v`, `--verbose` | print a line for each file and directory |
| `--debug` | the same, and how the contents were copied |
| `-T`, `--no-target-directory` | take DEST as a name even if it is a directory |
| `-t`, `--target-directory=DIR` | copy every SOURCE into DIR |
| `--parents` | put the whole path of each SOURCE after DIRECTORY |
| `--strip-trailing-slashes` | drop the slashes at the end of each SOURCE that is copied into a directory |
| `-x`, `--one-file-system` | do not enter a directory of another file system |
| `--attributes-only` | copy no contents |
| `--copy-contents` | with `-r`, copy what [a pipe or a device](#pipes-and-devices) gives |
| `--keep-directory-symlink` | together with `--copy-contents` and without `--remove-destination`, fill the directory that a link in the way leads to |
| `--sparse=WHEN` | accepted, and [does nothing](#divergences-from-gnu) |
| `--reflink[=WHEN]` | `always`, or no word, [fails](#divergences-from-gnu); `auto` and `never` copy |
| `-Z`, `--context[=CTX]` | nothing, as on a system without SELinux |
| `--help`, `--version` | print a text about the tool |

A LIST has names with commas between them: `mode`, `timestamps`, `ownership`,
`links`, `context`, `xattr` and `all`. HOW is `none`, `simple`, `numbered`, or
`existing` for a number if the file has a backup with a number already.
`VERSION_CONTROL` and `SIMPLE_BACKUP_SUFFIX` can hold HOW and SUFFIX. What Ken
cannot do is under [Divergences](#divergences-from-gnu).

Three things must not happen, and most of this program is about them. A copy must
not [empty its own source](#a-file-that-exists), whichever way the two names lead
to one file. The copy must not [be open to more people than the
source](#a-new-file), not even while it is being written. And where one file
[takes the place](#in-the-place-of-a-file) of another, a copy that fails must not
cost the old one.

## Contents

1. [The data](#the-data)
2. [The entry point](#the-entry-point)
3. [Options and operands](#options-and-operands)
4. [Long options](#long-options)
5. [What to keep](#what-to-keep)
6. [Words after an option](#words-after-an-option)
7. [Where the sources go](#where-the-sources-go)
8. [One source](#one-source)
9. [From an open directory](#from-an-open-directory)
10. [A backup of the source itself](#a-backup-of-the-source-itself)
11. [The directories on the way](#the-directories-on-the-way)
12. [What a path names](#what-a-path-names)
13. [What stands in the way](#what-stands-in-the-way)
14. [The question](#the-question)
15. [Backups](#backups)
16. [A file](#a-file)
17. [In the place of a file](#in-the-place-of-a-file)
18. [Links](#links)
19. [Two names of one file](#two-names-of-one-file)
20. [A new file](#a-new-file)
21. [Modes](#modes)
22. [The owner](#the-owner)
23. [Times](#times)
24. [A file that exists](#a-file-that-exists)
25. [Pipes and devices](#pipes-and-devices)
26. [The octets](#the-octets)
27. [A directory](#a-directory)
28. [A directory in itself](#a-directory-in-itself)
29. [Reading a directory](#reading-a-directory)
30. [Names](#names)
31. [Output and messages](#output-and-messages)
32. [Exit codes](#exit-codes)
33. [What another process can change](#what-another-process-can-change)
34. [Divergences from GNU](#divergences-from-gnu)
35. [Speed](#speed)
36. [Authoring findings](#authoring-findings)

## The data

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`: it
reads and writes wherever its user may, and follows symbolic links.
`RootExecution Allow` lets root run it.

These records go through the whole program. They stand first because in Ken nothing
above a `record` can use what comes below it.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Algorithm.Sorting.MergeSort (merge_sort)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (FS,
    change_entry_mode,
    change_entry_owner,
    change_mode,
    change_owner,
    create_directory,
    create_hard_link,
    create_private_directory,
    create_symbolic_link,
    file_metadata,
    read_link,
    remove_file,
    rename_file,
    set_entry_times,
    set_times,
    withDirectory)

import Capability.Filesystem.TreeWalk
  (MkPlace, Place, asked_inside, at_folder, name_below, names_what_is_there)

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

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit
  (host_bind, host_clock, host_console, host_entropy, host_fs, host_pure)

import Capability.Process.Word (MkWord, Word, by_word)

import Capability.System.Accounts (this_process)

import Capability.System.Buffer (BufferHandle)

import Capability.System.Entropy (random_bytes)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    io_error_errno,
    io_error_text,
    resource_io_error,
    write_error_text)

import Capability.System.Host (identity_effective_user)

import Capability.System.IO
  (CopiedToEnd,
    CopyEnd,
    DirectoryExceeded,
    DirectoryListed,
    DirectoryListing,
    DirectoryUnreadable,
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
    Again,
    Done,
    copyToEnd,
    loop_doublings,
    readDirectoryEntries,
    readRange,
    readStdinUpTo,
    repeat_turns,
    setLength,
    writeAll)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    resourceMetadata,
    withBuffer,
    withResource)

import Capability.Time.Monotonic (monotonic_now, sleep_until)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, list_append, map, reverse)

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
    metadata_owner)

import Data.Filesystem.ModeText (mode_bits_from_int, mode_octal, mode_symbolic)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)
```

What the options ask for, and what the arguments hold:

```ken
-- Which lines are printed: -v and --debug.
data Says = Silent | EachCopy | EachStep

-- Which links are the way to what is copied. The others are copied themselves.
data Followed = NoLinks | OperandLinks | AllLinks

-- The mode of a copy: that of the source less the mask, exactly that of the
-- source, or that of any new file.
data ModeRule = MaskedMode | SameMode | FreshMode

-- Whether directories are copied, what -L, -H or -P said last, -l, -s and -x.
record What {
  recursive : Bool, followed : Option Followed, hard : Bool, symbolic : Bool, near : Bool
}

-- What --preserve asks for.
record Kept {
  mode : ModeRule, owner : Bool, times : Bool, links : Bool, context : Bool
}

-- What -i and -n said last.
data Consent = Given | Asked | Denied

-- Which files --update lets go.
data Update = AnyFile | NoFile | NoFileLoudly | OlderFile

-- What to do about a file that is there: -f, --remove-destination, -i and -n, --update
-- and -b.
record Existing {
  forced : Bool, removed : Bool, consent : Consent, update : Update, backup : Backup
}

-- How DEST gives the name of a copy: -T, --parents and --strip-trailing-slashes.
record Naming {
  exact : Bool, parents : Bool, bare : Bool
}

-- --attributes-only, --reflink, whether --sparse leaves the choice to the tool,
-- --copy-contents and --keep-directory-symlink.
record Contents {
  omitted : Bool, cloned : Bool, sparse : Bool, special : Bool, through : Bool
}

record Manner {
  what :
    What, kept : Kept, existing : Existing, naming : Naming, contents : Contents, says : Says
}

-- What -b, --backup and -S asked for. It is settled when all options are read.
record Saving {
  wanted : Bool, control : Option Bytes, suffix : Option Bytes
}

-- What was asked for, DIR, and the operands and the warnings, both newest first.
record Settings {
  manner :
    Manner, saving : Saving, into : Option Bytes, operands : List Bytes, notes : List Bytes
}
```

What an entry of the file system is, and what there is to do with one:

```ken
data Kind = Regular | Directory | Link | Special

data Identity = MkIdentity Int Int (Option Int)

record Entry {
  kind : Kind, identity : Identity, metadata : FileMetadata
}

-- An operand, or an entry below one: the operand, the name of its copy, which
-- directory that is, and the directories of the source on the way down.
data Tree = AsOperand | Below Bytes Bytes Identity (List Identity)

-- Where an entry is: what to ask the host for, and its path from the working directory.
-- Below an open directory the two differ.
record Spot {
  place : Place FullAccess, whole : Bytes
}

-- Whether the copy is made by its name from the open directory, or by its path from the
-- working directory. `Opening` is a copy that has the name DEST itself: if it is a
-- directory, it is opened, and all below it is made from there.
data Side = Inside | Outside | Opening

-- What is to be copied: where it was found, its name, what it is, the name of the
-- copy, where that is made and how, whether this run has just made the directory that it goes
-- into, whether it is written through a link that is there, and the backup of what was there.
-- Messages have `source` and `name`, and the operations take `from` and `at`.
record Task {
  tree :
    Tree, source : Bytes, entry : Entry, name : Bytes, from : Spot, at : Spot, side : Side, fresh : Bool, linked : Bool, aside : Option
    OldName
}
```

What the copies need, and what they leave:

```ken
-- What came of one copy: whether it took the place of a file, whether it is whole, the
-- message for a failure, and whether nothing was done yet since nobody reads the pipe.
record Outcome {
  replaced : Bool, whole : Bool, problem : Option Bytes, unread : Bool
}

-- What has the name of a copy, what that leads to, and whether the copy would go there.
record Standing {
  itself : Entry, behind : Entry, linked : Bool
}

-- The path of the working directory, a name for a copy that is not in its place yet, the
-- target directory as it was named, and its path without links.
record Site {
  working : Bytes, spare : Bytes, named : Bytes, place : Bytes
}

-- What every copy needs. `cap` is the capability of the program, and `inner` the one at the
-- target directory while that is open. `by_root` says that root runs the tool.
record Tools {
  cap :
    Cap FullAccess, inner : Option
      (Cap FullAccess), site : Site, manner : Manner, chunk : BufferHandle, limit : Nat, by_root : Bool
}

-- Where a source went, which file it is, how it was named, and whether it is a
-- directory.
data Taken = MkTaken Bytes Identity Bytes Bool

-- The name of a copy, and whether it is a symbolic link.
data Written = MkWritten Bytes Bool

-- An earlier copy: its name, where it is and how it was made.
data Copied = MkCopied Bytes Spot Side

data Shelf = NoCopies | Shelved Identity Copied Shelf Shelf

-- What was done so far. `taken` has the sources, and `written` what they were
-- copied to. `copies` has the files that another name may turn up for.
record Progress {
  failed : Bool, output : LostOutput, taken : List Taken, written : List Written, copies : Shelf
}
```

## The entry point

If `POSIXLY_CORRECT` is in the environment, even empty, the first operand ends the
options.

What the options leave to say comes in GNU's order: first the warnings, then a
wrong option or the text of `--help`, and then choices that exclude each other or
cannot be met.

```ken
proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy, System, Clock] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env working ↦
          match read_options
            (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
            no_settings argv {
            MkReading settings ending ↦
              host_bind
                FullAccess
                Unit
                ExitCode
                (say_warnings (reverse Bytes settings.notes))
                (λ_.
                  match ending {
                    Some reason ↦ finish_early reason;
                    None ↦
                      match settled env settings {
                        Err reason ↦ finish_early reason;
                        Ok manner ↦
                          host_bind
                            FullAccess
                            Bool
                            ExitCode
                            is_run_by_root
                            (λby_root.
                              cp_settled cap working by_root {settings | manner = manner})
                      }
                  })
          }
      }
  }

-- If the system does not say who runs the tool, it is a user.
proc is_run_by_root : HostIO FullAccess Bool visits [System] =
  host_bind
    FullAccess
    (Result Bytes ProcessIdentity)
    Bool
    (this_process FullAccess)
    (λanswer.
      host_pure
        FullAccess
        Bool
        (match answer {
          Err _ ↦ False;
          Ok process ↦ eq_int (identity_effective_user process) 0
        }))

proc say_warnings (warnings : List Bytes) : HostIO FullAccess Unit visits [Console] =
  match warnings {
    Nil ↦ host_pure FullAccess Unit MkUnit;
    Cons first rest ↦
      host_bind FullAccess (Result IOError Unit) Unit (report first) (λ_. say_warnings rest)
  }

proc finish_early (ending : Ending) : HostIO FullAccess ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λsent.
          match write_error_text (after_write sent NoneLost) {
            None ↦ host_pure FullAccess ExitCode ExitCode.Success;
            Some problem ↦ complain problem
          })
  }

-- What is asked for, unless something rules it out.
fn settled (env : List (Prod Bytes Bytes)) (settings : Settings) : Result Ending Manner =
  match exclusion settings {
    Some problem ↦ Err Ending Manner (Refusal (misuse problem));
    None ↦
      match with_backups env settings.saving settings.manner {
        Err ending ↦ Err Ending Manner ending;
        Ok manner ↦
          match manner.kept.context {
            False ↦ Ok Ending Manner manner;
            True ↦
              Err
                Ending
                Manner
                (Refusal b"cannot preserve security context without an SELinux-enabled kernel")
          }
      }
  }

fn exclusion (settings : Settings) : Option Bytes =
  let manner : Manner =
    settings.manner
  in
    match bool_and manner.what.hard manner.what.symbolic {
      True ↦ Some Bytes b"cannot make both hard and symbolic links";
      False ↦
        match bool_and settings.saving.wanted (leaves_all manner.existing) {
          True ↦ Some Bytes b"--backup is mutually exclusive with -n or --update=none-fail";
          False ↦
            match bool_and manner.contents.cloned (bool_not manner.contents.sparse) {
              True ↦ Some Bytes b"--reflink can be used only with --sparse=auto";
              False ↦ None Bytes
            }
        }
    }

-- Whether no file that is there may go.
fn leaves_all (existing : Existing) : Bool =
  match existing.consent {
    Denied ↦ True;
    Asked ↦ updates_none existing.update;
    Given ↦ updates_none existing.update
  }

fn updates_none (update : Update) : Bool =
  match update {
    AnyFile ↦ False;
    NoFile ↦ True;
    NoFileLoudly ↦ True;
    OlderFile ↦ False
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-t` takes
the rest of its cluster or the next argument.

An option is a function that changes the `Manner`, so the later one of two
counts, and `-a` is the sum of others. `-i` and `-n` undo each other. `--update` is
apart from both: after `-n` it makes no difference, wherever it stands.

```ken
const files : What =
  {recursive = False, followed = None Followed, hard = False, symbolic = False, near = False}

const unkept : Kept =
  {mode = MaskedMode, owner = False, times = False, links = False, context = False}

const usual : Existing =
  {forced = False, removed = False, consent = Given, update = AnyFile, backup = NoBackup}

const plain : Naming = {exact = False, parents = False, bare = False}

const whole : Contents =
  {omitted = False, cloned = False, sparse = True, special = False, through = False}

const plain_manner : Manner =
  {what = files, kept = unkept, existing = usual, naming = plain, contents = whole, says = Silent}

const no_saving : Saving = {wanted = False, control = None Bytes, suffix = None Bytes}

const no_settings : Settings =
  {manner = plain_manner, saving = no_saving, into = None
  Bytes, operands = empty, notes = empty}

const empty : List Bytes = Nil Bytes

fn with_what (change : What → What) (manner : Manner) : Manner =
  {manner | what = change manner.what}

fn with_kept (change : Kept → Kept) (manner : Manner) : Manner =
  {manner | kept = change manner.kept}

fn with_existing (change : Existing → Existing) (manner : Manner) : Manner =
  {manner | existing = change manner.existing}

fn with_naming (change : Naming → Naming) (manner : Manner) : Manner =
  {manner | naming = change manner.naming}

fn with_contents (change : Contents → Contents) (manner : Manner) : Manner =
  {manner | contents = change manner.contents}

fn recursively (manner : Manner) : Manner = with_what (λwhat. {what | recursive = True}) manner

fn following (which : Followed) (manner : Manner) : Manner =
  with_what (λwhat. {what | followed = Some Followed which}) manner

fn with_hard_links (manner : Manner) : Manner = with_what (λwhat. {what | hard = True}) manner

fn with_symbolic_links (manner : Manner) : Manner =
  with_what (λwhat. {what | symbolic = True}) manner

fn staying_near (manner : Manner) : Manner = with_what (λwhat. {what | near = True}) manner

fn forcing (manner : Manner) : Manner =
  with_existing (λexisting. {existing | forced = True}) manner

fn removing (manner : Manner) : Manner =
  with_existing (λexisting. {existing | removed = True}) manner

fn consenting (consent : Consent) (manner : Manner) : Manner =
  with_existing (λexisting. {existing | consent = consent}) manner

fn updating (update : Update) (manner : Manner) : Manner =
  with_existing (λexisting. {existing | update = update}) manner

fn exactly (manner : Manner) : Manner = with_naming (λnaming. {naming | exact = True}) manner

fn with_parents (manner : Manner) : Manner =
  with_naming (λnaming. {naming | parents = True}) manner

fn barely (manner : Manner) : Manner = with_naming (λnaming. {naming | bare = True}) manner

fn without_contents (manner : Manner) : Manner =
  with_contents (λcontents. {contents | omitted = True}) manner

fn with_special (manner : Manner) : Manner =
  with_contents (λcontents. {contents | special = True}) manner

fn through_links (manner : Manner) : Manner =
  with_contents (λcontents. {contents | through = True}) manner

fn cloning (cloned : Bool) (manner : Manner) : Manner =
  with_contents (λcontents. {contents | cloned = cloned}) manner

fn sparsely (sparse : Bool) (manner : Manner) : Manner =
  with_contents (λcontents. {contents | sparse = sparse}) manner

-- `--debug` says all that `-v` does.
fn verbosely (manner : Manner) : Manner =
  match manner.says {
    Silent ↦ ({manner | says = EachCopy} : Manner);
    EachCopy ↦ manner;
    EachStep ↦ manner
  }

fn explaining (manner : Manner) : Manner = {manner | says = EachStep}

fn preserving_links (manner : Manner) : Manner = keep_links True (following NoLinks manner)

fn preserving (manner : Manner) : Manner =
  keep_mode True (keep_owner True (keep_times True manner))

fn archiving (manner : Manner) : Manner = recursively (following NoLinks (keep_all True manner))

fn unchanged (manner : Manner) : Manner = manner

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

-- What was read, also if the options ended the run.
data Reading = MkReading Settings (Option Ending)

-- What one argument leaves: settings to go on with, a wait for a value with the
-- message for a missing one, or the end of the run.
data Step =
  Continue Settings
  | Wants Settings (Bytes → Result Ending Settings) Bytes
  | Stop Settings Ending

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Reading =
  match argv {
    Nil ↦ MkReading seen (None Ending);
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ MkReading (with_operands seen argv) (None Ending);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ MkReading (with_operands seen rest) (None Ending);
        ShortOptions letters ↦ read_step posix (read_letters seen letters) rest;
        LongOption name ↦ read_step posix (read_long seen first (split_value name)) rest
      }
  }

fn read_step (posix : Bool) (step : Step) (rest : List Bytes) : Reading =
  match step {
    Stop settings ending ↦ MkReading settings (Some Ending ending);
    Continue settings ↦ read_options posix settings rest;
    Wants settings take missing ↦
      match rest {
        Nil ↦ MkReading settings (Some Ending (Refusal missing));
        Cons value more ↦
          match take value {
            Err ending ↦ MkReading settings (Some Ending ending);
            Ok changed ↦ read_options posix changed more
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

data Letter =
  Changes (Manner → Manner)
  | WantsBackup
  | Takes (Settings → Bytes → Result Ending Settings)
  | Unknown

fn letter_meaning (letter : UInt8) : Letter =
  match letter {
    72 ↦ Changes (following OperandLinks);
    76 ↦ Changes (following AllLinks);
    80 ↦ Changes (following NoLinks);
    82 ↦ Changes recursively;
    83 ↦ Takes with_suffix;
    84 ↦ Changes exactly;
    90 ↦ Changes unchanged;
    97 ↦ Changes archiving;
    98 ↦ WantsBackup;
    100 ↦ Changes preserving_links;
    102 ↦ Changes forcing;
    105 ↦ Changes (consenting Asked);
    108 ↦ Changes with_hard_links;
    110 ↦ Changes (consenting Denied);
    112 ↦ Changes preserving;
    114 ↦ Changes recursively;
    115 ↦ Changes with_symbolic_links;
    116 ↦ Takes with_directory;
    117 ↦ Changes (updating OlderFile);
    118 ↦ Changes verbosely;
    120 ↦ Changes staying_near;
    _ ↦ Unknown
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      let name : Bytes =
        list_to_bytes (Cons UInt8 letter (Nil UInt8))
      in
        match letter_meaning letter {
          Changes change ↦ read_letters {seen | manner = change seen.manner} more;
          WantsBackup ↦ read_letters (with_backup seen) more;
          Unknown ↦ Stop seen (Refusal (misuse (around b"invalid option -- '" name b"'")));
          Takes take ↦
            match more {
              Nil ↦
                Wants
                  seen
                  (take seen)
                  (misuse (around b"option requires an argument -- '" name b"'"));
              Cons _ _ ↦ continued seen (take seen (list_to_bytes more))
            }
        }
  }

fn continued (seen : Settings) (settings : Result Ending Settings) : Step =
  match settings {
    Err ending ↦ Stop seen ending;
    Ok changed ↦ Continue changed
  }

fn with_directory (seen : Settings) (directory : Bytes) : Result Ending Settings =
  match seen.into {
    Some _ ↦ Err Ending Settings (Refusal b"multiple target directories specified");
    None ↦ Ok Ending Settings {seen | into = Some Bytes directory}
  }

fn with_backup (seen : Settings) : Settings =
  with_saving (λsaving. {saving | wanted = True}) seen

fn with_control (seen : Settings) (control : Option Bytes) : Result Ending Settings =
  Ok
    Ending
    Settings
    (match control {
      None ↦ with_backup seen;
      Some _ ↦ with_saving (λsaving. {saving | control = control}) (with_backup seen)
    })

-- `-S` alone asks for backups too.
fn with_suffix (seen : Settings) (suffix : Bytes) : Result Ending Settings =
  Ok
    Ending
    Settings
    (with_saving (λsaving. {saving | suffix = Some Bytes suffix}) (with_backup seen))

fn with_saving (change : Saving → Saving) (seen : Settings) : Settings =
  {seen | saving = change seen.saving}

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  {seen | operands = Cons Bytes operand seen.operands}

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn misuse (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'cp --help' for more information."
```

What the options did not say follows from the others. With `-r` a link is
copied, but `-l` follows it all the same, so that the new name is one of a file.

```ken
fn followed_links (manner : Manner) : Followed =
  match manner.what.followed {
    Some which ↦ which;
    None ↦
      match bool_and manner.what.recursive (bool_not manner.what.hard) {
        True ↦ NoLinks;
        False ↦ AllLinks
      }
  }

fn follows (manner : Manner) (tree : Tree) : Bool =
  match followed_links manner {
    NoLinks ↦ False;
    AllLinks ↦ True;
    OperandLinks ↦
      match tree {
        AsOperand ↦ True;
        Below _ _ _ _ ↦ False
      }
  }
```

## Long options

A long option may be shortened to any prefix that fits one name only, so `--rec`
is `--recursive`. The table has every name that GNU knows, in the order in which
GNU lists them when a prefix is ambiguous. So a prefix never means something here
that it does not mean to GNU.

```ken
-- A value must follow, or may.
data LongKind =
  LongSwitch (Manner → Manner)
  | LongTakes (Settings → Bytes → Result Ending Settings)
  | LongMayTake (Settings → Option Bytes → Result Ending Settings)
  | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--archive" (LongSwitch archiving))
    (Cons LongName (MkLongName b"--attributes-only" (LongSwitch without_contents))
    (Cons LongName (MkLongName b"--backup" (LongMayTake with_control))
    (Cons LongName (MkLongName b"--copy-contents" (LongSwitch with_special))
    (Cons LongName (MkLongName b"--debug" (LongSwitch explaining))
    (Cons LongName (MkLongName b"--dereference" (LongSwitch (following AllLinks)))
    (Cons LongName (MkLongName b"--force" (LongSwitch forcing))
    (Cons LongName (MkLongName b"--interactive" (LongSwitch (consenting Asked)))
    (Cons LongName (MkLongName b"--keep-directory-symlink" (LongSwitch through_links))
    (Cons LongName (MkLongName b"--link" (LongSwitch with_hard_links))
    (Cons LongName (MkLongName b"--no-clobber" (LongSwitch (consenting Denied)))
    (Cons LongName (MkLongName b"--no-dereference" (LongSwitch (following NoLinks)))
    (Cons
      LongName
      (MkLongName b"--no-preserve" (LongTakes (with_attributes False b"--no-preserve")))
    (Cons LongName (MkLongName b"--no-target-directory" (LongSwitch exactly))
    (Cons LongName (MkLongName b"--one-file-system" (LongSwitch staying_near))
    (Cons LongName (MkLongName b"--parents" (LongSwitch with_parents))
    (Cons LongName (MkLongName b"--preserve" (LongMayTake with_preserved))
    (Cons LongName (MkLongName b"--recursive" (LongSwitch recursively))
    (Cons LongName (MkLongName b"--remove-destination" (LongSwitch removing))
    (Cons LongName (MkLongName b"--reflink" (LongMayTake with_reflink))
    (Cons LongName (MkLongName b"--sparse" (LongTakes with_sparse))
    (Cons LongName (MkLongName b"--strip-trailing-slashes" (LongSwitch barely))
    (Cons LongName (MkLongName b"--suffix" (LongTakes with_suffix))
    (Cons LongName (MkLongName b"--symbolic-link" (LongSwitch with_symbolic_links))
    (Cons LongName (MkLongName b"--target-directory" (LongTakes with_directory))
    (Cons LongName (MkLongName b"--update" (LongMayTake with_update))
    (Cons LongName (MkLongName b"--verbose" (LongSwitch verbosely))
    (Cons LongName (MkLongName b"--context" (LongMayTake with_context))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"cp (Ken examples)\n"))
    (Nil LongName))))))))))))))))))))))))))))))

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
        Nil ↦ Stop seen (Refusal (misuse (around b"unrecognized option '" argument b"'")));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Stop
                seen
                (Refusal
                  (misuse
                    (bytes_concat
                      (around b"option '" argument b"' is ambiguous; possibilities:")
                      (possibilities (Cons LongName only more)))))
          }
      }
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ starts_with start name
  }

fn starts_with (start : Bytes) (text : Bytes) : Bool =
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
        LongText text ↦ without_value seen name value (Stop seen (OwnText text));
        LongSwitch change ↦
          without_value seen name value (Continue {seen | manner = change seen.manner});
        LongTakes take ↦ with_value seen name value (take seen);
        LongMayTake take ↦ continued seen (take seen value)
      }
  }

fn with_preserved (seen : Settings) (names : Option Bytes) : Result Ending Settings =
  match names {
    None ↦ Ok Ending Settings {seen | manner = preserving seen.manner};
    Some given ↦ with_attributes True b"--preserve" seen given
  }

fn with_context (seen : Settings) (context : Option Bytes) : Result Ending Settings =
  let warning : Bytes =
    b"warning: ignoring --context; it requires an SELinux-enabled kernel"
  in
    match context {
      None ↦ Ok Ending Settings seen;
      Some _ ↦ Ok Ending Settings {seen | notes = Cons Bytes warning seen.notes}
    }

fn without_value (seen : Settings) (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦
      Stop seen (Refusal (misuse (around b"option '" name b"' doesn't allow an argument")))
  }

fn with_value
      (seen : Settings)
      (name : Bytes)
      (value : Option Bytes)
      (take : Bytes → Result Ending Settings)
    : Step =
  match value {
    None ↦ Wants seen take (misuse (around b"option '" name b"' requires an argument"));
    Some given ↦ continued seen (take given)
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: cp [OPTION]... SOURCE DEST\n"
    (Cons Bytes b"       cp [OPTION]... SOURCE... DIRECTORY\n"
    (Cons Bytes b"       cp [OPTION]... -t DIRECTORY SOURCE...\n"
    (Cons Bytes b"Copy SOURCE to DEST, or each SOURCE into DIRECTORY.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -a, --archive               same as -dR --preserve=all\n"
    (Cons Bytes b"  -r, -R, --recursive         copy directories and what is in them\n"
    (Cons Bytes b"  -P, --no-dereference        copy a link as a link (usual with -r)\n"
    (Cons Bytes b"  -L, --dereference           copy what a link leads to\n"
    (Cons Bytes b"  -H                          the same, only for a link given as SOURCE\n"
    (Cons Bytes b"  -d                          same as -P --preserve=links\n"
    (Cons Bytes b"  -p                          same as --preserve=mode,ownership,timestamps\n"
    (Cons Bytes b"      --preserve[=LIST]       keep these attributes, or those of -p\n"
    (Cons Bytes b"      --no-preserve=LIST      do not keep these attributes\n"
    (Cons Bytes b"  -l, --link                  make hard links in the place of copies\n"
    (Cons Bytes b"  -s, --symbolic-link         make symbolic links in the place of copies\n"
    (Cons Bytes b"  -f, --force                 replace a file that does not open for writing\n"
    (Cons Bytes b"      --remove-destination    replace every file that is there\n"
    (Cons Bytes b"  -i, --interactive           ask before a file is replaced\n"
    (Cons Bytes b"  -n, --no-clobber            leave an existing file alone\n"
    (Cons Bytes b"  -u                          same as --update\n"
    (Cons
      Bytes
      b"      --update[=WHICH]        replace these files: older (the default), all,\n"
    (Cons Bytes b"                                none, or none-fail with a message for each\n"
    (Cons Bytes b"  -b                          same as --backup\n"
    (Cons
      Bytes
      b"      --backup[=HOW]          rename the file that is there, so that it stays\n"
    (Cons Bytes b"  -S, --suffix=SUFFIX         put SUFFIX after the name of a backup, not ~\n"
    (Cons Bytes b"  -v, --verbose               print each copy\n"
    (Cons Bytes b"      --debug                 the same, and how the contents were copied\n"
    (Cons Bytes b"  -T, --no-target-directory   take DEST as a name, never as a directory\n"
    (Cons Bytes b"  -t, --target-directory=DIR  copy every SOURCE into DIR\n"
    (Cons
      Bytes
      b"      --parents               name each copy with the whole path of its SOURCE\n"
    (Cons Bytes b"      --strip-trailing-slashes  drop the slashes at the end of each SOURCE\n"
    (Cons
      Bytes
      b"  -x, --one-file-system       do not enter directories of other file systems\n"
    (Cons Bytes b"      --attributes-only       leave the contents out\n"
    (Cons Bytes b"      --copy-contents         with -r, copy what a pipe or a device gives\n"
    (Cons
      Bytes
      b"      --keep-directory-symlink  with --copy-contents, fill the directory that\n"
    (Cons Bytes b"                                a link in the way leads to; not with\n"
    (Cons Bytes b"                                --remove-destination\n"
    (Cons Bytes b"      --sparse=WHEN           accepted, and does nothing\n"
    (Cons Bytes b"      --reflink[=WHEN]        always (the default): fail, since Ken cannot\n"
    (Cons
      Bytes
      b"                                share the blocks of a file; auto, never: copy\n"
    (Cons Bytes b"  -Z, --context[=CTX]         accepted, and does nothing\n"
    (Cons Bytes b"      --help                  print this text\n"
    (Cons Bytes b"      --version               print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"LIST has names from mode, timestamps, ownership, links, context, xattr\n"
    (Cons Bytes b"and all, with commas between them.\n"
    (Cons Bytes b"HOW is none, simple, numbered, or existing for a number if the file has a\n"
    (Cons
      Bytes
      b"numbered backup already. VERSION_CONTROL and SIMPLE_BACKUP_SUFFIX can hold HOW\n"
    (Cons Bytes b"and SUFFIX.\n"
    (Nil Bytes)))))))))))))))))))))))))))))))))))))))))))))))))))
```

## What to keep

`--preserve` and `--no-preserve` take the same names and work from left to right.
A name may be shortened. `all` leaves `context` out: with it GNU keeps a security
context if it can, and only `context` itself asks for one. Extended attributes
(`xattr`) cannot be kept, and that is [a divergence](#divergences-from-gnu).

Without `mode`, a new file has the permissions of its source less the mask. That
is not the same as `--no-preserve=mode`, with which it has those of any new file. A
new directory keeps the sticky bit in both cases.

```ken
fn keep_mode (asked : Bool) (manner : Manner) : Manner =
  let rule : ModeRule =
    match asked {
      True ↦ SameMode;
      False ↦ FreshMode
    }
  in
    with_kept (λkept. {kept | mode = rule}) manner

fn keep_owner (asked : Bool) (manner : Manner) : Manner =
  with_kept (λkept. {kept | owner = asked}) manner

fn keep_times (asked : Bool) (manner : Manner) : Manner =
  with_kept (λkept. {kept | times = asked}) manner

fn keep_links (asked : Bool) (manner : Manner) : Manner =
  with_kept (λkept. {kept | links = asked}) manner

fn keep_context (asked : Bool) (manner : Manner) : Manner =
  with_kept (λkept. {kept | context = asked}) manner

fn keep_all (kept : Bool) (manner : Manner) : Manner =
  keep_mode kept (keep_owner kept (keep_times kept (keep_links kept manner)))

fn attributes (kept : Bool) : List (Word Change) =
  Cons (Word Change) (MkWord Change b"mode" (None Bytes) (keep_mode kept))
  (Cons (Word Change) (MkWord Change b"timestamps" (None Bytes) (keep_times kept))
  (Cons (Word Change) (MkWord Change b"ownership" (None Bytes) (keep_owner kept))
  (Cons (Word Change) (MkWord Change b"links" (None Bytes) (keep_links kept))
  (Cons (Word Change) (MkWord Change b"context" (None Bytes) (keep_context kept))
  (Cons (Word Change) (MkWord Change b"xattr" (None Bytes) unchanged)
  (Cons (Word Change) (MkWord Change b"all" (None Bytes) (keep_all kept))
  (Nil (Word Change))))))))

fn with_attributes
      (kept : Bool) (option : Bytes) (seen : Settings) (names : Bytes)
    : Result Ending Settings =
  match keep_named kept option (comma_parts (Nil UInt8) (bytes_to_list names)) seen.manner {
    Err ending ↦ Err Ending Settings ending;
    Ok manner ↦ Ok Ending Settings {seen | manner = manner}
  }

fn keep_named
      (kept : Bool) (option : Bytes) (names : List Bytes) (manner : Manner)
    : Result Ending Manner =
  match names {
    Nil ↦ Ok Ending Manner manner;
    Cons first rest ↦
      match changed_by (attributes kept) option first manner {
        Err ending ↦ Err Ending Manner ending;
        Ok changed ↦ keep_named kept option rest changed
      }
  }

-- `run` has the octets since the last comma, newest first.
fn comma_parts (run : List UInt8) (octets : List UInt8) : List Bytes =
  match octets {
    Nil ↦ Cons Bytes (list_to_bytes (reverse UInt8 run)) (Nil Bytes);
    Cons first rest ↦
      match first {
        44 ↦ Cons Bytes (list_to_bytes (reverse UInt8 run)) (comma_parts (Nil UInt8) rest);
        _ ↦ comma_parts (Cons UInt8 first run) rest
      }
  }
```

## Words after an option

`--update`, `--backup`, `--sparse`, `--reflink` and the two options above take a
word from a list. It may be shortened as long as it fits one entry of the list. A
full word counts even if a longer one starts with it: `none` is not `none-fail`.
`Capability.Process.Word` finds the entry, and here each stands for a change.

```ken
-- What a word changes.
const Change : Type = Manner → Manner

fn changed_by
      (words : List (Word Change)) (option : Bytes) (given : Bytes) (manner : Manner)
    : Result Ending Manner =
  match by_word Change b"cp" words option given {
    Err problem ↦ Err Ending Manner (Refusal problem);
    Ok change ↦ Ok Ending Manner (change manner)
  }

const update_words : List (Word Change) =
  Cons (Word Change) (MkWord Change b"all" (None Bytes) (updating AnyFile))
  (Cons (Word Change) (MkWord Change b"none" (None Bytes) (updating NoFile))
  (Cons (Word Change) (MkWord Change b"none-fail" (None Bytes) (updating NoFileLoudly))
  (Cons (Word Change) (MkWord Change b"older" (None Bytes) (updating OlderFile))
  (Nil (Word Change)))))

const sparse_words : List (Word Change) =
  Cons (Word Change) (MkWord Change b"never" (None Bytes) (sparsely False))
  (Cons (Word Change) (MkWord Change b"auto" (None Bytes) (sparsely True))
  (Cons (Word Change) (MkWord Change b"always" (None Bytes) (sparsely False))
  (Nil (Word Change))))

const reflink_words : List (Word Change) =
  Cons (Word Change) (MkWord Change b"auto" (None Bytes) (cloning False))
  (Cons (Word Change) (MkWord Change b"always" (None Bytes) (cloning True))
  (Cons (Word Change) (MkWord Change b"never" (None Bytes) (cloning False))
  (Nil (Word Change))))

fn with_update (seen : Settings) (word : Option Bytes) : Result Ending Settings =
  match word {
    None ↦ Ok Ending Settings {seen | manner = updating OlderFile seen.manner};
    Some given ↦ with_word update_words b"--update" seen given
  }

fn with_reflink (seen : Settings) (word : Option Bytes) : Result Ending Settings =
  match word {
    None ↦ Ok Ending Settings {seen | manner = cloning True seen.manner};
    Some given ↦ with_word reflink_words b"--reflink" seen given
  }

fn with_sparse (seen : Settings) (word : Bytes) : Result Ending Settings =
  with_word sparse_words b"--sparse" seen word

fn with_word
      (words : List (Word Change)) (option : Bytes) (seen : Settings) (given : Bytes)
    : Result Ending Settings =
  match changed_by words option given seen.manner {
    Err ending ↦ Err Ending Settings ending;
    Ok manner ↦ Ok Ending Settings {seen | manner = manner}
  }
```

The word for `--backup` can come from the environment, and so can the suffix. So they
are read last.

```ken
-- The manner with the backups that were asked for.
fn with_backups
      (env : List (Prod Bytes Bytes)) (saving : Saving) (manner : Manner)
    : Result Ending Manner =
  match saving.wanted {
    False ↦ Ok Ending Manner manner;
    True ↦
      match backup_choice b"cp" env saving.control saving.suffix {
        Err problem ↦ Err Ending Manner (Refusal problem);
        Ok backup ↦ Ok Ending Manner (backing backup manner)
      }
  }

fn backing (backup : Backup) (manner : Manner) : Manner =
  with_existing (λexisting. {existing | backup = backup}) manner
```

## Where the sources go

With `-T` the second operand is a name. With `-t`, or with more than two
operands, there must be a directory. With two operands the second one decides: a
directory, or a link to one, takes the source in, and anything else is the name
of the copy.

The directory is found once, before the first copy. The link that leads to it can
be the very entry that a copy replaces: with a link `cur` to `.`, the copy of
`new/cur` in `cur` takes the place of that link. The later sources still go into
the directory that it led to. For that the tool holds it [open](#from-an-open-directory),
as GNU does. Where a whole path is needed, `path_without_links` gives that of the
directory, and `place_of` puts it in the place of the name that was typed. The
messages have the name.

In the directory a copy has the last name of its source. **It is never called `..`**,
for that would lead out again: `cp -r d/s/.. e/k` copies what is in `d` to `e/k`
itself, as `cp -r d/. e/k` does. `name_in_target` sees to that. With `--parents` the
whole path is the name, and one that ends in `..` is refused.

The host takes an empty path as the working directory. GNU says of an empty DEST
that no such file exists. But under `-T` it finds a directory in the way, and
`-r` fills that directory.

```ken
data Target = IntoDirectory Bytes | OntoName Bytes

proc cp_settled
      (cap : Cap FullAccess) (working : Bytes) (by_root : Bool) (settings : Settings)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy, Clock] =
  let go : Target → List Bytes → HostIO FullAccess ExitCode =
    cp_buffered cap working by_root settings.manner
  in
    match settings.operands {
      Nil ↦ complain (misuse b"missing file operand");
      Cons last earlier ↦
        match settings.into {
          Some into ↦
            match settings.manner.naming.exact {
              True ↦
                complain
                  b"cannot combine --target-directory (-t) and --no-target-directory (-T)";
              False ↦ cp_into cap go b"target directory " into (reverse Bytes settings.operands)
            };
          None ↦ cp_onto_last cap go settings.manner.naming last (reverse Bytes earlier)
        }
    }

proc cp_onto_last
      (cap : Cap FullAccess)
      (go : Target → List Bytes → HostIO FullAccess ExitCode)
      (naming : Naming)
      (last : Bytes)
      (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match sources {
    Nil ↦
      complain
        (misuse
          (bytes_concat
            b"missing destination file operand after "
            (shell_escape_always_bytes last)));
    Cons _ more ↦
      match naming.exact {
        True ↦
          match more {
            Nil ↦ onto_name go naming last sources;
            Cons _ others ↦
              complain
                (misuse
                  (bytes_concat
                    b"extra operand "
                    (shell_escape_always_bytes
                      (match others {
                        Nil ↦ last;
                        Cons third _ ↦ third
                      }))))
          };
        False ↦
          match more {
            Cons _ _ ↦ cp_into cap go b"target " last sources;
            Nil ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                ExitCode
                (follow_named cap last)
                (λfound.
                  match is_found_directory found {
                    True ↦ go (IntoDirectory last) sources;
                    False ↦ onto_name go naming last sources
                  })
          }
      }
  }

proc onto_name
      (go : Target → List Bytes → HostIO FullAccess ExitCode)
      (naming : Naming)
      (name : Bytes)
      (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match naming.parents {
    False ↦ go (OntoName name) sources;
    True ↦ complain (misuse b"with --parents, the destination must be a directory")
  }

proc cp_into
      (cap : Cap FullAccess)
      (go : Target → List Bytes → HostIO FullAccess ExitCode)
      (role : Bytes)
      (directory : Bytes)
      (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result IOError Entry)
    ExitCode
    (follow_named cap directory)
    (λfound.
      match is_found_directory found {
        True ↦ go (IntoDirectory directory) sources;
        False ↦
          complain
            (bytes_concat
              role
              (because
                directory
                (match found {
                  Err cause ↦ cause;
                  Ok _ ↦ IOError.NotDirectory
                })))
      })

fn is_found_directory (found : Result IOError Entry) : Bool =
  match found {
    Err _ ↦ False;
    Ok entry ↦ is_directory entry.kind
  }
```

One buffer serves every copy, and one [spare name](#in-the-place-of-a-file): a run
makes one copy at a time. The name is random, so that two runs in one directory do
not take each other's. The limit on the depth of a tree is built once here,
because the interpreter builds a constant again at each use.

```ken
fn tools_for
      (cap : Cap FullAccess)
      (site : Site)
      (by_root : Bool)
      (manner : Manner)
      (chunk : BufferHandle)
    : Tools =
  {cap = cap, inner = None
    (Cap FullAccess), site = site, manner = manner, chunk = chunk, limit = deepest, by_root = by_root}

proc cp_buffered
      (cap : Cap FullAccess)
      (working : Bytes)
      (by_root : Bool)
      (manner : Manner)
      (target : Target)
      (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy, Clock] =
  host_bind
    FullAccess
    (Result IOError Bytes)
    ExitCode
    spare_name
    (λnamed.
      match named {
        Err cause ↦ complain (bytes_concat b"cannot get a random name: " (io_error_text cause));
        Ok spare ↦
          host_bind
            FullAccess
            Site
            ExitCode
            (site_for cap working spare target)
            (λsite. cp_at cap site by_root manner target sources)
      })

-- With a name for the target, each path is taken as it was typed.
proc site_for
      (cap : Cap FullAccess) (working : Bytes) (spare : Bytes) (target : Target)
    : HostIO FullAccess Site
    visits [FS] =
  match target {
    OntoName _ ↦
      host_pure FullAccess Site {working = working, spare = spare, named = b"", place = b""};
    IntoDirectory directory ↦
      host_bind
        FullAccess
        Bytes
        Site
        (real_path cap working directory)
        (λplace.
          host_pure
            FullAccess
            Site
            {working = working, spare = spare, named = directory, place = place})
  }

-- The path without links, or the path as it was given if that cannot be told.
proc real_path
      (cap : Cap FullAccess) (working : Bytes) (path : Bytes)
    : HostIO FullAccess Bytes
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Bytes)
    Bytes
    (path_without_links FullAccess cap working path)
    (λfound.
      host_pure
        FullAccess
        Bytes
        (match found {
          Err _ ↦ path;
          Ok real ↦ real
        }))

-- Where the copy with that name is. All names of copies start with that of the target
-- directory, as `inside` puts it.
fn place_of (tools : Tools) (name : Bytes) : Bytes =
  match bytes_deceq_eq tools.site.named tools.site.place {
    True ↦ name;
    False ↦
      bytes_concat
        tools.site.place
        (without_first (bytes_length (without_final_slashes tools.site.named)) name)
  }

proc cp_at
      (cap : Cap FullAccess)
      (site : Site)
      (by_root : Bool)
      (manner : Manner)
      (target : Target)
      (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      FullAccess
      ExitCode
      ExitCode
      chunk_capacity
      (λbuffer.
        let tools : Tools =
          tools_for cap site by_root manner buffer
        in
          host_bind
            FullAccess
            ExitCode
            (ResourceBodyResult ExitCode ExitCode)
            (from_target tools target (λready. cp_sources ready target sources nothing_done))
            (λcode.
              host_pure
                FullAccess
                (ResourceBodyResult ExitCode ExitCode)
                (ResourceBodyErr ExitCode ExitCode code))))
    (λdone.
      match done {
        Err e ↦ complain (resource_reason e);
        Ok bracket ↦
          match bracket_end ExitCode bracket {
            MkEnd code unreleased ↦
              match unreleased {
                Some e ↦ complain (resource_reason e);
                None ↦
                  host_pure
                    FullAccess
                    ExitCode
                    (match code {
                      None ↦ ExitCode.Failure 1;
                      Some given ↦ given
                    })
              }
          }
      })

-- Opens the directory that the copies go into, once for all sources. If links in it are to be
-- followed, each copy is made by its whole path instead.
proc from_target
      (tools : Tools) (target : Target) (copy_all : Tools → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match target {
    OntoName _ ↦ copy_all tools;
    IntoDirectory directory ↦
      match goes_through tools.manner {
        True ↦ copy_all tools;
        False ↦
          host_bind
            FullAccess
            (Result FileError (ResourceBracketResult ExitCode ExitCode))
            ExitCode
            (at_folder
              FullAccess
              ExitCode
              True
              tools.cap
              directory
              (λinner. copy_all {tools | inner = Some (Cap FullAccess) inner}))
            (λdone.
              match done {
                Err failure ↦ complain (cannot_stat directory (cause_of failure));
                Ok bracket ↦
                  match bracket_end ExitCode bracket {
                    MkEnd code unreleased ↦
                      match unreleased {
                        Some e ↦ complain (resource_reason e);
                        None ↦
                          host_pure
                            FullAccess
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

proc spare_name : HostIO FullAccess (Result IOError Bytes) visits [Entropy] =
  host_bind
    FullAccess
    (Result IOError Bytes)
    (Result IOError Bytes)
    (host_entropy FullAccess (Result IOError Bytes) (random_bytes 16))
    (λgiven.
      host_pure
        FullAccess
        (Result IOError Bytes)
        (match given {
          Err cause ↦ Err IOError Bytes cause;
          Ok octets ↦
            Ok
              IOError
              Bytes
              (bytes_concat
                b".cp-"
                (list_to_bytes (map UInt8 UInt8 letter_for (bytes_to_list octets))))
        }))

-- One of the letters from `a` to `p`.
fn letter_for (octet : UInt8) : UInt8 =
  int_to_uint8_raw (add_int 97 (mod_int (uint8_to_int octet) 16))
```

## One source

The sources are copied in order. One that cannot be copied is reported, and the
later ones still are.

Two sources with the same last component would end up under one name in the
directory. If the second is the same entry as an earlier one, it is skipped with a
warning, also if it is a link or a special file. Else it is refused, since it would
replace what this run has just put there. With `-b` a file is not skipped, and with
numbered backups it is not refused either, since each copy then has a name.

Two hard links in two directories are one file but two entries, so the second is
refused. `lx/a` and `x/a` are two entries as well, if `lx` is a link to `x`. So the
tool also compares the directories that hold the two, and does not follow a link
there. It looks at them only when the name and the file are the same.

A directory is known by its identity alone, and is remembered only once its copy
has begun. If that was refused, the same operand is refused again. With `-n` a
directory that is its own copy is not changed the first time, and after that it
is refused as a copy into itself. For that the tool looks at the directory of the
source, again without following a link, and at the one that the copy goes into.

```ken
const nothing_done : Progress =
  {failed = False, output = NoneLost, taken = Nil
  Taken, written = Nil
  Written, copies = NoCopies}

proc cp_sources
      (tools : Tools) (target : Target) (sources : List Bytes) (progress : Progress)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Clock] =
  match sources {
    Nil ↦ finish progress;
    Cons source rest ↦
      host_bind
        FullAccess
        Progress
        ExitCode
        (cp_source tools target source progress)
        (λnext. cp_sources tools target rest next)
  }

proc cp_source
      (tools : Tools) (target : Target) (source : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match target {
    OntoName name ↦
      with_source
        tools
        source
        progress
        (λfrom. λentry. cp_onto tools source from entry name progress);
    IntoDirectory directory ↦
      let operand : Bytes =
        match tools.manner.naming.bare {
          True ↦ bare_name source;
          False ↦ source
        }
      in
        match tools.manner.naming.parents {
          False ↦
            with_source
              tools
              operand
              progress
              (λfrom.
                λentry.
                  cp_inside
                    tools
                    (side_into tools)
                    operand
                    from
                    entry
                    (inside directory (name_in_target operand))
                    progress);
          True ↦
            let name : Bytes =
              whole_below directory (without_final_slashes operand)
            in
              host_bind
                FullAccess
                Side
                Progress
                (side_with_parents tools operand)
                (λside.
                  through_parents
                    tools
                    side
                    directory
                    operand
                    name
                    progress
                    (λready.
                      with_source
                        tools
                        operand
                        ready
                        (λfrom.
                          λentry.
                            match names_parent operand {
                              True ↦ fail (cannot_make name IOError.AlreadyExists) ready;
                              False ↦ cp_inside tools side operand from entry name ready
                            })))
        }
  }

-- The name of the copy in the target directory. A last `..` would lead out of it, so the copy
-- is then the target itself, as for a last `.`.
fn name_in_target (source : Bytes) : Bytes =
  match names_parent source {
    True ↦ b".";
    False ↦ base_name source
  }

fn names_parent (path : Bytes) : Bool = bytes_deceq_eq (base_name path) b".."

fn bare_name (source : Bytes) : Bytes =
  match without_final_slashes source {
    b"" ↦ source;
    _ ↦ without_final_slashes source
  }

fn follows_all (manner : Manner) : Bool =
  match followed_links manner {
    NoLinks ↦ False;
    OperandLinks ↦ False;
    AllLinks ↦ True
  }

-- Goes on with where the source is and what it is, unless it cannot be copied. A directory is
-- opened, unless links in it are followed. What counts is what it is then.
proc with_source
      (tools : Tools)
      (source : Bytes)
      (progress : Progress)
      (next : Spot → Entry → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Progress
    (match follows tools.manner AsOperand {
      True ↦ follow_named tools.cap source;
      False ↦ look_named tools.cap source
    })
    (λfound.
      match found {
        Err cause ↦ fail (bytes_concat b"cannot stat " (because source cause)) progress;
        Ok entry ↦
          match omitted tools.manner source entry {
            Some problem ↦ fail problem progress;
            None ↦
              match bool_and (is_directory entry.kind) (bool_not (follows_all tools.manner)) {
                False ↦ next (by_path tools source) entry;
                True ↦ with_open_source tools source progress next
              }
          }
      })

proc cp_inside
      (tools : Tools)
      (side : Side)
      (source : Bytes)
      (from : Spot)
      (entry : Entry)
      (name : Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match bool_and (makes_backup tools.manner) (bool_not (is_directory entry.kind)) {
    True ↦ cp_operand tools side source from entry name progress;
    False ↦
      host_bind
        FullAccess
        Repeat
        Progress
        (repeat_among tools source entry.identity name progress.taken)
        (λrepeat.
          match repeat {
            Fresh ↦ cp_operand tools side source from entry name progress;
            Repeated ↦ warn (named_again source entry.kind) progress;
            Itself ↦ fail (into_itself source name) progress
          })
  }

-- Without -r a directory is not a source.
fn omitted (manner : Manner) (source : Bytes) (entry : Entry) : Option Bytes =
  match bool_and (is_directory entry.kind) (bool_not manner.what.recursive) {
    False ↦ None Bytes;
    True ↦
      Some
        Bytes
        (bytes_concat
          b"-r not specified; omitting directory "
          (shell_escape_always_bytes source))
  }

fn named_again (source : Bytes) (kind : Kind) : Bytes =
  around
    (match is_directory kind {
      True ↦ b"warning: source directory ";
      False ↦ b"warning: source file "
    })
    (shell_escape_always_bytes source)
    b" specified more than once"

-- Whether an operand is an earlier one again, or the copy that it would make.
data Repeat = Fresh | Repeated | Itself

proc repeat_among
      (tools : Tools) (source : Bytes) (identity : Identity) (name : Bytes) (taken : List Taken)
    : HostIO FullAccess Repeat
    visits [FS] =
  match taken {
    Nil ↦ host_pure FullAccess Repeat Fresh;
    Cons first rest ↦
      match first {
        MkTaken to from earlier directory ↦
          match bool_and
            (same_file from identity)
            (alike tools.manner.naming.parents directory first source name) {
            False ↦ repeat_among tools source identity name rest;
            True ↦
              match directory {
                True ↦
                  host_bind
                    FullAccess
                    Bool
                    Repeat
                    (share_directory
                      tools.cap
                      source
                      (follow tools.cap (dir_name (place_of tools name))))
                    (λitself.
                      host_pure
                        FullAccess
                        Repeat
                        (match itself {
                          True ↦ Itself;
                          False ↦ Repeated
                        }));
                False ↦
                  host_bind
                    FullAccess
                    Bool
                    Repeat
                    (share_directory tools.cap source (holder tools.cap earlier))
                    (λshared.
                      match shared {
                        True ↦ host_pure FullAccess Repeat Repeated;
                        False ↦ repeat_among tools source identity name rest
                      })
              }
          }
      }
  }

-- With `--parents` one entry can get two names, as `d/x` and `./d/x` do. A file is
-- compared by its last component then, and by the directory that holds it.
fn alike
      (parents : Bool) (directory : Bool) (taken : Taken) (source : Bytes) (name : Bytes)
    : Bool =
  match taken {
    MkTaken to _ earlier _ ↦
      match parents {
        False ↦ bytes_deceq_eq to name;
        True ↦
          match directory {
            True ↦ bytes_deceq_eq (without_dots to) (without_dots name);
            False ↦ bytes_deceq_eq (base_name earlier) (base_name source)
          }
      }
  }

-- Whether the last component of a path is in that other directory.
proc share_directory
      (cap : Cap FullAccess)
      (path : Bytes)
      (look_at_other : HostIO FullAccess (Result IOError Entry))
    : HostIO FullAccess Bool
    visits [FS] =
  find_one (holder cap path) look_at_other

-- Whether both looks find the same entry.
proc find_one
      (look_at_one : HostIO FullAccess (Result IOError Entry))
      (look_at_other : HostIO FullAccess (Result IOError Entry))
    : HostIO FullAccess Bool
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Bool
    look_at_one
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

-- The directory of the last component, or the link that stands for it. `lx/.` is
-- where the link `lx` leads to.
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

proc holder_of
      (place : Place FullAccess)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match place {
    MkPlace cap asked ↦ holder cap asked
  }

proc cp_operand
      (tools : Tools)
      (side : Side)
      (source : Bytes)
      (from : Spot)
      (entry : Entry)
      (name : Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  let task : Task =
    task_for AsOperand side source from entry name (spot_of tools side name)
  in
    cp_entry
      tools
      tools.limit
      tools.limit
      task
      (match is_directory entry.kind {
        True ↦ progress;
        False ↦ with_taken task progress
      })

fn task_for
      (tree : Tree)
      (side : Side)
      (source : Bytes)
      (from : Spot)
      (entry : Entry)
      (name : Bytes)
      (at : Spot)
    : Task =
  {tree = tree, source = source, entry = entry, name = name, from = from, at = at, side = side, fresh = False, linked = False, aside = None
  OldName}

fn with_taken (task : Task) (progress : Progress) : Progress =
  match task.tree {
    Below _ _ _ _ ↦ progress;
    AsOperand ↦
      ({progress | taken = Cons Taken (MkTaken
        task.name
        task.entry.identity
        task.source
        (is_directory task.entry.kind)) progress.taken} : Progress)
  }

-- Only operands are remembered, so an entry of a tree may replace one.
fn with_written (task : Task) (link : Bool) (progress : Progress) : Progress =
  match task.tree {
    Below _ _ _ _ ↦ progress;
    AsOperand ↦
      ({progress | written = Cons Written (MkWritten task.name link) progress.written} : Progress)
  }

-- Copies an operand or an entry of a tree. `rounds` and `levels` bound the depth.
proc cp_entry
      (tools : Tools) (rounds : Nat) (levels : Nat) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    InTheWay
    Progress
    (match task.fresh {
      True ↦ host_pure FullAccess InTheWay Free;
      False ↦ examine tools (looks_behind tools.manner task) task.at
    })
    (λmet.
      match task.entry.kind {
        Directory ↦ cp_directory tools rounds levels task met progress;
        Regular ↦ cp_file tools task met progress;
        Link ↦ cp_file tools task met progress;
        Special ↦
          match makes_special_files tools.manner {
            True ↦ not_made tools task met progress;
            False ↦ cp_file tools task met progress
          }
      })

-- Whether the copy of a pipe or a device is another one. Else what it gives is copied, or a
-- link to it is made.
fn makes_special_files (manner : Manner) : Bool =
  match making manner {
    HardLinks ↦ False;
    SymbolicLinks ↦ False;
    Copies ↦ bool_and manner.what.recursive (bool_not manner.contents.special)
  }

-- Whether it counts where a link in the way leads.
fn looks_behind (manner : Manner) (task : Task) : Bool =
  match is_directory task.entry.kind {
    True ↦ bool_not (makes_backup manner);
    False ↦ goes_into manner task
  }

data Making = Copies | HardLinks | SymbolicLinks

fn making (manner : Manner) : Making =
  match manner.what.hard {
    True ↦ HardLinks;
    False ↦
      match manner.what.symbolic {
        True ↦ SymbolicLinks;
        False ↦ Copies
      }
  }

-- Ken cannot make a special file. If what has the name of the copy is to stay, nothing
-- is left uncopied.
proc not_made
      (tools : Tools) (task : Task) (met : InTheWay) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  let refusal : Plan =
    Refuse (bytes_concat b"not copying special file " (shell_escape_always_bytes task.source))
  in
    carry_out
      tools
      task
      (match met {
        Free ↦ refusal;
        Unseen _ ↦ refusal;
        Occupied there ↦ kept_plan tools.manner task there refusal;
        Linked there _ ↦ kept_plan tools.manner task there refusal
      })
      progress
```

## From an open directory

Another process can put a link in the place of a directory while the tool runs. So
the tool does not go through a whole path again for each entry. It opens the
directory that the copies go into, once for all sources, and each SOURCE that is a
directory. From there it asks for each entry by the rest of its path, and the host
follows no link on that rest. An entry that can no longer be reached is reported.

If DEST is the name of the copy itself, the new directory is opened when it has been
made. It must still be the one that was made or found, else the tool stops there with
exit 1. What a SOURCE is, with its mode, times and owner, is asked of the open
directory too.

Some names must go through a link, as with GNU, or lie in two directories. These are
still asked for by their path from the working directory, and for them [another
process](#what-another-process-can-change) can still matter:

- everything on the source side with `-L`, and the second names of `-l`
- a file that is written through a link in its place
- with `--parents`, a source whose way in the target has a link or `..`
- everything that is copied with `--copy-contents` and `--keep-directory-symlink`,
  since a link to a directory counts as one there

That is decided once for each source, before anything is made for it. A look at what
a link leads to also goes by the path. It changes nothing.

```ken
-- How the copies of a run are made that go into a directory.
fn side_into (tools : Tools) : Side =
  match tools.inner {
    None ↦ Outside;
    Some _ ↦ Inside
  }

proc with_open_source
      (tools : Tools)
      (source : Bytes)
      (progress : Progress)
      (next : Spot → Entry → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let unseen : IOError → HostIO FullAccess Progress =
    λcause. fail (cannot_stat source cause) progress
  in
    in_folder
      tools
      (bool_or (follows tools.manner AsOperand) (names_what_is_there source))
      source
      unseen
      progress
      (λinner.
        host_bind
          FullAccess
          (Result IOError Entry)
          Progress
          (look inner b".")
          (λfound.
            match found {
              Err cause ↦ unseen cause;
              Ok now ↦ next (open_spot inner source) now
            }))

-- Opens a directory for `body` and closes it. `unopened` answers for one that does not open.
proc in_folder
      (tools : Tools)
      (through : Bool)
      (path : Bytes)
      (unopened : IOError → HostIO FullAccess Progress)
      (progress : Progress)
      (body : Cap FullAccess → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult Progress Progress))
    Progress
    (at_folder FullAccess Progress through tools.cap path body)
    (λdone.
      match done {
        Err failure ↦ unopened (cause_of failure);
        Ok bracket ↦
          match bracket_end Progress bracket {
            MkEnd answer unreleased ↦
              let after : Progress =
                match answer {
                  None ↦ progress;
                  Some ended ↦ ended
                }
              in
                match unreleased {
                  None ↦ host_pure FullAccess Progress after;
                  Some e ↦ fail (error_reading path (resource_reason e)) after
                }
          }
      })

-- An entry that is asked for by its path from the working directory.
fn by_path (tools : Tools) (path : Bytes) : Spot = spot_in tools.cap path path

fn spot_in (cap : Cap FullAccess) (asked : Bytes) (whole : Bytes) : Spot =
  {place = MkPlace FullAccess cap asked, whole = whole}

-- The open directory itself.
fn open_spot (inner : Cap FullAccess) (path : Bytes) : Spot = spot_in inner b"." path

fn spot_below (directory : Spot) (name : Bytes) : Spot =
  match directory.place {
    MkPlace cap asked ↦ spot_in cap (asked_inside asked name) (inside directory.whole name)
  }

-- The directory that has the entry.
fn spot_above (spot : Spot) : Spot =
  match spot.place {
    MkPlace cap asked ↦ spot_in cap (dir_name asked) (dir_name spot.whole)
  }

fn asked_of (place : Place FullAccess) : Bytes =
  match place {
    MkPlace _ asked ↦ asked
  }

-- Where the copy with that name is made.
fn spot_of (tools : Tools) (side : Side) (name : Bytes) : Spot =
  let whole : Bytes =
    place_of tools name
  in
    match side {
      Outside ↦ by_path tools whole;
      Opening ↦ by_path tools whole;
      Inside ↦
        match tools.inner {
          None ↦ by_path tools whole;
          Some inner ↦ spot_in inner (name_from_target tools name) whole
        }
    }

-- The name of a copy from the target directory. All of them begin with that of the
-- directory, as `inside` puts it.
fn name_from_target (tools : Tools) (name : Bytes) : Bytes =
  let rest : Bytes =
    without_first_slashes
      (without_first (bytes_length (without_final_slashes tools.site.named)) name)
  in
    match rest {
      b"" ↦ b".";
      _ ↦ rest
    }
```

## A backup of the source itself

With `-f` and `-b` a file can be copied to its own name. The copy then gets the
name that the backup would have, and nothing else changes. That holds only if DEST
is spelled as SOURCE is, and if a file is there.

```ken
proc cp_onto
      (tools : Tools)
      (source : Bytes)
      (from : Spot)
      (entry : Entry)
      (name : Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match bool_and tools.manner.existing.forced (bytes_deceq_eq source name) {
    False ↦ cp_operand tools (side_onto tools.manner) source from entry name progress;
    True ↦
      match tools.manner.existing.backup {
        NoBackup ↦ cp_operand tools (side_onto tools.manner) source from entry name progress;
        MakeBackup numbering suffix ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Progress
            (follow_named tools.cap name)
            (λfound.
              match is_found_file found {
                False ↦
                  cp_operand tools (side_onto tools.manner) source from entry name progress;
                True ↦
                  host_bind
                    FullAccess
                    OldName
                    Progress
                    (backup_name FullAccess tools.cap numbering suffix name)
                    (λbackup.
                      host_bind
                        FullAccess
                        (Option Bytes)
                        Progress
                        (name_taken tools.cap name backup)
                        (λproblem.
                          match problem {
                            Some message ↦ fail message progress;
                            None ↦
                              cp_operand
                                {tools | manner = backing NoBackup tools.manner}
                                Outside
                                source
                                from
                                entry
                                (match backup {
                                  MkOldName chosen _ ↦ chosen
                                })
                                progress
                          }))
              })
      }
  }

-- How a copy is made that has the name DEST itself.
fn side_onto (manner : Manner) : Side =
  match goes_through manner {
    True ↦ Outside;
    False ↦ Opening
  }

fn is_found_file (found : Result IOError Entry) : Bool =
  match found {
    Err _ ↦ False;
    Ok entry ↦
      match entry.kind {
        Regular ↦ True;
        Directory ↦ False;
        Link ↦ False;
        Special ↦ False
      }
  }

fn makes_backup (manner : Manner) : Bool =
  match manner.existing.backup {
    NoBackup ↦ False;
    MakeBackup _ _ ↦ True
  }
```

## The directories on the way

With `--parents` the whole path of a SOURCE is put after DIRECTORY, so `cp
--parents /a/f e` makes `e/a/f`. The directories on the way that are missing there
are made, each like the one in the source. It gets its own mode when the source
has been copied, and with `-p` its times and its owner too, the innermost
directory first.

Until then its owner may do everything. Others may do nothing if the owner is to be
kept, as with `-p`. With `--preserve=mode` alone they get what the source and the
mask allow, but not writing. `-p --no-preserve=mode` is odd: there they get what the
source does not allow, and the mask does. If the way goes no further, for instance
because there is a file on it, each directory stays like that, and its own mode,
owner and times are not given. That is what GNU leaves too.

If the innermost one is there already, none of them is changed. If it is missing,
`-p` is for all of them, also for those that were there. GNU does the same.

```ken
-- A directory on the way to a copy: its name, where it is, what the one in the source is,
-- what it was itself, its mode now, and the one that it gets if that of the source is not kept.
data Passed = MkPassed Bytes Spot Entry Entry Int Int

-- Such a copy goes through a link or a `..` that is on its way, as with GNU. Then all of the
-- way is taken by its path from the working directory.
proc side_with_parents (tools : Tools) (source : Bytes) : HostIO FullAccess Side visits [FS] =
  let ways : List Bytes =
    filter Bytes is_name (ways_to (without_final_slashes source))
  in
    match tools.inner {
      None ↦ host_pure FullAccess Side Outside;
      Some inner ↦
        match has_step_up (Cons Bytes source ways) {
          True ↦ host_pure FullAccess Side Outside;
          False ↦ side_after inner ways
        }
    }

fn has_step_up (ways : List Bytes) : Bool =
  match ways {
    Nil ↦ False;
    Cons way rest ↦ bool_or (names_parent way) (has_step_up rest)
  }

proc side_after
      (inner : Cap FullAccess) (ways : List Bytes)
    : HostIO FullAccess Side
    visits [FS] =
  match ways {
    Nil ↦ host_pure FullAccess Side Inside;
    Cons way rest ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        Side
        (look inner (without_first_slashes way))
        (λfound.
          match found {
            Err _ ↦ host_pure FullAccess Side Inside;
            Ok entry ↦
              match is_link entry.kind {
                True ↦ host_pure FullAccess Side Outside;
                False ↦ side_after inner rest
              }
          })
  }

proc through_parents
      (tools : Tools)
      (side : Side)
      (directory : Bytes)
      (source : Bytes)
      (name : Bytes)
      (progress : Progress)
      (next : Progress → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Progress
    (follow_spot tools (spot_of tools side (dir_name name)))
    (λfound.
      match is_found_directory found {
        True ↦ next progress;
        False ↦
          pass_down
            tools
            side
            directory
            (filter Bytes is_name (ways_to (without_final_slashes source)))
            (Nil Passed)
            progress
            next
      })

-- Of the ways to `d//s/y`, `d/` is `d` again.
fn is_name (way : Bytes) : Bool = bool_not (bool_or (is_empty way) (ends_in_slash way))

proc pass_down
      (tools : Tools)
      (side : Side)
      (directory : Bytes)
      (ways : List Bytes)
      (passed : List Passed)
      (progress : Progress)
      (next : Progress → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match ways {
    Nil ↦
      host_bind
        FullAccess
        Progress
        Progress
        (next progress)
        (λdone. finish_passed tools passed done);
    Cons way rest ↦
      let
        name : Bytes = whole_below directory way;
        at : Spot = spot_of tools side name
      in
        host_bind
          FullAccess
          (Result IOError Entry)
          Progress
          (follow_spot tools at)
          (λfound.
            match found {
              Err _ ↦
                pass_new
                  tools
                  way
                  name
                  at
                  progress
                  (λmade.
                    λready.
                      pass_down tools side directory rest (Cons Passed made passed) ready next);
              Ok there ↦
                match is_directory there.kind {
                  False ↦
                    fail
                      (bytes_concat
                        (shell_escape_always_bytes name)
                        b" exists but is not a directory")
                      progress;
                  True ↦
                    host_bind
                      FullAccess
                      (Result IOError Entry)
                      Progress
                      (follow tools.cap way)
                      (λlike.
                        pass_down
                          tools
                          side
                          directory
                          rest
                          (match like {
                            Err _ ↦ passed;
                            Ok entry ↦
                              let mode : Int =
                                entry_mode there
                              in
                                Cons Passed (MkPassed name at entry there mode mode) passed
                          })
                          progress
                          next)
                }
            })
  }

proc pass_new
      (tools : Tools)
      (way : Bytes)
      (name : Bytes)
      (at : Spot)
      (progress : Progress)
      (next : Passed → Progress → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  let no_attributes : IOError → HostIO FullAccess Progress =
    λcause. fail (bytes_concat b"failed to get attributes of " (because way cause)) progress
  in
    host_bind
      FullAccess
      (Result IOError Entry)
      Progress
      (follow tools.cap way)
      (λfound.
        match found {
          Err cause ↦ no_attributes cause;
          Ok source ↦
            match is_directory source.kind {
              False ↦ no_attributes IOError.NotDirectory;
              True ↦
                host_bind
                  FullAccess
                  (Result IOError Entry)
                  Progress
                  (made_directory at (passes_private tools.manner source))
                  (λmade.
                    match made {
                      Err cause ↦
                        fail
                          (bytes_concat b"cannot make directory " (because name cause))
                          progress;
                      Ok empty ↦
                        let
                          usual : Int = usual_passed_mode tools.manner source empty;
                          filling : Int = passing_mode tools.manner source empty
                        in
                          host_bind
                            FullAccess
                            Progress
                            Progress
                            (announce
                              tools.manner
                              (around way b" -> " (bytes_concat name b"\n"))
                              progress)
                            (λannounced.
                              host_bind
                                FullAccess
                                Progress
                                Progress
                                (with_mode
                                  tools
                                  False
                                  name
                                  at
                                  (entry_mode empty)
                                  filling
                                  announced)
                                (λready.
                                  next (MkPassed name at source empty filling usual) ready))
                    })
            }
        })

-- Whether nobody but the owner gets a permission until the copy is made. If the mode of
-- the source is not kept, its own must be found by looking at a new directory.
fn passes_private (manner : Manner) (source : Entry) : Bool =
  match manner.kept.mode {
    MaskedMode ↦ starts_private manner source;
    SameMode ↦ eq_int (mod_int (open_mode manner (entry_mode source)) 64) 0;
    FreshMode ↦ False
  }

-- What a directory on the way has until the copy is made, and keeps after an error.
fn passing_mode (manner : Manner) (source : Entry) (empty : Entry) : Int =
  filling_mode (directory_mode (open_mode manner (entry_mode source)) (entry_mode empty))

-- What it has in the end if the mode of the source is not kept. Here `--no-preserve=mode`
-- takes the sticky bit away.
fn usual_passed_mode (manner : Manner) (source : Entry) (empty : Entry) : Int =
  match manner.kept.mode {
    MaskedMode ↦ usual_directory_mode manner source empty;
    SameMode ↦ usual_directory_mode manner source empty;
    FreshMode ↦ directory_mode 511 (entry_mode empty)
  }

-- GNU keeps the special bits of such a directory also if it has another owner.
fn last_passed_mode (manner : Manner) (source : Entry) (usual : Int) : Int =
  match manner.kept.mode {
    MaskedMode ↦ usual;
    SameMode ↦ entry_mode source;
    FreshMode ↦ usual
  }

-- The first of the two before the mask. GNU holds back what must wait for the owner or the mode.
fn open_mode (manner : Manner) (source : Int) : Int =
  match manner.kept.mode {
    MaskedMode ↦
      match manner.kept.owner {
        True ↦ for_owner source;
        False ↦ source
      };
    SameMode ↦
      match manner.kept.owner {
        True ↦ for_owner source;
        False ↦ sub_int source (writable_by_others source)
      };
    FreshMode ↦
      match manner.kept.owner {
        True ↦ sub_int 511 (mod_int source 64);
        False ↦ 511
      }
  }

-- The mode without the permissions of the group and of all others.
fn for_owner (mode : Int) : Int = mul_int 64 (div_int mode 64)

-- The permissions of the group and of all others to write.
fn writable_by_others (mode : Int) : Int =
  add_int (mul_int 16 (mod_int (div_int mode 16) 2)) (mul_int 2 (mod_int (div_int mode 2) 2))

-- As with GNU, one that fails ends it.
proc finish_passed
      (tools : Tools) (passed : List Passed) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match passed {
    Nil ↦ host_pure FullAccess Progress progress;
    Cons first rest ↦
      match first {
        MkPassed name at source copy now usual ↦
          host_bind
            FullAccess
            (Option Bytes)
            Progress
            (match tools.manner.kept.times {
              False ↦ host_pure FullAccess (Option Bytes) (None Bytes);
              True ↦ give_times True name at source
            })
            (λuntimed.
              match untimed {
                Some message ↦ fail message progress;
                None ↦
                  host_bind
                    FullAccess
                    (Option Bytes)
                    Progress
                    (settle_directory
                      tools
                      True
                      (λ_. True)
                      name
                      at
                      source
                      copy
                      now
                      (λ_. last_passed_mode tools.manner source usual))
                    (λunsettled.
                      match unsettled {
                        Some message ↦ fail message progress;
                        None ↦ finish_passed tools rest progress
                      })
              })
      }
  }
```

## What a path names

`look` describes the entry itself, and `follow` what a link leads to. The host
answers for `x/` as if a link there were followed. A file is known by its device
and inode numbers, not by its name: `a` and `./a` are one file, and so are two
hard links, or a link and what it leads to.

```ken
fn entry_of (metadata : FileMetadata) : Entry =
  {kind = match metadata_kind
  metadata {
    FileKind.KFile ↦ Regular;
    FileKind.KDirectory ↦ Directory;
    FileKind.KSymlink ↦ Link;
    FileKind.KOther ↦ Special;
    FileKind.KFifo ↦ Special;
    FileKind.KSocket ↦ Special;
    FileKind.KBlockDevice ↦ Special;
    FileKind.KCharDevice ↦ Special
  }, identity = MkIdentity
    (metadata_device_major metadata)
    (metadata_device_minor metadata)
    (metadata_inode metadata), metadata = metadata}

fn entry_mode (entry : Entry) : Int =
  match metadata_mode entry.metadata {
    Some mode ↦ mode;
    None ↦ 0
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

-- Without inode numbers two files cannot be told apart, so the answer is yes:
-- then nothing is copied and nothing is lost.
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

proc look_at (place : Place FullAccess) : HostIO FullAccess (Result IOError Entry) visits [FS] =
  match place {
    MkPlace cap asked ↦ look cap asked
  }

-- What the entry is, or what it leads to. The capability of an open directory follows no
-- link, so that look takes the path from the working directory. It only looks.
proc follow_spot
      (tools : Tools) (spot : Spot)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    (Result IOError Entry)
    (look_at spot.place)
    (λfound.
      match found {
        Err cause ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry cause);
        Ok entry ↦
          match is_link entry.kind {
            True ↦ follow_link tools.cap spot.whole;
            False ↦ host_pure FullAccess (Result IOError Entry) found
          }
      })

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
      match found {
        Err cause ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry cause);
        Ok entry ↦
          match is_link entry.kind {
            True ↦ follow_link cap path;
            False ↦ host_pure FullAccess (Result IOError Entry) found
          }
      })

-- Opening for metadata needs no permission on the file and does not wait for a
-- pipe.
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
      (λfile. as_error (Result Bytes Entry) (describe file)))
    (λdone.
      host_pure
        FullAccess
        (Result IOError Entry)
        (match done {
          Err failure ↦ Err IOError Entry (cause_of failure);
          Ok bracket ↦
            match bracket_end (Result Bytes Entry) bracket {
              MkEnd answer _ ↦
                match answer {
                  None ↦ Err IOError Entry input_output;
                  Some described ↦
                    match described {
                      Err _ ↦ Err IOError Entry input_output;
                      Ok entry ↦ Ok IOError Entry entry
                    }
                }
            }
        }))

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

-- What stands where the copy should go. A link has what it leads to, or why that
-- is not known.
data InTheWay = Free | Unseen IOError | Occupied Entry | Linked Entry (Result IOError Entry)

proc examine
      (tools : Tools) (behind : Bool) (at : Spot)
    : HostIO FullAccess InTheWay
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    InTheWay
    (look_at at.place)
    (λfound.
      match found {
        Err cause ↦
          host_pure
            FullAccess
            InTheWay
            (match is_errno 2 cause {
              True ↦ Free;
              False ↦ Unseen cause
            });
        Ok entry ↦
          match bool_and behind (is_link entry.kind) {
            False ↦
              host_pure
                FullAccess
                InTheWay
                (match is_link entry.kind {
                  False ↦ Occupied entry;
                  True ↦ Linked entry (Err IOError Entry IOError.NotFound)
                });
            True ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                InTheWay
                (follow_link tools.cap at.whole)
                (λled. host_pure FullAccess InTheWay (Linked entry led))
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

## What stands in the way

What stands under the name of the copy decides. These checks come first, in GNU's
order. They only look, so nothing has changed yet when one of them refuses. For a
file that is copied:

1. With `-n` or `--update=none` a file that exists stays, and that is all.
2. Source and copy are the same file.
3. With `-u` a file stays that is not older than the source, to the nanosecond.
4. With `-i` the tool [asks](#the-question), and only an answer that starts with `y`
   counts.
5. A link that this run has just made leads elsewhere, and the copy would go there.
6. The copy would replace a directory.
7. This run has just put a file there.
8. With `-b` the file that is there gets [another name](#backups).
9. With `--remove-destination`, and with `--preserve=links` for a file with other
   names, the file is not written into. A new one takes its place.

**In a directory that this run has just made, every name counts as free**, as with
GNU, and the tool does not look. If something has come there all the same, it stays:
the tool says `File exists`, with `-b`, `-f`, `-n` and `--remove-destination` too, and
copies the rest. Only a link that `-f` makes and the second name of a copy take its
place.

A link that leads nowhere is refused: the copy would appear wherever the link
points. An empty name is refused too. GNU finds both out only when it opens the
copy, after the source, so here the refusal waits until then as well. Under `-f` a
link that leads back to itself is replaced, as GNU does.

A link is never written through when something takes its place: neither when a
link is copied as a link, nor with `-l`, `-s`, `-b` and `--remove-destination`.
There the entry itself counts, and not what it leads to. A copied link replaces a
file that is in its way. `-l` and `-s` leave it and say `File exists`, unless one
of the options above or `-f` says otherwise. With `-l` a yes to `-i` is enough. If
links are not followed, both also replace the file when SOURCE is a link, a pipe or a
socket: `cp -al p x` makes `x` a name of the pipe `p`.

```ken
-- What to do: refuse at once or when the source is open, do nothing, leave the file that
-- is there, leave it because it is newer, ask about it and go on, rename it and go on,
-- make something new, or write into the file. `Supplant` puts the copy in the place of
-- what is there, and says whether that is told. `Share` gives an earlier copy a second
-- name, and says whether something has the name already.
data Plan =
  Refuse Bytes
  | RefuseOpened Bytes
  | DoNothing
  | Leave
  | LeaveNewer
  | Ask Entry Plan
  | SetAside Numbering Bytes Plan
  | Create
  | Overwrite Entry
  | Supplant Bool
  | Share Bool Copied

proc cp_file
      (tools : Tools) (task : Task) (met : InTheWay) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  let go : Plan → HostIO FullAccess Progress =
    λplan. carry_out tools task plan progress
  in
    match met {
      Unseen cause ↦ go (Refuse (cannot_stat task.name cause));
      Free ↦
        match bool_and task.fresh (replaces_unasked tools.manner task progress) {
          False ↦ go (new_plan tools.manner task progress);
          True ↦
            host_bind
              FullAccess
              (Result IOError Entry)
              Progress
              (look_at task.at.place)
              (λfound.
                match found {
                  Err _ ↦ go (new_plan tools.manner task progress);
                  Ok _ ↦ go (beside_plan tools.manner task progress)
                })
        };
      Occupied there ↦ meet_entry tools task (standing there there False) progress go;
      Linked link led ↦
        match goes_into tools.manner task {
          False ↦ meet_entry tools task (standing link link False) progress go;
          True ↦
            match led {
              Ok there ↦
                let over_link : Task =
                  {task | linked = True}
                in
                  meet_entry
                    tools
                    over_link
                    (standing link there True)
                    progress
                    (λplan. carry_out tools over_link plan progress);
              Err cause ↦ go (nowhere_plan tools.manner task cause progress)
            }
        }
    }

-- In a directory that this run has just made, GNU takes every name for a free one. If
-- something has come there all the same, only a second name of a copy takes its place, and a
-- link with `-f`.
fn replaces_unasked (manner : Manner) (task : Task) (progress : Progress) : Bool =
  match earlier_copy manner task progress {
    Some _ ↦ True;
    None ↦ bool_and manner.existing.forced (bool_not (is_copied_file manner task))
  }

fn standing (itself : Entry) (behind : Entry) (linked : Bool) : Standing =
  {itself = itself, behind = behind, linked = linked}

-- Whether the octets are copied. Else a link is made.
fn is_copied_file (manner : Manner) (task : Task) : Bool =
  match making manner {
    HardLinks ↦ False;
    SymbolicLinks ↦ False;
    Copies ↦ bool_not (is_link task.entry.kind)
  }

-- Whether the copy can be written into a file that is there.
fn goes_into (manner : Manner) (task : Task) : Bool =
  bool_and (is_copied_file manner task) (bool_not (replaces manner))

-- Whether the name gets a new file whatever is there.
fn replaces (manner : Manner) : Bool = bool_or manner.existing.removed (makes_backup manner)

fn new_plan (manner : Manner) (task : Task) (progress : Progress) : Plan =
  match earlier_copy manner task progress {
    Some earlier ↦ Share False earlier;
    None ↦ Create
  }

-- The same if the old file gets another name, which it does only when the copy is there.
fn beside_plan (manner : Manner) (task : Task) (progress : Progress) : Plan =
  match earlier_copy manner task progress {
    Some earlier ↦ Share True earlier;
    None ↦ Supplant False
  }

fn through_dangling_link (task : Task) : Bytes =
  bytes_concat b"not writing through dangling symlink " (shell_escape_always_bytes task.name)

-- What to do about a link that leads nowhere.
fn nowhere_plan (manner : Manner) (task : Task) (cause : IOError) (progress : Progress) : Plan =
  match is_errno 2 cause {
    True ↦
      match just_linked task progress {
        True ↦ Refuse (through_new_link task);
        False ↦
          match earlier_copy manner task progress {
            Some earlier ↦ Share True earlier;
            None ↦ RefuseOpened (through_dangling_link task)
          }
      };
    False ↦
      match bool_and manner.existing.forced (is_errno 40 cause) {
        False ↦ Refuse (cannot_stat task.name cause);
        True ↦
          match earlier_copy manner task progress {
            Some earlier ↦ Share True earlier;
            None ↦ Supplant True
          }
      }
  }

fn standing_plan
      (manner : Manner)
      (task : Task)
      (standing : Standing)
      (meeting : Meeting)
      (progress : Progress)
    : Plan =
  match bool_and (is_empty task.name) (opens_empty_name manner task) {
    True ↦ RefuseOpened (cannot_create task.name IOError.NotFound);
    False ↦
      let there : Entry =
        counted_entry manner task standing
      in
        match bool_and (is_one_file meeting) (bool_not manner.what.hard) {
          True ↦ stay_plan manner task (Refuse (are_same task.source task.name));
          False ↦
            kept_plan
              manner
              task
              there
              (match bool_and standing.linked (just_linked task progress) {
                True ↦ Refuse (through_new_link task);
                False ↦ met_plan manner task there meeting progress
              })
        }
  }

-- Whether GNU finds out about an empty name only when it opens the copy.
fn opens_empty_name (manner : Manner) (task : Task) : Bool =
  bool_and
    (is_copied_file manner task)
    (bool_not (bool_or manner.naming.exact manner.existing.removed))

-- What counts of a link in the way: where it leads, if the copy is written into that.
fn counted_entry (manner : Manner) (task : Task) (standing : Standing) : Entry =
  match goes_into manner task {
    True ↦ standing.behind;
    False ↦ standing.itself
  }

-- The plan, unless no file that is there may go.
fn stay_plan (manner : Manner) (task : Task) (otherwise : Plan) : Plan =
  match manner.existing.consent {
    Denied ↦ Leave;
    Asked ↦ unless_none manner task otherwise;
    Given ↦ unless_none manner task otherwise
  }

fn unless_none (manner : Manner) (task : Task) (otherwise : Plan) : Plan =
  match manner.existing.update {
    AnyFile ↦ otherwise;
    OlderFile ↦ otherwise;
    NoFile ↦ Leave;
    NoFileLoudly ↦ Refuse (bytes_concat b"not replacing " (shell_escape_always_bytes task.name))
  }

-- The same, and unless the file is not older than the source.
fn kept_plan (manner : Manner) (task : Task) (there : Entry) (otherwise : Plan) : Plan =
  stay_plan
    manner
    task
    (match bool_and
      (updates_older manner.existing.update)
      (bool_not (is_newer task.entry there)) {
      True ↦ LeaveNewer;
      False ↦
        match manner.existing.consent {
          Asked ↦ Ask there otherwise;
          Given ↦ otherwise;
          Denied ↦ otherwise
        }
    })

fn updates_older (update : Update) : Bool =
  match update {
    AnyFile ↦ False;
    NoFile ↦ False;
    NoFileLoudly ↦ False;
    OlderFile ↦ True
  }

-- Whether the first was changed after the second. If that is not known, it counts as
-- newer.
fn is_newer (first : Entry) (second : Entry) : Bool =
  match metadata_modified first.metadata {
    None ↦ True;
    Some one ↦
      match metadata_modified second.metadata {
        None ↦ True;
        Some other ↦ is_later one other
      }
  }

fn is_later (first : Instant) (second : Instant) : Bool =
  match first {
    Instant.MkInstant one ↦
      match second {
        Instant.MkInstant other ↦ bool_not (leq_int one other)
      }
  }

fn met_plan
      (manner : Manner) (task : Task) (there : Entry) (meeting : Meeting) (progress : Progress)
    : Plan =
  match meeting {
    OneFile ↦ DoNothing;
    OtherName ↦ DoNothing;
    OneEntry ↦
      match in_the_way task there progress {
        Some problem ↦ Refuse problem;
        None ↦
          match earlier_copy manner task progress {
            Some earlier ↦ Share True earlier;
            None ↦ Refuse (are_same task.source task.name)
          }
      };
    Apart ↦
      match manner.existing.backup {
        NoBackup ↦
          match in_the_way task there progress {
            Some problem ↦ Refuse problem;
            None ↦ over_plan manner task there progress
          };
        MakeBackup numbering suffix ↦
          match is_directory there.kind {
            True ↦ over_directory_plan manner task;
            False ↦
              match bool_and (just_written task progress) (bool_not (is_numbered numbering)) {
                True ↦ Refuse (over_new_file task);
                False ↦ SetAside numbering suffix (beside_plan manner task progress)
              }
          }
      }
  }

-- With `-b` GNU finds a directory in the way only when it makes the copy.
fn over_directory_plan (manner : Manner) (task : Task) : Plan =
  match is_copied_file manner task {
    False ↦
      match manner.existing.forced {
        True ↦ Supplant False;
        False ↦ Create
      };
    True ↦
      RefuseOpened
        (match manner.existing.forced {
          True ↦ cannot_remove task.name IOError.IsDirectory;
          False ↦
            cannot_create
              task.name
              (match is_empty task.name {
                True ↦ IOError.NotFound;
                False ↦ IOError.IsDirectory
              })
        })
  }

-- What to do about a file that may go.
fn over_plan (manner : Manner) (task : Task) (there : Entry) (progress : Progress) : Plan =
  match earlier_copy manner task progress {
    Some earlier ↦ Share True earlier;
    None ↦
      match manner.existing.removed {
        True ↦ Supplant True;
        False ↦
          match is_copied_file manner task {
            True ↦ over_file manner task there;
            False ↦ over_link manner task there
          }
      }
  }

fn over_file (manner : Manner) (task : Task) (there : Entry) : Plan =
  match bool_or (is_directory there.kind) (is_link there.kind) {
    True ↦ Refuse (cannot_stat task.name input_output);
    False ↦
      match gets_new_file manner task there {
        True ↦ Supplant True;
        False ↦ Overwrite there
      }
  }

-- Unless links are followed, GNU puts the copy of anything but a plain file in the place of a
-- file, and never writes it into one. With links kept, that goes for a file with other names.
fn gets_new_file (manner : Manner) (task : Task) (there : Entry) : Bool =
  let
    unfollowed : Bool =
      bool_not (bool_or (is_plain task.entry.kind) (follows manner task.tree));
    shared : Bool = bool_and manner.kept.links (has_other_names there)
  in
    bool_and (bool_or unfollowed shared) (bool_not manner.contents.omitted)

fn over_link (manner : Manner) (task : Task) (there : Entry) : Plan =
  match gets_new_file manner task there {
    True ↦ Supplant True;
    False ↦
      match bool_or manner.existing.forced (bool_and manner.what.hard (asks manner)) {
        True ↦ Supplant False;
        False ↦ Create
      }
  }

fn asks (manner : Manner) : Bool =
  match manner.existing.consent {
    Given ↦ False;
    Asked ↦ True;
    Denied ↦ False
  }

-- A directory, or a file that this run has just made.
fn in_the_way (task : Task) (there : Entry) (progress : Progress) : Option Bytes =
  match is_directory there.kind {
    True ↦
      Some
        Bytes
        (bytes_concat
          b"cannot overwrite directory "
          (around
            (shell_escape_always_bytes task.name)
            b" with non-directory "
            (shell_escape_always_bytes task.source)));
    False ↦
      match just_written task progress {
        False ↦ None Bytes;
        True ↦ Some Bytes (over_new_file task)
      }
  }

fn over_new_file (task : Task) : Bytes =
  bytes_concat
    b"will not overwrite just-created "
    (around
      (shell_escape_always_bytes task.name)
      b" with "
      (shell_escape_always_bytes task.source))

fn through_new_link (task : Task) : Bytes =
  bytes_concat
    b"will not copy "
    (around
      (shell_escape_always_bytes task.source)
      b" through just-created symlink "
      (shell_escape_always_bytes task.name))

fn are_same (source : Bytes) (name : Bytes) : Bytes =
  bytes_concat
    (around (shell_escape_always_bytes source) b" and " (shell_escape_always_bytes name))
    b" are the same file"

fn is_empty (name : Bytes) : Bool = eq_int (bytes_length name) 0

fn just_written (task : Task) (progress : Progress) : Bool =
  is_some Bool (written_as task progress)

fn just_linked (task : Task) (progress : Progress) : Bool =
  match written_as task progress {
    None ↦ False;
    Some link ↦ link
  }

-- Whether this run has made that name for an operand, and as a link.
fn written_as (task : Task) (progress : Progress) : Option Bool =
  match task.tree {
    Below _ _ _ _ ↦ None Bool;
    AsOperand ↦ find_written task.name progress.written
  }

fn find_written (name : Bytes) (written : List Written) : Option Bool =
  match written {
    Nil ↦ None Bool;
    Cons first rest ↦
      match first {
        MkWritten found link ↦
          match bytes_deceq_eq found name {
            True ↦ Some Bool link;
            False ↦ find_written name rest
          }
      }
  }
```

More than one kind of sameness counts. The octets of a file cannot go into the file
itself. But with `-b` and `--remove-destination` the copy is a new file, and only the
way to the source must stay. So another name of the file, or a link to it, may be
replaced, but not the name of the source, nor what it leads to if it is a link.

One name can also be reached in two ways: with a link `l` to `.`, `l/f` is `f`. If
the file has only one name, that is clear without another look. If it has more, the
tool asks whether both ways end with the same name in the same directory. With `-s`
it does not look through a link for that, as GNU does not. The new link then leads
to itself, and the text stays under the other name.

A copied link that has its own name again is refused, and so is one that would
replace the file it leads to. But if the name is another hard link to the same
link, nothing needs to be done. With `-b` nothing is lost in the last two cases,
and the link takes the place. `-l` has nothing to do in each of these cases.

```ken
data Meeting = Apart | OneFile | OneEntry | OtherName

fn is_one_file (meeting : Meeting) : Bool =
  match meeting {
    Apart ↦ False;
    OneFile ↦ True;
    OneEntry ↦ False;
    OtherName ↦ False
  }

-- How the source and what is in its way belong together.
proc meet_entry
      (tools : Tools)
      (task : Task)
      (standing : Standing)
      (progress : Progress)
      (go : Plan → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let
    answer : Meeting → HostIO FullAccess Progress =
      λmeeting. go (standing_plan tools.manner task standing meeting progress);
    found : HostIO FullAccess Meeting → HostIO FullAccess Progress =
      λlook_there. host_bind FullAccess Meeting Progress look_there answer;
    one_unless : HostIO FullAccess Bool → Meeting → HostIO FullAccess Progress =
      λtest.
        λotherwise.
          host_bind
            FullAccess
            Bool
            Progress
            test
            (λyes.
              answer
                (match yes {
                  True ↦ OneFile;
                  False ↦ otherwise
                }));
    same : Bool = same_file task.entry.identity standing.itself.identity
  in
    match is_link task.entry.kind {
      False ↦
        match making tools.manner {
          HardLinks ↦ answer (one_file_if same);
          SymbolicLinks ↦
            match bool_and same (replaces tools.manner) {
              False ↦ answer (one_file_if same);
              True ↦ found (meet_reached tools task)
            };
          Copies ↦
            match bool_and
              (same_file task.entry.identity standing.behind.identity)
              (bool_not (bool_and (replaces tools.manner) (is_link standing.itself.kind))) {
              False ↦ answer Apart;
              True ↦
                match replaces tools.manner {
                  False ↦ answer OneFile;
                  True ↦ found (meet_reached tools task)
                }
            }
        };
      True ↦
        match bool_and (makes_backup tools.manner) (bool_not tools.manner.what.hard) {
          True ↦
            match same {
              False ↦ answer Apart;
              True ↦ one_unless (is_same_entry task) Apart
            };
          False ↦
            match same {
              True ↦ one_unless (is_same_entry task) OtherName;
              False ↦
                match is_link standing.itself.kind {
                  True ↦ answer Apart;
                  False ↦
                    host_bind
                      FullAccess
                      (Result IOError Entry)
                      Progress
                      (follow_link tools.cap task.source)
                      (λled. answer (one_file_if (is_still standing.itself.identity led)))
                }
            }
        }
    }

fn one_file_if (same : Bool) : Meeting =
  match same {
    True ↦ OneFile;
    False ↦ Apart
  }

-- What a new file in the place of the copy would do to the source. Both names lead to one
-- file, and that of the copy is not a link.
proc meet_reached (tools : Tools) (task : Task) : HostIO FullAccess Meeting visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Meeting
    (look_at task.from.place)
    (λfound.
      match found {
        Err _ ↦ host_pure FullAccess Meeting OneFile;
        Ok entry ↦
          match bool_or
            (is_link entry.kind)
            (bool_not (bool_or (has_other_names entry) (makes_backup tools.manner))) {
            True ↦ host_pure FullAccess Meeting OneFile;
            False ↦
              host_bind
                FullAccess
                Bool
                Meeting
                (is_same_entry task)
                (λyes.
                  match yes {
                    True ↦ host_pure FullAccess Meeting OneFile;
                    False ↦ meet_through_links tools task
                  })
          }
      })

-- The same if GNU takes the two for different names of the file. It does not see that a
-- link leads to the same directory, removes the file, and then finds no source.
proc meet_through_links (tools : Tools) (task : Task) : HostIO FullAccess Meeting visits [FS] =
  match bool_and
    (is_copied_file tools.manner task)
    (bool_and
      (bool_not (makes_backup tools.manner))
      (bytes_deceq_eq (base_name task.source) (base_name task.name))) {
    False ↦ host_pure FullAccess Meeting Apart;
    True ↦
      host_bind
        FullAccess
        Bool
        Meeting
        (find_one
          (follow_spot tools (spot_above task.from))
          (follow_spot tools (spot_above task.at)))
        (λyes.
          host_pure
            FullAccess
            Meeting
            (match yes {
              True ↦ OneEntry;
              False ↦ Apart
            }))
  }

-- Whether the copy would have the name of the source in the same directory. GNU
-- looks through a link that was named as the directory of the copies, but not
-- through one that is a part of a name.
proc is_same_entry (task : Task) : HostIO FullAccess Bool visits [FS] =
  match bytes_deceq_eq (base_name task.source) (base_name task.name) {
    False ↦ host_pure FullAccess Bool False;
    True ↦ find_one (holder_of task.from.place) (holder_of task.at.place)
  }

proc carry_out
      (tools : Tools) (task : Task) (plan : Plan) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match plan {
    Refuse problem ↦ fail problem progress;
    RefuseOpened _ ↦ transfer tools task plan progress;
    DoNothing ↦ host_pure FullAccess Progress progress;
    Leave ↦ skipped tools.manner task progress;
    LeaveNewer ↦ leave_newer tools task progress;
    Ask there next ↦ ask tools task there progress (carry_out tools task next progress);
    SetAside numbering suffix next ↦
      set_aside
        tools
        task
        numbering
        suffix
        progress
        (λready. carry_out tools ready next progress);
    Create ↦
      match is_copied_file tools.manner task {
        True ↦ transfer tools task Create progress;
        False ↦ make_new tools task progress
      };
    Overwrite _ ↦ transfer tools task plan progress;
    Supplant told ↦
      match is_copied_file tools.manner task {
        True ↦ transfer tools task plan progress;
        False ↦ supplant tools task told progress
      };
    Share taken earlier ↦
      host_bind
        FullAccess
        Progress
        Progress
        (announce tools.manner (copy_line task) progress)
        (share_copy tools task taken earlier)
  }

proc skipped
      (manner : Manner) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  explain manner (around b"skipped " (shell_escape_always_bytes task.name) b"\n") progress

-- With `--preserve=links` the newer file counts as the copy of this source. So another
-- name of the source becomes another name of that file, also if a newer file has it.
proc leave_newer
      (tools : Tools) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    Progress
    Progress
    (skipped tools.manner task progress)
    (λdone.
      match earlier_copy tools.manner task done {
        None ↦ host_pure FullAccess Progress (with_copy tools.manner task done);
        Some earlier ↦ share_copy tools task True earlier done
      })
```

## The question

With `-i` the tool asks before a file goes, and reads a line of standard input. It
reads octet by octet, so that what follows the line is left for others. Any answer
that does not start with `y` or `Y` leaves the file, and then the exit is 1. That
is so at the end of the input too.

The question says if the file cannot be written. For a file the tool finds that
out by opening it. For anything else it goes by the mode: there it is only a
guess, and a directory is refused after the answer anyhow. Root may write to any
file, so for root the question never says it, as with GNU.

```ken
proc ask
      (tools : Tools)
      (task : Task)
      (there : Entry)
      (progress : Progress)
      (next : HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    Bool
    Progress
    (may_write tools (written_at tools task) there)
    (λwritable.
      host_bind
        FullAccess
        (Result IOError Unit)
        Progress
        (host_console
          FullAccess
          (Result IOError Unit)
          (write
            ConsoleStream.Stderr
            (around b"cp: " (question tools.manner task.name there writable) b"? ")))
        (λ_.
          host_bind
            FullAccess
            (Turn Reply Bool)
            Progress
            (repeat_turns FullAccess Reply Bool read_reply loop_doublings NoReply)
            (λread.
              match says_yes read {
                True ↦ next;
                False ↦ skipped tools.manner task ({progress | failed = True} : Progress)
              })))

fn question (manner : Manner) (name : Bytes) (there : Entry) (writable : Bool) : Bytes =
  let quoted : Bytes =
    shell_escape_always_bytes name
  in
    match writable {
      True ↦ bytes_concat b"overwrite " quoted;
      False ↦
        match bool_or manner.existing.forced manner.existing.removed {
          True ↦
            around
              (around b"replace " quoted b", overriding mode ")
              (mode_digits there)
              (around b" (" (mode_letters there) b")");
          False ↦
            around
              (around b"unwritable " quoted b" (mode ")
              (around (mode_digits there) b", " (mode_letters there))
              b"); try anyway"
        }
    }

fn mode_digits (entry : Entry) : Bytes =
  match mode_bits_from_int (entry_mode entry) {
    None ↦ b"";
    Some mode ↦ last_four (bytes_concat b"0000" (mode_octal mode))
  }

fn last_four (digits : Bytes) : Bytes = without_first (sub_int (bytes_length digits) 4) digits

-- Without the letter for the kind of file.
fn mode_letters (entry : Entry) : Bytes =
  match mode_bits_from_int (entry_mode entry) {
    None ↦ b"";
    Some mode ↦ without_first 1 (mode_symbolic FileKind.KFile mode)
  }

fn without_first (count : Int) (text : Bytes) : Bytes =
  match bytes_slice text count (sub_int (bytes_length text) count) {
    None ↦ b"";
    Some rest ↦ rest
  }

-- Where a file that is there is written into. The way through a link is by its path from the
-- working directory.
fn written_at (tools : Tools) (task : Task) : Spot =
  match task.linked {
    True ↦ by_path tools task.at.whole;
    False ↦ task.at
  }

proc may_write
      (tools : Tools) (at : Spot) (there : Entry)
    : HostIO FullAccess Bool
    visits [FS] =
  match tools.by_root {
    True ↦ host_pure FullAccess Bool True;
    False ↦
      match at.place {
        MkPlace cap asked ↦ may_user_write cap asked there
      }
  }

proc may_user_write
      (cap : Cap FullAccess) (name : Bytes) (there : Entry)
    : HostIO FullAccess Bool
    visits [FS] =
  match there.kind {
    Link ↦ host_pure FullAccess Bool True;
    Directory ↦ host_pure FullAccess Bool (is_writable_by_some there);
    Special ↦ host_pure FullAccess Bool (is_writable_by_some there);
    Regular ↦
      host_bind
        FullAccess
        (Result FileError (ResourceBracketResult Unit Unit))
        Bool
        (withResource
          FullAccess
          Unit
          Unit
          cap
          name
          ResourceOpenMode.ResourceWriteExisting
          (λ_. as_error Unit (host_pure FullAccess Unit MkUnit)))
        (λopened.
          host_pure
            FullAccess
            Bool
            (match opened {
              Ok _ ↦ True;
              Err failure ↦ bool_not (is_forbidden (cause_of failure))
            }))
  }

fn is_writable_by_some (entry : Entry) : Bool =
  bool_or (has_bit 128 entry) (bool_or (has_bit 16 entry) (has_bit 2 entry))

fn has_bit (bit : Int) (entry : Entry) : Bool =
  eq_int (mod_int (div_int (entry_mode entry) bit) 2) 1

-- EPERM, EACCES and EROFS.
fn is_forbidden (cause : IOError) : Bool =
  bool_or (is_errno 13 cause) (bool_or (is_errno 1 cause) (is_errno 30 cause))

-- What a line said so far.
data Reply = NoReply | Affirmed | Declined

proc read_reply (reply : Reply) : HostIO FullAccess (Turn Reply Bool) visits [Console] =
  host_bind
    FullAccess
    InputChunk
    (Turn Reply Bool)
    (readStdinUpTo FullAccess 1)
    (λread.
      host_pure
        FullAccess
        (Turn Reply Bool)
        (match read {
          InputEnd ↦ Done Reply Bool (is_yes reply);
          InputFailed _ ↦ Done Reply Bool (is_yes reply);
          InputOctets octet ↦
            match octet {
              b"\n" ↦ Done Reply Bool (is_yes reply);
              _ ↦
                Again
                  Reply
                  Bool
                  (match reply {
                    NoReply ↦ first_reply octet;
                    Affirmed ↦ Affirmed;
                    Declined ↦ Declined
                  })
            }
        }))

fn first_reply (octet : Bytes) : Reply =
  match octet {
    b"y" ↦ Affirmed;
    b"Y" ↦ Affirmed;
    _ ↦ Declined
  }

fn is_yes (reply : Reply) : Bool =
  match reply {
    NoReply ↦ False;
    Affirmed ↦ True;
    Declined ↦ False
  }

fn says_yes (read : Turn Reply Bool) : Bool =
  match read {
    Done yes ↦ yes;
    Again _ ↦ False
  }
```

## Backups

With `-b` the old file gets another name, so its contents never leave the disk, and
its other names keep them. **The copy is made first**, [under a spare
name](#in-the-place-of-a-file). Only when it is whole does the old file get the
name of the backup, and the copy the name that is free now. So a copy that fails
changes nothing: the old file has its name, and an older backup is still there. A
run that is killed between the two renames leaves the old file as the backup.

`Capability.Filesystem.Backup` chooses the name: that of the file with the suffix,
or with a number, `a.~3~` after `a.~2~`. A backup with the suffix replaces an older one. **A backup with a number
never does.** The numbers come from a listing of the directory, and it may not be
open for reading, or another run may have taken the number since. So the tool looks
at the name just before the rename, and says `File exists` if something is there.

If the source itself has the name of the backup, nothing is copied. The same is
true if `-s` would make a link to a link that leads to the file with that name:
the backup would take its place.

A directory in the place of a file is made under its own name, after the file was
renamed. If it cannot be made, the file gets its name back. An older backup with
the suffix is gone then. That is also so in the one case in which a file loses it:
if the last of the two renames fails.

The file cannot get its name back if it was a link on the way to itself. With a
link `cur` to `.`, `cp -bT f cur/cur` renames `cur`, and then `cur/cur` leads
nowhere. The tool says so and leaves the link as `cur~`, as GNU does.

```ken
-- Chooses the name of the backup, and renames nothing yet.
proc set_aside
      (tools : Tools)
      (task : Task)
      (numbering : Numbering)
      (suffix : Bytes)
      (progress : Progress)
      (next : Task → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    Bool
    Progress
    (is_backup_of tools task numbering suffix)
    (λsource_goes.
      match source_goes {
        True ↦ fail (might_destroy task) progress;
        False ↦
          host_bind
            FullAccess
            OldName
            Progress
            (match task.at.place {
              MkPlace cap asked ↦ backup_name FullAccess cap numbering suffix asked
            })
            (λbackup. next ({task | aside = Some OldName backup} : Task))
      })

fn might_destroy (task : Task) : Bytes =
  bytes_concat
    (around b"backing up " (shell_escape_always_bytes task.name) b" might destroy source;  ")
    (bytes_concat (shell_escape_always_bytes task.source) b" not copied")

-- Whether the source would be replaced by the backup: it has that name, or `-s` makes a
-- link to a link that leads there.
proc is_backup_of
      (tools : Tools) (task : Task) (numbering : Numbering) (suffix : Bytes)
    : HostIO FullAccess Bool
    visits [FS] =
  let backup : Spot =
    spot_beside task.at suffix
  in
    match is_numbered numbering {
      True ↦ host_pure FullAccess Bool False;
      False ↦
        match bytes_deceq_eq (base_name task.source) (base_name backup.whole) {
          False ↦
            match bool_or (bool_not tools.manner.what.symbolic) (has_other_names task.entry) {
              True ↦ host_pure FullAccess Bool False;
              False ↦
                host_bind
                  FullAccess
                  (Result IOError Entry)
                  Bool
                  (look_at backup.place)
                  (λitself. host_pure FullAccess Bool (is_still task.entry.identity itself))
            };
          True ↦
            host_bind
              FullAccess
              (Result IOError Entry)
              Bool
              (look_at backup.place)
              (λitself.
                match is_still task.entry.identity itself {
                  True ↦ host_pure FullAccess Bool True;
                  False ↦
                    host_bind
                      FullAccess
                      (Result IOError Entry)
                      Bool
                      (follow_spot tools backup)
                      (λled. host_pure FullAccess Bool (is_still task.entry.identity led))
                })
        }
    }

fn spot_beside (spot : Spot) (suffix : Bytes) : Spot =
  match spot.place {
    MkPlace cap asked ↦ spot_in cap (bytes_concat asked suffix) (bytes_concat spot.whole suffix)
  }

fn cannot_backup (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot backup " (because name cause)

-- Why the old file cannot get that name, if it must be a new one and something has it. The
-- answer is a message.
proc name_taken
      (cap : Cap FullAccess) (name : Bytes) (backup : OldName)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    Bool
    (Option Bytes)
    (name_is_taken FullAccess cap backup)
    (λtaken.
      host_pure
        FullAccess
        (Option Bytes)
        (match taken {
          False ↦ None Bytes;
          True ↦ Some Bytes (cannot_backup name IOError.AlreadyExists)
        }))

-- Gives the old file the name of its backup. The error is a message.
proc move_aside
      (task : Task) (backup : OldName)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match task.at.place {
    MkPlace cap asked ↦
      host_bind
        FullAccess
        (Option Bytes)
        (Option Bytes)
        (name_taken cap task.name backup)
        (λproblem.
          match problem {
            Some _ ↦ host_pure FullAccess (Option Bytes) problem;
            None ↦
              match backup {
                MkOldName chosen _ ↦
                  told_failure
                    (cannot_backup task.name)
                    (rename_file FullAccess cap asked chosen)
              }
          })
  }

-- Gives the old file its name back. The error is a message.
proc move_back (task : Task) (backup : OldName) : HostIO FullAccess (Option Bytes) visits [FS] =
  match backup {
    MkOldName name _ ↦
      told_failure
        (λcause. bytes_concat b"cannot un-backup " (because task.name cause))
        (match task.at.place {
          MkPlace cap asked ↦ rename_file FullAccess cap name asked
        })
  }

-- The path of the backup with the directory as it was typed.
fn as_shown (task : Task) (backup : Bytes) : Bytes =
  match bytes_deceq_eq (asked_of task.at.place) task.name {
    True ↦ backup;
    False ↦ inside (dir_name task.name) (base_name backup)
  }
```

## A file

The `-v` line comes before the files are opened, as with GNU, so it is there even
if the copy then fails. The checks above come before the line, and what they
refuse has none. The source is opened first. If that fails, the other file is not
touched, not even under `-f` or `--remove-destination`.

What happens between opening and closing is told by an `Outcome`, and reported
when the files are closed. A copy can be whole and still have a failure to report:
its mode or its times.

```ken
const copied : Outcome = {replaced = False, whole = True, problem = None Bytes, unread = False}

fn trouble (problem : Bytes) : Outcome =
  {replaced = False, whole = False, problem = Some Bytes problem, unread = False}

proc transfer
      (tools : Tools) (task : Task) (plan : Plan) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    Progress
    Progress
    (announce tools.manner (copy_line task) progress)
    (λannounced.
      host_bind
        FullAccess
        Outcome
        Progress
        (from_source tools task plan)
        (λoutcome.
          host_bind
            FullAccess
            Progress
            Progress
            (tell_outcome tools.manner task outcome announced)
            (λafterwards.
              match outcome.problem {
                Some message ↦ fail message afterwards;
                None ↦
                  host_pure
                    FullAccess
                    Progress
                    (with_copy tools.manner task (with_written task False afterwards))
              })))

-- The line of `--debug` has GNU's words for a plain copy: no operation of the system that
-- copies, no blocks that two files share, and no holes.
proc tell_outcome
      (manner : Manner) (task : Task) (outcome : Outcome) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  host_bind
    FullAccess
    Progress
    Progress
    (told_removal manner task outcome.replaced progress)
    (λdone.
      match bool_and outcome.whole (bool_not manner.contents.omitted) {
        False ↦ host_pure FullAccess Progress done;
        True ↦ explain manner b"copy offload: avoided, reflink: no, sparse detection: no\n" done
      })

proc told_removal
      (manner : Manner) (task : Task) (removed : Bool) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match bool_and removed (bool_not (is_some OldName task.aside)) {
    False ↦ host_pure FullAccess Progress progress;
    True ↦
      announce manner (around b"removed " (shell_escape_always_bytes task.name) b"\n") progress
  }

proc from_source
      (tools : Tools) (task : Task) (plan : Plan)
    : HostIO FullAccess Outcome
    visits [FS, Clock] =
  let source : Bytes =
    task.source
  in
    with_file
      task.from.place
      ResourceOpenMode.ResourceRead
      (λcause.
        host_pure
          FullAccess
          Outcome
          (trouble
            (bytes_concat
              (around b"cannot open " (shell_escape_always_bytes source) b" for reading: ")
              (io_error_text cause))))
      (error_reading source)
      (λinput.
        with_entry
          input
          source
          (λnow.
            match same_file task.entry.identity now.identity {
              False ↦ host_pure FullAccess Outcome (trouble (was_replaced source));
              True ↦ to_name tools {task | entry = now} input plan
            }))

-- Goes on with what an open file is. `name` is for the message if that is not
-- known.
proc with_entry
      (file : Resource ResourceKind.FsHandle)
      (name : Bytes)
      (go_on : Entry → HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    (Result Bytes Entry)
    Outcome
    (describe file)
    (λdescribed.
      match described {
        Err why ↦ host_pure FullAccess Outcome (trouble (cannot_examine name why));
        Ok entry ↦ go_on entry
      })

proc to_name
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle) (plan : Plan)
    : HostIO FullAccess Outcome
    visits [FS, Clock] =
  match plan {
    Refuse problem ↦ host_pure FullAccess Outcome (trouble problem);
    RefuseOpened problem ↦ host_pure FullAccess Outcome (trouble problem);
    Create ↦ to_free_name tools task input;
    Overwrite there ↦ to_existing_file tools task input there;
    Supplant _ ↦ in_its_place tools task input;
    DoNothing ↦ host_pure FullAccess Outcome copied;
    Leave ↦ host_pure FullAccess Outcome copied;
    LeaveNewer ↦ host_pure FullAccess Outcome copied;
    Ask _ _ ↦ host_pure FullAccess Outcome copied;
    SetAside _ _ _ ↦ host_pure FullAccess Outcome copied;
    Share _ _ ↦ host_pure FullAccess Outcome copied
  }

-- Opens a file for `body` and closes it. `unopened` answers for a file that does
-- not open, and `unclosed` is the message for one that does not close.
proc with_file
      (place : Place FullAccess)
      (mode : ResourceOpenMode)
      (unopened : IOError → HostIO FullAccess Outcome)
      (unclosed : Bytes → Bytes)
      (body : Resource ResourceKind.FsHandle → HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult Outcome Outcome))
    Outcome
    (match place {
      MkPlace cap asked ↦
        withResource
          FullAccess
          Outcome
          Outcome
          cap
          asked
          mode
          (λfile. as_error Outcome (body file))
    })
    (λdone.
      match done {
        Err failure ↦ unopened (cause_of failure);
        Ok bracket ↦
          host_pure
            FullAccess
            Outcome
            (match bracket_end Outcome bracket {
              MkEnd answer unreleased ↦
                match unreleased {
                  None ↦
                    match answer {
                      None ↦ trouble (unclosed b"Unrecognized error");
                      Some outcome ↦ outcome
                    };
                  Some e ↦
                    match answer {
                      None ↦ trouble (unclosed (resource_reason e));
                      Some outcome ↦ or_else outcome (unclosed (resource_reason e))
                    }
                }
            })
      })

-- An earlier failure is the one that is reported.
fn or_else (outcome : Outcome) (message : Bytes) : Outcome =
  match outcome.problem {
    Some _ ↦ ({outcome | whole = False} : Outcome);
    None ↦ trouble message
  }

fn or_note (outcome : Outcome) (message : Bytes) : Outcome =
  match outcome.problem {
    Some _ ↦ outcome;
    None ↦ ({outcome | problem = Some Bytes message} : Outcome)
  }

-- Goes on only if nothing has failed.
proc and_then
      (action : HostIO FullAccess Outcome) (next : HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    Outcome
    Outcome
    action
    (λoutcome.
      match outcome.problem {
        Some _ ↦ host_pure FullAccess Outcome outcome;
        None ↦ next
      })
```

## In the place of a file

Where something else takes the place of a file, it is made under a spare name in
the same directory and then renamed over the old one. So at no moment is the name
missing, and if the copy fails, the old file is still there. The spare name is
`.cp-` and 16 random letters. A run that is killed before the rename leaves the
old file, and the spare name beside it. With `-b` the old file gets [its other
name](#backups) just before that, so there the name is missing for a moment.

GNU removes the file first with `--remove-destination`, `-f` and
`--preserve=links`, and for a copied link, pipe or device. If the copy fails then,
the old file is lost, and that is [a divergence](#divergences-from-gnu).

A rename does nothing if both names are hard links to one file already, and then the
spare name is still there. So it is removed at the end in any case. The spare name
is asked for in the open directory, as the copy is. Where there is none, it is in the
directory by its path without links: with `-b`, a link on the way to the old file can
be that file itself, and then the way is gone.

```ken
-- Makes something under the spare name, and puts it in its place. The error is a message.
proc through_spare
      (tools : Tools)
      (task : Task)
      (make : Spot → HostIO FullAccess (Option Bytes))
      (message : IOError → Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    Spot
    (Option Bytes)
    (spare_for tools task)
    (λspare.
      host_bind
        FullAccess
        (Option Bytes)
        (Option Bytes)
        (make spare)
        (λproblem.
          match problem {
            Some _ ↦ host_pure FullAccess (Option Bytes) problem;
            None ↦ renamed_into_place task spare message
          }))

-- The spare name lies in the directory of the copy, and is asked for as the copy is.
proc spare_for (tools : Tools) (task : Task) : HostIO FullAccess Spot visits [FS] =
  let directory : Spot =
    spot_above task.at
  in
    match is_inside task.side {
      True ↦ host_pure FullAccess Spot (spot_below directory tools.site.spare);
      False ↦ spare_by_path tools directory.whole
    }

proc spare_by_path (tools : Tools) (directory : Bytes) : HostIO FullAccess Spot visits [FS] =
  match bytes_deceq_eq directory tools.site.place {
    True ↦ host_pure FullAccess Spot (by_path tools (inside directory tools.site.spare));
    False ↦
      host_bind
        FullAccess
        Bytes
        Spot
        (real_path tools.cap tools.site.working directory)
        (λreal. host_pure FullAccess Spot (by_path tools (inside real tools.site.spare)))
  }

proc renamed_into_place
      (task : Task) (spare : Spot) (message : IOError → Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Option Bytes)
    (Option Bytes)
    (match task.aside {
      None ↦ take_place task spare message;
      Some backup ↦ after_backup task backup (take_place task spare message)
    })
    (λfailure.
      host_bind
        FullAccess
        Unit
        (Option Bytes)
        (without_spare spare)
        (λ_. host_pure FullAccess (Option Bytes) failure))

proc take_place
      (task : Task) (spare : Spot) (message : IOError → Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match spare.place {
    MkPlace cap asked ↦
      told_failure message (rename_file FullAccess cap asked (asked_of task.at.place))
  }

-- Renames the old file, and gives it its name back if the new one does not get there.
proc after_backup
      (task : Task) (backup : OldName) (place : HostIO FullAccess (Option Bytes))
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Option Bytes)
    (Option Bytes)
    (move_aside task backup)
    (λunmoved.
      match unmoved {
        Some _ ↦ host_pure FullAccess (Option Bytes) unmoved;
        None ↦
          host_bind
            FullAccess
            (Option Bytes)
            (Option Bytes)
            place
            (λunplaced.
              match unplaced {
                None ↦ host_pure FullAccess (Option Bytes) unplaced;
                Some problem ↦
                  host_bind
                    FullAccess
                    (Option Bytes)
                    (Option Bytes)
                    (move_back task backup)
                    (λstuck.
                      host_pure
                        FullAccess
                        (Option Bytes)
                        (Some
                          Bytes
                          (match stuck {
                            None ↦ problem;
                            Some more ↦ around problem b"\ncp: " more
                          })))
              })
      })

proc without_spare (spare : Spot) : HostIO FullAccess Unit visits [FS] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Unit
    (host_fs
      FullAccess
      (Result FileError Unit)
      (match spare.place {
        MkPlace cap asked ↦ remove_file FullAccess cap asked
      }))
    (λ_. host_pure FullAccess Unit MkUnit)

-- A copy that is whole takes the place, also if its mode or its times are wrong.
proc in_its_place
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle)
    : HostIO FullAccess Outcome
    visits [FS] =
  let message : IOError → Bytes =
    match task.aside {
      None ↦ cannot_remove task.name;
      Some _ ↦ cannot_create task.name
    }
  in
    host_bind
      FullAccess
      Spot
      Outcome
      (spare_for tools task)
      (λspare.
        host_bind
          FullAccess
          Outcome
          Outcome
          (to_spare_file
            tools
            {task | at = spare}
            input
            (λcause.
              host_pure
                FullAccess
                Outcome
                (trouble (not_made_beside task (cannot_create task.name) cause))))
          (λoutcome.
            match outcome.whole {
              False ↦
                host_bind
                  FullAccess
                  Unit
                  Outcome
                  (without_spare spare)
                  (λ_. host_pure FullAccess Outcome outcome);
              True ↦
                host_bind
                  FullAccess
                  (Option Bytes)
                  Outcome
                  (renamed_into_place task spare message)
                  (λproblem.
                    host_pure
                      FullAccess
                      Outcome
                      (match problem {
                        None ↦ ({outcome | replaced = True} : Outcome);
                        Some text ↦ trouble text
                      }))
            }))

proc to_spare_file
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (unmade : IOError → HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS] =
  match must_share_blocks tools.manner {
    True ↦ host_pure FullAccess Outcome (trouble (cannot_clone task));
    False ↦ to_new_file tools task input unmade
  }

-- Who may not make a new name in a directory may not remove or rename the old one either,
-- and GNU says that. EPERM is not among the reasons: a file system without links gives it.
fn not_made_beside (task : Task) (otherwise : IOError → Bytes) (cause : IOError) : Bytes =
  match bool_or (is_errno 13 cause) (is_errno 30 cause) {
    False ↦ otherwise cause;
    True ↦
      match task.aside {
        None ↦ cannot_remove task.name cause;
        Some _ ↦ cannot_backup task.name cause
      }
  }
```

## Links

A copied link has the text of its source, and Ken does not look at where that
leads. With `-s` the text is SOURCE as it was typed. Unless that is an absolute
path, GNU makes such a link only in the working directory, because the text
would lead elsewhere from another one.

`-l` gives a file a second name. The host gives it to the entry that a path names.
So if SOURCE is a link and is to be followed, the tool looks for the path of the
file first.

With `-p` or `-a` a copied link gets the owner and the times of its source, and one
that `-s` makes gets the times of the file. A hard link has them already.

```ken
proc make_new
      (tools : Tools) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let message : IOError → Bytes =
    cannot_link tools.manner task
  in
    host_bind
      FullAccess
      Progress
      Progress
      (announce tools.manner (copy_line task) progress)
      (λannounced.
        host_bind
          FullAccess
          (Option Bytes)
          Progress
          (match names_itself task.name {
            True ↦ host_pure FullAccess (Option Bytes) (Some Bytes (message IOError.NotFound));
            False ↦ make_link tools task message task.at
          })
          (λproblem. after_link tools task problem announced))

-- The same in the place of what is there. `told` says that `-v` speaks of the removal.
proc supplant
      (tools : Tools) (task : Task) (told : Bool) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let
    usual : IOError → Bytes = cannot_link tools.manner task;
    unmade : IOError → Bytes =
      match bool_or told (is_some OldName task.aside) {
        True ↦ not_made_beside task usual;
        False ↦ usual
      };
    unplaced : IOError → Bytes =
      match told {
        True ↦ cannot_remove task.name;
        False ↦ usual
      }
  in
    host_bind
      FullAccess
      Progress
      Progress
      (announce tools.manner (copy_line task) progress)
      (λannounced.
        host_bind
          FullAccess
          (Option Bytes)
          Progress
          (through_spare tools task (make_link tools task unmade) unplaced)
          (λproblem.
            host_bind
              FullAccess
              Progress
              Progress
              (told_removal
                tools.manner
                task
                (bool_and told (bool_not (is_some Bytes problem)))
                announced)
              (after_link tools task problem)))

-- Makes the link at that path, and says why if that fails.
proc make_link
      (tools : Tools) (task : Task) (message : IOError → Bytes) (at : Spot)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match making tools.manner {
    HardLinks ↦
      host_bind
        FullAccess
        (Result Bytes Bytes)
        (Option Bytes)
        (file_to_link tools task)
        (λready.
          match ready {
            Err problem ↦ host_pure FullAccess (Option Bytes) (Some Bytes problem);
            Ok existing ↦
              told_failure message (create_hard_link FullAccess tools.cap existing at.whole)
          });
    SymbolicLinks ↦
      host_bind
        FullAccess
        Bool
        (Option Bytes)
        (match starts_in_slash task.source {
          True ↦ host_pure FullAccess Bool False;
          False ↦ is_elsewhere tools.cap task.at.whole
        })
        (λelsewhere.
          match elsewhere {
            False ↦ told_failure message (symbolic_link task.source at);
            True ↦
              host_pure
                FullAccess
                (Option Bytes)
                (Some
                  Bytes
                  (bytes_concat
                    (shell_escape_bytes task.name)
                    b": can make relative symbolic links only in current directory"))
          });
    Copies ↦
      host_bind
        FullAccess
        (Result FileError Bytes)
        (Option Bytes)
        (host_fs
          FullAccess
          (Result FileError Bytes)
          (match task.from.place {
            MkPlace cap asked ↦ read_link FullAccess cap asked
          }))
        (λtext.
          match text {
            Err failure ↦
              host_pure
                FullAccess
                (Option Bytes)
                (Some
                  Bytes
                  (bytes_concat
                    b"cannot read symbolic link "
                    (because task.source (cause_of failure))));
            Ok target ↦ told_failure message (symbolic_link target at)
          })
  }

proc symbolic_link
      (text : Bytes) (at : Spot)
    : FS FullAccess (Result FileError Unit)
    visits [FS] =
  match at.place {
    MkPlace cap asked ↦ create_symbolic_link FullAccess cap text asked
  }

-- The message for an operation that failed.
proc told_failure
      (message : IOError → Bytes) (operation : FS FullAccess (Result FileError Unit))
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError Unit)
    (Option Bytes)
    (host_fs FullAccess (Result FileError Unit) operation)
    (λdone.
      host_pure
        FullAccess
        (Option Bytes)
        (match done {
          Ok _ ↦ None Bytes;
          Err failure ↦ Some Bytes (message (cause_of failure))
        }))

fn cannot_link (manner : Manner) (task : Task) (cause : IOError) : Bytes =
  match making manner {
    HardLinks ↦ cannot_share task.source task.name cause;
    SymbolicLinks ↦
      bytes_concat
        (around b"cannot create symbolic link " (shell_escape_always_bytes task.name) b" to ")
        (because task.source cause);
    Copies ↦ bytes_concat b"cannot create symbolic link " (because task.name cause)
  }

fn cannot_share (existing : Bytes) (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (around b"cannot create hard link " (shell_escape_always_bytes name) b" to ")
    (because existing cause)

-- Whether that name is in another directory than the working one. If its directory
-- is not there, making the link says so.
proc is_elsewhere (cap : Cap FullAccess) (name : Bytes) : HostIO FullAccess Bool visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Bool
    (follow cap (dir_name name))
    (λfound.
      match found {
        Err _ ↦ host_pure FullAccess Bool False;
        Ok directory ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Bool
            (look cap b".")
            (λhere. host_pure FullAccess Bool (bool_not (is_still directory.identity here)))
      })

-- The path of the entry that gets the second name. The error is a message.
proc file_to_link
      (tools : Tools) (task : Task)
    : HostIO FullAccess (Result Bytes Bytes)
    visits [FS] =
  match is_link task.entry.kind {
    True ↦ host_pure FullAccess (Result Bytes Bytes) (Ok Bytes Bytes task.source);
    False ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        (Result Bytes Bytes)
        (look tools.cap task.source)
        (λfound.
          match found {
            Err cause ↦
              host_pure
                FullAccess
                (Result Bytes Bytes)
                (Err Bytes Bytes (cannot_share task.source task.name cause));
            Ok entry ↦
              match is_link entry.kind {
                False ↦ host_pure FullAccess (Result Bytes Bytes) (Ok Bytes Bytes task.source);
                True ↦ path_behind tools task.source
              }
          })
  }

proc path_behind
      (tools : Tools) (path : Bytes)
    : HostIO FullAccess (Result Bytes Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Bytes)
    (Result Bytes Bytes)
    (path_without_links FullAccess tools.cap tools.site.working path)
    (λanswer.
      host_pure
        FullAccess
        (Result Bytes Bytes)
        (match answer {
          Err cause ↦ Err Bytes Bytes (cannot_stat path cause);
          Ok found ↦ Ok Bytes Bytes found
        }))

proc after_link
      (tools : Tools) (task : Task) (problem : Option Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match problem {
    Some message ↦ fail message progress;
    None ↦
      let done : Progress =
        with_copy
          tools.manner
          task
          (with_written
            task
            (bool_or (bool_not tools.manner.what.hard) (is_link task.entry.kind))
            progress)
      in
        host_bind
          FullAccess
          (Option Bytes)
          Progress
          (or_next
            (match bool_and tools.manner.kept.owner (copies_itself tools.manner) {
              False ↦ host_pure FullAccess (Option Bytes) (None Bytes);
              True ↦
                give_owner tools LinkItself (shell_escape_bytes task.name) task.at task.entry
            })
            (match bool_and tools.manner.kept.times (bool_not tools.manner.what.hard) {
              False ↦ host_pure FullAccess (Option Bytes) (None Bytes);
              True ↦ give_times False task.name task.at task.entry
            }))
          (λfailure. reported failure done)
  }

fn copies_itself (manner : Manner) : Bool =
  match making manner {
    HardLinks ↦ False;
    SymbolicLinks ↦ False;
    Copies ↦ True
  }

-- Goes on only if nothing has failed. The answer is the message for a failure.
proc or_next
      (action : HostIO FullAccess (Option Bytes)) (next : HostIO FullAccess (Option Bytes))
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Option Bytes)
    (Option Bytes)
    action
    (λproblem.
      match problem {
        None ↦ next;
        Some _ ↦ host_pure FullAccess (Option Bytes) problem
      })
```

## Two names of one file

With `--preserve=links` two names of one file in the source become two names of one
copy, also if they are in different directories or different operands. So the tool
remembers each copy under the identity of its source, and gives it a second name
when it meets that file again. It remembers only files that can turn up again:
those with more than one name, and those to which links are followed. If both copies
are made in the open directory, the second name is made there too. Else both are named
by their paths: with `--parents`, one of them can lie behind a link.

A tree can have many such files. They are kept in a tree of their own that is
searched by the digits of the inode number, the last one first. Inode numbers often
follow one another. Their last digits still differ, so that this tree does not
become a list.

```ken
fn earlier_copy (manner : Manner) (task : Task) (progress : Progress) : Option Copied =
  match may_return manner task {
    False ↦ None Copied;
    True ↦ find_copy task.entry.identity (digits_of task.entry.identity) progress.copies
  }

fn with_copy (manner : Manner) (task : Task) (progress : Progress) : Progress =
  match may_return manner task {
    False ↦ progress;
    True ↦
      ({progress | copies = shelve task.entry.identity (MkCopied task.name task.at task.side) (digits_of
        task.entry.identity) progress.copies} : Progress)
  }

-- Whether the file can turn up again, and a second name is to be kept. Without an
-- inode number that cannot be told.
fn may_return (manner : Manner) (task : Task) : Bool =
  match bool_and manner.kept.links (bool_not manner.what.hard) {
    False ↦ False;
    True ↦
      match task.entry.identity {
        MkIdentity _ _ inode ↦
          bool_and
            (is_some Int inode)
            (bool_or (has_other_names task.entry) (follows manner task.tree))
      }
  }

fn digits_of (identity : Identity) : Int =
  match identity {
    MkIdentity _ _ inode ↦
      match inode {
        None ↦ 0;
        Some number ↦ number
      }
  }

fn find_copy (identity : Identity) (digits : Int) (shelf : Shelf) : Option Copied =
  match shelf {
    NoCopies ↦ None Copied;
    Shelved known copy even odd ↦
      match same_file known identity {
        True ↦ Some Copied copy;
        False ↦
          match eq_int (mod_int digits 2) 0 {
            True ↦ find_copy identity (div_int digits 2) even;
            False ↦ find_copy identity (div_int digits 2) odd
          }
      }
  }

fn shelve (identity : Identity) (copy : Copied) (digits : Int) (shelf : Shelf) : Shelf =
  match shelf {
    NoCopies ↦ Shelved identity copy NoCopies NoCopies;
    Shelved known earlier even odd ↦
      match same_file known identity {
        True ↦ shelf;
        False ↦
          match eq_int (mod_int digits 2) 0 {
            True ↦ Shelved known earlier (shelve identity copy (div_int digits 2) even) odd;
            False ↦ Shelved known earlier even (shelve identity copy (div_int digits 2) odd)
          }
      }
  }

-- Gives the copy that was made earlier another name. `taken` says that something has it.
proc share_copy
      (tools : Tools) (task : Task) (taken : Bool) (earlier : Copied) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  let
    unshared : IOError → Bytes =
      match earlier {
        MkCopied name _ _ ↦ cannot_share name task.name
      };
    message : IOError → Bytes =
      match task.aside {
        None ↦ unshared;
        Some _ ↦ not_made_beside task unshared
      };
    share : Shared → Spot → HostIO FullAccess (Option Bytes) =
      λexisting. λat. told_failure message (second_name tools existing at)
  in
    host_bind
      FullAccess
      (Result Bytes Shared)
      Progress
      (copy_to_share tools task earlier)
      (λready.
        match ready {
          Err problem ↦ fail problem progress;
          Ok existing ↦
            host_bind
              FullAccess
              (Option Bytes)
              Progress
              (match taken {
                False ↦ share existing task.at;
                True ↦ through_spare tools task (share existing) message
              })
              (λproblem.
                match problem {
                  Some text ↦ fail text progress;
                  None ↦
                    told_removal
                      tools.manner
                      task
                      taken
                      (with_written task (is_link task.entry.kind) progress)
                })
        })
```

With `-s` the earlier copy is a link. If links are followed, GNU gives the second
name not to that link but to what it leads to, and that is the source.

```ken
proc copy_to_share
      (tools : Tools) (task : Task) (earlier : Copied)
    : HostIO FullAccess (Result Bytes Shared)
    visits [FS] =
  match bool_and tools.manner.what.symbolic (follows tools.manner task.tree) {
    True ↦
      host_bind
        FullAccess
        (Result Bytes Bytes)
        (Result Bytes Shared)
        (file_to_link tools task)
        (λready.
          host_pure
            FullAccess
            (Result Bytes Shared)
            (match ready {
              Err problem ↦ Err Bytes Shared problem;
              Ok path ↦ Ok Bytes Shared (ByPath path)
            }));
    False ↦
      host_pure
        FullAccess
        (Result Bytes Shared)
        (Ok Bytes Shared (shared_with earlier task.side))
  }

-- The entry that gets a second name: both names lie in the open directory of the copies, or
-- the paths from the working directory are used.
data Shared = InDirectory Bytes | ByPath Bytes

fn shared_with (earlier : Copied) (side : Side) : Shared =
  match earlier {
    MkCopied _ spot made ↦
      match bool_and (is_inside made) (is_inside side) {
        True ↦ InDirectory (asked_of spot.place);
        False ↦ ByPath spot.whole
      }
  }

fn is_inside (side : Side) : Bool =
  match side {
    Inside ↦ True;
    Outside ↦ False;
    Opening ↦ False
  }

proc second_name
      (tools : Tools) (existing : Shared) (at : Spot)
    : FS FullAccess (Result FileError Unit)
    visits [FS] =
  match existing {
    ByPath path ↦ create_hard_link FullAccess tools.cap path at.whole;
    InDirectory name ↦
      match at.place {
        MkPlace cap asked ↦ create_hard_link FullAccess cap name asked
      }
  }
```

## A new file

Ken cannot create a file with a mode of its choice. The host uses 666 without the
bits of the mask, or 600 for a private file. So a file starts as a private one if
its copy will be open to nobody else, or if its mode is to be kept exactly. In the
other case only a new file with 666 shows what the mask is.

The file is created empty, and only if the name is still free. Then it gets its
mode, and that goes by name, which can lead to another file by then. So the tool
asks the file that it holds open. Only if that file has the right mode, and the
name still leads to it, do the first octets go in. The mode alone would not show
that the name leads elsewhere. The name alone would not show that the mode went to
this file.

Some file systems keep no modes. If the mode of the source is to be kept and cannot
be given, the tool copies the contents all the same and then reports it, as GNU
does: the file has started as a private one. In the other cases it stops.

```ken
proc to_free_name
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle)
    : HostIO FullAccess Outcome
    visits [FS] =
  match must_share_blocks tools.manner {
    True ↦ host_pure FullAccess Outcome (trouble (cannot_clone task));
    False ↦ to_new_file tools task input (not_created tools task)
  }

-- `unmade` answers for a file that cannot be made.
proc to_new_file
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (unmade : IOError → HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS] =
  let name : Bytes =
    task.name
  in
    with_file
      task.at.place
      (ResourceOpenMode.ResourceWriteCreate
        (match starts_private tools.manner task.entry {
          True ↦ CreatePolicy.CreateNewPrivate;
          False ↦ CreatePolicy.CreateNew
        }))
      unmade
      (error_writing name)
      (λoutput.
        with_entry
          output
          name
          (λempty.
            let mode : Int =
              first_mode tools.manner task.entry empty
            in
              host_bind
                FullAccess
                (Option Bytes)
                Outcome
                (give_mode tools False name task.at (entry_mode empty) mode)
                (λproblem.
                  match problem {
                    Some message ↦
                      match tools.manner.kept.mode {
                        MaskedMode ↦ host_pure FullAccess Outcome (trouble message);
                        FreshMode ↦ host_pure FullAccess Outcome (trouble message);
                        SameMode ↦ write_without_mode tools task input output NewFile message
                      };
                    None ↦
                      when_ready
                        tools
                        False
                        name
                        task.at
                        output
                        empty.identity
                        mode
                        (and_then
                          (copy_octets tools task input output NewFile)
                          (last_touches tools task False output empty))
                  })))

-- Gives the mode to whatever is at that path, and says why if that fails. `through`
-- says that it may be a link to the file. `name` is for the message.
proc give_mode
      (tools : Tools) (through : Bool) (name : Bytes) (at : Spot) (now : Int) (wanted : Int)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match eq_int now wanted {
    True ↦ host_pure FullAccess (Option Bytes) (None Bytes);
    False ↦
      told_failure
        (cannot_set_mode tools.manner name)
        (match at.place {
          MkPlace cap asked ↦
            match through {
              True ↦ change_mode FullAccess cap asked wanted;
              False ↦ change_entry_mode FullAccess cap asked wanted
            }
        })
  }

-- Goes on only if the open file has the mode and the path leads to it.
proc when_ready
      (tools : Tools)
      (through : Bool)
      (name : Bytes)
      (at : Spot)
      (output : Resource ResourceKind.FsHandle)
      (identity : Identity)
      (mode : Int)
      (next : HostIO FullAccess Outcome)
    : HostIO FullAccess Outcome
    visits [FS] =
  with_entry
    output
    name
    (λnow.
      match eq_int (entry_mode now) mode {
        False ↦ host_pure FullAccess Outcome (trouble (was_replaced name));
        True ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Outcome
            (match through {
              True ↦ follow_spot tools at;
              False ↦ look_at at.place
            })
            (λfound.
              match is_still identity found {
                False ↦ host_pure FullAccess Outcome (trouble (was_replaced name));
                True ↦ next
              })
      })

-- Something has come under a name that was free. GNU says of every link that it leads nowhere.
proc name_was_taken (task : Task) (cause : IOError) : HostIO FullAccess Outcome visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Outcome
    (look_at task.at.place)
    (λfound.
      host_pure
        FullAccess
        Outcome
        (trouble
          (match found {
            Err _ ↦ cannot_create task.name cause;
            Ok there ↦
              match is_link there.kind {
                True ↦ through_dangling_link task;
                False ↦ cannot_create task.name cause
              }
          })))

-- The host's reason, but for two spellings of a name that is free. `n/` asks for
-- a directory, and `n/.` for one that is there.
proc not_created
      (tools : Tools) (task : Task) (cause : IOError)
    : HostIO FullAccess Outcome
    visits [FS] =
  match names_itself task.name {
    True ↦ host_pure FullAccess Outcome (trouble (cannot_create task.name IOError.NotFound));
    False ↦
      match bool_and (ends_in_slash task.name) (is_errno 2 cause) {
        False ↦
          match is_errno 17 cause {
            False ↦ host_pure FullAccess Outcome (trouble (cannot_create task.name cause));
            True ↦ name_was_taken task cause
          };
        True ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Outcome
            (follow_spot tools (spot_above task.at))
            (λfound.
              host_pure
                FullAccess
                Outcome
                (trouble
                  (cannot_create
                    task.name
                    (match is_found_directory found {
                      True ↦ IOError.NotDirectory;
                      False ↦ cause
                    }))))
      }
  }
```

## Modes

A new file has the permissions of its source without those that the mask takes
away, and never the set-user-ID, set-group-ID or sticky bit. A directory keeps
the sticky bit too.

Ken cannot read the mask, but its effect can be seen. A new directory is made with
all nine permissions but the masked ones, so its mode tells them all. A new file
is made without execute permission, so its mode tells only about reading and
writing. For executing the tool goes by reading: who may read the new file may
also execute it, if they may execute the source.

A mode is taken apart into its bits, the last one first. `never_wider` states that
the result has no bit that the source lacks, whatever the mask is.

```ken
fn file_mode (source : Int) (empty : Int) : Int =
  number_of (both (bits nine source) (as_readable (bits nine empty)))

-- The last two bits before the nine belong to the new directory, which may have
-- them from its parent.
fn directory_mode (source : Int) (empty : Int) : Int =
  add_int
    (number_of (both (bits nine source) (bits nine empty)))
    (add_int (mul_int 512 (mod_int (div_int source 512) 2)) (mul_int 1024 (div_int empty 1024)))

-- The same, and the owner may do everything, so that the tool can fill it.
fn filling_mode (mode : Int) : Int =
  add_int (mul_int 512 (div_int mode 512)) (add_int 448 (mod_int mode 64))

fn bits (count : Nat) (number : Int) : List Bool =
  match count {
    Zero ↦ Nil Bool;
    Suc fewer ↦ Cons Bool (eq_int (mod_int number 2) 1) (bits fewer (div_int number 2))
  }

fn number_of (digits : List Bool) : Int =
  match digits {
    Nil ↦ 0;
    Cons digit rest ↦
      match digit {
        True ↦ add_int 1 (mul_int 2 (number_of rest));
        False ↦ mul_int 2 (number_of rest)
      }
  }

fn both (left : List Bool) (right : List Bool) : List Bool =
  match left {
    Nil ↦ Nil Bool;
    Cons first rest ↦
      match right {
        Nil ↦ Nil Bool;
        Cons second others ↦ Cons Bool (bool_and first second) (both rest others)
      }
  }

-- In each group of execute, write and read, execute becomes what read is.
fn as_readable (digits : List Bool) : List Bool =
  match digits {
    Nil ↦ Nil Bool;
    Cons execute rest ↦
      match rest {
        Nil ↦ Nil Bool;
        Cons write_too others ↦
          match others {
            Nil ↦ Nil Bool;
            Cons read_too more ↦
              Cons Bool read_too (Cons Bool write_too (Cons Bool read_too (as_readable more)))
          }
      }
  }

const nine : Nat = Suc (Suc (Suc six))

-- Whether every bit of the first is also in the second.
fn within (inner : List Bool) (outer : List Bool) : Bool =
  match inner {
    Nil ↦ True;
    Cons first rest ↦
      match outer {
        Nil ↦ False;
        Cons second others ↦ bool_and (implies first second) (within rest others)
      }
  }

fn implies (first : Bool) (second : Bool) : Bool =
  match first {
    True ↦ second;
    False ↦ True
  }

theorem never_wider
      (source : List Bool)
    : (allowed : List Bool) → IsTrue (within (both source allowed) source) =
  match source {
    Nil ↦ λallowed. Proved;
    Cons first rest ↦
      λallowed.
        match allowed {
          Nil ↦ Proved;
          Cons second others ↦
            match first {
              True ↦
                match second {
                  True ↦ never_wider rest others;
                  False ↦ never_wider rest others
                };
              False ↦ never_wider rest others
            }
        }
  }
```

With `--preserve=mode` the copy gets the mode of its source, whatever the mask is.
The three special bits come last, since writing to a file can take two of them away.

If the copy is to have [the owner](#the-owner) of its source and has another one, it
starts with the permissions of its owner alone, and gets the others when it has
changed hands.

```ken
-- What a new file has before its first octet.
fn first_mode (manner : Manner) (source : Entry) (empty : Entry) : Int =
  let usual : Int =
    usual_mode manner source empty
  in
    match changes_hands manner source empty {
      True ↦ for_owner usual;
      False ↦ usual
    }

-- Those of the nine bits that it has in the end.
fn usual_mode (manner : Manner) (source : Entry) (empty : Entry) : Int =
  match manner.kept.mode {
    MaskedMode ↦ file_mode (entry_mode source) (entry_mode empty);
    SameMode ↦ mod_int (entry_mode source) 512;
    FreshMode ↦ entry_mode empty
  }

-- What a file or a directory has in the end. `usual` is for the other two rules.
fn last_mode (manner : Manner) (source : Entry) (copy : Entry) (usual : Int) : Int =
  match manner.kept.mode {
    MaskedMode ↦ usual;
    SameMode ↦
      kept_mode manner.kept.owner (owner_of source) (owner_of copy) (entry_mode source);
    FreshMode ↦ usual
  }

-- Whether a copy can be made with permissions for its owner only.
fn starts_private (manner : Manner) (source : Entry) : Bool =
  match manner.kept.mode {
    MaskedMode ↦ eq_int (mod_int (entry_mode source) 64) 0;
    SameMode ↦ True;
    FreshMode ↦ False
  }

-- What is left to do when the octets are there: the times, the owner, and then the mode that
-- the file has in the end, with the special bits. The name must lead to the file still, and
-- the file must have got them.
proc last_touches
      (tools : Tools)
      (task : Task)
      (through : Bool)
      (output : Resource ResourceKind.FsHandle)
      (copy : Entry)
    : HostIO FullAccess Outcome
    visits [FS] =
  and_then
    (give_attributes tools task through output)
    (match tools.manner.kept.owner {
      False ↦
        give_last_mode
          tools
          task
          through
          output
          copy
          copy
          (first_mode tools.manner task.entry copy);
      True ↦
        with_entry
          output
          task.name
          (λnow. give_last_mode tools task through output copy now (entry_mode now))
    })

-- `now` tells who has the file, and `first` is its mode.
proc give_last_mode
      (tools : Tools)
      (task : Task)
      (through : Bool)
      (output : Resource ResourceKind.FsHandle)
      (copy : Entry)
      (now : Entry)
      (first : Int)
    : HostIO FullAccess Outcome
    visits [FS] =
  let wanted : Int =
    last_mode tools.manner task.entry now (usual_mode tools.manner task.entry copy)
  in
    match eq_int first wanted {
      True ↦ host_pure FullAccess Outcome copied;
      False ↦
        when_ready
          tools
          through
          task.name
          task.at
          output
          copy.identity
          first
          (and_then
            (as_outcome (give_mode tools through task.name task.at first wanted))
            (when_ready
              tools
              through
              task.name
              task.at
              output
              copy.identity
              wanted
              (host_pure FullAccess Outcome copied)))
    }

-- The times and the owner.
proc give_attributes
      (tools : Tools) (task : Task) (through : Bool) (output : Resource ResourceKind.FsHandle)
    : HostIO FullAccess Outcome
    visits [FS] =
  and_then
    (match tools.manner.kept.times {
      False ↦ host_pure FullAccess Outcome copied;
      True ↦ as_outcome (give_times through task.name task.at task.entry)
    })
    (hand_over tools task through output)

proc as_outcome
      (action : HostIO FullAccess (Option Bytes))
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    (Option Bytes)
    Outcome
    action
    (λproblem.
      host_pure
        FullAccess
        Outcome
        (match problem {
          None ↦ copied;
          Some message ↦ or_note copied message
        }))
```

## The owner

With `-p`, `-a` and `--preserve=ownership` a copy gets the owner and the group of its
source. A user may give an own file to a group that they are in, and may not give it
to another user. **If the system does not allow a user a change, it is no failure and
there is no message**, as with GNU: the copy stays with the user who runs the tool.
The group alone is tried then, but not for a link. Any other error is reported, and
then the mode is not given either, so that a new copy stays closed.

**Root may give a file to anybody.** If the system still refuses it, that is an error
like any other, as with GNU: `failed to preserve ownership for 'c': Operation not
permitted`, and exit 1. A process with the right `CAP_CHOWN` that is not root counts
as a user here.

**A file or a directory that was there is not given an owner that it has already.** So
nothing can be refused, and it gets its mode. For a new directory the system is always
asked, and for one on the way to a copy with `--parents` too, as with GNU.

A directory that was there and has another owner is filled as it is. If the change of
its owner is an error, it keeps the old owner and gets no mode from the source. With
`-p` and `-a` it has lost the permissions of its group and of all others by then, so 777
is left as 700. With `--preserve=ownership` alone it keeps its mode. If a user is only
not allowed the change, there is no error, and the directory gets its mode.

The owner comes after the contents and before the mode:

- Linux takes the set-user-ID and the set-group-ID bit away from a file that changes
  hands. So they are given afterwards.
- Until then the copy belongs to another group than its source. So that group gets
  no permission, and neither do all others.

The set-user-ID bit lets everyone act as the owner of the file, and the
set-group-ID bit as its group. So if the owners are to be kept and the copy does not
have both numbers of its source, it does not get these two bits. The tool asks the
file itself who has it, and does not go by the answer to the change.
`another_owner_gets_no_right` states it for every mode, and `another_group_counts`
that the group alone decides too.

```ken
data Owner = MkOwner (Option Int) (Option Int)

fn owner_of (entry : Entry) : Owner =
  MkOwner (metadata_owner entry.metadata) (metadata_group entry.metadata)

fn same_owner (left : Owner) (right : Owner) : Bool =
  match left {
    MkOwner left_user left_group ↦
      match right {
        MkOwner right_user right_group ↦
          bool_and (same_number left_user right_user) (same_number left_group right_group)
      }
  }

-- What is not known is not the same.
fn same_number (left : Option Int) (right : Option Int) : Bool =
  match left {
    None ↦ False;
    Some one ↦
      match right {
        None ↦ False;
        Some other ↦ eq_int one other
      }
  }

-- The mode without those two bits.
fn without_rights (mode : Int) : Int = mod_int mode 1024

fn kept_mode (kept : Bool) (source : Owner) (copy : Owner) (mode : Int) : Int =
  match bool_and kept (bool_not (same_owner source copy)) {
    True ↦ without_rights mode;
    False ↦ mode
  }

theorem another_owner_gets_no_right
      (source : Owner)
      (copy : Owner)
      (mode : Int)
      (differ : Equal Bool (same_owner source copy) False)
    : Equal Int (kept_mode True source copy mode) (without_rights mode) =
  cong
    Bool
    Int
    (same_owner source copy)
    False
    (λsame.
      match bool_not same {
        True ↦ without_rights mode;
        False ↦ mode
      })
    differ

const one_user : Owner = MkOwner (Some Int 1000) (Some Int 1000)

const same_user_other_group : Owner = MkOwner (Some Int 1000) (Some Int 1001)

theorem another_group_counts : Equal Bool (same_owner one_user same_user_other_group) False =
  Proved

fn changes_hands (manner : Manner) (source : Entry) (copy : Entry) : Bool =
  bool_and manner.kept.owner (bool_not (same_owner (owner_of source) (owner_of copy)))

-- Gives an open file its owner, if it has another one and the name still leads to it.
proc hand_over
      (tools : Tools) (task : Task) (through : Bool) (output : Resource ResourceKind.FsHandle)
    : HostIO FullAccess Outcome
    visits [FS] =
  match tools.manner.kept.owner {
    False ↦ host_pure FullAccess Outcome copied;
    True ↦
      with_entry
        output
        task.name
        (λnow.
          match changes_hands tools.manner task.entry now {
            False ↦ host_pure FullAccess Outcome copied;
            True ↦
              when_ready
                tools
                through
                task.name
                task.at
                output
                now.identity
                (entry_mode now)
                (as_outcome
                  (give_owner
                    tools
                    (match through {
                      True ↦ WhatItNames;
                      False ↦ EntryItself
                    })
                    (shell_escape_always_bytes task.name)
                    task.at
                    task.entry))
          })
  }

-- Which entry changes hands: what a path leads to, or the entry of that name. If that is a
-- link, GNU does not try the group alone.
data Receiver = WhatItNames | EntryItself | LinkItself

-- `shown` is the name in the message, and `at` is where the entry is.
proc give_owner
      (tools : Tools) (receiver : Receiver) (shown : Bytes) (at : Spot) (source : Entry)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  let
    group : Option Int = metadata_group source.metadata;
    asked : Option Int → HostIO FullAccess (Option IOError) =
      ask_for_owner receiver at.place group
  in
    host_bind
      FullAccess
      (Option IOError)
      (Option Bytes)
      (asked (metadata_owner source.metadata))
      (λrefused.
        match refused {
          None ↦ host_pure FullAccess (Option Bytes) (None Bytes);
          Some cause ↦
            match bool_and (bool_not tools.by_root) (is_not_allowed cause) {
              False ↦
                host_pure
                  FullAccess
                  (Option Bytes)
                  (Some
                    Bytes
                    (bytes_concat
                      (around b"failed to preserve ownership for " shown b": ")
                      (io_error_text cause)));
              True ↦
                match receiver {
                  LinkItself ↦ host_pure FullAccess (Option Bytes) (None Bytes);
                  WhatItNames ↦ without_answer (asked (None Int));
                  EntryItself ↦ without_answer (asked (None Int))
                }
            }
        })

-- EPERM, and EINVAL for a number that the system does not know.
fn is_not_allowed (cause : IOError) : Bool = bool_or (is_errno 1 cause) (is_errno 22 cause)

proc without_answer
      (action : HostIO FullAccess (Option IOError))
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Option IOError)
    (Option Bytes)
    action
    (λ_. host_pure FullAccess (Option Bytes) (None Bytes))

proc ask_for_owner
      (receiver : Receiver) (place : Place FullAccess) (group : Option Int) (user : Option Int)
    : HostIO FullAccess (Option IOError)
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError Unit)
    (Option IOError)
    (host_fs
      FullAccess
      (Result FileError Unit)
      (match place {
        MkPlace cap asked ↦
          match receiver {
            WhatItNames ↦ change_owner FullAccess cap asked user group;
            EntryItself ↦ change_entry_owner FullAccess cap asked user group;
            LinkItself ↦ change_entry_owner FullAccess cap asked user group
          }
      }))
    (λdone.
      host_pure
        FullAccess
        (Option IOError)
        (match done {
          Ok _ ↦ None IOError;
          Err failure ↦ Some IOError (cause_of failure)
        }))

-- Gives a directory its owner, if that is kept, and its last mode. As with GNU, a link in the
-- way to a directory gets the owner itself, unless the name ends in a slash or a dot. `copy` is
-- what the directory was before it was filled, `now` is its mode, and `wanted` tells the last
-- mode from what the directory is then. `asked` tells from that whether the host is asked for
-- the owner. `name` is for the messages.
proc settle_directory
      (tools : Tools)
      (through : Bool)
      (asked : Entry → Bool)
      (name : Bytes)
      (at : Spot)
      (source : Entry)
      (copy : Entry)
      (now : Int)
      (wanted : Entry → Int)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match tools.manner.kept.owner {
    False ↦ give_mode tools through name at now (wanted copy);
    True ↦
      or_next
        (with_directory_still
          tools
          through
          name
          at
          copy.identity
          (λthere.
            or_next
              (give_mode
                tools
                through
                name
                at
                (entry_mode there)
                (mode_to_change_hands tools.manner source there))
              (match asked there {
                False ↦ host_pure FullAccess (Option Bytes) (None Bytes);
                True ↦
                  give_owner
                    tools
                    (match bool_or (names_itself name) (ends_in_slash name) {
                      True ↦ WhatItNames;
                      False ↦ EntryItself
                    })
                    (shell_escape_always_bytes name)
                    at
                    source
              })))
        (with_directory_still
          tools
          through
          name
          at
          copy.identity
          (λthere. give_mode tools through name at (entry_mode there) (wanted there)))
  }

-- If the mode is kept, a directory that was there loses the permissions of others first.
fn mode_to_change_hands (manner : Manner) (source : Entry) (there : Entry) : Int =
  match manner.kept.mode {
    MaskedMode ↦ entry_mode there;
    SameMode ↦
      match changes_hands manner source there {
        True ↦ for_owner (entry_mode there);
        False ↦ entry_mode there
      };
    FreshMode ↦ entry_mode there
  }

-- Goes on if that directory is still there.
proc with_directory_still
      (tools : Tools)
      (through : Bool)
      (name : Bytes)
      (at : Spot)
      (identity : Identity)
      (go_on : Entry → HostIO FullAccess (Option Bytes))
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError Entry)
    (Option Bytes)
    (match through {
      True ↦ follow_spot tools at;
      False ↦ look_at at.place
    })
    (λfound.
      match found {
        Err cause ↦ host_pure FullAccess (Option Bytes) (Some Bytes (cannot_stat name cause));
        Ok there ↦
          match same_file identity there.identity {
            True ↦ go_on there;
            False ↦ host_pure FullAccess (Option Bytes) (Some Bytes (was_replaced name))
          }
      })
```

## Times

A copy gets the times that its source had when it was opened, to the nanosecond.
That is before the reading, which can change the time of the last access. A file
system with coarser steps cuts them.

The host sets times by name, and Ken has no way to ask an open file for it. A
directory gets its times after its entries, since each new entry changes them.

```ken
-- `name` is for the message, and `at` is where the file is.
proc give_times
      (through : Bool) (name : Bytes) (at : Spot) (source : Entry)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  let
    accessed : FileTime = file_time (metadata_accessed source.metadata);
    modified : FileTime = file_time (metadata_modified source.metadata)
  in
    told_failure
      (λcause. bytes_concat b"preserving times for " (because name cause))
      (match at.place {
        MkPlace cap asked ↦
          match through {
            True ↦ set_times FullAccess cap asked accessed modified;
            False ↦ set_entry_times FullAccess cap asked accessed modified
          }
      })

fn file_time (time : Option Instant) : FileTime =
  match time {
    None ↦ FileTime.Unchanged;
    Some instant ↦ FileTime.At instant
  }
```

## A file that exists

An existing file keeps its mode, and its contents are replaced. This is where a
copy could destroy its source: if both names lead to one file, emptying the copy
empties the source, and there is nothing left to read.

The checks above refuse that. But they go by names, and a name can change its
meaning at any time, so the tool does not rely on them alone. **From a plain file it
never empties another one.** It writes over the old contents from the start, each
part at the offset it was read from, and cuts off what is left at the end. If both
names lead to one file after all, every octet is replaced by itself, and the length
stays.

If such a copy fails in the middle, a part of the new text has replaced the old
one, as with GNU. With `-b` and `--remove-destination` the old file [outlives
that](#in-the-place-of-a-file).

After opening, the tool asks the open file which one it is. If it is not the file
that was looked at before, nothing is written.

With `--preserve=mode` the file gets the mode of its source before the first octet,
so that a private text is not open to others for a while. If it is to [change
hands](#the-owner), it gets only the permissions of its owner then. GNU does this at
the end. If the mode cannot be changed, because the file is another user's, the
contents are copied all the same, and the failure is reported.

It is opened with `ResourceWriteExisting`, which never creates a file. In a folder
like `/tmp`, Linux can refuse an open that may create when the file is another
user's, although the file itself may be written.

If the file does not open for writing, `-f` puts a new one in its place. There are
two exceptions:

- **The file has gone.** Then there is nothing to replace, and the tool makes a new
  one, with `-f` and without.
- **The file is only in use**: another process holds a lease on it, or a pipe
  without a reader has taken its place. That is an error, and nothing is replaced.

With `--attributes-only` the file is opened all the same, as with GNU, but nothing is
written.

```ken
proc to_existing_file
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle) (there : Entry)
    : HostIO FullAccess Outcome
    visits [FS, Clock] =
  host_bind
    FullAccess
    (Turn Unit Outcome)
    Outcome
    (repeat_turns
      FullAccess
      Unit
      Outcome
      (unless_unread (to_open_file tools task input there))
      loop_doublings
      MkUnit)
    (λturn.
      host_pure
        FullAccess
        Outcome
        (match turn {
          Done outcome ↦ outcome;
          Again _ ↦ trouble (cannot_create task.name (IOError.Other 6))
        }))

proc to_open_file
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle) (there : Entry)
    : HostIO FullAccess Outcome
    visits [FS] =
  let
    name : Bytes = task.name;
    writing : Task = {task | at = written_at tools task}
  in
    with_file
      writing.at.place
      ResourceOpenMode.ResourceWriteExisting
      (λcause.
        match unopened_step tools.manner.existing.forced there cause {
          MakeNew ↦ to_free_name tools task input;
          PutNew ↦ in_its_place tools task input;
          TryAgain ↦ host_pure FullAccess Outcome {copied | unread = True};
          GiveUp ↦ host_pure FullAccess Outcome (trouble (cannot_create name cause))
        })
      (error_writing name)
      (λoutput.
        with_entry
          output
          name
          (λnow.
            match same_file there.identity now.identity {
              False ↦ host_pure FullAccess Outcome (trouble (was_replaced name));
              True ↦
                match must_share_blocks tools.manner {
                  True ↦ host_pure FullAccess Outcome (trouble (cannot_clone task));
                  False ↦
                    match tools.manner.kept.mode {
                      MaskedMode ↦ write_all tools writing input output (taker_of now);
                      FreshMode ↦ write_all tools writing input output (taker_of now);
                      SameMode ↦ write_with_mode tools writing input output now
                    }
                }
            }))

-- What takes the octets: a file that this run has made, a file that was there, or something
-- that takes them in order and has no length, such as a pipe.
data Taker = NewFile | OldFile | Stream

fn was_there (taker : Taker) : Bool =
  match taker {
    NewFile ↦ False;
    OldFile ↦ True;
    Stream ↦ True
  }

fn taker_of (there : Entry) : Taker =
  match is_plain there.kind {
    True ↦ OldFile;
    False ↦ Stream
  }

-- The octets, the times and the owner.
proc write_all
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (taker : Taker)
    : HostIO FullAccess Outcome
    visits [FS] =
  and_then
    (copy_octets tools task input output taker)
    (give_attributes tools task (was_there taker) output)

-- The same, and then the message that the mode could not be given.
proc write_without_mode
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (taker : Taker)
      (message : Bytes)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    Outcome
    Outcome
    (write_all tools task input output taker)
    (λoutcome. host_pure FullAccess Outcome (or_note outcome message))

proc write_with_mode
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (now : Entry)
    : HostIO FullAccess Outcome
    visits [FS] =
  let mode : Int =
    first_mode tools.manner task.entry now
  in
    host_bind
      FullAccess
      (Option Bytes)
      Outcome
      (give_mode tools True task.name task.at (entry_mode now) mode)
      (λproblem.
        match problem {
          Some message ↦ write_without_mode tools task input output (taker_of now) message;
          None ↦
            when_ready
              tools
              True
              task.name
              task.at
              output
              now.identity
              mode
              (and_then
                (copy_octets tools task input output (taker_of now))
                (last_touches tools task True output now))
        })

-- What to do about an existing file that does not open for writing.
data UnopenedStep = MakeNew | PutNew | TryAgain | GiveUp

fn unopened_step (forced : Bool) (there : Entry) (cause : IOError) : UnopenedStep =
  match is_errno 2 cause {
    True ↦ MakeNew;
    False ↦
      match bool_and (is_pipe there) (is_errno 6 cause) {
        True ↦ TryAgain;
        False ↦
          match bool_and forced (bool_not (is_in_use there cause)) {
            True ↦ PutNew;
            False ↦ GiveUp
          }
      }
  }

-- EAGAIN for a file under a lease, and ENXIO for a pipe that nobody reads and that has just
-- come in the place of a file. A socket always gives ENXIO.
fn is_in_use (there : Entry) (cause : IOError) : Bool =
  bool_or (is_errno 11 cause) (bool_and (is_plain there.kind) (is_errno 6 cause))

-- Whether the copy must share the blocks of its source. Ken cannot do that.
fn must_share_blocks (manner : Manner) : Bool =
  bool_and manner.contents.cloned (bool_not manner.contents.omitted)

fn cannot_clone (task : Task) : Bytes =
  bytes_concat
    (around b"failed to clone " (shell_escape_always_bytes task.name) b" from ")
    (because task.source (IOError.Other 95))
```

## Pipes and devices

Without `-r`, and with `--copy-contents`, what a pipe, a terminal or a device gives
is copied to its end, as from a file. So `cp /dev/stdin f` works. A copy also goes
into a pipe or a device that is there, as in `cp f /dev/stdout`, unless `-b` or
`--remove-destination` puts a file in its place. The rules above hold for these too,
and the file that was opened must be the one that was looked at.

If links are not followed, as with `-P`, `-d` and `-r`, what a pipe or a device gives is
never written into what is there. A new file takes its place, as with GNU, also where
a link or another pipe has the name.

They have no offsets, so the octets are read and written in order. Each part is
written before the tool waits for the next one. What comes from there cannot be lost
by emptying a file, so an old copy is emptied first, as with GNU. If the copy then
fails, it holds what was read by then, and none of the old text. That goes by what
the two open files are, not by their names.

**A pipe has two ends, and the tool waits for the other one**, as GNU does. The
system waits for a writer when the source is opened. For a reader the tool tries
again fifty times a second, for an open that waits could also make a file: if a link
that leads nowhere had just taken the place of the pipe, the file would appear
wherever the link points. The bound of 2^54 tries is out of reach.

```ken
-- Waits a moment before the next turn if nobody reads the pipe.
proc unless_unread
      (write_once : HostIO FullAccess Outcome) (_ : Unit)
    : HostIO FullAccess (Turn Unit Outcome)
    visits [FS, Clock] =
  host_bind
    FullAccess
    Outcome
    (Turn Unit Outcome)
    write_once
    (λoutcome.
      match outcome.unread {
        False ↦ host_pure FullAccess (Turn Unit Outcome) (Done Unit Outcome outcome);
        True ↦
          host_bind
            FullAccess
            Unit
            (Turn Unit Outcome)
            (sleep_for between_two_tries)
            (λ_. host_pure FullAccess (Turn Unit Outcome) (Again Unit Outcome MkUnit))
      })

-- A fiftieth of a second, in nanoseconds.
const between_two_tries : Int = 20000000

proc sleep_for (interval : Int) : HostIO FullAccess Unit visits [Clock] =
  host_bind
    FullAccess
    MonotonicInstant
    Unit
    (host_clock FullAccess MonotonicInstant monotonic_now)
    (λnow.
      match now {
        MonotonicInstant.MkMonotonicInstant reading ↦
          host_clock
            FullAccess
            Unit
            (sleep_until
              (Deadline.MkDeadline
                (MonotonicInstant.MkMonotonicInstant (add_int reading interval))))
      })

fn is_pipe (entry : Entry) : Bool =
  match metadata_kind entry.metadata {
    FileKind.KFifo ↦ True;
    FileKind.KFile ↦ False;
    FileKind.KDirectory ↦ False;
    FileKind.KSymlink ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

-- From a source or to a copy that has no place to read or write at.
proc copy_stream
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    CopyEnd
    Outcome
    (copyToEnd FullAccess input output tools.chunk)
    (λended.
      host_pure
        FullAccess
        Outcome
        (match ended {
          CopiedToEnd ↦ copied;
          SourceUnreadable e ↦ trouble (error_reading task.source (resource_reason e));
          TargetUnwritable e ↦ trouble (error_writing task.name (resource_reason e))
        }))
```

## The octets

A file is copied with `readRange`, one buffer at a time. Each part is written from
the buffer it was read into. When the reading ends, a file that existed before is
cut to the length that was copied, also if something failed. If one of the two is
[a pipe or a device](#pipes-and-devices), `copyToEnd` copies in order.

```ken
const chunk_capacity : Int = 65536

-- 2^53, below readRange's bound of 2^54 reads. A longer file is refused.
const range_length : Int = 9007199254740992

-- Where a write failed, and why.
data Unwritten = MkUnwritten Int ResourceError

-- How many octets were copied, and the message for a failure.
data Ended = MkEnded Int (Option Bytes)

proc copy_octets
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (taker : Taker)
    : HostIO FullAccess Outcome
    visits [FS] =
  match tools.manner.contents.omitted {
    True ↦ host_pure FullAccess Outcome copied;
    False ↦ copy_all_octets tools task input output taker
  }

proc copy_all_octets
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (taker : Taker)
    : HostIO FullAccess Outcome
    visits [FS] =
  match is_plain task.entry.kind {
    True ↦
      match taker {
        NewFile ↦ copy_file tools task input output False;
        OldFile ↦ copy_file tools task input output True;
        Stream ↦ copy_stream tools task input output
      };
    False ↦
      match taker {
        NewFile ↦ copy_stream tools task input output;
        OldFile ↦
          and_then
            (cut_off task.name output 0 (None Bytes))
            (copy_stream tools task input output);
        Stream ↦ copy_stream tools task input output
      }
  }

proc copy_file
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (existed : Bool)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    (Result (ReadRangeError Unit Unwritten) (ReadRangeEnd Unit))
    Outcome
    (readRange
      FullAccess
      Unwritten
      Unit
      input
      tools.chunk
      0
      range_length
      MkUnit
      (λoffset _ span. write_part output tools.chunk offset span))
    (λended.
      match end_of task.source task.name ended {
        MkEnded length problem ↦
          match existed {
            False ↦ host_pure FullAccess Outcome (ended_with problem);
            True ↦ cut_off task.name output length problem
          }
      })

proc write_part
      (output : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (span : BufferSpan)
    : HostIO FullAccess (Result Unwritten Unit)
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    (Result Unwritten Unit)
    (writeAll FullAccess output offset buffer span)
    (λdone.
      host_pure
        FullAccess
        (Result Unwritten Unit)
        (match done {
          Ok _ ↦ Ok Unwritten Unit MkUnit;
          Err e ↦ Err Unwritten Unit (MkUnwritten offset e)
        }))

fn end_of
      (source : Bytes)
      (name : Bytes)
      (ended : Result (ReadRangeError Unit Unwritten) (ReadRangeEnd Unit))
    : Ended =
  match ended {
    Ok (ReadRangeEof length _) ↦ MkEnded length (None Bytes);
    Ok (ReadRangeComplete _) ↦
      MkEnded range_length (Some Bytes (error_reading source b"File too large"));
    Ok (ReadRangeShort length _) ↦
      MkEnded length (Some Bytes (error_reading source b"File too large"));
    Err (ReadRangeFailed length _ e) ↦
      MkEnded length (Some Bytes (error_reading source (resource_reason e)));
    Err (ReadRangeStepFailed (MkUnwritten length e)) ↦
      MkEnded length (Some Bytes (error_writing name (resource_reason e)))
  }

proc cut_off
      (name : Bytes)
      (output : Resource ResourceKind.FsHandle)
      (length : Int)
      (problem : Option Bytes)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    Outcome
    (setLength FullAccess output length)
    (λdone.
      host_pure
        FullAccess
        Outcome
        (match done {
          Ok _ ↦ ended_with problem;
          Err e ↦ or_else (ended_with problem) (error_writing name (resource_reason e))
        }))

fn ended_with (problem : Option Bytes) : Outcome =
  match problem {
    None ↦ copied;
    Some message ↦ trouble message
  }
```

## A directory

A directory is made first and filled then. It gets the mode that the tool needs to
fill it before anything goes in, and its own at the end. That also happens if the
source cannot be read. If the mode of the source is to be kept, only the owner can
go into the new directory until then. A directory that exists is filled as it is.
With `-p` or `-a` it gets the owner, the mode and the times of the source too, at the
end.

With `-n` a directory can be its own copy. Then everything in it is its own copy
too, so nothing is written. The tool still goes through it, as GNU does, because
a directory in it may have been copied under another name before, or may not be
readable. With `-l` there is nothing to do for a directory that is its own copy.

With `-x` a directory of another file system than the operand's is made, but not
filled. No test row has one, since a test cannot mount a file system.

An entry that cannot be copied is reported, and the others still are.

```ken
proc cp_directory
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (task : Task)
      (met : InTheWay)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match directory_plan tools.manner task met progress {
    RefuseDirectory problem ↦ fail problem progress;
    WarnOnly problem ↦ warn problem progress;
    LeaveDirectory ↦ host_pure FullAccess Progress progress;
    ReplaceByDirectory numbering suffix ↦
      unless_inside
        tools
        task
        (set_aside
          tools
          task
          numbering
          suffix
          progress
          (λready. replace_by_directory tools rounds levels ready progress))
        progress;
    VisitDirectory ↦
      in_open_copy
        tools
        task
        task.entry.identity
        progress
        (λopened.
          fill
            tools
            rounds
            levels
            (below task task.entry.identity)
            opened
            (with_taken task progress));
    MakeDirectory ↦
      unless_inside tools task (make_directory tools rounds levels task progress) progress;
    FillDirectory there ↦
      unless_inside
        tools
        task
        (in_open_copy
          tools
          task
          there.identity
          progress
          (λopened.
            host_bind
              FullAccess
              Progress
              Progress
              (fill
                tools
                rounds
                levels
                (below task there.identity)
                opened
                (with_taken task progress))
              (finish_directory tools opened True there (entry_mode there) (entry_mode there))))
        progress
  }

-- Goes on in the directory that is the copy. If that has the name DEST itself, it is opened
-- first, and has to be the one that was made or found.
proc in_open_copy
      (tools : Tools)
      (task : Task)
      (identity : Identity)
      (progress : Progress)
      (go_on : Task → HostIO FullAccess Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match task.side {
    Inside ↦ go_on task;
    Outside ↦ go_on task;
    Opening ↦
      let unseen : IOError → HostIO FullAccess Progress =
        λcause. fail (cannot_stat task.name cause) progress
      in
        in_folder
          tools
          (names_what_is_there task.at.whole)
          task.at.whole
          unseen
          progress
          (λinner.
            host_bind
              FullAccess
              (Result IOError Entry)
              Progress
              (look inner b".")
              (λfound.
                match found {
                  Err cause ↦ unseen cause;
                  Ok entry ↦
                    match same_file identity entry.identity {
                      False ↦ fail (was_replaced task.name) progress;
                      True ↦
                        go_on
                          ({task | at = open_spot inner task.at.whole, side = Inside} : Task)
                    }
                }))
  }

-- To visit a directory is to change nothing, and to look at what is in it. With `-b`
-- something else in the way is renamed first.
data DirectoryPlan =
  RefuseDirectory Bytes
  | WarnOnly Bytes
  | LeaveDirectory
  | VisitDirectory
  | MakeDirectory
  | ReplaceByDirectory Numbering Bytes
  | FillDirectory Entry

fn directory_plan
      (manner : Manner) (task : Task) (met : InTheWay) (progress : Progress)
    : DirectoryPlan =
  match met {
    Unseen cause ↦ RefuseDirectory (cannot_stat task.name cause);
    Free ↦ walk_plan manner task progress MakeDirectory;
    Linked _ led ↦
      match manner.existing.backup {
        MakeBackup numbering suffix ↦ replacing_plan manner task numbering suffix progress;
        NoBackup ↦
          match goes_through manner {
            False ↦ over_link_plan manner task led;
            True ↦ through_link_plan manner task led progress
          }
      };
    Occupied there ↦ over_entry_plan manner task there progress
  }

fn over_entry_plan
      (manner : Manner) (task : Task) (there : Entry) (progress : Progress)
    : DirectoryPlan =
  match same_file task.entry.identity there.identity {
    True ↦
      match leaves_all manner.existing {
        True ↦ walk_plan manner task progress VisitDirectory;
        False ↦
          match manner.what.hard {
            True ↦ LeaveDirectory;
            False ↦ RefuseDirectory (are_same task.source task.name)
          }
      };
    False ↦
      match is_directory there.kind {
        True ↦ walk_plan manner task progress (FillDirectory there);
        False ↦
          match manner.existing.backup {
            NoBackup ↦ RefuseDirectory (cannot_replace task);
            MakeBackup numbering suffix ↦ replacing_plan manner task numbering suffix progress
          }
      }
  }

fn replacing_plan
      (manner : Manner)
      (task : Task)
      (numbering : Numbering)
      (suffix : Bytes)
      (progress : Progress)
    : DirectoryPlan =
  match bool_and (just_written task progress) (bool_not (is_numbered numbering)) {
    True ↦ RefuseDirectory (over_new_file task);
    False ↦ walk_plan manner task progress (ReplaceByDirectory numbering suffix)
  }

fn over_link_plan (manner : Manner) (task : Task) (led : Result IOError Entry) : DirectoryPlan =
  match bool_and (is_still task.entry.identity led) (minds_links manner task.tree) {
    True ↦ RefuseDirectory (are_same task.source task.name);
    False ↦ RefuseDirectory (cannot_replace task)
  }

-- GNU 9.7 follows a link in the way to a directory only with both of these options, and not
-- with `--remove-destination`.
fn goes_through (manner : Manner) : Bool =
  match making manner {
    HardLinks ↦ False;
    SymbolicLinks ↦ False;
    Copies ↦
      bool_and
        (bool_not manner.existing.removed)
        (bool_and manner.contents.special manner.contents.through)
  }

fn through_link_plan
      (manner : Manner) (task : Task) (led : Result IOError Entry) (progress : Progress)
    : DirectoryPlan =
  match led {
    Ok there ↦ over_entry_plan manner task there progress;
    Err cause ↦
      match is_errno 2 cause {
        True ↦ walk_plan manner task progress MakeDirectory;
        False ↦ RefuseDirectory (cannot_stat task.name cause)
      }
  }

-- Whether GNU looks through a link in the way to see that it leads to the source.
fn minds_links (manner : Manner) (tree : Tree) : Bool =
  match making manner {
    HardLinks ↦ False;
    SymbolicLinks ↦ False;
    Copies ↦
      bool_not
        (bool_or
          manner.existing.removed
          (bool_or (leaves_all manner.existing) (follows manner tree)))
  }

fn cannot_make (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot create directory " (because name cause)

fn cannot_replace (task : Task) : Bytes =
  bytes_concat
    b"cannot overwrite non-directory "
    (around
      (shell_escape_always_bytes task.name)
      b" with directory "
      (shell_escape_always_bytes task.source))

-- Renames what is there and makes the directory, or gives the old file its name back.
proc replace_by_directory
      (tools : Tools) (rounds : Nat) (levels : Nat) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match task.aside {
    None ↦ make_directory tools rounds levels task progress;
    Some backup ↦
      host_bind
        FullAccess
        (Option Bytes)
        Progress
        (move_aside task backup)
        (λunmoved.
          match unmoved {
            Some problem ↦ fail problem progress;
            None ↦ make_directory tools rounds levels task progress
          })
  }

proc put_back
      (tools : Tools) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match task.aside {
    None ↦ host_pure FullAccess Progress progress;
    Some backup ↦
      host_bind
        FullAccess
        (Option Bytes)
        Progress
        (move_back task backup)
        (λproblem.
          match problem {
            Some message ↦ fail message progress;
            None ↦
              match backup {
                MkOldName name _ ↦
                  announce
                    tools.manner
                    (bytes_concat (arrow_text (as_shown task name) task.name) b" (unbackup)\n")
                    progress
              }
          })
  }

proc make_directory
      (tools : Tools) (rounds : Nat) (levels : Nat) (task : Task) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Progress
    (made_directory task.at (starts_private tools.manner task.entry))
    (λmade.
      match made {
        Err cause ↦
          host_bind
            FullAccess
            Progress
            Progress
            (fail (cannot_make task.name cause) progress)
            (put_back tools task);
        Ok empty ↦
          let
            usual : Int = usual_directory_mode tools.manner task.entry empty;
            filling : Int = filling_mode (while_filled tools.manner task.entry empty usual)
          in
            host_bind
              FullAccess
              Progress
              Progress
              (announce
                tools.manner
                (bytes_concat (arrow_text task.source task.name) b"\n")
                (with_taken task progress))
              (λannounced.
                in_open_copy
                  tools
                  task
                  empty.identity
                  announced
                  (λopened.
                    host_bind
                      FullAccess
                      Progress
                      Progress
                      (with_mode
                        tools
                        False
                        task.name
                        opened.at
                        (entry_mode empty)
                        filling
                        announced)
                      (λready.
                        host_bind
                          FullAccess
                          Progress
                          Progress
                          (fill
                            tools
                            rounds
                            levels
                            (below task empty.identity)
                            ({opened | fresh = True} : Task)
                            ready)
                          (finish_directory tools opened False empty filling usual))))
      })

proc made_directory
      (at : Spot) (private : Bool)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match names_itself at.whole {
    True ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    False ↦
      host_bind
        FullAccess
        (Result FileError Unit)
        (Result IOError Entry)
        (host_fs
          FullAccess
          (Result FileError Unit)
          (match at.place {
            MkPlace cap asked ↦
              match private {
                True ↦ create_private_directory FullAccess cap asked;
                False ↦ create_directory FullAccess cap asked
              }
          }))
        (λmade.
          match made {
            Err failure ↦
              host_pure
                FullAccess
                (Result IOError Entry)
                (Err IOError Entry (cause_of failure));
            Ok _ ↦ look_at at.place
          })
  }

-- What a new directory has in the end if the mode of the source is not kept. GNU keeps the
-- sticky bit of a directory also with `--no-preserve=mode`, but not of one on the way to a
-- copy.
fn usual_directory_mode (manner : Manner) (source : Entry) (empty : Entry) : Int =
  match manner.kept.mode {
    MaskedMode ↦ directory_mode (entry_mode source) (entry_mode empty);
    SameMode ↦ entry_mode empty;
    FreshMode ↦ directory_mode (all_permissions (entry_mode source)) (entry_mode empty)
  }

fn all_permissions (mode : Int) : Int = add_int (mul_int 512 (div_int mode 512)) 511

-- What a new directory allows to others while it is filled.
fn while_filled (manner : Manner) (source : Entry) (empty : Entry) (usual : Int) : Int =
  match changes_hands manner source empty {
    True ↦ for_owner usual;
    False ↦ usual
  }

-- Gives a filled directory its owner, its mode and its times.
proc finish_directory
      (tools : Tools)
      (task : Task)
      (through : Bool)
      (copy : Entry)
      (now : Int)
      (usual : Int)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    Progress
    Progress
    (host_bind
      FullAccess
      (Option Bytes)
      Progress
      (settle_directory
        tools
        through
        (asks_for_owner tools.manner through task.entry)
        task.name
        task.at
        task.entry
        copy
        now
        (λthere. last_mode tools.manner task.entry there usual))
      (λproblem. reported problem progress))
    (λdone.
      match tools.manner.kept.times {
        False ↦ host_pure FullAccess Progress done;
        True ↦
          host_bind
            FullAccess
            (Option Bytes)
            Progress
            (give_times through task.name task.at task.entry)
            (λproblem. reported problem done)
      })

-- As with GNU, a directory that was there keeps an owner that is right, and a new one is always
-- given its own.
fn asks_for_owner (manner : Manner) (was_there : Bool) (source : Entry) (copy : Entry) : Bool =
  match was_there {
    True ↦ changes_hands manner source copy;
    False ↦ True
  }

-- Changes the mode of a directory if it is another one.
proc with_mode
      (tools : Tools)
      (through : Bool)
      (name : Bytes)
      (at : Spot)
      (now : Int)
      (wanted : Int)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Option Bytes)
    Progress
    (give_mode tools through name at now wanted)
    (λproblem. reported problem progress)

proc reported
      (problem : Option Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match problem {
    None ↦ host_pure FullAccess Progress progress;
    Some message ↦ fail message progress
  }

-- What the entries of a directory are below, if its copy is that directory.
fn below (task : Task) (copy : Identity) : Tree =
  match task.tree {
    AsOperand ↦
      Below task.source task.name copy (Cons Identity task.entry.identity (Nil Identity));
    Below source name top above ↦
      Below source name top (Cons Identity task.entry.identity above)
  }
```

The walk is a recursion on a count of levels: 4096 times 4098 of them, or
16,785,408. A deeper directory would be reported with `File name too long`, and
the exit code would be 1. No real run gets there. With an optimized build a level
took 0.056 seconds of processor time in a tree of 100 levels, and more in a deeper
one, since a longer path takes longer to resolve. Even at that, the bound is 10 days
away. Memory runs out before that: each level took about a seventh of a megabyte
with a debug build.

With `-L` a link in the tree is followed, so the way down can come back to a
directory that it is in already. GNU calls that a cyclic link and leaves it out, and
so does the tool. Hence the walk ends: each way down passes a directory once.

```ken
const six : Nat = Suc (Suc (Suc (Suc (Suc (Suc Zero)))))

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const deepest : Nat = mul sixty_four sixty_four

proc fill
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (tree : Tree)
      (directory : Task)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match bool_and tools.manner.what.near (is_far tree) {
    True ↦ host_pure FullAccess Progress progress;
    False ↦ fill_all tools rounds levels tree directory progress
  }

-- Whether a directory is in another file system than the operand. Its identity is the
-- first of those on the way, and that of the operand the last.
fn is_far (tree : Tree) : Bool =
  match tree {
    AsOperand ↦ False;
    Below _ _ _ above ↦
      match above {
        Nil ↦ False;
        Cons here further ↦ bool_not (same_device here (last_identity here further))
      }
  }

fn last_identity (last : Identity) (further : List Identity) : Identity =
  match further {
    Nil ↦ last;
    Cons next rest ↦ last_identity next rest
  }

fn same_device (left : Identity) (right : Identity) : Bool =
  match left {
    MkIdentity left_major left_minor _ ↦
      match right {
        MkIdentity right_major right_minor _ ↦
          bool_and (eq_int left_major right_major) (eq_int left_minor right_minor)
      }
  }

proc fill_all
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (tree : Tree)
      (directory : Task)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  host_bind
    FullAccess
    Listing
    Progress
    (children (listed_at tools directory.from) directory.from.place)
    (λlisting.
      match listing {
        Unread why ↦
          fail
            (bytes_concat
              (around b"cannot access " (shell_escape_always_bytes directory.source) b": ")
              why)
            progress;
        Children entries ↦
          match levels {
            Suc fewer ↦ cp_children tools rounds fewer tree directory entries progress;
            Zero ↦
              match rounds {
                Suc left ↦ cp_children tools left tools.limit tree directory entries progress;
                Zero ↦
                  fail
                    (bytes_concat
                      b"cannot access "
                      (because directory.source (IOError.Other 36)))
                    progress
              }
          }
      })

-- An operand is listed by its path from the working directory. To list the open directory from
-- inside would need the right to search it. The entries are looked for in the open directory, so
-- a wrong list leads to no other file. But a name that it lacks is not copied.
fn listed_at (tools : Tools) (from : Spot) : Place FullAccess =
  match asked_of from.place {
    b"." ↦ MkPlace FullAccess tools.cap from.whole;
    _ ↦ from.place
  }

proc cp_children
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (tree : Tree)
      (directory : Task)
      (entries : List Child)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Clock] =
  match entries {
    Nil ↦ host_pure FullAccess Progress progress;
    Cons first rest ↦
      match first {
        MkChild child found ↦
          let path : Bytes =
            inside directory.source child
          in
            host_bind
              FullAccess
              Progress
              Progress
              (host_bind
                FullAccess
                (Result IOError Entry)
                Progress
                (behind_link tools tree path found)
                (λseen.
                  match seen {
                    Err cause ↦ fail (cannot_stat path cause) progress;
                    Ok entry ↦
                      let below_it : Task =
                        task_for
                          tree
                          directory.side
                          path
                          (spot_below directory.from child)
                          entry
                          (inside directory.name child)
                          (spot_below directory.at child)
                      in
                        cp_entry
                          tools
                          rounds
                          levels
                          {below_it | fresh = directory.fresh}
                          progress
                  }))
              (λnext. cp_children tools rounds levels tree directory rest next)
      }
  }

-- What an entry of a tree leads to if links are followed there.
proc behind_link
      (tools : Tools) (tree : Tree) (path : Bytes) (found : Result IOError Entry)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match found {
    Err _ ↦ host_pure FullAccess (Result IOError Entry) found;
    Ok entry ↦
      match bool_and (is_link entry.kind) (follows tools.manner tree) {
        True ↦ follow_link tools.cap path;
        False ↦ host_pure FullAccess (Result IOError Entry) found
      }
  }
```

## A directory in itself

`cp -r d d/n` would copy `d/n` into itself for ever. So before anything is made,
the tool asks whether the copy would end up in its source, and then refuses the
operand.

The names on the way to the copy do not tell that alone, since each of them can be a
link. If `d/up` leads to `y`, then `cp -r d d/up` makes `y/d`, which is not in `d`.
And if `lds` leads to `d/s`, then `cp -r d lds` would make `d/s/d`. What counts is
the way after the last link:

- If the source is on it, the copy is in the source. The place that the last link
  leads to belongs to that way.
- If it is not, and there was a link, the tool walks through the source and looks for
  the directory that the last link leads to. It does not follow links there.
- If there was no link, the copy is not in the source.

The path of a target directory [has no link any more](#where-the-sources-go). So
links are met with a name for the target, and with `--parents`.

For this the tool looks at every entry of the source until it has found that
directory. With 300 files it took a tenth of the time that copying them takes. A
directory that cannot be read is passed over. The copying cannot read it either,
so it ends even if the copy is in there. The bound on the depth is that of the
copying. Nothing deeper is found, and then the copying reports the depth.

Another process can change a link after that, or put one in the place of a
directory, and with `-L` a link in the source can lead to the copy. So the copying
also stops at the copy itself when it comes across it, by its identity.

A directory that was an operand is not copied a second time under another name.
GNU would make a hard link there, and says that it will not. With `-L`, and for a
SOURCE with `-H`, it is copied again. With an operand such as `d/.` its entries go
straight into the target. So in `cp -r d/z d/. e` the copy of `d/z` is there
already, under the same name. That is a warning about `d/.`, or a copy into itself
if `d` is the target too.

```ken
proc unless_inside
      (tools : Tools)
      (task : Task)
      (otherwise : HostIO FullAccess Progress)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match task.tree {
    Below _ _ _ _ ↦ otherwise;
    AsOperand ↦
      host_bind
        FullAccess
        Bool
        Progress
        (ends_in tools task.source task.entry.identity task.at.whole)
        (λinside_it.
          match inside_it {
            False ↦ otherwise;
            True ↦ fail (into_itself task.source task.name) (with_taken task progress)
          })
  }

-- Whether a copy at that path would be in the source.
proc ends_in
      (tools : Tools) (source : Bytes) (identity : Identity) (at : Bytes)
    : HostIO FullAccess Bool
    visits [FS] =
  host_bind
    FullAccess
    Way
    Bool
    (way_to tools.cap identity (Cons Bytes b"." (ways_to at)) Elsewhere)
    (λway.
      match way {
        Elsewhere ↦ host_pure FullAccess Bool False;
        ThroughSource ↦ host_pure FullAccess Bool True;
        Behind folder ↦ holds tools.cap tools.limit tools.limit tools.limit source folder
      })

-- The way to the copy after the last link: it goes through the source, or it does
-- not. Then it starts at the directory that the link leads to, if there was one.
data Way = Elsewhere | ThroughSource | Behind Identity

-- A name that is not there leads nowhere. The copy cannot be made, and says why.
proc way_to
      (cap : Cap FullAccess) (identity : Identity) (paths : List Bytes) (way : Way)
    : HostIO FullAccess Way
    visits [FS] =
  match paths {
    Nil ↦ host_pure FullAccess Way way;
    Cons path rest ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        Way
        (look cap path)
        (λfound.
          match found {
            Err _ ↦ host_pure FullAccess Way Elsewhere;
            Ok entry ↦
              match entry.kind {
                Link ↦
                  host_bind
                    FullAccess
                    (Result IOError Entry)
                    Way
                    (follow_link cap path)
                    (λled.
                      match led {
                        Err _ ↦ host_pure FullAccess Way Elsewhere;
                        Ok folder ↦
                          way_to
                            cap
                            identity
                            rest
                            (after identity folder (Behind (folder.identity)))
                      });
                Directory ↦ way_to cap identity rest (after identity entry way);
                Regular ↦ way_to cap identity rest way;
                Special ↦ way_to cap identity rest way
              }
          })
  }

fn after (identity : Identity) (entry : Entry) (otherwise : Way) : Way =
  match same_file identity (entry.identity) {
    True ↦ ThroughSource;
    False ↦ otherwise
  }

-- Whether that directory is somewhere below the path.
proc holds
      (cap : Cap FullAccess)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (path : Bytes)
      (folder : Identity)
    : HostIO FullAccess Bool
    visits [FS] =
  host_bind
    FullAccess
    Listing
    Bool
    (children (MkPlace FullAccess cap path) (MkPlace FullAccess cap path))
    (λlisting.
      match listing {
        Unread _ ↦ host_pure FullAccess Bool False;
        Children entries ↦
          match levels {
            Suc fewer ↦ one_holds cap limit rounds fewer path entries folder;
            Zero ↦
              match rounds {
                Suc left ↦ one_holds cap limit left limit path entries folder;
                Zero ↦ host_pure FullAccess Bool False
              }
          }
      })

proc one_holds
      (cap : Cap FullAccess)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (path : Bytes)
      (entries : List Child)
      (folder : Identity)
    : HostIO FullAccess Bool
    visits [FS] =
  match entries {
    Nil ↦ host_pure FullAccess Bool False;
    Cons first rest ↦
      match first {
        MkChild child found ↦
          match found {
            Err _ ↦ one_holds cap limit rounds levels path rest folder;
            Ok entry ↦
              match is_directory (entry.kind) {
                False ↦ one_holds cap limit rounds levels path rest folder;
                True ↦
                  match same_file folder (entry.identity) {
                    True ↦ host_pure FullAccess Bool True;
                    False ↦
                      host_bind
                        FullAccess
                        Bool
                        Bool
                        (holds cap limit rounds levels (inside path child) folder)
                        (λheld.
                          match held {
                            True ↦ host_pure FullAccess Bool True;
                            False ↦ one_holds cap limit rounds levels path rest folder
                          })
                  }
              }
          }
      }
  }

-- What the way down through the source has to say about a directory.
fn walk_plan
      (manner : Manner) (task : Task) (progress : Progress) (otherwise : DirectoryPlan)
    : DirectoryPlan =
  match walk_problem manner task {
    Some problem ↦ RefuseDirectory problem;
    None ↦
      match follows manner task.tree {
        True ↦ otherwise;
        False ↦
          match other_name task.name task.entry.identity progress.taken {
            None ↦ otherwise;
            Some earlier ↦
              match bytes_deceq_eq (without_dots task.name) (without_dots earlier) {
                True ↦ made_before task.tree otherwise;
                False ↦
                  RefuseDirectory
                    (bytes_concat
                      b"will not create hard link "
                      (around
                        (shell_escape_always_bytes task.name)
                        b" to directory "
                        (shell_escape_always_bytes earlier)))
              }
          }
      }
  }

-- The entry is the copy itself, or a directory that the way down has passed.
fn walk_problem (manner : Manner) (task : Task) : Option Bytes =
  match task.tree {
    AsOperand ↦ None Bytes;
    Below source name copy above ↦
      match same_file copy task.entry.identity {
        True ↦ Some Bytes (into_itself source name);
        False ↦
          match bool_and (follows manner task.tree) (is_among task.entry.identity above) {
            False ↦ None Bytes;
            True ↦
              Some
                Bytes
                (bytes_concat
                  b"cannot copy cyclic symbolic link "
                  (shell_escape_always_bytes task.source))
          }
      }
  }

fn is_among (identity : Identity) (others : List Identity) : Bool =
  match others {
    Nil ↦ False;
    Cons first rest ↦
      match same_file first identity {
        True ↦ True;
        False ↦ is_among identity rest
      }
  }

-- The entry has its copy already. As GNU does, this speaks of the operand that it is in.
fn made_before (tree : Tree) (otherwise : DirectoryPlan) : DirectoryPlan =
  match tree {
    AsOperand ↦ otherwise;
    Below source name _ _ ↦
      match otherwise {
        VisitDirectory ↦ RefuseDirectory (into_itself source name);
        LeaveDirectory ↦ otherwise;
        RefuseDirectory _ ↦ otherwise;
        WarnOnly _ ↦ otherwise;
        MakeDirectory ↦ WarnOnly (named_again source Directory);
        ReplaceByDirectory _ _ ↦ WarnOnly (named_again source Directory);
        FillDirectory _ ↦ WarnOnly (named_again source Directory)
      }
  }

-- The components of a path, each after a slash, without those that are only a dot.
fn without_dots (path : Bytes) : Bytes =
  list_to_bytes (real_components (Nil UInt8) (bytes_to_list path))

-- `run` has the octets of the component so far, newest first.
fn real_components (run : List UInt8) (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ real_component run;
    Cons octet rest ↦
      match octet {
        47 ↦ list_append UInt8 (real_component run) (real_components (Nil UInt8) rest);
        _ ↦ real_components (Cons UInt8 octet run) rest
      }
  }

fn real_component (run : List UInt8) : List UInt8 =
  match list_to_bytes run {
    b"" ↦ Nil UInt8;
    b"." ↦ Nil UInt8;
    _ ↦ Cons UInt8 (47 : UInt8) (reverse UInt8 run)
  }

fn into_itself (source : Bytes) (name : Bytes) : Bytes =
  bytes_concat
    b"cannot copy a directory, "
    (around
      (shell_escape_always_bytes source)
      b", into itself, "
      (shell_escape_always_bytes name))

-- The other name under which this directory was copied as an operand.
fn other_name (name : Bytes) (identity : Identity) (taken : List Taken) : Option Bytes =
  match taken {
    Nil ↦ None Bytes;
    Cons first rest ↦
      match first {
        MkTaken to from _ directory ↦
          match bool_and directory (same_file from identity) {
            False ↦ other_name name identity rest;
            True ↦
              match bytes_deceq_eq to name {
                True ↦ other_name name identity rest;
                False ↦ Some Bytes to
              }
          }
      }
  }
```

## Reading a directory

`readDirectoryEntries` reads a directory to its end. It is closed before the first
entry is copied, so the copies cannot disturb the reading, and one directory is
open at a time. The entries are copied in the order of their inode numbers, as
GNU does. Hard links to one file have the same number, and keep the order in which
the host lists them. That order shows in the `-v` lines and in the messages.

The bound is 2^24 reads of a directory, or 16,777,216. A larger one would be
reported with `File too large`, and the exit code would be 1. With a debug build a
read takes about a tenth of a second, and at most 1,024 names came with one, so
the bound is 19 days away before the first of its entries is looked at.

```ken
-- An entry and what it is.
data Child = MkChild Bytes (Result IOError Entry)

data Listing = Children (List Child) | Unread Bytes

const batch_doublings : Nat = mul four six

-- The names come from one place, and what each entry is from the other.
proc children
      (listed : Place FullAccess) (looked_at : Place FullAccess)
    : HostIO FullAccess Listing
    visits [FS] =
  host_bind
    FullAccess
    Names
    Listing
    (match listed {
      MkPlace cap asked ↦ names_in cap asked
    })
    (λnames.
      match names {
        NamesUnread why ↦ host_pure FullAccess Listing (Unread why);
        NamesRead entries ↦
          match looked_at {
            MkPlace cap asked ↦ described_children cap asked entries (Nil Child)
          }
      })

data Names = NamesRead (List DirEntry) | NamesUnread Bytes

proc names_in (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess Names visits [FS] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult Names Names))
    Names
    (withDirectory FullAccess Names Names cap path (λdir. as_error Names (read_names dir)))
    (λopened.
      host_pure
        FullAccess
        Names
        (match opened {
          Err failure ↦ NamesUnread (io_error_text (cause_of failure));
          Ok bracket ↦
            match bracket_end Names bracket {
              MkEnd answer unreleased ↦
                match answer {
                  Some names ↦ names;
                  None ↦
                    NamesUnread
                      (match unreleased {
                        None ↦ b"Unrecognized error";
                        Some e ↦ resource_reason e
                      })
                }
            }
        }))

proc read_names (dir : DirectoryHandle) : HostIO FullAccess Names visits [FS] =
  host_bind
    FullAccess
    DirectoryListing
    Names
    (readDirectoryEntries FullAccess dir batch_doublings)
    (λlisting.
      host_pure
        FullAccess
        Names
        (match listing {
          DirectoryListed entries ↦ NamesRead entries;
          DirectoryUnreadable _ e ↦ NamesUnread (resource_reason e);
          DirectoryExceeded _ ↦ NamesUnread b"File too large"
        }))

proc described_children
      (cap : Cap FullAccess) (path : Bytes) (entries : List DirEntry) (seen : List Child)
    : HostIO FullAccess Listing
    visits [FS] =
  match entries {
    Nil ↦
      host_pure
        FullAccess
        Listing
        (Children (merge_sort Child earlier_inode (reverse Child seen)));
    Cons first rest ↦
      match first {
        DirEntry.MkDirEntry name _ ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Listing
            (look cap (asked_inside path name))
            (λfound. described_children cap path rest (Cons Child (MkChild name found) seen))
      }
  }

fn earlier_inode (left : Child) (right : Child) : Bool =
  leq_int (inode_of left) (inode_of right)

fn inode_of (child : Child) : Int =
  match child {
    MkChild _ found ↦
      match found {
        Err _ ↦ 0;
        Ok entry ↦ digits_of entry.identity
      }
  }
```

## Names

The name inside a directory is the directory without the slashes at its end, a
slash, and the name. The rest stays as it was typed, so `cp -r d/. e` copies
`d/./i` to `e/./i`, and the messages say so.

```ken
fn inside (directory : Bytes) (name : Bytes) : Bytes = name_below directory name

-- The name with `--parents`. A whole path brings its own slash.
fn whole_below (directory : Bytes) (source : Bytes) : Bytes =
  match starts_in_slash source {
    True ↦ bytes_concat (without_final_slashes directory) source;
    False ↦ inside directory source
  }

fn starts_in_slash (path : Bytes) : Bool =
  match bytes_to_list path {
    Nil ↦ False;
    Cons first _ ↦
      match first {
        47 ↦ True;
        _ ↦ False
      }
  }

fn without_first_slashes (path : Bytes) : Bytes =
  list_to_bytes (skip_slashes (bytes_to_list path))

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

-- Each part of a path that ends before a slash.
fn ways_to (path : Bytes) : List Bytes = ways (bytes_to_list path) (Nil UInt8)

fn ways (octets : List UInt8) (before : List UInt8) : List Bytes =
  match octets {
    Nil ↦ Nil Bytes;
    Cons first rest ↦
      match first {
        47 ↦
          Cons
            Bytes
            (list_to_bytes (reverse UInt8 before))
            (ways rest (Cons UInt8 first before));
        _ ↦ ways rest (Cons UInt8 first before)
      }
  }

fn ends_in_slash (path : Bytes) : Bool =
  match backwards path {
    Nil ↦ False;
    Cons last _ ↦
      match last {
        47 ↦ True;
        _ ↦ False
      }
  }

fn names_itself (path : Bytes) : Bool =
  match base_name path {
    b"" ↦ True;
    b"." ↦ True;
    b"/" ↦ True;
    _ ↦ False
  }
```

## Output and messages

Every name in a message or a `-v` line is quoted as a shell word. A failed write
of a `-v` line does not stop the copies. It is reported at the end, with the
reason only if no message came after the last lost line.

```ken
-- The line for a copy, with the name that the old file gets.
fn copy_line (task : Task) : Bytes =
  let line : Bytes =
    arrow_text task.source task.name
  in
    match task.aside {
      None ↦ bytes_concat line b"\n";
      Some backup ↦
        match backup {
          MkOldName name _ ↦
            bytes_concat
              line
              (around b" (backup: " (shell_escape_always_bytes (as_shown task name)) b")\n")
        }
    }

fn arrow_text (source : Bytes) (name : Bytes) : Bytes =
  around (shell_escape_always_bytes source) b" -> " (shell_escape_always_bytes name)

-- A line for `--debug` only.
proc explain
      (manner : Manner) (line : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match manner.says {
    Silent ↦ host_pure FullAccess Progress progress;
    EachCopy ↦ host_pure FullAccess Progress progress;
    EachStep ↦ announce manner line progress
  }

proc announce
      (manner : Manner) (line : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match is_silent manner.says {
    True ↦ host_pure FullAccess Progress progress;
    False ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        Progress
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout line))
        (λsent.
          host_pure FullAccess Progress {progress | output = after_write sent progress.output})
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
  told True message progress

proc warn
      (message : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  told False message progress

proc told
      (failure : Bool) (message : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Progress
    (report message)
    (λ_.
      host_pure
        FullAccess
        Progress
        {progress | failed = bool_or
        failure
        progress.failed, output = after_message
        progress.output})

-- Writes `cp: ` and the message to stderr.
proc report (message : Bytes) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console
    FullAccess
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"cp: " message b"\n"))

fn because (name : Bytes) (cause : IOError) : Bytes =
  around (shell_escape_always_bytes name) b": " (io_error_text cause)

fn cannot_create (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot create regular file " (because name cause)

fn cannot_remove (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot remove " (because name cause)

fn cannot_stat (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot stat " (because name cause)

-- GNU quotes this one name in another way.
fn cannot_set_mode (manner : Manner) (name : Bytes) (cause : IOError) : Bytes =
  match manner.kept.mode {
    SameMode ↦
      bytes_concat
        (around b"preserving permissions for " (quote_operand_bytes name) b": ")
        (io_error_text cause);
    MaskedMode ↦ bytes_concat b"cannot set the mode of " (because name cause);
    FreshMode ↦ bytes_concat b"cannot set the mode of " (because name cause)
  }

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

-- A host error has the C library's text. Every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ b"Unrecognized error"
  }

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

A `withResource`, `withDirectory` or `withBuffer` whose release fails keeps the
body's error but not its value, so every body returns its result as an error.

```ken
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
      (r : Type) (action : HostIO FullAccess r)
    : HostIO FullAccess (ResourceBodyResult r r)
    visits [FS] =
  host_bind
    FullAccess
    r
    (ResourceBodyResult r r)
    action
    (λvalue. host_pure FullAccess (ResourceBodyResult r r) (ResourceBodyErr r r value))
```

## Exit codes

- **0:** Every source was copied, or stayed out because of `-n`, `-u` or
  `--update=none`, or as a repeated operand.
- **1:** An option or operand was refused, something was not copied, also after an
  answer to `-i`, or standard output refused a `-v` line. The rest was copied.

These are GNU's codes.

```ken
proc finish (progress : Progress) : HostIO FullAccess ExitCode visits [Console] =
  match write_error_text progress.output {
    Some problem ↦ complain problem;
    None ↦
      host_pure
        FullAccess
        ExitCode
        (match progress.failed {
          True ↦ ExitCode.Failure 1;
          False ↦ ExitCode.Success
        })
  }

-- Reports the message and exits with 1, whether or not it could be written.
proc complain (message : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 1))
```

## What another process can change

The tool looks at a name and then opens it, and another process can change the
name in between. So the tool asks each file that it opened which one it is, and it
reads or writes only the one that it looked at. What remains:

- **A directory can be replaced by a link** while the tool runs. Where it goes
  [from an open directory](#from-an-open-directory), it copies nothing that the
  link leads to, and puts nothing there. It can still be led to other files with
  `-L`, with `-l`, through a link in the place of a file, with `--parents` over a
  link that is there, with `--copy-contents` and `--keep-directory-symlink`
  together, and where SOURCE is one file or DEST is the name of one. So do not use
  these as root in a tree in which somebody else can write.
- **The source cannot be lost.** That does not rest on looking, as [shown
  above](#a-file-that-exists).
- **A pipe or a device can be opened by mistake** if it takes the name just before
  that. Nothing is read from it or written to it, but its other end sees that it was
  opened.
- **Another file can get the mode, the times or the owner of the source** if another
  process puts it under the name just before they are given, since Ken changes them
  by name. Before the owner the tool looks whether the name still leads to its file
  or directory. For a copied link it does not. If the mode went astray, no octet is
  written: the new file does not have the mode, and the tool stops. This takes the
  right to write to the directory of the copy.
- **A set-user-ID or set-group-ID bit** is given last, and just before that the name
  must still lead to the copy. In the moment between, the same thing can happen, and
  the tool reports it.
- **A new file can be moved** after the tool has looked at its name for the last
  time. The octets go into the file wherever it is. It has its mode by then.
- **Someone who opened the new file while it was empty** can read what is written
  later. That needs a source that others may read, write or execute, and a copy
  without `--preserve=mode`. Every other copy starts as a private file. GNU creates
  the file with its final mode, so nobody can.
- **Someone who opened a new directory while it was empty** can list it later, and
  can put something into it at first if the mask lets others write. That needs the
  same kind of source and copy. For a directory that `--parents` makes,
  `--preserve=mode` alone does not prevent it, but `-p` does.
- **Whatever has the name at that moment goes**, if a copy takes the place of a
  file or if `-b` renames one. The rename asks nothing. Only if a directory has
  come there does it fail.
- **A backup with a number** goes under a name that nothing had a moment before. If
  another run makes a backup with the same number in that moment, this one replaces
  it. GNU's rename refuses that and takes the next number. It takes two runs that
  copy to one name at the same time.
- **After the answer to `-i`** the file is not looked at again before it goes, but
  if the copy is written into it, it must still be the one that was asked about.
- **A link** is made only under a free name. If something has taken the name since
  the tool looked, it stays, and the tool says `File exists`.
- **A repeated source** is recognized by the directories that hold the two. If one
  of them is replaced before the tool looks, a warning with exit 0 can become a
  refusal with exit 1, or the reverse. Once the first copy is there, no file
  changes in either case.
- **`-n`** can be overtaken only by a file that appears after the check. It is not
  replaced: the tool creates a new file only if the name is free, and says `File
  exists`.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, except where
it says otherwise:

- **Special files.** Ken cannot make a named pipe, a socket or a device. Under `-r` or
  `-a`, but not with `--copy-contents`, each is reported by name and not copied,
  whether it is an operand or in the tree, and the exit is 1. GNU makes another one.
  With `-n` it is passed over without a message if something has the name of its copy,
  as in GNU. `-l` and `-s` link to one as GNU does. The rows have pipes and sockets, and
  `/dev/null` and the standard streams of the test, since a test may not make a device.
- **Extended attributes and access control lists** are not copied, and Ken cannot see
  them. So with `-a`, `--preserve=xattr` and `--preserve=all` **a copy can lack them
  without a warning**. GNU copies extended attributes with these options. By its
  manual, `-p` keeps access control lists too, and that was not measured. No row has
  a file with either.
- **A directory in itself.** `cp -r d d/n` copies nothing. GNU copies a part first
  and then gives the same message. If a link is on the way to the source or to the
  copy, GNU's message can be another one: that it will not make a hard link. It is
  for `cp -r d lds/n`. With `-L`, a link in the source can lead to the directory
  that the copy goes into. GNU then copies its own copy again and again, until a
  path is too long. The tool stops when it comes to the copy.
- **The mode of a new file** goes by reading where GNU goes by executing. So a
  mask that treats the two differently gives another mode: with mask 111, `cp x n`
  makes `n` 755, and GNU 644. With mask 400 it is 255, and GNU's 355.
- **The mode of an existing file** under `--preserve=mode` is set before its
  contents. So if the copy then fails, the file has the new mode already. No row has
  this.
- **Times that cannot be set.** Both report it and exit with 1. GNU then does not
  give the owner or the mode either, so a new file is left for its owner only. Here
  the mode has been given before, unless the file was to change hands, and a
  directory has its owner and its mode. For a directory that `--parents` has made,
  GNU says `failed to preserve times for` where the tool says `preserving times
  for`.
- **What another user has.** A file that is there may be written, but its mode
  cannot be set since it is another user's. If the owner is to be kept too, and the
  times are not, GNU exits with 1 and gives no reason. The tool says `preserving
  permissions for 'g': Operation not permitted`. For a directory it says that beside
  the message about the times. If the file has the right mode already, as with `cp
  --preserve=mode a b`, there is nothing to do and the exit is 0. GNU asks for the mode
  all the same, and ends with `preserving permissions for 'b': Operation not permitted`
  and exit 1.
- **The old file outlives a copy that fails.** With `--remove-destination`, `-f`
  and `--preserve=links`, and where a link is copied or a pipe is linked to, GNU
  removes the file first.
  If the copy then fails, the file is lost, or there is a part of the new one.
  Here the old file is still there. So `cp --remove-destination la la`, where `la`
  leads to `a`, gives a copy of `a` with the name `la`, while GNU removes the link
  and then finds no source. The line `removed 'x'` comes after the line of the
  copy and not before, and only if it is true. If the old file cannot be removed,
  GNU does not print the line of the copy, and the tool does. The old and the new
  file need room on the disk at the same time.
- **A file onto itself through a link.** With a link `l` to `.`, `cp
  --remove-destination l/f .` says that `l/f` and `./f` are the same file. GNU says
  that only if the file has no other name. Else it removes `f` and then finds no
  source. With `-b` GNU never finds the source, and gives `f` its name back. Here `f`
  is a copy then, and the old file is the backup.
- **A link on the way to itself.** With a link `cur` to `.`, `cp -T
  --remove-destination f cur/cur` puts the copy in the place of `cur`, and so do
  `-l`, `-s` and a copied link. GNU removes the link first. Then `cur/cur` leads
  nowhere, so the copy fails and the link is lost. In `cp -rT new cur/.`, where `new`
  has an entry `cur`, this ends the copying for GNU, with `-b` too: nothing that comes
  after is copied. Here `cur/.` is open by then, and all of it is. GNU does the same
  for `cp -r new/. cur`.
- **The mode of a directory in the place of such a link.** `cp -ab x/cur cur`, where
  `x/cur` is a directory, gives the new directory its mode, with `-p` and
  `--preserve=mode` as with `-a`. GNU looks for `cur/cur` once more to set it, and
  that is a name inside the new directory by then. If nothing has the name, GNU says
  `preserving permissions for 'cur/cur': No such file or directory`, and the
  directory does not get its mode. If a file has it, that file gets the mode, without
  a message. So a private file can become open to everyone. The same is true of a
  directory that is copied later in the same command: GNU looks for it through the
  link, which is gone, and reports it.
- **A path of more than 4,095 octets** works, since the host goes from folder to
  folder. GNU says `File name too long`. No row has this, since the test may not open
  such a path.
- **`--reflink=always`** always fails with `Operation not supported`, since Ken
  has no operation for it. GNU gives the same message on a file system that cannot
  do it, but by then it has emptied or removed the old file. Here that is
  untouched, and the message is the same if the copy could not have been made for
  another reason. For a pipe GNU says `Invalid argument`.
- **`--sparse`** changes nothing, and no copy has holes.
- **`--debug`** always says `copy offload: avoided, reflink: no, sparse detection:
  no`, which is true here. GNU gives that line with `--reflink=never` and has
  others for its own ways to copy. For a copy that fails there is no such line.
- **A backup is not made if the source would go.** `cp -bP a~ a`, where `a~` is a
  link, is refused with `backing up 'a' might destroy source`. GNU has that
  message only if `a~` is not copied as a link. Here it replaces the link by the
  backup and then cannot read it.
- **`-b` with a directory that is named with a dot at the end.** `cp -rb d/. b`,
  where `b` is a file, makes the directory `b`. Here the file is `b~` then. GNU
  makes no backup. It removes the file, so that its text is lost, or it fails with
  `File exists`.
- **With `-b` the copy comes before the backup.** GNU renames the old file first. If
  the copy then fails, it gives the file its name back, with a line `(unbackup)`
  under `-v`. But an older backup with that name is lost by then, and so is the
  source if it is a link that leads to one. Here both are still there. It also
  shows in other ways:
  - `cp -b lla la`, where `lla` leads to `la`, copies the file. GNU renames `la` and
    then finds no source.
  - `cp -b b a`, where `a~` is another name of `a`, works. GNU says `File exists`,
    since a rename between two names of one file does nothing.
  - `cp -dvb --backup=numbered b b l`, where `b` has a second name and `l` is a
    directory, makes the copy and gives it a second name, `l/b.~1~`. GNU renames the copy
    and then does not find it: `cannot create hard link 'l/b' to 'l/b': No such file or
    directory`, exit 1.
  - `cp -rvub --backup=numbered -L d e`, where `d/up` is a link back to `d` and `e/d/up`
    is a file, refuses the link before the file is renamed. GNU renames the file first and
    gives it its name back, so it has one more line, with `(unbackup)`.
  - `cp -bl l a`, where `l` leads to `a~`, makes `a` a name of the older backup. GNU
    makes it one of the old `a`, and the older backup is lost.
  - `cp -bs l a` with such a link is refused with `backing up 'a' might destroy
    source`. GNU makes the link, and the older backup is lost.
  - `cp -a --backup=numbered a ha a e`, where `a` and `ha` are one file, gives the
    third copy a name of its own. GNU renames `e/a` and then does not find it.
  - If the old file cannot be renamed, GNU does not print the line of the copy, and
    the tool does. If the source cannot be read either, the message is about that.
  - If the mode, the times or the owner cannot be set, the copy stays, with exit 1,
    and the old file is the backup. GNU takes the copy away and gives the old file
    its name back.
- **The reason at a link with a slash.** `cp -T -f -b b e/ld/`, where `ld` leads to a
  directory, says `cannot remove 'e/ld/': Is a directory`. GNU says `Not a directory`.
- **A number that is taken.** In a directory that may be searched but not listed, GNU
  does not end if `a.~1~` is there. The tool says `cannot backup 'd/a': File exists`.
- **A name that gets too long** with the suffix of a backup is an error, `File
  name too long`, and nothing changes. GNU cuts a name that would have 255 octets
  or more, so that two files can get one backup.
- **`--parents` after a directory was made.** Once GNU has made a directory on the
  way, it takes the names of all later sources for new ones, and fails with `File
  exists` if one is there. Here each name is looked at, and `-b`, `-i` and `-n`
  count for it. So `cp -r --parents s/. e` copies what is in `s`. GNU makes `e/s` for the
  way, says `cannot create directory 'e/s/.': File exists`, and copies nothing.
- **`--parents` with a SOURCE that ends in `..`.** `cp -r --parents d/s/.. e` makes `e/d`
  and `e/d/s`, says `cannot create directory 'e/d/s/..': File exists`, and copies
  nothing. So does GNU, unless both directories were there before: then it copies what is
  in `d` to `e/d/s/..`. On the way to `..` alone there is no directory to make. So
  `cp -r --parents .. e` says `cannot create directory 'e/..': File exists` here, and
  GNU copies what is in `..` to `e/..`.
- **Whether a file can be written**, in the question of `-i`: a directory or a
  special file counts as writable if its mode lets anyone write.
- **A directory that is its own copy through a link.** With `--remove-destination` or
  `-b`, `cp -r ld/. d`, where `ld` leads to `d`, copies nothing. GNU says of each entry
  that the two are the same file, and the tool says it once, of the directory.
- **`-u` and two names of one source.** `cp -u a ha e`, where `a` and `ha` are one
  file and `e/a` and `e/ha` are both newer, leaves both alone. GNU removes the
  newer `e/ha` and makes it a name of `e/a`, without a message. The tool does that
  only with `--preserve=links`, which asks for one file, and not with `-l`.
- **`-u` with times in coarse steps.** If the file system of the copy cuts the
  times that `-p` gives, the copy is older than its source, and `-u` copies again.
  GNU's manual says that it allows for that. No row has this.
- **`--help` and `--version`** print the tool's own texts.
- **An existing file is not emptied first** if the source is a plain file. It is
  written over and then cut, so another process that reads it meanwhile sees new and
  old octets, and not a short file. The result is the same.
- **The access time of a directory** below SOURCE can be later than with GNU, if
  times are kept and a link is on the way to a DEST that is the name of the copy: the
  tool has then [looked through the source](#a-directory-in-itself) before the
  copying. The same is true of
  a link that is a SOURCE, if a file has the name of its copy, since the tool looks
  where the link leads. No row has the second case.
- **A directory that may be listed but not searched.** No entry in it can be
  examined, and each is reported. GNU has the inode numbers from the listing and
  goes by them. Ken's directory entry has none, so the messages come in the order
  of the listing. The messages themselves, the exit code and the files are GNU's.
- **A pipe whose reader has gone.** Both make every copy. GNU is then ended by
  SIGPIPE, without a word. `ken` ignores that signal, so the tool reports
  `write error: Broken pipe` and exits 1. If the reader of a pipe that is the copy
  goes, the message is `error writing 'p': Broken pipe`.
- **`cp -v f /dev/stdout`** prints its line before the text, as GNU does on a terminal.
  Elsewhere GNU prints the line at the end. So with a pipe the text comes first. With a
  file, as in `cp -v f /dev/stdout > g`, GNU writes the line over the start of the text.
  Here the text is written over the line, and `g` has all of the text.
- **A closed standard output** takes every `-v` line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **A file under a lease** of another process is not written, with the message
  `Resource temporarily unavailable`. GNU waits until the lease ends.
- **Holes in a sparse file** are written as zeros. GNU leaves them out. The contents
  are equal, and only the space on the disk differs.

## Speed

One run each with an optimized build of `ken`, on a busy machine. The time is
processor time, and 1.8 s of each run is checking the program.

| Source | Options | Time | Peak memory |
|---|---|---|---|
| a file of 1 octet | `-r` | 1.8 s | 83 MiB |
| a file of 1 MiB | `-r` | 6.6 s | 115 MiB |
| a file of 4 MiB | `-r` | 21.1 s | 110 MiB |
| a directory of 2,000 files of about 17 octets | `-r` | 46.1 s | 83 MiB |
| the same | `-a` | 48.9 s | 77 MiB |
| a directory of 1,000 files with two names each | `-a` | 33.8 s | 77 MiB |
| a tree of 100 levels | `-r` | 7.4 s | 83 MiB |
| 1,000 files onto files of the same names | `--remove-destination` | 26.9 s | 83 MiB |
| the same | `-b` | 94.1 s | 86 MiB |

With `-b` the tool reads the whole directory for each file that is there, to see
whether it has a backup with a number. So the time grows with the square of the
number of files. `--backup=simple` does not read it.

Nearly all of the time for a large file is the interpreter's cost for each octet of
a buffer. It belongs to the runtime. In order it is higher: on another day, 4 MiB
from a pipe or into one took 23 s, and 16 s from file to file. Each run needed 94
MiB of memory, and so did one with a single octet.

## Authoring findings

- **An open file cannot be given a mode, times or an owner.** `change_entry_mode`,
  `set_entry_times` and `change_entry_owner` take a path, so another file can get
  them. For the mode and the owner, the tool can find out afterwards from the file
  that it holds.
- **No file can be created with a mode of the program's choice**, only as a private
  one. That is why the empty file gets its mode in a second step.
- **No open waits for the reader of a pipe and never makes a file.**
  `ResourceWriteExisting` makes none and does not wait. `ResourceWriteCreate` waits,
  but makes a file where a link leads nowhere. So the tool has to ask again and
  again.
- **A `record` cuts a file in two.** Nothing above it can use a name from below it,
  while between other declarations the order does not matter. So all records of this
  page come first. Two of them would read better where they are used.
- **A record literal does not get its type from a `match` around it.** In an arm it
  needs the type written after it, as in `({ r | a = x } : R)`.
- **The native build.** `ken native-build` had given no program and no diagnostic
  after 110 seconds, when it was stopped. An earlier version of this page, without
  links and attributes, was given 25 minutes, with the same result. The cause is not
  known. The tool runs in the interpreter and makes no native claim.
- **`ken fmt` puts a whole record on one line** and breaks a line that gets too long
  in the middle of a type. So the records of this page are small, and the options
  are in groups.
- **Whether a file can be written** can be asked only by opening it. That is no
  way for a directory or a pipe.
- **A name cannot be given only if it is free.** `rename_file` replaces what is
  there. So a backup with a number looks at the name first, and one that another run
  makes in the moment between is lost.
- **Copied code.** The option loop and the long options follow `examples/ln`, the
  names and the messages `examples/mv`, and the bound on the depth and the random
  name `examples/rm` and `examples/ln`.
  No catalog package holds a walk over a tree.
