# `du`: report the bytes a tree holds

`du` walks each FILE and prints what GNU `du` prints for apparent sizes
with `LC_ALL=C` set: one line for each directory below an operand and one
for the operand itself, each with the total of the files under it. Run it
from the directory whose contents it may see:

```sh
ken run examples/du/du.ken.md -- -b [-acls] [FILE]...
ken run examples/du/du.ken.md -- -h --apparent-size [-acls] [FILE]...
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

The program declares `program capabilities FS APartial`. The filesystem
capability is scoped to the working directory. `du` first walks every
operand into one forest and then prints the forest's lines, so nothing is
printed before the walk ends.

```ken
program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata, withDirectory)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.IO (readDirectoryBatch)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError)

import Core.Classes.LawfulClasses
  (DecEq, DecEq_instance_Bytes, DecEq_instance_Int, DecEq_instance_Pair)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append)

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
  (BinPos, PosOne, PosBit, BinNat, BinZero, BinOf, bin_add, bin_of_digits, nat_of_bin)

import Data.Numeric.Nat.Arithmetic (add, mul, mul_add_distrib_r)

import Data.Text.HumanSize (HumanIec, human_size)

import Data.Text.ShellEscape (shell_escape_body, shell_escape_bytes, shell_escape_double)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv _ _ ↦
          match invocation argv {
            Usage ↦ refuse (t "usage: du (-b | -h --apparent-size) [-acls] [FILE]...");
            Conflict ↦
              refuse
                (t
                  "du: cannot both summarize and show all entries\nTry 'du --help' for more information.");
            Run options operands ↦ du cap options operands
          }
      }
  }

proc du
      (cap : Cap APartial) (options : Options) (operands : List Bytes)
    : HostIO APartial ExitCode
    visits [FS, Console] =
  host_bind
    APartial
    (List Visited)
    ExitCode
    (visit_operands cap operands (Nil Visited))
    (λfound. report options (forest found (WalkEnd Label FileKey)))

proc refuse (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    Unit
    ExitCode
    (say_error message)
    (λ_. host_pure APartial ExitCode (ExitCode.Failure 1))
```

## Options and operands

As in GNU `du`, options may stand before or after the operands, letters
may be clustered, `--` ends the options, and a lone `-` is an operand.

- `-b` or `--bytes` selects apparent sizes, in bytes.
- `--apparent-size` selects apparent sizes and leaves the unit alone.
- `-h` selects sizes in powers of 1024. The later of `-b` and `-h` sets the
  unit, so `-bh` prints `1.5K` and `-hb` prints `1500`.
- `-a` prints a line for every entry, and `-s` only for the operands. Both
  together are refused with GNU's message.
- `-c` adds a line with the total of all operands.
- `-l` counts an entry again each time the walk meets it.

A run must ask for apparent sizes and name a unit. Any other option, and a
run without those two, prints the usage line and exits 1.

```ken
data SizeUnit = NoUnit | InBytes | InPowers

data Rows = Directories | Everything | Operands

-- Whether sizes are apparent, the unit, then -a, -s, -c and -l.
data Choices = MkChoices Bool SizeUnit Bool Bool Bool Bool

-- What a run prints: the rows, whether the unit is powers of 1024, whether
-- there is a total line, and whether repeated entries count again.
data Options = MkOptions Rows Bool Bool Bool

data Invocation = Usage | Conflict | Run Options (List Bytes)

data Argument = Operand | EndOfOptions | Bundle (List UInt8) | Word

const no_choices : Choices = MkChoices False NoUnit False False False False

fn invocation (argv : List Bytes) : Invocation = scan argv no_choices (Nil Bytes)

-- `operands` holds the operands so far, newest first.
fn scan (arguments : List Bytes) (chosen : Choices) (operands : List Bytes) : Invocation =
  match arguments {
    Nil ↦ settled chosen (in_order Bytes operands (Nil Bytes));
    Cons first rest ↦
      match argument (bytes_to_list first) {
        Operand ↦ scan rest chosen (Cons Bytes first operands);
        EndOfOptions ↦ settled chosen (in_order Bytes operands rest);
        Bundle letters ↦
          match with_letters letters chosen {
            None ↦ Usage;
            Some more ↦ scan rest more operands
          };
        Word ↦
          match with_word first chosen {
            None ↦ Usage;
            Some more ↦ scan rest more operands
          }
      }
  }

fn argument (raw : List UInt8) : Argument =
  match raw {
    Nil ↦ Operand;
    Cons first rest ↦
      match is_byte first (45 : Int) {
        False ↦ Operand;
        True ↦
          match rest {
            Nil ↦ Operand;
            Cons second more ↦
              match is_byte second (45 : Int) {
                False ↦ Bundle rest;
                True ↦
                  match more {
                    Nil ↦ EndOfOptions;
                    Cons _ _ ↦ Word
                  }
              }
          }
      }
  }

fn with_word (word : Bytes) (chosen : Choices) : Option Choices =
  match chosen {
    MkChoices _ unit all summary total links ↦
      match (DecEq_instance_Bytes).eq word (t "--bytes") {
        True ↦ Some Choices (MkChoices True InBytes all summary total links);
        False ↦
          match (DecEq_instance_Bytes).eq word (t "--apparent-size") {
            True ↦ Some Choices (MkChoices True unit all summary total links);
            False ↦ None Choices
          }
      }
  }

fn with_letters (letters : List UInt8) (chosen : Choices) : Option Choices =
  match letters {
    Nil ↦ Some Choices chosen;
    Cons letter rest ↦
      match with_letter (uint8_to_int letter) chosen {
        None ↦ None Choices;
        Some more ↦ with_letters rest more
      }
  }

-- The codes are those of `b`, `h`, `a`, `s`, `c` and `l`.
fn with_letter (letter : Int) (chosen : Choices) : Option Choices =
  match chosen {
    MkChoices apparent unit all summary total links ↦
      match eq_int letter (98 : Int) {
        True ↦ Some Choices (MkChoices True InBytes all summary total links);
        False ↦
          match eq_int letter (104 : Int) {
            True ↦ Some Choices (MkChoices apparent InPowers all summary total links);
            False ↦
              match eq_int letter (97 : Int) {
                True ↦ Some Choices (MkChoices apparent unit True summary total links);
                False ↦
                  match eq_int letter (115 : Int) {
                    True ↦ Some Choices (MkChoices apparent unit all True total links);
                    False ↦
                      match eq_int letter (99 : Int) {
                        True ↦ Some Choices (MkChoices apparent unit all summary True links);
                        False ↦
                          match eq_int letter (108 : Int) {
                            True ↦
                              Some Choices (MkChoices apparent unit all summary total True);
                            False ↦ None Choices
                          }
                      }
                  }
              }
          }
      }
  }

-- With no operand the operand is the working directory.
fn settled (chosen : Choices) (operands : List Bytes) : Invocation =
  match chosen {
    MkChoices apparent unit all summary total links ↦
      match rows_chosen all summary {
        None ↦ Conflict;
        Some rows ↦
          match apparent {
            False ↦ Usage;
            True ↦
              match unit {
                NoUnit ↦ Usage;
                InBytes ↦ Run (MkOptions rows False total links) (or_here operands);
                InPowers ↦ Run (MkOptions rows True total links) (or_here operands)
              }
          }
      }
  }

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

-- The items of `newest`, which holds them newest first, in front of `later`.
fn in_order (a : Type) (newest : List a) (later : List a) : List a =
  match newest {
    Nil ↦ later;
    Cons item older ↦ in_order a older (Cons a item later)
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
      (cap : Cap APartial) (operands : List Bytes) (found : List Visited)
    : HostIO APartial (List Visited)
    visits [FS] =
  match operands {
    Nil ↦ host_pure APartial (List Visited) found;
    Cons operand rest ↦
      host_bind
        APartial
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
      (cap : Cap APartial) (operand : Bytes)
    : HostIO APartial Visited
    visits [FS] =
  match bytes_to_list operand {
    Nil ↦ host_pure APartial Visited (absent (t "du: invalid zero-length file name"));
    Cons first rest ↦
      visit cap depth_bound (list_to_bytes (one_slash_at_end (Cons UInt8 first rest)))
  }

-- The octets, with the slashes at the end written as one.
fn one_slash_at_end (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons octet rest ↦
      match all_slashes octets {
        True ↦ Cons UInt8 octet (Nil UInt8);
        False ↦ Cons UInt8 octet (one_slash_at_end rest)
      }
  }

fn all_slashes (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ True;
    Cons octet rest ↦
      match is_byte octet (47 : Int) {
        False ↦ False;
        True ↦ all_slashes rest
      }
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
        Nil ↦ is_byte octet (47 : Int);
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
      (cap : Cap APartial) (levels : Nat) (path : Bytes)
    : HostIO APartial Visited
    visits [FS] =
  host_bind
    APartial
    (Result FileError FileMetadata)
    Visited
    (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap path))
    (λobserved.
      match observed {
        Err failure ↦ host_pure APartial Visited (absent (cannot_access path (cause failure)));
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

fn leaf (path : Bytes) (metadata : FileMetadata) : HostIO APartial Visited =
  host_pure
    APartial
    Visited
    (File (Plain path) (size_of_int (metadata_size metadata)) (metadata_key metadata))

proc visit_directory
      (cap : Cap APartial) (levels : Nat) (path : Bytes) (key : Option FileKey)
    : HostIO APartial Visited
    visits [FS] =
  match levels {
    Zero ↦
      host_pure
        APartial
        Visited
        (directory
          path
          key
          (Some Bytes (cannot_read path (t "File name too long")))
          (Nil Visited));
    Suc fewer ↦
      host_bind
        APartial
        Listing
        Visited
        (list_directory cap path)
        (λlisting.
          match listing {
            MkListing names problem ↦
              host_bind
                APartial
                (List Visited)
                Visited
                (visit_children cap fewer (child_prefix path) names (Nil Visited))
                (λchildren. host_pure APartial Visited (directory path key problem children))
          })
  }

proc visit_children
      (cap : Cap APartial)
      (levels : Nat)
      (prefix : Bytes)
      (names : List Bytes)
      (found : List Visited)
    : HostIO APartial (List Visited)
    visits [FS] =
  match names {
    Nil ↦ host_pure APartial (List Visited) found;
    Cons name rest ↦
      host_bind
        APartial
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

`readDirectoryBatch` returns the entries from one kernel `getdents64` fill
of at most 32768 bytes of records, without `.` and `..`, until it returns
`DirectoryEnd` (`spec/30-surface/38-ffi-io.md` section 1.14.2). A record is
19 bytes, then the name and a NUL, rounded up to a multiple of 8, so 120
entries with 255-byte names hold 33600 bytes and need a second batch. The
tests report such a directory. Every name is kept, in the order the batches
return, which is also the order GNU prints. The directory is closed before
its children are visited, so the walk holds one directory open at a time.

A directory that cannot be read has GNU's two messages. If it cannot be
opened, or its first batch fails, the message is `cannot read directory`.
If a later batch fails, the names so far are still walked and counted, and
the message is only the directory's name and the reason.

A failed close loses nothing, and GNU does not report it. The names
therefore return through `ResourceBodyErr`: `withDirectory` keeps a body's
error beside a release error, but drops a body's value.

The loop counts down a `Nat`, as in `ls`. Each batch has at least one
entry, so only a directory of more than 65536 batches is cut short, and it
is reported.

```ken
-- The names, in order, and the message if they are not all.
data Listing = MkListing (List Bytes) (Option Bytes)

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

const batch_bound : Nat = mul (mul four four) (mul sixty_four sixty_four)

proc list_directory (cap : Cap APartial) (path : Bytes) : HostIO APartial Listing visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Listing Listing))
    Listing
    (withDirectory APartial Listing Listing cap path (λdir. read_first path dir))
    (λopened.
      host_pure
        APartial
        Listing
        (match opened {
          Err failure ↦ unlisted path (reason (cause failure));
          Ok bracket ↦
            match bracket {
              ResourceBracketOk listing ↦ listing;
              ResourceBracketBodyError listing ↦ listing;
              ResourceBracketReleaseError failure ↦ unlisted path (resource_reason failure);
              ResourceBracketBodyAndReleaseError listing _ ↦ listing
            }
        }))

fn unlisted (path : Bytes) (why : Bytes) : Listing =
  MkListing (Nil Bytes) (Some Bytes (cannot_read path why))

fn listed (listing : Listing) : HostIO APartial (ResourceBodyResult Listing Listing) =
  host_pure
    APartial
    (ResourceBodyResult Listing Listing)
    (ResourceBodyErr Listing Listing listing)

proc read_first
      (path : Bytes) (dir : DirectoryHandle)
    : HostIO APartial (ResourceBodyResult Listing Listing)
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError DirectoryProgress)
    (ResourceBodyResult Listing Listing)
    (readDirectoryBatch APartial dir)
    (λread.
      match read {
        Err failure ↦ listed (unlisted path (resource_reason failure));
        Ok progress ↦
          match progress {
            DirectoryProgress.DirectoryEnd ↦ listed (MkListing (Nil Bytes) (None Bytes));
            DirectoryProgress.DirectoryEntries entries ↦
              read_more path dir batch_bound (with_names entries (Nil Bytes))
          }
      })

-- `names` holds the names so far, newest first.
proc read_more
      (path : Bytes) (dir : DirectoryHandle) (batches : Nat) (names : List Bytes)
    : HostIO APartial (ResourceBodyResult Listing Listing)
    visits [FS] =
  match batches {
    Zero ↦ listed (stopped path names (t "File too large"));
    Suc fewer ↦
      host_bind
        APartial
        (Result ResourceError DirectoryProgress)
        (ResourceBodyResult Listing Listing)
        (readDirectoryBatch APartial dir)
        (λread.
          match read {
            Err failure ↦ listed (stopped path names (resource_reason failure));
            Ok progress ↦
              match progress {
                DirectoryProgress.DirectoryEnd ↦
                  listed (MkListing (in_order Bytes names (Nil Bytes)) (None Bytes));
                DirectoryProgress.DirectoryEntries entries ↦
                  read_more path dir fewer (with_names entries names)
              }
          })
  }

fn stopped (path : Bytes) (names : List Bytes) (why : Bytes) : Listing =
  MkListing (in_order Bytes names (Nil Bytes)) (Some Bytes (stopped_reading path why))

fn with_names (entries : List DirEntry) (names : List Bytes) : List Bytes =
  match entries {
    Nil ↦ names;
    Cons entry rest ↦
      match entry {
        DirEntry.MkDirEntry name _ ↦ with_names rest (Cons Bytes name names)
      }
  }
```

## Numbers

The host reports a size as an `Int`, and `ApparentUsage` totals `BinNat`s.
`size_of_int` goes through the decimal digits, which `bin_of_digits` reads
back by its value law, and builds no unary `Nat`.

`render_decimal` is specified only below `10^16`, and from `10^17` it prints
wrong digits. A file can report more than that, so `decimal` renders a larger
size in two parts: the quotient by `10^16`, and the remainder padded with
zeros to sixteen digits. That covers every number below `10^32`, and the
host reports a size in 64 bits.

```ken
fn size_of_int (size : Int) : BinNat = bin_of_digits (bytes_to_list (decimal size))

const ten_to_16 : Int = (10000000000000000 : Int)

fn decimal (value : Int) : Bytes =
  match leq_int ten_to_16 value {
    False ↦ digits value;
    True ↦
      bytes_concat (digits (div_int value ten_to_16)) (sixteen_digits (mod_int value ten_to_16))
  }

-- `value` is below 10^16. The leading 1 of 10^16 + value holds its zeros,
-- so the upper and lower eight digits are rendered apart and each loses
-- that 1.
fn sixteen_digits (value : Int) : Bytes =
  bytes_concat (eight_digits (div_int value ten_to_8)) (eight_digits (mod_int value ten_to_8))

const ten_to_8 : Int = (100000000 : Int)

fn eight_digits (value : Int) : Bytes =
  match bytes_to_list (digits (add_int ten_to_8 value)) {
    Nil ↦ t "";
    Cons _ rest ↦ list_to_bytes rest
  }

fn digits (value : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal value))
```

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
the same place. A failed write ends the run.

```ken
proc report
      (options : Options) (walked : Walk Label FileKey)
    : HostIO APartial ExitCode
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
    : HostIO APartial ExitCode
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
    False

-- `pending` is the output not yet written, and `last` ends it.
proc print_lines
      (rows : Rows)
      (powers : Bool)
      (last : Bytes)
      (lines : List (WalkLine Label))
      (pending : Bytes)
      (failed : Bool)
    : HostIO APartial ExitCode
    visits [Console] =
  match lines {
    Nil ↦ put (bytes_concat pending last) (λ_. finish failed);
    Cons first rest ↦
      match first {
        WalkRow depth is_directory size label ↦
          match label {
            Plain path ↦
              print_lines
                rows
                powers
                last
                rest
                (bytes_concat pending (shown rows powers depth is_directory size path))
                failed;
            Unread path message ↦
              put
                pending
                (λ_.
                  host_bind
                    APartial
                    Unit
                    ExitCode
                    (say_error message)
                    (λ_.
                      print_lines
                        rows
                        powers
                        last
                        rest
                        (shown rows powers depth is_directory size path)
                        True));
            Absent message ↦
              put
                pending
                (λ_.
                  host_bind
                    APartial
                    Unit
                    ExitCode
                    (say_error message)
                    (λ_. print_lines rows powers last rest (t "") True))
          }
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

-- Writes to stdout, then runs `next`. Empty output is not written. `next`
-- is a function so that what follows is built only after the write.
proc put
      (output : Bytes) (next : Unit → HostIO APartial ExitCode)
    : HostIO APartial ExitCode
    visits [Console] =
  match eq_int (bytes_length output) (0 : Int) {
    True ↦ next MkUnit;
    False ↦
      host_bind
        APartial
        (Result IOError Unit)
        ExitCode
        (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout output))
        (λwritten.
          match written {
            Err _ ↦ refuse (t "du: write error");
            Ok _ ↦ next MkUnit
          })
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

fn finish (failed : Bool) : HostIO APartial ExitCode =
  host_pure
    APartial
    ExitCode
    (match failed {
      True ↦ ExitCode.Failure 1;
      False ↦ ExitCode.Success
    })
```

## Messages

The messages are GNU's:

- `du: cannot access NAME: REASON` for an entry that cannot be examined;
- `du: cannot read directory NAME: REASON` for a directory that cannot be
  opened, or whose first read fails;
- `du: NAME: REASON` for a directory whose later read fails.

In the first two NAME is always quoted, from the public parts of
`Data.Text.ShellEscape`: in double quotes when `shell_escape_double` holds,
and otherwise in single quotes with the body `shell_escape_body` writes. In
the third it is quoted only when it needs to be, which is what
`shell_escape_bytes` does.

REASON is the C library's text for the error, with three exceptions.
`CapabilityDenied` and `Revoked` are Ken's refusals with no errno of their
own. `Other` carries an errno the tool does not map, and prints
`Unrecognized error`, as do the `ResourceError` cases that are no host
error.

```ken
fn cannot_access (path : Bytes) (why : IOError) : Bytes =
  about (t "du: cannot access ") (quoted path) (reason why)

fn cannot_read (path : Bytes) (why : Bytes) : Bytes =
  about (t "du: cannot read directory ") (quoted path) why

fn stopped_reading (path : Bytes) (why : Bytes) : Bytes =
  about (t "du: ") (shell_escape_bytes path) why

fn about (what : Bytes) (name : Bytes) (why : Bytes) : Bytes =
  bytes_concat what (bytes_concat name (bytes_concat (t ": ") why))

fn quoted (name : Bytes) : Bytes =
  let octets =
    bytes_to_list name
  in
    list_to_bytes
      (match shell_escape_double octets {
        True ↦
          Cons
            UInt8
            (34 : UInt8)
            (list_append UInt8 octets (Cons UInt8 (34 : UInt8) (Nil UInt8)));
        False ↦ Cons UInt8 (39 : UInt8) (shell_escape_body False octets)
      })

fn cause (failure : FileError) : IOError =
  match failure {
    MkFileError _ _ why ↦ why
  }

fn resource_reason (failure : ResourceError) : Bytes =
  match failure {
    ResourceError.ResourceHostIO why ↦ reason why;
    ResourceError.Closed ↦ t "Unrecognized error";
    ResourceError.MalformedResource ↦ t "Unrecognized error";
    ResourceError.RightNotHeld _ _ ↦ t "Unrecognized error";
    ResourceError.ReleaseFailed _ _ why ↦ reason why;
    ResourceError.ResourceKindMismatch _ _ ↦ t "Unrecognized error";
    ResourceError.BufferLimit ↦ t "Unrecognized error";
    ResourceError.AllocationFailed ↦ t "Unrecognized error";
    ResourceError.InvalidOffset ↦ t "Unrecognized error";
    ResourceError.InvalidBounds ↦ t "Unrecognized error";
    ResourceError.NoProgress ↦ t "Unrecognized error";
    ResourceError.MappingLimit ↦ t "Unrecognized error"
  }

fn reason (why : IOError) : Bytes =
  match why {
    IOError.NotFound ↦ t "No such file or directory";
    IOError.NotDirectory ↦ t "Not a directory";
    IOError.PermissionDenied ↦ t "Permission denied";
    IOError.CapabilityDenied ↦ t "Capability denied";
    IOError.BrokenPipe ↦ t "Broken pipe";
    IOError.Interrupted ↦ t "Interrupted system call";
    IOError.AlreadyExists ↦ t "File exists";
    IOError.InvalidInput ↦ t "Invalid argument";
    IOError.IsDirectory ↦ t "Is a directory";
    IOError.NotEmpty ↦ t "Directory not empty";
    IOError.Unsupported ↦ t "Operation not supported";
    IOError.Revoked ↦ t "Capability revoked";
    IOError.Other _ ↦ t "Unrecognized error"
  }

fn is_byte (octet : UInt8) (code : Int) : Bool = eq_int (uint8_to_int octet) code

fn t (text : String) : Bytes = bytes_encode text
```

## Exit codes

- **0:** Every entry was examined and every line was written.
- **1:** An option was refused, and nothing was walked. Or an entry could not
  be examined or a directory could not be read, and stderr names each; the
  others were still reported. Or a write to stdout failed, and stderr is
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
  count that `metadata_blocks` gives, so it prints its usage line.
- **`--apparent-size` needs a unit.** Without `-b` or `-h` GNU prints apparent
  sizes in blocks of 1024 bytes. The tool prints its usage line.
- **No other options.** Every option that is not listed above, including
  GNU's long names for `-h`, `-a`, `-s`, `-c` and `-l` and its shortened long
  names, prints the usage line and exits 1.
- **Only paths under the working directory.** An absolute operand, and one
  with a `..` anywhere in it, prints `du: cannot access NAME: Capability
  denied`, where GNU reports it.
- **Links before the last component.** An operand that goes through a
  symbolic link, or that ends in one followed by a slash, is refused the same
  way. GNU follows the link. A link that is the last component is reported as
  itself, as in GNU.
- **Totals of `2^64` bytes and more.** GNU prints `Infinity` where the tool
  prints the sum with `-b`. With `-h` such a total is outside what
  `human_size` specifies, and GNU again prints `Infinity`.
- **Depth.** A directory 4096 or more levels below its operand is reported as
  unread. GNU reads it.
- **Reasons.** An error that `IOError` does not name, such as EIO, prints
  `Unrecognized error`, where GNU prints the C library's text.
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
  already in that order, and `forest` needs no reversal. The names do, and
  the catalog's `reverse` appends at every step, so `in_order` reverses with
  an accumulator.
- **`file_metadata` decides, not `DirEntry`.** The kind in a `DirEntry` would
  save nothing: every entry needs its size and identity, and an operand has
  no `DirEntry`.
- **No catalog module spells a `BinNat` in decimal.** `bin_of_digits` reads
  the digits and has a value law, but nothing goes the other way for a number
  of any size: `render_decimal` is bounded, and the renderer in
  `Protocol.Http1.Message` takes a unary `Nat`. `digits_of` and its law are
  written here, and belong in `Data.Numeric.Binary`.
