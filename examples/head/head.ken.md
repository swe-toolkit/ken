# `head`: write the first part of files

`head [OPTION]... [FILE]...` writes the first 10 lines of each FILE, as GNU
`head` 9.7 does with `LC_ALL=C`. With more than one FILE, a header with its name
comes before each. With no FILE, or where FILE is `-`, it reads standard input.
FILE is any path:

```sh
ken run examples/head/head.ken.md -- [OPTION]... [FILE]...
```

| Option | Effect |
|---|---|
| `-n N`, `--lines=N` | write the first N lines; with `-N`, all but the last N |
| `-c N`, `--bytes=N` | write the first N octets; with `-N`, all but the last N |
| `-q`, `--quiet`, `--silent` | write no headers |
| `-v`, `--verbose` | write a header also for one FILE |
| `-z`, `--zero-terminated` | lines end in NUL instead of LF |
| `--help`, `--version` | print this tool's text and exit |

A line keeps its end, and text after the last end is a line too. N can be of any
size. What is written [does not depend on how the input arrives in
pieces](#where-the-reads-split-does-not-show), and that is proved here.

## Contents

1. [The entry point](#the-entry-point)
2. [Options and operands](#options-and-operands)
3. [The old form](#the-old-form)
4. [Numbers](#numbers)
5. [What to write](#what-to-write)
6. [Where the reads split does not show](#where-the-reads-split-does-not-show)
7. [The operands in turn](#the-operands-in-turn)
8. [Reading](#reading)
9. [Output and messages](#output-and-messages)
10. [Exit codes](#exit-codes)
11. [Divergences from GNU](#divergences-from-gnu)
12. [Time and memory](#time-and-memory)
13. [Authoring findings](#authoring-findings)

## The entry point

The program declares `program capabilities FS ReadOnly "/" FollowWithinScope`:
it can read any file that its user can read and cannot write one, and it follows
every symbolic link. `RootExecution Allow` lets root run it. If
`POSIXLY_CORRECT` is in the environment, even empty, the first operand ends the
options.

```ken
program capabilities FS ReadOnly "/" FollowWithinScope, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.Process.Options
  (Chosen,
    ChosenOperand,
    ChosenOption,
    Described,
    Ending,
    MkDescribed,
    OwnText,
    Refusal,
    ValueMustFollow,
    Valueless,
    first_operand_ends,
    letter,
    letter_and_name,
    misuse,
    only_name,
    options_help,
    read_described)

import Capability.Process.Report
  (MkPieceRule,
    PieceRule,
    Report,
    RunEnds,
    Sent,
    StillOpen,
    complain,
    finish,
    finish_early,
    no_report,
    put_piece)

import Capability.System.ErrorText (resource_error_text)

import Capability.System.IO (Again, Done, InputChunk, InputEnd, InputOctets, Turn)

import Capability.System.Operand
  (Fed,
    FedToEnd,
    FedToFailure,
    FedUntil,
    NamedFile,
    NoFile,
    OperandAnswer,
    OperandRead,
    OperandUnclosed,
    OperandUnopened,
    StandardInput,
    feed,
    operand_kind,
    piece_length,
    withOperand)

import Core.Classes.LawfulClasses (bool_or)

import Core.Logic.Transport (cong)

import Data.Binary.BytesJoin (around, bytes_join, one_octet)

import Data.Collections.Derived (list_append, map, reverse)

import Data.Collections.List (list_concat, reverse_onto)

import Data.Collections.StepThrough
  (MkStepped, Stepped, pass_pieces, pieces_do_not_show, stepped_written)

import Data.Text.CountText (MkCounted, leading_digits, size_units, whole_size)

import Data.Text.OperandQuote (quote_operand_bytes)

import Data.Text.ShellEscape (shell_escape_always_bytes)

proc main
      (input : ProcessInput) (caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput argv env _ ↦
          match read_arguments (first_operand_ends env) argv {
            Err ending ↦ finish_early ReadOnly b"head" ending;
            Ok settings ↦ head_settled cap settings
          }
      }
  }
```

## Options and operands

Options may come before, between or after the operands, until `--`. A lone `-`
and an empty argument are operands. Letters may share a cluster, and `-n` and
`-c` take the rest of theirs as the value, or else the next argument, so `-qn2`
is `-q -n 2`. A long name may be shortened, so `--li` is `--lines`. The arguments
are read in order. The first `--help`, `--version` or refused option ends the
reading, before any file is opened.

The last of `-n` and `-c` counts, and so does the last of `-q` and `-v`.

`Capability.Process.Options` does this, and makes the text of `--help` from the
options that are described here. They stand in the order in which GNU lists the
names if a start fits several. Two kinds are not in the help:

- GNU takes `---presume-input-pipe`, which its own help does not name. It changes
  nothing that can be seen, so it is taken and ignored here.
- A digit among the letters is refused with a message of its own, since it is only
  good in [the old form](#the-old-form).

```ken
-- What N counts.
data Counted = Lines | Octets

-- How much to write: the first so many, or all but the last so many.
data Amount = Leading Int | AllButLast Int

data Headers = IfSeveral | Never | Always

-- What N counts, how much to write, the headers, the octet that ends a line, and
-- the operands, newest first.
data Settings = MkSettings Counted Amount Headers UInt8 (List Bytes)

const no_settings : Settings = MkSettings Lines (Leading 10) IfSeveral 10 (Nil Bytes)

-- The tool's own name for each option.
data Meaning =
  Counts Counted
  | Heads Headers
  | EndsWithNul
  | Ignored
  | Misplaced UInt8
  | PrintsHelp
  | PrintsVersion

const options : List (Described Meaning) =
  list_append
    (Described Meaning)
    amount_options
    (Cons
      (Described Meaning)
      (only_name Meaning b"---presume-input-pipe" Valueless b"ignored" Ignored)
      (list_append (Described Meaning) other_options digit_options))

const amount_options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'c'
      Proved
      b"--bytes"
      (ValueMustFollow b"[-]N")
      b"write the first N bytes; with -, all but the last N"
      (Counts Octets))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'n'
      Proved
      b"--lines"
      (ValueMustFollow b"[-]N")
      b"write the first N lines; with -, all but the last N"
      (Counts Lines))
  (Nil (Described Meaning)))

const other_options : List (Described Meaning) =
  Cons
    (Described Meaning)
    (MkDescribed
      Meaning
      (Cons UInt8 (letter 'q' Proved) (Nil UInt8))
      (Cons Bytes b"--quiet" (Cons Bytes b"--silent" (Nil Bytes)))
      Valueless
      (Cons Bytes b"write no headers" (Nil Bytes))
      (Heads Never))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'v'
      Proved
      b"--verbose"
      Valueless
      b"always write headers"
      (Heads Always))
  (Cons
    (Described Meaning)
    (letter_and_name
      Meaning
      'z'
      Proved
      b"--zero-terminated"
      Valueless
      b"lines end in NUL, not in a newline"
      EndsWithNul)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--help" Valueless b"print this text" PrintsHelp)
  (Cons
    (Described Meaning)
    (only_name Meaning b"--version" Valueless b"print the tool's name" PrintsVersion)
  (Nil (Described Meaning))))))

const digit_options : List (Described Meaning) =
  map UInt8 (Described Meaning) digit_option (bytes_to_list b"0123456789")

fn digit_option (digit : UInt8) : Described Meaning =
  MkDescribed
    Meaning
    (Cons UInt8 digit (Nil UInt8))
    (Nil Bytes)
    Valueless
    (Nil Bytes)
    (Misplaced digit)

const help_text : Bytes =
  bytes_join
    (Cons Bytes b"usage: head [OPTION]... [FILE]...\n"
    (Cons
      Bytes
      b"Write the first 10 lines of each FILE, or of standard input for - or no FILE.\n"
    (Cons Bytes b"With more than one FILE, a header with its name comes before each.\n"
    (Cons Bytes b"\n"
    (Cons
      Bytes
      (options_help Meaning (list_append (Described Meaning) amount_options other_options))
    (Cons Bytes b"\n"
    (Cons
      Bytes
      b"N may end in b (512), K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n"
    (Nil Bytes))))))))

fn read_options (posix : Bool) (seen : Settings) (argv : List Bytes) : Result Ending Settings =
  read_described Meaning Settings b"head" options posix after_argument seen argv

fn after_argument (seen : Settings) (chosen : Chosen Meaning) : Result Ending Settings =
  match chosen {
    ChosenOperand operand ↦ Ok Ending Settings (with_operand seen operand);
    ChosenOption meaning value ↦
      match meaning {
        Counts counted ↦
          match value {
            Some text ↦ with_amount counted seen text;
            -- Not reached: `-n` and `-c` come with a value, by their rule.
            None ↦ Ok Ending Settings seen
          };
        Heads headers ↦ Ok Ending Settings (with_headers headers seen);
        EndsWithNul ↦ Ok Ending Settings (with_nul seen);
        Ignored ↦ Ok Ending Settings seen;
        Misplaced digit ↦ Err Ending Settings (bad_trailing digit);
        PrintsHelp ↦ Err Ending Settings (OwnText help_text);
        PrintsVersion ↦ Err Ending Settings (OwnText b"head (Ken examples)\n")
      }
  }

fn with_amount (counted : Counted) (seen : Settings) (value : Bytes) : Result Ending Settings =
  match seen {
    MkSettings _ _ headers end operands ↦
      match parse_amount value {
        GoodAmount amount ↦ Ok Ending Settings (MkSettings counted amount headers end operands);
        NoAmount shown ↦
          Err
            Ending
            Settings
            (Refusal
              (bytes_concat
                (match counted {
                  Lines ↦ b"invalid number of lines: ";
                  Octets ↦ b"invalid number of bytes: "
                })
                (quote_operand_bytes shown)))
      }
  }

fn with_headers (headers : Headers) (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount _ end operands ↦ MkSettings counted amount headers end operands
  }

fn with_nul (seen : Settings) : Settings =
  match seen {
    MkSettings counted amount headers _ operands ↦ MkSettings counted amount headers 0 operands
  }

fn with_operand (seen : Settings) (operand : Bytes) : Settings =
  match seen {
    MkSettings counted amount headers end operands ↦
      MkSettings counted amount headers end (Cons Bytes operand operands)
  }

fn bad_trailing (letter : UInt8) : Ending =
  misuse b"head" (bytes_concat b"invalid trailing option -- " (one_octet letter))
```

## The old form

If the first argument is a `-` and a digit, it is the old form: a number and then
letters. `l` counts lines and `c` octets. `b`, `k` and `m` count octets in units
of 512, 1024 and 1048576. An `l` after one of them keeps the unit, and a `c` does
not, so `-1kl` is 1024 lines and `-1kc` one octet. `q`, `v` and `z` are the
options of that name. A digit anywhere else in the options is refused.

```ken
fn read_arguments (posix : Bool) (argv : List Bytes) : Result Ending Settings =
  match argv {
    Nil ↦ Ok Ending Settings no_settings;
    Cons first rest ↦
      match leading_digits (after_dash first) {
        None ↦ read_options posix no_settings argv;
        Some found ↦
          match found {
            MkCounted number letters ↦
              match old_letters number 1 no_settings letters {
                Err ending ↦ Err Ending Settings ending;
                Ok settings ↦ read_options posix settings rest
              }
          }
      }
  }

-- Nothing if the argument does not begin with a `-`.
fn after_dash (argument : Bytes) : List UInt8 =
  match bytes_to_list argument {
    Nil ↦ Nil UInt8;
    Cons dash rest ↦
      match dash {
        45 ↦ rest;
        _ ↦ Nil UInt8
      }
  }

fn old_letters
      (number : Int) (scale : Int) (seen : Settings) (letters : List UInt8)
    : Result Ending Settings =
  match letters {
    Nil ↦ Ok Ending Settings (with_leading (mul_int number scale) seen);
    Cons letter more ↦
      match letter {
        98 ↦ old_letters number 512 (counting Octets seen) more;
        99 ↦ old_letters number 1 (counting Octets seen) more;
        107 ↦ old_letters number 1024 (counting Octets seen) more;
        108 ↦ old_letters number scale (counting Lines seen) more;
        109 ↦ old_letters number 1048576 (counting Octets seen) more;
        113 ↦ old_letters number scale (with_headers Never seen) more;
        118 ↦ old_letters number scale (with_headers Always seen) more;
        122 ↦ old_letters number scale (with_nul seen) more;
        _ ↦ Err Ending Settings (bad_trailing letter)
      }
  }

fn counting (counted : Counted) (seen : Settings) : Settings =
  match seen {
    MkSettings _ amount headers end operands ↦ MkSettings counted amount headers end operands
  }

fn with_leading (number : Int) (seen : Settings) : Settings =
  match seen {
    MkSettings counted _ headers end operands ↦
      MkSettings counted (Leading number) headers end operands
  }
```

## Numbers

N is decimal digits, after a `-` for all but the last N. As in GNU, blanks and
one `+` may come before the digits. N may end in a unit, and a unit with nothing
before it means one of it: `b` is 512, a letter is a power of 1024, also written
with `iB`, and a letter with `B` or `D` is a power of 1000. `K` and `M` may be
small.

[`Data.Text.CountText`](../../catalog/packages/Data/Text/CountText.ken.md)
reads the number and its unit. Numbers are `Int`, which has no largest value.

```ken
-- A number, or what the message for a bad one shows: the text without its `-`.
data ParsedAmount = GoodAmount Amount | NoAmount Bytes

fn parse_amount (text : Bytes) : ParsedAmount =
  match bytes_to_list text {
    Nil ↦ amount_of (λnumber. Leading number) text;
    Cons first rest ↦
      match first {
        45 ↦ amount_of (λnumber. AllButLast number) (list_to_bytes rest);
        _ ↦ amount_of (λnumber. Leading number) text
      }
  }

fn amount_of (make : Int → Amount) (text : Bytes) : ParsedAmount =
  match whole_size size_units text {
    None ↦ NoAmount text;
    Some number ↦ GoodAmount (make number)
  }
```

## What to write

The input is a row of *items*. Under `-n` an item is a line, and under `-c` it is
one octet, so both options are one function. `pass` takes a piece of the input
and what is still owed. It gives the octets to write now and what is owed after
them.

- **The first N.** Each octet is written as it comes. The end of an item lowers
  the number that is owed. At 0 nothing is owed, and the reading stops.
- **All but the last N.** An octet that starts a new item shows that the oldest
  of N whole items before it is not among the last N, so that one is written. The
  others are held. At the end of the input the held items are the last ones, and
  they are dropped.

GNU does not read at all for all but the last N from N = 2^64 - 1 on, whatever N
counts. No input has more items than that, so nothing is owed, and
`all_but_items` says so. It shows only where a read would fail: `head -n -16E d`
of a directory `d` prints nothing and exits 0, and `head -n -15E d` reports `Is a
directory`. The first N are read however large N is.

So the tool holds at most N whole items and one that has not ended, and never the
whole input unless N asks for that. The number itself is only compared and
lowered by 1, so a large one costs no more than a small one.

```ken
-- An item is one octet, or a text through the next octet of this value.
data Item = EachOctet | Through UInt8

-- What is owed. AllBut has N, the whole items that are held, and the item that has
-- not ended, its last octet first.
data Owed = Nothing | Everything | First Int | AllBut Int Queue (List UInt8)

-- How many items there are, the older of them oldest first, and the newer ones
-- newest first.
data Queue = MkQueue Int (List (List UInt8)) (List (List UInt8))

const Passed : Type = Stepped Owed UInt8

fn pass (item : Item) (owed : Owed) (text : List UInt8) : Passed =
  match text {
    Nil ↦ passed_to owed (Nil UInt8);
    Cons octet rest ↦ pass_on item (pass_octet item owed octet) rest
  }

-- What follows the octets that are already passed.
fn pass_on (item : Item) (passed : Passed) (rest : List UInt8) : Passed =
  match passed {
    MkStepped owed written ↦
      match written {
        Nil ↦ pass item owed rest;
        Cons _ _ ↦ after written (pass item owed rest)
      }
  }

fn after (written : List UInt8) (passed : Passed) : Passed =
  match passed {
    MkStepped owed more ↦ passed_to owed (list_append UInt8 written more)
  }

fn passed_to (owed : Owed) (written : List UInt8) : Passed = MkStepped Owed UInt8 owed written

fn pass_octet (item : Item) (owed : Owed) (octet : UInt8) : Passed =
  match owed {
    Nothing ↦ passed_to Nothing (Nil UInt8);
    Everything ↦ passed_to Everything (Cons UInt8 octet (Nil UInt8));
    First count ↦
      passed_to
        (match ends_item item octet {
          True ↦ first_items (sub_int count 1);
          False ↦ owed
        })
        (Cons UInt8 octet (Nil UInt8));
    AllBut count queue current ↦
      match current {
        Cons _ _ ↦
          passed_to (hold (ends_item item octet) octet count queue current) (Nil UInt8);
        Nil ↦
          match without_oldest count queue {
            MkFreed oldest others ↦
              passed_to (hold (ends_item item octet) octet count others (Nil UInt8)) oldest
          }
      }
  }

fn ends_item (item : Item) (octet : UInt8) : Bool =
  match item {
    EachOctet ↦ True;
    Through end ↦ eq_int (uint8_to_int octet) (uint8_to_int end)
  }

fn first_items (count : Int) : Owed =
  match leq_int count 0 {
    True ↦ Nothing;
    False ↦ First count
  }

fn all_but_items (count : Int) : Owed =
  match leq_int count 0 {
    True ↦ Everything;
    False ↦
      match leq_int unreachable count {
        True ↦ Nothing;
        False ↦ AllBut count (MkQueue 0 (Nil (List UInt8)) (Nil (List UInt8))) (Nil UInt8)
      }
  }

-- 2^64 - 1. No input has more items.
const unreachable : Int = 18446744073709551615

-- The octet joins the current item, and the item the queue if it ends here.
fn hold
      (ends : Bool) (octet : UInt8) (count : Int) (queue : Queue) (current : List UInt8)
    : Owed =
  match ends {
    False ↦ AllBut count queue (Cons UInt8 octet current);
    True ↦
      match queue {
        MkQueue whole older newer ↦
          AllBut
            count
            (MkQueue
              (add_int whole 1)
              older
              (Cons
                (List UInt8)
                (reverse_onto UInt8 current (Cons UInt8 octet (Nil UInt8)))
                newer))
            (Nil UInt8)
      }
  }

-- The oldest item of a queue that has N, and the others. Of a shorter queue
-- nothing is taken.
data Freed = MkFreed (List UInt8) Queue

fn without_oldest (count : Int) (queue : Queue) : Freed =
  match queue {
    MkQueue whole older newer ↦
      match leq_int count whole {
        False ↦ MkFreed (Nil UInt8) queue;
        True ↦
          match older {
            Cons oldest later ↦ MkFreed oldest (MkQueue (sub_int whole 1) later newer);
            Nil ↦
              match reverse (List UInt8) newer {
                Nil ↦ MkFreed (Nil UInt8) queue;
                Cons oldest later ↦
                  MkFreed oldest (MkQueue (sub_int whole 1) later (Nil (List UInt8)))
              }
          }
      }
  }
```

## Where the reads split does not show

`reads_do_not_show` is about any number of reads. Writing piece by piece, with
what is owed handed from one to the next, gives the octets that one pass over
the whole input gives. So two ways to split the same input write the same. It
holds for whatever is owed, so for each of the four forms: `first_items` and
`all_but_items` of any N, for lines and for octets.

The proof is one use of `pieces_do_not_show` from
`Data.Collections.StepThrough`. It asks that `pass` leaves the owed part as it
is at the end of a text, and that it goes on behind each octet as `pass_onward`
says. Both hold by computation.

```ken
-- What the pieces give in turn.
fn written_by_chunks (item : Item) (owed : Owed) (chunks : List (List UInt8)) : List UInt8 =
  stepped_written Owed UInt8 (pass_pieces Owed UInt8 UInt8 (pass item) owed chunks)

theorem reads_do_not_show
      (item : Item) (chunks : List (List UInt8)) (owed : Owed)
    : Equal
        (List UInt8)
        (written_by_chunks item owed chunks)
        (stepped_written Owed UInt8 (pass item owed (list_concat UInt8 chunks))) =
  cong
    Passed
    (List UInt8)
    (pass_pieces Owed UInt8 UInt8 (pass item) owed chunks)
    (pass item owed (list_concat UInt8 chunks))
    (stepped_written Owed UInt8)
    (pieces_do_not_show
      Owed
      UInt8
      UInt8
      (pass item)
      (pass_octet item)
      (λ_. Refl)
      (λ_ _ _. Refl)
      chunks
      owed)

-- What to write of a chunk, and what is owed after it.
data Selected = MkSelected Bytes Owed

fn select (item : Item) (owed : Owed) (chunk : Bytes) : Selected =
  match owed {
    Nothing ↦ MkSelected b"" Nothing;
    Everything ↦ MkSelected chunk Everything;
    First _ ↦ selected (pass item owed (bytes_to_list chunk));
    AllBut _ _ _ ↦ selected (pass item owed (bytes_to_list chunk))
  }

fn selected (passed : Passed) : Selected =
  match passed {
    MkStepped owed octets ↦ MkSelected (list_to_bytes octets) owed
  }
```

## The operands in turn

A file that cannot be opened is reported and has no header. One that opens and
cannot be read, such as a directory, has a header and a message. The run goes on
after both. The first header has no empty line before it.

If nothing is owed from the start, as with `-n 0` or `-n -16E`, a file is opened
and not read.

```ken
-- The item, what is owed at the start of each operand, and whether to write
-- headers.
data Plan = MkPlan Item Owed Bool

-- Whether a header has been written, what has failed so far, and octets of standard input
-- that were read and not used.
data Progress = MkProgress Bool Report Bytes

proc head_settled
      (cap : Cap ReadOnly) (settings : Settings)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match settings {
    MkSettings counted amount headers end operands ↦
      let names : List Bytes =
        (match operands {
          Nil ↦ Cons Bytes b"-" (Nil Bytes);
          Cons _ _ ↦ reverse Bytes operands
        })
      in
        head_each
          cap
          (MkPlan
            (match counted {
              Lines ↦ Through end;
              Octets ↦ EachOctet
            })
            (match amount {
              Leading number ↦ first_items number;
              AllButLast number ↦ all_but_items number
            })
            (match headers {
              Never ↦ False;
              Always ↦ True;
              IfSeveral ↦ is_several names
            }))
          (MkProgress False no_report b"")
          names
  }

fn is_several (names : List Bytes) : Bool =
  match names {
    Nil ↦ False;
    Cons _ rest ↦
      match rest {
        Nil ↦ False;
        Cons _ _ ↦ True
      }
  }

proc head_each
      (cap : Cap ReadOnly) (plan : Plan) (progress : Progress) (names : List Bytes)
    : HostIO ReadOnly ExitCode
    visits [FS, Console] =
  match names {
    Nil ↦
      match progress {
        MkProgress _ report _ ↦ finish ReadOnly b"head" report
      };
    Cons name rest ↦
      host_bind
        ReadOnly
        Went
        ExitCode
        (head_operand cap plan progress name)
        (λwent.
          match went {
            Halted report ↦ finish ReadOnly b"head" report;
            GoneOn next ↦ head_each cap plan next rest
          })
  }

data Went = GoneOn Progress | Halted Report

proc head_operand
      (cap : Cap ReadOnly) (plan : Plan) (progress : Progress) (name : Bytes)
    : HostIO ReadOnly Went
    visits [FS, Console] =
  host_bind
    ReadOnly
    (OperandAnswer (Fed Copying Report))
    Went
    (withOperand ReadOnly (Fed Copying Report) cap name (head_source plan name progress))
    (λanswer.
      match answer {
        OperandUnopened why ↦ failed (cannot_open name why) progress;
        OperandRead fed ↦ head_ended plan name progress fed;
        OperandUnclosed fed why ↦
          host_bind
            ReadOnly
            Went
            Went
            (head_ended plan name progress fed)
            (λwent.
              match went {
                Halted report ↦ host_pure ReadOnly Went (Halted report);
                GoneOn next ↦ failed (cannot_read name why) next
              })
      })

-- Writes the header and then what is owed of one source.
proc head_source
      (plan : Plan) (name : Bytes) (progress : Progress) (source : Source)
    : HostIO ReadOnly (Fed Copying Report)
    visits [FS, Console] =
  match plan {
    MkPlan item owed headers ↦
      match progress {
        MkProgress headed report unused ↦
          host_bind
            ReadOnly
            Sent
            (Fed Copying Report)
            (match headers {
              False ↦ host_pure ReadOnly Sent (StillOpen report);
              True ↦ put (header headed (shown_name name)) report
            })
            (λsent.
              match sent {
                RunEnds last ↦
                  host_pure ReadOnly (Fed Copying Report) (FedUntil Copying Report last);
                StillOpen ready ↦
                  feed
                    ReadOnly
                    Copying
                    Report
                    (next_piece item source)
                    (head_piece item)
                    (MkCopying
                      owed
                      (match is_standard_input name {
                        True ↦ unused;
                        False ↦ b""
                      })
                      ready)
              })
      }
  }

proc head_ended
      (plan : Plan) (name : Bytes) (progress : Progress) (fed : Fed Copying Report)
    : HostIO ReadOnly Went
    visits [Console] =
  match fed {
    FedUntil report ↦ host_pure ReadOnly Went (Halted report);
    FedToEnd reached ↦
      host_pure ReadOnly Went (GoneOn (after_source plan name progress reached));
    FedToFailure reached why ↦
      failed (cannot_read (shown_name name) why) (after_source plan name progress reached)
  }

-- A file leaves the unused part of standard input as it was.
fn after_source
      (plan : Plan) (name : Bytes) (progress : Progress) (reached : Copying)
    : Progress =
  match plan {
    MkPlan _ _ headers ↦
      match progress {
        MkProgress headed _ unused ↦
          match reached {
            MkCopying _ rest report ↦
              MkProgress
                (bool_or headed headers)
                report
                (match is_standard_input name {
                  True ↦ rest;
                  False ↦ unused
                })
          }
      }
  }

fn is_standard_input (name : Bytes) : Bool =
  match operand_kind name {
    StandardInput ↦ True;
    NoFile ↦ False;
    NamedFile ↦ False
  }

fn shown_name (name : Bytes) : Bytes =
  match is_standard_input name {
    True ↦ b"standard input";
    False ↦ name
  }

fn header (headed : Bool) (name : Bytes) : Bytes =
  bytes_concat
    (match headed {
      False ↦ b"";
      True ↦ b"\n"
    })
    (around b"==> " name b" <==\n")

proc failed (problem : Bytes) (progress : Progress) : HostIO ReadOnly Went visits [Console] =
  match progress {
    MkProgress headed report unused ↦
      host_bind
        ReadOnly
        Report
        Went
        (complain ReadOnly b"head" problem report)
        (λlater. host_pure ReadOnly Went (GoneOn (MkProgress headed later unused)))
  }

fn cannot_open (name : Bytes) (why : ResourceError) : Bytes =
  bytes_concat
    (around b"cannot open " (shell_escape_always_bytes name) b" for reading: ")
    (resource_error_text why)

fn cannot_read (name : Bytes) (why : ResourceError) : Bytes =
  bytes_concat
    (around b"error reading " (shell_escape_always_bytes name) b": ")
    (resource_error_text why)
```

## Reading

A piece is at most 4096 octets. What `select` gives of it is written before the
next is read, and no read follows the last octet that is owed. So `head -n 1` of
an input that never ends does end. With `-c N` no more is asked for
than is still owed, so that the next reader of a pipe goes on just after it.

If the last octet that is owed is not the last of its piece, the rest of the piece
is kept, and a second `-` starts with it, as GNU does for a regular file.

`withOperand` of `Capability.System.Operand` opens the operand and closes it,
and `feed` is the loop. `next_piece` says what to read next: nothing if nothing
is owed, then the octets that were kept, and else no more than is wanted.
`head_piece` is all that is done with a piece.

```ken
-- Reads the next chunk, of so many octets at most.
const Source : Type = Int → HostIO ReadOnly InputChunk

-- What is owed, octets that were read and not used yet, and what has failed so far.
data Copying = MkCopying Owed Bytes Report

-- Nothing is read if nothing is owed.
proc next_piece
      (item : Item) (source : Source) (copying : Copying)
    : HostIO ReadOnly InputChunk
    visits [FS, Console] =
  match copying {
    MkCopying owed held _ ↦
      match is_owed owed {
        False ↦ host_pure ReadOnly InputChunk InputEnd;
        True ↦
          match held {
            b"" ↦ source (most_wanted item owed);
            _ ↦ host_pure ReadOnly InputChunk (InputOctets held)
          }
      }
  }

fn is_owed (owed : Owed) : Bool =
  match owed {
    Nothing ↦ False;
    Everything ↦ True;
    First _ ↦ True;
    AllBut _ _ _ ↦ True
  }

proc head_piece
      (item : Item) (copying : Copying) (piece : Bytes)
    : HostIO ReadOnly (Turn Copying Report)
    visits [Console] =
  match copying {
    MkCopying owed _ report ↦
      match select item owed piece {
        MkSelected text still ↦
          host_bind
            ReadOnly
            Sent
            (Turn Copying Report)
            (put text report)
            (λsent.
              host_pure
                ReadOnly
                (Turn Copying Report)
                (match sent {
                  RunEnds last ↦ Done Copying Report last;
                  StillOpen last ↦
                    Again
                      Copying
                      Report
                      (MkCopying still (unused_part still piece (bytes_length text)) last)
                }))
      }
  }

-- The octets to ask for. Only if so many octets are owed is it known how many are wanted.
fn most_wanted (item : Item) (owed : Owed) : Int =
  match item {
    Through _ ↦ piece_length;
    EachOctet ↦
      match owed {
        First count ↦
          match leq_int count piece_length {
            True ↦ count;
            False ↦ piece_length
          };
        Nothing ↦ piece_length;
        Everything ↦ piece_length;
        AllBut _ _ _ ↦ piece_length
      }
  }

-- When nothing more is owed, what was written is the start of the chunk.
fn unused_part (still : Owed) (chunk : Bytes) (used : Int) : Bytes =
  match still {
    Nothing ↦
      match bytes_slice chunk used (sub_int (bytes_length chunk) used) {
        None ↦ b"";
        Some rest ↦ rest
      };
    Everything ↦ b"";
    First _ ↦ b"";
    AllBut _ _ _ ↦ b""
  }
```

## Output and messages

`Capability.Process.Report` has the record of what has failed, the messages and
the exit code. Text that standard output refuses is recorded, and the run goes on.
The end of the run reports the loss as `head: write error`, with the reason unless a
message came after the last lost text.

GNU collects its output in 4096 octets. When more than that is lost at once, it
says `head: error writing 'standard output'` and ends the run there. So the record
also counts the octets since the last message. If the reader of a pipe has gone, the
run ends at once and nothing is printed.

```ken
const lost_pieces : PieceRule = MkPieceRule 4096 b"error writing 'standard output'"

proc put (text : Bytes) (report : Report) : HostIO ReadOnly Sent visits [Console] =
  put_piece ReadOnly b"head" lost_pieces text report
```

## Exit codes

- **0:** What is owed of every operand was written, or `--help` or `--version`
  was printed.
- **1:** An option was refused, an operand could not be opened or read, or
  standard output refused a write.

These are GNU's codes.

## Divergences from GNU

Measured against coreutils 9.7 with `LC_ALL=C`. All but the last have test rows:

- **What `-n` and `-c -N` leave on standard input.** `(head -n 1; cat) < f` prints
  only the first line if `f` has up to 4096 octets. GNU sets a regular file back to
  the end of what it used, so there the second command goes on at line 2, and after
  `-c -N` at the last N octets. Ken has no operation for that;
  `RT-CONSOLE-STANDARD-INPUT-METADATA` may bring one. Within one run nothing is
  lost: `head -n 1 - -` prints two lines.
- **`head -n N - -` of a pipe** prints the next lines under the second header. GNU
  drops the rest of what it read last, so how much is missing depends on how the
  pipe was filled.
- **Exactly 4096 octets that are lost at once** are reported at once. GNU does
  that too when they are the text of one operand and nothing came before. When
  they include a header or a second operand, it says `write error` at the end.
- **`--help` and `--version`** print this tool's own text.
- **A pipe whose reader has gone.** GNU is ended by SIGPIPE. `ken` ignores that
  signal, so the tool exits 1. Neither prints anything.
- **Closed standard streams.** A closed standard input is empty and a closed
  standard output takes everything, with exit 0. GNU prints
  `Bad file descriptor` and exits 1.
- **Sizes out of reach.** After almost `2^55` reads the tool prints `File too large`
  and exits 1. No file is that long, since a full read has 4096 octets. A pipe can
  give one octet at a time, and then a read takes 0.09 s, so the end is more than
  100 million years away. That is why this one has no row.

## Time and memory

One run each with a debug build of `ken`, on a busy machine, of lines of up to 102
octets. The time is processor time, and about 12 s of each run is checking the
program. Every output equalled GNU's.

| Run | Input | Time | Peak memory |
|---|---|---|---|
| `-n 1` | 256 KiB | 13 s | 81 MiB |
| `-n -0` | 64 KiB | 16 s | 81 MiB |
| `-n 99999999999999999999999` | 64 KiB | 38 s | 87 MiB |
| `-c 65536` | 64 KiB | 38 s | 87 MiB |
| `-c 99999999999999999999999` | 64 KiB | 38 s | 87 MiB |
| `-n -2` | 64 KiB | 47 s | 81 MiB |
| `-n -2` | 256 KiB | 152 s | 81 MiB |
| `-n -99999` | 64 KiB | 43 s | 110 MiB |
| `-c -2` | 64 KiB | 67 s | 86 MiB |
| `-c -99999` | 64 KiB | 53 s | 195 MiB |

The time does not depend on N, and the memory only on what is held. `-n -99999`
holds the whole input here, because N asks for that. An octet that is held costs
about 0.5 ms and one that is written at once 0.4 ms. That is the interpreter's
cost for a list cell and a few calls.

## Authoring findings

- **`Data.Text.Lines` serves `-n N` only.** `head_step` ends a line at an LF, so it
  cannot serve `-z`, and its count is a `Nat`, which would have to be built from
  the digits of N. For all but the last N there is `front_records`, which is
  private and looks at the whole input. So `pass` is written here, for four forms
  and any end of a line.
- **No arithmetic on `Int` can be proved.** The catalog has the order laws of
  `Int` and none for `add_int` or `sub_int`. A tool that writes a whole chunk when
  N is larger than its length is faster, and could not be proved to write the same.
  That is why `-c N` also goes through the chunk one octet at a time.
- **The tool builds natively.** `ken native-build` took 139 s of processor time. The
  program equals `ken run` in exit status and output for 12 command lines: one and
  two FILEs, `-n` and `-c` with and without `-`, `-q`, `-z`, standard input, a
  missing FILE, a directory and an N that is no number. The rows of this tool's
  test run it under `ken run` only.
- **A name of the host's.** A pure function of this file that was called `release`
  was refused with `false purity or effect escape`: the effect check took it for
  the host's operation of that name. Nothing said that the name was in use.
