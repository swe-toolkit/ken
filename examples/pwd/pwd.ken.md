# `pwd`: print the working directory

`pwd [OPTION]... [ARG]...` prints what GNU `pwd` 9.7 prints with `LC_ALL=C`:
the path of the directory it runs in, and a newline.

```sh
ken run examples/pwd/pwd.ken.md -- [OPTION]... [ARG]...
```

- **`-P`, `--physical`** prints the path that the system has for the directory. It
  holds no symbolic link. This is what happens without an option too.
- **`-L`, `--logical`** prints the value of `PWD` instead, if that names the
  directory. A shell keeps there the path by which its user came, links included.
  Otherwise it prints what `-P` does.
- **`--help`, `--version`** print this tool's text and exit.

An ARG is ignored, with a warning.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [The value of `PWD`](#the-value-of-pwd)
4. [Writing](#writing)
5. [Exit codes](#exit-codes)
6. [Divergences from GNU](#divergences-from-gnu)
7. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`.
It uses the file system only to see what `PWD` leads to. `RootExecution Allow`
lets root run it. The path of the working directory comes with the arguments and
the environment.

If `POSIXLY_CORRECT` is in the environment, even empty, `-L` is what happens
without an option.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority (file_metadata)

import Capability.Filesystem.TreeWalk (is_same_file)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Valueless,
    first_operand_ends,
    letter_and_name,
    letters_once,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, finish, finish_early, no_report, put_text, warn)

import Capability.Process.WorkingDirectory (process_working_directory)

import Core.Classes.LawfulClasses (bool_not, bool_or)

import Data.Binary.BytesJoin (bytes_join)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env directory ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"pwd" ending;
            Ok asked ↦
              match asked {
                MkAsked logical ignored ↦
                  host_bind
                    ReadOnly
                    Report
                    ExitCode
                    (warn_if ignored)
                    (λwarned.
                      host_bind
                        ReadOnly
                        Bytes
                        ExitCode
                        (path_to_print
                          cap
                          (path_to_look_up logical (environment_value b"PWD" env))
                          directory)
                        (λpath. print_path path warned))
              }
          }
      }
  }
```

## Options

Options may stand before, between and after the ARGs, until `--`. If
`POSIXLY_CORRECT` is set, the first ARG ends them too. The two letters may share
an argument, as in `-LP`, and the last one counts. A lone `-` and an empty
argument are ARGs.

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from this list. The first `--help`, `--version` or refused option ends the run, and
no path is printed.

```ken
-- The tool's own name for each option.
data Meaning = Logical | Physical | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'L'
      Proved
      b"--logical"
      Valueless
      b"print PWD, if it names the directory"
      Logical)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'P'
      Proved
      b"--physical"
      Valueless
      b"print the path without links (default)"
      Physical)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))

theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved

-- Whether `-L` counts, and whether there is an ARG.
data Asked = MkAsked Bool Bool

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Asked =
  read_described Meaning Asked b"pwd" options posix after_argument (MkAsked posix False) argv

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked logical ignored ↦
      match chosen {
        ChosenOperand _ ↦ Ok Ending Asked (MkAsked logical True);
        ChosenOption meaning _ ↦
          match meaning {
            Logical ↦ Ok Ending Asked (MkAsked True ignored);
            Physical ↦ Ok Ending Asked (MkAsked False ignored);
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"pwd (Ken examples)\n")
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: pwd [OPTION]...\n"
    (Cons Bytes b"Print the path of the working directory.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Cons Bytes b"\n"
    (Cons Bytes b"If POSIXLY_CORRECT is set, -L is the default.\n"
    (Nil Bytes)))))))
```

## The value of `PWD`

`PWD` is only a text that the tool was given, and it can be wrong: a program may
have changed its directory since. As GNU does, the tool prints it only if it

- starts with `/`, has no component `.` or `..`, and is not too long for the system,
  which takes no path of 4,096 octets or more;
- leads to the working directory. The tool looks at what `PWD` and `.` lead to, and
  compares the numbers of the device and of the inode.

In every other case it prints the path that the system has for the directory. So a
printed path always names the directory.

```ken
fn path_to_look_up (logical : Bool) (pwd : Option Bytes) : Option Bytes =
  match logical {
    False ↦ None Bytes;
    True ↦
      match pwd {
        None ↦ None Bytes;
        Some path ↦
          match usable path {
            False ↦ None Bytes;
            True ↦ pwd
          }
      }
  }

proc path_to_print
      (cap : Cap ReadOnly) (pwd : Option Bytes) (directory : Bytes)
    : HostIO ReadOnly Bytes
    visits [FS] =
  match pwd {
    None ↦ host_pure ReadOnly Bytes directory;
    Some path ↦
      host_bind
        ReadOnly
        Bool
        Bytes
        (leads_here cap path)
        (λhere.
          host_pure
            ReadOnly
            Bytes
            (match here {
              True ↦ path;
              False ↦ directory
            }))
  }

-- With `/.` at its end a path names what a link leads to, if that is a directory.
proc leads_here (cap : Cap ReadOnly) (path : Bytes) : HostIO ReadOnly Bool visits [FS] =
  host_bind
    ReadOnly
    (Result FileError FileMetadata)
    Bool
    (host_fs
      ReadOnly
      (Result FileError FileMetadata)
      (file_metadata ReadOnly cap (bytes_concat path b"/.")))
    (λthere.
      host_bind
        ReadOnly
        (Result FileError FileMetadata)
        Bool
        (host_fs ReadOnly (Result FileError FileMetadata) (file_metadata ReadOnly cap b"."))
        (λhere.
          host_pure
            ReadOnly
            Bool
            (match there {
              Err _ ↦ False;
              Ok one ↦
                match here {
                  Err _ ↦ False;
                  Ok other ↦ is_same_file one other
                }
            })))

fn usable (path : Bytes) : Bool =
  match leq_int (4096 : Int) (bytes_length path) {
    True ↦ False;
    False ↦
      match bytes_to_list path {
        Nil ↦ False;
        Cons first rest ↦
          match first {
            47 ↦ bool_not (has_dot_component (Cons UInt8 first rest));
            _ ↦ False
          }
      }
  }

-- Every component of a path that starts with `/` stands after a slash.
fn has_dot_component (path : List UInt8) : Bool =
  match path {
    Nil ↦ False;
    Cons octet rest ↦
      match octet {
        47 ↦ bool_or (starts_with_dots rest) (has_dot_component rest);
        _ ↦ has_dot_component rest
      }
  }

-- Whether the first component is `.` or `..`.
fn starts_with_dots (path : List UInt8) : Bool =
  match path {
    Nil ↦ False;
    Cons octet rest ↦
      match octet {
        46 ↦
          match rest {
            Nil ↦ True;
            Cons second more ↦
              match second {
                46 ↦ component_ends more;
                47 ↦ True;
                _ ↦ False
              }
          };
        _ ↦ False
      }
  }

fn component_ends (path : List UInt8) : Bool =
  match path {
    Nil ↦ True;
    Cons octet _ ↦
      match octet {
        47 ↦ True;
        _ ↦ False
      }
  }
```

## Writing

The warning comes first, on standard error. The path and its newline then go to
standard output in one write. `Capability.Process.Report` keeps whether that
failed. No message comes between the write and the end, so a loss is always
reported with its reason. A message that cannot be written is dropped, and the
exit is the same.

```ken
proc warn_if (ignored : Bool) : HostIO ReadOnly Report visits [Console] =
  match ignored {
    False ↦ host_pure ReadOnly Report no_report;
    True ↦ warn ReadOnly b"pwd" b"ignoring non-option arguments" no_report
  }

proc print_path (path : Bytes) (report : Report) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    Report
    ExitCode
    (put_text ReadOnly (bytes_concat path b"\n") report)
    (finish ReadOnly b"pwd")
```

## Exit codes

- **0:** The path was written, or the text of `--help` or `--version`.
- **1:** An option was refused, or standard output could not be written. Stderr says
  which, unless the reader of a pipe has gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **`--help` and `--version`** print this tool's own text.
- **A directory that was removed.** `ken run` ends before the tool starts, with
  its own message and exit 1. GNU prints `pwd: couldn't find directory entry in
  '..' with matching i-node` and exits 1.
- **A reader that goes away.** GNU dies of SIGPIPE. Ken ignores that signal,
  so the tool exits 1. Neither prints anything.
- **A standard output that is closed, or open only for reading,** takes every
  write, and the tool exits 0. GNU prints `pwd: write error: Bad file descriptor`
  and exits 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 5 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  600 generated command lines. The rows of the test run it in the interpreter only.
- **The checking dominates.** A run took about 12 s of processor time, nearly all
  of it before `main` starts.
