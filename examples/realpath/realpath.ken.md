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
| `-e` | no name may be missing |
| `-m` | any name may be missing, or be no directory |
| `-P` | follow each link where it stands (this is so without an option too) |
| `-L` | take `..` from the text first, then follow the links |
| `-s` | do not follow links |
| `--relative-to=DIR` | print the path as it is seen from DIR |
| `--relative-base=DIR` | print whole paths for files that are not below DIR |
| `-q` | leave out most messages about a FILE |
| `-z` | end each line with a NUL and not with a newline |

The later one of `-e` and `-m` holds, and the last one of `-L`, `-P` and `-s`.

**A path that leaves the working directory is often refused.** A Ken program can
look only at names below the directory in which it started. For another name the
tool cannot tell whether it is a link, so it [does not
guess](#where-the-tool-can-look):

    realpath: /usr/bin: leads outside the working directory, where this tool cannot look

## Contents

1. [The program](#the-program)
2. [Where the tool can look](#where-the-tool-can-look)
3. [Following links](#following-links)
4. [A path seen from a directory](#a-path-seen-from-a-directory)
5. [Options](#options)
6. [Long options](#long-options)
7. [Messages](#messages)
8. [Exit codes](#exit-codes)
9. [Divergences from GNU](#divergences-from-gnu)
10. [Authoring findings](#authoring-findings)

## The program

The options are read first. DIR of `--relative-to` and of `--relative-base` is
resolved next, by the same rules as a FILE, and a failure there ends the run. Each
FILE then gets its line or its message, and the run goes on with the next one.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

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

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.ErrorText
  (LostOutput, NoneLost, after_message, after_write, io_error_text, write_error_text)

import Core.Classes.LawfulClasses (bool_or, bytes_deceq_eq)

import Core.Logic.Transport (cong, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, reverse, reverse_onto)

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
                  with_shape
                    (job_in APartial cap (presence_of settings) directory)
                    settings
                    (Cons Bytes first more)
              }
          }
      }
  }

proc with_shape
      (job : Job APartial) (settings : Settings) (files : List Bytes)
    : HostIO APartial ExitCode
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
                APartial
                Status
                ExitCode
                (print_paths
                  job
                  settings
                  (shape_of to_names base_names)
                  files
                  (MkStatus False NoneLost))
                finish))
  }

-- The names of DIR, if it was given.
proc with_directory_of
      (job : Job APartial)
      (links : Links)
      (given : Option Bytes)
      (next : Option (List Name) → HostIO APartial ExitCode)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match given {
    None ↦ next (None (List Name));
    Some directory ↦
      host_bind
        APartial
        Answer
        ExitCode
        (resolve APartial job links directory)
        (λanswer.
          match must_be_directory APartial job answer {
            Resolved place _ ↦ next (Some (List Name) (reverse Name place));
            Fails reason ↦ stop (failure_text directory reason);
            CannotTell ↦ stop (cannot_tell_text directory)
          })
  }

-- Whether something went wrong, and what became of the lines on stdout.
data Status = MkStatus Bool LostOutput

proc print_paths
      (job : Job APartial)
      (settings : Settings)
      (shape : Shape)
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
          Answer
          Status
          (resolve APartial job (links_of settings) file)
          (λanswer. print_answer settings shape file answer status))
        (λnext. print_paths job settings shape rest next)
  }

proc print_answer
      (settings : Settings) (shape : Shape) (file : Bytes) (answer : Answer) (status : Status)
    : HostIO APartial Status
    visits [Console] =
  match answer {
    Resolved place _ ↦
      announce (bytes_concat (path_text shape (reverse Name place)) (line_end settings)) status;
    CannotTell ↦ warn (cannot_tell_text file) status;
    Fails reason ↦
      match quiet settings {
        True ↦ host_pure APartial Status (failed status);
        False ↦ warn (failure_text file reason) status
      }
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

## Where the tool can look

The tool follows links with `Capability.Filesystem.Path.Resolve`. That package
looks at one name at a time, and it can look only at names below the working
directory. The working directory and those above it are known to hold no link.
So `realpath ..` needs no look, nor does an absolute link that leads back to a
file below.

A path that needs any other name is refused with exit 1, and nothing is printed
for it. With `-s` and `-m` together no name is looked at, so nothing is refused.

## Following links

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

fn with_files (seen : Settings) (more : List Bytes) : Settings =
  match more {
    Nil ↦ seen;
    Cons file rest ↦ with_files (with_file seen file) rest
  }

-- Why the options ended the run: a refusal for stderr or a text for stdout.
data Ending = Refusal Bytes | OwnText Bytes

-- What one argument leaves: settings to go on with, a wait for DIR with the
-- refusal if there is none, or the end of the run.
data Reading = Continue Settings | WantsDirectory Which Settings Ending | Stop Ending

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
            Stop ending ↦ Err Ending Settings ending;
            WantsDirectory _ _ ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options posix settings rest
          };
        LongOption name ↦
          match read_long seen first (split_value name) {
            Stop ending ↦ Err Ending Settings ending;
            Continue settings ↦ read_options posix settings rest;
            WantsDirectory which settings missing ↦
              match rest {
                Nil ↦ Err Ending Settings missing;
                Cons directory more ↦
                  read_options posix (with_directory which directory settings) more
              }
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

fn read_letters (seen : Settings) (letters : List UInt8) : Reading =
  match letters {
    Nil ↦ Continue seen;
    Cons letter more ↦
      match letter {
        101 ↦ read_letters (with_switch ExistingSwitch seen) more;
        109 ↦ read_letters (with_switch MissingSwitch seen) more;
        76 ↦ read_letters (with_switch LogicalSwitch seen) more;
        80 ↦ read_letters (with_switch PhysicalSwitch seen) more;
        115 ↦ read_letters (with_switch StripSwitch seen) more;
        113 ↦ read_letters (with_switch QuietSwitch seen) more;
        122 ↦ read_letters (with_switch ZeroSwitch seen) more;
        _ ↦
          Stop
            (misuse
              (around
                b"invalid option -- '"
                (list_to_bytes (Cons UInt8 letter (Nil UInt8)))
                b"'"))
      }
  }

fn misuse (problem : Bytes) : Ending =
  Refusal (bytes_concat problem b"\nTry 'realpath --help' for more information.")
```

## Long options

A long option may be shortened to any start that fits one name only. The table has
every name that GNU knows, in the order in which GNU lists them if a start fits
several.

```ken
data LongKind = LongSwitch Switch | LongDirectory Which | LongText Bytes

data LongName = MkLongName Bytes LongKind

const long_names : List LongName =
  Cons
    LongName
    (MkLongName b"--canonicalize-existing" (LongSwitch ExistingSwitch))
    (Cons LongName (MkLongName b"--canonicalize-missing" (LongSwitch MissingSwitch))
    (Cons LongName (MkLongName b"--relative-to" (LongDirectory RelativeTo))
    (Cons LongName (MkLongName b"--relative-base" (LongDirectory RelativeBase))
    (Cons LongName (MkLongName b"--quiet" (LongSwitch QuietSwitch))
    (Cons LongName (MkLongName b"--strip" (LongSwitch StripSwitch))
    (Cons LongName (MkLongName b"--no-symlinks" (LongSwitch StripSwitch))
    (Cons LongName (MkLongName b"--zero" (LongSwitch ZeroSwitch))
    (Cons LongName (MkLongName b"--logical" (LongSwitch LogicalSwitch))
    (Cons LongName (MkLongName b"--physical" (LongSwitch PhysicalSwitch))
    (Cons LongName (MkLongName b"--help" (LongText help_text))
    (Cons LongName (MkLongName b"--version" (LongText b"realpath (Ken examples)\n"))
    (Nil LongName))))))))))))

-- A long option's name without its dashes, and what follows the first `=`.
data Long = MkLong (List UInt8) (Option Bytes)

fn split_value (octets : List UInt8) : Long =
  match octets {
    Nil ↦ MkLong (Nil UInt8) (None Bytes);
    Cons first rest ↦
      match first {
        61 ↦ MkLong (Nil UInt8) (Some Bytes (list_to_bytes rest));
        _ ↦
          match split_value rest {
            MkLong name value ↦ MkLong (Cons UInt8 first name) value
          }
      }
  }

-- No name starts with another, so a full name fits itself only.
fn read_long (seen : Settings) (argument : Bytes) (long : Long) : Reading =
  match long {
    MkLong octets value ↦
      match filter LongName
        (long_starts_with (bytes_concat b"--" (list_to_bytes octets)))
        long_names {
        Nil ↦ Stop (misuse (around b"unrecognized option '" argument b"'"));
        Cons only more ↦
          match more {
            Nil ↦ chosen seen only value;
            Cons _ _ ↦
              Stop
                (misuse
                  (bytes_concat
                    (around b"option '" argument b"' is ambiguous; possibilities:")
                    (possibilities (Cons LongName only more))))
          }
      }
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

fn chosen (seen : Settings) (found : LongName) (value : Option Bytes) : Reading =
  match found {
    MkLongName name kind ↦
      match kind {
        LongSwitch switch ↦ without_value name value (Continue (with_switch switch seen));
        LongText text ↦ without_value name value (Stop (OwnText text));
        LongDirectory which ↦
          match value {
            None ↦
              WantsDirectory
                which
                seen
                (misuse (around b"option '" name b"' requires an argument"));
            Some directory ↦ Continue (with_directory which directory seen)
          }
      }
  }

fn without_value (name : Bytes) (value : Option Bytes) (reading : Reading) : Reading =
  match value {
    None ↦ reading;
    Some _ ↦ Stop (misuse (around b"option '" name b"' doesn't allow an argument"))
  }

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: realpath [OPTION]... FILE...\n"
    (Cons Bytes b"Print the whole path of each FILE, without links, '.' and '..'.\n"
    (Cons Bytes b"Only the last name may be missing.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -e, --canonicalize-existing  no name may be missing\n"
    (Cons Bytes b"  -m, --canonicalize-missing   any name may be missing\n"
    (Cons Bytes b"  -L, --logical                take '..' from the text before links\n"
    (Cons Bytes b"  -P, --physical               follow links where they stand (default)\n"
    (Cons Bytes b"  -s, --strip, --no-symlinks   do not follow links\n"
    (Cons Bytes b"      --relative-to=DIR        print the path as seen from DIR\n"
    (Cons Bytes b"      --relative-base=DIR      print whole paths outside DIR\n"
    (Cons Bytes b"  -q, --quiet                  leave out most messages\n"
    (Cons Bytes b"  -z, --zero                   end each line with NUL\n"
    (Cons Bytes b"      --help                   print this text\n"
    (Cons Bytes b"      --version                print the tool's name\n"
    (Nil Bytes))))))))))))))))
```

## Messages

A message has the FILE as it was given, quoted as a shell word if it needs that,
and the C library's reason. `-q` leaves these out. It does not leave out the
refusal of a path that the tool cannot follow, a message about DIR, or a failed
write.

Each path is written when it is known. A failed write is reported at the end, with
the record of lost output in `Capability.System.ErrorText`.

```ken
fn failure_text (path : Bytes) (reason : IOError) : Bytes =
  bytes_concat (shell_escape_bytes path) (bytes_concat b": " (io_error_text reason))

fn cannot_tell_text (path : Bytes) : Bytes =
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
    (write ConsoleStream.Stderr (around b"realpath: " message b"\n"))
```

## Exit codes

- **0:** Every path was printed, or the text of `--help` or `--version`.
- **1:** A FILE or DIR has no such path, or the tool cannot look at it. Also if an
  option was refused, no FILE was given, or standard output could not be written.
  Stderr says which, but for what `-q` leaves out.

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
    OwnText text ↦
      host_bind APartial Status ExitCode (announce text (MkStatus False NoneLost)) finish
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

- **A path that needs a name outside the working directory** is
  [refused](#where-the-tool-can-look) with exit 1, and nothing is printed for it.
  GNU looks at the name. `-q` does not hide this message.
- **A link that grows as it is followed,** such as `grow -> grow/x`, is an error
  with exit 1. GNU never ends.
- **A directory above the working directory that may not be searched.** GNU says
  `Permission denied` for every name below it, but not with `-m`. The tool asks
  from the working directory, does not see this, and prints the right path.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word. `ken`
  ignores that signal, so the tool reports `write error: Broken pipe` and exits 1.
- **A closed standard output** takes every path, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **The number of links.** The tool stops with `Too many levels of symbolic links`
  and exit 1 after 16.8 million links in one operand. GNU has no such end. At the
  measured 0.01 s for each link, that is two days away.

## Authoring findings

- **The tool does not build natively.** `ken native-build` stopped after 174 s, on a
  loaded machine and with a compiler that was not optimized, with `a carried
  recursive hypothesis is an eliminated value, not a callable, so it takes no
  arguments, but the call provides 1`.
- **The checking dominates.** A run took 5 s of processor time with an optimized
  `ken`, nearly all of it before `main` starts. A path costs about 0.01 s, and a
  chain of 300 links 3 s.
- **A walk that takes `..` for each name from the text** is in
  `Capability.Filesystem.Path.Posix` as `path_normalize`, for a whole path only.
  This tool needs the same step by step, between looks at the file system. So
  `Capability.Filesystem.Path.Resolve` has its own `travel`.
- **Long names are slow to parse.** `path_parse` puts each octet at the end of the
  name so far, so its cost grows with the square of a name's length.
