# The text of a tab option

`Data.Text.TabStops` reads the N of `expand -t N` and `unexpand -t N`: a tab
size, a list of tab stops, or a mistake, which it names as GNU does.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`expand` and `unexpand` take the same `-t`. N is a number in most commands, but it
may also be a list, `2,5` or `2 5`, and a `/` or `+` before the last number says
what comes after the list. There are six ways to get it wrong, and one text can
hold several. So the reading stands here once, and each tool keeps what it does
with the stops.

## Definition

`read_tab_stops` reads one N and adds it to the stops of an earlier one, since
`-t 2 -t 5` is `-t 2,5`. Commas, spaces and tabs separate the numbers.

- **A number alone** is a tab stop, counted in columns from the start of the line.
- **`/N`** means that the stops go on behind the last one at each multiple of N.
- **`+N`** means that they go on every N columns from the last one.

A mark holds for all numbers after it in the same text. It may be used for one
number only, so it belongs to the last one.

The mistakes of a text come back as one message. It has a line for each of them,
and `tool` stands at the start of every line but the first, where the caller puts
it.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_and, bool_not)

import Core.Logic.Transport (cong, trans)

import Data.Binary.BytesJoin (around)

import Data.Collections.Derived (reverse, reverse_onto)

import Data.Text.CountText (decimal_value)

import Data.Text.Digits (all_digits, is_digit, starts_with_digit)

import Data.Text.OperandQuote (quote_operand_list)

-- The stops, the last one first; then the N of `/N`, and the N of `+N`. There is none if it
-- is below 1.

pub data TabStops = MkTabStops (List Int) Int Int

export MkTabStops

pub const no_tab_stops : TabStops = MkTabStops (Nil Int) 0 0

pub fn one_tab_stop (stop : Int) : TabStops = MkTabStops (Cons Int stop (Nil Int)) 0 0

pub fn read_tab_stops
      (tool : Bytes) (text : List UInt8) (stops : TabStops)
    : Result Bytes TabStops =
  with_all_problems tool (read_from (MkReading (Nil UInt8) NoMark (Nil Bytes) stops) text)
```

`tab_size` looks at all of the stops together, once every option is read. They
have to ascend, and none is 0. Without a stop the size is 8.

```ken
-- A tab stop every so many columns, or a list that says more than that.

pub data TabSize = OneTabSize Int | SeveralTabStops

export OneTabSize, SeveralTabStops

pub fn tab_size (stops : TabStops) : Result Bytes TabSize =
  match stops {
    MkTabStops backwards every later ↦
      size_unless
        (problem_with (None Int) (reverse_onto Int backwards (Nil Int)))
        (size_among (leq_int one every) (leq_int one later) backwards every later)
  }

fn size_unless (problem : Option Bytes) (size : Result Bytes TabSize) : Result Bytes TabSize =
  match problem {
    Some text ↦ Err Bytes TabSize text;
    None ↦ size
  }

const no_size_0 : Bytes = b"tab size cannot be 0"

const one : Int = 1

fn problem_with (before : Option Int) (stops : List Int) : Option Bytes =
  match stops {
    Nil ↦ None Bytes;
    Cons stop rest ↦
      match leq_int one stop {
        False ↦ Some Bytes no_size_0;
        True ↦
          match is_above before stop {
            False ↦ Some Bytes b"tab sizes must be ascending";
            True ↦ problem_with (Some Int stop) rest
          }
      }
  }

fn is_above (before : Option Int) (stop : Int) : Bool =
  match before {
    None ↦ True;
    Some last ↦ bool_not (leq_int stop last)
  }

fn size_among
      (has_every : Bool) (has_later : Bool) (backwards : List Int) (every : Int) (later : Int)
    : Result Bytes TabSize =
  match has_every {
    True ↦
      match has_later {
        True ↦ Err Bytes TabSize b"'/' specifier is mutually exclusive with '+'";
        False ↦ Ok Bytes TabSize (size_or_several backwards every)
      };
    False ↦
      match has_later {
        True ↦ Ok Bytes TabSize (size_or_several backwards later);
        False ↦ Ok Bytes TabSize (size_alone backwards)
      }
  }

-- `/N` and `+N` without a stop before them are N.
fn size_or_several (backwards : List Int) (size : Int) : TabSize =
  match backwards {
    Nil ↦ OneTabSize size;
    Cons _ _ ↦ SeveralTabStops
  }

fn size_alone (backwards : List Int) : TabSize =
  match backwards {
    Nil ↦ OneTabSize usual_size;
    Cons stop more ↦
      match more {
        Nil ↦ positive_size (leq_int one stop) stop;
        Cons _ _ ↦ SeveralTabStops
      }
  }

const usual_size : Int = 8

-- `problem_with` has refused every other stop.
fn positive_size (positive : Bool) (stop : Int) : TabSize =
  match positive {
    True ↦ OneTabSize stop;
    False ↦ OneTabSize usual_size
  }
```

The reader goes from octet to octet. It keeps the digits of the number that it is
in, and the value is worked out at the end of the number.

```ken
data Mark = NoMark | EveryMark | LaterMark

-- The digits of a number that has not ended, the last one first; the mark that holds; the
-- mistakes, the last one first; and the stops.
data Reading = MkReading (List UInt8) Mark (List Bytes) TabStops

fn read_from (reading : Reading) (text : List UInt8) : Result (List Bytes) TabStops =
  match text {
    Nil ↦ text_ended (size_checked reading);
    Cons first rest ↦ read_on (is_digit first) reading first rest
  }

fn read_on
      (digit : Bool) (reading : Reading) (first : UInt8) (rest : List UInt8)
    : Result (List Bytes) TabStops =
  match digit {
    True ↦ read_from (with_digit reading first) rest;
    False ↦
      match first {
        9 ↦ read_after (number_ended (size_checked reading)) rest;
        32 ↦ read_after (number_ended (size_checked reading)) rest;
        44 ↦ read_after (number_ended (size_checked reading)) rest;
        43 ↦
          read_from (with_mark LaterMark (Cons UInt8 first rest) (size_checked reading)) rest;
        47 ↦
          read_from (with_mark EveryMark (Cons UInt8 first rest) (size_checked reading)) rest;
        _ ↦
          Err
            (List Bytes)
            TabStops
            (problems_of
              (with_problem
                (bytes_concat
                  b"tab size contains invalid character(s): "
                  (quoted (Cons UInt8 first rest)))
                (size_checked reading)))
      }
  }

fn read_after
      (ended : Result (List Bytes) Reading) (rest : List UInt8)
    : Result (List Bytes) TabStops =
  match ended {
    Err problems ↦ Err (List Bytes) TabStops problems;
    Ok reading ↦ read_from reading rest
  }

fn with_digit (reading : Reading) (digit : UInt8) : Reading =
  match reading {
    MkReading digits mark problems stops ↦
      MkReading (Cons UInt8 digit digits) mark problems stops
  }

fn quoted (octets : List UInt8) : Bytes = list_to_bytes (quote_operand_list octets)

fn with_problem (problem : Bytes) (reading : Reading) : Reading =
  match reading {
    MkReading digits mark problems stops ↦
      MkReading digits mark (Cons Bytes problem problems) stops
  }

fn problems_of (reading : Reading) : List Bytes =
  match reading {
    MkReading _ _ problems _ ↦ problems
  }

-- A number that is too large is named once. A 1 stands for it from then on, so that its mark
-- has its number.
fn size_checked (reading : Reading) : Reading =
  match reading {
    MkReading digits _ _ _ ↦ checked_as (leq_int (number_of digits) largest_stop) reading
  }

fn checked_as (fits : Bool) (reading : Reading) : Reading =
  match fits {
    True ↦ reading;
    False ↦
      match reading {
        MkReading digits mark problems stops ↦
          MkReading
            (Cons UInt8 49 (Nil UInt8))
            mark
            (Cons
              Bytes
              (bytes_concat b"tab stop is too large " (quoted (in_order digits)))
              problems)
            stops
      }
  }

pub const largest_stop : Int = 9223372036854775807

fn number_of (digits : List UInt8) : Int = decimal_value (in_order digits)

fn in_order (digits : List UInt8) : List UInt8 = reverse_onto UInt8 digits (Nil UInt8)

-- A mark inside a number is a mistake, and the number goes on.
fn with_mark (mark : Mark) (text : List UInt8) (reading : Reading) : Reading =
  match reading {
    MkReading digits _ problems stops ↦
      match digits {
        Nil ↦ MkReading digits mark problems stops;
        Cons _ _ ↦
          MkReading
            digits
            mark
            (Cons
              Bytes
              (bytes_concat
                (around b"'" (mark_text mark) b"' specifier not at start of number: ")
                (quoted text))
              problems)
            stops
      }
  }

fn mark_text (mark : Mark) : Bytes =
  match mark {
    NoMark ↦ b"";
    EveryMark ↦ b"/";
    LaterMark ↦ b"+"
  }

fn number_ended (reading : Reading) : Result (List Bytes) Reading =
  match reading {
    MkReading digits mark problems stops ↦
      match digits {
        Nil ↦ Ok (List Bytes) Reading reading;
        Cons _ _ ↦
          match with_stop mark (number_of digits) stops {
            Some more ↦ Ok (List Bytes) Reading (MkReading (Nil UInt8) mark problems more);
            None ↦
              Err
                (List Bytes)
                Reading
                (Cons
                  Bytes
                  (around b"'" (mark_text mark) b"' specifier only allowed with the last value")
                  problems)
          }
      }
  }

-- The stops with one more, or nothing if the mark has its number already.
fn with_stop (mark : Mark) (number : Int) (stops : TabStops) : Option TabStops =
  match stops {
    MkTabStops backwards every later ↦
      match mark {
        NoMark ↦ Some TabStops (MkTabStops (Cons Int number backwards) every later);
        EveryMark ↦
          match leq_int one every {
            True ↦ None TabStops;
            False ↦ Some TabStops (MkTabStops backwards number later)
          };
        LaterMark ↦
          match leq_int one later {
            True ↦ None TabStops;
            False ↦ Some TabStops (MkTabStops backwards every number)
          }
      }
  }

-- After a mistake the last number does not count any more.
fn text_ended (reading : Reading) : Result (List Bytes) TabStops =
  match reading {
    MkReading _ _ problems _ ↦
      match problems {
        Cons _ _ ↦ Err (List Bytes) TabStops problems;
        Nil ↦ stops_read (number_ended reading)
      }
  }

fn stops_read (ended : Result (List Bytes) Reading) : Result (List Bytes) TabStops =
  match ended {
    Err problems ↦ Err (List Bytes) TabStops problems;
    Ok reading ↦
      match reading {
        MkReading _ _ _ stops ↦ Ok (List Bytes) TabStops stops
      }
  }

fn with_all_problems
      (tool : Bytes) (read : Result (List Bytes) TabStops)
    : Result Bytes TabStops =
  match read {
    Ok stops ↦ Ok Bytes TabStops stops;
    Err problems ↦ Err Bytes TabStops (in_lines tool problems)
  }

fn in_lines (tool : Bytes) (backwards : List Bytes) : Bytes =
  match backwards {
    Nil ↦ b"";
    Cons problem earlier ↦
      match earlier {
        Nil ↦ problem;
        Cons _ _ ↦
          bytes_concat (in_lines tool earlier) (around b"\n" tool (bytes_concat b": " problem))
      }
  }
```

## Using it

A tool reads each N when it comes to the option, and asks for the size after the
last argument, so a mistake in a text is told before one in the list. This tool
takes a size only:

```ken example
fn size_of (options : List Bytes) (stops : TabStops) : Result Bytes Int =
  match options {
    Cons text more ↦
      match read_tab_stops b"detab" (bytes_to_list text) stops {
        Err problem ↦ Err Bytes Int problem;
        Ok next ↦ size_of more next
      };
    Nil ↦
      match tab_size stops {
        Err problem ↦ Err Bytes Int problem;
        Ok size ↦
          match size {
            OneTabSize columns ↦ Ok Bytes Int columns;
            SeveralTabStops ↦ Err Bytes Int b"lists of tab stops are not supported"
          }
      }
  }
```

## Laws & proofs

**A size is at least 1,** whatever the text was. So a tool can divide by it, and a
tab always moves on.

```ken
pub fn gives_a_size (found : Result Bytes TabSize) : Bool =
  match found {
    Err _ ↦ True;
    Ok size ↦ is_a_size size
  }

pub fn is_a_size (size : TabSize) : Bool =
  match size {
    OneTabSize columns ↦ leq_int one columns;
    SeveralTabStops ↦ True
  }

pub proof at_least_one for tab_size
      (stops : TabStops)
    : IsTrue (gives_a_size (tab_size stops)) =
  match stops {
    MkTabStops backwards every later ↦
      unless_at_least_one
        (problem_with (None Int) (reverse_onto Int backwards (Nil Int)))
        (size_among (leq_int one every) (leq_int one later) backwards every later)
        (among_at_least_one
          (leq_int one every)
          (leq_int one later)
          backwards
          every
          later
          Refl
          Refl)
  }

theorem unless_at_least_one
      (problem : Option Bytes) (size : Result Bytes TabSize) (well : IsTrue (gives_a_size size))
    : IsTrue (gives_a_size (size_unless problem size)) =
  match problem {
    Some text ↦ Proved;
    None ↦ well
  }

theorem among_at_least_one
      (has_every : Bool) (has_later : Bool) (backwards : List Int) (every : Int) (later : Int)
    : Equal Bool (leq_int one every) has_every
      → Equal Bool (leq_int one later) has_later
      → IsTrue (gives_a_size (size_among has_every has_later backwards every later)) =
  match has_every {
    True ↦
      match has_later {
        True ↦ λ_. λ_. Proved;
        False ↦ λis_so. λ_. several_at_least_one backwards every is_so
      };
    False ↦
      match has_later {
        True ↦ λ_. λis_so. several_at_least_one backwards later is_so;
        False ↦ λ_. λ_. alone_at_least_one backwards
      }
  }

theorem several_at_least_one
      (backwards : List Int) (size : Int) (well : IsTrue (leq_int one size))
    : IsTrue (is_a_size (size_or_several backwards size)) =
  match backwards {
    Nil ↦ well;
    Cons stop more ↦ Proved
  }

theorem alone_at_least_one (backwards : List Int) : IsTrue (is_a_size (size_alone backwards)) =
  match backwards {
    Nil ↦ Proved;
    Cons stop more ↦
      match more {
        Nil ↦ positive_at_least_one stop (leq_int one stop) Refl;
        Cons _ _ ↦ Proved
      }
  }

theorem positive_at_least_one
      (stop : Int) (positive : Bool)
    : Equal Bool (leq_int one stop) positive
      → IsTrue (is_a_size (positive_size positive stop)) =
  match positive {
    True ↦ λis_so. is_so;
    False ↦ λ_. Proved
  }
```

**A text of digits is one stop, and its column is the value of the digits.** The
law holds for any stops read before, and for a value up to `largest_stop`.

**One stop is the size.** Both laws together say what most users write: `-t 4` is
a tab every 4 columns.

```ken
pub proof digits_are_one_stop for read_tab_stops
      (tool : Bytes)
      (digits : List UInt8)
      (backwards : List Int)
      (every : Int)
      (later : Int)
      (some : IsTrue (starts_with_digit digits))
      (all : IsTrue (all_digits digits))
      (fits : IsTrue (leq_int (decimal_value digits) largest_stop))
    : Equal
        (Result Bytes TabStops)
        (read_tab_stops tool digits (MkTabStops backwards every later))
        (Ok
          Bytes
          TabStops
          (MkTabStops (Cons Int (decimal_value digits) backwards) every later)) =
  cong
    (Result (List Bytes) TabStops)
    (Result Bytes TabStops)
    (read_from
      (MkReading (Nil UInt8) NoMark (Nil Bytes) (MkTabStops backwards every later))
      digits)
    (Ok
      (List Bytes)
      TabStops
      (MkTabStops (Cons Int (decimal_value digits) backwards) every later))
    (with_all_problems tool)
    (trans
      (Result (List Bytes) TabStops)
      (read_from
        (MkReading (Nil UInt8) NoMark (Nil Bytes) (MkTabStops backwards every later))
        digits)
      (text_ended
        (size_checked
          (MkReading (in_order digits) NoMark (Nil Bytes) (MkTabStops backwards every later))))
      (Ok
        (List Bytes)
        TabStops
        (MkTabStops (Cons Int (decimal_value digits) backwards) every later))
      (reads_digits digits (Nil UInt8) (MkTabStops backwards every later) all)
      (trans
        (Result (List Bytes) TabStops)
        (text_ended
          (size_checked
            (MkReading
              (in_order digits)
              NoMark
              (Nil Bytes)
              (MkTabStops backwards every later))))
        (one_more_stop backwards every later (number_of (in_order digits)))
        (one_more_stop backwards every later (decimal_value digits))
        (number_counts
          (in_order digits)
          backwards
          every
          later
          (some_in_order digits some)
          (trans
            Bool
            (leq_int (number_of (in_order digits)) largest_stop)
            (leq_int (decimal_value digits) largest_stop)
            True
            (cong
              Int
              Bool
              (number_of (in_order digits))
              (decimal_value digits)
              (λnumber. leq_int number largest_stop)
              (number_again digits))
            fits))
        (cong
          Int
          (Result (List Bytes) TabStops)
          (number_of (in_order digits))
          (decimal_value digits)
          (one_more_stop backwards every later)
          (number_again digits))))

fn one_more_stop
      (backwards : List Int) (every : Int) (later : Int) (stop : Int)
    : Result (List Bytes) TabStops =
  Ok (List Bytes) TabStops (MkTabStops (Cons Int stop backwards) every later)

theorem number_again
      (digits : List UInt8)
    : Equal Int (number_of (in_order digits)) (decimal_value digits) =
  cong
    (List UInt8)
    Int
    (in_order (in_order digits))
    digits
    decimal_value
    (reverse::involutive UInt8 digits)

theorem reads_digits
      (digits : List UInt8)
    : (before : List UInt8)
      → (stops : TabStops)
      → IsTrue (all_digits digits)
      → Equal
        (Result (List Bytes) TabStops)
        (read_from (MkReading before NoMark (Nil Bytes) stops) digits)
        (text_ended
          (size_checked
            (MkReading (reverse_onto UInt8 digits before) NoMark (Nil Bytes) stops))) =
  match digits {
    Nil ↦ λbefore. λstops. λ_. Refl;
    Cons first rest ↦
      λbefore. λstops. λall. reads_digit (is_digit first) first rest before stops all
  }

-- By whether the first octet is a digit, which it is.
theorem reads_digit
      (digit : Bool)
      (first : UInt8)
      (rest : List UInt8)
      (before : List UInt8)
      (stops : TabStops)
    : IsTrue (bool_and digit (all_digits rest))
      → Equal
        (Result (List Bytes) TabStops)
        (read_on digit (MkReading before NoMark (Nil Bytes) stops) first rest)
        (text_ended
          (size_checked
            (MkReading
              (reverse_onto UInt8 rest (Cons UInt8 first before))
              NoMark
              (Nil Bytes)
              stops))) =
  match digit {
    True ↦ λall. reads_digits rest (Cons UInt8 first before) stops all;
    False ↦ λnone. absurd none
  }

fn has_some (octets : List UInt8) : Bool =
  match octets {
    Nil ↦ False;
    Cons _ _ ↦ True
  }

theorem some_in_order
      (digits : List UInt8)
    : IsTrue (starts_with_digit digits) → IsTrue (has_some (in_order digits)) =
  match digits {
    Nil ↦ λnone. absurd none;
    Cons first rest ↦ λ_. still_some rest first (Nil UInt8)
  }

theorem still_some
      (octets : List UInt8)
    : (first : UInt8)
      → (later : List UInt8)
      → IsTrue (has_some (reverse_onto UInt8 octets (Cons UInt8 first later))) =
  match octets {
    Nil ↦ λfirst. λlater. Proved;
    Cons octet rest ↦ λfirst. λlater. still_some rest octet (Cons UInt8 first later)
  }

theorem number_counts
      (digits : List UInt8) (backwards : List Int) (every : Int) (later : Int)
    : IsTrue (has_some digits)
      → IsTrue (leq_int (number_of digits) largest_stop)
      → Equal
        (Result (List Bytes) TabStops)
        (text_ended
          (size_checked
            (MkReading digits NoMark (Nil Bytes) (MkTabStops backwards every later))))
        (one_more_stop backwards every later (number_of digits)) =
  match digits {
    Nil ↦ λnone. λ_. absurd none;
    Cons last before ↦
      λ_.
        λfits.
          cong
            Bool
            (Result (List Bytes) TabStops)
            (leq_int (number_of (Cons UInt8 last before)) largest_stop)
            True
            (λfit.
              text_ended
                (checked_as
                  fit
                  (MkReading
                    (Cons UInt8 last before)
                    NoMark
                    (Nil Bytes)
                    (MkTabStops backwards every later))))
            fits
  }

pub proof one_stop for tab_size
      (stop : Int) (positive : IsTrue (leq_int one stop))
    : Equal
        (Result Bytes TabSize)
        (tab_size (one_tab_stop stop))
        (Ok Bytes TabSize (OneTabSize stop)) =
  cong Bool (Result Bytes TabSize) (leq_int one stop) True (size_if stop) positive

-- `tab_size` of one stop, by whether that is at least 1.
fn size_if (stop : Int) (positive : Bool) : Result Bytes TabSize =
  size_unless
    (match positive {
      False ↦ Some Bytes no_size_0;
      True ↦ None Bytes
    })
    (Ok Bytes TabSize (positive_size positive stop))
```

With `no_tab_stops` before it, a text of digits gives `one_tab_stop` of its value,
by computation, so the two laws fit together.

The other answers have no law here. The tests of `expand` and `unexpand` compare
them with GNU: each mistake, several in one text, lists, and the marks.

## Design notes

**Nothing is cut off.** A value is an `Int`, and only a stop above `largest_stop`,
2^63 - 1, is refused. That is GNU's limit, and it holds for the digits as they
stand, so leading zeros do not count.

**Where GNU does not end.** If a number that is too large is followed at once by
`/` or `+`, GNU 9.7 repeats its messages, for some texts without end. It does so too
if the mark stands inside a number that is too large, as in `5/99999999999999999999`.
Here each mistake is told once, and the digits on both sides of such a mark are quoted
as one number.

**Lists are read and not applied.** `TabStops` holds all that a list says, but
[`Data.Text.Expand`](Expand.ken.md) and [`Data.Text.Unexpand`](Unexpand.ken.md)
take one distance for all stops. So both tools refuse `SeveralTabStops`. A client
with a function for a list finds the stops in `MkTabStops`.

**The digits are kept, not the value.** The message for a stop that is too large
quotes them with their leading zeros.

## References

- [`expand`](https://www.gnu.org/software/coreutils/manual/html_node/expand-invocation.html)
  in the manual of GNU coreutils: lists, `/N` and `+N`. What is refused, and in
  which words, was measured with version 9.7.
- [`Data.Text.CountText`](CountText.ken.md): the value of digits.
- [`Data.Text.OperandQuote`](OperandQuote.ken.md): how a message quotes a text.

## Trust & derivation

The reader is a structural recursion on the text, over the prelude's `Int`
operations and `decimal_value`. The package adds no postulate and no primitive, so
its `trusted_base()` delta is empty. The axioms of
[`Data.Binary.BytesPrimitiveContracts`](../Binary/BytesPrimitiveContracts.ken.md)
are loaded through `Data.Text.CountText`, and no law here uses them.

**Public names.** `TabStops` with `MkTabStops`, `TabSize` with `OneTabSize` and
`SeveralTabStops`; `read_tab_stops`, `tab_size`, `no_tab_stops`, `one_tab_stop`,
`largest_stop`; for the laws `gives_a_size` and `is_a_size`. The laws are
`tab_size::{at_least_one, one_stop}` and `read_tab_stops::digits_are_one_stop`.

**Consumers.** `examples/expand` and `examples/unexpand`.
