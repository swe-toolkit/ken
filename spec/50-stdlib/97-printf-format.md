# 97. Printf formats

`Data.Text.PrintfFormat` reads a raw FORMAT into typed pieces, reads integer
operands and pads fields. Its format reader is separate from the
[percent template scanner](94-percent-template.md): `stat` and `date` do not
use `printf`'s argument selectors or `*` amounts. These operations do not
fetch arguments, decode escapes, print diagnostics or choose an exit status.

## 1. Format reader

```ken
pub data PrintfAmount = PrintfFixed (List UInt8) | PrintfArgument (Option (List UInt8))
pub data PrintfConversion =
    PrintfD | PrintfI | PrintfU | PrintfO | PrintfX | PrintfUpperX
  | PrintfC | PrintfS | PrintfB | PrintfQ
pub data PrintfDirective =
  MkPrintfDirective (Option (List UInt8)) (List UInt8)
    (Option PrintfAmount) (Option PrintfAmount) (List UInt8) PrintfConversion
pub data PrintfFormatError = PrintfInvalidConversion | PrintfUnsupportedFloating
pub data PrintfPiece =
    PrintfText (List UInt8)
  | PrintfPercent
  | PrintfApply PrintfDirective
  | PrintfBad (List UInt8) PrintfFormatError

pub fn scan_printf_format (input : Bytes) : List PrintfPiece
pub fn printf_piece_octets (piece : PrintfPiece) : List UInt8
pub fn printf_pieces_octets (pieces : List PrintfPiece) : List UInt8
```

The six directive fields are the optional value position, flags, optional
width, optional precision, ignored length modifiers, and conversion. The
conversion constructors represent `d i u o x X c s b q`, in that order.
An absent value position or `PrintfArgument None` selects the next argument
at that use. An explicit position is one-based, represented by its original
ASCII digits; any number of leading zeroes is allowed if at least one digit
is nonzero. Width and precision digits are also kept as written. The reader
neither bounds them by a machine integer nor allocates a field of that size.

The reader works from left to right:

1. At an unshielded `%`, take `%%` as `PrintfPercent` immediately if the next
   octet is `%`. Otherwise read the directive after the opener, as below.
2. Everywhere else, read a maximal nonempty `PrintfText` up to the next
   unshielded `%` or the end. A backslash shields exactly the following octet
   for this scan, even a second backslash. Keep both raw. A lone final
   backslash also stays raw. Pairing starts afresh in each text piece.

An empty input has no pieces. `\%s` is all text, two backslashes followed by
`%s` give text then a conversion, and `\045s` is all text. The client decodes
those pieces with `PrintfFormatEscapes` from [§96](96-backslash-escape.md); it
must not run this scanner on the decoded bytes. An active `\c` or a malformed
escape can prevent visiting later pieces, including a later `PrintfBad`.

### Directive phases

Read each of the following phases exactly once and in order:

1. An optional `N$`: a maximal decimal digit run containing a nonzero digit
   and followed by `$`. If absent, consume none of the candidate bytes.
2. The longest run of `-`, `+`, space, `0`, `#`, `'` or `I`, preserving repeats
   and order. `0` is a flag while this phase is active.
3. Optional width: a nonempty run of digits, or `*` and an optional `N$`.
4. Optional precision: `.` followed by a possibly empty digit run, or `.` and
   `*` with optional `N$`. A bare `.` is `Some (PrintfFixed Nil)` (precision
   zero), not `None` (unspecified precision).
5. The longest run of `h`, `l`, `L`, `j`, `t` or `z`, preserving the spelling
   but with no effect on the value. `q` is a final, never a modifier.
6. The first octet left is the final. If there is none, classify the whole
   accumulated directive as `PrintfInvalidConversion`.

After `*`, when no valid nonzero `N$` is present, the star consumes only
itself. The next digit, if any, is an offending final. Thus `%*123d` is bad
`%*1` followed by text `23d`, and `%*0$d` is bad `%*0` followed by text `$d`.
`%0$s` does not commit a position: it is bad `%0$` followed by text `s`.

| Prefix component | Permitted final octets |
| --- | --- |
| `-`, `+`, space, width | `d i u o x X c s` |
| `0` | `d i u o x X` |
| `#` | `o x X` |
| `'`, `I` | `d i u` |
| precision | `d i u o x X s` |
| modifiers | `d i u o x X c s` |

`'` and `I` make no rendering change in the C locale. `b` and `q` permit
only a value position; bare `%b` and `%q` are valid. `%qd` is `%q` and text
`d`; `%hqd` is bad `%hq` and text `d`. Decorated `%` is invalid. A floating
final (`a A e E f F g G`) is `PrintfUnsupportedFloating`, not a supported
conversion. An unknown final, disallowed prefix, or exhausted directive is
`PrintfInvalidConversion`. A `PrintfBad` retains the bytes from the opener
through the offending final or the end, precisely as present. Scanning
continues from the first unconsumed octet. Error constructors do not carry
GNU diagnostic text.

`printf_piece_octets` returns the stored text or bad fragment as-is, spells
`PrintfPercent` as `%%`, and spells `PrintfApply` from its fields in phase
order, not from a second copy. `printf_pieces_octets` concatenates the results
in order. Neither function appends a terminator.

At execution, `%b` uses `PrintfArgumentEscapes` and `%q` uses
[`shell_escape_operand_bytes`][printf-operand-quoting] from
`Data.Text.ShellEscape`. The caller owns argument lookup, repeating a
format and all decisions to emit, stop or warn.

[printf-operand-quoting]: 87-shell-escape-quoting.md#6-printf-operand-quoting

## 2. Integer operands

```ken
pub data PrintfInteger = PrintfNonNegative BinNat | PrintfNegative BinPos
pub data PrintfIntegerNotice =
    PrintfIntegerOK | PrintfExpectedNumeric | PrintfPartialNumeric
  | PrintfNumericRange | PrintfCharacterTail (List UInt8)
pub data PrintfRead a = MkPrintfRead a PrintfIntegerNotice

pub fn read_printf_signed (input : Bytes) : PrintfRead PrintfInteger
pub fn read_printf_unsigned (input : Bytes) : PrintfRead BinNat
pub fn printf_signed_fits (v : PrintfInteger) : Bool
pub fn printf_unsigned_fits (n : BinNat) : Bool
```

The carrier is [§90](90-binary-naturals.md)'s binary natural with a separate
negative case containing a positive magnitude. Zero has no negative form.
Signed values fit in [−2⁶³, 2⁶³ − 1]; unsigned values fit in [0, 2⁶⁴ − 1].
The readers return the same result type shape (value and notice), but the
unsigned value has no sign arm.

Read bytes in this order:

1. If the first octet is `'` or `"`, use the following octet's unsigned
   value. If it is missing, give zero with `PrintfExpectedNumeric`. If text
   remains after the two octets, keep it verbatim in `PrintfCharacterTail`.
   That notice is a warning, not a failed numeric conversion.
2. Otherwise skip ASCII space (0x20) and octets 0x09 through 0x0D, then consume
   one optional `+` or `-`. The first remaining octet must be a digit, or the
   result is zero with `PrintfExpectedNumeric`.
3. `0x`/`0X` selects hexadecimal only if followed by a hexadecimal digit;
   `0b`/`0B` selects binary only if followed by `0` or `1`. Otherwise a
   leading `0` selects octal (the zero itself is a digit), and all other
   numeric starts select decimal.
4. Accumulate the longest digit run in that base. A suffix after the run
   gives `PrintfPartialNumeric` and retains the prefix value. A complete
   conversion gives `PrintfIntegerOK`. Range overflow takes precedence over
   a suffix and saturates the signed or unsigned result at its endpoint.

For unsigned input, an accepted negative magnitude `n` wraps to `2⁶⁴ − n`
when nonzero, and zero stays zero. If the magnitude exceeds `2⁶⁴ − 1`, return
`2⁶⁴ − 1` with `PrintfNumericRange` regardless of sign. No whitespace is
ignored after the numeral. These operations follow the C-locale byte rules;
no Unicode decoding or diagnostic message is implied.

## 3. Resolved fields

```ken
pub data PrintfAlignment = PrintfAlignRight | PrintfAlignLeft | PrintfZeroFill
pub data PrintfSignStyle = PrintfMinusOnly | PrintfSpaceSign | PrintfPlusSign
pub data PrintfUnsignedStyle = PrintfDecimal | PrintfOctal | PrintfLowerHex | PrintfUpperHex
pub data PrintfFieldSpec = MkPrintfFieldSpec Nat (Option Nat) Bool Bool Bool PrintfSignStyle
pub data PrintfFieldValue =
    PrintfSignedField PrintfInteger
  | PrintfUnsignedField PrintfUnsignedStyle BinNat
  | PrintfByteField UInt8
  | PrintfTextField (List UInt8)

pub const plain_field : PrintfFieldSpec
pub fn render_printf_field (spec : PrintfFieldSpec) (v : PrintfFieldValue) : List UInt8
pub fn pad_printf_octets
  (width : Nat) (align : PrintfAlignment) (prefix body : List UInt8) : List UInt8
```

The field spec carries the minimum byte width, optional precision, left
flag, zero flag, alternate flag and sign style, in that order. `plain_field`
sets width zero, no precision, all flags false and `PrintfMinusOnly`.

- A signed decimal field emits the magnitude in decimal and a minus for a
  negative value. For nonnegative values it emits no sign, a space, or `+`
  according to the sign style. An unsigned value takes its radix and case
  from `PrintfUnsignedStyle`, and ignores sign style. Rendering itself does
  not enforce the reader's range limits.
- For integers, precision is a minimum digit count, filled with leading
  zeroes. Precision zero with input zero emits no digits. Alternate hex
  adds `0x` or `0X` only for a nonzero value; alternate octal adds `0` only
  if the resulting digits do not already start with it. In particular,
  `%#.0o` of zero yields `0`.
- A byte field emits its one byte. The client supplies the first operand
  octet for `%c`, or NUL when the operand is empty or missing. A text field
  emits its octets, capped by precision when present. Neither field uses
  the zero flag or alternate flag. `%b` and `%q` do not use field padding.
- Compute the gap against the combined prefix and body length after
  precision, never against precision as a width. `pad_printf_octets` puts
  trailing spaces on left alignment, leading spaces on right alignment,
  and zeroes between prefix and body for zero fill. A left flag wins over
  zero fill; integer precision also disables it. `seq` and `stat` can pad
  their own bytes with this operation without using a conversion above.

The caller resolves `*`: negative width means left alignment at its
magnitude, and negative precision means absent. Bound a dynamic width or
precision as a `BinNat` before converting it with `nat_of_bin`; unary `Nat`
allocates in proportion to the resulting magnitude. The consumer chooses
resource limits, applies argument defaults and owns repeated passes.

## Completion laws

```ken
pub fn printf_text_valid (pieces : List PrintfPiece) : Bool

pub theorem printf_scan_lossless (input : Bytes)
  : Equal Bytes (list_to_bytes (printf_pieces_octets (scan_printf_format input))) input

pub theorem printf_scan_text (input : Bytes)
  : IsTrue (printf_text_valid (scan_printf_format input))

pub theorem printf_signed_roundtrip (v : PrintfInteger) (fits : IsTrue (printf_signed_fits v))
  : Equal (PrintfRead PrintfInteger)
      (read_printf_signed (list_to_bytes (render_printf_field plain_field (PrintfSignedField v))))
      (MkPrintfRead PrintfInteger v PrintfIntegerOK)

pub theorem printf_unsigned_roundtrip (n : BinNat) (fits : IsTrue (printf_unsigned_fits n))
  : Equal (PrintfRead BinNat)
      (read_printf_unsigned (list_to_bytes (render_printf_field plain_field (PrintfUnsignedField PrintfDecimal n))))
      (MkPrintfRead BinNat n PrintfIntegerOK)

pub theorem printf_render_width
  (width : Nat) (precision : Option Nat) (left zero alternate : Bool)
  (signs : PrintfSignStyle) (v : PrintfFieldValue)
  : Equal Nat
      (length UInt8 (render_printf_field (MkPrintfFieldSpec width precision left zero alternate signs) v))
      (max width
        (length UInt8 (render_printf_field (MkPrintfFieldSpec Zero precision left zero alternate signs) v)))
```

- `printf_scan_lossless` lets `printf` reconstruct the exact input,
  including the spelling of an individual directive for a diagnostic.
- `printf_scan_text` lets the client decode text pieces without looking
  into directive octets. Each text piece is nonempty, every `%` in it is
  shielded, and the first remaining octet is `%` if any remains. An
  unpaired backslash is allowed only at the end. The checker examines the
  text and remaining spelling, not a re-run of the scanner.

- `printf_signed_roundtrip` and `printf_unsigned_roundtrip` let `printf`
  read back a plain decimal field over the entire supported range. These
  are not laws for padded or precision-adjusted fields: a leading zero can
  select octal. Six closed checks pin the three endpoints and the next value
  past each independently of the round trip's range premise.
- `printf_render_width` gives `printf`, `seq` and `stat` an exact size: the
  field is never shorter than its width, and longer only when its content is.

The scanner laws do not alone prove classification. The [conformance seed]
pins typed pieces, integer notices, output octets and field boundaries.

[conformance seed]: ../../conformance/stdlib/text/seed-printf-format.md
