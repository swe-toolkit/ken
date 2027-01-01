# `mkdir`: make directories

`mkdir [OPTION]... DIR...` makes each DIR, as GNU `mkdir` 9.7 does
with `LC_ALL=C`. It writes the same stdout and stderr, exits with the
same status, and leaves the same directories behind. Run it with
filesystem write access, from the directory the operands are relative to:

```sh
ken run examples/mkdir/mkdir.ken.md -- [OPTION]... DIR...
```

| Option | Effect |
|---|---|
| `-p`, `--parents` | make missing parents too, and accept a DIR that is a directory |
| `-v`, `--verbose` | print a line for each directory that was made |
| `--help`, `--version` | print this tool's text and exit |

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

The program declares `program capabilities FS FullAccess "/" FollowWithinScope`:
making a directory is a write, and the tool may do it wherever its user may,
also through links. It calls the prelude's `create_directory` through its
checked wrapper in `Capability.Filesystem.Authority`. `RootExecution Allow` lets
root run it. Paths are split by `Capability.Filesystem.Path.Posix`.

`main` reads the options and then makes the operands in order. A refused
option or a missing operand ends the run before any directory is made.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority (FS, create_directory)

import Capability.Filesystem.Path.Posix (Path, MkPath, path_parse, path_render)

import Capability.Filesystem.TreeWalk (target_metadata)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    OwnText,
    Valueless,
    first_operand_ends,
    letter_and_name,
    letters_once,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, complain, finish, finish_early, no_report, put_text)

import Capability.System.ErrorText (io_error_errno, io_error_text)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (list_append, reverse)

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
        MkProcessInput argv env _ ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early FullAccess b"mkdir" ending;
            Ok asked ↦
              match asked {
                MkAsked parents verbose operands ↦
                  match reverse Bytes operands {
                    Nil ↦ finish_early FullAccess b"mkdir" (misuse b"mkdir" b"missing operand");
                    Cons first rest ↦
                      host_bind
                        FullAccess
                        Report
                        ExitCode
                        (make_all cap parents verbose (Cons Bytes first rest) no_report)
                        (finish FullAccess b"mkdir")
                  }
              }
          }
      }
  }

proc make_all
      (cap : Cap FullAccess)
      (parents : Bool)
      (verbose : Bool)
      (operands : List Bytes)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure FullAccess Report report;
    Cons operand rest ↦
      host_bind
        FullAccess
        Report
        Report
        (make_one cap parents verbose operand report)
        (λnext. make_all cap parents verbose rest next)
  }

-- An empty operand names nothing, as POSIX says an empty path does, so it
-- is reported without asking the host.
proc make_one
      (cap : Cap FullAccess)
      (parents : Bool)
      (verbose : Bool)
      (operand : Bytes)
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match bytes_to_list operand {
    Nil ↦ fail operand IOError.NotFound report;
    Cons _ _ ↦
      match parents {
        False ↦ make_plain cap verbose operand report;
        True ↦
          match path_parse operand {
            MkPath absolute segments ↦
              walk cap verbose operand absolute (Nil (List UInt8)) segments report
          }
      }
  }
```

## Options

Options may stand before, between or after the DIRs, until `--`. If
`POSIXLY_CORRECT` is in the environment, the first DIR ends them, so `mkdir a -p`
makes two directories then. Letters may share an argument, as in `-pv`. A lone
dash and an empty argument are DIRs.

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from this list. The first `--help`, `--version` or refused option ends the run,
before any directory is made.

```ken
-- The tool's own name for each option.
data Meaning = Parents | Verbose | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'p'
      Proved
      b"--parents"
      Valueless
      b"make missing parents too, accept an existing directory"
      Parents)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'v'
      Proved
      b"--verbose"
      Valueless
      b"print a line for each directory that was made"
      Verbose)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning)))))

theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved

-- `-p`, `-v`, and the DIRs so far, the last one first.
data Asked = MkAsked Bool Bool (List Bytes)

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Asked =
  read_described
    Meaning
    Asked
    b"mkdir"
    options
    posix
    after_argument
    (MkAsked False False (Nil Bytes))
    argv

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked parents verbose operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Asked (MkAsked parents verbose (Cons Bytes operand operands));
        ChosenOption meaning _ ↦
          match meaning {
            Parents ↦ Ok Ending Asked (MkAsked True verbose operands);
            Verbose ↦ Ok Ending Asked (MkAsked parents True operands);
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"mkdir (Ken examples)\n")
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: mkdir [OPTION]... DIR...\n"
    (Cons Bytes b"Make each DIR, which must not be there yet.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))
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
      (cap : Cap FullAccess) (verbose : Bool) (operand : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match path_parse operand {
    MkPath _ segments ↦
      match ends_in_dots segments {
        True ↦
          host_bind
            FullAccess
            (Result IOError FileMetadata)
            Report
            (target_metadata FullAccess cap operand)
            (λfound.
              match found {
                Ok _ ↦ fail operand IOError.AlreadyExists report;
                Err reason ↦ fail operand reason report
              });
        False ↦
          host_bind
            FullAccess
            (Result FileError Unit)
            Report
            (host_fs
              FullAccess
              (Result FileError Unit)
              (create_directory FullAccess cap operand))
            (λmade.
              match made {
                Ok _ ↦ announce verbose operand report;
                Err problem ↦ fail operand (cause problem) report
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
      (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match todo {
    Nil ↦ host_pure FullAccess Report report;
    Cons segment rest ↦
      match rest {
        Nil ↦
          host_bind
            FullAccess
            Outcome
            Report
            (ensure cap (MkPath absolute (snoc done segment)) IOError.AlreadyExists)
            (λoutcome.
              match outcome {
                Created ↦ announce verbose operand report;
                AlreadyDirectory ↦ host_pure FullAccess Report report;
                Refusal reason ↦ fail operand reason report;
                Unseen reason ↦ fail_as b"cannot stat " operand reason report
              });
        Cons _ _ ↦
          host_bind
            FullAccess
            Outcome
            Report
            (ensure cap (MkPath absolute (snoc done segment)) IOError.NotDirectory)
            (λoutcome.
              match outcome {
                Created ↦
                  host_bind
                    FullAccess
                    Report
                    Report
                    (announce
                      verbose
                      (path_render (MkPath absolute (snoc done segment)))
                      report)
                    (λnext. walk cap verbose operand absolute (snoc done segment) rest next);
                AlreadyDirectory ↦
                  walk cap verbose operand absolute (snoc done segment) rest report;
                Refusal reason ↦
                  fail (path_render (MkPath absolute (snoc done segment))) reason report;
                Unseen reason ↦
                  fail (path_render (MkPath absolute (snoc done segment))) reason report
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
      (name : Bytes) (reason : IOError) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  fail_as b"cannot create directory " name reason report

proc fail_as
      (what : Bytes) (name : Bytes) (reason : IOError) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  complain
    FullAccess
    b"mkdir"
    (bytes_concat what (around (quote_operand_bytes name) b": " (io_error_text reason)))
    report

-- Under `-v`, one line on stdout. A lost line is remembered for the end of the run, as GNU
-- does, and the run goes on.
proc announce
      (verbose : Bool) (name : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match verbose {
    False ↦ host_pure FullAccess Report report;
    True ↦
      put_text
        FullAccess
        (around b"mkdir: created directory " (shell_escape_always_bytes name) b"\n")
        report
  }
```

## Exit codes

- **0:** Every DIR was made, or under `-p` was already a directory. Or the text of
  `--help` or `--version` was written.
- **1:** A DIR could not be made, and stderr says which; the later DIRs
  were still made. Or an option was refused, or there was no DIR, and
  stderr says so with GNU's `Try` line. Or a line on stdout could not be
  written, and stderr ends with `mkdir: write error: REASON`, unless the reader
  of a pipe has gone.

`Capability.Process.Report` keeps what went wrong until the end. GNU gives the
reason for a failed write only if it is still known there. A message on stderr
after the last lost line makes GNU forget it, and the line is then `mkdir: write
error`.

## Divergences from GNU mkdir

- **The mode.** GNU also takes `-m MODE` and `--mode=MODE`, and `-Z` and
  `--context` for SELinux. The tool refuses them as GNU refuses an option that it
  does not know, and does not name them where a short start fits several.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** `ken` ignores SIGPIPE. So the tool goes on to
  the last DIR, and exits with 1 without a word about it. GNU is ended by the signal
  at its next message or when enough `-v` lines have been written, and the later
  directories are not made.
- **A closed standard output** takes every `-v` line, with exit 0. GNU prints
  `mkdir: write error: Bad file descriptor` and exits with 1.
- **Permission bits.** A new directory gets the host's mode. The tool
  passes no mode and does not apply GNU's `-p` rule for the parents it
  makes.
- **Doubled slashes in a `-v` or error name under `-p`.** A prefix is
  rendered from its components, so `mkdir -pv a//b/c` names `'a/b'` where
  GNU names `'a//b'`. The whole operand is named as written.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 16 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  750 generated command lines, and leaves the same directories. The rows of the test
  run it under `ken run` only.
