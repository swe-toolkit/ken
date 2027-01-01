# `whoami`: print the name of the user

`whoami` prints the name of the user whose rights a program has. It prints what
GNU `whoami` 9.7 prints with `LC_ALL=C`.

```sh
ken run examples/whoami/whoami.ken.md -- [OPTION]
```

| Option | Effect |
|---|---|
| `--help`, `--version` | print this tool's text and exit |

A process has two users, a real one who started it and an effective one who gives
it its rights. `whoami` names the effective one, as `id -un` does. The two differ
in a program that runs with the rights of its owner.

## Contents

1. [The program](#the-program)
2. [The name](#the-name)
3. [The texts](#the-texts)
4. [Exit codes](#exit-codes)
5. [Divergences from GNU](#divergences-from-gnu)
6. [Authoring findings](#authoring-findings)

## The program

The options are read first, all of them. An operand is refused after that, so
`whoami x -y` complains about `-y`.

The tool touches no file, so it declares no right to any. Nothing it does is
dangerous as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Process.Exit (host_bind)

import Capability.Process.Options (Ending, first_operand_ends, misuse, read_operands)

import Capability.Process.Report (Report, finish, finish_early, no_report, put_text, stop)

import Capability.System.Accounts (OfUser, name_of, name_or_problem, this_process)

import Capability.System.Host (identity_effective_user)

import Data.Binary.BytesJoin (bytes_join)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_operands b"whoami" help_text version_text (first_operand_ends env) argv {
        Err ending ↦ finish_early NoAccess b"whoami" ending;
        Ok operands ↦
          match operands {
            Nil ↦ print_user;
            Cons first _ ↦
              finish_early
                NoAccess
                b"whoami"
                (misuse b"whoami" (bytes_concat b"extra operand " (quote_operand_bytes first)))
          }
      }
  }
```

## The name

The system knows the user by a number, and the account database has the name. A
number without a name gives a message and no output. If the database fails, the
message has the reason, so the two can be told apart.

```ken
proc print_user : HostIO NoAccess ExitCode visits [System, Console] =
  host_bind
    NoAccess
    (Result Bytes ProcessIdentity)
    ExitCode
    (this_process NoAccess)
    (λanswer.
      match answer {
        Err problem ↦ stop NoAccess b"whoami" problem;
        Ok identity ↦ print_name (identity_effective_user identity)
      })

proc print_name (user : Int) : HostIO NoAccess ExitCode visits [System, Console] =
  host_bind
    NoAccess
    (Result IOError (Option Bytes))
    ExitCode
    (name_of NoAccess OfUser user)
    (λfound.
      match name_or_problem OfUser user found {
        Err problem ↦ stop NoAccess b"whoami" problem;
        Ok name ↦
          host_bind
            NoAccess
            Report
            ExitCode
            (put_text NoAccess (bytes_concat name b"\n") no_report)
            (finish NoAccess b"whoami")
      })
```

## The texts

```ken
const version_text : Bytes = b"whoami (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: whoami [OPTION]\n"
    (Cons Bytes b"Print the name of the effective user of this process.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"      --help     print this text\n"
    (Cons Bytes b"      --version  print the tool's name\n"
    (Nil Bytes))))))
```

## Exit codes

- **0:** The name was printed, or the text of `--help` or `--version`.
- **1:** An argument was refused, the user has no name, a look-up failed, or
  standard output could not be written. Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **The numbers of the process** come from one call. If the system refuses the
  list of groups, `whoami` fails too, although it needs no group. GNU prints the
  name.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word.
  `ken` ignores that signal, so the tool reports `write error: Broken pipe` and
  exits with 1.
- **A closed standard output** takes the line, with exit 0. GNU prints `write
  error: Bad file descriptor` and exits with 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 12 s with an optimized
  compiler. The program gives GNU's output, messages and exit code for all 38
  recorded command lines of this tool. The rows of the test itself run it under
  `ken run` only.
- **The tool has no part of its own but the order of the steps.** The options,
  the look-up and the exit code come from the catalog.
