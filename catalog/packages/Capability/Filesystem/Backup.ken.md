# The name of a backup

`Capability.Filesystem.Backup` chooses the name that an old file gets when a new
one takes its place, as `cp --backup` and `install --backup` do.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

A backup is there to save a text, so its name must not cost another one. A number
that is taken already would do that, and so would a suffix with a slash, which
could lead into another directory. The user can choose the kind of backup and the
suffix with options or in the environment, and every tool should understand the
same words.

## Definition

`backup_choice` works out what `-b`, `--backup=WORD` and `--suffix=SUFFIX` ask for.
Without a WORD, the variable `VERSION_CONTROL` can have one, and without a SUFFIX,
`SIMPLE_BACKUP_SUFFIX` can. A suffix that is empty or has a slash is not used, and
`~` takes its place.

| Word | Another | The backup of `a` |
|---|---|---|
| `none` | `off` | there is none |
| `simple` | `never` | `a~` |
| `numbered` | `t` | `a.~1~`, or the next number |
| `existing` | `nil` | with a number if `a` has a backup with one, else `a~` |

```ken
import Capability.Filesystem.Authority (FS, file_metadata, withDirectory)

import Capability.Filesystem.Path.Name (base_name, dir_name)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Word (MkWord, Word, by_word)

import Capability.System.IO
  (DirectoryExceeded,
    DirectoryListed,
    DirectoryListing,
    DirectoryUnreadable,
    readDirectoryEntries)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult)

import Core.Classes.LawfulClasses (DecEq_instance_UInt8, bool_and, bytes_deceq_eq)

import Data.Collections.Derived (contains)

import Data.Numeric.Nat.Arithmetic (mul)

-- With the suffix, with a number, or with a number if there is one with a number already.

pub data Numbering = Simple | Numbered | AsBefore

-- The octets are the suffix.

pub data Backup = NoBackup | MakeBackup Numbering Bytes

export Simple, Numbered, AsBefore, NoBackup, MakeBackup

-- An error is GNU's message for a word that is none. An empty word counts as no word.

pub fn backup_choice
      (tool : Bytes)
      (environment : List (Prod Bytes Bytes))
      (word : Option Bytes)
      (suffix : Option Bytes)
    : Result Bytes Backup =
  let
    used : Bytes =
      usable_suffix
        (match suffix {
          Some given ↦ given;
          None ↦ variable b"SIMPLE_BACKUP_SUFFIX" environment
        });
    words : List (Word Backup) = backup_words used
  in
    match text_of word {
      b"" ↦
        match variable b"VERSION_CONTROL" environment {
          b"" ↦ Ok Bytes Backup (MakeBackup AsBefore used);
          _ ↦
            by_word
              Backup
              tool
              words
              b"$VERSION_CONTROL"
              (variable b"VERSION_CONTROL" environment)
        };
      _ ↦ by_word Backup tool words b"backup type" (text_of word)
    }

fn backup_words (suffix : Bytes) : List (Word Backup) =
  Cons (Word Backup) (MkWord Backup b"none" (Some Bytes b"off") NoBackup)
  (Cons (Word Backup) (MkWord Backup b"simple" (Some Bytes b"never") (MakeBackup Simple suffix))
  (Cons
    (Word Backup)
    (MkWord Backup b"existing" (Some Bytes b"nil") (MakeBackup AsBefore suffix))
  (Cons (Word Backup) (MkWord Backup b"numbered" (Some Bytes b"t") (MakeBackup Numbered suffix))
  (Nil (Word Backup)))))

fn text_of (given : Option Bytes) : Bytes =
  match given {
    None ↦ b"";
    Some text ↦ text
  }

fn variable (name : Bytes) (environment : List (Prod Bytes Bytes)) : Bytes =
  text_of (environment_value name environment)

fn usable_suffix (suffix : Bytes) : Bytes = list_to_bytes (usable_octets (bytes_to_list suffix))

pub fn usable_octets (suffix : List UInt8) : List UInt8 =
  match suffix {
    Nil ↦ tilde;
    Cons _ _ ↦ tilde_if (has_slash suffix) suffix
  }

fn tilde_if (unusable : Bool) (suffix : List UInt8) : List UInt8 =
  match unusable {
    True ↦ tilde;
    False ↦ suffix
  }

const tilde : List UInt8 = Cons UInt8 126 (Nil UInt8)

pub fn has_slash (octets : List UInt8) : Bool = contains UInt8 DecEq_instance_UInt8 47 octets
```

### The name for one file

`backup_name` gives the name for the backup of the file `name`. For a number it
reads the directory. **A directory that cannot be read counts as one without
backups**, as with GNU, so the number may be taken after all. The answer
therefore says whether the name must be a new one, and `name_is_taken` looks.
Whoever renames the file has to ask it just before.

```ken
-- The name, and whether nothing may have it.

pub data OldName = MkOldName Bytes Bool

export MkOldName

pub proc backup_name
      (a : Auth) (cap : Cap a) (numbering : Numbering) (suffix : Bytes) (name : Bytes)
    : HostIO a OldName
    visits [FS] =
  let
    simple : OldName = MkOldName (bytes_concat name suffix) False;
    after : Int → OldName = λlast. MkOldName (numbered_name name (add_int last 1)) True
  in
    match numbering {
      Simple ↦ host_pure a OldName simple;
      Numbered ↦
        host_bind
          a
          Int
          OldName
          (last_number a cap name)
          (λlast. host_pure a OldName (after last));
      AsBefore ↦
        host_bind
          a
          Int
          OldName
          (last_number a cap name)
          (λlast.
            host_pure
              a
              OldName
              (match eq_int last 0 {
                True ↦ simple;
                False ↦ after last
              }))
    }

-- Whether the name must be a new one, and something has it.

pub proc name_is_taken (a : Auth) (cap : Cap a) (backup : OldName) : HostIO a Bool visits [FS] =
  match backup {
    MkOldName chosen is_new ↦
      match is_new {
        False ↦ host_pure a Bool False;
        True ↦
          host_bind
            a
            (Result FileError FileMetadata)
            Bool
            (host_fs a (Result FileError FileMetadata) (file_metadata a cap chosen))
            (λfound.
              host_pure
                a
                Bool
                (match found {
                  Err _ ↦ False;
                  Ok _ ↦ True
                }))
      }
  }

pub fn is_numbered (numbering : Numbering) : Bool =
  match numbering {
    Simple ↦ False;
    Numbered ↦ True;
    AsBefore ↦ False
  }

fn numbered_name (name : Bytes) (number : Int) : Bytes =
  bytes_concat
    name
    (bytes_concat
      b".~"
      (bytes_concat (bytes_encode (list_char_to_string (render_decimal number))) b"~"))

-- The highest number of a backup of that name, or 0.
proc last_number (a : Auth) (cap : Cap a) (name : Bytes) : HostIO a Int visits [FS] =
  host_bind
    a
    (List DirEntry)
    Int
    (names_in a cap (dir_name name))
    (λentries. host_pure a Int (highest (bytes_concat (base_name name) b".~") entries 0))

fn highest (start : Bytes) (entries : List DirEntry) (found : Int) : Int =
  match entries {
    Nil ↦ found;
    Cons first rest ↦
      match first {
        DirEntry.MkDirEntry name _ ↦ highest start rest (greater found (number_in start name))
      }
  }

-- The number of a backup whose name begins with `start`, or 0.
fn number_in (start : Bytes) (name : Bytes) : Int =
  match bytes_slice name 0 (bytes_length start) {
    None ↦ 0;
    Some beginning ↦
      match bytes_deceq_eq beginning start {
        False ↦ 0;
        True ↦
          match bytes_slice name
            (bytes_length start)
            (sub_int (bytes_length name) (bytes_length start)) {
            None ↦ 0;
            Some rest ↦ backup_number (bytes_to_list rest)
          }
      }
  }

fn greater (one : Int) (other : Int) : Int =
  match leq_int one other {
    True ↦ other;
    False ↦ one
  }

-- The number before a last tilde. A number does not start with 0.
fn backup_number (octets : List UInt8) : Int =
  match octets {
    Nil ↦ 0;
    Cons first _ ↦
      match first {
        48 ↦ 0;
        _ ↦ number_before_tilde octets 0
      }
  }

fn number_before_tilde (octets : List UInt8) (before : Int) : Int =
  match octets {
    Nil ↦ 0;
    Cons first rest ↦
      match first {
        126 ↦
          match rest {
            Nil ↦ before;
            Cons _ _ ↦ 0
          };
        _ ↦
          let digit : Int =
            sub_int (uint8_to_int first) 48
          in
            match bool_and (leq_int 0 digit) (leq_int digit 9) {
              False ↦ 0;
              True ↦ number_before_tilde rest (add_int (mul_int 10 before) digit)
            }
      }
  }
```

The bound for a directory is 2^24 reads of it. With 1,024 names in each, that is more
than any file system holds in one directory.

```ken
const batch_doublings : Nat =
  mul (Suc (Suc (Suc (Suc Zero)))) (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))

-- The entries of a directory, or none if it cannot be read.
proc names_in (a : Auth) (cap : Cap a) (path : Bytes) : HostIO a (List DirEntry) visits [FS] =
  host_bind
    a
    (Result FileError (ResourceBracketResult (List DirEntry) (List DirEntry)))
    (List DirEntry)
    (withDirectory a (List DirEntry) (List DirEntry) cap path (read_names a))
    (λopened.
      host_pure
        a
        (List DirEntry)
        (match opened {
          Err _ ↦ Nil DirEntry;
          Ok bracket ↦
            match bracket {
              ResourceBracketOk entries ↦ entries;
              ResourceBracketBodyError entries ↦ entries;
              ResourceBracketReleaseError _ ↦ Nil DirEntry;
              ResourceBracketBodyAndReleaseError entries _ ↦ entries
            }
        }))

-- An error keeps its value even if the directory does not close.
proc read_names
      (a : Auth) (directory : DirectoryHandle)
    : HostIO a (ResourceBodyResult (List DirEntry) (List DirEntry))
    visits [FS] =
  host_bind
    a
    DirectoryListing
    (ResourceBodyResult (List DirEntry) (List DirEntry))
    (readDirectoryEntries a directory batch_doublings)
    (λlisting.
      host_pure
        a
        (ResourceBodyResult (List DirEntry) (List DirEntry))
        (ResourceBodyErr
          (List DirEntry)
          (List DirEntry)
          (match listing {
            DirectoryListed entries ↦ entries;
            DirectoryUnreadable _ _ ↦ Nil DirEntry;
            DirectoryExceeded _ ↦ Nil DirEntry
          })))
```

## Using it

A tool that saves its old output first. It chooses the name, looks whether that is
free if it has to be, and renames.

```ken example
proc old_name_for
      (cap : Cap FullAccess) (environment : List (Prod Bytes Bytes)) (name : Bytes)
    : HostIO FullAccess (Option Bytes)
    visits [FS] =
  match backup_choice b"save" environment (None Bytes) (None Bytes) {
    Err _ ↦ host_pure FullAccess (Option Bytes) (None Bytes);
    Ok choice ↦
      match choice {
        NoBackup ↦ host_pure FullAccess (Option Bytes) (None Bytes);
        MakeBackup numbering suffix ↦
          host_bind
            FullAccess
            OldName
            (Option Bytes)
            (backup_name FullAccess cap numbering suffix name)
            (λbackup.
              host_bind
                FullAccess
                Bool
                (Option Bytes)
                (name_is_taken FullAccess cap backup)
                (λtaken.
                  host_pure
                    FullAccess
                    (Option Bytes)
                    (match backup {
                      MkOldName chosen _ ↦
                        match taken {
                          True ↦ None Bytes;
                          False ↦ Some Bytes chosen
                        }
                    })))
      }
  }
```

## Laws & proofs

`usable_octets::stays_here` states that the suffix which is used has no slash,
whatever the user or the environment gives. So a backup lies in the directory of its
file.

```ken
pub proof stays_here for usable_octets
      (suffix : List UInt8)
    : Equal Bool (has_slash (usable_octets suffix)) False =
  match suffix {
    Nil ↦ Proved;
    Cons first rest ↦
      checked_has_none (Cons UInt8 first rest) (has_slash (Cons UInt8 first rest)) Refl
  }

theorem checked_has_none
      (suffix : List UInt8) (slash : Bool)
    : Equal Bool (has_slash suffix) slash
      → Equal Bool (has_slash (tilde_if slash suffix)) False =
  match slash {
    True ↦ λ_. Proved;
    False ↦ λfree. free
  }
```

## Design notes

**The package renames nothing.** When the old file has to go differs: `install`
renames it before the copy is made, and `cp` afterwards, so that a copy that fails
costs nothing.

**No law says that a number is new.** That is a fact about the directory, and it can
change between the reading and the renaming. `name_is_taken` makes the gap small,
and Ken has no rename that refuses a taken name.

## References

- [Backup options](https://www.gnu.org/software/coreutils/manual/html_node/Backup-options.html):
  the GNU manual; the words, the suffix and the two variables.

## Trust & derivation

All declarations are transparent checked terms. The host is asked through
`file_metadata`, `withDirectory` and `readDirectoryEntries` only. The package adds no
postulate and no primitive, so its `trusted_base()` delta is empty. The functions
that read a number, and `names_in`, are private. The consumers are `examples/cp`
and `examples/install`.
