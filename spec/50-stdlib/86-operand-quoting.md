# Diagnostic operand quoting

## 1. Raw bytes and diagnostic framing

`Data.Text.OperandQuote` renders one operand for the C-locale diagnostics of
`examples/mkdir`. The operand is a byte sequence, not necessarily a path or
valid text. The function is total on byte sequences, including the empty
sequence and sequences that cannot occur as operating-system operands.

```ken
pub fn quote_operand_byte (b : UInt8) : List UInt8
pub fn quote_operand_body (xs : List UInt8) : List UInt8
pub fn quote_operand_list (xs : List UInt8) : List UInt8
pub fn quote_operand_bytes (b : Bytes) : Bytes
```

`quote_operand_byte` has no enclosing marks. `quote_operand_body`
concatenates these spellings from left to right, independent of neighbours.
`quote_operand_list` adds one ASCII apostrophe (`0x27`) at each end of
that body, so the empty operand produces `''` (two apostrophes). The `Bytes`
adapter uses the same mapping through `bytes_to_list` and `list_to_bytes`.
The client supplies the program name, diagnostic words, punctuation, and
error text. Shell-escape quoting, as in GNU `ls` and `sha256sum`
diagnostics, is a different contract. So is the caret notation in [§85].

## 2. Per-byte spelling

Apply exactly one row. Backslashes in the output column are literal bytes.

| Input | Output bytes |
| --- | --- |
| ASCII apostrophe (`0x27`) | `\'` |
| ASCII backslash (`0x5c`) | `\\` |
| BEL, BS, HT, LF, VT, FF, CR (`0x07`–`0x0d`) | `\a`, `\b`, `\t`, `\n`, `\v`, `\f`, `\r`, respectively |
| Every other printable ASCII byte (`0x20`–`0x7e`) | The byte itself |
| Every remaining byte | Backslash followed by exactly three octal digits |

For byte code `n`, the octal digits, in order, are `n div 64`,
`(n div 8) mod 8`, and `n mod 8`. Leading zeros are required: NUL is
`\000`, not `\0`. The first digit is `0`–`3` and the other two are
`0`–`7`. The mapping preserves a space, double quote, dollar sign and
question mark as plain bytes; in particular the three-byte sequence `??(`
is not split or escaped. UTF-8 `é` is two input bytes (`0xc3 0xa9`), so it
quotes as `'\303\251'`. The four-byte input `it's` quotes as `'it\'s'`.

## 3. Completion laws

Use `list_append` from `Data.Collections.Derived` and `IsTrue`, `bool_not`
and `bool_and` from `Core.Classes.LawfulClasses`. The following helper
names are private:

- `operand_code b n` tests `eq_int (uint8_to_int b) n`.
- `operand_printable b` tests `32 ≤ uint8_to_int b ≤ 126` using `leq_int`
  and `bool_and`. `operand_named b` tests the interval `7`–`13` the same way.
- `operand_letter b` selects the named escape's letter from the closed
  literals `a`, `b`, `t`, `n`, `v`, `f`, `r`, testing codes 7–12 and
  defaulting to `r`. `operand_digit n` selects ASCII `0`–`7` from closed
  byte literals, testing values 0–6 and defaulting to `7`. The defaults
  cover the last case in each table on real byte inputs to these forms.
  The digit table always returns a printable literal, even for an
  abstract `Int` that is not known to be a digit.
- `operand_all_printable xs` folds `operand_printable` with `bool_and`
  over the list, starting from `True` at `Nil`.
- `operand_tick` is `Cons UInt8 (39 : UInt8) (Nil UInt8)`.

```ken
pub theorem quote_operand_wrapped (xs : List UInt8)
  : Equal (List UInt8) (quote_operand_list xs)
      (Cons UInt8 (39 : UInt8) (list_append UInt8 (quote_operand_body xs) operand_tick))

pub theorem quote_operand_body_nil
  : Equal (List UInt8) (quote_operand_body (Nil UInt8)) (Nil UInt8)

pub theorem quote_operand_body_cons (x : UInt8) (rest : List UInt8)
  : Equal (List UInt8) (quote_operand_body (Cons UInt8 x rest))
      (list_append UInt8 (quote_operand_byte x) (quote_operand_body rest))

pub theorem quote_operand_plain (b : UInt8)
      (fits : IsTrue (operand_printable b))
      (not_tick : IsTrue (bool_not (operand_code b (39 : Int))))
      (not_slash : IsTrue (bool_not (operand_code b (92 : Int))))
  : Equal (List UInt8) (quote_operand_byte b) (Cons UInt8 b (Nil UInt8))

pub theorem quote_operand_tick (b : UInt8) (tick : IsTrue (operand_code b (39 : Int)))
  : Equal (List UInt8) (quote_operand_byte b)
      (Cons UInt8 (92 : UInt8) (Cons UInt8 (39 : UInt8) (Nil UInt8)))

pub theorem quote_operand_backslash (b : UInt8) (slash : IsTrue (operand_code b (92 : Int)))
  : Equal (List UInt8) (quote_operand_byte b)
      (Cons UInt8 (92 : UInt8) (Cons UInt8 (92 : UInt8) (Nil UInt8)))

pub theorem quote_operand_named (b : UInt8) (named : IsTrue (operand_named b))
  : Equal (List UInt8) (quote_operand_byte b)
      (Cons UInt8 (92 : UInt8) (Cons UInt8 (operand_letter b) (Nil UInt8)))

pub theorem quote_operand_octal (b : UInt8)
      (unprintable : IsTrue (bool_not (operand_printable b)))
      (unnamed : IsTrue (bool_not (operand_named b)))
  : Equal (List UInt8) (quote_operand_byte b)
      (Cons UInt8 (92 : UInt8)
        (Cons UInt8 (operand_digit (div_int (uint8_to_int b) (64 : Int)))
          (Cons UInt8 (operand_digit (mod_int (div_int (uint8_to_int b) (8 : Int)) (8 : Int)))
            (Cons UInt8 (operand_digit (mod_int (uint8_to_int b) (8 : Int))) (Nil UInt8)))))

pub theorem quote_operand_printable (xs : List UInt8)
  : IsTrue (operand_all_printable (quote_operand_list xs))

pub theorem quote_operand_bytes_list (b : Bytes)
  : Equal Bytes (quote_operand_bytes b) (list_to_bytes (quote_operand_list (bytes_to_list b)))
```

1. `quote_operand_wrapped` lets the client insert the operand without
   adding or guessing its surrounding apostrophes.
2. `quote_operand_body_nil` gives the empty body without a terminator.
3. `quote_operand_body_cons` lets a client reason about adjacent bytes
   independently; it rules out a context-dependent escape for `??(`.
4. `quote_operand_plain` keeps ordinary printable names readable.
5. `quote_operand_tick` keeps embedded apostrophes distinct from the
   enclosing marks.
6. `quote_operand_backslash` keeps an input backslash distinct from the
   escape prefix.
7. `quote_operand_named` fixes the conventional control-byte spellings.
8. `quote_operand_octal` fixes the remaining spellings without locale or
   Unicode decoding, even for bytes above `0x7f`.
9. `quote_operand_printable` lets the client insert the result without
   emitting any literal control or non-ASCII byte.
10. `quote_operand_bytes_list` lets a client with `Bytes` use the same
    laws without treating the input as text.

## 4. Tested injectivity

The catalog census evaluates `quote_operand_byte` on all 256 concrete byte
values. It checks the exact expected spelling and that all 256 spellings
are distinct. It also checks the shape of each spelling independently:

- One printable byte other than backslash.
- Backslash and exactly one of apostrophe, backslash, `a`, `b`, `f`, `n`,
  `r`, `t`, `v`.
- Backslash and exactly three octal digits, the first in `0`–`3`.

These shapes are prefix-free: the initial backslash separates the spelled
escapes from the single-byte forms, and the byte after a backslash separates
the two escape lengths. Equal wrapped output yields equal bodies by removing
one mark at either end. With `quote_operand_body_nil` and
`quote_operand_body_cons`, equal bodies decompose into the same sequence of
spellings. Distinct spellings then determine the same input bytes in order.
This is an injectivity argument for lists of concrete bytes using the tested
census and the checked equations. It is not a general checked injectivity
law: the kernel has literal reductions but no coverage theorem for an
abstract `UInt8`. There is no decoder and no new trusted fact.

[§85]: 85-visible-bytes.md
