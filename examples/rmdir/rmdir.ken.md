# `rmdir`: remove empty directories

`rmdir [OPTION]... DIRECTORY...` removes each DIRECTORY if it is empty, as GNU
`rmdir` 9.7 does with `LC_ALL=C`. It writes the same stdout and stderr, exits
with the same status, and leaves the same directories behind. Run it with
filesystem write access, from the directory the operands are relative to:

```sh
ken run examples/rmdir/rmdir.ken.md -- [OPTION]... DIRECTORY...
```

- **`-p`, `--parents`** also removes the parents that the operand names: `rmdir -p
  a/b/c` removes `a/b/c`, then `a/b`, then `a`.
- **`-v`, `--verbose`** names each directory before the attempt to remove it.
- **`--help`, `--version`** print this tool's text and exit.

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

The tool may remove a directory wherever its user may. `FollowWithinScope` lets
the host follow a link on the way to it. So `rmdir l/b` removes `a/b` if `l`
leads to `a`, as in GNU.

```ken
program capabilities FS FullAccess "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority (FS, file_metadata, remove_directory)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    RefusalWith,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    letters_once,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report (Report, complain, finish, finish_early, no_report, put_text)

import Capability.System.ErrorText (io_error_text)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (reverse)

import Data.Collections.List (reverse_onto)

import Data.Filesystem.Metadata (metadata_kind)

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
            Err ending ↦ finish_early FullAccess b"rmdir" ending;
            Ok asked ↦
              match asked {
                MkAsked options operands ↦
                  match reverse Bytes operands {
                    Nil ↦ finish_early FullAccess b"rmdir" (misuse b"rmdir" b"missing operand");
                    Cons first rest ↦
                      host_bind
                        FullAccess
                        Report
                        ExitCode
                        (remove_operands cap options (Cons Bytes first rest) no_report)
                        (finish FullAccess b"rmdir")
                  }
              }
          }
      }
  }

proc remove_operands
      (cap : Cap FullAccess) (options : Options) (operands : List Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure FullAccess Report report;
    Cons operand rest ↦
      host_bind
        FullAccess
        Report
        Report
        (remove_operand cap options operand report)
        (λnext. remove_operands cap options rest next)
  }
```

## Options

Options may stand before, between or after the operands, until `--`. With
`POSIXLY_CORRECT` in the environment, even empty, the first operand ends them too:
`rmdir a -v` then looks for a directory `-v`. A `--` after that operand is an
operand itself. Letters may share an argument, as in `-pv`. A lone dash and an
empty argument are operands.

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from the list `described`. The first `--help`, `--version` or refused option ends
the run, before anything is removed. `--path` is an old name of `--parents`, which
GNU takes too. `--ignore-fail-on-non-empty` is in the list only to be refused, so it
has no line in the help. The options stand in the order in which GNU lists the names
if a start fits several, so `--=` gets the same list here as there.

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

-- The tool's own name for each option.
data Meaning = IgnoresFailure | ParentsToo | Verbose | PrintsHelp | PrintsVersion

const described : List (Described Meaning) =
  Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Nil UInt8)
      (Cons Bytes b"--ignore-fail-on-non-empty" (Nil Bytes))
      Valueless
      (Nil Bytes)
      IgnoresFailure)
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'p' Proved) (Nil UInt8))
      (Cons Bytes b"--path" (Cons Bytes b"--parents" (Nil Bytes)))
      Valueless
      (Cons Bytes b"remove the parents that the operand names too" (Nil Bytes))
      ParentsToo)
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'v'
      Proved
      b"--verbose"
      Valueless
      b"name each directory before the attempt"
      Verbose)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))

theorem each_letter_once : Equal Bool (letters_once Meaning described) True = Proved

-- The options, and the operands so far, the last one first.
data Asked = MkAsked Options (List Bytes)

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Asked =
  read_described
    Meaning
    Asked
    b"rmdir"
    described
    posix
    after_argument
    (MkAsked (MkOptions False False) (Nil Bytes))
    argv

fn after_argument (asked : Asked) (chosen : Chosen Meaning) : Result Ending Asked =
  match asked {
    MkAsked options operands ↦
      match chosen {
        ChosenOperand operand ↦ Ok Ending Asked (MkAsked options (Cons Bytes operand operands));
        ChosenOption meaning _ ↦
          match meaning {
            IgnoresFailure ↦
              Err
                Ending
                Asked
                (RefusalWith
                  (ExitCode.Failure 1)
                  b"unsupported option '--ignore-fail-on-non-empty'");
            ParentsToo ↦ Ok Ending Asked (MkAsked (MkOptions True (verbose options)) operands);
            Verbose ↦ Ok Ending Asked (MkAsked (MkOptions (parents_too options) True) operands);
            PrintsHelp ↦ Err Ending Asked (OwnText help_text);
            PrintsVersion ↦ Err Ending Asked (OwnText b"rmdir (Ken examples)\n")
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: rmdir [OPTION]... DIRECTORY...\n"
    (Cons Bytes b"Remove each DIRECTORY, if it is empty.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning described)
    (Nil Bytes)))))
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

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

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
    Cons piece before ↦ joined before (reverse_onto UInt8 piece after)
  }

proc remove_operand
      (cap : Cap FullAccess) (options : Options) (operand : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  host_bind
    FullAccess
    Report
    Report
    (announce options operand report)
    (λtold.
      host_bind
        FullAccess
        (Option Refusal)
        Report
        (attempt cap operand (steps operand))
        (λrefused.
          match refused {
            Some refusal ↦ say_why b"failed to remove " operand refusal told;
            None ↦
              match parents_too options {
                False ↦ host_pure FullAccess Report told;
                True ↦ climb cap options (steps operand) told
              }
          }))

-- The first of the pieces has been removed.
proc climb
      (cap : Cap FullAccess) (options : Options) (pieces : List (List UInt8)) (report : Report)
    : HostIO FullAccess Report
    visits [FS, Console] =
  match pieces {
    Nil ↦ host_pure FullAccess Report report;
    Cons _ above ↦
      match above {
        Nil ↦ host_pure FullAccess Report report;
        Cons _ _ ↦
          host_bind
            FullAccess
            Report
            Report
            (announce options (text_of above) report)
            (λtold.
              host_bind
                FullAccess
                (Option Refusal)
                Report
                (attempt cap (text_of above) above)
                (λrefused.
                  match refused {
                    Some refusal ↦ say_why (parent_failed refusal) (text_of above) refusal told;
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
- **The root**, as in `/` and `//`, is `Device or resource busy` for Linux.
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
      (cap : Cap FullAccess) (path : Bytes) (pieces : List (List UInt8))
    : HostIO FullAccess (Option Refusal)
    visits [FS] =
  match leq_int (bytes_length path) path_limit {
    False ↦ because too_long;
    True ↦
      match bytes_to_list path {
        Nil ↦ because IOError.NotFound;
        Cons _ _ ↦
          match pieces {
            Nil ↦ because (IOError.Other 16);
            Cons last before ↦
              match last_name last {
                Name ↦ remove cap path pieces;
                Dot ↦ look_through cap (directory_text last before) IOError.InvalidInput;
                DotDot ↦ look_through cap (directory_text last before) IOError.NotEmpty
              }
          }
      }
  }

fn because (reason : IOError) : HostIO FullAccess (Option Refusal) =
  host_pure FullAccess (Option Refusal) (Some Refusal (Because reason))

data LastName = Name | Dot | DotDot

-- What a piece, which is backwards, has after its slashes.
fn last_name (piece : List UInt8) : LastName =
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

-- With a slash at the end, so that a link is followed and a file is refused. Without
-- pieces it is the root if a slash stands in front of the last one, and otherwise the
-- working directory, which the host calls the empty path.
fn directory_text (last : List UInt8) (pieces : List (List UInt8)) : Bytes =
  match pieces {
    Nil ↦
      match starts_in_slash (reverse_onto UInt8 last (Nil UInt8)) {
        True ↦ b"/";
        False ↦ b""
      };
    Cons _ _ ↦ bytes_concat (text_of pieces) b"/"
  }

fn starts_in_slash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet _ ↦ is_slash octet
  }

proc look_through
      (cap : Cap FullAccess) (directory : Bytes) (otherwise : IOError)
    : HostIO FullAccess (Option Refusal)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileKind)
    (Option Refusal)
    (kind_of cap directory)
    (λfound.
      match found {
        Err reason ↦ because reason;
        Ok _ ↦
          host_bind
            FullAccess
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
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError FileKind)
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError FileMetadata)
    (Result IOError FileKind)
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (λfound.
      host_pure
        FullAccess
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
      (cap : Cap FullAccess) (path : Bytes) (pieces : List (List UInt8))
    : HostIO FullAccess (Option Refusal)
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError Unit)
    (Option Refusal)
    (host_fs
      FullAccess
      (Result FileError Unit)
      (remove_directory FullAccess cap False (text_of pieces)))
    (λremoved.
      match removed {
        Ok _ ↦ host_pure FullAccess (Option Refusal) (None Refusal);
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
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Option Refusal)
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileKind)
    (Option Refusal)
    (kind_of cap path)
    (λbehind.
      match behind {
        Ok _ ↦ host_pure FullAccess (Option Refusal) (Some Refusal LinkNotFollowed);
        Err reason ↦
          match is_no_directory reason {
            True ↦ because IOError.NotDirectory;
            False ↦
              host_bind
                FullAccess
                (Result IOError FileKind)
                (Option Refusal)
                (kind_of cap (text_of (steps path)))
                (λitself.
                  host_pure
                    FullAccess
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

proc say_why
      (failed : Bytes) (path : Bytes) (refusal : Refusal) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  complain
    FullAccess
    b"rmdir"
    (around (bytes_concat failed (shell_escape_always_bytes path)) b": " (reason_text refusal))
    report

proc announce
      (options : Options) (path : Bytes) (report : Report)
    : HostIO FullAccess Report
    visits [Console] =
  match verbose options {
    False ↦ host_pure FullAccess Report report;
    True ↦
      put_text
        FullAccess
        (around b"rmdir: removing directory, " (shell_escape_always_bytes path) b"\n")
        report
  }
```

## Exit codes

- **0:** Every DIRECTORY was removed, and under `-p` its parents too. Or the text of
  `--help` or `--version` was written.
- **1:** Something stays that should have been removed, and stderr says which; the
  later operands were still tried. Or an option was refused, or there was no
  DIRECTORY, and stderr says so with GNU's `Try` line. Or a `-v` line could not be
  written, and stderr ends with `rmdir: write error: REASON`, unless the reader of a
  pipe has gone. The directories are removed all the same.

`Capability.Process.Report` keeps what went wrong until the end. GNU gives the
reason for a failed write only if it is still known there. A message on stderr
after the last lost line makes GNU forget it, and the line is then `rmdir: write
error`.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row.

- **`--ignore-fail-on-non-empty`** ends the run with `rmdir: unsupported option
  '--ignore-fail-on-non-empty'` and exit 1, and so does a short form of it. Nothing
  is removed.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** `ken` ignores SIGPIPE. So the tool goes on to
  the last operand, and exits 1 without a word about it. GNU is ended by the signal
  at its next message or when enough `-v` lines have been written, and the later
  directories stay.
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
- **The tool builds natively.** `ken native-build` took 7 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  750 generated command lines, and leaves the same files. The rows of the test run
  it under `ken run` only.
