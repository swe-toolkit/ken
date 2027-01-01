# `realpath`: print a path without links and dots

`realpath [OPTION]... FILE...` prints what GNU `realpath` 9.7 prints with
`LC_ALL=C`: for each FILE its whole path, in which no name is a symbolic link,
`.` or `..`.

```sh
ken run examples/realpath/realpath.ken.md -- [OPTION]... FILE...
```

| Option | Effect |
|---|---|
| none | only the last name of FILE may be missing |
| `-e`, `--canonicalize-existing` | no name may be missing |
| `-m`, `--canonicalize-missing` | any name may be missing, or be no directory |
| `-P`, `--physical` | follow each link where it stands (this is so without an option too) |
| `-L`, `--logical` | take `..` from the text first, then follow the links |
| `-s`, `--strip`, `--no-symlinks` | do not follow links |
| `--relative-to=DIR` | print the path as it is seen from DIR |
| `--relative-base=DIR` | print whole paths for files that are not below DIR |
| `-q`, `--quiet` | leave out most messages about a FILE |
| `-z`, `--zero` | end each line with a NUL and not with a newline |
| `--help`, `--version` | print this tool's text and exit |

The later one of `-e` and `-m` holds, and the last one of `-L`, `-P` and `-s`.

## Contents

1. [The program](#the-program)
2. [Following links](#following-links)
3. [A path seen from a directory](#a-path-seen-from-a-directory)
4. [Options](#options)
5. [Messages](#messages)
6. [Exit codes](#exit-codes)
7. [Divergences from GNU](#divergences-from-gnu)
8. [Authoring findings](#authoring-findings)

## The program

The options are read first. DIR of `--relative-to` and of `--relative-base` is
resolved next, by the same rules as a FILE, and a failure there ends the run. Each
FILE then gets its line or its message, and the run goes on with the next one.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Path.Posix (MkPath, path_join_valid, path_render, path_valid)

import Capability.Filesystem.Path.Resolve
  (Job,
    Presence,
    LastMayMiss,
    AllPresent,
    AnyMayMiss,
    Links,
    Follow,
    FollowLater,
    Keep,
    Answer,
    Resolved,
    Fails,
    CannotTell,
    job_in,
    resolve,
    must_be_directory,
    Name,
    whole_text,
    segments_of,
    one_segment,
    same_name,
    here_segment,
    up_segment,
    travel,
    steps_of,
    steps_in,
    names_lead,
    rendered_steps)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    ValueMustFollow,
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
  (Report, complain, finish, finish_early, no_report, put_text, report_failure, stop)

import Capability.System.ErrorText (io_error_text)

import Core.Logic.Transport (cong, trans)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (reverse, reverse_onto)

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
            Err ending ↦ finish_early ReadOnly b"realpath" ending;
            Ok settings ↦
              match operands_of settings {
                Nil ↦ finish_early ReadOnly b"realpath" (misuse b"realpath" b"missing operand");
                Cons first more ↦
                  with_shape
                    (job_in ReadOnly cap (presence_of settings) directory)
                    settings
                    (Cons Bytes first more)
              }
          }
      }
  }

proc with_shape
      (job : Job ReadOnly) (settings : Settings) (files : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings _ links _ _ to base _ ↦
      with_directory_of
        job
        links
        to
        (λto_names.
          with_directory_of
            job
            links
            base
            (λbase_names.
              host_bind
                ReadOnly
                Report
                ExitCode
                (print_paths job settings (shape_of to_names base_names) files no_report)
                (finish ReadOnly b"realpath")))
  }

-- The names of DIR, if it was given.
proc with_directory_of
      (job : Job ReadOnly)
      (links : Links)
      (given : Option Bytes)
      (next : Option (List Name) → HostIO ReadOnly ExitCode)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match given {
    None ↦ next (None (List Name));
    Some directory ↦
      host_bind
        ReadOnly
        Answer
        ExitCode
        (resolve ReadOnly job links directory)
        (λanswer.
          match must_be_directory ReadOnly job answer {
            Resolved place _ ↦ next (Some (List Name) (reverse Name place));
            Fails reason ↦ stop ReadOnly b"realpath" (failure_text directory reason);
            CannotTell ↦
              stop ReadOnly b"realpath" (failure_text directory IOError.CapabilityDenied)
          })
  }

proc print_paths
      (job : Job ReadOnly)
      (settings : Settings)
      (shape : Shape)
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
          Answer
          Report
          (resolve ReadOnly job (links_of settings) file)
          (λanswer. print_answer settings shape file answer report))
        (λnext. print_paths job settings shape rest next)
  }

proc print_answer
      (settings : Settings) (shape : Shape) (file : Bytes) (answer : Answer) (report : Report)
    : HostIO ReadOnly Report
    visits [Console] =
  match answer {
    Resolved place _ ↦
      put_text
        ReadOnly
        (bytes_concat (path_text shape (reverse Name place)) (line_end settings))
        report;
    CannotTell ↦
      complain ReadOnly b"realpath" (failure_text file IOError.CapabilityDenied) report;
    Fails reason ↦
      match quiet settings {
        True ↦ host_pure ReadOnly Report (report_failure report);
        False ↦ complain ReadOnly b"realpath" (failure_text file reason) report
      }
  }
```

## Following links

The tool follows links with `Capability.Filesystem.Path.Resolve`, which looks at
one name at a time.

- **`-P`** takes the names one by one. At a link, the names in its text come
  before those that are left.
- **`-L`** first resolves the path as `-s` does, and what comes out as `-P`
  does. So `link/..` is the directory that holds `link`.
- **`-s`** leaves a link in the path as a name. But GNU asks the system about
  each name, and the system does follow links for its answer. A link in a loop
  is therefore an error, and so is `file/x`. With `-m` too, nothing is asked at
  all.
- **An empty path** is no file, even with `-m`.

A chain of links that ends may have any length, but with `-L` and `-s` no more
than 40 links. With `-m` GNU takes one link of a loop as it stands, and so does
the tool.

The package proves that a whole path has no empty name, no `.` and no `..` when
it is printed, whatever the file system held.

## A path seen from a directory

`--relative-to` prints the way from DIR to the file: a `..` for each name of DIR
that the two do not share, then the names of the file that are left. If nothing is
left on either side, it prints `.`.

`--relative-base` alone does the same for a file below DIR, and prints a whole path
for any other. With both options, the DIR of `--relative-to` must itself be below
the one of `--relative-base`. Otherwise every path is printed whole.

```ken
-- Whole paths, or the way from the first directory for a file below the second.
data Shape = Whole | From (List Name) (List Name)

fn shape_of (to : Option (List Name)) (base : Option (List Name)) : Shape =
  match to {
    None ↦
      match base {
        None ↦ Whole;
        Some below ↦ From below below
      };
    Some from ↦
      match base {
        None ↦ From from (Nil Name);
        Some below ↦
          match is_below below from {
            True ↦ From from below;
            False ↦ Whole
          }
      }
  }

fn is_below (directory : List Name) (names : List Name) : Bool =
  match directory {
    Nil ↦ True;
    Cons first rest ↦
      match names {
        Nil ↦ False;
        Cons name more ↦
          match same_name first name {
            True ↦ is_below rest more;
            False ↦ False
          }
      }
  }

fn path_text (shape : Shape) (names : List Name) : Bytes =
  match shape {
    Whole ↦ whole_text names;
    From directory base ↦
      match is_below base names {
        True ↦ relative_text directory names;
        False ↦ whole_text names
      }
  }

fn relative_text (from : List Name) (to : List Name) : Bytes =
  path_render (MkPath False (or_here (relative from to)))

fn or_here (segments : List (List UInt8)) : List (List UInt8) =
  match segments {
    Nil ↦ one_segment here_segment;
    Cons _ _ ↦ segments
  }

fn relative (from : List Name) (to : List Name) : List (List UInt8) =
  match from {
    Nil ↦ segments_of to;
    Cons f from_rest ↦
      match to {
        Nil ↦ ups_then from (Nil (List UInt8));
        Cons t to_rest ↦
          match same_name f t {
            True ↦ relative from_rest to_rest;
            False ↦ ups_then from (segments_of to)
          }
      }
  }

fn ups_then (names : List Name) (after : List (List UInt8)) : List (List UInt8) =
  match names {
    Nil ↦ after;
    Cons _ rest ↦ ups_then rest (Cons (List UInt8) up_segment after)
  }
```

**The way leads back.** Read from DIR, the text that is printed gives the file's
whole path again. The theorem goes through `steps_of`, which reads operands, so
it is about the text itself.

```ken
theorem relative_text_leads_back
      (from : List Name) (to : List Name)
    : Equal
        (List Name)
        (travel (reverse Name from) (steps_of (relative_text from to)))
        (reverse Name to) =
  trans
    (List Name)
    (travel (reverse Name from) (steps_of (relative_text from to)))
    (travel (reverse Name from) (steps_in (or_here (relative from to))))
    (reverse Name to)
    (rendered_steps
      (or_here (relative from to))
      (or_here_valid (relative from to) (relative_valid from to))
      (reverse Name from))
    (trans
      (List Name)
      (travel (reverse Name from) (steps_in (or_here (relative from to))))
      (travel (reverse Name from) (steps_in (relative from to)))
      (reverse Name to)
      (or_here_stays (relative from to) (reverse Name from))
      (relative_leads from to (Nil Name)))

-- `shared` holds the names that both paths begin with, innermost first.
theorem relative_leads
      (from : List Name) (to : List Name) (shared : List Name)
    : Equal
        (List Name)
        (travel (reverse_onto Name from shared) (steps_in (relative from to)))
        (reverse_onto Name to shared) =
  match from {
    Nil ↦ names_lead to shared;
    Cons f from_rest ↦
      match to {
        Nil ↦ ups_lead (Cons Name f from_rest) (Nil (List UInt8)) shared;
        Cons t to_rest ↦
          relative_leads_by
            f
            from_rest
            t
            to_rest
            shared
            (relative_leads from_rest to_rest (Cons Name f shared))
            (same_name f t)
            Refl
      }
  }
```

The two directions of the choice in `relative`: a name that both paths have is
passed over, and from the first one that differs the way goes up and down again.

```ken
theorem relative_leads_by
      (f : Name)
      (from_rest : List Name)
      (t : Name)
      (to_rest : List Name)
      (shared : List Name)
      (later : Equal
        (List Name)
        (travel
          (reverse_onto Name from_rest (Cons Name f shared))
          (steps_in (relative from_rest to_rest)))
        (reverse_onto Name to_rest (Cons Name f shared)))
      (same : Bool)
    : Equal Bool (same_name f t) same
      → Equal
        (List Name)
        (travel
          (reverse_onto Name from_rest (Cons Name f shared))
          (steps_in (relative_by f from_rest t to_rest same)))
        (reverse_onto Name to_rest (Cons Name t shared)) =
  match same {
    True ↦
      λis_same.
        trans
          (List Name)
          (travel
            (reverse_onto Name from_rest (Cons Name f shared))
            (steps_in (relative from_rest to_rest)))
          (reverse_onto Name to_rest (Cons Name f shared))
          (reverse_onto Name to_rest (Cons Name t shared))
          later
          (cong
            Name
            (List Name)
            f
            t
            (λname. reverse_onto Name to_rest (Cons Name name shared))
            (same_name::sound f t is_same));
    False ↦
      λ_.
        trans
          (List Name)
          (travel
            (reverse_onto Name (Cons Name f from_rest) shared)
            (steps_in (ups_then (Cons Name f from_rest) (segments_of (Cons Name t to_rest)))))
          (travel shared (steps_in (segments_of (Cons Name t to_rest))))
          (reverse_onto Name (Cons Name t to_rest) shared)
          (ups_lead (Cons Name f from_rest) (segments_of (Cons Name t to_rest)) shared)
          (names_lead (Cons Name t to_rest) shared)
  }

fn relative_by
      (f : Name) (from_rest : List Name) (t : Name) (to_rest : List Name) (same : Bool)
    : List (List UInt8) =
  match same {
    True ↦ relative from_rest to_rest;
    False ↦ ups_then (Cons Name f from_rest) (segments_of (Cons Name t to_rest))
  }

-- Each `..` takes back one name.
theorem ups_lead
      (names : List Name) (after : List (List UInt8)) (shared : List Name)
    : Equal
        (List Name)
        (travel (reverse_onto Name names shared) (steps_in (ups_then names after)))
        (travel shared (steps_in after)) =
  match names {
    Nil ↦ Refl;
    Cons name rest ↦ ups_lead rest (Cons (List UInt8) up_segment after) (Cons Name name shared)
  }
```

The text of a relative path is taken apart into the segments that went into it,
because each of them is valid. The package's `rendered_steps` needs that.

```ken
theorem or_here_stays
      (segments : List (List UInt8)) (here : List Name)
    : Equal
        (List Name)
        (travel here (steps_in (or_here segments)))
        (travel here (steps_in segments)) =
  match segments {
    Nil ↦ Refl;
    Cons _ _ ↦ Refl
  }

theorem or_here_valid
      (segments : List (List UInt8))
    : Eq Bool (path_valid (MkPath False segments)) True
      → Eq Bool (path_valid (MkPath False (or_here segments))) True =
  match segments {
    Nil ↦ λ_. Proved;
    Cons _ _ ↦ λis_valid. is_valid
  }

theorem relative_valid
      (from : List Name) (to : List Name)
    : Eq Bool (path_valid (MkPath False (relative from to))) True =
  match from {
    Nil ↦ segments_of::valid False to;
    Cons f from_rest ↦
      match to {
        Nil ↦ ups_valid (Cons Name f from_rest) (Nil (List UInt8)) Proved;
        Cons t to_rest ↦
          relative_valid_by
            f
            from_rest
            t
            to_rest
            (relative_valid from_rest to_rest)
            (same_name f t)
      }
  }

theorem relative_valid_by
      (f : Name)
      (from_rest : List Name)
      (t : Name)
      (to_rest : List Name)
      (later : Eq Bool (path_valid (MkPath False (relative from_rest to_rest))) True)
      (same : Bool)
    : Eq Bool (path_valid (MkPath False (relative_by f from_rest t to_rest same))) True =
  match same {
    True ↦ later;
    False ↦
      ups_valid
        (Cons Name f from_rest)
        (segments_of (Cons Name t to_rest))
        (segments_of::valid False (Cons Name t to_rest))
  }

theorem ups_valid
      (names : List Name) (after : List (List UInt8))
    : Eq Bool (path_valid (MkPath False after)) True
      → Eq Bool (path_valid (MkPath False (ups_then names after))) True =
  match names {
    Nil ↦ λis_valid. is_valid;
    Cons _ rest ↦
      λis_valid.
        ups_valid
          rest
          (Cons (List UInt8) up_segment after)
          (path_join_valid
            (MkPath False (one_segment up_segment))
            (MkPath False after)
            Proved
            is_valid)
  }
```

## Options

Options may stand before, between and after the FILEs, until `--`. If
`POSIXLY_CORRECT` is set, the first FILE ends them. A lone `-` and an empty
argument are FILEs. The arguments are read in order, and the first `--help`,
`--version` or refused option ends the run before anything is printed.

```ken
-- Presence, links, quiet, the octet that ends a line, the DIRs of
-- `--relative-to` and `--relative-base`, and the FILEs, last first.
data Settings = MkSettings Presence Links Bool Bytes (Option Bytes) (Option Bytes) (List Bytes)

const no_settings : Settings =
  MkSettings LastMayMiss Follow False b"\n" (None Bytes) (None Bytes) (Nil Bytes)

fn presence_of (settings : Settings) : Presence =
  match settings {
    MkSettings presence _ _ _ _ _ _ ↦ presence
  }

fn links_of (settings : Settings) : Links =
  match settings {
    MkSettings _ links _ _ _ _ _ ↦ links
  }

fn quiet (settings : Settings) : Bool =
  match settings {
    MkSettings _ _ yes _ _ _ _ ↦ yes
  }

fn line_end (settings : Settings) : Bytes =
  match settings {
    MkSettings _ _ _ octet _ _ _ ↦ octet
  }

fn operands_of (settings : Settings) : List Bytes =
  match settings {
    MkSettings _ _ _ _ _ _ files ↦ reverse Bytes files
  }

data Switch =
  ExistingSwitch
  | MissingSwitch
  | LogicalSwitch
  | PhysicalSwitch
  | StripSwitch
  | QuietSwitch
  | ZeroSwitch

fn with_switch (switch : Switch) (seen : Settings) : Settings =
  match seen {
    MkSettings presence links hush octet to base files ↦
      match switch {
        ExistingSwitch ↦ MkSettings AllPresent links hush octet to base files;
        MissingSwitch ↦ MkSettings AnyMayMiss links hush octet to base files;
        LogicalSwitch ↦ MkSettings presence FollowLater hush octet to base files;
        PhysicalSwitch ↦ MkSettings presence Follow hush octet to base files;
        StripSwitch ↦ MkSettings presence Keep hush octet to base files;
        QuietSwitch ↦ MkSettings presence links True octet to base files;
        ZeroSwitch ↦ MkSettings presence links hush b"\0" to base files
      }
  }

data Which = RelativeTo | RelativeBase

fn with_directory (which : Which) (directory : Bytes) (seen : Settings) : Settings =
  match seen {
    MkSettings presence links hush octet to base files ↦
      match which {
        RelativeTo ↦ MkSettings presence links hush octet (Some Bytes directory) base files;
        RelativeBase ↦ MkSettings presence links hush octet to (Some Bytes directory) files
      }
  }

fn with_file (seen : Settings) (file : Bytes) : Settings =
  match seen {
    MkSettings presence links hush octet to base files ↦
      MkSettings presence links hush octet to base (Cons Bytes file files)
  }
```

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from this list. The entries stand in the order in which GNU lists the names if a
start fits several options.

```ken
-- The tool's own name for each option.
data Meaning = Switches Switch | TakesDirectory Which | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'e'
      Proved
      b"--canonicalize-existing"
      Valueless
      b"no name may be missing"
      (Switches ExistingSwitch))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'm'
      Proved
      b"--canonicalize-missing"
      Valueless
      b"any name may be missing"
      (Switches MissingSwitch))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--relative-to"
      (ValueMustFollow b"DIR")
      b"print the path as seen from DIR"
      (TakesDirectory RelativeTo))
  (Cons
    (Described Meaning)
    (only_name
      Meaning
      b"--relative-base"
      (ValueMustFollow b"DIR")
      b"print whole paths outside DIR"
      (TakesDirectory RelativeBase))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'q'
      Proved
      b"--quiet"
      Valueless
      b"leave out most messages"
      (Switches QuietSwitch))
  (Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 's' Proved) (Nil UInt8))
      (Cons Bytes b"--strip" (Cons Bytes b"--no-symlinks" (Nil Bytes)))
      Valueless
      (Cons Bytes b"do not follow links" (Nil Bytes))
      (Switches StripSwitch))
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
    (letter_and_name
      Meaning
      'L'
      Proved
      b"--logical"
      Valueless
      b"take '..' from the text before links"
      (Switches LogicalSwitch))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'P'
      Proved
      b"--physical"
      Valueless
      b"follow links where they stand (default)"
      (Switches PhysicalSwitch))
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))))))))

theorem each_letter_once : Equal Bool (letters_once Meaning options) True = Proved

fn read_command_line (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described Meaning Settings b"realpath" options posix after_argument no_settings argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand file ↦ Ok Ending Settings (with_file seen file);
    ChosenOption meaning value ↦
      match meaning {
        Switches switch ↦ Ok Ending Settings (with_switch switch seen);
        TakesDirectory which ↦
          Ok
            Ending
            Settings
            (match value {
              None ↦ seen;
              Some directory ↦ with_directory which directory seen
            });
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"realpath (Ken examples)\n")
      }
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: realpath [OPTION]... FILE...\n"
    (Cons Bytes b"Print the whole path of each FILE, without links, '.' and '..'.\n"
    (Cons Bytes b"Only the last name may be missing.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))
```

The two options with a DIR always come with a value, because their rule says
`ValueMustFollow`. The step cannot see that, so it has an arm for none.

## Messages

A message has the FILE as it was given, quoted as a shell word if it needs that,
and the C library's reason. `-q` leaves these out. It does not leave out a
message about DIR, or a failed write.

Each path is written when it is known. `Capability.Process.Report` keeps what went
wrong, and a failed write is reported at the end.

```ken
fn failure_text (path : Bytes) (reason : IOError) : Bytes =
  bytes_concat (shell_escape_bytes path) (bytes_concat b": " (io_error_text reason))
```

## Exit codes

- **0:** Every path was printed, or the text of `--help` or `--version`.
- **1:** A FILE or DIR has no such path. Also if an option was refused, no FILE
  was given, or standard output could not be written. Stderr says which, but for
  what `-q` leaves out, and unless the reader of a pipe has gone.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, but for the
last one:

- **A link that grows as it is followed,** such as `grow -> grow/x`, is an error
  with exit 1. GNU never ends.
- **A path of 4,096 octets or more through a plain file,** such as `file/x/x/...`,
  with `-s` or `-L`. The tool says `Not a directory`, where GNU says `File name too
  long`. Both exit with 1.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything.
- **A closed standard output** takes every path, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **The number of links.** The tool stops with `Too many levels of symbolic links`
  and exit 1 after 16.8 million links in one operand. GNU has no such end. At the
  measured 0.01 s for each link, that is two days away.

## Authoring findings

- **The tool builds natively, and the build is slow.** `ken native-build` took 34 s
  of processor time with an optimized compiler. The program gives GNU's output,
  messages and exit code on 600 generated command lines. The rows of the test run it
  under `ken run` only.
- **The checking dominates.** A run took 5 s of processor time with an optimized
  `ken`, nearly all of it before `main` starts. A path costs about 0.01 s, and a
  chain of 300 links 3 s.
- **A walk that takes `..` for each name from the text** is in
  `Capability.Filesystem.Path.Posix` as `path_normalize`, for a whole path only.
  This tool needs the same step by step, between looks at the file system. So
  `Capability.Filesystem.Path.Resolve` has its own `travel`.
- **Long names are slow to parse.** `path_parse` puts each octet at the end of the
  name so far, so its cost grows with the square of a name's length.
