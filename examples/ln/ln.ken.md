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
3. [Long options](#long-options)
4. [Where the links go](#where-the-links-go)
5. [One link](#one-link)
6. [When a link was not made](#when-a-link-was-not-made)
7. [Replacing an entry](#replacing-an-entry)
8. [Whether two names are the same file](#whether-two-names-are-the-same-file)
9. [What a name is](#what-a-name-is)
10. [Messages](#messages)
11. [Output](#output)
12. [Exit codes](#exit-codes)
13. [What another process can overtake](#what-another-process-can-overtake)
14. [Divergences from GNU](#divergences-from-gnu)
15. [Authoring findings](#authoring-findings)

## The program

`FollowWithinScope` lets the host go through a link on the way to a name, as in
`ln f linkdir/n`, if it stays in the working directory. `Entropy` is for the
[spare name](#replacing-an-entry) that `-f` needs.

DIR of `-t` is looked at first. GNU does that while it reads the options, so a
missing DIR is reported before a wrong option that comes after it.

```ken
program capabilities FS AFull FollowWithinScope

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (create_hard_link, create_symbolic_link, file_metadata, remove_file, rename_file)

import Capability.Filesystem.Path.Name (base_name, dir_name)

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

import Capability.System.Entropy (random_bytes)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    io_error_errno,
    io_error_text,
    write_error_text)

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

import Core.Classes.LawfulClasses (bool_and, bytes_deceq_eq)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, map, reverse)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind, metadata_links)

import Data.Sums.Combinators (is_some)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

-- What stays the same for the whole run: the right to act, the path of the
-- working directory, and how to make links.
data Run = MkRun (Cap AFull) Bytes Manner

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
              match settings {
                MkSettings manner directory operands ↦
                  host_bind
                    AFull
                    (Option Bytes)
                    ExitCode
                    (directory_problem cap directory)
                    (λproblem.
                      match problem {
                        Some text ↦ complain text;
                        None ↦
                          match ending {
                            Some reason ↦ finish_early reason;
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

```ken
-- Symbolic links, replace, follow a TARGET, LINK is a name, a LINK that is a
-- link is a name, print the links.
data Manner = MkManner Bool Bool Bool Bool Bool Bool

-- DIR, and the operands, newest first.
data Settings = MkSettings Manner (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings (MkManner False False False False False False) (None Bytes) (Nil Bytes)

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

-- What was read, also if the options ended the run.
data Reading = MkReading Settings (Option Ending)

-- What one argument leaves: settings to go on with, a wait for DIR with the
-- message for a missing one, or the end of the run.
data Step = Continue Settings | WantsDirectory Settings Bytes | Stop Settings Ending

data Switch =
  SymbolicSwitch
  | ReplaceSwitch
  | LogicalSwitch
  | PhysicalSwitch
  | ExactSwitch
  | NoFollowSwitch
  | VerboseSwitch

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
    WantsDirectory settings missing ↦
      match rest {
        Nil ↦ MkReading settings (Some Ending (Refusal missing));
        Cons directory more ↦
          match with_directory settings directory {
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

fn read_letters (seen : Settings) (letters : List UInt8) : Step =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        115 ↦ read_letters (with_switch SymbolicSwitch seen) more;
        102 ↦ read_letters (with_switch ReplaceSwitch seen) more;
        110 ↦ read_letters (with_switch NoFollowSwitch seen) more;
        118 ↦ read_letters (with_switch VerboseSwitch seen) more;
        84 ↦ read_letters (with_switch ExactSwitch seen) more;
        76 ↦ read_letters (with_switch LogicalSwitch seen) more;
        80 ↦ read_letters (with_switch PhysicalSwitch seen) more;
        116 ↦
          match more {
            Nil ↦
              WantsDirectory seen (refusal_text (misuse b"option requires an argument -- 't'"));
            Cons _ _ ↦ continued seen (with_directory seen (list_to_bytes more))
          };
        98 ↦ Stop seen (unsupported b"-b");
        100 ↦ Stop seen (unsupported b"-d");
        70 ↦ Stop seen (unsupported b"-F");
        105 ↦ Stop seen (unsupported b"-i");
        114 ↦ Stop seen (unsupported b"-r");
        83 ↦ Stop seen (unsupported b"-S");
        _ ↦
          Stop
            seen
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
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

fn continued (seen : Settings) (settings : Result Ending Settings) : Step =
  match settings {
    Err ending ↦ Stop seen ending;
    Ok changed ↦ Continue changed
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings manner directory operands ↦
      MkSettings manner directory (Cons Bytes operand operands)
  }

fn with_operands (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons operand rest ↦ with_operands (with_operand seen operand) rest
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'ln --help' for more information.")

fn unsupported (name : Bytes) : Ending = Refusal (around b"unsupported option '" name b"'")

fn refusal_text (ending : Ending) : Bytes =
  match ending {
    Refusal text ↦ text;
    OwnText text ↦ text
  }
```

## Long options

A long option may be shortened to any prefix that fits one name only, so
`--sym` is `--symbolic`. The table has every name that GNU knows, in the order
in which GNU lists them when a prefix is ambiguous. So a prefix never means
something here that it does not mean to GNU.

```ken
data LongKind = LongSwitch Switch | LongDirectory | LongUnsupported | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--backup" LongUnsupported)
    (Cons LongName (MkLongName b"--directory" LongUnsupported)
    (Cons LongName (MkLongName b"--no-dereference" (LongSwitch NoFollowSwitch))
    (Cons LongName (MkLongName b"--no-target-directory" (LongSwitch ExactSwitch))
    (Cons LongName (MkLongName b"--force" (LongSwitch ReplaceSwitch))
    (Cons LongName (MkLongName b"--interactive" LongUnsupported)
    (Cons LongName (MkLongName b"--suffix" LongUnsupported)
    (Cons LongName (MkLongName b"--target-directory" LongDirectory)
    (Cons LongName (MkLongName b"--logical" (LongSwitch LogicalSwitch))
    (Cons LongName (MkLongName b"--physical" (LongSwitch PhysicalSwitch))
    (Cons LongName (MkLongName b"--relative" LongUnsupported)
    (Cons LongName (MkLongName b"--symbolic" (LongSwitch SymbolicSwitch))
    (Cons LongName (MkLongName b"--verbose" (LongSwitch VerboseSwitch))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"ln (Ken examples)\n"))
    (Nil LongName)))))))))))))))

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
        Nil ↦ Stop seen (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Stop
                seen
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦
      match bytes_slice name 0 (bytes_length start) {
        None ↦ False;
        Some found ↦ bytes_deceq_eq found start
      }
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
        LongSwitch switch ↦ without_value seen name value (Continue (with_switch switch seen));
        LongText text ↦ without_value seen name value (Stop seen (OwnText text));
        LongDirectory ↦
          match value {
            None ↦
              WantsDirectory
                seen
                (refusal_text (misuse (around b"option '" name b"' requires an argument")));
            Some directory ↦ continued seen (with_directory seen directory)
          }
      }
  }

fn without_value (seen : Settings) (name : Bytes) (value : Option Bytes) (step : Step) : Step =
  match value {
    None ↦ step;
    Some _ ↦ Stop seen (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: ln [OPTION]... TARGET\n"
    (Cons Bytes b"       ln [OPTION]... TARGET LINK\n"
    (Cons Bytes b"       ln [OPTION]... TARGET... DIRECTORY\n"
    (Cons Bytes b"       ln [OPTION]... -t DIRECTORY TARGET...\n"
    (Cons Bytes b"Give each TARGET a second name: LINK, or its own name in DIRECTORY\n"
    (Cons Bytes b"or in the working directory.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -s, --symbolic              make symbolic links instead\n"
    (Cons Bytes b"  -f, --force                 replace what has the name already\n"
    (Cons Bytes b"  -n, --no-dereference        take LINK as a name if it is a link\n"
    (Cons Bytes b"  -T, --no-target-directory   take LINK as a name, never as a directory\n"
    (Cons Bytes b"  -t, --target-directory=DIR  make every link in DIR\n"
    (Cons Bytes b"  -L, --logical               link to what a TARGET link leads to\n"
    (Cons Bytes b"  -P, --physical              link to a TARGET link itself (default)\n"
    (Cons Bytes b"  -v, --verbose               print each link\n"
    (Cons Bytes b"      --help                  print this text\n"
    (Cons Bytes b"      --version               print the tool's name\n"
    (Nil Bytes))))))))))))))))))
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
      (cap : Cap AFull) (directory : Option Bytes)
    : HostIO AFull (Option Bytes)
    visits [FS] =
  match directory {
    None ↦ host_pure AFull (Option Bytes) (None Bytes);
    Some path ↦
      host_bind
        AFull
        (Result IOError Entry)
        (Option Bytes)
        (follow cap path)
        (λfound.
          host_pure
            AFull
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
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  match operands {
    Nil ↦ finish_early (misuse b"missing file operand");
    Cons last earlier ↦
      match is_exact run {
        True ↦
          match directory {
            Some _ ↦
              finish_early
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
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  match operands {
    Nil ↦ finish_early (misuse b"missing file operand");
    Cons source rest ↦
      match rest {
        Nil ↦
          finish_early
            (misuse
              (bytes_concat
                b"missing destination file operand after "
                (shell_escape_always_bytes source)));
        Cons name more ↦
          match more {
            Nil ↦ link_all run (Onto name) (Cons Bytes source (Nil Bytes)) nothing_done;
            Cons extra _ ↦
              finish_early
                (misuse (bytes_concat b"extra operand " (shell_escape_always_bytes extra)))
          }
      }
  }

proc link_into
      (run : Run) (directory : Bytes) (sources : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  host_bind
    AFull
    (Result IOError Entry)
    ExitCode
    (examine_target run directory)
    (λfound.
      let no_directory : IOError → HostIO AFull ExitCode =
        λcause.
          complain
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
    : HostIO AFull (Result IOError Entry)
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
-- Whether a link was not made, the hard links made in the directory, and what
-- became of the `-v` lines.
data Progress = MkProgress Bool (List Bytes) LostOutput

const nothing_done : Progress = MkProgress False (Nil Bytes) NoneLost

proc link_all
      (run : Run) (target : Target) (sources : List Bytes) (progress : Progress)
    : HostIO AFull ExitCode
    visits [FS, Console, Entropy] =
  match sources {
    Nil ↦ finish progress;
    Cons source rest ↦
      host_bind
        AFull
        Progress
        ExitCode
        (link_one run target source progress)
        (λnext. link_all run target rest next)
  }

proc link_one
      (run : Run) (target : Target) (source : Bytes) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console, Entropy] =
  host_bind
    AFull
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
                AFull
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
    : HostIO AFull Progress
    visits [FS, Console, Entropy] =
  match made {
    Ok _ ↦ announce run source (Given name) progress;
    Err cause ↦
      match is_errno 17 cause {
        False ↦ recover run source existing (Given name) cause progress;
        True ↦
          host_bind
            AFull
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
                Err hidden ↦
                  match is_denied hidden {
                    -- It may be a directory, so it is not taken for a name.
                    True ↦ fail (cannot_make run source (Given name) hidden) progress;
                    False ↦ recover run source existing (Given name) cause progress
                  }
              })
      }
  }

proc attempt
      (run : Run) (source : Bytes) (existing : Bytes) (spot : Spot) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console, Entropy] =
  host_bind
    AFull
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
proc file_to_link (run : Run) (source : Bytes) : HostIO AFull (Result Bytes Bytes) visits [FS] =
  match run {
    MkRun cap working manner ↦
      match manner {
        MkManner symbolic _ logical _ _ _ ↦
          match symbolic {
            True ↦ host_pure AFull (Result Bytes Bytes) (Ok Bytes Bytes source);
            False ↦
              match unusable source {
                Some cause ↦
                  host_pure
                    AFull
                    (Result Bytes Bytes)
                    (Err Bytes Bytes (cannot_access source cause));
                None ↦
                  match logical {
                    False ↦ host_pure AFull (Result Bytes Bytes) (Ok Bytes Bytes source);
                    True ↦ file_behind cap working source
                  }
              }
          }
      }
  }

-- The host is asked first, as it gives the reasons that GNU gives.
proc file_behind
      (cap : Cap AFull) (working : Bytes) (source : Bytes)
    : HostIO AFull (Result Bytes Bytes)
    visits [FS] =
  let refused : Bytes → HostIO AFull (Result Bytes Bytes) =
    λmessage. host_pure AFull (Result Bytes Bytes) (Err Bytes Bytes message)
  in
    host_bind
      AFull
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
                  AFull
                  Way
                  (Result Bytes Bytes)
                  (way_inside cap working source)
                  (λway.
                    match way {
                      Path path ↦ host_pure AFull (Result Bytes Bytes) (Ok Bytes Bytes path);
                      NoFile cause ↦ refused (cannot_access source cause);
                      OutOfSight ↦ refused (cannot_access source IOError.CapabilityDenied)
                    })
            }
        })

-- Makes the link if the name is free.
proc make
      (run : Run) (existing : Bytes) (spot : Spot)
    : HostIO AFull (Result IOError Unit)
    visits [FS] =
  let answer : Result IOError Unit → HostIO AFull (Result IOError Unit) =
    λmade. host_pure AFull (Result IOError Unit) made
  in
    match run {
      MkRun cap _ _ ↦
        match no_new_name spot {
          Some cause ↦ answer (Err IOError Unit cause);
          None ↦
            match is_dots (spelled spot) {
              True ↦
                host_bind
                  AFull
                  (Result IOError Entry)
                  (Result IOError Unit)
                  (examine cap spot)
                  (λfound.
                    match found {
                      Err cause ↦ answer (Err IOError Unit cause);
                      Ok _ ↦ answer (Err IOError Unit IOError.AlreadyExists)
                    });
              False ↦
                host_bind
                  AFull
                  (Result FileError Unit)
                  (Result IOError Unit)
                  (host_fs
                    AFull
                    (Result FileError Unit)
                    (match is_symbolic run {
                      True ↦ create_symbolic_link AFull cap existing (spelled spot);
                      False ↦ create_hard_link AFull cap existing (spelled spot)
                    }))
                  (λmade. answer (without_path Unit made))
            }
        }
    }
```

A path that ends in `.` or `..` names a directory, so it is never free. The host
refuses to make such a name in words of its own, so `make` looks for the directory
instead.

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
    : HostIO AFull Progress
    visits [FS, Console, Entropy] =
  match is_symbolic run {
    True ↦ recover_name run source existing (None Entry) spot cause progress;
    False ↦
      host_bind
        AFull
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
    : HostIO AFull (Result IOError Entry)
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
    : HostIO AFull Progress
    visits [FS, Console, Entropy] =
  match run {
    MkRun cap _ manner ↦
      match manner {
        MkManner _ replace _ _ _ _ ↦
          match replace {
            False ↦ fail (cannot_make run source spot cause) progress;
            True ↦
              host_bind
                AFull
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
    : HostIO AFull Progress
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
            AFull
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
    : HostIO AFull Progress
    visits [FS, Console, Entropy] =
  match sameness {
    Same ↦
      fail
        (bytes_concat (two_names b"" source b" and " (spelled spot)) b" are the same file")
        progress;
    Untold ↦
      fail
        (bytes_concat
          (two_names b"cannot replace " (spelled spot) b": " source)
          b" leads outside and may be the same file")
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
        MkProgress _ names _ ↦ is_member name names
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
    : HostIO AFull Progress
    visits [FS, Console, Entropy] =
  host_bind
    AFull
    (Result IOError Bytes)
    Progress
    (host_entropy AFull (Result IOError Bytes) (random_bytes 16))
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
              AFull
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
    : HostIO AFull Progress
    visits [FS, Console] =
  match run {
    MkRun cap _ _ ↦
      host_bind
        AFull
        (Result FileError Unit)
        Progress
        (host_fs
          AFull
          (Result FileError Unit)
          (rename_file AFull cap (spelled spare) (spelled spot)))
        (λrenamed.
          match without_path Unit renamed {
            Err cause ↦
              host_bind
                AFull
                Progress
                Progress
                (fail (cannot_make run source spot cause) progress)
                (λfailed. remove_spare cap spare failed);
            Ok _ ↦
              host_bind
                AFull
                Progress
                Progress
                (announce run source spot progress)
                (λdone.
                  match is_symbolic run {
                    True ↦ host_pure AFull Progress done;
                    False ↦ remove_spare cap spare done
                  })
          })
  }

-- After a rename that did something, the spare name is gone already.
proc remove_spare
      (cap : Cap AFull) (spare : Spot) (progress : Progress)
    : HostIO AFull Progress
    visits [FS, Console] =
  host_bind
    AFull
    (Result FileError Unit)
    Progress
    (host_fs AFull (Result FileError Unit) (remove_file AFull cap (spelled spare)))
    (λremoved.
      match without_path Unit removed {
        Ok _ ↦ host_pure AFull Progress progress;
        Err cause ↦
          match is_errno 2 cause {
            True ↦ host_pure AFull Progress progress;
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

The host refuses to look at an absolute path and at one with a `..`. Then the tool finds
the place before the last name of TARGET's directory and looks at the entry there, as
GNU would. If the two directories differ, it also compares the one that TARGET's
directory leads to, and [refuses](#divergences-from-gnu) more than GNU does. **An error
here never means another file:** if one of the two directories cannot be examined, the
entry stays.

With `-s` the file is the one that TARGET leads to from the working directory, not
from the directory of the link. An old entry that is itself a link never is that
file.

**TARGET of a symbolic link may lead outside the working directory,** where the
tool cannot look. From out there a path can still lead back to the old entry. The
tool then follows TARGET from the directory of the new link. If that ends at the old
entry itself, the new link would lead to itself, and the entry stays. Another name of
its file is no such end. If the tool cannot follow TARGET from there either, it [refuses](#divergences-from-gnu) to replace a file, but not to replace a
link.

```ken
data Sameness = Same | Different | Untold

proc compare
      (run : Run) (source : Bytes) (file : Option Entry) (spot : Spot) (present : Entry)
    : HostIO AFull Sameness
    visits [FS] =
  match run {
    MkRun cap working _ ↦
      match file {
        Some entry ↦ compare_names cap working source entry spot present;
        None ↦
          match is_link present {
            True ↦ host_pure AFull Sameness Different;
            False ↦
              host_bind
                AFull
                Sight
                Sameness
                (look cap working source)
                (λsight.
                  match sight {
                    Seen entry ↦ compare_names cap working source entry spot present;
                    Nothing ↦ host_pure AFull Sameness Different;
                    Hidden ↦ compare_from_link cap working source spot present
                  })
          }
      }
  }

proc compare_names
      (cap : Cap AFull)
      (working : Bytes)
      (source : Bytes)
      (entry : Entry)
      (spot : Spot)
      (present : Entry)
    : HostIO AFull Sameness
    visits [FS] =
  match one_file entry present {
    False ↦ host_pure AFull Sameness Different;
    True ↦
      match has_one_name present {
        True ↦ host_pure AFull Sameness Same;
        False ↦
          match bytes_deceq_eq (base_name source) (base_name (spelled spot)) {
            False ↦ host_pure AFull Sameness Different;
            True ↦
              host_bind
                AFull
                Sight
                Sameness
                (directory_of_link cap working spot)
                (λother.
                  host_bind
                    AFull
                    Sight
                    Sameness
                    (directory_itself cap working source)
                    (λone.
                      match same_if_one one other {
                        Same ↦ host_pure AFull Sameness Same;
                        Untold ↦ host_pure AFull Sameness Untold;
                        Different ↦
                          host_bind
                            AFull
                            Sight
                            Sameness
                            (directory_of cap working source)
                            (λled_to. host_pure AFull Sameness (same_if_one led_to other))
                      }))
          }
      }
  }

-- What GNU looks at: the directory as it is spelled, and so a link itself. Where the host
-- refuses the spelling, the place before the last name is found first.
proc directory_itself
      (cap : Cap AFull) (working : Bytes) (path : Bytes)
    : HostIO AFull Sight
    visits [FS] =
  let directory : Bytes =
    dir_name path
  in
    match base_name directory {
      b".." ↦ look_inside cap working directory;
      _ ↦
        host_bind
          AFull
          Way
          Sight
          (way_inside cap working (dir_name directory))
          (λway.
            match way {
              OutOfSight ↦ look_inside cap working directory;
              NoFile _ ↦ look_inside cap working directory;
              Path parent ↦
                host_bind
                  AFull
                  (Result IOError Entry)
                  Sight
                  (examine cap (Within parent (base_name directory)))
                  (λfound.
                    match found {
                      Ok entry ↦ host_pure AFull Sight (Seen entry);
                      Err _ ↦ host_pure AFull Sight Hidden
                    })
            })
    }

-- The directory as it is spelled, or else the one that it leads to. `examine` would answer
-- for another directory if the path ends in `..`.
proc directory_of
      (cap : Cap AFull) (working : Bytes) (path : Bytes)
    : HostIO AFull Sight
    visits [FS] =
  let directory : Bytes =
    dir_name path
  in
    match base_name directory {
      b".." ↦ look_inside cap working directory;
      _ ↦
        host_bind
          AFull
          (Result IOError Entry)
          Sight
          (examine cap (Given directory))
          (λfound.
            match found {
              Ok entry ↦ host_pure AFull Sight (Seen entry);
              Err _ ↦ look_inside cap working directory
            })
    }

-- GNU opens a DIRECTORY, so a link there is followed. A LINK that is given in full keeps
-- its directory as it is spelled.
proc directory_of_link
      (cap : Cap AFull) (working : Bytes) (spot : Spot)
    : HostIO AFull Sight
    visits [FS] =
  match spot {
    Given path ↦ directory_of cap working path;
    Within directory _ ↦ look_inside cap working directory
  }

-- A file was seen in each of the two directories. So where one is not seen now, that does
-- not mean that there is none.
fn same_if_one (one : Sight) (other : Sight) : Sameness =
  match one {
    Nothing ↦ Untold;
    Hidden ↦ Untold;
    Seen left ↦
      match other {
        Nothing ↦ Untold;
        Hidden ↦ Untold;
        Seen right ↦
          match one_file left right {
            True ↦ Same;
            False ↦ Different
          }
      }
  }

proc compare_from_link
      (cap : Cap AFull) (working : Bytes) (source : Bytes) (spot : Spot) (present : Entry)
    : HostIO AFull Sameness
    visits [FS] =
  match is_absolute source {
    True ↦ host_pure AFull Sameness Untold;
    False ↦
      let from_link : Bytes =
        spelled (Within (dir_name (spelled spot)) source)
      in
        host_bind
          AFull
          Sight
          Sameness
          (look cap working from_link)
          (λsight.
            match sight {
              Hidden ↦ host_pure AFull Sameness Untold;
              Nothing ↦ host_pure AFull Sameness Different;
              Seen entry ↦
                match one_file entry present {
                  False ↦ host_pure AFull Sameness Different;
                  True ↦
                    match has_one_name present {
                      True ↦ host_pure AFull Sameness Same;
                      False ↦ compare_places cap working from_link spot
                    }
                }
            })
  }

-- Whether the path leads to the old entry itself and not to another name of its file.
proc compare_places
      (cap : Cap AFull) (working : Bytes) (path : Bytes) (spot : Spot)
    : HostIO AFull Sameness
    visits [FS] =
  host_bind
    AFull
    Way
    Sameness
    (way_inside cap working path)
    (λway.
      match way {
        OutOfSight ↦ host_pure AFull Sameness Untold;
        NoFile _ ↦ host_pure AFull Sameness Untold;
        Path place ↦
          match bytes_deceq_eq (base_name place) (base_name (spelled spot)) {
            False ↦ host_pure AFull Sameness Different;
            True ↦
              host_bind
                AFull
                Sight
                Sameness
                (look_inside cap working (dir_name place))
                (λone.
                  host_bind
                    AFull
                    Sight
                    Sameness
                    (look_inside cap working (dir_name (spelled spot)))
                    (λother. host_pure AFull Sameness (same_if_one one other)))
          }
      })

fn is_absolute (path : Bytes) : Bool =
  match bytes_to_list path {
    Nil ↦ False;
    Cons first _ ↦ eq_int (uint8_to_int first) 47
  }
```

## What a name is

`examine` tells what an entry is, without following a last link. `follow` tells what
is at the end of the links. Both answer for three kinds of path themselves:

- **An empty path** names no file. The host would take it for the working directory.
- **A path of 4,096 octets or more** is too long for the kernel. The host walks a
  path name by name, so it would not notice.
- **`..` at the end** is refused by the host, although it names a directory that is
  there. The tool asks for `.` in its place, which is a directory just as well.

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

proc examine (cap : Cap AFull) (spot : Spot) : HostIO AFull (Result IOError Entry) visits [FS] =
  match no_new_name spot {
    Some cause ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry cause);
    None ↦
      host_bind
        AFull
        (Result FileError FileMetadata)
        (Result IOError Entry)
        (host_fs
          AFull
          (Result FileError FileMetadata)
          (file_metadata AFull cap (dot_for_dots (spelled spot))))
        (λfound.
          host_pure
            AFull
            (Result IOError Entry)
            (match without_path FileMetadata found {
              Err cause ↦ Err IOError Entry cause;
              Ok metadata ↦ Ok IOError Entry (entry_of metadata)
            }))
  }

-- Opening for metadata needs no permission on the file, and does not wait for a
-- named pipe.
proc follow (cap : Cap AFull) (path : Bytes) : HostIO AFull (Result IOError Entry) visits [FS] =
  match unusable path {
    Some cause ↦ host_pure AFull (Result IOError Entry) (Err IOError Entry cause);
    None ↦
      host_bind
        AFull
        (Result FileError (ResourceBracketResult (Result IOError Entry) (Result IOError Entry)))
        (Result IOError Entry)
        (withResource
          AFull
          (Result IOError Entry)
          (Result IOError Entry)
          cap
          (dot_for_dots path)
          ResourceOpenMode.ResourceMetadata
          (λfile.
            host_bind
              AFull
              (Result ResourceError FileMetadata)
              (ResourceBodyResult (Result IOError Entry) (Result IOError Entry))
              (resourceMetadata AFull file)
              (λfound.
                -- A failed release would drop a value, but not an error.
                host_pure
                  AFull
                  (ResourceBodyResult (Result IOError Entry) (Result IOError Entry))
                  (ResourceBodyErr
                    (Result IOError Entry)
                    (Result IOError Entry)
                    (match found {
                      Err _ ↦ Err IOError Entry input_output;
                      Ok metadata ↦ Ok IOError Entry (entry_of metadata)
                    })))))
        (λopened.
          host_pure
            AFull
            (Result IOError Entry)
            (match opened {
              Err problem ↦ Err IOError Entry (cause_of problem);
              Ok bracket ↦
                match bracket {
                  ResourceBracketOk value ↦ value;
                  ResourceBracketBodyError value ↦ value;
                  ResourceBracketReleaseError _ ↦ Err IOError Entry input_output;
                  ResourceBracketBodyAndReleaseError value _ ↦ value
                }
            }))
  }

const input_output : IOError = IOError.Other 5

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

The host refuses an absolute path and one with a `..`, even if it leads to a place
inside. For the text of a symbolic link, and for `-L`, that is not enough. There
`Capability.Filesystem.Path.Resolve` takes the names one by one and gives the place
without links.

```ken
data Sight = Seen Entry | Nothing | Hidden

proc look (cap : Cap AFull) (working : Bytes) (path : Bytes) : HostIO AFull Sight visits [FS] =
  host_bind
    AFull
    (Result IOError Entry)
    Sight
    (follow cap path)
    (λfound.
      match found {
        Ok entry ↦ host_pure AFull Sight (Seen entry);
        Err cause ↦
          match is_denied cause {
            False ↦ host_pure AFull Sight Nothing;
            True ↦ look_inside cap working path
          }
      })

-- The same by way of the resolver.
proc look_inside
      (cap : Cap AFull) (working : Bytes) (path : Bytes)
    : HostIO AFull Sight
    visits [FS] =
  host_bind
    AFull
    Way
    Sight
    (way_inside cap working path)
    (λway.
      match way {
        OutOfSight ↦ host_pure AFull Sight Hidden;
        NoFile _ ↦ host_pure AFull Sight Nothing;
        Path inside ↦
          host_bind
            AFull
            (Result IOError Entry)
            Sight
            (examine cap (Given inside))
            (λthere.
              host_pure
                AFull
                Sight
                (match there {
                  Ok entry ↦ Seen entry;
                  Err unseen ↦
                    match is_errno 2 unseen {
                      True ↦ Nothing;
                      False ↦ Hidden
                    }
                }))
      })

-- The path from the working directory without links, for a file below it. The working
-- directory itself has the path `.`.
data Way = Path Bytes | NoFile IOError | OutOfSight

proc way_inside
      (cap : Cap AFull) (working : Bytes) (path : Bytes)
    : HostIO AFull Way
    visits [FS] =
  host_bind
    AFull
    Answer
    Way
    (resolve AFull (job_in AFull cap LastMayMiss working) Follow path)
    (λanswer.
      host_pure
        AFull
        Way
        (match answer {
          Fails cause ↦ NoFile cause;
          CannotTell ↦ OutOfSight;
          Resolved place _ ↦
            way_between
              (reverse Name (travel (Nil Name) (steps_of working)))
              (reverse Name place)
        }))

-- What the names of a place are after those of the working directory.
fn way_between (working : List Name) (place : List Name) : Way =
  match working {
    Nil ↦
      match place {
        Nil ↦ Path b".";
        Cons _ _ ↦ Path (path_render (MkPath False (segments_of place)))
      };
    Cons first rest ↦
      match place {
        Nil ↦ NoFile IOError.IsDirectory;
        Cons name more ↦
          match same_name first name {
            True ↦ way_between rest more;
            False ↦ OutOfSight
          }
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
    Within directory name ↦ around (without_final_slashes directory) b"/" name
  }

fn without_final_slashes (path : Bytes) : Bytes =
  list_to_bytes (reverse UInt8 (skip_slashes (reverse UInt8 (bytes_to_list path))))

fn skip_slashes (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match first {
        47 ↦ skip_slashes rest;
        _ ↦ octets
      }
  }

-- The last name, or nothing for a path of slashes only.
fn own_name (path : Bytes) : Bytes =
  match base_name path {
    b"/" ↦ b"";
    _ ↦ base_name path
  }

fn is_dots (path : Bytes) : Bool =
  match base_name path {
    b"." ↦ True;
    b".." ↦ True;
    _ ↦ False
  }

-- `d/.` for `d/..`, and every other path as it is.
fn dot_for_dots (path : Bytes) : Bytes =
  match base_name path {
    b".." ↦
      list_to_bytes
        (reverse UInt8 (without_first (skip_slashes (reverse UInt8 (bytes_to_list path)))));
    _ ↦ path
  }

fn without_first (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons _ rest ↦ rest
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

-- Ken's own refusals have no number: the path leaves the working directory.
fn is_denied (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ True;
    Some _ ↦ False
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

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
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
    : HostIO AFull Progress
    visits [Console] =
  let noted : Progress =
    match is_symbolic run {
      True ↦ progress;
      False ↦ with_made spot progress
    }
  in
    match is_verbose run {
      False ↦ host_pure AFull Progress noted;
      True ↦
        host_bind
          AFull
          (Result IOError Unit)
          Progress
          (put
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
          (λwritten. host_pure AFull Progress (with_write written noted))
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
        MkProgress failed names output ↦ MkProgress failed (Cons Bytes name names) output
      }
  }

fn with_write (written : Result IOError Unit) (progress : Progress) : Progress =
  match progress {
    MkProgress failed names output ↦ MkProgress failed names (after_write written output)
  }

proc fail (message : Bytes) (progress : Progress) : HostIO AFull Progress visits [Console] =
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
          MkProgress _ names output ↦ MkProgress True names (after_message output)
        }))

proc put (text : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text)

-- Writes `ln: ` and the message to stderr.
proc report (message : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console
    AFull
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"ln: " message b"\n"))
```

## Exit codes

- **0:** Every link was made. Or `--help` or `--version` was printed.
- **1:** An option or operand was refused, a link was not made, or standard output
  refused a line. The other links are made.

These are GNU's codes.

```ken
proc finish (progress : Progress) : HostIO AFull ExitCode visits [Console] =
  match progress {
    MkProgress failed _ output ↦
      match write_error_text output {
        Some problem ↦ complain problem;
        None ↦
          match failed {
            True ↦ host_pure AFull ExitCode (ExitCode.Failure 1);
            False ↦ host_pure AFull ExitCode ExitCode.Success
          }
      }
  }

proc finish_early (ending : Ending) : HostIO AFull ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ complain problem;
    OwnText text ↦
      host_bind
        AFull
        (Result IOError Unit)
        ExitCode
        (put text)
        (λwritten. finish (with_write written nothing_done))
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

- **Only paths under the working directory.** An absolute path and a path through
  `..` fail with `Capability denied`, and so does a path that a link leads outside.
  This holds for LINK, DIRECTORY and the TARGET of a hard link. **The TARGET of a
  symbolic link is only a text and may lead anywhere.**
- **A LINK that is itself a link and leads outside** is refused, with `-f` too. It
  may lead to a directory, and then GNU makes the new link in there. With `-n` or
  `-T` such a link is replaced.
- **`-sf` over a file, with a TARGET that leads outside,** is refused, and the file
  stays:

      ln: cannot replace 'g': '../x' leads outside and may be the same file

  From outside, a link could lead back to `g`. Then `g` would be replaced by a link
  to itself, and its contents would be gone. GNU looks there and refuses only in
  that case. An old link is replaced all the same, and so is a file if TARGET, seen
  from the directory of the new link, leads to a place inside.
- **`-sf` with a TARGET that leads out of the working directory and is the old entry
  itself as seen from the directory of the new link,** as in `ln -sf ../d/x d`. The
  file stays, with GNU's `are the same file`. From the working directory GNU finds no
  such file, and replaces this one by a link that leads to itself.

  **For a TARGET that stays inside, the tool does the same as GNU, and the file is
  lost.** With a file `d/x`, `ln -sf x d` puts a link to itself in its place, and its
  contents are gone. There is no message, and the exit code is 0.
- **`-sf` with an absolute TARGET, or one through `..`, whose directory is given by
  a link,** as in `ln -sf "$PWD/ld/x" d/x` where `ld` leads to `d`. The file stays,
  with GNU's `are the same file`. If the file has a second name, GNU replaces this
  one by a link that leads to itself or to nothing.
- **Options.** `-b`, `-d`, `-F`, `-i`, `-r`, `-S`, `--backup`, `--directory`,
  `--interactive`, `--relative` and `--suffix` are refused by name, before anything
  is made.
- **A spare name that cannot be removed** is reported, and the tool exits 1. GNU
  leaves it there without a word and exits 0.
- **A pipe whose reader has gone.** Both make every link. GNU is then ended by
  SIGPIPE, without a word. `ken` ignores that signal, so the tool reports
  `write error: Broken pipe` and exits 1, as GNU does where SIGPIPE is ignored.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **`--help` and `--version`** print this tool's own text.

## Authoring findings

- **No native build was seen.** `ken native-build` was stopped after 40 minutes,
  with no program and no refusal, on a loaded machine and with a compiler that was
  not optimized. `realpath` and `readlink`, which use the same resolver, both build.
  The tool runs under `ken run` and makes no native claim.
- **The host does not hold a directory open** for the names in it. With that, all
  links of a run would go into one directory, whatever takes its name.
- **A `let` that holds an action runs it.** In a `proc`, `let x : HostIO … = fail …`
  is not a name for an action to run later.
- **Copied code.** The option loop follows `examples/mv`, and `follow` follows
  `examples/chmod`. No catalog package holds either.
