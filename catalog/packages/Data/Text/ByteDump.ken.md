# Hexadecimal byte dumps

`Data.Text.ByteDump` is the pure operation behind `LC_ALL=C od -t x1`, with
octal, hexadecimal or no addresses and with or without `-v`. `dump_rows`
cuts the input into rows of sixteen bytes, `dump_entries` squeezes repeated
rows into markers unless asked not to, and `byte_dump` renders the result as
ASCII display bytes. Five laws fix the rows, their offsets, the squeeze and
the address numerals on every input.

## Contents

- [Motivation](#motivation)
- [Definition](#definition)
- [Using it](#using-it)
- [Laws & proofs](#laws--proofs)
- [Design notes](#design-notes)
- [References](#references)
- [Trust & derivation](#trust--derivation)

## Motivation

`od -t x1` prints each run of sixteen input bytes as one line: an address,
then each byte as a space and two lowercase hexadecimal digits. Without
`-v`, a full line equal to the line before it is replaced by a single `*`
line for the whole run. The last line is the address of the end of the input.
Its numerals have a minimum width, seven octal or six hexadecimal digits,
and grow past it with no wrap.

A display is not the right thing to reason about: `*` hides how many rows it
stands for, and an addressless dump hides even where they were. So the
package separates a structured layer from the renderer. `dump_rows` and
`dump_entries` give the rows and the squeezed entries as values,
`dump_expand` recovers the rows from the entries, and `dump_address_digits`
gives a numeral as a digit list that `dump_read_address` reads back. The laws
are stated on that layer; `byte_dump` only draws it. Parsing options,
reading files and the other `od` formats are client work.

The contract is spec §84, [Hexadecimal byte
dumps](../../../../spec/50-stdlib/84-byte-dump.md).

## Definition

### The operations

A row is an offset and a payload. An entry is a data row or a repeat marker
`DumpRepeat more`, which stands for `more + 1` omitted rows. A radix chooses
octal or hexadecimal numerals; `None` in its place means no addresses.

```ken
import Core.Classes.LawfulClasses
  (IsTrue, bool_not, leq_nat, uint8_deceq_complete, uint8_deceq_eq, uint8_deceq_sound)

import Core.Logic.Compare (list_eq)

import Core.Logic.Conjunction (And)

import Core.Logic.Transport (cong, sym, trans)

import Data.Collections.Derived (list_append, list_concat, map, reverse, reverse_length)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (add, mul, nat_to_int)

import Data.Numeric.Nat.Order (leq_nat_add_right_bound, leq_nat_weaken_right, lt_nat)

pub data DumpRow = MkDumpRow Nat (List UInt8)

export MkDumpRow

pub data DumpEntry = DumpData DumpRow | DumpRepeat Nat

export DumpData

export DumpRepeat

pub data DumpRadix = DumpOctal | DumpHexadecimal

export DumpOctal

export DumpHexadecimal

pub fn dump_rows (xs : List UInt8) : List DumpRow = dump_fill Zero dump_last_slot (Nil UInt8) xs

pub fn dump_end (xs : List UInt8) : Nat = length UInt8 xs

pub fn dump_entries (verbose : Bool) (xs : List UInt8) : List DumpEntry =
  match verbose {
    True ↦ map DumpRow DumpEntry DumpData (dump_rows xs);
    False ↦ dump_squeeze (dump_rows xs)
  }

pub fn dump_expand (entries : List DumpEntry) : Option (List DumpRow) =
  dump_expand_after (None DumpRow) entries

pub fn byte_hex (byte : UInt8) : List UInt8 =
  Cons UInt8 (dump_glyph (div_int (uint8_to_int byte) (16 : Int)))
  (Cons UInt8 (dump_glyph (mod_int (uint8_to_int byte) (16 : Int)))
  (Nil UInt8))

pub fn dump_address_digits (radix : DumpRadix) (offset : Nat) : List Nat =
  dump_finish radix (dump_count_from (dump_base radix) offset (Nil Nat))

pub fn dump_read_address (radix : DumpRadix) (digits : List Nat) : Option Nat =
  match digits {
    Nil ↦ None Nat;
    Cons _ _ ↦ dump_read_from (dump_base radix) Zero digits
  }

pub fn byte_dump_list
      (address : Option DumpRadix) (verbose : Bool) (xs : List UInt8)
    : List UInt8 =
  dump_render address (Nil Nat) (dump_entries verbose xs) (dump_end_line address (dump_end xs))

pub fn byte_dump (address : Option DumpRadix) (verbose : Bool) (input : Bytes) : Bytes =
  list_to_bytes (byte_dump_list address verbose (bytes_to_list input))
```

### Cutting rows

`dump_fill` walks the input once. It collects the current row in reverse and
counts the slots left after the byte in hand, starting at fifteen. When none
are left, the row is complete: it is reversed once and emitted at its offset,
and the next row starts sixteen bytes further on. At the end of the input,
`dump_flush` emits the partial row if it holds any byte, so there is no empty
row even for empty input.

```ken
const dump_width : Nat =
  Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
  Zero)))))))))))))))

const dump_last_slot : Nat =
  Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))))))))

fn dump_fill (offset : Nat) (left : Nat) (row : List UInt8) (xs : List UInt8) : List DumpRow =
  match xs {
    Nil ↦ dump_flush offset row;
    Cons byte rest ↦
      match left {
        Zero ↦
          Cons
            DumpRow
            (MkDumpRow offset (reverse UInt8 (Cons UInt8 byte row)))
            (dump_fill (add offset dump_width) dump_last_slot (Nil UInt8) rest);
        Suc more ↦ dump_fill offset more (Cons UInt8 byte row) rest
      }
  }

fn dump_flush (offset : Nat) (row : List UInt8) : List DumpRow =
  match row {
    Nil ↦ Nil DumpRow;
    Cons byte rest ↦ Cons DumpRow (MkDumpRow offset (reverse UInt8 row)) (Nil DumpRow)
  }
```

### Squeezing repeats

`dump_squeeze` keeps the first row and lets `dump_after` compare each later
row with the last row kept, counting how many it omits. The comparison is
byte for byte, with `list_eq` over the lawful `DecEq UInt8` instance, and
its result goes to `dump_after_case` as an argument. When a row differs,
`dump_marker` emits one repeat for the omitted run, if there was one, before
the new row. A short final row never equals a full one, so it is always kept.

```ken
fn dump_payload (row : DumpRow) : List UInt8 =
  match row {
    MkDumpRow offset payload ↦ payload
  }

fn dump_squeeze (rows : List DumpRow) : List DumpEntry =
  match rows {
    Nil ↦ Nil DumpEntry;
    Cons row rest ↦ Cons DumpEntry (DumpData row) (dump_after row Zero rest)
  }

fn dump_after (previous : DumpRow) (omitted : Nat) (rows : List DumpRow) : List DumpEntry =
  match rows {
    Nil ↦ dump_marker omitted (Nil DumpEntry);
    Cons row rest ↦
      dump_after_case
        previous
        omitted
        row
        rest
        (list_eq UInt8 uint8_deceq_eq (dump_payload previous) (dump_payload row))
  }

fn dump_after_case
      (previous : DumpRow) (omitted : Nat) (row : DumpRow) (rest : List DumpRow) (same : Bool)
    : List DumpEntry =
  match same {
    True ↦ dump_after previous (Suc omitted) rest;
    False ↦ dump_marker omitted (Cons DumpEntry (DumpData row) (dump_after row Zero rest))
  }

fn dump_marker (omitted : Nat) (tail : List DumpEntry) : List DumpEntry =
  match omitted {
    Zero ↦ tail;
    Suc more ↦ Cons DumpEntry (DumpRepeat more) tail
  }
```

### Expanding entries

`dump_expand_after` remembers the data row just expanded, or nothing after a
repeat or at the start. A repeat needs a remembered row with exactly sixteen
bytes; `dump_full_length` tests that. The repeat then contributes `more + 1`
copies of that payload, each sixteen bytes after the one before, and
`dump_prepend` passes `None` through.

```ken
fn dump_expand_after
      (previous : Option DumpRow) (entries : List DumpEntry)
    : Option (List DumpRow) =
  match entries {
    Nil ↦ Some (List DumpRow) (Nil DumpRow);
    Cons entry rest ↦
      match entry {
        DumpData row ↦
          dump_prepend
            (Cons DumpRow row (Nil DumpRow))
            (dump_expand_after (Some DumpRow row) rest);
        DumpRepeat more ↦
          match previous {
            None ↦ None (List DumpRow);
            Some row ↦
              match row {
                MkDumpRow offset payload ↦
                  dump_expand_repeat
                    offset
                    payload
                    more
                    rest
                    (dump_full_length (length UInt8 payload))
              }
          }
      }
  }

fn dump_expand_repeat
      (offset : Nat) (payload : List UInt8) (more : Nat) (rest : List DumpEntry) (full : Bool)
    : Option (List DumpRow) =
  match full {
    False ↦ None (List DumpRow);
    True ↦
      dump_prepend
        (dump_copies offset payload (Suc more))
        (dump_expand_after (None DumpRow) rest)
  }

fn dump_full_length (n : Nat) : Bool =
  match leq_nat dump_width n {
    False ↦ False;
    True ↦ leq_nat n dump_width
  }

fn dump_prepend (rows : List DumpRow) (rest : Option (List DumpRow)) : Option (List DumpRow) =
  match rest {
    None ↦ None (List DumpRow);
    Some tail ↦ Some (List DumpRow) (list_append DumpRow rows tail)
  }

fn dump_copies (offset : Nat) (payload : List UInt8) (count : Nat) : List DumpRow =
  match count {
    Zero ↦ Nil DumpRow;
    Suc more ↦
      Cons
        DumpRow
        (MkDumpRow (add offset dump_width) payload)
        (dump_copies (add offset dump_width) payload more)
  }
```

### Address numerals

A numeral is built by counting. `dump_increment` adds one to a digit list
held least significant digit first, carrying into the rest when a digit
reaches the base. `dump_count_from` applies it once per unit of the offset,
in tail position. `dump_finish` pads the count with zeros to the radix's
minimum width and reverses it once into reading order, so `dump_address_digits`
is the finished count from zero. `dump_read_from` reads a numeral back,
refusing a digit outside the base; the empty list reads as `None`.

```ken
const dump_eight : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))

fn dump_base (radix : DumpRadix) : Nat =
  match radix {
    DumpOctal ↦ dump_eight;
    DumpHexadecimal ↦ dump_width
  }

fn dump_min_width (radix : DumpRadix) : Nat =
  match radix {
    DumpOctal ↦ Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))));
    DumpHexadecimal ↦ Suc (Suc (Suc (Suc (Suc (Suc Zero)))))
  }

fn dump_increment (base : Nat) (digits : List Nat) : List Nat =
  match digits {
    Nil ↦ Cons Nat (Suc Zero) (Nil Nat);
    Cons digit rest ↦ dump_bump base digit rest (lt_nat (Suc digit) base)
  }

fn dump_bump (base : Nat) (digit : Nat) (rest : List Nat) (fits : Bool) : List Nat =
  match fits {
    True ↦ Cons Nat (Suc digit) rest;
    False ↦ Cons Nat Zero (dump_increment base rest)
  }

fn dump_count_from (base : Nat) (n : Nat) (acc : List Nat) : List Nat =
  match n {
    Zero ↦ acc;
    Suc m ↦ dump_count_from base m (dump_increment base acc)
  }

fn dump_pad (width : Nat) (digits : List Nat) : List Nat =
  match width {
    Zero ↦ digits;
    Suc more ↦
      match digits {
        Nil ↦ Cons Nat Zero (dump_pad more (Nil Nat));
        Cons digit rest ↦ Cons Nat digit (dump_pad more rest)
      }
  }

fn dump_finish (radix : DumpRadix) (acc : List Nat) : List Nat =
  reverse Nat (dump_pad (dump_min_width radix) acc)

fn dump_read_from (base : Nat) (acc : Nat) (digits : List Nat) : Option Nat =
  match digits {
    Nil ↦ Some Nat acc;
    Cons digit rest ↦ dump_read_digit base acc digit rest (lt_nat digit base)
  }

fn dump_read_digit
      (base : Nat) (acc : Nat) (digit : Nat) (rest : List Nat) (ok : Bool)
    : Option Nat =
  match ok {
    False ↦ None Nat;
    True ↦ dump_read_from base (add (mul acc base) digit) rest
  }
```

### Rendering

`dump_glyphs` maps each digit to `0`–`9` or `a`–`f`, and `byte_hex` writes a
byte as its two digits through the same glyphs. `dump_render` draws the
entries in order. It carries the address count alongside them and advances
it by each row's length, or by sixteen bytes per row a marker omits, so each
address costs only the counting between rows. A data row is the finished
count, then a space and two digits per byte, then LF; a marker is `*` and
LF. `dump_end_line` draws the end address through `dump_address_digits`,
which finishes and draws its digits the same way.

```ken
fn dump_glyph (value : Int) : UInt8 =
  int_to_uint8_raw
    (match leq_int value (9 : Int) {
      True ↦ add_int (48 : Int) value;
      False ↦ add_int (87 : Int) value
    })

fn dump_glyphs (digits : List Nat) : List UInt8 =
  map Nat UInt8 (λdigit. dump_glyph (nat_to_int digit)) digits

fn dump_row_address (address : Option DumpRadix) (state : List Nat) : List UInt8 =
  match address {
    None ↦ Nil UInt8;
    Some radix ↦ dump_glyphs (dump_finish radix state)
  }

fn dump_advance (address : Option DumpRadix) (n : Nat) (state : List Nat) : List Nat =
  match address {
    None ↦ state;
    Some radix ↦ dump_count_from (dump_base radix) n state
  }

fn dump_payload_glyphs (payload : List UInt8) (tail : List UInt8) : List UInt8 =
  match payload {
    Nil ↦ tail;
    Cons byte rest ↦
      Cons
        UInt8
        (32 : UInt8)
        (list_append UInt8 (byte_hex byte) (dump_payload_glyphs rest tail))
  }

fn dump_render
      (address : Option DumpRadix)
      (state : List Nat)
      (entries : List DumpEntry)
      (tail : List UInt8)
    : List UInt8 =
  match entries {
    Nil ↦ tail;
    Cons entry rest ↦
      match entry {
        DumpData row ↦
          match row {
            MkDumpRow offset payload ↦
              list_append
                UInt8
                (dump_row_address address state)
                (dump_payload_glyphs
                  payload
                  (Cons
                    UInt8
                    (10 : UInt8)
                    (dump_render
                      address
                      (dump_advance address (length UInt8 payload) state)
                      rest
                      tail)))
          };
        DumpRepeat more ↦
          Cons UInt8 (42 : UInt8)
          (Cons UInt8 (10 : UInt8)
          (dump_render
            address
            (dump_advance address (mul (Suc more) dump_width) state)
            rest
            tail))
      }
  }

fn dump_end_line (address : Option DumpRadix) (end : Nat) : List UInt8 =
  match address {
    None ↦ Nil UInt8;
    Some radix ↦
      list_append
        UInt8
        (dump_glyphs (dump_address_digits radix end))
        (Cons UInt8 (10 : UInt8) (Nil UInt8))
  }
```

## Using it

A client that needs the rows a non-verbose dump stands for gets them back
from the entries: `squeeze_expand` says the expansion is exactly the
partition `dump_rows` gives. The example rebuilds the input bytes from the
expanded entries.

```ken example
fn dump_example_bytes (rows : Option (List DumpRow)) : List UInt8 =
  match rows {
    None ↦ Nil UInt8;
    Some found ↦
      list_concat
        UInt8
        (map
          DumpRow
          (List UInt8)
          (λrow.
            match row {
              MkDumpRow offset payload ↦ payload
            })
          found)
  }

theorem dump_example_recovers
      (xs : List UInt8)
    : Equal (List UInt8) (dump_example_bytes (dump_expand (dump_entries False xs))) xs =
  J
    (λfound _. Equal (List UInt8) (dump_example_bytes found) xs)
    (dump_rows_concat xs).1
    (sym
      (Option (List DumpRow))
      (dump_expand (dump_entries False xs))
      (Some (List DumpRow) (dump_rows xs))
      (squeeze_expand xs))
```

## Laws & proofs

### Side conditions

These are the spec's predicates for the law statements. `dump_full` asks for
sixteen bytes. `dump_widths` asks every row but the last to be full and the
last to hold one to sixteen bytes. `dump_offsets_from` asks the rows to sit
sixteen bytes apart from a start. `dump_canonical` asks a non-verbose entry
list to start with a data row, to follow no repeat with another, to follow
no row with a data row whose full payload equals it, and to stop after a
short row.

```ken
fn dump_full (row : DumpRow) : Omega = Equal Nat (length UInt8 (dump_payload row)) dump_width

fn dump_widths (rows : List DumpRow) : Omega =
  match rows {
    Nil ↦ Top;
    Cons row rest ↦
      match rest {
        Nil ↦
          And
            (IsTrue (lt_nat Zero (length UInt8 (dump_payload row))))
            (IsTrue (leq_nat (length UInt8 (dump_payload row)) dump_width));
        Cons _ _ ↦ And (dump_full row) (dump_widths rest)
      }
  }

fn dump_offsets_from (offset : Nat) (rows : List DumpRow) : Omega =
  match rows {
    Nil ↦ Top;
    Cons row rest ↦
      match row {
        MkDumpRow actual payload ↦
          And (Equal Nat actual offset) (dump_offsets_from (add offset dump_width) rest)
      }
  }

fn dump_full_differs (previous : DumpRow) (row : DumpRow) : Omega =
  dump_full row → Equal (List UInt8) (dump_payload previous) (dump_payload row) → Bottom

fn dump_canonical_after
      (previous : DumpRow) (after_repeat : Bool) (entries : List DumpEntry)
    : Omega =
  match entries {
    Nil ↦ Top;
    Cons entry rest ↦
      And
        (dump_full previous)
        (match entry {
          DumpData row ↦
            And (dump_full_differs previous row) (dump_canonical_after row False rest);
          DumpRepeat more ↦
            And (IsTrue (bool_not after_repeat)) (dump_canonical_after previous True rest)
        })
  }

fn dump_canonical (entries : List DumpEntry) : Omega =
  match entries {
    Nil ↦ Top;
    Cons entry rest ↦
      match entry {
        DumpData row ↦ dump_canonical_after row False rest;
        DumpRepeat more ↦ Bottom
      }
  }
```

### The five laws

**Rows.** Concatenating the payloads gives back the input, and the widths are
fixed except at the end.

```ken
pub theorem dump_rows_concat
      (xs : List UInt8)
    : And
        (Equal
          (List UInt8)
          (list_concat UInt8 (map DumpRow (List UInt8) dump_payload (dump_rows xs)))
          xs)
        (dump_widths (dump_rows xs)) =
  (dump_fill_concat xs Zero dump_last_slot (Nil UInt8),
    dump_fill_widths xs Zero dump_last_slot (Nil UInt8) Proved)
```

**Offsets.** The rows start at zero and sit sixteen bytes apart, verbose
entries are the rows in order, and the end address is the input length.

```ken
pub theorem dump_verbose_shape
      (xs : List UInt8)
    : And (dump_offsets_from Zero (dump_rows xs))
      (And
        (Equal
          (List DumpEntry)
          (dump_entries True xs)
          (map DumpRow DumpEntry DumpData (dump_rows xs)))
      (Equal Nat (dump_end xs) (length UInt8 xs))) =
  (dump_fill_offsets xs Zero dump_last_slot (Nil UInt8), (Refl, Refl))
```

**Expansion.** Expanding the non-verbose entries gives exactly the rows.

```ken
pub theorem squeeze_expand
      (xs : List UInt8)
    : Equal
        (Option (List DumpRow))
        (dump_expand (dump_entries False xs))
        (Some (List DumpRow) (dump_rows xs)) =
  dump_squeeze_expand
    (dump_rows xs)
    Zero
    (dump_fill_widths xs Zero dump_last_slot (Nil UInt8) Proved)
    (dump_fill_offsets xs Zero dump_last_slot (Nil UInt8))
```

**Canonical squeeze.** The non-verbose entries are canonical.

```ken
pub theorem squeeze_canonical (xs : List UInt8) : dump_canonical (dump_entries False xs) =
  dump_squeeze_canonical
    (dump_rows xs)
    (dump_fill_widths xs Zero dump_last_slot (Nil UInt8) Proved)
```

**Numerals.** Reading a numeral back gives the offset in both radixes.

```ken
pub theorem address_roundtrip
      (radix : DumpRadix) (offset : Nat)
    : Equal
        (Option Nat)
        (dump_read_address radix (dump_address_digits radix offset))
        (Some Nat offset) =
  match radix {
    DumpOctal ↦
      dump_roundtrip_at DumpOctal (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))) offset Proved Proved;
    DumpHexadecimal ↦
      dump_roundtrip_at DumpHexadecimal (Suc (Suc (Suc (Suc (Suc Zero))))) offset Proved Proved
  }
```

### Rows

`dump_fill_concat` follows `dump_fill` through the input with the reversed
partial row in front, so the payloads always add up to that row and the rest.
`dump_fill_widths` carries the invariant that the slots left and the bytes
held add up to fifteen; a row emitted with no slot left therefore has sixteen
bytes, and a flushed row has between one and sixteen. `dump_fill_offsets`
shows each row is emitted at the offset in hand.

```ken
theorem dump_row_step
      (byte : UInt8) (row : List UInt8) (rest : List UInt8)
    : Equal
        (List UInt8)
        (list_append UInt8 (reverse UInt8 (Cons UInt8 byte row)) rest)
        (list_append UInt8 (reverse UInt8 row) (Cons UInt8 byte rest)) =
  let row_then_byte : List UInt8 =
    list_append UInt8 (reverse UInt8 row) (Cons UInt8 byte (Nil UInt8))
  in
    trans
      (List UInt8)
      (list_append UInt8 (reverse UInt8 (Cons UInt8 byte row)) rest)
      (list_append UInt8 row_then_byte rest)
      (list_append UInt8 (reverse UInt8 row) (Cons UInt8 byte rest))
      (cong
        (List UInt8)
        (List UInt8)
        (reverse UInt8 (Cons UInt8 byte row))
        row_then_byte
        (λturned. list_append UInt8 turned rest)
        (reverse::cons UInt8 byte row))
      ((proof assoc for list_append)
        UInt8
        (reverse UInt8 row)
        (Cons UInt8 byte (Nil UInt8))
        rest)

theorem dump_fill_concat
      (xs : List UInt8)
    : (offset : Nat)
      → (left : Nat)
      → (row : List UInt8)
      → Equal
        (List UInt8)
        (list_concat
          UInt8
          (map DumpRow (List UInt8) dump_payload (dump_fill offset left row xs)))
        (list_append UInt8 (reverse UInt8 row) xs) =
  match xs {
    Nil ↦
      λoffset.
        λleft.
          λrow.
            match row {
              Nil ↦ Proved;
              Cons byte rest ↦ Refl
            };
    Cons byte rest ↦
      λoffset.
        λleft.
          λrow.
            match left {
              Zero ↦
                trans
                  (List UInt8)
                  (list_append
                    UInt8
                    (reverse UInt8 (Cons UInt8 byte row))
                    (list_concat
                      UInt8
                      (map
                        DumpRow
                        (List UInt8)
                        dump_payload
                        (dump_fill (add offset dump_width) dump_last_slot (Nil UInt8) rest))))
                  (list_append UInt8 (reverse UInt8 (Cons UInt8 byte row)) rest)
                  (list_append UInt8 (reverse UInt8 row) (Cons UInt8 byte rest))
                  (cong
                    (List UInt8)
                    (List UInt8)
                    (list_concat
                      UInt8
                      (map
                        DumpRow
                        (List UInt8)
                        dump_payload
                        (dump_fill (add offset dump_width) dump_last_slot (Nil UInt8) rest)))
                    rest
                    (list_append UInt8 (reverse UInt8 (Cons UInt8 byte row)))
                    (dump_fill_concat rest (add offset dump_width) dump_last_slot (Nil UInt8)))
                  (dump_row_step byte row rest);
              Suc more ↦
                trans
                  (List UInt8)
                  (list_concat
                    UInt8
                    (map
                      DumpRow
                      (List UInt8)
                      dump_payload
                      (dump_fill offset more (Cons UInt8 byte row) rest)))
                  (list_append UInt8 (reverse UInt8 (Cons UInt8 byte row)) rest)
                  (list_append UInt8 (reverse UInt8 row) (Cons UInt8 byte rest))
                  (dump_fill_concat rest offset more (Cons UInt8 byte row))
                  (dump_row_step byte row rest)
            }
  }

theorem dump_widths_full
      (row : DumpRow)
    : (rows : List DumpRow)
      → dump_full row
      → dump_widths rows
      → dump_widths (Cons DumpRow row rows) =
  λrows.
    match rows {
      Nil ↦
        λfull.
          λrest_ok.
            (J
              (λn _.IsTrue (lt_nat Zero n))
              Proved
              (sym Nat (length UInt8 (dump_payload row)) dump_width full),
              J
                (λn _.IsTrue (leq_nat n dump_width))
                Proved
                (sym Nat (length UInt8 (dump_payload row)) dump_width full));
      Cons next more ↦ λfull. λrest_ok. (full, rest_ok)
    }

theorem dump_widths_tail
      (row : DumpRow)
    : (rest : List DumpRow) → dump_widths (Cons DumpRow row rest) → dump_widths rest =
  λrest.
    match rest {
      Nil ↦ λw. Proved;
      Cons next more ↦ λw. w.2
    }

theorem dump_widths_head
      (row : DumpRow)
      (next : DumpRow)
      (rest : List DumpRow)
      (w : dump_widths (Cons DumpRow row (Cons DumpRow next rest)))
    : dump_full row =
  w.1

theorem dump_widths_drop
      (previous : DumpRow)
      (row : DumpRow)
      (rest : List DumpRow)
      (w : dump_widths (Cons DumpRow previous (Cons DumpRow row rest)))
    : dump_widths (Cons DumpRow previous rest) =
  dump_widths_full previous rest w.1 (dump_widths_tail row rest w.2)

theorem dump_last_bounds
      (payload : List UInt8)
      (n : Nat)
      (len : Equal Nat (length UInt8 payload) (Suc n))
      (bound : Equal Bool (leq_nat (Suc n) dump_width) True)
    : And
        (IsTrue (lt_nat Zero (length UInt8 payload)))
        (IsTrue (leq_nat (length UInt8 payload) dump_width)) =
  (J (λm _.IsTrue (lt_nat Zero m)) Proved (sym Nat (length UInt8 payload) (Suc n) len),
    J (λm _.IsTrue (leq_nat m dump_width)) bound (sym Nat (length UInt8 payload) (Suc n) len))

theorem dump_fill_last_bound
      (left : Nat) (n : Nat) (fits : Equal Nat (add left (Suc n)) dump_last_slot)
    : Equal Bool (leq_nat (Suc n) dump_width) True =
  leq_nat_weaken_right
    (Suc n)
    dump_last_slot
    (trans
      Bool
      (leq_nat (Suc n) dump_last_slot)
      (leq_nat (Suc n) (add left (Suc n)))
      True
      (sym
        Bool
        (leq_nat (Suc n) (add left (Suc n)))
        (leq_nat (Suc n) dump_last_slot)
        (cong Nat Bool (add left (Suc n)) dump_last_slot (λm. leq_nat (Suc n) m) fits))
      (leq_nat_add_right_bound left (Suc n)))

theorem dump_fill_widths
      (xs : List UInt8)
    : (offset : Nat)
      → (left : Nat)
      → (row : List UInt8)
      → Equal Nat (add left (length UInt8 row)) dump_last_slot
      → dump_widths (dump_fill offset left row xs) =
  match xs {
    Nil ↦
      λoffset.
        λleft.
          λrow.
            match row {
              Nil ↦ λfits. Proved;
              Cons byte rest ↦
                λfits.
                  dump_last_bounds
                    (reverse UInt8 (Cons UInt8 byte rest))
                    (length UInt8 rest)
                    (reverse_length UInt8 (Cons UInt8 byte rest))
                    (dump_fill_last_bound left (length UInt8 rest) fits)
            };
    Cons byte rest ↦
      λoffset.
        λleft.
          λrow.
            match left {
              Zero ↦
                λfits.
                  dump_widths_full
                    (MkDumpRow offset (reverse UInt8 (Cons UInt8 byte row)))
                    (dump_fill (add offset dump_width) dump_last_slot (Nil UInt8) rest)
                    (trans
                      Nat
                      (length UInt8 (reverse UInt8 (Cons UInt8 byte row)))
                      (Suc (length UInt8 row))
                      dump_width
                      (reverse_length UInt8 (Cons UInt8 byte row))
                      (cong
                        Nat
                        Nat
                        (length UInt8 row)
                        dump_last_slot
                        Suc
                        (trans
                          Nat
                          (length UInt8 row)
                          (add Zero (length UInt8 row))
                          dump_last_slot
                          (sym
                            Nat
                            (add Zero (length UInt8 row))
                            (length UInt8 row)
                            ((proof zero_l for add) (length UInt8 row)))
                          fits)))
                    (dump_fill_widths
                      rest
                      (add offset dump_width)
                      dump_last_slot
                      (Nil UInt8)
                      Proved);
              Suc more ↦
                λfits.
                  dump_fill_widths
                    rest
                    offset
                    more
                    (Cons UInt8 byte row)
                    (trans
                      Nat
                      (add more (Suc (length UInt8 row)))
                      (add (Suc more) (length UInt8 row))
                      dump_last_slot
                      (sym
                        Nat
                        (add (Suc more) (length UInt8 row))
                        (Suc (add more (length UInt8 row)))
                        ((proof suc_l for add) more (length UInt8 row)))
                      fits)
            }
  }

theorem dump_fill_offsets
      (xs : List UInt8)
    : (offset : Nat)
      → (left : Nat)
      → (row : List UInt8)
      → dump_offsets_from offset (dump_fill offset left row xs) =
  match xs {
    Nil ↦
      λoffset.
        λleft.
          λrow.
            match row {
              Nil ↦ Proved;
              Cons byte rest ↦ (Refl, Proved)
            };
    Cons byte rest ↦
      λoffset.
        λleft.
          λrow.
            match left {
              Zero ↦
                (Refl,
                  dump_fill_offsets rest (add offset dump_width) dump_last_slot (Nil UInt8));
              Suc more ↦ dump_fill_offsets rest offset more (Cons UInt8 byte row)
            }
  }
```

### Byte equality

`dump_same_sound` and `dump_same_refl` relate `list_eq` over the lawful
`DecEq UInt8` instance to equality of byte lists.

```ken
theorem dump_cons_eq
      (x : UInt8)
      (y : UInt8)
      (xs : List UInt8)
      (ys : List UInt8)
      (ex : Equal UInt8 x y)
      (es : Equal (List UInt8) xs ys)
    : Equal (List UInt8) (Cons UInt8 x xs) (Cons UInt8 y ys) =
  J
    (λz _. Equal (List UInt8) (Cons UInt8 x xs) (Cons UInt8 z ys))
    (cong (List UInt8) (List UInt8) xs ys (Cons UInt8 x) es)
    ex

theorem dump_same_sound
      (xs : List UInt8)
    : (ys : List UInt8)
      → Equal Bool (list_eq UInt8 uint8_deceq_eq xs ys) True
      → Equal (List UInt8) xs ys =
  match xs {
    Nil ↦
      λys.
        match ys {
          Nil ↦ λh. Proved;
          Cons y rest ↦ λh. absurd h
        };
    Cons x rest ↦
      λys.
        match ys {
          Nil ↦ λh. absurd h;
          Cons y more ↦
            λh.
              match uint8_deceq_eq x y eqn : same {
                True ↦
                  dump_cons_eq
                    x
                    y
                    rest
                    more
                    (uint8_deceq_sound x y same)
                    (dump_same_sound
                      rest
                      more
                      (J
                        (λb _.
                          Equal
                            Bool
                            (match b {
                              True ↦ list_eq UInt8 uint8_deceq_eq rest more;
                              False ↦ False
                            })
                            True)
                        h
                        same));
                False ↦
                  absurd
                    (J
                      (λb _.
                        Equal
                          Bool
                          (match b {
                            True ↦ list_eq UInt8 uint8_deceq_eq rest more;
                            False ↦ False
                          })
                          True)
                      h
                      same)
              }
        }
  }

theorem dump_same_refl
      (xs : List UInt8)
    : Equal Bool (list_eq UInt8 uint8_deceq_eq xs xs) True =
  match xs {
    Nil ↦ Proved;
    Cons x rest ↦
      J
        (λb _.
          Equal
            Bool
            (match b {
              True ↦ list_eq UInt8 uint8_deceq_eq rest rest;
              False ↦ False
            })
            True)
        (dump_same_refl rest)
        (sym Bool (uint8_deceq_eq x x) True (uint8_deceq_complete x x Refl))
  }
```

### Expanding a run

`dump_expand_after_run` is the heart of the expansion law. While `dump_after`
counts `omitted` rows equal to the row kept at `offset`, the expansion of what
it emits is the copies for those rows followed by the rows still to come. Its
side conditions are the widths of the rows, a full kept row once a row is
omitted, and the offset of the next row, `dump_shift` sixteen-byte steps on.
`dump_run_case` takes the comparison result as an argument: an equal row
extends the copies by one, through `dump_copies_snoc`, and a different row is
where the marker, if any, is emitted and the count starts again.

```ken
fn dump_shift (offset : Nat) (n : Nat) : Nat =
  match n {
    Zero ↦ offset;
    Suc m ↦ add (dump_shift offset m) dump_width
  }

fn dump_omit_ok (payload : List UInt8) (omitted : Nat) : Omega =
  match omitted {
    Zero ↦ Top;
    Suc more ↦ Equal Nat (length UInt8 payload) dump_width
  }

theorem dump_shift_step
      (offset : Nat) (n : Nat)
    : Equal Nat (dump_shift (add offset dump_width) n) (dump_shift offset (Suc n)) =
  match n {
    Zero ↦ Refl;
    Suc m ↦
      cong
        Nat
        Nat
        (dump_shift (add offset dump_width) m)
        (dump_shift offset (Suc m))
        (λv. add v dump_width)
        (dump_shift_step offset m)
  }

theorem dump_copies_snoc
      (payload : List UInt8) (count : Nat)
    : (offset : Nat)
      → Equal
        (List DumpRow)
        (dump_copies offset payload (Suc count))
        (list_append
          DumpRow
          (dump_copies offset payload count)
          (Cons DumpRow (MkDumpRow (dump_shift offset (Suc count)) payload) (Nil DumpRow))) =
  match count {
    Zero ↦ λoffset. Refl;
    Suc more ↦
      λoffset.
        cong
          (List DumpRow)
          (List DumpRow)
          (dump_copies (add offset dump_width) payload (Suc more))
          (list_append
            DumpRow
            (dump_copies (add offset dump_width) payload more)
            (Cons
              DumpRow
              (MkDumpRow (dump_shift offset (Suc (Suc more))) payload)
              (Nil DumpRow)))
          (Cons DumpRow (MkDumpRow (add offset dump_width) payload))
          (trans
            (List DumpRow)
            (dump_copies (add offset dump_width) payload (Suc more))
            (list_append
              DumpRow
              (dump_copies (add offset dump_width) payload more)
              (Cons
                DumpRow
                (MkDumpRow (dump_shift (add offset dump_width) (Suc more)) payload)
                (Nil DumpRow)))
            (list_append
              DumpRow
              (dump_copies (add offset dump_width) payload more)
              (Cons
                DumpRow
                (MkDumpRow (dump_shift offset (Suc (Suc more))) payload)
                (Nil DumpRow)))
            (dump_copies_snoc payload more (add offset dump_width))
            (cong
              Nat
              (List DumpRow)
              (dump_shift (add offset dump_width) (Suc more))
              (dump_shift offset (Suc (Suc more)))
              (λv.
                list_append
                  DumpRow
                  (dump_copies (add offset dump_width) payload more)
                  (Cons DumpRow (MkDumpRow v payload) (Nil DumpRow)))
              (dump_shift_step offset (Suc more))))
  }

theorem dump_repeat_full
      (offset : Nat)
      (payload : List UInt8)
      (more : Nat)
      (rest : List DumpEntry)
      (full : Equal Nat (length UInt8 payload) dump_width)
    : Equal
        (Option (List DumpRow))
        (dump_expand_repeat offset payload more rest (dump_full_length (length UInt8 payload)))
        (dump_prepend
          (dump_copies offset payload (Suc more))
          (dump_expand_after (None DumpRow) rest)) =
  cong
    Nat
    (Option (List DumpRow))
    (length UInt8 payload)
    dump_width
    (λn. dump_expand_repeat offset payload more rest (dump_full_length n))
    full

theorem dump_row_eq
      (a : Nat)
      (b : Nat)
      (p : List UInt8)
      (q : List UInt8)
      (eo : Equal Nat a b)
      (ep : Equal (List UInt8) p q)
    : Equal DumpRow (MkDumpRow a p) (MkDumpRow b q) =
  trans
    DumpRow
    (MkDumpRow a p)
    (MkDumpRow b p)
    (MkDumpRow b q)
    (cong Nat DumpRow a b (λn. MkDumpRow n p) eo)
    (cong (List UInt8) DumpRow p q (MkDumpRow b) ep)

theorem dump_run_extend
      (offset : Nat)
      (payload : List UInt8)
      (omitted : Nat)
      (actual : Nat)
      (bytes : List UInt8)
      (rest : List DumpRow)
      (placed : Equal Nat actual (dump_shift offset (Suc omitted)))
      (same : Equal (List UInt8) payload bytes)
    : Equal
        (List DumpRow)
        (list_append DumpRow (dump_copies offset payload (Suc omitted)) rest)
        (list_append
          DumpRow
          (dump_copies offset payload omitted)
          (Cons DumpRow (MkDumpRow actual bytes) rest)) =
  trans
    (List DumpRow)
    (list_append DumpRow (dump_copies offset payload (Suc omitted)) rest)
    (list_append
      DumpRow
      (list_append
        DumpRow
        (dump_copies offset payload omitted)
        (Cons DumpRow (MkDumpRow (dump_shift offset (Suc omitted)) payload) (Nil DumpRow)))
      rest)
    (list_append
      DumpRow
      (dump_copies offset payload omitted)
      (Cons DumpRow (MkDumpRow actual bytes) rest))
    (cong
      (List DumpRow)
      (List DumpRow)
      (dump_copies offset payload (Suc omitted))
      (list_append
        DumpRow
        (dump_copies offset payload omitted)
        (Cons DumpRow (MkDumpRow (dump_shift offset (Suc omitted)) payload) (Nil DumpRow)))
      (λys. list_append DumpRow ys rest)
      (dump_copies_snoc payload omitted offset))
    (trans
      (List DumpRow)
      (list_append
        DumpRow
        (list_append
          DumpRow
          (dump_copies offset payload omitted)
          (Cons DumpRow (MkDumpRow (dump_shift offset (Suc omitted)) payload) (Nil DumpRow)))
        rest)
      (list_append
        DumpRow
        (dump_copies offset payload omitted)
        (Cons DumpRow (MkDumpRow (dump_shift offset (Suc omitted)) payload) rest))
      (list_append
        DumpRow
        (dump_copies offset payload omitted)
        (Cons DumpRow (MkDumpRow actual bytes) rest))
      ((proof assoc for list_append)
        DumpRow
        (dump_copies offset payload omitted)
        (Cons DumpRow (MkDumpRow (dump_shift offset (Suc omitted)) payload) (Nil DumpRow))
        rest)
      (cong
        DumpRow
        (List DumpRow)
        (MkDumpRow (dump_shift offset (Suc omitted)) payload)
        (MkDumpRow actual bytes)
        (λr. list_append DumpRow (dump_copies offset payload omitted) (Cons DumpRow r rest))
        (dump_row_eq
          (dump_shift offset (Suc omitted))
          actual
          payload
          bytes
          (sym Nat actual (dump_shift offset (Suc omitted)) placed)
          same)))

theorem dump_offsets_move
      (actual : Nat)
      (offset : Nat)
      (rest : List DumpRow)
      (placed : Equal Nat actual offset)
      (later : dump_offsets_from (add offset dump_width) rest)
    : dump_offsets_from (add actual dump_width) rest =
  J (λn _. dump_offsets_from (add n dump_width) rest) later (sym Nat actual offset placed)

theorem dump_expand_after_run
      (offset : Nat) (payload : List UInt8) (omitted : Nat) (rows : List DumpRow)
    : dump_widths (Cons DumpRow (MkDumpRow offset payload) rows)
      → dump_omit_ok payload omitted
      → dump_offsets_from (dump_shift offset (Suc omitted)) rows
      → Equal
        (Option (List DumpRow))
        (dump_expand_after
          (Some DumpRow (MkDumpRow offset payload))
          (dump_after (MkDumpRow offset payload) omitted rows))
        (Some (List DumpRow) (list_append DumpRow (dump_copies offset payload omitted) rows)) =
  match rows {
    Nil ↦
      match omitted {
        Zero ↦ λw. λok. λo. Proved;
        Suc more ↦ λw. λok. λo. dump_repeat_full offset payload more (Nil DumpEntry) ok
      };
    Cons row rest ↦
      λw.
        λok.
          λo.
            dump_run_case
              offset
              payload
              omitted
              row
              rest
              (list_eq UInt8 uint8_deceq_eq payload (dump_payload row))
              Refl
              w
              ok
              o
  }

theorem dump_run_case
      (offset : Nat)
      (payload : List UInt8)
      (omitted : Nat)
      (row : DumpRow)
      (rest : List DumpRow)
      (same : Bool)
    : Equal Bool (list_eq UInt8 uint8_deceq_eq payload (dump_payload row)) same
      → dump_widths (Cons DumpRow (MkDumpRow offset payload) (Cons DumpRow row rest))
      → dump_omit_ok payload omitted
      → dump_offsets_from (dump_shift offset (Suc omitted)) (Cons DumpRow row rest)
      → Equal
        (Option (List DumpRow))
        (dump_expand_after
          (Some DumpRow (MkDumpRow offset payload))
          (dump_after_case (MkDumpRow offset payload) omitted row rest same))
        (Some
          (List DumpRow)
          (list_append DumpRow (dump_copies offset payload omitted) (Cons DumpRow row rest))) =
  match row {
    MkDumpRow actual bytes ↦
      match same {
        True ↦
          λtested.
            λw.
              λok.
                λo.
                  trans
                    (Option (List DumpRow))
                    (dump_expand_after
                      (Some DumpRow (MkDumpRow offset payload))
                      (dump_after (MkDumpRow offset payload) (Suc omitted) rest))
                    (Some
                      (List DumpRow)
                      (list_append DumpRow (dump_copies offset payload (Suc omitted)) rest))
                    (Some
                      (List DumpRow)
                      (list_append
                        DumpRow
                        (dump_copies offset payload omitted)
                        (Cons DumpRow (MkDumpRow actual bytes) rest)))
                    (dump_expand_after_run
                      offset
                      payload
                      (Suc omitted)
                      rest
                      (dump_widths_drop
                        (MkDumpRow offset payload)
                        (MkDumpRow actual bytes)
                        rest
                        w)
                      (dump_widths_head
                        (MkDumpRow offset payload)
                        (MkDumpRow actual bytes)
                        rest
                        w)
                      o.2)
                    (cong
                      (List DumpRow)
                      (Option (List DumpRow))
                      (list_append DumpRow (dump_copies offset payload (Suc omitted)) rest)
                      (list_append
                        DumpRow
                        (dump_copies offset payload omitted)
                        (Cons DumpRow (MkDumpRow actual bytes) rest))
                      (Some (List DumpRow))
                      (dump_run_extend
                        offset
                        payload
                        omitted
                        actual
                        bytes
                        rest
                        o.1
                        (dump_same_sound payload bytes tested)));
        False ↦
          match omitted {
            Zero ↦
              λtested.
                λw.
                  λok.
                    λo.
                      cong
                        (Option (List DumpRow))
                        (Option (List DumpRow))
                        (dump_expand_after
                          (Some DumpRow (MkDumpRow actual bytes))
                          (dump_after (MkDumpRow actual bytes) Zero rest))
                        (Some (List DumpRow) rest)
                        (dump_prepend (Cons DumpRow (MkDumpRow actual bytes) (Nil DumpRow)))
                        (dump_expand_after_run
                          actual
                          bytes
                          Zero
                          rest
                          (dump_widths_tail
                            (MkDumpRow offset payload)
                            (Cons DumpRow (MkDumpRow actual bytes) rest)
                            w)
                          Proved
                          (dump_offsets_move
                            actual
                            (dump_shift offset (Suc Zero))
                            rest
                            o.1
                            o.2));
            Suc more ↦
              λtested.
                λw.
                  λok.
                    λo.
                      trans
                        (Option (List DumpRow))
                        (dump_expand_repeat
                          offset
                          payload
                          more
                          (Cons
                            DumpEntry
                            (DumpData (MkDumpRow actual bytes))
                            (dump_after (MkDumpRow actual bytes) Zero rest))
                          (dump_full_length (length UInt8 payload)))
                        (dump_prepend
                          (dump_copies offset payload (Suc more))
                          (dump_prepend
                            (Cons DumpRow (MkDumpRow actual bytes) (Nil DumpRow))
                            (dump_expand_after
                              (Some DumpRow (MkDumpRow actual bytes))
                              (dump_after (MkDumpRow actual bytes) Zero rest))))
                        (Some
                          (List DumpRow)
                          (list_append
                            DumpRow
                            (dump_copies offset payload (Suc more))
                            (Cons DumpRow (MkDumpRow actual bytes) rest)))
                        (dump_repeat_full
                          offset
                          payload
                          more
                          (Cons
                            DumpEntry
                            (DumpData (MkDumpRow actual bytes))
                            (dump_after (MkDumpRow actual bytes) Zero rest))
                          ok)
                        (cong
                          (Option (List DumpRow))
                          (Option (List DumpRow))
                          (dump_expand_after
                            (Some DumpRow (MkDumpRow actual bytes))
                            (dump_after (MkDumpRow actual bytes) Zero rest))
                          (Some (List DumpRow) rest)
                          (λr.
                            dump_prepend
                              (dump_copies offset payload (Suc more))
                              (dump_prepend
                                (Cons DumpRow (MkDumpRow actual bytes) (Nil DumpRow))
                                r))
                          (dump_expand_after_run
                            actual
                            bytes
                            Zero
                            rest
                            (dump_widths_tail
                              (MkDumpRow offset payload)
                              (Cons DumpRow (MkDumpRow actual bytes) rest)
                              w)
                            Proved
                            (dump_offsets_move
                              actual
                              (dump_shift offset (Suc (Suc more)))
                              rest
                              o.1
                              o.2)))
          }
      }
  }

theorem dump_squeeze_expand
      (rows : List DumpRow)
    : (offset : Nat)
      → dump_widths rows
      → dump_offsets_from offset rows
      → Equal
        (Option (List DumpRow))
        (dump_expand_after (None DumpRow) (dump_squeeze rows))
        (Some (List DumpRow) rows) =
  match rows {
    Nil ↦ λoffset. λw. λo. Proved;
    Cons row rest ↦
      match row {
        MkDumpRow actual payload ↦
          λoffset.
            λw.
              λo.
                cong
                  (Option (List DumpRow))
                  (Option (List DumpRow))
                  (dump_expand_after
                    (Some DumpRow (MkDumpRow actual payload))
                    (dump_after (MkDumpRow actual payload) Zero rest))
                  (Some (List DumpRow) rest)
                  (dump_prepend (Cons DumpRow (MkDumpRow actual payload) (Nil DumpRow)))
                  (dump_expand_after_run
                    actual
                    payload
                    Zero
                    rest
                    w
                    Proved
                    (dump_offsets_move actual offset rest o.1 o.2))
      }
  }
```

### Canonical entries

`dump_canonical_run` follows the same recursion as the expansion. A repeat is
emitted only for a nonempty run, and only after a full row; the row after it
differs from the row kept, which `dump_differs` turns into the predicate's
implication.

```ken
theorem dump_differs
      (offset : Nat)
      (payload : List UInt8)
      (actual : Nat)
      (bytes : List UInt8)
      (tested : Equal Bool (list_eq UInt8 uint8_deceq_eq payload bytes) False)
    : dump_full_differs (MkDumpRow offset payload) (MkDumpRow actual bytes) =
  λfull.
    λsame.
      absurd
        (trans
          Bool
          True
          (list_eq UInt8 uint8_deceq_eq payload bytes)
          False
          (sym
            Bool
            (list_eq UInt8 uint8_deceq_eq payload bytes)
            True
            (J
              (λys _. Equal Bool (list_eq UInt8 uint8_deceq_eq payload ys) True)
              (dump_same_refl payload)
              same))
          tested)

theorem dump_canonical_run
      (offset : Nat) (payload : List UInt8) (omitted : Nat) (rows : List DumpRow)
    : dump_widths (Cons DumpRow (MkDumpRow offset payload) rows)
      → dump_omit_ok payload omitted
      → dump_canonical_after
        (MkDumpRow offset payload)
        False
        (dump_after (MkDumpRow offset payload) omitted rows) =
  match rows {
    Nil ↦
      match omitted {
        Zero ↦ λw. λok. Proved;
        Suc more ↦ λw. λok. (ok, (Proved, Proved))
      };
    Cons row rest ↦
      λw.
        λok.
          dump_canonical_case
            offset
            payload
            omitted
            row
            rest
            (list_eq UInt8 uint8_deceq_eq payload (dump_payload row))
            Refl
            w
            ok
  }

theorem dump_canonical_case
      (offset : Nat)
      (payload : List UInt8)
      (omitted : Nat)
      (row : DumpRow)
      (rest : List DumpRow)
      (same : Bool)
    : Equal Bool (list_eq UInt8 uint8_deceq_eq payload (dump_payload row)) same
      → dump_widths (Cons DumpRow (MkDumpRow offset payload) (Cons DumpRow row rest))
      → dump_omit_ok payload omitted
      → dump_canonical_after
        (MkDumpRow offset payload)
        False
        (dump_after_case (MkDumpRow offset payload) omitted row rest same) =
  match row {
    MkDumpRow actual bytes ↦
      match same {
        True ↦
          λtested.
            λw.
              λok.
                dump_canonical_run
                  offset
                  payload
                  (Suc omitted)
                  rest
                  (dump_widths_drop (MkDumpRow offset payload) (MkDumpRow actual bytes) rest w)
                  (dump_widths_head (MkDumpRow offset payload) (MkDumpRow actual bytes) rest w);
        False ↦
          match omitted {
            Zero ↦
              λtested.
                λw.
                  λok.
                    (dump_widths_head
                      (MkDumpRow offset payload)
                      (MkDumpRow actual bytes)
                      rest
                      w,
                      (dump_differs offset payload actual bytes tested,
                        dump_canonical_run
                          actual
                          bytes
                          Zero
                          rest
                          (dump_widths_tail
                            (MkDumpRow offset payload)
                            (Cons DumpRow (MkDumpRow actual bytes) rest)
                            w)
                          Proved));
            Suc more ↦
              λtested.
                λw.
                  λok.
                    (ok,
                      (Proved,
                        (ok,
                          (dump_differs offset payload actual bytes tested,
                            dump_canonical_run
                              actual
                              bytes
                              Zero
                              rest
                              (dump_widths_tail
                                (MkDumpRow offset payload)
                                (Cons DumpRow (MkDumpRow actual bytes) rest)
                                w)
                              Proved))))
          }
      }
  }

theorem dump_squeeze_canonical
      (rows : List DumpRow)
    : dump_widths rows → dump_canonical (dump_squeeze rows) =
  match rows {
    Nil ↦ λw. Proved;
    Cons row rest ↦
      match row {
        MkDumpRow actual payload ↦ λw. dump_canonical_run actual payload Zero rest w Proved
      }
  }
```

### Reading a numeral back

`dump_value` reads a count least significant digit first, and
`dump_digits_ok` asks each digit to be below the base. `dump_read_reverse`
shows that reading the reversed count gives its value, through
`dump_read_snoc`, which appends one digit. `dump_increment_value` adds one
to the value: with no carry the last digit grows, and with a carry
`dump_tight` shows the digit was one below the base. The count from zero
therefore has the offset as its value, padding adds only leading zeros, and
`dump_read_padded` shows the finished numeral is never empty.

```ken
fn dump_value (base : Nat) (digits : List Nat) : Nat =
  match digits {
    Nil ↦ Zero;
    Cons digit rest ↦ add (mul (dump_value base rest) base) digit
  }

fn dump_digits_ok (base : Nat) (digits : List Nat) : Omega =
  match digits {
    Nil ↦ Top;
    Cons digit rest ↦ And (IsTrue (lt_nat digit base)) (dump_digits_ok base rest)
  }

fn dump_read_more (base : Nat) (read : Option Nat) (digit : Nat) : Option Nat =
  match read {
    None ↦ None Nat;
    Some acc ↦ dump_read_digit base acc digit (Nil Nat) (lt_nat digit base)
  }

theorem dump_read_snoc
      (base : Nat) (digit : Nat) (digits : List Nat)
    : (acc : Nat)
      → Equal
        (Option Nat)
        (dump_read_from base acc (list_append Nat digits (Cons Nat digit (Nil Nat))))
        (dump_read_more base (dump_read_from base acc digits) digit) =
  match digits {
    Nil ↦ λacc. Refl;
    Cons first rest ↦ λacc. dump_read_snoc_case base digit first rest acc (lt_nat first base)
  }

theorem dump_read_snoc_case
      (base : Nat) (digit : Nat) (first : Nat) (rest : List Nat) (acc : Nat) (ok : Bool)
    : Equal
        (Option Nat)
        (dump_read_digit base acc first (list_append Nat rest (Cons Nat digit (Nil Nat))) ok)
        (dump_read_more base (dump_read_digit base acc first rest ok) digit) =
  match ok {
    False ↦ Proved;
    True ↦ dump_read_snoc base digit rest (add (mul acc base) first)
  }

theorem dump_read_valid
      (base : Nat) (acc : Nat) (digit : Nat) (valid : Equal Bool (lt_nat digit base) True)
    : Equal
        (Option Nat)
        (dump_read_digit base acc digit (Nil Nat) (lt_nat digit base))
        (Some Nat (add (mul acc base) digit)) =
  cong
    Bool
    (Option Nat)
    (lt_nat digit base)
    True
    (λc. dump_read_digit base acc digit (Nil Nat) c)
    valid

theorem dump_read_reverse
      (base : Nat) (digits : List Nat)
    : dump_digits_ok base digits
      → Equal
        (Option Nat)
        (dump_read_from base Zero (reverse Nat digits))
        (Some Nat (dump_value base digits)) =
  match digits {
    Nil ↦ λok. Proved;
    Cons digit rest ↦
      λok.
        trans
          (Option Nat)
          (dump_read_from base Zero (reverse Nat (Cons Nat digit rest)))
          (dump_read_more base (dump_read_from base Zero (reverse Nat rest)) digit)
          (Some Nat (add (mul (dump_value base rest) base) digit))
          (trans
            (Option Nat)
            (dump_read_from base Zero (reverse Nat (Cons Nat digit rest)))
            (dump_read_from
              base
              Zero
              (list_append Nat (reverse Nat rest) (Cons Nat digit (Nil Nat))))
            (dump_read_more base (dump_read_from base Zero (reverse Nat rest)) digit)
            (cong
              (List Nat)
              (Option Nat)
              (reverse Nat (Cons Nat digit rest))
              (list_append Nat (reverse Nat rest) (Cons Nat digit (Nil Nat)))
              (dump_read_from base Zero)
              (reverse::cons Nat digit rest))
            (dump_read_snoc base digit (reverse Nat rest) Zero))
          (trans
            (Option Nat)
            (dump_read_more base (dump_read_from base Zero (reverse Nat rest)) digit)
            (dump_read_more base (Some Nat (dump_value base rest)) digit)
            (Some Nat (add (mul (dump_value base rest) base) digit))
            (cong
              (Option Nat)
              (Option Nat)
              (dump_read_from base Zero (reverse Nat rest))
              (Some Nat (dump_value base rest))
              (λread. dump_read_more base read digit)
              (dump_read_reverse base rest ok.2))
            (dump_read_valid base (dump_value base rest) digit ok.1))
  }

theorem dump_tight
      (base : Nat)
    : (digit : Nat)
      → Equal Bool (lt_nat digit base) True
      → Equal Bool (lt_nat (Suc digit) base) False
      → Equal Nat base (Suc digit) =
  match base {
    Zero ↦ λdigit. λlow. λhigh. absurd low;
    Suc smaller ↦
      λdigit.
        match digit {
          Zero ↦
            match smaller {
              Zero ↦ λlow. λhigh. Proved;
              Suc s ↦ λlow. λhigh. absurd high
            };
          Suc d ↦ λlow. λhigh. cong Nat Nat smaller (Suc d) Suc (dump_tight smaller d low high)
        }
  }

theorem dump_mul_suc (a : Nat) (b : Nat) : Equal Nat (mul (Suc a) b) (add (mul a b) b) =
  trans
    Nat
    (mul (Suc a) b)
    (add (mul b a) b)
    (add (mul a b) b)
    ((proof comm for mul) (Suc a) b)
    (cong Nat Nat (mul b a) (mul a b) (λv. add v b) ((proof comm for mul) b a))

theorem dump_increment_value
      (base : Nat) (digits : List Nat)
    : dump_digits_ok base digits
      → Equal Nat
        (dump_value base (dump_increment base digits))
        (Suc (dump_value base digits)) =
  match digits {
    Nil ↦ λok. cong Nat Nat (mul Zero base) Zero Suc ((proof zero_l for mul) base);
    Cons digit rest ↦ λok. dump_bump_value base digit rest (lt_nat (Suc digit) base) Refl ok
  }

theorem dump_bump_value
      (base : Nat) (digit : Nat) (rest : List Nat) (fits : Bool)
    : Equal Bool (lt_nat (Suc digit) base) fits
      → dump_digits_ok base (Cons Nat digit rest)
      → Equal Nat
        (dump_value base (dump_bump base digit rest fits))
        (Suc (dump_value base (Cons Nat digit rest))) =
  match fits {
    True ↦ λh. λok. Refl;
    False ↦
      λh.
        λok.
          trans
            Nat
            (mul (dump_value base (dump_increment base rest)) base)
            (mul (Suc (dump_value base rest)) base)
            (add (mul (dump_value base rest) base) (Suc digit))
            (cong
              Nat
              Nat
              (dump_value base (dump_increment base rest))
              (Suc (dump_value base rest))
              (λv. mul v base)
              (dump_increment_value base rest ok.2))
            (trans
              Nat
              (mul (Suc (dump_value base rest)) base)
              (add (mul (dump_value base rest) base) base)
              (add (mul (dump_value base rest) base) (Suc digit))
              (dump_mul_suc (dump_value base rest) base)
              (cong
                Nat
                Nat
                base
                (Suc digit)
                (λv. add (mul (dump_value base rest) base) v)
                (dump_tight base digit ok.1 h)))
  }

theorem dump_increment_ok
      (base : Nat)
      (zero_ok : IsTrue (lt_nat Zero base))
      (one_ok : IsTrue (lt_nat (Suc Zero) base))
      (digits : List Nat)
    : dump_digits_ok base digits → dump_digits_ok base (dump_increment base digits) =
  match digits {
    Nil ↦ λok. (one_ok, Proved);
    Cons digit rest ↦
      λok. dump_bump_ok base zero_ok one_ok digit rest (lt_nat (Suc digit) base) Refl ok
  }

theorem dump_bump_ok
      (base : Nat)
      (zero_ok : IsTrue (lt_nat Zero base))
      (one_ok : IsTrue (lt_nat (Suc Zero) base))
      (digit : Nat)
      (rest : List Nat)
      (fits : Bool)
    : Equal Bool (lt_nat (Suc digit) base) fits
      → dump_digits_ok base (Cons Nat digit rest)
      → dump_digits_ok base (dump_bump base digit rest fits) =
  match fits {
    True ↦ λh. λok. (h, ok.2);
    False ↦ λh. λok. (zero_ok, dump_increment_ok base zero_ok one_ok rest ok.2)
  }

theorem dump_count_ok
      (base : Nat)
      (zero_ok : IsTrue (lt_nat Zero base))
      (one_ok : IsTrue (lt_nat (Suc Zero) base))
      (n : Nat)
    : (acc : List Nat)
      → dump_digits_ok base acc
      → dump_digits_ok base (dump_count_from base n acc) =
  match n {
    Zero ↦ λacc. λok. ok;
    Suc m ↦
      λacc.
        λok.
          dump_count_ok
            base
            zero_ok
            one_ok
            m
            (dump_increment base acc)
            (dump_increment_ok base zero_ok one_ok acc ok)
  }

theorem dump_count_value
      (base : Nat)
      (zero_ok : IsTrue (lt_nat Zero base))
      (one_ok : IsTrue (lt_nat (Suc Zero) base))
      (n : Nat)
    : (acc : List Nat)
      → dump_digits_ok base acc
      → Equal Nat (dump_value base (dump_count_from base n acc)) (add (dump_value base acc) n) =
  match n {
    Zero ↦ λacc. λok. Refl;
    Suc m ↦
      λacc.
        λok.
          trans
            Nat
            (dump_value base (dump_count_from base m (dump_increment base acc)))
            (add (dump_value base (dump_increment base acc)) m)
            (add (dump_value base acc) (Suc m))
            (dump_count_value
              base
              zero_ok
              one_ok
              m
              (dump_increment base acc)
              (dump_increment_ok base zero_ok one_ok acc ok))
            (trans
              Nat
              (add (dump_value base (dump_increment base acc)) m)
              (add (Suc (dump_value base acc)) m)
              (add (dump_value base acc) (Suc m))
              (cong
                Nat
                Nat
                (dump_value base (dump_increment base acc))
                (Suc (dump_value base acc))
                (λv. add v m)
                (dump_increment_value base acc ok))
              ((proof suc_l for add) (dump_value base acc) m))
  }

theorem dump_pad_value
      (base : Nat) (width : Nat)
    : (digits : List Nat)
      → Equal Nat (dump_value base (dump_pad width digits)) (dump_value base digits) =
  match width {
    Zero ↦ λdigits. Refl;
    Suc more ↦
      λdigits.
        match digits {
          Nil ↦
            trans
              Nat
              (mul (dump_value base (dump_pad more (Nil Nat))) base)
              (mul Zero base)
              Zero
              (cong
                Nat
                Nat
                (dump_value base (dump_pad more (Nil Nat)))
                Zero
                (λv. mul v base)
                (dump_pad_value base more (Nil Nat)))
              ((proof zero_l for mul) base);
          Cons digit rest ↦
            cong
              Nat
              Nat
              (dump_value base (dump_pad more rest))
              (dump_value base rest)
              (λv. add (mul v base) digit)
              (dump_pad_value base more rest)
        }
  }

theorem dump_pad_ok
      (base : Nat) (zero_ok : IsTrue (lt_nat Zero base)) (width : Nat)
    : (digits : List Nat)
      → dump_digits_ok base digits
      → dump_digits_ok base (dump_pad width digits) =
  match width {
    Zero ↦ λdigits. λok. ok;
    Suc more ↦
      λdigits.
        match digits {
          Nil ↦ λok. (zero_ok, dump_pad_ok base zero_ok more (Nil Nat) Proved);
          Cons digit rest ↦ λok. (ok.1, dump_pad_ok base zero_ok more rest ok.2)
        }
  }

theorem dump_read_snoc_address
      (radix : DumpRadix) (front : List Nat) (last : Nat)
    : Equal
        (Option Nat)
        (dump_read_address radix (list_append Nat front (Cons Nat last (Nil Nat))))
        (dump_read_from
          (dump_base radix)
          Zero
          (list_append Nat front (Cons Nat last (Nil Nat)))) =
  match front {
    Nil ↦ Refl;
    Cons digit rest ↦ Refl
  }

theorem dump_read_reversed_address
      (radix : DumpRadix) (last : Nat) (front : List Nat)
    : Equal
        (Option Nat)
        (dump_read_address radix (reverse Nat (Cons Nat last front)))
        (dump_read_from (dump_base radix) Zero (reverse Nat (Cons Nat last front))) =
  J
    (λturned _.
      Equal
        (Option Nat)
        (dump_read_address radix turned)
        (dump_read_from (dump_base radix) Zero turned))
    (dump_read_snoc_address radix (reverse Nat front) last)
    (sym
      (List Nat)
      (reverse Nat (Cons Nat last front))
      (list_append Nat (reverse Nat front) (Cons Nat last (Nil Nat)))
      (reverse::cons Nat last front))

theorem dump_read_padded
      (radix : DumpRadix) (width : Nat) (digits : List Nat)
    : Equal
        (Option Nat)
        (dump_read_address radix (reverse Nat (dump_pad (Suc width) digits)))
        (dump_read_from (dump_base radix) Zero (reverse Nat (dump_pad (Suc width) digits))) =
  match digits {
    Nil ↦ dump_read_reversed_address radix Zero (dump_pad width (Nil Nat));
    Cons digit rest ↦ dump_read_reversed_address radix digit (dump_pad width rest)
  }

theorem dump_roundtrip_at
      (radix : DumpRadix)
      (width : Nat)
      (offset : Nat)
      (zero_ok : IsTrue (lt_nat Zero (dump_base radix)))
      (one_ok : IsTrue (lt_nat (Suc Zero) (dump_base radix)))
    : Equal
        (Option Nat)
        (dump_read_address
          radix
          (reverse
            Nat
            (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat)))))
        (Some Nat offset) =
  trans
    (Option Nat)
    (dump_read_address
      radix
      (reverse Nat (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat)))))
    (dump_read_from
      (dump_base radix)
      Zero
      (reverse Nat (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat)))))
    (Some Nat offset)
    (dump_read_padded radix width (dump_count_from (dump_base radix) offset (Nil Nat)))
    (trans
      (Option Nat)
      (dump_read_from
        (dump_base radix)
        Zero
        (reverse
          Nat
          (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat)))))
      (Some
        Nat
        (dump_value
          (dump_base radix)
          (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat)))))
      (Some Nat offset)
      (dump_read_reverse
        (dump_base radix)
        (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat)))
        (dump_pad_ok
          (dump_base radix)
          zero_ok
          (Suc width)
          (dump_count_from (dump_base radix) offset (Nil Nat))
          (dump_count_ok (dump_base radix) zero_ok one_ok offset (Nil Nat) Proved)))
      (cong
        Nat
        (Option Nat)
        (dump_value
          (dump_base radix)
          (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat))))
        offset
        (Some Nat)
        (trans
          Nat
          (dump_value
            (dump_base radix)
            (dump_pad (Suc width) (dump_count_from (dump_base radix) offset (Nil Nat))))
          (dump_value (dump_base radix) (dump_count_from (dump_base radix) offset (Nil Nat)))
          offset
          (dump_pad_value
            (dump_base radix)
            (Suc width)
            (dump_count_from (dump_base radix) offset (Nil Nat)))
          (trans
            Nat
            (dump_value (dump_base radix) (dump_count_from (dump_base radix) offset (Nil Nat)))
            (add Zero offset)
            offset
            (dump_count_value (dump_base radix) zero_ok one_ok offset (Nil Nat) Proved)
            ((proof zero_l for add) offset)))))
```

## Design notes

**A structured layer under the display.** The laws are about rows, entries
and digit lists. The display loses the repeat counts and, without addresses,
the offsets, so no law is stated about rendered bytes.

**Counting, not dividing.** Nat arithmetic in the catalog is unary, so any
checked function of an offset costs at least one step per unit. A counter
meets that floor: each increment is constant work on average, the count is
reversed and padded once, and the roundtrip law needs only the increment
lemma, not division.

**One address path.** Row addresses and the end address are drawn by the
same finisher and glyphs. The renderer advances one count between rows
rather than recomputing each address from zero, which would cost the square
of the input length in verbose mode.

**Test results as arguments.** `dump_after_case`, `dump_expand_repeat`,
`dump_bump` and `dump_read_digit` take a computed test's result as an
argument. A proof then reduces a step from a lemma about that result, without
matching on the computed test.

## References

- GNU coreutils `od` — GNU Coreutils manual —
  <https://www.gnu.org/software/coreutils/manual/html_node/od-invocation.html>
  — the address radix, `-v`, and the repeat marker.

## Trust & derivation

1. **Spec.** Spec §84, [Hexadecimal byte
   dumps](../../../../spec/50-stdlib/84-byte-dump.md).
2. **Public API.** `DumpRow`, `DumpEntry` and `DumpRadix` with their
   constructors; `dump_rows`, `dump_end`, `dump_entries`, `dump_expand`,
   `byte_hex`, `dump_address_digits`, `dump_read_address`, `byte_dump_list`
   and `byte_dump`; and the theorems `dump_rows_concat`,
   `dump_verbose_shape`, `squeeze_expand`, `squeeze_canonical` and
   `address_roundtrip`. Every other declaration is private.
3. **Source map.**

   | Reader task | Section |
   |---|---|
   | Read the operations | [The operations](#the-operations) |
   | Read how rows are cut | [Cutting rows](#cutting-rows) |
   | Read the squeeze and its inverse | [Squeezing repeats](#squeezing-repeats), [Expanding entries](#expanding-entries) |
   | Read how numerals are built | [Address numerals](#address-numerals) |
   | Read the renderer | [Rendering](#rendering) |
   | Read a law's proof | [Laws & proofs](#laws--proofs) |

4. **Derivation path.** Every operation is a structural recursion on built-in
   `List` or `Nat`, or a case analysis on constructors. The structural
   `Bytes` view `bytes_to_list` and `list_to_bytes` frames `byte_dump`.
   `byte_hex` and the glyphs use the prelude `Int` operations `div_int`,
   `mod_int`, `add_int`, `leq_int`, `uint8_to_int` and `int_to_uint8_raw`;
   no law is stated about them. The package uses `IsTrue`, `bool_not`,
   `leq_nat`, `uint8_deceq_eq`, `uint8_deceq_sound` and
   `uint8_deceq_complete` from `Core.Classes.LawfulClasses`; `list_eq` from
   `Core.Logic.Compare`; `And` from `Core.Logic.Conjunction`; `cong`, `sym`
   and `trans` from `Core.Logic.Transport`; `list_append` with its `assoc`
   and `length` proofs, `list_concat`, `map`, `reverse` and
   `reverse_length` from `Data.Collections.Derived`; `length` from
   `Data.Collections.List`; `add` and `mul` with the `zero_l` and `suc_l`
   proofs of `add` and the `zero_l` and `comm` proofs of `mul` from
   `Data.Numeric.Nat.Arithmetic`; and
   `lt_nat`, `leq_nat_add_right_bound` and `leq_nat_weaken_right` from
   `Data.Numeric.Nat.Order`.
5. **`trusted_base()` delta.** **Zero.** The entry declares no postulate,
   `Axiom`, foreign declaration or primitive, and loading it leaves the
   `trusted_base()` identity set unchanged.
6. **Proof families.** `dump_rows_concat` rests on `dump_fill_concat` and
   `dump_fill_widths`, and `dump_verbose_shape` on `dump_fill_offsets`.
   `squeeze_expand` rests on `dump_expand_after_run`, and
   `squeeze_canonical` on `dump_canonical_run`. `address_roundtrip` rests on
   `dump_read_reverse`, `dump_count_value` and `dump_pad_value`.
7. **Consumers.** A future `od` example.
8. **Validation.** A targeted elaborator test checks the trust identity set
   and the five laws at their stated types. It evaluates the seed's
   rendering, row, repeat, expansion and digit vectors, and the numeral
   boundaries on counter states at the width growth of each radix. Mutation
   controls cover a squeeze against any earlier payload, a short row read as
   a repeat, row numbers in place of offsets, verbose entries in place of the
   squeeze, a truncating finisher and a lost final carry.
