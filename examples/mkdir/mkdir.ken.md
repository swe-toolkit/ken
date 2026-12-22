# `mkdir`: make directories

`mkdir [-p] [-v] [--] DIR...` makes each DIR, as GNU `mkdir` 9.7 does
with `LC_ALL=C`. It writes the same stdout and stderr, exits with the
same status, and leaves the same directories behind. Run it with
filesystem write access, from the directory the operands are relative to:

```sh
ken run examples/mkdir/mkdir.ken.md -- [-p] [-v] [--] DIR...
```

Each DIR is made in argument order. A DIR that cannot be made is reported
on stderr, and the later operands are still made: `mkdir a b c` with `a`
present reports `a`, makes `b` and `c`, and exits 1. Without `-p` the
parent of DIR must already exist. With `-p` every missing directory on
the way to DIR is made, and a DIR that is already a directory is not an
error. `-v` prints a line on stdout for each directory made.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [One operand without `-p`](#one-operand-without--p)
4. [The `-p` walk](#the--p-walk)
5. [Making one directory](#making-one-directory)
6. [Messages and quoting](#messages-and-quoting)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU mkdir](#divergences-from-gnu-mkdir)
9. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS AFull`, since making a
directory is a write, and calls the prelude's `create_directory` through
its checked wrapper in `Capability.Filesystem.Authority`. Paths are split
by `Capability.Filesystem.Path.Posix`. The tool runs in the interpreter
and makes no native parity claim.

`main` reads the options and then makes the operands in order. A refused
option or a missing operand ends the run before any directory is made.

```ken
program capabilities FS AFull

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (FS, create_directory, file_metadata)

import Capability.Filesystem.Path.Posix (Path, MkPath, path_normalize, path_parse, path_render)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Data.Collections.Derived (list_append)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Numeric.FixedWidth (intToUInt8)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match parse False False argv {
            Refused problem ↦ refuse problem;
            Parsed parents verbose operands ↦
              match operands {
                Nil ↦ refuse (t "missing operand");
                Cons _ _ ↦
                  host_bind
                    AFull
                    Status
                    ExitCode
                    (make_all cap parents verbose operands (MkStatus False False))
                    (λstatus. finish status)
              }
          }
      }
  }

-- Whether an operand failed, and whether a write to stdout failed.
data Status = MkStatus Bool Bool

proc make_all
      (cap : Cap AFull)
      (parents : Bool)
      (verbose : Bool)
      (operands : List Bytes)
      (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure AFull Status status;
    Cons operand rest ↦
      host_bind
        AFull
        Status
        Status
        (make_one cap parents verbose operand status)
        (λnext. make_all cap parents verbose rest next)
  }

-- An empty operand names nothing, as POSIX says an empty path does, so it
-- is reported without asking the host.
proc make_one
      (cap : Cap AFull) (parents : Bool) (verbose : Bool) (operand : Bytes) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match bytes_to_list operand {
    Nil ↦ fail operand IOError.NotFound status;
    Cons _ _ ↦
      match parents {
        False ↦ make_plain cap verbose operand status;
        True ↦
          match path_parse operand {
            MkPath absolute segments ↦
              walk cap verbose operand absolute (Nil (List UInt8)) segments status
          }
      }
  }
```

## Options

GNU reads options anywhere among the operands, until `--`; every argument
after `--` is an operand. `-p` and `-v` may share a cluster (`-pv`). A lone
dash and an empty argument are operands. Any other option letter, and any
long option, ends the run with GNU's message and its `Try` line, before any
directory is made. The first refused option in argument order is the one
named.

```ken
data Argument = Operand | EndOfOptions | LongOption | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons dash rest ↦
      match is_byte dash (45 : Int) {
        False ↦ Operand;
        True ↦
          match rest {
            Nil ↦ Operand;
            Cons second more ↦
              match is_byte second (45 : Int) {
                False ↦ ShortOptions rest;
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption
                  }
              }
          }
      }
  }

-- The -p and -v flags so far, or the first letter that is neither.
data Letters = Flags Bool Bool | BadLetter UInt8

fn letters (parents : Bool) (verbose : Bool) (cluster : List UInt8) : Letters =
  match cluster {
    Nil ↦ Flags parents verbose;
    Cons letter more ↦
      match is_byte letter (112 : Int) {
        True ↦ letters True verbose more;
        False ↦
          match is_byte letter (118 : Int) {
            True ↦ letters parents True more;
            False ↦ BadLetter letter
          }
      }
  }

data Parse = Parsed Bool Bool (List Bytes) | Refused Bytes

fn parse (parents : Bool) (verbose : Bool) (args : List Bytes) : Parse =
  match args {
    Nil ↦ Parsed parents verbose (Nil Bytes);
    Cons argument rest ↦
      match argument_kind argument {
        Operand ↦
          match parse parents verbose rest {
            Refused problem ↦ Refused problem;
            Parsed later_parents later_verbose operands ↦
              Parsed later_parents later_verbose (Cons Bytes argument operands)
          };
        EndOfOptions ↦ Parsed parents verbose rest;
        LongOption ↦
          Refused (bytes_concat (t "unrecognized option '") (bytes_concat argument (t "'")));
        ShortOptions cluster ↦
          match letters parents verbose cluster {
            BadLetter letter ↦
              Refused
                (bytes_concat
                  (t "invalid option -- '")
                  (bytes_concat (one_byte letter) (t "'")));
            Flags now_parents now_verbose ↦ parse now_parents now_verbose rest
          }
      }
  }
```

## One operand without `-p`

Without `-p` the operand goes to the host as written, so a trailing slash
and a doubled slash keep the meaning the host gives them: `mkdir y//`
makes `y`, and `mkdir file/` reports `File exists`. The one exception is
an operand made only of `.` components, such as `.` or `/`. It names the
working directory or the root, which exist, so it is reported as `File
exists` without asking the host. The host refuses those two paths with
its own reasons, `Invalid argument` and `Capability denied` (see the
authoring findings).

```ken
proc make_plain
      (cap : Cap AFull) (verbose : Bool) (operand : Bytes) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match path_parse operand {
    MkPath _ segments ↦
      match all_dots segments {
        True ↦ fail operand IOError.AlreadyExists status;
        False ↦
          host_bind
            AFull
            (Result FileError Unit)
            Status
            (host_fs AFull (Result FileError Unit) (create_directory AFull cap operand))
            (λmade.
              match made {
                Ok _ ↦ announce verbose operand status;
                Err problem ↦ fail operand (cause problem) status
              })
      }
  }

fn all_dots (segments : List (List UInt8)) : Bool =
  match segments {
    Nil ↦ True;
    Cons segment rest ↦
      match is_dot segment {
        True ↦ all_dots rest;
        False ↦ False
      }
  }

fn is_dot (segment : List UInt8) : Bool =
  match segment {
    Nil ↦ False;
    Cons first rest ↦
      match rest {
        Nil ↦ is_byte first (46 : Int);
        Cons _ _ ↦ False
      }
  }

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }
```

## The `-p` walk

`create_directory` makes only the last component of its path, so `-p`
calls it once for each prefix of the operand, from the first component to
the whole operand. `path_parse` splits the operand into its components,
and a prefix is the first k of them. The walk stops at the first prefix
that cannot be made, and names that prefix: `mkdir -p file/z` reports
`'file': Not a directory`. A prefix that is already a directory is passed
over silently. The last step is the whole operand, named as written, and
an existing entry there that is not a directory is `File exists`.

The host refuses a path with a `..` component, so each prefix is made
through its `path_normalize` form: `a/./b/..` is made as `a`. That is
exact here, though `path_normalize` is lexical. Every prefix before a
`..` has already been made or found to be a directory, and the host
refuses a symbolic link on the way, so `b/..` is the directory holding
`b`. A prefix that normalizes to nothing, such as `.`, is the working
directory and is passed over. `mkdir -p a/./b/../c` thus makes `a`,
`a/b` and `a/c`, and with `-v` names them `'a'`, `'a/./b'` and
`'a/./b/../c'`, as GNU does.

```ken
proc walk
      (cap : Cap AFull)
      (verbose : Bool)
      (operand : Bytes)
      (absolute : Bool)
      (done : List (List UInt8))
      (todo : List (List UInt8))
      (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match todo {
    Nil ↦ host_pure AFull Status status;
    Cons segment rest ↦
      match rest {
        Nil ↦
          host_bind
            AFull
            Outcome
            Status
            (ensure cap (MkPath absolute (snoc done segment)) IOError.AlreadyExists)
            (λoutcome.
              match outcome {
                Created ↦ announce verbose operand status;
                AlreadyDirectory ↦ host_pure AFull Status status;
                Refusal reason ↦ fail operand reason status
              });
        Cons _ _ ↦
          host_bind
            AFull
            Outcome
            Status
            (ensure cap (MkPath absolute (snoc done segment)) IOError.NotDirectory)
            (λoutcome.
              match outcome {
                Created ↦
                  host_bind
                    AFull
                    Status
                    Status
                    (announce
                      verbose
                      (path_render (MkPath absolute (snoc done segment)))
                      status)
                    (λnext. walk cap verbose operand absolute (snoc done segment) rest next);
                AlreadyDirectory ↦
                  walk cap verbose operand absolute (snoc done segment) rest status;
                Refusal reason ↦
                  fail (path_render (MkPath absolute (snoc done segment))) reason status
              })
      }
  }

fn snoc (done : List (List UInt8)) (segment : List UInt8) : List (List UInt8) =
  list_append (List UInt8) done (Cons (List UInt8) segment (Nil (List UInt8)))
```

An operand of slashes alone, such as `/`, has no components, so the walk
makes nothing and succeeds, as `mkdir -p /` does.

## Making one directory

`ensure` makes one prefix and says what happened. When the host reports
an existing entry, `file_metadata` tells a directory, which `-p` accepts,
from anything else, which is refused with `existing`: `Not a directory`
for a prefix and `File exists` for the whole operand.

```ken
data Outcome = Created | AlreadyDirectory | Refusal IOError

proc ensure
      (cap : Cap AFull) (place : Path) (existing : IOError)
    : HostIO AFull Outcome
    visits [FS] =
  match path_normalize place {
    MkPath absolute segments ↦
      match segments {
        Nil ↦ host_pure AFull Outcome AlreadyDirectory;
        Cons _ _ ↦
          host_bind
            AFull
            (Result FileError Unit)
            Outcome
            (host_fs
              AFull
              (Result FileError Unit)
              (create_directory AFull cap (path_render (MkPath absolute segments))))
            (λmade.
              match made {
                Ok _ ↦ host_pure AFull Outcome Created;
                Err problem ↦
                  match is_exists (cause problem) {
                    False ↦ host_pure AFull Outcome (Refusal (cause problem));
                    True ↦ existing_kind cap (path_render (MkPath absolute segments)) existing
                  }
              })
      }
  }

proc existing_kind
      (cap : Cap AFull) (path : Bytes) (existing : IOError)
    : HostIO AFull Outcome
    visits [FS] =
  host_bind
    AFull
    (Result FileError FileMetadata)
    Outcome
    (host_fs AFull (Result FileError FileMetadata) (file_metadata AFull cap path))
    (λfound.
      match found {
        Err problem ↦ host_pure AFull Outcome (Refusal (cause problem));
        Ok metadata ↦
          match metadata_kind metadata {
            FileKind.KDirectory ↦ host_pure AFull Outcome AlreadyDirectory;
            FileKind.KFile ↦ host_pure AFull Outcome (Refusal existing);
            FileKind.KSymlink ↦ host_pure AFull Outcome (Refusal existing);
            FileKind.KOther ↦ host_pure AFull Outcome (Refusal existing);
            FileKind.KFifo ↦ host_pure AFull Outcome (Refusal existing);
            FileKind.KSocket ↦ host_pure AFull Outcome (Refusal existing);
            FileKind.KBlockDevice ↦ host_pure AFull Outcome (Refusal existing);
            FileKind.KCharDevice ↦ host_pure AFull Outcome (Refusal existing)
          }
      })

fn is_exists (reason : IOError) : Bool =
  match reason {
    IOError.NotFound ↦ False;
    IOError.PermissionDenied ↦ False;
    IOError.CapabilityDenied ↦ False;
    IOError.BrokenPipe ↦ False;
    IOError.Interrupted ↦ False;
    IOError.AlreadyExists ↦ True;
    IOError.InvalidInput ↦ False;
    IOError.IsDirectory ↦ False;
    IOError.NotDirectory ↦ False;
    IOError.NotEmpty ↦ False;
    IOError.Unsupported ↦ False;
    IOError.Revoked ↦ False;
    IOError.Other _ ↦ False
  }
```

## Messages and quoting

GNU quotes a name in two styles. A failure, on stderr, quotes it in the
locale style: in single quotes, with `\\` and `\'` for a backslash and an
apostrophe, `\n` and the other C escapes for the bytes that have one, and
three octal digits for any other byte below 32 or above 126:

    mkdir: cannot create directory 'it\'s/q': No such file or directory

A `-v` line, on stdout, quotes it as a shell word, and always quotes it.
A name with an apostrophe and none of `"$\`!` or a control byte goes in
double quotes, as `"it's"`. Any other name goes in single quotes, an
apostrophe written `'\''`. Each run of control bytes leaves the quotes for
a `$'...'` word holding its escapes, so `n<LF>l` is written
`'n'$'\n''l'`:

    mkdir: created directory 'n'$'\n''l'

```ken
proc fail
      (name : Bytes) (reason : IOError) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Status
    (host_console
      AFull
      (Result IOError Unit)
      (write
        ConsoleStream.Stderr
        (bytes_concat
          (t "mkdir: cannot create directory ")
          (bytes_concat
            (locale_quoted name)
            (bytes_concat (t ": ") (bytes_concat (describe reason) (t "\n")))))))
    (λ_.
      match status {
        MkStatus _ write_failed ↦ host_pure AFull Status (MkStatus True write_failed)
      })

-- Under -v, one line on stdout. A failed write is remembered for the end
-- of the run, as GNU does, and the run goes on.
proc announce
      (verbose : Bool) (name : Bytes) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match verbose {
    False ↦ host_pure AFull Status status;
    True ↦
      host_bind
        AFull
        (Result IOError Unit)
        Status
        (host_console
          AFull
          (Result IOError Unit)
          (write
            ConsoleStream.Stdout
            (bytes_concat
              (t "mkdir: created directory ")
              (bytes_concat (shell_quoted name) (t "\n")))))
        (λwritten.
          match written {
            Ok _ ↦ host_pure AFull Status status;
            Err _ ↦
              match status {
                MkStatus failed _ ↦ host_pure AFull Status (MkStatus failed True)
              }
          })
  }

fn locale_quoted (name : Bytes) : Bytes =
  list_to_bytes (Cons UInt8 (39 : UInt8) (locale_body (bytes_to_list name)))

-- The name's bytes after the opening quote, then the closing quote.
fn locale_body (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (39 : UInt8) (Nil UInt8);
    Cons octet rest ↦ list_append UInt8 (locale_byte octet) (locale_body rest)
  }

fn locale_byte (octet : UInt8) : List UInt8 =
  match is_byte octet (92 : Int) {
    True ↦ two (92 : UInt8) (92 : UInt8);
    False ↦
      match is_byte octet (39 : Int) {
        True ↦ two (92 : UInt8) (39 : UInt8);
        False ↦
          match is_control octet {
            True ↦ escaped octet;
            False ↦ Cons UInt8 octet (Nil UInt8)
          }
      }
  }

fn shell_quoted (name : Bytes) : Bytes =
  match double_quotable (bytes_to_list name) {
    True ↦ bytes_concat (t "\"") (bytes_concat name (t "\""));
    False ↦ list_to_bytes (Cons UInt8 (39 : UInt8) (in_single (bytes_to_list name)))
  }

-- An apostrophe, and nothing a shell expands or escapes inside double
-- quotes.
fn double_quotable (octets : List UInt8) : Bool =
  match any_byte is_apostrophe octets {
    False ↦ False;
    True ↦ not (any_byte is_double_quote_special octets)
  }

-- The rest of a shell word whose single quotes are open.
fn in_single (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (39 : UInt8) (Nil UInt8);
    Cons octet rest ↦
      match is_apostrophe octet {
        True ↦ list_append UInt8 apostrophe_word (in_single rest);
        False ↦
          match is_control octet {
            True ↦
              list_append
                UInt8
                dollar_open
                (list_append UInt8 (escaped octet) (in_dollar rest));
            False ↦ Cons UInt8 octet (in_single rest)
          }
      }
  }

-- The rest of a shell word inside a `$'...'` run.
fn in_dollar (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Cons UInt8 (39 : UInt8) (Nil UInt8);
    Cons octet rest ↦
      match is_apostrophe octet {
        True ↦ list_append UInt8 apostrophe_word (in_single rest);
        False ↦
          match is_control octet {
            True ↦ list_append UInt8 (escaped octet) (in_dollar rest);
            False ↦
              Cons UInt8 (39 : UInt8)
              (Cons UInt8 (39 : UInt8)
              (Cons UInt8 octet
              (in_single rest)))
          }
      }
  }

-- '\'' closes the open quotes, writes an escaped apostrophe and reopens.
const apostrophe_word : List UInt8 =
  list_append UInt8 (two (39 : UInt8) (92 : UInt8)) (two (39 : UInt8) (39 : UInt8))

const dollar_open : List UInt8 = Cons UInt8 (39 : UInt8) (two (36 : UInt8) (39 : UInt8))

-- A backslash and the C escape letter, or three octal digits.
fn escaped (octet : UInt8) : List UInt8 =
  match c_letter (uint8_to_int octet) {
    Some letter ↦ two (92 : UInt8) letter;
    None ↦
      Cons UInt8 (92 : UInt8)
      (Cons UInt8 (digit (div_int (uint8_to_int octet) (64 : Int)))
      (two
        (digit (mod_int (div_int (uint8_to_int octet) (8 : Int)) (8 : Int)))
        (digit (mod_int (uint8_to_int octet) (8 : Int)))))
  }

fn c_letter (code : Int) : Option UInt8 =
  match eq_int code (7 : Int) {
    True ↦ Some UInt8 (97 : UInt8);
    False ↦
      match eq_int code (8 : Int) {
        True ↦ Some UInt8 (98 : UInt8);
        False ↦
          match eq_int code (9 : Int) {
            True ↦ Some UInt8 (116 : UInt8);
            False ↦
              match eq_int code (10 : Int) {
                True ↦ Some UInt8 (110 : UInt8);
                False ↦
                  match eq_int code (11 : Int) {
                    True ↦ Some UInt8 (118 : UInt8);
                    False ↦
                      match eq_int code (12 : Int) {
                        True ↦ Some UInt8 (102 : UInt8);
                        False ↦
                          match eq_int code (13 : Int) {
                            True ↦ Some UInt8 (114 : UInt8);
                            False ↦ None UInt8
                          }
                      }
                  }
              }
          }
      }
  }

-- The octal digit's byte; the value is always below 8.
fn digit (value : Int) : UInt8 =
  match intToUInt8 (add_int (48 : Int) value) {
    Some octet ↦ octet;
    None ↦ (63 : UInt8)
  }

-- Below 32 or above 126.
fn is_control (octet : UInt8) : Bool =
  match leq_int (32 : Int) (uint8_to_int octet) {
    False ↦ True;
    True ↦ leq_int (127 : Int) (uint8_to_int octet)
  }

fn is_apostrophe (octet : UInt8) : Bool = is_byte octet (39 : Int)

fn is_double_quote_special (octet : UInt8) : Bool =
  match is_control octet {
    True ↦ True;
    False ↦
      match is_byte octet (34 : Int) {
        True ↦ True;
        False ↦
          match is_byte octet (36 : Int) {
            True ↦ True;
            False ↦
              match is_byte octet (92 : Int) {
                True ↦ True;
                False ↦
                  match is_byte octet (96 : Int) {
                    True ↦ True;
                    False ↦ is_byte octet (33 : Int)
                  }
              }
          }
      }
  }

-- The C library's text for each host error. Ken's own refusals have no
-- errno and print their own words.
fn describe (reason : IOError) : Bytes =
  match reason {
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
```

## Exit codes

- **0:** Every DIR was made, or under `-p` was already a directory.
- **1:** A DIR could not be made, and stderr says which; the later DIRs
  were still made. Or an option was refused, or there was no DIR, and
  stderr says so with GNU's `Try` line. Or a `-v` line could not be
  written, and stderr ends with `mkdir: write error`.

```ken
proc finish (status : Status) : HostIO AFull ExitCode visits [Console] =
  match status {
    MkStatus failed write_failed ↦
      match write_failed {
        True ↦ say (t "mkdir: write error\n") (ExitCode.Failure 1);
        False ↦
          match failed {
            True ↦ host_pure AFull ExitCode (ExitCode.Failure 1);
            False ↦ host_pure AFull ExitCode ExitCode.Success
          }
      }
  }

proc refuse (problem : Bytes) : HostIO AFull ExitCode visits [Console] =
  say
    (bytes_concat
      (t "mkdir: ")
      (bytes_concat problem (t "\nTry 'mkdir --help' for more information.\n")))
    (ExitCode.Failure 1)

-- Writes `message` to stderr and exits with `code`. A failure to write it
-- is not reported.
proc say (message : Bytes) (code : ExitCode) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stderr message))
    (λ_. host_pure AFull ExitCode code)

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

fn two (first : UInt8) (second : UInt8) : List UInt8 =
  Cons UInt8 first (Cons UInt8 second (Nil UInt8))

fn one_byte (octet : UInt8) : Bytes = list_to_bytes (Cons UInt8 octet (Nil UInt8))

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Divergences from GNU mkdir

- **Options.** GNU also takes `-m MODE`, `-Z`, `--context`, the long
  options `--parents`, `--verbose` and `--mode`, `--help` and `--version`.
  The tool refuses each the way GNU refuses an unknown option, with exit 1:
  `-m` and `-Z` print `invalid option -- 'm'` and `-- 'Z'`, and every long
  option prints `unrecognized option '--parents'` and so on, then the `Try`
  line.
- **Permission bits.** A new directory gets the host's mode. The tool
  passes no mode and does not apply GNU's `-p` rule for the parents it
  makes.
- **Paths the host refuses.** The host gives a program only the working
  directory and what is below it, and refuses with `Capability denied` an
  absolute path other than `/` itself, a path with a `..` component, and a
  path through a symbolic link. GNU makes those directories. So
  `mkdir /tmp/d` and `mkdir -p ../d` report `Capability denied`, and so
  does `mkdir a/../b` without `-p`; with `-p`, `..` works within the
  working directory, as described in the `-p` walk.
- **A last component of `.`.** `mkdir a/.` reports `Invalid argument`,
  the host's refusal, where GNU reports `File exists` if `a` exists and
  `No such file or directory` if not. Without `-p` the tool sends the
  operand as written; with `-p` the prefix becomes `a`, and the run
  matches GNU.
- **Doubled slashes in a `-v` or error name under `-p`.** A prefix is
  rendered from its components, so `mkdir -pv a//b/c` names `'a/b'` where
  GNU names `'a//b'`. The whole operand is named as written.
- **Write errors.** A failed `-v` write prints `mkdir: write error` at the
  end of the run, as GNU does, but without GNU's `: No space left on
  device`, since the host's error for it has no errno text here.

## Authoring findings

- **The host refuses `.` and `/`.** `create_directory` refuses `.` with
  `InvalidInput` and `/` with `CapabilityDenied`, where POSIX `mkdir`
  fails with `EEXIST`, and refuses an empty path with `InvalidInput`,
  where POSIX gives `ENOENT`. The tool answers those three operands itself,
  since each names the working directory, the root or nothing, which needs
  no host call. The refusals come from the host's capability path check,
  not from this program.
- **No `..` through the capability.** `-p` over a path with `..` is only
  possible because the walk can normalize each prefix after making the one
  before it. A tool that cannot check its prefixes, such as `mkdir` without
  `-p`, has no exact way to resolve `..`, so it reports the host's refusal.
- **Quoting is written here, twice.** No catalog package quotes a name the
  way GNU's messages do, so `locale_quoted` and `shell_quoted` are local,
  as the quoting in `examples/sha256sum` and `examples/env` is. The Spec
  contract `SPEC-TEXT-DIAGNOSTIC-OPERAND-QUOTING` is in flight; once its
  package lands, the tool should use it and drop both functions.
- **No wildcard arm.** `is_exists` and `describe` spell out all thirteen
  `IOError` cases, because a `_` arm is refused.
