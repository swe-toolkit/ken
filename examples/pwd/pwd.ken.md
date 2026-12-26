# `pwd`: print the working directory

`pwd [-LP]... [--] [ARG]...` prints what GNU `pwd` 9.7 prints with `LC_ALL=C`:
the path of the directory it runs in, and a newline.

```sh
ken run examples/pwd/pwd.ken.md -- [-LP]... [--] [ARG]...
```

- **`-P`** prints the path that the system has for the directory. It holds no
  symbolic link. This is what happens without an option too.
- **`-L`** prints the value of `PWD` instead, if that names the directory. A shell
  keeps there the path by which its user came, links included. In some cases
  the tool [cannot know](#the-value-of-pwd) whether `PWD` names the directory.
  It then says so and prints no path.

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

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem. The path of the working
directory comes with the arguments and the environment.

If `POSIXLY_CORRECT` is in the environment, even empty, `-L` is what happens
without an option.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Arguments (process_arguments)

import Capability.Process.Environment (environment_value, process_environment)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.WorkingDirectory (process_working_directory)

import Capability.System.ErrorText (NoneLost, after_write, write_error_text)

import Core.Classes.LawfulClasses (bool_not, bool_or, uint8_deceq_eq)

import Core.Logic.Compare (list_eq)

import Data.Sums.Combinators (is_some)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  let
    env : List (Prod Bytes Bytes) = process_environment input;
    posix : Bool = is_some Bytes (environment_value b"POSIXLY_CORRECT" env)
  in
    match read_options posix (MkOptions posix False) (process_arguments input) {
      Err problem ↦ misuse problem;
      Ok options ↦
        match options {
          MkOptions logical ignored ↦
            warn_then
              ignored
              (answer
                (path_to_print
                  logical
                  (environment_value b"PWD" env)
                  (process_working_directory input)))
        }
    }
```

## Options

Options may stand before, between and after the ARGs, until `--`. If
`POSIXLY_CORRECT` is set, the first ARG ends them too. The two letters may share
an argument, as in `-LP`, and the last one counts. A lone `-` and an empty
argument are ARGs.

Any other option is refused with GNU's message, and no path is printed. The
arguments are read in order, and the first one that is refused ends the run.

```ken
-- Whether `-L` counts, and whether there is an ARG.
data Options = MkOptions Bool Bool

fn read_options (posix : Bool) (seen : Options) (argv : List Bytes) : Result Bytes Options =
  match argv {
    Nil ↦ Ok Bytes Options seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Bytes Options (with_operand seen);
            False ↦ read_options posix (with_operand seen) rest
          };
        EndOfOptions ↦
          match rest {
            Nil ↦ Ok Bytes Options seen;
            Cons _ _ ↦ Ok Bytes Options (with_operand seen)
          };
        LongOption ↦ Err Bytes Options (quoted b"unrecognized option '" first);
        Letters letters ↦
          match read_letters seen letters {
            Err problem ↦ Err Bytes Options problem;
            Ok changed ↦ read_options posix changed rest
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption | Letters (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first more ↦
      match first {
        45 ↦
          match more {
            Nil ↦ Operand;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption
                  };
                _ ↦ Letters more
              }
          };
        _ ↦ Operand
      }
  }

fn read_letters (seen : Options) (letters : List UInt8) : Result Bytes Options =
  match letters {
    Nil ↦ Ok Bytes Options seen;
    Cons letter more ↦
      match letter {
        76 ↦ read_letters (with_logical True seen) more;
        80 ↦ read_letters (with_logical False seen) more;
        _ ↦
          Err
            Bytes
            Options
            (quoted b"invalid option -- '" (list_to_bytes (Cons UInt8 letter (Nil UInt8))))
      }
  }

fn with_logical (logical : Bool) (seen : Options) : Options =
  match seen {
    MkOptions _ ignored ↦ MkOptions logical ignored
  }

fn with_operand (seen : Options) : Options =
  match seen {
    MkOptions logical _ ↦ MkOptions logical True
  }

fn quoted (before : Bytes) (text : Bytes) : Bytes = bytes_concat before (bytes_concat text b"'")
```

## The value of `PWD`

`PWD` is only a text that the tool was given, and it can be wrong: a program may
have changed its directory since. GNU looks both paths up and compares what it
finds. A Ken program can look only at files under the directory it was started
in, so this tool compares the texts:

1. **`PWD` cannot be used.** It is not set, does not start with `/`, has a
   component `.` or `..`, or is too long for the system, which takes no path of
   4,096 octets or more. The path of the directory is printed, as by GNU.
2. **`PWD` is the path of the directory,** apart from repeated or final slashes.
   It is printed as it stands, also as by GNU.
3. **`PWD` is another path.** It may lead to the directory through a link, or it
   may lead somewhere else, or nowhere. GNU prints `PWD` in the first case and
   the path of the directory in the others. The tool cannot tell them apart, so
   it prints neither.

So a printed path always names the directory: it is the system's own path, or
that path with more slashes. The message about the third case names `-P`, which
never needs `PWD`.

```ken
-- `None` if the tool cannot know the path.
fn path_to_print (logical : Bool) (pwd : Option Bytes) (directory : Bytes) : Option Bytes =
  match logical {
    False ↦ Some Bytes directory;
    True ↦
      match pwd {
        None ↦ Some Bytes directory;
        Some path ↦
          match usable path {
            False ↦ Some Bytes directory;
            True ↦
              match same_but_for_slashes path directory {
                True ↦ Some Bytes path;
                False ↦ None Bytes
              }
          }
      }
  }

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

fn same_but_for_slashes (a : Bytes) (b : Bytes) : Bool =
  list_eq UInt8 uint8_deceq_eq (squeezed (bytes_to_list a)) (squeezed (bytes_to_list b))

-- Without each slash that stands before another one or at the end.
fn squeezed (path : List UInt8) : List UInt8 =
  match path {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match octet {
        47 ↦
          match component_ends rest {
            True ↦ squeezed rest;
            False ↦ Cons UInt8 octet (squeezed rest)
          };
        _ ↦ Cons UInt8 octet (squeezed rest)
      }
  }
```

## Writing

The warning comes first, on standard error. The path and its newline then go to
standard output in one write. A failed write is reported with the record of
lost output in `Capability.System.ErrorText`. No message comes between the write
and the report, so the report always has the reason. A message that cannot be
written is dropped, and the exit is the same.

```ken
proc warn_then
      (ignored : Bool) (next : HostIO APartial ExitCode)
    : HostIO APartial ExitCode
    visits [Console] =
  match ignored {
    False ↦ next;
    True ↦ say_then b"ignoring non-option arguments" next
  }

proc answer (path : Option Bytes) : HostIO APartial ExitCode visits [Console] =
  match path {
    None ↦ complain b"cannot tell whether PWD names the working directory; try -P";
    Some text ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (host_console
          APartial
          (Result IOError Unit)
          (write ConsoleStream.Stdout (bytes_concat text b"\n")))
        (λwritten.
          match write_error_text (after_write written NoneLost) {
            None ↦ host_pure APartial ExitCode ExitCode.Success;
            Some problem ↦ complain problem
          })
  }

proc misuse (problem : Bytes) : HostIO APartial ExitCode visits [Console] =
  complain (bytes_concat problem b"\nTry 'pwd --help' for more information.")

proc complain (problem : Bytes) : HostIO APartial ExitCode visits [Console] =
  say_then problem (host_pure APartial ExitCode (ExitCode.Failure 1))

proc say_then
      (text : Bytes) (next : HostIO APartial ExitCode)
    : HostIO APartial ExitCode
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat b"pwd: " (bytes_concat text b"\n"))))
    (λ_. next)
```

## Exit codes

- **0:** The path was written.
- **1:** An option was refused, the tool cannot tell whether `PWD` names the
  directory, or standard output could not be written. Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Another path in `PWD`** is refused under `-L`, with exit 1, [because the tool
  cannot look it up](#the-value-of-pwd). GNU prints it if it leads to the
  directory, and otherwise prints the path of the directory.
- **A directory above that may not be searched.** GNU cannot look up any `PWD`
  that passes through it, so under `-L` it prints the path of the directory. The
  tool does not look, and cannot tell. It prints a `PWD` that differs from that
  path only in slashes as it stands, so its answer may have slashes that GNU's
  has not.
- **Long options** are refused like unknown ones, with exit 1. GNU has
  `--logical` for `-L`, `--physical` for `-P`, `--help` and `--version`.
- **A directory that was removed.** `ken run` ends before the tool starts, with
  its own message and exit 1. GNU prints `pwd: couldn't find directory entry in
  '..' with matching i-node` and exits 1.
- **A reader that goes away.** GNU dies of SIGPIPE. Ken ignores that signal,
  so the tool prints `pwd: write error: Broken pipe` and exits 1.
- **A standard output that is closed, or open only for reading,** takes every
  write, and the tool exits 0. GNU prints `pwd: write error: Bad file descriptor`
  and exits 1.

## Authoring findings

- **The native build is refused.** `ken native-build` ends after about three
  minutes with

  ```text
  unsupported runtime-IR lowering: PrimitiveCall: list_to_bytes requires a
  statically shaped List UInt8 in native lowering
  ```

  This was the first answer, and no way around it was looked for. The tool runs
  in the interpreter and makes no native claim.
- **The checking dominates.** A run took about 12 s of processor time, nearly all
  of it before `main` starts.
