# Folding lines at a byte width

`Data.Text.Fold` breaks long lines by inserting LF bytes so that no output
line holds more than a given number of bytes. With `at_blanks` set it breaks
after the last blank that fits, as `fold -s` does. The step function works on
chunks and carries its pending bytes between them, and its laws prove that
any chunking gives the result of the whole input.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

The coreutils `fold` tool in byte mode (`LC_ALL=C fold -b [-s] -w N`) counts
bytes, not characters or display columns. HT, BS and CR each occupy one byte,
HT is also a blank when choosing a break, and LF ends an input line. This
package is the pure byte operation; the client parses options, reads chunks
and writes the result.

A tool reads a large file in bounded chunks, and a line may cross a chunk
boundary. `fold_step` holds the bytes of the current output line that are not
yet emitted, and `fold_chunked` proves that two steps give the emissions and
the final state of one step over the concatenation. `fold_stream` proves that
the emissions from `fold_start` plus one `fold_finish` at the end are the
record-based meaning `fold_list`. `fold_bounded` proves that the carried bytes
never exceed the width and contain no LF.

The segment laws `fold_erase`, `fold_fits` and `fold_maximal` describe one
line before any LF is inserted: the segments concatenate back to the line, a
line that fits is not broken, and a line that does not fit is cut at the last
blank among its first `width` bytes, or at `width`.

The contract is spec §79,
[Folding lines at a byte width](../../../../spec/50-stdlib/79-byte-folding.md).

## Definition

### State and steps

`MkFoldState pend` holds the pending bytes of the current output line, in
order. `MkFoldStep emitted next` holds one call's emissions in order and the
state to carry into the next call. `fold_step` folds over its chunk from the
state it is given, and `fold_finish` returns the pending bytes as they are,
with no LF added. An empty chunk emits nothing and returns its starting state.

`is_blank` is true for HT (`09`) and SP (`20`) only. VT and the other ASCII
space bytes are not blanks.

```ken
import Core.Classes.LawfulClasses (IsTrue, bool_not, bool_or, leq_nat)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (filter, list_append, list_concat, map, take)

import Data.Collections.List (length)

import Data.Numeric.Nat.Order (leq_nat_weaken_right, lt_nat)

import Data.Text.Lines (is_newline, split_lines)

pub data FoldState = MkFoldState (List UInt8)

export MkFoldState

pub const fold_start : FoldState = MkFoldState (Nil UInt8)

pub data FoldStep = MkFoldStep (List UInt8) FoldState

export MkFoldStep

pub fn fold_step (at_blanks : Bool) (width : Nat) (s : FoldState) (xs : List UInt8) : FoldStep =
  match s {
    MkFoldState pend ↦
      MkFoldStep
        (fold_emit at_blanks width pend xs)
        (MkFoldState (fold_final at_blanks width pend xs))
  }

pub fn fold_finish (s : FoldState) : List UInt8 =
  match s {
    MkFoldState pend ↦ pend
  }

pub fn is_blank (b : UInt8) : Bool =
  bool_or (eq_int (uint8_to_int b) (9 : Int)) (eq_int (uint8_to_int b) (32 : Int))
```

### Whole input

`fold_line` segments the contents of one line, and `fold_list` applies it to
each record of `split_lines`. A record's LF is removed before segmenting and
restored after, and consecutive segments are joined with one inserted LF. An
empty terminated line keeps its LF, empty input stays empty, and an
unterminated last line gets no LF at the end. `fold_bytes` is `fold_list`
through the byte views.

```ken
pub fn fold_line (at_blanks : Bool) (width : Nat) (line : List UInt8) : List (List UInt8) =
  fold_segments at_blanks width (Nil UInt8) line

pub fn fold_list (at_blanks : Bool) (width : Nat) (xs : List UInt8) : List UInt8 =
  records_out at_blanks width (split_lines xs)

pub fn fold_bytes (at_blanks : Bool) (width : Nat) (b : Bytes) : Bytes =
  list_to_bytes (fold_list at_blanks width (bytes_to_list b))
```

### The byte rules

On each byte `c` the step applies the first rule that fits:

1. If `c` is LF, emit the pending bytes followed by `c`, and clear them.
2. If the pending bytes have room, append `c`.
3. If `at_blanks` is set and the pending bytes hold a blank, emit them up to
   and including the last blank, followed by an inserted LF. Keep the bytes
   after that blank and try `c` against them again.
4. Otherwise emit the pending bytes followed by an inserted LF, and keep `c`
   alone.

`fold_room` is the test of rule 2. The pending bytes have room when there are
fewer of them than `fold_effective width`, which is `width` for a positive
width and one at zero. So at zero an empty list still accepts a byte and a
nonempty one is full, which is the behavior at width one.

`fold_move` computes rules 2 to 4 for a byte that is not LF. Its result
`MkFoldMove segments next` holds the completed segments, without their LF,
and the next pending bytes. `fold_terminate` writes each completed segment
followed by an inserted LF. `byte_emit` and `byte_next` pass the LF test to
the two fields of the step, and `fold_emit` and `fold_final` walk the chunk
in the same way.

Rule 3 tries `c` again at most once. The bytes kept after the last blank hold
no blank, so the retry is rule 2 or rule 4. `move_retry` takes the result of
that room test, and keeps either the suffix with `c` appended or `c` alone.

```ken
fn fold_effective (width : Nat) : Nat =
  match width {
    Zero ↦ Suc Zero;
    Suc n ↦ Suc n
  }

fn fold_room (width : Nat) (pend : List UInt8) : Bool =
  lt_nat (length UInt8 pend) (fold_effective width)

fn fold_snoc (pend : List UInt8) (c : UInt8) : List UInt8 =
  list_append UInt8 pend (Cons UInt8 c (Nil UInt8))

const fold_lf : UInt8 = (10 : UInt8)

data FoldMove = MkFoldMove (List (List UInt8)) (List UInt8)

fn move_segments (m : FoldMove) : List (List UInt8) =
  match m {
    MkFoldMove segments next ↦ segments
  }

fn move_next (m : FoldMove) : List UInt8 =
  match m {
    MkFoldMove segments next ↦ next
  }

fn fold_move (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) : FoldMove =
  move_room at_blanks width pend c (fold_room width pend)

fn move_room
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (room : Bool)
    : FoldMove =
  match room {
    True ↦ MkFoldMove (Nil (List UInt8)) (fold_snoc pend c);
    False ↦ move_break width pend c (fold_split at_blanks pend)
  }

fn move_break (width : Nat) (pend : List UInt8) (c : UInt8) (cut : FoldCut) : FoldMove =
  match cut {
    CutNone ↦ MkFoldMove (Cons (List UInt8) pend (Nil (List UInt8))) (Cons UInt8 c (Nil UInt8));
    CutAt first more suffix ↦
      move_retry (Cons UInt8 first more) suffix c (fold_room width suffix)
  }

fn move_retry
      (emitted : List UInt8) (suffix : List UInt8) (c : UInt8) (room : Bool)
    : FoldMove =
  match room {
    True ↦ MkFoldMove (Cons (List UInt8) emitted (Nil (List UInt8))) (fold_snoc suffix c);
    False ↦
      MkFoldMove
        (Cons (List UInt8) emitted (Cons (List UInt8) suffix (Nil (List UInt8))))
        (Cons UInt8 c (Nil UInt8))
  }

fn fold_terminate (segments : List (List UInt8)) : List UInt8 =
  match segments {
    Nil ↦ Nil UInt8;
    Cons s rest ↦ list_append UInt8 s (Cons UInt8 fold_lf (fold_terminate rest))
  }

fn byte_emit
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (newline : Bool)
    : List UInt8 =
  match newline {
    True ↦ fold_snoc pend c;
    False ↦ fold_terminate (move_segments (fold_move at_blanks width pend c))
  }

fn byte_next
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (newline : Bool)
    : List UInt8 =
  match newline {
    True ↦ Nil UInt8;
    False ↦ move_next (fold_move at_blanks width pend c)
  }

fn fold_emit
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (xs : List UInt8)
    : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons c rest ↦
      list_append
        UInt8
        (byte_emit at_blanks width pend c (is_newline c))
        (fold_emit at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest)
  }

fn fold_final
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (xs : List UInt8)
    : List UInt8 =
  match xs {
    Nil ↦ pend;
    Cons c rest ↦
      fold_final at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest
  }
```

### Blank cuts

`blank_split` finds the last blank of the pending bytes. `CutAt first more
suffix` means that the bytes up to and including that blank are
`Cons first more` and the bytes after it are `suffix`; `CutNone` means there
is no blank. `blank_cons` adds one byte in front: a cut found in the rest of
the list stays where it is, so a later blank always wins. `fold_split` gives
`CutNone` without `at_blanks`. `cut_emit`, `cut_keep` and `cut_length` read
the emitted prefix, the kept suffix and the prefix length of a cut.

```ken
data FoldCut = CutNone | CutAt UInt8 (List UInt8) (List UInt8)

fn fold_split (at_blanks : Bool) (pend : List UInt8) : FoldCut =
  match at_blanks {
    True ↦ blank_split pend;
    False ↦ CutNone
  }

fn blank_split (pend : List UInt8) : FoldCut =
  match pend {
    Nil ↦ CutNone;
    Cons x rest ↦ blank_cons x rest (blank_split rest) (is_blank x)
  }

fn blank_cons (x : UInt8) (rest : List UInt8) (later : FoldCut) (blank : Bool) : FoldCut =
  match later {
    CutNone ↦
      match blank {
        True ↦ CutAt x (Nil UInt8) rest;
        False ↦ CutNone
      };
    CutAt first more suffix ↦ CutAt x (Cons UInt8 first more) suffix
  }

fn cut_emit (pend : List UInt8) (cut : FoldCut) : List UInt8 =
  match cut {
    CutNone ↦ pend;
    CutAt first more suffix ↦ Cons UInt8 first more
  }

fn cut_keep (cut : FoldCut) : List UInt8 =
  match cut {
    CutNone ↦ Nil UInt8;
    CutAt first more suffix ↦ suffix
  }

fn cut_length (width : Nat) (cut : FoldCut) : Nat =
  match cut {
    CutNone ↦ width;
    CutAt first more suffix ↦ Suc (length UInt8 more)
  }
```

### Segments and records

`fold_segments` is the same per-byte move over the contents of one line, with
no LF test: on a direct call, LF is an ordinary nonblank content byte. It
collects the completed segments and ends with the pending bytes as the last
segment, if there are any. `fold_line` starts it from no pending bytes.

`fold_join` joins segments with one inserted LF between consecutive ones.
`fold_record` folds one record: the record's content bytes are its non-LF
bytes, and its LF bytes are restored after the folded content. A record of
`split_lines` holds at most one LF, at its end, so this removes and restores
exactly its final LF if it has one. `records_out` folds each record in order
and concatenates the results.

```ken
fn fold_segments
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (line : List UInt8)
    : List (List UInt8) =
  match line {
    Nil ↦ fold_last pend;
    Cons c rest ↦
      list_append
        (List UInt8)
        (move_segments (fold_move at_blanks width pend c))
        (fold_segments at_blanks width (move_next (fold_move at_blanks width pend c)) rest)
  }

fn fold_last (pend : List UInt8) : List (List UInt8) =
  match pend {
    Nil ↦ Nil (List UInt8);
    Cons x rest ↦ Cons (List UInt8) (Cons UInt8 x rest) (Nil (List UInt8))
  }

fn fold_join (segments : List (List UInt8)) : List UInt8 =
  match segments {
    Nil ↦ Nil UInt8;
    Cons s rest ↦ list_append UInt8 s (join_rest rest)
  }

fn join_rest (segments : List (List UInt8)) : List UInt8 =
  match segments {
    Nil ↦ Nil UInt8;
    Cons s rest ↦ Cons UInt8 fold_lf (list_append UInt8 s (join_rest rest))
  }

fn fold_content (b : UInt8) : Bool = bool_not (is_newline b)

fn fold_record (at_blanks : Bool) (width : Nat) (entry : List UInt8) : List UInt8 =
  list_append
    UInt8
    (fold_join (fold_line at_blanks width (filter UInt8 fold_content entry)))
    (filter UInt8 is_newline entry)

fn records_out (at_blanks : Bool) (width : Nat) (records : List (List UInt8)) : List UInt8 =
  list_concat UInt8 (map (List UInt8) (List UInt8) (fold_record at_blanks width) records)
```

## Using it

A client reads its input in chunks, keeps `at_blanks` and `width` fixed,
writes each step's emissions, carries the state into the next step, and
writes `fold_finish` of the last state once at the end. For two reads,
`fold_chunked` turns the two steps into one step over the concatenation, and
`fold_stream` identifies that step's output with `fold_list`.

```ken example
fn fold_example_bytes (step : FoldStep) : List UInt8 =
  match step {
    MkFoldStep emitted next ↦ emitted
  }

fn fold_example_state (step : FoldStep) : FoldState =
  match step {
    MkFoldStep emitted next ↦ next
  }

fn fold_example_output (step : FoldStep) : List UInt8 =
  list_append UInt8 (fold_example_bytes step) (fold_finish (fold_example_state step))

fn fold_example_reads
      (at_blanks : Bool) (width : Nat) (a : List UInt8) (b : List UInt8)
    : FoldStep =
  MkFoldStep
    (list_append
      UInt8
      (fold_example_bytes (fold_step at_blanks width fold_start a))
      (fold_example_bytes
        (fold_step
          at_blanks
          width
          (fold_example_state (fold_step at_blanks width fold_start a))
          b)))
    (fold_example_state
      (fold_step
        at_blanks
        width
        (fold_example_state (fold_step at_blanks width fold_start a))
        b))

theorem fold_example_two_reads
      (at_blanks : Bool) (width : Nat) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (fold_example_output (fold_example_reads at_blanks width a b))
        (fold_list at_blanks width (list_append UInt8 a b)) =
  trans
    (List UInt8)
    (fold_example_output (fold_example_reads at_blanks width a b))
    (fold_example_output (fold_step at_blanks width fold_start (list_append UInt8 a b)))
    (fold_list at_blanks width (list_append UInt8 a b))
    (cong
      FoldStep
      (List UInt8)
      (fold_example_reads at_blanks width a b)
      (fold_step at_blanks width fold_start (list_append UInt8 a b))
      fold_example_output
      (sym
        FoldStep
        (fold_step at_blanks width fold_start (list_append UInt8 a b))
        (fold_example_reads at_blanks width a b)
        (fold_chunked at_blanks width fold_start a b)))
    (fold_stream at_blanks width (list_append UInt8 a b))
```

## Laws & proofs

The package proves the six theorems of §79.3 in Ken. None of the proofs
case-splits on a byte comparison, a room test or a cut. Each passes the
computed value to a lemma that splits on its argument (see
[Design notes](#design-notes)).

### Helpers in the law statements

These are the private helpers that the §79.3 statements name. `fold_cut` is
one past the zero-based position of the last blank among the first `width`
bytes, or `width` without `at_blanks` or without such a blank. It scans from
the left with `blank_end` and does not use `blank_split`, so `fold_maximal`
compares the operation with an independent statement of the cut. `fold_drop`
discards up to `n` bytes. The others are as §79.3 writes them.

```ken
fn fold_nonempty (line : List UInt8) : Bool =
  match line {
    Nil ↦ False;
    Cons x rest ↦ True
  }

fn fold_cut (at_blanks : Bool) (width : Nat) (line : List UInt8) : Nat =
  match at_blanks {
    True ↦ blank_end width Zero (take UInt8 width line);
    False ↦ width
  }

fn blank_end (found : Nat) (seen : Nat) (xs : List UInt8) : Nat =
  match xs {
    Nil ↦ found;
    Cons x rest ↦ blank_end (blank_pick (Suc seen) found (is_blank x)) (Suc seen) rest
  }

fn blank_pick (here : Nat) (found : Nat) (blank : Bool) : Nat =
  match blank {
    True ↦ here;
    False ↦ found
  }

fn fold_drop (n : Nat) (line : List UInt8) : List UInt8 =
  match n {
    Zero ↦ line;
    Suc m ↦
      match line {
        Nil ↦ Nil UInt8;
        Cons x rest ↦ fold_drop m rest
      }
  }

fn fold_join_steps
      (at_blanks : Bool) (width : Nat) (s : FoldState) (a : List UInt8) (b : List UInt8)
    : FoldStep =
  match fold_step at_blanks width s a {
    MkFoldStep e1 s1 ↦
      match fold_step at_blanks width s1 b {
        MkFoldStep e2 s2 ↦ MkFoldStep (list_append UInt8 e1 e2) s2
      }
  }

fn fold_emissions (step : FoldStep) : List UInt8 =
  match step {
    MkFoldStep emitted next ↦ emitted
  }

fn fold_next (step : FoldStep) : FoldState =
  match step {
    MkFoldStep emitted next ↦ next
  }

fn fold_pending (s : FoldState) : List UInt8 =
  match s {
    MkFoldState pend ↦ pend
  }
```

### The six laws

These are the six theorems of §79.3, in its order. `fold_erase` rests on
`segments_erase` and `move_erase`. `fold_fits` rests on `segments_gather`.
`fold_maximal` rests on `maximal_parts`, `segments_break`, `cut_take`,
`cut_drop` and `cut_matches`. `fold_chunked` rests on `emit_append` and
`final_append`. `fold_stream` rests on `stream_meaning`, `meaning_cut` and
`records_meaning`. `fold_bounded` rests on `final_reach` and `final_clean`.
The subsections after this one prove those lemmas.

```ken
pub theorem fold_erase
      (at_blanks : Bool) (width : Nat) (line : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (fold_line at_blanks width line)) line =
  segments_erase at_blanks width line (Nil UInt8)

pub theorem fold_fits
      (at_blanks : Bool)
      (width : Nat)
      (line : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
      (nonempty : IsTrue (fold_nonempty line))
      (fits : IsTrue (leq_nat (length UInt8 line) width))
    : Equal
        (List (List UInt8))
        (fold_line at_blanks width line)
        (Cons (List UInt8) line (Nil (List UInt8))) =
  fits_at at_blanks width line positive nonempty fits

pub theorem fold_maximal
      (at_blanks : Bool)
      (width : Nat)
      (line : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
      (wide : IsTrue (lt_nat width (length UInt8 line)))
    : Equal
        (List (List UInt8))
        (fold_line at_blanks width line)
        (Cons
          (List UInt8)
          (take UInt8 (fold_cut at_blanks width line) line)
          (fold_line at_blanks width (fold_drop (fold_cut at_blanks width line) line))) =
  J
    (λk _.
      Equal
        (List (List UInt8))
        (fold_line at_blanks width line)
        (line_after at_blanks width (take UInt8 k line) (fold_drop k line)))
    (maximal_at at_blanks width line positive wide)
    (cut_matches at_blanks width line)

pub theorem fold_chunked
      (at_blanks : Bool) (width : Nat) (s : FoldState) (a : List UInt8) (b : List UInt8)
    : Equal FoldStep
        (fold_step at_blanks width s (list_append UInt8 a b))
        (fold_join_steps at_blanks width s a b) =
  match s {
    MkFoldState pend ↦
      trans
        FoldStep
        (MkFoldStep
          (fold_emit at_blanks width pend (list_append UInt8 a b))
          (MkFoldState (fold_final at_blanks width pend (list_append UInt8 a b))))
        (MkFoldStep
          (list_append
            UInt8
            (fold_emit at_blanks width pend a)
            (fold_emit at_blanks width (fold_final at_blanks width pend a) b))
          (MkFoldState (fold_final at_blanks width pend (list_append UInt8 a b))))
        (MkFoldStep
          (list_append
            UInt8
            (fold_emit at_blanks width pend a)
            (fold_emit at_blanks width (fold_final at_blanks width pend a) b))
          (MkFoldState (fold_final at_blanks width (fold_final at_blanks width pend a) b)))
        (cong
          (List UInt8)
          FoldStep
          (fold_emit at_blanks width pend (list_append UInt8 a b))
          (list_append
            UInt8
            (fold_emit at_blanks width pend a)
            (fold_emit at_blanks width (fold_final at_blanks width pend a) b))
          (λe.
            MkFoldStep
              e
              (MkFoldState (fold_final at_blanks width pend (list_append UInt8 a b))))
          (sym
            (List UInt8)
            (list_append
              UInt8
              (fold_emit at_blanks width pend a)
              (fold_emit at_blanks width (fold_final at_blanks width pend a) b))
            (fold_emit at_blanks width pend (list_append UInt8 a b))
            (emit_append at_blanks width pend a b)))
        (cong
          (List UInt8)
          FoldStep
          (fold_final at_blanks width pend (list_append UInt8 a b))
          (fold_final at_blanks width (fold_final at_blanks width pend a) b)
          (λt.
            MkFoldStep
              (list_append
                UInt8
                (fold_emit at_blanks width pend a)
                (fold_emit at_blanks width (fold_final at_blanks width pend a) b))
              (MkFoldState t))
          (final_append at_blanks width pend a b))
  }

pub theorem fold_stream
      (at_blanks : Bool) (width : Nat) (xs : List UInt8)
    : Equal
        (List UInt8)
        (list_append
          UInt8
          (fold_emissions (fold_step at_blanks width fold_start xs))
          (fold_finish (fold_next (fold_step at_blanks width fold_start xs))))
        (fold_list at_blanks width xs) =
  trans
    (List UInt8)
    (fold_flow at_blanks width (Nil UInt8) xs)
    (fold_meaning at_blanks width (Nil UInt8) xs)
    (fold_list at_blanks width xs)
    (stream_meaning at_blanks width xs (Nil UInt8) Proved)
    (sym
      (List UInt8)
      (fold_list at_blanks width xs)
      (fold_meaning at_blanks width (Nil UInt8) xs)
      (trans
        (List UInt8)
        (records_out at_blanks width (split_lines xs))
        (records_out at_blanks width (prefix_records (Nil UInt8) (split_lines xs)))
        (fold_meaning at_blanks width (Nil UInt8) xs)
        (cong
          (List (List UInt8))
          (List UInt8)
          (split_lines xs)
          (prefix_records (Nil UInt8) (split_lines xs))
          (records_out at_blanks width)
          (sym
            (List (List UInt8))
            (prefix_records (Nil UInt8) (split_lines xs))
            (split_lines xs)
            (prefix_nil (split_lines xs))))
        (records_meaning at_blanks width xs (Nil UInt8) Proved Proved)))

pub theorem fold_bounded
      (at_blanks : Bool) (width : Nat) (xs : List UInt8) (positive : IsTrue (lt_nat Zero width))
    : (held : IsTrue
        (leq_nat
          (length UInt8 (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
          width))
      × Equal
        (List UInt8)
        (filter
          UInt8
          is_newline
          (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
        (Nil UInt8) =
  bounded_at at_blanks width xs positive
```

### List and length facts

These are facts about `list_append`, `take`, `fold_drop` and the length
order. The room test compares a length with the effective width, and these
lemmas carry that comparison through appends and cuts.

```ken
theorem append_assoc
      (xs : List UInt8) (ys : List UInt8) (zs : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (list_append UInt8 xs ys) zs)
        (list_append UInt8 xs (list_append UInt8 ys zs)) =
  (proof assoc for list_append) UInt8 xs ys zs

theorem append_nil
      (xs : List UInt8)
    : Equal (List UInt8) (list_append UInt8 xs (Nil UInt8)) xs =
  (proof right_unit for list_append) UInt8 xs

fn append_tail (tail : List UInt8) (front : List UInt8) : List UInt8 =
  list_append UInt8 front tail

theorem fits_room
      (acc : List UInt8) (c : UInt8) (p : List UInt8) (n : Nat)
    : IsTrue (leq_nat (length UInt8 (list_append UInt8 acc (Cons UInt8 c p))) n)
      → IsTrue (lt_nat (length UInt8 acc) n) =
  match acc {
    Nil ↦
      match n {
        Zero ↦ λh. absurd h;
        Suc n2 ↦ λh. Proved
      };
    Cons a rest ↦
      match n {
        Zero ↦ λh. absurd h;
        Suc n2 ↦ λh. fits_room rest c p n2 h
      }
  }

theorem suffix_fits
      (pre : List UInt8) (suf : List UInt8) (n : Nat)
    : IsTrue (leq_nat (length UInt8 (list_append UInt8 pre suf)) n)
      → IsTrue (leq_nat (length UInt8 suf) n) =
  match pre {
    Nil ↦ λh. h;
    Cons x rest ↦
      match n {
        Zero ↦ λh. absurd h;
        Suc n2 ↦ λh. leq_nat_weaken_right (length UInt8 suf) n2 (suffix_fits rest suf n2 h)
      }
  }

theorem keep_room
      (first : UInt8) (more : List UInt8) (suf : List UInt8) (n : Nat)
    : IsTrue (leq_nat (length UInt8 (Cons UInt8 first (list_append UInt8 more suf))) n)
      → IsTrue (lt_nat (length UInt8 suf) n) =
  match n {
    Zero ↦ λh. absurd h;
    Suc n2 ↦
      λh.
        (proof from_leq_suc for lt_nat) (length UInt8 suf) (Suc n2) (suffix_fits more suf n2 h)
  }

theorem snoc_fits
      (xs : List UInt8) (c : UInt8) (n : Nat)
    : IsTrue (lt_nat (length UInt8 xs) n) → IsTrue (leq_nat (length UInt8 (fold_snoc xs c)) n) =
  match xs {
    Nil ↦
      match n {
        Zero ↦ λh. absurd h;
        Suc n2 ↦ λh. Proved
      };
    Cons x rest ↦
      match n {
        Zero ↦ λh. absurd h;
        Suc n2 ↦ λh. snoc_fits rest c n2 h
      }
  }

theorem single_fits
      (width : Nat) (c : UInt8)
    : IsTrue (leq_nat (length UInt8 (Cons UInt8 c (Nil UInt8))) (fold_effective width)) =
  match width {
    Zero ↦ Proved;
    Suc n ↦ Proved
  }

theorem snoc_nonempty (xs : List UInt8) (c : UInt8) : IsTrue (fold_nonempty (fold_snoc xs c)) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦ Proved
  }

theorem take_full
      (n : Nat) (p : List UInt8) (r : List UInt8)
    : IsTrue (leq_nat (length UInt8 p) n)
      → Equal Bool (lt_nat (length UInt8 p) n) False
      → Equal (List UInt8) (take UInt8 n (list_append UInt8 p r)) p =
  match p {
    Nil ↦
      match n {
        Zero ↦ λfits. λfull. Proved;
        Suc m ↦ λfits. λfull. absurd full
      };
    Cons x rest ↦
      match n {
        Zero ↦ λfits. λfull. absurd fits;
        Suc m ↦
          λfits.
            λfull.
              cong
                (List UInt8)
                (List UInt8)
                (take UInt8 m (list_append UInt8 rest r))
                rest
                (Cons UInt8 x)
                (take_full m rest r fits full)
      }
  }

theorem drop_full
      (n : Nat) (p : List UInt8) (r : List UInt8)
    : IsTrue (leq_nat (length UInt8 p) n)
      → Equal Bool (lt_nat (length UInt8 p) n) False
      → Equal (List UInt8) (fold_drop n (list_append UInt8 p r)) r =
  match p {
    Nil ↦
      match n {
        Zero ↦ λfits. λfull. Refl;
        Suc m ↦ λfits. λfull. absurd full
      };
    Cons x rest ↦
      match n {
        Zero ↦ λfits. λfull. absurd fits;
        Suc m ↦ λfits. λfull. drop_full m rest r fits full
      }
  }

theorem take_prefix
      (xs : List UInt8) (ys : List UInt8)
    : Equal (List UInt8) (take UInt8 (length UInt8 xs) (list_append UInt8 xs ys)) xs =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong
        (List UInt8)
        (List UInt8)
        (take UInt8 (length UInt8 rest) (list_append UInt8 rest ys))
        rest
        (Cons UInt8 x)
        (take_prefix rest ys)
  }

theorem drop_prefix
      (xs : List UInt8) (ys : List UInt8)
    : Equal (List UInt8) (fold_drop (length UInt8 xs) (list_append UInt8 xs ys)) ys =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦ drop_prefix rest ys
  }

theorem take_fits
      (n : Nat) (xs : List UInt8)
    : IsTrue (leq_nat (length UInt8 (take UInt8 n xs)) n) =
  match n {
    Zero ↦ Proved;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons x rest ↦ take_fits m rest
      }
  }

theorem take_no_room
      (n : Nat) (xs : List UInt8)
    : IsTrue (lt_nat n (length UInt8 xs))
      → Equal Bool (lt_nat (length UInt8 (take UInt8 n xs)) n) False =
  match n {
    Zero ↦ λwide. Proved;
    Suc m ↦
      match xs {
        Nil ↦ λwide. absurd wide;
        Cons x rest ↦ λwide. take_no_room m rest wide
      }
  }

theorem take_drop
      (n : Nat) (xs : List UInt8)
    : Equal (List UInt8) (list_append UInt8 (take UInt8 n xs) (fold_drop n xs)) xs =
  match n {
    Zero ↦ Refl;
    Suc m ↦
      match xs {
        Nil ↦ Proved;
        Cons x rest ↦
          cong
            (List UInt8)
            (List UInt8)
            (list_append UInt8 (take UInt8 m rest) (fold_drop m rest))
            rest
            (Cons UInt8 x)
            (take_drop m rest)
      }
  }

theorem drop_nonempty
      (n : Nat) (xs : List UInt8)
    : IsTrue (lt_nat n (length UInt8 xs)) → IsTrue (fold_nonempty (fold_drop n xs)) =
  match n {
    Zero ↦
      match xs {
        Nil ↦ λwide. absurd wide;
        Cons x rest ↦ λwide. Proved
      };
    Suc m ↦
      match xs {
        Nil ↦ λwide. absurd wide;
        Cons x rest ↦ λwide. drop_nonempty m rest wide
      }
  }

theorem concat_append
      (us : List (List UInt8)) (vs : List (List UInt8))
    : Equal
        (List UInt8)
        (list_concat UInt8 (list_append (List UInt8) us vs))
        (list_append UInt8 (list_concat UInt8 us) (list_concat UInt8 vs)) =
  match us {
    Nil ↦ Refl;
    Cons u rest ↦
      trans
        (List UInt8)
        (list_append UInt8 u (list_concat UInt8 (list_append (List UInt8) rest vs)))
        (list_append
          UInt8
          u
          (list_append UInt8 (list_concat UInt8 rest) (list_concat UInt8 vs)))
        (list_append
          UInt8
          (list_append UInt8 u (list_concat UInt8 rest))
          (list_concat UInt8 vs))
        (cong
          (List UInt8)
          (List UInt8)
          (list_concat UInt8 (list_append (List UInt8) rest vs))
          (list_append UInt8 (list_concat UInt8 rest) (list_concat UInt8 vs))
          (list_append UInt8 u)
          (concat_append rest vs))
        (sym
          (List UInt8)
          (list_append
            UInt8
            (list_append UInt8 u (list_concat UInt8 rest))
            (list_concat UInt8 vs))
          (list_append
            UInt8
            u
            (list_append UInt8 (list_concat UInt8 rest) (list_concat UInt8 vs)))
          (append_assoc u (list_concat UInt8 rest) (list_concat UInt8 vs)))
  }
```

### One pending move

`cut_covers pend cut` states that a cut splits `pend`: the emitted prefix and
the kept suffix concatenate back to it. `split_covers` proves it for every
cut the step computes. `room_move` and `break_move` give the move in each
case. When the pending bytes fit within the effective width, a break emits
one segment and keeps the suffix with `c` appended, because the suffix after
a nonempty prefix has room. `keep_fits` proves that the kept bytes then fit
again, and `move_erase` that a move loses no byte.

```ken
fn cut_covers (pend : List UInt8) (cut : FoldCut) : Prop =
  match cut {
    CutNone ↦ Equal Bool True True;
    CutAt first more suffix ↦
      Equal (List UInt8) (Cons UInt8 first (list_append UInt8 more suffix)) pend
  }

theorem split_covers
      (at_blanks : Bool) (pend : List UInt8)
    : cut_covers pend (fold_split at_blanks pend) =
  match at_blanks {
    True ↦ blank_covers pend;
    False ↦ Proved
  }

theorem blank_covers (pend : List UInt8) : cut_covers pend (blank_split pend) =
  match pend {
    Nil ↦ Proved;
    Cons x rest ↦ cons_covers x rest (blank_split rest) (is_blank x) (blank_covers rest)
  }

theorem cons_covers
      (x : UInt8) (rest : List UInt8) (later : FoldCut) (blank : Bool)
    : cut_covers rest later → cut_covers (Cons UInt8 x rest) (blank_cons x rest later blank) =
  match later {
    CutNone ↦
      match blank {
        True ↦ λh. Refl;
        False ↦ λh. Proved
      };
    CutAt first more suffix ↦
      λh.
        cong
          (List UInt8)
          (List UInt8)
          (Cons UInt8 first (list_append UInt8 more suffix))
          rest
          (Cons UInt8 x)
          h
  }

theorem cover_fits
      (width : Nat)
      (first : UInt8)
      (more : List UInt8)
      (suffix : List UInt8)
      (pend : List UInt8)
      (cover : Equal (List UInt8) (Cons UInt8 first (list_append UInt8 more suffix)) pend)
      (reach : IsTrue (leq_nat (length UInt8 pend) (fold_effective width)))
    : IsTrue (lt_nat (length UInt8 suffix) (fold_effective width)) =
  keep_room
    first
    more
    suffix
    (fold_effective width)
    (J
      (λq _. IsTrue (leq_nat (length UInt8 q) (fold_effective width)))
      reach
      (sym (List UInt8) (Cons UInt8 first (list_append UInt8 more suffix)) pend cover))

theorem room_move
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (room : Bool)
    : Equal Bool room True
      → Equal FoldMove
        (move_room at_blanks width pend c room)
        (MkFoldMove (Nil (List UInt8)) (fold_snoc pend c)) =
  match room {
    True ↦ λh. Refl;
    False ↦ λh. absurd h
  }

theorem retry_move
      (emitted : List UInt8) (suffix : List UInt8) (c : UInt8) (room : Bool)
    : Equal Bool room True
      → Equal FoldMove
        (move_retry emitted suffix c room)
        (MkFoldMove (Cons (List UInt8) emitted (Nil (List UInt8))) (fold_snoc suffix c)) =
  match room {
    True ↦ λh. Refl;
    False ↦ λh. absurd h
  }

theorem break_move
      (width : Nat) (pend : List UInt8) (c : UInt8) (cut : FoldCut)
    : cut_covers pend cut
      → IsTrue (leq_nat (length UInt8 pend) (fold_effective width))
      → Equal FoldMove
        (move_break width pend c cut)
        (MkFoldMove
          (Cons (List UInt8) (cut_emit pend cut) (Nil (List UInt8)))
          (fold_snoc (cut_keep cut) c)) =
  match cut {
    CutNone ↦ λcover. λreach. Refl;
    CutAt first more suffix ↦
      λcover.
        λreach.
          retry_move
            (Cons UInt8 first more)
            suffix
            c
            (fold_room width suffix)
            (cover_fits width first more suffix pend cover reach)
  }

theorem keep_fits
      (width : Nat) (pend : List UInt8) (c : UInt8) (cut : FoldCut)
    : cut_covers pend cut
      → IsTrue (leq_nat (length UInt8 pend) (fold_effective width))
      → IsTrue (leq_nat (length UInt8 (fold_snoc (cut_keep cut) c)) (fold_effective width)) =
  match cut {
    CutNone ↦ λcover. λreach. single_fits width c;
    CutAt first more suffix ↦
      λcover.
        λreach.
          snoc_fits
            suffix
            c
            (fold_effective width)
            (cover_fits width first more suffix pend cover reach)
  }

fn move_flat (m : FoldMove) : List UInt8 =
  list_append UInt8 (list_concat UInt8 (move_segments m)) (move_next m)

theorem move_erase
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (room : Bool)
    : Equal
        (List UInt8)
        (move_flat (move_room at_blanks width pend c room))
        (fold_snoc pend c) =
  match room {
    True ↦ Refl;
    False ↦ break_erase width pend c (fold_split at_blanks pend) (split_covers at_blanks pend)
  }

theorem break_erase
      (width : Nat) (pend : List UInt8) (c : UInt8) (cut : FoldCut)
    : cut_covers pend cut
      → Equal (List UInt8) (move_flat (move_break width pend c cut)) (fold_snoc pend c) =
  match cut {
    CutNone ↦
      λcover.
        cong
          (List UInt8)
          (List UInt8)
          (list_append UInt8 pend (Nil UInt8))
          pend
          (append_tail (Cons UInt8 c (Nil UInt8)))
          (append_nil pend);
    CutAt first more suffix ↦
      λcover.
        J
          (λz _.
            Equal
              (List UInt8)
              (move_flat (move_retry (Cons UInt8 first more) suffix c (fold_room width suffix)))
              (fold_snoc z c))
          (retry_erase (Cons UInt8 first more) suffix c (fold_room width suffix))
          cover
  }

theorem retry_erase
      (emitted : List UInt8) (suffix : List UInt8) (c : UInt8) (room : Bool)
    : Equal
        (List UInt8)
        (move_flat (move_retry emitted suffix c room))
        (fold_snoc (list_append UInt8 emitted suffix) c) =
  match room {
    True ↦
      trans
        (List UInt8)
        (list_append UInt8 (list_append UInt8 emitted (Nil UInt8)) (fold_snoc suffix c))
        (list_append UInt8 emitted (fold_snoc suffix c))
        (fold_snoc (list_append UInt8 emitted suffix) c)
        (cong
          (List UInt8)
          (List UInt8)
          (list_append UInt8 emitted (Nil UInt8))
          emitted
          (append_tail (fold_snoc suffix c))
          (append_nil emitted))
        (sym
          (List UInt8)
          (fold_snoc (list_append UInt8 emitted suffix) c)
          (list_append UInt8 emitted (fold_snoc suffix c))
          (append_assoc emitted suffix (Cons UInt8 c (Nil UInt8))));
    False ↦
      cong
        (List UInt8)
        (List UInt8)
        (list_append UInt8 emitted (list_append UInt8 suffix (Nil UInt8)))
        (list_append UInt8 emitted suffix)
        (append_tail (Cons UInt8 c (Nil UInt8)))
        (cong
          (List UInt8)
          (List UInt8)
          (list_append UInt8 suffix (Nil UInt8))
          suffix
          (list_append UInt8 emitted)
          (append_nil suffix))
  }
```

### Concatenation and fitting lines

`segments_erase` proves that the segments from any pending bytes concatenate
to those bytes followed by the line, which gives `fold_erase`.
`segments_gather` proves that bytes which fit can be moved from the line into
the pending bytes without changing the segments, which gives `line_fits` and
`fold_fits`. `segments_break` gives the segments after a full pending list.

```ken
fn segments_after
      (at_blanks : Bool) (width : Nat) (rest : List UInt8) (m : FoldMove)
    : List (List UInt8) =
  list_append (List UInt8) (move_segments m) (fold_segments at_blanks width (move_next m) rest)

fn segments_from
      (at_blanks : Bool) (width : Nat) (rest : List UInt8) (pend : List UInt8)
    : List (List UInt8) =
  fold_segments at_blanks width pend rest

fn line_after
      (at_blanks : Bool) (width : Nat) (head : List UInt8) (rest : List UInt8)
    : List (List UInt8) =
  Cons (List UInt8) head (fold_line at_blanks width rest)

theorem segments_gather
      (at_blanks : Bool) (width : Nat) (p : List UInt8) (acc : List UInt8) (r : List UInt8)
    : IsTrue (leq_nat (length UInt8 (list_append UInt8 acc p)) (fold_effective width))
      → Equal
        (List (List UInt8))
        (fold_segments at_blanks width acc (list_append UInt8 p r))
        (fold_segments at_blanks width (list_append UInt8 acc p) r) =
  match p {
    Nil ↦
      λfits.
        cong
          (List UInt8)
          (List (List UInt8))
          acc
          (list_append UInt8 acc (Nil UInt8))
          (segments_from at_blanks width r)
          (sym (List UInt8) (list_append UInt8 acc (Nil UInt8)) acc (append_nil acc));
    Cons c rest ↦
      λfits.
        trans
          (List (List UInt8))
          (fold_segments at_blanks width acc (Cons UInt8 c (list_append UInt8 rest r)))
          (fold_segments at_blanks width (fold_snoc acc c) (list_append UInt8 rest r))
          (fold_segments at_blanks width (list_append UInt8 acc (Cons UInt8 c rest)) r)
          (cong
            FoldMove
            (List (List UInt8))
            (fold_move at_blanks width acc c)
            (MkFoldMove (Nil (List UInt8)) (fold_snoc acc c))
            (segments_after at_blanks width (list_append UInt8 rest r))
            (room_move
              at_blanks
              width
              acc
              c
              (fold_room width acc)
              (fits_room acc c rest (fold_effective width) fits)))
          (trans
            (List (List UInt8))
            (fold_segments at_blanks width (fold_snoc acc c) (list_append UInt8 rest r))
            (fold_segments at_blanks width (list_append UInt8 (fold_snoc acc c) rest) r)
            (fold_segments at_blanks width (list_append UInt8 acc (Cons UInt8 c rest)) r)
            (segments_gather
              at_blanks
              width
              rest
              (fold_snoc acc c)
              r
              (J
                (λq _. IsTrue (leq_nat (length UInt8 q) (fold_effective width)))
                fits
                (sym
                  (List UInt8)
                  (list_append UInt8 (fold_snoc acc c) rest)
                  (list_append UInt8 acc (Cons UInt8 c rest))
                  (append_assoc acc (Cons UInt8 c (Nil UInt8)) rest))))
            (cong
              (List UInt8)
              (List (List UInt8))
              (list_append UInt8 (fold_snoc acc c) rest)
              (list_append UInt8 acc (Cons UInt8 c rest))
              (segments_from at_blanks width r)
              (append_assoc acc (Cons UInt8 c (Nil UInt8)) rest)))
  }

theorem line_fits
      (at_blanks : Bool)
      (width : Nat)
      (p : List UInt8)
      (fits : IsTrue (leq_nat (length UInt8 p) (fold_effective width)))
    : Equal (List (List UInt8)) (fold_line at_blanks width p) (fold_last p) =
  trans
    (List (List UInt8))
    (fold_segments at_blanks width (Nil UInt8) p)
    (fold_segments at_blanks width (Nil UInt8) (list_append UInt8 p (Nil UInt8)))
    (fold_last p)
    (cong
      (List UInt8)
      (List (List UInt8))
      p
      (list_append UInt8 p (Nil UInt8))
      (fold_segments at_blanks width (Nil UInt8))
      (sym (List UInt8) (list_append UInt8 p (Nil UInt8)) p (append_nil p)))
    (segments_gather at_blanks width p (Nil UInt8) (Nil UInt8) fits)

theorem join_last (p : List UInt8) : Equal (List UInt8) (fold_join (fold_last p)) p =
  match p {
    Nil ↦ Proved;
    Cons x rest ↦ append_nil (Cons UInt8 x rest)
  }

theorem join_fits
      (at_blanks : Bool)
      (width : Nat)
      (p : List UInt8)
      (fits : IsTrue (leq_nat (length UInt8 p) (fold_effective width)))
    : Equal (List UInt8) (fold_join (fold_line at_blanks width p)) p =
  trans
    (List UInt8)
    (fold_join (fold_line at_blanks width p))
    (fold_join (fold_last p))
    p
    (cong
      (List (List UInt8))
      (List UInt8)
      (fold_line at_blanks width p)
      (fold_last p)
      fold_join
      (line_fits at_blanks width p fits))
    (join_last p)

theorem segments_break
      (at_blanks : Bool)
      (width : Nat)
      (p : List UInt8)
      (c : UInt8)
      (q : List UInt8)
      (reach : IsTrue (leq_nat (length UInt8 p) (fold_effective width)))
      (full : Equal Bool (fold_room width p) False)
    : Equal
        (List (List UInt8))
        (fold_segments at_blanks width p (Cons UInt8 c q))
        (line_after
          at_blanks
          width
          (cut_emit p (fold_split at_blanks p))
          (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q))) =
  J
    (λr _.
      Equal
        (List (List UInt8))
        (segments_after at_blanks width q (move_room at_blanks width p c r))
        (line_after
          at_blanks
          width
          (cut_emit p (fold_split at_blanks p))
          (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q))))
    (trans
      (List (List UInt8))
      (segments_after at_blanks width q (move_break width p c (fold_split at_blanks p)))
      (Cons
        (List UInt8)
        (cut_emit p (fold_split at_blanks p))
        (fold_segments at_blanks width (fold_snoc (cut_keep (fold_split at_blanks p)) c) q))
      (line_after
        at_blanks
        width
        (cut_emit p (fold_split at_blanks p))
        (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
      (cong
        FoldMove
        (List (List UInt8))
        (move_break width p c (fold_split at_blanks p))
        (MkFoldMove
          (Cons (List UInt8) (cut_emit p (fold_split at_blanks p)) (Nil (List UInt8)))
          (fold_snoc (cut_keep (fold_split at_blanks p)) c))
        (segments_after at_blanks width q)
        (break_move width p c (fold_split at_blanks p) (split_covers at_blanks p) reach))
      (cong
        (List (List UInt8))
        (List (List UInt8))
        (fold_segments at_blanks width (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)
        (fold_line
          at_blanks
          width
          (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
        (Cons (List UInt8) (cut_emit p (fold_split at_blanks p)))
        (sym
          (List (List UInt8))
          (fold_line
            at_blanks
            width
            (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
          (fold_segments at_blanks width (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)
          (trans
            (List (List UInt8))
            (fold_segments
              at_blanks
              width
              (Nil UInt8)
              (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
            (fold_segments
              at_blanks
              width
              (Nil UInt8)
              (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q))
            (fold_segments at_blanks width (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)
            (cong
              (List UInt8)
              (List (List UInt8))
              (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q))
              (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)
              (fold_segments at_blanks width (Nil UInt8))
              (sym
                (List UInt8)
                (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)
                (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q))
                (append_assoc
                  (cut_keep (fold_split at_blanks p))
                  (Cons UInt8 c (Nil UInt8))
                  q)))
            (segments_gather
              at_blanks
              width
              (fold_snoc (cut_keep (fold_split at_blanks p)) c)
              (Nil UInt8)
              q
              (keep_fits
                width
                p
                c
                (fold_split at_blanks p)
                (split_covers at_blanks p)
                reach))))))
    (sym Bool (fold_room width p) False full)

theorem segments_erase
      (at_blanks : Bool) (width : Nat) (line : List UInt8) (p : List UInt8)
    : Equal
        (List UInt8)
        (list_concat UInt8 (fold_segments at_blanks width p line))
        (list_append UInt8 p line) =
  match line {
    Nil ↦ last_erase p;
    Cons c rest ↦
      trans
        (List UInt8)
        (list_concat
          UInt8
          (list_append
            (List UInt8)
            (move_segments (fold_move at_blanks width p c))
            (fold_segments at_blanks width (move_next (fold_move at_blanks width p c)) rest)))
        (list_append
          UInt8
          (list_concat UInt8 (move_segments (fold_move at_blanks width p c)))
          (list_append UInt8 (move_next (fold_move at_blanks width p c)) rest))
        (list_append UInt8 p (Cons UInt8 c rest))
        (trans
          (List UInt8)
          (list_concat
            UInt8
            (list_append
              (List UInt8)
              (move_segments (fold_move at_blanks width p c))
              (fold_segments at_blanks width (move_next (fold_move at_blanks width p c)) rest)))
          (list_append
            UInt8
            (list_concat UInt8 (move_segments (fold_move at_blanks width p c)))
            (list_concat
              UInt8
              (fold_segments at_blanks width (move_next (fold_move at_blanks width p c)) rest)))
          (list_append
            UInt8
            (list_concat UInt8 (move_segments (fold_move at_blanks width p c)))
            (list_append UInt8 (move_next (fold_move at_blanks width p c)) rest))
          (concat_append
            (move_segments (fold_move at_blanks width p c))
            (fold_segments at_blanks width (move_next (fold_move at_blanks width p c)) rest))
          (cong
            (List UInt8)
            (List UInt8)
            (list_concat
              UInt8
              (fold_segments at_blanks width (move_next (fold_move at_blanks width p c)) rest))
            (list_append UInt8 (move_next (fold_move at_blanks width p c)) rest)
            (list_append
              UInt8
              (list_concat UInt8 (move_segments (fold_move at_blanks width p c))))
            (segments_erase at_blanks width rest (move_next (fold_move at_blanks width p c)))))
        (trans
          (List UInt8)
          (list_append
            UInt8
            (list_concat UInt8 (move_segments (fold_move at_blanks width p c)))
            (list_append UInt8 (move_next (fold_move at_blanks width p c)) rest))
          (list_append UInt8 (move_flat (fold_move at_blanks width p c)) rest)
          (list_append UInt8 p (Cons UInt8 c rest))
          (sym
            (List UInt8)
            (list_append UInt8 (move_flat (fold_move at_blanks width p c)) rest)
            (list_append
              UInt8
              (list_concat UInt8 (move_segments (fold_move at_blanks width p c)))
              (list_append UInt8 (move_next (fold_move at_blanks width p c)) rest))
            (append_assoc
              (list_concat UInt8 (move_segments (fold_move at_blanks width p c)))
              (move_next (fold_move at_blanks width p c))
              rest))
          (trans
            (List UInt8)
            (list_append UInt8 (move_flat (fold_move at_blanks width p c)) rest)
            (list_append UInt8 (fold_snoc p c) rest)
            (list_append UInt8 p (Cons UInt8 c rest))
            (cong
              (List UInt8)
              (List UInt8)
              (move_flat (fold_move at_blanks width p c))
              (fold_snoc p c)
              (append_tail rest)
              (move_erase at_blanks width p c (fold_room width p)))
            (append_assoc p (Cons UInt8 c (Nil UInt8)) rest)))
  }

theorem last_erase
      (p : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (fold_last p)) (list_append UInt8 p (Nil UInt8)) =
  match p {
    Nil ↦ Proved;
    Cons x rest ↦ Refl
  }

theorem fits_at
      (at_blanks : Bool) (width : Nat) (line : List UInt8)
    : IsTrue (lt_nat Zero width)
      → IsTrue (fold_nonempty line)
      → IsTrue (leq_nat (length UInt8 line) width)
      → Equal
        (List (List UInt8))
        (fold_line at_blanks width line)
        (Cons (List UInt8) line (Nil (List UInt8))) =
  match width {
    Zero ↦ λpositive. absurd positive;
    Suc n ↦
      λpositive.
        λnonempty.
          λfits.
            trans
              (List (List UInt8))
              (fold_line at_blanks (Suc n) line)
              (fold_last line)
              (Cons (List UInt8) line (Nil (List UInt8)))
              (line_fits at_blanks (Suc n) line fits)
              (last_single line nonempty)
  }

theorem last_single
      (line : List UInt8)
    : IsTrue (fold_nonempty line)
      → Equal (List (List UInt8)) (fold_last line) (Cons (List UInt8) line (Nil (List UInt8))) =
  match line {
    Nil ↦ λnonempty. absurd nonempty;
    Cons x rest ↦ λnonempty. Refl
  }
```

### Maximal cuts

`maximal_parts` takes a line split as a full prefix `p` and a nonempty rest.
It gathers `p` into the pending bytes, breaks once with `segments_break`, and
reads the emitted prefix and the remainder of the line with `cut_take` and
`cut_drop`. `maximal_at` applies it to `take width line` and
`fold_drop width line`. `cut_matches` proves that the step's cut length is
`fold_cut`, through `blank_end_split`, which follows both scans byte by byte.

```ken
theorem cut_take
      (width : Nat) (p : List UInt8) (r : List UInt8) (cut : FoldCut)
    : cut_covers p cut
      → IsTrue (leq_nat (length UInt8 p) width)
      → Equal Bool (lt_nat (length UInt8 p) width) False
      → Equal
        (List UInt8)
        (take UInt8 (cut_length width cut) (list_append UInt8 p r))
        (cut_emit p cut) =
  match cut {
    CutNone ↦ λcover. λfits. λfull. take_full width p r fits full;
    CutAt first more suffix ↦
      λcover.
        λfits.
          λfull.
            J
              (λz _.
                Equal
                  (List UInt8)
                  (take UInt8 (Suc (length UInt8 more)) (list_append UInt8 z r))
                  (Cons UInt8 first more))
              (cong
                (List UInt8)
                (List UInt8)
                (take
                  UInt8
                  (length UInt8 more)
                  (list_append UInt8 (list_append UInt8 more suffix) r))
                more
                (Cons UInt8 first)
                (trans
                  (List UInt8)
                  (take
                    UInt8
                    (length UInt8 more)
                    (list_append UInt8 (list_append UInt8 more suffix) r))
                  (take
                    UInt8
                    (length UInt8 more)
                    (list_append UInt8 more (list_append UInt8 suffix r)))
                  more
                  (cong
                    (List UInt8)
                    (List UInt8)
                    (list_append UInt8 (list_append UInt8 more suffix) r)
                    (list_append UInt8 more (list_append UInt8 suffix r))
                    (take UInt8 (length UInt8 more))
                    (append_assoc more suffix r))
                  (take_prefix more (list_append UInt8 suffix r))))
              cover
  }

theorem cut_drop
      (width : Nat) (p : List UInt8) (r : List UInt8) (cut : FoldCut)
    : cut_covers p cut
      → IsTrue (leq_nat (length UInt8 p) width)
      → Equal Bool (lt_nat (length UInt8 p) width) False
      → Equal
        (List UInt8)
        (fold_drop (cut_length width cut) (list_append UInt8 p r))
        (list_append UInt8 (cut_keep cut) r) =
  match cut {
    CutNone ↦ λcover. λfits. λfull. drop_full width p r fits full;
    CutAt first more suffix ↦
      λcover.
        λfits.
          λfull.
            J
              (λz _.
                Equal
                  (List UInt8)
                  (fold_drop (Suc (length UInt8 more)) (list_append UInt8 z r))
                  (list_append UInt8 suffix r))
              (trans
                (List UInt8)
                (fold_drop
                  (length UInt8 more)
                  (list_append UInt8 (list_append UInt8 more suffix) r))
                (fold_drop
                  (length UInt8 more)
                  (list_append UInt8 more (list_append UInt8 suffix r)))
                (list_append UInt8 suffix r)
                (cong
                  (List UInt8)
                  (List UInt8)
                  (list_append UInt8 (list_append UInt8 more suffix) r)
                  (list_append UInt8 more (list_append UInt8 suffix r))
                  (fold_drop (length UInt8 more))
                  (append_assoc more suffix r))
                (drop_prefix more (list_append UInt8 suffix r)))
              cover
  }

fn line_before
      (at_blanks : Bool) (width : Nat) (rest : List UInt8) (head : List UInt8)
    : List (List UInt8) =
  Cons (List UInt8) head (fold_line at_blanks width rest)

theorem maximal_parts
      (at_blanks : Bool)
      (n : Nat)
      (p : List UInt8)
      (r : List UInt8)
      (fits : IsTrue (leq_nat (length UInt8 p) (Suc n)))
      (full : Equal Bool (lt_nat (length UInt8 p) (Suc n)) False)
    : IsTrue (fold_nonempty r)
      → Equal
        (List (List UInt8))
        (fold_line at_blanks (Suc n) (list_append UInt8 p r))
        (line_after
          at_blanks
          (Suc n)
          (take UInt8 (cut_length (Suc n) (fold_split at_blanks p)) (list_append UInt8 p r))
          (fold_drop (cut_length (Suc n) (fold_split at_blanks p)) (list_append UInt8 p r))) =
  match r {
    Nil ↦ λnonempty. absurd nonempty;
    Cons c q ↦
      λnonempty.
        trans
          (List (List UInt8))
          (fold_line at_blanks (Suc n) (list_append UInt8 p (Cons UInt8 c q)))
          (fold_segments at_blanks (Suc n) p (Cons UInt8 c q))
          (line_after
            at_blanks
            (Suc n)
            (take
              UInt8
              (cut_length (Suc n) (fold_split at_blanks p))
              (list_append UInt8 p (Cons UInt8 c q)))
            (fold_drop
              (cut_length (Suc n) (fold_split at_blanks p))
              (list_append UInt8 p (Cons UInt8 c q))))
          (segments_gather at_blanks (Suc n) p (Nil UInt8) (Cons UInt8 c q) fits)
          (trans
            (List (List UInt8))
            (fold_segments at_blanks (Suc n) p (Cons UInt8 c q))
            (line_after
              at_blanks
              (Suc n)
              (cut_emit p (fold_split at_blanks p))
              (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
            (line_after
              at_blanks
              (Suc n)
              (take
                UInt8
                (cut_length (Suc n) (fold_split at_blanks p))
                (list_append UInt8 p (Cons UInt8 c q)))
              (fold_drop
                (cut_length (Suc n) (fold_split at_blanks p))
                (list_append UInt8 p (Cons UInt8 c q))))
            (segments_break at_blanks (Suc n) p c q fits full)
            (sym
              (List (List UInt8))
              (line_after
                at_blanks
                (Suc n)
                (take
                  UInt8
                  (cut_length (Suc n) (fold_split at_blanks p))
                  (list_append UInt8 p (Cons UInt8 c q)))
                (fold_drop
                  (cut_length (Suc n) (fold_split at_blanks p))
                  (list_append UInt8 p (Cons UInt8 c q))))
              (line_after
                at_blanks
                (Suc n)
                (cut_emit p (fold_split at_blanks p))
                (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
              (trans
                (List (List UInt8))
                (line_after
                  at_blanks
                  (Suc n)
                  (take
                    UInt8
                    (cut_length (Suc n) (fold_split at_blanks p))
                    (list_append UInt8 p (Cons UInt8 c q)))
                  (fold_drop
                    (cut_length (Suc n) (fold_split at_blanks p))
                    (list_append UInt8 p (Cons UInt8 c q))))
                (line_after
                  at_blanks
                  (Suc n)
                  (cut_emit p (fold_split at_blanks p))
                  (fold_drop
                    (cut_length (Suc n) (fold_split at_blanks p))
                    (list_append UInt8 p (Cons UInt8 c q))))
                (line_after
                  at_blanks
                  (Suc n)
                  (cut_emit p (fold_split at_blanks p))
                  (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
                (cong
                  (List UInt8)
                  (List (List UInt8))
                  (take
                    UInt8
                    (cut_length (Suc n) (fold_split at_blanks p))
                    (list_append UInt8 p (Cons UInt8 c q)))
                  (cut_emit p (fold_split at_blanks p))
                  (line_before
                    at_blanks
                    (Suc n)
                    (fold_drop
                      (cut_length (Suc n) (fold_split at_blanks p))
                      (list_append UInt8 p (Cons UInt8 c q))))
                  (cut_take
                    (Suc n)
                    p
                    (Cons UInt8 c q)
                    (fold_split at_blanks p)
                    (split_covers at_blanks p)
                    fits
                    full))
                (cong
                  (List UInt8)
                  (List (List UInt8))
                  (fold_drop
                    (cut_length (Suc n) (fold_split at_blanks p))
                    (list_append UInt8 p (Cons UInt8 c q)))
                  (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q))
                  (line_after at_blanks (Suc n) (cut_emit p (fold_split at_blanks p)))
                  (cut_drop
                    (Suc n)
                    p
                    (Cons UInt8 c q)
                    (fold_split at_blanks p)
                    (split_covers at_blanks p)
                    fits
                    full)))))
  }

fn cut_end (seen : Nat) (found : Nat) (cut : FoldCut) : Nat =
  match cut {
    CutNone ↦ found;
    CutAt first more suffix ↦ count_from seen (Cons UInt8 first more)
  }

fn count_from (seen : Nat) (xs : List UInt8) : Nat =
  match xs {
    Nil ↦ seen;
    Cons x rest ↦ Suc (count_from seen rest)
  }

theorem count_shift
      (seen : Nat) (xs : List UInt8)
    : Equal Nat (count_from (Suc seen) xs) (Suc (count_from seen xs)) =
  match xs {
    Nil ↦ Refl;
    Cons x rest ↦
      cong
        Nat
        Nat
        (count_from (Suc seen) rest)
        (Suc (count_from seen rest))
        Suc
        (count_shift seen rest)
  }

theorem count_length (xs : List UInt8) : Equal Nat (count_from Zero xs) (length UInt8 xs) =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      cong Nat Nat (count_from Zero rest) (length UInt8 rest) Suc (count_length rest)
  }

theorem blank_end_split
      (xs : List UInt8)
    : (found : Nat)
      → (seen : Nat)
      → Equal Nat (blank_end found seen xs) (cut_end seen found (blank_split xs)) =
  match xs {
    Nil ↦ λfound. λseen. Refl;
    Cons x rest ↦
      λfound.
        λseen.
          trans
            Nat
            (blank_end (blank_pick (Suc seen) found (is_blank x)) (Suc seen) rest)
            (cut_end (Suc seen) (blank_pick (Suc seen) found (is_blank x)) (blank_split rest))
            (cut_end seen found (blank_cons x rest (blank_split rest) (is_blank x)))
            (blank_end_split rest (blank_pick (Suc seen) found (is_blank x)) (Suc seen))
            (end_cons x rest seen found (blank_split rest) (is_blank x))
  }

theorem end_cons
      (x : UInt8)
      (rest : List UInt8)
      (seen : Nat)
      (found : Nat)
      (later : FoldCut)
      (blank : Bool)
    : Equal Nat
        (cut_end (Suc seen) (blank_pick (Suc seen) found blank) later)
        (cut_end seen found (blank_cons x rest later blank)) =
  match later {
    CutNone ↦
      match blank {
        True ↦ Refl;
        False ↦ Refl
      };
    CutAt first more suffix ↦ count_shift seen (Cons UInt8 first more)
  }

theorem end_length
      (width : Nat) (cut : FoldCut)
    : Equal Nat (cut_end Zero width cut) (cut_length width cut) =
  match cut {
    CutNone ↦ Refl;
    CutAt first more suffix ↦ count_length (Cons UInt8 first more)
  }

theorem cut_matches
      (at_blanks : Bool) (width : Nat) (line : List UInt8)
    : Equal Nat
        (cut_length width (fold_split at_blanks (take UInt8 width line)))
        (fold_cut at_blanks width line) =
  match at_blanks {
    True ↦
      sym
        Nat
        (blank_end width Zero (take UInt8 width line))
        (cut_length width (blank_split (take UInt8 width line)))
        (trans
          Nat
          (blank_end width Zero (take UInt8 width line))
          (cut_end Zero width (blank_split (take UInt8 width line)))
          (cut_length width (blank_split (take UInt8 width line)))
          (blank_end_split (take UInt8 width line) width Zero)
          (end_length width (blank_split (take UInt8 width line))));
    False ↦ Refl
  }

theorem maximal_at
      (at_blanks : Bool) (width : Nat) (line : List UInt8)
    : IsTrue (lt_nat Zero width)
      → IsTrue (lt_nat width (length UInt8 line))
      → Equal
        (List (List UInt8))
        (fold_line at_blanks width line)
        (line_after
          at_blanks
          width
          (take UInt8 (cut_length width (fold_split at_blanks (take UInt8 width line))) line)
          (fold_drop (cut_length width (fold_split at_blanks (take UInt8 width line))) line)) =
  match width {
    Zero ↦ λpositive. absurd positive;
    Suc n ↦
      λpositive.
        λwide.
          J
            (λz _.
              Equal
                (List (List UInt8))
                (fold_line at_blanks (Suc n) z)
                (line_after
                  at_blanks
                  (Suc n)
                  (take
                    UInt8
                    (cut_length (Suc n) (fold_split at_blanks (take UInt8 (Suc n) line)))
                    z)
                  (fold_drop
                    (cut_length (Suc n) (fold_split at_blanks (take UInt8 (Suc n) line)))
                    z)))
            (maximal_parts
              at_blanks
              n
              (take UInt8 (Suc n) line)
              (fold_drop (Suc n) line)
              (take_fits (Suc n) line)
              (take_no_room (Suc n) line wide)
              (drop_nonempty (Suc n) line wide))
            (take_drop (Suc n) line)
  }
```

### Chunked steps

Both sides of `fold_chunked` reduce to the two fields of the step, so the law
is `emit_append` for the emissions and `final_append` for the state, each
carried into `MkFoldStep` with `cong`.

```ken
theorem final_append
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (fold_final at_blanks width pend (list_append UInt8 a b))
        (fold_final at_blanks width (fold_final at_blanks width pend a) b) =
  match a {
    Nil ↦ Refl;
    Cons c rest ↦
      final_append at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest b
  }

theorem emit_append
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal
        (List UInt8)
        (list_append
          UInt8
          (fold_emit at_blanks width pend a)
          (fold_emit at_blanks width (fold_final at_blanks width pend a) b))
        (fold_emit at_blanks width pend (list_append UInt8 a b)) =
  match a {
    Nil ↦ Refl;
    Cons c rest ↦
      trans
        (List UInt8)
        (list_append
          UInt8
          (list_append
            UInt8
            (byte_emit at_blanks width pend c (is_newline c))
            (fold_emit at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest))
          (fold_emit
            at_blanks
            width
            (fold_final at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest)
            b))
        (list_append
          UInt8
          (byte_emit at_blanks width pend c (is_newline c))
          (list_append
            UInt8
            (fold_emit at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest)
            (fold_emit
              at_blanks
              width
              (fold_final
                at_blanks
                width
                (byte_next at_blanks width pend c (is_newline c))
                rest)
              b)))
        (list_append
          UInt8
          (byte_emit at_blanks width pend c (is_newline c))
          (fold_emit
            at_blanks
            width
            (byte_next at_blanks width pend c (is_newline c))
            (list_append UInt8 rest b)))
        (append_assoc
          (byte_emit at_blanks width pend c (is_newline c))
          (fold_emit at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest)
          (fold_emit
            at_blanks
            width
            (fold_final at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest)
            b))
        (cong
          (List UInt8)
          (List UInt8)
          (list_append
            UInt8
            (fold_emit at_blanks width (byte_next at_blanks width pend c (is_newline c)) rest)
            (fold_emit
              at_blanks
              width
              (fold_final
                at_blanks
                width
                (byte_next at_blanks width pend c (is_newline c))
                rest)
              b))
          (fold_emit
            at_blanks
            width
            (byte_next at_blanks width pend c (is_newline c))
            (list_append UInt8 rest b))
          (list_append UInt8 (byte_emit at_blanks width pend c (is_newline c)))
          (emit_append
            at_blanks
            width
            (byte_next at_blanks width pend c (is_newline c))
            rest
            b))
  }
```

### Bounded state

`final_reach` proves that pending bytes which fit keep fitting after any
chunk, and `final_clean` that pending bytes without LF stay without LF. An LF
clears the pending bytes, an append uses room that is there, and a break
keeps a suffix of the pending bytes with one byte added. `fold_bounded` takes
both from `fold_start`, where the effective width is `width`.

```ken
fn reaches (width : Nat) (pend : List UInt8) : Prop =
  IsTrue (leq_nat (length UInt8 pend) (fold_effective width))

fn lf_free (pend : List UInt8) : Prop =
  Equal (List UInt8) (filter UInt8 is_newline pend) (Nil UInt8)

fn fold_keep (x : UInt8) (kept : List UInt8) (decision : Bool) : List UInt8 =
  match decision {
    True ↦ Cons UInt8 x kept;
    False ↦ kept
  }

theorem keep_false
      (keep : UInt8 → Bool) (x : UInt8) (rest : List UInt8) (h : Equal Bool (keep x) False)
    : Equal (List UInt8) (filter UInt8 keep (Cons UInt8 x rest)) (filter UInt8 keep rest) =
  J
    (λd _. Equal (List UInt8) (fold_keep x (filter UInt8 keep rest) d) (filter UInt8 keep rest))
    Refl
    (sym Bool (keep x) False h)

theorem keep_true
      (keep : UInt8 → Bool) (x : UInt8) (rest : List UInt8) (h : Equal Bool (keep x) True)
    : Equal
        (List UInt8)
        (filter UInt8 keep (Cons UInt8 x rest))
        (Cons UInt8 x (filter UInt8 keep rest)) =
  J
    (λd _.
      Equal
        (List UInt8)
        (fold_keep x (filter UInt8 keep rest) d)
        (Cons UInt8 x (filter UInt8 keep rest)))
    Refl
    (sym Bool (keep x) True h)

theorem snoc_clean
      (pend : List UInt8)
      (c : UInt8)
      (clean : lf_free pend)
      (ordinary : Equal Bool (is_newline c) False)
    : lf_free (fold_snoc pend c) =
  trans
    (List UInt8)
    (filter UInt8 is_newline (fold_snoc pend c))
    (list_append
      UInt8
      (filter UInt8 is_newline pend)
      (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8))))
    (Nil UInt8)
    ((proof append for filter) UInt8 is_newline pend (Cons UInt8 c (Nil UInt8)))
    (trans
      (List UInt8)
      (list_append
        UInt8
        (filter UInt8 is_newline pend)
        (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8))))
      (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8)))
      (Nil UInt8)
      (cong
        (List UInt8)
        (List UInt8)
        (filter UInt8 is_newline pend)
        (Nil UInt8)
        (append_tail (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8))))
        clean)
      (keep_false is_newline c (Nil UInt8) ordinary))

theorem front_nil
      (xs : List UInt8) (ys : List UInt8)
    : Equal (List UInt8) (list_append UInt8 xs ys) (Nil UInt8)
      → Equal (List UInt8) ys (Nil UInt8) =
  match xs {
    Nil ↦ λh. h;
    Cons x rest ↦ λh. absurd h
  }

theorem keep_clean
      (pend : List UInt8) (cut : FoldCut)
    : cut_covers pend cut → lf_free pend → lf_free (cut_keep cut) =
  match cut {
    CutNone ↦ λcover. λclean. Proved;
    CutAt first more suffix ↦
      λcover.
        λclean.
          front_nil
            (filter UInt8 is_newline (Cons UInt8 first more))
            (filter UInt8 is_newline suffix)
            (trans
              (List UInt8)
              (list_append
                UInt8
                (filter UInt8 is_newline (Cons UInt8 first more))
                (filter UInt8 is_newline suffix))
              (filter UInt8 is_newline (Cons UInt8 first (list_append UInt8 more suffix)))
              (Nil UInt8)
              (sym
                (List UInt8)
                (filter UInt8 is_newline (Cons UInt8 first (list_append UInt8 more suffix)))
                (list_append
                  UInt8
                  (filter UInt8 is_newline (Cons UInt8 first more))
                  (filter UInt8 is_newline suffix))
                ((proof append for filter) UInt8 is_newline (Cons UInt8 first more) suffix))
              (J
                (λz _. lf_free z)
                clean
                (sym
                  (List UInt8)
                  (Cons UInt8 first (list_append UInt8 more suffix))
                  pend
                  cover)))
  }

theorem move_reach
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (room : Bool)
    : Equal Bool (fold_room width pend) room
      → reaches width pend
      → reaches width (move_next (move_room at_blanks width pend c room)) =
  match room {
    True ↦ λh. λreach. snoc_fits pend c (fold_effective width) h;
    False ↦
      λh.
        λreach.
          J
            (λm _. reaches width (move_next m))
            (keep_fits
              width
              pend
              c
              (fold_split at_blanks pend)
              (split_covers at_blanks pend)
              reach)
            (sym
              FoldMove
              (move_break width pend c (fold_split at_blanks pend))
              (MkFoldMove
                (Cons
                  (List UInt8)
                  (cut_emit pend (fold_split at_blanks pend))
                  (Nil (List UInt8)))
                (fold_snoc (cut_keep (fold_split at_blanks pend)) c))
              (break_move
                width
                pend
                c
                (fold_split at_blanks pend)
                (split_covers at_blanks pend)
                reach))
  }

theorem move_clean
      (at_blanks : Bool)
      (width : Nat)
      (pend : List UInt8)
      (c : UInt8)
      (ordinary : Equal Bool (is_newline c) False)
      (room : Bool)
    : Equal Bool (fold_room width pend) room
      → reaches width pend
      → lf_free pend
      → lf_free (move_next (move_room at_blanks width pend c room)) =
  match room {
    True ↦ λh. λreach. λclean. snoc_clean pend c clean ordinary;
    False ↦
      λh.
        λreach.
          λclean.
            J
              (λm _. lf_free (move_next m))
              (snoc_clean
                (cut_keep (fold_split at_blanks pend))
                c
                (keep_clean
                  pend
                  (fold_split at_blanks pend)
                  (split_covers at_blanks pend)
                  clean)
                ordinary)
              (sym
                FoldMove
                (move_break width pend c (fold_split at_blanks pend))
                (MkFoldMove
                  (Cons
                    (List UInt8)
                    (cut_emit pend (fold_split at_blanks pend))
                    (Nil (List UInt8)))
                  (fold_snoc (cut_keep (fold_split at_blanks pend)) c))
                (break_move
                  width
                  pend
                  c
                  (fold_split at_blanks pend)
                  (split_covers at_blanks pend)
                  reach))
  }

theorem next_reach
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (newline : Bool)
    : reaches width pend → reaches width (byte_next at_blanks width pend c newline) =
  match newline {
    True ↦ λreach. Proved;
    False ↦ λreach. move_reach at_blanks width pend c (fold_room width pend) Refl reach
  }

theorem next_clean
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (c : UInt8) (newline : Bool)
    : Equal Bool (is_newline c) newline
      → reaches width pend
      → lf_free pend
      → lf_free (byte_next at_blanks width pend c newline) =
  match newline {
    True ↦ λh. λreach. λclean. Proved;
    False ↦
      λh.
        λreach.
          λclean. move_clean at_blanks width pend c h (fold_room width pend) Refl reach clean
  }

theorem final_reach
      (at_blanks : Bool) (width : Nat) (xs : List UInt8) (pend : List UInt8)
    : reaches width pend → reaches width (fold_final at_blanks width pend xs) =
  match xs {
    Nil ↦ λreach. reach;
    Cons c rest ↦
      λreach.
        final_reach
          at_blanks
          width
          rest
          (byte_next at_blanks width pend c (is_newline c))
          (next_reach at_blanks width pend c (is_newline c) reach)
  }

theorem final_clean
      (at_blanks : Bool) (width : Nat) (xs : List UInt8) (pend : List UInt8)
    : reaches width pend → lf_free pend → lf_free (fold_final at_blanks width pend xs) =
  match xs {
    Nil ↦ λreach. λclean. clean;
    Cons c rest ↦
      λreach.
        λclean.
          final_clean
            at_blanks
            width
            rest
            (byte_next at_blanks width pend c (is_newline c))
            (next_reach at_blanks width pend c (is_newline c) reach)
            (next_clean at_blanks width pend c (is_newline c) Refl reach clean)
  }

theorem bounded_at
      (at_blanks : Bool) (width : Nat) (xs : List UInt8)
    : IsTrue (lt_nat Zero width)
      → (held : IsTrue
          (leq_nat
            (length UInt8 (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
            width))
      × Equal
        (List UInt8)
        (filter
          UInt8
          is_newline
          (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
        (Nil UInt8) =
  match width {
    Zero ↦ λpositive. absurd positive;
    Suc n ↦
      λpositive.
        (final_reach at_blanks (Suc n) xs (Nil UInt8) Proved,
          final_clean at_blanks (Suc n) xs (Nil UInt8) Proved Proved)
  }
```

### Streaming and the records

`fold_meaning` is a left fold that keeps the whole current line and folds it
with `fold_line` at each LF and at the end. `stream_meaning` proves that the
step's emissions plus its final pending bytes equal `fold_meaning`, from any
pending bytes that fit. After a break, `meaning_cut` follows the rest of the
input with the two accumulated lines side by side, using the fact that their
segmentations differ only by the emitted segment.

```ken
fn fold_flow
      (at_blanks : Bool) (width : Nat) (pend : List UInt8) (xs : List UInt8)
    : List UInt8 =
  list_append UInt8 (fold_emit at_blanks width pend xs) (fold_final at_blanks width pend xs)

fn fold_meaning
      (at_blanks : Bool) (width : Nat) (line : List UInt8) (xs : List UInt8)
    : List UInt8 =
  match xs {
    Nil ↦ fold_join (fold_line at_blanks width line);
    Cons c rest ↦
      list_append
        UInt8
        (meaning_emit at_blanks width line c (is_newline c))
        (fold_meaning at_blanks width (meaning_next line c (is_newline c)) rest)
  }

fn meaning_emit
      (at_blanks : Bool) (width : Nat) (line : List UInt8) (c : UInt8) (newline : Bool)
    : List UInt8 =
  match newline {
    True ↦ fold_snoc (fold_join (fold_line at_blanks width line)) c;
    False ↦ Nil UInt8
  }

fn meaning_next (line : List UInt8) (c : UInt8) (newline : Bool) : List UInt8 =
  match newline {
    True ↦ Nil UInt8;
    False ↦ fold_snoc line c
  }

fn fold_break (emitted : List UInt8) : List UInt8 =
  list_append UInt8 emitted (Cons UInt8 fold_lf (Nil UInt8))

fn stream_after
      (at_blanks : Bool) (width : Nat) (rest : List UInt8) (m : FoldMove)
    : List UInt8 =
  list_append
    UInt8
    (fold_terminate (move_segments m))
    (fold_flow at_blanks width (move_next m) rest)

fn snoc_then (c : UInt8) (tail : List UInt8) (front : List UInt8) : List UInt8 =
  list_append UInt8 (fold_snoc front c) tail

fn segments_nonempty (segments : List (List UInt8)) : Bool =
  match segments {
    Nil ↦ False;
    Cons s rest ↦ True
  }

theorem join_rest_cons
      (segments : List (List UInt8))
    : IsTrue (segments_nonempty segments)
      → Equal (List UInt8) (join_rest segments) (Cons UInt8 fold_lf (fold_join segments)) =
  match segments {
    Nil ↦ λnonempty. absurd nonempty;
    Cons s rest ↦ λnonempty. Refl
  }

theorem erase_nonempty
      (line : List UInt8) (segments : List (List UInt8))
    : Equal (List UInt8) (list_concat UInt8 segments) line
      → IsTrue (fold_nonempty line)
      → IsTrue (segments_nonempty segments) =
  match segments {
    Nil ↦
      λerased.
        λnonempty.
          J
            (λz _. IsTrue (fold_nonempty z))
            nonempty
            (sym (List UInt8) (Nil UInt8) line erased);
    Cons s rest ↦ λerased. λnonempty. Proved
  }

theorem meaning_cut_end
      (at_blanks : Bool)
      (width : Nat)
      (y : List UInt8)
      (y2 : List UInt8)
      (e : List UInt8)
      (hyp : (q : List UInt8)
        → Equal
        (List (List UInt8))
        (fold_line at_blanks width (list_append UInt8 y q))
        (line_after at_blanks width e (list_append UInt8 y2 q)))
      (nonempty : IsTrue (fold_nonempty y2))
    : Equal
        (List UInt8)
        (fold_join (fold_line at_blanks width y))
        (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2))) =
  trans
    (List UInt8)
    (fold_join (fold_line at_blanks width y))
    (fold_join (line_after at_blanks width e y2))
    (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2)))
    (cong
      (List (List UInt8))
      (List UInt8)
      (fold_line at_blanks width y)
      (line_after at_blanks width e y2)
      fold_join
      (trans
        (List (List UInt8))
        (fold_line at_blanks width y)
        (fold_line at_blanks width (list_append UInt8 y (Nil UInt8)))
        (line_after at_blanks width e y2)
        (cong
          (List UInt8)
          (List (List UInt8))
          y
          (list_append UInt8 y (Nil UInt8))
          (fold_line at_blanks width)
          (sym (List UInt8) (list_append UInt8 y (Nil UInt8)) y (append_nil y)))
        (trans
          (List (List UInt8))
          (fold_line at_blanks width (list_append UInt8 y (Nil UInt8)))
          (line_after at_blanks width e (list_append UInt8 y2 (Nil UInt8)))
          (line_after at_blanks width e y2)
          (hyp (Nil UInt8))
          (cong
            (List UInt8)
            (List (List UInt8))
            (list_append UInt8 y2 (Nil UInt8))
            y2
            (line_after at_blanks width e)
            (append_nil y2)))))
    (trans
      (List UInt8)
      (list_append UInt8 e (join_rest (fold_line at_blanks width y2)))
      (list_append UInt8 e (Cons UInt8 fold_lf (fold_join (fold_line at_blanks width y2))))
      (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2)))
      (cong
        (List UInt8)
        (List UInt8)
        (join_rest (fold_line at_blanks width y2))
        (Cons UInt8 fold_lf (fold_join (fold_line at_blanks width y2)))
        (list_append UInt8 e)
        (join_rest_cons
          (fold_line at_blanks width y2)
          (erase_nonempty
            y2
            (fold_line at_blanks width y2)
            (fold_erase at_blanks width y2)
            nonempty)))
      (sym
        (List UInt8)
        (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2)))
        (list_append UInt8 e (Cons UInt8 fold_lf (fold_join (fold_line at_blanks width y2))))
        (append_assoc
          e
          (Cons UInt8 fold_lf (Nil UInt8))
          (fold_join (fold_line at_blanks width y2)))))

theorem snoc_hyp
      (at_blanks : Bool)
      (width : Nat)
      (y : List UInt8)
      (y2 : List UInt8)
      (e : List UInt8)
      (d : UInt8)
      (hyp : (q : List UInt8)
        → Equal
        (List (List UInt8))
        (fold_line at_blanks width (list_append UInt8 y q))
        (line_after at_blanks width e (list_append UInt8 y2 q)))
      (q : List UInt8)
    : Equal
        (List (List UInt8))
        (fold_line at_blanks width (list_append UInt8 (fold_snoc y d) q))
        (line_after at_blanks width e (list_append UInt8 (fold_snoc y2 d) q)) =
  trans
    (List (List UInt8))
    (fold_line at_blanks width (list_append UInt8 (fold_snoc y d) q))
    (fold_line at_blanks width (list_append UInt8 y (Cons UInt8 d q)))
    (line_after at_blanks width e (list_append UInt8 (fold_snoc y2 d) q))
    (cong
      (List UInt8)
      (List (List UInt8))
      (list_append UInt8 (fold_snoc y d) q)
      (list_append UInt8 y (Cons UInt8 d q))
      (fold_line at_blanks width)
      (append_assoc y (Cons UInt8 d (Nil UInt8)) q))
    (trans
      (List (List UInt8))
      (fold_line at_blanks width (list_append UInt8 y (Cons UInt8 d q)))
      (line_after at_blanks width e (list_append UInt8 y2 (Cons UInt8 d q)))
      (line_after at_blanks width e (list_append UInt8 (fold_snoc y2 d) q))
      (hyp (Cons UInt8 d q))
      (cong
        (List UInt8)
        (List (List UInt8))
        (list_append UInt8 y2 (Cons UInt8 d q))
        (list_append UInt8 (fold_snoc y2 d) q)
        (line_after at_blanks width e)
        (sym
          (List UInt8)
          (list_append UInt8 (fold_snoc y2 d) q)
          (list_append UInt8 y2 (Cons UInt8 d q))
          (append_assoc y2 (Cons UInt8 d (Nil UInt8)) q))))

theorem meaning_cut
      (at_blanks : Bool)
      (width : Nat)
      (rest : List UInt8)
      (y : List UInt8)
      (y2 : List UInt8)
      (e : List UInt8)
      (hyp : (q : List UInt8)
        → Equal
        (List (List UInt8))
        (fold_line at_blanks width (list_append UInt8 y q))
        (line_after at_blanks width e (list_append UInt8 y2 q)))
      (nonempty : IsTrue (fold_nonempty y2))
    : Equal
        (List UInt8)
        (fold_meaning at_blanks width y rest)
        (list_append UInt8 (fold_break e) (fold_meaning at_blanks width y2 rest)) =
  match rest {
    Nil ↦ meaning_cut_end at_blanks width y y2 e hyp nonempty;
    Cons d more ↦
      meaning_cut_byte
        at_blanks
        width
        y
        y2
        e
        d
        more
        (meaning_cut_end at_blanks width y y2 e hyp nonempty)
        (meaning_cut
          at_blanks
          width
          more
          (fold_snoc y d)
          (fold_snoc y2 d)
          e
          (snoc_hyp at_blanks width y y2 e d hyp)
          (snoc_nonempty y2 d))
        (is_newline d)
  }

theorem meaning_cut_byte
      (at_blanks : Bool)
      (width : Nat)
      (y : List UInt8)
      (y2 : List UInt8)
      (e : List UInt8)
      (d : UInt8)
      (more : List UInt8)
      (now : Equal
        (List UInt8)
        (fold_join (fold_line at_blanks width y))
        (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2))))
      (later : Equal
        (List UInt8)
        (fold_meaning at_blanks width (fold_snoc y d) more)
        (list_append UInt8 (fold_break e) (fold_meaning at_blanks width (fold_snoc y2 d) more)))
      (newline : Bool)
    : Equal
        (List UInt8)
        (list_append
          UInt8
          (meaning_emit at_blanks width y d newline)
          (fold_meaning at_blanks width (meaning_next y d newline) more))
        (list_append
          UInt8
          (fold_break e)
          (list_append
            UInt8
            (meaning_emit at_blanks width y2 d newline)
            (fold_meaning at_blanks width (meaning_next y2 d newline) more))) =
  match newline {
    True ↦
      trans
        (List UInt8)
        (snoc_then
          d
          (fold_meaning at_blanks width (Nil UInt8) more)
          (fold_join (fold_line at_blanks width y)))
        (snoc_then
          d
          (fold_meaning at_blanks width (Nil UInt8) more)
          (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2))))
        (list_append
          UInt8
          (fold_break e)
          (snoc_then
            d
            (fold_meaning at_blanks width (Nil UInt8) more)
            (fold_join (fold_line at_blanks width y2))))
        (cong
          (List UInt8)
          (List UInt8)
          (fold_join (fold_line at_blanks width y))
          (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2)))
          (snoc_then d (fold_meaning at_blanks width (Nil UInt8) more))
          now)
        (trans
          (List UInt8)
          (list_append
            UInt8
            (list_append
              UInt8
              (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2)))
              (Cons UInt8 d (Nil UInt8)))
            (fold_meaning at_blanks width (Nil UInt8) more))
          (list_append
            UInt8
            (list_append
              UInt8
              (fold_break e)
              (fold_snoc (fold_join (fold_line at_blanks width y2)) d))
            (fold_meaning at_blanks width (Nil UInt8) more))
          (list_append
            UInt8
            (fold_break e)
            (snoc_then
              d
              (fold_meaning at_blanks width (Nil UInt8) more)
              (fold_join (fold_line at_blanks width y2))))
          (cong
            (List UInt8)
            (List UInt8)
            (list_append
              UInt8
              (list_append UInt8 (fold_break e) (fold_join (fold_line at_blanks width y2)))
              (Cons UInt8 d (Nil UInt8)))
            (list_append
              UInt8
              (fold_break e)
              (fold_snoc (fold_join (fold_line at_blanks width y2)) d))
            (append_tail (fold_meaning at_blanks width (Nil UInt8) more))
            (append_assoc
              (fold_break e)
              (fold_join (fold_line at_blanks width y2))
              (Cons UInt8 d (Nil UInt8))))
          (append_assoc
            (fold_break e)
            (fold_snoc (fold_join (fold_line at_blanks width y2)) d)
            (fold_meaning at_blanks width (Nil UInt8) more)));
    False ↦ later
  }

theorem break_hyp
      (at_blanks : Bool)
      (width : Nat)
      (p : List UInt8)
      (c : UInt8)
      (reach : reaches width p)
      (full : Equal Bool (fold_room width p) False)
      (q : List UInt8)
    : Equal
        (List (List UInt8))
        (fold_line at_blanks width (list_append UInt8 (fold_snoc p c) q))
        (line_after
          at_blanks
          width
          (cut_emit p (fold_split at_blanks p))
          (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)) =
  trans
    (List (List UInt8))
    (fold_line at_blanks width (list_append UInt8 (fold_snoc p c) q))
    (fold_line at_blanks width (list_append UInt8 p (Cons UInt8 c q)))
    (line_after
      at_blanks
      width
      (cut_emit p (fold_split at_blanks p))
      (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q))
    (cong
      (List UInt8)
      (List (List UInt8))
      (list_append UInt8 (fold_snoc p c) q)
      (list_append UInt8 p (Cons UInt8 c q))
      (fold_line at_blanks width)
      (append_assoc p (Cons UInt8 c (Nil UInt8)) q))
    (trans
      (List (List UInt8))
      (fold_segments at_blanks width (Nil UInt8) (list_append UInt8 p (Cons UInt8 c q)))
      (fold_segments at_blanks width p (Cons UInt8 c q))
      (line_after
        at_blanks
        width
        (cut_emit p (fold_split at_blanks p))
        (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q))
      (segments_gather at_blanks width p (Nil UInt8) (Cons UInt8 c q) reach)
      (trans
        (List (List UInt8))
        (fold_segments at_blanks width p (Cons UInt8 c q))
        (line_after
          at_blanks
          width
          (cut_emit p (fold_split at_blanks p))
          (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q)))
        (line_after
          at_blanks
          width
          (cut_emit p (fold_split at_blanks p))
          (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q))
        (segments_break at_blanks width p c q reach full)
        (cong
          (List UInt8)
          (List (List UInt8))
          (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q))
          (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)
          (line_after at_blanks width (cut_emit p (fold_split at_blanks p)))
          (sym
            (List UInt8)
            (list_append UInt8 (fold_snoc (cut_keep (fold_split at_blanks p)) c) q)
            (list_append UInt8 (cut_keep (fold_split at_blanks p)) (Cons UInt8 c q))
            (append_assoc (cut_keep (fold_split at_blanks p)) (Cons UInt8 c (Nil UInt8)) q)))))

theorem stream_room
      (at_blanks : Bool)
      (width : Nat)
      (p : List UInt8)
      (c : UInt8)
      (rest : List UInt8)
      (ih : (q : List UInt8)
        → reaches
        width
        q
        → Equal
        (List UInt8)
        (fold_flow at_blanks width q rest)
        (fold_meaning at_blanks width q rest))
      (reach : reaches width p)
      (room : Bool)
    : Equal Bool (fold_room width p) room
      → Equal
        (List UInt8)
        (stream_after at_blanks width rest (move_room at_blanks width p c room))
        (fold_meaning at_blanks width (fold_snoc p c) rest) =
  match room {
    True ↦ λh. ih (fold_snoc p c) (snoc_fits p c (fold_effective width) h);
    False ↦
      λh.
        trans
          (List UInt8)
          (stream_after at_blanks width rest (move_break width p c (fold_split at_blanks p)))
          (list_append
            UInt8
            (fold_break (cut_emit p (fold_split at_blanks p)))
            (fold_meaning
              at_blanks
              width
              (fold_snoc (cut_keep (fold_split at_blanks p)) c)
              rest))
          (fold_meaning at_blanks width (fold_snoc p c) rest)
          (trans
            (List UInt8)
            (stream_after at_blanks width rest (move_break width p c (fold_split at_blanks p)))
            (list_append
              UInt8
              (fold_break (cut_emit p (fold_split at_blanks p)))
              (fold_flow
                at_blanks
                width
                (fold_snoc (cut_keep (fold_split at_blanks p)) c)
                rest))
            (list_append
              UInt8
              (fold_break (cut_emit p (fold_split at_blanks p)))
              (fold_meaning
                at_blanks
                width
                (fold_snoc (cut_keep (fold_split at_blanks p)) c)
                rest))
            (cong
              FoldMove
              (List UInt8)
              (move_break width p c (fold_split at_blanks p))
              (MkFoldMove
                (Cons (List UInt8) (cut_emit p (fold_split at_blanks p)) (Nil (List UInt8)))
                (fold_snoc (cut_keep (fold_split at_blanks p)) c))
              (stream_after at_blanks width rest)
              (break_move width p c (fold_split at_blanks p) (split_covers at_blanks p) reach))
            (cong
              (List UInt8)
              (List UInt8)
              (fold_flow at_blanks width (fold_snoc (cut_keep (fold_split at_blanks p)) c) rest)
              (fold_meaning
                at_blanks
                width
                (fold_snoc (cut_keep (fold_split at_blanks p)) c)
                rest)
              (list_append UInt8 (fold_break (cut_emit p (fold_split at_blanks p))))
              (ih
                (fold_snoc (cut_keep (fold_split at_blanks p)) c)
                (keep_fits
                  width
                  p
                  c
                  (fold_split at_blanks p)
                  (split_covers at_blanks p)
                  reach))))
          (sym
            (List UInt8)
            (fold_meaning at_blanks width (fold_snoc p c) rest)
            (list_append
              UInt8
              (fold_break (cut_emit p (fold_split at_blanks p)))
              (fold_meaning
                at_blanks
                width
                (fold_snoc (cut_keep (fold_split at_blanks p)) c)
                rest))
            (meaning_cut
              at_blanks
              width
              rest
              (fold_snoc p c)
              (fold_snoc (cut_keep (fold_split at_blanks p)) c)
              (cut_emit p (fold_split at_blanks p))
              (break_hyp at_blanks width p c reach h)
              (snoc_nonempty (cut_keep (fold_split at_blanks p)) c)))
  }

theorem stream_byte
      (at_blanks : Bool)
      (width : Nat)
      (p : List UInt8)
      (c : UInt8)
      (rest : List UInt8)
      (ih : (q : List UInt8)
        → reaches
        width
        q
        → Equal
        (List UInt8)
        (fold_flow at_blanks width q rest)
        (fold_meaning at_blanks width q rest))
      (reach : reaches width p)
      (newline : Bool)
    : Equal
        (List UInt8)
        (list_append
          UInt8
          (byte_emit at_blanks width p c newline)
          (fold_flow at_blanks width (byte_next at_blanks width p c newline) rest))
        (list_append
          UInt8
          (meaning_emit at_blanks width p c newline)
          (fold_meaning at_blanks width (meaning_next p c newline) rest)) =
  match newline {
    True ↦
      trans
        (List UInt8)
        (list_append UInt8 (fold_snoc p c) (fold_flow at_blanks width (Nil UInt8) rest))
        (snoc_then c (fold_meaning at_blanks width (Nil UInt8) rest) p)
        (snoc_then
          c
          (fold_meaning at_blanks width (Nil UInt8) rest)
          (fold_join (fold_line at_blanks width p)))
        (cong
          (List UInt8)
          (List UInt8)
          (fold_flow at_blanks width (Nil UInt8) rest)
          (fold_meaning at_blanks width (Nil UInt8) rest)
          (list_append UInt8 (fold_snoc p c))
          (ih (Nil UInt8) Proved))
        (cong
          (List UInt8)
          (List UInt8)
          p
          (fold_join (fold_line at_blanks width p))
          (snoc_then c (fold_meaning at_blanks width (Nil UInt8) rest))
          (sym
            (List UInt8)
            (fold_join (fold_line at_blanks width p))
            p
            (join_fits at_blanks width p reach)));
    False ↦ stream_room at_blanks width p c rest ih reach (fold_room width p) Refl
  }

theorem stream_meaning
      (at_blanks : Bool) (width : Nat) (xs : List UInt8) (p : List UInt8)
    : reaches width p
      → Equal
        (List UInt8)
        (fold_flow at_blanks width p xs)
        (fold_meaning at_blanks width p xs) =
  match xs {
    Nil ↦
      λreach.
        sym
          (List UInt8)
          (fold_join (fold_line at_blanks width p))
          p
          (join_fits at_blanks width p reach);
    Cons c rest ↦
      λreach.
        trans
          (List UInt8)
          (fold_flow at_blanks width p (Cons UInt8 c rest))
          (list_append
            UInt8
            (byte_emit at_blanks width p c (is_newline c))
            (fold_flow at_blanks width (byte_next at_blanks width p c (is_newline c)) rest))
          (fold_meaning at_blanks width p (Cons UInt8 c rest))
          (append_assoc
            (byte_emit at_blanks width p c (is_newline c))
            (fold_emit at_blanks width (byte_next at_blanks width p c (is_newline c)) rest)
            (fold_final at_blanks width (byte_next at_blanks width p c (is_newline c)) rest))
          (stream_byte
            at_blanks
            width
            p
            c
            rest
            (stream_meaning at_blanks width rest)
            reach
            (is_newline c))
  }
```

`records_meaning` proves that `fold_meaning` is `records_out` of the records
of `split_lines`, with the current partial line in front of the first record.
`split_step` restates the private record step of `split_lines`, so that a
lemma can split on its LF test; the two bodies are the same, so the kernel
identifies them. `fold_stream` joins the two halves.

```ken
fn split_step (newline : Bool) (x : UInt8) (records : List (List UInt8)) : List (List UInt8) =
  match newline {
    True ↦ Cons (List UInt8) (Cons UInt8 x (Nil UInt8)) records;
    False ↦
      match records {
        Nil ↦ Cons (List UInt8) (Cons UInt8 x (Nil UInt8)) (Nil (List UInt8));
        Cons first later ↦ Cons (List UInt8) (Cons UInt8 x first) later
      }
  }

fn prefix_records (pend : List UInt8) (records : List (List UInt8)) : List (List UInt8) =
  match records {
    Nil ↦ fold_last pend;
    Cons first later ↦ Cons (List UInt8) (list_append UInt8 pend first) later
  }

fn content_free (pend : List UInt8) : Prop =
  Equal (List UInt8) (filter UInt8 fold_content pend) pend

fn record_with
      (at_blanks : Bool) (width : Nat) (newlines : List UInt8) (content : List UInt8)
    : List UInt8 =
  list_append UInt8 (fold_join (fold_line at_blanks width content)) newlines

fn record_then
      (at_blanks : Bool) (width : Nat) (later : List (List UInt8)) (entry : List UInt8)
    : List UInt8 =
  list_append UInt8 (fold_record at_blanks width entry) (records_out at_blanks width later)

theorem prefix_nil
      (records : List (List UInt8))
    : Equal (List (List UInt8)) (prefix_records (Nil UInt8) records) records =
  match records {
    Nil ↦ Proved;
    Cons first later ↦ Refl
  }

theorem last_records
      (at_blanks : Bool) (width : Nat) (pend : List UInt8)
    : Equal
        (List UInt8)
        (records_out at_blanks width (fold_last pend))
        (list_append UInt8 (fold_record at_blanks width pend) (Nil UInt8)) =
  match pend {
    Nil ↦ Proved;
    Cons x rest ↦ Refl
  }

theorem record_open
      (at_blanks : Bool)
      (width : Nat)
      (pend : List UInt8)
      (content : content_free pend)
      (clean : lf_free pend)
    : Equal
        (List UInt8)
        (fold_record at_blanks width pend)
        (fold_join (fold_line at_blanks width pend)) =
  trans
    (List UInt8)
    (record_with
      at_blanks
      width
      (filter UInt8 is_newline pend)
      (filter UInt8 fold_content pend))
    (record_with at_blanks width (filter UInt8 is_newline pend) pend)
    (fold_join (fold_line at_blanks width pend))
    (cong
      (List UInt8)
      (List UInt8)
      (filter UInt8 fold_content pend)
      pend
      (record_with at_blanks width (filter UInt8 is_newline pend))
      content)
    (trans
      (List UInt8)
      (list_append
        UInt8
        (fold_join (fold_line at_blanks width pend))
        (filter UInt8 is_newline pend))
      (list_append UInt8 (fold_join (fold_line at_blanks width pend)) (Nil UInt8))
      (fold_join (fold_line at_blanks width pend))
      (cong
        (List UInt8)
        (List UInt8)
        (filter UInt8 is_newline pend)
        (Nil UInt8)
        (list_append UInt8 (fold_join (fold_line at_blanks width pend)))
        clean)
      (append_nil (fold_join (fold_line at_blanks width pend))))

theorem content_snoc
      (pend : List UInt8)
      (c : UInt8)
      (content : content_free pend)
      (ordinary : Equal Bool (is_newline c) False)
    : content_free (fold_snoc pend c) =
  trans
    (List UInt8)
    (filter UInt8 fold_content (fold_snoc pend c))
    (list_append
      UInt8
      (filter UInt8 fold_content pend)
      (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
    (fold_snoc pend c)
    ((proof append for filter) UInt8 fold_content pend (Cons UInt8 c (Nil UInt8)))
    (trans
      (List UInt8)
      (list_append
        UInt8
        (filter UInt8 fold_content pend)
        (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
      (list_append UInt8 pend (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
      (fold_snoc pend c)
      (cong
        (List UInt8)
        (List UInt8)
        (filter UInt8 fold_content pend)
        pend
        (append_tail (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
        content)
      (cong
        (List UInt8)
        (List UInt8)
        (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8)))
        (Cons UInt8 c (Nil UInt8))
        (list_append UInt8 pend)
        (keep_true
          fold_content
          c
          (Nil UInt8)
          (cong Bool Bool (is_newline c) False bool_not ordinary))))

theorem record_closed
      (at_blanks : Bool)
      (width : Nat)
      (pend : List UInt8)
      (c : UInt8)
      (content : content_free pend)
      (clean : lf_free pend)
      (newline : Equal Bool (is_newline c) True)
    : Equal
        (List UInt8)
        (fold_record at_blanks width (fold_snoc pend c))
        (fold_snoc (fold_join (fold_line at_blanks width pend)) c) =
  trans
    (List UInt8)
    (record_with
      at_blanks
      width
      (filter UInt8 is_newline (fold_snoc pend c))
      (filter UInt8 fold_content (fold_snoc pend c)))
    (record_with at_blanks width (filter UInt8 is_newline (fold_snoc pend c)) pend)
    (fold_snoc (fold_join (fold_line at_blanks width pend)) c)
    (cong
      (List UInt8)
      (List UInt8)
      (filter UInt8 fold_content (fold_snoc pend c))
      pend
      (record_with at_blanks width (filter UInt8 is_newline (fold_snoc pend c)))
      (trans
        (List UInt8)
        (filter UInt8 fold_content (fold_snoc pend c))
        (list_append
          UInt8
          (filter UInt8 fold_content pend)
          (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
        pend
        ((proof append for filter) UInt8 fold_content pend (Cons UInt8 c (Nil UInt8)))
        (trans
          (List UInt8)
          (list_append
            UInt8
            (filter UInt8 fold_content pend)
            (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
          (list_append UInt8 pend (Nil UInt8))
          pend
          (trans
            (List UInt8)
            (list_append
              UInt8
              (filter UInt8 fold_content pend)
              (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
            (list_append UInt8 pend (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
            (list_append UInt8 pend (Nil UInt8))
            (cong
              (List UInt8)
              (List UInt8)
              (filter UInt8 fold_content pend)
              pend
              (append_tail (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8))))
              content)
            (cong
              (List UInt8)
              (List UInt8)
              (filter UInt8 fold_content (Cons UInt8 c (Nil UInt8)))
              (Nil UInt8)
              (list_append UInt8 pend)
              (keep_false
                fold_content
                c
                (Nil UInt8)
                (cong Bool Bool (is_newline c) True bool_not newline))))
          (append_nil pend))))
    (cong
      (List UInt8)
      (List UInt8)
      (filter UInt8 is_newline (fold_snoc pend c))
      (Cons UInt8 c (Nil UInt8))
      (list_append UInt8 (fold_join (fold_line at_blanks width pend)))
      (trans
        (List UInt8)
        (filter UInt8 is_newline (fold_snoc pend c))
        (list_append
          UInt8
          (filter UInt8 is_newline pend)
          (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8))))
        (Cons UInt8 c (Nil UInt8))
        ((proof append for filter) UInt8 is_newline pend (Cons UInt8 c (Nil UInt8)))
        (trans
          (List UInt8)
          (list_append
            UInt8
            (filter UInt8 is_newline pend)
            (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8))))
          (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8)))
          (Cons UInt8 c (Nil UInt8))
          (cong
            (List UInt8)
            (List UInt8)
            (filter UInt8 is_newline pend)
            (Nil UInt8)
            (append_tail (filter UInt8 is_newline (Cons UInt8 c (Nil UInt8))))
            clean)
          (keep_true is_newline c (Nil UInt8) newline))))

theorem records_open
      (at_blanks : Bool)
      (width : Nat)
      (pend : List UInt8)
      (c : UInt8)
      (rest : List UInt8)
      (records : List (List UInt8))
    : ((q : List UInt8)
        → content_free
        q
        → lf_free
        q
        → Equal
        (List UInt8)
        (records_out at_blanks width (prefix_records q records))
        (fold_meaning at_blanks width q rest))
      → content_free (fold_snoc pend c)
      → lf_free (fold_snoc pend c)
      → Equal
        (List UInt8)
        (records_out at_blanks width (prefix_records pend (split_step False c records)))
        (fold_meaning at_blanks width (fold_snoc pend c) rest) =
  match records {
    Nil ↦
      λih.
        λcontent.
          λclean.
            trans
              (List UInt8)
              (list_append UInt8 (fold_record at_blanks width (fold_snoc pend c)) (Nil UInt8))
              (records_out at_blanks width (fold_last (fold_snoc pend c)))
              (fold_meaning at_blanks width (fold_snoc pend c) rest)
              (sym
                (List UInt8)
                (records_out at_blanks width (fold_last (fold_snoc pend c)))
                (list_append UInt8 (fold_record at_blanks width (fold_snoc pend c)) (Nil UInt8))
                (last_records at_blanks width (fold_snoc pend c)))
              (ih (fold_snoc pend c) content clean);
    Cons first later ↦
      λih.
        λcontent.
          λclean.
            trans
              (List UInt8)
              (record_then at_blanks width later (list_append UInt8 pend (Cons UInt8 c first)))
              (record_then at_blanks width later (list_append UInt8 (fold_snoc pend c) first))
              (fold_meaning at_blanks width (fold_snoc pend c) rest)
              (cong
                (List UInt8)
                (List UInt8)
                (list_append UInt8 pend (Cons UInt8 c first))
                (list_append UInt8 (fold_snoc pend c) first)
                (record_then at_blanks width later)
                (sym
                  (List UInt8)
                  (list_append UInt8 (fold_snoc pend c) first)
                  (list_append UInt8 pend (Cons UInt8 c first))
                  (append_assoc pend (Cons UInt8 c (Nil UInt8)) first)))
              (ih (fold_snoc pend c) content clean)
  }

theorem records_byte
      (at_blanks : Bool)
      (width : Nat)
      (pend : List UInt8)
      (c : UInt8)
      (rest : List UInt8)
      (records : List (List UInt8))
      (ih : (q : List UInt8)
        → content_free
        q
        → lf_free
        q
        → Equal
        (List UInt8)
        (records_out at_blanks width (prefix_records q records))
        (fold_meaning at_blanks width q rest))
      (newline : Bool)
    : Equal Bool (is_newline c) newline
      → content_free pend
      → lf_free pend
      → Equal
        (List UInt8)
        (records_out at_blanks width (prefix_records pend (split_step newline c records)))
        (list_append
          UInt8
          (meaning_emit at_blanks width pend c newline)
          (fold_meaning at_blanks width (meaning_next pend c newline) rest)) =
  match newline {
    True ↦
      λh.
        λcontent.
          λclean.
            trans
              (List UInt8)
              (record_then at_blanks width records (fold_snoc pend c))
              (list_append
                UInt8
                (fold_snoc (fold_join (fold_line at_blanks width pend)) c)
                (records_out at_blanks width records))
              (list_append
                UInt8
                (fold_snoc (fold_join (fold_line at_blanks width pend)) c)
                (fold_meaning at_blanks width (Nil UInt8) rest))
              (cong
                (List UInt8)
                (List UInt8)
                (fold_record at_blanks width (fold_snoc pend c))
                (fold_snoc (fold_join (fold_line at_blanks width pend)) c)
                (append_tail (records_out at_blanks width records))
                (record_closed at_blanks width pend c content clean h))
              (cong
                (List UInt8)
                (List UInt8)
                (records_out at_blanks width records)
                (fold_meaning at_blanks width (Nil UInt8) rest)
                (list_append UInt8 (fold_snoc (fold_join (fold_line at_blanks width pend)) c))
                (trans
                  (List UInt8)
                  (records_out at_blanks width records)
                  (records_out at_blanks width (prefix_records (Nil UInt8) records))
                  (fold_meaning at_blanks width (Nil UInt8) rest)
                  (cong
                    (List (List UInt8))
                    (List UInt8)
                    records
                    (prefix_records (Nil UInt8) records)
                    (records_out at_blanks width)
                    (sym
                      (List (List UInt8))
                      (prefix_records (Nil UInt8) records)
                      records
                      (prefix_nil records)))
                  (ih (Nil UInt8) Proved Proved)));
    False ↦
      λh.
        λcontent.
          λclean.
            records_open
              at_blanks
              width
              pend
              c
              rest
              records
              ih
              (content_snoc pend c content h)
              (snoc_clean pend c clean h)
  }

theorem records_meaning
      (at_blanks : Bool) (width : Nat) (xs : List UInt8) (pend : List UInt8)
    : content_free pend
      → lf_free pend
      → Equal
        (List UInt8)
        (records_out at_blanks width (prefix_records pend (split_lines xs)))
        (fold_meaning at_blanks width pend xs) =
  match xs {
    Nil ↦
      λcontent.
        λclean.
          trans
            (List UInt8)
            (records_out at_blanks width (fold_last pend))
            (list_append UInt8 (fold_record at_blanks width pend) (Nil UInt8))
            (fold_join (fold_line at_blanks width pend))
            (last_records at_blanks width pend)
            (trans
              (List UInt8)
              (list_append UInt8 (fold_record at_blanks width pend) (Nil UInt8))
              (fold_record at_blanks width pend)
              (fold_join (fold_line at_blanks width pend))
              (append_nil (fold_record at_blanks width pend))
              (record_open at_blanks width pend content clean));
    Cons c rest ↦
      λcontent.
        λclean.
          records_byte
            at_blanks
            width
            pend
            c
            rest
            (split_lines rest)
            (records_meaning at_blanks width rest)
            (is_newline c)
            Refl
            content
            clean
  }
```

## Design notes

**Classifier results as arguments.** A dependent `match` on a byte comparison
refines only the occurrences written as that comparison. The step reaches its
LF test, room test and cut by unfolding, where a `match` would not refine
them. Each definition therefore passes the result to a helper (`byte_emit`,
`move_room`, `move_break`, `move_retry`), and the proofs pass the same
computed value to lemmas that split on a variable. The kernel never needs to
compute `uint8_to_int` on an unknown byte.

**One move for the stream and the segments.** `fold_emit` and
`fold_segments` use the same `fold_move`, so streaming differs from
segmenting only in the LF test and in writing the inserted LF. That makes the
streaming law a statement about lines, not about two different cut rules.

**The step as two fields.** `fold_step` builds its result from `fold_emit`
and `fold_final`, which walk the chunk in the same way, so the composition in
`fold_join_steps` reduces to those fields with no lemma about the pair. A
step that cleared the pending bytes at the start of each chunk would make
`fold_chunked` false while `fold_stream` still held; the seed's refused twin
evaluates that case.

**An independent cut.** `fold_cut` is written as its own scan rather than as
the length of `blank_split`'s prefix. If it reused the step's cut,
`fold_maximal` would hold for a step that cut at the first blank as well as
for one that cut at the last. As written, `fold_maximal` fails on `a b cdef`
at width five for a first-blank step.

**The laws do not fix the blank set.** Every law holds for any blank
classifier. `is_blank` is pinned by evaluation instead: the HT row breaks
after HT and the VT row does not break after VT.

**No local byte equality.** `is_blank` writes the two `eq_int` comparisons
that §79.1 names. It does not use `uint8_deceq_eq` or `is_ascii_space`.

## References

- POSIX `fold` — The Open Group Base Specifications —
  <https://pubs.opengroup.org/onlinepubs/9799919799/utilities/fold.html> —
  folding at a width, `-b` byte counting and `-s` breaking at blanks.

## Trust & derivation

1. **Spec.** Spec §79,
   [Folding lines at a byte width](../../../../spec/50-stdlib/79-byte-folding.md).
2. **Public API.** `FoldState` and `MkFoldState`, `fold_start`, `FoldStep` and
   `MkFoldStep`, `fold_step`, `fold_finish`, `is_blank`, `fold_line`,
   `fold_list`, `fold_bytes`, and the laws `fold_erase`, `fold_fits`,
   `fold_maximal`, `fold_chunked`, `fold_stream` and `fold_bounded`. Every
   other declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Carry a fold across chunks | [State and steps](#state-and-steps) |
   | Fold a whole input or one line | [Whole input](#whole-input) |
   | Read the per-byte rules | [The byte rules](#the-byte-rules) |
   | Read how a blank break is found | [Blank cuts](#blank-cuts) |
   | Connect two reads to the whole input | [Using it](#using-it) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List UInt8` or `Nat`, or a case analysis on constructors. Byte comparisons
   use the primitives `uint8_to_int` and `eq_int`. `fold_list` uses
   `split_lines` and `is_newline` from `Data.Text.Lines`. The `Bytes`
   operation uses the primitives `bytes_to_list` and `list_to_bytes`. The
   package uses `list_append`, `list_concat`, `take`, `filter` and `map`, and
   the `assoc` and `right_unit` proofs for `list_append` and the `append`
   proof for `filter`, from `Data.Collections.Derived`; `length` from
   `Data.Collections.List`; `lt_nat`, its attached proofs and
   `leq_nat_weaken_right` from `Data.Numeric.Nat.Order`; `IsTrue`,
   `leq_nat`, `bool_not` and `bool_or` from
   `Core.Classes.LawfulClasses`; and `cong`, `sym` and `trans` from
   `Core.Logic.Transport`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged. No law needs kernel conversion of
   `bytes_to_list` or `uint8_to_int`.
6. **Proof families.** `fold_erase` rests on `segments_erase` and
   `move_erase`. `fold_fits` rests on `segments_gather`. `fold_maximal` rests
   on `maximal_parts`, `segments_break`, `cut_take`, `cut_drop` and
   `cut_matches`. `fold_chunked` rests on `emit_append` and `final_append`.
   `fold_stream` rests on `stream_meaning`, `meaning_cut` and
   `records_meaning`. `fold_bounded` rests on `final_reach` and
   `final_clean`.
7. **Consumers.** The coreutils `fold` client.
8. **Validation.** A targeted elaborator test checks the trust identity set
   and the six laws at their stated types, evaluates the seed's rows and its
   refused twin, and runs mutation controls for the chunk boundary, the
   last-blank cut and the blank set.
