# `dirname`: print paths without their last component

`dirname [OPTION]... NAME...` prints each NAME without its last component, as GNU
`dirname` 9.7 does with `LC_ALL=C`:

```sh
ken run examples/dirname/dirname.ken.md -- [OPTION]... NAME...
```

| Option | Effect |
|---|---|
| `-z`, `--zero` | end each result with a NUL instead of a newline |
| `--help`, `--version` | print this tool's text and exit |

A NAME is a text here. The tool does not look at the filesystem, so the file need
not exist, and a link is not followed.

## Contents

1. [The entry point](#the-entry-point)
2. [What is printed](#what-is-printed)
3. [Options](#options)
4. [Exit codes](#exit-codes)
5. [Divergences from GNU](#divergences-from-gnu)
6. [Authoring findings](#authoring-findings)

## The entry point

The options are read first, all of them. All results go out in one write, after the
whole command line is accepted.

The tool touches no file, so it declares no right to any. Nothing it does is
dangerous as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Filesystem.Path.Name (dir_name)

import Capability.Process.Exit (host_bind)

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

import Capability.Process.Report (Report, finish, finish_early, no_report, put_text)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (map, reverse)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_command_line (first_operand_ends env) argv {
        Err ending ↦ finish_early NoAccess b"dirname" ending;
        Ok asked ↦
          match asked {
            MkAsked end names ↦
              match reverse Bytes names {
                Nil ↦ finish_early NoAccess b"dirname" (misuse b"dirname" b"missing operand");
                Cons first rest ↦ print_parents end (Cons Bytes first rest)
              }
          }
      }
  }
```

## What is printed

`dir_name` of `Capability.Filesystem.Path.Name` drops the slashes at the end, the
last component, and all slashes before it. What remains is printed octet by octet,
so `//usr/lib` gives `//usr`, and `a///b//c///` gives `a///b`. A NAME without a
slash before its last component gives `.`, and one that hangs on the first slashes
gives `/`. `.` and `..` are components like others: `x/..` gives `x`.

The laws of that package fix this for every NAME that has an octet other than a
slash: `name_bare` has the `.`, `name_root` the `/`, `name_split` what stands before
the slashes, and `trailing_slash_inert` says that a slash at the end changes
nothing. An empty NAME gives `.`, and one of slashes only gives `/`, by definition.

```ken
proc print_parents
      (end : Bytes) (names : List Bytes)
    : HostIO NoAccess ExitCode
    visits [Console] =
  host_bind
    NoAccess
    Report
    ExitCode
    (put_text
      NoAccess
      (bytes_join (map Bytes Bytes (λname. bytes_concat (dir_name name) end) names))
      no_report)
    (finish NoAccess b"dirname")
```

## Options

Options may stand before, between or after the NAMEs, until `--`, so `dirname a -z`
prints `.` and a NUL. If `POSIXLY_CORRECT` is in the environment, the first NAME ends
them. A lone `-` and an empty argument are NAMEs.

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from this list.

```ken
-- The tool's own name for each option.
data Meaning = EndsInNul | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'z'
      Proved
      b"--zero"
      Valueless
      b"end each result with a NUL, not a newline"
      EndsInNul)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))

theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved

-- What ends each result, and the NAMEs so far, the last one first.
data Asked = MkAsked Bytes (List Bytes)

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Asked =
  read_described
    Meaning
    Asked
    b"dirname"
    options
    posix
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
            PrintsVersion ↦ Err Ending Asked (OwnText b"dirname (Ken examples)\n")
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: dirname [OPTION]... NAME...\n"
    (Cons Bytes b"Print each NAME without its last component, or . if it has only one.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))
```

## Exit codes

- **0:** Every result was written, or the text of `--help` or `--version`.
- **1:** An option was refused, there was no NAME, or standard output could not be
  written. Stderr says which, unless the reader of a pipe has gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **A closed standard output** takes the results, with exit 0. GNU prints
  `dirname: write error: Bad file descriptor` and exits with 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 4 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  500 generated command lines. The rows of the test run it under `ken run` only.
