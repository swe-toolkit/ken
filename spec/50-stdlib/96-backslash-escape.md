# 96. Backslash escapes

`Data.Text.BackslashEscape` decodes bytes for three GNU coreutils 9.7
clients: `echo -e`, the literal text of a `printf` format, and an
argument of `printf`'s `%b` conversion. The decoder takes no locale or
capability. It does not interpret `%` conversions, fetch arguments,
interpret `tr` escapes, write output, or choose diagnostics or exit status.

## 1. Result

```ken
pub data EscapeDialect = EchoEscapes | PrintfFormatEscapes | PrintfArgumentEscapes
pub data EscapeError = MissingHexadecimal | InvalidUniversalCharacter Bytes
pub data EscapeEnd = Exhausted | Stopped | Malformed EscapeError
pub data EscapeResult = MkEscapeResult Bytes EscapeEnd

pub fn decode_backslash_escapes (dialect : EscapeDialect) (text : Bytes) : EscapeResult
```

The decoder scans left to right. `MkEscapeResult` holds the exact output
prefix and its ending. `Exhausted` means the input was read to the end.
An active `\c` gives `Stopped`: it contributes no bytes and ignores the
remaining input. A malformed escape gives `Malformed` with its error;
that escape and the remaining input contribute no bytes. In all three
cases the bytes already decoded are retained. Appending the usual `echo`
newline on `Exhausted`, suppressing it on `Stopped`, and stopping further
format processing or argument output are client responsibilities.

Only a backslash at the current scan position starts an escape. A lone
final backslash and an unknown escape are copied as written, then scanning
continues if there are more bytes. In particular `\\c` decodes to a literal
backslash followed by `c`; it does not stop. Bytes copied from the input
are not decoded or validated as UTF-8, including NUL and high bytes.

## 2. Common escapes and octal dialects

| Escape | Output byte (hex) |
|---|---|
| `\a` | `07` |
| `\b` | `08` |
| `\e` | `1b` |
| `\f` | `0c` |
| `\n` | `0a` |
| `\r` | `0d` |
| `\t` | `09` |
| `\v` | `0b` |
| `\\` | `5c` |

In all dialects, `\q`, `\8`, `\'` and `\E` are unknown and remain
literal. `\"` emits a double quote in the two `printf` dialects; in
`EchoEscapes` it remains literal.

An octal escape starts with an ASCII digit `0` through `7` after the
backslash. `PrintfFormatEscapes` takes up to three digits, counting that
first digit. `EchoEscapes` and `PrintfArgumentEscapes` do the same for a
nonzero first digit; for a first `0`, it is a marker before up to three
more digits. With no following octal digit, the marker emits byte zero.
Octal values are taken modulo 256. Thus `\400` emits byte zero in all
three dialects; `\0101` emits `A` in `EchoEscapes` and
`PrintfArgumentEscapes`, but `08 31` (hexadecimal) in `PrintfFormatEscapes`.
The first byte not taken as a digit is scanned normally.

## 3. Hexadecimal and universal escapes

In every dialect `\x` takes one or two ASCII hexadecimal digits (digits
and `a`–`f` or `A`–`F`), then emits their byte value. A third digit is
normal input: `\x414` emits the two bytes `A4`. With no hexadecimal
digit, `EchoEscapes` emits `\x` literally and resumes; the `printf`
dialects return `Malformed MissingHexadecimal`.

`EchoEscapes` leaves `\u` and `\U` literal. The `printf` dialects read
exactly four digits after `\u` or eight after `\U`. An incomplete digit
sequence returns `Malformed MissingHexadecimal`. With enough digits:

- A Unicode scalar emits its UTF-8 octets without normalization. For
  example, `\u212B` emits `e2 84 ab`, not the NFC spelling `c3 85`.
- A surrogate (U+D800 through U+DFFF) returns `Malformed` with
  `InvalidUniversalCharacter` carrying the backslash, the original `u`
  or `U`, and the digits in lower case. For example `\uDFFF` yields the
  payload `\udfff`.
- A number above U+10FFFF emits the escape as text, preserving the `u`
  or `U` and converting the hexadecimal digits to upper case.
  `\Uffffffffz` emits `\UFFFFFFFFz` and exhausts the input.

These scalar bytes follow GNU 9.7 in a UTF-8 locale, not GNU's C-locale
fallback for non-ASCII scalars. For instance, C-locale GNU `printf`
prints `\u00E9` for `\u00e9`; the decoder emits `c3 a9` regardless of
locale. The package gives error cases and payloads, not the GNU
`missing hexadecimal number in escape` or `invalid universal character
name` diagnostic lines. No output prefix is suppressed by either error.

## 4. Proof witnesses

```ken
pub fn backslash_free (text : Bytes) : Bool
pub const stop_escape : Bytes

pub data OctalDigit = Octal0 | Octal1 | Octal2 | Octal3
                    | Octal4 | Octal5 | Octal6 | Octal7
pub fn octal_digit_value (k : OctalDigit) : Int
pub fn octal_value (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : Int
pub fn octal_byte (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : UInt8
pub fn octal_escape (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : Bytes
pub fn octal_is_byte (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit) : Bool
```

`backslash_free` tests the absence of byte `5c`. `stop_escape` is the two
bytes `5c 63`. An `OctalDigit` stands for its named value from zero to
seven. The triple spells `64 × high + 8 × middle + low`; `octal_byte`
is that number modulo 256, and `octal_is_byte` tests whether the number
is at most 255. `octal_escape` spells a backslash and the three digits,
including leading zeros. The laws below decode that spelling in isolation:
in the dialects with a leading-zero marker, an appended octal digit can
still be part of the escape. The package does not prove that an abstract
`b : UInt8` has a digit triple satisfying the round-trip premises.

## 5. Completion laws

```ken
pub theorem decode_plain
      (d : EscapeDialect) (text : Bytes) (free : IsTrue (backslash_free text))
    : Equal EscapeResult (decode_backslash_escapes d text) (MkEscapeResult text Exhausted)

pub theorem decode_stop
      (d : EscapeDialect) (text : Bytes) (more : Bytes) (out : Bytes)
      (stopped : Equal EscapeResult (decode_backslash_escapes d text) (MkEscapeResult out Stopped))
    : Equal EscapeResult
        (decode_backslash_escapes d (bytes_concat text more)) (MkEscapeResult out Stopped)

pub theorem decode_stop_reached
      (d : EscapeDialect) (text : Bytes) (free : IsTrue (backslash_free text))
    : Equal EscapeResult
        (decode_backslash_escapes d (bytes_concat text stop_escape)) (MkEscapeResult text Stopped)

pub theorem decode_octal
      (d : EscapeDialect) (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit)
    : Equal EscapeResult
        (decode_backslash_escapes d (octal_escape high middle low))
        (MkEscapeResult (list_to_bytes (Cons UInt8 (octal_byte high middle low) (Nil UInt8))) Exhausted)

pub theorem decode_octal_roundtrip
      (d : EscapeDialect) (b : UInt8)
      (high : OctalDigit) (middle : OctalDigit) (low : OctalDigit)
      (written : Equal Int (uint8_to_int b) (octal_value high middle low))
      (fits : IsTrue (octal_is_byte high middle low))
    : Equal EscapeResult
        (decode_backslash_escapes d (octal_escape high middle low))
        (MkEscapeResult (list_to_bytes (Cons UInt8 b (Nil UInt8))) Exhausted)
```

- `decode_plain` lets a client identify text that needs no transformation.
- `decode_stop` allows a client to disregard additional text once the
  decoder has stopped, even when the already-decoded prefix used escapes.
- `decode_stop_reached` establishes a stop for a client appending `\c`
  to backslash-free text; the prior law then covers arbitrary suffixes.
- `decode_octal` gives the octet, including wraparound, for all 512
  three-digit spellings and all dialects.
- `decode_octal_roundtrip` lets a byte writer recover its original byte
  from digits proved to spell it without wraparound.

These laws use the structural byte view and existing primitive contracts
([§18a](../10-kernel/18a-primitive-registry.md),
[§57](57-collections-and-views.md)); they add no primitive or postulate.
They do not prove the UTF-8 encoder's byte mapping or the exact error
payloads. The [seed][seed] specifies observable bytes and endings for
those cases and the dialect boundaries.

[seed]: ../../conformance/stdlib/text/seed-backslash-escape.md
