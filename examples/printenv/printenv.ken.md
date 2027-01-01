# `printenv`: print the environment, or the values of some names

`printenv [OPTION]... [NAME]...` prints what GNU `printenv` 9.7 prints with
`LC_ALL=C`. Without a NAME it prints the whole environment, one `NAME=VALUE`
per line, in the order in which it was given. With NAMEs it prints only their
values, one per line, in the order of the NAMEs:

```sh
ken run examples/printenv/printenv.ken.md -- [OPTION]... [NAME]...
```

| Option | Effect |
|---|---|
| `-0`, `--null` | end each entry or value with a NUL instead of a newline |
| `--help`, `--version` | print this tool's text and exit |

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

The program declares `program capabilities FS ReadOnly`, as the other
coreutils examples do, and never uses the filesystem. `RootExecution
Allow` lets root run it.

```ken
program capabilities FS ReadOnly, RootExecution Allow

import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Valueless,
    letter_and_name,
    letters_once,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, finish_early_with, finish_with, no_report, put_text)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (list_append, reverse)

const Env : Type = List (Prod Bytes Bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match read_command_line argv {
        Err ending ↦ finish_early_with ReadOnly b"printenv" 2 ending;
        Ok asked ↦
          match asked {
            MkAsked end names ↦
              emit (answer end (reverse Bytes names) (process_environment input))
          }
      }
  }
```

## Options

The options end at `--`, which is dropped, or at the first argument that is not an
option, which is a NAME. So in `printenv A -0` the `-0` is a NAME too, whether
`POSIXLY_CORRECT` is set or not. A lone `-` is a NAME, and so is an empty argument.

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from this list. The first `--help`, `--version` or refused option ends the run, and
no name is looked up then.

```ken
-- The tool's own name for each option.
data Meaning = EndsInNul | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      '0'
      Proved
      b"--null"
      Valueless
      b"end each entry or value with a NUL, not a newline"
      EndsInNul)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))

theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved

-- What ends each line of output, and the names so far, the last one first.
data Asked = MkAsked Bytes (List Bytes)

-- The first operand always ends the options.
fn read_command_line (argv : List Bytes) : Result Ending Asked =
  read_described
    Meaning
    Asked
    b"printenv"
    options
    True
    after_argument
    (MkAsked b"\n" (Nil Bytes))
    argv

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked end names ↦
      match chosen {
        ChosenOperand name ↦ Ok Ending Asked (MkAsked end (Cons Bytes name names));
        ChosenOption meaning _ ↦
          match meaning {
            EndsInNul ↦ Ok Ending Asked (MkAsked b"\0" names);
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"printenv (Ken examples)\n")
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: printenv [OPTION]... [NAME]...\n"
    (Cons Bytes b"Print the value of each NAME, or the whole environment if there is no NAME.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))
```

## The values of a name

`process_environment` gives the entries in order, each split at its first `=`.
Names and values are octets and need not be UTF-8.

**A name can stand twice.** A shell keeps only one entry for a name, but a
program that starts another with `execve` can pass several. `printenv NAME`
prints the value of each, in order, so `values` does not stop at the first.

A NAME that holds `=` is never set, because no entry's name holds one. An empty
NAME is never set either, as for GNU, but an entry can have an empty name: `=x`
is the empty name with the value `x`. So the tool does not look for it.

```ken
-- The lines to write, and whether every name was set.
data Answer = MkAnswer (List Bytes) Bool

fn answer (end : Bytes) (names : List Bytes) (env : Env) : Answer =
  match names {
    Nil ↦ MkAnswer (entries end env) True;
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

fn look_up (end : Bytes) (names : List Bytes) (env : Env) : Answer =
  match names {
    Nil ↦ MkAnswer (Nil Bytes) True;
    Cons name rest ↦ values_first (values_of end name env) (look_up end rest env)
  }

fn values_first (found : List Bytes) (later : Answer) : Answer =
  match later {
    MkAnswer lines all_set ↦
      match found {
        Nil ↦ MkAnswer lines False;
        Cons _ _ ↦ MkAnswer (list_append Bytes found lines) all_set
      }
  }

fn values_of (end : Bytes) (name : Bytes) (env : Env) : List Bytes =
  match bytes_to_list name {
    Nil ↦ Nil Bytes;
    Cons _ _ ↦ values end name env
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
```

## Writing

All lines go to one write, after they are joined. With nothing to print there
is no write, so a standard output that takes no data is not an error then.

`Capability.Process.Report` writes the lines and keeps whether that failed.
`finish_with` takes two exit codes: 2 if the output was lost, whether or not every
NAME was set, and otherwise 0 or 1 by the NAMEs. No message comes after the one
write, so a loss is always reported with its reason. A message that cannot be
written is dropped, and the exit is the same.

```ken
proc emit (found : Answer) : HostIO ReadOnly ExitCode visits [Console] =
  match found {
    MkAnswer lines all_set ↦
      host_bind
        ReadOnly
        Report
        ExitCode
        (match lines {
          Nil ↦ host_pure ReadOnly Report no_report;
          Cons _ _ ↦ put_text ReadOnly (bytes_join lines) no_report
        })
        (finish_with
          ReadOnly
          b"printenv"
          2
          (match all_set {
            True ↦ ExitCode.Success;
            False ↦ ExitCode.Failure 1
          }))
  }
```

## Exit codes

- **0:** Every NAME was set and its values were written, or no NAME was given
  and the environment was written, or the text of `--help` or `--version`.
- **1:** At least one NAME is not set.
- **2:** An option was refused, or standard output could not be written. Stderr
  says which, unless the reader of a pipe has gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **`--help` and `--version`** print this tool's own text.
- **An entry without `=`** does not reach the tool. GNU prints it when no NAME is
  given. Neither finds it by a NAME.
- **An entry named `KEN_CLI_WORKER_CHILD_FAULT_FD`** does not reach the tool
  under `ken run`, which uses that name for its own worker process. GNU has no
  such name.
- **A long output that cannot be written.** The tool always gives the reason.
  GNU left it out for a line of more than 4,096 octets on a full device, and
  gave it for some longer outputs to a file that reached its largest size.
- **A reader that goes away.** GNU dies of SIGPIPE. Ken ignores that signal,
  so the tool exits 2. Neither prints anything.
- **A standard output that is closed, or open only for reading,** takes every
  write, and the exit is the same as for a write that worked. GNU prints
  `printenv: write error: Bad file descriptor` and exits 2.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 4 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  500 generated command lines, some of them on a full device. The test rows run in
  the interpreter only.
- **The checking dominates.** A run took about 20 s on a busy machine, nearly
  all of it before `main` starts. The time of a NAME grows with the number of
  entries, because each entry's name is split into octets for the comparison:
  about 1 ms for each entry, so 160 s for three NAMEs in an environment of
  60,000 entries. Printing all of those took about 45 s.
