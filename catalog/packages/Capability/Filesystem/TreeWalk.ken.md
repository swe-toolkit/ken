# A walk through a tree of files

`Capability.Filesystem.TreeWalk` visits an entry and all that is below it, the
contents of a folder before the folder. The caller says which links are
followed, which folders are entered, and what is done with an entry.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A tool with an option `-R` has two jobs: to find every entry, and to do
something with it. The first job is the same for all such tools, and it has
traps. A link can lead to a folder that the walk is in, so that it never ends. A
folder may not let itself be read, and an entry may not let itself be looked at.
A walk that leaves out such an entry without a word looks like one that has done
its work.

Here the walk is a procedure of its own. It meets each entry in one of five
ways, and hands every one of them to the caller.

## Definition

**Which links are followed** is one of the three choices that POSIX gives as
`-P`, `-H` and `-L`. The operand is the name that the walk begins with.

**What becomes of a folder** is for the caller to say, given its metadata: the
walk goes in, or takes it like a file, or keeps out and reports it as barred.

```ken
import Capability.Filesystem.Authority (FS, file_metadata, withDirectory)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.System.ErrorText (io_error_errno, resource_io_error)

import Capability.System.IO
  (Again,
    DirectoryExceeded,
    DirectoryListed,
    DirectoryListing,
    DirectoryUnreadable,
    Done,
    Turn,
    loop_doublings,
    readDirectoryEntries,
    repeat_turns)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBracketResult,
    ResourceNoValue,
    ResourceReleased,
    ResourceUnreleased,
    resourceMetadata,
    resource_as_error,
    resource_bracket_end,
    withResource)

import Core.Classes.LawfulClasses (bool_and)

import Core.Logic.Transport (cong)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind)

pub data Follows = NoLinks | OperandLinks | AllLinks

pub data Entering = GoIn | TakeAsEntry | KeepOut

export NoLinks, OperandLinks, AllLinks, GoIn, TakeAsEntry, KeepOut
```

What the caller gets for each entry begins with its name, as the walk came to
it.

- `Met name metadata`: an entry, or a folder after its contents. The metadata is
  that of the target if the walk follows the link, and was read before the walk
  went in.
- `MetLeadingNowhere name metadata`: a link that the walk would follow, but
  nothing is there. The metadata is that of the link.
- `NotSeen name kind cause`: the walk could not look at the entry. `kind` is
  what the folder says that it is, and `None` for the operand.
- `NotRead name cause`: a folder that could not be read, or not to its end. The
  walk has visited nothing in it, and there is no `Met` for it.
- `NotEntered name`: a folder that the caller keeps out of.

```ken
pub data Meeting =
  Met Bytes FileMetadata
  | MetLeadingNowhere Bytes FileMetadata
  | NotSeen Bytes (Option FileKind) IOError
  | NotRead Bytes IOError
  | NotEntered Bytes

export Met, MetLeadingNowhere, NotSeen, NotRead, NotEntered
```

### The walk

`s` is what the caller keeps from one entry to the next. The walk holds a list
of what is left to do and takes one step at a time, so it needs no deep
recursion for a deep tree. A folder is read to its end and closed before
anything in it is visited, so the walk holds one folder open at most.

**The number of steps is bounded** by `loop_doublings`, 2 to the power 63. At a
million steps a second that is 292,000 years. If the bound is reached all the
same, the walk answers `Unfinished`, and the caller has to say that it failed.

```ken
pub data Walked s = Finished s | Unfinished s

export Finished, Unfinished

pub proc walk_tree
      (a : Auth)
      (s : Type)
      (cap : Cap a)
      (follows : Follows)
      (entering : FileMetadata → Entering)
      (visit : Meeting → s → HostIO a s)
      (operand : Bytes)
      (state : s)
    : HostIO a (Walked s)
    visits [FS] =
  host_bind
    a
    (Turn (Progress s) s)
    (Walked s)
    (repeat_turns
      a
      (Progress s)
      s
      (walk_step a s cap follows entering visit)
      loop_doublings
      (MkProgress
        s
        (Cons Task (Look operand (None FileKind) (Nil FileMetadata)) (Nil Task))
        state))
    (λturn. host_pure a (Walked s) (walk_end s turn))

-- What is left to do: to look at an entry, to go on with a folder, or to visit a folder
-- whose contents are done. The list has the folders above, with what they are.
data Task =
  Look Bytes (Option FileKind) (List FileMetadata)
  | Contents Bytes (List DirEntry) (List FileMetadata)
  | Leave Bytes FileMetadata

data Progress s = MkProgress (List Task) s

fn walk_end (s : Type) (turn : Turn (Progress s) s) : Walked s =
  match turn {
    Done state ↦ Finished s state;
    Again progress ↦
      match progress {
        MkProgress _ state ↦ Unfinished s state
      }
  }

proc walk_step
      (a : Auth)
      (s : Type)
      (cap : Cap a)
      (follows : Follows)
      (entering : FileMetadata → Entering)
      (visit : Meeting → s → HostIO a s)
      (progress : Progress s)
    : HostIO a (Turn (Progress s) s)
    visits [FS] =
  match progress {
    MkProgress tasks state ↦
      match tasks {
        Nil ↦ host_pure a (Turn (Progress s) s) (Done (Progress s) s state);
        Cons task rest ↦
          match task {
            Contents folder entries above ↦
              host_pure
                a
                (Turn (Progress s) s)
                (go_on s (next_entry folder entries above rest) state);
            Leave name metadata ↦ visited a s visit (Met name metadata) rest state;
            Look name kind above ↦
              host_bind
                a
                Sight
                (Turn (Progress s) s)
                (look a cap (is_followed follows kind) name)
                (λsight.
                  match sight {
                    Unseen cause ↦ visited a s visit (NotSeen name kind cause) rest state;
                    Nowhere metadata ↦
                      visited a s visit (MetLeadingNowhere name metadata) rest state;
                    Seen metadata ↦
                      match what_next (entering metadata) above metadata {
                        TakeAsEntry ↦ visited a s visit (Met name metadata) rest state;
                        KeepOut ↦ visited a s visit (NotEntered name) rest state;
                        GoIn ↦
                          host_bind
                            a
                            (Result IOError (List DirEntry))
                            (Turn (Progress s) s)
                            (read_folder a cap name)
                            (λread.
                              match read {
                                Err cause ↦ visited a s visit (NotRead name cause) rest state;
                                Ok entries ↦
                                  host_pure
                                    a
                                    (Turn (Progress s) s)
                                    (go_on
                                      s
                                      (into_folder name metadata entries above rest)
                                      state)
                              })
                      }
                  })
          }
      }
  }

fn go_on (s : Type) (tasks : List Task) (state : s) : Turn (Progress s) s =
  Again (Progress s) s (MkProgress s tasks state)

fn visited
      (a : Auth)
      (s : Type)
      (visit : Meeting → s → HostIO a s)
      (meeting : Meeting)
      (rest : List Task)
      (state : s)
    : HostIO a (Turn (Progress s) s) =
  host_bind
    a
    s
    (Turn (Progress s) s)
    (visit meeting state)
    (λlater. host_pure a (Turn (Progress s) s) (go_on s rest later))

fn into_folder
      (name : Bytes)
      (metadata : FileMetadata)
      (entries : List DirEntry)
      (above : List FileMetadata)
      (rest : List Task)
    : List Task =
  Cons Task (Contents name entries (Cons FileMetadata metadata above))
  (Cons Task (Leave name metadata)
  rest)

fn next_entry
      (folder : Bytes) (entries : List DirEntry) (above : List FileMetadata) (rest : List Task)
    : List Task =
  match entries {
    Nil ↦ rest;
    Cons entry more ↦
      match entry {
        DirEntry.MkDirEntry name kind ↦
          Cons Task (Look (name_inside folder name) (Some FileKind kind) above)
          (Cons Task (Contents folder more above)
          rest)
      }
  }
```

**A folder that the walk is in is not entered again.** Such a folder is met
below itself through a link, as `d/up` is for a link `up` to `.` in `d`. The
walk takes it like a file. Folders are compared by device and inode number.

```ken
pub fn what_next
      (wanted : Entering) (above : List FileMetadata) (metadata : FileMetadata)
    : Entering =
  next_if_folder (is_folder metadata) wanted above metadata

fn next_if_folder
      (folder : Bool) (wanted : Entering) (above : List FileMetadata) (metadata : FileMetadata)
    : Entering =
  match folder {
    False ↦ TakeAsEntry;
    True ↦
      match wanted {
        TakeAsEntry ↦ TakeAsEntry;
        KeepOut ↦ KeepOut;
        GoIn ↦ next_if_above (is_one_of above metadata)
      }
  }

fn next_if_above (above : Bool) : Entering =
  match above {
    True ↦ TakeAsEntry;
    False ↦ GoIn
  }

pub fn is_folder (metadata : FileMetadata) : Bool =
  match metadata_kind metadata {
    FileKind.KDirectory ↦ True;
    FileKind.KFile ↦ False;
    FileKind.KSymlink ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

pub fn is_link (metadata : FileMetadata) : Bool =
  match metadata_kind metadata {
    FileKind.KSymlink ↦ True;
    FileKind.KDirectory ↦ False;
    FileKind.KFile ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

pub fn is_one_of (known : List FileMetadata) (metadata : FileMetadata) : Bool =
  match known {
    Nil ↦ False;
    Cons first rest ↦
      match is_same_file first metadata {
        True ↦ True;
        False ↦ is_one_of rest metadata
      }
  }

-- Two files are the same if they have one inode number on one device. A host that gives no
-- inode number has told of two files.

pub fn is_same_file (one : FileMetadata) (other : FileMetadata) : Bool =
  bool_and
    (eq_int (metadata_device_major one) (metadata_device_major other))
    (bool_and
      (eq_int (metadata_device_minor one) (metadata_device_minor other))
      (is_same_number (metadata_inode one) (metadata_inode other)))

fn is_same_number (one : Option Int) (other : Option Int) : Bool =
  match one {
    None ↦ False;
    Some number ↦
      match other {
        None ↦ False;
        Some another ↦ eq_int number another
      }
  }

fn is_followed (follows : Follows) (kind : Option FileKind) : Bool =
  match follows {
    NoLinks ↦ False;
    AllLinks ↦ True;
    OperandLinks ↦
      match kind {
        None ↦ True;
        Some _ ↦ False
      }
  }
```

### Looking and reading

`entry_metadata` describes the entry itself, and `target_metadata` what a link
leads to. The host takes an empty path for the working directory. No file has
that name, so both answer `NotFound` for it. With a policy that denies links,
`target_metadata` answers with the host's refusal.

```ken
pub proc entry_metadata
      (a : Auth) (cap : Cap a) (name : Bytes)
    : HostIO a (Result IOError FileMetadata)
    visits [FS] =
  match name {
    b"" ↦ host_pure a (Result IOError FileMetadata) (Err IOError FileMetadata IOError.NotFound);
    _ ↦
      host_bind
        a
        (Result FileError FileMetadata)
        (Result IOError FileMetadata)
        (host_fs a (Result FileError FileMetadata) (file_metadata a cap name))
        (λfound.
          host_pure
            a
            (Result IOError FileMetadata)
            (match found {
              Ok metadata ↦ Ok IOError FileMetadata metadata;
              Err problem ↦ Err IOError FileMetadata (file_error_cause problem)
            }))
  }

-- Opening for metadata needs no right to the file.

pub proc target_metadata
      (a : Auth) (cap : Cap a) (name : Bytes)
    : HostIO a (Result IOError FileMetadata)
    visits [FS] =
  let answer : Type =
    Result IOError FileMetadata
  in
    match name {
      b"" ↦ host_pure a answer (Err IOError FileMetadata IOError.NotFound);
      _ ↦
        host_bind
          a
          (Result FileError (ResourceBracketResult answer answer))
          answer
          (withResource
            a
            answer
            answer
            cap
            name
            ResourceOpenMode.ResourceMetadata
            (λfile.
              resource_as_error
                a
                answer
                (host_bind
                  a
                  (Result ResourceError FileMetadata)
                  answer
                  (resourceMetadata a file)
                  (λfound. host_pure a answer (known_or_cause found)))))
          (λopened. host_pure a answer (after_bracket FileMetadata opened))
    }

fn known_or_cause (found : Result ResourceError FileMetadata) : Result IOError FileMetadata =
  match found {
    Ok metadata ↦ Ok IOError FileMetadata metadata;
    Err problem ↦ Err IOError FileMetadata (resource_error_cause problem)
  }

-- What the body of a bracket has found counts also if the file could not be closed.
fn after_bracket
      (r : Type)
      (opened : Result FileError (ResourceBracketResult (Result IOError r) (Result IOError r)))
    : Result IOError r =
  match opened {
    Err problem ↦ Err IOError r (file_error_cause problem);
    Ok bracket ↦
      match resource_bracket_end (Result IOError r) bracket {
        ResourceReleased value ↦ value;
        ResourceUnreleased value _ ↦ value;
        ResourceNoValue problem ↦ Err IOError r (resource_error_cause problem)
      }
  }

pub fn file_error_cause (problem : FileError) : IOError =
  match problem {
    MkFileError _ _ cause ↦ cause
  }

-- An error of the table of open files has no number of the system. `EIO` stands for it.
fn resource_error_cause (problem : ResourceError) : IOError =
  match resource_io_error problem {
    Some cause ↦ cause;
    None ↦ IOError.Other 5
  }

data Sight = Seen FileMetadata | Nowhere FileMetadata | Unseen IOError

proc look
      (a : Auth) (cap : Cap a) (followed : Bool) (name : Bytes)
    : HostIO a Sight
    visits [FS] =
  host_bind
    a
    (Result IOError FileMetadata)
    Sight
    (entry_metadata a cap name)
    (λfound.
      match found {
        Err cause ↦ host_pure a Sight (Unseen cause);
        Ok metadata ↦
          match bool_and followed (is_link metadata) {
            False ↦ host_pure a Sight (Seen metadata);
            True ↦
              host_bind
                a
                (Result IOError FileMetadata)
                Sight
                (target_metadata a cap name)
                (λled. host_pure a Sight (sight_through metadata led))
          }
      })

fn sight_through (link : FileMetadata) (led : Result IOError FileMetadata) : Sight =
  match led {
    Ok target ↦ Seen target;
    Err cause ↦
      match is_missing cause {
        True ↦ Nowhere link;
        False ↦ Unseen cause
      }
  }

fn is_missing (cause : IOError) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some number ↦ eq_int number 2
  }

-- The bound is out of reach. If it is reached all the same, the folder is too large.
proc read_folder
      (a : Auth) (cap : Cap a) (name : Bytes)
    : HostIO a (Result IOError (List DirEntry))
    visits [FS] =
  let answer : Type =
    Result IOError (List DirEntry)
  in
    host_bind
      a
      (Result FileError (ResourceBracketResult answer answer))
      answer
      (withDirectory
        a
        answer
        answer
        cap
        name
        (λfolder.
          resource_as_error
            a
            answer
            (host_bind
              a
              DirectoryListing
              answer
              (readDirectoryEntries a folder loop_doublings)
              (λlisting. host_pure a answer (whole_listing listing)))))
      (λopened. host_pure a answer (after_bracket (List DirEntry) opened))

pub fn whole_listing (listing : DirectoryListing) : Result IOError (List DirEntry) =
  match listing {
    DirectoryListed entries ↦ Ok IOError (List DirEntry) entries;
    DirectoryUnreadable _ problem ↦ Err IOError (List DirEntry) (resource_error_cause problem);
    DirectoryExceeded _ ↦ Err IOError (List DirEntry) (IOError.Other 27)
  }

-- The name of an entry of a folder. `d/` and `d` both give `d/a`.

pub fn name_inside (folder : Bytes) (name : Bytes) : Bytes =
  match ends_in_slash (bytes_to_list folder) {
    True ↦ bytes_concat folder name;
    False ↦ bytes_concat folder (bytes_concat b"/" name)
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

## Using it

A caller gives the walk a function for the meetings. This one counts the
entries, goes into every folder and follows no link. It says what it could not
read, and what it has counted is then not the whole tree.

```ken example
import Capability.Console.Text (write)

import Capability.Process.Report (Report, complain, no_report)

data Counted = MkCounted Int Report

proc count_one (meeting : Meeting) (counted : Counted) : HostIO AFull Counted visits [Console] =
  match counted {
    MkCounted number report ↦
      match meeting {
        Met _ _ ↦ host_pure AFull Counted (MkCounted (add_int number 1) report);
        MetLeadingNowhere _ _ ↦ host_pure AFull Counted (MkCounted (add_int number 1) report);
        NotSeen name _ _ ↦ not_counted number name report;
        NotRead name _ ↦ not_counted number name report;
        NotEntered name ↦ not_counted number name report
      }
  }

proc not_counted
      (number : Int) (name : Bytes) (report : Report)
    : HostIO AFull Counted
    visits [Console] =
  host_bind
    AFull
    Report
    Counted
    (complain AFull b"count" (bytes_concat b"cannot count " name) report)
    (λlater. host_pure AFull Counted (MkCounted number later))

proc count_tree
      (cap : Cap AFull) (operand : Bytes)
    : HostIO AFull (Walked Counted)
    visits [FS, Console] =
  walk_tree AFull Counted cap NoLinks (λ_. GoIn) count_one operand (MkCounted 0 no_report)
```

## Laws & proofs

**The walk does not go into a folder that it is in.** Whatever the caller wants,
a folder that is the same as one above it is not entered. So no chain of links
keeps the walk going round.

```ken
pub proof not_into_one_above for what_next
      (wanted : Entering) (above : List FileMetadata) (metadata : FileMetadata)
    : Equal Bool (is_one_of above metadata) True
      → Equal Bool (goes_in (what_next wanted above metadata)) False =
  λis_above. stays_out (is_folder metadata) wanted above metadata is_above

pub fn goes_in (next : Entering) : Bool =
  match next {
    GoIn ↦ True;
    TakeAsEntry ↦ False;
    KeepOut ↦ False
  }

theorem stays_out
      (folder : Bool) (wanted : Entering) (above : List FileMetadata) (metadata : FileMetadata)
    : Equal Bool (is_one_of above metadata) True
      → Equal Bool (goes_in (next_if_folder folder wanted above metadata)) False =
  match folder {
    False ↦ λ_. Proved;
    True ↦
      match wanted {
        TakeAsEntry ↦ λ_. Proved;
        KeepOut ↦ λ_. Proved;
        GoIn ↦
          λis_above.
            cong
              Bool
              Bool
              (is_one_of above metadata)
              True
              (λknown. goes_in (next_if_above known))
              is_above
      }
  }
```

**A folder that was read in part does not pass for a whole one.** If
`whole_listing` answers with entries, the host has reported the end, and these
are all the entries that it gave.

```ken
pub proof only_to_the_end for whole_listing
      (listing : DirectoryListing) (entries : List DirEntry)
    : Equal
        (Result IOError (List DirEntry))
        (whole_listing listing)
        (Ok IOError (List DirEntry) entries)
      → Equal DirectoryListing listing (DirectoryListed entries) =
  match listing {
    DirectoryListed listed ↦
      λsame. cong (List DirEntry) DirectoryListing listed entries DirectoryListed same;
    DirectoryUnreadable _ _ ↦ λimpossible. absurd impossible;
    DirectoryExceeded _ ↦ λimpossible. absurd impossible
  }
```

## Design notes

**The contents come before the folder.** A tool that gives a folder away or
removes it has to be done with the contents first. A tool that opens closed
folders from the top down, as `chmod -R u+rx` does, needs the other order, and
this walk does not serve it.

**Failures are meetings, not results.** The walk goes on after an entry that it
cannot look at. Only the caller knows the message for it, and whether the exit
code changes.

**Names go from the working directory.** The host resolves the name of each
entry anew. If another process replaces a folder above it by a link, the walk
goes through that link. The host never leaves the working directory. A walk that
holds each folder open and goes from there would close the gap, and the host
does not offer it.

**The order is that of the host.** Sorting would need all names in memory in
another form, and GNU's tools do not sort either.

## References

- [File
  hierarchy](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/V3_chap01.html):
  The Open Group, POSIX.1-2024; what the utilities with `-H`, `-L` and `-P`
  follow.
- [Tree traversal](https://en.wikipedia.org/wiki/Tree_traversal#Post-order,_LRN)
  on Wikipedia: the order in which a folder comes after its contents.
- [`Capability.System.IO`](../System/IO.ken.md) reads a folder to its end, and
  has the bounded loop.

## Trust & derivation

All declarations are transparent checked terms over the operations of
[`Capability.Filesystem.Authority`](Authority.ken.md) and
[`Capability.System.Resource`](../System/Resource.ken.md). The walk visits `FS`,
and what the caller's function visits comes to that. The package adds no
postulate and no primitive, so its `trusted_base()` delta is empty. The consumer
is [`Capability.Filesystem.OwnerChange`](OwnerChange.ken.md).
