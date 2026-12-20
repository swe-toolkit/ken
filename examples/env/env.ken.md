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
Ken's capability confinement; the declaration acknowledges that. `main`
reads the options, builds the environment from the operands that follow
them, and then prints or runs.

```ken
program capabilities FS AFull, Process

import Capability.Console.Text (write)

import Capability.Process.Child
  (ChildInherit,
    SpawnPlan,
    spawn_plan,
    wait_child,
    withChild,
    with_environment,
    with_stderr,
    with_stdin,
    with_stdout)

import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError)

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.FixedWidth (intToUInt8)

const Env : Type = List (Prod Bytes Bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Process, Console] =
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

proc usage : HostIO AFull ExitCode visits [Console] =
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

fn lookup (name : Bytes) (env : Env) : Option Bytes =
  match env {
    Nil ↦ None Bytes;
    Cons entry rest ↦
      match entry {
        MkProd key value ↦
          match bytes_deceq_eq key name {
            True ↦ Some Bytes value;
            False ↦ lookup name rest
          }
      }
  }
```

## Printing

With no COMMAND the environment is printed, `NAME=VALUE` and an LF per
entry, in one console write.

```ken
proc env_run
      (cap : Cap AFull) (env : Env) (command : List Bytes)
    : HostIO AFull ExitCode
    visits [Process, Console] =
  match command {
    Nil ↦ print_env env;
    Cons name _ ↦ try_candidates cap env name command (candidates name env) False False
  }

proc print_env (env : Env) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    Bool
    ExitCode
    (put (list_to_bytes (env_lines env)))
    (λwritten.
      match written {
        True ↦ host_pure AFull ExitCode ExitCode.Success;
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

The spawn plan has no PATH search, and the child's environment is exactly
the plan's (section 1.11.1), so the tool searches itself, as the C
library's `execvp` does. A COMMAND with a slash is the one path tried. A
COMMAND without one is tried in each directory of the new environment's
`PATH`, in order, or of `/bin:/usr/bin` when it has no `PATH`; an empty
directory entry means the working directory. An empty COMMAND names no
file. The first path that spawns is the child. A path that does not exist,
or one with a prefix that is not a directory, moves on to the next. A path
refused for permission also moves on, and is remembered. If no path spawns,
the error is `Permission denied` with exit 126 when one was refused.
Otherwise it is the last path's error: `Not a directory` with exit 126, or
`No such file or directory` with exit 127. Any other spawn error stops the
search.

The child gets COMMAND as given as its `argv[0]`, the ARGs after it, the new
environment, and `env`'s own standard input, output and error. `env` waits
for it and exits with its status.

```ken
data Attempt = Spawned ChildExit | NotThere | NotADirectory | Denied | Failed Bytes | Lost

fn candidates (name : Bytes) (env : Env) : List Bytes =
  match bytes_to_list name {
    Nil ↦ Nil Bytes;
    Cons _ _ ↦
      match any_byte is_slash (bytes_to_list name) {
        True ↦ Cons Bytes name (Nil Bytes);
        False ↦
          in_directories
            name
            (path_elements
              (bytes_to_list
                (match lookup (t "PATH") env {
                  None ↦ t "/bin:/usr/bin";
                  Some path ↦ path
                }))
              (Nil UInt8))
      }
  }

-- The PATH entries, split at each colon; `current` is the entry so far,
-- reversed.
fn path_elements (octets : List UInt8) (current : List UInt8) : List (List UInt8) =
  match octets {
    Nil ↦ Cons (List UInt8) (reverse UInt8 current) (Nil (List UInt8));
    Cons octet rest ↦
      match is_byte octet (58 : Int) {
        True ↦ Cons (List UInt8) (reverse UInt8 current) (path_elements rest (Nil UInt8));
        False ↦ path_elements rest (Cons UInt8 octet current)
      }
  }

fn in_directories (name : Bytes) (directories : List (List UInt8)) : List Bytes =
  match directories {
    Nil ↦ Nil Bytes;
    Cons directory rest ↦
      Cons
        Bytes
        (match directory {
          Nil ↦ name;
          Cons _ _ ↦
            list_to_bytes
              (list_append UInt8 directory (Cons UInt8 (47 : UInt8) (bytes_to_list name)))
        })
        (in_directories name rest)
  }

proc try_candidates
      (cap : Cap AFull)
      (env : Env)
      (name : Bytes)
      (argv : List Bytes)
      (paths : List Bytes)
      (denied : Bool)
      (not_directory : Bool)
    : HostIO AFull ExitCode
    visits [Process, Console] =
  match paths {
    Nil ↦
      match denied {
        True ↦ complain (cannot_run name (t "Permission denied")) (126 : UInt8);
        False ↦
          match not_directory {
            True ↦ complain (cannot_run name (t "Not a directory")) (126 : UInt8);
            False ↦ complain (cannot_run name (t "No such file or directory")) (127 : UInt8)
          }
      };
    Cons path rest ↦
      host_bind
        AFull
        Attempt
        ExitCode
        (attempt cap env path argv)
        (λtried.
          match tried {
            Spawned status ↦ host_pure AFull ExitCode (exit_status status);
            NotThere ↦ try_candidates cap env name argv rest denied False;
            NotADirectory ↦ try_candidates cap env name argv rest denied True;
            Denied ↦ try_candidates cap env name argv rest True not_directory;
            Failed reason ↦ complain (cannot_run name reason) (126 : UInt8);
            Lost ↦
              complain (bytes_concat (t "env: cannot wait for ") (quoted name)) (125 : UInt8)
          })
  }

proc attempt
      (cap : Cap AFull) (env : Env) (path : Bytes) (argv : List Bytes)
    : HostIO AFull Attempt
    visits [Process] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult Unit ChildExit))
    Attempt
    (withChild AFull Unit ChildExit cap (plan env path argv) (λchild. waited child))
    (λspawned.
      host_pure
        AFull
        Attempt
        (match spawned {
          Err failure ↦ spawn_failure failure;
          Ok bracket ↦
            match bracket {
              ResourceBracketOk status ↦ Spawned status;
              ResourceBracketBodyError _ ↦ Lost;
              ResourceBracketReleaseError _ ↦ Lost;
              ResourceBracketBodyAndReleaseError _ _ ↦ Lost
            }
        }))

fn plan (env : Env) (path : Bytes) (argv : List Bytes) : SpawnPlan =
  with_stderr
    (with_stdout
      (with_stdin
        (with_environment (spawn_plan path argv) env)
        (ChildInherit ConsoleStream.Stdin))
      (ChildInherit ConsoleStream.Stdout))
    (ChildInherit ConsoleStream.Stderr)

proc waited
      (child : Resource ResourceKind.ChildProcess)
    : HostIO AFull (ResourceBodyResult Unit ChildExit)
    visits [Process] =
  host_bind
    AFull
    (Result ResourceError ChildExit)
    (ResourceBodyResult Unit ChildExit)
    (wait_child AFull child)
    (λwaited_for.
      host_pure
        AFull
        (ResourceBodyResult Unit ChildExit)
        (match waited_for {
          Ok status ↦ ResourceBodyOk Unit ChildExit status;
          Err _ ↦ ResourceBodyErr Unit ChildExit MkUnit
        }))

fn spawn_failure (failure : ResourceError) : Attempt =
  match failure {
    ResourceError.ResourceHostIO cause ↦ spawn_cause cause;
    ResourceError.Closed ↦ Failed (t "Resource closed");
    ResourceError.MalformedResource ↦ Failed (t "Malformed resource");
    ResourceError.RightNotHeld _ _ ↦ Failed (t "Right not held");
    ResourceError.ReleaseFailed _ _ _ ↦ Failed (t "Release failed");
    ResourceError.ResourceKindMismatch _ _ ↦ Failed (t "Resource kind mismatch");
    ResourceError.BufferLimit ↦ Failed (t "Buffer limit");
    ResourceError.AllocationFailed ↦ Failed (t "Allocation failed");
    ResourceError.InvalidOffset ↦ Failed (t "Invalid offset");
    ResourceError.InvalidBounds ↦ Failed (t "Invalid bounds");
    ResourceError.NoProgress ↦ Failed (t "No progress");
    ResourceError.MappingLimit ↦ Failed (t "Mapping limit")
  }

fn spawn_cause (cause : IOError) : Attempt =
  match cause {
    IOError.NotFound ↦ NotThere;
    IOError.NotDirectory ↦ NotADirectory;
    IOError.PermissionDenied ↦ Denied;
    IOError.CapabilityDenied ↦ Failed (t "Capability denied");
    IOError.BrokenPipe ↦ Failed (t "Broken pipe");
    IOError.Interrupted ↦ Failed (t "Interrupted system call");
    IOError.AlreadyExists ↦ Failed (t "File exists");
    IOError.InvalidInput ↦ Failed (t "Invalid argument");
    IOError.IsDirectory ↦ Failed (t "Is a directory");
    IOError.NotEmpty ↦ Failed (t "Directory not empty");
    IOError.Unsupported ↦ Failed (t "Operation not supported");
    IOError.Revoked ↦ Failed (t "Capability revoked");
    IOError.Other errno ↦ Failed (errno_text errno)
  }

-- The C library's text for the errno values a spawn reports as `Other`
-- (section 1.11.3).
fn errno_text (errno : Int) : Bytes =
  match eq_int errno (8 : Int) {
    True ↦ t "Exec format error";
    False ↦
      match eq_int errno (7 : Int) {
        True ↦ t "Argument list too long";
        False ↦
          match eq_int errno (26 : Int) {
            True ↦ t "Text file busy";
            False ↦ t "Unrecognized error"
          }
      }
  }

-- A child that exited passes its code on. A child killed by signal N
-- makes env exit 128 + N.
fn exit_status (status : ChildExit) : ExitCode =
  match status {
    ChildExit.Exited code ↦
      match eq_int (uint8_to_int code) (0 : Int) {
        True ↦ ExitCode.Success;
        False ↦ ExitCode.Failure code
      };
    ChildExit.Signaled signal ↦
      match intToUInt8 (add_int (128 : Int) (uint8_to_int signal)) {
        Some code ↦ ExitCode.Failure code;
        None ↦ ExitCode.Failure (255 : UInt8)
      }
  }
```

## Messages

A command that cannot be run is reported as GNU reports it, `env: NAME:
REASON`, with NAME the COMMAND as given. NAME is quoted as GNU `env`
quotes it in the C locale: in single quotes, with a single quote written
`\'` and a backslash `\\`, the control characters that C writes with a
letter written so (`\n`, `\t` and the others), and any other octet outside
printable ASCII written as a backslash and three octal digits, as in
`\001` and `\377`. REASON is the C library's
text for the error. A spawn refusal that has no errno of its own, such as
`Capability denied`, prints the tool's own text, as does an errno the tool
does not map, which prints `Unrecognized error`.

```ken
fn cannot_run (name : Bytes) (reason : Bytes) : Bytes =
  bytes_concat (t "env: ") (bytes_concat (quoted name) (bytes_concat (t ": ") reason))

fn cannot_unset (name : Bytes) : Bytes =
  bytes_concat (t "env: cannot unset ") (bytes_concat (quoted name) (t ": Invalid argument"))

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

fn is_slash (octet : UInt8) : Bool = is_byte octet (47 : Int)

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
proc put (output : Bytes) : HostIO AFull Bool visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure AFull Bool True;
    False ↦
      host_bind
        AFull
        (Result IOError Unit)
        Bool
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout output))
        (λwritten.
          host_pure
            AFull
            Bool
            (match written {
              Err _ ↦ False;
              Ok _ ↦ True
            }))
  }

-- Writes one line to stderr and exits with `code`. A failure to write the
-- line does not change the code.
proc complain (message : Bytes) (code : UInt8) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. host_pure AFull ExitCode (ExitCode.Failure code))
```

## Divergences from GNU env

- **A child killed by a signal.** GNU `env` replaces itself with COMMAND,
  so when COMMAND is killed by a signal, the process its parent waits for
  was killed by that signal. Ken spawns COMMAND as a child and waits for it,
  so `env` cannot die of the child's signal; it exits 128 + N instead. A
  shell reports both cases as the same number, `$?` of 143 for SIGTERM,
  but a parent that inspects the wait status sees an exit, not a signal.
- **A script without `#!`.** The C library's `execvp` runs a file the kernel
  refuses with ENOEXEC through `/bin/sh`. The spawn plan does not, so the
  tool prints `env: NAME: Exec format error` and exits 126.
- **Environment names the spawn refuses.** GNU passes an assignment with an
  empty name, such as `=x`, on to COMMAND. The spawn plan refuses an empty
  name, or one holding NUL, with `IOError.InvalidInput`, so with a COMMAND
  the tool prints `env: NAME: Invalid argument` and exits 126. Without one,
  it prints `=x` as GNU does.
- **Other errors a search moves past.** The C library's `execvp` also
  moves on to the next directory after ESTALE, ENODEV and ETIMEDOUT. These
  arrive as `IOError.Other`, and the tool stops the search on any `Other`,
  printing `env: NAME: Unrecognized error` and exiting 126.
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

- **The spawn has no PATH search, so the tool carries one.** The spawn plan
  passes the program path to the OS as given (`spec/30-surface/38-ffi-io.md`
  section 1.11.1), and the catalog has no search over an environment's
  `PATH`, so the `execvp` rules live in this file: the colon split, the
  empty entry, the default `/bin:/usr/bin`, and which spawn errors move on
  to the next directory. Spawn errors arrive as `IOError` cases rather than
  errno values, so the search continues on `NotFound` and `NotDirectory`,
  remembers whether the last of them was `NotDirectory`, and remembers
  `PermissionDenied`.
- **A wildcard arm is refused at the top of a match.** As in `ls`, the
  elaborator refuses `_ ↦` as the last arm of a `match` ("non-constructor
  pattern in match (wildcard/var not yet supported at top level; use
  constructor patterns)"), so `spawn_failure` lists all twelve
  `ResourceError` cases and `spawn_cause` all thirteen `IOError` cases,
  where only three of each are told apart.
- **The `IOError.Other` errno has no text.** There is no catalog function
  from an errno to the C library's text, so `errno_text` maps the three
  values section 1.11.3 names and prints `Unrecognized error` for the rest.
- **Message quoting is written here.** GNU `env` quotes a name in C-locale
  style, `'it\'s'`, where GNU `ls` uses shell quoting, `"it's"`. The catalog
  has no function for either, and the frame adds no catalog component, so
  the C-locale rules live in this file.
- **The native build accepts the entry but cannot emit it.**
  `ken native-build` reads `main` from the plain `ken` fence and checks the
  program, then fails in object emission: "unsupported runtime-IR lowering:
  PrimitiveCall: list_to_bytes requires a statically shaped List UInt8 in
  native lowering"
  (`crates/ken-runtime/src/cranelift_backend/lowering/core/primitive.rs`).
  The tool builds its output, its paths and its messages as `List UInt8`
  computed at run time and turns them into `Bytes` with `list_to_bytes`.
  It runs under `ken run` and makes no native parity claim.
- **A type and a constructor cannot share a name.** `data Parsed =
  BadOptions | Parsed Options (List Bytes)` fails with `DuplicateDefinition
  { name: "Parsed" }`, so the type here is `Reading`. Types and constructors
  share one namespace in a file.
