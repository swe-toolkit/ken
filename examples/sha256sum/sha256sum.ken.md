# `sha256sum`: print SHA-256 digests

`sha256sum [FILE]...` prints one line for each FILE, in order: the SHA-256 digest in
lowercase hexadecimal, two spaces and the name, as GNU `sha256sum` 9.7 does with
`LC_ALL=C`. With no FILE, or where FILE is `-`, it reads standard input, and the
name in the line is `-`.

```sh
ken run examples/sha256sum/sha256sum.ken.md -- [OPTION]... [FILE]...
```

The only options are `--help` and `--version`, which print this tool's text and
exit.

The digest is the catalog's `Protocol.Encoding.Sha256.sha256`; this file
only reads the input and writes the lines. A FILE that cannot be read is
reported on stderr, the files after it are still read, and the exit code
is 1. A name holding a backslash, a newline or a carriage return is escaped
in its line, and the line then begins with a backslash, so every line
stays one line.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [The operands in turn](#the-operands-in-turn)
4. [The line of a file](#the-line-of-a-file)
5. [Messages](#messages)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU sha256sum](#divergences-from-gnu-sha256sum)
8. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it.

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
    Valueless,
    first_operand_ends,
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
    report_problem,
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

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.FixedWidth (intToUInt8)

import Data.Text.ShellEscape (shell_escape_bytes)

import Protocol.Encoding.Sha256 (sha256)

import Protocol.Encoding.Varint (Octet, from_host, octet_value)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_described Meaning
            (List Bytes) b"sha256sum" options
            (first_operand_ends env)
            after_argument
            (Nil Bytes)
            argv {
            Err ending ↦ finish_early ReadOnly b"sha256sum" ending;
            Ok operands ↦ digest_each cap no_report (or_stdin operands)
          }
      }
  }
```

## Options

Options may come before or after the operands. After `--` every argument is an
operand, and a lone `-` is one anywhere. If `POSIXLY_CORRECT` is set, the first
operand ends the options too. The arguments are read in order, and the first
`--help`, `--version` or refused option ends the run.

```ken
-- The tool's own name for each option.
data Meaning = PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons (Described Meaning) (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: sha256sum [FILE]...\n"
    (Cons Bytes b"Print the SHA-256 digest of each FILE.\n"
    (Cons Bytes b"With no FILE, or if FILE is -, read standard input.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

-- The operands, the last one first.
fn after_argument
      (operands : List Bytes) (chosen : Chosen Meaning)
    : Result Ending (List Bytes) =
  match chosen {
    ChosenOperand operand ↦ Ok Ending (List Bytes) (Cons Bytes operand operands);
    ChosenOption meaning _ ↦
      match meaning {
        PrintsHelp ↦ Err Ending (List Bytes) (OwnText help_text);
        PrintsVersion ↦ Err Ending (List Bytes) (OwnText b"sha256sum (Ken examples)\n")
      }
  }

fn or_stdin (backwards : List Bytes) : List Bytes =
  match backwards {
    Nil ↦ Cons Bytes b"-" (Nil Bytes);
    Cons _ _ ↦ reverse Bytes backwards
  }
```

## The operands in turn

An operand that was read prints its line at once. One that cannot be opened, read
or closed is named on stderr and has no line, and the operands after it are still
digested.

`feedOperand` of `Capability.System.Operand` opens an operand, or takes standard
input for `-`, reads it in pieces of at most 4096 octets, and closes it. `sha256`
takes the whole message as one list, so the pieces are kept, newest first, and
joined once the input has ended.

```ken
proc digest_each
      (cap : Cap ReadOnly) (report : Report) (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦ last_word report;
    Cons operand rest ↦
      host_bind
        ReadOnly
        (OperandAnswer (Fed (List Bytes) Unit))
        ExitCode
        (feedOperand ReadOnly (List Bytes) Unit cap operand keep_piece (Nil Bytes))
        (λanswer.
          host_bind
            ReadOnly
            Sent
            ExitCode
            (told report operand (digest_of answer))
            (λsent.
              match sent {
                RunEnds last ↦ last_word last;
                StillOpen later ↦ digest_each cap later rest
              }))
  }

fn keep_piece
      (earlier : List Bytes) (piece : Bytes)
    : HostIO ReadOnly (Turn (List Bytes) Unit) =
  host_pure
    ReadOnly
    (Turn (List Bytes) Unit)
    (Again (List Bytes) Unit (Cons Bytes piece earlier))

fn digest_of
      (answer : OperandAnswer (Fed (List Bytes) Unit))
    : Result ResourceError (List Octet) =
  match answer {
    OperandUnopened why ↦ Err ResourceError (List Octet) why;
    OperandUnclosed _ why ↦ Err ResourceError (List Octet) why;
    OperandRead fed ↦
      match fed {
        FedToFailure _ why ↦ Err ResourceError (List Octet) why;
        FedToEnd pieces ↦
          Ok ResourceError (List Octet) (sha256 (from_host (joined pieces (Nil UInt8))));
        -- Not reached: `keep_piece` always goes on.
        FedUntil _ ↦ Ok ResourceError (List Octet) (Nil Octet)
      }
  }

-- The pieces, newest first, joined in order.
fn joined (pieces : List Bytes) (tail : List UInt8) : List UInt8 =
  match pieces {
    Nil ↦ tail;
    Cons piece earlier ↦ joined earlier (list_append UInt8 (bytes_to_list piece) tail)
  }

proc told
      (report : Report) (operand : Bytes) (read : Result ResourceError (List Octet))
    : HostIO ReadOnly Sent
    visits [Console] =
  match read {
    Ok digest ↦ put_piece ReadOnly b"sha256sum" losses_never_end (line digest operand) report;
    Err why ↦
      host_bind
        ReadOnly
        Report
        Sent
        (complain
          ReadOnly
          b"sha256sum"
          (around (shell_escape_bytes operand) b": " (resource_error_text why))
          report)
        (λlater. host_pure ReadOnly Sent (StillOpen later))
  }
```

**A lost line does not end the run.** GNU goes on, names every later operand that
it cannot read, and says `write error` at the end. It gives no reason there, also
where nothing was said in between. If the reader of a pipe has gone, the run ends
at once.

```ken
-- No run writes this many octets.
const losses_never_end : PieceRule = MkPieceRule 9223372036854775807 b"write error"

proc last_word (report : Report) : HostIO ReadOnly ExitCode visits [Console] =
  match report_problem report {
    None ↦ finish ReadOnly b"sha256sum" report;
    Some _ ↦ stop ReadOnly b"sha256sum" b"write error"
  }
```

## The line of a file

The line is the 32 digest octets as 64 lowercase hexadecimal digits, two
spaces and the name. A name holding a backslash, a newline or a carriage
return is written with each of them escaped, as `\\`, `\n` and `\r`, and
the line then begins with a backslash. Every other octet of the name is
written as it is.

```ken
fn line (digest : List Octet) (name : Bytes) : Bytes =
  let octets =
    bytes_to_list name
  in
    list_to_bytes
      (match any_byte needs_escape octets {
        False ↦ hex digest (Cons UInt8 (32 : UInt8) (Cons UInt8 (32 : UInt8) (newline octets)));
        True ↦
          Cons
            UInt8
            (92 : UInt8)
            (hex
              digest
              (Cons UInt8 (32 : UInt8) (Cons UInt8 (32 : UInt8) (escaped_name octets))))
      })

-- The digest octets as hexadecimal digits, high nibble first, then `tail`.
fn hex (digest : List Octet) (tail : List UInt8) : List UInt8 =
  match digest {
    Nil ↦ tail;
    Cons octet rest ↦
      let value =
        octet_value octet
      in
        Cons UInt8 (hex_digit (div_int value (16 : Int)))
        (Cons UInt8 (hex_digit (mod_int value (16 : Int)))
        (hex rest tail))
  }

fn hex_digit (nibble : Int) : UInt8 =
  match leq_int (10 : Int) nibble {
    True ↦ byte (add_int (87 : Int) nibble);
    False ↦ byte (add_int (48 : Int) nibble)
  }

-- The name with `\`, newline and carriage return escaped, then a newline.
fn escaped_name (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (10 : UInt8) (Nil UInt8);
    Cons octet rest ↦
      match is_byte octet (92 : Int) {
        True ↦ Cons UInt8 (92 : UInt8) (Cons UInt8 (92 : UInt8) (escaped_name rest));
        False ↦
          match is_byte octet (10 : Int) {
            True ↦ Cons UInt8 (92 : UInt8) (Cons UInt8 (110 : UInt8) (escaped_name rest));
            False ↦
              match is_byte octet (13 : Int) {
                True ↦ Cons UInt8 (92 : UInt8) (Cons UInt8 (114 : UInt8) (escaped_name rest));
                False ↦ Cons UInt8 octet (escaped_name rest)
              }
          }
      }
  }

fn newline (octets : List UInt8) : List UInt8 =
  list_append UInt8 octets (Cons UInt8 (10 : UInt8) (Nil UInt8))

fn needs_escape (octet : UInt8) : Bool =
  match is_byte octet (92 : Int) {
    True ↦ True;
    False ↦
      match is_byte octet (10 : Int) {
        True ↦ True;
        False ↦ is_byte octet (13 : Int)
      }
  }

fn any_byte (p : UInt8 → Bool) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match p octet {
        True ↦ True;
        False ↦ any_byte p rest
      }
  }

-- The octet with this code; codes come from the digit and escape tables
-- above and are always below 256.
fn byte (code : Int) : UInt8 =
  match intToUInt8 code {
    Some octet ↦ octet;
    None ↦ (63 : UInt8)
  }

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code
```

## Messages

A file that cannot be read prints `sha256sum: NAME: REASON`, GNU's message.
REASON is the C library's text for the error the host gave. NAME is
written as `shell_escape_bytes` from `Data.Text.ShellEscape` writes it,
which is how GNU quotes a name in messages. It is bare when every octet is
a letter, a digit or one of `#%+,-./@]_{}~`, it does not begin with `#` or
`~`, and it is not a lone `{` or `}`. Otherwise it is quoted: in double
quotes when it has a single quote and every octet is a letter, a digit, a
space, a single quote or one of `%+,-./:@]_`, except that the first octet
may also be `#` or `~`, and in single quotes otherwise, with each single
quote written `'\''` and each run of control octets written as `$'...'`
with C escapes.

## Exit codes

- **0:** Every FILE was digested and its line written, or the text of `--help` or
  `--version` was written.
- **1:** A FILE could not be read, and the others were still digested; an option was
  refused; or a line was lost. Stderr says which, unless the reader of a pipe has
  gone.

## Divergences from GNU sha256sum

Measured against coreutils 9.7 with `LC_ALL=C`:

- **Other options.** GNU supports `-b`, `-t`, `-z`, `-c`, `-w` and their long names,
  and `--tag`, `--status`, `--quiet`, `--strict` and `--ignore-missing`. The tool
  has none of them, and refuses each as an unknown option.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **Closed standard streams.** A closed standard input reads as empty, and a closed
  standard output takes every line, with exit 0. GNU prints `Bad file descriptor`
  for either and exits 1.
- **An input that does not end.** After almost 2^55 reads the tool prints `File too
  large`. A read takes at least a microsecond, so that is more than 1,000 years
  away. Its memory is full long before that.

## Authoring findings

- **The digest is not incremental.** `sha256` takes the whole message as
  one `List Octet`, so the tool keeps every chunk of a file and joins them
  once the file ends: memory grows with the file. A streaming form (an
  initial state, an update over a block and a finish) would let the tool
  fold the chunks as `cksum` folds `crc32_update`.
- **Interpreter cost.** `ken run` takes several seconds per 64-octet block
  of digest work, so the tests keep every file at two blocks or fewer.
- **Native build.** `ken native-build` builds the program. Because every chunk
  of a file is kept until it ends, the size of the files is limited by the
  `invocation` and `persistent` limits of the resource profile. Past them the
  program names the limit on standard error and ends by SIGABRT.
