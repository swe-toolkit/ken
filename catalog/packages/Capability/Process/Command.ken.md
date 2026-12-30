# A command found by its name

`Capability.Process.Command` runs a command as a shell would find it: by a name
such as `ls`, in the folders of `PATH`. The command has the standard streams of
the program, and the program waits for its end.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`withChild` starts one file, and the plan names it with its path. A tool that
runs another command, such as `env` or `timeout`, gets a name from its user. It
has to look for that name in the folders of `PATH`, and it has to know which
failures mean "look in the next folder" and which one it reports at the end. At
last it gives the exit code of the command as its own. These rules are the same
for every such tool, and each has cases that are easy to miss.

## Definition

`run_command` looks for the command and starts it. `body` gets the running child
and says what to do until its end. `until_its_end` is the body of a tool that
only waits.

```ken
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

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError)

import Core.Classes.LawfulClasses (bool_or)

import Core.Logic.Transport (cong)

import Data.Collections.Derived (reverse)

import Data.Numeric.FixedWidth (intToUInt8)

-- The answer of the body, or why no command was started: the error, if the system has given
-- one. `CommandLost` is a command that ran and could not be waited for.

pub data CommandEnd r = CommandEnded r | CommandNotStarted (Option IOError) | CommandLost

export CommandEnded, CommandNotStarted, CommandLost

pub proc run_command
      (r : Type)
      (cap : Cap AFull)
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
      (body : Resource ResourceKind.ChildProcess → HostIO AFull (ResourceBodyResult Unit r))
    : HostIO AFull (CommandEnd r)
    visits [Process] =
  try_each
    r
    cap
    environment
    name
    arguments
    body
    (starts (command_paths name environment))
    nothing_tried

pub proc until_its_end
      (child : Resource ResourceKind.ChildProcess)
    : HostIO AFull (ResourceBodyResult Unit ChildExit)
    visits [Process] =
  host_bind
    AFull
    (Result ResourceError ChildExit)
    (ResourceBodyResult Unit ChildExit)
    (wait_child AFull child)
    (λwaited.
      host_pure
        AFull
        (ResourceBodyResult Unit ChildExit)
        (match waited {
          Ok status ↦ ResourceBodyOk Unit ChildExit status;
          Err _ ↦ ResourceBodyErr Unit ChildExit MkUnit
        }))
```

### The exit code

A tool ends as its command has ended. For a command that a signal has ended the
code is 128 and the number of the signal, as in a shell. If the command was not
found, the code is 127, and if it was found and cannot run, 126.

```ken
pub fn command_exit_code (status : ChildExit) : ExitCode =
  match status {
    ChildExit.Exited code ↦ exit_code_of (is_zero code) code;
    ChildExit.Signaled signal ↦
      exit_code_or_255 (intToUInt8 (add_int 128 (uint8_to_int signal)))
  }

pub fn is_zero (code : UInt8) : Bool = eq_int (uint8_to_int code) 0

fn exit_code_of (zero : Bool) (code : UInt8) : ExitCode =
  match zero {
    True ↦ ExitCode.Success;
    False ↦ ExitCode.Failure code
  }

-- The numbers of signals end before 128, so there is always a code.
fn exit_code_or_255 (sum : Option UInt8) : ExitCode =
  match sum {
    None ↦ ExitCode.Failure 255;
    Some code ↦ ExitCode.Failure code
  }

pub fn not_started_code (reason : Option IOError) : UInt8 =
  match error_number reason {
    2 ↦ 127;
    _ ↦ 126
  }

-- The number of the error in Linux, and 0 for an error that has none.
fn error_number (reason : Option IOError) : Int =
  match reason {
    None ↦ 0;
    Some cause ↦
      match io_error_errno cause {
        None ↦ 0;
        Some number ↦ number
      }
  }

-- `shown` is the name as the message shows it.

pub fn not_started_text (shown : Bytes) (reason : Option IOError) : Bytes =
  match reason {
    None ↦ shown;
    Some cause ↦ bytes_concat shown (bytes_concat b": " (io_error_text cause))
  }
```

### Where a command can be

A name with a slash is a path, and no other one is tried. Any other name is tried
in each folder of `PATH`, in order, or of `/bin:/usr/bin` if the environment has
no `PATH`. An empty entry means the working directory. An entry of 4,096 octets
or more is passed over. An empty name stands for no file.

```ken
pub fn command_paths (name : Bytes) (environment : List (Prod Bytes Bytes)) : List Bytes =
  paths_of name (bytes_to_list name) (folders environment)

fn paths_of (name : Bytes) (octets : List UInt8) (folders : List Bytes) : List Bytes =
  match octets {
    Nil ↦ Nil Bytes;
    Cons _ _ ↦ path_or_search name (has_slash octets) folders
  }

fn path_or_search (name : Bytes) (is_path : Bool) (folders : List Bytes) : List Bytes =
  match is_path {
    True ↦ Cons Bytes name (Nil Bytes);
    False ↦ in_each folders name
  }

pub fn has_slash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        47 ↦ True;
        _ ↦ has_slash rest
      }
  }

fn folders (environment : List (Prod Bytes Bytes)) : List Bytes =
  match environment_value b"PATH" environment {
    None ↦ entries (Nil UInt8) (bytes_to_list b"/bin:/usr/bin");
    Some path ↦ entries (Nil UInt8) (bytes_to_list path)
  }

-- The entries between the colons. `entry` holds the octets since the last one, the last first.
fn entries (entry : List UInt8) (octets : List UInt8) : List Bytes =
  match octets {
    Nil ↦ Cons Bytes (list_to_bytes (reverse UInt8 entry)) (Nil Bytes);
    Cons first rest ↦
      match first {
        58 ↦ Cons Bytes (list_to_bytes (reverse UInt8 entry)) (entries (Nil UInt8) rest);
        _ ↦ entries (Cons UInt8 first entry) rest
      }
  }

fn in_each (folders : List Bytes) (name : Bytes) : List Bytes =
  match folders {
    Nil ↦ Nil Bytes;
    Cons folder rest ↦
      match folder {
        b"" ↦ Cons Bytes name (in_each rest name);
        _ ↦
          match leq_int (bytes_length folder) 4095 {
            True ↦
              Cons Bytes (bytes_concat folder (bytes_concat b"/" name)) (in_each rest name);
            False ↦ in_each rest name
          }
      }
  }
```

### The search

A path that cannot be started ends the search, unless its failure says that the
command is not there, or that the place cannot be reached. After a refusal for lack
of permission the search goes on too, and if nothing is found, that refusal is the
answer. Otherwise the answer is the last failure.

A file that is no program for the system, for lack of a first line such as
`#!/bin/sh`, is given to `/bin/sh` as a script.

```ken
-- A path as a program, and the same path as a script, which is tried only if the system has
-- just said that it is no program.
data Start = AsProgram Bytes | AsScript Bytes

fn starts (paths : List Bytes) : List Start =
  match paths {
    Nil ↦ Nil Start;
    Cons path rest ↦ Cons Start (AsProgram path) (Cons Start (AsScript path) (starts rest))
  }

-- Whether a path was refused for lack of permission, and the last failure.
data Tried = MkTried Bool (Option IOError)

const nothing_tried : Tried = MkTried False (None IOError)

proc try_each
      (r : Type)
      (cap : Cap AFull)
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
      (body : Resource ResourceKind.ChildProcess → HostIO AFull (ResourceBodyResult Unit r))
      (left : List Start)
      (tried : Tried)
    : HostIO AFull (CommandEnd r)
    visits [Process] =
  match left {
    Nil ↦ host_pure AFull (CommandEnd r) (CommandNotStarted r (answer_after name tried));
    Cons start rest ↦
      match is_due start tried {
        False ↦ try_each r cap environment name arguments body rest tried;
        True ↦
          host_bind
            AFull
            (CommandEnd r)
            (CommandEnd r)
            (try_one r cap (plan_of environment name arguments start) body)
            (λend.
              match end {
                CommandEnded answer ↦ host_pure AFull (CommandEnd r) end;
                CommandLost ↦ host_pure AFull (CommandEnd r) end;
                CommandNotStarted reason ↦
                  match goes_on reason {
                    False ↦ host_pure AFull (CommandEnd r) end;
                    True ↦
                      try_each
                        r
                        cap
                        environment
                        name
                        arguments
                        body
                        rest
                        (after_failure reason tried)
                  }
              })
      }
  }

proc try_one
      (r : Type)
      (cap : Cap AFull)
      (plan : SpawnPlan)
      (body : Resource ResourceKind.ChildProcess → HostIO AFull (ResourceBodyResult Unit r))
    : HostIO AFull (CommandEnd r)
    visits [Process] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult Unit r))
    (CommandEnd r)
    (withChild AFull Unit r cap plan body)
    (λspawned.
      host_pure
        AFull
        (CommandEnd r)
        (match spawned {
          Err failure ↦ CommandNotStarted r (resource_io_error failure);
          Ok bracket ↦
            match bracket {
              ResourceBracketOk answer ↦ CommandEnded r answer;
              ResourceBracketBodyError _ ↦ CommandLost r;
              ResourceBracketReleaseError _ ↦ CommandLost r;
              ResourceBracketBodyAndReleaseError _ _ ↦ CommandLost r
            }
        }))

-- The command gets its name as the user has given it. The shell gets the path of the script.
fn plan_of
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
      (start : Start)
    : SpawnPlan =
  match start {
    AsProgram path ↦ with_all environment (spawn_plan path (Cons Bytes name arguments));
    AsScript path ↦
      with_all
        environment
        (spawn_plan b"/bin/sh" (Cons Bytes b"/bin/sh" (Cons Bytes path arguments)))
  }

fn with_all (environment : List (Prod Bytes Bytes)) (plan : SpawnPlan) : SpawnPlan =
  with_stderr
    (with_stdout
      (with_stdin (with_environment plan environment) (ChildInherit ConsoleStream.Stdin))
      (ChildInherit ConsoleStream.Stdout))
    (ChildInherit ConsoleStream.Stderr)

fn is_due (start : Start) (tried : Tried) : Bool =
  match start {
    AsProgram _ ↦ True;
    AsScript _ ↦
      match tried {
        MkTried _ last ↦ is_no_program last
      }
  }

fn is_no_program (reason : Option IOError) : Bool = eq_int (error_number reason) 8

-- After: not found, no program, permission denied, no such device, not a directory,
-- connection timed out, and a file that its server has no more.
fn goes_on (reason : Option IOError) : Bool =
  match error_number reason {
    2 ↦ True;
    8 ↦ True;
    13 ↦ True;
    19 ↦ True;
    20 ↦ True;
    110 ↦ True;
    116 ↦ True;
    _ ↦ False
  }

fn after_failure (reason : Option IOError) (tried : Tried) : Tried =
  match tried {
    MkTried denied _ ↦ MkTried (bool_or denied (eq_int (error_number reason) 13)) reason
  }

-- An empty name has no path, and the answer for it is that it was not found.
fn answer_after (name : Bytes) (tried : Tried) : Option IOError =
  match tried {
    MkTried denied last ↦
      match denied {
        True ↦ Some IOError IOError.PermissionDenied;
        False ↦
          match name {
            b"" ↦ Some IOError IOError.NotFound;
            _ ↦ last
          }
      }
  }
```

## Using it

This tool runs its arguments as a command. It ends as the command does, and says so
if there is no such command.

```ken example
import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (exit_with_message)

proc run_arguments
      (cap : Cap AFull) (input : ProcessInput)
    : HostIO AFull ExitCode
    visits [Process, Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match argv {
        Nil ↦ exit_with_message AFull b"run: no command\n" (ExitCode.Failure 125);
        Cons name arguments ↦
          host_bind
            AFull
            (CommandEnd ChildExit)
            ExitCode
            (run_command ChildExit cap (process_environment input) name arguments until_its_end)
            (λend. finished name end)
      }
  }

proc finished
      (name : Bytes) (end : CommandEnd ChildExit)
    : HostIO AFull ExitCode
    visits [Console] =
  match end {
    CommandEnded status ↦ host_pure AFull ExitCode (command_exit_code status);
    CommandNotStarted reason ↦
      exit_with_message
        AFull
        (bytes_concat b"run: " (bytes_concat (not_started_text name reason) b"\n"))
        (ExitCode.Failure (not_started_code reason));
    CommandLost ↦ exit_with_message AFull b"run: lost the command\n" (ExitCode.Failure 125)
  }
```

The environment that is given counts twice. The command gets exactly this one, and
its `PATH` is the one that is searched. So `env PATH=/opt/bin ls` looks for `ls` in
`/opt/bin` only.

A body of its own does more than wait. It can send the child a signal, or watch it
until a deadline, and answer with any type.

## Laws & proofs

Two laws say when a tool that uses `command_exit_code` reports success: only if its
command has ended by itself with 0, and never if a signal has ended it.

```ken
pub proof success_is_zero for command_exit_code
      (code : UInt8)
    : Equal ExitCode (command_exit_code (ChildExit.Exited code)) ExitCode.Success
      → Equal Bool (is_zero code) True =
  success_of_either (is_zero code) code

theorem success_of_either
      (zero : Bool) (code : UInt8)
    : Equal ExitCode (exit_code_of zero code) ExitCode.Success → Equal Bool zero True =
  match zero {
    True ↦ λ_. Proved;
    False ↦ λis_success. is_success
  }

pub proof signal_is_failure for command_exit_code
      (signal : UInt8)
    : Equal ExitCode (command_exit_code (ChildExit.Signaled signal)) ExitCode.Success → Bottom =
  failure_of_either (intToUInt8 (add_int 128 (uint8_to_int signal)))

theorem failure_of_either
      (sum : Option UInt8)
    : Equal ExitCode (exit_code_or_255 sum) ExitCode.Success → Bottom =
  match sum {
    None ↦ λis_success. is_success;
    Some _ ↦ λis_success. is_success
  }
```

The third says that a name with a slash is a path, whatever `PATH` holds. So a user
who gives `./build` never gets another `build`.

```ken
pub proof path_is_itself for command_paths
      (name : Bytes)
      (environment : List (Prod Bytes Bytes))
      (slash : Equal Bool (has_slash (bytes_to_list name)) True)
    : Equal (List Bytes) (command_paths name environment) (Cons Bytes name (Nil Bytes)) =
  only_the_path name (bytes_to_list name) (folders environment) slash

theorem only_the_path
      (name : Bytes) (octets : List UInt8) (searched : List Bytes)
    : Equal Bool (has_slash octets) True
      → Equal (List Bytes) (paths_of name octets searched) (Cons Bytes name (Nil Bytes)) =
  match octets {
    Nil ↦ λslash. absurd slash;
    Cons first rest ↦
      λslash.
        cong
          Bool
          (List Bytes)
          (has_slash (Cons UInt8 first rest))
          True
          (λis_path. path_or_search name is_path searched)
          slash
  }
```

## Design notes

**The command is a child.** The search follows the C library's `execvp`, which
replaces the program with the command. Ken starts a child and waits. So a tool that
hands on the end of its command exits with 128 and the number of a signal, where
`execvp` would let it die of the signal. A shell shows the same number for both, but a
parent that looks at the kind of the end can tell them apart.

**Some of the environment does not arrive.** A child cannot be given a variable with
an empty name, such as `=x`, and a command is then not started, with `Invalid
argument`. An entry without a `=` does not reach the program that would hand it on.

**The search has one place where it starts something.** Each path stands twice in the
list, as a program and as a script, and the second one is passed over unless the
system has just refused the first as no program. A search with a start for each kind
would do the same, and a native program would hold the code of the body twice.

**A refusal is remembered, other failures are not.** If one folder has a `make` that
may not be run and no other folder has one, `Permission denied` tells the user more
than `No such file or directory`.

**A long entry of `PATH` is passed over,** if it has 4,096 octets or more, and that is not
reported. If nothing else was tried, there is no error of the system to report, and
`CommandNotStarted` has none. The C library of GNU does the same, but for one thing: if
another entry follows the long one, it also looks in the working directory. Here only an
empty entry means that directory, because a tool must not run a file of a folder that
`PATH` does not name.

## References

- [Ken's child-process contract](../../../../spec/30-surface/38-ffi-io.md): the plan
  of a child, which has no search for a command.
- [The Open Group, `exec`](https://pubs.opengroup.org/onlinepubs/9799919799/functions/exec.html):
  what `execvp` does with `PATH`, and with a file that is no program.
- [exec(3)](https://man7.org/linux/man-pages/man3/exec.3.html), the Linux man-pages
  project: the same for the C library of GNU, with the default path.
- [Exit
  status](https://www.gnu.org/software/bash/manual/html_node/Exit-Status.html), the
  manual of Bash: the codes 126, 127 and 128 with the number of a signal.

## Trust & derivation

All declarations are transparent checked terms. `run_command` and `until_its_end`
visit `Process`; what `body` does shows in the row of the program that gives it. The
package adds no postulate and no primitive, so its `trusted_base()` delta is empty.
What the system does with a plan is not proved here. The consumers are `examples/env`,
`examples/timeout` and `examples/nice`.
