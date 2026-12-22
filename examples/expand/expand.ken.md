# `expand`: convert tabs to spaces

`expand [-i] [-t N] FILE` writes FILE to stdout with each tab converted to
spaces up to the next tab stop, as GNU `expand` does with `LC_ALL=C`. The
stops are N columns apart, 8 when `-t` is absent. With `-i`, only the tabs
in a line's leading run of blanks are converted.

```sh
ken run examples/expand/expand.ken.md -- [-i] [-t N] FILE
```

[README.md](README.md) states what the tool prints, the laws behind the
output, the exit codes and the divergences from GNU. This file is the
program, section by section. The conversion itself is the catalog's
`Data.Text.Expand` (spec §80); the tool parses the options, reads the file
and writes the result.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [The tab size](#the-tab-size)
4. [Reading and expanding](#reading-and-expanding)
5. [Messages](#messages)
6. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`: it opens FILE for
reading under the working directory and cannot write files. `main` reads
the options, then expands the file.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, freeze)

import Capability.System.IO
  (ReadRangeComplete,
    ReadRangeEnd,
    ReadRangeEof,
    ReadRangeError,
    ReadRangeFailed,
    ReadRangeShort,
    ReadRangeStepFailed,
    readRange)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withResource)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Text.Expand (ExpandState, MkExpandStep, expand_start, expand_step)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation False (None (List UInt8)) (None Bytes) argv {
            Usage ↦ complain (t "usage: expand [-i] [-t N] FILE") (ExitCode.Failure 2);
            Run initial digits path ↦ expand_file cap initial (digits_nat Zero digits) path
          }
      }
  }
```

## Options

The arguments are `-i`, `-t N` or `-tN`, and exactly one FILE, in any
order. `-i` may repeat. N is one or more decimal digits with a value of at
least 1 and below 2^63; leading zeros are allowed. A size of 2^63 or more
is a usage error, as a size of 0 is; GNU refuses it too, as "tab stop is
too large". A second `-t` is a usage
error: to GNU it adds a second stop, and the tool takes a single spacing.
Every other argument that begins with `-`, a lone `-` and `--` included,
is a usage error. So is a missing FILE or a second one.

The size is kept as its digits. The section below turns them into the
`Nat` that `Data.Text.Expand` takes.

```ken
data Invocation = Usage | Run Bool (List UInt8) Bytes

data Argument = Operand | InitialFlag | SizeNext | SizeAttached (List UInt8) | Unsupported

-- `size` holds the digits of the -t seen so far; `file` holds the FILE.
fn invocation
      (initial : Bool) (size : Option (List UInt8)) (file : Option Bytes) (argv : List Bytes)
    : Invocation =
  match argv {
    Nil ↦ settled initial size file;
    Cons first rest ↦
      match argument first {
        Unsupported ↦ Usage;
        InitialFlag ↦ invocation True size file rest;
        SizeAttached digits ↦ sized initial size digits file rest;
        SizeNext ↦
          match rest {
            Nil ↦ Usage;
            Cons value more ↦ sized initial size (bytes_to_list value) file more
          };
        Operand ↦
          match file {
            None ↦ invocation initial size (Some Bytes first) rest;
            Some _ ↦ Usage
          }
      }
  }

fn sized
      (initial : Bool)
      (size : Option (List UInt8))
      (digits : List UInt8)
      (file : Option Bytes)
      (rest : List Bytes)
    : Invocation =
  match size {
    Some _ ↦ Usage;
    None ↦
      match positive digits {
        False ↦ Usage;
        True ↦
          match leq_int too_large (digits_int (0 : Int) digits) {
            True ↦ Usage;
            False ↦ invocation initial (Some (List UInt8) digits) file rest
          }
      }
  }

fn settled (initial : Bool) (size : Option (List UInt8)) (file : Option Bytes) : Invocation =
  match file {
    None ↦ Usage;
    Some path ↦
      match size {
        None ↦ Run initial default_size path;
        Some digits ↦ Run initial digits path
      }
  }

-- The digit 8.
const default_size : List UInt8 = Cons UInt8 (56 : UInt8) (Nil UInt8)

fn argument (raw : Bytes) : Argument =
  match bytes_to_list raw {
    Nil ↦ Operand;
    Cons dash rest ↦
      match is_byte dash (45 : Int) {
        False ↦ Operand;
        True ↦
          match rest {
            Nil ↦ Unsupported;
            Cons letter more ↦
              match is_byte letter (116 : Int) {
                True ↦
                  match more {
                    Nil ↦ SizeNext;
                    Cons _ _ ↦ SizeAttached more
                  };
                False ↦
                  match more {
                    Cons _ _ ↦ Unsupported;
                    Nil ↦
                      match is_byte letter (105 : Int) {
                        True ↦ InitialFlag;
                        False ↦ Unsupported
                      }
                  }
              }
          }
      }
  }

-- One or more decimal digits, not all of them zero.
fn positive (digits : List UInt8) : Bool =
  match digits {
    Nil ↦ False;
    Cons _ _ ↦
      match all_digits digits {
        False ↦ False;
        True ↦ any_nonzero digits
      }
  }

fn all_digits (digits : List UInt8) : Bool =
  match digits {
    Nil ↦ True;
    Cons d rest ↦
      match is_digit d {
        False ↦ False;
        True ↦ all_digits rest
      }
  }

fn any_nonzero (digits : List UInt8) : Bool =
  match digits {
    Nil ↦ False;
    Cons d rest ↦
      match is_byte d (48 : Int) {
        True ↦ any_nonzero rest;
        False ↦ True
      }
  }

fn is_digit (d : UInt8) : Bool =
  match leq_int (48 : Int) (uint8_to_int d) {
    False ↦ False;
    True ↦ leq_int (uint8_to_int d) (57 : Int)
  }

-- The value of `digits`, which hold only decimal digits, as an Int.
fn digits_int (acc : Int) (digits : List UInt8) : Int =
  match digits {
    Nil ↦ acc;
    Cons d rest ↦
      digits_int (add_int (mul_int acc (10 : Int)) (sub_int (uint8_to_int d) (48 : Int))) rest
  }

-- 2^63, the first size GNU refuses as "tab stop is too large".
const too_large : Int = 9223372036854775808
```

## The tab size

`expand_step` takes the spacing as a `Nat`. `main` builds it once from the
digits, and the same `Nat` goes to every chunk, as spec §80 §2 requires of
a streaming client: one spacing for the whole file. The `Nat` is unary, one
cell for each column of spacing, so a size below 2^63 that is still too
large to build does not finish, on any file.

```ken
-- The value of `digits`, which hold only decimal digits, after `acc`.
fn digits_nat (acc : Nat) (digits : List UInt8) : Nat =
  match digits {
    Nil ↦ acc;
    Cons d rest ↦
      digits_nat (add (mul acc ten) (digit_nat (uint8_to_int d) (48 : Int) ten Zero)) rest
  }

-- Counts up from Zero until `value` reaches `code`, at most ten steps.
fn digit_nat (code : Int) (value : Int) (fuel : Nat) (acc : Nat) : Nat =
  match fuel {
    Zero ↦ acc;
    Suc rest ↦
      match eq_int code value {
        True ↦ acc;
        False ↦ digit_nat code (add_int value (1 : Int)) rest (Suc acc)
      }
  }

const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))
```

## Reading and expanding

FILE is opened for reading and read with `readRange` from offset 0, through
a 4096-octet buffer, as `examples/tr/tr.ken` reads its file. Each chunk
goes through `expand_step` with `-i` and the size fixed, and its emissions
are written to stdout before the next read. The `ExpandState`, the true
column and whether the line so far is all blanks, is the read's
accumulator, starting at `expand_start`. So a line that crosses a read
boundary is expanded as one line, which `expand_chunked` makes exact. End
of file writes nothing more: the state holds no bytes.

```ken
data ExpandExit = ExpandFreezeFailed ResourceError | ExpandWriteFailed IOError

-- A failure holds the reason to print.
data Outcome = Printed | Unreadable Bytes | WriteFailed

-- The client buffer's capacity in octets.
const chunk_capacity : Int = 4096

-- 2^53, below readRange's bound of 2^54 reads. A file this long is refused.
const range_length : Int = 9007199254740992

proc expand_file
      (cap : Cap APartial) (initial : Bool) (size : Nat) (path : Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Unit Outcome))
    ExitCode
    (withResource
      APartial
      Unit
      Outcome
      cap
      path
      ResourceOpenMode.ResourceRead
      (expand_open initial size))
    (λopened.
      match opened {
        Err (MkFileError _ _ cause) ↦ finish path (Unreadable (reason cause));
        Ok bracket ↦ finish path (bracket_outcome bracket)
      })

proc expand_open
      (initial : Bool) (size : Nat) (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult Unit Outcome)
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult Unit Outcome))
    (ResourceBodyResult Unit Outcome)
    (withBuffer APartial Unit Outcome chunk_capacity (expand_read initial size file))
    (λbuffered.
      host_pure
        APartial
        (ResourceBodyResult Unit Outcome)
        (ResourceBodyOk
          Unit
          Outcome
          (match buffered {
            Err e ↦ Unreadable (resource_reason e);
            Ok bracket ↦ bracket_outcome bracket
          })))

proc expand_read
      (initial : Bool)
      (size : Nat)
      (file : Resource ResourceKind.FsHandle)
      (buffer : BufferHandle)
    : HostIO APartial (ResourceBodyResult Unit Outcome)
    visits [FS, Console] =
  host_bind
    APartial
    (Result (ReadRangeError ExpandState ExpandExit) (ReadRangeEnd ExpandState))
    (ResourceBodyResult Unit Outcome)
    (readRange
      APartial
      ExpandExit
      ExpandState
      file
      buffer
      (0 : Int)
      range_length
      expand_start
      (expand_chunk initial size buffer))
    (λended.
      host_pure
        APartial
        (ResourceBodyResult Unit Outcome)
        (ResourceBodyOk Unit Outcome (ended_outcome ended)))

-- One readRange step: write this chunk's emissions, then carry the state on.
proc expand_chunk
      (initial : Bool)
      (size : Nat)
      (buffer : BufferHandle)
      (offset : Int)
      (state : ExpandState)
      (span : BufferSpan)
    : HostIO APartial (Result ExpandExit ExpandState)
    visits [FS, Console] =
  host_bind
    APartial
    (Result ResourceError Bytes)
    (Result ExpandExit ExpandState)
    (freeze APartial buffer span)
    (λfrozen.
      match frozen {
        Err e ↦
          host_pure
            APartial
            (Result ExpandExit ExpandState)
            (Err ExpandExit ExpandState (ExpandFreezeFailed e));
        Ok octets ↦
          match expand_step initial size state (bytes_to_list octets) {
            MkExpandStep emitted next ↦
              host_bind
                APartial
                (Result IOError Unit)
                (Result ExpandExit ExpandState)
                (host_console
                  APartial
                  (Result IOError Unit)
                  (write ConsoleStream.Stdout (list_to_bytes emitted)))
                (λwritten.
                  match written {
                    Err e ↦
                      host_pure
                        APartial
                        (Result ExpandExit ExpandState)
                        (Err ExpandExit ExpandState (ExpandWriteFailed e));
                    Ok _ ↦
                      host_pure
                        APartial
                        (Result ExpandExit ExpandState)
                        (Ok ExpandExit ExpandState next)
                  })
          }
      })

-- End of file is the only success. Complete or Short would mean the file has
-- 2^53 octets or more; neither is reachable below that size, and both fail
-- closed.
fn ended_outcome
      (ended : Result (ReadRangeError ExpandState ExpandExit) (ReadRangeEnd ExpandState))
    : Outcome =
  match ended {
    Ok (ReadRangeEof _ _) ↦ Printed;
    Ok (ReadRangeComplete _) ↦ Unreadable (t "File too large");
    Ok (ReadRangeShort _ _) ↦ Unreadable (t "File too large");
    Err (ReadRangeFailed _ _ e) ↦ Unreadable (resource_reason e);
    Err (ReadRangeStepFailed (ExpandFreezeFailed e)) ↦ Unreadable (resource_reason e);
    Err (ReadRangeStepFailed (ExpandWriteFailed _)) ↦ WriteFailed
  }

fn bracket_outcome (bracket : ResourceBracketResult Unit Outcome) : Outcome =
  match bracket {
    ResourceBracketOk outcome ↦ outcome;
    ResourceBracketBodyError _ ↦ Unreadable (t "Unrecognized error");
    ResourceBracketReleaseError e ↦ Unreadable (resource_reason e);
    ResourceBracketBodyAndReleaseError _ e ↦ Unreadable (resource_reason e)
  }

proc finish (path : Bytes) (outcome : Outcome) : HostIO APartial ExitCode visits [Console] =
  match outcome {
    Printed ↦ host_pure APartial ExitCode ExitCode.Success;
    WriteFailed ↦ host_pure APartial ExitCode (ExitCode.Failure 3);
    Unreadable why ↦ complain (cannot_read path why) (ExitCode.Failure 1)
  }
```

## Messages

A file that cannot be read prints `expand: NAME: REASON`, GNU's message.
REASON is the C library's text for the error the host gave, except where
the README's divergences say otherwise. NAME is written as
`shell_escape_bytes` from `Data.Text.ShellEscape` writes it, which is how
GNU quotes a name in messages. It is bare when every octet is a letter, a
digit or one of `#%+,-./@]_{}~`, it does not begin with `#` or `~`, and it
is not a lone `{` or `}`. Otherwise it is quoted: in double quotes when it
has a single quote and every octet is a letter, a digit, a space, a single
quote or one of `%+,-./:@]_`, except that the first octet may also be `#` or
`~`, and in single quotes otherwise, with each single quote written `'\''`
and each run of control octets written as `$'...'` with C escapes.

A failed release of FILE or of the read buffer prints the same line, with
the text for the error the host gave. The README lists it as a path not
measured against GNU. The reasons are the ones `examples/sha256sum` writes.

```ken
fn cannot_read (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat
    (t "expand: ")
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

-- Writes one line to stderr and exits with `code`, or with 3 if the write
-- fails.
proc complain (message : Bytes) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λwritten.
      host_pure
        APartial
        ExitCode
        (match written {
          Err _ ↦ ExitCode.Failure 3;
          Ok _ ↦ code
        }))

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Authoring findings

- **The spacing is unary.** `expand_step` takes the spacing as a `Nat`, so
  a large `-t` below 2^63 cannot be built and the run does not finish. A
  binary spacing in the package would let any size GNU accepts work.
- **Per-tab cost.** Each converted HT costs time linear in its column in
  the package (a known finding, its repair framed for Foundation). The
  tests keep the number of tabs small; the tool does not work around it.
- **Error text is written here.** No catalog function on this base turns an
  `IOError` into the C library's text, so `reason` is local, copied from
  `examples/sha256sum`, as it is in `examples/ls` and `examples/env`. Names
  are quoted by `Data.Text.ShellEscape`.
