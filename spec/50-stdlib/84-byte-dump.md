# 84. Hexadecimal byte dumps

> **Status: DRAFT v0 (SPEC-DATA-TEXT-BYTE-DUMP).** This chapter contracts
> `Data.Text.ByteDump`; the catalog implementation and checked Completion
> laws are a separate delivery.

`Data.Text.ByteDump` belongs in `catalog/packages/Data/Text/ByteDump.ken.md`.
It specifies the pure operation behind GNU `LC_ALL=C od -t x1`, with
`-A o|x|n` and `-v`, for a future `examples/od`. It takes one byte input
and produces ASCII display bytes. It does not inspect a filesystem or
interpret the input as text. Option parsing, file handling, other `-t`
formats, `-j`, `-N`, and `-w` are outside this contract.

## 1. Rows and repeat entries

Use the structural byte view from
[§37.2.6](../30-surface/37-strings-collections.md).

```ken
pub data DumpRow = MkDumpRow Nat (List UInt8)
export MkDumpRow

pub data DumpEntry = DumpData DumpRow | DumpRepeat Nat
export DumpData
export DumpRepeat

pub fn dump_rows (xs : List UInt8) : List DumpRow
pub fn dump_end (xs : List UInt8) : Nat
pub fn dump_entries (verbose : Bool) (xs : List UInt8) : List DumpEntry
pub fn dump_expand (entries : List DumpEntry) : Option (List DumpRow)
```

`MkDumpRow offset payload` holds the byte offset and payload. For rows
from `dump_rows`, the offset is the zero-based position of the first
byte and the payload is nonempty. Full rows hold 16 bytes each; a
nonempty short remainder forms the last row. There
is no empty row, even for empty input or an exact multiple of 16. Offsets
are `0`, `16`, `32`, and so on, without wrap. The separate end address is
the input length in bytes, not the next row's nominal starting offset.

In verbose mode, `dump_entries` wraps each row in `DumpData`, in order.
In non-verbose mode, it retains the first row of each maximal adjacent run
of equal full payloads. If the run contains omitted rows, it emits one
`DumpRepeat more` immediately after the retained row, where the number
omitted is `more + 1`. A singleton full row needs no marker. Equality here
is byte-for-byte, not address equality, prefix equality, or equality to
any payload earlier in the dump. A short final row is always retained.

`dump_expand` is a structural observation, not a parser for displayed
text. `DumpData row` contributes that row. `DumpRepeat more` requires an
immediately preceding `DumpData` with a full payload; otherwise expansion
returns `None`. It contributes `more + 1` copies of that payload, each
with an offset 16 greater than the previous expanded row's offset. A
repeat stores no payload of its own. The empty entry list expands to
`Some` of the empty row list. Expansion need not require canonical
squeezing: for instance, a verbose list of equal data rows still expands.

## 2. Rendering

```ken
pub data DumpRadix = DumpOctal | DumpHexadecimal
export DumpOctal
export DumpHexadecimal

pub fn byte_hex (byte : UInt8) : List UInt8
pub fn dump_address_digits (radix : DumpRadix) (offset : Nat) : List Nat
pub fn dump_read_address (radix : DumpRadix) (digits : List Nat) : Option Nat
pub fn byte_dump_list (address : Option DumpRadix) (verbose : Bool) (xs : List UInt8) : List UInt8
pub fn byte_dump (address : Option DumpRadix) (verbose : Bool) (input : Bytes) : Bytes
```

`None` selects `-A n`, `Some DumpOctal` selects `-A o` (the client's
default), and `Some DumpHexadecimal` selects `-A x`. `verbose = True`
selects `-v`. The `Bytes` operation is the list operation between
`bytes_to_list` and `list_to_bytes`.

A digit value 0 through 9 renders as ASCII `0` through `9`; values 10
through 15 render as ASCII `a` through `f`. `byte_hex byte` returns exactly
two such glyphs, the high nibble first and the low nibble second. In
particular it includes the leading zero for values below 16. This is the
single `UInt8` byte-to-hex operation used for row payloads.

`dump_address_digits` returns the positional digits of the offset in base
8 or 16, most significant first, with no redundant leading zeroes except
those needed to reach the minimum width: seven digits for octal and six
for hexadecimal. Larger numerals grow past that minimum without losing
any digits. `dump_read_address` reads the structural digits of the address
field, not the row, its LF, or arbitrary display bytes. It returns `None`
for an empty digit list or a digit outside the radix, and otherwise folds
from zero by multiplying by the radix and adding the next digit. It
accepts leading zeroes; the renderer, not this inverse, fixes padding.
These equations do not prescribe a numeral-generation or carry algorithm.

The list rendering walks `dump_entries verbose xs` in order:

- `DumpData (MkDumpRow offset payload)` emits the address glyphs if an
  address is requested, then for each payload byte emits one SP followed
  by `byte_hex byte`, and then emits LF. Without an address, the line
  starts with the first SP. There are no trailing spaces.
- `DumpRepeat more` emits exactly `*` and LF, in all address modes. The
  count is not displayed.
- After every entry has been rendered, an addressed dump emits the glyphs
  of `dump_end xs` followed by LF, with no payload and no separator. An
  addressless dump emits nothing at this point.

Thus an empty input produces `b"0000000\n"` in octal, `b"000000\n"` in
hexadecimal, and empty bytes without addresses. Addressless rendering is
not lossless: 32 and 48 zero bytes in non-verbose mode have the same
rendering (one zero row and `*`), but different structured repeat counts.

## 3. Completion laws

The predicates below are private notation. Use `length` from
`Data.Collections.List`, `map` and `list_concat` from
`Data.Collections.Derived`, `And` from `Core.Logic.Conjunction`, `add`
from `Data.Numeric.Nat.Arithmetic`, `lt_nat` from `Data.Numeric.Nat.Order`,
and `IsTrue`, `leq_nat` and `bool_not` from `Core.Classes.LawfulClasses`.

```ken
const dump_width : Nat =
  Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc
    (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))))))))

fn dump_payload (row : DumpRow) : List UInt8 =
  match row { MkDumpRow offset payload ↦ payload }

fn dump_full (row : DumpRow) : Omega =
  Equal Nat (length UInt8 (dump_payload row)) dump_width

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
          And (Equal Nat actual offset)
            (dump_offsets_from (add offset dump_width) rest)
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
      And (dump_full previous)
        (match entry {
          DumpData row ↦
            And (dump_full_differs previous row)
              (dump_canonical_after row False rest);
          DumpRepeat more ↦
            And (IsTrue (bool_not after_repeat))
              (dump_canonical_after previous True rest)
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

After a repeat, `previous` still has the last expanded row's payload;
its stored offset is not used in `dump_canonical_after`. The predicate
forbids a repeat first or after a repeat, forbids a full data row equal to
the immediately preceding expanded payload, and forbids any entry after
a short row.

```ken
pub theorem dump_rows_concat (xs : List UInt8)
    : And
        (Equal (List UInt8)
          (list_concat UInt8 (map DumpRow (List UInt8) dump_payload (dump_rows xs)))
          xs)
        (dump_widths (dump_rows xs))

pub theorem dump_verbose_shape (xs : List UInt8)
    : And
        (dump_offsets_from Zero (dump_rows xs))
        (And
          (Equal (List DumpEntry)
            (dump_entries True xs)
            (map DumpRow DumpEntry DumpData (dump_rows xs)))
          (Equal Nat (dump_end xs) (length UInt8 xs)))

pub theorem squeeze_expand (xs : List UInt8)
    : Equal (Option (List DumpRow))
        (dump_expand (dump_entries False xs))
        (Some (List DumpRow) (dump_rows xs))

pub theorem squeeze_canonical (xs : List UInt8)
    : dump_canonical (dump_entries False xs)

pub theorem address_roundtrip (radix : DumpRadix) (offset : Nat)
    : Equal (Option Nat)
        (dump_read_address radix (dump_address_digits radix offset))
        (Some Nat offset)
```

1. `dump_rows_concat` lets a client account for every byte and use fixed
   row widths except at the end. In particular the bounds rule out any row
   on empty input.
2. `dump_verbose_shape` lets a client place each row and the end address
   without confusing a row index with its byte offset.
3. `squeeze_expand` lets a client recover the full addressed row sequence
   from the structured non-verbose entries; it says nothing about decoding
   rendered bytes.
4. `squeeze_canonical` lets a client rely on exactly one marker for each
   nontrivial equal full run, even when the input contains more than one
   such run. It rules out identity as a non-verbose squeeze.
5. `address_roundtrip` lets a client recover the offset from either kind
   of structural numeral. `DumpRadix` has no addressless case.

The row partition is fixed by concatenation and widths, and L2 fixes its
addresses. On those rows, L3 and L4 characterize the non-verbose stream:
if the list is nonempty its first entry must be that first data row. At
an equal full successor, L4 forbids a data entry and L3 requires a
repeat. That repeat must extend to exactly the end of the run: extending
farther changes the expansion, while stopping early requires an adjacent
repeat or a forbidden equal data entry. A different successor cannot
come from repeating the previous payload. A short final row cannot be a
copy of a full payload. Apply the same reasoning to each remaining run.
This is a first-principles argument for uniqueness on `dump_rows xs`, not
an additional checked theorem or a claim about malformed entry lists.
The rendering equations separately fix the display, including the
spelling that L5 alone cannot determine.

## 4. Worked observations and refused twins

These observations are from GNU coreutils 9.7 under `LC_ALL=C`. In the
output column, ` / ` separates LF-terminated lines. `00×N` means `N`
`00` fields, separated by SP. The abbreviations are not literal output.

| Options | Input bytes | Output |
| --- | --- | --- |
| default | empty | `0000000` |
| default | `b"foo\n"` | `0000000 66 6f 6f 0a / 0000004` |
| default | 48 zero bytes | `0000000 00×16 / * / 0000060` |
| default | 32 zero bytes, `A`, 32 zero bytes | `0000000 00×16 / * / 0000040 41 00×15 / 0000060 00×16 / 0000100 00 / 0000101` |
| `-v` | 17 zero bytes | `0000000 00×16 / 0000020 00 / 0000021` |
| `-A x` | `abcdefghijklmnopqrstu` | `000000 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70 / 000010 71 72 73 74 75 / 000015` |

Without `-v`, 17 zero bytes still give `0000000 00×16 / 0000020 00 /
0000021`. With `-A n`, `b"foo\n"` gives exactly `b" 66 6f 6f 0a\n"`.
The octal final address grows to `10000000` at 2097152 bytes, and the
hexadecimal final address grows to `1000000` at 16777216 bytes.

| Refused alternative | Discriminating observation |
| --- | --- |
| Suppress a full row seen anywhere before | In the zero/`A`/zero case, it suppresses `0000060`. Treating it as a repeat copies the payload beginning `41` at that offset instead of zeros, failing L3. Comparing to the last printed **data** row is not this mutant. |
| Suppress a short last row that matches a prefix | For 17 zero bytes without `-v` it emits `*` instead of `0000020 00`. Expanding as a full repeat produces 32 bytes instead of 17, failing L3. |
| Use row numbers as addresses | On the verbose 17-byte case the second address is `0000001` instead of `0000020`, failing L2. |
| Identity squeeze | On 48 zero bytes without `-v` it prints all three rows. It still expands correctly, but a full data row equals its predecessor, failing L4. |

The rows are finite observations, not proofs of the Completion laws. No
new primitive, kernel rule, class, or trusted fact is part of this contract.
