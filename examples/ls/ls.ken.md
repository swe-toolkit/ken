# `ls`: list directory contents

`ls [OPTION]... [FILE]...` prints what GNU `ls` 9.7 prints when standard output
is not a terminal, `LC_ALL=C` is set and the zone is UTC. Each FILE is a file or
a directory under the working directory. Run it from the directory whose
contents it may see:

```sh
ken run examples/ls/ls.ken.md -- [OPTION]... [FILE]...
```

Every entry has its own line. The options choose the entries, put them in order
and describe them, and `--help` lists them. Columns and colours are not here
yet: `-C`, `-x`, `-m`, `--color` and a few more are [refused by
name](#divergences-from-gnu-ls).

FILEs that are no directories come first, then each directory with the names in
it. With more than one FILE, a directory's listing goes under a `NAME:` header,
after a blank line if something was printed before it. With no FILE, the tool
lists the working directory.

## Contents

1. [The program](#the-program)
2. [Options](#options)
3. [What was asked for](#what-was-asked-for)
4. [Sizes](#sizes)
5. [Times](#times)
6. [Which entries](#which-entries)
7. [Patterns](#patterns)
8. [Operands](#operands)
9. [A directory](#a-directory)
10. [Looking at an entry](#looking-at-an-entry)
11. [Order](#order)
12. [Lines](#lines)
13. [Owners](#owners)
14. [Names](#names)
15. [Output and exit codes](#output-and-exit-codes)
16. [Divergences from GNU ls](#divergences-from-gnu-ls)
17. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS APartial FollowWithinScope`. The
filesystem capability is scoped to the working directory, a link that stays
there is followed, and opening a directory for reading needs `Enumerate`, which
`APartial` holds. The names of users and groups come from the system, and the
clock tells which files are recent.

`main` reads the options, then what the environment says, and ends the run at
the first thing that it cannot accept.

```ken
program capabilities FS APartial FollowWithinScope

import Algorithm.Sorting.Comparators (Total, Transitive, by_key, then_by, turned)

import Algorithm.Sorting.MergeSort (merge_sort, merge_sort_agrees)

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (file_metadata, read_link, withDirectory)

import Capability.Filesystem.Path.Posix (MkPath, path_render)

import Capability.Filesystem.Path.Resolve
  (AllPresent, Answer, CannotTell, Fails, Follow, Name, Resolved, job_in, resolve, segments_of)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Environment (environment_value)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_fs, host_pure)

import Capability.Process.Options
  (Ending,
    Given,
    GivenLetter,
    GivenLong,
    GivenOperand,
    MayTake,
    MkValuedName,
    MustTake,
    NoValue,
    OwnText,
    Refusal,
    RefusalWith,
    Takes,
    ValuedName,
    first_operand_ends,
    invalid_letter,
    misuse,
    read_valued_arguments)

import Capability.System.Accounts (AccountKind, OfGroup, OfUser, name_of)

import Capability.System.ErrorText
  (LostOutput,
    NoneLost,
    after_message,
    after_write,
    errno_text,
    io_error_errno,
    io_error_text,
    is_printable,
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
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError,
    resourceMetadata,
    withResource)

import Capability.Time.WallClock (wall_now)

import Core.Classes.LawfulClasses
  (IsTrue, bool_and, bool_not, bool_or, bytes_deceq_eq, bytes_ord_leq)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived
  (Perm, count, filter, is_sorted, list_append, map, reverse, sort)

import Data.Collections.List (length)

import Data.Filesystem.Metadata
  (metadata_accessed,
    metadata_blocks,
    metadata_born,
    metadata_changed,
    metadata_device_major,
    metadata_device_minor,
    metadata_group,
    metadata_inode,
    metadata_kind,
    metadata_links,
    metadata_mode,
    metadata_modified,
    metadata_owner,
    metadata_size,
    metadata_special_major,
    metadata_special_minor)

import Data.Filesystem.ModeText
  (MkModeBits, MkModeTriple, ModeBits, ModeTriple, mode_bits_from_int, mode_symbolic)

import Data.Numeric.Binary (int_to_bin)

import Data.Numeric.Nat.Arithmetic (add, mul)

import Data.Text.HumanSize (HumanIec, HumanScale, HumanSi, human_size)

import Data.Text.OperandQuote (quote_operand_byte, quote_operand_bytes)

import Data.Text.ShellEscape
  (shell_escape_always_bytes,
    shell_escape_bytes,
    shell_escape_double,
    shell_escape_needs_quote,
    shell_escape_operand_needs_quote)

import Data.Text.VersionOrder (version_key, version_key_leq)

import Data.Time.TimeFormat
  (Day,
    Format,
    day_number,
    day_numbered,
    format_moment,
    format_problems,
    moment,
    moment_in,
    number_of,
    read_format)

proc main
      (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS, System, Clock, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv environment _ ↦
          match asked_for environment argv {
            Err ending ↦ end_early ending;
            Ok how ↦
              host_bind
                APartial
                Run
                ExitCode
                (warn (warnings_of how) fresh_run)
                (λrun. list_operands cap how run)
          }
      }
  }
```

## Options

`Capability.Process.Options` goes through the arguments, and `after_option` says
what each one changes. Of options that ask for the same thing the last one
counts.

```ken
-- Which names that begin with a dot are listed: none, all but `.` and `..`, or all.
data Dots = NoDots | NotTheTwo | AllDots

-- Which links stand for what they lead to: none, operands that lead to a directory, operands,
-- or all.
data LinkRule = NoLinks | GivenDirectories | GivenLinks | AllLinks

data Key = ByName | ByTime | BySize | ByVersion | ByExtension | ByWidth | AsListed

data Stamp = Written | LastRead | Changed | Made

-- What stands before a name. `Long` is the long format. Without it only `Inode` and `Blocks`
-- count.
data Column = Long | Owner | Group | Author | Numeric | Inode | Blocks

-- What follows a name: nothing, `/` for a directory, or a sign for its kind, for `AllMarks`
-- also `*` for a program.
data Mark = NoMark | Slashes | KindMarks | AllMarks

data Quoting =
  Literal
  | Shell
  | ShellAlways
  | ShellEscape
  | ShellEscapeAlways
  | CStyle
  | CIfNeeded
  | Escape
  | LocaleStyle

-- A size is counted in units of so many octets, with this after the number, or written with
-- the power that fits it.
data SizeUnit = Units Int Bytes | Powers HumanScale

-- The changes that an option can make to each part of the settings.
data ChoiceChange =
  ListDots Dots
  | Ignoring Bytes
  | Hiding Bytes
  | Following LinkRule
  | Recursively
  | AsThemselves

data SortingChange = OrderedBy Key | ByStamp Stamp | Backwards | DirectoriesFirst

data NamingChange = MarkedWith Mark | QuotedWith Quoting | ControlsHidden Bool | EndedByZero

data SizingChange = SizedIn SizeUnit | InKibibytes | TimesLike Bytes

data Change =
  OfChoice ChoiceChange
  | OfSorting SortingChange
  | OfColumn Column Bool
  | OfNaming NamingChange
  | OfSizing SizingChange

-- The dots, the patterns of -I and of --hide, which links are followed if an option says it,
-- -R and -d.
data Choice = MkChoice Dots (List Bytes) (List Bytes) (Option LinkRule) Bool Bool

-- The key and the time if an option says them, -r, and --group-directories-first.
data Sorting = MkSorting (Option Key) (Option Stamp) Bool Bool

-- Whether each column is there, in the order of `Column`.
data Columns = MkColumns Bool Bool Bool Bool Bool Bool Bool

-- The mark, the quoting if an option says it, whether control octets are hidden, and what ends
-- a line.
data Naming = MkNaming Mark (Option Quoting) Bool Bytes

-- The unit and the style of the times if an option says them, and -k.
data Sizing = MkSizing (Option SizeUnit) Bool (Option Bytes)

-- The operands are held newest first.
data Settings = MkSettings Choice Sorting Columns Naming Sizing (List Bytes)

const no_settings : Settings =
  MkSettings
    (MkChoice NoDots (Nil Bytes) (Nil Bytes) (None LinkRule) False False)
    (MkSorting (None Key) (None Stamp) False False)
    (MkColumns False True True False False False False)
    (MkNaming NoMark (None Quoting) False b"\n")
    (MkSizing (None SizeUnit) False (None Bytes))
    (Nil Bytes)

fn all_changed (seen : Settings) (changes : List Change) : Settings =
  match changes {
    Nil ↦ seen;
    Cons first rest ↦ all_changed (changed seen first) rest
  }

fn changed (seen : Settings) (change : Change) : Settings =
  match seen {
    MkSettings choice sorting columns naming sizing operands ↦
      match change {
        OfChoice made ↦
          MkSettings (choice_changed choice made) sorting columns naming sizing operands;
        OfSorting made ↦
          MkSettings choice (sorting_changed sorting made) columns naming sizing operands;
        OfColumn column shown ↦
          MkSettings
            choice
            sorting
            (column_changed columns column shown)
            naming
            sizing
            operands;
        OfNaming made ↦
          MkSettings choice sorting columns (naming_changed naming made) sizing operands;
        OfSizing made ↦
          MkSettings choice sorting columns naming (sizing_changed sizing made) operands
      }
  }

fn choice_changed (choice : Choice) (made : ChoiceChange) : Choice =
  match choice {
    MkChoice dots ignored hidden follow recursive themselves ↦
      match made {
        ListDots now ↦ MkChoice now ignored hidden follow recursive themselves;
        Ignoring pattern ↦
          MkChoice dots (Cons Bytes pattern ignored) hidden follow recursive themselves;
        Hiding pattern ↦
          MkChoice dots ignored (Cons Bytes pattern hidden) follow recursive themselves;
        Following links ↦
          MkChoice dots ignored hidden (Some LinkRule links) recursive themselves;
        Recursively ↦ MkChoice dots ignored hidden follow True themselves;
        AsThemselves ↦ MkChoice dots ignored hidden follow recursive True
      }
  }

fn sorting_changed (sorting : Sorting) (made : SortingChange) : Sorting =
  match sorting {
    MkSorting key stamp backwards directories_first ↦
      match made {
        OrderedBy now ↦ MkSorting (Some Key now) stamp backwards directories_first;
        ByStamp now ↦ MkSorting key (Some Stamp now) backwards directories_first;
        Backwards ↦ MkSorting key stamp True directories_first;
        DirectoriesFirst ↦ MkSorting key stamp backwards True
      }
  }

fn column_changed (columns : Columns) (column : Column) (shown : Bool) : Columns =
  match columns {
    MkColumns long owner group author numeric inode blocks ↦
      match column {
        Long ↦ MkColumns shown owner group author numeric inode blocks;
        Owner ↦ MkColumns long shown group author numeric inode blocks;
        Group ↦ MkColumns long owner shown author numeric inode blocks;
        Author ↦ MkColumns long owner group shown numeric inode blocks;
        Numeric ↦ MkColumns long owner group author shown inode blocks;
        Inode ↦ MkColumns long owner group author numeric shown blocks;
        Blocks ↦ MkColumns long owner group author numeric inode shown
      }
  }

fn naming_changed (naming : Naming) (made : NamingChange) : Naming =
  match naming {
    MkNaming mark quoting hidden line_end ↦
      match made {
        MarkedWith now ↦ MkNaming now quoting hidden line_end;
        QuotedWith now ↦ MkNaming mark (Some Quoting now) hidden line_end;
        ControlsHidden now ↦ MkNaming mark quoting now line_end;
        EndedByZero ↦ MkNaming mark quoting hidden b"\0"
      }
  }

fn sizing_changed (sizing : Sizing) (made : SizingChange) : Sizing =
  match sizing {
    MkSizing unit kibibytes times ↦
      match made {
        SizedIn now ↦ MkSizing (Some SizeUnit now) kibibytes times;
        InKibibytes ↦ MkSizing unit True times;
        TimesLike now ↦ MkSizing unit kibibytes (Some Bytes now)
      }
  }

fn shows (column : Column) (columns : Columns) : Bool =
  match columns {
    MkColumns long owner group author numeric inode blocks ↦
      match column {
        Long ↦ long;
        Owner ↦ owner;
        Group ↦ group;
        Author ↦ author;
        Numeric ↦ numeric;
        Inode ↦ inode;
        Blocks ↦ blocks
      }
  }
```

### Letters and long names

Most options are only changes, and a long name often has the changes of a
letter. A few take a value: a word from a list, a pattern, a number or a unit.

```ken
data Meaning =
  Does (List Change)
  | TakesUnit
  | TakesMark
  | TakesMarkWhen
  | TakesFormat
  | TakesPattern Bool
  | TakesQuoting
  | TakesKey
  | TakesStamp
  | TakesTimeStyle
  | TakesWidth
  | TakesTabSize
  | NotYet
  | Tells Bytes

fn after_option (seen : Settings) (given : Given (Named Meaning)) : Result Ending Settings =
  match given {
    GivenOperand operand ↦ Ok Ending Settings (with_operand seen operand);
    GivenLetter letter value ↦
      match letter_meaning letter {
        None ↦ Err Ending Settings (misuse b"ls" (invalid_letter letter));
        Some meaning ↦
          after_meaning
            seen
            (bytes_concat b"-" (list_to_bytes (Cons UInt8 letter (Nil UInt8))))
            meaning
            value
      };
    GivenLong named value ↦
      match named {
        MkNamed name meaning ↦ after_meaning seen name meaning value
      }
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings choice sorting columns naming sizing operands ↦
      MkSettings choice sorting columns naming sizing (Cons Bytes operand operands)
  }

fn after_meaning
      (seen : Settings) (option : Bytes) (meaning : Meaning) (value : Option Bytes)
    : Result Ending Settings =
  match meaning {
    Does changes ↦ Ok Ending Settings (all_changed seen changes);
    NotYet ↦ Err Ending Settings (not_supported option);
    Tells text ↦ Err Ending Settings (OwnText text);
    TakesMarkWhen ↦
      match value {
        None ↦ Ok Ending Settings (changed seen (OfNaming (MarkedWith AllMarks)));
        Some given ↦ by_word seen marks_when b"--classify" given
      };
    TakesUnit ↦ with_unit seen (or_empty value);
    TakesMark ↦ by_word seen marks b"--indicator-style" (or_empty value);
    TakesFormat ↦ with_format seen (or_empty value);
    TakesPattern hides ↦
      Ok
        Ending
        Settings
        (changed
          seen
          (OfChoice
            (match hides {
              True ↦ Hiding (or_empty value);
              False ↦ Ignoring (or_empty value)
            })));
    TakesQuoting ↦ by_word seen quotings b"--quoting-style" (or_empty value);
    TakesKey ↦ by_word seen keys b"--sort" (or_empty value);
    TakesStamp ↦ by_word seen stamps b"--time" (or_empty value);
    TakesTimeStyle ↦ Ok Ending Settings (changed seen (OfSizing (TimesLike (or_empty value))));
    TakesWidth ↦ with_width seen (or_empty value);
    TakesTabSize ↦ with_tab_size seen (or_empty value)
  }

fn not_supported (option : Bytes) : Ending =
  Refusal (bytes_concat b"option '" (bytes_concat option b"' is not supported"))

-- These options have a value whenever `after_meaning` sees them.
fn or_empty (value : Option Bytes) : Bytes =
  match value {
    None ↦ b"";
    Some given ↦ given
  }
```

The letters:

```ken
fn one (change : Change) : List Change = Cons Change change (Nil Change)

fn two (first : Change) (second : Change) : List Change = Cons Change first (one second)

fn does (changes : List Change) : Option Meaning = Some Meaning (Does changes)

const in_long : Change = OfColumn Long True

fn letter_meaning (letter : UInt8) : Option Meaning =
  match letter {
    -- a and A
    97 ↦ does (one (OfChoice (ListDots AllDots)));
    65 ↦ does (one (OfChoice (ListDots NotTheTwo)));
    -- b and B
    98 ↦ does (one (OfNaming (QuotedWith Escape)));
    66 ↦ does ignores_backups;
    -- c and C
    99 ↦ does (one (OfSorting (ByStamp Changed)));
    67 ↦ Some Meaning NotYet;
    -- d and D
    100 ↦ does (one (OfChoice AsThemselves));
    68 ↦ Some Meaning NotYet;
    -- f and F
    102 ↦ does (two (OfChoice (ListDots AllDots)) (OfSorting (OrderedBy AsListed)));
    70 ↦ does (one (OfNaming (MarkedWith AllMarks)));
    -- g and G
    103 ↦ does (two in_long (OfColumn Owner False));
    71 ↦ does (one (OfColumn Group False));
    -- h and H
    104 ↦ does (one (OfSizing (SizedIn (Powers HumanIec))));
    72 ↦ does (one (OfChoice (Following GivenLinks)));
    -- i and I
    105 ↦ does (one (OfColumn Inode True));
    73 ↦ Some Meaning (TakesPattern False);
    -- k, l and L
    107 ↦ does (one (OfSizing InKibibytes));
    108 ↦ does (one in_long);
    76 ↦ does (one (OfChoice (Following AllLinks)));
    -- m, n and N
    109 ↦ Some Meaning NotYet;
    110 ↦ does (two in_long (OfColumn Numeric True));
    78 ↦ does (one (OfNaming (QuotedWith Literal)));
    -- o and p
    111 ↦ does (two in_long (OfColumn Group False));
    112 ↦ does (one (OfNaming (MarkedWith Slashes)));
    -- q and Q
    113 ↦ does (one (OfNaming (ControlsHidden True)));
    81 ↦ does (one (OfNaming (QuotedWith CStyle)));
    -- r and R
    114 ↦ does (one (OfSorting Backwards));
    82 ↦ does (one (OfChoice Recursively));
    -- s and S
    115 ↦ does (one (OfColumn Blocks True));
    83 ↦ does (one (OfSorting (OrderedBy BySize)));
    -- t and T
    116 ↦ does (one (OfSorting (OrderedBy ByTime)));
    84 ↦ Some Meaning TakesTabSize;
    -- u and U
    117 ↦ does (one (OfSorting (ByStamp LastRead)));
    85 ↦ does (one (OfSorting (OrderedBy AsListed)));
    -- v, w, x and X
    118 ↦ does (one (OfSorting (OrderedBy ByVersion)));
    119 ↦ Some Meaning TakesWidth;
    120 ↦ Some Meaning NotYet;
    88 ↦ does (one (OfSorting (OrderedBy ByExtension)));
    -- Z and 1. One entry on a line is all that there is, so `-1` changes nothing.
    90 ↦ Some Meaning NotYet;
    49 ↦ does (Nil Change);
    _ ↦ None Meaning
  }

fn letter_takes (letter : UInt8) : Takes =
  match letter {
    73 ↦ MustTake;
    84 ↦ MustTake;
    119 ↦ MustTake;
    _ ↦ NoValue
  }

const ignores_backups : List Change =
  two (OfChoice (Ignoring b"*~")) (OfChoice (Ignoring b".*~"))
```

The long names stand in the order in which GNU lists them when a shortened name
fits several.

```ken
-- A long option keeps its name, for the messages about its value.
data Named a = MkNamed Bytes a

fn long (takes : Takes) (name : Bytes) (meaning : Meaning) : ValuedName (Named Meaning) =
  MkValuedName (Named Meaning) name takes (MkNamed Meaning name meaning)

fn switch (name : Bytes) (changes : List Change) : ValuedName (Named Meaning) =
  long NoValue name (Does changes)

const long_names : List (ValuedName (Named Meaning)) =
  Cons
    (ValuedName (Named Meaning))
    (switch b"--all" (one (OfChoice (ListDots AllDots))))
    (Cons (ValuedName (Named Meaning)) (switch b"--escape" (quoted Escape))
    (Cons (ValuedName (Named Meaning)) (switch b"--directory" (one (OfChoice AsThemselves)))
    (Cons (ValuedName (Named Meaning)) (long NoValue b"--dired" NotYet)
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--full-time" (two in_long (OfSizing (TimesLike b"full-iso"))))
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--group-directories-first" (one (OfSorting DirectoriesFirst)))
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--human-readable" (one (OfSizing (SizedIn (Powers HumanIec)))))
    (Cons (ValuedName (Named Meaning)) (switch b"--inode" (one (OfColumn Inode True)))
    (Cons (ValuedName (Named Meaning)) (switch b"--kibibytes" (one (OfSizing InKibibytes)))
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--numeric-uid-gid" (two in_long (OfColumn Numeric True)))
    (Cons (ValuedName (Named Meaning)) (switch b"--no-group" (one (OfColumn Group False)))
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--hide-control-chars" (one (OfNaming (ControlsHidden True))))
    (Cons (ValuedName (Named Meaning)) (switch b"--reverse" (one (OfSorting Backwards)))
    (Cons (ValuedName (Named Meaning)) (switch b"--size" (one (OfColumn Blocks True)))
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--width" TakesWidth)
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--almost-all" (one (OfChoice (ListDots NotTheTwo))))
    (Cons (ValuedName (Named Meaning)) (switch b"--ignore-backups" ignores_backups)
    (Cons (ValuedName (Named Meaning)) (long MayTake b"--classify" TakesMarkWhen)
    (Cons (ValuedName (Named Meaning)) (switch b"--file-type" (marked KindMarks))
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--si" (one (OfSizing (SizedIn (Powers HumanSi)))))
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--dereference-command-line" (one (OfChoice (Following GivenLinks))))
    (Cons
      (ValuedName (Named Meaning))
      (switch
        b"--dereference-command-line-symlink-to-dir"
        (one (OfChoice (Following GivenDirectories))))
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--hide" (TakesPattern True))
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--ignore" (TakesPattern False))
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--indicator-style" TakesMark)
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--dereference" (one (OfChoice (Following AllLinks))))
    (Cons (ValuedName (Named Meaning)) (switch b"--literal" (quoted Literal))
    (Cons (ValuedName (Named Meaning)) (switch b"--quote-name" (quoted CStyle))
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--quoting-style" TakesQuoting)
    (Cons (ValuedName (Named Meaning)) (switch b"--recursive" (one (OfChoice Recursively)))
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--format" TakesFormat)
    (Cons
      (ValuedName (Named Meaning))
      (switch b"--show-control-chars" (one (OfNaming (ControlsHidden False))))
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--sort" TakesKey)
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--tabsize" TakesTabSize)
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--time" TakesStamp)
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--time-style" TakesTimeStyle)
    (Cons (ValuedName (Named Meaning)) (switch b"--zero" ends_with_zero)
    (Cons (ValuedName (Named Meaning)) (long MayTake b"--color" NotYet)
    (Cons (ValuedName (Named Meaning)) (long MayTake b"--hyperlink" NotYet)
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--block-size" TakesUnit)
    (Cons (ValuedName (Named Meaning)) (long NoValue b"--context" NotYet)
    (Cons (ValuedName (Named Meaning)) (switch b"--author" (one (OfColumn Author True)))
    (Cons (ValuedName (Named Meaning)) (long NoValue b"--help" (Tells help_text))
    (Cons (ValuedName (Named Meaning)) (long NoValue b"--version" (Tells version_text))
    (Nil (ValuedName (Named Meaning))))))))))))))))))))))))))))))))))))))))))))))

-- With --zero the names are printed as they are, unless a later option says otherwise.
const ends_with_zero : List Change =
  Cons
    Change
    (OfNaming EndedByZero)
    (two (OfNaming (QuotedWith Literal)) (OfNaming (ControlsHidden False)))
```

### Words

A word may be shortened as long as it fits one line of the list. Several words
on a line mean the same. GNU ends with exit code 1 for a wrong word, and with 2
for all other misuse.

```ken
-- Words that mean the same, and the changes that they make.
data WordLine = MkWordLine (List Bytes) (List Change)

fn by_word
      (seen : Settings) (words : List WordLine) (option : Bytes) (given : Bytes)
    : Result Ending Settings =
  match changes_of words option given {
    Err ending ↦ Err Ending Settings ending;
    Ok changes ↦ Ok Ending Settings (all_changed seen changes)
  }

fn changes_of
      (words : List WordLine) (option : Bytes) (given : Bytes)
    : Result Ending (List Change) =
  match fitting words given {
    Nil ↦ Err Ending (List Change) (wrong_word b"invalid" words option given);
    Cons only more ↦
      match more {
        Nil ↦ Ok Ending (List Change) (word_changes only);
        Cons _ _ ↦ Err Ending (List Change) (wrong_word b"ambiguous" words option given)
      }
  }

-- The line with this whole word, or else all with a word that starts with it.
fn fitting (words : List WordLine) (given : Bytes) : List WordLine =
  match filter WordLine (has_word given) words {
    Nil ↦ filter WordLine (has_start given) words;
    Cons only _ ↦ Cons WordLine only (Nil WordLine)
  }

fn word_changes (line : WordLine) : List Change =
  match line {
    MkWordLine _ changes ↦ changes
  }

fn words_of (line : WordLine) : List Bytes =
  match line {
    MkWordLine words _ ↦ words
  }

fn has_word (given : Bytes) (line : WordLine) : Bool =
  is_there Bytes (filter Bytes (bytes_deceq_eq given) (words_of line))

fn has_start (given : Bytes) (line : WordLine) : Bool =
  is_there Bytes (filter Bytes (starts_with given) (words_of line))

fn is_there (t : Type) (found : List t) : Bool =
  match found {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

fn starts_with (start : Bytes) (whole : Bytes) : Bool =
  match bytes_slice whole 0 (bytes_length start) {
    None ↦ False;
    Some found ↦ bytes_deceq_eq found start
  }

fn wrong_word (what : Bytes) (words : List WordLine) (option : Bytes) (given : Bytes) : Ending =
  RefusalWith
    (ExitCode.Failure 1)
    (bytes_join
      (Cons Bytes what
      (Cons Bytes b" argument "
      (Cons Bytes (quote_operand_bytes given)
      (Cons Bytes b" for '"
      (Cons Bytes option
      (Cons Bytes b"'\nValid arguments are:\n"
      (Cons Bytes (bytes_join (map WordLine Bytes word_line words))
      (Cons Bytes try_help
      (Nil Bytes))))))))))

fn word_line (line : WordLine) : Bytes =
  bytes_concat b"  - " (bytes_concat (with_commas (words_of line)) b"\n")

fn with_commas (words : List Bytes) : Bytes =
  match words {
    Nil ↦ b"";
    Cons first rest ↦
      match rest {
        Nil ↦ quote_operand_bytes first;
        Cons _ _ ↦
          bytes_concat (quote_operand_bytes first) (bytes_concat b", " (with_commas rest))
      }
  }

const try_help : Bytes = b"Try 'ls --help' for more information."
```

The lists:

```ken
fn word (name : Bytes) (changes : List Change) : WordLine =
  MkWordLine (Cons Bytes name (Nil Bytes)) changes

fn sorts (key : Key) : List Change = one (OfSorting (OrderedBy key))

const keys : List WordLine =
  Cons WordLine (word b"none" (sorts AsListed))
  (Cons WordLine (word b"size" (sorts BySize))
  (Cons WordLine (word b"time" (sorts ByTime))
  (Cons WordLine (word b"version" (sorts ByVersion))
  (Cons WordLine (word b"extension" (sorts ByExtension))
  (Cons WordLine (word b"name" (sorts ByName))
  (Cons WordLine (word b"width" (sorts ByWidth))
  (Nil WordLine)))))))

fn stamped (stamp : Stamp) : List Change = one (OfSorting (ByStamp stamp))

const stamps : List WordLine =
  Cons
    WordLine
    (MkWordLine
      (Cons Bytes b"atime" (Cons Bytes b"access" (Cons Bytes b"use" (Nil Bytes))))
      (stamped LastRead))
  (Cons
    WordLine
    (MkWordLine (Cons Bytes b"ctime" (Cons Bytes b"status" (Nil Bytes))) (stamped Changed))
  (Cons
    WordLine
    (MkWordLine
      (Cons Bytes b"mtime" (Cons Bytes b"modification" (Nil Bytes)))
      (stamped Written))
  (Cons
    WordLine
    (MkWordLine (Cons Bytes b"birth" (Cons Bytes b"creation" (Nil Bytes))) (stamped Made))
  (Nil WordLine))))

fn quoted (style : Quoting) : List Change = one (OfNaming (QuotedWith style))

const quotings : List WordLine =
  Cons WordLine (word b"literal" (quoted Literal))
  (Cons WordLine (word b"shell" (quoted Shell))
  (Cons WordLine (word b"shell-always" (quoted ShellAlways))
  (Cons WordLine (word b"shell-escape" (quoted ShellEscape))
  (Cons WordLine (word b"shell-escape-always" (quoted ShellEscapeAlways))
  (Cons WordLine (word b"c" (quoted CStyle))
  (Cons WordLine (word b"c-maybe" (quoted CIfNeeded))
  (Cons WordLine (word b"escape" (quoted Escape))
  (Cons WordLine (word b"locale" (quoted LocaleStyle))
  (Cons WordLine (word b"clocale" (quoted CStyle))
  (Nil WordLine))))))))))

fn marked (mark : Mark) : List Change = one (OfNaming (MarkedWith mark))

const marks : List WordLine =
  Cons WordLine (word b"none" (marked NoMark))
  (Cons WordLine (word b"slash" (marked Slashes))
  (Cons WordLine (word b"file-type" (marked KindMarks))
  (Cons WordLine (word b"classify" (marked AllMarks))
  (Nil WordLine))))
```

`--classify=auto` asks for marks only on a terminal. There is none, so it
changes nothing, and neither does `never`.

```ken
const marks_when : List WordLine =
  Cons
    WordLine
    (MkWordLine
      (Cons Bytes b"always" (Cons Bytes b"yes" (Cons Bytes b"force" (Nil Bytes))))
      (marked AllMarks))
    (Cons
      WordLine
      (MkWordLine
        (Cons Bytes b"never" (Cons Bytes b"no" (Cons Bytes b"none" (Nil Bytes))))
        (Nil Change))
    (Cons
      WordLine
      (MkWordLine
        (Cons Bytes b"auto" (Cons Bytes b"tty" (Cons Bytes b"if-tty" (Nil Bytes))))
        (Nil Change))
    (Nil WordLine)))

-- A format without a change is not supported.
const formats : List WordLine =
  Cons
    WordLine
    (MkWordLine (Cons Bytes b"verbose" (Cons Bytes b"long" (Nil Bytes))) (one in_long))
  (Cons WordLine (word b"commas" (Nil Change))
  (Cons
    WordLine
    (MkWordLine (Cons Bytes b"horizontal" (Cons Bytes b"across" (Nil Bytes))) (Nil Change))
  (Cons WordLine (word b"vertical" (Nil Change))
  (Cons WordLine (word b"single-column" (one (OfColumn Long False)))
  (Nil WordLine)))))

fn with_format (seen : Settings) (given : Bytes) : Result Ending Settings =
  match changes_of formats b"--format" given {
    Err ending ↦ Err Ending Settings ending;
    Ok changes ↦
      match changes {
        Nil ↦ Err Ending Settings (not_supported (bytes_concat b"--format=" given));
        Cons _ _ ↦ Ok Ending Settings (all_changed seen changes)
      }
  }
```

### Help

```ken
const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: ls [OPTION]... [FILE]...\n"
    (Cons Bytes b"List each FILE, or the working directory, with one entry on a line.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"Which entries:\n"
    (Cons Bytes b"  -a, --all                   also names that begin with a dot\n"
    (Cons Bytes b"  -A, --almost-all            the same, without . and ..\n"
    (Cons Bytes b"  -B, --ignore-backups        leave out names that end in ~\n"
    (Cons Bytes b"  -d, --directory             list a directory itself, not what is in it\n"
    (Cons Bytes b"  -I, --ignore=PATTERN        leave out names that fit PATTERN\n"
    (Cons Bytes b"      --hide=PATTERN          the same, but not with -a or -A\n"
    (Cons Bytes b"  -R, --recursive             list the directories in each directory too\n"
    (Cons Bytes b"  -H, --dereference-command-line\n"
    (Cons Bytes b"                              follow a link that is a FILE\n"
    (Cons Bytes b"      --dereference-command-line-symlink-to-dir\n"
    (Cons Bytes b"                              follow it if it leads to a directory\n"
    (Cons Bytes b"  -L, --dereference           follow every link\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"Order:\n"
    (Cons Bytes b"  -t                          newest first\n"
    (Cons Bytes b"  -S                          largest first\n"
    (Cons Bytes b"  -v                          by the numbers in the names\n"
    (Cons Bytes b"  -X                          by extension\n"
    (Cons Bytes b"  -U                          as the file system lists them\n"
    (Cons Bytes b"  -f                          the same as -a -U\n"
    (Cons
      Bytes
      b"      --sort=WORD             none, size, time, version, extension, name or width\n"
    (Cons Bytes b"  -c                          the time of the last change of the status\n"
    (Cons Bytes b"  -u                          the time of the last reading\n"
    (Cons Bytes b"      --time=WORD             atime, access, use, ctime, status, mtime,\n"
    (Cons Bytes b"                              modification, birth or creation\n"
    (Cons Bytes b"  -r, --reverse               the other way round\n"
    (Cons Bytes b"      --group-directories-first\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"Description:\n"
    (Cons Bytes b"  -l                          mode, links, owner, group, size and time\n"
    (Cons Bytes b"  -g                          the same without the owner\n"
    (Cons Bytes b"  -o                          the same without the group\n"
    (Cons Bytes b"  -G, --no-group              with -l, leave out the group\n"
    (Cons
      Bytes
      b"  -n, --numeric-uid-gid       the same as -l, with numbers for owner and group\n"
    (Cons Bytes b"      --author                with -l, also the author, who is the owner\n"
    (Cons Bytes b"  -i, --inode                 the inode number\n"
    (Cons Bytes b"  -s, --size                  the blocks that are allocated\n"
    (Cons Bytes b"  -h, --human-readable        sizes such as 1.5K\n"
    (Cons Bytes b"      --si                    the same, in powers of 1000\n"
    (Cons Bytes b"  -k, --kibibytes             blocks of 1024 octets\n"
    (Cons
      Bytes
      b"      --block-size=SIZE       sizes and blocks in units of SIZE, such as K, MB or 512\n"
    (Cons
      Bytes
      b"      --time-style=STYLE      full-iso, long-iso, iso, locale, or +FORMAT as in date\n"
    (Cons Bytes b"      --full-time             the same as -l --time-style=full-iso\n"
    (Cons Bytes b"  -p                          a / after a directory\n"
    (Cons Bytes b"      --file-type             a sign after every kind but files: / @ | =\n"
    (Cons Bytes b"  -F, --classify[=WHEN]       the same, and a * after a program\n"
    (Cons Bytes b"      --indicator-style=WORD  none, slash, file-type or classify\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"Names:\n"
    (Cons Bytes b"  -b, --escape                with the escapes of C\n"
    (Cons Bytes b"  -Q, --quote-name            as strings of C\n"
    (Cons Bytes b"  -N, --literal               as they are\n"
    (Cons
      Bytes
      b"  -q, --hide-control-chars    with a ? for each octet that cannot be printed\n"
    (Cons Bytes b"      --show-control-chars    with these octets as they are\n"
    (Cons Bytes b"      --quoting-style=WORD    literal, shell, shell-always, shell-escape,\n"
    (Cons
      Bytes
      b"                              shell-escape-always, c, c-maybe, escape, locale\n"
    (Cons Bytes b"                              or clocale\n"
    (Cons Bytes b"      --zero                  end each line with a zero octet\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"  -1                          one entry on a line, which is always so\n"
    (Cons Bytes b"  -w, --width=COLS            checked, and without effect\n"
    (Cons Bytes b"  -T, --tabsize=COLS          checked, and without effect\n"
    (Cons Bytes b"      --help                  print this text\n"
    (Cons Bytes b"      --version               print the tool's name\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"Columns, colours and links for a terminal are not supported: -C, -x, -m, -D, -Z,\n"
    (Cons Bytes b"--color and --hyperlink.\n"
    (Nil Bytes))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))

const version_text : Bytes = b"ls (Ken coreutils)\n"
```

## What was asked for

`asked_for` settles what depends on several options, or on the environment,
before anything is looked at.

- **Which links are followed.** Without an option, operands that lead to a
  directory are, but not with `-l`, `-d` or `-F`.
- **The order.** `-u`, `-c` and `--time` without `-l` ask for an order by that
  time, unless another order is asked for. With `-l` they only say which time is
  shown.
- **The quoting.** `QUOTING_STYLE` counts if no option says it. A value that is
  no style gets a warning, and the run goes on.
- **Sizes and times** have [their](#sizes) [own rules](#times).

```ken
-- All that the listing needs to know. First, whether the listing of a directory begins with its
-- name, and at the end the operands and the warnings.
data How = MkHow Bool Choice LinkRule Order Columns Look Shown (List Bytes) (List Bytes)

-- The key, the time that counts, -r, and --group-directories-first.
data Order = MkOrder Key Stamp Bool Bool

-- How a name is written: the mark, the quoting, whether control octets are hidden, and the end
-- of a line.
data Look = MkLook Mark Quoting Bool Bytes

-- The unit of blocks, that of sizes, and the formats of times.
data Shown = MkShown SizeUnit SizeUnit Times

const Environment : Type = List (Prod Bytes Bytes)

fn asked_for (environment : Environment) (argv : List Bytes) : Result Ending How =
  match read_valued_arguments
    (Named Meaning)
    Settings b"ls" long_names letter_takes
    (first_operand_ends environment)
    after_option no_settings argv {
    Err ending ↦ Err Ending How ending;
    Ok settings ↦ settled environment settings
  }

fn settled (environment : Environment) (settings : Settings) : Result Ending How =
  match settings {
    MkSettings choice sorting columns naming sizing operands ↦
      match times_for environment (shows Long columns) sizing {
        Err ending ↦ Err Ending How ending;
        Ok times ↦
          Ok
            Ending
            How
            (MkHow
              (bool_or (recursive choice) (more_than_one operands))
              choice
              (links_for choice columns naming)
              (order_for sorting columns)
              columns
              (look_for environment naming)
              (MkShown (block_unit environment sizing) (size_unit environment sizing) times)
              (or_here operands)
              (warnings_for environment naming))
      }
  }

fn more_than_one (operands : List Bytes) : Bool =
  match operands {
    Nil ↦ False;
    Cons _ rest ↦ is_there Bytes rest
  }

-- The operands in the order of the command line.
fn or_here (operands : List Bytes) : List Bytes =
  match operands {
    Nil ↦ Cons Bytes b"." (Nil Bytes);
    Cons _ _ ↦ reverse Bytes operands
  }

fn recursive (choice : Choice) : Bool =
  match choice {
    MkChoice _ _ _ _ recursively themselves ↦ bool_and recursively (bool_not themselves)
  }

fn themselves (choice : Choice) : Bool =
  match choice {
    MkChoice _ _ _ _ _ as_they_are ↦ as_they_are
  }

fn links_for (choice : Choice) (columns : Columns) (naming : Naming) : LinkRule =
  match choice {
    MkChoice _ _ _ follow _ as_they_are ↦
      match follow {
        Some links ↦ links;
        None ↦
          match bool_or as_they_are (bool_or (shows Long columns) (marks_programs naming)) {
            True ↦ NoLinks;
            False ↦ GivenDirectories
          }
      }
  }

fn marks_programs (naming : Naming) : Bool =
  match naming {
    MkNaming mark _ _ _ ↦
      match mark {
        AllMarks ↦ True;
        KindMarks ↦ False;
        Slashes ↦ False;
        NoMark ↦ False
      }
  }

fn order_for (sorting : Sorting) (columns : Columns) : Order =
  match sorting {
    MkSorting key stamp backwards directories_first ↦
      MkOrder
        (match key {
          Some asked ↦ asked;
          None ↦
            match stamp {
              None ↦ ByName;
              Some _ ↦
                match shows Long columns {
                  True ↦ ByName;
                  False ↦ ByTime
                }
            }
        })
        (match stamp {
          None ↦ Written;
          Some asked ↦ asked
        })
        backwards
        directories_first
  }

fn look_for (environment : Environment) (naming : Naming) : Look =
  match naming {
    MkNaming mark quoting hidden line_end ↦
      MkLook
        mark
        (match quoting {
          Some style ↦ style;
          None ↦
            match environment_value b"QUOTING_STYLE" environment {
              None ↦ Literal;
              Some word ↦ quoting_named word
            }
        })
        hidden
        line_end
  }

fn quoting_named (given : Bytes) : Quoting =
  match naming_changed_by (fitting_changes quotings given) {
    MkNaming _ quoting _ _ ↦
      match quoting {
        None ↦ Literal;
        Some style ↦ style
      }
  }

-- The changes of the one line that fits, or none.
fn fitting_changes (words : List WordLine) (given : Bytes) : List Change =
  match fitting words given {
    Nil ↦ Nil Change;
    Cons only more ↦
      match more {
        Nil ↦ word_changes only;
        Cons _ _ ↦ Nil Change
      }
  }

fn naming_changed_by (changes : List Change) : Naming =
  match all_changed no_settings changes {
    MkSettings _ _ _ naming _ _ ↦ naming
  }

fn warnings_for (environment : Environment) (naming : Naming) : List Bytes =
  match naming {
    MkNaming _ quoting _ _ ↦
      match quoting {
        Some _ ↦ Nil Bytes;
        None ↦
          match environment_value b"QUOTING_STYLE" environment {
            None ↦ Nil Bytes;
            Some word ↦
              match fitting_changes quotings word {
                Cons _ _ ↦ Nil Bytes;
                Nil ↦
                  Cons
                    Bytes
                    (bytes_concat
                      b"ignoring invalid value of environment variable QUOTING_STYLE: "
                      (quote_operand_bytes word))
                    (Nil Bytes)
              }
          }
      }
  }
```

### Numbers in options

A number may begin with blanks and a `+`. As in C, `0x` begins a hexadecimal
number and another `0` an octal one. `--width` and `--tabsize` are checked and
then have no effect, since every entry has its own line.

```ken
-- A number and what follows it.
data Number = MkNumber Int (List UInt8)

fn read_number (text : List UInt8) : Option Number =
  match text {
    Nil ↦ None Number;
    Cons first rest ↦
      match is_blank first {
        True ↦ read_number rest;
        False ↦
          match first {
            43 ↦ read_digits rest;
            _ ↦ read_digits text
          }
      }
  }

fn is_blank (octet : UInt8) : Bool =
  match octet {
    32 ↦ True;
    9 ↦ True;
    10 ↦ True;
    11 ↦ True;
    12 ↦ True;
    13 ↦ True;
    _ ↦ False
  }

fn read_digits (text : List UInt8) : Option Number =
  match text {
    Nil ↦ None Number;
    Cons first rest ↦
      match first {
        48 ↦ Some Number (after_zero rest);
        _ ↦
          match digit 10 first {
            None ↦ None Number;
            Some value ↦ Some Number (more_digits 10 value rest)
          }
      }
  }

fn after_zero (text : List UInt8) : Number =
  match text {
    Nil ↦ MkNumber 0 text;
    Cons first rest ↦
      match first {
        120 ↦ after_zero_x text rest;
        88 ↦ after_zero_x text rest;
        _ ↦ more_digits 8 0 text
      }
  }

fn after_zero_x (whole : List UInt8) (text : List UInt8) : Number =
  match text {
    Nil ↦ MkNumber 0 whole;
    Cons first rest ↦
      match digit 16 first {
        None ↦ MkNumber 0 whole;
        Some value ↦ more_digits 16 value rest
      }
  }

fn more_digits (base : Int) (value : Int) (text : List UInt8) : Number =
  match text {
    Nil ↦ MkNumber value text;
    Cons first rest ↦
      match digit base first {
        None ↦ MkNumber value text;
        Some next ↦ more_digits base (add_int (mul_int value base) next) rest
      }
  }

fn digit (base : Int) (octet : UInt8) : Option Int =
  match below base (sub_int (uint8_to_int octet) 48) 10 {
    Some value ↦ Some Int value;
    None ↦
      match below base (sub_int (uint8_to_int octet) 55) 16 {
        Some value ↦
          match leq_int 10 value {
            True ↦ Some Int value;
            False ↦ None Int
          };
        None ↦
          match below base (sub_int (uint8_to_int octet) 87) 16 {
            Some value ↦
              match leq_int 10 value {
                True ↦ Some Int value;
                False ↦ None Int
              };
            None ↦ None Int
          }
      }
  }

-- `value` if it is from 0 up to both limits.
fn below (base : Int) (value : Int) (limit : Int) : Option Int =
  match bool_and
    (leq_int 0 value)
    (bool_and (leq_int (add_int value 1) base) (leq_int (add_int value 1) limit)) {
    True ↦ Some Int value;
    False ↦ None Int
  }

-- The number if the text is nothing else.
fn whole_number (text : Bytes) : Option Int =
  match read_number (bytes_to_list text) {
    None ↦ None Int;
    Some found ↦
      match found {
        MkNumber value rest ↦
          match rest {
            Nil ↦ Some Int value;
            Cons _ _ ↦ None Int
          }
      }
  }

fn with_width (seen : Settings) (given : Bytes) : Result Ending Settings =
  match whole_number given {
    Some _ ↦ Ok Ending Settings seen;
    None ↦
      Err
        Ending
        Settings
        (Refusal (bytes_concat b"invalid line width: " (quote_operand_bytes given)))
  }

fn with_tab_size (seen : Settings) (given : Bytes) : Result Ending Settings =
  let problem : Bytes =
    bytes_concat b"invalid tab size: " (quote_operand_bytes given)
  in
    match whole_number given {
      None ↦ Err Ending Settings (Refusal problem);
      Some value ↦
        match leq_int value 9223372036854775807 {
          True ↦ Ok Ending Settings seen;
          False ↦
            Err
              Ending
              Settings
              (Refusal (bytes_concat problem b": Value too large for defined data type"))
        }
    }
```

## Sizes

`--block-size`, `-h` and `--si` set the unit of file sizes and of blocks.
Without them the environment does: `LS_BLOCK_SIZE`, or else `BLOCK_SIZE`, for
both, and `BLOCKSIZE` for blocks only. `-k` leaves the environment out for
blocks, but not for sizes. What remains are octets for sizes and 1,024 octets
for blocks, or 512 if `POSIXLY_CORRECT` is set. A size is always rounded up.

```ken
fn block_unit (environment : Environment) (sizing : Sizing) : SizeUnit =
  match sizing {
    MkSizing unit kibibytes _ ↦
      match unit {
        Some asked ↦ asked;
        None ↦
          match kibibytes {
            True ↦ Units 1024 b"";
            False ↦
              match unit_for_both environment {
                Some found ↦ found;
                None ↦
                  match environment_value b"BLOCKSIZE" environment {
                    None ↦ usual_unit environment;
                    Some text ↦ unit_or_usual environment text
                  }
              }
          }
      }
  }

fn size_unit (environment : Environment) (sizing : Sizing) : SizeUnit =
  match sizing {
    MkSizing unit _ _ ↦
      match unit {
        Some asked ↦ asked;
        None ↦
          match unit_for_both environment {
            Some found ↦ found;
            None ↦ Units 1 b""
          }
      }
  }

fn unit_for_both (environment : Environment) : Option SizeUnit =
  match environment_value b"LS_BLOCK_SIZE" environment {
    Some text ↦ Some SizeUnit (unit_or_usual environment text);
    None ↦
      match environment_value b"BLOCK_SIZE" environment {
        Some text ↦ Some SizeUnit (unit_or_usual environment text);
        None ↦ None SizeUnit
      }
  }

fn unit_or_usual (environment : Environment) (text : Bytes) : SizeUnit =
  match read_unit text {
    Ok found ↦ found;
    Err _ ↦ usual_unit environment
  }

fn usual_unit (environment : Environment) : SizeUnit =
  match first_operand_ends environment {
    True ↦ Units 512 b"";
    False ↦ Units 1024 b""
  }

fn amount (unit : SizeUnit) (octets : Int) : Bytes =
  match unit {
    Units size after ↦
      bytes_concat (decimal (div_int (add_int octets (sub_int size 1)) size)) after;
    Powers scale ↦ human_size scale (int_to_bin sixty_four octets)
  }

const four : Nat = Suc (Suc (Suc (Suc Zero)))

const sixty_four : Nat = mul four (mul four four)

fn decimal (number : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal number))
```

SIZE is `human-readable`, `si`, or a number with a letter: `K` for 1,024, `KiB`
for the same, `KB` for 1,000, and so on up to `E`. A letter alone also stands
after each number that is printed. A `'` before it all asks for groups of
digits, which the C locale does not have.

```ken
data SizeProblem = NoSize | WrongLetters | TooLarge

fn read_unit (text : Bytes) : Result SizeProblem SizeUnit =
  let rest : List UInt8 =
    after_quote (bytes_to_list text)
  in
    match human_unit (list_to_bytes rest) {
      Some unit ↦ Ok SizeProblem SizeUnit unit;
      None ↦
        match read_number rest {
          None ↦ unit_of_letters rest;
          Some found ↦
            match found {
              MkNumber count letters ↦
                match count {
                  0 ↦ Err SizeProblem SizeUnit NoSize;
                  _ ↦ unit_of_count count letters
                }
            }
        }
    }

fn after_quote (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match first {
        39 ↦ rest;
        _ ↦ octets
      }
  }

fn human_unit (text : Bytes) : Option SizeUnit =
  match text {
    b"" ↦ None SizeUnit;
    _ ↦
      match starts_with text b"human-readable" {
        True ↦ Some SizeUnit (Powers HumanIec);
        False ↦
          match starts_with text b"si" {
            True ↦ Some SizeUnit (Powers HumanSi);
            False ↦ None SizeUnit
          }
      }
  }

fn unit_of_count (count : Int) (letters : List UInt8) : Result SizeProblem SizeUnit =
  match letters {
    Nil ↦ in_range (Units count b"");
    Cons first rest ↦
      match power_of first {
        None ↦ Err SizeProblem SizeUnit WrongLetters;
        Some power ↦
          match factor_of power rest {
            None ↦ Err SizeProblem SizeUnit WrongLetters;
            Some factor ↦
              match factor {
                MkFactor size _ ↦ in_range (Units (mul_int count size) b"")
              }
          }
      }
  }

fn unit_of_letters (letters : List UInt8) : Result SizeProblem SizeUnit =
  match letters {
    Nil ↦ Err SizeProblem SizeUnit NoSize;
    Cons first rest ↦
      match power_of first {
        None ↦
          match is_small_power first {
            True ↦ Err SizeProblem SizeUnit WrongLetters;
            False ↦ Err SizeProblem SizeUnit NoSize
          };
        Some power ↦
          match factor_of power rest {
            None ↦ Err SizeProblem SizeUnit WrongLetters;
            Some factor ↦
              match factor {
                MkFactor size after ↦ in_range (Units size after)
              }
          }
      }
  }

fn in_range (unit : SizeUnit) : Result SizeProblem SizeUnit =
  match unit {
    Powers _ ↦ Ok SizeProblem SizeUnit unit;
    Units size _ ↦
      match leq_int size 18446744073709551615 {
        True ↦ Ok SizeProblem SizeUnit unit;
        False ↦ Err SizeProblem SizeUnit TooLarge
      }
  }

-- The power that a letter stands for, and the letter as it is printed.
data Power = MkPower Nat Bytes

fn power_of (letter : UInt8) : Option Power =
  match letter {
    75 ↦ Some Power (MkPower once b"K");
    107 ↦ Some Power (MkPower once b"K");
    77 ↦ Some Power (MkPower (Suc once) b"M");
    109 ↦ Some Power (MkPower (Suc once) b"M");
    71 ↦ Some Power (MkPower (Suc (Suc once)) b"G");
    103 ↦ Some Power (MkPower (Suc (Suc once)) b"G");
    84 ↦ Some Power (MkPower four b"T");
    116 ↦ Some Power (MkPower four b"T");
    80 ↦ Some Power (MkPower (Suc four) b"P");
    69 ↦ Some Power (MkPower (Suc (Suc four)) b"E");
    90 ↦ Some Power (MkPower (Suc (Suc (Suc four))) b"Z");
    89 ↦ Some Power (MkPower (add four four) b"Y");
    _ ↦ None Power
  }

const once : Nat = Suc Zero

-- GNU says of these small letters that they are wrong letters, not that there is no size.
fn is_small_power (letter : UInt8) : Bool =
  match letter {
    112 ↦ True;
    101 ↦ True;
    122 ↦ True;
    121 ↦ True;
    _ ↦ False
  }

-- What the letters stand for, and what is printed after a number.
data Factor = MkFactor Int Bytes

fn factor_of (power : Power) (rest : List UInt8) : Option Factor =
  match power {
    MkPower times letter ↦
      match list_to_bytes rest {
        b"" ↦ Some Factor (MkFactor (to_the 1024 times) letter);
        b"iB" ↦ Some Factor (MkFactor (to_the 1024 times) (bytes_concat letter b"iB"));
        b"B" ↦
          Some Factor (MkFactor (to_the 1000 times) (bytes_concat (of_thousand letter) b"B"));
        b"D" ↦ Some Factor (MkFactor (to_the 1000 times) letter);
        _ ↦ None Factor
      }
  }

-- The thousand has a small letter, as in `kB`.
fn of_thousand (letter : Bytes) : Bytes =
  match letter {
    b"K" ↦ b"k";
    _ ↦ letter
  }

fn to_the (base : Int) (times : Nat) : Int =
  match times {
    Zero ↦ 1;
    Suc fewer ↦ mul_int base (to_the base fewer)
  }

fn with_unit (seen : Settings) (given : Bytes) : Result Ending Settings =
  match read_unit given {
    Ok unit ↦ Ok Ending Settings (changed seen (OfSizing (SizedIn unit)));
    Err problem ↦ Err Ending Settings (Refusal (size_problem problem given))
  }

fn size_problem (problem : SizeProblem) (given : Bytes) : Bytes =
  let named : Bytes =
    bytes_concat b"--block-size argument '" (bytes_concat given b"'")
  in
    match problem {
      NoSize ↦ bytes_concat b"invalid " named;
      WrongLetters ↦ bytes_concat b"invalid suffix in " named;
      TooLarge ↦ bytes_concat named b" too large"
    }
```

## Times

A time is printed in one of two formats: one for files that are recent, and one
for all others. A file is recent if its time lies before now, by less than half
a year of the average length, 15,778,476 seconds. `--time-style` or `TIME_STYLE`
name the two formats, or give them after a `+`, on two lines.
`Data.Time.TimeFormat` writes them.

Only UTC is known. So with `-l` a `TZ` that names another zone ends the run.

```ken
-- The format for files that are not recent, and the one for recent files.
data Times = NoTimes | MkTimes Format Format

fn times_for
      (environment : Environment) (long_format : Bool) (sizing : Sizing)
    : Result Ending Times =
  match long_format {
    False ↦ Ok Ending Times NoTimes;
    True ↦
      match zone_problem environment {
        Some problem ↦ Err Ending Times (Refusal problem);
        None ↦ times_like (time_style environment sizing)
      }
  }

fn zone_problem (environment : Environment) : Option Bytes =
  match environment_value b"TZ" environment {
    None ↦ None Bytes;
    Some zone ↦
      match zone {
        b"" ↦ None Bytes;
        b"UTC" ↦ None Bytes;
        b"UTC0" ↦ None Bytes;
        _ ↦ Some Bytes (bytes_concat b"unsupported time zone TZ=" (quote_operand_bytes zone))
      }
  }

fn time_style (environment : Environment) (sizing : Sizing) : Bytes =
  match sizing {
    MkSizing _ _ asked ↦
      match asked {
        Some style ↦ style;
        None ↦
          match environment_value b"TIME_STYLE" environment {
            None ↦ b"locale";
            Some style ↦ style
          }
      }
  }

fn times_like (style : Bytes) : Result Ending Times =
  match starts_with b"posix-" style {
    True ↦ two_formats locale_format locale_recent;
    False ↦
      match bytes_to_list style {
        Nil ↦ named_times style;
        Cons first rest ↦
          match first {
            43 ↦ given_formats (lines_of (Nil UInt8) rest) rest;
            _ ↦ named_times style
          }
      }
  }

const locale_format : Bytes = b"%b %e  %Y"

const locale_recent : Bytes = b"%b %e %H:%M"

fn named_times (style : Bytes) : Result Ending Times =
  match fitting time_styles style {
    Nil ↦ Err Ending Times (wrong_style b"invalid" style);
    Cons only more ↦
      match more {
        Cons _ _ ↦ Err Ending Times (wrong_style b"ambiguous" style);
        Nil ↦
          match style_name only {
            b"full-iso" ↦ one_format b"%Y-%m-%d %H:%M:%S.%N %z";
            b"long-iso" ↦ one_format b"%Y-%m-%d %H:%M";
            b"iso" ↦ two_formats b"%Y-%m-%d " b"%m-%d %H:%M";
            _ ↦ two_formats locale_format locale_recent
          }
      }
  }

const time_styles : List WordLine =
  Cons WordLine (word b"full-iso" (Nil Change))
  (Cons WordLine (word b"long-iso" (Nil Change))
  (Cons WordLine (word b"iso" (Nil Change))
  (Cons WordLine (word b"locale" (Nil Change))
  (Nil WordLine))))

fn style_name (line : WordLine) : Bytes = bytes_join (words_of line)

fn wrong_style (what : Bytes) (style : Bytes) : Ending =
  Refusal
    (bytes_join
      (Cons Bytes what
      (Cons Bytes b" argument "
      (Cons Bytes (quote_operand_bytes style)
      (Cons Bytes b" for 'time style'\nValid arguments are:\n"
      (Cons Bytes b"  - [posix-]full-iso\n  - [posix-]long-iso\n  - [posix-]iso\n"
      (Cons Bytes b"  - [posix-]locale\n"
      (Cons Bytes b"  - +FORMAT (e.g., +%H:%M) for a 'date'-style format\n"
      (Cons Bytes try_help
      (Nil Bytes))))))))))

fn given_formats (lines : List Bytes) (whole : List UInt8) : Result Ending Times =
  match lines {
    Nil ↦ one_format b"";
    Cons first more ↦
      match more {
        Nil ↦ one_format first;
        Cons second others ↦
          match others {
            Nil ↦ two_formats first second;
            Cons _ _ ↦
              Err
                Ending
                Times
                (Refusal
                  (bytes_concat
                    b"invalid time style format "
                    (quote_operand_bytes (list_to_bytes whole))))
          }
      }
  }

-- `run` has the octets of the line so far, the last one first.
fn lines_of (run : List UInt8) (octets : List UInt8) : List Bytes =
  match octets {
    Nil ↦ Cons Bytes (list_to_bytes (reverse UInt8 run)) (Nil Bytes);
    Cons first rest ↦
      match first {
        10 ↦ Cons Bytes (list_to_bytes (reverse UInt8 run)) (lines_of (Nil UInt8) rest);
        _ ↦ lines_of (Cons UInt8 first run) rest
      }
  }

fn one_format (text : Bytes) : Result Ending Times = two_formats text text

fn two_formats (usual : Bytes) (recent : Bytes) : Result Ending Times =
  let
    for_most : Format = read_format usual;
    for_recent : Format = read_format recent
  in
    match list_append Bytes (format_problems for_most) (format_problems for_recent) {
      Cons problem _ ↦ Err Ending Times (Refusal problem);
      Nil ↦ Ok Ending Times (MkTimes for_most for_recent)
    }

-- `now` and `nanos` count nanoseconds since 1970, and `days` has the day of `nanos`. A time that the calendar does not reach is
-- printed as its number of seconds.
fn time_text (times : Times) (days : List Day) (now : Int) (nanos : Int) : Bytes =
  match times {
    NoTimes ↦ b"";
    MkTimes for_most for_recent ↦
      match known_day (day_number nanos) days {
        None ↦ instead_of_time times (whole_seconds nanos);
        Some day ↦
          format_moment
            (match is_recent now nanos {
              True ↦ for_recent;
              False ↦ for_most
            })
            (moment_in day nanos)
      }
  }

fn known_day (number : Int) (days : List Day) : Option Day =
  match days {
    Nil ↦ None Day;
    Cons first rest ↦
      match eq_int (number_of first) number {
        True ↦ Some Day first;
        False ↦ known_day number rest
      }
  }

-- The days of these times, each once, added to `days`. Reckoning a day takes some
-- milliseconds, and the files of a directory often share a few days.
fn all_days (times : List Int) (days : List Day) : List Day =
  match times {
    Nil ↦ days;
    Cons first rest ↦
      match known_day (day_number first) days {
        Some _ ↦ all_days rest days;
        None ↦
          match day_numbered (day_number first) {
            None ↦ all_days rest days;
            Some day ↦ all_days rest (Cons Day day days)
          }
      }
  }

fn is_recent (now : Int) (nanos : Int) : Bool =
  bool_and (leq_int (add_int (sub_int now half_a_year) 1) nanos) (leq_int (add_int nanos 1) now)

const half_a_year : Int = 15778476000000000

fn whole_seconds (nanos : Int) : Bytes =
  match leq_int 0 nanos {
    True ↦ decimal (div_int nanos 1000000000);
    False ↦
      bytes_concat b"-" (decimal (div_int (add_int (sub_int 0 nanos) 999999999) 1000000000))
  }

-- What stands in the place of a time, at least as wide as a time that is not recent.
fn instead_of_time (times : Times) (text : Bytes) : Bytes =
  match times {
    NoTimes ↦ text;
    MkTimes for_most _ ↦
      match moment 0 {
        None ↦ text;
        Some at ↦ on_the_right (bytes_length (format_moment for_most at)) text
      }
  }
```

## Which entries

A name that begins with a dot is left out unless `-a` or `-A` is given. `-a`
also lists `.` and `..`. The patterns of `-I` and `-B` always count, those of
`--hide` only without `-a` and `-A`. None of this is about operands.

```ken
fn is_chosen (choice : Choice) (name : Bytes) : Bool =
  match choice {
    MkChoice dots ignored hidden _ _ _ ↦
      match any_fits ignored name {
        True ↦ False;
        False ↦
          match dots {
            AllDots ↦ True;
            NotTheTwo ↦ bool_not (is_one_of_two name);
            NoDots ↦ bool_not (bool_or (begins_with_dot name) (any_fits hidden name))
          }
      }
  }

fn is_one_of_two (name : Bytes) : Bool =
  match name {
    b"." ↦ True;
    b".." ↦ True;
    _ ↦ False
  }

fn begins_with_dot (name : Bytes) : Bool = starts_with b"." name

fn any_fits (patterns : List Bytes) (name : Bytes) : Bool =
  match patterns {
    Nil ↦ False;
    Cons first rest ↦
      bool_or (fits (bytes_to_list first) (bytes_to_list name)) (any_fits rest name)
  }
```

## Patterns

A pattern is one of the shell: `*`, `?`, `[...]`, and a `\` before an octet that
stands for itself. A dot at the start of a name fits only a dot that stands at
the start of the pattern. `read_pattern` takes the pattern apart, and
`ends_that_fit` goes through its pieces from the last to the first. For each end
of the name it says whether the pieces so far fit it. So the time is the length
of the pattern times that of the name, however many `*` there are.

```ken
-- A piece of a pattern: any octets, one octet that the list allows or forbids, or nothing at
-- all.
data Piece = AnyOctets | OneOctet Bool (List Range) | NoOctet

-- The octets from the first to the last number.
data Range = MkRange Int Int

fn fits (pattern : List UInt8) (name : List UInt8) : Bool =
  let pieces : List Piece =
    read_pattern pattern
  in
    match bool_and (is_dot name) (bool_not (is_dot (after_backslash pattern))) {
      True ↦ False;
      False ↦ first_answer (ends_that_fit pieces name)
    }

fn is_dot (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first _ ↦
      match first {
        46 ↦ True;
        _ ↦ False
      }
  }

fn after_backslash (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match first {
        92 ↦ rest;
        _ ↦ octets
      }
  }

-- One answer for the whole name, one for the name without its first octet, and so on to the
-- empty end.
fn ends_that_fit (pieces : List Piece) (name : List UInt8) : List Bool =
  match pieces {
    Nil ↦ only_the_empty name;
    Cons piece rest ↦
      let later : List Bool =
        ends_that_fit rest name
      in
        match piece {
          AnyOctets ↦ this_or_later later;
          NoOctet ↦ map Bool Bool never later;
          OneOctet allowed ranges ↦ one_then allowed ranges name later
        }
  }

fn never (_answer : Bool) : Bool = False

fn only_the_empty (name : List UInt8) : List Bool =
  match name {
    Nil ↦ Cons Bool True (Nil Bool);
    Cons _ rest ↦ Cons Bool False (only_the_empty rest)
  }

fn this_or_later (answers : List Bool) : List Bool =
  match answers {
    Nil ↦ Nil Bool;
    Cons first rest ↦
      let later : List Bool =
        this_or_later rest
      in
        Cons Bool (bool_or first (first_answer later)) later
  }

fn one_then
      (allowed : Bool) (ranges : List Range) (name : List UInt8) (later : List Bool)
    : List Bool =
  match name {
    Nil ↦ Cons Bool False (Nil Bool);
    Cons first rest ↦
      match later {
        Nil ↦ Nil Bool;
        Cons _ after ↦
          Cons
            Bool
            (bool_and (first_answer after) (is_allowed allowed ranges (uint8_to_int first)))
            (one_then allowed ranges rest after)
      }
  }

fn first_answer (answers : List Bool) : Bool =
  match answers {
    Nil ↦ False;
    Cons first _ ↦ first
  }

fn is_allowed (allowed : Bool) (ranges : List Range) (octet : Int) : Bool =
  match in_ranges ranges octet {
    True ↦ allowed;
    False ↦ bool_not allowed
  }

fn in_ranges (ranges : List Range) (octet : Int) : Bool =
  match ranges {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        MkRange from to ↦
          bool_or (bool_and (leq_int from octet) (leq_int octet to)) (in_ranges rest octet)
      }
  }
```

A `[` begins a list only if a `]` ends it. Otherwise it stands for itself. A `]`
or a `-` at the start of the list stands for itself too, `!` or `^` before it
all turns the list round, and `[:alpha:]` and the like name a kind of octet. A
pattern with a kind that does not exist fits nothing, and neither does one that
ends in a single `\`.

```ken
fn read_pattern (octets : List UInt8) : List Piece = read_pieces Zero octets

-- `skip` is how many octets have been read already, as part of the piece before.
fn read_pieces (skip : Nat) (octets : List UInt8) : List Piece =
  match octets {
    Nil ↦ Nil Piece;
    Cons first rest ↦
      match skip {
        Suc fewer ↦ read_pieces fewer rest;
        Zero ↦
          match first {
            42 ↦ Cons Piece AnyOctets (read_pieces Zero rest);
            63 ↦ Cons Piece (OneOctet False (Nil Range)) (read_pieces Zero rest);
            92 ↦
              match rest {
                Nil ↦ Cons Piece NoOctet (Nil Piece);
                Cons itself _ ↦ Cons Piece (exactly itself) (read_pieces once rest)
              };
            91 ↦
              match read_list rest {
                NoList ↦ Cons Piece (exactly first) (read_pieces Zero rest);
                BadList ↦ Cons Piece NoOctet (Nil Piece);
                AList allowed ranges used ↦
                  Cons Piece (OneOctet allowed ranges) (read_pieces used rest)
              };
            _ ↦ Cons Piece (exactly first) (read_pieces Zero rest)
          }
      }
  }

fn exactly (octet : UInt8) : Piece = OneOctet True (Cons Range (only octet) (Nil Range))

fn only (octet : UInt8) : Range = let code : Int = uint8_to_int octet in MkRange code code

-- A list and how many octets it takes after the `[`, no list at all, or one that makes the
-- pattern fit nothing.
data ListRead = NoList | BadList | AList Bool (List Range) Nat

fn read_list (octets : List UInt8) : ListRead =
  match octets {
    Nil ↦ NoList;
    Cons first rest ↦
      match first {
        33 ↦ read_members False True (Nil Range) once Zero rest;
        94 ↦ read_members False True (Nil Range) once Zero rest;
        _ ↦ read_members True True (Nil Range) Zero Zero octets
      }
  }

-- `used` counts the octets so far, and `skip` those that belong to the member before.
fn read_members
      (allowed : Bool)
      (at_start : Bool)
      (ranges : List Range)
      (used : Nat)
      (skip : Nat)
      (octets : List UInt8)
    : ListRead =
  match octets {
    Nil ↦ NoList;
    Cons first rest ↦
      match skip {
        Suc fewer ↦ read_members allowed at_start ranges (Suc used) fewer rest;
        Zero ↦
          match bool_and (is_code 93 first) (bool_not at_start) {
            True ↦ AList allowed ranges (Suc used);
            False ↦
              match read_member first rest {
                BadMember ↦ BadList;
                MkMember more behind ↦
                  read_members
                    allowed
                    False
                    (list_append Range more ranges)
                    (Suc used)
                    behind
                    rest
              }
          }
      }
  }

fn is_code (code : Int) (octet : UInt8) : Bool = eq_int (uint8_to_int octet) code

-- The octets that a member stands for, and how many octets it takes after its first.
data Member = MkMember (List Range) Nat | BadMember

fn read_member (first : UInt8) (rest : List UInt8) : Member =
  match read_atom True first rest {
    BadAtom ↦ BadMember;
    AKind ranges used ↦ MkMember ranges used;
    AnOctet from used ↦
      match end_of_range (without used rest) {
        None ↦ MkMember (Cons Range (only from) (Nil Range)) used;
        Some end ↦
          match end {
            BadAtom ↦ BadMember;
            AKind _ _ ↦ BadMember;
            AnOctet to more ↦
              MkMember
                (Cons Range (MkRange (uint8_to_int from) (uint8_to_int to)) (Nil Range))
                (add (Suc (Suc used)) more)
          }
      }
  }

fn without (count : Nat) (octets : List UInt8) : List UInt8 =
  match count {
    Zero ↦ octets;
    Suc fewer ↦
      match octets {
        Nil ↦ octets;
        Cons _ rest ↦ without fewer rest
      }
  }

-- What stands after a `-`, unless that is the end of the list.
fn end_of_range (octets : List UInt8) : Option Atom =
  match octets {
    Nil ↦ None Atom;
    Cons dash rest ↦
      match rest {
        Nil ↦ None Atom;
        Cons first more ↦
          match bool_and (is_code 45 dash) (bool_not (is_code 93 first)) {
            False ↦ None Atom;
            True ↦ Some Atom (read_atom False first more)
          }
      }
  }

-- One octet, or a kind of octet, and how many octets it takes after its first.
data Atom = AnOctet UInt8 Nat | AKind (List Range) Nat | BadAtom

-- `kinds`: whether `[:digit:]` and `[=a=]` may stand here.
fn read_atom (kinds : Bool) (first : UInt8) (rest : List UInt8) : Atom =
  match first {
    92 ↦
      match rest {
        Nil ↦ BadAtom;
        Cons itself _ ↦ AnOctet itself once
      };
    91 ↦
      match rest {
        Nil ↦ AnOctet first Zero;
        Cons second more ↦
          match second {
            46 ↦ read_symbol more;
            58 ↦
              match kinds {
                True ↦ read_kind (list_to_bytes more);
                False ↦ AnOctet first Zero
              };
            61 ↦
              match kinds {
                True ↦ read_equals more;
                False ↦ AnOctet first Zero
              };
            _ ↦ AnOctet first Zero
          }
      };
    _ ↦ AnOctet first Zero
  }

-- `[.-.]` stands for the octet in it.
fn read_symbol (octets : List UInt8) : Atom =
  match octets {
    Nil ↦ BadAtom;
    Cons itself rest ↦
      match closes 46 rest {
        True ↦ AnOctet itself four;
        False ↦ BadAtom
      }
  }

fn read_equals (octets : List UInt8) : Atom =
  match octets {
    Nil ↦ BadAtom;
    Cons itself rest ↦
      match closes 61 rest {
        True ↦ AKind (Cons Range (only itself) (Nil Range)) four;
        False ↦ AnOctet (91 : UInt8) Zero
      }
  }

fn closes (sign : Int) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match rest {
        Nil ↦ False;
        Cons second _ ↦ bool_and (is_code sign first) (is_code 93 second)
      }
  }

data NamedKind = MkNamedKind Bytes (List Range)

fn read_kind (text : Bytes) : Atom =
  match filter NamedKind (names_kind text) named_kinds {
    Cons found _ ↦
      match found {
        MkNamedKind name ranges ↦ AKind ranges (Suc (length UInt8 (bytes_to_list name)))
      };
    Nil ↦
      match ends_a_name (bytes_to_list text) {
        True ↦ BadAtom;
        False ↦ AnOctet (91 : UInt8) Zero
      }
  }

fn names_kind (text : Bytes) (kind : NamedKind) : Bool =
  match kind {
    MkNamedKind name _ ↦ starts_with name text
  }

-- Whether small letters and then `:]` come first.
fn ends_a_name (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      match in_ranges (Cons Range small_letters (Nil Range)) (uint8_to_int first) {
        True ↦ ends_a_name rest;
        False ↦ closes 58 octets
      }
  }

const small_letters : Range = MkRange 97 122

const capitals : Range = MkRange 65 90

const digits : Range = MkRange 48 57

fn ranges_2 (a : Range) (b : Range) : List Range = Cons Range a (Cons Range b (Nil Range))

const named_kinds : List NamedKind =
  Cons NamedKind (MkNamedKind b"alpha:]" (ranges_2 small_letters capitals))
  (Cons NamedKind (MkNamedKind b"digit:]" (Cons Range digits (Nil Range)))
  (Cons NamedKind (MkNamedKind b"alnum:]" (Cons Range digits (ranges_2 small_letters capitals)))
  (Cons NamedKind (MkNamedKind b"upper:]" (Cons Range capitals (Nil Range)))
  (Cons NamedKind (MkNamedKind b"lower:]" (Cons Range small_letters (Nil Range)))
  (Cons NamedKind (MkNamedKind b"space:]" (ranges_2 (MkRange 9 13) (MkRange 32 32)))
  (Cons NamedKind (MkNamedKind b"blank:]" (ranges_2 (MkRange 9 9) (MkRange 32 32)))
  (Cons
    NamedKind
    (MkNamedKind
      b"punct:]"
      (list_append
        Range
        (ranges_2 (MkRange 33 47) (MkRange 58 64))
        (ranges_2 (MkRange 91 96) (MkRange 123 126))))
  (Cons NamedKind (MkNamedKind b"print:]" (Cons Range (MkRange 32 126) (Nil Range)))
  (Cons NamedKind (MkNamedKind b"graph:]" (Cons Range (MkRange 33 126) (Nil Range)))
  (Cons NamedKind (MkNamedKind b"cntrl:]" (ranges_2 (MkRange 0 31) (MkRange 127 127)))
  (Cons
    NamedKind
    (MkNamedKind b"xdigit:]" (Cons Range digits (ranges_2 (MkRange 97 102) (MkRange 65 70))))
  (Nil NamedKind))))))))))))
```

## Operands

An empty operand names no file. The filesystem capability would take it for the
working directory, so the tool refuses it before it looks at anything. An
operand that cannot be looked at is reported at once, in the order of the
command line. The files come first, and then the directories, each group in its
own order.

A link that is followed only [if it leads to a directory](#what-was-asked-for)
stands for itself if it leads to something else, to nothing, or back to itself.
It is an error if it leads *through* a file, such as `lx -> f/x` where `f` is a
file.

```ken
proc list_operands
      (cap : Cap APartial) (how : How) (run : Run)
    : HostIO APartial ExitCode
    visits [FS, System, Clock, Console] =
  host_bind
    APartial
    Looked
    ExitCode
    (look_at_operands cap how (operands_of how) (Nil Entry) run)
    (λlooked.
      match looked {
        MkLooked newest later ↦
          list_found
            cap
            how
            (in_order (order_of how) (with_spaces how (operands_of how) (reverse Entry newest)))
            later
      })

-- Entries, the last one first, and the state after them.
data Looked = MkLooked (List Entry) Run

proc look_at_operands
      (cap : Cap APartial) (how : How) (operands : List Bytes) (newest : List Entry) (run : Run)
    : HostIO APartial Looked
    visits [FS, Console] =
  match operands {
    Nil ↦ host_pure APartial Looked (MkLooked newest run);
    Cons operand rest ↦
      host_bind
        APartial
        (Result IOError Entry)
        Looked
        (look_at_operand cap how operand)
        (λlooked.
          match looked {
            Ok entry ↦ look_at_operands cap how rest (Cons Entry entry newest) run;
            Err reason ↦
              host_bind
                APartial
                Run
                Looked
                (complain serious (cannot_access operand reason) run)
                (λlater. look_at_operands cap how rest newest later)
          })
  }

proc look_at_operand
      (cap : Cap APartial) (how : How) (operand : Bytes)
    : HostIO APartial (Result IOError Entry)
    visits [FS] =
  match operand {
    b"" ↦ host_pure APartial (Result IOError Entry) (Err IOError Entry IOError.NotFound);
    _ ↦
      host_bind
        APartial
        (Result IOError FileMetadata)
        (Result IOError Entry)
        (look_at_given cap (links_of how) operand)
        (λseen.
          match seen {
            Err reason ↦ host_pure APartial (Result IOError Entry) (Err IOError Entry reason);
            Ok facts ↦
              host_bind
                APartial
                Entry
                (Result IOError Entry)
                (described cap how operand operand facts NotKnown)
                (λentry. host_pure APartial (Result IOError Entry) (Ok IOError Entry entry))
          })
  }

proc look_at_given
      (cap : Cap APartial) (links : LinkRule) (path : Bytes)
    : HostIO APartial (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    APartial
    (Result IOError FileMetadata)
    (Result IOError FileMetadata)
    (look cap path)
    (λitself.
      match itself {
        Err _ ↦ host_pure APartial (Result IOError FileMetadata) itself;
        Ok facts ↦
          match is_link (metadata_kind facts) {
            False ↦ host_pure APartial (Result IOError FileMetadata) itself;
            True ↦
              match links {
                NoLinks ↦ host_pure APartial (Result IOError FileMetadata) itself;
                GivenLinks ↦ look_through cap path;
                AllLinks ↦ look_through cap path;
                GivenDirectories ↦
                  host_bind
                    APartial
                    (Result IOError FileMetadata)
                    (Result IOError FileMetadata)
                    (look_through cap path)
                    (λbehind.
                      host_pure
                        APartial
                        (Result IOError FileMetadata)
                        (directory_or_link itself behind))
              }
          }
      })

fn directory_or_link
      (itself : Result IOError FileMetadata) (behind : Result IOError FileMetadata)
    : Result IOError FileMetadata =
  match behind {
    Ok facts ↦
      match is_directory (metadata_kind facts) {
        True ↦ behind;
        False ↦ itself
      };
    Err reason ↦
      match leads_nowhere reason {
        True ↦ itself;
        False ↦ behind
      }
  }

-- 2 is `No such file or directory`, and 40 `Too many levels of symbolic links`.
fn leads_nowhere (reason : IOError) : Bool =
  match io_error_errno reason {
    None ↦ False;
    Some number ↦
      match number {
        2 ↦ True;
        40 ↦ True;
        _ ↦ False
      }
  }

proc list_found
      (cap : Cap APartial) (how : How) (entries : List Entry) (run : Run)
    : HostIO APartial ExitCode
    visits [FS, System, Clock, Console] =
  match themselves (choice_of how) {
    True ↦
      host_bind
        APartial
        Run
        ExitCode
        (print_entries how (operands_of how) entries entries run)
        (λlater. finish later);
    False ↦
      let
        files : List Entry = filter Entry is_no_directory entries;
        directories : List Entry = filter Entry entry_is_directory entries
      in
        host_bind
          APartial
          Run
          ExitCode
          (print_files how entries files directories run)
          (λlater.
            host_bind
              APartial
              Run
              ExitCode
              (list_directories cap how deepest GivenOne directories later)
              (λend. finish end))
  }

-- A blank line stands between the files and the directories, also if none of these can be
-- listed.
proc print_files
      (how : How) (all : List Entry) (files : List Entry) (directories : List Entry) (run : Run)
    : HostIO APartial Run
    visits [System, Clock, Console] =
  match files {
    Nil ↦ host_pure APartial Run run;
    Cons _ _ ↦
      host_bind
        APartial
        Run
        Run
        (print_entries how (operands_of how) all files run)
        (λlater.
          match directories {
            Nil ↦ host_pure APartial Run later;
            Cons _ _ ↦ put b"\n" later
          })
  }
```

## A directory

A directory is opened and read to its end before anything of it is printed. The
listing then has, in this order: its header, messages about its entries, the
total of their blocks with `-l` or `-s`, and the lines. With `-R` the
directories in it follow, in the order of the lines.

With `-L` and `-R` a link can lead back to a directory whose listing is going
on. Such a directory is reported and not listed again. Without `-L` no link is
followed below an operand, so there is nothing to compare.

```ken
-- How a directory came to be listed: as an operand, or below others. These are the ones on the
-- way down, for -L.
data Below = GivenOne | BelowOthers (List Identity)

data Identity = MkIdentity Int Int (Option Int)

-- The bound on the depth. A path of so many names is longer than any that GNU can open.
const deepest : Nat = mul sixty_four sixty_four

proc list_directories
      (cap : Cap APartial)
      (how : How)
      (levels : Nat)
      (below : Below)
      (directories : List Entry)
      (run : Run)
    : HostIO APartial Run
    visits [FS, System, Clock, Console] =
  match directories {
    Nil ↦ host_pure APartial Run run;
    Cons first rest ↦
      host_bind
        APartial
        Run
        Run
        (list_directory cap how levels below first run)
        (λlater. list_directories cap how levels below rest later)
  }

proc list_directory
      (cap : Cap APartial)
      (how : How)
      (levels : Nat)
      (below : Below)
      (directory : Entry)
      (run : Run)
    : HostIO APartial Run
    visits [FS, System, Clock, Console] =
  let
    path : Bytes = entry_path directory;
    weight : Weight = weight_of below
  in
    match levels {
      Zero ↦ complain weight (cannot_open path (errno_text 36)) run;
      Suc fewer ↦
        host_bind
          APartial
          Reading
          Run
          (read_directory cap path)
          (λreading.
            match reading {
              NotOpened reason ↦ complain weight (cannot_open path reason) run;
              MkReading listed problem ↦
                host_bind
                  APartial
                  Way
                  Run
                  (way_down cap how below path)
                  (λway.
                    match way {
                      Loop ↦ complain serious (already_listed path) run;
                      GoesOn onward ↦
                        list_read cap how fewer onward directory listed problem weight run
                    })
            })
    }

-- An operand that fails makes the exit code 2, and anything below it 1.
fn weight_of (below : Below) : Weight =
  match below {
    GivenOne ↦ serious;
    BelowOthers _ ↦ minor
  }

data Way = Loop | GoesOn Below

proc way_down
      (cap : Cap APartial) (how : How) (below : Below) (path : Bytes)
    : HostIO APartial Way
    visits [FS] =
  let above : List Identity =
    match below {
      GivenOne ↦ Nil Identity;
      BelowOthers others ↦ others
    }
  in
    match bool_and (recursive (choice_of how)) (follows_all how) {
      False ↦ host_pure APartial Way (GoesOn (BelowOthers above));
      True ↦
        host_bind
          APartial
          (Result IOError FileMetadata)
          Way
          (look_through cap path)
          (λseen.
            host_pure
              APartial
              Way
              (match seen {
                Err _ ↦ GoesOn (BelowOthers above);
                Ok facts ↦
                  let identity : Identity =
                    MkIdentity
                      (metadata_device_major facts)
                      (metadata_device_minor facts)
                      (metadata_inode facts)
                  in
                    match is_among identity above {
                      True ↦ Loop;
                      False ↦ GoesOn (BelowOthers (Cons Identity identity above))
                    }
              }))
    }

fn is_among (identity : Identity) (others : List Identity) : Bool =
  match others {
    Nil ↦ False;
    Cons first rest ↦ bool_or (same_identity identity first) (is_among identity rest)
  }

fn same_identity (a : Identity) (b : Identity) : Bool =
  match a {
    MkIdentity a_major a_minor a_inode ↦
      match b {
        MkIdentity b_major b_minor b_inode ↦
          bool_and
            (bool_and (eq_int a_major b_major) (eq_int a_minor b_minor))
            (same_number a_inode b_inode)
      }
  }

-- A number that is not known is the same as none.
fn same_number (a : Option Int) (b : Option Int) : Bool =
  match a {
    None ↦ False;
    Some known ↦
      match b {
        None ↦ False;
        Some other ↦ eq_int known other
      }
  }

proc list_read
      (cap : Cap APartial)
      (how : How)
      (levels : Nat)
      (onward : Below)
      (directory : Entry)
      (listed : List DirEntry)
      (problem : Option Bytes)
      (weight : Weight)
      (run : Run)
    : HostIO APartial Run
    visits [FS, System, Clock, Console] =
  let path : Bytes =
    entry_path directory
  in
    host_bind
      APartial
      Run
      Run
      (put_header how path run)
      (λafter_header.
        host_bind
          APartial
          Run
          Run
          (complain_if weight path problem after_header)
          (λbefore.
            host_bind
              APartial
              Looked
              Run
              (look_at_entries
                cap
                how
                path
                (parent_known directory)
                (chosen_entries (choice_of how) listed)
                (Nil Entry)
                before)
              (λlooked.
                match looked {
                  MkLooked newest later ↦
                    print_and_go_on
                      cap
                      how
                      levels
                      onward
                      (in_order
                        (order_of how)
                        (with_spaces how (names_of newest) (reverse Entry newest)))
                      later
                })))

proc print_and_go_on
      (cap : Cap APartial)
      (how : How)
      (levels : Nat)
      (onward : Below)
      (entries : List Entry)
      (run : Run)
    : HostIO APartial Run
    visits [FS, System, Clock, Console] =
  host_bind
    APartial
    Run
    Run
    (put_total how entries run)
    (λafter_total.
      host_bind
        APartial
        Run
        Run
        (print_entries how (names_of entries) entries entries after_total)
        (λprinted.
          match recursive (choice_of how) {
            False ↦ host_pure APartial Run printed;
            True ↦
              list_directories cap how levels onward (filter Entry goes_deeper entries) printed
          }))
```

A failed close loses nothing, and GNU does not report it. So the entries come
back through `ResourceBodyErr`: `withDirectory` keeps a body's error beside a
release error, but drops a body's value.

A read that fails half way is reported, and what was read before it is still
listed. A directory that has not ended after 2^16 reads is reported in the same
way.

```ken
-- The entries, with the reason if they are not all, or why there are none.
data Reading = NotOpened Bytes | MkReading (List DirEntry) (Option Bytes)

const batch_doublings : Nat = mul four four

proc read_directory (cap : Cap APartial) (path : Bytes) : HostIO APartial Reading visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Reading Reading))
    Reading
    (withDirectory APartial Reading Reading cap path (λdir. read_entries dir))
    (λopened.
      host_pure
        APartial
        Reading
        (match opened {
          Err failure ↦ NotOpened (io_error_text (cause failure));
          Ok bracket ↦
            match bracket {
              ResourceBracketOk reading ↦ reading;
              ResourceBracketBodyError reading ↦ reading;
              ResourceBracketReleaseError failure ↦
                MkReading (Nil DirEntry) (Some Bytes (resource_reason failure));
              ResourceBracketBodyAndReleaseError reading _ ↦ reading
            }
        }))

proc read_entries
      (dir : DirectoryHandle)
    : HostIO APartial (ResourceBodyResult Reading Reading)
    visits [FS] =
  host_bind
    APartial
    DirectoryListing
    (ResourceBodyResult Reading Reading)
    (readDirectoryEntries APartial dir batch_doublings)
    (λlisting.
      host_pure
        APartial
        (ResourceBodyResult Reading Reading)
        (ResourceBodyErr
          Reading
          Reading
          (match listing {
            DirectoryListed entries ↦ MkReading entries (None Bytes);
            DirectoryExceeded entries ↦
              MkReading entries (Some Bytes b"it does not come to an end");
            DirectoryUnreadable entries failure ↦
              MkReading entries (Some Bytes (resource_reason failure))
          })))

fn cause (failure : FileError) : IOError =
  match failure {
    MkFileError _ _ reason ↦ reason
  }

fn resource_reason (failure : ResourceError) : Bytes =
  match resource_io_error failure {
    Some reason ↦ io_error_text reason;
    None ↦ b"Unrecognized error"
  }

-- The host leaves `.` and `..` out. With -a they come first.
fn chosen_entries (choice : Choice) (listed : List DirEntry) : List DirEntry =
  filter
    DirEntry
    (entry_is_chosen choice)
    (match lists_the_two choice {
      False ↦ listed;
      True ↦
        Cons DirEntry (DirEntry.MkDirEntry b"." FileKind.KDirectory)
        (Cons DirEntry (DirEntry.MkDirEntry b".." FileKind.KDirectory)
        listed)
    })

fn lists_the_two (choice : Choice) : Bool =
  match choice {
    MkChoice dots _ _ _ _ _ ↦
      match dots {
        AllDots ↦ True;
        NotTheTwo ↦ False;
        NoDots ↦ False
      }
  }

fn entry_is_chosen (choice : Choice) (entry : DirEntry) : Bool =
  match entry {
    DirEntry.MkDirEntry name _ ↦ is_chosen choice name
  }
```

## Looking at an entry

The listing of a directory has the kind of each entry. GNU looks at an entry
itself only if more is needed, and so does the tool: an entry of a directory
that may be read but not searched is listed with `ls`, and is an error with `ls
-l`.

- `-l`, `-s`, `-i` and an order by time or size look at every entry.
- `-F` looks at files, to see whether they are programs.
- `-L` looks through links if the kind of what they lead to matters.
- `--group-directories-first` looks at links.

An entry that cannot be looked at is reported and still has its line, with a `?`
for each thing that is not known.

**`..` of the working directory is out of sight.** It lies outside the
capability, so its line has only `?`. That is no failure: there is no message,
and the exit code stays 0. For any other directory the tool finds where `..` is.
If a link is on the way, that takes a look at the path, by
`Capability.Filesystem.Path.Resolve`.

```ken
-- An entry: its name and its path, its kind, what is known of it, what it leads to if it is a
-- link, its rank in the order, and where its `..` is.
data Entry = MkEntry Bytes Bytes FileKind (Option FileMetadata) Target (List Int) Parent

-- The text of a link, and the kind of what it leads to. Each is looked up only if the listing
-- shows it.
data Target = MkTarget (Option Bytes) (Option FileMetadata)

data Parent = AboveScope | ParentAt Bytes | NotKnown

const no_target : Target = MkTarget (None Bytes) (None FileMetadata)

fn entry_name (entry : Entry) : Bytes =
  match entry {
    MkEntry name _ _ _ _ _ _ ↦ name
  }

fn entry_path (entry : Entry) : Bytes =
  match entry {
    MkEntry _ path _ _ _ _ _ ↦ path
  }

fn entry_kind (entry : Entry) : FileKind =
  match entry {
    MkEntry _ _ kind _ _ _ _ ↦ kind
  }

fn entry_facts (entry : Entry) : Option FileMetadata =
  match entry {
    MkEntry _ _ _ facts _ _ _ ↦ facts
  }

fn entry_target (entry : Entry) : Target =
  match entry {
    MkEntry _ _ _ _ target _ _ ↦ target
  }

fn entry_rank (entry : Entry) : List Int =
  match entry {
    MkEntry _ _ _ _ _ rank _ ↦ rank
  }

fn parent_known (entry : Entry) : Parent =
  match entry {
    MkEntry _ _ _ _ _ _ parent ↦ parent
  }

fn entry_is_directory (entry : Entry) : Bool = is_directory (entry_kind entry)

fn is_no_directory (entry : Entry) : Bool = bool_not (entry_is_directory entry)

fn goes_deeper (entry : Entry) : Bool =
  bool_and (entry_is_directory entry) (bool_not (is_one_of_two (entry_name entry)))

fn is_directory (kind : FileKind) : Bool =
  match kind {
    FileKind.KDirectory ↦ True;
    FileKind.KFile ↦ False;
    FileKind.KSymlink ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

fn is_link (kind : FileKind) : Bool =
  match kind {
    FileKind.KSymlink ↦ True;
    FileKind.KDirectory ↦ False;
    FileKind.KFile ↦ False;
    FileKind.KOther ↦ False;
    FileKind.KFifo ↦ False;
    FileKind.KSocket ↦ False;
    FileKind.KBlockDevice ↦ False;
    FileKind.KCharDevice ↦ False
  }

-- What the listing has to know of an entry of this kind.
fn must_look (how : How) (kind : FileKind) : Bool =
  match looks_at_all how {
    True ↦ True;
    False ↦
      match kind {
        FileKind.KFile ↦ marks_every_kind how;
        FileKind.KSymlink ↦
          bool_or
            (groups_directories how)
            (bool_and
              (follows_all how)
              (bool_or (marks_something how) (recursive (choice_of how))));
        FileKind.KOther ↦
          bool_or
            (marks_something how)
            (bool_or (groups_directories how) (recursive (choice_of how)));
        FileKind.KDirectory ↦ False;
        FileKind.KFifo ↦ False;
        FileKind.KSocket ↦ False;
        FileKind.KBlockDevice ↦ False;
        FileKind.KCharDevice ↦ False
      }
  }

fn looks_at_all (how : How) : Bool =
  let columns : Columns =
    columns_of how
  in
    bool_or
      (bool_or (shows Long columns) (bool_or (shows Blocks columns) (shows Inode columns)))
      (match order_of how {
        MkOrder key _ _ _ ↦
          match key {
            ByTime ↦ True;
            BySize ↦ True;
            ByName ↦ False;
            ByVersion ↦ False;
            ByExtension ↦ False;
            ByWidth ↦ False;
            AsListed ↦ False
          }
      })

proc look_at_entries
      (cap : Cap APartial)
      (how : How)
      (directory : Bytes)
      (parent : Parent)
      (listed : List DirEntry)
      (newest : List Entry)
      (run : Run)
    : HostIO APartial Looked
    visits [FS, Console] =
  match listed {
    Nil ↦ host_pure APartial Looked (MkLooked newest run);
    Cons first rest ↦
      match first {
        DirEntry.MkDirEntry name kind ↦
          host_bind
            APartial
            Sight
            Looked
            (look_at_entry cap how directory parent name kind)
            (λsight.
              match sight {
                MkSight entry problem ↦
                  match problem {
                    None ↦
                      look_at_entries
                        cap
                        how
                        directory
                        parent
                        rest
                        (Cons Entry entry newest)
                        run;
                    Some message ↦
                      host_bind
                        APartial
                        Run
                        Looked
                        (complain minor message run)
                        (λlater.
                          look_at_entries
                            cap
                            how
                            directory
                            parent
                            rest
                            (Cons Entry entry newest)
                            later)
                  }
              })
      }
  }

-- An entry, and what to report if it could not be looked at.
data Sight = MkSight Entry (Option Bytes)

proc look_at_entry
      (cap : Cap APartial)
      (how : How)
      (directory : Bytes)
      (parent : Parent)
      (name : Bytes)
      (kind : FileKind)
    : HostIO APartial Sight
    visits [FS] =
  let
    path : Bytes = joined directory name;
    below : Parent = parent_of_child kind directory
  in
    match must_look how kind {
      False ↦ host_pure APartial Sight (MkSight (unseen how name path kind below) (None Bytes));
      True ↦
        host_bind
          APartial
          Glance
          Sight
          (glance_at cap how directory parent name path)
          (λglance.
            match glance {
              Hidden ↦
                host_pure
                  APartial
                  Sight
                  (MkSight (unseen how name path kind below) (None Bytes));
              Failed reason ↦
                host_pure
                  APartial
                  Sight
                  (MkSight
                    (unseen how name path kind below)
                    (Some Bytes (cannot_access (short_path directory name) reason)));
              Seen facts ↦
                host_bind
                  APartial
                  Entry
                  Sight
                  (described cap how name path facts below)
                  (λentry. host_pure APartial Sight (MkSight entry (None Bytes)))
            })
    }

-- Messages name an entry of the working directory without `./`, though a header has it.
fn short_path (directory : Bytes) (name : Bytes) : Bytes =
  match directory {
    b"." ↦ name;
    _ ↦ joined directory name
  }

-- A directory that is no link lies in the one where it is listed.
fn parent_of_child (kind : FileKind) (directory : Bytes) : Parent =
  match is_directory kind {
    True ↦ ParentAt (joined directory b".");
    False ↦ NotKnown
  }

fn unseen
      (how : How) (name : Bytes) (path : Bytes) (kind : FileKind) (parent : Parent)
    : Entry =
  MkEntry
    name
    path
    kind
    (None FileMetadata)
    no_target
    (rank how name (None FileMetadata))
    parent

data Glance = Hidden | Failed IOError | Seen FileMetadata

proc glance_at
      (cap : Cap APartial)
      (how : How)
      (directory : Bytes)
      (parent : Parent)
      (name : Bytes)
      (path : Bytes)
    : HostIO APartial Glance
    visits [FS] =
  match name {
    b".." ↦ glance_at_parent cap directory parent;
    _ ↦
      host_bind
        APartial
        (Result IOError FileMetadata)
        Glance
        (look_at_given
          cap
          (match follows_all how {
            True ↦ AllLinks;
            False ↦ NoLinks
          })
          path)
        (λseen. host_pure APartial Glance (glance_of seen))
  }

fn glance_of (seen : Result IOError FileMetadata) : Glance =
  match seen {
    Err reason ↦ Failed reason;
    Ok facts ↦ Seen facts
  }

-- `..` can be reached only through a directory that may be searched, as `.` can.
proc glance_at_parent
      (cap : Cap APartial) (directory : Bytes) (parent : Parent)
    : HostIO APartial Glance
    visits [FS] =
  host_bind
    APartial
    (Result IOError FileMetadata)
    Glance
    (look cap (joined directory b"."))
    (λitself.
      match itself {
        Err reason ↦ host_pure APartial Glance (Failed reason);
        Ok _ ↦
          host_bind
            APartial
            Parent
            Glance
            (find_parent cap directory parent)
            (λfound.
              match found {
                AboveScope ↦ host_pure APartial Glance Hidden;
                NotKnown ↦ host_pure APartial Glance Hidden;
                ParentAt path ↦
                  host_bind
                    APartial
                    (Result IOError FileMetadata)
                    Glance
                    (look cap path)
                    (λseen. host_pure APartial Glance (glance_of seen))
              })
      })

-- The names that `resolve` gives are those from the working directory down, since that is
-- what it takes for the root.
proc find_parent
      (cap : Cap APartial) (directory : Bytes) (parent : Parent)
    : HostIO APartial Parent
    visits [FS] =
  match parent {
    AboveScope ↦ host_pure APartial Parent AboveScope;
    ParentAt path ↦ host_pure APartial Parent (ParentAt path);
    NotKnown ↦
      host_bind
        APartial
        Answer
        Parent
        (resolve APartial (job_in APartial cap AllPresent b"/") Follow directory)
        (λanswer.
          host_pure
            APartial
            Parent
            (match answer {
              Resolved names _ ↦
                match names {
                  Nil ↦ AboveScope;
                  Cons _ above ↦ ParentAt (path_from_here (reverse Name above))
                };
              Fails _ ↦ AboveScope;
              CannotTell ↦ AboveScope
            }))
  }

fn path_from_here (names : List Name) : Bytes =
  match names {
    Nil ↦ b".";
    Cons _ _ ↦ path_render (MkPath False (segments_of names))
  }

-- The text and the target of a link are looked up if the listing shows them.
proc described
      (cap : Cap APartial)
      (how : How)
      (name : Bytes)
      (path : Bytes)
      (facts : FileMetadata)
      (parent : Parent)
    : HostIO APartial Entry
    visits [FS] =
  let
    kind : FileKind = metadata_kind facts;
    known : Option FileMetadata = Some FileMetadata facts
  in
    match is_link kind {
      False ↦
        host_pure
          APartial
          Entry
          (MkEntry name path kind known no_target (rank how name known) parent);
      True ↦
        host_bind
          APartial
          (Option Bytes)
          Entry
          (text_if_shown cap how path)
          (λtext.
            host_bind
              APartial
              (Option FileMetadata)
              Entry
              (behind_if_needed cap how path)
              (λbehind.
                host_pure
                  APartial
                  Entry
                  (MkEntry
                    name
                    path
                    kind
                    known
                    (MkTarget text behind)
                    (rank how name known)
                    parent)))
    }

proc text_if_shown
      (cap : Cap APartial) (how : How) (path : Bytes)
    : HostIO APartial (Option Bytes)
    visits [FS] =
  match shows Long (columns_of how) {
    False ↦ host_pure APartial (Option Bytes) (None Bytes);
    True ↦
      host_bind
        APartial
        (Result FileError Bytes)
        (Option Bytes)
        (host_fs APartial (Result FileError Bytes) (read_link APartial cap path))
        (λread.
          host_pure
            APartial
            (Option Bytes)
            (match read {
              Err _ ↦ None Bytes;
              Ok text ↦ Some Bytes text
            }))
  }

proc behind_if_needed
      (cap : Cap APartial) (how : How) (path : Bytes)
    : HostIO APartial (Option FileMetadata)
    visits [FS] =
  match bool_or
    (groups_directories how)
    (bool_and (shows Long (columns_of how)) (marks_kinds how)) {
    False ↦ host_pure APartial (Option FileMetadata) (None FileMetadata);
    True ↦
      host_bind
        APartial
        (Result IOError FileMetadata)
        (Option FileMetadata)
        (look_through cap path)
        (λseen.
          host_pure
            APartial
            (Option FileMetadata)
            (match seen {
              Err _ ↦ None FileMetadata;
              Ok facts ↦ Some FileMetadata facts
            }))
  }

-- The entry itself, also if it is a link.
proc look
      (cap : Cap APartial) (path : Bytes)
    : HostIO APartial (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    APartial
    (Result FileError FileMetadata)
    (Result IOError FileMetadata)
    (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap path))
    (λseen.
      host_pure
        APartial
        (Result IOError FileMetadata)
        (match seen {
          Ok facts ↦ Ok IOError FileMetadata facts;
          Err failure ↦ Err IOError FileMetadata (cause failure)
        }))

-- What a path leads to. This needs no permission to read it.
proc look_through
      (cap : Cap APartial) (path : Bytes)
    : HostIO APartial (Result IOError FileMetadata)
    visits [FS] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult ResourceError FileMetadata))
    (Result IOError FileMetadata)
    (withResource
      APartial
      ResourceError
      FileMetadata
      cap
      path
      ResourceOpenMode.ResourceMetadata
      (λfile. facts_of_open file))
    (λopened.
      host_pure
        APartial
        (Result IOError FileMetadata)
        (match opened {
          Err failure ↦ Err IOError FileMetadata (cause failure);
          Ok bracket ↦ facts_of_bracket bracket
        }))

proc facts_of_open
      (file : Resource ResourceKind.FsHandle)
    : HostIO APartial (ResourceBodyResult ResourceError FileMetadata)
    visits [FS] =
  host_bind
    APartial
    (Result ResourceError FileMetadata)
    (ResourceBodyResult ResourceError FileMetadata)
    (resourceMetadata APartial file)
    (λseen.
      host_pure
        APartial
        (ResourceBodyResult ResourceError FileMetadata)
        (match seen {
          Ok facts ↦ ResourceBodyOk ResourceError FileMetadata facts;
          Err failure ↦ ResourceBodyErr ResourceError FileMetadata failure
        }))

fn facts_of_bracket
      (bracket : ResourceBracketResult ResourceError FileMetadata)
    : Result IOError FileMetadata =
  match bracket {
    ResourceBracketOk facts ↦ Ok IOError FileMetadata facts;
    ResourceBracketBodyError failure ↦ Err IOError FileMetadata (error_of failure);
    ResourceBracketReleaseError failure ↦ Err IOError FileMetadata (error_of failure);
    ResourceBracketBodyAndReleaseError failure _ ↦ Err IOError FileMetadata (error_of failure)
  }

fn error_of (failure : ResourceError) : IOError =
  match resource_io_error failure {
    Some reason ↦ reason;
    None ↦ IOError.InvalidInput
  }

-- A path to an entry: the directory's own path, a slash unless it ends in one, and the name.
fn joined (directory : Bytes) (name : Bytes) : Bytes =
  bytes_concat
    directory
    (match ends_in_slash directory {
      True ↦ name;
      False ↦ bytes_concat b"/" name
    })

fn ends_in_slash (path : Bytes) : Bool =
  match bytes_slice path (sub_int (bytes_length path) 1) 1 {
    None ↦ False;
    Some last ↦
      match last {
        b"/" ↦ True;
        _ ↦ False
      }
  }
```

## Order

Each entry gets its rank when it is looked at: a list of numbers that is
compared as versions are, number by number.

| Order | Rank | Listed first |
|---|---|---|
| name | none | |
| `-t` | the nanoseconds since 1970, negated | the newest |
| `-S` | the size, negated | the largest |
| `-v` | the key of `Data.Text.VersionOrder` | the lowest version |
| `-X` | the octets from the last dot on | names without a dot |
| `--sort=width` | the number of printable octets | the narrowest |

In the long format a name that gets [a space before it](#names) for the quotes
of another is wider by that space. This is known only when all names are, so
`with_spaces` adds it to the ranks then.

Entries of the same rank are in the order of their names. An entry that could
not be looked at counts as empty and of 1970. `-r` turns all of this round, but
for `--group-directories-first`, whose directories stay in front. Links to
directories count as directories there.

```ken
fn rank (how : How) (name : Bytes) (facts : Option FileMetadata) : List Int =
  match order_of how {
    MkOrder key stamp _ _ ↦
      match key {
        ByName ↦ Nil Int;
        AsListed ↦ Nil Int;
        ByVersion ↦ version_key name;
        ByExtension ↦ codes (extension (bytes_to_list name));
        ByWidth ↦ single (width_of (written_name how name));
        ByTime ↦
          single
            (match facts {
              None ↦ 0;
              Some known ↦ sub_int 0 (time_or_before (stamp_of stamp known))
            });
        BySize ↦
          single
            (match facts {
              None ↦ 0;
              Some known ↦ sub_int 0 (metadata_size known)
            })
      }
  }

fn with_spaces (how : How) (names : List Bytes) (entries : List Entry) : List Entry =
  match bool_and (is_by_width how) (some_quoted how names) {
    False ↦ entries;
    True ↦ map Entry Entry (wider_if_unquoted how) entries
  }

fn is_by_width (how : How) : Bool =
  match order_of how {
    MkOrder key _ _ _ ↦
      match key {
        ByWidth ↦ True;
        ByName ↦ False;
        ByTime ↦ False;
        BySize ↦ False;
        ByVersion ↦ False;
        ByExtension ↦ False;
        AsListed ↦ False
      }
  }

fn wider_if_unquoted (how : How) (entry : Entry) : Entry =
  match entry {
    MkEntry name path kind facts target _ parent ↦
      let text : Text =
        written how False name
      in
        MkEntry
          name
          path
          kind
          facts
          target
          (single
            (match is_quoted text {
              True ↦ width_of (text_octets text);
              False ↦ add_int (width_of (text_octets text)) 1
            }))
          parent
  }

fn single (number : Int) : List Int = Cons Int number (Nil Int)

fn codes (octets : List UInt8) : List Int = map UInt8 Int uint8_to_int octets

-- From the last dot on, or nothing.
fn extension (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ Nil UInt8;
    Cons _ rest ↦
      match extension rest {
        Cons dot more ↦ Cons UInt8 dot more;
        Nil ↦
          match is_dot octets {
            True ↦ octets;
            False ↦ Nil UInt8
          }
      }
  }

fn instant_of (stamp : Stamp) (facts : FileMetadata) : Option Instant =
  match stamp {
    Written ↦ metadata_modified facts;
    LastRead ↦ metadata_accessed facts;
    Changed ↦ metadata_changed facts;
    Made ↦ metadata_born facts
  }

fn stamp_of (stamp : Stamp) (facts : FileMetadata) : Option Int =
  match instant_of stamp facts {
    None ↦ None Int;
    Some at ↦
      match at {
        Instant.MkInstant nanos ↦ Some Int nanos
      }
  }

-- A time that the file system does not keep comes just before 1970, as with GNU.
fn time_or_before (nanos : Option Int) : Int =
  match nanos {
    Some known ↦ known;
    None ↦ sub_int 0 1000000001
  }

fn before (order : Order) : Entry → Entry → Bool =
  match order {
    MkOrder _ _ backwards directories_first ↦
      then_by
        Entry
        (by_key Entry (List Int) (group_of directories_first) version_key_leq)
        (turned Entry by_rank_and_name backwards)
  }

const by_rank_and_name : Entry → Entry → Bool =
  then_by
    Entry
    (by_key Entry (List Int) entry_rank version_key_leq)
    (by_key Entry Bytes entry_name bytes_ord_leq)

fn group_of (directories_first : Bool) (entry : Entry) : List Int =
  match bool_and directories_first (leads_to_directory entry) {
    True ↦ single 0;
    False ↦ single 1
  }

fn leads_to_directory (entry : Entry) : Bool =
  match entry_target entry {
    MkTarget _ behind ↦
      match behind {
        Some facts ↦ is_directory (metadata_kind facts);
        None ↦ entry_is_directory entry
      }
  }

fn in_order (order : Order) (entries : List Entry) : List Entry =
  in_order_if (is_sorted_at_all order) order entries

fn in_order_if (sorted : Bool) (order : Order) (entries : List Entry) : List Entry =
  match sorted {
    False ↦ entries;
    True ↦ merge_sort Entry (before order) entries
  }

fn is_sorted_at_all (order : Order) : Bool =
  match order {
    MkOrder key _ _ _ ↦
      match key {
        AsListed ↦ False;
        ByName ↦ True;
        ByTime ↦ True;
        BySize ↦ True;
        ByVersion ↦ True;
        ByExtension ↦ True;
        ByWidth ↦ True
      }
  }
```

**No entry is lost and none is listed twice,** in any order and with any
options. `nothing_lost` says it: count the entries that are equal to a given
one, by whatever measure of equality. The count is the same before and after.
[Each of these entries has one line](#lines), since the lines are a `map` over
them.

The proof needs that `before` is total and transitive. Both follow from the
parts of the order: ranks are compared as version keys, and names as octets.

```ken
theorem before_total (order : Order) : Total Entry (before order) =
  match order {
    MkOrder _ _ backwards directories_first ↦
      then_by::total
        Entry
        (by_key Entry (List Int) (group_of directories_first) version_key_leq)
        (turned Entry by_rank_and_name backwards)
        (by_key::total
          Entry
          (List Int)
          (group_of directories_first)
          version_key_leq
          version_key_leq::total)
        (turned::total Entry by_rank_and_name rank_and_name_total backwards)
  }

theorem before_transitive (order : Order) : Transitive Entry (before order) =
  match order {
    MkOrder _ _ backwards directories_first ↦
      then_by::transitive
        Entry
        (by_key Entry (List Int) (group_of directories_first) version_key_leq)
        (turned Entry by_rank_and_name backwards)
        (by_key::transitive
          Entry
          (List Int)
          (group_of directories_first)
          version_key_leq
          version_key_leq::transitive)
        (turned::transitive Entry by_rank_and_name rank_and_name_transitive backwards)
  }

theorem rank_and_name_total : Total Entry by_rank_and_name =
  then_by::total
    Entry
    (by_key Entry (List Int) entry_rank version_key_leq)
    (by_key Entry Bytes entry_name bytes_ord_leq)
    (by_key::total Entry (List Int) entry_rank version_key_leq version_key_leq::total)
    (by_key::total Entry Bytes entry_name bytes_ord_leq bytes_ord_leq::total)

theorem rank_and_name_transitive : Transitive Entry by_rank_and_name =
  then_by::transitive
    Entry
    (by_key Entry (List Int) entry_rank version_key_leq)
    (by_key Entry Bytes entry_name bytes_ord_leq)
    (by_key::transitive Entry (List Int) entry_rank version_key_leq version_key_leq::transitive)
    (by_key::transitive Entry Bytes entry_name bytes_ord_leq bytes_ord_leq::trans)

theorem nothing_lost
      (order : Order) (entries : List Entry) (same : Entry → Entry → Bool)
    : Perm Entry same entries (in_order order entries) =
  kept_if (is_sorted_at_all order) order entries same

theorem kept_if
      (sorted : Bool) (order : Order) (entries : List Entry) (same : Entry → Entry → Bool)
    : Perm Entry same entries (in_order_if sorted order entries) =
  match sorted {
    False ↦ λ_. Refl;
    True ↦
      λentry.
        trans
          Nat
          (count Entry same entry entries)
          (count Entry same entry (sort Entry (before order) entries))
          (count Entry same entry (merge_sort Entry (before order) entries))
          (sort::perm Entry (before order) entries same entry)
          (cong
            (List Entry)
            Nat
            (sort Entry (before order) entries)
            (merge_sort Entry (before order) entries)
            (count Entry same entry)
            (sym
              (List Entry)
              (merge_sort Entry (before order) entries)
              (sort Entry (before order) entries)
              (merge_sort_agrees
                Entry
                (before order)
                (before_total order)
                (before_transitive order)
                entries)))
  }
```

`in_sequence` is the other half: in every order but that of the file system, no
entry stands after one that belongs behind it.

```ken
theorem in_sequence
      (order : Order) (entries : List Entry) (sorted : IsTrue (is_sorted_at_all order))
    : is_sorted Entry (before order) (in_order order entries) =
  J
    (λfound _. is_sorted Entry (before order) found)
    (sort::sorted Entry (before order) (before_total order) entries)
    (sym
      (List Entry)
      (in_order order entries)
      (sort Entry (before order) entries)
      (trans
        (List Entry)
        (in_order order entries)
        (merge_sort Entry (before order) entries)
        (sort Entry (before order) entries)
        (cong
          Bool
          (List Entry)
          (is_sorted_at_all order)
          True
          (λchosen. in_order_if chosen order entries)
          sorted)
        (merge_sort_agrees
          Entry
          (before order)
          (before_total order)
          (before_transitive order)
          entries)))
```

## Lines

With `-l`, `-s` or `-i` each line begins with cells: inode, blocks, mode, links,
owner, group, author, size. A cell is as wide as the widest of its column, and a
number stands on the right. The time and the name come after the cells and have
no fixed width. The files among the operands are printed without the
directories, but the directories count for the width of the columns.

```ken
data Cell = OnLeft Bytes | OnRight Bytes

fn cell_text (cell : Cell) : Bytes =
  match cell {
    OnLeft text ↦ text;
    OnRight text ↦ text
  }

-- Prints `entries`. The columns are as wide as `measured` needs them, and `names` decides
-- whether there is a space before names without quotes.
proc print_entries
      (how : How)
      (names : List Bytes)
      (measured : List Entry)
      (entries : List Entry)
      (run : Run)
    : HostIO APartial Run
    visits [System, Clock, Console] =
  match shows Long (columns_of how) {
    False ↦ put (listing_text how no_names 0 False measured entries) run;
    True ↦
      host_bind
        APartial
        Run
        Run
        (learn_owners (columns_of how) measured run)
        (λknowing.
          host_bind
            APartial
            Instant
            Run
            (host_clock APartial Instant wall_now)
            (λat.
              match at {
                Instant.MkInstant now ↦
                  put
                    (listing_text
                      how
                      (known_names knowing)
                      now
                      (some_quoted how names)
                      measured
                      entries)
                    knowing
              }))
  }

fn listing_text
      (how : How)
      (known : Known)
      (now : Int)
      (aligned : Bool)
      (measured : List Entry)
      (entries : List Entry)
    : Bytes =
  let
    devices : Devices = device_widths measured;
    rows : List (List Cell) = map Entry (List Cell) (cells how known devices) measured;
    widths : List Int = column_widths rows;
    days : List Day = all_days (times_shown how entries) (Nil Day)
  in
    bytes_join (map Entry Bytes (line how known now days devices widths aligned) entries)

fn times_shown (how : How) (entries : List Entry) : List Int =
  match shows Long (columns_of how) {
    False ↦ Nil Int;
    True ↦
      match entries {
        Nil ↦ Nil Int;
        Cons first rest ↦
          match shown_stamp how (entry_facts first) {
            None ↦ times_shown how rest;
            Some nanos ↦ Cons Int nanos (times_shown how rest)
          }
      }
  }

fn shown_stamp (how : How) (facts : Option FileMetadata) : Option Int =
  match facts {
    None ↦ None Int;
    Some known ↦
      match order_of how {
        MkOrder _ stamp _ _ ↦ stamp_of stamp known
      }
  }

fn line
      (how : How)
      (known : Known)
      (now : Int)
      (days : List Day)
      (devices : Devices)
      (widths : List Int)
      (aligned : Bool)
      (entry : Entry)
    : Bytes =
  bytes_join
    (list_append
      Bytes
      (padded widths (cells how known devices entry))
      (list_append
        Bytes
        (time_and_space how now days entry)
        (name_and_marks how aligned entry)))

fn column_widths (rows : List (List Cell)) : List Int =
  match rows {
    Nil ↦ Nil Int;
    Cons first rest ↦ wider first (column_widths rest)
  }

-- Every row has the same number of cells.
fn wider (cells : List Cell) (widths : List Int) : List Int =
  match cells {
    Nil ↦ Nil Int;
    Cons first rest ↦
      let width : Int =
        bytes_length (cell_text first)
      in
        match widths {
          Nil ↦ Cons Int width (wider rest widths);
          Cons known more ↦ Cons Int (larger width known) (wider rest more)
        }
  }

fn larger (a : Int) (b : Int) : Int =
  match leq_int a b {
    True ↦ b;
    False ↦ a
  }

-- Each cell with its space, and a space after it.
fn padded (widths : List Int) (cells : List Cell) : List Bytes =
  match cells {
    Nil ↦ Nil Bytes;
    Cons first rest ↦
      match widths {
        Nil ↦ Nil Bytes;
        Cons width more ↦
          Cons
            Bytes
            (match first {
              OnRight text ↦ on_the_right width text;
              OnLeft text ↦ bytes_concat text (spaces (sub_int width (bytes_length text)))
            })
          (Cons Bytes b" "
          (padded more rest))
      }
  }

fn on_the_right (width : Int) (text : Bytes) : Bytes =
  bytes_concat (spaces (sub_int width (bytes_length text))) text

-- So many spaces, or none if the number is not positive. Each level doubles the text, and 16
-- are enough for every cell.
fn spaces (count : Int) : Bytes = doubled_spaces batch_doublings b" " count

fn doubled_spaces (levels : Nat) (text : Bytes) (count : Int) : Bytes =
  match levels {
    Zero ↦ b"";
    Suc fewer ↦
      match leq_int count 0 {
        True ↦ b"";
        False ↦
          bytes_concat
            (match mod_int count 2 {
              0 ↦ b"";
              _ ↦ text
            })
            (doubled_spaces fewer (bytes_concat text text) (div_int count 2))
      }
  }
```

The cells of an entry. A cell whose value is not known has a `?`.

```ken
fn cells (how : How) (known : Known) (devices : Devices) (entry : Entry) : List Cell =
  let
    columns : Columns = columns_of how;
    facts : Option FileMetadata = entry_facts entry
  in
    match shown_of how {
      MkShown blocks sizes _ ↦
        if_shown
          (shows Inode columns)
          (OnRight (number_or_mark (inode_of facts)))
          (if_shown
            (shows Blocks columns)
            (OnRight (amount_or_mark blocks (blocks_of facts)))
            (match shows Long columns {
              False ↦ Nil Cell;
              True ↦ long_cells columns known devices sizes entry facts
            }))
    }

fn if_shown (shown : Bool) (cell : Cell) (rest : List Cell) : List Cell =
  match shown {
    True ↦ Cons Cell cell rest;
    False ↦ rest
  }

fn long_cells
      (columns : Columns)
      (known : Known)
      (devices : Devices)
      (sizes : SizeUnit)
      (entry : Entry)
      (facts : Option FileMetadata)
    : List Cell =
  let
    owner : Cell = account_cell columns (users_of known) (owner_of facts);
    group : Cell = account_cell columns (groups_of known) (group_of_file facts)
  in
    Cons Cell (OnLeft (mode_text (entry_kind entry) facts))
    (Cons Cell (OnRight (number_or_mark (links_of_file facts)))
    (if_shown
      (shows Owner columns)
      owner
      (if_shown
        (shows Group columns)
        group
        (if_shown
          (shows Author columns)
          owner
          (Cons Cell (OnRight (size_text sizes devices facts)) (Nil Cell))))))

fn number_or_mark (number : Option Int) : Bytes =
  match number {
    None ↦ b"?";
    Some known ↦ decimal known
  }

-- Blocks are counted in 512 octets.
fn amount_or_mark (unit : SizeUnit) (blocks : Option Int) : Bytes =
  match blocks {
    None ↦ b"?";
    Some known ↦ amount unit (mul_int known 512)
  }

fn inode_of (facts : Option FileMetadata) : Option Int =
  match facts {
    None ↦ None Int;
    Some known ↦ metadata_inode known
  }

fn blocks_of (facts : Option FileMetadata) : Option Int =
  match facts {
    None ↦ None Int;
    Some known ↦ metadata_blocks known
  }

fn links_of_file (facts : Option FileMetadata) : Option Int =
  match facts {
    None ↦ None Int;
    Some known ↦ metadata_links known
  }

fn owner_of (facts : Option FileMetadata) : Option Int =
  match facts {
    None ↦ None Int;
    Some known ↦ metadata_owner known
  }

fn group_of_file (facts : Option FileMetadata) : Option Int =
  match facts {
    None ↦ None Int;
    Some known ↦ metadata_group known
  }

fn mode_text (kind : FileKind) (facts : Option FileMetadata) : Bytes =
  match bits_of facts {
    Some bits ↦ mode_symbolic kind bits;
    None ↦
      bytes_concat
        (first_octet (mode_symbolic kind (MkModeBits no_bits no_bits no_bits no_bits)))
        b"?????????"
  }

const no_bits : ModeTriple = MkModeTriple False False False

fn bits_of (facts : Option FileMetadata) : Option ModeBits =
  match facts {
    None ↦ None ModeBits;
    Some known ↦
      match metadata_mode known {
        None ↦ None ModeBits;
        Some mode ↦ mode_bits_from_int mode
      }
  }

fn first_octet (text : Bytes) : Bytes =
  match bytes_slice text 0 1 {
    None ↦ text;
    Some first ↦ first
  }
```

A device has no size. Its two numbers stand there, each with its own width.

```ken
-- The widths of the first and the second numbers of the devices in a listing.
data Devices = MkDevices Int Int

fn device_widths (entries : List Entry) : Devices =
  match entries {
    Nil ↦ MkDevices 0 0;
    Cons first rest ↦
      match device_widths rest {
        MkDevices majors minors ↦
          match device_of (entry_facts first) {
            None ↦ MkDevices majors minors;
            Some device ↦
              match device {
                MkDevice major minor ↦
                  MkDevices
                    (larger (bytes_length (decimal major)) majors)
                    (larger (bytes_length (decimal minor)) minors)
              }
          }
      }
  }

data Device = MkDevice Int Int

fn device_of (facts : Option FileMetadata) : Option Device =
  match facts {
    None ↦ None Device;
    Some known ↦
      match metadata_special_major known {
        None ↦ None Device;
        Some major ↦
          match metadata_special_minor known {
            None ↦ None Device;
            Some minor ↦ Some Device (MkDevice major minor)
          }
      }
  }

fn size_text (unit : SizeUnit) (devices : Devices) (facts : Option FileMetadata) : Bytes =
  match device_of facts {
    Some device ↦
      match device {
        MkDevice major minor ↦
          match devices {
            MkDevices majors minors ↦
              bytes_concat
                (on_the_right majors (decimal major))
                (bytes_concat b", " (on_the_right minors (decimal minor)))
          }
      };
    None ↦
      match facts {
        None ↦ b"?";
        Some known ↦ amount unit (metadata_size known)
      }
  }

fn time_and_space (how : How) (now : Int) (days : List Day) (entry : Entry) : List Bytes =
  match shows Long (columns_of how) {
    False ↦ Nil Bytes;
    True ↦ Cons Bytes (time_cell how now days (entry_facts entry)) (Cons Bytes b" " (Nil Bytes))
  }

fn time_cell (how : How) (now : Int) (days : List Day) (facts : Option FileMetadata) : Bytes =
  match shown_of how {
    MkShown _ _ times ↦
      match shown_stamp how facts {
        None ↦ instead_of_time times b"?";
        Some nanos ↦ time_text times days now nanos
      }
  }

proc put_total
      (how : How) (entries : List Entry) (run : Run)
    : HostIO APartial Run
    visits [Console] =
  match bool_or (shows Long (columns_of how)) (shows Blocks (columns_of how)) {
    False ↦ host_pure APartial Run run;
    True ↦
      match shown_of how {
        MkShown blocks _ _ ↦
          put
            (bytes_concat
              b"total "
              (bytes_concat (amount blocks (mul_int (all_blocks entries) 512)) (line_end how)))
            run
      }
  }

fn all_blocks (entries : List Entry) : Int =
  match entries {
    Nil ↦ 0;
    Cons first rest ↦
      match blocks_of (entry_facts first) {
        None ↦ all_blocks rest;
        Some blocks ↦ add_int blocks (all_blocks rest)
      }
  }
```

## Owners

The names of users and groups come from the account database, which may be large
or on another machine. So each number is looked up once in a run, however many
entries have it, and only if its column is shown. A number without a name stands
for itself, on the right as numbers do. That is so too if the database cannot be
read, as with GNU.

```ken
-- The numbers that were looked up, with their names, for users and for groups.
data Known = MkKnown (List Numbered) (List Numbered)

data Numbered = MkNumbered Int (Option Bytes)

const no_names : Known = MkKnown (Nil Numbered) (Nil Numbered)

fn users_of (known : Known) : List Numbered =
  match known {
    MkKnown users _ ↦ users
  }

fn groups_of (known : Known) : List Numbered =
  match known {
    MkKnown _ groups ↦ groups
  }

fn account_cell (columns : Columns) (names : List Numbered) (number : Option Int) : Cell =
  match number {
    None ↦ OnLeft b"?";
    Some known ↦
      match shows Numeric columns {
        True ↦ OnRight (decimal known);
        False ↦
          match find_name known names {
            None ↦ OnRight (decimal known);
            Some name ↦ OnLeft name
          }
      }
  }

fn find_name (number : Int) (names : List Numbered) : Option Bytes =
  match names {
    Nil ↦ None Bytes;
    Cons first rest ↦
      match first {
        MkNumbered known name ↦
          match eq_int known number {
            True ↦ name;
            False ↦ find_name number rest
          }
      }
  }

fn is_known (number : Int) (names : List Numbered) : Bool =
  match names {
    Nil ↦ False;
    Cons first rest ↦
      match first {
        MkNumbered known _ ↦ bool_or (eq_int known number) (is_known number rest)
      }
  }

proc learn_owners
      (columns : Columns) (entries : List Entry) (run : Run)
    : HostIO APartial Run
    visits [System] =
  match shows Numeric columns {
    True ↦ host_pure APartial Run run;
    False ↦
      match known_names run {
        MkKnown users groups ↦
          host_bind
            APartial
            (List Numbered)
            Run
            (learn_if
              (bool_or (shows Owner columns) (shows Author columns))
              OfUser
              (numbers_of_all owner_of entries)
              users)
            (λall_users.
              host_bind
                APartial
                (List Numbered)
                Run
                (learn_if
                  (shows Group columns)
                  OfGroup
                  (numbers_of_all group_of_file entries)
                  groups)
                (λall_groups.
                  host_pure APartial Run (with_names run (MkKnown all_users all_groups))))
      }
  }

fn numbers_of_all
      (number : Option FileMetadata → Option Int) (entries : List Entry)
    : List Int =
  match entries {
    Nil ↦ Nil Int;
    Cons first rest ↦
      match number (entry_facts first) {
        None ↦ numbers_of_all number rest;
        Some known ↦ Cons Int known (numbers_of_all number rest)
      }
  }

proc learn_if
      (wanted : Bool) (kind : AccountKind) (numbers : List Int) (names : List Numbered)
    : HostIO APartial (List Numbered)
    visits [System] =
  match wanted {
    False ↦ host_pure APartial (List Numbered) names;
    True ↦ learn kind numbers names
  }

proc learn
      (kind : AccountKind) (numbers : List Int) (names : List Numbered)
    : HostIO APartial (List Numbered)
    visits [System] =
  match numbers {
    Nil ↦ host_pure APartial (List Numbered) names;
    Cons first rest ↦
      match is_known first names {
        True ↦ learn kind rest names;
        False ↦
          host_bind
            APartial
            (Result IOError (Option Bytes))
            (List Numbered)
            (name_of APartial kind first)
            (λanswer.
              learn
                kind
                rest
                (Cons
                  Numbered
                  (MkNumbered
                    first
                    (match answer {
                      Err _ ↦ None Bytes;
                      Ok name ↦ name
                    }))
                  names))
      }
  }
```

## Names

A name is written in one of nine styles. `-q` then puts a `?` in the place of
each octet that cannot be printed, if the style has left any.

| Style | What it does |
|---|---|
| `literal` (`-N`) | the name as it is |
| `shell`, `shell-always` | quotes for a shell, if needed or always |
| `shell-escape`, `shell-escape-always` | the same, with `$'\n'` for what cannot be printed |
| `c` (`-Q`), `clocale` | a string of C |
| `c-maybe` | a string of C, if the name has something to escape |
| `escape` (`-b`) | the escapes of C, and one for a space, without quotes |
| `locale` | the escapes of C in single quotes |

In the header of a directory a `:` could be taken for the end of the name. So
the styles with escapes write `\:` there, and the others quote the name for it.

In the long format, names that need no quotes get a space before them if another
name of the listing has quotes. So the names stand below each other. An operand
that cannot be looked at counts for this too.

```ken
-- A name as it is printed, and whether it got quotes that another may not need.
data Text = MkText Bytes Bool

fn text_octets (text : Text) : Bytes =
  match text {
    MkText octets _ ↦ octets
  }

fn is_quoted (text : Text) : Bool =
  match text {
    MkText _ quotes ↦ quotes
  }

fn written_name (how : How) (name : Bytes) : Bytes = text_octets (written how False name)

fn written (how : How) (is_header : Bool) (name : Bytes) : Text =
  match look_of how {
    MkLook _ quoting hidden _ ↦
      match hidden {
        False ↦ in_style quoting is_header name;
        True ↦
          match in_style quoting is_header name {
            MkText octets quotes ↦
              MkText
                (list_to_bytes (map UInt8 UInt8 hide_control (bytes_to_list octets)))
                quotes
          }
      }
  }

fn hide_control (octet : UInt8) : UInt8 =
  match is_printable octet {
    True ↦ octet;
    False ↦ (63 : UInt8)
  }

fn in_style (quoting : Quoting) (is_header : Bool) (name : Bytes) : Text =
  let octets : List UInt8 =
    bytes_to_list name
  in
    match quoting {
      Literal ↦ MkText name False;
      Escape ↦ MkText (escaped False (bool_not is_header) is_header octets) False;
      CStyle ↦ MkText (in_c_quotes is_header octets) False;
      LocaleStyle ↦ MkText (colons_escaped is_header (quote_operand_bytes name)) False;
      CIfNeeded ↦
        match bool_or (needs_c_quotes octets) (bool_and is_header (has_code 58 octets)) {
          True ↦ MkText (in_c_quotes False octets) True;
          False ↦ MkText name False
        };
      ShellAlways ↦ MkText (always_quoted is_header octets (in_shell_quotes octets)) False;
      ShellEscapeAlways ↦
        MkText (always_quoted is_header octets (shell_escape_always_bytes name)) False;
      Shell ↦
        match needs_shell_quotes is_header (map UInt8 UInt8 plain_control octets) {
          True ↦ MkText (in_shell_quotes octets) True;
          False ↦ MkText name False
        };
      ShellEscape ↦
        match needs_shell_quotes is_header octets {
          True ↦ MkText (shell_escape_always_bytes name) True;
          False ↦ MkText name False
        }
    }

fn has_code (code : Int) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦ bool_or (is_code code first) (has_code code rest)
  }
```

The escapes of C:

```ken
fn in_c_quotes (escapes_colon : Bool) (octets : List UInt8) : Bytes =
  bytes_concat b"\"" (bytes_concat (escaped True False escapes_colon octets) b"\"")

fn escaped
      (in_quotes : Bool) (escapes_space : Bool) (escapes_colon : Bool) (octets : List UInt8)
    : Bytes =
  bytes_join (map UInt8 Bytes (escaped_octet in_quotes escapes_space escapes_colon) octets)

fn escaped_octet
      (in_quotes : Bool) (escapes_space : Bool) (escapes_colon : Bool) (octet : UInt8)
    : Bytes =
  match octet {
    34 ↦ after_backslash_if in_quotes b"\"";
    32 ↦ after_backslash_if escapes_space b" ";
    58 ↦ after_backslash_if escapes_colon b":";
    39 ↦ b"'";
    _ ↦ list_to_bytes (quote_operand_byte octet)
  }

fn after_backslash_if (escapes : Bool) (text : Bytes) : Bytes =
  match escapes {
    True ↦ bytes_concat b"\\" text;
    False ↦ text
  }

fn needs_c_quotes (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦
      bool_or (bool_or (is_code 34 first) (bool_not (is_printable first))) (needs_c_quotes rest)
  }

fn colons_escaped (escapes : Bool) (text : Bytes) : Bytes =
  match escapes {
    False ↦ text;
    True ↦ bytes_join (map UInt8 Bytes escaped_colon (bytes_to_list text))
  }

fn escaped_colon (octet : UInt8) : Bytes =
  match octet {
    58 ↦ b"\\:";
    _ ↦ list_to_bytes (Cons UInt8 octet (Nil UInt8))
  }
```

The quotes of the shell are those of `Data.Text.ShellEscape`. `shell` differs
from `shell-escape` in what it does with octets that cannot be printed: they
stand for themselves, and only a tab, a newline and a carriage return ask for
quotes.

```ken
fn needs_shell_quotes (is_header : Bool) (octets : List UInt8) : Bool =
  match is_header {
    True ↦ shell_escape_needs_quote octets;
    False ↦ shell_escape_operand_needs_quote octets
  }

-- A letter in the place of a control octet that needs no quotes.
fn plain_control (octet : UInt8) : UInt8 =
  match octet {
    9 ↦ octet;
    10 ↦ octet;
    13 ↦ octet;
    _ ↦
      match is_printable octet {
        True ↦ octet;
        False ↦ (97 : UInt8)
      }
  }

fn in_shell_quotes (octets : List UInt8) : Bytes =
  match shell_escape_double octets {
    True ↦ bytes_concat b"\"" (bytes_concat (list_to_bytes octets) b"\"");
    False ↦
      bytes_concat
        b"'"
        (bytes_concat (bytes_join (map UInt8 Bytes in_single_quotes octets)) b"'")
  }

fn in_single_quotes (octet : UInt8) : Bytes =
  match octet {
    39 ↦ b"'\\''";
    _ ↦ list_to_bytes (Cons UInt8 octet (Nil UInt8))
  }

-- Between double quotes a `:` of a header gets a backslash too.
fn always_quoted (is_header : Bool) (octets : List UInt8) (text : Bytes) : Bytes =
  colons_escaped (bool_and is_header (shell_escape_double octets)) text
```

A mark says what kind of entry it is. After `->` it is that of the target, if it
can be looked at. In the long format a link itself never has one.

```ken
fn name_and_marks (how : How) (aligned : Bool) (entry : Entry) : List Bytes =
  let
    text : Text = written how False (entry_name entry);
    mark : Mark = mark_of how
  in
    Cons
      Bytes
      (match bool_and aligned (bool_not (is_quoted text)) {
        True ↦ b" ";
        False ↦ b""
      })
    (Cons Bytes (text_octets text)
    (Cons Bytes (target_or_mark how mark entry)
    (Cons Bytes (line_end how)
    (Nil Bytes))))

fn target_or_mark (how : How) (mark : Mark) (entry : Entry) : Bytes =
  match entry_target entry {
    MkTarget text behind ↦
      match text {
        None ↦
          match bool_and (is_link (entry_kind entry)) (shows Long (columns_of how)) {
            True ↦ b"";
            False ↦ sign mark (entry_kind entry) (entry_facts entry)
          };
        Some target ↦
          bytes_concat
            b" -> "
            (bytes_concat
              (written_name how target)
              (match behind {
                None ↦ b"";
                Some facts ↦
                  match marks_kinds how {
                    True ↦ sign mark (metadata_kind facts) behind;
                    False ↦ b""
                  }
              }))
      }
  }

fn sign (mark : Mark) (kind : FileKind) (facts : Option FileMetadata) : Bytes =
  match mark {
    NoMark ↦ b"";
    Slashes ↦
      match is_directory kind {
        True ↦ b"/";
        False ↦ b""
      };
    KindMarks ↦ kind_sign kind;
    AllMarks ↦
      match is_program facts {
        True ↦ program_sign kind;
        False ↦ kind_sign kind
      }
  }

fn kind_sign (kind : FileKind) : Bytes =
  match kind {
    FileKind.KDirectory ↦ b"/";
    FileKind.KSymlink ↦ b"@";
    FileKind.KFifo ↦ b"|";
    FileKind.KSocket ↦ b"=";
    FileKind.KFile ↦ b"";
    FileKind.KOther ↦ b"";
    FileKind.KBlockDevice ↦ b"";
    FileKind.KCharDevice ↦ b""
  }

fn program_sign (kind : FileKind) : Bytes =
  match kind {
    FileKind.KFile ↦ b"*";
    FileKind.KDirectory ↦ b"/";
    FileKind.KSymlink ↦ b"@";
    FileKind.KFifo ↦ b"|";
    FileKind.KSocket ↦ b"=";
    FileKind.KOther ↦ b"";
    FileKind.KBlockDevice ↦ b"";
    FileKind.KCharDevice ↦ b""
  }

-- Whether someone may run it.
fn is_program (facts : Option FileMetadata) : Bool =
  match bits_of facts {
    None ↦ False;
    Some bits ↦
      match bits {
        MkModeBits _ owner group other ↦
          bool_or (may_run owner) (bool_or (may_run group) (may_run other))
      }
  }

fn may_run (triple : ModeTriple) : Bool =
  match triple {
    MkModeTriple _ _ run ↦ run
  }

-- Whether names get a space for the quotes of others.
fn some_quoted (how : How) (names : List Bytes) : Bool =
  match shows Long (columns_of how) {
    False ↦ False;
    True ↦ any_quoted how names
  }

fn any_quoted (how : How) (names : List Bytes) : Bool =
  match names {
    Nil ↦ False;
    Cons first rest ↦ bool_or (is_quoted (written how False first)) (any_quoted how rest)
  }

fn names_of (entries : List Entry) : List Bytes = map Entry Bytes entry_name entries

fn width_of (text : Bytes) : Int = count_printable 0 (bytes_to_list text)

fn count_printable (seen : Int) (octets : List UInt8) : Int =
  match octets {
    Nil ↦ seen;
    Cons first rest ↦
      count_printable
        (match is_printable first {
          True ↦ add_int seen 1;
          False ↦ seen
        })
        rest
  }
```

The settings of a listing, one by one:

```ken
fn choice_of (how : How) : Choice =
  match how {
    MkHow _ choice _ _ _ _ _ _ _ ↦ choice
  }

fn links_of (how : How) : LinkRule =
  match how {
    MkHow _ _ links _ _ _ _ _ _ ↦ links
  }

fn order_of (how : How) : Order =
  match how {
    MkHow _ _ _ order _ _ _ _ _ ↦ order
  }

fn columns_of (how : How) : Columns =
  match how {
    MkHow _ _ _ _ columns _ _ _ _ ↦ columns
  }

fn look_of (how : How) : Look =
  match how {
    MkHow _ _ _ _ _ how_written _ _ _ ↦ how_written
  }

fn shown_of (how : How) : Shown =
  match how {
    MkHow _ _ _ _ _ _ shown _ _ ↦ shown
  }

fn operands_of (how : How) : List Bytes =
  match how {
    MkHow _ _ _ _ _ _ _ operands _ ↦ operands
  }

fn warnings_of (how : How) : List Bytes =
  match how {
    MkHow _ _ _ _ _ _ _ _ warnings ↦ warnings
  }

fn has_headers (how : How) : Bool =
  match how {
    MkHow headers _ _ _ _ _ _ _ _ ↦ headers
  }

fn follows_all (how : How) : Bool =
  match links_of how {
    AllLinks ↦ True;
    GivenLinks ↦ False;
    GivenDirectories ↦ False;
    NoLinks ↦ False
  }

fn groups_directories (how : How) : Bool =
  match order_of how {
    MkOrder _ _ _ directories_first ↦ directories_first
  }

fn mark_of (how : How) : Mark =
  match look_of how {
    MkLook mark _ _ _ ↦ mark
  }

fn line_end (how : How) : Bytes =
  match look_of how {
    MkLook _ _ _ ending ↦ ending
  }

fn marks_something (how : How) : Bool =
  match mark_of how {
    NoMark ↦ False;
    Slashes ↦ True;
    KindMarks ↦ True;
    AllMarks ↦ True
  }

fn marks_kinds (how : How) : Bool =
  match mark_of how {
    NoMark ↦ False;
    Slashes ↦ False;
    KindMarks ↦ True;
    AllMarks ↦ True
  }

fn marks_every_kind (how : How) : Bool =
  match mark_of how {
    NoMark ↦ False;
    Slashes ↦ False;
    KindMarks ↦ False;
    AllMarks ↦ True
  }
```

## Output and exit codes

- **0:** everything was listed.
- **1:** something below an operand could not be looked at or read, and stderr
  says what. The rest was listed. Also a wrong word after an option such as
  `--sort`.
- **2:** an operand could not be reached, opened or read to its end, a directory
  was met again on the way down, an option was refused, or output was lost.

The state of a run holds the worst that has happened, what became of the output,
whether a directory was printed, and the names of the owners.

```ken
data Weight = MkWeight Int

const minor : Weight = MkWeight 1

const serious : Weight = MkWeight 2

data Run = MkRun Int LostOutput Bool Known

const fresh_run : Run = MkRun 0 NoneLost False no_names

fn known_names (run : Run) : Known =
  match run {
    MkRun _ _ _ known ↦ known
  }

fn with_names (run : Run) (known : Known) : Run =
  match run {
    MkRun worst lost printed _ ↦ MkRun worst lost printed known
  }

-- One write to standard output. The run goes on if it fails.
proc put (text : Bytes) (run : Run) : HostIO APartial Run visits [Console] =
  match text {
    b"" ↦ host_pure APartial Run run;
    _ ↦
      host_bind
        APartial
        (Result IOError Unit)
        Run
        (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
        (λwritten.
          host_pure
            APartial
            Run
            (match run {
              MkRun worst lost printed known ↦
                MkRun worst (after_write written lost) printed known
            }))
  }

-- The header has a blank line before it if a directory was printed already.
proc put_header (how : How) (path : Bytes) (run : Run) : HostIO APartial Run visits [Console] =
  match run {
    MkRun worst lost printed known ↦
      put
        (match has_headers how {
          False ↦ b"";
          True ↦
            bytes_concat
              (match printed {
                True ↦ b"\n";
                False ↦ b""
              })
              (bytes_concat (text_octets (written how True path)) b":\n")
        })
        (MkRun worst lost True known)
  }

proc complain
      (weight : Weight) (message : Bytes) (run : Run)
    : HostIO APartial Run
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    Run
    (say message)
    (λ_.
      host_pure
        APartial
        Run
        (match run {
          MkRun worst lost printed known ↦
            match weight {
              MkWeight code ↦ MkRun (larger worst code) (after_message lost) printed known
            }
        }))

-- `ls: `, the message and a newline, to standard error. A failure to write it changes nothing.
proc say (message : Bytes) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console
    APartial
    (Result IOError Unit)
    (write ConsoleStream.Stderr (bytes_concat b"ls: " (bytes_concat message b"\n")))

proc complain_if
      (weight : Weight) (path : Bytes) (problem : Option Bytes) (run : Run)
    : HostIO APartial Run
    visits [Console] =
  match problem {
    None ↦ host_pure APartial Run run;
    Some reason ↦ complain weight (about b"reading directory " path reason) run
  }

-- A warning leaves the exit code alone.
proc warn (warnings : List Bytes) (run : Run) : HostIO APartial Run visits [Console] =
  match warnings {
    Nil ↦ host_pure APartial Run run;
    Cons first rest ↦
      host_bind APartial (Result IOError Unit) Run (say first) (λ_. warn rest run)
  }

proc finish (run : Run) : HostIO APartial ExitCode visits [Console] =
  match run {
    MkRun worst lost _ _ ↦
      match write_error_text lost {
        None ↦ host_pure APartial ExitCode (code_for worst);
        Some problem ↦
          host_bind
            APartial
            (Result IOError Unit)
            ExitCode
            (say problem)
            (λ_. host_pure APartial ExitCode (ExitCode.Failure 2))
      }
  }

fn code_for (worst : Int) : ExitCode =
  match worst {
    0 ↦ ExitCode.Success;
    1 ↦ ExitCode.Failure 1;
    _ ↦ ExitCode.Failure 2
  }

proc end_early (ending : Ending) : HostIO APartial ExitCode visits [Console] =
  match ending {
    Refusal problem ↦ stop (ExitCode.Failure 2) problem;
    RefusalWith code problem ↦ stop code problem;
    OwnText text ↦ host_bind APartial Run ExitCode (put text fresh_run) (λlater. finish later)
  }

proc stop (code : ExitCode) (message : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (say message)
    (λ_. host_pure APartial ExitCode code)

fn cannot_access (path : Bytes) (reason : IOError) : Bytes =
  about b"cannot access " path (io_error_text reason)

fn cannot_open (path : Bytes) (reason : Bytes) : Bytes =
  about b"cannot open directory " path reason

fn about (what : Bytes) (path : Bytes) (reason : Bytes) : Bytes =
  bytes_concat what (bytes_concat (shell_escape_always_bytes path) (bytes_concat b": " reason))

fn already_listed (path : Bytes) : Bytes =
  bytes_concat (shell_escape_bytes path) b": not listing already-listed directory"
```

## Divergences from GNU ls

Measured against coreutils 9.7 with `LC_ALL=C` and `TZ=UTC`:

- **One entry on a line, always.** `-C`, `-x`, `-m`, the words `across`,
  `horizontal`, `vertical` and `commas` of `--format`, `--color`, `--hyperlink`,
  `-D` and `-Z` print `ls: option '-C' is not supported`, and the exit code is
  2. If standard output is a terminal, GNU prints columns, quotes names and
  hides control octets. The tool prints there what it prints to a file.
- **Only paths under the working directory.** The capability is scoped to the
  working directory, so an absolute path or a path through `..` is refused, and
  the tool prints `ls: cannot access NAME: Capability denied` and exits 2, where
  GNU lists it.
- **Links that leave the working directory.** An operand that is such a link is
  refused the same way when it is to be followed. With `-L` an entry that is one
  is reported and has `?` in the long format. With `-F` and `-l` its target has
  no mark.
- **`..` of the working directory.** It lies outside the capability. With `-la`
  its line is `d????????? ? ? ? ?            ? ..`, and its blocks are not in
  the total. There is no message, and the exit code is 0. In an order by time or
  size it stands where a file of 1970 with no octets would.
- **Access control lists.** GNU prints a `+` after the mode of a file that has
  one. No value of the line depends on it, and the host has no way to ask for
  it, so the tool never prints one.
- **`.` and `..` with `-U` and `-f`** come first. GNU prints them where the file
  system lists them.
- **Only UTC.** With `-l` a `TZ` other than an empty one, `UTC` or `UTC0` ends
  the run with `ls: unsupported time zone TZ='EST5'` and exit code 2. With `TZ`
  unset the tool prints UTC and does not read `/etc/localtime`.
- **Directives of `--time-style=+FORMAT`.** `%G`, `%g`, `%V`, `%U`, `%W`, `%q`,
  the flag `+`, the modifiers `E` and `O`, and fields wider than 1,048,576 are
  refused, as by `examples/date`, with exit code 2.
- **Years before 0000 and after 9999.** Such a time is printed as its number of
  seconds. GNU does the same for a time that its own calendar does not reach.
- **The message for a directory whose reading fails** half way comes before its
  entries, as with GNU. But if a directory does not come to an end after 2^16
  reads, the reason is `it does not come to an end`. No row has this.
- **Depth.** A directory 4,096 or more levels below its operand is reported with
  `File name too long`. GNU stops at a path of that many octets, which comes
  earlier. No row has this.
- **A link that cannot be read** although it can be looked at has no `->`. GNU
  reports it. It takes a link that is replaced between the two looks, so no row
  has this.
- **`--help` and `--version`** print the tool's own texts.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE, without a word.
  `ken` ignores that signal, so the tool goes on, reports `write error: Broken
  pipe` at the end and exits 2.
- **A closed standard output** takes every line, and the exit code is 0. GNU
  prints `write error: Bad file descriptor` and exits 2.

## Authoring findings

- **The working directory is the capability's root.** The empty path names it
  too, where GNU refuses an empty operand, so the tool checks for one itself.
- **`IOError.NotDirectory` alone does not identify a file operand.**
  `file_metadata` describes an entry and does not follow it if it is a link.
  `ResourceOpenMode.ResourceMetadata` follows the link, and fails on one that
  leads through a file. The tool asks in this order.
- **The width of the columns needs every entry first.** So a directory is held
  whole. A directory of 1,100 files takes 17 s of processor time with `-l`,
  under `ken run` with an optimized compiler, and 7 s without.
- **A day of the calendar takes long, a time of day does not.** The first
  version asked for the date of each file and took 80 ms for each. Now each day
  is reckoned once, and `Data.Time.CivilDate` passes over whole years instead of
  counting days.
- **There is no native program.** The version of this page without options was
  built by `ken native-build`. This one is refused after 80 seconds:

  ```text
  error[E0079]: ken native-build: unsupported checked-core expression lowering for
  decl:native-program::main [host_computation_as_data]: the function passed at
  checked path [1, 1, 0, 1, 0, 1, 1, 1, 0, 1, 0, 1, 0, 18, 18, 18, 17, 1, 0, 11, 2]
  performs a HostIO computation, but the callee keeps its answer as data; native code
  cannot keep the computation as data
  ```

  The function is no procedure. It is one of those given to `map` that quote
  octets, and quoting divides. With plain recursion in place of `map`, the next
  refusal is in `Data.Time.TimeFormat`, for a computed number that is passed on.
  Behind it is one in `Data.Text.PercentTemplate`, whose `span` takes a
  function: `ClosureArgument: the argument at parameter 0 is not a static
  lexical closure`.
- **Records are not used here.** They would suit the settings of this page, but
  a program with a record is refused by `ken native-build`, with `pair body has
  no package-owned expected record/Sigma type`.
- **What other tools could share.** The patterns of `--ignore` are those of `du
  --exclude`, the units of `--block-size` those of `du` and `df`, and the styles
  of quoting those of `stat`. None of these tools has them yet, so they stand
  here.
