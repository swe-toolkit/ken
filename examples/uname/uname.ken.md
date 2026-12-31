# `uname`: print the names of the system

`uname [OPTION]...` prints what GNU `uname` 9.7 prints with `LC_ALL=C`: one line
with the words that the options ask for.

```sh
ken run examples/uname/uname.ken.md -- [OPTION]...
```

| Option | Word |
|---|---|
| `-s`, `--kernel-name`, `--sysname` | the name of the system, such as `Linux` |
| `-n`, `--nodename` | the name of this machine in its network |
| `-r`, `--kernel-release`, `--release` | the release of the kernel |
| `-v`, `--kernel-version` | the version of the kernel, with its build |
| `-m`, `--machine` | the kind of hardware, such as `x86_64` |
| `-p`, `--processor` | `unknown` |
| `-i`, `--hardware-platform` | `unknown` |
| `-o`, `--operating-system` | `GNU/Linux` |
| `-a`, `--all` | all of these but the two that are unknown |

Without an option it prints what `-s` does. The words always come in the order of
the table, however the options stand.

## Contents

1. [The program](#the-program)
2. [The words](#the-words)
3. [What the system says](#what-the-system-says)
4. [Options](#options)
5. [Long options](#long-options)
6. [Writing](#writing)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## The program

The options are read first, all of them. An argument that is no option is refused
after that, so `uname x -y` complains about `-y`.

The tool touches no file, so it declares no right to any. Nothing it does is
dangerous as root, and `RootExecution Allow` lets root run it.

```ken
program capabilities FS NoAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (NoneLost, after_write, io_error_text, write_error_text)

import Capability.System.Host
  (names_machine, names_node, names_release, names_system, names_version, system_names)

import Core.Classes.LawfulClasses (bool_and, bool_not, bool_or, bytes_deceq_eq)

import Core.Logic.And (Both)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, list_all, map)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (_caps : ProgramCaps NoAccess)
    : HostIO NoAccess ExitCode
    visits [System, Console] =
  match input {
    MkProcessInput argv env _ ↦
      match read_options (is_set b"POSIXLY_CORRECT" env) no_settings argv {
        Err ending ↦ finish_early ending;
        Ok settings ↦
          match settings {
            MkSettings letters extra ↦
              match extra {
                Some operand ↦
                  finish_early
                    (misuse (bytes_concat b"extra operand " (quote_operand_bytes operand)));
                None ↦ print_words (words letters)
              }
          }
      }
  }

fn is_set (name : Bytes) (env : List (Prod Bytes Bytes)) : Bool =
  match env {
    Nil ↦ False;
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦ bool_or (bytes_deceq_eq key name) (is_set name rest)
      }
  }
```

## The words

A `Letter` is an option, and a `Word` is something that can be printed. `words_for`
goes through the words in their fixed order and asks for each one whether it is
wanted. `-a` wants six of them, and it leaves out the unknown ones even if `-p` or
`-i` is given too.

```ken
data Letter =
  All
  | KernelName
  | NodeName
  | Release
  | Version
  | Machine
  | Processor
  | Platform
  | OperatingSystem

data Word =
  KernelNameWord
  | NodeNameWord
  | ReleaseWord
  | VersionWord
  | MachineWord
  | UnknownWord
  | OperatingSystemWord

fn words (letters : List Letter) : List Word = words_for (is_given letters)

fn words_for (given : Letter → Bool) : List Word =
  or_kernel_name
    (when
      (bool_or (given All) (given KernelName))
      KernelNameWord
      (when
        (bool_or (given All) (given NodeName))
        NodeNameWord
        (when
          (bool_or (given All) (given Release))
          ReleaseWord
          (when
            (bool_or (given All) (given Version))
            VersionWord
            (when
              (bool_or (given All) (given Machine))
              MachineWord
              (when
                (bool_and (bool_not (given All)) (given Processor))
                UnknownWord
                (when
                  (bool_and (bool_not (given All)) (given Platform))
                  UnknownWord
                  (when
                    (bool_or (given All) (given OperatingSystem))
                    OperatingSystemWord
                    (Nil Word)))))))))

fn when (wanted : Bool) (word : Word) (rest : List Word) : List Word =
  match wanted {
    True ↦ Cons Word word rest;
    False ↦ rest
  }

fn or_kernel_name (chosen : List Word) : List Word =
  match chosen {
    Nil ↦ Cons Word KernelNameWord (Nil Word);
    Cons _ _ ↦ chosen
  }

fn is_given (letters : List Letter) (letter : Letter) : Bool =
  match letters {
    Nil ↦ False;
    Cons first rest ↦ bool_or (same_letter first letter) (is_given rest letter)
  }

fn same_letter (a : Letter) (b : Letter) : Bool = eq_int (letter_number a) (letter_number b)

fn letter_number (letter : Letter) : Int =
  match letter {
    All ↦ 0;
    KernelName ↦ 1;
    NodeName ↦ 2;
    Release ↦ 3;
    Version ↦ 4;
    Machine ↦ 5;
    Processor ↦ 6;
    Platform ↦ 7;
    OperatingSystem ↦ 8
  }
```

**Only the set of the letters counts.** Two command lines that give the same
letters print the same words. So it does not matter in which order they stand, nor
whether one is given twice.

```ken
theorem only_the_set_counts
      (a : List Letter)
      (b : List Letter)
      (same : (letter : Letter) → Equal Bool (is_given a letter) (is_given b letter))
    : Equal (List Word) (words a) (words b) =
  cong (Letter → Bool) (List Word) (is_given a) (is_given b) words_for same

theorem order_does_not_count
      (first : Letter) (second : Letter) (rest : List Letter)
    : Equal
        (List Word)
        (words (Cons Letter first (Cons Letter second rest)))
        (words (Cons Letter second (Cons Letter first rest))) =
  only_the_set_counts
    (Cons Letter first (Cons Letter second rest))
    (Cons Letter second (Cons Letter first rest))
    (λletter.
      or_swaps (same_letter first letter) (same_letter second letter) (is_given rest letter))

theorem number_does_not_count
      (letter : Letter) (rest : List Letter)
    : Equal
        (List Word)
        (words (Cons Letter letter (Cons Letter letter rest)))
        (words (Cons Letter letter rest)) =
  only_the_set_counts
    (Cons Letter letter (Cons Letter letter rest))
    (Cons Letter letter rest)
    (λother. or_repeats (same_letter letter other) (is_given rest other))

theorem or_swaps
      (a : Bool) (b : Bool) (c : Bool)
    : Equal Bool (bool_or a (bool_or b c)) (bool_or b (bool_or a c)) =
  match a {
    True ↦
      match b {
        True ↦ Proved;
        False ↦ Proved
      };
    False ↦
      match b {
        True ↦ Proved;
        False ↦ Refl
      }
  }

theorem or_repeats (a : Bool) (b : Bool) : Equal Bool (bool_or a (bool_or a b)) (bool_or a b) =
  match a {
    True ↦ Proved;
    False ↦ Refl
  }
```

## What the system says

The five texts come from one call. It is made only if one of them is wanted, as in
GNU: `uname -p` works also where the system refuses the call.

The texts are octets, and they are written as they are.

```ken
proc print_words (wanted : List Word) : HostIO NoAccess ExitCode visits [System, Console] =
  match fixed_texts wanted {
    Some texts ↦ print_line texts;
    None ↦
      host_bind
        NoAccess
        (Result IOError SystemNames)
        ExitCode
        (system_names NoAccess)
        (λanswer.
          match answer {
            Err reason ↦ stop (bytes_concat b"cannot get system name: " (io_error_text reason));
            Ok names ↦ print_line (texts_of names wanted)
          })
  }

-- The texts, if none of them is the system's.
fn fixed_texts (wanted : List Word) : Option (List Bytes) =
  match wanted {
    Nil ↦ Some (List Bytes) (Nil Bytes);
    Cons word rest ↦
      match word {
        UnknownWord ↦ with_text unknown (fixed_texts rest);
        OperatingSystemWord ↦ with_text gnu_linux (fixed_texts rest);
        KernelNameWord ↦ None (List Bytes);
        NodeNameWord ↦ None (List Bytes);
        ReleaseWord ↦ None (List Bytes);
        VersionWord ↦ None (List Bytes);
        MachineWord ↦ None (List Bytes)
      }
  }

fn with_text (text : Bytes) (texts : Option (List Bytes)) : Option (List Bytes) =
  match texts {
    None ↦ None (List Bytes);
    Some rest ↦ Some (List Bytes) (Cons Bytes text rest)
  }

fn texts_of (names : SystemNames) (wanted : List Word) : List Bytes =
  map Word Bytes (text_of names) wanted

fn text_of (names : SystemNames) (word : Word) : Bytes =
  match word {
    KernelNameWord ↦ names_system names;
    NodeNameWord ↦ names_node names;
    ReleaseWord ↦ names_release names;
    VersionWord ↦ names_version names;
    MachineWord ↦ names_machine names;
    UnknownWord ↦ unknown;
    OperatingSystemWord ↦ gnu_linux
  }

const unknown : Bytes = b"unknown"

const gnu_linux : Bytes = b"GNU/Linux"
```

**Nothing else is printed.** Each text is one of the five that the system gave, or
one of the two fixed ones. The two ways to the texts agree wherever both give an
answer, so this holds for both.

```ken
-- Where a text comes from.
data Source (names : SystemNames) (text : Bytes) : Type where {
  FromSystem : Equal Bytes text (names_system names) → Source names text;
  FromNode : Equal Bytes text (names_node names) → Source names text;
  FromRelease : Equal Bytes text (names_release names) → Source names text;
  FromVersion : Equal Bytes text (names_version names) → Source names text;
  FromMachine : Equal Bytes text (names_machine names) → Source names text;
  IsUnknown : Equal Bytes text unknown → Source names text;
  IsGnuLinux : Equal Bytes text gnu_linux → Source names text
}

fn has_source (names : SystemNames) (text : Bytes) : Omega = ‖ Source names text ‖

theorem every_text_has_a_source
      (names : SystemNames) (wanted : List Word)
    : list_all Bytes (has_source names) (texts_of names wanted) =
  match wanted {
    Nil ↦ Proved;
    Cons word rest ↦
      trunc_intro
        (Both
          (has_source names (text_of names word))
          (list_all Bytes (has_source names) (texts_of names rest))
          (source_of names word)
          (every_text_has_a_source names rest))
  }

theorem source_of (names : SystemNames) (word : Word) : has_source names (text_of names word) =
  match word {
    KernelNameWord ↦ trunc_intro (FromSystem names (names_system names) Refl);
    NodeNameWord ↦ trunc_intro (FromNode names (names_node names) Refl);
    ReleaseWord ↦ trunc_intro (FromRelease names (names_release names) Refl);
    VersionWord ↦ trunc_intro (FromVersion names (names_version names) Refl);
    MachineWord ↦ trunc_intro (FromMachine names (names_machine names) Refl);
    UnknownWord ↦ trunc_intro (IsUnknown names unknown Refl);
    OperatingSystemWord ↦ trunc_intro (IsGnuLinux names gnu_linux Refl)
  }

theorem fixed_texts_agree
      (names : SystemNames) (wanted : List Word)
    : or_same (texts_of names wanted) (fixed_texts wanted) =
  match wanted {
    Nil ↦ Proved;
    Cons word rest ↦
      match word {
        UnknownWord ↦
          with_text_agrees
            unknown
            (texts_of names rest)
            (fixed_texts rest)
            (fixed_texts_agree names rest);
        OperatingSystemWord ↦
          with_text_agrees
            gnu_linux
            (texts_of names rest)
            (fixed_texts rest)
            (fixed_texts_agree names rest);
        KernelNameWord ↦ Proved;
        NodeNameWord ↦ Proved;
        ReleaseWord ↦ Proved;
        VersionWord ↦ Proved;
        MachineWord ↦ Proved
      }
  }

fn or_same (texts : List Bytes) (fixed : Option (List Bytes)) : Omega =
  match fixed {
    None ↦ Top;
    Some found ↦ Equal (List Bytes) found texts
  }

theorem with_text_agrees
      (text : Bytes) (texts : List Bytes) (fixed : Option (List Bytes))
    : or_same texts fixed → or_same (Cons Bytes text texts) (with_text text fixed) =
  match fixed {
    None ↦ λ_. Proved;
    Some found ↦ λsame. cong (List Bytes) (List Bytes) found texts (Cons Bytes text) same
  }
```

## Options

Letters may share an argument, as in `-sr`. After `--` no argument is an option. If
`POSIXLY_CORRECT` is set, the first argument that is no option ends them too. A
lone `-` is no option. The arguments are read in order, and the first `--help`,
`--version` or refused option ends the run.

```ken
-- The letters, last first, and the first argument that is no option.
data Settings = MkSettings (List Letter) (Option Bytes)

const no_settings : Settings = MkSettings (Nil Letter) (None Bytes)

fn with_letter (letter : Letter) (seen : Settings) : Settings =
  match seen {
    MkSettings letters extra ↦ MkSettings (Cons Letter letter letters) extra
  }

fn with_operand (operand : Bytes) (seen : Settings) : Settings =
  match seen {
    MkSettings letters extra ↦
      match extra {
        Some _ ↦ seen;
        None ↦ MkSettings letters (Some Bytes operand)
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
        ShortOptions letters ↦
          match read_letters seen letters {
            Err ending ↦ Err Ending Settings ending;
            Ok settings ↦ read_options posix settings rest
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Err ending ↦ Err Ending Settings ending;
            Ok settings ↦ read_options posix settings rest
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

fn read_letters (seen : Settings) (octets : List UInt8) : Result Ending Settings =
  match octets {
    Nil ↦ Ok Ending Settings seen;
    Cons octet more ↦
      match octet {
        97 ↦ read_letters (with_letter All seen) more;
        115 ↦ read_letters (with_letter KernelName seen) more;
        110 ↦ read_letters (with_letter NodeName seen) more;
        114 ↦ read_letters (with_letter Release seen) more;
        118 ↦ read_letters (with_letter Version seen) more;
        109 ↦ read_letters (with_letter Machine seen) more;
        112 ↦ read_letters (with_letter Processor seen) more;
        105 ↦ read_letters (with_letter Platform seen) more;
        111 ↦ read_letters (with_letter OperatingSystem seen) more;
        _ ↦
          Err
            Ending
            Settings
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 octet (Nil UInt8)))
                b"'"))
      }
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'uname --help' for more information.")

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)
```

## Long options

A long option may be shortened to any start that fits one name only. The table has
every name that GNU knows, in the order in which GNU lists them if a start fits
several.

```ken
data LongKind = LongLetter Letter | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--all" (LongLetter All))
    (Cons LongName (MkLongName b"--kernel-name" (LongLetter KernelName))
    (Cons LongName (MkLongName b"--sysname" (LongLetter KernelName))
    (Cons LongName (MkLongName b"--nodename" (LongLetter NodeName))
    (Cons LongName (MkLongName b"--kernel-release" (LongLetter Release))
    (Cons LongName (MkLongName b"--release" (LongLetter Release))
    (Cons LongName (MkLongName b"--kernel-version" (LongLetter Version))
    (Cons LongName (MkLongName b"--machine" (LongLetter Machine))
    (Cons LongName (MkLongName b"--processor" (LongLetter Processor))
    (Cons LongName (MkLongName b"--hardware-platform" (LongLetter Platform))
    (Cons LongName (MkLongName b"--operating-system" (LongLetter OperatingSystem))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"uname (Ken examples)\n"))
    (Nil LongName)))))))))))))

-- A long option's name without its dashes, and whether a `=` follows.
data Long = MkLong (List UInt8) Bool

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) False;
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) True;
        _ ↦
          match split_value rest {
            MkLong name value ↦ MkLong (Cons UInt8 first name) value
          }
      }
  }

-- No name starts with another, so a full name fits itself only.
fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Result Ending Settings =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Err Ending Settings (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Err
                Ending
                Settings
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

fn chosen (seen : Settings) (found : LongName) (value : Bool) : Result Ending Settings =
  match found {
    MkLongName name kind ↦
      match value {
        True ↦
          Err Ending Settings (misuse (around b"option '" name b"' doesn't allow an argument"));
        False ↦
          match kind {
            LongLetter letter ↦ Ok Ending Settings (with_letter letter seen);
            LongText text ↦ Err Ending Settings (OwnText text)
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: uname [OPTION]...\n"
    (Cons Bytes b"Print names of the system on one line. Without an option, as -s.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -a, --all                all that follow, but -p and -i\n"
    (Cons Bytes b"  -s, --kernel-name        the name of the system\n"
    (Cons Bytes b"  -n, --nodename           the name of this machine\n"
    (Cons Bytes b"  -r, --kernel-release     the release of the kernel\n"
    (Cons Bytes b"  -v, --kernel-version     the version of the kernel\n"
    (Cons Bytes b"  -m, --machine            the kind of hardware\n"
    (Cons Bytes b"  -p, --processor          'unknown'\n"
    (Cons Bytes b"  -i, --hardware-platform  'unknown'\n"
    (Cons Bytes b"  -o, --operating-system   'GNU/Linux'\n"
    (Cons Bytes b"      --help               print this text\n"
    (Cons Bytes b"      --version            print the tool's name\n"
    (Nil Bytes)))))))))))))))
```

## Writing

The words stand on one line with a space between them. The line goes out in one
write, and a failed write is reported.

```ken
proc print_line (texts : List Bytes) : HostIO NoAccess ExitCode visits [Console] =
  print_text (bytes_concat (spaced texts) b"\n")

fn spaced (texts : List Bytes) : Bytes =
  match texts {
    Nil ↦ b"";
    Cons text rest ↦
      match rest {
        Nil ↦ text;
        Cons _ _ ↦ around text b" " (spaced rest)
      }
  }

proc print_text (text : Bytes) : HostIO NoAccess ExitCode visits [Console] =
  host_bind
    NoAccess
    (Result IOError Unit)
    ExitCode
    (host_console NoAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match write_error_text (after_write written NoneLost) {
        None ↦ host_pure NoAccess ExitCode ExitCode.Success;
        Some problem ↦ stop problem
      })

proc finish_early (ending : Ending) : HostIO NoAccess ExitCode visits [Console] =
  match ending {
    Refusal text ↦ stop text;
    OwnText text ↦ print_text text
  }

proc stop (message : Bytes) : HostIO NoAccess ExitCode visits [Console] =
  host_bind
    NoAccess
    (Result IOError Unit)
    ExitCode
    (host_console
      NoAccess
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"uname: " message b"\n")))
    (λ_. host_pure NoAccess ExitCode (ExitCode.Failure 1))
```

## Exit codes

- **0:** The line was written, or the text of `--help` or `--version`.
- **1:** An argument was refused, the system refused to say its names, or standard
  output could not be written. Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **`--help` and `--version`** print this tool's own text.
- **A system that does not have the call.** The tool says `cannot get system name:
  Operation not supported`, where GNU says `Function not implemented`: `IOError`
  has one case for both. Linux always has the call, so it takes a filter on the
  process to see this. Other refusals have GNU's text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word. `ken`
  ignores that signal, so the tool reports `write error: Broken pipe` and exits 1.
- **A closed standard output** takes the line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 35 s with a compiler that was
  not optimized. The program equals GNU in output, messages and exit code for all
  recorded command lines of this tool's test. The rows of the test itself run it under
  `ken run` only.
- **Pointwise equality is enough for equal functions.** `only_the_set_counts` gives
  its hypothesis to `cong` as the equality of two functions, and the checker takes it.
- **Copied code.** The option loop follows `examples/mv`. No catalog package holds an
  option parser.
