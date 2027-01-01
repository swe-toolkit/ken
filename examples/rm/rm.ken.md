# `rm`: remove files and directory trees

`rm [-r] [-R] [-f] [-d] [-v] [--] FILE...` removes each FILE, as GNU `rm` 9.7
does with `LC_ALL=C`. It writes the same stdout and stderr, exits with the
same status, and leaves the same files behind. Run it with filesystem write
access, from the directory the operands are relative to:

```sh
ken run examples/rm/rm.ken.md -- [-r] [-R] [-f] [-d] [-v] [--] FILE...
```

- **`-r`, `-R`** remove a directory with everything in it.
- **`-d`** removes an empty directory.
- **`-f`** says nothing about a FILE that is not there, and accepts a command
  line without a FILE.
- **`-v`** names each thing it removed.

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

import Capability.Console.Text (write)

import Capability.Filesystem.Authority
  (FS, file_metadata, remove_directory, remove_file, withDirectory)

import Capability.Filesystem.Path.Posix (Path, MkPath, path_parse, path_render)

import Capability.Filesystem.Path.Resolve
  (AllPresent, Answer, CannotTell, Fails, Follow, Name, Resolved, job_in, resolve, whole_text)

import Capability.Filesystem.TreeWalk (entry_metadata, is_same_file, one_last_slash)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    errno_text,
    io_error_text,
    resource_io_error,
    write_error_text)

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

import Core.Classes.LawfulClasses (bool_and, bool_or)

import Data.Collections.Derived (map, reverse)

import Data.Filesystem.Metadata (metadata_kind)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Sums.Combinators (is_some)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env working ↦
          match parse
            (is_some Bytes (environment_value b"POSIXLY_CORRECT" env))
            (MkOptions False False False False)
            argv {
            Refused problem ↦
              host_bind
                FullAccess
                Bytes
                ExitCode
                (hint cap argv)
                (λadvice. refuse problem advice);
            Parsed options operands ↦
              match operands {
                Nil ↦
                  match forced options {
                    True ↦ host_pure FullAccess ExitCode ExitCode.Success;
                    False ↦ refuse (t "missing operand") b""
                  };
                Cons _ _ ↦
                  host_bind
                    FullAccess
                    Status
                    ExitCode
                    (remove_operands
                      cap
                      working
                      options
                      bound
                      operands
                      (MkStatus False NoneLost))
                    (λstatus. finish status)
              }
          }
      }
  }

-- Whether something could not be removed, and what became of the `-v` lines.
data Status = MkStatus Bool LostOutput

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
may share a cluster (`-rf`). A lone dash and an empty argument are operands. Any
other option letter, and any long option, ends the run with GNU's message and
its `Try` line. The first refused option in argument order is the one named.

A refused option is often a file whose name starts with a dash. GNU then says
how to remove it. It looks at every argument that starts with a dash and has
something after it, `--` and the arguments after it included, and names the
first one that is there:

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

-- The options so far, or the first letter that is none.
data Letters = Flags Options | BadLetter UInt8

fn letters (options : Options) (cluster : List UInt8) : Letters =
  match cluster {
    Nil ↦ Flags options;
    Cons letter more ↦
      match options {
        MkOptions r f d v ↦
          match uint8_to_int letter {
            114 ↦ letters (MkOptions True f d v) more;
            82 ↦ letters (MkOptions True f d v) more;
            102 ↦ letters (MkOptions r True d v) more;
            100 ↦ letters (MkOptions r f True v) more;
            118 ↦ letters (MkOptions r f d True) more;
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

-- The advice for a refused option, or nothing.
proc hint (cap : Cap FullAccess) (args : List Bytes) : HostIO FullAccess Bytes visits [FS] =
  match args {
    Nil ↦ host_pure FullAccess Bytes b"";
    Cons argument rest ↦
      match argument_kind argument {
        Operand ↦ hint cap rest;
        EndOfOptions ↦ hint_file cap argument rest;
        LongOption ↦ hint_file cap argument rest;
        ShortOptions _ ↦ hint_file cap argument rest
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
              (around b"Try 'rm ./" (shell_escape_bytes argument) b"' to remove the file ")
              (bytes_concat (shell_escape_always_bytes argument) b".\n"))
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
              Plain ↦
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

data Ending = Plain | Dot | DotDot

fn ending (segments : List (List UInt8)) : Ending =
  match segments {
    Nil ↦ Plain;
    Cons segment rest ↦
      match rest {
        Nil ↦ segment_ending segment;
        Cons _ _ ↦ ending rest
      }
  }

fn segment_ending (segment : List UInt8) : Ending =
  match list_to_bytes segment {
    b"." ↦ Dot;
    b".." ↦ DotDot;
    _ ↦ Plain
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
        Nil ↦ is_byte octet (47 : Int);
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
    MkStatus before output ↦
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
          (MkStatus False output))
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
              ResourceBracketReleaseError problem ↦ Unread (resource_reason problem);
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
          DirectoryUnreadable _ problem ↦ Unread (resource_reason problem);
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
  host_bind
    FullAccess
    (Result IOError Unit)
    Status
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout line))
    (λwritten.
      host_pure
        FullAccess
        Status
        (match status {
          MkStatus stayed output ↦ MkStatus stayed (after_write written output)
        }))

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
  complain
    (bytes_concat (around b"cannot remove " (shell_escape_always_bytes label) b": ") reason)
    status

proc refuse_root (label : Bytes) (status : Status) : HostIO FullAccess Status visits [Console] =
  complain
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
  complain
    (bytes_concat
      b"refusing to remove '.' or '..' directory: skipping "
      (shell_escape_always_bytes label))
    status

proc complain (message : Bytes) (status : Status) : HostIO FullAccess Status visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Status
    (host_console
      FullAccess
      (Result IOError Unit)
      (write ConsoleStream.Stderr (around b"rm: " message b"\n")))
    (λ_.
      match status {
        MkStatus _ output ↦ host_pure FullAccess Status (MkStatus True (after_message output))
      })

fn cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ reason ↦ reason
  }
```

A `ResourceError` that is no host error prints `Unrecognized error`.

```ken
fn resource_reason (problem : ResourceError) : Bytes =
  match resource_io_error problem {
    Some reason ↦ io_error_text reason;
    None ↦ b"Unrecognized error"
  }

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

```ken
proc finish (status : Status) : HostIO FullAccess ExitCode visits [Console] =
  match status {
    MkStatus stayed output ↦
      match write_error_text output {
        Some problem ↦ say (around b"rm: " problem b"\n");
        None ↦
          host_pure
            FullAccess
            ExitCode
            (match stayed {
              True ↦ ExitCode.Failure 1;
              False ↦ ExitCode.Success
            })
      }
  }

proc refuse (problem : Bytes) (advice : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  say
    (bytes_concat
      (around b"rm: " problem b"\n")
      (bytes_concat advice b"Try 'rm --help' for more information.\n"))

-- Writes `message` to stderr and exits with 1. A failure to write it is not
-- reported.
proc say (message : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stderr message))
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 1))

fn around (before : Bytes) (text : Bytes) (after : Bytes) : Bytes =
  bytes_concat before (bytes_concat text after)

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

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
- **Other options.** `-i`, `-I` and every long option, `--help` included, are
  refused in the words GNU has for an option that it does not know.
- **A pipe whose reader has gone.** `ken` ignores SIGPIPE. So the tool removes
  every FILE, reports `write error: Broken pipe` and exits 1, as GNU does where
  that signal is ignored. Where it is not, it ends GNU at its next message or when
  enough `-v` lines have been written, and the later files stay.
- **A closed standard output** takes every `-v` line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.

## Authoring findings

- **The empty path is the working directory.** The host reads it so, where POSIX
  has it name nothing. A tool that removes trees must therefore catch both an
  empty operand and any path that its own rewriting could make empty.
- **A `Nat` constant costs its size at each use.** The interpreter builds a unary
  number of 65536 in 1.7 s of a debug build, and does it again wherever the
  constant is named. In a loop over directories that is most of the time.
