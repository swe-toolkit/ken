# `timeout`: run a command with a time limit

`timeout [-s SIGNAL] [-k DURATION] [--preserve-status] DURATION COMMAND
[ARG]...` runs COMMAND with its ARGs and sends it SIGNAL, TERM by default,
if it is still running after DURATION. It writes the stderr and exits with
the status GNU `timeout` 9.7 does with `LC_ALL=C`. Run it with:

```sh
ken run examples/timeout/timeout.ken.md -- [OPTION]... DURATION COMMAND [ARG]...
```

A DURATION is a decimal number with an optional `s`, `m`, `h` or `d`
suffix, as `sleep` reads it: `0.2`, `5`, `1.5m`. A DURATION of 0 sets no
limit. If COMMAND ends in time, `timeout` exits with its status. If the
limit passes first, `timeout` signals COMMAND, waits for it to end, and
exits 124. With `-k K` it waits at most K more after the signal, then sends
KILL. With `--preserve-status` it exits with COMMAND's own status even when
the limit passed. A COMMAND ended by KILL after the limit exits 137.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Operands and durations](#operands-and-durations)
4. [Signals](#signals)
5. [Running COMMAND](#running-command)
6. [The deadline](#the-deadline)
7. [Exit status](#exit-status)
8. [Messages](#messages)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU timeout](#divergences-from-gnu-timeout)
11. [Authoring findings](#authoring-findings)

## The entry point

Running a child needs `program capabilities Process`, and the Process
grant needs the full filesystem grant beside it
(`spec/30-surface/38-ffi-io.md` section 1.11.2). The child runs outside
Ken's capability confinement; the declaration acknowledges that. The
readiness set that watches the child visits `FS`, and the deadline reads
the monotonic clock, which visits `Clock`. The tool runs in the
interpreter and makes no native parity claim.

`main` reads the options, then the two operands it needs, then checks that
the signal is one the tool can send. Any refusal ends the run with exit
125 before COMMAND is started.

```ken
program capabilities FS AFull, Process

import Capability.Console.Text (write)

import Capability.Process.Child
  (ChildInherit,
    ChildSignal,
    SignalHangup,
    SignalInterrupt,
    SignalQuit,
    SignalKill,
    SignalUser1,
    SignalUser2,
    SignalTerminate,
    SpawnPlan,
    signal_child,
    spawn_plan,
    wait_child,
    withChild,
    with_environment,
    with_stderr,
    with_stdin,
    with_stdout)

import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_pure)

import Capability.Process.Signal (parse_signal)

import Capability.System.Readiness
  (ChildExitedInterest,
    LevelTriggered,
    ReadinessOutcome,
    ReadinessExpired,
    ReadinessReady,
    readiness_register,
    readiness_wait,
    with_readiness_set)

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

import Core.Classes.LawfulClasses (bytes_deceq_eq)

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.FixedWidth (intToUInt8)

import Data.Text.OperandQuote (quote_operand_list)

import Data.Time.DurationText (DecimalSeconds, MkDecimalSeconds, parse_duration)

const Env : Type = List (Prod Bytes Bytes)

const Child : Type = Resource ResourceKind.ChildProcess

const Set : Type = Resource ResourceKind.ReadinessSet

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Process, Clock, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match options default_options argv {
            Refused problem ↦ say problem (125 : UInt8);
            Parsed found operands ↦
              match operands {
                Nil ↦ say try_line (125 : UInt8);
                Cons duration rest ↦
                  match rest {
                    Nil ↦ say try_line (125 : UInt8);
                    Cons command arguments ↦
                      match parse_duration (bytes_to_list duration) {
                        None ↦ say (invalid_interval duration) (125 : UInt8);
                        Some limit ↦
                          match found {
                            MkOptions number operand kill preserve ↦
                              match child_signal number {
                                None ↦ say (unsupported operand) (125 : UInt8);
                                Some signal ↦
                                  try_candidates
                                    cap
                                    (process_environment input)
                                    (MkLimits (nanoseconds limit) signal kill preserve)
                                    command
                                    (Cons Bytes command arguments)
                                    (candidates command (process_environment input))
                                    False
                                    False
                              }
                          }
                      }
                  }
              }
          }
      }
  }
```

## Options

The options are `-s SIGNAL`, `-k DURATION` and `--preserve-status`, and
they come before DURATION, as GNU reads them: the first argument that is
not an option is DURATION, and every argument after it belongs to COMMAND.
`--` ends the options. A short option takes its value from the rest of the
argument, as in `-sKILL`, or else from the next argument. A later `-s` or
`-k` replaces an earlier one. `--preserve-status` may be shortened to any
prefix, such as `--pre`.

Each option is checked as it is read, so the first bad option is the one
reported: a SIGNAL that names no signal, a `-k` DURATION outside the
grammar, a short option the tool does not know, a long option other than
`--preserve-status`, or an option with no value after it. Each refusal is
GNU's line, then the `Try` line.

```ken
-- The signal's number and operand as given, the `-k` grace in nanoseconds
-- (0 for none) and whether `--preserve-status` was given.
data Options = MkOptions Int Bytes Int Bool

const default_options : Options = MkOptions (15 : Int) (t "TERM") (0 : Int) False

data Parse = Parsed Options (List Bytes) | Refused Bytes

data Argument =
  NotOption
  | EndOfOptions
  | LongOption (List UInt8)
  | ShortOption UInt8 (List UInt8)

data Update = Updated Options | Bad Bytes

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ NotOption;
    Cons dash rest ↦
      match is_byte dash (45 : Int) {
        False ↦ NotOption;
        True ↦
          match rest {
            Nil ↦ NotOption;
            Cons second more ↦
              match is_byte second (45 : Int) {
                False ↦ ShortOption second more;
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption more
                  }
              }
          }
      }
  }

fn options (found : Options) (args : List Bytes) : Parse =
  match args {
    Nil ↦ Parsed found (Nil Bytes);
    Cons argument rest ↦
      match argument_kind argument {
        NotOption ↦ Parsed found args;
        EndOfOptions ↦ Parsed found rest;
        LongOption name ↦
          match is_prefix name (bytes_to_list (t "preserve-status")) {
            True ↦ options (preserving found) rest;
            False ↦
              Refused
                (with_try
                  (bytes_concat
                    (t "timeout: unrecognized option '")
                    (bytes_concat argument (t "'\n"))))
          };
        ShortOption letter attached ↦
          match known letter {
            False ↦
              Refused
                (with_try
                  (bytes_concat
                    (t "timeout: invalid option -- '")
                    (bytes_concat (one_byte letter) (t "'\n"))));
            True ↦
              match attached {
                Cons _ _ ↦
                  match valued found letter (list_to_bytes attached) {
                    Bad problem ↦ Refused problem;
                    Updated next ↦ options next rest
                  };
                Nil ↦
                  match rest {
                    Nil ↦ Refused (missing_value letter);
                    Cons value more ↦
                      match valued found letter value {
                        Bad problem ↦ Refused problem;
                        Updated next ↦ options next more
                      }
                  }
              }
          }
      }
  }

-- `s` and `k`, the two short options; each takes a value.
fn known (letter : UInt8) : Bool =
  match is_byte letter (115 : Int) {
    True ↦ True;
    False ↦ is_byte letter (107 : Int)
  }

-- The options after `-s VALUE` or, for any other known letter, `-k VALUE`.
fn valued (found : Options) (letter : UInt8) (value : Bytes) : Update =
  match is_byte letter (115 : Int) {
    True ↦ signal_option found value;
    False ↦ kill_option found value
  }

fn signal_option (found : Options) (value : Bytes) : Update =
  match parse_signal (bytes_to_list value) {
    None ↦
      Bad
        (with_try
          (bytes_concat
            (t "timeout: ")
            (bytes_concat (quoted value) (t ": invalid signal\n"))));
    Some number ↦
      match found {
        MkOptions _ _ kill preserve ↦ Updated (MkOptions (nat_int number) value kill preserve)
      }
  }

fn kill_option (found : Options) (value : Bytes) : Update =
  match parse_duration (bytes_to_list value) {
    None ↦ Bad (invalid_interval value);
    Some grace ↦
      match found {
        MkOptions number operand _ preserve ↦
          Updated (MkOptions number operand (nanoseconds grace) preserve)
      }
  }

fn preserving (found : Options) : Options =
  match found {
    MkOptions number operand kill _ ↦ MkOptions number operand kill True
  }

-- Whether `xs` is a prefix of `ys`.
fn is_prefix (xs : List UInt8) (ys : List UInt8) : Bool =
  match xs {
    Nil ↦ True;
    Cons x more ↦
      match ys {
        Nil ↦ False;
        Cons y rest ↦
          match eq_int (uint8_to_int x) (uint8_to_int y) {
            True ↦ is_prefix more rest;
            False ↦ False
          }
      }
  }

fn nat_int (n : Nat) : Int =
  match n {
    Zero ↦ (0 : Int);
    Suc smaller ↦ add_int (1 : Int) (nat_int smaller)
  }
```

## Operands and durations

After the options come DURATION and COMMAND. With fewer than two operands
the tool prints only the `Try` line, as GNU does. DURATION and the `-k`
value go to `parse_duration` from `Data.Time.DurationText` as raw bytes,
which returns the exact value `MkDecimalSeconds c k`, `c / 10^k` seconds,
or `None` for an operand outside the grammar.

The clock counts nanoseconds, so `c / 10^k` seconds is `c × 10^(9−k)`
nanoseconds when `k ≤ 9`, and otherwise `c / 10^(k−9)` rounded up, so the
limit never passes early. This is the conversion `examples/sleep` makes.

```ken
fn nanoseconds (total : DecimalSeconds) : Int =
  match total {
    MkDecimalSeconds c k ↦ in_nanoseconds c k nine_places
  }

fn in_nanoseconds (c : Int) (k : Nat) (places : Nat) : Int =
  match k {
    Zero ↦ mul_int c (power_of_ten places);
    Suc fewer_k ↦
      match places {
        Zero ↦ divide_rounding_up c (power_of_ten k);
        Suc fewer_places ↦ in_nanoseconds c fewer_k fewer_places
      }
  }

fn power_of_ten (k : Nat) : Int =
  match k {
    Zero ↦ (1 : Int);
    Suc fewer ↦ mul_int (10 : Int) (power_of_ten fewer)
  }

-- For c ≥ 0 and d > 0.
fn divide_rounding_up (c : Int) (d : Int) : Int = div_int (sub_int (add_int c d) (1 : Int)) d

-- Nine nested `Suc`: a `(9 : Nat)` literal is refused (see the authoring
-- findings of examples/sleep).
const nine_places : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))
```

## Signals

SIGNAL goes to `parse_signal` from `Capability.Process.Signal`, which reads
a name with or without `SIG`, in any case, or a number, and returns the
signal's number. An operand it refuses is an invalid signal. The tool can
send only the seven signals of `ChildSignal`: HUP, INT, QUIT, KILL, USR1,
USR2 and TERM, numbers 1, 2, 3, 9, 10, 12 and 15. Any other number that
`parse_signal` returns, such as 34 for `RTMIN`, is refused after the
operands are read, with `timeout: 'OPERAND': unsupported signal` and exit
125 (deviation D1).

```ken
fn child_signal (number : Int) : Option ChildSignal =
  match eq_int number (1 : Int) {
    True ↦ Some ChildSignal SignalHangup;
    False ↦
      match eq_int number (2 : Int) {
        True ↦ Some ChildSignal SignalInterrupt;
        False ↦
          match eq_int number (3 : Int) {
            True ↦ Some ChildSignal SignalQuit;
            False ↦
              match eq_int number (9 : Int) {
                True ↦ Some ChildSignal SignalKill;
                False ↦
                  match eq_int number (10 : Int) {
                    True ↦ Some ChildSignal SignalUser1;
                    False ↦
                      match eq_int number (12 : Int) {
                        True ↦ Some ChildSignal SignalUser2;
                        False ↦
                          match eq_int number (15 : Int) {
                            True ↦ Some ChildSignal SignalTerminate;
                            False ↦ None ChildSignal
                          }
                      }
                  }
              }
          }
      }
  }
```

## Running COMMAND

The spawn plan has no PATH search, and the child's environment is exactly
the plan's (section 1.11.1), so the tool searches itself, as the C
library's `execvp` does and as `examples/env` does. A COMMAND with a slash
is the one path tried. A COMMAND without one is tried in each directory of
`PATH`, in order, or of `/bin:/usr/bin` when there is no `PATH`; an empty
directory entry means the working directory. An empty COMMAND names no
file. A path that does not exist, or one with a prefix that is not a
directory, moves on to the next; a path refused for permission also moves
on, and is remembered. If no path spawns, the error is `Permission denied`
with exit 126 when one was refused. Otherwise it is the last path's error:
`Not a directory` with exit 126, or `No such file or directory` with exit
127. Any other spawn error stops the search with exit 126.

The child gets COMMAND as given as its `argv[0]`, the ARGs after it,
`timeout`'s environment, and its standard input, output and error.

```ken
-- The limit and the `-k` grace in nanoseconds (0 for none), the signal,
-- and whether `--preserve-status` was given.
data Limits = MkLimits Int ChildSignal Int Bool

-- Whether the limit passed, and how the child ended.
data Settled = MkSettled Bool ChildExit

const Body : Type = ResourceBodyResult Unit Settled

data Attempt = Spawned Settled | NotThere | NotADirectory | Denied | Failed Bytes | Lost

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

proc try_candidates
      (cap : Cap AFull)
      (env : Env)
      (limits : Limits)
      (name : Bytes)
      (argv : List Bytes)
      (paths : List Bytes)
      (denied : Bool)
      (not_directory : Bool)
    : HostIO AFull ExitCode
    visits [FS, Process, Clock, Console] =
  match paths {
    Nil ↦
      match denied {
        True ↦ say (cannot_run name (t "Permission denied")) (126 : UInt8);
        False ↦
          match not_directory {
            True ↦ say (cannot_run name (t "Not a directory")) (126 : UInt8);
            False ↦ say (cannot_run name (t "No such file or directory")) (127 : UInt8)
          }
      };
    Cons path rest ↦
      host_bind
        AFull
        Attempt
        ExitCode
        (attempt cap env limits path argv)
        (λtried.
          match tried {
            Spawned settled ↦ host_pure AFull ExitCode (settled_exit limits settled);
            NotThere ↦ try_candidates cap env limits name argv rest denied False;
            NotADirectory ↦ try_candidates cap env limits name argv rest denied True;
            Denied ↦ try_candidates cap env limits name argv rest True not_directory;
            Failed reason ↦ say (cannot_run name reason) (126 : UInt8);
            Lost ↦
              say
                (bytes_concat
                  (t "timeout: cannot wait for ")
                  (bytes_concat (quoted name) (t "\n")))
                (125 : UInt8)
          })
  }

proc attempt
      (cap : Cap AFull) (env : Env) (limits : Limits) (path : Bytes) (argv : List Bytes)
    : HostIO AFull Attempt
    visits [FS, Process, Clock] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult Unit Settled))
    Attempt
    (withChild AFull Unit Settled cap (plan env path argv) (supervised limits))
    (λspawned.
      host_pure
        AFull
        Attempt
        (match spawned {
          Err failure ↦ spawn_failure failure;
          Ok bracket ↦
            match bracket {
              ResourceBracketOk settled ↦ Spawned settled;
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
```

## The deadline

This is the Architect's settled flow. Inside the child's bracket, the tool
opens a readiness set, registers the child with `ChildExitedInterest`,
level-triggered, under tag 0, and waits until the monotonic clock reads
the start plus DURATION:

- **`ReadinessReady`**: the child ended in time. `wait_child` collects its
  status.
- **`ReadinessExpired`**: the limit passed. The tool sends SIGNAL with
  `signal_child`. Under `-k K` it waits again, until K after the signal,
  and sends KILL if that wait expires too. Then `wait_child` collects the
  status.

A DURATION of 0 sets no limit, and the tool calls `wait_child` at once;
the same holds for a `-k` of 0. `readiness_wait` refuses a deadline at or
past 2^64 nanoseconds on the clock, so a later deadline is clamped to
2^64 − 1, about 584 years after the clock's baseline. A failed signal is
not reported: the child may have ended between the expiry and the signal,
and `wait_child` reports how it did end.

```ken
proc supervised
      (limits : Limits) (child : Child)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  match limits {
    MkLimits duration signal kill _ ↦
      match eq_int duration (0 : Int) {
        True ↦ waited child False;
        False ↦
          host_bind
            AFull
            (Result ResourceError (ResourceBracketResult Unit Settled))
            Body
            (with_readiness_set AFull Unit Settled (watched duration signal kill child))
            (λwatch.
              match watch {
                Ok (ResourceBracketOk settled) ↦
                  host_pure AFull Body (ResourceBodyOk Unit Settled settled);
                Ok (ResourceBracketBodyError _) ↦ lost;
                Ok (ResourceBracketReleaseError _) ↦ lost;
                Ok (ResourceBracketBodyAndReleaseError _ _) ↦ lost;
                Err _ ↦ lost
              })
      }
  }

proc watched
      (duration : Int) (signal : ChildSignal) (kill : Int) (child : Child) (set : Set)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  host_bind
    AFull
    (Result ResourceError Unit)
    Body
    (readiness_register
      AFull
      set
      ResourceKind.ChildProcess
      child
      ChildExitedInterest
      LevelTriggered
      (0 : UInt16))
    (λregistered.
      match registered {
        Err _ ↦ lost;
        Ok _ ↦
          host_bind
            AFull
            (Result ResourceError ReadinessOutcome)
            Body
            (wait_for set duration)
            (λfirst.
              match first {
                Err _ ↦ lost;
                Ok (ReadinessReady _ _) ↦ waited child False;
                Ok ReadinessExpired ↦ signalled signal kill child set
              })
      })

proc signalled
      (signal : ChildSignal) (kill : Int) (child : Child) (set : Set)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  host_bind
    AFull
    (Result ResourceError Unit)
    Body
    (signal_child AFull child signal)
    (λ_.
      match eq_int kill (0 : Int) {
        True ↦ waited child True;
        False ↦
          host_bind
            AFull
            (Result ResourceError ReadinessOutcome)
            Body
            (wait_for set kill)
            (λsecond.
              match second {
                Err _ ↦ lost;
                Ok (ReadinessReady _ _) ↦ waited child True;
                Ok ReadinessExpired ↦
                  host_bind
                    AFull
                    (Result ResourceError Unit)
                    Body
                    (signal_child AFull child SignalKill)
                    (λ_. waited child True)
              })
      })

-- Waits on the set until `span` nanoseconds after now.
proc wait_for
      (set : Set) (span : Int)
    : HostIO AFull (Result ResourceError ReadinessOutcome)
    visits [FS, Clock] =
  host_bind
    AFull
    MonotonicInstant
    (Result ResourceError ReadinessOutcome)
    (host_clock AFull MonotonicInstant monotonic_now)
    (λnow.
      match now {
        MonotonicInstant.MkMonotonicInstant reading ↦
          readiness_wait
            AFull
            set
            (Deadline.MkDeadline
              (MonotonicInstant.MkMonotonicInstant (clamped (add_int reading span))))
      })

proc waited (child : Child) (timed_out : Bool) : HostIO AFull Body visits [Process] =
  host_bind
    AFull
    (Result ResourceError ChildExit)
    Body
    (wait_child AFull child)
    (λwaited_for.
      host_pure
        AFull
        Body
        (match waited_for {
          Ok status ↦ ResourceBodyOk Unit Settled (MkSettled timed_out status);
          Err _ ↦ ResourceBodyErr Unit Settled MkUnit
        }))

const lost : HostIO AFull Body = host_pure AFull Body (ResourceBodyErr Unit Settled MkUnit)

fn clamped (deadline : Int) : Int =
  match leq_int deadline last_deadline {
    True ↦ deadline;
    False ↦ last_deadline
  }

-- 2^64 − 1, the last deadline `readiness_wait` admits.
const last_deadline : Int = sub_int (mul_int (4294967296 : Int) (4294967296 : Int)) (1 : Int)
```

## Exit status

A child that ended in time passes its status on: its exit code, or 128 + N
if signal N killed it. After the limit passed, the tool exits 124, or with
the child's status under `--preserve-status`. A child that KILL ended
after the limit exits 137 either way, as GNU's does.

```ken
fn settled_exit (limits : Limits) (settled : Settled) : ExitCode =
  match settled {
    MkSettled timed_out status ↦
      match timed_out {
        False ↦ exit_status status;
        True ↦
          match killed status {
            True ↦ ExitCode.Failure (137 : UInt8);
            False ↦
              match limits {
                MkLimits _ _ _ preserve ↦
                  match preserve {
                    True ↦ exit_status status;
                    False ↦ ExitCode.Failure (124 : UInt8)
                  }
              }
          }
      }
  }

fn killed (status : ChildExit) : Bool =
  match status {
    ChildExit.Exited _ ↦ False;
    ChildExit.Signaled signal ↦ eq_int (uint8_to_int signal) (9 : Int)
  }

-- A child that exited passes its code on. A child killed by signal N
-- makes timeout exit 128 + N.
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

The messages are GNU's, apart from the ones the
[divergences](#divergences-from-gnu-timeout) list. An operand is quoted by
`quote_operand_list` from `Data.Text.OperandQuote`, as GNU `timeout`
quotes it in the C locale: in single quotes, with `\'` and `\\` for an
apostrophe and a backslash and C escapes or three octal digits for the
other bytes. So `it's` is reported as `'it\'s'`. A refused option or
operand is followed by the `Try` line, which names the tool `timeout`
where GNU names its `argv[0]`.

```ken
fn invalid_interval (operand : Bytes) : Bytes =
  with_try
    (bytes_concat
      (t "timeout: invalid time interval ")
      (bytes_concat (quoted operand) (t "\n")))

fn unsupported (operand : Bytes) : Bytes =
  bytes_concat (t "timeout: ") (bytes_concat (quoted operand) (t ": unsupported signal\n"))

fn missing_value (letter : UInt8) : Bytes =
  with_try
    (bytes_concat
      (t "timeout: option requires an argument -- '")
      (bytes_concat (one_byte letter) (t "'\n")))

fn cannot_run (name : Bytes) (reason : Bytes) : Bytes =
  bytes_concat
    (t "timeout: failed to run command ")
    (bytes_concat (quoted name) (bytes_concat (t ": ") (bytes_concat reason (t "\n"))))

fn with_try (problem : Bytes) : Bytes = bytes_concat problem try_line

const try_line : Bytes = t "Try 'timeout --help' for more information.\n"

fn quoted (operand : Bytes) : Bytes = list_to_bytes (quote_operand_list (bytes_to_list operand))

-- Writes `message` to stderr and exits with `code`. A failure to write it
-- is not reported.
proc say (message : Bytes) (code : UInt8) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stderr message))
    (λ_. host_pure AFull ExitCode (ExitCode.Failure code))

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

fn one_byte (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

The codes are GNU's:

- **COMMAND's status:** COMMAND ended in time, or the limit passed under
  `--preserve-status`: its exit code, or 128 + N if signal N killed it.
- **124:** The limit passed and COMMAND was signalled.
- **125:** A refused option or operand, an unsupported signal, or a child
  that could not be watched or waited for.
- **126:** COMMAND was found but could not be run.
- **127:** COMMAND was not found.
- **137:** KILL ended COMMAND after the limit passed.

## Divergences from GNU timeout

Each was measured against GNU `timeout` 9.7 with `LC_ALL=C`.

- **D1, signals outside `ChildSignal`.** `signal_child` sends only HUP,
  INT, QUIT, KILL, USR1, USR2 and TERM. Any other signal that
  `parse_signal` reads, such as `-s 34` or `-s 0`, exits 125 with
  `timeout: 'OPERAND': unsupported signal` before COMMAND starts. GNU
  sends it and, for `-s 34 0.2 sleep 2`, exits 124. Parity beyond the
  seven needs a wider `ChildSignal`.
- **D2, the child only.** GNU puts itself and COMMAND in a process group
  of their own and signals the whole group. This tool signals the child
  alone, as GNU does with `--foreground`, and its descendants are not
  signalled. So `timeout 0.2 sh -c '(sleep 1; touch survived) & sleep 3'`
  exits 124 under both, but only here does `survived` appear a second
  later. A descendant that keeps a pipe from COMMAND open keeps that pipe
  open after `timeout` exits.
- **A child killed by a signal.** GNU re-raises a signal that killed
  COMMAND, so its own parent may see a signal. This tool exits 128 + N,
  which a shell reports as the same `$?`.
- **A core dump.** GNU prints `timeout: the monitored command dumped
  core` when COMMAND dumps core, as `timeout 5 sh -c 'kill -SEGV $$'`
  does where core dumps are enabled. `ChildExit` does not say whether a
  core was dumped, so this tool prints nothing. Both exit 139 there.
- **A child that cannot be watched or waited for.** If the readiness set
  cannot be opened, the child cannot be registered, or a wait fails, the
  tool prints `timeout: cannot wait for 'COMMAND'` and exits 125. GNU has
  no readiness step; its text for a failed wait is `timeout: error
  waiting for command` followed by the reason. This path needs a host
  failure and was not measured against GNU.
- **Options.** Only `-s`, `-k`, `--preserve-status` and its prefixes, and
  `--` are supported. GNU's `--foreground`, `-v`/`--verbose`, `--signal`,
  `--kill-after`, `--help` and `--version` are refused here as
  unrecognized or invalid options, with exit 125. `--preserve-status=1` is
  refused as unrecognized, where GNU says the option takes no argument.
  The refusals begin `timeout:`, where GNU's option messages begin with its
  `argv[0]`, and the `Try` line names `timeout`, not `argv[0]`.
- **Numbers `strtod` reads.** GNU reads DURATION with `strtod`, so it also
  accepts an exponent, a hexadecimal number and `inf`. The grammar of
  `Data.Time.DurationText` refuses each as an invalid time interval.
- **Very long durations.** A deadline at or past 2^64 nanoseconds on the
  monotonic clock is clamped to 2^64 − 1, about 584 years.
- **Spawning.** A script without `#!` exits 126 with `Exec format error`,
  where `execvp` runs it through `/bin/sh`; see `examples/env`.
- **Spawn reasons without the C library's text.** A spawn error the host
  reports as `IOError.Other` carries an errno, and the tool has text only
  for 7, 8 and 26 (`Argument list too long`, `Exec format error` and
  `Text file busy`). Any other errno prints `Unrecognized error` as the
  reason, where GNU prints the C library's text: a COMMAND that is a loop
  of symbolic links prints `timeout: failed to run command './a':
  Unrecognized error` here and `... Too many levels of symbolic links`
  under GNU. Both exit 126. A spawn refusal with no errno, such as
  `Capability denied`, `Capability revoked` or a resource failure that
  carries no host error, prints the tool's own text.

## Authoring findings

- **The second client of two conversions.** The nanosecond conversion of a
  `DecimalSeconds` is `examples/sleep`'s, and the PATH search is
  `examples/env`'s, each copied. Both are now written twice. The first
  belongs beside `parse_duration`, and the second beside `spawn_plan`.
- **A wildcard arm is refused at the top of a match**, as `examples/env`
  records, so `spawn_failure` and `spawn_cause` list every case.
- **The readiness flow needed no new capability.** Registering a held
  `ChildProcess`, waiting to a deadline and signalling the child all
  elaborate in a client program with the landed `Capability.System.Readiness`
  and `Capability.Process.Child` exports.
