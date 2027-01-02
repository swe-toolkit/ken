# `du`: report the bytes a tree holds

`du` walks each FILE and prints what GNU `du` prints for apparent sizes
with `LC_ALL=C` set: one line for each directory below an operand and one
for the operand itself, each with the total of the files under it. FILE
is any path:

```sh
ken run examples/du/du.ken.md -- -b [OPTION]... [FILE]...
ken run examples/du/du.ken.md -- -h --apparent-size [OPTION]... [FILE]...
```

The first form prints bytes. The second prints sizes such as `1.5K`. With
no FILE the tool reports the working directory. A FILE that cannot be read
is reported on stderr, the others are still reported, and the exit code
is 1.

The tool only walks and prints. Which entries count, what each line totals
and the order of the lines come from `Data.Filesystem.ApparentUsage`
(`spec/50-stdlib/91-apparent-usage.md`).

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [The walk](#the-walk)
4. [Reading a directory](#reading-a-directory)
5. [Numbers](#numbers)
6. [Output](#output)
7. [Messages](#messages)
8. [Exit codes](#exit-codes)
9. [Cost](#cost)
10. [Divergences from GNU du](#divergences-from-gnu-du)
11. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can look at every name that its user can look at. `RootExecution Allow` lets
root run it. `du` first walks every operand into one forest and then prints the
forest's lines, so nothing is printed before the walk ends.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Filesystem.Authority (file_metadata, withDirectory)

import Capability.Filesystem.TreeWalk (one_last_slash)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Refusal,
    ValueMayFollow,
    ValueMustFollow,
    ValueRule,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (Report,
    RunEnds,
    Sent,
    StillOpen,
    complain,
    finish,
    finish_early,
    finish_without_reason,
    losses_never_end,
    no_report,
    put_piece)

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

import Core.Classes.LawfulClasses (DecEq, DecEq_instance_Int, DecEq_instance_Pair)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (around, bytes_join)

import Data.Collections.Derived (map, reverse)

import Data.Filesystem.ApparentUsage
  (Walk,
    WalkEnd,
    WalkFile,
    WalkDirectory,
    WalkLine,
    WalkRow,
    first_visits,
    walk_total,
    walk_lines)

import Data.Filesystem.Metadata
  (metadata_device_major, metadata_device_minor, metadata_inode, metadata_kind, metadata_size)

import Data.Numeric.Binary
  (BinPos, PosOne, PosBit, BinNat, BinZero, BinOf, bin_add, int_to_bin, nat_of_bin)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_r)

import Data.Text.HumanSize (HumanIec, human_size)

import Data.Text.ShellEscape (shell_escape_always_bytes, shell_escape_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match invocation (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"du" ending;
            Ok job ↦
              match job {
                MkJob options operands ↦ du cap options operands
              }
          }
      }
  }

proc du
      (cap : Cap ReadOnly) (options : Options) (operands : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  host_bind
    ReadOnly
    (List Visited)
    ExitCode
    (visit_operands cap operands (Nil Visited))
    (λfound. report options (forest found (WalkEnd Label FileKey)))
```

## Options and operands

As in GNU `du`, options may stand before or after the operands, letters
may be clustered, `--` ends the options, and a lone `-` is an operand. If
`POSIXLY_CORRECT` is set, even to nothing, the first operand ends the options.

- `-b` or `--bytes` selects apparent sizes, in bytes.
- `--apparent-size` selects apparent sizes and leaves the unit alone.
- `-h` or `--human-readable` selects sizes in powers of 1024. The later of `-b` and
  `-h` sets the unit, so `-bh` prints `1.5K` and `-hb` prints `1500`.
- `-a` or `--all` prints a line for every entry, and `-s` or `--summarize` only for
  the operands. Both together are refused with GNU's message.
- `-c` or `--total` adds a line with the total of all operands.
- `-l` or `--count-links` counts an entry again each time the walk meets it.

A run must ask for apparent sizes and name a unit. GNU's other options are refused by
name, before anything is walked.

`Capability.Process.Options` reads the arguments and makes the text of `--help`
from `options`. They stand in the order in which GNU lists the names if a start
fits several, and every name that GNU knows is there. So a start never means
something here that it does not mean to GNU.

```ken
data SizeUnit = NoUnit | InBytes | InPowers

data Rows = Directories | Everything | Operands

-- Whether sizes are apparent, the unit, then -a, -s, -c and -l.
data Choices = MkChoices Bool SizeUnit Bool Bool Bool Bool

-- What a run prints: the rows, whether the unit is powers of 1024, whether
-- there is a total line, and whether repeated entries count again.
data Options = MkOptions Rows Bool Bool Bool

-- The operands come newest first.
data Settings = MkSettings Choices (List Bytes)

const no_settings : Settings =
  MkSettings (MkChoices False NoUnit False False False False) (Nil Bytes)

data Job = MkJob Options (List Bytes)

data Switch =
  ApparentSwitch
  | BytesSwitch
  | PowersSwitch
  | AllSwitch
  | SummarySwitch
  | TotalSwitch
  | LinksSwitch

-- The tool's own name for each option. `Unsupported` holds what the message shows.
data Meaning = Sets Switch | Unsupported Bytes | PrintsHelp | PrintsVersion

const options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'a'
      Proved
      b"--all"
      Valueless
      b"print a line for every entry"
      (Sets AllSwitch))
    (Cons
      (Described Meaning)
      (only_name
        Meaning
        b"--apparent-size"
        Valueless
        b"the sizes of the files, not of their blocks"
        (Sets ApparentSwitch))
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'B' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-B")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--block-size" (Nil Bytes))
        (ValueMustFollow b"")
        b"--block-size")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'b'
        Proved
        b"--bytes"
        Valueless
        b"apparent sizes in bytes"
        (Sets BytesSwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'l'
        Proved
        b"--count-links"
        Valueless
        b"count an entry again each time"
        (Sets LinksSwitch))
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'L' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-L")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--dereference" (Nil Bytes)) Valueless b"--dereference")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'D' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-D")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'H' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-H")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--dereference-args" (Nil Bytes))
        Valueless
        b"--dereference-args")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--exclude" (Nil Bytes))
        (ValueMustFollow b"")
        b"--exclude")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'X' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-X")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--exclude-from" (Nil Bytes))
        (ValueMustFollow b"")
        b"--exclude-from")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--files0-from" (Nil Bytes))
        (ValueMustFollow b"")
        b"--files0-from")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'h'
        Proved
        b"--human-readable"
        Valueless
        b"sizes such as 1.5K, in powers of 1024"
        (Sets PowersSwitch))
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--inodes" (Nil Bytes)) Valueless b"--inodes")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--si" (Nil Bytes)) Valueless b"--si")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'k' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-k")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'm' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-m")
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 'd' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-d")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--max-depth" (Nil Bytes))
        (ValueMustFollow b"")
        b"--max-depth")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter '0' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-0")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--null" (Nil Bytes)) Valueless b"--null")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'P' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-P")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--no-dereference" (Nil Bytes))
        Valueless
        b"--no-dereference")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'x' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-x")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--one-file-system" (Nil Bytes))
        Valueless
        b"--one-file-system")
    (Cons
      (Described Meaning)
      (refused (Cons UInt8 (letter 'S' Proved) (Nil UInt8)) (Nil Bytes) Valueless b"-S")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--separate-dirs" (Nil Bytes))
        Valueless
        b"--separate-dirs")
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        's'
        Proved
        b"--summarize"
        Valueless
        b"print lines for the FILEs only"
        (Sets SummarySwitch))
    (Cons
      (Described Meaning)
      (letter_and_name
        Meaning
        'c'
        Proved
        b"--total"
        Valueless
        b"print a total"
        (Sets TotalSwitch))
    (Cons
      (Described Meaning)
      (refused
        (Cons UInt8 (letter 't' Proved) (Nil UInt8))
        (Nil Bytes)
        (ValueMustFollow b"")
        b"-t")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--threshold" (Nil Bytes))
        (ValueMustFollow b"")
        b"--threshold")
    (Cons
      (Described Meaning)
      (refused (Nil UInt8) (Cons Bytes b"--time" (Nil Bytes)) (ValueMayFollow b"") b"--time")
    (Cons
      (Described Meaning)
      (refused
        (Nil UInt8)
        (Cons Bytes b"--time-style" (Nil Bytes))
        (ValueMustFollow b"")
        b"--time-style")
    (Cons
      (Described Meaning)
      (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
    (Cons
      (Described Meaning)
      (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
    (Nil (Described Meaning)))))))))))))))))))))))))))))))))))))))

-- An option that the tool knows only to refuse. It has no line in the help.
fn refused
      (letters : List UInt8) (longs : List Bytes) (rule : ValueRule) (shown : Bytes)
    : Described Meaning =
  MkDescribed Meaning letters longs rule (Nil Bytes) (Unsupported shown)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: du -b [OPTION]... [FILE]...\n"
    (Cons Bytes b"       du -h --apparent-size [OPTION]... [FILE]...\n"
    (Cons
      Bytes
      b"Print how large the files in each FILE are together, or in the working directory.\n"
    (Cons Bytes b"\n"
    (Cons Bytes (options_help Meaning options)
    (Nil Bytes))))))

fn invocation (posix : Bool) (argv : List Bytes) : Result Ending Job =
  match read_described Meaning Settings b"du" options posix after_argument no_settings argv {
    Err ending ↦ Err Ending Job ending;
    Ok settings ↦
      match settings {
        MkSettings chosen operands ↦ settled chosen (reverse Bytes operands)
      }
  }

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match seen {
    MkSettings choices operands ↦
      match chosen {
        ChosenOperand operand ↦
          Ok Ending Settings (MkSettings choices (Cons Bytes operand operands));
        ChosenOption meaning _ ↦
          match meaning {
            Sets switch ↦ Ok Ending Settings (MkSettings (with_switch switch choices) operands);
            Unsupported shown ↦
              Err Ending Settings (Refusal (around b"unsupported option '" shown b"'"));
            PrintsHelp ↦ Err Ending Settings (OwnText help_text);
            PrintsVersion ↦ Err Ending Settings (OwnText b"du (Ken examples)\n")
          }
      }
  }

fn with_switch (switch : Switch) (choices : Choices) : Choices =
  match choices {
    MkChoices apparent unit all summary total links ↦
      match switch {
        ApparentSwitch ↦ MkChoices True unit all summary total links;
        BytesSwitch ↦ MkChoices True InBytes all summary total links;
        PowersSwitch ↦ MkChoices apparent InPowers all summary total links;
        AllSwitch ↦ MkChoices apparent unit True summary total links;
        SummarySwitch ↦ MkChoices apparent unit all True total links;
        TotalSwitch ↦ MkChoices apparent unit all summary True links;
        LinksSwitch ↦ MkChoices apparent unit all summary total True
      }
  }

-- With no operand the operand is the working directory.
fn settled (chosen : Choices) (operands : List Bytes) : Result Ending Job =
  match chosen {
    MkChoices apparent unit all summary total links ↦
      match rows_chosen all summary {
        None ↦ Err Ending Job (misuse b"du" b"cannot both summarize and show all entries");
        Some rows ↦
          match apparent {
            False ↦ Err Ending Job other_sizes;
            True ↦
              match unit {
                NoUnit ↦ Err Ending Job other_sizes;
                InBytes ↦
                  Ok Ending Job (MkJob (MkOptions rows False total links) (or_here operands));
                InPowers ↦
                  Ok Ending Job (MkJob (MkOptions rows True total links) (or_here operands))
              }
          }
      }
  }

const other_sizes : Ending =
  Refusal b"only apparent sizes are supported, with -b or with -h --apparent-size"

fn rows_chosen (all : Bool) (summary : Bool) : Option Rows =
  match all {
    False ↦
      match summary {
        False ↦ Some Rows Directories;
        True ↦ Some Rows Operands
      };
    True ↦
      match summary {
        False ↦ Some Rows Everything;
        True ↦ None Rows
      }
  }

fn or_here (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes (t ".") (Nil Bytes);
    Cons _ _ ↦ operands
  }
```

## The walk

An operand's label is the operand as given, except that slashes at its end
are written as one: GNU reports `t/e//` as `t/e/`. A child's label is its
directory's label, a slash and its name, with no second slash after a
label that ends in one. `du -b t/` therefore prints `t/d` and `t/`.

`file_metadata` says what each entry is. It reports a final symbolic link
as itself, needs no permission to read the entry and does not wait for a
FIFO's writer. A directory is then opened and read; every other entry is a
file whose size is the one reported. A directory's own size is not
counted, as GNU does not count it in these modes.

The walk also has to say what went wrong, and in the right place. The
label type carries that. An entry that could not be examined becomes a
file of zero bytes labelled `Absent`, which prints its message and no
line. A directory that could not be read keeps its line and is labelled
`Unread` with the message to print before it. Three things follow without
further code:

- messages come out in the order of the lines they belong to;
- a directory that `first_visits` drops as already seen drops its message
  too, as GNU reports an unreadable directory given twice once;
- `Absent` entries add nothing to a total.

An entry is identified by its inode, device major and device minor. When
the filesystem reports no inode there is no identity, and the entry is
counted every time. The key's equality is built from `DecEq Int` and
`DecEq (Pair a b)`.

```ken
data Label = Plain Bytes | Unread Bytes Bytes | Absent Bytes

-- One entry and what is below it. The walk gathers these newest first.
data Visited =
  File Label BinNat (Option FileKey)
  | Directory Label (Option FileKey) (Walk Label FileKey)

-- The inode, then the device major and minor.
const FileKey : Type = Pair Int (Pair Int Int)

const same_file : DecEq FileKey =
  DecEq_instance_Pair Int (Pair Int Int) DecEq_instance_Int
  (DecEq_instance_Pair Int Int DecEq_instance_Int
  DecEq_instance_Int)

fn file_key (inode : Option Int) (major : Int) (minor : Int) : Option FileKey =
  match inode {
    None ↦ None FileKey;
    Some number ↦ Some FileKey (mk_pair Int (Pair Int Int) number (mk_pair Int Int major minor))
  }

-- The entries of `newest`, which holds them newest first, in front of
-- `later`.
fn forest (newest : List Visited) (later : Walk Label FileKey) : Walk Label FileKey =
  match newest {
    Nil ↦ later;
    Cons entry older ↦
      match entry {
        File label size key ↦ forest older (WalkFile Label FileKey label size key later);
        Directory label key children ↦
          forest older (WalkDirectory Label FileKey label key children later)
      }
  }

fn absent (message : Bytes) : Visited = File (Absent message) BinZero (None FileKey)

proc visit_operands
      (cap : Cap ReadOnly) (operands : List Bytes) (found : List Visited)
    : HostIO ReadOnly (List Visited)
    visits [FS] =
  match operands {
    Nil ↦ host_pure ReadOnly (List Visited) found;
    Cons operand rest ↦
      host_bind
        ReadOnly
        Visited
        (List Visited)
        (visit_operand cap operand)
        (λentry. visit_operands cap rest (Cons Visited entry found))
  }
```

An empty operand names no file, and GNU refuses it with its own message.
The capability takes the empty path as the working directory itself, so
the tool refuses it before looking at anything.

```ken
proc visit_operand
      (cap : Cap ReadOnly) (operand : Bytes)
    : HostIO ReadOnly Visited
    visits [FS] =
  match operand {
    b"" ↦ host_pure ReadOnly Visited (absent b"invalid zero-length file name");
    _ ↦ visit cap depth_bound (one_last_slash operand)
  }

-- What stands before a child's name in its label.
fn child_prefix (label : Bytes) : Bytes =
  match ends_in_slash (bytes_to_list label) {
    True ↦ label;
    False ↦ bytes_concat label (t "/")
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

The recursion into directories counts down a bound of 4096 levels. The host
resolves a path one component at a time, so the length of a path sets no
limit of its own. A directory at the bound is reported as unread, with
the reason `File name too long`, and is not left out silently.

```ken
const depth_bound : Nat = mul sixty_four sixty_four

proc visit
      (cap : Cap ReadOnly) (levels : Nat) (path : Bytes)
    : HostIO ReadOnly Visited
    visits [FS] =
  host_bind
    ReadOnly
    (Result FileError FileMetadata)
    Visited
    (host_fs ReadOnly (Result FileError FileMetadata) (file_metadata ReadOnly cap path))
    (λobserved.
      match observed {
        Err failure ↦ host_pure ReadOnly Visited (absent (cannot_access path (cause failure)));
        Ok metadata ↦
          match metadata_kind metadata {
            FileKind.KDirectory ↦ visit_directory cap levels path (metadata_key metadata);
            FileKind.KFile ↦ leaf path metadata;
            FileKind.KSymlink ↦ leaf path metadata;
            FileKind.KOther ↦ leaf path metadata;
            FileKind.KFifo ↦ leaf path metadata;
            FileKind.KSocket ↦ leaf path metadata;
            FileKind.KBlockDevice ↦ leaf path metadata;
            FileKind.KCharDevice ↦ leaf path metadata
          }
      })

fn metadata_key (metadata : FileMetadata) : Option FileKey =
  file_key
    (metadata_inode metadata)
    (metadata_device_major metadata)
    (metadata_device_minor metadata)

fn leaf (path : Bytes) (metadata : FileMetadata) : HostIO ReadOnly Visited =
  host_pure
    ReadOnly
    Visited
    (File (Plain path) (int_to_bin sixty_four (metadata_size metadata)) (metadata_key metadata))

proc visit_directory
      (cap : Cap ReadOnly) (levels : Nat) (path : Bytes) (key : Option FileKey)
    : HostIO ReadOnly Visited
    visits [FS] =
  match levels {
    Zero ↦
      host_pure
        ReadOnly
        Visited
        (directory path key (Some Bytes (cannot_read path name_too_long)) (Nil Visited));
    Suc fewer ↦
      host_bind
        ReadOnly
        Listing
        Visited
        (list_directory cap path)
        (λlisting.
          match listing {
            MkListing names problem ↦
              host_bind
                ReadOnly
                (List Visited)
                Visited
                (visit_children cap fewer (child_prefix path) names (Nil Visited))
                (λchildren. host_pure ReadOnly Visited (directory path key problem children))
          })
  }

proc visit_children
      (cap : Cap ReadOnly)
      (levels : Nat)
      (prefix : Bytes)
      (names : List Bytes)
      (found : List Visited)
    : HostIO ReadOnly (List Visited)
    visits [FS] =
  match names {
    Nil ↦ host_pure ReadOnly (List Visited) found;
    Cons name rest ↦
      host_bind
        ReadOnly
        Visited
        (List Visited)
        (visit cap levels (bytes_concat prefix name))
        (λentry. visit_children cap levels prefix rest (Cons Visited entry found))
  }

fn directory
      (path : Bytes) (key : Option FileKey) (problem : Option Bytes) (children : List Visited)
    : Visited =
  Directory
    (match problem {
      None ↦ Plain path;
      Some message ↦ Unread path message
    })
    key
    (forest children (WalkEnd Label FileKey))
```

## Reading a directory

`readDirectoryEntries` reads the directory to its end, one kernel read of at
most 32768 bytes of records at a time, and returns every entry but `.` and
`..`. A record is 19 bytes, then the name and a NUL, rounded up to a multiple
of 8, so 120 entries with 255-byte names hold 33600 bytes and need a second
read. The tests report such a directory. Every name is kept, in the host's
order, which is also the order GNU prints. The directory is closed before its
children are visited, so the walk holds one directory open at a time.

A directory that cannot be read has GNU's two messages. If it cannot be
opened, or its first read fails, the message is `cannot read directory`. If a
later read fails, the names so far are still walked and counted, and the
message is only the directory's name and the reason. A read that succeeds
returns an entry, so the first read failed exactly when there are none.

A failed close loses nothing, and GNU does not report it. The names
therefore return through `ResourceBodyErr`: `withDirectory` keeps a body's
error beside a release error, but drops a body's value.

Only a directory that has not ended after 2^16 reads is cut short, and it is
reported.

```ken
-- The names, in order, and the message if they are not all.
data Listing = MkListing (List Bytes) (Option Bytes)

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const batch_doublings : Nat = mul four four

proc list_directory (cap : Cap ReadOnly) (path : Bytes) : HostIO ReadOnly Listing visits [FS] =
  host_bind
    ReadOnly
    (Result FileError (ResourceBracketResult Listing Listing))
    Listing
    (withDirectory ReadOnly Listing Listing cap path (λdir. read_names path dir))
    (λopened.
      host_pure
        ReadOnly
        Listing
        (match opened {
          Err failure ↦ unlisted path (io_error_text (cause failure));
          Ok bracket ↦
            match bracket {
              ResourceBracketOk listing ↦ listing;
              ResourceBracketBodyError listing ↦ listing;
              ResourceBracketReleaseError failure ↦ unlisted path (resource_error_text failure);
              ResourceBracketBodyAndReleaseError listing _ ↦ listing
            }
        }))

fn unlisted (path : Bytes) (why : Bytes) : Listing =
  MkListing (Nil Bytes) (Some Bytes (cannot_read path why))

fn listed (listing : Listing) : HostIO ReadOnly (ResourceBodyResult Listing Listing) =
  host_pure
    ReadOnly
    (ResourceBodyResult Listing Listing)
    (ResourceBodyErr Listing Listing listing)

proc read_names
      (path : Bytes) (dir : DirectoryHandle)
    : HostIO ReadOnly (ResourceBodyResult Listing Listing)
    visits [FS] =
  host_bind
    ReadOnly
    DirectoryListing
    (ResourceBodyResult Listing Listing)
    (readDirectoryEntries ReadOnly dir batch_doublings)
    (λread.
      listed
        (match read {
          DirectoryListed entries ↦ MkListing (names_of entries) (None Bytes);
          DirectoryExceeded entries ↦ stopped path entries file_too_large;
          DirectoryUnreadable entries failure ↦
            match entries {
              Nil ↦ unlisted path (resource_error_text failure);
              Cons _ _ ↦ stopped path entries (resource_error_text failure)
            }
        }))

fn stopped (path : Bytes) (entries : List DirEntry) (why : Bytes) : Listing =
  MkListing (names_of entries) (Some Bytes (stopped_reading path why))

fn names_of (entries : List DirEntry) : List Bytes = map DirEntry Bytes entry_name entries

fn entry_name (entry : DirEntry) : Bytes =
  match entry {
    DirEntry.MkDirEntry name _ ↦ name
  }
```

## Numbers

The host reports a size as an `Int` of at most 64 bits, and `ApparentUsage`
totals `BinNat`s. `int_to_bin` converts the size and builds no unary `Nat`.

A total is a sum of any number of sizes, so nothing bounds it, and it does
not go through an `Int`. `size_text` builds its digits from its bits, from
the highest bit down: each step doubles the number and adds the bit. The
digits are kept lowest first, so that the carry goes along the list.

`digits_of_value` is the law that nothing is lost: for every number, its
digits have its value. That each digit is below ten is not stated as a law.
It holds because twice a digit, and one more, is below twenty, and `place`
takes ten from ten or more.

```ken
fn size_text (size : BinNat) : Bytes = list_to_bytes (digit_octets (digits_of size) (Nil UInt8))

-- The octets of `digits` in reading order, in front of `later`.
fn digit_octets (digits : List Nat) (later : List UInt8) : List UInt8 =
  match digits {
    Nil ↦ later;
    Cons digit higher ↦
      digit_octets higher (octet_at digit (bytes_to_list (t "0123456789")) later)
  }

-- The octet at `index` in front of `later`.
fn octet_at (index : Nat) (octets : List UInt8) (later : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ later;
    Cons octet rest ↦
      match index {
        Zero ↦ Cons UInt8 octet later;
        Suc before ↦ octet_at before rest later
      }
  }

-- The decimal digits of `value`, the lowest first.
fn digits_of (value : BinNat) : List Nat =
  match value {
    BinZero ↦ Cons Nat Zero (Nil Nat);
    BinOf bits ↦ digits_of_bits bits
  }

fn digits_of_bits (bits : BinPos) : List Nat =
  match bits {
    PosOne ↦ Cons Nat (Suc Zero) (Nil Nat);
    PosBit low high ↦ doubled low (digits_of_bits high)
  }

-- The digits of twice the number that has `digits`, and one more if `carry`
-- is set.
fn doubled (carry : Bool) (digits : List Nat) : List Nat =
  match digits {
    Nil ↦
      match carry {
        False ↦ Nil Nat;
        True ↦ Cons Nat (Suc Zero) (Nil Nat)
      };
    Cons digit higher ↦
      match place (add (add digit digit) (carry_value carry)) {
        MkPlace low next ↦ Cons Nat low (doubled next higher)
      }
  }

fn carry_value (carry : Bool) : Nat =
  match carry {
    False ↦ Zero;
    True ↦ Suc Zero
  }

-- A digit, and whether ten was taken from the value to get it.
data Place = MkPlace Nat Bool

fn place (value : Nat) : Place = place_of value (less ten value)

fn place_of (value : Nat) (rest : Option Nat) : Place =
  match rest {
    None ↦ MkPlace value False;
    Some low ↦ MkPlace low True
  }

-- `from` less `taken`, or None if `taken` is more.
fn less (taken : Nat) (from : Nat) : Option Nat =
  match taken {
    Zero ↦ Some Nat from;
    Suc taken_rest ↦
      match from {
        Zero ↦ None Nat;
        Suc from_rest ↦ less taken_rest from_rest
      }
  }

const ten : Nat = add four (Suc (Suc four))
```

The proof follows the recursion. `after_value` is one step: a digit and its
carry are worth the value they came from, and the carry is worth one in the
next place up.

```ken
theorem digits_of_value
      (value : BinNat)
    : Equal Nat (digits_value (digits_of value)) (nat_of_bin value) =
  match value {
    BinZero ↦ Proved;
    BinOf bits ↦ digits_of_bits_value bits
  }

fn digits_value (digits : List Nat) : Nat =
  match digits {
    Nil ↦ Zero;
    Cons digit higher ↦ add digit (mul ten (digits_value higher))
  }

fn leaves (taken : Nat) (from : Nat) (rest : Option Nat) : Prop =
  match rest {
    None ↦ Top;
    Some low ↦ Equal Nat from (add low taken)
  }

theorem less_leaves (taken : Nat) (from : Nat) : leaves taken from (less taken from) =
  match taken {
    Zero ↦ Refl;
    Suc taken_rest ↦
      match from {
        Zero ↦ Proved;
        Suc from_rest ↦
          leaves_suc
            taken_rest
            from_rest
            (less taken_rest from_rest)
            (less_leaves taken_rest from_rest)
      }
  }

theorem leaves_suc
      (taken : Nat) (from : Nat) (rest : Option Nat)
    : leaves taken from rest → leaves (Suc taken) (Suc from) rest =
  match rest {
    None ↦ λ_. Proved;
    Some low ↦ λsame. cong Nat Nat from (add low taken) Suc same
  }

fn place_fits (value : Nat) (at : Place) : Prop =
  match at {
    MkPlace low carry ↦ Equal Nat value (add low (mul ten (carry_value carry)))
  }

theorem place_of_fits
      (value : Nat) (rest : Option Nat)
    : leaves ten value rest → place_fits value (place_of value rest) =
  match rest {
    None ↦ λ_. Refl;
    Some low ↦ λsame. same
  }

fn after (at : Place) (higher : List Nat) : List Nat =
  match at {
    MkPlace low next ↦ Cons Nat low (doubled next higher)
  }

theorem swap_right
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Nat (add (add a b) c) (add (add a c) b) =
  trans
    Nat
    (add (add a b) c)
    (add a (add b c))
    (add (add a c) b)
    (sym Nat (add a (add b c)) (add (add a b) c) ((proof assoc for add) a b c))
    (trans
      Nat
      (add a (add b c))
      (add a (add c b))
      (add (add a c) b)
      (cong Nat Nat (add b c) (add c b) (λx. add a x) ((proof comm for add) b c))
      ((proof assoc for add) a c b))

-- Both copies of a digit and of what stands above it.
theorem pair_up
      (a : Nat) (b : Nat)
    : Equal Nat (add (add a a) (add b b)) (add (add a b) (add a b)) =
  trans
    Nat
    (add (add a a) (add b b))
    (add (add (add a a) b) b)
    (add (add a b) (add a b))
    ((proof assoc for add) (add a a) b b)
    (trans
      Nat
      (add (add (add a a) b) b)
      (add (add (add a b) a) b)
      (add (add a b) (add a b))
      (cong Nat Nat (add (add a a) b) (add (add a b) a) (λx. add x b) (swap_right a a b))
      (sym
        Nat
        (add (add a b) (add a b))
        (add (add (add a b) a) b)
        ((proof assoc for add) (add a b) a b)))

fn doubles (digits : List Nat) (carry : Bool) : Prop =
  Equal
    Nat
    (digits_value (doubled carry digits))
    (add (add (digits_value digits) (digits_value digits)) (carry_value carry))

theorem after_value
      (value : Nat)
      (higher : List Nat)
      (above : (carry : Bool) → doubles higher carry)
      (at : Place)
    : place_fits value at
      → Equal Nat
        (digits_value (after at higher))
        (add value (mul ten (add (digits_value higher) (digits_value higher)))) =
  match at {
    MkPlace low next ↦
      λfits.
        let
          twice = add (digits_value higher) (digits_value higher);
          tens = mul ten twice;
          carried = mul ten (carry_value next)
        in
          trans
            Nat
            (add low (mul ten (digits_value (doubled next higher))))
            (add low (add tens carried))
            (add value tens)
            (cong
              Nat
              Nat
              (mul ten (digits_value (doubled next higher)))
              (add tens carried)
              (λx. add low x)
              (trans
                Nat
                (mul ten (digits_value (doubled next higher)))
                (mul ten (add twice (carry_value next)))
                (add tens carried)
                (cong
                  Nat
                  Nat
                  (digits_value (doubled next higher))
                  (add twice (carry_value next))
                  (λx. mul ten x)
                  (above next))
                (mul_add_distrib_r ten twice (carry_value next))))
            (trans
              Nat
              (add low (add tens carried))
              (add (add low tens) carried)
              (add value tens)
              ((proof assoc for add) low tens carried)
              (trans
                Nat
                (add (add low tens) carried)
                (add (add low carried) tens)
                (add value tens)
                (swap_right low tens carried)
                (cong
                  Nat
                  Nat
                  (add low carried)
                  value
                  (λx. add x tens)
                  (sym Nat value (add low carried) fits))))
  }

theorem doubled_value (digits : List Nat) : (carry : Bool) → doubles digits carry =
  match digits {
    Nil ↦
      λcarry.
        match carry {
          False ↦ Proved;
          True ↦ Proved
        };
    Cons digit higher ↦
      λcarry.
        let
          above = digits_value higher;
          tens = mul ten above;
          both = add digit digit;
          value = add both (carry_value carry)
        in
          trans
            Nat
            (digits_value (doubled carry (Cons Nat digit higher)))
            (add value (mul ten (add above above)))
            (add (add (add digit tens) (add digit tens)) (carry_value carry))
            (after_value
              value
              higher
              (doubled_value higher)
              (place value)
              (place_of_fits value (less ten value) (less_leaves ten value)))
            (trans
              Nat
              (add value (mul ten (add above above)))
              (add value (add tens tens))
              (add (add (add digit tens) (add digit tens)) (carry_value carry))
              (cong
                Nat
                Nat
                (mul ten (add above above))
                (add tens tens)
                (λx. add value x)
                (mul_add_distrib_r ten above above))
              (trans
                Nat
                (add value (add tens tens))
                (add (add both (add tens tens)) (carry_value carry))
                (add (add (add digit tens) (add digit tens)) (carry_value carry))
                (swap_right both (carry_value carry) (add tens tens))
                (cong
                  Nat
                  Nat
                  (add both (add tens tens))
                  (add (add digit tens) (add digit tens))
                  (λx. add x (carry_value carry))
                  (pair_up digit tens))))
  }

theorem twice_is_shifted
      (bits : BinPos)
    : Equal BinNat (bin_add (BinOf bits) (BinOf bits)) (BinOf (PosBit False bits)) =
  match bits {
    PosOne ↦ Refl;
    PosBit low high ↦
      match low {
        False ↦
          cong
            BinNat
            BinNat
            (bin_add (BinOf high) (BinOf high))
            (BinOf (PosBit False high))
            shift_even
            (twice_is_shifted high);
        True ↦
          cong
            BinNat
            BinNat
            (bin_add (BinOf high) (BinOf high))
            (BinOf (PosBit False high))
            shift_even_successor
            (twice_is_shifted high)
      }
  }

fn shift_even (n : BinNat) : BinNat =
  match n {
    BinZero ↦ BinZero;
    BinOf p ↦ BinOf (PosBit False p)
  }

fn shift_even_successor (n : BinNat) : BinNat = shift_even (bin_add (BinOf PosOne) n)

theorem digits_of_bits_value
      (bits : BinPos)
    : Equal Nat (digits_value (digits_of_bits bits)) (nat_of_bin (BinOf bits)) =
  match bits {
    PosOne ↦ Proved;
    PosBit low high ↦
      let
        above = digits_value (digits_of_bits high);
        half = nat_of_bin (BinOf high)
      in
        trans
          Nat
          (digits_value (doubled low (digits_of_bits high)))
          (add (add above above) (carry_value low))
          (nat_of_bin (BinOf (PosBit low high)))
          (doubled_value (digits_of_bits high) low)
          (trans
            Nat
            (add (add above above) (carry_value low))
            (add (nat_of_bin (BinOf (PosBit False high))) (carry_value low))
            (nat_of_bin (BinOf (PosBit low high)))
            (cong
              Nat
              Nat
              (add above above)
              (nat_of_bin (BinOf (PosBit False high)))
              (λx. add x (carry_value low))
              (trans
                Nat
                (add above above)
                (add half half)
                (nat_of_bin (BinOf (PosBit False high)))
                (cong Nat Nat above half (λx. add x x) (digits_of_bits_value high))
                (trans
                  Nat
                  (add half half)
                  (nat_of_bin (bin_add (BinOf high) (BinOf high)))
                  (nat_of_bin (BinOf (PosBit False high)))
                  (sym
                    Nat
                    (nat_of_bin (bin_add (BinOf high) (BinOf high)))
                    (add half half)
                    ((proof value for bin_add) (BinOf high) (BinOf high)))
                  (cong
                    BinNat
                    Nat
                    (bin_add (BinOf high) (BinOf high))
                    (BinOf (PosBit False high))
                    nat_of_bin
                    (twice_is_shifted high)))))
            (low_bit low high))
  }

theorem low_bit
      (low : Bool) (high : BinPos)
    : Equal Nat
        (add (nat_of_bin (BinOf (PosBit False high))) (carry_value low))
        (nat_of_bin (BinOf (PosBit low high))) =
  match low {
    False ↦ Refl;
    True ↦ Refl
  }
```

With `-h` the total goes to `human_size` as it is. That function is
specified below `2^64`, and a larger total is outside what this tool
claims.

## Output

One forest gives both the lines and the total: the walk's own with `-l`,
and otherwise the one `first_visits` keeps. A line is the size, a tab, the
label and a LF. By default only directories and operands have lines, with
`-a` every entry, and with `-s` only the operands.

The lines are gathered and written at the end, or before a message, so
that a message stands after the lines before it when both streams go to
the same place. After a lost line the walk's messages still come, as in GNU, and the
last message is `write error`.

```ken
proc report
      (options : Options) (walked : Walk Label FileKey)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match options {
    MkOptions rows powers total links ↦
      match links {
        True ↦ report_walk rows powers total walked;
        False ↦ report_walk rows powers total (first_visits Label FileKey same_file walked)
      }
  }

proc report_walk
      (rows : Rows) (powers : Bool) (total : Bool) (counted : Walk Label FileKey)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  print_lines
    rows
    powers
    (match total {
      False ↦ t "";
      True ↦ line powers (walk_total Label FileKey counted) (t "total")
    })
    (walk_lines Label FileKey counted)
    (t "")
    no_report

-- `pending` is the output not yet written, and `last` ends it.
proc print_lines
      (rows : Rows)
      (powers : Bool)
      (last : Bytes)
      (lines : List (WalkLine Label))
      (pending : Bytes)
      (seen : Report)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match lines {
    Nil ↦ put (bytes_concat pending last) seen (finish_without_reason ReadOnly b"du");
    Cons first rest ↦
      match said rows powers first {
        Line text ↦ print_lines rows powers last rest (bytes_concat pending text) seen;
        Problem message text ↦
          put
            pending
            seen
            (λbefore.
              host_bind
                ReadOnly
                Report
                ExitCode
                (complain ReadOnly b"du" message before)
                (print_lines rows powers last rest text))
      }
  }

-- What an entry gives: a line, or a message and the line after it. Either line may be
-- empty.
data Said = Line Bytes | Problem Bytes Bytes

fn said (rows : Rows) (powers : Bool) (entry : WalkLine Label) : Said =
  match entry {
    WalkRow depth is_directory size label ↦
      match label {
        Plain path ↦ Line (shown rows powers depth is_directory size path);
        Unread path message ↦ Problem message (shown rows powers depth is_directory size path);
        Absent message ↦ Problem message b""
      }
  }

-- The line for one entry, or nothing if its line is not selected.
fn shown
      (rows : Rows)
      (powers : Bool)
      (depth : Nat)
      (is_directory : Bool)
      (size : BinNat)
      (path : Bytes)
    : Bytes =
  match is_selected rows depth is_directory {
    True ↦ line powers size path;
    False ↦ t ""
  }

fn is_selected (rows : Rows) (depth : Nat) (is_directory : Bool) : Bool =
  match depth {
    Zero ↦ True;
    Suc _ ↦
      match rows {
        Directories ↦ is_directory;
        Everything ↦ True;
        Operands ↦ False
      }
  }

fn line (powers : Bool) (size : BinNat) (label : Bytes) : Bytes =
  bytes_concat
    (match powers {
      False ↦ size_text size;
      True ↦ human_size HumanIec size
    })
    (bytes_concat (t "\t") (bytes_concat label (t "\n")))

-- Writes to stdout, then runs `next`. Nothing follows if the reader of a pipe has gone.
-- `next` is a function so that what follows is built only after the write.
proc put
      (output : Bytes) (seen : Report) (next : Report → HostIO ReadOnly ExitCode)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  host_bind
    ReadOnly
    Sent
    ExitCode
    (put_piece ReadOnly b"du" losses_never_end output seen)
    (λsent.
      match sent {
        StillOpen later ↦ next later;
        RunEnds later ↦ finish ReadOnly b"du" later
      })
```

## Messages

The messages are GNU's:

- `du: cannot access NAME: REASON` for an entry that cannot be examined;
- `du: cannot read directory NAME: REASON` for a directory that cannot be
  opened, or whose first read fails;
- `du: NAME: REASON` for a directory whose later read fails.

In the first two NAME is always quoted, by `shell_escape_always_bytes` from
`Data.Text.ShellEscape`. In the third it is quoted only when it needs to be,
which is what `shell_escape_bytes` does.

REASON is the C library's text for the error, from
`Capability.System.ErrorText`. Ken's own refusals have no errno, and print
`Capability denied` and `Capability revoked`. The `ResourceError` cases that
are no host error print `Unrecognized error`.

```ken
fn cannot_access (path : Bytes) (why : IOError) : Bytes =
  about b"cannot access " (shell_escape_always_bytes path) (io_error_text why)

fn cannot_read (path : Bytes) (why : Bytes) : Bytes =
  about b"cannot read directory " (shell_escape_always_bytes path) why

fn stopped_reading (path : Bytes) (why : Bytes) : Bytes =
  about b"" (shell_escape_bytes path) why

fn about (what : Bytes) (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat what (bytes_concat name (bytes_concat (t ": ") why))

fn cause (failure : FileError) : IOError =
  match failure {
    MkFileError _ _ why ↦ why
  }

const file_too_large : Bytes = errno_text 27

const name_too_long : Bytes = errno_text 36

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every entry was examined and every line was written.
- **1:** An option was refused, and nothing was walked. Or an entry could not
  be examined or a directory could not be read, and stderr names each; the
  others were still reported. Or a write to stdout failed, and stderr ends with
  `du: write error`.

## Cost

The times are processor time under `ken run` from a debug build, measured on
a busy shared machine on 2026-12-22. Loading and checking the program takes
about 19 s before the first operand is looked at.

| Tree | Entries | Time |
| --- | --- | --- |
| largest in the test suite, with `-ab` | 121 | 72 s elapsed |
| by hand, with `-ab` | 256 | 59 s |
| by hand, with `-ab` | 1021 | 280 s |
| the same, with `-abl` | 1021 | 144 s |

All of these trees print what GNU prints. The walk itself costs about 0.12 s
an entry. The difference between the last two rows is `first_visits`, which
looks each identity up in a list and so takes time quadratic in the number of
entries (`spec/50-stdlib/91-apparent-usage.md` section 5). `-l` skips it.

## Divergences from GNU du

- **Apparent sizes only.** GNU reports disk blocks unless `-b` or
  `--apparent-size` is given. The tool does not read the allocated block
  count that `metadata_blocks` gives, so it refuses the run with `du: only apparent
  sizes are supported, with -b or with -h --apparent-size` and exit 1.
- **`--apparent-size` needs a unit.** Without `-b` or `-h` GNU prints apparent
  sizes in blocks of 1024 bytes. The tool refuses that in the same words.
- **No other options.** GNU's other options are refused by name, such as `du:
  unsupported option '-x'`, with exit 1.
- **`--help` and `--version`** print this tool's own text.
- **One wrong option is reported.** GNU goes on after it and reports each one before
  the `Try` line. The tool stops at the first, as GNU does in other tools. With one
  wrong option both say the same.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits with 1. Neither prints anything about it.
- **A closed standard output** takes every line, with exit 0. GNU prints
  `write error: Bad file descriptor` and exits 1.
- **Totals of `2^64` bytes and more.** GNU prints `Infinity` where the tool
  prints the sum with `-b`. With `-h` such a total is outside what
  `human_size` specifies, and GNU again prints `Infinity`.
- **Depth.** A directory 4096 or more levels below its operand is reported as
  unread. GNU reads it.
- **Nothing is printed before the walk ends.** GNU prints as it walks. The
  bytes on each stream are the same.

## Authoring findings

- **The label type carries the diagnostics.** `ApparentUsage` never looks at
  a label, so a label may be a message. That puts each message in its place
  in the output, and lets `first_visits` drop the message of a directory it
  drops, without a second pass or a rule of the tool's own.
- **An entry without an identity is a ready-made carrier.** `None` is never
  matched and never recorded, so a missing operand can stand in the forest as
  a file of zero bytes without hiding anything or being hidden.
- **Children are gathered newest first.** `Walk` holds the next sibling in
  each entry, so it is built from the last entry back. The gathered list is
  already in that order, and `forest` needs no reversal. Only the operands do.
- **`file_metadata` decides, not `DirEntry`.** The kind in a `DirEntry` would
  save nothing: every entry needs its size and identity, and an operand has
  no `DirEntry`.
- **No catalog module spells a `BinNat` in decimal.** `bin_of_digits` reads
  the digits and has a value law, but nothing goes the other way:
  `render_decimal` takes an `Int` and has no law about its value, and the
  renderer in `Protocol.Http1.Message` takes a unary `Nat`. `digits_of` and its
  law are written here, and belong in `Data.Numeric.Binary`.
