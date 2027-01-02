# The messages and the exit code of a tool

`Capability.Process.Report` is for a tool that goes on after a failure. It
writes output and messages, and gives a record of what has failed so far. The
tool passes the record on, and at the end it gives the exit code. The code for a
failure is 1, or the tool's own.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A tool that works through a list of operands does not stop at the first one that
fails. It says what is wrong, goes on, and exits with its failure code at the end.
Three things have to be kept until then: whether something failed, whether output
was lost, which is reported once, and how much was written since the last message.
GNU's tools collect their output, so a loss ends the run of some of them only once
there is enough of it. A tool that forgets a failure exits with 0, and the script
that called it goes on as if all were well.

## Definition

The record is pure. `report_message` and `report_write` say what a message and a
write do to it, `report_problem` what is left to say about lost output, and
`report_code_with` gives the exit code.

```ken
import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.Options (Ending, OwnText, Refusal, RefusalWith)

import Capability.System.ErrorText
  (LostOutput,
    LostWithReason,
    LostWithoutReason,
    NoneLost,
    after_message,
    after_write,
    io_error_text,
    is_broken_pipe,
    write_error_text)

import Core.Logic.Transport (cong)

-- Whether something failed, what became of the output, and the octets written since the
-- last message, lost or not.
data Report = MkReport Bool LostOutput Int

export Report

pub const no_report : Report = MkReport False NoneLost 0

pub fn report_message (report : Report) : Report =
  match report {
    MkReport _ lost _ ↦ MkReport True (after_message lost) 0
  }

-- For a failure about which the user wants no message.

pub fn report_failure (report : Report) : Report =
  match report {
    MkReport _ lost octets ↦ MkReport True lost octets
  }

-- A warning is a message after which the run can still end with 0.

pub fn report_warning (report : Report) : Report =
  match report {
    MkReport failed lost _ ↦ MkReport failed (after_message lost) 0
  }

pub fn report_write (written : Result IOError Unit) (report : Report) : Report =
  match written {
    Ok _ ↦ report;
    Err cause ↦ lost_write (is_broken_pipe cause) cause report
  }

fn with_octets (octets : Int) (report : Report) : Report =
  match report {
    MkReport failed lost before ↦ MkReport failed lost (add_int before octets)
  }

-- If the reader of a pipe has gone, the run has failed and there is nothing to say.
fn lost_write (reader_gone : Bool) (cause : IOError) (report : Report) : Report =
  match reader_gone {
    True ↦ said_enough;
    False ↦
      match report {
        MkReport failed lost octets ↦
          MkReport failed (after_write (Err IOError Unit cause) lost) octets
      }
  }

-- A failure about which no message will follow.
const said_enough : Report = MkReport True NoneLost 0

pub const failure : ExitCode = ExitCode.Failure 1

-- What the end of the run has to say about lost output.

pub fn report_problem (report : Report) : Option Bytes =
  match report {
    MkReport _ lost _ ↦ write_error_text lost
  }

-- `code` if something failed, or else `otherwise`. A `code` of 0 would hide every failure.

pub fn report_code_with (code : UInt8) (otherwise : ExitCode) (report : Report) : ExitCode =
  match report {
    MkReport failed lost _ ↦
      match failed {
        True ↦ ExitCode.Failure code;
        False ↦
          match lost {
            NoneLost ↦ otherwise;
            LostWithReason _ ↦ ExitCode.Failure code;
            LostWithoutReason ↦ ExitCode.Failure code
          }
      }
  }
```

The procedures do the writing. Each text goes out in one write, and a message
begins with the name of the tool.

```ken
pub proc put_text
      (a : Auth) (text : Bytes) (report : Report)
    : HostIO a Report
    visits [Console] =
  host_bind
    a
    (Result IOError Unit)
    Report
    (host_console a (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure a Report (report_write written (with_octets (bytes_length text) report)))

-- Writes `TOOL: MESSAGE` and a newline to standard error. The run goes on.

pub proc complain
      (a : Auth) (tool : Bytes) (message : Bytes) (report : Report)
    : HostIO a Report
    visits [Console] =
  host_bind
    a
    (Result IOError Unit)
    Report
    (put_message a tool message)
    (λ_. host_pure a Report (report_message report))

-- The same for a warning.

pub proc warn
      (a : Auth) (tool : Bytes) (message : Bytes) (report : Report)
    : HostIO a Report
    visits [Console] =
  host_bind
    a
    (Result IOError Unit)
    Report
    (put_message a tool message)
    (λ_. host_pure a Report (report_warning report))

proc put_message
      (a : Auth) (tool : Bytes) (message : Bytes)
    : HostIO a (Result IOError Unit)
    visits [Console] =
  host_console
    a
    (Result IOError Unit)
    (write
      ConsoleStream.Stderr
      (bytes_concat tool (bytes_concat b": " (bytes_concat message b"\n"))))

-- The end of the run: reports lost output, if there is any, and gives the exit code, 1 after
-- a failure.

pub proc finish
      (a : Auth) (tool : Bytes) (report : Report)
    : HostIO a ExitCode
    visits [Console] =
  finish_with a tool 1 ExitCode.Success report

-- The same with the tool's own code for a failure, and its code for a run without one.

pub proc finish_with
      (a : Auth) (tool : Bytes) (code : UInt8) (otherwise : ExitCode) (report : Report)
    : HostIO a ExitCode
    visits [Console] =
  match report_problem report {
    None ↦ host_pure a ExitCode (report_code_with code otherwise report);
    Some problem ↦ stop_with a tool code problem
  }

-- The same for a tool that writes each line at once. GNU gives no reason there, also where
-- no message came after the loss.

pub proc finish_without_reason
      (a : Auth) (tool : Bytes) (report : Report)
    : HostIO a ExitCode
    visits [Console] =
  match report_problem report {
    None ↦ finish a tool report;
    Some _ ↦ stop a tool b"write error"
  }

-- Writes one message and ends the run.

pub proc stop (a : Auth) (tool : Bytes) (message : Bytes) : HostIO a ExitCode visits [Console] =
  stop_with a tool 1 message

pub proc stop_with
      (a : Auth) (tool : Bytes) (code : UInt8) (message : Bytes)
    : HostIO a ExitCode
    visits [Console] =
  host_bind
    a
    (Result IOError Unit)
    ExitCode
    (put_message a tool message)
    (λ_. host_pure a ExitCode (ExitCode.Failure code))

-- Ends a run that an option has ended.

pub proc finish_early
      (a : Auth) (tool : Bytes) (ending : Ending)
    : HostIO a ExitCode
    visits [Console] =
  finish_early_with a tool 1 ending

pub proc finish_early_with
      (a : Auth) (tool : Bytes) (code : UInt8) (ending : Ending)
    : HostIO a ExitCode
    visits [Console] =
  match ending {
    Refusal problem ↦ stop_with a tool code problem;
    RefusalWith own problem ↦
      host_bind
        a
        (Result IOError Unit)
        ExitCode
        (put_message a tool problem)
        (λ_. host_pure a ExitCode own);
    OwnText text ↦
      host_bind
        a
        Report
        ExitCode
        (put_text a text no_report)
        (finish_with a tool code ExitCode.Success)
  }

-- The same for a tool that ends with `finish_without_reason`.

pub proc finish_early_without_reason
      (a : Auth) (tool : Bytes) (ending : Ending)
    : HostIO a ExitCode
    visits [Console] =
  match ending {
    OwnText text ↦
      host_bind a Report ExitCode (put_text a text no_report) (finish_without_reason a tool);
    Refusal _ ↦ finish_early a tool ending;
    RefusalWith _ _ ↦ finish_early a tool ending
  }
```

A tool that writes while it reads must stop when its output is refused, or `yes |
TOOL | head -1` would never end. It writes with `put_piece` and looks at the
answer. `RunEnds` says that nothing more is to be written. The message is out by
then, so the tool calls `finish`, which adds none.

```ken
-- When a lost piece ends the run, and the words before the reason. It does so if at least
-- this many octets were written since the last message, lost or not.

pub data PieceRule = MkPieceRule Int Bytes

export MkPieceRule

-- For a tool that goes on without its output. No run writes this many octets.

pub const losses_never_end : PieceRule = MkPieceRule 9223372036854775807 b"write error"

-- After a piece of output: the run goes on, or it ends now.

pub data Sent = StillOpen Report | RunEnds Report

export StillOpen, RunEnds

pub proc put_piece
      (a : Auth) (tool : Bytes) (rule : PieceRule) (text : Bytes) (report : Report)
    : HostIO a Sent
    visits [Console] =
  match text {
    b"" ↦ host_pure a Sent (StillOpen report);
    _ ↦
      host_bind
        a
        (Result IOError Unit)
        Sent
        (host_console a (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λwritten.
          match after_piece rule (bytes_length text) written report {
            GoesOn later ↦ host_pure a Sent (StillOpen later);
            Ends problem ↦
              match problem {
                None ↦ host_pure a Sent (RunEnds said_enough);
                Some words ↦
                  host_bind
                    a
                    (Result IOError Unit)
                    Sent
                    (put_message a tool words)
                    (λ_. host_pure a Sent (RunEnds said_enough))
              }
          })
  }

-- The run goes on, or it ends with this message.
data AfterPiece = GoesOn Report | Ends (Option Bytes)

fn after_piece
      (rule : PieceRule) (octets : Int) (written : Result IOError Unit) (report : Report)
    : AfterPiece =
  match written {
    Ok _ ↦ GoesOn (with_octets octets report);
    Err cause ↦ after_loss (is_broken_pipe cause) rule cause (with_octets octets report)
  }

fn after_loss
      (reader_gone : Bool) (rule : PieceRule) (cause : IOError) (report : Report)
    : AfterPiece =
  match reader_gone {
    True ↦ Ends (None Bytes);
    False ↦ lost_piece rule cause (lost_write False cause report)
  }

fn lost_piece (rule : PieceRule) (cause : IOError) (report : Report) : AfterPiece =
  match rule {
    MkPieceRule limit words ↦
      match report {
        MkReport _ _ octets ↦
          match leq_int limit octets {
            True ↦
              Ends (Some Bytes (bytes_concat words (bytes_concat b": " (io_error_text cause))));
            False ↦ GoesOn report
          }
      }
  }

-- The record after a piece, whether the run goes on or ends.

pub fn report_piece
      (rule : PieceRule) (octets : Int) (written : Result IOError Unit) (report : Report)
    : Report =
  record_after (after_piece rule octets written report)

fn record_after (after : AfterPiece) : Report =
  match after {
    GoesOn report ↦ report;
    Ends _ ↦ said_enough
  }
```

## Using it

Start with `no_report`, pass the record through each step, and end with
`finish`.

```ken example
proc greet_all
      (names : List Bytes) (report : Report)
    : HostIO NoAccess ExitCode
    visits [Console] =
  match names {
    Nil ↦ finish NoAccess b"greet" report;
    Cons name rest ↦
      host_bind
        NoAccess
        Report
        ExitCode
        (match name {
          b"" ↦ complain NoAccess b"greet" b"a name is empty" report;
          _ ↦ put_text NoAccess (bytes_concat name b"\n") report
        })
        (λlater. greet_all rest later)
  }
```

`finish_early` ends a run that an option has ended, with the text of `--help`
or with a refusal.

**`put_text` or `put_piece`.** After `put_text` a tool goes on, also if the reader
of a pipe has gone. That is right where the output is not the work: `chown -v`
still changes the files that are left. A loop that reads and writes needs
`put_piece`:

```ken example
const lost_piece_ends : PieceRule = MkPieceRule 4096 b"write error"

proc write_each
      (pieces : List Bytes) (report : Report)
    : HostIO NoAccess ExitCode
    visits [Console] =
  match pieces {
    Nil ↦ finish NoAccess b"pieces" report;
    Cons piece rest ↦
      host_bind
        NoAccess
        Sent
        ExitCode
        (put_piece NoAccess b"pieces" lost_piece_ends piece report)
        (λsent.
          match sent {
            RunEnds last ↦ finish NoAccess b"pieces" last;
            StillOpen later ↦ write_each rest later
          })
  }
```

**Tools that write line by line.** `sha256sum` and `wc` go on after a lost line, so
that later files that cannot be read are still named. They write with
`losses_never_end`, and end with `finish_without_reason`, or after an option with
`finish_early_without_reason`. The run still ends at once if the reader of a pipe has
gone.

**Codes other than 1.** `finish_with`, `stop_with` and `finish_early_with` take the
code for a failure. `finish_with` also takes the code for a run without one. So
`printenv` exits with 2 if its output is lost, and otherwise with 1 if a name is
not set.

## Laws & proofs

A message or lost output gives the failure code, whatever it is, and no later
message, warning or write takes it back. This holds for a record that is passed on
from step to step. So a run that does that and ends with its other code has
written no message but warnings, and lost no output.

If the reader of a pipe has gone, nothing is left to say about it at the end.

```ken
pub proof message_fails for report_code_with
      (code : UInt8) (otherwise : ExitCode) (report : Report)
    : Equal ExitCode
        (report_code_with code otherwise (report_message report))
        (ExitCode.Failure code) =
  match report {
    MkReport _ _ _ ↦ Refl
  }

pub proof silent_failure_fails for report_code_with
      (code : UInt8) (otherwise : ExitCode) (report : Report)
    : Equal ExitCode
        (report_code_with code otherwise (report_failure report))
        (ExitCode.Failure code) =
  match report {
    MkReport _ _ _ ↦ Refl
  }

pub proof lost_line_fails for report_code_with
      (code : UInt8) (otherwise : ExitCode) (cause : IOError) (report : Report)
    : Equal ExitCode
        (report_code_with code otherwise (report_write (Err IOError Unit cause) report))
        (ExitCode.Failure code) =
  lost_write_fails code otherwise (is_broken_pipe cause) cause report

theorem lost_write_fails
      (code : UInt8)
      (otherwise : ExitCode)
      (reader_gone : Bool)
      (cause : IOError)
      (report : Report)
    : Equal ExitCode
        (report_code_with code otherwise (lost_write reader_gone cause report))
        (ExitCode.Failure code) =
  match reader_gone {
    True ↦ Refl;
    False ↦
      match report {
        MkReport failed _ _ ↦
          match failed {
            True ↦ Refl;
            False ↦ Refl
          }
      }
  }

pub proof write_keeps_failure for report_code_with
      (code : UInt8) (otherwise : ExitCode) (written : Result IOError Unit) (report : Report)
    : Equal ExitCode (report_code_with code otherwise report) (ExitCode.Failure code)
      → Equal ExitCode
        (report_code_with code otherwise (report_write written report))
        (ExitCode.Failure code) =
  match written {
    Ok _ ↦ λfailed_before. failed_before;
    Err cause ↦ λ_. lost_write_fails code otherwise (is_broken_pipe cause) cause report
  }

pub proof lost_piece_fails for report_code_with
      (code : UInt8)
      (otherwise : ExitCode)
      (rule : PieceRule)
      (octets : Int)
      (cause : IOError)
      (report : Report)
    : Equal ExitCode
        (report_code_with
          code
          otherwise
          (report_piece rule octets (Err IOError Unit cause) report))
        (ExitCode.Failure code) =
  after_lost_piece code otherwise rule cause (with_octets octets report) (is_broken_pipe cause)

pub proof piece_keeps_failure for report_code_with
      (code : UInt8)
      (otherwise : ExitCode)
      (rule : PieceRule)
      (octets : Int)
      (written : Result IOError Unit)
      (report : Report)
    : Equal ExitCode (report_code_with code otherwise report) (ExitCode.Failure code)
      → Equal ExitCode
        (report_code_with code otherwise (report_piece rule octets written report))
        (ExitCode.Failure code) =
  match written {
    Ok _ ↦
      match report {
        MkReport _ _ _ ↦ λfailed_before. failed_before
      };
    Err cause ↦
      λ_. (proof lost_piece_fails for report_code_with) code otherwise rule octets cause report
  }

theorem after_lost_piece
      (code : UInt8)
      (otherwise : ExitCode)
      (rule : PieceRule)
      (cause : IOError)
      (report : Report)
      (reader_gone : Bool)
    : Equal ExitCode
        (report_code_with
          code
          otherwise
          (record_after (after_loss reader_gone rule cause report)))
        (ExitCode.Failure code) =
  match reader_gone {
    True ↦ Refl;
    False ↦
      lost_piece_case
        code
        otherwise
        rule
        cause
        (lost_write False cause report)
        (lost_write_fails code otherwise False cause report)
  }

theorem lost_piece_case
      (code : UInt8)
      (otherwise : ExitCode)
      (rule : PieceRule)
      (cause : IOError)
      (report : Report)
    : Equal ExitCode (report_code_with code otherwise report) (ExitCode.Failure code)
      → Equal ExitCode
        (report_code_with code otherwise (record_after (lost_piece rule cause report)))
        (ExitCode.Failure code) =
  match rule {
    MkPieceRule limit words ↦
      match report {
        MkReport failed lost octets ↦
          match leq_int limit octets {
            True ↦ λ_. Refl;
            False ↦ λfailed_before. failed_before
          }
      }
  }

pub proof warning_keeps_failure for report_code_with
      (code : UInt8) (otherwise : ExitCode) (report : Report)
    : Equal ExitCode (report_code_with code otherwise report) (ExitCode.Failure code)
      → Equal ExitCode
        (report_code_with code otherwise (report_warning report))
        (ExitCode.Failure code) =
  match report {
    MkReport failed lost _ ↦
      match failed {
        True ↦ λ_. Refl;
        False ↦
          match lost {
            NoneLost ↦ λfailed_before. failed_before;
            LostWithReason _ ↦ λ_. Refl;
            LostWithoutReason ↦ λ_. Refl
          }
      }
  }

pub proof nothing_failed for report_code_with
      (code : UInt8) (otherwise : ExitCode)
    : Equal ExitCode (report_code_with code otherwise no_report) otherwise =
  Refl

pub proof gone_reader_is_not_reported for report_problem
      (cause : IOError) (report : Report) (gone : Equal Bool (is_broken_pipe cause) True)
    : Equal
        (Option Bytes)
        (report_problem (report_write (Err IOError Unit cause) report))
        (None Bytes) =
  cong
    Bool
    (Option Bytes)
    (is_broken_pipe cause)
    True
    (λreader_gone. report_problem (lost_write reader_gone cause report))
    gone

pub proof gone_reader_of_a_piece_is_not_reported for report_problem
      (rule : PieceRule)
      (octets : Int)
      (cause : IOError)
      (report : Report)
      (gone : Equal Bool (is_broken_pipe cause) True)
    : Equal
        (Option Bytes)
        (report_problem (report_piece rule octets (Err IOError Unit cause) report))
        (None Bytes) =
  cong
    Bool
    (Option Bytes)
    (is_broken_pipe cause)
    True
    (λreader_gone.
      report_problem
        (record_after (after_loss reader_gone rule cause (with_octets octets report))))
    gone
```

## Design notes

**The constructor is private, and `no_report` is not.** A tool gets a record
only from `no_report` and from the steps, and each step keeps the failures of
the record that it is given. But nothing makes a tool pass the record on. One
that begins again with `no_report` forgets what has failed, and can end with 0
after a message. The type does not prevent it, so it is for the tool to do
right, and for its tests to show.

**One record for both kinds of output.** A message sets the count of octets back,
and `finish` ends every run. Two values that a tool always has to pass on together
would be one more thing to forget.

**The number in `PieceRule` comes from GNU's buffer.** Its tools collect 4,096
octets and notice a loss when they write them out. `head` and `tail` then stop at
4,096 octets, `cut` and `tr` only above that, and the words before the reason
differ too. So both are given by the tool.

**A reader that has gone is a failure without a message.** GNU's tools are ended by
SIGPIPE there and say nothing. Ken ignores that signal, so the tool ends by itself,
with its failure code.

**A message that cannot be written changes nothing.** Standard error is the last
place to say something, and the exit code says it already.

## References

- [`Capability.System.ErrorText`](../System/ErrorText.ken.md) decides which
  reason is reported for lost output, and has the laws about it.
- [Exit
  status](https://www.gnu.org/software/coreutils/manual/html_node/Exit-status.html):
  the GNU coreutils manual; what the codes of the tools mean.

## Trust & derivation

All declarations are transparent checked terms. The procedures visit `Console`
and nothing else, and they are generic over the authority of the program. The
package adds no postulate and no primitive, so its `trusted_base()` delta is
empty. Among the consumers are `examples/id`, `examples/printenv` with two
codes of its own, `examples/cut` with output in pieces,
[`Capability.System.Accounts`](../System/Accounts.ken.md) and
[`Capability.Filesystem.OwnerChange`](../Filesystem/OwnerChange.ken.md).
