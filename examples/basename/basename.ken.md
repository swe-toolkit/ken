# `basename`: print the last component of paths

`basename` prints the last component of each NAME, as GNU `basename` 9.7 does with
`LC_ALL=C`, and removes a SUFFIX from it if one is given:

```sh
ken run examples/basename/basename.ken.md -- NAME [SUFFIX]
ken run examples/basename/basename.ken.md -- OPTION... NAME...
```

| Option | Effect |
|---|---|
| `-a`, `--multiple` | take every operand as a NAME |
| `-s`, `--suffix=SUFFIX` | remove SUFFIX from each result; implies `-a` |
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

import Capability.Filesystem.Path.Name (base_name, strip_suffix)

import Capability.Process.Exit (host_bind)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    ValueMustFollow,
    Valueless,
    letter_and_name,
    letters_once,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, finish, finish_early, no_report, put_text)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (map, reverse)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match read_command_line argv {
        Err ending ↦ finish_early NoAccess b"basename" ending;
        Ok asked ↦
          match asked {
            MkAsked settings operands ↦
              match plan settings (reverse Bytes operands) {
                Refused problem ↦
                  finish_early NoAccess b"basename" (misuse b"basename" problem);
                Print texts ↦
                  host_bind
                    NoAccess
                    Report
                    ExitCode
                    (put_text NoAccess (bytes_join texts) no_report)
                    (finish NoAccess b"basename")
              }
          }
      }
  }
```

## What is printed

Without `-a` and `-s` there is one NAME, and a second operand is the SUFFIX. A third
one is refused. With either option every operand is a NAME.

```ken
data Plan = Print (List Bytes) | Refused Bytes

fn plan (settings : Settings) (operands : List Bytes) : Plan =
  match operands {
    Nil ↦ Refused b"missing operand";
    Cons name rest ↦
      match settings {
        MkSettings multiple suffix end ↦
          match multiple {
            True ↦ Print (results suffix end operands);
            False ↦
              match rest {
                Nil ↦ Print (results suffix end operands);
                Cons second extra ↦
                  match extra {
                    Nil ↦ Print (results second end (Cons Bytes name (Nil Bytes)));
                    Cons third _ ↦
                      Refused (bytes_concat b"extra operand " (quote_operand_bytes third))
                  }
              }
          }
      }
  }

fn results (suffix : Bytes) (end : Bytes) (names : List Bytes) : List Bytes =
  map Bytes Bytes (λname. bytes_concat (strip_suffix suffix (base_name name)) end) names
```

`base_name` of `Capability.Filesystem.Path.Name` drops the slashes at the end and
gives what stands behind the last slash before them: `a/b/` gives `b`. `/` and `//`
give `/`, and an empty NAME gives an empty line. `.` and `..` are components like
others: `x/..` gives `..`.

`strip_suffix` removes the SUFFIX from that, so `/x/y.c/` with the SUFFIX `.c` gives
`y`. It removes it only if something remains: `.txt` with the SUFFIX `.txt` stays. An
empty SUFFIX removes nothing.

The laws of that package fix this for every NAME that has an octet other than a
slash. `name_bare`, `name_root` and `name_split` have the last component of a NAME
without a slash before it, of one that hangs on the first slashes, and of one behind
a parent. `trailing_slash_inert` says that a slash at the end changes nothing, and
`suffix_strip` has both cases of the SUFFIX.

## Options

The first operand ends the options, as `--` does, so `basename a -s .c` has three
operands and is refused. Letters may share an argument, and `s` takes the rest of it
as its SUFFIX, or the next argument: `-as.c` and `-zs .c` are both accepted. If `-s`
is given twice, the last SUFFIX counts. A lone `-` and an empty argument are NAMEs.

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from this list.

```ken
-- The tool's own name for each option.
data Meaning = Multiple | TakesSuffix | EndsInNul | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'a'
      Proved
      b"--multiple"
      Valueless
      b"take every operand as a NAME"
      Multiple)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      's'
      Proved
      b"--suffix"
      (ValueMustFollow b"SUFFIX")
      b"remove SUFFIX from each result; implies -a"
      TakesSuffix)
  (Cons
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
  (Nil (Described Meaning))))))

theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved

-- Whether every operand is a NAME, the SUFFIX, and what ends each result.
data Settings = MkSettings Bool Bytes Bytes

-- The settings, and the operands so far, the last one first.
data Asked = MkAsked Settings (List Bytes)

-- The first operand always ends the options.
fn read_command_line (argv : List Bytes) : Result Ending Asked =
  read_described
    Meaning
    Asked
    b"basename"
    options
    True
    after_argument
    (MkAsked (MkSettings False b"" b"\n") (Nil Bytes))
    argv

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked settings operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Asked (MkAsked settings (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match settings {
            MkSettings multiple suffix end ↦
              match meaning {
                Multiple ↦ Ok Ending Asked (MkAsked (MkSettings True suffix end) operands);
                TakesSuffix ↦
                  Ok
                    Ending
                    Asked
                    (MkAsked
                      (MkSettings
                        True
                        (match value {
                          None ↦ suffix;
                          Some given ↦ given
                        })
                        end)
                      operands);
                EndsInNul ↦
                  Ok Ending Asked (MkAsked (MkSettings multiple suffix b"\0") operands);
                PrintsHelp ↦ Err Ending Asked (OwnText help_text);
                PrintsVersion ↦ Err Ending Asked (OwnText b"basename (Ken examples)\n")
              }
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: basename NAME [SUFFIX]\n"
    (Cons Bytes b"   or: basename OPTION... NAME...\n"
    (Cons Bytes b"Print the last component of each NAME, without the SUFFIX.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))
```

`-s` always comes with a value, because its rule says `ValueMustFollow`. The step
cannot see that, so it has an arm for none.

## Exit codes

- **0:** Every result was written, or the text of `--help` or `--version`.
- **1:** An option or an operand was refused, there was no NAME, or standard output
  could not be written. Stderr says which, unless the reader of a pipe has gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **A closed standard output** takes the results, with exit 0. GNU prints
  `basename: write error: Bad file descriptor` and exits with 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 5 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  500 generated command lines. The rows of the test run it under `ken run` only.
