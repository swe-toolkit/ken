# `nproc`: print how many processors a program may use

`nproc [OPTION]...` prints what GNU `nproc` 9.7 prints with `LC_ALL=C`: one number,
which is at least 1.

```sh
ken run examples/nproc/nproc.ken.md -- [OPTION]...
```

| Option | Meaning |
|---|---|
| `--all` | count the processors that the system has, not those that this process may use |
| `--ignore=N` | leave N processors out |
| `--help`, `--version` | print this tool's text and exit |

Two variables of the environment change the number, unless `--all` is given:

| Variable | Meaning |
|---|---|
| `OMP_NUM_THREADS` | the number to print, whatever the system says |
| `OMP_THREAD_LIMIT` | the largest number to print |

## Contents

1. [The program](#the-program)
2. [The answer](#the-answer)
3. [Variables](#variables)
4. [Options](#options)
5. [Writing](#writing)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU](#divergences-from-gnu)
8. [Authoring findings](#authoring-findings)

## The program

The options are read first, all of them. An argument that is no option is refused
after that, so `nproc x --bad` complains about `--bad`. Then the system is asked once
for both of its numbers.

The tool touches no file, so it declares no right to any. Nothing it does is
dangerous as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Parsing.Numeric (decimal_text)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Refusal,
    ValueMustFollow,
    Valueless,
    first_operand_ends,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, finish, finish_early, no_report, put_text, stop)

import Capability.System.ErrorText (io_error_text)

import Capability.System.Host (processors_installed, processors_usable, system_processors)

import Core.Classes.LawfulClasses (IsTrue, bool_and)

import Data.Binary.BytesJoin (bytes_join)

import Data.Text.CountText (MkCounted, leading_digits, whole_count, without_blanks)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_command_line (first_operand_ends env) argv {
        Err ending ↦ finish_early NoAccess b"nproc" ending;
        Ok asked ↦
          match asked {
            MkAsked all ignored extra ↦
              match extra {
                Some operand ↦
                  finish_early
                    NoAccess
                    b"nproc"
                    (misuse
                      b"nproc"
                      (bytes_concat b"extra operand " (quote_operand_bytes operand)));
                None ↦
                  print_answer
                    (λnumbers.
                      answer
                        all
                        ignored
                        numbers
                        (environment_value b"OMP_NUM_THREADS" env)
                        (environment_value b"OMP_THREAD_LIMIT" env))
              }
          }
      }
  }

proc print_answer
      (answer_for : SystemProcessors → Int)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  host_bind
    NoAccess
    (Result IOError SystemProcessors)
    ExitCode
    (system_processors NoAccess)
    (λtold.
      match told {
        Err reason ↦
          stop
            NoAccess
            b"nproc"
            (bytes_concat b"cannot get number of processors: " (io_error_text reason));
        Ok numbers ↦ print_number (answer_for numbers)
      })
```

## The answer

`answer` takes everything that counts: whether `--all` is given, the N of `--ignore`,
the numbers of the system, and the two variables as they stand in the environment.

`OMP_NUM_THREADS` replaces the number of the system, also by a larger one.
`OMP_THREAD_LIMIT` can only lower what is there then. N is taken off last. If less
than 1 is left, the answer is 1.

```ken
fn answer
      (all : Bool)
      (ignored : Int)
      (numbers : SystemProcessors)
      (threads : Option Bytes)
      (limit : Option Bytes)
    : Int =
  at_least_one (sub_int (counted all numbers threads limit) ignored)

fn counted
      (all : Bool) (numbers : SystemProcessors) (threads : Option Bytes) (limit : Option Bytes)
    : Int =
  match all {
    True ↦ processors_installed numbers;
    False ↦ lowered (count_in limit) (or_else (count_in threads) (processors_usable numbers))
  }

fn or_else (wanted : Option Int) (number : Int) : Int =
  match wanted {
    None ↦ number;
    Some count ↦ count
  }

fn lowered (limit : Option Int) (number : Int) : Int =
  match limit {
    None ↦ number;
    Some most ↦ smaller most number
  }

fn smaller (a : Int) (b : Int) : Int =
  match leq_int a b {
    True ↦ a;
    False ↦ b
  }

fn at_least_one (number : Int) : Int = number_or_one (is_positive number) number

fn number_or_one (positive : Bool) (number : Int) : Int =
  match positive {
    True ↦ number;
    False ↦ 1
  }

fn is_positive (number : Int) : Bool = leq_int 1 number
```

**The answer is at least 1**, whatever the system says, the variables hold and N is.

```ken
theorem answer_is_at_least_one
      (all : Bool)
      (ignored : Int)
      (numbers : SystemProcessors)
      (threads : Option Bytes)
      (limit : Option Bytes)
    : IsTrue (is_positive (answer all ignored numbers threads limit)) =
  positive_at_least_one (sub_int (counted all numbers threads limit) ignored)

theorem positive_at_least_one (number : Int) : IsTrue (is_positive (at_least_one number)) =
  positive_either_way number (is_positive number) Refl

-- By what the comparison in `at_least_one` gives.
theorem positive_either_way
      (number : Int) (positive : Bool)
    : Equal Bool (is_positive number) positive
      → IsTrue (is_positive (number_or_one positive number)) =
  match positive {
    True ↦ λis_so. is_so;
    False ↦ λ_. Proved
  }
```

**With `--all` the variables do not count.** Two environments give the same answer.

```ken
theorem all_ignores_the_variables
      (ignored : Int)
      (numbers : SystemProcessors)
      (threads : Option Bytes)
      (limit : Option Bytes)
      (other_threads : Option Bytes)
      (other_limit : Option Bytes)
    : Equal Int
        (answer True ignored numbers threads limit)
        (answer True ignored numbers other_threads other_limit) =
  Refl
```

## Variables

A variable counts if it holds decimal digits up to its end or up to a comma. Blanks
may stand before and after them. What follows the comma does not matter, so `2,4` and
`3,x` are 2 and 3. Any other text is as if the variable were not set, `+2` and `2x`
for example, and so is 0.

A number that does not fit into 64 bits counts as the largest one that does.

`Data.Text.CountText` reads the digits and passes over the blanks. `whole_count` of
that package does not fit here: it takes a `+`, and refuses a comma.

```ken
fn count_in (variable : Option Bytes) : Option Int =
  match variable {
    None ↦ None Int;
    Some text ↦
      match leading_digits (without_blanks (bytes_to_list text)) {
        None ↦ None Int;
        Some read ↦
          match read {
            MkCounted number rest ↦
              match bool_and (is_positive number) (ends_list (without_blanks rest)) {
                True ↦ Some Int (smaller number largest);
                False ↦ None Int
              }
          }
      }
  }

const largest : Int = 18446744073709551615

-- At the end or at a comma.
fn ends_list (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first _ ↦
      match first {
        44 ↦ True;
        _ ↦ False
      }
  }
```

## Options

There are only long options, so an argument with one dash is refused. The N of
`--ignore` may be an argument of its own, and the last `--ignore` counts. After `--`
no argument is an option. If `POSIXLY_CORRECT` is set, the first argument that is no
option ends them too. A lone `-` is no option. The arguments are read in order, and
the first `--help`, `--version` or refused option ends the run.

`Capability.Process.Options` does this, and makes the text of `--help` from the list
`options`. The entries stand in the order in which GNU lists the names if a start
fits several.

```ken
-- The tool's own name for each option.
data Meaning = CountsAll | Ignores | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (only_name Meaning b"--all" Valueless b"count all processors of the system" CountsAll)
    (Cons
      (Described Meaning)
      (only_name
        Meaning
        b"--ignore"
        (ValueMustFollow b"N")
        b"leave out N of them, but print at least 1"
        Ignores)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning)))))

-- Whether all processors count, the N of `--ignore`, and the first argument that is no
-- option.
data Asked = MkAsked Bool Int (Option Bytes)

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Asked =
  read_described
    Meaning
    Asked
    b"nproc"
    options
    posix
    after_argument
    (MkAsked False 0 (None Bytes))
    argv

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked all ignored extra ↦
      match chosen {
        ChosenOperand operand ↦
          Ok
            Ending
            Asked
            (match extra {
              Some _ ↦ asked;
              None ↦ MkAsked all ignored (Some Bytes operand)
            });
        ChosenOption meaning value ↦
          match meaning {
            CountsAll ↦ Ok Ending Asked (MkAsked True ignored extra);
            Ignores ↦ with_ignored value asked;
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"nproc (Ken examples)\n")
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: nproc [OPTION]...\n"
    (Cons Bytes b"Print how many processors this process may use.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Cons Bytes b"\n"
    (Cons Bytes b"Without --all, OMP_NUM_THREADS replaces the number and OMP_THREAD_LIMIT\n"
    (Cons Bytes b"lowers it.\n"
    (Nil Bytes))))))))
```

N is decimal digits of any length, up to the end of the argument. Blanks and one `+`
may come before them. That is what `whole_count` of `Data.Text.CountText` reads.
`--ignore` always comes with a value, because its rule says `ValueMustFollow`. The
step cannot see that, so it has an arm for none.

```ken
fn with_ignored (value : Option Bytes) (asked : Asked) : Result Ending Asked =
  match value {
    None ↦ Ok Ending Asked asked;
    Some text ↦
      match whole_count text {
        None ↦
          Err
            Ending
            Asked
            (Refusal (bytes_concat b"invalid number: " (quote_operand_bytes text)));
        Some number ↦
          match asked {
            MkAsked all _ extra ↦ Ok Ending Asked (MkAsked all number extra)
          }
      }
  }
```

## Writing

The number goes out in one write, and a failed write is reported. If the reader of a
pipe has gone, only the exit code says so.

```ken
proc print_number (number : Int) : HostIO NoAccess ExitCode visits [Console] =
  host_bind
    NoAccess
    Report
    ExitCode
    (put_text NoAccess (bytes_concat (decimal_text number) b"\n") no_report)
    (finish NoAccess b"nproc")
```

## Exit codes

- **0:** The number was written, or the text of `--help` or `--version`.
- **1:** An argument was refused, the system did not say its numbers, or standard
  output could not be written. Stderr says which, unless the reader of a pipe has
  gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **A number that the system does not know.** The tool always asks for both numbers.
  If one of them is refused or not known, it says `cannot get number of processors`
  with the reason and exits 1, also where the answer needs only the other one or
  comes from a variable. GNU takes another count of the system then and prints that.
  Linux knows both numbers, so it takes a filter on the process to see this.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **A closed standard output** takes the number, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 5 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  600 generated command lines. The rows of the test run it under `ken run` only.
- **A number cannot stand in a type by itself.** `leq_int 1 n` is refused there, so
  the law speaks of `is_positive n`. A `match` is refused there too, which is why
  `number_or_one` is a function of its own.
