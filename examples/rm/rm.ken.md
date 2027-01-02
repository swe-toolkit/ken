# `rm`: remove files and directory trees

`rm [OPTION]... FILE...` removes each FILE, as GNU `rm` 9.7 does with
`LC_ALL=C`. It writes the same stdout and stderr, exits with the same status,
and leaves the same files behind. Run it with filesystem write access, from the
directory the operands are relative to:

```sh
ken run examples/rm/rm.ken.md -- [OPTION]... FILE...
```

- **`-r`, `-R`, `--recursive`** remove a directory with everything in it.
- **`-d`, `--dir`** removes an empty directory.
- **`-f`, `--force`** says nothing about a FILE that is not there, and accepts a
  command line without a FILE.
- **`-v`, `--verbose`** names each thing it removed.
- **`--help`, `--version`** print this tool's text and exit.

**A symbolic link is never followed.** `rm` removes the link and leaves alone
what it leads to, both for a FILE and for an entry inside a tree.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [Operands](#operands)
4. [Removing an entry](#removing-an-entry)
5. [Reading a directory](#reading-a-directory)
6. [Messages](#messages)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU](#divergences-from-gnu)
9. [Authoring findings](#authoring-findings)

## The program

The operands are removed in order, and one that fails does not stop the later
ones. A refused option ends the run before anything is removed.

The tool may remove what its user may, wherever that is. But it is not declared
with `FollowWithinScope`: the host then refuses every path that goes through a
link. For a tool that removes trees that is a guard. Where a link on the way to
a FILE is to be followed, [Operands](#operands) finds the place without links
first.

```ken
program capabilities FS FullAccess "/", RootExecution Allow

import Capability.Filesystem.Authority
  (FS, file_metadata, remove_directory, remove_file, withDirectory)

import Capability.Filesystem.Path.Posix (Path, MkPath, path_parse, path_render)

import Capability.Filesystem.Path.Resolve
  (AllPresent, Answer, CannotTell, Fails, Follow, Name, Resolved, job_in, resolve, whole_text)

import Capability.Filesystem.TreeWalk (entry_metadata, is_same_file, one_last_slash)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    Letters,
    LongText,
    MkDescribed,
    OwnText,
    Plain,
    Refusal,
    RefusalWith,
    TwoDashes,
    ValueMayFollow,
    ValueRule,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described,
    shape_of)

import Capability.Process.Report
  (Report, complain, finish, finish_early, no_report, put_text, stop)

import Capability.System.ErrorText (errno_text, io_error_text, resource_error_text)

import Capability.System.IO
  (DirectoryExceeded,
    DirectoryListed,
    DirectoryListing,
    DirectoryUnreadable,
    readDirectoryEntries)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError)

import Core.Classes.LawfulClasses (bool_and, bool_or, bytes_deceq_eq)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (map, reverse)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env working ↦
          match read_options (first_operand_ends env) argv {
            Err ending ↦ end_early cap argv ending;
            Ok settings ↦
              match settings {
                MkSettings options operands ↦
                  match reverse Bytes operands {
                    Nil ↦
                      match forced options {
                        True ↦ host_pure FullAccess ExitCode ExitCode.Success;
                        False ↦ finish_early FullAccess b"rm" (misuse b"rm" b"missing operand")
                      };
                    Cons first rest ↦
                      host_bind
                        FullAccess
                        Status
                        ExitCode
                        (remove_operands
                          cap
                          working
                          options
                          bound
                          (Cons Bytes first rest)
                          (MkStatus False no_report))
                        (λstatus.
                          match status {
                            MkStatus _ report ↦ finish FullAccess b"rm" report
                          })
                  }
              }
          }
      }
  }

-- Whether something in the directory that is being removed stays, and the messages and `-v`
-- lines of the run.
data Status = MkStatus Bool Report

proc remove_operands
      (cap : Cap FullAccess)
      (working : Bytes)
      (options : Options)
      (limit : Nat)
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
        (remove_operand cap working options limit operand status)
        (λnext. remove_operands cap working options limit rest next)
  }
```

## Options

GNU reads options anywhere among the operands, until `--`; every argument after
`--` is an operand. With `POSIXLY_CORRECT` in the environment, even empty, the
first operand ends the options too: `rm d -r` then keeps the directory `d`, and
looks for a file `-r`. A `--` after that operand is an operand itself. Letters
may share a cluster (`-rf`). A lone dash and an empty argument are operands. The
first refused option in argument order is the one named.

`Capability.Process.Options` does this, and makes the text of `--help` from
`options`. They stand in the order in which GNU lists the names if a start fits
several, and every name that GNU knows is there. So a start never means
something here that it does not mean to GNU.

An option that GNU does not know either is often a file whose name starts with a
dash. GNU then says how to remove it. It looks at every argument that starts
with a dash and has something after it, `--` and the arguments after it
included, and names the first one that is there:

    rm: invalid option -- 'x'
    Try 'rm ./-x' to remove the file '-x'.
    Try 'rm --help' for more information.

```ken
-- -r or -R, -f, -d and -v.
data Options = MkOptions Bool Bool Bool Bool

fn recursive (options : Options) : Bool =
  match options {
    MkOptions yes _ _ _ ↦ yes
  }

fn forced (options : Options) : Bool =
  match options {
    MkOptions _ yes _ _ ↦ yes
  }

fn empty_too (options : Options) : Bool =
  match options {
    MkOptions _ _ yes _ ↦ yes
  }

fn verbose (options : Options) : Bool =
  match options {
    MkOptions _ _ _ yes ↦ yes
  }

-- The tool's own name for each option. `Unsupported` holds what the message shows.
data Meaning =
  Recurses
  | Forces
  | TakesEmpty
  | Tells
  | Unsupported Bytes
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'f'
      Proved
      b"--force"
      Valueless
      b"say nothing of a FILE that is not there"
      Forces)
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'i' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-i")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'I' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-I")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--interactive" (Nil Bytes))
        (ValueMayFollow b"")
        b"--interactive")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--one-file-system" (Nil Bytes))
        Valueless
        b"--one-file-system")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--no-preserve-root" (Nil Bytes))
        Valueless
        b"--no-preserve-root")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--preserve-root" (Nil Bytes))
        (ValueMayFollow b"")
        b"--preserve-root")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"---presume-input-tty" (Nil Bytes))
        Valueless
        b"---presume-input-tty")
    (Cons
      (Described Meaning)
      (MkDescribed
        Meaning
        (Cons UInt8 (letter 'r' Proved) (Cons UInt8 (letter 'R' Proved) (Nil UInt8)))
        (Cons Bytes b"--recursive" (Nil Bytes))
        Valueless
        (Cons Bytes b"remove directories with everything in them" (Nil Bytes))
        Recurses)
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'd'
        Proved
        b"--dir"
        Valueless
        b"remove empty directories"
        TakesEmpty)
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'v'
        Proved
        b"--verbose"
        Valueless
        b"print each thing that is removed"
        Tells)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: rm [OPTION]... FILE...\n"
    (Cons Bytes b"Remove each FILE. A link is removed itself, and never followed.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes)))))

-- The operands come newest first.
data Settings = MkSettings Options (List Bytes)

fn read_options (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  read_described
    Meaning
    Settings
    b"rm"
    options
    posix
    after_argument
    (MkSettings (MkOptions False False False False) (Nil Bytes))
    argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match seen {
    MkSettings (MkOptions r f d v) operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Settings (MkSettings (MkOptions r f d v) (Cons Bytes operand operands));
        ChosenOption meaning _ ↦
          match meaning {
            Recurses ↦ Ok Ending Settings (MkSettings (MkOptions True f d v) operands);
            Forces ↦ Ok Ending Settings (MkSettings (MkOptions r True d v) operands);
            TakesEmpty ↦ Ok Ending Settings (MkSettings (MkOptions r f True v) operands);
            Tells ↦ Ok Ending Settings (MkSettings (MkOptions r f d True) operands);
            Unsupported shown ↦
              Err Ending Settings (Refusal (around b"unsupported option '" shown b"'"));
            PrintsHelp ↦ Err Ending Settings (OwnText help_text);
            PrintsVersion ↦ Err Ending Settings (OwnText b"rm (Ken examples)\n")
          }
      }
  }
```

The advice stands between the problem and the `Try` line, which the reader has put
behind it. A refusal without that line is about an option that GNU knows, and gets no
advice.

```ken
proc end_early
      (cap : Cap FullAccess) (argv : List Bytes) (ending : Ending)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match ending {
    OwnText _ ↦ finish_early FullAccess b"rm" ending;
    RefusalWith _ _ ↦ finish_early FullAccess b"rm" ending;
    Refusal text ↦
      match before_try_line text {
        None ↦ finish_early FullAccess b"rm" ending;
        Some problem ↦
          host_bind
            FullAccess
            Bytes
            ExitCode
            (hint cap argv)
            (λadvice.
              stop FullAccess b"rm" (bytes_concat problem (bytes_concat advice try_line)))
      }
  }

const try_line : Bytes =
  match misuse b"rm" b"" {
    Refusal text ↦ text;
    RefusalWith _ text ↦ text;
    OwnText text ↦ text
  }

fn before_try_line (text : Bytes) : Option Bytes =
  let problem_length : Int =
    sub_int (bytes_length text) (bytes_length try_line)
  in
    match bytes_slice text problem_length (bytes_length try_line) {
      None ↦ None Bytes;
      Some last ↦
        match bytes_deceq_eq last try_line {
          True ↦ bytes_slice text 0 problem_length;
          False ↦ None Bytes
        }
    }

-- The advice with the newline before it, or nothing.
proc hint (cap : Cap FullAccess) (args : List Bytes) : HostIO FullAccess Bytes visits [FS] =
  match args {
    Nil ↦ host_pure FullAccess Bytes b"";
    Cons argument rest ↦
      match shape_of argument {
        Plain ↦ hint cap rest;
        TwoDashes ↦ hint_file cap argument rest;
        LongText _ ↦ hint_file cap argument rest;
        Letters _ ↦ hint_file cap argument rest
      }
  }

proc hint_file
      (cap : Cap FullAccess) (argument : Bytes) (rest : List Bytes)
    : HostIO FullAccess Bytes
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError FileMetadata)
    Bytes
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap argument))
    (λfound.
      match found {
        Err _ ↦ hint cap rest;
        Ok _ ↦
          host_pure
            FullAccess
            Bytes
            (bytes_concat
              (around b"\nTry 'rm ./" (shell_escape_bytes argument) b"' to remove the file ")
              (bytes_concat (shell_escape_always_bytes argument) b"."))
      })
```

## Operands

`path_parse` splits an operand into its components. The host is given the
components joined again, without trailing slashes, and the messages name the
operand as it was written, with trailing slashes written as one: `rm -rv d//`
prints `removed 'd/a'` and `removed directory 'd/'`.

**Some operands are answered here, and never reach a removal:**

- **An empty operand** is reported as missing. The host takes an empty path for
  the working directory, so it must not be asked.
- **The root,** also by another name for the same directory. With `-r`:

      rm: it is dangerous to operate recursively on '//' (same as '/')
      rm: use --no-preserve-root to override this failsafe

  This tool has no such option, so there is no way around it.
- **An operand that ends in `.` or `..`** is a directory that GNU does not
  remove, and `-r` says so:

      rm: refusing to remove '.' or '..' directory: skipping 'd/..'

**A link on the way to an operand is followed**, as in `ld/a`, but only once and
before anything is removed. `find` asks for the entry by the operand's own path. The
host refuses that if the path goes through a link. Then `resolve` finds the folder's
path without links, and all that follows uses that one. If somebody puts a link into
it later, the host refuses the path, and nothing behind the link is removed.

**A trailing slash asks for a directory.** The host is asked about the entry
without the slash, so a link is seen as a link, and anything but a directory is
reported as `Not a directory`. For a link that is so even under `-f`: it may lead
to a directory that GNU would empty, and the tool does not hide that it did not.

```ken
proc remove_operand
      (cap : Cap FullAccess)
      (working : Bytes)
      (options : Options)
      (limit : Nat)
      (operand : Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  let label : Bytes =
    one_last_slash operand
  in
    match path_parse operand {
      MkPath absolute segments ↦
        match segments {
          Nil ↦
            match absolute {
              False ↦ fail options label IOError.NotFound status;
              True ↦ keep_root options label status
            };
          Cons _ _ ↦
            match ending segments {
              Ordinary ↦
                host_bind
                  FullAccess
                  Found
                  Status
                  (find cap working (recursive options) absolute segments)
                  (λfound.
                    match found {
                      Nowhere reason ↦ fail options label reason status;
                      IsRoot ↦ refuse_root label status;
                      At path ↦
                        remove_entry
                          cap
                          options
                          limit
                          limit
                          limit
                          (ends_in_slash (bytes_to_list operand))
                          path
                          label
                          status
                    });
              Dot ↦ keep_dots cap working options False absolute segments label status;
              DotDot ↦ keep_dots cap working options True absolute segments label status
            }
        }
    }

-- An operand of slashes alone.
proc keep_root
      (options : Options) (label : Bytes) (status : Status)
    : HostIO FullAccess Status
    visits [Console] =
  match recursive options {
    True ↦ refuse_root label status;
    False ↦
      match empty_too options {
        True ↦ fail options label IOError.NotEmpty status;
        False ↦ fail options label IOError.IsDirectory status
      }
  }

-- Where an operand is, by a path without links but for its last name. `keep` says whether
-- the root is to be told from other directories.
data Found = At Bytes | IsRoot | Nowhere IOError

proc find
      (cap : Cap FullAccess)
      (working : Bytes)
      (keep : Bool)
      (absolute : Bool)
      (segments : List (List UInt8))
    : HostIO FullAccess Found
    visits [FS] =
  let path : Bytes =
    path_render (MkPath absolute segments)
  in
    host_bind
      FullAccess
      (Result IOError FileMetadata)
      Found
      (entry_metadata FullAccess cap path)
      (λseen.
        match seen {
          Ok metadata ↦ unless_root cap keep path metadata;
          Err reason ↦
            match is_barred reason {
              False ↦ host_pure FullAccess Found (Nowhere reason);
              True ↦
                host_bind
                  FullAccess
                  Answer
                  Found
                  (resolve
                    FullAccess
                    (job_in FullAccess cap AllPresent working)
                    Follow
                    (path_render (MkPath absolute (all_but_last segments))))
                  (λanswer.
                    match answer {
                      Fails problem ↦ host_pure FullAccess Found (Nowhere problem);
                      CannotTell ↦ host_pure FullAccess Found (Nowhere reason);
                      Resolved place _ ↦
                        find_in
                          cap
                          keep
                          (below (whole_text (reverse Name place)) (last_name segments))
                    })
            }
        })

proc find_in
      (cap : Cap FullAccess) (keep : Bool) (path : Bytes)
    : HostIO FullAccess Found
    visits [FS] =
  host_bind
    FullAccess
    (Result IOError FileMetadata)
    Found
    (entry_metadata FullAccess cap path)
    (λseen.
      match seen {
        Err reason ↦ host_pure FullAccess Found (Nowhere reason);
        Ok metadata ↦ unless_root cap keep path metadata
      })

-- Only `-r` keeps the root by its device and inode, as in GNU.
proc unless_root
      (cap : Cap FullAccess) (keep : Bool) (path : Bytes) (metadata : FileMetadata)
    : HostIO FullAccess Found
    visits [FS] =
  match keep {
    False ↦ host_pure FullAccess Found (At path);
    True ↦
      host_bind
        FullAccess
        (Result IOError FileMetadata)
        Found
        (entry_metadata FullAccess cap b"/")
        (λroot.
          host_pure
            FullAccess
            Found
            (match root {
              Err reason ↦ Nowhere reason;
              Ok top ↦
                match is_same_file top metadata {
                  True ↦ IsRoot;
                  False ↦ At path
                }
            }))
  }

fn below (folder : Bytes) (name : Bytes) : Bytes =
  match folder {
    b"/" ↦ bytes_concat folder name;
    _ ↦ bytes_concat folder (bytes_concat b"/" name)
  }

fn last_name (segments : List (List UInt8)) : Bytes =
  match segments {
    Nil ↦ b"";
    Cons segment rest ↦
      match rest {
        Nil ↦ list_to_bytes segment;
        Cons _ _ ↦ last_name rest
      }
  }

data LastName = Ordinary | Dot | DotDot

fn ending (segments : List (List UInt8)) : LastName =
  match segments {
    Nil ↦ Ordinary;
    Cons segment rest ↦
      match rest {
        Nil ↦ segment_ending segment;
        Cons _ _ ↦ ending rest
      }
  }

fn segment_ending (segment : List UInt8) : LastName =
  match list_to_bytes segment {
    b"." ↦ Dot;
    b".." ↦ DotDot;
    _ ↦ Ordinary
  }

fn all_but_last (segments : List (List UInt8)) : List (List UInt8) =
  match segments {
    Nil ↦ Nil (List UInt8);
    Cons segment rest ↦
      match rest {
        Nil ↦ Nil (List UInt8);
        Cons _ _ ↦ Cons (List UInt8) segment (all_but_last rest)
      }
  }

fn ends_in_slash (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons octet rest ↦
      match rest {
        Nil ↦ eq_int (uint8_to_int octet) 47;
        Cons _ _ ↦ ends_in_slash rest
      }
  }
```

Without `-r`, GNU reports the state of the directory that `.` or `..` names.
`-d` removes only empty directories, so it reports `Directory not empty` where
there is something in it, and refuses otherwise, also if it may not be read. A
`..` always has something in it: the directory it was reached from.

```ken
proc keep_dots
      (cap : Cap FullAccess)
      (working : Bytes)
      (options : Options)
      (parent : Bool)
      (absolute : Bool)
      (segments : List (List UInt8))
      (label : Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  host_bind
    FullAccess
    Found
    Status
    (find cap working False absolute segments)
    (λfound.
      match found {
        Nowhere reason ↦ fail options label reason status;
        IsRoot ↦ refuse_dots label status;
        At path ↦
          match recursive options {
            True ↦ refuse_dots label status;
            False ↦
              match empty_too options {
                False ↦ fail options label IOError.IsDirectory status;
                True ↦
                  match parent {
                    True ↦ fail options label IOError.NotEmpty status;
                    False ↦ keep_directory cap options path label status
                  }
              }
          }
      })

proc keep_directory
      (cap : Cap FullAccess)
      (options : Options)
      (path : Bytes)
      (label : Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  host_bind
    FullAccess
    Listing
    Status
    (list_directory cap path)
    (λlisting.
      match listing {
        Unread _ ↦ refuse_dots label status;
        Names names ↦
          match names {
            Nil ↦ refuse_dots label status;
            Cons _ _ ↦ fail options label IOError.NotEmpty status
          }
      })
```

## Removing an entry

`remove_entry` serves an operand and an entry of a tree alike. `path` goes to the
host and `label` into the messages.

**Three things keep the walk inside the tree:**

- `file_metadata` describes a link itself, so a link is never taken for a
  directory, and goes to `remove_file`, which removes the link.
- The host opens no link as a directory, and refuses a path that goes through
  one. If a directory becomes a link after it was looked at, the run does not go
  in, and the link stays.
- `remove_directory` is called without its recursive form, so nothing is removed
  that this walk has not looked at.

A directory goes after its contents. If something in it stays, the directory
stays too, and GNU says nothing more about it. An unreadable directory may still
be empty, so its removal is tried, and the report is the reason it could not be
read.

Another program may remove the same tree at the same time. A directory that has
gone when it is opened counts as an empty one, as it does when it is read. Its
removal then says that it is not there, and `-f` keeps quiet about that, as about
every entry that is not there. So two `rm -rf` of one tree both succeed. `-f`
never decides by the open: a directory that is there and may not be read is
reported, unless its removal succeeds.

The walk is a recursion on a count of levels: 4096 times 4098 of them, or
16,785,408. A deeper directory that is not empty would be reported with `File
name too long`, and the exit code would be 1. No real run gets there. Under `ken
run` a level took 0.27 seconds of processor time in a tree of 100 levels, and
0.72 seconds in one of 800, since a longer path takes longer to resolve. Even at
0.27 seconds, the bound is 52 days away. Memory runs out before that: each level
takes about a tenth of a megabyte.

The host resolves a path one component at a time, so the length of a path sets
no limit of its own. A `Nat` is unary, and the interpreter builds a constant
again at each use. So `main` builds `bound` once and hands it down as `limit`,
and `rounds` counts how often `levels` starts again from it.

```ken
const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const bound : Nat = mul sixty_four sixty_four

proc remove_entry
      (cap : Cap FullAccess)
      (options : Options)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (slash : Bool)
      (path : Bytes)
      (label : Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result IOError Kind)
    Status
    (look cap path)
    (λfound.
      match found {
        Err reason ↦ fail options label reason status;
        Ok kind ↦
          match kind {
            Directory ↦ remove_tree cap options limit rounds levels slash path label status;
            Leaf ↦
              match slash {
                True ↦ fail options label IOError.NotDirectory status;
                False ↦ remove_leaf cap options path label status
              };
            Link ↦
              match slash {
                True ↦ report label (io_error_text IOError.NotDirectory) status;
                False ↦ remove_leaf cap options path label status
              }
          }
      })

proc remove_leaf
      (cap : Cap FullAccess)
      (options : Options)
      (path : Bytes)
      (label : Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  removal
    options
    b"removed "
    label
    (remove_file FullAccess cap path)
    (λreason. fail options label reason status)
    status

-- What the entry itself is.
proc look
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess (Result IOError Kind)
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError FileMetadata)
    (Result IOError Kind)
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (λfound.
      host_pure
        FullAccess
        (Result IOError Kind)
        (match found {
          Err problem ↦ Err IOError Kind (cause problem);
          Ok metadata ↦ Ok IOError Kind (entry_kind (metadata_kind metadata))
        }))

-- What the walk needs to know of an entry.
data Kind = Directory | Link | Leaf

fn entry_kind (kind : FileKind) : Kind =
  match kind {
    FileKind.KDirectory ↦ Directory;
    FileKind.KSymlink ↦ Link;
    FileKind.KFile ↦ Leaf;
    FileKind.KOther ↦ Leaf;
    FileKind.KFifo ↦ Leaf;
    FileKind.KSocket ↦ Leaf;
    FileKind.KBlockDevice ↦ Leaf;
    FileKind.KCharDevice ↦ Leaf
  }

proc remove_tree
      (cap : Cap FullAccess)
      (options : Options)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (slash : Bool)
      (path : Bytes)
      (label : Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  match bool_or (recursive options) (empty_too options) {
    False ↦ fail options label IOError.IsDirectory status;
    True ↦
      host_bind
        FullAccess
        Listing
        Status
        (list_directory cap path)
        (λlisting.
          match listing {
            Unread reason ↦
              remove_emptied
                cap
                options
                path
                label
                (λanswer. fail_unread options label reason answer status)
                status;
            Names names ↦
              match names {
                Nil ↦
                  remove_emptied
                    cap
                    options
                    path
                    label
                    (λreason. fail options label reason status)
                    status;
                Cons _ _ ↦
                  match recursive options {
                    False ↦ fail options label IOError.NotEmpty status;
                    True ↦
                      match levels {
                        Suc fewer ↦
                          remove_full
                            cap
                            options
                            limit
                            rounds
                            fewer
                            path
                            label
                            (child_prefix slash label)
                            names
                            status;
                        Zero ↦
                          match rounds {
                            Zero ↦ report label name_too_long status;
                            Suc left ↦
                              remove_full
                                cap
                                options
                                limit
                                left
                                limit
                                path
                                label
                                (child_prefix slash label)
                                names
                                status
                          }
                      }
                  }
              }
          })
  }

-- `reason` is why the directory could not be read, and `answer` why it could
-- not be removed then. Only `answer` says that it is not there any more.
proc fail_unread
      (options : Options) (label : Bytes) (reason : Bytes) (answer : IOError) (status : Status)
    : HostIO FullAccess Status
    visits [Console] =
  match finding answer {
    Missing ↦ fail options label answer status;
    NoDirectory ↦
      match forced options {
        True ↦ host_pure FullAccess Status status;
        False ↦ report label reason status
      };
    Barred ↦ report label reason status;
    Unsaid ↦ report label reason status
  }

proc remove_emptied
      (cap : Cap FullAccess)
      (options : Options)
      (path : Bytes)
      (label : Bytes)
      (failed : IOError → HostIO FullAccess Status)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  removal
    options
    b"removed directory "
    label
    (remove_directory FullAccess cap False path)
    failed
    status

-- The entries first. Their own status says whether one of them stayed.
proc remove_full
      (cap : Cap FullAccess)
      (options : Options)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (path : Bytes)
      (label : Bytes)
      (prefix : Bytes)
      (names : List Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  match status {
    MkStatus before earlier ↦
      host_bind
        FullAccess
        Status
        Status
        (remove_entries
          cap
          options
          limit
          rounds
          levels
          (bytes_concat path b"/")
          prefix
          names
          (MkStatus False earlier))
        (λinside.
          match inside {
            MkStatus stayed now ↦
              match stayed {
                True ↦ host_pure FullAccess Status inside;
                False ↦
                  remove_emptied
                    cap
                    options
                    path
                    label
                    (λreason. fail options label reason (MkStatus before now))
                    (MkStatus before now)
              }
          })
  }

proc remove_entries
      (cap : Cap FullAccess)
      (options : Options)
      (limit : Nat)
      (rounds : Nat)
      (levels : Nat)
      (path_prefix : Bytes)
      (label_prefix : Bytes)
      (names : List Bytes)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  match names {
    Nil ↦ host_pure FullAccess Status status;
    Cons name rest ↦
      host_bind
        FullAccess
        Status
        Status
        (remove_entry
          cap
          options
          limit
          rounds
          levels
          False
          (bytes_concat path_prefix name)
          (bytes_concat label_prefix name)
          status)
        (λnext.
          remove_entries cap options limit rounds levels path_prefix label_prefix rest next)
  }

fn child_prefix (slash : Bool) (label : Bytes) : Bytes =
  match slash {
    True ↦ label;
    False ↦ bytes_concat label b"/"
  }
```

## Reading a directory

`readDirectoryEntries` reads the directory to its end and returns every entry
but `.` and `..`. The directory is closed before the first entry is removed: the
walk holds one directory open at a time, and a removal cannot disturb the
reading. The names keep the host's order, which is the order in which GNU
removes the entries.

A failed close loses nothing. The names therefore return through
`ResourceBodyErr`: `withDirectory` keeps a body's error beside a release error,
but drops a body's value.

The bound is 2^24 reads, or 16,777,216. A larger directory would be reported
with `File too large`, and the exit code would be 1. Under `ken run` a read takes
about a tenth of a second, whether it holds 117 names of 255 octets or 1,024
short ones, so the bound is 19 days away. Memory runs out before that: a name
takes about a kilobyte.

```ken
data Listing = Names (List Bytes) | Unread Bytes

const batch_doublings : Nat = mul four (Suc (Suc four))

proc list_directory
      (cap : Cap FullAccess) (path : Bytes)
    : HostIO FullAccess Listing
    visits [FS] =
  host_bind
    FullAccess
    (Result FileError (ResourceBracketResult Listing Listing))
    Listing
    (withDirectory FullAccess Listing Listing cap path read_names)
    (λopened.
      host_pure
        FullAccess
        Listing
        (match opened {
          Err problem ↦ unopened (cause problem);
          Ok bracket ↦
            match bracket {
              ResourceBracketOk listing ↦ listing;
              ResourceBracketBodyError listing ↦ listing;
              ResourceBracketReleaseError problem ↦ Unread (resource_error_text problem);
              ResourceBracketBodyAndReleaseError listing _ ↦ listing
            }
        }))

-- Where there is no directory any more, there are no names. An entry that has
-- become a link is `Barred`.
fn unopened (reason : IOError) : Listing =
  match finding reason {
    Missing ↦ Names (Nil Bytes);
    NoDirectory ↦ Names (Nil Bytes);
    Barred ↦ Names (Nil Bytes);
    Unsaid ↦ Unread (io_error_text reason)
  }

proc read_names
      (dir : DirectoryHandle)
    : HostIO FullAccess (ResourceBodyResult Listing Listing)
    visits [FS] =
  host_bind
    FullAccess
    DirectoryListing
    (ResourceBodyResult Listing Listing)
    (readDirectoryEntries FullAccess dir batch_doublings)
    (λread.
      listed
        (match read {
          DirectoryListed entries ↦ Names (map DirEntry Bytes entry_name entries);
          DirectoryUnreadable _ problem ↦ Unread (resource_error_text problem);
          DirectoryExceeded _ ↦ Unread file_too_large
        }))

fn listed (listing : Listing) : HostIO FullAccess (ResourceBodyResult Listing Listing) =
  host_pure
    FullAccess
    (ResourceBodyResult Listing Listing)
    (ResourceBodyErr Listing Listing listing)

fn entry_name (entry : DirEntry) : Bytes =
  match entry {
    DirEntry.MkDirEntry name _ ↦ name
  }
```

## Messages

A failure names the entry and the C library's reason, on stderr. `-v` lines go
to stdout. Both quote a name as a shell word, always in quotes, with
`shell_escape_always_bytes`:

    rm: cannot remove 'e': Is a directory
    removed "it's"

`-f` keeps quiet about an entry that is not there: the reasons `No such file or
directory` and `Not a directory`. Every other failure is still reported.

```ken
-- Runs one removal. A success is announced under -v.
proc removal
      (options : Options)
      (done : Bytes)
      (label : Bytes)
      (operation : FS FullAccess (Result FileError Unit))
      (failed : IOError → HostIO FullAccess Status)
      (status : Status)
    : HostIO FullAccess Status
    visits [FS, Console] =
  host_bind
    FullAccess
    (Result FileError Unit)
    Status
    (host_fs FullAccess (Result FileError Unit) operation)
    (λremoved.
      match removed {
        Err problem ↦ failed (cause problem);
        Ok _ ↦
          match verbose options {
            False ↦ host_pure FullAccess Status status;
            True ↦ announce (around done (shell_escape_always_bytes label) b"\n") status
          }
      })

proc announce (line : Bytes) (status : Status) : HostIO FullAccess Status visits [Console] =
  match status {
    MkStatus stayed report ↦
      host_bind
        FullAccess
        Report
        Status
        (put_text FullAccess line report)
        (λlater. host_pure FullAccess Status (MkStatus stayed later))
  }

proc fail
      (options : Options) (label : Bytes) (reason : IOError) (status : Status)
    : HostIO FullAccess Status
    visits [Console] =
  match bool_and (forced options) (is_absence reason) {
    True ↦ host_pure FullAccess Status status;
    False ↦ report label (io_error_text reason) status
  }

fn is_absence (reason : IOError) : Bool =
  match finding reason {
    Missing ↦ True;
    NoDirectory ↦ True;
    Barred ↦ False;
    Unsaid ↦ False
  }

fn is_barred (reason : IOError) : Bool =
  match finding reason {
    Barred ↦ True;
    Missing ↦ False;
    NoDirectory ↦ False;
    Unsaid ↦ False
  }

-- What a reason says of the entry: that there is none, that it is no directory,
-- that the host does not go there, or nothing.
data Finding = Missing | NoDirectory | Barred | Unsaid

fn finding (reason : IOError) : Finding =
  match reason {
    IOError.NotFound ↦ Missing;
    IOError.NotDirectory ↦ NoDirectory;
    IOError.CapabilityDenied ↦ Barred;
    IOError.PermissionDenied ↦ Unsaid;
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

proc report
      (label : Bytes) (reason : Bytes) (status : Status)
    : HostIO FullAccess Status
    visits [Console] =
  stays
    (bytes_concat (around b"cannot remove " (shell_escape_always_bytes label) b": ") reason)
    status

proc refuse_root (label : Bytes) (status : Status) : HostIO FullAccess Status visits [Console] =
  stays
    (bytes_concat
      (around
        b"it is dangerous to operate recursively on "
        (shell_escape_always_bytes label)
        (match label {
          b"/" ↦ b"";
          _ ↦ b" (same as '/')"
        }))
      b"\nrm: use --no-preserve-root to override this failsafe")
    status

proc refuse_dots (label : Bytes) (status : Status) : HostIO FullAccess Status visits [Console] =
  stays
    (bytes_concat
      b"refusing to remove '.' or '..' directory: skipping "
      (shell_escape_always_bytes label))
    status

-- Something stays, and the message says what.
proc stays (message : Bytes) (status : Status) : HostIO FullAccess Status visits [Console] =
  match status {
    MkStatus _ report ↦
      host_bind
        FullAccess
        Report
        Status
        (complain FullAccess b"rm" message report)
        (λlater. host_pure FullAccess Status (MkStatus True later))
  }

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }
```

```ken
const name_too_long : Bytes = errno_text 36

const file_too_large : Bytes = errno_text 27
```

## Exit codes

- **0:** Every FILE was removed, or `-f` had nothing to say about it.
- **1:** Something stays that should have been removed, and stderr says which;
  the rest was still removed. Or an option was refused, or there was no FILE,
  and stderr says so with GNU's `Try` line. Or a `-v` line could not be written,
  and stderr ends with `rm: write error: REASON`.

GNU gives the reason for a failed write only if it is still known at the end.
A message on stderr after the last lost line makes GNU forget it, and the line
is then `rm: write error`.

`Capability.Process.Report` gives the code.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. Each has a test row, and each
refusal is reported under `-f` too.

- **A link with a slash after it.** `rm -r ld/` prints `Not a directory` and
  removes nothing. GNU prints the same, but first empties the directory that
  `ld` leads to. The tool prints this for every link with a slash. GNU gives
  another reason without `-r` if the link leads to a directory, and says nothing
  under `-f` in most cases.
- **No question.** At a terminal GNU asks before it removes a write-protected
  file. The tool never asks. It removes the file, as GNU does when standard
  input is not a terminal, and for root.
- **Other options.** `-i`, `-I`, `--interactive`, `--one-file-system`,
  `--preserve-root` and `--no-preserve-root` are refused by name.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** `ken` ignores SIGPIPE. So the tool removes
  every FILE and exits with 1, and says nothing about the pipe. That signal ends
  GNU at its next message or when enough `-v` lines have been written, and the
  later files stay.
- **A closed standard output** takes every `-v` line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.

## Authoring findings

- **The empty path is the working directory.** The host reads it so, where POSIX
  has it name nothing. A tool that removes trees must therefore catch both an
  empty operand and any path that its own rewriting could make empty.
- **A `Nat` constant costs its size at each use.** The interpreter builds a unary
  number of 65536 in 1.7 s of a debug build, and does it again wherever the
  constant is named. In a loop over directories that is most of the time.
