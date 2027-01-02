# `env`: run a program in a modified environment

`env [-i] [-u NAME]... [NAME=VALUE]... [COMMAND [ARG]...]` builds an
environment and then either prints it or runs COMMAND in it, as GNU `env`
does with `LC_ALL=C`:

```sh
ken run examples/env/env.ken.md -- [-i] [-u NAME]... [NAME=VALUE]... [COMMAND [ARG]...]
```

The environment starts as the one `env` was given, or empty with `-i`, which is
also `--ignore-environment` or a lone `-`. Each `-u NAME` or `--unset=NAME`
removes NAME. Each `NAME=VALUE` then sets NAME: a name already present keeps its
place and takes the new value, and a new name goes at the end, so `env -i A=1
A=2` prints `A=2` once. With no COMMAND, `env` prints the environment, one
`NAME=VALUE` line per entry, in order. With a COMMAND, it runs COMMAND with ARGs
in that environment and exactly that environment, with its own standard streams,
waits for it, and exits with its status. A COMMAND without a slash is looked for
in the directories of the new environment's `PATH`.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [The environment](#the-environment)
4. [Printing](#printing)
5. [Running a command](#running-a-command)
6. [Messages](#messages)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU env](#divergences-from-gnu-env)
9. [Authoring findings](#authoring-findings)

## The entry point

Running a child needs `program capabilities Process`, and the Process
grant needs the full filesystem grant beside it
(`spec/30-surface/38-ffi-io.md` section 1.11.2). The child runs outside
Ken's capability confinement; the declaration acknowledges that.
`RootExecution Allow` lets root run it. `main` reads the options, builds
the environment from the operands that follow them, and then prints or
runs.

```ken
program capabilities FS FullAccess, Process, RootExecution Allow

import Capability.Process.Command
  (CommandEnd,
    CommandEnded,
    CommandLost,
    CommandNotStarted,
    CommandNotWatched,
    command_exit_code,
    not_started_code,
    not_started_text,
    run_command)

import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Refusal,
    ValueMayFollow,
    ValueMustFollow,
    ValueRule,
    Valueless,
    letter,
    letter_and_name,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (Report, finish_early_with, finish_with, no_report, put_text, stop_with)

import Capability.System.ErrorText (io_error_text)

import Core.Classes.LawfulClasses (DecEq_instance_UInt8, bytes_deceq_eq)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (contains, map, reverse)

import Data.Text.OperandQuote (quote_operand_bytes)

const Env : Type = List (Prod Bytes Bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Clock, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match read_options argv {
            Err ending ↦ finish_early_with FullAccess b"env" 125 ending;
            Ok options ↦
              match options {
                MkOptions ignore names arguments ↦
                  match unset_refusal ignore names {
                    Some bad ↦ stop_with FullAccess b"env" 125 (cannot_unset bad);
                    None ↦
                      match operands (unset_all names (starting ignore input)) arguments {
                        MkOperands env command ↦ env_run cap env command
                      }
                  }
              }
          }
      }
  }
```

## Options

The options come first, and the first argument that is not an option ends them, as
GNU `env` reads them, whatever `POSIXLY_CORRECT` says. So the options of COMMAND are
its own. `--` ends them too. `-i` starts from an empty environment. `-u NAME`
removes NAME; the name may follow in the same argument, as in `-uNAME`, and `-i` may
share a cluster with it, as in `-iu NAME`. A wrong option ends the run with exit 125.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several. GNU's other options are in the list too, without a line in the help, so a
start such as `--i` is ambiguous here as it is there.

A lone `-` also ends the options, as an operand does. Once the options have ended,
one lone `-` in the next position starts from an empty environment, as `-i` does, and
is consumed. That position holds a `-` in two cases: the options ended at that `-`,
or they ended at `--` and a `-` follows it. So `env - -i` runs a command named `-i`,
`env - -` one named `-`, and `env -- -` prints an empty environment.

```ken
-- Whether to start from an empty environment, the names to remove, the last one first, and
-- what follows the options.
data Options = MkOptions Bool (List Bytes) (List Bytes)

-- The tool's own name for each option.
data Meaning = StartsEmpty | Removes | Unsupported Bytes | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (refused
      (Cons UInt8 (letter 'a' Proved) (Nil UInt8))
      (Nil Bytes)
      (ValueMustFollow b"")
      b"-a")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--argv0" (Nil Bytes)) (ValueMustFollow b"") b"--argv0")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'i'
        Proved
        b"--ignore-environment"
        Valueless
        b"start with an empty environment"
        StartsEmpty)
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '0' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-0")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--null" (Nil Bytes)) Valueless b"--null")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'u'
        Proved
        b"--unset"
        (ValueMustFollow b"NAME")
        b"remove NAME from the environment"
        Removes)
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'C' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-C")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--chdir" (Nil Bytes)) (ValueMustFollow b"") b"--chdir")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--default-signal" (Nil Bytes))
        (ValueMayFollow b"")
        b"--default-signal")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--ignore-signal" (Nil Bytes))
        (ValueMayFollow b"")
        b"--ignore-signal")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--block-signal" (Nil Bytes))
        (ValueMayFollow b"")
        b"--block-signal")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--list-signal-handling" (Nil Bytes))
        Valueless
        b"--list-signal-handling")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'v' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-v")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--debug" (Nil Bytes)) Valueless b"--debug")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'S' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-S")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--split-string" (Nil Bytes))
        (ValueMustFollow b"")
        b"--split-string")
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning)))))))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: env [OPTION]... [-] [NAME=VALUE]... [COMMAND [ARG]...]\n"
    (Cons
      Bytes
      b"Set each NAME to VALUE and run COMMAND, or print the environment if there is\n"
    (Cons Bytes b"none. A lone - is the same as -i.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

fn read_options (argv : List Bytes) : Result Ending Options =
  match read_described Meaning Options b"env" options True after_argument
    (MkOptions False (Nil Bytes) (Nil Bytes))
    argv {
    Err ending ↦ Err Ending Options ending;
    Ok read ↦ Ok Ending Options (without_dash read)
  }

fn after_argument (seen : Options) (chosen : Chosen Meaning) : Result Ending Options =
  match seen {
    MkOptions ignore names arguments ↦
      match chosen {
        ChosenOperand argument ↦
          Ok Ending Options (MkOptions ignore names (Cons Bytes argument arguments));
        ChosenOption meaning value ↦
          match meaning {
            StartsEmpty ↦ Ok Ending Options (MkOptions True names arguments);
            Removes ↦ Ok Ending Options (MkOptions ignore (with_name value names) arguments);
            Unsupported shown ↦
              Err Ending Options (Refusal (around b"unsupported option '" shown b"'"));
            PrintsHelp ↦ Err Ending Options (OwnText help_text);
            PrintsVersion ↦ Err Ending Options (OwnText b"env (Ken examples)\n")
          }
      }
  }

-- `-u` comes with a value, by its rule.
fn with_name (value : Option Bytes) (names : List Bytes) : List Bytes =
  match value {
    None ↦ names;
    Some name ↦ Cons Bytes name names
  }

-- The arguments in their order, without the lone `-` that they may begin with.
fn without_dash (read : Options) : Options =
  match read {
    MkOptions ignore names newest_first ↦
      match reverse Bytes newest_first {
        Nil ↦ read;
        Cons first rest ↦
          match first {
            b"-" ↦ MkOptions True names rest;
            _ ↦ MkOptions ignore names (reverse Bytes newest_first)
          }
      }
  }
```

## The environment

The starting environment is `process_environment`'s ordered list of raw pairs,
or empty with `-i`. The `-u` names are removed from it, every entry of each
name. A `-u` name that is empty or holds `=` is refused as the C library's
`unsetenv` refuses it: the first such name, in the order given, ends the run
with `env: cannot unset 'NAME': Invalid argument` and exit 125. With `-i`
nothing is unset, so nothing is refused. Then the operands are read: each one
holding `=` is an assignment, split at its first `=`, and the first one without
`=` is COMMAND, with the rest its arguments. An assignment replaces the value
of the first entry with that name, where it stands, or adds the pair at the
end, as the C library's `setenv` does, so the last assignment to a name wins.

```ken
data Operands = MkOperands Env (List Bytes)

fn starting (ignore : Bool) (input : ProcessInput) : Env =
  match ignore {
    True ↦ Nil (Prod Bytes Bytes);
    False ↦ process_environment input
  }

fn unset_all (names : List Bytes) (env : Env) : Env =
  match names {
    Nil ↦ env;
    Cons name rest ↦ unset_all rest (unset name env)
  }

fn unset (name : Bytes) (env : Env) : Env =
  match env {
    Nil ↦ Nil (Prod Bytes Bytes);
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦
          match bytes_deceq_eq key name {
            True ↦ unset name rest;
            False ↦ Cons (Prod Bytes Bytes) entry (unset name rest)
          }
      }
  }

-- The first -u name, in argument order, that the C library's unsetenv
-- refuses: an empty name or one holding `=`. With -i nothing is unset, so
-- nothing is refused. `names` holds the -u names last first.
fn unset_refusal (ignore : Bool) (names : List Bytes) : Option Bytes =
  match ignore {
    True ↦ None Bytes;
    False ↦ first_refused (reverse Bytes names)
  }

fn first_refused (names : List Bytes) : Option Bytes =
  match names {
    Nil ↦ None Bytes;
    Cons name rest ↦
      match is_refused name {
        True ↦ Some Bytes name;
        False ↦ first_refused rest
      }
  }

fn is_refused (name : Bytes) : Bool =
  match name {
    b"" ↦ True;
    _ ↦ contains UInt8 DecEq_instance_UInt8 equals_sign (bytes_to_list name)
  }

const equals_sign : UInt8 = 61

fn operands (env : Env) (arguments : List Bytes) : Operands =
  match arguments {
    Nil ↦ MkOperands env arguments;
    Cons argument rest ↦
      match split_assignment (Nil UInt8) (bytes_to_list argument) {
        None ↦ MkOperands env arguments;
        Some pair ↦
          match pair {
            MkProd name value ↦ operands (assign name value env) rest
          }
      }
  }

-- The octets before the first `=` (reversed in key) and those after it.
fn split_assignment (key : List UInt8) (rest : List UInt8) : Option (Prod Bytes Bytes) =
  match rest {
    Nil ↦ None (Prod Bytes Bytes);
    Cons octet more ↦
      match octet {
        61 ↦
          Some
            (Prod Bytes Bytes)
            (MkProd Bytes Bytes (list_to_bytes (reverse UInt8 key)) (list_to_bytes more));
        _ ↦ split_assignment (Cons UInt8 octet key) more
      }
  }

fn assign (name : Bytes) (value : Bytes) (env : Env) : Env =
  match env {
    Nil ↦ Cons (Prod Bytes Bytes) (MkProd Bytes Bytes name value) (Nil (Prod Bytes Bytes));
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦
          match bytes_deceq_eq key name {
            True ↦ Cons (Prod Bytes Bytes) (MkProd Bytes Bytes name value) rest;
            False ↦ Cons (Prod Bytes Bytes) entry (assign name value rest)
          }
      }
  }
```

## Printing

With no COMMAND the environment is printed, `NAME=VALUE` and an LF per
entry, in one console write.

```ken
proc env_run
      (cap : Cap FullAccess) (env : Env) (command : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Clock, Console] =
  match command {
    Nil ↦ print_env env;
    Cons name arguments ↦ run cap env name arguments
  }

proc print_env (env : Env) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    Report
    ExitCode
    (match env {
      Nil ↦ host_pure FullAccess Report no_report;
      Cons _ _ ↦
        put_text FullAccess (bytes_join (map (Prod Bytes Bytes) Bytes entry_line env)) no_report
    })
    (finish_with FullAccess b"env" 125 ExitCode.Success)

fn entry_line (entry : Prod Bytes Bytes) : Bytes =
  match entry {
    MkProd name value ↦ around name b"=" (bytes_concat value b"\n")
  }
```

## Running a command

`run_command` from `Capability.Process.Command` looks for COMMAND in the new
environment's `PATH`, as the C library's `execvp` does, and starts it with the
ARGs, the new environment, and `env`'s own standard input, output and error.
That page has the rules of the search: which directories count, which failures
move on to the next one, and what is reported at the end. `env` waits for
COMMAND and exits with its status. A signal that `env` gets meanwhile goes on to
COMMAND, so `env job & kill $!` ends the job.

```ken
proc run
      (cap : Cap FullAccess) (env : Env) (name : Bytes) (arguments : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Clock, Console] =
  host_bind
    FullAccess
    (CommandEnd ChildExit)
    ExitCode
    (run_command cap env name arguments)
    (λend.
      match end {
        CommandEnded status ↦ host_pure FullAccess ExitCode (command_exit_code status);
        CommandNotStarted reason ↦
          stop_with
            FullAccess
            b"env"
            (not_started_code reason)
            (not_started_text (quote_operand_bytes name) reason);
        CommandNotWatched reason ↦
          stop_with
            FullAccess
            b"env"
            125
            (cannot_wait (not_started_text (quote_operand_bytes name) reason));
        CommandLost ↦ stop_with FullAccess b"env" 125 (cannot_wait (quote_operand_bytes name))
      })
```

## Messages

A command that cannot be run is reported as GNU reports it, `env: NAME:
REASON`, with NAME the COMMAND as given. `quote_operand_bytes` from
`Data.Text.OperandQuote` quotes NAME as GNU `env` does in the C locale: in single
quotes, with `\'` and `\\` for an apostrophe and a backslash, and C escapes or three
octal digits for the other octets that cannot be printed, as in `\n`, `\001` and
`\377`. REASON is the C library's text for the error, from
`Capability.System.ErrorText`. A spawn refusal that has no errno of its own, such as
`Capability denied`, prints Ken's own text. `Capability.Process.Report` writes the
messages.

```ken
fn cannot_unset (name : Bytes) : Bytes =
  around
    b"cannot unset "
    (quote_operand_bytes name)
    (bytes_concat b": " (io_error_text IOError.InvalidInput))

fn cannot_wait (told : Bytes) : Bytes = bytes_concat b"cannot wait for " told
```

## Exit codes

The codes are GNU's:

- **0:** The environment or the text of `--help` or `--version` was printed, or
  COMMAND exited 0.
- **The child's status:** COMMAND exited with a nonzero code, which `env`
  passes on, or was killed by signal N, and `env` exits 128 + N.
- **125:** An option that is wrong or not supported, a `-u` NAME that is empty or
  holds `=`, a failed write, or a child that could not be waited for.
- **126:** COMMAND was found but could not be run, such as a file without
  execute permission or a directory, or the last path tried for it has a
  prefix that is not a directory.
- **127:** COMMAND was not found: the last path tried for it does not
  exist.

## Divergences from GNU env

- **A child killed by a signal.** GNU `env` replaces itself with COMMAND,
  so when COMMAND is killed by a signal, the process its parent waits for
  was killed by that signal. Ken spawns COMMAND as a child and waits for it,
  so `env` cannot die of the child's signal; it exits 128 + N instead. A
  shell reports both cases as the same number, `$?` of 143 for SIGTERM,
  but a parent that inspects the wait status sees an exit, not a signal.
- **QUIT and other signals that cannot be claimed** end the tool, and COMMAND
  goes on. HUP, INT, USR1, USR2 and TERM reach COMMAND. GNU `env` is COMMAND, so
  all of them do.
- **A signal to the whole process group,** as from a terminal, can reach COMMAND
  twice: by itself, and handed on by the tool. With GNU it comes once.
- **A signal after the end of COMMAND** is dropped while the tool still claims
  its signals, and the tool ends with the code of COMMAND. In the short time from
  then to its own end, the signal can end the tool. GNU has only the one
  program.
- **A descriptor above 2** that is open in the tool does not reach COMMAND. GNU
  hands it on.
- **Environment names the spawn refuses.** GNU passes an entry with an empty
  name, such as `=x`, on to COMMAND, whether it is an assignment or in the
  starting environment. The spawn plan refuses an empty name, or one holding
  NUL, with `IOError.InvalidInput`, so with a COMMAND the tool prints `env:
  NAME: Invalid argument` and exits 126. Without one, it prints `=x` as GNU
  does.
- **An entry without `=`** in the starting environment does not reach the tool.
  GNU prints it, and passes it on to COMMAND.
- **An entry named `KEN_CLI_WORKER_CHILD_FAULT_FD`** does not reach the tool
  under `ken run`, which uses that name for its own worker process. GNU has no
  such name.
- **An entry of `PATH` with 4,096 octets or more** is not used in the way of GNU. The
  design notes of `Capability.Process.Command` say how, and the row is one
  of `nice`.
- **Options.** Only `-i`, `-u`, `--help` and `--version` are supported, under
  all their names. GNU's other options (`-0`, `-C`, `-S`, `-v`, `-a`,
  `--block-signal` and the rest) end the run with `env: unsupported option '-0'`
  and exit 125.
- **`--help` and `--version`** print this tool's own text.
- **A name with a blank.** When a COMMAND that holds a blank is not found, GNU adds a
  second line, `env: use -[v]S to pass options in shebang lines`. The tool has no
  `-S`, and prints only the first.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 125. Neither prints anything about it.

## Authoring findings

- **The search for COMMAND is shared.** The spawn plan passes the program path
  to the OS as given (`spec/30-surface/38-ffi-io.md` section 1.11.1), so a tool
  that runs a command needs the rules of `execvp`. `timeout` and `nice` need
  the same ones, and they are in `Capability.Process.Command`.
- **The tool builds natively.** `ken native-build` took 18 s of processor time.
  The program answered as GNU does for 2,100 made-up command lines, but for what
  this page lists. Most of them are refused. The rows of this tool's test run it
  under `ken run` only, but for a stop of the tool.
- **A type and a constructor cannot share a name.** They share one namespace in a
  file, so `data Parsed = BadOptions | Parsed Options` fails with
  `DuplicateDefinition { name: "Parsed" }`.
