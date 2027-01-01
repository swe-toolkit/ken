# `unexpand`: convert spaces to tabs

`unexpand [-a] [-t N] [--first-only] [FILE...]` writes the FILEs to stdout
with runs of blanks converted to tabs, as GNU `unexpand` 9.7 does with
`LC_ALL=C`. The tab stops are N columns apart, 8 when `-t` is absent. Only
the blanks at the start of a line are converted, unless `-a` or `-t` asks
for all of them. With no FILE, or where FILE is `-`, it reads standard
input. Run it from the filesystem grant root:

```sh
ken run examples/unexpand/unexpand.ken.md -- \
  [-a] [-t N] [--first-only] [FILE...]
```

The conversion is the catalog's `unexpand_step` and `unexpand_finish` from
`Data.Text.Unexpand` (spec §81). This file reads the options and the input
and writes the result; it does no column arithmetic.

## Contents

1. [What the output satisfies](#what-the-output-satisfies)
2. [The entry point](#the-entry-point)
3. [Options and operands](#options-and-operands)
4. [The tab size](#the-tab-size)
5. [Converting the operands](#converting-the-operands)
6. [Reading a file](#reading-a-file)
7. [Output and messages](#output-and-messages)
8. [Exit codes](#exit-codes)
9. [Divergences from GNU](#divergences-from-gnu)
10. [Authoring findings](#authoring-findings)

## What the output satisfies

`Data.Text.Unexpand` proves these laws of the two functions the tool calls:

- `unexpand_round_trip`: expanding the output gives the expansion of the
  input, so no line changes the columns its text stands in. The law takes
  facts about the bytes HT and SP as premises, which the kernel cannot
  compute, and this file does not discharge them.
- `unexpand_chunked`: stepping two chunks in turn gives what one step over
  both gives. So it does not matter where a read ends, or where one FILE
  ends and the next begins.

A run of SPs is written only when it reaches a tab stop or ends. The state
between two chunks holds the SPs still undecided, and `unexpand_finish`
writes them after the last input.

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. It also
[builds natively](#authoring-findings).

`main` reads all the options before it opens a file. It builds the tab size
once, and every chunk of every input is converted with it.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.Report (Report, complain, failure, finish, no_report, report_write)

import Capability.System.ErrorText
  (errno_text, io_error_errno, io_error_text, resource_io_error)

import Capability.System.IO
  (Again,
    Done,
    InputChunk,
    InputEnd,
    InputFailed,
    InputOctets,
    Turn,
    loop_doublings,
    readNextChunk,
    readStdinChunk,
    repeat_turns)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resource_as_error,
    resource_bracket_end,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (DecEq_instance_UInt8, bool_or, leq_nat)

import Data.Collections.Derived (contains)

import Data.Numeric.Binary (BinNat, BinOf, BinZero, bin_of_digits, bin_width, nat_of_bin)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.OperandQuote (quote_operand_list)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.Unexpand
  (MkUnexpandStep, UnexpandState, UnexpandStep, unexpand_finish, unexpand_start, unexpand_step)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation (MkSettings False False (None BinNat)) argv {
            Usage ↦ refuse b"usage: unexpand [-a] [-t N] [--first-only] [FILE...]";
            BadSize message ↦ refuse message;
            Run all size operands ↦
              convert_all
                cap
                (unexpand_step all (nat_of_bin size))
                (MkProgress unexpand_start (MkOutput 0 no_report))
                (or_stdin operands)
          }
      }
  }

fn or_stdin (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes (t "-") (Nil Bytes);
    Cons _ _ ↦ operands
  }
```

## Options and operands

`-a` or `--all` converts every run of blanks. `-t N`, `-tN` or `--tabs=N`
sets the tab size, and also converts every run. `--first-only` goes back to
the blanks at the start of a line, wherever it stands. `-a` and `-t` may
share one cluster, such as `-at4`; what follows the `t` is N. Options may
come before or after the operands. After `--` every argument is an operand,
and a lone `-` is one anywhere.

The arguments are read in order, and the first one refused is the one
reported. A size of zero is reported last, when every argument has been
accepted, as GNU does.

```ken
-- BadSize holds the message to print. Run holds whether every run of blanks
-- is converted, the tab size and the operands.
data Invocation = Usage | BadSize Bytes | Run Bool BinNat (List Bytes)

-- Whether -a was given, whether --first-only was, and the size after -t.
data Settings = MkSettings Bool Bool (Option BinNat)

fn invocation (settings : Settings) (argv : List Bytes) : Invocation =
  match argv {
    Nil ↦ settled settings (Nil Bytes);
    Cons first rest ↦
      match bytes_to_list first {
        Nil ↦ with_operand first (invocation settings rest);
        Cons dash letters ↦
          match is_byte (45 : Int) dash {
            False ↦ with_operand first (invocation settings rest);
            True ↦
              match letters {
                Nil ↦ with_operand first (invocation settings rest);
                Cons letter name ↦
                  match is_byte (45 : Int) letter {
                    False ↦ with_letters settings letters rest;
                    True ↦ with_name settings name rest
                  }
              }
          }
      }
  }

fn with_operand (operand : Bytes) (later : Invocation) : Invocation =
  match later {
    Usage ↦ Usage;
    BadSize message ↦ BadSize message;
    Run all size operands ↦ Run all size (Cons Bytes operand operands)
  }

fn with_letters (settings : Settings) (letters : List UInt8) (rest : List Bytes) : Invocation =
  match letters {
    Nil ↦ invocation settings rest;
    Cons letter more ↦
      match is_byte (97 : Int) letter {
        True ↦ with_letters (with_all settings) more rest;
        False ↦
          match is_byte (116 : Int) letter {
            False ↦ Usage;
            True ↦
              match more {
                Cons _ _ ↦ with_size settings more rest;
                Nil ↦
                  match rest {
                    Nil ↦ Usage;
                    Cons value later ↦ with_size settings (bytes_to_list value) later
                  }
              }
          }
      }
  }

-- `name` is what follows the two dashes.
fn with_name (settings : Settings) (name : List UInt8) (rest : List Bytes) : Invocation =
  match name {
    Nil ↦ settled settings rest;
    Cons _ _ ↦
      match equals (t "all") name {
        True ↦ invocation (with_all settings) rest;
        False ↦
          match equals (t "first-only") name {
            True ↦ invocation (with_first_only settings) rest;
            False ↦
              match after (bytes_to_list (t "tabs=")) name {
                Some value ↦ with_size settings value rest;
                None ↦ Usage
              }
          }
      }
  }

fn with_all (settings : Settings) : Settings =
  match settings {
    MkSettings _ first_only size ↦ MkSettings True first_only size
  }

fn with_first_only (settings : Settings) : Settings =
  match settings {
    MkSettings all _ size ↦ MkSettings all True size
  }

fn with_size (settings : Settings) (value : List UInt8) (rest : List Bytes) : Invocation =
  match settings {
    MkSettings all first_only earlier ↦
      match earlier {
        Some _ ↦ Usage;
        None ↦
          match size_argument value {
            Unsupported ↦ Usage;
            Refused message ↦ BadSize message;
            Size size ↦ invocation (MkSettings all first_only (Some BinNat size)) rest
          }
      }
  }

fn settled (settings : Settings) (operands : List Bytes) : Invocation =
  match settings {
    MkSettings all first_only chosen ↦
      match chosen {
        None ↦ Run (unless first_only all) default_size operands;
        Some size ↦
          match size {
            BinZero ↦ BadSize (t "unexpand: tab size cannot be 0");
            BinOf _ ↦ Run (unless first_only True) size operands
          }
      }
  }

fn unless (first_only : Bool) (all : Bool) : Bool =
  match first_only {
    True ↦ False;
    False ↦ all
  }

-- What follows `prefix` in `text`, or None if `text` does not start with it.
fn after (prefix : List UInt8) (text : List UInt8) : Option (List UInt8) =
  match prefix {
    Nil ↦ Some (List UInt8) text;
    Cons p more ↦
      match text {
        Nil ↦ None (List UInt8);
        Cons c rest ↦
          match is_byte (uint8_to_int p) c {
            False ↦ None (List UInt8);
            True ↦ after more rest
          }
      }
  }

fn equals (word : Bytes) (text : List UInt8) : Bool =
  match after (bytes_to_list word) text {
    None ↦ False;
    Some rest ↦
      match rest {
        Nil ↦ True;
        Cons _ _ ↦ False
      }
  }

fn is_byte (code : Int) (octet : UInt8) : Bool = eq_int (uint8_to_int octet) code
```

## The tab size

N is one or more decimal digits with a value of at least 1 and below 2^63;
leading zeros are allowed. `bin_of_digits` from `Data.Numeric.Binary` reads
the digits, and its value law says that the result is their decimal value.
A value is 2^63 or more exactly when its `bin_width` is at least 64.

To GNU, N may also be a list of tab stops: `,` and the blanks separate
them, and `/` or `+` may stand before a number. The tool supports none of
these, so an N that holds one gets the usage line, unless it also holds an
invalid character or starts with a number that is too large. Any other octet
that is not a digit is refused with GNU's message, which quotes N from the
first such octet on. A number that is too large as well gets both messages,
in GNU's order. The quoting is `quote_operand_list` from
`Data.Text.OperandQuote`.

```ken
data SizeArgument = Unsupported | Refused Bytes | Size BinNat

fn size_argument (value : List UInt8) : SizeArgument =
  let
    digits = leading_digits value;
    invalid = from_invalid value
  in
    match too_large (bin_of_digits digits) {
      True ↦
        match invalid {
          Nil ↦ Refused (too_large_message digits);
          Cons _ _ ↦
            Refused
              (bytes_concat
                (too_large_message digits)
                (bytes_concat (t "\n") (invalid_message invalid)))
        };
      False ↦
        match invalid {
          Cons _ _ ↦ Refused (invalid_message invalid);
          Nil ↦
            match only_digits value {
              False ↦ Unsupported;
              True ↦ Size (bin_of_digits digits)
            }
        }
    }

fn too_large (size : BinNat) : Bool = leq_nat sixty_four (bin_width size)

fn too_large_message (digits : List UInt8) : Bytes =
  bytes_concat
    (t "unexpand: tab stop is too large ")
    (list_to_bytes (quote_operand_list digits))

fn invalid_message (invalid : List UInt8) : Bytes =
  bytes_concat
    (t "unexpand: tab size contains invalid character(s): ")
    (list_to_bytes (quote_operand_list invalid))

fn leading_digits (value : List UInt8) : List UInt8 =
  match value {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_digit c {
        False ↦ Nil UInt8;
        True ↦ Cons UInt8 c (leading_digits rest)
      }
  }

-- `value` from its first octet that neither is a digit nor belongs to a list
-- of tab stops.
fn from_invalid (value : List UInt8) : List UInt8 =
  match value {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_digit c {
        True ↦ from_invalid rest;
        False ↦
          match contains UInt8 DecEq_instance_UInt8 c (bytes_to_list (t ", \t/+")) {
            True ↦ from_invalid rest;
            False ↦ value
          }
      }
  }

-- Whether `value` is one or more digits.
fn only_digits (value : List UInt8) : Bool =
  match value {
    Nil ↦ False;
    Cons c rest ↦
      match is_digit c {
        False ↦ False;
        True ↦
          match rest {
            Nil ↦ True;
            Cons _ _ ↦ only_digits rest
          }
      }
  }

fn is_digit (c : UInt8) : Bool =
  match leq_int (48 : Int) (uint8_to_int c) {
    False ↦ False;
    True ↦ leq_int (uint8_to_int c) (57 : Int)
  }

const default_size : BinNat = bin_of_digits (bytes_to_list (t "8"))

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)
```

`unexpand_step` takes the size as a `Nat`, which `nat_of_bin` builds with
one cell for each column. A size below 2^63 that is too large to build does
not finish, on any input.

## Converting the operands

The operands are one input. `convert_all` passes the state each operand
leaves to the next one and calls `unexpand_finish` once, after the last. An
operand that cannot be read is reported on stderr, the ones after it are
still converted, and the run exits with 1. The state it leaves is that of
the octets read from it before the failure: for a file that does not open,
the state it was given.

```ken
-- The state after the last octet read, and what became of the output.
data Progress = MkProgress UnexpandState Output

-- Unreadable also holds the reason to print. Halted: standard output has ended
-- the run.
data Outcome = Converted Progress | Unreadable Progress Bytes | Halted Report

proc convert_all
      (cap : Cap ReadOnly)
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (progress : Progress)
      (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦
      match progress {
        MkProgress state output ↦
          host_bind
            ReadOnly
            (Result Report Output)
            ExitCode
            (put (unexpand_finish state) output)
            (λsent. finish ReadOnly b"unexpand" (sent_report sent))
      };
    Cons operand rest ↦
      host_bind
        ReadOnly
        Outcome
        ExitCode
        (convert_operand cap step progress operand)
        (λoutcome.
          match outcome {
            Halted report ↦ finish ReadOnly b"unexpand" report;
            Converted next ↦ convert_all cap step next rest;
            Unreadable (MkProgress state (MkOutput _ report)) why ↦
              host_bind
                ReadOnly
                Report
                ExitCode
                (complain ReadOnly b"unexpand" (unreadable_message operand why) report)
                (λreported. convert_all cap step (MkProgress state (MkOutput 0 reported)) rest)
          })
  }

proc convert_operand
      (cap : Cap ReadOnly)
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (progress : Progress)
      (operand : Bytes)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  match equals (t "-") (bytes_to_list operand) {
    True ↦ convert_source step (readStdinChunk ReadOnly) progress;
    False ↦ convert_file cap step progress operand
  }
```

`convert_source` reads a file or standard input chunk by chunk, with `repeat_turns`
from `Capability.System.IO`. `convert_chunk` writes what a chunk gives before the
next is read, so memory does not grow with the input. A second `-` finds standard
input at its end and adds nothing.

The loop makes at most 2^54 reads. Past that the input would be reported with
`File too large`, and the exit code would be 1. No real run gets there. Under
`ken run` a read of a single octet took 0.09 seconds of processor time, so the
bound is over 50 million years away.

```ken
-- `source` reads the next chunk.
proc convert_source
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (source : HostIO ReadOnly InputChunk)
      (progress : Progress)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Turn Progress Outcome)
    Outcome
    (repeat_turns ReadOnly Progress Outcome (convert_chunk step source) loop_doublings progress)
    (λturn.
      host_pure
        ReadOnly
        Outcome
        (match turn {
          Done outcome ↦ outcome;
          Again reached ↦ Unreadable reached file_too_large
        }))

proc convert_chunk
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (source : HostIO ReadOnly InputChunk)
      (progress : Progress)
    : HostIO ReadOnly (Turn Progress Outcome)
    visits [FS, Console] =
  match progress {
    MkProgress state output ↦
      host_bind
        ReadOnly
        InputChunk
        (Turn Progress Outcome)
        source
        (λchunk.
          match chunk {
            InputEnd ↦ done (Converted progress);
            InputFailed e ↦ done (Unreadable progress (resource_reason e));
            InputOctets octets ↦
              match step state (bytes_to_list octets) {
                MkUnexpandStep emitted carried ↦
                  host_bind
                    ReadOnly
                    (Result Report Output)
                    (Turn Progress Outcome)
                    (put emitted output)
                    (λsent.
                      match sent {
                        Err report ↦ done (Halted report);
                        Ok next ↦
                          host_pure
                            ReadOnly
                            (Turn Progress Outcome)
                            (Again Progress Outcome (MkProgress carried next))
                      })
              }
          })
  }

fn done (outcome : Outcome) : HostIO ReadOnly (Turn Progress Outcome) =
  host_pure ReadOnly (Turn Progress Outcome) (Done Progress Outcome outcome)

-- The size of the buffer for a file.
const chunk_capacity : Int = 4096
```

## Reading a file

A file is opened for reading and read in order, with `readNextChunk` through a
4096-octet buffer. So FILE may also be a pipe or a terminal. `withResource` and
`withBuffer` release the file and the buffer. When a release fails, they return
the error of the body that ran, but not its value. The state and the
record of lost output must survive a failed release, so each body here returns
its `Outcome` as its error, with `resource_as_error` from
`Capability.System.Resource`.

```ken
proc convert_file
      (cap : Cap ReadOnly)
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (progress : Progress)
      (path : Bytes)
    : HostIO ReadOnly Outcome
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Result FileError (ResourceBracketResult Outcome Outcome))
    Outcome
    (withResource
      ReadOnly
      Outcome
      Outcome
      cap
      path
      ResourceOpenMode.ResourceRead
      (convert_open step progress))
    (λopened.
      host_pure
        ReadOnly
        Outcome
        (match opened {
          Err (MkFileError _ _ cause) ↦ Unreadable progress (io_error_text cause);
          Ok bracket ↦ bracket_outcome progress bracket
        }))

proc convert_open
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (progress : Progress)
      (file : Resource ResourceKind.FsHandle)
    : HostIO ReadOnly (ResourceBodyResult Outcome Outcome)
    visits [FS, Console] =
  resource_as_error
    ReadOnly
    Outcome
    (host_bind
      ReadOnly
      (Result ResourceError (ResourceBracketResult Outcome Outcome))
      Outcome
      (withBuffer
        ReadOnly
        Outcome
        Outcome
        chunk_capacity
        (λbuffer.
          resource_as_error
            ReadOnly
            Outcome
            (convert_source step (readNextChunk ReadOnly file buffer) progress)))
      (λbuffered.
        host_pure
          ReadOnly
          Outcome
          (match buffered {
            Err e ↦ Unreadable progress (resource_reason e);
            Ok bracket ↦ bracket_outcome progress bracket
          })))

-- `before` is the progress the file was given. It is used only for a release
-- error without the body's outcome, which cannot happen here: every body
-- returns its outcome as an error.
fn bracket_outcome
      (before : Progress) (bracket : ResourceBracketResult Outcome Outcome)
    : Outcome =
  match resource_bracket_end Outcome bracket {
    ResourceReleased outcome ↦ outcome;
    ResourceNoValue e ↦ Unreadable before (resource_reason e);
    ResourceUnreleased outcome e ↦ unreleased outcome (resource_reason e)
  }

-- As in GNU, a failed release is reported in place of a failed read.
fn unreleased (outcome : Outcome) (why : Bytes) : Outcome =
  match outcome {
    Converted progress ↦ Unreadable progress why;
    Unreadable progress _ ↦ Unreadable progress why;
    Halted report ↦ Halted report
  }
```

## Output and messages

An input that cannot be read prints `unexpand: NAME: REASON`, GNU's message.
REASON is the C library's text for the error the host gave. NAME is quoted
by `shell_escape_bytes` from `Data.Text.ShellEscape`, as GNU quotes a name
in its messages: bare when it needs no quotes, so `nope` stays `nope` and
`a b` becomes `'a b'`.

Output that cannot be written is recorded with `Capability.Process.Report`, and the
run goes on, so later inputs that cannot be read are still named. The end of the
run prints `unexpand: write error: REASON`, without the reason if a message came
after the last lost output. GNU collects its output in 4096 octets. When more
than that is lost at once, it reports the loss and ends the run there. So the
tool counts the octets since the last message. If the reader of a pipe has gone,
the run ends at once.

```ken
-- The octets written since the last message, and what has failed so far.
data Output = MkOutput Int Report

-- Writes to stdout. An error is the record with which the run ends now. Empty
-- output is not written, so it cannot fail.
proc put
      (octets : List UInt8) (output : Output)
    : HostIO ReadOnly (Result Report Output)
    visits [Console] =
  match octets {
    Nil ↦ host_pure ReadOnly (Result Report Output) (Ok Report Output output);
    Cons _ _ ↦ put_text (list_to_bytes octets) output
  }

proc put_text
      (text : Bytes) (output : Output)
    : HostIO ReadOnly (Result Report Output)
    visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    (Result Report Output)
    (host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      host_pure
        ReadOnly
        (Result Report Output)
        (match output {
          MkOutput before report ↦
            recorded (add_int before (bytes_length text)) written (report_write written report)
        }))

fn recorded
      (total : Int) (written : Result IOError Unit) (report : Report)
    : Result Report Output =
  match written {
    Ok _ ↦ Ok Report Output (MkOutput total report);
    Err cause ↦
      match bool_or (is_broken_pipe cause) (leq_int 4097 total) {
        True ↦ Err Report Output report;
        False ↦ Ok Report Output (MkOutput total report)
      }
  }

fn is_broken_pipe (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some errno ↦ eq_int errno 32
  }

fn sent_report (sent : Result Report Output) : Report =
  match sent {
    Err report ↦ report;
    Ok (MkOutput _ report) ↦ report
  }

-- Writes the message, which can have two lines, to stderr and exits with 1.
proc refuse (message : Bytes) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (host_console
      ReadOnly
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message b"\n")))
    (λ_. host_pure ReadOnly ExitCode failure)

fn unreadable_message (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (shell_escape_bytes name) (bytes_concat b": " why)

-- A host error and a failed release carry the host's IOError; every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ t "Unrecognized error"
  }

const file_too_large : Bytes = errno_text 27

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every input was read and converted.
- **1:** An option or a tab size was refused, and nothing was converted; or
  an input could not be read, and the others were converted; or output could
  not be written. Stderr says which.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Tab lists.** One tab size is supported. A list such as `-t 2,4`, a
  second `-t`, the prefixes `/` and `+`, and the old form `-4` print the
  usage line and exit 1. So does `-t ''`, which GNU takes as `-a`.
- **Other options** print the usage line and exit 1, where GNU names an
  unknown option and exits 1. GNU accepts `--tabs N` with a space, shortened
  long names such as `--tab=4`, `--help` and `--version`; the tool does not.
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand, so `unexpand f -a` looks for a file `-a`.
- **Large sizes.** A size below 2^63 that is too large to build as a `Nat`
  does not finish. GNU stops with `memory exhausted`.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **An empty name** names the working directory to the host, so the tool prints
  `unexpand: '': Is a directory`. GNU prints `No such file or directory`.
- **Closed standard input** reads as empty, and the exit is 0. GNU prints
  `unexpand: -: Bad file descriptor` twice and exits 1.

## Authoring findings

- **A failed release drops the body's value.** `withResource` returns the
  body's error beside the release error, but not the body's value. A client
  that needs the value has to return it as an error, as `convert_file` does.
- **The tab size is unary.** `unexpand_step` takes it as a `Nat`, so a large
  size cannot be built. A binary size in the package would let any size GNU
  accepts work.
- **Long lines are slow.** `unexpand_step` works out the distance to the
  next stop from the column, one step for each column, for every octet. So
  the time for a line grows with the square of its width: on the catalog at
  `3ce2bbccd` with the debug build, a line of 500 columns took 63 s and one
  of 1000 was stopped after 75 s, on a busy machine where a short line took
  34 s. The test of the read boundary keeps its columns small with BS. The
  repair belongs to the package.
- **Copied code.** The options loop is copied from `examples/sort`, and `after`
  and `equals` from `examples/numfmt`. No catalog function matches a literal
  against an argument. The digits are read by `Data.Numeric.Binary` instead of
  the arithmetic in `examples/expand`.
- **The tool builds natively, and its memory is limited.** The resource profile that
  `ken native-build` is given fixes the memory of the program, and the program gives
  most of it back from one chunk of 4,096 octets to the next. With 65,536 nodes in
  each region it converts 607,997 octets of short lines. A single line holds up to
  16,224 octets with `-a`. A TAB needs more than a letter, and the program ends in a
  file with 1,454 of them in a row. It then prints `ken native trap: capacity
  exhausted: invocation nodes: limit 65536, requested 65537` and ends by SIGABRT. Up
  to there its output and exit code equal GNU's for 7 command lines: one and two
  FILEs, an empty one, a missing one, `-a`, `-t 4` and an N that is no number. The
  rows of this tool's test run it under `ken run` only, which has no such limit.
