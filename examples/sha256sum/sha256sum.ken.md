# `sha256sum`: print SHA-256 digests

`sha256sum FILE...` prints one line for each FILE, in order: the file's
SHA-256 digest in lowercase hexadecimal, two spaces and the name, as GNU
`sha256sum` does with `LC_ALL=C`. FILE is any path:

```sh
ken run examples/sha256sum/sha256sum.ken.md -- [--] FILE...
```

The digest is the catalog's `Protocol.Encoding.Sha256.sha256`; this file
only reads the files and writes the lines. A FILE that cannot be read is
reported on stderr, the files after it are still read, and the exit code
is 1. A name holding a backslash, a newline or a carriage return is escaped
in its line, and the line then begins with a backslash, so every line
stays one line.

## Contents

1. [The entry point](#the-entry-point)
2. [Operands](#operands)
3. [Reading a file](#reading-a-file)
4. [Output](#output)
5. [Messages](#messages)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU sha256sum](#divergences-from-gnu-sha256sum)
8. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. `main` collects the
operands, then digests them in order.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText (errno_text, io_error_text, resource_io_error)

import Capability.System.IO
  (FileExceeded, FileFold, FileFolded, FileUnopenable, FileUnreadable, foldFile)

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.FixedWidth (intToUInt8)

import Protocol.Encoding.Sha256 (sha256)

import Data.Text.ShellEscape (shell_escape_bytes)

import Protocol.Encoding.Varint (Octet, from_host, octet_value)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation argv False (Nil Bytes) {
            Usage ↦ complain (t "usage: sha256sum [--] FILE...") (ExitCode.Failure 1);
            Run files ↦ digest_each cap False files
          }
      }
  }
```

## Operands

Every argument is a FILE, except that a first `--` ends the options and is
dropped. Any other argument that begins with `-`, a lone `-` included,
before `--`, is an option the tool does not support, and so is running with
no FILE at all: both end the run with the usage line and exit 1.

```ken
data Invocation = Usage | Run (List Bytes)

-- `ended` records that `--` was seen; `found` holds the FILEs, newest first.
fn invocation (arguments : List Bytes) (ended : Bool) (found : List Bytes) : Invocation =
  match arguments {
    Nil ↦
      match found {
        Nil ↦ Usage;
        Cons _ _ ↦ Run (reverse Bytes found)
      };
    Cons argument rest ↦
      match ended {
        True ↦ invocation rest True (Cons Bytes argument found);
        False ↦
          match bytes_to_list argument {
            Nil ↦ invocation rest False (Cons Bytes argument found);
            Cons first more ↦
              match is_byte first (45 : Int) {
                False ↦ invocation rest False (Cons Bytes argument found);
                True ↦
                  match more {
                    Cons second Nil ↦
                      match is_byte second (45 : Int) {
                        True ↦ invocation rest True found;
                        False ↦ Usage
                      };
                    Cons _ (Cons _ _) ↦ Usage;
                    Nil ↦ Usage
                  }
              }
          }
      }
  }
```

## Reading a file

Each FILE is read in order with `foldFile`, at most 4096 octets at a time, so it
may also be a pipe. `sha256` takes the whole message as one list, so the chunks
are kept, newest first, and joined once the file has ended. A file that cannot
be opened or read yields the reason the host gave.

```ken
-- A read file holds its octets; a failure holds the reason to print.
data Outcome = Digested (List Octet) | Unreadable Bytes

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
          FileFolded chunks ↦ Digested (sha256 (from_host (joined chunks (Nil UInt8))));
          FileUnopenable cause ↦ Unreadable (io_error_text cause);
          FileUnreadable _ failure ↦ Unreadable (resource_reason failure);
          FileExceeded _ ↦ Unreadable file_too_large
        }))

-- The chunks, newest first, joined in file order.
fn joined (chunks : List Bytes) (tail : List UInt8) : List UInt8 =
  match chunks {
    Nil ↦ tail;
    Cons chunk earlier ↦ joined earlier (list_append UInt8 (bytes_to_list chunk) tail)
  }
```

## Output

Files are digested in order. A digested file prints its line at once. A
file that cannot be read is named on stderr, and the files after it are
still digested.

The line is the 32 digest octets as 64 lowercase hexadecimal digits, two
spaces and the name. A name holding a backslash, a newline or a carriage
return is written with each of them escaped, as `\\`, `\n` and `\r`, and
the line then begins with a backslash. Every other octet of the name is
written as it is.

```ken
proc digest_each
      (cap : Cap ReadOnly) (failed : Bool) (files : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match files {
    Nil ↦
      host_pure
        ReadOnly
        ExitCode
        (match failed {
          False ↦ ExitCode.Success;
          True ↦ ExitCode.Failure 1
        });
    Cons file rest ↦
      host_bind
        ReadOnly
        Outcome
        ExitCode
        (read_file cap file)
        (λoutcome.
          match outcome {
            Unreadable why ↦ warn (cannot_read file why) (digest_each cap True rest);
            Digested digest ↦ report (line digest file) (digest_each cap failed rest)
          })
  }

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

-- Writes one digest line to stdout, then runs `next`. A failed write ends
-- the run with `sha256sum: write error` and exit 1.
proc report
      (text : Bytes) (next : HostIO ReadOnly ExitCode)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (host_console ReadOnly (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λwritten.
      match written {
        Err _ ↦ complain (t "sha256sum: write error") (ExitCode.Failure 1);
        Ok _ ↦ next
      })
```

## Messages

A file that cannot be read prints `sha256sum: NAME: REASON`, GNU's message.
REASON is the C library's text for the error the host gave, except in the
cases the [divergences](#divergences-from-gnu-sha256sum) list. NAME is
written as `shell_escape_bytes` from `Data.Text.ShellEscape` writes it,
which is how GNU quotes a name in messages. It is bare when every octet is
a letter, a digit or one of `#%+,-./@]_{}~`, it does not begin with `#` or
`~`, and it is not a lone `{` or `}`. Otherwise it is quoted: in double
quotes when it has a single quote and every octet is a letter, a digit, a
space, a single quote or one of `%+,-./:@]_`, except that the first octet
may also be `#` or `~`, and in single quotes otherwise, with each single
quote written `'\''` and each run of control octets written as `$'...'`
with C escapes.

A failed release of FILE or of the read buffer prints the same line, with
the text for the error the host gave. The
[divergences](#divergences-from-gnu-sha256sum) list it as a path not
measured against GNU.

```ken
fn cannot_read (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat
    (t "sha256sum: ")
    (bytes_concat (shell_escape_bytes name) (bytes_concat (t ": ") why))

-- A host error and a failed release carry the host's IOError; every other
-- resource failure is the tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some cause ↦ io_error_text cause;
    None ↦ t "Unrecognized error"
  }

-- Writes one line to stderr, then runs `next`. A failure to write it is not
-- reported.
proc warn
      (message : Bytes) (next : HostIO ReadOnly ExitCode)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (host_console
      ReadOnly
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. next)

-- Writes one line to stderr and exits with `code`.
proc complain (message : Bytes) (code : ExitCode) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind
    ReadOnly
    (Result IOError Unit)
    ExitCode
    (host_console
      ReadOnly
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. host_pure ReadOnly ExitCode code)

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

const file_too_large : Bytes = errno_text 27

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every FILE was digested and its line written.
- **1:** A FILE could not be read, and stderr says which; the others were
  still digested. Or an option was given, or no FILE, and stderr is the
  usage line. Or a write to stdout failed, and stderr is
  `sha256sum: write error`.

## Divergences from GNU sha256sum

- **Standard input and options.** GNU reads standard input when there is
  no FILE or a FILE is `-`, and supports `-b`, `-t`, `-z`, `-c`/`--check`,
  `--tag`, `--status`, `--quiet`, `--warn`, `--strict`, `--ignore-missing`,
  `--help` and `--version`. The tool supports none of them: each ends the
  run with `usage: sha256sum [--] FILE...` and exit 1, before any FILE is
  read. A `-` after `--` is read as a file named `-`, where GNU reads
  standard input.
- **The empty name.** An empty FILE names the working directory to the host,
  so the tool prints `sha256sum: '': Is a directory`, where GNU prints `No
  such file or directory`.
- **Reasons without an errno.** A resource failure that carries no host error
  prints `Unrecognized error`.
- **A failed release.** If closing FILE or releasing the read buffer
  fails, the tool prints `sha256sum: NAME: REASON` with the reason for the
  host's error and no digest line for that FILE. It still digests the files
  after it, and exits 1. This path was not measured against GNU, so the tool
  claims no parity for it. It is reviewed, not pinned: no row of this tool's
  test makes a release fail.
- **Write errors.** A failed write to stdout prints `sha256sum: write
  error`, as GNU does, but ends the run at once. GNU buffers its output and
  reports the failure once it has read every FILE, so the messages for later
  unreadable files come first.
- **A file that does not end.** After 2^54 reads the tool prints `File too
  large`. A read takes at least a microsecond, so that is more than 500 years
  away.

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
