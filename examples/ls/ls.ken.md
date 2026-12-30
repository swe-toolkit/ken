# `ls`: list directory contents

`ls [OPTION]... [FILE]...` prints what GNU `ls` 9.7 prints when `LC_ALL=C` is
set and the zone is UTC. Each FILE is a file or a directory under the working
directory. Run it from the directory whose contents it may see:

```sh
ken run examples/ls/ls.ken.md -- [OPTION]... [FILE]...
```

On a terminal the names stand in columns, and those that a shell would not take
as they are get quotes. Anywhere else every entry has its own line, with its
name as it is. The options choose the entries, put them in order, describe them
and lay them out, and `--help` lists them.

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
13. [Columns](#columns)
14. [Owners](#owners)
15. [Names](#names)
16. [Colours](#colours)
17. [Hyperlinks](#hyperlinks)
18. [What `-D` adds](#what--d-adds)
19. [Output and exit codes](#output-and-exit-codes)
20. [Divergences from GNU ls](#divergences-from-gnu-ls)
21. [Authoring findings](#authoring-findings)

## The program

The program declares `program capabilities FS APartial FollowWithinScope`. The
filesystem capability is scoped to the working directory, a link that stays
there is followed, and opening a directory for reading needs `Enumerate`, which
`APartial` holds. The names of users and groups come from the system, and the
clock tells which files are recent.

`main` asks whether standard output is a terminal, reads the options, then what
the environment says, and ends the run at the first thing that it cannot accept.

```ken
program capabilities FS APartial FollowWithinScope

import Algorithm.Sorting.Comparators (Total, Transitive, by_key, then_by, turned)

import Algorithm.Sorting.MergeSort (merge_sort, merge_sort_agrees)

import Capability.Console.Text (is_terminal, write)

import Capability.Filesystem.Authority (file_metadata, read_link, withDirectory)

import Capability.Filesystem.Path.Posix (MkPath, path_render)

import Capability.Filesystem.Path.Resolve
  (AllPresent,
    Answer,
    AnyMayMiss,
    CannotTell,
    Fails,
    Follow,
    Name,
    Resolved,
    job_in,
    resolve,
    segments_of)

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

import Capability.System.Host (names_node, system_names)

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
  (DecEq_instance_UInt8,
    IsTrue,
    bool_and,
    bool_not,
    bool_or,
    bytes_deceq_eq,
    bytes_ord_leq,
    leq_nat)

import Core.Logic.Transport (cong, sym, trans)

import Data.Binary.BytesJoin (bytes_join)

import Data.Collections.Derived
  (Perm,
    concat_map,
    contains,
    count,
    count_cons,
    filter,
    is_sorted,
    list_append,
    map,
    reverse,
    sort)

import Data.Collections.List (length, list_concat)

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

import Data.Numeric.Nat.Arithmetic (add, mul, nat_to_int)

import Data.Numeric.Nat.Order (leq_nat_weaken_right, lt_nat)

import Data.Text.ByteDump (byte_hex)

import Data.Text.HumanSize (HumanIec, HumanScale, HumanSi, human_size)

import Data.Text.OperandQuote (quote_operand_byte, quote_operand_bytes)

import Data.Text.ShellEscape
  (shell_escape_always_bytes,
    shell_escape_bytes,
    shell_escape_double,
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
        MkProcessInput argv environment directory ↦
          host_bind
            APartial
            Bool
            ExitCode
            (host_console APartial Bool (is_terminal ConsoleStream.Stdout))
            (λterminal.
              match asked_for terminal environment argv {
                Err refused ↦
                  match refused {
                    MkRefused warnings ending ↦
                      host_bind
                        APartial
                        Run
                        ExitCode
                        (warn warnings fresh_run)
                        (λ_. end_early ending)
                  };
                Ok how ↦
                  host_bind
                    APartial
                    Run
                    ExitCode
                    (warn (warnings_of how) (first_run (page_of how)))
                    (λrun.
                      host_bind
                        APartial
                        How
                        ExitCode
                        (with_addresses directory how)
                        (λready. list_operands cap ready run))
              })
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

-- What stands before a name. `Long` is the long format, as `settled` finds it. Without it only
-- `Inode`, `Blocks` and `Context` count.
data Column = Long | Owner | Group | Author | Numeric | Inode | Blocks | Context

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
  | CLocale
  | CIfNeeded
  | Escape
  | LocaleStyle

-- How names share lines: one on each, one on each in the long format, in columns that are
-- filled downwards or across, or one after the other with commas.
data Layout = OneEach | InLong | Downwards | Across | WithCommas

-- When the tool does what suits a terminal.
data When = Always | Never | OnTerminal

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

data NamingChange =
  MarkedWith Mark
  | MarkedWhen When
  | QuotedWith Quoting
  | ControlsHidden Bool
  | EndedByZero

data SizingChange = SizedIn SizeUnit | InKibibytes | TimesLike Bytes

-- `OneEachUnlessLong` leaves the long format as it is.
data PrintingChange =
  LaidOut Layout
  | OneEachUnlessLong
  | AsWideAs Int
  | WithTabsOf Int
  | ColouredWhen When
  | LinkedWhen When
  | ForDired

data Change =
  OfChoice ChoiceChange
  | OfSorting SortingChange
  | OfColumn Column Bool
  | OfNaming NamingChange
  | OfSizing SizingChange
  | OfPrinting PrintingChange

-- The dots, the patterns of -I and of --hide, which links are followed if an option says it,
-- -R and -d.
data Choice = MkChoice Dots (List Bytes) (List Bytes) (Option LinkRule) Bool Bool

-- The key and the time if an option says them, -r, and --group-directories-first.
data Sorting = MkSorting (Option Key) (Option Stamp) Bool Bool

-- Whether each column is there, in the order of `Column`.
data Columns = MkColumns Bool Bool Bool Bool Bool Bool Bool Bool

-- The mark, the quoting and whether control octets are hidden, if options say it, and what ends
-- a line.
data Naming = MkNaming Mark (Option Quoting) (Option Bool) Bytes

-- The unit and the style of the times if an option says them, and -k.
data Sizing = MkSizing (Option SizeUnit) Bool (Option Bytes)

-- Whether standard output is a terminal; the layout, the width of a line and the distance of
-- the tabs, if options say them; and whether there are colours, hyperlinks and the lines of -D.
data Printing = MkPrinting Bool (Option Layout) (Option Int) (Option Int) Bool Bool Bool

-- The operands are held newest first.
data Settings = MkSettings Choice Sorting Columns Naming Sizing Printing (List Bytes)

fn no_settings (terminal : Bool) : Settings =
  MkSettings
    (MkChoice NoDots (Nil Bytes) (Nil Bytes) (None LinkRule) False False)
    (MkSorting (None Key) (None Stamp) False False)
    (MkColumns False True True False False False False False)
    (MkNaming NoMark (None Quoting) (None Bool) b"\n")
    (MkSizing (None SizeUnit) False (None Bytes))
    (MkPrinting terminal (None Layout) (None Int) (None Int) False False False)
    (Nil Bytes)

fn all_changed (seen : Settings) (changes : List Change) : Settings =
  match changes {
    Nil ↦ seen;
    Cons first rest ↦ all_changed (changed seen first) rest
  }

fn changed (seen : Settings) (change : Change) : Settings =
  match seen {
    MkSettings choice sorting columns naming sizing printing operands ↦
      match change {
        OfChoice made ↦
          MkSettings
            (choice_changed choice made)
            sorting
            columns
            naming
            sizing
            printing
            operands;
        OfSorting made ↦
          MkSettings
            choice
            (sorting_changed sorting made)
            columns
            naming
            sizing
            printing
            operands;
        OfColumn column shown ↦
          MkSettings
            choice
            sorting
            (column_changed columns column shown)
            naming
            sizing
            printing
            operands;
        OfNaming made ↦
          MkSettings
            choice
            sorting
            columns
            (naming_changed (to_terminal printing) naming made)
            sizing
            printing
            operands;
        OfSizing made ↦
          MkSettings
            choice
            sorting
            columns
            naming
            (sizing_changed sizing made)
            printing
            operands;
        OfPrinting made ↦
          MkSettings
            choice
            sorting
            columns
            naming
            sizing
            (printing_changed printing made)
            operands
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
    MkColumns long owner group author numeric inode blocks context ↦
      match column {
        Long ↦ MkColumns shown owner group author numeric inode blocks context;
        Owner ↦ MkColumns long shown group author numeric inode blocks context;
        Group ↦ MkColumns long owner shown author numeric inode blocks context;
        Author ↦ MkColumns long owner group shown numeric inode blocks context;
        Numeric ↦ MkColumns long owner group author shown inode blocks context;
        Inode ↦ MkColumns long owner group author numeric shown blocks context;
        Blocks ↦ MkColumns long owner group author numeric inode shown context;
        Context ↦ MkColumns long owner group author numeric inode blocks shown
      }
  }

fn naming_changed (terminal : Bool) (naming : Naming) (made : NamingChange) : Naming =
  match naming {
    MkNaming mark quoting hidden line_end ↦
      match made {
        MarkedWith now ↦ MkNaming now quoting hidden line_end;
        MarkedWhen when ↦
          match is_time_for terminal when {
            True ↦ MkNaming AllMarks quoting hidden line_end;
            False ↦ naming
          };
        QuotedWith now ↦ MkNaming mark (Some Quoting now) hidden line_end;
        ControlsHidden now ↦ MkNaming mark quoting (Some Bool now) line_end;
        EndedByZero ↦ MkNaming mark quoting hidden b"\0"
      }
  }

fn is_time_for (terminal : Bool) (when : When) : Bool =
  match when {
    Always ↦ True;
    Never ↦ False;
    OnTerminal ↦ terminal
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

fn printing_changed (printing : Printing) (made : PrintingChange) : Printing =
  match printing {
    MkPrinting terminal layout width tabs coloured linked dired ↦
      match made {
        LaidOut now ↦ MkPrinting terminal (Some Layout now) width tabs coloured linked dired;
        OneEachUnlessLong ↦
          MkPrinting
            terminal
            (Some
              Layout
              (match asks_for_long layout {
                True ↦ InLong;
                False ↦ OneEach
              }))
            width
            tabs
            coloured
            linked
            dired;
        AsWideAs now ↦ MkPrinting terminal layout (Some Int now) tabs coloured linked dired;
        WithTabsOf now ↦ MkPrinting terminal layout width (Some Int now) coloured linked dired;
        ColouredWhen when ↦
          MkPrinting terminal layout width tabs (is_time_for terminal when) linked dired;
        LinkedWhen when ↦
          MkPrinting terminal layout width tabs coloured (is_time_for terminal when) dired;
        ForDired ↦ MkPrinting terminal (Some Layout InLong) width tabs coloured False True
      }
  }

fn asks_for_long (layout : Option Layout) : Bool =
  match layout {
    None ↦ False;
    Some asked ↦ is_long asked
  }

fn is_long (layout : Layout) : Bool =
  match layout {
    InLong ↦ True;
    OneEach ↦ False;
    Downwards ↦ False;
    Across ↦ False;
    WithCommas ↦ False
  }

fn to_terminal (printing : Printing) : Bool =
  match printing {
    MkPrinting terminal _ _ _ _ _ _ ↦ terminal
  }

fn shows (column : Column) (columns : Columns) : Bool =
  match columns {
    MkColumns long owner group author numeric inode blocks context ↦
      match column {
        Long ↦ long;
        Owner ↦ owner;
        Group ↦ group;
        Author ↦ author;
        Numeric ↦ numeric;
        Inode ↦ inode;
        Blocks ↦ blocks;
        Context ↦ context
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
  | TakesColourWhen
  | TakesLinkWhen
  | TakesFormat
  | TakesPattern Bool
  | TakesQuoting
  | TakesKey
  | TakesStamp
  | TakesTimeStyle
  | TakesWidth
  | TakesTabSize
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
    MkSettings choice sorting columns naming sizing printing operands ↦
      MkSettings choice sorting columns naming sizing printing (Cons Bytes operand operands)
  }

fn after_meaning
      (seen : Settings) (option : Bytes) (meaning : Meaning) (value : Option Bytes)
    : Result Ending Settings =
  match meaning {
    Does changes ↦ Ok Ending Settings (all_changed seen changes);
    Tells text ↦ Err Ending Settings (OwnText text);
    TakesMarkWhen ↦ by_when seen option (λwhen. OfNaming (MarkedWhen when)) value;
    TakesColourWhen ↦ by_when seen option (λwhen. OfPrinting (ColouredWhen when)) value;
    TakesLinkWhen ↦ by_when seen option (λwhen. OfPrinting (LinkedWhen when)) value;
    TakesUnit ↦ with_unit seen (or_empty value);
    TakesMark ↦ by_word seen marks b"--indicator-style" (or_empty value);
    TakesFormat ↦ by_word seen formats b"--format" (or_empty value);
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

fn laid_out (layout : Layout) : Change = OfPrinting (LaidOut layout)

const in_long : Change = laid_out InLong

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
    67 ↦ does (one (laid_out Downwards));
    -- d and D
    100 ↦ does (one (OfChoice AsThemselves));
    68 ↦ does (one (OfPrinting ForDired));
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
    109 ↦ does (one (laid_out WithCommas));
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
    120 ↦ does (one (laid_out Across));
    88 ↦ does (one (OfSorting (OrderedBy ByExtension)));
    -- Z and 1
    90 ↦ does (one (OfColumn Context True));
    49 ↦ does (one (OfPrinting OneEachUnlessLong));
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
    (Cons (ValuedName (Named Meaning)) (switch b"--dired" (one (OfPrinting ForDired)))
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
    (Cons (ValuedName (Named Meaning)) (long MayTake b"--color" TakesColourWhen)
    (Cons (ValuedName (Named Meaning)) (long MayTake b"--hyperlink" TakesLinkWhen)
    (Cons (ValuedName (Named Meaning)) (long MustTake b"--block-size" TakesUnit)
    (Cons (ValuedName (Named Meaning)) (switch b"--context" (one (OfColumn Context True)))
    (Cons (ValuedName (Named Meaning)) (switch b"--author" (one (OfColumn Author True)))
    (Cons (ValuedName (Named Meaning)) (long NoValue b"--help" (Tells help_text))
    (Cons (ValuedName (Named Meaning)) (long NoValue b"--version" (Tells version_text))
    (Nil (ValuedName (Named Meaning))))))))))))))))))))))))))))))))))))))))))))))

-- With --zero there are no columns and no colours, and names are printed as they are, unless a
-- later option says otherwise.
const ends_with_zero : List Change =
  Cons Change (OfNaming EndedByZero)
  (Cons Change (OfPrinting OneEachUnlessLong)
  (Cons Change (OfPrinting (ColouredWhen Never))
  (two (OfNaming (QuotedWith Literal)) (OfNaming (ControlsHidden False)))))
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
  (Cons WordLine (word b"clocale" (quoted CLocale))
  (Nil WordLine))))))))))

fn marked (mark : Mark) : List Change = one (OfNaming (MarkedWith mark))

const marks : List WordLine =
  Cons WordLine (word b"none" (marked NoMark))
  (Cons WordLine (word b"slash" (marked Slashes))
  (Cons WordLine (word b"file-type" (marked KindMarks))
  (Cons WordLine (word b"classify" (marked AllMarks))
  (Nil WordLine))))
```

`--classify`, `--color` and `--hyperlink` take a WHEN, and without one they mean
`always`. `auto` asks whether standard output is a terminal.

```ken
fn when_words (asks : When → Change) : List WordLine =
  Cons
    WordLine
    (MkWordLine
      (Cons Bytes b"always" (Cons Bytes b"yes" (Cons Bytes b"force" (Nil Bytes))))
      (one (asks Always)))
  (Cons
    WordLine
    (MkWordLine
      (Cons Bytes b"never" (Cons Bytes b"no" (Cons Bytes b"none" (Nil Bytes))))
      (one (asks Never)))
  (Cons
    WordLine
    (MkWordLine
      (Cons Bytes b"auto" (Cons Bytes b"tty" (Cons Bytes b"if-tty" (Nil Bytes))))
      (one (asks OnTerminal)))
  (Nil WordLine)))

fn by_when
      (seen : Settings) (option : Bytes) (asks : When → Change) (value : Option Bytes)
    : Result Ending Settings =
  match value {
    None ↦ Ok Ending Settings (changed seen (asks Always));
    Some given ↦ by_word seen (when_words asks) option given
  }

const formats : List WordLine =
  Cons
    WordLine
    (MkWordLine (Cons Bytes b"verbose" (Cons Bytes b"long" (Nil Bytes))) (one in_long))
  (Cons WordLine (word b"commas" (one (laid_out WithCommas)))
  (Cons
    WordLine
    (MkWordLine
      (Cons Bytes b"horizontal" (Cons Bytes b"across" (Nil Bytes)))
      (one (laid_out Across)))
  (Cons WordLine (word b"vertical" (one (laid_out Downwards)))
  (Cons WordLine (word b"single-column" (one (laid_out OneEach)))
  (Nil WordLine)))))
```

### Help

```ken
const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: ls [OPTION]... [FILE]...\n"
    (Cons Bytes b"List each FILE, or the working directory.\n"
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
    (Cons Bytes b"  -Z, --context               the security context, which is always ?\n"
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
    (Cons Bytes b"Layout:\n"
    (Cons Bytes b"  -1                          one entry on a line\n"
    (Cons Bytes b"  -C                          in columns, downwards; so on a terminal\n"
    (Cons Bytes b"  -x                          in columns, across\n"
    (Cons Bytes b"  -m                          one after the other, with commas\n"
    (Cons Bytes b"      --format=WORD           long, verbose, commas, across, horizontal,\n"
    (Cons Bytes b"                              vertical or single-column\n"
    (Cons Bytes b"  -w, --width=COLS            the width of a line, 0 for no end\n"
    (Cons Bytes b"  -T, --tabsize=COLS          the distance of the tabs, 0 for none\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"For terminals and programs:\n"
    (Cons Bytes b"      --color[=WHEN]          colours, as LS_COLORS says\n"
    (Cons Bytes b"      --hyperlink[=WHEN]      each name as a link to its file\n"
    (Cons Bytes b"  -D, --dired                 with -l, also where the names are, for Emacs\n"
    (Cons Bytes b"WHEN is always, auto or never, and always if it is left out.\n"
    (Cons Bytes b"\n"
    (Cons Bytes b"      --help                  print this text\n"
    (Cons Bytes b"      --version               print the tool's name\n"
    (Nil
      Bytes)))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))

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
- **The layout.** Without an option, a terminal gets columns and anything else
  one name on a line.
- **The quoting.** `QUOTING_STYLE` counts if no option says it. After that,
  names for a terminal are quoted for a shell, and octets that cannot be printed
  are hidden there.
- **The width of a line** comes from `-w`, or else from `COLUMNS`, and is 80 if
  neither says it. The host cannot ask a [terminal](#divergences-from-gnu-ls)
  how wide it is. 0 means a line without an end, and so does a number of more
  than 63 bits.
- **The tabs** stand 8 apart, or as `-T` or `TABSIZE` says. 0 means that there
  are none. There are none beside colours either.
- **`-D`** needs the long format and no hyperlinks. An option after it that says
  otherwise turns it off. With `--zero` it is an error.
- **Sizes and times** have [their](#sizes) [own rules](#times), and so have
  [colours](#colours).

A value in the environment that is no good gets a warning, and the run goes on.
It gets none if the listing has no use for it.

```ken
-- All that the listing needs to know. First, whether the listing of a directory begins with its
-- name, and at the end the operands and the warnings.
data How = MkHow Bool Choice LinkRule Order Columns Look Shown Page (List Bytes) (List Bytes)

-- The key, the time that counts, -r, and --group-directories-first.
data Order = MkOrder Key Stamp Bool Bool

-- How a name is written: the mark, the quoting, whether control octets are hidden, and the end
-- of a line.
data Look = MkLook Mark Quoting Bool Bytes

-- The unit of blocks, that of sizes, and the formats of times.
data Shown = MkShown SizeUnit SizeUnit Times

-- The layout, the width of a line and the distance of the tabs, the colours, what a hyperlink
-- begins with, and whether the lines of -D follow. A width or distance of 0 means none.
data Page = MkPage Layout Int Int (Option Colours) Addressing Bool

-- Warnings, and why the run ends after them.
data Refused = MkRefused (List Bytes) Ending

-- A number, and the warnings about where it comes from.
data Heard = MkHeard Int (List Bytes)

const Environment : Type = List (Prod Bytes Bytes)

fn asked_for
      (terminal : Bool) (environment : Environment) (argv : List Bytes)
    : Result Refused How =
  match read_valued_arguments
    (Named Meaning)
    Settings b"ls" long_names letter_takes
    (first_operand_ends environment)
    after_option
    (no_settings terminal)
    argv {
    Err ending ↦ Err Refused How (MkRefused (Nil Bytes) ending);
    Ok settings ↦ settled environment settings
  }

fn settled (environment : Environment) (settings : Settings) : Result Refused How =
  match settings {
    MkSettings choice sorting asked_columns naming sizing printing operands ↦
      let
        layout : Layout = layout_for printing;
        columns : Columns = column_changed asked_columns Long (is_long layout);
        width : Heard = width_for environment printing layout;
        tabs : Heard = tabs_for environment printing layout;
        warnings : List Bytes = list_append Bytes (heard_warnings width) (heard_warnings tabs);
        more_warnings : List Bytes =
          list_append Bytes warnings (quoting_warnings environment naming)
      in
        match bool_and (writes_places printing layout) (ends_with_nothing naming) {
          True ↦
            Err
              Refused
              How
              (MkRefused warnings (Refusal b"--dired and --zero are incompatible"));
          False ↦
            match times_for environment (shows Long columns) sizing {
              Err ending ↦ Err Refused How (MkRefused more_warnings ending);
              Ok times ↦
                match colours_for environment printing {
                  MkColouring colours last_warnings ↦
                    Ok
                      Refused
                      How
                      (MkHow
                        (bool_or (recursive choice) (more_than_one operands))
                        choice
                        (links_for choice columns naming)
                        (order_for sorting columns)
                        columns
                        (look_for (to_terminal printing) environment naming)
                        (MkShown
                          (block_unit environment sizing)
                          (size_unit environment sizing)
                          times)
                        (MkPage
                          layout
                          (heard_number width)
                          (tabs_beside colours (heard_number tabs))
                          colours
                          (match has_links printing {
                            True ↦ ToFiles b"" b"";
                            False ↦ NoAddresses
                          })
                          (writes_places printing layout))
                        (or_here operands)
                        (list_append Bytes more_warnings last_warnings))
                }
            }
        }
  }

fn layout_for (printing : Printing) : Layout =
  match printing {
    MkPrinting terminal asked _ _ _ _ _ ↦
      match asked {
        Some layout ↦ layout;
        None ↦
          match terminal {
            True ↦ Downwards;
            False ↦ OneEach
          }
      }
  }

-- Whether names share a line, so that its width counts.
fn shares_lines (layout : Layout) : Bool =
  match layout {
    Downwards ↦ True;
    Across ↦ True;
    WithCommas ↦ True;
    OneEach ↦ False;
    InLong ↦ False
  }

fn width_for (environment : Environment) (printing : Printing) (layout : Layout) : Heard =
  match printing {
    MkPrinting _ _ asked _ coloured _ _ ↦
      match asked {
        Some width ↦ MkHeard (width_or_none width) (Nil Bytes);
        None ↦
          match bool_or coloured (shares_lines layout) {
            False ↦ MkHeard 80 (Nil Bytes);
            True ↦
              match environment_value b"COLUMNS" environment {
                None ↦ MkHeard 80 (Nil Bytes);
                Some text ↦
                  match text {
                    b"" ↦ MkHeard 80 (Nil Bytes);
                    _ ↦
                      match whole_number text {
                        Some width ↦ MkHeard (width_or_none width) (Nil Bytes);
                        None ↦ not_heard 80 b"width in environment variable COLUMNS" text
                      }
                  }
              }
          }
      }
  }

fn width_or_none (width : Int) : Int =
  match leq_int width 9223372036854775807 {
    True ↦ width;
    False ↦ 0
  }

fn tabs_for (environment : Environment) (printing : Printing) (layout : Layout) : Heard =
  match printing {
    MkPrinting _ _ _ asked _ _ _ ↦
      match asked {
        Some distance ↦ MkHeard distance (Nil Bytes);
        None ↦
          match shares_lines layout {
            False ↦ MkHeard 8 (Nil Bytes);
            True ↦
              match environment_value b"TABSIZE" environment {
                None ↦ MkHeard 8 (Nil Bytes);
                Some text ↦
                  match distance_in text {
                    Some distance ↦ MkHeard distance (Nil Bytes);
                    None ↦ not_heard 8 b"tab size in environment variable TABSIZE" text
                  }
              }
          }
      }
  }

fn distance_in (text : Bytes) : Option Int =
  match whole_number text {
    None ↦ None Int;
    Some distance ↦
      match leq_int distance 18446744073709551615 {
        True ↦ Some Int distance;
        False ↦ None Int
      }
  }

fn not_heard (usual : Int) (what : Bytes) (text : Bytes) : Heard =
  MkHeard
    usual
    (Cons
      Bytes
      (bytes_concat
        b"ignoring invalid "
        (bytes_concat what (bytes_concat b": " (quote_operand_bytes text))))
      (Nil Bytes))

fn heard_number (heard : Heard) : Int =
  match heard {
    MkHeard number _ ↦ number
  }

fn heard_warnings (heard : Heard) : List Bytes =
  match heard {
    MkHeard _ warnings ↦ warnings
  }

fn tabs_beside (colours : Option Colours) (distance : Int) : Int =
  match colours {
    None ↦ distance;
    Some _ ↦ 0
  }

fn writes_places (printing : Printing) (layout : Layout) : Bool =
  match printing {
    MkPrinting _ _ _ _ _ linked dired ↦
      bool_and dired (bool_and (is_long layout) (bool_not linked))
  }

fn has_links (printing : Printing) : Bool =
  match printing {
    MkPrinting _ _ _ _ _ linked _ ↦ linked
  }

fn ends_with_nothing (naming : Naming) : Bool =
  match naming {
    MkNaming _ _ _ line_end ↦ bytes_deceq_eq line_end b"\0"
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

fn look_for (terminal : Bool) (environment : Environment) (naming : Naming) : Look =
  match naming {
    MkNaming mark quoting hidden line_end ↦
      MkLook
        mark
        (match quoting {
          Some style ↦ style;
          None ↦
            match environment_value b"QUOTING_STYLE" environment {
              None ↦ usual_quoting terminal;
              Some word ↦ quoting_named (usual_quoting terminal) word
            }
        })
        (match hidden {
          Some asked ↦ asked;
          None ↦ terminal
        })
        line_end
  }

fn usual_quoting (terminal : Bool) : Quoting =
  match terminal {
    True ↦ ShellEscape;
    False ↦ Literal
  }

fn quoting_named (usual : Quoting) (given : Bytes) : Quoting =
  match naming_changed_by (fitting_changes quotings given) {
    MkNaming _ quoting _ _ ↦
      match quoting {
        None ↦ usual;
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
  match all_changed (no_settings False) changes {
    MkSettings _ _ _ naming _ _ _ ↦ naming
  }

fn quoting_warnings (environment : Environment) (naming : Naming) : List Bytes =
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
number and another `0` an octal one.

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
    Some width ↦ Ok Ending Settings (changed seen (OfPrinting (AsWideAs width)));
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
          True ↦ Ok Ending Settings (changed seen (OfPrinting (WithTabsOf value)));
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

A value of the environment is never refused. `10x` counts as `10` and `1KBx` as
`1KB`, up to the first letter that does not fit. A unit that is too large counts
as 2^64 - 1. A value that names no unit, such as `foo` or `0`, stands for the
unit that blocks have without any setting, for sizes too.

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
    Err problem ↦
      match problem {
        NoSize ↦ usual_unit environment;
        WrongLetters before ↦ before;
        TooLarge ↦ largest_unit
      }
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
-- With wrong letters goes the unit that the text before them names.
data SizeProblem = NoSize | WrongLetters SizeUnit | TooLarge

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
        None ↦ wrong_after count;
        Some power ↦
          match factor_of power rest {
            None ↦ wrong_after (mul_int count (begun_factor power rest));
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
            True ↦ wrong_after 1;
            False ↦ Err SizeProblem SizeUnit NoSize
          };
        Some power ↦
          match factor_of power rest {
            None ↦ wrong_after (begun_factor power rest);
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
      match leq_int size largest_size {
        True ↦ Ok SizeProblem SizeUnit unit;
        False ↦ Err SizeProblem SizeUnit TooLarge
      }
  }

const largest_size : Int = 18446744073709551615

const largest_unit : SizeUnit = Units largest_size b""

fn wrong_after (size : Int) : Result SizeProblem SizeUnit =
  Err
    SizeProblem
    SizeUnit
    (WrongLetters
      (match leq_int size largest_size {
        True ↦ Units size b"";
        False ↦ largest_unit
      }))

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

-- What the letters stand for if wrong ones come after them.
fn begun_factor (power : Power) (rest : List UInt8) : Int =
  match power {
    MkPower times _ ↦
      match rest {
        Nil ↦ to_the 1024 times;
        Cons first _ ↦
          match first {
            66 ↦ to_the 1000 times;
            68 ↦ to_the 1000 times;
            _ ↦ to_the 1024 times
          }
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
      WrongLetters _ ↦ bytes_concat b"invalid suffix in " named;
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

-- `now` and `nanos` count nanoseconds since 1970, and `days` has the day of `nanos`. A time
-- that the calendar does not reach is printed as its number of seconds.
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
            Ok entry ↦
              host_bind
                APartial
                Entry
                Looked
                (with_address cap how entry)
                (λready. look_at_operands cap how rest (Cons Entry ready newest) run);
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
        (print_entries how True (operands_of how) entries entries run)
        (λlater. finish how later);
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
              (λend. finish how end))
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
        (print_entries how True (operands_of how) all files run)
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
      (put_header how directory run)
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
        (print_entries how (waits_for_all how) (names_of entries) entries entries after_total)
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

- `-l`, `-s`, `-i`, `-Z`, `--hyperlink` and an order by time or size look at
  every entry.
- `-F` looks at files, to see whether they are programs.
- `-L` looks through links if the kind of what they lead to matters.
- `--group-directories-first` looks at links.
- `--color` looks at files, directories and links, but only at those kinds that
  can get [more than one colour](#colours).

An entry that cannot be looked at is reported and still has its line, with a `?`
for each thing that is not known.

**`..` of the working directory is out of sight.** It lies outside the
capability, so its line has only `?`. That is no failure: there is no message,
and the exit code stays 0. For any other directory the tool finds where `..` is.
If a link is on the way, that takes a look at the path, by
`Capability.Filesystem.Path.Resolve`.

```ken
-- An entry: its name and its path, its kind, what is known of it, what it leads to if it is a
-- link, its rank in the order, where its `..` is, and the address of its hyperlink.
data Entry =
  MkEntry Bytes Bytes FileKind (Option FileMetadata) Target (List Int) Parent (Option Bytes)

-- The text of a link, and what it leads to. Each is looked up only if the listing shows it.
data Target = MkTarget (Option Bytes) Behind

-- `OutOfSight` is outside the working directory. `NotFound` is also what nobody looked for.
data Behind = Leads FileMetadata | NotFound | OutOfSight

data Parent = AboveScope | ParentAt Bytes | NotKnown

const no_target : Target = MkTarget (None Bytes) NotFound

fn behind_facts (behind : Behind) : Option FileMetadata =
  match behind {
    Leads facts ↦ Some FileMetadata facts;
    NotFound ↦ None FileMetadata;
    OutOfSight ↦ None FileMetadata
  }

fn entry_name (entry : Entry) : Bytes =
  match entry {
    MkEntry name _ _ _ _ _ _ _ ↦ name
  }

fn entry_path (entry : Entry) : Bytes =
  match entry {
    MkEntry _ path _ _ _ _ _ _ ↦ path
  }

fn entry_kind (entry : Entry) : FileKind =
  match entry {
    MkEntry _ _ kind _ _ _ _ _ ↦ kind
  }

fn entry_facts (entry : Entry) : Option FileMetadata =
  match entry {
    MkEntry _ _ _ facts _ _ _ _ ↦ facts
  }

fn entry_target (entry : Entry) : Target =
  match entry {
    MkEntry _ _ _ _ target _ _ _ ↦ target
  }

fn entry_rank (entry : Entry) : List Int =
  match entry {
    MkEntry _ _ _ _ _ rank _ _ ↦ rank
  }

fn parent_known (entry : Entry) : Parent =
  match entry {
    MkEntry _ _ _ _ _ _ parent _ ↦ parent
  }

fn entry_address (entry : Entry) : Option Bytes =
  match entry {
    MkEntry _ _ _ _ _ _ _ address ↦ address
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
        FileKind.KFile ↦ bool_or (marks_every_kind how) (has_colour how tells_files_apart);
        FileKind.KSymlink ↦
          bool_or
            (bool_or (groups_directories how) (has_colour how looks_behind_links))
            (bool_and
              (follows_all how)
              (bool_or
                (has_colour how (λ_. True))
                (bool_or (marks_something how) (recursive (choice_of how)))));
        FileKind.KOther ↦
          bool_or
            (bool_or (marks_something how) (has_colour how (λ_. True)))
            (bool_or (groups_directories how) (recursive (choice_of how)));
        FileKind.KDirectory ↦ has_colour how tells_directories_apart;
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
      (bool_or
        (bool_or (shows Long columns) (bool_or (shows Blocks columns) (shows Inode columns)))
        (bool_or (shows Context columns) (gives_addresses how)))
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
                MkSight seen problem ↦
                  host_bind
                    APartial
                    Entry
                    Looked
                    (with_address cap how seen)
                    (λentry.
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
                      })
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

-- Messages name an entry of the working directory without `./`, though a header has it. They
-- keep all slashes at the end of an operand.
fn short_path (directory : Bytes) (name : Bytes) : Bytes =
  match directory {
    b"." ↦ name;
    _ ↦
      match ends_in_slash directory {
        True ↦ bytes_concat directory name;
        False ↦ joined directory name
      }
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
    (None Bytes)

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
          (MkEntry name path kind known no_target (rank how name known) parent (None Bytes));
      True ↦
        host_bind
          APartial
          (Option Bytes)
          Entry
          (text_if_shown cap how path)
          (λtext.
            host_bind
              APartial
              Behind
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
                    parent
                    (None Bytes))))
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
    : HostIO APartial Behind
    visits [FS] =
  match bool_or
    (bool_or (groups_directories how) (has_colour how looks_behind_links))
    (bool_and
      (shows Long (columns_of how))
      (bool_or (marks_kinds how) (has_colour how colours_what_is_missing))) {
    False ↦ host_pure APartial Behind NotFound;
    True ↦
      host_bind
        APartial
        (Result IOError FileMetadata)
        Behind
        (look_through cap path)
        (λseen.
          host_pure
            APartial
            Behind
            (match seen {
              Ok facts ↦ Leads facts;
              Err reason ↦
                match is_out_of_sight reason {
                  True ↦ OutOfSight;
                  False ↦ NotFound
                }
            }))
  }

fn is_out_of_sight (reason : IOError) : Bool =
  match io_error_errno reason {
    Some _ ↦ False;
    None ↦ bytes_deceq_eq (io_error_text reason) (io_error_text IOError.CapabilityDenied)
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

-- A path to an entry: the directory's own path without the slashes at its end, a slash, and the
-- name.
fn joined (directory : Bytes) (name : Bytes) : Bytes =
  bytes_concat
    (match ends_in_slash directory {
      True ↦ without_last_slashes directory;
      False ↦ directory
    })
    (bytes_concat b"/" name)

fn without_last_slashes (path : Bytes) : Bytes =
  list_to_bytes (reverse UInt8 (after_slashes (reverse UInt8 (bytes_to_list path))))

fn after_slashes (octets : List UInt8) : List UInt8 =
  match octets {
    Nil ↦ octets;
    Cons first rest ↦
      match first {
        47 ↦ after_slashes rest;
        _ ↦ octets
      }
  }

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

In the long format and in columns, a name that gets [a space before it](#names)
for the quotes of another is wider by that space. This is known only when all
names are, so `with_spaces` adds it to the ranks then.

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
    MkEntry name path kind facts target _ parent address ↦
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
          address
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
      match behind_facts behind {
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
[Each of these entries is one item](#lines), since the items are a `map` over
them, and [columns lose no item](#columns).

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

With `-l`, `-s`, `-i` or `-Z` cells stand before each name: inode, blocks, mode,
links, owner, group, author, security context, size. A cell is as wide as the
widest of its column, and a number stands on the right. The time and the name
come after the cells and have no fixed width. The files among the operands are
printed without the directories, but the directories count for the width of the
columns.

With `-m` a cell is only as wide as it has to be. So it is with `-i` for a
directory in no order, `-U` or `-f`, if each name has its own line. GNU prints
such a line before it reads the next entry. With `-s` it needs the total first,
and with `-R` and in every other layout it waits too, so the cells line up.

The tool cannot ask for a security context, so `-Z` prints a `?` for each entry.
GNU does so too on a system without contexts.

What is printed is a list of parts, so that `-D` can [count the text without its
colours and find the names](#what--d-adds).

```ken
data Cell = OnLeft Bytes | OnRight Bytes

fn cell_text (cell : Cell) : Bytes =
  match cell {
    OnLeft text ↦ text;
    OnRight text ↦ text
  }

-- Text, a sequence that changes the colour, the name of an entry, or a name in a header.
data Part = Plain Bytes | Ink Bytes | NameHere Bytes | HeaderHere Bytes

fn part_text (part : Part) : Bytes =
  match part {
    Plain text ↦ text;
    Ink text ↦ text;
    NameHere text ↦ text;
    HeaderHere text ↦ text
  }

fn just (part : Part) : List Part = Cons Part part (Nil Part)

-- Prints `entries`. The columns are as wide as `measured` needs them if GNU `waits` for all
-- entries, and `names` decides whether there is a space before names without quotes.
proc print_entries
      (how : How)
      (waits : Bool)
      (names : List Bytes)
      (measured : List Entry)
      (entries : List Entry)
      (run : Run)
    : HostIO APartial Run
    visits [System, Clock, Console] =
  match shows Long (columns_of how) {
    False ↦
      put_parts (listing how waits no_names 0 (some_quoted how names) measured entries) run;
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
                  put_parts
                    (listing
                      how
                      waits
                      (known_names knowing)
                      now
                      (some_quoted how names)
                      measured
                      entries)
                    knowing
              }))
  }

fn listing
      (how : How)
      (waits : Bool)
      (known : Known)
      (now : Int)
      (aligned : Bool)
      (measured : List Entry)
      (entries : List Entry)
    : List Part =
  let
    devices : Devices = device_widths measured;
    rows : List (List Cell) = map Entry (List Cell) (cells how known devices) measured;
    widths : List Int = widths_in (layout_of how) waits (column_widths rows);
    days : List Day = all_days (times_shown how entries) (Nil Day)
  in
    arranged how (map Entry Item (item how known now days devices widths aligned) entries)

-- Whether GNU reads a directory to its end before it prints a line, if each name has its own.
fn waits_for_all (how : How) : Bool =
  bool_or
    (bool_not (is_as_listed how))
    (bool_or (shows Blocks (columns_of how)) (recursive (choice_of how)))

fn is_as_listed (how : How) : Bool =
  match order_of how {
    MkOrder key _ _ _ ↦
      match key {
        AsListed ↦ True;
        ByName ↦ False;
        ByTime ↦ False;
        BySize ↦ False;
        ByVersion ↦ False;
        ByExtension ↦ False;
        ByWidth ↦ False
      }
  }

fn no_widths (widths : List Int) : List Int = map Int Int (λ_. 0) widths

fn widths_in (layout : Layout) (waits : Bool) (widths : List Int) : List Int =
  match layout {
    WithCommas ↦ no_widths widths;
    OneEach ↦
      match waits {
        True ↦ widths;
        False ↦ no_widths widths
      };
    InLong ↦ widths;
    Downwards ↦ widths;
    Across ↦ widths
  }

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

-- One entry of a listing: its cells, the space for the quotes of others, the entry, its name as
-- it is written, the column where GNU has the name begin if each item has a line, and how many
-- columns all of it takes. Only layouts that share lines need the last.
data Item = MkItem Bytes Bytes Entry Text Int Int

fn item
      (how : How)
      (known : Known)
      (now : Int)
      (days : List Day)
      (devices : Devices)
      (widths : List Int)
      (aligned : Bool)
      (entry : Entry)
    : Item =
  let
    text : Text = written how False (entry_name entry);
    time : Bytes = bytes_join (time_and_space how now days entry);
    before : Bytes =
      bytes_concat (bytes_join (padded widths (cells how known devices entry))) time;
    since_size : Int = add_int (add_int (last_of widths) 1) (bytes_length time);
    room : Bytes = room_for_quotes aligned text
  in
    MkItem
      before
      room
      entry
      text
      (match shows Long (columns_of how) {
        False ↦ 0;
        True ↦
          match shows_whose (columns_of how) {
            True ↦ since_size;
            False ↦ bytes_length before
          }
      })
      (match shares_lines (layout_of how) {
        False ↦ 0;
        True ↦
          add_int
            (bytes_length (bytes_concat before room))
            (add_int
              (width_of (text_octets text))
              (bytes_length (sign (mark_of how) (entry_kind entry) (entry_facts entry))))
      })

fn room_for_quotes (aligned : Bool) (text : Text) : Bytes =
  match bool_and aligned (bool_not (is_quoted text)) {
    True ↦ b" ";
    False ↦ b""
  }

fn shows_whose (columns : Columns) : Bool =
  bool_or
    (bool_or (shows Owner columns) (shows Group columns))
    (bool_or (shows Author columns) (shows Context columns))

fn last_of (widths : List Int) : Int =
  match widths {
    Nil ↦ 0;
    Cons first rest ↦
      match rest {
        Nil ↦ first;
        Cons _ _ ↦ last_of rest
      }
  }

fn item_width (item : Item) : Int =
  match item {
    MkItem _ _ _ _ _ width ↦ width
  }

fn own_start (item : Item) : Int =
  match item {
    MkItem _ _ _ _ start _ ↦ start
  }

-- An item that begins in this column of the line. For GNU the space for quotes belongs to a
-- name, and it counts one for a target too, though it prints none there.
fn item_parts (how : How) (from : Int) (item : Item) : List Part =
  match item {
    MkItem before room entry text _ _ ↦
      let
        octets : Int = bytes_length (bytes_concat room (text_octets text));
        aligned : Bool =
          bool_and (lines_names_up how) (bool_or (is_quoted text) (bytes_deceq_eq room b" "))
      in
        list_append
          Part
          (normal_colour how)
          (Cons
            Part
            (Plain
              (bytes_join
                (Cons Bytes (indentation how)
                (Cons Bytes before
                (Cons Bytes room
                (Nil Bytes))))))
            (list_append
              Part
              (in_colour
                how
                from
                octets
                (entry_paint how entry)
                (NameHere
                  (linked
                    (entry_address entry)
                    (bool_and aligned (is_quoted text))
                    (text_octets text))))
              (target_or_mark how (add_int (add_int from octets) 4) aligned entry)))
  }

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

fn spaces (count : Int) : Bytes = repeated b" " count

-- The text so many times, or none if the number is not positive. Each level doubles the text,
-- and 16 are enough for every cell and every gap.
fn repeated (text : Bytes) (count : Int) : Bytes = doubled batch_doublings text count

fn doubled (levels : Nat) (text : Bytes) (count : Int) : Bytes =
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
            (doubled fewer (bytes_concat text text) (div_int count 2))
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
              False ↦ if_shown (shows Context columns) no_context (Nil Cell);
              True ↦ long_cells columns known devices sizes entry facts
            }))
    }

const no_context : Cell = OnRight b"?"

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
          (if_shown
            (shows Context columns)
            no_context
            (Cons Cell (OnRight (size_text sizes devices facts)) (Nil Cell)))))))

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
              (bytes_concat (indentation how) b"total ")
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

## Columns

`-C` fills columns downwards and `-x` across. In both, a column is as wide as
its widest item and the two spaces after it, and never less than 3. The last
column needs no spaces after it, but it counts at least 3 as well.

The tool takes the greatest number of columns that is allowed. No more are tried
than there are names, nor more than a third of the width, rounded up. A number
is allowed in two cases: every column counts 3, or together they count less than
the width.

**That is not the same as "it fits".** `-w 4` prints `a  bcd`, which is wider,
and `-w 16` prints `a b c dd e` in three columns, although 14 are enough for all
five. GNU does the same.

`-m` puts names one after the other and begins a new line where the next one and
its comma would not fit. A width of 0 means one line for all, without tabs and
without the space for quotes.

```ken
fn arranged (how : How) (items : List Item) : List Part =
  match layout_of how {
    OneEach ↦ one_by_one how items;
    InLong ↦ one_by_one how items;
    WithCommas ↦ in_a_row how 0 items;
    Downwards ↦ in_columns_or_a_row how True items;
    Across ↦ in_columns_or_a_row how False items
  }

fn one_by_one (how : How) (items : List Item) : List Part =
  match items {
    Nil ↦ Nil Part;
    Cons first rest ↦
      list_append
        Part
        (item_parts how (own_start first) first)
        (Cons Part (Plain (line_end how)) (one_by_one how rest))
  }

-- The first item begins in this column of the line.
fn in_a_row (how : How) (from : Int) (items : List Item) : List Part =
  match items {
    Nil ↦ Nil Part;
    Cons first rest ↦
      let after : Int =
        add_int from (item_width first)
      in
        list_append
          Part
          (item_parts how from first)
          (match rest {
            Nil ↦ just (Plain (line_end how));
            Cons next _ ↦
              match goes_on (line_width how) (add_int after (add_int (item_width next) 2)) {
                True ↦ Cons Part (Plain b", ") (in_a_row how (add_int after 2) rest);
                False ↦
                  Cons Part (Plain (bytes_concat b"," (line_end how))) (in_a_row how 0 rest)
              }
          })
  }

fn goes_on (width : Int) (needed : Int) : Bool =
  match width {
    0 ↦ True;
    _ ↦ leq_int (add_int needed 1) width
  }

fn in_columns_or_a_row (how : How) (down : Bool) (items : List Item) : List Part =
  match has_an_end (line_width how) {
    False ↦ line_with_gaps how (Nil Int) 0 items;
    True ↦ in_columns how down items
  }

fn in_columns (how : How) (down : Bool) (items : List Item) : List Part =
  let
    widths : List Int = map Item Int item_width items;
    count : Int = nat_to_int (columns_for down (line_width how) widths);
    sizes : List Int = column_sizes (columns_in Int down count widths)
  in
    concat_map (List Item) Part (line_with_gaps how sizes 0) (lines_in Item down count items)

-- The items of a line and the gaps between them. Without sizes a gap is two spaces.
fn line_with_gaps (how : How) (sizes : List Int) (from : Int) (items : List Item) : List Part =
  match items {
    Nil ↦ Nil Part;
    Cons first rest ↦
      list_append
        Part
        (item_parts how from first)
        (match rest {
          Nil ↦ just (Plain (line_end how));
          Cons _ _ ↦
            match sizes {
              Nil ↦ Cons Part (Plain b"  ") (line_with_gaps how sizes 0 rest);
              Cons size more ↦
                let next : Int =
                  add_int from size
                in
                  Cons
                    Part
                    (Plain (gap (tab_distance how) (add_int from (item_width first)) next))
                    (line_with_gaps how more next rest)
            }
        })
  }
```

A gap has as many tabs as fit, and spaces after them. There is a tab only if it
reaches further than one space would, and with tabs 1 apart the last step is a
space.

```ken
fn gap (tabs : Int) (from : Int) (to : Int) : Bytes =
  match tabs {
    0 ↦ spaces (sub_int to from);
    1 ↦ bytes_concat (repeated b"\t" (sub_int (sub_int to from) 1)) b" ";
    _ ↦
      match leq_int (add_int (div_int (add_int from 1) tabs) 1) (div_int to tabs) {
        False ↦ spaces (sub_int to from);
        True ↦
          bytes_concat
            (repeated b"\t" (sub_int (div_int to tabs) (div_int from tabs)))
            (spaces (mod_int to tabs))
      }
  }
```

The items of `-C` are cut into columns, and turning these over gives the lines.
For `-x` it is the other way round.

```ken
fn columns_in (t : Type) (down : Bool) (count : Int) (items : List t) : List (List t) =
  match down {
    True ↦ groups t (rows_for count (nat_to_int (length t items))) items;
    False ↦ turned_over t (groups t count items)
  }

fn lines_in (t : Type) (down : Bool) (count : Int) (items : List t) : List (List t) =
  match down {
    True ↦ turned_over t (groups t (rows_for count (nat_to_int (length t items))) items);
    False ↦ groups t count items
  }

fn rows_for (count : Int) (items : Int) : Int = div_int (sub_int (add_int items count) 1) count

-- The items in groups of this size. The last group may be smaller.
fn groups (t : Type) (size : Int) (items : List t) : List (List t) =
  match items {
    Nil ↦ Nil (List t);
    Cons _ _ ↦ groups_from t size size items
  }

-- The first group still has room for `left` items.
fn groups_from (t : Type) (size : Int) (left : Int) (items : List t) : List (List t) =
  match items {
    Nil ↦ Cons (List t) (Nil t) (Nil (List t));
    Cons first rest ↦
      match leq_int left 0 {
        True ↦
          Cons (List t) (Nil t) (into_first t first (groups_from t size (sub_int size 1) rest));
        False ↦ into_first t first (groups_from t size (sub_int left 1) rest)
      }
  }

fn into_first (t : Type) (item : t) (lists : List (List t)) : List (List t) =
  match lists {
    Nil ↦ Cons (List t) (Cons t item (Nil t)) lists;
    Cons first rest ↦ Cons (List t) (Cons t item first) rest
  }

fn turned_over (t : Type) (lists : List (List t)) : List (List t) =
  match lists {
    Nil ↦ Nil (List t);
    Cons first rest ↦ onto_each t first (turned_over t rest)
  }

-- The first item onto the first list, the second onto the second, and so on.
fn onto_each (t : Type) (items : List t) (lists : List (List t)) : List (List t) =
  match items {
    Nil ↦ lists;
    Cons first rest ↦
      match lists {
        Nil ↦ Cons (List t) (Cons t first (Nil t)) (onto_each t rest lists);
        Cons list more ↦ Cons (List t) (Cons t first list) (onto_each t rest more)
      }
  }
```

How many columns there are:

```ken
fn columns_for (down : Bool) (width : Int) (widths : List Int) : Nat =
  at_least_one (greatest (may_be_used down width widths) (most_tried width widths))

fn at_least_one (count : Nat) : Nat =
  match count {
    Zero ↦ Suc Zero;
    Suc _ ↦ count
  }

-- The greatest number up to `most` that passes, or 0.
fn greatest (passes : Nat → Bool) (most : Nat) : Nat =
  match most {
    Zero ↦ Zero;
    Suc fewer ↦
      match passes most {
        True ↦ most;
        False ↦ greatest passes fewer
      }
  }

-- The number of names, or a third of the width, rounded up, if that is less.
fn most_tried (width : Int) (widths : List Int) : Nat =
  match widths {
    Nil ↦ Zero;
    Cons _ rest ↦
      match leq_int width 0 {
        True ↦ Zero;
        False ↦ Suc (most_tried (sub_int width 3) rest)
      }
  }

fn may_be_used (down : Bool) (width : Int) (widths : List Int) (count : Nat) : Bool =
  is_narrow_enough width (column_sizes (columns_in Int down (nat_to_int count) widths))

fn is_narrow_enough (width : Int) (sizes : List Int) : Bool =
  bool_or (are_all_least sizes) (leq_int (add_int (total_of sizes) 1) width)

fn are_all_least (sizes : List Int) : Bool =
  match sizes {
    Nil ↦ True;
    Cons first rest ↦ bool_and (leq_int first 3) (are_all_least rest)
  }

fn total_of (sizes : List Int) : Int =
  match sizes {
    Nil ↦ 0;
    Cons first rest ↦ add_int first (total_of rest)
  }

-- What each column counts, from the widths of its items.
fn column_sizes (columns : List (List Int)) : List Int =
  match columns {
    Nil ↦ Nil Int;
    Cons first rest ↦
      let widest : Int =
        greatest_of first
      in
        match rest {
          Nil ↦ Cons Int (larger 3 widest) (Nil Int);
          Cons _ _ ↦ Cons Int (larger 3 (add_int widest 2)) (column_sizes rest)
        }
  }

fn greatest_of (widths : List Int) : Int =
  match widths {
    Nil ↦ 0;
    Cons first rest ↦ larger first (greatest_of rest)
  }
```

**The number of columns is the greatest that is allowed.** `columns_are_allowed`
says that it is allowed or 1, `columns_are_tried` that it is one of those that
are tried or 1, and `no_more_are_allowed` that no greater one of these is
allowed.

```ken
theorem columns_are_allowed
      (down : Bool) (width : Int) (widths : List Int)
    : IsTrue
        (bool_or
          (is_one (columns_for down width widths))
          (may_be_used down width widths (columns_for down width widths))) =
  one_or_passes
    (may_be_used down width widths)
    (greatest (may_be_used down width widths) (most_tried width widths))
    (greatest_passes (may_be_used down width widths) (most_tried width widths))

theorem columns_are_tried
      (down : Bool) (width : Int) (widths : List Int)
    : IsTrue
        (bool_or
          (is_one (columns_for down width widths))
          (leq_nat (columns_for down width widths) (most_tried width widths))) =
  one_or_passes
    (λcount. leq_nat count (most_tried width widths))
    (greatest (may_be_used down width widths) (most_tried width widths))
    (tried_or_none
      (greatest (may_be_used down width widths) (most_tried width widths))
      (most_tried width widths)
      (greatest_is_tried (may_be_used down width widths) (most_tried width widths)))

theorem no_more_are_allowed
      (down : Bool)
      (width : Int)
      (widths : List Int)
      (more : Nat)
      (above : IsTrue (lt_nat (columns_for down width widths) more))
      (tried : IsTrue (leq_nat more (most_tried width widths)))
    : Equal Bool (may_be_used down width widths more) False =
  none_greater_passes
    (may_be_used down width widths)
    (most_tried width widths)
    more
    (more_than_one_is_more
      (greatest (may_be_used down width widths) (most_tried width widths))
      more
      above)
    tried

fn is_one (count : Nat) : Bool =
  match count {
    Zero ↦ False;
    Suc before ↦ is_none before
  }

fn is_none (count : Nat) : Bool =
  match count {
    Zero ↦ True;
    Suc _ ↦ False
  }

theorem greatest_passes
      (passes : Nat → Bool) (most : Nat)
    : IsTrue (bool_or (is_none (greatest passes most)) (passes (greatest passes most))) =
  match most {
    Zero ↦ Proved;
    Suc fewer ↦
      this_or_below
        passes
        fewer
        (greatest passes fewer)
        (passes (Suc fewer))
        Refl
        (greatest_passes passes fewer)
  }

theorem this_or_below
      (passes : Nat → Bool) (fewer : Nat) (below : Nat) (answer : Bool)
    : Equal Bool (passes (Suc fewer)) answer
      → IsTrue (bool_or (is_none below) (passes below))
      → IsTrue
        (bool_or
          (is_none (if_passes answer (Suc fewer) below))
          (passes (if_passes answer (Suc fewer) below))) =
  match answer {
    True ↦ λsame. λ_. same;
    False ↦ λ_. λearlier. earlier
  }

fn if_passes (answer : Bool) (this : Nat) (below : Nat) : Nat =
  match answer {
    True ↦ this;
    False ↦ below
  }

theorem none_greater_passes
      (passes : Nat → Bool) (most : Nat)
    : (more : Nat)
      → IsTrue (lt_nat (greatest passes most) more)
      → IsTrue (leq_nat more most)
      → Equal Bool (passes more) False =
  match most {
    Zero ↦ λmore. λabove. λwithin. absurd (never_both Zero more above within);
    Suc fewer ↦
      none_greater_here
        passes
        fewer
        (greatest passes fewer)
        (passes (Suc fewer))
        Refl
        (none_greater_passes passes fewer)
  }

theorem none_greater_here
      (passes : Nat → Bool) (fewer : Nat) (below : Nat) (answer : Bool)
    : Equal Bool (passes (Suc fewer)) answer
      → ((more : Nat)
          → IsTrue
          (lt_nat below more)
          → IsTrue
          (leq_nat more fewer)
          → Equal
          Bool
          (passes more)
          False)
      → (more : Nat)
      → IsTrue (lt_nat (if_passes answer (Suc fewer) below) more)
      → IsTrue (leq_nat more (Suc fewer))
      → Equal Bool (passes more) False =
  match answer {
    True ↦ λ_. λ_. λmore. λabove. λwithin. absurd (never_both (Suc fewer) more above within);
    False ↦
      λsame.
        λearlier.
          λmore.
            λabove. λwithin. last_or_before passes more fewer within same (earlier more above)
  }

theorem last_or_before
      (passes : Nat → Bool) (more : Nat) (fewer : Nat)
    : IsTrue (leq_nat more (Suc fewer))
      → Equal Bool (passes (Suc fewer)) False
      → (IsTrue (leq_nat more fewer) → Equal Bool (passes more) False)
      → Equal Bool (passes more) False =
  match more {
    Zero ↦ λ_. λ_. λbefore. before Proved;
    Suc more2 ↦
      match fewer {
        Zero ↦
          match more2 {
            Zero ↦ λ_. λlast. λ_. last;
            Suc _ ↦ λwithin. λ_. λ_. absurd within
          };
        Suc fewer2 ↦ last_or_before (λn. passes (Suc n)) more2 fewer2
      }
  }

theorem never_both (a : Nat) (b : Nat) : IsTrue (lt_nat a b) → IsTrue (leq_nat b a) → Bottom =
  match b {
    Zero ↦ λabove. λ_. absurd above;
    Suc b2 ↦
      match a {
        Zero ↦ λ_. λwithin. absurd within;
        Suc a2 ↦ never_both a2 b2
      }
  }

theorem greatest_is_tried
      (passes : Nat → Bool) (most : Nat)
    : IsTrue (leq_nat (greatest passes most) most) =
  match most {
    Zero ↦ Proved;
    Suc fewer ↦
      match passes (Suc fewer) {
        True ↦ (proof refl for leq_nat) fewer;
        False ↦
          leq_nat_weaken_right (greatest passes fewer) fewer (greatest_is_tried passes fewer)
      }
  }

theorem tried_or_none
      (found : Nat) (most : Nat)
    : IsTrue (leq_nat found most) → IsTrue (bool_or (is_none found) (leq_nat found most)) =
  match found {
    Zero ↦ λ_. Proved;
    Suc _ ↦ λwithin. within
  }

theorem one_or_passes
      (passes : Nat → Bool) (found : Nat)
    : IsTrue (bool_or (is_none found) (passes found))
      → IsTrue (bool_or (is_one (at_least_one found)) (passes (at_least_one found))) =
  match found {
    Zero ↦ λ_. Proved;
    Suc before ↦
      match before {
        Zero ↦ λ_. Proved;
        Suc _ ↦ λpassed. passed
      }
  }

theorem more_than_one_is_more
      (found : Nat) (more : Nat)
    : IsTrue (lt_nat (at_least_one found) more) → IsTrue (lt_nat found more) =
  match found {
    Zero ↦
      match more {
        Zero ↦ λabove. above;
        Suc _ ↦ λ_. Proved
      };
    Suc _ ↦ λabove. above
  }
```

**No name is lost in the columns, and none is printed twice.** The lines hold
the same items as the listing: `lines_lose_nothing` counts them, by whatever
measure of equality. Cutting the items into groups keeps even their order.
Turning the groups over changes only the order.

```ken
theorem lines_lose_nothing
      (t : Type) (down : Bool) (columns : Int) (items : List t) (same : t → t → Bool)
    : Perm t same items (list_concat t (lines_in t down columns items)) =
  match down {
    False ↦
      λone.
        cong
          (List t)
          Nat
          items
          (list_concat t (groups t columns items))
          (count t same one)
          (sym
            (List t)
            (list_concat t (groups t columns items))
            items
            (groups_in_order t columns items));
    True ↦
      let size : Int =
        rows_for columns (nat_to_int (length t items))
      in
        λone.
          sym
            Nat
            (count t same one (list_concat t (turned_over t (groups t size items))))
            (count t same one items)
            (trans
              Nat
              (count t same one (list_concat t (turned_over t (groups t size items))))
              (count t same one (list_concat t (groups t size items)))
              (count t same one items)
              (turned_over_counts t same one (groups t size items))
              (cong
                (List t)
                Nat
                (list_concat t (groups t size items))
                items
                (count t same one)
                (groups_in_order t size items)))
  }

theorem groups_in_order
      (t : Type) (size : Int) (items : List t)
    : Equal (List t) (list_concat t (groups t size items)) items =
  match items {
    Nil ↦ Proved;
    Cons first rest ↦ groups_from_in_order t size size (Cons t first rest)
  }

theorem groups_from_in_order
      (t : Type) (size : Int) (left : Int) (items : List t)
    : Equal (List t) (list_concat t (groups_from t size left items)) items =
  match items {
    Nil ↦ Proved;
    Cons first rest ↦
      match leq_int left 0 {
        True ↦
          first_goes_first
            t
            first
            rest
            (groups_from t size (sub_int size 1) rest)
            (groups_from_in_order t size (sub_int size 1) rest);
        False ↦
          first_goes_first
            t
            first
            rest
            (groups_from t size (sub_int left 1) rest)
            (groups_from_in_order t size (sub_int left 1) rest)
      }
  }

theorem first_goes_first
      (t : Type) (first : t) (rest : List t) (lists : List (List t))
    : Equal (List t) (list_concat t lists) rest
      → Equal (List t) (list_concat t (into_first t first lists)) (Cons t first rest) =
  match lists {
    Nil ↦ λsame. cong (List t) (List t) (Nil t) rest (Cons t first) same;
    Cons list more ↦
      λsame.
        cong
          (List t)
          (List t)
          (list_append t list (list_concat t more))
          rest
          (Cons t first)
          same
  }

theorem turned_over_counts
      (t : Type) (same : t → t → Bool) (one : t) (lists : List (List t))
    : Equal Nat
        (count t same one (list_concat t (turned_over t lists)))
        (count t same one (list_concat t lists)) =
  match lists {
    Nil ↦ Proved;
    Cons first rest ↦
      trans
        Nat
        (count t same one (list_concat t (onto_each t first (turned_over t rest))))
        (add (count t same one first) (count t same one (list_concat t (turned_over t rest))))
        (count t same one (list_append t first (list_concat t rest)))
        (onto_each_counts t same one first (turned_over t rest))
        (trans
          Nat
          (add (count t same one first) (count t same one (list_concat t (turned_over t rest))))
          (add (count t same one first) (count t same one (list_concat t rest)))
          (count t same one (list_append t first (list_concat t rest)))
          (cong
            Nat
            Nat
            (count t same one (list_concat t (turned_over t rest)))
            (count t same one (list_concat t rest))
            (add (count t same one first))
            (turned_over_counts t same one rest))
          (sym
            Nat
            (count t same one (list_append t first (list_concat t rest)))
            (add (count t same one first) (count t same one (list_concat t rest)))
            ((proof count for list_append) t same one first (list_concat t rest))))
  }

theorem onto_each_counts
      (t : Type) (same : t → t → Bool) (one : t) (items : List t)
    : (lists : List (List t))
      → Equal Nat
        (count t same one (list_concat t (onto_each t items lists)))
        (add (count t same one items) (count t same one (list_concat t lists))) =
  match items {
    Nil ↦
      λlists.
        sym
          Nat
          (add Zero (count t same one (list_concat t lists)))
          (count t same one (list_concat t lists))
          ((proof zero_l for add) (count t same one (list_concat t lists)));
    Cons first rest ↦
      λlists.
        match lists {
          Nil ↦
            one_onto_one
              t
              same
              one
              first
              rest
              (Nil t)
              (Nil (List t))
              (onto_each_counts t same one rest (Nil (List t)));
          Cons list more ↦
            one_onto_one t same one first rest list more (onto_each_counts t same one rest more)
        }
  }

theorem one_onto_one
      (t : Type)
      (same : t → t → Bool)
      (one : t)
      (first : t)
      (rest : List t)
      (list : List t)
      (more : List (List t))
      (later : Equal
        Nat
        (count t same one (list_concat t (onto_each t rest more)))
        (add (count t same one rest) (count t same one (list_concat t more))))
    : Equal Nat
        (count
          t
          same
          one
          (list_append t (Cons t first list) (list_concat t (onto_each t rest more))))
        (add
          (count t same one (Cons t first rest))
          (count t same one (list_append t list (list_concat t more)))) =
  let
    in_first : Nat = count t same one (Cons t first (Nil t));
    in_rest : Nat = count t same one rest;
    in_list : Nat = count t same one list;
    in_more : Nat = count t same one (list_concat t more)
  in
    trans
      Nat
      (count
        t
        same
        one
        (list_append t (Cons t first list) (list_concat t (onto_each t rest more))))
      (add (add in_list in_first) (add in_rest in_more))
      (add
        (count t same one (Cons t first rest))
        (count t same one (list_append t list (list_concat t more))))
      (trans
        Nat
        (count
          t
          same
          one
          (list_append t (Cons t first list) (list_concat t (onto_each t rest more))))
        (add
          (count t same one (Cons t first list))
          (count t same one (list_concat t (onto_each t rest more))))
        (add (add in_list in_first) (add in_rest in_more))
        ((proof count for list_append)
          t
          same
          one
          (Cons t first list)
          (list_concat t (onto_each t rest more)))
        (both_sums
          (count t same one (Cons t first list))
          (add in_list in_first)
          (count t same one (list_concat t (onto_each t rest more)))
          (add in_rest in_more)
          (count_cons t same one first list)
          later))
      (trans
        Nat
        (add (add in_list in_first) (add in_rest in_more))
        (add (add in_rest in_first) (add in_list in_more))
        (add
          (count t same one (Cons t first rest))
          (count t same one (list_append t list (list_concat t more))))
        (outer_swapped in_list in_first in_rest in_more)
        (sym
          Nat
          (add
            (count t same one (Cons t first rest))
            (count t same one (list_append t list (list_concat t more))))
          (add (add in_rest in_first) (add in_list in_more))
          (both_sums
            (count t same one (Cons t first rest))
            (add in_rest in_first)
            (count t same one (list_append t list (list_concat t more)))
            (add in_list in_more)
            (count_cons t same one first rest)
            ((proof count for list_append) t same one list (list_concat t more)))))

theorem both_sums
      (a : Nat) (a2 : Nat) (b : Nat) (b2 : Nat) (left : Equal Nat a a2) (right : Equal Nat b b2)
    : Equal Nat (add a b) (add a2 b2) =
  trans
    Nat
    (add a b)
    (add a2 b)
    (add a2 b2)
    (cong Nat Nat a a2 (λn. add n b) left)
    (cong Nat Nat b b2 (add a2) right)

theorem outer_swapped
      (a : Nat) (b : Nat) (c : Nat) (d : Nat)
    : Equal Nat (add (add a b) (add c d)) (add (add c b) (add a d)) =
  match d {
    Zero ↦ sum_reversed a b c;
    Suc d2 ↦
      cong
        Nat
        Nat
        (add (add a b) (add c d2))
        (add (add c b) (add a d2))
        Suc
        (outer_swapped a b c d2)
  }

theorem sum_reversed
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Nat (add (add a b) c) (add (add c b) a) =
  trans
    Nat
    (add (add a b) c)
    (add c (add a b))
    (add (add c b) a)
    ((proof comm for add) (add a b) c)
    (trans
      Nat
      (add c (add a b))
      (add c (add b a))
      (add (add c b) a)
      (cong Nat Nat (add a b) (add b a) (add c) ((proof comm for add) a b))
      ((proof assoc for add) c b a))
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

A name is written in one of ten styles. `-q` then puts a `?` in the place of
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

A sign in a name could be taken for what the tool puts after it. With `-F` a
file `e@` would look like a marked link `e`. So these signs count as special,
wherever they stand in a name or in the target of a link:

- with the marks of `-F`: `=`, `>`, `@` and `|`;
- with those of `--file-type`: the same and `*`;
- in the header of a directory: only `:`.

`escape`, `c`, `clocale` and `locale` write a `\` before such a sign. `shell`,
`shell-escape` and `c-maybe` quote the name for it. The two styles that always
have the quotes of the shell write the `\` too, but only between double quotes.
`literal` leaves the name alone, so there a file and a marked link can look the
same.

In the long format and in columns, names that need no quotes get a space before
them if another name of the listing has quotes. So the names stand below each
other. An operand that cannot be looked at counts for this too.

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
    MkLook mark quoting hidden _ ↦
      let text : Text =
        in_style quoting is_header (special_signs is_header mark) name
      in
        match hidden {
          False ↦ text;
          True ↦
            match text {
              MkText octets quotes ↦
                MkText
                  (list_to_bytes (map UInt8 UInt8 hide_control (bytes_to_list octets)))
                  quotes
            }
        }
  }

fn special_signs (is_header : Bool) (mark : Mark) : List UInt8 =
  match is_header {
    True ↦ bytes_to_list b":";
    False ↦
      match mark {
        NoMark ↦ Nil UInt8;
        Slashes ↦ Nil UInt8;
        KindMarks ↦ bytes_to_list b"*=>@|";
        AllMarks ↦ bytes_to_list b"=>@|"
      }
  }

fn hide_control (octet : UInt8) : UInt8 =
  match is_printable octet {
    True ↦ octet;
    False ↦ (63 : UInt8)
  }

fn in_style (quoting : Quoting) (is_header : Bool) (signs : List UInt8) (name : Bytes) : Text =
  let
    octets : List UInt8 = bytes_to_list name;
    has_sign : Bool = has_one_of signs octets
  in
    match quoting {
      Literal ↦ MkText name False;
      Escape ↦ MkText (escaped False (bool_not is_header) signs octets) False;
      CStyle ↦ MkText (in_c_quotes signs octets) False;
      CLocale ↦ MkText (in_c_quotes signs octets) False;
      LocaleStyle ↦ MkText (signs_escaped signs (quote_operand_bytes name)) False;
      CIfNeeded ↦
        match bool_or has_sign (needs_c_quotes octets) {
          True ↦ MkText (in_c_quotes (Nil UInt8) octets) True;
          False ↦ MkText name False
        };
      ShellAlways ↦ MkText (always_quoted signs octets (in_shell_quotes octets)) False;
      ShellEscapeAlways ↦
        MkText (always_quoted signs octets (shell_escape_always_bytes name)) False;
      Shell ↦
        match bool_or has_sign
          (shell_escape_operand_needs_quote (map UInt8 UInt8 plain_control octets)) {
          True ↦ MkText (in_shell_quotes octets) True;
          False ↦ MkText name False
        };
      ShellEscape ↦
        match bool_or has_sign (shell_escape_operand_needs_quote octets) {
          True ↦ MkText (shell_escape_always_bytes name) True;
          False ↦ MkText name False
        }
    }

fn has_one_of (signs : List UInt8) (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons first rest ↦ bool_or (is_one_of signs first) (has_one_of signs rest)
  }

fn is_one_of (signs : List UInt8) (octet : UInt8) : Bool =
  contains UInt8 DecEq_instance_UInt8 octet signs
```

The escapes of C:

```ken
fn in_c_quotes (signs : List UInt8) (octets : List UInt8) : Bytes =
  bytes_concat b"\"" (bytes_concat (escaped True False signs octets) b"\"")

fn escaped
      (in_quotes : Bool) (escapes_space : Bool) (signs : List UInt8) (octets : List UInt8)
    : Bytes =
  bytes_join (map UInt8 Bytes (escaped_octet in_quotes escapes_space signs) octets)

fn escaped_octet
      (in_quotes : Bool) (escapes_space : Bool) (signs : List UInt8) (octet : UInt8)
    : Bytes =
  match octet {
    34 ↦ after_backslash_if in_quotes b"\"";
    32 ↦ after_backslash_if escapes_space b" ";
    39 ↦ b"'";
    _ ↦ after_backslash_if (is_one_of signs octet) (list_to_bytes (quote_operand_byte octet))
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

-- In a text that has its quotes already.
fn signs_escaped (signs : List UInt8) (text : Bytes) : Bytes =
  match signs {
    Nil ↦ text;
    Cons _ _ ↦ bytes_join (map UInt8 Bytes (sign_escaped signs) (bytes_to_list text))
  }

fn sign_escaped (signs : List UInt8) (octet : UInt8) : Bytes =
  after_backslash_if (is_one_of signs octet) (list_to_bytes (Cons UInt8 octet (Nil UInt8)))
```

The quotes of the shell are those of `Data.Text.ShellEscape`. `shell` differs
from `shell-escape` in what it does with octets that cannot be printed: they
stand for themselves, and only a tab, a newline and a carriage return ask for
quotes.

```ken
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

-- Only between double quotes a special sign gets a backslash.
fn always_quoted (signs : List UInt8) (octets : List UInt8) (text : Bytes) : Bytes =
  match shell_escape_double octets {
    True ↦ signs_escaped signs text;
    False ↦ text
  }
```

A mark says what kind of entry it is. After `->` it is that of the target, if
the tool looks at it and can see it. For `-p` alone it does not look, but for a
colour or for `--group-directories-first` it does. In the long format a link
itself never has one.

```ken
-- What comes after a name. A target begins in this column of the line.
fn target_or_mark (how : How) (from : Int) (aligned : Bool) (entry : Entry) : List Part =
  let mark : Mark =
    mark_of how
  in
    match entry_target entry {
      MkTarget text behind ↦
        match text {
          None ↦
            match bool_and (is_link (entry_kind entry)) (shows Long (columns_of how)) {
              True ↦ Nil Part;
              False ↦ just (Plain (sign mark (entry_kind entry) (entry_facts entry)))
            };
          Some target ↦
            let shown : Text =
              written how False target
            in
              Cons
                Part
                (Plain b" -> ")
                (list_append
                  Part
                  (in_colour
                    how
                    from
                    (bytes_length
                      (bytes_concat (room_for_quotes aligned shown) (text_octets shown)))
                    (target_paint how entry target behind)
                    (Plain
                      (linked
                        (entry_address entry)
                        (bool_and aligned (is_quoted shown))
                        (text_octets shown))))
                  (match behind_facts behind {
                    None ↦ Nil Part;
                    Some facts ↦
                      just (Plain (sign mark (metadata_kind facts) (Some FileMetadata facts)))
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
  match lines_names_up how {
    False ↦ False;
    True ↦ any_quoted how names
  }

fn lines_names_up (how : How) : Bool =
  match layout_of how {
    InLong ↦ True;
    Downwards ↦ has_an_end (line_width how);
    Across ↦ has_an_end (line_width how);
    OneEach ↦ False;
    WithCommas ↦ False
  }

fn has_an_end (width : Int) : Bool =
  match width {
    0 ↦ False;
    _ ↦ True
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
    MkHow _ choice _ _ _ _ _ _ _ _ ↦ choice
  }

fn links_of (how : How) : LinkRule =
  match how {
    MkHow _ _ links _ _ _ _ _ _ _ ↦ links
  }

fn order_of (how : How) : Order =
  match how {
    MkHow _ _ _ order _ _ _ _ _ _ ↦ order
  }

fn columns_of (how : How) : Columns =
  match how {
    MkHow _ _ _ _ columns _ _ _ _ _ ↦ columns
  }

fn look_of (how : How) : Look =
  match how {
    MkHow _ _ _ _ _ how_written _ _ _ _ ↦ how_written
  }

fn shown_of (how : How) : Shown =
  match how {
    MkHow _ _ _ _ _ _ shown _ _ _ ↦ shown
  }

fn page_of (how : How) : Page =
  match how {
    MkHow _ _ _ _ _ _ _ page _ _ ↦ page
  }

fn operands_of (how : How) : List Bytes =
  match how {
    MkHow _ _ _ _ _ _ _ _ operands _ ↦ operands
  }

fn warnings_of (how : How) : List Bytes =
  match how {
    MkHow _ _ _ _ _ _ _ _ _ warnings ↦ warnings
  }

fn has_headers (how : How) : Bool =
  match how {
    MkHow headers _ _ _ _ _ _ _ _ _ ↦ headers
  }

fn layout_of (how : How) : Layout =
  match page_of how {
    MkPage layout _ _ _ _ _ ↦ layout
  }

fn line_width (how : How) : Int =
  match page_of how {
    MkPage _ width _ _ _ _ ↦ width
  }

fn tab_distance (how : How) : Int =
  match page_of how {
    MkPage _ _ tabs _ _ _ ↦ tabs
  }

fn colours_of (how : How) : Option Colours =
  match page_of how {
    MkPage _ _ _ colours _ _ ↦ colours
  }

fn addressing_of (how : How) : Addressing =
  match page_of how {
    MkPage _ _ _ _ addressing _ ↦ addressing
  }

fn has_places (how : How) : Bool =
  match page_of how {
    MkPage _ _ _ _ _ places ↦ places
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

## Colours

With `--color` a name stands between two sequences for the terminal. The first
sets its colour and the second takes it back. `LS_COLORS` says which colour goes
with what. What it leaves out is as in this table:

| Label | For | Usual colour |
|---|---|---|
| `di` | a directory | `01;34` |
| `tw`, `ow` | one that others may write, with the sticky bit and without it | `30;42`, `34;42` |
| `st` | one with only the sticky bit | `37;44` |
| `ln` | a link, or `target`: the colour of what it leads to | `01;36` |
| `or`, `mi` | a link that leads nowhere, and what is missing behind it | none |
| `su`, `sg` | a file with a set-user bit, and one with a set-group bit | `37;41`, `30;43` |
| `ex`, `mh` | a program, and a file with several names | `01;32`, none |
| `*END` | another file whose name ends so | none |
| `fi` | any other file | none |
| `no` | text that has no colour of its own | none |
| `pi`, `so` | a pipe, a socket | `33`, `01;35` |
| `bd`, `cd` | a block device, a character device | `01;33` |
| `lc`, `rc` | what stands before and after each number | `ESC[`, `m` |
| `rs`, `ec` | the number that takes a colour back, and a text to use instead | `0`, none |
| `cl` | what clears the rest of a line | `ESC[K` |

- **An empty number, `0` and `00` are no colours.** A program with `ex=0` gets
  the colour of a file, and `mh=0` is as if it were not there. But a directory
  with `di=0` still has that sequence before its name.
- **`do` and `ca` are known and never used.** `ca` is for files with
  capabilities, and the host cannot ask for these.
- **`cl` stands after a name that goes on in the next line of the terminal**, as
  GNU reckons it. In the long format that is not where the name really stands:
  if an owner, group, author or context is shown, GNU counts from the size on.
- **There may be none.** `--color` has no effect if `LS_COLORS` and `COLORTERM`
  are unset or empty and `TERM` is none of the [terminals
  below](#reading-ls_colors). It has none either if `LS_COLORS` cannot be read,
  and a warning says so.

```ken
-- No colour, or one: its sequence with both ends, and whether it is more than an empty one, `0`
-- or `00`.
data Paint = NoPaint | MkPaint Bytes Bool

-- What takes a colour back, what ends that of `no`, the colour of `no`, what clears the rest of
-- a line, and what is printed after the last listing.
data Frame = MkFrame Bytes Bytes Paint Bytes Bytes

-- Pipes, sockets, block devices, and character devices.
data OfDevices = MkOfDevices Paint Paint Paint Paint

-- Files with a set-user bit, with a set-group bit, programs, files with several names, and all
-- others.
data OfFiles = MkOfFiles Paint Paint Paint Paint Paint

-- Directories that others may write, with the sticky bit and without it, those with only that
-- bit, and all others.
data OfDirectories = MkOfDirectories Paint Paint Paint Paint

-- Whether links have the colour of their target, links, those that lead nowhere, and what is
-- missing.
data OfLinks = MkOfLinks Bool Paint Paint Paint

-- An ending as it was given, the same in small letters, and its colour.
data NameEnd = MkNameEnd Bytes Bytes Paint

-- The endings are held newest first.
data Colours = MkColours Frame OfDevices OfFiles OfDirectories OfLinks (List NameEnd)

fn is_colour (paint : Paint) : Bool =
  match paint {
    NoPaint ↦ False;
    MkPaint _ is_one ↦ is_one
  }

fn has_colour (how : How) (tells : Colours → Bool) : Bool =
  match colours_of how {
    None ↦ False;
    Some colours ↦ tells colours
  }

-- Whether a file has to be looked at for its colour. An ending needs only the name, and GNU
-- does not look for `mh` alone.
fn tells_files_apart (colours : Colours) : Bool =
  match colours {
    MkColours _ _ files _ _ _ ↦
      match files {
        MkOfFiles set_user set_group executable _ _ ↦
          bool_or (is_colour set_user) (bool_or (is_colour set_group) (is_colour executable))
      }
  }

fn tells_directories_apart (colours : Colours) : Bool =
  match colours {
    MkColours _ _ _ directories _ _ ↦
      match directories {
        MkOfDirectories sticky_open open sticky _ ↦
          bool_or (is_colour sticky_open) (bool_or (is_colour open) (is_colour sticky))
      }
  }

fn looks_behind_links (colours : Colours) : Bool =
  match colours {
    MkColours _ _ _ _ links _ ↦
      match links {
        MkOfLinks as_target _ orphan _ ↦ bool_or as_target (is_colour orphan)
      }
  }

fn colours_what_is_missing (colours : Colours) : Bool =
  match colours {
    MkColours _ _ _ _ links _ ↦
      match links {
        MkOfLinks _ _ _ missing ↦ is_colour missing
      }
  }
```

The colour of an entry:

```ken
fn entry_paint (how : How) (entry : Entry) : Paint =
  match colours_of how {
    None ↦ NoPaint;
    Some colours ↦
      match is_link (entry_kind entry) {
        False ↦
          paint_of
            colours
            (entry_name entry)
            (entry_kind entry)
            (entry_facts entry)
            (has_several_names entry);
        True ↦
          match entry_target entry {
            MkTarget _ behind ↦ link_paint colours entry behind
          }
      }
  }

fn link_paint (colours : Colours) (entry : Entry) (behind : Behind) : Paint =
  match colours {
    MkColours _ _ _ _ links _ ↦
      match links {
        MkOfLinks as_target link orphan _ ↦
          match behind {
            Leads facts ↦
              match as_target {
                True ↦
                  paint_of
                    colours
                    (entry_name entry)
                    (metadata_kind facts)
                    (Some FileMetadata facts)
                    (has_several_names entry);
                False ↦ link
              };
            NotFound ↦
              match bool_or as_target (is_colour orphan) {
                True ↦ orphan;
                False ↦ link
              };
            OutOfSight ↦
              match as_target {
                True ↦ NoPaint;
                False ↦ link
              }
          }
      }
  }

-- The colour of what stands after `->`.
fn target_paint (how : How) (entry : Entry) (target : Bytes) (behind : Behind) : Paint =
  match colours_of how {
    None ↦ NoPaint;
    Some colours ↦
      match behind {
        Leads facts ↦
          paint_of
            colours
            target
            (metadata_kind facts)
            (Some FileMetadata facts)
            (has_several_names entry);
        OutOfSight ↦ NoPaint;
        NotFound ↦
          match colours {
            MkColours _ _ _ _ links _ ↦
              match links {
                MkOfLinks _ _ orphan missing ↦
                  match is_colour missing {
                    True ↦ missing;
                    False ↦ orphan
                  }
              }
          }
      }
  }

-- `several` says whether the entry itself has several names. GNU uses that of a link for its
-- target too.
fn paint_of
      (colours : Colours)
      (name : Bytes)
      (kind : FileKind)
      (facts : Option FileMetadata)
      (several : Bool)
    : Paint =
  match colours {
    MkColours _ devices files directories links ends ↦
      match devices {
        MkOfDevices pipe socket block character ↦
          match kind {
            FileKind.KFile ↦ file_paint files ends name facts several;
            FileKind.KDirectory ↦ directory_paint directories facts;
            FileKind.KFifo ↦ pipe;
            FileKind.KSocket ↦ socket;
            FileKind.KBlockDevice ↦ block;
            FileKind.KCharDevice ↦ character;
            FileKind.KSymlink ↦ NoPaint;
            FileKind.KOther ↦ NoPaint
          }
      }
  }

fn directory_paint (directories : OfDirectories) (facts : Option FileMetadata) : Paint =
  match directories {
    MkOfDirectories sticky_open open sticky usual ↦
      match bits_of facts {
        None ↦ usual;
        Some bits ↦
          match bits {
            MkModeBits special _ _ others ↦
              let
                is_sticky : Bool = may_run special;
                is_open : Bool = may_write others
              in
                if_it_counts
                  (bool_and is_sticky is_open)
                  sticky_open
                  (if_it_counts is_open open (if_it_counts is_sticky sticky usual))
          }
      }
  }

fn if_it_counts (applies : Bool) (paint : Paint) (otherwise : Paint) : Paint =
  match bool_and applies (is_colour paint) {
    True ↦ paint;
    False ↦ otherwise
  }

fn may_write (triple : ModeTriple) : Bool =
  match triple {
    MkModeTriple _ write_too _ ↦ write_too
  }

fn may_read (triple : ModeTriple) : Bool =
  match triple {
    MkModeTriple read_too _ _ ↦ read_too
  }

-- An ending counts only for a file that has no colour from its mode or its names.
fn file_paint
      (files : OfFiles)
      (ends : List NameEnd)
      (name : Bytes)
      (facts : Option FileMetadata)
      (several : Bool)
    : Paint =
  match files {
    MkOfFiles _ _ _ _ usual ↦
      let special : Paint =
        special_paint files facts several
      in
        match special {
          MkPaint _ _ ↦ special;
          NoPaint ↦
            match ends {
              Nil ↦ usual;
              Cons _ _ ↦ end_paint usual ends ends name (in_small_letters name)
            }
        }
  }

fn special_paint (files : OfFiles) (facts : Option FileMetadata) (several : Bool) : Paint =
  match files {
    MkOfFiles set_user set_group executable linked_often _ ↦
      match bits_of facts {
        None ↦ NoPaint;
        Some bits ↦
          match bits {
            MkModeBits special _ _ _ ↦
              if_it_counts
                (may_read special)
                set_user
                (if_it_counts
                  (may_write special)
                  set_group
                  (if_it_counts
                    (is_program facts)
                    executable
                    (if_it_counts several linked_often NoPaint)))
          }
      }
  }

fn has_several_names (entry : Entry) : Bool =
  match links_of_file (entry_facts entry) {
    None ↦ False;
    Some links ↦ leq_int 2 links
  }
```

Of the endings that fit a name the newest counts, and small and capital letters
are the same. But if `LS_COLORS` has an ending in two spellings with two
colours, each fits only names with its own spelling.

```ken
fn end_paint
      (usual : Paint)
      (all : List NameEnd)
      (ends : List NameEnd)
      (name : Bytes)
      (small_name : Bytes)
    : Paint =
  match ends {
    Nil ↦ usual;
    Cons first rest ↦
      match first {
        MkNameEnd _ small paint ↦
          match ends_with small small_name {
            False ↦ end_paint usual all rest name small_name;
            True ↦
              match counts_for all False
                (filter NameEnd (is_same_ending small) all)
                first name {
                True ↦ paint;
                False ↦ end_paint usual all rest name small_name
              }
          }
      }
  }

-- Whether an ending counts for a name that it fits but for the size of the letters. `spellings`
-- has the same ending in every spelling, newest first. Each round takes the newest and goes on
-- with those that it does not replace. `strict` says that there are several colours.
fn counts_for
      (rounds : List NameEnd)
      (strict : Bool)
      (spellings : List NameEnd)
      (ending : NameEnd)
      (name : Bytes)
    : Bool =
  match rounds {
    Nil ↦ False;
    Cons _ fewer ↦
      match spellings {
        Nil ↦ False;
        Cons newest older ↦
          let others : List NameEnd =
            not_replaced newest older
          in
            match same_spelling newest ending {
              False ↦ counts_for fewer True others ending name;
              True ↦
                bool_or
                  (ends_with (spelling_of ending) name)
                  (bool_and (bool_not strict) (bool_not (is_there NameEnd others)))
            }
      }
  }

fn spelling_of (ending : NameEnd) : Bytes =
  match ending {
    MkNameEnd spelling _ _ ↦ spelling
  }

-- The older spellings that keep a colour of their own. The first other one with the same colour
-- ends it.
fn not_replaced (newest : NameEnd) (older : List NameEnd) : List NameEnd =
  match older {
    Nil ↦ Nil NameEnd;
    Cons first rest ↦
      match same_spelling newest first {
        True ↦ not_replaced newest rest;
        False ↦
          match same_colour newest first {
            True ↦ Nil NameEnd;
            False ↦ Cons NameEnd first (not_replaced newest rest)
          }
      }
  }

fn same_spelling (a : NameEnd) (b : NameEnd) : Bool =
  bytes_deceq_eq (spelling_of a) (spelling_of b)

fn same_colour (a : NameEnd) (b : NameEnd) : Bool =
  match a {
    MkNameEnd _ _ a_paint ↦
      match b {
        MkNameEnd _ _ b_paint ↦ bytes_deceq_eq (paint_text a_paint) (paint_text b_paint)
      }
  }

fn paint_text (paint : Paint) : Bytes =
  match paint {
    NoPaint ↦ b"";
    MkPaint text _ ↦ text
  }

fn is_same_ending (small : Bytes) (ending : NameEnd) : Bool =
  match ending {
    MkNameEnd _ other _ ↦ bytes_deceq_eq small other
  }

fn ends_with (end : Bytes) (whole : Bytes) : Bool =
  let start : Int =
    sub_int (bytes_length whole) (bytes_length end)
  in
    match leq_int 0 start {
      False ↦ False;
      True ↦
        match bytes_slice whole start (bytes_length end) {
          None ↦ False;
          Some found ↦ bytes_deceq_eq found end
        }
    }

fn in_small_letters (text : Bytes) : Bytes =
  list_to_bytes (map UInt8 UInt8 small_letter (bytes_to_list text))

fn small_letter (octet : UInt8) : UInt8 =
  let code : Int =
    uint8_to_int octet
  in
    match bool_and (leq_int 65 code) (leq_int code 90) {
      False ↦ octet;
      True ↦ int_to_uint8_raw (add_int code 32)
    }
```

The colour of `no` begins each item. Before a name with a colour of its own it
ends again.

```ken
fn normal_colour (how : How) : List Part =
  match colours_of how {
    None ↦ Nil Part;
    Some colours ↦
      match frame_of colours {
        MkFrame _ _ normal _ _ ↦
          match is_colour normal {
            False ↦ Nil Part;
            True ↦ just (Ink (paint_text normal))
          }
      }
  }

fn frame_of (colours : Colours) : Frame =
  match colours {
    MkColours frame _ _ _ _ _ ↦ frame
  }

-- A part in its colour. It begins in the column `from` and takes so many octets.
fn in_colour (how : How) (from : Int) (octets : Int) (paint : Paint) (part : Part) : List Part =
  match colours_of how {
    None ↦ just part;
    Some colours ↦
      match frame_of colours {
        MkFrame reset between normal clear _ ↦
          let after : List Part =
            Cons
              Part
              (Ink reset)
              (match goes_past_the_end (line_width how) from octets {
                False ↦ Nil Part;
                True ↦ just (Ink clear)
              })
          in
            match paint {
              MkPaint text _ ↦
                Cons
                  Part
                  (Ink
                    (match is_colour normal {
                      False ↦ text;
                      True ↦ bytes_concat between text
                    }))
                (Cons Part part
                after);
              NoPaint ↦
                match is_colour normal {
                  False ↦ just part;
                  True ↦ Cons Part part after
                }
            }
      }
  }

-- Whether its first and its last octet stand in different lines of the terminal.
fn goes_past_the_end (width : Int) (from : Int) (octets : Int) : Bool =
  match width {
    0 ↦ False;
    _ ↦ bool_not (eq_int (div_int from width) (div_int (sub_int (add_int from octets) 1) width))
  }
```

### Reading `LS_COLORS`

The value is a list of settings with a `:` between them. Each is a label of two
characters or `*` and the end of a name, and then `=` and a text. In the text
and the end of a name these stand for other octets:

| Written | Meaning |
|---|---|
| `\a \b \e \f \n \r \t \v` | the controls that C and terminals call so |
| `\_`, `\?` | a space, and the octet 127 |
| `\101`, `\x41` | the octet with that octal or hexadecimal number |
| `^A` | the control octet |
| `^?` | the octet 127 and a `?`, since GNU reads the `?` once more |
| `\` and anything else | that itself |

`read_settings` goes through the octets one by one. Its state says what has been
read since the last `:`. One more `:` at the end closes the last setting.

```ken
-- What a setting gives: a text to a label, or to an ending.
data Setting = ToLabel Bytes Bytes | ToEnding Bytes Bytes

-- What the text that is being read is for.
data Purpose = ForLabel Bytes | AnEnding | ForEnding Bytes

-- What began and is not complete: nothing, `\`, `^`, or a number with its base.
data Escaped = NothingOpen | AfterBackslash | AfterCaret | InNumber Int Int

-- The octets of a text are held newest first.
data Reader =
  BeforeLabel
  | InLabel UInt8
  | AfterLabel Bytes
  | InText Purpose (List UInt8) Escaped

-- What an octet does. `Breaks` has the label to complain about, if there is one.
data Step = Goes Reader | Sets Setting | Breaks (Option Bytes)

-- The settings, newest first, in front of those that are there already.
fn read_settings
      (reader : Reader) (settings : List Setting) (octets : List UInt8)
    : Result (Option Bytes) (List Setting) =
  match octets {
    Nil ↦
      match reader {
        BeforeLabel ↦ Ok (Option Bytes) (List Setting) settings;
        InLabel _ ↦ Err (Option Bytes) (List Setting) (None Bytes);
        AfterLabel _ ↦ Err (Option Bytes) (List Setting) (None Bytes);
        InText purpose _ _ ↦ Err (Option Bytes) (List Setting) (label_of purpose)
      };
    Cons first rest ↦
      match step_with reader first {
        Goes next ↦ read_settings next settings rest;
        Sets setting ↦ read_settings BeforeLabel (Cons Setting setting settings) rest;
        Breaks label ↦ Err (Option Bytes) (List Setting) label
      }
  }

fn label_of (purpose : Purpose) : Option Bytes =
  match purpose {
    ForLabel label ↦ Some Bytes label;
    AnEnding ↦ None Bytes;
    ForEnding _ ↦ None Bytes
  }

fn step_with (reader : Reader) (octet : UInt8) : Step =
  match reader {
    BeforeLabel ↦
      match octet {
        58 ↦ Goes BeforeLabel;
        42 ↦ Goes (InText AnEnding (Nil UInt8) NothingOpen);
        _ ↦ Goes (InLabel octet)
      };
    InLabel first ↦
      Goes (AfterLabel (list_to_bytes (Cons UInt8 first (Cons UInt8 octet (Nil UInt8)))));
    AfterLabel label ↦
      match octet {
        61 ↦
          match is_label label {
            True ↦ Goes (InText (ForLabel label) (Nil UInt8) NothingOpen);
            False ↦ Breaks (Some Bytes label)
          };
        _ ↦ Breaks (None Bytes)
      };
    InText purpose newest escaped ↦
      match escaped {
        NothingOpen ↦ step_in_text purpose newest octet;
        AfterBackslash ↦ after_escape purpose newest octet;
        AfterCaret ↦
          match octet {
            63 ↦ goes_on_with purpose (Cons UInt8 (127 : UInt8) newest) octet;
            _ ↦
              match control_named octet {
                None ↦ Breaks (label_of purpose);
                Some control ↦ goes_on_with purpose newest control
              }
          };
        InNumber base value ↦
          match digit base octet {
            Some next ↦
              Goes
                (InText
                  purpose
                  newest
                  (InNumber base (mod_int (add_int (mul_int value base) next) 256)));
            None ↦ step_in_text purpose (Cons UInt8 (int_to_uint8_raw value) newest) octet
          }
      }
  }

fn goes_on_with (purpose : Purpose) (newest : List UInt8) (octet : UInt8) : Step =
  Goes (InText purpose (Cons UInt8 octet newest) NothingOpen)

-- A `=` ends an ending. In a text it is like any other octet.
fn step_in_text (purpose : Purpose) (newest : List UInt8) (octet : UInt8) : Step =
  let text : Bytes =
    list_to_bytes (reverse UInt8 newest)
  in
    match octet {
      92 ↦ Goes (InText purpose newest AfterBackslash);
      94 ↦ Goes (InText purpose newest AfterCaret);
      58 ↦
        match purpose {
          ForLabel label ↦ Sets (ToLabel label text);
          ForEnding ending ↦ Sets (ToEnding ending text);
          AnEnding ↦ Breaks (None Bytes)
        };
      61 ↦
        match purpose {
          AnEnding ↦ Goes (InText (ForEnding text) (Nil UInt8) NothingOpen);
          ForLabel _ ↦ goes_on_with purpose newest octet;
          ForEnding _ ↦ goes_on_with purpose newest octet
        };
      _ ↦ goes_on_with purpose newest octet
    }

fn after_escape (purpose : Purpose) (newest : List UInt8) (octet : UInt8) : Step =
  match octet {
    120 ↦ Goes (InText purpose newest (InNumber 16 0));
    88 ↦ Goes (InText purpose newest (InNumber 16 0));
    _ ↦
      match digit 8 octet {
        Some value ↦ Goes (InText purpose newest (InNumber 8 value));
        None ↦ goes_on_with purpose newest (escape_named octet)
      }
  }

fn escape_named (letter : UInt8) : UInt8 =
  match letter {
    97 ↦ (7 : UInt8);
    98 ↦ (8 : UInt8);
    101 ↦ (27 : UInt8);
    102 ↦ (12 : UInt8);
    110 ↦ (10 : UInt8);
    114 ↦ (13 : UInt8);
    116 ↦ (9 : UInt8);
    118 ↦ (11 : UInt8);
    63 ↦ (127 : UInt8);
    95 ↦ (32 : UInt8);
    _ ↦ letter
  }

-- After a caret, from `@` to `~`.
fn control_named (letter : UInt8) : Option UInt8 =
  let code : Int =
    uint8_to_int letter
  in
    match bool_and (leq_int 64 code) (leq_int code 126) {
      True ↦ Some UInt8 (int_to_uint8_raw (mod_int code 32));
      False ↦ None UInt8
    }

fn is_label (label : Bytes) : Bool = is_there Bytes (filter Bytes (bytes_deceq_eq label) labels)

const labels : List Bytes =
  Cons Bytes b"lc"
  (Cons Bytes b"rc"
  (Cons Bytes b"ec"
  (Cons Bytes b"rs"
  (Cons Bytes b"no"
  (Cons Bytes b"fi"
  (Cons Bytes b"di"
  (Cons Bytes b"ln"
  (Cons Bytes b"pi"
  (Cons Bytes b"so"
  (Cons Bytes b"bd"
  (Cons Bytes b"cd"
  (Cons Bytes b"mi"
  (Cons Bytes b"or"
  (Cons Bytes b"ex"
  (Cons Bytes b"do"
  (Cons Bytes b"su"
  (Cons Bytes b"sg"
  (Cons Bytes b"st"
  (Cons Bytes b"ow"
  (Cons Bytes b"tw"
  (Cons Bytes b"ca"
  (Cons Bytes b"mh"
  (Cons Bytes b"cl"
  (Nil Bytes))))))))))))))))))))))))
```

From the settings come the colours. The usual ones are older than all that
`LS_COLORS` says.

```ken
-- The colours, if there are any, and the warnings about `LS_COLORS`.
data Colouring = MkColouring (Option Colours) (List Bytes)

fn colours_for (environment : Environment) (printing : Printing) : Colouring =
  match printing {
    MkPrinting _ _ _ _ coloured _ _ ↦
      match coloured {
        False ↦ MkColouring (None Colours) (Nil Bytes);
        True ↦
          let text : Bytes =
            value_or_nothing b"LS_COLORS" environment
          in
            match text {
              b"" ↦
                MkColouring
                  (match is_for_colours environment {
                    True ↦ Some Colours (colours_from usual_settings);
                    False ↦ None Colours
                  })
                  (Nil Bytes);
              _ ↦ colours_in text
            }
      }
  }

fn value_or_nothing (name : Bytes) (environment : Environment) : Bytes =
  or_empty (environment_value name environment)

fn colours_in (text : Bytes) : Colouring =
  match read_settings BeforeLabel usual_settings (bytes_to_list (bytes_concat text b":")) {
    Ok settings ↦ MkColouring (Some Colours (colours_from settings)) (Nil Bytes);
    Err wrong ↦
      let unusable : Bytes =
        b"unparsable value for LS_COLORS environment variable"
      in
        MkColouring
          (None Colours)
          (match wrong {
            None ↦ Cons Bytes unusable (Nil Bytes);
            Some label ↦
              Cons Bytes (bytes_concat b"unrecognized prefix: " (quote_operand_bytes label))
              (Cons Bytes unusable
              (Nil Bytes))
          })
  }

const usual_settings : List Setting =
  Cons Setting (ToLabel b"lc" b"\x1b[")
  (Cons Setting (ToLabel b"rc" b"m")
  (Cons Setting (ToLabel b"rs" b"0")
  (Cons Setting (ToLabel b"cl" b"\x1b[K")
  (Cons Setting (ToLabel b"di" b"01;34")
  (Cons Setting (ToLabel b"ln" b"01;36")
  (Cons Setting (ToLabel b"pi" b"33")
  (Cons Setting (ToLabel b"so" b"01;35")
  (Cons Setting (ToLabel b"bd" b"01;33")
  (Cons Setting (ToLabel b"cd" b"01;33")
  (Cons Setting (ToLabel b"ex" b"01;32")
  (Cons Setting (ToLabel b"su" b"37;41")
  (Cons Setting (ToLabel b"sg" b"30;43")
  (Cons Setting (ToLabel b"st" b"37;44")
  (Cons Setting (ToLabel b"ow" b"34;42")
  (Cons Setting (ToLabel b"tw" b"30;42")
  (Nil Setting))))))))))))))))

fn colours_from (settings : List Setting) : Colours =
  let
    left : Bytes = or_empty (text_for b"lc" settings);
    right : Bytes = or_empty (text_for b"rc" settings);
    paint : Bytes → Paint = λlabel. paint_with left right (text_for label settings)
  in
    MkColours
      (MkFrame
        (match text_for b"ec" settings {
          Some text ↦ text;
          None ↦ paint_text (paint b"rs")
        })
        (bytes_concat left right)
        (paint b"no")
        (or_empty (text_for b"cl" settings))
        (match bytes_deceq_eq (bytes_concat left right) b"\x1b[m" {
          True ↦ b"";
          False ↦ bytes_concat left right
        }))
      (MkOfDevices (paint b"pi") (paint b"so") (paint b"bd") (paint b"cd"))
      (MkOfFiles (paint b"su") (paint b"sg") (paint b"ex") (paint b"mh") (paint b"fi"))
      (MkOfDirectories (paint b"tw") (paint b"ow") (paint b"st") (paint b"di"))
      (MkOfLinks
        (bytes_deceq_eq (or_empty (text_for b"ln" settings)) b"target")
        (paint b"ln")
        (paint b"or")
        (paint b"mi"))
      (ends_in left right settings)

-- The newest text for a label.
fn text_for (label : Bytes) (settings : List Setting) : Option Bytes =
  match settings {
    Nil ↦ None Bytes;
    Cons first rest ↦
      match first {
        ToEnding _ _ ↦ text_for label rest;
        ToLabel known text ↦
          match bytes_deceq_eq known label {
            True ↦ Some Bytes text;
            False ↦ text_for label rest
          }
      }
  }

fn paint_with (left : Bytes) (right : Bytes) (number : Option Bytes) : Paint =
  match number {
    None ↦ NoPaint;
    Some text ↦
      MkPaint
        (bytes_concat left (bytes_concat text right))
        (match text {
          b"" ↦ False;
          b"0" ↦ False;
          b"00" ↦ False;
          _ ↦ True
        })
  }

fn ends_in (left : Bytes) (right : Bytes) (settings : List Setting) : List NameEnd =
  match settings {
    Nil ↦ Nil NameEnd;
    Cons first rest ↦
      match first {
        ToLabel _ _ ↦ ends_in left right rest;
        ToEnding ending text ↦
          Cons
            NameEnd
            (MkNameEnd
              ending
              (in_small_letters ending)
              (paint_with left right (Some Bytes text)))
            (ends_in left right rest)
      }
  }
```

These terminals are known to have colours. A name fits as a file name fits a
[pattern](#patterns), and a `.` at its beginning is like any other octet. The
list is the one that GNU's `dircolors --print-database` prints.

```ken
fn is_for_colours (environment : Environment) : Bool =
  match value_or_nothing b"COLORTERM" environment {
    b"" ↦
      any_fits_whole coloured_terminals (bytes_to_list (value_or_nothing b"TERM" environment));
    _ ↦ True
  }

fn any_fits_whole (patterns : List Bytes) (name : List UInt8) : Bool =
  match patterns {
    Nil ↦ False;
    Cons first rest ↦
      bool_or
        (first_answer (ends_that_fit (read_pattern (bytes_to_list first)) name))
        (any_fits_whole rest name)
  }

const coloured_terminals : List Bytes =
  Cons Bytes b"Eterm"
  (Cons Bytes b"ansi"
  (Cons Bytes b"*color*"
  (Cons Bytes b"con[0-9]*x[0-9]*"
  (Cons Bytes b"cons25"
  (Cons Bytes b"console"
  (Cons Bytes b"cygwin"
  (Cons Bytes b"*direct*"
  (Cons Bytes b"dtterm"
  (Cons Bytes b"gnome"
  (Cons Bytes b"hurd"
  (Cons Bytes b"jfbterm"
  (Cons Bytes b"konsole"
  (Cons Bytes b"kterm"
  (Cons Bytes b"linux"
  (Cons Bytes b"linux-c"
  (Cons Bytes b"mlterm"
  (Cons Bytes b"putty"
  (Cons Bytes b"rxvt*"
  (Cons Bytes b"screen*"
  (Cons Bytes b"st"
  (Cons Bytes b"terminator"
  (Cons Bytes b"tmux*"
  (Cons Bytes b"vt100"
  (Cons Bytes b"vt220"
  (Cons Bytes b"xterm*"
  (Nil Bytes))))))))))))))))))))))))))
```

## Hyperlinks

With `--hyperlink` a terminal that knows them takes one to the file. The name
stands between `ESC]8;;ADDRESS` and `ESC]8;;`, each ended by the octet 7. The
address is `file://`, the name of this machine, and the whole path of the entry
without links, `.` and `..`, in which each octet but letters, digits, `-`, `.`,
`_`, `~` and `/` is written as `%` and two digits. So the address of a link is
that of its target, and the target has the same.

`Capability.Filesystem.Path.Resolve` finds the path. A link that leaves the
working directory has no address, since the tool cannot see where it leads.

```ken
-- What an address begins with, and the path of the working directory.
data Addressing = NoAddresses | ToFiles Bytes Bytes

fn gives_addresses (how : How) : Bool =
  match addressing_of how {
    NoAddresses ↦ False;
    ToFiles _ _ ↦ True
  }

-- The settings with the machine and the working directory in them, if addresses are asked for.
proc with_addresses (directory : Bytes) (how : How) : HostIO APartial How visits [System] =
  match gives_addresses how {
    False ↦ host_pure APartial How how;
    True ↦
      host_bind
        APartial
        (Result IOError SystemNames)
        How
        (system_names APartial)
        (λanswer.
          host_pure
            APartial
            How
            (addressed
              (ToFiles
                (bytes_concat
                  b"file://"
                  (match answer {
                    Err _ ↦ b"";
                    Ok names ↦ names_node names
                  }))
                directory)
              how))
  }

fn addressed (addressing : Addressing) (how : How) : How =
  match how {
    MkHow headers choice links order columns how_written shown page operands warnings ↦
      match page {
        MkPage layout width tabs colours _ places ↦
          MkHow
            headers
            choice
            links
            order
            columns
            how_written
            shown
            (MkPage layout width tabs colours addressing places)
            operands
            warnings
      }
  }

proc with_address
      (cap : Cap APartial) (how : How) (entry : Entry)
    : HostIO APartial Entry
    visits [FS] =
  match addressing_of how {
    NoAddresses ↦ host_pure APartial Entry entry;
    ToFiles machine directory ↦
      host_bind
        APartial
        Answer
        Entry
        (resolve APartial (job_in APartial cap AnyMayMiss directory) Follow (entry_path entry))
        (λanswer.
          host_pure
            APartial
            Entry
            (match answer {
              Resolved names _ ↦
                entry_at
                  (bytes_concat
                    machine
                    (percent_encoded
                      (path_render (MkPath True (segments_of (reverse Name names))))))
                  entry;
              Fails _ ↦ entry;
              CannotTell ↦ entry
            }))
  }

fn entry_at (address : Bytes) (entry : Entry) : Entry =
  match entry {
    MkEntry name path kind facts target rank parent _ ↦
      MkEntry name path kind facts target rank parent (Some Bytes address)
  }

fn percent_encoded (path : Bytes) : Bytes =
  bytes_join (map UInt8 Bytes percent_octet (bytes_to_list path))

fn percent_octet (octet : UInt8) : Bytes =
  match stands_for_itself (uint8_to_int octet) {
    True ↦ list_to_bytes (Cons UInt8 octet (Nil UInt8));
    False ↦ list_to_bytes (Cons UInt8 (37 : UInt8) (byte_hex octet))
  }

fn stands_for_itself (code : Int) : Bool =
  in_ranges
    (Cons Range small_letters
    (Cons Range capitals
    (Cons Range digits
    (Cons Range (MkRange 45 47)
    (Cons Range (MkRange 95 95)
    (Cons Range (MkRange 126 126)
    (Nil Range)))))))
    code

-- The name as a link. If quotes line up in the listing, the link begins after the first quote
-- and ends before the last one.
fn linked (address : Option Bytes) (inside_quotes : Bool) (text : Bytes) : Bytes =
  match address {
    None ↦ text;
    Some there ↦
      let
        begin : Bytes = bytes_concat b"\x1b]8;;" (bytes_concat there b"\x07");
        end : Bytes = b"\x1b]8;;\x07";
        length_ : Int = bytes_length text
      in
        match inside_quotes {
          False ↦ bytes_concat begin (bytes_concat text end);
          True ↦
            bytes_join
              (Cons Bytes (slice_of text 0 1)
              (Cons Bytes begin
              (Cons Bytes (slice_of text 1 (sub_int length_ 2))
              (Cons Bytes end
              (Cons Bytes (slice_of text (sub_int length_ 1) 1)
              (Nil Bytes))))))
        }
  }

fn slice_of (text : Bytes) (from : Int) (count : Int) : Bytes =
  or_empty (bytes_slice text from count)
```

## What `-D` adds

`-D` is for a program that reads the listing, such as Emacs. It asks for the
long format and indents its lines by two spaces. These lines follow after the
last listing:

- `//DIRED//` and where each name begins and ends, counted in octets from the
  beginning of the output;
- `//SUBDIRED//` and the same for the names in headers;
- `//DIRED-OPTIONS//` and the style of quoting.

The first two are left out if there is no such name. The sequences of colours
are not counted, so with colours the numbers are too small. GNU does the same.

```ken
-- The octets so far, and the places of names and of names in headers, the last one first.
data Places = MkPlaces Int (List Int) (List Int)

fn indentation (how : How) : Bytes =
  match has_places how {
    True ↦ b"  ";
    False ↦ b""
  }

fn places_after (places : Places) (parts : List Part) : Places =
  match parts {
    Nil ↦ places;
    Cons first rest ↦
      places_after
        (match places {
          MkPlaces so_far names headers ↦
            let after : Int =
              add_int so_far (bytes_length (part_text first))
            in
              match first {
                Plain _ ↦ MkPlaces after names headers;
                Ink _ ↦ places;
                NameHere _ ↦ MkPlaces after (Cons Int after (Cons Int so_far names)) headers;
                HeaderHere _ ↦ MkPlaces after names (Cons Int after (Cons Int so_far headers))
              }
        })
        rest
  }

fn last_lines (how : How) (places : Places) : Bytes =
  match places {
    MkPlaces _ names headers ↦
      bytes_join
        (Cons Bytes (line_of_places b"//DIRED//" names)
        (Cons Bytes (line_of_places b"//SUBDIRED//" headers)
        (Cons Bytes b"//DIRED-OPTIONS// --quoting-style="
        (Cons Bytes (name_of_style (style_of how))
        (Cons Bytes b"\n"
        (Nil Bytes))))))
  }

fn line_of_places (title : Bytes) (newest : List Int) : Bytes =
  match newest {
    Nil ↦ b"";
    Cons _ _ ↦
      bytes_join
        (Cons
          Bytes
          title
          (list_append
            Bytes
            (map Int Bytes after_a_space (reverse Int newest))
            (Cons Bytes b"\n" (Nil Bytes))))
  }

fn after_a_space (number : Int) : Bytes = bytes_concat b" " (decimal number)

fn style_of (how : How) : Quoting =
  match look_of how {
    MkLook _ quoting _ _ ↦ quoting
  }

fn name_of_style (style : Quoting) : Bytes =
  match style {
    Literal ↦ b"literal";
    Shell ↦ b"shell";
    ShellAlways ↦ b"shell-always";
    ShellEscape ↦ b"shell-escape";
    ShellEscapeAlways ↦ b"shell-escape-always";
    CStyle ↦ b"c";
    CLocale ↦ b"clocale";
    CIfNeeded ↦ b"c-maybe";
    Escape ↦ b"escape";
    LocaleStyle ↦ b"locale"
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
whether a directory was printed, the names of the owners, and what printing has
to remember. GNU takes a colour back before it uses the first one, and so does
the tool.

```ken
data Weight = MkWeight Int

const minor : Weight = MkWeight 1

const serious : Weight = MkWeight 2

data Run = MkRun Int LostOutput Bool Known Track

-- The sequence that stands before the first colour, until there was one, and the places for -D.
data Track = MkTrack (Option Bytes) (Option Places)

const fresh_run : Run = MkRun 0 NoneLost False no_names (MkTrack (None Bytes) (None Places))

fn first_run (page : Page) : Run =
  match page {
    MkPage _ _ _ colours _ places ↦
      MkRun
        0
        NoneLost
        False
        no_names
        (MkTrack
          (match colours {
            None ↦ None Bytes;
            Some known ↦
              match frame_of known {
                MkFrame reset _ _ _ _ ↦ Some Bytes reset
              }
          })
          (match places {
            True ↦ Some Places (MkPlaces 0 (Nil Int) (Nil Int));
            False ↦ None Places
          }))
  }

fn known_names (run : Run) : Known =
  match run {
    MkRun _ _ _ known _ ↦ known
  }

fn with_names (run : Run) (known : Known) : Run =
  match run {
    MkRun worst lost printed _ track ↦ MkRun worst lost printed known track
  }

proc put (text : Bytes) (run : Run) : HostIO APartial Run visits [Console] =
  put_parts (just (Plain text)) run

-- One write to standard output. The run goes on if it fails.
proc put_parts (parts : List Part) (run : Run) : HostIO APartial Run visits [Console] =
  match run {
    MkRun worst lost printed known track ↦
      match track {
        MkTrack reset places ↦
          let
            inked : Option (List Part) = first_ink reset parts;
            ready : List Part =
              match inked {
                None ↦ parts;
                Some more ↦ more
              };
            next_track : Track =
              MkTrack
                (match inked {
                  None ↦ reset;
                  Some _ ↦ None Bytes
                })
                (match places {
                  None ↦ places;
                  Some so_far ↦ Some Places (places_after so_far parts)
                });
            text : Bytes = bytes_join (map Part Bytes part_text ready)
          in
            match text {
              b"" ↦ host_pure APartial Run run;
              _ ↦
                host_bind
                  APartial
                  (Result IOError Unit)
                  Run
                  (host_console
                    APartial
                    (Result IOError Unit)
                    (write ConsoleStream.Stdout text))
                  (λwritten.
                    host_pure
                      APartial
                      Run
                      (MkRun worst (after_write written lost) printed known next_track))
            }
      }
  }

-- The parts with this sequence before the first colour, if there is one.
fn first_ink (reset : Option Bytes) (parts : List Part) : Option (List Part) =
  match reset {
    None ↦ None (List Part);
    Some text ↦ after_reset text parts
  }

fn after_reset (reset : Bytes) (parts : List Part) : Option (List Part) =
  match parts {
    Nil ↦ None (List Part);
    Cons first rest ↦
      match is_ink first {
        True ↦ Some (List Part) (Cons Part (Ink reset) parts);
        False ↦
          match after_reset reset rest {
            None ↦ None (List Part);
            Some more ↦ Some (List Part) (Cons Part first more)
          }
      }
  }

fn is_ink (part : Part) : Bool =
  match part {
    Ink _ ↦ True;
    Plain _ ↦ False;
    NameHere _ ↦ False;
    HeaderHere _ ↦ False
  }

-- The header has a blank line before it if a directory was printed already.
proc put_header
      (how : How) (directory : Entry) (run : Run)
    : HostIO APartial Run
    visits [Console] =
  match run {
    MkRun worst lost printed known track ↦
      put_parts
        (match has_headers how {
          False ↦ Nil Part;
          True ↦
            Cons
              Part
              (Plain
                (bytes_concat
                  (match printed {
                    True ↦ b"\n";
                    False ↦ b""
                  })
                  (indentation how)))
            (Cons
              Part
              (HeaderHere
                (linked
                  (entry_address directory)
                  False
                  (text_octets (written how True (entry_path directory)))))
            (just (Plain b":\n")))
        })
        (MkRun worst lost True known track)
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
          MkRun worst lost printed known track ↦
            match weight {
              MkWeight code ↦ MkRun (larger worst code) (after_message lost) printed known track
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

-- What comes after the last listing, and the exit code.
proc finish (how : How) (run : Run) : HostIO APartial ExitCode visits [Console] =
  match run {
    MkRun _ _ _ _ track ↦
      match track {
        MkTrack reset places ↦
          host_bind
            APartial
            Run
            ExitCode
            (put
              (bytes_concat
                (match reset {
                  Some _ ↦ b"";
                  None ↦ last_sequence how
                })
                (match places {
                  None ↦ b"";
                  Some all ↦ last_lines how all
                }))
              run)
            (λlater. close later)
      }
  }

-- After a colour was used. It is empty unless `lc` or `rc` is not the usual one.
fn last_sequence (how : How) : Bytes =
  match colours_of how {
    None ↦ b"";
    Some colours ↦
      match frame_of colours {
        MkFrame _ _ _ _ last ↦ last
      }
  }

proc close (run : Run) : HostIO APartial ExitCode visits [Console] =
  match run {
    MkRun worst lost _ _ _ ↦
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
    OwnText text ↦ host_bind APartial Run ExitCode (put text fresh_run) (λlater. close later)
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

- **The width of a terminal.** Without `-w` GNU asks the terminal first, and
  `COLUMNS` counts only if the terminal does not know its width. The host cannot
  ask, so for the tool `COLUMNS` counts, and otherwise 80. A shell knows the
  width as `COLUMNS` but does not pass it on. `COLUMNS=$COLUMNS` before the
  command does.
- **`ca` in `LS_COLORS`** colours nothing. GNU asks for the capabilities of each
  file then. What it prints for a file that has some was not measured.
- **`-Z`** prints a `?` for each entry, as GNU does on a system without security
  contexts. What GNU prints on one with contexts was not measured.
- **`--hyperlink` of a link that leaves the working directory.** Such a name has
  no hyperlink, and neither has the text after its `->`. GNU follows the link.
- **`--hyperlink` of a link into itself,** such as `e -> e/x`. GNU does not come
  to an end. The tool prints the name without a hyperlink.
- **Only paths under the working directory.** The capability is scoped to the
  working directory, so an absolute path or a path through `..` is refused, and
  the tool prints `ls: cannot access NAME: Capability denied` and exits 2, where
  GNU lists it.
- **Links that leave the working directory.** An operand that is such a link is
  refused the same way when it is to be followed. With `-L` an entry that is one
  is reported and has `?` in the long format. With `-F` and `-l` its target has
  no mark. In colour such a link is like any other link, also if it leads
  nowhere, and its target has no colour. With `ln=target` neither has one.
- **`..` of the working directory.** It lies outside the capability. With `-la`
  its line is `d????????? ? ? ? ?            ? ..`, and its blocks are not in
  the total. There is no message, and the exit code is 0. In an order by time or
  size it stands where a file of 1970 with no octets would. Its colour is that
  of a directory with a usual mode.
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
  whole. Under `ken run` with an optimized compiler, a directory of 1,100 files
  takes 8 s of processor time with one name on a line, 9 s in columns and 19 s
  with `-l`.
- **Both sides of `bool_and` are evaluated.** The test whether an ending counts
  first stood beside the test whether it fits. With the 137 endings of
  `dircolors` those 1,100 files took more than five minutes in colour. With one
  `match` inside the other they take 22 s.
- **A day of the calendar takes long, a time of day does not.** The first
  version asked for the date of each file and took 80 ms for each. Now each day
  is reckoned once, and `Data.Time.CivilDate` passes over whole years instead of
  counting days.
- **There is no native program.** The version of this page without options was
  built by `ken native-build`. This one is refused after two to three minutes:

  ```text
  error[E0079]: ken native-build: unsupported checked-core expression lowering for
  decl:native-program::main [host_computation_as_data]: the function passed at
  checked path [1, 1, 0, 1, 0, 3, 1, 1, 1, 0, 1, 0, 1, 0, 1, 0, 18, 18, 18, 17, 1,
  0, 11, 2] performs a HostIO computation, but the callee keeps its answer as data;
  native code cannot keep the computation as data
  ```

  The function is no procedure. It is one of those given to `map` that quote
  octets, and quoting divides. Before there were columns, the page was tried
  with plain recursion in place of `map`. The next refusal was in
  `Data.Time.TimeFormat`, for a computed number that is passed on, and the one
  behind it in `Data.Text.PercentTemplate`, whose `span` takes a function:
  `ClosureArgument: the argument at parameter 0 is not a static lexical
  closure`.
- **Records are not used here.** They would suit the settings of this page, but
  a program with a record is refused by `ken native-build`, with `pair body has
  no package-owned expected record/Sigma type`.
- **What other tools could share.** The patterns of `--ignore` are those of `du
  --exclude`, the units of `--block-size` those of `du` and `df`, and the styles
  of quoting those of `stat`. None of these tools has them yet, so they stand
  here.
