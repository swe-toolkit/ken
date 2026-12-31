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

## The entry point

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`:
making a directory is a write, and the tool may do it wherever its user may,
also through links. It calls the prelude's `create_directory` through its
checked wrapper in `Capability.Filesystem.Authority`. `RootExecution Allow` lets
root run it. Paths are split by `Capability.Filesystem.Path.Posix`. The tool
runs in the interpreter and makes no native parity claim.

`main` reads the options and then makes the operands in order. A refused
option or a missing operand ends the run before any directory is made.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (FS, create_directory)

import Capability.Filesystem.Path.Posix (Path, MkPath, path_parse, path_render)

import Capability.Filesystem.TreeWalk (target_metadata)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    io_error_errno,
    io_error_text,
    write_error_text)

import Data.Collections.Derived (list_append)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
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
                    FullAccess
                    Status
                    ExitCode
                    (make_all cap parents verbose operands (MkStatus False NoneLost))
                    (λstatus. finish status)
              }
          }
      }
  }

-- Whether an operand failed, and what became of the `-v` lines.
data Status = MkStatus Bool LostOutput

proc make_all
      (cap : Cap FullAccess)
      (parents : Bool)
      (verbose : Bool)
      (operands : List Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure FullAccess Status status;
    Cons operand rest ↦
      host_bind
        FullAccess
        Status
        Status
        (make_one cap parents verbose operand status)
        (λnext. make_all cap parents verbose rest next)
  }

-- An empty operand names nothing, as POSIX says an empty path does, so it
-- is reported without asking the host.
proc make_one
      (cap : Cap FullAccess)
      (parents : Bool)
      (verbose : Bool)
      (operand : Bytes)
      (status : Status)
    : HostIO FullAccess Status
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

Without `-p` the operand goes to the host as written, so a trailing slash and a
doubled slash keep the meaning the host gives them: `mkdir y//` makes `y`, and
`mkdir file/` reports `File exists`. The one exception is an operand whose last
component is `.` or `..`, and `/`. It names a directory by something other than
its name in a folder, so it can't be made. The host refuses such a path as
`Invalid argument`, where the kernel says `File exists`, or why it could not get
there. So the tool looks at what the operand leads to.

```ken
proc make_plain
      (cap : Cap FullAccess) (verbose : Bool) (operand : Bytes) (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  match path_parse operand {
    MkPath _ segments ↦
      match ends_in_dots segments {
        True ↦
          host_bind
            FullAccess
            (Result IOError FileMetadata)
            Status
            (target_metadata FullAccess cap operand)
            (λfound.
              match found {
                Ok _ ↦ fail operand IOError.AlreadyExists status;
                Err reason ↦ fail operand reason status
              });
        False ↦
          host_bind
            FullAccess
            (Result FileError Unit)
            Status
            (host_fs
              FullAccess
              (Result FileError Unit)
              (create_directory FullAccess cap operand))
            (λmade.
              match made {
                Ok _ ↦ announce verbose operand status;
                Err problem ↦ fail operand (cause problem) status
              })
      }
  }

-- Whether the last component is `.` or `..`, or there is none.
fn ends_in_dots (segments : List (List UInt8)) : Bool =
  match segments {
    Nil ↦ True;
    Cons segment rest ↦
      match rest {
        Nil ↦ is_dots (list_to_bytes segment);
        Cons _ _ ↦ ends_in_dots rest
      }
  }

fn is_dots (segment : Bytes) : Bool =
  match segment {
    b"." ↦ True;
    b".." ↦ True;
    _ ↦ False
  }

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }
```

## The `-p` walk

`create_directory` makes only the last component of its path, so `-p` calls it
once for each prefix of the operand, from the first component to the whole
operand. `path_parse` splits the operand into its components, and a prefix is
the first k of them. The walk stops at the first prefix that cannot be made, and
names that prefix: `mkdir -p file/z` reports `'file': Not a directory`. A prefix
that is already a directory, or a link to one, is passed over silently. The last
step is the whole operand, named as written, and an existing entry there that is
not a directory is `File exists`.

A prefix that ends in `.` or `..` is a directory if the one before it is, so it
is passed over too. `mkdir -p a/./b/../c` thus makes `a`, `a/b` and `a/c`, and
with `-v` names them `'a'`, `'a/./b'` and `'a/./b/../c'`, as GNU does.

```ken
proc walk
      (cap : Cap FullAccess)
      (verbose : Bool)
      (operand : Bytes)
      (absolute : Bool)
      (done : List (List UInt8))
      (todo : List (List UInt8))
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  match todo {
    Nil ↦ host_pure FullAccess Status status;
    Cons segment rest ↦
      match rest {
        Nil ↦
          host_bind
            FullAccess
            Outcome
            Status
            (ensure cap (MkPath absolute (snoc done segment)) IOError.AlreadyExists)
            (λoutcome.
              match outcome {
                Created ↦ announce verbose operand status;
                AlreadyDirectory ↦ host_pure FullAccess Status status;
                Refusal reason ↦ fail operand reason status;
                Unseen reason ↦ fail_as (t "cannot stat ") operand reason status
              });
        Cons _ _ ↦
          host_bind
            FullAccess
            Outcome
            Status
            (ensure cap (MkPath absolute (snoc done segment)) IOError.NotDirectory)
            (λoutcome.
              match outcome {
                Created ↦
                  host_bind
                    FullAccess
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
                  fail (path_render (MkPath absolute (snoc done segment))) reason status;
                Unseen reason ↦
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

`ensure` makes one prefix and says what happened. When the host reports an
existing entry, `target_metadata` tells a directory, which `-p` accepts, from
anything else, which is refused with `existing`: `Not a directory` for a prefix
and `File exists` for the whole operand. A link that leads nowhere is `File
exists` in both places. If the host can't tell where a link leads, GNU says
`cannot stat` for the whole operand, and `cannot create directory` for a prefix.

```ken
data Outcome = Created | AlreadyDirectory | Refusal IOError | Unseen IOError

proc ensure
      (cap : Cap FullAccess) (place : Path) (existing : IOError)
    : HostIO FullAccess Outcome
    visits [FS] =
  match place {
    MkPath _ segments ↦
      match ends_in_dots segments {
        True ↦ existing_kind cap (path_render place) existing;
        False ↦
          host_bind
            FullAccess
            (Result FileError Unit)
            Outcome
            (host_fs
              FullAccess
              (Result FileError Unit)
              (create_directory FullAccess cap (path_render place)))
            (λmade.
              match made {
                Ok _ ↦ host_pure FullAccess Outcome Created;
                Err problem ↦
                  match is_exists (cause problem) {
                    False ↦ host_pure FullAccess Outcome (Refusal (cause problem));
                    True ↦ existing_kind cap (path_render place) existing
                  }
              })
      }
  }

proc existing_kind
      (cap : Cap FullAccess) (path : Bytes) (existing : IOError)
    : HostIO FullAccess Outcome
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileMetadata)
    Outcome
    (target_metadata FullAccess cap path)
    (λfound.
      host_pure
        FullAccess
        Outcome
        (match found {
          Err reason ↦
            match is_missing reason {
              True ↦ Refusal IOError.AlreadyExists;
              False ↦ Unseen reason
            };
          Ok metadata ↦
            match metadata_kind metadata {
              FileKind.KDirectory ↦ AlreadyDirectory;
              FileKind.KFile ↦ Refusal existing;
              FileKind.KSymlink ↦ Refusal existing;
              FileKind.KOther ↦ Refusal existing;
              FileKind.KFifo ↦ Refusal existing;
              FileKind.KSocket ↦ Refusal existing;
              FileKind.KBlockDevice ↦ Refusal existing;
              FileKind.KCharDevice ↦ Refusal existing
            }
        }))

fn is_missing (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ False;
    Some errno ↦ eq_int errno 2
  }

fn is_exists (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ False;
    Some errno ↦ eq_int errno 17
  }
```

## Messages and quoting

GNU quotes a name in two styles. A failure, on stderr, quotes it in the
locale style: in single quotes, with `\\` and `\'` for a backslash and an
apostrophe, `\n` and the other C escapes for the bytes that have one, and
three octal digits for any other byte below 32 or above 126:

    mkdir: cannot create directory 'it\'s/q': No such file or directory

`quote_operand_bytes` from `Data.Text.OperandQuote` writes this style.

A `-v` line, on stdout, quotes it as a shell word, and always quotes it.
`shell_escape_always_bytes` from `Data.Text.ShellEscape` writes this style.
A name with an apostrophe goes in double quotes, as `"it's"`, if every
other byte is one that GNU allows there. Any other name goes in single
quotes, an apostrophe written `'\''`, so `it's*` is written `'it'\''s*'`.
Each run of control bytes leaves the quotes for a `$'...'` word holding its
escapes, so `n<LF>l` is written `'n'$'\n''l'`:

    mkdir: created directory 'n'$'\n''l'

```ken
proc fail
      (name : Bytes) (reason : IOError) (status : Status)
    : HostIO FullAccess Status
    visits [Console] =
  fail_as (t "cannot create directory ") name reason status

proc fail_as
      (what : Bytes) (name : Bytes) (reason : IOError) (status : Status)
    : HostIO FullAccess Status
    visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Status
    (host_console
      FullAccess
      (Result IOError Unit)
      (write
        ConsoleStream.Stderr
        (bytes_concat
          (t "mkdir: ")
          (bytes_concat
            what
            (bytes_concat
              (quote_operand_bytes name)
              (bytes_concat (t ": ") (bytes_concat (io_error_text reason) (t "\n"))))))))
    (λ_.
      match status {
        MkStatus _ output ↦ host_pure FullAccess Status (MkStatus True (after_message output))
      })

-- Under -v, one line on stdout. A failed write is remembered for the end
-- of the run, as GNU does, and the run goes on.
proc announce
      (verbose : Bool) (name : Bytes) (status : Status)
    : HostIO FullAccess Status
    visits [Console] =
  match verbose {
    False ↦ host_pure FullAccess Status status;
    True ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        Status
        (host_console
          FullAccess
          (Result IOError Unit)
          (write
            ConsoleStream.Stdout
            (bytes_concat
              (t "mkdir: created directory ")
              (bytes_concat (shell_escape_always_bytes name) (t "\n")))))
        (λwritten.
          match status {
            MkStatus failed output ↦
              host_pure FullAccess Status (MkStatus failed (after_write written output))
          })
  }
```

## Exit codes

- **0:** Every DIR was made, or under `-p` was already a directory.
- **1:** A DIR could not be made, and stderr says which; the later DIRs
  were still made. Or an option was refused, or there was no DIR, and
  stderr says so with GNU's `Try` line. Or a `-v` line could not be
  written, and stderr ends with `mkdir: write error: REASON`.

GNU gives the reason for a failed write only if it is still known at the end.
A message on stderr after the last lost line makes GNU forget it, and the line
is then `mkdir: write error`.

```ken
proc finish (status : Status) : HostIO FullAccess ExitCode visits [Console] =
  match status {
    MkStatus failed output ↦
      match write_error_text output {
        Some problem ↦
          say (bytes_concat (t "mkdir: ") (bytes_concat problem (t "\n"))) (ExitCode.Failure 1);
        None ↦
          match failed {
            True ↦ host_pure FullAccess ExitCode (ExitCode.Failure 1);
            False ↦ host_pure FullAccess ExitCode ExitCode.Success
          }
      }
  }

proc refuse (problem : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  say
    (bytes_concat
      (t "mkdir: ")
      (bytes_concat problem (t "\nTry 'mkdir --help' for more information.\n")))
    (ExitCode.Failure 1)

-- Writes `message` to stderr and exits with `code`. A failure to write it
-- is not reported.
proc say (message : Bytes) (code : ExitCode) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stderr message))
    (λ_. host_pure FullAccess ExitCode code)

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
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand, so `mkdir a -p` makes two directories, `a` and `-p`.
- **Permission bits.** A new directory gets the host's mode. The tool
  passes no mode and does not apply GNU's `-p` rule for the parents it
  makes.
- **Doubled slashes in a `-v` or error name under `-p`.** A prefix is
  rendered from its components, so `mkdir -pv a//b/c` names `'a/b'` where
  GNU names `'a//b'`. The whole operand is named as written.
