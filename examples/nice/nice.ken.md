# `nice`: run a command with a lower priority

`nice [OPTION] [COMMAND [ARG]...]` does what GNU `nice` 9.7 does with
`LC_ALL=C`. It adds a number to its niceness and runs COMMAND, which begins with
the sum. Without a COMMAND it prints its niceness.

```sh
ken run examples/nice/nice.ken.md -- [OPTION] [COMMAND [ARG]...]
```

A niceness goes from -20 to 19. A program with a higher one gives way to others
that want to compute at the same time.

| Option | Meaning |
|---|---|
| `-n N`, `--adjustment=N` | add N, and not 10 |
| `-N`, as in `-5`, `-+5` and `--5` | the old form of `-n 5`, `-n +5` and `-n -5` |

## Contents

1. [The program](#the-program)
2. [The niceness](#the-niceness)
3. [Options](#options)
4. [The number](#the-number)
5. [Messages](#messages)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU](#divergences-from-gnu)
8. [Authoring findings](#authoring-findings)

## The program

The options are read first. Then N has to be a number, and then there has to be
a COMMAND for it. The niceness is changed last, and COMMAND starts. The tool
waits for its end. A signal to the tool goes on to COMMAND, so
`nice job & kill $!` ends the job.

A program that starts others declares `Process` and all of the file system
(`spec/30-surface/38-ffi-io.md` section 1.11.2). What COMMAND does is outside of
what Ken controls.

```ken
program capabilities FS FullAccess, Process, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Diagnostics.Core (Diagnostic)

import Capability.Parsing.Numeric
  (numeric_argument_origin, parse_int, parse_nat, render_decimal)

import Capability.Process.Child (change_niceness)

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

import Capability.Process.Options
  (Ending,
    Given,
    GivenLetter,
    GivenLong,
    GivenOperand,
    Letters,
    LongText,
    MkValuedName,
    MustTake,
    NoValue,
    OwnText,
    Plain,
    Refusal,
    RefusalWith,
    Shape,
    Takes,
    TwoDashes,
    ValuedName,
    invalid_letter,
    misuse,
    read_valued_arguments,
    shape_of)

import Capability.System.ErrorText (io_error_errno, io_error_text, resource_io_error)

import Capability.System.Host (niceness)

import Data.Binary.BytesJoin (bytes_join)

import Data.Text.OperandQuote (quote_operand_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [System, FS, Process, Clock, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match job_of (read_options (None Bytes) argv) {
            Err ending ↦ end_early ending;
            Ok job ↦
              match job {
                PrintNiceness ↦ print_niceness;
                RunWith added name arguments ↦
                  run_with cap (process_environment input) added name arguments
              }
          }
      }
  }

data Job = PrintNiceness | RunWith Int Bytes (List Bytes)

fn job_of (read : Result Ending Asked) : Result Ending Job =
  match read {
    Err ending ↦ Err Ending Job ending;
    Ok asked ↦
      match asked {
        MkAsked given command ↦
          match given {
            None ↦
              match command {
                Nil ↦ Ok Ending Job PrintNiceness;
                Cons name arguments ↦ Ok Ending Job (RunWith 10 name arguments)
              };
            Some text ↦
              match number_of text {
                None ↦
                  Err
                    Ending
                    Job
                    (Refusal (bytes_concat b"invalid adjustment " (quote_operand_bytes text)));
                Some added ↦
                  match command {
                    Nil ↦
                      Err
                        Ending
                        Job
                        (misuse b"nice" b"a command must be given with an adjustment");
                    Cons name arguments ↦ Ok Ending Job (RunWith added name arguments)
                  }
              }
          }
      }
  }
```

## The niceness

The system can refuse the change. A lower niceness takes a privilege, which root
has. For an ordinary user a negative N is refused. Then the tool says so, and COMMAND
runs with the old niceness. After any other failure it does not run, and neither does
it if the message cannot be written.

```ken
proc run_with
      (cap : Cap FullAccess)
      (environment : List (Prod Bytes Bytes))
      (added : Int)
      (name : Bytes)
      (arguments : List Bytes)
    : HostIO FullAccess ExitCode
    visits [System, FS, Process, Clock, Console] =
  host_bind
    FullAccess
    Bool
    ExitCode
    (may_run_after_change cap added)
    (λmay_run.
      match may_run {
        False ↦ host_pure FullAccess ExitCode tool_failed;
        True ↦
          host_bind
            FullAccess
            (CommandEnd ChildExit)
            ExitCode
            (run_command cap environment name arguments)
            (λend.
              match end {
                CommandEnded status ↦ host_pure FullAccess ExitCode (command_exit_code status);
                CommandNotStarted reason ↦
                  stop
                    (not_started_text (quote_operand_bytes name) reason)
                    (ExitCode.Failure (not_started_code reason));
                CommandNotWatched reason ↦
                  stop
                    (bytes_concat
                      b"cannot wait for "
                      (not_started_text (quote_operand_bytes name) reason))
                    tool_failed;
                CommandLost ↦
                  stop (bytes_concat b"cannot wait for " (quote_operand_bytes name)) tool_failed
              })
      })

-- Changes the niceness, and says whether the command is to run. Says why not, or that the
-- niceness is the old one.
proc may_run_after_change
      (cap : Cap FullAccess) (added : Int)
    : HostIO FullAccess Bool
    visits [System, Process, Console] =
  host_bind
    FullAccess
    (Result IOError Int)
    Bool
    (niceness FullAccess)
    (λbefore.
      match before {
        Err cause ↦ after_message False (no_niceness cause);
        Ok _ ↦
          host_bind
            FullAccess
            (Result ResourceError Unit)
            Bool
            (change_niceness FullAccess cap added)
            (λchanged.
              match changed {
                Ok _ ↦ host_pure FullAccess Bool True;
                Err failure ↦
                  after_message
                    (lacks_permission (resource_io_error failure))
                    (bytes_concat
                      b"cannot set niceness"
                      (reason_text (resource_io_error failure)))
              })
      })

-- Writes the message. The answer is `goes_on`, or no if the message cannot be written.
proc after_message
      (goes_on : Bool) (message : Bytes)
    : HostIO FullAccess Bool
    visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Bool
    (put_message message)
    (λwritten.
      match written {
        Err _ ↦ host_pure FullAccess Bool False;
        Ok _ ↦ host_pure FullAccess Bool goes_on
      })

-- By number: operation not permitted, and permission denied.
fn lacks_permission (reason : Option IOError) : Bool =
  match reason {
    None ↦ False;
    Some cause ↦
      match io_error_errno cause {
        None ↦ False;
        Some number ↦
          match number {
            1 ↦ True;
            13 ↦ True;
            _ ↦ False
          }
      }
  }

fn no_niceness (cause : IOError) : Bytes =
  bytes_concat b"cannot get niceness: " (io_error_text cause)

fn reason_text (reason : Option IOError) : Bytes =
  match reason {
    None ↦ b"";
    Some cause ↦ bytes_concat b": " (io_error_text cause)
  }

proc print_niceness : HostIO FullAccess ExitCode visits [System, Console] =
  host_bind
    FullAccess
    (Result IOError Int)
    ExitCode
    (niceness FullAccess)
    (λanswer.
      match answer {
        Err cause ↦ stop (no_niceness cause) tool_failed;
        Ok number ↦ print_text (bytes_concat (decimal number) b"\n")
      })

fn decimal (number : Int) : Bytes =
  match leq_int 0 number {
    True ↦ digits_of number;
    False ↦ bytes_concat b"-" (digits_of (sub_int 0 number))
  }

-- For a number from zero up.
fn digits_of (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
```

## Options

The options end at the first argument that is none, or at `--`. All that follows
belongs to COMMAND. Of several numbers the last one counts, and only that one has to
be a number: `nice -n x -n 3 ls` is right.

In the old form the number follows the dash, and it can have a sign of its own.
So `--5` stands for -5 and is no long option. The option before an argument
decides first, though: in `-n --5` it is the value of `-n`, and wrong.
`read_options` therefore takes the options one by one, and gives all but the old
form to `Capability.Process.Options`. Whether an option has its value in the next
argument shows when it is read without that argument.

```ken
-- The last N, as it was given, and the command with its arguments.
data Asked = MkAsked (Option Bytes) (List Bytes)

fn read_options (given : Option Bytes) (argv : List Bytes) : Result Ending Asked =
  match argv {
    Nil ↦ Ok Ending Asked (MkAsked given argv);
    Cons first rest ↦
      match old_form (bytes_to_list first) {
        Some number ↦ read_options (Some Bytes number) rest;
        None ↦
          match ends_options (shape_of first) {
            Some is_dashes ↦
              match is_dashes {
                True ↦ Ok Ending Asked (MkAsked given rest);
                False ↦ Ok Ending Asked (MkAsked given argv)
              };
            None ↦
              match read_one given (Cons Bytes first (Nil Bytes)) {
                Ok later ↦ read_options later rest;
                Err ending ↦
                  match rest {
                    Nil ↦ Err Ending Asked ending;
                    Cons value more ↦
                      match read_one given (Cons Bytes first (Cons Bytes value (Nil Bytes))) {
                        Ok later ↦ read_options later more;
                        Err last ↦ Err Ending Asked last
                      }
                  }
              }
          }
      }
  }

-- For an argument that ends the options, whether it is `--`.
fn ends_options (shape : Shape) : Option Bool =
  match shape {
    Plain ↦ Some Bool False;
    TwoDashes ↦ Some Bool True;
    LongText _ ↦ None Bool;
    Letters _ ↦ None Bool
  }

-- The N of an argument such as `-5`, `-+5` or `--5`: all that follows the first dash.
fn old_form (argument : List UInt8) : Option Bytes =
  match argument {
    Nil ↦ None Bytes;
    Cons first rest ↦
      match first {
        45 ↦
          match begins_number rest {
            True ↦ Some Bytes (list_to_bytes rest);
            False ↦ None Bytes
          };
        _ ↦ None Bytes
      }
  }

fn begins_number (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        43 ↦ begins_with_digit rest;
        45 ↦ begins_with_digit rest;
        _ ↦ is_digit first
      }
  }

fn begins_with_digit (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first _ ↦ is_digit first
  }

fn is_digit (octet : UInt8) : Bool =
  match leq_int 48 (uint8_to_int octet) {
    True ↦ leq_int (uint8_to_int octet) 57;
    False ↦ False
  }

data Flag = Adjustment | PrintsText Bytes

const long_names : List (ValuedName Flag) =
  Cons (ValuedName Flag) (MkValuedName Flag b"--adjustment" MustTake Adjustment)
  (Cons (ValuedName Flag) (MkValuedName Flag b"--help" NoValue (PrintsText help_text))
  (Cons (ValuedName Flag) (MkValuedName Flag b"--version" NoValue (PrintsText version_text))
  (Nil (ValuedName Flag))))

fn takes (letter : UInt8) : Takes =
  match letter {
    110 ↦ MustTake;
    _ ↦ NoValue
  }

fn read_one (given : Option Bytes) (option : List Bytes) : Result Ending (Option Bytes) =
  read_valued_arguments
    Flag
    (Option Bytes)
    b"nice"
    long_names
    takes
    True
    after_option
    given
    option

fn after_option (given : Option Bytes) (argument : Given Flag) : Result Ending (Option Bytes) =
  match argument {
    GivenLetter letter value ↦
      match letter {
        110 ↦ Ok Ending (Option Bytes) value;
        _ ↦ Err Ending (Option Bytes) (misuse b"nice" (invalid_letter letter))
      };
    GivenLong flag value ↦
      match flag {
        Adjustment ↦ Ok Ending (Option Bytes) value;
        PrintsText text ↦ Err Ending (Option Bytes) (OwnText text)
      };
    GivenOperand _ ↦ Ok Ending (Option Bytes) given
  }
```

## The number

White space before a number does not count, and one `+` or `-` may follow it. Then
come decimal digits, and nothing else. No number is too large: the sum is cut to the
range of a niceness.

```ken
fn number_of (text : Bytes) : Option Int = from_the_sign (bytes_to_list text)

fn from_the_sign (octets : List UInt8) : Option Int =
  match octets {
    Nil ↦ None Int;
    Cons first rest ↦
      match first {
        9 ↦ from_the_sign rest;
        10 ↦ from_the_sign rest;
        11 ↦ from_the_sign rest;
        12 ↦ from_the_sign rest;
        13 ↦ from_the_sign rest;
        32 ↦ from_the_sign rest;
        43 ↦ parsed_by (parse_nat (numeric_argument_origin Zero)) rest;
        _ ↦ parsed_by (parse_int (numeric_argument_origin Zero)) octets
      }
  }

fn parsed_by (parse : String → Result Diagnostic Int) (octets : List UInt8) : Option Int =
  match bytes_decode (list_to_bytes octets) {
    Err _ ↦ None Int;
    Ok characters ↦
      match parse characters {
        Err _ ↦ None Int;
        Ok number ↦ Some Int number
      }
  }
```

## Messages

```ken
const tool_failed : ExitCode = ExitCode.Failure 125

proc put_message (message : Bytes) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console
    FullAccess
    (Result IOError Unit)
    (write ConsoleStream.Stderr (bytes_concat b"nice: " (bytes_concat message b"\n")))

-- Ends the run with a message, and with 125 if it cannot be written.
proc stop (message : Bytes) (code : ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    Bool
    ExitCode
    (after_message True message)
    (λwritten.
      match written {
        True ↦ host_pure FullAccess ExitCode code;
        False ↦ host_pure FullAccess ExitCode tool_failed
      })

proc print_text (text : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match written {
        Ok _ ↦ host_pure FullAccess ExitCode ExitCode.Success;
        Err cause ↦ stop (bytes_concat b"write error: " (io_error_text cause)) tool_failed
      })

proc end_early (ending : Ending) : HostIO FullAccess ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ stop problem tool_failed;
    RefusalWith code problem ↦ stop problem code;
    OwnText text ↦ print_text text
  }

const version_text : Bytes = b"nice (Ken examples)\n"

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: nice [OPTION] [COMMAND [ARG]...]\n"
    (Cons
      Bytes
      b"Add 10 to the niceness and run COMMAND, which then gives way to other programs.\n"
    (Cons Bytes b"Without a COMMAND, print the niceness.\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"  -n N, --adjustment=N  add N instead; for a negative one a privilege is needed\n"
    (Cons Bytes b"  -N                    the old form of -n N\n"
    (Cons Bytes b"      --help            print this text\n"
    (Cons Bytes b"      --version         print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"The niceness stays between -20 and 19.\n"
    (Nil Bytes)))))))))))
```

## Exit codes

- **The code of COMMAND,** or 128 and N if signal N has ended it.
- **0:** The niceness, or the text of `--help` or `--version`, was printed.
- **125:** The tool itself has failed. An argument was refused, the niceness
  could not be read or changed for another reason than a lack of permission, a
  text could not be written, or COMMAND could not be waited for.
- **126:** COMMAND was found and cannot run.
- **127:** COMMAND was not found.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row:

- **A command killed by a signal.** GNU `nice` replaces itself with COMMAND, so when
  COMMAND is killed by a signal, the process its parent waits for was killed by that
  signal. Ken spawns COMMAND as a child and waits for it, so `nice` cannot die of the
  child's signal; it exits 128 + N instead. A shell reports both cases as the same
  number, but a parent that inspects the wait status sees an exit, not a signal.
- **QUIT and other signals that cannot be claimed** end the tool, and COMMAND
  goes on. HUP, INT, USR1, USR2 and TERM reach COMMAND. GNU `nice` is COMMAND,
  so all of them do.
- **A signal to the whole process group,** as from a terminal, can reach COMMAND
  twice: by itself, and handed on by the tool. With GNU it comes once.
- **A signal after the end of COMMAND** is dropped while the tool still claims
  its signals, and the tool ends with the code of COMMAND. In the short time from
  then to its own end, the signal can end the tool. GNU has only the one
  program.
- **A descriptor above 2** that is open in the tool does not reach COMMAND. GNU
  hands it on.
- **An entry with an empty name in the environment,** such as `=x`. GNU passes it on
  to COMMAND. The spawn plan refuses it, so the tool prints `nice: 'COMMAND': Invalid
  argument` and exits with 126.
- **An entry without `=` in the environment** does not reach the tool, so COMMAND
  does not get it. GNU passes it on.
- **An entry of `PATH` with 4,096 octets or more** is not used in the way of GNU. The
  design notes of `Capability.Process.Command` say how.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word. `ken`
  ignores that signal, so the tool reports `write error: Broken pipe` and exits
  with 125.
- **Closed standard streams.** A closed standard output or standard error takes
  everything. GNU reports `write error: Bad file descriptor` for the first. For a
  message to the second it exits with 125, and COMMAND does not run after a refused
  niceness. With a full device this tool does the same as GNU.

## Authoring findings

- **The third tool that runs a command.** `env` and `timeout` each had the search in
  `PATH`, and it is now in `Capability.Process.Command`, for all three. On the way it
  learned what it lacked: a script without a first line such as `#!/bin/sh`, and
  three rare failures after which `execvp` goes on.
- **Only the old form of the number needs a reading of its own.** `--5` looks like
  a long option, and whether it is one depends on the option before it.
- **The tool builds natively.** `ken native-build` took 22 s of processor time. The
  program and `ken run` each gave what GNU gives for 178 command lines, but for the
  differences above. The rows of this tool's test run it under `ken run` only, but
  for a long `PATH` and a stop of the tool.
