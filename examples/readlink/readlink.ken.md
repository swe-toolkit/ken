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

The last one of `-f`, `-e` and `-m` holds, and the last one of `-q`, `-s` and
`-v`.

**A path that leaves the working directory is often refused.** A Ken program can
look only at names below the directory in which it started. For another name the
tool cannot tell whether it is a link, so it does not guess. It says so without
`-v` too:

    readlink: /usr/bin: leads outside the working directory, where this tool cannot look

## Contents

1. [The program](#the-program)
2. [What is printed for a FILE](#what-is-printed-for-a-file)
3. [Options](#options)
4. [Long options](#long-options)
5. [Messages](#messages)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU](#divergences-from-gnu)
8. [Authoring findings](#authoring-findings)

## The program

The options are read first. Each FILE then gets its line, or none, and the run
goes on with the next one.

`-n` leaves out the octet that ends a line, the NUL of `-z` too. It does so only
for a single FILE. With more of them it is ignored, and a message says that.
This is no error.

```ken
program capabilities FS APartial, RootExecution Allow

import Capability.Console.Text (write)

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
    LinkText,
    TextOf,
    NoText,
    OutOfSight,
    job_in,
    resolve,
    link_text,
    Name,
    whole_text)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText
  (LostOutput, NoneLost, after_message, after_write, io_error_text, write_error_text)

import Core.Classes.LawfulClasses (bool_or, bytes_deceq_eq)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, reverse)

import Data.Text.ShellEscape (shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env directory ↦
          match read_options (is_set b"POSIXLY_CORRECT" env) no_settings argv {
            Err ending ↦ finish_early ending;
            Ok settings ↦
              match operands_of settings {
                Nil ↦ finish_early (misuse b"missing operand");
                Cons first more ↦
                  let job : Job APartial =
                    job_in APartial cap (presence_of settings) directory
                  in
                    match more {
                      Nil ↦
                        print_all
                          job
                          settings
                          (last_end settings)
                          (Cons Bytes first more)
                          started;
                      Cons _ _ ↦
                        host_bind
                          APartial
                          Status
                          ExitCode
                          (warn_of_no_end settings)
                          (λstatus.
                            print_all
                              job
                              settings
                              (line_end settings)
                              (Cons Bytes first more)
                              status)
                    }
              }
          }
      }
  }

-- Whether something went wrong, and what became of the lines on stdout.
data Status = MkStatus Bool LostOutput

const started : Status = MkStatus False NoneLost

proc print_all
      (job : Job APartial)
      (settings : Settings)
      (end : Bytes)
      (files : List Bytes)
      (status : Status)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind APartial Status ExitCode (print_each job settings end files status) finish

proc print_each
      (job : Job APartial)
      (settings : Settings)
      (end : Bytes)
      (files : List Bytes)
      (status : Status)
    : HostIO APartial Status
    visits [FS, Console] =
  match files {
    Nil ↦ host_pure APartial Status status;
    Cons file rest ↦
      host_bind
        APartial
        Status
        Status
        (host_bind
          APartial
          Outcome
          Status
          (outcome_for job (wanted_of settings) file)
          (λoutcome. print_outcome settings end file outcome status))
        (λnext. print_each job settings end rest next)
  }

proc print_outcome
      (settings : Settings) (end : Bytes) (file : Bytes) (outcome : Outcome) (status : Status)
    : HostIO APartial Status
    visits [Console] =
  match outcome {
    Shows text ↦ announce (bytes_concat text end) status;
    CannotLook ↦ warn (cannot_look_text file) status;
    Nothing reason ↦
      match verbose settings {
        True ↦ warn (failure_text file reason) status;
        False ↦ host_pure APartial Status (failed status)
      }
  }

proc warn_of_no_end (settings : Settings) : HostIO APartial Status visits [Console] =
  match without_end settings {
    False ↦ host_pure APartial Status started;
    True ↦
      host_bind
        APartial
        (Result IOError Unit)
        Status
        (report b"ignoring --no-newline with multiple arguments")
        (λ_. host_pure APartial Status started)
  }

fn is_set (name : Bytes) (env : List (Prod Bytes Bytes)) : Bool =
  match env {
    Nil ↦ False;
    Cons entry rest ↦
      match entry {
        MkProd key _ ↦ bool_or (bytes_deceq_eq key name) (is_set name rest)
      }
  }
```

## What is printed for a FILE

Both answers come from `Capability.Filesystem.Path.Resolve`, which `realpath`
uses too:

- **`link_text`** gives the text of a link. The names before the last one are
  followed as the system does it. So `readlink link/up` works if `link` leads to
  a directory. A slash at the end asks for what the link leads to, so
  `readlink link/` never prints a text.
- **`resolve`** gives the whole path for `-f`, `-e` and `-m`. These are
  `realpath`, `realpath -e` and `realpath -m`. The package proves that the path
  has no empty name, no `.` and no `..` when it is printed, whatever the file
  system held.

The text of a link is printed as it is. It may hold a newline, and nothing is
quoted.

```ken
data Wanted = LinkItself | WholePath Presence

data Outcome = Shows Bytes | Nothing IOError | CannotLook

proc outcome_for
      (job : Job APartial) (wanted : Wanted) (file : Bytes)
    : HostIO APartial Outcome
    visits [FS] =
  match wanted {
    LinkItself ↦
      host_bind
        APartial
        LinkText
        Outcome
        (link_text APartial job file)
        (λread.
          host_pure
            APartial
            Outcome
            (match read {
              TextOf text ↦ Shows text;
              NoText reason ↦ Nothing reason;
              OutOfSight ↦ CannotLook
            }));
    WholePath _ ↦
      host_bind
        APartial
        Answer
        Outcome
        (resolve APartial job Follow file)
        (λanswer.
          host_pure
            APartial
            Outcome
            (match answer {
              Resolved place _ ↦ Shows (whole_text (reverse Name place));
              Fails reason ↦ Nothing reason;
              CannotTell ↦ CannotLook
            }))
  }

-- `link_text` does not ask which names may be missing.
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

fn with_files (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons file rest ↦ with_files (with_file seen file) rest
  }

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings seen;
    Cons first rest ↦
      match argument_kind first {
        Operand ↦
          match posix {
            True ↦ Ok Ending Settings (with_files seen argv);
            False ↦ read_options posix (with_file seen first) rest
          };
        EndOfOptions ↦ Ok Ending Settings (with_files seen rest);
        ShortOptions letters ↦
          match read_letters seen letters {
            Err ending ↦ Err Ending Settings ending;
            Ok settings ↦ read_options posix settings rest
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Err ending ↦ Err Ending Settings ending;
            Ok settings ↦ read_options posix settings rest
          }
      }
  }

data Argument = Operand | EndOfOptions | LongOption (List UInt8) | ShortOptions (List UInt8)

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match first {
        45 ↦
          match rest {
            Nil ↦ Operand;
            Cons second name ↦
              match second {
                45 ↦
                  match name {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ LongOption name
                  };
                _ ↦ ShortOptions rest
              }
          };
        _ ↦ Operand
      }
  }

fn read_letters (seen : Settings) (letters : List UInt8) : Result Ending Settings =
  match letters {
    Nil ↦ Ok Ending Settings seen;
    Cons letter more ↦
      match letter {
        102 ↦ read_letters (with_switch (PathSwitch LastMayMiss) seen) more;
        101 ↦ read_letters (with_switch (PathSwitch AllPresent) seen) more;
        109 ↦ read_letters (with_switch (PathSwitch AnyMayMiss) seen) more;
        110 ↦ read_letters (with_switch NoEndSwitch seen) more;
        113 ↦ read_letters (with_switch QuietSwitch seen) more;
        115 ↦ read_letters (with_switch QuietSwitch seen) more;
        118 ↦ read_letters (with_switch VerboseSwitch seen) more;
        122 ↦ read_letters (with_switch ZeroSwitch seen) more;
        _ ↦
          Err
            Ending
            Settings
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'readlink --help' for more information.")
```

## Long options

A long option may be shortened to any start that fits one name only. A name that
is written in full counts as itself, although `--canonicalize` is also the start
of two others. The table has every name that GNU knows, in the order in which
GNU lists them if a start fits several. No option takes a value.

```ken
data LongKind = LongSwitch Switch | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--canonicalize" (LongSwitch (PathSwitch LastMayMiss)))
    (Cons LongName (MkLongName b"--canonicalize-existing" (LongSwitch (PathSwitch AllPresent)))
    (Cons LongName (MkLongName b"--canonicalize-missing" (LongSwitch (PathSwitch AnyMayMiss)))
    (Cons LongName (MkLongName b"--no-newline" (LongSwitch NoEndSwitch))
    (Cons LongName (MkLongName b"--quiet" (LongSwitch QuietSwitch))
    (Cons LongName (MkLongName b"--silent" (LongSwitch QuietSwitch))
    (Cons LongName (MkLongName b"--verbose" (LongSwitch VerboseSwitch))
    (Cons LongName (MkLongName b"--zero" (LongSwitch ZeroSwitch))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"readlink (Ken examples)\n"))
    (Nil LongName))))))))))

-- A long option's name without its dashes, and whether a `=` follows it.
data Long = MkLong (List UInt8) Bool

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) False;
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) True;
        _ ↦
          match split_value rest {
            MkLong name has_value ↦ MkLong (Cons UInt8 first name) has_value
          }
      }
  }

fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Result Ending Settings =
  match long {
    MkLong octets has_value ↦
      let given : Bytes =
        bytes_concat b"--" (list_to_bytes octets)
      in
        match filter LongName (is_long given) long_names {
          Cons exact _ ↦ chosen seen exact has_value;
          Nil ↦
            match filter LongName (long_starts_with given) long_names {
              Nil ↦
                Err Ending Settings (misuse (around b"unrecognized option '" argument b"'"));
              Cons only more ↦
                match more {
                  Nil ↦ chosen seen only has_value;
                  Cons _ _ ↦
                    Err
                      Ending
                      Settings
                      (misuse
                        (bytes_concat
                          (around b"option '" argument b"' is ambiguous; possibilities:")
                          (possibilities (Cons LongName only more))))
                }
            }
        }
  }

fn is_long (given : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦ bytes_deceq_eq name given
  }

fn long_starts_with (start : Bytes) (entry : LongName) : Bool =
  match entry {
    MkLongName name _ ↦
      match bytes_slice name 0 (bytes_length start) {
        None ↦ False;
        Some found ↦ bytes_deceq_eq found start
      }
  }

fn possibilities (names : List LongName) : Bytes =
  match names {
    Nil ↦ b"";
    Cons entry more ↦
      match entry {
        MkLongName name _ ↦ bytes_concat (around b" '" name b"'") (possibilities more)
      }
  }

fn chosen (seen : Settings) (found : LongName) (has_value : Bool) : Result Ending Settings =
  match found {
    MkLongName name kind ↦
      match has_value {
        True ↦
          Err Ending Settings (misuse (around b"option '" name b"' doesn't allow an argument"));
        False ↦
          match kind {
            LongSwitch switch ↦ Ok Ending Settings (with_switch switch seen);
            LongText text ↦ Err Ending Settings (OwnText text)
          }
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: readlink [OPTION]... FILE...\n"
    (Cons Bytes b"Print the text of each FILE that is a symbolic link.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -f, --canonicalize           print the whole path of FILE, without links,\n"
    (Cons
      Bytes
      b"                               '.' and '..'; only the last name may be missing\n"
    (Cons Bytes b"  -e, --canonicalize-existing  the same, and no name may be missing\n"
    (Cons Bytes b"  -m, --canonicalize-missing   the same, and any name may be missing\n"
    (Cons
      Bytes
      b"  -n, --no-newline             print nothing after the line of a single FILE\n"
    (Cons Bytes b"  -q, --quiet, -s, --silent    give no reason for a failure (default)\n"
    (Cons Bytes b"  -v, --verbose                give the reason\n"
    (Cons Bytes b"  -z, --zero                   end each line with NUL\n"
    (Cons Bytes b"      --help                   print this text\n"
    (Cons Bytes b"      --version                print the tool's name\n"
    (Nil Bytes))))))))))))))
```

## Messages

With `-v` a message has the FILE as it was given, quoted as a shell word if it
needs that, and the C library's reason. `Invalid argument` means that FILE is
there, but is no link. Without `-v` only the exit code tells of a failure. These
messages come without `-v` too: a refused option, a missing FILE, `-n` with
several FILEs, a path that the tool cannot follow, and a failed write.

Each line is written when it is known. A failed write is reported at the end,
with the record of lost output in `Capability.System.ErrorText`.

```ken
fn failure_text (path : Bytes) (reason : IOError) : Bytes =
  bytes_concat (shell_escape_bytes path) (bytes_concat b": " (io_error_text reason))

fn cannot_look_text (path : Bytes) : Bytes =
  bytes_concat
    (shell_escape_bytes path)
    b": leads outside the working directory, where this tool cannot look"

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

proc announce (line : Bytes) (status : Status) : HostIO APartial Status visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Status
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout line))
    (λwritten.
      host_pure
        APartial
        Status
        (match status {
          MkStatus bad output ↦ MkStatus bad (after_write written output)
        }))

fn failed (status : Status) : Status =
  match status {
    MkStatus _ output ↦ MkStatus True output
  }

proc warn (message : Bytes) (status : Status) : HostIO APartial Status visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Status
    (report message)
    (λ_.
      host_pure
        APartial
        Status
        (match status {
          MkStatus _ output ↦ MkStatus True (after_message output)
        }))

proc report (message : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (around b"readlink: " message b"\n"))
```

## Exit codes

- **0:** Something was printed for every FILE, or the text of `--help` or
  `--version`.
- **1:** A FILE is no link, or has no such path, or the tool cannot look at it.
  Also if an option was refused, no FILE was given, or standard output could not
  be written.

```ken
proc finish (status : Status) : HostIO APartial ExitCode visits [Console] =
  match status {
    MkStatus bad output ↦
      match write_error_text output {
        Some problem ↦ stop problem;
        None ↦
          host_pure
            APartial
            ExitCode
            (match bad {
              True ↦ ExitCode.Failure 1;
              False ↦ ExitCode.Success
            })
      }
  }

proc finish_early (ending : Ending) : HostIO APartial ExitCode visits [Console] =
  match ending {
    Refusal text ↦ stop text;
    OwnText text ↦ host_bind APartial Status ExitCode (announce text started) finish
  }

proc stop (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (report message)
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))
```

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, but for the
last one:

- **A path that needs a name outside the working directory** is refused with
  exit 1 and a message, without `-v` too. GNU looks at the name.
- **A link that grows as it is followed,** such as `grow -> grow/x`, is an error
  with `-f`, `-e` and `-m`. GNU never ends. Without these options both print its
  text.
- **A directory above the working directory that may not be searched.** GNU says
  `Permission denied` for a whole path below it, but not with `-m`. The tool
  asks from the working directory, does not see this, and prints the right path
  or text.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word.
  `ken` ignores that signal, so the tool reports `write error: Broken pipe` and
  exits 1.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **The number of links.** With `-f`, `-e` and `-m` the tool stops with
  `Too many levels of symbolic links` and exit 1 after 16.8 million links in one
  FILE. GNU has no such end. At the measured 0.01 s for each link, that is two
  days away.

## Authoring findings

- **The tool builds natively, and the build is slow.** `ken native-build` took
  18 s of processor time, and the object file has 4.7 million octets.
  The native tool was compared with `ken run` for links, a file that is no link,
  missing names, a link to itself, `-f`, `-e`, `-m`, `-n` and `-v`, with standard
  output normal and full. Both gave the same output and exit code.
- **The host's `read_link` alone is not enough.** It refuses an absolute FILE, a
  `..` in FILE, and an absolute link on the way, although all of these may lead
  to a link below the working directory. So the tool walks to the last name
  itself.
- **The checking dominates.** With a `ken` that was not optimized it took 13 s
  of processor time, before `main` starts.
- **A FILE of many names is slow to parse.** `path_parse` puts each name at the
  end of those it has so far. A FILE of 2,047 times `./` took more than 50 s
  with that `ken`.
- **Copied code.** The options are read as `examples/realpath` reads them. No
  catalog package holds an option parser.
