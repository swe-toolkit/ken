# `sha256sum`: print SHA-256 digests

`sha256sum FILE...` prints one line for each FILE, in order: the file's
SHA-256 digest in lowercase hexadecimal, two spaces and the name, as GNU
`sha256sum` does with `LC_ALL=C`. Run it from the directory that holds the
files:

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

The program declares `program capabilities FS APartial`: it opens files for
reading under the working directory and nothing else. `main` collects the
operands, then digests them in order.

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

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.FixedWidth (intToUInt8)

import Protocol.Encoding.Sha256 (sha256)

import Protocol.Encoding.Varint (Octet, from_host, octet_value)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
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

Each FILE is opened for reading and read with `readRange`, one buffer at a
time, as `examples/cksum/cksum.ken` reads its files. `sha256` takes the
whole message as one list, so the chunks are kept, newest first, and joined
once the file has ended. A file that cannot be opened or read yields the
reason the host gave.

```ken
-- A read file holds its octets; a failure holds the reason to print.
data Outcome = Digested (List Octet) | Unreadable Bytes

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
          Err (MkFileError _ _ cause) ↦ Unreadable (reason cause);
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
            Err e ↦ Unreadable (resource_reason e);
            Ok bracket ↦ bracket_outcome bracket
          })))

proc read_chunks
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
    : HostIO APartial (ResourceBodyResult Unit Outcome)
    visits [FS] =
  host_bind
    APartial
    (Result (ReadRangeError ResourceError) (ReadRangeEnd (List Bytes)))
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
      (ended : Result (ReadRangeError ResourceError) (ReadRangeEnd (List Bytes)))
    : Outcome =
  match ended {
    Ok (ReadRangeEof _ chunks) ↦ Digested (sha256 (from_host (joined chunks (Nil UInt8))));
    Ok (ReadRangeComplete _) ↦ Unreadable (t "File too large");
    Ok (ReadRangeShort _ _) ↦ Unreadable (t "File too large");
    Err (ReadRangeFailed e) ↦ Unreadable (resource_reason e);
    Err (ReadRangeStepFailed e) ↦ Unreadable (resource_reason e)
  }

fn bracket_outcome (bracket : ResourceBracketResult Unit Outcome) : Outcome =
  match bracket {
    ResourceBracketOk outcome ↦ outcome;
    ResourceBracketBodyError _ ↦ Unreadable (t "Unrecognized error");
    ResourceBracketReleaseError e ↦ Unreadable (resource_reason e);
    ResourceBracketBodyAndReleaseError _ e ↦ Unreadable (resource_reason e)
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
      (cap : Cap APartial) (failed : Bool) (files : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match files {
    Nil ↦
      host_pure
        APartial
        ExitCode
        (match failed {
          False ↦ ExitCode.Success;
          True ↦ ExitCode.Failure 1
        });
    Cons file rest ↦
      host_bind
        APartial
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
      (text : Bytes) (next : HostIO APartial ExitCode)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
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
written bare when every octet is a letter, a digit or one of
`#%+,-./@]_{}~` and it does not begin with `#` or `~`. Otherwise it is
quoted as GNU quotes it in messages:

- A name with no control octet (below 32, or 127 and above) goes in single
  quotes, or in double quotes when it holds a single quote and none of `"`,
  `$`, `\`, `` ` `` and `!`. In single quotes, each single quote is written
  `'\''`.
- A name with a control octet goes in single quotes, each single quote
  written `'\''`, and each run of control octets is closed off and written
  as `$'...'` with C escapes: `\a`, `\b`, `\t`, `\n`, `\v`, `\f` and `\r`,
  and three octal digits for every other octet. A name ending in a control
  run ends with that run's closing quote.

```ken
fn cannot_read (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat (t "sha256sum: ") (bytes_concat (quoted name) (bytes_concat (t ": ") why))

fn quoted (name : Bytes) : Bytes =
  let octets =
    bytes_to_list name
  in
    match needs_quotes octets {
      False ↦ name;
      True ↦
        match any_byte is_control octets {
          True ↦ list_to_bytes (Cons UInt8 (39 : UInt8) (single_quoted octets));
          False ↦
            match any_byte is_single_quote octets {
              False ↦ list_to_bytes (Cons UInt8 (39 : UInt8) (single_quoted octets));
              True ↦
                match any_byte is_shell_special octets {
                  False ↦
                    list_to_bytes
                      (Cons
                        UInt8
                        (34 : UInt8)
                        (list_append UInt8 octets (Cons UInt8 (34 : UInt8) (Nil UInt8))));
                  True ↦ list_to_bytes (Cons UInt8 (39 : UInt8) (single_quoted octets))
                }
            }
        }
    }

fn needs_quotes (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons first _ ↦
      match is_byte first (35 : Int) {
        True ↦ True;
        False ↦
          match is_byte first (126 : Int) {
            True ↦ True;
            False ↦ any_byte is_unsafe octets
          }
      }
  }

-- Inside single quotes: the octets, then the closing quote. A control octet
-- opens a $'...' run.
fn single_quoted (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (39 : UInt8) (Nil UInt8);
    Cons octet rest ↦
      match is_control octet {
        True ↦
          Cons UInt8 (39 : UInt8)
          (Cons UInt8 (36 : UInt8)
          (Cons UInt8 (39 : UInt8)
          (list_append UInt8 (c_escape (uint8_to_int octet)) (control_run rest))));
        False ↦ plain octet (single_quoted rest)
      }
  }

-- Inside a $'...' run: each control octet escaped. The run is closed at the
-- end of the name, or before the next other octet, where single quotes open
-- again.
fn control_run (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (39 : UInt8) (Nil UInt8);
    Cons octet rest ↦
      match is_control octet {
        True ↦ list_append UInt8 (c_escape (uint8_to_int octet)) (control_run rest);
        False ↦
          Cons UInt8 (39 : UInt8) (Cons UInt8 (39 : UInt8) (plain octet (single_quoted rest)))
      }
  }

-- An octet inside single quotes, then `tail`: a single quote is written
-- '\''.
fn plain (octet : UInt8) (tail : List UInt8) : List UInt8 =
  match is_single_quote octet {
    True ↦
      Cons UInt8 (39 : UInt8)
      (Cons UInt8 (92 : UInt8)
      (Cons UInt8 (39 : UInt8)
      (Cons UInt8 (39 : UInt8)
      tail)));
    False ↦ Cons UInt8 octet tail
  }

fn c_escape (code : Int) : List UInt8 =
  match leq_int (7 : Int) code {
    True ↦
      match leq_int code (13 : Int) {
        True ↦
          Cons UInt8 (92 : UInt8)
          (Cons UInt8 (nth_letter (sub_int code (7 : Int)) (bytes_to_list (t "abtnvfr")))
          (Nil UInt8));
        False ↦ octal code
      };
    False ↦ octal code
  }

fn octal (code : Int) : List UInt8 =
  Cons UInt8 (92 : UInt8)
  (Cons UInt8 (byte (add_int (48 : Int) (div_int code (64 : Int))))
  (Cons UInt8 (byte (add_int (48 : Int) (mod_int (div_int code (8 : Int)) (8 : Int))))
  (Cons UInt8 (byte (add_int (48 : Int) (mod_int code (8 : Int))))
  (Nil UInt8))))

fn nth_letter (index : Int) (letters : List UInt8) : UInt8 =
  match letters {
    Nil ↦ (63 : UInt8);
    Cons letter rest ↦
      match eq_int index (0 : Int) {
        True ↦ letter;
        False ↦ nth_letter (sub_int index (1 : Int)) rest
      }
  }

fn is_control (octet : UInt8) : Bool =
  let code =
    uint8_to_int octet
  in
    match leq_int (32 : Int) code {
      True ↦ leq_int (127 : Int) code;
      False ↦ True
    }

-- An octet that is not a letter, a digit or one of `#%+,-./@]_{}~`.
fn is_unsafe (octet : UInt8) : Bool =
  let code =
    uint8_to_int octet
  in
    match in_range code (48 : Int) (57 : Int) {
      True ↦ False;
      False ↦
        match in_range code (65 : Int) (90 : Int) {
          True ↦ False;
          False ↦
            match in_range code (97 : Int) (122 : Int) {
              True ↦ False;
              False ↦
                not (any_byte (λsafe. is_byte safe code) (bytes_to_list (t "#%+,-./@]_{}~")))
            }
        }
    }

fn in_range (code : Int) (low : Int) (high : Int) : Bool =
  match leq_int low code {
    True ↦ leq_int code high;
    False ↦ False
  }

fn is_single_quote (octet : UInt8) : Bool = is_byte octet (39 : Int)

fn is_shell_special (octet : UInt8) : Bool =
  any_byte (λspecial. is_byte octet (uint8_to_int special)) (bytes_to_list (t "\"$\\`!"))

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

-- A host error carries its IOError; every other resource failure is the
-- tool's own and has no errno.
fn resource_reason (failure : ResourceError) : Bytes =
  match failure {
    ResourceError.ResourceHostIO cause ↦ reason cause;
    ResourceError.Closed ↦ t "Unrecognized error";
    ResourceError.MalformedResource ↦ t "Unrecognized error";
    ResourceError.RightNotHeld _ _ ↦ t "Unrecognized error";
    ResourceError.ReleaseFailed _ _ _ ↦ t "Unrecognized error";
    ResourceError.ResourceKindMismatch _ _ ↦ t "Unrecognized error";
    ResourceError.BufferLimit ↦ t "Unrecognized error";
    ResourceError.AllocationFailed ↦ t "Unrecognized error";
    ResourceError.InvalidOffset ↦ t "Unrecognized error";
    ResourceError.InvalidBounds ↦ t "Unrecognized error";
    ResourceError.NoProgress ↦ t "Unrecognized error";
    ResourceError.MappingLimit ↦ t "Unrecognized error"
  }

-- Writes one line to stderr, then runs `next`. A failure to write it is not
-- reported.
proc warn
      (message : Bytes) (next : HostIO APartial ExitCode)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. next)

-- Writes one line to stderr and exits with `code`.
proc complain (message : Bytes) (code : ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. host_pure APartial ExitCode code)

fn any_byte (p : UInt8 → Bool) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match p octet {
        True ↦ True;
        False ↦ any_byte p rest
      }
  }

fn not (value : Bool) : Bool =
  match value {
    True ↦ False;
    False ↦ True
  }

-- The octet with this code; codes come from the digit and escape tables
-- above and are always below 256.
fn byte (code : Int) : UInt8 =
  match intToUInt8 code {
    Some octet ↦ octet;
    None ↦ (63 : UInt8)
  }

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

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
- **The empty name.** An empty FILE prints `sha256sum: '': Invalid
  argument`, the host's refusal of an empty path, where GNU prints `No such
  file or directory`.
- **Reasons without an errno.** `Capability denied` and `Capability
  revoked` are Ken's refusals, such as for an absolute path, `..` or a
  symbolic link out of the working directory, and have no errno. An errno
  the tool does not map, and a resource failure that carries no host error,
  print `Unrecognized error`.
- **Write errors.** A failed write to stdout prints `sha256sum: write
  error`, as GNU does, but ends the run at once. GNU buffers its output and
  reports the failure once it has read every FILE, so the messages for later
  unreadable files come first.
- **Large files.** A file of 2^53 octets or more prints `File too large`.

## Authoring findings

- **The digest is not incremental.** `sha256` takes the whole message as
  one `List Octet`, so the tool keeps every chunk of a file and joins them
  once the file ends: memory grows with the file. A streaming form (an
  initial state, an update over a block and a finish) would let the tool
  fold the chunks as `cksum` folds `crc32_update`.
- **Interpreter cost.** `ken run` takes several seconds per 64-octet block
  of digest work, so the tests keep every file at two blocks or fewer.
- **Native build.** `ken native-build` refuses the program inside the
  package: `E0075`, `Protocol::Encoding::Sha256::padding_plan` uses an
  unsupported dependent motive for `Nat` (lane
  `unsupported_dependent_motive`). Native is out of scope here, and the
  package is not changed.
- **Error text and quoting are written here.** No catalog function turns an
  `IOError` into the C library's text or quotes a name as GNU's messages
  do, so `reason` and `quoted` are local, as they are in `examples/ls` and
  `examples/env`.
