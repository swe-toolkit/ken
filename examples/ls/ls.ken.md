# `ls`: list directory contents

`ls [FILE]...` prints what GNU `ls` prints when standard output is not a
terminal and `LC_ALL=C` is set. Each operand names a file or a directory
under the working directory. A file operand prints its name as given. A
directory operand prints the names of its entries, one per line, in byte
order, leaving out the entries whose names begin with `.`. Run it from the
directory whose contents it may see:

```sh
ken run examples/ls/ls.ken.md -- [FILE]...
```

File operands come first, in byte order. The directories follow, also in
byte order. With more than one operand each directory's listing goes under
a `NAME:` header, and a blank line comes before each listing that follows
other output. An operand that does not exist is reported on stderr, the
others are still listed, and the exit code is 2. With no operand the tool
lists the working directory.

## Contents

1. [The entry point](#the-entry-point)
2. [Options](#options)
3. [Operands](#operands)
4. [Reading a directory](#reading-a-directory)
5. [Output](#output)
6. [Messages](#messages)
7. [Exit codes](#exit-codes)
8. [Divergences from GNU ls](#divergences-from-gnu-ls)
9. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS APartial FollowWithinScope`. The
filesystem capability is scoped to the working directory, a link that stays
there is followed, and opening a directory for reading needs `Enumerate`, which
`APartial` holds. `main` splits the arguments into operands, and an option ends
the run with the usage line and exit 2.

```ken
program capabilities FS APartial FollowWithinScope

import Algorithm.Sorting.MergeSort (merge_sort)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata, withDirectory)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.ErrorText (io_error_errno, io_error_text)

import Capability.System.IO
  (DirectoryExceeded,
    DirectoryListed,
    DirectoryListing,
    DirectoryUnreadable,
    readDirectoryEntries)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError,
    withResource)

import Core.Classes.LawfulClasses (bytes_ord_leq)

import Data.Collections.Derived (list_append, reverse)

import Data.Numeric.Nat.Arithmetic (mul)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation argv {
            Usage ↦ usage;
            Run operands ↦ ls cap operands
          }
      }
  }

proc usage : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Unit
    ExitCode
    (say_error (t "usage: ls [FILE]..."))
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 2))
```

## Options

No option is supported. As in GNU `ls`, an option may come after an
operand, so any argument that begins with a dash and has more after it is
an option, wherever it stands, and the run ends with the usage line. The
first `--` ends the options and is not an operand. A lone dash is an
operand, the file named `-`.

```ken
data Invocation = Usage | Run (List Bytes)

data Argument = Operand | EndOfOptions | OptionArgument

fn invocation (argv : List Bytes) : Invocation = scan argv False (Nil Bytes)

-- The operands so far, newest first. `ended` says whether `--` was seen.
fn scan (arguments : List Bytes) (ended : Bool) (found : List Bytes) : Invocation =
  match arguments {
    Nil ↦ Run (reverse Bytes found);
    Cons argument rest ↦
      match ended {
        True ↦ scan rest True (Cons Bytes argument found);
        False ↦
          match argument_kind argument {
            Operand ↦ scan rest False (Cons Bytes argument found);
            EndOfOptions ↦ scan rest True found;
            OptionArgument ↦ Usage
          }
      }
  }

fn argument_kind (argument : Bytes) : Argument =
  match bytes_to_list argument {
    Nil ↦ Operand;
    Cons first rest ↦
      match is_byte first (45 : Int) {
        False ↦ Operand;
        True ↦
          match rest {
            Nil ↦ Operand;
            Cons second more ↦
              match is_byte second (45 : Int) {
                False ↦ OptionArgument;
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ OptionArgument
                  }
              }
          }
      }
  }
```

## Operands

With no operand the tool takes `.` as its operand, as GNU `ls` does, and
lists the working directory. An empty operand names no file, and GNU
reports it as `ls: cannot access '': No such file or directory`. The
filesystem capability takes a path with no named component, the empty path
included, as the working directory itself, so `classify` reports an empty
operand as missing before it opens anything. Headers are printed when more
than one operand was given, counting the operands that turn out to be
missing.

Each operand is first opened as a directory with `withDirectory`. If that works,
the operand is a directory or a link to one, and its names are read at once. If
it fails, the tool looks at what the operand leads to, by opening it for its
metadata, which follows links and needs no permission on the file itself:

- **Something is there.** It is a file if the first open failed with
  `IOError.NotDirectory`, and its name is listed. Otherwise it is a directory
  that cannot be opened. That is reported later, in the directory's place in the
  output.
- **Nothing is there.** The operand may still be a link: one that leads nowhere,
  or one that leads back to itself (error 40). `file_metadata` describes a link
  and does not follow it, so it succeeds on both, and their names are listed.
- **It cannot be reached.** That is an error, for a link too. So a link that
  leads *through* a file, such as `lk -> f/` or `lx -> f/x` where `f` is a file,
  is not listed: it is `Not a directory`, like the operand `f/x`.

An operand that is missing or cannot be reached is reported at once, in argument
order.

```ken
-- A directory operand: its sorted names, or the stderr line saying why it
-- could not be listed.
data Section = Listed Bytes (List Bytes) | Unlisted Bytes Bytes

-- What one operand turned out to be.
data Found = Missing Bytes | AFile Bytes | ASection Section

-- The file operands, the directory sections, and whether anything failed.
data Survey = MkSurvey (List Bytes) (List Section) Bool

proc ls
      (cap : Cap APartial) (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match operands {
    Nil ↦ ls_operands cap False (Cons Bytes (t ".") (Nil Bytes));
    Cons _ rest ↦
      match rest {
        Nil ↦ ls_operands cap False operands;
        Cons _ _ ↦ ls_operands cap True operands
      }
  }

proc ls_operands
      (cap : Cap APartial) (headers : Bool) (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    Survey
    ExitCode
    (survey cap operands (Nil Bytes) (Nil Section) False)
    (λfound. report headers found)

proc survey
      (cap : Cap APartial)
      (operands : List Bytes)
      (files : List Bytes)
      (sections : List Section)
      (failed : Bool)
    : HostIO APartial Survey
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure APartial Survey (MkSurvey files sections failed);
    Cons operand rest ↦
      host_bind
        APartial
        Found
        Survey
        (classify cap operand)
        (λfound.
          match found {
            Missing message ↦
              host_bind
                APartial
                Unit
                Survey
                (say_error message)
                (λ_. survey cap rest files sections True);
            AFile name ↦ survey cap rest (Cons Bytes name files) sections failed;
            ASection section ↦ survey cap rest files (Cons Section section sections) failed
          })
  }

proc classify (cap : Cap APartial) (operand : Bytes) : HostIO APartial Found visits [FS] =
  match bytes_to_list operand {
    Nil ↦ host_pure APartial Found (Missing (cannot_access operand IOError.NotFound));
    Cons _ _ ↦ classify_named cap operand
  }

proc classify_named (cap : Cap APartial) (operand : Bytes) : HostIO APartial Found visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Bytes (List Bytes)))
    Found
    (withDirectory APartial Bytes (List Bytes) cap operand (λdir. read_names operand dir))
    (λopened.
      match opened {
        Ok bracket ↦ host_pure APartial Found (ASection (settled operand bracket));
        Err failure ↦
          match failure {
            MkFileError _ _ cause ↦ not_opened cap operand cause
          }
      })

-- What an operand is that could not be opened as a directory.
proc not_opened
      (cap : Cap APartial) (operand : Bytes) (cause : IOError)
    : HostIO APartial Found
    visits [FS] =
  host_bind
    APartial
    (Option IOError)
    Found
    (look_through cap operand)
    (λreached.
      match reached {
        None ↦
          host_pure
            APartial
            Found
            (match is_error cause not_a_directory {
              True ↦ AFile operand;
              False ↦ ASection (Unlisted operand (cannot_open operand cause))
            });
        Some why ↦
          match is_error why no_such_file {
            True ↦ link_or_missing cap operand;
            False ↦
              match is_error why too_many_links {
                True ↦ link_or_missing cap operand;
                False ↦ host_pure APartial Found (Missing (cannot_access operand why))
              }
          }
      })

-- Follows the operand to its end. The answer is the error that stopped it.
proc look_through
      (cap : Cap APartial) (operand : Bytes)
    : HostIO APartial (Option IOError)
    visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Unit Unit))
    (Option IOError)
    (withResource
      APartial
      Unit
      Unit
      cap
      operand
      ResourceOpenMode.ResourceMetadata
      (λ_. host_pure APartial (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit)))
    (λopened.
      host_pure
        APartial
        (Option IOError)
        (match opened {
          Ok _ ↦ None IOError;
          Err (MkFileError _ _ cause) ↦ Some IOError cause
        }))

-- Whether the operand itself is there, as a link that leads nowhere is.
proc link_or_missing
      (cap : Cap APartial) (operand : Bytes)
    : HostIO APartial Found
    visits [FS] =
  host_bind
    APartial
    (Result FileError FileMetadata)
    Found
    (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap operand))
    (λobserved.
      host_pure
        APartial
        Found
        (match observed {
          Ok _ ↦ AFile operand;
          Err (MkFileError _ _ cause) ↦ Missing (cannot_access operand cause)
        }))

const no_such_file : Int = 2

const not_a_directory : Int = 20

const too_many_links : Int = 40

fn is_error (cause : IOError) (errno : Int) : Bool =
  match io_error_errno cause {
    None ↦ False;
    Some found ↦ eq_int found errno
  }

fn settled (operand : Bytes) (bracket : ResourceBracketResult Bytes (List Bytes)) : Section =
  match bracket {
    ResourceBracketOk names ↦ Listed operand (merge_sort Bytes bytes_ord_leq names);
    ResourceBracketBodyError message ↦ Unlisted operand message;
    ResourceBracketReleaseError _ ↦
      Unlisted
        operand
        (bytes_concat (t "ls: cannot close directory ") (shell_escape_always_bytes operand));
    ResourceBracketBodyAndReleaseError message _ ↦ Unlisted operand message
  }
```

## Reading a directory

`readDirectoryEntries` reads the directory to its end, one kernel read of at
most 32768 bytes of records at a time, and returns every entry but `.` and
`..`. A record is 19 bytes, then the name and a NUL, rounded up to a multiple
of 8. An entry with an 8-byte name therefore takes 32 bytes, so a directory of
1100 such entries holds 35200 bytes of records, and its listing needs at least
two reads. The tests list such a directory.

The names are kept, except those that begin with `.`. The order of the entries
is the host's, so the names are sorted, with `merge_sort` and `bytes_ord_leq`,
the ordering `examples/sort` uses.

A directory that has not ended after 2^16 reads is reported rather than listed
in part, and so is one that a read fails in. Both drop the entries that were
read.

```ken
const batch_doublings : Nat = let four : Nat = Suc (Suc (Suc (Suc Zero))) in mul four four

proc read_names
      (operand : Bytes) (dir : DirectoryHandle)
    : HostIO APartial (ResourceBodyResult Bytes (List Bytes))
    visits [FS] =
  host_bind
    APartial
    DirectoryListing
    (ResourceBodyResult Bytes (List Bytes))
    (readDirectoryEntries APartial dir batch_doublings)
    (λlisting.
      host_pure
        APartial
        (ResourceBodyResult Bytes (List Bytes))
        (match listing {
          DirectoryListed entries ↦
            ResourceBodyOk Bytes (List Bytes) (visible entries (Nil Bytes));
          DirectoryUnreadable _ _ ↦
            ResourceBodyErr
              Bytes
              (List Bytes)
              (bytes_concat (t "ls: reading directory ") (shell_escape_always_bytes operand));
          DirectoryExceeded _ ↦
            ResourceBodyErr
              Bytes
              (List Bytes)
              (bytes_concat
                (t "ls: directory exceeds the batch bound: ")
                (shell_escape_always_bytes operand))
        }))

-- The names of entries, except those that begin with a dot, added to names.
fn visible (entries : List DirEntry) (names : List Bytes) : List Bytes =
  match entries {
    Nil ↦ names;
    Cons entry rest ↦
      match entry {
        DirEntry.MkDirEntry name _ ↦
          match is_dot_name name {
            True ↦ visible rest names;
            False ↦ visible rest (Cons Bytes name names)
          }
      }
  }

fn is_dot_name (name : Bytes) : Bool =
  match bytes_to_list name {
    Nil ↦ False;
    Cons first _ ↦ is_byte first (46 : Int)
  }
```

## Output

The file operands print first, sorted, one per line, as given, and a blank line
if any operand is a directory. Then each directory section, sorted by operand: a
blank line if another section came before it, the `NAME:` header when there are
headers, and the names. An empty directory under a header prints the header
alone. A directory that could not be listed has no section; its stderr line takes
its place. But the blank line after the files comes for it too, so `ls f shut`
prints `f` and a blank line if `shut` may not be read. The file operands are one
console write, and so is each section.

```ken
proc report (headers : Bool) (found : Survey) : HostIO APartial ExitCode visits [Console] =
  match found {
    MkSurvey files sections failed ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (put (file_lines (merge_sort Bytes bytes_ord_leq files) sections))
        (λwritten.
          match written {
            Err cause ↦ write_failed cause;
            Ok _ ↦ list_sections headers False (merge_sort Section section_leq sections) failed
          })
  }

proc list_sections
      (headers : Bool) (printed : Bool) (sections : List Section) (failed : Bool)
    : HostIO APartial ExitCode
    visits [Console] =
  match sections {
    Nil ↦ finish failed;
    Cons section rest ↦
      match section {
        Unlisted _ message ↦
          host_bind
            APartial
            Unit
            ExitCode
            (say_error message)
            (λ_. list_sections headers printed rest True);
        Listed operand names ↦
          host_bind
            APartial
            (Result IOError Unit)
            ExitCode
            (put (section_text headers printed operand names))
            (λwritten.
              match written {
                Err cause ↦ write_failed cause;
                Ok _ ↦ list_sections headers True rest failed
              })
      }
  }

fn section_text
      (headers : Bool) (printed : Bool) (operand : Bytes) (names : List Bytes)
    : Bytes =
  bytes_concat
    (match printed {
      True ↦ t "\n";
      False ↦ t ""
    })
    (bytes_concat
      (match headers {
        True ↦ bytes_concat operand (t ":\n");
        False ↦ t ""
      })
      (lines names))

-- The file operands, and the blank line between them and the directories.
fn file_lines (files : List Bytes) (sections : List Section) : Bytes =
  match files {
    Nil ↦ t "";
    Cons _ _ ↦
      match sections {
        Nil ↦ lines files;
        Cons _ _ ↦ bytes_concat (lines files) (t "\n")
      }
  }

-- Each name followed by one LF.
fn lines (names : List Bytes) : Bytes = list_to_bytes (lines_into names (Nil UInt8))

fn lines_into (names : List Bytes) (tail : List UInt8) : List UInt8 =
  match names {
    Nil ↦ tail;
    Cons name rest ↦
      list_append UInt8 (bytes_to_list name) (Cons UInt8 (10 : UInt8) (lines_into rest tail))
  }

fn section_operand (section : Section) : Bytes =
  match section {
    Listed operand _ ↦ operand;
    Unlisted operand _ ↦ operand
  }

fn section_leq (left : Section) (right : Section) : Bool =
  bytes_ord_leq (section_operand left) (section_operand right)

-- Writes to stdout and returns the result of the write. Empty output is not
-- written.
proc put (output : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ host_pure APartial (Result IOError Unit) (Ok IOError Unit MkUnit);
    False ↦ host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout output)
  }

-- Writes one line to stderr. A failure to write it is not reported.
proc say_error (message : Bytes) : HostIO APartial Unit visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Unit
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stderr (bytes_concat message (t "\n"))))
    (λ_. host_pure APartial Unit MkUnit)
```

## Messages

The messages are GNU's: `ls: cannot access NAME: REASON` for an operand that
does not exist or cannot be reached, and `ls: cannot open directory NAME:
REASON` for a directory that cannot be opened. NAME is always quoted, as GNU
quotes it in messages, by `shell_escape_always_bytes` from `Data.Text.ShellEscape`. It goes in
double quotes when it has an apostrophe, and every octet is an ASCII letter,
an ASCII digit, a space, an apostrophe, or one of `%+,-./:@]_`, except that
the first octet may also be `#` or `~`. Otherwise it goes in single quotes:
each single quote as `'\''`, and each run of control octets as `$'...'` with
C escapes. Every other message that names an operand quotes it the same way.

REASON is the C library's text for the error, from
`Capability.System.ErrorText`. Ken's own refusals have no errno, and print
`Capability denied` and `Capability revoked`.

```ken
fn cannot_access (operand : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (t "ls: cannot access ")
    (bytes_concat
      (shell_escape_always_bytes operand)
      (bytes_concat (t ": ") (io_error_text cause)))

fn cannot_open (operand : Bytes) (cause : IOError) : Bytes =
  bytes_concat
    (t "ls: cannot open directory ")
    (bytes_concat
      (shell_escape_always_bytes operand)
      (bytes_concat (t ": ") (io_error_text cause)))

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every operand was listed.
- **2:** An option was given, and stderr is the usage line. Or an operand
  was missing or a directory could not be opened or read, and stderr says
  which; the other operands were still listed. Or a write to stdout failed,
  and stderr is `ls: write error: REASON`.

```ken
proc finish (failed : Bool) : HostIO APartial ExitCode visits [Console] =
  host_pure
    APartial
    ExitCode
    (match failed {
      True ↦ ExitCode.Failure 2;
      False ↦ ExitCode.Success
    })

proc write_failed (cause : IOError) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Unit
    ExitCode
    (say_error (bytes_concat (t "ls: write error: ") (io_error_text cause)))
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 2))
```

## Divergences from GNU ls

- **Only paths under the working directory.** The capability is scoped to
  the working directory, so an absolute path or a path through `..` is
  refused, and the tool prints `ls: cannot access NAME: Capability denied` and
  exits 2, where GNU lists it.
- **Links that leave the working directory.** An operand that is such a link is
  refused the same way. GNU lists the directory that it leads to, or the link's
  name if it leads to a file.
- **`x/.` for a directory `x` that may not be searched.** GNU prints `ls: cannot
  access 'x/.': Permission denied`. The tool does what it does for `x`, because
  the host drops the `/.` before it opens anything: it lists `x` if `x` may be
  read, and otherwise prints `ls: cannot open directory 'x/.': Permission
  denied`.
- **No options.** Every option, including `-a`, `-l` and `-1`, and the long
  options, exits 2 with the usage line, where GNU accepts them. There is no
  column output; the tool prints what GNU prints when stdout is not a
  terminal.
- **`POSIXLY_CORRECT`** is ignored. With it GNU ends the options at the first
  operand, so `ls d -a` lists `d` and looks for a file `-a`.
- **A directory that fails part way through reading** prints `ls: reading
  directory NAME` and nothing of its listing.

## Authoring findings

- **The working directory is the capability's root.** At base
  `6cc0b1797`, `withDirectory` on `.`, `./`, `./.` and the empty path
  returned `IOError.InvalidInput`, because both hosts resolved a directory
  open to a parent directory plus a leaf, and the root of the capability
  has no leaf. `RT-FS-AUTHORITY-ROOT-OPEN` made a path with no named
  component open the root for reading in both lanes, so the tool now lists
  the working directory. The empty path names the root too, where GNU
  refuses it, so the tool checks for an empty operand itself.
- **`IOError.NotDirectory` alone does not identify a file operand.**
  `withDirectory` fails with `NotDirectory` both on a regular file and on a
  path through one, such as `lsd/b/x` where `lsd/b` is a file, which GNU
  reports as `cannot access 'lsd/b/x': Not a directory`. `file_metadata` tells
  these two apart, but it does not follow a link, so it succeeds on a link that
  leads through a file. Opening the operand with
  `ResourceOpenMode.ResourceMetadata` follows the link and fails on both.
- **The native build.** `ken native-build` was stopped after 20 minutes, with no
  program and no refusal, as with `examples/head` and `examples/wc`. The cause is
  not known. The tool runs under `ken run` and makes no native claim.
