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
| `-r`, `-R` | copy directories and all that is in them |
| `-f` | replace a file that cannot be opened for writing |
| `-n` | leave an existing file alone, without a message |
| `-v` | print a line for each file and directory |
| `-T` | take DEST as a name even if it is a directory |
| `-t DIR` | copy every SOURCE into DIR |

Two things must not happen, and most of this program is about them. A copy must
not [empty its own source](#a-file-that-exists), whichever way the two names lead
to one file. And the copy must not [be open to more people than the
source](#a-new-file), not even while it is being written.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Where the sources go](#where-the-sources-go)
4. [One source](#one-source)
5. [What a path names](#what-a-path-names)
6. [A file](#a-file)
7. [A new file](#a-new-file)
8. [Modes](#modes)
9. [A file that exists](#a-file-that-exists)
10. [The octets](#the-octets)
11. [A directory](#a-directory)
12. [A directory in itself](#a-directory-in-itself)
13. [Reading a directory](#reading-a-directory)
14. [Names](#names)
15. [Output and messages](#output-and-messages)
16. [Exit codes](#exit-codes)
17. [What another process can change](#what-another-process-can-change)
18. [Divergences from GNU](#divergences-from-gnu)
19. [Time](#time)
20. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS AFull FollowWithinScope`: it reads
and writes under the working directory, and follows a symbolic link that stays
there. If `POSIXLY_CORRECT` is in the environment, even empty, the first operand
ends the options.

```ken
program capabilities FS AFull FollowWithinScope

import Algorithm.Sorting.MergeSort (merge_sort)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (change_entry_mode, create_directory, file_metadata, remove_file, withDirectory)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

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

import Data.Collections.Derived (list_append, reverse)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind, metadata_mode)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Sums.Combinators (is_some)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_options
            (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
            no_settings argv {
            Err problem ↦ complain problem;
            Ok settings ↦ cp_settled cap settings
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-t` takes
the rest of its cluster or the next argument.

Every other option is refused in the words GNU has for an option that it does not
know, before anything is copied. To ignore one would be worse: `-i` asks first,
and `-b` keeps what is replaced. `-n` counts wherever it stands, also before
`-f`.

```ken
-- Whether -r, -f, -n, -v and -T were given, DIR, and the operands, newest first.
data Settings = MkSettings Bool Bool Bool Bool Bool (Option Bytes) (List Bytes)

const no_settings : Settings = MkSettings False False False False False (None Bytes) (Nil Bytes)

data Switch = RecursiveSwitch | ForceSwitch | KeepSwitch | VerboseSwitch | ExactSwitch

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Bytes Settings =
  match argv {
    Nil ↦ Ok Bytes Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Bytes Settings (with_operands seen argv);
            False ↦ read_options posix (with_operand seen first) rest
          };
        EndOfOptions ↦ Ok Bytes Settings (with_operands seen rest);
        LongOption ↦ Err Bytes Settings (misuse (around b"unrecognized option '" first b"'"));
        ShortOptions letters ↦
          match read_letters seen letters {
            Stop problem ↦ Err Bytes Settings problem;
            Continue settings ↦ read_options posix settings rest;
            WantsDirectory settings ↦
              match rest {
                Nil ↦ Err Bytes Settings (misuse b"option requires an argument -- 't'");
                Cons directory more ↦
                  match with_directory settings directory {
                    Stop problem ↦ Err Bytes Settings problem;
                    Continue changed ↦ read_options posix changed more;
                    WantsDirectory changed ↦ read_options posix changed more
                  }
              }
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption | ShortOptions (List UInt8)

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
                    Cons _ _ ↦ LongOption
                  };
                _ ↦ ShortOptions rest
              }
          };
        _ ↦ Operand
      }
  }

-- What a cluster leaves: settings to go on with, a wait for DIR, or a refusal.
data Step = Continue Settings | WantsDirectory Settings | Stop Bytes

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        82 ↦ read_letters (with_switch RecursiveSwitch seen) more;
        84 ↦ read_letters (with_switch ExactSwitch seen) more;
        102 ↦ read_letters (with_switch ForceSwitch seen) more;
        110 ↦ read_letters (with_switch KeepSwitch seen) more;
        114 ↦ read_letters (with_switch RecursiveSwitch seen) more;
        118 ↦ read_letters (with_switch VerboseSwitch seen) more;
        116 ↦
          match more {
            Nil ↦ WantsDirectory seen;
            Cons _ _ ↦ with_directory seen (list_to_bytes more)
          };
        _ ↦
          Stop
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings recursive force keep verbose exact directory operands ↦
      match switch {
        RecursiveSwitch ↦ MkSettings True force keep verbose exact directory operands;
        ForceSwitch ↦ MkSettings recursive True keep verbose exact directory operands;
        KeepSwitch ↦ MkSettings recursive force True verbose exact directory operands;
        VerboseSwitch ↦ MkSettings recursive force keep True exact directory operands;
        ExactSwitch ↦ MkSettings recursive force keep verbose True directory operands
      }
  }

fn with_directory (seen : Settings) (directory : Bytes) : Step =
  match seen {
    MkSettings recursive force keep verbose exact earlier operands ↦
      match earlier {
        Some _ ↦ Stop b"multiple target directories specified";
        None ↦
          Continue
            (MkSettings recursive force keep verbose exact (Some Bytes directory) operands)
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings recursive force keep verbose exact directory operands ↦
      MkSettings recursive force keep verbose exact directory (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn misuse (problem : Bytes) : Bytes =
  bytes_concat problem b"\nTry 'cp --help' for more information."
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
-- Whether to copy directories, replace what cannot be opened, keep what exists,
-- print the copies, and take DEST as a name.
data Manner = MkManner Bool Bool Bool Bool Bool

data Target = IntoDirectory Bytes | OntoName Bytes

proc cp_settled
      (cap : Cap AFull) (settings : Settings)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings recursive force keep verbose exact directory operands ↦
      let manner : Manner =
        MkManner recursive force keep verbose exact
      in
        match operands {
          Nil ↦ complain (misuse b"missing file operand");
          Cons last earlier ↦
            match directory {
              Some into ↦
                match exact {
                  True ↦
                    complain
                      b"cannot combine --target-directory (-t) and --no-target-directory (-T)";
                  False ↦ cp_into cap manner b"target directory " into (reverse Bytes operands)
                };
              None ↦ cp_onto_last cap manner exact last (reverse Bytes earlier)
            }
        }
  }

proc cp_onto_last
      (cap : Cap AFull) (manner : Manner) (exact : Bool) (last : Bytes) (sources : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console] =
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
            Nil ↦ cp_buffered cap manner (OntoName last) sources;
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
            Cons _ _ ↦ cp_into cap manner b"target " last sources;
            Nil ↦
              host_bind
                AFull
                (Result IOError Entry)
                ExitCode
                (resolve_named cap last)
                (λfound.
                  cp_buffered
                    cap
                    manner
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
      (manner : Manner)
      (role : Bytes)
      (directory : Bytes)
      (sources : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  host_bind
    AFull
    (Result IOError Entry)
    ExitCode
    (resolve_named cap directory)
    (λfound.
      match is_found_directory found {
        True ↦ cp_buffered cap manner (IntoDirectory directory) sources;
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
    Ok entry ↦ is_directory (entry_kind entry)
  }
```

One buffer serves every copy. The limit on the depth of a tree is built once here,
because the interpreter builds a constant again at each use.

```ken
-- What every copy needs: the capability, the manner, the buffer, and the limit.
data Tools = MkTools (Cap AFull) Manner BufferHandle Nat

proc cp_buffered
      (cap : Cap AFull) (manner : Manner) (target : Target) (sources : List Bytes)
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
        host_bind
          AFull
          ExitCode
          (ResourceBodyResult ExitCode ExitCode)
          (cp_sources (MkTools cap manner buffer deepest) target sources nothing_done)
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
```

## One source

The sources are copied in order. One that cannot be copied is reported, and the
later ones still are.

Two sources with the same last component would end up under one name in the
directory. If the second is the same entry as an earlier one, it is skipped with a
warning, also if it is a link or a special file, which is not copied at all. Else
it is refused, since it would replace what this run has just put there.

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
-- Where a source went, which file it is, how it was named, and whether it is a
-- directory.
data Taken = MkTaken Bytes Identity Bytes Bool

-- Whether something failed, what became of the -v lines, the sources so far, and
-- the files that they were copied to.
data Progress = MkProgress Bool LostOutput (List Taken) (List Bytes)

const nothing_done : Progress = MkProgress False NoneLost (Nil Taken) (Nil Bytes)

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
    (source_entry tools source)
    (λfound.
      match found {
        Err cause ↦ fail (bytes_concat b"cannot stat " (because source cause)) progress;
        Ok entry ↦
          match omitted tools source entry {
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
                      (repeat_of tools source entry name progress)
                      (λrepeat.
                        match repeat {
                          Fresh ↦ cp_operand tools source entry name progress;
                          Again ↦ warn (named_again source (entry_kind entry)) progress;
                          Itself ↦ fail (into_itself source name) progress
                        })
              }
          }
      })

-- With -r a link is a thing to copy, and else the way to one.
proc source_entry
      (tools : Tools) (source : Bytes)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  match tools {
    MkTools cap manner _ _ ↦
      match manner {
        MkManner recursive _ _ _ _ ↦
          match recursive {
            False ↦ resolve_named cap source;
            True ↦
              match source {
                b"" ↦
                  host_pure AFull (Result IOError Entry) (Err IOError Entry IOError.NotFound);
                _ ↦ look cap source
              }
          }
      }
  }

-- Without -r a directory is not a source.
fn omitted (tools : Tools) (source : Bytes) (entry : Entry) : Option Bytes =
  match entry_kind entry {
    Regular ↦ None Bytes;
    Link ↦ None Bytes;
    Special ↦ None Bytes;
    Directory ↦
      match tools {
        MkTools _ manner _ _ ↦
          match manner {
            MkManner recursive _ _ _ _ ↦
              match recursive {
                True ↦ None Bytes;
                False ↦
                  Some
                    Bytes
                    (bytes_concat
                      b"-r not specified; omitting directory "
                      (shell_escape_always_bytes source))
              }
          }
      }
  }

-- This `cp` makes no link, and Ken cannot make a special file.
fn uncopied (entry : Entry) (source : Bytes) : Bytes =
  bytes_concat
    (match entry_kind entry {
      Link ↦ b"not copying symbolic link ";
      Directory ↦ b"not copying special file ";
      Regular ↦ b"not copying special file ";
      Special ↦ b"not copying special file "
    })
    (shell_escape_always_bytes source)

-- With -n nothing is left uncopied where the name of the copy is taken.
proc not_made
      (tools : Tools) (source : Bytes) (entry : Entry) (name : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match keeps tools {
    False ↦ fail (uncopied entry source) progress;
    True ↦
      match tools {
        MkTools cap _ _ _ ↦
          host_bind
            AFull
            (Result IOError Entry)
            Progress
            (look cap name)
            (λfound.
              match found {
                Ok _ ↦ host_pure AFull Progress progress;
                Err _ ↦ fail (uncopied entry source) progress
              })
      }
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

proc repeat_of
      (tools : Tools) (source : Bytes) (entry : Entry) (name : Bytes) (progress : Progress)
    : HostIO AFull Repeat
    visits [FS] =
  match tools {
    MkTools cap _ _ _ ↦
      match progress {
        MkProgress _ _ taken _ ↦ repeat_among cap source (entry_identity entry) name taken
      }
  }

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
                    (share_directory cap source (resolve cap (directory_of name)))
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
            (λother.
              host_pure
                AFull
                Bool
                (match is_still (entry_identity entry) other {
                  None ↦ False;
                  Some _ ↦ True
                }))
      })

-- The directory of the last component, or the link that stands for it. `lx/.` is
-- where the link `lx` leads to.
proc holder (cap : Cap AFull) (path : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
  let directory : Bytes =
    directory_of path
  in
    match base_name directory {
      b"." ↦ resolve cap directory;
      _ ↦ look cap directory
    }

fn directory_of (path : Bytes) : Bytes = without_final_slashes (parent_of path)

proc cp_operand
      (tools : Tools) (source : Bytes) (entry : Entry) (name : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match tools {
    MkTools _ _ _ limit ↦
      cp_entry
        tools
        limit
        limit
        AsOperand
        source
        entry
        name
        (match is_directory (entry_kind entry) {
          True ↦ progress;
          False ↦ with_taken AsOperand source entry name progress
        })
  }

fn with_taken
      (tree : Tree) (source : Bytes) (entry : Entry) (name : Bytes) (progress : Progress)
    : Progress =
  match tree {
    Below _ _ _ ↦ progress;
    AsOperand ↦
      match progress {
        MkProgress failed output taken written ↦
          MkProgress
            failed
            output
            (Cons
              Taken
              (MkTaken name (entry_identity entry) source (is_directory (entry_kind entry)))
              taken)
            written
      }
  }

-- Copies an operand or an entry of a tree. `rounds` and `levels` bound the depth.
proc cp_entry
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match entry_kind entry {
    Link ↦ not_made tools source entry name progress;
    Special ↦ not_made tools source entry name progress;
    Regular ↦
      host_bind
        AFull
        Place
        Progress
        (examine tools name)
        (λplace. cp_file tools tree source entry name place progress);
    Directory ↦
      host_bind
        AFull
        Place
        Progress
        (examine tools name)
        (λplace. cp_directory tools rounds levels tree source entry name place progress)
  }

-- An operand, or an entry below one: the operand, the name of its copy, and
-- which directory that is.
data Tree = AsOperand | Below Bytes Bytes Identity
```

## What a path names

`look` describes the entry itself, and `resolve` what a link leads to. The host
answers for `x/` as if a link there were followed. A file is known by its device
and inode numbers, not by its name: `a` and `./a` are one file, and so are two
hard links, or a link and what it leads to.

```ken
data Kind = Regular | Directory | Link | Special

data Identity = MkIdentity Int Int (Option Int)

-- The kind, the identity, and the mode.
data Entry = MkEntry Kind Identity Int

fn entry_of (metadata : FileMetadata) : Entry =
  MkEntry
    (match metadata_kind metadata {
      FileKind.KFile ↦ Regular;
      FileKind.KDirectory ↦ Directory;
      FileKind.KSymlink ↦ Link;
      FileKind.KOther ↦ Special;
      FileKind.KFifo ↦ Special;
      FileKind.KSocket ↦ Special;
      FileKind.KBlockDevice ↦ Special;
      FileKind.KCharDevice ↦ Special
    })
    (MkIdentity
      (metadata_device_major metadata)
      (metadata_device_minor metadata)
      (metadata_inode metadata))
    (match metadata_mode metadata {
      Some mode ↦ mode;
      None ↦ 0
    })

fn entry_kind (entry : Entry) : Kind =
  match entry {
    MkEntry kind _ _ ↦ kind
  }

fn entry_identity (entry : Entry) : Identity =
  match entry {
    MkEntry _ identity _ ↦ identity
  }

fn entry_mode (entry : Entry) : Int =
  match entry {
    MkEntry _ _ mode ↦ mode
  }

fn is_directory (kind : Kind) : Bool =
  match kind {
    Regular ↦ False;
    Directory ↦ True;
    Link ↦ False;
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

proc resolve_named
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  match path {
    b"" ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    _ ↦ resolve cap path
  }

proc resolve
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  host_bind
    AFull
    (Result IOError Entry)
    (Result IOError Entry)
    (look cap path)
    (λfound.
      match found {
        Err cause ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry cause);
        Ok entry ↦
          match entry_kind entry {
            Link ↦ follow cap path;
            Regular ↦ host_pure AFull (Result IOError Entry) found;
            Directory ↦ host_pure AFull (Result IOError Entry) found;
            Special ↦ host_pure AFull (Result IOError Entry) found
          }
      })

-- Opening for metadata needs no permission on the file and does not wait for a
-- pipe.
proc follow (cap : Cap AFull) (path : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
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
data Place = Free | Unknown IOError | Occupied Entry | Linked (Result IOError Entry)

proc examine (tools : Tools) (name : Bytes) : HostIO AFull Place visits [FS] =
  match tools {
    MkTools cap _ _ _ ↦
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
                  False ↦ Unknown cause
                });
            Ok entry ↦
              match entry_kind entry {
                Regular ↦ host_pure AFull Place (Occupied entry);
                Directory ↦ host_pure AFull Place (Occupied entry);
                Special ↦ host_pure AFull Place (Occupied entry);
                Link ↦
                  host_bind
                    AFull
                    (Result IOError Entry)
                    Place
                    (follow cap name)
                    (λled. host_pure AFull Place (Linked led))
              }
          })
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

## A file

What stands under the name of the copy decides. These checks come first, in GNU's
order. They only look, so nothing has changed yet when one of them refuses.

1. With `-n` a file that exists stays, and that is all.
2. Source and copy are the same file.
3. The copy would replace a directory.
4. This run has just put a file there.

A link that leads nowhere is refused: the copy would appear wherever the link
points. An empty name is refused too. GNU finds both out only when it opens the
copy, after the source, so here the refusal waits until then as well. Under `-f` a
link that leads back to itself is replaced, as GNU does.

```ken
-- What to do with a file: refuse at once or when the source is open, do nothing,
-- make a new file, write into the one that is there, or replace it at once. For a
-- directory, to do nothing is to change nothing and look at what is in it. A warning
-- instead of all that is for directories only.
data Plan =
  Refuse Bytes
  | RefuseOpened Bytes
  | WarnOnly Bytes
  | Skip
  | Create
  | Overwrite Identity
  | Replace

proc cp_file
      (tools : Tools)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (place : Place)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match file_plan tools tree source entry name place progress {
    Refuse problem ↦ fail problem progress;
    WarnOnly problem ↦ warn problem progress;
    RefuseOpened problem ↦
      transfer tools tree source entry name (RefuseOpened problem) progress;
    Skip ↦ host_pure AFull Progress progress;
    Create ↦ transfer tools tree source entry name Create progress;
    Overwrite identity ↦ transfer tools tree source entry name (Overwrite identity) progress;
    Replace ↦ transfer tools tree source entry name Replace progress
  }

fn file_plan
      (tools : Tools)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (place : Place)
      (progress : Progress)
    : Plan =
  match place {
    Free ↦ Create;
    Unknown cause ↦ Refuse (bytes_concat b"cannot stat " (because name cause));
    Occupied existing ↦
      match bool_and (is_empty name) (takes_directories tools) {
        True ↦ RefuseOpened (cannot_create name IOError.NotFound);
        False ↦ existing_plan tools tree source entry name existing progress
      };
    Linked led ↦
      match led {
        Ok existing ↦ existing_plan tools tree source entry name existing progress;
        Err cause ↦
          match is_errno 2 cause {
            True ↦
              RefuseOpened
                (bytes_concat
                  b"not writing through dangling symlink "
                  (shell_escape_always_bytes name));
            False ↦
              match bool_and (is_forced tools) (is_errno 40 cause) {
                True ↦ Replace;
                False ↦ Refuse (bytes_concat b"cannot stat " (because name cause))
              }
          }
      }
  }

fn existing_plan
      (tools : Tools)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (existing : Entry)
      (progress : Progress)
    : Plan =
  match keeps tools {
    True ↦ Skip;
    False ↦
      match same_file (entry_identity entry) (entry_identity existing) {
        True ↦ Refuse (are_same source name);
        False ↦
          match entry_kind existing {
            Directory ↦
              Refuse
                (bytes_concat
                  b"cannot overwrite directory "
                  (around
                    (shell_escape_always_bytes name)
                    b" with non-directory "
                    (shell_escape_always_bytes source)));
            Regular ↦
              match just_written tree name progress {
                False ↦ Overwrite (entry_identity existing);
                True ↦
                  Refuse
                    (bytes_concat
                      b"will not overwrite just-created "
                      (around
                        (shell_escape_always_bytes name)
                        b" with "
                        (shell_escape_always_bytes source)))
              };
            Special ↦
              Refuse
                (bytes_concat b"not writing to special file " (shell_escape_always_bytes name));
            Link ↦ Refuse (bytes_concat b"cannot stat " (because name input_output))
          }
      }
  }

fn are_same (source : Bytes) (name : Bytes) : Bytes =
  bytes_concat
    (around (shell_escape_always_bytes source) b" and " (shell_escape_always_bytes name))
    b" are the same file"

fn is_forced (tools : Tools) : Bool =
  match tools {
    MkTools _ manner _ _ ↦
      match manner {
        MkManner _ force _ _ _ ↦ force
      }
  }

fn keeps (tools : Tools) : Bool =
  match tools {
    MkTools _ manner _ _ ↦
      match manner {
        MkManner _ _ keep _ _ ↦ keep
      }
  }

fn takes_directories (tools : Tools) : Bool =
  match tools {
    MkTools _ manner _ _ ↦
      match manner {
        MkManner _ _ _ _ exact ↦
          match exact {
            True ↦ False;
            False ↦ True
          }
      }
  }

fn is_empty (name : Bytes) : Bool = eq_int (bytes_length name) 0

-- Only operands are remembered, so an entry of a tree may replace one.
fn just_written (tree : Tree) (name : Bytes) (progress : Progress) : Bool =
  match tree {
    Below _ _ _ ↦ False;
    AsOperand ↦
      match progress {
        MkProgress _ _ _ written ↦ is_member name written
      }
  }

fn is_member (name : Bytes) (names : List Bytes) : Bool =
  match names {
    Nil ↦ False;
    Cons first rest ↦
      match bytes_deceq_eq first name {
        True ↦ True;
        False ↦ is_member name rest
      }
  }
```

The `-v` line comes before the files are opened, as with GNU, so it is there even
if the copy then fails. The four checks above come before the line, and what they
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
      (tools : Tools)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (plan : Plan)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    Progress
    Progress
    (announce tools (arrow source name) progress)
    (λannounced.
      host_bind
        AFull
        Outcome
        Progress
        (from_source tools source entry name plan)
        (λoutcome.
          match outcome {
            MkOutcome removed problem ↦
              host_bind
                AFull
                Progress
                Progress
                (match removed {
                  False ↦ host_pure AFull Progress announced;
                  True ↦
                    announce
                      tools
                      (around b"removed " (shell_escape_always_bytes name) b"\n")
                      announced
                })
                (λafterwards.
                  match problem {
                    Some message ↦ fail message afterwards;
                    None ↦ host_pure AFull Progress (with_written tree name afterwards)
                  })
          }))

fn with_written (tree : Tree) (name : Bytes) (progress : Progress) : Progress =
  match tree {
    Below _ _ _ ↦ progress;
    AsOperand ↦
      match progress {
        MkProgress failed output taken written ↦
          MkProgress failed output taken (Cons Bytes name written)
      }
  }

proc from_source
      (tools : Tools) (source : Bytes) (entry : Entry) (name : Bytes) (plan : Plan)
    : HostIO AFull Outcome
    visits [FS] =
  match tools {
    MkTools cap _ _ _ ↦
      with_file
        cap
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
              match same_file (entry_identity entry) (entry_identity now) {
                False ↦ host_pure AFull Outcome (trouble (was_replaced source));
                True ↦ to_name tools source now input name plan
              }))
  }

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

-- The entry that a name has now, if it is still the same file.
fn is_still (identity : Identity) (found : Result IOError Entry) : Option Entry =
  match found {
    Err _ ↦ None Entry;
    Ok entry ↦
      match same_file identity (entry_identity entry) {
        True ↦ Some Entry entry;
        False ↦ None Entry
      }
  }

proc to_name
      (tools : Tools)
      (source : Bytes)
      (entry : Entry)
      (input : Resource ResourceKind.FsHandle)
      (name : Bytes)
      (plan : Plan)
    : HostIO AFull Outcome
    visits [FS] =
  match plan {
    Refuse problem ↦ host_pure AFull Outcome (trouble problem);
    RefuseOpened problem ↦ host_pure AFull Outcome (trouble problem);
    WarnOnly problem ↦ host_pure AFull Outcome (trouble problem);
    Skip ↦ host_pure AFull Outcome copied;
    Create ↦ to_new_file tools source entry input name;
    Overwrite identity ↦ to_existing_file tools source entry input name identity;
    Replace ↦ after_removal tools source entry input name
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
```

## A new file

Ken cannot create a file with a mode of its choice: the host uses 666 without the
bits of the mask. So a copy of a private file would be open to others at first.
Therefore the file is created empty, and only if the name is still free. Then it
gets its mode, and that goes by name, which can lead to another file by then. So
the tool asks the file that it holds open. Only if that file has the right mode,
and the name still leads to it, do the first octets go in. The mode alone would
not show that the name leads elsewhere. The name alone would not show that the
mode went to this file.

```ken
proc to_new_file
      (tools : Tools)
      (source : Bytes)
      (entry : Entry)
      (input : Resource ResourceKind.FsHandle)
      (name : Bytes)
    : HostIO AFull Outcome
    visits [FS] =
  match tools {
    MkTools cap _ _ _ ↦
      with_file
        cap
        name
        (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNew)
        (λcause. not_created cap name cause)
        (error_writing name)
        (λoutput.
          with_entry
            output
            name
            (λempty.
              let mode : Int =
                file_mode (entry_mode entry) (entry_mode empty)
              in
                host_bind
                  AFull
                  (Option Bytes)
                  Outcome
                  (give_mode cap name (entry_mode empty) mode)
                  (λproblem.
                    match problem {
                      Some message ↦ host_pure AFull Outcome (trouble message);
                      None ↦
                        when_ready
                          cap
                          name
                          output
                          (entry_identity empty)
                          mode
                          (copy_octets tools source input name output False)
                    })))
  }

-- Gives the mode to whatever has the name, and says why if that fails.
proc give_mode
      (cap : Cap AFull) (name : Bytes) (now : Int) (wanted : Int)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match eq_int now wanted {
    True ↦ host_pure AFull (Option Bytes) (None Bytes);
    False ↦
      host_bind
        AFull
        (Result FileError Unit)
        (Option Bytes)
        (host_fs AFull (Result FileError Unit) (change_entry_mode AFull cap name wanted))
        (λchanged.
          host_pure
            AFull
            (Option Bytes)
            (match changed {
              Ok _ ↦ None Bytes;
              Err failure ↦ Some Bytes (cannot_set_mode name (cause_of failure))
            }))
  }

-- Goes on only if the open file has the mode and the name leads to it.
proc when_ready
      (cap : Cap AFull)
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
            (look cap name)
            (λfound.
              match is_still identity found {
                None ↦ host_pure AFull Outcome (trouble (was_replaced name));
                Some _ ↦ next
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
            (resolve cap (parent_of name))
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
      (source : Bytes)
      (entry : Entry)
      (input : Resource ResourceKind.FsHandle)
      (name : Bytes)
      (expected : Identity)
    : HostIO AFull Outcome
    visits [FS] =
  match tools {
    MkTools cap _ _ _ ↦
      with_file
        cap
        name
        ResourceOpenMode.ResourceWriteExisting
        (λcause.
          match unopened_step (is_forced tools) cause {
            MakeNew ↦ to_new_file tools source entry input name;
            RemoveFirst ↦ after_removal tools source entry input name;
            GiveUp ↦ host_pure AFull Outcome (trouble (cannot_create name cause))
          })
        (error_writing name)
        (λoutput.
          with_entry
            output
            name
            (λnow.
              match same_file expected (entry_identity now) {
                False ↦ host_pure AFull Outcome (trouble (was_replaced name));
                True ↦ copy_octets tools source input name output True
              }))
  }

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
      (tools : Tools)
      (source : Bytes)
      (entry : Entry)
      (input : Resource ResourceKind.FsHandle)
      (name : Bytes)
    : HostIO AFull Outcome
    visits [FS] =
  match tools {
    MkTools cap _ _ _ ↦
      host_bind
        AFull
        (Result FileError Unit)
        Outcome
        (host_fs AFull (Result FileError Unit) (remove_file AFull cap name))
        (λremoved.
          match removed {
            Err failure ↦
              host_pure
                AFull
                Outcome
                (trouble (bytes_concat b"cannot remove " (because name (cause_of failure))));
            Ok _ ↦
              host_bind
                AFull
                Outcome
                Outcome
                (to_new_file tools source entry input name)
                (λoutcome.
                  host_pure
                    AFull
                    Outcome
                    (match outcome {
                      MkOutcome _ problem ↦ MkOutcome True problem
                    }))
          })
  }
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
  match tools {
    MkTools _ _ buffer _ ↦
      host_bind
        AFull
        (Result (ReadRangeError Unit Unwritten) (ReadRangeEnd Unit))
        Outcome
        (readRange
          AFull
          Unwritten
          Unit
          input
          buffer
          0
          range_length
          MkUnit
          (λoffset _ span. write_part output buffer offset span))
        (λended.
          match end_of source name ended {
            MkEnded length problem ↦
              match existed {
                False ↦ host_pure AFull Outcome (MkOutcome False problem);
                True ↦ cut_off name output length problem
              }
          })
  }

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
source cannot be read. A directory that exists is filled as it is.

With `-n` a directory can be its own copy. Then everything in it is its own copy
too, so nothing is written. The tool still goes through it, as GNU does, because
a directory in it may have been copied under another name before, or may not be
readable.

An entry that cannot be copied is reported, and the others still are.

```ken
proc cp_directory
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (place : Place)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match directory_problem tools tree source entry name place progress {
    Refuse problem ↦ fail problem progress;
    RefuseOpened problem ↦ fail problem progress;
    WarnOnly problem ↦ warn problem progress;
    Skip ↦
      fill
        tools
        rounds
        levels
        (below tree source name (entry_identity entry))
        source
        name
        (with_taken tree source entry name progress);
    Replace ↦ host_pure AFull Progress progress;
    Create ↦
      unless_inside
        tools
        tree
        source
        entry
        name
        (make_directory tools rounds levels tree source entry name progress)
        progress;
    Overwrite identity ↦
      unless_inside
        tools
        tree
        source
        entry
        name
        (fill
          tools
          rounds
          levels
          (below tree source name identity)
          source
          name
          (with_taken tree source entry name progress))
        progress
  }

fn directory_problem
      (tools : Tools)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (place : Place)
      (progress : Progress)
    : Plan =
  match place {
    Unknown cause ↦ Refuse (bytes_concat b"cannot stat " (because name cause));
    Free ↦ walk_problem tree entry name progress Create;
    Linked led ↦
      match led {
        Err _ ↦ Refuse (cannot_replace source name);
        Ok existing ↦
          match same_file (entry_identity entry) (entry_identity existing) {
            False ↦ Refuse (cannot_replace source name);
            True ↦
              match keeps tools {
                True ↦ Refuse (cannot_replace source name);
                False ↦ Refuse (are_same source name)
              }
          }
      };
    Occupied existing ↦
      match same_file (entry_identity entry) (entry_identity existing) {
        True ↦
          match keeps tools {
            True ↦ walk_problem tree entry name progress Skip;
            False ↦ Refuse (are_same source name)
          };
        False ↦
          match is_directory (entry_kind existing) {
            False ↦ Refuse (cannot_replace source name);
            True ↦ walk_problem tree entry name progress (Overwrite (entry_identity existing))
          }
      }
  }

fn cannot_replace (source : Bytes) (name : Bytes) : Bytes =
  bytes_concat
    b"cannot overwrite non-directory "
    (around
      (shell_escape_always_bytes name)
      b" with directory "
      (shell_escape_always_bytes source))

proc make_directory
      (tools : Tools)
      (rounds : Nat)
      (levels : Nat)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match tools {
    MkTools cap _ _ _ ↦
      host_bind
        AFull
        (Result IOError Entry)
        Progress
        (made_directory cap name)
        (λmade.
          match made {
            Err cause ↦
              fail (bytes_concat b"cannot create directory " (because name cause)) progress;
            Ok empty ↦
              let mode : Int =
                directory_mode (entry_mode entry) (entry_mode empty)
              in
                host_bind
                  AFull
                  Progress
                  Progress
                  (announce
                    tools
                    (arrow source name)
                    (with_taken tree source entry name progress))
                  (λannounced.
                    host_bind
                      AFull
                      Progress
                      Progress
                      (with_mode cap name (entry_mode empty) (filling_mode mode) announced)
                      (λready.
                        host_bind
                          AFull
                          Progress
                          Progress
                          (fill
                            tools
                            rounds
                            levels
                            (below tree source name (entry_identity empty))
                            source
                            name
                            ready)
                          (λfilled. with_mode cap name (filling_mode mode) mode filled)))
          })
  }

proc made_directory
      (cap : Cap AFull) (name : Bytes)
    : HostIO AFull (Result IOError Entry)
    visits [FS] =
  match names_itself name {
    True ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    False ↦
      host_bind
        AFull
        (Result FileError Unit)
        (Result IOError Entry)
        (host_fs AFull (Result FileError Unit) (create_directory AFull cap name))
        (λmade.
          match made {
            Err failure ↦
              host_pure AFull (Result IOError Entry) (Err IOError Entry (cause_of failure));
            Ok _ ↦ look cap name
          })
  }

-- Changes the mode of a directory if it is another one.
proc with_mode
      (cap : Cap AFull) (name : Bytes) (now : Int) (wanted : Int) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match eq_int now wanted {
    True ↦ host_pure AFull Progress progress;
    False ↦
      host_bind
        AFull
        (Result FileError Unit)
        Progress
        (host_fs AFull (Result FileError Unit) (change_entry_mode AFull cap name wanted))
        (λchanged.
          match changed {
            Ok _ ↦ host_pure AFull Progress progress;
            Err failure ↦ fail (cannot_set_mode name (cause_of failure)) progress
          })
  }

fn below (tree : Tree) (source : Bytes) (name : Bytes) (identity : Identity) : Tree =
  match tree {
    AsOperand ↦ Below source name identity;
    Below _ _ _ ↦ tree
  }
```

The walk is a recursion on a count of levels: 4096 times 4098 of them, or
16,785,408. A deeper directory would be reported with `File name too long`, and
the exit code would be 1. No real run gets there. Under `ken run` a level took 0.6
seconds of processor time in a tree of 50 levels, and more in a deeper one, since a
longer path takes longer to resolve. Even at 0.6 seconds, the bound is 116 days
away. Memory runs out before that: each level takes about a seventh of a megabyte.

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
  match tools {
    MkTools cap _ _ limit ↦
      host_bind
        AFull
        Listing
        Progress
        (children cap source)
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
                    Suc left ↦ cp_children tools left limit tree source name entries progress;
                    Zero ↦
                      fail
                        (bytes_concat b"cannot access " (because source (IOError.Other 36)))
                        progress
                  }
              }
          })
  }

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
          host_bind
            AFull
            Progress
            Progress
            (match found {
              Err cause ↦
                fail
                  (bytes_concat b"cannot stat " (because (inside source child) cause))
                  progress;
              Ok entry ↦
                cp_entry
                  tools
                  rounds
                  levels
                  tree
                  (inside source child)
                  entry
                  (inside name child)
                  progress
            })
            (λnext. cp_children tools rounds levels tree source name rest next)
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

Another process can change a link after that. So the copying also stops at the copy
itself when it comes across it, by its identity.

A directory that was an operand is not copied a second time under another name.
GNU would make a hard link there, and says that it will not. With an operand such
as `d/.` its entries go straight into the target. So in `cp -r d/z d/. e` the copy
of `d/z` is there already, under the same name. That is a warning about `d/.`, or a
copy into itself if `d` is the target too.

```ken
proc unless_inside
      (tools : Tools)
      (tree : Tree)
      (source : Bytes)
      (entry : Entry)
      (name : Bytes)
      (otherwise : HostIO AFull Progress)
      (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  match tree {
    Below _ _ _ ↦ otherwise;
    AsOperand ↦
      host_bind
        AFull
        Bool
        Progress
        (ends_in tools source (entry_identity entry) name)
        (λinside_it.
          match inside_it {
            False ↦ otherwise;
            True ↦ fail (into_itself source name) (with_taken tree source entry name progress)
          })
  }

-- Whether a copy with that name would be in the source.
proc ends_in
      (tools : Tools) (source : Bytes) (identity : Identity) (name : Bytes)
    : HostIO AFull Bool
    visits [FS] =
  match tools {
    MkTools cap _ _ limit ↦
      host_bind
        AFull
        Way
        Bool
        (way_to cap identity (Cons Bytes b"." (ways_to name)) Elsewhere)
        (λway.
          match way {
            Elsewhere ↦ host_pure AFull Bool False;
            ThroughSource ↦ host_pure AFull Bool True;
            Behind folder ↦ holds cap limit limit limit source folder
          })
  }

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
              match entry_kind entry {
                Link ↦
                  host_bind
                    AFull
                    (Result IOError Entry)
                    Way
                    (follow cap path)
                    (λled.
                      match led {
                        Err _ ↦ host_pure AFull Way Elsewhere;
                        Ok folder ↦
                          way_to
                            cap
                            identity
                            rest
                            (after identity folder (Behind (entry_identity folder)))
                      });
                Directory ↦ way_to cap identity rest (after identity entry way);
                Regular ↦ way_to cap identity rest way;
                Special ↦ way_to cap identity rest way
              }
          })
  }

fn after (identity : Identity) (entry : Entry) (otherwise : Way) : Way =
  match same_file identity (entry_identity entry) {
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
              match is_directory (entry_kind entry) {
                False ↦ one_holds cap limit rounds levels path rest folder;
                True ↦
                  match same_file folder (entry_identity entry) {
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

fn walk_problem
      (tree : Tree) (entry : Entry) (name : Bytes) (progress : Progress) (otherwise : Plan)
    : Plan =
  match is_copy tree entry {
    Some problem ↦ Refuse problem;
    None ↦
      match progress {
        MkProgress _ _ taken _ ↦
          match other_name name (entry_identity entry) taken {
            None ↦ otherwise;
            Some earlier ↦
              match bytes_deceq_eq (without_dots name) (without_dots earlier) {
                True ↦ made_before tree otherwise;
                False ↦
                  Refuse
                    (bytes_concat
                      b"will not create hard link "
                      (around
                        (shell_escape_always_bytes name)
                        b" to directory "
                        (shell_escape_always_bytes earlier)))
              }
          }
      }
  }

-- The entry has its copy already. As GNU does, this speaks of the operand that it is in.
fn made_before (tree : Tree) (otherwise : Plan) : Plan =
  match tree {
    AsOperand ↦ otherwise;
    Below source name _ ↦
      match otherwise {
        Skip ↦ Refuse (into_itself source name);
        Refuse _ ↦ otherwise;
        RefuseOpened _ ↦ otherwise;
        WarnOnly _ ↦ otherwise;
        Create ↦ WarnOnly (named_again source Directory);
        Overwrite _ ↦ WarnOnly (named_again source Directory);
        Replace ↦ WarnOnly (named_again source Directory)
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

fn is_copy (tree : Tree) (entry : Entry) : Option Bytes =
  match tree {
    AsOperand ↦ None Bytes;
    Below source name identity ↦
      match same_file identity (entry_identity entry) {
        True ↦ Some Bytes (into_itself source name);
        False ↦ None Bytes
      }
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
reported with `File too large`, and the exit code would be 1. Under `ken run` a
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
        Ok entry ↦
          match entry_identity entry {
            MkIdentity _ _ inode ↦
              match inode {
                None ↦ 0;
                Some number ↦ number
              }
          }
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
      (tools : Tools) (line : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [Console] =
  match tools {
    MkTools _ manner _ _ ↦
      match manner {
        MkManner _ _ _ verbose _ ↦
          match verbose {
            False ↦ host_pure AFull Progress progress;
            True ↦
              host_bind
                AFull
                (Result IOError Unit)
                Progress
                (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout line))
                (λsent.
                  host_pure
                    AFull
                    Progress
                    (match progress {
                      MkProgress failed output taken written ↦
                        MkProgress failed (after_write sent output) taken written
                    }))
          }
      }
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
        (match progress {
          MkProgress failed output taken written ↦
            MkProgress (bool_or failure failed) (after_message output) taken written
        }))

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

fn cannot_set_mode (name : Bytes) (cause : IOError) : Bytes =
  bytes_concat b"cannot set the mode of " (because name cause)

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
  match progress {
    MkProgress failed output _ _ ↦
      match write_error_text output {
        Some problem ↦ complain problem;
        None ↦
          host_pure
            AFull
            ExitCode
            (match failed {
              True ↦ ExitCode.Failure 1;
              False ↦ ExitCode.Success
            })
      }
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
- **Another file can get the mode of the source** if another process puts it under
  the new name just before the mode is given, since Ken changes a mode by name. No
  octet is written then: the new file does not have the mode, and the tool stops.
  This takes the right to write to the directory of the copy.
- **A new file can be moved** after the tool has looked at its name for the last
  time. The octets go into the file wherever it is. It has its mode by then.
- **Someone who opened the new file while it was empty** can read what is written
  later. GNU creates the file with its final mode, so nobody can.
- **`-f`** removes whatever has the name at that moment.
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

- **Links and special files under `-r`.** A symbolic link, a named pipe, a socket
  or a device is reported by name and not copied, whether it is an operand or in
  the tree, and the exit is 1. GNU makes another one. With `-n` it is passed over
  without a message if something has the name of its copy, as in GNU. One that is
  named twice gets GNU's warning the second time. The rows have links and pipes.
- **Special files without `-r`** are not read and not written to. GNU does both,
  and waits for the other end of a pipe.
- **A directory in itself.** `cp -r d d/n` copies nothing. GNU copies a part first
  and then gives the same message. If a link is on the way to the source or to the
  copy, GNU's message can be another one: that it will not make a hard link. It is
  for `cp -r d lds/n`.
- **The mode of a new file** goes by reading where GNU goes by executing. So a
  mask that treats the two differently gives another mode: with mask 111, `cp x n`
  makes `n` 755, and GNU 644. With mask 400 it is 255, and GNU's 355.
- **Only paths under the working directory.** An absolute path, a path through
  `..` and a symbolic link that leads out of that directory fail with
  `Capability denied`.
- **Every other option is refused** as one that GNU does not know, `--help`
  included.
- **An existing file is not emptied first.** It is written over and then cut, so
  another process that reads it meanwhile sees new and old octets, and not a short
  file. The result is the same.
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

## Time

One run each with a debug build of `ken`, on a busy machine. The time is processor
time, and about 13 s of each run is checking the program.

| Source | Time | Peak memory |
|---|---|---|
| a file of 1 octet | 14 s | 85 MiB |
| a file of 1 MiB | 54 s | 140 MiB |
| a file of 4 MiB | 169 s | 141 MiB |
| a directory of 300 files of 1 octet | 201 s | 91 MiB |
| a tree of 100 levels | 89 s | 100 MiB |

Nearly all of the time for a large file is the interpreter's cost for each octet
of a buffer. It belongs to the runtime.

## Authoring findings

- **An open file cannot be given a mode.** `change_entry_mode` takes a path, so
  another file can get the mode. The tool can only find out afterwards, from the
  file that it holds.
- **No file can be created with a mode.** That is why the empty file gets its mode
  in a second step.
- **The native build.** `ken native-build` was stopped after 25 minutes, with no
  program and no diagnostic, as with `examples/mv` and `examples/head`. The cause is
  not known. The tool runs in the interpreter and makes no native claim.
- **Copied code.** The option loop, the names and the messages follow
  `examples/mv`, and the bound on the depth `examples/rm`. No catalog package holds
  an option parser, a walk over a tree, or a way to take a path apart and keep its
  spelling.
