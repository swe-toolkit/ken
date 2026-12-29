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
| `-n`, `--no-clobber` | leave an existing file alone, without a message |
| `-v`, `--verbose` | print a line for each file and directory |
| `-T`, `--no-target-directory` | take DEST as a name even if it is a directory |
| `-t`, `--target-directory=DIR` | copy every SOURCE into DIR |
| `-Z`, `--context[=CTX]` | nothing, as on a system without SELinux |
| `--help`, `--version` | print a text about the tool |

A LIST has names with commas between them: `mode`, `timestamps`, `ownership`,
`links`, `context`, `xattr` and `all`. What Ken cannot keep is under
[Divergences](#divergences-from-gnu).

Two things must not happen, and most of this program is about them. A copy must
not [empty its own source](#a-file-that-exists), whichever way the two names lead
to one file. And the copy must not [be open to more people than the
source](#a-new-file), not even while it is being written.

## Contents

1. [The data](#the-data)
2. [The entry point](#the-entry-point)
3. [Options and operands](#options-and-operands)
4. [Long options](#long-options)
5. [What to keep](#what-to-keep)
6. [Where the sources go](#where-the-sources-go)
7. [One source](#one-source)
8. [What a path names](#what-a-path-names)
9. [What stands in the way](#what-stands-in-the-way)
10. [A file](#a-file)
11. [Links](#links)
12. [Two names of one file](#two-names-of-one-file)
13. [A new file](#a-new-file)
14. [Modes](#modes)
15. [Times](#times)
16. [A file that exists](#a-file-that-exists)
17. [The octets](#the-octets)
18. [A directory](#a-directory)
19. [A directory in itself](#a-directory-in-itself)
20. [Reading a directory](#reading-a-directory)
21. [Names](#names)
22. [Output and messages](#output-and-messages)
23. [Exit codes](#exit-codes)
24. [What another process can change](#what-another-process-can-change)
25. [Divergences from GNU](#divergences-from-gnu)
26. [Speed](#speed)
27. [Authoring findings](#authoring-findings)

## The data

The program declares `program capabilities FS AFull FollowWithinScope`: it reads
and writes under the working directory, and follows a symbolic link that stays
there.

These records go through the whole program. They stand first because in Ken nothing
above a `record` can use what comes below it.

```ken
program capabilities FS AFull FollowWithinScope

import Algorithm.Sorting.MergeSort (merge_sort)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (FS,
    change_entry_mode,
    change_mode,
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

import Capability.Filesystem.Path.Posix (MkPath, path_render)

import Capability.Filesystem.Path.Resolve
  (Answer,
    CannotTell,
    Fails,
    Follow,
    LastMayMiss,
    Name,
    Resolved,
    job_in,
    resolve,
    same_name,
    segments_of,
    steps_of,
    travel)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_entropy, host_fs, host_pure)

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

import Capability.System.IO
  (DirectoryExceeded,
    DirectoryListed,
    DirectoryListing,
    DirectoryUnreadable,
    ReadRangeComplete,
    ReadRangeEnd,
    ReadRangeEof,
    ReadRangeError,
    ReadRangeFailed,
    ReadRangeShort,
    ReadRangeStepFailed,
    readDirectoryEntries,
    readRange,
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

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Sums.Combinators (is_some)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)
```

What the options ask for, and what the arguments hold:

```ken
-- Which links are the way to what is copied. The others are copied themselves.
data Followed = NoLinks | OperandLinks | AllLinks

-- The mode of a copy: that of the source less the mask, exactly that of the
-- source, or that of any new file.
data ModeRule = MaskedMode | SameMode | FreshMode

-- Whether directories are copied, what -L, -H or -P said last, and -l and -s.
record What {
  recursive : Bool, followed : Option Followed, hard : Bool, symbolic : Bool
}

-- What --preserve asks for.
record Kept {
  mode : ModeRule, owner : Bool, times : Bool, links : Bool, context : Bool
}

-- What to do about DEST: -f, -n and -T.
record Existing {
  forced : Bool, keeps : Bool, exact : Bool
}

record Manner {
  what : What, kept : Kept, existing : Existing, verbose : Bool
}

-- The manner, DIR, the operands and the warnings, both newest first.
record Settings {
  manner : Manner, directory : Option Bytes, operands : List Bytes, warnings : List Bytes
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

-- What is to be copied: where it was found, its name, what it is, and the name of
-- the copy.
record Task {
  tree : Tree, source : Bytes, entry : Entry, name : Bytes
}
```

What the copies need, and what they leave:

```ken
-- The path of the working directory, and a name for a link that is not in its place
-- yet.
record Site {
  working : Bytes, spare : Bytes
}

-- What every copy needs. `into` says that the copies go into a directory that was
-- named.
record Tools {
  cap : Cap AFull, site : Site, manner : Manner, into : Bool, chunk : BufferHandle, limit : Nat
}

-- Where a source went, which file it is, how it was named, and whether it is a
-- directory.
data Taken = MkTaken Bytes Identity Bytes Bool

-- The name of a copy, and whether it is a symbolic link.
data Written = MkWritten Bytes Bool

data Shelf = NoCopies | Shelved Identity Bytes Shelf Shelf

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
wrong option or the text of `--help`, and then two choices that cannot be met.

```ken
proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env working ↦
          match read_options
            (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
            no_settings argv {
            MkReading settings ending ↦
              host_bind
                AFull
                Unit
                ExitCode
                (say_warnings (reverse Bytes settings.warnings))
                (λ_.
                  match ending {
                    Some reason ↦ finish_early reason;
                    None ↦
                      match impossible settings.manner {
                        Some problem ↦ complain problem;
                        None ↦ cp_settled cap working settings
                      }
                  })
          }
      }
  }

proc say_warnings (warnings : List Bytes) : HostIO AFull Unit visits [Console] =
  match warnings {
    Nil ↦ host_pure AFull Unit MkUnit;
    Cons first rest ↦
      host_bind AFull (Result IOError Unit) Unit (report first) (λ_. say_warnings rest)
  }

proc finish_early (ending : Ending) : HostIO AFull ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        AFull
        (Result IOError Unit)
        ExitCode
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λsent.
          match write_error_text (after_write sent NoneLost) {
            None ↦ host_pure AFull ExitCode ExitCode.Success;
            Some problem ↦ complain problem
          })
  }

fn impossible (manner : Manner) : Option Bytes =
  match bool_and manner.what.hard manner.what.symbolic {
    True ↦ Some Bytes (misuse b"cannot make both hard and symbolic links");
    False ↦
      match manner.kept.context {
        True ↦ Some Bytes b"cannot preserve security context without an SELinux-enabled kernel";
        False ↦ None Bytes
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-t` takes
the rest of its cluster or the next argument.

An option is a function that changes the `Manner`, so the later one of two
counts, and `-a` is the sum of others. `-n` counts wherever it stands, also before
`-f`.

GNU's other options are refused by name, before anything is copied. To ignore one
would be worse: `-i` asks first, and `-b` keeps what is replaced.

```ken
const copies_of_files : What =
  {recursive = False, followed = None Followed, hard = False, symbolic = False}

const nothing_kept : Kept =
  {mode = MaskedMode, owner = False, times = False, links = False, context = False}

const written_over : Existing = {forced = False, keeps = False, exact = False}

const plain_manner : Manner =
  {what = copies_of_files, kept = nothing_kept, existing = written_over, verbose = False}

const no_settings : Settings =
  {manner = plain_manner, directory = None Bytes, operands = Nil Bytes, warnings = Nil Bytes}

fn with_what (change : What → What) (manner : Manner) : Manner =
  {manner | what = change manner.what}

fn with_kept (change : Kept → Kept) (manner : Manner) : Manner =
  {manner | kept = change manner.kept}

fn with_existing (change : Existing → Existing) (manner : Manner) : Manner =
  {manner | existing = change manner.existing}

fn recursively (manner : Manner) : Manner = with_what (λwhat. {what | recursive = True}) manner

fn following (which : Followed) (manner : Manner) : Manner =
  with_what (λwhat. {what | followed = Some Followed which}) manner

fn with_hard_links (manner : Manner) : Manner = with_what (λwhat. {what | hard = True}) manner

fn with_symbolic_links (manner : Manner) : Manner =
  with_what (λwhat. {what | symbolic = True}) manner

fn forcing (manner : Manner) : Manner =
  with_existing (λexisting. {existing | forced = True}) manner

fn keeping (manner : Manner) : Manner =
  with_existing (λexisting. {existing | keeps = True}) manner

fn verbosely (manner : Manner) : Manner = {manner | verbose = True}

fn exactly (manner : Manner) : Manner =
  with_existing (λexisting. {existing | exact = True}) manner

fn preserving_links (manner : Manner) : Manner = keep_links True (following NoLinks manner)

fn preserving (manner : Manner) : Manner =
  keep_mode True (keep_owner True (keep_times True manner))

fn archiving (manner : Manner) : Manner = recursively (following NoLinks (keep_all True manner))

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

data Letter = Changes (Manner → Manner) | TakesDirectory | Unsupported | Unknown

fn letter_meaning (letter : UInt8) : Letter =
  match letter {
    72 ↦ Changes (following OperandLinks);
    76 ↦ Changes (following AllLinks);
    80 ↦ Changes (following NoLinks);
    82 ↦ Changes recursively;
    83 ↦ Unsupported;
    84 ↦ Changes exactly;
    90 ↦ Changes (λmanner. manner);
    97 ↦ Changes archiving;
    98 ↦ Unsupported;
    100 ↦ Changes preserving_links;
    102 ↦ Changes forcing;
    105 ↦ Unsupported;
    108 ↦ Changes with_hard_links;
    110 ↦ Changes keeping;
    112 ↦ Changes preserving;
    114 ↦ Changes recursively;
    115 ↦ Changes with_symbolic_links;
    116 ↦ TakesDirectory;
    117 ↦ Unsupported;
    118 ↦ Changes verbosely;
    120 ↦ Unsupported;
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
          Unsupported ↦ Stop seen (unsupported (bytes_concat b"-" name));
          Unknown ↦ Stop seen (Refusal (misuse (around b"invalid option -- '" name b"'")));
          TakesDirectory ↦
            match more {
              Nil ↦
                Wants seen (with_directory seen) (misuse b"option requires an argument -- 't'");
              Cons _ _ ↦ continued seen (with_directory seen (list_to_bytes more))
            }
        }
  }

fn continued (seen : Settings) (settings : Result Ending Settings) : Step =
  match settings {
    Err ending ↦ Stop seen ending;
    Ok changed ↦ Continue changed
  }

fn with_directory (seen : Settings) (directory : Bytes) : Result Ending Settings =
  match seen.directory {
    Some _ ↦ Err Ending Settings (Refusal b"multiple target directories specified");
    None ↦ Ok Ending Settings {seen | directory = Some Bytes directory}
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  {seen | operands = Cons Bytes operand seen.operands}

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn misuse (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'cp --help' for more information."

fn unsupported (name : Bytes) : Ending = Refusal (around b"unsupported option '" name b"'")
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
data LongKind =
  LongSwitch (Manner → Manner)
  | LongPreserve
  | LongNoPreserve
  | LongContext
  | LongDirectory
  | LongUnsupported
  | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--archive" (LongSwitch archiving))
    (Cons LongName (MkLongName b"--attributes-only" LongUnsupported)
    (Cons LongName (MkLongName b"--backup" LongUnsupported)
    (Cons LongName (MkLongName b"--copy-contents" LongUnsupported)
    (Cons LongName (MkLongName b"--debug" LongUnsupported)
    (Cons LongName (MkLongName b"--dereference" (LongSwitch (following AllLinks)))
    (Cons LongName (MkLongName b"--force" (LongSwitch forcing))
    (Cons LongName (MkLongName b"--interactive" LongUnsupported)
    (Cons LongName (MkLongName b"--keep-directory-symlink" LongUnsupported)
    (Cons LongName (MkLongName b"--link" (LongSwitch with_hard_links))
    (Cons LongName (MkLongName b"--no-clobber" (LongSwitch keeping))
    (Cons LongName (MkLongName b"--no-dereference" (LongSwitch (following NoLinks)))
    (Cons LongName (MkLongName b"--no-preserve" LongNoPreserve)
    (Cons LongName (MkLongName b"--no-target-directory" (LongSwitch exactly))
    (Cons LongName (MkLongName b"--one-file-system" LongUnsupported)
    (Cons LongName (MkLongName b"--parents" LongUnsupported)
    (Cons LongName (MkLongName b"--preserve" LongPreserve)
    (Cons LongName (MkLongName b"--recursive" (LongSwitch recursively))
    (Cons LongName (MkLongName b"--remove-destination" LongUnsupported)
    (Cons LongName (MkLongName b"--reflink" LongUnsupported)
    (Cons LongName (MkLongName b"--sparse" LongUnsupported)
    (Cons LongName (MkLongName b"--strip-trailing-slashes" LongUnsupported)
    (Cons LongName (MkLongName b"--suffix" LongUnsupported)
    (Cons LongName (MkLongName b"--symbolic-link" (LongSwitch with_symbolic_links))
    (Cons LongName (MkLongName b"--target-directory" LongDirectory)
    (Cons LongName (MkLongName b"--update" LongUnsupported)
    (Cons LongName (MkLongName b"--verbose" (LongSwitch verbosely))
    (Cons LongName (MkLongName b"--context" LongContext)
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
        LongUnsupported ↦ Stop seen (unsupported name);
        LongText text ↦ without_value seen name value (Stop seen (OwnText text));
        LongSwitch change ↦
          without_value seen name value (Continue {seen | manner = change seen.manner});
        LongDirectory ↦ with_value seen name value (with_directory seen);
        LongNoPreserve ↦ with_value seen name value (with_attributes False name seen);
        LongPreserve ↦
          match value {
            None ↦ Continue {seen | manner = preserving seen.manner};
            Some names ↦ continued seen (with_attributes True name seen names)
          };
        LongContext ↦
          match value {
            None ↦ Continue seen;
            Some _ ↦ Continue (with_warning seen)
          }
      }
  }

fn with_warning (seen : Settings) : Settings =
  let warning : Bytes =
    b"warning: ignoring --context; it requires an SELinux-enabled kernel"
  in
    {seen | warnings = Cons Bytes warning seen.warnings}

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
    (Cons Bytes b"  -n, --no-clobber            leave an existing file alone\n"
    (Cons Bytes b"  -v, --verbose               print each copy\n"
    (Cons Bytes b"  -T, --no-target-directory   take DEST as a name, never as a directory\n"
    (Cons Bytes b"  -t, --target-directory=DIR  copy every SOURCE into DIR\n"
    (Cons Bytes b"  -Z, --context[=CTX]         accepted, and does nothing\n"
    (Cons Bytes b"      --help                  print this text\n"
    (Cons Bytes b"      --version               print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"LIST has names from mode, timestamps, ownership, links, context, xattr\n"
    (Cons Bytes b"and all, with commas between them.\n"
    (Nil Bytes))))))))))))))))))))))))))))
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

data Attribute = MkAttribute Bytes (Bool → Manner → Manner)

const attributes : List Attribute =
  Cons Attribute (MkAttribute b"mode" keep_mode)
  (Cons Attribute (MkAttribute b"timestamps" keep_times)
  (Cons Attribute (MkAttribute b"ownership" keep_owner)
  (Cons Attribute (MkAttribute b"links" keep_links)
  (Cons Attribute (MkAttribute b"context" keep_context)
  (Cons Attribute (MkAttribute b"xattr" (λ_. λmanner. manner))
  (Cons Attribute (MkAttribute b"all" keep_all)
  (Nil Attribute)))))))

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
      match filter Attribute (attribute_starts_with first) attributes {
        Nil ↦ Err Ending Manner (no_attribute b"invalid" first option);
        Cons only more ↦
          match more {
            Cons _ _ ↦ Err Ending Manner (no_attribute b"ambiguous" first option);
            Nil ↦
              match only {
                MkAttribute _ keep ↦ keep_named kept option rest (keep kept manner)
              }
          }
      }
  }

fn attribute_starts_with (start : Bytes) (attribute : Attribute) : Bool =
  match attribute {
    MkAttribute name _ ↦ starts_with start name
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

fn no_attribute (fault : Bytes) (name : Bytes) (option : Bytes) : Ending =
  Refusal
    (bytes_join
      (Cons Bytes fault
      (Cons Bytes b" argument "
      (Cons Bytes (quote_operand_bytes name)
      (Cons Bytes (around b" for '" option b"'\nValid arguments are:\n")
      (Cons Bytes (attribute_lines attributes)
      (Cons Bytes b"Try 'cp --help' for more information."
      (Nil Bytes))))))))

fn attribute_lines (shown : List Attribute) : Bytes =
  match shown {
    Nil ↦ b"";
    Cons first rest ↦
      match first {
        MkAttribute name _ ↦ bytes_concat (around b"  - '" name b"'\n") (attribute_lines rest)
      }
  }
```

## Where the sources go

With `-T` the second operand is a name. With `-t`, or with more than two
operands, there must be a directory. With two operands the second one decides: a
directory, or a link to one, takes the source in, and anything else is the name
of the copy.

The host takes an empty path as the working directory. GNU says of an empty DEST
that no such file exists. But under `-T` it finds a directory in the way, and
`-r` fills that directory.

```ken
data Target = IntoDirectory Bytes | OntoName Bytes

proc cp_settled
      (cap : Cap AFull) (working : Bytes) (settings : Settings)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  let go : Target → List Bytes → HostIO AFull ExitCode =
    cp_buffered cap working settings.manner
  in
    match settings.operands {
      Nil ↦ complain (misuse b"missing file operand");
      Cons last earlier ↦
        match settings.directory {
          Some into ↦
            match settings.manner.existing.exact {
              True ↦
                complain
                  b"cannot combine --target-directory (-t) and --no-target-directory (-T)";
              False ↦ cp_into cap go b"target directory " into (reverse Bytes settings.operands)
            };
          None ↦ cp_onto_last cap go settings.manner.existing.exact last (reverse Bytes earlier)
        }
    }

proc cp_onto_last
      (cap : Cap AFull)
      (go : Target → List Bytes → HostIO AFull ExitCode)
      (exact : Bool)
      (last : Bytes)
      (sources : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  match sources {
    Nil ↦
      complain
        (misuse
          (bytes_concat
            b"missing destination file operand after "
            (shell_escape_always_bytes last)));
    Cons _ more ↦
      match exact {
        True ↦
          match more {
            Nil ↦ go (OntoName last) sources;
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
                AFull
                (Result IOError Entry)
                ExitCode
                (follow_named cap last)
                (λfound.
                  go
                    (match is_found_directory found {
                      True ↦ IntoDirectory last;
                      False ↦ OntoName last
                    })
                    sources)
          }
      }
  }

proc cp_into
      (cap : Cap AFull)
      (go : Target → List Bytes → HostIO AFull ExitCode)
      (role : Bytes)
      (directory : Bytes)
      (sources : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  host_bind
    AFull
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

One buffer serves every copy, and one [spare name](#links): a run makes one link at a
time. The name is random, so that two runs in one directory do not take each other's.
The limit on the depth of a tree is built once here, because the interpreter builds a
constant again at each use.

```ken
fn tools_for
      (cap : Cap AFull) (site : Site) (manner : Manner) (target : Target) (chunk : BufferHandle)
    : Tools =
  let into : Bool =
    match target {
      IntoDirectory _ ↦ True;
      OntoName _ ↦ False
    }
  in
    {cap = cap, site = site, manner = manner, into = into, chunk = chunk, limit = deepest}

proc cp_buffered
      (cap : Cap AFull)
      (working : Bytes)
      (manner : Manner)
      (target : Target)
      (sources : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  host_bind
    AFull
    (Result IOError Bytes)
    ExitCode
    (spare_name manner)
    (λnamed.
      match named {
        Err cause ↦ complain (bytes_concat b"cannot get a random name: " (io_error_text cause));
        Ok spare ↦ cp_at cap {working = working, spare = spare} manner target sources
      })

proc cp_at
      (cap : Cap AFull) (site : Site) (manner : Manner) (target : Target) (sources : List Bytes)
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
      (λbuffer.
        let tools : Tools =
          tools_for cap site manner target buffer
        in
          host_bind
            AFull
            ExitCode
            (ResourceBodyResult ExitCode ExitCode)
            (cp_sources tools target sources nothing_done)
            (λcode.
              host_pure
                AFull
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
                    AFull
                    ExitCode
                    (match code {
                      None ↦ ExitCode.Failure 1;
                      Some given ↦ given
                    })
              }
          }
      })

-- Only `-f` with `-l` or `-s` needs the name.
proc spare_name (manner : Manner) : HostIO AFull (Result IOError Bytes) visits [Entropy] =
  match bool_and manner.existing.forced (bool_or manner.what.hard manner.what.symbolic) {
    False ↦ host_pure AFull (Result IOError Bytes) (Ok IOError Bytes b"");
    True ↦
      host_bind
        AFull
        (Result IOError Bytes)
        (Result IOError Bytes)
        (host_entropy AFull (Result IOError Bytes) (random_bytes 16))
        (λgiven.
          host_pure
            AFull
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
  }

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
replace what this run has just put there.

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
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match sources {
    Nil ↦ finish progress;
    Cons source rest ↦
      host_bind
        AFull
        Progress
        ExitCode
        (cp_source tools target source progress)
        (λnext. cp_sources tools target rest next)
  }

proc cp_source
      (tools : Tools) (target : Target) (source : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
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
              match target {
                OntoName name ↦ cp_operand tools source entry name progress;
                IntoDirectory directory ↦
                  let name : Bytes =
                    inside directory (base_name source)
                  in
                    host_bind
                      AFull
                      Repeat
                      Progress
                      (repeat_among tools.cap source entry.identity name progress.taken)
                      (λrepeat.
                        match repeat {
                          Fresh ↦ cp_operand tools source entry name progress;
                          Again ↦ warn (named_again source entry.kind) progress;
                          Itself ↦ fail (into_itself source name) progress
                        })
              }
          }
      })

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
data Repeat = Fresh | Again | Itself

proc repeat_among
      (cap : Cap AFull)
      (source : Bytes)
      (identity : Identity)
      (name : Bytes)
      (taken : List Taken)
    : HostIO AFull Repeat
    visits [FS] =
  match taken {
    Nil ↦ host_pure AFull Repeat Fresh;
    Cons first rest ↦
      match first {
        MkTaken to from earlier directory ↦
          match bool_and (same_file from identity) (bytes_deceq_eq to name) {
            False ↦ repeat_among cap source identity name rest;
            True ↦
              match directory {
                True ↦
                  host_bind
                    AFull
                    Bool
                    Repeat
                    (share_directory cap source (follow cap (directory_of name)))
                    (λitself.
                      host_pure
                        AFull
                        Repeat
                        (match itself {
                          True ↦ Itself;
                          False ↦ Again
                        }));
                False ↦
                  host_bind
                    AFull
                    Bool
                    Repeat
                    (share_directory cap source (holder cap earlier))
                    (λshared.
                      match shared {
                        True ↦ host_pure AFull Repeat Again;
                        False ↦ repeat_among cap source identity name rest
                      })
              }
          }
      }
  }

-- Whether the last component of a path is in that other directory.
proc share_directory
      (cap : Cap AFull) (path : Bytes) (look_at_other : HostIO AFull (Result IOError Entry))
    : HostIO AFull Bool
    visits [FS] =
  host_bind
    AFull
    (Result IOError Entry)
    Bool
    (holder cap path)
    (λfound.
      match found {
        Err _ ↦ host_pure AFull Bool False;
        Ok entry ↦
          host_bind
            AFull
            (Result IOError Entry)
            Bool
            look_at_other
            (λother. host_pure AFull Bool (is_still entry.identity other))
      })

-- The directory of the last component, or the link that stands for it. `lx/.` is
-- where the link `lx` leads to.
proc holder (cap : Cap AFull) (path : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
  let directory : Bytes =
    directory_of path
  in
    match base_name directory {
      b"." ↦ follow cap directory;
      _ ↦ look cap directory
    }

fn directory_of (path : Bytes) : Bytes = without_final_slashes (parent_of path)

proc cp_operand
      (tools : Tools) (source : Bytes) (entry : Entry) (name : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  let task : Task =
    {tree = AsOperand, source = source, entry = entry, name = name}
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
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    Place
    Progress
    (examine tools.cap task.name)
    (λplace.
      match task.entry.kind {
        Directory ↦ cp_directory tools rounds levels task place progress;
        Regular ↦ cp_file tools task place progress;
        Link ↦ cp_file tools task place progress;
        Special ↦
          match making tools.manner {
            Copies ↦ not_made tools.manner task place progress;
            HardLinks ↦ cp_file tools task place progress;
            SymbolicLinks ↦ cp_file tools task place progress
          }
      })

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

-- Ken cannot make a special file. With -n nothing is left uncopied where the name
-- of the copy is taken.
proc not_made
      (manner : Manner) (task : Task) (place : Place) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match bool_and manner.existing.keeps (is_taken place) {
    True ↦ host_pure AFull Progress progress;
    False ↦
      fail
        (bytes_concat b"not copying special file " (shell_escape_always_bytes task.source))
        progress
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

proc look (cap : Cap AFull) (path : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
  host_bind
    AFull
    (Result FileError FileMetadata)
    (Result IOError Entry)
    (host_fs AFull (Result FileError FileMetadata) (file_metadata AFull cap path))
    (λobserved.
      host_pure
        AFull
        (Result IOError Entry)
        (match observed {
          Ok metadata ↦ Ok IOError Entry (entry_of metadata);
          Err failure ↦ Err IOError Entry (cause_of failure)
        }))

proc look_named
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  match path {
    b"" ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    _ ↦ look cap path
  }

proc follow_named
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  match path {
    b"" ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    _ ↦ follow cap path
  }

proc follow (cap : Cap AFull) (path : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
  host_bind
    AFull
    (Result IOError Entry)
    (Result IOError Entry)
    (look cap path)
    (λfound.
      match found {
        Err cause ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry cause);
        Ok entry ↦
          match is_link entry.kind {
            True ↦ follow_link cap path;
            False ↦ host_pure AFull (Result IOError Entry) found
          }
      })

-- Opening for metadata needs no permission on the file and does not wait for a
-- pipe.
proc follow_link
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult (Result Bytes Entry) (Result Bytes Entry)))
    (Result IOError Entry)
    (withResource
      AFull
      (Result Bytes Entry)
      (Result Bytes Entry)
      cap
      path
      ResourceOpenMode.ResourceMetadata
      (λfile. as_error (Result Bytes Entry) (describe file)))
    (λdone.
      host_pure
        AFull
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
    : HostIO AFull (Result Bytes Entry)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError FileMetadata)
    (Result Bytes Entry)
    (resourceMetadata AFull file)
    (λobserved.
      host_pure
        AFull
        (Result Bytes Entry)
        (match observed {
          Ok metadata ↦ Ok Bytes Entry (entry_of metadata);
          Err failure ↦ Err Bytes Entry (resource_reason failure)
        }))

-- What stands where the copy should go. A link has what it leads to, or why that
-- is not known.
data Place = Free | Unseen IOError | Occupied Entry | Linked Entry (Result IOError Entry)

proc examine (cap : Cap AFull) (name : Bytes) : HostIO AFull Place visits [FS] =
  host_bind
    AFull
    (Result IOError Entry)
    Place
    (look cap name)
    (λfound.
      match found {
        Err cause ↦
          host_pure
            AFull
            Place
            (match is_errno 2 cause {
              True ↦ Free;
              False ↦ Unseen cause
            });
        Ok entry ↦
          match is_link entry.kind {
            False ↦ host_pure AFull Place (Occupied entry);
            True ↦
              host_bind
                AFull
                (Result IOError Entry)
                Place
                (follow_link cap name)
                (λled. host_pure AFull Place (Linked entry led))
          }
      })

fn is_taken (place : Place) : Bool =
  match place {
    Free ↦ False;
    Unseen _ ↦ False;
    Occupied _ ↦ True;
    Linked _ _ ↦ True
  }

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

1. With `-n` a file that exists stays, and that is all.
2. Source and copy are the same file.
3. A link that this run has just made leads elsewhere, and the copy would go there.
4. The copy would replace a directory.
5. This run has just put a file there.
6. With `--preserve=links`, a file with other names is not written into, since they
   would all change. It is removed, and a new one takes its place.

A link that leads nowhere is refused: the copy would appear wherever the link
points. An empty name is refused too. GNU finds both out only when it opens the
copy, after the source, so here the refusal waits until then as well. Under `-f` a
link that leads back to itself is replaced, as GNU does.

A link is never written through when a link takes its place: neither when a link
is copied as a link, nor with `-l` and `-s`. There the entry itself counts, and not
what it leads to. A copied link removes a file that is in its way. `-l` and `-s`
leave it and say `File exists`, unless `-f` is given or point 6 holds for it.

```ken
-- What to do: refuse at once or when the source is open, do nothing, make
-- something new, write into the file that is there, replace that when the source is
-- open, or remove it at once. `Share` gives an earlier copy a second name, and says
-- whether something has the name already. `Supplant` puts a link in the place of
-- what is there in one step.
data Plan =
  Refuse Bytes
  | RefuseOpened Bytes
  | Skip
  | Create
  | Overwrite Identity
  | Replace
  | Renew
  | Share Bool Bytes
  | Supplant

proc cp_file
      (tools : Tools) (task : Task) (place : Place) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  let go : Plan → HostIO AFull Progress =
    λplan. carry_out tools task plan progress
  in
    match place {
      Unseen cause ↦ go (Refuse (cannot_stat task.name cause));
      Free ↦
        go
          (match earlier_copy tools.manner task progress {
            Some earlier ↦ Share False earlier;
            None ↦ Create
          });
      Occupied there ↦
        match is_copied_file tools.manner task {
          True ↦ go (copy_plan tools.manner task there False progress);
          False ↦ meet_entry tools task there progress go
        };
      Linked link led ↦
        match is_copied_file tools.manner task {
          True ↦ go (linked_plan tools.manner task led progress);
          False ↦ meet_entry tools task link progress go
        }
    }

-- Whether the octets are copied. Else a link is made.
fn is_copied_file (manner : Manner) (task : Task) : Bool =
  match making manner {
    HardLinks ↦ False;
    SymbolicLinks ↦ False;
    Copies ↦ bool_not (is_link task.entry.kind)
  }

-- `linked` says that the way to `there` is a link.
fn copy_plan
      (manner : Manner) (task : Task) (there : Entry) (linked : Bool) (progress : Progress)
    : Plan =
  match bool_and (is_empty task.name) (bool_not manner.existing.exact) {
    True ↦ RefuseOpened (cannot_create task.name IOError.NotFound);
    False ↦
      match manner.existing.keeps {
        True ↦ Skip;
        False ↦
          match same_file task.entry.identity there.identity {
            True ↦ Refuse (are_same task.source task.name);
            False ↦
              match bool_and linked (just_linked task progress) {
                True ↦ Refuse (through_new_link task);
                False ↦
                  match in_the_way task there progress {
                    Some problem ↦ Refuse problem;
                    None ↦ over_file manner task there progress
                  }
              }
          }
      }
  }

fn over_file (manner : Manner) (task : Task) (there : Entry) (progress : Progress) : Plan =
  match earlier_copy manner task progress {
    Some earlier ↦ Share True earlier;
    None ↦
      match there.kind {
        Regular ↦
          match bool_and manner.kept.links (has_other_names there) {
            True ↦ Renew;
            False ↦ Overwrite there.identity
          };
        Special ↦
          Refuse
            (bytes_concat
              b"not writing to special file "
              (shell_escape_always_bytes task.name));
        Directory ↦ Refuse (cannot_stat task.name input_output);
        Link ↦ Refuse (cannot_stat task.name input_output)
      }
  }

fn linked_plan
      (manner : Manner) (task : Task) (led : Result IOError Entry) (progress : Progress)
    : Plan =
  match led {
    Ok there ↦ copy_plan manner task there True progress;
    Err cause ↦
      match is_errno 2 cause {
        True ↦
          match just_linked task progress {
            True ↦ Refuse (through_new_link task);
            False ↦
              match earlier_copy manner task progress {
                Some earlier ↦ Share True earlier;
                None ↦
                  RefuseOpened
                    (bytes_concat
                      b"not writing through dangling symlink "
                      (shell_escape_always_bytes task.name))
              }
          };
        False ↦
          match bool_and manner.existing.forced (is_errno 40 cause) {
            False ↦ Refuse (cannot_stat task.name cause);
            True ↦
              match earlier_copy manner task progress {
                Some earlier ↦ Share True earlier;
                None ↦ Replace
              }
          }
      }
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
        True ↦
          Some
            Bytes
            (bytes_concat
              b"will not overwrite just-created "
              (around
                (shell_escape_always_bytes task.name)
                b" with "
                (shell_escape_always_bytes task.source)))
      }
  }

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

Where a link is made, more than one kind of sameness counts. A copied link that has
its own name again is refused, and so is one that would replace the file it leads
to. But if the name is another hard link to the same link, nothing needs to be
done. `-l` has nothing to do in each of these cases.

```ken
data Meeting = Apart | OneFile | OtherName

-- How the source and the entry in its way belong together.
proc meet_entry
      (tools : Tools)
      (task : Task)
      (there : Entry)
      (progress : Progress)
      (go : Plan → HostIO AFull Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  let answer : Meeting → HostIO AFull Progress =
    λmeeting. go (link_plan tools.manner task there meeting progress)
  in
    match same_file task.entry.identity there.identity {
      True ↦
        match is_link task.entry.kind {
          False ↦ answer OneFile;
          True ↦
            host_bind
              AFull
              Bool
              Progress
              (is_same_entry tools task)
              (λsame.
                answer
                  (match same {
                    True ↦ OneFile;
                    False ↦ OtherName
                  }))
        };
      False ↦
        match bool_and (is_link task.entry.kind) (bool_not (is_link there.kind)) {
          False ↦ answer Apart;
          True ↦
            host_bind
              AFull
              (Result IOError Entry)
              Progress
              (follow_link tools.cap task.source)
              (λled.
                answer
                  (match is_still there.identity led {
                    True ↦ OneFile;
                    False ↦ Apart
                  }))
        }
    }

-- Whether the copy would have the name of the source in the same directory. GNU
-- looks through a link that was named as the directory of the copies, but not
-- through one that is a part of a name.
proc is_same_entry (tools : Tools) (task : Task) : HostIO AFull Bool visits [FS] =
  match bytes_deceq_eq (base_name task.source) (base_name task.name) {
    False ↦ host_pure AFull Bool False;
    True ↦
      share_directory
        tools.cap
        task.source
        (match bool_and tools.into (is_operand task.tree) {
          True ↦ follow tools.cap (directory_of task.name);
          False ↦ holder tools.cap task.name
        })
  }

fn is_operand (tree : Tree) : Bool =
  match tree {
    AsOperand ↦ True;
    Below _ _ _ _ ↦ False
  }

fn link_plan
      (manner : Manner) (task : Task) (there : Entry) (meeting : Meeting) (progress : Progress)
    : Plan =
  match manner.existing.keeps {
    True ↦ Skip;
    False ↦
      match meeting {
        OtherName ↦ Skip;
        OneFile ↦
          match manner.what.hard {
            True ↦ Skip;
            False ↦ Refuse (are_same task.source task.name)
          };
        Apart ↦
          match in_the_way task there progress {
            Some problem ↦ Refuse problem;
            None ↦
              match earlier_copy manner task progress {
                Some earlier ↦ Share True earlier;
                None ↦
                  match bool_or
                    (is_link task.entry.kind)
                    (bool_and manner.kept.links (has_other_names there)) {
                    True ↦ Renew;
                    False ↦
                      match manner.existing.forced {
                        True ↦ Supplant;
                        False ↦ Create
                      }
                  }
              }
          }
      }
  }

proc carry_out
      (tools : Tools) (task : Task) (plan : Plan) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match plan {
    Refuse problem ↦ fail problem progress;
    Skip ↦ host_pure AFull Progress progress;
    RefuseOpened _ ↦ transfer tools task plan progress;
    Overwrite _ ↦ transfer tools task plan progress;
    Replace ↦ transfer tools task plan progress;
    Create ↦ make_new tools task progress;
    Renew ↦ once_removed tools task progress (make_new tools task);
    Share taken earlier ↦
      match taken {
        False ↦ share_copy tools task earlier progress;
        True ↦ once_removed tools task progress (share_copy tools task earlier)
      };
    Supplant ↦ supplant tools task progress
  }

proc make_new
      (tools : Tools) (task : Task) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match is_copied_file tools.manner task {
    True ↦ transfer tools task Create progress;
    False ↦
      host_bind
        AFull
        Progress
        Progress
        (announce tools.manner (arrow task.source task.name) progress)
        (λannounced.
          host_bind
            AFull
            (Option Bytes)
            Progress
            (match names_itself task.name {
              True ↦
                host_pure
                  AFull
                  (Option Bytes)
                  (Some Bytes (cannot_link tools.manner task IOError.NotFound));
              False ↦ make_link tools task task.name
            })
            (λproblem. after_link tools task problem announced))
  }

-- Removes what has the name, and goes on only if that worked.
proc once_removed
      (tools : Tools)
      (task : Task)
      (progress : Progress)
      (next : Progress → HostIO AFull Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    (Result FileError Unit)
    Progress
    (host_fs AFull (Result FileError Unit) (remove_file AFull tools.cap task.name))
    (λremoved.
      match removed {
        Err failure ↦
          fail (bytes_concat b"cannot remove " (because task.name (cause_of failure))) progress;
        Ok _ ↦
          host_bind
            AFull
            Progress
            Progress
            (announce tools.manner (removal task.name) progress)
            next
      })

fn removal (name : Bytes) : Bytes = around b"removed " (shell_escape_always_bytes name) b"\n"
```

## A file

The `-v` line comes before the files are opened, as with GNU, so it is there even
if the copy then fails. The checks above come before the line, and what they
refuse has none. The source is opened first. If that fails, the other file is not
touched, not even under `-f`.

What happens between opening and closing is told by an `Outcome`, and reported
when the files are closed.

```ken
-- Whether an existing file was removed, and the message for a failure.
data Outcome = MkOutcome Bool (Option Bytes)

const copied : Outcome = MkOutcome False (None Bytes)

fn trouble (problem : Bytes) : Outcome = MkOutcome False (Some Bytes problem)

proc transfer
      (tools : Tools) (task : Task) (plan : Plan) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    Progress
    Progress
    (announce tools.manner (arrow task.source task.name) progress)
    (λannounced.
      host_bind
        AFull
        Outcome
        Progress
        (from_source tools task plan)
        (λoutcome.
          match outcome {
            MkOutcome removed problem ↦
              host_bind
                AFull
                Progress
                Progress
                (match removed {
                  False ↦ host_pure AFull Progress announced;
                  True ↦ announce tools.manner (removal task.name) announced
                })
                (λafterwards.
                  match problem {
                    Some message ↦ fail message afterwards;
                    None ↦
                      host_pure
                        AFull
                        Progress
                        (with_copy tools.manner task (with_written task False afterwards))
                  })
          }))

proc from_source
      (tools : Tools) (task : Task) (plan : Plan)
    : HostIO AFull Outcome
    visits [FS] =
  let source : Bytes =
    task.source
  in
    with_file
      tools.cap
      source
      ResourceOpenMode.ResourceRead
      (λcause.
        host_pure
          AFull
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
              False ↦ host_pure AFull Outcome (trouble (was_replaced source));
              True ↦ to_name tools {task | entry = now} input plan
            }))

-- Goes on with what an open file is. `name` is for the message if that is not
-- known.
proc with_entry
      (file : Resource ResourceKind.FsHandle)
      (name : Bytes)
      (go_on : Entry → HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    (Result Bytes Entry)
    Outcome
    (describe file)
    (λdescribed.
      match described {
        Err why ↦ host_pure AFull Outcome (trouble (cannot_examine name why));
        Ok entry ↦ go_on entry
      })

proc to_name
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle) (plan : Plan)
    : HostIO AFull Outcome
    visits [FS] =
  match plan {
    Refuse problem ↦ host_pure AFull Outcome (trouble problem);
    RefuseOpened problem ↦ host_pure AFull Outcome (trouble problem);
    Skip ↦ host_pure AFull Outcome copied;
    Create ↦ to_new_file tools task input;
    Renew ↦ to_new_file tools task input;
    Share _ _ ↦ to_new_file tools task input;
    Supplant ↦ to_new_file tools task input;
    Overwrite identity ↦ to_existing_file tools task input identity;
    Replace ↦ after_removal tools task input
  }

-- Opens a file for `body` and closes it. `unopened` answers for a file that does
-- not open, and `unclosed` is the message for one that does not close.
proc with_file
      (cap : Cap AFull)
      (path : Bytes)
      (mode : ResourceOpenMode)
      (unopened : IOError → HostIO AFull Outcome)
      (unclosed : Bytes → Bytes)
      (body : Resource ResourceKind.FsHandle → HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult Outcome Outcome))
    Outcome
    (withResource AFull Outcome Outcome cap path mode (λfile. as_error Outcome (body file)))
    (λdone.
      match done {
        Err failure ↦ unopened (cause_of failure);
        Ok bracket ↦
          host_pure
            AFull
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
  match outcome {
    MkOutcome removed problem ↦
      match problem {
        Some _ ↦ outcome;
        None ↦ MkOutcome removed (Some Bytes message)
      }
  }

-- Goes on only if nothing has failed.
proc and_then
      (action : HostIO AFull Outcome) (next : HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    Outcome
    Outcome
    action
    (λoutcome.
      match outcome {
        MkOutcome _ problem ↦
          match problem {
            Some _ ↦ host_pure AFull Outcome outcome;
            None ↦ next
          }
      })
```

## Links

A copied link has the text of its source, and Ken does not look at where that
leads. With `-s` the text is SOURCE as it was typed, and GNU makes such a link only
in the working directory unless SOURCE is an absolute path, because the text would
lead elsewhere from another directory. Ken refuses an absolute SOURCE anyhow.

`-l` gives a file a second name. The host gives it to the entry that a path names.
So if SOURCE is a link and is to be followed, the tool looks for the path of the
file first.

With `-p` or `-a` a copied link gets the times of its source, and one that `-s`
makes gets those of the file. A hard link has them already.

```ken
-- Makes the link under that name, and says why if that fails.
proc make_link
      (tools : Tools) (task : Task) (name : Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match making tools.manner {
    HardLinks ↦
      host_bind
        AFull
        (Result Bytes Bytes)
        (Option Bytes)
        (file_to_link tools task)
        (λready.
          match ready {
            Err problem ↦ host_pure AFull (Option Bytes) (Some Bytes problem);
            Ok existing ↦
              told_failure
                (cannot_link tools.manner task)
                (create_hard_link AFull tools.cap existing name)
          });
    SymbolicLinks ↦
      host_bind
        AFull
        Bool
        (Option Bytes)
        (is_elsewhere tools.cap task.name)
        (λelsewhere.
          match elsewhere {
            False ↦
              told_failure
                (cannot_link tools.manner task)
                (create_symbolic_link AFull tools.cap task.source name);
            True ↦
              host_pure
                AFull
                (Option Bytes)
                (Some
                  Bytes
                  (bytes_concat
                    (shell_escape_bytes task.name)
                    b": can make relative symbolic links only in current directory"))
          });
    Copies ↦
      host_bind
        AFull
        (Result FileError Bytes)
        (Option Bytes)
        (host_fs AFull (Result FileError Bytes) (read_link AFull tools.cap task.source))
        (λtext.
          match text {
            Err failure ↦
              host_pure
                AFull
                (Option Bytes)
                (Some
                  Bytes
                  (bytes_concat
                    b"cannot read symbolic link "
                    (because task.source (cause_of failure))));
            Ok target ↦
              told_failure
                (cannot_link tools.manner task)
                (create_symbolic_link AFull tools.cap target name)
          })
  }

-- The message for an operation that failed.
proc told_failure
      (message : IOError → Bytes) (operation : FS AFull (Result FileError Unit))
    : HostIO AFull (Option Bytes)
    visits [FS] =
  host_bind
    AFull
    (Result FileError Unit)
    (Option Bytes)
    (host_fs AFull (Result FileError Unit) operation)
    (λdone.
      host_pure
        AFull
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
proc is_elsewhere (cap : Cap AFull) (name : Bytes) : HostIO AFull Bool visits [FS] =
  host_bind
    AFull
    (Result IOError Entry)
    Bool
    (follow cap (parent_of name))
    (λfound.
      match found {
        Err _ ↦ host_pure AFull Bool False;
        Ok directory ↦
          host_bind
            AFull
            (Result IOError Entry)
            Bool
            (look cap b".")
            (λhere. host_pure AFull Bool (bool_not (is_still directory.identity here)))
      })

-- The path of the entry that gets the second name. The error is a message.
proc file_to_link
      (tools : Tools) (task : Task)
    : HostIO AFull (Result Bytes Bytes)
    visits [FS] =
  match is_link task.entry.kind {
    True ↦ host_pure AFull (Result Bytes Bytes) (Ok Bytes Bytes task.source);
    False ↦
      host_bind
        AFull
        (Result IOError Entry)
        (Result Bytes Bytes)
        (look tools.cap task.source)
        (λfound.
          match found {
            Err cause ↦
              host_pure
                AFull
                (Result Bytes Bytes)
                (Err Bytes Bytes (cannot_stat task.source cause));
            Ok entry ↦
              match is_link entry.kind {
                False ↦ host_pure AFull (Result Bytes Bytes) (Ok Bytes Bytes task.source);
                True ↦ path_behind tools task.source
              }
          })
  }

proc path_behind
      (tools : Tools) (path : Bytes)
    : HostIO AFull (Result Bytes Bytes)
    visits [FS] =
  host_bind
    AFull
    Answer
    (Result Bytes Bytes)
    (resolve AFull (job_in AFull tools.cap LastMayMiss tools.site.working) Follow path)
    (λanswer.
      host_pure
        AFull
        (Result Bytes Bytes)
        (match answer {
          Fails cause ↦ Err Bytes Bytes (cannot_stat path cause);
          CannotTell ↦ Err Bytes Bytes (cannot_stat path IOError.CapabilityDenied);
          Resolved place _ ↦
            match path_between
              (reverse Name (travel (Nil Name) (steps_of tools.site.working)))
              (reverse Name place) {
              Some found ↦ Ok Bytes Bytes found;
              None ↦ Err Bytes Bytes (cannot_stat path IOError.CapabilityDenied)
            }
        }))

-- What the names of a place are after those of the working directory.
fn path_between (working : List Name) (place : List Name) : Option Bytes =
  match working {
    Nil ↦
      match place {
        Nil ↦ Some Bytes b".";
        Cons _ _ ↦ Some Bytes (path_render (MkPath False (segments_of place)))
      };
    Cons first rest ↦
      match place {
        Nil ↦ None Bytes;
        Cons name more ↦
          match same_name first name {
            True ↦ path_between rest more;
            False ↦ None Bytes
          }
      }
  }

proc after_link
      (tools : Tools) (task : Task) (problem : Option Bytes) (progress : Progress)
    : HostIO AFull Progress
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
        match bool_and tools.manner.kept.times (bool_not tools.manner.what.hard) {
          False ↦ host_pure AFull Progress done;
          True ↦
            host_bind
              AFull
              (Option Bytes)
              Progress
              (give_times tools.cap False task.name task.entry)
              (λfailure.
                match failure {
                  None ↦ host_pure AFull Progress done;
                  Some message ↦ fail message done
                })
        }
  }
```

With `-f` the link is made under a spare name in the same directory and then
renamed over the old entry. So at no moment is the name missing, and if the link
cannot be made, the old entry is still there. The spare name is `.cp-` and 16 random
letters. A run that is killed between the two steps can leave it behind.

A rename does nothing if both names are hard links to one file already. Another
process can have made them so meanwhile, and then the spare name is removed.

```ken
proc supplant
      (tools : Tools) (task : Task) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    Progress
    Progress
    (announce tools.manner (arrow task.source task.name) progress)
    (λannounced.
      host_bind
        AFull
        (Option Bytes)
        Progress
        (through_spare tools task (inside (parent_of task.name) tools.site.spare))
        (λproblem. after_link tools task problem announced))

proc through_spare
      (tools : Tools) (task : Task) (spare : Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  host_bind
    AFull
    (Option Bytes)
    (Option Bytes)
    (make_link tools task spare)
    (λproblem.
      match problem {
        Some _ ↦ host_pure AFull (Option Bytes) problem;
        None ↦
          host_bind
            AFull
            (Option Bytes)
            (Option Bytes)
            (told_failure
              (cannot_link tools.manner task)
              (rename_file AFull tools.cap spare task.name))
            (λfailure.
              host_bind
                AFull
                (Result FileError Unit)
                (Option Bytes)
                (host_fs AFull (Result FileError Unit) (remove_file AFull tools.cap spare))
                (λ_. host_pure AFull (Option Bytes) failure))
      })
```

## Two names of one file

With `--preserve=links` two names of one file in the source become two names of one
copy, also if they are in different directories or different operands. So the tool
remembers each copy under the identity of its source, and gives it a second name
when it meets that file again. It remembers only files that can turn up again:
those with more than one name, and those to which links are followed.

A tree can have many such files. They are kept in a tree of their own that is
searched by the digits of the inode number, the last one first. Inode numbers often
follow one another. Their last digits still differ, so that this tree does not
become a list.

```ken
fn earlier_copy (manner : Manner) (task : Task) (progress : Progress) : Option Bytes =
  match may_return manner task {
    False ↦ None Bytes;
    True ↦ find_copy task.entry.identity (digits_of task.entry.identity) progress.copies
  }

fn with_copy (manner : Manner) (task : Task) (progress : Progress) : Progress =
  match may_return manner task {
    False ↦ progress;
    True ↦
      ({progress | copies = shelve task.entry.identity task.name (digits_of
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

fn find_copy (identity : Identity) (digits : Int) (shelf : Shelf) : Option Bytes =
  match shelf {
    NoCopies ↦ None Bytes;
    Shelved known name even odd ↦
      match same_file known identity {
        True ↦ Some Bytes name;
        False ↦
          match eq_int (mod_int digits 2) 0 {
            True ↦ find_copy identity (div_int digits 2) even;
            False ↦ find_copy identity (div_int digits 2) odd
          }
      }
  }

fn shelve (identity : Identity) (name : Bytes) (digits : Int) (shelf : Shelf) : Shelf =
  match shelf {
    NoCopies ↦ Shelved identity name NoCopies NoCopies;
    Shelved known earlier even odd ↦
      match same_file known identity {
        True ↦ shelf;
        False ↦
          match eq_int (mod_int digits 2) 0 {
            True ↦ Shelved known earlier (shelve identity name (div_int digits 2) even) odd;
            False ↦ Shelved known earlier even (shelve identity name (div_int digits 2) odd)
          }
      }
  }

proc share_copy
      (tools : Tools) (task : Task) (earlier : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    Progress
    Progress
    (announce tools.manner (arrow task.source task.name) progress)
    (λannounced.
      host_bind
        AFull
        (Result Bytes Bytes)
        Progress
        (copy_to_share tools task earlier)
        (λready.
          match ready {
            Err problem ↦ fail problem announced;
            Ok existing ↦
              host_bind
                AFull
                (Option Bytes)
                Progress
                (told_failure
                  (cannot_share earlier task.name)
                  (create_hard_link AFull tools.cap existing task.name))
                (λproblem.
                  match problem {
                    Some message ↦ fail message announced;
                    None ↦
                      host_pure
                        AFull
                        Progress
                        (with_written task (is_link task.entry.kind) announced)
                  })
          }))
```

With `-s` the earlier copy is a link. If links are followed, GNU gives the second
name not to that link but to what it leads to, and that is the source.

```ken
proc copy_to_share
      (tools : Tools) (task : Task) (earlier : Bytes)
    : HostIO AFull (Result Bytes Bytes)
    visits [FS] =
  match bool_and tools.manner.what.symbolic (follows tools.manner task.tree) {
    True ↦ file_to_link tools task;
    False ↦ host_pure AFull (Result Bytes Bytes) (Ok Bytes Bytes earlier)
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
proc to_new_file
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle)
    : HostIO AFull Outcome
    visits [FS] =
  let name : Bytes =
    task.name
  in
    with_file
      tools.cap
      name
      (ResourceOpenMode.ResourceWriteCreate
        (match starts_private tools.manner task.entry {
          True ↦ CreatePolicy.CreateNewPrivate;
          False ↦ CreatePolicy.CreateNew
        }))
      (λcause. not_created tools.cap name cause)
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
                AFull
                (Option Bytes)
                Outcome
                (give_mode tools False name (entry_mode empty) mode)
                (λproblem.
                  match problem {
                    Some message ↦
                      match tools.manner.kept.mode {
                        MaskedMode ↦ host_pure AFull Outcome (trouble message);
                        FreshMode ↦ host_pure AFull Outcome (trouble message);
                        SameMode ↦ write_without_mode tools task input output False message
                      };
                    None ↦
                      when_ready
                        tools.cap
                        False
                        name
                        output
                        empty.identity
                        mode
                        (and_then
                          (copy_octets tools task.source input name output False)
                          (last_touches tools task False output empty))
                  })))

-- Gives the mode to whatever has the name, and says why if that fails. `through`
-- says that the name may be a link to the file.
proc give_mode
      (tools : Tools) (through : Bool) (name : Bytes) (now : Int) (wanted : Int)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match eq_int now wanted {
    True ↦ host_pure AFull (Option Bytes) (None Bytes);
    False ↦
      told_failure
        (cannot_set_mode tools.manner name)
        (match through {
          True ↦ change_mode AFull tools.cap name wanted;
          False ↦ change_entry_mode AFull tools.cap name wanted
        })
  }

-- Goes on only if the open file has the mode and the name leads to it.
proc when_ready
      (cap : Cap AFull)
      (through : Bool)
      (name : Bytes)
      (output : Resource ResourceKind.FsHandle)
      (identity : Identity)
      (mode : Int)
      (next : HostIO AFull Outcome)
    : HostIO AFull Outcome
    visits [FS] =
  with_entry
    output
    name
    (λnow.
      match eq_int (entry_mode now) mode {
        False ↦ host_pure AFull Outcome (trouble (was_replaced name));
        True ↦
          host_bind
            AFull
            (Result IOError Entry)
            Outcome
            (match through {
              True ↦ follow cap name;
              False ↦ look cap name
            })
            (λfound.
              match is_still identity found {
                False ↦ host_pure AFull Outcome (trouble (was_replaced name));
                True ↦ next
              })
      })

-- The host's reason, but for two spellings of a name that is free. `n/` asks for
-- a directory, and `n/.` for one that is there.
proc not_created
      (cap : Cap AFull) (name : Bytes) (cause : IOError)
    : HostIO AFull Outcome
    visits [FS] =
  match names_itself name {
    True ↦ host_pure AFull Outcome (trouble (cannot_create name IOError.NotFound));
    False ↦
      match bool_and (ends_in_slash name) (is_errno 2 cause) {
        False ↦ host_pure AFull Outcome (trouble (cannot_create name cause));
        True ↦
          host_bind
            AFull
            (Result IOError Entry)
            Outcome
            (follow cap (parent_of name))
            (λfound.
              host_pure
                AFull
                Outcome
                (trouble
                  (cannot_create
                    name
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

The set-user-ID bit lets everyone act as the owner of the file, and the
set-group-ID bit as its group. Ken cannot change the owner or the group of a file.
So if they are to be kept and the copy has others, it does not get these two bits.
GNU does the same when it may not change the owner. `another_owner_gets_no_right`
states it for every mode, and `another_group_counts` that the group alone decides
too.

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

-- What a new file has before its first octet.
fn first_mode (manner : Manner) (source : Entry) (empty : Entry) : Int =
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

-- What is left to do when the octets are there: the times, and then the special
-- bits. The name must lead to the file still, and the file must have got them.
proc last_touches
      (tools : Tools)
      (task : Task)
      (through : Bool)
      (output : Resource ResourceKind.FsHandle)
      (copy : Entry)
    : HostIO AFull Outcome
    visits [FS] =
  let
    first : Int = first_mode tools.manner task.entry copy;
    wanted : Int = last_mode tools.manner task.entry copy first
  in
    and_then
      (match tools.manner.kept.times {
        False ↦ host_pure AFull Outcome copied;
        True ↦ as_outcome (give_times tools.cap through task.name task.entry)
      })
      (match eq_int first wanted {
        True ↦ host_pure AFull Outcome copied;
        False ↦
          when_ready
            tools.cap
            through
            task.name
            output
            copy.identity
            first
            (and_then
              (as_outcome (give_mode tools through task.name first wanted))
              (when_ready
                tools.cap
                through
                task.name
                output
                copy.identity
                wanted
                (host_pure AFull Outcome copied)))
      })

proc as_outcome (action : HostIO AFull (Option Bytes)) : HostIO AFull Outcome visits [FS] =
  host_bind
    AFull
    (Option Bytes)
    Outcome
    action
    (λproblem. host_pure AFull Outcome (MkOutcome False problem))
```

## Times

A copy gets the times that its source had when it was opened, to the nanosecond.
That is before the reading, which can change the time of the last access. A file
system with coarser steps cuts them.

The host sets times by name, and Ken has no way to ask an open file for it. A
directory gets its times after its entries, since each new entry changes them.

```ken
proc give_times
      (cap : Cap AFull) (through : Bool) (name : Bytes) (source : Entry)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  let
    accessed : FileTime = file_time (metadata_accessed source.metadata);
    modified : FileTime = file_time (metadata_modified source.metadata)
  in
    told_failure
      (λcause. bytes_concat b"preserving times for " (because name cause))
      (match through {
        True ↦ set_times AFull cap name accessed modified;
        False ↦ set_entry_times AFull cap name accessed modified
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
meaning at any time, so the tool does not rely on them alone. **It never empties a
file.** It writes over the old contents from the start, each part at the offset it
was read from, and cuts off what is left at the end. If both names lead to one
file after all, every octet is replaced by itself, and the length stays.

After opening, the tool asks the open file which one it is. If it is not the file
that was looked at before, nothing is written.

With `--preserve=mode` the file gets the mode of its source before the first octet,
so that a private text is not open to others for a while. GNU does this at the end.
If the mode cannot be changed, because the file is another user's, the contents are
copied all the same, and the failure is reported.

It is opened with `ResourceWriteExisting`, which never creates a file. In a folder
like `/tmp`, Linux can refuse an open that may create when the file is another
user's, although the file itself may be written.

If the file does not open for writing, `-f` removes it and makes a new one. There
are two exceptions:

- **The file has gone.** Then there is nothing to remove, and the tool makes a new
  one, with `-f` and without.
- **The file is only in use**: another process holds a lease on it, or a pipe
  without a reader has taken its place. That is an error, and nothing is removed.

```ken
proc to_existing_file
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (expected : Identity)
    : HostIO AFull Outcome
    visits [FS] =
  let name : Bytes =
    task.name
  in
    with_file
      tools.cap
      name
      ResourceOpenMode.ResourceWriteExisting
      (λcause.
        match unopened_step tools.manner.existing.forced cause {
          MakeNew ↦ to_new_file tools task input;
          RemoveFirst ↦ after_removal tools task input;
          GiveUp ↦ host_pure AFull Outcome (trouble (cannot_create name cause))
        })
      (error_writing name)
      (λoutput.
        with_entry
          output
          name
          (λnow.
            match same_file expected now.identity {
              False ↦ host_pure AFull Outcome (trouble (was_replaced name));
              True ↦
                match tools.manner.kept.mode {
                  MaskedMode ↦ write_all tools task input output True;
                  FreshMode ↦ write_all tools task input output True;
                  SameMode ↦ write_with_mode tools task input output now
                }
            }))

-- The octets and the times.
proc write_all
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (existed : Bool)
    : HostIO AFull Outcome
    visits [FS] =
  and_then
    (copy_octets tools task.source input task.name output existed)
    (match tools.manner.kept.times {
      False ↦ host_pure AFull Outcome copied;
      True ↦ as_outcome (give_times tools.cap existed task.name task.entry)
    })

-- The same, and then the message that the mode could not be given.
proc write_without_mode
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (existed : Bool)
      (message : Bytes)
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    Outcome
    Outcome
    (write_all tools task input output existed)
    (λoutcome. host_pure AFull Outcome (or_else outcome message))

proc write_with_mode
      (tools : Tools)
      (task : Task)
      (input : Resource ResourceKind.FsHandle)
      (output : Resource ResourceKind.FsHandle)
      (now : Entry)
    : HostIO AFull Outcome
    visits [FS] =
  let mode : Int =
    first_mode tools.manner task.entry now
  in
    host_bind
      AFull
      (Option Bytes)
      Outcome
      (give_mode tools True task.name (entry_mode now) mode)
      (λproblem.
        match problem {
          Some message ↦ write_without_mode tools task input output True message;
          None ↦
            when_ready
              tools.cap
              True
              task.name
              output
              now.identity
              mode
              (and_then
                (copy_octets tools task.source input task.name output True)
                (last_touches tools task True output now))
        })

-- What to do about an existing file that does not open for writing.
data UnopenedStep = MakeNew | RemoveFirst | GiveUp

fn unopened_step (forced : Bool) (cause : IOError) : UnopenedStep =
  match is_errno 2 cause {
    True ↦ MakeNew;
    False ↦
      match bool_and forced (bool_not (is_in_use cause)) {
        True ↦ RemoveFirst;
        False ↦ GiveUp
      }
  }

-- ENXIO for a pipe that nobody reads, and EAGAIN for a file under a lease.
fn is_in_use (cause : IOError) : Bool = bool_or (is_errno 6 cause) (is_errno 11 cause)

proc after_removal
      (tools : Tools) (task : Task) (input : Resource ResourceKind.FsHandle)
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    (Result FileError Unit)
    Outcome
    (host_fs AFull (Result FileError Unit) (remove_file AFull tools.cap task.name))
    (λremoved.
      match removed {
        Err failure ↦
          host_pure
            AFull
            Outcome
            (trouble (bytes_concat b"cannot remove " (because task.name (cause_of failure))));
        Ok _ ↦
          host_bind
            AFull
            Outcome
            Outcome
            (to_new_file tools task input)
            (λoutcome.
              host_pure
                AFull
                Outcome
                (match outcome {
                  MkOutcome _ problem ↦ MkOutcome True problem
                }))
      })
```

## The octets

A file is copied with `readRange`, one buffer at a time. Each part is written from
the buffer it was read into. When the reading ends, a file that existed before is
cut to the length that was copied, also if something failed.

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
      (source : Bytes)
      (input : Resource ResourceKind.FsHandle)
      (name : Bytes)
      (output : Resource ResourceKind.FsHandle)
      (existed : Bool)
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    (Result (ReadRangeError Unit Unwritten) (ReadRangeEnd Unit))
    Outcome
    (readRange
      AFull
      Unwritten
      Unit
      input
      tools.chunk
      0
      range_length
      MkUnit
      (λoffset _ span. write_part output tools.chunk offset span))
    (λended.
      match end_of source name ended {
        MkEnded length problem ↦
          match existed {
            False ↦ host_pure AFull Outcome (MkOutcome False problem);
            True ↦ cut_off name output length problem
          }
      })

proc write_part
      (output : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
      (offset : Int)
      (span : BufferSpan)
    : HostIO AFull (Result Unwritten Unit)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    (Result Unwritten Unit)
    (writeAll AFull output offset buffer span)
    (λdone.
      host_pure
        AFull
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
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError Unit)
    Outcome
    (setLength AFull output length)
    (λdone.
      host_pure
        AFull
        Outcome
        (match done {
          Ok _ ↦ MkOutcome False problem;
          Err e ↦ or_else (MkOutcome False problem) (error_writing name (resource_reason e))
        }))
```

## A directory

A directory is made first and filled then. It gets the mode that the tool needs to
fill it before anything goes in, and its own at the end. That also happens if the
source cannot be read. If the mode of the source is to be kept, only the owner can
go into the new directory until then. A directory that exists is filled as it is.
With `-p` or `-a` it gets the mode and the times of the source too, at the end.

With `-n` a directory can be its own copy. Then everything in it is its own copy
too, so nothing is written. The tool still goes through it, as GNU does, because
a directory in it may have been copied under another name before, or may not be
readable. With `-l` there is nothing to do for a directory that is its own copy.

An entry that cannot be copied is reported, and the others still are.

```ken
proc cp_directory
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (task : Task)
      (place : Place)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match directory_plan tools.manner task place progress {
    RefuseDirectory problem ↦ fail problem progress;
    WarnOnly problem ↦ warn problem progress;
    LeaveDirectory ↦ host_pure AFull Progress progress;
    VisitDirectory ↦
      fill
        tools
        rounds
        levels
        (below task task.entry.identity)
        task.source
        task.name
        (with_taken task progress);
    MakeDirectory ↦
      unless_inside tools task (make_directory tools rounds levels task progress) progress;
    FillDirectory there ↦
      unless_inside
        tools
        task
        (host_bind
          AFull
          Progress
          Progress
          (fill
            tools
            rounds
            levels
            (below task there.identity)
            task.source
            task.name
            (with_taken task progress))
          (finish_directory
            tools
            task
            True
            (entry_mode there)
            (last_mode tools.manner task.entry there (entry_mode there))))
        progress
  }

-- To visit a directory is to change nothing, and to look at what is in it.
data DirectoryPlan =
  RefuseDirectory Bytes
  | WarnOnly Bytes
  | LeaveDirectory
  | VisitDirectory
  | MakeDirectory
  | FillDirectory Entry

fn directory_plan
      (manner : Manner) (task : Task) (place : Place) (progress : Progress)
    : DirectoryPlan =
  match place {
    Unseen cause ↦ RefuseDirectory (cannot_stat task.name cause);
    Free ↦ walk_plan manner task progress MakeDirectory;
    Linked _ led ↦
      match bool_and (is_still task.entry.identity led) (minds_links manner task.tree) {
        True ↦ RefuseDirectory (are_same task.source task.name);
        False ↦ RefuseDirectory (cannot_replace task)
      };
    Occupied there ↦
      match same_file task.entry.identity there.identity {
        True ↦
          match manner.existing.keeps {
            True ↦ walk_plan manner task progress VisitDirectory;
            False ↦
              match manner.what.hard {
                True ↦ LeaveDirectory;
                False ↦ RefuseDirectory (are_same task.source task.name)
              }
          };
        False ↦
          match is_directory there.kind {
            False ↦ RefuseDirectory (cannot_replace task);
            True ↦ walk_plan manner task progress (FillDirectory there)
          }
      }
  }

-- Whether GNU looks through a link in the way to see that it leads to the source.
fn minds_links (manner : Manner) (tree : Tree) : Bool =
  match making manner {
    HardLinks ↦ False;
    SymbolicLinks ↦ False;
    Copies ↦ bool_not (bool_or manner.existing.keeps (follows manner tree))
  }

fn cannot_replace (task : Task) : Bytes =
  bytes_concat
    b"cannot overwrite non-directory "
    (around
      (shell_escape_always_bytes task.name)
      b" with directory "
      (shell_escape_always_bytes task.source))

proc make_directory
      (tools : Tools) (rounds : Nat) (levels : Nat) (task : Task) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    (Result IOError Entry)
    Progress
    (made_directory tools.cap task.name (starts_private tools.manner task.entry))
    (λmade.
      match made {
        Err cause ↦
          fail (bytes_concat b"cannot create directory " (because task.name cause)) progress;
        Ok empty ↦
          let
            wanted : Int = last_directory_mode tools.manner task.entry empty;
            filling : Int = filling_mode (while_filled tools.manner empty wanted)
          in
            host_bind
              AFull
              Progress
              Progress
              (announce tools.manner (arrow task.source task.name) (with_taken task progress))
              (λannounced.
                host_bind
                  AFull
                  Progress
                  Progress
                  (with_mode tools False task.name (entry_mode empty) filling announced)
                  (λready.
                    host_bind
                      AFull
                      Progress
                      Progress
                      (fill
                        tools
                        rounds
                        levels
                        (below task empty.identity)
                        task.source
                        task.name
                        ready)
                      (finish_directory tools task False filling wanted)))
      })

proc made_directory
      (cap : Cap AFull) (name : Bytes) (private : Bool)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  match names_itself name {
    True ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    False ↦
      host_bind
        AFull
        (Result FileError Unit)
        (Result IOError Entry)
        (host_fs
          AFull
          (Result FileError Unit)
          (match private {
            True ↦ create_private_directory AFull cap name;
            False ↦ create_directory AFull cap name
          }))
        (λmade.
          match made {
            Err failure ↦
              host_pure AFull (Result IOError Entry) (Err IOError Entry (cause_of failure));
            Ok _ ↦ look cap name
          })
  }

-- GNU keeps the sticky bit of a directory also with `--no-preserve=mode`.
fn last_directory_mode (manner : Manner) (source : Entry) (empty : Entry) : Int =
  last_mode
    manner
    source
    empty
    (match manner.kept.mode {
      MaskedMode ↦ directory_mode (entry_mode source) (entry_mode empty);
      SameMode ↦ entry_mode empty;
      FreshMode ↦ directory_mode (all_permissions (entry_mode source)) (entry_mode empty)
    })

fn all_permissions (mode : Int) : Int = add_int (mul_int 512 (div_int mode 512)) 511

-- What a new directory allows to others while it is filled.
fn while_filled (manner : Manner) (empty : Entry) (wanted : Int) : Int =
  match manner.kept.mode {
    MaskedMode ↦ wanted;
    SameMode ↦ entry_mode empty;
    FreshMode ↦ wanted
  }

-- Gives a filled directory its mode and its times.
proc finish_directory
      (tools : Tools)
      (task : Task)
      (through : Bool)
      (now : Int)
      (wanted : Int)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    Progress
    Progress
    (with_mode tools through task.name now wanted progress)
    (λdone.
      match tools.manner.kept.times {
        False ↦ host_pure AFull Progress done;
        True ↦
          host_bind
            AFull
            (Option Bytes)
            Progress
            (give_times tools.cap through task.name task.entry)
            (λproblem. reported problem done)
      })

-- Changes the mode of a directory if it is another one.
proc with_mode
      (tools : Tools)
      (through : Bool)
      (name : Bytes)
      (now : Int)
      (wanted : Int)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    (Option Bytes)
    Progress
    (give_mode tools through name now wanted)
    (λproblem. reported problem progress)

proc reported
      (problem : Option Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [Console] =
  match problem {
    None ↦ host_pure AFull Progress progress;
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
      (source : Bytes)
      (name : Bytes)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    Listing
    Progress
    (children tools.cap source)
    (λlisting.
      match listing {
        Unread why ↦
          fail
            (bytes_concat
              (around b"cannot access " (shell_escape_always_bytes source) b": ")
              why)
            progress;
        Children entries ↦
          match levels {
            Suc fewer ↦ cp_children tools rounds fewer tree source name entries progress;
            Zero ↦
              match rounds {
                Suc left ↦ cp_children tools left tools.limit tree source name entries progress;
                Zero ↦
                  fail
                    (bytes_concat b"cannot access " (because source (IOError.Other 36)))
                    progress
              }
          }
      })

proc cp_children
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (tree : Tree)
      (source : Bytes)
      (name : Bytes)
      (entries : List Child)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match entries {
    Nil ↦ host_pure AFull Progress progress;
    Cons first rest ↦
      match first {
        MkChild child found ↦
          let path : Bytes =
            inside source child
          in
            host_bind
              AFull
              Progress
              Progress
              (host_bind
                AFull
                (Result IOError Entry)
                Progress
                (behind_link tools tree path found)
                (λseen.
                  match seen {
                    Err cause ↦ fail (cannot_stat path cause) progress;
                    Ok entry ↦
                      cp_entry
                        tools
                        rounds
                        levels
                        {tree = tree, source = path, entry = entry, name = inside name child}
                        progress
                  }))
              (λnext. cp_children tools rounds levels tree source name rest next)
      }
  }

-- What an entry of a tree leads to if links are followed there.
proc behind_link
      (tools : Tools) (tree : Tree) (path : Bytes) (found : Result IOError Entry)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  match found {
    Err _ ↦ host_pure AFull (Result IOError Entry) found;
    Ok entry ↦
      match bool_and (is_link entry.kind) (follows tools.manner tree) {
        True ↦ follow_link tools.cap path;
        False ↦ host_pure AFull (Result IOError Entry) found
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

For this the tool looks at every entry of the source until it has found that
directory. With 300 files it took a tenth of the time that copying them takes. A
directory that cannot be read is passed over. The copying cannot read it either,
so it ends even if the copy is in there. The bound on the depth is that of the
copying. Nothing deeper is found, and then the copying reports the depth.

Another process can change a link after that, and with `-L` a link in the source can
lead to the copy. So the copying also stops at the copy itself when it comes across
it, by its identity.

A directory that was an operand is not copied a second time under another name.
GNU would make a hard link there, and says that it will not. With `-L`, and for a
SOURCE with `-H`, it is copied again. With an operand such as `d/.` its entries go
straight into the target. So in `cp -r d/z d/. e` the copy of `d/z` is there
already, under the same name. That is a warning about `d/.`, or a copy into itself
if `d` is the target too.

```ken
proc unless_inside
      (tools : Tools) (task : Task) (otherwise : HostIO AFull Progress) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match task.tree {
    Below _ _ _ _ ↦ otherwise;
    AsOperand ↦
      host_bind
        AFull
        Bool
        Progress
        (ends_in tools task.source task.entry.identity task.name)
        (λinside_it.
          match inside_it {
            False ↦ otherwise;
            True ↦ fail (into_itself task.source task.name) (with_taken task progress)
          })
  }

-- Whether a copy with that name would be in the source.
proc ends_in
      (tools : Tools) (source : Bytes) (identity : Identity) (name : Bytes)
    : HostIO AFull Bool
    visits [FS] =
  host_bind
    AFull
    Way
    Bool
    (way_to tools.cap identity (Cons Bytes b"." (ways_to name)) Elsewhere)
    (λway.
      match way {
        Elsewhere ↦ host_pure AFull Bool False;
        ThroughSource ↦ host_pure AFull Bool True;
        Behind folder ↦ holds tools.cap tools.limit tools.limit tools.limit source folder
      })

-- The way to the copy after the last link: it goes through the source, or it does
-- not. Then it starts at the directory that the link leads to, if there was one.
data Way = Elsewhere | ThroughSource | Behind Identity

-- A name that is not there leads nowhere. The copy cannot be made, and says why.
proc way_to
      (cap : Cap AFull) (identity : Identity) (paths : List Bytes) (way : Way)
    : HostIO AFull Way
    visits [FS] =
  match paths {
    Nil ↦ host_pure AFull Way way;
    Cons path rest ↦
      host_bind
        AFull
        (Result IOError Entry)
        Way
        (look cap path)
        (λfound.
          match found {
            Err _ ↦ host_pure AFull Way Elsewhere;
            Ok entry ↦
              match entry.kind {
                Link ↦
                  host_bind
                    AFull
                    (Result IOError Entry)
                    Way
                    (follow_link cap path)
                    (λled.
                      match led {
                        Err _ ↦ host_pure AFull Way Elsewhere;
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
      (cap : Cap AFull)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (path : Bytes)
      (folder : Identity)
    : HostIO AFull Bool
    visits [FS] =
  host_bind
    AFull
    Listing
    Bool
    (children cap path)
    (λlisting.
      match listing {
        Unread _ ↦ host_pure AFull Bool False;
        Children entries ↦
          match levels {
            Suc fewer ↦ one_holds cap limit rounds fewer path entries folder;
            Zero ↦
              match rounds {
                Suc left ↦ one_holds cap limit left limit path entries folder;
                Zero ↦ host_pure AFull Bool False
              }
          }
      })

proc one_holds
      (cap : Cap AFull)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (path : Bytes)
      (entries : List Child)
      (folder : Identity)
    : HostIO AFull Bool
    visits [FS] =
  match entries {
    Nil ↦ host_pure AFull Bool False;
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
                    True ↦ host_pure AFull Bool True;
                    False ↦
                      host_bind
                        AFull
                        Bool
                        Bool
                        (holds cap limit rounds levels (inside path child) folder)
                        (λheld.
                          match held {
                            True ↦ host_pure AFull Bool True;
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

proc children (cap : Cap AFull) (path : Bytes) : HostIO AFull Listing visits [FS] =
  host_bind
    AFull
    (Result FileError (ResourceBracketResult Names Names))
    Listing
    (withDirectory AFull Names Names cap path (λdir. as_error Names (read_names dir)))
    (λopened.
      match opened {
        Err failure ↦ host_pure AFull Listing (Unread (io_error_text (cause_of failure)));
        Ok bracket ↦
          match bracket_end Names bracket {
            MkEnd answer unreleased ↦
              match answer {
                None ↦
                  host_pure
                    AFull
                    Listing
                    (Unread
                      (match unreleased {
                        None ↦ b"Unrecognized error";
                        Some e ↦ resource_reason e
                      }));
                Some names ↦
                  match names {
                    NamesUnread why ↦ host_pure AFull Listing (Unread why);
                    NamesRead entries ↦ described_children cap path entries (Nil Child)
                  }
              }
          }
      })

data Names = NamesRead (List DirEntry) | NamesUnread Bytes

proc read_names (dir : DirectoryHandle) : HostIO AFull Names visits [FS] =
  host_bind
    AFull
    DirectoryListing
    Names
    (readDirectoryEntries AFull dir batch_doublings)
    (λlisting.
      host_pure
        AFull
        Names
        (match listing {
          DirectoryListed entries ↦ NamesRead entries;
          DirectoryUnreadable _ e ↦ NamesUnread (resource_reason e);
          DirectoryExceeded _ ↦ NamesUnread b"File too large"
        }))

proc described_children
      (cap : Cap AFull) (path : Bytes) (entries : List DirEntry) (seen : List Child)
    : HostIO AFull Listing
    visits [FS] =
  match entries {
    Nil ↦
      host_pure AFull Listing (Children (merge_sort Child earlier_inode (reverse Child seen)));
    Cons first rest ↦
      match first {
        DirEntry.MkDirEntry name _ ↦
          host_bind
            AFull
            (Result IOError Entry)
            Listing
            (look cap (inside path name))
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
fn inside (directory : Bytes) (name : Bytes) : Bytes =
  match directory {
    b"" ↦ name;
    _ ↦ around (without_final_slashes directory) b"/" name
  }

fn without_final_slashes (path : Bytes) : Bytes =
  list_to_bytes (reverse UInt8 (skip_slashes (backwards path)))

-- The last component, or nothing for a path of slashes only.
fn base_name (path : Bytes) : Bytes =
  list_to_bytes (last_component (skip_slashes (backwards path)) (Nil UInt8))

-- The directory of the last component.
fn parent_of (path : Bytes) : Bytes =
  match skip_component (skip_slashes (backwards path)) {
    Nil ↦ b".";
    Cons slash rest ↦ list_to_bytes (reverse UInt8 rest)
  }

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

fn skip_component (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        47 ↦ octets;
        _ ↦ skip_component rest
      }
  }

fn last_component (octets : List UInt8) (later : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ later;
    Cons first rest ↦
      match first {
        47 ↦ later;
        _ ↦ last_component rest (Cons UInt8 first later)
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
    _ ↦ False
  }
```

## Output and messages

Every name in a message or a `-v` line is quoted as a shell word. A failed write
of a `-v` line does not stop the copies. It is reported at the end, with the
reason only if no message came after the last lost line.

```ken
fn arrow (source : Bytes) (name : Bytes) : Bytes =
  bytes_concat
    (around (shell_escape_always_bytes source) b" -> " (shell_escape_always_bytes name))
    b"\n"

proc announce
      (manner : Manner) (line : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [Console] =
  match manner.verbose {
    False ↦ host_pure AFull Progress progress;
    True ↦
      host_bind
        AFull
        (Result IOError Unit)
        Progress
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout line))
        (λsent. host_pure AFull Progress {progress | output = after_write sent progress.output})
  }

proc fail (message : Bytes) (progress : Progress) : HostIO AFull Progress visits [Console] =
  told True message progress

proc warn (message : Bytes) (progress : Progress) : HostIO AFull Progress visits [Console] =
  told False message progress

proc told
      (failure : Bool) (message : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Progress
    (report message)
    (λ_.
      host_pure
        AFull
        Progress
        {progress | failed = bool_or
        failure
        progress.failed, output = after_message
        progress.output})

-- Writes `cp: ` and the message to stderr.
proc report (message : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console
    AFull
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"cp: " message b"\n"))

fn because (name : Bytes) (cause : IOError) : Bytes =
  around (shell_escape_always_bytes name) b": " (io_error_text cause)

fn cannot_create (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot create regular file " (because name cause)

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
      (r : Type) (action : HostIO AFull r)
    : HostIO AFull (ResourceBodyResult r r)
    visits [FS] =
  host_bind
    AFull
    r
    (ResourceBodyResult r r)
    action
    (λvalue. host_pure AFull (ResourceBodyResult r r) (ResourceBodyErr r r value))
```

## Exit codes

- **0:** Every source was copied, or stayed out because of `-n` or as a repeated
  operand.
- **1:** An option or operand was refused, something was not copied, or standard
  output refused a `-v` line. The rest was copied.

These are GNU's codes.

```ken
proc finish (progress : Progress) : HostIO AFull ExitCode visits [Console] =
  match write_error_text progress.output {
    Some problem ↦ complain problem;
    None ↦
      host_pure
        AFull
        ExitCode
        (match progress.failed {
          True ↦ ExitCode.Failure 1;
          False ↦ ExitCode.Success
        })
  }

-- Reports the message and exits with 1, whether or not it could be written.
proc complain (message : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1))
```

## What another process can change

The tool looks at a name and then opens it, and another process can change the
name in between. So the tool asks each file that it opened which one it is, and it
reads or writes only the one that it looked at. What remains:

- **The source cannot be lost.** That does not rest on looking, as [shown
  above](#a-file-that-exists).
- **Another file can get the mode or the times of the source** if another process
  puts it under the name just before they are given, since Ken changes both by name.
  If the mode went astray, no octet is written: the new file does not have the mode,
  and the tool stops. This takes the right to write to the directory of the copy.
- **A set-user-ID or set-group-ID bit** is given last, and just before that the name
  must still lead to the copy. In the moment between, the same thing can happen, and
  the tool reports it.
- **A new file can be moved** after the tool has looked at its name for the last
  time. The octets go into the file wherever it is. It has its mode by then.
- **Someone who opened the new file while it was empty** can read what is written
  later. That needs a source that others may read, write or execute, and a copy
  without `--preserve=mode`. Every other copy starts as a private file. GNU creates
  the file with its final mode, so nobody can.
- **`-f`, and a copy that removes what is in its way**, remove whatever has the name
  at that moment.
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

- **Special files.** Ken cannot make a named pipe, a socket or a device. Under `-r`,
  `-P` or `-a` each is reported by name and not copied, whether it is an operand or
  in the tree, and the exit is 1. GNU makes another one. With `-n` it is passed over
  without a message if something has the name of its copy, as in GNU. `-l` and `-s`
  link to one as GNU does. Without `-r` they are not read and not written to. GNU
  does both, and waits for the other end of a pipe. The rows have pipes only.
- **The owner and the group.** Ken has no operation to change them. A copy belongs to
  the user who runs the tool, also with `-p`, `-a` and `--preserve=ownership`, and no
  message says so. For GNU that is the same with another user's file, unless root
  runs it. But a user's own file can have another group that the user is in. GNU
  gives the copy that group, and here it has the usual one. In both cases the copy
  gets no set-user-ID and no set-group-ID bit. No row has a file of another owner or
  group, since a test runs as one user.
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
  give the mode either, so a new file is left for its owner only. Here the mode has
  been given before.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leads out of that directory fail with
  `Capability denied`. A link that is copied as a link may lead anywhere.
- **Options that are not there yet**: `-b`, `-i`, `-u`, `-x`, `-S`,
  `--attributes-only`, `--copy-contents`, `--debug`, `--keep-directory-symlink`,
  `--parents`, `--reflink`, `--remove-destination`, `--sparse` and
  `--strip-trailing-slashes`. Each is refused as `unsupported option`.
- **`--help` and `--version`** print the tool's own texts.
- **An existing file is not emptied first.** It is written over and then cut, so
  another process that reads it meanwhile sees new and old octets, and not a short
  file. The result is the same.
- **The mode of the working directory.** Ken does not change it. So `cp -a d/. .`
  copies everything and gives the times, and then it reports `preserving permissions
  for './.': Invalid argument` and exits with 1, unless the two have the same mode.
- **The access time of a directory** below SOURCE can be later than with GNU, if
  times are kept and a link is on the way to the copy: the tool has then [looked
  through the source](#a-directory-in-itself) before the copying. The same is true of
  a link that is a SOURCE, if a file has the name of its copy, since the tool looks
  where the link leads. No row has the second case.
- **A directory that may be listed but not searched.** No entry in it can be
  examined, and each is reported. GNU has the inode numbers from the listing and
  goes by them. Ken's directory entry has none, so the messages come in the order
  of the listing. The messages themselves, the exit code and the files are GNU's.
- **A pipe whose reader has gone.** Both make every copy. GNU is then ended by
  SIGPIPE, without a word. `ken` ignores that signal, so the tool reports
  `write error: Broken pipe` and exits 1.
- **A closed standard output** takes every `-v` line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **A file under a lease** of another process is not written, with the message
  `Resource temporarily unavailable`. GNU waits until the lease ends.
- **Holes in a sparse file** are written as zeros. GNU leaves them out. The contents
  are equal, and only the space on the disk differs.

## Speed

One run each with an optimized build of `ken`, on a busy machine. The time is
processor time, and 1.6 s of each run is checking the program.

| Source | Options | Time | Peak memory |
|---|---|---|---|
| a file of 1 octet | `-r` | 1.6 s | 77 MiB |
| a file of 1 MiB | `-r` | 6.5 s | 111 MiB |
| a file of 4 MiB | `-r` | 21.1 s | 110 MiB |
| a directory of 2,000 files of about 17 octets | `-r` | 44.6 s | 77 MiB |
| the same | `-a` | 48.9 s | 77 MiB |
| a directory of 1,000 files with two names each | `-a` | 33.8 s | 77 MiB |
| a tree of 100 levels | `-r` | 7.2 s | 77 MiB |

Nearly all of the time for a large file is the interpreter's cost for each octet
of a buffer. It belongs to the runtime.

## Authoring findings

- **An open file cannot be given a mode or times.** `change_entry_mode` and
  `set_entry_times` take a path, so another file can get them. For the mode, the
  tool can find out afterwards from the file that it holds.
- **No file can be created with a mode of the program's choice**, only as a private
  one. That is why the empty file gets its mode in a second step.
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
- **Copied code.** The option loop, the long options and the search for the path
  behind a link follow `examples/ln`, the names and the messages `examples/mv`, and
  the bound on the depth `examples/rm`. No catalog package holds an option parser, a
  walk over a tree, or a way to take a path apart and keep its spelling.
