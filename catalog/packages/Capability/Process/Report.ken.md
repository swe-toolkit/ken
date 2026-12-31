# The messages and the exit code of a tool

`Capability.Process.Report` is for a tool that goes on after a failure. It
writes output and messages, and gives a record of what has failed so far. The
tool passes the record on, and at the end it gives the exit code.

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
fails. It says what is wrong, goes on, and exits with 1 at the end. Two things
have to be kept until then: whether something failed, and whether a line of
output was lost, which is reported once. A tool that forgets either one exits
with 0 after a failure, and the script that called it goes on as if all were
well.

## Definition

The record is pure. `report_message` and `report_write` say what a message and a
write do to it, and `report_code` gives the exit code.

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
    write_error_text)

-- Whether something failed, and what became of the lines on standard output.
data Report = MkReport Bool LostOutput

export Report

pub const no_report : Report = MkReport False NoneLost

pub fn report_message (report : Report) : Report =
  match report {
    MkReport _ lost ↦ MkReport True (after_message lost)
  }

-- For a failure about which the user wants no message.

pub fn report_failure (report : Report) : Report =
  match report {
    MkReport _ lost ↦ MkReport True lost
  }

-- A warning is a message after which the run can still end with 0.

pub fn report_warning (report : Report) : Report =
  match report {
    MkReport failed lost ↦ MkReport failed (after_message lost)
  }

pub fn report_write (written : Result IOError Unit) (report : Report) : Report =
  match report {
    MkReport failed lost ↦ MkReport failed (after_write written lost)
  }

pub const failure : ExitCode = ExitCode.Failure 1

pub fn report_code (report : Report) : ExitCode =
  match report {
    MkReport failed lost ↦
      match failed {
        True ↦ failure;
        False ↦
          match lost {
            NoneLost ↦ ExitCode.Success;
            LostWithReason _ ↦ failure;
            LostWithoutReason ↦ failure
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
    (λwritten. host_pure a Report (report_write written report))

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

-- The end of the run: reports lost output, if there is any, and gives the exit code.

pub proc finish
      (a : Auth) (tool : Bytes) (report : Report)
    : HostIO a ExitCode
    visits [Console] =
  match report {
    MkReport _ lost ↦
      match write_error_text lost {
        None ↦ host_pure a ExitCode (report_code report);
        Some problem ↦
          host_bind
            a
            Report
            ExitCode
            (complain a tool problem report)
            (λlater. host_pure a ExitCode (report_code later))
      }
  }

pub proc stop (a : Auth) (tool : Bytes) (message : Bytes) : HostIO a ExitCode visits [Console] =
  host_bind
    a
    Report
    ExitCode
    (complain a tool message no_report)
    (λlater. host_pure a ExitCode (report_code later))

pub proc finish_early
      (a : Auth) (tool : Bytes) (ending : Ending)
    : HostIO a ExitCode
    visits [Console] =
  match ending {
    Refusal problem ↦ stop a tool problem;
    RefusalWith code problem ↦
      host_bind
        a
        Report
        ExitCode
        (complain a tool problem no_report)
        (λ_. host_pure a ExitCode code);
    OwnText text ↦ host_bind a Report ExitCode (put_text a text no_report) (finish a tool)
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

## Laws & proofs

A message or a lost line gives exit code 1, and no later message, warning or
write brings back the 0. This holds for a record that is passed on from step to
step. So a run that does that and ends with 0 has written no message but
warnings, and lost no output.

```ken
pub proof message_fails for report_code
      (report : Report)
    : Equal ExitCode (report_code (report_message report)) failure =
  match report {
    MkReport _ _ ↦ Proved
  }

pub proof silent_failure_fails for report_code
      (report : Report)
    : Equal ExitCode (report_code (report_failure report)) failure =
  match report {
    MkReport _ _ ↦ Proved
  }

pub proof lost_line_fails for report_code
      (cause : IOError) (report : Report)
    : Equal ExitCode (report_code (report_write (Err IOError Unit cause) report)) failure =
  match report {
    MkReport failed _ ↦
      match failed {
        True ↦ Proved;
        False ↦ Proved
      }
  }

pub proof write_keeps_failure for report_code
      (written : Result IOError Unit) (report : Report)
    : Equal ExitCode (report_code report) failure
      → Equal ExitCode (report_code (report_write written report)) failure =
  match report {
    MkReport failed lost ↦
      match failed {
        True ↦ λ_. Proved;
        False ↦
          match written {
            Ok _ ↦ λfailed_before. failed_before;
            Err _ ↦ λ_. Proved
          }
      }
  }

pub proof warning_keeps_failure for report_code
      (report : Report)
    : Equal ExitCode (report_code report) failure
      → Equal ExitCode (report_code (report_warning report)) failure =
  match report {
    MkReport failed lost ↦
      match failed {
        True ↦ λ_. Proved;
        False ↦
          match lost {
            NoneLost ↦ λfailed_before. failed_before;
            LostWithReason _ ↦ λ_. Proved;
            LostWithoutReason ↦ λ_. Proved
          }
      }
  }

pub proof nothing_failed for report_code
    : Equal ExitCode (report_code no_report) ExitCode.Success =
  Proved
```

## Design notes

**The constructor is private, and `no_report` is not.** A tool gets a record
only from `no_report` and from the steps, and each step keeps the failures of
the record that it is given. But nothing makes a tool pass the record on. One
that begins again with `no_report` forgets what has failed, and can end with 0
after a message. The type does not prevent it, so it is for the tool to do
right, and for its tests to show.

**The exit code is 1 for every failure.** Tools with other codes, such as `sort`
with its 2, need a record of their own.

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
empty. The consumers are `examples/id`, `examples/whoami`, `examples/groups`,
`examples/install`, [`Capability.System.Accounts`](../System/Accounts.ken.md)
and [`Capability.Filesystem.OwnerChange`](../Filesystem/OwnerChange.ken.md).
