# `base32`: encode or decode a file as base32

`base32 [-w COLS] FILE` encodes FILE as base32 and `base32 -d FILE` decodes
it, as GNU `base32` does with `LC_ALL=C`. FILE is any path:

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

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. It also
[builds natively](#authoring-findings), for small files. `main` reads the
arguments, and anything it cannot accept ends with the usage line and exit 2.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Process.Report (Report, finish, no_report, put_text, stop)

import Capability.System.ErrorText (errno_text, io_error_text, resource_io_error)

import Capability.System.IO
  (FileExceeded, FileFold, FileFolded, FileUnopenable, FileUnreadable, foldFile)

import Data.Collections.Derived (list_append, map)

import Data.Text.ShellEscape (shell_escape_bytes)

import Protocol.Encoding.Base32 (base32_decode, base32_encode)

import Protocol.Encoding.Varint (Octet, from_host, octet_value)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation (Encode default_columns) (None Bytes) argv {
            Usage ↦ usage;
            Run mode path ↦
              host_bind
                ReadOnly
                Outcome
                ExitCode
                (read_file cap path)
                (λoutcome. answer mode path outcome)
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

-- 2^60, above the 8 * ceil(2^53 / 5) symbols of an encoding of 2^53 octets.
const column_ceiling : Int = 1152921504606846976

fn saturated (value : Int) : Int =
  match leq_int value column_ceiling {
    True ↦ value;
    False ↦ column_ceiling
  }
```

## Reading the file

FILE is read in order with `foldFile`, at most 4096 octets at a time, so it may
also be a pipe. The strict decoder accepts or refuses its input as a whole, so
the chunks are kept, newest first, and joined once the file has ended. The codec
runs once, on the whole file, after the file is closed, and nothing is written
until it has.

A file that cannot be opened yields the reason the host gave, and so do a
read that fails after the open and a failed release of the file or its
buffer. The [messages](#output-and-messages) tell an open from a read, as
GNU does, and print a failed release as a read.

```ken
-- A read file holds its octets; a failure holds the reason to print.
data Outcome = Read (List UInt8) | Unopenable Bytes | ReadFailed Bytes

proc read_file (cap : Cap ReadOnly) (path : Bytes) : HostIO ReadOnly Outcome visits [FS] =
  host_bind
    ReadOnly
    (FileFold (List Bytes))
    Outcome
    (foldFile
      ReadOnly
      (List Bytes)
      cap
      path
      (Nil Bytes)
      (λchunks octets. Cons Bytes octets chunks))
    (λended.
      host_pure
        ReadOnly
        Outcome
        (match ended {
          FileFolded chunks ↦ Read (joined chunks (Nil UInt8));
          FileUnopenable cause ↦ Unopenable (io_error_text cause);
          FileUnreadable _ failure ↦ ReadFailed (resource_reason failure);
          FileExceeded _ ↦ ReadFailed file_too_large
        }))

-- The chunks, newest first, joined in file order.
fn joined (chunks : List Bytes) (tail : List UInt8) : List UInt8 =
  match chunks {
    Nil ↦ tail;
    Cons chunk earlier ↦ joined earlier (list_append UInt8 (bytes_to_list chunk) tail)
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
becomes `'nope:x'`. A failed write to stdout prints
`base32: write error: REASON`. `Capability.Process.Report` writes the output and the
messages, and gives the exit code.

```ken
-- The file is closed before anything is written.
proc answer
      (mode : Mode) (path : Bytes) (outcome : Outcome)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match outcome {
    Unopenable why ↦
      stop ReadOnly b"base32" (bytes_concat (shell_escape_bytes path) (bytes_concat b": " why));
    ReadFailed why ↦ stop ReadOnly b"base32" (bytes_concat b"read error: " why);
    Read contents ↦
      match mode {
        Encode width ↦ emit (list_to_bytes (encoded width contents));
        Decode ↦
          match decoded contents {
            None ↦ stop ReadOnly b"base32" b"invalid input";
            Some payload ↦ emit (list_to_bytes payload)
          }
      }
  }

-- Writes `output` to stdout and ends the run. Empty output is not written, so
-- it cannot fail.
proc emit (output : Bytes) : HostIO ReadOnly ExitCode visits [Console] =
  match output {
    b"" ↦ host_pure ReadOnly ExitCode ExitCode.Success;
    _ ↦
      host_bind
        ReadOnly
        Report
        ExitCode
        (put_text ReadOnly output no_report)
        (finish ReadOnly b"base32")
  }

-- Writes the usage line to stderr and exits with 2.
proc usage : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (host_console
      ReadOnly
      (Result IOError Unit)
      (write ConsoleStream.Stderr b"usage: base32 [-d] [-w COLS] FILE\n"))
    (λ_. host_pure ReadOnly ExitCode (ExitCode.Failure 2))

-- A host error carries its IOError, on open, read or release; every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ t "Unrecognized error"
  }

fn is_byte (b : UInt8) (code : Int) : Bool = eq_int (uint8_to_int b) code

const file_too_large : Bytes = errno_text 27

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** The output was written.
- **1:** The file could not be opened or read, and stderr says so; or `-d`
  found invalid input, and stderr is `base32: invalid input`. Nothing is
  written to stdout in either case. Or the output could not be written, and
  stderr is `base32: write error: REASON`.
- **2:** Invalid invocation, and stderr is the usage line
  `usage: base32 [-d] [-w COLS] FILE`.

## Divergences from GNU base32

Each was measured against GNU `base32` 9.7 with `LC_ALL=C`, except three
paths: a resource failure with no errno, a file that does not end, and a
failed release. Those bullets say so.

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
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand, so `base32 FILE -d` is refused.
- **COLS spelling and overflow.** GNU reads COLS as a signed decimal: it
  accepts leading blanks and a sign, so `-w +5`, `-w ' 5'` and `-w -0` work,
  and a COLS above 2^63 - 1 is treated as 0, one line with no LF. This tool
  accepts only decimal digits, exits 2 with its usage line for the others,
  and saturates a large COLS, so `-w 9223372036854775808` prints one line
  ended by LF.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **Reasons without an errno.** A resource failure with no errno prints
  `Unrecognized error`; that path needs a host failure and was not measured
  against GNU.
- **The empty name.** An empty FILE names the working directory to the host,
  so the tool prints `base32: read error: Is a directory`, where GNU prints
  `base32: '': No such file or directory`.
- **A file that does not end.** After 2^54 reads the tool prints `base32: read
  error: File too large`. A read takes at least a microsecond, so that is more
  than 500 years away, and it was not measured.
- **A failed release.** If closing FILE or releasing the read buffer
  fails, the tool prints `base32: read error: REASON` with the host's reason
  and exits 1. Nobody has measured this path against GNU, so the tool
  claims no parity for it. It is reviewed, not pinned: no row of this tool's
  test makes a release fail. The reason comes from `resource_io_error`, and
  that function's own test has a row for `ReleaseFailed`. A test can make a close
  fail: the `cat` tool's test does, with an `LD_PRELOAD` shim that fails
  `close`. This tool's test has no such shim; its only `LD_PRELOAD` shim
  caps the size of reads.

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
- **The tool builds natively, and holds a small file.** The resource profile that
  `ken native-build` is given fixes the memory of the program, and the whole file
  and its text are in it at once. With 65,536 nodes in each region the program
  encodes a file of up to 6,944 octets, and with `-d` it writes up to 6,800. With one
  more octet it prints `ken native trap: capacity exhausted: invocation nodes: limit
  65536, requested 65537` and ends by SIGABRT. Up to there its output and exit code
  equal GNU's for a file, an empty one, a missing one, `-w 0`, `-w 7` and `-d`. The
  rows of this tool's test run it under `ken run` only, which has no such limit.
