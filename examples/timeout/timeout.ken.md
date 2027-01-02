# `timeout`: run a command with a time limit

`timeout [-s SIGNAL] [-k DURATION] [-p] DURATION COMMAND [ARG]...` runs COMMAND
with its ARGs and sends it SIGNAL, TERM by default, if it is still running after
DURATION. It writes the stderr and exits with the status GNU `timeout` 9.7 does
with `LC_ALL=C`. Run it with:

```sh
ken run examples/timeout/timeout.ken.md -- [OPTION]... DURATION COMMAND [ARG]...
```

A DURATION is a decimal number with an optional `s`, `m`, `h` or `d` suffix, as
`sleep` reads it: `0.2`, `5`, `1.5m`. A DURATION of 0 sets no limit. If COMMAND
ends in time, `timeout` exits with its status. If the limit passes first,
`timeout` signals COMMAND, waits for it to end, and exits 124. With `-k K` it
waits at most K more after the signal, then sends KILL. With `-p` it exits with
COMMAND's own status even when the limit passed. The long names are `--signal`,
`--kill-after` and `--preserve-status`. A COMMAND ended by KILL after the limit
exits 137.

TERM, INT and HUP to `timeout` go on to COMMAND, and the limit stays. A COMMAND
that is stopped goes on when it gets a signal, so it ends at its limit too.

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
Ken's capability confinement; the declaration acknowledges that.
`RootExecution Allow` lets root run it. The claim of the signals and the
readiness set visit `FS`, and the deadline reads the monotonic clock, which
visits `Clock`. The tool's test runs it in the interpreter only, but for a stop
of the tool; the [authoring findings](#authoring-findings) say what was seen of
the native program.

`main` reads the options, then the two operands it needs, then checks that
the signal is one the tool can send. Any refusal ends the run with exit
125 before COMMAND is started.

```ken
program capabilities FS FullAccess, Process, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Child
  (ChildSignal,
    SignalHangup,
    SignalInterrupt,
    SignalQuit,
    SignalKill,
    SignalUser1,
    SignalUser2,
    SignalTerminate,
    SignalContinue)

import Capability.Process.Command
  (CommandEnd,
    CommandEnded,
    CommandLost,
    CommandNews,
    CommandNotStarted,
    CommandNotWatched,
    CommandReply,
    MkCommandReply,
    SignalCame,
    TimeIsUp,
    command_exit_code,
    not_started_code,
    not_started_text,
    run_watched)

import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (host_bind, host_console, host_pure)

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
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described,
    refused)

import Capability.Process.Report (finish_early_with, stop_with)

import Capability.Process.Signal (parse_signal)

import Capability.System.Readiness (Signal)

import Core.Classes.LawfulClasses (bool_or)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (reverse)

import Data.Numeric.Nat.Arithmetic (nat_to_int)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Time.DurationText (DecimalSeconds, MkDecimalSeconds, parse_duration)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Clock, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match read_options argv {
            Err ending ↦ finish_early_with FullAccess b"timeout" 125 ending;
            Ok options ↦
              match options {
                MkOptions _ _ _ _ newest_first ↦
                  match reverse Bytes newest_first {
                    Nil ↦ ask_for_help;
                    Cons duration rest ↦
                      match rest {
                        Nil ↦ ask_for_help;
                        Cons command arguments ↦
                          match limits_of options duration {
                            Err ending ↦ finish_early_with FullAccess b"timeout" 125 ending;
                            Ok limits ↦
                              run cap (process_environment input) limits command arguments
                          }
                      }
                  }
              }
          }
      }
  }

fn limits_of (options : Options) (duration : Bytes) : Result Ending Limits =
  match parse_duration (bytes_to_list duration) {
    None ↦ Err Ending Limits (invalid_interval duration);
    Some limit ↦
      match options {
        MkOptions number operand kill preserve _ ↦
          match child_signal number {
            None ↦
              Err
                Ending
                Limits
                (Refusal (bytes_concat (quote_operand_bytes operand) b": unsupported signal"));
            Some signal ↦ Ok Ending Limits (MkLimits (nanoseconds limit) signal kill preserve)
          }
      }
  }

-- With less than two operands GNU writes this line alone, without the name of the tool.
proc ask_for_help : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console
      FullAccess
      (Result IOError Unit)
      (write ConsoleStream.Stderr b"Try 'timeout --help' for more information.\n"))
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 125))
```

## Options

The options come before DURATION, as GNU reads them, whatever `POSIXLY_CORRECT`
says: the first argument that is not an option is DURATION, and every argument
after it belongs to COMMAND. `--` ends the options. A later `-s` or `-k`
replaces an earlier one.

Each option is checked as it is read, so the first bad option is the one
reported: a SIGNAL that names no signal, a `-k` DURATION outside the grammar, or
an option that is wrong in itself. Each refusal is GNU's line, then the `Try` line.

`Capability.Process.Options` reads them, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several. GNU's `-f` and `-v` are in the list too, without a line in the help, so
`--v` is ambiguous here as it is there.

```ken
-- The signal's number and operand as given, the `-k` grace in nanoseconds (0 for none),
-- whether `--preserve-status` was given, and the operands, the last one first.
data Options = MkOptions Int Bytes Int Bool (List Bytes)

-- The tool's own name for each option.
data Meaning = TakesSignal | TakesGrace | PreservesStatus | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons (Described Meaning) (refused Meaning 'f' Proved b"--foreground" Valueless)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'k'
      Proved
      b"--kill-after"
      (ValueMustFollow b"DURATION")
      b"send KILL so long after the first signal"
      TakesGrace)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'p'
      Proved
      b"--preserve-status"
      Valueless
      b"exit with the status of COMMAND, always"
      PreservesStatus)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      's'
      Proved
      b"--signal"
      (ValueMustFollow b"SIGNAL")
      b"send this signal instead of TERM"
      TakesSignal)
  (Cons (Described Meaning) (refused Meaning 'v' Proved b"--verbose" Valueless)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: timeout [OPTION]... DURATION COMMAND [ARG]...\n"
    (Cons Bytes b"Run COMMAND, and send it TERM if it still runs after DURATION.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"A DURATION is a number of seconds such as 5 or 0.2, with s, m, h or d after it\n"
    (Cons Bytes b"for another unit. 0 sets no limit.\n"
    (Nil Bytes))))))))

fn read_options (argv : List Bytes) : Result Ending Options =
  read_described
    Meaning
    Options
    b"timeout"
    options
    True
    after_argument
    (MkOptions 15 b"TERM" 0 False (Nil Bytes))
    argv

fn after_argument (seen : Options) (chosen : Chosen Meaning) : Result Ending Options =
  match seen {
    MkOptions number operand kill preserve operands ↦
      match chosen {
        ChosenOperand next ↦
          Ok Ending Options (MkOptions number operand kill preserve (Cons Bytes next operands));
        ChosenOption meaning value ↦
          match meaning {
            PreservesStatus ↦ Ok Ending Options (MkOptions number operand kill True operands);
            TakesSignal ↦ with_signal seen (or_empty value);
            TakesGrace ↦ with_grace seen (or_empty value);
            PrintsHelp ↦ Err Ending Options (OwnText help_text);
            PrintsVersion ↦ Err Ending Options (OwnText b"timeout (Ken examples)\n")
          }
      }
  }

-- `-s` and `-k` come with a value, by their rule.
fn or_empty (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some text ↦ text
  }

fn with_signal (seen : Options) (value : Bytes) : Result Ending Options =
  match parse_signal (bytes_to_list value) {
    None ↦
      Err
        Ending
        Options
        (misuse b"timeout" (bytes_concat (quote_operand_bytes value) b": invalid signal"));
    Some number ↦
      match seen {
        MkOptions _ _ kill preserve operands ↦
          Ok Ending Options (MkOptions (nat_to_int number) value kill preserve operands)
      }
  }

fn with_grace (seen : Options) (value : Bytes) : Result Ending Options =
  match parse_duration (bytes_to_list value) {
    None ↦ Err Ending Options (invalid_interval value);
    Some grace ↦
      match seen {
        MkOptions number operand _ preserve operands ↦
          Ok Ending Options (MkOptions number operand (nanoseconds grace) preserve operands)
      }
  }

fn invalid_interval (written : Bytes) : Ending =
  misuse b"timeout" (bytes_concat b"invalid time interval " (quote_operand_bytes written))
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
send only the eight signals of `ChildSignal`: HUP, INT, QUIT, KILL, USR1, USR2,
TERM and CONT, numbers 1, 2, 3, 9, 10, 12, 15 and 18. Any other number that
`parse_signal` returns, such as 34 for `RTMIN`, is refused after the
operands are read, with `timeout: 'OPERAND': unsupported signal` and exit
125 (deviation D1).

```ken
fn child_signal (number : Int) : Option ChildSignal =
  match number {
    1 ↦ Some ChildSignal SignalHangup;
    2 ↦ Some ChildSignal SignalInterrupt;
    3 ↦ Some ChildSignal SignalQuit;
    9 ↦ Some ChildSignal SignalKill;
    10 ↦ Some ChildSignal SignalUser1;
    12 ↦ Some ChildSignal SignalUser2;
    15 ↦ Some ChildSignal SignalTerminate;
    18 ↦ Some ChildSignal SignalContinue;
    _ ↦ None ChildSignal
  }
```

A signal waits in a COMMAND that is stopped, as by Ctrl-Z, until COMMAND goes on.
Without more, a stopped COMMAND would never end at its limit. So CONT follows each
signal, as with GNU. KILL needs no CONT, and CONT needs no second one: these two
go alone, which the checker proves. A COMMAND that runs notices CONT only if it
catches it.

```ken
fn with_waking (signal : ChildSignal) : List ChildSignal =
  Cons
    ChildSignal
    signal
    (match is_enough signal {
      True ↦ Nil ChildSignal;
      False ↦ Cons ChildSignal SignalContinue (Nil ChildSignal)
    })

fn is_enough (signal : ChildSignal) : Bool =
  match signal {
    SignalKill ↦ True;
    SignalContinue ↦ True;
    SignalHangup ↦ False;
    SignalInterrupt ↦ False;
    SignalQuit ↦ False;
    SignalUser1 ↦ False;
    SignalUser2 ↦ False;
    SignalTerminate ↦ False
  }

theorem kill_goes_alone
    : Equal
        (List ChildSignal)
        (with_waking SignalKill)
        (Cons ChildSignal SignalKill (Nil ChildSignal)) =
  Refl

theorem continue_goes_alone
    : Equal
        (List ChildSignal)
        (with_waking SignalContinue)
        (Cons ChildSignal SignalContinue (Nil ChildSignal)) =
  Refl
```

## Running COMMAND

`run_watched` from `Capability.Process.Command` looks for COMMAND in `PATH`, as
the C library's `execvp` does, and starts it with the ARGs, `timeout`'s
environment, and its standard input, output and error. That page has the rules
of the search. `run_watched` also waits: for the end of COMMAND, for a signal to
the tool, and for the end of a time. What comes of each is the tool's, and
`reply_to` says it.

```ken
const Env : Type = List (Prod Bytes Bytes)

-- The limit and the `-k` grace in nanoseconds (0 for none), the signal,
-- and whether `--preserve-status` was given.
data Limits = MkLimits Int ChildSignal Int Bool

-- Whether the limit passed, and how the child ended.
data Settled = MkSettled Bool ChildExit

proc run
      (cap : Cap FullAccess)
      (env : Env)
      (limits : Limits)
      (name : Bytes)
      (arguments : List Bytes)
    : HostIO FullAccess ExitCode
    visits [FS, Process, Clock, Console] =
  host_bind
    FullAccess
    (CommandEnd (Prod Stage ChildExit))
    ExitCode
    (run_watched
      Stage
      cap
      env
      name
      arguments
      (claimed limits)
      (reply_to limits)
      (MkStage False False)
      (limit_of limits))
    (λend.
      match end {
        CommandEnded answer ↦
          host_pure FullAccess ExitCode (settled_exit limits (settled answer));
        CommandNotStarted reason ↦
          stop_with
            FullAccess
            b"timeout"
            (not_started_code reason)
            (bytes_concat
              b"failed to run command "
              (not_started_text (quote_operand_bytes name) reason));
        CommandNotWatched reason ↦
          cannot_wait (not_started_text (quote_operand_bytes name) reason);
        CommandLost ↦ cannot_wait (quote_operand_bytes name)
      })

proc cannot_wait (told : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  stop_with FullAccess b"timeout" 125 (bytes_concat b"cannot wait for " told)

fn settled (answer : Prod Stage ChildExit) : Settled =
  match answer {
    MkProd stage status ↦
      match stage {
        MkStage timed_out _ ↦ MkSettled timed_out status
      }
  }
```

## The deadline

The time is up after DURATION, and a DURATION of 0 sets no limit. Then the tool
sends SIGNAL, and CONT after it. Under `-k K` it sends KILL when K more has
passed. Then it waits for the end of COMMAND, however long that takes.

A signal to `timeout` does not change the limit. TERM, INT and HUP go on to
COMMAND, and so does SIGNAL if it is USR1 or USR2. COMMAND may end at it or go
on, and a COMMAND that goes on still has its limit. With `-k K` the first signal
starts the time K as well, and KILL comes after K or at the limit, whichever is
earlier. A second signal goes on to COMMAND and starts nothing.

The limit counts once, from the start of COMMAND, and the time in which
`timeout` itself is stopped counts too, as with Ctrl-Z and `fg`. If the limit
passes in that time, the signal comes as soon as `timeout` goes on. GNU does the
same.

```ken
-- Whether the limit has passed, and whether KILL comes when the time is up.
data Stage = MkStage Bool Bool

fn reply_to (limits : Limits) (stage : Stage) (news : CommandNews) : CommandReply Stage =
  match limits {
    MkLimits _ signal grace _ ↦
      match stage {
        MkStage timed_out kills ↦
          match news {
            SignalCame came ↦ sends came timed_out kills grace;
            TimeIsUp ↦
              match kills {
                True ↦ sends SignalKill True True grace;
                False ↦ sends signal True False grace
              }
          }
      }
  }

-- The first signal of a run with `-k` starts the time after which KILL comes.
fn sends
      (signal : ChildSignal) (timed_out : Bool) (kills : Bool) (grace : Int)
    : CommandReply Stage =
  match bool_or kills (eq_int grace (0 : Int)) {
    True ↦ MkCommandReply Stage (MkStage timed_out kills) (with_waking signal) (None Int);
    False ↦ MkCommandReply Stage (MkStage timed_out True) (with_waking signal) (Some Int grace)
  }

fn limit_of (limits : Limits) : Option Int =
  match limits {
    MkLimits duration _ _ _ ↦
      match eq_int duration (0 : Int) {
        True ↦ None Int;
        False ↦ Some Int duration
      }
  }

fn claimed (limits : Limits) : List Signal =
  match limits {
    MkLimits _ signal _ _ ↦
      match signal {
        SignalUser1 ↦ Cons Signal Signal.User1 always_claimed;
        SignalUser2 ↦ Cons Signal Signal.User2 always_claimed;
        SignalHangup ↦ always_claimed;
        SignalInterrupt ↦ always_claimed;
        SignalTerminate ↦ always_claimed;
        SignalQuit ↦ always_claimed;
        SignalKill ↦ always_claimed;
        SignalContinue ↦ always_claimed
      }
  }

const always_claimed : List Signal =
  Cons Signal Signal.Hangup
  (Cons Signal Signal.Interrupt
  (Cons Signal Signal.Terminate
  (Nil Signal)))
```

A signal that cannot be sent is not reported: COMMAND may have ended just
before, and the wait tells how.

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
        False ↦ command_exit_code status;
        True ↦
          match killed status {
            True ↦ ExitCode.Failure (137 : UInt8);
            False ↦
              match limits {
                MkLimits _ _ _ preserve ↦
                  match preserve {
                    True ↦ command_exit_code status;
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
```

## Messages

The messages are GNU's, apart from the ones the
[divergences](#divergences-from-gnu-timeout) list, and `Capability.Process.Report`
writes them. An operand is quoted by `quote_operand_bytes` from
`Data.Text.OperandQuote`, as GNU `timeout` quotes it in the C locale: in single
quotes, with `\'` and `\\` for an apostrophe and a backslash and C escapes or three
octal digits for the other bytes. So `it's` is reported as `'it\'s'`. The `Try`
line names the tool `timeout` where GNU names its `argv[0]`.

## Exit codes

The codes are GNU's:

- **COMMAND's status:** COMMAND ended in time, or the limit passed under
  `--preserve-status`: its exit code, or 128 + N if signal N killed it.
- **124:** The limit passed and COMMAND was signalled.
- **125:** A refused option or operand, an unsupported signal, a text that could not
  be written, or a COMMAND that could not be watched or waited for.
- **0:** The text of `--help` or `--version` was printed.
- **126:** COMMAND was found but could not be run.
- **127:** COMMAND was not found.
- **137:** KILL ended COMMAND after the limit passed.

## Divergences from GNU timeout

Each was measured against GNU `timeout` 9.7 with `LC_ALL=C`.

- **D1, signals outside `ChildSignal`.** `signal_child` sends only HUP,
  INT, QUIT, KILL, USR1, USR2, TERM and CONT. Any other signal that
  `parse_signal` reads, such as `-s 34` or `-s 0`, exits 125 with
  `timeout: 'OPERAND': unsupported signal` before COMMAND starts. GNU
  sends it and, for `-s 34 0.2 sleep 2`, exits 124. Parity beyond the
  eight needs a wider `ChildSignal`.
- **D2, the child only.** GNU puts itself and COMMAND in a process group
  of their own and signals the whole group. This tool signals the child
  alone, as GNU does with `--foreground`, and its descendants are not
  signalled. So `timeout 0.2 sh -c '(sleep 1; touch survived) & sleep 3'`
  exits 124 under both, but only here does `survived` appear a second
  later. A descendant that keeps a pipe from COMMAND open keeps that pipe
  open after `timeout` exits. GNU also signals COMMAND by itself, so a COMMAND
  that catches INT or CONT can see it twice. Here it sees each once.
- **A child killed by a signal.** GNU re-raises a signal that killed
  COMMAND, so its own parent may see a signal. This tool exits 128 + N,
  which a shell reports as the same `$?`.
- **QUIT and other signals that cannot be claimed** end the tool, and COMMAND
  goes on without a limit. GNU hands QUIT on.
- **A signal to the whole process group,** as from a terminal, can reach COMMAND
  twice: by itself, and handed on by the tool. That is so with GNU too.
- **A signal after the end of COMMAND** is dropped while the tool still claims
  its signals, and the tool ends with the code of COMMAND. In the short time from
  then to its own end, the signal can end the tool.
- **A signal that the caller ignores.** GNU gives COMMAND the default action of
  HUP, INT and TERM back. A child of Ken goes on ignoring what the caller
  ignored. So under `nohup` a HUP to `timeout` ends COMMAND with GNU, and does
  nothing to it here. If the caller ignores TERM, the TERM at the limit does
  nothing either, and COMMAND goes on past its limit, unless `-k` is given. The
  tool cannot see what is ignored. With `-k` an ignored HUP therefore starts the
  time until KILL, and so it does with GNU.
- **A signal that the caller blocks** is not seen by COMMAND, as with GNU. With
  `-k` it also starts the time until KILL in a native program. GNU does not see
  it.
- **A descriptor above 2** that is open in the tool does not reach COMMAND. GNU
  hands it on.
- **A core dump.** GNU prints `timeout: the monitored command dumped
  core` when COMMAND dumps core, as `timeout 5 sh -c 'kill -SEGV $$'`
  does where core dumps are enabled. `ChildExit` does not say whether a
  core was dumped, so this tool prints nothing. Both exit 139 there.
- **An entry with an empty name in the environment,** such as `=x`. GNU passes
  it on to COMMAND. The spawn plan refuses an empty name, so this tool prints
  `timeout: failed to run command 'COMMAND': Invalid argument` and exits 126.
- **An entry without `=` in the environment** does not reach the tool, so COMMAND
  does not get it. GNU passes it on.
- **A child that cannot be watched or waited for.** If the signals cannot be
  claimed or the readiness set cannot be opened, COMMAND does not start, and the
  tool prints `timeout: cannot wait for 'COMMAND': REASON` and exits 125. If the
  child cannot be registered or a wait fails, it does the same without a reason.
  GNU has no readiness step; its text for a failed wait is `timeout: error
  waiting for command` followed by the reason. This path needs a host
  failure and was not measured against GNU.
- **Options.** GNU's `-f`/`--foreground` and `-v`/`--verbose` print `timeout:
  unsupported option '-v'` and exit 125.
- **`--help` and `--version`** print this tool's own text.
- **The name in messages.** GNU's option messages begin with its `argv[0]`, and its
  `Try` line names that. Here both are `timeout`.
- **Numbers `strtod` reads.** GNU reads DURATION with `strtod`, so it also
  accepts an exponent, a hexadecimal number and `inf`. The grammar of
  `Data.Time.DurationText` refuses each as an invalid time interval.
- **Very long durations.** A deadline at or past 2^64 nanoseconds on the
  monotonic clock is clamped to 2^64 − 1, about 584 years.
- **An entry of `PATH` with 4,096 octets or more** is not used in the way of GNU. The
  design notes of `Capability.Process.Command` say how, and the row is one
  of `nice`.
- **Spawn reasons without the C library's text.** A spawn refusal with no
  errno, such as `Capability denied` or `Capability revoked`, prints the
  tool's own text.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 29 s of processor time.
  The program answered as GNU does for 2,100 made-up command lines, but for what
  this page lists. Most of them are refused. The others ran a command that ends
  in time, one that is stopped, or one that is not found.
- **A conversion that stands twice.** The nanosecond conversion of a
  `DecimalSeconds` is `examples/sleep`'s, copied. It belongs beside
  `parse_duration`.
- **The search for COMMAND is shared** with `env` and `nice`, in
  `Capability.Process.Command`. It takes what to do at a signal and at the end
  of the time as a function, which is where this tool differs from the other
  two.
- **The limit is a rule and not a loop.** The first version of this tool had the
  wait on its own page. A signal then needed the same wait, and so did `env` and
  `nice`. Now `Capability.Process.Command` waits, and `reply_to` is a function
  without effects.
