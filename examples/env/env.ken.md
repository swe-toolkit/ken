# `env`: run a program in a modified environment

`env [-i] [-u NAME]... [NAME=VALUE]... [COMMAND [ARG]...]` builds an
environment and then either prints it or runs COMMAND in it, as GNU `env`
does with `LC_ALL=C`:

```sh
ken run examples/env/env.ken.md -- [-i] [-u NAME]... [NAME=VALUE]... [COMMAND [ARG]...]
```

The environment starts as the one `env` was given, or empty with `-i`. Each
`-u NAME` removes NAME. Each `NAME=VALUE` then sets NAME: a name already
present keeps its place and takes the new value, and a new name goes at the
end, so `env -i A=1 A=2` prints `A=2` once. With no COMMAND, `env` prints
the environment, one `NAME=VALUE` line per entry, in order. With a COMMAND,
it runs COMMAND with ARGs in that environment and exactly that environment,
with its own standard streams, waits for it, and exits with its status. A
COMMAND without a slash is looked for in the directories of the new
environment's `PATH`.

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

import Capability.Console.Text (write)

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

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (io_error_text)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Collections.Derived (list_append, reverse)

const Env : Type = List (Prod Bytes Bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Clock, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match options default_options argv {
            BadOptions ↦ usage;
            Parsed found rest ↦
              match found {
                MkOptions ignore names ↦
                  match unset_refusal ignore names {
                    Some bad ↦ complain (cannot_unset bad) (125 : UInt8);
                    None ↦
                      match operands (unset_all names (starting ignore input)) rest {
                        MkOperands env command ↦ env_run cap env command
                      }
                  }
              }
          }
      }
  }

proc usage : HostIO FullAccess ExitCode visits [Console] =
  complain (t "usage: env [-i] [-u NAME]... [NAME=VALUE]... [COMMAND [ARG]...]") (125 : UInt8)
```

## Options

The options come first, and the first argument that is not an option ends
them, as GNU `env` reads them. `-i` starts from an empty environment. `-u
NAME` removes NAME; the name may follow in the same argument, as in
`-uNAME`, and `-i` may share a cluster with it, as in `-iu NAME`. `--` ends
the options. Any other option, a long option included, ends the run with
the usage line and exit 125.

A lone `-` also ends the options, as an operand does. Once the options have
ended, one lone `-` in the next position starts from an empty environment,
as `-i` does, and is consumed. That position holds a `-` in two cases: the
options ended at that `-`, or they ended at `--` and a `-` follows it. So
`env - -i` runs a command named `-i`, `env - -` one named `-`, and `env --
-` prints an empty environment.

```ken
-- Whether -i was given, and the names to remove.
data Options = MkOptions Bool (List Bytes)

const default_options : Options = MkOptions False (Nil Bytes)

data Reading = BadOptions | Parsed Options (List Bytes)

-- What one cluster of letters leaves: options complete, options waiting for
-- the NAME of -u in the next argument, or an unsupported letter.
data Cluster = Settled Options | AwaitsName Options | Unsupported

fn options (found : Options) (arguments : List Bytes) : Reading =
  match arguments {
    Nil ↦ Parsed found arguments;
    Cons argument rest ↦
      match bytes_to_list argument {
        Nil ↦ Parsed found arguments;
        Cons first more ↦
          match is_byte first (45 : Int) {
            False ↦ Parsed found arguments;
            True ↦
              match more {
                -- A lone `-` ends the options and is itself the `-` after them.
                Nil ↦ Parsed (ignoring found) rest;
                Cons second tail ↦
                  match is_byte second (45 : Int) {
                    True ↦
                      match tail {
                        Nil ↦ after_double_dash found rest;
                        Cons _ _ ↦ BadOptions
                      };
                    False ↦
                      match cluster found more {
                        Settled settled ↦ options settled rest;
                        Unsupported ↦ BadOptions;
                        AwaitsName waiting ↦
                          match rest {
                            Nil ↦ BadOptions;
                            Cons name after ↦ options (removing name waiting) after
                          }
                      }
                  }
              }
          }
      }
  }

-- The options ended at `--`: a lone `-` after it starts from an empty
-- environment and is consumed.
fn after_double_dash (found : Options) (arguments : List Bytes) : Reading =
  match arguments {
    Nil ↦ Parsed found arguments;
    Cons argument rest ↦
      match is_lone_dash (bytes_to_list argument) {
        True ↦ Parsed (ignoring found) rest;
        False ↦ Parsed found arguments
      }
  }

fn is_lone_dash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first more ↦
      match more {
        Nil ↦ is_byte first (45 : Int);
        Cons _ _ ↦ False
      }
  }

fn cluster (found : Options) (letters : List UInt8) : Cluster =
  match letters {
    Nil ↦ Settled found;
    Cons letter more ↦
      match is_byte letter (105 : Int) {
        True ↦ cluster (ignoring found) more;
        False ↦
          match is_byte letter (117 : Int) {
            False ↦ Unsupported;
            True ↦
              match more {
                Nil ↦ AwaitsName found;
                Cons _ _ ↦ Settled (removing (list_to_bytes more) found)
              }
          }
      }
  }

fn ignoring (found : Options) : Options =
  match found {
    MkOptions _ names ↦ MkOptions True names
  }

fn removing (name : Bytes) (found : Options) : Options =
  match found {
    MkOptions ignore names ↦ MkOptions ignore (Cons Bytes name names)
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
      match refused_name (bytes_to_list name) {
        True ↦ Some Bytes name;
        False ↦ first_refused rest
      }
  }

fn refused_name (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons _ _ ↦ any_byte is_equals octets
  }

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
      match is_byte octet (61 : Int) {
        True ↦
          Some
            (Prod Bytes Bytes)
            (MkProd Bytes Bytes (list_to_bytes (reverse UInt8 key)) (list_to_bytes more));
        False ↦ split_assignment (Cons UInt8 octet key) more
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
    Bool
    ExitCode
    (put (list_to_bytes (env_lines env)))
    (λwritten.
      match written {
        True ↦ host_pure FullAccess ExitCode ExitCode.Success;
        False ↦ complain (t "env: write error") (125 : UInt8)
      })

fn env_lines (env : Env) : List UInt8 =
  match env {
    Nil ↦ Nil UInt8;
    Cons entry rest ↦
      match entry {
        MkProd key value ↦
          list_append
            UInt8
            (bytes_to_list key)
            (Cons
              UInt8
              (61 : UInt8)
              (list_append
                UInt8
                (bytes_to_list value)
                (Cons UInt8 (10 : UInt8) (env_lines rest))))
      }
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
          complain
            (bytes_concat (t "env: ") (not_started_text (quoted name) reason))
            (not_started_code reason);
        CommandNotWatched reason ↦
          complain
            (bytes_concat (t "env: cannot wait for ") (not_started_text (quoted name) reason))
            (125 : UInt8);
        CommandLost ↦
          complain (bytes_concat (t "env: cannot wait for ") (quoted name)) (125 : UInt8)
      })
```

## Messages

A command that cannot be run is reported as GNU reports it, `env: NAME:
REASON`, with NAME the COMMAND as given. NAME is quoted as GNU `env`
quotes it in the C locale: in single quotes, with a single quote written
`\'` and a backslash `\\`, the control characters that C writes with a
letter written so (`\n`, `\t` and the others), and any other octet outside
printable ASCII written as a backslash and three octal digits, as in
`\001` and `\377`. REASON is the C library's
text for the error, from `Capability.System.ErrorText`. A spawn refusal that
has no errno of its own, such as `Capability denied`, prints Ken's own text.

```ken
fn cannot_unset (name : Bytes) : Bytes =
  bytes_concat
    (t "env: cannot unset ")
    (bytes_concat (quoted name) (bytes_concat (t ": ") (io_error_text IOError.InvalidInput)))

fn quoted (name : Bytes) : Bytes =
  list_to_bytes (Cons UInt8 (39 : UInt8) (escaped (bytes_to_list name)))

-- The octets with C escapes, then the closing quote.
fn escaped (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (39 : UInt8) (Nil UInt8);
    Cons octet rest ↦ list_append UInt8 (escape octet) (escaped rest)
  }

fn escape (octet : UInt8) : List UInt8 =
  match letter_escape (uint8_to_int octet) {
    Some letter ↦ Cons UInt8 (92 : UInt8) (Cons UInt8 letter (Nil UInt8));
    None ↦
      match printable (uint8_to_int octet) {
        True ↦ Cons UInt8 octet (Nil UInt8);
        False ↦ octal (uint8_to_int octet)
      }
  }

-- The letter after the backslash for the octets C writes that way: the
-- quote and backslash themselves, and the control characters with a
-- letter of their own.
fn letter_escape (code : Int) : Option UInt8 =
  match eq_int code (39 : Int) {
    True ↦ Some UInt8 (39 : UInt8);
    False ↦
      match eq_int code (92 : Int) {
        True ↦ Some UInt8 (92 : UInt8);
        False ↦
          match leq_int code (6 : Int) {
            True ↦ None UInt8;
            False ↦
              match leq_int code (13 : Int) {
                False ↦ None UInt8;
                True ↦ nth_byte (sub_int code (7 : Int)) (bytes_to_list b"abtnvfr")
              }
          }
      }
  }

fn printable (code : Int) : Bool =
  match leq_int (32 : Int) code {
    False ↦ False;
    True ↦ leq_int code (126 : Int)
  }

-- A backslash and the three octal digits of code.
fn octal (code : Int) : List UInt8 =
  Cons UInt8 (92 : UInt8)
  (Cons UInt8 (octal_digit (div_int code (64 : Int)))
  (Cons UInt8 (octal_digit (mod_int (div_int code (8 : Int)) (8 : Int)))
  (Cons UInt8 (octal_digit (mod_int code (8 : Int)))
  (Nil UInt8))))

fn octal_digit (value : Int) : UInt8 =
  match nth_byte value (bytes_to_list b"01234567") {
    Some digit ↦ digit;
    None ↦ (48 : UInt8)
  }

-- The octet at index of octets, counting from 0.
fn nth_byte (index : Int) (octets : List UInt8) : Option UInt8 =
  match octets {
    Nil ↦ None UInt8;
    Cons octet rest ↦
      match eq_int index (0 : Int) {
        True ↦ Some UInt8 octet;
        False ↦ nth_byte (sub_int index (1 : Int)) rest
      }
  }

fn any_byte (p : UInt8 → Bool) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match p octet {
        True ↦ True;
        False ↦ any_byte p rest
      }
  }

fn is_equals (octet : UInt8) : Bool = is_byte octet (61 : Int)

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

The codes are GNU's:

- **0:** The environment was printed, or COMMAND exited 0.
- **The child's status:** COMMAND exited with a nonzero code, which `env`
  passes on, or was killed by signal N, and `env` exits 128 + N.
- **125:** An option `env` does not support, `-u` with no NAME, a `-u` NAME
  that is empty or holds `=`, a failed write of the environment, or a child
  that could not be waited for.
- **126:** COMMAND was found but could not be run, such as a file without
  execute permission or a directory, or the last path tried for it has a
  prefix that is not a directory.
- **127:** COMMAND was not found: the last path tried for it does not
  exist.

```ken
-- Writes to stdout and says whether the write succeeded. Empty output is
-- not written.
proc put (output : Bytes) : HostIO FullAccess Bool visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure FullAccess Bool True;
    False ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        Bool
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout output))
        (λwritten.
          host_pure
            FullAccess
            Bool
            (match written {
              Err _ ↦ False;
              Ok _ ↦ True
            }))
  }

-- Writes one line to stderr and exits with `code`. A failure to write the
-- line does not change the code.
proc complain (message : Bytes) (code : UInt8) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console
      FullAccess
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure code))
```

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
- **Options.** Only `-i`, `-u NAME`, `--` and the lone `-` are supported. GNU's other
  options (`-0`, `-C`, `-S`, `-v`, `--block-signal` and the others) and every
  long option, `--ignore-environment` and `--unset` included, end the run
  with the usage line and exit 125, where GNU prints its own error lines
  or accepts them.
- **Messages.** A failed write prints `env: write error` without the C
  library's reason. When a COMMAND holding a blank is not found, GNU adds a
  second line, `env: use -[v]S to pass options in shebang lines`; the tool
  prints only the first.

## Authoring findings

- **The search for COMMAND is shared.** The spawn plan passes the program path
  to the OS as given (`spec/30-surface/38-ffi-io.md` section 1.11.1), so a tool
  that runs a command needs the rules of `execvp`. `timeout` and `nice` need
  the same ones, and they are in `Capability.Process.Command`.
- **Message quoting is written here.** GNU `env` quotes a name in C-locale
  style, `'it\'s'`, where GNU `ls` uses shell quoting, `"it's"`. The catalog
  has no function for either, and the frame adds no catalog component, so
  the C-locale rules live in this file.
- **The tool builds natively.** `ken native-build` took 13 s of processor time. The
  program equals GNU `env` in exit status and output for 15 command lines: the
  options, a command that runs, one that is not found or not allowed, and one that
  a signal ends, by the code that a shell shows. The rows of this tool's test run it
  under `ken run` only, but for a stop of the tool.
- **A type and a constructor cannot share a name.** `data Parsed =
  BadOptions | Parsed Options (List Bytes)` fails with `DuplicateDefinition
  { name: "Parsed" }`, so the type here is `Reading`. Types and constructors
  share one namespace in a file.
