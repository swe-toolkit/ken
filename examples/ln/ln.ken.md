# `ln`: give files a second name, or make symbolic links

`ln` makes links as GNU `ln` 9.7 does with `LC_ALL=C`. Run it from the directory
that holds the files:

```sh
ken run examples/ln/ln.ken.md -- [OPTION]... TARGET
ken run examples/ln/ln.ken.md -- [OPTION]... TARGET LINK
ken run examples/ln/ln.ken.md -- [OPTION]... TARGET... DIRECTORY
ken run examples/ln/ln.ken.md -- [OPTION]... -t DIRECTORY TARGET...
```

Without an option, `ln f n` gives the file `f` the second name `n`. This is a
hard link: both names are equal, and the file stays until the last one is
removed. `ln -s f n` makes a symbolic link, a small file of its own that holds
the text `f`. One TARGET alone gets its link in the working directory.

| Option | Effect |
|---|---|
| `-s`, `--symbolic` | make symbolic links |
| `-f`, `--force` | replace what has the name of a link already |
| `-n`, `--no-dereference` | take LINK as a name if it is a link to a directory |
| `-T`, `--no-target-directory` | take LINK as a name even if it is a directory |
| `-t DIR`, `--target-directory=DIR` | make every link in DIR |
| `-L`, `--logical` | link to the file that a symbolic link TARGET leads to |
| `-P`, `--physical` | link to the symbolic link itself, which is also the default |
| `-v`, `--verbose` | print a line for each link |
| `--help`, `--version` | print this tool's text and exit |

The last of `-L` and `-P` counts, and `-s` ignores both.

**Without `-f` nothing is ever replaced.** With `-f` the old entry stays until
the new link is in its place.

## Contents

1. [The program](#the-program)
2. [Options and operands](#options-and-operands)
3. [Where the links go](#where-the-links-go)
4. [One link](#one-link)
5. [When a link was not made](#when-a-link-was-not-made)
6. [Replacing an entry](#replacing-an-entry)
7. [Whether two names are the same file](#whether-two-names-are-the-same-file)
8. [What a name is](#what-a-name-is)
9. [Messages](#messages)
10. [Output](#output)
11. [Exit codes](#exit-codes)
12. [What another process can overtake](#what-another-process-can-overtake)
13. [Divergences from GNU](#divergences-from-gnu)
14. [Authoring findings](#authoring-findings)

## The program

The tool may make a link wherever its user may. `FollowWithinScope` lets the
host go through a link on the way to a name, as in `ln f linkdir/n`. `Entropy`
is for the [spare name](#replacing-an-entry) that `-f` needs.

DIR of `-t` is looked at first. GNU does that while it reads the options, so a
missing DIR is reported before a wrong option that comes after it.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority
  (create_hard_link, create_symbolic_link, file_metadata, remove_file, rename_file)

import Capability.Filesystem.Path.Name (base_name, dir_name)

import Capability.Filesystem.Path.Resolve
  (Answer, CannotTell, Fails, Follow, LastMayMiss, Name, Resolved, job_in, resolve, whole_text)

import Capability.Filesystem.TreeWalk (name_below, target_metadata)

import Capability.Process.Exit (host_bind, host_entropy, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    MkReading,
    OwnText,
    Reading,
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
    read_described_up_to_ending)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, put_text, stop)

import Capability.System.Entropy (random_bytes)

import Capability.System.ErrorText (io_error_errno, io_error_text)

import Core.Classes.LawfulClasses (DecEq_instance_Bytes, bool_and, bytes_deceq_eq)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (contains, map, reverse)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind, metadata_links)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

-- What stays the same for the whole run: the right to act, the path of the
-- working directory, and how to make links.
data Run = MkRun (Cap FullAccess) Bytes Manner

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env working ↦
          match read_options (first_operand_ends env) argv {
            MkReading settings ending ↦
              match settings {
                MkSettings manner directory operands ↦
                  host_bind
                    FullAccess
                    (Option Bytes)
                    ExitCode
                    (directory_problem cap directory)
                    (λproblem.
                      match problem {
                        Some text ↦ stop FullAccess b"ln" text;
                        None ↦
                          match ending {
                            Some reason ↦ finish_early FullAccess b"ln" reason;
                            None ↦ make_links (MkRun cap working manner) directory operands
                          }
                      })
              }
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. If
`POSIXLY_CORRECT` is set, even to nothing, the first operand ends them. A lone
`-` and an empty argument are operands. Letters may share a cluster, and `-t`
takes the rest of its cluster or the next argument.

GNU's other options are refused by name, before anything is made. Ignoring one
would be worse: `-b` keeps a copy of what is replaced, `-i` asks first, and `-r`
changes the text of the link.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several, and every name that GNU knows is there. So a start never means
something here that it does not mean to GNU. If an argument ends the run, the
reader also gives the settings before it, since DIR of an earlier `-t` is looked
at first.

```ken
-- Symbolic links, replace, follow a TARGET, LINK is a name, a LINK that is a
-- link is a name, print the links.
data Manner = MkManner Bool Bool Bool Bool Bool Bool

-- DIR, and the operands, newest first.
data Settings = MkSettings Manner (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings (MkManner False False False False False False) (None Bytes) (Nil Bytes)

data Switch =
  SymbolicSwitch
  | ReplaceSwitch
  | LogicalSwitch
  | PhysicalSwitch
  | ExactSwitch
  | NoFollowSwitch
  | VerboseSwitch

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
      (refused (Cons UInt8 (letter 'd' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-d")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'F' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-F")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--directory" (Nil Bytes)) Valueless b"--directory")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'n'
        Proved
        b"--no-dereference"
        Valueless
        b"take LINK as a name if it is a link"
        (Sets NoFollowSwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'T'
        Proved
        b"--no-target-directory"
        Valueless
        b"take LINK as a name, never as a directory"
        (Sets ExactSwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'f'
        Proved
        b"--force"
        Valueless
        b"replace what has the name already"
        (Sets ReplaceSwitch))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'i' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-i")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--interactive" (Nil Bytes)) Valueless b"--interactive")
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
        b"make every link in DIR"
        TakesDirectory)
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'L'
        Proved
        b"--logical"
        Valueless
        b"link to what a TARGET link leads to"
        (Sets LogicalSwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'P'
        Proved
        b"--physical"
        Valueless
        b"link to a TARGET link itself (default)"
        (Sets PhysicalSwitch))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'r' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-r")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--relative" (Nil Bytes)) Valueless b"--relative")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        's'
        Proved
        b"--symbolic"
        Valueless
        b"make symbolic links instead"
        (Sets SymbolicSwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'v'
        Proved
        b"--verbose"
        Valueless
        b"print each link"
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
    (Cons Bytes b"usage: ln [OPTION]... TARGET\n"
    (Cons Bytes b"       ln [OPTION]... TARGET LINK\n"
    (Cons Bytes b"       ln [OPTION]... TARGET... DIRECTORY\n"
    (Cons Bytes b"       ln [OPTION]... -t DIRECTORY TARGET...\n"
    (Cons Bytes b"Give each TARGET a second name: LINK, or its own name in DIRECTORY\n"
    (Cons Bytes b"or in the working directory.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))))))

fn read_options (posix : Bool) (argv : List Bytes) : Reading Settings =
  read_described_up_to_ending
    Meaning
    Settings
    b"ln"
    options
    posix
    after_argument
    no_settings
    argv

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
        PrintsVersion ↦ Err Ending Settings (OwnText b"ln (Ken examples)\n")
      }
  }

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings manner directory operands ↦
      MkSettings (switched switch manner) directory operands
  }

fn switched (switch : Switch) (manner : Manner) : Manner =
  match manner {
    MkManner symbolic replace logical exact no_follow verbose ↦
      match switch {
        SymbolicSwitch ↦ MkManner True replace logical exact no_follow verbose;
        ReplaceSwitch ↦ MkManner symbolic True logical exact no_follow verbose;
        LogicalSwitch ↦ MkManner symbolic replace True exact no_follow verbose;
        PhysicalSwitch ↦ MkManner symbolic replace False exact no_follow verbose;
        ExactSwitch ↦ MkManner symbolic replace logical True no_follow verbose;
        NoFollowSwitch ↦ MkManner symbolic replace logical exact True verbose;
        VerboseSwitch ↦ MkManner symbolic replace logical exact no_follow True
      }
  }

fn with_directory (seen : Settings) (directory : Bytes) : Result Ending Settings =
  match seen {
    MkSettings manner earlier operands ↦
      match earlier {
        Some _ ↦ Err Ending Settings (Refusal b"multiple target directories specified");
        None ↦ Ok Ending Settings (MkSettings manner (Some Bytes directory) operands)
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings manner directory operands ↦
      MkSettings manner directory (Cons Bytes operand operands)
  }
```

## Where the links go

With one TARGET the link goes into the working directory. With `-t`, or with more
than two operands, there must be a directory. With `-T` the second operand is a
name.

With two operands and no `-T`, LINK is tried as a new name first. Only if
something has that name already, the tool looks whether it is a directory for the
link. With `-n` a link to a directory is not taken for one. But a slash at its
end, as in `ld/`, always asks for the directory.

```ken
data Target = Into Bytes | Onto Bytes | OntoOrInto Bytes

-- The name of a new link: an operand, or a name in a directory.
data Spot = Given Bytes | Within Bytes Bytes

-- What `-t` says of its DIR, if that is none.
proc directory_problem
      (cap : Cap FullAccess) (directory : Option Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match directory {
    None ↦ host_pure FullAccess (Option Bytes) (None Bytes);
    Some path ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        (Option Bytes)
        (follow cap path)
        (λfound.
          host_pure
            FullAccess
            (Option Bytes)
            (match found {
              Err cause ↦ Some Bytes (cannot_access path cause);
              Ok entry ↦
                match is_directory entry {
                  True ↦ None Bytes;
                  False ↦
                    Some
                      Bytes
                      (around
                        b"target "
                        (shell_escape_always_bytes path)
                        b" is not a directory")
                }
            }))
  }

proc make_links
      (run : Run) (directory : Option Bytes) (operands : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match operands {
    Nil ↦ finish_early FullAccess b"ln" (misuse b"ln" b"missing file operand");
    Cons last earlier ↦
      match is_exact run {
        True ↦
          match directory {
            Some _ ↦
              finish_early
                FullAccess
                b"ln"
                (Refusal b"cannot combine --target-directory and --no-target-directory");
            None ↦ link_exactly run (reverse Bytes operands)
          };
        False ↦
          match directory {
            Some into ↦ link_into run into (reverse Bytes operands);
            None ↦
              match earlier {
                Nil ↦ link_all run (Into b".") operands nothing_done;
                Cons _ more ↦
                  match more {
                    Nil ↦ link_all run (OntoOrInto last) earlier nothing_done;
                    Cons _ _ ↦ link_into run last (reverse Bytes earlier)
                  }
              }
          }
      }
  }

-- With `-T` there are two operands.
proc link_exactly
      (run : Run) (operands : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match operands {
    Nil ↦ finish_early FullAccess b"ln" (misuse b"ln" b"missing file operand");
    Cons source rest ↦
      match rest {
        Nil ↦
          finish_early
            FullAccess
            b"ln"
            (misuse
              b"ln"
              (bytes_concat
                b"missing destination file operand after "
                (shell_escape_always_bytes source)));
        Cons name more ↦
          match more {
            Nil ↦ link_all run (Onto name) (Cons Bytes source (Nil Bytes)) nothing_done;
            Cons extra _ ↦
              finish_early
                FullAccess
                b"ln"
                (misuse
                  b"ln"
                  (bytes_concat b"extra operand " (shell_escape_always_bytes extra)))
          }
      }
  }

proc link_into
      (run : Run) (directory : Bytes) (sources : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result IOError Entry)
    ExitCode
    (examine_target run directory)
    (λfound.
      let no_directory : IOError → HostIO FullAccess ExitCode =
        λcause.
          stop
            FullAccess
            b"ln"
            (because (bytes_concat b"target " (shell_escape_always_bytes directory)) cause)
      in
        match found {
          Err cause ↦ no_directory cause;
          Ok entry ↦
            match is_directory entry {
              False ↦ no_directory IOError.NotDirectory;
              True ↦ link_all run (Into directory) sources nothing_done
            }
        })

-- With `-n` the entry itself counts, and not what it leads to.
proc examine_target
      (run : Run) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match run {
    MkRun cap _ manner ↦
      match manner {
        MkManner _ _ _ _ no_follow _ ↦
          match no_follow {
            True ↦ examine cap (Given path);
            False ↦ follow cap path
          }
      }
  }

fn is_exact (run : Run) : Bool =
  match run {
    MkRun _ _ manner ↦
      match manner {
        MkManner _ _ _ exact _ _ ↦ exact
      }
  }

fn is_symbolic (run : Run) : Bool =
  match run {
    MkRun _ _ manner ↦
      match manner {
        MkManner symbolic _ _ _ _ _ ↦ symbolic
      }
  }
```

## One link

The links are made in order. One that cannot be made is reported, and the later
ones still are.

**The tool does not look before it makes a link.** The host makes one only if
the name is free, and it does both in one step. So without `-f` no other process
can slip an entry in between.

With `-L` the tool first follows TARGET, since the host gives a second name only
to the entry that a path names.

```ken
-- The hard links made in the directory, and whether anything failed.
data Progress = MkProgress (List Bytes) Report

const nothing_done : Progress = MkProgress (Nil Bytes) no_report

proc link_all
      (run : Run) (target : Target) (sources : List Bytes) (progress : Progress)
    : HostIO FullAccess ExitCode
    visits [FS, Console, Entropy] =
  match sources {
    Nil ↦
      match progress {
        MkProgress _ report ↦ finish FullAccess b"ln" report
      };
    Cons source rest ↦
      host_bind
        FullAccess
        Progress
        ExitCode
        (link_one run target source progress)
        (λnext. link_all run target rest next)
  }

proc link_one
      (run : Run) (target : Target) (source : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result Bytes Bytes)
    Progress
    (file_to_link run source)
    (λready.
      match ready {
        Err message ↦ fail message progress;
        Ok existing ↦
          match target {
            Into directory ↦
              attempt run source existing (Within directory (own_name source)) progress;
            Onto name ↦ attempt run source existing (Given name) progress;
            OntoOrInto name ↦
              host_bind
                FullAccess
                (Result IOError Unit)
                Progress
                (make run existing (Given name))
                (λmade. onto_or_into run source existing name made progress)
          }
      })

proc onto_or_into
      (run : Run)
      (source : Bytes)
      (existing : Bytes)
      (name : Bytes)
      (made : Result IOError Unit)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  match made {
    Ok _ ↦ announce run source (Given name) progress;
    Err cause ↦
      match is_errno 17 cause {
        False ↦ recover run source existing (Given name) cause progress;
        True ↦
          host_bind
            FullAccess
            (Result IOError Entry)
            Progress
            (examine_target run name)
            (λfound.
              match found {
                Ok entry ↦
                  match is_directory entry {
                    True ↦ attempt run source existing (Within name (own_name source)) progress;
                    False ↦ recover run source existing (Given name) cause progress
                  };
                Err _ ↦ recover run source existing (Given name) cause progress
              })
      }
  }

proc attempt
      (run : Run) (source : Bytes) (existing : Bytes) (spot : Spot) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Progress
    (make run existing spot)
    (λmade.
      match made {
        Ok _ ↦ announce run source spot progress;
        Err cause ↦ recover run source existing spot cause progress
      })

-- The text of a symbolic link, or the path for a second name. The error is a
-- message.
proc file_to_link
      (run : Run) (source : Bytes)
    : HostIO FullAccess (Result Bytes Bytes)
    visits [FS] =
  match run {
    MkRun cap working manner ↦
      match manner {
        MkManner symbolic _ logical _ _ _ ↦
          match symbolic {
            True ↦ host_pure FullAccess (Result Bytes Bytes) (Ok Bytes Bytes source);
            False ↦
              match unusable source {
                Some cause ↦
                  host_pure
                    FullAccess
                    (Result Bytes Bytes)
                    (Err Bytes Bytes (cannot_access source cause));
                None ↦
                  match logical {
                    False ↦ host_pure FullAccess (Result Bytes Bytes) (Ok Bytes Bytes source);
                    True ↦ file_behind cap working source
                  }
              }
          }
      }
  }

-- The host is asked first, as it gives the reasons that GNU gives.
proc file_behind
      (cap : Cap FullAccess) (working : Bytes) (source : Bytes)
    : HostIO FullAccess (Result Bytes Bytes)
    visits [FS] =
  let refused : Bytes → HostIO FullAccess (Result Bytes Bytes) =
    λmessage. host_pure FullAccess (Result Bytes Bytes) (Err Bytes Bytes message)
  in
    host_bind
      FullAccess
      (Result IOError Entry)
      (Result Bytes Bytes)
      (follow cap source)
      (λfound.
        match found {
          Err cause ↦ refused (cannot_access source cause);
          Ok entry ↦
            match is_directory entry {
              True ↦ refused (no_link_to_directory source);
              False ↦
                host_bind
                  FullAccess
                  Answer
                  (Result Bytes Bytes)
                  (resolve FullAccess (job_in FullAccess cap LastMayMiss working) Follow source)
                  (λanswer.
                    match answer {
                      Resolved place _ ↦
                        host_pure
                          FullAccess
                          (Result Bytes Bytes)
                          (Ok Bytes Bytes (whole_text (reverse Name place)));
                      Fails cause ↦ refused (cannot_access source cause);
                      CannotTell ↦ refused (cannot_access source IOError.CapabilityDenied)
                    })
            }
        })

-- Makes the link if the name is free.
proc make
      (run : Run) (existing : Bytes) (spot : Spot)
    : HostIO FullAccess (Result IOError Unit)
    visits [FS] =
  let answer : Result IOError Unit → HostIO FullAccess (Result IOError Unit) =
    λmade. host_pure FullAccess (Result IOError Unit) made
  in
    match run {
      MkRun cap _ _ ↦
        match no_new_name spot {
          Some cause ↦ answer (Err IOError Unit cause);
          None ↦
            match names_a_directory (spelled spot) {
              True ↦
                host_bind
                  FullAccess
                  (Result IOError Entry)
                  (Result IOError Unit)
                  (target_entry cap (spelled spot))
                  (λfound.
                    match found {
                      Err cause ↦ answer (Err IOError Unit cause);
                      Ok _ ↦ answer (Err IOError Unit IOError.AlreadyExists)
                    });
              False ↦
                host_bind
                  FullAccess
                  (Result FileError Unit)
                  (Result IOError Unit)
                  (host_fs
                    FullAccess
                    (Result FileError Unit)
                    (match is_symbolic run {
                      True ↦ create_symbolic_link FullAccess cap existing (spelled spot);
                      False ↦ create_hard_link FullAccess cap existing (spelled spot)
                    }))
                  (λmade. answer (without_path Unit made))
            }
        }
    }
```

A path that ends in `.` or `..`, and `/`, name a directory, so they are never
free. The host refuses to make such a name in words of its own, so `make` looks
for the directory instead.

## When a link was not made

What went wrong is looked at in GNU's order, and the first fault is reported:

1. **TARGET of a hard link** is missing or is a directory. The kernel gives no
   second name to a directory.
2. Without `-f`, whatever the kernel said.
3. **The name with `-f`.** Nothing is there to be replaced, or a directory is.
4. **A hard link that this run has just made** has the name. So `ln -f a/x b/x d`
   does not replace the first link by the second. `-s` has no such rule: a
   symbolic link that is replaced loses only its text.
5. **TARGET and the name are the same file.** To replace it would lose it.

```ken
proc recover
      (run : Run)
      (source : Bytes)
      (existing : Bytes)
      (spot : Spot)
      (cause : IOError)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  match is_symbolic run {
    True ↦ recover_name run source existing (None Entry) spot cause progress;
    False ↦
      host_bind
        FullAccess
        (Result IOError Entry)
        Progress
        (examine_source run source)
        (λfound.
          match found {
            Err problem ↦ fail (cannot_access source problem) progress;
            Ok entry ↦
              match is_directory entry {
                True ↦ fail (no_link_to_directory source) progress;
                False ↦ recover_name run source existing (Some Entry entry) spot cause progress
              }
          })
  }

proc examine_source
      (run : Run) (source : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match run {
    MkRun cap _ manner ↦
      match manner {
        MkManner _ _ logical _ _ _ ↦
          match logical {
            True ↦ follow cap source;
            False ↦ examine cap (Given source)
          }
      }
  }

-- `file` is the entry that gets a second name, and there is none with `-s`.
proc recover_name
      (run : Run)
      (source : Bytes)
      (existing : Bytes)
      (file : Option Entry)
      (spot : Spot)
      (cause : IOError)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  match run {
    MkRun cap _ manner ↦
      match manner {
        MkManner _ replace _ _ _ _ ↦
          match replace {
            False ↦ fail (cannot_make run source spot cause) progress;
            True ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                Progress
                (examine cap spot)
                (λfound.
                  match found {
                    Ok present ↦
                      replace_present run source existing file spot cause present progress;
                    Err problem ↦
                      match is_errno 2 problem {
                        True ↦ fail (cannot_make run source spot cause) progress;
                        False ↦ fail (cannot_access (spelled spot) problem) progress
                      }
                  })
          }
      }
  }

proc replace_present
      (run : Run)
      (source : Bytes)
      (existing : Bytes)
      (file : Option Entry)
      (spot : Spot)
      (cause : IOError)
      (present : Entry)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  match is_directory present {
    True ↦
      fail
        (bytes_concat (shell_escape_bytes (spelled spot)) b": cannot overwrite directory")
        progress;
    False ↦
      match is_just_made spot progress {
        True ↦
          fail
            (two_names b"will not overwrite just-created " (spelled spot) b" with " source)
            progress;
        False ↦
          host_bind
            FullAccess
            Sameness
            Progress
            (compare run source file spot present)
            (λsameness. replace_other run source existing spot cause sameness progress)
      }
  }

proc replace_other
      (run : Run)
      (source : Bytes)
      (existing : Bytes)
      (spot : Spot)
      (cause : IOError)
      (sameness : Sameness)
      (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  match sameness {
    Same ↦
      fail
        (bytes_concat (two_names b"" source b" and " (spelled spot)) b" are the same file")
        progress;
    Untold problem ↦
      fail
        (because
          (bytes_concat b"cannot replace " (shell_escape_always_bytes (spelled spot)))
          problem)
        progress;
    Different ↦
      match is_errno 17 cause {
        True ↦ replace run source existing spot progress;
        False ↦ fail (cannot_make run source spot cause) progress
      }
  }

fn is_just_made (spot : Spot) (progress : Progress) : Bool =
  match spot {
    Given _ ↦ False;
    Within _ name ↦
      match progress {
        MkProgress names _ ↦ contains Bytes DecEq_instance_Bytes name names
      }
  }
```

## Replacing an entry

The new link is made under a spare name in the same directory and then renamed
over the old entry. The kernel does that in one step, so at no moment is the name
missing. If the link or the rename fails, the old entry is as it was.

A rename does nothing if both names are hard links to one file already. Then the
spare name is still there. So it is removed after each hard link, and also after a
rename that failed.

The spare name is `.ln-` and 16 random letters. A run that is killed between the
two steps can leave it behind.

```ken
proc replace
      (run : Run) (source : Bytes) (existing : Bytes) (spot : Spot) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console, Entropy] =
  host_bind
    FullAccess
    (Result IOError Bytes)
    Progress
    (host_entropy FullAccess (Result IOError Bytes) (random_bytes 16))
    (λgiven.
      match given {
        Err cause ↦ fail (cannot_make run source spot cause) progress;
        Ok octets ↦
          let spare : Spot =
            Within
              (dir_name (spelled spot))
              (bytes_concat
                b".ln-"
                (list_to_bytes (map UInt8 UInt8 letter_for (bytes_to_list octets))))
          in
            host_bind
              FullAccess
              (Result IOError Unit)
              Progress
              (make run existing spare)
              (λmade.
                match made {
                  Err cause ↦ fail (cannot_make run source spot cause) progress;
                  Ok _ ↦ rename_spare run source spare spot progress
                })
      })

-- One of the letters from `a` to `p`.
fn letter_for (octet : UInt8) : UInt8 =
  int_to_uint8_raw (add_int 97 (mod_int (uint8_to_int octet) 16))

proc rename_spare
      (run : Run) (source : Bytes) (spare : Spot) (spot : Spot) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  match run {
    MkRun cap _ _ ↦
      host_bind
        FullAccess
        (Result FileError Unit)
        Progress
        (host_fs
          FullAccess
          (Result FileError Unit)
          (rename_file FullAccess cap (spelled spare) (spelled spot)))
        (λrenamed.
          match without_path Unit renamed {
            Err cause ↦
              host_bind
                FullAccess
                Progress
                Progress
                (fail (cannot_make run source spot cause) progress)
                (λfailed. remove_spare cap spare failed);
            Ok _ ↦
              host_bind
                FullAccess
                Progress
                Progress
                (announce run source spot progress)
                (λdone.
                  match is_symbolic run {
                    True ↦ host_pure FullAccess Progress done;
                    False ↦ remove_spare cap spare done
                  })
          })
  }

-- After a rename that did something, the spare name is gone already.
proc remove_spare
      (cap : Cap FullAccess) (spare : Spot) (progress : Progress)
    : HostIO FullAccess Progress
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Progress
    (host_fs FullAccess (Result FileError Unit) (remove_file FullAccess cap (spelled spare)))
    (λremoved.
      match without_path Unit removed {
        Ok _ ↦ host_pure FullAccess Progress progress;
        Err cause ↦
          match is_errno 2 cause {
            True ↦ host_pure FullAccess Progress progress;
            False ↦
              fail
                (because
                  (bytes_concat b"cannot remove " (shell_escape_always_bytes (spelled spare)))
                  cause)
                progress
          }
      })
```

## Whether two names are the same file

Two entries are one file if their inodes and devices are the same. If that file has
only one name, a replacement would lose it, so GNU refuses. If it has more names,
another one stays, and GNU refuses only for the same name in the same directory.

GNU looks at the directory of TARGET as it is spelled, and so at a link itself. It does
the same for the directory in LINK. But it opens a DIRECTORY, and there a link counts
as the directory that it leads to. So with a link `ld` to `d`, `ln -sf d/x ld` is
refused and `ln -sf d/x ld/x` is not.

**An error here never means another file:** if one of the two directories cannot
be examined, the entry stays.

With `-s` the file is the one that TARGET leads to from the working directory,
not from the directory of the link. An old entry that is itself a link never is
that file. **So `ln -sf x d` loses the file `d/x`,** as with GNU: the working
directory holds no `x`, and a link to itself takes the file's place. There is no
message, and the exit code is 0.

```ken
data Sameness = Same | Different | Untold IOError

proc compare
      (run : Run) (source : Bytes) (file : Option Entry) (spot : Spot) (present : Entry)
    : HostIO FullAccess Sameness
    visits [FS] =
  match run {
    MkRun cap _ _ ↦
      match file {
        Some entry ↦ compare_names cap source entry spot present;
        None ↦
          match is_link present {
            True ↦ host_pure FullAccess Sameness Different;
            False ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                Sameness
                (follow cap source)
                (λfound.
                  match found {
                    Ok entry ↦ compare_names cap source entry spot present;
                    Err _ ↦ host_pure FullAccess Sameness Different
                  })
          }
      }
  }

proc compare_names
      (cap : Cap FullAccess) (source : Bytes) (entry : Entry) (spot : Spot) (present : Entry)
    : HostIO FullAccess Sameness
    visits [FS] =
  match one_file entry present {
    False ↦ host_pure FullAccess Sameness Different;
    True ↦
      match has_one_name present {
        True ↦ host_pure FullAccess Sameness Same;
        False ↦
          match bytes_deceq_eq (base_name source) (base_name (spelled spot)) {
            False ↦ host_pure FullAccess Sameness Different;
            True ↦
              host_bind
                FullAccess
                (Result IOError Entry)
                Sameness
                (examine cap (Given (dir_name source)))
                (λone.
                  host_bind
                    FullAccess
                    (Result IOError Entry)
                    Sameness
                    (directory_of_link cap spot)
                    (λother. host_pure FullAccess Sameness (same_if_one one other)))
          }
      }
  }

-- GNU opens a DIRECTORY, so a link there is followed. A LINK that is given in full keeps
-- its directory as it is spelled.
proc directory_of_link
      (cap : Cap FullAccess) (spot : Spot)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match spot {
    Given path ↦ examine cap (Given (dir_name path));
    Within directory _ ↦ follow cap directory
  }

-- A file was seen in each of the two directories. So where one is not seen now, that does
-- not mean that there is none.
fn same_if_one (one : Result IOError Entry) (other : Result IOError Entry) : Sameness =
  match one {
    Err cause ↦ Untold cause;
    Ok left ↦
      match other {
        Err cause ↦ Untold cause;
        Ok right ↦
          match one_file left right {
            True ↦ Same;
            False ↦ Different
          }
      }
  }
```

## What a name is

`examine` tells what an entry is, without following a last link. `follow` tells what
is at the end of the links. Both answer for two kinds of path themselves:

- **An empty path** names no file. The host would take it for the working directory.
- **A path of 4,096 octets or more** is too long for the kernel. The host walks a
  path name by name, so it would not notice.

```ken
data EntryKind = Directory | Link | Other

-- The kind, the device's two numbers, the inode's if the host has it, and how many
-- names the file has.
data Entry = MkEntry EntryKind Int Int (Option Int) (Option Int)

fn entry_of (metadata : FileMetadata) : Entry =
  MkEntry
    (match metadata_kind metadata {
      FileKind.KDirectory ↦ Directory;
      FileKind.KSymlink ↦ Link;
      FileKind.KFile ↦ Other;
      FileKind.KOther ↦ Other;
      FileKind.KFifo ↦ Other;
      FileKind.KSocket ↦ Other;
      FileKind.KBlockDevice ↦ Other;
      FileKind.KCharDevice ↦ Other
    })
    (metadata_device_major metadata)
    (metadata_device_minor metadata)
    (metadata_inode metadata)
    (metadata_links metadata)

fn is_directory (entry : Entry) : Bool =
  match entry {
    MkEntry kind _ _ _ _ ↦
      match kind {
        Directory ↦ True;
        Link ↦ False;
        Other ↦ False
      }
  }

fn is_link (entry : Entry) : Bool =
  match entry {
    MkEntry kind _ _ _ _ ↦
      match kind {
        Directory ↦ False;
        Link ↦ True;
        Other ↦ False
      }
  }

-- Without a number the file may be the last name of itself.
fn has_one_name (entry : Entry) : Bool =
  match entry {
    MkEntry _ _ _ _ names ↦
      match names {
        None ↦ True;
        Some count ↦ leq_int count 1
      }
  }

fn one_file (left : Entry) (right : Entry) : Bool =
  match left {
    MkEntry _ left_major left_minor left_inode _ ↦
      match right {
        MkEntry _ right_major right_minor right_inode _ ↦
          bool_and
            (same_inode left_inode right_inode)
            (bool_and (eq_int left_major right_major) (eq_int left_minor right_minor))
      }
  }

-- A file system without inode numbers cannot say that two files differ.
fn same_inode (left : Option Int) (right : Option Int) : Bool =
  match left {
    None ↦ True;
    Some left_number ↦
      match right {
        None ↦ True;
        Some right_number ↦ eq_int left_number right_number
      }
  }

proc examine
      (cap : Cap FullAccess) (spot : Spot)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match no_new_name spot {
    Some cause ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry cause);
    None ↦
      host_bind
        FullAccess
        (Result FileError FileMetadata)
        (Result IOError Entry)
        (host_fs
          FullAccess
          (Result FileError FileMetadata)
          (file_metadata FullAccess cap (spelled spot)))
        (λfound.
          host_pure
            FullAccess
            (Result IOError Entry)
            (match without_path FileMetadata found {
              Err cause ↦ Err IOError Entry cause;
              Ok metadata ↦ Ok IOError Entry (entry_of metadata)
            }))
  }

proc follow
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  match unusable path {
    Some cause ↦ host_pure FullAccess (Result IOError Entry) (Err IOError Entry cause);
    None ↦ target_entry cap path
  }

proc target_entry
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Entry)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileMetadata)
    (Result IOError Entry)
    (target_metadata FullAccess cap path)
    (λfound.
      host_pure
        FullAccess
        (Result IOError Entry)
        (match found {
          Err cause ↦ Err IOError Entry cause;
          Ok metadata ↦ Ok IOError Entry (entry_of metadata)
        }))

const name_too_long : IOError = IOError.Other 36

fn cause_of (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ cause ↦ cause
  }

fn without_path (value : Type) (answer : Result FileError value) : Result IOError value =
  match answer {
    Err problem ↦ Err IOError value (cause_of problem);
    Ok found ↦ Ok IOError value found
  }

-- Why the kernel would not even look for this operand.
fn unusable (path : Bytes) : Option IOError =
  match bytes_length path {
    0 ↦ Some IOError IOError.NotFound;
    _ ↦
      match leq_int 4096 (bytes_length path) {
        True ↦ Some IOError name_too_long;
        False ↦ None IOError
      }
  }

fn no_new_name (spot : Spot) : Option IOError =
  match spot {
    Given path ↦ unusable path;
    Within _ name ↦
      match name {
        b"" ↦ Some IOError IOError.NotFound;
        _ ↦ None IOError
      }
  }
```

### Names

The name of a link in a directory is the last name of TARGET. The directory loses
the slashes at its end and is otherwise printed as it was typed, so `ln -v f d//`
says `'d/f' => 'f'`, and `ln -v f` says `'./f' => 'f'`.

```ken
fn spelled (spot : Spot) : Bytes =
  match spot {
    Given path ↦ path;
    Within directory name ↦ name_below directory name
  }

-- The last name, or nothing for a path of slashes only.
fn own_name (path : Bytes) : Bytes =
  match base_name path {
    b"/" ↦ b"";
    _ ↦ base_name path
  }

fn names_a_directory (path : Bytes) : Bool =
  match base_name path {
    b"/" ↦ True;
    b"." ↦ True;
    b".." ↦ True;
    _ ↦ False
  }
```

## Messages

Names in a message are quoted as shell words. Two messages about a directory quote
a name only if it needs it, as GNU does:

    ln: d: hard link not allowed for directory
    ln: 'a b': cannot overwrite directory

Which names a failed link shows depends on the reason alone:

| Link | Reason | Names |
|---|---|---|
| hard | `File exists`, `No space left on device`, `Read-only file system`, `Disk quota exceeded` | the new one |
| hard | `Too many links` | TARGET, as `failed to create hard link to 'f'` |
| hard | any other | both |
| symbolic | `File name too long`, or an empty TARGET | both |
| symbolic | any other | the new one |

```ken
fn cannot_make (run : Run) (source : Bytes) (spot : Spot) (cause : IOError) : Bytes =
  because
    (match is_symbolic run {
      True ↦ symbolic_problem source (spelled spot) cause;
      False ↦ hard_problem source (spelled spot) cause
    })
    cause

fn symbolic_problem (source : Bytes) (name : Bytes) (cause : IOError) : Bytes =
  let both : Bytes =
    two_names b"failed to create symbolic link " name b" -> " source
  in
    match source {
      b"" ↦ both;
      _ ↦
        match is_errno 36 cause {
          True ↦ both;
          False ↦
            bytes_concat b"failed to create symbolic link " (shell_escape_always_bytes name)
        }
    }

fn hard_problem (source : Bytes) (name : Bytes) (cause : IOError) : Bytes =
  match io_error_errno cause {
    None ↦ no_hard_link_between name source;
    Some errno ↦
      match errno {
        17 ↦ no_hard_link_at name;
        28 ↦ no_hard_link_at name;
        30 ↦ no_hard_link_at name;
        31 ↦ no_hard_link_to source;
        122 ↦ no_hard_link_at name;
        _ ↦ no_hard_link_between name source
      }
  }

fn no_hard_link_at (name : Bytes) : Bytes =
  bytes_concat b"failed to create hard link " (shell_escape_always_bytes name)

fn no_hard_link_to (source : Bytes) : Bytes =
  bytes_concat b"failed to create hard link to " (shell_escape_always_bytes source)

fn no_hard_link_between (name : Bytes) (source : Bytes) : Bytes =
  two_names b"failed to create hard link " name b" => " source

fn is_errno (number : Int) (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

fn cannot_access (path : Bytes) (cause : IOError) : Bytes =
  because (bytes_concat b"failed to access " (shell_escape_always_bytes path)) cause

fn no_link_to_directory (source : Bytes) : Bytes =
  bytes_concat (shell_escape_bytes source) b": hard link not allowed for directory"

fn two_names (before : Bytes) (one : Bytes) (between : Bytes) (other : Bytes) : Bytes =
  bytes_concat
    before
    (around (shell_escape_always_bytes one) between (shell_escape_always_bytes other))

fn because (what : Bytes) (cause : IOError) : Bytes = around what b": " (io_error_text cause)
```

## Output

With `-v` a line shows the new name and TARGET, with `=>` for a hard link and `->`
for a symbolic one. A failed write of such a line does not stop the run. It is
reported at the end, with the reason only if no message came after the last lost
line.

```ken
-- Notes a link that was made.
proc announce
      (run : Run) (source : Bytes) (spot : Spot) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  let noted : Progress =
    match is_symbolic run {
      True ↦ progress;
      False ↦ with_made spot progress
    }
  in
    match is_verbose run {
      False ↦ host_pure FullAccess Progress noted;
      True ↦
        with_report
          (put_text
            FullAccess
            (bytes_concat
              (two_names
                b""
                (spelled spot)
                (match is_symbolic run {
                  True ↦ b" -> ";
                  False ↦ b" => "
                })
                source)
              b"\n"))
          noted
    }

fn is_verbose (run : Run) : Bool =
  match run {
    MkRun _ _ manner ↦
      match manner {
        MkManner _ _ _ _ _ verbose ↦ verbose
      }
  }

fn with_made (spot : Spot) (progress : Progress) : Progress =
  match spot {
    Given _ ↦ progress;
    Within _ name ↦
      match progress {
        MkProgress names report ↦ MkProgress (Cons Bytes name names) report
      }
  }

proc fail
      (message : Bytes) (progress : Progress)
    : HostIO FullAccess Progress
    visits [Console] =
  with_report (complain FullAccess b"ln" message) progress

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
```

## Exit codes

- **0:** Every link was made. Or `--help` or `--version` was printed.
- **1:** An option or operand was refused, a link was not made, or standard output
  refused a line. The other links are made.

These are GNU's codes.

`Capability.Process.Report` gives the code.

## What another process can overtake

**Without `-f` nothing can be lost.** The host makes a link only if the name is
free, in one step.

With `-f` the tool looks at the old entry first and replaces it afterwards, as GNU
does. **A file that takes the name in between is replaced, and its contents are gone
unless it has another name.** The checks for the same file and for a link that was
just made say nothing about such a newcomer. A directory is safe, since the kernel
puts no link over one.

Two more names can change after the tool has looked:

- **The directory.** The tool names it again for each link. If another directory has
  the name by then, the link goes in there. GNU opens the directory once and keeps
  to it.
- **TARGET with `-L`.** The tool follows it and then links to the place that it
  found. If a symbolic link stands there by then, that link gets the second name.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **Options.** `-b`, `-d`, `-F`, `-i`, `-r`, `-S`, `--backup`, `--directory`,
  `--interactive`, `--relative` and `--suffix` are refused by name, before anything
  is made.
- **A spare name that cannot be removed** is reported, and the tool exits 1. GNU
  leaves it there without a word and exits 0.
- **A pipe whose reader has gone.** Both make every link. GNU is then ended by
  SIGPIPE. `ken` ignores that signal, so the tool exits with 1. Neither prints
  anything about it.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **`--help` and `--version`** print this tool's own text.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 26 s of processor time. The
  program answered as GNU does for 2,000 made-up command lines, and left the same
  links. Most of them are refused. The rows of this tool's test run it
  under `ken run` only.
- **The host does not hold a directory open** for the names in it. With that, all
  links of a run would go into one directory, whatever takes its name.
- **A `let` that holds an action runs it.** In a `proc`, `let x : HostIO … = fail …`
  is not a name for an action to run later.
