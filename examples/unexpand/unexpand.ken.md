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
7. [Reading standard input](#reading-standard-input)
8. [Output and messages](#output-and-messages)
9. [Exit codes](#exit-codes)
10. [Divergences from GNU](#divergences-from-gnu)
11. [Authoring findings](#authoring-findings)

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

The program declares `program capabilities FS APartial`: it opens files for
reading under the working directory and cannot write files. It uses the
interpreter and makes no native parity claim.

`main` reads all the options before it opens a file. It builds the tab size
once, and every chunk of every input is converted with it.

```ken
program capabilities FS APartial

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, freeze)

import Capability.System.IO (readAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Numeric.Binary (BinNat, BinOf, BinZero, bin_of_digits, bin_width, nat_of_bin)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.OperandQuote (quote_operand_list)

import Data.Text.ShellEscape (shell_escape_bytes)

import Data.Text.Unexpand
  (MkUnexpandStep, UnexpandState, UnexpandStep, unexpand_finish, unexpand_start, unexpand_step)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation (MkSettings False False (None BinNat)) argv {
            Usage ↦
              complain
                (t "usage: unexpand [-a] [-t N] [--first-only] [FILE...]")
                (ExitCode.Failure 1);
            BadSize message ↦ complain message (ExitCode.Failure 1);
            Run all size operands ↦
              convert_all
                cap
                (unexpand_step all (nat_of_bin size))
                unexpand_start
                ExitCode.Success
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
          match one_of c (bytes_to_list (t ", \t/+")) {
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

fn one_of (c : UInt8) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match is_byte (uint8_to_int octet) c {
        True ↦ True;
        False ↦ one_of c rest
      }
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
-- Both states are the ones after the last octet read. Unreadable also holds
-- the reason to print.
data Outcome = Converted UnexpandState | Unreadable UnexpandState Bytes | WriteFailed

proc convert_all
      (cap : Cap APartial)
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (state : UnexpandState)
      (code : ExitCode)
      (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦
      host_bind
        APartial
        Bool
        ExitCode
        (put (unexpand_finish state))
        (λwritten. host_pure APartial ExitCode (if_written written code));
    Cons operand rest ↦
      host_bind
        APartial
        Outcome
        ExitCode
        (convert_operand cap step state operand)
        (λoutcome.
          match outcome {
            WriteFailed ↦ host_pure APartial ExitCode write_failed;
            Converted next ↦ convert_all cap step next code rest;
            Unreadable next why ↦
              host_bind
                APartial
                Bool
                ExitCode
                (report (unreadable_message operand why))
                (λreported.
                  match reported {
                    False ↦ host_pure APartial ExitCode write_failed;
                    True ↦ convert_all cap step next (ExitCode.Failure 1) rest
                  })
          })
  }

proc convert_operand
      (cap : Cap APartial)
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (state : UnexpandState)
      (operand : Bytes)
    : HostIO APartial Outcome
    visits [FS, Console] =
  match equals (t "-") (bytes_to_list operand) {
    True ↦ convert_source step stdin_chunk source_doublings (0 : Int) state too_long;
    False ↦ convert_file cap step state operand
  }
```

`convert_source` reads a file or standard input chunk by chunk. It writes
what a chunk gives before it reads the next, so memory does not grow with
the input. The loop is structural recursion on a closed depth, as in
`Capability.System.IO.readRange`: each level runs the level below it twice,
so 54 levels make at most `2^54` reads. Each read returns at least one octet
before the end, so an input shorter than `2^54` octets is always read whole.

```ken
data Chunk = Octets Bytes | EndOfInput | ReadFailed Bytes

-- `source` reads the chunk at an offset.
proc convert_source
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (source : Int → HostIO APartial Chunk)
      (depth : Nat)
      (offset : Int)
      (state : UnexpandState)
      (next : Int → UnexpandState → HostIO APartial Outcome)
    : HostIO APartial Outcome
    visits [FS, Console] =
  match depth {
    Suc half ↦
      convert_source
        step
        source
        half
        offset
        state
        (λreached carried. convert_source step source half reached carried next);
    Zero ↦
      host_bind
        APartial
        Chunk
        Outcome
        (source offset)
        (λchunk.
          match chunk {
            EndOfInput ↦ host_pure APartial Outcome (Converted state);
            ReadFailed why ↦ host_pure APartial Outcome (Unreadable state why);
            Octets octets ↦
              match step state (bytes_to_list octets) {
                MkUnexpandStep emitted carried ↦
                  host_bind
                    APartial
                    Bool
                    Outcome
                    (put emitted)
                    (λwritten.
                      match written {
                        False ↦ host_pure APartial Outcome WriteFailed;
                        True ↦ next (add_int offset (bytes_length octets)) carried
                      })
              }
          })
  }

-- Reached only after 2^54 reads.
fn too_long (_offset : Int) (state : UnexpandState) : HostIO APartial Outcome =
  host_pure APartial Outcome (Unreadable state (t "File too large"))

const source_doublings : Nat = mul six (Suc (Suc (Suc six)))

const six : Nat = Suc (Suc four)

-- The octets asked for in one read.
const chunk_capacity : Int = 4096
```

## Reading a file

A file is opened for reading and read with `readAt` through a 4096-octet
buffer. `withResource` and `withBuffer` release the file and the buffer.
When a release fails, they return the error of the body that ran, but not
its value. The state must survive a failed release, so each body here
returns its `Outcome` as its error, whether it succeeded or not.

```ken
proc convert_file
      (cap : Cap APartial)
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (state : UnexpandState)
      (path : Bytes)
    : HostIO APartial Outcome
    visits [FS, Console] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Outcome Outcome))
    Outcome
    (withResource
      APartial
      Outcome
      Outcome
      cap
      path
      ResourceOpenMode.ResourceRead
      (convert_open step state))
    (λopened.
      host_pure
        APartial
        Outcome
        (match opened {
          Err (MkFileError _ _ cause) ↦ Unreadable state (reason cause);
          Ok bracket ↦ bracket_outcome state bracket
        }))

proc convert_open
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (state : UnexpandState)
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult Outcome Outcome)
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult Outcome Outcome))
    (ResourceBodyResult Outcome Outcome)
    (withBuffer APartial Outcome Outcome chunk_capacity (convert_buffered step state file))
    (λbuffered.
      host_pure
        APartial
        (ResourceBodyResult Outcome Outcome)
        (ResourceBodyErr
          Outcome
          Outcome
          (match buffered {
            Err e ↦ Unreadable state (resource_reason e);
            Ok bracket ↦ bracket_outcome state bracket
          })))

proc convert_buffered
      (step : UnexpandState → List UInt8 → UnexpandStep)
      (state : UnexpandState)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
    : HostIO APartial (ResourceBodyResult Outcome Outcome)
    visits [FS, Console] =
  host_bind
    APartial
    Outcome
    (ResourceBodyResult Outcome Outcome)
    (convert_source step (file_chunk file buffer) source_doublings (0 : Int) state too_long)
    (λoutcome.
      host_pure
        APartial
        (ResourceBodyResult Outcome Outcome)
        (ResourceBodyErr Outcome Outcome outcome))

proc file_chunk
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle) (offset : Int)
    : HostIO APartial Chunk
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError ReadProgress)
    Chunk
    (readAt APartial file offset buffer (MkBufferWindow (0 : Int) chunk_capacity))
    (λobserved.
      match observed {
        Err e ↦ host_pure APartial Chunk (ReadFailed (resource_reason e));
        Ok ReadProgress.ReadEof ↦ host_pure APartial Chunk EndOfInput;
        Ok (ReadProgress.ReadSome span _) ↦
          host_bind
            APartial
            (Result ResourceError Bytes)
            Chunk
            (freeze APartial buffer span)
            (λfrozen.
              host_pure
                APartial
                Chunk
                (match frozen {
                  Err e ↦ ReadFailed (resource_reason e);
                  Ok octets ↦ Octets octets
                }))
      })

-- `before` is the state the file was given. It is used only for a release
-- error without the body's outcome, which cannot happen here: every body
-- returns its outcome as an error.
fn bracket_outcome
      (before : UnexpandState) (bracket : ResourceBracketResult Outcome Outcome)
    : Outcome =
  match bracket {
    ResourceBracketOk outcome ↦ outcome;
    ResourceBracketBodyError outcome ↦ outcome;
    ResourceBracketReleaseError e ↦ Unreadable before (resource_reason e);
    ResourceBracketBodyAndReleaseError outcome e ↦ unreleased outcome (resource_reason e)
  }

-- As in GNU, a failed release is reported in place of a failed read.
fn unreleased (outcome : Outcome) (why : Bytes) : Outcome =
  match outcome {
    Converted state ↦ Unreadable state why;
    Unreadable state _ ↦ Unreadable state why;
    WriteFailed ↦ WriteFailed
  }
```

## Reading standard input

Standard input has no offset, so its source ignores the one it is given. A
second `-` finds standard input at its end and adds nothing.

```ken
proc stdin_chunk (_offset : Int) : HostIO APartial Chunk visits [Console] =
  host_bind
    APartial
    (Result IOError ReadResult)
    Chunk
    (host_console
      APartial
      (Result IOError ReadResult)
      (read ConsoleStream.Stdin chunk_capacity))
    (λobserved.
      host_pure
        APartial
        Chunk
        (match observed {
          Err cause ↦ ReadFailed (reason cause);
          Ok ReadResult.Eof ↦ EndOfInput;
          Ok (ReadResult.Chunk octets) ↦ Octets octets
        }))
```

## Output and messages

An input that cannot be read prints `unexpand: NAME: REASON`, GNU's message.
REASON is the C library's text for the error the host gave. NAME is quoted
by `shell_escape_bytes` from `Data.Text.ShellEscape`, as GNU quotes a name
in its messages: bare when it needs no quotes, so `nope` stays `nope` and
`a b` becomes `'a b'`.

```ken
-- Whether `octets` were written to stdout.
proc put (octets : List UInt8) : HostIO APartial Bool visits [Console] =
  written_to ConsoleStream.Stdout (list_to_bytes octets)

-- Writes one line to stderr, and says whether it was written.
proc report (line : Bytes) : HostIO APartial Bool visits [Console] =
  written_to ConsoleStream.Stderr (bytes_concat line (t "\n"))

proc written_to
      (stream : ConsoleStream) (octets : Bytes)
    : HostIO APartial Bool
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Bool
    (host_console APartial (Result IOError Unit) (write stream octets))
    (λwritten.
      host_pure
        APartial
        Bool
        (match written {
          Err _ ↦ False;
          Ok _ ↦ True
        }))

proc complain (line : Bytes) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Bool
    ExitCode
    (report line)
    (λreported. host_pure APartial ExitCode (if_written reported code))

fn if_written (written : Bool) (code : ExitCode) : ExitCode =
  match written {
    False ↦ write_failed;
    True ↦ code
  }

const write_failed : ExitCode = ExitCode.Failure 3

fn unreadable_message (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat
    (t "unexpand: ")
    (bytes_concat (shell_escape_bytes name) (bytes_concat (t ": ") why))

-- The C library's text for each IOError, except three of the tool's own:
-- CapabilityDenied and Revoked have no errno, and Other carries an errno the
-- tool does not map.
fn reason (cause : IOError) : Bytes =
  match cause {
    IOError.NotFound ↦ t "No such file or directory";
    IOError.NotDirectory ↦ t "Not a directory";
    IOError.PermissionDenied ↦ t "Permission denied";
    IOError.CapabilityDenied ↦ t "Capability denied";
    IOError.BrokenPipe ↦ t "Broken pipe";
    IOError.Interrupted ↦ t "Interrupted system call";
    IOError.AlreadyExists ↦ t "File exists";
    IOError.InvalidInput ↦ t "Invalid argument";
    IOError.IsDirectory ↦ t "Is a directory";
    IOError.NotEmpty ↦ t "Directory not empty";
    IOError.Unsupported ↦ t "Operation not supported";
    IOError.Revoked ↦ t "Capability revoked";
    IOError.Other _ ↦ t "Unrecognized error"
  }

-- A host error and a failed release carry the host's IOError; every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match failure {
    ResourceError.ResourceHostIO cause ↦ reason cause;
    ResourceError.Closed ↦ t "Unrecognized error";
    ResourceError.MalformedResource ↦ t "Unrecognized error";
    ResourceError.RightNotHeld _ _ ↦ t "Unrecognized error";
    ResourceError.ReleaseFailed _ _ cause ↦ reason cause;
    ResourceError.ResourceKindMismatch _ _ ↦ t "Unrecognized error";
    ResourceError.BufferLimit ↦ t "Unrecognized error";
    ResourceError.AllocationFailed ↦ t "Unrecognized error";
    ResourceError.InvalidOffset ↦ t "Unrecognized error";
    ResourceError.InvalidBounds ↦ t "Unrecognized error";
    ResourceError.NoProgress ↦ t "Unrecognized error";
    ResourceError.MappingLimit ↦ t "Unrecognized error"
  }

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every input was read and converted.
- **1:** An option or a tab size was refused, and nothing was converted; or
  an input could not be read, and the others were converted. Stderr says
  which.
- **3:** A console write failed, and the run stopped there. For stdout,
  stderr has no message about it.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Tab lists.** One tab size is supported. A list such as `-t 2,4`, a
  second `-t`, the prefixes `/` and `+`, and the old form `-4` print the
  usage line and exit 1. So does `-t ''`, which GNU takes as `-a`.
- **Other options** print the usage line and exit 1, where GNU names an
  unknown option and exits 1. GNU accepts `--tabs N` with a space, shortened
  long names such as `--tab=4`, `--help` and `--version`; the tool does not.
- **Large sizes.** A size below 2^63 that is too large to build as a `Nat`
  does not finish. GNU stops with `memory exhausted`.
- **A failed write** exits 3 without a message for stdout. GNU exits 1 and
  prints `unexpand: write error` with the reason.
- **Paths outside the grant.** The host refuses an absolute path, or one
  that leaves the working directory through `..`, and the tool prints
  `unexpand: /tmp: Capability denied`. GNU opens such a path. The refusal
  has no errno, so the text is the tool's own.
- **An empty name** names the grant root to the host, so the tool prints
  `unexpand: '': Is a directory`. GNU prints `No such file or directory`.
- **Closed standard input** reads as empty, and the exit is 0. GNU prints
  `unexpand: -: Bad file descriptor` twice and exits 1.
- **Errors that `IOError` does not name**, such as `EIO`, print
  `Unrecognized error`. GNU prints the C library's text.

## Authoring findings

- **`readRange` loses the state when a read fails.** On this base its
  `ReadRangeFailed` holds only the error, so a tool that carries a state
  across files cannot go on from the octets it had converted.
  `examples/cat` records that as a known defect. This tool needs a loop of
  its own for standard input, and `convert_source` runs that loop over
  `readAt` for files too, where the state stays in reach. A `readRange`
  that returned the state, over any source of chunks, would replace it.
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
- **Copied code.** `reason`, `resource_reason` and the options loop are
  copied from `examples/sort`, `after` and `equals` from `examples/numfmt`,
  and the standard input loop from both. No catalog function turns an
  `IOError` into the C library's text, matches a literal against an
  argument, or reads standard input to its end. The digits are read by
  `Data.Numeric.Binary` instead of the arithmetic in `examples/expand`.
