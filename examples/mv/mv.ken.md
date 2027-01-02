# `mv`: rename files and directories

`mv` moves each SOURCE to DEST, or into DEST when that is a directory, as GNU
`mv` 9.7 does with `LC_ALL=C` when both are on one filesystem. Run it from the
directory that holds the files:

```sh
ken run examples/mv/mv.ken.md -- [OPTION]... SOURCE DEST
ken run examples/mv/mv.ken.md -- [OPTION]... SOURCE... DIRECTORY
ken run examples/mv/mv.ken.md -- [OPTION]... -t DIRECTORY SOURCE...
```

| Option | Effect |
|---|---|
| `-f`, `--force` | replace an existing file, which is also the default |
| `-n`, `--no-clobber` | leave an existing file alone, without a message |
| `-v`, `--verbose` | print a line for each move |
| `-T`, `--no-target-directory` | take DEST as a name even if it is a directory |
| `-t DIR`, `--target-directory=DIR` | move every SOURCE into DIR |
| `--help`, `--version` | print this tool's text and exit |

The last of `-f` and `-n` counts.

A move is one rename. The tool never copies, opens or removes a file, so a file
can only be lost by being replaced. Most of this program decides whether a
replacement is what was asked for.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [Where the sources go](#where-the-sources-go)
4. [One source](#one-source)
5. [When the destination exists](#when-the-destination-exists)
6. [The rename](#the-rename)
7. [Names](#names)
8. [Output and messages](#output-and-messages)
9. [Exit codes](#exit-codes)
10. [Checks that another process can overtake](#checks-that-another-process-can-overtake)
11. [Divergences from GNU](#divergences-from-gnu)
12. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`,
since a rename is a write, and moves files wherever its user may. `RootExecution
Allow` lets root run it. A rename acts on a link itself; the links on the way to
a name are followed. The environment matters for one name only: if
`POSIXLY_CORRECT` is there, even empty, the first operand ends the options.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority (file_metadata, rename_file)

import Capability.Filesystem.Path.Name (base_name)

import Capability.Filesystem.Path.Resolve
  (Answer, CannotTell, Fails, Follow, LastMayMiss, Name, Resolved, job_in, resolve, whole_text)

import Capability.Filesystem.TreeWalk (name_below, target_metadata)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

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
    ValueRule,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, complain, finish, finish_early, no_report, put_text)

import Capability.System.ErrorText (io_error_errno, io_error_text)

import Core.Classes.LawfulClasses
  (DecEq_instance_Bytes, bool_and, bool_not, bool_or, bytes_deceq_eq)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (contains, reverse)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env working ↦
          match read_options (first_operand_ends env) argv {
            Err ending ↦ finish_early FullAccess b"mv" ending;
            Ok settings ↦ mv_settled cap working settings
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-t` takes
the rest of its cluster or the next argument. The arguments are read in order.
The first `--help`, `--version` or refused option ends the reading, before
anything is moved.

GNU's other options are refused by name. Ignoring one of them would be worse
than refusing it: `-b` keeps a copy of what is replaced, `-i` asks first, and
`-u` keeps a newer file.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several, and every name that GNU knows is there. So a start never means
something here that it does not mean to GNU.

```ken
-- Whether to replace an existing file, whether to print the moves, whether
-- DEST is a name even if it is a directory, DIR, and the operands, newest
-- first.
data Settings = MkSettings Bool Bool Bool (Option Bytes) (List Bytes)

const no_settings : Settings = MkSettings True False False (None Bytes) (Nil Bytes)

data Switch = ReplaceSwitch | KeepSwitch | VerboseSwitch | ExactSwitch

-- The tool's own name for each option. `Unsupported` holds what the message shows.
data Meaning = Sets Switch | TakesDirectory | Unsupported Bytes | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (refused (Cons UInt8 (letter 'b' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-b")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--backup" (Nil Bytes))
        (ValueMayFollow b"")
        b"--backup")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'Z' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-Z")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--context" (Nil Bytes)) Valueless b"--context")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--debug" (Nil Bytes)) Valueless b"--debug")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--exchange" (Nil Bytes)) Valueless b"--exchange")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'f'
        Proved
        b"--force"
        Valueless
        b"replace existing files (default)"
        (Sets ReplaceSwitch))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'i' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-i")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--interactive" (Nil Bytes)) Valueless b"--interactive")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'n'
        Proved
        b"--no-clobber"
        Valueless
        b"leave existing files alone"
        (Sets KeepSwitch))
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--no-copy" (Nil Bytes)) Valueless b"--no-copy")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'T'
        Proved
        b"--no-target-directory"
        Valueless
        b"take DEST as a name, never as a directory"
        (Sets ExactSwitch))
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--strip-trailing-slashes" (Nil Bytes))
        Valueless
        b"--strip-trailing-slashes")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'S' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-S")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--suffix" (Nil Bytes))
        (ValueMustFollow b"")
        b"--suffix")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        't'
        Proved
        b"--target-directory"
        (ValueMustFollow b"DIR")
        b"move every SOURCE into DIR"
        TakesDirectory)
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'u' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-u")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--update" (Nil Bytes))
        (ValueMayFollow b"")
        b"--update")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'v'
        Proved
        b"--verbose"
        Valueless
        b"print each move"
        (Sets VerboseSwitch))
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning))))))))))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: mv [OPTION]... SOURCE DEST\n"
    (Cons Bytes b"       mv [OPTION]... SOURCE... DIRECTORY\n"
    (Cons Bytes b"       mv [OPTION]... -t DIRECTORY SOURCE...\n"
    (Cons Bytes b"Rename each SOURCE to DEST, or into DIRECTORY, on one filesystem.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))))

fn read_options (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described Meaning Settings b"mv" options posix after_argument no_settings argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand operand ↦ Ok Ending Settings (with_operand seen operand);
    ChosenOption meaning value ↦
      match meaning {
        Sets switch ↦ Ok Ending Settings (with_switch switch seen);
        TakesDirectory ↦
          match value {
            Some directory ↦ with_directory seen directory;
            -- Not reached: this option comes with a value, by its rule.
            None ↦ Ok Ending Settings seen
          };
        Unsupported shown ↦
          Err Ending Settings (Refusal (around b"unsupported option '" shown b"'"));
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"mv (Ken examples)\n")
      }
  }

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings replace verbose exact directory operands ↦
      match switch {
        ReplaceSwitch ↦ MkSettings True verbose exact directory operands;
        KeepSwitch ↦ MkSettings False verbose exact directory operands;
        VerboseSwitch ↦ MkSettings replace True exact directory operands;
        ExactSwitch ↦ MkSettings replace verbose True directory operands
      }
  }

fn with_directory (seen : Settings) (directory : Bytes) : Result Ending Settings =
  match seen {
    MkSettings replace verbose exact earlier operands ↦
      match earlier {
        Some _ ↦ Err Ending Settings (Refusal b"multiple target directories specified");
        None ↦
          Ok Ending Settings (MkSettings replace verbose exact (Some Bytes directory) operands)
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings replace verbose exact directory operands ↦
      MkSettings replace verbose exact directory (Cons Bytes operand operands)
  }
```

## Where the sources go

With `-T` the second operand is a name. With `-t`, or with more than two
operands, there must be a directory. With two operands the second one decides:
a directory takes the source in, and anything else is the new name.

A DEST that is a symbolic link is neither. GNU follows it, and moves `a` into
the directory that `ld` leads to. The tool sees only the link itself, so it
cannot tell that case from a link to a file, which GNU replaces. It refuses
both.

```ken
-- Replace existing files, print the moves, and the path of the working directory.
data Manner = MkManner Bool Bool Bytes

data Target = IntoDirectory Bytes | OntoName Bytes

proc mv_settled
      (cap : Cap FullAccess) (working : Bytes) (settings : Settings)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings replace verbose exact directory operands ↦
      match operands {
        Nil ↦ finish_early FullAccess b"mv" (misuse b"mv" b"missing file operand");
        Cons last earlier ↦
          match directory {
            Some into ↦
              match exact {
                True ↦
                  finish_early
                    FullAccess
                    b"mv"
                    (Refusal
                      b"cannot combine --target-directory (-t) and --no-target-directory (-T)");
                False ↦
                  mv_into
                    cap
                    (MkManner replace verbose working)
                    b"target directory "
                    into
                    (reverse Bytes operands)
              };
            None ↦
              mv_onto_last
                cap
                (MkManner replace verbose working)
                exact
                last
                (reverse Bytes earlier)
          }
      }
  }

proc mv_onto_last
      (cap : Cap FullAccess)
      (manner : Manner)
      (exact : Bool)
      (last : Bytes)
      (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match sources {
    Nil ↦
      finish_early
        FullAccess
        b"mv"
        (misuse
          b"mv"
          (bytes_concat
            b"missing destination file operand after "
            (shell_escape_always_bytes last)));
    Cons first more ↦
      match exact {
        True ↦
          match more {
            Nil ↦ mv_sources cap manner (OntoName last) sources nothing_done;
            Cons _ others ↦
              finish_early
                FullAccess
                b"mv"
                (misuse
                  b"mv"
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
            Cons _ _ ↦ mv_into cap manner b"target " last sources;
            Nil ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                ExitCode
                (examine_target cap last)
                (λfound.
                  mv_sources cap manner (two_operand_target last found) sources nothing_done)
          }
      }
  }

-- A DEST that leads to a directory is one to move into, also as a link. A DEST that
-- cannot be examined is reported after its source has been.
fn two_operand_target (last : Bytes) (found : Result IOError Entry) : Target =
  match found {
    Err _ ↦ OntoName last;
    Ok entry ↦
      match is_directory entry {
        True ↦ IntoDirectory last;
        False ↦ OntoName last
      }
  }

proc mv_into
      (cap : Cap FullAccess)
      (manner : Manner)
      (role : Bytes)
      (directory : Bytes)
      (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result IOError Entry)
    ExitCode
    (examine_target cap directory)
    (λfound.
      match directory_problem found {
        None ↦ mv_sources cap manner (IntoDirectory directory) sources nothing_done;
        Some cause ↦
          finish_early
            FullAccess
            b"mv"
            (Refusal
              (bytes_concat
                role
                (around (shell_escape_always_bytes directory) b": " (io_error_text cause))))
      })

fn directory_problem (found : Result IOError Entry) : Option IOError =
  match found {
    Err cause ↦ Some IOError cause;
    Ok entry ↦
      match entry_kind entry {
        Directory ↦ None IOError;
        Link ↦ Some IOError IOError.NotDirectory;
        Other ↦ Some IOError IOError.NotDirectory
      }
  }
```

## One source

The sources move in order. One that cannot move is reported, and the later ones
still do. For each source its own entry is examined first, then the destination.

The tool notes the names that it has moved into the directory, so that a later
source with the same name cannot replace the earlier one.

```ken
-- The names moved into the directory, and whether anything failed.
data Progress = MkProgress (List Bytes) Report

const nothing_done : Progress = MkProgress (Nil Bytes) no_report

proc mv_sources
      (cap : Cap FullAccess)
      (manner : Manner)
      (target : Target)
      (sources : List Bytes)
      (progress : Progress)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match sources {
    Nil ↦
      match progress {
        MkProgress _ report ↦ finish FullAccess b"mv" report
      };
    Cons source rest ↦
      host_bind
        FullAccess
        Progress
        ExitCode
        (mv_source cap manner target source progress)
        (λnext. mv_sources cap manner target rest next)
  }

proc mv_source
      (cap : Cap FullAccess)
      (manner : Manner)
      (target : Target)
      (source : Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Progress
    (examine_named cap source)
    (λfound.
      match found {
        Err cause ↦ fail (cannot_stat source cause) progress;
        Ok entry ↦
          match target {
            OntoName name ↦ mv_entry cap manner source entry name progress;
            IntoDirectory directory ↦
              mv_entry cap manner source entry (inside directory source) progress
          }
      })

proc mv_entry
      (cap : Cap FullAccess)
      (manner : Manner)
      (source : Bytes)
      (entry : Entry)
      (destination : Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result IOError Entry)
    Progress
    (examine cap destination)
    (λfound.
      match found {
        Err cause ↦
          match is_errno 2 cause {
            False ↦ fail (cannot_stat destination cause) progress;
            True ↦
              attempt
                cap
                manner
                source
                entry
                destination
                (new_name_problem source destination)
                progress
          };
        Ok existing ↦
          match keeps manner {
            True ↦ host_pure FullAccess Progress progress;
            False ↦
              host_bind
                FullAccess
                Bool
                Progress
                (leads_to cap manner source entry destination existing)
                (λsame.
                  attempt
                    cap
                    manner
                    source
                    entry
                    destination
                    (replacement_problem
                      source
                      entry
                      destination
                      existing
                      (bool_or same (same_file entry existing))
                      (moved_names progress))
                    progress)
          }
      })

fn keeps (manner : Manner) : Bool =
  match manner {
    MkManner replace _ _ ↦ bool_not replace
  }

fn moved_names (progress : Progress) : List Bytes =
  match progress {
    MkProgress names _ ↦ names
  }
```

A link may not replace the file that it leads to, for then the file would be gone and
the link would lead to itself. It may replace another name of that file. So
`leads_to` compares the paths without links of the two, by
`Capability.Filesystem.Path.Resolve`.

```ken
proc leads_to
      (cap : Cap FullAccess)
      (manner : Manner)
      (source : Bytes)
      (entry : Entry)
      (destination : Bytes)
      (existing : Entry)
    : HostIO FullAccess Bool
    visits [FS] =
  match bool_and (is_link entry) (bool_not (is_link existing)) {
    False ↦ host_pure FullAccess Bool False;
    True ↦
      match manner {
        MkManner _ _ working ↦
          host_bind
            FullAccess
            (Option Bytes)
            Bool
            (place_of cap working source)
            (λled.
              host_bind
                FullAccess
                (Option Bytes)
                Bool
                (place_of cap working destination)
                (λthere.
                  host_pure
                    FullAccess
                    Bool
                    (match led {
                      None ↦ False;
                      Some one ↦
                        match there {
                          None ↦ False;
                          Some other ↦ bytes_deceq_eq one other
                        }
                    })))
      }
  }

proc place_of
      (cap : Cap FullAccess) (working : Bytes) (path : Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  host_bind
    FullAccess
    Answer
    (Option Bytes)
    (resolve FullAccess (job_in FullAccess cap LastMayMiss working) Follow path)
    (λanswer.
      host_pure
        FullAccess
        (Option Bytes)
        (match answer {
          Resolved place _ ↦ Some Bytes (whole_text (reverse Name place));
          Fails _ ↦ None Bytes;
          CannotTell ↦ None Bytes
        }))
```

`examine` asks the host for an entry without following a final link, and
`examine_target` for what a DEST leads to. The host takes an empty path as the
working directory. GNU says that no such file exists, except for a DEST, where
it treats the empty name as a directory that is in the way. So `examine_named`
answers for an empty source itself, and a DEST goes to the host as it is.

All that the tool needs of `FileMetadata` is read in `entry_of`.

```ken
data EntryKind = Directory | Link | Other

-- The kind, the device's two numbers, and the inode's if the host has it.
data Entry = MkEntry EntryKind Int Int (Option Int)

fn entry_of (metadata : FileMetadata) : Entry =
  match metadata {
    FileMetadata.MkFileMetadata _ kind _ _ major minor inode _ _ _ _ _ _ _ _ _ _ ↦
      MkEntry
        (match kind {
          FileKind.KDirectory ↦ Directory;
          FileKind.KSymlink ↦ Link;
          FileKind.KFile ↦ Other;
          FileKind.KOther ↦ Other;
          FileKind.KFifo ↦ Other;
          FileKind.KSocket ↦ Other;
          FileKind.KBlockDevice ↦ Other;
          FileKind.KCharDevice ↦ Other
        })
        major
        minor
        inode
  }

fn entry_kind (entry : Entry) : EntryKind =
  match entry {
    MkEntry kind _ _ _ ↦ kind
  }

proc examine_named
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match path {
    b"" ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    _ ↦ examine cap path
  }

proc examine_target
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileMetadata)
    (Result IOError Entry)
    (target_metadata FullAccess cap path)
    (λobserved.
      host_pure
        FullAccess
        (Result IOError Entry)
        (match observed {
          Ok metadata ↦ Ok IOError Entry (entry_of metadata);
          Err cause ↦ Err IOError Entry cause
        }))

proc examine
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

fn cause_of (failure : FileError) : IOError =
  match failure {
    MkFileError _ _ cause ↦ cause
  }
```

## When the destination exists

With `-n` the source stays where it is, and that is all. Otherwise each of
these stops the move, in this order:

1. **Source and destination are the same file.** The device and inode numbers
   decide, not the names, because `a` and `./a` are the same file and so are two
   hard links. The kernel would rename one link to the other by doing nothing
   and calling it a success. A symbolic link that leads to the destination counts
   as the same file too. Any other link is replaced, or replaces, as a file.
2. **One is a directory and the other is not.**
3. **This run has just put a file there.** An empty directory may be replaced,
   since nothing in it can be lost, and the kernel refuses for a full one.

```ken
fn replacement_problem
      (source : Bytes)
      (entry : Entry)
      (destination : Bytes)
      (existing : Entry)
      (same : Bool)
      (moved : List Bytes)
    : Option Bytes =
  match same {
    True ↦
      Some
        Bytes
        (bytes_concat
          (around
            (shell_escape_always_bytes source)
            b" and "
            (shell_escape_always_bytes destination))
          b" are the same file");
    False ↦
      match is_directory entry {
        True ↦
          match is_directory existing {
            False ↦
              Some
                Bytes
                (bytes_concat
                  b"cannot overwrite non-directory "
                  (around
                    (shell_escape_always_bytes destination)
                    b" with directory "
                    (shell_escape_always_bytes source)));
            True ↦ busy_problem source destination
          };
        False ↦
          match is_directory existing {
            True ↦
              Some
                Bytes
                (bytes_concat
                  b"cannot overwrite directory "
                  (around
                    (shell_escape_always_bytes destination)
                    b" with non-directory "
                    (shell_escape_always_bytes source)));
            False ↦
              match contains Bytes DecEq_instance_Bytes (own_name source) moved {
                False ↦ None Bytes;
                True ↦
                  Some
                    Bytes
                    (bytes_concat
                      b"will not overwrite just-created "
                      (around
                        (shell_escape_always_bytes destination)
                        b" with "
                        (shell_escape_always_bytes source)))
              }
          }
      }
  }

fn is_directory (entry : Entry) : Bool =
  match entry_kind entry {
    Directory ↦ True;
    Link ↦ False;
    Other ↦ False
  }

fn is_link (entry : Entry) : Bool =
  match entry_kind entry {
    Directory ↦ False;
    Link ↦ True;
    Other ↦ False
  }

-- Without an inode number the answer is no. If they are one file after all,
-- the kernel's rename does nothing.
fn same_file (left : Entry) (right : Entry) : Bool =
  match left {
    MkEntry _ left_major left_minor left_inode ↦
      match right {
        MkEntry _ right_major right_minor right_inode ↦
          match left_inode {
            None ↦ False;
            Some left_number ↦
              match right_inode {
                None ↦ False;
                Some right_number ↦
                  bool_and
                    (eq_int left_number right_number)
                    (bool_and (eq_int left_major right_major) (eq_int left_minor right_minor))
              }
          }
      }
  }
```

A path that ends in `.` names a directory through its own entry, which the
kernel does not rename. It answers `EBUSY`. The host has a check of its own for
such a path and answers `EINVAL`, which means something else to a rename, so the
tool answers for the kernel.

```ken
fn busy_problem (source : Bytes) (destination : Bytes) : Option Bytes =
  match bool_or (names_itself source) (names_itself destination) {
    False ↦ None Bytes;
    True ↦ Some Bytes (cannot_move source destination device_busy)
  }

fn new_name_problem (source : Bytes) (destination : Bytes) : Option Bytes =
  match names_itself destination {
    True ↦ Some Bytes (cannot_move source destination IOError.NotFound);
    False ↦ busy_problem source destination
  }

fn names_itself (path : Bytes) : Bool =
  match own_name path {
    b"" ↦ True;
    b"." ↦ True;
    _ ↦ False
  }

const device_busy : IOError = IOError.Other 16
```

## The rename

The kernel makes the last decisions: whether the directories can be written,
whether both are on one filesystem, whether a directory in the way is empty, and
whether a directory would end up inside itself. A rename happens as a whole or
not at all, so a failure leaves both names as they were.

```ken
-- Reports the problem, or renames and notes what happened.
proc attempt
      (cap : Cap FullAccess)
      (manner : Manner)
      (source : Bytes)
      (entry : Entry)
      (destination : Bytes)
      (problem : Option Bytes)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match problem {
    Some message ↦ fail message progress;
    None ↦
      host_bind
        FullAccess
        (Result FileError Unit)
        Progress
        (host_fs
          FullAccess
          (Result FileError Unit)
          (rename_file FullAccess cap source destination))
        (λrenamed.
          match renamed {
            Err failure ↦
              fail (rename_problem source entry destination (cause_of failure)) progress;
            Ok _ ↦ announce manner source destination (with_moved (own_name source) progress)
          })
  }

fn with_moved (name : Bytes) (progress : Progress) : Progress =
  match progress {
    MkProgress names report ↦ MkProgress (Cons Bytes name names) report
  }

fn rename_problem
      (source : Bytes) (entry : Entry) (destination : Bytes) (cause : IOError)
    : Bytes =
  match blames_destination cause {
    True ↦ cannot_overwrite destination cause;
    False ↦
      match bool_and (is_errno 22 cause) (is_directory entry) {
        True ↦
          bytes_concat
            b"cannot move "
            (around
              (shell_escape_always_bytes source)
              b" to a subdirectory of itself, "
              (shell_escape_always_bytes destination));
        False ↦ cannot_move source destination cause
      }
  }

fn is_errno (number : Int) (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }
```

The message for a failure depends on the reason alone, except for a directory
that would end up inside itself. For seven reasons GNU takes the fault to be the
destination's and names only that, also where nothing is there yet:

| Errno | Reason |
|---|---|
| 17 | `File exists` |
| 21 | `Is a directory` |
| 26 | `Text file busy` |
| 28 | `No space left on device` |
| 31 | `Too many links` |
| 39 | `Directory not empty` |
| 122 | `Disk quota exceeded` |

```ken
fn blames_destination (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦
      match errno {
        17 ↦ True;
        21 ↦ True;
        26 ↦ True;
        28 ↦ True;
        31 ↦ True;
        39 ↦ True;
        122 ↦ True;
        _ ↦ False
      }
  }
```

A test can bring about only one of the seven with a real rename, so a law states
the message for each of them, whatever the names and the kind of source. The
other four laws are for reasons that name both.

```ken
const text_busy : IOError = IOError.Other 26

const no_space : IOError = IOError.Other 28

const many_links : IOError = IOError.Other 31

const over_quota : IOError = IOError.Other 122

const input_output : IOError = IOError.Other 5

const read_only : IOError = IOError.Other 30

theorem rename_exists
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination IOError.AlreadyExists)
        (cannot_overwrite destination IOError.AlreadyExists) =
  Refl

theorem rename_is_directory
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination IOError.IsDirectory)
        (cannot_overwrite destination IOError.IsDirectory) =
  Refl

theorem rename_not_empty
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination IOError.NotEmpty)
        (cannot_overwrite destination IOError.NotEmpty) =
  Refl

theorem rename_text_busy
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination text_busy)
        (cannot_overwrite destination text_busy) =
  Refl

theorem rename_no_space
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination no_space)
        (cannot_overwrite destination no_space) =
  Refl

theorem rename_many_links
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination many_links)
        (cannot_overwrite destination many_links) =
  Refl

theorem rename_over_quota
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination over_quota)
        (cannot_overwrite destination over_quota) =
  Refl

theorem rename_input_output
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination input_output)
        (cannot_move source destination input_output) =
  Refl

theorem rename_no_permission
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination IOError.PermissionDenied)
        (cannot_move source destination IOError.PermissionDenied) =
  Refl

theorem rename_busy
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination device_busy)
        (cannot_move source destination device_busy) =
  Refl

theorem rename_read_only
      (source : Bytes) (entry : Entry) (destination : Bytes)
    : Equal Bytes
        (rename_problem source entry destination read_only)
        (cannot_move source destination read_only) =
  Refl
```

## Names

The name inside a directory is the directory without the slashes at its end, a
slash, and the last component of the source. The rest stays as it was typed, so
`mv a d/.` moves `a` to `d/./a`, and the messages say so.

```ken
fn inside (directory : Bytes) (source : Bytes) : Bytes = name_below directory (own_name source)

-- The last component, or nothing for a path of slashes only.
fn own_name (path : Bytes) : Bytes =
  match base_name path {
    b"/" ↦ b"";
    _ ↦ base_name path
  }
```

## Output and messages

Every name in a message or a `-v` line is quoted as a shell word. A failed write
of a `-v` line does not stop the moves. It is reported at the end, with the reason
only if no message came after the last lost line.

```ken
proc announce
      (manner : Manner) (source : Bytes) (destination : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match manner {
    MkManner _ verbose _ ↦
      match verbose {
        False ↦ host_pure FullAccess Progress progress;
        True ↦
          with_report
            (put_text
              FullAccess
              (bytes_concat
                b"renamed "
                (bytes_concat
                  (around
                    (shell_escape_always_bytes source)
                    b" -> "
                    (shell_escape_always_bytes destination))
                  b"\n")))
            progress
      }
  }

proc fail
      (message : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  with_report (complain FullAccess b"mv" message) progress

-- What writing does to the report, with the names kept.
proc with_report
      (writes : Report → HostIO FullAccess Report) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  match progress {
    MkProgress names report ↦
      host_bind
        FullAccess
        Report
        Progress
        (writes report)
        (λlater. host_pure FullAccess Progress (MkProgress names later))
  }

fn cannot_stat (path : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    b"cannot stat "
    (around (shell_escape_always_bytes path) b": " (io_error_text cause))

fn cannot_overwrite (destination : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    b"cannot overwrite "
    (around (shell_escape_always_bytes destination) b": " (io_error_text cause))

fn cannot_move (source : Bytes) (destination : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (bytes_concat
      b"cannot move "
      (around
        (shell_escape_always_bytes source)
        b" to "
        (shell_escape_always_bytes destination)))
    (bytes_concat b": " (io_error_text cause))
```

## Exit codes

- **0:** Every source moved, or stayed because of `-n`. Or `--help` or
  `--version` was printed.
- **1:** An option or operand was refused, a source did not move, or standard
  output refused a write. The other sources have moved.

These are GNU's codes.

`Capability.Process.Report` gives the code.

## Checks that another process can overtake

The host has no operation that renames only if a condition still holds. So the
tool looks first and renames afterwards, and another process can change a name
in between. What can be lost then is always the file that the rename replaces:

- **`-n`.** A file that appears under the destination name after the check is
  replaced, and its contents are gone unless it has another link. With the
  rename held back for four seconds, that is what happened, and the exit was 0.
  This is the one to know about, since `-n` is asked for to prevent exactly
  that. GNU asks the kernel to refuse instead (`RENAME_NOREPLACE`), which no
  other process can overtake.
- **The just-created check.** It goes by names. If another process renames the
  file that this run has put in the directory and puts its own there, the tool
  still refuses and nothing is lost. If the name is free at the check and taken
  before the rename, the newcomer is replaced as under `-n`.
- **The link check.** A link that takes the source's name or the destination's
  after the check is moved or replaced itself. If SOURCE becomes a link that
  leads to the destination by then, the file goes and the link leads to itself.
  Its contents are gone unless it has another name. GNU looks first and renames
  afterwards too.
- **The directories on the way.** If one of them becomes a link, the rename goes
  where that leads. GNU names its paths in the same way.
- **The same-file check.** If the names become links to one file after the check,
  the rename does nothing, and the tool says that it moved. Nothing is lost.

The other checks cannot lose a file. The kernel itself refuses to put a
directory over a file, a file over a directory, anything over a full directory,
or a directory into itself.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **Another filesystem.** The move is refused with `Invalid cross-device link`.
  GNU copies the file and removes the original.
- **Options.** `-b`, `-i`, `-u`, `-S`, `-Z`, `--backup`, `--context`, `--debug`,
  `--exchange`, `--interactive`, `--no-copy`, `--strip-trailing-slashes`,
  `--suffix` and `--update` are refused by name, before anything moves.
- **No question.** Without `-f`, GNU asks before it replaces a file that it cannot
  write when standard input is a terminal. This tool never asks. It replaces the
  file, as GNU does when standard input is not a terminal, and for root.
- **A pipe whose reader has gone.** Both make every move. GNU is then ended by
  SIGPIPE. `ken` ignores that signal, so the tool exits with 1. Neither prints
  anything about it.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **A path that ends in `.`, moved to a missing directory,** is reported as
  `Device or resource busy`. GNU says `No such file or directory`.
- **A directory named twice that cannot be moved.** `mv d/ d ld`, where `ld` leads to
  `d`, says twice `cannot move 'd' to a subdirectory of itself, 'ld/d'`. GNU has a
  warning the second time, `source directory 'd' specified more than once`.
- **A link that has just been moved into the directory it leads to.** After that
  move, `mv -t ld ld d` says `cannot move 'd' to 'ld/d': No such file or
  directory`. GNU says `cannot move 'd' to a subdirectory of itself, 'ld/d'`.
- **`--help` and `--version`** print this tool's own text.

## Authoring findings

- **No rename that refuses to replace.** Linux has one, and `-n` needs it to be
  safe beside another process.
- **The tool builds natively.** `ken native-build` took 49 s of processor time. The
  program equals `ken run` in exit status and output, and in the files it leaves,
  for 12 command lines: a new name, one and two SOURCEs into a directory, `-n`, `-v`,
  absolute paths, one with `..`, a link to a directory, and four errors. No move
  between two file systems was tried. The rows of this tool's test run it under
  `ken run` only.
