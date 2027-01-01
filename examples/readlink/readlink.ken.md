# `readlink`: print the text of a link, or a path without links

`readlink [OPTION]... FILE...` prints what GNU `readlink` 9.7 prints with
`LC_ALL=C`: for each FILE that is a symbolic link, the text in it. With `-f`,
`-e` or `-m` it prints the whole path of FILE instead, in which no name is a
link, `.` or `..`.

```sh
ken run examples/readlink/readlink.ken.md -- [OPTION]... FILE...
```

| Option | Effect |
|---|---|
| `-f`, `--canonicalize` | print the whole path; only its last name may be missing |
| `-e`, `--canonicalize-existing` | the same, and no name may be missing |
| `-m`, `--canonicalize-missing` | the same, and any name may be missing, or be no directory |
| `-n`, `--no-newline` | with one FILE, print nothing after its line |
| `-q`, `--quiet`, `-s`, `--silent` | give no reason if there is nothing to print (this is so without an option too) |
| `-v`, `--verbose` | give the reason |
| `-z`, `--zero` | end each line with a NUL and not with a newline |
| `--help`, `--version` | print this tool's text and exit |

The last one of `-f`, `-e` and `-m` holds, and the last one of `-q`, `-s` and
`-v`.

## Contents

1. [The program](#the-program)
2. [What is printed for a FILE](#what-is-printed-for-a-file)
3. [Options](#options)
4. [Messages](#messages)
5. [Exit codes](#exit-codes)
6. [Divergences from GNU](#divergences-from-gnu)
7. [Authoring findings](#authoring-findings)

## The program

The options are read first. Each FILE then gets its line, or none, and the run
goes on with the next one.

`-n` leaves out the octet that ends a line, the NUL of `-z` too. It does so only
for a single FILE. With more of them it is ignored, and a message says that.
This is no error.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority (read_link)

import Capability.Filesystem.Path.Resolve
  (Job,
    Presence,
    LastMayMiss,
    AllPresent,
    AnyMayMiss,
    Follow,
    Answer,
    Resolved,
    Fails,
    CannotTell,
    job_in,
    resolve,
    Name,
    whole_text)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    letters_once,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, put_text, report_failure, warn)

import Capability.System.ErrorText (io_error_text)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (reverse)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env directory ↦
          match read_command_line (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"readlink" ending;
            Ok settings ↦
              match operands_of settings {
                Nil ↦ finish_early ReadOnly b"readlink" (misuse b"readlink" b"missing operand");
                Cons first more ↦
                  let job : Job ReadOnly =
                    job_in ReadOnly cap (presence_of settings) directory
                  in
                    match more {
                      Nil ↦
                        print_all
                          cap
                          job
                          settings
                          (last_end settings)
                          (Cons Bytes first more)
                          no_report;
                      Cons _ _ ↦
                        host_bind
                          ReadOnly
                          Report
                          ExitCode
                          (warn_of_no_end settings)
                          (λreport.
                            print_all
                              cap
                              job
                              settings
                              (line_end settings)
                              (Cons Bytes first more)
                              report)
                    }
              }
          }
      }
  }

proc print_all
      (cap : Cap ReadOnly)
      (job : Job ReadOnly)
      (settings : Settings)
      (end : Bytes)
      (files : List Bytes)
      (report : Report)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  host_bind
    ReadOnly
    Report
    ExitCode
    (print_each cap job settings end files report)
    (finish ReadOnly b"readlink")

proc print_each
      (cap : Cap ReadOnly)
      (job : Job ReadOnly)
      (settings : Settings)
      (end : Bytes)
      (files : List Bytes)
      (report : Report)
    : HostIO ReadOnly Report
    visits [FS, Console] =
  match files {
    Nil ↦ host_pure ReadOnly Report report;
    Cons file rest ↦
      host_bind
        ReadOnly
        Report
        Report
        (host_bind
          ReadOnly
          Outcome
          Report
          (outcome_for cap job (wanted_of settings) file)
          (λoutcome. print_outcome settings end file outcome report))
        (λnext. print_each cap job settings end rest next)
  }

proc print_outcome
      (settings : Settings) (end : Bytes) (file : Bytes) (outcome : Outcome) (report : Report)
    : HostIO ReadOnly Report
    visits [Console] =
  match outcome {
    Shows text ↦ put_text ReadOnly (bytes_concat text end) report;
    Nothing reason ↦
      match verbose settings {
        True ↦ complain ReadOnly b"readlink" (failure_text file reason) report;
        False ↦ host_pure ReadOnly Report (report_failure report)
      }
  }

proc warn_of_no_end (settings : Settings) : HostIO ReadOnly Report visits [Console] =
  match without_end settings {
    False ↦ host_pure ReadOnly Report no_report;
    True ↦ warn ReadOnly b"readlink" b"ignoring --no-newline with multiple arguments" no_report
  }
```

## What is printed for a FILE

- **`read_link`** gives the text of a link. The system follows the names before the
  last one. So `readlink link/up` works if `link` leads to a directory. A slash at
  the end asks for what the link leads to, so `readlink link/` never prints a text.
- **`resolve`** of `Capability.Filesystem.Path.Resolve`, which `realpath` uses
  too, gives the whole path for `-f`, `-e` and `-m`. These are `realpath`,
  `realpath -e` and `realpath -m`. The package proves that the path has no empty
  name, no `.` and no `..` when it is printed, whatever the file system held.

The text of a link is printed as it is. It may hold a newline, and nothing is
quoted.

```ken
data Wanted = LinkItself | WholePath Presence

data Outcome = Shows Bytes | Nothing IOError

proc outcome_for
      (cap : Cap ReadOnly) (job : Job ReadOnly) (wanted : Wanted) (file : Bytes)
    : HostIO ReadOnly Outcome
    visits [FS] =
  match wanted {
    LinkItself ↦ text_of_link cap file;
    WholePath _ ↦
      host_bind
        ReadOnly
        Answer
        Outcome
        (resolve ReadOnly job Follow file)
        (λanswer.
          host_pure
            ReadOnly
            Outcome
            (match answer {
              Resolved place _ ↦ Shows (whole_text (reverse Name place));
              Fails reason ↦ Nothing reason;
              CannotTell ↦ Nothing IOError.CapabilityDenied
            }))
  }

-- The host takes an empty name for the working directory, and a path of any length. The
-- system takes no path of 4,096 octets or more.
proc text_of_link (cap : Cap ReadOnly) (file : Bytes) : HostIO ReadOnly Outcome visits [FS] =
  match leq_int 4096 (bytes_length file) {
    True ↦ host_pure ReadOnly Outcome (Nothing (IOError.Other 36));
    False ↦
      match file {
        b"" ↦ host_pure ReadOnly Outcome (Nothing IOError.NotFound);
        _ ↦
          host_bind
            ReadOnly
            (Result FileError Bytes)
            Outcome
            (host_fs ReadOnly (Result FileError Bytes) (read_link ReadOnly cap file))
            (λread.
              host_pure
                ReadOnly
                Outcome
                (match read {
                  Ok text ↦ Shows text;
                  Err (MkFileError _ _ reason) ↦ Nothing reason
                }))
      }
  }

-- The text of a link does not ask which names may be missing.
fn presence_of (settings : Settings) : Presence =
  match wanted_of settings {
    LinkItself ↦ LastMayMiss;
    WholePath presence ↦ presence
  }
```

## Options

Options may stand before, between and after the FILEs, until `--`. If
`POSIXLY_CORRECT` is set, the first FILE ends them. A lone `-` and an empty
argument are FILEs. The arguments are read in order, and the first `--help`,
`--version` or refused option ends the run before anything is printed.

```ken
-- What to print, `-v`, `-n`, the octet that ends a line, and the FILEs, last first.
data Settings = MkSettings Wanted Bool Bool Bytes (List Bytes)

const no_settings : Settings = MkSettings LinkItself False False b"\n" (Nil Bytes)

fn wanted_of (settings : Settings) : Wanted =
  match settings {
    MkSettings wanted _ _ _ _ ↦ wanted
  }

fn verbose (settings : Settings) : Bool =
  match settings {
    MkSettings _ yes _ _ _ ↦ yes
  }

fn without_end (settings : Settings) : Bool =
  match settings {
    MkSettings _ _ yes _ _ ↦ yes
  }

fn line_end (settings : Settings) : Bytes =
  match settings {
    MkSettings _ _ _ octet _ ↦ octet
  }

-- What comes after the line of a single FILE.
fn last_end (settings : Settings) : Bytes =
  match without_end settings {
    True ↦ b"";
    False ↦ line_end settings
  }

fn operands_of (settings : Settings) : List Bytes =
  match settings {
    MkSettings _ _ _ _ files ↦ reverse Bytes files
  }

data Switch = PathSwitch Presence | NoEndSwitch | QuietSwitch | VerboseSwitch | ZeroSwitch

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings wanted reasons bare octet files ↦
      match switch {
        PathSwitch presence ↦ MkSettings (WholePath presence) reasons bare octet files;
        NoEndSwitch ↦ MkSettings wanted reasons True octet files;
        QuietSwitch ↦ MkSettings wanted False bare octet files;
        VerboseSwitch ↦ MkSettings wanted True bare octet files;
        ZeroSwitch ↦ MkSettings wanted reasons bare b"\0" files
      }
  }

fn with_file (seen : Settings) (file : Bytes) : Settings =
  match seen {
    MkSettings wanted reasons bare octet files ↦
      MkSettings wanted reasons bare octet (Cons Bytes file files)
  }
```

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from this list. The entries stand in the order in which GNU lists the names if a
start fits several options.

```ken
-- The tool's own name for each option.
data Meaning = Switches Switch | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'f'
      Proved
      b"--canonicalize"
      Valueless
      b"print the whole path; only its last name may be missing"
      (Switches (PathSwitch LastMayMiss)))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'e'
      Proved
      b"--canonicalize-existing"
      Valueless
      b"the same, and no name may be missing"
      (Switches (PathSwitch AllPresent)))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'm'
      Proved
      b"--canonicalize-missing"
      Valueless
      b"the same, and any name may be missing"
      (Switches (PathSwitch AnyMayMiss)))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'n'
      Proved
      b"--no-newline"
      Valueless
      b"print nothing after the line of a single FILE"
      (Switches NoEndSwitch))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'q' Proved) (Cons UInt8 (letter 's' Proved) (Nil UInt8)))
      (Cons Bytes b"--quiet" (Cons Bytes b"--silent" (Nil Bytes)))
      Valueless
      (Cons Bytes b"give no reason for a failure (default)" (Nil Bytes))
      (Switches QuietSwitch))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'v'
      Proved
      b"--verbose"
      Valueless
      b"give the reason"
      (Switches VerboseSwitch))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'z'
      Proved
      b"--zero"
      Valueless
      b"end each line with a NUL, not a newline"
      (Switches ZeroSwitch))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))))))

theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described Meaning Settings b"readlink" options posix after_argument no_settings argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand file ↦ Ok Ending Settings (with_file seen file);
    ChosenOption meaning _ ↦
      match meaning {
        Switches switch ↦ Ok Ending Settings (with_switch switch seen);
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"readlink (Ken examples)\n")
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: readlink [OPTION]... FILE...\n"
    (Cons Bytes b"Print the text of each FILE that is a symbolic link.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))
```

## Messages

With `-v` a message has the FILE as it was given, quoted as a shell word if it
needs that, and the C library's reason. `Invalid argument` means that FILE is
there, but is no link. Without `-v` only the exit code tells of a failure. These
messages come without `-v` too: a refused option, a missing FILE, `-n` with
several FILEs, and a failed write.

Each line is written when it is known. `Capability.Process.Report` keeps what went
wrong, and a failed write is reported at the end.

```ken
fn failure_text (path : Bytes) (reason : IOError) : Bytes =
  bytes_concat (shell_escape_bytes path) (bytes_concat b": " (io_error_text reason))
```

## Exit codes

- **0:** Something was printed for every FILE, or the text of `--help` or
  `--version`.
- **1:** A FILE is no link, or has no such path, or the tool cannot look at it.
  Also if an option was refused, no FILE was given, or standard output could not
  be written. Stderr says so, unless the reader of a pipe has gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, but for the
last one:

- **A link that grows as it is followed,** such as `grow -> grow/x`, is an error
  with `-f`, `-e` and `-m`. GNU never ends. Without these options both print its
  text.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **The number of links.** With `-f`, `-e` and `-m` the tool stops with
  `Too many levels of symbolic links` and exit 1 after 16.8 million links in one
  FILE. GNU has no such end. At the measured 0.01 s for each link, that is two
  days away.

## Authoring findings

- **The tool builds natively.** `ken native-build` took 13 s of processor time with
  an optimized compiler. The program gives GNU's output, messages and exit code on
  600 generated command lines with links, missing names and loops. The rows of the
  test run it under `ken run` only.
- **The checking dominates.** With a `ken` that was not optimized it took 13 s
  of processor time, before `main` starts.
- **A FILE of many names is slow to parse.** `path_parse` puts each name at the
  end of those it has so far. A FILE of 2,047 times `./` took more than 50 s
  with that `ken`.
