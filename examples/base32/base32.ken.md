# `base32`: encode or decode a file as base32

`base32 [-w COLS] FILE` encodes FILE as base32 and `base32 -d FILE` decodes
it, as GNU `base32` does with `LC_ALL=C`. Run it from the directory that
holds the file:

```sh
ken run examples/base32/base32.ken.md -- [-w COLS] FILE
ken run examples/base32/base32.ken.md -- -d FILE
```

The codec is the catalog's `Protocol.Encoding.Base32`: `base32_encode` and
`base32_decode`. This file reads the file, breaks the encoding into lines,
removes LF before decoding and writes the result.

- Without `-d` the encoding is written in lines of COLS symbols, 76 by
  default, each ended by LF. A line is broken only before another symbol,
  so a text that fills its last line ends with one LF. `-w 0` writes the
  text as one line with no LF. An empty file prints nothing.
- With `-d` every LF is removed from the file and the rest is decoded. Any
  other byte outside the alphabet, lowercase letters among them, a
  misplaced `=`, a last group without its padding and nonzero fill bits are
  invalid input: the tool prints `base32: invalid input` and nothing on
  stdout, and exits 1.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and the operand](#options-and-the-operand)
3. [Reading the file](#reading-the-file)
4. [Encoding and decoding](#encoding-and-decoding)
5. [Output and messages](#output-and-messages)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU base32](#divergences-from-gnu-base32)
8. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial`: it opens one file
for reading under the working directory and cannot write files. It uses
the interpreter and makes no native parity claim. `main` reads the
arguments, and anything it cannot accept ends with the usage line and exit
2.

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

import Data.Collections.Derived (list_append, map)

import Data.Text.ShellEscape (shell_escape_bytes)

import Protocol.Encoding.Base32 (base32_decode, base32_encode)

import Protocol.Encoding.Varint (Octet, from_host, octet_value)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation (Encode default_columns) (None Bytes) argv {
            Usage ↦ complain (t "usage: base32 [-d] [-w COLS] FILE") (ExitCode.Failure 2);
            Run mode path ↦
              host_bind
                APartial
                Outcome
                ExitCode
                (read_file cap path)
                (λoutcome. finish mode path outcome)
          }
      }
  }
```

## Options and the operand

The options are `-d`, `-w COLS` and `-wCOLS`. They may come in any order
and may repeat: the last `-w` wins, and `-d` makes the run decode whatever
`-w` says. COLS is one or more decimal digits. Exactly one FILE is
required. A lone `-`, `--`, a combined flag such as `-dw` and every other
argument that begins with `-` are usage errors, and so are a missing or
non-decimal COLS, no FILE and a second FILE.

```ken
-- Encode carries the line width in symbols; 0 means one unbroken line.
data Mode = Encode Int | Decode

data Invocation = Usage | Run Mode Bytes

data Argument = Operand | DecodeFlag | WidthNext | WidthAttached (List UInt8) | Unsupported

const default_columns : Int = 76

fn invocation (mode : Mode) (file : Option Bytes) (argv : List Bytes) : Invocation =
  match argv {
    Nil ↦
      match file {
        None ↦ Usage;
        Some path ↦ Run mode path
      };
    Cons first rest ↦
      match argument first {
        Unsupported ↦ Usage;
        DecodeFlag ↦ invocation Decode file rest;
        WidthAttached digits ↦ widened mode file digits rest;
        WidthNext ↦
          match rest {
            Nil ↦ Usage;
            Cons value more ↦ widened mode file (bytes_to_list value) more
          };
        Operand ↦
          match file {
            None ↦ invocation mode (Some Bytes first) rest;
            Some _ ↦ Usage
          }
      }
  }

fn widened
      (mode : Mode) (file : Option Bytes) (digits : List UInt8) (rest : List Bytes)
    : Invocation =
  match columns digits {
    None ↦ Usage;
    Some width ↦
      match mode {
        Decode ↦ invocation Decode file rest;
        Encode _ ↦ invocation (Encode width) file rest
      }
  }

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
              match is_byte letter (100 : Int) {
                True ↦
                  match more {
                    Nil ↦ DecodeFlag;
                    Cons _ _ ↦ Unsupported
                  };
                False ↦
                  match is_byte letter (119 : Int) {
                    False ↦ Unsupported;
                    True ↦
                      match more {
                        Nil ↦ WidthNext;
                        Cons _ _ ↦ WidthAttached more
                      }
                  }
              }
          }
      }
  }

-- COLS is one or more decimal digits. The value saturates at column_ceiling,
-- which no encoded line of a readable file reaches, so any larger COLS prints
-- one line ended by LF. GNU instead treats a COLS above 2^63 - 1 as 0; see the
-- divergences.
fn columns (digits : List UInt8) : Option Int =
  match digits {
    Nil ↦ None Int;
    Cons _ _ ↦ digits_value (0 : Int) digits
  }

fn digits_value (acc : Int) (digits : List UInt8) : Option Int =
  match digits {
    Nil ↦ Some Int acc;
    Cons d rest ↦
      match leq_int (48 : Int) (uint8_to_int d) {
        False ↦ None Int;
        True ↦
          match leq_int (uint8_to_int d) (57 : Int) {
            False ↦ None Int;
            True ↦
              digits_value
                (saturated
                  (add_int (mul_int acc (10 : Int)) (sub_int (uint8_to_int d) (48 : Int))))
                rest
          }
      }
  }

-- 2^60, above the 8 * ceil(2^53 / 5) symbols of the longest encoding readRange
-- can feed.
const column_ceiling : Int = 1152921504606846976

fn saturated (value : Int) : Int =
  match leq_int value column_ceiling {
    True ↦ value;
    False ↦ column_ceiling
  }
```

## Reading the file

FILE is opened for reading and read with `readRange` from offset 0, one
4096-octet buffer at a time, as `examples/sha256sum/sha256sum.ken.md` reads
its files. The strict decoder accepts or refuses its input as a whole, so
the chunks are kept, newest first, and joined once the file has ended. The
codec runs once, on the whole file, after the file is closed, and nothing
is written until it has.

A file that cannot be opened yields the reason the host gave, and so do a
read that fails after the open and a failed release of the file or its
buffer. The [messages](#output-and-messages) tell an open from a read, as
GNU does, and print a failed release as a read.

```ken
-- A read file holds its octets; a failure holds the reason to print.
data Outcome = Read (List UInt8) | Unopenable Bytes | ReadFailed Bytes

-- The client buffer's capacity in octets.
const chunk_capacity : Int = 4096

-- 2^53, below readRange's bound of 2^54 reads. A file this long is refused.
const range_length : Int = 9007199254740992

proc read_file (cap : Cap APartial) (path : Bytes) : HostIO APartial Outcome visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Unit Outcome))
    Outcome
    (withResource APartial Unit Outcome cap path ResourceOpenMode.ResourceRead (read_open))
    (λopened.
      host_pure
        APartial
        Outcome
        (match opened {
          Err (MkFileError _ _ cause) ↦ Unopenable (reason cause);
          Ok bracket ↦ bracket_outcome bracket
        }))

proc read_open
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult Unit Outcome)
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError (ResourceBracketResult Unit Outcome))
    (ResourceBodyResult Unit Outcome)
    (withBuffer APartial Unit Outcome chunk_capacity (read_chunks file))
    (λbuffered.
      host_pure
        APartial
        (ResourceBodyResult Unit Outcome)
        (ResourceBodyOk
          Unit
          Outcome
          (match buffered {
            Err e ↦ ReadFailed (resource_reason e);
            Ok bracket ↦ bracket_outcome bracket
          })))

proc read_chunks
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
    : HostIO APartial (ResourceBodyResult Unit Outcome)
    visits [FS] =
  host_bind
    APartial
    (Result (ReadRangeError (List Bytes) ResourceError) (ReadRangeEnd (List Bytes)))
    (ResourceBodyResult Unit Outcome)
    (readRange
      APartial
      ResourceError
      (List Bytes)
      file
      buffer
      (0 : Int)
      range_length
      (Nil Bytes)
      (keep_chunk buffer))
    (λended.
      host_pure
        APartial
        (ResourceBodyResult Unit Outcome)
        (ResourceBodyOk Unit Outcome (ended_outcome ended)))

-- One readRange step: keep this chunk in front of the earlier ones.
proc keep_chunk
      (buffer : BufferHandle) (offset : Int) (chunks : List Bytes) (span : BufferSpan)
    : HostIO APartial (Result ResourceError (List Bytes))
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError Bytes)
    (Result ResourceError (List Bytes))
    (freeze APartial buffer span)
    (λfrozen.
      host_pure
        APartial
        (Result ResourceError (List Bytes))
        (match frozen {
          Err e ↦ Err ResourceError (List Bytes) e;
          Ok octets ↦ Ok ResourceError (List Bytes) (Cons Bytes octets chunks)
        }))

-- The chunks, newest first, joined in file order.
fn joined (chunks : List Bytes) (tail : List UInt8) : List UInt8 =
  match chunks {
    Nil ↦ tail;
    Cons chunk earlier ↦ joined earlier (list_append UInt8 (bytes_to_list chunk) tail)
  }

-- End of file is the only success. Complete or Short would mean the file has
-- 2^53 octets or more; neither is reachable below that size, and both fail
-- closed.
fn ended_outcome
      (ended : Result (ReadRangeError (List Bytes) ResourceError) (ReadRangeEnd (List Bytes)))
    : Outcome =
  match ended {
    Ok (ReadRangeEof _ chunks) ↦ Read (joined chunks (Nil UInt8));
    Ok (ReadRangeComplete _) ↦ ReadFailed (t "File too large");
    Ok (ReadRangeShort _ _) ↦ ReadFailed (t "File too large");
    Err (ReadRangeFailed _ _ e) ↦ ReadFailed (resource_reason e);
    Err (ReadRangeStepFailed e) ↦ ReadFailed (resource_reason e)
  }

fn bracket_outcome (bracket : ResourceBracketResult Unit Outcome) : Outcome =
  match bracket {
    ResourceBracketOk outcome ↦ outcome;
    ResourceBracketBodyError _ ↦ ReadFailed (t "Unrecognized error");
    ResourceBracketReleaseError e ↦ ReadFailed (resource_reason e);
    ResourceBracketBodyAndReleaseError _ e ↦ ReadFailed (resource_reason e)
  }
```

## Encoding and decoding

Three laws of the package stand behind the output:

- `base32_decode_encode`: decoding the encoding returns the input, so `-d`
  undoes encoding at any width.
- `base32_encode_decode`: any accepted text is the encoding of what it
  decodes to, so the decoder is strict and every payload has one spelling.
- `base32_encode_length`: the encoding has 8 symbols per started 5-octet
  group, so a payload of n octets encodes to 8 * ceil(n / 5) symbols before
  wrapping.

Line wrapping, LF removal and the arguments are this file's own
definitions; no catalog law covers them. The file's bytes become the
codec's `Octet` through `from_host`, and each `Octet` of the result
becomes a byte through `octet_value`, whose value is below 256.

```ken
-- The encoding of `bytes` in lines of `width` symbols, each ended by LF, or
-- for width 0 as one unended line, as GNU base32 -w 0 prints it. An empty file
-- encodes to nothing, so it gets no line.
fn encoded (width : Int) (bytes : List UInt8) : List UInt8 =
  match host_bytes (base32_encode (from_host bytes)) {
    Nil ↦ Nil UInt8;
    Cons first rest ↦
      match eq_int width (0 : Int) {
        True ↦ Cons UInt8 first rest;
        False ↦ wrapped width width (Cons UInt8 first rest)
      }
  }

-- `room` is how many more symbols fit on the current line. A full line is
-- broken only when another symbol follows, so a text that fills its last
-- line exactly ends with one LF.
fn wrapped (width : Int) (room : Int) (symbols : List UInt8) : List UInt8 =
  match symbols {
    Nil ↦ Cons UInt8 newline (Nil UInt8);
    Cons symbol rest ↦
      match eq_int room (0 : Int) {
        True ↦
          Cons UInt8 newline (Cons UInt8 symbol (wrapped width (sub_int width (1 : Int)) rest));
        False ↦ Cons UInt8 symbol (wrapped width (sub_int room (1 : Int)) rest)
      }
  }

-- The payload of `text` with every LF removed, or None if the rest is not a
-- strict base32 text.
fn decoded (text : List UInt8) : Option (List UInt8) =
  match base32_decode (from_host (without_newlines text)) {
    None ↦ None (List UInt8);
    Some payload ↦ Some (List UInt8) (host_bytes payload)
  }

fn without_newlines (text : List UInt8) : List UInt8 =
  match text {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      match is_byte c (10 : Int) {
        True ↦ without_newlines rest;
        False ↦ Cons UInt8 c (without_newlines rest)
      }
  }

fn host_bytes (octets : List Octet) : List UInt8 =
  map Octet UInt8 (λoctet. int_to_uint8_raw (octet_value octet)) octets

const newline : UInt8 = (10 : UInt8)
```

## Output and messages

The output is written to stdout in one write, and empty output is not
written. A file that cannot be opened prints `base32: NAME: REASON`, and a
read that fails after the open prints `base32: read error: REASON`, as GNU
does. A failed release prints `base32: read error: REASON` too. REASON
is the C library's text for the error the host gave. NAME is quoted by
`Data.Text.ShellEscape.shell_escape_bytes`, as GNU quotes a name in its
messages: bare when it needs no quotes, so `nope` stays `nope` and `nope:x`
becomes `'nope:x'`. A failed write to stdout prints `base32: write error`.

```ken
-- The file is closed before anything is written.
proc finish
      (mode : Mode) (path : Bytes) (outcome : Outcome)
    : HostIO APartial ExitCode
    visits [Console] =
  match outcome {
    Unopenable why ↦
      complain
        (bytes_concat
          (t "base32: ")
          (bytes_concat (shell_escape_bytes path) (bytes_concat (t ": ") why)))
        (ExitCode.Failure 1);
    ReadFailed why ↦
      complain (bytes_concat (t "base32: read error: ") why) (ExitCode.Failure 1);
    Read contents ↦
      match mode {
        Encode width ↦ emit (list_to_bytes (encoded width contents));
        Decode ↦
          match decoded contents {
            None ↦ complain (t "base32: invalid input") (ExitCode.Failure 1);
            Some payload ↦ emit (list_to_bytes payload)
          }
      }
  }

-- Writes `output` to stdout and exits 0. A failed write prints
-- `base32: write error` and exits 3.
proc emit (output : Bytes) : HostIO APartial ExitCode visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure APartial ExitCode ExitCode.Success;
    False ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout output))
        (λwritten.
          match written {
            Err _ ↦ complain (t "base32: write error") (ExitCode.Failure 3);
            Ok _ ↦ host_pure APartial ExitCode ExitCode.Success
          })
  }

-- Writes one line to stderr and exits with `code`, or with 3 if that write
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

-- A host error carries its IOError, on open, read or release; every other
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

fn is_byte (b : UInt8) (code : Int) : Bool = eq_int (uint8_to_int b) code

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** The output was written.
- **1:** The file could not be opened or read, and stderr says so; or `-d`
  found invalid input, and stderr is `base32: invalid input`. Nothing is
  written to stdout in either case.
- **2:** Invalid invocation, and stderr is the usage line
  `usage: base32 [-d] [-w COLS] FILE`.
- **3:** A console write failed. For stdout, stderr is
  `base32: write error`.

## Divergences from GNU base32

Each was measured against GNU `base32` 9.7 with `LC_ALL=C`, except three
paths this tool's tests do not provoke: a resource failure with no errno, a
file of 2^53 octets or more, and a failed release. Those bullets say so.

- **Partial output.** GNU writes the octets decoded before the first
  invalid input: `MZXW6YR=` (nonzero fill bits) prints `foob`, `MZXW61Q=`
  prints `foo`, `MZXW 6YQ=` prints `fo` and `MZ=W6YQ=` prints `f`. The
  strict decoder accepts or refuses the whole input, so this tool prints
  nothing for invalid input. Both exit 1.
- **Padding in mid-stream.** GNU decodes `MZXW6YQ=MZXW6YQ=` to `foobfoob`
  and exits 0, with or without an LF between the groups. The strict
  decoder refuses it, so this tool prints `base32: invalid input` and exits
  1.
- **Unpadded input.** GNU decodes an unpadded last group and exits 0:
  `MZXW6YQ` prints `foob` and `MY` prints `f`. The strict decoder accepts
  only what the encoder writes, so this tool prints `base32: invalid input`
  and exits 1.
- **Usage.** GNU accepts `-i` (ignore garbage), the long options, combined
  flags such as `-dw` and `--`, and reads standard input for `-` or for no
  FILE. This tool exits 2 with its usage line for each. For an extra
  operand, a missing COLS and an invalid COLS GNU exits 1 with its own
  message, and this tool exits 2 with the usage line, keeping head's scheme.
- **COLS spelling and overflow.** GNU reads COLS as a signed decimal: it
  accepts leading blanks and a sign, so `-w +5`, `-w ' 5'` and `-w -0` work,
  and a COLS above 2^63 - 1 is treated as 0, one line with no LF. This tool
  accepts only decimal digits, exits 2 with its usage line for the others,
  and saturates a large COLS, so `-w 9223372036854775808` prints one line
  ended by LF.
- **Write errors.** GNU prints `base32: write error: REASON` and exits 1.
  This tool prints `base32: write error` and exits 3, head's code for a
  failed write.
- **Reasons without an errno.** `Capability denied` and `Capability
  revoked` are Ken's refusals, such as for an absolute path, `..` or a
  symbolic link out of the working directory. A host error the tool does
  not name prints `Unrecognized error` where GNU prints the C library's
  text: for a NAME of 300 octets GNU prints `File name too long`. A
  resource failure with no errno prints `Unrecognized error` too; that
  path needs a host failure and was not measured. An empty FILE prints
  `base32: '': Invalid argument`, the host's refusal of an empty path, where
  GNU prints `base32: '': No such file or directory`.
- **Large files.** A file of 2^53 octets or more prints
  `base32: read error: File too large`. This follows from `range_length` and
  was not measured against GNU.
- **A failed release.** If closing FILE or releasing the read buffer
  fails, the tool prints `base32: read error: REASON` with the host's reason
  and exits 1. Nobody has measured this path against GNU, so the tool
  claims no parity for it. The `ReleaseFailed` arm of `resource_reason` is
  reviewed, not pinned: no row of this tool's test makes a release fail,
  and a checked law cannot name the prelude-private
  `ResourceTraceIdentity` the constructor carries. A test can make a close
  fail: the `cat` tool's test does, with an `LD_PRELOAD` shim that fails
  `close`. This tool's test has no such shim; its only `LD_PRELOAD` shim
  caps the size of positioned reads.

## Authoring findings

- **Everything but the codec is the base64 tool's.** Apart from the
  codec, the tool's name and the comment on `column_ceiling`, every
  definition here is the one in `examples/base64/base64.ken.md`: the
  arguments, reading the file, line wrapping (`encoded`, `wrapped`), LF
  removal (`without_newlines`), the messages and the exit codes. No shared
  component holds them yet, so each tool has its own copy.
- **The codec is not incremental.** `base32_encode` and `base32_decode`
  take the whole text as one `List Octet`, and the decoder must, to be
  strict. The tool keeps every chunk of the file and joins them once the
  file ends, so memory grows with the file, as it does in `sha256sum`.
- **The octet adapters are the catalog's.** `from_host` in
  `Protocol.Encoding.Varint` turns bytes into `Octet`. Its inverse there,
  `to_host`, returns an `Option`, because `octet_value` is an `Int` the
  type does not bound; the tool converts with `octet_value` and
  `int_to_uint8_raw` instead, as the value is always below 256.
- **Error text is written here.** No catalog function turns an `IOError`
  into the C library's text, so `reason` is local, as it is in
  `examples/sha256sum` and `examples/ls`.
