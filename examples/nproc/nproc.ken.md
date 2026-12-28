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
5. [Long options](#long-options)
6. [Writing](#writing)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## The program

The options are read first, all of them. An argument that is no option is refused
after that, so `nproc x --bad` complains about `--bad`. Then the system is asked once
for both of its numbers.

The tool touches no file, so it declares no right to any. Nothing it does is
dangerous as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS ANone, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (NoneLost, after_write, io_error_text, write_error_text)

import Capability.System.Host (processors_installed, processors_usable, system_processors)

import Core.Classes.LawfulClasses (IsTrue, bool_and, bytes_deceq_eq)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.Translate (byte_member)

proc main
      (input : ProcessInput) (_caps : ProgramCaps ANone)
    : HostIO ANone ExitCode
    visits [System, Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_options (is_set (value_of b"POSIXLY_CORRECT" env)) no_settings argv {
        Err ending ↦ finish_early ending;
        Ok settings ↦
          match settings {
            MkSettings all ignored extra ↦
              match extra {
                Some operand ↦
                  finish_early
                    (misuse (bytes_concat b"extra operand " (quote_operand_bytes operand)));
                None ↦
                  print_answer
                    (λnumbers.
                      answer
                        all
                        ignored
                        numbers
                        (value_of b"OMP_NUM_THREADS" env)
                        (value_of b"OMP_THREAD_LIMIT" env))
              }
          }
      }
  }

proc print_answer
      (answer_for : SystemProcessors → Int)
    : HostIO ANone ExitCode
    visits [System, Console] =
  host_bind
    ANone
    (Result IOError SystemProcessors)
    ExitCode
    (system_processors ANone)
    (λtold.
      match told {
        Err reason ↦
          stop (bytes_concat b"cannot get number of processors: " (io_error_text reason));
        Ok numbers ↦ print_text (bytes_concat (decimal (answer_for numbers)) b"\n")
      })

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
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

```ken
fn count_in (variable : Option Bytes) : Option Int =
  match variable {
    None ↦ None Int;
    Some text ↦
      match read_digits (without_blanks (bytes_to_list text)) {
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

fn without_blanks (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match byte_member (bytes_to_list b" \t\n\x0b\x0c\r") first {
        True ↦ without_blanks rest;
        False ↦ octets
      }
  }

-- The number that the digits at the start give, and what follows them.
data Counted = MkCounted Int (List UInt8)

-- Nothing if the first octet is no digit.
fn read_digits (octets : List UInt8) : Option Counted =
  match octets {
    Nil ↦ None Counted;
    Cons first rest ↦
      match digit_of first {
        None ↦ None Counted;
        Some digit ↦ Some Counted (more_digits digit rest)
      }
  }

fn more_digits (number : Int) (octets : List UInt8) : Counted =
  match octets {
    Nil ↦ MkCounted number octets;
    Cons first rest ↦
      match digit_of first {
        None ↦ MkCounted number octets;
        Some digit ↦ more_digits (add_int (mul_int number 10) digit) rest
      }
  }

fn digit_of (octet : UInt8) : Option Int =
  let digit : Int =
    sub_int (uint8_to_int octet) 48
  in
    match bool_and (leq_int 0 digit) (leq_int digit 9) {
      True ↦ Some Int digit;
      False ↦ None Int
    }

-- If a variable is there twice, the first one counts.
fn value_of (name : Bytes) (env : List (Prod Bytes Bytes)) : Option Bytes =
  match env {
    Nil ↦ None Bytes;
    Cons entry rest ↦
      match entry {
        MkProd key value ↦
          match bytes_deceq_eq key name {
            True ↦ Some Bytes value;
            False ↦ value_of name rest
          }
      }
  }

fn is_set (variable : Option Bytes) : Bool =
  match variable {
    None ↦ False;
    Some _ ↦ True
  }
```

## Options

There are only long options, so an argument with one dash is refused. The N of
`--ignore` may be an argument of its own, and the last `--ignore` counts. After `--`
no argument is an option. If `POSIXLY_CORRECT` is set, the first argument that is no
option ends them too. A lone `-` is no option. The arguments are read in order, and
the first `--help`, `--version` or refused option ends the run.

```ken
-- Whether all processors count, the N of `--ignore`, and the first argument that is no
-- option.
data Settings = MkSettings Bool Int (Option Bytes)

const no_settings : Settings = MkSettings False 0 (None Bytes)

fn with_operand (operand : Bytes) (seen : Settings) : Settings =
  match seen {
    MkSettings all ignored extra ↦
      match extra {
        Some _ ↦ seen;
        None ↦ MkSettings all ignored (Some Bytes operand)
      }
  }

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Ending Settings (with_operand first seen);
            False ↦ read_options posix (with_operand first seen) rest
          };
        EndOfOptions ↦
          Ok
            Ending
            Settings
            (match rest {
              Nil ↦ seen;
              Cons operand _ ↦ with_operand operand seen
            });
        ShortOption letter ↦
          Err
            Ending
            Settings
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"));
        LongOption name ↦
          match read_long first (split_value name) {
            Ends ending ↦ Err Ending Settings ending;
            CountsAll ↦
              match seen {
                MkSettings _ ignored extra ↦
                  read_options posix (MkSettings True ignored extra) rest
              };
            Ignores value ↦
              match with_ignored value seen {
                Err ending ↦ Err Ending Settings ending;
                Ok settings ↦ read_options posix settings rest
              };
            IgnoresNext ↦
              match rest {
                Nil ↦ Err Ending Settings (misuse b"option '--ignore' requires an argument");
                Cons value more ↦
                  match with_ignored value seen {
                    Err ending ↦ Err Ending Settings ending;
                    Ok settings ↦ read_options posix settings more
                  }
              }
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | ShortOption UInt8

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
                _ ↦ ShortOption second
              }
          };
        _ ↦ Operand
      }
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'nproc --help' for more information.")

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

N is decimal digits of any length, up to the end of the argument. Blanks and one `+`
may come before them.

```ken
fn with_ignored (value : Bytes) (seen : Settings) : Result Ending Settings =
  match whole_number (after_plus (without_blanks (bytes_to_list value))) {
    None ↦
      Err
        Ending
        Settings
        (Refusal (bytes_concat b"invalid number: " (quote_operand_bytes value)));
    Some number ↦
      match seen {
        MkSettings all _ extra ↦ Ok Ending Settings (MkSettings all number extra)
      }
  }

fn after_plus (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match first {
        43 ↦ rest;
        _ ↦ octets
      }
  }

fn whole_number (octets : List UInt8) : Option Int =
  match read_digits octets {
    None ↦ None Int;
    Some read ↦
      match read {
        MkCounted number rest ↦
          match rest {
            Nil ↦ Some Int number;
            Cons _ _ ↦ None Int
          }
      }
  }
```

## Long options

A long option may be shortened to any start that fits one name only. The table has
every name that GNU knows, in the order in which GNU lists them if a start fits
several.

```ken
data LongKind = AllOption | IgnoreOption | TextOption Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--all" AllOption)
    (Cons LongName (MkLongName b"--ignore" IgnoreOption)
    (Cons LongName (MkLongName b"--help" (TextOption help_text))
    (Cons LongName (MkLongName b"--version" (TextOption b"nproc (Ken examples)\n"))
    (Nil LongName))))

-- A long option's name without its dashes, and what follows a `=`.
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

-- What a long option asks for. `IgnoresNext` has its N in the next argument.
data Request = CountsAll | Ignores Bytes | IgnoresNext | Ends Ending

-- No name starts with another, so a full name fits itself only.
fn read_long (argument : Bytes) (long : Long) : Request =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Ends (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ request only value;
            Cons _ _ ↦
              Ends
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

fn request (found : LongName) (value : Option Bytes) : Request =
  match found {
    MkLongName name kind ↦
      match kind {
        IgnoreOption ↦
          match value {
            None ↦ IgnoresNext;
            Some text ↦ Ignores text
          };
        AllOption ↦ without_value name value CountsAll;
        TextOption text ↦ without_value name value (Ends (OwnText text))
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (wanted : Request) : Request =
  match value {
    None ↦ wanted;
    Some _ ↦ Ends (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: nproc [OPTION]...\n"
    (Cons Bytes b"Print how many processors this process may use.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  --all       count all processors of the system\n"
    (Cons Bytes b"  --ignore=N  leave out N of them, but print at least 1\n"
    (Cons Bytes b"  --help      print this text\n"
    (Cons Bytes b"  --version   print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"Without --all, OMP_NUM_THREADS replaces the number and OMP_THREAD_LIMIT\n"
    (Cons Bytes b"lowers it.\n"
    (Nil Bytes)))))))))))
```

## Writing

The number goes out in one write, and a failed write is reported.

```ken
proc print_text (text : Bytes) : HostIO ANone ExitCode visits [Console] =
  host_bind
    ANone
    (Result IOError Unit)
    ExitCode
    (host_console ANone (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match write_error_text (after_write written NoneLost) {
        None ↦ host_pure ANone ExitCode ExitCode.Success;
        Some problem ↦ stop problem
      })

proc finish_early (ending : Ending) : HostIO ANone ExitCode visits [Console] =
  match ending {
    Refusal text ↦ stop text;
    OwnText text ↦ print_text text
  }

proc stop (message : Bytes) : HostIO ANone ExitCode visits [Console] =
  host_bind
    ANone
    (Result IOError Unit)
    ExitCode
    (host_console
      ANone
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"nproc: " message b"\n")))
    (λ_. host_pure ANone ExitCode (ExitCode.Failure 1))
```

## Exit codes

- **0:** The number was written, or the text of `--help` or `--version`.
- **1:** An argument was refused, the system did not say its numbers, or standard
  output could not be written. Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **A number that the system does not know.** The tool always asks for both numbers.
  If one of them is refused or not known, it says `cannot get number of processors`
  with the reason and exits 1, also where the answer needs only the other one or
  comes from a variable. GNU takes another count of the system then and prints that.
  Linux knows both numbers, so it takes a filter on the process to see this.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word. `ken`
  ignores that signal, so the tool reports `write error: Broken pipe` and exits 1.
- **A closed standard output** takes the number, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 31 s with a compiler that was
  not optimized. The program equals GNU in output, messages and exit code for the 295
  command lines of this tool's test and for 3000 random ones. The rows of the test
  itself run it under `ken run` only.
- **A number cannot stand in a type by itself.** `leq_int 1 n` is refused there, so
  the law speaks of `is_positive n`. A `match` is refused there too, which is why
  `number_or_one` is a function of its own.
- **Copied code.** The option loop follows `examples/uname`, and the reading of
  digits follows `examples/shuf`. No catalog package holds an option parser.
