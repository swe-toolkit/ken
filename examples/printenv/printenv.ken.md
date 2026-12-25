# `printenv`: print the environment, or the values of some names

`printenv [-0] [--] [NAME]...` prints what GNU `printenv` 9.7 prints with
`LC_ALL=C`. Without a NAME it prints the whole environment, one `NAME=VALUE`
per line, in the order in which it was given. With NAMEs it prints only their
values, one per line, in the order of the NAMEs. `-0` ends each of them with a
NUL instead of a newline:

```sh
ken run examples/printenv/printenv.ken.md -- [-0] [--] [NAME]...
```

A NAME that is not set prints nothing, and the exit is then 1. The other NAMEs
are still printed.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [The values of a name](#the-values-of-a-name)
4. [Writing](#writing)
5. [Exit codes](#exit-codes)
6. [Divergences from GNU](#divergences-from-gnu)
7. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`, as the other
coreutils examples do, and never uses the filesystem.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (NoneLost, after_write, write_error_text)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Collections.Derived (list_append)

const Env : Type = List (Prod Bytes Bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match read_options b"\n" argv {
        Refused problem ↦ misuse problem;
        Print end names ↦ emit (report end names (process_environment input))
      }
  }
```

## Options

`-0` is the only option. It may stand more than once, in one argument or in
several. The options end at `--`, which is dropped, or at the first argument
that is not an option, which is a NAME. So in `printenv A -0` the `-0` is a
NAME too. A lone `-` is a NAME, and so is an empty argument.

Any other option is refused, with the message GNU has for an option it does not
know. Nothing else is printed then.

```ken
-- What ends each line of output, and the names.
data Reading = Refused Bytes | Print Bytes (List Bytes)

data Argument = Name | EndOfOptions | Nul | Unknown Bytes

fn read_options (end : Bytes) (argv : List Bytes) : Reading =
  match argv {
    Nil ↦ Print end argv;
    Cons first rest ↦
      match argument_kind first {
        Name ↦ Print end argv;
        EndOfOptions ↦ Print end rest;
        Nul ↦ read_options b"\0" rest;
        Unknown problem ↦ Refused problem
      }
  }

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Name;
    Cons first more ↦
      match first {
        45 ↦
          match more {
            Nil ↦ Name;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ Unknown (quoted b"unrecognized option '" argument)
                  };
                _ ↦ letters more
              }
          };
        _ ↦ Name
      }
  }

fn letters (octets : List UInt8) : Argument =
  match octets {
    Nil ↦ Nul;
    Cons letter more ↦
      match letter {
        48 ↦ letters more;
        _ ↦
          Unknown
            (quoted b"invalid option -- '" (list_to_bytes (Cons UInt8 letter (Nil UInt8))))
      }
  }

fn quoted (before : Bytes) (text : Bytes) : Bytes = bytes_concat before (bytes_concat text b"'")
```

## The values of a name

`process_environment` gives the entries in order, each split at its first `=`.
Names and values are octets and need not be UTF-8.

**A name can stand twice.** A shell keeps only one entry for a name, but a
program that starts another with `execve` can pass several. `printenv NAME`
prints the value of each, in order, so `values` does not stop at the first.

A NAME that holds `=` is never set. The test is needed because the host passes
on an entry such as `=x=y` as the name `=x` with the value `y`.

```ken
-- The lines to write, and whether every name was set.
data Report = MkReport (List Bytes) Bool

fn report (end : Bytes) (names : List Bytes) (env : Env) : Report =
  match names {
    Nil ↦ MkReport (entries end env) True;
    Cons _ _ ↦ look_up end names env
  }

fn entries (end : Bytes) (env : Env) : List Bytes =
  match env {
    Nil ↦ Nil Bytes;
    Cons entry rest ↦
      match entry {
        MkProd name value ↦
          Cons
            Bytes
            (bytes_concat name (bytes_concat b"=" (bytes_concat value end)))
            (entries end rest)
      }
  }

fn look_up (end : Bytes) (names : List Bytes) (env : Env) : Report =
  match names {
    Nil ↦ MkReport (Nil Bytes) True;
    Cons name rest ↦ values_first (values_of end name env) (look_up end rest env)
  }

fn values_first (found : List Bytes) (later : Report) : Report =
  match later {
    MkReport lines all_set ↦
      match found {
        Nil ↦ MkReport lines False;
        Cons _ _ ↦ MkReport (list_append Bytes found lines) all_set
      }
  }

fn values_of (end : Bytes) (name : Bytes) (env : Env) : List Bytes =
  match holds_equals (bytes_to_list name) {
    True ↦ Nil Bytes;
    False ↦ values end name env
  }

fn values (end : Bytes) (name : Bytes) (env : Env) : List Bytes =
  match env {
    Nil ↦ Nil Bytes;
    Cons entry rest ↦
      match entry {
        MkProd key value ↦
          match bytes_deceq_eq key name {
            True ↦ Cons Bytes (bytes_concat value end) (values end name rest);
            False ↦ values end name rest
          }
      }
  }

fn holds_equals (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet more ↦
      match octet {
        61 ↦ True;
        _ ↦ holds_equals more
      }
  }
```

## Writing

All lines go to one write, after they are joined. Joining each line to all the
text before it would copy every octet again for each line. `joined` puts
neighbours together in pairs, round after round, so an octet is copied once in
each round, and each round halves the number of pieces. `echo` joins its
arguments in the same way.

With nothing to print there is no write, so a standard output that takes no
data is not an error then.

```ken
fn joined (rounds : List Bytes) (parts : List Bytes) : Bytes =
  match parts {
    Nil ↦ b"";
    Cons first more ↦
      match more {
        Nil ↦ first;
        Cons _ _ ↦
          match rounds {
            Nil ↦ first;
            Cons _ fewer ↦ joined fewer (paired parts)
          }
      }
  }

fn paired (parts : List Bytes) : List Bytes =
  match parts {
    Nil ↦ Nil Bytes;
    Cons first more ↦
      match more {
        Nil ↦ parts;
        Cons second rest ↦ Cons Bytes (bytes_concat first second) (paired rest)
      }
  }

proc emit (found : Report) : HostIO APartial ExitCode visits [Console] =
  match found {
    MkReport lines all_set ↦
      match lines {
        Nil ↦ host_pure APartial ExitCode (exit_for all_set);
        -- `more` only bounds the rounds: one fewer than there are lines, which
        -- is never too few.
        Cons first more ↦ emit_text (joined more (Cons Bytes first more)) all_set
      }
  }

fn exit_for (all_set : Bool) : ExitCode =
  match all_set {
    True ↦ ExitCode.Success;
    False ↦ ExitCode.Failure 1
  }
```

A failed write is reported with the record of lost output in
`Capability.System.ErrorText`, and the exit is then 2, whether or not every
NAME was set. No message comes after the one write, so the record always holds
the reason. A message that cannot be written is dropped, and the exit is the
same.

```ken
proc emit_text (text : Bytes) (all_set : Bool) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match write_error_text (after_write written NoneLost) {
        None ↦ host_pure APartial ExitCode (exit_for all_set);
        Some problem ↦ complain problem
      })

proc misuse (problem : Bytes) : HostIO APartial ExitCode visits [Console] =
  complain (bytes_concat problem b"\nTry 'printenv --help' for more information.")

proc complain (problem : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat b"printenv: " (bytes_concat problem b"\n"))))
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 2))
```

## Exit codes

- **0:** Every NAME was set and its values were written, or no NAME was given
  and the environment was written.
- **1:** At least one NAME is not set.
- **2:** An option was refused, or standard output could not be written. Stderr
  says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Long options** are refused like unknown ones, with exit 2. GNU has `--null`
  for `-0`, `--help` and `--version`.
- **An entry without `=`, or whose only `=` comes first,** such as `=x`, does not
  reach the tool. GNU prints it when no NAME is given. Neither finds it by a
  NAME.
- **An entry named `KEN_CLI_WORKER_CHILD_FAULT_FD`** does not reach the tool
  under `ken run`, which uses that name for its own worker process. GNU has no
  such name.
- **A long output that cannot be written.** The tool always gives the reason.
  GNU left it out for a line of more than 4,096 octets on a full device, and
  gave it for some longer outputs to a file that reached its largest size.
- **A reader that goes away.** GNU dies of SIGPIPE. Ken ignores that signal,
  so the tool prints `printenv: write error: Broken pipe` and exits 2.
- **A standard output that is closed, or open only for reading,** takes every
  write, and the exit is the same as for a write that worked. GNU prints
  `printenv: write error: Bad file descriptor` and exits 2.

## Authoring findings

- **The native build is refused.** `ken native-build` ends after about three
  minutes with

  ```text
  unsupported runtime-IR lowering: PrimitiveCall: list_to_bytes requires a
  statically shaped List UInt8 in native lowering
  ```

  This was the first answer, and no way around it was looked for. The tool runs
  in the interpreter and makes no native claim.
- **The checking dominates.** A run took about 20 s on a busy machine, nearly
  all of it before `main` starts. The time of a NAME grows with the number of
  entries, because each entry's name is split into octets for the comparison:
  about 1 ms for each entry, so 160 s for three NAMEs in an environment of
  60,000 entries. Printing all of those took about 45 s.
