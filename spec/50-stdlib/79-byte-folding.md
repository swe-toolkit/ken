# 79. Folding lines at a byte width

> **Status: DRAFT v0 (SPEC-DATA-TEXT-FOLD).** This chapter contracts
> `Data.Text.Fold`; the catalog implementation and checked Completion laws
> are a separate delivery.

`Data.Text.Fold` belongs in `catalog/packages/Data/Text/Fold.ken.md`. It
provides the pure byte operation for `LC_ALL=C fold -b [-s] -w N`.
`at_blanks` selects `-s` behavior and `width` counts bytes, not characters
or display columns. In byte mode HT, BS and CR each occupy one byte. HT
is also a blank when choosing where to break. LF ends an input line.

## 1. State and byte transitions

```ken
pub data FoldState = MkFoldState (List UInt8)
export MkFoldState
pub const fold_start : FoldState = MkFoldState (Nil UInt8)

pub data FoldStep = MkFoldStep (List UInt8) FoldState
export MkFoldStep

pub fn fold_step (at_blanks : Bool) (width : Nat) (s : FoldState) (xs : List UInt8) : FoldStep
pub fn fold_finish (s : FoldState) : List UInt8

pub fn is_blank (b : UInt8) : Bool
```

Reuse [`Data.Text.Lines`](77-text-lines.md) `is_newline` to classify LF
(`0A`). `is_blank b` tests for HT (`09`) or SP (`20`), by comparing
`uint8_to_int b` with `9 : Int` and `32 : Int` using `eq_int`. It does
not use `uint8_deceq_eq` or `is_ascii_space`; in particular VT (`0B`) is
not a blank.

`MkFoldState pend` holds the pending bytes of the current output line in
order. `MkFoldStep emitted next` holds this call's emissions in order and
the state to carry forward. `fold_step` is a left fold over `xs`, with no
initial emissions. On each byte `c`, apply the first applicable rule:

1. If `c` is LF, emit `pend` followed by `c` and clear `pend`.
2. If `pend` is empty or its length is less than `width`, append `c` to
   `pend` without emitting anything.
3. If `at_blanks` is true and `pend` contains a blank, emit the prefix
   through its last blank (including that blank), followed by an inserted
   LF. Keep the suffix after the blank in `pend` and reapply the rule to
   `c` before reading the next byte. The emitted prefix is nonempty, so
   every retry has fewer pending bytes.
4. Otherwise emit `pend` followed by an inserted LF and set `pend` to
   the singleton containing `c`.

Reaching the width does not itself trigger a break. Only the next non-LF
byte can cause overflow, so a line of exactly `width` bytes gets no
extra LF at EOF or immediately before its input LF. At a chunk boundary
nothing is emitted or dropped; an empty chunk returns no emissions and
its starting state unchanged. `fold_finish (MkFoldState pend)` returns
`pend` as-is, inserting no LF.

States reached from `fold_start` contain no LF. For positive `width`, they
hold at most `width` bytes with either setting of `at_blanks`: LF clears
pending, an ordinary append uses available space, a blank break leaves
fewer than `width` bytes before retry, and the fallback holds one byte.
The bound is on carried pending bytes, not the emitted list, and does
not assert an invariant of an arbitrary value of the public constructor.

At `width = Zero` these rules behave as at width one: the empty pending
list still accepts one byte, and a nonempty list is full. The package is
total at zero; the client rejects `-w 0` to match the command's behavior.
Display-column mode (without `-b`) is excluded. Backspace can move the
column back and carriage return can reset it without ending the line.
Repeated such inputs can make the pending byte count unbounded even at
a fixed column width, so that mode does not meet the byte-state bound.

## 2. Whole-input meaning

```ken
pub fn fold_line (at_blanks : Bool) (width : Nat) (line : List UInt8) : List (List UInt8)
pub fn fold_list (at_blanks : Bool) (width : Nat) (xs : List UInt8) : List UInt8
pub fn fold_bytes (at_blanks : Bool) (width : Nat) (b : Bytes) : Bytes
```

`fold_line` segments a single line's contents. It returns no segments
for empty contents; every returned segment is nonempty. Use effective
width one at zero and `width` otherwise. If the remaining contents fit,
return them as the last segment. If they exceed the effective width,
cut after the last blank among the first effective-width bytes when
`at_blanks` is true and there is such a blank. Otherwise cut at the
effective width. Return that prefix as a segment and continue with the
suffix. A leading blank is a valid cut: the prefix then has one byte.

`fold_line` does not interpret record delimiters: its argument is already
one line's contents. On a direct call containing LF, the same segmentation
counts LF as a nonblank content byte. This makes the segment laws apply to
all lists without an LF-freeness premise. In the record operation below,
only LF-free contents reach `fold_line`.

`fold_list` takes records in order from §77 `split_lines xs`. For each
record, remove its final LF if present, apply `fold_line` to the contents,
and join the segments with one inserted LF between consecutive segments.
Restore that record's original LF if it had one, and concatenate the
results in order. In particular an empty terminated line keeps its LF,
empty input stays empty, and an unterminated final line gets no EOF LF.

`fold_bytes` returns `list_to_bytes (fold_list at_blanks width
(bytes_to_list b))`, using the structural byte view of
[§37.2.6](../30-surface/37-strings-collections.md). A streaming client
keeps `at_blanks` and `width` fixed, starts at `fold_start`, emits each
step's bytes and carries its state unchanged into the next step. At EOF
it emits `fold_finish` of the final state once. The package does not
parse options, read or write chunks, or handle I/O failures.

## 3. Completion laws

The six theorems below are the Completion obligations. The first three
state segmentation before inserted LFs are materialized as bytes.
`fold_nonempty` tests whether its argument is a `Cons`. `fold_cut` is one
past the zero-based position of the last blank in `take UInt8 width line`
if `at_blanks` is true and that prefix contains a blank, and `width`
otherwise. `fold_drop n line` discards up to the first `n` bytes,
returning the remaining suffix in order. These helpers and the state
helpers in the law types are private.

```ken
fn fold_nonempty (line : List UInt8) : Bool =
  match line {
    Nil ↦ False;
    Cons x rest ↦ True
  }

fn fold_cut (at_blanks : Bool) (width : Nat) (line : List UInt8) : Nat
fn fold_drop (n : Nat) (line : List UInt8) : List UInt8

pub theorem fold_erase (at_blanks : Bool) (width : Nat) (line : List UInt8)
    : Equal (List UInt8) (list_concat UInt8 (fold_line at_blanks width line)) line

pub theorem fold_fits (at_blanks : Bool) (width : Nat) (line : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
      (nonempty : IsTrue (fold_nonempty line))
      (fits : IsTrue (leq_nat (length UInt8 line) width))
    : Equal (List (List UInt8))
        (fold_line at_blanks width line)
        (Cons (List UInt8) line (Nil (List UInt8)))

pub theorem fold_maximal (at_blanks : Bool) (width : Nat) (line : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
      (wide : IsTrue (lt_nat width (length UInt8 line)))
    : Equal (List (List UInt8))
        (fold_line at_blanks width line)
        (Cons (List UInt8)
          (take UInt8 (fold_cut at_blanks width line) line)
          (fold_line at_blanks width (fold_drop (fold_cut at_blanks width line) line)))
```

`fold_join_steps` composes two steps without finalizing between them.
`fold_emissions`, `fold_next` and `fold_pending` project the fields used
in the streaming and bound statements.

```ken
fn fold_join_steps (at_blanks : Bool) (width : Nat) (s : FoldState)
    (a : List UInt8) (b : List UInt8) : FoldStep =
  match fold_step at_blanks width s a {
    MkFoldStep e1 s1 ↦ match fold_step at_blanks width s1 b {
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

pub theorem fold_chunked (at_blanks : Bool) (width : Nat) (s : FoldState)
      (a : List UInt8) (b : List UInt8)
    : Equal FoldStep
        (fold_step at_blanks width s (list_append UInt8 a b))
        (fold_join_steps at_blanks width s a b)

pub theorem fold_stream (at_blanks : Bool) (width : Nat) (xs : List UInt8)
    : Equal (List UInt8)
        (list_append UInt8
          (fold_emissions (fold_step at_blanks width fold_start xs))
          (fold_finish (fold_next (fold_step at_blanks width fold_start xs))))
        (fold_list at_blanks width xs)

pub theorem fold_bounded (at_blanks : Bool) (width : Nat) (xs : List UInt8)
      (positive : IsTrue (lt_nat Zero width))
    : (held : IsTrue (leq_nat
        (length UInt8 (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
        width)) ×
      Equal (List UInt8)
        (filter UInt8 is_newline (fold_pending (fold_next (fold_step at_blanks width fold_start xs))))
        (Nil UInt8)
```

1. `fold_erase` lets a client concatenate the segments to recover the
   original content, with no need to identify inserted LF in byte output.
2. `fold_fits` rules out a break in nonempty content that already fits.
   This includes a fitting final segment before input LF or EOF.
3. `fold_maximal` locates the next inserted break only when the remaining
   contents overflow. The cut takes at least one and at most `width`
   bytes for positive `width`. Thus `fold_fits` and repeated
   `fold_maximal` imply the width bound on output segments; this is not a
   seventh law.
4. `fold_chunked` gives the same emissions and final state as one step on
   the concatenation, from any `s`. A client can change the read sizes
   without changing either field of the composed result.
5. `fold_stream` identifies those emissions plus EOF finalization, from
   `fold_start`, with the record-based whole-input meaning. Together with
   `fold_chunked` it connects the streamed client to `fold_list`.
6. `fold_bounded` lets a client rely on the positive-width pending bound
   and the absence of LF in carried state initialized by `fold_start`.

## 4. Reuse and trust

Reuse `list_append`, `list_concat`, `take` and `filter` from
`Data.Collections.Derived`, `length` from `Data.Collections.List`,
`lt_nat` from `Data.Numeric.Nat.Order`, and `IsTrue` and `leq_nat` from
`Core.Classes.LawfulClasses`. Reuse the existing `UInt8` comparison
vocabulary and byte views. The package needs no primitive, kernel,
surface or host change and must add no identity to `trusted_base()`.

## 5. Future conformance seed scope

The future seed is to compare whole and split feeds with `at_blanks`
true and width four. On `ab  cdefgh`, either one feed or `ab  c` followed
by `defgh` yields `ab  /cdef/gh`, with `/` denoting LF. The refused twin
clears only the pending bytes at the boundary after `ab  c`; it retains
the emission `ab  /` but loses the pending `c`, yielding `ab  /defg/h`
instead. A width-four pair distinguishes HT from VT: `ab` HT `cdefgh`
yields `ab` HT `/cdef/gh`, whereas `ab` VT `cdefgh` yields `ab` VT
`c/defg/h`. At width five, SP `abcdefg` yields SP `/abcde/fg`, pinning the
blank at offset zero as a cut rather than a missing blank. These are
future seed requirements, not a conformance execution or proof claim.
