# `rmdir`: remove empty directories

`rmdir [-p] [-v] [--] DIRECTORY...` removes each DIRECTORY if it is empty, as GNU
`rmdir` 9.7 does with `LC_ALL=C`. It writes the same stdout and stderr, exits
with the same status, and leaves the same directories behind. Run it with
filesystem write access, from the directory the operands are relative to:

```sh
ken run examples/rmdir/rmdir.ken.md -- [-p] [-v] [--] DIRECTORY...
```

- **`-p`** also removes the parents that the operand names: `rmdir -p a/b/c`
  removes `a/b/c`, then `a/b`, then `a`.
- **`-v`** names each directory before the attempt to remove it.

A directory that is not empty stays, and so does everything in it. No operand
makes the tool remove a file or a symbolic link.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [An operand and its parents](#an-operand-and-its-parents)
4. [One attempt](#one-attempt)
5. [A link with a slash after it](#a-link-with-a-slash-after-it)
6. [Messages](#messages)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## The program

The operands are taken in order, and one that fails does not stop the later ones.
A refused option ends the run before anything is removed.

`FollowWithinScope` lets the host follow a link on the way to a directory, as long
as it stays below the working directory. So `rmdir l/b` removes `a/b` if `l` leads
to `a`, as in GNU.

```ken
program capabilities FS AFull FollowWithinScope

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (FS, file_metadata, remove_directory)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText
  (LostOutput, NoneLost, after_message, after_write, io_error_text, write_error_text)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Sums.Combinators (is_some)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match parse
            (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
            (MkOptions False False)
            argv {
            Refused problem ↦ refuse problem;
            Parsed options operands ↦
              match operands {
                Nil ↦ refuse b"missing operand";
                Cons _ _ ↦
                  host_bind
                    AFull
                    Status
                    ExitCode
                    (remove_operands cap options operands (MkStatus False NoneLost))
                    (λstatus. finish status)
              }
          }
      }
  }

-- Whether an attempt failed, and what became of the `-v` lines.
data Status = MkStatus Bool LostOutput

proc remove_operands
      (cap : Cap AFull) (options : Options) (operands : List Bytes) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure AFull Status status;
    Cons operand rest ↦
      host_bind
        AFull
        Status
        Status
        (remove_operand cap options operand status)
        (λnext. remove_operands cap options rest next)
  }
```

## Options

GNU reads options anywhere among the operands, until `--`; every argument after
`--` is an operand. With `POSIXLY_CORRECT` in the environment, even empty, the
first operand ends the options too: `rmdir a -v` then looks for a directory `-v`.
A `--` after that operand is an operand itself. Letters may share a cluster
(`-pv`). A lone dash and an empty argument are operands. Any other option letter,
and any long option, ends the run with GNU's message and its `Try` line. The first
refused option in argument order is the one named.

```ken
-- -p and -v.
data Options = MkOptions Bool Bool

fn parents_too (options : Options) : Bool =
  match options {
    MkOptions yes _ ↦ yes
  }

fn verbose (options : Options) : Bool =
  match options {
    MkOptions _ yes ↦ yes
  }

data Argument = Operand | EndOfOptions | LongOption | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons dash rest ↦
      match is_byte dash 45 {
        False ↦ Operand;
        True ↦
          match rest {
            Nil ↦ Operand;
            Cons second more ↦
              match is_byte second 45 {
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

-- The options so far, or the first letter that is none.
data Letters = Flags Options | BadLetter UInt8

fn letters (options : Options) (cluster : List UInt8) : Letters =
  match cluster {
    Nil ↦ Flags options;
    Cons letter more ↦
      match options {
        MkOptions p v ↦
          match uint8_to_int letter {
            112 ↦ letters (MkOptions True v) more;
            118 ↦ letters (MkOptions p True) more;
            _ ↦ BadLetter letter
          }
      }
  }

data Parse = Parsed Options (List Bytes) | Refused Bytes

-- `posix` says whether the first operand ends the options.
fn parse (posix : Bool) (options : Options) (args : List Bytes) : Parse =
  match args {
    Nil ↦ Parsed options (Nil Bytes);
    Cons argument rest ↦
      match argument_kind argument {
        Operand ↦
          match posix {
            True ↦ Parsed options args;
            False ↦
              match parse posix options rest {
                Refused problem ↦ Refused problem;
                Parsed later operands ↦ Parsed later (Cons Bytes argument operands)
              }
          };
        EndOfOptions ↦ Parsed options rest;
        LongOption ↦ Refused (around b"unrecognized option '" argument b"'");
        ShortOptions cluster ↦
          match letters options cluster {
            BadLetter letter ↦
              Refused
                (around
                  b"invalid option -- '"
                  (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                  b"'");
            Flags now ↦ parse posix now rest
          }
      }
  }
```

## An operand and its parents

**The parents are read off the operand's text.** They are not looked up. Each is
the text before it without its last name and without the slashes around that name:
after `a//b/c///` come `a//b` and `a`. A `.` is a name like any other, so after
`./a/b` come `./a` and `.`, and `.` cannot be removed.

`steps` cuts the text before each run of slashes. It gives the last piece first,
and the octets of each piece backwards. The slashes at the end belong to no piece.
The parent is what remains without the first piece.

    a//b/c///   is cut into   c/   b//   a

`climb` removes parents until one fails. That one is reported, and those above it
are not tried.

```ken
const slash : Int = 47

fn is_slash (octet : UInt8) : Bool = is_byte octet slash

-- `named` says whether the piece has a name yet, after its slashes.
fn cut
      (octets : List UInt8) (named : Bool) (piece : List UInt8) (before : List (List UInt8))
    : List (List UInt8) =
  match octets {
    Nil ↦
      match named {
        True ↦ Cons (List UInt8) piece before;
        False ↦ before
      };
    Cons octet rest ↦
      match is_slash octet {
        False ↦ cut rest True (Cons UInt8 octet piece) before;
        True ↦
          match named {
            True ↦
              cut rest False (Cons UInt8 octet (Nil UInt8)) (Cons (List UInt8) piece before);
            False ↦ cut rest False (Cons UInt8 octet piece) before
          }
      }
  }

fn steps (path : Bytes) : List (List UInt8) =
  cut (bytes_to_list path) False (Nil UInt8) (Nil (List UInt8))

-- The text that these pieces were cut from.
fn text_of (pieces : List (List UInt8)) : Bytes = list_to_bytes (joined pieces (Nil UInt8))

fn joined (pieces : List (List UInt8)) (after : List UInt8) : List UInt8 =
  match pieces {
    Nil ↦ after;
    Cons piece before ↦ joined before (turned piece after)
  }

fn turned (backwards : List UInt8) (after : List UInt8) : List UInt8 =
  match backwards {
    Nil ↦ after;
    Cons octet rest ↦ turned rest (Cons UInt8 octet after)
  }

proc remove_operand
      (cap : Cap AFull) (options : Options) (operand : Bytes) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  host_bind
    AFull
    Status
    Status
    (announce options operand status)
    (λtold.
      host_bind
        AFull
        (Option Refusal)
        Status
        (attempt cap operand (steps operand))
        (λrefused.
          match refused {
            Some refusal ↦ report b"failed to remove " operand refusal told;
            None ↦
              match parents_too options {
                False ↦ host_pure AFull Status told;
                True ↦ climb cap options (steps operand) told
              }
          }))

-- The first of the pieces has been removed.
proc climb
      (cap : Cap AFull) (options : Options) (pieces : List (List UInt8)) (status : Status)
    : HostIO AFull Status
    visits [FS, Console] =
  match pieces {
    Nil ↦ host_pure AFull Status status;
    Cons _ above ↦
      match above {
        Nil ↦ host_pure AFull Status status;
        Cons _ _ ↦
          host_bind
            AFull
            Status
            Status
            (announce options (text_of above) status)
            (λtold.
              host_bind
                AFull
                (Option Refusal)
                Status
                (attempt cap (text_of above) above)
                (λrefused.
                  match refused {
                    Some refusal ↦ report (parent_failed refusal) (text_of above) refusal told;
                    None ↦ climb cap options above told
                  }))
      }
  }
```

## One attempt

`attempt` answers with the reason why the directory is still there, or `None` if
it was removed. `path` is the text and `pieces` is the same text, cut.

**The text settles some cases before the host is asked:**

- **An empty path** names nothing. The host takes it for the working directory.
- **A path of 4096 octets or more** is `File name too long` for Linux, whatever it
  names. The host goes from name to name, and would find the directory and remove
  it, where GNU keeps it.
- **An absolute path** is refused with `Capability denied`, as the host would.
- **A path that ends in `.` or `..`** is never handed to `remove_directory`. The
  kernel removes nothing by these names. It looks through the directory `d` in
  `d/.` or `d/..`, and says `Invalid argument` or `Directory not empty`, or why it
  could not.

To look through a directory needs the right to search it, which its metadata does
not tell this process. So `closed_or` asks for some name in it: `Permission
denied` is an answer about the directory, and every other answer is about the name.

```ken
data Refusal = Because IOError | LinkNotFollowed

const path_limit : Int = 4095

const too_long : IOError = IOError.Other 36

proc attempt
      (cap : Cap AFull) (path : Bytes) (pieces : List (List UInt8))
    : HostIO AFull (Option Refusal)
    visits [FS] =
  match leq_int (bytes_length path) path_limit {
    False ↦ because too_long;
    True ↦
      match bytes_to_list path {
        Nil ↦ because IOError.NotFound;
        Cons first _ ↦
          match is_slash first {
            True ↦ because IOError.CapabilityDenied;
            False ↦
              match pieces {
                Nil ↦ because IOError.NotFound;
                Cons last before ↦
                  match ending last {
                    Name ↦ remove cap path pieces;
                    Dot ↦ look_through cap (directory_text before) IOError.InvalidInput;
                    DotDot ↦ look_through cap (directory_text before) IOError.NotEmpty
                  }
              }
          }
      }
  }

fn because (reason : IOError) : HostIO AFull (Option Refusal) =
  host_pure AFull (Option Refusal) (Some Refusal (Because reason))

data Ending = Name | Dot | DotDot

-- What a piece, which is backwards, has after its slashes.
fn ending (piece : List UInt8) : Ending =
  match piece {
    Nil ↦ Name;
    Cons last rest ↦
      match is_byte last 46 {
        False ↦ Name;
        True ↦
          match rest {
            Nil ↦ Dot;
            Cons next more ↦
              match is_slash next {
                True ↦ Dot;
                False ↦
                  match is_byte next 46 {
                    False ↦ Name;
                    True ↦
                      match more {
                        Nil ↦ DotDot;
                        Cons earlier _ ↦
                          match is_slash earlier {
                            True ↦ DotDot;
                            False ↦ Name
                          }
                      }
                  }
              }
          }
      }
  }

-- With a slash at the end, so that a link is followed and a file is refused. No
-- pieces are the working directory, which the host calls the empty path.
fn directory_text (pieces : List (List UInt8)) : Bytes =
  match pieces {
    Nil ↦ b"";
    Cons _ _ ↦ bytes_concat (text_of pieces) b"/"
  }

proc look_through
      (cap : Cap AFull) (directory : Bytes) (otherwise : IOError)
    : HostIO AFull (Option Refusal)
    visits [FS] =
  host_bind
    AFull
    (Result IOError FileKind)
    (Option Refusal)
    (kind_of cap directory)
    (λfound.
      match found {
        Err reason ↦ because reason;
        Ok _ ↦
          host_bind
            AFull
            (Result IOError FileKind)
            (Option Refusal)
            (kind_of cap (bytes_concat directory b"x"))
            (λinside.
              match inside {
                Ok _ ↦ because otherwise;
                Err reason ↦ because (closed_or otherwise reason)
              })
      })

fn closed_or (otherwise : IOError) (reason : IOError) : IOError =
  match finding reason {
    Closed ↦ IOError.PermissionDenied;
    NoDirectory ↦ otherwise;
    Unsaid ↦ otherwise
  }

data Finding = Closed | NoDirectory | Unsaid

fn finding (reason : IOError) : Finding =
  match reason {
    IOError.PermissionDenied ↦ Closed;
    IOError.NotDirectory ↦ NoDirectory;
    IOError.NotFound ↦ Unsaid;
    IOError.CapabilityDenied ↦ Unsaid;
    IOError.BrokenPipe ↦ Unsaid;
    IOError.Interrupted ↦ Unsaid;
    IOError.AlreadyExists ↦ Unsaid;
    IOError.InvalidInput ↦ Unsaid;
    IOError.IsDirectory ↦ Unsaid;
    IOError.NotEmpty ↦ Unsaid;
    IOError.Unsupported ↦ Unsaid;
    IOError.Revoked ↦ Unsaid;
    IOError.Other _ ↦ Unsaid
  }

fn is_no_directory (reason : IOError) : Bool =
  match finding reason {
    NoDirectory ↦ True;
    Closed ↦ False;
    Unsaid ↦ False
  }

-- What a path names. A last link is described itself, unless a slash follows it.
proc kind_of
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Result IOError FileKind)
    visits [FS] =
  host_bind
    AFull
    (Result FileError FileMetadata)
    (Result IOError FileKind)
    (host_fs AFull (Result FileError FileMetadata) (file_metadata AFull cap path))
    (λfound.
      host_pure
        AFull
        (Result IOError FileKind)
        (match found {
          Err problem ↦ Err IOError FileKind (cause problem);
          Ok metadata ↦ Ok IOError FileKind (metadata_kind metadata)
        }))

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }
```

**`remove` holds the only call that removes something.** `remove_directory` is
called without its recursive form, so the kernel refuses a directory that is not
empty, however recently something was put into it. It gets the path without the
slashes at its end. They change nothing about what is removed, since the call takes
only a directory. But the host would look at the name before the call, and report
`Not a directory` where the kernel says `Permission denied`.

```ken
proc remove
      (cap : Cap AFull) (path : Bytes) (pieces : List (List UInt8))
    : HostIO AFull (Option Refusal)
    visits [FS] =
  host_bind
    AFull
    (Result FileError Unit)
    (Option Refusal)
    (host_fs AFull (Result FileError Unit) (remove_directory AFull cap False (text_of pieces)))
    (λremoved.
      match removed {
        Ok _ ↦ host_pure AFull (Option Refusal) (None Refusal);
        Err problem ↦
          match is_no_directory (cause problem) {
            False ↦ because (cause problem);
            True ↦
              match ends_in_slash (bytes_to_list path) {
                False ↦ because IOError.NotDirectory;
                True ↦ why_no_directory cap path
              }
          }
      })

fn ends_in_slash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match rest {
        Nil ↦ is_slash octet;
        Cons _ _ ↦ ends_in_slash rest
      }
  }
```

## A link with a slash after it

The kernel removes no directory by the name of a link, with a slash or without.
With a slash it says `Not a directory`, although the link may lead to one. GNU then
looks again and explains it:

    rmdir: failed to remove 'l/': Symbolic link not followed

It says so unless the link leads to a file. A link that leads nowhere, or round in
a circle, gets that message too.

```ken
proc why_no_directory
      (cap : Cap AFull) (path : Bytes)
    : HostIO AFull (Option Refusal)
    visits [FS] =
  host_bind
    AFull
    (Result IOError FileKind)
    (Option Refusal)
    (kind_of cap path)
    (λbehind.
      match behind {
        Ok _ ↦ host_pure AFull (Option Refusal) (Some Refusal LinkNotFollowed);
        Err reason ↦
          match is_no_directory reason {
            True ↦ because IOError.NotDirectory;
            False ↦
              host_bind
                AFull
                (Result IOError FileKind)
                (Option Refusal)
                (kind_of cap (text_of (steps path)))
                (λitself.
                  host_pure
                    AFull
                    (Option Refusal)
                    (Some
                      Refusal
                      (match itself {
                        Err _ ↦ Because IOError.NotDirectory;
                        Ok kind ↦ link_or_not kind
                      })))
          }
      })

fn link_or_not (kind : FileKind) : Refusal =
  match kind {
    FileKind.KSymlink ↦ LinkNotFollowed;
    FileKind.KDirectory ↦ Because IOError.NotDirectory;
    FileKind.KFile ↦ Because IOError.NotDirectory;
    FileKind.KOther ↦ Because IOError.NotDirectory;
    FileKind.KFifo ↦ Because IOError.NotDirectory;
    FileKind.KSocket ↦ Because IOError.NotDirectory;
    FileKind.KBlockDevice ↦ Because IOError.NotDirectory;
    FileKind.KCharDevice ↦ Because IOError.NotDirectory
  }
```

## Messages

A failure names the directory and the reason, on stderr. The words differ between
an operand and a parent under `-p`:

    rmdir: failed to remove 'a/b': Directory not empty
    rmdir: failed to remove directory 'a': Directory not empty

A parent that is no directory gets the operand's words. That is a link: `rmdir -p
l/b` removes `b` through the link `l`, and then `l` itself is `Not a directory`.

A `-v` line goes to stdout before the attempt, so it is there for an attempt that
fails too. Both quote a name as a shell word, always in quotes, with
`shell_escape_always_bytes`.

```ken
fn parent_failed (refusal : Refusal) : Bytes =
  match refusal {
    LinkNotFollowed ↦ b"failed to remove directory ";
    Because reason ↦
      match is_no_directory reason {
        True ↦ b"failed to remove ";
        False ↦ b"failed to remove directory "
      }
  }

fn reason_text (refusal : Refusal) : Bytes =
  match refusal {
    LinkNotFollowed ↦ b"Symbolic link not followed";
    Because reason ↦ io_error_text reason
  }

proc report
      (failed : Bytes) (path : Bytes) (refusal : Refusal) (status : Status)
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
          (around b"rmdir: " failed (shell_escape_always_bytes path))
          (around b": " (reason_text refusal) b"\n"))))
    (λ_.
      match status {
        MkStatus _ output ↦ host_pure AFull Status (MkStatus True (after_message output))
      })

proc announce
      (options : Options) (path : Bytes) (status : Status)
    : HostIO AFull Status
    visits [Console] =
  match verbose options {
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
            (around b"rmdir: removing directory, " (shell_escape_always_bytes path) b"\n")))
        (λwritten.
          match status {
            MkStatus failed output ↦
              host_pure AFull Status (MkStatus failed (after_write written output))
          })
  }
```

## Exit codes

- **0:** Every DIRECTORY was removed, and under `-p` its parents too.
- **1:** Something stays that should have been removed, and stderr says which; the
  later operands were still tried. Or an option was refused, or there was no
  DIRECTORY, and stderr says so with GNU's `Try` line. Or a `-v` line could not be
  written, and stderr ends with `rmdir: write error: REASON`. The directories are
  removed all the same.

GNU gives the reason for a failed write only if it is still known at the end.
A message on stderr after the last lost line makes GNU forget it, and the line
is then `rmdir: write error`.

```ken
proc finish (status : Status) : HostIO AFull ExitCode visits [Console] =
  match status {
    MkStatus failed output ↦
      match write_error_text output {
        Some problem ↦ say (around b"rmdir: " problem b"\n");
        None ↦
          host_pure
            AFull
            ExitCode
            (match failed {
              True ↦ ExitCode.Failure 1;
              False ↦ ExitCode.Success
            })
      }
  }

proc refuse (problem : Bytes) : HostIO AFull ExitCode visits [Console] =
  say (around b"rmdir: " problem b"\nTry 'rmdir --help' for more information.\n")

-- Writes `message` to stderr and exits with 1. A failure to write it is not
-- reported.
proc say (message : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stderr message))
    (λ_. host_pure AFull ExitCode (ExitCode.Failure 1))

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code
```

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row.

- **Only paths under the working directory.** An absolute operand, one with a `..`
  before its last name, and one that goes through a link that leads out of the
  directory fail with `Capability denied`. Nothing is removed. A link whose text
  is absolute counts as one that leads out.
- **A link to a file outside, with a slash after it.** The host does not say what
  the link leads to, so the tool prints `Symbolic link not followed`. GNU prints
  `Not a directory`.
- **Long options** are refused in the words GNU has for an option that it does not
  know. This includes `--parents`, `--verbose`, `--ignore-fail-on-non-empty` and
  `--help`, and what GNU takes as a short form of them.
- **A pipe whose reader has gone.** `ken` ignores SIGPIPE. So the tool goes on to
  the last operand, reports `write error: Broken pipe` and exits 1, as GNU does
  where that signal is ignored. Where it is not, it ends GNU at its next message or
  when enough `-v` lines have been written, and the later directories stay.
- **A closed standard output** takes every `-v` line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.

## Authoring findings

- **The host has no limit on the length of a path.** It opens one directory after
  another, so it reaches what the kernel refuses with `File name too long` when it
  is given the whole path. A tool that removes things, and is compared with one that
  hands its operands to the kernel, has to count the octets itself.
- **Whether a directory may be searched** has to be asked through a name. The mode
  and the owner are in the metadata, but not who runs the program. The tool asks for
  a name inside, since only `Permission denied` is about the directory. Looking at
  `d/.` would do as well.
- **The tool builds natively.** `ken native-build` took 27 s of processor time. The
  program equals `ken run` in exit status and output, and in what it leaves behind,
  for 8 command lines: `-p`, `-v`, a directory that is not empty, a missing one, a
  file, no operand and two options it does not know. The rows of this tool's test
  run it under `ken run` only.
