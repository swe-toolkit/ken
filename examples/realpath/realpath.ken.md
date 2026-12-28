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
2. [Names that a path may hold](#names-that-a-path-may-hold)
3. [Steps](#steps)
4. [Where the tool can look](#where-the-tool-can-look)
5. [Following links](#following-links)
6. [Links that lead back to themselves](#links-that-lead-back-to-themselves)
7. [Keeping links](#keeping-links)
8. [A path seen from a directory](#a-path-seen-from-a-directory)
9. [Options](#options)
10. [Long options](#long-options)
11. [Messages](#messages)
12. [Exit codes](#exit-codes)
13. [Divergences from GNU](#divergences-from-gnu)
14. [Authoring findings](#authoring-findings)

## The program

The options are read first. DIR of `--relative-to` and of `--relative-base` is
resolved next, by the same rules as a FILE, and a failure there ends the run. Each
FILE then gets its line or its message, and the run goes on with the next one.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata, read_link)

import Capability.Filesystem.Path.Posix
  (MkPath,
    Path,
    path_byte_is_slash,
    path_is_absolute,
    path_join_valid,
    path_parse,
    path_parse_render_valid,
    path_render,
    path_valid)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    io_error_errno,
    io_error_text,
    write_error_text)

import Core.Classes.LawfulClasses
  (DecEq_instance_List,
    DecEq_instance_UInt8,
    IsTrue,
    bool_and,
    bool_not,
    bool_or,
    bytes_deceq_eq,
    uint8_deceq_eq)

import Core.Logic.Compare (list_eq)

import Core.Logic.Transport (cong, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived (filter, list_append, map, reverse, reverse_onto)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Numeric.Nat.Arithmetic (mul)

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
                    (MkJob cap (presence_of settings) (names_of directory))
                    settings
                    (Cons Bytes first more)
              }
          }
      }
  }

-- What stays the same for all paths. The names are those of the working
-- directory, from the root down.
data Job = MkJob (Cap APartial) Presence (List Name)

-- Which names of a path may be missing.
data Presence = LastMayMiss | AllPresent | AnyMayMiss

proc with_shape
      (job : Job) (settings : Settings) (files : List Bytes)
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
      (job : Job)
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
        (resolve job links directory)
        (λanswer.
          match must_be_directory job answer {
            Resolved place _ ↦ next (Some (List Name) (reverse Name place));
            Fails reason ↦ stop (failure_text directory reason);
            CannotTell ↦ stop (cannot_tell_text directory)
          })
  }

-- With `-e`, DIR must be a directory.
fn must_be_directory (job : Job) (answer : Answer) : Answer =
  match job {
    MkJob _ presence _ ↦
      match presence {
        LastMayMiss ↦ answer;
        AnyMayMiss ↦ answer;
        AllPresent ↦
          match answer {
            Fails _ ↦ answer;
            CannotTell ↦ answer;
            Resolved _ kind ↦
              match kind {
                NoDirectory ↦ Fails not_a_directory;
                Directory ↦ answer;
                Absent ↦ answer;
                Unseen ↦ answer;
                InLoop _ ↦ answer
              }
          }
      }
  }

-- Whether something went wrong, and what became of the lines on stdout.
data Status = MkStatus Bool LostOutput

proc print_paths
      (job : Job) (settings : Settings) (shape : Shape) (files : List Bytes) (status : Status)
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
          (resolve job (links_of settings) file)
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

## Names that a path may hold

A `Name` is one name of a path, with a proof that it is a proper one: it has an
octet, it has no slash, and it is not `.` or `..`. The tool can make a `Name`
only through `named`, which tests that. All paths that it works on, and all
whole paths that it prints, are lists of `Name`.

```ken
data Name : Type where {
  MkName : (octets : List UInt8) → IsTrue (proper octets) → Name
}

fn octets_of (name : Name) : List UInt8 =
  match name {
    MkName octets _ ↦ octets
  }

fn proper (octets : List UInt8) : Bool =
  bool_and
    (path_valid (MkPath False (one_segment octets)))
    (bool_not (bool_or (same_octets octets here_segment) (same_octets octets up_segment)))

fn one_segment (octets : List UInt8) : List (List UInt8) =
  Cons (List UInt8) octets (Nil (List UInt8))

fn same_octets (a : List UInt8) (b : List UInt8) : Bool = list_eq UInt8 uint8_deceq_eq a b

const here_segment : List UInt8 = Cons UInt8 46 (Nil UInt8)

const up_segment : List UInt8 = Cons UInt8 46 (Cons UInt8 46 (Nil UInt8))

fn whole_text (names : List Name) : Bytes = path_render (MkPath True (segments_of names))

fn segments_of (names : List Name) : List (List UInt8) = map Name (List UInt8) octets_of names
```

So the text of a whole path, taken apart again, gives exactly the names that went
into it, and each of them is proper. The path has no empty name, no `.` and no
`..`, whatever the file system held.

```ken
theorem whole_text_has_these_names
      (names : List Name)
    : Eq Path (path_parse (whole_text names)) (MkPath True (segments_of names)) =
  path_parse_render_valid (MkPath True (segments_of names)) (names_are_valid True names)

theorem name_is_proper (name : Name) : IsTrue (proper (octets_of name)) =
  match name {
    MkName _ is_proper ↦ is_proper
  }

theorem names_are_valid
      (absolute : Bool) (names : List Name)
    : Eq Bool (path_valid (MkPath absolute (segments_of names))) True =
  match names {
    Nil ↦ Proved;
    Cons name rest ↦
      path_join_valid
        (MkPath False (one_segment (octets_of name)))
        (MkPath False (segments_of rest))
        (bool_and::left
          (path_valid (MkPath False (one_segment (octets_of name))))
          (bool_not
            (bool_or
              (same_octets (octets_of name) here_segment)
              (same_octets (octets_of name) up_segment)))
          (name_is_proper name))
        (names_are_valid False rest)
  }
```

## Steps

An operand and the text of a link are read as steps. A slash at the end is a step
of its own: what stands before it must be a directory if it exists. `Leave` is in no
text. The walk puts it where the text of a link ends.

A place is the list of names from the root, with the innermost first. `travel`
takes the steps without a look at the file system. It is what `-s` with `-m` does.

```ken
data Step = Enter Name | Same | Up | Slash | Leave

fn steps_of (text : Bytes) : List Step =
  list_append
    Step
    (map (List UInt8) Step step_of (segments_in (path_parse text)))
    (slash_at_end (bytes_to_list text))

fn segments_in (path : Path) : List (List UInt8) =
  match path {
    MkPath _ segments ↦ segments
  }

fn step_of (octets : List UInt8) : Step = step_by octets (proper octets) Refl

fn step_by (octets : List UInt8) (good : Bool) : Equal Bool (proper octets) good → Step =
  match good {
    True ↦ λtested. Enter (MkName octets tested);
    False ↦
      λ_.
        match same_octets octets up_segment {
          True ↦ Up;
          -- `path_parse` gives no empty segment and none with a slash.
          False ↦ Same
        }
  }

fn slash_at_end (octets : List UInt8) : List Step =
  match octets {
    Nil ↦ Nil Step;
    Cons octet rest ↦
      match rest {
        Nil ↦ slash_if (path_byte_is_slash octet);
        Cons _ _ ↦ slash_at_end rest
      }
  }

fn slash_if (found : Bool) : List Step =
  match found {
    True ↦ Cons Step Slash (Nil Step);
    False ↦ Nil Step
  }

fn travel (here : List Name) (steps : List Step) : List Name =
  match steps {
    Nil ↦ here;
    Cons step rest ↦ travel (moved here step) rest
  }

fn moved (here : List Name) (step : Step) : List Name =
  match step {
    Enter name ↦ Cons Name name here;
    Same ↦ here;
    Up ↦ above here;
    Slash ↦ here;
    Leave ↦ here
  }

-- The root is its own parent.
fn above (here : List Name) : List Name =
  match here {
    Nil ↦ Nil Name;
    Cons _ parent ↦ parent
  }

-- From the root down. The path of the working directory is given by the system.
fn names_of (path : Bytes) : List Name = reverse Name (travel (Nil Name) (steps_of path))

fn starts_at_root (text : Bytes) : Bool = path_is_absolute (path_parse text)
```

## Where the tool can look

The system gives the path of the working directory without a link in it. So the
tool knows of three kinds of places:

1. **Below the working directory** it can look: `file_metadata` tells what a name
   is, without following it, and `read_link` gives the text of a link. All names
   on the way are resolved already, so the host never follows a link for the tool.
2. **The working directory and those above it** are directories, and no links.
   `realpath ..` needs no look, nor does an absolute link that leads back to a file
   below.
3. **Anywhere else** it cannot look. A path that needs one of these names is
   refused with exit 1, and nothing is printed for it. With `-s` and `-m`
   together no name is looked at, so nothing is refused.

**Long paths.** A whole path of 4,096 octets or more is too long for the system,
and GNU always asks by the whole path. This tool asks by the shorter path from the
working directory, so it tests the length itself. Where a slash or a dot comes
after a name, GNU asks with a slash at the end, which is one octet more.

```ken
-- What a name is. The last two are for `-m`: `Unseen` is a name about which nothing
-- matters, and `InLoop` a link that is taken as it stands, or so many names below it.
data Kind = Directory | NoDirectory | Absent | Unseen | InLoop Int

data Found = Exists Kind | Leads Bytes | Refused IOError | Beyond

data Seat = OnTheWay | Below (List Name) | Elsewhere

fn seat (start : List Name) (place : List Name) : Seat =
  match place {
    Nil ↦ OnTheWay;
    Cons name more ↦
      match start {
        Nil ↦ Below place;
        Cons first rest ↦
          match same_name first name {
            True ↦ seat rest more;
            False ↦ Elsewhere
          }
      }
  }

fn same_name (a : Name) (b : Name) : Bool = same_octets (octets_of a) (octets_of b)

proc look (job : Job) (place : List Name) : HostIO APartial Found visits [FS] =
  match job {
    MkJob cap _ start ↦
      match seat start (reverse Name place) {
        OnTheWay ↦ host_pure APartial Found (Exists Directory);
        Elsewhere ↦ host_pure APartial Found Beyond;
        Below names ↦ look_below cap (path_render (MkPath False (segments_of names)))
      }
  }

proc look_below (cap : Cap APartial) (path : Bytes) : HostIO APartial Found visits [FS] =
  host_bind
    APartial
    (Result FileError FileMetadata)
    Found
    (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap path))
    (λdescribed.
      match described {
        Err problem ↦ host_pure APartial Found (refused_or_absent (cause problem));
        Ok metadata ↦
          match metadata_kind metadata {
            FileKind.KSymlink ↦
              host_bind
                APartial
                (Result FileError Bytes)
                Found
                (host_fs APartial (Result FileError Bytes) (read_link APartial cap path))
                (λread.
                  host_pure
                    APartial
                    Found
                    (match read {
                      Err problem ↦ refused_or_absent (cause problem);
                      Ok text ↦ Leads text
                    }));
            FileKind.KDirectory ↦ host_pure APartial Found (Exists Directory);
            FileKind.KFile ↦ host_pure APartial Found (Exists NoDirectory);
            FileKind.KOther ↦ host_pure APartial Found (Exists NoDirectory);
            FileKind.KFifo ↦ host_pure APartial Found (Exists NoDirectory);
            FileKind.KSocket ↦ host_pure APartial Found (Exists NoDirectory);
            FileKind.KBlockDevice ↦ host_pure APartial Found (Exists NoDirectory);
            FileKind.KCharDevice ↦ host_pure APartial Found (Exists NoDirectory)
          }
      })

fn refused_or_absent (reason : IOError) : Found =
  match has_errno 2 reason {
    True ↦ Exists Absent;
    False ↦ Refused reason
  }

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }

fn has_errno (number : Int) (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ False;
    Some errno ↦ eq_int errno number
  }

-- `place` has its innermost name first.
fn is_as_long_as (limit : Int) (place : List Name) : Bool = leq_int limit (length_of place 0)

-- With a slash before each name.
fn length_of (place : List Name) (so_far : Int) : Int =
  match place {
    Nil ↦ so_far;
    Cons name outer ↦
      length_of
        outer
        (add_int so_far (add_int 1 (bytes_length (list_to_bytes (octets_of name)))))
  }

const not_a_directory : IOError = IOError.Other 20

const name_too_long : IOError = IOError.Other 36

const too_many_links : IOError = IOError.Other 40
```

## Following links

`resolve` gives the place that a path leads to, or says why there is none.

- **`-P`** takes the steps one by one. At a link, the steps of its text come
  before those that are left. An absolute text starts at the root again.
- **`-L`** first resolves the path [as `-s` does](#keeping-links), and what comes
  out as `-P` does. So `link/..` is the directory that holds `link`.
- **An empty path** is no file, even with `-m`.

```ken
data Links = Follow | FollowLater | Keep

data Answer = Resolved (List Name) Kind | Fails IOError | CannotTell

proc resolve (job : Job) (links : Links) (path : Bytes) : HostIO APartial Answer visits [FS] =
  match bytes_length path {
    0 ↦ host_pure APartial Answer (Fails IOError.NotFound);
    _ ↦
      match links {
        Follow ↦ follow job (start_of job path) (steps_of path);
        Keep ↦ keep job path;
        FollowLater ↦
          host_bind
            APartial
            Answer
            Answer
            (keep job path)
            (λkept.
              match kept {
                Fails reason ↦ host_pure APartial Answer (Fails reason);
                CannotTell ↦ host_pure APartial Answer CannotTell;
                Resolved place _ ↦
                  follow job (Nil Name) (map Name Step (λname. Enter name) (reverse Name place))
              })
      }
  }

fn start_of (job : Job) (path : Bytes) : List Name =
  match starts_at_root path {
    True ↦ Nil Name;
    False ↦
      match job {
        MkJob _ _ start ↦ reverse Name start
      }
  }

proc follow
      (job : Job) (here : List Name) (steps : List Step)
    : HostIO APartial Answer
    visits [FS] =
  walk job bound bound (MkWay here Directory no_chain) steps
```

What a step needs depends on the name before it:

| Next step | after a file that is no directory | after a missing name |
|---|---|---|
| a name, `.` or `..` | `Not a directory` | `No such file or directory` |
| a slash at the end | `Not a directory` | nothing |

With `-e` a missing name is an error at once. With `-m` nothing about a name is an
error: one that the system refuses to look at is taken as it stands, as GNU does.
The one exception is a refusal of Ken's own, `Capability denied`. That happens if
a directory becomes a link while the tool runs, and it is an error under `-m` too.

```ken
-- Where a walk stands, what is there, and the links that it came through.
data Way = MkWay (List Name) Kind Chain

proc walk
      (job : Job) (rounds : Nat) (links : Nat) (way : Way) (steps : List Step)
    : HostIO APartial Answer
    visits [FS] =
  match way {
    MkWay here kind chain ↦
      match steps {
        Nil ↦ host_pure APartial Answer (Resolved here kind);
        Cons step rest ↦
          match hindrance job here kind step {
            Some reason ↦ host_pure APartial Answer (Fails reason);
            None ↦
              match step {
                Same ↦ walk job rounds links way rest;
                Slash ↦ walk job rounds links way rest;
                Leave ↦ walk job rounds links (MkWay here kind (left_one chain)) rest;
                Up ↦ walk job rounds links (MkWay (above here) (kind_above kind) chain) rest;
                Enter name ↦
                  let place : List Name =
                    Cons Name name here
                  in
                    host_bind
                      APartial
                      Found
                      Answer
                      (look_from job kind place)
                      (λfound.
                        match found {
                          Beyond ↦ host_pure APartial Answer CannotTell;
                          Refused reason ↦ host_pure APartial Answer (Fails reason);
                          Exists what ↦ walk job rounds links (MkWay place what chain) rest;
                          Leads text ↦
                            match meet (any_may_miss job) place rest chain {
                              Endless ↦ host_pure APartial Answer (Fails too_many_links);
                              AsItStands ↦
                                walk job rounds links (MkWay place (InLoop 0) chain) rest;
                              Through longer ↦
                                let
                                  next_way : Way =
                                    MkWay (link_start text here) Directory longer;
                                  next_steps : List Step =
                                    list_append Step (steps_of text) (Cons Step Leave rest)
                                in
                                  match links {
                                    Suc fewer ↦ walk job rounds fewer next_way next_steps;
                                    Zero ↦
                                      match rounds {
                                        Suc fewer ↦ walk job fewer bound next_way next_steps;
                                        Zero ↦ host_pure APartial Answer (Fails too_many_links)
                                      }
                                  }
                            }
                        })
              }
          }
      }
  }

fn hindrance (job : Job) (here : List Name) (kind : Kind) (step : Step) : Option IOError =
  match step {
    Leave ↦ None IOError;
    Enter _ ↦ needs_more kind step;
    Same ↦ hindrance_at_dot job here kind step;
    Up ↦ hindrance_at_dot job here kind step;
    Slash ↦ hindrance_at_dot job here kind step
  }

fn hindrance_at_dot
      (job : Job) (here : List Name) (kind : Kind) (step : Step)
    : Option IOError =
  match any_may_miss job {
    True ↦ None IOError;
    False ↦
      match is_as_long_as 4095 here {
        True ↦ Some IOError name_too_long;
        False ↦ needs_more kind step
      }
  }

fn needs_more (kind : Kind) (step : Step) : Option IOError =
  match kind {
    Directory ↦ None IOError;
    Unseen ↦ None IOError;
    InLoop _ ↦ None IOError;
    NoDirectory ↦
      match step {
        Leave ↦ None IOError;
        Slash ↦ Some IOError not_a_directory;
        Same ↦ Some IOError not_a_directory;
        Up ↦ Some IOError not_a_directory;
        Enter _ ↦ Some IOError not_a_directory
      };
    Absent ↦
      match step {
        Leave ↦ None IOError;
        Slash ↦ None IOError;
        Same ↦ Some IOError IOError.NotFound;
        Up ↦ Some IOError IOError.NotFound;
        Enter _ ↦ Some IOError IOError.NotFound
      }
  }

fn link_start (text : Bytes) (here : List Name) : List Name =
  match starts_at_root text {
    True ↦ Nil Name;
    False ↦ here
  }

fn kind_above (kind : Kind) : Kind =
  match kind {
    Directory ↦ Directory;
    NoDirectory ↦ Directory;
    Absent ↦ Directory;
    Unseen ↦ Directory;
    InLoop below ↦
      match leq_int below 0 {
        True ↦ Directory;
        False ↦ InLoop (sub_int below 1)
      }
  }

-- The system finds nothing below a link in a loop.
proc look_from
      (job : Job) (kind : Kind) (place : List Name)
    : HostIO APartial Found
    visits [FS] =
  match kind {
    InLoop below ↦ host_pure APartial Found (Exists (InLoop (add_int below 1)));
    Directory ↦ look_for job place;
    NoDirectory ↦ look_for job place;
    Absent ↦ look_for job place;
    Unseen ↦ look_for job place
  }

-- `look`, with what `-e` and `-m` make of its answer.
proc look_for (job : Job) (place : List Name) : HostIO APartial Found visits [FS] =
  match job {
    MkJob _ presence _ ↦
      match is_as_long_as 4096 place {
        True ↦ host_pure APartial Found (judged presence (Refused name_too_long));
        False ↦
          host_bind
            APartial
            Found
            Found
            (look job place)
            (λfound. host_pure APartial Found (judged presence found))
      }
  }

fn judged (presence : Presence) (found : Found) : Found =
  match presence {
    LastMayMiss ↦ found;
    AllPresent ↦
      match found {
        Leads _ ↦ found;
        Refused _ ↦ found;
        Beyond ↦ found;
        Exists kind ↦
          match kind {
            Absent ↦ Refused IOError.NotFound;
            Directory ↦ found;
            NoDirectory ↦ found;
            Unseen ↦ found;
            InLoop _ ↦ found
          }
      };
    AnyMayMiss ↦
      match found {
        Leads _ ↦ found;
        Beyond ↦ found;
        Exists _ ↦ Exists Unseen;
        Refused reason ↦
          -- Ken's own refusals have no number.
          match io_error_errno reason {
            None ↦ found;
            Some _ ↦ Exists Unseen
          }
      }
  }

fn any_may_miss (job : Job) : Bool =
  match job {
    MkJob _ presence _ ↦
      match presence {
        LastMayMiss ↦ False;
        AllPresent ↦ False;
        AnyMayMiss ↦ True
      }
  }
```

## Links that lead back to themselves

A walk is endless if it comes to a link while it still goes through the text of
that same link. Then the same happens again and again, as long as the links stay
as they are. A chain of links that does end may have any length, also in GNU.

There are two kinds, and they differ under `-m`:

- **Nothing is left of the link's text,** as in `one -> two` and `two -> one`. This
  is an error, but with `-m` GNU takes one of the links as it stands. From its 21st
  link on, GNU remembers each link with the steps that are left, and it stops at
  the first one that it comes to again. `AsItStands` is that link.
- **Some of the text is left each time,** as in `grow -> grow/x`. GNU never ends
  here, with or without `-m`. The tool reports an error.

To find a loop the tool keeps one link and compares each new one with it. The kept
link is one that the walk is still in. The next link takes its place as soon as
the walk leaves it, and also after 1, 2, 4, 8 links and so on. So at some point a
link of the loop is kept, and the loop is found one turn later. A chain that ends
costs one comparison for each link. Under `-m` a link is also compared with all
that are remembered.

```ken
-- How many links the walk has been through, in how many it is, the kept link, at
-- which count the next one is kept, and what `-m` remembers.
data Chain = MkChain Int Int (Option Mark) Int (List Memory)

-- A link, and how many links the walk was in with it.
data Mark = MkMark (List Name) Int

-- A link, and the steps that were left.
data Memory = MkMemory (List Name) (List Step)

const no_chain : Chain = MkChain 0 0 (None Mark) 1 (Nil Memory)

fn left_one (chain : Chain) : Chain =
  match chain {
    MkChain count depth kept next known ↦
      let still : Option Mark =
        match kept {
          None ↦ None Mark;
          Some mark ↦
            match mark {
              MkMark _ level ↦
                match leq_int depth level {
                  True ↦ None Mark;
                  False ↦ kept
                }
            }
        }
      in
        MkChain count (sub_int depth 1) still next known
  }

data Meeting = Through Chain | AsItStands | Endless

fn meet (any : Bool) (place : List Name) (rest : List Step) (chain : Chain) : Meeting =
  match chain {
    MkChain count depth kept next known ↦
      match kept {
        None ↦ remember any place rest (keep_link place chain);
        Some mark ↦
          match mark {
            MkMark link level ↦
              match same_place link place {
                True ↦
                  match bool_and any (only_leaves (sub_int depth level) rest) {
                    True ↦ remember any place rest chain;
                    False ↦ Endless
                  };
                False ↦
                  match leq_int next count {
                    True ↦ remember any place rest (keep_link place chain);
                    False ↦ remember any place rest chain
                  }
              }
          }
      }
  }

fn keep_link (place : List Name) (chain : Chain) : Chain =
  match chain {
    MkChain count depth _ next known ↦
      MkChain
        count
        depth
        (Some Mark (MkMark place (add_int depth 1)))
        (match leq_int next count {
          True ↦ mul_int next 2;
          False ↦ next
        })
        known
  }

-- Whether nothing is left of the text of a link so many levels up.
fn only_leaves (levels : Int) (rest : List Step) : Bool =
  match rest {
    Nil ↦ True;
    Cons step more ↦
      match step {
        Leave ↦
          match leq_int levels 0 {
            True ↦ True;
            False ↦ only_leaves (sub_int levels 1) more
          };
        Same ↦ False;
        Up ↦ False;
        Slash ↦ False;
        Enter _ ↦ False
      }
  }

fn remember (any : Bool) (place : List Name) (rest : List Step) (chain : Chain) : Meeting =
  match chain {
    MkChain count depth kept next known ↦
      let through : List Memory → Meeting =
        λnow. Through (MkChain (add_int count 1) (add_int depth 1) kept next now)
      in
        match bool_and any (leq_int 20 count) {
          False ↦ through known;
          True ↦
            match is_known place rest known {
              True ↦ AsItStands;
              False ↦ through (Cons Memory (MkMemory place rest) known)
            }
        }
  }

fn is_known (place : List Name) (rest : List Step) (known : List Memory) : Bool =
  match known {
    Nil ↦ False;
    Cons memory more ↦
      match memory {
        MkMemory link left ↦
          match same_place link place {
            False ↦ is_known place rest more;
            True ↦
              match same_segments (texts_of left) (texts_of rest) {
                True ↦ True;
                False ↦ is_known place rest more
              }
          }
      }
  }

-- The innermost names come first, so two places mostly differ at once.
fn same_place (a : List Name) (b : List Name) : Bool = list_eq Name same_name a b

fn texts_of (steps : List Step) : List (List UInt8) =
  match steps {
    Nil ↦ Nil (List UInt8);
    Cons step rest ↦
      match step {
        Leave ↦ texts_of rest;
        Slash ↦ Cons (List UInt8) (Nil UInt8) (texts_of rest);
        Same ↦ Cons (List UInt8) here_segment (texts_of rest);
        Up ↦ Cons (List UInt8) up_segment (texts_of rest);
        Enter name ↦ Cons (List UInt8) (octets_of name) (texts_of rest)
      }
  }

fn same_segments (a : List (List UInt8)) (b : List (List UInt8)) : Bool =
  list_eq (List UInt8) same_octets a b
```

Ken accepts a loop only if something gets smaller, and the length of a chain of
links is not known before. So `walk` counts links down from `bound * bound`.

```ken
const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const bound : Nat = mul sixty_four sixty_four
```

## Keeping links

With `-s` a link stays in the path as a name. But GNU asks the system about each
name, and the system does follow links for its answer. A link in a loop is
therefore an error, and so is `file/x`. A link that leads nowhere counts as a
missing name.

A missing name is only an error if `.` or `..` comes after it, so `missing/x` is
printed. With `-m` too, nothing is asked at all.

The path is kept as a list of frames. Each has a name and says where the system
stands after it. `..` takes the last frame away, and the walk goes on from the one
before.

```ken
data Frame = MkFrame Name Stand

-- A place with what is there, and how many more links the system would follow.
data Stand = Stands (List Name) Kind Nat | Nowhere

proc keep (job : Job) (path : Bytes) : HostIO APartial Answer visits [FS] =
  match any_may_miss job {
    True ↦
      host_pure APartial Answer (Resolved (travel (start_of job path) (steps_of path)) Unseen);
    False ↦
      stroll job (known_frames (reverse Name (start_of job path)) (Nil Frame)) (steps_of path)
  }

-- The working directory and those above it hold no link.
fn known_frames (names : List Name) (frames : List Frame) : List Frame =
  match names {
    Nil ↦ frames;
    Cons name rest ↦
      known_frames
        rest
        (Cons
          Frame
          (MkFrame name (Stands (Cons Name name (names_in frames)) Directory most_links))
          frames)
  }

fn names_in (frames : List Frame) : List Name =
  match frames {
    Nil ↦ Nil Name;
    Cons frame outer ↦
      match frame {
        MkFrame name _ ↦ Cons Name name (names_in outer)
      }
  }

fn last_stand (frames : List Frame) : Stand =
  match frames {
    Nil ↦ Stands (Nil Name) Directory most_links;
    Cons frame _ ↦
      match frame {
        MkFrame _ stand ↦ stand
      }
  }

fn without_last (frames : List Frame) : List Frame =
  match frames {
    Nil ↦ Nil Frame;
    Cons _ outer ↦ outer
  }

proc stroll
      (job : Job) (frames : List Frame) (steps : List Step)
    : HostIO APartial Answer
    visits [FS] =
  match steps {
    Nil ↦ host_pure APartial Answer (Resolved (names_in frames) (kind_at (last_stand frames)));
    Cons step rest ↦
      match step {
        Leave ↦ stroll job frames rest;
        Same ↦
          match hindrance job (names_in frames) (kind_at (last_stand frames)) step {
            Some reason ↦ host_pure APartial Answer (Fails reason);
            None ↦ stroll job frames rest
          };
        Slash ↦
          match hindrance job (names_in frames) (kind_at (last_stand frames)) step {
            Some reason ↦ host_pure APartial Answer (Fails reason);
            None ↦ stroll job frames rest
          };
        Up ↦
          match hindrance job (names_in frames) (kind_at (last_stand frames)) step {
            Some reason ↦ host_pure APartial Answer (Fails reason);
            None ↦ stroll job (without_last frames) rest
          };
        Enter name ↦
          host_bind
            APartial
            (Result Answer Stand)
            Answer
            (stand_after job frames name)
            (λreached.
              match reached {
                Err answer ↦ host_pure APartial Answer answer;
                Ok stand ↦ stroll job (Cons Frame (MkFrame name stand) frames) rest
              })
      }
  }

fn kind_at (stand : Stand) : Kind =
  match stand {
    Nowhere ↦ Absent;
    Stands _ kind _ ↦ kind
  }

-- Where the system stands after one more name.
proc stand_after
      (job : Job) (frames : List Frame) (name : Name)
    : HostIO APartial (Result Answer Stand)
    visits [FS] =
  match is_as_long_as 4096 (Cons Name name (names_in frames)) {
    True ↦ host_pure APartial (Result Answer Stand) (Err Answer Stand (Fails name_too_long));
    False ↦
      match last_stand frames {
        Nowhere ↦ host_pure APartial (Result Answer Stand) (Ok Answer Stand Nowhere);
        Stands here kind links ↦
          host_bind
            APartial
            (Result Answer Stand)
            (Result Answer Stand)
            (arrive job links here kind (Cons Step (Enter name) (Nil Step)))
            (λreached. host_pure APartial (Result Answer Stand) (allowed job reached))
      }
  }

-- With `-e` no name may be missing.
fn allowed (job : Job) (reached : Result Answer Stand) : Result Answer Stand =
  match job {
    MkJob _ presence _ ↦
      match presence {
        LastMayMiss ↦ reached;
        AnyMayMiss ↦ reached;
        AllPresent ↦
          match reached {
            Err _ ↦ reached;
            Ok stand ↦
              match stand {
                Stands _ _ _ ↦ reached;
                Nowhere ↦ Err Answer Stand (Fails IOError.NotFound)
              }
          }
      }
  }
```

`arrive` follows links as the system does. It differs from `walk` in three points:

- The system gives up after 40 links.
- A missing name ends the way, also if only a slash comes after it.
- A `.` or `..` in the text of a link needs the right to search the directory
  before it. The tool asks for that with `directory/.`.

```ken
const most_links : Nat = mul four (Suc (Suc (mul four (Suc (Suc Zero)))))

proc arrive
      (job : Job) (links : Nat) (here : List Name) (kind : Kind) (steps : List Step)
    : HostIO APartial (Result Answer Stand)
    visits [FS] =
  match steps {
    Nil ↦ host_pure APartial (Result Answer Stand) (Ok Answer Stand (Stands here kind links));
    Cons step rest ↦
      match needs_more kind step {
        Some reason ↦ halted (Fails reason);
        None ↦
          match step {
            Leave ↦ arrive job links here kind rest;
            Slash ↦ arrive job links here kind rest;
            Same ↦
              host_bind
                APartial
                Found
                (Result Answer Stand)
                (search job here)
                (λfound.
                  match found {
                    Exists _ ↦ arrive job links here kind rest;
                    Leads _ ↦ halted (Fails not_a_directory);
                    Beyond ↦ halted CannotTell;
                    Refused reason ↦ halted (Fails reason)
                  });
            Up ↦
              host_bind
                APartial
                Found
                (Result Answer Stand)
                (search job here)
                (λfound.
                  match found {
                    Exists _ ↦ arrive job links (above here) Directory rest;
                    Leads _ ↦ halted (Fails not_a_directory);
                    Beyond ↦ halted CannotTell;
                    Refused reason ↦ halted (Fails reason)
                  });
            Enter name ↦
              host_bind
                APartial
                Found
                (Result Answer Stand)
                (look job (Cons Name name here))
                (λfound.
                  match found {
                    Beyond ↦ halted CannotTell;
                    Refused reason ↦ halted (Fails reason);
                    Exists what ↦
                      match what {
                        Absent ↦
                          host_pure APartial (Result Answer Stand) (Ok Answer Stand Nowhere);
                        Directory ↦ arrive job links (Cons Name name here) what rest;
                        NoDirectory ↦ arrive job links (Cons Name name here) what rest;
                        Unseen ↦ arrive job links (Cons Name name here) what rest;
                        InLoop _ ↦ arrive job links (Cons Name name here) what rest
                      };
                    Leads text ↦
                      match links {
                        Zero ↦ halted (Fails too_many_links);
                        Suc fewer ↦
                          arrive
                            job
                            fewer
                            (link_start text here)
                            Directory
                            (list_append Step (steps_of text) rest)
                      }
                  })
          }
      }
  }

fn halted (answer : Answer) : HostIO APartial (Result Answer Stand) =
  host_pure APartial (Result Answer Stand) (Err Answer Stand answer)

-- Whether the directory may be searched. Above the working directory the tool
-- cannot ask, and takes it that it may.
proc search (job : Job) (place : List Name) : HostIO APartial Found visits [FS] =
  match job {
    MkJob cap _ start ↦
      match seat start (reverse Name place) {
        OnTheWay ↦ host_pure APartial Found (Exists Directory);
        Elsewhere ↦ host_pure APartial Found Beyond;
        Below names ↦
          look_below cap (bytes_concat (path_render (MkPath False (segments_of names))) b"/.")
      }
  }
```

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

fn steps_in (segments : List (List UInt8)) : List Step = map (List UInt8) Step step_of segments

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
            (same_names_equal f t is_same));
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

theorem names_lead
      (names : List Name) (shared : List Name)
    : Equal
        (List Name)
        (travel shared (steps_in (segments_of names)))
        (reverse_onto Name names shared) =
  match names {
    Nil ↦ Refl;
    Cons name rest ↦
      trans
        (List Name)
        (travel (moved shared (step_of (octets_of name))) (steps_in (segments_of rest)))
        (travel (Cons Name name shared) (steps_in (segments_of rest)))
        (reverse_onto Name rest (Cons Name name shared))
        (cong
          Step
          (List Name)
          (step_of (octets_of name))
          (Enter name)
          (λstep. travel (moved shared step) (steps_in (segments_of rest)))
          (step_of_name name))
        (names_lead rest (Cons Name name shared))
  }

theorem step_of_name (name : Name) : Equal Step (step_of (octets_of name)) (Enter name) =
  match name {
    MkName octets is_proper ↦ step_by_test octets (proper octets) Refl is_proper
  }

theorem step_by_test
      (octets : List UInt8) (good : Bool)
    : (tested : Equal Bool (proper octets) good)
      → (is_good : Equal Bool good True)
      → Equal Step
        (step_by octets good tested)
        (Enter (MkName octets (trans Bool (proper octets) good True tested is_good))) =
  match good {
    True ↦ λtested. λis_good. Refl;
    False ↦ λtested. λis_good. absurd is_good
  }

theorem same_names_equal (a : Name) (b : Name) : IsTrue (same_name a b) → Equal Name a b =
  match a {
    MkName a_octets a_proper ↦
      match b {
        MkName b_octets b_proper ↦
          λis_same.
            J
              (λoctets _.
                (is_proper : IsTrue (proper octets))
                  → Equal Name
                  (MkName a_octets a_proper)
                  (MkName octets is_proper))
              (λis_proper. Refl)
              ((DecEq_instance_List UInt8 DecEq_instance_UInt8).sound a_octets b_octets is_same)
              b_proper
      }
  }
```

The text of a relative path is taken apart into the segments that went into it,
because each of them is valid.

```ken
theorem rendered_steps
      (segments : List (List UInt8))
      (is_valid : Eq Bool (path_valid (MkPath False segments)) True)
      (here : List Name)
    : Equal
        (List Name)
        (travel here (steps_of (path_render (MkPath False segments))))
        (travel here (steps_in segments)) =
  trans
    (List Name)
    (travel here (steps_of (path_render (MkPath False segments))))
    (travel here (steps_in (segments_in (path_parse (path_render (MkPath False segments))))))
    (travel here (steps_in segments))
    (last_slash_stays
      (steps_in (segments_in (path_parse (path_render (MkPath False segments)))))
      (bytes_to_list (path_render (MkPath False segments)))
      here)
    (cong
      Path
      (List Name)
      (path_parse (path_render (MkPath False segments)))
      (MkPath False segments)
      (λpath. travel here (steps_in (segments_in path)))
      (path_parse_render_valid (MkPath False segments) is_valid))

theorem last_slash_stays
      (steps : List Step) (octets : List UInt8) (here : List Name)
    : Equal
        (List Name)
        (travel here (list_append Step steps (slash_at_end octets)))
        (travel here steps) =
  match steps {
    Nil ↦ slash_stays octets here;
    Cons step rest ↦ last_slash_stays rest octets (moved here step)
  }

theorem slash_stays
      (octets : List UInt8) (here : List Name)
    : Equal (List Name) (travel here (slash_at_end octets)) here =
  match octets {
    Nil ↦ Refl;
    Cons octet rest ↦ slash_stays_after octet rest here (slash_stays rest here)
  }

theorem slash_stays_after
      (octet : UInt8) (rest : List UInt8) (here : List Name)
    : Equal (List Name) (travel here (slash_at_end rest)) here
      → Equal (List Name) (travel here (slash_at_end (Cons UInt8 octet rest))) here =
  match rest {
    Nil ↦ λ_. slash_if_stays (path_byte_is_slash octet) here;
    Cons _ _ ↦ λlater. later
  }

theorem slash_if_stays
      (found : Bool) (here : List Name)
    : Equal (List Name) (travel here (slash_if found)) here =
  match found {
    True ↦ Refl;
    False ↦ Refl
  }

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
    Nil ↦ names_are_valid False to;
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
        (names_are_valid False (Cons Name t to_rest))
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

- **The tool does not build natively.** `ken native-build` stopped after 201 s, on a
  loaded machine and with a compiler that was not optimized, with `a carried
  recursive hypothesis is an eliminated value, not a callable, so it takes no
  arguments, but the call provides 1`. Before that it had refused a constructor that
  was given to `map` without its argument. `λname. Enter name` in its place is
  accepted.
- **The checking dominates.** A run took 5 s of processor time with an optimized
  `ken`, nearly all of it before `main` starts. A path costs about 0.01 s, and a
  chain of 300 links 3 s.
- **A walk that takes `..` for each name from the text** is in
  `Capability.Filesystem.Path.Posix` as `path_normalize`, for a whole path only.
  This tool needs the same step by step, between looks at the file system, so it has
  its own `travel`. The parsing, the rendering and their laws come from the catalog.
- **Long names are slow to parse.** `path_parse` puts each octet at the end of the
  name so far, so its cost grows with the square of a name's length.
