# `base32`: encode or decode as base32

`base32 [OPTION]... [FILE]` writes FILE as base32, and `base32 -d [FILE]` decodes
it, as GNU `base32` 9.7 does with `LC_ALL=C`. With no FILE, or if FILE is `-`, it
reads standard input.

```sh
ken run examples/base32/base32.ken.md -- [OPTION]... [FILE]
```

| Option | Meaning |
|---|---|
| `-d`, `--decode` | decode |
| `-w COLS`, `--wrap=COLS` | lines of COLS symbols instead of 76; 0 for one line |
| `--help`, `--version` | print this tool's text and exit |

The codec is the catalog's `Protocol.Encoding.Base32`: `base32_encode` and
`base32_decode`. This file reads the input, breaks the encoding into lines,
removes LF before decoding and writes the result.

- Without `-d` the encoding is written in lines of COLS symbols, each ended by LF.
  A line is broken only before another symbol, so a text that fills its last line
  ends with one LF. `-w 0` writes the text as one line with no LF. An empty input
  prints nothing.
- With `-d` every LF is removed from the file and the rest is decoded. Any
  other byte outside the alphabet, lowercase letters among them, a
  misplaced `=`, a last group without its padding and nonzero fill bits are
  invalid input: the tool prints `base32: invalid input` and nothing on
  stdout, and exits 1.

## Contents

1. [The program](#the-program)
2. [Options and the operand](#options-and-the-operand)
3. [Reading the input](#reading-the-input)
4. [Encoding and decoding](#encoding-and-decoding)
5. [Output and messages](#output-and-messages)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU base32](#divergences-from-gnu-base32)
8. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. It also
[builds natively](#authoring-findings), for small inputs.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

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
    first_operand_ends,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (MkPieceRule,
    PieceRule,
    Report,
    RunEnds,
    Sent,
    StillOpen,
    complain,
    finish,
    finish_early,
    no_report,
    put_piece,
    stop)

import Capability.System.ErrorText (resource_error_text)

import Capability.System.IO (Again, Turn)

import Capability.System.Operand
  (Fed,
    FedToEnd,
    FedToFailure,
    FedUntil,
    OperandAnswer,
    OperandRead,
    OperandUnclosed,
    OperandUnopened,
    feedOperand)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (list_append, map, reverse)

import Data.Text.CountText (MkSigned, signed_count)

import Data.Text.OperandQuote (quote_operand_bytes)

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
        MkProcessInput argv env _ ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"base32" ending;
            Ok job ↦
              match job {
                MkJob mode operand ↦
                  host_bind
                    ReadOnly
                    (OperandAnswer (Fed (List Bytes) Unit))
                    ExitCode
                    (feedOperand ReadOnly (List Bytes) Unit cap operand keep_piece (Nil Bytes))
                    (λread. answer mode (contents_of operand read))
              }
          }
      }
  }
```

## Options and the operand

Options may come before or after the operand, and letters may share an argument,
as in `-dw5`. After `--` every argument is an operand, and a lone `-` is one
anywhere. If `POSIXLY_CORRECT` is set, the first operand ends the options too. The
arguments are read in order, and the first `--help`, `--version` or refused option
ends the run. A second operand is refused after all options are read. The last
`-w` counts, and its value has to be good even with `-d`, which does not use it.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`, which stand in the order in which GNU lists the names if a start fits
several.

```ken
-- The tool's own name for each option.
data Meaning = Decodes | Wraps | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name Meaning 'd' Proved b"--decode" Valueless b"decode" Decodes)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'w'
      Proved
      b"--wrap"
      (ValueMustFollow b"COLS")
      b"lines of COLS symbols, not 76; 0 for one line"
      Wraps)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: base32 [OPTION]... [FILE]\n"
    (Cons Bytes b"Encode FILE as base32, or decode it.\n"
    (Cons Bytes b"With no FILE, or if FILE is -, read standard input.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

-- Whether `-d` was given, COLS, and the operands, the last one first.
data Asked = MkAsked Bool Int (List Bytes)

-- Encode carries the line width in symbols; 0 means one unbroken line.
data Mode = Encode Int | Decode

data Job = MkJob Mode Bytes

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described Meaning Asked b"base32" options posix after_argument
    (MkAsked False 76 (Nil Bytes))
    argv {
    Err ending ↦ Err Ending Job ending;
    Ok asked ↦
      match asked {
        MkAsked decodes columns operands ↦
          with_operand
            (match decodes {
              True ↦ Decode;
              False ↦ Encode columns
            })
            (reverse Bytes operands)
      }
  }

fn with_operand (mode : Mode) (operands : List Bytes) : Result Ending Job =
  match operands {
    Nil ↦ Ok Ending Job (MkJob mode b"-");
    Cons operand more ↦
      match more {
        Nil ↦ Ok Ending Job (MkJob mode operand);
        Cons extra _ ↦
          Err
            Ending
            Job
            (misuse b"base32" (bytes_concat b"extra operand " (quote_operand_bytes extra)))
      }
  }

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked decodes columns operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Asked (MkAsked decodes columns (Cons Bytes operand operands));
        ChosenOption meaning value ↦
          match meaning {
            Decodes ↦ Ok Ending Asked (MkAsked True columns operands);
            Wraps ↦ with_columns value asked;
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"base32 (Ken examples)\n")
          }
      }
  }
```

COLS is blanks, a sign and decimal digits, in this order, and nothing after them.
Only the digits are needed. That is what `signed_count` of `Data.Text.CountText`
reads. A negative number is refused, `-0` is 0, and a number above 2^63 - 1 counts
as 0.

```ken
-- `-w` comes always with a value, by its rule.
fn with_columns (value : Option Bytes) (asked : Asked) : Result Ending Asked =
  match value {
    None ↦ Ok Ending Asked asked;
    Some text ↦
      match columns_in text {
        None ↦
          Err
            Ending
            Asked
            (Refusal (bytes_concat b"invalid wrap size: " (quote_operand_bytes text)));
        Some columns ↦
          match asked {
            MkAsked decodes _ operands ↦ Ok Ending Asked (MkAsked decodes columns operands)
          }
      }
  }

fn columns_in (text : Bytes) : Option Int =
  match signed_count text {
    None ↦ None Int;
    Some read ↦
      match read {
        MkSigned _ number ↦
          match leq_int 0 number {
            False ↦ None Int;
            True ↦
              match leq_int number longest_line {
                True ↦ Some Int number;
                False ↦ Some Int 0
              }
          }
      }
  }

const longest_line : Int = 9223372036854775807
```

## Reading the input

`feedOperand` of `Capability.System.Operand` opens FILE, or takes standard input
for `-`, reads it in pieces of at most 4096 octets, and closes it. The strict
decoder accepts or refuses its input as a whole, so the pieces are kept, newest
first, and joined once the input has ended. The codec runs once, on all of it,
and nothing is written until it has.

An input that fails to open or to be read gives no output. One that cannot be
closed has been read, so its output is written, and the failure is reported after
it, as in GNU.

```ken
fn keep_piece
      (earlier : List Bytes) (piece : Bytes)
    : HostIO ReadOnly (Turn (List Bytes) Unit) =
  host_pure
    ReadOnly
    (Turn (List Bytes) Unit)
    (Again (List Bytes) Unit (Cons Bytes piece earlier))

-- The pieces, newest first, and the message for an input that could not be closed; or the
-- message for one that could not be read.
data Contents = Contained (List Bytes) (Option Bytes) | Unreadable Bytes

fn contents_of (name : Bytes) (answer : OperandAnswer (Fed (List Bytes) Unit)) : Contents =
  match answer {
    OperandUnopened why ↦ Unreadable (about name why);
    OperandRead fed ↦ after_reading fed (None Bytes);
    OperandUnclosed fed why ↦ after_reading fed (Some Bytes (about name why))
  }

fn after_reading (fed : Fed (List Bytes) Unit) (unclosed : Option Bytes) : Contents =
  match fed {
    FedToEnd pieces ↦ Contained pieces unclosed;
    FedToFailure _ why ↦ Unreadable (bytes_concat b"read error: " (resource_error_text why));
    -- Not reached: `keep_piece` always goes on.
    FedUntil _ ↦ Contained (Nil Bytes) unclosed
  }

fn about (name : Bytes) (why : ResourceError) : Bytes =
  around (shell_escape_bytes name) b": " (resource_error_text why)

-- The pieces, newest first, joined in order.
fn joined (pieces : List Bytes) (tail : List UInt8) : List UInt8 =
  match pieces {
    Nil ↦ tail;
    Cons piece earlier ↦ joined earlier (list_append UInt8 (bytes_to_list piece) tail)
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

The output is written to stdout in one write, and empty output is not written, so
it cannot fail. An input that cannot be opened prints `base32: NAME: REASON`, and a
read that fails after the open prints `base32: read error: REASON`. REASON is the C
library's text for the error the host gave. NAME is quoted by
`Data.Text.ShellEscape.shell_escape_bytes`, as GNU quotes a name in its messages:
bare when it needs no quotes, so `nope` stays `nope` and `nope:x` becomes
`'nope:x'`. A failed write prints `base32: write error: REASON`.
`Capability.Process.Report` writes the output and the messages, and gives the exit
code.

```ken
proc answer (mode : Mode) (contents : Contents) : HostIO ReadOnly ExitCode visits [Console] =
  match contents {
    Unreadable problem ↦ stop ReadOnly b"base32" problem;
    Contained pieces unclosed ↦
      match converted mode (joined pieces (Nil UInt8)) {
        None ↦ stop ReadOnly b"base32" b"invalid input";
        Some text ↦ emit (list_to_bytes text) unclosed
      }
  }

fn converted (mode : Mode) (octets : List UInt8) : Option (List UInt8) =
  match mode {
    Encode width ↦ Some (List UInt8) (encoded width octets);
    Decode ↦ decoded octets
  }

-- Writes the output and then the problem with closing the input, and ends the run.
proc emit
      (output : Bytes) (unclosed : Option Bytes)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  host_bind
    ReadOnly
    Sent
    ExitCode
    (put_piece ReadOnly b"base32" lost_output_ends output no_report)
    (λsent.
      match sent {
        RunEnds last ↦ finish ReadOnly b"base32" last;
        StillOpen report ↦
          match unclosed {
            None ↦ finish ReadOnly b"base32" report;
            Some problem ↦
              host_bind
                ReadOnly
                Report
                ExitCode
                (complain ReadOnly b"base32" problem report)
                (finish ReadOnly b"base32")
          }
      })

-- GNU collects its output in 4096 octets, and reports at once when more than that is lost.
const lost_output_ends : PieceRule = MkPieceRule 4097 b"write error"

fn is_byte (b : UInt8) (code : Int) : Bool = eq_int (uint8_to_int b) code
```

## Exit codes

- **0:** The output was written, or the text of `--help` or `--version`.
- **1:** An argument was refused, the input could not be read or closed, `-d` found
  invalid input, or output was lost. Stderr says which, unless the reader of a pipe
  has gone.

## Divergences from GNU base32

Each was measured against GNU `base32` 9.7 with `LC_ALL=C`:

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
- **`-i` and `--ignore-garbage`** are refused as unknown options are. GNU skips
  everything that is no symbol with them.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **Closed standard streams.** A closed standard input reads as empty, and a closed
  standard output takes every write, with exit 0. GNU prints `Bad file descriptor`
  for either and exits 1.
- **An input that does not end.** After almost 2^55 reads the tool prints `base32:
  read error: File too large`. A read takes at least a microsecond, so that is more
  than 1,000 years away. Its memory is full long before that.

## Authoring findings

- **Everything but the codec is the base64 tool's.** Apart from the codec and the
  tool's name, every definition here is the one in `examples/base64/base64.ken.md`:
  the options, the reading, line wrapping (`encoded`, `wrapped`), LF removal
  (`without_newlines`) and the messages. No shared component holds them yet, so
  each tool has its own copy.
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
  encodes a file of up to 6,930 octets, and with `-d` it writes up to 6,800. With one
  more octet it prints `ken native trap: capacity exhausted: invocation nodes: limit
  65536, requested 65537` and ends by SIGABRT. Up to there its output and exit code
  equal GNU's for a file, an empty one, a missing one, `-w 0`, `-w 7` and `-d`. The
  rows of this tool's test run it under `ken run` only, which has no such limit.
