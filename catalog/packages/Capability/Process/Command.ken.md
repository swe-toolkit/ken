# A command found by its name

`Capability.Process.Command` runs a command as a shell would find it: by a name
such as `ls`, in the folders of `PATH`. The command has the standard streams of
the program. The program waits for its end, and hands on the signals that it
gets meanwhile.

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
last it gives the exit code of the command as its own. A user who stops the tool
means the command, so a signal to the tool has to reach that. These rules are
the same for every such tool, and each has cases that are easy to miss.

## Definition

`run_command` looks for the command, starts it and waits for its end. A signal
of the five that a program can claim goes on to the command.

`run_watched` does the same for a tool that has more to say. It claims
`signals`, and the time is up after `limit` nanoseconds, if there is a limit.
For each signal and at the end of the time it asks `react`, which gets the state
of the tool, `start` at first. The reply has the new state, the signals for the
command in their order, and a time from now. After that the time is up, if it is
not up earlier. So a reply can bring the end of the time nearer, and never put
it off.

```ken
import Capability.Filesystem.Path.Posix (path_slash_byte)

import Capability.Process.Child
  (ChildInherit,
    ChildSignal,
    SignalHangup,
    SignalInterrupt,
    SignalTerminate,
    SignalUser1,
    SignalUser2,
    SpawnPlan,
    signal_child,
    spawn_plan,
    wait_child,
    withChild,
    with_environment,
    with_stderr,
    with_stdin,
    with_stdout)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_clock, host_pure)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.IO (Again, Done, Turn, loop_doublings, repeat_turns)

import Capability.System.Readiness
  (ChildExitedInterest,
    LevelTriggered,
    MemberReady,
    MemberReleased,
    Nonblocking,
    ReadableInterest,
    ReadinessExpired,
    ReadinessOutcome,
    ReadinessReady,
    Signal,
    readiness_register,
    readiness_wait,
    signal_claim_take,
    with_readiness_set,
    with_signal_claim)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError)

import Capability.Time.Monotonic (monotonic_now)

import Core.Classes.LawfulClasses (DecEq_instance_UInt8, bool_or)

import Core.Logic.Transport (cong)

import Data.Collections.Derived (contains, map)

import Data.Numeric.FixedWidth (intToUInt8)

import Data.Text.Lines (split_fields)

-- `CommandEnded` has the answer, and `CommandLost` is a command that ran and could not be
-- waited for. In the two other cases no command was started. For `CommandNotStarted` it was not
-- found or cannot run. For `CommandNotWatched` nobody has looked for it, because the tool could
-- not get ready to wait. Each has the error, if the system has given one.

pub data CommandEnd r =
  CommandEnded r
  | CommandNotStarted (Option IOError)
  | CommandNotWatched (Option IOError)
  | CommandLost

export CommandEnded, CommandNotStarted, CommandNotWatched, CommandLost

pub data CommandNews = SignalCame ChildSignal | TimeIsUp

export SignalCame, TimeIsUp

pub data CommandReply s = MkCommandReply s (List ChildSignal) (Option Int)

export MkCommandReply

pub proc run_command
      (cap : Cap FullAccess)
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
    : HostIO FullAccess (CommandEnd ChildExit)
    visits [FS, Process, Clock] =
  host_bind
    FullAccess
    (CommandEnd (Prod Unit ChildExit))
    (CommandEnd ChildExit)
    (run_watched Unit cap environment name arguments all_signals hand_on MkUnit (None Int))
    (λend. host_pure FullAccess (CommandEnd ChildExit) (without_state end))

pub proc run_watched
      (s : Type)
      (cap : Cap FullAccess)
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
      (signals : List Signal)
      (react : s → CommandNews → CommandReply s)
      (start : s)
      (limit : Option Int)
    : HostIO FullAccess (CommandEnd (Prod s ChildExit))
    visits [FS, Process, Clock] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult ResourceError (CommandEnd (Prod s ChildExit))))
    (CommandEnd (Prod s ChildExit))
    (with_signal_claim
      FullAccess
      ResourceError
      (CommandEnd (Prod s ChildExit))
      signals
      (with_claim s cap environment name arguments react start limit))
    (λanswer.
      host_pure FullAccess (CommandEnd (Prod s ChildExit)) (end_of (Prod s ChildExit) answer))

-- The reply of a tool that only waits.

pub fn hand_on (state : Unit) (news : CommandNews) : CommandReply Unit =
  match news {
    SignalCame signal ↦
      MkCommandReply Unit state (Cons ChildSignal signal (Nil ChildSignal)) (None Int);
    TimeIsUp ↦ MkCommandReply Unit state (Nil ChildSignal) (None Int)
  }

-- All that a program can claim.
const all_signals : List Signal =
  Cons Signal Signal.Hangup
  (Cons Signal Signal.Interrupt
  (Cons Signal Signal.User1
  (Cons Signal Signal.User2
  (Cons Signal Signal.Terminate
  (Nil Signal)))))

fn without_state (end : CommandEnd (Prod Unit ChildExit)) : CommandEnd ChildExit =
  match end {
    CommandEnded answer ↦
      match answer {
        MkProd _ status ↦ CommandEnded ChildExit status
      };
    CommandNotStarted reason ↦ CommandNotStarted ChildExit reason;
    CommandNotWatched reason ↦ CommandNotWatched ChildExit reason;
    CommandLost ↦ CommandLost ChildExit
  }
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
    Cons _ _ ↦
      path_or_search name (contains UInt8 DecEq_instance_UInt8 path_slash_byte octets) folders
  }

fn path_or_search (name : Bytes) (is_path : Bool) (folders : List Bytes) : List Bytes =
  match is_path {
    True ↦ Cons Bytes name (Nil Bytes);
    False ↦ in_each folders name
  }

fn folders (environment : List (Prod Bytes Bytes)) : List Bytes =
  match environment_value b"PATH" environment {
    None ↦ entries b"/bin:/usr/bin";
    Some path ↦ entries path
  }

-- The entries between the colons.
fn entries (path : Bytes) : List Bytes =
  map (List UInt8) Bytes (λentry. list_to_bytes entry) (split_fields 58 (bytes_to_list path))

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
      (cap : Cap FullAccess)
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
      (body : Resource
        ResourceKind.ChildProcess
        → HostIO
        FullAccess
        (ResourceBodyResult Unit r))
      (left : List Start)
      (tried : Tried)
    : HostIO FullAccess (CommandEnd r)
    visits [Process] =
  match left {
    Nil ↦ host_pure FullAccess (CommandEnd r) (CommandNotStarted r (answer_after name tried));
    Cons start rest ↦
      match is_due start tried {
        False ↦ try_each r cap environment name arguments body rest tried;
        True ↦
          host_bind
            FullAccess
            (CommandEnd r)
            (CommandEnd r)
            (try_one r cap (plan_of environment name arguments start) body)
            (λend.
              match end {
                CommandEnded answer ↦ host_pure FullAccess (CommandEnd r) end;
                CommandNotWatched _ ↦ host_pure FullAccess (CommandEnd r) end;
                CommandLost ↦ host_pure FullAccess (CommandEnd r) end;
                CommandNotStarted reason ↦
                  match goes_on reason {
                    False ↦ host_pure FullAccess (CommandEnd r) end;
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
      (cap : Cap FullAccess)
      (plan : SpawnPlan)
      (body : Resource
        ResourceKind.ChildProcess
        → HostIO
        FullAccess
        (ResourceBodyResult Unit r))
    : HostIO FullAccess (CommandEnd r)
    visits [Process] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult Unit r))
    (CommandEnd r)
    (withChild FullAccess Unit r cap plan body)
    (λspawned.
      host_pure
        FullAccess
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

### The watch

The signals are claimed first, and the command starts last. A signal before the
claim ends the tool, and then there is no command. From the claim on a signal
waits, and goes to the command as soon as that runs. The system gives the
command none of the blocks that the claim has made, so no signal is held back
from it.

```ken
proc with_claim
      (s : Type)
      (cap : Cap FullAccess)
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
      (react : s → CommandNews → CommandReply s)
      (start : s)
      (limit : Option Int)
      (claim : Resource ResourceKind.SignalClaim)
    : HostIO FullAccess (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
    visits [FS, Process, Clock] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult ResourceError (CommandEnd (Prod s ChildExit))))
    (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
    (with_readiness_set
      FullAccess
      ResourceError
      (CommandEnd (Prod s ChildExit))
      (with_set s cap environment name arguments react start limit claim))
    (λanswer.
      host_pure
        FullAccess
        (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
        (ResourceBodyOk
          ResourceError
          (CommandEnd (Prod s ChildExit))
          (end_of (Prod s ChildExit) answer)))

proc with_set
      (s : Type)
      (cap : Cap FullAccess)
      (environment : List (Prod Bytes Bytes))
      (name : Bytes)
      (arguments : List Bytes)
      (react : s → CommandNews → CommandReply s)
      (start : s)
      (limit : Option Int)
      (claim : Resource ResourceKind.SignalClaim)
      (set : Resource ResourceKind.ReadinessSet)
    : HostIO FullAccess (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
    visits [FS, Process, Clock] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
    (readiness_register
      FullAccess
      set
      ResourceKind.SignalClaim
      claim
      ReadableInterest
      LevelTriggered
      claim_tag)
    (λregistered.
      match registered {
        Err failure ↦
          host_pure
            FullAccess
            (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
            (ResourceBodyErr ResourceError (CommandEnd (Prod s ChildExit)) failure);
        Ok _ ↦
          host_bind
            FullAccess
            (CommandEnd (Prod s ChildExit))
            (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
            (try_each
              (Prod s ChildExit)
              cap
              environment
              name
              arguments
              (watch_child s react start limit claim set)
              (starts (command_paths name environment))
              nothing_tried)
            (λend.
              host_pure
                FullAccess
                (ResourceBodyResult ResourceError (CommandEnd (Prod s ChildExit)))
                (ResourceBodyOk ResourceError (CommandEnd (Prod s ChildExit)) end))
      })

-- A failure before the search. A claim or a set that cannot be closed leaves the end unknown.
fn end_of
      (r : Type)
      (answer : Result ResourceError (ResourceBracketResult ResourceError (CommandEnd r)))
    : CommandEnd r =
  match answer {
    Err failure ↦ CommandNotWatched r (resource_io_error failure);
    Ok bracket ↦
      match bracket {
        ResourceBracketOk end ↦ end;
        ResourceBracketBodyError failure ↦ CommandNotWatched r (resource_io_error failure);
        ResourceBracketBodyAndReleaseError failure _ ↦
          CommandNotWatched r (resource_io_error failure);
        ResourceBracketReleaseError _ ↦ CommandLost r
      }
  }

-- Of the members that are ready, the set names the one with the lowest number first. So a
-- command that has ended comes before a signal.
const child_tag : UInt16 = 0

const claim_tag : UInt16 = 1
```

The watch goes round once for each signal, and once when the time is up. An
ended command comes first, then the time, then a signal. The set names a signal
that waits even if the time is up, so the clock is read before a signal is
taken. Otherwise signals without a pause would put the limit off. After a
failure the command is lost, because a watch that goes on without its set or its
claim would miss something. An interrupted wait is no such failure: it is begun
again, with the same reading of the clock at which the time is up.

The bound of 2^54 rounds is out of reach. A native program that got a signal
every microsecond would come to it after 570 years.

```ken
-- The state of the tool, and the reading of the clock at which the time is up.
data Watch s = MkWatch s (Option Int)

proc watch_child
      (s : Type)
      (react : s → CommandNews → CommandReply s)
      (start : s)
      (limit : Option Int)
      (claim : Resource ResourceKind.SignalClaim)
      (set : Resource ResourceKind.ReadinessSet)
      (child : Resource ResourceKind.ChildProcess)
    : HostIO FullAccess (ResourceBodyResult Unit (Prod s ChildExit))
    visits [FS, Process, Clock] =
  host_bind
    FullAccess
    (Result ResourceError Unit)
    (ResourceBodyResult Unit (Prod s ChildExit))
    (readiness_register
      FullAccess
      set
      ResourceKind.ChildProcess
      child
      ChildExitedInterest
      LevelTriggered
      child_tag)
    (λregistered.
      match registered {
        Err _ ↦
          host_pure
            FullAccess
            (ResourceBodyResult Unit (Prod s ChildExit))
            (ResourceBodyErr Unit (Prod s ChildExit) MkUnit);
        Ok _ ↦
          host_bind
            FullAccess
            Int
            (ResourceBodyResult Unit (Prod s ChildExit))
            clock_reading
            (λnow.
              host_bind
                FullAccess
                (Turn (Watch s) (Option (Prod s ChildExit)))
                (ResourceBodyResult Unit (Prod s ChildExit))
                (repeat_turns
                  FullAccess
                  (Watch s)
                  (Option (Prod s ChildExit))
                  (watch_once s react claim set child)
                  loop_doublings
                  (MkWatch s start (nearer (None Int) now limit)))
                (λturn.
                  host_pure
                    FullAccess
                    (ResourceBodyResult Unit (Prod s ChildExit))
                    (match turn {
                      Again _ ↦ ResourceBodyErr Unit (Prod s ChildExit) MkUnit;
                      Done answer ↦
                        match answer {
                          None ↦ ResourceBodyErr Unit (Prod s ChildExit) MkUnit;
                          Some end ↦ ResourceBodyOk Unit (Prod s ChildExit) end
                        }
                    })))
      })

proc watch_once
      (s : Type)
      (react : s → CommandNews → CommandReply s)
      (claim : Resource ResourceKind.SignalClaim)
      (set : Resource ResourceKind.ReadinessSet)
      (child : Resource ResourceKind.ChildProcess)
      (watch : Watch s)
    : HostIO FullAccess (Turn (Watch s) (Option (Prod s ChildExit)))
    visits [FS, Process, Clock] =
  match watch {
    MkWatch state up_at ↦
      host_bind
        FullAccess
        (Result ResourceError ReadinessOutcome)
        (Turn (Watch s) (Option (Prod s ChildExit)))
        (readiness_wait FullAccess set (deadline_of up_at))
        (λanswer.
          match seen_in answer {
            WaitFailed ↦ watch_ends s (None (Prod s ChildExit));
            CommandIsOver ↦
              host_bind
                FullAccess
                (Result ResourceError ChildExit)
                (Turn (Watch s) (Option (Prod s ChildExit)))
                (wait_child FullAccess child)
                (λended. watch_ends s (with_state s state ended));
            CommandRuns ↦
              host_bind
                FullAccess
                Int
                (Turn (Watch s) (Option (Prod s ChildExit)))
                clock_reading
                (λnow.
                  host_bind
                    FullAccess
                    (Result ResourceError (Option CommandNews))
                    (Turn (Watch s) (Option (Prod s ChildExit)))
                    (next_news claim (is_up up_at now))
                    (λnews.
                      match news {
                        Err _ ↦ watch_ends s (None (Prod s ChildExit));
                        Ok some ↦
                          match some {
                            None ↦ watch_goes_on s watch;
                            Some event ↦ reply_to s child up_at now event (react state event)
                          }
                      }))
          })
  }

fn watch_ends
      (s : Type) (answer : Option (Prod s ChildExit))
    : HostIO FullAccess (Turn (Watch s) (Option (Prod s ChildExit))) =
  host_pure
    FullAccess
    (Turn (Watch s) (Option (Prod s ChildExit)))
    (Done (Watch s) (Option (Prod s ChildExit)) answer)

fn watch_goes_on
      (s : Type) (watch : Watch s)
    : HostIO FullAccess (Turn (Watch s) (Option (Prod s ChildExit))) =
  host_pure
    FullAccess
    (Turn (Watch s) (Option (Prod s ChildExit)))
    (Again (Watch s) (Option (Prod s ChildExit)) watch)

fn with_state
      (s : Type) (state : s) (ended : Result ResourceError ChildExit)
    : Option (Prod s ChildExit) =
  match ended {
    Err _ ↦ None (Prod s ChildExit);
    Ok status ↦ Some (Prod s ChildExit) (MkProd s ChildExit state status)
  }

data Seen = WaitFailed | CommandIsOver | CommandRuns

-- A program that is stopped and then goes on, as after Ctrl-Z and `fg`, has its wait
-- interrupted. Nothing has ended by that, and the watch goes round once more.
fn seen_in (answer : Result ResourceError ReadinessOutcome) : Seen =
  match answer {
    Err (ResourceError.ResourceHostIO IOError.Interrupted) ↦ CommandRuns;
    Err _ ↦ WaitFailed;
    Ok outcome ↦
      match outcome {
        ReadinessExpired ↦ CommandRuns;
        ReadinessReady first _ ↦
          match first {
            MemberReleased _ ↦ WaitFailed;
            MemberReady tag _ ↦
              match eq_int (uint16_to_int tag) (uint16_to_int child_tag) {
                True ↦ CommandIsOver;
                False ↦ CommandRuns
              }
          }
      }
  }

-- `None` is a wait that ended for nothing.
proc next_news
      (claim : Resource ResourceKind.SignalClaim) (time_is_up : Bool)
    : HostIO FullAccess (Result ResourceError (Option CommandNews))
    visits [FS] =
  match time_is_up {
    True ↦
      host_pure
        FullAccess
        (Result ResourceError (Option CommandNews))
        (Ok ResourceError (Option CommandNews) (Some CommandNews TimeIsUp));
    False ↦
      host_bind
        FullAccess
        (Result ResourceError (Nonblocking Signal))
        (Result ResourceError (Option CommandNews))
        (signal_claim_take FullAccess claim)
        (λtaken.
          host_pure
            FullAccess
            (Result ResourceError (Option CommandNews))
            (match taken {
              Err failure ↦ Err ResourceError (Option CommandNews) failure;
              Ok some ↦
                match some {
                  Nonblocking.WouldBlock ↦
                    Ok ResourceError (Option CommandNews) (None CommandNews);
                  Nonblocking.Completed signal ↦
                    Ok
                      ResourceError
                      (Option CommandNews)
                      (Some CommandNews (SignalCame (for_the_child signal)))
                }
            }))
  }

fn for_the_child (signal : Signal) : ChildSignal =
  match signal {
    Signal.Hangup ↦ SignalHangup;
    Signal.Interrupt ↦ SignalInterrupt;
    Signal.User1 ↦ SignalUser1;
    Signal.User2 ↦ SignalUser2;
    Signal.Terminate ↦ SignalTerminate
  }

proc reply_to
      (s : Type)
      (child : Resource ResourceKind.ChildProcess)
      (up_at : Option Int)
      (now : Int)
      (news : CommandNews)
      (reply : CommandReply s)
    : HostIO FullAccess (Turn (Watch s) (Option (Prod s ChildExit)))
    visits [Process] =
  match reply {
    MkCommandReply state signals more ↦
      host_bind
        FullAccess
        Unit
        (Turn (Watch s) (Option (Prod s ChildExit)))
        (send_each child signals)
        (λ_. watch_goes_on s (MkWatch s state (nearer (left_after news up_at) now more)))
  }

-- A signal that cannot be sent is not reported. The command may have ended just now, and the
-- wait tells how.
proc send_each
      (child : Resource ResourceKind.ChildProcess) (signals : List ChildSignal)
    : HostIO FullAccess Unit
    visits [Process] =
  match signals {
    Nil ↦ host_pure FullAccess Unit MkUnit;
    Cons signal rest ↦
      host_bind
        FullAccess
        (Result ResourceError Unit)
        Unit
        (signal_child FullAccess child signal)
        (λ_. send_each child rest)
  }
```

The clock counts nanoseconds. A wait takes no deadline from 2^64 on, about 584
years after the start of the clock, so a later one becomes the last that it
takes.

```ken
proc clock_reading : HostIO FullAccess Int visits [Clock] =
  host_bind
    FullAccess
    MonotonicInstant
    Int
    (host_clock FullAccess MonotonicInstant monotonic_now)
    (λnow.
      match now {
        MonotonicInstant.MkMonotonicInstant reading ↦ host_pure FullAccess Int reading
      })

fn is_up (up_at : Option Int) (now : Int) : Bool =
  match up_at {
    None ↦ False;
    Some reading ↦ leq_int reading now
  }

fn left_after (news : CommandNews) (up_at : Option Int) : Option Int =
  match news {
    SignalCame _ ↦ up_at;
    TimeIsUp ↦ None Int
  }

fn nearer (up_at : Option Int) (now : Int) (more : Option Int) : Option Int =
  match more {
    None ↦ up_at;
    Some span ↦
      match up_at {
        None ↦ Some Int (add_int now span);
        Some reading ↦ Some Int (earlier reading (add_int now span))
      }
  }

fn earlier (one : Int) (other : Int) : Int =
  match leq_int one other {
    True ↦ one;
    False ↦ other
  }

fn deadline_of (up_at : Option Int) : Deadline =
  Deadline.MkDeadline
    (MonotonicInstant.MkMonotonicInstant
      (match up_at {
        None ↦ last_reading;
        Some reading ↦ earlier reading last_reading
      }))

const last_reading : Int = 18446744073709551615
```

## Using it

This tool runs its arguments as a command. It ends as the command does, and says so
if there is no such command.

```ken example
import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (exit_with_message)

proc run_arguments
      (cap : Cap FullAccess) (input : ProcessInput)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Clock, Console] =
  match input {
    MkProcessInput argv _ _ ↦
      match argv {
        Nil ↦ exit_with_message FullAccess b"run: no command\n" (ExitCode.Failure 125);
        Cons name arguments ↦
          host_bind
            FullAccess
            (CommandEnd ChildExit)
            ExitCode
            (run_command cap (process_environment input) name arguments)
            (λend. finished name end)
      }
  }

proc finished
      (name : Bytes) (end : CommandEnd ChildExit)
    : HostIO FullAccess ExitCode
    visits [Console] =
  match end {
    CommandEnded status ↦ host_pure FullAccess ExitCode (command_exit_code status);
    CommandNotStarted reason ↦
      exit_with_message
        FullAccess
        (bytes_concat b"run: " (bytes_concat (not_started_text name reason) b"\n"))
        (ExitCode.Failure (not_started_code reason));
    CommandNotWatched reason ↦
      exit_with_message
        FullAccess
        (bytes_concat
          b"run: cannot wait for "
          (bytes_concat (not_started_text name reason) b"\n"))
        (ExitCode.Failure 125);
    CommandLost ↦ exit_with_message FullAccess b"run: lost the command\n" (ExitCode.Failure 125)
  }
```

The environment that is given counts twice. The command gets exactly this one, and
its `PATH` is the one that is searched. So `env PATH=/opt/bin ls` looks for `ls` in
`/opt/bin` only.

With `run_watched` a tool says itself what comes of a signal. This rule asks the
command to end at the first signal, whichever it is, and stops it five seconds
later. The state says whether a signal has come. At the end the tool gets the
state with the exit of the command.

```ken example
import Capability.Process.Child (SignalKill)

fn ends_soon (asked : Bool) (news : CommandNews) : CommandReply Bool =
  match news {
    TimeIsUp ↦
      MkCommandReply Bool asked (Cons ChildSignal SignalKill (Nil ChildSignal)) (None Int);
    SignalCame _ ↦
      MkCommandReply
        Bool
        True
        (match asked {
          True ↦ Nil ChildSignal;
          False ↦ Cons ChildSignal SignalTerminate (Nil ChildSignal)
        })
        (Some Int 5000000000)
  }
```

A second signal gives five seconds from then, and the end of the first five
stays.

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

The third says that `run_command` answers a signal with that signal, and with
nothing else. It sets no time, so it never stops a command.

```ken
pub proof same_signal for hand_on
      (state : Unit) (signal : ChildSignal)
    : Equal
        (CommandReply Unit)
        (hand_on state (SignalCame signal))
        (MkCommandReply Unit state (Cons ChildSignal signal (Nil ChildSignal)) (None Int)) =
  Refl
```

The fourth says that a name with a slash is a path, whatever `PATH` holds. So a
user who gives `./build` never gets another `build`.

```ken
pub proof path_is_itself for command_paths
      (name : Bytes)
      (environment : List (Prod Bytes Bytes))
      (slash : Equal
        Bool
        (contains UInt8 DecEq_instance_UInt8 path_slash_byte (bytes_to_list name))
        True)
    : Equal (List Bytes) (command_paths name environment) (Cons Bytes name (Nil Bytes)) =
  only_the_path name (bytes_to_list name) (folders environment) slash

theorem only_the_path
      (name : Bytes) (octets : List UInt8) (searched : List Bytes)
    : Equal Bool (contains UInt8 DecEq_instance_UInt8 path_slash_byte octets) True
      → Equal (List Bytes) (paths_of name octets searched) (Cons Bytes name (Nil Bytes)) =
  match octets {
    Nil ↦ λslash. absurd slash;
    Cons first rest ↦
      λslash.
        cong
          Bool
          (List Bytes)
          (contains UInt8 DecEq_instance_UInt8 path_slash_byte (Cons UInt8 first rest))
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

**A signal is handed on, not shared.** With `execvp` there is one program, and
it gets every signal. Here there are two, which leaves some differences:

- **Only five signals can be claimed:** HUP, INT, USR1, USR2 and TERM. Any other
  one that ends a program, such as QUIT, ends the tool, and the command goes on.
- **A signal to the whole group,** as from a terminal, reaches the command
  itself and comes from the tool once more. A claim does not say who has sent a
  signal, so the tool cannot tell.
- **After the end of the command** a signal is dropped while the claim is still
  open, and the tool ends with the code of the command. In the short time from
  then to the end of the tool, a signal can end the tool.
- **A signal that the caller ignores** is still ignored by the command. But the
  claim sees it, and one that the caller has blocked, so `react` gets both.
- **Only the standard streams go on.** Another open descriptor of the tool does
  not reach the command.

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

All declarations are transparent checked terms. `run_command` and `run_watched`
visit `Process` for the command, `FS` for the claim and the set, and `Clock` for
the limit. The package adds no postulate and no primitive, so its
`trusted_base()` delta is empty. What the system does with a plan or a signal is
not proved here. The consumers are `examples/env`, `examples/timeout` and
`examples/nice`.
