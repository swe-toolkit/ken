# File mode text

`Data.Filesystem.ModeText` renders the mode for `stat -c %A`,
`stat -c %a`, and the first ten bytes of the mode column in `ls -l`.
The renderers are pure and total. They read no metadata, append no
terminator, and do not interpret mode operands such as `644` or `u+x`.

## 1. Carrier and metadata boundary

```ken
pub data ModeTriple = MkModeTriple Bool Bool Bool
pub data ModeBits = MkModeBits ModeTriple ModeTriple ModeTriple ModeTriple

pub fn mode_bits_from_int (n : Int) : Option ModeBits
pub fn mode_symbolic (kind : FileKind) (mode : ModeBits) : Bytes
pub fn mode_octal (mode : ModeBits) : Bytes
```

`ModeBits` holds four triples, from most to least significant: special,
owner, group, and other. In each triple the three bits have weights 4, 2,
and 1. The special triple holds set-user-ID, set-group-ID, and sticky;
each other triple holds read, write, and execute. All twelve flags are
independent. `mode_octal` does not take a kind, and neither renderer
suppresses a mode bit on account of kind.

The third field of `FileMetadata.MkFileMetadata` is `Option Int`, not
`ModeBits`. When present, the mode is `stx_mode & 0o7777`
([§38.1.12](../30-surface/38-ffi-io.md)). `None` is absence and
the client decides how to report it. For `Some n`, `mode_bits_from_int n`
returns the twelve-bit representation of `n` when `0 ≤ n ≤ 4095`, and
`None` otherwise, including at 4096 and above. It does not mask, clamp,
or wrap. Splitting a valid input needs only comparisons with descending
bit weights and subtraction, not integer division or remainder.

General laws of abstract `Int` arithmetic and order are postulate-only.
The checked completion laws use `ModeBits`, not a theorem asserting the
adapter's correctness over abstract `Int`. The adapter is tested against
both renderers over all 4096 admitted integers, with adjacent refusals at
−1 and 4096.

## 2. Symbolic text

`mode_symbolic` returns ten ASCII bytes. The first is the kind: `-` for
`KFile`, `d` for `KDirectory`, `l` for `KSymlink`, and `?` for `KOther`.
Ken reports FIFOs, sockets, character devices, and block devices as
`FileKind.KOther`. For those kinds this diverges from GNU's respective
`p`, `s`, `c`, and `b`. The renderer cannot recover types that the input
does not distinguish.

The remaining nine bytes are the owner, group, and other triples in that
order. Within each triple, read is `r` if set and `-` otherwise; write is
`w` if set and `-` otherwise. The execute column combines the triple's
execute bit with its corresponding special flag:

| Special flag | Execute clear | Execute set |
| --- | --- | --- |
| Clear, in any triple | `-` | `x` |
| Set-user-ID, in owner | `S` | `s` |
| Set-group-ID, in group | `S` | `s` |
| Sticky, in other | `T` | `t` |

Each special flag affects only its own execute column. For example,
regular-file mode `4000` yields `---S------`, while `4755` yields
`-rwsr-xr-x`.

## 3. Octal text

`mode_octal` renders each triple as an ASCII digit `0` through `7`, using
its weighted sum, most significant first. Omit leading zero digits and
return the single byte `0` for the all-clear mode. The output has no
radix prefix: for example `0644` renders as `644`, and `4000` as `4000`.

## 4. Completion laws

The public types below use `bytes_to_list` and `bytes_nat_length` on the
rendered `Bytes`. The following names give the vocabulary of the laws:

```ken
pub const mode_width : Nat
pub fn mode_all_printable (xs : List UInt8) : Bool
pub data ModeShown = MkModeShown FileKind ModeBits
pub fn mode_symbolic_read (xs : List UInt8) : Option ModeShown
pub fn mode_value (mode : ModeBits) : Nat
pub fn mode_octal_read (xs : List UInt8) : Option Nat
pub fn mode_octal_shortest (xs : List UInt8) : Bool
```

`mode_width` is ten. `mode_all_printable` accepts exactly lists whose
bytes are all in ASCII `0x20` through `0x7e`. `mode_symbolic_read` accepts
exactly the ten columns of §2, with no trailing bytes. It decodes the
kind and the two flags encoded in each execute column as well as the read
and write flags. `mode_value` is the natural number represented by the
four triples. `mode_octal_read` accepts a nonempty list of ASCII octal
digits and interprets it in base eight, including when it has leading
zeroes. `mode_octal_shortest` is false for an empty list, true for a
single byte, and otherwise true exactly when the first byte is not
ASCII `0`. The readers describe the rendered formats for the proofs;
they do not contract a mode-operand interface.

```ken
pub theorem mode_symbolic_length (kind : FileKind) (mode : ModeBits)
  : Equal Nat (bytes_nat_length (mode_symbolic kind mode)) mode_width

pub theorem mode_symbolic_printable (kind : FileKind) (mode : ModeBits)
  : IsTrue (mode_all_printable (bytes_to_list (mode_symbolic kind mode)))

pub theorem mode_symbolic_readback (kind : FileKind) (mode : ModeBits)
  : Equal (Option ModeShown)
      (mode_symbolic_read (bytes_to_list (mode_symbolic kind mode)))
      (Some ModeShown (MkModeShown kind mode))

pub theorem mode_symbolic_injective
      (kind1 : FileKind) (mode1 : ModeBits) (kind2 : FileKind) (mode2 : ModeBits)
      (same : Equal Bytes (mode_symbolic kind1 mode1) (mode_symbolic kind2 mode2))
  : and (Equal FileKind kind1 kind2) (Equal ModeBits mode1 mode2)

pub theorem mode_octal_readback (mode : ModeBits)
  : Equal (Option Nat)
      (mode_octal_read (bytes_to_list (mode_octal mode)))
      (Some Nat (mode_value mode))

pub theorem mode_octal_no_leading_zero (mode : ModeBits)
  : IsTrue (mode_octal_shortest (bytes_to_list (mode_octal mode)))
```

- `mode_symbolic_length` fixes the symbolic column width for `ls -l`.
- `mode_symbolic_printable` lets clients emit that column without escaping.
- `mode_symbolic_readback` fixes the interpretation of each glyph for `%A`.
- `mode_symbolic_injective` lets a client compare outputs without losing
  any distinction among the four Ken kinds or the twelve mode bits.
- `mode_octal_readback` ties the digits printed by `%a` to the same mode.
- `mode_octal_no_leading_zero`, together with readback, pins `%a` to the
  shortest nonempty octal spelling, including `0` for zero.

The [checked package](../../catalog/packages/Data/Filesystem/ModeText.ken.md)
uses the existing `list_bytes_roundtrip` axiom for these laws; it adds no
trusted declarations. See the
[mode-text vectors](../../conformance/stdlib/filesystem/seed-file-mode-text.md)
for compatibility and boundary cases.
